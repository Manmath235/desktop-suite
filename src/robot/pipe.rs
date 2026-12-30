//! The way between a question of Claude Code's (`ask`) and the robot: a named
//! pipe of this user's, on this PC only. Both ends are this same program, and
//! each makes sure of it. Whoever gives no answer in time just hangs up.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT, PeekNamedPipe,
};
use windows::core::{HSTRING, Result, w};

use super::ask::{Answer, Ask};
use crate::events::{AppEvent, EventSender};
use crate::log;

/// The most questions at once, and the longest one.
const MOST: u32 = 16;
const LONGEST: usize = 64 * 1024;
/// How often a question looks whether whoever asked is still there.
const LOOK: Duration = Duration::from_millis(400);
const AGAIN: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub enum News {
    Asked { id: u64, ask: Ask, reply: Sender<Answer> },
    /// It was answered elsewhere, or is no longer asked.
    Gone(u64),
    /// Claude Code's settings were changed, or couldn't be.
    Switched { on: bool, done: bool },
}

fn own_exe() -> Option<String> {
    crate::sys::exe_path(std::process::id()).map(|p| p.to_lowercase())
}

/// Whether process `pid` is this very program.
fn is_us(pid: u32) -> bool {
    own_exe().is_some_and(|own| crate::sys::exe_path(pid).is_some_and(|p| p.to_lowercase() == own))
}

/// Another name for every copy of the program.
fn name() -> Option<String> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, own_exe()?.as_bytes(), &mut out) }.ok().ok()?;
    let short: String = out[..8].iter().map(|b| format!("{b:02x}")).collect();
    Some(format!(r"\\.\pipe\AsterDock.Questions.{short}"))
}

/// Takes questions until it is dropped.
pub struct Server {
    stop: Arc<AtomicBool>,
    name: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Whoever waits for a question gets this one.
        let _ = open(&self.name);
    }
}

/// Only who made it may use it.
struct Lock(PSECURITY_DESCRIPTOR);

impl Lock {
    fn new() -> Result<Lock> {
        let mut d = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:P(A;;GA;;;OW)"), SDDL_REVISION_1, &mut d, None)? };
        Ok(Lock(d))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

fn make(name: &str, lock: &Lock, first: bool) -> Result<File> {
    let how = if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
    let who = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: lock.0.0, bInheritHandle: false.into() };
    let kind = PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    let h = unsafe { CreateNamedPipeW(&HSTRING::from(name), PIPE_ACCESS_DUPLEX | how, kind, MOST, 1024, LONGEST as u32, 0, Some(&who)) };
    if h.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(unsafe { File::from_raw_handle(h.0) })
}

fn handle(f: &File) -> HANDLE {
    HANDLE(f.as_raw_handle())
}

impl Server {
    pub fn start(tx: EventSender) -> Option<Server> {
        let name = name()?;
        let lock = Lock::new().inspect_err(|e| log::debug(&format!("robot: no way for questions: {e}"))).ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let (ends, called) = (stop.clone(), name.clone());
        let lock = SendLock(lock);
        std::thread::Builder::new()
            .name("robot-questions".into())
            .spawn(move || {
                let lock = lock;
                // If somebody else has the name, they'd get the questions. The
                // one before this may need a moment to let go of it.
                let mut next = (0..10).find_map(|_| make(&called, &lock.0, true).ok().or_else(|| {
                    std::thread::sleep(AGAIN);
                    None
                }));
                if next.is_none() {
                    return log::debug("robot: questions can't be taken, the name is in use");
                }
                while !ends.load(Ordering::SeqCst) {
                    let Some(pipe) = next.take().or_else(|| make(&called, &lock.0, false).ok()) else {
                        // All are in use.
                        std::thread::sleep(AGAIN);
                        continue;
                    };
                    // Dropped just now: nobody would end the wait.
                    if ends.load(Ordering::SeqCst) {
                        break;
                    }
                    let came = unsafe { ConnectNamedPipe(handle(&pipe), None).is_ok() || GetLastError() == ERROR_PIPE_CONNECTED };
                    if !came || ends.load(Ordering::SeqCst) {
                        continue;
                    }
                    let (tx, ends) = (tx.clone(), ends.clone());
                    let _ = std::thread::Builder::new().name("robot-question".into()).spawn(move || take(pipe, &tx, &ends));
                }
            })
            .ok()?;
        Some(Server { stop, name })
    }
}

/// A security descriptor is plain memory of the process.
struct SendLock(Lock);
unsafe impl Send for SendLock {}

/// One question, from its words to its answer.
fn take(mut pipe: File, tx: &EventSender, ends: &AtomicBool) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut pid = 0;
    if unsafe { GetNamedPipeClientProcessId(handle(&pipe), &mut pid) }.is_err() || !is_us(pid) {
        return log::debug("robot: a question from another program was turned away");
    }
    let mut said = vec![0; LONGEST];
    let Ok(n) = pipe.read(&mut said) else { return };
    let Ok(ask) = serde_json::from_slice::<Ask>(&said[..n]) else { return };
    let (reply, answer) = channel();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    tx.send(AppEvent::Question(News::Asked { id, ask, reply }));
    loop {
        match answer.recv_timeout(LOOK) {
            Ok(a) => {
                let _ = pipe.write_all(if a == Answer::Allow { b"allow" } else { b"deny" }).and_then(|_| pipe.sync_all());
                return;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let there = unsafe { PeekNamedPipe(handle(&pipe), None, 0, None, None, None) }.is_ok();
        if !there || ends.load(Ordering::SeqCst) {
            return tx.send(AppEvent::Question(News::Gone(id)));
        }
    }
}

fn open(name: &str) -> std::io::Result<File> {
    // Whoever is at the other end learns who we are, but can't act as us.
    OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION.0).open(name)
}

/// A question that was asked, still without an answer.
pub struct Asked(File);

impl Asked {
    /// Waits for it; `None`: there won't be one.
    pub fn answer(mut self) -> Option<Answer> {
        let mut said = [0; 16];
        let n = self.0.read(&mut said).ok()?;
        match &said[..n] {
            b"allow" => Some(Answer::Allow),
            b"deny" => Some(Answer::Deny),
            _ => None,
        }
    }
}

/// Asks the running copy of this program; `None`: it isn't there.
pub fn ask(a: &Ask) -> Option<Asked> {
    let name = name()?;
    let mut pipe = (0..5).find_map(|_| match open(&name) {
        Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
            std::thread::sleep(AGAIN);
            None
        }
        other => Some(other),
    })?.ok()?;
    let mut pid = 0;
    unsafe { GetNamedPipeServerProcessId(handle(&pipe), &mut pid) }.ok()?;
    if !is_us(pid) {
        return None;
    }
    pipe.write_all(&serde_json::to_vec(a).ok()?).ok()?;
    Some(Asked(pipe))
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::HWND;

    use super::super::ask::tests::ask as question;
    use super::*;

    /// With a real Claude Code: this one is the robot, the next one the hook.
    #[test]
    #[ignore = "waits for questions, NP_ANSWER=allow|deny answers them"]
    fn live_answers() {
        let (tx, rx) = EventSender::new(HWND::default());
        let _server = Server::start(tx).unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(std::env::var("NP_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(20));
        let mut open = Vec::new();
        while std::time::Instant::now() < end {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(AppEvent::Question(News::Asked { id, ask, reply })) => {
                    println!("asked {id}: {:?} {} whole={} in {} host={}", ask.does, ask.text, ask.whole, ask.project, ask.host);
                    match std::env::var("NP_ANSWER").as_deref() {
                        Ok("allow") => reply.send(Answer::Allow).unwrap(),
                        Ok("deny") => reply.send(Answer::Deny).unwrap(),
                        _ => open.push(reply),
                    }
                }
                Ok(AppEvent::Question(News::Gone(id))) => println!("gone {id}"),
                _ => {}
            }
        }
    }

    #[test]
    #[ignore = "reads a question of Claude Code's from its input"]
    fn live_hook() {
        super::super::ask::run();
    }

    /// One test: there is one pipe for the whole program.
    #[test]
    fn a_question_gets_its_own_answer_or_none() {
        assert!(ask(&question("ls", true)).is_none(), "nobody is there");
        let (tx, rx) = EventSender::new(HWND::default());
        let server = Server::start(tx).unwrap();
        let up = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            make(&name().unwrap(), &Lock::new().unwrap(), true).is_err()
        });
        assert!(up, "nobody else can take them now");
        let next = || match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(AppEvent::Question(n)) => n,
            other => panic!("{other:?}"),
        };
        let (a, b, c) = (ask(&question("one", true)).unwrap(), ask(&question("two", false)).unwrap(), ask(&question("three", true)).unwrap());
        let mut came = Vec::new();
        for _ in 0..3 {
            let News::Asked { id, ask, reply } = next() else { panic!() };
            came.push((ask.text.clone(), id, reply));
        }
        let of = |t: &str| came.iter().find(|x| x.0 == t).unwrap();
        of("two").2.send(Answer::Deny).unwrap();
        of("one").2.send(Answer::Allow).unwrap();
        assert_eq!((a.answer(), b.answer()), (Some(Answer::Allow), Some(Answer::Deny)));
        // Answered in Claude Code itself.
        let id = of("three").1;
        drop(c);
        assert!(matches!(next(), News::Gone(i) if i == id));
        // The robot goes while something is asked.
        let d = ask(&question("four", true)).unwrap();
        let News::Asked { reply, .. } = next() else { panic!() };
        drop((server, reply));
        assert_eq!(d.answer(), None);
        std::thread::sleep(Duration::from_millis(300));
        assert!(ask(&question("five", true)).is_none(), "nobody is there any more");
    }
}
