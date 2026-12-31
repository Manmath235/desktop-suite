//! The robot: works at its desk in a corner of the screen, gets up when
//! something needs the user, and holds out a card with it. It takes over the
//! island's messages about meetings, mails, coding agents, to-dos, reminders
//! and the timer; everything else it only counts.
//!
//! `mind` decides what it says and when, `words` how, `notice` what a
//! notification is, `card` draws the message, `claude` finds the session that
//! asked. `life` is what it does meanwhile, `moves` how it gets up and walks,
//! `walk` takes it away from its desk and `chat` is its small talk. This module has the windows and brings in what
//! happens on the PC. Lives on the UI thread. It is made of still pictures:
//! between them nothing runs, and what it waits for has one timer.

pub mod ask;
mod card;
mod chat;
mod claude;
pub mod hook;
mod life;
mod mind;
mod moves;
pub mod notice;
pub mod pipe;
mod walk;
mod words;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Once;
use std::sync::mpsc::Sender;

use serde::{Deserialize, Serialize};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_HARDWARE, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetLastInputInfo, LASTINPUTINFO, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, IDC_HAND, KillTimer, LWA_ALPHA, LoadCursorW,
    MA_NOACTIVATE, MF_SEPARATOR, MF_STRING, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMECHANGE, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use crate::agents::{Session, State};
use crate::calendar::words::DAY_MIN;
use crate::calendar::{feeds, meeting, remind};
use crate::config::{Config, Rgba, RobotCfg, Theme, data_dir};
use crate::events::{AppEvent, EventSender};
use crate::i18n::tr;
use crate::kept;
use crate::layout::{RectF, RectI};
use crate::log;
use crate::monitors::{self, MonitorInfo};
use crate::notifications::store::NotifItem;
use crate::panels::PanelId;
use crate::popups::PopupKind;
use crate::render::device::RenderDevice;
use crate::render::image::{decode_pixels, upload_pbgra};
use crate::taskbar::clock;
use crate::todo::Todo;
use crate::ui::hover::animations_on;
use crate::ui::painter::{Align, TextCache, TextStyle, draw_on};
use crate::window::foreground::{app_windows, screen_state};
use crate::window::tray::{TrayCommand, theme_menus, wants_dark_menu};
use card::{Card, Hit};
use chat::{Chat, Facts, Talk};
use claude::Asked;
use life::{Act, Life, Scene};
use moves::{Cast, RISE_MS, Rig, SIT_MS};
use mind::{Alert, Mind, World};
use pipe::News;
use walk::Walker;
use words::Button;

const CLASS: PCWSTR = w!("DesktopRobot");
/// Not in the `windows` features that are on.
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// The one timer for everything it waits for.
const TIMER_NEXT: usize = 1;
/// The next pose.
const TIMER_POSE: usize = 2;
/// The next thing to do while nothing is to be told.
const TIMER_LIFE: usize = 3;
/// Whether the user is back, only while it has something to tell then.
const TIMER_BACK: usize = 4;
/// The card has faded out.
const TIMER_GONE: usize = 5;
/// How often it thinks of something to say when it doesn't move.
const STILL_MS: u32 = 60_000;
const BACK_MS: u32 = 2_000;
const GONE_MS: u32 = 400;
/// Claude's app and its hook tell of the same question within this time (ms).
const SAME_MS: i64 = 10_000;
/// Nobody has touched the PC for this long: they are away.
const AWAY_MS: u64 = 2 * 60_000;
const QUIET_MS: u64 = 60 * 60_000;
/// How long it is happy.
const HAPPY_MS: u32 = 1400;
/// The first words of the day come this long after the start (ms); with
/// calendars, once those have been read, or after `GREET_LATEST`.
const GREET_AFTER: u64 = 5_000;
const GREET_LATEST: u64 = 25_000;
/// Not before this hour: somebody still up at midnight isn't greeted.
const MORNING: i64 = 4;
/// At or under this much battery a meeting ahead is in danger, when it
/// starts within this long (minutes).
const LOW: u8 = 20;
const MEETING_NEAR: i64 = 60;
/// How tall it is at 100% (DIP), and the pictures' own size (px).
const TALL: f32 = 81.0;
const PICTURE: (f32, f32) = (453.0, 309.0);
/// The width of the walking figure's.
const NARROW: f32 = 170.0;
/// Where it stands beside its desk, in the pictures' units.
const STANDING: f32 = 345.0;
/// The z's over its head while it sleeps: where, and how large (DIP).
const ZS: [(f32, f32, f32); 3] = [(300.0, 62.0, 9.0), (326.0, 36.0, 11.0), (356.0, 6.0, 13.0)];
const Z_BLUE: Rgba = Rgba(0x3B, 0x9C, 0xFF, 0xFF);
/// Free above its head, to hop into (DIP).
const HOP: f32 = 8.0;
/// Where the number is in the picture at the desk, and where the card is
/// held (parts of its height).
const NUMBER: (f32, f32) = (330.0 / 453.0, 62.0 / 309.0);
const HAND: f32 = 0.42;
/// Between the robot and its message's tail, and the message and the screen's
/// edge (DIP).
const APART: f32 = 5.0;
const EDGE: f32 = 8.0;
/// Moving the mouse this far (px) while pressed picks it up.
const DRAG_PX: i32 = 5;

thread_local! {
    static ROBOT: RefCell<Option<Robot>> = const { RefCell::new(None) };
    static ON: Cell<bool> = const { Cell::new(false) };
    /// The switch for Claude Code's questions, as it was last.
    static ANSWERS: Cell<Option<bool>> = const { Cell::new(None) };
    /// The apps that have sent something, for the settings.
    static SENDERS: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

/// One picture file. The walking figure's are narrower than `PICTURE`; the
/// ones that say "over" hold only what differs from the picture beneath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pic {
    Desk,
    /// Holds out the card.
    Stand,
    Hello,
    Happy,
    Think,
    Sleep,
    /// Its desk while it is up.
    Spot,
    /// Over `Desk`.
    Blink,
    Look,
    Keys,
    /// Over `Think`.
    Mug,
    Sip,
    /// Over `Happy`.
    Yawn,
    /// The walking figure's; the far limbs are in the shade.
    Trunk,
    Limb(Part, bool),
}

/// Of an arm and a leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Upper,
    Lower,
    Thigh,
    Shin,
}

impl Pic {
    #[cfg(test)]
    const ALL: [Pic; 18] = [
        Pic::Desk, Pic::Stand, Pic::Hello, Pic::Happy, Pic::Think, Pic::Sleep, Pic::Spot, Pic::Blink, Pic::Look, Pic::Keys, Pic::Mug, Pic::Sip, Pic::Yawn, Pic::Trunk,
        Pic::Limb(Part::Upper, false), Pic::Limb(Part::Lower, false), Pic::Limb(Part::Thigh, true), Pic::Limb(Part::Shin, true),
    ];

    fn file(self) -> &'static [u8] {
        match self {
            Pic::Desk => include_bytes!("../../res/robot/desk.png"),
            Pic::Stand => include_bytes!("../../res/robot/stand.png"),
            Pic::Hello => include_bytes!("../../res/robot/hello.png"),
            Pic::Happy => include_bytes!("../../res/robot/happy.png"),
            Pic::Think => include_bytes!("../../res/robot/think.png"),
            Pic::Sleep => include_bytes!("../../res/robot/sleep.png"),
            Pic::Spot => include_bytes!("../../res/robot/spot.png"),
            Pic::Blink => include_bytes!("../../res/robot/blink.png"),
            Pic::Look => include_bytes!("../../res/robot/look.png"),
            Pic::Keys => include_bytes!("../../res/robot/keys.png"),
            Pic::Mug => include_bytes!("../../res/robot/sip0.png"),
            Pic::Sip => include_bytes!("../../res/robot/sip1.png"),
            Pic::Yawn => include_bytes!("../../res/robot/yawn.png"),
            Pic::Trunk => include_bytes!("../../res/robot/trunk.png"),
            Pic::Limb(Part::Upper, _) => include_bytes!("../../res/robot/upper.png"),
            Pic::Limb(Part::Lower, _) => include_bytes!("../../res/robot/lower.png"),
            Pic::Limb(Part::Thigh, _) => include_bytes!("../../res/robot/thigh.png"),
            Pic::Limb(Part::Shin, _) => include_bytes!("../../res/robot/shin.png"),
        }
    }

    fn width(self) -> f32 {
        if matches!(self, Pic::Trunk | Pic::Limb(..)) { NARROW } else { PICTURE.0 }
    }
}

/// Pictures, the lowest first, and how far each is moved to the right.
type Layers = &'static [(Pic, f32)];

/// The walking figure on its feet, beside its desk.
const GOES: [(Pic, f32); 5] = side(STANDING - moves::MIDDLE);
/// The same turned round.
const COMES: [(Pic, f32); 5] = side(STANDING - NARROW + moves::MIDDLE);

const fn side(x: f32) -> [(Pic, f32); 5] {
    [(Pic::Limb(Part::Shin, false), x), (Pic::Limb(Part::Thigh, false), x), (Pic::Trunk, x), (Pic::Limb(Part::Lower, false), x), (Pic::Limb(Part::Upper, false), x)]
}

/// Of a walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Way {
    Out,
    There,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pose {
    /// Works at its desk.
    Desk,
    Blink,
    /// Looks up from its work.
    Look,
    /// A hand on the keys.
    Keys,
    /// With this many z's.
    Sleep(u8),
    /// Getting up, or sitting down.
    Up,
    /// Holds out the card.
    Tell,
    Hello,
    Happy,
    Think,
    Mug,
    Sip,
    Yawn,
    /// Away from its desk.
    Walk(Way),
}

impl Pose {
    /// Its pictures at the desk, or those of the desk without it.
    fn scene(self) -> Layers {
        match self {
            Pose::Desk | Pose::Up => &[(Pic::Desk, 0.0)],
            Pose::Blink => &[(Pic::Desk, 0.0), (Pic::Blink, 0.0)],
            Pose::Look => &[(Pic::Desk, 0.0), (Pic::Look, 0.0)],
            Pose::Keys => &[(Pic::Desk, 0.0), (Pic::Keys, 0.0)],
            Pose::Sleep(_) => &[(Pic::Sleep, 0.0)],
            _ => &[(Pic::Spot, 0.0)],
        }
    }

    /// Its own pictures while it stands beside the desk.
    fn figure(self) -> Layers {
        const HELLO: f32 = 118.0;
        const HAPPY: f32 = 105.0;
        match self {
            Pose::Tell => &[(Pic::Stand, 0.0)],
            Pose::Hello => &[(Pic::Hello, HELLO)],
            Pose::Happy => &[(Pic::Happy, HAPPY)],
            Pose::Yawn => &[(Pic::Happy, HAPPY), (Pic::Yawn, HAPPY)],
            Pose::Think => &[(Pic::Think, 0.0)],
            Pose::Mug => &[(Pic::Think, 0.0), (Pic::Mug, 0.0)],
            Pose::Sip => &[(Pic::Think, 0.0), (Pic::Sip, 0.0)],
            _ => &[],
        }
    }

    /// Where its head is while it stands (in the pictures' units).
    fn head(self) -> f32 {
        match self {
            Pose::Tell => 317.0,
            Pose::Hello => 360.0,
            Pose::Happy | Pose::Yawn => 331.0,
            _ => 339.0,
        }
    }

    /// At its desk: the number is on it.
    fn sits(self) -> bool {
        matches!(self, Pose::Desk | Pose::Blink | Pose::Look | Pose::Keys | Pose::Sleep(_))
    }

    /// Stands there with something to say.
    fn tells(self) -> bool {
        !self.sits() && !matches!(self, Pose::Up | Pose::Walk(_))
    }

    /// How far the picture is empty at the card's side (part of its width).
    fn spare(self) -> f32 {
        match self {
            Pose::Hello => 0.04,
            Pose::Think | Pose::Mug | Pose::Sip => 0.09,
            _ => 0.0,
        }
    }
}

/// How it stands with `a`.
fn stands(a: &Alert) -> Pose {
    match a {
        Alert::Says { wave: true, .. } | Alert::Chat(Talk::Back | Talk::AllQuiet(..)) => Pose::Hello,
        Alert::Chat(Talk::HowAreYou | Talk::Todos(_)) => Pose::Think,
        Alert::Chat(Talk::Water | Talk::Rest) => Pose::Mug,
        Alert::Chat(Talk::Break(_) | Talk::Late) => Pose::Yawn,
        Alert::Chat(Talk::Glad | Talk::Better) => Pose::Happy,
        Alert::Finished { .. } | Alert::Timer { .. } => Pose::Happy,
        _ => Pose::Tell,
    }
}

/// Kept between runs: its screen, where its middle is along the free area's
/// bottom edge (0..=1), and the last day it said good morning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Place {
    screen: String,
    x: f32,
    greeted: i64,
}

impl Default for Place {
    /// The bottom right of the main screen.
    fn default() -> Self {
        Place { screen: String::new(), x: 1.0, greeted: 0 }
    }
}

fn place_file() -> PathBuf {
    data_dir().join("robot.json")
}

/// Its window (px) for the place `x` along the bottom of `work`.
fn window_at(work: RectI, x: f32, size: (i32, i32)) -> RectI {
    let part = if x.is_finite() { x.clamp(0.0, 1.0) } else { 1.0 };
    let left = work.left + ((work.width() - size.0).max(0) as f32 * part).round() as i32;
    RectI { left, top: work.bottom - size.1, right: left + size.0, bottom: work.bottom }
}

fn part_of(work: RectI, left: i32, w: i32) -> f32 {
    let room = (work.width() - w).max(1) as f32;
    ((left - work.left) as f32 / room).clamp(0.0, 1.0)
}

/// Whether it looks to the left: the card is always towards the middle.
fn faces_left(work: RectI, r: RectI) -> bool {
    r.left + r.right > work.left + work.right
}

/// The message's window (px): its tail ends beside the robot's face, above the
/// hand it holds out, and all of the bubble is on the screen.
fn card_at(work: RectI, robot: RectI, size: (i32, i32), left: bool, spare: i32, scale: f32) -> RectI {
    let px = |d: f32| (d * scale).round() as i32;
    let (margin, tail) = (px(card::MARGIN), px(card::MARGIN - card::TAIL));
    let x = if left { robot.left + spare - px(APART) + tail - size.0 } else { robot.right - spare + px(APART) - tail };
    let y = robot.top + (robot.height() as f32 * HAND) as i32 + margin - size.1;
    let within = |v: i32, from: i32, to: i32| v.min(to).max(from);
    let x = within(x, work.left + px(EDGE) - margin, work.right - px(EDGE) + margin - size.0);
    let y = within(y, work.top + px(EDGE) - margin, work.bottom - px(EDGE) + margin - size.1);
    RectI { left: x, top: y, right: x + size.0, bottom: y + size.1 }
}

/// Turned round, left for right.
fn mirrored(w: u32, px: &[u8]) -> Vec<u8> {
    px.chunks_exact(w as usize * 4).flat_map(|row| row.chunks_exact(4).rev().flatten().copied()).collect()
}

/// Those of `todos` that are due now, not `said` yet, and when the next is.
fn due(todos: &[Todo], said: &HashSet<u64>, now: i64) -> (Vec<Alert>, Option<i64>) {
    let open = || todos.iter().filter(|t| !t.done && !said.contains(&t.added_ms)).filter_map(|t| Some((t, t.due?)));
    let ready = open().filter(|(_, at)| *at <= now).map(|(t, _)| Alert::Todo { text: t.text.clone(), key: t.added_ms }).collect();
    (ready, open().map(|(_, at)| at).filter(|at| *at > now).min())
}

fn tick() -> u64 {
    unsafe { GetTickCount64() }
}

/// How long nobody has touched the PC (ms).
fn idle() -> u64 {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut l) }.as_bool() {
        return 0;
    }
    u64::from((tick() as u32).wrapping_sub(l.dwTime))
}

/// The program in front, by its file's name without ".exe".
fn in_front() -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    let path = crate::sys::exe_path(pid)?;
    Some(std::path::Path::new(&path).file_stem()?.to_string_lossy().to_lowercase())
}

fn screen_for(id: &str) -> Option<MonitorInfo> {
    let all = monitors::enumerate();
    all.iter().find(|m| m.id == id).or_else(|| all.iter().find(|m| m.primary)).or(all.first()).cloned()
}

fn create_window(title: PCWSTR) -> Result<HWND> {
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
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED;
        let hwnd = CreateWindowExW(ex, CLASS, title, WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        Ok(hwnd)
    }
}

fn new_surface(dev: &RenderDevice, visual: &SpriteVisual, size: (i32, i32)) -> Result<CompositionDrawingSurface> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let surface = dev.create_surface(w, h)?;
    let brush = dev.compositor.CreateSurfaceBrushWithSurface(&surface)?;
    brush.SetStretch(CompositionStretch::None)?;
    brush.SetHorizontalAlignmentRatio(0.0)?;
    brush.SetVerticalAlignmentRatio(0.0)?;
    visual.SetBrush(&brush)?;
    visual.SetSize(Vector2 { x: w, y: h })?;
    // It moves about its feet.
    visual.SetCenterPoint(Vector3 { x: w / 2.0, y: h, z: 0.0 })?;
    Ok(surface)
}

struct Drag {
    from: POINT,
    grip: i32,
    lifted: bool,
}

struct Robot {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    visual: SpriteVisual,
    surface: CompositionDrawingSurface,
    pictures: HashMap<(Pic, bool), ID2D1Bitmap1>,
    card: Card,
    cfg: RobotCfg,
    theme: Theme,
    dev: RenderDevice,
    tx: EventSender,
    text: TextCache,
    screen: MonitorInfo,
    work: RectI,
    place: Place,
    at: RectI,
    mind: Mind,
    pose: Pose,
    /// The poses after this one, and how long each lasts (ms).
    poses: VecDeque<(Pose, u32)>,
    /// What the card is about.
    told: Option<Alert>,
    /// When it came (local minutes).
    told_at: i64,
    /// Pose, side and number as drawn last.
    drawn: Option<(Pose, bool, usize)>,
    /// On the screen; it isn't while something fills it.
    seen: bool,
    drag: Option<Drag>,
    sessions: Option<Vec<Session>>,
    /// Looks for coding agents while no tab does; ends when dropped.
    watch: Option<Sender<()>>,
    todos: Vec<Todo>,
    /// How many there are, with and without a time.
    open: usize,
    todos_said: HashSet<u64>,
    /// Notifications it only counted that Windows still has.
    unread: HashSet<u32>,
    /// All that Windows had when it last looked.
    there: HashSet<u32>,
    /// Those of them in which a coding agent asks something.
    asking: Vec<Asking>,
    battery_said: bool,
    greet_from: u64,
    calendars_read: bool,
    life: Life,
    chat: Chat,
    /// The timer for its life runs; whether for sleep.
    beats: Option<bool>,
    /// When nobody was there any more and it fell asleep (ms).
    asleep: Option<u64>,
    walker: Option<Walker>,
    /// What is seen instead of `visual` while it gets up or sits down.
    rise: Option<ContainerVisual>,
    /// Claude Code's questions without an answer, the oldest first.
    asks: Vec<Pending>,
    /// Takes them, if the user wants that.
    server: Option<pipe::Server>,
}

/// An agent's own notification of its question.
struct Asking {
    id: u32,
    agent: String,
    /// When it was heard (Unix ms).
    at_ms: i64,
}

struct Pending {
    id: u64,
    alert: Alert,
    /// Asked in the Claude app, not in a terminal.
    in_app: bool,
    reply: Sender<ask::Answer>,
    told: bool,
}

impl Drop for Robot {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Robot {
    fn new(cfg: &Config, dev: &RenderDevice, tx: &EventSender) -> Result<Robot> {
        let place: Place = kept::load(&place_file());
        let screen = screen_for(&place.screen).ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        let theme = cfg.active_theme().clone();
        let card = Card::new(create_window(w!("Robot message"))?, dev, screen.scale)?;
        let hwnd = create_window(w!("Robot"))?;
        // From here on the window must go if anything fails.
        let made = Self::fit_out(cfg, dev, tx, hwnd, card, screen, place, theme);
        if made.is_err() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        made
    }

    #[allow(clippy::too_many_arguments)]
    fn fit_out(cfg: &Config, dev: &RenderDevice, tx: &EventSender, hwnd: HWND, card: Card, screen: MonitorInfo, place: Place, theme: Theme) -> Result<Robot> {
        let interop: ICompositorDesktopInterop = dev.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
        let root = dev.compositor.CreateContainerVisual()?;
        let visual = dev.compositor.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&visual)?;
        target.SetRoot(&root)?;
        let work = monitors::work_area(screen.rect).unwrap_or(screen.rect);
        let size = size_for(&screen, &cfg.robot);
        let surface = new_surface(dev, &visual, size)?;
        let now = tick();
        let mut r = Robot {
            hwnd,
            _target: target,
            root,
            visual,
            surface,
            pictures: HashMap::new(),
            card,
            cfg: cfg.robot.clone(),
            theme,
            dev: dev.clone(),
            tx: tx.clone(),
            text: TextCache::default(),
            at: window_at(work, place.x, size),
            screen,
            work,
            place,
            mind: Mind::default(),
            pose: Pose::Desk,
            poses: VecDeque::new(),
            told: None,
            told_at: 0,
            drawn: None,
            seen: false,
            drag: None,
            sessions: None,
            watch: None,
            todos: Vec::new(),
            open: 0,
            todos_said: HashSet::new(),
            unread: HashSet::new(),
            there: HashSet::new(),
            asking: Vec::new(),
            battery_said: false,
            greet_from: now + if feeds::feeds().is_empty() { GREET_AFTER } else { GREET_LATEST },
            calendars_read: false,
            life: Life::new(now.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            chat: Chat::new(now),
            beats: None,
            asleep: None,
            walker: None,
            rise: None,
            asks: Vec::new(),
            server: None,
        };
        r.listen();
        r.watch_agents(cfg);
        r.read_todos();
        // What was due before it came is in the first words of the day.
        let minute = remind::now();
        r.todos_said = r.todos.iter().filter(|t| t.due.is_some_and(|d| d <= minute)).map(|t| t.added_ms).collect();
        r.set_window()?;
        r.draw()?;
        r.look();
        Ok(r)
    }

    fn size(&self) -> (i32, i32) {
        size_for(&self.screen, &self.cfg)
    }

    fn watch_agents(&mut self, cfg: &Config) {
        if cfg.panels.iter().any(|p| p == PanelId::Agents.config_name()) {
            self.watch = None;
        } else if self.watch.is_none() {
            self.watch = Some(crate::agents::watch(self.tx.clone()));
        }
    }

    fn world(&self) -> World {
        World { now: tick(), minute: remind::now(), away: idle() >= AWAY_MS, hidden: !self.seen }
    }

    /// The number on its desk.
    fn number(&self) -> usize {
        self.unread.len() + self.mind.unanswered()
    }

    fn tell(&mut self, a: Alert) {
        let w = self.world();
        self.mind.tell(a, w);
        self.follow();
    }

    // ---- what happens on the PC ----

    fn event(&mut self, e: &AppEvent) {
        match e {
            AppEvent::EventSoon { what, at, link, step } => {
                self.tell(Alert::Meeting { what: what.clone(), at: *at, link: link.clone(), step: *step });
                self.check_battery();
            }
            AppEvent::AgentActivity(all) => self.agents(all),
            AppEvent::Question(news) => self.question(news),
            AppEvent::Notifications(items) => self.notices(items),
            AppEvent::CalendarsChanged => {
                if !std::mem::replace(&mut self.calendars_read, true) {
                    self.greet_from = self.greet_from.min(tick() + 1500);
                    self.pace();
                }
                self.check_battery();
            }
            AppEvent::WorkArea => self.look(),
            _ => {}
        }
    }

    /// Coding agents, from their hooks: only what changed since the last list.
    fn agents(&mut self, new: &[Session]) {
        let old = self.sessions.replace(new.to_vec());
        let waits = |all: &[Session], id: &str| all.iter().any(|s| s.id == id && s.state == State::Waiting);
        let w = self.world();
        self.mind.keep(|a| !matches!(a, Alert::Approval { key, aumid: None, ask: None, .. } if !waits(new, key)), w);
        if let Some(old) = old {
            for s in new {
                let was = old.iter().find(|o| o.id == s.id).map(|o| o.state);
                let agent = s.agent.short_name().to_string();
                if s.state == State::Waiting && self.asks.iter().any(|p| p.is_of(&s.id)) {
                    // It can be answered here: no need for another message.
                } else if s.state == State::Waiting && was != Some(State::Waiting) {
                    self.mind.tell(Alert::Approval { key: s.id.clone(), agent, about: s.project.clone(), aumid: None, at_ms: now_ms(), ask: None }, w);
                } else if s.state == State::Done && matches!(was, Some(State::Working | State::Waiting)) {
                    self.mind.tell(Alert::Finished { agent, project: s.project.clone(), note: None }, w);
                }
            }
        }
        self.follow();
    }

    /// The notifications Windows has now: what was dealt with there is dealt
    /// with here.
    fn notices(&mut self, items: &[NotifItem]) {
        SENDERS.with_borrow_mut(|s| s.extend(items.iter().map(|i| i.app.clone()).filter(|a| !a.is_empty())));
        let ids: HashSet<String> = items.iter().map(|i| notice_key(i.id)).collect();
        let w = self.world();
        self.mind.keep(|a| !matches!(a, Alert::Approval { key, aumid: Some(_), .. } if !ids.contains(key)), w);
        self.unread.retain(|id| ids.contains(&notice_key(*id)));
        let now: HashSet<u32> = items.iter().map(|i| i.id).collect();
        self.asking.retain(|a| now.contains(&a.id));
        let gone: HashSet<u32> = std::mem::replace(&mut self.there, now).difference(&self.there).copied().collect();
        // With nobody there, or a full screen, one that goes was not read:
        // some only stay for a moment.
        if !gone.is_empty() && !w.away && !w.hidden {
            self.mind.dealt_with(&gone);
        }
        self.follow();
    }

    /// A new notification from Windows.
    fn notice(&mut self, id: u32, app: &str, title: &str, body: &str, aumid: &str) {
        let about = || notice::about(app, title, body);
        let s = String::from;
        let kind = notice::kind(app, title, body, &self.cfg);
        if kind == notice::Kind::Asks {
            self.asking.push(Asking { id, agent: s(app), at_ms: now_ms() });
        }
        let a = match kind {
            notice::Kind::Counted => {
                self.unread.insert(id);
                return self.follow();
            }
            // The hooks have said so already, with the project's name.
            notice::Kind::Asks if self.sessions.iter().flatten().any(|x| x.state == State::Waiting && app.eq_ignore_ascii_case(x.agent.short_name())) => return,
            // The app's own notification of a question that is here already.
            notice::Kind::Asks if claude::is_app(aumid) && self.asks.iter().any(|p| now_ms() - p.at_ms() <= SAME_MS) => return,
            notice::Kind::Asks => Alert::Approval { key: notice_key(id), agent: s(app), about: about(), aumid: Some(s(aumid)), at_ms: now_ms(), ask: None },
            notice::Kind::Done => Alert::Finished { agent: s(app), project: about(), note: Some(id) },
            notice::Kind::Mail => Alert::Mail { id, at: remind::now(), from: if title.trim().is_empty() { s(app) } else { s(title.trim()) }, text: words::lines(app, "", body).join("\n"), aumid: s(aumid), app: s(app) },
            notice::Kind::Message => Alert::Message { ids: vec![id], at: remind::now(), app: s(app), title: s(title.trim()), text: s(body.trim()), aumid: s(aumid) },
        };
        self.tell(a);
    }

    // ---- Claude Code's questions ----

    /// Takes them, or no longer.
    fn listen(&mut self) {
        if !self.cfg.answers {
            self.server = None;
            self.asks.clear();
            let w = self.world();
            self.mind.keep(|a| !matches!(a, Alert::Approval { ask: Some(_), .. }), w);
        } else if self.server.is_none() {
            self.server = pipe::Server::start(self.tx.clone());
        }
    }

    fn question(&mut self, news: &News) {
        let w = self.world();
        match news {
            News::Asked { id, ask, reply } if self.server.is_some() => {
                let now = now_ms();
                let agent = crate::agents::Agent::Claude.short_name().to_string();
                let alert = Alert::Approval { key: format!("ask:{id}"), agent, about: ask.project.clone(), aumid: None, at_ms: now, ask: Some(ask.clone()) };
                self.mind.keep(|a| !matches!(a, Alert::Approval { aumid: Some(id), at_ms, .. } if claude::is_app(id) && now - at_ms <= SAME_MS), w);
                self.asks.push(Pending { id: *id, alert, in_app: !ask.host.is_empty(), reply: reply.clone(), told: false });
                self.ask_next();
            }
            News::Asked { .. } => {}
            News::Gone(id) => {
                self.asks.retain(|p| p.id != *id);
                let key = format!("ask:{id}");
                self.mind.keep(|a| !matches!(a, Alert::Approval { key: k, .. } if *k == key), w);
                self.follow();
            }
            News::Switched { on, done } => self.tell(words::switched(*on, *done)),
        }
    }

    /// Tells the questions that haven't been told: at once, or when the user
    /// leaves the app that shows them.
    fn ask_next(&mut self) {
        if self.asks.iter().all(|p| p.told) {
            return;
        }
        let there = in_front().is_some_and(|f| f == "claude");
        let mut new = Vec::new();
        for p in self.asks.iter_mut().filter(|p| !p.told && !(there && p.in_app)) {
            p.told = true;
            new.push(p.alert.clone());
        }
        new.into_iter().for_each(|a| self.tell(a));
    }

    /// The user's answer to `a`. A yes counts only from their own hand: no
    /// program that moves the pointer, Claude itself included, can give it.
    fn answer(&mut self, a: &Alert, yes: bool, by_hand: bool) -> bool {
        let Alert::Approval { key, .. } = a else { return false };
        if yes && !by_hand {
            log::debug("robot: a yes that no hand gave opens the question instead");
            self.open(a);
            return false;
        }
        let Some(i) = self.asks.iter().position(|p| matches!(&p.alert, Alert::Approval { key: k, .. } if k == key)) else { return false };
        self.asks.remove(i).reply.send(if yes { ask::Answer::Allow } else { ask::Answer::Deny }).is_ok()
    }

    fn read_todos(&mut self) {
        let all: Vec<Todo> = kept::load(&crate::todo::file());
        self.open = all.iter().filter(|t| !t.done).count();
        self.todos = all.into_iter().filter(|t| !t.done && t.due.is_some()).collect();
    }

    fn todos_changed(&mut self) {
        self.read_todos();
        let w = self.world();
        let open: HashSet<u64> = self.todos.iter().map(|t| t.added_ms).collect();
        self.mind.keep(|a| !matches!(a, Alert::Todo { key, .. } if !open.contains(key)), w);
        self.follow();
    }

    /// Says when the battery won't last through a meeting ahead.
    fn check_battery(&mut self) {
        let low = crate::controls::system::battery().filter(|(percent, plugged)| !plugged && *percent <= LOW);
        let Some((percent, _)) = low else {
            if std::mem::take(&mut self.battery_said) {
                let w = self.world();
                self.mind.keep(|a| !matches!(a, Alert::Battery { .. }), w);
                self.follow();
            }
            return;
        };
        let now = remind::now();
        let next = feeds::between(now, now + MEETING_NEAR).into_iter().filter(|e| !e.all_day && e.start > now).map(|e| e.start).min();
        if let Some(at) = next.filter(|_| !self.battery_said) {
            self.battery_said = true;
            self.tell(Alert::Battery { percent, minutes: at - now });
        }
    }

    // ---- when ----

    /// Everything there may be to do now.
    fn time_passed(&mut self) {
        let w = self.world();
        let (ready, _) = due(&self.todos, &self.todos_said, w.minute);
        for a in ready {
            if let Alert::Todo { key, .. } = &a {
                self.todos_said.insert(*key);
            }
            self.mind.tell(a, w);
        }
        self.mind.tick(w, idle());
        self.catch_up(w);
        self.follow();
    }

    /// Whether the first words of the day are still to be said.
    fn greets(&self, minute: i64) -> bool {
        self.place.greeted != words::day(minute) && minute.rem_euclid(DAY_MIN) >= MORNING * 60
    }

    /// The first words of the day, or what came while nobody was there.
    fn catch_up(&mut self, w: World) {
        if w.hidden || w.away || (w.now < self.greet_from && !self.mind.holds()) {
            return;
        }
        let missed = self.mind.back(w);
        if !self.greets(w.minute) || w.now < self.greet_from {
            if let Some(m) = missed {
                self.mind.tell(words::back(&m), w);
            }
            return;
        }
        self.place.greeted = words::day(w.minute);
        self.keep_place();
        let end = (w.minute.div_euclid(DAY_MIN) + 1) * DAY_MIN;
        let starts: Vec<i64> = feeds::between(w.minute, end).iter().filter(|e| !e.all_day && e.start >= w.minute).map(|e| e.start).collect();
        let due = self.todos.iter().filter(|t| t.due.is_some_and(|d| d < end)).count();
        self.mind.tell(words::hello(w.minute, &starts, due, missed.as_ref()), w);
    }

    /// Sets the one timer for whatever comes first.
    fn pace(&mut self) {
        let now = tick();
        let minute = u64::from(crate::taskbar::clock::delay_now());
        let mut next: Vec<u64> = self.mind.deadline().into_iter().collect();
        if matches!(self.told, Some(Alert::Meeting { .. })) {
            // "Starts in 4 minutes".
            next.push(now + minute);
        }
        if let (_, Some(at)) = due(&self.todos, &self.todos_said, remind::now()) {
            next.push(now + minute + (at - remind::now() - 1).max(0) as u64 * 60_000);
        }
        if self.greets(remind::now()) && self.greet_from > now {
            next.push(self.greet_from);
        }
        // Good morning waits for somebody to be there, too.
        let waits = self.mind.holds() || (self.greet_from <= now && self.greets(remind::now()));
        unsafe {
            match next.into_iter().min() {
                Some(t) => {
                    SetTimer(Some(self.hwnd), TIMER_NEXT, t.saturating_sub(now).clamp(50, 0x7FFF_FFFF) as u32, None);
                }
                None => {
                    let _ = KillTimer(Some(self.hwnd), TIMER_NEXT);
                }
            }
            if waits && !self.mind.is_quiet(now) {
                SetTimer(Some(self.hwnd), TIMER_BACK, BACK_MS, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_BACK);
            }
        }
    }

    /// Looks at what is on the screen: it goes while something fills it.
    fn look(&mut self) {
        if let Some(work) = monitors::work_area(self.screen.rect).filter(|w| *w != self.work) {
            self.work = work;
            self.moved();
        }
        let state = unsafe { SHQueryUserNotificationState() };
        let busy = state.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE || s == QUNS_NOT_PRESENT);
        let seen = !busy && !screen_state(&app_windows(self.screen.rect), self.screen.rect).0;
        if seen != self.seen {
            self.seen = seen;
            if !seen {
                self.mind.interrupted();
                self.rest();
            }
            unsafe {
                let _ = ShowWindow(self.hwnd, if seen { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
        let w = self.world();
        self.looked_at(w);
        self.catch_up(w);
        self.ask_next();
        self.follow();
        self.lives();
    }

    /// The user is in the app that asked: no need to say so.
    fn looked_at(&mut self, w: World) {
        if !self.mind.asks_for_an_app() {
            return;
        }
        if let Some(front) = in_front() {
            self.mind.keep(|a| !matches!(a, Alert::Approval { agent, aumid: Some(_), .. } if agent.to_lowercase() == front), w);
        }
    }

    // ---- what is seen ----

    /// Shows what the mind has decided.
    fn follow(&mut self) {
        self.unread.extend(self.mind.passed_over());
        let shown = self.mind.shown().cloned();
        if shown != self.told {
            let was = std::mem::replace(&mut self.told, shown);
            self.told_at = match &self.told {
                Some(Alert::Mail { at, .. } | Alert::Message { at, .. }) => *at,
                _ => remind::now(),
            };
            if !matches!(self.told, Some(Alert::Chat(_)) | None) {
                self.chat.hush(tick());
            }
            match (&self.told, was) {
                (Some(a), Some(_)) => self.act(&[(stands(a), 0)]),
                (Some(a), None) if self.pose.sits() || stands(a) == Pose::Tell => self.act(&[(Pose::Up, RISE_MS), (stands(a), 0)]),
                (Some(a), None) => self.act(&[(stands(a), 0)]),
                (None, _) => self.act(&[(Pose::Up, SIT_MS), (Pose::Desk, 0)]),
            }
        }
        self.show_card();
        self.next_drawn();
        self.pace();
    }

    /// Back at its desk, at once.
    fn rest(&mut self) {
        self.told = None;
        self.sit();
        self.card.see(false, self.screen.scale);
        self.card.gone();
    }

    /// Leaves off whatever it is doing.
    fn sit(&mut self) {
        self.poses.clear();
        self.pose = Pose::Desk;
        self.is_up();
        self.walker = None;
        self.asleep = None;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_POSE);
        }
    }

    /// Goes through `poses`, each for its time; the last one stays.
    fn act(&mut self, poses: &[(Pose, u32)]) {
        self.poses = poses.iter().copied().filter(|(p, _)| animations_on() || *p != Pose::Up).collect();
        self.next_pose();
    }

    fn next_pose(&mut self) {
        let Some((pose, ms)) = self.poses.pop_front() else { return };
        let was = std::mem::replace(&mut self.pose, pose);
        let same = pose == was;
        unsafe {
            if self.poses.is_empty() {
                let _ = KillTimer(Some(self.hwnd), TIMER_POSE);
            } else {
                SetTimer(Some(self.hwnd), TIMER_POSE, ms.max(10), None);
            }
        }
        if pose == Pose::Up
            && let Err(e) = self.gets_up(was)
        {
            log::debug(&format!("the robot's getting up failed: {e}"));
        }
        if !same && was != Pose::Up && matches!(pose, Pose::Tell | Pose::Hello | Pose::Happy | Pose::Think) {
            let _ = self.hop();
        }
        if !same && pose == Pose::Yawn {
            let _ = self.stretch();
        }
        if !matches!(pose, Pose::Sleep(_) | Pose::Blink | Pose::Desk) {
            self.asleep = None;
        }
        self.walks();
        self.lives();
    }

    /// The next picture of what it does; its message, if any, stays.
    fn next_picture(&mut self) {
        if self.asleep.is_some() && idle() < 1_000 {
            // Somebody is back while it is still falling asleep.
            return self.wake(tick());
        }
        self.next_pose();
        if self.told.is_some() || self.card.seen {
            return self.follow();
        }
        self.next_drawn();
    }

    /// From its desk to how it stands next, or from how it `was` back to it.
    fn gets_up(&mut self, was: Pose) -> Result<()> {
        self.is_up();
        let left = faces_left(self.work, self.at);
        let next = self.poses.front().map_or(Pose::Desk, |p| p.0);
        let down = next.sits();
        let stands = if down { was } else { next };
        // Seen from the side before and after a walk, as it goes.
        let (figure, turned): (Layers, bool) = match stands {
            Pose::Walk(Way::Back) => (&COMES, true),
            Pose::Walk(_) => (&GOES, false),
            p if p.tells() => (p.figure(), false),
            _ => (Pose::Think.figure(), false),
        };
        let cast = Cast { sits: self.sprite(&[(Pic::Desk, 0.0)], left, false)?, desk: self.sprite(&[(Pic::Spot, 0.0)], left, false)?, stands: self.sprite(figure, left, turned)?, head: stands.head() };
        let stage = moves::rise(&self.dev, &cast, self.unit(), left, down)?;
        stage.SetOffset(Vector3 { x: 0.0, y: HOP * self.screen.scale, z: 0.0 })?;
        self.root.Children()?.InsertAtTop(&stage)?;
        self.visual.SetIsVisible(false)?;
        self.rise = Some(stage);
        Ok(())
    }

    /// The picture itself is seen again.
    fn is_up(&mut self) {
        if let Some(stage) = self.rise.take() {
            let _ = self.root.Children().and_then(|c| c.Remove(&stage));
            let _ = self.visual.SetIsVisible(true);
        }
    }

    /// Pictures on something of their own that can be moved about.
    fn sprite(&mut self, layers: &[(Pic, f32)], left: bool, turned: bool) -> Result<SpriteVisual> {
        let unit = self.unit();
        let wide = layers.iter().map(|(p, x)| if *x > 0.0 { PICTURE.0 } else { p.width() }).fold(0.0, f32::max);
        let made = layers.iter().map(|(pic, x)| Ok((self.picture(*pic, left != turned)?, pic.width(), *x))).collect::<Result<Vec<_>>>()?;
        let visual = self.dev.compositor.CreateSpriteVisual()?;
        let surface = new_surface(&self.dev, &visual, ((wide * unit).round() as i32, (PICTURE.1 * unit).round() as i32))?;
        let (scale, unit) = (self.screen.scale, unit / self.screen.scale);
        draw_on(&surface, &self.dev.dwrite, &self.text, &self.theme, scale, |p| {
            for (bmp, w, x) in &made {
                let x = if left { wide - x - w } else { *x };
                p.scaled_image(bmp, RectF { x: x * unit, y: 0.0, w: w * unit, h: PICTURE.1 * unit });
            }
        })?;
        Ok(visual)
    }

    /// Px of one of the pictures' own.
    fn unit(&self) -> f32 {
        self.size().0 as f32 / PICTURE.0
    }

    /// Its figure away from the desk, while it is on a walk.
    fn walks(&mut self) {
        let done = match self.pose {
            Pose::Walk(way) => self.walk(way),
            // Before and after it: the window is there, without its figure.
            Pose::Up => match (&self.walker, self.poses.front()) {
                (Some(w), _) => w.hide(),
                (None, Some((Pose::Walk(_), _))) => self.make_walker(),
                _ => Ok(()),
            },
            _ => {
                self.walker = None;
                Ok(())
            }
        };
        if let Err(e) = done {
            log::debug(&format!("the robot's walk failed: {e}"));
            self.sit();
        }
    }

    fn make_walker(&mut self) -> Result<()> {
        let (left, unit) = (faces_left(self.work, self.at), self.unit());
        let Some(room) = self.room() else { return Ok(()) };
        let mut part = |pic| self.sprite(&[(pic, 0.0)], false, false);
        let mut limb = |upper, lower, far| Ok::<_, windows::core::Error>((part(Pic::Limb(upper, far))?, part(Pic::Limb(lower, far))?));
        let legs = [limb(Part::Thigh, Part::Shin, false)?, limb(Part::Thigh, Part::Shin, true)?];
        let arms = [limb(Part::Upper, Part::Lower, false)?, limb(Part::Upper, Part::Lower, true)?];
        let trunk = part(Pic::Trunk)?;
        let rig = Rig::new(&self.dev, &trunk, legs, arms, unit)?;
        let waves = self.sprite(Pose::Hello.figure(), left, false)?;
        let middle = if left { PICTURE.0 - Pose::Hello.head() } else { Pose::Hello.head() } * unit;
        self.walker = Some(Walker::new(&self.dev, rig, (waves, middle), self.at, left, room, unit)?);
        Ok(())
    }

    fn walk(&mut self, way: Way) -> Result<()> {
        if self.walker.is_none() {
            self.make_walker()?;
        }
        let Some(w) = &self.walker else { return Ok(()) };
        match way {
            Way::Out => w.go(&self.dev),
            Way::There => w.wave(&self.dev),
            Way::Back => w.come_back(&self.dev),
        }
    }

    /// For a walk: its steps and how far they go (px).
    fn room(&self) -> Option<(u32, i32)> {
        walk::room(self.work, self.at, faces_left(self.work, self.at), self.screen.scale, self.unit())
    }

    fn show_card(&mut self) {
        // In its hand only once that is held out.
        let ready = self.seen && self.pose.tells();
        let Some(a) = self.told.as_ref().filter(|_| ready) else {
            if self.card.seen {
                self.card.see(false, self.screen.scale);
                unsafe {
                    SetTimer(Some(self.hwnd), TIMER_GONE, GONE_MS, None);
                }
            }
            return;
        };
        let words = words::Card { time: clock::time_of(self.told_at.rem_euclid(DAY_MIN) as u16), ..words::card(a, remind::now()) };
        let (scale, left) = (self.screen.scale, faces_left(self.work, self.at));
        if let Err(e) = self.card.say(&words, left, &self.dev, &self.text, &self.theme, scale) {
            return log::debug(&format!("drawing the robot's card failed: {e}"));
        }
        let size = self.card.size(scale);
        let spare = (self.at.width() as f32 * self.pose.spare()) as i32;
        if let Err(e) = self.card.place(card_at(self.work, self.at, size, left, spare, scale)) {
            log::debug(&format!("placing the robot's card failed: {e}"));
        }
        self.card.see(true, scale);
    }

    fn picture(&mut self, pic: Pic, left: bool) -> Result<ID2D1Bitmap1> {
        if let Some(b) = self.pictures.get(&(pic, left)) {
            return Ok(b.clone());
        }
        let (w, h, mut px) = decode_pixels(pic.file(), (pic.width().max(PICTURE.1) * self.unit()).round() as u32)?;
        if matches!(pic, Pic::Limb(_, true)) {
            // In the shade of the others.
            px.chunks_exact_mut(4).for_each(|c| (c[0], c[1], c[2]) = ((u32::from(c[0]) * 220 / 256) as u8, (u32::from(c[1]) * 205 / 256) as u8, (u32::from(c[2]) * 205 / 256) as u8));
        }
        let px = if left { mirrored(w, &px) } else { px };
        let bmp = upload_pbgra(&self.dev, w, h, &px)?;
        self.pictures.insert((pic, left), bmp.clone());
        Ok(bmp)
    }

    fn draw(&mut self) -> Result<()> {
        let left = faces_left(self.work, self.at);
        let number = if self.pose.sits() { self.number() } else { 0 };
        let pose = self.pose;
        let want = (pose, left, number);
        if self.drawn == Some(want) {
            return Ok(());
        }
        let layers = pose.scene().iter().chain(pose.figure()).map(|(pic, x)| Ok((self.picture(*pic, left)?, *x))).collect::<Result<Vec<_>>>()?;
        let scale = self.screen.scale;
        let (w, h) = (self.size().0 as f32 / scale, self.size().1 as f32 / scale);
        let accent = self.theme.accent;
        draw_on(&self.surface, &self.dev.dwrite, &self.text, &self.theme, scale, |p| {
            let figure = RectF { x: 0.0, y: HOP, w, h: h - HOP };
            let unit = w / PICTURE.0;
            for (bmp, x) in &layers {
                p.scaled_image(bmp, RectF { x: if left { -x } else { *x } * unit, ..figure });
            }
            if let Pose::Sleep(n) = pose {
                for (x, y, size) in ZS.into_iter().take(usize::from(n)) {
                    let x = (if left { PICTURE.0 - x } else { x }) * unit;
                    let st = TextStyle { size, weight: 700, color: Z_BLUE, align: Align::Center, ..TextStyle::default() };
                    p.text("z", RectF { x: x - 10.0, y: figure.y + y * unit - 5.0, w: 20.0, h: size + 6.0 }, &st);
                }
            }
            if number > 0 {
                let x = if left { 1.0 - NUMBER.0 } else { NUMBER.0 };
                let label = if number > 99 { "99+".to_string() } else { number.to_string() };
                let light = 0.299 * f32::from(accent.0) + 0.587 * f32::from(accent.1) + 0.114 * f32::from(accent.2) > 140.0;
                let ink = if light { Rgba(0x10, 0x10, 0x12, 0xFF) } else { Rgba(0xFF, 0xFF, 0xFF, 0xFF) };
                let st = TextStyle { size: 11.0, weight: 700, color: ink, align: Align::Center, ..TextStyle::default() };
                let bw = (p.text_width(&label, &st).ceil() + 10.0).max(18.0);
                let r = RectF { x: figure.w * x - bw / 2.0, y: figure.y + figure.h * NUMBER.1 - 9.0, w: bw, h: 18.0 };
                p.round_rect(r, 9.0, accent);
                p.text(&label, r, &st);
            }
        })?;
        self.drawn = Some(want);
        Ok(())
    }

    /// A small jump into the new pose.
    fn hop(&self) -> Result<()> {
        if !self.seen || !animations_on() {
            return Ok(());
        }
        let a = self.dev.compositor.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(0.4, -(HOP - 1.0) * self.screen.scale)?;
        a.InsertKeyFrame(1.0, 0.0)?;
        a.SetDuration(TimeSpan { duration: 260 * 10_000 })?;
        self.visual.StartAnimation(&HSTRING::from("Offset.Y"), &a)
    }

    /// Whether it does more than sit there.
    fn moves(&self) -> bool {
        self.cfg.lively && animations_on() && crate::controls::system::energy_saver() != Some(true)
    }

    /// Sets the timer for the next thing it does by itself, while someone can
    /// see it and nothing is to be told.
    fn lives(&mut self) {
        let sleeps = matches!(self.pose, Pose::Sleep(_));
        let free = self.seen && self.poses.is_empty() && self.told.is_none() && (sleeps || self.pose == Pose::Desk);
        let want = (free && (self.cfg.chats || self.moves())).then_some(sleeps);
        if self.beats == want {
            return;
        }
        self.beats = want;
        let ms = match want {
            Some(true) => life::PEEK_MS,
            Some(false) if self.moves() => self.life.pause(),
            _ => STILL_MS,
        };
        unsafe {
            if want.is_some() {
                SetTimer(Some(self.hwnd), TIMER_LIFE, ms, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_LIFE);
            }
        }
    }

    /// Time for something: it wakes up, says something, or does something.
    fn beat(&mut self) {
        let (now, still) = (tick(), idle());
        if matches!(self.pose, Pose::Sleep(_)) {
            if still < u64::from(life::PEEK_MS) * 2 {
                self.wake(now);
            }
            return;
        }
        self.beats = None;
        self.chat.works(now, still < life::SLEEPY_MS);
        if still >= life::SLEEPY_MS && self.moves() {
            self.act(&life::falls_asleep());
            self.asleep = Some(now);
        } else if let Some(t) = self.small_talk(now, still) {
            self.tell(Alert::Chat(t));
        } else if self.moves() {
            let steps = self.room().map(|r| r.0);
            let saving = crate::controls::system::battery().is_some_and(|(_, plugged)| !plugged);
            let act = self.life.next(now, steps.is_some(), saving);
            if act == Act::Nod {
                let _ = self.nod();
            }
            let scene = self.life.scene(act, steps.unwrap_or(0));
            self.play(&scene);
        }
        self.lives();
    }

    fn play(&mut self, scene: &Scene) {
        if !scene.is_empty() {
            self.act(scene);
            self.next_drawn();
        }
    }

    fn wake(&mut self, now: u64) {
        let gone = self.asleep.take().map_or(0, |t| now.saturating_sub(t));
        self.chat.works(now, false);
        self.play(&life::wakes());
        if self.cfg.chats && gone >= chat::GONE_MS && self.number() == 0 && self.mind.idle() {
            self.tell(Alert::Chat(Talk::Back));
        }
    }

    /// Its own words, if it is time for some and the user is there.
    fn small_talk(&mut self, now: u64, still: u64) -> Option<Talk> {
        if !self.cfg.chats || still >= AWAY_MS / 2 || !self.mind.idle() || self.mind.is_quiet(now) || self.greets(remind::now()) {
            return None;
        }
        let facts = Facts { now, minute: remind::now(), todos: self.open };
        let life = &mut self.life;
        self.chat.next(facts, |n| life.any((0, n)))
    }

    /// Clicked with nothing new to show: it says how things are.
    fn how_things_are(&self) -> Talk {
        let minute = remind::now();
        let end = (minute.div_euclid(DAY_MIN) + 1) * DAY_MIN;
        let next = feeds::between(minute, end).iter().filter(|e| !e.all_day && e.start > minute).map(|e| e.start).min();
        Talk::AllQuiet(next, self.open)
    }

    /// The pointer is on it, or has left: it looks up from its work.
    fn noticed(&mut self, on: bool) {
        let looks = self.pose == Pose::Look && self.poses.is_empty();
        if on && self.pose == Pose::Desk && self.told.is_none() && self.poses.is_empty() && self.moves() {
            self.play(&vec![(Pose::Blink, 100), (Pose::Look, 0)]);
        } else if !on && looks {
            self.play(&vec![(Pose::Blink, 110), (Pose::Desk, 0)]);
        }
    }

    /// Shows the picture that is due now.
    fn next_drawn(&mut self) {
        if !self.seen || (self.rise.is_some() && self.pose == Pose::Up) {
            return;
        }
        if let Err(e) = self.draw() {
            log::debug(&format!("drawing the robot failed: {e}"));
        }
        self.is_up();
    }

    /// Up on its toes, and down again.
    fn stretch(&self) -> Result<()> {
        if !self.seen || !animations_on() {
            return Ok(());
        }
        let a = self.dev.compositor.CreateScalarKeyFrameAnimation()?;
        for (at, v) in [(0.0, 1.0), (0.12, 0.97), (0.4, 1.07), (0.8, 1.07), (1.0, 1.0)] {
            a.InsertKeyFrame(at, v)?;
        }
        a.SetDuration(TimeSpan { duration: 1_800 * 10_000 })?;
        self.visual.StartAnimation(&HSTRING::from("Scale.Y"), &a)
    }

    fn nod(&self) -> Result<()> {
        let a = self.dev.compositor.CreateScalarKeyFrameAnimation()?;
        for (at, v) in [(0.0, 1.0), (0.22, 0.982), (0.45, 1.004), (0.7, 0.988), (1.0, 1.0)] {
            a.InsertKeyFrame(at, v)?;
        }
        a.SetDuration(TimeSpan { duration: 900 * 10_000 })?;
        self.visual.StartAnimation(&HSTRING::from("Scale.Y"), &a)
    }

    // ---- where ----

    fn set_window(&self) -> Result<()> {
        let r = self.at;
        unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE | SWP_NOZORDER) }
    }

    /// Its screen, size or the free area is another now.
    fn moved(&mut self) {
        if self.told.is_none() {
            self.sit();
        }
        self.at = window_at(self.work, self.place.x, self.size());
        if let Err(e) = self.set_window() {
            log::debug(&format!("placing the robot failed: {e}"));
        }
        self.follow();
    }

    fn resize(&mut self) {
        self.is_up();
        self.walker = None;
        self.pictures.clear();
        self.drawn = None;
        match new_surface(&self.dev, &self.visual, self.size()) {
            Ok(s) => self.surface = s,
            Err(e) => log::debug(&format!("sizing the robot failed: {e}")),
        }
    }

    fn set_screen(&mut self, screen: MonitorInfo) {
        let scale = self.screen.scale;
        self.work = monitors::work_area(screen.rect).unwrap_or(screen.rect);
        self.screen = screen;
        if scale != self.screen.scale {
            self.card.rescale(&self.dev, self.screen.scale);
            self.resize();
        }
    }

    fn displays_changed(&mut self) {
        if let Some(s) = screen_for(&self.place.screen) {
            self.set_screen(s);
            self.moved();
            self.look();
        }
    }

    fn keep_place(&self) {
        if let Err(e) = kept::save(&place_file(), &self.place) {
            log::debug(&format!("the robot's place wasn't kept: {e}"));
        }
    }

    fn set_config(&mut self, cfg: &Config) {
        let theme = cfg.active_theme();
        if self.theme != *theme {
            self.theme = theme.clone();
            self.drawn = None;
        }
        // The words may be in another language.
        self.card.stale();
        self.watch_agents(cfg);
        let resized = cfg.robot.size != self.cfg.size;
        self.cfg = cfg.robot.clone();
        self.listen();
        if resized {
            self.resize();
            self.moved();
        }
        self.look();
    }

    // ---- the user ----

    fn press(&mut self, p: POINT) {
        self.drag = Some(Drag { from: p, grip: p.x - self.at.left, lifted: false });
    }

    fn pull(&mut self, p: POINT) {
        let Some(d) = &mut self.drag else { return };
        if !d.lifted && (p.x - d.from.x).abs().max((p.y - d.from.y).abs()) < DRAG_PX {
            return;
        }
        d.lifted = true;
        let grip = d.grip;
        let on = monitors::info_for(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) });
        if let Some(s) = on.filter(|s| *s != self.screen) {
            self.set_screen(s);
        }
        self.place.x = part_of(self.work, p.x - grip, self.size().0);
        self.moved();
    }

    /// Let go: it now lives there; just clicked, it shows the list.
    fn release(&mut self) {
        let Some(d) = self.drag.take() else { return };
        if d.lifted {
            self.place.screen = self.screen.id.clone();
            self.keep_place();
            return;
        }
        // A question nobody has answered yet is shown again.
        if let Some(p) = self.asks.first().filter(|_| self.told.is_none()) {
            let a = p.alert.clone();
            return self.tell(a);
        }
        if self.cfg.chats && self.number() == 0 && self.told.is_none() {
            let talk = self.how_things_are();
            return self.tell(Alert::Chat(talk));
        }
        self.list_seen();
        self.tx.send(AppEvent::OpenTab(PanelId::Notifications));
    }

    fn list_seen(&mut self) {
        self.unread.clear();
        self.mind.list_seen();
        self.follow();
    }

    /// Opens what `a` is about.
    fn open(&self, a: &Alert) {
        let app = |aumid: &str, name: &str| crate::search::running::go_to(aumid, name);
        match a {
            Alert::Approval { aumid: Some(id), agent, at_ms, .. } if claude::is_app(id) => {
                let (id, agent) = (id.clone(), agent.clone());
                claude::show(Asked::At(*at_ms), Some(id.clone()), move || crate::search::running::go_to(&id, &agent));
            }
            Alert::Approval { ask: Some(q), .. } => {
                let tx = self.tx.clone();
                claude::show(Asked::Session { host: q.host.clone(), session: q.session.clone() }, None, move || tx.send(AppEvent::OpenTab(PanelId::Agents)));
            }
            Alert::Approval { aumid: Some(id), agent, .. } => app(id, agent),
            Alert::Approval { key, agent, .. } => {
                let tx = self.tx.clone();
                let tab = move || tx.send(AppEvent::OpenTab(PanelId::Agents));
                if agent == crate::agents::Agent::Claude.short_name() { claude::show(Asked::Hook(key.clone()), None, tab) } else { tab() }
            }
            Alert::Mail { aumid, app: name, .. } | Alert::Message { aumid, app: name, .. } => app(aumid, name),
            Alert::Chat(Talk::Todos(_)) => self.tx.send(AppEvent::OpenTab(PanelId::Todo)),
            _ => {}
        }
    }

    fn button(&mut self, b: Button) {
        let Some(a) = self.mind.shown().cloned() else { return };
        let w = self.world();
        let mut glad = false;
        // Answered here is read everywhere: on the island and in Windows too.
        let read = if b == Button::Later { Vec::new() } else { notes(&a, &self.asking) };
        if !read.is_empty() {
            self.tx.send(AppEvent::NotificationsDone(read));
        }
        match b {
            Button::Join => {
                if let Alert::Meeting { link: Some(link), .. } = &a {
                    meeting::join(link);
                }
                self.mind.settled(w);
                glad = true;
            }
            Button::Skip => self.mind.settled(w),
            Button::AtStart | Button::Close => self.mind.answered(w),
            Button::Open | Button::Review => {
                self.open(&a);
                self.mind.answered(w);
            }
            Button::Done => {
                if let Alert::Todo { key, .. } = &a {
                    crate::todo::finish(*key);
                    self.read_todos();
                    self.tx.send(AppEvent::TodosChanged);
                }
                self.mind.answered(w);
                glad = true;
            }
            Button::Allow | Button::Deny => {
                glad = self.answer(&a, b == Button::Allow, by_hand()) && b == Button::Allow;
                self.mind.answered(w);
            }
            Button::Later => self.mind.put_off(w),
            Button::Good | Button::Tired | Button::Stretch => {
                let next = if let Alert::Chat(t) = &a { t.answer(b) } else { None };
                match next {
                    Some(t) => self.mind.tell(Alert::Chat(t), w),
                    None => self.mind.answered(w),
                }
            }
        }
        if glad && self.mind.shown().is_none() && animations_on() {
            self.told = None;
            self.act(&[(Pose::Happy, HAPPY_MS), (Pose::Up, SIT_MS), (Pose::Desk, 0)]);
        }
        self.follow();
    }

    /// `at`: where the pointer is on the card (DIP).
    fn card_hover(&mut self, at: Option<(f32, f32)>) {
        self.card.light(at, &self.dev, &self.text, &self.theme, self.screen.scale);
        if at.is_some() {
            self.mind.linger(tick());
            self.pace();
        }
    }

    fn card_click(&mut self, x: f32, y: f32) {
        match self.card.hit(x, y).filter(|_| self.card.seen) {
            // It has only just come up under the pointer.
            Some(Hit::Button(Button::Allow | Button::Deny)) if !self.card.settled() => {}
            Some(Hit::Button(b)) => self.button(b),
            Some(Hit::Words) => self.button(Button::Open),
            None => {}
        }
    }

    fn quiet(&mut self, on: bool) {
        self.mind.quiet(on.then(|| tick() + QUIET_MS));
        let w = self.world();
        self.catch_up(w);
        self.follow();
    }
}

fn size_for(screen: &MonitorInfo, cfg: &RobotCfg) -> (i32, i32) {
    let h = TALL * cfg.percent() / 100.0;
    ((h * PICTURE.0 / PICTURE.1 * screen.scale).round() as i32, ((h + HOP) * screen.scale).round() as i32)
}

impl Pending {
    fn at_ms(&self) -> i64 {
        if let Alert::Approval { at_ms, .. } = &self.alert { *at_ms } else { 0 }
    }

    /// Of the session that the hooks call `name`.
    fn is_of(&self, name: &str) -> bool {
        matches!(&self.alert, Alert::Approval { ask: Some(q), .. } if claude::hook_name(&q.session).is_some_and(|n| n == name))
    }
}

/// Whether the message Windows sends just now comes from a mouse or a touchpad,
/// and not from a program.
fn by_hand() -> bool {
    let mut from = INPUT_MESSAGE_SOURCE::default();
    unsafe { GetCurrentInputMessageSource(&mut from) }.is_ok() && from.originId == IMO_HARDWARE
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn notice_key(id: u32) -> String {
    format!("windows:{id}")
}

/// Windows' notifications that say what `a` says. A question that came from
/// the hooks has one of `asking` beside it, if the agent's app told of it too.
fn notes(a: &Alert, asking: &[Asking]) -> Vec<u32> {
    match a {
        Alert::Mail { id, .. } => vec![*id],
        Alert::Message { ids, .. } => ids.clone(),
        Alert::Finished { note, .. } => note.iter().copied().collect(),
        Alert::Approval { key, agent, aumid, at_ms, .. } => {
            let same = |n: &&Asking| if aumid.is_some() { notice_key(n.id) == *key } else { n.agent.eq_ignore_ascii_case(agent) && (n.at_ms - at_ms).abs() <= SAME_MS };
            asking.iter().filter(same).map(|n| n.id).collect()
        }
        _ => Vec::new(),
    }
}

/// Runs `f` on the robot, if there is one that isn't busy: Windows sends some
/// messages in the middle of a call of ours.
fn with<R>(f: impl FnOnce(&mut Robot) -> R) -> Option<R> {
    ROBOT.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.as_mut().map(f)))
}

/// Makes, changes or removes the robot as the settings say.
pub fn sync(cfg: &Config, dev: &RenderDevice, tx: &EventSender) {
    ON.set(cfg.robot.enabled);
    let on = cfg.robot.answers;
    match ANSWERS.replace(Some(on)) {
        Some(was) if was != on => hook::switch(on, tx.clone()),
        None if on => hook::follow(),
        _ => {}
    }
    if !cfg.robot.enabled {
        return shutdown();
    }
    if with(|r| r.set_config(cfg)).is_some() {
        return;
    }
    crate::ui::app_icons::start(tx.clone());
    match Robot::new(cfg, dev, tx) {
        Ok(r) => ROBOT.with(|x| *x.borrow_mut() = Some(r)),
        Err(e) => {
            // The island says things itself again.
            ON.set(false);
            log::debug(&format!("the robot couldn't be made: {e}"));
        }
    }
}

pub fn shutdown() {
    let r = ROBOT.with(|r| r.try_borrow_mut().ok().and_then(|mut r| r.take()));
    drop(r);
}

/// Whether it is there to say things; the island doesn't say them then.
pub fn is_on() -> bool {
    ON.get()
}

pub fn on_event(e: &AppEvent) {
    // It couldn't be turned on: the switch goes back.
    if let AppEvent::Question(News::Switched { on: true, done: false }) = e {
        ANSWERS.set(Some(false));
        let _ = crate::settings::edit::save_key("robot", "answers", "false");
    }
    with(|r| r.event(e));
}

/// Windows have moved, come or gone.
pub fn on_foreground() {
    with(Robot::look);
}

/// The picture of this app is there now.
pub fn icon_ready(aumid: &str) {
    with(|r| {
        if r.card.app() == Some(aumid) {
            r.card.stale();
            r.follow();
        }
    });
}

/// The to-dos were changed in their tab.
pub fn todos_changed() {
    with(Robot::todos_changed);
}

/// The user looks at the list of notifications.
pub fn list_seen() {
    with(Robot::list_seen);
}

/// Takes a message the island would show; false: it is the island's.
pub fn takes(k: &PopupKind) -> bool {
    if !is_on() {
        return false;
    }
    match k {
        PopupKind::Notification { id, app, title, body, aumid } => with(|r| r.notice(*id, app, title, body, aumid)),
        PopupKind::Reminder { what, when, .. } => with(|r| r.tell(Alert::Reminder { what: what.clone(), when: when.clone() })),
        PopupKind::Timer { minutes } => with(|r| r.tell(Alert::Timer { minutes: *minutes })),
        _ => None,
    }
    .is_some()
}

/// The apps the settings offer: whoever has sent something, and those
/// already chosen; each with whether the robot gets up for it.
pub fn apps(cfg: &RobotCfg) -> Vec<(String, bool)> {
    let mut all = SENDERS.with_borrow(|s| s.clone());
    all.extend(cfg.fewer_apps.iter().cloned());
    all.into_iter().map(|a| (notice::rises(&a, cfg), a)).map(|(on, a)| (a, on)).collect()
}

fn show_menu(hwnd: HWND) {
    let Some((tx, dark, quiet)) = with(|r| (r.tx.clone(), wants_dark_menu(&r.theme), r.mind.is_quiet(tick()))) else { return };
    theme_menus(dark);
    const QUIET: usize = 1;
    const LIST: usize = 2;
    const HIDE: usize = 3;
    const SETTINGS: usize = 4;
    // Nothing of the robot is borrowed here: it goes on while the menu is open.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, QUIET, &HSTRING::from(if quiet { tr("Speak again") } else { tr("Quiet for 1 hour") }));
        let _ = AppendMenuW(menu, MF_STRING, LIST, &HSTRING::from(tr("Notifications")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, HIDE, &HSTRING::from(tr("Hide robot")));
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
        QUIET => {
            with(|r| r.quiet(!quiet));
        }
        LIST => {
            with(Robot::list_seen);
            tx.send(AppEvent::OpenTab(PanelId::Notifications));
        }
        HIDE => tx.send(AppEvent::Run(TrayCommand::ToggleRobot)),
        SETTINGS => tx.send(AppEvent::Run(TrayCommand::OpenSettings)),
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let on_card = || with(|r| r.card.hwnd == hwnd) == Some(true);
    // Where the pointer was for a mouse message: on the screen (px), and in
    // the window (DIP).
    let at = || {
        let mut p = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
        let _ = unsafe { ClientToScreen(hwnd, &mut p) };
        p
    };
    let dip = || {
        let scale = with(|r| r.screen.scale).unwrap_or(1.0);
        (f32::from(lp.0 as i16) / scale, f32::from((lp.0 >> 16) as i16) / scale)
    };
    // Windows says when the pointer has left.
    let leave = || {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    };
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            with(|r| match wp.0 {
                TIMER_NEXT => r.time_passed(),
                TIMER_POSE => r.next_picture(),
                TIMER_LIFE => r.beat(),
                TIMER_BACK if idle() < AWAY_MS => r.look(),
                TIMER_GONE => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_GONE);
                    }
                    r.card.gone();
                }
                _ => {}
            });
        }
        WM_LBUTTONDOWN if !on_card() => {
            unsafe { SetCapture(hwnd) };
            with(|r| r.press(at()));
        }
        WM_MOUSEMOVE if on_card() => {
            leave();
            let p = dip();
            with(|r| r.card_hover(Some(p)));
        }
        WM_MOUSELEAVE if on_card() => {
            with(|r| r.card_hover(None));
        }
        WM_MOUSELEAVE => {
            with(|r| r.noticed(false));
        }
        WM_MOUSEMOVE => {
            leave();
            with(|r| {
                r.noticed(true);
                r.pull(at());
            });
        }
        WM_LBUTTONUP if on_card() => {
            let (x, y) = dip();
            with(|r| r.card_click(x, y));
        }
        WM_LBUTTONUP => {
            with(Robot::release);
            unsafe {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            }
        }
        // Taken away in the middle of a drag: it stays where it is.
        WM_CAPTURECHANGED => {
            with(|r| {
                if r.drag.as_ref().is_some_and(|d| d.lifted) {
                    r.release();
                }
                r.drag = None;
            });
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_POWERBROADCAST => {
            if !on_card() {
                with(|r| {
                    r.check_battery();
                    r.look();
                });
            }
            return LRESULT(1);
        }
        WM_TIMECHANGE if !on_card() => {
            with(Robot::time_passed);
        }
        WM_DISPLAYCHANGE if !on_card() => {
            with(Robot::displays_changed);
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RectI = RectI { left: 100, top: 0, right: 2020, bottom: 1040 };

    /// All it does, one after the other, at the left of the real screen, and
    /// what that costs. Run:
    /// cargo test --release live_life_of_the_robot -- --ignored --nocapture
    /// NP_ACTS=Walk,Coffee: only these. NP_AT=1: at the right of the screen.
    #[test]
    #[ignore = "shows the robot for a minute"]
    fn live_life_of_the_robot() {
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
        let used = || {
            let mut t = [windows::Win32::Foundation::FILETIME::default(); 4];
            let [a, b, k, u] = &mut t;
            unsafe { GetProcessTimes(GetCurrentProcess(), a, b, k, u) }.unwrap();
            (t[2].dwLowDateTime / 10_000 + t[3].dwLowDateTime / 10_000) as u64
        };
        let only = std::env::var("NP_ACTS");
        let start = std::time::Instant::now();
        let wait = |ms: u64| {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < end {
                let mut m = MSG::default();
                while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&m) };
                }
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
        };
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let (tx, _rx) = EventSender::new(HWND::default());
        sync(&Config::default(), &dev, &tx);
        with(|r| {
            r.place.x = std::env::var("NP_AT").ok().and_then(|x| x.parse().ok()).unwrap_or(0.12);
            r.greet_from = u64::MAX;
            // Also behind a locked screen, for pictures of its window.
            r.seen = true;
            let _ = unsafe { ShowWindow(r.hwnd, SW_SHOWNOACTIVATE) };
            r.moved();
        })
        .expect("the robot is there");
        wait(1_500);
        for (act, ms) in [(Act::Type, 3_500), (Act::Look, 3_500), (Act::Coffee, 9_600), (Act::Stretch, 4_400), (Act::Walk, 12_600), (Act::Doze, 6_000)] {
            if only.as_ref().is_ok_and(|o| !o.split(',').any(|n| n == format!("{act:?}"))) {
                continue;
            }
            let (from, cpu) = (start.elapsed(), used());
            with(|r| {
                r.sit();
                let steps = r.room().map_or(0, |r| r.0);
                let s = r.life.scene(act, steps);
                r.play(&s);
            });
            wait(ms);
            println!("{act:?} from {:.1} s, {} ms of work in {ms}", from.as_secs_f32(), used() - cpu);
        }
        // What is told even to someone who is away.
        if only.as_ref().map_or(true, |o| o.contains("Tell")) {
            println!("Tell from {:.1} s", start.elapsed().as_secs_f32());
            with(|r| r.tell(Alert::Meeting { what: "Design review".into(), at: remind::now() + 5, link: Some("https://meet.google.com/abc-defg-hij".into()), step: crate::calendar::meeting::Step::Soon }));
            wait(3_500);
            with(|r| {
                let w = r.world();
                r.mind.answered(w);
                r.follow();
            });
            wait(1_500);
        }
        for t in [Talk::HowAreYou, Talk::Glad, Talk::Break(61)].into_iter().filter(|_| only.is_err()) {
            println!("{t:?} from {:.1} s", start.elapsed().as_secs_f32());
            with(|r| r.tell(Alert::Chat(t)));
            wait(3_000);
        }
        shutdown();
    }

    #[test]
    fn an_answer_clears_the_notifications_it_was_about() {
        let asking = [(7, 5_000), (8, 60_000)].map(|(id, at_ms)| Asking { id, agent: "Claude".into(), at_ms });
        let ask = |key: &str, aumid: Option<&str>, at_ms: i64| Alert::Approval { key: key.into(), agent: "claude".into(), about: String::new(), aumid: aumid.map(Into::into), at_ms, ask: None };
        assert_eq!(notes(&ask(&notice_key(8), Some("c"), 5_000), &asking), [8], "its own only");
        assert_eq!(notes(&ask("session", None, 6_000), &asking), [7], "the app told of the same question");
        assert!(notes(&ask("session", None, 30_000), &asking).is_empty());
        let message = Alert::Message { ids: vec![1, 2], at: 0, app: "Slack".into(), title: "Amit".into(), text: "Hi\nThere".into(), aumid: "s".into() };
        assert_eq!(notes(&message, &asking), [1, 2], "all of the conversation it shows");
        assert_eq!(notes(&Alert::Finished { agent: "Claude".into(), project: String::new(), note: Some(3) }, &asking), [3]);
        assert!(notes(&Alert::Timer { minutes: 5 }, &asking).is_empty());
    }

    #[test]
    fn it_stands_on_the_ground_and_never_off_the_screen() {
        let size = (240, 180);
        assert_eq!(window_at(WORK, 1.0, size), RectI { left: 1780, top: 860, right: 2020, bottom: 1040 });
        assert_eq!(window_at(WORK, 0.0, size).left, WORK.left);
        assert_eq!(window_at(WORK, f32::NAN, size).right, WORK.right, "a broken file: where it starts");
        for x in [-4.0, 0.3, 0.5, 7.0] {
            let r = window_at(WORK, x, size);
            assert!(r.left >= WORK.left && r.right <= WORK.right);
            assert!((part_of(WORK, r.left, size.0) - x.clamp(0.0, 1.0)).abs() < 0.001, "it finds its place again");
        }
    }

    #[test]
    fn the_card_is_towards_the_middle_and_on_the_screen() {
        let size = (240, 180);
        for (x, left) in [(1.0, true), (0.0, false)] {
            let robot = window_at(WORK, x, size);
            assert_eq!(faces_left(WORK, robot), left);
            let card = card_at(WORK, robot, (300, 100), left, 20, 1.0);
            let middle = (card.left + card.right) / 2;
            assert_eq!(middle < robot.left, left);
            assert!(card.left >= WORK.left && card.right <= WORK.right && card.bottom <= WORK.bottom);
        }
        // Too wide for the room beside it: still all of it on the screen.
        let narrow = RectI { left: 0, top: 0, right: 420, bottom: 300 };
        let card = card_at(narrow, window_at(narrow, 1.0, size), (400, 120), true, 20, 1.0);
        let bubble = (card.left + card::MARGIN as i32, card.right - card::MARGIN as i32);
        assert_eq!(bubble, (8, 384));
    }

    #[test]
    fn a_picture_turned_round_twice_is_the_same() {
        let px: Vec<u8> = (0..3 * 2 * 4).collect();
        let back = mirrored(3, &px);
        assert_eq!(&back[..4], &px[8..12]);
        assert_eq!(mirrored(3, &back), px);
    }

    #[test]
    fn every_pose_has_its_picture() {
        for pic in Pic::ALL {
            // As wide and high as it is drawn, or it would be out of place.
            let size = |at: usize| u32::from_be_bytes(pic.file()[at..at + 4].try_into().unwrap()) as f32;
            assert!(pic.file().starts_with(b"\x89PNG"), "{pic:?}");
            assert_eq!((size(16), size(20)), (pic.width(), PICTURE.1), "{pic:?}");
        }
        for pose in [Pose::Desk, Pose::Sleep(2), Pose::Up, Pose::Mug, Pose::Walk(Way::Out)] {
            assert_eq!(pose.sits() || pose.tells(), !matches!(pose, Pose::Up | Pose::Walk(_)));
        }
    }

    #[test]
    fn a_to_do_is_told_once_when_it_is_due() {
        let todo = |key: u64, due: Option<i64>, done: bool| Todo { text: format!("T{key}"), added_ms: key, due, done };
        let list = [todo(1, Some(10), false), todo(2, Some(10), true), todo(3, None, false), todo(4, Some(50), false), todo(5, Some(5), false)];
        let (ready, next) = due(&list, &HashSet::from([5]), 10);
        assert_eq!(ready.len(), 1);
        assert!(matches!(&ready[0], Alert::Todo { key: 1, .. }));
        assert_eq!(next, Some(50));
        assert_eq!(due(&list, &HashSet::from([1, 4, 5]), 10).1, None);
    }
}
