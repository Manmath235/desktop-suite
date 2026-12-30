//! What the top bar shows, and where it comes from. Nothing is made up: what
//! Windows or a service doesn't say is left out, or said to be missing.

use std::sync::mpsc::{Sender, channel};

use windows::Devices::Radios::{Radio, RadioKind};
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};

use crate::calendar::dates::{Day, distance};
use crate::calendar::ics::Event;
use crate::calendar::meeting;
use crate::calendar::remind::Reminder;
use crate::calendar::words::DAY_MIN;
use crate::events::{AppEvent, EventSender};
use crate::i18n::{tr, trf};
use crate::taskbar::bar::Net;
use crate::taskbar::clock::time_of;
use crate::sys;
use crate::widgets::weather::{Report, Trouble};

/// The connections, read in the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Links {
    pub net: Net,
    /// Whether Bluetooth is on; `None`: this PC has none.
    pub bluetooth: Option<bool>,
}

enum Ask {
    Look,
    Stop,
}

/// Reads the connections when Windows says one has changed, until dropped.
pub struct LinkWatch(Sender<Ask>);

impl LinkWatch {
    pub fn start(tx: EventSender) -> LinkWatch {
        let (ask, asked) = channel();
        let again = ask.clone();
        crate::net::spawn("links", move || {
            let from_net = again.clone();
            let net = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
                let _ = from_net.send(Ask::Look);
                Ok(())
            }));
            let radio = bluetooth_radio();
            let from_radio = again;
            let turned = radio.as_ref().and_then(|r| {
                let told = TypedEventHandler::new(move |_, _| {
                    let _ = from_radio.send(Ask::Look);
                    Ok(())
                });
                r.StateChanged(&told).ok()
            });
            let mut last = None;
            loop {
                let bluetooth = radio.as_ref().and_then(|r| r.State().ok()).map(|s| s == windows::Devices::Radios::RadioState::On);
                let now = Links { net: crate::taskbar::net::link(), bluetooth };
                if last != Some(now) {
                    last = Some(now);
                    tx.send(AppEvent::Links(now));
                }
                match asked.recv() {
                    Ok(Ask::Look) => {}
                    Ok(Ask::Stop) | Err(_) => break,
                }
            }
            if let Ok(token) = net {
                let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
            }
            if let (Some(r), Some(token)) = (radio, turned) {
                let _ = r.RemoveStateChanged(token);
            }
        });
        LinkWatch(ask)
    }

    /// Something may have changed without Windows saying so (sleep).
    pub fn look(&self) {
        let _ = self.0.send(Ask::Look);
    }
}

impl Drop for LinkWatch {
    fn drop(&mut self) {
        let _ = self.0.send(Ask::Stop);
    }
}

fn bluetooth_radio() -> Option<Radio> {
    let all = Radio::GetRadiosAsync().and_then(|op| op.join()).ok()?;
    all.into_iter().find(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth))
}

/// How busy the PC is, in percent, between two looks.
#[derive(Default)]
pub struct Load {
    last: Option<(u64, u64)>,
}

impl Load {
    /// (processor, memory); no processor the first time.
    pub fn read(&mut self) -> (Option<u8>, Option<u8>) {
        let now = sys::system_times();
        let cpu = self.last.zip(now).map(|(a, b)| sys::system_cpu(a, b).round() as u8);
        self.last = now;
        let (used, total) = sys::memory();
        (cpu, (total > 0).then(|| (used as f64 * 100.0 / total as f64).round() as u8))
    }
}

/// What the event pill says: a title, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    pub title: String,
    pub when: String,
    /// It goes on now.
    pub on: bool,
    /// Joins its meeting.
    pub link: Option<std::sync::Arc<str>>,
}

/// How far ahead the event pill looks (minutes).
pub const AHEAD: i64 = 7 * DAY_MIN;
/// An event that has begun stays the one shown this long (minutes).
const JUST_BEGUN: i64 = 10;

struct Found<'a> {
    title: &'a str,
    start: i64,
    /// `None`: a reminder, which has no end.
    end: Option<i64>,
    all_day: bool,
    link: Option<&'a std::sync::Arc<str>>,
}

/// The next event or reminder at `now` (local minutes): what is about to
/// begin or has just begun, else what goes on, else the next one.
pub fn next(now: i64, events: &[Event], reminders: &[Reminder]) -> Option<Next> {
    let events = events.iter().filter(|e| e.end.max(e.start + 1) > now).map(|e| Found { title: &e.title, start: e.start, end: Some(e.end), all_day: e.all_day, link: e.link.as_ref() });
    let reminders = reminders.iter().filter(|r| r.at >= now).map(|r| Found { title: &r.what, start: r.at, end: None, all_day: false, link: None });
    let mut all: Vec<Found> = events.chain(reminders).filter(|f| f.start < now + AHEAD).collect();
    let today = now.div_euclid(DAY_MIN);
    all.sort_by_key(|f| {
        let day = f.start.div_euclid(DAY_MIN).max(today);
        // All-day ones only when that day has nothing else.
        let rank = match f.start {
            _ if f.all_day => 2,
            s if s < now - JUST_BEGUN => 1,
            _ => 0,
        };
        (day, rank, f.start)
    });
    all.first().map(|f| say(f, now))
}

fn say(f: &Found, now: i64) -> Next {
    let minute = |at: i64| time_of(at.rem_euclid(DAY_MIN) as u16);
    let on = !f.all_day && f.start <= now && f.end.is_some_and(|e| e > now);
    let (d, today) = (Day::from_number(f.start.div_euclid(DAY_MIN)), Day::from_number(now.div_euclid(DAY_MIN)));
    let day = match d.number() - today.number() {
        // Begun on a day before: it is on today.
        ..=0 => tr("Today").to_string(),
        1 => distance(d, today),
        _ => d.text("ddd d MMM"),
    };
    let when = match f.end {
        _ if f.all_day => format!("{day} · {}", tr("All day")),
        Some(e) if on => trf("Now · until {}", &[&minute(e)]),
        Some(e) if e > f.start && e - f.start < DAY_MIN => format!("{day} · {} – {}", minute(f.start), minute(e)),
        _ => format!("{day} · {}", minute(f.start)),
    };
    // No button all day: only when it is time to join.
    let link = f.link.filter(|_| meeting::step(f.start, now).is_some()).cloned();
    Next { title: f.title.trim().to_string(), when, on, link }
}

const MINUTE: u64 = 60_000;
/// The weather is asked for again after this long.
const FRESH: u64 = 30 * MINUTE;
/// An answer older than this is no longer today's weather.
const STALE: u64 = 3 * 60 * MINUTE;

/// The weather as the pill knows it.
#[derive(Default)]
pub struct Weather {
    place: String,
    report: Option<(Report, u64)>,
    trouble: Option<Trouble>,
    asked: Option<u64>,
    fails: u32,
}

/// What the weather pill says.
#[derive(Clone, Debug, PartialEq)]
pub enum Sky {
    Waiting,
    Is(Box<Report>),
    Unknown(Trouble),
}

impl Weather {
    /// Another place makes what is known worthless.
    pub fn follow(&mut self, place: &str) {
        if self.place != place.trim() {
            *self = Weather { place: place.trim().into(), ..Weather::default() };
        }
    }

    fn wait(&self) -> u64 {
        match (self.trouble, self.fails) {
            (Some(Trouble::NoSuchPlace), _) => 12 * FRESH,
            (_, 0) => FRESH,
            (_, n) => (MINUTE << n.min(5)).min(FRESH),
        }
    }

    /// The place to ask for now, if it is time to.
    pub fn due(&mut self, now: u64) -> Option<String> {
        if self.asked.is_some_and(|t| now.saturating_sub(t) < self.wait()) {
            return None;
        }
        self.asked = Some(now);
        Some(self.place.clone())
    }

    /// An answer came, to this or to the Widgets tab.
    pub fn answer(&mut self, place: &str, answer: &Result<Report, Trouble>, now: u64) {
        if place != self.place {
            return;
        }
        self.asked = Some(now);
        match answer {
            Ok(r) => (self.report, self.trouble, self.fails) = (Some((r.clone(), now)), None, 0),
            Err(t) => (self.trouble, self.fails) = (Some(*t), self.fails + 1),
        }
    }

    pub fn sky(&self, now: u64) -> Sky {
        match (&self.report, self.trouble) {
            (Some((r, at)), _) if now.saturating_sub(*at) < STALE => Sky::Is(Box::new(r.clone())),
            (_, Some(t)) => Sky::Unknown(t),
            (Some(_), None) => Sky::Unknown(Trouble::Offline),
            (None, None) => Sky::Waiting,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::sky::Sky as Picture;

    const NOW: i64 = 20_810 * DAY_MIN + 10 * 60;

    fn event(title: &str, from: i64, to: i64) -> Event {
        Event { title: title.into(), start: NOW + from, end: NOW + to, all_day: false, link: None }
    }

    fn all_day(title: &str) -> Event {
        let day = NOW.div_euclid(DAY_MIN) * DAY_MIN;
        Event { title: title.into(), start: day, end: day + DAY_MIN, all_day: true, link: None }
    }

    fn title(events: &[Event], reminders: &[Reminder]) -> Option<String> {
        next(NOW, events, reminders).map(|n| n.title)
    }

    #[test]
    fn the_next_thing_is_shown_not_what_has_long_begun() {
        let long = event("Workshop", -120, 300);
        let soon = event("Team sync", 60, 90);
        assert_eq!(title(&[long.clone(), soon.clone()], &[]).as_deref(), Some("Team sync"));
        assert_eq!(title(&[event("Stand-up", -5, 10), soon], &[]).as_deref(), Some("Stand-up"), "it has just begun");
        assert_eq!(title(&[long, event("Dentist", 24 * 60, 25 * 60)], &[]).as_deref(), Some("Workshop"), "today comes before tomorrow");
        assert_eq!(title(&[event("Over", -60, -1)], &[]), None);
        assert_eq!(title(&[event("Far off", AHEAD + 1, AHEAD + 30)], &[]), None);
    }

    #[test]
    fn the_next_meeting_brings_its_own_link() {
        let with = |title: &str, from, link: &str| Event { link: Some(link.into()), ..event(title, from, from + 30) };
        let (a, b) = (with("A", 5, "https://zoom.us/j/1"), with("B", 120, "https://zoom.us/j/2"));
        assert_eq!(next(NOW, &[b, a.clone()], &[]).unwrap().link.as_deref(), Some("https://zoom.us/j/1"));
        assert_eq!(next(NOW - 1, &[a], &[]).unwrap().link, None, "6 minutes before is too early");
        assert_eq!(next(NOW, &[event("C", 5, 10)], &[]).unwrap().link, None);
    }

    #[test]
    fn an_all_day_event_waits_for_an_empty_day() {
        assert_eq!(title(&[all_day("Holiday"), event("Call", 30, 60)], &[]).as_deref(), Some("Call"));
        let only = next(NOW, &[all_day("Holiday")], &[]).unwrap();
        assert_eq!((only.title.as_str(), only.when.as_str(), only.on), ("Holiday", "Today · All day", false));
    }

    #[test]
    fn reminders_count_too_and_those_said_are_not_given() {
        let r = Reminder { what: " Pay rent ".into(), at: NOW + 20, said: false, seen: false };
        let n = next(NOW, &[event("Call", 30, 60)], &[r]).unwrap();
        assert_eq!(n.title, "Pay rent");
        assert_eq!(n.when, format!("Today · {}", time_of(10 * 60 + 20)));
    }

    #[test]
    fn when_says_now_today_tomorrow_or_the_day() {
        let when = |e| next(NOW, &[e], &[]).unwrap().when;
        assert_eq!(when(event("a", -5, 60)), format!("Now · until {}", time_of(11 * 60)));
        assert_eq!(when(event("a", 60, 90)), format!("Today · {} – {}", time_of(660), time_of(690)));
        assert_eq!(when(event("a", 1440, 1440)), format!("Tomorrow · {}", time_of(600)));
        assert!(!when(event("a", 3 * 1440, 3 * 1440 + 30)).contains("In 3 days"));
    }

    fn report() -> Report {
        Report { place: "Pune".into(), country: "IN".into(), now: 21.0, feels: 21.0, sky: Picture::Clear, words: "Clear sky", is_day: true, days: Vec::new() }
    }

    #[test]
    fn without_a_place_it_asks_for_where_this_pc_is() {
        let mut w = Weather::default();
        assert_eq!((w.due(0).as_deref(), w.sky(0)), (Some(""), Sky::Waiting));
        w.follow("  ");
        assert_eq!(w.due(1), None, "no place either: the same question");
        w.answer("", &Err(Trouble::NotLocated), 2);
        assert_eq!(w.sky(3), Sky::Unknown(Trouble::NotLocated));
        w.follow(" Pune ");
        assert_eq!((w.due(5).as_deref(), w.sky(5)), (Some("Pune"), Sky::Waiting));
        assert_eq!(w.due(6), None, "one question at a time");
    }

    #[test]
    fn a_failure_is_asked_again_soon_and_old_weather_is_not_shown_as_new() {
        let mut w = Weather::default();
        w.follow("Pune");
        w.due(0);
        w.answer("Oslo", &Ok(report()), 1);
        assert_eq!(w.sky(1), Sky::Waiting, "another place's answer");
        w.answer("Pune", &Ok(report()), 1);
        assert!(matches!(w.sky(2), Sky::Is(_)));
        assert_eq!(w.due(FRESH), None);
        assert!(w.due(FRESH + 1).is_some());
        w.answer("Pune", &Err(Trouble::Offline), FRESH + 1);
        assert!(matches!(w.sky(FRESH + 2), Sky::Is(_)), "half an hour old is fine");
        assert!(w.due(FRESH + 1 + 2 * MINUTE).is_some());
        assert_eq!(w.sky(STALE + 1), Sky::Unknown(Trouble::Offline));
        w.follow("Oslo");
        assert_eq!(w.sky(STALE + 1), Sky::Waiting);
    }

    #[test]
    fn the_load_is_real_and_needs_two_looks() {
        let mut l = Load::default();
        let (cpu, ram) = l.read();
        assert!(cpu.is_none() && ram.is_some_and(|r| (1..=100).contains(&r)));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(l.read().0.is_some_and(|c| c <= 100));
    }
}
