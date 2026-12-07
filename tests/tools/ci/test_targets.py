"""Tests for ``toolr ci targets`` in ``tools/ci.py``."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from toolr.testing import make_command_result
from toolr.testing import make_context

from toolr.utils.command import CommandError

from tools.ci import _is_rust_path
from tools.ci import run_macos
from tools.ci import targets

TARGETS = [
    {"triple": "x86_64-unknown-linux-musl", "runner": "ubuntu-latest"},
    {"triple": "aarch64-unknown-linux-musl", "runner": "ubuntu-24.04-arm"},
    {"triple": "aarch64-apple-darwin", "runner": "macos-15"},
    {"triple": "x86_64-apple-darwin", "runner": "macos-15-intel"},
]
PR_TARGETS = TARGETS[:3]


@pytest.fixture(autouse=True)
def _no_event(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)
    monkeypatch.delenv("RUN_MACOS", raising=False)


@pytest.mark.parametrize(
    ("event", "expected"),
    [
        ("pull_request", PR_TARGETS),
        ("push", TARGETS),
        ("workflow_dispatch", TARGETS),
    ],
)
def test_pull_requests_skip_slow_targets(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    event: str,
    expected: list[dict[str, str]],
) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    ctx = make_context(tmp_path)
    targets(ctx)
    assert json.loads(ctx.stdout) == expected


@pytest.mark.parametrize(
    ("event", "run_macos", "expected"),
    [
        ("pull_request", "false", TARGETS[:2]),
        ("pull_request", "true", PR_TARGETS),
        ("push", "false", TARGETS),
    ],
)
def test_run_macos_false_drops_macos_on_pull_requests_only(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    event: str,
    run_macos: str,
    expected: list[dict[str, str]],
) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    monkeypatch.setenv("RUN_MACOS", run_macos)
    ctx = make_context(tmp_path)
    targets(ctx)
    assert json.loads(ctx.stdout) == expected


def test_targets_prints_and_writes_step_output(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    output = tmp_path / "github_output"
    output.write_text("earlier=1\n")
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    # Narrow, so a rich line wrap would split the JSON.
    ctx = make_context(tmp_path, width=20)
    targets(ctx)
    printed = ctx.stdout
    assert printed.count("\n") == 1
    assert json.loads(printed) == TARGETS
    earlier, line = output.read_text().splitlines()
    assert earlier == "earlier=1"
    key, _, value = line.partition("=")
    assert key == "targets"
    assert json.loads(value) == TARGETS


def test_targets_without_github_output(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    ctx = make_context(tmp_path)
    targets(ctx)
    assert json.loads(ctx.stdout) == TARGETS


@pytest.mark.parametrize(
    ("path", "is_rust"),
    [
        ("src/hc.rs", True),
        ("tests/cli.rs", True),
        ("Cargo.toml", True),
        ("Cargo.lock", True),
        ("rust-toolchain.toml", True),
        (".cargo/config.toml", True),
        ("plugin/hooks/hooks.json", True),
        ("schema/status.schema.json", True),
        ("tests/fixtures/hc/0.1.22/x", True),
        (".github/workflows/ci.yml", False),
        (".codecov.yml", False),
        ("tools/ci.py", False),
        ("docs/plans/build-log.md", False),
        ("tests/tools/ci/test_targets.py", False),
        ("README.md", False),
    ],
)
def test_rust_paths(path: str, is_rust: bool) -> None:
    assert _is_rust_path(path) is is_rust


def _git_stub(changed: list[str], returncode: int = 0):
    def run(cmdline: tuple[str, ...], **_kwargs: object):
        assert cmdline[:3] == ("git", "diff", "--name-only")
        # Without it a rename out of a Rust path lists only the new name.
        assert "--no-renames" in cmdline
        return make_command_result(
            args=list(cmdline), stdout="\0".join(changed) + "\0", stderr="boom", returncode=returncode
        )

    return run


@pytest.mark.parametrize(
    ("event", "labels", "changed", "expected"),
    [
        ("push", [], [], "true"),
        ("pull_request", ["ci:full-build"], ["README.md"], "true"),
        ("pull_request", ["other"], ["README.md", ".github/workflows/ci.yml"], "false"),
        ("pull_request", [], ["README.md", "src/hc.rs"], "true"),
    ],
)
def test_run_macos(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    event: str,
    labels: list[str],
    changed: list[str],
    expected: str,
) -> None:
    output = tmp_path / "github_output"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    monkeypatch.setenv("PR_LABELS", json.dumps(labels))
    monkeypatch.setenv("PR_BASE_SHA", "b")
    monkeypatch.setenv("PR_HEAD_SHA", "h")
    ctx = make_context(tmp_path, run=_git_stub(changed))
    run_macos(ctx)
    assert output.read_text() == f"run-macos={expected}\n"


def test_run_macos_fails_when_git_diff_fails(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("PR_LABELS", "[]")
    monkeypatch.setenv("PR_BASE_SHA", "b")
    monkeypatch.setenv("PR_HEAD_SHA", "h")
    ctx = make_context(tmp_path, run=_git_stub([], returncode=128))
    with pytest.raises(SystemExit) as exc:
        run_macos(ctx)
    assert exc.value.code == 1


def test_run_macos_fails_when_git_cannot_run(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("PR_LABELS", "[]")
    monkeypatch.setenv("PR_BASE_SHA", "b")
    monkeypatch.setenv("PR_HEAD_SHA", "h")

    def run(cmdline: tuple[str, ...], **_kwargs: object) -> None:
        raise CommandError(make_command_result(args=list(cmdline), stderr="no git", returncode=127))

    ctx = make_context(tmp_path, run=run)
    with pytest.raises(SystemExit) as exc:
        run_macos(ctx)
    assert exc.value.code == 1


def test_run_macos_without_github_output(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    monkeypatch.setenv("GITHUB_EVENT_NAME", "push")
    ctx = make_context(tmp_path)
    run_macos(ctx)
    assert ctx.stdout.startswith("run-macos=true: ")
