// Unit tests for mod/lib.js. Run with `node --test tests/mod`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync, chmodSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import * as lib from "../../mod/lib.js";
import { validate } from "./schema.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SCHEMA = join(root, "schema", "status.schema.json");

const status = (flocks, extra = {}) =>
  JSON.stringify({ version: 1, crook_version: "0.1.0", flocks, ...extra });
const flock = (slug, over = {}) => ({
  slug,
  folder: `/home/me/.local/share/crook/flocks/2026-11-27-${slug}`,
  state: "active",
  space: `crook-${slug}`,
  ...over,
});

test("the shim script is the D22 expression", () => {
  assert.equal(
    lib.SHIM_SCRIPT,
    'exec "${CROOK_BIN:-${MISE_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/mise}/shims/crook}" "$@"',
  );
  assert.deepEqual(lib.crookArgv(["status", "--json"]), ["-c", lib.SHIM_SCRIPT, "crook", "status", "--json"]);
});

const NASTY = `it's "quoted" $HOME \`id\` $(id)\nsecond line; rm -rf /\n-leading`;
const argvThroughSh = (args) => {
  const dir = mkdtempSync(join(tmpdir(), "crook-mod-"));
  const fake = join(dir, "fake-crook");
  // Prints each argument NUL-terminated so newlines in a value survive.
  writeFileSync(fake, '#!/bin/sh\nfor a in "$@"; do printf "%s\\0" "$a"; done\n');
  chmodSync(fake, 0o755);
  const out = execFileSync("sh", lib.crookArgv(args), { env: { CROOK_BIN: fake, PATH: process.env.PATH } });
  return out.toString().split("\0").slice(0, -1);
};

test("the sh launcher passes awkward arguments through unchanged", () => {
  assert.deepEqual(argvThroughSh(lib.newArgs("login-bug", { what: NASTY, why: NASTY })), [
    "new", "login-bug", `--what=${NASTY}`, `--why=${NASTY}`,
  ]);
  assert.deepEqual(
    argvThroughSh(
      lib.editArgs("a", {
        what: NASTY,
        why: NASTY,
        whereItStands: NASTY,
        addLinks: [{ label: "-x", url: "https://e.com/?a=$(id)" }, { label: NASTY, url: "https://e.com/2" }],
        removeLinks: ["https://e.com/old"],
        addRepos: ["/r/$HOME `id`"],
        removeRepos: ["/r/-old"],
      }),
    ),
    [
      "edit", "a", `--what=${NASTY}`, `--why=${NASTY}`, `--where-it-stands=${NASTY}`,
      "--add-link", "-x", "https://e.com/?a=$(id)", "--add-link", NASTY, "https://e.com/2",
      "--remove-link", "https://e.com/old", "--add-repo", "/r/$HOME `id`", "--remove-repo", "/r/-old",
    ],
  );
  assert.deepEqual(
    argvThroughSh(lib.newArgs("a", { links: [{ label: "-x", url: "https://e.com" }], repos: ["/r/-p"] })),
    ["new", "a", "--link", "-x", "https://e.com", "--repo", "/r/-p"],
  );
});

test("the launcher exits 126 or 127 when no crook exists, and follows MISE_DATA_DIR then XDG_DATA_HOME", () => {
  const dir = mkdtempSync(join(tmpdir(), "crook-mod-"));
  const base = { PATH: process.env.PATH, HOME: dir };
  const missing = spawnSync("sh", lib.crookArgv(["status"]), { env: { ...base, CROOK_BIN: join(dir, "nope") } });
  assert.ok([126, 127].includes(missing.status), `exit ${missing.status}`); // dash says 127, macOS sh 126
  const text = lib.errorText({ code: missing.status, stdout: "", stderr: missing.stderr.toString() });
  assert.match(text, /crook was not found/);
  assert.ok(text.includes(join(dir, "nope")), text);

  for (const [env, shims] of [
    [{ MISE_DATA_DIR: join(dir, "m") }, join(dir, "m", "shims")],
    [{ XDG_DATA_HOME: join(dir, "x") }, join(dir, "x", "mise", "shims")],
    [{}, join(dir, ".local", "share", "mise", "shims")],
  ]) {
    execFileSync("mkdir", ["-p", shims]);
    writeFileSync(join(shims, "crook"), "#!/bin/sh\necho shim\n");
    chmodSync(join(shims, "crook"), 0o755);
    const r = spawnSync("sh", lib.crookArgv([]), { env: { ...base, ...env } });
    assert.equal(r.stdout.toString().trim(), "shim", JSON.stringify(env));
  }
});

test("newArgs leaves out blank what and why, and sends each text as one argument", () => {
  assert.deepEqual(lib.newArgs("a", {}), ["new", "a"]);
  assert.deepEqual(lib.newArgs("a"), ["new", "a"]);
  assert.deepEqual(lib.newArgs("a", { what: "", why: "  \n " }), ["new", "a"]);
  assert.deepEqual(lib.newArgs("a", { what: " do it \n", why: " because " }), ["new", "a", "--what=do it", "--why=because"]);
  assert.deepEqual(lib.newArgs("a", { links: [], repos: [] }), ["new", "a"]);
  assert.deepEqual(
    lib.newArgs("a", { links: [{ label: "L1", url: "https://a" }, { label: "L2", url: "https://b" }], repos: ["/r1", "/r2"] }),
    ["new", "a", "--link", "L1", "https://a", "--link", "L2", "https://b", "--repo", "/r1", "--repo", "/r2"],
  );
  // A lone dash would make crook read stdin.
  assert.deepEqual(lib.newArgs("a", { what: "-" }), ["new", "a", "--what=- "]);
  assert.deepEqual(lib.openArgs("a"), ["open", "a"]);
  assert.deepEqual(lib.closeArgs("a"), ["close", "a"]);
  assert.deepEqual(lib.statusArgs(), ["status", "--json"]);
});

test("editArgs sends only what is present; an empty string clears; nothing to send is null", () => {
  assert.equal(lib.editArgs("a", {}), null);
  assert.equal(lib.editArgs("a"), null);
  assert.equal(lib.editArgs("a", { addLinks: [], removeLinks: [], addRepos: [], removeRepos: [] }), null);
  assert.equal(lib.editArgs("a", { what: undefined }), null);
  assert.deepEqual(lib.editArgs("a", { what: "" }), ["edit", "a", "--what="]);
  assert.deepEqual(lib.editArgs("a", { why: "", whereItStands: "" }), ["edit", "a", "--why=", "--where-it-stands="]);
  assert.deepEqual(lib.editArgs("a", { what: " keep spaces \n" }), ["edit", "a", "--what= keep spaces \n"]);
  assert.deepEqual(lib.editArgs("a", { whereItStands: "now" }), ["edit", "a", "--where-it-stands=now"]);
  // `--flag=-` would make crook read stdin; the mod never means that.
  assert.deepEqual(lib.editArgs("a", { what: "-", why: "-" }), ["edit", "a", "--what=- ", "--why=- "]);
  assert.deepEqual(lib.editArgs("a", { what: "--" }), ["edit", "a", "--what=--"]);
  assert.deepEqual(
    lib.editArgs("a", {
      addLinks: [{ label: "L", url: "https://x" }],
      removeLinks: ["https://y"],
      addRepos: ["/r"],
      removeRepos: ["/s"],
    }),
    ["edit", "a", "--add-link", "L", "https://x", "--remove-link", "https://y", "--add-repo", "/r", "--remove-repo", "/s"],
  );
});

test("standsLine is the first non-blank line, trimmed", () => {
  assert.equal(lib.standsLine({ where_it_stands: "\n  \r\n  first  \nsecond" }), "first");
  assert.equal(lib.standsLine({ where_it_stands: "one" }), "one");
  assert.equal(lib.standsLine({ where_it_stands: "  \n " }), "");
  assert.equal(lib.standsLine({ where_it_stands: null }), "");
  assert.equal(lib.standsLine({}), "");
  assert.equal(lib.standsLine(undefined), "");
});

test("openUrlArgv opens http(s) links only", () => {
  assert.deepEqual(lib.openUrlArgv("macos", "https://e.com/a?b=1"), ["open", "https://e.com/a?b=1"]);
  assert.deepEqual(lib.openUrlArgv("linux", "http://e.com"), ["xdg-open", "http://e.com"]);
  assert.deepEqual(lib.openUrlArgv("windows", "https://e.com"), ["xdg-open", "https://e.com"]);
  for (const bad of ["file:///etc/passwd", "javascript:alert(1)", "ftp://x", "e.com", "", "-a", " https://e.com", "HTTPS://e.com", null, undefined]) {
    assert.equal(lib.openUrlArgv("macos", bad), null, String(bad));
  }
});

test("checkSlug follows D27 and D36", () => {
  for (const ok of ["a", "login-bug", "x1", "a-b-c", "1abc", "sixteen-chars-ok", "tx"]) {
    assert.equal(lib.checkSlug(ok).ok, true, ok);
  }
  assert.equal("sixteen-chars-ok".length, 16);
  for (const bad of ["A", "a_b", "-a", "a-", "a--b", "a b", "é", "seventeen-chars-x", "t7", "t1x", "t12-abc"]) {
    const r = lib.checkSlug(bad);
    assert.equal(r.ok, false, bad);
    assert.notEqual(r.message, "", bad);
  }
  assert.deepEqual(lib.checkSlug(""), { ok: false, empty: true, message: "" });
  assert.equal(lib.checkSlug("a".repeat(17)).message, "At most 16 characters.");
  assert.equal(lib.checkSlug("a".repeat(16)).ok, true);
});

test("errorText", () => {
  assert.equal(lib.errorText({ code: 0, stdout: "x", stderr: "y" }), null);
  assert.match(lib.errorText({ code: 127, stdout: "", stderr: "" }), /^crook was not found or cannot be run\. Install it with mise/);
  assert.match(lib.errorText({ code: 126, stdout: "", stderr: "" }), /^crook was not found or cannot be run\./);
  assert.match(lib.errorText({ code: 127, stdout: "", stderr: "sh: exec: /x/crook: not found\n" }), /\(sh: exec: \/x\/crook: not found\)/);
  assert.equal(lib.errorText({ code: 1, stdout: "", stderr: "\n  error: slug taken \nmore\n" }), "error: slug taken");
  assert.equal(lib.errorText({ code: 1, stdout: "\nout line\n", stderr: "  \n" }), "out line");
  assert.equal(lib.errorText({ code: 3, stdout: "", stderr: "" }), "crook exited with code 3");
  assert.equal(
    lib.errorText({ code: 1, stdout: "", stderr: "warning: kept /x\nerror: boom\n" }),
    "error: boom",
  );
  assert.equal(lib.errorText({ code: 1, stdout: "", stderr: "warning: only this\n" }), "warning: only this");
  assert.equal(lib.errorText({ thrown: new Error("timed out") }), "Could not run crook: timed out");
  assert.equal(lib.errorText({ thrown: "odd" }), "Could not run crook: odd");
});

test("warnings keeps only kept-worktree lines, without the warning prefix", () => {
  assert.deepEqual(
    lib.warnings(
      "warning: kept worktree /a: unpushed commits\nnote\n  warning: kept worktree /b: dirty\n" +
        "warning: the current link was not moved\nwarning: kept worktree \nwarning:\n",
    ),
    ["kept worktree /a: unpushed commits", "kept worktree /b: dirty"],
  );
  assert.deepEqual(lib.warnings(""), []);
  assert.deepEqual(lib.warnings(undefined), []);
});

test("closeToast", () => {
  assert.deepEqual(lib.closeToast("a", ""), { title: "Flock a closed", level: "success" });
  // Other warnings do not make a close "with warnings".
  assert.deepEqual(lib.closeToast("a", "warning: current link not moved\n"), { title: "Flock a closed", level: "success" });
  const t = lib.closeToast("a", "warning: kept worktree /x: one\nwarning: other\nwarning: kept worktree /y: two\n");
  assert.equal(t.level, "warning");
  assert.equal(t.body, "kept worktree /x: one\nkept worktree /y: two");
});

const NO_BRIEF = { what: null, why: null, where_it_stands: null, links: [], repos: [], children: [] };

test("parseStatus reads the fields the mod uses and ignores the rest", () => {
  const r = lib.parseStatus(
    status([flock("a", { coordinator: { x: 1 }, children: [], extra: true })], { future: 1, hc_error: "no core" }),
  );
  assert.deepEqual(r, {
    flocks: [{ slug: "a", folder: flock("a").folder, state: "active", space: "crook-a", ...NO_BRIEF }],
    crookVersion: "0.1.0",
    hcError: "no core",
  });
  assert.equal(lib.parseStatus(status([])).hcError, null);
  assert.deepEqual(lib.parseStatus(status([])).flocks, []);
});

test("parseStatus keeps the brief fields and defaults bad ones", () => {
  const brief = {
    what: "w", why: "y", where_it_stands: "s",
    links: [{ label: "L", url: "https://x", extra: 1 }],
    repos: ["/r"],
  };
  const [f] = lib.parseStatus(status([flock("a", brief)])).flocks;
  assert.deepEqual({ what: f.what, why: f.why, where_it_stands: f.where_it_stands, links: f.links, repos: f.repos }, {
    ...brief, links: [{ label: "L", url: "https://x" }],
  });
  const [g] = lib.parseStatus(
    status([flock("a", { what: 3, why: [], where_it_stands: {}, links: "x", repos: [1, "/ok"] })]),
  ).flocks;
  assert.deepEqual({ what: g.what, why: g.why, where_it_stands: g.where_it_stands, links: g.links, repos: g.repos },
    { what: null, why: null, where_it_stands: null, links: [], repos: ["/ok"] });
  const [h] = lib.parseStatus(status([flock("a", { links: [null, { label: "L" }, { label: "M", url: "https://m" }] })])).flocks;
  assert.deepEqual(h.links, [{ label: "M", url: "https://m" }]);
});

test("parseStatus refuses what it cannot read", () => {
  const bad = (text) => lib.parseStatus(text).error;
  assert.match(bad(JSON.stringify({ version: 2, flocks: [] })), /format 2.*`crook setup`/);
  assert.match(bad(JSON.stringify({ flocks: [] })), /format undefined.*`crook setup`/);
  assert.match(bad("not json"), /`crook setup`/);
  assert.match(bad(""), /`crook setup`/);
  assert.match(bad("[]"), /`crook setup`/);
  assert.match(bad("null"), /`crook setup`/);
  assert.match(bad(JSON.stringify({ version: 1, flocks: "x" })), /no list of flocks/);
});

test("parseStatus drops entries without a slug and defaults missing strings", () => {
  const r = lib.parseStatus(JSON.stringify({ version: 1, flocks: [null, 3, {}, { slug: 5 }, { slug: "ok" }] }));
  assert.deepEqual(r.flocks, [{ slug: "ok", folder: "", state: "", space: "", ...NO_BRIEF }]);
  assert.equal(r.crookVersion, "");
});

test("folderName and flockDate", () => {
  assert.equal(lib.folderName("/a/b/2026-11-27-login-bug"), "2026-11-27-login-bug");
  assert.equal(lib.folderName("/a/b/2026-11-27-login-bug/"), "2026-11-27-login-bug");
  assert.equal(lib.folderName("C:\\a\\b"), "b");
  assert.equal(lib.folderName(""), "");
  assert.equal(lib.flockDate("/x/2026-11-27-login-bug"), "2026-11-27");
  assert.equal(lib.flockDate("/x/2026-11-27"), "2026-11-27");
  assert.equal(lib.flockDate("/x/login-bug"), "");
  assert.equal(lib.flockDate("/x/2026-11-271-a"), "");
});

test("liveFlocks: a flock runs only with a live coordinator terminal showing an agent (D52)", () => {
  const agent = { agent: true };
  const shell = { agent: false, shell: true };
  const live = lib.liveFlocks([
    { state: "live", program: agent, labels: { "crook.flock": "a" } },
    { state: "live", program: agent, labels: { "crook.flock": "b" } },
    // A bare shell that kept the label after a core restore is paused.
    { state: "live", program: shell, labels: { "crook.flock": "restored" } },
    { state: "live", labels: { "crook.flock": "noprogram" } },
    // A live child alone does not make its flock run.
    { state: "live", program: agent, labels: { "crook.flock": "kids", "crook.child": "c" } },
    { state: "exited", program: agent, labels: { "crook.flock": "gone" } },
    { state: "live", program: agent, labels: {} },
    { state: "live", program: agent, labels: null },
    { state: "live", program: agent, labels: ["crook.flock=arr"] },
    { state: "live", program: agent, labels: { "crook.flock": 7 } },
    { state: "live", program: agent, labels: { "crook.flock": "" } },
    { state: "live", program: agent },
    null,
  ]);
  assert.deepEqual([...live].sort(), ["a", "b"]);
  assert.deepEqual([...lib.liveFlocks(undefined)], []);
});

test("sortFlocks: active only, running first, newest first, then slug", () => {
  const f = (slug, date, state = "active") => flock(slug, { state, folder: `/x/${date}-${slug}` });
  const list = [
    f("old-paused", "2026-01-01"),
    f("new-paused", "2026-11-01"),
    f("old-running", "2026-02-01"),
    f("done-one", "2026-12-01", "done"),
    f("b-same", "2026-05-05"),
    f("a-same", "2026-05-05"),
    flock("nodate", { folder: "/x/nodate" }),
  ];
  const sorted = lib.sortFlocks(list, new Set(["old-running"]));
  assert.deepEqual(
    sorted.map((x) => x.slug),
    ["old-running", "new-paused", "a-same", "b-same", "old-paused", "nodate"],
  );
  assert.equal(sorted[0].running, true);
  assert.equal(sorted[1].running, false);
  assert.equal(sorted[1].date, "2026-11-01");
  assert.deepEqual(lib.sortFlocks([], new Set()), []);
});

test("versionHint", () => {
  assert.equal(lib.versionHint(null, "0.1.0"), null);
  assert.equal(lib.versionHint(undefined, "0.1.0"), null);
  assert.equal(lib.versionHint("0.1.0\n", "0.1.0"), null);
  assert.equal(lib.versionHint("0.0.9", "0.1.0"), "Run `crook setup` to update this dialog.");
  assert.equal(lib.versionHint("0.0.9", ""), null);
});

test("main.js starts programs in one place, through the shim", () => {
  const main = readFileSync(join(root, "mod", "main.js"), "utf8");
  // The second is the link opener of the Properties view (ADR 0029), whose argv comes from openUrlArgv.
  assert.equal(main.match(/\bexec\(/g).length, 2);
  assert.match(main, /exec\(argv\[0\], argv\.slice\(1\)/);
  assert.match(main, /const argv = openUrlArgv\(/);
  assert.match(main, /exec\("sh", crookArgv\(args\), \{ cwd: home\(\), timeout: CROOK_TIMEOUT_MS \}\)/);
  assert.ok(!/\bhc\(/.test(main), "the mod must not call hc directly");
  assert.ok(!/space\.new/.test(main), "the mod never calls space.new (Q24)");
  assert.equal(lib.CROOK_TIMEOUT_MS, 120_000);
});

test("main.js draws the tree from terminals()", () => {
  const main = readFileSync(join(root, "mod", "main.js"), "utf8");
  const render = main.slice(main.indexOf("renderWindow(cx) {"), main.indexOf("  render(cx) {"));
  assert.match(render, /\bterminals\(\)/);
  assert.match(render, /childTerminals\(/);
  assert.match(render, /this\.wSeen = /);
  assert.match(render, /flockTree\(/);
  // The dialog's focus nudge uses cx.timer (line 314); the window's functions must not.
  const windowCode = main.slice(main.indexOf("  initWindow() {"), main.indexOf("  showFlockWindow() {")) + render;
  assert.ok(!/cx\.timer/.test(windowCode), "the window must have no timer");
});

test("mod.json has the shape the plan sets", () => {
  const mod = JSON.parse(readFileSync(join(root, "mod", "mod.json"), "utf8"));
  assert.equal(mod.place, "none");
  assert.equal(mod.overlay.kind, "dialog");
  assert.equal(mod.overlay.width, 640);
  assert.equal(mod.palette.length, 1);
  assert.equal(mod.palette[0].command, "mod.open");
  assert.deepEqual(mod.palette[0].args, { name: "crook" });
});

test("status JSON validates against schema/status.schema.json", { skip: !existsSync(SCHEMA) && "schema/status.schema.json does not exist yet (binary task 7.2)" }, () => {
  const schema = JSON.parse(readFileSync(SCHEMA, "utf8"));
  const sample = JSON.parse(
    status([
      flock("a", {
        notes_folder: "/n",
        what: "w", why: null, where_it_stands: "s\nt", links: [{ label: "L", url: "https://x" }], repos: ["/r"],
        coordinator: { session_id: "s", terminal: { id: "t1", state: "idle", app: "claude-code" } },
        children: [
          {
            name: "x", role: "child", model: "sonnet", state: "active", folder: "/w/x", repo: null, branch: null,
            brief: "/f/briefs/x.md", terminal: null,
            result: { path: "/f/results/x.md", status: "missing", delivered: false },
          },
        ],
      }),
    ]),
  );
  assert.deepEqual(validate(schema, sample), []);
  assert.notDeepEqual(validate(schema, { ...sample, version: 2 }), []);
  // What the mod reads must come back out of what the schema accepts.
  assert.equal(lib.parseStatus(JSON.stringify(sample)).error, undefined);
  assert.equal(lib.parseStatus(JSON.stringify(sample)).flocks[0].links[0].url, "https://x");
  // The schema requires the five fields, but the mod still parses a flock without them (an older crook).
  const bare = JSON.parse(status([flock("b")]));
  assert.ok(validate(schema, bare).some((e) => e.includes("missing links")));
  assert.deepEqual(lib.parseStatus(JSON.stringify(bare)).flocks[0].links, []);
  assert.deepEqual(lib.parseStatus(JSON.stringify(sample)).flocks[0].children, [
    { name: "x", model: "sonnet", state: "active", repo: null, branch: null, terminal: null, result: "missing" },
  ]);
});

test("propertiesEdit sends only what changed", () => {
  const before = {
    what: "a",
    why: null,
    where_it_stands: "x",
    links: [{ label: "docs", url: "https://e.com" }],
    repos: ["/r/one"],
  };
  const same = { what: "a ", why: "", whereItStands: "x", links: before.links, repos: ["/r/one"] };
  assert.deepEqual(lib.propertiesEdit(before, same), {});
  const now = {
    what: "b",
    why: "",
    whereItStands: "",
    links: [{ label: "new", url: "https://n.com" }, { label: "renamed", url: "https://e.com" }],
    repos: ["/r/two"],
  };
  assert.deepEqual(lib.propertiesEdit(before, now), {
    what: "b",
    whereItStands: "",
    addLinks: now.links,
    removeLinks: ["https://e.com"],
    addRepos: ["/r/two"],
    removeRepos: ["/r/one"],
  });
});

test("flockForSpace finds the flock by its space id, else null", () => {
  const flocks = [flock("a"), flock("b", { space: "" }), flock("c", { space: "crook-c" })];
  assert.equal(lib.flockForSpace("crook-a", flocks)?.slug, "a");
  assert.equal(lib.flockForSpace("crook-b", flocks)?.slug, "b");
  assert.equal(lib.flockForSpace("crook-c", flocks)?.slug, "c");
  assert.equal(lib.flockForSpace("crook-zzz", flocks), null);
  assert.equal(lib.flockForSpace("s1", flocks), null);
  assert.equal(lib.flockForSpace(null, flocks), null);
  assert.equal(lib.flockForSpace("", flocks), null);
  assert.equal(lib.flockForSpace("crook-a", undefined), null);
});

test("flockForSpace skips closed flocks", () => {
  assert.equal(lib.flockForSpace("crook-a", [flock("a", { state: "done" })]), null);
  assert.equal(lib.flockForSpace("crook-a", [flock("a", { state: "done" }), flock("a")])?.state, "active");
});

test("spaceFolder offers the focused terminal's folder, not the folder the space was made in", () => {
  const dotfiles = { id: "sp2", folder: "/home/me/projects/me/obsidiary", machine: null };
  const at = { space: "sp2", cwd: "/home/me/projects/me/dotfiles" };
  assert.equal(lib.spaceFolder(dotfiles, at), "/home/me/projects/me/dotfiles");
  assert.equal(lib.spaceFolder(dotfiles, { space: "sp2", cwd: null }), "/home/me/projects/me/obsidiary");
  assert.equal(lib.spaceFolder(undefined, at), "/home/me/projects/me/dotfiles");
  assert.equal(lib.spaceFolder({ ...dotfiles, machine: "box" }, at), null);
  assert.equal(lib.spaceFolder(undefined, null), null);
});

test("linkLabel names a GitHub pull request or issue repo#number", () => {
  assert.equal(lib.linkLabel("https://github.com/herdrdev/herdr-app/pull/247"), "herdr-app#247");
  assert.equal(lib.linkLabel("https://github.com/herdrdev/herdr-app/issues/9/"), "herdr-app#9");
  assert.equal(lib.linkLabel("https://github.com/herdrdev/herdr-app/pull/247?diff=split#files"), "herdr-app#247");
});

test("linkLabel falls back to the last path segment, then the host", () => {
  assert.equal(lib.linkLabel("https://example.com/docs/getting%20started/"), "getting started");
  assert.equal(lib.linkLabel("https://example.com/a/b?x=1#top"), "b");
  assert.equal(lib.linkLabel("https://github.com/herdrdev/herdr-app"), "herdr-app");
  assert.equal(lib.linkLabel("https://example.com"), "example.com");
  assert.equal(lib.linkLabel("https://example.com/"), "example.com");
  assert.equal(lib.linkLabel("https://example.com/%E0%A4%A"), "%E0%A4%A");
});

test("linkLabel strips control characters a percent escape would put in the label", () => {
  assert.equal(lib.linkLabel("https://example.com/a/x%0Acrook:%20Run"), "xcrook: Run");
  assert.equal(lib.linkLabel("https://example.com/a/%0A%0D"), "example.com");
});

test("checkLink refuses a control character in the URL or the label", () => {
  assert.deepEqual(lib.checkLink("", "https://a.example/x\ncrook: Run", []).fields, ["url"]);
  assert.deepEqual(lib.checkLink("a\nb", "https://a.example", []).fields, ["label"]);
});

test("linkLabel copes with a URL that is not http(s)", () => {
  assert.equal(lib.linkLabel("ftp://files.example.com/pub/readme.txt"), "readme.txt");
  assert.equal(lib.linkLabel("not a url"), "not a url");
});

test("checkLink names the input at fault for a refused Add", () => {
  const links = [{ label: "a", url: "https://a.example" }];
  assert.deepEqual(lib.checkLink("", "", links), { fields: ["url"], message: "Type the link's URL first." });
  assert.deepEqual(lib.checkLink("x", "ftp://a", links).fields, ["url"]);
  assert.match(lib.checkLink("x", "ftp://a", links).message, /http:\/\//);
  assert.deepEqual(lib.checkLink("", "https://a.example", links), { fields: ["url"], message: "That URL is already linked." });
  assert.equal(lib.checkLink("", "https://b.example", links), null);
});

test("halfLink marks whichever link inputs hold text", () => {
  assert.deepEqual(lib.halfLink("", ""), []);
  assert.deepEqual(lib.halfLink("x", ""), ["label"]);
  assert.deepEqual(lib.halfLink("", " u "), ["url"]);
  assert.deepEqual(lib.halfLink("x", "u"), ["label", "url"]);
});

test("samePath ignores a trailing slash and macOS's /private prefix", () => {
  assert.equal(lib.samePath("/a/b", "/a/b"), true);
  assert.equal(lib.samePath("/a/b/", "/a/b"), true);
  assert.equal(lib.samePath("/var/folders/x/repo", "/private/var/folders/x/repo"), true);
  assert.equal(lib.samePath("/private/tmp/r/", "/tmp/r"), true);
  assert.equal(lib.samePath("/etc/r", "/private/etc/r"), true);
  assert.equal(lib.samePath("/a/b", "/a/c"), false);
  assert.equal(lib.samePath("/var/a", "/private/var/b"), false);
});

const TERMINALS = JSON.parse(readFileSync(join(root, "tests", "mod", "fixtures", "terminals.json"), "utf8"));
const coordinator = TERMINALS.idle[0];
const childT = (over = {}) => ({ ...structuredClone(TERMINALS.working[1]), ...over });
const withLabels = (t, labels) => ({ ...t, labels: { ...t.labels, ...labels } });

test("parseStatus keeps children and defaults bad fields", () => {
  const full = {
    name: "one", model: "opus", state: "active", repo: "/r", branch: "crook/a/one",
    terminal: { state: "working" }, result: { status: "done" },
  };
  const kids = (children) => lib.parseStatus(status([flock("a", { children })])).flocks[0].children;
  assert.deepEqual(kids([full]), [
    { name: "one", model: "opus", state: "active", repo: "/r", branch: "crook/a/one", terminal: { state: "working" }, result: "done" },
  ]);
  assert.deepEqual(kids("x"), []);
  assert.deepEqual(kids([{ model: "m" }, null, { name: 3 }, { name: "" }]), []);
  assert.deepEqual(kids([{ name: "b", model: 1, state: 2, repo: 3, branch: 4, terminal: {}, result: {} }]), [
    { name: "b", model: "", state: "", repo: null, branch: null, terminal: null, result: "missing" },
  ]);
  assert.deepEqual(kids([{ name: "c", terminal: { state: 1 } }])[0].terminal, null);
  assert.equal(lib.parseStatus(status([flock("a")])).flocks[0].children.length, 0);
});

test("childTerminals matches the flock and child labels on a live agent", () => {
  const bareShell = withLabels(childT({ program: { key: "sh", agent: false } }), { "crook.child": "shell" });
  const finished = withLabels(childT({ state: "exited" }), { "crook.child": "gone" });
  const other = withLabels(childT(), { "crook.flock": "other", "crook.child": "one" });
  const noChild = childT({ labels: { "crook.flock": "demo" } });
  const r = lib.childTerminals([coordinator, bareShell, finished, other, noChild], "demo");
  assert.equal(r.seen, true);
  assert.equal(r.live.size, 0);
  assert.equal(lib.childTerminals([coordinator], "demo").seen, true);
  assert.equal(lib.childTerminals([other], "demo").seen, false);
  assert.equal(lib.childTerminals(null, "demo").seen, false);

  const working = childT({ status: "working" });
  const blocked = childT({ status: "blocked" });
  assert.equal(lib.childTerminals([working, blocked], "demo").live.get("one"), "blocked");
  assert.equal(lib.childTerminals([blocked, working], "demo").live.get("one"), "blocked");
  assert.equal(lib.childTerminals([childT({ status: "idle" }), childT({ status: "error" })], "demo").live.get("one"), "error");
  assert.equal(lib.childTerminals([childT({ status: "idle" }), working], "demo").live.get("one"), "working");
  const noStatus = childT();
  delete noStatus.status;
  assert.equal(lib.childTerminals([noStatus], "demo").live.get("one"), "working");
});

test("childTerminals lets a resumed child's live agent decide over its restored shell", () => {
  const shell = childT({ program: { key: "sh", agent: false } });
  delete shell.status;
  const agent = childT({ status: "blocked" });
  for (const order of [[shell, agent], [agent, shell]]) {
    const terminals = lib.childTerminals(order, "demo");
    assert.equal(terminals.live.get("one"), "blocked");
    assert.equal(lib.childState(kid({ name: "one" }), terminals), "blocked");
  }
});

const seenWith = (live = {}) => ({ seen: true, live: new Map(Object.entries(live)) });
const kid = (over = {}) => ({
  name: "one", model: "m", state: "active", repo: null, branch: null, terminal: { state: "working" }, result: "missing", ...over,
});

test("childState covers each rule", () => {
  const live = (word) => seenWith({ one: word });
  // 1: the roster says done
  assert.equal(lib.childState(kid({ state: "done", result: "done" }), live("working")), "done");
  assert.equal(lib.childState(kid({ state: "done", result: "failed" }), live("working")), "failed");
  assert.equal(lib.childState(kid({ state: "done", result: "working" }), live("working")), "stopped");
  assert.equal(lib.childState(kid({ state: "done" }), seenWith()), "stopped");
  // 2: no live agent terminal
  assert.equal(lib.childState(kid(), seenWith()), "paused");
  // 3
  assert.equal(lib.childState(kid(), live("blocked")), "blocked");
  assert.equal(lib.childState(kid(), live("error")), "error");
  // 4
  assert.equal(lib.childState(kid(), live("working")), "working");
  assert.equal(lib.childState(kid(), live("live")), "working");
  // 5
  assert.equal(lib.childState(kid(), live("idle")), "idle");
  assert.equal(lib.childState(kid({ result: "done" }), live("idle")), "done");
  assert.equal(lib.childState(kid({ result: "failed" }), live("idle")), "failed");
  assert.equal(lib.childState(kid({ result: "done" }), live("done")), "done");
  assert.equal(lib.childState(kid({ result: "failed" }), live("done")), "failed");
  assert.equal(lib.childState(kid(), live("done")), "idle");
  // 6
  assert.equal(lib.childState(kid(), live("thinking")), "thinking");
});

test("childState trusts terminals() once it sees the flock", () => {
  const shellOnly = lib.childTerminals(
    [coordinator, withLabels(childT({ program: { key: "sh", agent: false } }), {})],
    "demo",
  );
  assert.equal(shellOnly.seen, true);
  assert.equal(lib.childState(kid({ terminal: { state: "working" } }), shellOnly), "paused");
});

test("childTerminals keeps trusting terminals() once the flock was seen", () => {
  const gone = lib.childTerminals([], "demo", true);
  assert.equal(gone.seen, true);
  assert.equal(lib.childState(kid({ terminal: { state: "working" } }), gone), "paused");
  assert.equal(lib.childTerminals([coordinator], "demo", false).seen, true);
  const reset = lib.childTerminals([], "demo", false);
  assert.equal(reset.seen, false);
  assert.equal(lib.childState(kid({ terminal: { state: "working" } }), reset), "working");
});

test("hcLine hides an hc error only while terminals() shows the flock now", () => {
  assert.equal(lib.hcLine("no core", lib.childTerminals([coordinator], "demo")), null);
  assert.equal(lib.hcLine("no core", lib.childTerminals([coordinator], "demo", true)), null);
  assert.equal(lib.hcLine("no core", lib.childTerminals([], "demo", true)), "hc: no core");
  assert.equal(lib.hcLine("no core", lib.childTerminals([], "demo")), "hc: no core");
  assert.equal(lib.hcLine(null, lib.childTerminals([], "demo", true)), null);
});

test("childState falls back to crook status when terminals() never saw the flock", () => {
  const unseen = { seen: false, live: new Map() };
  assert.equal(lib.childState(kid({ terminal: { state: "blocked" } }), unseen), "blocked");
  assert.equal(lib.childState(kid({ terminal: { state: "live" } }), unseen), "working");
  assert.equal(lib.childState(kid({ terminal: null }), unseen), "paused");
});

const tkid = (name, repo, over = {}) => kid({ name, repo, model: "sonnet", branch: `crook/a/${name}`, ...over });
const tf = (over = {}) => ({ slug: "a", folder: "/f/2026-12-03-a", repos: [], children: [], ...over });
const idle = { seen: true, live: new Map() };

test("flockTree groups children under their repository", () => {
  const tree = lib.flockTree(
    tf({
      repos: ["/w/one", "/w/two"],
      children: [tkid("a", "/w/one"), tkid("b", null), tkid("c", "/w/one")],
    }),
    seenWith({ a: "working", b: "blocked" }),
  );
  assert.deepEqual(tree, [
    {
      kind: "repo", path: "/w/one", name: "one", listed: true,
      children: [
        { name: "a", model: "sonnet", branch: "crook/a/a", state: "working" },
        { name: "c", model: "sonnet", branch: "crook/a/c", state: "paused" },
      ],
    },
    { kind: "repo", path: "/w/two", name: "two", listed: true, children: [] },
    {
      kind: "folder", path: "/f/2026-12-03-a", name: "flock folder", listed: true,
      children: [{ name: "b", model: "sonnet", branch: "crook/a/b", state: "blocked" }],
    },
  ]);
});

test("flockTree marks an unlisted repository after the listed ones", () => {
  const tree = lib.flockTree(
    tf({ repos: ["/w/one"], children: [tkid("a", "/w/x"), tkid("b", "/w/one"), tkid("c", "/w/y"), tkid("d", "/w/x/")] }),
    idle,
  );
  assert.deepEqual(tree.map((r) => [r.path, r.listed, r.children.map((c) => c.name)]), [
    ["/w/one", true, ["b"]],
    ["/w/x", false, ["a", "d"]],
    ["/w/y", false, ["c"]],
  ]);
  assert.equal(tree[1].name, "x");
});

test("flockTree matches /var against /private/var and a trailing slash", () => {
  const tree = lib.flockTree(tf({ repos: ["/var/r/"], children: [tkid("a", "/private/var/r")] }), idle);
  assert.equal(tree.length, 1);
  assert.equal(tree[0].listed, true);
  assert.equal(tree[0].children.length, 1);
});

test("flockTree with nothing is empty", () => {
  assert.deepEqual(lib.flockTree(tf(), idle), []);
  const tree = lib.flockTree(tf({ children: [tkid("a", null)] }), idle);
  assert.deepEqual(tree.map((r) => [r.kind, r.name]), [["folder", "flock folder"]]);
});

test("briefLines", () => {
  assert.deepEqual(lib.briefLines("a\n\n  b  \r\n \nc", 3, 280), { lines: ["a", "b", "c"], more: false });
  assert.deepEqual(lib.briefLines("a\nb\nc\nd", 3, 280), { lines: ["a", "b", "c"], more: true });
  assert.deepEqual(lib.briefLines("x".repeat(400), 3, 280), { lines: ["x".repeat(280)], more: true });
  assert.deepEqual(lib.briefLines("abcd\nefgh", 3, 6), { lines: ["abcd", "ef"], more: true });
  assert.deepEqual(lib.briefLines("abcd\nefgh", 3, 4), { lines: ["abcd"], more: true });
  assert.deepEqual(lib.briefLines(null, 3, 280), { lines: [], more: false });
  assert.deepEqual(lib.briefLines("  \n ", 3, 280), { lines: [], more: false });
});

test("spaceSlug", () => {
  assert.equal(lib.spaceSlug("crook-demo"), "demo");
  assert.equal(lib.spaceSlug("crook-"), null);
  assert.equal(lib.spaceSlug("other"), null);
  assert.equal(lib.spaceSlug(null), null);
});

test("stateColour gives the decided key for each word", () => {
  const keys = {
    working: "working", blocked: "blocked", error: "blocked", failed: "blocked",
    idle: "idle", paused: "idle", stopped: "idle", done: "muted",
  };
  for (const [word, key] of Object.entries(keys)) assert.equal(lib.stateColour(word), key, word);
  assert.equal(lib.stateColour("thinking"), "unknown");
});

test("windowFlock", () => {
  assert.deepEqual(lib.windowStatusArgs("demo"), ["status", "demo", "--json"]);
  const ok = (flocks, extra) => ({ ok: true, stdout: status(flocks, extra), error: null });
  const r = lib.windowFlock(ok([flock("demo")], { hc_error: "no core" }), "demo");
  assert.equal(r.flock.slug, "demo");
  assert.equal(r.hcError, "no core");
  assert.equal(lib.windowFlock(ok([flock("demo")]), "demo").hcError, null);
  assert.deepEqual(
    lib.windowFlock({ ok: false, stdout: "", error: 'no flock named "x" (see `crook status`)' }, "x"),
    { notFlock: true },
  );
  assert.deepEqual(lib.windowFlock(ok([flock("demo", { state: "closed" })]), "demo"), { notFlock: true });
  assert.deepEqual(lib.windowFlock(ok([]), "demo"), { notFlock: true });
  assert.deepEqual(
    lib.windowFlock({ ok: false, stdout: "", error: "crook was not found or cannot be run." }, "demo"),
    { error: "crook was not found or cannot be run." },
  );
  assert.ok(lib.windowFlock({ ok: true, stdout: "nope", error: null }, "demo").error);
  assert.deepEqual(
    lib.windowFlock({ ok: false, stdout: "", error: 'invalid slug "A b": use lowercase letters' }, "A b"),
    { notFlock: true },
  );
});
