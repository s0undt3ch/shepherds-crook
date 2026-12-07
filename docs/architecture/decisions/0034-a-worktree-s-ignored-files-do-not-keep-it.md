---
number: 34
title: A worktree's ignored files do not keep it
status: accepted
date: 2026-12-06
decision-makers:
- maintainer
links:
- target: 23
  kind: amends
---

# A worktree's ignored files do not keep it

## Context and problem statement

[0023](0023-crook-manages-child-worktrees.md) says `crook stop` and `crook close` remove a worktree only when it
has no uncommitted changes and its branch is pushed or merged. The build went further: it also keeps a worktree
that holds any ignored file (D23 in [`docs/plans/build-log.md`](../../plans/build-log.md)), and the coordinator
skill states that as the rule. Every child that runs tests or a build leaves `__pycache__/`, `.pytest_cache/`,
`.coverage` or `target/` behind, all ignored. So crook keeps the worktree and prints a `warning:` line, and two
worktrees in the flock `2026-12-05-crook-dev` were kept for that reason alone. The maintainer decided on
2026-12-06 to follow git and to deviate only for a real reason.

## Decision drivers

- Follow git's own rule for removing a worktree, unless there is a real reason not to.
- A kept worktree needs a hand-made cleanup, so a warning that fires on every build is noise.
- Cleanup must never lose work that matters (0023).

## Considered options

- Follow git, plus the branch check and two filesystem checks before any git call in it: a worktree with a `.git` entry
  below its root, or with a root `.git` crook cannot vouch for, is kept.
- Follow git, plus the branch check, git tests inside each nested repository, and a guard against commands that git
  config can run.
- Follow git exactly, plus the branch check only.
- Keep the current rule: any ignored file keeps it.

## Decision outcome

Chosen option: follow git, plus the branch check and two filesystem checks. crook differs from git in these rules
and no others. git's own further refusals, which crook cannot predict, are listed under "Where crook differs from
git".

crook makes the two checks under "The filesystem checks" before any git call in a child's worktree. A worktree is
removable when both pass and all of these hold:

- It has no modified or staged tracked files.
- It has no untracked files that git does not ignore.
- Its branch is pushed or merged. This rule, and the checks on the worktree's top level, HEAD, an operation in
  progress and unpushed commits, stay as 0023 and the build have them.

`git worktree remove` is never forced.

Ignored files do not block removal. `git worktree remove` deletes them with the worktree. "Ignored" means ignored
by any source git reads: a `.gitignore`, `.git/info/exclude` (shared by every worktree of the repository) or the
global excludes file. A child can change every one of them: it can write `.git/info/exclude` from inside its
worktree, and a committed `.gitignore` change stops showing as a change once it is pushed. So an ignore pattern
protects nothing. The protection is the child-skill rule below: commit what you need, or write it outside the
worktree.

The old rule's one argument is a child that keeps something precious in an ignored file, such as a `.env`. git
deletes those too, and the brief and the child skill already tell a child to commit its work.
The child skill gains a sentence that says crook deletes ignored files with the worktree, so anything needed
must be committed or written outside it.

### What git does

Tested with git 2.56.1 in a scratch repository whose `.gitignore` held `__pycache__/`, `*.env` and `build/`. Each
case is a fresh worktree on its own branch, with the stated content, then `git worktree remove <path>` with no
`--force`.

| Case | `git worktree remove` | `git status --porcelain --untracked-files=all` |
| --- | --- | --- |
| Ignored `__pycache__/a.pyc` and `.env` | exit 0, deleted | no lines (with `--ignored`: `!!`) |
| Untracked `new.txt` | exit 128, kept: "contains modified or untracked files" | `?? new.txt` |
| Modified tracked file | exit 128, kept, same message | `M` in the second column, `tracked` |
| New file, staged | exit 128, kept, same message | `A  s.txt` |
| Ignored `d/build/o` inside a folder with untracked `d/a.txt` | exit 128, kept (for `d/a.txt`) | `?? d/a.txt` only |
| Ignored `d/build/o` in a folder with nothing else | exit 0, deleted | no lines |
| Nested repository (`git init`, no commits, one file) | exit 128, kept | `?? n/` |
| Empty nested repository (`git init` only) | exit 128, kept | `?? n2/` |

So git refuses for modified tracked files and for untracked files that are not ignored, nested repositories
included, and ignores the rest. An ignored file inside an untracked folder neither adds a reason nor hides the
untracked file next to it. Ignored by `.git/info/exclude` or by the global excludes file counts as ignored, the
same as a `.gitignore` entry.

### Where crook differs from git

- **The branch check.** git does not make it, and it stays (0023).
- **A `.git` entry below the worktree root.** git does not look inside an ignored directory. A clone under an
  ignored `vendor/`, with a commit that exists nowhere else, makes `git status` print nothing, and
  `git worktree remove` deletes it (exit 0). crook keeps the worktree instead.
- **The root `.git`.** crook keeps a worktree whose own `.git` does not lead to the `worktrees/` folder of the
  repository's common git directory.
- **Refusals crook cannot predict (git's, not a crook rule).** git refuses to remove a locked worktree ("fatal:
  cannot remove a locked working tree", two lines, exit 128), and one with a submodule that was initialised and then
  deinitialised ("fatal: working trees containing submodules cannot be moved or removed", exit 128). crook's checks
  give no reason for either, so `remove_worktree` runs `git worktree remove`, which fails, and crook keeps the
  worktree with git's own message.

### The filesystem checks

crook first asks the repository, not the child's worktree, where its common git directory is:
`git -C <repo> rev-parse --path-format=absolute --git-common-dir`. It then makes both checks with filesystem calls
only. When either fails, crook keeps the worktree, says why on one line and runs no git there. If the question to the
repository fails, crook keeps the worktree too.

1. **The root `.git`.** It must be a regular file, read without following a symlink. The path on its `gitdir:` line,
   canonicalised, must name a folder directly under `<common dir>/worktrees/`, canonicalised too. A relative
   `gitdir:` is resolved against the worktree's folder: with `worktree.useRelativePaths=true`, git writes one.
2. **No other `.git`.** No entry named `.git`, of any type (a folder, a file or a symlink), sits anywhere under the
   worktree other than at its root. This includes a submodule's. The walk does not follow symlinks and does not
   enter a `.git`. A directory it cannot read also keeps the worktree.

The common git directory is `<repo>/.git` only in a plain checkout. Tested, with the child's `gitdir:` in each case
directly under `<common dir>/worktrees/`:

| `--repo` is | Its `.git` | Common git directory |
| --- | --- | --- |
| A plain repository | a folder | `<repo>/.git` |
| A linked worktree | a file | the main repository's `.git` |
| A submodule | a file | `<superproject>/.git/modules/<name>` |
| A `--separate-git-dir` repository, or a linked worktree of one | a file | the separate folder |
| A linked worktree of a bare repository | a file | the bare folder |

The question must never be asked from inside the child's worktree: with its `.git` replaced by `git init`, it
answers with the child's own folder. With `--repo` a linked worktree, each of these failed check 1: the
child's `.git` replaced by `git init`; a `gitdir:` that names a git directory inside the worktree, directly, through a
look-alike `worktrees/` folder, through `..` from `<common dir>/worktrees/` or through a symlink; a symlinked
`.git`; the common directory itself; a folder one level too deep; a path that does not exist; and no `.git`.

What the checks stop, run against the `git status` call that `main` makes today:

| Layout, with a script in `core.fsmonitor` | `main` today | These checks |
| --- | --- | --- |
| The root `.git` replaced by `git init` | `rev-parse --show-toplevel` still prints the worktree, and `status` runs the script | check 1: `.git` is a directory |
| A submodule's `.git` file rewritten to point at a git directory inside the worktree | `status` runs the script | check 2: `lib/.git` |

An unreadable directory is not something git catches: with an ignored `vendor/locked` of mode `000`,
`git status` exited 0, and `git worktree remove` then failed with "failed to delete …: Directory not empty",
exit 255.

Check 1 does not prove that the folder named is this worktree's own. A `.git` file pointing at a sibling worktree's
folder passes both checks. The existing HEAD check then keeps it, because HEAD reads as the sibling's branch, and
`git worktree remove` itself refuses it ("does not point back to").

**The warning.** Each reason is one line of text, because `mod/lib.js` (the `warnings` function) parses stderr line
by line and a second line would carry no `warning:` prefix. crook replaces a newline in a path or in git's message
with a space. The new reasons, with `<path>` the worktree and `<rel>` a path relative to it:

- `<path> is not crook's worktree: crook did not check it` (check 1).
- `nested repository or submodule <rel>: crook does not look inside it` (check 2, with `<rel>` the directory that
  holds the `.git`).
- `could not read <rel>: crook does not know what it holds` (check 2, an unreadable directory).

Reasons are joined with `; `, so no reason holds one of its own. With many paths the line would not stay readable,
so crook sorts check 2's reasons by relative path (bytes), names the first three and adds one reason,
`and <n> more nested paths`, where `<n>` counts the reasons beyond the three. The same one-line rule covers the
reason for git's own refusal (`Removal::Kept(vec![out.stderr.trim()…])`).

A person attends to every kept worktree.

### Trust model

When it removes a worktree, crook does not run git on config that sits inside it. That is all it claims.

It does not defend against a child that can run commands, which is the maintainer's own user
([0006](0006-no-child-restrictions-initially.md): children have no permission rules). It does not defend against
config in the main repository's `.git`, which includes each worktree's `config.worktree`, or in the maintainer's
global config.

**After both checks pass, a file inside the worktree can still run.** It takes config outside the worktree that
names a path inside it, or a command that the worktree's own content selects. Tested with crook's calls, with both
checks passing:

| Config outside the worktree | The worktree holds | What ran |
| --- | --- | --- |
| Shared `core.fsmonitor=./fsm` | an executable `fsm` | `fsm`, at `git status` and at `git worktree remove` |
| Shared `core.hooksPath=hk` (relative) | `hk/post-index-change` | that hook, at `git status` and at `git worktree remove` |
| Global `filter.y.clean=./clean.sh` | `clean.sh`, a `.gitattributes` naming `y`, a tracked file with a new mtime | `clean.sh`, at `git status` |
| Global `filter.x.clean`, a command outside | a `.gitattributes` naming `x`, the same file | the maintainer's command, at `git status`, on a file the child chose |

A relative `include.path` in the shared config did not reach a file in the worktree, and a bare command name in
`core.fsmonitor` did not find one there. Other keys that take a command or a path were not tried. This is accepted:
crook keeps no list of git keys.

### Submodules

| Submodule in the worktree | `.git` under it | Outcome |
| --- | --- | --- |
| Initialised | a file | kept by check 2; git would refuse it too (exit 128) |
| Initialised, then `submodule deinit -f` | none | passes both checks; git refuses (exit 128) |
| Never initialised | none | passes both checks; git removes it (exit 0) |

A file written by hand into the folder of a never-initialised submodule shows in no `git status` line, ignored or
not, and `git worktree remove` deletes it. `main` does the same today, and crook does not check for it.

### The child skill

A child never clones or initialises a repository inside its worktree. The one exception is a git submodule, and an
initialised one keeps the worktree for the maintainer. Scratch repositories and clones go in any folder outside
the worktree, such as the child's session scratchpad (the directory Claude Code names in the session's environment,
which needs no permission prompt); the repository's `CLAUDE.md` also allows `$TMPDIR/crook-e2e-*` folders. A clone
there is disposable, because a reboot or a cleanup can clear it. A child that has something that must outlive it
asks the maintainer through the question tool; anything kept belongs in the maintainer's own project folders, which
the coordinator adds to the flock with the maintainer's yes. The child skill says so, in the "Work in your folder"
list. The rule now prevents a needless keep: check 2 keeps the worktree even for a clean clone.

Tools leave a `.git` inside a working tree too. Seen on 2026-12-07:

- Terraform 1.17.2, `terraform init` with a `git::` module source: `.terraform/modules/<name>/.git`.
- pip 26.2.2, `pip install -e git+…` into a `.venv` inside the tree: `.venv/src/<name>/.git`.

Left none in the same test: a non-editable `pip install git+…`, `uv pip install git+…` (uv 0.13.10), `npm install
git+file://…` (npm 11.21.3), `uv init sub` and `cargo new sub` (cargo 1.100.1). Other tools were not tried.

### Where the build child must change

- `src/git.rs`, `removal_blockers`:
  - First ask `repo` for its common git directory, with `rev-parse --path-format=absolute --git-common-dir` run in
    `repo`. Then make the two filesystem checks, before the `rev-parse --show-toplevel` call. If either gives a
    reason, return the reasons and run no git in the worktree. Put the walk in a helper that runs no git.
  - Remove `--ignored=matching` from the `git status` call.
  - Remove the `!l.starts_with("!!")` condition from the "uncommitted changes" test.
  - Remove the `!!` reason, the `ignored_reason` function and `NAMED_IGNORED`.
  - Fix its doc comment, which names ignored files. The doc comment of `remove_worktree` is already true.
  - Replace newlines with spaces in the reason that wraps git's stderr in `remove_worktree`.
  - Keep `status.showUntrackedFiles=all`, `--untracked-files=all` and `--ignore-submodules=none`.
- `src/cmd/mod.rs`, `retire_worktree`: replace newlines with spaces in the `Err` branch (`kept worktree …: could
  not check it: {e}`), where a failing git call can print several lines.
- `src/git/tests.rs`: the tests `ignored_files_keep_the_worktree_and_are_named` and
  `many_ignored_files_are_named_three_at_a_time_with_a_count` become tests that ignored files do not keep a
  worktree. Add tests for:
  - an ignored file inside an untracked folder, and an untracked nested repository;
  - check 1: a missing `.git`, a `.git` folder, a symlinked `.git`, a file with no `gitdir:` line, and a `gitdir:`
    outside `<common dir>/worktrees/` or deeper than one level below it each keep the worktree; a relative `gitdir:`
    passes; so does the worktree of a plain repository, a linked worktree, a submodule and a `--separate-git-dir`
    repository;
  - check 2: a clean clone under an ignored `vendor/`; a `.git` that is a folder, a file and a symlink; an
    initialised submodule; an unreadable directory; a symlink to a repository is not followed; a never-initialised
    submodule does not keep the worktree;
  - no git runs with the worktree as its folder when either check fails (assert on the runner's calls);
  - the warning: one line per removal; a newline in a path or in git's two-line locked-worktree message becomes a
    space, and so does one in the `Err` branch of `retire_worktree`; more than three paths give three reasons sorted
    by relative path and `and <n> more nested paths`.
- `plugin/skills/crook-coordinator/SKILL.md`, "Stop a child": the sentence "holds no uncommitted or ignored
  files" becomes "holds no uncommitted changes, no untracked files that git does not ignore and no `.git` below its
  root, and its own `.git` still points into the repository". "Uncommitted" keeps staged files in.
- `plugin/skills/crook-child/SKILL.md`, "Work in your folder": replace the bullet that says crook keeps the
  worktree for ignored files such as `target/` with: crook deletes ignored files with the worktree, so commit
  anything you need or write it outside the worktree. Add a bullet: never clone or initialise a repository
  inside your worktree, except a git submodule; put scratch repositories and clones in any folder
  outside it, such as your session scratchpad, and say they are disposable. A child with something that must
  outlive it asks the maintainer through the question tool.
- `docs/plans/build-log.md`: D23 is superseded by this ADR. The build child adds an entry for the change. This
  child did not edit the log, and no repository check demanded it.
- The messages in `src/cmd/mod.rs` (`retire_worktree`), `src/cmd/spawn.rs` and `src/cmd/close.rs` print the
  reasons from `git.rs`, so they need no change.

The `warning:` line stays for the reasons that remain: uncommitted changes, untracked files, HEAD off the branch,
an operation in progress, unpushed commits, a running terminal, and now the three new reasons above.
Its text, `kept worktree <path>: <reasons>`, does not change. The reason `ignored files present` no longer exists.
The Flock window toast in `mod/` lists the `kept worktree` lines as they come, so it needs no change.

### Consequences

- Good, because a child that ran tests or a build no longer leaves a kept worktree and a warning.
- Good, because the added checks run no git and keep no list of git config keys.
- Good, because the two layouts in the table under "The filesystem checks" no longer run their script.
- Bad, because an ignored file that held something worth keeping is deleted with the worktree. git does the same.
- Bad, because any `.git` below the root keeps the worktree, even a clean clone that a tool made, such as the
  Terraform and pip cases under "The child skill". The maintainer cleans these by hand.
- Bad, because a worktree with an initialised submodule is always kept.
- Bad, because the checks see only entries named `.git`. A bare repository under an ignored path, with a commit that
  exists nowhere else, is deleted (tested, exit 0). A symlink to a repository elsewhere loses only the link.
- Bad, because config outside the worktree can still run a file inside it (see "Trust model").
- Bad, because crook reads every directory in the worktree on each removal.

### Confirmation

The tests listed above, run by the repository's checks. A `crook stop` on a worktree that holds only
`__pycache__/` removes it without a warning, and one that holds an ignored `vendor/` clone keeps it with a warning
that names the path.

## Pros and cons of the options

### Git tests in nested repositories and a guard against config commands

This was this ADR's first form, accepted on 2026-12-06. The maintainer rejected it on 2026-12-07.

- Good, because a clean clone does not keep the worktree.
- Bad, because the guard is a list of git config keys. Three independent reviews of its build
  ([pull request 21](https://github.com/s0undt3ch/shepherds-crook/pull/21)) each found one more way in, and the
  maintainer judged it over-engineered.
- Bad, because running git inside a nested repository reads that repository's config. `main` does not do that: with
  a script in the `core.fsmonitor` of a repository under an ignored `vendor/`, none of `main`'s calls ran it.

### Follow git exactly, plus the branch check only

- Good, because it is the simplest rule and has no walk.
- Bad, because a clone with unpushed commits under an ignored `vendor/` is deleted unseen, which the old rule
  caught. Losing work like that is what the maintainer's "deviate only when there is a real reason" allows a
  deviation for.

### Keep the current rule

- Good, because nothing in an ignored file is lost by cleanup.
- Bad, because every build leaves ignored files, so most worktrees are kept and need hand cleanup.
- Bad, because it is a rule git does not have, with no reason beyond the `.env` case.

## More information

- Amends [0023](0023-crook-manages-child-worktrees.md), which has a note under its title. 0023's decision text is
  unchanged.
- Changed on 2026-12-07, as the maintainer decided: two filesystem checks replace the git tests inside nested
  repositories and the requirement to neutralise commands that git runs from configuration.
- The scratch tests ran on 2026-12-06 and 2026-12-07 with git 2.56.1 on Linux, the later ones with a scratch
  `HOME`. Other git versions and macOS were not tried. In particular, the walk's match on the name `.git` was not
  tried on a case-insensitive file system.
- The walk's cost: a reviewer measured `find` over 300,000 empty files on tmpfs at 0.027 s. Not measured: a cold
  cache, a real disk, macOS, a real `node_modules/`.
