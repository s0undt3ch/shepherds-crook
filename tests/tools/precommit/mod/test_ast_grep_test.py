"""Tests for ``toolr pre-commit ast-grep-test``: the real rule tests, and a program that cannot start."""

from __future__ import annotations

from pathlib import Path

from toolr.testing import RunMock
from toolr.testing import make_context
from toolr.utils.command import CommandError

from tools.precommit.mod import ast_grep_test

REPO_ROOT = Path(__file__).resolve().parents[4]


def _exit_code(ctx) -> int:
    try:
        ast_grep_test(ctx)
    except SystemExit as exc:
        return int(exc.code or 0)
    return 0


def test_the_real_rule_tests_pass() -> None:
    ctx = make_context(REPO_ROOT)
    assert _exit_code(ctx) == 0
    assert "ast-grep-test: ok" in ctx.stderr


def test_a_missing_ast_grep_fails(tmp_path: Path) -> None:
    run = RunMock()
    run.mock.side_effect = CommandError("no such program")
    ctx = make_context(tmp_path, run=run)
    assert _exit_code(ctx) == 1
    assert "ast-grep-test: ast-grep could not run" in ctx.stderr
