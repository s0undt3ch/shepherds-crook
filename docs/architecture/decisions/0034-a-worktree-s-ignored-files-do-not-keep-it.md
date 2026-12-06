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

- Follow git: ignored files do not keep a worktree.
- Keep the current rule: any ignored file keeps it.

## Decision outcome

Chosen option: follow git.

A child's worktree is removable when all of these hold:

- It has no modified or staged tracked files.
- It has no untracked files that git does not ignore. A nested repository counts as untracked.
- Its branch is pushed or merged. This rule, and the checks on HEAD, an operation in progress and unpushed
  commits, stay as 0023 and the build have them.

Ignored files do not block removal. `git worktree remove` deletes them with the worktree.

The old rule's one argument is a child that keeps something precious in an ignored file, such as a `.env`. git
deletes those too, and the brief and the child skill already tell a child to commit its work.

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
untracked file next to it. crook needs no case where it differs from git, except the branch check, which git does
not make and which stays.

### Where the build child must change

- `src/git.rs`: `removal_blockers` drops `--ignored=matching` from its `git status` call, drops the `!!` branch
  and the `ignored_reason` function with `NAMED_IGNORED`, and fixes the doc comments of `removal_blockers` and
  `remove_worktree`, which name ignored files. It keeps `status.showUntrackedFiles=all`,
  `--untracked-files=all` and `--ignore-submodules=none`, so a nested repository still shows as `??`.
- `src/git/tests.rs`: the tests `ignored_files_keep_the_worktree_and_are_named` (line 443) and
  `many_ignored_files_are_named_three_at_a_time_with_a_count` (line 453) become tests that ignored files do not
  keep a worktree. Add tests for an ignored file inside an untracked folder, and for a nested repository.
- `plugin/skills/crook-coordinator/SKILL.md`, "Stop a child": the sentence "holds no uncommitted or ignored
  files" becomes "holds no modified tracked files and no untracked files that git does not ignore".
- `plugin/skills/crook-child/SKILL.md`, "Work in your folder": delete the bullet that says crook keeps the
  worktree for ignored files such as `target/`, and the matching advice to clean them.
- `docs/plans/build-log.md`: D23 is superseded by this ADR. The build child adds an entry for the change. This
  child did not edit the log, and no repository check demanded it.
- The messages in `src/cmd/mod.rs` (`retire_worktree`), `src/cmd/spawn.rs` and `src/cmd/close.rs` print the
  reasons from `git.rs`, so they need no change.

The `warning:` line stays for the reasons that remain: uncommitted changes, untracked files, HEAD off the branch,
an operation in progress, unpushed commits, a running terminal. Its text, `kept worktree <path>: <reasons>`, does
not change. The reason `ignored files present` no longer exists. The Flock window toast in `mod/` lists the
`kept worktree` lines as they come, so it needs no change.

### Consequences

- Good, because a child that ran tests or a build no longer leaves a kept worktree and a warning.
- Good, because crook's rule is git's rule plus the branch check, which is easy to state.
- Bad, because an ignored file that held something worth keeping is deleted with the worktree. git does the same.

### Confirmation

The tests listed above, run by the repository's checks. A `crook stop` on a worktree that holds only
`__pycache__/` removes it without a warning.

## Pros and cons of the options

### Keep the current rule

- Good, because nothing in an ignored file is lost by cleanup.
- Bad, because every build leaves ignored files, so most worktrees are kept and need hand cleanup.
- Bad, because it is a rule git does not have, with no reason beyond the `.env` case.

## More information

- Amends [0023](0023-crook-manages-child-worktrees.md), which has a note under its title. 0023's decision text is
  unchanged.
- The scratch tests ran on 2026-12-06 with git 2.56.1. Other git versions were not tried.
