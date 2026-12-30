//! What a Windows notification is to the robot: a mail, a question from a
//! coding agent, or something it only counts. Windows doesn't say which app
//! writes mails, so it goes by the app's name.

use crate::config::RobotCfg;

/// Words in the names of mail apps. A mail page in a browser's tab comes
/// under the browser's name, and can't be told from its other pages.
const MAIL: [&str; 9] = ["mail", "outlook", "thunderbird", "em client", "spark", "superhuman", "hey", "post box", "postbox"];
/// Coding agents with a desktop app.
const AGENTS: [&str; 3] = ["claude", "codex", "chatgpt"];
/// An agent's notice with one of these waits for an answer; one with one of
/// `OVER` says it is done.
const WAITS: [&str; 9] = ["permission", "approv", "waiting", "needs", "your input", "allow", "confirm", "question", "respond"];
const OVER: [&str; 6] = ["finished", "completed", "complete", "is done", "ready for review", "is ready"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mail,
    /// An agent waits for an answer.
    Asks,
    /// An agent has finished.
    Done,
    /// Worth getting up for, and shown as it is.
    Message,
    Counted,
}

fn has_word(name: &str, words: &[&str]) -> bool {
    let name = name.to_lowercase();
    let parts: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    words.iter().any(|w| parts.contains(w) || (w.len() >= 4 && !w.contains(' ') && parts.iter().any(|p| p.ends_with(w))) || (w.contains(' ') && name.contains(w)))
}

pub fn is_agent(app: &str) -> bool {
    has_word(app, &AGENTS)
}

fn listed(list: &[String], app: &str) -> bool {
    list.iter().any(|a| a.eq_ignore_ascii_case(app))
}

/// Whether it gets up for `app` at all.
pub fn rises(app: &str, cfg: &RobotCfg) -> bool {
    !listed(&cfg.fewer_apps, app) && (listed(&cfg.more_apps, app) || has_word(app, &MAIL) || is_agent(app))
}

/// The two lists after `app` was switched `on` or off.
pub fn switched(cfg: &RobotCfg, app: &str, on: bool) -> (Vec<String>, Vec<String>) {
    let without = |list: &[String]| -> Vec<String> { list.iter().filter(|a| !a.eq_ignore_ascii_case(app)).cloned().collect() };
    let (mut more, mut fewer) = (without(&cfg.more_apps), without(&cfg.fewer_apps));
    if rises(app, &RobotCfg { more_apps: more.clone(), fewer_apps: fewer.clone(), ..cfg.clone() }) != on {
        if on { &mut more } else { &mut fewer }.push(app.to_string());
    }
    (more, fewer)
}

pub fn kind(app: &str, title: &str, body: &str, cfg: &RobotCfg) -> Kind {
    if !rises(app, cfg) {
        return Kind::Counted;
    }
    let said = format!("{title}\n{body}").to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| said.contains(w));
    match (is_agent(app), has_word(app, &MAIL)) {
        (true, _) if says(&WAITS) => Kind::Asks,
        (true, _) if says(&OVER) => Kind::Done,
        (_, true) => Kind::Mail,
        _ => Kind::Message,
    }
}

/// What an agent's notice is about: its title, unless that is only the
/// agent's name.
pub fn about(app: &str, title: &str, body: &str) -> String {
    let title = title.trim();
    if title.is_empty() || title.eq_ignore_ascii_case(app) { super::words::first_line(body) } else { title.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_apps_go_by_their_names() {
        let cfg = RobotCfg::default();
        for app in ["Outlook", "Outlook (new)", "Mail", "Gmail", "Proton Mail", "Thunderbird", "Mozilla Thunderbird", "eM Client"] {
            assert_eq!(kind(app, "Priya", "Invoice", &cfg), Kind::Mail, "{app}");
        }
        for app in ["Slack", "Microsoft Teams", "WhatsApp", "Google Chrome", "TE Work Tracker", "They", "Mailing"] {
            assert_eq!(kind(app, "Priya", "Hello", &cfg), Kind::Counted, "{app}");
        }
    }

    #[test]
    fn an_agent_asks_or_is_done() {
        let cfg = RobotCfg::default();
        assert_eq!(kind("Claude", "suite", "Claude needs your permission to use Bash", &cfg), Kind::Asks);
        assert_eq!(kind("Claude", "suite", "Claude is waiting for your input", &cfg), Kind::Asks);
        assert_eq!(kind("Claude", "suite", "Task finished", &cfg), Kind::Done);
        assert_eq!(kind("Claude", "suite", "Hello", &cfg), Kind::Message);
        assert_eq!(kind("Slack", "Amit", "I need your approval", &cfg), Kind::Counted, "not an agent");
        assert_eq!(about("Claude", "Claude", "\nIt waits"), "It waits");
        assert_eq!(about("Claude", "suite", "It waits"), "suite");
    }

    #[test]
    fn the_user_has_the_last_word_on_every_app() {
        let mut cfg = RobotCfg::default();
        (cfg.more_apps, cfg.fewer_apps) = switched(&cfg, "Slack", true);
        assert_eq!((cfg.more_apps.len(), cfg.fewer_apps.len()), (1, 0));
        assert_eq!(kind("Slack", "Amit", "Hello", &cfg), Kind::Message);
        (cfg.more_apps, cfg.fewer_apps) = switched(&cfg, "slack", false);
        assert_eq!((cfg.more_apps.len(), cfg.fewer_apps.len()), (0, 0), "back to how it was");
        (cfg.more_apps, cfg.fewer_apps) = switched(&cfg, "Gmail", false);
        assert_eq!(kind("Gmail", "Priya", "Invoice", &cfg), Kind::Counted);
        (cfg.more_apps, cfg.fewer_apps) = switched(&cfg, "Gmail", true);
        assert_eq!(cfg, RobotCfg::default());
    }
}
