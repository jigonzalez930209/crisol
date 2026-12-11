//! The undecorated native window: options, edge resizing, and window commands.
//!
//! The workbench draws its own title bar, so the OS decorations are off. The window is
//! moved by dragging the title bar's center, resized from bands on all four edges and
//! corners (see [`handle_window_edges`]), and controlled through
//! [`WindowAction`].

use egui::{Context, ResizeDirection, ViewportCommand};

/// A window control request from the title bar.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowAction {
    /// Minimize the window.
    Minimize,
    /// Maximize or restore the window.
    ToggleMaximize,
    /// Close through the application's normal close path.
    Close,
}

/// Native options for a workbench window: no OS decorations, the glow renderer,
/// 980×720 by default, at least 640×420.
///
/// Not available on wasm; use `eframe::WebRunner` with `eframe::WebOptions` there.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_options(title: &str) -> eframe::NativeOptions {
    native_options_sized(title, [980.0, 720.0], [640.0, 420.0])
}

/// Native options with an explicit initial and minimum inner size.
///
/// Not available on wasm; use `eframe::WebRunner` with `eframe::WebOptions` there.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_options_sized(title: &str, size: [f32; 2], min_size: [f32; 2]) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size(min_size)
            .with_decorations(false)
            .with_title(title),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

/// Force the OS decorations off once per viewport on Windows.
///
/// Windows can keep a native frame after the initial `with_decorations(false)` when the
/// window is created hidden or restored from a previous session. Re-sending the viewport
/// command removes that strip, which is the source of the vertical pointer offset seen on
/// some Windows builds.
pub fn ensure_undecorated(ctx: &Context) {
    #[cfg(target_os = "windows")]
    {
        let frame = ctx.data(|data| data.get_temp::<std::sync::Arc<crisol_window::BorderlessFrame>>(frame_id()));
        if let Some(frame) = &frame {
            frame.maintain();
            // The driver shows the last frame stretched over the new geometry until fresh
            // frames arrive; keep drawing briefly after a change, then go idle again.
            if frame.repaint_pending() {
                ctx.request_repaint();
            }
        }
        super::frame_debug::show(
            ctx,
            frame.as_ref().and_then(|frame| frame.window_rect()),
            frame.as_ref().map_or(0, |frame| frame.style()),
        );
        let id = egui::Id::unique("workbench_force_undecorated");
        let sent = ctx.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
        if !sent {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
            ctx.data_mut(|data| data.insert_temp(id, true));
        }
    }
    #[cfg(not(target_os = "windows"))]
    super::frame_debug::show(ctx, None, 0);
}

/// Whether the window is maximized.
pub fn is_maximized(ctx: &Context) -> bool {
    ctx.input(|input| input.viewport().maximized.unwrap_or(false))
}

/// Run a window action. `Close` sends the viewport close command, which arrives back at
/// the application as a close request it can still cancel (for unsaved changes).
pub fn apply_window_action(ctx: &Context, action: WindowAction) {
    match action {
        WindowAction::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
        WindowAction::ToggleMaximize => ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized(ctx))),
        WindowAction::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
    }
}

/// How far into the window the resize bands reach, in points. Wider than
/// [`crate::metrics::RESIZE_EDGE`] so the edge is easy to find with a mouse on every
/// platform; the bands sit on panel padding, so no control loses clicks.
pub const WINDOW_RESIZE_EDGE: f32 = 6.0;

/// The resize direction for a pointer at `position` in a window spanning `rect`, or
/// `None` away from the edges. Corners take a band twice as wide, so they are easy to hit.
pub fn window_edge_at(rect: egui::Rect, position: egui::Pos2) -> Option<ResizeDirection> {
    if !rect.expand(1.0).contains(position) {
        return None;
    }
    let near = |distance: f32, band: f32| distance <= band;
    let corner = WINDOW_RESIZE_EDGE * 2.0;
    let (left, right) = (position.x - rect.left(), rect.right() - position.x);
    let (top, bottom) = (position.y - rect.top(), rect.bottom() - position.y);
    let north = near(top, WINDOW_RESIZE_EDGE) || (near(top, corner) && (near(left, corner) || near(right, corner)));
    let south =
        near(bottom, WINDOW_RESIZE_EDGE) || (near(bottom, corner) && (near(left, corner) || near(right, corner)));
    let west = near(left, WINDOW_RESIZE_EDGE) || (near(left, corner) && (near(top, corner) || near(bottom, corner)));
    let east = near(right, WINDOW_RESIZE_EDGE) || (near(right, corner) && (near(top, corner) || near(bottom, corner)));
    match (north, south, west, east) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (true, _, _, true) => Some(ResizeDirection::NorthEast),
        (_, true, true, _) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, ..) => Some(ResizeDirection::North),
        (_, true, ..) => Some(ResizeDirection::South),
        (_, _, true, _) => Some(ResizeDirection::West),
        (_, _, _, true) => Some(ResizeDirection::East),
        _ => None,
    }
}

fn resize_cursor(direction: ResizeDirection) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    match direction {
        ResizeDirection::North => C::ResizeNorth,
        ResizeDirection::South => C::ResizeSouth,
        ResizeDirection::East => C::ResizeEast,
        ResizeDirection::West => C::ResizeWest,
        ResizeDirection::NorthEast => C::ResizeNorthEast,
        ResizeDirection::NorthWest => C::ResizeNorthWest,
        ResizeDirection::SouthEast => C::ResizeSouthEast,
        ResizeDirection::SouthWest => C::ResizeSouthWest,
    }
}

/// Resize an undecorated window from all four edges and corners: shows the resize cursor
/// over an edge and starts an OS resize when the primary button goes down there. Works on
/// Windows, Linux (X11 and Wayland), and macOS. Call once per frame, before the panels.
pub fn handle_window_edges(ctx: &Context) {
    // A maximized or fullscreen window has no edges to drag.
    if is_maximized(ctx) || ctx.input(|input| input.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    // While a button is held the pointer belongs to whatever it pressed (a drag, a
    // selection); only a fresh press on an edge starts a resize.
    let (position, pressed, held) = ctx.input(|input| {
        (
            input.pointer.latest_pos(),
            input.pointer.primary_pressed(),
            input.pointer.any_down(),
        )
    });
    let Some(position) = position else {
        return;
    };
    let Some(direction) = window_edge_at(ctx.content_rect(), position) else {
        return;
    };
    if held && !pressed {
        return;
    }
    ctx.set_cursor_icon(resize_cursor(direction));
    if pressed {
        #[cfg(target_os = "windows")]
        if let Some(frame) =
            ctx.data(|data| data.get_temp::<std::sync::Arc<crisol_window::BorderlessFrame>>(frame_id()))
        {
            frame.begin_resize();
        }
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

/// Keep the window truly borderless on Windows: removes the invisible resize border of a
/// restored undecorated window, which some drivers draw as black bands on the top and
/// left (see `crisol-window`). Call once from the app constructor; [`ensure_undecorated`]
/// (and so `show_workbench`) then maintains it every frame. A no-op off Windows.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_window_frame(cc: &eframe::CreationContext<'_>) {
    if let Some(frame) = crisol_window::BorderlessFrame::new(cc) {
        let ctx = cc.egui_ctx.clone();
        frame.on_frame_change(move || ctx.request_repaint());
        let frame = std::sync::Arc::new(frame);
        cc.egui_ctx.data_mut(|data| data.insert_temp(frame_id(), frame));
    }
}

fn frame_id() -> egui::Id {
    egui::Id::unique("crisol_borderless_frame")
}

/// Keep the OS window title in sync ("name • — App" style is up to the caller).
pub fn set_window_title(ctx: &Context, title: &str) {
    ctx.send_viewport_cmd(ViewportCommand::Title(title.to_owned()));
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    #[test]
    fn every_edge_and_corner_resizes() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let at = |x, y| window_edge_at(rect, egui::pos2(x, y));
        assert_eq!(at(400.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(400.0, 599.0), Some(ResizeDirection::South));
        assert_eq!(at(1.0, 300.0), Some(ResizeDirection::West));
        assert_eq!(at(799.0, 300.0), Some(ResizeDirection::East));
        assert_eq!(at(2.0, 2.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(10.0, 598.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(790.0, 3.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(799.0, 590.0), Some(ResizeDirection::SouthEast));
        assert_eq!(at(400.0, 300.0), None);
        assert_eq!(at(400.0, 10.0), None);
    }
}
