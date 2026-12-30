//! What a Windows notification is to the robot: a mail, a question from a
//! coding agent, any other message, or, from the apps the user has turned off
//! for it, something it only counts. What is turned off in Windows never gets
//! here (notifications::windows_settings). Windows doesn't say which app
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
    /// Shown as it is.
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

/// Whether it gets up for `app` at all: unless the user has said no.
pub fn rises(app: &str, cfg: &RobotCfg) -> bool {
    !cfg.fewer_apps.iter().any(|a| a.eq_ignore_ascii_case(app))
}

/// The apps it only counts after `app` was switched `on` or off.
pub fn switched(cfg: &RobotCfg, app: &str, on: bool) -> Vec<String> {
    let others = cfg.fewer_apps.iter().filter(|a| !a.eq_ignore_ascii_case(app)).cloned();
    others.chain((!on).then(|| app.to_string())).collect()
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

/// All that an agent's notice says, without the agent's name.
pub fn about(app: &str, title: &str, body: &str) -> String {
    super::words::lines(app, title, body).join("\n")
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
            assert_eq!(kind(app, "Priya", "Hello", &cfg), Kind::Message, "{app}");
        }
    }

    #[test]
    fn an_agent_asks_or_is_done() {
        let cfg = RobotCfg::default();
        assert_eq!(kind("Claude", "suite", "Claude needs your permission to use Bash", &cfg), Kind::Asks);
        assert_eq!(kind("Claude", "suite", "Claude is waiting for your input", &cfg), Kind::Asks);
        assert_eq!(kind("Claude", "suite", "Task finished", &cfg), Kind::Done);
        assert_eq!(kind("Claude", "suite", "Hello", &cfg), Kind::Message);
        assert_eq!(kind("Slack", "Amit", "I need your approval", &cfg), Kind::Message, "not an agent");
        assert_eq!(about("Claude", "Claude", "\nIt waits"), "It waits");
        assert_eq!(about("Claude", "suite", "It waits"), "suite\nIt waits");
    }

    #[test]
    fn the_user_has_the_last_word_on_every_app() {
        let mut cfg = RobotCfg::default();
        for app in ["Slack", "Gmail"] {
            cfg.fewer_apps = switched(&cfg, app, false);
            assert_eq!(kind(app, "Priya", "Invoice", &cfg), Kind::Counted);
        }
        cfg.fewer_apps = switched(&cfg, "slack", true);
        assert_eq!(cfg.fewer_apps, ["Gmail"], "in any case");
        cfg.fewer_apps = switched(&cfg, "Gmail", true);
        assert_eq!(cfg, RobotCfg::default());
    }
}
