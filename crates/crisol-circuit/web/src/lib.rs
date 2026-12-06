//! WebAssembly entry point for `crisol-circuit` interactive examples.

use crisol_circuit::render::ThemeMode;
use eframe::egui;
use wasm_bindgen::prelude::*;

#[path = "../../examples/editor/app.rs"]
mod app;

/// JavaScript handle to the running `crisol-circuit` demo.
#[wasm_bindgen]
pub struct WebHandle {
    runner: eframe::WebRunner,
    theme_inbox: std::cell::RefCell<Option<app::SharedThemeInbox>>,
    started: std::cell::Cell<bool>,
}

impl Default for WebHandle {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WebHandle {
    /// Install a panic hook and create the runner.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        Self {
            runner: eframe::WebRunner::new(),
            theme_inbox: std::cell::RefCell::new(None),
            started: std::cell::Cell::new(false),
        }
    }

    /// Start the demo described by `query` on `canvas`.
    #[wasm_bindgen]
    pub async fn start(&self, canvas: web_sys::HtmlCanvasElement, query: String) -> Result<(), JsValue> {
        if self.started.replace(true) {
            return Err(JsValue::from_str("the circuit demo has already started"));
        }
        let params = app::DemoParams::parse(&query);
        let embedded = params.embedded;
        let demo = app::CircuitExamplesApp::new(params).with_export_handler(download_file);
        self.theme_inbox.replace(Some(demo.theme_inbox()));

        let mut options = eframe::WebOptions::default();
        if embedded {
            options.should_prevent_default = Box::new(|event| match event {
                egui::Event::MouseWheel { .. } | egui::Event::Zoom(_) => has_focus(),
                _ => true,
            });
        }

        let result = self
            .runner
            .start(canvas, options, Box::new(move |_| Ok(Box::new(demo))))
            .await;
        if result.is_err() {
            self.started.set(false);
        }
        result
    }

    /// Switch the colour theme (`light` or `dark`) without losing state.
    #[wasm_bindgen]
    pub fn set_theme(&self, theme: &str) {
        let Some(inbox) = self.theme_inbox.borrow().clone() else {
            return;
        };
        if let Ok(mut guard) = inbox.lock() {
            let mode = if theme.to_ascii_lowercase().contains("dark") {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            *guard = Some(mode);
        }
    }

    /// Stop `eframe` and release its listeners.
    #[wasm_bindgen]
    pub fn destroy(&self) {
        self.runner.destroy();
    }

    /// Whether the app panicked.
    #[wasm_bindgen]
    pub fn has_panicked(&self) -> bool {
        self.runner.has_panicked()
    }

    /// The panic message, when the app panicked.
    #[wasm_bindgen]
    pub fn panic_message(&self) -> Option<String> {
        self.runner.panic_summary().map(|summary| summary.message())
    }
}

fn download_file(filename: &str, bytes: &[u8]) {
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    let mime = if filename.ends_with(".svg") {
        "image/svg+xml;charset=utf-8"
    } else if filename.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    };
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    let Ok(el) = document.create_element("a") else {
        let _ = web_sys::Url::revoke_object_url(&url);
        return;
    };
    if let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
        anchor.set_href(&url);
        anchor.set_download(filename);
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn has_focus() -> bool {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return true;
    };
    match (document.active_element(), document.body()) {
        (Some(active), Some(body)) => active != *body.unchecked_ref::<web_sys::Element>(),
        (Some(_), None) => true,
        (None, _) => false,
    }
}
