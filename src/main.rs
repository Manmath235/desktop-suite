#![windows_subsystem = "windows"]
// Modules are wired up task by task; remove this allow in Task 17.
#![allow(dead_code)]

#[macro_use]
mod i18n;
mod agents;
mod app;
mod autostart;
mod backup;
mod calendar;
mod clipboard;
mod controls;
mod notifications;
mod config;
mod events;
mod kept;
mod launch;
mod layout;
mod log;
mod monitors;
mod net;
mod panels;
mod settings;
mod shelf;
mod setup;
mod store;
mod support;
mod switcher;
mod taskbar;
mod popups;
mod presence;
mod preview;
mod render;
mod robot;
mod screenshots;
mod search;
mod sys;
mod todo;
mod tools;
mod topbar;
mod ui;
mod update;
mod wallpaper;
mod widgets;
mod window;
mod winver;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LPARAM, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, FindWindowW, GetMessageW, MSG, PostMessageW, TranslateMessage};
use windows::System::DispatcherQueueController;
use windows::core::{Result, w};

fn main() {
    if let Err(e) = run() {
        log::debug(&format!("fatal: {e}"));
        std::process::exit(1);
    }
}

/// What windows with glass need on their thread. Keep it while they are there.
pub fn ui_thread() -> Result<DispatcherQueueController> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Drag-out of clipboard items needs OLE on the UI thread.
        windows::Win32::System::Ole::OleInitialize(None)?;
        // The compositor needs a DispatcherQueue on this (UI) thread.
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })
    }
}

/// Whether a running copy has `mutex`. One that ended doesn't, even while
/// Windows can't clear it away yet (a thread stuck in a driver): its lock is
/// abandoned, and becomes ours.
fn held(mutex: HANDLE) -> bool {
    unsafe { WaitForSingleObject(mutex, 0) == WAIT_TIMEOUT }
}

fn run() -> Result<()> {
    // `asterdock.exe --settings` opens the Settings window.
    let args: Vec<String> = std::env::args().collect();
    // `asterdock.exe --ask`: Claude Code has a question, for the robot too.
    if args.get(1).is_some_and(|a| a == robot::ask::FLAG) {
        robot::ask::run();
        return Ok(());
    }
    // The program is being taken off this PC: Claude Code must not start it.
    if args.get(1).is_some_and(|a| a == "--forget-claude") {
        robot::hook::remove();
        return Ok(());
    }
    // `asterdock.exe --watchdog <pid>` restores Windows' taskbar if that
    // process dies while it is hidden. Not a second instance of the app.
    if let Some(pid) = taskbar::watchdog::watchdog_pid(&args) {
        taskbar::watchdog::run(pid);
        return Ok(());
    }
    // The words' language, for the setup window too.
    i18n::apply(&app::load_startup_config().0.general.language);
    let args = &args[1.min(args.len())..];
    // Named a setup, or removed from Windows' list of apps. This fork has no
    // updater, certificate or package registration: those jobs do nothing.
    if let Some(job) = std::env::current_exe().ok().and_then(|e| setup::job(&e, args)) {
        match job {
            setup::Job::Update(_) | setup::Job::Trust(_) => return Ok(()),
            job => std::process::exit(setup::run(job)),
        }
    }
    // Half a job: not a reason to start the app.
    if args.iter().any(|a| matches!(a.as_str(), setup::INSTALL_TO | setup::UPDATE | setup::UNINSTALL_FROM)) {
        return Ok(());
    }
    unsafe {
        let mutex = CreateMutexW(None, true, w!("Local\\AsterDock.Personal.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS && held(mutex) {
            // Sign-in should not disturb the already-running copy, even if it is paused.
            if launch::opens_settings(args, true)
                && let Ok(existing) = FindWindowW(window::overlay::CLASS_NAME, None)
            {
                let _ = PostMessageW(Some(existing), events::WM_APP_SHOW, WPARAM(1), LPARAM(0));
            }
            return Ok(());
        }

        // Before anything reads the files it brings; its language may be another.
        if backup::finish() {
            i18n::apply(&app::load_startup_config().0.general.language);
        }

        // A run that ended without restoring Windows' taskbar left a marker.
        // With the dock on, it takes over the taskbar as it is, still hidden.
        let (cfg, cfg_err) = app::load_startup_config();
        if !taskbar::takes_over(&cfg.taskbar) {
            taskbar::explorer::recover_at_startup();
        }
        store::come_back_after_updates();
        let _queue = ui_thread()?;

        let hwnd = window::overlay::create()?;
        let (tx, rx) = events::EventSender::new(hwnd);
        if let Some(e) = cfg_err {
            log::debug(&e.to_string());
        }
        let app = app::App::new(cfg, tx, rx, mutex)?;
        window::overlay::attach(hwnd, Box::new(app));
        if launch::opens_settings(args, false) {
            let _ = PostMessageW(Some(hwnd), events::WM_APP_SHOW, WPARAM(1), LPARAM(0));
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_running_copy_keeps_another_from_starting() {
        let make = || HANDLE(unsafe { CreateMutexW(None, true, w!("Local\\AsterDock.Test.SingleInstance")) }.unwrap().0);
        // Its thread is alive and has the lock.
        let (ready, is_ready) = std::sync::mpsc::channel();
        let (end, ends) = std::sync::mpsc::channel::<()>();
        let copy = std::thread::spawn(move || {
            make();
            ready.send(()).unwrap();
            let _ = ends.recv();
        });
        is_ready.recv().unwrap();
        let ours = make();
        assert!(held(ours));
        // It ended without letting go, and its handle is still open.
        end.send(()).unwrap();
        copy.join().unwrap();
        assert!(!held(ours));
    }
}
