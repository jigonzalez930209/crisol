//! Shared helpers for the parity tests.

#![allow(clippy::expect_used, dead_code)]

use std::io::Read;

use serde_json::{Value, json};

/// Loads a gzipped JSON fixture from `tests/fixtures`.
pub fn load(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::File::open(path).expect("fixture");
    let mut text = String::new();
    flate2::read::GzDecoder::new(file)
        .read_to_string(&mut text)
        .expect("gzip");
    serde_json::from_str(&text).expect("json")
}

/// Numbers as f64; the generator's `{ "$num": "NaN" }` as null (what serde_json writes).
pub fn norm(value: &Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(items) => Value::Array(items.iter().map(norm).collect()),
        Value::Object(map) if map.contains_key("$num") => Value::Null,
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), norm(v))).collect()),
        other => other.clone(),
    }
}

/// A serializable value as normalised JSON.
pub fn val<T: serde::Serialize>(value: &T) -> Value {
    norm(&serde_json::to_value(value).expect("serialize"))
}

/// FNV-1a 64 over UTF-8, as the generators compute it.
pub fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Removes `id` from every diagnostic in a `diagnostics` array field.
pub fn strip_diag_ids(mut value: Value) -> Value {
    if let Some(Value::Array(items)) = value.get_mut("diagnostics") {
        for item in items {
            if let Value::Object(map) = item {
                map.remove("id");
            }
        }
    }
    value
}

/// Collects mismatches and reports them together.
#[derive(Default)]
pub struct Checker {
    pub failures: Vec<String>,
    pub checks: usize,
}

impl Checker {
    pub fn value(&mut self, case: &str, field: &str, got: Value, want: &Value) {
        self.checks += 1;
        let want = norm(want);
        let got = norm(&got);
        if got != want {
            self.failures.push(format!(
                "[{case}] {field}\n   got: {}\n  want: {}",
                clip(&got.to_string()),
                clip(&want.to_string())
            ));
        }
    }

    pub fn finish(&self, what: &str) {
        if !self.failures.is_empty() {
            let shown: Vec<&str> = self.failures.iter().take(20).map(String::as_str).collect();
            #[allow(clippy::panic)]
            {
                panic!(
                    "{} of {} {what} checks failed:\n\n{}",
                    self.failures.len(),
                    self.checks,
                    shown.join("\n\n")
                );
            }
        }
        eprintln!("{} {what} checks passed", self.checks);
    }
}

pub fn clip(text: &str) -> String {
    let short: String = text.chars().take(600).collect();
    if short.len() < text.len() {
        format!("{short}…")
    } else {
        short
    }
}
