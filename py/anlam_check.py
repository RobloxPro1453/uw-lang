# -*- coding: utf-8 -*-
"""Check and collect the DeepSeek "anlam" job outputs (T-172..T-217).

For each task: read its output file from branch cv/T-NNN, check it parses, count how many input names it covers,
and check every `kanit`/`file:line` citation points at a real line of the kit. With --merge, copy outputs that pass
into the working tree (kit-meta/anlam/...). Prints one line per task; exit 1 if any task has no usable output.
Run: python -B -E -s py/anlam_check.py [--merge]
"""
import json, os, re, subprocess, sys

ROOT = os.environ.get("UW_REPO_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KIT = os.path.join(ROOT, "Module_system 1.171")
TASKS = range(172, 218)
_line_counts = {}


def kit_lines(name):
    if name not in _line_counts:
        p = os.path.join(KIT, name)
        if os.path.exists(p):
            with open(p, encoding="utf-8", errors="replace") as fh:
                _line_counts[name] = sum(1 for _ in fh)
        else:
            _line_counts[name] = -1
    return _line_counts[name]


def git_show(ref, path):
    r = subprocess.run(["git", "show", "%s:%s" % (ref, path)], cwd=ROOT, capture_output=True)
    return r.stdout.decode("utf-8", "replace") if r.returncode == 0 else None


def spec_paths(n):
    # docs/tasks moved to docs/arsiv/tasks (anlam_prep.py writes the specs there)
    with open(os.path.join(ROOT, "docs", "arsiv", "tasks", "T-%03d.md" % n), encoding="utf-8") as fh:
        text = fh.read()
    inp = re.search(r"Your input: `([^`]+)`", text)
    out = re.search(r"- `([^`]+)` exists", text)
    return (inp.group(1) if inp else None), out.group(1)


def input_names(inp):
    if not inp or not inp.startswith("kit-meta/anlam/girdi/"):
        return None
    with open(os.path.join(ROOT, inp), encoding="utf-8") as fh:
        data = json.load(fh)
    return [d.get("name") or d.get("native") for d in data]


def bad_citations(text):
    bad, total = 0, 0
    for f, line in re.findall(r"\b((?:module|header)_[a-z_]+\.py):(\d+)", text):
        total += 1
        n = kit_lines(f)
        if n < 0 or not (1 <= int(line) <= n):
            bad += 1
    return bad, total


def main():
    merge = "--merge" in sys.argv
    missing = []
    for n in TASKS:
        tid = "T-%03d" % n
        inp, out = spec_paths(n)
        text = git_show("cv/" + tid, out)
        if text is None:
            print("%s YOK      %s" % (tid, out))
            missing.append(tid)
            continue
        note = ""
        if out.endswith(".json"):
            try:
                data = json.loads(text)
            except ValueError as e:
                print("%s BOZUK    %s (%s)" % (tid, out, e))
                missing.append(tid)
                continue
            names = input_names(inp)
            if names:
                keys = {k.lstrip("$").replace("script_", "", 1) for k in data}
                got = sum(1 for x in names if x.lstrip("$") in keys)
                note = "kapsam %d/%d" % (got, len(names))
            else:
                note = "%d kayit" % len(data)
        else:
            note = "%d satir" % text.count("\n")
        bad, total = bad_citations(text)
        if bad != 0:
            print("%s HATA     %-48s %s, kanit %d/%d gecerli (%d gecersiz)" % (tid, out, note, total - bad, total, bad))
            missing.append(tid)
            continue
        print("%s TAMAM    %-48s %s, kanit %d/%d gecerli" % (tid, out, note, total - bad, total))
        if merge:
            dst = os.path.join(ROOT, out)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "w", encoding="utf-8", newline="\n") as fh:
                fh.write(text)
    print("eksik/hatali: %s" % (", ".join(missing) or "yok"))
    sys.exit(1 if missing else 0)


if __name__ == "__main__":
    main()
