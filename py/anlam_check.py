# -*- coding: utf-8 -*-
"""Check the DeepSeek "anlam" job outputs (T-172..T-217) in the working tree.

For each task: read its output file from the working tree (the merged state is what ships -
reading only the cv/T-NNN branches reported 34 already-merged outputs as missing), check it
parses, count how many input names it covers, and check every `kanit`/`file:line` citation
points at a real line of the kit. An output that exists only on its cv/T-NNN branch still
counts (source printed as "dal"); with --merge such an output is also copied into the tree.
YOK now means the output is in neither place - a real gap, not a stale branch.
Prints one line per task; exit 1 if any task has no usable output or a bad citation.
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


def tree_text(path):
    p = os.path.join(ROOT, path)
    if os.path.exists(p):
        with open(p, encoding="utf-8") as fh:
            return fh.read()
    return None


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
        try:
            inp, out = spec_paths(n)
        except (IOError, OSError) as e:
            print("%s HATA     spec okunamadi (%s)" % (tid, e))
            missing.append(tid)
            continue
        text = tree_text(out)
        from_branch = False
        if text is None:
            text = git_show("cv/" + tid, out)
            from_branch = text is not None
        if text is None:
            print("%s YOK      %s (ne agacta ne dalda)" % (tid, out))
            missing.append(tid)
            continue
        if from_branch:
            note_src = " [dal cv/%s]" % tid
        else:
            note_src = ""
        note = ""
        if out.endswith(".json"):
            try:
                data = json.loads(text)
            except ValueError as e:
                print("%s BOZUK    %s (%s)%s" % (tid, out, e, note_src))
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
            print("%s HATA     %-48s %s, kanit %d/%d gecerli (%d gecersiz)%s" % (tid, out, note, total - bad, total, bad, note_src))
            missing.append(tid)
            continue
        print("%s TAMAM    %-48s %s, kanit %d/%d gecerli%s" % (tid, out, note, total - bad, total, note_src))
        if merge and from_branch:
            dst = os.path.join(ROOT, out)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "w", encoding="utf-8", newline="\n") as fh:
                fh.write(text)
    print("eksik/hatali: %s" % (", ".join(missing) or "yok"))
    sys.exit(1 if missing else 0)


if __name__ == "__main__":
    main()
