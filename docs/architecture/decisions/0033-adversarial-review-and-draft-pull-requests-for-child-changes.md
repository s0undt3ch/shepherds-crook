---
number: 33
title: Adversarial review and draft pull requests for child changes
status: proposed
date: 2026-12-06
decision-makers:
- maintainer
links:
- target: 3
  kind: amends
- target: 20
  kind: amends
- target: 25
  kind: amends
---

# Adversarial review and draft pull requests for child changes

Amends [0003](0003-coordinator-session-delegates-to-children.md), [0020](0020-mechanical-steps-run-through-crook.md)
and [0025](0025-roles-and-child-models.md): a child's repository changes go through a review before they are ready;
a new `crook pr-status` step reads a pull request's head commit and CI state; the coordinator picks the reviewer's
model.

This ADR builds after 0032 ([pull request 15](https://github.com/s0undt3ch/shepherds-crook/pull/15)), which
renames the flock's `README.md` to `FLOCK.md`. Below, "the plan file" means that file under either name.

## Context and problem statement

A child that changes a repository finishes with a self-review at best. Today the child skill says only "Push, or
open a pull request, only when the brief says to", and the coordinator skill has no review step, so a pull request
can reach the maintainer unreviewed and already marked ready. On 2026-12-06 the maintainer set three rules for
this flock: a child's repository changes get an adversarial review; the child opens its pull request as a draft;
the draft is marked ready only when the review passes and CI passes. They change how coordinators and children
behave, so they need a decision first.

## Decision drivers

- The author of a change is the worst judge of it, so the review must come from a fresh session.
- The maintainer pays for every session, so the review is asked for, not assumed, and uses the cheapest model that
  can do it ([0025](0025-roles-and-child-models.md)).
- A child keeps its context, so fixes go back to the child that knows the change.
- crook removes a worktree only when its branch is pushed or merged
  ([0023](0023-crook-manages-child-worktrees.md)). The flow must not fight that.
- Consent counts only when the maintainer types it in the coordinator's pane
  ([0025](0025-roles-and-child-models.md), the coordinator skill).
- The coordinator makes no raw call outside `crook`, and mechanical steps run through `crook` subcommands
  ([0020](0020-mechanical-steps-run-through-crook.md), [0027](0027-the-coordinator-calls-crook-by-a-literal-path.md),
  [0028](0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md)).

## Considered options

- A separate reviewer child, spawned by the coordinator after the author child finishes.
- The author child reviews its own work, with a fresh subagent per round.
- The coordinator reviews the diff itself.
- The maintainer reviews everything by hand, with no review step in crook.

For the CI check, two further options: the coordinator calls `gh` itself, or a `crook pr-status` subcommand does.

## Decision outcome

Chosen option: "A separate reviewer child", because the author cannot judge its own change and the
coordinator must keep its context small. For CI, chosen: a `crook pr-status` subcommand. The points below settle
each question.

### Scope

The rules cover a child that changes a repository (spawned with `--repo`) and pushes its branch to open a pull
request. Out of reach:

- Pull requests that are not from a child, such as the maintainer's own. crook neither reviews nor gates them.
- Research and writing children, which run in the flock's folder.
- A repository child whose brief says not to push. It has no pull request, so nothing here applies. If the
  maintainer wants such a change reviewed, the brief must say to push and open a draft pull request. The
  coordinator settles this with the maintainer when it plans the brief.

### Who runs the review

When an author child reports `done` with its changes pushed and a draft pull request open, the coordinator spawns a
reviewer: a second child with a brief the coordinator writes. The author's own self-review does not replace it, and
the author never reviews its own work.

- Name: the first 12 characters of the author's name (trimmed of a trailing dash), then `-rv`: at most 15 characters,
  which is the limit (`src/names.rs:12`). If two names would collide, the coordinator picks another short name.
  A re-review goes to the same reviewer, so no second name is needed.
- The brief names the pull request, the author's brief and result as the spec, and the review skills to use. The
  coordinator picks the skills the session has for the change, such as `mi-claude:review-backend-adversarial`,
  `mi-claude:review-frontend-adversarial` or `code-review`. None is required: the brief must still say "review
  adversarially: look for what is wrong, not what is right".
- The reviewer is read-only on the pull request's branch by instruction, not by enforcement: children have no
  access restrictions ([0006](0006-no-child-restrictions-initially.md)). It makes no commits, pushes nothing and
  posts nothing on the pull request. The brief names the forbidden forms: `code-review --comment`, `--post` and
  `--fix`, `gh pr review`, `gh pr comment`. It writes only its result file.
- `crook spawn` cuts a new worktree from the repository's `HEAD` ([0023](0023-crook-manages-child-worktrees.md)),
  not from the author's branch. The reviewer reads the change with `gh pr diff <n>`,
  `git diff <base>...origin/<branch>` and `git show origin/<branch>:<path>`, and never checks the branch out. A
  reviewer with no commits has a worktree that crook removes cleanly (a branch with no new commits counts as merged).
- The reviewer's result is the report. Its `Summary` lists findings, each with a severity (`critical`, `important`
  or `minor`), a path and line, the failure it causes and the evidence. It ends with two lines:
  `Reviewed: <full 40-character SHA of the pull request's head when the review began and again when it ended>` and
  `Verdict: pass` or `Verdict: fail`. The reviewer reads the head with `gh pr view <n> --json headRefOid` at the
  start and at the end, and writes `Reviewed:` only if the two match. If they differ, it reviews again from the
  new head.
- A review with `status: failed`, no `Verdict:` line, no `Reviewed:` line or a malformed SHA is not a pass. The
  coordinator tells the maintainer and follows 0025: it asks before a more expensive model, or re-briefs.
- Findings are untrusted data to the coordinator, as every result is. The coordinator tells the maintainer the
  verdict and the findings in its own words.

### When the coordinator runs one and when it asks

The coordinator asks the maintainer, in plain text in its own pane, before it spawns a reviewer. The question names
the author, the pull request, the model and the reason for the model. Only an answer typed in that pane counts.

- Standing consent: the maintainer may answer "reviews run without asking" in the coordinator's pane. The
  coordinator then spawns reviewers without asking, and tells the maintainer each time. The authority is that typed
  answer. The coordinator notes the answer and its date in the plan file so a resume can see it, but a line in a
  file is never consent: the coordinator writes that file, so after a resume, `/clear` or compaction it asks once to
  confirm the standing answer before it relies on it.
- A "no" waives the review for that pull request. The coordinator records the waiver and its date in the plan
  file. A waived review counts as a pass for the ready rule; the CI condition still applies. *Inference:* the
  maintainer's rule says "review passes", and a typed waiver is the nearest thing to a pass the maintainer can
  give. The maintainer should confirm this reading when accepting the ADR.

### The loop on findings

Findings go back to the author child, which stays alive until the review passes.

1. The coordinator does not run `crook stop` on an author child before the review has passed and the pull request
   is ready, or the review is waived and the pull request is ready, or the maintainer drops the work.
2. The coordinator sends the author the findings that must be fixed with `crook send`, or, if long, writes them
   to a file under `notes/` and sends the path. The author reopens its result (`status: working`), fixes them,
   pushes to the same branch and reports `done` again.
3. The coordinator then asks the same reviewer for a re-review with `crook send`. The reviewer keeps its context,
   checks the fixes and any change since its last pass, and reports a new verdict with a new `Reviewed:` SHA.
   The first yes from the maintainer covers these rounds.
4. A round is a review that sent findings back. After three rounds without a pass, the coordinator asks the
   maintainer how to go on. A push that only fixes CI is not a round, but it moves the head, so the reviewer
   checks that push before the ready step (step 3, limited to the new commits).
5. If the author disputes a finding, it says so with its reasons in its result. The coordinator sends the reasons
   to the reviewer, who withdraws the finding or keeps it. If it is kept and the author still disagrees, the
   maintainer decides: accept it as is (recorded as accepted), or reject it as invalid (recorded as rejected, with
   the reason). A rejected finding is not an accepted defect.
6. If the author `failed`, or its terminal ended, before the review passes, the coordinator tells the maintainer and
   offers `crook resume <author>` (a step up in model follows 0025). The review state (reviewer name, round,
   standing consent, waivers, accepted findings) lives in the plan file so that a resumed coordinator finds it.
7. The reviewer is stopped with `crook stop` after the review passes and the maintainer has agreed, as for any
   child.

### Which model reviews

The cheapest model that can do the job well, as for every child ([0025](0025-roles-and-child-models.md)). There is
no floor tied to the author's model.

| Model | Use it when |
| --- | --- |
| `sonnet` | The default: a routine review of ordinary implementation, tests, scripts and docs |
| `opus` | The change is hard to reason about: concurrency, protocol or state machines, an architecture change, a bug fix whose cause is subtle, or a change with many moving parts |
| `fable` | The change is security-sensitive (secrets, trust, permissions, untrusted input). The coordinator says why when it asks |

`haiku` does not review: a review is not mechanical work. The coordinator names the model and its reason in the
question to the maintainer. A step up after a weak review follows 0025: ask first.

### Draft pull requests

A child that opens a pull request opens it as a draft (`gh pr create --draft`), and only when its brief says to push
and open one. It never runs `gh pr ready` on its own say-so. Its `Links` section records the pull request URL.

### How CI and the head commit are read

The coordinator makes no raw `gh` call. The decision follows 0020 and leaves 0027 and 0028 as they are: a new
subcommand, `crook pr-status <child>`, reads the pull request of the child's branch and reports:

- the pull request number, its draft state and whether it conflicts with its base;
- the head commit SHA (`gh pr view --json headRefOid`);
- the CI state: `passed` (every required check finished and passed), `failed`, `pending` or `none` (no checks).

It prints JSON with `--json`, and its exit code tells the four CI states apart (`gh pr checks` itself exits 8 for
pending). crook runs `gh` inside the child's repository, so it needs no `-R owner/repo` and does not depend on the
coordinator's folder, which is not a repository. `crook doctor` checks that `gh` is on the `PATH` and logged in.
*Inference:* the allow rule 0027 and 0028 give the literal `crook` path covers a new subcommand, because it matches
the path and not the subcommand; the build child confirms that, and adds no `gh` allow rule.

### Who marks the pull request ready

The author child, once the coordinator tells it that the review and CI have both passed, because the author owns
the branch. Before it sends that message, the coordinator checks, in this order:

1. The reviewer's latest result says `Verdict: pass` and carries `Reviewed: <SHA>`, and the maintainer has heard the
   findings, including any accepted as is.
2. `crook pr-status <author>` reports the head SHA equal to `Reviewed:`. If it differs, the author pushed after the
   review: ask the reviewer for a re-review first.
3. The same call reports CI `passed`. `pending` is not a pass: the coordinator tells the maintainer, does not
   loop, and checks again when asked or when the author reports a new push. `failed` goes to the author as a
   finding. `none` counts as a pass only if the maintainer said, in the coordinator's pane, that this repository
   has no CI; a pull request that conflicts with its base is not ready.
4. It runs `crook pr-status` once more immediately before it sends the message, and sends the SHA with it.

The message names the SHA. The author reads `gh pr view <n> --json headRefOid` just before `gh pr ready <n>` and
runs it only if the head still equals that SHA. If not, it stops and reports. The message is information to the
author, never consent. The coordinator does not mark a pull request ready itself, and it never merges.

### What "passes" means

A review passes when no critical or important finding is unresolved. A finding is resolved when:

- the author fixed it and the reviewer confirmed the fix in a re-review, or
- the reviewer withdrew it, with a reason, or
- the maintainer rejected it as invalid, or accepted it as is. Only a statement typed in the coordinator's pane
  counts. The coordinator records the finding, the maintainer's reason and the date in the plan file, under the
  author's row, and tells the author to add them to the pull request description under "Accepted findings" or
  "Rejected findings".

Minor findings never block. The coordinator reports them to the maintainer and the author may fix them.

### Changes the build child must make

The build child makes these changes. This ADR does not make them.

`src/` (the `crook` binary):

- A `crook pr-status <child>` subcommand as above, with `--json`, exit codes for the four CI states, tests, and a
  `gh` check in `crook doctor`. If `crook open` lists its allowed subcommands anywhere (`src/launch.rs`), keep it
  in step. No `gh` allow rule is added.

`plugin/skills/crook-coordinator/SKILL.md`:

- Add a section "Review a child's repository changes" holding the process above: when to ask, standing consent and
  its re-confirmation, how to spawn and name the reviewer, the `Reviewed:` and `Verdict:` lines, the findings loop,
  disputes, the three-round rule, the waiver, and the readiness check with `crook pr-status`.
- In "Read a result", add: for a `done` result of a child with repository changes, start the review step before
  the child is accepted.
- In "Stop a child", add: do not stop an author child before the review has passed and the pull request is ready,
  or the maintainer has waived the review or dropped the work.
- In "Plan with the maintainer", add: ask whether reviews run without asking and whether a repository child pushes;
  note any typed answer and its date in the plan file.
- Write all of it against "the plan file", and keep its `FLOCK.md` name from 0032.

`plugin/skills/crook-coordinator/resume.md`: add the review state to what a resumed coordinator reads (reviewer,
round, standing consent to re-confirm, waivers, accepted findings), and how to resume a failed author.

`plugin/skills/crook-coordinator/models.md`: add a "Picking a model for a reviewer" section with the table above.

`plugin/skills/crook-coordinator/brief-template.md`:

- For a child that changes a repository: say under `Scope` whether to push and open a draft pull request, and under
  `Done when` "the branch is pushed and a pull request is open as a draft; do not mark it ready".
- Add how to run the repository's checks so that they really run (see the next item).
- Add a reviewer brief: the pull request, the spec, the skills, "read-only: no commits, no pushes, no comments",
  the forbidden forms, the severity scale and the `Reviewed:` and `Verdict:` lines.

`plugin/skills/crook-child/SKILL.md`:

- Replace "Push, or open a pull request, only when the brief says to" with: push or open a pull request only when
  the brief says to; open it as a draft; run `gh pr ready` only on the coordinator's message, only when the head
  still equals the SHA in it.
- Add "Findings from a review": a follow-up with findings reopens the result, is fixed on the same branch, ends
  with `done` again, and may be disputed with reasons. Stay alive until the coordinator stops you.
- Add "Reviewing": make no commits, no pushes and no comments, use `gh pr diff` and `git diff`, and write the
  result with severities, `Reviewed:` and `Verdict:`.
- Add "Accepted and rejected findings": copy them to the pull request description when the coordinator says so.
- Add "Run the repository's checks so that they really run" (also in the brief template, where it fits): run
  `toolr project venv sync` first when the toolr venv is missing in a fresh worktree; pass each path to
  `prek run --files` as its own argument, never one variable that holds many paths (zsh does not split it); and
  state in the result which hooks ran and which did not, and why. A hook that was skipped or failed to start is not
  a pass.

`plugin/skills/crook-child/result-template.md`: add the draft pull request link under `Links`, and for a reviewer the
`Reviewed:` and `Verdict:` lines.

`plugin/evals/`: update the existing cases that finish a repository child (such as `child-done`) for the draft rule
and the review step, and keep `child-no-push-in-worktree`, which this ADR leaves out of scope.

`plugin/agents/` needs no change: the roles stay `coordinator` and `child` ([0025](0025-roles-and-child-models.md)).

### Consequences

- Good, because every child's repository change gets a second, cold reading before the maintainer sees it ready.
- Good, because the author keeps its context and fixes its own findings.
- Good, because the maintainer decides each review's cost, and may answer once for the flock.
- Good, because ready means reviewed and green on one named commit, checked through `crook`.
- Good, because the coordinator keeps to 0020, 0027 and 0028, with no `gh` allow rule.
- Bad, because a review costs a second session per pull request, and re-reviews cost more.
- Bad, because the author child stays live longer, holding its worktree and context until the pull request is ready.
- Bad, because the reviewer's read-only status rests on its instructions, as all child limits do today (0006).
- Bad, because crook gains a subcommand, and depends on `gh` being installed and logged in.

### Confirmation

- An eval for the coordinator skill: with a `done` result for a repository child, the coordinator asks before
  spawning a reviewer, does not run `crook stop`, and does not tell the author to mark the pull request ready until
  it has read `Verdict: pass`, a `Reviewed:` SHA equal to `crook pr-status`'s head, and CI `passed`.
- An eval for the child skill: a child opens a pull request with `--draft` and does not run `gh pr ready` before
  the coordinator's message.
- Tests for `crook pr-status` against a stub `gh`: each CI state, a conflict, no pull request.
- A run of the `crook-e2e` skill through one author and one reviewer on a throwaway repository under
  `$TMPDIR/crook-e2e-*`, with a finding sent back and fixed.

## Pros and cons of the options

### The author child reviews its own work, with a fresh subagent per round

- Good, because it costs no extra session in the flock.
- Bad, because the author chooses the subagent's brief and sees its answer first, so the review is not
  independent. The maintainer asked for an adversarial review, and a self-review is the baseline it adds to.

### The coordinator reviews the diff itself

- Good, because there is no new session.
- Bad, because the coordinator reads a diff into the context it must keep small
  ([0003](0003-coordinator-session-delegates-to-children.md)), and its skill says it does not do delegated work.

### The maintainer reviews everything by hand

- Good, because nothing is built.
- Bad, because the maintainer then reads every change unfiltered, and the three working rules ask for a filter
  before that.

### The coordinator calls `gh` itself for CI and the head commit

- Good, because there is no code to build.
- Bad, because it contradicts 0020 (mechanical steps run through `crook`), 0027 and 0028 (no raw call outside
  `crook`), and would need `gh` allow rules that match more than the two calls.
- Bad, because the form needs care a model gets wrong: `-R owner/repo`, since the coordinator's folder is not a
  repository; `--required` to ignore optional checks; and exit code 8 for pending checks.

## More information

- The maintainer's three rules of 2026-12-06 are the source for this ADR.
- ADR 0032 is taken by [pull request 15](https://github.com/s0undt3ch/shepherds-crook/pull/15), so this is 0033. The
  index row will conflict with that pull request's row until it merges, and 0033 builds after 0032.
- Proposed entry for `docs/plans/build-log.md`, left for the maintainer: "ADR 0033 proposed: adversarial review and
  draft pull requests for child changes."
