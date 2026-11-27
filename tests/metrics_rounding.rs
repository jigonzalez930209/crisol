#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

//! Unit conversions round exactly like `emath` (PIX-MET-02).

use crisol::egui::emath::GuiRounding;
use crisol::metrics::round_to_pixels;

/// A small deterministic generator, so the table is identical on every machine.
struct Lcg(u64);

impl Lcg {
    fn next_f32(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let value = (self.0 >> 40) as f32 / (1u64 << 24) as f32;
        value * 2.0 - 1.0
    }
}

// spec: PIX-MET-02
#[test]
fn ten_thousand_values_match_emath() {
    let mut rng = Lcg(0x5eed);
    for _ in 0..10_000 {
        let points = rng.next_f32() * 1_000.0;
        let pixels_per_point = 0.5 + (rng.next_f32() + 1.0) * 1.75;
        assert_eq!(
            round_to_pixels(points, pixels_per_point),
            points.round_to_pixels(pixels_per_point),
            "points {points} at {pixels_per_point} ppp"
        );
    }
}

#[test]
fn zero_sized_rows_are_stable() {
    for ppp in [0.5, 1.0, 1.25, 1.5, 2.0, 3.0] {
        assert_eq!(round_to_pixels(0.0, ppp), 0.0);
        assert_eq!(round_to_pixels(-0.0, ppp), 0.0);
    }
}
