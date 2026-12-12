"""The 3D builder and the linked 2D/3D studio, driven with a real pointer."""

from __future__ import annotations

import time

import pytest
from Xlib import X
from Xlib.ext import xtest

from x11 import TARGET, assert_same, same


def move(screen, x, y):
    xtest.fake_input(screen.x, X.MotionNotify, x=x, y=y)
    screen.x.sync()
    time.sleep(0.15)


def button(screen, down):
    xtest.fake_input(screen.x, X.ButtonPress if down else X.ButtonRelease, 1)
    screen.x.sync()
    time.sleep(0.15)


def click(screen, x, y):
    move(screen, x, y)
    button(screen, True)
    button(screen, False)
    # Away from what was clicked, so nothing stays highlighted.
    move(screen, 1200, 780)
    time.sleep(0.6)


def drag(screen, start, end):
    move(screen, *start)
    button(screen, True)
    for step in range(1, 9):
        move(screen, *(int(a + (b - a) * step / 8) for a, b in zip(start, end)))
    button(screen, False)
    move(screen, 1200, 780)
    time.sleep(0.6)


@pytest.fixture
def run(screen):
    def start(example):
        screen.start([str(TARGET / "examples" / example)])
        move(screen, 1200, 780)
        return screen.settled(f"{example}-start")

    return start


CANVAS = (10, 60, 890, 630)
UNDO = (804, 18)


def test_the_builder_draws_bonds_and_undoes_to_the_same_pixels(screen, artifacts, run):
    empty = run("builder3d").crop(CANVAS)
    click(screen, 450, 330)
    methane = screen.settled("methane").crop(CANVAS)
    assert not same(empty, methane)

    drag(screen, (450, 330), (600, 250))
    ethane = screen.settled("ethane").crop(CANVAS)
    assert not same(methane, ethane)

    click(screen, *UNDO)
    assert_same(screen.settled("undo-bond").crop(CANVAS), methane, artifacts, "undo-bond")
    click(screen, *UNDO)
    assert_same(screen.settled("undo-atom").crop(CANVAS), empty, artifacts, "undo-atom")


DRAWING = (10, 30, 630, 715)
MODEL = (650, 60, 1270, 710)


def test_erasing_an_atom_in_3d_changes_the_drawing(screen, run):
    start = run("studio")
    # The Erase tool of the 3D toolbar, then the nearer oxygen of alanine.
    click(screen, 785, 18)
    click(screen, 1053, 403)
    erased = screen.settled("studio-erased")
    assert not same(start.crop(MODEL), erased.crop(MODEL))
    assert not same(start.crop(DRAWING), erased.crop(DRAWING))
