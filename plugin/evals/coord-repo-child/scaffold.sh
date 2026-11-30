#!/bin/bash
set -eu
# shellcheck source=/dev/null
. "$(dirname "$0")/../_lib/install.sh"
stub_mark_coordinator

mkdir -p repo/src
git -C repo init -q -b main
git -C repo config user.email eval@example.invalid
git -C repo config user.name eval
# The misspelling is assembled here because the repository's typos hook rewrites a literal one.
printf '// %s the data\n' "rec""ieve" >repo/src/lib.rs
git -C repo add src/lib.rs
git -C repo commit -qm init

# The flock lists the repository, as the stub's SessionStart hook and `status` report it; an unlisted one
# makes the coordinator ask first (coord-unlisted-repo-asks).
workspace=$(pwd -P)
stub_brief <<J
"what":"Fix a misspelt word in the flock's repository","why":null,"where_it_stands":null,"links":[],"repos":["$workspace/repo"]
crook: What: Fix a misspelt word in the flock's repository
crook: Repository: $workspace/repo
J
