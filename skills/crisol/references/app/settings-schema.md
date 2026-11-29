# Settings forms

> Turn a JSON Schema into a SettingsSchema form and paint it with the UI kit. Live page: <https://jigonzalez930209.github.io/crisol/app/settings-schema.html>

`crisol-ui-kit` can generate a typed form from the `properties` of a JSON Schema. It
supports booleans, bounded numbers, free text, and string enums, which covers most
application preferences and extension settings.

## Build the form

```rust
use crisol_ui_kit::components::SettingsSchema;

fn main() {
    let schema = serde_json::json!({
        "properties": {
            "enabled": {
                "type": "boolean",
                "title": "Enable capture",
                "description": "Record incoming frames.",
                "default": true
            },
            "rate": {
                "type": "number",
                "title": "Sample rate",
                "minimum": 1.0,
                "maximum": 1000.0,
                "default": 100.0
            },
            "mode": {
                "type": "string",
                "title": "Mode",
                "enum": ["fast", "safe"],
                "default": "fast"
            }
        }
    });

    let form = SettingsSchema::from_schema(&schema).expect("schema");
    assert_eq!(form.settings.len(), 3);
    assert!(form.bool("enabled"));
    assert_eq!(form.number("rate"), 100.0);
    assert_eq!(form.text("mode"), "fast");
    println!("settings form ok");
}
```

`SettingKind` is `Bool`, `Number { min, max }`, `Text`, or `Choice(Vec<String>)`.
`Setting::description` adds help text; the key is stable and is what you persist.

## Paint it

In an egui frame, call `show`; it returns `true` when any value changed:

```rust
use crisol_ui_kit::components::SettingsSchema;

fn settings(ui: &mut egui::Ui, form: &mut SettingsSchema) {
    if form.show(ui) {
        // Persist form.values or apply the changed keys now.
    }
}
```

`show` paints a checkbox, a `DragValue` with the schema range, a single-line field, or a
combo box. The form never writes a file and never applies a theme; the caller owns both.

## From the host schema

The host schema describes a whole application, not just settings. Pick the object you
want to expose and pass that object to `from_schema`:

```rust
let schema = crisol_host::HostSpec::schema();
let window = schema.get("properties").and_then(|properties| properties.get("window"));
if let Some(window) = window {
    let form = crisol_ui_kit::components::SettingsSchema::from_schema(window);
    assert!(form.is_ok());
}
```

`HostSpec::schema()` needs `crisol-host/schema` (included by the default headless host
features). The generated schema is the same one the sidecar prints with `--schema`.

## High contrast

The high-contrast variant keeps the same form controls and switches the token set:

```rust
let high = crisol::theme::Theme::dark().high_contrast();
assert!(high.accessibility_issues().is_empty());
crisol::theme::apply_tokens(ctx, &high);
```

The accessibility report lists the AA/AAA pairs and the tests that enforce them.
