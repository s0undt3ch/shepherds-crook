use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::Error;
use crate::run::{Cmd, Output, RealRunner, Runner};
use std::time::Duration;

/// A throwaway repository. The helper's own git calls read no developer config at all; the code under
/// test inherits the process environment, so the repository sets identity, signing, hooks and the
/// excludes file locally, which overrides the developer's.
struct Repo {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn raw(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .envs(crate::testutil::git_env())
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(cwd: &Path, file: &str, text: &str) {
    std::fs::write(cwd.join(file), text).expect("write");
    raw(cwd, &["add", file]);
    raw(cwd, &["commit", "-q", "-m", file]);
}

impl Repo {
    fn new() -> Repo {
        let dir = tempfile::tempdir().expect("tempdir");
        // Canonical, so paths compare equal to what git prints on macOS (`/var` is a link).
        let root = dir.path().canonicalize().expect("canonical").join("repo");
        std::fs::create_dir(&root).expect("mkdir");
        raw(&root, &["init", "-q", "-b", "main"]);
        let empty_hooks = root.join(".git/no-hooks");
        std::fs::create_dir(&empty_hooks).expect("mkdir");
        let empty_excludes = root.join(".git/no-excludes");
        std::fs::write(&empty_excludes, "").expect("write");
        for (k, v) in [
            ("user.name", "Crook Test"),
            ("user.email", "crook@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", empty_hooks.to_str().expect("utf8")),
            ("core.excludesFile", empty_excludes.to_str().expect("utf8")),
        ] {
            raw(&root, &["config", k, v]);
        }
        commit(&root, "a.txt", "one\n");
        Repo { _dir: dir, root }
    }

    /// A bare repository beside this one, named `origin`.
    fn with_remote(&self) -> PathBuf {
        let bare = self.root.parent().expect("parent").join("origin.git");
        raw(
            self.root.parent().expect("parent"),
            &[
                "init",
                "-q",
                "--bare",
                "-b",
                "main",
                bare.to_str().expect("utf8"),
            ],
        );
        raw(
            &self.root,
            &["remote", "add", "origin", bare.to_str().expect("utf8")],
        );
        bare
    }

    fn add(&self, child: &str) -> Worktree {
        worktree_add(&RealRunner, &self.root, "demo", child).expect("adds")
    }
}

#[test]
fn toplevel_resolves_a_subfolder_to_the_repository_root() {
    let repo = Repo::new();
    let sub = repo.root.join("sub");
    std::fs::create_dir(&sub).expect("mkdir");
    assert_eq!(toplevel(&RealRunner, &sub).expect("resolves"), repo.root);
}

#[test]
fn toplevel_of_a_plain_folder_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(toplevel(&RealRunner, dir.path()).is_err());
}

#[test]
fn add_creates_the_path_and_the_branch_from_head() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    assert_eq!(wt.path, repo.root.join(".worktrees/demo-fix"));
    assert_eq!(wt.branch, "crook/demo/fix");
    assert!(wt.path.join("a.txt").is_file());
    assert_eq!(
        raw(&wt.path, &["branch", "--show-current"]),
        "crook/demo/fix"
    );
    assert_eq!(
        raw(&wt.path, &["rev-parse", "HEAD"]),
        raw(&repo.root, &["rev-parse", "main"])
    );
}

#[test]
fn add_refuses_an_existing_path() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.root.join(".worktrees/demo-fix")).expect("mkdir");
    let msg = worktree_add(&RealRunner, &repo.root, "demo", "fix")
        .expect_err("fails")
        .to_string();
    assert!(msg.contains("already exists"), "{msg}");
    assert_eq!(raw(&repo.root, &["branch", "--list", "crook/*"]), "");
}

#[test]
fn add_refuses_an_existing_branch() {
    let repo = Repo::new();
    raw(&repo.root, &["branch", "crook/demo/fix"]);
    let msg = worktree_add(&RealRunner, &repo.root, "demo", "fix")
        .expect_err("fails")
        .to_string();
    assert!(
        msg.contains("branch crook/demo/fix already exists"),
        "{msg}"
    );
    assert!(!repo.root.join(".worktrees/demo-fix").exists());
}

#[test]
fn add_refuses_a_bad_name_before_running_git() {
    let repo = Repo::new();
    assert!(worktree_add(&RealRunner, &repo.root, "demo", "../x").is_err());
    assert!(!repo.root.join(".worktrees").exists());
}

#[test]
fn a_dirty_worktree_blocks_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    std::fs::write(wt.path.join("a.txt"), "changed\n").expect("write");
    let Removal::Kept(reasons) = remove_worktree(&RealRunner, &repo.root, &wt).expect("runs")
    else {
        panic!("removed a dirty worktree");
    };
    assert_eq!(reasons, ["it has uncommitted changes"]);
    assert!(wt.path.exists());
}

#[test]
fn a_staged_change_blocks_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    std::fs::write(wt.path.join("b.txt"), "new\n").expect("write");
    raw(&wt.path, &["add", "b.txt"]);
    let Removal::Kept(reasons) = remove_worktree(&RealRunner, &repo.root, &wt).expect("runs")
    else {
        panic!("removed a dirty worktree");
    };
    assert_eq!(reasons, ["it has uncommitted changes"]);
}

#[test]
fn an_untracked_file_blocks_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    std::fs::write(wt.path.join("scratch.txt"), "x\n").expect("write");
    let Removal::Kept(reasons) = remove_worktree(&RealRunner, &repo.root, &wt).expect("runs")
    else {
        panic!("removed a worktree with untracked files");
    };
    assert_eq!(reasons, ["it has untracked files"]);
}

#[test]
fn unpushed_unmerged_commits_block_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    let Removal::Kept(reasons) = remove_worktree(&RealRunner, &repo.root, &wt).expect("runs")
    else {
        panic!("removed unpushed work");
    };
    assert_eq!(reasons.len(), 1);
    assert!(
        reasons[0].contains("neither pushed nor merged"),
        "{reasons:?}"
    );
    assert!(wt.path.exists());
}

#[test]
fn every_reason_is_reported_at_once() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    std::fs::write(wt.path.join("a.txt"), "changed\n").expect("write");
    std::fs::write(wt.path.join("scratch.txt"), "x\n").expect("write");
    let Removal::Kept(reasons) = remove_worktree(&RealRunner, &repo.root, &wt).expect("runs")
    else {
        panic!("removed");
    };
    assert_eq!(reasons.len(), 3, "{reasons:?}");
}

#[test]
fn a_branch_pushed_to_a_bare_remote_allows_removal() {
    let repo = Repo::new();
    let bare = repo.with_remote();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    raw(&wt.path, &["push", "-q", "origin", "crook/demo/fix"]);
    assert!(bare.exists());
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
    assert!(!wt.path.exists());
}

#[test]
fn a_commit_made_after_the_push_blocks_removal() {
    let repo = Repo::new();
    repo.with_remote();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    raw(&wt.path, &["push", "-q", "origin", "crook/demo/fix"]);
    commit(&wt.path, "c.txt", "three\n");
    assert!(matches!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Kept(_)
    ));
}

#[test]
fn a_branch_merged_into_the_main_worktrees_branch_allows_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    raw(&repo.root, &["merge", "-q", "--no-edit", "crook/demo/fix"]);
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
}

#[test]
fn merged_follows_whatever_the_main_worktree_has_checked_out() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    // `main` has the work, but the main worktree is on another branch that does not.
    raw(&repo.root, &["merge", "-q", "--no-edit", "crook/demo/fix"]);
    raw(&repo.root, &["checkout", "-q", "-b", "side", "HEAD~1"]);
    assert!(matches!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Kept(_)
    ));
}

#[test]
fn a_branch_with_no_new_commits_counts_as_merged() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
}

#[test]
fn the_branch_survives_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    remove_worktree(&RealRunner, &repo.root, &wt).expect("runs");
    assert_eq!(
        raw(&repo.root, &["branch", "--list", "crook/demo/fix"]),
        "crook/demo/fix"
    );
    // Only the folder is gone, so the same child name still collides with the kept branch.
    assert!(
        worktree_add(&RealRunner, &repo.root, "demo", "fix").is_err(),
        "the branch is kept, so a re-add by the same name is refused"
    );
}

#[test]
fn removing_a_worktree_that_is_already_gone_is_not_an_error() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    remove_worktree(&RealRunner, &repo.root, &wt).expect("runs");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Gone
    );
}

#[test]
fn is_ignored_reflects_the_gitignore_in_both_spellings() {
    let repo = Repo::new();
    assert!(!is_ignored(&RealRunner, &repo.root).expect("checks"));
    std::fs::write(repo.root.join(".gitignore"), ".worktrees/\n").expect("write");
    assert!(is_ignored(&RealRunner, &repo.root).expect("checks"));
    std::fs::write(repo.root.join(".gitignore"), ".worktrees\n").expect("write");
    assert!(is_ignored(&RealRunner, &repo.root).expect("checks"));
}

#[test]
fn is_ignored_reads_the_info_exclude_file_too() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.root.join(".git/info")).expect("mkdir");
    std::fs::write(repo.root.join(".git/info/exclude"), ".worktrees/\n").expect("write");
    assert!(is_ignored(&RealRunner, &repo.root).expect("checks"));
}

#[test]
fn is_ignored_outside_a_repository_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(is_ignored(&RealRunner, dir.path()).is_err());
}

fn kept(repo: &Repo, wt: &Worktree) -> Vec<String> {
    match remove_worktree(&RealRunner, &repo.root, wt).expect("runs") {
        Removal::Kept(reasons) => reasons,
        other => panic!("expected the worktree to be kept, got {other:?}"),
    }
}

#[test]
fn a_commit_on_a_detached_head_blocks_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    raw(&wt.path, &["checkout", "-q", "--detach"]);
    commit(&wt.path, "b.txt", "lost\n");
    let reasons = kept(&repo, &wt);
    assert!(
        reasons.contains(&"its HEAD is not on crook/demo/fix".to_string()),
        "{reasons:?}"
    );
    assert!(
        reasons
            .iter()
            .any(|r| r.contains("its HEAD commit") && r.contains("neither pushed nor merged")),
        "{reasons:?}"
    );
    assert!(wt.path.exists());
}

#[test]
fn a_head_on_another_branch_blocks_removal_even_when_clean_and_merged() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    raw(&wt.path, &["checkout", "-q", "-b", "other"]);
    assert_eq!(kept(&repo, &wt), ["its HEAD is not on crook/demo/fix"]);
}

#[test]
fn a_detached_head_that_is_already_pushed_still_blocks_on_the_branch_name() {
    let repo = Repo::new();
    repo.with_remote();
    let wt = repo.add("fix");
    commit(&wt.path, "b.txt", "two\n");
    raw(&wt.path, &["push", "-q", "origin", "crook/demo/fix"]);
    raw(&wt.path, &["checkout", "-q", "--detach"]);
    assert_eq!(kept(&repo, &wt), ["its HEAD is not on crook/demo/fix"]);
}

#[test]
fn an_operation_in_progress_blocks_removal() {
    for (marker, what, is_dir) in [
        ("rebase-merge", "rebase", true),
        ("rebase-apply", "rebase", true),
        ("MERGE_HEAD", "merge", false),
        ("CHERRY_PICK_HEAD", "cherry-pick", false),
        ("REVERT_HEAD", "revert", false),
        ("BISECT_LOG", "bisect", false),
    ] {
        let repo = Repo::new();
        let wt = repo.add("fix");
        let git_dir = PathBuf::from(raw(&wt.path, &["rev-parse", "--absolute-git-dir"]));
        let at = git_dir.join(marker);
        if is_dir {
            std::fs::create_dir(&at).expect("mkdir");
        } else {
            std::fs::write(&at, "x\n").expect("write");
        }
        let reasons = kept(&repo, &wt);
        assert!(
            reasons.contains(&format!("a {what} is in progress")),
            "{marker}: {reasons:?}"
        );
    }
}

#[test]
fn a_real_conflicted_rebase_blocks_removal() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    commit(&wt.path, "a.txt", "branch\n");
    commit(&repo.root, "a.txt", "main\n");
    let out = Command::new("git")
        .args(["rebase", "main"])
        .current_dir(&wt.path)
        .env_clear()
        .envs(crate::testutil::git_env())
        .output()
        .expect("git runs");
    assert!(!out.status.success(), "the rebase should conflict");
    let reasons = kept(&repo, &wt);
    assert!(
        reasons.contains(&"a rebase is in progress".to_string()),
        "{reasons:?}"
    );
}

#[test]
fn untracked_files_are_seen_even_with_show_untracked_files_off() {
    let repo = Repo::new();
    raw(&repo.root, &["config", "status.showUntrackedFiles", "no"]);
    let wt = repo.add("fix");
    std::fs::write(wt.path.join("new-work.txt"), "x\n").expect("write");
    assert_eq!(kept(&repo, &wt), ["it has untracked files"]);
    assert!(wt.path.join("new-work.txt").exists());
}

#[test]
fn ignored_files_do_not_keep_the_worktree() {
    let repo = Repo::new();
    commit(&repo.root, ".gitignore", "*.env\n__pycache__/\n");
    let wt = repo.add("fix");
    std::fs::write(wt.path.join("keys.env"), "secret\n").expect("write");
    std::fs::create_dir(wt.path.join("__pycache__")).expect("mkdir");
    std::fs::write(wt.path.join("__pycache__/a.pyc"), "x").expect("write");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
    assert!(!wt.path.exists());
}

#[test]
fn files_ignored_by_info_exclude_or_the_global_file_do_not_keep_it_either() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    let git_dir = PathBuf::from(raw(&repo.root, &["rev-parse", "--absolute-git-dir"]));
    std::fs::write(git_dir.join("info/exclude"), "*.log\n").expect("write");
    std::fs::write(git_dir.join("no-excludes"), "*.tmp\n").expect("write");
    std::fs::write(wt.path.join("a.log"), "x").expect("write");
    std::fs::write(wt.path.join("b.tmp"), "x").expect("write");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
}

#[test]
fn an_ignored_file_neither_adds_a_reason_nor_hides_an_untracked_one() {
    let repo = Repo::new();
    commit(&repo.root, ".gitignore", "build/\n");
    let wt = repo.add("fix");
    std::fs::create_dir_all(wt.path.join("d/build")).expect("mkdir");
    std::fs::write(wt.path.join("d/build/o"), "x").expect("write");
    // Alone in its folder, the ignored file is deleted with the worktree.
    let alone = repo.add("alone");
    std::fs::create_dir_all(alone.path.join("d/build")).expect("mkdir");
    std::fs::write(alone.path.join("d/build/o"), "x").expect("write");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &alone).expect("runs"),
        Removal::Removed
    );
    std::fs::write(wt.path.join("d/a.txt"), "x").expect("write");
    assert_eq!(kept(&repo, &wt), ["it has untracked files"]);
}

#[test]
fn an_untracked_nested_repository_is_an_untracked_file() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    raw(&wt.path, &["init", "-q", "-b", "main", "n"]);
    assert_eq!(kept(&repo, &wt), ["it has untracked files"]);
}

/// A nested repository under an ignored `vendor/`, where git itself does not look.
struct Vendor {
    repo: Repo,
    wt: Worktree,
    origin: PathBuf,
}

impl Vendor {
    fn new() -> Vendor {
        let repo = Repo::new();
        commit(&repo.root, ".gitignore", "vendor/\n");
        let origin = repo.with_remote();
        raw(&repo.root, &["push", "-q", "origin", "main"]);
        let wt = repo.add("fix");
        Vendor { repo, wt, origin }
    }

    /// A clone of the remote at `vendor/<name>`, with an identity set.
    fn clone(&self, name: &str) -> PathBuf {
        let dest = self.wt.path.join("vendor").join(name);
        std::fs::create_dir_all(dest.parent().expect("parent")).expect("mkdir");
        raw(
            &self.wt.path,
            &[
                "clone",
                "-q",
                self.origin.to_str().expect("utf8"),
                dest.to_str().expect("utf8"),
            ],
        );
        identify(&dest);
        dest
    }

    fn init(&self, name: &str) -> PathBuf {
        let dest = self.wt.path.join("vendor").join(name);
        std::fs::create_dir_all(&dest).expect("mkdir");
        raw(&dest, &["init", "-q", "-b", "main"]);
        identify(&dest);
        dest
    }

    fn reasons(&self) -> Vec<String> {
        match remove_worktree(&RealRunner, &self.repo.root, &self.wt).expect("runs") {
            Removal::Kept(reasons) => reasons,
            Removal::Removed => Vec::new(),
            other => panic!("unexpected {other:?}"),
        }
    }
}

fn identify(repo: &Path) {
    for (k, v) in [
        ("user.name", "Crook Test"),
        ("user.email", "crook@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        raw(repo, &["config", k, v]);
    }
}

const CHANGES: &str = "nested repository vendor/x has uncommitted changes or a stash";
const COMMITS: &str = "nested repository vendor/x has commits on no remote branch";

#[test]
fn git_looks_nowhere_inside_the_ignored_folder_but_crook_does() {
    let v = Vendor::new();
    let x = v.clone("x");
    commit(&x, "local.txt", "unpushed\n");
    assert_eq!(raw(&v.wt.path, &["status", "--porcelain"]), "");
    assert_eq!(v.reasons(), [COMMITS]);
    assert!(x.exists());
}

#[test]
fn a_clean_clone_does_not_keep_the_worktree() {
    let v = Vendor::new();
    v.clone("x");
    assert_eq!(v.reasons(), Vec::<String>::new());
    assert!(!v.wt.path.exists());
}

#[test]
fn a_clone_with_a_modified_tracked_file_keeps_it() {
    let v = Vendor::new();
    std::fs::write(v.clone("x").join("a.txt"), "changed\n").expect("write");
    assert_eq!(v.reasons(), [CHANGES]);
}

#[test]
fn a_clone_with_an_untracked_file_keeps_it() {
    let v = Vendor::new();
    std::fs::write(v.clone("x").join("new.txt"), "x\n").expect("write");
    assert_eq!(v.reasons(), [CHANGES]);
}

#[test]
fn a_bare_git_init_holds_nothing_and_its_unborn_head_skips_the_head_test() {
    let v = Vendor::new();
    v.init("x");
    assert_eq!(v.reasons(), Vec::<String>::new());
}

#[test]
fn a_git_init_with_a_commit_and_no_remote_keeps_it() {
    let v = Vendor::new();
    commit(&v.init("x"), "f.txt", "one\n");
    assert_eq!(v.reasons(), [COMMITS]);
}

#[test]
fn a_detached_head_with_a_new_commit_keeps_it() {
    let v = Vendor::new();
    let x = v.clone("x");
    raw(&x, &["checkout", "-q", "--detach"]);
    commit(&x, "f.txt", "lost\n");
    // The branch tip is pushed; only the HEAD test sees the commit.
    assert_eq!(
        raw(&x, &["rev-list", "--branches", "--not", "--remotes", "-n1"]),
        ""
    );
    assert_eq!(v.reasons(), [COMMITS]);
}

#[test]
fn a_clone_with_only_a_stash_keeps_it() {
    let v = Vendor::new();
    let x = v.clone("x");
    std::fs::write(x.join("a.txt"), "stashed\n").expect("write");
    raw(&x, &["stash", "-q"]);
    assert_eq!(raw(&x, &["status", "--porcelain"]), "");
    assert_eq!(v.reasons(), [CHANGES]);
}

#[test]
fn a_branch_at_a_pushed_commit_does_not_keep_it() {
    let v = Vendor::new();
    let x = v.clone("x");
    raw(&x, &["branch", "topic"]);
    assert_eq!(v.reasons(), Vec::<String>::new());
}

#[test]
fn a_branch_pushed_then_deleted_on_the_remote_and_pruned_keeps_it() {
    let v = Vendor::new();
    let x = v.clone("x");
    raw(&x, &["checkout", "-q", "-b", "topic"]);
    commit(&x, "t.txt", "t\n");
    raw(&x, &["push", "-q", "origin", "topic"]);
    raw(&v.origin, &["branch", "-D", "topic"]);
    raw(&x, &["fetch", "-q", "--prune"]);
    assert_eq!(v.reasons(), [COMMITS]);
}

#[test]
fn a_file_ignored_inside_the_clone_does_not_keep_it() {
    let v = Vendor::new();
    let x = v.clone("x");
    commit(&x, ".gitignore", "*.o\n");
    raw(&x, &["push", "-q", "origin", "main"]);
    std::fs::write(x.join("a.o"), "x").expect("write");
    assert_eq!(v.reasons(), Vec::<String>::new());
}

#[test]
fn changes_and_an_unpushed_commit_give_the_changes_reason_alone() {
    let v = Vendor::new();
    let x = v.clone("x");
    commit(&x, "local.txt", "unpushed\n");
    std::fs::write(x.join("a.txt"), "changed\n").expect("write");
    assert_eq!(v.reasons(), [CHANGES]);
}

#[test]
fn a_symlink_to_a_repository_is_not_followed() {
    let v = Vendor::new();
    let outside = v.repo.root.parent().expect("parent").join("outside");
    raw(
        v.repo.root.parent().expect("parent"),
        &[
            "clone",
            "-q",
            v.origin.to_str().expect("utf8"),
            outside.to_str().expect("utf8"),
        ],
    );
    identify(&outside);
    commit(&outside, "local.txt", "unpushed\n");
    std::fs::create_dir_all(v.wt.path.join("vendor")).expect("mkdir");
    std::os::unix::fs::symlink(&outside, v.wt.path.join("vendor/link")).expect("link");
    assert_eq!(v.reasons(), Vec::<String>::new());
    assert!(outside.join("local.txt").exists(), "only the link went");
}

#[test]
fn a_symlink_named_dot_git_marks_a_repository_and_its_tests_run() {
    let v = Vendor::new();
    let x = v.clone("x");
    let elsewhere = v.repo.root.parent().expect("parent").join("gitdir");
    std::fs::rename(x.join(".git"), &elsewhere).expect("move");
    std::os::unix::fs::symlink(&elsewhere, x.join(".git")).expect("link");
    std::fs::write(x.join("a.txt"), "changed\n").expect("write");
    assert_eq!(v.reasons(), [CHANGES]);
}

#[test]
fn a_dot_git_is_never_entered() {
    let v = Vendor::new();
    let x = v.clone("x");
    let hidden = x.join(".git/hidden");
    raw(
        &x,
        &[
            "clone",
            "-q",
            v.origin.to_str().expect("utf8"),
            hidden.to_str().expect("utf8"),
        ],
    );
    identify(&hidden);
    commit(&hidden, "local.txt", "unpushed\n");
    assert_eq!(v.reasons(), Vec::<String>::new());
}

#[test]
fn the_walk_stops_at_the_first_repository_on_a_path() {
    let v = Vendor::new();
    let x = v.clone("x");
    let inner = x.join("in");
    raw(
        &x,
        &[
            "clone",
            "-q",
            v.origin.to_str().expect("utf8"),
            inner.to_str().expect("utf8"),
        ],
    );
    identify(&inner);
    commit(&inner, "local.txt", "unpushed\n");
    std::fs::write(x.join(".git/info/exclude"), "in/\n").expect("write");
    assert_eq!(v.reasons(), Vec::<String>::new());
}

#[test]
fn a_linked_worktree_under_the_worktree_is_found_by_its_dot_git_file() {
    let v = Vendor::new();
    let at = v.wt.path.join("vendor/x");
    std::fs::create_dir_all(at.parent().expect("parent")).expect("mkdir");
    raw(
        &v.repo.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            at.to_str().expect("utf8"),
        ],
    );
    assert!(at.join(".git").is_file());
    commit(&at, "local.txt", "unpushed\n");
    assert_eq!(v.reasons(), [COMMITS]);
}

#[test]
fn a_submodule_is_skipped_by_the_walk_and_git_flags_it() {
    let v = Vendor::new();
    let sub = v.repo.root.parent().expect("parent").join("sub");
    raw(
        v.repo.root.parent().expect("parent"),
        &["init", "-q", "-b", "main", sub.to_str().expect("utf8")],
    );
    identify(&sub);
    commit(&sub, "s.txt", "s\n");
    let add = |cwd: &Path, args: &[&str]| {
        let mut all = vec!["-c", "protocol.file.allow=always"];
        all.extend_from_slice(args);
        raw(cwd, &all);
    };
    add(
        &v.repo.root,
        &["submodule", "add", "-q", sub.to_str().expect("utf8"), "lib"],
    );
    raw(&v.repo.root, &["commit", "-q", "-m", "submodule"]);
    let wt = v.repo.add("sm");
    add(&wt.path, &["submodule", "update", "--init", "-q"]);
    identify(&wt.path.join("lib"));
    commit(&wt.path.join("lib"), "n.txt", "unpushed\n");
    let reasons = kept(&v.repo, &wt);
    assert_eq!(reasons, ["it has uncommitted changes"]);
}

#[test]
fn a_clean_initialised_submodule_is_kept_with_gits_own_message() {
    let v = Vendor::new();
    let sub = v.repo.root.parent().expect("parent").join("sub");
    raw(
        v.repo.root.parent().expect("parent"),
        &["init", "-q", "-b", "main", sub.to_str().expect("utf8")],
    );
    identify(&sub);
    commit(&sub, "s.txt", "s\n");
    raw(
        &v.repo.root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            sub.to_str().expect("utf8"),
            "lib",
        ],
    );
    raw(&v.repo.root, &["commit", "-q", "-m", "submodule"]);
    let wt = v.repo.add("sm");
    raw(
        &wt.path,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "update",
            "--init",
            "-q",
        ],
    );
    let reasons = kept(&v.repo, &wt);
    assert_eq!(reasons.len(), 1);
    assert!(reasons[0].contains("submodules"), "{reasons:?}");
}

#[test]
fn repositories_are_listed_sorted_by_relative_path_in_bytes() {
    let v = Vendor::new();
    // `m-a` sorts before `m/b` by bytes, though the walk enters `m` first.
    for name in ["m/b", "m-a"] {
        std::fs::write(v.clone(name).join("a.txt"), "changed\n").expect("write");
    }
    assert_eq!(
        v.reasons(),
        [
            "nested repository vendor/m-a has uncommitted changes or a stash",
            "nested repository vendor/m/b has uncommitted changes or a stash",
        ]
    );
}

#[test]
fn more_than_three_reasons_name_three_and_count_the_rest() {
    let v = Vendor::new();
    for name in ["a", "b", "d", "e", "f"] {
        std::fs::write(v.clone(name).join("a.txt"), "changed\n").expect("write");
    }
    v.clone("c");
    // A directory that cannot be read counts like any other reason, and a clean clone does not count.
    let locked = v.wt.path.join("vendor/z-locked");
    std::fs::create_dir(&locked).expect("mkdir");
    let reasons = v.reasons();
    assert_eq!(
        reasons,
        [
            "nested repository vendor/a has uncommitted changes or a stash",
            "nested repository vendor/b has uncommitted changes or a stash",
            "nested repository vendor/d has uncommitted changes or a stash",
            "and 2 more nested repositories",
        ]
    );
}

#[test]
fn a_clean_clone_and_an_unreadable_folder_count_correctly() {
    if is_superuser() {
        return;
    }
    let v = Vendor::new();
    std::fs::write(v.clone("a").join("a.txt"), "changed\n").expect("write");
    v.clone("b");
    let locked = v.wt.path.join("vendor/c");
    std::fs::create_dir(&locked).expect("mkdir");
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o000))
        .expect("chmod");
    let reasons = v.reasons();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert_eq!(
        reasons[0],
        "nested repository vendor/a has uncommitted changes or a stash"
    );
    assert!(
        reasons[1].starts_with("nested repository vendor/c could not be checked: "),
        "{reasons:?}"
    );
    assert!(!reasons[1].contains('\n'));
}

/// A superuser ignores file modes, so a test that locks a folder cannot run.
fn is_superuser() -> bool {
    let dir = tempfile::tempdir().expect("tempdir");
    let locked = dir.path().join("l");
    std::fs::create_dir(&locked).expect("mkdir");
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o000))
        .expect("chmod");
    let readable = std::fs::read_dir(&locked).is_ok();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    readable
}

#[test]
fn a_damaged_dot_git_is_kept_as_could_not_be_checked() {
    type Damage = (&'static str, fn(&Path));
    let cases: [Damage; 5] = [
        ("a .git file holding garbage", |at| {
            std::fs::write(at.join(".git"), "garbage\n").expect("write");
        }),
        ("a .git file pointing nowhere", |at| {
            std::fs::write(at.join(".git"), "gitdir: /nonexistent/nowhere\n").expect("write");
        }),
        ("an empty .git folder", |at| {
            std::fs::create_dir(at.join(".git")).expect("mkdir");
        }),
        ("a .git folder with HEAD deleted", |at| {
            raw(at, &["init", "-q", "-b", "main"]);
            commit_here(at);
            std::fs::remove_file(at.join(".git/HEAD")).expect("rm");
        }),
        ("a .git symlink to nothing", |at| {
            std::os::unix::fs::symlink("/nonexistent/nowhere", at.join(".git")).expect("link");
        }),
    ];
    for (what, make) in cases {
        let v = Vendor::new();
        let at = v.wt.path.join("vendor/x");
        std::fs::create_dir_all(&at).expect("mkdir");
        make(&at);
        let reasons = v.reasons();
        assert_eq!(reasons.len(), 1, "{what}: {reasons:?}");
        assert!(
            reasons[0].starts_with("nested repository vendor/x could not be checked: "),
            "{what}: {reasons:?}"
        );
        assert!(v.wt.path.exists(), "{what}");
    }
}

fn commit_here(at: &Path) {
    identify(at);
    commit(at, "f.txt", "one\n");
}

#[test]
fn an_unreadable_directory_keeps_the_worktree() {
    if is_superuser() {
        return;
    }
    let v = Vendor::new();
    let locked = v.wt.path.join("vendor/locked");
    std::fs::create_dir_all(&locked).expect("mkdir");
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o000))
        .expect("chmod");
    let reasons = v.reasons();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(
        reasons[0].starts_with("nested repository vendor/locked could not be checked: "),
        "{reasons:?}"
    );
}

#[test]
fn a_failing_git_call_inside_a_repository_keeps_the_worktree() {
    let v = Vendor::new();
    let x = v.clone("x");
    // The index is damaged, so `git status` exits non-zero.
    std::fs::write(x.join(".git/index"), "garbage").expect("write");
    let reasons = v.reasons();
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(
        reasons[0].starts_with("nested repository vendor/x could not be checked: "),
        "{reasons:?}"
    );
    assert!(!reasons[0].contains('\n'));
}

#[test]
fn a_newline_in_a_path_becomes_a_space() {
    let v = Vendor::new();
    std::fs::write(v.clone("a\nb").join("a.txt"), "changed\n").expect("write");
    assert_eq!(
        v.reasons(),
        ["nested repository vendor/a b has uncommitted changes or a stash"]
    );
}

#[test]
fn gits_two_line_locked_worktree_message_becomes_one_line() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    raw(
        &repo.root,
        &[
            "worktree",
            "lock",
            "--reason",
            "in use",
            wt.path.to_str().expect("utf8"),
        ],
    );
    let reasons = kept(&repo, &wt);
    assert_eq!(reasons.len(), 1);
    assert!(!reasons[0].contains('\n'), "{reasons:?}");
    assert!(
        reasons[0].contains("locked") && reasons[0].contains("in use"),
        "{reasons:?}"
    );
}

#[test]
fn one_line_trims_and_flattens() {
    assert_eq!(one_line("  a\nb\r\nc\n"), "a b  c");
}

/// A script that records that it ran.
fn tripwire(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
    let flag = dir.join(format!("{name}.ran"));
    let script = dir.join(format!("{name}.sh"));
    std::fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\ncat\n", flag.display()),
    )
    .expect("write");
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    (script, flag)
}

/// Plain git runs the script, which proves the test could fail; crook's removal does not.
fn assert_tripwire_closed(v: &Vendor, flag: &Path, plain_git_runs_it: &dyn Fn()) {
    plain_git_runs_it();
    assert!(flag.exists(), "plain git should run the script");
    std::fs::remove_file(flag).expect("rm");
    let _ = v.reasons();
    assert!(!flag.exists(), "crook ran a command from the config");
}

#[test]
fn core_fsmonitor_in_a_nested_repository_or_the_worktree_does_not_run() {
    let v = Vendor::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "fsm");
    let x = v.clone("x");
    std::fs::write(x.join("a.txt"), "changed\n").expect("write");
    raw(
        &x,
        &["config", "core.fsmonitor", script.to_str().expect("utf8")],
    );
    // The shared config reaches the worktree and its `git worktree remove`; the worktree's own config too.
    raw(
        &v.repo.root,
        &["config", "core.fsmonitor", script.to_str().expect("utf8")],
    );
    raw(
        &v.repo.root,
        &["config", "extensions.worktreeConfig", "true"],
    );
    raw(
        &v.wt.path,
        &[
            "config",
            "--worktree",
            "core.fsmonitor",
            script.to_str().expect("utf8"),
        ],
    );
    assert_tripwire_closed(&v, &flag, &|| {
        raw(&x, &["status", "--porcelain"]);
    });
    // The same for the worktree's own status.
    raw(&v.wt.path, &["status", "--porcelain"]);
    assert!(flag.exists());
    std::fs::remove_file(&flag).expect("rm");
    std::fs::write(x.join("a.txt"), "one\n").expect("write");
    assert_eq!(
        v.reasons(),
        Vec::<String>::new(),
        "clean now, and removable"
    );
    assert!(!flag.exists(), "git worktree remove ran the fsmonitor");
}

#[test]
fn a_filter_clean_command_does_not_run_during_status() {
    for via in ["tracked .gitattributes", ".git/info/attributes"] {
        let v = Vendor::new();
        let scripts = tempfile::tempdir().expect("tempdir");
        let (script, flag) = tripwire(scripts.path(), "filter");
        let git_dir = PathBuf::from(raw(&v.repo.root, &["rev-parse", "--absolute-git-dir"]));
        if via == ".git/info/attributes" {
            std::fs::write(git_dir.join("info/attributes"), "*.txt filter=evil\n").expect("write");
        } else {
            commit(&v.repo.root, ".gitattributes", "*.txt filter=evil\n");
        }
        raw(
            &v.repo.root,
            &[
                "config",
                "filter.evil.clean",
                script.to_str().expect("utf8"),
            ],
        );
        let wt = v.repo.add(&format!("f{}", via.len()));
        // Same size as the committed `one`, so git has to run the clean filter to compare the content.
        std::fs::write(wt.path.join("a.txt"), "two\n").expect("write");
        assert_eq!(
            raw(&wt.path, &["status", "--porcelain"]),
            "M a.txt",
            "{via}"
        );
        assert!(flag.exists(), "{via}: plain git should run the filter");
        std::fs::remove_file(&flag).expect("rm");
        assert_eq!(kept(&v.repo, &wt), ["it has uncommitted changes"], "{via}");
        assert!(!flag.exists(), "{via}: crook ran a filter");
    }
}

#[test]
fn a_filter_only_the_worktree_defines_does_not_run_during_git_worktree_remove() {
    for via in ["config.worktree", "includeIf onbranch"] {
        let repo = Repo::new();
        let scripts = tempfile::tempdir().expect("tempdir");
        let (script, flag) = tripwire(scripts.path(), "filter");
        let s = script.to_str().expect("utf8");
        commit(&repo.root, ".gitattributes", "*.txt filter=evil\n");
        let included = scripts.path().join("inc.cfg");
        std::fs::write(&included, format!("[filter \"evil\"]\n\tclean = {s}\n")).expect("write");
        if via == "config.worktree" {
            raw(&repo.root, &["config", "extensions.worktreeConfig", "true"]);
        } else {
            let inc = included.to_str().expect("utf8");
            raw(
                &repo.root,
                &["config", "includeIf.onbranch:crook/**.path", inc],
            );
        }
        let wt = repo.add("fix");
        if via == "config.worktree" {
            raw(&wt.path, &["config", "--worktree", "filter.evil.clean", s]);
        }
        // Same content as committed, so only the stat differs and git runs the filter to compare.
        std::fs::write(wt.path.join("a.txt"), "one\n").expect("write");
        raw(&wt.path, &["status", "--porcelain"]);
        assert!(
            flag.exists(),
            "{via}: plain git should run the filter in the worktree"
        );
        std::fs::remove_file(&flag).expect("rm");
        std::fs::write(wt.path.join("a.txt"), "one\n").expect("write");
        assert_eq!(
            remove_worktree(&RealRunner, &repo.root, &wt).expect("runs"),
            Removal::Removed,
            "{via}"
        );
        assert!(!flag.exists(), "{via}: git worktree remove ran the filter");
    }
}

#[test]
fn a_filter_only_a_submodules_config_defines_does_not_run() {
    let v = Vendor::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "filter");
    let s = script.to_str().expect("utf8");
    let sub = v.repo.root.parent().expect("parent").join("sub");
    raw(
        v.repo.root.parent().expect("parent"),
        &["init", "-q", "-b", "main", sub.to_str().expect("utf8")],
    );
    identify(&sub);
    commit(&sub, ".gitattributes", "*.txt filter=evil\n");
    commit(&sub, "s.txt", "s\n");
    let add = |cwd: &Path, args: &[&str]| {
        let mut all = vec!["-c", "protocol.file.allow=always"];
        all.extend_from_slice(args);
        raw(cwd, &all);
    };
    add(
        &v.repo.root,
        &["submodule", "add", "-q", sub.to_str().expect("utf8"), "lib"],
    );
    // A second submodule that is never initialised in the worktree: its folder is empty.
    add(
        &v.repo.root,
        &[
            "submodule",
            "add",
            "-q",
            sub.to_str().expect("utf8"),
            "gone",
        ],
    );
    raw(&v.repo.root, &["commit", "-q", "-m", "submodules"]);
    let wt = v.repo.add("sm");
    add(&wt.path, &["submodule", "update", "--init", "-q", "lib"]);
    let lib = wt.path.join("lib");
    raw(&lib, &["config", "filter.evil.clean", s]);
    let rewrite = || std::fs::write(lib.join("s.txt"), "s\n").expect("write");

    // Same bytes as committed, so only the stat differs and git runs the filter to compare.
    rewrite();
    raw(
        &wt.path,
        &["status", "--porcelain", "--ignore-submodules=none"],
    );
    assert!(
        flag.exists(),
        "plain git should run the filter in the submodule"
    );
    std::fs::remove_file(&flag).expect("rm");

    rewrite();
    let _ = kept(&v.repo, &wt);
    assert!(
        !flag.exists(),
        "removal_blockers ran the submodule's filter"
    );
    rewrite();
    let _ = remove_worktree(&RealRunner, &v.repo.root, &wt);
    assert!(
        !flag.exists(),
        "git worktree remove ran the submodule's filter"
    );
}

#[test]
fn a_guarded_call_that_fails_is_an_error_with_gits_message() {
    let repo = Repo::new();
    let git = Guarded::new(&RealRunner, &repo.root).expect("guard");
    let err = git
        .ok(&repo.root, &["rev-parse", "--verify", "no-such-ref"])
        .expect_err("fails");
    assert!(matches!(err, Error::Git { .. }), "{err:?}");
}

/// A worktree whose `a.txt` is selected by the filter `name`, defined with `var`, and has only its stat
/// changed. Returns the flag that the filter's script leaves.
fn filtered(repo: &Repo, scripts: &Path, name: &[u8], var: &str) -> (Worktree, PathBuf) {
    use std::os::unix::ffi::OsStrExt;
    let (script, flag) = tripwire(scripts, "filter");
    let attributes = [b"*.txt filter=".as_slice(), name, b"\n"].concat();
    std::fs::write(repo.root.join(".gitattributes"), attributes).expect("write");
    raw(&repo.root, &["add", ".gitattributes"]);
    raw(&repo.root, &["commit", "-q", "-m", "attributes"]);
    let wt = repo.add("fix");
    let key = [b"filter.".as_slice(), name, b".", var.as_bytes()].concat();
    let set = Command::new("git")
        .arg("config")
        .arg(std::ffi::OsStr::from_bytes(&key))
        .arg(&script)
        .current_dir(&repo.root)
        .status()
        .expect("git");
    assert!(set.success());
    std::fs::write(wt.path.join("a.txt"), "one\n").expect("write");
    raw(&wt.path, &["status", "--porcelain"]);
    assert!(flag.exists(), "plain git should run the filter");
    std::fs::remove_file(&flag).expect("rm");
    std::fs::write(wt.path.join("a.txt"), "one\n").expect("write");
    (wt, flag)
}

#[test]
fn a_filter_name_that_cannot_be_switched_off_keeps_the_worktree() {
    for name in [b"a=b".as_slice(), b"e\xff"] {
        let repo = Repo::new();
        let scripts = tempfile::tempdir().expect("tempdir");
        let (wt, flag) = filtered(&repo, scripts.path(), name, "clean");
        let err = remove_worktree(&RealRunner, &repo.root, &wt).expect_err("kept");
        let text = err.to_string();
        assert!(text.contains("cannot be switched off"), "{text}");
        assert!(!text.contains('\n'), "{text}");
        assert!(wt.path.exists());
        assert!(!flag.exists(), "{name:?}: crook ran the filter");
    }
}

#[test]
fn a_process_filter_does_not_run() {
    let repo = Repo::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (wt, flag) = filtered(&repo, scripts.path(), b"evil", "process");
    let _ = remove_worktree(&RealRunner, &repo.root, &wt);
    assert!(!flag.exists(), "crook ran the process filter");
}

#[test]
fn a_smudge_filter_does_not_run_in_a_guarded_call() {
    let repo = Repo::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "filter");
    commit(&repo.root, ".gitattributes", "*.txt filter=evil\n");
    let s = script.to_str().expect("utf8");
    raw(&repo.root, &["config", "filter.evil.smudge", s]);
    let checkout = ["checkout", "--", "a.txt"];
    std::fs::remove_file(repo.root.join("a.txt")).expect("rm");
    raw(&repo.root, &checkout);
    assert!(flag.exists(), "plain git should run the filter");
    std::fs::remove_file(&flag).expect("rm");
    std::fs::remove_file(repo.root.join("a.txt")).expect("rm");
    let git = Guarded::new(&RealRunner, &repo.root).expect("guard");
    git.ok(&repo.root, &checkout).expect("checkout");
    assert!(!flag.exists(), "the guarded checkout ran the filter");
}

/// APFS refuses a file name that is not UTF-8, so only Linux can make one.
#[cfg(target_os = "linux")]
#[test]
fn a_submodule_path_that_is_not_utf8_keeps_the_worktree() {
    use std::os::unix::ffi::OsStrExt;
    let repo = Repo::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "filter");
    let wt = repo.add("fix");
    let name = std::ffi::OsStr::from_bytes(b"s\xff");
    let sub = wt.path.join(name);
    std::fs::create_dir(&sub).expect("mkdir");
    raw(&sub, &["init", "-q", "-b", "main"]);
    identify(&sub);
    commit(&sub, ".gitattributes", "*.txt filter=evil\n");
    commit(&sub, "s.txt", "s\n");
    let added = Command::new("git")
        .arg("add")
        .arg(name)
        .current_dir(&wt.path)
        .output()
        .expect("git");
    assert!(added.status.success());
    raw(&wt.path, &["commit", "-q", "-m", "gitlink"]);
    raw(
        &sub,
        &[
            "config",
            "filter.evil.clean",
            script.to_str().expect("utf8"),
        ],
    );
    let rewrite = || std::fs::write(sub.join("s.txt"), "s\n").expect("write");
    rewrite();
    raw(
        &wt.path,
        &["status", "--porcelain", "--ignore-submodules=none"],
    );
    assert!(flag.exists(), "plain git should run the filter");
    std::fs::remove_file(&flag).expect("rm");
    rewrite();
    let err = remove_worktree(&RealRunner, &repo.root, &wt).expect_err("kept");
    assert!(err.to_string().contains("not valid UTF-8"), "{err}");
    assert!(!flag.exists(), "crook ran the submodule's filter");
}

#[test]
fn a_submodule_whose_config_cannot_be_listed_fails_the_guard() {
    let repo = Repo::new();
    let sub = repo.root.join("lib");
    std::fs::create_dir(&sub).expect("mkdir");
    raw(&sub, &["init", "-q", "-b", "main"]);
    identify(&sub);
    commit(&sub, "s.txt", "s\n");
    raw(&repo.root, &["add", "lib"]);
    std::fs::remove_dir_all(sub.join(".git")).expect("rm");
    std::fs::write(sub.join(".git"), "garbage\n").expect("write");
    assert!(Guarded::new(&RealRunner, &repo.root).is_err());
}

#[test]
fn a_signed_stash_does_not_run_gpg_program() {
    let v = Vendor::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "gpg");
    let x = v.clone("x");
    std::fs::write(x.join("a.txt"), "changed\n").expect("write");
    raw(&x, &["stash", "-q"]);
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(&x)
            .output()
            .expect("git");
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).expect("utf8")
    };
    // Any junk in a `gpgsig` header is enough for git to start the verifier.
    let signed = git(&["cat-file", "commit", "stash"]).replacen(
        "\n\n",
        "\ngpgsig -----BEGIN PGP SIGNATURE-----\n junk\n -----END PGP SIGNATURE-----\n\n",
        1,
    );
    let object = scripts.path().join("commit");
    std::fs::write(&object, signed).expect("write");
    let path = object.to_str().expect("utf8");
    let id = git(&["hash-object", "-w", "-t", "commit", path]);
    git(&["stash", "clear"]);
    git(&["stash", "store", "-m", "signed", id.trim()]);
    git(&["config", "log.showSignature", "true"]);
    git(&["config", "gpg.program", script.to_str().expect("utf8")]);
    assert_tripwire_closed(&v, &flag, &|| {
        git(&["stash", "list"]);
    });
}

/// Whether the git on this machine has `--no-lazy-fetch` (2.45 and later).
fn git_has_no_lazy_fetch() -> bool {
    Command::new("git")
        .args(["--no-lazy-fetch", "version"])
        .output()
        .expect("git")
        .status
        .success()
}

#[test]
fn a_partial_clone_with_a_missing_object_does_not_fetch() {
    if !git_has_no_lazy_fetch() {
        return;
    }
    let v = Vendor::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let flag = scripts.path().join("ssh.ran");
    let script = scripts.path().join("ssh.sh");
    // It must exit at once: a script that reads its input would leave git waiting for an answer.
    std::fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\nexit 1\n", flag.display()),
    )
    .expect("write");
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    let x = v.clone("x");
    let tree = raw(&x, &["rev-parse", "HEAD^{tree}"]);
    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.url", "ssh://nowhere.invalid/x"),
        ("core.sshCommand", script.to_str().expect("utf8")),
    ] {
        raw(&x, &["config", key, value]);
    }
    let (dir, file) = tree.split_at(2);
    std::fs::remove_file(x.join(".git/objects").join(dir).join(file)).expect("a loose tree");
    assert_tripwire_closed(&v, &flag, &|| {
        // The fetch fails, and so does this `status`.
        let _ = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&x)
            .output();
    });
    let reasons = v.reasons();
    assert!(reasons[0].contains("could not be checked"), "{reasons:?}");
}

/// Answers the probe, the one call with no folder, with exit `code`; everything else is the real git.
struct Probed {
    code: i32,
    calls: Recording,
}

impl Runner for Probed {
    fn run(&self, cmd: Cmd, timeout: Duration) -> Result<Output, Error> {
        if cmd.cwd.is_none() {
            return Ok(Output {
                code: Some(self.code),
                stdout: String::new(),
                stderr: "unknown option: --no-lazy-fetch".to_string(),
            });
        }
        self.calls.run(cmd, timeout)
    }
}

#[test]
fn an_older_git_is_checked_without_no_lazy_fetch() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    let old = Probed {
        code: 129,
        calls: Recording(std::cell::RefCell::new(Vec::new())),
    };
    std::fs::write(wt.path.join("new.txt"), "x\n").expect("write");
    assert_eq!(
        remove_worktree(&old, &repo.root, &wt).expect("runs"),
        Removal::Kept(vec!["it has untracked files".to_string()])
    );
    std::fs::remove_file(wt.path.join("new.txt")).expect("rm");
    assert_eq!(
        remove_worktree(&old, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
    for call in old.calls.0.borrow().iter() {
        assert!(
            !call.args.iter().any(|a| a == "--no-lazy-fetch"),
            "{call:?}"
        );
    }
}

#[test]
fn a_probe_that_fails_another_way_keeps_the_worktree() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    let broken = Probed {
        code: 128,
        calls: Recording(std::cell::RefCell::new(Vec::new())),
    };
    assert!(remove_worktree(&broken, &repo.root, &wt).is_err());
    assert!(wt.path.exists());
}

#[test]
fn other_commands_that_config_names_do_not_run() {
    let v = Vendor::new();
    let scripts = tempfile::tempdir().expect("tempdir");
    let (script, flag) = tripwire(scripts.path(), "any");
    let s = script.to_str().expect("utf8");
    let hooks = scripts.path().join("hooks");
    std::fs::create_dir(&hooks).expect("mkdir");
    for hook in [
        "post-checkout",
        "reference-transaction",
        "pre-auto-gc",
        "post-index-change",
    ] {
        std::fs::copy(&script, hooks.join(hook)).expect("copy");
    }
    let included = scripts.path().join("inc.cfg");
    std::fs::write(&included, format!("[core]\n\tfsmonitor = {s}\n")).expect("write");
    let x = v.clone("x");
    std::fs::write(x.join("a.txt"), "changed\n").expect("write");
    for config in [&v.repo.root, &x] {
        for (k, val) in [
            ("core.hooksPath", hooks.to_str().expect("utf8")),
            ("diff.external", s),
            ("core.sshCommand", s),
            ("core.pager", s),
            ("core.editor", s),
            ("credential.helper", s),
            ("gpg.program", s),
            ("core.askPass", s),
            ("diff.td.textconv", s),
            ("include.path", included.to_str().expect("utf8")),
        ] {
            raw(config, &["config", k, val]);
        }
    }
    std::fs::write(
        PathBuf::from(raw(&x, &["rev-parse", "--absolute-git-dir"])).join("info/attributes"),
        "* diff=td\n",
    )
    .expect("write");
    let reasons = v.reasons();
    assert_eq!(reasons, [CHANGES]);
    assert!(!flag.exists(), "crook ran a command from the config");
}

#[test]
fn a_worktree_with_a_missing_git_file_is_not_trusted() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    std::fs::remove_file(wt.path.join(".git")).expect("remove");
    let reasons = kept(&repo, &wt);
    assert_eq!(reasons.len(), 1);
    assert!(reasons[0].contains("is not a git worktree"), "{reasons:?}");
    assert!(wt.path.exists());
}

/// Runs the real git and remembers every argv.
struct Recording(std::cell::RefCell<Vec<Cmd>>);

impl Runner for Recording {
    fn run(&self, cmd: Cmd, timeout: Duration) -> Result<Output, Error> {
        self.0.borrow_mut().push(cmd.clone());
        RealRunner.run(cmd, timeout)
    }
}

#[test]
fn removal_never_passes_force() {
    let repo = Repo::new();
    let wt = repo.add("fix");
    let runner = Recording(std::cell::RefCell::new(Vec::new()));
    assert_eq!(
        remove_worktree(&runner, &repo.root, &wt).expect("runs"),
        Removal::Removed
    );
    let calls = runner.0.borrow();
    let removes: Vec<_> = calls
        .iter()
        .filter(|c| {
            c.args
                .windows(2)
                .any(|w| w[0] == "worktree" && w[1] == "remove")
        })
        .collect();
    assert_eq!(removes.len(), 1);
    // Every call on the worktree or its repository carries the guards (ADR 0034). The probe for
    // `--no-lazy-fetch` is on neither.
    for call in calls.iter().filter(|c| c.cwd.is_some()) {
        assert!(
            call.args.iter().any(|a| a == "core.fsmonitor=false"),
            "{call:?}"
        );
    }
    for call in calls.iter() {
        assert!(
            !call
                .args
                .iter()
                .any(|a| a == "--force" || a == "-f" || a == "-ff"),
            "{call:?}"
        );
    }
    assert!(
        !calls.iter().any(|c| c.args.iter().any(|a| a == "branch")),
        "the branch is never touched"
    );
}

#[test]
fn delete_merged_branch_removes_an_empty_branch_and_keeps_one_with_work() {
    let repo = Repo::new();
    let empty = repo.add("empty");
    assert_eq!(
        remove_worktree(&RealRunner, &repo.root, &empty).expect("removes"),
        Removal::Removed
    );
    assert!(delete_merged_branch(&RealRunner, &repo.root, &empty.branch).expect("runs"));
    assert_eq!(raw(&repo.root, &["branch", "--list", "crook/*"]), "");

    let busy = repo.add("busy");
    commit(&busy.path, "b.txt", "work\n");
    // The worktree has to go first, since git will not delete a branch that is checked out.
    raw(
        &repo.root,
        &["worktree", "remove", busy.path.to_str().expect("utf8")],
    );
    assert!(!delete_merged_branch(&RealRunner, &repo.root, &busy.branch).expect("runs"));
    assert_eq!(
        raw(&repo.root, &["branch", "--list", "crook/*"]),
        "crook/demo/busy"
    );
}
