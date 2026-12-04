"""Tests for ``toolr pre-commit mod-syntax``: the real mod, a script with a syntax error, and a missing node."""

from __future__ import annotations

from pathlib import Path

from toolr.testing import RunMock
from toolr.testing import make_context
from toolr.utils.command import CommandError

from tools.precommit.mod import mod_syntax

REPO_ROOT = Path(__file__).resolve().parents[4]


def _exit_code(ctx, *files: Path) -> int:
    try:
        mod_syntax(ctx, *files)
    except SystemExit as exc:
        return int(exc.code or 0)
    return 0


def test_the_real_mod_passes() -> None:
    ctx = make_context(REPO_ROOT)
    assert _exit_code(ctx) == 0
    assert "mod-syntax: ok" in ctx.stderr


def test_the_files_given_are_the_ones_checked(tmp_path: Path) -> None:
    good = tmp_path / "good.js"
    good.write_text("export const a = 1;\n", encoding="utf-8")
    ctx = make_context(tmp_path)
    assert _exit_code(ctx, good) == 0


def test_a_syntax_error_fails_and_names_the_file(tmp_path: Path) -> None:
    bad = tmp_path / "bad.js"
    bad.write_text("export const = ;\n", encoding="utf-8")
    ctx = make_context(tmp_path)
    assert _exit_code(ctx, bad) == 1
    assert f"mod-syntax: {bad}: node --check failed" in ctx.stderr


def test_a_folder_without_scripts_fails(tmp_path: Path) -> None:
    ctx = make_context(tmp_path)
    assert _exit_code(ctx) == 1
    assert "mod-syntax: no .js files to check" in ctx.stderr


def test_a_missing_node_fails(tmp_path: Path) -> None:
    script = tmp_path / "a.js"
    script.write_text("export {};\n", encoding="utf-8")
    run = RunMock()
    run.mock.side_effect = CommandError("no such program")
    ctx = make_context(tmp_path, run=run)
    assert _exit_code(ctx, script) == 1
    assert "mod-syntax: node could not run" in ctx.stderr
