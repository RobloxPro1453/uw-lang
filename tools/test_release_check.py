#!/usr/bin/env python3
"""Targeted tests for tools/release_check.py using temporary fixture checkouts.

Every test builds a throw-away repository copy under the system temp directory;
the real repository is only read (never modified).
"""
from __future__ import annotations

import contextlib
import io
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOLS_DIR.parent
sys.path.insert(0, str(TOOLS_DIR))

import release_check  # noqa: E402

REAL_UPDATE_ZED_REV = REPO_ROOT / "tools" / "update_zed_rev.py"
RELEASE_CHECK = TOOLS_DIR / "release_check.py"
GIT = shutil.which("git")

EXPECTED_CHECK_IDS = [
    "versions.cargo-workspace",
    "versions.studio-frontend",
    "versions.studio-tauri",
    "versions.lockfiles",
    "versions.vscode",
    "versions.zed-extension",
    "versions.tree-sitter",
    "versions.docs",
    "changelog.version-heading",
    "zed.rev",
    "zed.grammar-worktree",
    "editor-assets.generated",
    "std-docs.generated",
]

FAKE_GEN_SCRIPT = """#!/usr/bin/env python3
import json
import sys
from pathlib import Path

for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8")
here = Path(__file__).resolve().parent
(here / "_gen_args.json").write_text(json.dumps(sys.argv[1:]), encoding="utf-8")
exit_file = here / "_gen_exit.txt"
code = int(exit_file.read_text(encoding="utf-8").strip()) if exit_file.is_file() else 0
if code == 0:
    print("güncel: 6 üretilmiş dosya `uw words --editor-json` ile eşleşiyor")
else:
    print("bayat: editors/zed/languages/uw/highlights.scm", file=sys.stderr)
    print("Üreteci çalıştır: python tools/gen_editor_assets.py", file=sys.stderr)
sys.exit(code)
"""

FAKE_STD_DOCS_SCRIPT = """#!/usr/bin/env python3
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
exit_file = here / "_std_exit.txt"
code = int(exit_file.read_text(encoding="utf-8").strip()) if exit_file.is_file() else 0
if code == 0:
    print("güncel: 11 std belgesi eşleşiyor")
else:
    print("bayat: docs/std/ui.md", file=sys.stderr)
    print("Üreteci çalıştır: python tools/gen_std_docs.py", file=sys.stderr)
sys.exit(code)
"""


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def _git(root: Path, *args: str) -> str:
    proc = subprocess.run(
        [
            GIT,
            "-c",
            "user.name=UW Release Check Test",
            "-c",
            "user.email=release-check@example.invalid",
            "-c",
            "commit.gpgsign=false",
            *args,
        ],
        cwd=str(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=True,
    )
    return proc.stdout.strip()


def make_fixture(
    root: Path,
    version: str = "0.3.1",
    git: bool = False,
    rev: str = "0" * 40,
) -> Path:
    """Create a minimal repository copy whose release checks can pass."""
    _write(
        root / "Cargo.toml",
        f"""[workspace]
resolver = "2"
members = [
    "crates/uw_alpha",
    "crates/uw_beta",
]

[workspace.package]
version = "{version}"
edition = "2024"
""",
    )
    _write(
        root / "crates" / "uw_alpha" / "Cargo.toml",
        '[package]\nname = "uw_alpha"\nversion.workspace = true\n',
    )
    _write(
        root / "crates" / "uw_beta" / "Cargo.toml",
        f'[package]\nname = "uw_beta"\nversion = "{version}"\n',
    )
    _write(
        root / "Cargo.lock",
        f"""version = 3

[[package]]
name = "uw_alpha"
version = "{version}"

[[package]]
name = "uw_beta"
version = "{version}"
""",
    )
    _write(
        root / "studio" / "package.json",
        json.dumps({"name": "uw-studio", "private": True, "version": version}, indent=2) + "\n",
    )
    _write(
        root / "studio" / "package-lock.json",
        json.dumps(
            {
                "name": "uw-studio",
                "version": version,
                "lockfileVersion": 3,
                "packages": {"": {"name": "uw-studio", "version": version}},
            },
            indent=2,
        )
        + "\n",
    )
    _write(
        root / "studio" / "src-tauri" / "Cargo.toml",
        f'[workspace]\n\n[package]\nname = "uw-studio"\nversion = "{version}"\nedition = "2021"\n',
    )
    _write(
        root / "studio" / "src-tauri" / "Cargo.lock",
        f"""version = 3

[[package]]
name = "uw-studio"
version = "{version}"

[[package]]
name = "uw_alpha"
version = "{version}"
""",
    )
    _write(
        root / "studio" / "src-tauri" / "tauri.conf.json",
        json.dumps({"productName": "UW Studio", "version": version}, indent=2) + "\n",
    )
    _write(
        root / "editors" / "vscode" / "package.json",
        json.dumps({"name": "uw-lang", "version": version}, indent=2) + "\n",
    )
    _write(
        root / "editors" / "vscode" / "README.md",
        f"# UW VS Code extension\n\n### {version} — Test release\n\nCurrent version: {version}.\n",
    )
    _write(
        root / "editors" / "zed" / "extension.toml",
        f"""id = "uw-lang"
name = "UW"
version = "{version}"
schema_version = 1

[grammars.uw]
repository = "https://example.invalid/uw-lang.git"
rev = "{rev}"
path = "editors/tree-sitter-uw"
""",
    )
    _write(
        root / "editors" / "tree-sitter-uw" / "package.json",
        json.dumps({"name": "tree-sitter-uw", "version": version}, indent=2) + "\n",
    )
    _write(
        root / "editors" / "tree-sitter-uw" / "tree-sitter.json",
        json.dumps(
            {"grammars": [{"name": "uw"}], "metadata": {"version": version}}, indent=2
        )
        + "\n",
    )
    _write(
        root / "editors" / "tree-sitter-uw" / "grammar.js",
        'module.exports = grammar({ name: "uw" });\n',
    )
    _write(root / "editors" / "tree-sitter-uw" / "src" / "parser.c", "/* parser */\n")
    _write(
        root / "README.md",
        f"""# UW

![Release](https://img.shields.io/badge/release-v{version}%20Windows-3e7b4f)

> **Status (`v{version}` — Pre-release):** test fixture.

Download and execute **`uw-v{version}-setup.exe`**; the portable archive is `uw-v{version}-windows-x64.zip`.

Historical mentions stay untouched: capabilities (v0.3.0), release v0.1.0.
""",
    )
    _write(
        root / ".github" / "workflows" / "release.yml",
        f"""name: Release
on:
  workflow_dispatch:
    inputs:
      tag:
        description: 'Version label'
        required: false
        default: 'v{version}'
""",
    )
    _write(root / ".github" / "release-notes" / f"v{version}.md", f"# UW v{version}\n")
    _write(
        root / "CHANGELOG.md",
        f"""# Changelog

## Unreleased

- Pending.

## [{version}] - 2026-12-17

- Fixture release.

## [0.2.0] - 2026-12-16

- Older release.
""",
    )
    tools_dir = root / "tools"
    tools_dir.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(REAL_UPDATE_ZED_REV, tools_dir / "update_zed_rev.py")
    _write(tools_dir / "gen_editor_assets.py", FAKE_GEN_SCRIPT)
    _write(tools_dir / "gen_std_docs.py", FAKE_STD_DOCS_SCRIPT)

    if git:
        _git(root, "init", "-q")
        _git(root, "add", "-A")
        _git(root, "commit", "-q", "-m", "fixture checkout")
        sha = _git(root, "rev-parse", "HEAD")
        manifest = root / "editors" / "zed" / "extension.toml"
        text = manifest.read_text(encoding="utf-8")
        manifest.write_text(text.replace(f'rev = "{rev}"', f'rev = "{sha}"'), encoding="utf-8", newline="\n")
        _git(root, "add", "-A")
        _git(root, "commit", "-q", "-m", "pin Zed grammar rev")
    return root


def run_fixture(root: Path, uw: str | None = None) -> tuple[dict, dict[str, dict]]:
    payload = release_check.run_checks(root, uw=uw)
    return payload, {check["id"]: check for check in payload["checks"]}


class ReleaseCheckFixtureTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="uw_release_check_")
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)

    def fixture(self, name: str = "repo", **kwargs) -> Path:
        return make_fixture(self.tmp / name, **kwargs)

    @unittest.skipUnless(GIT, "git is required for the clean-checkout fixture")
    def test_clean_git_fixture_all_pass_and_exit_zero(self) -> None:
        root = self.fixture(git=True)
        payload, by_id = run_fixture(root)
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["version"], "0.3.1")
        self.assertEqual(payload["summary"], {"pass": 13, "warn": 0, "fail": 0})
        self.assertEqual([check["id"] for check in payload["checks"]], EXPECTED_CHECK_IDS)
        for check in payload["checks"]:
            self.assertEqual(check["status"], "PASS", check)
            self.assertTrue(check["message"])
        self.assertEqual(by_id["changelog.version-heading"]["status"], "PASS")
        self.assertIn('## [0.3.1] - 2026-12-17', by_id["changelog.version-heading"]["message"])
        self.assertEqual(by_id["zed.rev"]["status"], "PASS")
        self.assertEqual(by_id["editor-assets.generated"]["status"], "PASS")

        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            code = release_check.main(["--root", str(root)])
        self.assertEqual(code, 0)
        self.assertIn("Summary: 13 PASS, 0 WARN, 0 FAIL", buffer.getvalue())

    @unittest.skipUnless(GIT, "git is required for the clean-checkout fixture")
    def test_cli_help_json_verbose_and_exit_codes(self) -> None:
        help_proc = subprocess.run(
            [sys.executable, str(RELEASE_CHECK), "--help"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        self.assertEqual(help_proc.returncode, 0)
        for flag in ("--json", "--verbose", "--root", "--uw", "Exit codes: 0", "--help"):
            self.assertIn(flag, help_proc.stdout)

        root = self.fixture(git=True)
        ok_proc = subprocess.run(
            [sys.executable, str(RELEASE_CHECK), "--root", str(root), "--json"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        self.assertEqual(ok_proc.returncode, 0, ok_proc.stderr)
        data = json.loads(ok_proc.stdout)
        self.assertTrue(data["ok"])
        self.assertEqual(data["summary"], {"pass": 13, "warn": 0, "fail": 0})
        self.assertEqual(len(data["checks"]), 13)
        for check in data["checks"]:
            for key in ("id", "status", "message", "hint", "details"):
                self.assertIn(key, check)

        studio_pkg = root / "studio" / "package.json"
        studio_pkg.write_text(
            studio_pkg.read_text(encoding="utf-8").replace('"0.3.1"', '"0.2.0"'),
            encoding="utf-8",
            newline="\n",
        )
        bad_proc = subprocess.run(
            [sys.executable, str(RELEASE_CHECK), "--root", str(root), "--json"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        self.assertEqual(bad_proc.returncode, 1, bad_proc.stderr)
        bad_data = json.loads(bad_proc.stdout)
        self.assertFalse(bad_data["ok"])
        self.assertEqual(bad_data["summary"]["fail"], 1)
        studio_check = next(
            check for check in bad_data["checks"] if check["id"] == "versions.studio-frontend"
        )
        self.assertEqual(studio_check["status"], "FAIL")
        self.assertIn("0.2.0", studio_check["message"])
        self.assertIn("0.3.1", studio_check["hint"])

        verbose_proc = subprocess.run(
            [sys.executable, str(RELEASE_CHECK), "--root", str(root), "--verbose"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        self.assertEqual(verbose_proc.returncode, 1)
        self.assertIn("FAIL  versions.studio-frontend", verbose_proc.stdout)
        self.assertIn("hint: Set the version in studio/package.json to 0.3.1", verbose_proc.stdout)
        self.assertIn("- Studio frontend package.json (studio/package.json): 0.2.0 (expected 0.3.1)", verbose_proc.stdout)
        self.assertIn("Result: FAILED (1 failing check(s))", verbose_proc.stdout)

    def test_false_negative_each_version_source_mismatch_fails(self) -> None:
        cases = [
            ("versions.cargo-workspace", "crates/uw_beta/Cargo.toml", 'version = "0.3.1"', 'version = "0.2.0"', "0.2.0"),
            ("versions.studio-frontend", "studio/package.json", '"0.3.1"', '"0.2.0"', "0.2.0"),
            ("versions.studio-tauri", "studio/src-tauri/Cargo.toml", 'version = "0.3.1"', 'version = "0.2.0"', "0.2.0"),
            ("versions.studio-tauri", "studio/src-tauri/tauri.conf.json", '"0.3.1"', '"0.2.0"', "0.2.0"),
            ("versions.lockfiles", "Cargo.lock", 'version = "0.3.1"', 'version = "0.2.0"', "0.2.0"),
            ("versions.lockfiles", "studio/src-tauri/Cargo.lock", 'version = "0.3.1"', 'version = "0.2.0"', "0.2.0"),
            ("versions.lockfiles", "studio/package-lock.json", '"0.3.1"', '"0.2.0"', "0.2.0"),
            ("versions.vscode", "editors/vscode/package.json", '"0.3.1"', '"0.2.0"', "0.2.0"),
            (
                "versions.zed-extension",
                "editors/zed/extension.toml",
                'version = "0.3.1"\nschema_version',
                'version = "0.1.0"\nschema_version',
                "0.1.0",
            ),
            ("versions.tree-sitter", "editors/tree-sitter-uw/package.json", '"0.3.1"', '"0.1.0"', "0.1.0"),
            ("versions.tree-sitter", "editors/tree-sitter-uw/tree-sitter.json", '"0.3.1"', '"0.1.0"', "0.1.0"),
            ("versions.docs", "README.md", "badge/release-v0.3.1", "badge/release-v0.3.0", "v0.3.0"),
            ("versions.docs", ".github/workflows/release.yml", "default: 'v0.3.1'", "default: 'v0.3.0'", "v0.3.0"),
            ("versions.docs", "editors/vscode/README.md", "### 0.3.1", "### 0.2.0", "0.2.0"),
        ]
        for index, (check_id, rel, old, new, marker) in enumerate(cases):
            with self.subTest(check=check_id, file=rel):
                root = self.fixture(f"mut_{index}")
                path = root / rel
                text = path.read_text(encoding="utf-8")
                self.assertIn(old, text)
                path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")
                _payload, by_id = run_fixture(root)
                result = by_id[check_id]
                self.assertEqual(result["status"], "FAIL", result)
                self.assertIn(marker, result["message"])
                self.assertTrue(result["hint"])
                self.assertTrue(result["details"])

        # Missing release notes file is a failure (the release workflow requires it).
        root = self.fixture("missing_notes")
        (root / ".github" / "release-notes" / "v0.3.1.md").unlink()
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["versions.docs"]["status"], "FAIL")
        self.assertIn("release-notes/v0.3.1.md: missing", by_id["versions.docs"]["message"])

    def test_false_positive_historical_versions_ignored(self) -> None:
        root = self.fixture("historical")
        readme = root / "README.md"
        readme.write_text(
            readme.read_text(encoding="utf-8")
            + "\n| Component | Technical Capabilities (`v0.3.0`) |\n"
            + "| **2 Dec** | Safety (`v0.1.0`–`v0.2.0`) |\n"
            + "Historical release v0.2.0 is not current.\n",
            encoding="utf-8",
            newline="\n",
        )
        changelog = root / "CHANGELOG.md"
        changelog.write_text(
            changelog.read_text(encoding="utf-8")
            + "\n## 0.1.0 - Initial public release\n\n- Historical heading style.\n",
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["versions.docs"]["status"], "PASS", by_id["versions.docs"])
        self.assertEqual(by_id["changelog.version-heading"]["status"], "PASS", by_id["changelog.version-heading"])

    def test_changelog_heading_failures_and_warnings(self) -> None:
        good = "## [0.3.1] - 2026-12-17"

        # Missing heading for the release version.
        root = self.fixture("changelog_missing")
        path = root / "CHANGELOG.md"
        path.write_text(path.read_text(encoding="utf-8").replace(good + "\n\n", ""), encoding="utf-8", newline="\n")
        _payload, by_id = run_fixture(root)
        result = by_id["changelog.version-heading"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("no heading for release version 0.3.1", result["message"])
        self.assertIn("## [0.3.1]", result["hint"])

        # Nonstandard heading shape.
        root = self.fixture("changelog_format")
        path = root / "CHANGELOG.md"
        path.write_text(
            path.read_text(encoding="utf-8").replace(good, "## 0.3.1 - 2026-12-17"),
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        result = by_id["changelog.version-heading"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("not in \"## [0.3.1] - YYYY-MM-DD\" form", result["message"])

        # Invalid calendar date.
        root = self.fixture("changelog_date")
        path = root / "CHANGELOG.md"
        path.write_text(
            path.read_text(encoding="utf-8").replace(good, "## [0.3.1] - 2026-13-40"),
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        result = by_id["changelog.version-heading"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("invalid date", result["message"])

        # Missing CHANGELOG file.
        root = self.fixture("changelog_absent")
        (root / "CHANGELOG.md").unlink()
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["changelog.version-heading"]["status"], "FAIL")
        self.assertIn("cannot read CHANGELOG.md", by_id["changelog.version-heading"]["message"])

        # Duplicate heading is a warning, not a pass.
        root = self.fixture("changelog_dup")
        path = root / "CHANGELOG.md"
        path.write_text(
            path.read_text(encoding="utf-8").replace(good, good + "\n\n" + good),
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        result = by_id["changelog.version-heading"]
        self.assertEqual(result["status"], "WARN")
        self.assertIn("duplicate headings", result["message"])

        # A newer released heading than the manifest version is a warning.
        root = self.fixture("changelog_newer")
        path = root / "CHANGELOG.md"
        path.write_text(
            path.read_text(encoding="utf-8").replace(
                good, "## [0.4.0] - 2026-12-18\n\n- Future.\n\n" + good
            ),
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        result = by_id["changelog.version-heading"]
        self.assertEqual(result["status"], "WARN")
        self.assertIn("newest released heading is 0.4.0", result["message"])

    def test_missing_or_malformed_sources_fail(self) -> None:
        root = self.fixture("missing_tauri_conf")
        (root / "studio" / "src-tauri" / "tauri.conf.json").unlink()
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["versions.studio-tauri"]["status"], "FAIL")
        self.assertIn("missing", by_id["versions.studio-tauri"]["message"])

        root = self.fixture("bad_json")
        (root / "studio" / "package.json").write_text("{not json", encoding="utf-8", newline="\n")
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["versions.studio-frontend"]["status"], "FAIL")
        self.assertIn("invalid JSON", by_id["versions.studio-frontend"]["message"])

        root = self.fixture("bad_workspace_version")
        cargo = root / "Cargo.toml"
        cargo.write_text(
            cargo.read_text(encoding="utf-8").replace('version = "0.3.1"', 'version = "abc"'),
            encoding="utf-8",
            newline="\n",
        )
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["versions.cargo-workspace"]["status"], "FAIL")
        self.assertIn("not a valid x.y.z version", by_id["versions.cargo-workspace"]["message"])
        self.assertEqual(by_id["versions.vscode"]["status"], "FAIL")
        self.assertIn("release version unavailable", by_id["versions.vscode"]["message"])

        root = self.fixture("missing_helpers")
        (root / "tools" / "gen_editor_assets.py").unlink()
        (root / "tools" / "update_zed_rev.py").unlink()
        _payload, by_id = run_fixture(root)
        self.assertEqual(by_id["editor-assets.generated"]["status"], "FAIL")
        self.assertIn("tools/gen_editor_assets.py is missing", by_id["editor-assets.generated"]["message"])
        self.assertEqual(by_id["zed.rev"]["status"], "FAIL")
        self.assertIn("tools/update_zed_rev.py is missing", by_id["zed.rev"]["message"])
        self.assertTrue(by_id["zed.rev"]["hint"])

        empty = self.tmp / "empty_checkout"
        empty.mkdir()
        payload, _by_id = run_fixture(empty)
        self.assertFalse(payload["ok"])
        self.assertEqual(payload["version"], None)
        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            code = release_check.main(["--root", str(empty), "--json"])
        self.assertEqual(code, 1)
        self.assertFalse(json.loads(buffer.getvalue())["ok"])

    def test_generated_assets_failure_relayed_and_uw_forwarded(self) -> None:
        root = self.fixture("generated_ok")
        _payload, by_id = run_fixture(root, uw="C:/tools/fake uw.exe")
        self.assertEqual(by_id["editor-assets.generated"]["status"], "PASS")
        args_file = root / "tools" / "_gen_args.json"
        self.assertEqual(
            json.loads(args_file.read_text(encoding="utf-8")),
            ["--check", "--uw", "C:/tools/fake uw.exe"],
        )

        (root / "tools" / "_gen_exit.txt").write_text("1", encoding="utf-8")
        _payload, by_id = run_fixture(root)
        result = by_id["editor-assets.generated"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("exit 1", result["message"])
        self.assertIn("bayat: editors/zed/languages/uw/highlights.scm", result["message"])
        self.assertIn("gen_editor_assets.py", result["hint"])
        self.assertTrue(any("Üreteci çalıştır" in line for line in result["details"]))

    def test_non_git_checkout_warns_for_grammar_worktree(self) -> None:
        root = self.fixture("non_git")
        _payload, by_id = run_fixture(root)
        result = by_id["zed.grammar-worktree"]
        self.assertIn(result["status"], ("WARN", "FAIL"))
        if result["status"] == "WARN":
            self.assertTrue(result["message"])
        # The helper script cannot validate a non-git checkout, so zed.rev must fail.
        self.assertEqual(by_id["zed.rev"]["status"], "FAIL")

    @unittest.skipUnless(GIT, "git is required for Zed rev fixture tests")
    def test_zed_rev_stale_and_invalid_rev_fail(self) -> None:
        # Rev pointing to a commit that predates the grammar files (current-repo bug shape).
        root = self.fixture("zed_stale")
        for rel in ("editors/tree-sitter-uw/grammar.js", "editors/tree-sitter-uw/src/parser.c"):
            (root / rel).unlink()
        _git(root, "init", "-q")
        _git(root, "add", "-A")
        _git(root, "commit", "-q", "-m", "before grammar")
        old_sha = _git(root, "rev-parse", "HEAD")
        _write(root / "editors" / "tree-sitter-uw" / "grammar.js", 'module.exports = grammar({ name: "uw" });\n')
        _write(root / "editors" / "tree-sitter-uw" / "src" / "parser.c", "/* parser */\n")
        manifest = root / "editors" / "zed" / "extension.toml"
        manifest.write_text(
            manifest.read_text(encoding="utf-8").replace(f'rev = "{"0" * 40}"', f'rev = "{old_sha}"'),
            encoding="utf-8",
            newline="\n",
        )
        _git(root, "add", "-A")
        _git(root, "commit", "-q", "-m", "add grammar with stale rev")
        _payload, by_id = run_fixture(root)
        result = by_id["zed.rev"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("does not contain the grammar files", result["message"])
        self.assertIn("update_zed_rev.py", result["hint"])
        self.assertEqual(by_id["zed.grammar-worktree"]["status"], "PASS")

        # A symbolic ref instead of a full commit SHA is rejected.
        root = self.fixture("zed_symbolic", git=True)
        manifest = root / "editors" / "zed" / "extension.toml"
        text = manifest.read_text(encoding="utf-8")
        lines = [
            'rev = "HEAD"' if line.startswith("rev = ") else line
            for line in text.splitlines()
        ]
        manifest.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        _payload, by_id = run_fixture(root)
        result = by_id["zed.rev"]
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("not a full commit SHA", result["message"])

    @unittest.skipUnless(GIT, "git is required for Zed rev fixture tests")
    def test_dirty_grammar_warns_but_keeps_exit_zero(self) -> None:
        root = self.fixture("dirty_grammar", git=True)
        grammar = root / "editors" / "tree-sitter-uw" / "grammar.js"
        grammar.write_text(
            grammar.read_text(encoding="utf-8") + "// uncommitted grammar edit\n",
            encoding="utf-8",
            newline="\n",
        )
        payload, by_id = run_fixture(root)
        self.assertEqual(by_id["zed.rev"]["status"], "PASS")
        result = by_id["zed.grammar-worktree"]
        self.assertEqual(result["status"], "WARN")
        self.assertIn("uncommitted", result["message"])
        self.assertIn("update_zed_rev.py", result["hint"])
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["summary"], {"pass": 12, "warn": 1, "fail": 0})
        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            code = release_check.main(["--root", str(root)])
        self.assertEqual(code, 0)
        self.assertIn("WARN  zed.grammar-worktree", buffer.getvalue())
        self.assertIn("Result: OK", buffer.getvalue())


if __name__ == "__main__":
    unittest.main(verbosity=2)
