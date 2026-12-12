"""The workbook viewer keeps every cell where the sheet has it."""

from __future__ import annotations

import pytest

from x11 import TARGET, assert_same, same

openpyxl = pytest.importorskip("openpyxl")


def shown(screen, directory, cells, label):
    directory.mkdir()
    book = openpyxl.Workbook()
    for address, value in cells.items():
        book.active[address] = value
    book.save(directory / "book.xlsx")
    program = screen.start([str(TARGET / "examples" / "viewer"), "book.xlsx"], cwd=directory)
    image = screen.settled(label)
    screen.stop(program)
    return image


def test_a_sheet_that_starts_late_is_not_shifted_to_a1(screen, artifacts, tmp_path):
    cells = {"B3": "name", "C4": 7}
    late = shown(screen, tmp_path / "late", cells, "excel-late")
    # The same sheet with a blank (one space) in A1, which pins the used range there.
    anchored = shown(screen, tmp_path / "anchored", {"A1": " ", **cells}, "excel-anchored")
    moved = shown(screen, tmp_path / "moved", {"A1": "name", "B2": 7}, "excel-moved")
    assert_same(late, anchored, artifacts, "excel")
    assert not same(late, moved), "the check must see where the cells are"
