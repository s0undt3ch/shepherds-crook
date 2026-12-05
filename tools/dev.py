"""
Commands for working on crook from a clone.
"""

from __future__ import annotations

import os
import shutil
import tempfile
from pathlib import Path

from toolr import Context
from toolr import command_group
from toolr.utils.command import CommandError

from ._checks import report
from .ci import PACKSLIP_PROJECT
from .ci import stage_archive_folder
from .release import RELEASE_TAG_GLOB
from .release import compute_dev_version
from .release import stamp_plugin_version

group = command_group("dev", "Commands for working on crook from a clone", docstring=__doc__)

DEV_INSTALL = "dev-install"
MISE_TOOL = f"packslip:{PACKSLIP_PROJECT}"


def _abs_env(name: str) -> Path | None:
    value = os.environ.get(name, "")
    return Path(value) if value and Path(value).is_absolute() else None


def data_home() -> Path:
    """`${XDG_DATA_HOME:-~/.local/share}`, as crook reads it."""
    return _abs_env("XDG_DATA_HOME") or Path.home() / ".local" / "share"


def mise_shim() -> Path:
    """Where crook, its hooks and the mod look for the mise shim (ADR 0019)."""
    return (_abs_env("MISE_DATA_DIR") or data_home() / "mise") / "shims" / "crook"


def _output(ctx: Context, *cmdline: str, cwd: Path) -> tuple[int, str]:
    """Run a program quietly; its exit code and stdout, or -1 when it cannot start."""
    try:
        result = ctx.run(*cmdline, cwd=cwd, capture_output=True, stream_output=False)
    except CommandError as exc:
        report(ctx, DEV_INSTALL, f"{cmdline[0]} could not run: {exc}")
        return -1, ""
    out, err = result.stdout.read(), result.stderr.read()
    if result.returncode != 0:
        report(ctx, DEV_INSTALL, f"{' '.join(cmdline)} failed ({result.returncode}): {(out + err).strip()}")
    return result.returncode, out


def _step(ctx: Context, *cmdline: str, cwd: Path) -> int:
    """Run a program with its output shown; 0, or 1 with the failure reported."""
    try:
        code = ctx.run(*cmdline, cwd=cwd).returncode
    except CommandError as exc:
        return report(ctx, DEV_INSTALL, f"{cmdline[0]} could not run: {exc}")
    if code != 0:
        return report(ctx, DEV_INSTALL, f"{' '.join(cmdline)} failed ({code})")
    return 0


def _host_triple(ctx: Context, repo: Path) -> str | None:
    code, out = _output(ctx, "rustc", "-vV", cwd=repo)
    if code != 0:
        return None
    for line in out.splitlines():
        if line.startswith("host: "):
            return line.removeprefix("host: ").strip()
    report(ctx, DEV_INSTALL, "rustc -vV printed no host triple")
    return None


def _stage(ctx: Context, repo: Path, *, version: str, triple: str, dest: Path) -> int:
    """Stage the release-shaped folder, stamp its plugin version and put it at `dest`, replacing what is there."""
    with tempfile.TemporaryDirectory(prefix="crook-dev-install-") as tmp:
        try:
            staged = stage_archive_folder(
                ctx, repo, repo / "target" / "release" / "crook", Path(tmp), version=version, triple=triple
            )
            stamp_plugin_version(staged / "plugin" / ".claude-plugin" / "plugin.json", version)
        except (OSError, ValueError) as exc:
            return report(ctx, DEV_INSTALL, f"could not stage the install: {exc}")
        if dest.exists():
            shutil.rmtree(dest)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(staged, dest)
    return 0


@group.command
def install(ctx: Context) -> None:
    """Build crook from this clone and install it as mise would install a release.

    Builds a release binary, stages it with `plugin/` and `mod/` the way a release archive lays them
    out, and stamps the plugin with the dev version CI uses (one past the latest release tag, plus the
    commits since it). The folder goes in `${XDG_DATA_HOME:-~/.local/share}/crook/dev/<version>/`.

    mise then serves it as a version of the packslip tool, so the shim, the hooks and the mod find it
    where they find a release. `mise link` makes no shim until mise knows the packslip backend, so the
    release the version counts from is installed first, once (seen on mise 2026.12.2). Last come
    `crook setup` and `crook doctor`.

    Running it again at the same commit replaces that version's folder in place.
    """
    repo = Path(ctx.repo_root)
    home = Path.home()
    if shutil.which("mise") is None:
        ctx.exit(report(ctx, DEV_INSTALL, "mise is not on PATH; install it first"))

    code, tag = _output(ctx, "git", "describe", "--tags", "--abbrev=0", "--match", RELEASE_TAG_GLOB, cwd=repo)
    if code != 0 or not tag.strip():
        ctx.exit(report(ctx, DEV_INSTALL, "no release tag in this clone's history; run `git fetch --tags` first"))
    release = tag.strip().removeprefix("v")
    try:
        version = compute_dev_version(ctx, repo)
    except (OSError, ValueError) as exc:
        ctx.exit(report(ctx, DEV_INSTALL, f"could not work out the dev version: {exc}"))
    triple = _host_triple(ctx, repo)
    if triple is None:
        ctx.exit(1)
    ctx.info(f"{DEV_INSTALL}: crook {version} for {triple}")

    if code := _step(ctx, "cargo", "build", "--release", cwd=repo):
        ctx.exit(code)
    dest = data_home() / "crook" / "dev" / version
    if code := _stage(ctx, repo, version=version, triple=triple, dest=dest):
        ctx.exit(code)

    # Home, not the clone, so the repository's own mise.toml takes no part.
    for cmdline in (
        ("mise", "install", f"{MISE_TOOL}@{release}"),
        ("mise", "link", "--force", f"{MISE_TOOL}@{version}", str(dest)),
        ("mise", "use", "--global", f"{MISE_TOOL}@{version}"),
        ("mise", "reshim"),
    ):
        if code := _step(ctx, *cmdline, cwd=home):
            ctx.exit(code)
    shim = mise_shim()
    if not shim.is_file():
        ctx.exit(report(ctx, DEV_INSTALL, f"mise made no shim at {shim}, so the mod and the hooks cannot find crook"))

    if code := _step(ctx, str(shim), "setup", cwd=home):
        ctx.exit(code)
    if code := _step(ctx, str(shim), "doctor", cwd=home):
        ctx.exit(code)
    ctx.info(f"{DEV_INSTALL}: crook {version} is installed in {dest}")
