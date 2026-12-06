"""Tests for ``toolr pre-commit plugin-check``: good and deliberately broken fixture plugins."""

from __future__ import annotations

import json
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path

import pytest

from toolr.testing import make_context

from tests.tools.logs import errors
from tools.precommit.plugin import SHIM
from tools.precommit.plugin import check_plugin
from tools.precommit.plugin import newest_release_tag
from tools.precommit.plugin import plugin_check
from tools.precommit.plugin import release_tags

REPO_ROOT = Path(__file__).resolve().parents[4]

Edit = Callable[[Path], None]


@pytest.fixture
def plugin(tmp_path: Path) -> Path:
    """A copy of the real plugin tree, as `<tmp>/plugin`, for a test to break."""
    dest = tmp_path / "plugin"
    shutil.copytree(REPO_ROOT / "plugin", dest)
    return dest


def _hooks(plugin: Path) -> dict:
    return json.loads((plugin / "hooks" / "hooks.json").read_text(encoding="utf-8"))


def _write_hooks(plugin: Path, data: dict) -> None:
    (plugin / "hooks" / "hooks.json").write_text(json.dumps(data), encoding="utf-8")


def _problems(plugin: Path, *needles: str) -> bool:
    """True when the check fails with one reported line holding every needle."""
    ctx = make_context(plugin.parent)
    code = check_plugin(ctx, plugin)
    return code == 1 and any(all(n in line for n in needles) for line in errors(ctx))


def _replace(path: Path, old: str, new: str) -> None:
    text = path.read_text(encoding="utf-8")
    assert old in text
    path.write_text(text.replace(old, new), encoding="utf-8")


def test_the_real_plugin_passes() -> None:
    ctx = make_context(REPO_ROOT)
    assert check_plugin(ctx, REPO_ROOT / "plugin") == 0
    assert ctx.stderr == ""


def test_a_missing_plugin_folder_fails(tmp_path: Path) -> None:
    ctx = make_context(tmp_path)
    assert check_plugin(ctx, tmp_path / "nope") == 1
    assert "plugin-check: " in ctx.stderr
    assert "nope: not a folder" in ctx.stderr


def test_plugin_json_that_does_not_parse_fails(plugin: Path) -> None:
    (plugin / ".claude-plugin" / "plugin.json").write_text("{", encoding="utf-8")
    assert _problems(plugin, "not valid JSON")


def test_a_renamed_plugin_fails(plugin: Path) -> None:
    _replace(plugin / ".claude-plugin" / "plugin.json", '"name": "crook"', '"name": "other"')
    assert _problems(plugin, "name must be 'crook'")


def test_hooks_json_that_does_not_parse_fails(plugin: Path) -> None:
    (plugin / "hooks" / "hooks.json").write_text("[", encoding="utf-8")
    assert _problems(plugin, "not valid JSON")


def test_a_bare_crook_in_a_hook_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"][0]["hooks"][0]["command"] = "crook hook stop"
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop command must be exactly")


def test_a_shim_without_the_crook_bin_override_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"][0]["hooks"][0]["command"] = f"{SHIM.replace('CROOK_BIN:-', 'X:-')} hook stop"
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop command must be exactly")


def test_the_wrong_subcommand_for_an_event_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"][0]["hooks"][0]["command"] = f"{SHIM} hook session-start"
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop command must be exactly")


@pytest.mark.parametrize(("event", "timeout"), [("SessionStart", 30), ("UserPromptSubmit", 120), ("Stop", None)])
def test_a_wrong_or_missing_timeout_fails(plugin: Path, event: str, timeout: int | None) -> None:
    data = _hooks(plugin)
    hook = data["hooks"][event][0]["hooks"][0]
    if timeout is None:
        del hook["timeout"]
    else:
        hook["timeout"] = timeout
    _write_hooks(plugin, data)
    assert _problems(plugin, f"{event} timeout must be")


def test_an_extra_hook_event_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["PreToolUse"] = data["hooks"]["Stop"]
    _write_hooks(plugin, data)
    assert _problems(plugin, "events must be exactly")


def test_a_missing_hook_event_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    del data["hooks"]["Stop"]
    _write_hooks(plugin, data)
    assert _problems(plugin, "events must be exactly")


def test_an_agent_without_frontmatter_fails(plugin: Path) -> None:
    (plugin / "agents" / "child.md").write_text("Invoke the `crook-child` skill.\n", encoding="utf-8")
    assert _problems(plugin, "no frontmatter")


def test_an_agent_without_a_name_fails(plugin: Path) -> None:
    _replace(plugin / "agents" / "child.md", "name: child\n", "")
    assert _problems(plugin, "name must be 'child'")


def test_an_agent_naming_a_missing_skill_fails(plugin: Path) -> None:
    _replace(plugin / "agents" / "child.md", "`crook-child`", "`crook-ghost`")
    assert _problems(plugin, "'crook-ghost', which is not in plugin/skills/")


def test_an_agent_naming_no_skill_fails(plugin: Path) -> None:
    _replace(plugin / "agents" / "child.md", "`crook-child`", "the skill")
    assert _problems(plugin, "exactly one")


def test_an_agent_naming_two_skills_fails(plugin: Path) -> None:
    with (plugin / "agents" / "child.md").open("a", encoding="utf-8") as fh:
        fh.write("Also use `crook-coordinator`.\n")
    assert _problems(plugin, "exactly one")


def test_an_agent_listing_skills_in_frontmatter_fails(plugin: Path) -> None:
    _replace(plugin / "agents" / "child.md", "model: sonnet\n", "model: sonnet\nskills: crook-child\n")
    assert _problems(plugin, "must not list `skills:`")


def test_an_agent_body_over_the_cap_fails(plugin: Path) -> None:
    with (plugin / "agents" / "child.md").open("a", encoding="utf-8") as fh:
        fh.write("More rules.\n" * 40)
    assert _problems(plugin, "over the cap")


def test_a_missing_agent_fails(plugin: Path) -> None:
    (plugin / "agents" / "coordinator.md").unlink()
    assert _problems(plugin, "agent missing")


def test_a_skill_without_a_description_fails(plugin: Path) -> None:
    path = plugin / "skills" / "crook-child" / "SKILL.md"
    lines = [ln for ln in path.read_text(encoding="utf-8").splitlines(keepends=True) if not ln.startswith("description:")]
    path.write_text("".join(lines), encoding="utf-8")
    assert _problems(plugin, "description is missing")


def test_a_skill_whose_name_differs_from_its_folder_fails(plugin: Path) -> None:
    _replace(plugin / "skills" / "crook-child" / "SKILL.md", "name: crook-child", "name: crook-kid")
    assert _problems(plugin, "name must be 'crook-child'")


def test_a_renamed_skill_folder_fails(plugin: Path) -> None:
    (plugin / "skills" / "crook-child").rename(plugin / "skills" / "crook-kid")
    assert _problems(plugin, "skill missing")


def test_a_brief_template_with_reordered_headings_fails(plugin: Path) -> None:
    path = plugin / "skills" / "crook-coordinator" / "brief-template.md"
    _replace(path, "## Goal", "## Zzz")
    assert _problems(plugin, "headings must be")


def test_a_missing_result_template_fails(plugin: Path) -> None:
    (plugin / "skills" / "crook-child" / "result-template.md").unlink()
    assert _problems(plugin, "result-template.md", "missing")


def test_a_result_template_with_reordered_headings_fails(plugin: Path) -> None:
    _replace(plugin / "skills" / "crook-child" / "result-template.md", "## Summary", "## Zzz")
    assert _problems(plugin, "result-template.md", "headings must be")


def test_a_component_path_key_in_plugin_json_fails(plugin: Path) -> None:
    for key in ("agents", "skills", "hooks", "commands", "mcpServers", "outputStyles", "lspServers"):
        path = plugin / ".claude-plugin" / "plugin.json"
        data = json.loads(path.read_text(encoding="utf-8"))
        data[key] = "./elsewhere"
        path.write_text(json.dumps(data), encoding="utf-8")
        assert _problems(plugin, "are not allowed", key), key


def test_a_matcher_on_a_hook_group_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["SessionStart"][0]["matcher"] = "startup"
    _write_hooks(plugin, data)
    assert _problems(plugin, "SessionStart group keys")


def test_an_extra_key_on_a_hook_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"][0]["hooks"][0]["async"] = True
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop hook keys")


def test_the_shim_form_in_skill_text_fails(plugin: Path) -> None:
    with (plugin / "skills" / "crook-coordinator" / "SKILL.md").open("a", encoding="utf-8") as fh:
        fh.write(f"\nCall {SHIM} status.\n")
    assert _problems(plugin, "names the shim path")


def test_a_stray_shim_mention_in_a_supporting_file_fails(plugin: Path) -> None:
    with (plugin / "skills" / "crook-child" / "result-template.md").open("a", encoding="utf-8") as fh:
        fh.write("\nRun ~/.local/share/mise/shims/crook now.\n")
    assert _problems(plugin, "names the shim path")


def test_a_plugin_json_that_is_not_an_object_fails(plugin: Path) -> None:
    (plugin / ".claude-plugin" / "plugin.json").write_text("[]", encoding="utf-8")
    assert _problems(plugin, "must be a JSON object")


@pytest.mark.parametrize("version", [None, "", 1])
def test_a_plugin_json_without_a_usable_version_fails(plugin: Path, version: object) -> None:
    path = plugin / ".claude-plugin" / "plugin.json"
    data = json.loads(path.read_text(encoding="utf-8"))
    if version is None:
        del data["version"]
    else:
        data["version"] = version
    path.write_text(json.dumps(data), encoding="utf-8")
    assert _problems(plugin, "version must be a non-empty string")


@pytest.mark.parametrize("data", [[], {"hooks": []}, {"other": {}}])
def test_hooks_json_without_a_hooks_object_fails(plugin: Path, data: object) -> None:
    _write_hooks(plugin, data)  # type: ignore[arg-type]
    assert _problems(plugin, "needs a top-level 'hooks' object")


def test_two_matcher_groups_on_an_event_fail(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"].append(data["hooks"]["Stop"][0])
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop must hold exactly one matcher group")


def test_two_hooks_in_a_group_fail(plugin: Path) -> None:
    data = _hooks(plugin)
    group = data["hooks"]["Stop"][0]["hooks"]
    group.append(group[0])
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop must hold exactly one hook")


def test_a_hook_type_other_than_command_fails(plugin: Path) -> None:
    data = _hooks(plugin)
    data["hooks"]["Stop"][0]["hooks"][0]["type"] = "prompt"
    _write_hooks(plugin, data)
    assert _problems(plugin, "Stop hook type must be 'command'")


def test_a_skill_without_frontmatter_fails(plugin: Path) -> None:
    (plugin / "skills" / "crook-child" / "SKILL.md").write_text("no frontmatter here\n", encoding="utf-8")
    assert _problems(plugin, "crook-child", "no frontmatter")


def test_an_agent_without_a_description_fails(plugin: Path) -> None:
    path = plugin / "agents" / "child.md"
    lines = [ln for ln in path.read_text(encoding="utf-8").splitlines(keepends=True) if not ln.startswith("description:")]
    path.write_text("".join(lines), encoding="utf-8")
    assert _problems(plugin, "child.md", "description is missing")


def test_a_missing_brief_template_fails(plugin: Path) -> None:
    (plugin / "skills" / "crook-coordinator" / "brief-template.md").unlink()
    assert _problems(plugin, "brief-template.md", "missing")


def test_the_first_of_a_repeated_frontmatter_key_wins(plugin: Path) -> None:
    path = plugin / "skills" / "crook-child" / "SKILL.md"
    _replace(path, "name: crook-child\n", "name: crook-child\nname: crook-kid\n")
    ctx = make_context(plugin.parent)
    assert check_plugin(ctx, plugin) == 0, ctx.stderr


# plugin-check --since-last-release, against a throwaway git repo.


def _git(repo: Path, *args: str) -> str:
    ret = subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, text=True)  # noqa: S607
    return ret.stdout


def _commit(repo: Path, message: str = "change") -> None:
    _git(repo, "add", "plugin")
    _git(repo, "commit", "-q", "-m", message)


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    root = tmp_path / "repo"
    root.mkdir()
    _git(root, "init", "-q")
    _git(root, "config", "user.email", "t@example.invalid")
    _git(root, "config", "user.name", "t")
    _git(root, "config", "commit.gpgsign", "false")
    _git(root, "config", "tag.gpgsign", "false")
    shutil.copytree(REPO_ROOT / "plugin", root / "plugin")
    _commit(root, "plugin")
    return root


def _release(repo: Path, tag: str) -> None:
    """Tag HEAD, then add a commit so the tag is an earlier release."""
    _git(repo, "tag", tag)
    (repo / "plugin" / "skills" / "crook-child" / f"after-{tag}.txt").write_text("x", encoding="utf-8")
    _commit(repo, f"after {tag}")


def _run(repo: Path, *, since: bool = True, plugin_dir: str = "plugin") -> tuple[int, str]:
    ctx = make_context(repo)
    try:
        plugin_check(ctx, plugin_dir=plugin_dir, since_last_release=since)
    except SystemExit as exc:
        return int(exc.code or 0), ctx.stdout + ctx.stderr
    return 0, ctx.stdout + ctx.stderr


def test_without_a_tag_the_compatibility_check_is_skipped_with_a_notice(repo: Path) -> None:
    code, output = _run(repo)
    assert code == 0
    assert "no earlier v* release tag" in output


def test_an_unchanged_plugin_passes_against_an_earlier_tag(repo: Path) -> None:
    _release(repo, "v0.1.0")
    code, output = _run(repo)
    assert code == 0, output
    assert "compared with v0.1.0" in output


def test_a_tag_on_head_is_not_compared_with_itself(repo: Path) -> None:
    _git(repo, "tag", "v0.1.0")
    assert release_tags(make_context(repo), repo) == []
    code, output = _run(repo)
    assert code == 0
    assert "no earlier v* release tag" in output


def test_a_tag_on_an_unmerged_branch_is_ignored(repo: Path) -> None:
    _git(repo, "checkout", "-q", "-b", "side")
    (repo / "plugin" / "agents" / "child.md").unlink()
    _commit(repo, "side")
    _git(repo, "tag", "v0.2.0")
    _git(repo, "checkout", "-q", "-")
    assert release_tags(make_context(repo), repo) == []


def test_a_tag_that_is_not_a_semver_release_is_ignored(repo: Path) -> None:
    _release(repo, "v1")
    _release(repo, "v0.1.0-rc.1")
    _release(repo, "v0.1.0.extra")
    assert release_tags(make_context(repo), repo) == ["v0.1.0-rc.1"]


def test_a_skill_renamed_since_the_tag_fails(repo: Path) -> None:
    _release(repo, "v0.1.0")
    (repo / "plugin" / "skills" / "crook-child").rename(repo / "plugin" / "skills" / "crook-kid")
    _commit(repo)
    code, output = _run(repo)
    assert code == 1
    assert "plugin/skills/crook-child/SKILL.md" in output


def test_an_agent_removed_since_the_tag_fails(repo: Path) -> None:
    _release(repo, "v0.1.0")
    (repo / "plugin" / "agents" / "child.md").unlink()
    _commit(repo)
    code, output = _run(repo)
    assert code == 1
    assert "plugin/agents/child.md" in output


def test_a_supporting_file_named_by_a_skill_and_then_removed_fails(repo: Path) -> None:
    _release(repo, "v0.1.0")
    (repo / "plugin" / "skills" / "crook-coordinator" / "models.md").unlink()
    _commit(repo)
    code, output = _run(repo)
    assert code == 1
    assert "models.md" in output


def test_a_file_named_only_by_another_supporting_file_is_protected(repo: Path) -> None:
    skill = repo / "plugin" / "skills" / "crook-coordinator"
    (skill / "models.md").write_text("See deep-notes.md for more.\n", encoding="utf-8")
    (skill / "deep-notes.md").write_text("notes\n", encoding="utf-8")
    _commit(repo)
    _release(repo, "v0.1.0")
    (skill / "deep-notes.md").unlink()
    _commit(repo)
    code, output = _run(repo)
    assert code == 1
    assert "deep-notes.md" in output


def test_a_file_whose_name_is_only_a_substring_of_a_mention_is_not_protected(repo: Path) -> None:
    skill = repo / "plugin" / "skills" / "crook-coordinator"
    (skill / "notes.md").write_text("unreferenced\n", encoding="utf-8")
    (skill / "SKILL.md").write_text(
        (skill / "SKILL.md").read_text(encoding="utf-8") + "\nSee my-notes.md and notes.md.bak.\n", encoding="utf-8"
    )
    _commit(repo)
    _release(repo, "v0.1.0")
    (skill / "notes.md").unlink()
    _commit(repo)
    code, output = _run(repo)
    assert code == 0, output


def test_every_earlier_tag_counts_not_only_the_newest(repo: Path) -> None:
    skill = repo / "plugin" / "skills" / "crook-coordinator"
    _release(repo, "v0.1.0")
    # v0.2.0 already lacks models.md and the SKILL.md that named it, so only v0.1.0 protects it.
    (skill / "models.md").unlink()
    text = (skill / "SKILL.md").read_text(encoding="utf-8").replace("models.md", "the models file")
    (skill / "SKILL.md").write_text(text, encoding="utf-8")
    _commit(repo)
    _release(repo, "v0.2.0")
    code, output = _run(repo)
    assert code == 1
    assert "models.md" in output
    assert "v0.1.0" in output


def test_a_release_candidate_sorts_below_its_release(repo: Path) -> None:
    _release(repo, "v0.1.0-rc.1")
    _release(repo, "v0.1.0-rc.10")
    _release(repo, "v0.1.0-rc.2")
    _release(repo, "v0.1.0")
    assert newest_release_tag(make_context(repo), repo) == "v0.1.0"
    assert release_tags(make_context(repo), repo) == ["v0.1.0", "v0.1.0-rc.10", "v0.1.0-rc.2", "v0.1.0-rc.1"]


def test_a_dot_slash_plugin_dir_is_the_same_as_plugin(repo: Path) -> None:
    _release(repo, "v0.1.0")
    (repo / "plugin" / "agents" / "child.md").unlink()
    _commit(repo)
    code, _ = _run(repo, plugin_dir="./plugin")
    assert code == 1


def test_a_shallow_clone_fails_closed(repo: Path, tmp_path: Path) -> None:
    _release(repo, "v0.1.0")
    shallow = tmp_path / "shallow"
    subprocess.run(["git", "clone", "-q", "--depth", "1", f"file://{repo}", str(shallow)], check=True)  # noqa: S607
    code, output = _run(shallow)
    assert code == 1
    assert "shallow" in output


def test_git_failing_fails_closed(tmp_path: Path) -> None:
    code, output = _run(tmp_path)  # not a git repository
    assert code == 1
    assert "cannot read release tags" in output


def test_without_the_flag_no_tag_is_read(repo: Path) -> None:
    _release(repo, "v0.1.0")
    (repo / "plugin" / "agents" / "child.md").unlink()
    _commit(repo)
    _, output = _run(repo, since=False)
    assert "compared with" not in output


def test_a_plugin_dir_outside_the_repository_fails_closed(repo: Path) -> None:
    _release(repo, "v0.1.0")
    code, output = _run(repo, plugin_dir="../elsewhere")
    assert code == 1
    assert "outside the repository" in output


def test_git_that_cannot_start_fails_closed(repo: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    empty = tmp_path / "empty-bin"
    empty.mkdir()
    monkeypatch.setenv("PATH", str(empty))
    code, output = _run(repo)
    assert code == 1
    assert "cannot read release tags" in output
    assert "rev-parse --is-shallow-repository failed" in output
