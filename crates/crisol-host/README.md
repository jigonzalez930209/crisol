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
// `run` needs the `ui` feature; the defaults are headless.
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

The default features are empty: the spec, patches, events, datasets, and protocol are
headless and do not link egui.

- `ui`: the egui view, the eframe runner, `Host::show`/`frame`, and native custom
  widgets.
- `plot` and `data`: the plot and data-grid widgets; both imply `ui`.
- `full`: `ui`, `plot`, and `data` together.

A desktop application opts in:

```toml
crisol-host = { version = "1.2.0", features = ["full"] }
```

```bash
# Headless: --schema and --stdio work with the default features.
cargo install crisol-host
crisol --schema

# Desktop window and spec renderer:
cargo install crisol-host --features full
crisol --spec app.json
```

A headless service uses the defaults:

```toml
crisol-host = { version = "1.2.0" }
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
