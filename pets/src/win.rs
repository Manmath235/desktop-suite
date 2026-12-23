//! The pets on the desktop: a small see-through window each for the kitten,
//! the puppy and the ball, and an icon in the notification area.
use cat_dog_pets::sprites::{self, Art, Canvas, FOOT};
use cat_dog_pets::world::{GAMES, World};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

const TRAY: u32 = WM_APP + 1;
/// From a second start: come out.
const CALL: u32 = WM_APP + 2;
const TICK: f32 = 1. / 60.;
/// Percent of the frame size at 100 % scaling.
const SIZES: [(u32, *const u16); 4] = [(45, w!("Small")), (62, w!("Medium")), (80, w!("Large")), (105, w!("Very large"))];
const M_GAME: u32 = 100;
const M_SIZE: u32 = 200;
const M_START: u32 = 300;
const M_QUIT: u32 = 301;
const KEY: *const u16 = w!("Software\\CatDogPets");
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_NAME: *const u16 = w!("CatDogPets");

struct Drag {
    pet: usize,
    at: POINT,
    /// From the cursor to the foot.
    off: (i32, i32),
    moved: bool,
}

/// What a window shows now, to leave it alone while nothing changes.
#[derive(PartialEq, Clone, Copy, Default)]
struct Shown {
    what: (usize, usize, i32, i32),
    marks: [i32; 4],
    pos: (i32, i32),
    on: bool,
}

/// What the pets are doing on this screen, for when they cannot be seen.
fn log(t: &str) {
    use std::io::Write;
    let p = std::env::temp_dir().join("CatDogPets-log.txt");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 100_000) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{t}");
    }
}

struct App {
    host: HWND,
    wins: [HWND; 3],
    shown: [Shown; 3],
    world: World,
    art: Art,
    size: u32,
    scale: f32,
    area: RECT,
    front: usize,
    drag: Option<Drag>,
    /// The menu is open: they stay behind it.
    menu: bool,
    taskbar: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
/// Windows can call back while the app is in use (a menu, a move): then it waits.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn read(name: *const u16) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, name, RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut _, &mut n) };
    (r == 0).then_some(v)
}
fn write(name: *const u16, v: u32) {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_DWORD, &v as *const u32 as *const _, 4) };
}
fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
fn start_with_windows(on: bool) {
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            use std::os::windows::ffi::OsStrExt;
            let mut s = vec![b'"' as u16];
            s.extend(exe.as_os_str().encode_wide());
            s.extend([b'"' as u16, 0]);
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, REG_SZ, s.as_ptr() as *const _, s.len() as u32 * 2);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME);
        }
    }
}

impl App {
    /// The ground: the bottom of the main screen, above the taskbar.
    fn measure(&mut self) {
        let mut a: RECT = unsafe { std::mem::zeroed() };
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut _, 0) };
        let dpi = unsafe { GetDpiForWindow(self.host) }.max(96) as f32;
        let scale = self.size as f32 / 100. * dpi / 96.;
        let same = (a.left, a.top, a.right, a.bottom) == (self.area.left, self.area.top, self.area.right, self.area.bottom);
        if same && scale == self.scale || a.right <= a.left {
            return;
        }
        self.area = a;
        self.scale = scale;
        self.world.widen((a.right - a.left) as f32 / scale);
        self.shown = Default::default();
    }
    /// Started once more: they are drawn afresh and say hello.
    fn call(&mut self) {
        self.shown = Default::default();
        self.stack();
        self.world.ask("greet");
        self.say_here();
    }
    /// A word from Windows on where they are.
    fn say_here(&self) {
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.host;
            n.uID = 1;
            n.uFlags = NIF_INFO;
            n.dwInfoFlags = NIIF_USER | NIIF_NOSOUND;
            for (a, b) in n.szInfoTitle.iter_mut().zip("Your cat and dog are here".encode_utf16()) {
                *a = b;
            }
            for (a, b) in n.szInfo.iter_mut().zip("They live at the bottom of your main screen. Right-click one for games, size and Quit.".encode_utf16()) {
                *a = b;
            }
            Shell_NotifyIconW(NIM_MODIFY, &n);
        }
    }
    fn state(&self, why: &str) {
        let r = |r: &RECT| format!("{},{} {}x{}", r.left, r.top, r.right - r.left, r.bottom - r.top);
        let mut t = format!("{why}; screen {}x{}, ground {}, scale {}", unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe { GetSystemMetrics(SM_CYSCREEN) }, r(&self.area), self.scale);
        for h in &self.wins[..2] {
            unsafe {
                let mut q: RECT = std::mem::zeroed();
                GetWindowRect(*h, &mut q);
                t += &format!("; pet {} {}", r(&q), if IsWindowVisible(*h) != 0 { "shown" } else { "not shown" });
            }
        }
        log(&t);
    }
    fn place(&self, x: f32, y: f32, corner: (f32, f32)) -> (i32, i32) {
        ((self.area.left as f32 + (x - corner.0) * self.scale).round() as i32, (self.area.bottom as f32 - (y + corner.1) * self.scale).round() as i32)
    }
    fn paint(&mut self) {
        if self.front != self.world.front {
            self.front = self.world.front;
            self.stack();
        }
        for i in 0..2 {
            let p = &self.world.pets[i];
            let mut marks = [-1; 4];
            for (k, m) in p.marks.iter().take(4).enumerate() {
                marks[k] = (m.age * 30.) as i32;
            }
            let new = Shown { what: (p.clip, p.frame, p.dir as i32, 0), marks, pos: self.place(p.x, p.y, FOOT), on: true };
            self.update(i, new, |a| a.art.pet(i, &a.world.pets[i], a.scale));
        }
        let new = match &self.world.ball {
            Some(b) => Shown { what: (1, sprites::ball_frame(b), (b.alpha * 20.) as i32, 0), marks: [0; 4], pos: self.place(b.x, b.y, (27., 52.)), on: true },
            _ => Shown::default(),
        };
        self.update(2, new, |a| a.art.ball(a.world.ball.as_ref().unwrap(), a.scale));
    }
    fn update(&mut self, i: usize, new: Shown, draw: impl Fn(&App) -> Canvas) {
        let old = self.shown[i];
        if new == old {
            return;
        }
        let h = self.wins[i];
        unsafe {
            if !new.on {
                ShowWindow(h, SW_HIDE);
            } else if old.on && (new.what, new.marks) == (old.what, old.marks) {
                SetWindowPos(h, null_mut(), new.pos.0, new.pos.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            } else {
                show(h, &draw(self), new.pos);
                if !old.on {
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
        }
        self.shown[i] = new;
    }
    /// On top of other windows: the ball, the front pet, the other one.
    fn stack(&self) {
        if self.menu {
            return;
        }
        let o = [self.wins[1 - self.front], self.wins[self.front], self.wins[2]];
        for h in o {
            unsafe { SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }
    fn tray(&self, what: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.host;
            n.uID = 1;
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = TRAY;
            n.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED) as HICON;
            for (a, b) in n.szTip.iter_mut().zip("Cat and Dog".encode_utf16()) {
                *a = b;
            }
            Shell_NotifyIconW(what, &n);
        }
    }
}

/// Puts a picture into a window, with its see-through parts.
unsafe fn show(h: HWND, c: &Canvas, pos: (i32, i32)) {
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut b: BITMAPINFO = std::mem::zeroed();
        b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        b.bmiHeader.biWidth = c.w as i32;
        b.bmiHeader.biHeight = -(c.h as i32);
        b.bmiHeader.biPlanes = 1;
        b.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(screen, &b, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits as *mut u8, c.px.len());
            let old = SelectObject(dc, bmp);
            let at = POINT { x: pos.0, y: pos.1 };
            let size = SIZE { cx: c.w as i32, cy: c.h as i32 };
            let from = POINT { x: 0, y: 0 };
            let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            if UpdateLayeredWindow(h, screen, &at, &size, dc, &from, 0, &f, ULW_ALPHA) == 0 {
                log(&format!("could not draw: {}", GetLastError()));
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}

fn menu(host: HWND) {
    let Some(size) = with(|a| {
        a.menu = true;
        a.size
    }) else {
        return;
    };
    let names = [w!("Say hello"), w!("Chase"), w!("Play ball"), w!("Play fight"), w!("High five"), w!("Sneak up"), w!("Take a nap")];
    let id = unsafe {
        let m = CreatePopupMenu();
        let sizes = CreatePopupMenu();
        for (i, n) in names.iter().enumerate() {
            AppendMenuW(m, MF_STRING, M_GAME as usize + i, *n);
        }
        for (i, (v, n)) in SIZES.iter().enumerate() {
            AppendMenuW(sizes, if *v == size { MF_CHECKED } else { 0 }, M_SIZE as usize + i, *n);
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_POPUP, sizes as usize, w!("Size"));
        AppendMenuW(m, if starts_with_windows() { MF_CHECKED } else { 0 }, M_START as usize, w!("Start when I sign in"));
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, M_QUIT as usize, w!("Quit"));
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(host);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, 0, host, null()) as u32;
        PostMessageW(host, WM_NULL, 0, 0);
        DestroyMenu(m);
        id
    };
    with(|a| {
        a.menu = false;
        a.stack();
    });
    match id {
        M_START => start_with_windows(!starts_with_windows()),
        M_QUIT => unsafe {
            DestroyWindow(host);
        },
        i if (M_GAME..M_GAME + 7).contains(&i) => {
            with(|a| a.world.ask(GAMES[(i - M_GAME) as usize]));
        }
        i if (M_SIZE..M_SIZE + 4).contains(&i) => {
            let v = SIZES[(i - M_SIZE) as usize].0;
            write(w!("Size"), v);
            with(|a| {
                a.size = v;
                a.measure();
            });
        }
        _ => {}
    }
}

unsafe extern "system" fn host_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        CALL => {
            with(|a| {
                a.call();
                a.state("called");
            });
            0
        }
        TRAY => {
            if matches!(lp as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
                menu(h);
            }
            0
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            with(|a| a.measure());
            0
        }
        // the menu runs its own loop: they go on playing behind it
        WM_TIMER => {
            advance();
            0
        }
        WM_ENTERMENULOOP => {
            unsafe { SetTimer(h, 1, 16, None) };
            0
        }
        WM_EXITMENULOOP => {
            unsafe { KillTimer(h, 1) };
            0
        }
        WM_DESTROY => {
            with(|a| a.tray(NIM_DELETE));
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            if with(|a| a.taskbar) == Some(m) {
                with(|a| a.tray(NIM_ADD));
            }
            unsafe { DefWindowProcW(h, m, wp, lp) }
        }
    }
}

unsafe extern "system" fn pet_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut c = POINT { x: 0, y: 0 };
    match m {
        // never takes the keyboard from what the user is doing
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
            1
        }
        WM_LBUTTONDOWN => {
            unsafe { GetCursorPos(&mut c) };
            let ok = with(|a| {
                let i = a.wins.iter().position(|w| *w == h).filter(|i| *i < 2)?;
                let p = &a.world.pets[i];
                let foot = a.place(p.x, p.y, (0., 0.));
                a.drag = Some(Drag { pet: i, at: c, off: (foot.0 - c.x, foot.1 - c.y), moved: false });
                Some(())
            });
            if ok.flatten().is_some() {
                unsafe { SetCapture(h) };
            }
            0
        }
        WM_MOUSEMOVE => {
            unsafe { GetCursorPos(&mut c) };
            with(|a| {
                let Some(d) = &mut a.drag else { return };
                if !d.moved && (c.x - d.at.x).abs().max((c.y - d.at.y).abs()) > 5 {
                    d.moved = true;
                    // it may have walked on since the press
                    let p = &a.world.pets[d.pet];
                    d.off = (((a.area.left as f32 + p.x * a.scale) as i32) - c.x, ((a.area.bottom as f32 - p.y * a.scale) as i32) - c.y);
                    a.world.grab(d.pet);
                }
                if d.moved {
                    let (x, y) = (c.x + d.off.0 - a.area.left, a.area.bottom - c.y - d.off.1);
                    a.world.carry(d.pet, x as f32 / a.scale, y as f32 / a.scale);
                }
            });
            0
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let up = m == WM_LBUTTONUP;
            let was = with(|a| {
                let d = a.drag.take()?;
                if d.moved {
                    a.world.let_go(d.pet);
                } else if up {
                    a.world.stroke(d.pet);
                }
                Some(())
            });
            if up && was.flatten().is_some() {
                unsafe { ReleaseCapture() };
            }
            0
        }
        WM_RBUTTONUP => {
            if let Some(host) = with(|a| a.host) {
                menu(host);
            }
            0
        }
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

struct Clock {
    last: Instant,
    owed: f32,
    look: f32,
    rest: f32,
    seen: u32,
}
thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

/// Moves everything on by the time that has gone.
fn advance() {
    CLOCK.with(|k| {
        let mut k = k.borrow_mut();
        let k = k.get_or_insert_with(|| Clock { last: Instant::now(), owed: 0., look: 0., rest: 0., seen: 0 });
        let gone = k.last.elapsed().as_secs_f32();
        k.last = Instant::now();
        k.owed = (k.owed + gone).min(0.25);
        k.look -= gone;
        with(|a| {
            if k.look <= 0. {
                k.look = 1.;
                if k.seen < 3 {
                    k.seen += 1;
                    if k.seen == 3 {
                        a.state("started");
                    }
                }
                a.measure();
                if a.drag.is_none() {
                    a.stack();
                }
            }
            while k.owed >= TICK {
                k.owed -= TICK;
                if a.world.idle() {
                    // a moment of peace between two games
                    k.rest -= TICK;
                    if k.rest <= 0. {
                        a.world.choose();
                        k.rest = 1.5 + 5. * a.world.random();
                    }
                }
                a.world.tick(TICK);
            }
            a.paint();
        });
    });
}

/// Should it ever fail, the reason is left in the folder for temporary files.
fn note_failures() {
    std::panic::set_hook(Box::new(|e| {
        let _ = std::fs::write(std::env::temp_dir().join("CatDogPets-error.txt"), format!("{} {e}", env!("CARGO_PKG_VERSION")));
    }));
}

pub fn run() {
    note_failures();
    unsafe {
        let mutex = CreateMutexW(null(), 0, w!("Local\\CatDogPets.SingleInstance"));
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(w!("CatDogPetsHost"), null());
            if !other.is_null() {
                PostMessageW(other, CALL, 0, 0);
            }
            return;
        }
        let me = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.hInstance = me;
        c.lpfnWndProc = Some(host_proc);
        c.lpszClassName = w!("CatDogPetsHost");
        RegisterClassW(&c);
        c.lpfnWndProc = Some(pet_proc);
        c.lpszClassName = w!("CatDogPetsPet");
        RegisterClassW(&c);
        let host = CreateWindowExW(WS_EX_TOOLWINDOW, w!("CatDogPetsHost"), w!("Cat and Dog"), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), me, null());
        if host.is_null() {
            return;
        }
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let win = |ex| CreateWindowExW(ex, w!("CatDogPetsPet"), w!("Pet"), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), me, null());
        // clicks go through the ball
        let wins = [win(ex), win(ex), win(ex | WS_EX_TRANSPARENT)];
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let size = read(w!("Size")).filter(|v| SIZES.iter().any(|s| s.0 == *v)).unwrap_or(62);
        let mut a = App { host, wins, shown: Default::default(), world: World::new(1900., seed), art: Art::new(), size, scale: 0., area: std::mem::zeroed(), front: 0, drag: None, menu: false, taskbar: RegisterWindowMessageW(w!("TaskbarCreated")) };
        a.measure();
        // they come in near each other and say hello
        let mid = a.world.w * 0.62;
        for (p, x) in a.world.pets.iter_mut().zip([mid - 210., mid + 210.]) {
            p.x = x.clamp(110., a.world.w - 110.);
        }
        a.world.play("greet", 0);
        a.tray(NIM_ADD);
        if read(w!("Welcomed")).is_none() {
            write(w!("Welcomed"), 1);
            a.say_here();
        }
        log(&format!("cat-dog-pets {}", env!("CARGO_PKG_VERSION")));
        APP.with(|x| *x.borrow_mut() = Some(a));
        let mut m: MSG = std::mem::zeroed();
        loop {
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_QUIT {
                    return;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            advance();
            // asleep: hardly any work
            let slow = with(|a| a.world.pets.iter().all(|p| p.asleep() && p.marks.is_empty())).unwrap_or(false);
            MsgWaitForMultipleObjects(0, null(), 0, if slow { 70 } else { 15 }, QS_ALLINPUT);
        }
    }
}
