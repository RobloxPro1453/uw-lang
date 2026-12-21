#!/usr/bin/env python3
"""Lists of Native that go hand in hand: `x - fac_kingdom_1 + mesh_pic_arms_swadian` says the arms stand in the
order of the kingdoms. Goes through the atlas and prints every such pair with where it is.

Usage: python py/parallel_lists.py <atlas.json>
"""
import collections
import json
import re
import sys

ADD, SUB, ADD_TO, SUB_TO, COPY, TIMES = 2120, 2121, 2105, 2106, 2133, 2107


def items(value):
    return value["list"] if isinstance(value, dict) else value


def main(path):
    sys.stdout.reconfigure(encoding="utf8")
    atlas = json.load(open(path, encoding="utf8"))
    refs = {}
    for name, table in atlas["tables"].items():
        for entry in table["entries"]:
            if entry["id"] and table["ref_tag"]:
                refs[table["ref_tag"] + "_" + entry["id"][len(table["id_prefix"]):].lower()] = name
    found = collections.defaultdict(list)

    def thing(value):
        return value if isinstance(value, str) and value.lower() in refs else None

    def block(ops, names, where):
        """What each variable is counted from: `offset[v]` = the first of the list it was subtracted by."""
        offset, base, step = {}, {}, {}
        for number, op in enumerate(ops):
            op = [op] if not isinstance(op, list) else op
            code, args = op[0], op[1:]
            slots = [names.get("%d.%d" % (number, n + 1)) for n in range(len(args))]
            if code == SUB and len(args) == 3:
                offset.pop(args[0], None), base.pop(args[0], None), step.pop(args[0], None)
                if thing(args[1]) and thing(args[2]):
                    # the way from one list to the other, to be added to a place in the second
                    found[args[2], args[1]].append(where)
                elif thing(args[2]):
                    offset[args[0]] = args[2]
            elif code == TIMES and args[0] in offset and isinstance(args[1], int):
                step[args[0]] = args[1]
            elif code == SUB_TO and thing(args[1]):
                if args[0] in base:
                    found[args[1], base[args[0]]].append(where)
                offset[args[0]] = args[1]
            elif code == COPY and len(args) == 2:
                for kept in (offset, base):
                    kept.pop(args[0], None)
                    if isinstance(args[1], str) and args[1] in kept:
                        kept[args[0]] = kept[args[1]]
            elif code in (ADD, ADD_TO):
                parts = args[1:] if code == ADD else args
                counted = [offset[p] for p in parts if isinstance(p, str) and p in offset]
                start = [thing(p) or slots[args.index(p)] for p in parts if thing(p) or slots[args.index(p)]]
                started = [base[p] for p in parts if isinstance(p, str) and p in base]
                if counted and (start or started):
                    steps = [step[p] for p in parts if isinstance(p, str) and p in step]
                    found[counted[0], (start or started)[0] + ("*%d" % steps[0] if steps else "")].append(where)
                if code == ADD:
                    offset.pop(args[0], None), base.pop(args[0], None)
                    if counted and not start:
                        offset[args[0]] = counted[0]
                    elif start and not counted:
                        base[args[0]] = start[0]

    def walk(value, names, where):
        inner = items(value)
        if not isinstance(inner, list):
            return
        if sum(1 for op in inner if isinstance(op, list) and op and op[0] in (ADD, SUB, ADD_TO, SUB_TO)):
            block(inner, names, where)
        for n, part in enumerate(inner):
            here = {k[len(str(n)) + 1:]: v for k, v in names.items() if k.startswith("%d." % n)}
            walk(part, here, where)

    for name, table in atlas["tables"].items():
        for entry in table["entries"]:
            walk(entry["value"], entry.get("names") or {}, entry["id"] or name)
    for (first, second), places in sorted(found.items()):
        print(first, second, len(places), ", ".join(sorted(set(places))[:3]))


if __name__ == "__main__":
    main(sys.argv[1])
