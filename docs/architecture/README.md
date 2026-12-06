# Architecture

crook is being redesigned on top of herdr-core (`hc`) and herdr-app. The v1 code (a Rust CLI driving herdr
0.9.5) lives on the [`backup_crook_v1`](https://github.com/s0undt3ch/shepherds-crook/tree/backup_crook_v1)
branch.

Decisions are recorded as [MADR](https://adr.github.io/madr/) files in [`decisions/`](decisions/). Evidence
that decisions cite lives in [`research/`](research/).

## Statuses

- **Accepted**: decided by the maintainer.
- **Proposed**: a design call inferred from evidence, waiting for the maintainer to accept or reject it.
- **Rejected**: turned down by the maintainer; kept as a record.
- **Superseded by NNNN**: replaced; kept as a record.

## Decisions

| ADR | Title | Status |
| --- | --- | --- |
| [0001](decisions/0001-record-architecture-decisions.md) | Record architecture decisions with MADR | Accepted |
| [0002](decisions/0002-build-on-herdr-core-and-herdr-app.md) | Build on herdr-core and herdr-app | Accepted |
| [0003](decisions/0003-coordinator-session-delegates-to-children.md) | A coordinator session delegates to child sessions | Accepted |
| [0004](decisions/0004-flock-storage-location.md) | Flock storage: a default location, an optional notes root | Accepted |
| [0005](decisions/0005-markdown-for-herdr-md.md) | Write plain GitHub Markdown for herdr-md | Accepted |
| [0006](decisions/0006-no-child-restrictions-initially.md) | No access restrictions for children, initially | Accepted |
| [0007](decisions/0007-launch-children-with-hc-run.md) | Launch children with `hc run`, crook's agents and brief files | Accepted |
| [0008](decisions/0008-messages-over-hc-send-results-folder-inbox.md) | Messages over `hc send`; the results folder is the inbox | Accepted |
| [0009](decisions/0009-child-stop-hook-reports-completion.md) | A child Stop hook reports completion | Accepted |
| [0010](decisions/0010-human-input-through-hc-blocked.md) | Human input goes through hc's `blocked` status | Accepted |
| [0011](decisions/0011-shell-hosted-coordinator.md) | Host the coordinator in a shell | Rejected |
| [0012](decisions/0012-split-child-traffic-from-curated-notes.md) | Keep child traffic out of the notes root | Accepted |
| [0013](decisions/0013-directory-access-through-trusted-roots.md) | Directory access through trusted stable roots | Accepted |
| [0014](decisions/0014-state-in-files-and-labels.md) | State in files and hc labels, no database | Accepted |
| [0015](decisions/0015-spaces-from-herdr-labels.md) | Create herdr-app spaces with `herdr.space` labels | Accepted |
| [0016](decisions/0016-hc-preflight.md) | Preflight checks before using hc | Accepted |
| [0017](decisions/0017-resume-children-from-a-roster.md) | Resume children from a roster after a restart | Accepted |
| [0018](decisions/0018-coordinator-runs-claude-directly.md) | The coordinator terminal runs `claude` directly | Accepted |
| [0019](decisions/0019-ship-crook-as-a-binary.md) | Ship crook as a binary, installed by mise, that installs its herdr mod | Accepted |
| [0020](decisions/0020-mechanical-steps-run-through-crook.md) | Mechanical steps run through `crook` subcommands | Accepted |
| [0021](decisions/0021-show-flocks-with-herdr-apps-own-tree.md) | Show a flock with herdr-app's own space, tab and agent tree | Accepted |
| [0022](decisions/0022-rust-fresh-code-v1-tooling.md) | Rust, fresh code on main, v1's tooling reused | Accepted |
| [0023](decisions/0023-crook-manages-child-worktrees.md) | crook creates and removes child worktrees | Accepted |
| [0024](decisions/0024-flock-file-formats.md) | File formats for the roster, briefs, results and delivery marks | Accepted |
| [0025](decisions/0025-roles-and-child-models.md) | Two roles; the coordinator picks each child's model | Accepted |
| [0026](decisions/0026-config-file.md) | crook's settings live in an XDG config file | Accepted |
| [0027](decisions/0027-the-coordinator-calls-crook-by-a-literal-path.md) | The coordinator calls crook by a literal path | Accepted |
| [0028](decisions/0028-the-coordinator-s-hc-calls-and-brief-writes-under-default-mode.md) | The coordinator's hc calls and brief writes under default mode | Accepted |
| [0029](decisions/0029-each-flock-s-brief-links-and-repositories.md) | Each flock's brief, links and repositories | Accepted |
| [0030](decisions/0030-the-flock-window-shows-each-repository-and-the-children-working-in-it.md) | The Flock window shows each repository and the children working in it | Accepted |
| [0031](decisions/0031-the-flock-window-shows-each-child-s-branch-and-every-state-a-child-can-be-in.md) | The Flock window shows each child's branch and every state a child can be in | Accepted |
| [0032](decisions/0032-name-the-flock-s-plan-file-flock-md.md) | Name the flock's plan file FLOCK.md | Accepted |
| [0033](decisions/0033-adversarial-review-and-draft-pull-requests-for-child-changes.md) | Adversarial review and draft pull requests for child changes | Accepted |
| [0034](decisions/0034-a-worktree-s-ignored-files-do-not-keep-it.md) | A worktree's ignored files do not keep it | Accepted |

## Open questions

- **Names.** Settled: "crook" for the tool, "flock" for one piece of work (a bug, a feature, an
  investigation). The spike report keeps "effort", the earlier working name, where it records what ran.
- **herdr-app with the window closed.** Do labelled terminals show up when the app opens later? See
  [research](research/2026-11-26-hc-herdr-app-spikes.md).
- **Login after a reboot.** What do hc and herdr-app restore when the maintainer logs in again? Needs a real
  reboot; the roster resume of [0017](decisions/0017-resume-children-from-a-roster.md) is tested only after a core
  stop (spike 15).
- **A crook panel.** What herdr-app's tree cannot show: children in the roster with no live terminal, each
  child's role, links to its brief and result. Left out of [0021](decisions/0021-show-flocks-with-herdr-apps-own-tree.md).
- **Packaging.** Settled by [0019](decisions/0019-ship-crook-as-a-binary.md). A mise shim hands over to the
  install folder, checked with another tool; the first release confirms it for crook.

## Writing a new ADR

Run `adrs new "<title>"` from the repository root. It takes the next free number and fills in
[`decisions/.adr-template.md`](decisions/.adr-template.md) (configured in `.adrs.toml`). Fill it in and add a row
above. Use `adrs link <new> Amends <old>` or `adrs link <new> Supersedes <old>` to record links in both ADRs'
frontmatter, and `adrs doctor` to check the folder (it also runs as a pre-commit hook).
