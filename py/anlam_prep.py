# -*- coding: utf-8 -*-
"""DeepSeek "anlam" (meaning) jobs: deterministic inputs + task specs.

Reads the kit read-only (Module_system 1.171/) and writes:
  kit-meta/anlam/girdi/<job>-NN.json   facts a script can count (line ranges, refs, params)
  docs/arsiv/tasks/T-NNN.md                  one spec per chunk
The model only adds meaning; every fact it needs to cite is already in the input file.
Run: python -B -E -s py/anlam_prep.py
"""
import json, os, re, sys, collections

ROOT = os.environ.get("UW_REPO_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KIT = os.path.join(ROOT, "Module_system 1.171")
OUT = os.path.join(ROOT, "kit-meta", "anlam", "girdi")
TASKS = os.path.join(ROOT, "docs", "arsiv", "tasks")  # docs/tasks moved to docs/arsiv/tasks
FIRST_TASK = 172

MODULE_FILES = sorted(f for f in os.listdir(KIT) if f.startswith("module_") and f.endswith(".py"))


def read_lines(name):
    with open(os.path.join(KIT, name), encoding="utf-8", errors="replace") as fh:
        return fh.read().split("\n")


LINES = {f: read_lines(f) for f in MODULE_FILES}
OP_RE = re.compile(r"\(\s*([a-z_][a-z0-9_]*)\s*,")


def op_at(line):
    m = OP_RE.search(line)
    return m.group(1) if m else ""


def refs_of(token_re, limit=None):
    """{name: [(file, line_no, op)]} for every match of token_re in module files."""
    out = collections.defaultdict(list)
    for f in MODULE_FILES:
        for i, line in enumerate(LINES[f], 1):
            code = line.split("#", 1)[0]
            for m in token_re.finditer(code):
                out[m.group(1)].append((f, i, op_at(code)))
    return out


def chunk_by(items, size_fn, limit):
    chunks, cur, total = [], [], 0
    for it in items:
        s = size_fn(it)
        if cur and total + s > limit:
            chunks.append(cur)
            cur, total = [], 0
        cur.append(it)
        total += s
    if cur:
        chunks.append(cur)
    return chunks


def dump(name, data):
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(data, fh, ensure_ascii=False, indent=1)
        fh.write("\n")


def short_refs(lst, n):
    return ["%s:%d %s" % (f, i, op) for f, i, op in lst[:n]]


# ---------------------------------------------------------------- J1 scripts
def job_scripts():
    lines = LINES["module_scripts.py"]
    starts = [(i, m.group(1)) for i, l in enumerate(lines, 1)
              for m in [re.match(r'^  \("([a-z0-9_]+)",', l)] if m]
    called = collections.Counter()
    for f in MODULE_FILES:
        for l in LINES[f]:
            for m in re.finditer(r'"script_([a-z0-9_]+)"', l.split("#", 1)[0]):
                called[m.group(1)] += 1
    items = []
    for k, (start, name) in enumerate(starts):
        end = starts[k + 1][0] - 1 if k + 1 < len(starts) else len(lines)
        body = "\n".join(l.split("#", 1)[0] for l in lines[start - 1:end])
        params = [int(x) for x in re.findall(r"store_script_param_([12])\b", body)]
        params += [int(x) for x in re.findall(r"store_script_param\s*,\s*[^,]+,\s*(\d+)", body)]
        items.append({
            "name": name, "lines": [start, end],
            "params_max": max(params) if params else 0,
            "writes_reg": sorted(set(re.findall(r"\(\s*assign\s*,\s*(reg\d+)", body))),
            "writes_s": sorted(set(re.findall(r",\s*(s\d+)\s*,", body)) & {"s0", "s1", "s2", "s3"}),
            "trigger_result": "set_trigger_result" in body,
            "calls": sorted(set(re.findall(r'call_script\s*,\s*"script_([a-z0-9_]+)"', body)))[:12],
            "called_from_count": called[name],
            "bytes": len(body),
        })
    return chunk_by(items, lambda it: it["bytes"], 85000)


# ---------------------------------------------------------------- J2 operations
def job_ops():
    hdr = os.path.join(KIT, "header_operations.py")
    hlines = open(hdr, encoding="utf-8", errors="replace").read().split("\n")
    ops = []
    for i, l in enumerate(hlines, 1):
        m = re.match(r"^([a-z_][a-z0-9_]*)\s*=\s*(\d+)", l)
        if m:
            ops.append((m.group(1), i))
    names = {n for n, _ in ops}
    usage = collections.defaultdict(collections.Counter)
    for f in MODULE_FILES:
        for l in LINES[f]:
            o = op_at(l.split("#", 1)[0])
            if o in names:
                usage[o][f] += 1
    items = [{"name": n, "header_line": i, "used_in": dict(usage[n].most_common(6))} for n, i in ops]
    return [items[k:k + 180] for k in range(0, len(items), 180)]


# ---------------------------------------------------------------- J3 slots
def job_slots():
    slots = json.load(open(os.path.join(ROOT, "kit-meta", "easy", "slots.json"), encoding="utf-8"))
    refs = refs_of(re.compile(r"\b(slot_[a-z0-9_]+)\b"))
    items = []
    for s in slots:
        r = refs.get(s["native"], [])
        w = [x for x in r if "set_slot" in x[2]]
        rd = [x for x in r if x not in w]
        items.append({"native": s["native"], "easy": s["easy"], "family": s["family"], "value": s["value"],
                      "defined": "module_constants.py:%d" % s["line"], "ref_count": len(r),
                      "writers": short_refs(w, 5), "readers": short_refs(rd, 5)})
    return [items[k:k + 145] for k in range(0, len(items), 145)]


# ---------------------------------------------------------------- J4 globals
def job_globals():
    refs = refs_of(re.compile(r'"\$(g_[a-z0-9_]+)"'))
    items = []
    for name in sorted(refs):
        r = refs[name]
        w = [x for x in r if x[2] in ("assign", "val_add", "val_sub", "val_mul", "val_div", "val_min", "val_max",
                                       "store_random_in_range", "val_clamp", "val_mod", "store_add", "val_or", "val_and")]
        rd = [x for x in r if x not in w]
        items.append({"name": "$" + name, "ref_count": len(r), "writers": short_refs(w, 5), "readers": short_refs(rd, 5)})
    return [items[k:k + 210] for k in range(0, len(items), 210)]


# ---------------------------------------------------------------- specs
COMMON_DO_NOT = """## Do not

- Do not edit anything except the output file(s) named in this spec. No code changes.
- Do not copy kit code longer than 2 lines into the output (TaleWorlds code): describe it in your own words.
- Do not invent: an entry you cannot back with a real `file:line` gets `"guven": "dusuk"` and a note, never a guess.
- Never write into `Module_system 1.171/` (read-only).

## Stop and report if

- `Module_system 1.171/` or the input file is missing.
- You run low on budget: first make sure the output file is valid JSON/Markdown with what you have, then finish
  and list in the report which names you did not reach.
"""

HEAD = """# T-{n}: anlam - {title}

Status: ready
Budget: ${budget}
Steps: {steps}

## Goal

The UW compiler (a language over the Warband Module System) needs **structured, machine-readable meaning** of the
Native kit, so it can check calls, name things readably when decompiling, and warn before the game runs. Free-text
descriptions already exist in `kit-meta/aciklama/*.json` (Turkish prose; use them as hints, they may be wrong).
Your job is the structured data for one chunk. Write descriptions in **Turkish**, short and plain.

## Known facts

- The kit is read-only at `Module_system 1.171/`. Read only the line ranges you need (the input gives them).
- Your input: `{inp}` (generated by `py/anlam_prep.py`; counted facts are exact, trust them).
- Kit name list for easy names: `kit-meta/easy/ops.json`, slots: `kit-meta/easy/slots.json`.
{extra}
## Steps

{steps_text}

## How to test

Data-only task. The output must parse (`python -c "import json;json.load(open('<file>',encoding='utf8'))"` for JSON)
and contain one entry for every name in the input (or be listed as missing in your report).
Write the output file EARLY (after the first ~15 names) and keep updating it, so a stop never loses everything.

## Done when

- `{outp}` exists and covers the input's names.

"""

TYPES = ("troop | party | party_template | faction | item | scene | scene_prop | agent | quest | menu | presentation | "
         "mission_template | sound | string | string_reg | pos | team | player | number | fixed_point | bool | time_hours | "
         "skill | attribute | proficiency | other:<word>")


def spec(n, title, budget, steps, inp, outp, steps_text, extra=""):
    text = HEAD.format(n=n, title=title, budget=budget, steps=steps, inp=inp, outp=outp,
                       steps_text=steps_text.strip(), extra=extra) + COMMON_DO_NOT
    os.makedirs(TASKS, exist_ok=True)
    with open(os.path.join(TASKS, "T-%03d.md" % n), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)


def main():
    n = FIRST_TASK
    plan = []

    def add(title, budget, steps, inp, outp, steps_text, extra=""):
        nonlocal n
        spec(n, title, budget, steps, inp, outp, steps_text, extra)
        plan.append(("T-%03d" % n, title, budget))
        n += 1

    # J2 ops (first: highest value per dollar)
    for k, ch in enumerate(job_ops(), 1):
        inp = "kit-meta/anlam/girdi/ops-%02d.json" % k
        dump(os.path.basename(inp), ch)
        add("islemler %d (%s..%s)" % (k, ch[0]["name"], ch[-1]["name"]), "0.06", 80, inp,
            "kit-meta/anlam/islemler/ops-%02d.json" % k, """
1. For each operation in the input, read its definition and comment in `Module_system 1.171/header_operations.py`
   around `header_line` (comments are above or on the same line). `used_in` = how many times each module file uses it.
2. Write `kit-meta/anlam/islemler/ops-%02d.json`: an object keyed by operation name:
   `{"kisa": "<one Turkish sentence>", "params": [{"no": 1, "ad": "<name from the comment>", "tur": "<type>",
   "birim": "raw | fixed_point | ms | seconds | hours | degrees | percent | other:<word>", "yazilir": false}],
   "kosul": <true if it is a condition that can fail (lhs/cf_ or "fails if" in comment)>,
   "baglam": ["any" | "mission" | "map" | "presentation" | "dialog" | "menu" | "multiplayer_server" | "multiplayer_client" | "trigger:<ti_name>"],
   "kanit": "header_operations.py:<line>", "guven": "yuksek | orta | dusuk", "not": ""}`
   - `yazilir: true` = the operation stores a result into this parameter (destination).
   - `tur` is one of: %s.
   - `baglam`: where it works. Use the comment ("can only be used in...", "mission only", "presentation")
     and `used_in` (only used in module_mission_templates.py -> probably mission). If unsure: `["any"]` + guven orta.
""" % (k, TYPES))

    # J5 hooks
    add("motor kancalari 1 (game_* betikleri)", "0.08", 100, "kit-meta/hooks.toml",
        "kit-meta/anlam/kancalar/game.json", """
1. `kit-meta/hooks.toml` lists every `game_*` script the engine calls (source line, return channel, comments);
   `kit-meta/hardwired.toml` lists more engine-fixed names. Read each script body in `Module_system 1.171/module_scripts.py`.
2. Write `kit-meta/anlam/kancalar/game.json`, keyed by script name:
   `{"ne_zaman": "<when the engine calls it>", "motor_verir": [{"kanal": "store_script_param_1 | trigger_param_1 | reg0 ...",
   "ad": "", "tur": "<type>"}], "motor_bekler": [{"kanal": "set_trigger_result | s0 | reg0 | result_string | none",
   "anlam": ""}], "native_ne_yapar": "<1-2 Turkish sentences>", "kanit": ["module_scripts.py:<line>"],
   "guven": "yuksek | orta | dusuk"}`. `tur` is one of: %s.
""" % TYPES)
    add("motor kancalari 2 (ti_* tetikleri)", "0.08", 100, "Module_system 1.171/header_triggers.py",
        "kit-meta/anlam/kancalar/ti.json", """
1. Every `ti_*` constant in `Module_system 1.171/header_triggers.py` (with its comments: which trigger_param_N, which
   table it may be used in, what `set_trigger_result` means). Check 1-3 real uses in module files with grep.
2. Write `kit-meta/anlam/kancalar/ti.json`, keyed by `ti_` name:
   `{"ne_zaman": "", "tablolar": ["mission_templates" | "scene_props" | "items" | "presentations" | "simple_triggers" | ...],
   "params": [{"kanal": "trigger_param_1", "ad": "", "tur": "<type>"}], "sonuc": "<what set_trigger_result does, or none>",
   "kullanim_ornegi": ["module_x.py:<line>"], "kanit": "header_triggers.py:<line>", "guven": "yuksek | orta | dusuk"}`.
   `tur` is one of: %s.
""" % TYPES)

    # J3 slots
    for k, ch in enumerate(job_slots(), 1):
        inp = "kit-meta/anlam/girdi/slots-%02d.json" % k
        dump(os.path.basename(inp), ch)
        add("slotlar %d" % k, "0.07", 90, inp, "kit-meta/anlam/slotlar/slots-%02d.json" % k, """
1. For each slot in the input: `writers` / `readers` are real references (file:line op). Read 1-3 of them in the kit
   to learn what value the slot holds.
2. Write `kit-meta/anlam/slotlar/slots-%02d.json`, keyed by the native slot name:
   `{"anlam": "<one Turkish sentence>", "tur": "<type of the stored value>", "birim": "raw | fixed_point | percent | hours | days | other:<word>",
   "aralik": "<e.g. 0..100, -100..100, bool 0/1, an id, unknown>", "degerler": "<named constant values if any, e.g. sfkt_*>",
   "yazan_ornek": "file:line", "okuyan_ornek": "file:line", "kullanilmiyor": <true if ref_count is 0>,
   "guven": "yuksek | orta | dusuk"}`. `tur` is one of: %s.
""" % (k, TYPES))

    # J7 S1 kit cheat sheet
    for k, (sec, rng) in enumerate([("1-4", "### 1. .. ### 4."), ("5-8", "### 5. .. ### 8."), ("9-11", "### 9. .. ### 11.")], 1):
        add("S1 kit kopya kagidi bolum %s" % sec, "0.12", 140, "docs/meclis/v2/STRES_LND.md",
            "kit-meta/anlam/s1/bolum-%s.md" % sec, """
1. Read sections %s of `docs/meclis/v2/STRES_LND.md` (the mechanic inventory; each row is a mechanic a modder wants).
2. For each row find, WITHOUT guessing: the kit operations (easy name and native name from `kit-meta/easy/ops.json`),
   Native scripts that already do part of it (`Module_system 1.171/module_scripts.py`, cite line), slots used, and
   a precedent in the 17 mods if `warband-opensource-mods/mods/` exists (cite file:line; grep, do not read whole files).
3. Write `kit-meta/anlam/s1/bolum-%s.md` (Turkish): one `###` per inventory row with the row id, then bullets:
   `islemler:` (easy <- native), `native betik:`, `slot:`, `mod ornegi:`, `motor siniri adayi:` (only with kit evidence,
   e.g. a header comment), `zorluk:` (kolay | orta | zor, one reason). At most ~25 lines per row.
""" % (rng, sec))

    # J1 scripts
    for k, ch in enumerate(job_scripts(), 1):
        inp = "kit-meta/anlam/girdi/scripts-%02d.json" % k
        for it in ch:
            it.pop("bytes")
        dump(os.path.basename(inp), ch)
        add("betik sozlesmeleri %d (%d betik)" % (k, len(ch)), "0.06", 80, inp,
            "kit-meta/anlam/betikler/scripts-%02d.json" % k, """
1. For each script in the input read its lines (`lines` = [start, end]) in `Module_system 1.171/module_scripts.py`.
   Counted facts in the input: `params_max` (highest store_script_param index), `writes_reg`, `writes_s`,
   `trigger_result`, `calls`, `called_from_count`. Read in pieces of at most ~400 lines.
2. Write `kit-meta/anlam/betikler/scripts-%02d.json`, keyed by script name (without `script_`):
   `{"amac": "<one Turkish sentence>", "girdi": [{"no": 1, "ad": "", "tur": "<type>"}],
   "cikti": [{"kanal": "reg0 | reg1 | s0 | trigger_result | ...", "tur": "<type>", "anlam": ""}],
   "degistirir": ["<slot name / $global / party / troop / item that it changes>"],
   "yan_etki": ["mesaj | sunum acar | menu degistirir | savas baslatir | rastgele | ..."],
   "baglam": "any | mission | map | presentation | dialog | menu | multiplayer",
   "kanit": "module_scripts.py:<start>", "guven": "yuksek | orta | dusuk"}`.
   `girdi` must have exactly `params_max` entries. `tur` is one of: %s.
""" % (k, TYPES))

    # J4 globals
    for k, ch in enumerate(job_globals(), 1):
        inp = "kit-meta/anlam/girdi/globals-%02d.json" % k
        dump(os.path.basename(inp), ch)
        add("global degiskenler %d" % k, "0.07", 90, inp, "kit-meta/anlam/globaller/globals-%02d.json" % k, """
1. For each global variable in the input read 1-3 of its writers/readers in the kit.
2. Write `kit-meta/anlam/globaller/globals-%02d.json`, keyed by name (with `$`):
   `{"anlam": "<one Turkish sentence>", "tur": "<type>", "degerler": "<named values / range / bool>",
   "kim_yazar": "<script/menu/trigger names>", "kalici": <true if it must survive save/load to mean anything>,
   "guven": "yuksek | orta | dusuk"}`. `tur` is one of: %s.
""" % (k, TYPES))

    # J6 quirks
    for k, (files, focus) in enumerate([
            ("module_scripts.py, module_simple_triggers.py, module_triggers.py", "world/map side"),
            ("module_mission_templates.py, module_presentations.py, module_game_menus.py, module_dialogs.py", "mission/UI side")], 1):
        add("motor tuzagi avi %d (%s)" % (k, focus), "0.12", 160, "docs/bilgi/maden/engine-quirks.md",
            "kit-meta/anlam/tuzaklar/tuzak-%d.md" % k, """
1. Read `docs/bilgi/maden/engine-quirks.md` (what mods already found) so you do not repeat it.
2. Search %s in `Module_system 1.171/` for places where Native works around the engine: comments with
   bug / hack / workaround / doesn't work / careful / note / TODO / fixed point; `set_fixed_point_multiplier` left
   changed; string registers reused across calls; operations used only behind a guard; magic numbers with a comment.
3. Write `kit-meta/anlam/tuzaklar/tuzak-%d.md` (Turkish): a table
   `| # | tuzak (genel, 1 satir) | Native ne yapmis (2 satir) | kanit file:line | UW derleyicisi ne yapmali | oyunda denenmeli mi |`,
   15-30 rows, most dangerous first. Only rows with real evidence.
""" % (files, k))

    # J8 S2 Module System side
    add("S2 Module System tarafi (10 mekanik)", "0.12", 160, "docs/meclis/v2/STRES_LND.md",
        "kit-meta/anlam/s2/module-system-tarafi.md", """
1. Read the "S2 olcum seti (10 mekanik)" table in `docs/meclis/v2/STRES_LND.md` (M1..M10).
2. For each mechanic find REAL Module System code that does the same or nearly the same thing: Native kit first
   (`Module_system 1.171/module_*.py`), then `warband-opensource-mods/mods/` if present. Do NOT write new Python.
3. Write `kit-meta/anlam/s2/module-system-tarafi.md` (Turkish): one `##` per M1..M10 with: the best 1-3 places
   (file:start-end), line count of that code, which concepts a modder must know there (reg, slot, try_begin,
   fixed point, string registers, triggers...), and how close it is to the mechanic (tam | yakin | uzak).
""")

    with open(os.path.join(OUT, "PLAN.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(plan, fh, ensure_ascii=False, indent=1)
    total = sum(float(b) for _, _, b in plan)
    print("%d tasks T-%03d..T-%03d, budget caps total $%.2f" % (len(plan), FIRST_TASK, n - 1, total))


if __name__ == "__main__":
    main()
