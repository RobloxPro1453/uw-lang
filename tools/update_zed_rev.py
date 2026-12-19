#!/usr/bin/env python3
"""Update the pinned grammar revision (`rev`) of the Zed extension.

`editors/zed/extension.toml` declares the UW tree-sitter grammar under
`[grammars.uw]` with a repository URL, a commit SHA (`rev`) and the grammar
directory inside that repository (`path`).  Zed checks the grammar out with
`git fetch --depth 1 origin <rev>` and `git checkout <rev>`
(`crates/extension/src/extension_builder.rs` in zed-industries/zed), so `rev`
must name a commit that exists in the repository and contains
`<path>/grammar.js` and `<path>/src/parser.c`.

This tool resolves the target ref with `git rev-parse --verify <ref>^{commit}`
(default: HEAD), refuses commits that do not contain the grammar files or that
would ignore uncommitted grammar changes, then atomically rewrites only the
`rev` line inside `[grammars.uw]`.  It never runs `git add`, `git commit` or
`git push`: commit and push the grammar first, then pin its SHA here.

Run:
  python tools/update_zed_rev.py                     # pin rev to HEAD
  python tools/update_zed_rev.py --rev <ref>         # pin rev to another commit-ish
  python tools/update_zed_rev.py --dry-run           # show the change, write nothing
  python tools/update_zed_rev.py --check             # validate the pinned rev
  python tools/update_zed_rev.py --check --rev <ref> # pinned rev must equal <ref>
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = Path("editors") / "zed" / "extension.toml"
SECTION = "grammars.uw"
DEFAULT_GRAMMAR_PATH = "editors/tree-sitter-uw"
GRAMMAR_FILES = ("grammar.js", "src/parser.c")

COMMIT_SHA = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")
SECTION_HEADER = re.compile(r"^\[([^\[\]]+)\]\s*(?:#.*)?$")
KEY_VALUE = re.compile(
    r"""^(\s*)([A-Za-z0-9_-]+)(\s*=\s*)(["'])(.*?)\4(\s*(?:#.*)?)$"""
)
REV_LINE = re.compile(
    r"""^(\s*rev\s*=\s*)(["'])([^"']*)\2(\s*(?:#.*)?)$"""
)


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    return 1


def git(args, cwd=ROOT):
    try:
        return subprocess.run(
            ["git", *args],
            cwd=str(cwd),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except FileNotFoundError:
        raise SystemExit("error: `git` was not found on PATH")


def read_manifest(path):
    try:
        raw = path.read_bytes()
    except OSError as error:
        raise SystemExit(f"error: cannot read {path}: {error}")
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError as error:
        raise SystemExit(f"error: {path} is not valid UTF-8: {error}")


def section_fields(text, section):
    """Return the string keys and values of one TOML section (line based)."""
    fields = {}
    current = None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            match = SECTION_HEADER.match(stripped)
            current = (
                match.group(1).strip()
                if match and not stripped.startswith("[[")
                else None
            )
            continue
        if current != section or not stripped or stripped.startswith("#"):
            continue
        match = KEY_VALUE.match(line)
        if match:
            fields[match.group(2)] = match.group(5)
    return fields


def replace_rev_line(text, section, new_sha):
    """Rewrite exactly one `rev` assignment inside `section`, preserving line endings."""
    lines = text.splitlines(keepends=True)
    current = None
    replaced = 0
    result = []
    for line in lines:
        body = line.rstrip("\r\n")
        ending = line[len(body):]
        stripped = body.strip()
        if stripped.startswith("["):
            match = SECTION_HEADER.match(stripped)
            current = (
                match.group(1).strip()
                if match and not stripped.startswith("[[")
                else None
            )
            result.append(line)
            continue
        if current == section:
            match = REV_LINE.match(body)
            if match:
                if replaced:
                    raise SystemExit(
                        f"error: more than one `rev` key in [{section}] of {MANIFEST.as_posix()}"
                    )
                quote = match.group(2)
                result.append(
                    f"{match.group(1)}{quote}{new_sha}{quote}{match.group(4)}{ending}"
                )
                replaced += 1
                continue
        result.append(line)
    if replaced != 1:
        raise SystemExit(
            f"error: no `rev` key found in [{section}] of {MANIFEST.as_posix()}"
        )
    return "".join(result)


def normalize_grammar_path(raw):
    cleaned = raw.strip().replace("\\", "/").strip("/")
    if cleaned in ("", "."):
        return ""
    return cleaned


def resolve_commit(ref):
    proc = git(["rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"])
    if proc.returncode != 0 or not proc.stdout.strip():
        raise SystemExit(f"error: cannot resolve git revision '{ref}' to a commit")
    sha = proc.stdout.strip().splitlines()[-1].strip()
    if not COMMIT_SHA.match(sha):
        raise SystemExit(f"error: unexpected commit id from git rev-parse: {sha!r}")
    return sha


def missing_grammar_files(sha, grammar_path):
    prefix = f"{grammar_path}/" if grammar_path else ""
    missing = []
    for relative in GRAMMAR_FILES:
        path = prefix + relative
        proc = git(["cat-file", "-e", f"{sha}:{path}"])
        if proc.returncode != 0:
            missing.append(path)
    return missing


def grammar_is_dirty(grammar_path):
    proc = git(
        [
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--",
            grammar_path or ".",
        ]
    )
    if proc.returncode != 0:
        raise SystemExit(f"error: `git status` failed: {proc.stderr.strip()}")
    return proc.stdout.strip()


def atomic_write(path, text):
    """Write `text` to a temporary sibling, then replace `path` atomically."""
    fd, tmp_name = tempfile.mkstemp(
        prefix=path.name + ".", suffix=".tmp", dir=str(path.parent)
    )
    tmp_path = Path(tmp_name)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
            handle.flush()
            os.fsync(handle.fileno())
        try:
            shutil.copymode(path, tmp_path)
        except OSError:
            pass
        os.replace(tmp_path, path)
    except BaseException:
        try:
            tmp_path.unlink()
        except OSError:
            pass
        raise


def load_manifest_fields(manifest_path):
    text = read_manifest(manifest_path)
    fields = section_fields(text, SECTION)
    if "rev" not in fields:
        raise SystemExit(
            f"error: [{SECTION}] has no `rev` key in {MANIFEST.as_posix()}"
        )
    return text, fields


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Pin the Zed extension grammar `rev` to a git commit that contains the grammar."
    )
    parser.add_argument(
        "--rev",
        metavar="REF",
        help="git revision resolved with `git rev-parse` (default: HEAD)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="validate the pinned rev and do not write",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="print the planned change and do not write",
    )
    args = parser.parse_args(argv)
    if args.check and args.dry_run:
        parser.error("--check and --dry-run cannot be combined")

    manifest_path = ROOT / MANIFEST
    text, fields = load_manifest_fields(manifest_path)
    pinned = fields["rev"]
    grammar_path = normalize_grammar_path(fields.get("path", DEFAULT_GRAMMAR_PATH))
    display_path = grammar_path or "."
    repository = fields.get("repository")

    if args.check:
        if not COMMIT_SHA.match(pinned):
            return fail(f"pinned rev '{pinned}' is not a full commit SHA")
        if resolve_commit(pinned) != pinned:
            return fail(f"pinned rev '{pinned}' did not resolve to itself")
        missing = missing_grammar_files(pinned, grammar_path)
        if missing:
            return fail(
                f"pinned rev {pinned} does not contain the grammar files: {', '.join(missing)}"
            )
        if args.rev is not None:
            target = resolve_commit(args.rev)
            if target != pinned:
                return fail(
                    "pinned rev is stale: "
                    f"extension.toml has {pinned}, but {args.rev} resolves to {target}"
                )
            print(
                f"OK: rev {pinned} matches {args.rev} and contains {display_path}/grammar.js and {display_path}/src/parser.c"
            )
        else:
            print(
                f"OK: rev {pinned} is a commit containing {display_path}/grammar.js and {display_path}/src/parser.c"
            )
        return 0

    dirty = grammar_is_dirty(grammar_path)
    if dirty:
        detail = "\n".join(f"  {line}" for line in dirty.splitlines())
        return fail(
            f"uncommitted changes under {display_path}:\n{detail}\n"
            "commit and push the grammar first, then run this script again"
        )

    target_ref = args.rev if args.rev is not None else "HEAD"
    target = resolve_commit(target_ref)
    missing = missing_grammar_files(target, grammar_path)
    if missing:
        return fail(
            f"commit {target} (from {target_ref}) does not contain the grammar files: {', '.join(missing)}\n"
            f"commit and push `{display_path}` first, then run this script again"
        )

    if target == pinned:
        print(
            f"already up to date: rev = {pinned} ({display_path}/grammar.js and {display_path}/src/parser.c present)"
        )
        return 0

    updated = replace_rev_line(text, SECTION, target)
    check_fields = section_fields(updated, SECTION)
    expected_fields = dict(fields)
    expected_fields["rev"] = target
    if check_fields != expected_fields:
        raise SystemExit("error: internal check failed; extension.toml was not written")

    if args.dry_run:
        print(f"dry run: would update rev in {MANIFEST.as_posix()}")
        print(f"  from: {pinned}")
        print(f"  to:   {target} (from {target_ref})")
        if repository:
            print(f"  repository: {repository}")
        return 0

    atomic_write(manifest_path, updated)
    if manifest_path.read_bytes().decode("utf-8") != updated:
        raise SystemExit(
            f"error: {MANIFEST.as_posix()} did not read back as written"
        )
    print(f"updated {MANIFEST.as_posix()}:")
    print(f"  rev: {pinned} -> {target} ({target_ref})")
    if repository:
        print(f"  repository: {repository}")
    print(
        f"next: review and commit {MANIFEST.as_posix()}; push the grammar commit before reinstalling the extension"
    )
    print("this script never commits or pushes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
