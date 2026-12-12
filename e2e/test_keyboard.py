"""Real key presses into a real window."""

from __future__ import annotations

import subprocess
import time

import pytest

from x11 import TARGET, Lines


def start(screen, *arguments):
    command = [str(TARGET / "examples" / "e2e_probe"), *arguments]
    program = screen.start(command, stdout=subprocess.PIPE, text=True)
    screen.settled("probe")
    screen.focus()
    return Lines(program.stdout)


@pytest.fixture
def probe(screen):
    return start(screen)


@pytest.mark.parametrize(
    ("chord", "command"),
    [("Control_L+c", "edit.copy"), ("Control_L+x", "edit.cut"), ("Control_L+v", "edit.paste")],
)
@pytest.mark.parametrize("clipboard", [[], ["--clipboard"]], ids=["empty", "text"])
def test_clipboard_chords_reach_their_commands(screen, clipboard, chord, command):
    probe = start(screen, *clipboard)
    for _ in range(2):
        screen.key(chord)
        assert probe.next() == f"cmd {command}"
        assert probe.next(timeout=1) is None, "the command ran twice"


def test_paste_fires_when_ctrl_is_released_first(screen, probe):
    screen.key("Control_L+v", release_in_order=True)
    assert probe.next() == "cmd edit.paste"


@pytest.mark.parametrize("chord", ["Control_L+c", "Control_L+v"])
def test_a_focused_text_field_keeps_its_clipboard(screen, probe, chord):
    screen.key("F3")
    assert probe.next() == "focused"
    screen.key(chord)
    assert probe.next(timeout=1.5) is None


def test_releasing_ctrl_between_two_chords_keeps_the_sequence(screen, probe):
    screen.key("Control_L+k")
    screen.key("Control_L+s")
    assert probe.next() == "cmd settings.sequence"


def test_arrows_choose_a_palette_entry(screen, probe):
    screen.key("Control_L+p")
    assert probe.next() == "cmd view.palette"
    time.sleep(1)  # a blinking caret never lets the screen settle
    screen.grab().save(screen.artifacts / "palette.png")
    screen.key("Down")
    screen.grab().save(screen.artifacts / "palette-down.png")
    screen.key("Return")
    # The first entry is the most recent command, the palette itself; Down takes the next.
    chosen = probe.next()
    assert chosen is not None and chosen.startswith("palette ") and chosen != "palette view.palette"


def test_ctrl_alone_is_not_recorded_as_a_binding(screen, probe):
    screen.key("F4")
    screen.settled("recording")
    screen.key("Control_L+j")
    assert probe.next() == "bound edit.copy Ctrl+J"
