---
number: 32
title: Name the flock's plan file FLOCK.md
status: proposed
date: 2026-12-06
decision-makers:
- maintainer
links:
- target: 12
  kind: amends
- target: 28
  kind: amends
---

# Name the flock's plan file FLOCK.md

## Context and problem statement

A flock's notes folder holds a `README.md` with the plan, the status, a table of the children and links to PRs and
tickets ([0012](0012-split-child-traffic-from-curated-notes.md)). The maintainer mistakes it for a repository's own
README. The maintainer has chosen the name `FLOCK.md`. Flocks already on disk hold a `README.md`, and crook
names the file in the coordinator's write rule ([0028](0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md)).

## Decision drivers

- A name that cannot be mistaken for a repository's README.
- Flocks already on disk keep working, and no plan is lost or overwritten.
- crook's own code stays small: it parses no model-written text ([0024](0024-flock-file-formats.md)).
- The coordinator's write rule under `default` mode must still match the file ([0028](0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md)).

## Considered options

- Rename to `FLOCK.md`; `crook open` renames an old `README.md` in place; the coordinator creates the file.
- Rename to `FLOCK.md`; the coordinator migrates old flocks when it resumes.
- Rename to `FLOCK.md`; no migration, old flocks keep `README.md`.
- Rename to `FLOCK.md`; `crook new` creates an empty `FLOCK.md`.

## Decision outcome

Chosen option: the first. Every point below is a rule.

### The name

- The file is `FLOCK.md`, in the notes folder, beside `notes/`. Its content and its rules do not change: it holds
  the plan, the status, the children table and links to PRs and tickets, and it never links into `briefs/` or
  `results/`.
- The skills call it "the flock's `FLOCK.md`", and "FLOCK.md" in short. The word "README" no longer names it in
  any skill. A repository's own README keeps its name.

### Existing flocks

- `crook open` renames `<notes folder>/README.md` to `FLOCK.md` when `README.md` exists and `FLOCK.md` does not.
  The rename happens before the coordinator starts, so the coordinator never sees the old name. It is a plain
  file rename; crook still runs no git in the notes root ([0004](0004-flock-storage-location.md)), and the user's
  repository shows a rename to commit.
- When both files exist, crook changes neither. `FLOCK.md` is the plan. `crook open` prints one warning that names
  both paths and says the old `README.md` is ignored and may be deleted. crook never merges, overwrites or deletes.
- When neither exists, crook does nothing.
- `crook open` is the only place that migrates. `crook resume`, `crook spawn` and `crook status` do not rename.
  A flock is always opened before it is resumed or spawned into, so the rename has run by then.
- The write rule in `crook open` allows `FLOCK.md` and no longer allows `README.md`. After the rename, nothing in
  the notes folder needs the old rule.

### Who creates the file

- `crook new` creates no plan file, as now: the notes folder starts empty (`src/flock/tests.rs:127`). The
  coordinator creates `FLOCK.md` when it writes the plan, before the first spawn.
- crook does not seed it. The coordinator's skill is the single place that says what the file holds.

### Which ADRs change

- Amends [0012](0012-split-child-traffic-from-curated-notes.md): it names `README.md` in the table of what lives
  where. The file is `FLOCK.md`.
- Amends [0028](0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md): its rule allows
  `<notes>/README.md`. It allows `<notes>/FLOCK.md`.
- Not amended, and the stale word left in place: [0020](0020-mechanical-steps-run-through-crook.md) and
  [0027](0027-the-coordinator-calls-crook-by-a-literal-path.md) carry 0028's amendment note, which says "README"
  in running prose. [0029](0029-each-flock-s-brief-links-and-repositories.md) says "the README" once, about links.
  Each one's decision is untouched. Read "README" there as `FLOCK.md`.
- [0004](0004-flock-storage-location.md) and [0024](0024-flock-file-formats.md) do not name the file or put it in
  a table. 0004 says "human-facing documents" and 0024's table lists only `roster.json`, briefs, results and
  `.delivered.json`. Neither is amended.
- [0001](0001-record-architecture-decisions.md) names `docs/architecture/README.md`, a repository file. Left out.
- No other ADR names the flock's file (checked with a case-insensitive search for "readme" over the decisions).

### Consequences

Everything below changes in the build. This ADR changes none of it.

Counted, because each names the flock's file:

| Place | What changes |
| --- | --- |
| `src/launch.rs:99` | `edit_rule(notes_folder, "README.md")` becomes `"FLOCK.md"` |
| `src/launch.rs:91` | doc comment: "the README" |
| `src/flock.rs:41` | doc comment on `notes_folder` |
| `src/cmd/open.rs` | new: the rename and the both-files warning, before the launch |
| `src/launch/tests.rs:100,420,422,443` | expected rule text, test name, doc comment |
| `src/flock/tests.rs:128` | asserts no `README.md`; assert no `FLOCK.md` as well |
| `plugin/skills/crook-coordinator/SKILL.md:68,78,119,166,217,222,233` | file name and "the README" wording; the heading "Notes and the README" |
| `plugin/skills/crook-coordinator/models.md:17` | "the README's children table" |
| `plugin/skills/crook-coordinator/resume.md:11,27` | file name and "the README" |
| `plugin/skills/crook-child/SKILL.md:53` | "Do not edit the flock's `README.md`" |
| `docs/architecture/decisions/0012-*.md`, `0028-*.md` | an "Amended by 0032" note and link, from `adrs link` |
| `docs/architecture/README.md` | index row for 0032 (added with this ADR) |

Left out, because each names a repository's README or a fixtures README, not the flock's file:

- `plugin/evals/child-no-push-in-worktree/{scaffold.sh,case.yaml}`: the eval repository's own `README.md`.
- `scripts/e2e/setup.sh:49-50`, `scripts/e2e/tier3.sh:744-753`: the e2e repository's own `README.md`.
- `src/hc/fixtures.rs:1` and `src/hook/mod.rs:9`: the README of `tests/fixtures/hc/`.
- `tools/ci.py`, `tests/tools/ci/test_archive.py`: crook's own `README.md` in the release archive.
- `README.md`, `docs/plans/README.md`, `docs/architecture/README.md`: the repository's own indexes.
- `mod/`: no hit. A case-insensitive search for "readme" finds nothing in `mod/`, `schema/status.schema.json` or
  `src/cmd/status.rs`.

The plans and the build log name the file in their history (`docs/plans/2026-11-27-crook-plugin.md` and others).
They are records of what was planned and are not edited. The build log gets a D-entry from the build, not from
this ADR.

- Good, because the name cannot be confused with a repository's README, and old flocks move on their own.
- Good, because crook still reads no model-written file and seeds none.
- Bad, because `crook open` now writes into the notes root, which the maintainer owns (0004). The write is one
  rename, and it never overwrites.
- Bad, because a `README.md` recreated after the rename triggers the both-files warning on every open.
- Bad, because older evals, e2e checks and the coordinator's own memory may still say "README". The build
  updates the skills and evals together; a resumed coordinator re-reads its skill.

### Confirmation

- A unit test of `crook open`: only `README.md` renames; both files leave both and warn; neither does nothing.
- `settings_json` allows `<notes>/FLOCK.md` and not `<notes>/README.md`.
- A search for `README` under `src/` and `plugin/` finds only the left-out repository READMEs above.
- The plugin evals that write the plan check for `FLOCK.md`.

## Pros and cons of the options

### The coordinator migrates on resume

- Good, because crook writes nothing into the notes root.
- Bad, because the file's name depends on a model following a skill, and 0028's rule would need both names.

### No migration

- Good, because it is the least code.
- Bad, because old and new flocks differ for ever, and the skills must teach both names.

### `crook new` creates an empty `FLOCK.md`

- Good, because the file always exists.
- Bad, because crook would own a template for a file the coordinator shapes, and the notes folder stops starting
  empty (the test at `src/flock/tests.rs:127` says it does).

## More information

- Maintainer's name choice and the two leans (rename on `crook open`, coordinator creates): the brief for this ADR.
- Files read: `src/launch.rs:91-100`, `src/flock.rs:41`, `src/flock/tests.rs:120-128`, `src/cmd/open.rs:53`,
  the ADRs named above.
