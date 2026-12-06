"""Tests for CI's dev versions (D124), ported from ToolR's `tools/version.py`."""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path

import pytest
from packaging.version import Version
from toolr.testing import make_context
from toolr.types import ResolvedPath

from tools.release import PLUGIN_MANIFEST
from tools.release import TODAY_VERSION
from tools.release import bump
from tools.release import _cargo_version
from tools.release import _next_dev_version
from tools.release import _parse_release_version
from tools.release import compute_dev_version

GIT = ("git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false")


@pytest.fixture(autouse=True)
def _not_a_pull_request(monkeypatch: pytest.MonkeyPatch) -> None:
    """CI sets GITHUB_EVENT_NAME; only the pull-request test may see one."""
    monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)


def _git(repo: Path, *args: str) -> str:
    done = subprocess.run([*GIT, "-C", str(repo), *args], check=True, capture_output=True, text=True)  # noqa: S603
    return done.stdout.strip()


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    path = tmp_path / "repo"
    path.mkdir()
    _git(path, "init", "-q", "-b", "main")
    return path


def _commits(repo: Path, n: int) -> None:
    for _ in range(n):
        _git(repo, "commit", "-q", "--allow-empty", "-m", "fix: x")


def test_with_no_tag_the_base_is_the_dated_fallback_and_every_commit_counts(repo: Path) -> None:
    _commits(repo, 3)
    major, minor, _ = TODAY_VERSION.split(".")
    assert compute_dev_version(make_context(repo), repo) == f"{major}.{minor}.1-dev.3"


def test_after_a_final_tag_the_patch_goes_up(repo: Path) -> None:
    _commits(repo, 2)
    _git(repo, "tag", "v0.1.0")
    _commits(repo, 4)
    assert compute_dev_version(make_context(repo), repo) == "0.1.1-dev.4"


def test_after_a_release_candidate_the_candidate_goes_up(repo: Path) -> None:
    _commits(repo, 1)
    _git(repo, "tag", "v0.1.0-rc.1")
    _commits(repo, 2)
    assert compute_dev_version(make_context(repo), repo) == "0.1.0-rc.2.dev.2"


def test_a_pull_request_adds_the_short_sha(repo: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    _commits(repo, 1)
    _git(repo, "tag", "v0.1.0")
    _commits(repo, 1)
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    sha = _git(repo, "rev-parse", "--short", "HEAD")
    assert compute_dev_version(make_context(repo), repo) == f"0.1.1-dev.1+g{sha}"


def test_a_tag_that_is_not_a_release_fails(repo: Path) -> None:
    _commits(repo, 1)
    _git(repo, "tag", "v1.2.3.dev1")
    with pytest.raises(ValueError, match="not a release version"):
        compute_dev_version(make_context(repo), repo)


def test_a_tag_that_is_not_a_version_at_all_fails(repo: Path) -> None:
    _commits(repo, 1)
    _git(repo, "tag", "v1.2.3-foo")
    with pytest.raises(ValueError, match="'v1.2.3-foo' is not a valid version"):
        compute_dev_version(make_context(repo), repo)


def test_a_version_with_no_leading_digit_is_refused() -> None:
    with pytest.raises(ValueError, match="is not a valid version"):
        _parse_release_version("vv1.2.3")


@pytest.mark.parametrize(
    ("raw", "cargo"),
    [
        ("1.2.3", "1.2.3"),
        ("1.0.0rc1", "1.0.0-rc.1"),
        ("1.0.0a2.dev3", "1.0.0-alpha.2.dev.3"),
        ("1.2.3+gabc", "1.2.3+gabc"),
    ],
)
def test_the_cargo_form_of_a_version(raw: str, cargo: str) -> None:
    assert _cargo_version(Version(raw)) == cargo


def test_git_that_cannot_start_is_an_oserror(repo: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    empty = tmp_path / "empty-bin"
    empty.mkdir()
    monkeypatch.setenv("PATH", str(empty))
    with pytest.raises(OSError, match="git describe .* could not run"):
        compute_dev_version(make_context(repo), repo)


def test_bump_with_no_version_stops_when_the_tag_is_not_a_version(repo: Path, tmp_path: Path) -> None:
    _commits(repo, 1)
    _git(repo, "tag", "v1.2.3-foo")
    ctx = make_context(repo)
    with pytest.raises(SystemExit) as exc:
        bump(ctx, manifest=ResolvedPath(repo / "Cargo.toml"), plugin_manifest=ResolvedPath(tmp_path / "plugin.json"))
    assert exc.value.code == 1
    assert "is not a valid version" in ctx.stderr


@pytest.mark.skipif(shutil.which("cargo") is None, reason="cargo is not installed")
def test_bump_with_no_version_stamps_the_dev_version(repo: Path, tmp_path: Path) -> None:
    (repo / "src").mkdir()
    (repo / "src" / "lib.rs").write_text("")
    (repo / "Cargo.toml").write_text('[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=repo, check=True, capture_output=True)  # noqa: S607
    plugin = tmp_path / "plugin.json"
    shutil.copy(PLUGIN_MANIFEST, plugin)
    _git(repo, "add", ".")
    _commits(repo, 1)
    _git(repo, "tag", "v0.1.0")
    _commits(repo, 2)
    ctx = make_context(repo)
    bump(ctx, manifest=ResolvedPath(repo / "Cargo.toml"), plugin_manifest=ResolvedPath(plugin))
    assert ctx.stdout.strip().splitlines()[-1] == "0.1.1-dev.2"
    assert json.loads(plugin.read_text())["version"] == "0.1.1-dev.2"


def _precedence(version: str) -> tuple[tuple[int, ...], list[tuple[int, int | str]]]:
    """SemVer 2.0.0 section 11 for a pre-release: numbers by value and below words, words as text."""
    core, _, pre = version.partition("+")[0].partition("-")
    parts = [(0, int(p)) if p.isdigit() else (1, p) for p in pre.split(".")]
    return tuple(int(p) for p in core.split(".")), parts


@pytest.mark.parametrize("tag", ["v0.1.0-rc.1", "v0.1.0"])
def test_a_newer_dev_build_sorts_above_an_older_one_across_a_digit_boundary(tag: str) -> None:
    stamps = [_cargo_version(_next_dev_version(_parse_release_version(tag), n)) for n in (9, 10, 92, 99, 100, 140)]
    assert all(_precedence(a) < _precedence(b) for a, b in zip(stamps, stamps[1:])), stamps
