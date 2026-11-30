---
number: 29
title: Each flock's brief, links and repositories
status: accepted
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
- target: 30
  kind: amendedby
---

# Each flock's brief, links and repositories

Amended by [0030](0030-the-flock-window-shows-each-repository-and-the-children-working-in-it.md) (proposed): the
Flock window adds a tree of the flock's repositories and the children working in each.

## Context and problem statement

A flock today is a slug, a folder and a roster. Its task exists only in the coordinator's first prompt
(`src/launch.rs:250`), so nobody can see it or change it later. Nothing records how far the work has got: a
coordinator after `/clear`, compaction or a resume has to rebuild that from its notes. The flock has no record of
the tickets, documents and pull requests behind the work, or of the repositories the work touches. The coordinator
has to be told these things again in conversation.

The maintainer tried the Flocks dialog and then a throwaway sidebar panel in a sandbox herdr-app window (spike 29).
They asked for each flock to carry a brief, links and repositories that they can edit and that the coordinator
acts on, and for the coordinator to keep the brief's "Where it stands" current as the work moves on. They also
asked to reach these from a space: edit the flock a space belongs to, add a space's repository to a flock, and
start a flock from a space.

[0021](0021-show-flocks-with-herdr-apps-own-tree.md) left "what the tree cannot show" to a later decision. This is
that decision.

## Decision drivers

- The coordinator knows the flock's brief, links and repositories at every session start, and learns about a
  change while it runs.
- Where the work stands survives `/clear`, compaction and resume, and the maintainer can read it without asking.
- A repository named in conversation leads to a child working in that repository without the maintainer giving a
  path.
- Only crook writes `roster.json` ([0020](0020-mechanical-steps-run-through-crook.md)). The mod runs crook
  commands and nothing else.
- herdr-app's own sidebars, menus and layouts stay unforked (0021). Herdr's mods and layouts keep every change
  Herdr ships, with nothing for crook to rebuild.
- crook depends on no other work tracker.

## Considered options

- Properties in the existing Flocks dialog, reached from the command palette and opened on the focused space.
- A Flocks panel in the sidebar of a layout that crook builds on top of Herdr's `main`.
- A Flock view in the right panel, next to Files and Changes.
- Flock items in the Spaces sidebar's right-click menu.

## Decision outcome

Chosen option: properties in the Flocks dialog, opened on the focused space, because it is the only option that
needs no layout and no copy of a Herdr mod.

### The brief

A flock's brief has three parts:

- **What**: what the work is. It replaces the task: `crook new --what` stores it and passes it in the first
  prompt. `--task` goes. Every caller ships in the same release as the binary (the mod, the e2e scripts, the
  skill and the shell completion), so they all move to `--what` in the same change.
- **Why**: why the work matters. Optional. `crook new --why` stores it and passes it in the first prompt.
- **Where it stands**: what is done, what is next, and what blocks the work. Empty at first. The coordinator keeps
  it current (see "The coordinator"), and the maintainer can edit it.

### Links and repositories

- **Links**: a label and a URL each. Clicking one opens it in the browser (`open` on macOS, `xdg-open` on Linux,
  through `exec`). crook does not copy links into the README; the coordinator decides that.
- **Repositories**: local folders, each the top of a git working tree. The dialog adds one with `pickFolder`.
  crook refuses a folder that is not a git working tree. Trust stays as
  [0013](0013-directory-access-through-trusted-roots.md) has it: a repository the maintainer has not trusted still
  asks once, in the child.

### The dialog and the palette

- The Flocks dialog (the `crook` mod) gains a Properties view for a flock: its brief, links and repositories. It
  already lists every flock, paused ones included. The list shows the first line of each flock's Where it stands.
- The dialog reads the focused space with `focused()` when it opens:
  - In a flock's space (`crook-<slug>`), it opens on that flock's Properties.
  - In any other space whose folder is in a git working tree, it offers **New flock from this space**, with that
    repository filled in, and **Add this repository to a flock…**, which lists the flocks to pick from.
  - Elsewhere, it opens on the flock list, as today.
  - The list stays one key away from each of these views.
- It stays one palette entry, "Flocks", and one key. A palette entry can only run `mod.open {name}`, which passes no
  props (herdr-app `AGENTS.md:705`, `:929`), so three entries pointing at one mod could not tell the dialog which
  was chosen. A mod for each would add two mods for crook to ship and keep in step.
- The New flock view has a What box and a Why box, and collapsed "Links" and "Repositories" sections under them.
  It grows taller to hold them.

### The Flock window

- A Flock window shows the focused flock's What, Why, Where it stands, links and repositories while the maintainer
  works. It follows `focused()`: in a flock's space it shows that flock, and redraws when the coordinator changes
  the brief. Elsewhere it shrinks to one line saying the space is not a flock.
- It is a herdr-app overlay of kind `window` with a `key` (`herdr.d.ts:419-433`): it stays open until closed,
  does not dim the app or take the keyboard, stays where the maintainer drags it, and reopens there on the next
  start. It needs no layout and no copy of a Herdr mod.
- The Flocks dialog, a key and the palette open it. A layout switch closes it, and it reopens when its layout shows
  again.

### Storage and the command

- `roster.json` gains `what`, `why` and `where_it_stands` (each a string or null), `links` (a list of
  `{label, url}`) and `repos` (a list of absolute paths). This amends [0024](0024-flock-file-formats.md): the
  roster's `version` becomes 2, and crook reads a version 1 roster as having none of them.
- A new command writes them: `crook edit <slug> [--what <text>] [--why <text>] [--where-it-stands <text>]
  [--add-link <label> <url>] [--remove-link <url>] [--add-repo <path>] [--remove-repo <path>]`. A text of `-`
  reads stdin. `crook new` takes `--what`, `--why`, `--link` and `--repo`, the last two repeatable. `crook status
  --json` reports all of them. This amends 0020's command list.
- Writes go through the roster's lock, and the last write wins. The nudge below makes the coordinator read the
  maintainer's change before its next write.

### The coordinator

- The SessionStart hook adds the flock's brief, links and repositories to the coordinator's context at every
  session start: a first start, a resume, `/clear` and compaction.
- The coordinator skill tells the coordinator to update Where it stands, with `crook edit --where-it-stands`, when
  the work moves on: after the maintainer agrees a plan, after it reads a child's result, when the work is
  blocked, and before the flock closes. It writes the whole text each time: done, next, blocked.
- When the maintainer changes anything through the dialog or `crook edit` while the coordinator is live, crook
  sends it one line: the flock's details changed, and it should read them with `crook status <slug> --json`. An
  edit the coordinator makes itself sends no line. A blocked coordinator gets no line; it reads the change at its
  next session start. The skill treats this line as information, never as the maintainer's consent (build log
  D35).
- When the maintainer asks for work in a repository the flock lists, the coordinator spawns the child with
  `--repo` set to that repository, without asking for the path.
- When the maintainer names a repository the flock does not list, and the coordinator finds it on disk, it asks
  the maintainer whether to add it. Only on a yes typed in its own pane does it run `crook edit --add-repo`.

### Asking Herdr

Two additions to herdr-app would put these where the maintainer looks for them, with no fork. Both are open
requests already:

- **Menu entries from mods**
  ([herdr-app#1596](https://github.com/herdrdev/herdr-app/issues/1596)): a `"menus"` list in `mod.json`, shaped
  like `"palette"`, with the right-clicked space passed to the mod it opens. Passing props through `mod.open`
  ([herdr-app#164](https://github.com/herdrdev/herdr-app/issues/164)) is one way to do that, and would also let
  separate palette entries open the dialog on different views. The Flocks dialog's space actions then move to the
  space menu.
- **A panel button from mods** ([herdr-app#246](https://github.com/herdrdev/herdr-app/issues/246)): a mod declares
  a button in `mod.json`, and Herdr's own tab bar and `main` layout show it in the right panel next to Files and
  Changes. The Flock window then moves there.

The maintainer adds the use case to both issues, without naming crook. Until Herdr ships them, the palette, the
dialog and the Flock window above are the only entry points.

### Consequences

- Good, because crook adds no layout, no second mod and nothing that falls behind a Herdr upgrade.
- Good, because the brief, links and repositories survive `/clear`, compaction and resume, as roster data and
  through the hook. A coordinator that lost its context starts from where the work stood.
- Good, because the maintainer reads where each flock stands in the Flocks list without asking a coordinator, and
  sees the focused flock's brief in the Flock window while working in it.
- Good, because a repository becomes a name in conversation instead of a path the maintainer types.
- Bad, because Where it stands is only as current as the coordinator keeps it. The skill asks for updates at set
  points; nothing enforces them.
- Bad, because paused flocks show only in the Flocks dialog, not in the sidebar.
- Bad, because reaching a flock or its properties takes a key and a choice instead of a click, and right-click on
  a space offers no crook items until Herdr adds menu entries.
- Bad, because the Flock window floats over the terminals instead of sitting in a column, until Herdr lets a mod
  into the right panel (herdr-app#246).
- Bad, because it adds a command and a roster version for crook to maintain.
- Bad, because a nudge typed into the coordinator's pane lands in the middle of whatever the maintainer is typing
  there. Not checked yet.
- Bad, because the coordinator needs read access outside its folders to find a repository on disk. Under `default`
  permission mode each search may ask the maintainer.

### Confirmation

- Spike 29: a mod with `place` did not dock into the stock `main`. A throwaway panel with a Properties overlay
  rendered in a `main` clone, and `herdr-app check` passed it.
- Unit tests: the roster's version 2 fields, reading version 1, `crook edit`
  refusing a non-repository and an unknown flock, a coordinator's own edit sending no nudge, and the hook's context
  listing the brief, links and repositories.
- Tier 2 e2e: the dialog opened in a flock's space shows its Properties, and opened in a repository's space offers
  New flock from this space and Add this repository. An edit reaches `crook status --json`, and the Flocks list
  shows the first line of Where it stands. The Flock window shows the focused flock, and a one-line notice in a
  space that is not a flock.
- Tier 3 e2e: an edit while the coordinator is live delivers the nudge. A coordinator asked to work in a listed
  repository spawns a child with that `--repo`. After a child's result, the coordinator updates Where it stands.
- To check before building: that `focused()` still names the space while the dialog is open over it, that a
  `window` overlay with a `key` reopens on the next start, and what the nudge does while the maintainer is typing
  in the coordinator's pane.

## Pros and cons of the options

### A Flocks panel in a layout crook builds on top of `main`

- Good, because paused flocks stay in the sidebar, one click away.
- Bad, because a mod did not dock into the stock `main` (spike 29), so crook must build its own layout at setup,
  track Herdr's version, and ask for setup again after each Herdr upgrade.
- Bad, because a live flock shows twice, in the panel and in Spaces. The Spaces sidebar already shows every live
  flock with its status, repository, branch, ahead/behind and changes (herdr-app `AGENTS.md:968`).

### A Flock view in the right panel, next to Files and Changes

- Good, because the brief would sit in a column beside the work, opened and closed like Files.
- Bad, because the right panel is a stack in `main` with only `files` and `changes` (`layouts/main.json`,
  `panel-body`), so adding a view needs a crook-built layout again.
- Bad, because the Files and Changes buttons are written into Herdr's `tabs` mod (`mods/tabs/main.js:151-152`),
  and `workspace.panels` only turns those two on or off (`:132`). A Flock button needs a copy of `tabs`.
- Bad, because `tabs` remembers the panel per space and, on a space switch, hides a panel whose view is not in
  `workspace.panels` (`:71`). Read from the code, not tried.

### Flock items in the Spaces sidebar's right-click menu

- Good, because the actions sit on the space they act on.
- Bad, because there is no way to add them. The Spaces mod opens Herdr's `menu` mod on a right-click, and that mod
  lists fixed items (`mods/menu/main.js:65`). A layout can only choose the terminal menu ("Other menus are
  unchanged", `AGENTS.md:289`). Herdr puts back any edited shipped mod on the next start (`AGENTS.md:219`), and
  "Clones are yours and never updated" (`AGENTS.md:212`). crook would own copies of both mods and fall behind every
  Herdr release.

## More information

- [Spike 29](../research/2026-11-26-hc-herdr-app-spikes.md): the mod's dependencies in the app, the docking test and
  the throwaway panel.
- herdr-app's `AGENTS.md` and `mods/` are read from the app home (`~/.config/herdr-app/`); the line numbers are
  from herdr-app 0.1.18.
- The brief's three parts follow the maintainer's Loam tool, whose plots have the same What, Why and Where it
  stands. crook reads nothing from Loam and does not need it.
