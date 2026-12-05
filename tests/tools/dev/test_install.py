"""Tests for ``toolr dev install``, with every program it runs answered by a fake runner."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from toolr.testing import RunMock
from toolr.testing import make_command_result
from toolr.testing import make_context

import tools.dev
from tools.dev import install

VERSION = "0.1.0-rc.2.dev5"
TOOL = "packslip:github.com/s0undt3ch/shepherds-crook"


class FakePrograms:
    """Answers each `ctx.run` call by its program and records the call with its working folder."""

    def __init__(self, shim: Path, *, tag: str = "v0.1.0-rc.1", reshim_makes_shim: bool = True) -> None:
        self.shim = shim
        self.tag = tag
        self.reshim_makes_shim = reshim_makes_shim
        self.calls: list[tuple[tuple[str, ...], Path | None]] = []

    def __call__(self, cmdline: tuple[str, ...], *, cwd: Path | None = None, **_: object):
        self.calls.append((cmdline, cwd))
        if cmdline[:2] == ("git", "describe"):
            return make_command_result(stdout=f"{self.tag}\n" if self.tag else "", returncode=0 if self.tag else 128)
        if cmdline[0] == "rustc":
            return make_command_result(stdout="rustc 1.100.1\nhost: aarch64-apple-darwin\n")
        if cmdline == ("mise", "reshim") and self.reshim_makes_shim:
            self.shim.parent.mkdir(parents=True, exist_ok=True)
            self.shim.write_text("#!/bin/sh\n")
        return make_command_result()

    def programs(self) -> list[tuple[str, ...]]:
        return [cmdline for cmdline, _ in self.calls]


@pytest.fixture
def home(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    home = tmp_path / "home"
    home.mkdir()
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("XDG_DATA_HOME", str(home / "data"))
    monkeypatch.setenv("MISE_DATA_DIR", str(home / "mise"))
    monkeypatch.setattr(tools.dev.shutil, "which", lambda name: f"/usr/bin/{name}")
    monkeypatch.setattr(tools.dev, "compute_dev_version", lambda ctx, repo: VERSION)

    def stage(ctx, root, binary, out, *, version, triple):
        folder = out / f"crook-{version}-{triple}"
        (folder / "plugin" / ".claude-plugin").mkdir(parents=True)
        (folder / "plugin" / ".claude-plugin" / "plugin.json").write_text('{"name": "crook", "version": "0.0.0-dev"}')
        (folder / "crook").write_text("binary")
        return folder

    monkeypatch.setattr(tools.dev, "stage_archive_folder", stage)
    return home


def _run(repo: Path, fake: FakePrograms) -> tuple[int, str]:
    run = RunMock()
    run.mock.side_effect = fake
    ctx = make_context(repo, run=run)
    try:
        install(ctx)
    except SystemExit as exc:
        return int(exc.code or 0), ctx.stderr
    return 0, ctx.stderr


def test_builds_links_and_sets_up_from_home(tmp_path: Path, home: Path) -> None:
    shim = home / "mise" / "shims" / "crook"
    fake = FakePrograms(shim)
    code, out = _run(tmp_path, fake)
    assert code == 0, out
    dest = home / "data" / "crook" / "dev" / VERSION
    assert fake.programs()[-6:] == [
        ("mise", "install", f"{TOOL}@0.1.0-rc.1"),
        ("mise", "link", "--force", f"{TOOL}@{VERSION}", str(dest)),
        ("mise", "use", "--global", f"{TOOL}@{VERSION}"),
        ("mise", "reshim"),
        (str(shim), "setup"),
        (str(shim), "doctor"),
    ]
    assert ("cargo", "build", "--release") in fake.programs()
    assert all(cwd == home for cmdline, cwd in fake.calls if cmdline[0] in ("mise", str(shim)))
    assert json.loads((dest / "plugin" / ".claude-plugin" / "plugin.json").read_text())["version"] == VERSION


def test_a_second_run_replaces_the_folder(tmp_path: Path, home: Path) -> None:
    stale = home / "data" / "crook" / "dev" / VERSION / "stale"
    stale.parent.mkdir(parents=True)
    stale.write_text("old")
    code, out = _run(tmp_path, FakePrograms(home / "mise" / "shims" / "crook"))
    assert code == 0, out
    assert not stale.exists()


def test_no_release_tag_stops_before_building(tmp_path: Path, home: Path) -> None:
    fake = FakePrograms(home / "mise" / "shims" / "crook", tag="")
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert "git fetch --tags" in out
    assert not any(cmdline[0] in ("cargo", "mise") for cmdline in fake.programs())


def test_no_shim_fails_before_setup(tmp_path: Path, home: Path) -> None:
    shim = home / "mise" / "shims" / "crook"
    fake = FakePrograms(shim, reshim_makes_shim=False)
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert "mise made no shim" in out
    assert (str(shim), "setup") not in fake.programs()


def test_no_mise_fails_first(tmp_path: Path, home: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(tools.dev.shutil, "which", lambda name: None)
    fake = FakePrograms(home / "mise" / "shims" / "crook")
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert "mise is not on PATH" in out
    assert fake.calls == []
