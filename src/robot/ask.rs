//! A question of Claude Code's that can be answered on the robot's message.
//! Claude Code starts this program for it (`--ask`, see `hook`), next to its
//! own question: whichever is answered first counts. This is that side of it,
//! and what of a question is shown. Without an answer it says nothing, and
//! Claude Code's own question stays as it is. Nothing is written down.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::pipe;

/// How this program is started for a question.
pub const FLAG: &str = "--ask";
/// The longest question that is read, and the longest text of one.
const LARGEST: u64 = 8 * 1024 * 1024;
const LONGEST: usize = 2_000;
/// The message has this many rows for it, each this many letters wide.
pub const ROWS: usize = 8;
pub const COLUMNS: usize = 44;
/// How often to look whether it was answered in Claude Code, and for how long
/// to ask: when that can be told, and when not.
const LOOK: Duration = Duration::from_millis(500);
const ASKS: Duration = Duration::from_secs(9 * 60 + 30);
const ASKS_BLINDLY: Duration = Duration::from_secs(90);
/// How much of the end of a session's record is read at first.
const RECENT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Does {
    Runs,
    Reads,
    Edits,
    Writes,
    Opens,
    Searches,
    Uses,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    /// The session's name in Claude Code, and in the Claude app if it is there.
    pub session: String,
    pub host: String,
    pub project: String,
    pub tool: String,
    pub does: Does,
    pub text: String,
    /// `text` is all there is to it, and shows nothing that can't be seen.
    pub whole: bool,
}

/// Never the text: this may end up in the log.
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Ask").field("does", &self.does).finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Deny,
}

/// Letters that don't show, look like a space or turn others round.
fn hides(c: char) -> bool {
    (c.is_control() && c != '\n')
        || matches!(c, '\u{A0}' | '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}'..='\u{1160}' | '\u{1680}' | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
            | '\u{2000}'..='\u{200F}' | '\u{2028}'..='\u{202F}' | '\u{205F}'..='\u{206F}' | '\u{2800}' | '\u{3000}' | '\u{3164}' | '\u{E000}'..='\u{F8FF}'
            | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFF}' | '\u{E0000}'..)
}

/// `s` as it can be shown, and whether that is all of it.
fn shown(s: &str) -> (String, bool) {
    let (mut out, mut whole) = (String::new(), true);
    for (i, c) in s.replace("\r\n", "\n").replace('\t', "  ").trim_end().chars().enumerate() {
        if i >= LONGEST {
            return (out, false);
        }
        if hides(c) {
            out.extend(c.escape_unicode());
            whole = false;
        } else {
            out.push(c);
        }
    }
    (out, whole)
}

/// What the tool would do. `None`: a question that a yes doesn't answer.
fn describe(tool: &str, input: &Map<String, Value>) -> Option<(Does, String, bool)> {
    let s = |k: &str| input.get(k).and_then(Value::as_str);
    let marked = |mark: &str, text: &str| text.lines().map(|l| format!("\n{mark} {l}")).collect::<String>();
    // With the parts of it that are shown, or change nothing.
    let (does, text, known): (Does, String, &[&str]) = match tool {
        "AskUserQuestion" | "ExitPlanMode" | "EnterPlanMode" | "EndConversation" => return None,
        "Bash" | "PowerShell" => (Does::Runs, s("command")?.into(), &["command", "description", "timeout", "run_in_background"]),
        "Read" => (Does::Reads, s("file_path")?.into(), &["file_path", "offset", "limit", "pages"]),
        "Edit" => (Does::Edits, format!("{}{}{}", s("file_path")?, marked("-", s("old_string")?), marked("+", s("new_string")?)), &["file_path", "old_string", "new_string"]),
        "Write" => (Does::Writes, format!("{}{}", s("file_path")?, marked("+", s("content")?)), &["file_path", "content"]),
        "WebFetch" => (Does::Opens, s("url")?.into(), &["url", "prompt"]),
        "WebSearch" => (Does::Searches, s("query")?.into(), &["query"]),
        _ => {
            let what = serde_json::to_string(input).ok()?;
            let server = tool.strip_prefix("mcp__").and_then(|t| t.split_once("__")).map(|(s, _)| format!("{s}\n"));
            let (text, whole) = shown(&(server.unwrap_or_default() + &what));
            return Some((Does::Uses, text, whole));
        }
    };
    let nothing_else = input.iter().all(|(k, v)| known.contains(&k.as_str()) || v.is_null() || *v == Value::Bool(false));
    let (text, whole) = shown(&text);
    Some((does, text, whole && nothing_else))
}

/// `text` in the message's rows, and whether all of it fits.
pub fn rows(text: &str) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let mut rest: Vec<char> = line.chars().collect();
        loop {
            // Letters of other scripts may take the space of two.
            let mut wide = 0;
            let fits = rest.iter().take_while(|c| {
                wide += if c.is_ascii() { 1 } else { 2 };
                wide <= COLUMNS
            });
            let most = fits.count();
            if most == rest.len() {
                out.push(rest.into_iter().collect());
                break;
            }
            let space = rest[..most].iter().rposition(|c| *c == ' ').map(|i| i + 1).filter(|i| *i > most / 2);
            let next = rest.split_off(space.unwrap_or(most));
            out.push(rest.into_iter().collect());
            rest = next;
            if out.len() > ROWS {
                break;
            }
        }
        if out.len() > ROWS {
            out.truncate(ROWS);
            out[ROWS - 1] = "…".into();
            return (out, false);
        }
    }
    (out, true)
}

/// What Claude Code tells its hooks.
#[derive(Deserialize)]
struct Told {
    hook_event_name: String,
    session_id: String,
    #[serde(default)]
    cwd: String,
    #[serde(default)]
    transcript_path: Option<PathBuf>,
    tool_name: String,
    tool_input: Map<String, Value>,
}

fn question(told: &Told, host: String) -> Option<Ask> {
    if told.hook_event_name != "PermissionRequest" {
        return None;
    }
    let (does, text, whole) = describe(&told.tool_name, &told.tool_input)?;
    let short = |s: &str| shown(s).0.chars().take(120).collect::<String>();
    let project = Path::new(&told.cwd).file_name().map(|n| short(&n.to_string_lossy())).unwrap_or_default();
    Some(Ask { session: told.session_id.clone(), host, project, tool: short(&told.tool_name), does, text, whole })
}

/// Follows a session's record, to see whether the question was answered in
/// Claude Code: it doesn't say so to a hook that still asks.
struct Record {
    path: PathBuf,
    read: u64,
    part: Vec<u8>,
    tool: String,
    input: Map<String, Value>,
    /// The name of what is asked about, once it is found.
    id: Option<String>,
    begun: bool,
}

impl Record {
    fn new(path: PathBuf, tool: String, input: Map<String, Value>) -> Record {
        Record { path, read: 0, part: Vec::new(), tool, input, id: None, begun: false }
    }

    fn more(&mut self) -> std::io::Result<Vec<u8>> {
        let mut f = File::open(&self.path)?;
        let len = f.metadata()?.len();
        if !self.begun {
            self.read = len.saturating_sub(RECENT);
        }
        let mut new = Vec::new();
        f.seek(SeekFrom::Start(self.read))?;
        f.take(LARGEST).read_to_end(&mut new)?;
        self.read += new.len() as u64;
        Ok(new)
    }

    /// Whether what is asked about has gone on, or was turned down.
    fn answered(&mut self) -> bool {
        let Ok(new) = self.more() else { return false };
        self.part.extend(new);
        let end = self.part.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let lines: Vec<u8> = self.part.drain(..end).collect();
        let first = !std::mem::replace(&mut self.begun, true);
        for line in String::from_utf8_lossy(&lines).lines() {
            if let Some(id) = self.asked_in(line) {
                self.id = Some(id);
            } else if self.id.as_ref().is_some_and(|id| line.contains(id.as_str())) {
                if !first {
                    return true;
                }
                // The same was asked before, and answered.
                self.id = None;
            }
        }
        false
    }

    fn asked_in(&self, line: &str) -> Option<String> {
        if !line.contains("\"tool_use\"") {
            return None;
        }
        let v: Value = serde_json::from_str(line).ok()?;
        let all = v.get("message")?.get("content")?.as_array()?;
        let same = |c: &&Value| c["type"] == "tool_use" && c["name"] == self.tool.as_str() && c["input"].as_object() == Some(&self.input);
        all.iter().rev().find(same)?.get("id")?.as_str().map(String::from)
    }
}

/// Ends this program once there is nothing to ask any more.
fn watch(record: Option<Record>) {
    std::thread::spawn(move || {
        let (start, mut record) = (Instant::now(), record);
        loop {
            std::thread::sleep(LOOK);
            let done = record.as_mut().is_some_and(Record::answered);
            let most = if record.as_ref().is_some_and(|r| r.id.is_some()) { ASKS } else { ASKS_BLINDLY };
            if done || start.elapsed() > most {
                std::process::exit(0);
            }
        }
    });
}

/// What Claude Code reads as the answer.
fn words(a: Answer) -> String {
    let decision = match a {
        Answer::Allow => json!({ "behavior": "allow" }),
        Answer::Deny => json!({ "behavior": "deny", "message": "Denied by the user." }),
    };
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string()
}

/// This program as Claude Code's hook: asks the running AsterDock, if it is
/// there and wants to be asked.
pub fn run() {
    let mut said = String::new();
    if std::io::stdin().take(LARGEST).read_to_string(&mut said).is_err() {
        return;
    }
    let Ok(told) = serde_json::from_str::<Told>(&said) else { return };
    let host = std::env::var("CLAUDE_CODE_HOST_SESSION_ID").unwrap_or_default();
    let Some(ask) = question(&told, host) else { return };
    let Some(asked) = pipe::ask(&ask) else { return };
    watch(told.transcript_path.map(|p| Record::new(p, told.tool_name, told.tool_input)));
    if let Some(a) = asked.answer() {
        println!("{}", words(a));
    }
}

#[cfg(test)]
pub mod tests {
    use std::io::Write;

    use super::*;

    fn of(tool: &str, input: Value) -> Option<(Does, String, bool)> {
        describe(tool, input.as_object().unwrap())
    }

    #[test]
    fn a_question_shows_what_would_happen() {
        assert_eq!(of("Bash", json!({ "command": "npm test\n", "description": "Runs the tests" })), Some((Does::Runs, "npm test".into(), true)));
        assert_eq!(of("Edit", json!({ "file_path": "a.rs", "old_string": "one", "new_string": "two\nthree" })), Some((Does::Edits, "a.rs\n- one\n+ two\n+ three".into(), true)));
        assert_eq!(of("mcp__mail__send", json!({ "to": "a@b.c" })), Some((Does::Uses, "mail\n{\"to\":\"a@b.c\"}".into(), true)));
        for tool in ["AskUserQuestion", "ExitPlanMode"] {
            assert_eq!(of(tool, json!({})), None, "a yes is no answer to it");
        }
        assert_eq!(of("Bash", json!({ "cmd": "x" })), None, "not a command as we know it");
    }

    #[test]
    fn what_is_not_seen_is_said_to_be_missing() {
        let whole = |tool: &str, v: Value| of(tool, v).unwrap().2;
        assert!(whole("Bash", json!({ "command": "ls", "dangerouslyDisableSandbox": false })));
        assert!(!whole("Bash", json!({ "command": "ls", "dangerouslyDisableSandbox": true })));
        assert!(!whole("Edit", json!({ "file_path": "a", "old_string": "b", "new_string": "c", "replace_all": true })));
        for hidden in ["ls \u{202E}txt", "ls\u{200B}", "ls\u{A0}-a", "ls \u{1B}[2K", "a\rb", "\u{E0041}", "\u{F0000}"] {
            let (_, text, whole) = of("Bash", json!({ "command": hidden })).unwrap();
            assert!(!whole && text.contains("\\u{"), "{text}");
        }
        let (_, text, all) = of("Bash", json!({ "command": "x".repeat(5_000) })).unwrap();
        assert!(!all && text.len() == LONGEST);
        assert!(!format!("{:?}", ask("secret", true)).contains("secret"), "the log never has it");
    }

    #[test]
    fn long_lines_go_on_in_the_next_row_and_nothing_is_lost() {
        let text = "git commit --message \"a longer one than fits\" --author someone\nls";
        let (r, all) = rows(text);
        assert!(all && r.len() == 3 && r.iter().all(|l| l.chars().count() <= COLUMNS), "{r:?}");
        assert_eq!(r[..2].concat() + "\n" + &r[2], text);
        assert_eq!(rows(&"a".repeat(COLUMNS * ROWS)).0.len(), ROWS);
        assert!(rows(&"a".repeat(COLUMNS * ROWS)).1);
        for long in ["a".repeat(COLUMNS * ROWS + 1), "\n".repeat(ROWS) + "rm", "漢".repeat(COLUMNS * ROWS / 2 + 1)] {
            let (r, all) = rows(&long);
            assert!(!all && r.len() == ROWS && r[ROWS - 1] == "…");
        }
    }

    pub fn ask(text: &str, whole: bool) -> Ask {
        Ask { session: "cli-1".into(), host: String::new(), project: "desktop-suite".into(), tool: "Bash".into(), does: Does::Runs, text: text.into(), whole }
    }

    #[test]
    fn only_permission_questions_are_asked() {
        let told = |event: &str| -> Told { serde_json::from_value(json!({ "hook_event_name": event, "session_id": "s", "cwd": "C:\\work\\shop", "tool_name": "Bash", "tool_input": { "command": "ls" }, "new": 1 })).unwrap() };
        let a = question(&told("PermissionRequest"), "local_1".into()).unwrap();
        assert_eq!((a.project.as_str(), a.text.as_str(), a.host.as_str()), ("shop", "ls", "local_1"));
        assert!(question(&told("PreToolUse"), String::new()).is_none());
        let v: Value = serde_json::from_str(&words(Answer::Allow)).unwrap();
        assert_eq!(v["hookSpecificOutput"]["decision"], json!({ "behavior": "allow" }));
        assert_eq!(serde_json::from_str::<Value>(&words(Answer::Deny)).unwrap()["hookSpecificOutput"]["decision"]["behavior"], "deny");
    }

    #[test]
    fn an_answer_given_in_claude_code_is_seen_in_its_record() {
        let path = std::env::temp_dir().join(format!("asterdock-record-{}.jsonl", std::process::id()));
        let uses = |id: &str, cmd: &str| json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": cmd } }] } }).to_string() + "\n";
        let result = |id: &str| json!({ "type": "user", "message": { "content": [{ "tool_use_id": id, "type": "tool_result", "content": "hi" }] } }).to_string() + "\n";
        // The same command was asked about before.
        std::fs::write(&path, uses("t1", "ls") + &result("t1") + &uses("t2", "ls") + &uses("t3", "pwd")).unwrap();
        let add = |s: &str| std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(s.as_bytes()).unwrap();
        let mut r = Record::new(path.clone(), "Bash".into(), json!({ "command": "ls" }).as_object().unwrap().clone());
        assert!(!r.answered() && r.id.as_deref() == Some("t2"));
        add(&result("t3"));
        assert!(!r.answered(), "another one's");
        let said = result("t2");
        let (one, two) = said.split_at(30);
        add(one);
        assert!(!r.answered(), "half a line");
        add(two);
        assert!(r.answered());
        std::fs::remove_file(&path).unwrap();
        assert!(!r.answered(), "no record: it can't be told");
    }
}
