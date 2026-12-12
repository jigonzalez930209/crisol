"""A virtual X display: start programs, press real keys, and grab real pixels."""

from __future__ import annotations

import os
import queue
import shutil
import subprocess
import threading
import time
from pathlib import Path

from PIL import ImageChops, ImageGrab
from Xlib import X, XK, display
from Xlib.ext import xtest

ROOT = Path(__file__).resolve().parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"
SIZE = (1280, 800)


class Screen:
    """One Xvfb server, software rendered, isolated from the real desktop."""

    def __init__(self, number: int, artifacts: Path) -> None:
        if shutil.which("Xvfb") is None:
            raise RuntimeError("the end-to-end tests need Xvfb")
        self.name = f":{number}"
        self.artifacts = artifacts
        self.server = subprocess.Popen(
            ["Xvfb", self.name, "-screen", "0", f"{SIZE[0]}x{SIZE[1]}x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        self.env = {key: value for key, value in os.environ.items() if key != "WAYLAND_DISPLAY"}
        self.env.update(DISPLAY=self.name, LIBGL_ALWAYS_SOFTWARE="1")
        self.programs: list[subprocess.Popen] = []
        for _ in range(100):
            try:
                self.x = display.Display(self.name)
                break
            except Exception:  # the server is still starting
                time.sleep(0.05)
        else:
            raise RuntimeError(f"Xvfb {self.name} did not start")

    def start(self, command: list[str], **options) -> subprocess.Popen:
        program = subprocess.Popen(command, env=self.env, **options)
        self.programs.append(program)
        return program

    def stop(self, program: subprocess.Popen) -> None:
        program.terminate()
        try:
            program.wait(10)
        except subprocess.TimeoutExpired:
            program.kill()
            program.wait()
        self.programs.remove(program)

    def stop_all(self) -> None:
        for program in list(self.programs):
            self.stop(program)

    def close(self) -> None:
        self.stop_all()
        self.x.close()
        self.server.terminate()
        self.server.wait(10)

    def grab(self):
        return ImageGrab.grab(xdisplay=self.name).convert("RGB")

    def settled(self, label: str, timeout: float = 30.0):
        """The screen once a window has drawn and stopped changing. Saved for review."""
        deadline = time.monotonic() + timeout
        previous, unchanged = self.grab(), 0
        while time.monotonic() < deadline:
            time.sleep(0.4)
            current = self.grab()
            blank = current.getbbox() is None
            unchanged = unchanged + 1 if not blank and same(previous, current) else 0
            previous = current
            if unchanged >= 3:
                current.save(self.artifacts / f"{label}.png")
                return current
        previous.save(self.artifacts / f"{label}.png")
        raise AssertionError(f"the screen never settled; see {label}.png")

    def window_titles(self) -> list[str]:
        utf8 = self.x.intern_atom("UTF8_STRING")
        net_name = self.x.intern_atom("_NET_WM_NAME")
        titles = []
        for window in self.x.screen().root.query_tree().children:
            value = window.get_full_property(net_name, utf8)
            if value is not None:
                titles.append(value.value.decode())
        return titles

    def focus(self) -> None:
        """There is no window manager, so give the visible window the keyboard."""
        windows = self.x.screen().root.query_tree().children
        shown = [window for window in windows if window.get_attributes().map_state == X.IsViewable]
        if not shown:
            raise AssertionError("no window is on screen")
        shown[-1].set_input_focus(X.RevertToParent, X.CurrentTime)
        self.x.sync()
        time.sleep(0.3)

    def key(self, chord: str, release_in_order: bool = False) -> None:
        """Press a chord such as `Control_L+k` with real key events, then release it,
        last key first unless `release_in_order` lets the modifier go first."""
        codes = [self.x.keysym_to_keycode(XK.string_to_keysym(name)) for name in chord.split("+")]
        for code in codes:
            xtest.fake_input(self.x, X.KeyPress, code)
            self.x.sync()
            time.sleep(0.05)
        for code in codes if release_in_order else reversed(codes):
            xtest.fake_input(self.x, X.KeyRelease, code)
            self.x.sync()
            time.sleep(0.05)
        time.sleep(0.25)


class Lines:
    """The lines a program prints, readable with a timeout."""

    def __init__(self, stream) -> None:
        self.queue: queue.Queue[str] = queue.Queue()
        threading.Thread(target=lambda: [self.queue.put(line.strip()) for line in stream], daemon=True).start()

    def next(self, timeout: float = 5.0) -> str | None:
        try:
            return self.queue.get(timeout=timeout)
        except queue.Empty:
            return None


def same(one, other) -> bool:
    """Every pixel is equal."""
    return one.size == other.size and ImageChops.difference(one, other).getbbox() is None


def assert_same(one, other, artifacts: Path, label: str) -> None:
    if not same(one, other):
        difference = ImageChops.difference(one, other)
        difference.point(lambda value: 255 if value else 0).save(artifacts / f"{label}-diff.png")
        raise AssertionError(f"{label}: screens differ inside {difference.getbbox()}")
