# Crisol promo films

[HyperFrames](https://hyperframes.heygen.com) projects for the Crisol launch videos. Every UI
shot is the real library, recorded from the WASM demos in this repository.

| Film | Project | Format | Length |
| --- | --- | --- | --- |
| LinkedIn cut | `.` (`index.html`) | 1080 x 1080 | ~83 s |
| A: "The whole workbench" (classic) | `films/classic` | 1920 x 1080 | ~84 s |
| B: "egui gives you widgets" (comparison) | `films/versus` | 1920 x 1080 | ~63 s |
| C: "One crate" (kinetic) | `films/kinetic` | 1920 x 1080 | ~40 s |

The storylines are in [`STORYLINES.md`](STORYLINES.md) and the look in [`SPEC.md`](SPEC.md).

## Rebuild

1. **Captures** (`assets/hq`, not committed): `capture/capture.sh`. It builds the web demo,
   serves it, and records each scene in headless Chrome on the GPU at 2560 x 1440 (CSS
   viewport 960 x 540, so the UI is drawn at 2.67x), with a scripted cursor
   (`capture/clips/*.mjs`), encoded with NVENC.
2. **Scenes**: `python3 tools/gen.py` writes every film's `index.html` and
   `compositions/` from `tools/films.py` (shot list, titles and camera framing).
3. **Check**: `tools/checkall.sh`.
4. **Render**: in a film's folder, `npx hyperframes render -q delivery --video-frame-format png`.

Every on-screen claim traces to the README.
