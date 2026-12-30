//! Windows' side: which picture each screen shows.

use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::core::{HSTRING, PWSTR, Result};

/// A screen (as Windows names it) and its picture; empty for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub screen: String,
    pub path: String,
}

fn desktop() -> Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

fn taken(s: PWSTR) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe {
        let out = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0 as *const _));
        out
    }
}

/// What every connected screen shows now.
pub fn now() -> Result<Vec<Slot>> {
    let d = desktop()?;
    unsafe {
        let mut out = Vec::new();
        for i in 0..d.GetMonitorDevicePathCount()? {
            let screen = taken(d.GetMonitorDevicePathAt(i)?);
            // Screens no longer connected are listed too, without a place.
            let there = d.GetMonitorRECT(&HSTRING::from(&screen)).is_ok_and(|r| r.right > r.left);
            if there {
                let path = taken(d.GetWallpaper(&HSTRING::from(&screen))?);
                out.push(Slot { screen, path });
            }
        }
        Ok(out)
    }
}
