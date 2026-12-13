#!/usr/bin/env python3
"""Regenerate the stripped golden-test atlas fixture from a full atlas dump.

    python py/refresh_atlas_fixture.py [--atlas target/uw-staging/atlas.json]
                                       [--out crates/uw_core/tests/fixtures/atlas_kit.json]

The fixture is what the uw_core/uw_cli golden tests load instead of the
6.5 MB staging atlas, so it keeps only what lowering and record printing
read. The stripping rules (reverse-engineered from the fixture that was
current on 2026-12-13, then pinned by the freshness test
`kit_fixture_matches_staging_atlas_modulo_documented_stripping` in
crates/uw_atlas/tests/real_atlas.rs):

  * every `line` field is dropped (ops, constants, ranges, entries);
  * op `signature` becomes ""; entry `value` becomes null;
  * entry `dup` is kept only when set, `id`/`name` only when not null;
  * skins keep their name from `value[0]`: atlas_dump leaves skin names
    null (the name is field 1, "Skin id", of each skin tuple in
    module_skins.py -- "man"/"woman" in Native), while fixture consumers
    (empty-base goldens) reference skins by that name;
  * key order and compact separators match the committed fixture byte for
    byte, so a no-drift regeneration is an empty git diff.

Everything else -- names, indexes, ids (dialog `dlga_...` ids included),
dup numbers, table metadata, globals, hooks, constant values -- is copied
unchanged and in dump order.
"""
import argparse
import json
import os
import sys


def strip_entry(table_name, entry):
    out = {"value": None, "index": entry["index"]}
    name = entry.get("name")
    if name is None and table_name == "skins":
        value = entry.get("value")
        if isinstance(value, list) and value and isinstance(value[0], str):
            name = value[0]
    if name is not None:
        out["name"] = name
    if entry.get("id") is not None:
        out["id"] = entry["id"]
    if entry.get("dup"):
        out["dup"] = entry["dup"]
    return out


def strip_atlas(atlas):
    return {
        "schema": atlas["schema"],
        "ops": [
            {
                "name": op["name"],
                "code": op["code"],
                "signature": "",
                "lhs": op["lhs"],
                "can_fail": op["can_fail"],
                "global_lhs": op["global_lhs"],
            }
            for op in atlas["ops"]
        ],
        "hooks": list(atlas["hooks"]),
        "ranges": [{"name": r["name"], "value": r["value"]} for r in atlas["ranges"]],
        "constants": [
            {"name": c["name"], "value": c["value"], "module": c["module"]}
            for c in atlas["constants"]
        ],
        "globals": list(atlas["globals"]),
        "tables": {
            name: {
                "module": table["module"],
                "var": table["var"],
                "id_file": table.get("id_file"),
                "id_prefix": table.get("id_prefix"),
                "ref_tag": table.get("ref_tag"),
                "entries": [strip_entry(name, e) for e in table["entries"]],
            }
            for name, table in atlas["tables"].items()
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(here)
    parser.add_argument(
        "--atlas",
        default=os.path.join(root, "target", "uw-staging", "atlas.json"),
        help="full atlas dump to strip (default: %(default)s)",
    )
    parser.add_argument(
        "--out",
        default=os.path.join(root, "crates", "uw_core", "tests", "fixtures", "atlas_kit.json"),
        help="stripped fixture to write (default: %(default)s)",
    )
    args = parser.parse_args()
    if not os.path.isfile(args.atlas):
        sys.exit("atlas not found: %s (dump one first, see docs/DEVELOPMENT.md)" % args.atlas)
    with open(args.atlas, encoding="utf-8") as fh:
        atlas = json.load(fh)
    text = json.dumps(strip_atlas(atlas), separators=(",", ":"), ensure_ascii=False)
    with open(args.out, "w", encoding="utf-8", newline="") as fh:
        fh.write(text)
    print("wrote %s (%d bytes) from %s" % (args.out, len(text.encode("utf-8")), args.atlas))


if __name__ == "__main__":
    main()
