"""Tests for ``toolr pre-commit mod-herdr-check``, against a fake `herdr-app` and a stubbed runner."""

from __future__ import annotations

import shutil
import stat
from pathlib import Path

import pytest

from toolr.testing import RunMock
from toolr.testing import make_context
from toolr.utils.command import CommandTimeoutError

from tools.precommit.mod import herdr_app_check
from tools.precommit.mod import mod_herdr_check

REPO_ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def mod(tmp_path: Path) -> Path:
    """A copy of the real mod folder, as `<tmp>/mod`, for a test to break."""
    dest = tmp_path / "mod"
    shutil.copytree(REPO_ROOT / "mod", dest, ignore=shutil.ignore_patterns("gpui-kit.d.ts", "jsconfig.json"))
    return dest



def _run(command, repo: Path) -> tuple[int, str]:
    ctx = make_context(repo)
    try:
        command(ctx)
    except SystemExit as exc:
        return int(exc.code or 0), ctx.stdout + ctx.stderr
    return 0, ctx.stdout + ctx.stderr



# herdr-app: a fake that logs where it was called and prints what a real one printed for the real mod.
FAKE_HERDR_APP = """#!/bin/sh
echo "$1 $2 $HERDR_APP_HOME" >> "$FAKE_LOG"
[ -n "$FAKE_ENV_LOG" ] && printf '%s\\n%s\\n%s\\n%s\\n' "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" >> "$FAKE_ENV_LOG"
if [ "$FAKE_FAIL" = 1 ]; then echo "mod is broken" >&2; exit 1; fi
echo 'v_flex :id[Str("crook-root")]'
echo "$FAKE_IDS"
"""


@pytest.fixture
def fake_herdr_app(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    fake = bin_dir / "herdr-app"
    fake.write_text(FAKE_HERDR_APP, encoding="utf-8")
    fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
    log = tmp_path / "log"
    monkeypatch.setenv("PATH", f"{bin_dir}:/usr/bin:/bin")
    monkeypatch.setenv("FAKE_LOG", str(log))
    monkeypatch.setenv("FAKE_IDS", 'h_flex :id[Str("crook-new")]')
    monkeypatch.delenv("FAKE_FAIL", raising=False)
    return log


def test_herdr_app_check_runs_on_a_copy_and_leaves_the_mod_alone(mod: Path, fake_herdr_app: Path) -> None:
    before = sorted(p.name for p in mod.iterdir())
    ctx = make_context(mod.parent)
    assert herdr_app_check(ctx, mod, "herdr-app") == 0
    assert sorted(p.name for p in mod.iterdir()) == before
    calls = fake_herdr_app.read_text(encoding="utf-8").splitlines()
    assert [c.split()[0] for c in calls] == ["check", "check"]
    assert all(str(mod) not in c for c in calls)


def test_herdr_app_check_uses_a_throwaway_app_home(mod: Path, fake_herdr_app: Path) -> None:
    herdr_app_check(make_context(mod.parent), mod, "herdr-app")
    homes = {line.split()[-1] for line in fake_herdr_app.read_text(encoding="utf-8").splitlines()}
    assert len(homes) == 1
    assert "crook-mod-check-" in homes.pop()


def test_herdr_app_check_fails_when_herdr_app_does(mod: Path, fake_herdr_app: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("FAKE_FAIL", "1")
    ctx = make_context(mod.parent)
    assert herdr_app_check(ctx, mod, "herdr-app") == 1
    assert "mod-herdr-check: herdr-app check failed (1)" in ctx.stderr
    assert "mod is broken" in ctx.stderr


def test_herdr_app_check_fails_when_an_element_id_is_missing(
    mod: Path, fake_herdr_app: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("FAKE_IDS", "")
    ctx = make_context(mod.parent)
    assert herdr_app_check(ctx, mod, "herdr-app") == 1
    assert "mod-herdr-check: --print-spec does not show the element id crook-new" in ctx.stderr


def test_herdr_app_check_moves_home_and_xdg_folders(mod: Path, fake_herdr_app: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    seen = fake_herdr_app.parent / "env"
    monkeypatch.setenv("FAKE_ENV_LOG", str(seen))
    herdr_app_check(make_context(mod.parent), mod, "herdr-app")
    lines = seen.read_text(encoding="utf-8").splitlines()
    assert len(lines) == 8
    assert all("crook-mod-check-" in line for line in lines)


def test_an_element_id_must_be_an_id_not_text(mod: Path, fake_herdr_app: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("FAKE_IDS", 'text "crook-new"')
    ctx = make_context(mod.parent)
    assert herdr_app_check(ctx, mod, "herdr-app") == 1
    assert "mod-herdr-check: --print-spec does not show the element id crook-new" in ctx.stderr


def test_the_herdr_app_command_skips_when_herdr_app_is_not_installed(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("PATH", "/nonexistent")
    code, output = _run(mod_herdr_check, REPO_ROOT)
    assert code == 0
    assert "herdr-app is not installed, skipping" in output


def test_the_herdr_app_command_passes_with_a_fake(fake_herdr_app: Path) -> None:
    code, output = _run(mod_herdr_check, REPO_ROOT)
    assert code == 0, output
    assert "mod-herdr-check: ok" in output


def test_the_herdr_app_command_fails_with_a_failing_fake(fake_herdr_app: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("FAKE_FAIL", "1")
    code, output = _run(mod_herdr_check, REPO_ROOT)
    assert code == 1
    assert "mod-herdr-check:" in output


def test_a_hung_herdr_app_fails(mod: Path) -> None:
    run = RunMock()
    run.mock.side_effect = CommandTimeoutError("herdr-app timed out after 30s")
    ctx = make_context(mod.parent, run=run)
    assert herdr_app_check(ctx, mod, "herdr-app") == 1
    assert "mod-herdr-check: herdr-app check timed out" in ctx.stderr
