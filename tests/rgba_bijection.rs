//! `crisol_core::Rgba` and `egui::Color32` are a lossless bijection (PIX-COL-01).
//!
//! The exhaustive 2³² sweep is ignored by default because it takes seconds in release;
//! `cargo xtask core-check` runs it with `--release --ignored`.

use crisol::core::color::Rgba;
use crisol::egui::Color32;
use rayon::prelude::*;

fn convert(bits: u32) -> u64 {
    let bits = std::hint::black_box(bits);
    let bytes = bits.to_le_bytes();
    let [r, g, b, a] = bytes;
    let rgba = Rgba::from_array(bytes);
    let color = Color32::from_rgba_premultiplied(r, g, b, a);
    let mut mismatches = 0;
    if color.to_array() != rgba.to_array() {
        mismatches += 1;
    }
    if Rgba::from_array(color.to_array()) != rgba {
        mismatches += 1;
    }
    if (color.r(), color.g(), color.b(), color.a()) != (rgba.r(), rgba.g(), rgba.b(), rgba.a()) {
        mismatches += 1;
    }
    std::hint::black_box(mismatches)
}

#[test]
fn a_sample_of_every_channel_width_is_lossless() {
    for bits in (0..=u32::MAX).step_by(16_777_213) {
        assert_eq!(convert(bits), 0);
    }
    for bits in [0, 1, 255, 256, 0x00ff_ffff, 0xffff_fffe, u32::MAX] {
        assert_eq!(convert(bits), 0);
    }
}

// spec: PIX-COL-01
#[test]
#[ignore = "exhaustive 2^32 sweep; run with `cargo test --release -- --ignored`"]
fn every_premultiplied_color_is_a_bijection() {
    let (mismatches, total): (u64, u64) = (0..=u32::MAX)
        .into_par_iter()
        .map(|bits| (convert(bits), 1u64))
        .reduce(|| (0, 0), |left, right| (left.0 + right.0, left.1 + right.1));
    assert_eq!(mismatches, 0);
    assert_eq!(total, 4_294_967_296, "every u32 pattern is covered");
}
