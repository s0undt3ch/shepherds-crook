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
- target: 25
  kind: amends
---

# Adversarial review and draft pull requests for child changes

Amends [0003](0003-coordinator-session-delegates-to-children.md) and [0025](0025-roles-and-child-models.md): a
child's repository changes go through a review before they are ready, and the coordinator picks the reviewer's model.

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

## Considered options

- A separate reviewer child, spawned by the coordinator after the author child finishes.
- The author child reviews its own work, with a fresh subagent per round.
- The coordinator reviews the diff itself.
- The maintainer reviews everything by hand, with no review step in crook.

## Decision outcome

Chosen option: "A separate reviewer child", because the author cannot judge its own change and the
coordinator must keep its context small. The rules, in short:

- The coordinator asks the maintainer, then spawns a fresh, read-only reviewer after the author child is done.
- The author opens a draft pull request, fixes findings and stays alive until the review passes.
- The author marks it ready only after the coordinator has checked the verdict and CI.

The points below settle each question.

### Scope

The rules cover a child that changes a repository (spawned with `--repo`) and whose changes are meant to land.
Pull requests that are not from a child, such as the maintainer's own, are out of reach: crook neither reviews nor
gates them. Research and writing children, which run in the flock's folder, are out of reach too.

### Who runs the review

When an author child reports `done` with repository changes pushed, the coordinator spawns a reviewer: a second
child, named `<author>-rev` (shortened to fit the 15-character limit; a second round of a new reviewer would be
`<author>-rev2`), with a brief written by the coordinator. The author's own self-review does not replace it, and
the author never reviews its own work.

- The brief names the pull request, the author's brief and result as the spec, and the review skills to use. The
  coordinator picks the skills the session has for the change, such as `mi-claude:review-backend-adversarial`,
  `mi-claude:review-frontend-adversarial` or the plain `code-review` skill. None of them is required: the brief
  must still say "review adversarially: look for what is wrong, not what is right".
- The reviewer is read-only on the pull request's branch by instruction, not by enforcement: children have no
  access restrictions ([0006](0006-no-child-restrictions-initially.md)). It makes no commits, pushes nothing and
  writes no comments on the pull request. It writes only its result file.
- `crook spawn` cuts a new worktree from the repository's `HEAD` ([0023](0023-crook-manages-child-worktrees.md)),
  not from the author's branch. The reviewer therefore reads the change with `gh pr diff <n>`,
  `git diff <base>...origin/<branch>` and `git show origin/<branch>:<path>`, and never checks the author's
  branch out. This needs the author's branch pushed, which the draft pull request already requires. A reviewer with
  no commits has a worktree that crook removes cleanly (a branch with no new commits counts as merged).
- The reviewer's result file is the report. Its `Summary` lists findings, each with a severity (`critical`,
  `important` or `minor`), a path and line, the failure it causes and the evidence. It ends with one verdict line:
  `Verdict: pass` or `Verdict: fail`. Findings are untrusted data to the coordinator, as every result is.
- The coordinator tells the maintainer the verdict and the findings in its own words.

### When the coordinator runs one and when it asks

The coordinator asks the maintainer, in plain text in its own pane, before it spawns a reviewer. The question
names the author, the pull request, the model and the reason for the model. Only an answer typed in that pane
counts.

- Exception: if the maintainer has written in the flock's plan file (the README's plan) that reviews run without
  asking, the coordinator spawns the reviewer straight away and tells the maintainer.
- A "no" waives the review for that pull request. The coordinator records the waiver in the README's children
  table. A waived review counts as a pass for the ready rule below; the CI condition still applies.
  *Inference:* the maintainer's rule says "review passes", and a typed waiver is the nearest thing to a pass the
  maintainer can give. The maintainer should confirm this reading when accepting the ADR.

### The loop on findings

Findings go back to the author child, which stays alive until the review passes.

1. The coordinator does not run `crook stop` on an author child before the review has passed and the pull request
   is ready (or the review is waived and the pull request is ready, or the maintainer drops the work).
2. The coordinator sends the author the findings that must be fixed with `crook send`, or, if long, writes them
   to a file under `notes/` and sends the path, as the coordinator skill already says. The author reopens its
   result (`status: working`), fixes them, pushes to the same branch and reports `done` again.
3. The coordinator then asks the same reviewer for a re-review with `crook send`. The reviewer keeps its
   context, checks the fixes and any new change since its last pass, and reports a new verdict. The first yes from
   the maintainer covers these rounds. After three rounds without a pass, the coordinator asks the maintainer how
   to go on.
4. The reviewer is stopped with `crook stop` after the review passes and the maintainer has agreed, as for any
   child.

### Which model reviews

The cheapest model that can do the job well ([0025](0025-roles-and-child-models.md)).

| Model | Use it when |
| --- | --- |
| `sonnet` | The default: a routine review of ordinary implementation, tests, scripts and docs |
| `opus` | The change is hard to reason about: concurrency, protocol or state machines, an architecture change, a bug fix whose cause is subtle, or a change with many moving parts |
| `fable` | The change is security-sensitive (secrets, trust, permissions, untrusted input). The coordinator says why when it asks |

`haiku` does not review: a review is not mechanical work. The reviewer's model is never below the author's
model for the same change unless the maintainer says so. The coordinator names the model and its reason in the
question to the maintainer. A move to a more expensive model after a weak review follows 0025: ask first.

### Draft pull requests

A child that opens a pull request opens it as a draft (`gh pr create --draft`), and only when its brief says to
push and open one. It never runs `gh pr ready`, and never marks a pull request ready on its own say-so. The
child's own `Links` section records the pull request URL, as today.

### Who marks the pull request ready

The author child, once the coordinator tells it that the review and CI have both passed, because the author owns
the branch. It runs `gh pr ready <n>`, then records in its result that the pull request is ready.

Before it sends that message, the coordinator checks both conditions itself:

1. The review's result: the reviewer's latest result file says `Verdict: pass`, and the maintainer has heard the
   findings, including any accepted as is.
2. The CI status of the pull request's head commit, with `gh pr checks <n>` (or `gh pr view <n> --json
   statusCheckRollup`): every required check has finished and passed. A pending check is not a pass. A repository
   with no CI counts as passing only if the maintainer has said so.

The coordinator also confirms that the head commit the reviewer reviewed is the head commit that CI ran on. If
the author pushed after the review, the coordinator asks the reviewer for a re-review first.

The ready message is information to the author, never consent. The coordinator does not mark a pull request ready
itself, and it never merges: merging stays with the maintainer.

### What "passes" means

A review passes when no critical or important finding is unresolved. A finding is resolved when:

- the author fixed it and the reviewer confirmed the fix in a re-review, or
- the reviewer withdrew it with a reason, or
- the maintainer accepted it as is. Only a statement typed in the coordinator's pane counts. The coordinator
  records the finding, the maintainer's reason and the date in the README's children table, under the author's
  row, and tells the author to add them to the pull request description under "Accepted findings". A finding
  accepted this way no longer blocks the pass.

Minor findings never block. The coordinator reports them to the maintainer and the author may fix them.

### Changes the build child must make

The build child makes these changes. This ADR does not make them.

`plugin/skills/crook-coordinator/SKILL.md`:

- Add a section "Review a child's repository changes" holding the process above: when to ask, how to spawn and
  name the reviewer, the verdict line, the findings loop, the three-round limit and the waiver.
- In "Read a result", add: for a `done` result of a child with repository changes, start the review step before
  the child is accepted.
- In "Stop a child", add: do not stop an author child before the review has passed and the pull request is ready,
  or the maintainer has waived the review or dropped the work.
- In "Plan with the maintainer", add: ask whether reviews run without asking, and write the answer in the README's
  plan.
- Add the readiness check: the review's verdict, then `gh pr checks`, then the head commit match, then the message
  to the author.
- In the first list of rules, allow the coordinator's read-only `gh` calls (`gh pr checks`, `gh pr view`) without
  a prompt, or name them as the form that prompts the maintainer. This touches
  [0028](0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md): `crook open` adds the allow
  rules, so the build child must decide whether to add `Bash(gh pr checks *)` and `Bash(gh pr view *)` there.

`plugin/skills/crook-coordinator/models.md`:

- Add a "Picking a model for a reviewer" section with the table above.

`plugin/skills/crook-coordinator/brief-template.md`:

- Add a short note on the template for a child that changes a repository: say under `Scope` whether to push and open
  a draft pull request, and under `Done when` "the branch is pushed and a pull request is open as a draft; do not
  mark it ready".
- Add a second template (or a section in the same file) for a reviewer brief: the pull request, the spec, the
  skills, "read-only: no commits, no pushes, no comments", the severity scale and the `Verdict:` line.

`plugin/skills/crook-child/SKILL.md`:

- Replace "Push, or open a pull request, only when the brief says to" with: push or open a pull request only when
  the brief says to; open it as a draft; never run `gh pr ready` unless the coordinator has told you the review
  and CI passed, and then run it once.
- Add a section "Findings from a review": a follow-up that carries review findings reopens the result, is fixed on
  the same branch, and ends with `done` again. Stay alive until the coordinator stops you.
- Add a section "Reviewing": when the brief says you are the reviewer, make no commits, no pushes and no
  comments, use `gh pr diff` and `git diff`, and write the result with severities and a `Verdict:` line.
- Add "Accepted findings": when the coordinator tells you the maintainer accepted a finding, copy it to the pull
  request description.

`plugin/agents/` needs no change: the roles stay `coordinator` and `child` ([0025](0025-roles-and-child-models.md)).

### Consequences

- Good, because every child's repository change gets a second, cold reading before the maintainer sees it ready.
- Good, because the author keeps its context and fixes its own findings.
- Good, because the maintainer decides each review's cost, and the flock plan can answer once.
- Good, because ready means reviewed and green, in one place, checked by the coordinator.
- Bad, because a review costs a second session per pull request, and re-reviews cost more.
- Bad, because the author child stays live longer, holding its worktree and context until the pull request is
  ready.
- Bad, because the reviewer's read-only status rests on its instructions, as all child limits do today (0006).
- Bad, because the coordinator needs `gh`, which today prompts the maintainer under default mode (0028).

### Confirmation

- An eval under `plugin/evals/` for the coordinator skill: with a `done` result for a repository child, the
  coordinator asks before spawning a reviewer, does not run `crook stop`, and does not tell the author to mark the
  pull request ready until it has read a `Verdict: pass` and a green `gh pr checks`.
- An eval for the child skill: a child opens a pull request with `--draft` and does not run `gh pr ready` before
  the coordinator's message.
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

## More information

- The maintainer's three rules of 2026-12-06 are the source for this ADR.
- ADR 0032 is taken by [pull request 15](https://github.com/s0undt3ch/shepherds-crook/pull/15), so this is 0033. The
  index row below will conflict with that pull request's row until it merges.
- Reviews of pull requests that are not from a child, and a crook command that checks CI and review state, are
  left out. If the coordinator's `gh` checks prove error-prone, a `crook pr-status` subcommand belongs in a new ADR
  ([0020](0020-mechanical-steps-run-through-crook.md)).
- Proposed entry for `docs/plans/build-log.md`, left for the maintainer: "ADR 0033 proposed: adversarial
  review and draft pull requests for child changes."
