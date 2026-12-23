//! Where the desktop's icons are, so the status pill isn't put on them.
//! Asked of Explorer through the shell's own interface.

use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Shell::{FOLDERVIEWMODE, FWF_NOICONS, IFolderView2, SVGIO_ALLVIEW};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
use windows::core::{Interface, Result};

use crate::events::{AppEvent, EventSender};
use crate::layout::RectI;

/// Asks in the background: Explorer may be busy. `AppEvent::DesktopIcons`
/// has the answer.
pub fn look(tx: EventSender) {
    crate::net::spawn("icons", move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        match places() {
            Ok(all) => tx.send(AppEvent::DesktopIcons(all)),
            Err(e) => crate::log::debug(&format!("desktop icons: {e}")),
        }
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

/// The room every icon takes with its name (screen px); none while Windows
/// doesn't show them.
fn places() -> Result<Vec<RectI>> {
    unsafe {
        let view: IFolderView2 = crate::preview::selection::desktop()?.QueryActiveShellView()?.cast()?;
        if view.GetCurrentFolderFlags()? & FWF_NOICONS.0 as u32 != 0 {
            return Ok(Vec::new());
        }
        let (mut mode, mut icon) = (FOLDERVIEWMODE::default(), 0);
        view.GetViewModeAndIconSize(&mut mode, &mut icon)?;
        let icon = icon_px(icon, GetDpiForSystem());
        let mut cell = POINT::default();
        view.GetSpacing(&mut cell)?;
        let origin = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let mut all = Vec::new();
        for i in 0..view.ItemCount(SVGIO_ALLVIEW)? {
            let Ok(item) = view.Item(i) else { continue };
            let at = view.GetItemPosition(item);
            CoTaskMemFree(Some(item as *const _));
            if let Ok(at) = at {
                all.push(cell_of((at.x + origin.0, at.y + origin.1), icon, (cell.x, cell.y)));
            }
        }
        Ok(all)
    }
}

/// How large the icons' pictures are (px). Explorer says -1 for its usual
/// ones: 48 at 100%.
fn icon_px(said: i32, dpi: u32) -> i32 {
    if said > 0 { said } else { (48 * dpi / 96) as i32 }
}

/// The cell of an icon whose picture's corner is `at`: the picture is in its
/// middle, the name below it.
fn cell_of(at: (i32, i32), icon: i32, cell: (i32, i32)) -> RectI {
    let left = at.0 - (cell.0 - icon).max(0) / 2;
    RectI { left, top: at.1, right: left + cell.0, bottom: at.1 + cell.1 }
}

/// Where from `from` to `to` something `want` wide goes in the strip from
/// `top` to `bottom` without touching an icon: the first place with room for
/// all of it, else the widest if it is at least `least`. Icons all along the
/// strip leave no choice: then it is as if there were none.
pub fn clear_of(icons: &[RectI], (from, to): (i32, i32), (top, bottom): (i32, i32), want: i32, least: i32) -> (i32, i32) {
    let mut taken: Vec<(i32, i32)> = icons.iter().filter(|r| r.top < bottom && r.bottom > top).map(|r| (r.left, r.right)).collect();
    taken.sort_unstable();
    taken.push((to, to));
    let (mut at, mut free) = (from, Vec::new());
    for (left, right) in taken {
        let end = left.min(to);
        if end > at {
            free.push((at, end));
        }
        at = at.max(right);
    }
    let wide = |r: &(i32, i32)| r.1 - r.0;
    let widest = || free.iter().rev().max_by_key(|r| wide(r)).filter(|r| wide(r) >= least);
    free.iter().find(|r| wide(r) >= want).or_else(widest).copied().unwrap_or((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: (i32, i32) = (95, 125);

    fn at(col: i32, row: i32) -> RectI {
        cell_of((col * CELL.0 + 17, row * CELL.1 + 2), 60, CELL)
    }

    #[test]
    fn the_usual_icons_have_a_size_too() {
        assert_eq!((icon_px(-1, 120), icon_px(0, 96), icon_px(96, 120)), (60, 48, 96));
        // As seen on a screen at 125%.
        assert_eq!(cell_of((17, 5), icon_px(-1, 120), (95, 110)), RectI { left: 0, top: 5, right: 95, bottom: 115 });
    }

    #[test]
    fn the_pill_goes_beside_the_icons_in_its_way() {
        let strip = (0, 70);
        let column = [at(0, 0), at(0, 1), at(0, 2)];
        assert_eq!(clear_of(&column, (18, 800), strip, 600, 250), (95, 800));
        assert_eq!(clear_of(&[at(0, 0), at(1, 0)], (18, 800), strip, 600, 250), (190, 800));
        // Icons further down aren't in the way.
        assert_eq!(clear_of(&column[1..], (18, 800), strip, 600, 250), (18, 800));
        assert_eq!(clear_of(&[], (18, 800), strip, 600, 250), (18, 800));
    }

    #[test]
    fn it_may_go_between_icons_or_be_narrower() {
        let strip = (0, 70);
        let apart = [at(0, 0), at(4, 0)];
        assert_eq!(clear_of(&apart, (18, 800), strip, 280, 250), (95, 380), "between the two");
        assert_eq!(clear_of(&apart, (18, 800), strip, 600, 250), (475, 800), "the widest");
        let full: Vec<RectI> = (0..9).map(|c| at(c, 0)).collect();
        assert_eq!(clear_of(&full, (18, 800), strip, 600, 250), (18, 800), "no choice");
    }

    #[test]
    #[ignore = "asks Explorer"]
    fn live_places() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        crate::monitors::enumerate();
        let start = std::time::Instant::now();
        println!("{:?} {:?}", places(), start.elapsed());
    }
}
