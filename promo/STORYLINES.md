# Storylines — Crisol promo films (English, 1920 x 1080, 30 fps)

Every claim traces to the crisol README (1.16.6). All UI is the real library, recorded from the
WASM demos in headless Chrome on the GPU at 2560 x 1440 and encoded with NVENC.
The square LinkedIn cut (`index.html`) stays as the fourth deliverable, fixed.

## A — "The whole workbench" (classic)

- Device / form: the feature as the hook / one frame that rebuilds. The real workbench window is
  the home stage; the camera pushes into one pane per beat and pulls back to the window.
- First 2 s: the real shell fills the frame, the cursor opens the File menu, the menu drops.
  Title: "Desktop apps in Rust".
- Beats: hook (shell + menu) → reveal "Built on egui. Ready to ship." → proof: command palette,
  toasts, dialogs, 9 themes flip, 2,410 icons → payoff: live plot, 3D surface → data viewer,
  circuits → claim "One crate. The whole workbench." → end card `cargo add crisol`.
- Look: light ground #eef2f8, ink #0d1117, accent #4c8df6 on one word per title; Inter 900.
- Sound: bundled UI clicks on each cursor action, whooshes on camera pushes.
- Length: ~45 s.

## B — "egui gives you widgets" (disruptive, comparison)

- Device / form: life before and after / split screen to one. Never mocks egui: Crisol is built
  on egui, so the film says "keep egui, skip the plumbing".
- First 2 s: left half, a real bare egui window (default widgets, a button and a label); a list
  of what an app still needs types itself beside it: "menus · tabs · themes · toasts · plots ·
  icons · dialogs". Right half is empty.
- Beats: hook (the list grows) → tension: each item gets "you build it" → reveal: the right half
  fills with the Crisol workbench, "or add one crate" → proof: one item at a time crosses from the
  list into the real Crisol UI (menu, toasts, themes, plot, 3D, icons, viewer) → payoff: the split
  collapses into the Crisol window full frame → claim "Same egui. No plumbing." → end card.
- Look: egui side on its own default dark grey; Crisol side on #eef2f8; accent only on the
  crossing item. JetBrains Mono for the list.
- Sound: a typewriter tick per list item, a click per crossing.
- Length: ~40 s.

## C — "One crate" (disruptive, kinetic)

- Device / form: type carries the argument / cut on the beat. Giant words cut every half beat
  over full-bleed real UI; each word is a real feature name from the README.
- First 2 s: `cargo add crisol` typed in huge mono, Enter, the line explodes into the shell.
- Beats: hook (`cargo add`) → MENUS / TABS / PALETTE / TOASTS / DIALOGS (UI cuts) → THEMES x9 (flip
  every 4 frames) → 2,410 ICONS → PLOTS / 3D / LIVE → EXCEL CSV TSV → CIRCUITS → claim
  "Ship the app, not the shell." → end card.
- Look: brand blue #4c8df6 ground for type cards, real UI full-bleed between; Inter 900 at 220 px.
- Sound: hard hits on every cut.
- Length: ~30 s.

Recommendation: build all three (requested). A for the docs site, B for Reddit/r/rust and
LinkedIn, C for short social.
