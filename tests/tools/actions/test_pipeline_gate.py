"""Tests for the script of the ``pipeline-gate`` composite action."""

from __future__ import annotations

import json
import os
import re
import subprocess
import textwrap
from pathlib import Path

import pytest

ACTION = Path(__file__).resolve().parents[3] / ".github" / "actions" / "pipeline-gate" / "action.yml"


def _gate(needs: str) -> int:
    script = re.search(r"^      run: \|\n((?:        .*\n|\n)+)", ACTION.read_text(), re.MULTILINE)
    assert script, "no run block in the action"
    done = subprocess.run(
        ["bash", "-eo", "pipefail", "-c", textwrap.dedent(script.group(1))],
        env={**os.environ, "NEEDS_JSON": needs},
        capture_output=True,
        check=False,
    )
    return done.returncode


@pytest.mark.parametrize(
    ("result", "code"),
    [
        ("success", 0),
        ("skipped", 0),
        ("failure", 1),
        ("cancelled", 1),
        # No runner took the job: seen on run 47796740810.
        ("abandoned", 1),
        ("something-new", 1),
    ],
)
def test_only_success_and_skipped_pass(result: str, code: int) -> None:
    assert _gate(json.dumps({"a": {"result": "success"}, "b": {"result": result}})) == code


@pytest.mark.parametrize("needs", ["", "null", "{}"])
def test_no_needs_context_fails(needs: str) -> None:
    assert _gate(needs) == 1
