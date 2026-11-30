---
number: 29
title: Each flock's task, links and repositories
status: proposed
date: 2026-11-28
decision-makers:
- maintainer
links:
- target: 21
  kind: amends
- target: 24
  kind: amends
- target: 20
  kind: amends
---

# Each flock's task, links and repositories

## Context and problem statement

A flock today is a slug, a folder and a roster. Its task exists only in the coordinator's first prompt
(`src/launch.rs:250`), so nobody can see it or change it later. The flock has no record of the tickets, documents
and pull requests behind the work, or of the repositories the work touches. The coordinator has to be told these
things again in conversation.

The maintainer tried the Flocks dialog and then a throwaway sidebar panel in a sandbox herdr-app window (spike 29).
They asked for each flock to carry a task, links and repositories that they can edit and that the coordinator acts
on. They also asked to reach these from a space: edit the flock a space belongs to, add a space's repository to a
flock, and start a flock from a space.

[0021](0021-show-flocks-with-herdr-apps-own-tree.md) left "what the tree cannot show" to a later decision. This is
that decision.

## Decision drivers

- The coordinator knows the flock's task, links and repositories at every session start, and learns about a change
  while it runs.
- A repository named in conversation leads to a child working in that repository without the maintainer giving a
  path.
- Only crook writes `roster.json` ([0020](0020-mechanical-steps-run-through-crook.md)). The mod runs crook
  commands and nothing else.
- herdr-app's own sidebars, menus and layouts stay unforked (0021). Herdr's mods and layouts keep every change
  Herdr ships, with nothing for crook to rebuild.

## Considered options

- Properties in the existing Flocks dialog, reached from the command palette and opened on the focused space.
- A Flocks panel in the sidebar of a layout that crook builds on top of Herdr's `main`.
- Flock items in the Spaces sidebar's right-click menu.

## Decision outcome

Chosen option: properties in the Flocks dialog, opened on the focused space, because it is the only option that
needs no layout and no copy of a Herdr mod.

### The dialog and the palette

- The Flocks dialog (the `crook` mod) gains a Properties view for a flock: its task, links and repositories. It
  already lists every flock, paused ones included.
- The dialog reads the focused space with `focused()` when it opens:
  - In a flock's space (`crook-<slug>`), it opens on that flock's Properties.
  - In any other space whose folder is in a git working tree, it offers **New flock from this space**, with that
    repository filled in, and **Add this repository to a flock…**, which lists the flocks to pick from.
  - Elsewhere, it opens on the flock list, as today.
  - The list stays one key away from each of these views.
- It stays one palette entry, "Flocks", and one key. A palette entry can only run `mod.open {name}`, which passes no
  props (herdr-app `AGENTS.md:705`, `:929`), so three entries pointing at one mod could not tell the dialog which
  was chosen. A mod for each would add two mods for crook to ship and keep in step.
- The New flock view gets collapsed "Links" and "Repositories" sections under the task box, and grows taller to
  hold them.

### Properties

- **Task**: free text. `crook new --task` now stores it as well as passing it in the first prompt.
- **Links**: a label and a URL each. Clicking one opens it in the browser (`open` on macOS, `xdg-open` on Linux,
  through `exec`). crook does not copy links into the README; the coordinator decides that.
- **Repositories**: local folders, each the top of a git working tree. The dialog adds one with `pickFolder`.
  crook refuses a folder that is not a git working tree. Trust stays as
  [0013](0013-directory-access-through-trusted-roots.md) has it: a repository the maintainer has not trusted still
  asks once, in the child.

### Storage and the command

- `roster.json` gains `task` (string or null), `links` (a list of `{label, url}`) and `repos` (a list of absolute
  paths). This amends [0024](0024-flock-file-formats.md): the roster's `version` becomes 2, and crook reads a
  version 1 roster as having no task, links or repositories.
- A new command writes them: `crook edit <slug> [--task <text>] [--add-link <label> <url>] [--remove-link <url>]
  [--add-repo <path>] [--remove-repo <path>]`. `crook new` takes `--link` and `--repo`, repeatable. `crook status
  --json` reports all three. This amends 0020's command list.

### The coordinator

- The SessionStart hook adds the flock's current task, links and repositories to the coordinator's context at every
  session start: a first start, a resume, `/clear` and compaction.
- When `crook edit` changes anything while the coordinator is live, crook sends it one line: the flock's details
  changed, and it should read them with `crook status <slug> --json`. A blocked coordinator gets no line; it reads
  the change at its next session start. The skill treats this line as information, never as the maintainer's
  consent (build log D35).
- When the maintainer asks for work in a repository the flock lists, the coordinator spawns the child with
  `--repo` set to that repository, without asking for the path.
- When the maintainer names a repository the flock does not list, and the coordinator finds it on disk, it asks
  the maintainer whether to add it. Only on a yes typed in its own pane does it run `crook edit --add-repo`.

### Asking Herdr

Two small additions to herdr-app would let crook offer these actions where the maintainer looks for them, with no
fork:

- Palette entries that pass props to the mod they open, so one mod can offer several palette commands.
- Menu entries in `mod.json`, shaped like `palette` entries and named for a menu (`space`, `tab`, `pane`), with
  the right-clicked target added to what the mod receives.

crook asks for these upstream once the maintainer approves the request's text. Until Herdr ships them, the palette
and the dialog above are the only entry points.

### Consequences

- Good, because crook adds no layout, no second mod and nothing that falls behind a Herdr upgrade.
- Good, because the task, links and repositories survive `/clear`, compaction and resume, as roster data and
  through the hook.
- Good, because a repository becomes a name in conversation instead of a path the maintainer types.
- Bad, because paused flocks show only in the Flocks dialog, not in the sidebar.
- Bad, because reaching a flock or its properties takes a key and a choice instead of a click, and right-click on
  a space offers no crook items until Herdr adds menu entries.
- Bad, because it adds a command and a roster version for crook to maintain.
- Bad, because a nudge typed into the coordinator's pane lands in the middle of whatever the maintainer is typing
  there. Not checked yet.
- Bad, because the coordinator needs read access outside its folders to find a repository on disk. Under `default`
  permission mode each search may ask the maintainer.

### Confirmation

- Spike 29: a mod with `place` did not dock into the stock `main`. A throwaway panel with a Properties overlay
  rendered in a `main` clone, and `herdr-app check` passed it.
- Unit tests: the roster's version 2 fields, reading version 1, `crook edit` refusing a non-repository and an
  unknown flock, and the hook's context listing the three properties.
- Tier 2 e2e: the dialog opened in a flock's space shows its Properties, and opened in a repository's space offers
  New flock from this space and Add this repository. An edit reaches `crook status --json`.
- Tier 3 e2e: an edit while the coordinator is live delivers the nudge. A coordinator asked to work in a listed
  repository spawns a child with that `--repo`.
- To check before building: that `focused()` still names the space while the dialog is open over it, and what
  the nudge does while the maintainer is typing in the coordinator's pane.

## Pros and cons of the options

### A Flocks panel in a layout crook builds on top of `main`

- Good, because paused flocks stay in the sidebar, one click away.
- Bad, because a mod did not dock into the stock `main` (spike 29), so crook must build its own layout at setup,
  track Herdr's version, and ask for setup again after each Herdr upgrade.
- Bad, because a live flock shows twice, in the panel and in Spaces. The Spaces sidebar already shows every live
  flock with its status, repository, branch, ahead/behind and changes (herdr-app `AGENTS.md:968`).

### Flock items in the Spaces sidebar's right-click menu

- Good, because the actions sit on the space they act on.
- Bad, because there is no way to add them. The Spaces mod opens Herdr's `menu` mod on a right-click, and that mod
  lists fixed items (`mods/menu/main.js:65`). A layout can only choose the terminal menu ("Other menus are
  unchanged", `AGENTS.md:289`). Herdr puts back any edited shipped mod on the next start (`AGENTS.md:219`), and a
  clone "is yours and never updated" (`AGENTS.md:212`). crook would own copies of both mods and fall behind every
  Herdr release.

## More information

- [Spike 29](../research/2026-11-26-hc-herdr-app-spikes.md): the mod's dependencies in the app, the docking test and
  the throwaway panel.
- herdr-app's `AGENTS.md` and `mods/` are read from the app home (`~/.config/herdr-app/`); the line numbers are
  from herdr-app 0.1.18.
