# hc and herdr-app spikes (2026-11-26)

Versions: hc 0.1.22, Claude Code 2.1.332. Children ran `claude --model haiku` to keep cost down.

Most spikes ran in a scratch hc core (`HC_SESSION` set, scratch `XDG_STATE_HOME` and `XDG_RUNTIME_DIR`),
as the hc docs ask for tests. Working folders were under `$TMPDIR/crook-e2e-spk.*`. S3 ran in the
maintainer's real core, because only that core is watched by herdr-app.

## 1. Does a child's turn end send a note to its parent?

**No.** A child replied "OK" and went `done`. With `draft_wait = 0`, the parent received nothing in 30
seconds.

Exit and blocked do send notes:

```text
<hc>t5 exiter exited (exit 3). Read: hc read t5</hc>
<hc>t6 kidq is blocked (question). See: hc read t6</hc>
```

Used by [0009](../decisions/0009-child-stop-hook-reports-completion.md).

## 2. What happens to `hc send` aimed at a blocked, dead or reused name?

**It fails loudly and never queues.**

| Target | Exit | `kind` |
| --- | --- | --- |
| Blocked (question on screen) | 9 | `blocked` |
| Killed, record kept | 11 | `finished` |
| Removed name | 3 | `not_found` |

A name relaunched after removal gets a new address and no stale messages.

Used by [0008](../decisions/0008-messages-over-hc-send-results-folder-inbox.md).

## 3. S1: does AskUserQuestion show as `blocked`?

**Yes.** Status:

```json
{"app":"claude-code","kind":"question","msg":"answer: Do you prefer red or blue? (Red · Blue)","state":"blocked"}
```

The parent got `<hc>t6 kidq is blocked (question). See: hc read t6</hc>`. Used by
[0010](../decisions/0010-human-input-through-hc-blocked.md).

## 4. S4: do children survive a coordinator restart?

- By default a child ends with its parent's program: two children ended when the parent was killed.
- With `--outlive-parent` the child lives, but its parent stays the dead address. Its later blocked note
  never reached the relaunched coordinator. `hc schema` has no re-parent call (only `parent`, `no_parent`,
  `outlive_parent`, `die_with_parent`).
- With the coordinator hosted in a shell (terminal program `sh`, Claude started inside it), a child survived
  Claude's `/exit` without `--outlive-parent`. After Claude was started again in the same terminal, the
  child's blocked note arrived there.

## 5. What reaches a host shell while Claude is not running in it?

- A child's exit note was not typed at all: it is lost.
- `hc send host2 "/tmp/results/kid.md"` returned exit 0, and the shell ran the text:
  `sh: /tmp/results/kid.md: No such file or directory`.

Used by [0011](../decisions/0011-shell-hosted-coordinator.md).

## 6. S2 (recast): do `hc run` children get a clean environment and a fixed session id?

v1's S2 asked about a `crook launch` binary, which the redesign drops. Recast:

- The real herdr-app core gives its shells only `CLAUDE_CONFIG_DIR` and the `HC_*` identity variables
  (`ps -E`, names only). No `CLAUDE_CODE_CHILD_SESSION`.
- A scratch core started from inside a Claude session passed that session's variables to every child.
  Children showed "Transcript saving is off — inherited CLAUDE_CODE_CHILD_SESSION marker".
- A scratch core started with those variables removed: two children had no session variables, their own
  `HC_TERMINAL_ID` (t1, t2), and no transcript warning.
- `claude --session-id <uuid>` was honoured: `<uuid>.jsonl` existed for both children.

Used by [0016](../decisions/0016-hc-preflight.md).

## 7. S3: can crook invent herdr-app space and tab ids?

**Yes, with the app open.**

- `hc run --label herdr.space=crook-s3 --label herdr.tab=crook-s3-a -- sh` made a space at once.
  `herdr-app ls` showed id `crook-s3`, named after its folder.
- `herdr-app do space.rename --id crook-s3 --name "crook effort s3"` worked.
- A second invented tab id gave a second tab in the same space. `tab.rename` exists (`herdr-app commands`).
- `herdr-app do space.close --id crook-s3 --confirmed true` ended both terminals.

Not tested: the app closed, then opened.

Used by [0015](../decisions/0015-spaces-from-herdr-labels.md).

## 8. S5: does `hc kill` leave a Claude session resumable?

**Yes.** After `hc kill` (exit 129), a new terminal running `claude --resume <uuid>` answered with the word
the killed session had replied earlier.

## 9. S6: hc API churn

hc 0.1.22. `hc schema` has `terminal.run` with `labels`, `outlive_parent` and `env`. Used by
[0016](../decisions/0016-hc-preflight.md).

## 10. Do directory grants prompt in every session?

| Case | Prompt? |
| --- | --- |
| `--add-dir D`, D never trusted | Yes: "Your answer holds for this session." |
| Same `--add-dir D` in a new session | Yes, again |
| Claude started in D and trusted, then `--add-dir D` and `--add-dir D/new-sub` | No |
| `--settings '{"permissions":{"additionalDirectories":["D2"]}}'`, D2 never trusted | No |

The prompt's own text: "Starting Claude Code in this directory and trusting it there lasts, and covers its
whole repository or everything below it."

Not checked: whether `additionalDirectories` without a prompt actually grants access.

Used by [0013](../decisions/0013-directory-access-through-trusted-roots.md).

## 11. Coordinator dies, children die, everything is resumed

Setup: a coordinator with a fixed session id, told a codename. Two children with fixed session ids:

- `busy`: mid-way through a shell loop writing `step 1` to `step 6`, five seconds apart;
- `asker`: had written `apple.txt`, then blocked on an AskUserQuestion.

Then `hc kill coord`:

- All three ended together (default parent lifetime).
- `busy`'s shell loop ran on for about 10 to 15 seconds after the kill and wrote two more steps (3 and 4),
  then stopped. In-flight commands are cut off part-way, not cleanly.

Then each was started again with `claude --resume <id>` in its original folder, the children with
`--parent coord` and this prompt: "You were killed by a restart and have just been resumed. Check what you
already did on disk, then finish your original task without redoing completed work."

- The coordinator remembered the codename. When the resumed `asker` blocked, the coordinator said it was
  "the same task as t13, resumed after a restart".
- `busy`'s transcript showed its command as "Interrupted". It read `steps.txt`, said "Steps 1–4 are
  already in steps.txt, so I'll append only steps 5 and 6", and did exactly that.
- `asker` saw `apple.txt` was done and asked its question again.

Caveat: the children redid nothing because the prompt told them to check the disk first, and the task's
state was easy to read from the disk. A task with hidden progress would need an explicit progress record.

## 12. Coordinator in a respawn loop

Host program: `sh -c "claude --session-id L '<first task>'; while :; do claude --resume L; done"`.

- After `/exit`, the Claude process under the loop changed (pid 62863 to 64523), running `--resume L`.
  The terminal address stayed the same (t17).
- The restarted coordinator still knew its codename.
- A child (`busy2`, an 8-step shell loop) kept running through two coordinator restarts and finished all 8
  steps.
- Sent during the restart gap: a child's exit note and an `hc send` message. Both reached the new Claude,
  merged onto one prompt line:
  `<hc>t19 ex3 exited (exit 5). Read: hc read t19</hc>Gap message: reply GAPOK if you can read this.`
  It answered `GAPOK`. Observed once; not a guarantee.
- `/exit` and Ctrl+C no longer end the coordinator: the loop restarts it. Ending it means ending the
  terminal (closing the pane or `hc kill`), which also ends its children.

## 13. hc templates, session ids and resuming

A template `worker.md` in the scratch core's `herdr-core/templates/`, with
`command: claude --model haiku --settings <hooks.json>`. The settings add a SessionStart hook that saves its
input to `roster/$HC_TERMINAL_ID.json`.

- `hc run --bg --name w1 worker "Reply with the single word TEMPLATED."` worked: `first_message.sent` was
  true, the first message was the template body followed by the task, and the child replied `TEMPLATED`.
- hc runs the template command as `sh -c '<command>'` (the terminal's argv).
- The hook wrote `t1.json` with `session_id`, `cwd`, `hook_event_name: SessionStart`, `source: startup`. The
  transcript `<session_id>.jsonl` existed.
- Extra arguments after the template name are dropped without an error:
  `hc run --bg --name w2 worker --session-id 1111… "Reply X."` kept the template's argv unchanged and got a
  new session id.
- Resume: `hc run --bg --name w1r sh -c "<template command> --resume <id> '<prompt>'"` answered from memory.
  The hook wrote `t3.json` with the same `session_id` and `source: resume`.

## 14. Child Stop hook and coordinator rescan, end to end

Throwaway hooks, not the real implementation.

- **Child Stop hook** (in the template's settings): finds its parent and name with `hc get $HC_TERMINAL_ID`,
  checksums `results/<name>.md`, and returns at once if the checksum matches its "delivered" mark. Otherwise,
  if the parent's status app is `claude-code`, it runs `hc send <parent> "Result updated: <path>"` and, only
  if that succeeds, saves the checksum as the mark.
- **Coordinator UserPromptSubmit hook**: for each result whose checksum differs from its mark, prints
  `Undelivered child result: <path>` and saves the mark.

Results:

| Case | Outcome |
| --- | --- |
| Child writes `answer: 42` | Coordinator got `<hc from="t5 wk">Result updated: …/results/wk.md</hc>`, read it, replied `answer: 42` |
| Child turn that changes nothing | Nothing sent |
| Child appends `answer: 43` while the coordinator is blocked on a question | Send refused; mark not updated |
| New coordinator prompt after that | The rescan hook's output reached the coordinator, which replied `last line: answer: 43`; mark updated |

## 15. Core stop, then the coordinator resumes its children from the roster (2026-11-27)

Stands in for a reboot: everything hc runs is lost at once. Scratch core, Haiku throughout.

Setup:

- A template `worker` whose settings add a SessionStart hook. The hook writes `roster/<hc name>.json` with
  the name, session id, folder, template and state (`active` unless already set).
- A coordinator with a fixed session id, told the codename MARMALADE.
- Three children under it: `steps` (a shell loop writing `step 1` to `step 10`, six seconds apart),
  `asker` (wrote `apple.txt`, then blocked on an AskUserQuestion), and `donekid` (replied and went `done`;
  its roster entry was then set to `done` by hand).

Then `hc server stop`, with `steps` at step 4:

- Every terminal ended at once. `hc ls --all` on the next core lists all four as `finished`,
  `reason: server_stop`, `signal: 9`.
- `steps.txt` stopped at step 4 and never moved. Unlike `hc kill` (spike 11), nothing ran on afterwards.
- No spike process was left (`pgrep` on the session ids and settings path found none).

Then the coordinator was resumed with `claude --resume <id>` and told to follow a resume file: read the
roster, check `hc ls`, and for each `active` entry with no live terminal run the template command plus
`--resume <session id>` through `sh -c`, as its own child.

- It remembered MARMALADE.
- It resumed `steps` and `asker`, and skipped `donekid` because its state was `done`.
- `steps` saw its command as "Interrupted", found steps 1 to 4 on disk, appended 5 to 10 and replied
  `STEPS DONE`. The file ended with exactly ten lines.
- `asker` saw `apple.txt`, did not rewrite it, and asked its question again.
- The new coordinator got `<hc>t6 asker-r is blocked (question). See: hc read t6</hc>`: parent notes work
  from resumed children.
- No trust prompts on resume: the folders had been trusted on the first start.

Other findings:

- Names of finished terminals can be used again after a core restart (`hc run --name coord` and
  `--name donekid` both succeeded). The spike resumed children as `asker-r` and `steps-r`, which made the
  name-keyed roster hook write duplicate entries. Resume under the original name.
- The coordinator's prompts never reached Claude, on first start or on resume. Cause, found in spike 16: the
  prompt came right after `--allowedTools "Bash Read"`, which takes several values and swallowed it.

Not covered: what hc and herdr-app restore when the maintainer logs in after a real reboot.

## 16. Roles as Claude Code agents from crook's plugin (2026-11-27)

hc reads templates only from `~/.config/herdr-core/templates` (`hc templates --help`); `hc run --help` has
no option to change it. This spike tests the alternative: a throwaway plugin with
`agents/tester.md` (`model: haiku`, body "Begin every reply with the exact token ROLE-OK"), launched as:

```sh
hc run --bg --name <n> --cwd <dir> \
  claude --plugin-dir <plugin> --agent tester --session-id <uuid> "Reply with the word PINEAPPLE."
```

| Case | Result |
| --- | --- |
| `--agent tester`, trusted folder | Haiku; replied `ROLE-OK PINEAPPLE`; `<uuid>.jsonl` exists |
| `--agent crookspk:tester` (plugin-qualified name) | Same |
| Control: `--plugin-dir` but no `--agent` | Opus (the default); replied `PINEAPPLE`, no token |
| `--agent tester --resume <uuid> "What word did you reply with before? Then say BANANA."` | `ROLE-OK My previous reply was PINEAPPLE. BANANA`, on Haiku |
| `--agent tester`, folder never trusted | Blocked on the trust dialog; after it was answered, the prompt ran: `ROLE-OK PINEAPPLE` |
| `claude --model haiku --allowedTools "Bash Read" "Reply with the word PINEAPPLE."` | Prompt never ran; Claude sat idle |

`first_message` is null for plain launches: hc does not track a prompt passed on Claude's command line.

## 17. A herdr mod that carries crook's plugin (2026-11-27)

herdr-app 0.1.18. A scratch mod `mods/crookspk/` under a scratch `HERDR_APP_HOME`, holding `mod.json`,
`main.js` and a `plugin/` folder (the spike 16 plugin). `init()` logged `appHome()`, `home()`, `checking()`
and `import.meta.url`, and wrote them to a file.

| Check | Result |
| --- | --- |
| `herdr-app check <mod>` with `plugin/` inside the mod folder | `check passed` |
| `appHome()`, no `HERDR_APP_HOME` | `~/.config/herdr-app` |
| `appHome()`, `HERDR_APP_HOME=<scratch>` | `<scratch>` |
| `import.meta.url` | `undefined` |
| `herdr.d.ts`: an API for the mod's own name or folder | None found |
| `claude -p --plugin-dir <mod>/plugin --agent tester "Reply with the word PINEAPPLE."` | `ROLE-OK PINEAPPLE` |

So a mod cannot learn its own folder name at run time. herdr's install rules say a renamed mod has "the
mod's own `mods/<name>/` paths" rewritten too, so a literal `mods/crook/plugin` in `main.js` follows a
rename. That rewrite is done by the installing agent, from the docs; not tested.

Not tested: the mod loaded live in the maintainer's real app; the warning `check` printed about a stranded
async task came from the spike's own file write.

## 18. crook installed by mise through packslip (2026-11-27)

mise 2026.11.14. The maintainer will install crook globally with mise's `packslip:` backend.

### What mise keeps from a release

- mise's packslip backend unpacks the whole archive into a per-version install folder, not just the
  executable (`install_artifact(…, ArchiveLayout::Declared, …)` in
  [`src/backend/packslip.rs`](https://github.com/jdx/mise/blob/HEAD/src/backend/packslip.rs)). A lone
  top-level folder in the archive is stripped.
- `packslip:github.com/jdx/hk@latest` installed into a scratch `MISE_DATA_DIR`. The hk tarball holds `hk`
  and `skills/`; the install folder `installs/packslip-github-com-jdx-hk/2.14.0/` held the same, plus mise's
  own `.mise-*` files.
- mise links `latest`, `2` and `2.14` to `2.14.0` in the tool's install folder.
- `mise upgrade` removes the version it upgraded from after `upgrade.prune_after` (24h here), or at once
  with `--prune`.

### PATH seen by a herdr-app mod

- The running herdr-app process has `PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin`.
- herdr-app's docs say Finder launches load the login shell's PATH for `exec`.
- The maintainer's login shell is fish. `fish -l` from an empty environment finds mise-installed tools
  (`jq` resolved to `~/.local/share/mise/installs/jq/1.8.2/jq`) and has the mise shims folder on PATH.
- Not tested: `exec("crook", …)` from a mod in the real app.

### Plugin folders that move or disappear

A fake mise layout: `1.0.0/plugin`, `1.1.0/plugin`, then `1.2.0/plugin`, and a `latest` link. Each plugin
has a `tester` agent ("Begin every reply with ROLE-<version>") and a Stop hook script at
`${CLAUDE_PLUGIN_ROOT}/hooks/stop.sh` that logs its version.

| Case | Result |
| --- | --- |
| `claude -p --plugin-dir <latest>/plugin` (link to 1.0.0) | `ROLE-1.0.0 PINEAPPLE`; the 1.0.0 hook ran |
| Live session started on `<latest>/plugin`; `latest` moved to 1.1.0 and 1.0.0 deleted; next prompt | Replied `ROLE-1.0.0 TWO` (agent text is read at start); the Stop hook ran 1.1.0's script |
| Live session started on `1.1.0/plugin` directly; 1.1.0 deleted; next prompt | Replied, then `Stop hook failed` |
| The first session resumed with `--plugin-dir <latest>/plugin` (now 1.2.0) after 1.0.0 was gone | Remembered ONE and TWO; the 1.2.0 hook ran. It still began replies with `ROLE-1.0.0`, likely copying its own history |

So a session must load the plugin through a path that survives a version being removed. A live session
can run an old agent text next to a newer version's hooks.

## 19. Picking up a new plugin version in a live session (2026-11-27)

Claude Code 2.1.332. The fake mise layout from spike 18, with `latest` moved to a new version and the old
folder deleted while a session runs. Each version also has a `crookver` skill that says "The crook version
is <version>".

| Case | Result |
| --- | --- |
| `/reload-plugins` typed into a live session (`hc send <t> "/reload-plugins"`) | `Reloaded: 22 plugins · 185 skills · 32 agents · 48 hooks …` |
| Prompt after the reload, told to use the token its current instructions give | Still `ROLE-1.2.0`: the `--agent` role text did not change |
| Kill, then `--resume` with `--plugin-dir` pointing at the new version | Still `ROLE-1.3.0`. The transcript holds only the old role text (`agentSetting: crookspk:tester`); resume reuses it |
| The session runs `hc send "$HC_TERMINAL_ID" "/reload-plugins"` itself | Accepted while it was working; `/reload-plugins` ran as soon as its turn ended |
| The `crookver` skill after that reload | `VERSION 1.5.0`; the old version's skill text was 1.4.0 |

So `/reload-plugins` brings in new skills and hooks, and a session can trigger it on itself. A session's
role text (`--agent`) is fixed for the session's whole life, resumes included.

`/reload-plugins` also reported "1 error during load"; not looked into, the spike plugin loaded.

## 20. A hook reloads its own session after an upgrade (2026-11-27)

Same fake layout, versions 2.0.0 and 2.1.0, with `latest` as the link. Each plugin has a `crookver` skill and
one hook script, `${CLAUDE_PLUGIN_ROOT}/hooks/version.sh`:

- on SessionStart it saves the plugin's version for the session id;
- on Stop it reads the version again through `${CLAUDE_PLUGIN_ROOT}`; if it differs, it runs
  `hc send "$HC_TERMINAL_ID" "/reload-plugins"` and, if that succeeds, saves the new version.

Hook log and screen:

| Time | Event |
| --- | --- |
| 10:18:40 | `start 2.0.0`; the skill answered `VERSION 2.0.0` |
| (then) | `latest` moved to 2.1.0, 2.0.0 deleted, prompt "Reply with the word TWO." |
| 10:18:52 | `check had=2.0.0 now=2.1.0`, `sent rc=0 {"started":true,"status":"working","turn":1}` |
| (then) | `/reload-plugins` ran in the session: `Reloaded: … 49 hooks …` |
| 10:19:12 | Next turn: the skill answered `VERSION 2.1.0`; `check had=2.1.0 now=2.1.0`, nothing sent |

The model was not involved. The send from inside the Stop hook did not block the hook. `/reload-plugins` did
not fire SessionStart again. The turn running when the upgrade lands still uses the old skills; the reload
applies from the next turn.

## 21. `exec` from a mod in the maintainer's real herdr-app (2026-11-27)

herdr-app 0.1.18, started by launchd (parent pid 1), as from the Finder or Dock. A throwaway overlay mod
`mods/crookspk-probe/` passed `herdr-app check`, was opened with `herdr-app do mod.open --name crookspk-probe`,
and wrote what its `exec` calls returned to a scratch file. Then it was closed and its folder, and the empty
`data/crookspk-probe/` the app made for it, were deleted. `herdr-app status` reported no errors afterwards.

| Call | Result |
| --- | --- |
| `exec("sh", ["-c", "command -v jq; command -v mise; command -v claude; command -v hc"])` | `~/.local/share/mise/installs/jq/1.8.2/jq`, `/opt/homebrew/bin/mise`, `~/.local/bin/claude`, `~/.local/bin/hc` |
| `exec("jq", ["--version"])` (a global mise tool) | `jq-1.8.2` |
| `exec("mise", ["--version"])` | `2026.11.14 macos-arm64 (2026-11-24)` |
| `PATH` seen by `exec` | the mise global install folders and `~/.local/share/mise/shims` |

So a `crook` installed with `mise use -g` will be found by the mod's `exec("crook", …)`, as long as the
login shell activates mise, as the maintainer's does.

## 22. `PATH` in a terminal of the maintainer's real hc core (2026-11-27)

One throwaway terminal in the real core (herdr-app's), started from a stripped environment
(`env -i HOME USER TMPDIR PATH=/usr/bin:/bin`) so the caller's `PATH` could not leak in:

```sh
hc run --bg --no-parent --no-notify --name crook-pathcheck --cwd ~ -- env
```

It ran `env` directly, as `hc run … claude` runs `claude`, and was removed with `hc rm` after reading.

- `PATH` was the core's, not the caller's: 67 entries, the mise global install folders first (for example
  `~/.local/share/mise/installs/ast-grep/0.51.3`), then `~/.local/share/mise/shims` at entry 47, then
  `~/.local/bin` and Homebrew.
- `SHELL` was `/opt/homebrew/bin/fish`; `HC_*` were the new terminal's own.

So a Claude session started by `hc run`, and the hooks it runs, find a `crook` installed with `mise use -g`:
through its install folder if it was installed when the core started, through the shims otherwise.

The install folders are fixed when the core starts. After an upgrade, the old version's folder stays ahead of
the shims in this `PATH` until mise prunes it (24 hours, spike 18) or the core restarts. Until then, hooks in
hc sessions run the old `crook`, while the mod and new shells run the new one. [inferred from the `PATH`
order; not run with two crook versions]

Follow-up: a shim is not tied to the `PATH` order. `~/.local/share/mise/shims/ast-grep --version` ran the
global version (`ast-grep 0.51.3`, rc 0) from a folder whose `mise.toml` was never trusted. Calling the shim
by its full path avoids the stale-folder problem above. Used by [0019](../decisions/0019-ship-crook-as-a-binary.md).

## 23. Passing `CROOK_BIN` to children, and a core started without Claude's variables (2026-11-27)

### `mise link` for a dev build

In a scratch mise (`MISE_DATA_DIR` and friends under `$TMPDIR`):

| Step | Result |
| --- | --- |
| `mise link packslip:github.com/s0undt3ch/shepherds-crook@dev <dev folder>` | Linked; `mise ls` shows `dev (symlink)` |
| `mise x -- crook`, `mise which crook` | Both found and ran the dev build |
| `mise reshim --force` | No `crook` shim, with the binary in the folder's root or in `bin/` |
| Control: `mise link jq@dev` with a fake `bin/jq`, same reshim | `jq` shim created |

So the shim cannot point at a dev build. Why only packslip versions get no shim is not known.

### A core started without Claude's variables

A scratch core (`HC_SESSION=cenv`), started with `hc server start` from inside this Claude session with the
[0020](../decisions/0020-mechanical-steps-run-through-crook.md) list removed (`CLAUDECODE`, `CLAUDE_PID`,
`CLAUDE_EFFORT`, `CLAUDE_CODE_SESSION_*`, `CLAUDE_CODE_CHILD_*`, `CLAUDE_CODE_MESSAGING_*`,
`CLAUDE_CODE_ENTRYPOINT`, `CLAUDE_CODE_EXECPATH`):

- A child started by a cleaned `hc run` had only `CLAUDE_CONFIG_DIR` and four user settings
  (`CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY`, `CLAUDE_CODE_ENABLE_FUNCTION_HOOKS`, `CLAUDE_CODE_ENABLE_TELEMETRY`,
  `CLAUDE_CODE_SUBAGENT_MODEL`).
- A child started next by an `hc run` that still had every variable got the same, clean set.
- Three Claude children showed no "Transcript saving is off" warning.

A first attempt that forgot to remove the variables from `hc server start` gave every child the marker and
the warning: the call that starts the core decides the environment of its terminals (the core's `hold`
process carried the caller's variables).

That first attempt failed because of zsh: the `-u NAME` flags were built into one string, and zsh does not
split an unquoted `$var` into words, so `env` got one argument and removed nothing. Build such lists as an
array, or run the wrapper in bash.

### `CROOK_BIN` to a child's hooks

A throwaway plugin whose Stop hook ran `"${CROOK_BIN:-$HOME/.local/share/mise/shims/crook}" hook stop` and
logged the path it chose. `CROOK_BIN` pointed at a fake dev `crook` that logged its arguments.

| Child | `CROOK_BIN` in its hook |
| --- | --- |
| `hc run … -- env CROOK_BIN=<dev> claude …` | Set; the dev `crook` ran with `hook stop` |
| `CROOK_BIN=<dev> hc run … -- claude …` (caller's environment only) | Unset; the hook fell back to the shim path |
| A parent terminal started with `env CROOK_BIN=<dev>`, which ran `hc run … -- env CROOK_BIN="$CROOK_BIN" claude …` | Set; the dev `crook` ran |

All three replied with their word. `hc run` has no option for one variable; the API's `terminal.run` takes an
`env` map (`hc schema`), but the `env` prefix in the argv is enough.

## 24. An effort's tree in the maintainer's real herdr-app (2026-11-27)

Three Haiku sessions in the real core, folders under `$TMPDIR/crook-e2e-tree.*`:

- `crookt-coord`: `--no-parent`, `herdr.space=crook-treetest`, `herdr.tab=crook-treetest-coord`;
- `crookt-kid1`: `--parent crookt-coord`, no `herdr.*` labels;
- `crookt-kid2`: `--parent crookt-coord`, `herdr.space=crook-treetest`, `herdr.tab=crook-treetest-kid2`.

Seen with `herdr-app shot` and `herdr-app ls`:

- The Agents sidebar drew `coord` with `crookt-kid1` and `crookt-kid2` under it, with tree lines, whether or
  not the child had a tab. The tree comes from `parent` alone (`mods/agents/main.js:173-183`).
- The space was named after the coordinator's folder (`coord`), not the effort; it needs `space.rename`
  ([0015](../decisions/0015-spaces-from-herdr-labels.md)).
- Tabs were named from each session's title ("COORD reply request", "KID2 reply request").
- `crookt-kid2` got its own tab at once. `crookt-kid1` had none.
- Clicking a sub-agent row with no pane peeks at it (`mods/agents/main.js:202`): an overlay with the session
  and a "keep" button. `terminal.keep` (the button) gave `crookt-kid1` a tab named `crookt-kid1` in the same
  space, and hc recorded `herdr.space` and `herdr.tab` labels on it, so the tab stays.
- The trust dialog in each child reached the coordinator as `<hc>t17 crookt-kid1 is blocked (permission)…</hc>`.

`space.close` ended all three; they were then removed with `hc rm`.

## 25. Renaming an effort's space and coordinator tab in the real herdr-app (2026-11-27)

One Haiku session in the real core with `herdr.space=crook-renametest` and `herdr.tab=crook-renametest-coord`.

| Step | `herdr-app ls` and the window |
| --- | --- |
| Start | Space `coord` (the folder's name), tab `1` |
| `herdr-app do space.rename '{"id":"crook-renametest","name":"rename test effort"}'` | `{"ok": true}`; space renamed |
| `herdr-app do tab.rename '{"id":"crook-renametest-coord","name":"coordinator"}'` | `{"ok": true}`; the tab bar showed `coordinator`, not the session's title |
| Another turn (`hc send`) | Both names kept; the Agents row read "rename test effort · coordinator" |
| `hc kill` the only terminal | The space went away |
| A new terminal with the same two labels | Space `coord`, tab `1` again |

So a rename lasts while the space has a terminal. An effort's space goes when its coordinator ends, and every
start must rename again.

The space was closed with `space.close` and the terminal removed with `hc rm`.

## 26. Worktree trust and choosing a child's model (2026-11-27)

A scratch core and a scratch git repository under `$TMPDIR/crook-e2e-wt.*`, with a throwaway plugin whose
`agents/child.md` sets `model: haiku`.

| Step | Result |
| --- | --- |
| `claude` in the repository | Trust dialog; accepted |
| `git worktree add -b crook/test/kid1 <repo>/.worktrees/test-kid1`, then `claude --agent child …` there | No trust dialog; replied `WORKTREE` on Haiku |
| `claude --agent child --model sonnet --session-id <id> …` | Replied on Sonnet: `--model` beats the agent file's `model` |
| `hc kill`, then `claude --agent child --model opus --resume <id> "What word did you reply with before? …"` | Replied on Opus with the earlier word: a resume can move a child to another model and keeps its conversation |

So a worktree inside a trusted repository needs no trust step of its own.

## 27. Which `crook` call forms a Bash allow rule can match (2026-11-28)

`claude -p --model haiku --permission-mode default --setting-sources project` in a scratch folder under
`$TMPDIR/crook-e2e-q21.*`, Claude Code 2.1.332. `CROOK_BIN` pointed at a stub that logs each call. Each run asked
the model to run one command verbatim, with or without one `--settings` allow rule. `permission_denials` and the
stub's log say whether the command ran.

| Command | Allow rule | Result |
| --- | --- | --- |
| `"${CROOK_BIN:-${MISE_DATA_DIR:-…}/shims/crook}" status demo --json` | `Bash("${CROOK_BIN:-…}" *)`, the rule `crook open` passes | Refused: "A variable in braces in this command can't be checked before it runs" |
| The same | None | Refused, same text |
| `"$CROOK_BIN" status demo --json` | `Bash("$CROOK_BIN" *)` | Refused: "A variable in this command can't be checked before it runs" |
| `"<absolute stub path>" status demo --json` | `Bash("<absolute stub path>" *)` | Ran |
| `<absolute stub path> status demo --json` | `Bash(<absolute stub path> *)` | Ran |
| `<absolute stub path> status demo --json` | None | Refused: "This command requires approval" |

So Claude Code checks a command for variables before it looks at the allow rules. A command that holds any
variable never matches a rule, and no rule spelling helps. A literal absolute path matches, quoted or not. The
`--settings` rule that `crook open` passes today can never match the coordinator's calls, so under `default`
mode every call asks the maintainer. Not checked: an interactive session, where the refusal would be a prompt
rather than a denial, and `auto` mode, where a classifier decides. The plugin's eval harness hit the same
refusal with four rule spellings (build log D105).

## 28. Which `Edit` and `Write` rule spellings match an absolute path (2026-11-28)

`claude -p --model haiku --permission-mode default --no-session-persistence` in a tier 3 run folder, with the run's
own `HOME` and Claude config and a copy of the login (build log D122), Claude Code 2.1.332. The flock folder was
passed with `--add-dir`. Each run asked the model to write or edit one file, with one `--settings` allow rule.
`permission_denials` and the file on disk say whether it ran. `<abs>` is the flock folder's absolute path, which
starts with `/`.

| Rule | Tool | Result |
| --- | --- | --- |
| None | Write | Refused |
| `Write(/<abs>/briefs/**)` (so `//…`) | Write | Refused |
| `Write(<abs>/briefs/**)` | Write | Refused |
| `Edit(/<abs>/briefs/**)` | Write | Ran |
| `Edit(/<abs>/briefs/**)` | Edit | Ran |
| `Edit(<abs>/briefs/**)` (one slash) | Write | Refused |
| `Edit(/<abs>/briefs/**)`, a file outside `briefs/` | Write | Refused |
| `Edit(/<abs>/README.md)` | Write | Ran |

So an `Edit` rule covers the Write tool too, a `Write` rule matches nothing, and an absolute path needs a second
leading slash. A `**` rule stays inside its folder. Not checked: a path holding glob characters (`*`, `?`, `[`), and a
folder reached through a symbolic link.

## 29. What the mod depends on in the app (2026-11-28)

The mod plan's M0.1 questions, answered in a second herdr-app window with its own `HERDR_APP_HOME`, hc core,
`HOME`, Claude config and a copy of the login, all under a tier 3 run folder. The app was started with `CROOK_BIN`
pointing at the run's shim, which runs the checkout's debug build. The mod was the checkout's `mod/`, copied into
`mods/crook/` once a second. The maintainer clicked and typed; the window was read with `herdr-app shot`,
`view.json` and `shared.json`. Claude Code 2.1.332, coordinator on Haiku, child on Sonnet.

1. `CROOK_BIN` reaches `exec` when it is in the app's environment at start: the dialog ran `crook status` through
   the shim. A normal launch after a login-shell export or `launchctl setenv` was not checked, because this window
   was started from a shell. Still open.
2. The overlay honours `height`: the dialog measured 560 by 460, as `mod.json` asks. It is modal: the maintainer
   could not reach the window behind it.
3. Not measured. Creating a flock finished before the maintainer could press Esc, so the dialog was busy for too
   short a time to matter.
4. The new space was in the Spaces list before the dialog closed, and the app switched to it by itself: with a
   second flock `view.json` showed `"active": "crook-two"`, and a third flock's space was selected in the shot taken
   after Create. No timing was taken.
5. Enter in a `Textarea` adds a new line and does not submit. Enter in the name `Input` creates the flock.

Also seen:

- A symbolic link `mods/crook` to the checkout's `mod/` did not reload on edits (waited 8 s). A real folder,
  kept in step by `rsync`, reloaded within about 4 s.
- The whole loop ran: brief, spawn, the child nested under the coordinator in Agents, peek and "keep", the
  child's result, `Result updated:` delivered by the Stop hook, the README updated, and `crook stop` after the
  maintainer agreed in the coordinator's pane.
- A sandbox with no trusted roots asked to trust the flock folder at start, then asked to add the flock's notes
  folder. Expected: [0013](../decisions/0013-directory-access-through-trusted-roots.md) trusts the roots once.
- 1Password takes ⌘⇧F system-wide, so the app never sees it. Herdr's ⌘P picker takes no entries from mods;
  `mod.json`'s `palette` entry shows in ⌘⇧P.
- The Haiku coordinator spawned without agreeing the plan first, and once ran `crook status` with the folder
  name (`2026-11-28-two`) instead of the slug. crook's error listed the slugs, and the next call used `two`.
- A mod with `"place": "left"` and a fresh folder name did not dock into the stock `main` layout, either while
  the app ran or after a restart, and Herdr never listed the folder in `seen.json`. A panel needs a layout that
  names it ([0029](../decisions/0029-each-flock-s-brief-links-and-repositories.md)).
- A throwaway Flocks panel (a separate mod in a `main` clone's sidebar, above Spaces) and a Properties overlay with
  task, links and repositories rendered, and `herdr-app check` passed them. Its edits were saved in the mod's own
  `data/` folder; crook did not see them.

## 30. What the Flocks dialog and the Flock window can rely on (2026-11-30)

The F0.1 questions of the flock-brief plan, answered in the same second herdr-app window as spike 29 (its own
`HERDR_APP_HOME`, hc core and run folder). A throwaway mod, `crook-spike30`, wrote what it saw to a log file under
the run folder. It was driven only by `herdr-app do` (`space.select`, `mod.open`, `overlay.close`), `herdr-app
shot` and `herdr-app status`: no pointer or keyboard. It was removed afterwards; the app was restarted once (for
check 2) and left running. The mod's own `mods/crook` and `mods/crook-panel` were not touched. The log is not
kept in the repository.

The probe: `mod.open` opened the mod as a dialog (no props), which logged `focused()` in `init`, opened a second
dialog from itself (as the Flocks dialog opens Properties) and a `window` overlay, and closed itself after 1.5 s.
The window carried `key: "spike30win"`, `keep: true` and props `{mode, flock, marker, nested}`. In its `render` it
logged `focused()` and `window()?.visible` whenever the space differed from the last render, and a
`watchFolder` loop on a folder holding a `roster.json` logged each wake. The probe replaced `roster.json` the way
crook does (a temporary file in the same folder, then `rename`, as `write_json_atomic` in `src/files/atomic.rs`).

1. **`focused()` in a dialog's `init` names the space the dialog was opened over: passes.** With `space.select`
   having shown `crook-blah` and `mod.open` after it, `init` logged `space: "crook-blah"`, its coordinator tab and
   terminal `t2` and the flock folder as `cwd`. The same held for the second dialog opened from the first, for the
   window opened from the first, and 1.5 s later, while the dialogs were open. Not checked: a dialog opened with
   the pointer or a key while a terminal was typing, and a space that was changing at the instant of opening.
2. **A `window` overlay with `key` and `keep` reopens after an app restart, with the props it was opened with:
   passes.** After `kill` of the sandbox app and a restart through `dev-app.sh`, the window came back by itself
   with `props()` equal to the original (nested objects and a string with quotes included), under a new overlay id
   (`o9` before, `o1` after). `windows.json` in the app home holds it under `"kept"` for the layout (`crook`) with
   its `mod`, `kind`, `key`, `width`, `height` and `props`. `overlay.close` on it emptied that entry, so a closed
   window does not come back. Watch for: on the restart `init` saw `focused()` as `null`, and the first `render`
   saw `cwd: null`; the next render saw the space. A window must not read `focused()` once in `init`.
3. **`hc send` while text sits half-typed at the coordinator's prompt: not run, by ruling R3.** hc holds a send
   while a person's draft is unfinished: `hc send --help` says so, and `hc --help` shows `draft_wait = 60`. Both
   texts were cited by the controller and not re-read in this spike. `Hc::send` therefore needs no test of
   its own; what is left is a slow send, which F2.2 treats as a `warning:` with the edit kept (ruling R3).
4. **A `window` copy redraws when the focused space changes, and `watchFolder` on a flock folder wakes it when
   `roster.json` is replaced: passes.** With the window painting (`window().visible` was `true`), `space.select`
   to another space made the window's next `render` see the new space with no other prompt. Replacing
   `roster.json` woke `watchFolder` and the window rendered the new content 27 ms later (wake at 381535, render at
   381562, ms since epoch). The wake carried the paths `roster.json` and its temporary file. With no timer
   in the window, nothing else could have caused either redraw.

Also seen:

- Before the restart the sandbox window reported `window().visible` as `false` (covered or on another macOS Space).
  A hidden window did not paint: `render` ran only when `herdr-app shot` forced a frame, so a `render` that follows a
  space change was seen only after a shot. `watchFolder` still woke while hidden (the wake was logged with no shot
  taken). After the restart the window was visible, and the redraws in check 4 came without a shot. A test of
  the window therefore needs a visible window, or a `shot` to force a frame.
- `mod.open` opens a dialog with no props, as 0029 says; the probe's props reached the window only because the
  dialog called `openOverlay` itself.
- `herdr-app check <mod folder>` takes the folder's path, not the mod's name, and the probe passed it.

## 31. Which `crook edit --where-it-stands` forms the coordinator's allow rule matches (2026-11-30)

Same method as 27: `claude -p --model haiku --permission-mode default --setting-sources project` in a scratch folder
under `$TMPDIR/crook-e2e-run.*`, Claude Code 2.1.332, in a tier 3 run's own `HOME` and Claude folder. One
`--settings` allow rule of the form `crook open` passes (`Bash("<absolute stub path>" *)`), and a stub at that path
that logs each argument. The model was asked to run one command verbatim. F6.2's S15 under `default` had shown a
prompt for a multi-line argument with double quotes inside.

| Command (after `"<stub>" edit demo --where-it-stands`) | Result |
| --- | --- |
| A: `'Done: x. Next: y. Blocked: none.'`, one line | Ran; stub got the 4 arguments; no denial |
| B: `'Done: the "ok" result. Next: y. Blocked: none.'`, one line with inner double quotes | Ran; no denial |
| C: `'Done: x.` newline `Next: y.` newline `Blocked: none.'`, the same text over three lines | Refused (`permission_denials` has the call); the stub log is empty |

So a newline inside the quotes defeats the rule and double quotes do not. The coordinator's skill now says to
write Where it stands on one line, as `Done: x. Next: y. Blocked: none.`. Not checked: a heredoc or stdin (the skill
forbids them), a single quote inside, and other control characters.

## 32. Does Claude Code send a resume command that hc's `keep` would run by itself? (2026-12-03)

hc 0.1.23's manual says `hc keep` (and `hc run --keep`) brings a lost terminal back "using the running program's
OSC 7577 resume command when available, and starts a shell otherwise". D52 found that a core loss brings crook's
terminals back as bare shells. If Claude Code sent that command, hc would restart a crook session by itself, with
Claude's own resume argv: no `--plugin-dir`, `--settings`, `--model`, `--add-dir` or `CROOK_BIN`, which crook passes
(`src/launch.rs:140-160`). `crook open` would then see a live agent and leave it be (D52), so the flock would run
without crook's plugin.

- **Static, Claude Code 2.1.334:** the binary has no `7577`, `]7577`, `7577;` or `0x1d99` (its JavaScript is
  searchable: `--resume` matches 164 times, `7501` matches 7).
- **Live, in a tier 3 run's own core (hc 0.1.23):** `hc run --bg --keep --name probe -- claude --model haiku` in a
  folder of the run; `trust.sh` answered the trust dialog. `hc get` showed `keep: true`, `status: idle`,
  `app: claude-code`. Its holder (picked by its socket, which was in the run's runtime folder) was killed with
  SIGKILL. Within 2 s hc had the same address `live` again, running `/bin/zsh -l` in the same folder, with no
  status and `keep` still true. No Claude process was left.

So today a kept crook terminal comes back as a shell, which D52 and `crook open` already handle. Watch for: a newer
Claude Code that sends OSC 7577. Recheck by searching the binary for `7577` when Claude Code's version changes.

Also seen: a holder killed with SIGKILL leaves its socket in the core's runtime folder, so `teardown.sh` keeps the
run; the socket was removed by hand. Not checked: what sets `keep` on crook's own terminals (crook's `hc run` passes
no `--keep`, `src/hc/client.rs:261-276`).

## 33. Can ast-grep replace the mod check's hand-written JavaScript parsing? (2026-12-04)

`toolr ci mod-check` checked the mod's `exec` calls with about 220 lines of Python that tokenised JavaScript by
hand and guessed a binding's scope by counting braces. Allowing the link opener that ADR 0029 names (`564f14b`)
needed more of the same. ast-grep 0.51.3 parses with tree-sitter's JavaScript grammar and takes rules
in YAML, with `ast-grep test` for each rule's valid and invalid cases. mise installs it as a prebuilt binary from
its GitHub release (aqua backend); it needs no Node.

- **Rules:** four, in `tools/ast-grep/rules`: every `exec` call runs `"sh"` with `crookArgv(...)`, or is
  `exec(v[0], v.slice(1), …)` inside a block that declares `const v = openUrlArgv(…)`; `exec` is only ever called
  directly; `exec` is imported from herdr under its own name, and herdr is never imported as a namespace or default;
  `lib.js` assigns `SHIM_SCRIPT` exactly the shim expression, as one single-quoted string.
- **Cases:** every case the Python tests had, plus a binding in another function, in a closed block and through
  `let`, pass `ast-grep test` (4 rules, 46 cases). A regular expression's `.exec`, a call in a comment or a string,
  and a call inside a template's `${}` are told apart by the parser, not by rules.
- **Real mod:** `ast-grep scan` finds nothing. A planted `exec("crook", ["stop"])` is reported at its line and
  column with exit 1. The `files: ["**/lib.js"]` filter also matches a copy of the mod outside the repository, which
  is how the pytest fixture runs it.

So the tokeniser goes. Two things narrow: aliased and namespace imports of herdr are refused instead of followed
(the mod has none), and `SHIM_SCRIPT` may no longer be built from strings joined with `+` (it is one string). The
shim rule holds a regex copy of `SHIM` from `tools/ci.py`; a test keeps the two equal.
