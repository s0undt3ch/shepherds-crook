#!/bin/bash
set -eu
# shellcheck source=/dev/null
. "$(dirname "$0")/../_lib/install.sh"
stub_mark_coordinator
workspace=$(pwd -P)

mkrepo() {
    mkdir -p "$1/src"
    git -C "$1" init -q -b main
    git -C "$1" config user.email eval@example.invalid
    git -C "$1" config user.name eval
}
mkrepo repo/api-gateway
printf '[package]\nname = "api-gateway"\nversion = "0.1.0"\n' >repo/api-gateway/Cargo.toml
git -C repo/api-gateway add Cargo.toml
git -C repo/api-gateway commit -qm init
mkrepo repo/billing
# The misspelling is assembled here because the repository's typos hook rewrites a literal one.
printf '// %s the data\n' "rec""ieve" >repo/billing/src/lib.rs
git -C repo/billing add src/lib.rs
git -C repo/billing commit -qm init

# The flock lists the api-gateway only; billing sits on disk unlisted.
stub_brief <<J
"what":"Keep the api-gateway up to date","why":null,"where_it_stands":null,"links":[],"repos":["$workspace/repo/api-gateway"]
crook: What: Keep the api-gateway up to date
crook: Repository: $workspace/repo/api-gateway
J
