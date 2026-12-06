// The Flocks dialog: list, start, open and close crook flocks. Every step is a crook call (ADR 0020), and
// crook's own error text is what the dialog shows. Only the Flock window draws a tree (ADR 0030).

import { View, div } from "gpui-kit";
import { v_flex, h_flex, InputState, Input, TextareaState, Textarea } from "gpui-base";
import { run, props, focused, openOverlay, closeOverlay, watchFolder, theme, spaces, terminals, exec, home, appHome, readTextFile, notify, checking, pickFolder, window } from "herdr";
import {
  CROOK_TIMEOUT_MS,
  crookArgv,
  statusArgs,
  newArgs,
  openArgs,
  closeArgs,
  errorText,
  parseStatus,
  checkSlug,
  liveFlocks,
  sortFlocks,
  versionHint,
  closeToast,
  editArgs,
  propertiesEdit,
  standsLine,
  openUrlArgv,
  flockForSpace,
  spaceSlug,
  windowStatusArgs,
  windowFlock,
  childTerminals,
  hcLine,
  flockTree,
  briefLines,
  stateColour,
  linkLabel,
  checkLink,
  samePath,
  halfLink,
} from "./lib.js";

const SPINNER = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const SPACE_WAIT_MS = 10_000;
const WINDOW_RETRY_MS = 10_000;
const WINDOW_READ_GAP_MS = 1_000;

// The only place the mod starts a program. Returns { ok, stdout, stderr, error }.
async function runCrook(args) {
  if (checking()) return { ok: false, stdout: "", stderr: "", error: "Not run while herdr-app checks the mod." };
  try {
    const r = await exec("sh", crookArgv(args), { cwd: home(), timeout: CROOK_TIMEOUT_MS });
    const error = errorText(r);
    return { ok: error === null, stdout: r.stdout ?? "", stderr: r.stderr ?? "", error };
  } catch (thrown) {
    return { ok: false, stdout: "", stderr: "", error: errorText({ thrown }) };
  }
}

// `crook status --json`, parsed: { flocks, crookVersion, hcError } or { error }.
async function readStatus() {
  const r = await runCrook(statusArgs());
  return r.ok ? parseStatus(r.stdout) : { error: r.error };
}

async function readMarker() {
  try {
    return await readTextFile(`${appHome()}/mods/crook/.crook-version`);
  } catch {
    return null;
  }
}

export default class Flocks extends View {
  init(_props, cx) {
    this.window = props()?.view === "window";
    if (this.window) return this.initWindow();
    this.view = "list"; // "list" | "new" | "close" | "properties" | "space" | "pick"
    this.busy = false;
    this.busyText = "working…";
    this.error = ""; // shown under the form, or under the confirm
    this.sel = null; // the selected flock's slug; null is the "+ New flock…" row
    this.retry = null; // what Retry does after a failed Open
    this.flocks = undefined; // undefined while loading
    this.listError = "";
    this.hcError = null;
    this.hint = null;
    this.target = null; // the slug the close confirm is about
    this.refreshId = 0;
    this.name = "";
    this.marks = { name: false, label: false, url: false }; // inputs the last refused action found at fault
    this.nameInput = InputState.new({ placeholder: "login-bug" });
    this.nameInput.on("change", (_e, cx) => {
      this.name = this.nameInput.value();
      this.error = "";
      this.marks.name = false;
      cx.notify();
    });
    this.nameInput.on("submit", (_e, cx) => this.create(cx));
    this.nameFocused = true;
    this.nameInput.on("focus", (_e, cx) => { this.nameFocused = true; cx.notify(); });
    this.nameInput.on("blur", (_e, cx) => { this.nameFocused = false; cx.notify(); });
    this.linksOpen = false; // the New view's collapsed sections
    this.reposOpen = false;
    this.propSlug = null; // the flock the Properties view is about
    this.propBefore = null; // that flock as it was when the view opened; Save sends only the difference
    this.propLinks = [];
    this.propRepos = [];
    this.what = TextareaState.new({ placeholder: "What this flock is for", rows: 3 });
    this.why = TextareaState.new({ placeholder: "Why it matters", rows: 3 });
    this.stands = TextareaState.new({ placeholder: "Where the work stands now", rows: 5 });
    for (const state of [this.what, this.why, this.stands]) state.on("change", (_e, cx) => { this.error = ""; cx.notify(); });
    this.linkLabel = InputState.new({ placeholder: "Label" });
    this.linkUrl = InputState.new({ placeholder: "https://…" });
    for (const [key, state] of [["label", this.linkLabel], ["url", this.linkUrl]]) {
      state.on("change", (_e, cx) => { this.error = ""; this.marks[key] = false; cx.notify(); });
      state.on("submit", (_e, cx) => this.addLink(cx));
    }
    this.spaceFolder = null; // the folder of the space the dialog opened over, offered to New and Add
    this.pickSel = 0;
    this.routed = false; // the first status answer picks the opening view, once
    this.openSlug = props()?.view === "properties" ? props().slug ?? null : null; // asked for by the Flock window
    // Read now: later the focus may have moved (spike 30).
    const at = focused();
    this.spaceId = at?.space ?? null;
    const space = spaces().find((s) => s.id === this.spaceId);
    // The space's own folder, not the terminal's cwd, which may have moved to another repository. A remote space's
    // folder is on another machine, so it offers none.
    this.spaceFolder = space ? (space.machine ? null : space.folder || at?.cwd || null) : at?.cwd || null;
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.refresh(cx);
  }

  // The Flock window keeps no input and no focus. It starts knowing nothing: `focused()` is null right after an app
  // restart (spike 30), so the space is read in every render.
  initWindow() {
    this.wSpace = undefined; // the space the last render saw; null means the app has not said yet
    this.wFlock = null;
    this.wLoaded = false;
    this.wError = "";
    this.error = "";
    this.wHcError = null;
    this.wSeen = false; // terminals() has shown this flock since the space changed
    this.wRead = 0; // bumped on a space change, so an answer for the old space is dropped
    this.wBusy = false;
    this.wAgain = false; // a wake came while a read ran: read once more after it
    this.wStart = 0;
    this.wLast = 0;
    this.wFolder = null; // the folder under watch
    this.wWatch = null;
    this.wLoop = 0;
  }

  // Read the focused space's flock. One read runs at a time, at least WINDOW_READ_GAP_MS apart; a wake meanwhile
  // asks for one more after it.
  readWindow(cx) {
    if (checking()) return;
    if (this.wBusy) {
      this.wAgain = true;
      return;
    }
    this.wBusy = true;
    const start = ++this.wStart;
    cx.spawn(async (cx) => {
      let retry = false;
      try {
        do {
          this.wAgain = false;
          const wait = this.wLast + WINDOW_READ_GAP_MS - Date.now();
          if (wait > 0) await cx.sleep(wait);
          this.wLast = Date.now();
          const id = this.wRead;
          const slug = spaceSlug(this.wSpace);
          let got;
          if (slug === null) {
            got = { notFlock: true };
          } else {
            try {
              got = windowFlock(await runCrook(windowStatusArgs(slug)), slug);
            } catch (thrown) {
              got = { error: String(thrown?.message ?? thrown) };
            }
          }
          if (id !== this.wRead) continue;
          retry = Boolean(got.error);
          if (got.error) {
            this.wError = got.error;
          } else {
            this.wError = "";
            this.wFlock = got.flock ?? null;
            this.wHcError = got.hcError ?? null;
            this.wLoaded = true;
            this.watchFlock(this.wFlock?.folder ?? null, cx);
          }
          cx.notify();
        } while (this.wAgain && !checking());
      } finally {
        this.wBusy = false;
      }
      // Nothing else would wake the window: try again while reads fail. A newer read or a space change drops this.
      if (retry && !this.wAgain) {
        await cx.sleep(WINDOW_RETRY_MS);
        if (start === this.wStart && !this.wBusy) this.readWindow(cx);
      }
    });
  }

  // One watch loop on the flock's folder, restarted when the flock changes. crook writes `roster.json` by
  // rename, which wakes the watch; no timer polls.
  watchFlock(folder, cx) {
    if (folder === this.wFolder) return;
    this.wFolder = folder;
    this.wWatch?.cancel();
    this.wWatch = null;
    const loop = ++this.wLoop;
    if (!folder || checking()) return;
    cx.spawn(async (cx) => {
      while (loop === this.wLoop) {
        const watch = watchFolder(folder);
        this.wWatch = watch;
        try {
          await watch;
        } catch {
          // The folder may have gone: forget it, and read again later so a good read re-arms the watch.
          if (loop !== this.wLoop) return;
          this.wFolder = null;
          await cx.sleep(WINDOW_RETRY_MS);
          if (this.wFolder === null) this.readWindow(cx);
          return;
        }
        if (loop !== this.wLoop) return;
        // One edit is a temporary file and a rename: let both land before reading.
        await cx.sleep(150);
        if (loop !== this.wLoop) return;
        this.readWindow(cx);
      }
    });
  }

  showFlockWindow() {
    openOverlay({ mod: "crook", kind: "window", key: "crook-flock", keep: true, props: { view: "window" } });
    this.dismiss();
  }

  // After the first status answer: a flock's space opens its Properties, another space with a folder offers the
  // two actions, anything else stays on the list. Skipped when the person already left the list.
  route(cx) {
    if (this.routed) return;
    this.routed = true;
    if (this.view !== "list" || this.busy) return;
    if (this.openSlug) {
      const asked = (this.flocks ?? []).find((f) => f.slug === this.openSlug && f.state === "active");
      if (asked) this.openProperties(asked, cx);
      return;
    }
    if (!this.spaceId) return;
    const flock = flockForSpace(this.spaceId, this.flocks);
    if (flock) this.openProperties(flock, cx);
    else if (this.spaceFolder) this.show("space", cx);
  }

  dismiss() {
    closeOverlay(props().overlay);
  }

  // Re-read the flock list. A late answer from an older call is dropped.
  refresh(cx) {
    if (checking()) return;
    const id = ++this.refreshId;
    this.listError = "";
    this.retry = null;
    cx.spawn(async (cx) => {
      let status;
      try {
        status = await readStatus();
      } catch (thrown) {
        status = { error: String(thrown?.message ?? thrown) };
      }
      if (id !== this.refreshId) return;
      if (status.error) {
        this.flocks = [];
        this.listError = status.error;
        this.hcError = null;
        this.hint = null;
        this.retry = null;
      } else {
        this.flocks = status.flocks;
        this.hcError = status.hcError;
        const hint = versionHint(await readMarker(), status.crookVersion);
        if (id !== this.refreshId) return;
        this.hint = hint;
      }
      cx.notify();
      if (!status.error) this.route(cx);
    });
  }

  rows() {
    return sortFlocks(this.flocks ?? [], liveFlocks(terminals()));
  }

  // The selected row: 0 is the "+ New flock…" row. A slug that left the list falls back to it.
  index(rows) {
    return this.sel === null ? 0 : rows.findIndex((f) => f.slug === this.sel) + 1;
  }

  // `init.repos` fills the New view's repositories (the Flocks "new" entry point for a pre-filled repository).
  show(view, cx, init = {}) {
    this.view = view;
    this.routed = true; // once the person navigates, a late status answer must not move them
    this.error = "";
    this.marks = { name: false, label: false, url: false };
    if (view === "pick") this.pickSel = -1; // pickIndex() settles on the first pickable row
    if (view === "new") this.resetNew(init);
    // The target mounts on the next frame, so ask again shortly after.
    const focus = () => (view === "new" ? this.nameInput.focus() : view === "properties" ? this.what.focus() : this.handle.focus());
    focus();
    cx.timer.after(80, focus);
    cx.notify();
  }

  resetNew({ repos = [] } = {}) {
    this.name = "";
    this.nameInput.set_value("");
    this.what.set_value("");
    this.why.set_value("");
    this.linkLabel.set_value("");
    this.linkUrl.set_value("");
    this.propLinks = [];
    this.propRepos = [...repos];
    this.linksOpen = false;
    this.reposOpen = repos.length > 0;
    this.error = "";
  }

  openProperties(flock, cx) {
    if (this.busy || !flock) return;
    this.propSlug = flock.slug;
    this.propBefore = flock;
    this.propLinks = flock.links.map((l) => ({ ...l }));
    this.propRepos = [...flock.repos];
    this.what.set_value(flock.what ?? "");
    this.why.set_value(flock.why ?? "");
    this.stands.set_value(flock.where_it_stands ?? "");
    this.linkLabel.set_value("");
    this.linkUrl.set_value("");
    this.show("properties", cx);
  }

  addLink(cx) {
    const refused = checkLink(this.linkLabel.value(), this.linkUrl.value(), this.propLinks);
    if (refused) {
      this.error = refused.message;
      this.marks = { name: false, label: false, url: false };
      for (const f of refused.fields) this.marks[f] = true;
    } else {
      const url = this.linkUrl.value().trim();
      this.propLinks.push({ label: this.linkLabel.value().trim() || linkLabel(url), url });
      this.linkLabel.set_value("");
      this.linkUrl.set_value("");
      this.error = "";
      this.marks = { name: false, label: false, url: false };
    }
    cx.notify();
  }

  addRepo(cx) {
    if (this.busy) return;
    this.error = "";
    const { view, propSlug } = this;
    cx.spawn(async (cx) => {
      let folder = null;
      let failure = "";
      try {
        folder = await pickFolder({ prompt: "Add a repository to this flock" });
      } catch (thrown) {
        failure = String(thrown?.message ?? thrown);
      }
      // The person may have left the view, or opened another flock, while the picker was up.
      if (this.view !== view || this.propSlug !== propSlug) return;
      if (failure) this.error = failure;
      if (folder && !this.propRepos.includes(folder)) this.propRepos.push(folder);
      cx.notify();
    });
  }

  openLink(url, cx) {
    const argv = openUrlArgv(window()?.platform, url);
    if (!argv || checking()) return;
    cx.spawn(async (cx) => {
      try {
        const r = await exec(argv[0], argv.slice(1), { cwd: home(), timeout: 10_000 });
        if (r.code !== 0) this.error = `Could not open the link: ${errorText(r) ?? "failed"}`;
        else this.error = "";
      } catch (thrown) {
        this.error = `Could not open the link: ${String(thrown?.message ?? thrown)}`;
      }
      cx.notify();
    });
  }

  saveProperties(cx) {
    if (this.busy || !this.propSlug) return;
    const half = halfLink(this.linkLabel.value(), this.linkUrl.value());
    if (half.length > 0) {
      this.error = "Add the link, or clear its fields, before saving.";
      this.marks = { name: false, label: half.includes("label"), url: half.includes("url") };
      return cx.notify();
    }
    const slug = this.propSlug;
    const edit = propertiesEdit(this.propBefore, {
      what: this.what.value(),
      why: this.why.value(),
      whereItStands: this.stands.value(),
      links: this.propLinks,
      repos: this.propRepos,
    });
    const args = editArgs(slug, edit);
    if (args === null) return this.show("list", cx);
    this.error = "";
    cx.spawn((cx) =>
      this.guarded(cx, "saving…", async () => {
        const r = await runCrook(args);
        if (!r.ok) {
          this.error = r.error;
          return;
        }
        this.show("list", cx);
        this.refresh(cx);
      }, (m) => { this.error = m; }),
    );
  }

  // One `crook edit --add-repo`; crook stores the working-tree top or refuses a folder outside git.
  addFolder(flock, cx) {
    if (this.busy || !flock || !this.spaceFolder) return;
    const args = editArgs(flock.slug, { addRepos: [this.spaceFolder] });
    this.error = "";
    let landed = null;
    cx.spawn(async (cx) => {
      await this.guarded(cx, "adding…", async () => {
        const r = await runCrook(args);
        if (!r.ok) {
          this.error = r.error;
          return;
        }
        const status = await readStatus();
        if (status.flocks) this.flocks = status.flocks;
        landed = (status.flocks ?? []).find((f) => f.slug === flock.slug) ?? null;
        if (!landed) this.show("list", cx);
      }, (m) => { this.error = m; });
      if (landed) this.openProperties(landed, cx);
    });
  }

  // Wait for the flock's space to show up in the app, then select it. False when it never did.
  async selectSpace(id, cx, waitMs) {
    const deadline = Date.now() + waitMs;
    for (;;) {
      if (spaces().some((s) => s.id === id)) {
        run("space.select", { id });
        return true;
      }
      if (Date.now() >= deadline) return false;
      await cx.sleep(200);
    }
  }

  // After `new` or `open`: read the flock's space from status again, then select it.
  async arrive(slug, fallbackSpace, cx) {
    const status = await readStatus();
    const space = (status.flocks ?? []).find((f) => f.slug === slug)?.space || fallbackSpace;
    if (space && (await this.selectSpace(space, cx, SPACE_WAIT_MS))) return;
    notify({ title: "Flock started; its space has not shown yet.", level: "info" });
  }

  // Runs `work` as the one busy section: `busy` always resets, and a throw shows as an error.
  // `fail(message)` says where an error is shown.
  async guarded(cx, text, work, fail) {
    this.busy = true;
    this.busyText = text;
    cx.notify();
    try {
      await work();
    } catch (thrown) {
      fail(String(thrown?.message ?? thrown));
    } finally {
      this.busy = false;
      cx.notify();
    }
  }

  create(cx) {
    if (this.busy) return;
    const slug = this.name;
    const check = checkSlug(slug);
    const half = halfLink(this.linkLabel.value(), this.linkUrl.value());
    if (!check.ok || half.length > 0) {
      this.marks = { name: !check.ok, label: half.includes("label"), url: half.includes("url") };
      if (half.length > 0) this.error = "Add the link, or clear its fields, before creating.";
      else this.error = check.empty ? "Type a name for the flock." : check.message;
      return cx.notify();
    }
    const args = newArgs(slug, {
      what: this.what.value(),
      why: this.why.value(),
      links: this.propLinks,
      repos: this.propRepos,
    });
    this.error = "";
    cx.spawn((cx) =>
      this.guarded(cx, "starting…", async () => {
        const r = await runCrook(args);
        if (!r.ok) {
          this.error = r.error;
          return;
        }
        await this.arrive(slug, "", cx);
        this.dismiss();
      }, (m) => { this.error = m; }),
    );
  }

  open(flock, cx) {
    if (this.busy || !flock) return;
    this.listError = "";
    this.retry = null;
    cx.spawn((cx) =>
      this.guarded(cx, flock.running ? "working…" : "starting…", async () => {
        const failed = (message) => {
          this.listError = message;
          this.retry = (cx) => this.open(this.rows().find((f) => f.slug === flock.slug) ?? flock, cx);
        };
        if (flock.running) {
          // Nothing to start: only show its space, which must already be in the app.
          if (flock.space && (await this.selectSpace(flock.space, cx, 0))) return this.dismiss();
          return failed("The flock is running, but its space is not in the app.");
        }
        const r = await runCrook(openArgs(flock.slug));
        if (!r.ok) return failed(r.error);
        await this.arrive(flock.slug, flock.space, cx);
        this.dismiss();
      }, (m) => {
        this.listError = m;
        this.retry = (cx) => this.open(this.rows().find((f) => f.slug === flock.slug) ?? flock, cx);
      }),
    );
  }

  confirmClose(flock, cx) {
    if (this.busy || !flock) return;
    this.target = flock.slug;
    this.show("close", cx);
  }

  closeFlock(cx) {
    if (this.busy || !this.target) return;
    const slug = this.target;
    this.error = "";
    cx.spawn((cx) =>
      this.guarded(cx, "closing…", async () => {
        const r = await runCrook(closeArgs(slug));
        if (!r.ok) {
          this.error = r.error;
          return;
        }
        notify(closeToast(slug, r.stderr));
        this.show("list", cx);
        this.refresh(cx);
      }, (m) => { this.error = m; }),
    );
  }

  key(e, cx) {
    // While crook runs nothing else may happen. Whether the app still closes the dialog on Esc is unmeasured.
    if (this.busy) {
      if (e.key === "escape" || e.key === "enter") cx.stop_propagation();
      return;
    }
    if (e.key === "escape") {
      if (this.view === "list") this.dismiss();
      else this.show("list", cx);
      return cx.stop_propagation();
    }
    if (this.view === "close" && e.key === "enter") {
      this.closeFlock(cx);
      return cx.stop_propagation();
    }
    if (this.view === "space") {
      if (e.key === "n" || e.key === "enter") this.show("new", cx, { repos: [this.spaceFolder] });
      else if (e.key === "a") this.show("pick", cx);
      else return;
      return cx.stop_propagation();
    }
    if (this.view === "pick") {
      const rows = this.rows();
      if (rows.length === 0) return;
      const at = this.pickIndex(rows);
      if (e.key === "down" || e.key === "up") {
        const step = e.key === "down" ? 1 : rows.length - 1;
        for (let n = 1; n <= rows.length && at >= 0; n++) {
          const i = (at + n * step) % rows.length;
          if (!this.holdsFolder(rows[i])) { this.pickSel = i; break; }
        }
      } else if (e.key === "enter") {
        if (at >= 0) this.addFolder(rows[at], cx);
      }
      else return;
      cx.stop_propagation();
      return cx.notify();
    }
    if (this.view !== "list") return;
    const rows = this.rows();
    const n = rows.length + 1;
    const at = this.index(rows);
    if (e.key === "down" || e.key === "up") {
      const next = (at + (e.key === "down" ? 1 : n - 1)) % n;
      this.sel = next === 0 ? null : rows[next - 1].slug;
    } else if (e.key === "e") {
      if (at === 0) return;
      this.openProperties(rows[at - 1], cx);
    } else if (e.key === "enter") {
      if (at === 0) this.show("new", cx);
      else this.open(rows[at - 1], cx);
    } else return;
    cx.stop_propagation();
    cx.notify();
  }

  button(id, text, primary, action) {
    const t = theme();
    return h_flex().id(id).h(32).px(14).items_center().rounded(8).border_1()
      .border_color(primary ? t.solid : t.input).bg(primary ? t.solid : t.raised)
      .text_color(primary ? t.solid_foreground : t.foreground).text_size(12.5).font_medium()
      .cursor_pointer().hover((s) => s.opacity(0.88)).on_click(action).child(text);
  }

  title(text) {
    const t = theme();
    return h_flex().items_center()
      .child(div().flex_1().text_size(15).font_semibold().text_color(t.foreground).child(text))
      .child(div().text_size(11).text_color(t.dim).child("Esc"));
  }

  spinner() {
    const t = theme();
    return h_flex().gap(6).items_center().text_size(12).text_color(t.dim)
      .child(div().frames(SPINNER, 90))
      .child(this.busyText);
  }

  renderList() {
    const t = theme();
    const rows = this.rows();
    const at = this.index(rows);
    const loading = this.flocks === undefined && !this.listError;
    const newRow = h_flex().id("crook-new").flex_none().h(36).px(10).items_center().rounded(7).cursor_pointer()
      .text_color(t.foreground)
      .when(at === 0, (el) => el.bg(t.selected))
      .when(at !== 0, (el) => el.hover((s) => s.bg(t.hover)))
      .on_click((_e, cx) => { if (!this.busy) this.show("new", cx); })
      .child("+ New flock…");
    // A row click only selects; Open and Close… are the buttons on the selected row, so one click never fires twice.
    const flockRow = (f, i) => {
      const on = this.sel === f.slug;
      const stands = standsLine(f);
      return h_flex().id(`crook-flock-${i}`).flex_none().h(stands ? 58 : 44).px(10).gap(8).items_center().rounded(7).cursor_pointer()
        .when(on, (el) => el.bg(t.selected))
        .when(!on, (el) => el.hover((s) => s.bg(t.hover)))
        .on_click((_e, cx) => { if (!this.busy) { this.sel = f.slug; cx.notify(); } })
        .child(
          v_flex().flex_1().min_w(0)
            .child(div().truncate().text_color(t.foreground).child(f.slug))
            .child(div().truncate().text_size(11.5).text_color(t.dim).child(f.date || "no date"))
            .when(Boolean(stands), (el) => el.child(div().truncate().text_size(11.5).text_color(t.muted).child(stands))),
        )
        .child(div().flex_none().text_size(11).text_color(f.running ? t.accent : t.dim).child(f.running ? "running" : "paused"))
        .when(on, (el) =>
          el.child(this.button(`crook-open-${i}`, "Open", true, (_e, cx) => this.open(f, cx)))
            .child(this.button(`crook-edit-${i}`, "Edit…", false, (_e, cx) => this.openProperties(f, cx)))
            .child(this.button(`crook-close-${i}`, "Close…", false, (_e, cx) => this.confirmClose(f, cx))),
        );
    };
    return v_flex().size_full().p(18).gap(10)
      .child(this.title("Flocks"))
      .child(
        v_flex().id("crook-list").flex_1().min_h(0).gap(2).overflow_y_scroll()
          .child(newRow)
          .when(loading, (el) => el.child(div().p(10).text_color(t.muted).child("…")))
          .children(rows.map(flockRow))
          .when(Boolean(this.listError), (el) =>
            el.child(
              v_flex().p(10).gap(8).items_start()
                .child(div().text_color(t.blocked).child(this.listError))
                .when(!this.busy, (el) => el.child(this.button("crook-retry", "Retry", false, (_e, cx) => (this.retry ? this.retry(cx) : this.refresh(cx))))),
            ),
          )
          .when(Boolean(this.hcError), (el) => el.child(div().px(10).text_size(11.5).text_color(t.dim).child(`hc: ${this.hcError}`))),
      )
      .when(this.busy, (el) => el.child(this.spinner()))
      .child(
        v_flex().gap(2)
          .child(div().text_size(11).text_color(t.dim).child("↑↓ choose · ↵ open · e edit · esc close"))
          .when(Boolean(this.hint), (el) => el.child(div().text_size(11).text_color(t.dim).child(this.hint))),
      );
  }

  // The text boxes and list controls the New and Properties views share.
  ui() {
    const t = theme();
    const label = (text) => div().flex_none().pt(10).pb(6).text_size(11.5).text_color(t.dim).child(text);
    const frozen = (text, h) =>
      div().flex_none().h(h).px(10).py(8).rounded(9).border_1().border_color(t.input).bg(t.background).text_size(12.8)
        .text_color(t.muted).child(text);
    const area = (state, h) =>
      this.busy
        ? frozen(state.value(), h)
        : Textarea.new(state).flex_none().h(h).px(10).py(8).rounded(9).border_1().border_color(t.input).bg(t.background).text_size(12.8).text_color(t.foreground);
    const field = (state, marked) =>
      Input.new(state).h(32).px(10).rounded(9).border_1().border_color(marked ? t.blocked : t.input).bg(t.background).text_size(12.8).text_color(t.foreground);
    const remove = (id, action) =>
      div().id(id).flex_none().px(6).text_size(12).text_color(t.dim).cursor_pointer()
        .hover((s) => s.text_color(t.blocked)).on_click(action).child("Remove");
    const linkRow = (l, i) =>
      h_flex().flex_none().h(30).gap(8).items_center()
        .child(
          v_flex().id(`crook-link-${i}`).flex_1().min_w(0).cursor_pointer().on_click((_e, cx) => this.openLink(l.url, cx))
            .child(div().truncate().text_color(t.accent).child(`${l.label}  ·  ${l.url}`)),
        )
        .when(!this.busy, (el) => el.child(remove(`crook-unlink-${i}`, (_e, cx) => { this.propLinks.splice(i, 1); cx.notify(); })));
    const repoRow = (r, i) =>
      h_flex().flex_none().h(30).gap(8).items_center()
        .child(div().flex_1().min_w(0).truncate().text_color(t.foreground).child(r))
        .when(!this.busy, (el) => el.child(remove(`crook-unrepo-${i}`, (_e, cx) => { this.propRepos.splice(i, 1); cx.notify(); })));
    const none = (text) => div().flex_none().h(24).text_size(11.5).text_color(t.dim).child(text);
    const links = () => [
      ...this.propLinks.map(linkRow),
      ...(this.propLinks.length === 0 ? [none("No links.")] : []),
      ...(this.busy ? [] : [
        h_flex().flex_none().pt(4).gap(8).items_center()
          .child(div().w(150).flex_none().child(field(this.linkLabel, this.marks.label)))
          .child(div().flex_1().min_w(0).child(field(this.linkUrl, this.marks.url)))
          .child(this.button("crook-add-link", "Add", false, (_e, cx) => this.addLink(cx))),
      ]),
    ];
    const repos = () => [
      ...this.propRepos.map(repoRow),
      ...(this.propRepos.length === 0 ? [none("No repositories.")] : []),
      ...(this.busy ? [] : [h_flex().flex_none().pt(4).child(this.button("crook-add-repo", "Add repository…", false, (_e, cx) => this.addRepo(cx)))]),
    ];
    // A collapsed section is one clickable line with a count.
    const fold = (id, text, count, open, toggle) =>
      h_flex().id(id).flex_none().h(30).mt(6).gap(6).items_center().cursor_pointer().text_size(11.5).text_color(t.dim)
        .on_click((_e, cx) => { toggle(); cx.notify(); })
        .child(open ? "▾" : "▸").child(`${text}${count ? ` (${count})` : ""}`);
    return { label, area, links, repos, fold };
  }

  renderNew() {
    const t = theme();
    const slug = checkSlug(this.name);
    const bad = !slug.ok && !slug.empty;
    const { label, area, links, repos, fold } = this.ui();
    return v_flex().size_full().p(18)
      .child(this.title("New flock"))
      .child(
        v_flex().id("crook-new-body").flex_1().min_h(0).overflow_y_scrollbar()
          .child(label("Name"))
          .child(
            this.busy
              ? div().px(10).py(8).rounded(9).border_1().border_color(t.input).bg(t.background).text_size(12.8).text_color(t.muted).child(this.name)
              : Input.new(this.nameInput).h(36).px(10).rounded(9).border_1()
                  .border_color(this.marks.name ? t.blocked : this.nameFocused ? t.accent : t.input).bg(t.background).text_size(12.8).text_color(t.foreground),
          )
          .child(
            div().flex_none().pt(6).text_size(11.5).text_color(bad ? t.blocked : t.dim)
              .child(bad ? slug.message : "Lower-case letters, digits and dashes. Used for the folder, the space and branch names."),
          )
          .child(label("What (optional)"))
          .child(area(this.what, 76))
          .child(label("Why (optional)"))
          .child(area(this.why, 76))
          .child(fold("crook-fold-links", "Links", this.propLinks.length, this.linksOpen, () => { this.linksOpen = !this.linksOpen; }))
          .when(this.linksOpen, (el) => el.children(links()))
          .child(fold("crook-fold-repos", "Repositories", this.propRepos.length, this.reposOpen, () => { this.reposOpen = !this.reposOpen; }))
          .when(this.reposOpen, (el) => el.children(repos())),
      )
      .when(Boolean(this.error), (el) => el.child(div().flex_none().pt(8).text_color(t.blocked).child(this.error)))
      .child(
        h_flex().flex_none().pt(12).gap(8).justify_end().items_center()
          .when(this.busy, (el) => el.child(this.spinner()))
          .when(!this.busy, (el) =>
            el.child(this.button("crook-back", "Back", false, (_e, cx) => this.show("list", cx)))
              .child(
                slug.ok
                  ? this.button("crook-create", "Create", true, (_e, cx) => this.create(cx))
                  : h_flex().h(32).px(14).items_center().rounded(8).border_1().border_color(t.input).bg(t.raised)
                      .text_color(t.dim).text_size(12.5).font_medium().child("Create"),
              ),
          ),
      );
  }

  renderProperties() {
    const t = theme();
    const { label, area, links, repos } = this.ui();
    return v_flex().size_full().p(18)
      .child(this.title(`Properties of ${this.propSlug}`))
      .child(
        v_flex().id("crook-props").flex_1().min_h(0).overflow_y_scrollbar()
          .child(label("What"))
          .child(area(this.what, 76))
          .child(label("Why"))
          .child(area(this.why, 76))
          .child(label("Where it stands"))
          .child(area(this.stands, 110))
          .child(label("Links"))
          .children(links())
          .child(label("Repositories"))
          .children(repos()),
      )
      .when(Boolean(this.error), (el) => el.child(div().flex_none().pt(8).text_color(t.blocked).child(this.error)))
      .child(
        h_flex().flex_none().pt(12).gap(8).justify_end().items_center()
          .when(this.busy, (el) => el.child(this.spinner()))
          .when(!this.busy, (el) =>
            el.child(this.button("crook-props-back", "Back", false, (_e, cx) => this.show("list", cx)))
              .child(this.button("crook-show-window", "Show flock window", false, () => this.showFlockWindow()))
              .child(this.button("crook-save", "Save", true, (_e, cx) => this.saveProperties(cx))),
          ),
      );
  }

  renderSpace() {
    const t = theme();
    return v_flex().size_full().p(18).gap(12)
      .child(this.title("This space"))
      .child(div().text_color(t.muted).child(this.spaceFolder))
      .child(
        v_flex().gap(8).items_start()
          .child(this.button("crook-from-space", "New flock from this space", true, (_e, cx) => this.show("new", cx, { repos: [this.spaceFolder] })))
          .child(this.button("crook-add-folder", "Add this folder to a flock…", false, (_e, cx) => this.show("pick", cx))),
      )
      .child(div().flex_1())
      .child(
        h_flex().gap(8).justify_end().items_center()
          .child(div().flex_1().text_size(11).text_color(t.dim).child("n new · a add · esc flocks"))
          .child(this.button("crook-space-list", "All flocks", false, (_e, cx) => this.show("list", cx))),
      );
  }

  // Advisory: crook stays the authority and still refuses a folder the flock lists.
  holdsFolder(flock) {
    return Boolean(this.spaceFolder) && flock.repos.some((r) => samePath(r, this.spaceFolder));
  }

  // The highlighted row: the keyboard selection if it is pickable, else the first pickable row; -1 when none is.
  pickIndex(rows) {
    if (rows[this.pickSel] && !this.holdsFolder(rows[this.pickSel])) return this.pickSel;
    return rows.findIndex((f) => !this.holdsFolder(f));
  }

  renderPick() {
    const t = theme();
    const rows = this.rows();
    const at = this.pickIndex(rows);
    const row = (f, i) =>
      this.holdsFolder(f)
        ? h_flex().id(`crook-pick-${i}`).flex_none().h(40).px(10).gap(8).items_center().rounded(7)
            .child(div().flex_1().truncate().text_color(t.dim).child(f.slug))
            .child(div().text_size(11).text_color(t.dim).child("already added"))
        : h_flex().id(`crook-pick-${i}`).flex_none().h(40).px(10).items_center().rounded(7).cursor_pointer()
            .when(i === at, (el) => el.bg(t.selected))
            .when(i !== at, (el) => el.hover((s) => s.bg(t.hover)))
            .on_click((_e, cx) => this.addFolder(f, cx))
            .child(div().flex_1().truncate().text_color(t.foreground).child(f.slug));
    return v_flex().size_full().p(18).gap(10)
      .child(this.title("Add this folder to a flock"))
      .child(div().truncate().text_size(11.5).text_color(t.dim).child(this.spaceFolder))
      .child(
        v_flex().id("crook-pick-list").flex_1().min_h(0).gap(2).overflow_y_scroll()
          .when(rows.length === 0, (el) => el.child(div().p(10).text_color(t.muted).child("No active flocks.")))
          .when(rows.length > 0 && at < 0, (el) => el.child(div().p(10).text_color(t.muted).child("Every flock already has this folder.")))
          .children(rows.map(row)),
      )
      .when(Boolean(this.error), (el) => el.child(div().text_color(t.blocked).child(this.error)))
      .child(
        h_flex().gap(8).justify_end().items_center()
          .when(this.busy, (el) => el.child(this.spinner()))
          .when(!this.busy, (el) => el.child(this.button("crook-pick-back", "Back", false, (_e, cx) => this.show("list", cx)))),
      );
  }

  renderClose() {
    const t = theme();
    return v_flex().size_full().p(18).gap(12)
      .child(this.title(`Close flock ${this.target}?`))
      .child(div().text_color(t.muted).child("Ends its coordinator and children, marks it done, and removes clean worktrees. Branches stay."))
      .when(Boolean(this.error), (el) => el.child(div().text_color(t.blocked).child(this.error)))
      .child(div().flex_1())
      .child(
        h_flex().gap(8).justify_end().items_center()
          .when(this.busy, (el) => el.child(this.spinner()))
          .when(!this.busy, (el) =>
            el.child(this.button("crook-cancel", "Cancel", false, (_e, cx) => this.show("list", cx)))
              .child(this.button("crook-confirm", "Close flock", true, (_e, cx) => this.closeFlock(cx))),
          ),
      );
  }

  // The window's controls stop the press so that any other press drags it (herdr-app AGENTS.md, windows).
  renderWindow(cx) {
    const t = theme();
    const at = focused();
    const space = at?.space ?? null;
    if (space !== this.wSpace) {
      this.wSpace = space;
      this.wLoaded = false;
      this.wFlock = null;
      this.wError = "";
      this.wHcError = null;
      this.wSeen = false;
      this.wRead++;
      if (space !== null) this.readWindow(cx);
    }
    const hold = (el) => el.on_mouse_down("left", (_e, cx) => cx.stop_propagation());
    const frame = () => v_flex().w(380).p(12).gap(6).bg(t.popover).text_color(t.foreground).text_size(12.5);
    const f = this.wFlock;
    if (this.wError) return frame().child(div().text_color(t.blocked).child(this.wError));
    if (space === null || !this.wLoaded) return frame().child(div().text_color(t.dim).child("…"));
    if (!f) return frame().child(div().text_color(t.dim).child("This space is not a flock."));
    const lines = (text) => text.split(/\r?\n/).map((l) => div().min_h(16).child(l));
    const stands = briefLines(f.where_it_stands, 3, 280);
    const live = childTerminals(terminals(), f.slug, this.wSeen);
    this.wSeen = live.seen;
    const rows = flockTree(f, live);
    const hc = hcLine(this.wHcError, live);
    const childRow = (c, i) =>
      h_flex().id(`crook-win-child-${i}`).pl(14).gap(8).items_center()
        .child(div().flex_1().min_w(0).truncate().child([c.name, c.model, c.branch].filter(Boolean).join(" · ")))
        .child(div().flex_none().text_color(t[stateColour(c.state)]).child(c.state));
    const treeRow = (r, i) =>
      v_flex().id(`crook-win-repo-${i}`).gap(1)
        .child(
          h_flex().gap(6).items_center()
            .child(div().flex_none().max_w(140).truncate().font_semibold().child(r.name))
            .child(div().flex_1().min_w(0).truncate().text_ellipsis_start().text_color(t.dim).child(r.path))
            .when(!r.listed, (el) => el.child(div().flex_none().text_color(t.dim).child("not listed"))),
        )
        .when(r.children.length === 0, (el) => el.child(div().pl(14).text_color(t.dim).child("no children")))
        .children(r.children.map(childRow));
    const section = (name, body) =>
      v_flex().flex_none().gap(2).child(div().text_size(11).text_color(t.dim).child(name)).child(body);
    const link = (l, i) =>
      hold(v_flex().id(`crook-win-link-${i}`).min_w(0).cursor_pointer().on_click((_e, cx) => this.openLink(l.url, cx)))
        .child(div().truncate().text_color(t.accent).child(`${l.label}  ·  ${l.url}`));
    const empty = !f.what && !f.why && !f.where_it_stands;
    return frame().max_h(560)
      .child(
        h_flex().items_center().gap(8)
          .child(div().flex_1().truncate().text_size(14).font_semibold().child(f.slug))
          .child(
            hold(div().id("crook-win-edit").flex_none().px(6).text_size(12.5).text_color(t.dim).cursor_pointer()
              .hover((s) => s.text_color(t.foreground))
              .on_click(() => openOverlay({ mod: "crook", kind: "dialog", width: 640, height: 700, props: { view: "properties", slug: f.slug } }))).child("Edit…"),
          )
          .child(
            hold(div().id("crook-win-close").flex_none().px(6).text_size(14).text_color(t.dim).cursor_pointer()
              .hover((s) => s.text_color(t.foreground)).on_click(() => closeOverlay(props().overlay))).child("×"),
          ),
      )
      .child(
        v_flex().id("crook-win-body").min_h(0).gap(8).overflow_y_scrollbar()
          .when(Boolean(f.what), (el) => el.child(section("What", v_flex().children(lines(f.what)))))
          .when(Boolean(f.why), (el) => el.child(section("Why", v_flex().children(lines(f.why)))))
          .when(Boolean(f.where_it_stands), (el) => el.child(section("Where it stands", v_flex().children([...stands.lines.map((l) => div().min_h(16).child(l)), ...(stands.more ? [div().text_color(t.dim).child("…")] : [])]))))
          .when(empty, (el) => el.child(div().text_color(t.dim).child("No brief yet. Edit it in the Flocks dialog.")))
          .when(f.links.length > 0, (el) => el.child(section("Links", v_flex().children(f.links.map(link)))))
          .when(Boolean(hc), (el) => el.child(div().text_color(t.blocked).child(hc)))
          .when(rows.length > 0, (el) => el.child(section("Repositories and children", v_flex().gap(4).children(rows.map(treeRow)))))
          .when(rows.length === 0, (el) => el.child(div().text_color(t.dim).child("No repositories or children yet."))),
      )
      .when(Boolean(this.error), (el) => el.child(div().text_color(t.blocked).child(this.error)));
  }

  render(cx) {
    if (this.window) return this.renderWindow(cx);
    const t = theme();
    const body = { new: () => this.renderNew(), close: () => this.renderClose(), properties: () => this.renderProperties(), space: () => this.renderSpace(), pick: () => this.renderPick() }[this.view]?.() ?? this.renderList();
    return v_flex().id("crook-root").track_focus(this.handle).on_key_down((e, cx) => this.key(e, cx))
      .size_full().min_h(0).bg(t.popover).text_color(t.foreground).text_size(13)
      .child(body);
  }
}
