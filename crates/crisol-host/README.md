# crisol-host

A declarative host for crisol. An application is a versioned JSON `HostSpec`:
window, theme, commands, menus, explorer, editor groups, panels, status bar, and a widget
tree. The host renders it with the crisol components, applies JSON-pointer
patches, and emits events.

```rust
use crisol_host::{Host, HostSpec};

let mut host = Host::new(HostSpec::default())?;
host.apply(&crisol_host::Patch::Set {
    path: "/widgets/0/text".to_owned(),
    value: serde_json::json!("Hello"),
})?;
host.run()?;
```

- `HostSpec::schema()` generates the JSON Schema.
- `Host::apply`, `Host::poll_events`, and `Host::run`.
- `protocol` has the versioned messages and a four-byte length-prefixed frame for
  stdio, sockets, and WebSocket binary messages.
- The `crisol` binary runs a spec, speaks the protocol with `--stdio`, prints the
  schema with `--schema`, and hot-reloads the spec file.
- `custom::CustomWidget` is the native Rust escape hatch.
- `conformance/basic.json` is the language-neutral fixture used by the host tests.

## Features

- `ui` (default): the egui view, the eframe runner, `Host::show`/`frame`, and native
  custom widgets.
- `plot` and `data` (default): the plot and data-grid widgets; both imply `ui`.

A headless service uses the spec, patches, events, datasets, and protocol without
linking egui:

```toml
crisol-host = { version = "1.1.0", default-features = false }
```

```rust
use crisol_host::{Host, HostSpec};

let mut host = Host::new(HostSpec::default())?;
host.apply(&crisol_host::Patch::Set {
    path: "/widgets/0/text".to_owned(),
    value: serde_json::json!("Headless"),
})?;
let events = host.poll_events();
```

The crate is published separately from `crisol`; the host depends on the root
crate by version only when the `ui` feature is enabled.
