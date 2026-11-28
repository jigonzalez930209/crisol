"""Headless charts: render a :class:`~crisol.widgets.Plot` to PNG or SVG without a window.

The same ``PlotSpec`` drives the desktop plot, this module, and the host spec, so a
chart used in a report is identical to the one in the workbench.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any, Iterable, Mapping

from . import _native
from .widgets import Series


def _color(value: str | None) -> list[int] | None:
    if not value:
        return None
    text = value.lstrip("#")
    if len(text) == 6:
        text += "ff"
    if len(text) != 8:
        raise ValueError(f"color must be #RRGGBB or #RRGGBBAA, got {value!r}")
    try:
        return [int(text[index : index + 2], 16) for index in range(0, 8, 2)]
    except ValueError as error:
        raise ValueError(f"invalid color {value!r}") from error


def _series_spec(series: Series) -> dict[str, Any]:
    if not series.points:
        raise ValueError(f"series {series.name!r} has no points; headless plots do not resolve datasets")
    kind = series.style if series.style in {"line", "scatter", "area", "step", "bars"} else "line"
    return {
        "name": series.name,
        "kind": kind,
        "points": [list(point) for point in series.points],
        "color": _color(series.color),
        "width": series.width if series.width is not None else 1.5,
    }


class Chart:
    """A rendered-ready chart description with Jupyter representations."""

    def __init__(self, spec: Mapping[str, Any]) -> None:
        self.spec = dict(spec)

    def render(self, format: str = "png") -> bytes:
        """Render to ``png`` or ``svg`` and return the bytes."""
        if format not in {"png", "svg"}:
            raise ValueError("format must be 'png' or 'svg'")
        return _native.render_plot(json.dumps(self.spec), format)

    def png(self) -> bytes:
        """The PNG image."""
        return self.render("png")

    def svg(self) -> str:
        """The SVG document as text."""
        return self.render("svg").decode("utf-8")

    def save(self, path: str | Path) -> Path:
        """Write the chart, choosing the format from the file extension."""
        target = Path(path)
        data = self.render("svg" if target.suffix.lower() == ".svg" else "png")
        target.write_bytes(data)
        return target

    def _repr_png_(self) -> bytes:
        return self.png()

    def _repr_svg_(self) -> str:
        return self.svg()


def plot(
    *series: Series,
    title: str = "",
    x_label: str | None = None,
    y_label: str | None = None,
    width: int = 900,
    height: int = 600,
    x_scale: str = "linear",
    y_scale: str = "linear",
    legend: bool = True,
    grid: bool = True,
    x_range: tuple[float, float] | None = None,
    y_range: tuple[float, float] | None = None,
    theme: Mapping[str, Any] | None = None,
) -> Chart:
    """Build a headless chart from one or more :class:`~crisol.widgets.Series`.

    ``x_scale`` and ``y_scale`` are ``"linear"`` or ``"log10"``. The chart renders on
    demand with :meth:`Chart.png`, :meth:`Chart.svg`, or :meth:`Chart.save`.
    """
    if not series:
        raise ValueError("plot() needs at least one series")
    if width <= 0 or height <= 0:
        raise ValueError("width and height must be positive")
    spec: dict[str, Any] = {
        "version": 1,
        "title": title or None,
        "x_label": x_label,
        "y_label": y_label,
        "width": int(width),
        "height": int(height),
        "x_scale": x_scale,
        "y_scale": y_scale,
        "x_range": list(x_range) if x_range else None,
        "y_range": list(y_range) if y_range else None,
        "series": [_series_spec(item) for item in series],
        "legend": legend,
        "grid": grid,
        "theme": dict(theme) if theme else None,
    }
    return Chart(spec)
