//! Alt+Tab, and while the wheel is up the keys that go round it. A low-level
//! keyboard hook on its own thread takes them before Windows' own switcher
//! can; until Tab is pressed with Alt down every key passes straight through.
//! Nothing typed is kept.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RETURN,
    VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP, VK_VOLUME_MUTE,
};
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_UP, PostMessageW};

use super::Signal;
use crate::events::WM_APP_WHEEL;
use crate::window::keyhook::{KeyHook, VK_NOTHING, press_nothing};

/// The last of the volume and media keys, which start at `VK_VOLUME_MUTE`.
const VK_LAST_MEDIA: u16 = 0xB7;

static TARGET: AtomicIsize = AtomicIsize::new(0);
/// Whether Alt+Tab is ours at all just now.
static TAKING: AtomicBool = AtomicBool::new(true);
/// Tab was pressed since Alt went down: the keys are the wheel's.
static UP: AtomicBool = AtomicBool::new(false);
/// The key taken and still held: its release is taken too.
static HELD: AtomicU32 = AtomicU32::new(0);

/// The hook; dropping it gives Alt+Tab back to Windows.
pub struct Keys {
    _hook: KeyHook,
}

impl Keys {
    pub fn start(target: HWND) -> Result<Keys, String> {
        TARGET.store(target.0 as isize, Ordering::Relaxed);
        TAKING.store(true, Ordering::Relaxed);
        let hook = KeyHook::start("wheel-keys", hook_proc)?;
        Ok(Keys { _hook: hook })
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        done();
    }
}

/// Leaves Alt+Tab to Windows for now, or takes it again.
pub fn set_taking(on: bool) {
    TAKING.store(on, Ordering::Relaxed);
}

/// The wheel is gone: the keys are everyone's again.
pub fn done() {
    UP.store(false, Ordering::Relaxed);
}

pub fn alt_is_down() -> bool {
    down(VK_MENU)
}

fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(vk.0)) < 0 }
}

/// A key as it went down or up.
#[derive(Clone, Copy, Debug, Default)]
struct Key {
    vk: VIRTUAL_KEY,
    up: bool,
    alt: bool,
    shift: bool,
    /// Ctrl or Win is down.
    other: bool,
}

/// What happens to a key, and what the wheel is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Pass(Option<Signal>),
    Take(Option<Signal>),
}

/// `up`: the wheel is up (or about to be).
fn fate(k: Key, up: bool) -> Fate {
    let pass = Fate::Pass(None);
    let take = |s| Fate::Take(Some(s));
    match k.vk {
        // Let go: Windows and the app in front have to see it.
        VK_MENU | VK_LMENU | VK_RMENU => Fate::Pass((k.up && up).then_some(Signal::Switch)),
        _ if k.up => pass,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_LWIN | VK_RWIN | VK_NOTHING => pass,
        VK_TAB if k.alt && (up || !k.other) => take(if k.shift { Signal::Back } else { Signal::Next }),
        _ if !up => pass,
        // Alt went up unseen (the lock screen, a prompt): over.
        _ if !k.alt => Fate::Pass(Some(Signal::Cancel)),
        // The volume and a picture of the screen work as ever.
        VK_SNAPSHOT => pass,
        vk if (VK_VOLUME_MUTE.0..=VK_LAST_MEDIA).contains(&vk.0) => pass,
        VK_RIGHT => take(Signal::Next),
        VK_LEFT => take(Signal::Back),
        VK_DOWN => take(Signal::NextWindow),
        VK_UP => take(Signal::BackWindow),
        VK_RETURN | VK_SPACE => take(Signal::Switch),
        VK_ESCAPE => take(Signal::Cancel),
        // With Alt down the others would do things to the app in front.
        _ => Fate::Take(None),
    }
}

fn tell(s: Signal) {
    if matches!(s, Signal::Switch | Signal::Cancel) {
        done();
    }
    unsafe {
        let _ = PostMessageW(Some(HWND(TARGET.load(Ordering::Relaxed) as *mut _)), WM_APP_WHEEL, WPARAM(s as usize), LPARAM(0));
    }
}

unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, lParam points to the key's KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if handled(k) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Forgets the key taken if it is `vk`; whether it was.
fn let_go(vk: u32) -> bool {
    HELD.compare_exchange(vk, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok()
}

/// True when the key goes no further.
fn handled(k: &KBDLLHOOKSTRUCT) -> bool {
    let (vk, released) = (VIRTUAL_KEY(k.vkCode as u16), k.flags.0 & LLKHF_UP.0 != 0);
    if released && let_go(k.vkCode) {
        return true;
    }
    let up = UP.load(Ordering::Relaxed);
    // Most keys end here.
    if !up && (vk != VK_TAB || released || !TAKING.load(Ordering::Relaxed)) {
        // Pressed anew for the app in front, whose release it needs too: the
        // one before was let go where the hook can't see (a program run as
        // administrator came to the front).
        let_go(k.vkCode);
        return false;
    }
    let key = Key { vk, up: released, alt: alt_is_down(), shift: down(VK_SHIFT), other: down(VK_CONTROL) || down(VK_LWIN) || down(VK_RWIN) };
    match fate(key, up) {
        Fate::Pass(s) => {
            let_go(k.vkCode);
            s.into_iter().for_each(tell);
            false
        }
        Fate::Take(s) => {
            HELD.store(k.vkCode, Ordering::Relaxed);
            UP.store(true, Ordering::Relaxed);
            // The app in front saw Alt go down but not Tab: with Alt let go
            // alone it would open its menu, and Alt+Shift alone would change
            // the keyboard's language.
            if !up || key.shift {
                press_nothing();
            }
            s.into_iter().for_each(tell);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALT: Key = Key { vk: VK_TAB, up: false, alt: true, shift: false, other: false };

    #[test]
    fn alt_and_tab_open_it_and_go_round() {
        for up in [false, true] {
            assert_eq!(fate(ALT, up), Fate::Take(Some(Signal::Next)));
            assert_eq!(fate(Key { shift: true, ..ALT }, up), Fate::Take(Some(Signal::Back)));
        }
        // Tab alone, Ctrl+Alt+Tab and Win+Tab are not ours.
        assert_eq!(fate(Key { alt: false, ..ALT }, false), Fate::Pass(None));
        assert_eq!(fate(Key { other: true, ..ALT }, false), Fate::Pass(None));
    }

    #[test]
    fn letting_go_of_alt_switches_and_everyone_sees_it() {
        for vk in [VK_MENU, VK_LMENU, VK_RMENU] {
            let let_go = Key { vk, up: true, ..ALT };
            assert_eq!(fate(let_go, true), Fate::Pass(Some(Signal::Switch)));
            assert_eq!(fate(let_go, false), Fate::Pass(None));
            assert_eq!(fate(Key { up: false, ..let_go }, true), Fate::Pass(None));
        }
    }

    #[test]
    fn arrows_enter_and_esc_are_the_wheels_only_while_it_is_up() {
        for (vk, s) in [
            (VK_RIGHT, Signal::Next),
            (VK_LEFT, Signal::Back),
            (VK_DOWN, Signal::NextWindow),
            (VK_UP, Signal::BackWindow),
            (VK_RETURN, Signal::Switch),
            (VK_SPACE, Signal::Switch),
            (VK_ESCAPE, Signal::Cancel),
        ] {
            assert_eq!(fate(Key { vk, ..ALT }, true), Fate::Take(Some(s)));
            assert_eq!(fate(Key { vk, ..ALT }, false), Fate::Pass(None));
        }
    }

    #[test]
    fn alt_f4_does_not_close_the_app_behind_the_wheel() {
        let f4 = Key { vk: VIRTUAL_KEY(0x73), ..ALT };
        assert_eq!(fate(f4, true), Fate::Take(None));
        assert_eq!(fate(f4, false), Fate::Pass(None));
    }

    #[test]
    fn the_volume_and_print_screen_work_while_it_is_up() {
        for vk in [VK_VOLUME_MUTE, VIRTUAL_KEY(VK_LAST_MEDIA), VK_SNAPSHOT, VK_NOTHING] {
            assert_eq!(fate(Key { vk, ..ALT }, true), Fate::Pass(None));
        }
    }

    #[test]
    fn only_the_key_taken_is_let_go() {
        HELD.store(9, Ordering::Relaxed);
        assert!(!let_go(8));
        assert!(let_go(9));
        assert!(!let_go(9), "once");
    }

    #[test]
    fn it_never_holds_on_to_the_keyboard_once_alt_is_up() {
        let a = Key { vk: VIRTUAL_KEY(0x41), alt: false, ..ALT };
        assert_eq!(fate(a, true), Fate::Pass(Some(Signal::Cancel)));
        // What was pressed before is let go everywhere.
        assert_eq!(fate(Key { up: true, ..a }, true), Fate::Pass(None));
    }

    /// Presses real keys: what the wheel is told, and what the app in front sees.
    #[test]
    #[ignore = "live: opens a window and presses Alt+Tab"]
    fn live_alt_tab_goes_to_the_wheel_and_not_to_the_app_in_front() {
        use std::time::{Duration, Instant};
        use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;

        let _ui = crate::ui_thread();
        let hwnd = unsafe { CreateWindowExW(WS_EX_TOPMOST, w!("STATIC"), w!("In front"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 40, 40, 300, 200, None, None, None, None) }.unwrap();
        let mut told: Vec<Signal> = Vec::new();
        let mut seen: Vec<(u16, bool)> = Vec::new();
        let run = |ms: u64, told: &mut Vec<Signal>, seen: &mut Vec<(u16, bool)>| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                let mut m = MSG::default();
                while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                    match m.message {
                        WM_APP_WHEEL => told.extend(Signal::from_id(m.wParam.0)),
                        WM_KEYDOWN | WM_SYSKEYDOWN => seen.push((m.wParam.0 as u16, true)),
                        WM_KEYUP | WM_SYSKEYUP => seen.push((m.wParam.0 as u16, false)),
                        _ => {
                            unsafe { DispatchMessageW(&m) };
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let press = |vk: VIRTUAL_KEY, up: bool| {
            let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
            let key = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } } };
            assert_eq!(unsafe { SendInput(&[key], size_of::<INPUT>() as i32) }, 1);
        };
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        run(200, &mut told, &mut seen);
        let keys = Keys::start(hwnd).unwrap();
        let (f4, a) = (VIRTUAL_KEY(0x73), VIRTUAL_KEY(0x41));
        // Typing goes by, then Alt, Tab, Right, F4 and Alt let go.
        for (vk, up) in [(a, false), (a, true), (VK_LMENU, false), (VK_TAB, false), (VK_TAB, true), (VK_RIGHT, false), (VK_RIGHT, true), (f4, false), (f4, true), (VK_LMENU, true), (a, false), (a, true)] {
            press(vk, up);
            run(30, &mut told, &mut seen);
        }
        assert_eq!(told, [Signal::Next, Signal::Next, Signal::Switch]);
        assert!(!alt_is_down());
        let (alt, nothing) = (VK_MENU.0, VK_NOTHING.0);
        assert_eq!(seen, [(a.0, true), (a.0, false), (alt, true), (nothing, true), (nothing, false), (alt, false), (a.0, true), (a.0, false)]);
        // Given back: Windows has Alt+Tab again.
        drop(keys);
        told.clear();
        for (vk, up) in [(VK_LMENU, false), (VK_TAB, false), (VK_TAB, true), (VK_LMENU, true)] {
            press(vk, up);
            run(30, &mut told, &mut seen);
        }
        assert!(told.is_empty());
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}
