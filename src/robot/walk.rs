//! The robot away from its desk: a window of its own as long as the walk, which
//! the mouse goes through, so that nothing beneath it is in the way.

use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{SpriteVisual, Visual};
use windows::Foundation::Numerics::Vector3;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_TRANSPARENT,
};
use windows::core::{HSTRING, Interface, Result, w};

use super::moves::{MIDDLE, Rig, fade, steps_in};
use super::{PICTURE, STANDING, create_window};
use crate::layout::RectI;
use crate::render::device::RenderDevice;

/// How far it goes (DIP); not at all when there is less room than the second.
const FAR: f32 = 150.0;
const LEAST: f32 = 70.0;
/// The figure's part of the window, in the pictures' own units.
const WIDE: f32 = 240.0;

/// How many steps it can go from its window `at` towards the middle of `work`,
/// and how far that is (px). `unit`: px of one of the pictures' own.
pub fn room(work: RectI, at: RectI, left: bool, scale: f32, unit: f32) -> Option<(u32, i32)> {
    let free = (if left { at.left - work.left } else { work.right - at.right }) as f32;
    let (steps, far) = steps_in(free.min(FAR * scale) / unit);
    (free >= LEAST * scale).then_some((steps, (far * unit).round() as i32))
}

/// The walk's window for the robot's at `at`, and where the figure's middle is
/// in it beside the desk and at the far end (px).
fn window_at(at: RectI, left: bool, far: i32, unit: f32) -> (RectI, (f32, f32)) {
    let half = (WIDE * unit / 2.0).round() as i32;
    let tall = (PICTURE.1 * unit).round() as i32;
    // Where it stands beside its desk.
    let feet = (if left { at.right as f32 - STANDING * unit } else { at.left as f32 + STANDING * unit }).round() as i32;
    let (from, to) = if left { (feet - far, feet) } else { (feet, feet + far) };
    let r = RectI { left: from - half, top: at.bottom - tall, right: to + half, bottom: at.bottom };
    let (near, end) = if left { (half + far, half) } else { (half, half + far) };
    (r, (near as f32, end as f32))
}

pub struct Walker {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    rig: Rig,
    /// It stands there and waves.
    waves: Visual,
    ends: (f32, f32),
    steps: u32,
    left: bool,
    unit: f32,
}

impl Drop for Walker {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Walker {
    /// Beside its desk, ready to go. `waves`: how it stands at the far end,
    /// its middle at `middle` (px).
    pub fn new(dev: &RenderDevice, rig: Rig, (waves, middle): (SpriteVisual, f32), at: RectI, left: bool, (steps, far): (u32, i32), unit: f32) -> Result<Walker> {
        let (r, ends) = window_at(at, left, far, unit);
        let hwnd = create_window(w!("Robot walking"))?;
        let made = (|| {
            unsafe {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize);
                SetWindowPos(hwnd, None, r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE | SWP_NOZORDER)?;
            }
            let interop: ICompositorDesktopInterop = dev.compositor.cast()?;
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
            let root = dev.compositor.CreateContainerVisual()?;
            root.Children()?.InsertAtTop(&rig.all)?;
            root.Children()?.InsertAtTop(&waves)?;
            waves.SetOffset(Vector3 { x: ends.1 - middle, y: 0.0, z: 0.0 })?;
            waves.SetOpacity(0.0)?;
            rig.all.SetOpacity(0.0)?;
            target.SetRoot(&root)?;
            // Empty yet: a window takes a moment to be there, its picture none.
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            Ok((target, waves.cast()?))
        })();
        match made {
            Ok((target, waves)) => Ok(Walker { hwnd, _target: target, rig, waves, ends, steps, left, unit }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    /// Off to the far end.
    pub fn go(&self, dev: &RenderDevice) -> Result<()> {
        self.rig.all.SetOpacity(1.0)?;
        self.walk(dev, self.ends, self.left)
    }

    /// Not seen any more, back at its desk.
    pub fn hide(&self) -> Result<()> {
        self.rig.all.StopAnimation(&HSTRING::from("Opacity"))?;
        self.rig.all.SetOpacity(0.0)
    }

    /// There: it turns to the user.
    pub fn wave(&self, dev: &RenderDevice) -> Result<()> {
        fade(dev, &self.waves, true)?;
        fade(dev, &self.rig.all.cast()?, false)
    }

    pub fn come_back(&self, dev: &RenderDevice) -> Result<()> {
        fade(dev, &self.waves, false)?;
        fade(dev, &self.rig.all.cast()?, true)?;
        self.walk(dev, (self.ends.1, self.ends.0), !self.left)
    }

    fn walk(&self, dev: &RenderDevice, (from, to): (f32, f32), left: bool) -> Result<()> {
        let corner = MIDDLE * self.unit;
        self.rig.walk(dev, self.steps, (from - corner, to - corner), left, self.unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RectI = RectI { left: 0, top: 0, right: 1920, bottom: 1040 };
    const UNIT: f32 = 81.0 / PICTURE.1;

    #[test]
    fn it_starts_beside_its_desk_and_stays_on_the_screen() {
        for left in [true, false] {
            let at = if left { RectI { left: 1802, top: 929, right: 1920, bottom: 1040 } } else { RectI { left: 0, top: 929, right: 118, bottom: 1040 } };
            let (steps, far) = room(WORK, at, left, 1.0, UNIT).unwrap();
            assert!(steps >= 8 && far <= FAR as i32 && far > FAR as i32 - 15, "{steps} steps, {far} px");
            let (r, (near, end)) = window_at(at, left, far, UNIT);
            assert_eq!((r.height(), r.bottom), (81, 1040));
            assert_eq!((near - end).abs(), far as f32);
            assert!((at.left..at.right).contains(&(r.left + near as i32)), "beside its desk");
            assert!(r.left >= WORK.left && r.right <= WORK.right);
        }
        let tight = RectI { left: 40, top: 0, right: 158, bottom: 1040 };
        assert!(room(WORK, tight, true, 1.0, UNIT).is_none());
    }
}
