# shepherds-crook

crook runs a piece of work as a *flock*: one coordinator Claude Code session that plans with you and delegates to
child sessions, each with one brief, each reporting back through a result file. It is built on
[herdr-core](https://herdr.dev) (`hc`), which runs the sessions, and herdr-app, which shows them.

The release ships one archive: the `crook` binary, the Claude Code plugin (`plugin/`) with the coordinator and
child skills and hooks, and the herdr-app mod (`mod/`) that lists, creates, opens and closes flocks.

The design lives in [`docs/architecture/`](docs/architecture/README.md) as MADR decision records, and the build
plans in [`docs/plans/`](docs/plans/README.md).

## Install

crook needs [herdr-core](https://herdr.dev) (`hc`), herdr-app and Claude Code on `PATH`, and installs with mise,
through its packslip backend. Only a pre-release is published so far, and mise lists no versions for it, so name
the version:

```sh
mise use -g packslip:github.com/s0undt3ch/shepherds-crook@0.1.0-rc.1
crook setup
```

`crook setup` installs the herdr-app mod, points crook's `current` link at this version and prints a command to
trust each root folder in Claude Code once. `crook doctor` checks the install.

### From a clone

To run `main` before it is released, install crook from a clone. You need the clone's tags, because the version
counts from the latest release tag:

```sh
git clone https://github.com/s0undt3ch/shepherds-crook
cd shepherds-crook
mise trust
mise install
mise exec -- toolr project trust
mise exec -- toolr dev install
```

Drop the `mise exec --` when mise is active in your shell.

`toolr dev install` builds the release binary, lays it out with the plugin and the mod as a release archive does,
and installs it as a mise version of the same tool, such as `0.1.0-rc.2.dev.91`. Then it runs `crook setup` and
`crook doctor`. To update, pull and run it again. Running it twice at the same commit replaces that version's
install, so an edit to a tracked file ships without a commit. A new file under `plugin/` or `mod/` ships only once
it is `git add`ed, because the install takes the files git tracks.

crook compares versions as semantic versions, so a dev version sorts above the release it counts from, and above
the next one too: `0.1.0-rc.2.dev.91` is newer than `0.1.0-rc.2`. A release's `crook setup` after a dev install
therefore refuses to replace the newer mod and leaves `current` alone. To go back to a release:

```sh
mise use -g packslip:github.com/s0undt3ch/shepherds-crook@0.1.0-rc.1
rm -rf ~/.config/herdr-app/mods/crook ~/.local/share/crook/current
crook setup
```

The commit count is its own dotted number (`dev.91`), so `dev.100` sorts above `dev.99`. Before that, builds were
stamped `dev91`, one text identifier, and semantic-version order put `dev140` below `dev92`. A build in the new form
sorts below any `dev<N>` install of the same release, so `crook setup` refuses to replace that mod. If you installed
one, remove it once, with the same steps as the way back above, then install again:

```sh
mise uninstall packslip:github.com/s0undt3ch/shepherds-crook@0.1.0-rc.2.dev92
rm -rf ~/.config/herdr-app/mods/crook ~/.local/share/crook/current
toolr dev install
```

Use your own old version in the first line. The installs list with `mise ls`.

To open the crook dialog from a key, bind the mod in herdr-app's `keys.json`. Pick a key that no program needs:

```json
{
  "global": { "<your key>": "mod.open:crook" }
}
```

## Development

Tooling is pinned in `mise.toml`. Install it and the git hooks:

```sh
mise install
prek install
```

How to change the design, the ADRs and the docs: [CONTRIBUTING.md](CONTRIBUTING.md).

The v1 Rust CLI, its specs and its tests are on the
[`backup_crook_v1`](https://github.com/s0undt3ch/shepherds-crook/tree/backup_crook_v1) branch.

## Licence

See [LICENSE](LICENSE).
