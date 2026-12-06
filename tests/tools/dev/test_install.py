"""Tests for ``toolr dev install``, with every program it runs answered by a fake runner."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from toolr.testing import RunMock
from toolr.testing import make_command_result
from toolr.testing import make_context
from toolr.utils.command import CommandError

import tools.dev
from tools.dev import install

VERSION = "0.1.0-rc.2.dev5"
TOOL = "packslip:github.com/s0undt3ch/shepherds-crook"


class FakePrograms:
    """Answers each `ctx.run` call by its program and records the call with its working folder."""

    def __init__(
        self,
        shim: Path,
        *,
        tag: str = "v0.1.0-rc.1",
        reshim_makes_shim: bool = True,
        fail: tuple[str, ...] = (),
        cannot_start: tuple[str, ...] = (),
        rustc_out: str = "rustc 1.100.1\nhost: aarch64-apple-darwin\n",
    ) -> None:
        self.shim = shim
        self.fail = fail
        self.cannot_start = cannot_start
        self.rustc_out = rustc_out
        self.tag = tag
        self.reshim_makes_shim = reshim_makes_shim
        self.calls: list[tuple[tuple[str, ...], Path | None]] = []

    def __call__(self, cmdline: tuple[str, ...], *, cwd: Path | None = None, **_: object):
        self.calls.append((cmdline, cwd))
        if self.cannot_start and cmdline[: len(self.cannot_start)] == self.cannot_start:
            raise CommandError("no such program")
        if self.fail and cmdline[: len(self.fail)] == self.fail:
            return make_command_result(stdout="out text", stderr="err text", returncode=7)
        if cmdline[:2] == ("git", "describe"):
            return make_command_result(stdout=f"{self.tag}\n" if self.tag else "", returncode=0 if self.tag else 128)
        if cmdline[0] == "rustc":
            return make_command_result(stdout=self.rustc_out)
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


def _plugin_json_without_a_version(ctx, root, binary, out, *, version, triple):
    folder = out / f"crook-{version}-{triple}"
    (folder / "plugin" / ".claude-plugin").mkdir(parents=True)
    (folder / "plugin" / ".claude-plugin" / "plugin.json").write_text('{"name": "crook"}')
    return folder


@pytest.mark.parametrize(
    ("kwargs", "message"),
    [
        ({"cannot_start": ("git", "describe")}, "git could not run"),
        ({"fail": ("git", "describe")}, "git fetch --tags"),
        ({"cannot_start": ("rustc",)}, "rustc could not run"),
        ({"fail": ("rustc",)}, "rustc -vV failed (7): out texterr text"),
        ({"rustc_out": "rustc 1.100.1\n"}, "rustc -vV printed no host triple"),
        ({"cannot_start": ("cargo",)}, "cargo could not run"),
        ({"fail": ("cargo", "build")}, "cargo build --release failed (7)"),
        ({"cannot_start": ("mise", "install")}, "mise could not run"),
        ({"fail": ("mise", "use")}, "mise use --global"),
    ],
)
def test_a_failing_program_stops_the_install_with_its_reason(
    tmp_path: Path, home: Path, kwargs: dict, message: str
) -> None:
    fake = FakePrograms(home / "mise" / "shims" / "crook", **kwargs)
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert message in out
    assert (str(fake.shim), "setup") not in fake.programs()


@pytest.mark.parametrize("failing", ["setup", "doctor"])
def test_a_failing_setup_or_doctor_is_the_exit_code(tmp_path: Path, home: Path, failing: str) -> None:
    shim = home / "mise" / "shims" / "crook"
    fake = FakePrograms(shim, fail=(str(shim), failing))
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert f"{shim} {failing} failed (7)" in out
    assert ((str(shim), "doctor") in fake.programs()) == (failing == "doctor")
    assert "is installed in" not in out


def test_a_dev_version_that_cannot_be_worked_out_stops_before_building(
    tmp_path: Path, home: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def refuse(ctx, repo):
        raise ValueError("'v1.2.3.dev1' is not a release version")

    monkeypatch.setattr(tools.dev, "compute_dev_version", refuse)
    fake = FakePrograms(home / "mise" / "shims" / "crook")
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert "could not work out the dev version" in out
    assert not any(cmdline[0] == "cargo" for cmdline in fake.programs())


def test_a_plugin_json_that_cannot_be_stamped_leaves_the_destination_alone(
    tmp_path: Path, home: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(tools.dev, "stage_archive_folder", _plugin_json_without_a_version)
    keep = home / "data" / "crook" / "dev" / VERSION / "keep"
    keep.parent.mkdir(parents=True)
    keep.write_text("old")
    fake = FakePrograms(home / "mise" / "shims" / "crook")
    code, out = _run(tmp_path, fake)
    assert code == 1
    assert "could not stage the install" in out
    assert keep.read_text() == "old"
    assert not any(cmdline[0] == "mise" for cmdline in fake.programs())


def test_a_relative_data_home_is_ignored(home: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("XDG_DATA_HOME", "relative/data")
    monkeypatch.delenv("MISE_DATA_DIR")
    assert tools.dev.data_home() == home / ".local" / "share"
    assert tools.dev.mise_shim() == home / ".local" / "share" / "mise" / "shims" / "crook"
