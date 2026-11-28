//! Property tests for the headless math: scales, ticks, decimation, and fits.

use crisol_core::data::Bounds;
use crisol_plot_core::axis::{Scale, TickRules, nice_step, ticks};
use crisol_plot_core::decimate::{simplify, thin};
use crisol_plot_core::fit::{Fit, FitKind};
use crisol_plot_core::transform::{ScreenPoint, ScreenRect, Transform};
use proptest::prelude::*;

fn frame() -> Transform {
    Transform {
        frame: ScreenRect::from_min_max(ScreenPoint::new(0.0, 0.0), ScreenPoint::new(900.0, 600.0)),
        view: Bounds::from_corners([0.0, 0.0], [10.0, 10.0]),
        x_scale: Scale::Linear,
        y_scale: Scale::Linear,
        y2: None,
    }
}

proptest! {
    #[test]
    fn every_scale_round_trips_its_forward_map(value in -1.0e9f64..1.0e9) {
        for scale in [Scale::Linear, Scale::Log10, Scale::SymmetricLog, Scale::Time, Scale::Category] {
            let forward = scale.forward(value);
            if forward.is_finite() {
                let back = scale.inverse(forward);
                let tolerance = 1.0e-9 * value.abs().max(1.0);
                prop_assert!((back - value).abs() <= tolerance, "{scale:?}: {value} -> {forward} -> {back}");
            }
        }
    }

    #[test]
    fn a_nice_step_always_covers_the_requested_interval(span in 1.0e-6f64..1.0e12, target in 2.0f64..100.0) {
        let step = nice_step(span, target);
        prop_assert!(step.is_finite());
        prop_assert!(step > 0.0);
        prop_assert!(step >= span / target, "step {step} is smaller than {} / {target}", span);
    }

    #[test]
    fn ticks_stay_inside_the_visible_span(min in -1.0e6f64..0.0, width in 1.0e-6f64..1.0e7) {
        let max = min + width;
        let ticks = ticks(Scale::Linear, min, max, 900.0, 70.0, TickRules::default());
        for tick in ticks {
            prop_assert!(tick.value >= min - width * 1.0e-9);
            prop_assert!(tick.value <= max + width * 1.0e-9);
        }
    }

    #[test]
    fn simplification_keeps_both_endpoints(points in proptest::collection::vec((0.0f32..900.0, 0.0f32..600.0), 0..200)) {
        let screen = points.iter().map(|(x, y)| ScreenPoint::new(*x, *y)).collect::<Vec<_>>();
        let simplified = simplify(screen.clone(), 0.5);
        prop_assert!(simplified.len() <= screen.len());
        if screen.len() >= 2 {
            prop_assert_eq!(simplified.first(), screen.first());
            prop_assert_eq!(simplified.last(), screen.last());
        }
    }

    #[test]
    fn thinning_returns_increasing_in_bounds_indices(points in proptest::collection::vec((0.0f64..10.0, 0.0f64..10.0), 0..500)) {
        let data = points.iter().map(|(x, y)| [*x, *y]).collect::<Vec<_>>();
        let indices = thin(&frame(), &data, 0.5);
        prop_assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(indices.iter().all(|index| *index < data.len()));
        if let Some(last) = data.len().checked_sub(1) {
            prop_assert_eq!(indices.last(), Some(&last));
        }
    }

    #[test]
    fn a_linear_fit_recovers_an_exact_line(intercept in -100.0f64..100.0, slope in -10.0f64..10.0, start in -100.0f64..100.0) {
        let data: Vec<[f64; 2]> = (0..8).map(|index| {
            let x = start + f64::from(index);
            [x, intercept + slope * x]
        }).collect();
        let fit = Fit::new(FitKind::Linear, &data).expect("a line has a fit");
        prop_assert!((fit.coefficients[0] - intercept).abs() < 1.0e-6);
        prop_assert!((fit.coefficients[1] - slope).abs() < 1.0e-6);
        prop_assert!((fit.r_squared - 1.0).abs() < 1.0e-9);
    }
}

#[test]
fn a_subnormal_span_does_not_panic_or_overflow_precision() {
    let small = f64::from_bits(6);
    let ticks = ticks(Scale::Linear, 0.0, small, 900.0, 70.0, TickRules::default());
    assert!(ticks.len() <= 1001);
    assert!(ticks.iter().all(|tick| tick.value.is_finite()));
    assert!(crisol_plot_core::axis::format_value(1.0, usize::MAX, 1.0).starts_with("1."));
}
