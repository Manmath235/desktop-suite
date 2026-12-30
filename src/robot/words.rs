//! The words of the robot's messages, and what their buttons do.

use super::ask::{self, Ask, Does};
use super::mind::{Alert, Missed};
use crate::calendar::dates::Day;
use crate::calendar::meeting::Step;
use crate::calendar::words::DAY_MIN;
use crate::i18n::{tr, trf};
use crate::taskbar::clock::time_of;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Join,
    /// Told again when the meeting starts.
    AtStart,
    /// Not a word about this meeting any more.
    Skip,
    /// The app it came from.
    Open,
    /// Where the question can be answered; never answers it.
    Review,
    /// The answer to a question that is seen in full, this once.
    Allow,
    Deny,
    /// The to-do is ticked off.
    Done,
    /// The same again in an hour.
    Later,
    Close,
    /// Answers to its own small talk.
    Good,
    Tired,
    Stretch,
}

impl Button {
    pub fn label(self) -> &'static str {
        match self {
            Button::Join => tr("Join"),
            Button::AtStart => tr("At the start"),
            Button::Skip => tr("Skip"),
            Button::Open => tr("Open"),
            Button::Review => tr("Review"),
            Button::Allow => tr("Allow"),
            Button::Deny => tr("Deny"),
            Button::Done => tr("Done"),
            Button::Later => tr("Later"),
            Button::Close => tr("OK"),
            Button::Good => tr("Good"),
            Button::Tired => tr("Tired"),
            Button::Stretch => tr("Stretch"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Who it is from: an app, a coding agent or a part of this one.
    pub from: String,
    /// When it came; the robot fills it in.
    pub time: String,
    pub glyph: char,
    /// The app whose picture is shown instead of the glyph.
    pub app: Option<String>,
    pub title: String,
    /// What a coding agent would do, row by row.
    pub code: Vec<String>,
    pub text: String,
    /// The first one is what most people will want.
    pub buttons: Vec<Button>,
}

pub fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string()
}

fn starts(step: Step, at: i64, minute: i64) -> String {
    match (step, at - minute) {
        (Step::Late, d) => trf("They started {} minutes ago", &[&(-d).max(1)]),
        (_, 2..) => trf("Starts in {} minutes", &[&(at - minute)]),
        (_, 1) => tr("Starts in a minute").into(),
        _ => tr("Is starting now").into(),
    }
}

/// What the card for `a` says at `minute` (local minutes).
pub fn card(a: &Alert, minute: i64) -> Card {
    let app = |aumid: &str| (!aumid.is_empty()).then(|| aumid.to_string());
    let of = |from: &str, glyph: char, title: String, text: String, buttons: &[Button]| Card { from: from.trim().to_string(), time: String::new(), glyph, app: None, title, code: Vec::new(), text, buttons: buttons.to_vec() };
    match a {
        Alert::Meeting { what, at, link, step } => {
            let buttons: &[Button] = match (link, step) {
                (None, _) => &[Button::Close],
                (Some(_), Step::Soon) => &[Button::Join, Button::AtStart],
                _ => &[Button::Join, Button::Skip],
            };
            of(tr("Calendar"), if link.is_some() { '\u{E714}' } else { '\u{E787}' }, what.trim().to_string(), starts(*step, *at, minute), buttons)
        }
        Alert::Approval { agent, ask: Some(a), .. } => {
            let (code, fits) = ask::rows(&a.text);
            // Nobody should say yes to what they can't see.
            let whole = a.whole && fits;
            let (more, buttons): (_, &[Button]) = if whole { ("", &[Button::Allow, Button::Deny, Button::Review]) } else { (tr("There is more to it. Look at it in Claude first."), &[Button::Review, Button::Deny]) };
            Card { code, ..of(&join(&[agent, &a.project]), crate::agents::GLYPH, wants(agent, a), more.into(), buttons) }
        }
        Alert::Approval { agent, about, aumid, .. } => {
            Card { app: aumid.as_deref().and_then(app), ..of(agent, crate::agents::GLYPH, trf("{} needs your OK", &[agent]), about.clone(), &[Button::Review, Button::Later]) }
        }
        Alert::Battery { percent, minutes } => {
            of(tr("Battery"), '\u{E851}', trf("Battery is at {}%", &[percent]), trf("Your meeting is in {} minutes. Plug in.", &[minutes]), &[Button::Close])
        }
        Alert::Todo { text, .. } => of(tr("Todo"), '\u{E73A}', text.clone(), tr("Is due now").into(), &[Button::Done, Button::Later]),
        Alert::Reminder { what, when } => of(tr("Reminder"), '\u{E787}', what.clone(), when.clone(), &[Button::Close, Button::Later]),
        Alert::Timer { minutes } => of(tr("Timer"), '\u{E916}', tr("Time's up").into(), trf("Your {} minute timer", &[minutes]), &[Button::Close]),
        Alert::Chat(talk) => {
            let (title, text) = talk.words();
            of(tr("Robot"), '\u{E76E}', title, text, talk.buttons())
        }
        Alert::Says { title, text, .. } => of(tr("Robot"), '\u{E76E}', title.clone(), text.clone(), &[]),
        Alert::Mail { from, about, aumid, app: name, count } => {
            let (title, text) = match count {
                1 => (trf("{} mailed you", &[from]), about.clone()),
                n => (trf("{} new mails", &[n]), trf("The latest: {}", &[&join(&[from, about])])),
            };
            Card { app: app(aumid), ..of(name, '\u{E715}', title, text, &[Button::Open, Button::Later]) }
        }
        Alert::Message { app: name, title, text, aumid } => {
            // The app is named above it already.
            let said = first_line(text);
            let mut parts = [title.trim(), said.trim()].into_iter().filter(|p| !p.is_empty() && *p != name.trim());
            let (head, line) = (parts.next().unwrap_or(name).to_string(), parts.next().unwrap_or_default().to_string());
            Card { app: app(aumid), ..of(name, '\u{EA8F}', head, line, &[Button::Open, Button::Later]) }
        }
        Alert::Finished { agent, project } => of(agent, crate::agents::GLYPH, trf("{} is done", &[agent]), project.clone(), &[]),
    }
}

fn wants(agent: &str, a: &Ask) -> String {
    match a.does {
        Does::Runs => trf("{} wants to run this", &[&agent]),
        Does::Reads => trf("{} wants to read this file", &[&agent]),
        Does::Edits => trf("{} wants to change this file", &[&agent]),
        Does::Writes => trf("{} wants to write this file", &[&agent]),
        Does::Opens => trf("{} wants to open this page", &[&agent]),
        Does::Searches => trf("{} wants to search the web", &[&agent]),
        Does::Uses => trf("{} wants to use {}", &[&agent, &a.tool.rsplit("__").next().unwrap_or(&a.tool)]),
    }
}

/// The parts that say something, once each.
fn join(parts: &[&str]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for p in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out.join(" · ")
}

/// Everything that came in the meantime, in one sentence.
fn missed(m: &Missed) -> String {
    let mut parts = Vec::new();
    match m.mails {
        0 => {}
        1 => parts.push(tr("1 new mail").to_string()),
        n => parts.push(trf("{} new mails", &[&n])),
    }
    parts.extend(m.waiting.iter().map(|w| trf("{} is waiting for you", &[w])));
    match m.due {
        0 => {}
        1 => parts.push(tr("1 reminder").to_string()),
        n => parts.push(trf("{} reminders", &[&n])),
    }
    match m.others {
        0 => {}
        1 => parts.push(tr("1 other message").to_string()),
        n => parts.push(trf("{} other messages", &[&n])),
    }
    parts.join(", ")
}

/// Claude Code's settings were changed, or not.
pub fn switched(on: bool, done: bool) -> Alert {
    let (title, text) = match (on, done) {
        (true, true) => (tr("Ready"), tr("Claude Code's next question comes with Allow and Deny.")),
        (false, true) => (tr("Switched off"), tr("Claude Code's questions are answered in Claude again.")),
        _ => (tr("That didn't work"), tr("Claude Code's settings couldn't be changed.")),
    };
    Alert::Says { title: title.into(), text: text.into(), wave: false }
}

pub fn back(m: &Missed) -> Alert {
    Alert::Says { title: tr("Welcome back").into(), text: missed(m), wave: true }
}

/// The first words of the day. `starts`: when today's events still to come
/// begin (local minutes); `due`: how many to-dos are for today; `m`: what
/// came since yesterday.
pub fn hello(minute: i64, starts: &[i64], due: usize, m: Option<&Missed>) -> Alert {
    let title = match minute.rem_euclid(DAY_MIN) / 60 {
        4..12 => tr("Good morning"),
        12..17 => tr("Good afternoon"),
        _ => tr("Good evening"),
    };
    let mut parts = Vec::new();
    if let Some(first) = starts.iter().min() {
        let at = time_of(first.rem_euclid(DAY_MIN) as u16);
        parts.push(match starts.len() {
            1 => trf("1 event today, at {}.", &[&at]),
            n => trf("{} events today, the first at {}.", &[&n, &at]),
        });
    }
    match due {
        0 => {}
        1 => parts.push(tr("1 to-do is due today.").into()),
        n => parts.push(trf("{} to-dos are due today.", &[&n])),
    }
    parts.extend(m.map(|m| format!("{}.", missed(m))));
    if parts.is_empty() {
        parts.push(tr("I'll tell you when something needs you.").into());
    }
    Alert::Says { title: title.into(), text: parts.join(" "), wave: true }
}

/// The day `minute` is in, as a number that only grows.
pub fn day(minute: i64) -> i64 {
    Day::from_number(minute.div_euclid(DAY_MIN)).number()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meeting(step: Step, at: i64) -> Alert {
        Alert::Meeting { what: "Design review".into(), at, link: Some("https://zoom.us/j/1".into()), step }
    }

    #[test]
    fn a_meeting_says_how_long_until_it_starts() {
        let text = |step, at| card(&meeting(step, at), 1000).text;
        assert_eq!(text(Step::Soon, 1005), "Starts in 5 minutes");
        assert_eq!(text(Step::Soon, 1001), "Starts in a minute");
        assert_eq!(text(Step::Now, 1000), "Is starting now");
        assert_eq!(text(Step::Late, 995), "They started 5 minutes ago");
        assert_eq!(card(&meeting(Step::Soon, 1005), 1000).buttons, [Button::Join, Button::AtStart]);
        assert_eq!(card(&meeting(Step::Late, 995), 1000).buttons, [Button::Join, Button::Skip]);
    }

    #[test]
    fn mails_say_who_and_what() {
        let mail = |count| Alert::Mail { from: "Priya".into(), about: "Invoice".into(), aumid: String::new(), app: "Mail".into(), count };
        let one = card(&mail(1), 0);
        assert_eq!((one.title.as_str(), one.text.as_str()), ("Priya mailed you", "Invoice"));
        let three = card(&mail(3), 0);
        assert_eq!((three.title.as_str(), three.text.as_str()), ("3 new mails", "The latest: Priya · Invoice"));
    }

    #[test]
    fn a_message_doesnt_say_its_app_twice() {
        let m = |title: &str, text: &str| {
            let c = card(&Alert::Message { app: "Slack".into(), title: title.into(), text: text.into(), aumid: String::new() }, 0);
            format!("{}|{}", c.title, c.text)
        };
        assert_eq!(m("Amit", "\nHello\nthere"), "Amit|Hello");
        assert_eq!(m("Slack", "Hello"), "Hello|");
        assert_eq!(m("Hello", ""), "Hello|");
        assert_eq!(m("", ""), "Slack|");
    }

    #[test]
    fn coming_back_is_one_sentence() {
        let said = |m| match back(&m) {
            Alert::Says { text, .. } => text,
            _ => unreachable!(),
        };
        assert_eq!(said(Missed { mails: 4, waiting: vec!["Claude".into()], ..Missed::default() }), "4 new mails, Claude is waiting for you");
        assert_eq!(said(Missed { mails: 1, due: 2, others: 1, ..Missed::default() }), "1 new mail, 2 reminders, 1 other message");
    }

    #[test]
    fn the_first_words_of_the_day_say_what_is_ahead() {
        let said = |hour: i64, starts: &[i64], due| match hello(DAY_MIN * 20_000 + hour * 60, starts, due, None) {
            Alert::Says { title, text, .. } => format!("{title}|{text}"),
            _ => unreachable!(),
        };
        let at = DAY_MIN * 20_000 + 630;
        assert_eq!(said(9, &[at + 60, at], 0), format!("Good morning|2 events today, the first at {}.", time_of(630)));
        assert_eq!(said(13, &[at], 1), format!("Good afternoon|1 event today, at {}. 1 to-do is due today.", time_of(630)));
        assert_eq!(said(20, &[], 0), "Good evening|I'll tell you when something needs you.");
    }
}
