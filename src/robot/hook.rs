//! The entry in Claude Code's own settings that makes it ask the robot, too.
//! Only the switch in the settings puts it there or takes it away. The file as
//! it was before stays beside it, and everything else in it is left as it is.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::de::{Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;
use serde_json::{Value, json};

use super::ask::FLAG;
use super::pipe::News;
use crate::events::{AppEvent, EventSender};
use crate::log;

const EVENT: &str = "PermissionRequest";
/// Claude Code ends the question after this long (seconds).
const LONGEST: u32 = 600;

fn file() -> Option<PathBuf> {
    let set = |k: &str| std::env::var_os(k).filter(|s| !s.is_empty()).map(PathBuf::from);
    Some(set("CLAUDE_CONFIG_DIR").or_else(|| Some(set("USERPROFILE")?.join(".claude")))?.join("settings.json"))
}

fn is_ours(hook: &Value) -> bool {
    let program = hook["command"].as_str().and_then(|c| c.rsplit(['\\', '/']).next());
    program.is_some_and(|p| p.eq_ignore_ascii_case("asterdock.exe")) && hook["args"] == json!([FLAG])
}

/// An object as it is written: its order, and the words of what is in it.
#[derive(Default)]
struct Written(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Written {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Written, D::Error> {
        struct Parts;
        impl<'de> Visitor<'de> for Parts {
            type Value = Written;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Written, A::Error> {
                let mut all = Vec::new();
                while let Some(e) = m.next_entry()? {
                    all.push(e);
                }
                Ok(Written(all))
            }
        }
        d.deserialize_map(Parts)
    }
}

impl Serialize for Written {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(k, v)| (k, v)))
    }
}

impl Written {
    fn get<T: for<'a> Deserialize<'a>>(&self, key: &str) -> Result<Option<T>, ()> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| serde_json::from_str(v.get()).map_err(|_| ())).transpose()
    }

    /// Puts it where it was, or last; `None` takes it away.
    fn set(&mut self, key: &str, v: Option<&impl Serialize>, depth: usize) -> Option<()> {
        let at = self.0.iter().position(|(k, _)| k == key);
        match (v, at) {
            (Some(v), at) => {
                // As deep in as it will stand.
                let text = serde_json::to_string_pretty(v).ok()?.replace('\n', &format!("\n{}", "  ".repeat(depth)));
                let v = RawValue::from_string(text).ok()?;
                match at {
                    Some(i) => self.0[i].1 = v,
                    None => self.0.push((key.into(), v)),
                }
            }
            (None, Some(i)) => {
                self.0.remove(i);
            }
            (None, None) => {}
        }
        Some(())
    }
}

/// The settings `old` with our entry for `exe`, or without one; `None`: they
/// aren't as we know them, and stay as they are.
fn changed(old: &str, exe: Option<&str>) -> Option<String> {
    let mut all: Written = serde_json::from_str(old).ok()?;
    let mut hooks: Written = all.get("hooks").ok()?.unwrap_or_default();
    let was: Vec<Value> = hooks.get(EVENT).ok()?.unwrap_or_default();
    let mut groups: Vec<Value> = Vec::new();
    for mut g in was.iter().cloned() {
        let list = g.get_mut("hooks").and_then(Value::as_array_mut);
        let ours_only = list.is_some_and(|l| {
            let n = l.len();
            l.retain(|h| !is_ours(h));
            l.is_empty() && n > 0
        });
        if !ours_only {
            groups.push(g);
        }
    }
    if let Some(exe) = exe {
        groups.push(json!({ "hooks": [{ "type": "command", "command": exe, "args": [FLAG], "timeout": LONGEST }] }));
    }
    if groups == was {
        return Some(old.into());
    }
    hooks.set(EVENT, Some(&groups).filter(|g| !g.is_empty()), 2)?;
    all.set("hooks", Some(&hooks).filter(|h| !h.0.is_empty()), 1)?;
    Some(serde_json::to_string_pretty(&all).ok()? + "\n")
}

/// Whether our entry is there, whatever program it starts.
fn has_ours(text: &str) -> bool {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{FEFF}')).unwrap_or_default();
    let groups = v["hooks"][EVENT].as_array();
    groups.is_some_and(|g| g.iter().any(|g| g["hooks"].as_array().is_some_and(|l| l.iter().any(is_ours))))
}

/// Its words; `None`: there is no file.
fn read(file: &Path) -> Result<Option<String>, String> {
    match std::fs::read(file) {
        Ok(raw) => Ok(Some(String::from_utf8(raw).map_err(|_| "not text".to_string())?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn write(file: &Path, exe: Option<&str>) -> Result<(), String> {
    let old = read(file)?;
    if old.is_none() && (exe.is_none() || !file.parent().is_some_and(Path::is_dir)) {
        // Nothing to take away; or Claude Code was never here.
        return if exe.is_none() { Ok(()) } else { Err("Claude Code has no settings here".into()) };
    }
    let was = old.as_deref().unwrap_or_default().trim_start_matches('\u{FEFF}');
    let was = if was.trim().is_empty() { "{}" } else { was };
    // Never the file's words in the log.
    let new = changed(was, exe).ok_or("they aren't as we know them")?;
    if new == was {
        return Ok(());
    }
    // It may be a link to where it really is.
    let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let beside = |end: &str| file.with_file_name(format!("settings.json.asterdock-{end}"));
    let io = |e: std::io::Error| e.to_string();
    if let Some(old) = &old {
        std::fs::write(beside("backup"), old).map_err(io)?;
    }
    let tmp = beside("new");
    std::fs::write(&tmp, new).and_then(|_| std::fs::rename(&tmp, &file)).map_err(io)
}

fn set(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    write(&file().ok_or("no home folder")?, on.then(|| exe.to_string_lossy()).as_deref())
}

/// When the program is taken off this PC.
pub fn remove() {
    if let Err(e) = set(false) {
        log::debug(&format!("Claude Code's settings weren't changed: {e}"));
    }
}

/// The user has turned the switch.
pub fn switch(on: bool, tx: EventSender) {
    // No test may touch the settings of whoever runs it.
    if cfg!(test) {
        return;
    }
    // Turned again meanwhile: the last one counts.
    static WANTED: AtomicBool = AtomicBool::new(false);
    static ONE: Mutex<()> = Mutex::new(());
    WANTED.store(on, Ordering::SeqCst);
    std::thread::spawn(move || {
        let _one = ONE.lock();
        let on = WANTED.load(Ordering::SeqCst);
        let done = set(on);
        if let Err(e) = &done {
            log::debug(&format!("Claude Code's settings weren't changed: {e}"));
        }
        tx.send(AppEvent::Question(News::Switched { on, done: done.is_ok() }));
    });
}

/// The program may have moved since: an entry that is there follows it. One
/// that isn't stays away.
pub fn follow() {
    if cfg!(test) {
        return;
    }
    std::thread::spawn(|| {
        let there = file().and_then(|f| read(&f).ok().flatten()).is_some_and(|t| has_ours(&t));
        if there {
            let _ = set(true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Apps\AsterDock\AsterDock.exe";

    #[test]
    fn our_entry_comes_and_goes_and_the_rest_stays() {
        let all = [
            "{}\n",
            "{\n  \"outputStyle\": \"x\",\n  \"hooks\": {\n    \"Stop\": [{ \"hooks\": [  ] }]\n  },\n  \"a\": 1.50\n}\n",
        ];
        for was in all {
            let on = changed(was, Some(EXE)).unwrap();
            assert!(has_ours(&on) && !has_ours(was));
            assert_eq!(changed(&on, Some(EXE)).unwrap(), on, "never twice");
            assert_eq!(changed(&on, None).unwrap(), was, "word for word");
            let moved = changed(&on, Some(r"D:\AsterDock.exe")).unwrap();
            assert_eq!((moved.matches("--ask").count(), moved.matches("D:").count()), (1, 1));
        }
        // Others that hear of the same questions.
        let other = json!({ "type": "command", "command": "node", "args": ["other.cjs"] });
        let was = json!({ "hooks": { EVENT: [{ "matcher": "Bash", "hooks": [other] }, { "matcher": "Read", "hooks": [] }] } });
        let on = changed(&was.to_string(), Some(EXE)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&on).unwrap()["hooks"][EVENT].as_array().unwrap().len(), 3);
        assert_eq!(serde_json::from_str::<Value>(&changed(&on, None).unwrap()).unwrap(), was);
        for odd in [json!([]), json!({ "hooks": [] }), json!({ "hooks": { EVENT: {} } })] {
            assert_eq!(changed(&odd.to_string(), Some(EXE)), None);
        }
    }

    #[test]
    fn the_file_keeps_its_order_and_a_copy() {
        let dir = std::env::temp_dir().join(format!("asterdock-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, text) = (dir.join("settings.json"), "{\n  \"z\": 1,\n  \"a\": {\n    \"y\": true,\n    \"b\": \"é\"\n  }\n}\n");
        assert!(write(&dir.join("none").join("settings.json"), Some(EXE)).is_err(), "no Claude Code here");
        std::fs::write(&file, text).unwrap();
        write(&file, Some(EXE)).unwrap();
        assert!(has_ours(&read(&file).unwrap().unwrap()));
        let copy = || std::fs::read_to_string(dir.join("settings.json.asterdock-backup")).unwrap();
        assert_eq!(copy(), text);
        write(&file, Some(EXE)).unwrap();
        assert_eq!(copy(), text, "nothing to change");
        write(&file, None).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "as it was");
        std::fs::write(&file, "{ broken").unwrap();
        assert!(write(&file, Some(EXE)).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
