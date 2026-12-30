//! What the robot says of its own accord, and its answers: a break after a long
//! stretch of work, how the day looks, how the user is. Seldom, and only while
//! nothing else is to be said. No windows and no clock here.

use super::words::Button;
use crate::calendar::words::DAY_MIN;
use crate::i18n::{tr, trf};
use crate::taskbar::clock::time_of;

const MINUTE: u64 = 60_000;
/// Its first words of this kind come this long after it is there.
const FIRST: u64 = 12 * MINUTE;
/// Between two of them, and as much again at most, as it likes.
const BETWEEN: u64 = 35 * MINUTE;
const MORE: u32 = 25 * MINUTE as u32;
/// Working for this long without a pause calls for one.
const LONG: u64 = 55 * MINUTE;
/// Away for at least this long: it is glad to see the user again.
pub const GONE_MS: u64 = 15 * MINUTE;
/// The hour from which it is late, until the morning.
const LATE: i64 = 22;
const EARLY: i64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talk {
    HowAreYou,
    /// Minutes worked without a pause.
    Break(u32),
    Water,
    /// To-dos that are open.
    Todos(usize),
    Late,
    Back,
    /// Its answers.
    Glad,
    Rest,
    Better,
    /// Clicked with nothing new to show: how things are. The next event today
    /// (local minutes) and how many to-dos are open.
    AllQuiet(Option<i64>, usize),
}

impl Talk {
    pub fn words(self) -> (String, String) {
        let of = |title: &str, text: &str| (title.to_string(), text.to_string());
        match self {
            Talk::HowAreYou => of(tr("How is it going?"), tr("Just checking in on you.")),
            Talk::Break(m) => (tr("Time for a break?").into(), trf("You have been working for {} minutes. Stretch with me.", &[&m])),
            Talk::Water => of(tr("I'm having a coffee"), tr("Get yourself some water, too.")),
            Talk::Todos(1) => of(tr("1 to-do is open"), tr("Shall we get it done?")),
            Talk::Todos(n) => (trf("{} to-dos are open", &[&n]), tr("Shall we look at them?").into()),
            Talk::Late => of(tr("It is getting late"), tr("The rest can wait until tomorrow.")),
            Talk::Back => of(tr("Welcome back"), tr("Nothing happened while you were away.")),
            Talk::Glad => of(tr("Glad to hear it"), tr("Keep it up!")),
            Talk::Rest => of(tr("Take five minutes"), tr("I'll keep an eye on your messages.")),
            Talk::Better => of(tr("Much better!"), tr("Back to work, then.")),
            Talk::AllQuiet(next, todos) => {
                let mut parts = Vec::new();
                if let Some(at) = next {
                    parts.push(trf("Your next event is at {}.", &[&time_of(at.rem_euclid(DAY_MIN) as u16)]));
                }
                match todos {
                    0 => {}
                    1 => parts.push(tr("1 to-do is open.").into()),
                    n => parts.push(trf("{} to-dos are open.", &[&n])),
                }
                if parts.is_empty() {
                    parts.push(tr("I'll tell you when something needs you.").into());
                }
                (tr("All quiet").into(), parts.join(" "))
            }
        }
    }

    pub fn buttons(self) -> &'static [Button] {
        match self {
            Talk::HowAreYou => &[Button::Good, Button::Tired],
            Talk::Break(_) => &[Button::Stretch, Button::Close],
            Talk::Todos(_) => &[Button::Open, Button::Close],
            Talk::Water | Talk::Late => &[Button::Close],
            _ => &[],
        }
    }

    /// What it says when `b` is pressed on this.
    pub fn answer(self, b: Button) -> Option<Talk> {
        match b {
            Button::Good => Some(Talk::Glad),
            Button::Tired => Some(Talk::Rest),
            Button::Stretch => Some(Talk::Better),
            _ => None,
        }
    }
}

/// How things are when it might say something.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    /// Milliseconds, from anywhere.
    pub now: u64,
    /// Local minutes.
    pub minute: i64,
    pub todos: usize,
}

pub struct Chat {
    /// Not before this.
    next: u64,
    /// Since when the user has been at work without a pause.
    works_since: Option<u64>,
    turn: usize,
    /// The evening it said that it is late.
    late: Option<i64>,
}

impl Chat {
    pub fn new(now: u64) -> Chat {
        Chat { next: now + FIRST, works_since: None, turn: 0, late: None }
    }

    /// The user is at work, or takes a pause.
    pub fn works(&mut self, now: u64, on: bool) {
        self.works_since = if on { self.works_since.or(Some(now)) } else { None };
    }

    /// It has just said something else: small talk comes later.
    pub fn hush(&mut self, now: u64) {
        self.next = self.next.max(now + 5 * MINUTE);
    }

    /// What it says now, if anything. `any`: a number under the one given.
    pub fn next(&mut self, f: Facts, mut any: impl FnMut(u32) -> u32) -> Option<Talk> {
        if f.now < self.next {
            return None;
        }
        self.next = f.now + BETWEEN + u64::from(any(MORE));
        let worked = self.works_since.map_or(0, |t| f.now - t);
        if worked >= LONG {
            self.works_since = Some(f.now);
            return Some(Talk::Break((worked / MINUTE) as u32));
        }
        let (hour, evening) = (f.minute.rem_euclid(DAY_MIN) / 60, (f.minute - EARLY * 60).div_euclid(DAY_MIN));
        if !(EARLY..LATE).contains(&hour) {
            // Once an evening; after that it doesn't disturb.
            return (self.late.replace(evening) != Some(evening)).then_some(Talk::Late);
        }
        self.turn += 1;
        Some(match self.turn % 3 {
            1 => Talk::HowAreYou,
            2 if f.todos > 0 => Talk::Todos(f.todos),
            _ => Talk::Water,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: i64 = DAY_MIN * 20_000 + 12 * 60;

    #[test]
    fn it_speaks_seldom_and_not_twice_the_same() {
        let (mut c, mut said) = (Chat::new(0), Vec::new());
        for m in 0..6 * 60 {
            let now = m * MINUTE;
            // A pause every half an hour.
            c.works(now, m % 30 != 0);
            if let Some(t) = c.next(Facts { now, minute: NOON + m as i64, todos: 2 }, |n| n / 2) {
                said.push((m, t));
            }
        }
        assert_eq!(said[0], (12, Talk::HowAreYou));
        assert!((5..=9).contains(&said.len()), "{said:?}");
        assert!(said.windows(2).all(|w| w[1].0 - w[0].0 >= 35 && w[1].1 != w[0].1), "{said:?}");
        assert!(said.iter().any(|(_, t)| *t == Talk::Todos(2)));
    }

    #[test]
    fn a_long_stretch_of_work_calls_for_a_break() {
        let mut c = Chat::new(0);
        c.works(0, true);
        let at = |m: u64| Facts { now: m * MINUTE, minute: NOON, todos: 0 };
        assert_eq!(c.next(at(12), |_| 0), Some(Talk::HowAreYou));
        assert_eq!(c.next(at(40), |_| 0), None);
        assert_eq!(c.next(at(61), |_| 0), Some(Talk::Break(61)));
        assert!(!matches!(c.next(at(100), |_| 0), Some(Talk::Break(_))), "counted anew");
        // Something important came just before.
        c.hush(200 * MINUTE);
        assert_eq!(c.next(at(204), |_| 0), None);
    }

    #[test]
    fn it_says_once_an_evening_that_it_is_late() {
        let mut c = Chat::new(0);
        let mut at = |h: u64, hour: i64| c.next(Facts { now: h * 60 * MINUTE, minute: DAY_MIN * 20_000 + hour * 60, todos: 0 }, |_| 0);
        assert_eq!(at(1, 22), Some(Talk::Late));
        assert_eq!(at(2, 23), None);
        assert_eq!(at(4, 25), None, "past midnight it is the same evening");
        assert_eq!(at(25, 46), Some(Talk::Late));
    }

    #[test]
    fn every_question_has_an_answer() {
        for t in [Talk::HowAreYou, Talk::Break(60), Talk::Water, Talk::Todos(1), Talk::Todos(3), Talk::Late, Talk::Back, Talk::Glad, Talk::Rest, Talk::Better, Talk::AllQuiet(Some(NOON), 2), Talk::AllQuiet(None, 0)] {
            let (title, text) = t.words();
            assert!(!title.is_empty() && !text.is_empty());
            for b in t.buttons() {
                assert_eq!(t.answer(*b).is_some(), matches!(b, Button::Good | Button::Tired | Button::Stretch));
            }
        }
    }
}
