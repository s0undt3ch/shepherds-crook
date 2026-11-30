use clap::{CommandFactory, Parser};

use super::{Cli, Command, Shell};

fn parse(args: &[&str]) -> Command {
    Cli::try_parse_from(std::iter::once("crook").chain(args.iter().copied()))
        .expect("parses")
        .command
}

#[test]
fn the_command_definition_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn new_takes_a_slug_and_an_optional_brief_links_and_repositories() {
    let Command::New {
        slug,
        what,
        why,
        link,
        repo,
    } = parse(&[
        "new",
        "a-b",
        "--what",
        "w",
        "--why",
        "-y",
        "--link",
        "-x",
        "https://a",
        "--link",
        "b",
        "https://b",
        "--repo",
        "/r1",
        "--repo",
        "/r2",
    ])
    else {
        panic!("not new");
    };
    assert_eq!(slug, "a-b");
    assert_eq!((what.as_deref(), why.as_deref()), (Some("w"), Some("-y")));
    assert_eq!(link, ["-x", "https://a", "b", "https://b"]);
    assert_eq!(repo.len(), 2);
    let Command::New {
        what, link, repo, ..
    } = parse(&["new", "a-b"])
    else {
        panic!("not new");
    };
    assert!(what.is_none() && link.is_empty() && repo.is_empty());
}

#[test]
fn a_new_link_with_one_value_is_a_usage_error() {
    assert!(Cli::try_parse_from(["crook", "new", "demo", "--link", "only"]).is_err());
}

#[test]
fn spawn_takes_role_child_brief_and_options() {
    let Command::Spawn {
        role,
        child,
        brief,
        repo,
        model,
        flock,
    } = parse(&[
        "spawn", "r", "c", "b.md", "--repo", "/x", "--model", "haiku", "--flock", "f",
    ])
    else {
        panic!("not spawn");
    };
    assert_eq!(
        (role.as_str(), child.as_str(), brief.as_str()),
        ("r", "c", "b.md")
    );
    assert_eq!(repo.as_deref(), Some(std::path::Path::new("/x")));
    assert_eq!(
        (model.as_deref(), flock.as_deref()),
        (Some("haiku"), Some("f"))
    );
}

#[test]
fn resume_child_is_optional() {
    let Command::Resume { child, .. } = parse(&["resume"]) else {
        panic!("not resume");
    };
    assert_eq!(child, None);
}

#[test]
fn status_and_doctor_flags() {
    let Command::Status { slug, json, flock } = parse(&["status", "--json", "--flock", "f"]) else {
        panic!("not status");
    };
    assert_eq!(
        (slug.as_deref(), json, flock.as_deref()),
        (None, true, Some("f"))
    );
    let Command::Doctor { fix, json } = parse(&["doctor", "--fix"]) else {
        panic!("not doctor");
    };
    assert_eq!((fix, json), (true, false));
}

#[test]
fn completion_knows_three_shells() {
    for (name, shell) in [
        ("bash", Shell::Bash),
        ("zsh", Shell::Zsh),
        ("fish", Shell::Fish),
    ] {
        let Command::Completion(super::Completion::Print { shell: got }) =
            parse(&["completion", "print", name])
        else {
            panic!("not completion");
        };
        assert_eq!(got, shell);
    }
}

#[test]
fn hook_takes_any_event_name() {
    // A bad event must not become a clap usage error: the hook contract is exit 0 (0020).
    let Command::Hook { event } = parse(&["hook", "whatever"]) else {
        panic!("not hook");
    };
    assert_eq!(event, "whatever");
}

#[test]
fn status_slug_and_flock_conflict() {
    assert!(Cli::try_parse_from(["crook", "status", "a", "--flock", "b"]).is_err());
}

#[test]
fn only_doctor_and_setup_leave_the_current_link_alone() {
    for (args, refreshes) in [
        (&["doctor"][..], false),
        (&["doctor", "--fix"], false),
        (&["setup"], false),
        (&["status"], true),
        (&["open", "a"], true),
        (&["completion", "print", "bash"], true),
    ] {
        assert_eq!(parse(args).refreshes_link(), refreshes, "{args:?}");
    }
}

#[test]
fn edit_takes_text_flags_and_repeatable_pairs() {
    let Command::Edit {
        slug,
        what,
        where_it_stands,
        add_link,
        remove_link,
        add_repo,
        ..
    } = parse(&[
        "edit",
        "demo",
        "--what",
        "-",
        "--where-it-stands",
        "",
        "--add-link",
        "-x",
        "https://a.example",
        "--add-link",
        "Docs",
        "-https://b.example",
        "--remove-link",
        "https://c.example",
        "--add-repo",
        "~/r",
    ])
    else {
        panic!("not edit");
    };
    assert_eq!(slug, "demo");
    assert_eq!(what.as_deref(), Some("-"));
    assert_eq!(where_it_stands.as_deref(), Some(""));
    assert_eq!(
        add_link,
        ["-x", "https://a.example", "Docs", "-https://b.example"]
    );
    assert_eq!(remove_link, ["https://c.example"]);
    assert_eq!(add_repo, [std::path::PathBuf::from("~/r")]);
}

#[test]
fn an_add_link_with_one_value_is_a_usage_error() {
    assert!(Cli::try_parse_from(["crook", "edit", "demo", "--add-link", "only"]).is_err());
}

#[test]
fn the_text_flags_take_values_that_start_with_a_dash() {
    for flag in ["--what", "--why", "--where-it-stands"] {
        for value in ["- item one\n- item two", "-x", "-"] {
            let Command::Edit {
                what,
                why,
                where_it_stands,
                ..
            } = parse(&["edit", "demo", flag, value])
            else {
                panic!("not edit");
            };
            let got = match flag {
                "--what" => what,
                "--why" => why,
                _ => where_it_stands,
            };
            assert_eq!(got.as_deref(), Some(value), "{flag} {value:?}");
        }
    }
}

#[test]
fn a_text_flag_takes_the_next_word_even_when_it_is_a_flag() {
    let Command::Edit { what, add_repo, .. } = parse(&["edit", "demo", "--what", "--add-repo"])
    else {
        panic!("not edit");
    };
    assert_eq!(what.as_deref(), Some("--add-repo"));
    assert!(add_repo.is_empty());
}
