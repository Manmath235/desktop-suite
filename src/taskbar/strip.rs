//! What lies beside a dock that stays, where windows are kept out: a soft
//! blur of the wallpaper's colours, also where the picture itself is black.
//! It lies right on the desktop, beneath every app's window, so full screen
//! apps and dragged windows cover it.

use std::sync::Once;

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_BOTTOM, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
    WM_MOUSEACTIVATE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};

use crate::config::{Backdrop, Rgba, Theme};
use crate::layout::{RectF, RectI};
use crate::log;
use crate::render::device::RenderDevice;
use crate::render::island::IslandVisual;
use crate::ui::painter::{TextCache, draw_on};

const CLASS: PCWSTR = w!("AsterDockStrip");

/// The strips to have, given each dock's edge and whether it fills it.
pub fn wanted(on: bool, stays: bool, docks: impl Iterator<Item = (RectI, bool)>) -> Vec<RectI> {
    docks.filter(|(_, full)| on && stays && !full).map(|(area, _)| area).collect()
}

/// Makes `strips` those at `want`; one already there is left alone.
pub fn sync(strips: &mut Vec<Strip>, want: &[RectI], dev: &RenderDevice, text: &TextCache) {
    // Empty until the picture has been looked at, or without one.
    let colours = crate::wallpaper::colours::band();
    strips.retain(|s| s.colours == colours && want.contains(&s.area));
    for area in want.iter().filter(|_| !colours.is_empty()) {
        if strips.iter().any(|s| s.area == *area) {
            continue;
        }
        match Strip::open(dev, text, *area, &colours) {
            Ok(s) => strips.push(s),
            Err(e) => log::debug(&format!("taskbar strip failed: {e}")),
        }
    }
}

pub struct Strip {
    hwnd: HWND,
    _visual: IslandVisual,
    area: RectI,
    colours: Vec<Rgba>,
}

impl Strip {
    fn open(dev: &RenderDevice, text: &TextCache, area: RectI, colours: &[Rgba]) -> Result<Strip> {
        register_class();
        let (w, h) = (area.width(), area.height());
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let hwnd = unsafe { CreateWindowExW(ex, CLASS, w!("Dock background"), WS_POPUP, area.left, area.top, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
        let draw = || -> Result<IslandVisual> {
            let mut v = IslandVisual::new(dev, hwnd)?;
            let theme = Theme { backdrop: Backdrop::Solid, tint: colours[colours.len() / 2], ..Theme::default() };
            v.set_theme(&theme)?;
            v.resize_content(dev, w as f32, h as f32)?;
            let all = RectF { x: 0.0, y: 0.0, w: w as f32, h: h as f32 };
            draw_on(v.content_surface(), &dev.dwrite, text, &theme, 1.0, |p| p.band(all, colours))?;
            v.set_shape(Vector2 { x: w as f32, y: h as f32 }, Vector2 { x: 0.0, y: 0.0 }, 0.0, None, 0.0, false)?;
            unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), area.left, area.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)? };
            Ok(v)
        };
        match draw() {
            Ok(visual) => Ok(Strip { hwnd, _visual: visual, area, colours: colours.to_vec() }),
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
    fn only_a_fitted_dock_that_stays_has_a_strip() {
        let (a, b) = (RectI { left: 0, top: 800, right: 1536, bottom: 864 }, RectI { left: 1536, top: 1020, right: 3456, bottom: 1080 });
        let of = |on, stays| wanted(on, stays, [(a, false), (b, true)].into_iter());
        assert_eq!(of(true, true), [a], "a full width dock is glass itself");
        assert!(of(false, true).is_empty());
        assert!(of(true, false).is_empty(), "windows reach the edge");
    }
}
