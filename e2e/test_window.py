"""The host window: each check compares a changed window with a freshly started one."""

from __future__ import annotations

import json
import sys
import textwrap
import time

from x11 import TARGET, assert_same, same


def spec(title: str, text: str) -> str:
    widgets = [{"kind": "label", "text": text, "size": 20.0, "tone": "default", "strong": True}]
    return json.dumps({"version": 1, "window": {"title": title, "width": 700, "height": 420}, "widgets": widgets})


def host(screen, path, label):
    program = screen.start([str(TARGET / "crisol"), "--spec", str(path)])
    image = screen.settled(label)
    return program, image


def test_an_edited_spec_reloads_without_any_input(screen, artifacts, tmp_path):
    path = tmp_path / "app.json"
    path.write_text(spec("Before", "first text"))
    _, before = host(screen, path, "reload-before")
    time.sleep(1.1)  # file times have coarse resolution
    path.write_text(spec("After", "second text"))
    time.sleep(1.5)
    reloaded = screen.settled("reload-after")
    assert not same(before, reloaded), "the window did not change"
    assert "After" in screen.window_titles()
    screen.stop_all()
    _, fresh = host(screen, path, "reload-fresh")
    assert_same(reloaded, fresh, artifacts, "reload")


APP = """
import datetime, sys, threading, time
from crisol import DataGrid, Workbench
from crisol.app import Context

def table(flavour):
    days = [datetime.date(2026, 1, 2), datetime.date(2026, 3, 4), datetime.date(2026, 5, 6)]
    names, kinds = ["alpha", "beta", "gamma"], ["x", "y", "x"]
    if flavour == "lists":
        return {"n": [1, 2, 3], "name": names, "kind": kinds, "day": days}
    import pyarrow as pa
    plain = flavour == "plain"
    return pa.table({
        "n": pa.array([1, 2, 3], pa.int64()),
        "name": pa.array(names, pa.string() if plain else pa.large_string()),
        "kind": pa.array(kinds, pa.string()) if plain else pa.array(kinds).dictionary_encode(),
        "day": pa.array(days, pa.date32() if plain else pa.date64()),
    })

def dates(mode):
    import pyarrow as pa
    days = [datetime.date(2026, 1, 2), datetime.date(1969, 12, 31)]
    stamps = [datetime.datetime(2026, 1, 2, 3, 4, 5), datetime.datetime(1999, 12, 31, 23, 59, 59, 500000)]
    if mode != "dates":
        first = "2026-01-02" if mode == "dates-as-text" else "2026-01-03"
        return {"day": [first, "1969-12-31"], "at": ["2026-01-02 03:04:05", "1999-12-31 23:59:59.5"]}
    return pa.table({"day": pa.array(days, pa.date32()), "at": pa.array(stamps, pa.timestamp("us"))})

def views():
    import pyarrow as pa
    return table("exotic").set_column(1, "name", pa.array(["alpha", "beta", "gamma"], pa.string_view()))

mode = sys.argv[1]
app = Workbench(title="Data" if mode != "rename" else "Old", width=900, height=500)
app.add(DataGrid("grid", "t", height=200))
if mode in ("plain", "exotic"):
    app.dataset("t", table(mode))
elif mode.startswith("dates"):
    app.dataset("t", dates(mode))
elif mode == "views":
    app.dataset("t", views())
elif mode in ("live", "rename"):
    app.dataset("t", {"n": [0]})
else:
    app.dataset("t", {"n": [1, 2, 3, 4, 5]})

def later():
    time.sleep(8)
    app.dataset("t", {"n": [1, 2, 3, 4, 5]})
    if mode == "rename":
        Context(app, {}).title("Data")

if mode in ("live", "rename"):
    threading.Thread(target=later, daemon=True).start()
app.run()
"""


def python_window(screen, tmp_path, mode, label):
    script = tmp_path / "app.py"
    script.write_text(textwrap.dedent(APP))
    program = screen.start([sys.executable, str(script), mode])
    return program, screen.settled(label)


def changed_later(screen, tmp_path, mode):
    _, before = python_window(screen, tmp_path, mode, f"{mode}-before")
    time.sleep(8)
    after = screen.settled(f"{mode}-after")
    assert not same(before, after), "nothing changed while run() was open"
    return after


def test_data_set_while_the_window_is_open_is_drawn(screen, artifacts, tmp_path):
    after = changed_later(screen, tmp_path, "live")
    screen.stop_all()
    _, fresh = python_window(screen, tmp_path, "full", "live-fresh")
    assert_same(after, fresh, artifacts, "live")


def test_a_new_title_reaches_the_window_and_its_title_bar(screen, artifacts, tmp_path):
    after = changed_later(screen, tmp_path, "rename")
    assert screen.window_titles().count("Data") == 1
    screen.stop_all()
    _, fresh = python_window(screen, tmp_path, "full", "rename-fresh")
    assert_same(after, fresh, artifacts, "rename")


def test_every_arrow_string_and_date_layout_draws_like_the_plain_one(screen, artifacts, tmp_path):
    images = {}
    for mode in ("plain", "exotic", "views"):
        program, images[mode] = python_window(screen, tmp_path, mode, f"arrow-{mode}")
        screen.stop(program)
    assert_same(images["plain"], images["exotic"], artifacts, "arrow-large-dictionary-date64")
    assert_same(images["plain"], images["views"], artifacts, "arrow-string-view")


def ink(image):
    """Where the cell text is, whatever its colour: dates are tinted."""
    cells = image.crop((220, 118, 760, 170)).convert("L")
    low, high = cells.getextrema()
    cut = low + (high - low) * 0.4
    return cells.point(lambda value: 255 if value > cut else 0)


def test_dates_and_times_are_drawn_as_calendar_dates(screen, tmp_path):
    images = {}
    for mode in ("dates", "dates-as-text", "dates-wrong-day"):
        program, images[mode] = python_window(screen, tmp_path, mode, mode)
        screen.stop(program)
    assert same(ink(images["dates"]), ink(images["dates-as-text"]))
    assert not same(ink(images["dates"]), ink(images["dates-wrong-day"])), "one digit must show"
