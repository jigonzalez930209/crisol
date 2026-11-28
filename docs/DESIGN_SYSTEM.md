# Crisol UI kit as a design system

`crisol-ui-kit` is the reusable layer under every Crisol surface. It can be used on its
own by any egui application.

## Layers

- `foundation`: nine palettes, density and radius tokens, fonts, localization, and the
  Material/Lucide icon caches.
- `components`: Button, TextField, Select, Checkbox, Switch, Badge, Card, Label,
  Separator, SegmentedControl, Stepper, Tabs, Menu, Dialog, Toast, Banner, Popover,
  StatusBar, and DataGrid.
- `widgets`: the function API that the shadcn-style builders compose.
- `SettingsSchema`: forms generated from a JSON Schema.

## Rules

- Components never own application state; they return the change in the same frame.
- No literal radii or font sizes: use `style::get(ctx)` tokens.
- Colors come from `theme::current(ctx)`; high contrast is
  `Theme::dark().high_contrast()`.
- Every interactive control reports a role and label to AccessKit.
- The kit knows no plot, viewer, command, or app types.

## Example

```rust
use crisol_ui_kit::components::{Button, ButtonVariant, Component};
use crisol_ui_kit::egui;

# let ctx = egui::Context::default();
# let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
if Button::new("Save").variant(ButtonVariant::Primary).show(ui).clicked() {
    // The caller owns the state.
}
# });
# output.textures_delta.clear();
```
