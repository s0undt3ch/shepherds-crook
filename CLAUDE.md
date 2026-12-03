# Agent notes

Read README.md for what this repository is.

- Never change an ADR's status yourself. Write new ADRs as `proposed`; the maintainer accepts or rejects them.
- Create and link ADRs with `adrs`, not by copying the template. If mise is not active in the shell, run it as
  `mise exec -- adrs …`.
- Before relying on how hc or herdr-app behaves, read the installed version's own docs, not your memory: they change
  between releases. `herdr-core --skill` is hc's manual, `herdr-app --skill` covers driving the window, and the app
  home's `AGENTS.md` and `herdr.d.ts` cover the mod API. Cite what you read in plans and the build log.
- Test against your own hc core (your own `HC_SESSION` and XDG folders) and folders under `$TMPDIR/crook-e2e-*`.
  Never touch the maintainer's real hc core, herdr-app or crook state without asking first.

@CONTRIBUTING.md
