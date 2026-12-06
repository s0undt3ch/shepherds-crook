"""
Release utilities.
"""

from __future__ import annotations

import os
import re
from datetime import UTC
from datetime import datetime
from pathlib import Path
from typing import Final

from packaging.version import InvalidVersion
from packaging.version import Version

from toolr import Context
from toolr import command_group
from toolr.types import ResolvedPath
from toolr.utils.command import CommandError

# tools/release.py -> repo root (two parents up resolves the `tools/` directory).
REPO_ROOT = Path(__file__).resolve().parents[1]
PLUGIN_MANIFEST = REPO_ROOT / "plugin" / ".claude-plugin" / "plugin.json"

# v1's last commit (Q33). The changelog starts after it until a final release is tagged.
CHANGELOG_BASE = "714568f"

# What the plugin's version reads on `main` between releases (Q17); the release commit stamps the real one.
DEV_VERSION = "0.0.0-dev"

group = command_group("release", "Release utilities", docstring=__doc__)

# `packaging` alone also accepts `1.2`, `v1.2.3` and `1.2.3rc1`; a release names exactly one
# spelling, which is also the SemVer form Cargo and the `v<version>` tag use.
_RELEASE_VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-rc\.(0|[1-9]\d*))?")
# The tags git-cliff counts as releases (cliff.toml `tag_pattern`): final versions only.
_FINAL_TAG = re.compile(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
# The `version` line of Cargo.toml's `[package]` table: the first `version =` before the next table header.
_CARGO_VERSION = re.compile(
    r'(^\[package\][^\n]*\n(?:[^\[\n][^\n]*\n|\n)*?version\s*=\s*)"[^"\n]*"', re.MULTILINE
)
# The top-level `"version"` line of plugin.json. The file is flat, so the first match is the plugin's.
_PLUGIN_VERSION = re.compile(r'("version"\s*:\s*)"[^"\n]*"')


def _valid_release_version(version: str) -> bool:
    if not _RELEASE_VERSION.fullmatch(version):
        return False
    try:
        Version(version)
    except InvalidVersion:
        return False
    return True


# CI's dev versions, ported from ToolR's `tools/version.py` (D124).
# Built-in fallback for when there are no tags (e.g. brand-new repo).
_NOW: Final[datetime] = datetime.now(UTC)
TODAY_VERSION: Final[str] = f"{_NOW.year % 100}.{_NOW.month}.0"
# `git describe --match` glob for release tags. It also matches pre-release
# tags such as `v1.0.0-rc1`; the matched tag is parsed with `packaging`.
RELEASE_TAG_GLOB: Final[str] = "v[0-9]*.[0-9]*.[0-9]*"
# SemVer spellings for PEP 440's pre-release letters.
_CARGO_PRE_RELEASE: Final[dict[str, str]] = {"a": "alpha", "b": "beta", "rc": "rc"}


def _parse_release_version(raw: str) -> Version:
    """Parse a release tag's version: ``X.Y.Z`` with an optional pre-release, one leading ``v`` allowed.

    Raises:
        ValueError: Not a version Cargo's ``X.Y.Z[-pre]`` can hold, or not a release.
    """
    invalid = f"{raw!r} is not a valid version"
    stripped = raw.removeprefix("v")
    if not stripped[:1].isdigit():
        raise ValueError(invalid)
    try:
        version = Version(stripped)
    except InvalidVersion as exc:
        raise ValueError(invalid) from exc
    if (
        len(version.release) != 3
        or version.epoch
        or version.is_postrelease
        or version.is_devrelease
        or version.local is not None
    ):
        msg = f"{raw!r} is not a release version (expected X.Y.Z or X.Y.Z with a pre-release, e.g. 1.0.0-rc.1)"
        raise ValueError(msg)
    return version


def _cargo_version(version: Version) -> str:
    """Render ``version`` in the SemVer form ``Cargo.toml`` needs: ``1.0.0rc2.dev3`` is ``1.0.0-rc.2.dev.3``.

    The dev number is its own identifier: SemVer compares ``dev.100`` as a number, but ``dev100`` as text,
    below ``dev92``.
    """
    rendered = ".".join(str(part) for part in version.release)
    identifiers: list[str] = []
    if version.pre is not None:
        letter, number = version.pre
        identifiers += [_CARGO_PRE_RELEASE[letter], str(number)]
    if version.dev is not None:
        identifiers += ["dev", str(version.dev)]
    if identifiers:
        rendered += "-" + ".".join(identifiers)
    if version.local is not None:
        rendered += f"+{version.local}"
    return rendered


def _next_dev_version(tag: Version, count: int, sha: str | None = None) -> Version:
    """Return the dev version ``count`` commits after release ``tag``.

    After a final release ``X.Y.Z`` the dev version is ``X.Y.(Z+1).devN`` (Cargo form ``X.Y.(Z+1)-dev.N``);
    after a pre-release ``X.Y.Z{a,b,rc}K`` it is ``X.Y.Z{a,b,rc}(K+1).devN``.
    Either way it sorts above the tag and below the next release.
    """
    if tag.pre is not None:
        letter, number = tag.pre
        base = f"{tag.base_version}{letter}{number + 1}"
    else:
        major, minor, patch = tag.release
        base = f"{major}.{minor}.{patch + 1}"
    local = f"+g{sha}" if sha else ""
    return Version(f"{base}.dev{count}{local}")


def _git_output(ctx: Context, repo: Path, *args: str) -> tuple[int, str]:
    try:
        ret = ctx.run("git", "-C", str(repo), *args, capture_output=True, stream_output=False)
    except CommandError as exc:
        raise OSError(f"git {' '.join(args)} could not run: {exc}") from exc
    return ret.returncode, ret.stdout.read().strip()


def compute_dev_version(ctx: Context, repo: Path) -> str:
    """Compute the dev version from the latest release tag, in its Cargo form.

    Pull-request builds append the commit SHA as ``+g<sha>`` so concurrent PRs don't collide.

    Raises:
        ValueError: The latest tag is not a release version.
    """
    returncode, tag = _git_output(ctx, repo, "describe", "--tags", "--abbrev=0", "--match", RELEASE_TAG_GLOB)
    if returncode != 0 or not tag:
        # No matching tag in history — use the fallback base, counting every commit.
        _, count = _git_output(ctx, repo, "rev-list", "--count", "HEAD")
        return _cargo_version(_next_dev_version(Version(TODAY_VERSION), int(count or "0")))
    tag_version = _parse_release_version(tag)
    _, count = _git_output(ctx, repo, "rev-list", "--count", f"{tag}..HEAD")
    sha = None
    if os.environ.get("GITHUB_EVENT_NAME", "") == "pull_request":
        _, sha = _git_output(ctx, repo, "rev-parse", "--short", "HEAD")
    return _cargo_version(_next_dev_version(tag_version, int(count), sha))


def stamp_cargo_version(manifest: Path, version: str) -> None:
    """Write `version` into a Cargo.toml's `[package]` table, leaving the rest of the file as it was.

    `cargo set-version` refuses to go down (`0.1.0` to `0.1.0-rc.1` is a downgrade to it), and the first
    release is a pre-release of the version the crate already carries.

    Raises:
        ValueError: The file has no `[package]` version line to replace.
    """
    text = manifest.read_text(encoding="utf-8")
    stamped, count = _CARGO_VERSION.subn(lambda m: f'{m[1]}"{version}"', text, count=1)
    if count != 1:
        raise ValueError(f"{manifest} has no [package] version line")
    manifest.write_text(stamped, encoding="utf-8")


def stamp_plugin_version(manifest: Path, version: str) -> None:
    """Write `version` into a plugin.json, leaving the rest of the file as it was.

    Raises:
        ValueError: The file has no `version` line to replace.
    """
    text = manifest.read_text(encoding="utf-8")
    stamped, count = _PLUGIN_VERSION.subn(lambda m: f'{m[1]}"{version}"', text, count=1)
    if count != 1:
        raise ValueError(f'{manifest} has no "version" line')
    manifest.write_text(stamped, encoding="utf-8")


@group.command
def bump(
    ctx: Context,
    new_version: str | None = None,
    manifest: ResolvedPath | None = None,
    plugin_manifest: ResolvedPath | None = None,
) -> None:
    """
    Set the release version in Cargo.toml, Cargo.lock and the plugin's plugin.json.

    Fetches the locked dependencies, writes the `[package]` version in Cargo.toml, then runs
    `cargo update --workspace --offline` so Cargo.lock follows (it changes only the crate's own entry; the
    fetch is what lets it run offline on a cold cargo home), then stamps `version` in plugin.json. The mod has no
    version file: `crook setup` writes its marker from the binary's version (0019).

    Args:
        new_version: The release version: `X.Y.Z`, or `X.Y.Z-rc.N` for a pre-release. If omitted, a dev
            version is derived from the latest release tag, as ToolR does (CI, D124).
        manifest: The Cargo.toml to update. Defaults to the one in the repository root.
        plugin_manifest: The plugin.json to stamp. Defaults to `plugin/.claude-plugin/plugin.json`.
    """
    if new_version is None:
        try:
            version = compute_dev_version(ctx, REPO_ROOT if manifest is None else Path(manifest).parent)
        except ValueError as exc:
            ctx.error(str(exc), markup=False)
            ctx.exit(1)
    elif _valid_release_version(new_version):
        version = new_version
    else:
        ctx.error(
            f"{new_version!r} is not a release version: use X.Y.Z or X.Y.Z-rc.N, with no leading 'v'",
            markup=False,
        )
        ctx.exit(1)
    manifest_path = manifest or REPO_ROOT / "Cargo.toml"
    plugin_path = plugin_manifest or PLUGIN_MANIFEST
    # Check before touching anything, so a missing file leaves no half-bumped tree.
    for path in (manifest_path, plugin_path):
        if not path.is_file():
            ctx.error(f"{path} does not exist", markup=False)
            ctx.exit(1)
    for path, pattern in ((manifest_path, _CARGO_VERSION), (plugin_path, _PLUGIN_VERSION)):
        if not pattern.search(path.read_text(encoding="utf-8")):
            ctx.error(f"{path} has no version line to replace", markup=False)
            ctx.exit(1)
    # Before the stamp, while Cargo.lock still matches Cargo.toml: `--locked` would refuse it afterwards.
    ret = ctx.run("cargo", "fetch", "--locked", "--manifest-path", str(manifest_path))
    if ret.returncode != 0:
        ctx.error(f"cargo fetch failed with exit code {ret.returncode}")
        ctx.exit(ret.returncode)
    try:
        stamp_cargo_version(manifest_path, version)
    except ValueError as exc:
        ctx.error(str(exc), markup=False)
        ctx.exit(1)
    # Syncs Cargo.lock with the new version and touches no dependency.
    ret = ctx.run("cargo", "update", "--workspace", "--offline", "--manifest-path", str(manifest_path))
    if ret.returncode != 0:
        ctx.error(f"cargo update failed with exit code {ret.returncode}")
        ctx.exit(ret.returncode)
    stamp_plugin_version(plugin_path, version)
    ctx.print(version)


@group.command
def dev_stamp(ctx: Context, plugin_manifest: ResolvedPath | None = None) -> None:
    """
    Put plugin.json's `version` back to `0.0.0-dev`, for the commit after a release (Q17).

    `main` keeps the dev stamp: tests and a debug build read it, and a stamped plugin there would let a debug
    `crook setup` replace a released mod. The release commit is tagged first; this is the commit on top of it.

    Args:
        plugin_manifest: The plugin.json to stamp. Defaults to `plugin/.claude-plugin/plugin.json`.
    """
    plugin_path = plugin_manifest or PLUGIN_MANIFEST
    try:
        stamp_plugin_version(plugin_path, DEV_VERSION)
    except (OSError, ValueError) as exc:
        ctx.error(str(exc), markup=False)
        ctx.exit(1)
    ctx.print(DEV_VERSION)


def final_tags(ctx: Context, repo: Path) -> list[str]:
    """Final release tags (`vX.Y.Z`) that are ancestors of HEAD."""
    try:
        ret = ctx.run(
            "git", "-C", str(repo), "tag", "--list", "v*", "--merged", "HEAD", capture_output=True, stream_output=False
        )
    except CommandError as exc:
        raise RuntimeError(f"git tag could not run: {exc}") from exc
    if ret.returncode != 0:
        raise RuntimeError(f"git tag failed: {ret.stderr.read().strip() or ret.returncode}")
    return [t for t in ret.stdout.read().split() if _FINAL_TAG.fullmatch(t)]


@group.command
def changelog_range(ctx: Context, repo: ResolvedPath | None = None) -> None:
    """
    Print the commit range git-cliff must read for this release's notes, or nothing.

    Until a final `vX.Y.Z` tag exists, the range is `714568f..HEAD`, so v1's history stays out (Q33). That
    covers every pre-release too, as cliff.toml's `tag_pattern` ignores `-rc.N` tags. Once a final tag
    exists the output is empty, and git-cliff's `--unreleased` reads from that tag.

    Args:
        repo: The repository to look in. Defaults to this one.
    """
    root = repo or REPO_ROOT
    try:
        tags = final_tags(ctx, root)
    except RuntimeError as exc:
        ctx.error(str(exc), markup=False)
        ctx.exit(1)
    if not tags:
        ctx.print(f"{CHANGELOG_BASE}..HEAD", markup=False, highlight=False, emoji=False, soft_wrap=True)
