"""
Helpers shared by the check commands in `tools/ci.py` and `tools/precommit/`.
"""

from __future__ import annotations

import json
from pathlib import Path

from toolr import Context


def report(ctx: Context, check: str, message: str) -> int:
    """Report one problem and return the exit code that says so."""
    ctx.error(f"{check}: {message}", markup=False)
    return 1


def load_json(ctx: Context, check: str, path: Path) -> tuple[object | None, int]:
    """The parsed file, or None with a reported problem, and the exit code."""
    try:
        return json.loads(path.read_text(encoding="utf-8")), 0
    except FileNotFoundError:
        return None, report(ctx, check, f"{path}: missing")
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        return None, report(ctx, check, f"{path}: not valid JSON ({exc})")
