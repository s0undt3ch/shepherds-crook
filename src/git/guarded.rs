//! Git calls on a worktree or a nested repository, with the commands that git runs from configuration
//! turned off (ADR 0034).

use std::collections::BTreeSet;
use std::path::Path;

use super::{TIMEOUT, git_error};
use crate::Error;
use crate::run::{Cmd, Output, Runner};

/// Runs git on a tree whose config and attributes a child can write.
///
/// A child can set `core.fsmonitor`, or a `filter.<name>.clean` that a `.gitattributes` or
/// `.git/info/attributes` entry selects, and git then runs that command as the maintainer. Git has no
/// switch for the class, so every call carries `-c core.fsmonitor=false` and an empty override for each
/// filter command that the config of the folders involved names (not a submodule's own config).
/// `--no-optional-locks` keeps `status` from rewriting the index, which would run the
/// `post-index-change` hook.
pub struct Guarded<'a> {
    runner: &'a dyn Runner,
    prefix: Vec<String>,
}

const FSMONITOR_OFF: [&str; 3] = ["--no-optional-locks", "-c", "core.fsmonitor=false"];
const FILTER_COMMANDS: [&str; 3] = ["clean", "smudge", "process"];

impl<'a> Guarded<'a> {
    /// Reads the filters the repository at `cwd` defines, so each can be switched off by name.
    pub fn new(runner: &'a dyn Runner, cwd: &Path) -> Result<Self, Error> {
        Self::over(runner, &[cwd])
    }

    /// The union of the filters that each folder's repository config defines. A command run in one
    /// folder can start git in another (`git worktree remove` runs `status` in the worktree), whose
    /// per-worktree config and `includeIf` blocks can differ.
    pub fn over(runner: &'a dyn Runner, folders: &[&Path]) -> Result<Self, Error> {
        let mut filters = BTreeSet::new();
        for cwd in folders {
            let mut args: Vec<&str> = FSMONITOR_OFF.to_vec();
            args.extend(["config", "--list", "-z"]);
            let out = runner.run(Cmd::new("git").args(args.iter().copied()).cwd(cwd), TIMEOUT)?;
            if !out.is_success() {
                return Err(git_error(&args, out.stderr.trim()));
            }
            filters.extend(
                out.stdout
                    .split('\0')
                    .filter_map(|record| record.split('\n').next())
                    .filter_map(|key| key.strip_prefix("filter."))
                    .filter_map(|rest| rest.rsplit_once('.'))
                    .filter(|(_, var)| FILTER_COMMANDS.contains(&var.to_ascii_lowercase().as_str()))
                    .map(|(name, var)| format!("filter.{name}.{}=", var.to_ascii_lowercase())),
            );
        }
        let mut prefix: Vec<String> = FSMONITOR_OFF.iter().map(|a| (*a).to_string()).collect();
        for off in filters {
            prefix.push("-c".to_string());
            prefix.push(off);
        }
        Ok(Guarded { runner, prefix })
    }

    pub fn runner(&self) -> &'a dyn Runner {
        self.runner
    }

    pub fn run(&self, cwd: &Path, args: &[&str]) -> Result<Output, Error> {
        let cmd = Cmd::new("git")
            .args(
                self.prefix
                    .iter()
                    .map(String::as_str)
                    .chain(args.iter().copied()),
            )
            .cwd(cwd);
        self.runner.run(cmd, TIMEOUT)
    }

    /// Trimmed stdout; a non-zero exit is an error carrying git's message.
    pub fn ok(&self, cwd: &Path, args: &[&str]) -> Result<String, Error> {
        let out = self.run(cwd, args)?;
        if out.is_success() {
            return Ok(out.stdout.trim().to_string());
        }
        Err(git_error(args, out.stderr.trim()))
    }

    /// A question whose exit code is the answer: 0 is yes, 1 is no, anything else is an error.
    pub fn yes_no(&self, cwd: &Path, args: &[&str]) -> Result<bool, Error> {
        super::answer(self.run(cwd, args)?, args)
    }
}
