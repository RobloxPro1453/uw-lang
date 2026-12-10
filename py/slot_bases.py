#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""A0.1 kit slot-base scanner -> kit-meta/slot_bases.toml.

Reads `target/uw-staging/atlas.json` and read-only `Module_system 1.171/module_constants.py`
to compute the highest Native-occupied slot index for every slot space (including dynamic
`slot_*_begin + offset` arrays such as `slot_troop_relations_begin + trp_heroes_end` and
`slot_town_trade_good_productions_begin + num_trade_goods`).

Never writes inside `Module_system 1.171/`. Deterministic output: running twice yields
byte-for-byte identical TOML.
"""

from __future__ import print_function
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ATLAS_PATH = os.path.join(ROOT, "target", "uw-staging", "atlas.json")
OUT_PATH = os.path.join(ROOT, "kit-meta", "slot_bases.toml")
SLOTS_PATH = os.path.join(ROOT, "kit-meta", "easy", "slots.json")

# Slot-space -> Native constant prefix families: the grouping policy (which families live on which
# slot space). The emitted `[families]` table in slot_bases.toml lists, per space, only the families
# actually present in kit-meta/easy/slots.json (see present_families); uw_core reads that table and
# keeps the hand lists only as a fallback for a missing/`CoreData::default()` table.
FAMILIES = [
    ("agent", ["agent"]),
    ("faction", ["faction"]),
    ("item", ["item"]),
    ("party", ["party", "town", "center", "village", "castle", "cattle", "production"]),
    ("party_template", ["party_template"]),
    ("player", ["player"]),
    ("quest", ["quest"]),
    ("scene", ["scene"]),
    ("scene_prop", ["scene_prop"]),
    ("team", ["team"]),
    ("troop", ["troop", "lady", "lord"]),
]


def load_atlas(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def present_families(path):
    """Families actually present in easy/slots.json, mechanically: the distinct `family`
    values of its records, each cross-checked against its `native` name (`slot_<family>_...`).
    Returns (set_of_families, {family: record_count}), or (None, {}) when the file is absent
    (the `[families]` section is then omitted and the Rust fallback applies)."""
    if not os.path.isfile(path):
        return None, {}
    with open(path, "r", encoding="utf-8") as f:
        records = json.load(f)
    counts = {}
    for r in records:
        fam = r["family"]
        assert r["native"].startswith("slot_%s_" % fam), r
        counts[fam] = counts.get(fam, 0) + 1
    return set(counts.keys()), counts


def compute_bases(atlas):
    constants = {}
    for c in atlas.get("constants", []):
        v = c.get("value")
        if isinstance(v, int):
            constants[c["name"]] = v

    tables = atlas.get("tables", {})
    troop_entries = tables.get("troops", {}).get("entries", [])
    troop_index = {}
    for e in troop_entries:
        name = e.get("name")
        if name is not None:
            troop_index[name] = e["index"]

    ranges = atlas.get("ranges", [])
    rows = []
    for space, families in FAMILIES:
        prefixes = tuple("slot_%s_" % fam for fam in families)
        top = -1
        evidence = "no slot constants"

        # 1. All named slot_<family>_* constants
        for name in sorted(constants.keys()):
            if name.startswith(prefixes):
                val = constants[name]
                if val > top:
                    top = val
                    evidence = "%s = %d" % (name, val)

        # 2. All slot_<family>_*_begin ranges without an explicit *_end constant
        for r in sorted(ranges, key=lambda x: x["name"]):
            rname = r["name"]
            if not rname.startswith(prefixes) or not rname.endswith("_begin"):
                continue
            begin = r.get("value")
            if not isinstance(begin, int):
                continue
            stem = rname[:-len("_begin")]
            if (stem + "_end") in constants:
                continue

            # Explicit relation array: slot_troop_relations_begin (0) + trp_heroes_end (463)
            if rname == "slot_troop_relations_begin" and "heroes_end" in troop_index:
                end_idx = begin + troop_index["heroes_end"]
                if end_idx > top:
                    top = end_idx
                    evidence = "%s (%d) + trp_heroes_end (%d)" % (rname, begin, troop_index["heroes_end"])
                continue

            # Match num_<thing> constants (e.g. num_trade_goods)
            counted = None
            counted_src = None
            for cname in sorted(constants.keys()):
                if not cname.startswith("num_"):
                    continue
                things = cname[len("num_"):]
                thing = things[:-1] if things.endswith("s") else things
                if len(thing) > 3 and thing in stem:
                    val = constants[cname]
                    if counted is None or val > counted:
                        counted = val
                        counted_src = "%s (%d)" % (cname, val)

            # Fallback: match atlas table name inside stem (e.g. _with_factions -> len(factions))
            if counted is None:
                for tname in sorted(tables.keys()):
                    if tname in stem:
                        tlen = len(tables[tname].get("entries", []))
                        if counted is None or tlen > counted:
                            counted = tlen
                            counted_src = "len(%s) (%d)" % (tname, tlen)

            if counted is not None:
                end_idx = begin + counted
                if end_idx > top:
                    top = end_idx
                    evidence = "%s (%d) + %s" % (rname, begin, counted_src)

        rows.append((space, top, top + 1, evidence))
    return rows


def render_toml(rows, present=None, counts=None):
    lines = [
        "# GENERATED by py/slot_bases.py — do not edit by hand (ROADMAP A0.1 / U9).",
        "# Highest Native-occupied slot index (`top`) and first safe UW slot (`base = top + 1`)",
        "# per slot space, including dynamic `slot_*_begin + offset` ranges.",
        "",
    ]
    for space, top, base, evidence in rows:
        lines.append("[[space]]")
        lines.append('kind = "%s"' % space)
        lines.append("top = %d" % top)
        lines.append("base = %d" % base)
        lines.append('evidence = "%s"' % evidence)
        lines.append("")
    if present is not None:
        lines.append("# Slot families per space (F12): the `slot_<family>_*` prefixes scanned for that space's top.")
        lines.append("# Derived mechanically from kit-meta/easy/slots.json: a family is listed only when a record's")
        lines.append("# `family` is present (each record's `native` starts with `slot_<family>_`); a space with no")
        lines.append("# present family (`scene_prop`) is omitted — the Rust fallback yields [`scene_prop`] for it.")
        lines.append("# Grouping policy (which families share a space) is FAMILIES in py/slot_bases.py; the lists")
        lines.append("# below are that grouping filtered to present families, in grouping order.")
        lines.append("# Records per family in easy/slots.json: " + ", ".join(
            "%s=%d" % (fam, counts[fam]) for fam in sorted(counts)))
        lines.append("[families]")
        for space, families in FAMILIES:
            picked = [fam for fam in families if fam in present]
            if picked:
                lines.append('%s = [%s]' % (space, ", ".join('"%s"' % fam for fam in picked)))
        lines.append("")
    return "\n".join(lines)


def main():
    atlas_path = sys.argv[1] if len(sys.argv) > 1 else ATLAS_PATH
    out_path = sys.argv[2] if len(sys.argv) > 2 else OUT_PATH
    atlas = load_atlas(atlas_path)
    rows = compute_bases(atlas)
    present, counts = present_families(SLOTS_PATH)
    text = render_toml(rows, present, counts)
    with open(out_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print("wrote %s (%d slot spaces)" % (out_path, len(rows)))


if __name__ == "__main__":
    main()
