# Flocks

One dialog for crook flocks, opened from the command palette as "Flocks". It lists the active flocks, starts a
new one, reopens a paused one, edits a flock's properties and closes one. It draws no flock tree: the app's own
Spaces and Agents sidebars show the flock. A Flock window shows the focused space's flock brief beside the work.

## What you see

A dialog 640 px wide and 700 px high, in the look of the shipped `worktree` dialog. The list view has the title
"Flocks" with "Esc" on the right, a first row "+ New flock…", then one row per active flock with its slug, the
date from its folder name, the first line of its Where it stands when set, and a "running" (accent) or "paused"
(dim) badge. The selected flock row shows three buttons, "Open", "Edit…" and "Close…". A footer reads
"↑↓ choose · ↵ open · e edit · esc close".

The New flock view has a Name field with a hint, optional What and Why fields, collapsed Links and Repositories
sections, and Back and Create buttons. The Properties view, "Properties of <slug>", has What, Why, Where it stands,
Links and Repositories, and Back, "Show flock window" and Save buttons. The "This space" view has "New flock from
this space", "Add this folder to a flock…" and "All flocks". The close confirm names the flock, says what closing
does, and has Cancel and "Close flock".

## How it behaves

- On open it runs `crook status --json`. While that runs the list shows "…"; if it fails the list shows crook's
  message in the `blocked` colour and a Retry button.
- The first status answer picks the opening view, once: a flock's space opens its Properties, another space with
  a folder opens "This space", and anything else stays on the list. A dialog opened for a flock's Properties
  (from the Flock window's Edit…) opens that flock.
- A flock is "running" when its coordinator terminal (labelled `crook.flock`, not `crook.child`) is live and
  the app sees an agent in it. A live bare shell counts as paused, so Open runs `crook open`. The list follows
  `terminals()` without polling.
- Open on a running flock selects its space. Open on a paused flock runs `crook open <slug>`, then selects the
  space once the app lists it (up to 10 s).
- Create runs `crook new <slug>`, adding `--what=<text>` and `--why=<text>` when they are not empty, and
  `--link <label> <url>` and `--repo <path>` for each link and repository. A text is one `=` argument, so a
  leading dash stays a value; a link's label and URL are separate items. While crook runs the fields are
  read-only and Esc is ignored. A failure shows crook's first stderr line that is not a warning under the form.
- Save in Properties runs one `crook edit <slug>` with only the fields that changed: `--what=`, `--why=`,
  `--where-it-stands=` (empty clears it), `--add-link`, `--remove-link`, `--add-repo` and `--remove-repo`. With no
  change it only returns to the list.
- "Add this folder to a flock…" opens the pick view of active flocks. Picking one runs
  `crook edit <slug> --add-repo <folder>`. crook stores the top of the repository holding the folder, even when the
  folder is inside it, and prints a `stored <top> …` line. It refuses a folder outside git, and the dialog shows
  crook's message.
- Close runs `crook close <slug>` after the confirm. The toast lists each `kept worktree …` line crook printed on
  stderr, without its `warning:` prefix; other warnings are ignored.
- "Show flock window" in Properties closes the dialog and opens the Flock window: a 380 px window overlay (kind
  `window`, key `crook-flock`, `keep: true`). It shows the focused space's flock: slug, What, Why, Where it stands,
  Links and the repository tree (each repository with its children, their state and branch), or "No brief yet"
  when all three texts are empty. It reads that one flock with `crook status <slug> --json`. Its Edit… opens that
  flock's Properties, and × closes it. It takes no keyboard and redraws when something in the flock's folder changes.
- The footer adds "Run `crook setup` to update this dialog." when `mods/crook/.crook-version` differs from the
  binary's version.

## Built from

- `mod.json`: `"place": "none"`, an overlay of kind `dialog` at 640 by 700, and one palette entry running
  `mod.open` with `{ "name": "crook" }`.
- `main.js`: one `View` from `gpui-kit`, with the root id `crook-root`. It imports `div` from `gpui-kit`,
  `v_flex`, `h_flex`, `InputState`, `Input`, `TextareaState` and `Textarea` from `gpui-base`, and `run`, `props`,
  `focused`, `openOverlay`,
  `closeOverlay`, `watchFolder`, `theme`, `spaces`, `terminals`, `exec`, `home`, `appHome`, `readTextFile`,
  `notify`, `checking`, `pickFolder` and `window` from `herdr`.
- `lib.js`: pure functions, no imports. `newArgs` and `editArgs` build the `crook new` and `crook edit` arguments.
- Every crook call is `exec("sh", ["-c", SCRIPT, "crook", ...args], { cwd: home(), timeout: 120000 })`, where
  `SCRIPT` is `exec "${CROOK_BIN:-${MISE_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/mise}/shims/crook}" "$@"`.
  The arguments are positional parameters, so a name or text never enters the script text.
- The `crook` binary, installed with mise. `crook setup` installs this mod into `mods/crook/`; nothing else
  refreshes it.

## Watch out

- A dialog cannot take props from the palette, so it chooses its opening view from the focused space instead.
- `exec` does not start a shell, so `CROOK_BIN` only works inside the `sh -c` launcher. Whether the app passes
  `CROOK_BIN` to `exec` at all is not known.
- Slugs are at most 16 characters, lower-case words joined by single dashes, and must not start with `t` and a
  digit.
- `exec` runs during `herdr-app check`; the mod skips every crook call while `checking()` is true.

## Done when

- `herdr-app check` passes on a copy of the folder.
- The palette lists "Flocks" and opens the dialog.
- With crook installed, the list shows the active flocks, and Create, Open, Edit and Close each run the matching
  crook command and show its error text on failure. "Show flock window" opens the window, which follows the
  focused space.
