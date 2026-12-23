//! The glass along the rest of a dock's edge: a plain layer that blurs what
//! the wallpaper has there, where windows are kept out beside a dock that
//! stays. It lies right on the desktop, beneath every app's window, so full
//! screen apps and dragged windows cover it.

use std::sync::Once;

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_BOTTOM, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
    WM_MOUSEACTIVATE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, Result, w};

use crate::config::{Backdrop, Rgba, Theme};
use crate::layout::RectI;
use crate::log;
use crate::render::device::RenderDevice;
use crate::render::island::IslandVisual;

const CLASS: PCWSTR = w!("AsterDockStrip");

/// Light enough to be seen as glass on a black wallpaper too, where there is
/// nothing to blur, and to set off the dock's own darker glass.
const TINT: Rgba = Rgba(0xFF, 0xFF, 0xFF, 0x1C);

/// The strips to have, given each dock's edge and whether it fills it.
pub fn wanted(on: bool, stays: bool, docks: impl Iterator<Item = (RectI, bool)>) -> Vec<RectI> {
    docks.filter(|(_, full)| on && stays && !full).map(|(area, _)| area).collect()
}

/// Makes `strips` those at `want`; one already there is left alone.
pub fn sync(strips: &mut Vec<Strip>, want: &[RectI], dev: &RenderDevice) {
    let blur = crate::render::blur_behind();
    strips.retain(|s| s.blur == blur && want.contains(&s.area));
    for area in want {
        if strips.iter().any(|s| s.area == *area) {
            continue;
        }
        match Strip::open(dev, *area, blur) {
            Ok(s) => strips.push(s),
            Err(e) => log::debug(&format!("taskbar strip failed: {e}")),
        }
    }
}

pub struct Strip {
    hwnd: HWND,
    _visual: IslandVisual,
    area: RectI,
    blur: bool,
}

impl Strip {
    fn open(dev: &RenderDevice, area: RectI, blur: bool) -> Result<Strip> {
        register_class();
        let (w, h) = (area.width(), area.height());
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let hwnd = unsafe { CreateWindowExW(ex, CLASS, w!("Dock glass"), WS_POPUP, area.left, area.top, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
        let draw = || -> Result<IslandVisual> {
            let on = BOOL(1);
            unsafe {
                let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&on as *const BOOL).cast(), size_of::<BOOL>() as u32);
            }
            let mut v = IslandVisual::new(dev, hwnd)?;
            v.set_theme(&Theme { backdrop: Backdrop::Glass, tint: TINT, chosen: true, ..Theme::default() })?;
            v.without_shine()?;
            v.set_shape(Vector2 { x: w as f32, y: h as f32 }, Vector2 { x: 0.0, y: 0.0 }, 0.0, None, 0.0, false)?;
            unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), area.left, area.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)? };
            Ok(v)
        };
        match draw() {
            Ok(visual) => Ok(Strip { hwnd, _visual: visual, area, blur }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return };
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
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // A click neither takes the keyboard nor brings it in front of windows.
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fitted_dock_that_stays_has_glass_beside_it() {
        let (a, b) = (RectI { left: 0, top: 800, right: 1536, bottom: 864 }, RectI { left: 1536, top: 1020, right: 3456, bottom: 1080 });
        let of = |on, stays| wanted(on, stays, [(a, false), (b, true)].into_iter());
        assert_eq!(of(true, true), [a], "a full width dock is glass itself");
        assert!(of(false, true).is_empty());
        assert!(of(true, false).is_empty(), "windows reach the edge");
    }
}
