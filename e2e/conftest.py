"""Fixtures for the end-to-end tests."""

from __future__ import annotations

import os
from pathlib import Path

import pytest

from x11 import Screen


@pytest.fixture(scope="session")
def artifacts(tmp_path_factory) -> Path:
    """Where screenshots go; set CRISOL_E2E_OUT to keep them."""
    chosen = os.environ.get("CRISOL_E2E_OUT")
    path = Path(chosen) if chosen else tmp_path_factory.mktemp("screens")
    path.mkdir(parents=True, exist_ok=True)
    return path


@pytest.fixture
def screen(artifacts):
    screen = Screen(int(os.environ.get("CRISOL_E2E_DISPLAY", "97")), artifacts)
    yield screen
    screen.close()
