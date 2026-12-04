"""Read back what a toolr command logged through its test context."""

from __future__ import annotations

import re

from toolr.testing import ContextForTesting

# The console prefixes a log line with a time (blank when it repeats) and right-aligns the source location after it.
_FRAME = re.compile(r"^(?:\[[\d:]+\])?\s*(?P<message>.*?)\s+\S+\.py:\d+$")


def errors(ctx: ContextForTesting) -> list[str]:
    """The messages written to stderr, one per log line, without the time and source-location decoration."""
    out = []
    for line in ctx.stderr.splitlines():
        match = _FRAME.match(line)
        out.append(match["message"] if match else line)
    return out
