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

- Follow git, plus the branch check and a nested-repository check: ignored files do not keep a worktree, but a
  nested repository with work on no remote does.
- Follow git exactly, plus the branch check only.
- Keep the current rule: any ignored file keeps it.

## Decision outcome

Chosen option: follow git, plus the branch check and a nested-repository check. crook differs from git in these two
rules and no others. git's own further refusals, which crook cannot predict, are listed under "Where crook differs
from git".

A child's worktree is removable when all of these hold:

- It has no modified or staged tracked files.
- It has no untracked files that git does not ignore. A nested repository counts as untracked.
- Its branch is pushed or merged. This rule, and the checks on HEAD, an operation in progress and unpushed
  commits, stay as 0023 and the build have them.
- It holds no nested repository, anywhere under it, that has uncommitted changes or commits on no remote branch
  (the second deviation from git, after the branch check; see below).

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
- **Nested repositories inside ignored paths.** git does not look inside an ignored directory. A clone under an
  ignored `vendor/`, with an unpushed commit, makes `git status` print nothing, and `git worktree remove` deletes
  it (exit 0). The old rule kept the worktree for that, so the new one would lose work the old one saved. crook
  looks for them itself.
- **Refusals crook cannot predict (git's, not a crook rule).** git also refuses to remove a worktree that is
  locked, and one with an initialised submodule, even when clean ("fatal: working trees containing submodules
  cannot be moved or removed"), with exit 128. crook's checks give no reason for either, so `remove_worktree` runs
  `git worktree remove`, which fails, and crook keeps the worktree with git's own message (`src/git.rs`, the
  `Removal::Kept(vec![out.stderr.trim()…])` branch). Nothing changes there. The submodule refusal was run (see
  "Submodules"); the locked-worktree refusal was run by the reviewer of this pull request and not by this author.

### The nested-repository check

A nested repository is a directory under the worktree that holds a `.git` (a folder or a file), other than the
worktree's own and other than a submodule (below). The walk follows these rules:

- It does not follow symlinks.
- It never enters a `.git`.
- It stops at the first repository it finds on a path, so a repository inside another one is not examined.
- It skips the paths the index records as submodules (`git ls-files -s`, mode `160000`).
- A `.git` file counts, so a linked worktree under the worktree is found.

For each repository found, crook keeps the worktree when any of these holds:

- `git -C <path> status --porcelain --untracked-files=all` prints a line (changes or untracked files).
- `git -C <path> rev-list --branches --not --remotes -n1` prints a commit: a local branch has a commit that is on
  no remote branch. This is the test the existing code applies to the worktree's own branch.
- HEAD resolves (`rev-parse --verify -q HEAD`) and `git -C <path> rev-list HEAD --not --remotes -n1` prints a
  commit: a detached HEAD with commits on no remote branch.
- `git -C <path> stash list` prints a line.

**A failure keeps the worktree.** If crook cannot read a directory, cannot make sense of a `.git` file, or a
`git -C` call exits non-zero (for example "dubious ownership"), the worktree is kept and the reason says why. The
walk never skips what it cannot check, because a skip loses work silently.

**The warning.** Each reason is one line of text, because `mod/lib.js` (the `warnings` function) parses stderr line
by line and a second line would carry no `warning:` prefix. crook replaces a newline in a path or in git's message
with a space, and uses the first line of git's message. The reasons, with `<rel>` the path relative to the worktree:

- `nested repository <rel> has uncommitted changes` (the `status` test or the `stash list` test).
- `nested repository <rel> has commits on no remote branch` (either `rev-list` test).
- `nested repository <rel> could not be checked: <why>` (any failure above, including an unreadable directory,
  where `<rel>` is the directory).

Each reason sits in the same `warning:` line as the other reasons, joined with `; `. With many repositories the
line would not stay readable, so crook names the first three in walk order and adds one reason, `and <n> more
nested repositories`. This is the shape `NAMED_IGNORED` gave the old reason.

Seen in a scratch repository (git 2.56.1) with ignored `vendor/` holding ten repositories. `git status` in the
worktree printed nothing, and `git worktree remove` exited 0 and deleted all ten. The four tests, per repository
(the reviewer repeated them and added the `prune` row, which this author then reproduced):

| Nested repository | Test that fires |
| --- | --- |
| Clean clone | none (removable) |
| Clone with a local commit | both `rev-list` tests |
| Clone with a modified tracked file | `status` |
| Clone with an untracked file | `status` |
| `git init`, no commits | none (removable); HEAD does not resolve, so the HEAD test is skipped |
| `git init` with a commit, no remote | both `rev-list` tests |
| Clone, detached HEAD with a new commit | the HEAD test only |
| Clone with only a stash | `stash list` |
| Clone with a branch at a pushed commit | none (removable) |
| Clone with a branch pushed, then deleted on the remote, then `git fetch --prune` | both `rev-list` tests (kept) |
| Clone with a file ignored inside it | none (removable): its own ignored files follow the same rule |

The `prune` row is a false positive that fails safe: the branch was pushed, but its remote branch is gone, so its
tip is on no remote ref. crook keeps the worktree, and the reason says "on no remote branch", which is true.

Cost: the walk reads every directory entry in the worktree once, including `target/` and `node_modules/`, and runs
no git call except for the repositories it finds. A repository with more than a bare `git init` costs four git
calls. Measured by the reviewer of this pull request, on Linux: `find t -name .git -not -path '*/.git/*'` over
300,000 empty files in 300 directories on tmpfs took 0.027 s, and a Python `os.scandir` walk that skips symlinks
took 0.11 s. Not measured: a cold cache, a real disk, macOS, a real `node_modules/`. The walk runs only when
`crook stop` or `crook close` tries a removal, once per child.

Not covered: a bare repository (no `.git`, so no marker), a nested repository inside another nested repository
(the walk stops at the first; one hidden by the outer repository's own ignore rules, such as a clean clone
`vendor/x` whose `.git/info/exclude` lists an inner repository `in/` with an unpushed commit, is deleted unseen,
which the reviewer reproduced), and a symlink to a repository elsewhere (git and `remove` delete only the link, and
the target survives).

### Submodules

A git submodule is the one repository a child may have inside its worktree, because git itself flags its changes.
Tested in a scratch repository (git 2.56.1) with `git status --porcelain --untracked-files=all
--ignore-submodules=none`, which crook already runs:

| Submodule state | `git status` | `git worktree remove` |
| --- | --- | --- |
| Initialised, clean | no line | exit 128, "working trees containing submodules cannot be moved or removed" |
| A tracked file modified inside it | `M lib` | same refusal |
| A new commit inside it, not committed in the worktree | `M lib` | same refusal |
| An untracked file inside it | `M lib` | same refusal |
| A new commit pushed to the submodule's remote, pointer not committed | `M lib` | same refusal |
| Deinitialised with `submodule deinit -f` | no line | same refusal (the module folder stays under `.git`) |
| Never initialised (checked out, no `submodule update`) | no line | exit 0, deleted |

So git flags every kind of change inside a submodule as one `M` line, with no way to tell them apart (`M` sits in
the second column, the first is blank), and refuses removal for any initialised one. crook's nested-repository
walk skips the paths the index records as submodules (`git ls-files -s`, mode `160000`), so it never flags a
submodule twice or disagrees with git: the existing "uncommitted changes" reason covers its changes, and git's
refusal covers the rest.

Result: crook never removes a worktree that has an initialised submodule, so no work inside one is lost by crook.
The cost is the one already there today: such a worktree is always kept, with git's message, until the maintainer
removes it by hand. Work is lost only if the maintainer forces the removal (`git worktree remove --force --force`,
or deleting the folder). A commit inside a submodule that is on no remote, with the pointer committed in the
worktree, shows no `git status` line, and crook does not check it, because git's refusal keeps the worktree
anyway. A submodule that was never initialised holds nothing, so removal is safe.

### The child skill

A child never clones or initialises a repository inside its worktree. The one exception is a git submodule, whose
changes git itself flags. Scratch repositories and clones go in any folder outside the worktree, such as the
child's session scratchpad (the directory Claude Code names in the session's environment, which needs no
permission prompt); the repository's `CLAUDE.md` also allows `$TMPDIR/crook-e2e-*` folders. A clone there is
disposable, because a reboot or a cleanup can clear it. A child that has something that must outlive it asks the
maintainer through the question tool; anything kept belongs in the maintainer's own project folders, which the
coordinator adds to the flock with the maintainer's yes. The child skill says so, in the "Work in your folder"
list. This removes the case at its source; the check above catches the child that does it anyway.

### Where the build child must change

- `src/git.rs`, `removal_blockers`:
  - Remove `--ignored=matching` from the `git status` call.
  - Remove the `!l.starts_with("!!")` condition from the "uncommitted changes" test (line 186).
  - Remove the `!!` reason (lines 192 to 195), the `ignored_reason` function and `NAMED_IGNORED`.
  - Fix its doc comment, which names ignored files. The doc comment of `remove_worktree` is already true.
  - Keep `status.showUntrackedFiles=all`, `--untracked-files=all` and `--ignore-submodules=none`, so a nested
    repository that is not ignored still shows as `??`.
  - Add the nested-repository check above as new reasons, with a helper for the walk.
- `src/git/tests.rs`: the tests `ignored_files_keep_the_worktree_and_are_named` (line 443) and
  `many_ignored_files_are_named_three_at_a_time_with_a_count` (line 453) become tests that ignored files do not
  keep a worktree. Add tests for:
  - an ignored file inside an untracked folder, and an untracked nested repository;
  - one for each row of the nested-repository table, including a repository under an ignored `vendor/`;
  - the walk's own rules: a symlink to a repository is not followed; a `.git` is never entered; the walk stops at
    the first repository on a path; a submodule is skipped; a `.git` file (a linked worktree) is found; an unborn
    HEAD skips the HEAD test;
  - failure: an unreadable directory and a `git -C` call that fails each keep the worktree with a "could not be
    checked" reason;
  - the warning: one line per removal, a newline in a path becomes a space, and more than three repositories give
    three reasons and `and <n> more nested repositories`.
- `plugin/skills/crook-coordinator/SKILL.md`, "Stop a child": the sentence "holds no uncommitted or ignored
  files" becomes "holds no uncommitted changes and no untracked files that git does not ignore, and no nested
  repository with uncommitted changes or commits on no remote branch". "Uncommitted" keeps staged files in.
- `plugin/skills/crook-child/SKILL.md`, "Work in your folder": replace the bullet that says crook keeps the
  worktree for ignored files such as `target/` with: crook deletes ignored files with the worktree, so commit
  anything you need or write it outside the worktree. Add a bullet: never clone or initialise a repository
  inside your worktree, except a git submodule; put scratch repositories and clones in any folder outside it,
  such as your session scratchpad, and say they are disposable. A child with something that must outlive it asks
  the maintainer through the question tool.
- `docs/plans/build-log.md`: D23 is superseded by this ADR. The build child adds an entry for the change. This
  child did not edit the log, and no repository check demanded it.
- The messages in `src/cmd/mod.rs` (`retire_worktree`), `src/cmd/spawn.rs` and `src/cmd/close.rs` print the
  reasons from `git.rs`, so they need no change.

The `warning:` line stays for the reasons that remain: uncommitted changes, untracked files, HEAD off the branch,
an operation in progress, unpushed commits, a running terminal, and now a nested repository (the reasons above).
Its text, `kept worktree <path>: <reasons>`, does not change. The reason `ignored files present` no longer exists.
The Flock window toast in `mod/` lists the `kept worktree` lines as they come, so it needs no change.

### Consequences

- Good, because a child that ran tests or a build no longer leaves a kept worktree and a warning.
- Good, because crook's rule is git's rule plus two additions, the branch check and the nested-repository check,
  which are easy to state.
- Bad, because an ignored file that held something worth keeping is deleted with the worktree. git does the same.
- Bad, because crook walks the worktree on every removal, and the walk and its git calls are code git does not
  need.
- Bad, because a nested repository hidden inside another nested repository's own ignored path is still deleted
  unseen (see "Not covered").
- Bad, because a pushed branch whose remote branch was deleted keeps the worktree until the maintainer cleans it
  up.

### Confirmation

The tests listed above, run by the repository's checks: the ignored-file tests, the nested-repository table, the
walk's rules, the failure rules and the warning's shape. A `crook stop` on a worktree that holds only
`__pycache__/` removes it without a warning, and one that holds an ignored `vendor/` with an unpushed clone keeps
it with a warning that names the path.

## Pros and cons of the options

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
- The scratch tests ran on 2026-12-06 with git 2.56.1. Other git versions were not tried.
