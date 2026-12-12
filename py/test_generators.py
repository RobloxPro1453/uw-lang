#!/usr/bin/env python3
"""Regen-diff gate for the kit-derived TOML generators with no Rust-side test:
hooks_meta (-> kit-meta/hooks.toml) and event_tables (-> kit-meta/event_tables.toml).

What it does, in order:
  1. Structural validation of the committed files (always, kit-free): every hooks.toml
     section names a module_scripts.py line and only known channels; every event_tables
     entry has a unique name, a known table/certainty and header_triggers.py evidence.
  2. Regen-diff, when a kit is found (UW_KIT_DIR, else the repo's Module_system 1.171,
     else %LOCALAPPDATA%\\uw\\Module_system 1.171): both generators are re-run into a temp
     dir - hooks_meta under Python 2.7 (UW_PYTHON27 or C:\\Python27\\python.exe) inside a
     temp staging copy of the kit's *.py files - and byte-compared with the committed
     files. A hand-edited committed file therefore fails here.

UW_REGEN_REQUIRE=1 turns a missing kit or Python 2.7 into a hard failure instead of a
notice; CI sets it (its regen step provides both), so the gate cannot silently skip there.
Run: python py/test_generators.py
"""
import difflib
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PY = os.path.join(ROOT, "py")
META = os.path.join(ROOT, "kit-meta")
REQUIRE = os.environ.get("UW_REGEN_REQUIRE") == "1"

HOOK_CHANNELS = {"trigger_result", "result_string", "s0", "reg0"}
EVENT_TABLES = {"simple_triggers", "mission_templates", "scene_props", "items",
                "presentations", "map_icons", "triggers", "any"}
EVENT_CERTAINTY = {"comment", "inferred", "alias", "unrestricted"}


def find_kit():
    cands = [os.environ.get("UW_KIT_DIR"),
             os.path.join(ROOT, "Module_system 1.171"),
             os.path.join(os.environ.get("LOCALAPPDATA", ""), "uw", "Module_system 1.171")]
    for c in cands:
        if c and os.path.isfile(os.path.join(c, "header_triggers.py")):
            return c
    return None


def find_py27():
    for c in (os.environ.get("UW_PYTHON27"), r"C:\Python27\python.exe"):
        if c and os.path.isfile(c):
            return c
    return None


def structural_hooks(path, fails):
    text = open(path, encoding="utf-8").read()
    sections = re.split(r"(?m)^\[([^\n]+)\]\s*$", text)
    # split -> [prelude, name, body, name, body, ...]
    names = sections[1::2]
    if not names:
        fails.append("hooks.toml: no sections")
        return
    for i, name in enumerate(names):
        body = sections[2 + 2 * i]
        if not re.match(r"^game_[a-z0-9_]+$", name):
            fails.append("hooks.toml: section [%s] is not a game_* hook" % name)
        m = re.search(r'(?m)^source = "module_scripts\.py:(\d+)"$', body)
        if not m:
            fails.append("hooks.toml [%s]: source is not module_scripts.py:<line>" % name)
        m = re.search(r"(?m)^channels = \[(.*)\]$", body)
        if not m:
            fails.append("hooks.toml [%s]: no channels line" % name)
        else:
            for ch in re.findall(r'"([^"]+)"', m.group(1)):
                if ch not in HOOK_CHANNELS and not re.match(r"^reg\d+$", ch):
                    fails.append("hooks.toml [%s]: unknown channel %r" % (name, ch))
        m = re.search(r'(?m)^body = \{ set_trigger_result = (\d+), set_result_string = (\d+), '
                      r'reg0_writes = (\d+), s0_writes = (\d+) \}$', body)
        if not m:
            fails.append("hooks.toml [%s]: body counts missing or not plain integers" % name)
    print("hooks.toml: %d sections structurally OK" % len(names))


def structural_events(path, fails):
    text = open(path, encoding="utf-8").read()
    entries = re.findall(r'(?m)^name = "([^"]+)"\ntable = "([^"]+)"\ncertainty = "([^"]+)"\nevidence = "([^"]+)"$', text)
    if not entries:
        fails.append("event_tables.toml: no [[event]] entries parsed")
        return
    seen = set()
    for name, table, certainty, evidence in entries:
        if name in seen:
            fails.append("event_tables.toml: duplicate entry %s" % name)
        seen.add(name)
        if table not in EVENT_TABLES:
            fails.append("event_tables.toml %s: unknown table %r" % (name, table))
        if certainty not in EVENT_CERTAINTY:
            fails.append("event_tables.toml %s: unknown certainty %r" % (name, certainty))
        if not re.match(r"^header_triggers\.py:\d+", evidence):
            fails.append("event_tables.toml %s: evidence not header_triggers.py:<line>: %r" % (name, evidence))
    print("event_tables.toml: %d entries structurally OK" % len(entries))


def regen_diff(label, committed, regenerated, fails):
    a = open(committed, "rb").read()
    b = open(regenerated, "rb").read()
    if a == b:
        print("%s: regen-diff IDENTICAL (%d bytes)" % (label, len(a)))
        return
    fails.append("%s: committed file differs from generator output (hand-edited? regenerate: see py/%s)" % (label, label))
    diff = list(difflib.unified_diff(a.decode("utf-8", "replace").splitlines(),
                                     b.decode("utf-8", "replace").splitlines(),
                                     "committed", "regenerated", lineterm=""))
    for line in diff[:25]:
        print("  " + line)


def run(cmd, cwd, label, fails):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if r.returncode != 0:
        fails.append("%s: generator failed (%s): %s" % (label, " ".join(cmd),
                                                        (r.stderr or r.stdout).strip()[:400]))
        return False
    return True


def main():
    fails = []
    structural_hooks(os.path.join(META, "hooks.toml"), fails)
    structural_events(os.path.join(META, "event_tables.toml"), fails)

    kit = find_kit()
    py27 = find_py27()
    if not kit or not py27:
        msg = "regen-diff skipped locally (kit=%s, python27=%s)" % (kit or "not found", py27 or "not found")
        if REQUIRE:
            fails.append("UW_REGEN_REQUIRE=1 but " + msg)
        else:
            print(msg + "; structural checks above still ran")
    else:
        with tempfile.TemporaryDirectory() as tmp:
            staging = os.path.join(tmp, "staging")
            os.makedirs(staging)
            for f in os.listdir(kit):
                if f.endswith(".py"):
                    shutil.copy2(os.path.join(kit, f), os.path.join(staging, f))
            hooks_out = os.path.join(tmp, "hooks.toml")
            if run([py27, "-B", "-E", "-s", os.path.join(PY, "hooks_meta.py"), hooks_out],
                   staging, "hooks_meta", fails):
                regen_diff("hooks.toml", os.path.join(META, "hooks.toml"), hooks_out, fails)
            events_out = os.path.join(tmp, "event_tables.toml")
            if run([sys.executable, os.path.join(PY, "event_tables.py"),
                    os.path.join(kit, "header_triggers.py"), events_out],
                   ROOT, "event_tables", fails):
                regen_diff("event_tables.toml", os.path.join(META, "event_tables.toml"), events_out, fails)

    if fails:
        print("FAIL:")
        for f in fails:
            print("  - " + f)
        return 1
    print("OK: committed generator outputs are fresh")
    return 0


if __name__ == "__main__":
    sys.exit(main())
