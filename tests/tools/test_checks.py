"""Tests for the helpers in ``tools/_checks.py``."""

from __future__ import annotations

from pathlib import Path

from toolr.testing import make_context

from tests.tools.logs import errors
from tools._checks import load_json


def test_a_json_file_loads(tmp_path: Path) -> None:
    path = tmp_path / "a.json"
    path.write_text('{"a": 1}', encoding="utf-8")
    assert load_json(make_context(tmp_path), "check", path) == ({"a": 1}, 0)


def test_a_file_that_is_not_there_is_reported_missing(tmp_path: Path) -> None:
    ctx = make_context(tmp_path)
    assert load_json(ctx, "check", tmp_path / "nope.json") == (None, 1)
    assert errors(ctx) == [f"check: {tmp_path / 'nope.json'}: missing"]


def test_a_file_that_cannot_be_read_is_reported_not_valid(tmp_path: Path) -> None:
    ctx = make_context(tmp_path)
    assert load_json(ctx, "check", tmp_path) == (None, 1)  # a folder: reading it is an OSError
    assert "not valid JSON" in ctx.stderr


def test_bytes_that_are_not_utf8_are_reported_not_valid(tmp_path: Path) -> None:
    path = tmp_path / "a.json"
    path.write_bytes(b"\xff\xfe{")
    ctx = make_context(tmp_path)
    assert load_json(ctx, "check", path) == (None, 1)
    assert "not valid JSON" in ctx.stderr
