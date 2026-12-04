"""Tests for ``toolr pre-commit mod-ast-grep``: the real mod, a planted violation, and the shim constant."""

from __future__ import annotations

import re
import shutil
from pathlib import Path

import pytest
from ruamel.yaml import YAML
from toolr.testing import RunMock
from toolr.testing import make_context
from toolr.utils.command import CommandError

from tools.precommit.mod import mod_ast_grep
from tools.precommit.plugin import SHIM

REPO_ROOT = Path(__file__).resolve().parents[4]


def test_the_shim_constant_matches_the_script_in_lib() -> None:
    assert f'exec {SHIM} "$@"' in (REPO_ROOT / "mod" / "lib.js").read_text(encoding="utf-8")


def test_the_shim_rule_holds_the_shim_constant() -> None:
    rule = YAML(typ="safe").load((REPO_ROOT / "tools" / "ast-grep" / "rules" / "shim-script-is-exact.yml").read_text(encoding="utf-8"))
    value = next(r["has"] for r in rule["rule"]["not"]["has"]["all"] if r["has"]["field"] == "value")
    assert re.fullmatch(value["regex"], f"'exec {SHIM} \"$@\"'")
    assert not re.fullmatch(value["regex"], f"'exec {SHIM} \"$@\" x'")


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    """A repository root holding copies of `mod/` and `tools/ast-grep/`, for a test to break."""
    root = tmp_path / "repo"
    shutil.copytree(REPO_ROOT / "mod", root / "mod", ignore=shutil.ignore_patterns("gpui-kit.d.ts", "jsconfig.json"))
    shutil.copytree(REPO_ROOT / "tools" / "ast-grep", root / "tools" / "ast-grep")
    return root


def _exit_code(ctx) -> int:
    try:
        mod_ast_grep(ctx)
    except SystemExit as exc:
        return int(exc.code or 0)
    return 0


def test_the_real_mod_passes() -> None:
    ctx = make_context(REPO_ROOT)
    assert _exit_code(ctx) == 0
    assert "mod-ast-grep: ok" in ctx.stderr


def test_a_planted_exec_of_crook_fails(repo: Path) -> None:
    with (repo / "mod" / "main.js").open("a", encoding="utf-8") as fh:
        fh.write('\nexec("crook", []);\n')
    ctx = make_context(repo)
    assert _exit_code(ctx) == 1
    assert "mod-ast-grep: ok" not in ctx.stderr


def test_a_missing_ast_grep_fails(repo: Path) -> None:
    run = RunMock()
    run.mock.side_effect = CommandError("no such program")
    ctx = make_context(repo, run=run)
    assert _exit_code(ctx) == 1
    assert "mod-ast-grep: ast-grep could not run" in ctx.stderr
