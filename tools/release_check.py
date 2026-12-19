#!/usr/bin/env python3
"""Read-only release readiness check for UW (universal_warband).

This tool never writes to the repository.  It inspects the checkout and runs
the existing read-only helper checks:

  versions.cargo-workspace   root Cargo.toml [workspace.package] version and every
                             workspace member version (inherited or explicit)
  versions.studio-frontend   studio/package.json version
  versions.studio-tauri      studio/src-tauri/Cargo.toml and tauri.conf.json versions
  versions.lockfiles         Cargo.lock, studio/src-tauri/Cargo.lock and
                             studio/package-lock.json workspace versions
  versions.vscode            editors/vscode/package.json version
  versions.zed-extension     editors/zed/extension.toml version
  versions.tree-sitter       editors/tree-sitter-uw/package.json and
                             tree-sitter.json metadata version
  versions.docs              README release markers, .github/workflows/release.yml
                             default tag, release notes file and VS Code README heading
  changelog.version-heading  CHANGELOG.md has a "## [<version>] - YYYY-MM-DD" heading
  zed.rev                    `tools/update_zed_rev.py --check` validates the pinned rev
  zed.grammar-worktree       grammar changes under the grammar directory are committed
  editor-assets.generated    `tools/gen_editor_assets.py --check` reports no stale output
  std-docs.generated         `tools/gen_std_docs.py --check` reports no stale docs/std pages

Run:
  python tools/release_check.py
  python tools/release_check.py --verbose
  python tools/release_check.py --json
  python tools/release_check.py --root <checkout> --uw <path-to-uw-binary>

Exit codes: 0 = no FAIL (PASS and WARN allowed); 1 = at least one FAIL.
"""
from __future__ import annotations

import argparse
import datetime as _dt
import glob
import json
import os
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable

# Keep messages valid UTF-8 even when Windows redirects stdout/stderr to a pipe.
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        try:
            _stream.reconfigure(encoding="utf-8")
        except (OSError, ValueError):
            pass

DEFAULT_ROOT = Path(__file__).resolve().parent.parent
VERSION_PATTERN = r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?"
VERSION_RE = re.compile(r"^" + VERSION_PATTERN + r"$")
STRICT_HEADING_RE = re.compile(r"^\[(" + VERSION_PATTERN + r")\]\s+-\s+(\d{4}-\d{2}-\d{2})$")
LOOSE_HEADING_RE = re.compile(r"^\[?v?(" + VERSION_PATTERN + r")\]?(?:\s.*)?$")
SECTION_LINE_RE = re.compile(r"^##\s+(.+?)\s*$")
ZED_GRAMMAR_FILES = ("grammar.js", "src/parser.c")


@dataclass
class CheckResult:
    id: str
    status: str  # PASS | WARN | FAIL
    message: str
    hint: str = ""
    details: list[str] = field(default_factory=list)

    def to_dict(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "status": self.status,
            "message": self.message,
            "hint": self.hint,
            "details": list(self.details),
        }


def _error_text(exc: BaseException) -> str:
    if isinstance(exc, FileNotFoundError):
        return "file not found"
    if isinstance(exc, IsADirectoryError):
        return "path is a directory"
    return f"{type(exc).__name__}: {exc}"


def _clip(text: str, limit: int = 220) -> str:
    text = text.strip()
    return text if len(text) <= limit else text[: limit - 3] + "..."


def _read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8-sig")


def _load_json(path: Path) -> Any:
    try:
        return json.loads(_read_text(path))
    except json.JSONDecodeError as exc:
        raise ValueError(f"invalid JSON: {exc}") from exc


def _load_toml(path: Path) -> dict[str, Any]:
    try:
        data = tomllib.loads(_read_text(path))
    except tomllib.TOMLDecodeError as exc:
        raise ValueError(f"invalid TOML: {exc}") from exc
    if not isinstance(data, dict):
        raise ValueError("TOML root is not a table")
    return data


# --------------------------------------------------------------------------- workspace discovery


def discover_workspace(root: Path) -> dict[str, Any]:
    """Read the root Cargo.toml workspace version and expand member directories."""
    info: dict[str, Any] = {
        "version": None,
        "version_error": None,
        "members_error": None,
        "member_dirs": [],
    }
    cargo = root / "Cargo.toml"
    try:
        data = _load_toml(cargo)
    except (OSError, ValueError) as exc:
        message = f"cannot read Cargo.toml: {_error_text(exc)}"
        info["version_error"] = message
        info["members_error"] = message
        return info
    workspace = data.get("workspace")
    if not isinstance(workspace, dict):
        message = "Cargo.toml has no [workspace] table"
        info["version_error"] = message
        info["members_error"] = message
        return info
    package = workspace.get("package")
    raw_version = package.get("version") if isinstance(package, dict) else None
    if not isinstance(raw_version, str):
        info["version_error"] = "Cargo.toml has no [workspace.package] version string"
    elif not VERSION_RE.match(raw_version):
        info["version_error"] = (
            f"Cargo.toml [workspace.package] version {raw_version!r} is not a valid x.y.z version"
        )
    else:
        info["version"] = raw_version

    members = workspace.get("members")
    if not isinstance(members, list) or not members:
        info["members_error"] = "[workspace] has no members list"
        return info
    dirs: list[Path] = []
    for entry in members:
        if not isinstance(entry, str):
            info["members_error"] = f"non-string workspace member entry: {entry!r}"
            return info
        if any(ch in entry for ch in "*?["):
            matches = sorted(
                Path(p) for p in glob.glob(str(root / entry)) if Path(p).is_dir()
            )
            if not matches:
                info["members_error"] = (
                    f"workspace member pattern {entry!r} matched no directories"
                )
                return info
            dirs.extend(matches)
        else:
            dirs.append(root / entry)
    unique: list[Path] = []
    seen: set[str] = set()
    for directory in dirs:
        key = str(directory)
        if key not in seen:
            seen.add(key)
            unique.append(directory)
    info["member_dirs"] = unique
    return info


def _member_package(member_dir: Path) -> tuple[dict[str, Any] | None, str | None]:
    manifest = member_dir / "Cargo.toml"
    try:
        data = _load_toml(manifest)
    except (OSError, ValueError) as exc:
        return None, f"cannot read {manifest.name}: {_error_text(exc)}"
    package = data.get("package")
    if not isinstance(package, dict):
        return None, "no [package] table"
    return package, None


def _relative(root: Path, path: Path) -> str:
    try:
        return os.path.relpath(path, root).replace("\\", "/")
    except ValueError:
        return path.as_posix()


# --------------------------------------------------------------------------- version checks


def check_versions_cargo_workspace(root: Path, ws: dict[str, Any]) -> CheckResult:
    check_id = "versions.cargo-workspace"
    version = ws["version"]
    if version is None:
        return CheckResult(
            check_id,
            "FAIL",
            f"release version unavailable: {ws['version_error']}",
            hint=(
                "Set a valid version in Cargo.toml [workspace.package] "
                '(for example version = "0.3.1").'
            ),
        )
    hint = (
        "Make every workspace member inherit the version (version.workspace = true) "
        "or repeat the [workspace.package] version; keep Cargo.toml [workspace.package] "
        "as the release source of truth."
    )
    if ws["members_error"]:
        return CheckResult(check_id, "FAIL", ws["members_error"], hint=hint)
    member_dirs: list[Path] = ws["member_dirs"]
    if not member_dirs:
        return CheckResult(check_id, "FAIL", "[workspace] members list is empty", hint=hint)

    details = [f"Cargo.toml [workspace.package]: {version}"]
    problems: list[str] = []
    ok = 0
    total = 0
    for member_dir in member_dirs:
        total += 1
        rel = _relative(root, member_dir)
        package, error = _member_package(member_dir)
        if package is None:
            problems.append(f"{rel}: {error}")
            details.append(f"{rel}: ERROR ({error})")
            continue
        name = package.get("name") if isinstance(package.get("name"), str) else "?"
        value = package.get("version")
        if isinstance(value, dict) and value.get("workspace") is True:
            ok += 1
            details.append(f"{rel} ({name}): version.workspace = true -> {version}")
        elif isinstance(value, str):
            if value == version:
                ok += 1
                details.append(f"{rel} ({name}): version = {value} (matches)")
            else:
                problems.append(f"{rel} ({name}): version {value} != {version}")
                details.append(f"{rel} ({name}): version = {value} (expected {version})")
        elif value is None:
            problems.append(f"{rel} ({name}): no version field in [package]")
            details.append(f"{rel} ({name}): no version field")
        else:
            problems.append(f"{rel} ({name}): unsupported version value {value!r}")
            details.append(f"{rel} ({name}): unsupported version value {value!r}")
    if problems:
        message = (
            f"workspace version {version}; {ok}/{total} member crate(s) inherit or match, "
            f"{len(problems)} problem(s): " + "; ".join(problems)
        )
        return CheckResult(check_id, "FAIL", _clip(message, 360), hint=hint, details=details)
    return CheckResult(
        check_id,
        "PASS",
        f"workspace version {version}; all {total} member crate(s) inherit or match",
        details=details,
    )


def _json_version(*keys: str) -> Callable[[Path], Any]:
    def read(path: Path) -> Any:
        data = _load_json(path)
        current: Any = data
        for key in keys:
            if not isinstance(current, dict) or key not in current:
                raise ValueError(f"missing key {key!r}")
            current = current[key]
        return current

    return read


def _toml_section_value(section: str, key: str) -> Callable[[Path], Any]:
    def read(path: Path) -> Any:
        data = _load_toml(path)
        current: Any = data
        parts = [part for part in section.split(".") if part]
        for part in parts:
            if not isinstance(current, dict) or part not in current:
                raise ValueError(f"missing [{section}] table")
            current = current[part]
        if not isinstance(current, dict) or key not in current:
            where = f"[{section}]" if section else "root"
            raise ValueError(f"missing key {key!r} in {where}")
        return current[key]

    return read


def _toml_root_value(key: str) -> Callable[[Path], Any]:
    return _toml_section_value("", key)


def _align_hint(paths: str, version: str | None) -> str:
    expected = version or "<release version>"
    return (
        f"Set the version in {paths} to {expected} so it matches "
        "Cargo.toml [workspace.package]."
    )


def version_check(
    check_id: str,
    root: Path,
    version: str | None,
    version_error: str | None,
    sources: list[tuple[str, str, Callable[[Path], Any]]],
    hint: str,
    pass_message: str | None = None,
) -> CheckResult:
    if version is None:
        return CheckResult(
            check_id,
            "FAIL",
            f"release version unavailable: {version_error}",
            hint=hint,
        )
    details: list[str] = []
    problems: list[str] = []
    ok = 0
    for label, rel, reader in sources:
        path = root / rel
        try:
            found = reader(path)
        except FileNotFoundError:
            problems.append(f"{label}: {rel} is missing")
            details.append(f"{label} ({rel}): missing")
            continue
        except (OSError, ValueError, KeyError, TypeError) as exc:
            problems.append(f"{label}: {rel}: {_error_text(exc)}")
            details.append(f"{label} ({rel}): error ({_error_text(exc)})")
            continue
        if not isinstance(found, str):
            problems.append(f"{label}: {rel}: version is not a string ({found!r})")
            details.append(f"{label} ({rel}): version is not a string ({found!r})")
            continue
        if found == version:
            ok += 1
            details.append(f"{label} ({rel}): {found} (matches)")
        else:
            problems.append(f"{label}: {rel} has {found}, expected {version}")
            details.append(f"{label} ({rel}): {found} (expected {version})")
    if problems:
        return CheckResult(
            check_id,
            "FAIL",
            _clip("; ".join(problems), 360),
            hint=hint,
            details=details,
        )
    message = pass_message or f"all {ok} source(s) match release version {version}"
    return CheckResult(check_id, "PASS", message, details=details)


def check_versions_lockfiles(
    root: Path, version: str | None, version_error: str | None, ws: dict[str, Any]
) -> CheckResult:
    check_id = "versions.lockfiles"
    hint = (
        f"Refresh stale lockfile entries to {version or '<release version>'} "
        "(run the normal cargo/npm lock refresh for the version bump) and commit them."
    )
    if version is None:
        return CheckResult(
            check_id,
            "FAIL",
            f"release version unavailable: {version_error}",
            hint=hint,
        )
    details: list[str] = []
    problems: list[str] = []
    skipped: list[str] = []
    member_names: list[str] = []
    for member_dir in ws["member_dirs"]:
        package, _error = _member_package(member_dir)
        if package and isinstance(package.get("name"), str):
            member_names.append(package["name"])
    member_names = sorted(set(member_names))

    def lock_entries(path: Path) -> dict[str, list[str]]:
        data = _load_toml(path)
        packages = data.get("package", [])
        if not isinstance(packages, list):
            raise ValueError("no [[package]] entries")
        entries: dict[str, list[str]] = {}
        for entry in packages:
            if not isinstance(entry, dict):
                continue
            name = entry.get("name")
            ver = entry.get("version")
            if isinstance(name, str) and isinstance(ver, str):
                entries.setdefault(name, []).append(ver)
        return entries

    # 1. Root Cargo.lock: every workspace crate package must carry the release version.
    lock = root / "Cargo.lock"
    root_matched = 0
    if lock.is_file():
        try:
            entries = lock_entries(lock)
        except (OSError, ValueError) as exc:
            problems.append(f"Cargo.lock: {_error_text(exc)}")
            details.append(f"Cargo.lock: ERROR ({_error_text(exc)})")
        else:
            for name in member_names:
                versions = entries.get(name)
                if not versions:
                    problems.append(f"Cargo.lock: workspace package {name} is missing")
                    details.append(f"Cargo.lock {name}: missing")
                elif all(v == version for v in versions):
                    root_matched += 1
                    details.append(f"Cargo.lock {name}: {versions[0]} (matches)")
                else:
                    problems.append(
                        f"Cargo.lock: {name} has {', '.join(versions)}, expected {version}"
                    )
                    details.append(
                        f"Cargo.lock {name}: {', '.join(versions)} (expected {version})"
                    )
            if not member_names:
                skipped.append("Cargo.lock: no workspace member package names found")
    else:
        skipped.append("Cargo.lock: file missing (skipped)")

    # 2. Studio Tauri lockfile: uw-studio plus any workspace crates present must match.
    studio_lock = root / "studio" / "src-tauri" / "Cargo.lock"
    studio_matched = 0
    if studio_lock.is_file():
        try:
            entries = lock_entries(studio_lock)
        except (OSError, ValueError) as exc:
            problems.append(f"studio/src-tauri/Cargo.lock: {_error_text(exc)}")
            details.append(f"studio/src-tauri/Cargo.lock: ERROR ({_error_text(exc)})")
        else:
            if "uw-studio" not in entries:
                problems.append("studio/src-tauri/Cargo.lock: package uw-studio is missing")
                details.append("studio/src-tauri/Cargo.lock uw-studio: missing")
            targets = sorted(
                name
                for name in entries
                if name == "uw-studio" or name in member_names
            )
            for name in targets:
                versions = entries[name]
                if all(v == version for v in versions):
                    studio_matched += 1
                    details.append(
                        f"studio/src-tauri/Cargo.lock {name}: {versions[0]} (matches)"
                    )
                else:
                    problems.append(
                        f"studio/src-tauri/Cargo.lock: {name} has "
                        f"{', '.join(versions)}, expected {version}"
                    )
                    details.append(
                        f"studio/src-tauri/Cargo.lock {name}: {', '.join(versions)} "
                        f"(expected {version})"
                    )
    else:
        skipped.append("studio/src-tauri/Cargo.lock: file missing (skipped)")

    # 3. Studio npm lockfile root entries.
    npm_lock = root / "studio" / "package-lock.json"
    if npm_lock.is_file():
        try:
            data = _load_json(npm_lock)
        except (OSError, ValueError) as exc:
            problems.append(f"studio/package-lock.json: {_error_text(exc)}")
            details.append(f"studio/package-lock.json: ERROR ({_error_text(exc)})")
        else:
            if not isinstance(data, dict):
                problems.append("studio/package-lock.json: root is not a JSON object")
                details.append("studio/package-lock.json: root is not a JSON object")
            else:
                node = data.get("version")
                if not isinstance(node, str):
                    problems.append("studio/package-lock.json: missing root version")
                    details.append("studio/package-lock.json: missing root version")
                elif node != version:
                    problems.append(
                        f"studio/package-lock.json: version {node}, expected {version}"
                    )
                    details.append(
                        f"studio/package-lock.json: version {node} (expected {version})"
                    )
                else:
                    details.append(
                        f"studio/package-lock.json: root version {node} (matches)"
                    )
                packages = data.get("packages")
                if isinstance(packages, dict) and isinstance(packages.get(""), dict):
                    pkg_version = packages[""].get("version")
                    if pkg_version is not None:
                        if pkg_version == version:
                            details.append(
                                'studio/package-lock.json: packages[""].version '
                                f"{pkg_version} (matches)"
                            )
                        else:
                            problems.append(
                                'studio/package-lock.json: packages[""].version '
                                f"{pkg_version}, expected {version}"
                            )
                            details.append(
                                'studio/package-lock.json: packages[""].version '
                                f"{pkg_version} (expected {version})"
                            )
    else:
        skipped.append("studio/package-lock.json: file missing (skipped)")

    if problems:
        return CheckResult(
            check_id,
            "FAIL",
            _clip("; ".join(problems), 360),
            hint=hint,
            details=details,
        )
    if skipped:
        return CheckResult(
            check_id,
            "WARN",
            f"lockfiles match {version} where present; skipped: " + "; ".join(skipped),
            hint="Restore the missing lockfile or ignore this warning if the checkout does not track it.",
            details=details,
        )
    message = (
        f"Cargo.lock ({root_matched}/{len(member_names)} workspace crates), "
        f"studio/src-tauri/Cargo.lock ({studio_matched} packages) and "
        f"studio/package-lock.json match {version}"
    )
    return CheckResult(check_id, "PASS", message, details=details)


# --------------------------------------------------------------------------- docs and changelog


def check_versions_docs(root: Path, version: str | None, version_error: str | None) -> CheckResult:
    check_id = "versions.docs"
    expected = version or "<release version>"
    hint = (
        f"Update the README release badge/status/download names, "
        f".github/workflows/release.yml default tag and .github/release-notes/v{expected}.md "
        f"for {expected}."
    )
    if version is None:
        return CheckResult(
            check_id,
            "FAIL",
            f"release version unavailable: {version_error}",
            hint=hint,
        )
    details: list[str] = []
    problems: list[str] = []
    skipped: list[str] = []

    readme = root / "README.md"
    if readme.is_file():
        text = _read_text(readme)
        markers = [
            (
                "README release badge",
                re.compile(r"badge/release-v(" + VERSION_PATTERN + r")"),
            ),
            (
                "README status line",
                re.compile(r"\*\*Status \(`?v?(" + VERSION_PATTERN + r")`?"),
            ),
            (
                "README setup installer name",
                re.compile(r"uw-v(" + VERSION_PATTERN + r")-setup\.exe"),
            ),
            (
                "README portable zip name",
                re.compile(r"uw-v(" + VERSION_PATTERN + r")-windows-x64\.zip"),
            ),
        ]
        readme_markers_found = 0
        for label, pattern in markers:
            found = sorted(set(pattern.findall(text)))
            if not found:
                skipped.append(f"{label}: marker not found in README.md")
                continue
            readme_markers_found += 1
            for value in found:
                if value == version:
                    details.append(f"{label}: v{value} (matches)")
                else:
                    problems.append(f"{label}: v{value} != v{version}")
                    details.append(f"{label}: v{value} (expected v{version})")
        if readme_markers_found == 0:
            skipped.append("README.md: no release version markers found")
    else:
        skipped.append("README.md: file missing")

    release_yml = root / ".github" / "workflows" / "release.yml"
    if release_yml.is_file():
        text = _read_text(release_yml)
        defaults = re.findall(
            r"^\s*default:\s*['\"]v(" + VERSION_PATTERN + r")['\"]", text, re.M
        )
        if not defaults:
            skipped.append(".github/workflows/release.yml: no default version tag found")
        else:
            for value in sorted(set(defaults)):
                if value == version:
                    details.append(
                        f".github/workflows/release.yml default tag: v{value} (matches)"
                    )
                else:
                    problems.append(
                        f".github/workflows/release.yml default tag: v{value} != v{version}"
                    )
                    details.append(
                        f".github/workflows/release.yml default tag: v{value} "
                        f"(expected v{version})"
                    )
    else:
        skipped.append(".github/workflows/release.yml: file missing")

    notes = root / ".github" / "release-notes" / f"v{version}.md"
    if notes.is_file():
        details.append(f".github/release-notes/v{version}.md: present")
    else:
        problems.append(
            f".github/release-notes/v{version}.md: missing (release workflow requires it)"
        )
        details.append(f".github/release-notes/v{version}.md: missing")

    vscode_readme = root / "editors" / "vscode" / "README.md"
    if vscode_readme.is_file():
        text = _read_text(vscode_readme)
        match = re.search(r"^###\s+(" + VERSION_PATTERN + r")\b", text, re.M)
        if match:
            value = match.group(1)
            if value == version:
                details.append(f"editors/vscode/README.md heading: {value} (matches)")
            else:
                problems.append(
                    f"editors/vscode/README.md top version heading: {value} != {version}"
                )
                details.append(
                    f"editors/vscode/README.md heading: {value} (expected {version})"
                )
        else:
            skipped.append("editors/vscode/README.md: no '### <version>' heading found")
    else:
        skipped.append("editors/vscode/README.md: file missing")

    if problems:
        return CheckResult(
            check_id, "FAIL", _clip("; ".join(problems), 360), hint=hint, details=details
        )
    if skipped:
        return CheckResult(
            check_id,
            "WARN",
            f"documented version markers match {version} where present; skipped: "
            + "; ".join(skipped),
            hint="Add the missing release version marker or ignore this warning if the file is intentionally absent.",
            details=details,
        )
    return CheckResult(
        check_id,
        "PASS",
        f"README markers, release workflow default tag, release notes file and "
        f"VS Code README heading match {version}",
        details=details,
    )


def _version_key(version: str) -> tuple[int, int, int]:
    match = re.match(r"^(\d+)\.(\d+)\.(\d+)", version)
    if not match:
        return (0, 0, 0)
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


def check_changelog(root: Path, version: str | None, version_error: str | None) -> CheckResult:
    check_id = "changelog.version-heading"
    expected = version or "<release version>"
    hint = (
        f'Add or fix the release heading `## [{expected}] - YYYY-MM-DD` in CHANGELOG.md '
        f"(below `## Unreleased`) and keep the existing `## [x.y.z] - YYYY-MM-DD` form."
    )
    if version is None:
        return CheckResult(
            check_id,
            "FAIL",
            f"release version unavailable: {version_error}",
            hint=hint,
        )
    path = root / "CHANGELOG.md"
    try:
        text = _read_text(path)
    except OSError as exc:
        return CheckResult(
            check_id, "FAIL", f"cannot read CHANGELOG.md: {_error_text(exc)}", hint=hint
        )

    valid: list[dict[str, Any]] = []
    nonstandard: list[tuple[str, int, str]] = []
    bad_dates: list[tuple[str, int, str]] = []
    for lineno, line in enumerate(text.splitlines(), 1):
        match = SECTION_LINE_RE.match(line)
        if not match:
            continue
        heading = match.group(1).strip()
        if heading.lower() == "unreleased":
            continue
        strict = STRICT_HEADING_RE.match(heading)
        if strict:
            ver, date_text = strict.group(1), strict.group(2)
            try:
                _dt.date.fromisoformat(date_text)
            except ValueError:
                bad_dates.append((ver, lineno, heading))
                continue
            valid.append({"version": ver, "date": date_text, "line": lineno})
            continue
        loose = LOOSE_HEADING_RE.match(heading)
        if loose:
            nonstandard.append((loose.group(1), lineno, heading))

    details: list[str] = []
    for entry in valid:
        details.append(
            f"CHANGELOG.md line {entry['line']}: ## [{entry['version']}] - {entry['date']}"
        )
    for ver, lineno, heading in nonstandard:
        details.append(
            f"CHANGELOG.md line {lineno}: nonstandard heading '## {heading}' "
            f"(version {ver}; expected `## [{ver}] - YYYY-MM-DD`)"
        )
    for ver, lineno, heading in bad_dates:
        details.append(
            f"CHANGELOG.md line {lineno}: invalid date in heading '## {heading}'"
        )

    matching = [entry for entry in valid if entry["version"] == version]
    matching_nonstandard = [item for item in nonstandard if item[0] == version]
    matching_bad_date = [item for item in bad_dates if item[0] == version]

    if matching_bad_date:
        lineno, heading = matching_bad_date[0][1], matching_bad_date[0][2]
        return CheckResult(
            check_id,
            "FAIL",
            f'CHANGELOG.md heading for {version} has an invalid date at line {lineno}: "## {heading}"',
            hint=hint,
            details=details,
        )
    if matching:
        warnings: list[str] = []
        if len(matching) > 1:
            lines = ", ".join(str(entry["line"]) for entry in matching)
            warnings.append(f"duplicate headings for {version} at lines {lines}")
        if matching_nonstandard:
            warnings.append(
                f"nonstandard heading for {version} also present at line "
                f"{matching_nonstandard[0][1]}"
            )
        latest = max(valid, key=lambda entry: (_version_key(entry["version"]), entry["line"]))
        if latest["version"] != version:
            warnings.append(
                f"newest released heading is {latest['version']} at line {latest['line']}, "
                f"but release version is {version}"
            )
        first = matching[0]
        message = f'CHANGELOG.md has "## [{version}] - {first["date"]}" at line {first["line"]}'
        if warnings:
            return CheckResult(
                check_id,
                "WARN",
                message + "; " + "; ".join(warnings),
                hint=(
                    f'Keep one `## [{version}] - YYYY-MM-DD` heading for {version} and put '
                    "the newest release heading at the top below `## Unreleased`."
                ),
                details=details,
            )
        return CheckResult(check_id, "PASS", message, details=details)
    if matching_nonstandard:
        lineno, heading = matching_nonstandard[0][1], matching_nonstandard[0][2]
        return CheckResult(
            check_id,
            "FAIL",
            f'CHANGELOG.md heading for {version} at line {lineno} is not in '
            f'"## [{version}] - YYYY-MM-DD" form: "## {heading}"',
            hint=hint,
            details=details,
        )
    if not details:
        details.append("No version headings found in CHANGELOG.md")
    return CheckResult(
        check_id,
        "FAIL",
        f"CHANGELOG.md has no heading for release version {version}",
        hint=hint,
        details=details,
    )


# --------------------------------------------------------------------------- helper scripts


def _run_script(
    root: Path, rel_script: str, args: list[str], timeout: int
) -> tuple[subprocess.CompletedProcess[str] | None, str | None]:
    script = root / rel_script
    if not script.is_file():
        return None, f"{rel_script} is missing"
    env = dict(os.environ)
    env["UW_NO_SELF_UPDATE"] = "1"
    try:
        proc = subprocess.run(
            [sys.executable, str(script), *args],
            cwd=str(root),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            env=env,
        )
    except subprocess.TimeoutExpired:
        return None, f"{rel_script} timed out after {timeout}s"
    except OSError as exc:
        return None, f"cannot run {rel_script}: {_error_text(exc)}"
    return proc, None


def check_zed_rev(root: Path) -> CheckResult:
    check_id = "zed.rev"
    hint = (
        "Commit and push the grammar under editors/tree-sitter-uw, then run "
        "`python tools/update_zed_rev.py` to pin rev to the new HEAD and commit "
        "editors/zed/extension.toml."
    )
    proc, error = _run_script(root, "tools/update_zed_rev.py", ["--check"], timeout=30)
    if error:
        return CheckResult(check_id, "FAIL", error, hint=hint)
    assert proc is not None
    combined = "\n".join(part for part in (proc.stdout, proc.stderr) if part).strip()
    lines = [line for line in combined.splitlines() if line.strip()]
    details = lines or [f"exit code {proc.returncode}"]
    if proc.returncode == 0:
        message = lines[-1] if lines else "tools/update_zed_rev.py --check passed"
        return CheckResult(check_id, "PASS", _clip(message, 360), details=details)
    reason = lines[-1] if lines else f"tools/update_zed_rev.py --check exited {proc.returncode}"
    return CheckResult(
        check_id,
        "FAIL",
        f"pinned Zed grammar rev is invalid or stale: {_clip(reason, 320)}",
        hint=hint,
        details=details,
    )


def _zed_grammar_path(root: Path) -> str:
    manifest = root / "editors" / "zed" / "extension.toml"
    try:
        data = _load_toml(manifest)
        path = data.get("grammars", {}).get("uw", {}).get("path")
        if isinstance(path, str) and path.strip():
            return path.strip().replace("\\", "/").strip("/")
    except (OSError, ValueError, AttributeError, TypeError):
        pass
    return "editors/tree-sitter-uw"


def check_zed_grammar_worktree(root: Path) -> CheckResult:
    check_id = "zed.grammar-worktree"
    grammar_path = _zed_grammar_path(root)
    hint = (
        f"Commit the changes under {grammar_path}, then run "
        "`python tools/update_zed_rev.py` so the pinned rev includes them."
    )
    try:
        proc = subprocess.run(
            [
                "git",
                "--no-optional-locks",
                "-C",
                str(root),
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--",
                grammar_path,
            ],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=30,
        )
    except FileNotFoundError:
        return CheckResult(
            check_id,
            "WARN",
            "git was not found on PATH; grammar worktree check skipped",
            hint="Install git or commit grammar changes before pinning the Zed rev.",
        )
    except subprocess.TimeoutExpired:
        return CheckResult(
            check_id,
            "WARN",
            "git status timed out after 30s; grammar worktree check skipped",
            hint=hint,
        )
    except OSError as exc:
        return CheckResult(
            check_id,
            "WARN",
            f"cannot run git status: {_error_text(exc)}; grammar worktree check skipped",
            hint=hint,
        )
    combined = "\n".join(part for part in (proc.stdout, proc.stderr) if part)
    if proc.returncode != 0:
        if "not a git repository" in combined.lower():
            return CheckResult(
                check_id,
                "WARN",
                "checkout is not a git work tree; grammar worktree check skipped",
                hint="Run this check inside the git checkout to see uncommitted grammar changes.",
            )
        reason = next((line.strip() for line in combined.splitlines() if line.strip()), f"exit {proc.returncode}")
        return CheckResult(
            check_id,
            "WARN",
            f"git status failed: {_clip(reason, 240)}; grammar worktree check skipped",
            hint=hint,
        )
    dirty = [line for line in proc.stdout.splitlines() if line.strip()]
    if dirty:
        return CheckResult(
            check_id,
            "WARN",
            f"{grammar_path}: {len(dirty)} uncommitted or untracked grammar change(s); "
            "the pinned rev cannot include them",
            hint=hint,
            details=dirty,
        )
    return CheckResult(
        check_id,
        "PASS",
        f"{grammar_path}: no uncommitted grammar changes",
        details=[f"git status --porcelain -- {grammar_path}: clean"],
    )


def check_editor_assets(root: Path, uw: str | None = None) -> CheckResult:
    check_id = "editor-assets.generated"
    hint = (
        "Run `python tools/gen_editor_assets.py` (add `--uw PATH` when `uw` is not "
        "found automatically), review the regenerated files under editors/ and "
        "studio/src/generated/, and commit them."
    )
    args = ["--check"]
    if uw:
        args += ["--uw", str(uw)]
    proc, error = _run_script(root, "tools/gen_editor_assets.py", args, timeout=180)
    if error:
        return CheckResult(check_id, "FAIL", error, hint=hint)
    assert proc is not None
    combined = "\n".join(part for part in (proc.stdout, proc.stderr) if part).strip()
    lines = [line for line in combined.splitlines() if line.strip()]
    detail_lines = lines or [f"exit code {proc.returncode}"]
    if proc.returncode == 0:
        message = "generated editor assets are up to date (tools/gen_editor_assets.py --check exited 0)"
        return CheckResult(check_id, "PASS", message, details=detail_lines)
    excerpt = " | ".join(_clip(line, 160) for line in lines[:4])
    tail = f": {excerpt}" if excerpt else ""
    return CheckResult(
        check_id,
        "FAIL",
        f"tools/gen_editor_assets.py --check failed (exit {proc.returncode}){tail}",
        hint=hint,
        details=detail_lines,
    )


def check_std_docs(root: Path) -> CheckResult:
    check_id = "std-docs.generated"
    hint = (
        "Run `python tools/gen_std_docs.py`, review the regenerated pages under docs/std/, "
        "and commit them (update the std doc comments first when they changed)."
    )
    proc, error = _run_script(root, "tools/gen_std_docs.py", ["--check"], timeout=120)
    if error:
        return CheckResult(check_id, "FAIL", error, hint=hint)
    assert proc is not None
    combined = "\n".join(part for part in (proc.stdout, proc.stderr) if part).strip()
    lines = [line for line in combined.splitlines() if line.strip()]
    detail_lines = lines or [f"exit code {proc.returncode}"]
    if proc.returncode == 0:
        message = "generated std docs are up to date (tools/gen_std_docs.py --check exited 0)"
        return CheckResult(check_id, "PASS", message, details=detail_lines)
    excerpt = " | ".join(_clip(line, 160) for line in lines[:4])
    tail = f": {excerpt}" if excerpt else ""
    return CheckResult(
        check_id,
        "FAIL",
        f"tools/gen_std_docs.py --check failed (exit {proc.returncode}){tail}",
        hint=hint,
        details=detail_lines,
    )


# --------------------------------------------------------------------------- orchestration


def run_checks(root: Path, uw: str | None = None) -> dict[str, Any]:
    root = Path(root).resolve()
    ws = discover_workspace(root)
    version = ws["version"]
    version_error = ws["version_error"]

    results: list[CheckResult] = [
        check_versions_cargo_workspace(root, ws),
        version_check(
            "versions.studio-frontend",
            root,
            version,
            version_error,
            [
                (
                    "Studio frontend package.json",
                    "studio/package.json",
                    _json_version("version"),
                )
            ],
            hint=_align_hint("studio/package.json", version),
        ),
        version_check(
            "versions.studio-tauri",
            root,
            version,
            version_error,
            [
                (
                    "Studio Tauri Cargo.toml",
                    "studio/src-tauri/Cargo.toml",
                    _toml_section_value("package", "version"),
                ),
                (
                    "Studio Tauri config",
                    "studio/src-tauri/tauri.conf.json",
                    _json_version("version"),
                ),
            ],
            hint=_align_hint(
                "studio/src-tauri/Cargo.toml and studio/src-tauri/tauri.conf.json",
                version,
            ),
        ),
        check_versions_lockfiles(root, version, version_error, ws),
        version_check(
            "versions.vscode",
            root,
            version,
            version_error,
            [
                (
                    "VS Code extension manifest",
                    "editors/vscode/package.json",
                    _json_version("version"),
                )
            ],
            hint=_align_hint("editors/vscode/package.json", version),
        ),
        version_check(
            "versions.zed-extension",
            root,
            version,
            version_error,
            [
                (
                    "Zed extension manifest",
                    "editors/zed/extension.toml",
                    _toml_root_value("version"),
                )
            ],
            hint=_align_hint("editors/zed/extension.toml", version),
        ),
        version_check(
            "versions.tree-sitter",
            root,
            version,
            version_error,
            [
                (
                    "Tree-sitter npm manifest",
                    "editors/tree-sitter-uw/package.json",
                    _json_version("version"),
                ),
                (
                    "Tree-sitter metadata",
                    "editors/tree-sitter-uw/tree-sitter.json",
                    _json_version("metadata", "version"),
                ),
            ],
            hint=_align_hint(
                "editors/tree-sitter-uw/package.json and "
                "editors/tree-sitter-uw/tree-sitter.json metadata.version",
                version,
            ),
        ),
        check_versions_docs(root, version, version_error),
        check_changelog(root, version, version_error),
        check_zed_rev(root),
        check_zed_grammar_worktree(root),
        check_editor_assets(root, uw),
        check_std_docs(root),
    ]

    counts = {"PASS": 0, "WARN": 0, "FAIL": 0}
    for result in results:
        counts[result.status] += 1
    return {
        "root": str(root),
        "version": version,
        "ok": counts["FAIL"] == 0,
        "summary": {
            "pass": counts["PASS"],
            "warn": counts["WARN"],
            "fail": counts["FAIL"],
        },
        "checks": [result.to_dict() for result in results],
    }


def render_text(payload: dict[str, Any], verbose: bool = False) -> str:
    lines = [
        f"UW release check  root: {payload['root']}",
        f"release version: {payload['version'] or 'UNKNOWN'}",
        "",
    ]
    for check in payload["checks"]:
        lines.append(f"{check['status']:<4}  {check['id']}  {check['message']}")
        if check.get("hint"):
            lines.append(f"      hint: {check['hint']}")
        if verbose:
            for detail in check.get("details", []):
                lines.append(f"      - {detail}")
    summary = payload["summary"]
    lines.append("")
    lines.append(
        f"Summary: {summary['pass']} PASS, {summary['warn']} WARN, {summary['fail']} FAIL"
    )
    if payload["ok"]:
        lines.append("Result: OK")
    else:
        lines.append(f"Result: FAILED ({summary['fail']} failing check(s))")
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="release_check.py",
        description=(
            "Read-only release readiness check for UW (universal_warband): version "
            "consistency, CHANGELOG heading, Zed grammar rev, generated editor assets "
            "and generated std docs."
        ),
        epilog=(
            "Checks: versions.cargo-workspace, versions.studio-frontend, "
            "versions.studio-tauri, versions.lockfiles, versions.vscode, "
            "versions.zed-extension, versions.tree-sitter, versions.docs, "
            "changelog.version-heading, zed.rev, zed.grammar-worktree, "
            "editor-assets.generated, std-docs.generated.\n\n"
            "Exit codes: 0 = no FAIL (PASS and WARN allowed); 1 = at least one FAIL.\n\n"
            "Examples:\n"
            "  python tools/release_check.py\n"
            "  python tools/release_check.py --verbose\n"
            "  python tools/release_check.py --json\n"
            "  python tools/release_check.py --uw target/debug/uw.exe"
        ),
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="print machine-readable JSON instead of the text report",
    )
    parser.add_argument(
        "--verbose",
        "-v",
        action="store_true",
        help="print every detail line of each check in text mode (JSON always includes details)",
    )
    parser.add_argument(
        "--root",
        metavar="PATH",
        default=None,
        help="repository root to inspect (default: parent directory of tools/)",
    )
    parser.add_argument(
        "--uw",
        metavar="PATH",
        default=None,
        help="uw binary passed to tools/gen_editor_assets.py --check",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    root = Path(args.root).expanduser().resolve() if args.root else DEFAULT_ROOT
    payload = run_checks(root, uw=args.uw)
    if args.json:
        print(json.dumps(payload, indent=2, ensure_ascii=False))
    else:
        print(render_text(payload, verbose=args.verbose))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
