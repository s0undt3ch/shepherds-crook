"""Tests for ``toolr ci targets`` in ``tools/ci.py``."""

from __future__ import annotations

import json
from collections.abc import Callable
from pathlib import Path

import pytest

from toolr.testing import make_command_result
from toolr.testing import make_context

from toolr.utils.command import CommandError

from tools.ci import _is_rust_path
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
    for name in ("GITHUB_EVENT_NAME", "GITHUB_EVENT_PATH", "GITHUB_STEP_SUMMARY"):
        monkeypatch.delenv(name, raising=False)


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
    earlier, line, macos = output.read_text().splitlines()
    assert macos == "run-macos=true"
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
        ("scripts/smoke-archive.sh", True),
        (".github/env", False),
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
        # All of it: the range is from the merge base, `-z` is what the parser splits on, and without
        # `--no-renames` a rename out of a Rust path lists only the new name.
        assert cmdline == ("git", "diff", "--name-only", "--no-renames", "-z", "b...h")
        return make_command_result(
            args=list(cmdline), stdout="\0".join(changed) + "\0", stderr="boom", returncode=returncode
        )

    return run


def _pull_request(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, labels: list[str]) -> None:
    event = tmp_path / "event.json"
    pr = {"labels": [{"name": name} for name in labels], "base": {"sha": "b"}, "head": {"sha": "h"}}
    event.write_text(json.dumps({"pull_request": pr}))
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))


@pytest.mark.parametrize(
    ("labels", "changed", "flag", "expected"),
    [
        (["ci:full-build"], ["README.md"], "true", PR_TARGETS),
        (["other"], ["README.md", ".github/workflows/ci.yml"], "false", TARGETS[:2]),
        ([], ["README.md", "src/hc.rs"], "true", PR_TARGETS),
    ],
)
def test_macos_on_pull_requests(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    labels: list[str],
    changed: list[str],
    flag: str,
    expected: list[dict[str, str]],
) -> None:
    _pull_request(tmp_path, monkeypatch, labels)
    output, summary = tmp_path / "output", tmp_path / "summary"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary))
    ctx = make_context(tmp_path, run=_git_stub(changed))
    targets(ctx)
    assert json.loads(ctx.stdout) == expected
    assert output.read_text().splitlines()[1] == f"run-macos={flag}"
    assert summary.read_text().startswith(f"macOS jobs: `{flag}`")


def _git_missing(cmdline: tuple[str, ...], **_kwargs: object) -> None:
    raise CommandError(make_command_result(args=list(cmdline), stderr="no git", returncode=127))


@pytest.mark.parametrize("run", [_git_stub([], returncode=128), _git_missing])
def test_macos_runs_when_the_diff_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, run: Callable[..., object]
) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    _pull_request(tmp_path, monkeypatch, [])
    ctx = make_context(tmp_path, run=run)
    targets(ctx)
    assert json.loads(ctx.stdout) == PR_TARGETS


@pytest.mark.parametrize("payload", [None, "not json", "{}"])
def test_macos_runs_without_a_readable_payload(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, payload: str | None
) -> None:
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    event = tmp_path / "event.json"
    if payload is not None:
        event.write_text(payload)
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    ctx = make_context(tmp_path)
    targets(ctx)
    assert json.loads(ctx.stdout) == PR_TARGETS
