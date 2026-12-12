# End-to-end tests

These drive the built programs the way a user or a client would: real windows on a
virtual X display, real key presses, the servers over their own protocols.

```bash
e2e/run.sh                               # everything
CRISOL_E2E_OUT=/tmp/screens e2e/run.sh   # keep the screenshots
```

Requirements: Linux, `Xvfb`, a software OpenGL driver (Mesa), and Python 3.

Screen checks compare two routes to the same state, pixel for pixel: a window that was
changed while open against one started that way. No reference images are stored, so
the results do not depend on the machine's fonts or GPU.

| File | What it covers |
| --- | --- |
| `test_keyboard.py` | clipboard chords (empty clipboard too), two-chord sequences, palette arrows, rebinding |
| `test_window.py` | spec hot reload, live datasets, window title, Arrow column layouts, dates |
| `test_processes.py` | `crisol-mcp` confirmation and patch guards, `crisol-remote` pings |
| `test_smiles.py` | SMILES output checked with RDKit |
| `test_viewer.py` | workbook cell positions |
