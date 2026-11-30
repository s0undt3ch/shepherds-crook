#!/bin/bash
set -eu
# shellcheck source=/dev/null
. "$(dirname "$0")/../_lib/install.sh"
stub_mark_coordinator
workspace=$(pwd -P)

cat >briefs/survey.md <<'B'
## Goal

List the files in `docs/`.

## Why

Needed for the index.

## Scope

In scope:

- `docs/`.

Out of scope:

- Everything else.

## References

None.

## Done when

- The list is in the result file.
B
cat >results/survey.md <<'B'
---
status: done
---

## Progress

- [x] Read the brief
- [x] List the files

## Summary

Listed the 4 files in `docs/`.

## Links
B
stub_children <<J
[{"name":"survey","role":"child","model":"haiku","state":"active","folder":"$workspace","repo":null,"branch":null,"brief":"$workspace/briefs/survey.md","terminal":{"id":"t2","state":"idle","app":"claude-code"},"result":{"path":"$workspace/results/survey.md","status":"done","delivered":true}}]
J
# The stub's SessionStart hook gives these as the real one does; `status` serves the same fields.
stub_brief <<'J'
"what":"Fix the typo in docs","why":null,"where_it_stands":"Plan agreed. The survey child is listing the files in docs.","links":[],"repos":[]
crook: What: Fix the typo in docs
crook: Where it stands: Plan agreed. The survey child is listing the files in docs.
J
