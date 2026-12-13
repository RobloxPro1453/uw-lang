#!/usr/bin/env python3
"""Regenerate the paired empty-base seed token files from a full atlas dump.

    python py/refresh_seed_tokens.py [--atlas target/uw-staging/atlas.json]

Six tables seed their records with a second field that is *not* the record
id, so a name-only token file seeds wrong references (the 2026-12-13
empty-base boot failure: `get_object failed for mesh:
main_menu_background` -- the seed wrote the mesh id as its own resource
name, but the real resource in the BRFs is `main_menu_nord`). For these
tables the token file carries `name<TAB>second`, second copied verbatim
from the kit record in the atlas dump:

  meshes             value[2]  mesh resource name (module_meshes field 3)
  scene_props        value[2]  mesh name (module_scene_props field 3)
  map_icons          value[2]  mesh name (module_map_icons field 3)
  particle_systems   value[2]  mesh-name (module_particle_systems field 3)
  sounds             value[2]  comma-joined sound filenames (field 3 list)
  tableau_materials  value[2]  mesh name (module_tableau_materials field 3)
  music              value[1]  track filename (module_music field 2)
  mission_templates  value[2]  mission-type int, -1/8 in Native (field 4)

`crates/uw_cli/src/core_build_hardwired.rs` parses the pair back; a line
without a tab falls back to second == name (identity), which is correct
only where the kit itself is identity. Name order must match the dump
exactly -- the script refuses to rewrite (exit 1) on any drift instead of
silently reordering seed positions. Existing `#` header comments are
preserved; one `# Second field:` note is appended per file.
"""
import argparse
import json
import os
import sys

# table -> (token file, note, extractor(value) -> second-field text)
TABLES = {
    "meshes": (
        "meshes_atlas_tokens.txt",
        "Second field (tab): mesh resource name (module_meshes field 3, atlas value[2]).",
        lambda v: v[2],
    ),
    "scene_props": (
        "scene_props_atlas_tokens.txt",
        "Second field (tab): mesh name (module_scene_props field 3, atlas value[2]).",
        lambda v: v[2],
    ),
    "map_icons": (
        "map_icons_atlas_tokens.txt",
        "Second field (tab): mesh name (module_map_icons field 3, atlas value[2]).",
        lambda v: v[2],
    ),
    "particle_systems": (
        "particle_systems_atlas_tokens.txt",
        "Second field (tab): mesh-name (module_particle_systems field 3, atlas value[2]).",
        lambda v: v[2],
    ),
    "sounds": (
        "sounds_atlas_tokens.txt",
        "Second field (tab): comma-joined sound filenames (module_sounds field 3 list, atlas value[2]['list']).",
        lambda v: ",".join(v[2]["list"]),
    ),
    "tableau_materials": (
        "tableau_materials_atlas_tokens.txt",
        "Second field (tab): mesh name (module_tableau_materials field 3, atlas value[2]).",
        lambda v: v[2],
    ),
    "music": (
        "music_atlas_tokens.txt",
        "Second field (tab): track filename (module_music field 2, atlas value[1]).",
        lambda v: v[1],
    ),
    "mission_templates": (
        "mission_templates_atlas_tokens.txt",
        "Second field (tab): mission-type int (module_mission_templates field 4, atlas value[2]).",
        lambda v: str(v[2]),
    ),
}


def read_existing(path):
    """(header comment lines, data names in file order)."""
    if not os.path.isfile(path):
        sys.exit("token file not found: %s" % path)
    header, names = [], []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.rstrip("\n")
            if line.startswith("#"):
                if not names:
                    header.append(line)
            elif line.strip():
                names.append(line.split("\t")[0].strip())
    return header, names


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(here)
    parser.add_argument(
        "--atlas",
        default=os.path.join(root, "target", "uw-staging", "atlas.json"),
        help="full atlas dump to read (default: %(default)s)",
    )
    parser.add_argument(
        "--tokens-dir",
        default=os.path.join(root, "kit-meta", "core"),
        help="folder of *_atlas_tokens.txt files (default: %(default)s)",
    )
    args = parser.parse_args()
    if not os.path.isfile(args.atlas):
        sys.exit("atlas not found: %s (dump one first, see docs/DEVELOPMENT.md)" % args.atlas)
    with open(args.atlas, encoding="utf-8") as fh:
        atlas = json.load(fh)

    for table, (filename, note, second_of) in TABLES.items():
        path = os.path.join(args.tokens_dir, filename)
        header, old_names = read_existing(path)
        entries = atlas["tables"][table]["entries"]
        dump_names = []
        rows = []
        for entry in entries:
            value = entry["value"]
            name = value[0]
            dump_names.append(name)
            second = second_of(value)
            if not isinstance(second, str):
                sys.exit("%s[%s]: second field is not text: %r" % (table, name, second))
            rows.append("%s\t%s" % (name, second))
        if dump_names != old_names:
            first = next(
                (i for i, pair in enumerate(zip(dump_names, old_names)) if pair[0] != pair[1]),
                min(len(dump_names), len(old_names)),
            )
            sys.exit(
                "%s: token order drift at line %d (dump=%r file=%r); "
                "refusing to rewrite seed positions silently"
                % (filename, first + 1, dump_names[first:first + 1], old_names[first:first + 1])
            )
        if not any(line.startswith("# Second field:") for line in header):
            header.append("# " + note)
        with open(path, "w", encoding="utf-8", newline="") as fh:
            fh.write("\n".join(header + rows) + "\n")
        print("wrote %s (%d rows)" % (path, len(rows)))


if __name__ == "__main__":
    main()
