//! The pills in the screen's top corners: the time and the PC's state at the
//! left, the weather and the next event at the right. Each has a small window
//! of its own that never takes the keyboard. A click opens the island on what
//! belongs to it.
//!
//! `data` reads and decides what is shown, `draw` paints it, this module has
//! the windows. Lives on the UI thread. While a window or something full
//! screen is where a pill is, the pill is away and reads nothing.

pub mod data;
mod draw;
mod icons;

use std::cell::{Cell, RefCell};
use std::sync::Once;

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, GetCursorPos, HWND_TOPMOST, IDC_ARROW, KillTimer, LWA_ALPHA, LoadCursorW, MA_NOACTIVATE, MF_STRING,
    RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, WM_DISPLAYCHANGE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

pub use data::Links;
use data::{AHEAD, LinkWatch, Load, Weather};
use draw::{Drawn, Hit, INFO_H, INFO_R, MOST_W, STATUS_H, Status};

use crate::config::{ClockDate, Config, Rgba, TempUnit, Theme, TopbarCfg};
use crate::events::{AppEvent, EventSender};
use crate::i18n::tr;
use crate::layout::{RectF, RectI, island_space};
use crate::log;
use crate::monitors::{self, MonitorInfo};
use crate::render::device::RenderDevice;
use crate::render::island::IslandVisual;
use crate::taskbar::clock;
use crate::ui::hover::animations_on;
use crate::ui::painter::{TextCache, draw_on};
use crate::window::foreground::{app_windows, screen_state, windows_over};
use crate::window::overlay::set_click_through;
use crate::window::tray::{TrayCommand, theme_menus, wants_dark_menu};

const CLASS: PCWSTR = w!("DesktopTopBar");
/// Not in the `windows` features that are on.
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_MINUTE: usize = 1;
const TIMER_LOAD: usize = 2;
/// How often the load is read; less often in energy saver.
const LOAD_MS: u32 = 3000;
const LOAD_SAVING_MS: u32 = 10_000;
/// From the screen's top and sides, and between pills (DIP).
const TOP: f32 = 8.0;
const SIDE: f32 = 14.0;
const GAP: f32 = 10.0;
/// Kept free beside the island.
const APART: f32 = 12.0;
/// The event pill isn't made narrower than this.
const EVENT_LEAST: f32 = 130.0;
/// Less room than this between desktop icons is none for the status pill.
const STATUS_LEAST: f32 = 200.0;
/// The desktop's icons are looked for again this long after (ms).
const ICONS_MS: u64 = 5_000;
/// A window's edge has an unseen part to resize it by (DIP).
const UNSEEN_EDGE: f32 = 8.0;
/// How far down the pills reach (DIP).
pub const REACH: f32 = TOP + INFO_H;
const HOVER_ALPHA: u8 = 0x1C;

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
    static ON: Cell<bool> = const { Cell::new(false) };
    /// Where the island is (px), in its one or two parts.
    static ISLAND: RefCell<Vec<RectI>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Status,
    Weather,
    Event,
}

impl Kind {
    fn height(self) -> f32 {
        if self == Kind::Status { STATUS_H } else { INFO_H }
    }

    fn radius(self) -> f32 {
        if self == Kind::Status { STATUS_H / 2.0 } else { INFO_R }
    }
}

struct Pill {
    kind: Kind,
    hwnd: HWND,
    visual: IslandVisual,
    drawn: Drawn,
    /// How wide it was allowed to be when it was drawn.
    most: f32,
    at: RectI,
    lit: Option<usize>,
    /// There is room for it.
    fits: bool,
    seen: bool,
}

impl Drop for Pill {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// The pills the settings ask for.
fn kinds(cfg: &TopbarCfg) -> Vec<Kind> {
    let mut v = Vec::new();
    v.extend(cfg.status.then_some(Kind::Status));
    v.extend(cfg.weather.then_some(Kind::Weather));
    v.extend(cfg.event.then_some(Kind::Event));
    v
}

/// The room (px) left and right of the `island`'s parts, for pills `h` (DIP)
/// tall at the top of `space`.
fn rooms(space: RectI, island: &[RectI], h: f32, scale: f32) -> (f32, f32) {
    let edge = ((SIDE + APART) * scale).round() as i32;
    let bottom = space.top + ((TOP + h) * scale).round() as i32;
    let half = space.width() / 2;
    let here = island.iter().filter(|i| i.left < space.right && i.right > space.left && i.top < bottom && i.bottom > space.top);
    let (left, right) = here.fold((half, half), |(l, r), i| (l.min(i.left - space.left), r.min(space.right - i.right)));
    ((left - edge).max(0) as f32, (right - edge).max(0) as f32)
}

/// How wide the event pill may be beside a weather pill `weather` wide, and
/// whether that one still has room (DIP).
fn share(room: f32, weather: f32) -> (f32, bool) {
    let left = room - weather - GAP;
    if weather > 0.0 && left < EVENT_LEAST { (room, false) } else { (left.min(room), weather > 0.0) }
}

/// Whether one of `windows` is over the pill at `r`.
fn covered(r: RectI, windows: &[RectI], scale: f32) -> bool {
    let d = (UNSEEN_EDGE * scale) as i32;
    windows.iter().any(|w| w.left + d < r.right && w.right - d > r.left && w.top < r.bottom && w.bottom - d > r.top)
}

fn create_window() -> Result<HWND> {
    static ONCE: Once = Once::new();
    unsafe {
        let instance = GetModuleHandleW(None)?;
        ONCE.call_once(|| {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        });
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED;
        let hwnd = CreateWindowExW(ex, CLASS, w!("Top bar"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        // Else the blurred glass is a flat colour.
        let on = windows::core::BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&on as *const windows::core::BOOL).cast(), size_of::<windows::core::BOOL>() as u32);
        Ok(hwnd)
    }
}

impl Pill {
    fn new(kind: Kind, dev: &RenderDevice, theme: &Theme, scale: f32) -> Result<Pill> {
        let hwnd = create_window()?;
        let made = IslandVisual::new(dev, hwnd).and_then(|mut v| {
            v.set_theme(theme)?;
            v.resize_content(dev, (MOST_W * scale).ceil(), (kind.height() * scale).ceil())?;
            v.set_seen(false, false)?;
            Ok(v)
        });
        match made {
            Ok(visual) => Ok(Pill { kind, hwnd, visual, drawn: Drawn::default(), most: 0.0, at: RectI::default(), lit: None, fits: true, seen: false }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    /// Puts the window at `r`, as large as what is drawn.
    fn place(&mut self, r: RectI, scale: f32) -> Result<()> {
        if r == self.at {
            return Ok(());
        }
        self.at = r;
        self.visual.set_shape(Vector2 { x: r.width() as f32, y: r.height() as f32 }, Vector2::default(), self.kind.radius() * scale, None, 0.0, false)?;
        unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE | SWP_NOZORDER) }
    }

    fn see(&mut self, on: bool) {
        if on == self.seen {
            return;
        }
        self.seen = on;
        set_click_through(self.hwnd, !on);
        let _ = self.visual.set_seen(on, animations_on());
        if on {
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.at.left, self.at.top, self.at.width(), self.at.height(), SWP_NOACTIVATE);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    /// Lights what the pointer (DIP) is over.
    fn hover(&mut self, at: Option<(f32, f32)>, scale: f32, theme: &Theme) {
        let lit = at.and_then(|(x, y)| self.drawn.hits.iter().position(|h| h.0.contains(x, y)));
        if lit == self.lit {
            return;
        }
        self.lit = lit;
        let r = lit.map(|i| self.drawn.hits[i].0);
        let radius = match (self.kind, r) {
            (Kind::Status, Some(r)) => r.h / 2.0,
            (_, Some(r)) if r.h < INFO_H => r.h / 2.0,
            _ => INFO_R,
        };
        let px = r.map(|r| RectF { x: r.x * scale, y: r.y * scale, w: r.w * scale, h: r.h * scale });
        let t = theme.text;
        let _ = self.visual.set_hover(px, radius * scale, Rgba(t.0, t.1, t.2, HOVER_ALPHA), animations_on());
    }
}

struct Bar {
    cfg: TopbarCfg,
    theme: Theme,
    units: TempUnit,
    reserve: bool,
    dev: RenderDevice,
    tx: EventSender,
    text: TextCache,
    screen: MonitorInfo,
    pills: Vec<Pill>,
    status: Status,
    links: Option<Links>,
    load: Load,
    weather: Weather,
    watch: Option<LinkWatch>,
    /// The desktop's icons (screen px), and when they were asked for.
    icons: Vec<RectI>,
    icons_asked: Option<u64>,
    /// How often the load is read now; 0: not at all.
    load_ms: u32,
    /// The meeting of the event shown.
    join: Option<std::sync::Arc<str>>,
}

fn main_screen() -> Option<MonitorInfo> {
    let all = monitors::enumerate();
    all.iter().find(|m| m.primary).or(all.first()).cloned()
}

impl Bar {
    fn new(cfg: &Config, dev: &RenderDevice, tx: &EventSender) -> Result<Bar> {
        let screen = main_screen().ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        let theme = cfg.active_theme().clone();
        let pills = kinds(&cfg.topbar).into_iter().map(|k| Pill::new(k, dev, &theme, screen.scale)).collect::<Result<Vec<_>>>()?;
        let mut bar = Bar {
            cfg: cfg.topbar.clone(),
            theme,
            units: cfg.widgets.units,
            reserve: cfg.island.reserve,
            dev: dev.clone(),
            tx: tx.clone(),
            text: TextCache::default(),
            screen,
            pills,
            status: Status::default(),
            links: None,
            load: Load::default(),
            weather: Weather::default(),
            watch: None,
            icons: Vec::new(),
            icons_asked: None,
            load_ms: 0,
            join: None,
        };
        bar.weather.follow(&cfg.widgets.place);
        bar.watch_links();
        bar.read();
        bar.draw_all();
        bar.look();
        Ok(bar)
    }

    fn watch_links(&mut self) {
        if !self.cfg.status || (!self.cfg.network && !self.cfg.bluetooth) {
            self.watch = None;
        } else if self.watch.is_none() {
            self.watch = Some(LinkWatch::start(self.tx.clone()));
        }
    }

    fn timers(&self) -> Option<HWND> {
        self.pills.first().map(|p| p.hwnd)
    }

    fn seen(&self) -> bool {
        self.pills.iter().any(|p| p.seen)
    }

    /// Reads what Windows says at once; true when something is another now.
    fn read(&mut self) -> bool {
        let old = self.status.clone();
        self.status.time = clock::clock_text().0;
        self.status.date = self.cfg.date.then(|| clock::day_text(ClockDate::Day));
        self.status.battery = if self.cfg.battery { crate::controls::system::battery() } else { None };
        self.status.links(self.links, self.cfg.network, self.cfg.bluetooth);
        if !self.cfg.load {
            (self.status.cpu, self.status.ram) = (None, None);
        }
        old != self.status
    }

    fn read_load(&mut self) {
        let (cpu, ram) = self.load.read();
        if (cpu, ram) != (self.status.cpu, self.status.ram) {
            (self.status.cpu, self.status.ram) = (cpu, ram);
            self.draw(Kind::Status);
        }
    }

    /// The part of the screen the pills may be in.
    fn space(&self) -> RectI {
        let s = self.screen.rect;
        let work = monitors::work_area(s);
        let below = island_space(s, work, 0, self.reserve);
        // A dock at a side keeps its strip; the island's own is the pills' too.
        let (left, right) = work.map_or((s.left, s.right), |w| (w.left, w.right));
        RectI { left, right, ..below }
    }

    fn draw(&mut self, kind: Kind) {
        // The two at the right share their room.
        if kind == Kind::Weather && self.pills.iter().any(|p| p.kind == Kind::Event) {
            self.paint(Kind::Weather);
            return self.draw(Kind::Event);
        }
        self.paint(kind);
        self.arrange();
    }

    fn draw_all(&mut self) {
        for kind in [Kind::Status, Kind::Weather, Kind::Event] {
            self.paint(kind);
        }
        self.arrange();
    }

    /// From where to where (px) the status pill may be: beside the desktop's
    /// icons.
    fn status_room(&self) -> (i32, i32) {
        let (space, scale) = (self.space(), self.screen.scale);
        let px = |d: f32| (d * scale).round() as i32;
        let from = space.left + px(SIDE);
        let to = from + ISLAND.with_borrow(|i| rooms(space, i, STATUS_H, scale)).0 as i32;
        let want = self.pills.iter().find(|p| p.kind == Kind::Status).map_or(0.0, |p| p.drawn.full);
        icons::clear_of(&self.icons, (from, to), (space.top, space.top + px(TOP + STATUS_H)), px(want), px(STATUS_LEAST))
    }

    /// The most room (DIP) a pill may take, and whether there is any for it.
    fn most(&self, kind: Kind) -> (f32, bool) {
        let scale = self.screen.scale;
        let right = ISLAND.with_borrow(|i| rooms(self.space(), i, INFO_H, scale)).1 / scale;
        let (from, to) = self.status_room();
        let left = (to - from) as f32 / scale;
        let weather = self.pills.iter().find(|p| p.kind == Kind::Weather).map_or(0.0, |p| p.drawn.full);
        let has_event = self.pills.iter().any(|p| p.kind == Kind::Event);
        let (most, fits) = match kind {
            Kind::Status => (left, true),
            Kind::Weather if has_event => (MOST_W, share(right, weather).1),
            Kind::Weather => (right, right >= EVENT_LEAST),
            Kind::Event => (share(right, weather).0, right >= EVENT_LEAST),
        };
        (most.min(MOST_W), fits)
    }

    fn paint(&mut self, kind: Kind) {
        let (most, _) = self.most(kind);
        let scale = self.screen.scale;
        let now = crate::widgets::timer::now_ms();
        let Some(i) = self.pills.iter().position(|p| p.kind == kind) else { return };
        let mut out = Drawn::default();
        let (status, units) = (&self.status, self.units);
        let sky = self.weather.sky(now);
        let minute = crate::calendar::remind::now();
        let next = if kind == Kind::Event { data::next(minute, &crate::calendar::feeds::between(minute, minute + AHEAD), &crate::calendar::remind::coming()) } else { None };
        let drawn = draw_on(self.pills[i].visual.content_surface(), &self.dev.dwrite, &self.text, &self.theme, scale, |p| {
            out = match kind {
                Kind::Status => draw::status(p, status, most),
                Kind::Weather => draw::weather(p, &sky, units, most),
                Kind::Event => draw::event(p, next.as_ref(), most),
            };
        });
        if let Err(e) = drawn {
            return log::debug(&format!("drawing the top bar failed: {e}"));
        }
        let pill = &mut self.pills[i];
        if pill.drawn.hits != out.hits {
            pill.hover(None, scale, &self.theme);
        }
        (pill.drawn, pill.most) = (out, most);
        if kind == Kind::Event {
            self.join = next.and_then(|n| n.link);
        }
    }

    /// Puts every pill where it belongs.
    fn arrange(&mut self) {
        let (space, scale) = (self.space(), self.screen.scale);
        let px = |d: f32| (d * scale).round() as i32;
        let top = space.top + px(TOP);
        let status_left = self.status_room().0;
        let mut right = space.right - px(SIDE);
        let fits: Vec<bool> = self.pills.iter().map(|p| self.most(p.kind).1).collect();
        // From the corner inwards: the event, then the weather.
        for (pill, fits) in self.pills.iter_mut().zip(fits).rev() {
            pill.fits = fits;
            let (w, h) = (px(pill.drawn.w), px(pill.kind.height()));
            let left = if pill.kind == Kind::Status { status_left } else { right - w };
            if pill.kind != Kind::Status && fits {
                right = left - px(GAP);
            }
            if let Err(e) = pill.place(RectI { left, top, right: left + w, bottom: top + h }, scale) {
                log::debug(&format!("placing the top bar failed: {e}"));
            }
        }
    }

    /// Looks at what is on the screen: the pills go for windows and for
    /// anything full screen.
    fn look(&mut self) {
        let screen = self.screen.rect;
        let busy = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE);
        let full = busy || screen_state(&app_windows(screen), screen).0;
        let windows = if full || self.cfg.over_windows { Vec::new() } else { windows_over(screen) };
        let was = self.seen();
        for p in &mut self.pills {
            p.see(!full && p.fits && !covered(p.at, &windows, self.screen.scale));
            if full {
                unsafe {
                    let _ = ShowWindow(p.hwnd, SW_HIDE);
                }
            }
        }
        if self.seen() && !was {
            self.catch_up();
        }
        self.ask_icons();
        self.pace();
    }

    /// An icon may have been moved, added or taken away.
    fn ask_icons(&mut self) {
        let now = crate::widgets::timer::now_ms();
        if self.pills.iter().any(|p| p.kind == Kind::Status && p.seen) && self.icons_asked.is_none_or(|t| now.saturating_sub(t) >= ICONS_MS) {
            self.icons_asked = Some(now);
            icons::look(self.tx.clone());
        }
    }

    /// Back in sight: everything may have changed since.
    fn catch_up(&mut self) {
        self.read();
        self.draw_all();
        self.ask_weather();
    }

    fn ask_weather(&mut self) {
        if self.pills.iter().any(|p| p.kind == Kind::Weather && p.seen)
            && let Some(place) = self.weather.due(crate::widgets::timer::now_ms())
        {
            crate::widgets::weather::fetch(place, self.tx.clone());
        }
    }

    /// Runs the timers only while someone can see what they are for.
    fn pace(&mut self) {
        let Some(hwnd) = self.timers() else { return };
        let load = self.cfg.load && self.pills.iter().any(|p| p.kind == Kind::Status && p.seen);
        let saving = crate::controls::system::energy_saver() == Some(true);
        let ms = if !load { 0 } else if saving { LOAD_SAVING_MS } else { LOAD_MS };
        unsafe {
            if ms != self.load_ms {
                self.load_ms = ms;
                if ms == 0 {
                    let _ = KillTimer(Some(hwnd), TIMER_LOAD);
                } else {
                    SetTimer(Some(hwnd), TIMER_LOAD, ms, None);
                }
            }
            if self.seen() {
                SetTimer(Some(hwnd), TIMER_MINUTE, clock::delay_now(), None);
            } else {
                let _ = KillTimer(Some(hwnd), TIMER_MINUTE);
            }
        }
    }

    fn minute(&mut self) {
        self.read();
        self.draw_all();
        self.ask_weather();
        self.look();
    }

    fn island_moved(&mut self) {
        let kinds: Vec<Kind> = self.pills.iter().map(|p| p.kind).collect();
        let mut changed = false;
        for kind in kinds {
            let (most, fits) = self.most(kind);
            let Some(p) = self.pills.iter().find(|p| p.kind == kind) else { continue };
            // Only the room it would use matters.
            if most.min(p.drawn.full) != p.most.min(p.drawn.full) || fits != p.fits {
                self.paint(kind);
                changed = true;
            }
        }
        if changed {
            self.arrange();
            self.look();
        }
    }

    fn set_config(&mut self, cfg: &Config) {
        let theme = cfg.active_theme();
        let new_theme = self.theme != *theme;
        self.theme = theme.clone();
        self.cfg = cfg.topbar.clone();
        self.units = cfg.widgets.units;
        self.reserve = cfg.island.reserve;
        self.weather.follow(&cfg.widgets.place);
        if new_theme {
            for p in &mut self.pills {
                let _ = p.visual.set_theme(&self.theme);
            }
        }
        self.watch_links();
        self.catch_up();
        self.look();
    }

    fn displays_changed(&mut self) {
        let Some(screen) = main_screen() else { return };
        let scale = screen.scale;
        if scale != self.screen.scale {
            for p in &mut self.pills {
                let _ = p.visual.resize_content(&self.dev, (MOST_W * scale).ceil(), (p.kind.height() * scale).ceil());
                p.at = RectI::default();
            }
        }
        self.screen = screen;
        self.draw_all();
        self.look();
    }

    fn event(&mut self, e: &AppEvent) {
        match e {
            AppEvent::Links(l) => {
                self.links = Some(*l);
                if self.read() {
                    self.draw(Kind::Status);
                }
            }
            AppEvent::DesktopIcons(icons) => {
                if self.icons != *icons {
                    self.icons = icons.clone();
                    self.draw(Kind::Status);
                    self.look();
                }
            }
            AppEvent::Weather { place, answer } => {
                self.weather.answer(place, answer, crate::widgets::timer::now_ms());
                self.draw(Kind::Weather);
                self.look();
            }
            AppEvent::RemindersChanged | AppEvent::CalendarsChanged | AppEvent::ReminderDue => {
                self.draw(Kind::Event);
                self.look();
            }
            AppEvent::WorkArea => {
                self.draw_all();
                self.look();
            }
            _ => {}
        }
    }

    fn pill(&mut self, hwnd: HWND) -> Option<&mut Pill> {
        self.pills.iter_mut().find(|p| p.hwnd == hwnd)
    }

    fn hover(&mut self, hwnd: HWND, at: Option<(f32, f32)>) {
        let (scale, theme) = (self.screen.scale, self.theme.clone());
        if let Some(p) = self.pill(hwnd) {
            p.hover(at, scale, &theme);
        }
    }

    fn click(&mut self, hwnd: HWND, at: (f32, f32)) {
        let Some(p) = self.pill(hwnd).filter(|p| p.seen) else { return };
        let Some((_, hit)) = p.drawn.hits.iter().find(|h| h.0.contains(at.0, at.1)).copied() else { return };
        self.tx.send(match hit {
            Hit::Tab(id) => AppEvent::OpenTab(id),
            Hit::Controls => AppEvent::OpenControls,
            Hit::TaskManager => {
                if let Some(path) = crate::controls::system::system32("taskmgr.exe") {
                    crate::controls::system::open(&path);
                }
                return;
            }
            Hit::Join => {
                if let Some(link) = &self.join {
                    crate::calendar::meeting::join(link);
                }
                return;
            }
        });
    }
}

/// Runs `f` on the bar, if there is one that isn't busy: Windows sends some
/// messages in the middle of a call of ours.
fn with<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
    BAR.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

/// Makes, changes or removes the pills as the settings say.
pub fn sync(cfg: &Config, dev: &RenderDevice, tx: &EventSender) {
    ON.set(cfg.topbar.enabled);
    if !cfg.topbar.enabled {
        return shutdown();
    }
    if with(|b| kinds(&b.cfg) == kinds(&cfg.topbar)) == Some(true) {
        with(|b| b.set_config(cfg));
        return;
    }
    shutdown();
    match Bar::new(cfg, dev, tx) {
        Ok(bar) => BAR.with(|b| *b.borrow_mut() = Some(bar)),
        Err(e) => log::debug(&format!("the top bar couldn't be made: {e}")),
    }
}

pub fn shutdown() {
    let bar = BAR.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.take()));
    drop(bar);
}

pub fn is_on() -> bool {
    ON.get()
}

pub fn on_event(e: &AppEvent) {
    with(|b| b.event(e));
}

/// Windows have moved, come or gone.
pub fn on_foreground() {
    with(Bar::look);
}

/// The island is going to be at `parts` (px): the pills keep clear of it.
pub fn island_at(parts: Vec<RectI>) {
    if ISLAND.with_borrow(|i| *i != parts) {
        ISLAND.set(parts);
        with(Bar::island_moved);
    }
}

fn show_menu(hwnd: HWND) {
    let Some((tx, dark)) = with(|b| (b.tx.clone(), wants_dark_menu(&b.theme))) else { return };
    theme_menus(dark);
    const HIDE: usize = 1;
    const SETTINGS: usize = 2;
    // Nothing of the bar is borrowed here: it goes on while the menu is open.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, HIDE, &HSTRING::from(tr("Hide top bar")));
        let _ = AppendMenuW(menu, MF_STRING, SETTINGS, &HSTRING::from(tr("Settings")));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Else the menu stays when something else is clicked.
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
        cmd.0 as usize
    };
    match chosen {
        HIDE => tx.send(AppEvent::Run(TrayCommand::ToggleTopbar)),
        SETTINGS => tx.send(AppEvent::Run(TrayCommand::OpenSettings)),
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let first = || with(|b| b.timers() == Some(hwnd)) == Some(true);
    let at = || {
        let scale = with(|b| b.screen.scale).unwrap_or(1.0);
        (f32::from(lp.0 as i16) / scale, f32::from((lp.0 >> 16) as i16) / scale)
    };
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER if wp.0 == TIMER_MINUTE => {
            with(Bar::minute);
        }
        WM_TIMER if wp.0 == TIMER_LOAD => {
            with(Bar::read_load);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            let at = at();
            with(|b| b.hover(hwnd, Some(at)));
        }
        WM_MOUSELEAVE => {
            with(|b| b.hover(hwnd, None));
        }
        WM_LBUTTONUP => {
            let at = at();
            with(|b| b.click(hwnd, at));
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_POWERBROADCAST => {
            if first() {
                with(|b| {
                    if let Some(w) = &b.watch {
                        w.look();
                    }
                    if b.read() {
                        b.draw(Kind::Status);
                    }
                    b.pace();
                });
            }
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE => {
            if first() {
                with(Bar::displays_changed);
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::PanelId;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow, SendMessageW};

    const STRIP: RectI = RectI { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn the_pills_keep_clear_of_the_island() {
        let open = RectI { left: 522, top: 11, right: 1398, bottom: 436 };
        let (left, right) = rooms(STRIP, &[open], STATUS_H, 1.25);
        assert_eq!((left, right), (522.0 - 33.0, 522.0 - 33.0), "26 DIP at 125% is 33 px");
        let elsewhere = RectI { left: 2500, right: 3300, ..open };
        assert_eq!(rooms(STRIP, &[elsewhere], STATUS_H, 1.0), (960.0 - 26.0, 960.0 - 26.0), "it is on another screen");
        assert_eq!(rooms(STRIP, &[RectI { left: 5, right: 1915, ..open }], STATUS_H, 1.0), (0.0, 0.0));
        // In two parts, only what is beside a pill counts: the body is below this one.
        let parts = [RectI { left: 700, top: 9, right: 1220, bottom: 49 }, RectI { left: 600, top: 57, right: 1320, bottom: 400 }];
        assert_eq!(rooms(STRIP, &parts, STATUS_H, 1.0).0, 700.0 - 26.0);
        assert_eq!(rooms(STRIP, &parts, INFO_H, 1.0).1, 600.0 - 26.0);
    }

    #[test]
    fn where_there_is_little_room_the_event_stays() {
        assert_eq!(share(400.0, 150.0), (240.0, true));
        assert_eq!(share(250.0, 150.0), (250.0, false));
        assert_eq!(share(400.0, 0.0), (390.0, false));
    }

    #[test]
    fn a_window_covers_a_pill_by_what_can_be_seen_of_it() {
        let pill = RectI { left: 14, top: 8, right: 400, bottom: 48 };
        assert!(covered(pill, &[RectI { left: -8, top: -8, right: 1928, bottom: 1048 }], 1.0));
        assert!(!covered(pill, &[RectI { left: 0, top: 48, right: 900, bottom: 700 }], 1.0));
        assert!(!covered(pill, &[RectI { left: 393, top: 0, right: 900, bottom: 700 }], 1.0), "only its unseen edge");
        assert!(!covered(pill, &[], 1.0));
    }

    #[test]
    fn there_is_a_pill_for_everything_switched_on() {
        assert_eq!(kinds(&TopbarCfg { status: false, event: false, ..TopbarCfg::default() }), [Kind::Weather]);
        assert_eq!(kinds(&TopbarCfg::default()), [Kind::Status, Kind::Weather, Kind::Event]);
    }

    /// Real pills on this desktop, clicked by messages rather than the mouse.
    #[test]
    #[ignore = "shows windows for a moment"]
    fn the_pills_open_what_belongs_to_them() {
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let cfg = Config { topbar: TopbarCfg { over_windows: true, ..TopbarCfg::default() }, ..Config::default() };
        let (tx, events) = EventSender::new(HWND::default());
        sync(&cfg, &dev, &tx);
        let pills: Vec<(HWND, Kind, RectI, Vec<(RectF, Hit)>)> = with(|b| b.pills.iter().map(|p| (p.hwnd, p.kind, p.at, p.drawn.hits.clone())).collect()).expect("a bar");
        assert_eq!(pills.len(), 3);
        let scale = with(|b| b.screen.scale).unwrap();
        for (hwnd, _, _, hits) in &pills {
            // That one opens a program.
            for (r, hit) in hits.iter().filter(|h| h.1 != Hit::TaskManager) {
                let (x, y) = (((r.x + r.w / 2.0) * scale) as u16, ((r.y + r.h / 2.0) * scale) as u16);
                let _ = events.try_iter().count();
                let lp = LPARAM((isize::from(y as i16) << 16) | isize::from(x as i16));
                unsafe {
                    SendMessageW(*hwnd, WM_MOUSEMOVE, None, Some(lp));
                    SendMessageW(*hwnd, WM_LBUTTONUP, None, Some(lp));
                }
                let said = events.try_iter().any(|e| match hit {
                    Hit::Tab(id) => matches!(e, AppEvent::OpenTab(i) if i == *id),
                    Hit::Controls => matches!(e, AppEvent::OpenControls),
                    Hit::Join | Hit::TaskManager => false,
                });
                assert!(said, "{hit:?}");
            }
        }
        let (status, weather, event) = (pills[0].2, pills[1].2, pills[2].2);
        assert!(status.right < weather.left && weather.right < event.left, "{status:?} {weather:?} {event:?}");
        unsafe { assert!(pills.iter().all(|p| GetForegroundWindow() != p.0)) };
        // The island takes most of the middle: the pills make room.
        let screen = with(|b| b.screen.rect).unwrap();
        let side = (240.0 * scale) as i32;
        island_at(vec![RectI { left: screen.left + side, right: screen.right - side, top: screen.top, bottom: screen.top + 300 }]);
        with(|b| {
            assert!(b.pills[0].at.right < screen.left + side && b.pills[2].at.left > screen.right - side);
            assert!(!b.pills[1].fits && b.pills[2].fits);
        });
        assert!(pills.iter().any(|p| p.3.iter().any(|h| h.1 == Hit::Tab(PanelId::Widgets))));
        sync(&Config { topbar: TopbarCfg { enabled: false, ..TopbarCfg::default() }, ..Config::default() }, &dev, &tx);
        unsafe { assert!(pills.iter().all(|p| !IsWindow(Some(p.0)).as_bool())) };
        ISLAND.set(Vec::new());
    }
}
