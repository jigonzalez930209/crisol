//! Keeps an undecorated winit window truly borderless on Windows.
//!
//! winit 0.30 leaves `WS_CAPTION | WS_BORDER | WS_THICKFRAME` on an undecorated window.
//! On a **restored** window the invisible ~8 px resize border of `WS_THICKFRAME` stays in
//! the window rect, and some Windows 10 OpenGL drivers draw the surface inside it: the
//! whole UI moves right and down, with black bands on the top and left and the same
//! amount cut off the right and bottom. Maximized windows are unaffected.
//!
//! [`BorderlessFrame`] removes the caption styles, drops `WS_THICKFRAME` while the window
//! is restored (edge resizing then comes from the app, see `crisol::handle_window_edges`),
//! answers `WM_NCCALCSIZE` so the client area is the whole window, nudges the size by one
//! pixel after every frame change so the GL surface is re-created, and keeps a parked
//! maximize clear of the taskbar. winit writes the caption back on every flag change
//! (maximize, restore, minimize, focus); the window procedure filters it in
//! `WM_STYLECHANGING` so it never reaches the driver, and [`BorderlessFrame::maintain`],
//! called once per frame, stays as a backstop.
//!
//! Never force continuous repaint to diagnose a frame problem: repainting every frame
//! re-runs the backstop and hides exactly the driver bug the filter exists for.
//!
//! `CRISOL_FRAME_FIX=0` turns every correction off, to compare against plain winit.
//!
//! Outside Windows everything is a no-op.

use raw_window_handle::HasWindowHandle;

/// A top-level window kept borderless across winit's style changes.
#[derive(Debug)]
pub struct BorderlessFrame {
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: isize,
}

impl BorderlessFrame {
    /// Takes over `window`'s frame. `None` outside Windows, for a non-Win32 handle, or
    /// when `CRISOL_FRAME_FIX=0`.
    pub fn new(window: &impl HasWindowHandle) -> Option<Self> {
        if std::env::var_os("CRISOL_FRAME_FIX").is_some_and(|value| value == "0") {
            return None;
        }
        #[cfg(windows)]
        {
            let raw_window_handle::RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            let hwnd = win32::find_window_by_handle(handle.hwnd.get())?;
            win32::hide_resize_border(hwnd);
            let frame = Self { hwnd };
            frame.maintain();
            Some(frame)
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            None
        }
    }

    /// Keeps the resize border while the edge drag that is about to start runs, so
    /// Windows' sizing loop has a frame to resize. Call right before sending
    /// `BeginResize`; the window procedure clears it when the drag ends.
    pub fn begin_resize(&self) {
        #[cfg(windows)]
        {
            win32::ALLOW_RESIZE_BORDER.store(true, std::sync::atomic::Ordering::Relaxed);
            let style = win32::style(self.hwnd);
            if style & win32::RESIZE_BORDER_STYLE == 0 {
                win32::set_style(self.hwnd, style | win32::RESIZE_BORDER_STYLE);
            }
        }
    }

    /// Re-strips the styles and keeps a parked maximize clear of the taskbar. Cheap when
    /// nothing changed; call once per frame.
    pub fn maintain(&self) {
        #[cfg(windows)]
        {
            strip(self.hwnd);
            keep_clear_of_the_taskbar(self.hwnd);
        }
    }
}

#[cfg(windows)]
fn strip(hwnd: isize) {
    let style = win32::style(hwnd);
    let allow = win32::ALLOW_RESIZE_BORDER.load(std::sync::atomic::Ordering::Relaxed);
    let mut remove = win32::filtered_styles(style, allow);
    if !allow && !win32::is_maximized(hwnd) {
        remove |= win32::RESIZE_BORDER_STYLE;
    }
    let borderless = style & !remove;
    if borderless == style {
        return;
    }
    win32::set_style(hwnd, borderless);
    win32::refresh_frame(hwnd);
    win32::nudge_size(hwnd);
}

#[cfg(windows)]
fn keep_clear_of_the_taskbar(hwnd: isize) {
    if !win32::is_maximized(hwnd) {
        return;
    }
    let (Some(rect), Some((monitor, work))) = (win32::window_rect(hwnd), win32::monitor_rects(hwnd)) else {
        return;
    };
    let Some((left, top, right, bottom)) = clamped_rect(rect, monitor, work) else {
        return;
    };
    let (Some(width), Some(height)) = (right.checked_sub(left), bottom.checked_sub(top)) else {
        return;
    };
    win32::set_window_rect(hwnd, left, top, width, height);
}

/// How far a parked maximize may reach past a monitor or work-area edge.
#[cfg_attr(not(windows), allow(dead_code))]
const MAX_FRAME: i32 = 32;

type Rect = (i32, i32, i32, i32);

/// The corrected outer rect for a parked maximize, or `None` when the window is not one
/// (dragged, snapped) or is already correct.
#[cfg_attr(not(windows), allow(dead_code))]
fn clamped_rect(rect: Rect, monitor: Rect, work: Rect) -> Option<Rect> {
    let (l, t, r, b) = rect;
    let (ml, mt, mr, mb) = monitor;
    let (wl, wt, wr, wb) = work;
    if ml >= mr || mt >= mb || wl < ml || wt < mt || wr > mr || wb > mb || wl >= wr || wt >= wb {
        return None;
    }
    let border = [
        (ml == wl).then(|| ml.checked_sub(l)).flatten(),
        (mt == wt).then(|| mt.checked_sub(t)).flatten(),
        (mr == wr).then(|| r.checked_sub(mr)).flatten(),
        (mb == wb).then(|| b.checked_sub(mb)).flatten(),
    ]
    .into_iter()
    .flatten()
    .filter(|n| (0..=MAX_FRAME).contains(n))
    .min()?;
    let parked = |monitor: Option<i32>, work: Option<i32>| monitor == Some(border) || work == Some(border);
    if !parked(ml.checked_sub(l), wl.checked_sub(l))
        || !parked(mt.checked_sub(t), wt.checked_sub(t))
        || !parked(r.checked_sub(mr), r.checked_sub(wr))
        || !parked(b.checked_sub(mb), b.checked_sub(wb))
    {
        return None;
    }
    let corrected = (
        wl.checked_sub(border)?,
        wt.checked_sub(border)?,
        wr.checked_add(border)?,
        wb.checked_add(border)?,
    );
    (corrected != rect).then_some(corrected)
}

#[cfg(windows)]
mod win32;

#[cfg(test)]
mod tests {
    use super::clamped_rect;

    #[test]
    fn a_maximize_respects_taskbars_on_every_edge() {
        let monitor = (0, 0, 1920, 1080);
        let rect = (-8, -8, 1928, 1088);
        for (work, expected) in [
            ((0, 0, 1920, 1046), (-8, -8, 1928, 1054)),
            ((0, 48, 1920, 1080), (-8, 40, 1928, 1088)),
            ((48, 0, 1920, 1080), (40, -8, 1928, 1088)),
            ((0, 0, 1872, 1080), (-8, -8, 1880, 1088)),
        ] {
            assert_eq!(clamped_rect(rect, monitor, work), Some(expected));
            assert_eq!(clamped_rect(expected, monitor, work), None, "already corrected");
        }
    }

    #[test]
    fn a_maximize_without_a_taskbar_or_being_dragged_is_left_alone() {
        let monitor = (0, 0, 1920, 1080);
        assert_eq!(clamped_rect((-8, -8, 1928, 1088), monitor, monitor), None);
        let work = (0, 48, 1920, 1080);
        assert_eq!(clamped_rect((100, 200, 1100, 900), monitor, work), None);
        assert_eq!(clamped_rect((0, 48, 960, 1080), monitor, work), None);
    }
}
