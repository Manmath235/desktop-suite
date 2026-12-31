//! Reads the notifications Windows holds, if the user lets it (Windows'
//! Settings, Privacy & security, Notifications). Runs on its own thread; the
//! UI gets the full list as `AppEvent::Notifications` whenever it changes.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use super::store::NotifItem;
use crate::events::{AppEvent, EventSender};
use crate::log;

/// Fallback poll period when Windows won't send change events to this app.
const POLL_MS: u64 = 3000;
/// 100 ns ticks between 1601-01-01 and 1970-01-01.
const EPOCH_DIFF_TICKS: i64 = 116_444_736_000_000_000;

/// A WinRT `DateTime` (100 ns since 1601) as Unix milliseconds.
pub fn winrt_time_to_unix_ms(universal: i64) -> i64 {
    (universal - EPOCH_DIFF_TICKS) / 10_000
}

/// A toast's text lines as (title, body): the first line, then the rest.
pub fn split_text(lines: &[String]) -> (String, String) {
    let mut it = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
    let title = it.next().unwrap_or_default().to_string();
    let body = it.collect::<Vec<_>>().join("\n");
    (title, body)
}

enum Cmd {
    /// Island visible and not paused (poll) or not (sleep).
    Active(bool),
    Refresh,
    Dismiss(u32),
    DismissAll,
    /// The tab was switched off. Windows' change events hold a sender too, so
    /// the channel doesn't end by itself.
    Stop,
}

/// Handle to the listener thread; dropping it stops the thread.
pub struct Listener {
    cmd: Sender<Cmd>,
}

impl Listener {
    pub fn start(tx: EventSender) -> Listener {
        let (cmd, rx) = channel();
        let refresh = cmd.clone();
        let spawned = std::thread::Builder::new().name("notifications".into()).spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            if let Err(e) = run(&tx, &rx, refresh) {
                log::debug(&format!("notifications listener stopped: {e}"));
            }
        });
        if let Err(e) = spawned {
            log::debug(&format!("notifications thread failed to start: {e}"));
        }
        Listener { cmd }
    }

    pub fn set_active(&self, on: bool) {
        let _ = self.cmd.send(Cmd::Active(on));
    }

    pub fn dismiss(&self, id: u32) {
        let _ = self.cmd.send(Cmd::Dismiss(id));
    }

    pub fn dismiss_all(&self) {
        let _ = self.cmd.send(Cmd::DismissAll);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.cmd.send(Cmd::Stop);
    }
}

fn run(tx: &EventSender, rx: &Receiver<Cmd>, refresh: Sender<Cmd>) -> windows::core::Result<()> {
    let l = UserNotificationListener::Current()?;
    let status = l.RequestAccessAsync()?.join()?;
    if status != UserNotificationListenerAccessStatus::Allowed {
        tx.send(AppEvent::NotificationAccess(false));
        return Ok(());
    }
    tx.send(AppEvent::NotificationAccess(true));
    // Change events are the cheap path; many desktop apps don't get them,
    // so fall back to polling while the island is on screen.
    let handler = TypedEventHandler::new(move |_, _| {
        let _ = refresh.send(Cmd::Refresh);
        Ok(())
    });
    let events = l.NotificationChanged(&handler).ok();
    serve(&l, tx, rx, events.is_some());
    if let Some(token) = events {
        let _ = l.RemoveNotificationChanged(token);
    }
    Ok(())
}

/// Keeps the UI's list up to date until the handle is dropped.
fn serve(l: &UserNotificationListener, tx: &EventSender, rx: &Receiver<Cmd>, events: bool) {
    log::debug(&format!("notifications: change events {}", if events { "on" } else { "off, polling" }));
    let mut active = true;
    let mut last = 0u64;
    let mut known = Known::new();
    let mut cleared = Cleared::default();
    let mut send = |l: &UserNotificationListener, known: &mut Known, cleared: &Cleared| match read_all(l, known) {
        Ok(all) => {
            let items = cleared.others(all);
            let h = digest(&items);
            if h != last {
                last = h;
                tx.send(AppEvent::Notifications(items));
            }
        }
        Err(e) => log::debug(&format!("notifications read failed: {e}")),
    };
    send(l, &mut known, &cleared);
    while let Some(cmd) = next(rx, (active && !events).then_some(Duration::from_millis(POLL_MS))) {
        match cmd {
            Cmd::Active(on) => {
                active = on;
                if !on {
                    continue;
                }
            }
            Cmd::Dismiss(id) => {
                cleared.add(&known, |k| k == id);
                if let Err(e) = l.RemoveNotification(id) {
                    log::debug(&format!("dismiss failed: {e}"));
                }
            }
            Cmd::DismissAll => {
                cleared.add(&known, |_| true);
                if let Err(e) = l.ClearNotifications() {
                    log::debug(&format!("dismiss all failed: {e}"));
                }
            }
            Cmd::Refresh | Cmd::Stop => {}
        }
        send(l, &mut known, &cleared);
    }
}

/// What to do next: look again when `wait` is over, or nothing more.
fn next(rx: &Receiver<Cmd>, wait: Option<Duration>) -> Option<Cmd> {
    let got = match wait {
        Some(w) => rx.recv_timeout(w),
        None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
    };
    match got {
        Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => None,
        Ok(c) => Some(c),
        Err(RecvTimeoutError::Timeout) => Some(Cmd::Refresh),
    }
}

/// A notification's number, and when it came as Windows counts.
type Key = (u32, i64);

/// The notifications read before: a notification never changes, so only new
/// ones are read in full.
type Known = HashMap<Key, NotifItem>;

/// What the user is done with. Windows may take its time to remove one, or
/// not do it at all: here it is gone at once, and doesn't come back.
#[derive(Default)]
struct Cleared(HashSet<Key>);

impl Cleared {
    /// Those of `known` whose number is `which`.
    fn add(&mut self, known: &Known, which: impl Fn(u32) -> bool) {
        self.0.extend(known.keys().filter(|k| which(k.0)));
    }

    fn others(&self, all: Vec<(Key, NotifItem)>) -> Vec<NotifItem> {
        all.into_iter().filter(|(k, _)| !self.0.contains(k)).map(|(_, i)| i).collect()
    }
}

fn read_all(l: &UserNotificationListener, known: &mut Known) -> windows::core::Result<Vec<(Key, NotifItem)>> {
    let list = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    let mut out = Vec::new();
    let mut now = Known::new();
    for n in list {
        let key = (n.Id()?, n.CreationTime()?.universal_time);
        let item = match known.remove(&key) {
            Some(i) => Ok(i),
            None => to_item(&n),
        };
        match item {
            Ok(i) => {
                now.insert(key, i.clone());
                out.push((key, i));
            }
            Err(e) => log::debug(&format!("notification skipped: {e}")),
        }
    }
    *known = now;
    Ok(out)
}

fn to_item(n: &UserNotification) -> windows::core::Result<NotifItem> {
    let info = n.AppInfo()?;
    let app = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string_lossy()).unwrap_or_default();
    let aumid = info.AppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
    let visual = n.Notification()?.Visual()?;
    let lines: Vec<String> = visual
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)
        // Older apps use the kinds that came before it.
        .or_else(|_| visual.Bindings()?.GetAt(0))
        .and_then(|b| b.GetTextElements())
        .map(|els| els.into_iter().filter_map(|t| t.Text().ok()).map(|s| s.to_string_lossy()).collect())
        .unwrap_or_default();
    let (title, body) = split_text(&lines);
    let at_ms = winrt_time_to_unix_ms(n.CreationTime()?.universal_time);
    Ok(NotifItem { id: n.Id()?, aumid, app, title, body, at_ms })
}

fn digest(items: &[NotifItem]) -> u64 {
    let mut h = DefaultHasher::new();
    for i in items {
        (i.id, &i.title, &i.body).hash(&mut h);
    }
    h.finish().max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winrt_time_converts_to_unix_ms() {
        assert_eq!(winrt_time_to_unix_ms(EPOCH_DIFF_TICKS), 0);
        assert_eq!(winrt_time_to_unix_ms(EPOCH_DIFF_TICKS + 15_000), 1);
    }

    #[test]
    fn reading_ends_with_the_handle_although_windows_still_holds_a_sender() {
        let (cmd, rx) = channel();
        let windows = cmd.clone();
        let l = Listener { cmd };
        l.dismiss(7);
        drop(l);
        let soon = Some(Duration::from_millis(1));
        assert!(matches!(next(&rx, soon), Some(Cmd::Dismiss(7))));
        assert!(next(&rx, soon).is_none());
        drop(windows);
    }

    #[test]
    fn what_was_cleared_stays_away_although_windows_still_has_it() {
        let item = |id: u32| NotifItem { id, aumid: String::new(), app: "Chat".into(), title: format!("t{id}"), body: String::new(), at_ms: 0 };
        let list = |keys: &[Key]| keys.iter().map(|k| (*k, item(k.0))).collect::<Vec<_>>();
        let left = |c: &Cleared, keys: &[Key]| c.others(list(keys)).iter().map(|i| i.id).collect::<Vec<_>>();
        let known: Known = list(&[(1, 10), (2, 20), (3, 30)]).into_iter().collect();
        let mut c = Cleared::default();
        c.add(&known, |id| id == 2);
        assert_eq!(left(&c, &[(1, 10), (2, 20), (3, 30)]), [1, 3]);
        c.add(&known, |_| true);
        assert_eq!(left(&c, &[(1, 10), (2, 20), (3, 30), (4, 40)]), [4], "only what is new");
        assert_eq!(left(&c, &[(2, 50)]), [2], "another one with a number that was used before");
    }

    #[test]
    fn first_text_line_is_the_title_rest_is_body() {
        let l = ["  Anna ".to_string(), "".into(), "Lunch?".into(), "At 1".into()];
        assert_eq!(split_text(&l), ("Anna".into(), "Lunch?\nAt 1".into()));
        assert_eq!(split_text(&[]), (String::new(), String::new()));
    }
}
