"""Tests for ``toolr pre-commit mod-check``: the real mod and deliberately broken copies."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

import pytest

from toolr.testing import make_context

from tools.precommit.mod import check_mod
from tools.precommit.mod import mod_check

REPO_ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def mod(tmp_path: Path) -> Path:
    """A copy of the real mod folder, as `<tmp>/mod`, for a test to break."""
    dest = tmp_path / "mod"
    shutil.copytree(REPO_ROOT / "mod", dest, ignore=shutil.ignore_patterns("gpui-kit.d.ts", "jsconfig.json"))
    return dest



def _mod_json(mod: Path) -> dict:
    return json.loads((mod / "mod.json").read_text(encoding="utf-8"))


def _write_mod_json(mod: Path, data: object) -> None:
    (mod / "mod.json").write_text(json.dumps(data), encoding="utf-8")


def _problems(mod: Path, needle: str) -> bool:
    ctx = make_context(mod.parent)
    return check_mod(ctx, mod) == 1 and needle in ctx.stderr


def test_the_real_mod_passes() -> None:
    ctx = make_context(REPO_ROOT)
    assert check_mod(ctx, REPO_ROOT / "mod") == 0
    assert ctx.stderr == ""


def test_a_missing_mod_folder_fails(tmp_path: Path) -> None:
    ctx = make_context(tmp_path)
    assert check_mod(ctx, tmp_path / "nope") == 1
    assert "mod-check: " in ctx.stderr
    assert "nope: not a folder" in ctx.stderr


def test_a_folder_without_scripts_fails(mod: Path) -> None:
    for script in mod.glob("*.js"):
        script.unlink()
    assert _problems(mod, "no .js files")


def test_mod_json_that_does_not_parse_fails(mod: Path) -> None:
    (mod / "mod.json").write_text("{", encoding="utf-8")
    assert _problems(mod, "not valid JSON")


def test_mod_json_that_is_not_an_object_fails(mod: Path) -> None:
    _write_mod_json(mod, [])
    assert _problems(mod, "must be a JSON object")


@pytest.mark.parametrize("key", ["place", "title", "overlay", "palette"])
def test_a_missing_top_level_field_fails(mod: Path, key: str) -> None:
    data = _mod_json(mod)
    del data[key]
    _write_mod_json(mod, data)
    assert _problems(mod, f"missing `{key}`")


@pytest.mark.parametrize("key", ["kind", "width", "height"])
def test_a_missing_overlay_field_fails(mod: Path, key: str) -> None:
    data = _mod_json(mod)
    del data["overlay"][key]
    _write_mod_json(mod, data)
    assert _problems(mod, f"overlay is missing `{key}`")


@pytest.mark.parametrize("key", ["title", "command", "args", "words"])
def test_a_missing_palette_field_fails(mod: Path, key: str) -> None:
    data = _mod_json(mod)
    del data["palette"][0][key]
    _write_mod_json(mod, data)
    assert _problems(mod, f"palette[0] is missing `{key}`")


@pytest.mark.parametrize(
    ("path", "value"),
    [
        (("title",), 3),
        (("overlay",), "dialog"),
        (("overlay", "width"), "560"),
        (("overlay", "height"), True),
        (("palette",), {}),
        (("palette", 0, "args"), []),
    ],
)
def test_a_wrong_type_fails(mod: Path, path: tuple, value: object) -> None:
    data = _mod_json(mod)
    node = data
    for key in path[:-1]:
        node = node[key]
    node[path[-1]] = value
    _write_mod_json(mod, data)
    assert _problems(mod, "must be a")


def test_an_empty_palette_fails(mod: Path) -> None:
    data = _mod_json(mod)
    data["palette"] = []
    _write_mod_json(mod, data)
    assert _problems(mod, "palette must not be empty")


def test_a_palette_entry_that_is_not_an_object_fails(mod: Path) -> None:
    data = _mod_json(mod)
    data["palette"] = ["x"]
    _write_mod_json(mod, data)
    assert _problems(mod, "palette[0] must be an object")


def test_a_missing_lib_fails(mod: Path) -> None:
    (mod / "lib.js").unlink()
    assert _problems(mod, "cannot be checked")


def _run(command, repo: Path) -> tuple[int, str]:
    ctx = make_context(repo)
    try:
        command(ctx)
    except SystemExit as exc:
        return int(exc.code or 0), ctx.stdout + ctx.stderr
    return 0, ctx.stdout + ctx.stderr



def test_the_command_passes_on_the_real_mod() -> None:
    code, output = _run(mod_check, REPO_ROOT)
    assert code == 0, output
    assert "mod-check: ok" in output


def test_the_command_fails_and_names_the_problem(mod: Path) -> None:
    (mod / "mod.json").write_text("{", encoding="utf-8")
    code, output = _run(mod_check, mod.parent)
    assert code == 1
    assert "mod-check:" in output
    assert "mod.json" in output
