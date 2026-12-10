"""The four Crisol films. Times are seconds into each HQ capture (see the recorder scripts)."""
import os
from gen import Film, ROOT, INK, BLUE, LIGHT

# (clip, media_start, duration, title lines, cams for square, cams for 16:9)
# cams: (t, focus_x_css, focus_y_css, visible_css_width, move_duration)
SHOTS = {
    "shell":   ("shell", 0.8, 6.0, ["A real <b>workbench shell</b>", "explorer, tabs, menus"],
                [(0, 240, 150, 480, 0)], [(0, 330, 150, 700, 0)]),
    "menus":   ("menus", 0.8, 10.2, ["Menus and", "<b>context menus</b>"],
                [(0, 130, 90, 420, 0), (6.6, 560, 180, 420, 0.6)], [(0, 300, 120, 640, 0), (6.6, 560, 180, 600, 0.6)]),
    "toasts":  ("toasts", 0.6, 7.0, ["Toasts: info, success,", "<b>warning and error</b>"],
                [(0, 200, 70, 480, 0), (0.9, 850, 420, 380, 0.6)], [(0, 250, 90, 620, 0), (0.9, 800, 400, 460, 0.6)]),
    "dialogs": ("dialogs", 3.0, 7.2, ["Dialogs, prompts", "and <b>progress</b>"],
                [(0, 480, 270, 520, 0)], [(0, 480, 260, 680, 0)]),
    "icons":   ("icons", 0.4, 4.5, ["<b>2,410 Lucide</b> icons", "in one texture cache"],
                [(0, 300, 200, 560, 0)], [(0, 380, 200, 760, 0)]),
    "live":    ("live", 1.0, 4.5, ["Charts with", "<b>live data</b>"],
                [(0, 400, 280, 720, 0)], [(0, 470, 280, 940, 0)]),
    "anim":    ("anim", 0.4, 5.5, ["<b>13 legend</b>", "hover animations"],
                [(0, 700, 330, 560, 0)], [(0, 600, 320, 820, 0)]),
    "surface": ("surface", 0.4, 5.0, ["<b>Plot3D</b> with an", "orbit camera"],
                [(0, 480, 300, 560, 0)], [(0, 480, 300, 760, 0)]),
    "select":  ("select", 0.4, 5.5, ["Drag to", "<b>select a range</b>"],
                [(0, 400, 290, 720, 0)], [(0, 470, 290, 940, 0)]),
    "viewer":  ("viewer", 0.5, 5.0, ["Excel, CSV and TSV", "in one <b>data viewer</b>"],
                [(0, 185, 110, 370, 0)], [(0, 200, 110, 440, 0)]),
    "circuit": ("circuit", 0.5, 5.5, ["Circuits from a", "<b>DSL</b>, editable"],
                [(0, 420, 260, 700, 0)], [(0, 460, 236, 900, 0)]),
}


# Motion map of each capture (tools/motion.sh): one char per 0.1 s, '#' = something moves.
MOTION = {}
_mp = os.path.join(os.path.dirname(__file__), "motion.txt")
if os.path.exists(_mp):
    for _l in open(_mp):
        if ": " in _l:
            _k, _v = _l.split(": ", 1)
            MOTION[_k] = _v.strip()

HOLD = 0.7      # seconds an animation's end state stays on screen before a cut
LEAD = 0.3      # seconds of stillness before the first animation of a shot


def _events(clip):
    m, ev, i = MOTION.get(clip, ""), [], 0
    while i < len(m):
        if m[i] == "#":
            j = i
            while j < len(m) and m[j] == "#":
                j += 1
            ev.append((i / 10, j / 10))
            i = j
        else:
            i += 1
    return ev


def fit(clip, ms, dur, max_extend=2.0):
    """Move a shot window so no animation is cut: never start or end mid-animation, and
    hold each animation's end state for HOLD seconds. Continuous clips are left alone."""
    ev = _events(clip)
    if not ev or (len(ev) == 1 and ev[0][1] - ev[0][0] > 5):
        return ms, dur
    for a, b in ev:                      # start: not inside an animation
        if a < ms < b + 0.1:
            ms = max(0.0, a - LEAD)
    end = ms + dur
    for a, b in ev:                      # end: after the hold of the last animation started
        if a < end and b + HOLD > end:
            if b + HOLD - end <= max_extend:
                end = b + HOLD
            else:                        # too long: cut before it starts instead
                end = a - 0.1
    return round(ms, 2), round(max(end - ms, 1.5), 2)


def shot(film, key, sid=None, lines=None, dur=None, box=None, square=None):
    clip, ms, d, ln, cs, cw = SHOTS[key]
    sq = film.W == film.H if square is None else square
    ms, d = fit(clip, ms, dur or d)
    film.shot(sid or f"s-{key}", clip, ln if lines is None else lines, d, cs if sq else cw, ms, box=box)


def tour(film, keys):
    for k in keys:
        if k == "themes":
            film.themes("themes")
        else:
            shot(film, k)


ORDER = ["shell", "menus", "toasts", "dialogs", "themes", "icons", "live", "anim", "surface", "select", "viewer", "circuit"]

# ---------------- the square LinkedIn cut (fixed) ----------------
sq = Film("square", 1080, 1080, ROOT)
sq.intro("intro", "Desktop apps in Rust", "built on egui")
tour(sq, ORDER)
sq.chem("next")
sq.hub("plugins")
sq.endcard("endcard")
sq.whoosh_cuts()
sq.write()

# ---------------- A: classic, 16:9 ----------------
A = Film("classic", 1920, 1080, os.path.join(ROOT, "films", "classic"))
A.intro("intro", "Desktop apps in Rust,", "built on egui")
tour(A, ORDER)
A.chem("next")
A.hub("plugins")
A.endcard("endcard", 4.5, claim="One crate. The whole workbench.")
A.whoosh_cuts()
A.write()

# ---------------- B: egui gives you widgets (comparison) ----------------
B = Film("versus", 1920, 1080, os.path.join(ROOT, "films", "versus"))
code = ('<span class="c">// egui: immediate-mode widgets</span>\n'
        '<span class="k">egui::CentralPanel</span>::default().show(ctx, |ui| {\n'
        '    ui.heading(<span class="s">"My app"</span>);\n'
        '    <span class="k">if</span> ui.button(<span class="s">"Save"</span>).clicked() { }\n'
        '    ui.add(egui::Slider::new(&amp;mut x, <span class="n">0.0</span>..=<span class="n">1.0</span>));\n'
        '});')
B.raw("hook", 6.0,
      B.title_css("tt") +
      " #code { position:absolute; left:96px; top:300px; width:1000px; padding:44px 48px; background:#0d1117; border-radius:22px; box-shadow:0 30px 60px rgba(13,17,23,.25);"
      " font-family:'JetBrains Mono', monospace; font-size:30px; line-height:50px; color:#e6edf3; white-space:pre; }"
      " #code .c{color:#8b949e} #code .k{color:#ff7b72} #code .s{color:#a5d6ff} #code .n{color:#79c0ff}"
      " #side { position:absolute; left:1180px; top:330px; width:640px; font-weight:900; font-size:64px; line-height:1.15; letter-spacing:-0.03em; color:#0d1117; }"
      " #side b { color:#2f6fdc; }",
      B.title_html("hook-t", ["egui gives you", "<b>great widgets.</b>"], 0, 6.0)
      + f'<div id="code" class="clip" data-start="0" data-duration="6.0" data-track-index="3">' + "".join(f'<div class="cl">{l or "&nbsp;"}</div>' for l in code.split("\n")) + '</div>'
      + '<div id="side" class="clip" data-start="0" data-duration="6.0" data-track-index="4"><span class="mk"><span id="side-l0" class="ln">Buttons, sliders,</span></span><span class="mk"><span id="side-l1" class="ln">text, windows.</span></span></div>',
      B.title_js("hook-t", 2, 0.05) + 'tl.fromTo("#code",{y:60,opacity:0},{y:0,opacity:1,duration:0.4,ease:"power4.out"},0.3);tl.fromTo("#code .cl",{clipPath:"inset(0 100% 0 0)"},{clipPath:"inset(0 0% 0 0)",duration:0.45,ease:"steps(18)",stagger:0.55},0.6);' + B.title_js("side", 2, 1.4))
needs = ["Title bar and menus", "Tabs and explorer tree", "Command palette", "Toasts and dialogs", "Themes", "Plots, 3D and a data viewer", "Icons"]
rows = "".join(f'<div id="nd{i}" class="row"><span class="it">{n}</span><span id="ndy{i}" class="you">you build it</span></div>' for i, n in enumerate(needs))
B.raw("needs", 6.0,
      B.title_css("tt") +
      " #list { position:absolute; left:96px; top:270px; width:1728px; }"
      " .row { display:flex; justify-content:space-between; align-items:baseline; border-top:3px solid #0d1117; padding:14px 0 12px; }"
      " .it { font-weight:900; font-size:50px; letter-spacing:-0.02em; color:#0d1117; }"
      " .you { font-family:'JetBrains Mono', monospace; font-size:32px; color:#cf222e; font-weight:700; }",
      B.title_html("needs-t", ["A desktop app <b>still needs</b>"], 0, 6.0)
      + f'<div id="list" class="clip" data-start="0" data-duration="6.0" data-track-index="3">{rows}</div>',
      B.title_js("needs-t", 1, 0.05)
      + "".join(f'tl.fromTo("#nd{i}",{{clipPath:"inset(0 100% 0 0)"}},{{clipPath:"inset(0 0% 0 0)",duration:0.3,ease:"power3.out"}},{0.4 + i*0.35:.2f});'
                f'tl.fromTo("#ndy{i}",{{opacity:0,x:-20}},{{opacity:1,x:0,duration:0.2}},{0.7 + i*0.35:.2f});' for i in range(len(needs))))
B.word("reveal", 2.4, "Or add one crate.", bg=BLUE, size=150, sub="crisol: the workbench, built on egui")
for key, l1 in [("shell", "Title bar, tabs, explorer"), ("menus", "Menus"), ("dialogs", "Dialogs and progress"),
                ("toasts", "Toasts"), ("live", "Live plots"), ("surface", "3D plots"), ("viewer", "Excel, CSV, TSV viewer"), ("icons", "2,410 icons")]:
    d = min(SHOTS[key][2], 5.5)
    shot(B, key, lines=[f"<b>✓</b> {l1}", "built in, no plumbing"], dur=d)
B.themes("themes")
B.word("claim", 2.6, "Same egui.", bg=INK, color="#ffffff", size=170, sub="Less plumbing. More app.")
B.endcard("endcard", 4.5, claim="Keep egui. Ship the app.")
B.whoosh_cuts()
B.write()

# ---------------- C: one crate (kinetic) ----------------
C = Film("kinetic", 1920, 1080, os.path.join(ROOT, "films", "kinetic"))
FULL = (0, 0, 1920, 1080)
C.word("cmd", 2.0, first=True, text='<span style="color:#7ee787">$</span> cargo add crisol', bg=INK, color="#e6edf3", size=120, mono=True)
# Kinetic shots: (media start, focus x, focus y, visible css width), each on its busiest moment.
KIN = {"menus": (1.3, 200, 110, 480), "toasts": (4.6, 800, 400, 440), "dialogs": (4.0, 480, 260, 560),
       "icons": (2.0, 300, 200, 640), "live": (1.0, 470, 280, 900), "surface": (2.5, 480, 300, 640),
       "anim": (2.0, 600, 320, 760), "viewer": (2.0, 200, 110, 420), "circuit": (1.5, 400, 260, 760)}
beats = [("MENUS", "menus"), ("TOASTS", "toasts"), ("DIALOGS", "dialogs"), ("2,410 ICONS", "icons"),
         ("LIVE PLOTS", "live"), ("3D", "surface"), ("13 LEGEND ANIMATIONS", "anim"), ("EXCEL · CSV · TSV", "viewer"), ("CIRCUITS", "circuit")]
for i, (w, key) in enumerate(beats):
    C.word(f"w{i}", 0.8 if len(w.split()) < 3 else 1.4, w, bg=BLUE if i % 2 == 0 else INK, size=200 if len(w) < 12 else 130)
    ms, fx, fy, wc = KIN[key]
    kms, kd = fit(SHOTS[key][0], ms, 2.2, max_extend=1.0)
    C.shot(f"k{i}", SHOTS[key][0], None, kd, [(0, fx, fy, wc, 0)], kms, box=FULL, bg=INK)
    if key == "toasts":
        C.word("wthemes", 0.8, "9 THEMES", bg=BLUE, size=200)
        C.themes("themes", 2.2)
C.word("claim", 2.6, "Ship the app,", bg=BLUE, size=170, sub="not the shell.")
C.endcard("endcard", 4.0)
for i, (sid, d, _) in enumerate(C.scenes):
    pass
t = 0.0
for i, (sid, d, _) in enumerate(C.scenes):
    if i:
        C.sfx.append((f"hit{i}", "impact-bass-1.mp3" if sid.startswith("w") or sid == "claim" else "whoosh-short.mp3", t, 0.6, 0.35))
    t += d
C.write()
