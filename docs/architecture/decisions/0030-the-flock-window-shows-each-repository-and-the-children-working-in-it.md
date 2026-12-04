---
number: 30
title: The Flock window shows each repository and the children working in it
status: accepted
date: 2026-11-30
decision-makers:
- maintainer
links:
- target: 29
  kind: amends
- target: 31
  kind: amendedby
---

# The Flock window shows each repository and the children working in it

Amended by [0031](0031-the-flock-window-shows-each-child-s-branch-and-every-state-a-child-can-be-in.md): the branch
shows on each child row, not the repository row, and a child has eight states, not four.

## Context and problem statement

[0029](0029-each-flock-s-brief-links-and-repositories.md) gives each flock a brief, links and repositories. It shows
them in the Flocks dialog's Properties view, which is a form, and in the Flock window, which shows the focused
flock's brief, links and repositories as plain lists. Neither shows which children work in which repository, or how
far each has got. To see that, the maintainer runs `crook status` or asks the coordinator.

The maintainer's Loam tool shows a plot as a tree: each repository with its branch, and under it the sessions
working there. The maintainer asked for a view like that in crook, separate from Properties.

## Decision drivers

- Properties stays a form for editing. A live display of children does not belong in it.
- The maintainer sees, at a glance and without asking, which repository each child works in and whether it is
  working, blocked or done.
- No new data and no new command: `crook status --json` already reports each child's `repo`, `branch`, `state` and
  live terminal, and the flock's `repos`.
- herdr-app's own sidebars stay unforked ([0021](0021-show-flocks-with-herdr-apps-own-tree.md)).

## Considered options

- A tree in the Flock window, under the brief.
- A third view in the Flocks dialog.
- Children listed in Properties.

## Decision outcome

Chosen option: a tree in the Flock window, because the window is already the place the maintainer glances at while
working, and it follows the focused flock.

- The window keeps 0029's brief at the top: What, Why, the first lines of Where it stands, and the links.
- Below it, a tree:
  - One row per repository the flock lists, with the branch of its checkout when a child works there.
  - Under each repository, the children whose `repo` is that repository: name, model, and state (working,
    blocked, done, paused).
  - A repository a child uses that the flock does not list also gets a row, marked as not listed.
  - Children with no repository sit under a row for the flock's own folder.
- A listed repository with no children still shows, so the tree also shows where nothing happens yet.
- The window reads `crook status <slug> --json` as 0029 has it: on a space change and when the flock folder changes.
- Clicking a repository or a child does nothing new in this decision. Editing stays in Properties.

### Consequences

- Good, because the maintainer sees each child's place and progress without running a command or asking.
- Good, because it needs no new data, command or roster field.
- Bad, because the window grows taller with many children, and it floats over the terminals (0029).
- Bad, because a child's live state comes from hc through `crook status`, so the tree is only as fresh as the last
  read; a child that changes state without touching the flock folder shows late.

### Confirmation

- Mod unit tests: grouping children by repository, a child in an unlisted repository, children with no repository,
  and a listed repository with no children.
- In-app check: a flock with two repositories and three children shows each child under the right row, with its
  state.

## Pros and cons of the options

### A third view in the Flocks dialog

- Good, because it needs no window.
- Bad, because the dialog is modal: the maintainer cannot watch the tree while working.

### Children listed in Properties

- Good, because everything about a flock sits in one place.
- Bad, because it mixes a form with a live display, and rows change while the maintainer types.

## More information

- Freshness: children change state through hc, which the window does not watch. Whether to re-read on a timer, and
  how often, is left to the plan that builds this.
