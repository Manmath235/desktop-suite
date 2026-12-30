//! Which session of the Claude app a question belongs to. The app's
//! notification only says that Claude waits, so this looks at the times in the
//! app's own list of sessions: a session that waits has a turn open, and went
//! still when the question came. Only ids and times are read, nothing is kept,
//! and all that happens is that the session is opened.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::log;
use crate::search::running;

/// A session that went still this long before or after the question (ms) may
/// be the one, although no turn of it is noted as open.
const NEAR_MS: i64 = 2 * 60_000;
/// The most sessions looked at, the newest first, and the largest file.
const MOST: usize = 200;
const LARGEST: u64 = 8 * 1024 * 1024;

/// What a question is known by.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// When the app's notification came (Unix ms).
    At(i64),
    /// The name the hooks gave the session: `sha256(agent \0 session)`.
    Hook(String),
    /// Its own names: in the app, if it is one of the app's, and in Claude Code.
    Session { host: String, session: String },
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Record {
    session_id: String,
    cli_session_id: String,
    last_activity_at: Option<f64>,
    turn_open_at: Option<f64>,
    is_archived: bool,
}

/// `local_` and a UUID; nothing else may get into a link.
fn sound(id: &str) -> bool {
    id.strip_prefix("local_").is_some_and(|u| u.len() == 36 && u.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
}

pub fn hook_name(session: &str) -> Option<String> {
    let mut out = [0u8; 32];
    let said = [b"claude\0", session.as_bytes()].concat();
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &said, &mut out) }.ok().ok()?;
    Some(out.iter().map(|b| format!("{b:02x}")).collect())
}

/// The session that asked, if one of `all` can be it.
fn who<'a>(all: &'a [Record], asked: &Asked) -> Option<&'a str> {
    let sessions = || all.iter().filter(|r| !r.is_archived && sound(&r.session_id));
    let found = match asked {
        Asked::Session { host, .. } if sound(host) => return sessions().map(|r| r.session_id.as_str()).find(|id| id == host),
        Asked::Session { session, .. } => sessions().find(|r| !session.is_empty() && r.cli_session_id == *session),
        Asked::Hook(name) => sessions().find(|r| !r.cli_session_id.is_empty() && hook_name(&r.cli_session_id).as_ref() == Some(name)),
        Asked::At(at) => {
            let off = |r: &&Record| r.last_activity_at.map_or(i64::MAX, |t| (t as i64).saturating_sub(*at).saturating_abs());
            let open = sessions().filter(|r| r.turn_open_at.is_some_and(|t| t as i64 <= *at)).min_by_key(off);
            open.or_else(|| sessions().filter(|r| off(r) <= NEAR_MS).min_by_key(off))
        }
    };
    found.map(|r| r.session_id.as_str())
}

/// Where the app keeps its sessions: `<folder>\<account>\<workspace>\local_*.json`.
fn folder() -> Option<PathBuf> {
    let roaming = std::env::var_os("APPDATA").filter(|s| !s.is_empty())?;
    Some(PathBuf::from(roaming).join("Claude").join("claude-code-sessions"))
}

fn read(folder: &Path) -> Vec<Record> {
    let inside = |dir: PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut files: Vec<_> = inside(folder.to_path_buf())
        .flat_map(|a| inside(a.path()))
        .flat_map(|w| inside(w.path()))
        .filter(|f| f.file_name().to_str().is_some_and(|n| n.strip_suffix(".json").is_some_and(sound)))
        .filter_map(|f| {
            let m = f.metadata().ok().filter(|m| m.is_file() && m.len() <= LARGEST)?;
            Some((m.modified().ok()?, f.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.into_iter().take(MOST).filter_map(|(_, path)| serde_json::from_slice(&std::fs::read(path).ok()?).ok()).collect()
}

/// The app's own link to a session.
fn link(session: &str) -> String {
    format!("claude://claude.ai/epitaxy/{session}")
}

/// Whether the app `aumid` is Claude's own, not a page of a browser.
pub fn is_app(aumid: &str) -> bool {
    let id = aumid.to_ascii_lowercase();
    id.contains("claude") && !id.contains("_crx_")
}

/// Brings the app `aumid` to the front with the session that asked. When that
/// can't be told, `other` does what there is to do instead.
pub fn show(asked: Asked, aumid: Option<String>, other: impl FnOnce() + Send + 'static) {
    running::launch_in_background(move || {
        let all = folder().map(|f| read(&f)).unwrap_or_default();
        let Some(session) = who(&all, &asked) else {
            log::debug("robot: no session of Claude's fits the question");
            return other();
        };
        // The link alone may leave the app's window behind the others.
        if let Some(id) = aumid.or_else(|| crate::tools::installed("Claude", &crate::search::shell::app_list()).map(String::from)) {
            running::bring(&id, "Claude");
        }
        crate::controls::system::open(&link(session));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(n: u8, open: Option<i64>, last: i64) -> Record {
        Record {
            session_id: format!("local_{n:08x}-0000-4000-8000-000000000000"),
            cli_session_id: format!("cli-{n}"),
            last_activity_at: Some(last as f64),
            turn_open_at: open.map(|t| t as f64),
            is_archived: false,
        }
    }

    #[test]
    fn the_session_that_went_still_with_the_question_asked_it() {
        const AT: i64 = 1_800_000_000_000;
        let (waits, works, rests) = (record(1, Some(AT - 60_000), AT - 400), record(2, Some(AT - 90_000), AT + 45_000), record(3, None, AT - 100));
        let all = [works.clone(), rests.clone(), waits.clone()];
        assert_eq!(who(&all, &Asked::At(AT)), Some(waits.session_id.as_str()));
        // Its turn isn't noted as open: the one that was at work just then.
        assert_eq!(who(std::slice::from_ref(&rests), &Asked::At(AT)), Some(rests.session_id.as_str()));
        assert_eq!(who(&[rests], &Asked::At(AT + 3 * NEAR_MS)), None);
        // One whose turn began after the question can't have asked it.
        assert_eq!(who(&[record(4, Some(AT + 5_000), AT + 3 * NEAR_MS)], &Asked::At(AT)), None);
        assert_eq!(who(&[Record { is_archived: true, ..waits }], &Asked::At(AT)), None);
    }

    #[test]
    fn a_question_of_the_hooks_names_its_session() {
        // As hooks/asterdock-agent-hook.cjs makes it.
        let name = hook_name("cli-2").unwrap();
        assert_eq!(name.len(), 64);
        let all = [record(1, None, 0), record(2, None, 0)];
        assert_eq!(who(&all, &Asked::Hook(name)), Some(all[1].session_id.as_str()));
        let named = |host: &str, session: &str| who(&all, &Asked::Session { host: host.into(), session: session.into() });
        assert_eq!((named("", "cli-2"), named("", "")), (Some(all[1].session_id.as_str()), None));
        assert_eq!((named(&all[0].session_id, "cli-2"), named("calc.exe", "")), (Some(all[0].session_id.as_str()), None));
        assert_eq!(who(&all, &Asked::Hook("0".repeat(64))), None);
    }

    #[test]
    fn only_a_sound_id_gets_into_a_link() {
        assert!(sound("local_01234567-89ab-4cde-8f01-23456789abcd"));
        for bad in ["", "local_", "01234567-89ab-4cde-8f01-23456789abcd", "local_01234567-89ab-4cde-8f01-23456789ab/d", "local_01234567-89ab-4cde-8f01-23456789abcd?x"] {
            assert!(!sound(bad), "{bad}");
        }
        let bad = Record { session_id: "local_&calc".into(), ..record(1, Some(0), 0) };
        assert_eq!(who(&[bad], &Asked::At(1)), None);
        assert!(is_app("Claude_pzs8sxrjxfjjc!Claude") && !is_app("Chrome._crx_claude") && !is_app("Codex_x!App"));
    }

    /// Opens the session that is at work now, in the real app.
    #[test]
    #[ignore = "brings the Claude app to the front"]
    fn the_real_app_shows_the_session() {
        let now = chrono::Utc::now().timestamp_millis();
        let all = read(&folder().unwrap());
        println!("sessions {}, found {:?}", all.len(), who(&all, &Asked::At(now)).map(|s| &s[..14]));
        let (tx, rx) = std::sync::mpsc::channel();
        show(Asked::At(now), Some("Claude_pzs8sxrjxfjjc!Claude".into()), move || tx.send(()).unwrap());
        assert!(rx.recv_timeout(std::time::Duration::from_secs(4)).is_err(), "none was found");
    }
}
