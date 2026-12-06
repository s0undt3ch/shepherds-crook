//! Nested repositories under a worktree (ADR 0034). git does not look inside an ignored folder, so a
//! clone with unpushed work under an ignored `vendor/` would be deleted with the worktree. This
//! walk finds them.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::guarded::Guarded;
use super::one_line;
use crate::Error;

/// How many repositories a warning names before it counts the rest.
const NAMED: usize = 3;

/// What the walk found: repositories, and places it could not read.
struct Found {
    repos: Vec<PathBuf>,
    unreadable: Vec<(PathBuf, String)>,
}

/// A reason for one repository, or for one directory that could not be read, with its path relative to
/// the worktree.
struct Reason {
    rel: PathBuf,
    text: String,
}

/// The reasons the worktree's nested repositories keep it: at most three, sorted by relative path, then
/// one more that counts the rest.
pub fn reasons(git: &Guarded, wt: &Path) -> Result<Vec<String>, Error> {
    let submodules = submodules(git, wt)?;
    let mut found = Found {
        repos: Vec::new(),
        unreadable: Vec::new(),
    };
    walk(wt, Path::new(""), &submodules, &mut found);

    let mut all: Vec<Reason> = found
        .unreadable
        .into_iter()
        .map(|(rel, why)| could_not(rel, &why))
        .collect();
    for rel in found.repos {
        if let Some(text) = check(git, &wt.join(&rel), &rel) {
            all.push(text);
        }
    }
    all.sort_by(|a, b| {
        a.rel
            .as_os_str()
            .as_bytes()
            .cmp(b.rel.as_os_str().as_bytes())
    });

    let mut out: Vec<String> = all.iter().take(NAMED).map(|r| r.text.clone()).collect();
    if let Some(more) = all.len().checked_sub(NAMED).filter(|n| *n > 0) {
        out.push(format!("and {more} more nested repositories"));
    }
    Ok(out)
}

fn could_not(rel: PathBuf, why: &str) -> Reason {
    let text = format!(
        "nested repository {} could not be checked: {}",
        shown(&rel),
        one_line(why.lines().next().unwrap_or_default())
    );
    Reason { rel, text }
}

fn shown(rel: &Path) -> String {
    one_line(&rel.to_string_lossy())
}

/// The paths the index records as submodules (mode 160000), which git itself checks.
fn submodules(git: &Guarded, wt: &Path) -> Result<BTreeSet<PathBuf>, Error> {
    let listing = git.ok(wt, &["ls-files", "-s", "-z"])?;
    Ok(listing
        .split('\0')
        .filter_map(|rec| rec.strip_prefix("160000 "))
        .filter_map(|rec| rec.split_once('\t'))
        .map(|(_, path)| PathBuf::from(path))
        .collect())
}

/// Walks `wt/rel` in order of the entries' names. A directory that holds an entry named `.git`, of any
/// type, is a repository and is not entered; the worktree's own `.git` is skipped. Symlinks are not
/// followed.
fn walk(wt: &Path, rel: &Path, submodules: &BTreeSet<PathBuf>, found: &mut Found) {
    let dir = wt.join(rel);
    let listing = std::fs::read_dir(&dir).and_then(|entries| {
        entries
            .map(|e| e.and_then(|e| Ok((e.file_name(), e.file_type()?.is_dir()))))
            .collect::<Result<Vec<(OsString, bool)>, _>>()
    });
    let mut names = match listing {
        Ok(names) => names,
        Err(e) => {
            found.unreadable.push((rel.to_path_buf(), e.to_string()));
            return;
        }
    };
    names.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));

    let is_root = rel.as_os_str().is_empty();
    if !is_root && names.iter().any(|(n, _)| n == ".git") {
        found.repos.push(rel.to_path_buf());
        return;
    }
    for (name, is_dir) in names {
        let child = rel.join(&name);
        if is_dir && name != ".git" && !submodules.contains(&child) {
            walk(wt, &child, submodules, found);
        }
    }
}

/// One reason for the repository at `path`, in this order: it could not be checked, it has changes or a
/// stash, it has commits on no remote branch. `None` when it holds nothing to lose.
fn check(wt_git: &Guarded, path: &Path, rel: &Path) -> Option<Reason> {
    match tests(wt_git, path) {
        Err(why) => Some(could_not(rel.to_path_buf(), &why.to_string())),
        Ok((changes, commits)) => {
            let what = if changes {
                "has uncommitted changes or a stash"
            } else if commits {
                "has commits on no remote branch"
            } else {
                return None;
            };
            Some(Reason {
                rel: rel.to_path_buf(),
                text: format!("nested repository {} {what}", shown(rel)),
            })
        }
    }
}

/// `(changes or stash, commits on no remote)`; an error says why the repository could not be checked.
fn tests(wt_git: &Guarded, path: &Path) -> Result<(bool, bool), Error> {
    // The nested repository has its own object format, so it gets its own guard.
    let git = Guarded::new(wt_git.runner(), path)?;
    let top = git.ok(path, &["rev-parse", "--show-toplevel"])?;
    path.canonicalize()
        .ok()
        .filter(|real| real == Path::new(&top))
        .ok_or_else(|| {
            super::git_error(
                &["rev-parse", "--show-toplevel"],
                format!("its top level is {top}, not the repository itself"),
            )
        })?;
    let status = git.ok(
        path,
        &[
            "-c",
            "status.showUntrackedFiles=all",
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )?;
    let stash = git.ok(path, &["stash", "list"])?;
    let branches = git.ok(
        path,
        &["rev-list", "--branches", "--not", "--remotes", "-n1"],
    )?;
    let head_commits = if git.yes_no(path, &["rev-parse", "--verify", "-q", "HEAD"])? {
        git.ok(path, &["rev-list", "HEAD", "--not", "--remotes", "-n1"])?
    } else {
        String::new()
    };
    Ok((
        !status.is_empty() || !stash.is_empty(),
        !branches.is_empty() || !head_commits.is_empty(),
    ))
}
