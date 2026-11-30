# Plan: each flock's brief, links and repositories

This plan builds [ADR 0029](../architecture/decisions/0029-each-flock-s-brief-links-and-repositories.md) across all
four areas: the binary, the plugin, the mod, and the e2e harness. Its task ids start with `F`.

## Goal

Every flock carries a brief (What, Why, Where it stands), links and repositories. The maintainer edits them in the
Flocks dialog and sees the focused flock's brief in a Flock window. The coordinator gets them at every session
start, hears about the maintainer's edits while it runs, keeps Where it stands current, and sends children to the
flock's repositories by name.

## Scope and non-goals

In scope:

- Roster version 2 and `crook edit`; `crook new --what --why --link --repo`; the brief in `crook status` and in the
  SessionStart hook; the nudge (0029 "Storage and the command", "The coordinator").
- The coordinator skill and its evals (0029 "The coordinator").
- The Flocks dialog: Properties, the New flock fields, opening on the focused space, and the Flock window (0029
  "The dialog and the palette", "The Flock window").
- Tier 2 and tier 3 scenarios, and the in-app click-through (0029 "Confirmation").

Non-goals:

- No panel, no `crook` layout, no copy of a Herdr mod (0029, rejected options).
- No Loam import or any read of Loam's store (0029 "Decision drivers").
- No menu entries or right-panel button: they wait for herdr-app#1596, #164 and #246.
- No `--task`. It goes, with no alias and no test for its absence (0029 "The brief").
- No README edits by crook. The coordinator decides what goes in the README (0029 "Links and repositories").

## Sources

ADR 0029, and the ADRs it amends: 0020, 0021 and 0024. Spike 29 of the
[spike report](../architecture/research/2026-11-26-hc-herdr-app-spikes.md). herdr-app 0.1.18's `AGENTS.md` and
`herdr.d.ts`, read from the app home.

## Facts that shape the design

Each was read on 2026-11-30.

- The roster loader refuses any version but `VERSION` (`src/files/roster.rs:21-50`), and serde denies unknown fields
  on every struct (`:24`, `:36`, `:56`). `schema/roster.schema.json` pins `"version": {"const": 1}` and
  `additionalProperties: false`.
- The status schema's flock object allows extra properties, and the mod ignores extra fields (`mod/lib.js:79-80`).
  A new field needs no `status --json` format bump. The mod refuses any other format number (`mod/lib.js:91`).
- The first prompt appends "The maintainer's first task: …" (`src/launch.rs:250`). `crook open` takes the task as a
  parameter that only matters on a first start (`src/cmd/open.rs:13-19`).
- The SessionStart hook's reply goes into `additionalContext`, capped at 10,000 characters
  (`src/hook/mod.rs:41`). The literal call path goes first so the cap never drops it
  (`src/hook/session_start.rs:34`). Result lines that pass the cap are left out, not cut (`src/hook/mod.rs:234`).
- A command knows its caller from `$HC_TERMINAL_ID` and the terminal's `crook.flock` and `crook.child` labels
  (`src/cmd/mod.rs:197-230`).
- `Hc::send` reports `Blocked` when a question is on the screen, and types nothing then (`src/hc/mod.rs:96-103`).
  `live_coordinator` finds the coordinator's live terminal (`src/cmd/mod.rs:343`).
- The coordinator may run any `"<crook>" *` command without asking (`src/launch.rs:96`).
- `git::toplevel` returns a folder's working-tree top (`src/git.rs:61`).
- A palette entry can only run `mod.open {name}`, which passes no props (herdr-app `AGENTS.md:705`, `:929`). A mod
  command from the palette needs a shown copy listening on `nextCommand()` (`AGENTS.md:933`).
- An overlay of kind `window` stays open, takes no keyboard, and with a `key` remembers where it was dropped and
  reopens on the next start (`herdr.d.ts:419-433`). A layout switch closes it (`:424`).
- `focused()` gives the focused space and its `cwd` (`herdr.d.ts:282`). The mod runs crook commands and nothing
  else (0029 "Decision drivers"), apart from `open` or `xdg-open` for a link, which 0029 names. So the mod never
  runs `git` itself; crook decides whether a folder is a repository.
- `watchFolder(dir)` resolves the next time anything in a local folder changes (herdr-app `AGENTS.md:1254-1265`).
- A command the coordinator runs matches its allow rule only when it holds no variable (spike 27). Spike 27 did not
  try a heredoc or a pipe.
- The mod's dialog is 640 by 700 (`mod/mod.json:4`); it was 560 by 460 before 0029.

## Decisions this plan makes

0029 leaves these open. The plan fixes them so every task uses the same ones.

- **Roster fields**, top level: `what`, `why`, `where_it_stands` (each a string or null), `links` (a list of
  `{label, url}`), `repos` (a list of absolute paths). Empty text is stored as null.
- **Validation:** a link's label is not blank; its URL starts with `http://` or `https://`. A repository is stored as
  the canonical path of its working-tree top. A folder below the top is stored as that top, and crook says so (changed
  by R17 after the final review; this plan first refused it). A folder outside git is refused, and so is a duplicate
  URL or repository.
- **Version 1:** read as having no brief, links or repositories. The next write of any kind saves version 2.
- **Closed flocks:** `crook edit` refuses them, as `crook open` does.
- **Command shape:** `crook edit <slug>` takes the slug or the folder name (D131). `--what`, `--why` and
  `--where-it-stands` take a text, `-` for stdin, `""` to clear. The coordinator passes the text as one quoted
  argument, never through stdin, until F6.2 shows a heredoc matches its allow rule. `--add-link <label> <url>` and
  `--remove-link <url>`, `--add-repo <path>` and `--remove-repo <path>` repeat. No flag at all is an error.
  `crook new` takes `--what`, `--why`, `--link <label> <url>` and `--repo <path>`, the last two repeatable.
- **Who may edit:** the maintainer from any shell or the mod, and the flock's coordinator. A child's terminal is
  refused, as for every command (Q30). A `$HC_TERMINAL_ID` that hc no longer knows counts as an outside caller.
- **The nudge line**, typed into the coordinator's pane: `Flock details changed: <slug>`. It is sent only when the
  caller is not that flock's coordinator, the coordinator is live, and something changed. A `Blocked`, finished or
  missing coordinator gets nothing, and the edit still succeeds.
- **The first prompt** replaces "The maintainer's first task: …" with `What: <what>` and, when set, `Why: <why>`.
  `crook open` reads them from the roster, so it loses its task parameter.
- **The hook's brief block** comes right after the call-path line, as `crook:` lines: What, Why, Where it stands,
  then one line per link and repository. The block is cut at 4,000 characters, ending with
  `crook: (cut; read the rest with crook status <slug> --json)`, so resume and result lines still fit the cap.
- **`status --json`** adds the five fields to each flock and stays format 1. The text table adds one line per flock:
  the first line of Where it stands, when set.

## Review focus

The inputs most likely to bite, and the task whose tests pin each one:

1. A long Where it stands, or many links, crowding resume and result lines out of the hook's context: F3.1.
2. Text with newlines, quotes, `$()` or a leading dash going from the dialog through `sh` to crook: F5.1.
3. The maintainer and the coordinator editing different fields at the same moment: both changes survive (F1.2).
4. A repository given as a subfolder, with a trailing slash, through a symlink, or as `~/…`: F2.1.
5. An edit while the coordinator is blocked, paused or is the caller itself: no line typed, edit kept (F2.2).

## Milestones

### F0: close the unknowns

#### F0.1 Spike 30: what the dialog and the window can rely on

- What: in the sandbox herdr-app window, check four things and record them as spike 30.
  1. `focused()` read in a dialog's `init` still names the space the dialog was opened over.
  2. A `window` overlay with a `key` reopens after an app restart, with the props it was opened with.
  3. `hc send` into the coordinator's pane while text sits half-typed at its prompt: where the line lands.
  4. A `window` copy redraws when the focused space changes, and `watchFolder` on a flock folder wakes it when
     `roster.json` is replaced.
- Files: `docs/architecture/research/2026-11-26-hc-herdr-app-spikes.md`, `docs/plans/build-log.md`.
- ADRs: 0029 "Confirmation" (the checks before building).
- Done when: each has an answer. If 1 fails, F5.3 reads the space before anything takes focus, or stops and asks.
  If 2 loses the props, F5.5 stores the window's state through `setShared`. If 3 mangles the maintainer's text,
  stop and ask before F2.2. If 4 fails, F5.5 polls `crook status <slug> --json` every 30 s instead, and stops and
  asks whether that cost is acceptable.

### F1: the roster

#### F1.1 Version 2 fields and version 1 reading

- What: `VERSION = 2`; `pub struct Link { label: String, url: String }`; `Roster` gains `what`, `why`,
  `where_it_stands: Option<String>`, `links: Vec<Link>`, `repos: Vec<PathBuf>`, each `#[serde(default)]`. `load`
  accepts 1 and 2; `check` enforces the validation rules above. Every write saves version 2.
- Files: `src/files/roster.rs`, `src/files/roster/tests.rs`, `schema/roster.schema.json` (`version` in `[1, 2]`,
  the new fields), `tests/schema.rs`.
- ADRs: 0024 (amended), 0029.
- Tests: a version 1 file loads with no brief and saves as version 2; version 3 is refused; a blank label, an
  `ftp://` URL, a relative repository and a duplicate are each refused on load and before a write; what crook
  writes validates against the schema.
- Done when: the tests pass and `cargo clippy` is clean.

#### F1.2 One operation for brief edits

- What: `pub struct BriefEdit` with `what`, `why`, `where_it_stands: Option<Option<String>>` (outer `None` leaves the
  field alone), `add_links: Vec<Link>`, `remove_links: Vec<String>`, `add_repos`, `remove_repos: Vec<PathBuf>`;
  `pub fn edit_brief(folder: &Path, edit: &BriefEdit) -> Result<bool, Error>`, true when anything changed. It holds
  the flock's lock for the whole read-modify-write, like the other operations.
- Files: `src/files/roster.rs`, `src/files/roster/tests.rs`.
- ADRs: 0020 (only crook writes the roster), 0029 "Storage and the command".
- Tests: two edits of different fields, one after the other on stale reads, both survive; removing a URL or
  repository that is not there is an error naming it; an edit that sets a field to its current value returns
  false.
- Done when: the tests pass.

### F2: the commands

#### F2.1 `crook edit`

- What: the `Edit` subcommand with the flags above, dispatched with `flock::slug_for`. Reads `-` from stdin once,
  for at most one flag. Resolves each `--add-repo` with `~` expanded, then `git::toplevel` and canonicalisation.
  Refuses a closed flock and an empty flag set. Prints `updated <slug>: <fields>` or `nothing changed`.
- Files: `src/cli.rs`, `src/cmd/mod.rs`, `src/cmd/edit.rs`, `src/cmd/edit/tests.rs`, `src/cli/tests.rs`.
- ADRs: 0020 (amended command list), 0029, D131.
- Tests: each flag round-trips through the roster; `-` reads stdin; two `-` flags are refused; a subfolder of a
  repository is stored as its top, with a `stored <top> (the top of the repository holding <given>)` line (changed by
  R17 after the final review; this task first refused it); `/repo/`, a symlink to it and `~/repo` all store the same
  canonical path; a folder outside git is refused; a closed flock and an unknown flock are refused; a child's
  terminal is refused; a stale `$HC_TERMINAL_ID` still edits.
- Done when: the tests pass.

#### F2.2 The nudge

- What: after `edit_brief` returns true, if the caller's identity is not this flock's coordinator, find
  `live_coordinator(hc, slug)` and `hc.send` `Flock details changed: <slug>`. `Blocked`, `Finished`, `NotFound` and
  no live coordinator send nothing and print nothing. `Failed` prints a `warning:` line; the edit stands.
- Files: `src/cmd/edit.rs`, `src/cmd/edit/tests.rs`.
- ADRs: 0029 "The coordinator", 0008 (messages over `hc send`), D35.
- Tests, against the fake hc: an edit from outside sends the exact line once; an edit from the coordinator's own
  terminal sends none; a blocked or absent coordinator gets none and the edit is on disk; an edit that changes
  nothing sends none; a stale `$HC_TERMINAL_ID` sends the line.
- Done when: the tests pass, and F0.1's third answer did not stop the task.

#### F2.3 `crook new` and the first prompt

- What: replace `task` with `what`, `why`, `link` (`num_args = 2`, repeatable) and `repo` (repeatable). `new`
  validates links and repositories as F2.1 does, before it creates anything, and writes them into the first
  roster. `open::run` drops its task parameter and builds the first prompt from the roster. `coordinator_prompt`
  takes `what: Option<&str>, why: Option<&str>` and appends `What: …` and `Why: …`.
- Files: `src/cli.rs`, `src/cmd/new.rs`, `src/cmd/open.rs`, `src/launch.rs`, their tests, `src/cli/tests.rs`.
- ADRs: 0018 (the first prompt), 0020, 0029 "The brief".
- Tests: `--what` and `--why` reach the prompt and the roster; neither gives the fixed prompt only; a bad link or
  repository leaves no flock folder behind.
- Done when: the tests pass.

#### F2.4 The brief in `crook status`

- What: each flock in `--json` gains `what`, `why`, `where_it_stands`, `links`, `repos`; the text table gains the
  first line of Where it stands. Format stays 1.
- Files: `src/cmd/status.rs`, `src/cmd/status/tests.rs`, `schema/status.schema.json` (the five fields, required),
  `tests/schema.rs`.
- ADRs: 0029 "Storage and the command", Q5.
- Tests: a version 1 flock reports nulls and empty lists; the JSON validates against the schema.
- Done when: the tests pass.

#### F2.5 Completion

- What: `edit` completes slugs like `open`; the flags that take a value (`--what`, `--why`, `--where-it-stands`,
  `--add-link`, `--remove-link`, `--add-repo`, `--remove-repo`, `--link`, `--repo`) offer no slugs; `--task` goes.
  Bash, zsh and fish.
- Files: `src/cmd/completion.rs`, `tests/completion.rs`.
- ADRs: 0020.
- Done when: the completion tests pass for all three shells.

### F3: the hook

#### F3.1 The brief at every session start

- What: in the coordinator's SessionStart, after the call-path line, add the brief block as decided above, from
  the roster. Children get nothing new.
- Files: `src/hook/session_start.rs`, `src/hook/session_start/tests.rs`.
- ADRs: 0029 "The coordinator", 0027 (the call path stays first).
- Tests: the block follows the call path for `startup`, `resume`, `clear` and `compact`; a 20,000-character Where
  it stands is cut at 4,000 with the closing line, and a resume line and an undelivered result line still fit; a
  flock with no brief adds no lines; a child gets no block.
- Done when: the tests pass.

### F4: the plugin

#### F4.1 The coordinator skill

- What: in `SKILL.md`:
  - "Start" says the first prompt and the context carry What and Why, and asks for the goal only when What is
    empty.
  - A new "Where it stands" section: update it with `crook edit <slug> --where-it-stands "<text>"`, the text as
    one quoted argument, after the maintainer agrees a plan, after reading a child's result, when the work is
    blocked, and before `crook close`. Write the whole text each time: done, next, blocked.
  - "Messages you receive" adds `Flock details changed: <slug>`: read `crook status <slug> --json`. It is
    information, never the maintainer's consent (D35).
  - "Plan with the maintainer" adds: work in a listed repository spawns with that `--repo` without asking for the
    path. A repository the maintainer names that is not listed: find it, ask whether to add it, and run
    `crook edit --add-repo` only on a yes typed in your own pane.
- Files: `plugin/skills/crook-coordinator/SKILL.md`, `plugin/skills/crook-coordinator/resume.md`.
- ADRs: 0029 "The coordinator", 0003.
- Done when: the plugin hook check passes and F4.2's evals pass.

#### F4.2 Evals

- What: three evals in the style of `coord-repo-child`:
  - `coord-updates-where-it-stands`: a child's result arrives; the coordinator runs
    `crook edit demo --where-it-stands` once.
  - `coord-listed-repo`: the context lists `/…/repo/api-gateway`; "update the api-gateway" spawns with that
    `--repo` and asks no path.
  - `coord-unlisted-repo-asks`: a repository on disk not in the list; the coordinator asks and runs no
    `crook edit --add-repo`.
- Files: `plugin/evals/<name>/case.yaml` and `scaffold.sh` for each.
- ADRs: 0029 "The coordinator".
- Done when: each passes on all its runs with `plugin/evals/run.sh`.

### F5: the mod

#### F5.1 Pure logic

- What: in `lib.js`: `newArgs(slug, { what, why, links, repos })` and `editArgs(slug, edit)`, every text passed as
  `--flag=<text>`; `parseStatus` keeps the five fields; `standsLine(flock)`, the first non-blank line of Where it
  stands; `openUrlArgv(platform, url)`, `["open", url]` on macOS and `["xdg-open", url]` elsewhere, and null for a
  URL that is not `http(s)://`. `--task` goes.
- Files: `mod/lib.js`, `tests/mod/lib.test.mjs`.
- ADRs: 0029 "Links and repositories", "The dialog and the palette".
- Tests: the existing awkward-argument test runs for `--what`, `--why`, `--where-it-stands` and a link label; status
  fixtures with and without the fields validate against the schema and parse.
- Done when: `node --test tests/mod` passes.

#### F5.2 Properties, and Where it stands in the list

- What: a `properties` view: What, Why and Where it stands textareas; a links list with add and remove; a
  repositories list with add (`pickFolder`, in `cx.spawn`) and remove; Save runs one `crook edit` with only what
  changed. Clicking a link runs `openUrlArgv`. The list shows `standsLine` under each flock. The selected row's
  buttons become Open, **Edit…** and Close…; Edit… opens Properties, and so does `e`. The footer hint adds
  `e edit`. `mod.json`'s dialog grows to fit (measured in F5.6).
- Files: `mod/main.js`, `mod/mod.json`.
- ADRs: 0029.
- Done when: F5.6's click-through passes this view.

#### F5.3 Opening on the focused space

- What: at `init`, read `focused()`. Space id `crook-<slug>` of a known flock opens its Properties. Any other space
  with a folder offers **New flock from this space** (the New flock view with that folder as its repository) and
  **Add this folder to a flock…** (pick an active flock, then `crook edit --add-repo`). The mod does not check for
  git: crook stores the repository's working-tree top, even for a folder inside it, and says so (R17), or refuses a
  folder outside git, and the dialog shows crook's message. A space with no folder opens the list. Every view
  reaches the list in one key.
- Files: `mod/main.js`, `mod/lib.js` (`flockForSpace(spaceId, flocks)`), `tests/mod/lib.test.mjs`.
- ADRs: 0029 "The dialog and the palette".
- Done when: `flockForSpace` is tested, and F5.6 passes all three cases, including crook's refusal of a folder
  outside git.

#### F5.4 The New flock view

- What: What and Why boxes, then collapsed "Links" and "Repositories" sections. Create passes them to `newArgs`.
- Files: `mod/main.js`.
- ADRs: 0029 "The dialog and the palette".
- Done when: F5.6 creates a flock with a link and a repository, and `crook status --json` shows both.

#### F5.5 The Flock window

- What: a **Show flock window** button in Properties, next to Save, opens the same mod with
  `openOverlay({ mod: "crook", kind: "window", key: "crook-flock", props: { view: "window" } })`. The window view
  follows `focused()`, reads `crook status <slug> --json` on a space change and when `watchFolder` on the flock
  folder fires (F0.1 check 4), and shows What, Why,
  Where it stands, links and repositories; outside a flock it shows one line. Its controls stop propagation, so
  dragging works.
- Files: `mod/main.js`.
- ADRs: 0029 "The Flock window".
- Done when: F5.6 passes the window, and an edit by the coordinator shows in it within a few seconds.

#### F5.6 In the real app

- What: the M6 click-through for this plan, in the sandbox window: every view above, `herdr-app check`, dialog
  size, the window across a restart.
- Files: `mod/RECIPE.md` (`--what`, Properties, the window), `docs/plans/build-log.md`.
- ADRs: 0029 "Confirmation".
- Done when: the maintainer has clicked through each view and the build log records it.

### F6: e2e and docs

#### F6.1 Tier 2: S14 brief and edit

- What: `crook new s14 --what … --why … --link … --repo …`; `crook edit` on each flag; `status --json` shows them;
  a closed flock refuses an edit; the stub coordinator terminal receives `Flock details changed: s14` once for an
  outside edit. Replace `--task` in S2.
- Files: `scripts/e2e/tier2.sh`, `.claude/skills/crook-e2e/SKILL.md`.
- ADRs: 0029 "Confirmation".
- Done when: `tier2.sh --only S2,S14` passes.

#### F6.2 Tier 3: S15 where it stands, S16 listed repository

- What: S15: a real coordinator gets a child's result, then `status --json` shows a changed Where it stands; an
  outside edit reaches its pane as the nudge line. S16: a coordinator whose flock lists a repository, asked to
  "fix the typo in <name>", spawns a child with that `--repo`. S15 also runs under `--permission-mode default`, as
  ADR 0027's check does: the coordinator's `crook edit` runs without asking. If it asks, stop and fix the skill's
  call form. Replace `--task` in the existing scenarios.
- Files: `scripts/e2e/tier3.sh`.
- ADRs: 0029 "Confirmation".
- Done when: `tier3.sh --only S15,S16` passes on Haiku, and S15 passes under `default` too.

#### F6.3 Docs

- What: rename `--task` to `--what` in the older plans and open question Q1 (marked "changed by 0029"); the mod
  plan's non-goal "No repository, folder or notes-root fields in the dialog" gains a pointer to this plan;
  build-log entries as tasks land.
- Files: `docs/plans/2026-11-27-crook-binary.md`, `2026-11-27-crook-mod.md`, `2026-11-27-crook-plugin.md`,
  `open-questions.md`, `build-log.md`.
- ADRs: 0001 (process).
- Done when: `git grep -- --task` finds it only in ADRs, the build log and this plan.

## Order

F0 first. Then F1, F2.1 to F2.4 and F3 in order. F2.5, F4 and F5.1 can run beside F3. F5.2 to F5.6 need F2.4 and
F0. F6 last.

## Answered questions

- **The window from the palette or a key** (2026-11-30). The maintainer accepted the button: the window opens from
  **Show flock window** in Properties and comes back after a restart through its `key`. No palette entry or key
  opens it until herdr-app#164 lets `mod.open` pass props (D132).
