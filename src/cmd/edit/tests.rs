use super::*;
use crate::flock::Flock;
use crate::hc::fake::FakeHc;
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
fn a_subfolder_of_a_repository_is_refused_naming_the_top() {
    let w = world();
    let repo = init_repo(&w.fx.root());
    let sub = repo.join("sub");
    std::fs::create_dir(&sub).expect("mkdir");
    let (got, _) = edit(
        &w,
        &Args {
            add_repos: vec![sub],
            ..base()
        },
        "",
    );
    let text = message(got);
    assert!(text.contains(&repo.display().to_string()), "{text}");
    assert!(load_roster(&w.flock).repos.is_empty());
}

#[test]
fn a_folder_outside_git_is_refused() {
    let w = world();
    let plain = w.fx.root().join("plain");
    std::fs::create_dir(&plain).expect("mkdir");
    let (got, _) = edit(
        &w,
        &Args {
            add_repos: vec![plain],
            ..base()
        },
        "",
    );
    assert!(message(got).contains("not inside a git repository"));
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
