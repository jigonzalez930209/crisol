#!/usr/bin/env bash
# Build what the end-to-end tests drive, then run them on a virtual X display.
# Extra arguments go to pytest. Set CRISOL_E2E_OUT to keep the screenshots.
set -euo pipefail
cd "$(dirname "$0")/.."

command -v Xvfb >/dev/null || { echo "Xvfb is required (apt install xvfb)" >&2; exit 1; }
venv=${CRISOL_E2E_VENV:-target/e2e-venv}
[ -x "$venv/bin/python" ] || python3 -m venv "$venv"
# shellcheck disable=SC1091
. "$venv/bin/activate"
pip install --quiet -r e2e/requirements.txt

cargo build -p crisol-host --features ui --bins
cargo build -p crisol-agent -p crisol-remote --bins
cargo build -p crisol --features viewer --example viewer --example e2e_probe
cargo build -p crisol-chem2d --example smiles_echo --example studio
cargo build -p crisol-mol3d --example builder3d
(cd crates/crisol-python && maturin develop)

python -m pytest -p no:cacheprovider e2e "$@"
