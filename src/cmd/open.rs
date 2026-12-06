//! `crook open <slug>`: start the flock's coordinator terminal (ADR 0015, 0018, 0020, 0021; Q7, Q8).

use super::{
    Io, Setup, coordinator_terminal, end_terminal, find_flock, is_closed, live_named,
    outcome_unknown,
};
use crate::files::roster;
use crate::hc::Hc;
use crate::hc::preflight;
use crate::launch::{self, Session};
use crate::{Ctx, Error, herdr_app, paths};
use std::path::Path;

pub fn run(ctx: &Ctx, hc: &dyn Hc, io: &mut Io, slug: &str) -> Result<(), Error> {
    let flock = find_flock(ctx, slug)?;
    let roster = roster::load(&flock.folder)?;
    if is_closed(&roster) {
        return Err(Error::Flock(format!(
            "flock {slug:?} is closed; a closed flock is not reopened (start a new one with `crook new`)"
        )));
    }
    let setup = Setup::load(ctx)?;
    let crook = paths::crook_call_path(ctx.env, setup.crook_bin.as_deref())?;
    let plugin_target = setup.plugin_dir.canonicalize().ok();
    preflight::run(hc, &(ctx.vars)())?;
    let notes = flock.notes_folder(&setup.config);
    migrate_plan(io, &notes);

    let mut found = coordinator_terminal(hc, slug)?;
    if let Some(shell) = found.take_if(|t| t.is_shell()) {
        // The core restored the terminal as a bare shell: it holds the name, and is no coordinator (D52).
        io.warn(format!(
            "terminal {} is named {slug} but runs a shell, not the coordinator; replacing it",
            shell.address
        ));
        end_terminal(hc, &shell.address)?;
    }
    if let Some(live) = found {
        // Never a second coordinator (Q7). A live one has started, whatever the roster says (D50).
        if !roster.coordinator.started {
            roster::set_coordinator_started(&flock.folder, true)?;
        }
        let renamed = rename(ctx, io, slug);
        io.say(format!(
            "flock {slug} is already open (terminal {}){}",
            live.address,
            if renamed {
                "; renamed its space and tab"
            } else {
                ""
            }
        ));
        return Ok(());
    }

    let sid = roster.coordinator.session_id.as_str();
    // `--session-id` until a launch has succeeded, `--resume` after (Q8).
    let session = if roster.coordinator.started {
        Session::Resume(sid)
    } else {
        Session::New(sid)
    };
    let spec = launch::coordinator(&launch::Coordinator {
        common: setup.common(&flock.folder, &notes),
        slug,
        cwd: &roster.coordinator.folder,
        session,
        model: setup.config.coordinator_model.as_deref(),
        what: roster.what.as_deref(),
        why: roster.why.as_deref(),
        crook: &crook,
        plugin_target: plugin_target.as_deref(),
    });
    let address = match hc.run(&spec) {
        Ok(terminal) => terminal.address,
        // A timeout is not a refusal: a live terminal under this name means it started.
        Err(e) if outcome_unknown(&e) => match live_named(hc, slug) {
            Ok(Some(live)) => {
                io.warn(format!(
                    "hc did not answer the launch in time, but the coordinator is live (terminal {})",
                    live.address
                ));
                live.address
            }
            _ => return Err(e),
        },
        Err(e) => return Err(e),
    };
    roster::set_coordinator_started(&flock.folder, true)?;
    rename(ctx, io, slug);
    io.say(format!("opened flock {slug} (terminal {address})"));
    Ok(())
}

/// ADR 0032: a flock's old `README.md` becomes `FLOCK.md`; crook never overwrites or deletes in the notes folder.
/// Only a regular file, or a symlink to one, moves. A directory or a dangling or folder-pointing link is skipped
/// with a warning, because the coordinator would find no plan file where it expects one. Any existing `FLOCK.md`
/// entry, even a dangling link, counts as present. The move is `hard_link` then `remove_file`,
/// not `rename`: `rename` replaces an existing target silently on Unix, and `hard_link` fails with `AlreadyExists`
/// instead, so a `FLOCK.md` made in between survives. It works the same on Linux and macOS; a filesystem without
/// hard links fails the link, which warns and leaves `README.md` in place.
fn migrate_plan(io: &mut Io, notes: &Path) {
    let old = notes.join("README.md");
    let new = notes.join("FLOCK.md");
    let Ok(kind) = old.symlink_metadata() else {
        return;
    };
    let both = |io: &mut Io| {
        io.warn(format!(
            "both {} and {} exist; {} is the plan, and the old {} is ignored and may be deleted",
            old.display(),
            new.display(),
            new.display(),
            old.display()
        ));
    };
    if !old.is_file() {
        let what = if kind.is_dir() {
            "a folder"
        } else {
            "not a file, or a link to nothing or to a folder"
        };
        io.warn(format!(
            "{} is {what}, so it was not renamed to {}; move it by hand if it holds the plan",
            old.display(),
            new.display()
        ));
        return;
    }
    match std::fs::hard_link(&old, &new) {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(&old) {
                io.warn(format!(
                    "{} is now also {}, but the old name could not be removed: {e}; {} is the plan and the old {} may be deleted",
                    old.display(),
                    new.display(),
                    new.display(),
                    old.display()
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => both(io),
        Err(e) => io.warn(format!(
            "could not rename {} to {}: {e}; the coordinator will create {}, and the old file stays for you to move",
            old.display(),
            new.display(),
            new.display()
        )),
    }
}

/// Whether the space and tab were renamed; a warning says why not.
fn rename(ctx: &Ctx, io: &mut Io, slug: &str) -> bool {
    match herdr_app::rename_coordinator(ctx.runner, slug) {
        Some(warning) => {
            io.warn(warning);
            false
        }
        None => true,
    }
}

#[cfg(test)]
mod tests;
