// Pure logic for the crook mod. It imports nothing, so `node --test` can load it.

// Same expression as the plugin's hook commands (ADR 0019, build-log D22).
export const SHIM_SCRIPT =
  'exec "${CROOK_BIN:-${MISE_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/mise}/shims/crook}" "$@"';

// `crook new` and `crook open` may start the hc core and rename the space; a guess until measured in the app.
export const CROOK_TIMEOUT_MS = 120_000;

// The `status --json` format number this mod understands.
export const STATUS_VERSION = 1;

export const SLUG_MAX = 16;

// Arguments for `exec("sh", …)`. Every value is a positional parameter of the script, never part of its text.
export function crookArgv(args) {
  return ["-c", SHIM_SCRIPT, "crook", ...args];
}

export const statusArgs = () => ["status", "--json"];
export const openArgs = (slug) => ["open", slug];
export const closeArgs = (slug) => ["close", slug];

// A text sent as `--flag=<text>` is one argv item, so a leading dash is still a value to clap. Exactly `-` would
// make crook read stdin, which the mod never means, so it goes with a trailing space.
const textFlag = (flag, text) => `--${flag}=${text === "-" ? "- " : text}`;

// A link flag takes two values, so it is the flag, the label and the URL as three items, never with `=` (R2).
const linkFlag = (flag, { label, url }) => [flag, label, url];

// `crook new <slug>` with the flock's brief. Blank what and why are left out.
export function newArgs(slug, { what, why, links, repos } = {}) {
  const args = ["new", slug];
  const w = (what ?? "").trim();
  const y = (why ?? "").trim();
  if (w) args.push(textFlag("what", w));
  if (y) args.push(textFlag("why", y));
  for (const link of links ?? []) args.push(...linkFlag("--link", link));
  for (const repo of repos ?? []) args.push("--repo", repo);
  return args;
}

// `crook edit <slug>`; an absent key is left alone and "" clears a text. Null when there is nothing to send.
export function editArgs(slug, edit = {}) {
  const args = [];
  if (edit.what !== undefined) args.push(textFlag("what", edit.what));
  if (edit.why !== undefined) args.push(textFlag("why", edit.why));
  if (edit.whereItStands !== undefined) args.push(textFlag("where-it-stands", edit.whereItStands));
  for (const link of edit.addLinks ?? []) args.push(...linkFlag("--add-link", link));
  for (const url of edit.removeLinks ?? []) args.push("--remove-link", url);
  for (const repo of edit.addRepos ?? []) args.push("--add-repo", repo);
  for (const repo of edit.removeRepos ?? []) args.push("--remove-repo", repo);
  return args.length ? ["edit", slug, ...args] : null;
}

// What the Properties view changed, as the `edit` argument of `editArgs`: only the keys that differ from `before`
// (a flock from `parseStatus`). `now` is { what, why, whereItStands, links, repos }. A link whose label changed is
// removed and added again; crook applies removals first.
export function propertiesEdit(before, now) {
  const edit = {};
  const text = (key, was, is) => {
    if ((was ?? "").trim() !== is.trim()) edit[key] = is.trim();
  };
  text("what", before.what, now.what);
  text("why", before.why, now.why);
  text("whereItStands", before.where_it_stands, now.whereItStands);
  const same = (a, b) => a.url === b.url && a.label === b.label;
  const addLinks = now.links.filter((l) => !before.links.some((b) => same(b, l)));
  const removeLinks = before.links.filter((b) => !now.links.some((l) => same(b, l))).map((b) => b.url);
  const addRepos = now.repos.filter((r) => !before.repos.includes(r));
  const removeRepos = before.repos.filter((r) => !now.repos.includes(r));
  if (addLinks.length) edit.addLinks = addLinks;
  if (removeLinks.length) edit.removeLinks = removeLinks;
  if (addRepos.length) edit.addRepos = addRepos;
  if (removeRepos.length) edit.removeRepos = removeRepos;
  return edit;
}

// The active flock whose space the app focused. A flock's space id is `crook-<slug>` (the `space` field says so too).
// A closed flock is skipped: `crook edit` refuses it.
export function flockForSpace(spaceId, flocks) {
  if (typeof spaceId !== "string" || spaceId === "") return null;
  return (flocks ?? []).find((f) => f.state === "active" && (f.space === spaceId || `crook-${f.slug}` === spaceId)) ?? null;
}

// The folder "This space" offers. The focused terminal's live folder comes first, as herdr's own `folder_for` does
// (herdr-app src/window.rs:2845): `space.folder` is only where the space was made, so a space made while another was
// focused keeps that space's folder for good. A remote space's folder is on another machine, so it offers none.
export function spaceFolder(space, at) {
  if (space?.machine) return null;
  return at?.cwd || space?.folder || null;
}

// The first non-blank line of Where it stands, for the list row.
export const standsLine = (flock) => firstLine(flock?.where_it_stands);

// A label for a link added without one: `repo#n` for a GitHub pull request or issue, else the last path segment, else the host.
const CONTROL = /\p{Cc}/u;
const stripControl = (s) => s.replace(/\p{Cc}/gu, "");

export function linkLabel(url) {
  let u;
  try {
    u = new URL(url);
  } catch {
    return stripControl(String(url)).trim();
  }
  const parts = u.pathname.split("/").filter((s) => s !== "");
  if (u.hostname === "github.com" && parts.length === 4 && /^(pull|issues)$/.test(parts[2]) && /^\d+$/.test(parts[3])) {
    return `${parts[1]}#${parts[3]}`;
  }
  const last = parts.at(-1);
  if (last === undefined) return u.host;
  let decoded;
  try {
    decoded = decodeURIComponent(last);
  } catch {
    decoded = last;
  }
  return stripControl(decoded).trim() || u.host;
}

// Why an Add is refused, with the inputs at fault; null when the link can be added.
export function checkLink(label, url, links) {
  const u = url.trim();
  if (u === "") return { fields: ["url"], message: "Type the link's URL first." };
  if (CONTROL.test(u)) return { fields: ["url"], message: "A link's URL cannot hold a newline or other control character." };
  if (CONTROL.test(label)) return { fields: ["label"], message: "A link's label cannot hold a newline or other control character." };
  if (!/^https?:\/\//.test(u)) return { fields: ["url"], message: "A link's URL starts with http:// or https://." };
  if (links.some((l) => l.url === u)) return { fields: ["url"], message: "That URL is already linked." };
  return null;
}

// The link inputs holding text that was never added.
export const halfLink = (label, url) => [label.trim() !== "" && "label", url.trim() !== "" && "url"].filter(Boolean);

// Whether two folder paths name the same place. crook stores canonical paths, while the space reports `/var/…`.
export function samePath(a, b) {
  const norm = (p) => p.replace(/\/+$/, "").replace(/^\/(var|tmp|etc)(?=\/|$)/, "/private/$1");
  return norm(a) === norm(b);
}

// What to run to open a link in the browser, or null for anything that is not an http(s) URL.
export function openUrlArgv(platform, url) {
  if (typeof url !== "string" || !/^https?:\/\//.test(url)) return null;
  return [platform === "macos" ? "open" : "xdg-open", url];
}

// The slug rule from build-log D27 and D36: lower-case words joined by single dashes, at most 16 characters,
// and not shaped like an hc address (`t7`, `t1x`). An empty name is invalid but not worth a complaint.
export function checkSlug(text) {
  const slug = text ?? "";
  if (slug === "") return { ok: false, empty: true, message: "" };
  if (slug.length > SLUG_MAX) return { ok: false, empty: false, message: `At most ${SLUG_MAX} characters.` };
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(slug)) {
    return { ok: false, empty: false, message: "Lower-case letters, digits and single dashes only." };
  }
  if (/^t[0-9]/.test(slug)) {
    return { ok: false, empty: false, message: "A name starting with t and a digit looks like a terminal address." };
  }
  return { ok: true, empty: false, message: "" };
}

const firstLine = (text) => (text ?? "").split(/\r?\n/).map((l) => l.trim()).find((l) => l !== "") ?? "";
const isWarning = (line) => line.startsWith("warning:");

// What to show for a finished `exec`, or null when crook succeeded. `result` is `{ code, stdout, stderr }`,
// or `{ thrown }` when exec itself rejected (timeout, no `sh`).
export function errorText(result) {
  if (result.thrown !== undefined) {
    const e = result.thrown;
    return `Could not run crook: ${(e && e.message) || String(e)}`;
  }
  const { code, stdout, stderr } = result;
  if (code === 0) return null;
  // `exec` of a missing file exits 127 in dash but 126 in macOS's sh (checked 2026-11-27).
  if (code === 127 || code === 126) {
    const detail = firstLine(stderr);
    return `crook was not found or cannot be run. Install it with mise, run \`crook setup\`, or set \`CROOK_BIN\`.${detail ? ` (${detail})` : ""}`;
  }
  // `warning:` lines are not the failure; they only win when nothing else was said.
  const lines = (text) => (text ?? "").split(/\r?\n/).map((l) => l.trim()).filter((l) => l !== "");
  const pick = (text) => lines(text).find((l) => !isWarning(l)) ?? "";
  return pick(stderr) || pick(stdout) || firstLine(stderr) || firstLine(stdout) || `crook exited with code ${code}`;
}

// The kept-worktree lines of stderr, `warning: kept worktree <path>: <reason>` (build-log D53), without the
// `warning: ` prefix. Other `warning:` lines, such as current-link ones, are not about a close and are dropped.
export function warnings(stderr) {
  const prefix = "warning: kept worktree ";
  return (stderr ?? "")
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith(prefix) && l.length > prefix.length)
    .map((l) => l.slice("warning: ".length));
}

const str = (v, fallback) => (typeof v === "string" ? v : fallback);

function parseChildren(list) {
  return (Array.isArray(list) ? list : [])
    .filter((c) => c && typeof c === "object" && typeof c.name === "string" && c.name !== "")
    .map((c) => ({
      name: c.name,
      model: str(c.model, ""),
      state: str(c.state, ""),
      repo: str(c.repo, null),
      branch: str(c.branch, null),
      terminal: c.terminal && typeof c.terminal === "object" && typeof c.terminal.state === "string" ? { state: c.terminal.state } : null,
      result: str(c.result?.status, "missing"),
    }));
}

// Parses `crook status --json`. Returns `{ flocks, crookVersion, hcError }` or `{ error }`.
// Extra fields are ignored; a flock without a string `slug` is dropped.
export function parseStatus(stdout) {
  let doc;
  try {
    doc = JSON.parse(stdout);
  } catch {
    return { error: "crook status gave output this dialog cannot read. Run `crook setup` to update it." };
  }
  if (doc === null || typeof doc !== "object" || Array.isArray(doc)) {
    return { error: "crook status gave output this dialog cannot read. Run `crook setup` to update it." };
  }
  if (doc.version !== STATUS_VERSION) {
    return { error: `crook status uses format ${String(doc.version)}, which this dialog does not know. Run \`crook setup\` to update it.` };
  }
  if (!Array.isArray(doc.flocks)) return { error: "crook status had no list of flocks." };
  const flocks = doc.flocks
    .filter((f) => f && typeof f === "object" && typeof f.slug === "string")
    .map((f) => ({
      slug: f.slug,
      folder: typeof f.folder === "string" ? f.folder : "",
      state: typeof f.state === "string" ? f.state : "",
      space: typeof f.space === "string" ? f.space : "",
      what: typeof f.what === "string" ? f.what : null,
      why: typeof f.why === "string" ? f.why : null,
      where_it_stands: typeof f.where_it_stands === "string" ? f.where_it_stands : null,
      links: (Array.isArray(f.links) ? f.links : [])
        .filter((l) => l && typeof l.label === "string" && typeof l.url === "string")
        .map((l) => ({ label: l.label, url: l.url })),
      repos: (Array.isArray(f.repos) ? f.repos : []).filter((r) => typeof r === "string"),
      children: parseChildren(f.children),
    }));
  return {
    flocks,
    crookVersion: typeof doc.crook_version === "string" ? doc.crook_version : "",
    hcError: typeof doc.hc_error === "string" && doc.hc_error !== "" ? doc.hc_error : null,
  };
}

// The last part of an absolute folder path, either separator, ignoring a trailing one.
export function folderName(folder) {
  const parts = (folder ?? "").split(/[\\/]+/).filter((p) => p !== "");
  return parts.length ? parts[parts.length - 1] : "";
}

// The `YYYY-MM-DD` the folder name starts with (ADR 0024), or "".
export function flockDate(folder) {
  const m = /^(\d{4}-\d{2}-\d{2})(?:-|$)/.exec(folderName(folder));
  return m ? m[1] : "";
}

// Slugs of running flocks (build-log D52): a live coordinator terminal, that is one labelled `crook.flock` and not
// `crook.child`, whose program is an agent. A live bare shell (core restore keeps the labels) counts as paused.
// `terminals` is herdr's `terminals()`: `labels` is an object, a live terminal has `state === "live"`, and
// `program.agent` says whether the app sees an agent in it.
export function liveFlocks(terminals) {
  const live = new Set();
  for (const t of terminals ?? []) {
    if (!t || t.state !== "live" || t.program?.agent !== true) continue;
    const labels = t.labels;
    if (labels === null || typeof labels !== "object" || Array.isArray(labels)) continue;
    if (labels["crook.child"] !== undefined) continue;
    const slug = labels["crook.flock"];
    if (typeof slug === "string" && slug !== "") live.add(slug);
  }
  return live;
}

// The rows of the list: active flocks, running first, then newest date, then slug.
export function sortFlocks(flocks, running) {
  return flocks
    .filter((f) => f.state === "active")
    .map((f) => ({ ...f, running: running.has(f.slug), date: flockDate(f.folder) }))
    .sort((a, b) => Number(b.running) - Number(a.running) || b.date.localeCompare(a.date) || a.slug.localeCompare(b.slug));
}

// The footer hint when the installed mod's marker differs from the binary's version. No marker: no hint.
export function versionHint(marker, crookVersion) {
  if (marker === null || marker === undefined || crookVersion === "") return null;
  return marker.trim() === crookVersion ? null : "Run `crook setup` to update this dialog.";
}

// The toast after `crook close`: a warning listing each kept worktree, else a plain success.
export function closeToast(slug, stderr) {
  const kept = warnings(stderr);
  if (kept.length === 0) return { title: `Flock ${slug} closed`, level: "success" };
  return { title: `Flock ${slug} closed, with warnings`, body: kept.join("\n"), level: "warning" };
}

const URGENCY = ["blocked", "error", "working"];
const urgency = (word) => {
  const i = URGENCY.indexOf(word);
  return i === -1 ? URGENCY.length : i;
};

// What herdr's `terminals()` says about one flock's children. `seen`: any terminal carries this flock's label, or an earlier call (`wasSeen`)
// saw one: a killed terminal leaves `terminals()` entirely, and then the last `crook status` word is stale.
// `present`: a terminal carries the label in this call.
// `live`: child name to status word, for live agent terminals; the most urgent word wins when two share a name.
export function childTerminals(terminals, slug, wasSeen = false) {
  let present = false;
  const live = new Map();
  for (const t of terminals ?? []) {
    const labels = t?.labels;
    if (labels === null || typeof labels !== "object" || Array.isArray(labels)) continue;
    if (labels["crook.flock"] !== slug) continue;
    present = true;
    const name = labels["crook.child"];
    if (t.state !== "live" || t.program?.agent !== true || typeof name !== "string" || name === "") continue;
    const word = typeof t.status === "string" && t.status !== "" ? t.status : "working";
    const was = live.get(name);
    if (was === undefined || urgency(word) < urgency(was)) live.set(name, word);
  }
  return { seen: wasSeen || present, present, live };
}

// The Flock window's `hc:` line, or null.
export function hcLine(hcError, terminals) {
  return hcError && !terminals.present ? `hc: ${hcError}` : null;
}

// One word per child (ADR 0030): the roster, then the live agent terminal, then the word's own meaning.
export function childState(child, terminals) {
  const finished = (otherwise) => (child.result === "done" ? "done" : child.result === "failed" ? "failed" : otherwise);
  if (child.state === "done") return finished("stopped");
  const word = terminals.seen ? terminals.live.get(child.name) : child.terminal?.state;
  if (word === undefined) return "paused";
  if (word === "blocked" || word === "error") return word;
  if (word === "working" || word === "live" || word === "") return "working";
  if (word === "idle" || word === "done") return finished("idle");
  return word;
}

// The tree rows: listed repositories in the flock's order, unlisted ones as their first child appears, then the
// flock folder when a child has no repository.
export function flockTree(flock, terminals) {
  const rows = (flock.repos ?? []).map((path) => ({ kind: "repo", path, name: folderName(path), listed: true, children: [] }));
  const folder = { kind: "folder", path: flock.folder, name: "flock folder", listed: true, children: [] };
  for (const c of flock.children ?? []) {
    let row;
    if (c.repo === null || c.repo === undefined) {
      row = folder;
    } else {
      row = rows.find((r) => samePath(r.path, c.repo));
      if (!row) {
        row = { kind: "repo", path: c.repo, name: folderName(c.repo), listed: false, children: [] };
        rows.push(row);
      }
    }
    row.children.push({ name: c.name, model: c.model, branch: c.branch, state: childState(c, terminals) });
  }
  if (folder.children.length) rows.push(folder);
  return rows;
}

// At most `maxLines` non-blank trimmed lines of `text`, `maxChars` in all (the last cut to fit); `more` says if
// anything was left out.
export function briefLines(text, maxLines, maxChars) {
  const all = (text ?? "").split(/\r?\n/).map((l) => l.trim()).filter((l) => l !== "");
  const lines = [];
  let left = maxChars;
  let more = false;
  for (const [i, line] of all.entries()) {
    if (lines.length === maxLines || left === 0) {
      more = true;
      break;
    }
    lines.push(line.slice(0, left));
    left -= lines.at(-1).length;
    if (line.length > lines.at(-1).length) {
      more = true;
      break;
    }
    if (i === all.length - 1) break;
  }
  return { lines, more };
}

export function spaceSlug(spaceId) {
  return typeof spaceId === "string" && spaceId.startsWith("crook-") && spaceId.length > 6 ? spaceId.slice(6) : null;
}

const COLOURS = {
  working: "working", blocked: "blocked", error: "blocked", failed: "blocked",
  idle: "idle", paused: "idle", stopped: "idle", done: "muted",
};
export const stateColour = (word) => (Object.hasOwn(COLOURS, word) ? COLOURS[word] : "unknown");

export const windowStatusArgs = (slug) => ["status", slug, "--json"];

// What one `runCrook` read means for the Flock window.
export function windowFlock(read, slug) {
  if (!read.ok) {
    return read.error.startsWith("no flock named") || read.error.startsWith("invalid slug ")
      ? { notFlock: true } : { error: read.error };
  }
  const parsed = parseStatus(read.stdout);
  if (parsed.error) return { error: parsed.error };
  const flock = parsed.flocks.find((f) => f.slug === slug);
  if (!flock || flock.state !== "active") return { notFlock: true };
  return { flock, hcError: parsed.hcError };
}
