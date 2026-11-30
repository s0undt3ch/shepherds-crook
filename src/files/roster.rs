//! `roster.json` (ADR 0024, 0017, 0025; Q8, Q9, Q11). The roster changes only through the operations
//! here, each holding the flock's lock for its whole read-modify-write cycle.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::atomic::{with_flock_lock, write_json_atomic};
use crate::{Error, names};

#[cfg(test)]
mod tests;

pub const FILE: &str = "roster.json";
/// Version 1 has no brief, links or repositories; this crook reads both and writes only 2 (ADR 0029).
pub const VERSION: u32 = 2;
const OLDEST_VERSION: u32 = 1;
const BRIEF_KEYS: [&str; 5] = ["what", "why", "where_it_stands", "links", "repos"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Active,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coordinator {
    pub session_id: String,
    pub folder: PathBuf,
    pub state: State,
    /// False until the coordinator's first launch has succeeded (Q8).
    pub started: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Child {
    pub name: String,
    pub role: String,
    /// The model the child was started on, never empty (Q9).
    pub model: String,
    pub session_id: String,
    pub folder: PathBuf,
    pub repo: Option<PathBuf>,
    pub branch: Option<String>,
    /// Relative to the flock folder, under `briefs/` (Q12).
    pub brief: String,
    pub state: State,
    /// False until a launch has succeeded or the terminal was seen live (D50). `spawn` writes the
    /// entry before `hc run`, so a crash between the two leaves a child that was never started and
    /// must be launched with `--session-id`, not `--resume`.
    pub started: bool,
}

/// A reference the maintainer keeps with a flock (ADR 0029).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// The one rule for a link, shared by the roster check and by commands that validate before creating
/// anything: a label that is not blank, an `http://` or `https://` URL, and no control character in either, since
/// the SessionStart hook prints both on a `crook:` line.
pub fn validate_link(link: &Link) -> Result<(), Error> {
    if blank(&link.label) {
        return Err(Error::Flock("a link needs a label".to_string()));
    }
    if link.label.chars().any(char::is_control) || link.url.chars().any(char::is_control) {
        return Err(Error::Flock(format!(
            "link {:?}: the label and the URL cannot hold a newline or another control character",
            link.label
        )));
    }
    if !(link.url.starts_with("http://") || link.url.starts_with("https://")) {
        return Err(Error::Flock(format!(
            "link {:?}: the URL {:?} must start with http:// or https://",
            link.label, link.url
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roster {
    pub version: u32,
    pub flock: String,
    pub coordinator: Coordinator,
    pub children: Vec<Child>,
    #[serde(default)]
    pub what: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    #[serde(default)]
    pub where_it_stands: Option<String>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub repos: Vec<PathBuf>,
}

impl Roster {
    /// A new roster for a flock: no children, the coordinator active and not yet started.
    pub fn new(flock: &str, coordinator_session_id: &str, coordinator_folder: &Path) -> Roster {
        Roster {
            version: VERSION,
            flock: flock.to_string(),
            coordinator: Coordinator {
                session_id: coordinator_session_id.to_string(),
                folder: coordinator_folder.to_path_buf(),
                state: State::Active,
                started: false,
            },
            children: Vec::new(),
            what: None,
            why: None,
            where_it_stands: None,
            links: Vec::new(),
            repos: Vec::new(),
        }
    }
}

pub fn path(folder: &Path) -> PathBuf {
    folder.join(FILE)
}

fn err(folder: &Path, message: impl Into<String>) -> Error {
    Error::Roster {
        path: path(folder),
        message: message.into(),
    }
}

fn blank(s: &str) -> bool {
    s.trim().is_empty()
}

/// `briefs/<one segment>`, the segment neither `.` nor `..` (Q12). The schema says the same.
fn brief_ok(brief: &str) -> bool {
    brief
        .strip_prefix("briefs/")
        .is_some_and(|seg| !seg.is_empty() && !seg.contains('/') && seg != "." && seg != "..")
}

/// Empty brief text is stored as null. Runs on load and before every write, so a reader never sees
/// `Some("")`.
fn normalise(roster: &mut Roster) {
    for text in [
        &mut roster.what,
        &mut roster.why,
        &mut roster.where_it_stands,
    ] {
        if text.as_deref().is_some_and(blank) {
            *text = None;
        }
    }
}

/// Everything `schema/roster.schema.json` demands beyond the shape serde already enforces. Runs on
/// load and before every write. The loader tolerates blank `what`, `why` and `where_it_stands`, which the
/// schema's `pattern: \S` refuses, by normalising them to null first; crook never writes them.
fn check(folder: &Path, roster: &Roster) -> Result<(), Error> {
    let bad = |what: String| Err(err(folder, what));
    if roster.version != VERSION {
        return bad(format!("unsupported roster version {}", roster.version));
    }
    names::validate_slug(&roster.flock)?;
    if blank(&roster.coordinator.session_id) {
        return bad("the coordinator has an empty session_id".to_string());
    }
    if blank(&roster.coordinator.folder.to_string_lossy()) {
        return bad("the coordinator has an empty folder".to_string());
    }
    for child in &roster.children {
        names::validate_child(&child.name)?;
        let name = &child.name;
        for (field, value) in [
            ("role", child.role.as_str()),
            ("model", child.model.as_str()),
            ("session_id", child.session_id.as_str()),
            ("folder", &child.folder.to_string_lossy()),
        ] {
            if blank(value) {
                return bad(format!("child {name:?} has an empty {field}"));
            }
        }
        if !brief_ok(&child.brief) {
            return bad(format!(
                "child {name:?}: brief {:?} must be briefs/<file>, with no further folders or `..`",
                child.brief
            ));
        }
    }
    for (i, link) in roster.links.iter().enumerate() {
        validate_link(link).map_err(|e| err(folder, e.to_string()))?;
        if roster.links[..i].iter().any(|l| l.url == link.url) {
            return bad(format!("the link URL {:?} appears twice", link.url));
        }
    }
    for (i, repo) in roster.repos.iter().enumerate() {
        if !repo.is_absolute() {
            return bad(format!(
                "repository {} is not an absolute path",
                repo.display()
            ));
        }
        if roster.repos[..i].contains(repo) {
            return bad(format!("repository {} appears twice", repo.display()));
        }
    }
    Ok(())
}

/// Reads and checks `<folder>/roster.json`. Takes no lock: the atomic rename keeps a reader safe.
pub fn load(folder: &Path) -> Result<Roster, Error> {
    let file = path(folder);
    let text = std::fs::read_to_string(&file).map_err(|source| Error::File {
        path: file.clone(),
        source,
    })?;
    let mut value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| err(folder, e.to_string()))?;
    // JSON Schema counts `1.0` as the integer 1, so the loader does too.
    let version = value.get("version").and_then(|v| {
        v.as_u64().or_else(|| {
            v.as_f64()
                .filter(|f| f.fract() == 0.0 && *f >= 0.0)
                .map(|f| f as u64)
        })
    });
    match version {
        Some(v) if v == u64::from(OLDEST_VERSION) || v == u64::from(VERSION) => {
            if v == u64::from(OLDEST_VERSION)
                && let Some(key) = BRIEF_KEYS.iter().find(|k| value.get(**k).is_some())
            {
                return Err(err(
                    folder,
                    format!("`{key}` needs roster version {VERSION}, this file is version 1"),
                ));
            }
        }
        Some(v) => {
            return Err(err(
                folder,
                format!(
                    "unsupported roster version {v}, this crook reads versions {OLDEST_VERSION} and {VERSION}"
                ),
            ));
        }
        None => return Err(err(folder, "missing or malformed `version`")),
    }
    value["version"] = serde_json::json!(VERSION);
    let mut roster: Roster =
        serde_json::from_value(value).map_err(|e| err(folder, e.to_string()))?;
    normalise(&mut roster);
    check(folder, &roster)?;
    Ok(roster)
}

/// Writes a new roster. Refuses to replace one.
pub fn create(folder: &Path, roster: &Roster) -> Result<(), Error> {
    with_flock_lock(folder, || {
        if path(folder).exists() {
            return Err(err(folder, "the roster already exists"));
        }
        let mut roster = roster.clone();
        normalise(&mut roster);
        check(folder, &roster)?;
        write_json_atomic(&path(folder), &roster)
    })
}

fn modify<R>(folder: &Path, f: impl FnOnce(&mut Roster) -> Result<R, Error>) -> Result<R, Error> {
    with_flock_lock(folder, || {
        let mut roster = load(folder)?;
        let out = f(&mut roster)?;
        normalise(&mut roster);
        check(folder, &roster)?;
        write_json_atomic(&path(folder), &roster)?;
        Ok(out)
    })
}

/// What `edit_brief` changes. A `None` text leaves the field alone, `Some(None)` clears it. Removals
/// run before additions, so a link can be replaced in one edit.
#[derive(Debug, Default, Clone)]
pub struct BriefEdit {
    pub what: Option<Option<String>>,
    pub why: Option<Option<String>>,
    pub where_it_stands: Option<Option<String>>,
    pub add_links: Vec<Link>,
    /// By URL.
    pub remove_links: Vec<String>,
    pub add_repos: Vec<PathBuf>,
    pub remove_repos: Vec<PathBuf>,
}

/// Applies a brief edit under the flock's lock. True when the roster changed; an edit that changes
/// nothing writes nothing, so a version 1 file stays version 1.
pub fn edit_brief(folder: &Path, edit: &BriefEdit) -> Result<bool, Error> {
    with_flock_lock(folder, || {
        let before = load(folder)?;
        let mut roster = before.clone();
        for (slot, new) in [
            (&mut roster.what, &edit.what),
            (&mut roster.why, &edit.why),
            (&mut roster.where_it_stands, &edit.where_it_stands),
        ] {
            if let Some(text) = new {
                slot.clone_from(text);
            }
        }
        for url in &edit.remove_links {
            let at = roster
                .links
                .iter()
                .position(|l| &l.url == url)
                .ok_or_else(|| err(folder, format!("no link with the URL {url:?}")))?;
            roster.links.remove(at);
        }
        for repo in &edit.remove_repos {
            let at = roster
                .repos
                .iter()
                .position(|r| r == repo)
                .ok_or_else(|| err(folder, format!("no repository {}", repo.display())))?;
            roster.repos.remove(at);
        }
        roster.links.extend(edit.add_links.iter().cloned());
        roster.repos.extend(edit.add_repos.iter().cloned());
        normalise(&mut roster);
        check(folder, &roster)?;
        if roster == before {
            return Ok(false);
        }
        write_json_atomic(&path(folder), &roster)?;
        Ok(true)
    })
}

fn child_mut<'a>(
    folder: &Path,
    roster: &'a mut Roster,
    name: &str,
) -> Result<&'a mut Child, Error> {
    roster
        .children
        .iter_mut()
        .find(|c| c.name == name)
        .ok_or_else(|| err(folder, format!("no child named {name:?}")))
}

/// Adds a child. A name already in the roster is an error.
pub fn add_child(folder: &Path, child: Child) -> Result<(), Error> {
    names::validate_child(&child.name)?;
    modify(folder, |roster| {
        if roster.children.iter().any(|c| c.name == child.name) {
            return Err(err(
                folder,
                format!("child {:?} already exists", child.name),
            ));
        }
        roster.children.push(child);
        Ok(())
    })
}

/// Removes a child, freeing its name (Q11).
pub fn remove_child(folder: &Path, name: &str) -> Result<(), Error> {
    modify(folder, |roster| {
        child_mut(folder, roster, name)?;
        roster.children.retain(|c| c.name != name);
        Ok(())
    })
}

pub fn set_child_state(folder: &Path, name: &str, state: State) -> Result<(), Error> {
    modify(folder, |roster| {
        child_mut(folder, roster, name)?.state = state;
        Ok(())
    })
}

pub fn set_child_model(folder: &Path, name: &str, model: &str) -> Result<(), Error> {
    modify(folder, |roster| {
        child_mut(folder, roster, name)?.model = model.to_string();
        Ok(())
    })
}

pub fn set_coordinator_state(folder: &Path, state: State) -> Result<(), Error> {
    modify(folder, |roster| {
        roster.coordinator.state = state;
        Ok(())
    })
}

pub fn set_coordinator_started(folder: &Path, started: bool) -> Result<(), Error> {
    modify(folder, |roster| {
        roster.coordinator.started = started;
        Ok(())
    })
}

/// Marks every child and the coordinator `done` in one cycle, which is what closing a flock is
/// (ADR 0018, 0020). One write, so a crash leaves the flock closed or not, never half.
pub fn mark_all_done(folder: &Path) -> Result<(), Error> {
    modify(folder, |roster| {
        roster.coordinator.state = State::Done;
        for child in &mut roster.children {
            child.state = State::Done;
        }
        Ok(())
    })
}

pub fn set_child_started(folder: &Path, name: &str, started: bool) -> Result<(), Error> {
    modify(folder, |roster| {
        child_mut(folder, roster, name)?.started = started;
        Ok(())
    })
}

/// Follows a session that `/clear` replaced, so a later `--resume` continues the new conversation
/// (D114).
pub fn set_child_session_id(folder: &Path, name: &str, session_id: &str) -> Result<(), Error> {
    modify(folder, |roster| {
        child_mut(folder, roster, name)?.session_id = session_id.to_string();
        Ok(())
    })
}

/// The coordinator's side of [`set_child_session_id`].
pub fn set_coordinator_session_id(folder: &Path, session_id: &str) -> Result<(), Error> {
    modify(folder, |roster| {
        roster.coordinator.session_id = session_id.to_string();
        Ok(())
    })
}
