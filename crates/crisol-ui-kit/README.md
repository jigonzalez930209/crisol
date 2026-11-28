# crisol-ui-kit

The shared UI layer of [Crisol](https://jigonzalez930209.github.io/crisol/): nine
themes, style tokens, the icon caches (Material and Lucide), fonts, localization, the
base component builders, and the widget functions.

It knows nothing about plots, viewers, commands, or the application, so `crisol-plot`
and `crisol-viewer` can build on it without pulling in the workbench. The `crisol` crate
re-exports every public item at its original path.

```rust
use crisol_ui_kit::components::{prelude::*, Button};
use crisol_ui_kit::egui;

# let ctx = egui::Context::default();
# let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
if Button::new("Save").show(ui).clicked() {
    // The caller owns the state.
}
# });
# output.textures_delta.clear();
```
