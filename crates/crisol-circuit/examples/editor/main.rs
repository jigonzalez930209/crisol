//! Interactive Boukamp DSL circuit editor examples (desktop app).
//!
//! Run with:
//! - `cargo run -p crisol-circuit --example editor`
//! - `cargo run -p crisol-circuit --example editor -- example=catalog theme=dark`

mod app;

use app::{CircuitExamplesApp, DemoParams};
use eframe::egui;

fn main() -> eframe::Result {
    let query: String = std::env::args().skip(1).collect::<Vec<_>>().join("&");
    let params = DemoParams::parse(&query);
    eframe::run_native(
        "crisol-circuit examples",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1180.0, 760.0]),
            ..Default::default()
        },
        Box::new(move |_cc| Ok(Box::new(CircuitExamplesApp::new(params)))),
    )
}
