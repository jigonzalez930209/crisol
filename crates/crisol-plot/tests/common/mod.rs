//! Shared helpers for the component tests.

#![allow(dead_code)]

use crisol_plot::egui::{self, Event, Modifiers, PointerButton, Pos2, ViewportCommand};
use crisol_plot::{ThemeId, theme};
use egui_kittest::{Harness, SnapshotOptions};

/// The one snapshot policy, read from `kittest.toml`: no per-pixel tolerance and no failed
/// pixels (PIX-01). `platform-pixels.yml` relaxes that file outside the reference (PIX-02).
// spec: PIX-01, PIX-ENV-02, PIX-ENV-03
pub fn snapshot_options() -> SnapshotOptions {
    SnapshotOptions::new()
}

/// The scale of the snapshot pass: `1` for the reference, `2` for the HiDPI pass.
pub fn snapshot_scale() -> f32 {
    std::env::var("CRISOL_SNAPSHOT_SCALE")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|scale| *scale > 0.0)
        .unwrap_or(1.0)
}

/// A snapshot name with the scale suffix: `<name>` or `<name>@2x`.
pub fn snapshot_name(name: impl Into<String>) -> String {
    let name = name.into();
    let scale = snapshot_scale();
    if (scale - 1.0).abs() < f32::EPSILON {
        name
    } else if (scale - 2.0).abs() < f32::EPSILON {
        format!("{name}@2x")
    } else {
        format!("{name}@{scale}x")
    }
}

/// A harness of `size` over GitHub Light with `state`.
pub fn harness<'a, S>(size: [f32; 2], state: S, app: impl FnMut(&mut egui::Ui, &mut S) + 'a) -> Harness<'a, S> {
    themed(ThemeId::GithubLight, size, state, app)
}

/// A harness with an explicit theme.
pub fn themed<'a, S>(
    id: ThemeId,
    size: [f32; 2],
    state: S,
    app: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(snapshot_scale())
        .with_max_steps(64)
        .with_context_setup(move |ctx| theme::apply_id(ctx, id))
        .build_ui_state(app, state)
}

/// A harness whose clock advances 1/60 s per step, for double clicks and animations.
pub fn realtime<'a, S>(size: [f32; 2], state: S, app: impl FnMut(&mut egui::Ui, &mut S) + 'a) -> Harness<'a, S> {
    Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .with_pixels_per_point(snapshot_scale())
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .with_context_setup(|ctx| theme::apply_id(ctx, ThemeId::GithubLight))
        .build_ui_state(app, state)
}

/// Press and release the primary button at `pos` within one frame.
pub fn click_at<S>(harness: &Harness<'_, S>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
}

/// Press the primary button at `pos` and keep it down.
pub fn press_at<S>(harness: &Harness<'_, S>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
}

/// Release the primary button at `pos`.
pub fn release_at<S>(harness: &Harness<'_, S>, pos: Pos2) {
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
}

/// The viewport commands of the last frame.
pub fn commands<S>(harness: &Harness<'_, S>) -> Vec<ViewportCommand> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|output| output.commands.iter().cloned())
        .collect()
}
