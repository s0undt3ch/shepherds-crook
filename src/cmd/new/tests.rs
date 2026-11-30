use super::*;
use crate::files::roster::{self, Link, State};
use crate::hc::fake::{Call, FakeHc};
use crate::testutil::{Buffers, FIXED_DATE, Fixture, init_repo};

fn new(
    fx: &Fixture,
    hc: &FakeHc,
    bufs: &mut Buffers,
    slug: &str,
    what: Option<&str>,
) -> Result<(), Error> {
    run_args(
        fx,
        hc,
        bufs,
        &Args {
            slug,
            what,
            ..Args::default()
        },
    )
}

fn run_args(fx: &Fixture, hc: &FakeHc, bufs: &mut Buffers, args: &Args) -> Result<(), Error> {
    run(&fx.ctx(), hc, &mut bufs.io(), args)
}

fn link(label: &str, url: &str) -> Link {
    Link {
        label: label.to_string(),
        url: url.to_string(),
    }
}

fn flock_folders(fx: &Fixture) -> usize {
    std::fs::read_dir(fx.flocks_root()).map_or(0, Iterator::count)
}

fn run_specs(hc: &FakeHc) -> Vec<crate::hc::RunSpec> {
    hc.calls()
        .into_iter()
        .filter_map(|c| match c {
            Call::Run(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn creates_the_folder_and_roster_with_todays_date_and_opens_it() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    let mut bufs = Buffers::default();
    new(&fx, &hc, &mut bufs, "demo", None).expect("creates");

    let folder = fx.flocks_root().join(format!("{FIXED_DATE}-demo"));
    assert!(folder.join("briefs").is_dir() && folder.join("results").is_dir());
    let on_disk = roster::load(&folder).expect("roster");
    assert_eq!(on_disk.flock, "demo");
    assert_eq!(on_disk.coordinator.state, State::Active);
    assert!(on_disk.coordinator.started, "open ran and set it");
    assert_eq!(on_disk.coordinator.folder, folder);
    assert!(on_disk.children.is_empty());
    assert_eq!(
        on_disk.coordinator.session_id,
        "00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(run_specs(&hc).len(), 1, "one coordinator launch");
    assert_eq!(bufs.out.text(), "opened flock demo (terminal t1)\n");
}

#[test]
fn what_and_why_reach_the_roster_and_the_first_prompt() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    let repo = init_repo(&fx.root());
    run_args(
        &fx,
        &hc,
        &mut Buffers::default(),
        &Args {
            slug: "with",
            what: Some("ship the thing"),
            why: Some("it is late"),
            links: vec![link("Spec", "https://example.com/spec")],
            repos: vec![repo.clone()],
        },
    )
    .expect("creates");
    new(&fx, &hc, &mut Buffers::default(), "without", None).expect("creates");
    let specs = run_specs(&hc);
    let with = specs[0].argv.last().expect("prompt");
    let without = specs[1].argv.last().expect("prompt");
    assert!(
        with.ends_with("\n\nWhat: ship the thing\nWhy: it is late"),
        "{with}"
    );
    assert!(!without.contains("What:") && !without.contains("Why:"));
    let folder = fx.flocks_root().join(format!("{FIXED_DATE}-with"));
    let on_disk = roster::load(&folder).expect("roster");
    assert_eq!(on_disk.what.as_deref(), Some("ship the thing"));
    assert_eq!(on_disk.why.as_deref(), Some("it is late"));
    assert_eq!(on_disk.links, [link("Spec", "https://example.com/spec")]);
    assert_eq!(on_disk.repos, [repo]);
    let bare = roster::load(&fx.flocks_root().join(format!("{FIXED_DATE}-without"))).expect("r");
    assert!(bare.what.is_none() && bare.links.is_empty() && bare.repos.is_empty());
}

#[test]
fn a_subfolder_is_stored_as_the_top_of_its_repository() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    let repo = init_repo(&fx.root());
    let sub = repo.join("pkg");
    std::fs::create_dir(&sub).expect("mkdir");
    let mut bufs = Buffers::default();
    run_args(
        &fx,
        &hc,
        &mut bufs,
        &Args {
            slug: "demo",
            repos: vec![sub.clone()],
            ..Args::default()
        },
    )
    .expect("creates");
    let on_disk = roster::load(&fx.flocks_root().join(format!("{FIXED_DATE}-demo"))).expect("r");
    assert_eq!(on_disk.repos, std::slice::from_ref(&repo));
    assert!(
        bufs.out.text().contains(&format!(
            "stored {} (the top of the repository holding {})",
            repo.display(),
            sub.display()
        )),
        "{}",
        bufs.out.text()
    );
}

#[test]
fn a_bad_link_or_repository_leaves_no_flock_folder_and_no_launch() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    let plain = fx.root().join("plain");
    std::fs::create_dir(&plain).expect("mkdir");
    let repo = init_repo(&fx.root());
    let cases = [
        Args {
            links: vec![link("Spec", "ftp://example.com")],
            ..Args::default()
        },
        Args {
            links: vec![link(" ", "https://example.com")],
            ..Args::default()
        },
        Args {
            repos: vec![plain],
            ..Args::default()
        },
        Args {
            links: vec![link("A", "https://a"), link("B", "https://a")],
            ..Args::default()
        },
        Args {
            repos: vec![repo.clone(), repo],
            ..Args::default()
        },
    ];
    for args in cases {
        let args = Args {
            slug: "demo",
            ..args
        };
        run_args(&fx, &hc, &mut Buffers::default(), &args).expect_err("refused");
        assert_eq!(flock_folders(&fx), 0);
    }
    assert!(hc.calls().is_empty());
}

#[test]
fn a_duplicate_is_worded_as_edit_words_it() {
    let fx = Fixture::new();
    let err = run_args(
        &fx,
        &FakeHc::new(),
        &mut Buffers::default(),
        &Args {
            slug: "demo",
            links: vec![link("A", "https://a"), link("B", "https://a")],
            ..Args::default()
        },
    )
    .expect_err("refused");
    assert_eq!(err.to_string(), "https://a is already a link of flock demo");
}

#[test]
fn an_existing_slug_closed_ones_included_is_refused_before_anything_is_written() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    new(&fx, &hc, &mut Buffers::default(), "demo", None).expect("creates");
    let folder = fx.flocks_root().join(format!("{FIXED_DATE}-demo"));
    roster::mark_all_done(&folder).expect("close");
    let before = std::fs::read_to_string(folder.join("roster.json")).expect("read");
    let calls_before = hc.calls().len();

    let err = new(&fx, &hc, &mut Buffers::default(), "demo", None).expect_err("refused");
    assert!(err.to_string().contains("already used"), "{err}");
    assert_eq!(hc.calls().len(), calls_before, "no hc call");
    assert_eq!(
        std::fs::read_to_string(folder.join("roster.json")).expect("read"),
        before
    );
    assert_eq!(std::fs::read_dir(fx.flocks_root()).expect("dir").count(), 1);
}

#[test]
fn an_invalid_slug_is_refused_and_nothing_is_created() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    for bad in ["Demo", "t7", "a--b", "way-too-long-for-a-slug", "-x"] {
        new(&fx, &hc, &mut Buffers::default(), bad, None).expect_err(bad);
    }
    assert!(!fx.flocks_root().exists());
    assert!(hc.calls().is_empty());
}

#[test]
fn a_failed_open_keeps_the_flock_and_says_how_to_finish() {
    let fx = Fixture::new();
    let hc = FakeHc::new();
    hc.fail("run", 1);
    let mut bufs = Buffers::default();
    new(&fx, &hc, &mut bufs, "demo", None).expect_err("fails");
    assert!(
        bufs.err.text().contains("crook open demo"),
        "{}",
        bufs.err.text()
    );
    let folder = fx.flocks_root().join(format!("{FIXED_DATE}-demo"));
    assert!(!roster::load(&folder).expect("roster").coordinator.started);
    // The retry is `open`, not `new`.
    run_open(&fx, &hc);
}

fn run_open(fx: &Fixture, hc: &FakeHc) {
    super::super::open::run(&fx.ctx(), hc, &mut Buffers::default().io(), "demo")
        .expect("open works after the failed new");
}

#[test]
fn the_local_date_from_date_wins_and_junk_falls_back_to_the_clock() {
    use crate::run::Output;
    use crate::run::fake::FakeRunner;
    let fx = Fixture::new();
    // The fixture's runner has no `date`, so the clock answers.
    assert_eq!(today(&fx.ctx()), FIXED_DATE);

    let ctx = fx.ctx();
    let good = FakeRunner::new([Ok(Output::success("2031-01-02\n"))]);
    let with_date = Ctx {
        runner: &good,
        ..ctx
    };
    assert_eq!(today(&with_date), "2031-01-02");

    let ctx = fx.ctx();
    let junk = FakeRunner::new([Ok(Output::success("Thu Nov 27\n"))]);
    let with_junk = Ctx {
        runner: &junk,
        ..ctx
    };
    assert_eq!(today(&with_junk), FIXED_DATE);
}

#[test]
fn utc_dates_are_right_across_leap_years() {
    assert_eq!(utc_date(0), "1970-01-01");
    assert_eq!(utc_date(951_782_400), "2000-02-29");
    assert_eq!(utc_date(1_709_251_199), "2024-02-29");
    assert_eq!(utc_date(1_709_251_200), "2024-03-01");
    assert_eq!(utc_date(1_795_780_800), "2026-11-27");
}
