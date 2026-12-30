//! The chosen window's live picture on a card of glass outside the wheel,
//! beside its app's slice. Windows itself draws the picture (a DWM
//! thumbnail), so a browser's shows the tab that is open.

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow};
use windows::core::{PCWSTR, Result, w};

use super::glass;
use crate::config::Theme;
use crate::layout::{RectF, RectI};
use crate::render::device::RenderDevice;
use crate::render::island::IslandVisual;
use crate::taskbar::peek::{Thumb, fitted};
use crate::taskbar::winwatch;

pub const CLASS: PCWSTR = w!("AsterDockWheelView");

/// Sizes (DIP): the largest picture, the glass around it, its corners, and
/// the gaps to the wheel and to the screen's edge.
const LARGEST: (f32, f32) = (400.0, 250.0);
const PAD: f32 = 8.0;
const RADIUS: f32 = 12.0;
const GAP: f32 = 12.0;
const EDGE: f32 = 12.0;

/// The wheel in the middle of its screen (DIP, from the wheel's middle).
#[derive(Clone, Copy, Debug)]
pub struct Around {
    /// The wheel's radius.
    pub wheel: f32,
    /// Half the screen's width and height.
    pub half: (f32, f32),
}

impl Around {
    /// How far a card's sides may be from the middle.
    fn room(&self) -> (f32, f32) {
        (self.half.0 - EDGE, self.half.1 - EDGE)
    }

    /// The largest picture that has a place beside the wheel, or else above
    /// and beneath it.
    fn picture(&self) -> (f32, f32) {
        let (rx, ry) = self.room();
        let clear = self.wheel + GAP + 2.0 * PAD;
        let share = ((rx - clear) / LARGEST.0).max((ry - clear) / LARGEST.1).clamp(0.0, 1.0);
        (LARGEST.0 * share, LARGEST.1 * share)
    }

    /// The card for a window `src` large.
    pub fn card(&self, src: (f32, f32)) -> (f32, f32) {
        let (w, h) = self.picture();
        let r = fitted(src, RectF { x: 0.0, y: 0.0, w, h });
        (r.w + 2.0 * PAD, r.h + 2.0 * PAD)
    }

    fn clear_of_wheel(&self, (x, y): (f32, f32), (w, h): (f32, f32)) -> bool {
        let (dx, dy) = ((x.abs() - w / 2.0).max(0.0), (y.abs() - h / 2.0).max(0.0));
        dx.hypot(dy) >= self.wheel + GAP - 0.01
    }

    /// The nearest place to the wheel in the direction (`dx`, `dy`) from `at`.
    fn out(&self, at: (f32, f32), (dx, dy): (f32, f32), size: (f32, f32)) -> (f32, f32) {
        let (mut near, mut far) = (0.0, self.wheel + GAP + size.0 + size.1);
        for _ in 0..24 {
            let mid = (near + far) / 2.0;
            if self.clear_of_wheel((at.0 + dx * mid, at.1 + dy * mid), size) { far = mid } else { near = mid }
        }
        (at.0 + dx * far, at.1 + dy * far)
    }

    /// The middle of the card of a slice at `angle` (clockwise from the top):
    /// straight out from the slice; where the screen ends too soon for that,
    /// as near to it as there is room.
    pub fn place(&self, angle: f32, size: (f32, f32)) -> (f32, f32) {
        let (rx, ry) = self.room();
        let (mx, my) = ((rx - size.0 / 2.0).max(0.0), (ry - size.1 / 2.0).max(0.0));
        let fits = |(x, y): (f32, f32)| x.abs() <= mx + 0.01 && y.abs() <= my + 0.01;
        let (dx, dy) = (angle.sin(), -angle.cos());
        let straight = self.out((0.0, 0.0), (dx, dy), size);
        if fits(straight) {
            return straight;
        }
        // A slice at the very top or bottom has its card on the right.
        let side = if dx < -0.01 { -1.0 } else { 1.0 };
        let beside = self.out((0.0, straight.1.clamp(-my, my)), (side, 0.0), size);
        if fits(beside) {
            return beside;
        }
        let end = if dy > 0.01 { 1.0 } else { -1.0 };
        let over = self.out((straight.0.clamp(-mx, mx), 0.0), (0.0, end), size);
        (over.0.clamp(-mx, mx), over.1.clamp(-my, my))
    }
}

/// The card on the screen.
pub struct View {
    hwnd: HWND,
    visual: IslandVisual,
    around: Around,
    /// The wheel's middle (screen px).
    middle: (f32, f32),
    scale: f32,
    /// What it shows, if Windows has a picture of it. Dropped before the
    /// window it is on.
    of: Option<(isize, usize, Option<Thumb>)>,
}

impl View {
    pub fn new(island: HWND, dev: &RenderDevice, theme: &Theme, screen: RectI, scale: f32, wheel: f32) -> Result<View> {
        let middle = ((screen.left + screen.right) as f32 / 2.0, (screen.top + screen.bottom) as f32 / 2.0);
        let around = Around { wheel, half: (screen.width() as f32 / scale / 2.0, screen.height() as f32 / scale / 2.0) };
        let at = RectI { left: screen.left, top: screen.top, right: screen.left + 1, bottom: screen.top + 1 };
        let (hwnd, visual) = glass(CLASS, w!("Alt+Tab preview"), at, island, theme, |h| IslandVisual::beneath(dev, h))?;
        Ok(View { hwnd, visual, around, middle, scale, of: None })
    }

    /// Shows window `h` beside slice `slice`, which is at `angle`; goes away
    /// when there is no picture of it.
    pub fn show(&mut self, h: isize, slice: usize, angle: f32) {
        if self.of.as_ref().is_some_and(|(was, at, _)| (*was, *at) == (h, slice)) {
            return;
        }
        // The one before goes first.
        self.of = None;
        let thumb = self.put(h, angle);
        if thumb.is_none() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.of = Some((h, slice, thumb));
    }

    fn put(&mut self, h: isize, angle: f32) -> Option<Thumb> {
        // Of a minimised window there is only its title bar.
        if winwatch::is_minimised(h) {
            return None;
        }
        let thumb = Thumb::new(self.hwnd, HWND(h as *mut _))?;
        let (s, (w, h)) = (self.scale, thumb.source_size()?);
        let size = self.around.card((w / s, h / s));
        let (x, y) = self.around.place(angle, size);
        let px = |v: f32| (v * s).round() as i32;
        let (w, h, pad) = (px(size.0), px(size.1), px(PAD));
        let left = (self.middle.0 + x * s - w as f32 / 2.0).round() as i32;
        let top = (self.middle.1 + y * s - h as f32 / 2.0).round() as i32;
        let placed = (|| {
            self.visual.set_shape(Vector2 { x: w as f32, y: h as f32 }, Vector2 { x: 0.0, y: 0.0 }, RADIUS * s, None, 0.0, false)?;
            thumb.place(RECT { left: pad, top: pad, right: w - pad, bottom: h - pad })?;
            unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), left, top, w, h, SWP_SHOWWINDOW | SWP_NOACTIVATE) }
        })();
        placed.inspect_err(|e| crate::log::debug(&format!("wheel preview failed: {e}"))).ok()?;
        Some(thumb)
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.of = None;
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{PI, TAU};

    fn on(w: f32, h: f32) -> Around {
        Around { wheel: 200.0, half: (w / 2.0, h / 2.0) }
    }

    #[test]
    fn it_is_on_the_screen_and_never_over_the_wheel() {
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0), (1536.0, 864.0), (1366.0, 768.0), (1280.0, 720.0), (1024.0, 768.0), (1080.0, 1920.0), (768.0, 1366.0)] {
            let a = on(w, h);
            for src in [(w, h), (960.0, 600.0), (400.0, 900.0), (300.0, 120.0)] {
                let size = a.card(src);
                for i in 0..48 {
                    let (x, y) = a.place(TAU * i as f32 / 48.0, size);
                    assert!(a.clear_of_wheel((x, y), size), "{w}x{h} {src:?} {i}");
                    assert!(x.abs() + size.0 / 2.0 <= w / 2.0 - EDGE + 0.1 && y.abs() + size.1 / 2.0 <= h / 2.0 - EDGE + 0.1, "{w}x{h} {src:?} {i}");
                }
            }
        }
    }

    #[test]
    fn it_is_beside_its_slice() {
        let a = on(1920.0, 1080.0);
        let size = a.card((1920.0, 1080.0));
        let (x, y) = a.place(PI / 2.0, size);
        assert!((x - (200.0 + GAP + size.0 / 2.0)).abs() < 0.1 && y.abs() < 0.1);
        assert!(a.place(1.5 * PI, size).0 < 0.0);
        // There is room above and beneath.
        let (top, bottom) = (a.place(0.0, size), a.place(PI, size));
        assert!(top.0.abs() < 0.1 && top.1 < 0.0 && bottom.0.abs() < 0.1 && bottom.1 > 0.0);
        // On a low screen there isn't: to the side, but as high as it goes.
        let low = on(1366.0, 768.0);
        let size = low.card((1366.0, 768.0));
        let top = low.place(0.0, size);
        assert!(top.0 > 0.0 && top.1 < 0.0, "{top:?}");
    }

    #[test]
    fn the_card_has_the_windows_shape_and_is_never_larger_than_it() {
        let a = on(1920.0, 1080.0);
        assert_eq!(a.card((1600.0, 1000.0)), (400.0 + 2.0 * PAD, 250.0 + 2.0 * PAD));
        assert_eq!(a.card((300.0, 120.0)), (300.0 + 2.0 * PAD, 120.0 + 2.0 * PAD));
        let tall = a.card((500.0, 1000.0));
        assert_eq!(tall, (125.0 + 2.0 * PAD, 250.0 + 2.0 * PAD));
        assert!(on(1024.0, 768.0).card((1600.0, 1000.0)).0 >= 280.0);
    }
}
