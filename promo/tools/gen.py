#!/usr/bin/env python3
"""Generates the Crisol promo films (HyperFrames projects) from the HQ captures in assets/hq.

Every UI shot frames the part of the real capture where the action happens, so text is read at
>= 26 px and nothing the cursor touches is cut by the frame. Captures are 2560 x 1440, recorded
at 2560 / VW device pixels per CSS pixel (VW = 960, or 640 for the viewer).

usage: python3 tools/gen.py            # writes the square film and films/{classic,versus,kinetic}
"""
import json
import os
import shutil

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_W, SRC_H = 2560, 1440
VW = {"viewer": 640}  # CSS viewport width each capture used; default 960

INK, BLUE, ACCENT, LIGHT = "#0d1117", "#4c8df6", "#2f6fdc", "#eef2f8"
MARK = ('<svg viewBox="2 2 20 20" width="100%" height="100%"><rect x="2" y="2" width="20" height="20" rx="5" fill="{bg}"/>'
        '<rect x="6.5" y="6.5" width="4.5" height="4.5" rx="1" fill="{fg}"/><rect x="13" y="6.5" width="4.5" height="4.5" rx="1" fill="{fg}" fill-opacity="0.75"/>'
        '<rect x="6.5" y="13" width="4.5" height="4.5" rx="1" fill="{fg}" fill-opacity="0.75"/><rect x="13" y="13" width="4.5" height="4.5" rx="1" fill="{fg}"/></svg>')


class Film:
    def __init__(self, name, w, h, outdir):
        self.name, self.W, self.H, self.out = name, w, h, outdir
        self.scenes = []  # (id, duration, template)
        self.sfx = []     # (id, src, start, dur, vol)
        sq = w == h
        self.title_px = 68
        self.margin = 54 if sq else 96
        self.title_top = 70 if sq else 64
        # The window box UI shots play in.
        self.box = (40, 300, w - 80, h - 340) if sq else (240, 280, 1440, 760)

    # ---------- helpers ----------
    def title_css(self, cls, color=INK, accent=ACCENT):
        return (f".{cls} {{ position:absolute; left:{self.margin}px; top:{self.title_top}px; width:{self.W - 2*self.margin}px; color:{color};"
                f" font-weight:900; font-size:{self.title_px}px; line-height:1.14; letter-spacing:-0.03em; z-index:5; }}"
                f" .{cls} b {{ color:{accent}; font-weight:900; }}"
                " .mk { display:block; overflow:hidden; padding-bottom:0.22em; margin-bottom:-0.22em; } .ln { display:block; }")

    def title_html(self, sid, lines, start, dur, cls="tt"):
        spans = "".join(f'<span class="mk"><span id="{sid}-l{i}" class="ln">{t}</span></span>' for i, t in enumerate(lines))
        return f'<div id="{sid}" class="{cls} clip" data-start="{start}" data-duration="{dur}" data-track-index="2">{spans}</div>'

    @staticmethod
    def title_js(sid, n, t):
        return "".join(f'tl.fromTo("#{sid}-l{i}",{{yPercent:115}},{{yPercent:0,duration:0.42,ease:"power4.out"}},{t + 0.12*i:.2f});' for i in range(n))

    def cam(self, clip, fx, fy, wcss, box):
        """GSAP x, y, scale that put CSS point (fx, fy) of a capture at the box centre, showing wcss CSS px across."""
        k = SRC_W / VW.get(clip, 960)
        bw, bh = box
        s = bw / (wcss * k)
        x = bw / 2 - fx * k * s
        y = bh / 2 - fy * k * s
        # Keep the capture covering the box where possible.
        x = min(0, max(bw - SRC_W * s, x)) if SRC_W * s >= bw else (bw - SRC_W * s) / 2
        y = min(0, max(bh - SRC_H * s, y)) if SRC_H * s >= bh else (bh - SRC_H * s) / 2
        return x, y, s

    def add(self, sid, dur, tpl):
        self.scenes.append((sid, round(dur, 2), tpl))

    def wrap(self, sid, css, body, js, bg=LIGHT):
        return (f'<template>\n<style>\n#root {{ position:absolute; inset:0; background:{bg}; overflow:hidden; font-family:Inter, sans-serif; }}\n{css}\n</style>\n'
                f'<div id="root" data-composition-id="{sid}" data-width="{self.W}" data-height="{self.H}">\n{body}\n</div>\n'
                f'<script>\nconst tl = gsap.timeline({{ paused: true }});\n{js}\nwindow.__timelines["{sid}"] = tl;\n</script>\n</template>\n')

    # ---------- scenes ----------
    def shot(self, sid, clip, lines, dur, cams, media_start=0.0, box=None, bg=LIGHT, title_color=INK):
        """A UI capture in a rounded window; cams = [(t, fx, fy, wcss, move_dur)]."""
        bx, by, bw, bh = box or self.box
        css = (self.title_css("tt", title_color) +
               f" #{sid}-win {{ position:absolute; left:{bx}px; top:{by}px; width:{bw}px; height:{bh}px; border-radius:22px; overflow:hidden; z-index:1;"
               f" background:#0d1117; box-shadow:0 30px 60px rgba(13,17,23,.25); }}"
               f" #{sid}-v {{ position:absolute; left:0; top:0; width:{SRC_W}px; height:{SRC_H}px; transform-origin:0 0; }}")
        body = (f'<div id="{sid}-win"><video id="{sid}-v" class="clip" src="assets/hq/{clip}.mp4" data-start="0" data-duration="{dur}"'
                f' data-media-start="{media_start}" data-track-index="0" muted playsinline></video></div>\n'
                + (self.title_html(f"{sid}-t", lines, 0, dur) if lines else ""))
        js = f'tl.fromTo("#{sid}-win",{{y:{bh*0.05:.0f}}},{{y:0,duration:0.38,ease:"power4.out"}},0);'
        for i, (t, fx, fy, w, md) in enumerate(cams):
            x, y, s = self.cam(clip, fx, fy, w, (bw, bh))
            if i == 0:
                js += f'tl.set("#{sid}-v",{{x:{x:.1f},y:{y:.1f},scale:{s:.4f}}},0);'
            else:
                js += f'tl.to("#{sid}-v",{{x:{x:.1f},y:{y:.1f},scale:{s:.4f},duration:{md},ease:"power3.inOut"}},{t});'
        if lines:
            js += self.title_js(f"{sid}-t", len(lines), 0.05)
        self.add(sid, dur, self.wrap(sid, css, body, js, bg))

    def intro(self, sid, l1, l2, dur=4.5):
        W, H = self.W, self.H
        win_w = W - 2*self.margin if W == H else W * 0.62
        s = win_w / SRC_W
        wx = self.margin if W == H else W - win_w - 80
        wy = 380 if W == H else (H - SRC_H*s) / 2 + 40
        # Full-bleed start: the capture covers the whole frame.
        s0 = max(W / SRC_W, H / SRC_H)
        css = (f"#{sid}-cam {{ position:absolute; left:0; top:0; width:{SRC_W}px; height:{SRC_H}px; transform-origin:0 0; overflow:hidden; box-shadow:0 40px 80px rgba(13,17,23,.35); }}"
               f" #{sid}-v {{ position:absolute; inset:0; width:{SRC_W}px; height:{SRC_H}px; }}"
               + self.title_css("tt", "#ffffff", INK) +
               (f" #{sid}-t {{ top:{H*0.30:.0f}px; width:{W*0.30:.0f}px; font-size:{self.title_px+16}px; }}" if W != H else ""))
        body = (f'<div id="{sid}-cam"><video id="{sid}-v" class="clip" src="assets/hq/shell.mp4" data-start="0" data-duration="{dur}" data-media-start="2.6" data-track-index="0" muted playsinline></video></div>\n'
                + self.title_html(f"{sid}-t", [l1, f"<b>{l2}</b>"], 0, dur))
        js = (f'tl.fromTo("#{sid}-cam",{{x:{(W-SRC_W*s0)/2:.0f},y:{(H-SRC_H*s0)/2:.0f},scale:{s0:.4f},borderRadius:0}},'
              f'{{x:{wx:.0f},y:{wy:.0f},scale:{s:.4f},borderRadius:{36/s:.0f},duration:0.9,ease:"power3.inOut"}},0.6);'
              + self.title_js(f"{sid}-t", 2, 1.25))
        self.add(sid, dur, self.wrap(sid, css, body, js, BLUE))

    def themes(self, sid, dur=2.6):
        names = ["github-light", "github-dark", "github-dark-dimmed", "one-dark-pro", "one-dark-pro-darker",
                 "one-dark-pro-light", "dracula", "dracula-soft", "alucard"]
        labels = ["GitHub Light", "GitHub Dark", "GitHub Dark Dimmed", "One Dark Pro", "One Dark Pro Darker",
                  "One Dark Pro Light", "Dracula", "Dracula Soft", "Alucard"]
        bx, by, bw, bh = self.box
        iw = min(bw, (bh - 70) * 1960 / 1200)
        ih = iw * 1200 / 1960
        ix = bx + (bw - iw) / 2
        css = (self.title_css("tt") + f" #{sid}-win {{ position:absolute; left:{ix:.0f}px; top:{by}px; width:{iw:.0f}px; height:{ih:.0f}px; border-radius:18px; overflow:hidden; box-shadow:0 30px 60px rgba(13,17,23,.25); }}"
               f" .{sid}-img {{ position:absolute; inset:0; width:100%; height:100%; }}"
               f" .{sid}-lab {{ position:absolute; left:{ix:.0f}px; top:{by + ih + 22:.0f}px; font-family:'JetBrains Mono', monospace; font-size:34px; color:{INK}; font-weight:700; }}")
        step = (dur - 0.6) / 9
        imgs, labs = "", ""
        for i, n in enumerate(names):
            st = 0.15 + i * step
            d = step if i < 8 else dur - st
            imgs += f'<img id="{sid}-i{i}" class="{sid}-img clip" src="assets/themes/workbench-{n}@2x.png" data-start="{st:.2f}" data-duration="{d:.2f}" data-track-index="3" />'
        body = f'<div id="{sid}-win">{imgs}</div>{labs}' + self.title_html(f"{sid}-t", ["<b>9 themes</b> built in", "with system mode"], 0, dur)
        js = f'tl.fromTo("#{sid}-win",{{y:60}},{{y:0,duration:0.3,ease:"power4.out"}},0);' + self.title_js(f"{sid}-t", 2, 0.05)
        self.add(sid, dur, self.wrap(sid, css, body, js))

    def chem(self, sid, dur=4.0):
        m = self.margin
        css = (self.title_css("tt") + f" .{sid}-row {{ position:absolute; left:{m}px; width:{self.W - 2*m}px; border-top:3px solid {INK}; padding-top:22px; }}"
               f" .{sid}-n {{ font-weight:900; font-size:52px; letter-spacing:-0.02em; color:{INK}; }}"
               f" .{sid}-c {{ font-family:'JetBrains Mono', monospace; font-size:30px; color:{ACCENT}; margin-top:8px; }}"
               f" #{sid}-foot {{ position:absolute; left:{m}px; top:{self.H - 150}px; font-family:'JetBrains Mono', monospace; font-size:30px; color:#57606a; }}")
        r1, r2 = (420, 640) if self.W == self.H else (330, 540)
        body = (self.title_html(f"{sid}-t", ["Next up:", "<b>chemistry</b>"], 0, dur)
                + f'<div id="{sid}-r1" class="{sid}-row clip" style="top:{r1}px" data-start="0" data-duration="{dur}" data-track-index="3"><div class="{sid}-n">2D structure editor</div><div class="{sid}-c">crisol-chem2d · SMILES, Molfile, CDXML</div></div>'
                + f'<div id="{sid}-r2" class="{sid}-row clip" style="top:{r2}px" data-start="0" data-duration="{dur}" data-track-index="4"><div class="{sid}-n">3D molecular viewer</div><div class="{sid}-c">crisol-mol3d · PDB, CIF, XYZ</div></div>'
                + f'<div id="{sid}-foot" class="clip" data-start="0" data-duration="{dur}" data-track-index="5">coming in a future release</div>')
        js = (self.title_js(f"{sid}-t", 2, 0.05)
              + f'tl.fromTo("#{sid}-r1",{{clipPath:"inset(0 100% 0 0)"}},{{clipPath:"inset(0 0% 0 0)",duration:0.5,ease:"power3.out"}},0.5);'
              + f'tl.fromTo("#{sid}-r2",{{clipPath:"inset(0 100% 0 0)"}},{{clipPath:"inset(0 0% 0 0)",duration:0.5,ease:"power3.out"}},0.8);'
              + f'tl.fromTo("#{sid}-foot",{{opacity:0}},{{opacity:1,duration:0.3}},1.3);')
        self.add(sid, dur, self.wrap(sid, css, body, js, "#ffffff"))

    def hub(self, sid, dur=4.0):
        W, H = self.W, self.H
        cx, cy = W / 2, (H + 260) / 2
        r = min(W - 2*self.margin, H - 340) * 0.40
        nodes = [("Rust", "crisol"), ("Python", "pip install"), ("WebAssembly", "browser"), ("C ABI", "crisol-c"),
                 ("Remote", "crisol-remote"), ("AI agents", "crisol-agent"), ("Extensions", "WASM sandbox")]
        import math
        css = (self.title_css("tt", "#ffffff", INK) +
               f" .{sid}-edge {{ stroke:#ffffff; stroke-width:4; stroke-dasharray:2; }}"
               f" #{sid}-mark {{ position:absolute; left:{cx-80:.0f}px; top:{cy-80:.0f}px; width:160px; height:160px; }}"
               f" .{sid}-node {{ position:absolute; width:270px; height:104px; margin:-52px 0 0 -135px; background:#fff; border-radius:16px; box-shadow:0 16px 30px rgba(13,17,23,.25); text-align:center; padding-top:12px; }}"
               f" .{sid}-na {{ font-weight:900; font-size:30px; color:{INK}; letter-spacing:-0.02em; }} .{sid}-nb {{ font-family:'JetBrains Mono', monospace; font-size:28px; color:{ACCENT}; margin-top:2px; }}")
        lines, divs = "", ""
        for i, (a, b) in enumerate(nodes):
            ang = -math.pi / 2 + i * 2 * math.pi / len(nodes)
            x, y = cx + r * math.cos(ang) * (1.22 if W == H else 1.7), cy + r * math.sin(ang)
            lines += f'<line class="{sid}-edge" pathLength="1" x1="{cx:.0f}" y1="{cy:.0f}" x2="{x:.0f}" y2="{y:.0f}"/>'
            divs += f'<div id="{sid}-n{i}" class="{sid}-node" style="left:{x:.0f}px;top:{y:.0f}px"><div class="{sid}-na">{a}</div><div class="{sid}-nb">{b}</div></div>'
        body = (self.title_html(f"{sid}-t", ["One core,", "<b>many adapters</b>"], 0, dur)
                + f'<div id="{sid}-hub" class="clip" data-start="0" data-duration="{dur}" data-track-index="3">'
                  f'<svg style="position:absolute;inset:0" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{lines}</svg>'
                  f'<div id="{sid}-mark">{MARK.format(bg=INK, fg="#fff")}</div>{divs}</div>')
        js = (self.title_js(f"{sid}-t", 2, 0.05)
              + f'tl.fromTo("#{sid}-mark",{{scale:0.4}},{{scale:1,duration:0.4,ease:"back.out(1.6)"}},0.1);'
              + f'tl.fromTo(".{sid}-edge",{{strokeDashoffset:2}},{{strokeDashoffset:0,duration:0.3,ease:"power2.out",stagger:0.12}},0.4);'
              + f'tl.fromTo(".{sid}-node",{{scale:0.6,opacity:0}},{{scale:1,opacity:1,duration:0.3,ease:"back.out(1.7)",stagger:0.12}},0.6);')
        self.add(sid, dur, self.wrap(sid, css, body, js, BLUE))

    def endcard(self, sid, dur=4.0, claim=None):
        W, H = self.W, self.H
        mw = 200
        word_px = 180
        total = mw + 40 + 0.62 * word_px * 6
        mx = (W - total) / 2
        my = H / 2 - mw / 2 - (60 if W == H else 40)
        cmd_w = 720
        css = (f"#{sid}-mark {{ position:absolute; left:{mx:.0f}px; top:{my:.0f}px; width:{mw}px; height:{mw}px; }}"
               f" #{sid}-plate {{ position:absolute; inset:0; background:#fff; border-radius:50px; }}"
               f" .{sid}-sq {{ position:absolute; width:46px; height:46px; border-radius:10px; background:{BLUE}; }}"
               f" #{sid}-word {{ position:absolute; left:{mx + mw + 40:.0f}px; top:{my - 12:.0f}px; font-weight:900; font-size:{word_px}px; line-height:1; letter-spacing:-0.05em; color:#fff; }}"
               f" #{sid}-cmd {{ position:absolute; left:{(W-cmd_w)/2:.0f}px; top:{my + mw + 70:.0f}px; width:{cmd_w}px; height:100px; background:{INK}; border-radius:18px;"
               f" font-family:'JetBrains Mono', monospace; font-size:40px; color:#e6edf3; line-height:100px; text-align:center; }}"
               f" #{sid}-cmd b {{ color:#7ee787; }}"
               f" #{sid}-url {{ position:absolute; left:0; width:{W}px; text-align:center; top:{my + mw + 200:.0f}px; font-family:'JetBrains Mono', monospace; font-size:30px; color:{INK}; font-weight:700; }}"
               f" #{sid}-claim {{ position:absolute; left:0; width:{W}px; text-align:center; top:{my - 150:.0f}px; font-weight:900; font-size:56px; letter-spacing:-0.03em; color:{INK}; }}")
        p, q = mw * 0.225, mw * 0.55
        sq = "".join(f'<div id="{sid}-s{i}" class="{sid}-sq" style="left:{x:.0f}px;top:{y:.0f}px;opacity:{o}"></div>'
                     for i, (x, y, o) in enumerate([(p, p, 1), (q, p, .75), (p, q, .75), (q, q, 1)]))
        body = (f'<div id="{sid}-mark" class="clip" data-start="0" data-duration="{dur}" data-track-index="1"><div id="{sid}-plate"></div>{sq}</div>'
                f'<div id="{sid}-word" class="clip" data-start="0" data-duration="{dur}" data-track-index="2">crisol</div>'
                f'<div id="{sid}-cmd" class="clip" data-start="0" data-duration="{dur}" data-track-index="3"><b>$</b> <span id="{sid}-ct">cargo add crisol</span></div>'
                f'<div id="{sid}-url" class="clip" data-start="0" data-duration="{dur}" data-track-index="4">github.com/jigonzalez930209/crisol</div>'
                + (f'<div id="{sid}-claim" class="clip" data-start="0" data-duration="{dur}" data-track-index="5">{claim}</div>' if claim else ""))
        js = "".join(f'tl.fromTo("#{sid}-s{i}",{{x:{dx},y:{dy},rotation:{r}}},{{x:0,y:0,rotation:0,duration:0.5,ease:"power4.out"}},{i*0.06:.2f});'
                     for i, (dx, dy, r) in enumerate([(-400, -400, -90), (600, -400, 90), (-400, 600, 90), (600, 600, -90)]))
        js += (f'tl.fromTo("#{sid}-plate",{{scale:0}},{{scale:1,duration:0.35,ease:"back.out(1.8)"}},0.5);'
               f'tl.fromTo("#{sid}-word",{{clipPath:"inset(0 100% 0 0)"}},{{clipPath:"inset(0 0% 0 0)",duration:0.5,ease:"power3.out"}},0.75);'
               f'tl.fromTo("#{sid}-cmd",{{y:30,opacity:0}},{{y:0,opacity:1,duration:0.35,ease:"power4.out"}},1.15);'
               f'tl.fromTo("#{sid}-ct",{{clipPath:"inset(0 100% 0 0)"}},{{clipPath:"inset(0 0% 0 0)",duration:0.5,ease:"steps(16)"}},1.35);'
               f'tl.fromTo("#{sid}-url",{{opacity:0}},{{opacity:1,duration:0.3}},1.9);'
               + (f'tl.fromTo("#{sid}-claim",{{yPercent:60,opacity:0}},{{yPercent:0,opacity:1,duration:0.4,ease:"power4.out"}},0.2);' if claim else ""))
        self.add(sid, dur, self.wrap(sid, css, body, js, BLUE))

    def word(self, sid, dur, text, bg=BLUE, color="#ffffff", size=None, mono=False, sub=None, first=False):
        """A kinetic type card: one huge word that slams in."""
        size = size or (220 if self.W != self.H else 150)
        fam = "'JetBrains Mono', monospace" if mono else "Inter, sans-serif"
        css = (f"#{sid}-w {{ position:absolute; left:0; top:0; width:{self.W}px; height:{self.H}px; display:flex; flex-direction:column; align-items:center; justify-content:center;"
               f" font-family:{fam}; font-weight:900; font-size:{size}px; letter-spacing:-0.04em; line-height:1; color:{color}; text-align:center; }}"
               f" #{sid}-sub {{ font-size:{int(size*0.26)}px; letter-spacing:-0.01em; margin-top:{int(size*0.18)}px; opacity:.9; }}")
        body = f'<div id="{sid}-w" class="clip" data-start="0" data-duration="{dur}" data-track-index="1"><div id="{sid}-big">{text}</div>' + (f'<div id="{sid}-sub">{sub}</div>' if sub else "") + "</div>"
        js = (f'tl.fromTo("#{sid}-big",{{scale:1.06}},{{scale:1,duration:0.4,ease:"power2.out"}},0);' if first else
              f'tl.fromTo("#{sid}-big",{{scale:1.35,opacity:0}},{{scale:1,opacity:1,duration:0.22,ease:"power4.out"}},0);')
        if sub:
            js += f'tl.fromTo("#{sid}-sub",{{yPercent:80,opacity:0}},{{yPercent:0,opacity:0.9,duration:0.3,ease:"power4.out"}},0.15);'
        self.add(sid, dur, self.wrap(sid, css, body, js, bg))

    def raw(self, sid, dur, css, body, js, bg=LIGHT):
        self.add(sid, dur, self.wrap(sid, css, body, js, bg))

    def whoosh_cuts(self, vol=0.4):
        t = 0
        for i, (sid, d, _) in enumerate(self.scenes):
            if i:
                self.sfx.append((f"sfx-cut{i}", "whoosh-short.mp3" if i % 2 else "whoosh.mp3", max(0, t - 0.05), 0.55, vol))
            t += d

    # ---------- output ----------
    def write(self):
        os.makedirs(os.path.join(self.out, "compositions"), exist_ok=True)
        if self.out != ROOT:
            link = os.path.join(self.out, "assets")
            if not os.path.exists(link):
                os.symlink(os.path.relpath(os.path.join(ROOT, "assets"), self.out), link)
            for f in ("hyperframes.json",):
                shutil.copy(os.path.join(ROOT, f), os.path.join(self.out, f))
        hosts, t = "", 0.0
        for sid, d, tpl in self.scenes:
            with open(os.path.join(self.out, "compositions", f"{sid}.html"), "w") as fh:
                fh.write(tpl)
            hosts += (f'      <div id="{sid}" data-composition-id="{sid}" data-composition-src="compositions/{sid}.html" data-start="{t:.2f}" data-duration="{d}"'
                      f' data-track-index="1" data-track-kind="graphics" data-width="{self.W}" data-height="{self.H}"></div>\n')
            t = round(t + d, 2)
        audio = "".join(f'      <audio id="{i}" class="clip" src="assets/sfx/{s}" data-start="{st:.2f}" data-duration="{d}" data-track-index="{3 + n % 2}" data-volume="{v}"></audio>\n'
                        for n, (i, s, st, d, v) in enumerate(self.sfx))
        html = f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width={self.W}, height={self.H}" />
    <script src="https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js"></script>
    <style>
      * {{ margin: 0; padding: 0; box-sizing: border-box; }}
      html, body {{ width: {self.W}px; height: {self.H}px; overflow: hidden; background: {LIGHT}; }}
      #root {{ position: relative; width: 100%; height: 100%; }}
    </style>
  </head>
  <body>
    <div id="root" data-composition-id="main" data-start="0" data-duration="{t:.2f}" data-width="{self.W}" data-height="{self.H}">
{hosts}{audio}    </div>
    <script>
      window.__timelines = window.__timelines || {{}};
      window.__timelines["main"] = gsap.timeline({{ paused: true }});
    </script>
  </body>
</html>
"""
        with open(os.path.join(self.out, "index.html"), "w") as fh:
            fh.write(html)
        # Remove scene files of an older build that this film no longer uses.
        keep = {f"{sid}.html" for sid, _, _ in self.scenes}
        for f in os.listdir(os.path.join(self.out, "compositions")):
            if f.endswith(".html") and f not in keep:
                os.remove(os.path.join(self.out, "compositions", f))
        print(f"{self.name}: {t:.1f} s, {len(self.scenes)} scenes -> {self.out}")


if __name__ == "__main__":
    import films  # noqa: F401  (tools/films.py builds every film)
