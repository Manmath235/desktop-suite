//! The desktop pet: a small companion in a window of its own, without a
//! frame or background. It never takes the keyboard, and only its body takes
//! the mouse; everything else in its window lets clicks through.
//!
//! `mind` decides what it does, `draw` paints it, this module moves the
//! window and brings in what happens on the PC. Lives on the UI thread.

mod draw;
mod mind;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Once;
use std::sync::mpsc::Sender;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, SpriteVisual};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, GetCursorPos, IDC_HAND, KillTimer, LWA_ALPHA, LoadCursorW, MA_NOACTIVATE, MF_STRING,
    RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOREDRAW, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use crate::agents::{Session, State};
use crate::config::{Config, PetCfg, Theme};
use crate::events::{AppEvent, EventSender};
use crate::i18n::tr;
use crate::layout::RectI;
use crate::log;
use crate::monitors::{self, MonitorInfo};
use crate::render::device::RenderDevice;
use crate::ui::hover::animations_on;
use crate::ui::painter::{TextCache, draw_on};
use crate::window::foreground::{app_windows, screen_state};
use crate::window::overlay::set_click_through;
use crate::window::tray::{TrayCommand, theme_menus, wants_dark_menu};
use mind::{Act, Event, Habits, Limbs, Mind, Pose};

const CLASS: PCWSTR = w!("DesktopPet");
/// Not in the `windows` features that are on.
const WM_POWERBROADCAST: u32 = 0x0218;
const TIMER_FRAME: usize = 1;
const TIMER_LOOK: usize = 2;
/// How often it looks at the state of things: who is there, what is full
/// screen.
const LOOK_MS: u32 = 2000;
/// Between frames when Windows' animations are off.
const STILL_MS: u32 = 400;
/// At rest it is drawn anew this often (s); between that the compositor
/// moves the picture there is, which costs next to nothing.
const REDRAW: f64 = 0.125;
/// The same while it walks or looks about: its window moves in every frame.
const REDRAW_WALKING: f64 = 0.03;
/// Nobody has touched the PC for this long: it goes to sleep.
const AWAY_MS: u32 = 3 * 60_000;
/// At or under this much battery it is tired; it recovers a little above.
const LOW: u8 = 20;
const LOW_OVER: u8 = 25;
/// Moving the mouse this far (px) while pressed picks it up.
const DRAG_PX: i32 = 5;
/// Its walking speed, and how far from its place it goes when that isn't the
/// bottom edge (DIP).
const WALK: f32 = 52.0;
const NEAR: f32 = 160.0;
/// The longest walk along the bottom edge (DIP).
const STROLL: f32 = 420.0;

thread_local! {
    static PET: RefCell<Option<Pet>> = const { RefCell::new(None) };
    /// Put away from the menu, until asked back.
    static AWAY: Cell<bool> = const { Cell::new(false) };
}

/// Where it stands, kept between runs: its screen, and where in that
/// screen's free area (0..=1 each way).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Place {
    screen: String,
    x: f32,
    y: f32,
}

impl Default for Place {
    /// The bottom right of the main screen, off the corner.
    fn default() -> Self {
        Place { screen: String::new(), x: 0.88, y: 1.0 }
    }
}

fn place_file() -> PathBuf {
    crate::config::data_dir().join("pet.json")
}

/// Where its feet may be (px) on a screen with the free area `work`.
fn field(work: RectI, unit: f32) -> (f32, f32, f32, f32) {
    let side = 60.0 * unit;
    let left = work.left as f32 + side;
    let top = work.top as f32 + 96.0 * unit;
    (left, top, (work.right as f32 - side).max(left), (work.bottom as f32 - 6.0 * unit).max(top))
}

fn put(place: &Place, f: (f32, f32, f32, f32)) -> (f32, f32) {
    let part = |p: f32| if p.is_finite() { p.clamp(0.0, 1.0) } else { 1.0 };
    (f.0 + (f.2 - f.0) * part(place.x), f.1 + (f.3 - f.1) * part(place.y))
}

fn place_of(at: (f32, f32), f: (f32, f32, f32, f32), screen: &str) -> Place {
    let part = |v: f32, from: f32, to: f32| if to > from { ((v - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 };
    Place { screen: screen.into(), x: part(at.0, f.0, f.2), y: part(at.1, f.1, f.3) }
}

/// Whether a coding agent has finished between two lists: one that worked
/// before and is done now. One seen for the first time has not.
fn finished(old: &[Session], new: &[Session]) -> bool {
    new.iter().any(|n| n.state == State::Done && old.iter().any(|o| o.id == n.id && matches!(o.state, State::Working | State::Waiting)))
}

/// Whether the battery is low, given that it was (`low`).
fn is_low(battery: Option<(u8, bool)>, low: bool) -> bool {
    battery.is_some_and(|(percent, plugged)| !plugged && percent <= if low { LOW_OVER } else { LOW })
}

/// Whether what was drawn still shows the same face: only where it stands
/// may differ.
fn looks_alike(d: &Drawn, p: &Pose, m: &draw::Moment) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 0.07;
    let q = &d.pose;
    near(q.eyes * d.m.blink, p.eyes * m.blink)
        && near(d.m.gaze.0, m.gaze.0)
        && near(d.m.gaze.1, m.gaze.1)
        && [(q.joy, p.joy), (q.smile, p.smile), (q.mouth, p.mouth), (q.blush, p.blush), (q.glow, p.glow), (q.steps, p.steps), (q.zzz, p.zzz)].iter().all(|(a, b)| near(*a, *b))
        && [(q.sparkle, p.sparkle), (q.bolt, p.bolt), (q.alert, p.alert), (q.sweat, p.sweat)].iter().all(|(a, b)| near(*a, *b))
}

struct Drawn {
    pose: Pose,
    m: draw::Moment,
    at: f64,
}

struct Drag {
    /// Where it was taken, from its feet.
    grip: (f32, f32),
    from: POINT,
    lifted: bool,
}

struct Pet {
    hwnd: HWND,
    cfg: PetCfg,
    dark: bool,
    dev: RenderDevice,
    tx: EventSender,
    theme: Theme,
    text: TextCache,
    kit: draw::Kit,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    surface: CompositionDrawingSurface,
    /// The drawing's side now (px).
    side: i32,
    screen: MonitorInfo,
    work: RectI,
    mind: Mind,
    limbs: Limbs,
    /// Its feet (px).
    at: (f32, f32),
    /// Where it walks to, and how fast it goes now (px/s).
    goal: Option<f32>,
    speed: f32,
    gaze: (f32, f32),
    start: Instant,
    last: f64,
    /// What was drawn last, and when.
    drawn: Option<Drawn>,
    /// Where the window is (px).
    corner: Cell<(i32, i32, i32)>,
    still: bool,
    saving: bool,
    visible: bool,
    frame_ms: u32,
    drag: Option<Drag>,
    battery: Option<(u8, bool)>,
    low: bool,
    away: bool,
    agents: Option<Vec<Session>>,
    /// Stops looking for coding agents when dropped.
    watch: Option<Sender<()>>,
}

fn habits(cfg: &PetCfg, still: bool) -> Habits {
    Habits { roam: cfg.roam && !still, reactions: cfg.reactions, pace: cfg.pace }
}

fn screen_for(id: &str) -> Option<MonitorInfo> {
    let all = monitors::enumerate();
    all.iter().find(|m| m.id == id).or_else(|| all.iter().find(|m| m.primary)).or(all.first()).cloned()
}

fn new_surface(dev: &RenderDevice, visual: &SpriteVisual, side: i32) -> Result<CompositionDrawingSurface> {
    let surface = dev.create_surface(side as f32, side as f32)?;
    let brush = dev.compositor.CreateSurfaceBrushWithSurface(&surface)?;
    brush.SetStretch(CompositionStretch::None)?;
    brush.SetHorizontalAlignmentRatio(0.0)?;
    brush.SetVerticalAlignmentRatio(0.0)?;
    visual.SetBrush(&brush)?;
    visual.SetSize(Vector2 { x: side as f32, y: side as f32 })?;
    Ok(surface)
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
                hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        });
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let hwnd = CreateWindowExW(ex, CLASS, w!("Desktop pet"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        Ok(hwnd)
    }
}

impl Pet {
    fn new(cfg: &Config, dev: &RenderDevice, tx: &EventSender) -> Result<Pet> {
        let place: Place = crate::kept::load(&place_file());
        let screen = screen_for(&place.screen).ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        let hwnd = create_window()?;
        // From here on the window must go if anything fails.
        let made = Self::fit_out(cfg, dev, tx, hwnd, screen, &place);
        if made.is_err() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        made
    }

    fn fit_out(cfg: &Config, dev: &RenderDevice, tx: &EventSender, hwnd: HWND, screen: MonitorInfo, place: &Place) -> Result<Pet> {
        let interop: ICompositorDesktopInterop = dev.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
        let visual = dev.compositor.CreateSpriteVisual()?;
        target.SetRoot(&visual)?;
        let unit = screen.scale * cfg.pet.percent() / 100.0;
        let side = (draw::SIDE * unit).ceil() as i32;
        let surface = new_surface(dev, &visual, side)?;
        let work = monitors::work_area(screen.rect).unwrap_or(screen.rect);
        let still = !animations_on();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
        let mind = Mind::new(seed, 0.0, habits(&cfg.pet, still));
        let limbs = Limbs::new(mind.pose(0.0, still));
        let theme = cfg.active_theme().clone();
        let mut pet = Pet {
            hwnd,
            cfg: cfg.pet.clone(),
            dark: wants_dark_menu(&theme),
            dev: dev.clone(),
            tx: tx.clone(),
            theme,
            text: TextCache::default(),
            kit: draw::Kit::default(),
            _target: target,
            visual,
            surface,
            side,
            at: put(place, field(work, unit)),
            screen,
            work,
            mind,
            limbs,
            goal: None,
            speed: 0.0,
            gaze: (0.0, 0.0),
            start: Instant::now(),
            last: 0.0,
            drawn: None,
            corner: Cell::default(),
            still,
            saving: false,
            visible: false,
            frame_ms: 0,
            drag: None,
            battery: None,
            low: false,
            away: false,
            agents: None,
            watch: None,
        };
        pet.watch_agents();
        pet.read_power(true);
        pet.look();
        unsafe {
            SetTimer(Some(hwnd), TIMER_LOOK, LOOK_MS, None);
        }
        Ok(pet)
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// Px for one of the drawing's units.
    fn unit(&self) -> f32 {
        self.screen.scale * self.cfg.percent() / 100.0
    }

    fn tell(&mut self, e: Event) {
        let now = self.now();
        self.mind.on(e, now);
        self.pace();
    }

    fn watch_agents(&mut self) {
        if !self.cfg.reactions {
            (self.watch, self.agents) = (None, None);
        } else if self.watch.is_none() {
            self.watch = Some(crate::agents::watch(self.tx.clone()));
        }
    }

    fn agents(&mut self, new: &[Session]) {
        if self.watch.is_none() {
            return;
        }
        let done = self.agents.as_ref().is_some_and(|old| finished(old, new));
        let waiting = new.iter().any(|s| s.state == State::Waiting);
        self.agents = Some(new.to_vec());
        self.tell(Event::AgentWaiting(waiting));
        if done && !waiting {
            self.tell(Event::Finished);
        }
    }

    /// `first`: at the start, a charger that is in isn't news.
    fn read_power(&mut self, first: bool) {
        let mut s = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
            return;
        }
        self.saving = s.SystemStatusFlag == 1;
        let new = crate::controls::system::battery_from(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus);
        let plugged = |b: Option<(u8, bool)>| b.is_some_and(|b| b.1);
        let (was, is) = (plugged(self.battery), plugged(new));
        self.battery = new;
        let low = is_low(new, self.low);
        if low != self.low {
            self.low = low;
            self.tell(Event::BatteryLow(low));
        }
        if is && !was && !first {
            self.tell(Event::Plugged);
        }
    }

    /// Looks at the state of things; runs every `LOOK_MS`.
    fn look(&mut self) {
        let still = !animations_on();
        if still != self.still {
            self.still = still;
            self.drawn = None;
            let now = self.now();
            self.mind.set_habits(habits(&self.cfg, still), now);
        }
        let away = crate::screentime::watch::idle_ms() >= AWAY_MS;
        if away != self.away {
            self.away = away;
            self.tell(Event::UserAway(away));
        }
        if let Some(work) = monitors::work_area(self.screen.rect)
            && work != self.work
        {
            // Keeps standing on the edge when a taskbar comes or goes.
            let unit = self.unit();
            let place = place_of(self.at, field(self.work, unit), &self.screen.id);
            self.work = work;
            self.at = put(&place, field(work, unit));
            self.goal = None;
        }
        let busy = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE);
        let show = !AWAY.get() && !busy && !screen_state(&app_windows(self.screen.rect), self.screen.rect).0;
        self.show(show);
    }

    fn show(&mut self, on: bool) {
        if on == self.visible {
            return;
        }
        self.visible = on;
        if on {
            self.last = self.now();
            self.drawn = None;
            self.frame();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.pace();
        } else {
            self.drag = None;
            if self.mind.act == Act::Held {
                self.tell(Event::Dropped);
            }
            self.frame_ms = 0;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_FRAME);
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    /// Runs the frame timer as fast as what it does now needs.
    fn pace(&mut self) {
        if !self.visible {
            return;
        }
        let ms = match (self.drag.is_some(), self.still) {
            (true, _) => 15,
            (_, true) => STILL_MS,
            _ => self.mind.frame_ms() * if self.saving { 2 } else { 1 },
        };
        if ms != self.frame_ms {
            self.frame_ms = ms;
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_FRAME, ms, None);
            }
        }
    }

    fn walk(&mut self, now: f64, dt: f32) {
        let unit = self.unit();
        if self.mind.act != Act::Wander || self.drag.is_some() {
            self.goal = None;
            self.speed = 0.0;
            return;
        }
        let f = field(self.work, unit);
        let goal = match self.goal {
            Some(g) => g,
            None => {
                let x = self.mind.chance();
                let far = STROLL * unit;
                let span = ((self.at.0 - far).max(f.0), (self.at.0 + far).min(f.2));
                *self.goal.insert(mind::goal(self.at, f.3, span, NEAR * unit, x))
            }
        };
        let left = goal - self.at.0;
        // Starts gently, and slows down when it is nearly there.
        let want = left.signum() * (WALK * unit).min(left.abs() * 2.5);
        self.speed += (want - self.speed) * (1.0 - (-6.0 * dt).exp());
        self.at.0 = (self.at.0 + self.speed * dt).clamp(f.0, f.2);
        if left.abs() < 2.0 * unit {
            self.mind.arrived(now);
        }
    }

    fn frame(&mut self) {
        let now = self.now();
        let dt = ((now - self.last) as f32).clamp(0.0, 0.25);
        self.last = now;
        self.mind.tick(now);
        self.walk(now, dt);

        let mut cursor = POINT::default();
        let seen = unsafe { GetCursorPos(&mut cursor) }.is_ok();
        let unit = self.unit();
        let mut pose = self.mind.pose(now, self.still);
        let stride = (self.speed / (WALK * unit)).clamp(-1.0, 1.0);
        pose.lean += 7.0 * stride;
        if self.still {
            self.limbs = Limbs::new(pose);
        } else {
            self.limbs.step(pose, dt);
        }
        let pose = self.limbs.pose();
        let middle = (self.at.0, self.at.1 - (draw::BODY + pose.lift) * unit);
        let to = (cursor.x as f32 - middle.0, cursor.y as f32 - middle.1);
        if self.drag.is_none() {
            let over = seen && to.0.hypot(to.1) <= draw::BODY * 1.2 * unit;
            set_click_through(self.hwnd, self.cfg.click_through || !over);
        }
        if !self.still {
            // Looks where it walks, else at the pointer.
            let far = to.0.hypot(to.1) + 90.0 * unit;
            let want = if self.goal.is_some() { (stride, 0.0) } else { (to.0 / far, to.1 / far) };
            let ease = 1.0 - (-8.0 * dt).exp();
            self.gaze.0 += (want.0 - self.gaze.0) * ease;
            self.gaze.1 += (want.1 - self.gaze.1) * ease;
        }
        if let Err(e) = self.paint(pose, now) {
            log::debug(&format!("drawing the pet failed: {e}"));
        }
        self.pace();
    }

    fn paint(&mut self, pose: Pose, now: f64) -> Result<()> {
        self.move_window()?;
        let m = match self.still {
            true => draw::Moment { time: 0.0, gaze: (0.0, 0.0), blink: 1.0 },
            // A time that starts over now and then stays exact in an f32.
            false => draw::Moment { time: (now % 3600.0) as f32, gaze: self.gaze, blink: mind::blink(now) },
        };
        if let Some(d) = &self.drawn {
            let same = match self.still {
                true => d.pose == pose,
                false if self.drag.is_some() => false,
                false if self.mind.act.rests() => now - d.at < REDRAW && looks_alike(d, &pose, &m),
                false => matches!(self.mind.act, Act::Wander | Act::Look) && now - d.at < REDRAW_WALKING,
            };
            if same {
                return self.shift(&d.pose, &pose);
            }
        }
        let (look, kit) = (self.cfg.look, &self.kit);
        draw_on(&self.surface, &self.dev.dwrite, &self.text, &self.theme, self.unit(), |p| draw::draw(&p.ctx, kit, look, &pose, &m))?;
        self.shift(&pose, &pose)?;
        self.drawn = Some(Drawn { pose, m, at: now });
        Ok(())
    }

    /// Moves the picture drawn as `from` so that it stands as `to`.
    fn shift(&self, from: &Pose, to: &Pose) -> Result<()> {
        let unit = self.unit();
        self.visual.SetCenterPoint(Vector3 { x: draw::FOOT.0 * unit, y: (draw::FOOT.1 - from.lift) * unit, z: 0.0 })?;
        self.visual.SetScale(Vector3 { x: (1.0 - to.stretch * 0.6) / (1.0 - from.stretch * 0.6), y: (1.0 + to.stretch) / (1.0 + from.stretch), z: 1.0 })?;
        self.visual.SetRotationAngleInDegrees(to.lean - from.lean)?;
        self.visual.SetOffset(Vector3 { x: 0.0, y: (from.lift - to.lift) * unit, z: 0.0 })
    }

    fn move_window(&self) -> Result<()> {
        let unit = self.unit();
        let x = (self.at.0 - draw::FOOT.0 * unit).round() as i32;
        let y = (self.at.1 - draw::FOOT.1 * unit).round() as i32;
        let was = self.corner.replace((x, y, self.side));
        if was == (x, y, self.side) {
            return Ok(());
        }
        let same_size = if was.2 == self.side { SWP_NOSIZE } else { Default::default() };
        unsafe { SetWindowPos(self.hwnd, None, x, y, self.side, self.side, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW | same_size) }
    }

    /// The size or the screen has changed.
    fn resize(&mut self) {
        let side = (draw::SIDE * self.unit()).ceil() as i32;
        if side == self.side {
            return;
        }
        match new_surface(&self.dev, &self.visual, side) {
            Ok(s) => (self.surface, self.side, self.drawn) = (s, side, None),
            Err(e) => log::debug(&format!("sizing the pet failed: {e}")),
        }
    }

    fn set_screen(&mut self, screen: MonitorInfo) {
        self.work = monitors::work_area(screen.rect).unwrap_or(screen.rect);
        self.screen = screen;
        self.resize();
    }

    fn displays_changed(&mut self) {
        let place = place_of(self.at, field(self.work, self.unit()), &self.screen.id);
        if let Some(s) = screen_for(&place.screen) {
            self.set_screen(s);
            self.at = put(&place, field(self.work, self.unit()));
            self.goal = None;
            self.drawn = None;
        }
    }

    fn press(&mut self, from: POINT) {
        self.drag = Some(Drag { grip: (from.x as f32 - self.at.0, from.y as f32 - self.at.1), from, lifted: false });
        self.pace();
    }

    fn pull(&mut self, p: POINT) {
        let Some(d) = &mut self.drag else { return };
        if !d.lifted && (p.x - d.from.x).abs().max((p.y - d.from.y).abs()) < DRAG_PX {
            return;
        }
        let first = !std::mem::replace(&mut d.lifted, true);
        let at = (p.x as f32 - d.grip.0, p.y as f32 - d.grip.1);
        if first {
            self.tell(Event::Grabbed);
        }
        let on = monitors::info_for(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) });
        if let Some(s) = on.filter(|s| *s != self.screen) {
            self.set_screen(s);
        }
        self.at = at;
        let _ = self.move_window();
    }

    /// Let go: put down where it is, or petted when it wasn't moved.
    fn release(&mut self) {
        let Some(d) = self.drag.take() else { return };
        if !d.lifted {
            self.tell(Event::Petted);
            return;
        }
        let f = field(self.work, self.unit());
        self.at = (self.at.0.clamp(f.0, f.2), self.at.1.clamp(f.1, f.3));
        self.tell(Event::Dropped);
        if let Err(e) = crate::kept::save(&place_file(), &place_of(self.at, f, &self.screen.id)) {
            log::debug(&format!("the pet's place wasn't kept: {e}"));
        }
    }

    fn set_config(&mut self, cfg: &Config) {
        self.theme = cfg.active_theme().clone();
        self.dark = wants_dark_menu(&self.theme);
        if self.cfg == cfg.pet {
            return;
        }
        self.cfg = cfg.pet.clone();
        self.drawn = None;
        self.watch_agents();
        let now = self.now();
        self.mind.set_habits(habits(&self.cfg, self.still), now);
        self.resize();
        let f = field(self.work, self.unit());
        self.at = (self.at.0.clamp(f.0, f.2), self.at.1.clamp(f.1, f.3));
        if self.visible {
            self.frame();
        }
    }
}

/// Runs `f` on the pet, if there is one that isn't busy: Windows sends some
/// messages in the middle of a call of ours.
fn with(f: impl FnOnce(&mut Pet)) {
    PET.with(|p| {
        if let Ok(mut p) = p.try_borrow_mut()
            && let Some(pet) = p.as_mut()
        {
            f(pet);
        }
    });
}

/// Makes, changes or removes the pet as the settings say.
pub fn sync(cfg: &Config, dev: &RenderDevice, tx: &EventSender) {
    if !cfg.pet.enabled {
        shutdown();
        return;
    }
    if PET.with(|p| p.try_borrow().is_ok_and(|p| p.is_some())) {
        with(|p| p.set_config(cfg));
        return;
    }
    // Switched on again in Settings: it is wanted.
    AWAY.set(false);
    match Pet::new(cfg, dev, tx) {
        Ok(pet) => PET.with(|p| *p.borrow_mut() = Some(pet)),
        Err(e) => log::debug(&format!("the pet couldn't be made: {e}")),
    }
}

pub fn shutdown() {
    let pet = PET.with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.take()));
    if let Some(pet) = pet {
        let hwnd = pet.hwnd;
        drop(pet);
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

pub fn on_event(e: &AppEvent) {
    if let AppEvent::AgentActivity(all) = e {
        with(|p| p.agents(all));
    }
}

/// The timer in the Widgets tab ran to its end.
pub fn timer_ended() {
    with(|p| p.tell(Event::Finished));
}

/// Whether it is out, for the menu; `None` when it is off in Settings.
pub fn shown() -> Option<bool> {
    PET.with(|p| p.try_borrow().ok().and_then(|p| p.as_ref().map(|_| !AWAY.get())))
}

/// Puts it away, or brings it back.
pub fn toggle() {
    AWAY.set(!AWAY.get());
    with(Pet::look);
}

fn show_menu(hwnd: HWND) {
    let (mut tx, mut dark) = (None, true);
    with(|p| (tx, dark) = (Some(p.tx.clone()), p.dark));
    let Some(tx) = tx else { return };
    theme_menus(dark);
    const HIDE: usize = 1;
    const SETTINGS: usize = 2;
    // Nothing of the pet is borrowed here: it goes on while the menu is open.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, HIDE, &HSTRING::from(tr("Hide pet")));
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
        HIDE => tx.send(AppEvent::Run(TrayCommand::TogglePet)),
        SETTINGS => tx.send(AppEvent::Run(TrayCommand::OpenSettings)),
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Where the pointer was for a mouse message, on the screen (px).
    let at = |lp: LPARAM| {
        let mut p = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
        let _ = unsafe { ClientToScreen(hwnd, &mut p) };
        p
    };
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER if wp.0 == TIMER_FRAME => with(Pet::frame),
        WM_TIMER if wp.0 == TIMER_LOOK => with(Pet::look),
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            with(|p| p.press(at(lp)));
        }
        WM_MOUSEMOVE => with(|p| p.pull(at(lp))),
        WM_LBUTTONUP => {
            with(Pet::release);
            unsafe {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            }
        }
        // Taken away in the middle of a drag.
        WM_CAPTURECHANGED => with(Pet::release),
        WM_RBUTTONUP => show_menu(hwnd),
        WM_POWERBROADCAST => {
            with(|p| p.read_power(false));
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE => with(Pet::displays_changed),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::Agent;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, IsWindow, IsWindowVisible, SendMessageW};

    fn session(id: &str, state: State) -> Session {
        Session { id: id.into(), agent: Agent::Claude, project: "p".into(), state, activity: String::new(), at: 0 }
    }

    #[test]
    fn only_work_that_was_seen_counts_as_finished() {
        let (working, done) = (session("a", State::Working), session("a", State::Done));
        assert!(finished(&[working.clone()], &[done.clone()]));
        assert!(!finished(&[], &[done.clone()]), "done before it was looked for");
        assert!(!finished(&[done.clone()], &[done.clone()]), "only once");
        assert!(!finished(&[working.clone()], &[session("b", State::Done)]), "another one");
        assert!(!finished(&[working.clone()], &[working]));
    }

    #[test]
    fn the_battery_is_low_until_it_is_clearly_not() {
        assert!(is_low(Some((20, false)), false));
        assert!(!is_low(Some((21, false)), false));
        assert!(is_low(Some((24, false)), true), "no going back and forth");
        assert!(!is_low(Some((26, false)), true));
        assert!(!is_low(Some((5, true)), true), "it is charging");
        assert!(!is_low(None, false), "no battery");
    }

    #[test]
    fn it_comes_back_to_where_it_was_put_on_any_screen() {
        let f = field(RectI { left: 0, top: 0, right: 1920, bottom: 1040 }, 1.0);
        let at = (700.0, 500.0);
        let place = place_of(at, f, "one");
        let back = put(&place, f);
        assert!((back.0 - at.0).abs() < 0.01 && (back.1 - at.1).abs() < 0.01);
        let small = field(RectI { left: -800, top: 0, right: 0, bottom: 600 }, 1.5);
        let there = put(&place, small);
        assert!((small.0..=small.2).contains(&there.0) && (small.1..=small.3).contains(&there.1));
    }

    #[test]
    fn a_damaged_place_still_puts_it_on_the_screen() {
        let f = field(RectI { left: 0, top: 0, right: 1920, bottom: 1040 }, 1.0);
        for (x, y) in [(f32::NAN, 0.5), (-4.0, 9.0), (f32::INFINITY, f32::NEG_INFINITY)] {
            let at = put(&Place { screen: String::new(), x, y }, f);
            assert!((f.0..=f.2).contains(&at.0) && (f.1..=f.3).contains(&at.1), "{x} {y}");
        }
    }

    /// A real pet on this desktop, moved by messages rather than the mouse.
    #[test]
    #[ignore = "shows a window for a moment"]
    fn it_can_be_petted_dragged_and_put_away() {
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let cfg = Config { pet: PetCfg { roam: false, ..PetCfg::default() }, ..Config::default() };
        let (tx, _events) = EventSender::new(HWND::default());
        sync(&cfg, &dev, &tx);
        let hwnd = PET.with(|p| p.borrow().as_ref().map(|p| p.hwnd)).expect("a pet");
        let act = || PET.with(|p| p.borrow().as_ref().unwrap().mind.act);
        let feet = || PET.with(|p| p.borrow().as_ref().unwrap().at);
        let send = |msg, x: f32, y: f32| unsafe {
            let mut r = windows::Win32::Foundation::RECT::default();
            GetWindowRect(hwnd, &mut r).unwrap();
            let (x, y) = (x as i32 - r.left, y as i32 - r.top);
            SendMessageW(hwnd, msg, None, Some(LPARAM(((y as u16 as isize) << 16) | x as u16 as isize)));
        };
        assert_eq!(shown(), Some(true));
        let from = feet();
        let body = (from.0, from.1 - 30.0);
        send(WM_LBUTTONDOWN, body.0, body.1);
        send(WM_LBUTTONUP, body.0, body.1);
        assert_eq!((act(), feet()), (Act::Happy, from), "petted, not moved");

        send(WM_LBUTTONDOWN, body.0, body.1);
        send(WM_MOUSEMOVE, body.0 - 2.0, body.1);
        assert_eq!(feet(), from, "a shaky hand doesn't pick it up");
        for i in 1..=10 {
            send(WM_MOUSEMOVE, body.0 - 30.0 * i as f32, body.1 - 20.0 * i as f32);
        }
        assert_eq!(act(), Act::Held);
        send(WM_LBUTTONUP, body.0 - 300.0, body.1 - 200.0);
        let to = feet();
        assert!((to.0 - from.0 + 300.0).abs() <= 2.0 && (to.1 - from.1 + 200.0).abs() <= 2.0, "{from:?} to {to:?}");
        assert_eq!(act(), Act::Happy);
        unsafe { assert_ne!(GetForegroundWindow(), hwnd, "it never takes the keyboard") };

        toggle();
        unsafe { assert!(!IsWindowVisible(hwnd).as_bool()) };
        assert_eq!(shown(), Some(false));
        toggle();
        assert_eq!(shown(), Some(true));
        shutdown();
        unsafe { assert!(!IsWindow(Some(hwnd)).as_bool()) };
        assert_eq!(shown(), None);
    }

    /// What a frame costs on this PC's own graphics; run it by name.
    #[test]
    #[ignore = "needs the real graphics device"]
    fn cost_of_a_frame() {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let (text, theme) = (TextCache::default(), Theme::default());
        let surface = dev.create_surface(220.0, 220.0).unwrap();
        let cpu = || unsafe {
            let mut t = [FILETIME::default(); 4];
            let [a, b, kernel, user] = &mut t;
            GetProcessTimes(GetCurrentProcess(), a, b, kernel, user).unwrap();
            (kernel.dwLowDateTime as f64 + user.dwLowDateTime as f64) / 10_000.0
        };
        let time = |name: &str, f: &dyn Fn(u32)| {
            let (wall, before) = (Instant::now(), cpu());
            for i in 0..200 {
                f(i);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            println!("{name}: {:.2} ms of processor a frame, {:.1} s in all", (cpu() - before) / 200.0, wall.elapsed().as_secs_f32());
        };
        let pose = Mind::new(1, 0.0, Habits { roam: false, reactions: true, pace: Default::default() }).pose(1.0, false);
        time("nothing", &|_| {});
        time("an empty drawing", &|_| draw_on(&surface, &dev.dwrite, &text, &theme, 1.25, |_| {}).unwrap());
        let kit = draw::Kit::default();
        time("the pet", &|i| {
            let m = draw::Moment { time: i as f32 * 0.045, gaze: (0.0, 0.0), blink: 1.0 };
            draw_on(&surface, &dev.dwrite, &text, &theme, 1.25, |p| draw::draw(&p.ctx, &kit, Default::default(), &pose, &m)).unwrap()
        });
        let hwnd = create_window().unwrap();
        time("moving the window", &|i| unsafe { SetWindowPos(hwnd, None, i as i32, 0, 220, 220, SWP_NOACTIVATE | SWP_NOZORDER).unwrap() });
        time("a look at the windows", &|_| {
            let screen = screen_for("").unwrap();
            screen_state(&app_windows(screen.rect), screen.rect);
        });
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    #[test]
    fn a_new_face_is_drawn_and_breathing_is_not() {
        let m = draw::Moment { time: 1.0, gaze: (0.0, 0.0), blink: 1.0 };
        let pose = Pose { eyes: 1.0, lift: 5.0, ..Pose::default() };
        let d = Drawn { pose, m, at: 0.0 };
        assert!(looks_alike(&d, &Pose { lift: 7.0, stretch: 0.02, lean: 1.0, ..pose }, &m));
        assert!(!looks_alike(&d, &pose, &draw::Moment { blink: 0.2, ..m }), "blinking");
        assert!(!looks_alike(&d, &pose, &draw::Moment { gaze: (0.4, 0.0), ..m }), "looking elsewhere");
        assert!(!looks_alike(&d, &Pose { alert: 0.5, ..pose }, &m), "a sign beside it");
    }

    #[test]
    fn a_screen_smaller_than_it_is_no_trouble() {
        let f = field(RectI { left: 0, top: 0, right: 80, bottom: 60 }, 2.0);
        assert!(f.0 <= f.2 && f.1 <= f.3);
        put(&place_of((10.0, 10.0), f, ""), f);
    }
}
