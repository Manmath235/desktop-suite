//! What the robot says and when: which alert comes first, how long it stands
//! there with it, what it only counts, and what it keeps for later. No
//! windows and no clock here, so all of it can be tried out.

use std::collections::{HashMap, HashSet};

use super::ask::Ask;
use super::chat::Talk;
use crate::calendar::meeting::{self, Step};

const SECOND: u64 = 1000;
/// Asked once more this long after nobody answered.
const ASK_AGAIN: u64 = 5 * 60 * SECOND;
/// "Later" is this long.
const LATER: u64 = 60 * 60 * SECOND;
/// Nobody was there to see it: looked at again this often, and it stays this
/// long once somebody is.
const LOOK_AGAIN: u64 = 3 * SECOND;
const SEEN_FOR: u64 = 6 * SECOND;
/// A greeting shown for this long has been read.
const SAID: u64 = 4 * SECOND;
/// The most alerts kept for later; the oldest go first.
const MOST: usize = 50;
/// This many messages wait their turn, or are told one by one after a break;
/// older ones are passed over and only counted.
const FEW: usize = 5;
/// Messages of one conversation become one, up to about this many letters and
/// lines: the newest must be on the card.
const TOGETHER: (usize, usize) = (320, 7);
/// Letters read in a second, and how long a message stays at least and most.
const READ: u64 = 14;
const MESSAGE: (u64, u64) = (10 * SECOND, 25 * SECOND);

#[derive(Clone, Debug, PartialEq)]
pub enum Alert {
    /// `at`: local minutes. `link` joins it.
    Meeting { what: String, at: i64, link: Option<String>, step: Step },
    /// A coding agent waits for an answer. `aumid`: the app that said so;
    /// `None` when its hooks did. `at_ms`: when it was heard (Unix). `ask`:
    /// what it wants, if it can be answered here.
    Approval { key: String, agent: String, about: String, aumid: Option<String>, at_ms: i64, ask: Option<Ask> },
    Battery { percent: u8, minutes: i64 },
    Todo { text: String, key: u64 },
    Reminder { what: String, when: String },
    Timer { minutes: u32 },
    /// Its own words: a greeting, or what came in the meantime.
    Says { title: String, text: String, wave: bool },
    /// `id`: Windows' number for its notification; `at`: when it came (local
    /// minutes).
    Mail { id: u32, at: i64, from: String, text: String, aumid: String, app: String },
    /// `ids`: one for each message in `text`.
    Message { ids: Vec<u32>, at: i64, app: String, title: String, text: String, aumid: String },
    /// `note`: Windows' number, if a notification said so.
    Finished { agent: String, project: String, note: Option<u32> },
    /// Its small talk: only while there is nothing else.
    Chat(Talk),
}

impl Alert {
    /// What comes first; under `NORMAL` it can't wait.
    fn rank(&self) -> u8 {
        match self {
            Alert::Meeting { .. } => 0,
            Alert::Approval { .. } => 1,
            Alert::Battery { .. } => 2,
            Alert::Todo { .. } | Alert::Reminder { .. } | Alert::Timer { .. } => NORMAL,
            Alert::Says { .. } => 4,
            // In the order they came.
            Alert::Mail { .. } | Alert::Message { .. } => 5,
            Alert::Finished { .. } => 6,
            Alert::Chat(_) => 7,
        }
    }

    /// How long it stands there with it; `None`: until its time is over.
    fn stays(&self) -> Option<u64> {
        match self {
            Alert::Meeting { link: Some(_), .. } => None,
            Alert::Approval { .. } => Some(60 * SECOND),
            Alert::Meeting { .. } | Alert::Battery { .. } | Alert::Todo { .. } | Alert::Reminder { .. } | Alert::Timer { .. } => Some(30 * SECOND),
            Alert::Says { .. } => Some(10 * SECOND),
            Alert::Mail { text, .. } | Alert::Message { text, .. } | Alert::Finished { project: text, .. } if text.len() > 40 => {
                Some((5 * SECOND + text.chars().count() as u64 * SECOND / READ).clamp(MESSAGE.0, MESSAGE.1))
            }
            Alert::Mail { .. } | Alert::Message { .. } => Some(MESSAGE.0),
            Alert::Chat(t) if !t.buttons().is_empty() => Some(20 * SECOND),
            // The answer to a click when there is nothing: one short line.
            Alert::Chat(Talk::AllQuiet(..)) => Some(3 * SECOND),
            Alert::Finished { .. } | Alert::Chat(_) => Some(6 * SECOND),
        }
    }

    /// The notifications it stands for; empty: it is no message.
    fn ids(&self) -> &[u32] {
        match self {
            Alert::Mail { id, .. } => std::slice::from_ref(id),
            Alert::Message { ids, .. } => ids,
            _ => &[],
        }
    }

    /// `other` is news of the same thing, and takes its place.
    fn same(&self, other: &Alert) -> bool {
        match (self, other) {
            (Alert::Meeting { what: a, at: b, .. }, Alert::Meeting { what: c, at: d, .. }) => (a, b) == (c, d),
            (Alert::Approval { key: a, .. }, Alert::Approval { key: b, .. }) => a == b,
            (Alert::Mail { id: a, .. }, Alert::Mail { id: b, .. }) => a == b,
            // One conversation; without a name for it, each is its own.
            (Alert::Message { aumid: a, app: b, title: c, .. }, Alert::Message { aumid: d, app: e, title: f, .. }) => (a, b, c) == (d, e, f) && !c.is_empty() && c != b,
            (Alert::Battery { .. }, Alert::Battery { .. }) | (Alert::Says { .. }, Alert::Says { .. }) | (Alert::Chat(_), Alert::Chat(_)) => true,
            (Alert::Todo { key: a, .. }, Alert::Todo { key: b, .. }) => a == b,
            (Alert::Finished { project: a, .. }, Alert::Finished { project: b, .. }) => a == b,
            _ => self == other,
        }
    }

    /// The same thing with the newer words; a conversation keeps the older
    /// ones above them.
    fn merged(&self, newer: Alert) -> Alert {
        match (self, newer) {
            (Alert::Message { ids: was, text: old, .. }, Alert::Message { ids, at, app, title, text, aumid }) => {
                let ids = was.iter().filter(|i| !ids.contains(i)).chain(&ids).copied().collect();
                Alert::Message { ids, at, app, title, text: together(old, &text), aumid }
            }
            (_, newer) => newer,
        }
    }
}

/// `old` and `new` one beneath the other. What gets too long goes from the
/// top, the newest message stays whole.
fn together(old: &str, new: &str) -> String {
    // Some apps send all of the conversation each time.
    if new.contains(old) {
        return new.into();
    }
    let mut kept = new.to_string();
    for line in old.lines().rev() {
        if kept.chars().count() + line.chars().count() > TOGETHER.0 || kept.lines().count() >= TOGETHER.1 {
            break;
        }
        kept = format!("{line}\n{kept}");
    }
    kept
}

const NORMAL: u8 = 3;

/// How things are when something comes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct World {
    /// Milliseconds, from anywhere.
    pub now: u64,
    /// Local minutes, as meetings count.
    pub minute: i64,
    /// Nobody has touched the PC for a while.
    pub away: bool,
    /// Something fills the screen, or it is being presented on.
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    alert: Alert,
    since: u64,
    until: Option<u64>,
    /// Its time was over, but nobody had been there to see it.
    unseen: bool,
}

/// What came while nobody could see it, for one sentence about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed {
    pub mails: usize,
    /// The agents that wait for an answer.
    pub waiting: Vec<String>,
    pub due: usize,
    pub others: usize,
}

#[derive(Default)]
pub struct Mind {
    shown: Option<Shown>,
    waiting: Vec<Alert>,
    held: Vec<Alert>,
    /// Put off by the user, and until when.
    later: Vec<(u64, Alert)>,
    /// Meetings joined or skipped: not a word about them any more.
    settled: HashSet<(i64, String)>,
    /// Approvals nobody has answered: what it said, when, and how often.
    asked: HashMap<String, (Alert, u64, u8)>,
    quiet_until: Option<u64>,
    /// Notifications that were too many to tell.
    passed: Vec<u32>,
}

impl Mind {
    pub fn shown(&self) -> Option<&Alert> {
        self.shown.as_ref().map(|s| &s.alert)
    }

    /// It has nothing to say, now or in a moment.
    pub fn idle(&self) -> bool {
        self.shown.is_none() && self.waiting.is_empty() && self.held.is_empty()
    }

    /// Approvals nobody has answered, the one it shows aside.
    pub fn unanswered(&self) -> usize {
        self.asked.keys().filter(|k| !matches!(self.shown(), Some(Alert::Approval { key, .. }) if key == *k)).count()
    }

    /// An app's own notification asks for an answer.
    pub fn asks_for_an_app(&self) -> bool {
        let by_app = |a: &Alert| matches!(a, Alert::Approval { aumid: Some(_), .. });
        self.asked.values().any(|(a, ..)| by_app(a)) || self.held.iter().any(by_app)
    }

    /// The user has looked at the list of notifications.
    pub fn list_seen(&mut self) {
        let shown = self.shown().cloned();
        self.asked.retain(|_, (a, ..)| Some(&*a) == shown.as_ref() || matches!(a, Alert::Approval { aumid: None, .. }));
    }

    pub fn is_quiet(&self, now: u64) -> bool {
        self.quiet_until.is_some_and(|t| now < t)
    }

    /// Nothing but meetings until `until`; `None` ends it.
    pub fn quiet(&mut self, until: Option<u64>) {
        self.quiet_until = until;
        if until.is_some() && self.shown.as_ref().is_some_and(|s| s.alert.rank() > 0) {
            self.shown = None;
        }
    }

    /// There is something to tell once someone can see it.
    pub fn holds(&self) -> bool {
        !self.held.is_empty() || (self.shown.is_none() && !self.waiting.is_empty())
    }

    fn hold(&mut self, a: Alert) {
        if matches!(a, Alert::Says { .. } | Alert::Battery { .. } | Alert::Chat(_)) {
            return;
        }
        match self.held.iter_mut().find(|h| h.same(&a)) {
            Some(h) => *h = h.merged(a),
            None => self.held.push(a),
        }
        if self.held.len() > MOST {
            let oldest = self.held.remove(0);
            self.passed.extend(oldest.ids());
        }
    }

    /// The notifications it won't tell any more, for the number on its desk.
    pub fn passed_over(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.passed)
    }

    /// Leaves the newest `FEW` messages of `all`.
    fn only_few(all: &mut Vec<Alert>, passed: &mut Vec<u32>) {
        let mut over = all.iter().filter(|a| !a.ids().is_empty()).count().saturating_sub(FEW);
        all.retain(|a| {
            let goes = over > 0 && !a.ids().is_empty();
            if goes {
                over -= 1;
                passed.extend(a.ids());
            }
            !goes
        });
    }

    /// Windows no longer has these: the user has seen to them. The one it
    /// shows stays, as some are only ever there for a moment.
    pub fn dealt_with(&mut self, gone: &HashSet<u32>) {
        let open = |a: &Alert| a.ids().is_empty() || a.ids().iter().any(|i| !gone.contains(i));
        self.waiting.retain(open);
        self.held.retain(open);
    }

    pub fn tell(&mut self, a: Alert, w: World) {
        if let Alert::Meeting { what, at, .. } = &a {
            if self.settled.contains(&(*at, what.clone())) {
                return;
            }
        } else if w.hidden || self.is_quiet(w.now) || (w.away && a.rank() >= NORMAL) {
            return self.hold(a);
        }
        if let Some(s) = self.shown.as_mut().filter(|s| s.alert.same(&a)) {
            let alert = s.alert.merged(a);
            *s = Shown { until: alert.stays().map(|t| w.now + t), alert, since: w.now, unseen: false };
            return;
        }
        match self.waiting.iter_mut().find(|h| h.same(&a)) {
            Some(h) => *h = h.merged(a),
            None => self.waiting.push(a),
        }
        self.advance(w);
        Self::only_few(&mut self.waiting, &mut self.passed);
    }

    /// Whether a meeting is no longer worth a word.
    fn over(a: &Alert, minute: i64) -> bool {
        matches!(a, Alert::Meeting { at, .. } if minute >= at + meeting::JOIN_AFTER)
    }

    /// Shows what matters most, if nothing more important is there.
    fn advance(&mut self, w: World) {
        self.waiting.retain(|a| !Self::over(a, w.minute));
        if self.shown.as_ref().is_some_and(|s| Self::over(&s.alert, w.minute)) {
            self.shown = None;
        }
        if w.hidden {
            return;
        }
        let Some(best) = (0..self.waiting.len()).min_by_key(|i| self.waiting[*i].rank()) else { return };
        if self.shown.as_ref().is_some_and(|s| s.alert.rank() <= self.waiting[best].rank()) {
            return;
        }
        let next = self.waiting.remove(best);
        // Interrupted: it says it again afterwards, but a greeting only when
        // there was no time to read it.
        if let Some(was) = self.shown.take()
            && !matches!(was.alert, Alert::Chat(_))
            && !(matches!(was.alert, Alert::Says { .. }) && w.now >= was.since + SAID)
        {
            // Before whatever else waits.
            self.waiting.insert(0, was.alert);
        }
        if let Alert::Approval { key, .. } = &next {
            let times = self.asked.get(key).map_or(0, |(_, _, n)| *n) + 1;
            self.asked.insert(key.clone(), (next.clone(), w.now, times));
        }
        self.shown = Some(Shown { until: next.stays().map(|t| w.now + t), since: w.now, unseen: false, alert: next });
    }

    /// Time has passed. `idle`: for how long nobody has touched the PC.
    pub fn tick(&mut self, w: World, idle: u64) {
        if let Some(s) = self.shown.as_mut().filter(|s| s.until.is_some_and(|t| w.now >= t)) {
            if idle >= w.now.saturating_sub(s.since) && !w.away {
                // It waits for someone to look.
                (s.unseen, s.until) = (true, Some(w.now + LOOK_AGAIN));
            } else if std::mem::take(&mut s.unseen) && !w.away {
                let read = if s.alert.ids().is_empty() { SEEN_FOR } else { s.alert.stays().unwrap_or(SEEN_FOR) };
                s.until = Some(w.now + read);
            } else if let Some(s) = self.shown.take()
                && w.away
            {
                self.hold(s.alert);
            }
        }
        let (due, later) = std::mem::take(&mut self.later).into_iter().partition(|(t, _)| w.now >= *t);
        self.later = later;
        for (_, a) in due {
            self.tell(a, w);
        }
        if self.quiet_until.is_some_and(|t| w.now >= t) {
            self.quiet_until = None;
        }
        let again: Vec<Alert> = self.asked.values().filter(|(_, at, times)| *times == 1 && w.now >= at + ASK_AGAIN).map(|(a, ..)| a.clone()).collect();
        for a in again {
            if self.shown() != Some(&a) {
                self.tell(a, w);
            }
        }
        self.advance(w);
    }

    /// The user is back, or the screen is free again. A few things are told
    /// one by one; of more there is one sentence, and the newest messages.
    pub fn back(&mut self, w: World) -> Option<Missed> {
        if w.hidden || w.away || self.is_quiet(w.now) {
            return None;
        }
        // What can be answered is told itself, not in a sentence with others.
        let (asks, mut held): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held).into_iter().partition(|a| matches!(a, Alert::Approval { ask: Some(_), .. }));
        asks.into_iter().for_each(|a| self.tell(a, w));
        held.retain(|a| !matches!(a, Alert::Finished { .. }) && !Self::over(a, w.minute));
        if held.len() <= FEW {
            held.into_iter().for_each(|a| self.tell(a, w));
            self.advance(w);
            return None;
        }
        let mut m = Missed::default();
        let mut news = Vec::new();
        for a in held {
            match a {
                Alert::Mail { .. } => {
                    m.mails += 1;
                    news.push(a);
                }
                Alert::Message { ref ids, .. } => {
                    m.others += ids.len();
                    news.push(a);
                }
                Alert::Approval { ref key, ref agent, .. } => {
                    m.waiting.push(agent.clone());
                    self.asked.insert(key.clone(), (a.clone(), w.now, 2));
                }
                Alert::Todo { .. } | Alert::Reminder { .. } | Alert::Timer { .. } => m.due += 1,
                _ => m.others += 1,
            }
        }
        m.waiting.sort();
        m.waiting.dedup();
        news.into_iter().for_each(|a| self.tell(a, w));
        self.advance(w);
        Some(m)
    }

    /// The user has answered what it shows.
    pub fn answered(&mut self, w: World) {
        if let Some(Shown { alert: Alert::Approval { key, .. }, .. }) = self.shown.take() {
            self.asked.remove(&key);
        }
        self.advance(w);
    }

    /// The same again in an hour.
    pub fn put_off(&mut self, w: World) {
        if let Some(a) = self.shown().cloned() {
            self.answered(w);
            self.later.push((w.now + LATER, a));
        }
    }

    /// Nobody can see it any more: what it shows is told afterwards.
    pub fn interrupted(&mut self) {
        match self.shown.take().map(|s| s.alert) {
            Some(a @ Alert::Meeting { .. }) => self.waiting.push(a),
            Some(a) => self.hold(a),
            None => {}
        }
    }

    /// Joined or skipped: this meeting is done with.
    pub fn settled(&mut self, w: World) {
        if let Some(Alert::Meeting { what, at, .. }) = self.shown() {
            let key = (*at, what.clone());
            self.settled.insert(key);
        }
        self.answered(w);
    }

    /// Only alerts that still matter stay.
    pub fn keep(&mut self, still: impl Fn(&Alert) -> bool, w: World) {
        self.asked.retain(|_, (a, ..)| still(a));
        self.waiting.retain(&still);
        self.held.retain(&still);
        self.later.retain(|(_, a)| still(a));
        self.shown.take_if(|s| !still(&s.alert));
        self.advance(w);
    }

    /// When to look again (ms).
    pub fn deadline(&self) -> Option<u64> {
        let again = self.asked.values().filter(|(_, _, n)| *n == 1).map(|(_, at, _)| at + ASK_AGAIN);
        again.chain(self.shown.as_ref().and_then(|s| s.until)).chain(self.later.iter().map(|(t, _)| *t)).chain(self.quiet_until).min()
    }

    /// The user reads it: it stays a little longer.
    pub fn linger(&mut self, now: u64) {
        if let Some(until) = self.shown.as_mut().and_then(|s| s.until.as_mut()) {
            *until = (*until).max(now + 3 * SECOND);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: World = World { now: 1_000_000, minute: 1000, away: false, hidden: false };

    #[test]
    fn small_talk_gives_way_to_everything_and_doesnt_come_back() {
        let mut m = Mind::default();
        m.tell(Alert::Chat(Talk::HowAreYou), HERE);
        assert_eq!(m.shown(), Some(&Alert::Chat(Talk::HowAreYou)));
        // Its answer stands in its place.
        m.tell(Alert::Chat(Talk::Glad), HERE);
        assert_eq!(m.shown(), Some(&Alert::Chat(Talk::Glad)));
        m.tell(mail("Ann"), HERE);
        assert_eq!(m.shown(), Some(&mail("Ann")));
        m.answered(HERE);
        assert!(m.shown().is_none() && m.idle());
        for w in [World { away: true, ..HERE }, World { hidden: true, ..HERE }] {
            m.tell(Alert::Chat(Talk::Water), w);
            assert!(m.idle() && m.back(HERE).is_none());
        }
    }

    #[test]
    fn with_nothing_to_say_it_soon_sits_down_again() {
        let mut m = Mind::default();
        m.tell(Alert::Chat(Talk::AllQuiet(None, 0)), HERE);
        m.tick(later(2_900), 0);
        assert!(m.shown().is_some());
        m.tick(later(3_010), 0);
        assert!(m.shown().is_none() && m.idle());
    }

    #[test]
    fn what_can_be_answered_is_told_itself_after_a_break() {
        let ask = |key: &str| Alert::Approval { key: key.into(), agent: "Claude".into(), about: "suite".into(), aumid: None, at_ms: 0, ask: Some(super::super::ask::tests::ask("ls", true)) };
        let mut m = Mind::default();
        let gone = World { away: true, ..HERE };
        m.tell(ask("ask:1"), gone);
        m.tell(mail("Ann"), gone);
        m.tell(ask("ask:2"), gone);
        m.back(HERE);
        assert_eq!(m.shown(), Some(&ask("ask:1")));
        // Answered in Claude Code meanwhile.
        m.keep(|a| *a != ask("ask:1"), HERE);
        assert_eq!(m.shown(), Some(&ask("ask:2")));
        m.answered(HERE);
        assert_eq!(m.shown(), Some(&mail("Ann")));
    }

    fn mail(from: &str) -> Alert {
        let id = from.bytes().fold(0, |n, b| n * 31 + u32::from(b));
        Alert::Mail { id, at: 1000, from: from.into(), text: "Hi".into(), aumid: "m".into(), app: "Mail".into() }
    }

    fn message(id: u32, title: &str, text: &str) -> Alert {
        Alert::Message { ids: vec![id], at: 1000, app: "Slack".into(), title: title.into(), text: text.into(), aumid: "s".into() }
    }

    fn text(m: &Mind) -> &str {
        match m.shown() {
            Some(Alert::Message { text, .. } | Alert::Mail { text, .. }) => text,
            _ => "",
        }
    }

    fn meeting(at: i64, step: Step) -> Alert {
        Alert::Meeting { what: "Review".into(), at, link: Some("https://zoom.us/j/1".into()), step }
    }

    fn approval(key: &str) -> Alert {
        Alert::Approval { key: key.into(), agent: "Claude".into(), about: "suite".into(), aumid: None, at_ms: 0, ask: None }
    }

    fn later(ms: u64) -> World {
        World { now: HERE.now + ms, ..HERE }
    }

    #[test]
    fn mails_that_come_together_are_told_one_after_the_other() {
        let mut m = Mind::default();
        m.tell(mail("Priya"), HERE);
        m.tell(mail("Amit"), later(10));
        assert_eq!(m.shown(), Some(&mail("Priya")));
        m.tick(later(9_000), 0);
        assert_eq!(m.shown(), Some(&mail("Priya")));
        m.tick(later(10_010), 0);
        assert_eq!(m.shown(), Some(&mail("Amit")));
        m.tick(later(20_020), 0);
        assert_eq!((m.shown(), m.holds()), (None, false), "seen, and done with");
    }

    #[test]
    fn one_conversation_is_one_message_with_all_its_words() {
        let mut m = Mind::default();
        m.tell(message(1, "Amit", "Hello"), HERE);
        m.tell(message(2, "Priya", "Lunch?"), HERE);
        m.tell(message(3, "Amit", "Are you there?"), later(5_000));
        assert_eq!(text(&m), "Hello\nAre you there?");
        m.tick(later(14_000), 0);
        assert_eq!(text(&m), "Hello\nAre you there?", "its time starts again");
        m.tick(later(15_010), 0);
        assert_eq!(text(&m), "Lunch?");
        // The whole conversation again, and one too long to keep.
        assert_eq!(together("Hello", "Hello\nYou"), "Hello\nYou");
        assert_eq!(together(&format!("{}\nlast", "x".repeat(400)), "new"), "last\nnew");
        assert_eq!(together(&"ok\n".repeat(20), "new"), format!("{}new", "ok\n".repeat(6)));
        // Without a name of its own each stands for itself.
        let mut m = Mind::default();
        m.tell(message(1, "", "One"), HERE);
        m.tell(message(2, "", "Two"), HERE);
        assert_eq!(text(&m), "One");
    }

    #[test]
    fn a_long_message_stays_as_long_as_it_takes_to_read() {
        assert_eq!(message(1, "Amit", "Hello").stays(), Some(10_000));
        let long = message(1, "Amit", &"word ".repeat(42)).stays().unwrap();
        assert!((15_000..25_000).contains(&long), "{long}");
        assert_eq!(message(1, "Amit", &"word ".repeat(400)).stays(), Some(25_000));
    }

    #[test]
    fn of_a_flood_the_newest_are_told_and_the_rest_counted() {
        let mut m = Mind::default();
        for i in 0..9 {
            m.tell(message(i, &format!("P{i}"), "Hi"), HERE);
        }
        // The first is shown, five wait.
        assert_eq!(m.passed_over(), [1, 2, 3]);
        assert!(m.passed_over().is_empty());
        m.answered(HERE);
        assert_eq!(m.shown(), Some(&message(4, "P4", "Hi")));
    }

    #[test]
    fn what_was_read_elsewhere_is_not_told_any_more() {
        let mut m = Mind::default();
        for a in [message(1, "Amit", "Hello"), message(2, "Priya", "Lunch?"), mail("Ann"), message(3, "Priya", "Now?")] {
            m.tell(a, HERE);
        }
        m.dealt_with(&HashSet::from([1, 2]));
        assert_eq!(text(&m), "Hello", "it is being read");
        m.answered(HERE);
        assert_eq!(text(&m), "Lunch?\nNow?", "one of them is still new");
        m.interrupted();
        m.dealt_with(&HashSet::from([2, 3]));
        m.back(HERE);
        assert_eq!(m.shown(), Some(&mail("Ann")));
    }

    #[test]
    fn a_meeting_interrupts_and_what_was_shown_comes_after() {
        let mut m = Mind::default();
        m.tell(mail("Priya"), HERE);
        m.tell(meeting(1005, Step::Soon), HERE);
        assert_eq!(m.shown(), Some(&meeting(1005, Step::Soon)));
        m.tell(mail("Amit"), HERE);
        assert_eq!(m.shown(), Some(&meeting(1005, Step::Soon)), "a mail can wait");
        m.tick(later(3_600_000 / 60), 0);
        assert!(matches!(m.shown(), Some(Alert::Meeting { .. })), "it stays until answered");
        m.answered(HERE);
        assert_eq!(m.shown(), Some(&mail("Priya")), "where it was");
        m.answered(HERE);
        assert_eq!(m.shown(), Some(&mail("Amit")));
    }

    #[test]
    fn a_greeting_that_was_read_does_not_come_back() {
        let hello = || Alert::Says { title: "Good morning".into(), text: String::new(), wave: true };
        for (after, again) in [(1_000, true), (SAID, false)] {
            let mut m = Mind::default();
            m.tell(hello(), HERE);
            let w = World { now: HERE.now + after, ..HERE };
            m.tell(meeting(1005, Step::Soon), w);
            m.answered(w);
            assert_eq!(m.shown() == Some(&hello()), again);
        }
    }

    #[test]
    fn a_meeting_goes_ten_minutes_after_its_start_and_once_joined_for_good() {
        let mut m = Mind::default();
        m.tell(meeting(1000, Step::Now), HERE);
        m.tick(World { minute: 1009, ..HERE }, 0);
        assert!(m.shown().is_some());
        m.tick(World { minute: 1010, ..HERE }, 0);
        assert_eq!(m.shown(), None);
        m.tell(meeting(1005, Step::Soon), HERE);
        m.answered(HERE);
        m.tell(meeting(1005, Step::Now), HERE);
        assert!(m.shown().is_some(), "\"at the start\" brings it back");
        m.settled(HERE);
        m.tell(meeting(1005, Step::Late), HERE);
        assert_eq!(m.shown(), None, "joined");
    }

    #[test]
    fn an_approval_is_asked_twice_and_then_only_counted() {
        let mut m = Mind::default();
        m.tell(approval("a"), HERE);
        m.tick(later(60_000), 0);
        assert_eq!((m.shown(), m.unanswered()), (None, 1));
        m.tick(later(299_000), 0);
        assert_eq!(m.shown(), None);
        m.tick(later(300_000), 0);
        assert_eq!(m.shown(), Some(&approval("a")));
        m.tick(later(360_000), 0);
        assert_eq!(m.shown(), None);
        m.tick(later(900_000), 0);
        assert_eq!((m.shown(), m.unanswered()), (None, 1), "no third time, but still a number");
    }

    #[test]
    fn an_approval_given_elsewhere_goes_away() {
        let mut m = Mind::default();
        m.tell(approval("a"), HERE);
        m.keep(|a| !matches!(a, Alert::Approval { key, .. } if key == "a"), HERE);
        assert_eq!((m.shown(), m.deadline(), m.unanswered()), (None, None, 0));
    }

    #[test]
    fn it_waits_with_it_until_someone_looks() {
        let mut m = Mind::default();
        m.tell(mail("Priya"), HERE);
        m.tick(later(10_000), 60_000);
        assert!(m.shown().is_some(), "nobody has touched the PC since");
        m.tick(later(13_000), 1_000);
        assert!(m.shown().is_some(), "somebody is there now");
        m.tick(later(22_900), 500);
        assert!(m.shown().is_some(), "with time to read it");
        m.tick(later(23_000), 500);
        assert_eq!((m.shown(), m.holds()), (None, false));
    }

    #[test]
    fn later_is_an_hour() {
        let mut m = Mind::default();
        let todo = Alert::Todo { text: "Rent".into(), key: 1 };
        m.tell(todo.clone(), HERE);
        m.put_off(HERE);
        m.tick(later(3_599_000), 0);
        assert_eq!(m.shown(), None);
        assert_eq!(m.deadline(), Some(HERE.now + 3_600_000));
        m.tick(later(3_600_000), 0);
        assert_eq!(m.shown(), Some(&todo));
    }

    #[test]
    fn what_a_full_screen_covers_is_told_again() {
        let hidden = World { hidden: true, ..HERE };
        let mut m = Mind::default();
        m.tell(mail("Priya"), HERE);
        m.interrupted();
        m.tick(World { now: HERE.now + 60_000, ..hidden }, 0);
        assert_eq!((m.shown(), m.holds()), (None, true));
        m.back(later(61_000));
        assert_eq!(m.shown(), Some(&mail("Priya")));
    }

    #[test]
    fn a_few_things_that_came_while_away_are_told_one_by_one() {
        let away = World { away: true, ..HERE };
        let todo = Alert::Todo { text: "Rent".into(), key: 1 };
        let mut m = Mind::default();
        for a in [mail("Priya"), mail("Amit"), todo.clone()] {
            m.tell(a, away);
        }
        m.tell(approval("a"), away);
        assert_eq!(m.shown(), Some(&approval("a")), "this can't wait");
        m.tick(World { now: HERE.now + 60_000, ..away }, 120_000);
        assert_eq!((m.shown(), m.holds()), (None, true));
        assert_eq!(m.back(away), None, "still away");
        assert_eq!(m.back(HERE), None);
        for a in [approval("a"), todo, mail("Priya"), mail("Amit")] {
            assert_eq!(m.shown(), Some(&a));
            m.answered(HERE);
        }
        assert!(m.idle());
    }

    #[test]
    fn of_many_things_there_is_a_sentence_and_the_newest_messages() {
        let away = World { away: true, ..HERE };
        let mut m = Mind::default();
        m.tell(mail("Priya"), away);
        for i in 1..=6 {
            m.tell(message(i, &format!("P{i}"), "Hi"), away);
        }
        m.tell(message(7, "P6", "Hello?"), away);
        m.tell(Alert::Todo { text: "Rent".into(), key: 1 }, away);
        let missed = m.back(HERE).expect("too many to tell each");
        assert_eq!(missed, Missed { mails: 1, waiting: vec![], due: 1, others: 7 });
        let hello = Alert::Says { title: "Welcome back".into(), text: String::new(), wave: true };
        m.tell(hello.clone(), HERE);
        assert_eq!(m.shown(), Some(&hello));
        let mut told = Vec::new();
        while m.shown().is_some() {
            m.answered(HERE);
            told.extend(m.shown().iter().flat_map(|a| a.ids().to_vec()));
        }
        let passed = m.passed_over();
        assert!(!told.contains(&2) || !passed.contains(&2));
        assert_eq!((told.len() + passed.len(), &told[told.len() - 2..]), (8, &[6, 7][..]), "none is lost");
        assert!(told.len() <= FEW + 2, "{told:?}");
    }

    #[test]
    fn a_single_thing_missed_is_told_as_itself() {
        let mut m = Mind::default();
        m.tell(mail("Priya"), World { hidden: true, ..HERE });
        assert_eq!(m.shown(), None);
        assert_eq!(m.back(HERE), None);
        assert_eq!(m.shown(), Some(&mail("Priya")));
    }

    #[test]
    fn quiet_lets_only_meetings_through_and_tells_the_rest_after() {
        let mut m = Mind::default();
        m.quiet(Some(HERE.now + 3_600_000));
        m.tell(mail("Priya"), HERE);
        m.tell(approval("a"), HERE);
        assert_eq!(m.shown(), None);
        m.tell(meeting(1005, Step::Soon), HERE);
        assert!(matches!(m.shown(), Some(Alert::Meeting { .. })));
        m.answered(HERE);
        assert_eq!(m.back(HERE), None);
        let after = later(3_600_000);
        m.tick(after, 0);
        assert_eq!((m.back(after), m.shown()), (None, Some(&approval("a"))));
        m.answered(after);
        assert_eq!(m.shown(), Some(&mail("Priya")));
    }

    #[test]
    fn a_meeting_during_a_full_screen_shows_afterwards_if_it_is_still_on() {
        let hidden = World { hidden: true, ..HERE };
        let mut m = Mind::default();
        m.tell(meeting(1002, Step::Soon), hidden);
        assert_eq!(m.shown(), None);
        m.back(World { minute: 1006, ..HERE });
        assert!(matches!(m.shown(), Some(Alert::Meeting { .. })));
        let mut m = Mind::default();
        m.tell(meeting(1002, Step::Soon), hidden);
        m.back(World { minute: 1012, ..HERE });
        assert_eq!(m.shown(), None);
    }
}
