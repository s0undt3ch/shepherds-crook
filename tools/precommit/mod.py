"""
Pre-commit hook commands that check the herdr mod.
"""

from __future__ import annotations

import os
import re
import shutil
import tempfile
from pathlib import Path

from toolr import Context
from toolr.utils.command import CommandError
from toolr.utils.command import CommandTimeoutError

from .._checks import load_json
from .._checks import report
from ._common import group

MOD_CHECK = "mod-check"
MOD_HERDR_CHECK = "mod-herdr-check"
MOD_SYNTAX = "mod-syntax"
MOD_AST_GREP = "mod-ast-grep"
AST_GREP_TEST = "ast-grep-test"
AST_GREP_CONFIG = "tools/ast-grep/sgconfig.yml"

# The mod (mod plan M1.3, Q34). `mod.json` fields the mod plan names; `overlay` is a dialog with a size.
MOD_FIELDS = {"place": str, "title": str, "overlay": dict, "palette": list}
MOD_OVERLAY_FIELDS = {"kind": str, "width": int, "height": int}
MOD_PALETTE_FIELDS = {"title": str, "command": str, "args": dict, "words": str}
# Element ids the first view must render, read from `herdr-app check --print-spec`.
MOD_SPEC_IDS = ("crook-root", "crook-new")


def _is_number(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _check_mod_json(ctx: Context, mod: Path) -> int:
    """`mod.json` parses and carries the fields the mod plan names, with the right types."""
    path = mod / "mod.json"
    data, code = load_json(ctx, MOD_CHECK, path)
    if data is None:
        return code
    if not isinstance(data, dict):
        return report(ctx, MOD_CHECK, f"{path}: must be a JSON object")

    def fields(where: str, obj: dict, spec: dict[str, type]) -> int:
        problems = 0
        for key, kind in spec.items():
            if key not in obj:
                problems |= report(ctx, MOD_CHECK, f"{path}: {where} is missing `{key}`")
            elif kind is int and not _is_number(obj[key]) or kind is not int and not isinstance(obj[key], kind):
                problems |= report(ctx, MOD_CHECK, f"{path}: {where}.{key} must be a {kind.__name__}")
        return problems

    code |= fields("the file", data, MOD_FIELDS)
    if isinstance(data.get("overlay"), dict):
        code |= fields("overlay", data["overlay"], MOD_OVERLAY_FIELDS)
    palette = data.get("palette")
    if isinstance(palette, list):
        if not palette:
            code |= report(ctx, MOD_CHECK, f"{path}: palette must not be empty")
        for index, entry in enumerate(palette):
            if isinstance(entry, dict):
                code |= fields(f"palette[{index}]", entry, MOD_PALETTE_FIELDS)
            else:
                code |= report(ctx, MOD_CHECK, f"{path}: palette[{index}] must be an object")
    return code


def _mod_scripts(mod: Path) -> list[Path]:
    """Every `.js` and `.mjs` file under the mod folder."""
    return sorted(p for pattern in ("*.js", "*.mjs") for p in mod.rglob(pattern) if "node_modules" not in p.parts)


def _check_mod_files(ctx: Context, mod: Path) -> int:
    """The scripts are there, and `lib.js` among them: the mod-syntax and mod-ast-grep hooks check their content."""
    code = 0
    if not _mod_scripts(mod):
        code |= report(ctx, MOD_CHECK, f"{mod}: no .js files")
    if not (mod / "lib.js").is_file():
        code |= report(ctx, MOD_CHECK, f"{mod / 'lib.js'}: missing, so the shim script cannot be checked")
    return code


def check_mod(ctx: Context, mod: Path) -> int:
    """Run the static checks on a mod folder, reporting each problem as it is found.

    Returns:
        0 when the mod is good, 1 when a problem was reported.
    """
    if not mod.is_dir():
        return report(ctx, MOD_CHECK, f"{mod}: not a folder")
    return _check_mod_json(ctx, mod) | _check_mod_files(ctx, mod)


@group.command
def mod_check(ctx: Context, *, mod_dir: str = "mod") -> None:
    """Check the herdr mod's files without herdr-app: `mod.json`'s shape, and that the scripts are there.

    Checks that `mod.json` holds `place`, `title`, an `overlay` with `kind`, `width` and `height`, and a
    non-empty `palette` whose entries hold `title`, `command`, `args` and `words`, and that `lib.js` and at
    least one script exist. The scripts' syntax and the crook shim rules are prek hooks (`mod-syntax`,
    `mod-ast-grep`).

    Args:
        mod_dir: The mod folder, relative to the repository root.
    """
    code = check_mod(ctx, Path(ctx.repo_root) / mod_dir)
    if code:
        ctx.exit(code)
    ctx.info(f"{MOD_CHECK}: ok")


def herdr_app_check(ctx: Context, mod: Path, herdr_app: str) -> int:
    """Run `herdr-app check` on a temporary copy of the mod and look for the required element ids."""
    with tempfile.TemporaryDirectory(prefix="crook-mod-check-") as tmp:
        copy = Path(tmp) / "mod"
        shutil.copytree(mod, copy, ignore=shutil.ignore_patterns("gpui-kit.d.ts", "jsconfig.json"))
        # A throwaway app home, so the check never reads or writes the real one.
        # herdr-app also keeps per-folder state under the home and XDG folders, so all of them move.
        home = Path(tmp) / "home"
        env = {
            **os.environ,
            "HERDR_APP_HOME": str(home / "app"),
            "HOME": str(home),
            "XDG_DATA_HOME": str(home / "data"),
            "XDG_CONFIG_HOME": str(home / "config"),
            "XDG_CACHE_HOME": str(home / "cache"),
        }
        home.mkdir()
        stdout = ""
        for args in (["check", str(copy)], ["check", str(copy), "--print-spec"]):
            try:
                result = ctx.run(herdr_app, *args, capture_output=True, stream_output=False, env=env, timeout_secs=30)
            except CommandTimeoutError:
                return report(ctx, MOD_HERDR_CHECK, f"herdr-app {args[0]} timed out")
            except CommandError as exc:
                return report(ctx, MOD_HERDR_CHECK, f"herdr-app {args[0]} failed: {exc}")
            stdout, stderr = result.stdout.read(), result.stderr.read()
            if result.returncode != 0:
                tail = (stdout + stderr).strip()
                return report(ctx, MOD_HERDR_CHECK, f"herdr-app {args[0]} failed ({result.returncode}): {tail}")
        code = 0
        for element in MOD_SPEC_IDS:
            if re.search(rf':id\[Str\("{re.escape(element)}"\)\]', stdout) is None:
                code |= report(ctx, MOD_HERDR_CHECK, f"--print-spec does not show the element id {element}")
    return code


@group.command
def mod_herdr_check(ctx: Context, *, mod_dir: str = "mod") -> None:
    """Load the mod once with `herdr-app check`, on a temporary copy, and look for its element ids.

    `herdr-app check` writes `gpui-kit.d.ts` and `jsconfig.json` into the folder it checks, so the copy is
    checked and `mod/` itself is never touched. Skips with a message, and exit 0, when `herdr-app` is not on
    `PATH` (CI, which cannot install it: Q34).

    Args:
        mod_dir: The mod folder, relative to the repository root.
    """
    herdr_app = shutil.which("herdr-app")
    if herdr_app is None:
        ctx.info(f"{MOD_HERDR_CHECK}: herdr-app is not installed, skipping")
        return
    code = herdr_app_check(ctx, Path(ctx.repo_root) / mod_dir, herdr_app)
    if code:
        ctx.exit(code)
    ctx.info(f"{MOD_HERDR_CHECK}: ok")


def _run(ctx: Context, prefix: str, *cmdline: str, **kwargs: object) -> int:
    """Run a program with its output shown; its exit code, or 1 with a message when it cannot start."""
    try:
        return ctx.run(*cmdline, **kwargs).returncode
    except CommandError as exc:
        return report(ctx, prefix, f"{cmdline[0]} could not run: {exc}")


def check_syntax(ctx: Context, scripts: list[Path]) -> int:
    """`node --check` on each script, read as an ES module whatever the nearest package.json says."""
    code = 0
    for script in scripts:
        # `--input-type` applies to stdin only, so the script is piped in rather than named.
        try:
            result = ctx.run(
                "node",
                "--input-type=module",
                "--check",
                input=script.read_text(encoding="utf-8"),
                capture_output=True,
                stream_output=False,
            )
        except CommandError as exc:
            return report(ctx, MOD_SYNTAX, f"node could not run: {exc}")
        if result.returncode != 0:
            detail = (result.stderr.read().strip().splitlines() or ["syntax error"])[0:4]
            code |= report(ctx, MOD_SYNTAX, f"{script}: node --check failed: {' | '.join(detail)}")
    return code


@group.command
def mod_syntax(ctx: Context, *files: Path) -> None:
    """Fail when a mod script does not parse as an ES module.

    Runs `node --input-type=module --check` on each file given, or on every `.js` and `.mjs` file under
    `mod/` when none is.

    Args:
        files: The scripts to check, as prek passes them.
    """
    scripts = [Path(f) for f in files] or _mod_scripts(ctx.repo_root / "mod")
    if not scripts:
        ctx.exit(report(ctx, MOD_SYNTAX, "no .js files to check"))
    code = check_syntax(ctx, scripts)
    if code:
        ctx.exit(code)
    ctx.info(f"{MOD_SYNTAX}: ok")


@group.command
def mod_ast_grep(ctx: Context) -> None:
    """Fail when the mod breaks one of the ast-grep rules in `tools/ast-grep` (spike 33).

    Every `exec` runs `"sh"` with `crookArgv(...)` or opens a link (ADR 0029), `exec` is imported from herdr
    under its own name and always called directly, and `lib.js` holds the exact shim script.
    """
    code = _run(ctx, MOD_AST_GREP, "ast-grep", "scan", "--config", AST_GREP_CONFIG, "mod", cwd=ctx.repo_root)
    if code:
        ctx.exit(code)
    ctx.info(f"{MOD_AST_GREP}: ok")


@group.command
def ast_grep_test(ctx: Context) -> None:
    """Fail when an ast-grep rule in `tools/ast-grep` misreads one of its own valid or invalid cases."""
    code = _run(
        ctx,
        AST_GREP_TEST,
        "ast-grep",
        "test",
        "--config",
        AST_GREP_CONFIG,
        "--skip-snapshot-tests",
        cwd=ctx.repo_root,
    )
    if code:
        ctx.exit(code)
    ctx.info(f"{AST_GREP_TEST}: ok")
