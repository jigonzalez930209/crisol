//! The Win32 calls behind [`crate::BorderlessFrame`].

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, EnumWindows, GWL_STYLE, GWLP_WNDPROC, GetWindowLongPtrW, GetWindowRect, IsZoomed,
    NCCALCSIZE_PARAMS, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_DPICHANGED, WM_EXITSIZEMOVE, WM_NCCALCSIZE, WM_SIZE,
    WM_STYLECHANGED, WM_STYLECHANGING, WM_WINDOWPOSCHANGED, WS_BORDER, WS_CAPTION, WS_THICKFRAME,
};

/// The caption styles a custom title bar must not carry.
pub(crate) const CAPTION_STYLES: u32 = WS_CAPTION | WS_BORDER;
/// The resize border, dropped while the window is restored.
pub(crate) const RESIZE_BORDER_STYLE: u32 = WS_THICKFRAME;

static ORIGINAL_PROC: AtomicIsize = AtomicIsize::new(0);
/// Set while an app-driven edge drag runs: the restored window keeps `WS_THICKFRAME`
/// until Windows leaves its size/move loop.
pub(crate) static ALLOW_RESIZE_BORDER: AtomicBool = AtomicBool::new(false);
/// Run from the window procedure after every geometry, style or DPI change.
pub(crate) static FRAME_CHANGE: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

/// Reads the Win32 window style.
pub(crate) fn style(hwnd: isize) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 }
}

/// Writes the Win32 window style.
pub(crate) fn set_style(hwnd: isize, style: u32) {
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
    }
}

/// Asks Windows to recalculate the frame without moving or resizing the window.
pub(crate) fn refresh_frame(hwnd: isize) {
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOCOPYBITS | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Resizes the window by one pixel and back, so the renderer and the GL surface pick up a
/// frame change. Some Windows 10 OpenGL drivers keep the old surface offset until the size
/// changes. A no-op on a maximized window.
pub(crate) fn nudge_size(hwnd: isize) {
    if is_maximized(hwnd) {
        return;
    }
    let Some((left, top, right, bottom)) = window_rect(hwnd) else {
        return;
    };
    let (width, height) = (right - left, bottom - top);
    let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
    unsafe {
        SetWindowPos(hwnd, 0, 0, 0, width + 1, height, flags);
        SetWindowPos(hwnd, 0, 0, 0, width, height, flags);
    }
}

/// Removes the non-client frame of a restored window.
///
/// Without a caption the window keeps `WS_THICKFRAME` for edge resizing and Aero snap,
/// but its resize border is still reserved as non-client area: the compositor places the
/// surface inside it, so a restored window shows a black band along the top and left and
/// loses the same amount at the right and bottom. Answering `WM_NCCALCSIZE` with 0 makes
/// the client area the whole window. A maximized window is left to winit, which already
/// fits it to the monitor. Safe to call more than once.
pub(crate) fn hide_resize_border(hwnd: isize) {
    if ORIGINAL_PROC.load(Ordering::Acquire) != 0 {
        return;
    }
    let previous = unsafe { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) };
    if previous == 0 {
        return;
    }
    ORIGINAL_PROC.store(previous, Ordering::Release);
    unsafe {
        let hook: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = frame_proc;
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook as usize as isize);
    }
    refresh_frame(hwnd);
}

unsafe extern "system" fn frame_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_STYLECHANGING && wparam as i32 == GWL_STYLE && lparam != 0 {
        // winit writes the caption back on every flag change (maximize, restore, focus).
        // Filter it before it lands: some Intel GL drivers place the surface below a caption
        // the style only describes and squash it into what is left (issue #12).
        // SAFETY: for WM_STYLECHANGING, lparam points to a STYLESTRUCT owned by Windows.
        let change = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
        change.styleNew &= !filtered_styles(change.styleNew, ALLOW_RESIZE_BORDER.load(Ordering::Relaxed));
    }
    if message == WM_EXITSIZEMOVE {
        ALLOW_RESIZE_BORDER.store(false, Ordering::Relaxed);
    }
    if message == WM_NCCALCSIZE && wparam != 0 && lparam != 0 {
        if unsafe { IsZoomed(hwnd) } == 0 {
            // The proposed window rect (rgrc[0]) stays the client rect.
            return 0;
        }
        // Maximized: WS_THICKFRAME extends the outer rect past the monitor work area by
        // the invisible resize border. Clamp the client rect directly to the monitor's
        // work area using MONITOR_DEFAULTTONEAREST (winit uses MONITOR_DEFAULTTONULL,
        // which can leave rgrc[0] unclamped).
        // SAFETY: for WM_NCCALCSIZE with wparam != 0, lparam points to NCCALCSIZE_PARAMS.
        let params = unsafe { &mut *(lparam as *mut NCCALCSIZE_PARAMS) };
        if let Some(work) = monitor_work_rect_for(&params.rgrc[0]) {
            params.rgrc[0] = work;
            return 0;
        }
    }
    let original = ORIGINAL_PROC.load(Ordering::Acquire);
    // SAFETY: `original` is the procedure GetWindowLongPtrW returned for this window.
    let original: windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC = unsafe { std::mem::transmute(original) };
    let result = unsafe { CallWindowProcW(original, hwnd, message, wparam, lparam) };
    if is_frame_change(message)
        && let Some(callback) = FRAME_CHANGE.get()
    {
        callback();
    }
    result
}

/// Messages after which the GL surface shows a stale frame until a new one is drawn.
pub(crate) fn is_frame_change(message: u32) -> bool {
    matches!(message, WM_WINDOWPOSCHANGED | WM_SIZE | WM_STYLECHANGED | WM_DPICHANGED)
}

/// The style bits to remove from `style`: the caption always, and the resize border
/// unless an app-driven edge drag is running (a maximized window cannot be edge-resized,
/// and keeping `WS_THICKFRAME` causes Wine/Mutter and some compositors to attach an OS
/// frame/title bar around the custom one).
pub(crate) fn filtered_styles(style: u32, allow_resize_border: bool) -> u32 {
    let _ = style;
    let mut remove = CAPTION_STYLES;
    if !allow_resize_border {
        remove |= RESIZE_BORDER_STYLE;
    }
    remove
}

/// Whether the window is maximized.
pub(crate) fn is_maximized(hwnd: isize) -> bool {
    unsafe { IsZoomed(hwnd) != 0 }
}

/// The outer window rect as `(left, top, right, bottom)`.
pub(crate) fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
    }
    Some(rect_tuple(rect))
}

/// The work-area rect of the monitor nearest `rect`.
fn monitor_work_rect_for(rect: &RECT) -> Option<RECT> {
    let monitor = unsafe { MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    unsafe {
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
    }
    Some(info.rcWork)
}

/// The window monitor's rect and work-area rect.
pub(crate) fn monitor_rects(hwnd: isize) -> Option<((i32, i32, i32, i32), (i32, i32, i32, i32))> {
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    unsafe {
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
    }
    Some((rect_tuple(info.rcMonitor), rect_tuple(info.rcWork)))
}

/// Moves and resizes the outer window rect, then refreshes the frame.
pub(crate) fn set_window_rect(hwnd: isize, left: i32, top: i32, width: i32, height: i32) {
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            left,
            top,
            width,
            height,
            SWP_FRAMECHANGED | SWP_NOCOPYBITS | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

struct Search {
    target: isize,
    found: Option<isize>,
}

unsafe extern "system" fn find_window(hwnd: HWND, lparam: LPARAM) -> i32 {
    let search = unsafe { &mut *(lparam as *mut Search) };
    if hwnd == search.target {
        search.found = Some(hwnd);
        0 // Stop enumerating.
    } else {
        1
    }
}

/// Finds the top-level window with the given handle.
pub(crate) fn find_window_by_handle(target: isize) -> Option<isize> {
    let mut search = Search { target, found: None };
    unsafe {
        EnumWindows(Some(find_window), &mut search as *mut Search as LPARAM);
    }
    search.found
}

fn rect_tuple(rect: RECT) -> (i32, i32, i32, i32) {
    (rect.left, rect.top, rect.right, rect.bottom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::WS_MAXIMIZE;

    #[test]
    fn the_caption_is_always_filtered() {
        let restored = WS_CAPTION | WS_THICKFRAME;
        assert_eq!(filtered_styles(restored, false), CAPTION_STYLES | WS_THICKFRAME);
        assert_eq!(filtered_styles(restored, true), CAPTION_STYLES);
        assert_eq!(
            filtered_styles(restored | WS_MAXIMIZE, false),
            CAPTION_STYLES | WS_THICKFRAME
        );
        assert_eq!(filtered_styles(restored | WS_MAXIMIZE, true), CAPTION_STYLES);
    }

    #[test]
    fn geometry_style_and_dpi_changes_are_frame_changes() {
        for message in [WM_WINDOWPOSCHANGED, WM_SIZE, WM_STYLECHANGED, WM_DPICHANGED] {
            assert!(is_frame_change(message));
        }
        assert!(!is_frame_change(WM_STYLECHANGING));
        assert!(!is_frame_change(WM_NCCALCSIZE));
    }
}
