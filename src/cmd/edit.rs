//! `crook edit <slug>`: change a flock's brief, links and repositories (ADR 0029).

use std::io::Read;
use std::path::{Path, PathBuf};

use super::{
    Identity, Io, child_terminal_error, find_flock, identify, is_closed, live_coordinator,
};
use crate::files::roster::{self, BriefEdit, Link, Roster, validate_link};
use crate::git;
use crate::hc::{Hc, SendOutcome};
use crate::{Ctx, Error};

#[derive(Default)]
pub struct Args<'a> {
    pub slug: &'a str,
    pub what: Option<&'a str>,
    pub why: Option<&'a str>,
    pub where_it_stands: Option<&'a str>,
    pub add_links: Vec<Link>,
    pub remove_links: Vec<String>,
    pub add_repos: Vec<PathBuf>,
    pub remove_repos: Vec<PathBuf>,
}

/// What an edit did, for the nudge that follows it (F2.2).
pub struct Edited {
    pub slug: String,
    pub changed: Vec<&'static str>,
    pub caller: Option<Identity>,
}

/// `-` as a flag value means "read stdin".
const STDIN: &str = "-";

pub fn run(
    ctx: &Ctx,
    hc: &dyn Hc,
    io: &mut Io,
    stdin: &mut dyn Read,
    args: &Args,
) -> Result<Edited, Error> {
    let texts = [args.what, args.why, args.where_it_stands];
    let nothing = texts.iter().all(Option::is_none)
        && args.add_links.is_empty()
        && args.remove_links.is_empty()
        && args.add_repos.is_empty()
        && args.remove_repos.is_empty();
    if nothing {
        return Err(Error::Flock(
            "crook edit: nothing to change; pass --what, --why, --where-it-stands, --add-link, --remove-link, --add-repo or --remove-repo".to_string(),
        ));
    }
    if texts.iter().filter(|t| **t == Some(STDIN)).count() > 1 {
        return Err(Error::Flock(
            "crook edit: stdin can fill only one of --what, --why and --where-it-stands"
                .to_string(),
        ));
    }
    let slug = args.slug;
    // A terminal hc no longer knows is an outside caller; a child's is refused, as for every command (Q30).
    let caller = match identify(ctx, hc) {
        Ok(caller) => caller,
        Err(Error::Flock(_)) => None,
        Err(e) => return Err(e),
    };
    if caller.as_ref().is_some_and(|c| c.child.is_some()) {
        return Err(child_terminal_error());
    }
    let flock = find_flock(ctx, slug)?;
    if is_closed(&roster::load(&flock.folder)?) {
        return Err(Error::Flock(format!(
            "flock {slug:?} is closed; a closed flock cannot be edited"
        )));
    }

    let mut edit = BriefEdit {
        what: text_edit(texts[0], stdin)?,
        why: text_edit(texts[1], stdin)?,
        where_it_stands: text_edit(texts[2], stdin)?,
        remove_links: args.remove_links.clone(),
        ..BriefEdit::default()
    };
    for link in &args.add_links {
        validate_link(link)?;
    }
    edit.add_links.clone_from(&args.add_links);
    let mut notes = Vec::new();
    for path in &args.add_repos {
        let (top, note) = resolve_repo_noted(ctx, path)?;
        edit.add_repos.push(top);
        notes.extend(note);
    }
    for path in &args.remove_repos {
        edit.remove_repos.push(resolve_existing_repo(ctx, path));
    }

    let before = roster::load(&flock.folder)?;
    refuse_duplicates(slug, &before.links, &before.repos, &edit)?;
    let changed = if roster::edit_brief(&flock.folder, &edit)? {
        changed_parts(&before, &roster::load(&flock.folder)?)
    } else {
        Vec::new()
    };
    if changed.is_empty() {
        io.say("nothing changed");
    } else {
        io.say(format!("updated {slug}: {}", changed.join(", ")));
    }
    for note in notes {
        io.say(note);
    }
    Ok(Edited {
        slug: slug.to_string(),
        changed,
        caller,
    })
}

/// Tells the flock's live coordinator its flock changed, unless it made the change itself. A failure only
/// warns: the edit is already on disk, and the next session start makes up a missed line.
pub fn nudge(hc: &dyn Hc, io: &mut Io, edited: &Edited) {
    if edited.changed.is_empty()
        || edited
            .caller
            .as_ref()
            .is_some_and(|c| is_coordinator(c, &edited.slug))
    {
        return;
    }
    // No preflight: it would start a stopped core just to type a line, and a core that is down is a warning.
    let sent = live_coordinator(hc, &edited.slug).and_then(|found| match found {
        Some(t) => hc.send(
            &t.address,
            &format!("Flock details changed: {}", edited.slug),
        ),
        None => Ok(SendOutcome::Sent),
    });
    match sent {
        Ok(SendOutcome::Failed(why)) => io.warn(format!(
            "{} was edited, but its coordinator was not told: {why}",
            edited.slug
        )),
        Err(e) => io.warn(format!(
            "{} was edited, but its coordinator was not told: {e}",
            edited.slug
        )),
        Ok(_) => {}
    }
}

fn is_coordinator(caller: &Identity, slug: &str) -> bool {
    caller.flock.as_deref() == Some(slug) && caller.child.is_none()
}

/// `None` leaves the field alone; empty text clears it.
fn text_edit(value: Option<&str>, stdin: &mut dyn Read) -> Result<Option<Option<String>>, Error> {
    let Some(value) = value else {
        return Ok(None);
    };
    let text = if value == STDIN {
        let mut text = String::new();
        stdin
            .read_to_string(&mut text)
            .map_err(|source| Error::Io {
                program: "stdin".to_string(),
                source,
            })?;
        let trimmed = text
            .strip_suffix("\r\n")
            .or_else(|| text.strip_suffix('\n'))
            .unwrap_or(&text);
        trimmed.to_string()
    } else {
        value.to_string()
    };
    Ok(Some((!text.trim().is_empty()).then_some(text)))
}

/// A removal and an addition of the same entry in one edit is a replacement, so only what stays counts.
pub fn refuse_duplicates(
    slug: &str,
    links: &[Link],
    repos: &[PathBuf],
    edit: &BriefEdit,
) -> Result<(), Error> {
    let mut urls: Vec<&str> = links
        .iter()
        .map(|l| l.url.as_str())
        .filter(|u| !edit.remove_links.iter().any(|r| r == u))
        .collect();
    for link in &edit.add_links {
        if urls.contains(&link.url.as_str()) {
            return Err(Error::Flock(format!(
                "{} is already a link of flock {slug}",
                link.url
            )));
        }
        urls.push(&link.url);
    }
    let mut repos: Vec<&Path> = repos
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| !edit.remove_repos.iter().any(|r| r == p))
        .collect();
    for repo in &edit.add_repos {
        if repos.contains(&repo.as_path()) {
            return Err(Error::Flock(format!(
                "{} is already a repository of flock {slug}",
                repo.display()
            )));
        }
        repos.push(repo);
    }
    Ok(())
}

fn changed_parts(before: &Roster, after: &Roster) -> Vec<&'static str> {
    [
        ("what", before.what != after.what),
        ("why", before.why != after.why),
        (
            "where it stands",
            before.where_it_stands != after.where_it_stands,
        ),
        ("links", before.links != after.links),
        ("repositories", before.repos != after.repos),
    ]
    .into_iter()
    .filter_map(|(name, differs)| differs.then_some(name))
    .collect()
}

fn expand_home(ctx: &Ctx, path: &Path) -> Result<PathBuf, Error> {
    let Ok(rest) = path.strip_prefix("~") else {
        return Ok(path.to_path_buf());
    };
    let home = (ctx.env)("HOME").filter(|h| !h.is_empty()).ok_or_else(|| {
        Error::Env(format!(
            "cannot expand ~ in {}: $HOME is not set",
            path.display()
        ))
    })?;
    Ok(PathBuf::from(home).join(rest))
}

fn canonical(path: &Path) -> Result<PathBuf, Error> {
    path.canonicalize().map_err(|source| Error::File {
        path: path.to_path_buf(),
        source,
    })
}

/// The canonical working-tree top of the repository holding `path`, which may be the top or a folder inside it
/// (R17, changed from ADR 0029's refusal after the final review). A folder outside git is refused.
pub fn resolve_repo(ctx: &Ctx, path: &Path) -> Result<PathBuf, Error> {
    resolve_repo_noted(ctx, path).map(|(top, _)| top)
}

/// As `resolve_repo`, plus the line to tell the maintainer when the stored top is not the folder they gave.
pub fn resolve_repo_noted(ctx: &Ctx, path: &Path) -> Result<(PathBuf, Option<String>), Error> {
    let given = expand_home(ctx, path)?;
    let top = git::toplevel(ctx.runner, &given).map_err(|e| match e {
        Error::Git { message, .. } => Error::Flock(if message.contains("not a git repository") {
            format!("{} is not inside a git repository", given.display())
        } else {
            format!(
                "{} is not inside a git repository: {message}",
                given.display()
            )
        }),
        other => other,
    })?;
    let top = canonical(&top)?;
    let note = (canonical(&given)? != top).then(|| {
        format!(
            "stored {} (the top of the repository holding {})",
            top.display(),
            path.display()
        )
    });
    Ok((top, note))
}

/// A repository to remove may be gone, so a path that does not resolve is matched as given.
fn resolve_existing_repo(ctx: &Ctx, path: &Path) -> PathBuf {
    resolve_repo(ctx, path)
        .or_else(|_| expand_home(ctx, path).and_then(|p| canonical(&p)))
        .or_else(|_| expand_home(ctx, path))
        .unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests;
