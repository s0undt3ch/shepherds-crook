---
number: 31
title: The Flock window shows each child's branch and every state a child can be in
status: proposed
date: 2026-12-04
decision-makers:
- maintainer
links:
- target: 30
  kind: amends
---

# The Flock window shows each child's branch and every state a child can be in

## Context and problem statement

[0030](0030-the-flock-window-shows-each-repository-and-the-children-working-in-it.md) puts the branch on each
repository row and gives a child four states: working, blocked, done and paused. Building it showed both are wrong.
Each child works on a branch of its own, `crook/<slug>/<child>`, in its own worktree
([0023](0023-crook-manages-child-worktrees.md)), and `crook status --json` reports a `branch` per child and none for
a repository (`schema/status.schema.json`). hc reports five words for an agent, `idle`, `working`, `done`, `blocked`
and `error` (hc 0.1.23, `herdr-core --skill`), and a child's result can say `failed`. Four states hide some of these.
The maintainer ruled on both while the plan was revised (build log D142).

## Decision drivers

- Show what crook reports, without inventing a value for a row it has none for.
- A child that failed, errored or sits idle must not read as `working` or `done`.

## Considered options

- The branch on each child row, and every state a child can be in.
- 0030 as written: the branch on the repository row, and four states.

## Decision outcome

Chosen option: the branch on each child row, and every state a child can be in, because that is what crook and hc
report.

- A child row shows name, model, branch and state. The repository row shows the repository only.
- The states are 0030's four plus `failed`, `idle`, `error` and `stopped`. The first rule that applies wins:
  1. The roster says `done`: `done` or `failed` by the result, else `stopped`.
  2. The child has no live agent: `paused`.
  3. hc says `blocked` or `error`: shown as is.
  4. hc says `working`, or the terminal is live with no word: `working`.
  5. hc says `idle` or `done`: `done` or `failed` by the result, else `idle`.
  6. Any other word: shown as is.

Everything else in 0030 stands.

### Consequences

- Good, because each child row names the branch to review, and the tree matches `crook status`.
- Good, because a failed or erroring child stands out without asking the coordinator.
- Bad, because a child row is wider, and eight states take more to learn than four.

### Confirmation

- Mod unit tests in `tests/mod/lib.test.mjs`: `childState covers each rule` and the grouping tests of `flockTree`.
- The in-app check of 0030's plan (build log D141) showed idle, working, blocked, paused and stopped in the window.

## Pros and cons of the options

### 0030 as written

- Good, because a child row is shorter.
- Bad, because crook has no branch to show for a repository: its children each have a different one.
- Bad, because a failed, idle or erroring child would have to read as one of four states that say something else.

## More information

- [The flock-window-tree plan](../../plans/2026-12-03-flock-window-tree.md) built this; build log D142 records the
  rulings.
