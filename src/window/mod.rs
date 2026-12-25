pub mod foreground;
pub mod overlay;
pub mod tray;
pub mod hotkeys;
pub mod keyhook;

/// The app's own icon (res/asterdock.ico), at the size of a window's icon or
/// the `small` one of a title bar and the tray; Windows' plain one if it
/// can't be read. Windows keeps it: it is never destroyed.
pub fn app_icon(small: bool) -> windows::Win32::UI::WindowsAndMessaging::HICON {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, HICON, IDI_APPLICATION, IMAGE_ICON, LR_SHARED, LoadIconW, LoadImageW, SM_CXICON, SM_CXSMICON,
    };
    /// Its number in res/app.rc.
    const ICON: usize = 1;
    unsafe {
        let px = GetSystemMetrics(if small { SM_CXSMICON } else { SM_CXICON });
        let own = GetModuleHandleW(None).and_then(|m| LoadImageW(Some(m.into()), windows::core::PCWSTR(ICON as *const u16), IMAGE_ICON, px, px, LR_SHARED));
        own.map(|h| HICON(h.0)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default()
    }
}
