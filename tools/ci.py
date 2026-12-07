"""
CI checks for the repository.
"""

from __future__ import annotations

import fnmatch
import gzip
import hashlib
import json
import os
import re
import shutil
import tarfile
import tempfile
from pathlib import Path
from pathlib import PurePosixPath
from typing import NamedTuple

from toolr import Context
from toolr import command_group
from toolr.types import ResolvedPath
from toolr.utils.command import CommandError

from ._checks import report

group = command_group("ci", "CI checks for the repository", docstring=__doc__)

ARCHIVE_CHECK = "archive-check"
PACKSLIP_CHECK = "packslip-check"


PACKSLIP_PROJECT = "github.com/s0undt3ch/shepherds-crook"
PACKSLIP_SOURCE_REPO = "https://github.com/s0undt3ch/shepherds-crook"
PACKSLIP_COMPLETION_SHELLS = ["bash", "zsh", "fish"]

# `X.Y.Z` or `X.Y.Z-<pre>`; CI archives use `0.0.0-ci`.
ARCHIVE_VERSION = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")
ARCHIVE_TRIPLE = re.compile(r"^[A-Za-z0-9_.]+(?:-[A-Za-z0-9_.]+)+$")
# What an archive must hold below its one top folder (0019).
ARCHIVE_FILES = ("crook", "plugin/.claude-plugin/plugin.json", "mod/mod.json")
# Folders under the archive's top folder that never ship: the plugin's eval suite spends model credit and is
# not part of the install (plan, M5).
ARCHIVE_EXCLUDED = ("plugin/evals",)
# Files that a build, herdr-app or an editor leaves behind. An archive carries only what git tracks under
# `plugin/` and `mod/`, and `archive-check` rejects these names even when someone tracked one.
ARCHIVE_JUNK = (
    ".DS_Store",
    "__pycache__",
    "node_modules",
    "gpui-kit.d.ts",
    "jsconfig.json",
    "*.pyc",
    "*~",
    "*.orig",
    "*.rej",
    "*.swp",
    "*.swo",
    "*.bak",
)


class Target(NamedTuple):
    """One release archive: the Rust target triple and the runner that builds it natively."""

    triple: str
    runner: str
    # False keeps a slow-queue runner off pull requests. Pushes to main and releases always build
    # and smoke every target.
    on_prs: bool = True
    # True for a target built on a macOS runner: a pull request builds it only when `_run_macos` says so.
    macos: bool = False


# Q31: Linux (musl) and macOS, each on x86_64 and aarch64.
TARGETS = (
    Target("x86_64-unknown-linux-musl", "ubuntu-latest"),
    Target("aarch64-unknown-linux-musl", "ubuntu-24.04-arm"),
    Target("aarch64-apple-darwin", "macos-15", macos=True),
    Target("x86_64-apple-darwin", "macos-15-intel", on_prs=False, macos=True),
)


# A pull request that changes one of these runs the macOS jobs (see `_run_macos`). Anything that changes what
# the Rust build or the Rust tests compile or read, or how CI runs them.
RUST_FILE_NAMES = frozenset(
    {"Cargo.toml", "Cargo.lock", "build.rs", "clippy.toml", "mise.toml", "mise.lock", "mise.ci.toml", "mise.ci.lock"}
)
RUST_FILE_GLOBS = ("*.rs", "rust-toolchain*")
RUST_PATH_PREFIXES = (
    ".cargo/",
    ".config/nextest.toml",
    # The tests read the plugin, the mod and the schemas through CARGO_MANIFEST_DIR, and
    # `src/launch/tests.rs` includes `plugin/evals/_lib/crook-stub.sh`.
    "plugin/",
    "mod/",
    "schema/",
    "tests/fixtures/",
    "tests/common/",
    # The smoke jobs run it on every platform, macOS bash 3.2 included.
    "scripts/smoke-archive.sh",
)
FULL_BUILD_LABEL = "ci:full-build"


def _is_rust_path(path: str) -> bool:
    """True when a change to `path` can change a Rust build or test result."""
    name = PurePosixPath(path).name
    return (
        name in RUST_FILE_NAMES
        or any(fnmatch.fnmatchcase(name, glob) for glob in RUST_FILE_GLOBS)
        or any(path.startswith(prefix) for prefix in RUST_PATH_PREFIXES)
    )


def _pr_payload() -> dict[str, object]:
    """The `pull_request` object of the GitHub event payload (`GITHUB_EVENT_PATH`), or `{}` when unreadable."""
    event_path = os.environ.get("GITHUB_EVENT_PATH")
    if not event_path:
        return {}
    try:
        event = json.loads(Path(event_path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    pr = event.get("pull_request") if isinstance(event, dict) else None
    return pr if isinstance(pr, dict) else {}


def _pr_labels(pr: dict[str, object]) -> set[str]:
    labels = pr.get("labels")
    if not isinstance(labels, list):
        return set()
    return {label.get("name", "") for label in labels if isinstance(label, dict)}


def _pr_changed_paths(ctx: Context, pr: dict[str, object]) -> list[str] | None:
    """The paths the pull request changes from the merge base, or `None` when they can't be listed."""
    shas = []
    for side in ("base", "head"):
        ref = pr.get(side)
        sha = ref.get("sha") if isinstance(ref, dict) else None
        if not sha:
            return None
        shas.append(sha)
    try:
        done = ctx.run(
            "git",
            "diff",
            "--name-only",
            # Without it a rename out of a Rust path lists only the new name.
            "--no-renames",
            "-z",
            f"{shas[0]}...{shas[1]}",
            capture_output=True,
            stream_output=False,
        )
    except CommandError:
        return None
    if done.returncode != 0:
        return None
    return [name for name in done.stdout.read().split("\0") if name]


def _run_macos(ctx: Context) -> tuple[bool, str]:
    """Whether this run includes the macOS jobs, and why.

    True on every event but a pull request. On a pull request it is true when the pull request carries the
    `ci:full-build` label, or changes a file that `RUST_FILE_NAMES`, `RUST_FILE_GLOBS` or `RUST_PATH_PREFIXES`
    names, or when the changed files can't be listed: a wrong skip hides breakage, a wrong run only costs
    runner minutes.
    """
    if os.environ.get("GITHUB_EVENT_NAME") != "pull_request":
        return True, "not a pull request"
    pr = _pr_payload()
    if FULL_BUILD_LABEL in _pr_labels(pr):
        return True, f"the pull request carries the {FULL_BUILD_LABEL} label"
    paths = _pr_changed_paths(ctx, pr)
    if paths is None:
        return True, "the pull request's changed files can't be listed"
    for path in paths:
        if _is_rust_path(path):
            return True, f"the pull request changes Rust files, for example {path}"
    return False, "no Rust file changed"


@group.command
def targets(ctx: Context) -> None:
    """Print the build targets as JSON, and set the `targets` and `run-macos` step outputs.

    The one list the CI and release builds, and their smoke jobs, all read, and the one place that decides
    whether the macOS jobs run (see `_run_macos`). On a pull request (`GITHUB_EVENT_NAME=pull_request`) the
    list leaves out the targets marked `on_prs=False`, and the macOS ones when macOS does not run. The JSON
    goes to stdout as one plain line, so it can be piped; the reason goes to the job's step summary.
    """
    pull_request = os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
    run_macos, reason = _run_macos(ctx)
    payload = json.dumps(
        [
            {"triple": t.triple, "runner": t.runner}
            for t in TARGETS
            if not pull_request or (t.on_prs and (run_macos or not t.macos))
        ],
        separators=(",", ":"),
    )
    flag = "true" if run_macos else "false"
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with Path(output).open("a", encoding="utf-8") as fh:
            fh.write(f"targets={payload}\nrun-macos={flag}\n")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with Path(summary).open("a", encoding="utf-8") as fh:
            fh.write(f"macOS jobs: `{flag}` ({reason})\n")
    ctx.print(payload, markup=False, highlight=False, emoji=False, soft_wrap=True)


def stage_archive_folder(ctx: Context, root: Path, binary: Path, out: Path, *, version: str, triple: str) -> Path:
    """Write `crook-<version>-<triple>/` under `out`: the binary, `plugin/`, `mod/` and the top-level docs.

    Raises:
        ValueError: A bad version or triple, or a source file or folder that is missing.
    """
    if not ARCHIVE_VERSION.match(version):
        raise ValueError(f"version {version!r} is not X.Y.Z or X.Y.Z-<pre>")
    if not ARCHIVE_TRIPLE.match(triple):
        raise ValueError(f"target triple {triple!r} is not a Rust target triple")
    if not binary.is_file():
        raise ValueError(f"the binary {binary} does not exist")
    for rel in ("plugin/.claude-plugin/plugin.json", "mod/mod.json", "LICENSE", "README.md"):
        if not (root / rel).is_file():
            raise ValueError(f"{root / rel} does not exist")
    tracked = _tracked_files(ctx, root)
    folder = out / f"crook-{version}-{triple}"
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    shutil.copy2(binary, folder / "crook")
    (folder / "crook").chmod(0o755)
    for rel in tracked:
        source = root / rel
        if source.is_symlink():
            raise ValueError(f"{rel} is a symbolic link; an archive never carries one")
        if not source.is_file():
            raise ValueError(f"{rel} is tracked by git but is not a file in the working tree")
        target = folder / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    for rel in ("plugin/.claude-plugin/plugin.json", "mod/mod.json"):
        if not (folder / rel).is_file():
            raise ValueError(f"{rel} is not tracked by git, so it would not ship")
    for name in ("LICENSE", "README.md", "CHANGELOG.md"):
        if (root / name).is_file():
            shutil.copy2(root / name, folder / name)
    return folder


def _tracked_files(ctx: Context, root: Path) -> list[str]:
    """The files git tracks (index included) under `plugin/` and `mod/`, minus `ARCHIVE_EXCLUDED`."""
    try:
        done = ctx.run(
            "git", "ls-files", "-z", "--cached", "--", "plugin", "mod", cwd=root, capture_output=True, stream_output=False
        )
    except CommandError as exc:
        raise ValueError(f"cannot list the files git tracks in {root}: {exc}") from exc
    if done.returncode != 0:
        raise ValueError(f"cannot list the files git tracks in {root}: {done.stderr.read().strip() or done.returncode}")
    names = (name for name in done.stdout.read().split("\0") if name)
    return sorted(name for name in names if not _is_excluded(name))


def _is_excluded(rel: str) -> bool:
    """True for a path inside a folder that an archive never carries (`ARCHIVE_EXCLUDED`)."""
    return any(rel == folder or rel.startswith(f"{folder}/") for folder in ARCHIVE_EXCLUDED)


def _archive_mtime(ctx: Context, root: Path) -> int:
    """`SOURCE_DATE_EPOCH` when set, else the time of the last commit, else 0."""
    given = os.environ.get("SOURCE_DATE_EPOCH", "")
    if given.isdigit():
        return int(given)
    try:
        done = ctx.run("git", "log", "-1", "--format=%ct", cwd=root, capture_output=True, stream_output=False)
        return int(done.stdout.read().strip()) if done.returncode == 0 else 0
    except (CommandError, ValueError):
        return 0


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def pack_archive(folder: Path, dist: Path, *, mtime: int = 0) -> Path:
    """Write `<folder name>.tar.gz` and its `.sha256` (`<hex>  <name>`) into `dist`; return the tarball.

    The bytes depend only on the folder's contents and `mtime`: members are sorted, owners are cleared and
    every member and the gzip header carry `mtime`.
    """
    dist.mkdir(parents=True, exist_ok=True)
    tarball = dist / f"{folder.name}.tar.gz"

    def _owner(info: tarfile.TarInfo) -> tarfile.TarInfo:
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        info.mtime = mtime
        return info

    with (
        tarball.open("wb") as raw,
        gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=mtime) as gz,
        tarfile.open(fileobj=gz, mode="w") as tf,
    ):
        tf.add(folder, arcname=folder.name, filter=_owner)
    tarball.with_name(f"{tarball.name}.sha256").write_text(f"{_sha256(tarball)}  {tarball.name}\n", encoding="utf-8")
    return tarball


@group.command
def stage_archive(
    ctx: Context,
    triple: str,
    version: str,
    *,
    binary: ResolvedPath | None = None,
    out: str | None = None,
    dist: str | None = None,
) -> None:
    """Stage one release archive: `crook-<version>-<triple>/` holding `crook`, `plugin/` and `mod/`.

    `plugin/` and `mod/` hold only the files git tracks there, so a working tree's stray files and links
    never ship. The tarball is reproducible: its times come from `SOURCE_DATE_EPOCH`, else the last commit.
    The folder also gets `LICENSE`, `README.md` and `CHANGELOG.md` when present. The CI build and the
    e2e harness both stage through this command, so the layout (0019) has one source. mise strips a lone
    top folder, so `plugin/` and `mod/` land next to `crook` once installed.

    Args:
        triple: The Rust target triple, as in `toolr ci targets`.
        version: The version named in the folder and the archive. It does not change the binary.
        binary: The built `crook`. Defaults to `target/<triple>/release/crook` in the repository.
        out: The folder that receives `crook-<version>-<triple>/`. Defaults to `stage` in the repository.
        dist: When given, also write `crook-<version>-<triple>.tar.gz` and its `.sha256` here.
    """
    root = Path(ctx.repo_root)
    binary_path = Path(binary) if binary is not None else root / "target" / triple / "release" / "crook"
    out_path = Path(out) if out is not None else root / "stage"
    try:
        folder = stage_archive_folder(ctx, root, binary_path, out_path, version=version, triple=triple)
    except ValueError as exc:
        ctx.error(f"stage-archive: {exc}", markup=False)
        ctx.exit(1)
    ctx.info(f"stage-archive: staged {folder}")
    if dist is not None:
        tarball = pack_archive(folder, Path(dist), mtime=_archive_mtime(ctx, root))
        ctx.info(f"stage-archive: wrote {tarball}")


def check_archive(ctx: Context, tarball: Path) -> int:
    """Check one release tarball's layout (0019), reporting each problem as it is found.

    The tarball must have exactly one top folder, named as the tarball is, holding an executable `crook`,
    `plugin/.claude-plugin/plugin.json` and `mod/mod.json`; no member may leave that folder, be a link or
    be a file git would not ship.

    Returns:
        0 when the tarball is good, 1 when a problem was reported.
    """
    stem = tarball.name.removesuffix(".tar.gz")

    def fail(message: str) -> int:
        return report(ctx, ARCHIVE_CHECK, f"{tarball.name}: {message}")

    try:
        with tarfile.open(tarball, "r:gz") as tf:
            members = tf.getmembers()
    except (tarfile.TarError, OSError) as exc:
        return fail(f"cannot read the tarball: {exc}")
    code = 0
    files: dict[str, tarfile.TarInfo] = {}
    tops: set[str] = set()
    for member in members:
        path = PurePosixPath(member.name)
        parts = [part for part in path.parts if part != "."]
        if path.is_absolute() or ".." in parts:
            code |= fail(f"member {member.name!r} leaves the archive folder")
            continue
        if not parts:
            continue
        tops.add(parts[0])
        if not (member.isfile() or member.isdir()):
            code |= fail(f"member {member.name!r} is a link or a special file")
            continue
        if any(fnmatch.fnmatch(part, pattern) for part in parts[1:] for pattern in ARCHIVE_JUNK):
            code |= fail(f"member {member.name!r} is a stray file that git would not ship")
        if _is_excluded("/".join(parts[1:])):
            code |= fail(f"member {member.name!r} is in a folder an archive never carries")
        if len(parts) > 1 and member.isfile():
            files["/".join(parts[1:])] = member
    if len(tops) != 1:
        return code | fail(f"expected one top folder, found {sorted(tops) or 'none'}")
    (top,) = tops
    if top != stem:
        code |= fail(f"the top folder is {top!r}, expected {stem!r}")
    for rel in ARCHIVE_FILES:
        if rel not in files:
            code |= fail(f"{top}/{rel} is missing")
    if "crook" in files and not files["crook"].mode & 0o111:
        code |= fail(f"{top}/crook is not executable")
    return code


def _tarballs(ctx: Context, check: str, archive_dir: Path) -> list[Path]:
    if not archive_dir.is_dir():
        ctx.error(f"{check}: archives failed: {archive_dir} is not a directory", markup=False)
        ctx.exit(1)
    found = sorted(p for p in archive_dir.iterdir() if p.is_file() and p.name.endswith(".tar.gz"))
    if not found:
        ctx.error(f"{check}: archives failed: no *.tar.gz files found in {archive_dir}", markup=False)
        ctx.exit(1)
    return found


@group.command
def archive_check(ctx: Context, archive_dir: ResolvedPath) -> None:
    """Check each release tarball's layout: one top folder with `crook`, `plugin/` and `mod/` (0019).

    Each tarball needs a `.sha256` file that matches it, and no member may be a link or a stray file.

    Args:
        archive_dir: Directory holding the `*.tar.gz` release archives.
    """
    tarballs = _tarballs(ctx, ARCHIVE_CHECK, Path(archive_dir))
    code = 0
    for tarball in tarballs:
        code |= check_archive(ctx, tarball)
        sidecar = tarball.with_name(f"{tarball.name}.sha256")
        if not sidecar.is_file():
            code |= report(ctx, ARCHIVE_CHECK, f"{sidecar.name}: is missing")
        elif sidecar.read_text(encoding="utf-8").strip() != f"{_sha256(tarball)}  {tarball.name}":
            code |= report(ctx, ARCHIVE_CHECK, f"{sidecar.name}: does not match {tarball.name}")
    if code:
        ctx.exit(code)
    ctx.info(f"{ARCHIVE_CHECK}: ok ({len(tarballs)} archives)")


def _bin_path(entry: object) -> object:
    return entry.get("path") if isinstance(entry, dict) else entry


def _packslip_fail(ctx: Context, check: str, detail: str) -> int:
    return report(ctx, PACKSLIP_CHECK, f"{check} failed: {detail}")


def _check_packslip_statement(ctx: Context, statement: object) -> int:
    """Check a `packslip show` statement against what a crook release must ship.

    Every failed assertion is reported, in check order.

    Args:
        ctx: The command context, which receives the reports.
        statement: The parsed `packslip show` JSON.

    Returns:
        0 when the statement passes, 1 when an assertion failed.
    """
    predicate = (statement.get("predicate") or {}) if isinstance(statement, dict) else None
    if not isinstance(predicate, dict):
        return _packslip_fail(ctx, "statement shape", "statement has no predicate object")
    artifacts = predicate.get("artifacts") or []
    resources = predicate.get("resources") or []
    code = 0
    for key, entries in (("artifacts", artifacts), ("resources", resources)):
        if not isinstance(entries, list) or not all(isinstance(e, dict) for e in entries):
            code |= _packslip_fail(ctx, "statement shape", f"predicate.{key} is not a list of objects")
    if code:
        return code

    if not artifacts:
        code |= _packslip_fail(ctx, "artifacts", "statement lists no artifacts")

    for artifact in artifacts:
        name = artifact.get("name")
        bins = artifact.get("bin") or []
        if not isinstance(bins, list):
            code |= _packslip_fail(ctx, "artifact bin entries", f"{name}: bin is not a list")
            continue
        if len(bins) != 1:
            code |= _packslip_fail(
                ctx, "artifact bin entries", f"{name}: expected exactly one bin entry, got {len(bins)}"
            )
            continue
        path = _bin_path(bins[0])
        if not (isinstance(path, str) and path.endswith("/crook")):
            code |= _packslip_fail(ctx, "artifact bin entries", f"{name}: bin entry {path} does not end in /crook")

    for artifact in artifacts:
        if artifact.get("os") == "linux" and artifact.get("libc") != "musl":
            code |= _packslip_fail(
                ctx,
                "linux libc",
                f"{artifact.get('name')}: os=linux but libc={artifact.get('libc') or 'null'} (expected musl)",
            )

    # packslip installs skills user-wide, so a skill here would load in sessions crook did not start
    # (0019). The plugin's skills ship inside `plugin/`, which Claude Code loads per session.
    skills = sorted(str(r.get("name")) for r in resources if r.get("kind") == "skill")
    if skills:
        code |= _packslip_fail(
            ctx,
            "skill resources",
            f"statement lists skill resources ({' '.join(skills)}); packslip would install "
            "them user-wide, so they must ship inside plugin/ instead",
        )

    if not any(r.get("kind") == "completion" and r.get("shells") == PACKSLIP_COMPLETION_SHELLS for r in resources):
        code |= _packslip_fail(
            ctx,
            "completion resource",
            f"no completion resource with shells == {json.dumps(PACKSLIP_COMPLETION_SHELLS)} found",
        )

    return code


def _as_text(data: str | bytes) -> str:
    return data.decode(errors="replace") if isinstance(data, bytes) else data


def _packslip_run(ctx: Context, check: str, *cmdline: str) -> str:
    ret = ctx.run(*cmdline, capture_output=True, stream_output=False)
    stdout = _as_text(ret.stdout.read())
    if ret.returncode != 0:
        stderr = _as_text(ret.stderr.read())
        output = "\n".join(part for part in (stdout.rstrip(), stderr.rstrip()) if part)
        _packslip_fail(ctx, check, output)
        ctx.exit(1)
    return stdout


@group.command
def packslip_check(
    ctx: Context,
    archive_dir: ResolvedPath,
    packslip: ResolvedPath | None = None,
    manifest: ResolvedPath | None = None,
) -> None:
    """Sign a throwaway packslip bundle from the built archives, then verify it.

    Catches drift between `.github/packslip.toml` and the release archives before release day: every
    archive has exactly one `crook` binary, Linux archives are musl, no skill resources are listed, and
    the completion resource covers bash, zsh and fish. The bundle is signed with an ephemeral key and
    never logged.

    Args:
        archive_dir: Directory holding the `*.tar.gz` release archives.
        packslip: Path to the packslip CLI. Defaults to `packslip` on `PATH`.
        manifest: The packslip manifest. Defaults to `.github/packslip.toml` in the repository root.
    """
    archives = [str(p) for p in _tarballs(ctx, PACKSLIP_CHECK, Path(archive_dir))]

    if packslip is None:
        packslip_bin = ctx.which("packslip")
        if packslip_bin is None:
            _packslip_fail(ctx, "packslip", "packslip not found on PATH")
            ctx.exit(1)
    elif packslip.is_file():
        packslip_bin = str(packslip)
    else:
        _packslip_fail(ctx, "packslip", f"{packslip} is not a file")
        ctx.exit(1)

    manifest_path = manifest if manifest is not None else ctx.repo_root / ".github" / "packslip.toml"
    if not manifest_path.is_file():
        _packslip_fail(ctx, "manifest", f"{manifest_path} not found")
        ctx.exit(1)

    commit = _packslip_run(ctx, "git rev-parse HEAD", "git", "-C", str(ctx.repo_root), "rev-parse", "HEAD").strip()

    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "k"
        out = Path(tmp) / "out"
        _packslip_run(ctx, "packslip keygen", packslip_bin, "keygen", "-o", str(key))
        _packslip_run(
            ctx,
            "packslip create",
            packslip_bin,
            "create",
            "--manifest",
            str(manifest_path),
            "--key",
            str(key),
            "--no-log",
            "--out",
            str(out),
            "--project",
            PACKSLIP_PROJECT,
            "--version",
            "0.0.0-ci",
            "--commit",
            commit,
            "--source-repo",
            PACKSLIP_SOURCE_REPO,
            *archives,
        )
        bundle = out / "packslip.sigstore.json"
        if not bundle.is_file():
            _packslip_fail(ctx, "packslip create", f"expected bundle at {bundle}, none produced")
            ctx.exit(1)
        artifact_args = [arg for archive in archives for arg in ("--artifact", archive)]
        _packslip_run(
            ctx,
            "packslip verify",
            packslip_bin,
            "verify",
            str(bundle),
            "--pubkey",
            f"{key}.pub",
            "--allow-unlogged",
            *artifact_args,
        )
        show_out = _packslip_run(ctx, "packslip show", packslip_bin, "show", str(bundle))

    try:
        statement = json.loads(show_out)
    except json.JSONDecodeError as exc:
        _packslip_fail(ctx, "packslip show", f"output is not JSON: {exc}")
        ctx.exit(1)

    code = _check_packslip_statement(ctx, statement)
    if code:
        ctx.exit(code)
    ctx.print(f"{PACKSLIP_CHECK}: ok")
