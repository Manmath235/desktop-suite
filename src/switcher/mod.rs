//! Alt+Tab as a wheel: the open windows' apps in a ring of glass. Hold Alt
//! and press Tab to open it and go round (Shift goes back; the pointer and
//! the arrow keys choose too), let go to switch. A quick Alt+Tab goes to the
//! window before without showing it. Outside the wheel, beside the chosen
//! slice, is a live picture of the chosen window (`view`). Off until it is
//! switched on.
//!
//! The keys come from a hook on its own thread (`keys`), which only posts
//! `WM_APP_WHEEL` to the island's window; everything else happens on the UI
//! thread. The wheel's window never takes focus.

mod draw;
mod keys;
mod ring;
mod view;

use std::sync::Once;

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GA_ROOTOWNER, GWLP_USERDATA, GetAncestor, GetCursorPos, GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW,
    KillTimer, LoadCursorW, MA_NOACTIVATE, PostMessageW, RegisterClassExW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, Result, w};

use crate::config::Theme;
use crate::events::WM_APP_WHEEL;
use crate::layout::RectI;
use crate::log;
use crate::monitors;
use crate::render::device::RenderDevice;
use crate::render::island::IslandVisual;
use crate::taskbar::icons::{IconCache, native_icon_px};
use crate::taskbar::{buttons::icon_sources, winwatch};
use crate::ui::painter::{TextCache, draw_on};
use draw::{Chosen, Face};
use keys::Keys;
use ring::{App, Choice, Place, Recent, Ring, by_app};
use view::View;

const CLASS: PCWSTR = w!("AsterDockWheel");
/// Alt let go sooner than this switches without showing the wheel.
const SHOW_MS: u32 = 130;
/// While it is up: a look whether Alt is still down, should Windows have
/// kept its release from us (the lock screen, a prompt).
const LOOK_MS: u32 = 300;
/// The pointer chooses once it has moved this far (px): the wheel can come up
/// under it.
const MOVED: i32 = 6;
/// Icons kept between two looks at the wheel, at the most.
const ICONS: usize = 64;

/// What the keys and the wheel's window tell the island's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Next = 1,
    Back,
    NextWindow,
    BackWindow,
    Switch,
    Cancel,
    Move,
    Click,
}

impl Signal {
    pub fn from_id(id: usize) -> Option<Signal> {
        use Signal::*;
        [Next, Back, NextWindow, BackWindow, Switch, Cancel, Move, Click].into_iter().find(|s| *s as usize == id)
    }
}

/// What a message to the picture beside the wheel means.
fn view_signal(msg: u32, wp: WPARAM) -> Option<Signal> {
    match msg {
        WM_LBUTTONUP => Some(Signal::Switch),
        _ => signal(msg, wp).filter(|s| *s != Signal::Move),
    }
}

/// What a message to the wheel's window means.
fn signal(msg: u32, wp: WPARAM) -> Option<Signal> {
    match msg {
        WM_MOUSEMOVE => Some(Signal::Move),
        WM_LBUTTONUP => Some(Signal::Click),
        // Up is away from the user: to the window before.
        WM_MOUSEWHEEL => Some(if (wp.0 >> 16) as u16 as i16 > 0 { Signal::BackWindow } else { Signal::NextWindow }),
        _ => None,
    }
}

fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return };
        let wheel = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wheel_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wheel);
        RegisterClassExW(&WNDCLASSEXW { lpfnWndProc: Some(view_proc), lpszClassName: view::CLASS, ..wheel });
    });
}

unsafe extern "system" fn wheel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    tell(hwnd, msg, wp, lp, signal)
}

unsafe extern "system" fn view_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    tell(hwnd, msg, wp, lp, view_signal)
}

/// Passes on what a message means to the island's window.
fn tell(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, meaning: fn(u32, WPARAM) -> Option<Signal>) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    unsafe {
        let Some(s) = meaning(msg, wp) else { return DefWindowProcW(hwnd, msg, wp, lp) };
        let island = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if island != 0 {
            let _ = PostMessageW(Some(HWND(island as *mut _)), WM_APP_WHEEL, WPARAM(s as usize), lp);
        }
    }
    LRESULT(0)
}

/// A window of glass at `at` (screen px) that never takes focus, not shown
/// yet; its mouse goes to `island`.
fn glass(class: PCWSTR, title: PCWSTR, at: RectI, island: HWND, theme: &Theme, visual: impl FnOnce(HWND) -> Result<IslandVisual>) -> Result<(HWND, IslandVisual)> {
    register_classes();
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
    let instance = unsafe { GetModuleHandleW(None)? };
    let hwnd = unsafe { CreateWindowExW(ex, class, title, WS_POPUP, at.left, at.top, at.width(), at.height(), None, None, Some(instance.into()), None)? };
    let on = BOOL(1);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&on as *const BOOL).cast(), size_of::<BOOL>() as u32);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, island.0 as isize);
    }
    let built = visual(hwnd).and_then(|mut v| v.set_theme(theme).map(|_| v));
    if built.is_err() {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
    built.map(|v| (hwnd, v))
}

fn pointer() -> (i32, i32) {
    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    (pt.x, pt.y)
}

/// The window that stands for `h`: a dialog's own app's.
fn owner_of(h: isize) -> isize {
    let root = unsafe { GetAncestor(HWND(h as *mut _), GA_ROOTOWNER) };
    if root.is_invalid() { h } else { root.0 as isize }
}

/// The wheel on the screen.
struct Pane {
    hwnd: HWND,
    visual: IslandVisual,
    /// The chosen window's picture, beside it.
    view: Option<View>,
    ring: Ring,
    scale: f32,
    faces: Vec<Face>,
    /// Where the pointer was as it came up, until it has moved.
    rest: Option<(i32, i32)>,
}

impl Pane {
    fn open(island: HWND, dev: &RenderDevice, theme: &Theme, icons: &mut IconCache, apps: &[App]) -> Result<Option<Pane>> {
        let Some(m) = monitors::cursor_monitor() else { return Ok(None) };
        let s = m.scale;
        let ring = Ring::new(apps.len(), m.rect.width().min(m.rect.height()) as f32 / s);
        let px = (ring.size * s).round() as i32;
        let (x, y) = ((m.rect.left + m.rect.right - px) / 2, (m.rect.top + m.rect.bottom - px) / 2);
        let icon_px = native_icon_px(ring.icon, s);
        let icon = |a: &App| -> Option<ID2D1Bitmap1> { icons.get(dev, &a.key, &icon_sources(a.windows.first()?, None), icon_px) };
        let faces: Vec<Face> = apps.iter().zip(apps.iter().map(icon).collect::<Vec<_>>()).map(|(a, icon)| Face { icon, windows: a.windows.len() }).collect();
        let size = Vector2 { x: px as f32, y: px as f32 };
        let at = RectI { left: x, top: y, right: x + px, bottom: y + px };
        let (hwnd, visual) = glass(CLASS, w!("Alt+Tab"), at, island, theme, |h| {
            let mut v = IslandVisual::new(dev, h)?;
            v.resize_content(dev, size.x, size.y)?;
            v.set_shape(size, Vector2 { x: 0.0, y: 0.0 }, size.x / 2.0, None, 0.0, false)?;
            Ok(v)
        })?;
        // The wheel is of use without its pictures too.
        let view = View::new(island, dev, theme, m.rect, s, ring.outer()).inspect_err(|e| log::debug(&format!("wheel preview failed: {e}"))).ok();
        Ok(Some(Pane { hwnd, visual, view, ring, scale: s, faces, rest: Some(pointer()) }))
    }

    fn draw(&self, dev: &RenderDevice, text: &TextCache, theme: &Theme, chosen: &Chosen) {
        let res = draw_on(self.visual.content_surface(), &dev.dwrite, text, theme, self.scale, |p| draw::draw(p, &self.ring, &self.faces, chosen));
        if let Err(e) = res {
            log::debug(&format!("wheel draw failed: {e}"));
        }
    }

    fn show(&self) {
        if crate::ui::hover::animations_on() {
            let mid = self.ring.outer() * self.scale;
            if let Err(e) = self.visual.pop(Vector2 { x: mid, y: mid }, true) {
                log::debug(&format!("wheel pop failed: {e}"));
            }
        }
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn place(&self, lp: LPARAM) -> Place {
        let (x, y) = (lp.0 as i16, (lp.0 >> 16) as i16);
        self.ring.place(f32::from(x) / self.scale, f32::from(y) / self.scale)
    }

    /// Whether the pointer has moved since the wheel came up.
    fn stirred(&mut self) -> bool {
        if let Some((x, y)) = self.rest {
            let at = pointer();
            if (at.0 - x).abs() < MOVED && (at.1 - y).abs() < MOVED {
                return false;
            }
            self.rest = None;
        }
        true
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// One go at switching, from Tab until Alt is let go.
struct Turn {
    apps: Vec<App>,
    choice: Choice,
    /// The window in front as it began.
    front: Option<isize>,
    /// Not there yet, or never: Alt was let go at once.
    pane: Option<Pane>,
}

impl Turn {
    fn begin(recent: &mut Recent, back: bool) -> Turn {
        // Just after a switch there can be none in front for a moment.
        let front = winwatch::foreground().or(recent.latest());
        note(recent, front);
        let mut windows = winwatch::enum_tasks();
        recent.sort(&mut windows, winwatch::is_minimised);
        let order: Vec<isize> = windows.iter().map(|w| w.hwnd).collect();
        let here = front.map(|h| if order.contains(&h) { h } else { owner_of(h) });
        let apps = by_app(windows);
        let choice = Choice::first(&apps, &order, here, back);
        Turn { apps, choice, front, pane: None }
    }

    fn chosen(&self) -> Option<(isize, Chosen<'_>)> {
        let w = self.apps.get(self.choice.app)?.windows.get(self.choice.window())?;
        Some((w.hwnd, Chosen { app: self.choice.app, title: &w.title, window: self.choice.window() }))
    }
}

/// `front` has come to the front; so has the app it is a dialog of.
fn note(recent: &mut Recent, front: Option<isize>) {
    if let Some(h) = front {
        recent.note(owner_of(h));
        recent.note(h);
    }
}

pub struct Switcher {
    _keys: Keys,
    island: HWND,
    timer: usize,
    recent: Recent,
    icons: IconCache,
    turn: Option<Turn>,
}

impl Switcher {
    /// Takes Alt+Tab; `timer` is the island window's timer it may use.
    pub fn start(island: HWND, timer: usize) -> std::result::Result<Switcher, String> {
        let keys = Keys::start(island)?;
        let mut s = Switcher { _keys: keys, island, timer, recent: Recent::new(winwatch::task_handles()), icons: IconCache::default(), turn: None };
        s.on_foreground();
        Ok(s)
    }

    pub fn on_signal(&mut self, s: Signal, lp: LPARAM, dev: &RenderDevice, text: &TextCache, theme: &Theme) {
        match s {
            Signal::Next | Signal::Back if self.turn.is_none() => {
                self.turn = Some(Turn::begin(&mut self.recent, s == Signal::Back));
                self.set_timer(SHOW_MS);
                return;
            }
            Signal::Switch => return self.switch(),
            Signal::Cancel => return self.cancel(),
            _ => {}
        }
        let Some(t) = &mut self.turn else { return };
        let before = t.choice.clone();
        match s {
            Signal::Next => t.choice.step(1),
            Signal::Back => t.choice.step(-1),
            Signal::NextWindow => t.choice.turn(1),
            Signal::BackWindow => t.choice.turn(-1),
            Signal::Move | Signal::Click => {
                let Some(pane) = &mut t.pane else { return };
                let (place, stirred) = (pane.place(lp), pane.stirred());
                match place {
                    Place::Slice(i) if stirred || s == Signal::Click => t.choice.app = i,
                    Place::Outside if s == Signal::Click => return self.cancel(),
                    _ => {}
                }
                if s == Signal::Click {
                    return self.switch();
                }
            }
            Signal::Switch | Signal::Cancel => {}
        }
        if t.choice != before {
            self.draw(dev, text, theme);
            self.preview();
        }
    }

    pub fn on_timer(&mut self, dev: &RenderDevice, text: &TextCache, theme: &Theme) {
        // Letting go of Alt has its own news, which comes before this.
        if self.turn.is_none() || !keys::alt_is_down() {
            return self.cancel();
        }
        self.set_timer(LOOK_MS);
        let Some(t) = self.turn.as_mut().filter(|t| t.pane.is_none()) else { return };
        // A game that holds the screen would be minimised by a window over it.
        if t.apps.is_empty() || monitors::game_holds_screen() {
            return;
        }
        if self.icons.len() > ICONS {
            self.icons.clear();
        }
        match Pane::open(self.island, dev, theme, &mut self.icons, &t.apps) {
            Ok(pane) => t.pane = pane,
            Err(e) => log::debug(&format!("wheel failed: {e}")),
        }
        self.draw(dev, text, theme);
        if let Some(p) = self.turn.as_ref().and_then(|t| t.pane.as_ref()) {
            p.show();
        }
        self.preview();
    }

    /// Windows changed places: remembers which is in front, and is gone when
    /// that one came from somewhere else (a click beside the wheel).
    pub fn on_foreground(&mut self) {
        keys::set_taking(!monitors::game_holds_screen());
        let front = winwatch::foreground();
        note(&mut self.recent, front);
        if let Some(t) = &self.turn
            && front.is_some()
            && front != t.front
        {
            self.cancel();
        }
    }

    /// Goes away without switching.
    pub fn cancel(&mut self) {
        keys::done();
        self.turn = None;
        unsafe {
            let _ = KillTimer(Some(self.island), self.timer);
        }
    }

    fn switch(&mut self) {
        let chosen = self.turn.as_ref().and_then(|t| Some((t.chosen()?.0, t.front)));
        self.cancel();
        let Some((h, front)) = chosen else { return };
        if (front == Some(h) && !winwatch::is_minimised(h)) || !winwatch::is_open(h) {
            return;
        }
        // Windows lets the program that had the last input choose the front.
        crate::window::keyhook::press_nothing();
        winwatch::activate(h);
        self.recent.note(h);
    }

    fn draw(&self, dev: &RenderDevice, text: &TextCache, theme: &Theme) {
        if let Some(t) = &self.turn
            && let (Some(pane), Some((_, chosen))) = (&t.pane, t.chosen())
        {
            pane.draw(dev, text, theme, &chosen);
        }
    }

    /// Shows the chosen window's picture beside the wheel, once that is there.
    fn preview(&mut self) {
        let Some(t) = &mut self.turn else { return };
        let Some((h, slice)) = t.chosen().map(|(h, c)| (h, c.app)) else { return };
        if let Some(pane) = &mut t.pane
            && let Some(view) = &mut pane.view
        {
            view.show(h, slice, pane.ring.angle(slice));
        }
    }

    fn set_timer(&self, ms: u32) {
        unsafe {
            SetTimer(Some(self.island), self.timer, ms, None);
        }
    }
}

impl Drop for Switcher {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_survive_the_message() {
        use Signal::*;
        for s in [Next, Back, NextWindow, BackWindow, Switch, Cancel, Move, Click] {
            assert_eq!(Signal::from_id(s as usize), Some(s));
        }
        assert_eq!(Signal::from_id(0), None);
    }

    #[test]
    fn a_click_on_the_picture_switches_and_resting_on_it_chooses_nothing() {
        assert_eq!(view_signal(WM_LBUTTONUP, WPARAM(0)), Some(Signal::Switch));
        assert_eq!(view_signal(WM_MOUSEMOVE, WPARAM(0)), None);
        assert_eq!(view_signal(WM_MOUSEWHEEL, WPARAM((-120i16 as u16 as usize) << 16)), Some(Signal::NextWindow));
    }

    #[test]
    fn the_mouse_wheel_goes_through_an_apps_windows() {
        let turned = |by: i16| signal(WM_MOUSEWHEEL, WPARAM((by as u16 as usize) << 16));
        assert_eq!(turned(120), Some(Signal::BackWindow));
        assert_eq!(turned(-120), Some(Signal::NextWindow));
        assert_eq!(signal(0x0F, WPARAM(0)), None);
    }
}
