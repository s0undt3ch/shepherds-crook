use super::*;
use crate::flock::Flock;
use crate::hc::SendOutcome;
use crate::hc::fake::{Call, FakeHc};
use crate::testutil::{Buffers, Fixture, init_repo, load_roster, make_flock, start_coordinator};

struct World {
    fx: Fixture,
    hc: FakeHc,
    flock: Flock,
}

fn world() -> World {
    let fx = Fixture::new();
    let flock = make_flock(&fx, "demo");
    World {
        fx,
        hc: FakeHc::new(),
        flock,
    }
}

fn edit(w: &World, args: &Args, stdin: &str) -> (Result<Edited, Error>, Buffers) {
    let mut bufs = Buffers::default();
    let got = run(
        &w.fx.ctx(),
        &w.hc,
        &mut bufs.io(),
        &mut stdin.as_bytes(),
        args,
    );
    (got, bufs)
}

fn base() -> Args<'static> {
    Args {
        slug: "demo",
        ..Args::default()
    }
}

fn link(label: &str, url: &str) -> Link {
    Link {
        label: label.to_string(),
        url: url.to_string(),
    }
}

fn message(got: Result<Edited, Error>) -> String {
    got.err().expect("refused").to_string()
}

#[test]
fn each_flag_round_trips_through_the_roster() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let (got, bufs) = edit(
        &w,
        &Args {
            what: Some("Ship it"),
            why: Some("Customers wait"),
            where_it_stands: Some("Halfway"),
            add_links: vec![link("Docs", "https://a.example")],
            add_repos: vec![repo.clone()],
            ..base()
        },
        "",
    );
    got.expect("edits");
    assert_eq!(
        bufs.out.text(),
        "updated demo: what, why, where it stands, links, repositories\n"
    );
    let roster = load_roster(&w.flock);
    assert_eq!(roster.what.as_deref(), Some("Ship it"));
    assert_eq!(roster.why.as_deref(), Some("Customers wait"));
    assert_eq!(roster.where_it_stands.as_deref(), Some("Halfway"));
    assert_eq!(roster.links, [link("Docs", "https://a.example")]);
    assert_eq!(roster.repos, std::slice::from_ref(&repo));

    let (got, bufs) = edit(
        &w,
        &Args {
            what: Some(""),
            remove_links: vec!["https://a.example".to_string()],
            remove_repos: vec![repo],
            ..base()
        },
        "",
    );
    got.expect("edits");
    assert_eq!(bufs.out.text(), "updated demo: what, links, repositories\n");
    let roster = load_roster(&w.flock);
    assert_eq!(roster.what, None);
    assert!(roster.links.is_empty() && roster.repos.is_empty());
}

#[test]
fn a_dash_reads_stdin_for_one_flag() {
    let w = world();
    let (got, _) = edit(
        &w,
        &Args {
            where_it_stands: Some("-"),
            what: Some("kept"),
            ..base()
        },
        "line one\n\"quoted\" $(x)\n",
    );
    got.expect("edits");
    let roster = load_roster(&w.flock);
    assert_eq!(
        roster.where_it_stands.as_deref(),
        Some("line one\n\"quoted\" $(x)")
    );
    assert_eq!(roster.what.as_deref(), Some("kept"));
}

#[test]
fn two_dashes_are_refused_before_anything_is_written() {
    let w = world();
    let (got, _) = edit(
        &w,
        &Args {
            what: Some("-"),
            why: Some("-"),
            ..base()
        },
        "text",
    );
    assert!(message(got).contains("stdin"));
    assert_eq!(load_roster(&w.flock).what, None);
}

#[test]
fn no_flag_at_all_is_an_error() {
    let w = world();
    let (got, _) = edit(&w, &base(), "");
    assert!(message(got).contains("nothing to change"));
}

#[test]
fn an_edit_that_changes_nothing_says_so() {
    let w = world();
    let args = Args {
        what: Some("Same"),
        ..base()
    };
    edit(&w, &args, "").0.expect("first");
    let (got, bufs) = edit(&w, &args, "");
    assert!(got.expect("second").changed.is_empty());
    assert_eq!(bufs.out.text(), "nothing changed\n");
}

#[test]
fn a_repository_stores_the_same_path_however_it_is_given() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let link_to = w.fx.root().join("link");
    std::os::unix::fs::symlink(&repo, &link_to).expect("symlink");
    w.fx.set_env("HOME", &w.fx.root().display().to_string());
    let ctx = w.fx.ctx();
    let slash = PathBuf::from(format!("{}/", repo.display()));
    for given in [
        repo.clone(),
        slash,
        link_to,
        PathBuf::from("~/repo"),
        PathBuf::from("~/repo/"),
    ] {
        assert_eq!(
            resolve_repo(&ctx, &given).expect("resolves"),
            repo,
            "{given:?}"
        );
    }
}

#[test]
fn a_subfolder_of_a_repository_stores_the_top_and_says_so() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let sub = repo.join("sub");
    std::fs::create_dir(&sub).expect("mkdir");
    let (got, bufs) = edit(
        &w,
        &Args {
            add_repos: vec![sub.clone()],
            ..base()
        },
        "",
    );
    got.expect("stores the top");
    assert_eq!(load_roster(&w.flock).repos, std::slice::from_ref(&repo));
    let out = bufs.out.text();
    assert!(
        out.contains(&format!(
            "stored {} (the top of the repository holding {})",
            repo.display(),
            sub.display()
        )),
        "{out}"
    );
}

#[test]
fn the_top_itself_prints_no_stored_line() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let (got, bufs) = edit(
        &w,
        &Args {
            add_repos: vec![repo],
            ..base()
        },
        "",
    );
    got.expect("adds");
    assert!(!bufs.out.text().contains("stored"), "{}", bufs.out.text());
}

#[test]
fn a_subfolder_of_a_listed_repository_is_a_duplicate() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let sub = repo.join("sub");
    std::fs::create_dir(&sub).expect("mkdir");
    edit(
        &w,
        &Args {
            add_repos: vec![repo],
            ..base()
        },
        "",
    )
    .0
    .expect("adds");
    let (got, _) = edit(
        &w,
        &Args {
            add_repos: vec![sub],
            ..base()
        },
        "",
    );
    assert!(message(got).contains("already"));
    assert_eq!(load_roster(&w.flock).repos.len(), 1);
}

#[test]
fn a_folder_outside_git_is_refused() {
    let w = world();
    let plain = w.fx.root().join("plain");
    std::fs::create_dir(&plain).expect("mkdir");
    let (got, _) = edit(
        &w,
        &Args {
            add_repos: vec![plain.clone()],
            ..base()
        },
        "",
    );
    assert_eq!(
        message(got),
        format!("{} is not inside a git repository", plain.display())
    );
}

#[test]
fn a_duplicate_add_is_worded_for_the_user() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    edit(
        &w,
        &Args {
            add_links: vec![link("Docs", "https://a.example")],
            add_repos: vec![repo.clone()],
            ..base()
        },
        "",
    )
    .0
    .expect("edits");
    let (got, _) = edit(
        &w,
        &Args {
            add_links: vec![link("Again", "https://a.example")],
            ..base()
        },
        "",
    );
    assert_eq!(
        message(got),
        "https://a.example is already a link of flock demo"
    );
    let (got, _) = edit(
        &w,
        &Args {
            add_repos: vec![repo.clone()],
            ..base()
        },
        "",
    );
    assert_eq!(
        message(got),
        format!("{} is already a repository of flock demo", repo.display())
    );
    // Removing and adding the same link in one edit replaces it.
    edit(
        &w,
        &Args {
            remove_links: vec!["https://a.example".to_string()],
            add_links: vec![link("Renamed", "https://a.example")],
            ..base()
        },
        "",
    )
    .0
    .expect("replaces");
    assert_eq!(load_roster(&w.flock).links[0].label, "Renamed");
}

#[test]
fn an_invalid_link_is_refused() {
    let w = world();
    let (got, _) = edit(
        &w,
        &Args {
            add_links: vec![link("Docs", "ftp://a.example")],
            ..base()
        },
        "",
    );
    assert!(message(got).contains("http://"));
}

#[test]
fn a_closed_flock_and_an_unknown_flock_are_refused() {
    let w = world();
    crate::files::roster::mark_all_done(&w.flock.folder).expect("closes");
    let (got, _) = edit(
        &w,
        &Args {
            what: Some("x"),
            ..base()
        },
        "",
    );
    assert!(message(got).contains("closed"));
    let (got, _) = edit(
        &w,
        &Args {
            slug: "nope",
            what: Some("x"),
            ..base()
        },
        "",
    );
    assert!(message(got).contains("no flock named"));
}

#[test]
fn a_children_terminal_is_refused() {
    use crate::hc::{Hc, Parent, RunSpec};
    let w = world();
    let child =
        w.hc.run(&RunSpec {
            name: "demo.auth".to_string(),
            cwd: w.flock.folder.clone(),
            labels: vec![
                (crate::names::LABEL_FLOCK.to_string(), "demo".to_string()),
                (crate::names::LABEL_CHILD.to_string(), "auth".to_string()),
            ],
            parent: Parent::None,
            argv: vec!["claude".into()],
        })
        .expect("run")
        .address;
    w.fx.set_env("HC_TERMINAL_ID", &child);
    let (got, _) = edit(
        &w,
        &Args {
            what: Some("x"),
            ..base()
        },
        "",
    );
    assert!(message(got).contains("children run no crook commands"));
    assert_eq!(load_roster(&w.flock).what, None);
}

#[test]
fn the_coordinator_may_edit_and_is_reported_as_the_caller() {
    let w = world();
    let coordinator = start_coordinator(&w.hc, &w.flock);
    w.fx.set_env("HC_TERMINAL_ID", &coordinator);
    let (got, _) = edit(
        &w,
        &Args {
            what: Some("x"),
            ..base()
        },
        "",
    );
    let edited = got.expect("edits");
    let caller = edited.caller.expect("identified");
    assert_eq!(caller.flock.as_deref(), Some("demo"));
    assert_eq!(caller.child, None);
}

#[test]
fn a_stale_terminal_id_counts_as_an_outside_caller() {
    let w = world();
    w.fx.set_env("HC_TERMINAL_ID", "gone");
    let (got, _) = edit(
        &w,
        &Args {
            what: Some("x"),
            ..base()
        },
        "",
    );
    let edited = got.expect("edits");
    assert!(edited.caller.is_none());
    assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
}

fn sends(hc: &FakeHc) -> Vec<(String, String)> {
    hc.calls()
        .into_iter()
        .filter_map(|c| match c {
            Call::Send { to, text } => Some((to, text)),
            _ => None,
        })
        .collect()
}

fn edit_then_nudge(w: &World, args: &Args) -> Buffers {
    let (got, mut bufs) = edit(w, args, "");
    nudge(&w.hc, &mut bufs.io(), &got.expect("edits"));
    bufs
}

fn what(text: &'static str) -> Args<'static> {
    Args {
        what: Some(text),
        ..base()
    }
}

#[test]
fn an_outside_edit_types_the_line_once_into_the_coordinator() {
    let w = world();
    let coordinator = start_coordinator(&w.hc, &w.flock);
    let bufs = edit_then_nudge(&w, &what("x"));
    assert_eq!(
        sends(&w.hc),
        [(coordinator, "Flock details changed: demo".to_string())]
    );
    assert_eq!(bufs.err.text(), "");
}

#[test]
fn an_edit_from_the_coordinators_own_terminal_sends_nothing() {
    let w = world();
    let coordinator = start_coordinator(&w.hc, &w.flock);
    w.fx.set_env("HC_TERMINAL_ID", &coordinator);
    let bufs = edit_then_nudge(&w, &what("x"));
    assert!(sends(&w.hc).is_empty());
    assert_eq!(bufs.err.text(), "");
}

#[test]
fn a_blocked_coordinator_gets_nothing_and_the_edit_stays() {
    let w = world();
    let coordinator = start_coordinator(&w.hc, &w.flock);
    w.hc.set_status(&coordinator, "blocked", None);
    let bufs = edit_then_nudge(&w, &what("x"));
    assert_eq!(sends(&w.hc).len(), 1, "the send is tried and refused by hc");
    assert_eq!(bufs.err.text(), "");
    assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
}

#[test]
fn a_finished_or_vanished_coordinator_is_silent() {
    for outcome in [SendOutcome::Finished, SendOutcome::NotFound] {
        let w = world();
        start_coordinator(&w.hc, &w.flock);
        w.hc.force_send(outcome);
        let bufs = edit_then_nudge(&w, &what("x"));
        assert_eq!(bufs.err.text(), "");
        assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
    }
}

#[test]
fn no_live_coordinator_means_no_send_and_no_noise() {
    let w = world();
    let bufs = edit_then_nudge(&w, &what("x"));
    assert!(sends(&w.hc).is_empty());
    assert_eq!(bufs.err.text(), "");
    assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
}

#[test]
fn an_edit_that_changes_nothing_sends_nothing() {
    let w = world();
    start_coordinator(&w.hc, &w.flock);
    edit_then_nudge(&w, &what("x"));
    let again = edit_then_nudge(&w, &what("x"));
    assert_eq!(sends(&w.hc).len(), 1, "only the first edit sends");
    assert_eq!(again.err.text(), "");
}

#[test]
fn a_stale_terminal_id_still_gets_the_line_sent() {
    let w = world();
    let coordinator = start_coordinator(&w.hc, &w.flock);
    w.fx.set_env("HC_TERMINAL_ID", "gone");
    edit_then_nudge(&w, &what("x"));
    assert_eq!(
        sends(&w.hc),
        [(coordinator, "Flock details changed: demo".to_string())]
    );
}

#[test]
fn a_failed_send_warns_once_and_the_edit_stays() {
    let w = world();
    start_coordinator(&w.hc, &w.flock);
    w.hc.force_send(SendOutcome::Failed("pane is gone".to_string()));
    let bufs = edit_then_nudge(&w, &what("x"));
    let err = bufs.err.text();
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with("warning: "), "{err}");
    assert!(err.contains("pane is gone"), "{err}");
    assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
}

#[test]
fn an_error_from_send_or_the_coordinator_lookup_warns_once() {
    for call in ["send", "ls"] {
        let w = world();
        start_coordinator(&w.hc, &w.flock);
        let (got, mut bufs) = edit(&w, &what("x"), "");
        let edited = got.expect("edits");
        w.hc.fail(call, 1);
        nudge(&w.hc, &mut bufs.io(), &edited);
        let err = bufs.err.text();
        assert_eq!(err.lines().count(), 1, "{call}: {err}");
        assert!(err.starts_with("warning: "), "{call}: {err}");
        assert_eq!(load_roster(&w.flock).what.as_deref(), Some("x"));
    }
}
