# Plan: the Flock window's repository tree

This plan builds [ADR 0030](../architecture/decisions/0030-the-flock-window-shows-each-repository-and-the-children-working-in-it.md)
in the mod. Its task ids start with `W`. Nothing changes in the binary, the plugin, the schema or the e2e scripts.

## Goal

The Flock window shows, under the brief, one row per repository with the children working in it, each with its
model, branch and state, and keeps each child's state live without a timer.

## Scope and non-goals

In scope:

- `mod/lib.js`: read each flock's children from `crook status --json`, work out each child's state word, and group
  the children into the tree's rows (0030 "Decision outcome").
- `mod/main.js`: the window reads `crook status <slug> --json`, draws the tree in place of its flat Repositories
  list, cuts Where it stands short, and shows hc's error (0030 "Decision outcome").
- The in-app check (0030 "Confirmation").

Non-goals:

- No new `crook` command, flag, roster field or `status --json` field (0030 "Decision drivers").
- Nothing in the Flocks dialog or Properties changes (0030 "Decision drivers").
- Clicking a repository or child row does nothing (0030 "Decision outcome", last bullet).
- No timer re-read of `crook status` (see "Decisions this plan makes").
- No `git` call from the mod: it runs crook commands only, plus `open`/`xdg-open` for a link (0029).
- No change to the coordinator skill for hc's `error` status: that is separate work.

## Sources

ADR 0030, ADR 0029 and the [flock-brief plan](2026-11-30-flock-brief.md) (F5.5 built the window). Spike 30 of the
[spike report](../architecture/research/2026-11-26-hc-herdr-app-spikes.md). herdr-app 0.1.20's `herdr.d.ts` and
`AGENTS.md`, read from the app home, and hc 0.1.23's manual (`herdr-core --skill`), all read on 2026-12-03. The
adversarial review of this plan's first draft (Opus, 2026-12-03).

## Facts that shape the design

Each was read on 2026-12-03.

- `status --json` already gives each child `name`, `role`, `model`, `state` (`active` or `done`), `folder`, `repo`
  (path or null), `branch` (or null), `terminal` (`{id, state, app}` or null) and `result.status` (`working`,
  `done`, `failed`, `unreadable`, `missing`) (`schema/status.schema.json`, `src/cmd/status.rs:238-262`).
  `terminal.state` is hc's word, or `live` before the program reports one. hc's words are `idle`, `working`,
  `done`, `blocked` and `error` (hc manual, "Status, recovery, and cleanup").
- `crook status <slug> --json` reports one flock, and fails with `no flock named …` for an unknown slug
  (`src/cmd/status.rs:36-39`, `src/cmd/mod.rs:182-192`). Each read runs one `hc get` per live terminal of the flocks
  it covers (`src/cmd/status.rs:144`).
- `parseStatus` drops every child today (`mod/lib.js`, `parseStatus`).
- A child's repository is `git rev-parse --show-toplevel`'s answer (`src/cmd/spawn.rs:55-58`), which the review
  found prints the resolved path, as the flock's canonical repositories do (flock-brief plan, R17). `samePath` in
  `lib.js` also covers `/var` against `/private/var` and a trailing slash.
- Each child with a repository works in its own worktree, `<repo>/.worktrees/<slug>-<child>`, on the branch
  `crook/<slug>/<child>` (ADR 0023, `src/names.rs`, `branch`; seen in W0). `status --json` gives no branch for the
  repository's own checkout.
- A child's terminal carries the labels `crook.flock=<slug>` and `crook.child=<name>`, and no `herdr.*` label
  (`src/names.rs:119-125`). A coordinator's carries `crook.flock` and `herdr.space` (`src/names.rs`).
- herdr's `terminals()` lists every core terminal "as `hc ls --json` describes it", with `labels`, `state`,
  `program` and `status` as a plain word (`herdr.d.ts:263-270`). W0 recorded real entries
  (`tests/mod/fixtures/terminals.json`, D140): a child with no `herdr.*` label is listed, with `state: "live"`,
  `program.agent: true`, its labels, and `status` equal to the word it reports (`idle`, `working`, `blocked`,
  `error` were seen). A killed child drops out of the list, and `crook status` then gives it `terminal: null`.
- `render` runs again "whenever Herdr's live data changes (spaces, agents, terminals, focus, theme, shared state).
  Don't poll those." (herdr-app `AGENTS.md:1264-1266`). `liveFlocks` already reads `terminals()` this way.
- `watchFolder` on macOS and Windows watches the folder recursively (herdr-app `AGENTS.md:1461-1466`). A spawn or
  stop rewrites `roster.json` and a result lands in the flock's `results/` folder, so both wake the window. A child
  with no repository works inside the flock folder (`src/cmd/spawn.rs:60`), so every file it writes wakes it too.
- After an app restart, `focused()` is null in `init` and `cwd` is null in the first render (spike 30).
- The theme names `working`, `blocked`, `done`, `idle` and `unknown` colours (`herdr.d.ts:373`). Elements have
  `truncate()` and `text_ellipsis_start()` (`mod/gpui-kit.d.ts:19157`).
- The window is 380 wide with a scrolling body capped at 560 high (`mod/main.js`, `renderWindow`).
- The tier 2 stub `claude` reports `idle` at start and whatever word the harness writes to
  `<run>/claude-calls/<session id>.state` (`scripts/e2e/stubs/claude:9`, `:61-80`). That file is outside the flock
  folder.

## Decisions this plan makes

0030 leaves these open. The two marked "maintainer" were put to the maintainer on 2026-12-03.

- **Freshness, without a timer.** A child's state comes from herdr's live `terminals()`, read in `render`, so the
  window redraws the moment an agent's state changes. `crook status <slug> --json` is still read on a space change
  and when the flock folder changes, which covers new, stopped and finished children. This answers 0030's "More
  information" question: the only change no file shows is an agent's state, and herdr pushes that.
- **Which source decides a child's liveness.** When `terminals()` holds any terminal labelled `crook.flock=<slug>`,
  herdr sees this flock's core, and only `terminals()` decides: a child with no live agent terminal there has
  none. When it holds none (the first render after a restart, or the app watching another core), the child's
  `terminal.state` from the last `crook status` read decides. Without this split, a child that died would keep the
  last read's `working`, since nothing in the flock folder changes when it dies.
- **State words** (maintainer: 0030's four, plus `failed`, `idle`, `error` and `stopped`). One per child, by the first
  rule that applies:
  1. The roster says `done`: `done` if the result says `done`, `failed` if it says `failed`, else `stopped`.
  2. No live agent terminal: `paused`.
  3. The live status is `blocked`: `blocked`. `error`: `error`.
  4. `working`, `live`, or no status yet: `working`.
  5. `idle`, or herdr's `done` (finished while nobody looked): `done` if the result says `done`, `failed` if it says
     `failed`, else `idle`.
  6. Any other word: that word, unchanged, so a new hc word shows rather than hides.
- **The branch goes on each child's row** (maintainer). Each child has its own worktree branch (0023), so a
  repository row with two children has two branches, and `status --json` gives none for the repository's own
  checkout.
- **Row order.** Listed repositories in the flock's order, then unlisted ones in the order their first child
  appears, then the flock folder's row, shown only when a child has no repository. Children keep the roster's
  order inside a row. Stopped and done children stay in the tree.
- **Row text.** A repository row is its folder name, then its full path, dim and cut at the start so its end shows.
  An unlisted one adds `not listed`. The folder row reads `flock folder`. A child row is `name · model · branch`
  (branch left out when null), cut at the end, with the state word at the right, never cut.
- **Colours.** The theme's `working`, `blocked` and `idle` for those words; `blocked` also for `error` and `failed`;
  `idle` for `paused` and `stopped`; `t.muted` for `done`, not the theme's `done`, which herdr uses for "finished
  while you weren't looking"; `unknown` for any other word.
- **Where it stands** shows at most three non-blank lines and 280 characters, then `…`. The coordinator writes it
  as one long line (spike 31), so a line cap alone would not keep it short.
- **The window reads one flock.** A space whose id starts with `crook-` reads `crook status <slug> --json` for the
  rest of the id. Any other space shows `This space is not a flock.` with no read, and so does a read that fails
  with `no flock named`, or that finds the flock closed; neither is retried. Other read errors show and are retried
  every 10 s, as today. A wake while a read runs asks
  for one more read after it, never a second one at once, and reads start at least one second apart.
- **hc down.** When the read has `hc_error`, the window shows `hc: <error>` above the tree, as the dialog does.
- **Nothing to show.** No repositories and no children: `No repositories or children yet.` in place of the tree.
- **Known gap:** a child whose `--repo` is a linked worktree or a submodule of a listed repository gets its own
  `not listed` row, because the mod compares paths and runs no `git`.

## Review focus

The inputs most likely to bite, and the task whose tests pin each one:

1. A child whose agent died with nothing in the flock folder changing: it reads `paused`, not the last read's
   `working`. W1.
2. A resumed child with two terminals carrying its labels, one a restored bare shell: the live agent terminal
   decides. W1.
3. `terminals()` with nothing for this flock: each child falls back to `crook status`'s `terminal`. W1.
4. A child's `repo` spelled differently from the listed path: it groups under the listed row. W1.
5. A status from an older crook, or a hand-broken one, with `children` missing, not a list, or holding entries
   without a `name`: no children, bad entries dropped, nothing thrown. W1.

## Milestones

### W0 A real `terminals()` entry

- What: in the sandbox app (see "The sandbox" below), with one flock and one live child, a throwaway probe mod
  writes `JSON.stringify(terminals())` to a file in the run. Record the coordinator's and the child's entries,
  then set the child's stub state to `working`, `blocked` and `error` in turn and record its `status` each time.
  Then kill the child through `hc.sh` and record what is left.
- Files: `docs/plans/build-log.md` (the entries, with the probe's method), `tests/mod/fixtures/terminals.json`
  (the recorded entries, with run paths replaced by `/run`).
- ADRs: 0030 "Confirmation".
- Done when: the fixture is committed. If the child's entry lacks `program.agent === true` or its `status`, stop:
  the liveness rule needs another key, and W1's `childTerminals` changes to match before it is built.
- Done by the controller, not a subagent: it drives the sandbox app.

### W1 Pure logic

- What, in `mod/lib.js`:
  - `parseStatus` keeps each flock's `children` as `{ name, model, state, repo, branch, terminal, result }`: `name`
    a non-empty string (else the child is dropped); `model` and `state` a string, else `""`; `repo` and `branch` a
    string or null; `terminal` `{ state }` when it is an object with a string `state`, else null; `result` the
    `result.status` string, else `"missing"`. `children` that is not a list parses as `[]`. It also keeps
    `hcError` as today.
  - `childTerminals(terminals, slug)`: `{ seen, live }`. `seen` is true when any terminal's labels hold
    `crook.flock === slug`. `live` is a `Map` from child name to status word, for terminals with
    `state === "live"`, `program?.agent === true`, `crook.flock === slug` and a non-empty `crook.child`; no status
    counts as `"working"`. When two match one name, the more urgent wins: blocked, error, working, then any other.
  - `childState(child, terminals)`: the word, by the rules in "Decisions this plan makes". `terminals` is the
    result of `childTerminals`. When `seen` is false, the live word is `child.terminal?.state`.
  - `flockTree(flock, terminals)`: rows `{ kind: "repo" | "folder", path, name, listed, children: [{ name, model,
    branch, state }] }`, in the decided order. `name` is `folderName(path)` for a repository and `"flock folder"`
    for the folder row; `listed` is false only for an unlisted repository. Paths compare with `samePath`.
  - `briefLines(text, maxLines, maxChars)`: `{ lines, more }`, at most `maxLines` non-blank trimmed lines whose
    total length is at most `maxChars` (the last one cut to fit), and whether anything was left out.
  - `spaceSlug(spaceId)`: the slug for a `crook-<slug>` id, else null.
  - `stateColour(word)`: the theme key for a state word, by the decided colours.
  - `windowStatusArgs(slug)`: `["status", slug, "--json"]`.
  - `windowFlock(read, slug)`: what one read means for the window. `read` is `runCrook`'s `{ ok, stdout, error }`.
    Returns `{ flock, hcError }` for an active flock named `slug`; `{ notFlock: true }` when the error starts with
    `no flock named` or the flock is missing or not `active`; `{ error }` for any other failure.
- Files: `mod/lib.js`, `tests/mod/lib.test.mjs`.
- ADRs: 0030 "Decision outcome", "Confirmation".
- Tests (each a `test(…)` in `tests/mod/lib.test.mjs`; terminal entries built from W0's fixture):
  - `parseStatus keeps children and defaults bad fields`: a full child round-trips; `children: "x"` gives `[]`; an
    entry with no `name`, a `null` entry and a numeric `name` are dropped; `terminal: {}` gives null.
  - The schema test's sample child parses, with `result` `"missing"`.
  - `childTerminals matches the flock and child labels on a live agent`: a bare shell, a finished terminal, another
    flock's same-named child and a terminal without `crook.child` are not in `live`; a blocked and a working
    terminal for one name give `"blocked"`; no status gives `"working"`; the coordinator alone sets `seen`.
  - `childState covers each rule`: one assertion per rule 1 to 6, including roster `done` with result `working`
    giving `stopped`, herdr `done` with result `failed` giving `failed`, and an unknown word `"thinking"` shown as is.
  - `childState trusts terminals() once it sees the flock`: `seen` true, the child's only terminal a live shell,
    crook's `terminal.state` `working`: `paused`.
  - `childState falls back to crook status when terminals() never saw the flock`: `seen` false, crook's
    `terminal.state` `blocked`: `blocked`; crook's `terminal` null: `paused`.
  - `flockTree groups children under their repository`: two listed repositories and three children (two in the
    first, one with no repository) give the first row with two children, the second empty, then `flock folder`
    with one.
  - `flockTree marks an unlisted repository` after the listed ones, with `listed: false`.
  - `flockTree matches /var against /private/var and a trailing slash`: no unlisted row.
  - `flockTree with nothing is empty`, and with children but no repositories gives only the folder row.
  - `briefLines`: blank lines skipped; a fourth line sets `more`; one 400-character line gives one 280-character
    line and `more`; null gives `{ lines: [], more: false }`.
  - `spaceSlug`: `crook-demo` gives `demo`; `crook-`, `other` and null give null.
  - `stateColour` gives the decided key for each of the nine words and `unknown` for another.
  - `windowFlock`: an active flock gives it with `hcError`; `no flock named "x" (…)` gives `notFlock`; a closed
    flock gives `notFlock`; `crook was not found…` gives `error`; output `parseStatus` refuses gives `error`.
  - `main.js draws the tree from terminals()`: a source test, like `main.js starts programs in one place`, that
    `renderWindow` calls `terminals()`, `childTerminals` and `flockTree`, and that `main.js` has no `cx.timer`.
- Done when: `node --test tests/mod` passes.

### W2 The window draws the tree

- What, in `mod/main.js`:
  - `readWindow` reads `windowStatusArgs(slug)` for `spaceSlug(this.wSpace)` and acts on `windowFlock`; a null
    slug or `notFlock` shows "not a flock" with no retry; `error` keeps today's 10 s retry. A wake while a read
    runs sets a flag and reads once more after it; reads start at least 1,000 ms apart.
  - `renderWindow` reads `terminals()`, builds `childTerminals(…, f.slug)`, then `flockTree(f, that)`.
  - Where it stands uses `briefLines(f.where_it_stands, 3, 280)`, with a dim `…` line when `more`.
  - `hc: <hcError>` in `t.blocked`, above the tree, when the read had one.
  - The flat Repositories section goes. After Links, a section headed `Repositories and children`: each row of
    `flockTree`, then its children indented. Row text, cuts and colours as decided; a listed repository with no
    children shows a dim `no children` line. `No repositories or children yet.` replaces the section when there are
    no rows. Rows take no clicks and do not wrap `hold(…)`, so pressing them drags the window.
- Files: `mod/main.js`, `mod/RECIPE.md` (its Flock window line, `:46-48`, names the tree in place of
  Repositories).
- ADRs: 0030 "Decision outcome".
- Done when: `node --test tests/mod` passes and `node --check mod/main.js` is clean. The view is checked in W3.

### W3 In the real app

- What: in the sandbox app, a flock with two listed repositories and three children: two in the first repository,
  one with no repository. Open the window, take a shot, and check each child sits under the right row. Then:
  - write `working`, then `blocked`, to one child's stub state file and take a shot after each: the word follows,
    with no file in the flock folder changed, so only `terminals()` carried it;
  - kill one child through `hc.sh`: it reads `paused`;
  - `crook stop` another: it reads `stopped`.
  The window must be visible: a hidden one does not paint (spike 30). A shot forces a frame, so W3 shows where each
  word comes from, not that the window repaints by itself; that rests on herdr's render rule (`AGENTS.md:1264-1266`)
  and spike 30's redraws. Run `herdr-app check` on the mod folder, then tear the run down.
- Files: `docs/plans/build-log.md` (the check), `docs/plans/README.md` (no change if W0 to W3 are already listed).
- ADRs: 0030 "Confirmation".
- Done when: each shot shows what the step says, the build log records it, and the run is torn down. Done by the
  controller, not a subagent.

## The sandbox

W0 and W3 use a second herdr-app window on a tier 2 run, as spikes 29 and 30 and D137 did. The controller runs it;
nothing here touches the maintainer's app, core or home.

1. `cargo build`, then `ENVF=$(bash scripts/e2e/setup.sh --tier 2)`: a run with its own core, home and stub
   `claude`.
2. Point the run's crook shim at `target/debug/crook`, then run `crook status` through `crook.sh`, which starts the
   run's core explicitly with the run's environment. The app must not start the core: an implicit start takes the
   login defaults, without `E2E_RUN`, and every stub `claude` then exits 2 (seen in W0).
3. Replace the run's `herdr-app` stub with a wrapper that runs the real `herdr-app` only when `HERDR_APP_HOME` is the
   run's `$APP`, and refuses otherwise, so crook's own calls reach the sandbox window and never the maintainer's.
   Copy (not link: spike 29) this repository's `mod/` to `$APP/mods/crook`; after an edit, copy it again. Start
   `/Applications/Herdr.app/Contents/MacOS/Herdr` from `$RUN_TMP` with the run's environment (`e2e_build_env`).
   Drive it only with the real `herdr-app` CLI under the same environment: `status`, `shot`, `do`.
4. Make two git repositories under the run, `crook new demo --repo <a> --repo <b>` and three children with
   `crook spawn child <name> briefs/<name>.md --flock demo [--repo <a>]`, all through `scripts/e2e/crook.sh`.
5. Open the window without input automation: stop the app, add the kept window to the app home's `windows.json`
   under the active layout (`kind: "window"`, `key: "crook-flock"`, `mod: "crook"`, `props: {view: "window"}`),
   as D137 did, and start the app again; then `herdr-app do space.select` the flock's space.
6. `bash scripts/e2e/teardown.sh "$ENVF"` at the end, pass or fail.

## Order

W0 (done, D140), then W1, W2 and W3 in order. All four are done: W1 `64bf643`, `ec8d89d`; W2 `b064268`; W3 D141.
