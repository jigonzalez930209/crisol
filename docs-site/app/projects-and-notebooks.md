---
title: Projects, notebooks, and journal export
description: Save a whole study as one project file, keep query and plot notebooks, and export the command journal as a runnable script.
---

# Projects, notebooks, and journal export

`crisol-core` owns three versioned documents that survive a window: a **project** (datasets,
views, scripts, settings, and the workspace), a **notebook** (text, query, plot, and code
cells), and the **command journal** (the append-only record behind replay and macros).

The file types are plain JSON with a `version` field. A newer file is rejected rather than
guessed, and the writers use the same atomic-write path as the workspace.

## Project file

<!-- run -->
```rust
use crisol_core::state::Project;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = Project::new("synthesis study");
    project.dataset("traces", "data/traces.csv", "csv");
    project.view(
        "signal",
        "plot",
        serde_json::json!({"x": "time", "y": "voltage"}),
    );
    project.script("baseline", "from crisol import Workbench");
    project.settings.insert("theme".to_owned(), "github-dark".to_owned());

    let path = std::env::temp_dir().join(format!("crisol-project-{}.json", std::process::id()));
    project.save(&path)?;
    let restored = Project::load(&path)?;
    let _ = std::fs::remove_file(&path);

    assert_eq!(restored.name, "synthesis study");
    assert_eq!(restored.datasets[0].format, "csv");
    assert_eq!(restored.views[0].kind, "plot");
    assert_eq!(restored.scripts[0].name, "baseline");
    println!("project round-trip ok");
    Ok(())
}
```

| Field | Meaning |
|---|---|
| `datasets` | Name, source path/URL, and connector hint (`csv`, `parquet`, `netcdf`, …) |
| `views` | Name, kind, and an application-owned JSON payload |
| `scripts` | Inline source or a path |
| `settings` | Free-form string settings |
| `workspace` | Optional `Workspace` with open documents and panel geometry |

`Project::save` and `Project::load` need the `threads` feature; without it the same value
still serializes with `serde_json`. Use `Project::VERSION` when you add a migration.

## Notebook

<!-- run -->
```rust
use crisol_core::state::{Notebook, NotebookCell};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut notebook = Notebook::new("instrument run");
    notebook.push(NotebookCell::Text { source: "# Baseline".to_owned() });
    notebook.push(NotebookCell::Query {
        dataset: "traces".to_owned(),
        query: "voltage > 0.3".to_owned(),
    });
    notebook.push(NotebookCell::Plot {
        spec: serde_json::json!({"version": 1, "title": "Signal"}),
    });
    notebook.push(NotebookCell::Code {
        language: "python".to_owned(),
        source: "print('baseline')".to_owned(),
    });

    let path = std::env::temp_dir().join(format!("crisol-notebook-{}.json", std::process::id()));
    notebook.save(&path)?;
    let restored = Notebook::load(&path)?;
    let _ = std::fs::remove_file(&path);
    assert_eq!(restored.cells.len(), 4);
    println!("notebook round-trip ok");
    Ok(())
}
```

The JSON is tagged by `kind` (`text`, `query`, `plot`, `code`). A plot cell stores the
same versioned `PlotSpec` JSON the desktop plot and `crisol-plot-render` use, so a notebook
can render without a window.

## Journal export

The command journal records each command, its JSON arguments, a timestamp, and an
optional label. Export it as a Python or Rust replay script:

<!-- run -->
```rust
use crisol_core::state::CommandJournal;

fn main() {
    let mut journal = CommandJournal::new();
    journal.append("file.open");
    journal.append_with(
        "plot.export",
        serde_json::json!({"path": "report.svg", "format": "svg"}),
        "Export report",
    );

    let python = journal.export_python();
    assert!(python.contains("run(\"file.open\")"));
    assert!(python.contains("plot.export"));

    let rust = journal.export_rust();
    assert!(rust.contains("\"file.open\""));
    assert!(rust.contains("\"plot.export\""));

    println!("journal export ok: {} entries", journal.len());
}
```

`CommandJournal::save`/`load` use the same versioned JSON envelope. `MacroLibrary` records
a slice of a journal as a named macro and registers it in a `CommandRegistry`, which is how
a recording becomes a repeatable command.

## Practical checks

```bash
cargo test -p crisol-core state::project
cargo test -p crisol-core state::notebook
cargo test -p crisol-core state::journal
```

The examples above are extracted and executed by `npm run check-examples`; the same path
runs in `cargo xtask check`.
