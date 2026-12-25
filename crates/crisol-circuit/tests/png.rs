//! The PNG of a circuit, as pixels.
#![cfg(feature = "png")]
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crisol_circuit::export::{build_download_circuit_svg, render_circuit_png, standalone_svg};

fn image(dsl: &str, scale: f32) -> image::RgbaImage {
    let svg = build_download_circuit_svg(dsl, Default::default()).unwrap();
    image::load_from_memory(&render_circuit_png(&svg, scale).unwrap())
        .unwrap()
        .to_rgba8()
}

fn near(pixel: &image::Rgba<u8>, color: [u8; 3]) -> bool {
    pixel[3] > 200 && pixel.0.iter().zip(color).all(|(a, b)| a.abs_diff(b) < 24)
}

/// The rasterizer does not know `var(--name)`: symbols and wires were missing.
#[test]
fn symbols_wires_and_labels_reach_the_png() {
    let image = image("R1{100}-C1{1e-5}", 2.0);
    for (what, color) in [
        ("resistor", [0xdc, 0x26, 0x26]),
        ("capacitor", [0x25, 0x63, 0xeb]),
        ("wire", [0x1e, 0x29, 0x3b]),
        ("label", [0x0f, 0x17, 0x2a]),
    ] {
        let count = image.pixels().filter(|pixel| near(pixel, color)).count();
        assert!(count > 60, "{what}: {count} pixels");
    }
}

/// Edge pixels are half transparent; their color must not be darkened by the alpha too.
#[test]
fn soft_edges_keep_their_color() {
    let image = image("R1", 2.0);
    let edges = image
        .pixels()
        .filter(|pixel| (60..200).contains(&pixel[3]) && pixel[0] > pixel[2].saturating_add(40))
        .collect::<Vec<_>>();
    assert!(!edges.is_empty());
    assert!(edges.iter().all(|pixel| pixel[0] > 190), "{:?}", edges[0]);
}

#[test]
fn long_labels_are_not_cut_at_the_border() {
    let image = image("Q1{0.0000012345678,0.8512345678}", 2.0);
    let (width, height) = image.dimensions();
    let border = (0..height)
        .flat_map(|y| [(0, y), (width - 1, y)])
        .chain((0..width).flat_map(|x| [(x, 0), (x, height - 1)]));
    assert!(border.into_iter().all(|(x, y)| image.get_pixel(x, y)[3] == 0));
}

/// A size past the limit gives a smaller picture of the whole circuit, not a corner of it.
#[test]
fn a_huge_circuit_is_scaled_down_instead_of_cropped() {
    let dsl = (0..90).map(|index| format!("R{index}")).collect::<Vec<_>>().join("-");
    let image = image(&dsl, 8.0);
    assert!(image.width() <= 8192);
    let tail = (image.width() * 98 / 100..image.width())
        .flat_map(|x| (0..image.height()).map(move |y| (x, y)))
        .filter(|(x, y)| image.get_pixel(*x, *y)[3] > 0)
        .count();
    assert!(tail > 0, "the last resistor is missing");
}

#[test]
fn a_standalone_svg_has_a_size_and_no_css_variables() {
    let svg = build_download_circuit_svg("R1-C1", Default::default()).unwrap();
    let standalone = standalone_svg(&svg);
    assert!(!standalone.contains("var("));
    let head = standalone.split_once('>').unwrap().0;
    assert!(!head.contains("100%") && head.contains(" height=\""), "{head}");
    assert!(standalone.contains("stroke=\"#dc2626\""));
}
