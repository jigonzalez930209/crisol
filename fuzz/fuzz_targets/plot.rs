//! The headless plot math must return finite or empty results, never panic, for any bytes.
#![no_main]

use crisol_core::data::Bounds;
use crisol_plot_core::axis::{Scale, TickRules, nice_step, ticks};
use crisol_plot_core::decimate::{simplify, thin};
use crisol_plot_core::fit::{Fit, FitKind};
use crisol_plot_core::transform::{ScreenPoint, ScreenRect, Transform};
use libfuzzer_sys::fuzz_target;

fn number(bytes: &[u8], offset: usize) -> f64 {
    let mut raw = [0u8; 8];
    for (index, byte) in bytes.iter().skip(offset).take(8).enumerate() {
        raw[index] = *byte;
    }
    let value = f64::from_bits(u64::from_le_bytes(raw));
    if value.is_finite() {
        value.clamp(-1.0e12, 1.0e12)
    } else {
        (u64::from_le_bytes(raw) % 2_000) as f64 / 100.0 - 10.0
    }
}

fuzz_target!(|bytes: &[u8]| {
    let a = number(bytes, 0);
    let b = number(bytes, 8);
    for scale in [Scale::Linear, Scale::Log10, Scale::SymmetricLog, Scale::Time, Scale::Category] {
        let _ = scale.inverse(scale.forward(a));
    }
    let _ = nice_step(a.abs() + 1.0, b.abs() + 1.0);
    let _ = ticks(Scale::Linear, a.min(b), a.max(b), 900.0, 70.0, TickRules::default());

    let transform = Transform {
        frame: ScreenRect::from_min_max(ScreenPoint::new(0.0, 0.0), ScreenPoint::new(900.0, 600.0)),
        view: Bounds::from_corners([0.0, 0.0], [10.0, 10.0]),
        x_scale: Scale::Linear,
        y_scale: Scale::Linear,
        y2: None,
    };
    let data: Vec<[f64; 2]> = bytes
        .chunks_exact(16)
        .take(256)
        .map(|chunk| [number(chunk, 0), number(chunk, 8)])
        .filter(|point| point[0].is_finite() && point[1].is_finite())
        .collect();
    let _ = thin(&transform, &data, 0.5);
    let screen: Vec<ScreenPoint> = data.iter().map(|point| transform.to_screen(*point)).collect();
    let _ = simplify(screen, 0.5);
    for kind in [FitKind::Linear, FitKind::Exponential, FitKind::Power, FitKind::Logarithmic, FitKind::MovingAverage(3)] {
        let _ = Fit::new(kind, &data);
    }
});
