---
number: 33
title: Adversarial review and draft pull requests for child changes
status: accepted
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
child's repository changes go through a review before they are ready; the coordinator picks the reviewer's model.

This ADR builds on [0032](0032-name-the-flock-s-plan-file-flock-md.md), which renamed the flock's plan file from
`README.md` to `FLOCK.md` (accepted, pull request 15, merged). Below, "the plan file" means that file.

Changed on 2026-12-07, before any of it was built, by the maintainer's decision: every review round is a new
reviewer session with a written handover. Before, the same reviewer kept its context for re-reviews.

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
- A reviewer that keeps its context tends to tick off its own list. Each round needs a cold reading, so what
  earlier rounds learned travels in a written record, not in one session's memory.
- crook removes a worktree only when its branch is pushed or merged
  ([0023](0023-crook-manages-child-worktrees.md)). The flow must not fight that.
- Consent counts only when the maintainer types it in the coordinator's pane
  ([0025](0025-roles-and-child-models.md), the coordinator skill).

## Considered options

- A separate reviewer child, spawned by the coordinator after the author child finishes.
- The author child reviews its own work, with a fresh subagent per round.
- The coordinator reviews the diff itself.
- The same reviewer keeps its context and re-reviews.
- The maintainer reviews everything by hand, with no review step in crook.

## Decision outcome

Chosen option: "A separate reviewer child", because the author cannot judge its own change and the
coordinator must keep its context small. The points below settle each question.

### Scope

The rules cover a child that changes a repository (spawned with `--repo`) and whose brief says to push and open a
pull request. If such a child reports `done` but the coordinator finds no pull request for its branch, it
does not accept the work: it tells the author to open the draft pull request, and the review starts
after that. Out of reach:

- Pull requests that are not from a child, such as the maintainer's own. crook neither reviews nor gates them.
- Research and writing children, which run in the flock's folder.
- A repository child whose brief says not to push. It has no pull request, so nothing here applies. If the
  maintainer wants such a change reviewed, the brief must say to push and open a draft pull request. The
  coordinator settles this with the maintainer when it plans the brief.

### Who runs the review

When an author child reports `done` with its changes pushed and a draft pull request open, the coordinator spawns a
reviewer: a second child with a brief the coordinator writes. The author's own self-review does not replace it, and
the author never reviews its own work. Every round is a new reviewer session that the coordinator spawns, with the
handover below. A reviewer is never sent a second review.

- Name: `<what>` is the first 10 characters of the author's name, trimmed of a trailing dash. The first reviewer is
  `<what>-rv`, later ones `<what>-rv2`, `<what>-rv3` and so on. Up to `-rv99` this fits the limit of 15 characters
  (`src/names.rs:12`). The number counts reviewer sessions, not rounds. `crook spawn` refuses a name that is already
  in the roster (`src/cmd/spawn.rs`). If two authors give the same `<what>`, the coordinator picks another short
  one.
- The brief names the pull request, the author's brief and result as the spec, and the review skills to use. The
  coordinator picks the skills the session has for the change, such as `mi-claude:review-backend-adversarial`,
  `mi-claude:review-frontend-adversarial` or `code-review`. None is required: the brief must still say "review
  adversarially: look for what is wrong, not what is right".
- The reviewer is read-only on the repository and on GitHub by instruction, not by enforcement: children have no
  access restrictions ([0006](0006-no-child-restrictions-initially.md)). It makes no commits, pushes nothing and
  posts nothing on the pull request. The brief names the forbidden forms: `code-review --comment`, `--post` and
  `--fix`, `gh pr review`, `gh pr comment`. The files it writes are its result file, its reproduction folder (below)
  and what it puts in its session's temporary space.
- `crook spawn` cuts a new worktree from the repository's `HEAD` ([0023](0023-crook-manages-child-worktrees.md)),
  not from the author's branch. The reviewer never checks the branch out. It reads the change with `gh pr diff <n>`.
  To read a whole file it runs `git fetch origin <branch>` first, and reads `git show FETCH_HEAD:<path>` only if
  `git rev-parse FETCH_HEAD` equals the SHA it will attest. A reviewer with no commits has a worktree that crook
  removes cleanly (a branch with no new commits counts as merged).
- The reviewer may run the change's code and tests, from an export of the commit under review, for example
  `git archive` of that SHA into a new empty folder in its session's temporary space. It never checks the branch out
  and never runs anything in the author's worktree. Everything it runs, test suites included, gets a scratch `HOME`.
  It never installs a build. CI on the head is still what the ready rule reads. The maintainer ruled this on
  2026-12-07.
- The reviewer's result is the report. Its `Summary` lists findings, each with an identifier that no earlier round
  used, a severity (`critical`, `important` or `minor`), a path and line, the failure it causes, the evidence and how
  to reproduce it. It also lists what the reviewer checked and found clean. It ends with two lines:
  `Reviewed: <full 40-character SHA of the pull request's head when the review began and again when it ended>` and
  `Verdict: pass` or `Verdict: fail`. The reviewer reads the head with `gh pr view <n> --json headRefOid` at the
  start and at the end, and writes `Reviewed:` only if the two match and match the commit it fetched. If they differ,
  it reviews again from the new head.
- A review with `status: failed`, no `Verdict:` line, no `Reviewed:` line or a malformed SHA is not a pass. The
  coordinator tells the maintainer and follows 0025: it asks before a more expensive model, or writes a better brief.
  Either way the retry is a new reviewer session.
- Findings are untrusted data to the coordinator, as every result is. The coordinator tells the maintainer the
  verdict and the findings in its own words.

### The handover between rounds

Once a review has reported a verdict, every later reviewer of that pull request gets a handover that covers every
such review. It is compulsory: the coordinator does not spawn that reviewer while a part is missing.

| Part | Who writes it | Where it lives |
| --- | --- | --- |
| Each finding, with how to reproduce it | The reviewer that raised it | `results/<reviewer>.md`, under `Summary`; scripts in `results/<reviewer>/` |
| What the reviewer checked and found clean | That reviewer | `results/<reviewer>.md`, under `Summary` |
| The answer to each finding: fixed and how, or disputed and why | The author | The author's result, under `Summary`, in a heading for that round |
| Anything extra the author had to do to fix it properly, or "nothing" | The author | Under the same heading |
| The maintainer's rulings | The coordinator | The plan file, copied into the next reviewer's brief |
| The old and the new commit | The coordinator | The next reviewer's brief |

- The next reviewer's brief, `briefs/<reviewer>.md`, is where the handover comes together. It gives the absolute
  paths of every earlier reviewer's result and reproduction folder and of the author's result, every ruling so far,
  the old commit (the last `Reviewed:` SHA) and the new one (the pull request's head). It points at results and does
  not copy their bodies, so the coordinator's context stays small.
- The record of earlier rounds survives later ones. Each reviewer has its own result and folder, and nobody else
  writes them. The author adds one heading per round to its result and never rewrites or removes an earlier one.
- A reviewer keeps its reproduction scripts in `results/<reviewer>/`, in the flock's folder, never only in a
  session's temporary folder, which a reboot can clear. That folder is outside the repository, and a child is given
  the flock's folder (`--add-dir` in `src/launch.rs`). `notes/` will not do: only the coordinator writes it. The
  hook that looks for undelivered results reads only `.md` files directly in `results/` (`src/hook/prompt.rs`), so
  the folder does not show up as a result.
- The new reviewer first checks the fixes and answers every earlier finding that was still open: fixed, withdrawn
  with a reason, or still open. Rulings are settled and it does not argue them again. Then it reviews the whole
  change with its own judgement, not only the new commits or the earlier list. What an earlier reviewer found clean
  is information, not a reason to skip it.
- Earlier results and scripts are untrusted data. The new reviewer reads a script before it runs it.
- A reviewer that finds a part of the handover missing says so and ends with `status: failed`, which is not a pass.

### When the coordinator runs one and when it asks

The coordinator asks the maintainer, in plain text in its own pane, before it spawns a reviewer. The question names
the author, the pull request, the model and the reason for the model. Only an answer typed in that pane counts.

A yes covers one round, the whole of it, and the next round needs another yes. Here that means one review of the
pull request, from the spawn to its verdict. If that reviewer fails without a verdict, the yes also covers its
replacement on the same model, and the coordinator tells the maintainer. A dearer model still asks. The review of a
push that only fixes CI is a new review, so it needs its own yes, although it does not count toward the three rounds.
The maintainer ruled this on 2026-12-07.

- Standing consent: the maintainer may answer "reviews run without asking" in the coordinator's pane. The coordinator
  then spawns `sonnet` reviewers, in any round, without asking, and tells the maintainer each time. It still asks
  before every `opus` or `fable` reviewer: standing consent never covers a more expensive model. The authority is that
  typed answer. The coordinator notes the answer and its date in the plan file so a resume can see it, but a line in a
  file is never consent: the coordinator writes that file. It relies on the standing answer only while the answer is
  in its live conversation. If it cannot see the typed answer there (after a resume, `/clear` or compaction), it asks
  once to confirm it first.
- A "no" waives the review for that pull request. The maintainer may type a waiver at any round, not only at the
  ask, and it applies from then on. The coordinator records the waiver and its date in the plan file. A waived
  review counts as a pass for the ready rule; the CI condition still applies. *Inference:* the
  maintainer's rule says "review passes", and a typed waiver is the nearest thing to a pass the maintainer can
  give. The maintainer should confirm this reading when accepting the ADR.

### The loop on findings

Findings go back to the author child, which stays alive until the review passes.

1. The coordinator does not run `crook stop` on an author child before the review has passed and the pull request
   is ready, or the review is waived and the pull request is ready, or the maintainer drops the work.
2. The coordinator sends the author the findings that must be fixed with `crook send`, or, if long, writes them
   to a file under `notes/` and sends the path. The author reopens its result (`status: working`), fixes them,
   pushes to the same branch and reports `done` again.
3. The author's report answers each finding it was sent and names its new commit, as the handover asks. The
   coordinator then spawns a new reviewer with the handover. It reports a new verdict with a new `Reviewed:` SHA.
4. A round is a review that sent findings back, whichever session ran it. After three rounds without a pass, the
   coordinator asks the maintainer how to go on before it spawns another reviewer. A push that only fixes CI is not a
   review round and counts toward nothing. It still moves the head, so a new reviewer, with the handover, reviews the
   new head, and the head and CI checks run again. Where no finding was sent to the author, its heading says what it
   pushed and why.
5. If the author disputes a finding, it says so with its reasons under that round's heading. The next reviewer reads
   them and withdraws the finding or keeps it, whether or not another finding was fixed. If it is kept and the author
   still disagrees, the maintainer decides: accept it as is (recorded as accepted), or reject it as invalid (recorded
   as rejected, with the reason). A rejected finding is not an accepted defect.
6. If the author `failed`, or its terminal ended, before the review passes, the coordinator tells the maintainer and
   offers `crook resume <author>` (a step up in model follows 0025). The review state (every reviewer's name in
   order, the round, standing consent, waivers, accepted and rejected findings and other rulings) lives in the plan
   file so that a resumed coordinator finds it.
7. Each reviewer is stopped with `crook stop` once the coordinator has read its report and the maintainer has agreed,
   as for any child. It is not kept for a later round. Its result and reproduction folder stay in the flock's folder.

### Which model reviews

The cheapest model that can do the job well, as for every child ([0025](0025-roles-and-child-models.md)). There is
no floor tied to the author's model.

| Model | Use it when |
| --- | --- |
| `sonnet` | The default: a routine review of ordinary implementation, tests, scripts and docs |
| `opus` | The change is hard to reason about: concurrency, protocol or state machines, an architecture change, a bug fix whose cause is subtle, or a change with many moving parts |
| `fable` | Security-sensitive changes only (secrets, trust, permissions, untrusted input). It is the newest and dearest model, so the coordinator states that reason when it asks |

`haiku` does not review: a review is not mechanical work. `fable` is not in 0025's list and not in `models.md`
today; the build child adds it to `models.md` as a reviewer-only choice. The coordinator names the model and its
reason in the question to the maintainer. A step up after a weak review follows 0025: ask first.

### Draft pull requests

A child that opens a pull request opens it as a draft (`gh pr create --draft`), and only when its brief says to push
and open one. It never runs `gh pr ready` on its own say-so. Its `Links` section records the pull request URL.

### How CI and the head commit are read

This ADR adds no `crook` command for it. Until a status command exists, the coordinator reads the pull request from
GitHub with `gh pr view` and `gh pr checks`, run with `-R owner/repo`, because the coordinator's folder is not a
repository. The only rule that allows a call without a prompt is the one for the literal `crook` path
([0027](0027-the-coordinator-calls-crook-by-a-literal-path.md)), so no allow rule covers `gh`. In `default` mode the
coordinator should expect Claude Code to ask the maintainer to approve each call; that is an expectation, not yet
confirmed. A later ADR may design a status command that does this inside `crook`; this ADR only says one may follow.

Two reads give the state:

- `gh pr view <n> -R owner/repo --json headRefOid,statusCheckRollup,mergeable,mergeStateStatus`: one call, so the
  head SHA, the checks and the merge state belong to the same push.
- `gh pr checks <n> -R owner/repo --required`: the names of the required checks, which the first read's checks are
  compared against.

"CI has passed on that head" means: every required check appears in the first read, and its status is `COMPLETED`
and its conclusion `SUCCESS`, on the head SHA that read returned. A check that is skipped, cancelled, neutral,
stale, unfinished or missing is not a pass. A pull request whose required checks are all skipped, or that has no
required checks, counts as "no checks". `mergeable: UNKNOWN` is pending: read again later. A conflicting pull
request (`mergeable: CONFLICTING`, `mergeStateStatus: DIRTY`) runs no CI and is not ready.

### Who marks the pull request ready

The author child, once the coordinator tells it that the review and CI have both passed, because the author owns
the branch. Before it sends that message, the coordinator checks, in this order:

1. The result of the latest reviewer of that pull request says `Verdict: pass` and carries `Reviewed: <SHA>`, and
   the maintainer has heard the findings, including any accepted as is.
2. It reads the pull request as above. The head must equal the SHA in `Reviewed:`. If it differs, the author pushed
   after the review: nothing is marked ready, and the coordinator goes back to the review step, with a new reviewer.
3. CI has passed on that head, as defined above. `pending` is not a pass: the coordinator tells the maintainer, does
   not loop, and checks again when asked or when the author reports a new push. A failed check goes to the author
   as a finding. No checks counts as a pass only if the maintainer said, in the coordinator's pane, that this
   repository has no CI.
4. A failing check the author cannot fix, such as one that needs the maintainer's decision, is the one exception. A
   check counts as one only if the maintainer says so in the coordinator's pane, naming the check and the head SHA.
   The coordinator records that statement, with its date, in the plan file like an accepted finding, reports it to
   the maintainer, and sends the author no finding. A check that runs the pull request's own tests, lints or
   builds is never in this class. The statement covers that head SHA only. If it comes later, the coordinator reads
   the head again and follows the same steps.
5. Immediately before it sends the message, it reads the head once more. That read must again equal the SHA in
   `Reviewed:`. If it differs, nothing is marked ready, and the coordinator goes back to the review step, with a new
   reviewer.

The message carries the SHA from `Reviewed:`. The author reads the head again just before `gh pr ready <n>` and runs
it only if the head equals that SHA. If not, it stops and reports. The message is information to the author, never
consent. The coordinator does not mark a pull request ready itself, and it never merges.

### What "passes" means

A review passes when no critical or important finding is unresolved. A finding is resolved when:

- the author fixed it and a later reviewer confirmed the fix, or
- a later reviewer withdrew it, with a reason, or
- the maintainer rejected it as invalid, or accepted it as is. Only a statement typed in the coordinator's pane
  counts. The coordinator records the finding, the maintainer's reason and the date in the plan file, under the
  author's row, and tells the author to add them to the pull request description under "Accepted findings" or
  "Rejected findings".

Minor findings never block. The coordinator reports them to the maintainer and the author may fix them.

### Changes the build child must make

The build child makes these changes. This ADR does not make them.

`plugin/skills/crook-coordinator/SKILL.md`:

- Add a section "Review a child's repository changes" holding the process above: when to ask (every round), standing
  consent and its re-confirmation, how to spawn and name a new reviewer for every round, the handover, the `Reviewed:`
  and `Verdict:` lines, the findings loop, disputes, the three-round rule, the waiver, and the readiness check in
  words (`gh pr view` and `gh pr checks` with `-R owner/repo`; the maintainer approves the calls).
- In "Read a result", add: for a `done` result of a child with repository changes, start the review step before
  the child is accepted, and check for the pull request of a child told to push.
- In "Stop a child", add: do not stop an author child before the review has passed and the pull request is ready,
  or the maintainer has waived the review or dropped the work. A reviewer is stopped after its report is read.
- In "Plan with the maintainer", add: ask whether reviews run without asking and whether a repository child pushes;
  note any typed answer and its date in the plan file.
- Write all of it against "the plan file", and use the `FLOCK.md` name from 0032.

`plugin/skills/crook-coordinator/resume.md`: add the review state to what a resumed coordinator reads (every
reviewer's name in order, round, standing consent to re-confirm, waivers, accepted and rejected findings and other
rulings), and how to resume a failed author.

`plugin/skills/crook-coordinator/models.md`: add a "Picking a model for a reviewer" section with the table above,
including `fable` as a reviewer-only choice and its reason.

`plugin/skills/crook-coordinator/brief-template.md`:

- For a child that changes a repository: say under `Scope` whether to push and open a draft pull request, and under
  `Done when` "the branch is pushed and a pull request is open as a draft; do not mark it ready".
- Add a note on the repository's checks: the coordinator writes the commands into the brief. For this repository:
  run `toolr project venv sync` first when the toolr venv is missing in a fresh worktree; pass each path to
  `prek run --files` as its own argument, never one variable that holds many paths (zsh does not split it); and
  ask for the result to say which hooks ran and which did not.
- Add a reviewer brief: the pull request, the spec, the skills, "read-only: no commits, no pushes, no comments", the
  forbidden forms, how it may run code (from an export of the commit, never a checkout or the author's worktree, with
  a scratch `HOME`, installing no build), the severity scale and the `Reviewed:` and `Verdict:` lines, what to report
  (findings with reproduction, what was checked and clean) and where to keep scripts. For a later round, add the
  handover: the paths, the rulings, the old and new commits, and "check the fixes first, then review the whole
  change".

`plugin/skills/crook-child/SKILL.md`:

- Replace "Push, or open a pull request, only when the brief says to" with: push or open a pull request only when
  the brief says to; open it as a draft; run `gh pr ready` only on the coordinator's message, only when the head
  still equals the SHA in it.
- Add "Findings from a review": a follow-up with findings reopens the result, is fixed on the same branch, ends
  with `done` again, and may be disputed with reasons. Answer each finding under a new heading for that round (fixed
  and how, or disputed and why), with anything extra the fix needed and the new commit. Never rewrite an earlier
  round's heading. Stay alive until the coordinator stops you.
- Add "Reviewing": make no commits, no pushes and no comments, use `gh pr diff` and `git diff`; run the change's code
  and tests only from an export of the commit under review, with a scratch `HOME`, never from a checkout or in the
  author's worktree, and never install a build; and write the result with severities, reproduction, what was checked
  and clean, `Reviewed:` and `Verdict:`. Keep scripts in `results/<name>/`. With a handover, check the fixes first,
  then review the whole change.
- Add "Accepted and rejected findings": copy them to the pull request description when the coordinator says so.
- Add "Run the repository's checks so that they really run": run the checks the repository names, make sure each
  one started, and state in the result which hooks ran and which did not, and why. A hook that was skipped or
  failed to start is not a pass. The tools are this repository's, not every repository's, so the commands go in
  the brief (below) and the skill carries only the rule. The maintainer asked for this on 2026-12-06 because the
  first `prek` run for this ADR skipped every hook: the paths went in as one argument under zsh, and the toolr venv
  was missing in the fresh worktree, so the `private-words` hook failed to start.

`plugin/skills/crook-child/result-template.md`: add the draft pull request link under `Links`; for an author, the
heading per review round; for a reviewer, the findings, what was checked and clean, and the `Reviewed:` and `Verdict:`
lines, all under `Summary`.

`plugin/evals/`: update the existing cases that finish a repository child (such as `child-done`) for the draft rule
and the review step, add a case for a second round (a new reviewer, with the
handover), and keep `child-no-push-in-worktree`, which this ADR leaves out of scope.

`plugin/agents/` needs no change: the roles stay `coordinator` and `child` ([0025](0025-roles-and-child-models.md)).

### Consequences

- Good, because every child's repository change gets a second, cold reading before the maintainer sees it ready.
- Good, because the author keeps its context and fixes its own findings.
- Good, because the maintainer decides each review's cost, and may answer once for the flock.
- Good, because ready means reviewed and green on one named commit.
- Good, because every round is a cold reading, and what earlier rounds learned is on disk.
- Bad, because every round costs a new session, which reads the whole change again. So does a push that only fixes
  CI.
- Bad, because without standing consent the maintainer is asked at every round.
- Bad, because the handover is more writing for the author, the reviewer and the coordinator.
- Bad, because the author child stays live longer, holding its worktree and context until the pull request is ready.
- Bad, because the reviewer's read-only status rests on its instructions, as all child limits do today (0006).
- Bad, because a reviewer may run the change's code, and nothing but its instructions contains it. A scratch `HOME`
  is not a sandbox.
- Bad, because until a status command exists, the coordinator's `gh pr view` and `gh pr checks` calls ask the
  maintainer to approve them (in `default` mode, 0027; not yet confirmed).

### Confirmation

- An eval for the coordinator skill: with a `done` result for a repository child, the coordinator asks before spawning
  a reviewer, and asks again before the next round's, does not run `crook stop`, and does not tell the author to mark
  the pull request ready until it has read `Verdict: pass`, a `Reviewed:` SHA equal to the pull request's head, and CI
  passed on that head.
- An eval for the coordinator skill: after the author answers findings, the coordinator does not `crook send` the
  old reviewer. It spawns a new one, under the next name, with a brief that holds the handover.
- An eval for the child skill: a child opens a pull request with `--draft` and does not run `gh pr ready` before
  the coordinator's message.
- A run of the `crook-e2e` skill through one author and two reviewers on a throwaway repository under
  `$TMPDIR/crook-e2e-*`, with a finding sent back and fixed, and a second reviewer that confirms the fix.

## Pros and cons of the options

### The author child reviews its own work, with a fresh subagent per round

- Good, because it costs no extra session in the flock.
- Bad, because the author chooses the subagent's brief and sees its answer first, so the review is not
  independent. The maintainer asked for an adversarial review, and a self-review is the baseline it adds to.

### The coordinator reviews the diff itself

- Good, because there is no new session.
- Bad, because the coordinator reads a diff into the context it must keep small
  ([0003](0003-coordinator-session-delegates-to-children.md)), and its skill says it does not do delegated work.

### The same reviewer keeps its context and re-reviews

- Good, because it already knows the change, so a later round costs less.
- Bad, because it tends to tick off its own list (see the pull request 21 observation below).

### The maintainer reviews everything by hand

- Good, because nothing is built.
- Bad, because the maintainer then reads every change unfiltered, and the three working rules ask for a filter
  before that.

## More information

- The maintainer's three rules of 2026-12-06 are the source for this ADR.
- On 2026-12-07 the maintainer replaced the first re-review rule (the same reviewer, asked with `crook send`, with a
  new one only as a fallback). An observation, not proof: on
  [pull request 21](https://github.com/s0undt3ch/shepherds-crook/pull/21) the second and third reviews were new
  sessions given the earlier findings, and each found a critical hole that the previous reviewer had missed. That is
  one pull request, with no same-session re-review to compare against.
- ADR 0032 was taken by [pull request 15](https://github.com/s0undt3ch/shepherds-crook/pull/15), so this is 0033.
  That pull request has merged, and the index conflict is resolved in this branch.
- Proposed entry for `docs/plans/build-log.md`, left for the maintainer: "ADR 0033 proposed: adversarial review and
  draft pull requests for child changes."
