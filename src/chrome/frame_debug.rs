//! `CRISOL_FRAME_DEBUG=1`: a calibration overlay and log for window-frame bugs.
//!
//! The overlay paints a 1 px magenta frame on the edge of egui's content rect and a green
//! crosshair at egui's pointer. A screenshot then shows both offsets of the Windows
//! driver bug (see `crisol-window`): the render offset (magenta frame against the real
//! client area) and the input offset (green crosshair against the real cursor). The log,
//! `crisol-frame.log` in the temp folder, gets one line whenever the geometry, style or
//! pointer changes.
//!
//! Diagnostics never request a repaint: forcing frames hides the bug being measured.

use std::io::Write;
use std::sync::OnceLock;

use egui::{Color32, Context, Id, LayerId, Order, Stroke};

/// The overlay's frame colour, exact so a probe script can find it in a screenshot.
pub const FRAME_COLOR: Color32 = Color32::from_rgb(255, 0, 255);
/// The overlay's pointer crosshair colour.
pub const POINTER_COLOR: Color32 = Color32::from_rgb(0, 255, 0);

/// Whether `CRISOL_FRAME_DEBUG=1` is set (read once).
pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("CRISOL_FRAME_DEBUG").is_some_and(|value| value == "1"))
}

/// The log file the overlay writes to.
pub fn log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("crisol-frame.log")
}

/// Paints the overlay and logs changed geometry. Call once per frame; a no-op unless
/// [`enabled`].
pub(crate) fn show(ctx: &Context, window_rect: Option<(i32, i32, i32, i32)>, style: u32) {
    if !enabled() {
        return;
    }
    let content = ctx.content_rect();
    let pointer = ctx.input(|input| input.pointer.latest_pos());
    let painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::unique("crisol_frame_debug")));
    painter.rect_stroke(
        content.shrink(0.5),
        0.0,
        Stroke::new(1.0, FRAME_COLOR),
        egui::StrokeKind::Middle,
    );
    if let Some(at) = pointer {
        let stroke = Stroke::new(1.0, POINTER_COLOR);
        painter.line_segment([at - egui::vec2(12.0, 0.0), at + egui::vec2(12.0, 0.0)], stroke);
        painter.line_segment([at - egui::vec2(0.0, 12.0), at + egui::vec2(0.0, 12.0)], stroke);
    }
    let line = describe(ctx, window_rect, style, pointer);
    let last = Id::unique("crisol_frame_debug_last");
    if ctx.data(|data| data.get_temp::<String>(last)).as_deref() == Some(line.as_str()) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(last, line.clone()));
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(file, "{line}");
    }
}

fn describe(
    ctx: &Context,
    window_rect: Option<(i32, i32, i32, i32)>,
    style: u32,
    pointer: Option<egui::Pos2>,
) -> String {
    let content = ctx.content_rect();
    let (maximized, inner, outer) = ctx.input(|input| {
        let viewport = input.viewport();
        (viewport.maximized, viewport.inner_rect, viewport.outer_rect)
    });
    format!(
        "ppp={:.3} content={:?} inner={inner:?} outer={outer:?} maximized={maximized:?} win32_rect={window_rect:?} style={style:#010x} pointer={pointer:?}",
        ctx.pixels_per_point(),
        content,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_every_measurement() {
        let ctx = Context::default();
        let line = describe(&ctx, Some((0, 0, 800, 600)), 0x1600_0000, Some(egui::pos2(1.0, 2.0)));
        for key in [
            "ppp=",
            "content=",
            "inner=",
            "outer=",
            "maximized=",
            "win32_rect=",
            "style=0x16000000",
            "pointer=",
        ] {
            assert!(line.contains(key), "{key} missing from {line}");
        }
    }
}
