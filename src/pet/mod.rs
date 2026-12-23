//! The desktop pet: a small companion in a window of its own, without a
//! frame or background. It never takes the keyboard, and only its body takes
//! the mouse; everything else in its window lets clicks through.
//!
//! `mind` decides what it does, `draw` paints it, this module moves the
//! window and brings in what happens on the PC. Lives on the UI thread.

pub mod alone;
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
use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MonitorFromPoint};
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
use crate::config::{Config, PetCfg, PetLook, Theme};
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
use mind::{Act, Event, Field, Habits, Limbs, Mind, Pose};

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
const REDRAW: f64 = 0.2;
/// The same while it does a trick, and while it only goes somewhere: its
/// window moves in every frame, its face hardly changes.
const REDRAW_BUSY: f64 = 0.05;
const REDRAW_ROAM: f64 = 0.09;
/// Nobody has touched the PC for this long: it goes to sleep.
const AWAY_MS: u32 = 3 * 60_000;
/// At or under this much battery it is tired; it recovers a little above.
const LOW: u8 = 20;
const LOW_OVER: u8 = 25;
/// Between frames while the fox goes faster than a pixel or two in each of the
/// usual ones (px/s): about 60 a second.
const FOX_MS: u32 = 15;
const FOX_QUICK: f32 = 60.0;
/// Moving the mouse this far (px) while pressed picks it up.
const DRAG_PX: i32 = 5;
/// How large it is at 100%, next to the drawing's own units.
const SMALL: f32 = 0.5;
/// How fast it goes (DIP/s), always along the bottom edge: walking, after the
/// pointer, and back to its side when something happened.
const WALK: f32 = 95.0;
const CHASE: f32 = 210.0;
const HURRY: f32 = 250.0;
/// The same for the fox, in its drawing's units: its legs set the pace, so a
/// larger one goes faster.
const FOX_WALK: f32 = 50.0;
const FOX_TROT: f32 = 120.0;
/// Santa takes his time; when he hurries he is as fast as the fox.
const SANTA_WALK: f32 = 38.0;
/// It leans and looks ahead as much as it can at this speed (DIP/s).
const FAST: f32 = 170.0;
/// How it falls when it is let go of in the air (DIP/s²).
const GRAVITY: f32 = 2200.0;
/// This close to a place on the way (DIP) it goes on to the next.
const PASSING: f32 = 14.0;
/// It keeps this far from the pointer it runs after (DIP).
const BESIDE: f32 = 34.0;

thread_local! {
    static PET: RefCell<Option<Pet>> = const { RefCell::new(None) };
    /// Whether it is switched on.
    static ON: Cell<bool> = const { Cell::new(false) };
    /// It is all there is of the app (see `alone`).
    static ALONE: Cell<bool> = const { Cell::new(false) };
}

/// Where it rests, kept between runs: its screen, and where in that
/// screen's free area (0..=1 each way). Always at the left or right side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Place {
    screen: String,
    x: f32,
    y: f32,
}

impl Default for Place {
    /// The bottom right of the main screen.
    fn default() -> Self {
        Place { screen: String::new(), x: 1.0, y: 1.0 }
    }
}

fn place_file() -> PathBuf {
    crate::config::data_dir().join("pet.json")
}

/// Where its feet may be (px) on a screen with the free area `work`.
fn field(work: RectI, unit: f32) -> Field {
    let side = 60.0 * unit;
    let left = work.left as f32 + side;
    let top = work.top as f32 + 96.0 * unit;
    (left, top, (work.right as f32 - side).max(left), (work.bottom as f32 - 6.0 * unit).max(top))
}

fn put(place: &Place, f: Field) -> (f32, f32) {
    let part = |p: f32| if p.is_finite() { p.clamp(0.0, 1.0) } else { 1.0 };
    (f.0 + (f.2 - f.0) * part(place.x), f.1 + (f.3 - f.1) * part(place.y))
}

/// Its place at a side: the nearer one, on the ground.
fn at_a_side(p: Place) -> Place {
    Place { x: if p.x < 0.5 { 0.0 } else { 1.0 }, y: 1.0, ..p }
}

/// Px for one of the drawing's units.
fn unit_for(screen: &MonitorInfo, cfg: &PetCfg) -> f32 {
    screen.scale * cfg.percent() / 100.0 * SMALL
}

fn place_of(at: (f32, f32), f: Field, screen: &str) -> Place {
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
        && [(q.sparkle, p.sparkle), (q.bolt, p.bolt), (q.alert, p.alert), (q.sweat, p.sweat), (q.hearts, p.hearts), (q.notes, p.notes)].iter().all(|(a, b)| near(*a, *b))
}

/// Puts `hwnd` right in front of the windows of `class` that cover it, and of
/// nothing else: menus and tips stay in front of it.
fn in_front_of(hwnd: HWND, class: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDPREV, GetClassNameW, GetWindow, HWND_TOPMOST, SWP_NOMOVE};
    let above = |h: HWND| unsafe { GetWindow(h, GW_HWNDPREV) }.ok().filter(|h| !h.is_invalid());
    let is_one = |h: HWND| {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut name) } as usize;
        String::from_utf16_lossy(&name[..n]) == class
    };
    // The order may change meanwhile, so this ends somewhere.
    let Some(front) = std::iter::successors(above(hwnd), |h| above(*h)).take(1000).filter(|h| is_one(*h)).last() else { return };
    let after = above(front).unwrap_or(HWND_TOPMOST);
    let _ = unsafe { SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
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
    gait: draw::Gait,
    /// How far it has stood up, 0..=1, at an even pace.
    stood: f32,
    /// Whether it has somewhere to go.
    going: bool,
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
    /// Where it rests.
    home: Place,
    /// The place it is on its way to, and which way of the trip that is.
    goal: Option<(u32, (f32, f32))>,
    /// Px/s.
    speed: (f32, f32),
    moving: bool,
    /// How far it is hidden behind the edge (px, to the right).
    peek: f32,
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
    Habits { roam: cfg.roam && !still, reactions: cfg.reactions, pace: cfg.pace, upright: cfg.look.upright() }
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
        // Without it Windows now and then shows the whole texture the drawing is
        // a part of, for one frame, when `shift` tilts the picture.
        visual.SetClip(&dev.compositor.CreateInsetClip()?)?;
        target.SetRoot(&visual)?;
        let unit = unit_for(&screen, &cfg.pet);
        let home = at_a_side(place.clone());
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
            gait: draw::Gait::default(),
            stood: 0.0,
            going: false,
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
            at: put(&home, field(work, unit)),
            home,
            screen,
            work,
            mind,
            limbs,
            goal: None,
            speed: (0.0, 0.0),
            moving: false,
            peek: 0.0,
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
        unit_for(&self.screen, &self.cfg)
    }

    fn field(&self) -> Field {
        field(self.work, self.unit())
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
            let place = place_of(self.at, self.field(), &self.screen.id);
            self.work = work;
            self.at = put(&place, self.field());
            self.goal = None;
        }
        let busy = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE);
        let show = !busy && !screen_state(&app_windows(self.screen.rect), self.screen.rect).0;
        self.show(show);
        self.before_dock();
    }

    /// The dock doesn't cover it.
    fn before_dock(&self) {
        if self.visible {
            in_front_of(self.hwnd, crate::taskbar::BAR_CLASS);
        }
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
            _ if self.walks() && self.speed.0.abs() > FOX_QUICK && !self.saving => FOX_MS,
            _ => (if self.moving { mind::MOVING_MS } else { self.mind.frame_ms() }) * if self.saving { 2 } else { 1 },
        };
        if ms != self.frame_ms {
            self.frame_ms = ms;
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_FRAME, ms, None);
            }
        }
    }

    /// Where it goes now (px) and how fast (DIP/s); `None`: it stays.
    fn aim(&mut self, cursor: Option<(f32, f32)>) -> Option<((f32, f32), f32)> {
        let (f, dip) = (self.field(), self.screen.scale);
        let home = put(&self.home, f);
        match self.mind.act {
            Act::Held | Act::Happy => None,
            Act::Roam => {
                let (leg, back) = self.mind.leg();
                if back {
                    return Some((home, WALK));
                }
                let to = match self.goal {
                    Some((l, to)) if l == leg => to,
                    _ => {
                        let x = self.mind.chance();
                        mind::somewhere(f, x)
                    }
                };
                self.goal = Some((leg, to));
                Some((to, WALK))
            }
            Act::Chase => {
                let (x, _) = cursor?;
                let side = if self.at.0 < x { -1.0 } else { 1.0 };
                Some((((x + side * BESIDE * dip).clamp(f.0, f.2), f.3), CHASE))
            }
            _ if self.mind.is_out() => None,
            _ => Some((home, HURRY)),
        }
    }

    /// Whether it has legs to walk with; the others waddle.
    fn walks(&self) -> bool {
        matches!(self.cfg.look, PetLook::Fox | PetLook::Santa)
    }

    /// Its walking pace, in its drawing's units a second.
    fn walk(&self) -> f32 {
        if self.cfg.look == PetLook::Santa { SANTA_WALK } else { FOX_WALK }
    }

    /// The fox (and Santa) stands up and turns round before it goes, and sits down when it
    /// is there. How much of its speed it may have now, 0..=1.
    fn ready(&mut self, way: Option<f32>, dt: f32) -> f32 {
        let (dip, unit) = (self.screen.scale, self.unit());
        let start = if self.going || self.mind.act == Act::Roam { 3.0 } else { 10.0 };
        self.going = way.is_some_and(|w| w.abs() > start * dip);
        let to = if self.going { 1.0 } else { 0.0 };
        self.stood += (to - self.stood).clamp(-dt / 0.45, dt / 0.35);
        self.gait.up = self.stood * self.stood * (3.0 - 2.0 * self.stood);
        let ahead = way.filter(|_| self.going).map_or(self.gait.facing, f32::signum);
        let wanted = ahead;
        // It never stops half way round, and slows down before it turns.
        let ahead = if self.going && self.speed.0 * ahead > -8.0 * unit { ahead } else if self.gait.facing < 0.0 { -1.0 } else { 1.0 };
        self.gait.facing = (self.gait.facing + (ahead - self.gait.facing).clamp(-dt / 0.2, dt / 0.2)).clamp(-1.0, 1.0);
        let fast = self.speed.0.abs() / unit;
        let run = ((fast - 60.0) / 40.0).clamp(0.0, 1.0);
        self.gait.run += (run - self.gait.run) * (1.0 - (-6.0 * dt).exp());
        // As many steps as the way takes: its paws don't slide.
        self.gait.phase = (self.gait.phase + fast * dt / self.gait.round(self.cfg.look)).fract();
        if self.going { self.gait.up * (self.gait.facing * wanted).max(0.0) } else { 1.0 }
    }

    /// Moves it for `dt` seconds.
    fn travel(&mut self, cursor: Option<(f32, f32)>, now: f64, dt: f32) {
        if self.drag.is_some() {
            (self.speed, self.moving) = ((0.0, 0.0), false);
            self.ready(None, dt);
            return;
        }
        if self.still {
            // Without animations it is simply there.
            (self.at, self.speed, self.moving) = (put(&self.home, self.field()), (0.0, 0.0), false);
            return;
        }
        let dip = self.screen.scale;
        let ground = self.field().3;
        if self.at.1 < ground {
            // Let go of in the air: it falls, and goes on from there.
            self.speed = (self.speed.0 * (-3.0 * dt).exp(), self.speed.1 + GRAVITY * dip * dt);
            self.at.1 = (self.at.1 + self.speed.1 * dt).min(ground);
            if self.at.1 >= ground {
                self.speed.1 = 0.0;
            }
            self.moving = true;
            self.ready(None, dt);
            return;
        }
        let aim = self.aim(cursor);
        // Only ever along the ground.
        let way = (aim.map_or(0.0, |(to, _)| to.0 - self.at.0), 0.0f32);
        let far = way.0.abs();
        let ready = if self.walks() { self.ready(aim.map(|_| way.0), dt) } else { 1.0 };
        let aim = aim.map(|(to, pace)| match self.walks() {
            true => (to, if pace == WALK { self.walk() } else { FOX_TROT } * self.unit() / dip * ready),
            false => (to, pace),
        });
        if aim.is_some() && far < 0.7 && self.speed.0.hypot(self.speed.1) < 12.0 * dip {
            self.at = (self.at.0 + way.0, self.at.1 + way.1);
            self.speed = (0.0, 0.0);
        } else {
            self.speed = match aim {
                Some((_, pace)) => mind::steer(self.speed, way, pace * dip, dt),
                None => (self.speed.0 * (-5.0 * dt).exp(), self.speed.1 * (-5.0 * dt).exp()),
            };
            let f = self.field();
            self.at = ((self.at.0 + self.speed.0 * dt).clamp(f.0, f.2), (self.at.1 + self.speed.1 * dt).clamp(f.1, f.3));
        }
        // Standing up, sitting down and turning are movements too.
        let shifts = self.walks() && (self.stood > 0.0 || self.gait.facing.abs() < 1.0);
        self.moving = shifts || self.speed.0.hypot(self.speed.1) > 2.0 * dip;
        if self.mind.act == Act::Roam {
            let back = self.mind.leg().1;
            if far < if back { 1.5 } else { PASSING } * dip {
                self.mind.arrived(now);
            }
        } else if self.moving {
            self.mind.hold(now);
        }
    }

    /// How far it is behind the edge now (px), unless another screen is there.
    fn hiding(&self, now: f64) -> f32 {
        let hidden = self.mind.hidden(now);
        if hidden <= 0.0 {
            return 0.0;
        }
        let out = if self.home.x < 0.5 { -1.0 } else { 1.0 };
        let r = self.screen.rect;
        let beyond = POINT { x: if out < 0.0 { r.left - 20 } else { r.right + 20 }, y: self.at.1 as i32 };
        if !unsafe { MonitorFromPoint(beyond, MONITOR_DEFAULTTONULL) }.is_invalid() {
            return 0.0;
        }
        out * hidden * 108.0 * self.unit()
    }

    fn frame(&mut self) {
        let now = self.now();
        let dt = ((now - self.last) as f32).clamp(0.0, 0.25);
        self.last = now;
        self.mind.tick(now);
        let mut cursor = POINT::default();
        let seen = unsafe { GetCursorPos(&mut cursor) }.is_ok();
        self.travel(seen.then_some((cursor.x as f32, cursor.y as f32)), now, dt);

        let unit = self.unit();
        let mut pose = self.mind.pose(now, self.still);
        let part = |v: f32| (v / (FAST * self.screen.scale)).clamp(-1.0, 1.0);
        let (stride, rise) = (part(self.speed.0), part(self.speed.1));
        let stride = if self.walks() { (self.speed.0 / (self.walk() * self.unit())).clamp(-0.8, 0.8) } else { stride };
        if !self.walks() {
            pose.lean += if self.cfg.look.upright() { 1.5 } else { 5.0 } * stride;
        } else if matches!(self.mind.act, Act::Roam | Act::Chase) {
            // Its legs carry it; it doesn't waddle.
            (pose.lean, pose.lift, pose.steps) = (0.0, 0.0, 0.0);
        }
        if self.moving && !self.walks() && !matches!(self.mind.act, Act::Roam | Act::Chase) {
            pose.steps = 1.0;
        }
        self.peek = self.hiding(now);
        if self.still {
            self.limbs = Limbs::new(pose);
        } else {
            self.limbs.step(pose, dt);
        }
        let pose = self.limbs.pose();
        let middle = (self.at.0 + self.peek, self.at.1 - (draw::BODY + pose.lift) * unit);
        let to = (cursor.x as f32 - middle.0, cursor.y as f32 - middle.1);
        if self.drag.is_none() {
            // Small as it is, it can still be caught.
            let reach = (draw::BODY * 1.2 * unit).max(16.0 * self.screen.scale);
            let over = seen && to.0.hypot(to.1) <= reach;
            set_click_through(self.hwnd, self.cfg.click_through || !over);
        }
        if !self.still {
            // Looks where it goes, else at the pointer.
            let far = to.0.hypot(to.1) + 90.0 * unit;
            let want = if self.moving && self.mind.act != Act::Chase { (stride, rise * 0.7) } else { (to.0 / far, to.1 / far) };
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
            true => draw::Moment { time: 0.0, gaze: (0.0, 0.0), blink: 1.0, turn: 0.0, gait: draw::Gait { up: 0.0, ..self.gait } },
            // A time that starts over now and then stays exact in an f32.
            false => draw::Moment { time: (now % 3600.0) as f32, gaze: self.gaze, blink: mind::blink(now), turn: self.mind.turn(now), gait: self.gait },
        };
        if let Some(d) = &self.drawn {
            let same = match self.still {
                true => d.pose == pose,
                false if self.drag.is_some() => false,
                // Every frame of its steps, or they stutter.
                false if self.walks() && self.moving => false,
                false if self.mind.act.rests() && !self.moving => now - d.at < REDRAW && looks_alike(d, &pose, &m),
                false => {
                    let turning = (m.turn - d.m.turn).abs() > 0.02;
                    let every = if self.mind.act == Act::Roam && !turning { REDRAW_ROAM } else { REDRAW_BUSY };
                    self.mind.act != Act::Spin && now - d.at < every
                }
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
        let x = (self.at.0 + self.peek - draw::FOOT.0 * unit).round() as i32;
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
        let place = place_of(self.at, self.field(), &self.screen.id);
        if let Some(s) = screen_for(&place.screen) {
            self.set_screen(s);
            self.at = put(&place, self.field());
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

    /// Let go: petted when it wasn't moved, else it now lives at the nearest
    /// side, at the height it was put down.
    fn release(&mut self) {
        let Some(d) = self.drag.take() else { return };
        if !d.lifted {
            self.tell(Event::Petted);
            return;
        }
        let f = self.field();
        self.at = (self.at.0.clamp(f.0, f.2), self.at.1.clamp(f.1, f.3));
        self.speed = (0.0, 0.0);
        self.home = at_a_side(place_of(self.at, f, &self.screen.id));
        self.tell(Event::Dropped);
        if let Err(e) = crate::kept::save(&place_file(), &self.home) {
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
        let f = self.field();
        self.at = (self.at.0.clamp(f.0, f.2), self.at.1.clamp(f.1, f.3));
        self.goal = None;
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
    ON.set(cfg.pet.enabled);
    if !cfg.pet.enabled {
        shutdown();
        return;
    }
    if PET.with(|p| p.try_borrow().is_ok_and(|p| p.is_some())) {
        with(|p| p.set_config(cfg));
        return;
    }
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
    if matches!(e, AppEvent::WorkArea) {
        // The dock came, went or moved: it stands above that at once.
        with(Pet::look);
    }
    if let AppEvent::AgentActivity(all) = e {
        with(|p| p.agents(all));
    }
}

/// The dock has just come in front of other windows.
pub fn dock_raised() {
    with(|p| p.before_dock());
}

/// The timer in the Widgets tab ran to its end.
pub fn timer_ended() {
    with(|p| p.tell(Event::Finished));
}

/// Whether it is switched on, for the menus and buttons that switch it.
pub fn is_on() -> bool {
    ON.get()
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
        let _ = AppendMenuW(menu, MF_STRING, HIDE, &HSTRING::from(if ALONE.get() { tr("Quit") } else { tr("Hide pet") }));
        if !ALONE.get() {
            let _ = AppendMenuW(menu, MF_STRING, SETTINGS, &HSTRING::from(tr("Settings")));
        }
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
    fn the_dock_doesnt_cover_it() {
        use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDPREV, GetWindow};
        let make = || unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("Static"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap() };
        let covers = |top: HWND, under: HWND| std::iter::successors(Some(under), |h| unsafe { GetWindow(*h, GW_HWNDPREV) }.ok()).take(1000).any(|h| h == top);
        let (pet, dock) = (make(), make());
        assert!(covers(dock, pet), "the later one is in front");
        in_front_of(pet, "Static");
        assert!(covers(pet, dock));
        for h in [pet, dock] {
            unsafe { DestroyWindow(h).unwrap() };
        }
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
    fn it_rests_at_the_nearer_side_on_the_ground() {
        let f = field(RectI { left: 0, top: 0, right: 1920, bottom: 1040 }, 1.0);
        for (x, side) in [(300.0, f.0), (1500.0, f.2)] {
            let home = put(&at_a_side(place_of((x, 500.0), f, "")), f);
            assert!((home.0 - side).abs() < 0.01 && (home.1 - f.3).abs() < 0.01);
        }
        assert_eq!(at_a_side(Place::default()), Place::default());
    }

    #[test]
    fn it_is_half_the_drawing() {
        let screen = MonitorInfo { scale: 1.5, ..screen_for("").unwrap_or_else(|| panic!("a screen")) };
        assert!((unit_for(&screen, &PetCfg::default()) - 0.75).abs() < 1e-4);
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
        assert!(is_on());
        let from = feet();
        let body = (from.0, from.1 - 15.0);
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

        // It lives at the nearest side from now on, and goes there.
        let home = PET.with(|p| p.borrow().as_ref().unwrap().home.clone());
        assert!(home.x == 1.0 && home.y == 1.0, "{home:?}");
        let since = Instant::now();
        while since.elapsed().as_secs_f32() < 6.0 {
            with(Pet::frame);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let there = feet();
        assert!((there.0 - from.0).abs() < 1.0 || act() != Act::Idle, "{there:?}, {:?}", act());

        let mut off = cfg.clone();
        off.pet.enabled = false;
        sync(&off, &dev, &tx);
        unsafe { assert!(!IsWindow(Some(hwnd)).as_bool()) };
        assert!(!is_on());
        sync(&cfg, &dev, &tx);
        let again = PET.with(|p| p.borrow().as_ref().map(|p| p.hwnd)).expect("back again");
        unsafe { assert!(IsWindowVisible(again).as_bool()) };
        assert!(is_on());
        shutdown();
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
        let pose = Mind::new(1, 0.0, Habits { roam: false, reactions: true, pace: Default::default(), upright: false }).pose(1.0, false);
        time("nothing", &|_| {});
        time("an empty drawing", &|_| draw_on(&surface, &dev.dwrite, &text, &theme, 1.25, |_| {}).unwrap());
        let kit = draw::Kit::default();
        time("the pet", &|i| {
            let m = draw::Moment { time: i as f32 * 0.045, gaze: (0.0, 0.0), blink: 1.0, turn: 0.0, ..Default::default() };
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

    /// Films the pet over a plain window of the test's own while it is turned
    /// round again and again: no picture may lack it or show anything beside it.
    #[test]
    #[ignore = "covers part of the screen for a few seconds"]
    fn it_does_not_flicker_when_it_turns() {
        use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GdiFlush, ReleaseDC, SRCCOPY, SelectObject};
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
        const W: i32 = 700;
        const H: i32 = 260;
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let (tx, _events) = EventSender::new(HWND::default());
        let screen = screen_for("").unwrap();
        let (x0, y0) = (screen.rect.left + 200, screen.rect.top + 300);
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        // SS_GRAYRECT: one plain grey (160).
        let ground = unsafe { CreateWindowExW(ex, w!("STATIC"), w!(""), WS_POPUP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(5), x0, y0, W, H, None, None, None, None).unwrap() };
        unsafe {
            let _ = ShowWindow(ground, SW_SHOWNOACTIVATE);
        }
        sync(&Config { pet: PetCfg { reactions: false, ..PetCfg::default() }, ..Config::default() }, &dev, &tx);
        let mut side = 0;
        with(|p| {
            side = p.side;
            p.work = RectI { left: x0 + 40, top: y0 + 40, right: x0 + W - 40, bottom: y0 + H - 40 };
            p.at = (p.field().0, p.field().3);
            unsafe {
                let _ = KillTimer(Some(p.hwnd), TIMER_LOOK);
            }
        });
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let film = std::thread::spawn(move || unsafe {
            let from = GetDC(None);
            let dc = CreateCompatibleDC(Some(from));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, bmp.into());
            let started = Instant::now();
            // For each picture: when, how much there is on the grey, how wide.
            let mut all: Vec<(f32, f32, f32)> = Vec::new();
            while stopped.try_recv().is_err() {
                BitBlt(dc, 0, 0, W, H, Some(from), x0, y0, SRCCOPY).unwrap();
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, (W * H * 4) as usize);
                let (mut mass, mut left, mut right) = (0.0f32, W, 0);
                for (i, c) in px.chunks_exact(4).enumerate() {
                    let off = (0..3).map(|k| (c[k] as i32 - 160).abs()).max().unwrap();
                    if off > 50 {
                        let x = i as i32 % W;
                        (mass, left, right) = (mass + 1.0, left.min(x), right.max(x));
                    }
                }
                all.push((started.elapsed().as_secs_f32(), mass, (right - left) as f32));
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            SelectObject(dc, old);
            let _ = (DeleteObject(bmp.into()), DeleteDC(dc), ReleaseDC(None, from));
            all
        });
        let (since, mut turned) = (Instant::now(), 0);
        while since.elapsed().as_secs_f32() < 12.0 {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            let n = (since.elapsed().as_secs_f32() / 0.55) as i32;
            with(|p| {
                p.mind.act = Act::Idle;
                p.home.x = (n % 2) as f32;
                p.home.y = ((n / 2) % 2) as f32;
            });
            turned = n;
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        stop.send(()).unwrap();
        let all = film.join().unwrap();
        shutdown();
        unsafe { DestroyWindow(ground).unwrap() };
        let all = &all[20..];
        let mut sizes: Vec<f32> = all.iter().map(|a| a.1).collect();
        sizes.sort_by(f32::total_cmp);
        let usual = sizes[sizes.len() / 2];
        let wide = side as f32;
        let wrong: Vec<_> = all.iter().filter(|a| a.1 < 0.8 * usual || a.2 > wide).collect();
        println!("{} pictures, {turned} turns, usually {usual} px of it", all.len());
        assert!(all.len() > 200 && usual > 500.0, "it was filmed");
        assert!(wrong.is_empty(), "{} wrong pictures: {:?}", wrong.len(), &wrong[..wrong.len().min(8)]);
    }

    #[test]
    fn a_new_face_is_drawn_and_breathing_is_not() {
        let m = draw::Moment { time: 1.0, gaze: (0.0, 0.0), blink: 1.0, turn: 0.0, ..Default::default() };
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
