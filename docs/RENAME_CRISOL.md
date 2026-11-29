# Rename: `egui-workbench` → `crisol`

> **Historical snapshot.** This document records a past audit or release plan. It is kept
> for traceability; the current state is `crisol 1.13.0` and `crisol-core 1.3.0`, and the
> current guides live in `docs-site/`.


> **Status:** carried out on 2026-11-27. The import created 674 commits; source files go
> one per commit and assets were grouped by folder (3,641 SVG in 3 groups).
> **Rule:** the old repository is not archived until the new one builds, passes the suite,
> and is published on GitHub.

## 1. Decision

- **New brand:** Crisol.
- **New repository:** `$HOME/github/crisol`, public at `https://github.com/jigonzalez930209/crisol`.
- **Old repository:** `https://github.com/jigonzalez930209/egui-workbench`, kept as a read-only historical archive.
- **Version:** `egui-workbench` is frozen at `1.3.0`; Crisol starts at `0.1.3`.
- **The old "2.0" is Crisol 1.0.** There is no Crisol 2.0 in this plan.
- **Chemistry:** frozen. It is not touched in the rename; it stays as plugins.
- **Publishing:** disabled until the tokens are loaded. This rename publishes nothing.

### Why we are moving

1. The `egui-workbench` brand ties the product to one dependency and to one stage of the project.
2. The core must be egui-free and stable; the old repository mixes egui into the public API.
3. The 1.x line stays at `1.3.0`; Crisol needs new numbering, starting at `0.1.3`.
4. The new repository starts with a clean history and an explicit commit policy: **one file per commit**.
5. The `crisol` name is available on crates.io and npm; `egui-workbench` no longer represents the real scope.

## 2. Scope

### In

- Copy the whole current tree, except `.git/`, `target/`, and local artifacts.
- Rename packages, crates, binaries, modules, environment variables, configuration paths, URLs, and brand text.
- Reorganize the `crates/egui-workbench-*` directories into `crates/crisol-*`.
- Create the public repository and push `main`.
- Archive the old repository with a notice explaining the move.

### Out

- Changing behavior, API, or data format.
- Extracting `crisol-core` yet (that is the core roadmap).
- Publishing to crates.io, PyPI, or npm.
- Touching chemistry beyond the mechanical rename of its crates.
- Rewriting the old repository's history.

## 3. Preflight

Run in the old repository, with a clean tree:

```bash
cd "$HOME/github/egui-workbench"
git status --porcelain          # must be empty
git rev-parse HEAD              # save this SHA: SOURCE_SHA
cargo xtask check               # mandatory baseline
```

Save the baseline:

```bash
SOURCE_SHA="$(git rev-parse HEAD)"
mkdir -p "$HOME/github/crisol-baseline"
git bundle create "$HOME/github/crisol-baseline/egui-workbench.bundle" --all
git ls-files > "$HOME/github/crisol-baseline/manifest.txt"
cargo metadata --no-deps --format-version 1 > "$HOME/github/crisol-baseline/metadata.json"
```

Record in `crisol-baseline/README.md`:

- number of tests and snapshots;
- `cargo tree` output per crate;
- release binary size;
- `cargo xtask check` result;
- date and SHA.

Create a local tag in the old repository, without pushing yet:

```bash
git tag -a pre-crisol -m "Last egui-workbench commit before the Crisol rename"
```

**Freeze the old repository:** from this point on no new work goes in. Everything goes to the new repository.

## 4. Target structure

```text
$HOME/github/crisol/
├── Cargo.toml                 # package crisol + workspace
├── Cargo.lock                 # regenerated, not copied
├── src/                       # UI crate (stays at the root)
├── assets/
├── locales/
├── benches/
├── tests/
├── examples/
├── xtask/
├── crates/
│   ├── crisol-core/           # created in phase 1 of the roadmap
│   ├── crisol-host/
│   ├── crisol-remote/
│   ├── crisol-agent/
│   ├── crisol-extensions/
│   ├── crisol-c/
│   ├── crisol-python/
│   ├── crisol-wasm/
│   ├── crisol-chem-core/
│   ├── crisol-chem2d/
│   ├── crisol-mol3d/
│   └── crisol-platform-probe/
├── docs/
├── docs-site/
├── clients/
├── web/
├── fuzz/
├── skills/crisol/
├── templates/app/
├── .claude-plugin/
└── .github/
```

The root crate stays at the root so the rename is not mixed with a workspace reorganization. `crisol-core` is added later as a sibling in `crates/`.

## 5. Name map

### Packages

| Before | After |
|---|---|
| `egui-workbench` | `crisol` |
| `egui-workbench-host` | `crisol-host` |
| `egui-workbench-remote` | `crisol-remote` |
| `egui-workbench-agent` | `crisol-agent` |
| `egui-workbench-extensions` | `crisol-extensions` |
| `egui-workbench-c` | `crisol-c` |
| `egui-workbench-python` | `crisol-python` |
| `egui-workbench-wasm` | `crisol-wasm` |
| `egui-workbench-chem-core` | `crisol-chem-core` |
| `egui-workbench-chem2d` | `crisol-chem2d` |
| `egui-workbench-mol3d` | `crisol-mol3d` |
| `egui-workbench-platform-probe` | `crisol-platform-probe` |
| `egui-workbench-core` | `crisol-core` (new, phase 1) |

### Rust identifiers

| Before | After |
|---|---|
| `egui_workbench` | `crisol` |
| `egui_workbench_host` | `crisol_host` |
| `egui_workbench_remote` | `crisol_remote` |
| `egui_workbench_agent` | `crisol_agent` |
| `egui_workbench_extensions` | `crisol_extensions` |
| `egui_workbench_c` | `crisol_c` |
| `egui_workbench_python` | `crisol_python` |
| `egui_workbench_wasm` | `crisol_wasm` |
| `egui_workbench_chem_core` | `crisol_chem_core` |
| `egui_workbench_chem2d` | `crisol_chem2d` |
| `egui_workbench_mol3d` | `crisol_mol3d` |
| `egui_workbench_platform_probe` | `crisol_platform_probe` |

### Binaries, bindings, and brand

| Before | After |
|---|---|
| `egui-workbench` (bin) | `crisol` |
| `egui-workbench-mcp` | `crisol-mcp` |
| `egui-workbench-remote` (bin) | `crisol-remote` |
| `egui_workbench.h` | `crisol.h` |
| `libegui_workbench_c` | `libcrisol_c` |
| `egui_workbench` (Python module) | `crisol` |
| `egui-workbench` (PyPI) | `crisol-workbench` |
| `egui-workbench` (npm) | `crisol` |
| `egui-workbench` (skill/plugin) | `crisol` |

### Environment and paths

| Before | After |
|---|---|
| `EGUI_WORKBENCH_CONFIRM` | `CRISOL_CONFIRM` |
| `EGUI_WORKBENCH_SIDECAR` | `CRISOL_SIDECAR` |
| `~/.config/egui-workbench` | `~/.config/crisol` |
| `~/.local/share/egui-workbench` | `~/.local/share/crisol` |
| `~/.cache/egui-workbench` | `~/.cache/crisol` |

Add a one-time migration: if the old directory exists and the new one does not, copy it; accept the old variables as a fallback for one release and warn in the log.

### URLs

| Before | After |
|---|---|
| `github.com/jigonzalez930209/egui-workbench` | `github.com/jigonzalez930209/crisol` |
| `jigonzalez930209.github.io/egui-workbench/` | `jigonzalez930209.github.io/crisol/` |
| `docs.rs/egui-workbench` | `docs.rs/crisol` |
| `crates.io/crates/egui-workbench` | `crates.io/crates/crisol` |

### What is NOT renamed

- The `egui`, `eframe`, `egui-wgpu`, and `egui_kittest` dependencies and their `egui::` paths.
- The historical content of `CHANGELOG.md` and of old release notes.
- The old repository's name inside `ARCHIVED.md` and the archive notice.
- `LICENSE-APACHE` and `LICENSE-MIT` (only check the year if needed).
- Third-party names: Material Icon Theme, Lucide, egui, etc.

## 6. Commit policy

**One commit = one file**, with one approved exception: assets (SVG, PNG, fonts,
binaries) are grouped by folder. In the actual run there were 662 source files, one per
commit, plus 12 asset groups; 3,641 SVG ended up in 3 icon commits.

- Never `git add -A`, `git add .`, or `git commit -a`.
- Before each commit: `git diff --cached --name-only` must show exactly one path.
- Format:

```text
import(<scope>): add <new-path> from egui-workbench@<sha>

Old path: <old-path>
Source: https://github.com/jigonzalez930209/egui-workbench/blob/<sha>/<old-path>
```

or, for a manual edit:

```text
rename(<scope>): apply Crisol naming to <path>
```

Scopes: `core`, `ui`, `host`, `remote`, `agent`, `extensions`, `bindings`, `chem`, `docs`, `ci`, `xtask`, `workspace`.

Mandatory helper:

```bash
commit_file() {
  local file="$1" message="$2"
  if git rev-parse --verify HEAD >/dev/null 2>&1; then
    git reset -q
  fi
  git add -f -- "$file"
  local staged
  staged="$(git diff --cached --name-only | wc -l | tr -d ' ')"
  if [ "$staged" -ne 1 ]; then
    echo "ERROR: expected 1 staged file for $file, got $staged" >&2
    exit 1
  fi
  git commit -m "$message"
}
```

Notes:

- The intermediate history **does not have to build**: it is an import history. Verification is done per crate and at the end.
- `Cargo.lock` is regenerated and committed on its own, at the end.
- If a file needs two logical changes, they go in the same commit because it is still one file; two files are never mixed.
- No `--amend` after a push and no `force-push` to `main`.

## 7. Execution order

### Step 1 — Create the local repository

```bash
export GH_USER="jigonzalez930209"
export SRC="$HOME/github/egui-workbench"
export DST="$HOME/github/crisol"
export SOURCE_SHA="$(git -C "$SRC" rev-parse HEAD)"

mkdir -p "$DST"
cd "$DST"
git init -b main
```

### Step 2 — First commit: `.gitignore`

With `commit_file` defined (section 6), the new repository needs to ignore `target/` and
build artifacts before any build. Copy `.gitignore` from the old repository, apply the
rename of the Python/wasm paths, and commit it on its own:

```bash
cp "$SRC/.gitignore" "$DST/.gitignore"
perl -0pi -e '
  s/crates\/egui-workbench-python/crates\/crisol-python/g;
  s/crates\/egui-workbench-wasm/crates\/crisol-wasm/g;
' "$DST/.gitignore"
commit_file ".gitignore" "build(repo): add Crisol .gitignore"
```

The other governance files (README, CHANGELOG, licenses, toolchain, etc.) are imported in
step 3 and edited in step 5. The script skips any file that is already tracked, so
`.gitignore` is not duplicated.

### Step 3 — Import the tree

Use the script in section 8. It imports the tracked files of the old repository, applies the mechanical rename, and commits them one by one.

Before running it, commit `docs/RENAME_CRISOL.md` and `ROADMAP_CORE.md` in the old repository (one file per commit) so that `git ls-files` sees them. If you prefer not to touch them there, copy them by hand into the new repository before the first push.

Exclusions:

- `Cargo.lock` (regenerated).
- `.git/`, `target/`, `docs-site/node_modules/`, build artifacts.
- `docs/RENAME_CRISOL.md` and `ROADMAP_CORE.md` are imported without rewriting (they are the instructions).
- `README.md`, `CHANGELOG.md`, `ROADMAP.md`, `VERSIONING.md`, `WORKBENCH.md` are imported without rewriting and edited by hand afterwards.

### Step 4 — Regenerate the lockfile

```bash
cd "$DST"
cargo generate-lockfile
commit_file "Cargo.lock" "build(workspace): regenerate Cargo.lock for Crisol"
```

### Step 5 — Manual edits, one file per commit

| File | What to change |
|---|---|
| `Cargo.toml` | `name`, `description`, `repository`, `homepage`, `documentation`, `keywords`, `categories`. |
| `README.md` | Hero, badges, install, links, "Origin" section. |
| `CHANGELOG.md` | `## [0.1.3]` with "Rename to Crisol"; old history below. |
| `ROADMAP.md` | Link `ROADMAP_CORE.md`; say that the old 2.0 is Crisol 1.0. |
| `VERSIONING.md` | Core and UI with independent versions; egui policy for the UI only. |
| `WORKBENCH.md` | Title and crate references; it is still the shell spec. |
| `docs-site/.vitepress/config.*` | `title`, `base: "/crisol/"`, nav, and links. |
| `docs-site/package.json` | `name`, `repository`. |
| `.github/workflows/*.yml` | Crate names, tag, URLs; **disable publish** until the tokens exist. Do not keep the single-version check: split into `release-core.yml` and `release-ui.yml` (see `ROADMAP_CORE.md`). |
| `.github/ISSUE_TEMPLATE/*` | Repository and links. |
| `templates/app/Cargo.toml` | `crisol = "0.1.3"`. |
| `xtask/src/main.rs` | Template variable `workbench_path` → `crisol_path`; default version `0.1.3`. |
| `skills/crisol/SKILL.md` | `name: crisol`, `metadata.crate: crisol`, `metadata.version: 0.1.3`, URLs, and examples. |
| `.claude-plugin/plugin.json` | `name`, `version: 0.1.3`, `description`, `homepage`, `repository`. |
| `.claude-plugin/marketplace.json` | Name, version, and description. |
| `crates/crisol-python/pyproject.toml` | `name = "crisol-workbench"`, `version = "0.1.3"`, `module-name = "crisol._native"`, URLs. |
| `crates/crisol-python/python/crisol/*` | Imports and internal names. |
| `crates/crisol-wasm/package.json` | `name = "crisol"`, `version: 0.1.3`, description, repository. |
| `crates/crisol-c/include/crisol.h` | Guards, `crisol_` prefix, ABI version. |
| `crates/crisol-c/src/*` | `wb_*` → `crisol_*` symbols (manual decision). |
| `clients/go/*` | `CRISOL_SIDECAR`, URLs, and names. |
| `web/*` | Title, package name, links. |
| `docs/*.md` | References, examples, links. |

Each row is committed separately. If a row includes several files, it is split into several commits.

### Step 6 — Verification

```bash
cd "$DST"
HISTORICAL=(
  ':!docs/RENAME_CRISOL.md'
  ':!ROADMAP_CORE.md'
  ':!CHANGELOG.md'
  ':!ROADMAP.md'
  ':!README.md'
  ':!docs/FIX_PLAN.md'
  ':!docs/MIGRATION_0.4.md'
  ':!docs/MIGRATION_0.5.md'
  ':!docs-site/reference/changelog.md'
  ':!docs-site/reference/migration-0.4.md'
  ':!docs-site/reference/migration.md'
  ':!docs-site/reference/roadmap.md'
)
git grep -n -E 'egui-workbench|egui_workbench|EGUI_WORKBENCH|EguiWorkbench' -- . "${HISTORICAL[@]}"
```

Historical references are only allowed in those files. The migration docs and the changelog keep the old names on purpose; if desired, a "historical names" banner is added to them.

Then the full suite:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --lib
cargo xtask check
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo check --workspace --all-features
cargo check -p crisol --no-default-features
cargo deny check
```

And the smoke test:

```bash
cargo run -p crisol-host --bin crisol
```

The window must say **Crisol**, not `egui-workbench`.

### Step 7 — Create the public repository

```bash
gh auth status
gh repo create "$GH_USER/crisol" \
  --public \
  --source=. \
  --remote=origin \
  --description "Crisol: an egui-free core and desktop workbench for scientific applications."
git push -u origin main
```

Configure on GitHub:

- Topics: `rust`, `egui`, `gui`, `desktop`, `scientific-computing`, `workbench`, `data`.
- Pages: source GitHub Actions; `DOCS_BASE=/crisol/`.
- Actions: leave `release.yml` on `workflow_dispatch` until the tokens exist.
- Issues: enabled. Discussions: optional.
- Social preview: Crisol logo (optional).

### Step 8 — Archive the old repository

In the old repository, before archiving:

1. Create `ARCHIVED.md` (content below) and commit it on its own.
2. Add the banner at the top of `README.md` and commit it on its own.
3. Push both commits.
4. Archive:

```bash
gh repo archive "$GH_USER/egui-workbench" --yes
```

Content of `ARCHIVED.md`:

```markdown
# Archived: egui-workbench

This repository is the original home of the project. It is archived and read-only.

Development continues at **Crisol**:
https://github.com/jigonzalez930209/crisol

The last release here is **v1.3.0**.

## Why we moved

- The project outgrew the `egui-workbench` name and now targets a broader
  scientific workbench, with an egui-free core and a separate UI layer.
- The 1.x line couples its public API to egui. Crisol starts a new line at
  `0.1.3` so the core can reach a real 1.0 without egui breaking it.
- The new repository starts with a clean history and a one-file-per-commit
  import policy.
- `crisol` is available as a crate and npm package, which makes publishing and
  discovery coherent with the new architecture.

The old history, releases, and issues remain here for reference.
```

Banner for the old `README.md`:

```markdown
> **Archived.** This is the original `egui-workbench` repository. Development
> continues at [Crisol](https://github.com/jigonzalez930209/crisol). The last
> release here is v1.3.0. See [ARCHIVED.md](ARCHIVED.md) for why we moved.
```

### Step 9 — Link the origin from the new repository

In Crisol's `README.md`, add a section:

```markdown
## Origin

Crisol began as [`egui-workbench`](https://github.com/jigonzalez930209/egui-workbench),
now archived. The old repository keeps the 1.x history and releases; Crisol starts
a new line at 0.1.3 with an egui-free core.
```

## 8. Import script

> **Warning:** this is the base for source files. The actual run grouped assets by
> folder; review each file's diff before committing. The script must not run on a
> repository with uncommitted changes.

<details>
<summary>Base import script, one file per commit</summary>

```bash
#!/usr/bin/env bash
set -euo pipefail

SRC="${SRC:-$HOME/github/egui-workbench}"
DST="${DST:-$HOME/github/crisol}"
GH_USER="${GH_USER:-jigonzalez930209}"
SOURCE_SHA="$(git -C "$SRC" rev-parse HEAD)"
OLD_REPO="https://github.com/$GH_USER/egui-workbench"

mkdir -p "$DST"
cd "$DST"
git init -b main

commit_file() {
  local file="$1" message="$2"
  if git rev-parse --verify HEAD >/dev/null 2>&1; then
    git reset -q
  fi
  git add -f -- "$file"
  local staged
  staged="$(git diff --cached --name-only | wc -l | tr -d ' ')"
  if [ "$staged" -ne 1 ]; then
    echo "ERROR: expected 1 staged file for $file, got $staged" >&2
    exit 1
  fi
  git commit -m "$message"
}

scope() {
  case "$1" in
    crates/crisol-core/*) echo core ;;
    crates/crisol-host/*) echo host ;;
    crates/crisol-remote/*) echo remote ;;
    crates/crisol-agent/*) echo agent ;;
    crates/crisol-extensions/*) echo extensions ;;
    crates/crisol-c/*|crates/crisol-python/*|crates/crisol-wasm/*) echo bindings ;;
    crates/crisol-chem-*|crates/crisol-chem2d/*|crates/crisol-mol3d/*) echo chem ;;
    src/*|assets/*|locales/*) echo ui ;;
    docs/*|*.md) echo docs ;;
    .github/*|.githooks/*) echo ci ;;
    xtask/*) echo xtask ;;
    *) echo workspace ;;
  esac
}

new_path() {
  local p="$1"
  p="${p//crates\/egui-workbench-python\/python\/egui_workbench/crates\/crisol-python\/python\/crisol}"
  p="${p//crates\/egui-workbench-/crates\/crisol-}"
  p="${p//skills\/egui-workbench/skills\/crisol}"
  p="${p//egui-workbench-mcp.rs/crisol-mcp.rs}"
  p="${p//egui-workbench-remote.rs/crisol-remote.rs}"
  p="${p//egui-workbench.rs/crisol.rs}"
  p="${p//egui_workbench.h/crisol.h}"
  printf '%s\n' "$p"
}

is_text() {
  file --brief --mime "$1" | grep -qE '^text/|charset=(us-ascii|utf-8)' \
    || case "${1##*.}" in
         svg|md|rs|toml|json|yml|yaml|sh|py|pyi|ts|js|mjs|html|css|ftl|c|h|go|vue|mod) return 0 ;;
         *) return 1 ;;
       esac
}

rewrite() {
  perl -0pi -e '
    s/egui-workbench-chem-core/crisol-chem-core/g;
    s/egui-workbench-chem2d/crisol-chem2d/g;
    s/egui-workbench-mol3d/crisol-mol3d/g;
    s/egui-workbench-platform-probe/crisol-platform-probe/g;
    s/egui-workbench-extensions/crisol-extensions/g;
    s/egui-workbench-python/crisol-python/g;
    s/egui-workbench-remote/crisol-remote/g;
    s/egui-workbench-agent/crisol-agent/g;
    s/egui-workbench-host/crisol-host/g;
    s/egui-workbench-wasm/crisol-wasm/g;
    s/egui-workbench-c/crisol-c/g;
    s/egui-workbench/crisol/g;
    s/egui_workbench_chem_core/crisol_chem_core/g;
    s/egui_workbench_chem2d/crisol_chem2d/g;
    s/egui_workbench_mol3d/crisol_mol3d/g;
    s/egui_workbench_platform_probe/crisol_platform_probe/g;
    s/egui_workbench_extensions/crisol_extensions/g;
    s/egui_workbench_python/crisol_python/g;
    s/egui_workbench_remote/crisol_remote/g;
    s/egui_workbench_agent/crisol_agent/g;
    s/egui_workbench_host/crisol_host/g;
    s/egui_workbench_wasm/crisol_wasm/g;
    s/egui_workbench_c/crisol_c/g;
    s/egui_workbench/crisol/g;
    s/EGUI_WORKBENCH/CRISOL/g;
    s/EguiWorkbench/Crisol/g;
  ' "$1"
}

skip_rewrite() {
  case "$1" in
    docs/RENAME_CRISOL.md|ROADMAP_CORE.md|CHANGELOG.md|README.md|ROADMAP.md|VERSIONING.md|WORKBENCH.md|docs/FIX_PLAN.md|docs/MIGRATION_0.4.md|docs/MIGRATION_0.5.md|docs-site/reference/changelog.md|docs-site/reference/migration-0.4.md|docs-site/reference/migration.md|docs-site/reference/roadmap.md)
      return 0 ;;
    *) return 1 ;;
  esac
}

git -C "$SRC" ls-files -z | while IFS= read -r -d '' old; do
  [ "$old" = "Cargo.lock" ] && continue
  new="$(new_path "$old")"
  if git ls-files --error-unmatch "$new" >/dev/null 2>&1; then
    continue
  fi
  mkdir -p "$(dirname "$new")"
  cp -p "$SRC/$old" "$new"
  if ! skip_rewrite "$old" && is_text "$new"; then
    rewrite "$new"
  fi
  commit_file "$new" "import($(scope "$new")): add $new from egui-workbench@$SOURCE_SHA

Old path: $old
Source: $OLD_REPO/blob/$SOURCE_SHA/$old"
done
```

</details>

## 9. Compatibility and migration

### Rust

- There is no compatibility promise with `egui-workbench` 1.x. Crisol 0.1.3 is a new line.
- Crate names change; users update `Cargo.toml` and their `use` statements.
- Keep `egui-workbench` 1.3.0 published and frozen; do not yank it.

### Configuration and data

- Copy `~/.config/egui-workbench` to `~/.config/crisol` on first launch.
- Accept `EGUI_WORKBENCH_*` as a fallback for one release; emit a warning.
- Workspace/session files that store the app name must accept the old value on read and write the new one.
- If the protocol or the spec include the name in a magic string, accept both during the transition; otherwise, do not change the version.

### Bindings

- **C:** rename the header, the library, and the `wb_*` → `crisol_*` symbols; bump the ABI version. It is an accepted break in 0.1.3.
- **Python:** module `crisol`; PyPI distribution `crisol-workbench` (`crisol` is taken). Do not publish yet.
- **npm:** package `crisol` (available). Adjust wasm-pack's `out-name` and the types.
- **MCP:** server `crisol`; keep tool name aliases only if an old client needs them.

## 10. Publishing and tokens

This rename **does not publish**. The publish jobs stay disabled until the secrets exist.

When the time comes:

```bash
# Local, never in the repository
cargo login
# or
export CARGO_REGISTRY_TOKEN="..."

# GitHub
gh secret set CARGO_REGISTRY_TOKEN
gh secret set PYPI_API_TOKEN
gh secret set NPM_TOKEN
```

Rules:

- Do not commit `~/.cargo/credentials.toml` or tokens.
- `cargo publish --dry-run` before every real publication.
- Order: `crisol-core` first; then `crisol-host`, `crisol-remote`, `crisol-agent`, `crisol-extensions`; finally `crisol` and the bindings.
- Wait until the crates.io index sees the version before publishing dependents.
- Separate tags per crate: `crisol-core-v0.1.3`, `crisol-v0.1.3`, etc.

## 11. Final verification

- [ ] `git status` clean in the new repository.
- [ ] `git log --oneline` shows one file per commit, with assets grouped by folder.
- [ ] `git grep` of the old names only in historical files.
- [ ] `cargo metadata` lists only `crisol*` packages.
- [ ] `cargo xtask check` green.
- [ ] `cargo doc` without warnings.
- [ ] `cargo check --workspace --all-features` green.
- [ ] `cargo check -p crisol --no-default-features` green.
- [ ] `cargo deny check` green.
- [ ] `cargo xtask style-lint` green.
- [ ] `python3 docs-site/scripts/build-skill.py --check` green.
- [ ] `cd docs-site && npm ci && npm run build` green with `base: "/crisol/"`.
- [ ] `cd crates/crisol-wasm && npm run build && npm run types:check` green.
- [ ] `cargo build -p crisol-c --release` green and the header is named `crisol.h`.
- [ ] The `crisol` binary opens and shows "Crisol".
- [ ] The `cargo xtask new` template builds against `crisol`.
- [ ] The docs-site builds with `base: "/crisol/"`.
- [ ] The old repository has `ARCHIVED.md` and the banner, and is archived.
- [ ] The new `README.md` links to the old repository as its origin.
- [ ] Nothing was published to crates.io/PyPI/npm.

## 12. Rollback

- The old repository is not touched until step 8; if something fails before that, work continues there.
- Keep the `crisol-baseline` bundle; it allows restoring the exact state.
- If the new repository ends up broken, it is deleted and recreated; nothing is force-pushed to the old one.
- If renaming a crate breaks the suite, that file is reverted with `git revert <commit>` (one file) and investigated again.

## 13. Definition of done

1. `$HOME/github/crisol` exists, builds, and passes `cargo xtask check`.
2. The public `jigonzalez930209/crisol` repository is created with `main` pushed.
3. The new repository's history is one file per commit, with assets grouped by folder.
4. The old repository is archived, with a notice and a link to the new one.
5. There are no references to `egui-workbench` outside the allowed historical files.
6. Publishing remains disabled and documented.
7. `ROADMAP_CORE.md` is the active guide for extracting and publishing `crisol-core`.
