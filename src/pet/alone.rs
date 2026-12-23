//! The pet as a program of its own (SantaPet.exe): Santa on the desktop and
//! nothing else of the app. It is the same program under another name, with
//! its own data folder, and runs beside AsterDock.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Once;
use std::sync::mpsc::Receiver;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer, MSG, PostQuitMessage, RegisterClassExW, SetTimer, TranslateMessage, WM_DESTROY,
    WM_ENDSESSION, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};

use crate::config::{Config, PetLook};
use crate::events::{AppEvent, EventSender, WM_APP_EVENT, WM_APP_GPU_LOST, WM_APP_QUIT};
use crate::render::device::RenderDevice;
use crate::window::tray::TrayCommand;

const NAME: &str = "santapet";
/// The installer finds it by this class to end it.
const CLASS: PCWSTR = w!("SantaPetHost");
/// Looks for a working graphics device again, after one was lost.
const TIMER_GPU: usize = 1;
const GPU_MS: u32 = 2000;

struct Host {
    cfg: Config,
    tx: EventSender,
    rx: Receiver<AppEvent>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// Whether the program at `exe` is the pet alone.
pub fn is_it(exe: &Path) -> bool {
    // Browsers add a number to a second download's name.
    exe.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(NAME))
}

/// Santa, whatever else the settings say. Nothing here reads coding agents.
fn only_santa(mut cfg: Config) -> Config {
    cfg.pet.enabled = true;
    cfg.pet.look = PetLook::Santa;
    cfg.pet.reactions = false;
    cfg
}

pub fn run() -> Result<()> {
    unsafe {
        // Kept until the program ends.
        let _mutex = CreateMutexW(None, true, w!("Local\\AsterDock.SantaPet.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _queue = crate::ui_thread()?;
        let hwnd = window()?;
        let (tx, rx) = EventSender::new(hwnd);
        crate::render::lost::tell(hwnd);
        super::ALONE.set(true);
        let cfg = only_santa(crate::app::load_startup_config().0);
        let dev = RenderDevice::new()?;
        super::sync(&cfg, &dev, &tx);
        HOST.with(|h| *h.borrow_mut() = Some(Host { cfg, tx, rx }));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

/// Never shown: it hears of events, and of the end.
fn window() -> Result<HWND> {
    static ONCE: Once = Once::new();
    unsafe {
        let instance = GetModuleHandleW(None)?;
        ONCE.call_once(|| {
            let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(wndproc), hInstance: instance.into(), lpszClassName: CLASS, ..Default::default() };
            RegisterClassExW(&wc);
        });
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!("Santa pet"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance.into()), None)
    }
}

fn events() {
    // None of it is borrowed while the pet hears of them.
    let all: Vec<AppEvent> = HOST.with(|h| h.try_borrow().ok().and_then(|h| h.as_ref().map(|h| h.rx.try_iter().collect()))).unwrap_or_default();
    for e in all {
        if matches!(e, AppEvent::Run(TrayCommand::TogglePet)) {
            super::shutdown();
            unsafe { PostQuitMessage(0) };
            return;
        }
        super::on_event(&e);
    }
}

/// The pet again, on a graphics device that works.
fn made_again() -> bool {
    if !crate::render::device::works() {
        return false;
    }
    let Ok(dev) = RenderDevice::new() else { return false };
    super::shutdown();
    HOST.with(|h| {
        if let Some(h) = h.borrow().as_ref() {
            super::sync(&h.cfg, &dev, &h.tx);
        }
    });
    true
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_APP_EVENT => events(),
            WM_APP_GPU_LOST => {
                SetTimer(Some(hwnd), TIMER_GPU, GPU_MS, None);
            }
            WM_TIMER if wp.0 == TIMER_GPU => {
                if made_again() {
                    let _ = KillTimer(Some(hwnd), TIMER_GPU);
                }
            }
            WM_APP_QUIT => {
                let _ = DestroyWindow(hwnd);
            }
            WM_ENDSESSION if wp.0 != 0 => super::shutdown(),
            WM_DESTROY => {
                super::shutdown();
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_name_makes_it_the_pet_alone() {
        assert!(is_it(Path::new(r"C:\Santa\SantaPet.exe")) && is_it(Path::new(r"C:\Downloads\SantaPet (1).exe")));
        assert!(!is_it(Path::new(r"C:\SantaPet\AsterDock.exe")));
    }

    #[test]
    fn it_is_santa_and_never_looks_at_coding_agents() {
        let c = only_santa(crate::config::parse(include_str!("../../installer/santa.toml")).unwrap());
        assert!(c.pet.enabled && c.pet.look == PetLook::Santa && !c.pet.reactions && c.pet.roam);
        let c = only_santa(crate::config::parse("[pet]\nenabled = false\nlook = \"fox\"").unwrap());
        assert!(c.pet.enabled && c.pet.look == PetLook::Santa);
    }

    #[test]
    fn the_installed_docks_settings_are_read() {
        let c = crate::config::parse(include_str!("../../installer/dock.toml")).unwrap();
        assert!(c.taskbar.enabled && c.taskbar.strip && c.taskbar.keeps_room() && c.pet.look == PetLook::Santa);
    }
}
