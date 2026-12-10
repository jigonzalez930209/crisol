GOAL:    a Rust/desktop developer on LinkedIn ends thinking "Crisol already has the whole workbench: UI, plots, circuits, chemistry, and I can extend it", and runs `cargo add crisol`.
OUTPUT:  HyperFrames, 1080 x 1080, 30 fps (LinkedIn feed, square)
TIME:    50 s x 30 = 1500 frames. No music source available (no HeyGen sign-in): bundled SFX only, music slot left open.
LOOK:    ground: light #eef2f8 (UI scenes), white #ffffff (chemistry), brand blue #4c8df6 (intro, plugins, end card).
         ink #0d1117; accent #4c8df6 rationed: one word per title, the hub, the end card.
         display Inter 900, 68 px, tracking -0.03em, max 2 lines; mono JetBrains Mono 30 px.
         medium: the real product, recorded from the live WASM demos (16 fps capture), the 9 real theme snapshots,
         and real crisol-chem2d SVG / crisol-mol3d renders. Window = 18 px radius, shadow 0 30px 60px rgba(13,17,23,.25).
OBJECTS: the Crisol window (title bar, explorer, tabs, status bar), the command palette, plot panels,
         the circuit schematic, a molecule, the logo's four squares (which become the end mark).
MOTION:  camera push/pull 0.5 s power3.inOut; enters 0.35 s power4.out; titles land then hold still;
         shot change every 2.4-3 s; theme flip every 4 frames.
SHOTS:   intro 0-4.5   real shell full-bleed pulls back into a window on blue; title "Apps de escritorio en Rust"
         ui 4.5-14     palette (push in) / components (punch) / 9 themes flip / 2,410 icons
         plots 14-25   live signal / legend animations / chart gallery / 3D surface -> helix
         viewer 25-28  workbook table punch
         circuits 28-33.5 catalog -> schematic, DSL line
         chem 33.5-39.5 caffeine bonds draw from SMILES; benzene orbits (mol3d)
         plugins 39.5-46 extension SDK code types; hub of adapters draws out from the mark
         end 46-50     four squares fly in = logo, wordmark wipes, `cargo add crisol`
BANNED:  dark void ground, glow/particles, gradients, glass cards, three cards in a row, title over a dimmed screenshot,
         docked logo, everything fading up, invented UI.
QA:      frame 0 shows the real UI; every title >= 28 px inside 80% safe box; each UI claim traces to README/docs.
