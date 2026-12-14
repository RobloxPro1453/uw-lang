#!/usr/bin/env python3
"""Exports Native's menu flow as JSON (uw-flow/1, consumed by UW Studio).

Reads only the atlas (target/uw-staging/atlas.json). Every menu becomes a node with its text and its
options (each option: id, text, whether it has a condition, and where its consequences go); edges
come from operations inside menu bodies and options: jump_to_menu (to a menu), change_screen_*
(to a screen), call_script / start_presentation / jump_to_scene / set_jump_mission (to that thing).
Option condition blocks are scanned too (they run to decide whether the button shows), and bodies
of referenced script/presentation/mission_template/scene stubs contribute their own arrows one
hop, exactly as `uw graph --json` does (crates/uw_cli/src/flow_json.rs).
Operation codes are taken from the atlas' own op list, never typed in.

Not byte-identical to `uw graph --json`: the Rust exporter additionally emits statement-level
fields (a menu's on_enter_does, each option's condition/does statements, and per-node
summary_tr/detail_tr/confidence descriptions) and names itself in `generator`. The nodes and
edges emitted here are meant to match its node/edge sets exactly - this file stays behind as
the lightweight graph-shape cross-check (if the counts diverge, one side changed its rules).

Usage: python py/flow_export.py [--atlas target/uw-staging/atlas.json] [--out flow.json]
"""
import argparse
import json

EDGE_OPS = ["jump_to_menu", "call_script", "start_presentation", "jump_to_scene", "set_jump_mission"]
EXPANDED_KINDS = ("script", "presentation", "mission_template", "scene")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--atlas", default="target/uw-staging/atlas.json")
    ap.add_argument("--out", default="flow.json")
    a = ap.parse_args()
    atlas = json.load(open(a.atlas, encoding="utf-8"))
    ops = {}
    for op in atlas["ops"]:
        ops.setdefault(op["code"], op["name"])
    flags = sum(op["code"] for op in atlas["ops"] if op["name"] in ("neg", "this_or_next"))
    tags = {t["ref_tag"]: (name, t) for name, t in atlas["tables"].items() if t.get("ref_tag")}

    def op_name(code):
        return ops.get(code) or ops.get(code & ~flags)

    def entry_label(table, e):
        """The node id of an entry: its kit id, or <prefix><name>#<dup> for a shadowed duplicate."""
        if e.get("id"):
            return e["id"]
        if not e.get("name"):
            return None
        label = "%s%s" % (table.get("id_prefix") or "", e["name"].lower())
        return label + "#%s" % e["dup"] if e.get("dup") is not None else label

    def resolve(text):
        """'mnu_x' -> 'menu_x' style label, as the kit resolves it (first entry with that name)."""
        if not isinstance(text, str) or "_" not in text:
            return None
        tag, rest = text.split("_", 1)
        if tag not in tags:
            return None
        table_name, table = tags[tag]
        for e in table["entries"]:
            if (e["name"] or "").lower() == rest.lower():
                return entry_label(table, e)
        return None

    def block(value):
        return value["list"] if isinstance(value, dict) and "list" in value else (value or [])

    def goes_of(ops_block, via_condition=False):
        """Arrows leaving one operation block: [(op, to, via_condition)] in statement order."""
        out = []
        for st in block(ops_block):
            if not (isinstance(st, list) and st and isinstance(st[0], int) and not isinstance(st[0], bool)):
                continue
            name = op_name(st[0])
            if not name:
                continue
            if name.startswith("change_screen_"):
                out.append((name, "screen:" + name[len("change_screen_"):], via_condition))
            elif name in EDGE_OPS and len(st) > 1:
                target = resolve(st[1])
                if target:
                    out.append((name, target, via_condition))
        return out

    def collect_recursive(value, out):
        """Every edge-op statement nested anywhere in an atlas value (one-hop stub bodies)."""
        if isinstance(value, list):
            if len(value) >= 2 and isinstance(value[0], int) and not isinstance(value[0], bool) and isinstance(value[1], str):
                name = op_name(value[0])
                if name:
                    if name.startswith("change_screen_"):
                        out.append((name, "screen:" + name[len("change_screen_"):], False))
                    elif name in EDGE_OPS:
                        target = resolve(value[1])
                        if target:
                            out.append((name, target, False))
            for item in value:
                collect_recursive(item, out)
        elif isinstance(value, dict):
            for item in value.values():
                collect_recursive(item, out)

    def dedup(goes):
        """First-mention dedup by (op, to); the first mention keeps its via_condition origin."""
        seen, out = set(), []
        for go in goes:
            if (go[0], go[1]) not in seen:
                seen.add((go[0], go[1]))
                out.append(go)
        return out

    def stub_kind(target):
        if target.startswith("screen:"):
            return "screen"
        if target.startswith("dialog:"):
            return "dialog"
        return {"script": "script", "mst": "mission_template", "scn": "scene",
                "prsnt": "presentation", "menu": "menu"}.get(target.split("_", 1)[0], "other")

    def goes_json(goes):
        return [{"op": op, "to": to} for op, to, _vc in goes]

    menus = atlas["tables"]["menus"]["entries"]
    nodes, edges = [], []
    for e in menus:
        v = block(e["value"])
        label = entry_label(atlas["tables"]["menus"], e)
        options = []
        for opt in block(v[5]) if len(v) > 5 else []:
            opt = block(opt)
            if len(opt) < 4:
                continue
            # Condition first, then consequence; first-mention dedup across the two blocks.
            goes = dedup(goes_of(opt[1], True) + goes_of(opt[3]))
            options.append({
                "index": len(options),
                "id": "mno_" + str(opt[0]),
                "text": opt[2],
                "conditional": bool(block(opt[1])),
                "goes_to": goes_json(goes),
            })
            for op, to, vc in goes:
                edges.append({"from": label, "to": to, "op": op, "via_option": "mno_" + str(opt[0]),
                              "option_index": len(options) - 1, "via_condition": vc})
        on_enter = goes_of(v[4]) if len(v) > 4 else []
        for op, to, vc in on_enter:
            edges.append({"from": label, "to": to, "op": op, "via_option": None,
                          "option_index": None, "via_condition": vc})
        nodes.append({
            "id": label,
            "kind": "menu",
            "index": e["index"],
            "text": v[2] if len(v) > 2 else "",
            "source": "module_game_menus.py:%s" % e["line"] if e["line"] else "module_game_menus.py",
            "on_enter_goes_to": goes_json(on_enter),
            "options": options,
            "stub": False,
        })

    # One-hop expansion of referenced stub bodies (mirrors expand_stub_bodies in flow_json.rs):
    # scripts field 1, presentations field 3, mission templates fields 4-5, scenes whole record.
    referenced = []
    for ed in edges:
        if stub_kind(ed["to"]) in EXPANDED_KINDS and ed["to"] not in referenced:
            referenced.append(ed["to"])
    by_id = {}
    for table_name in ("scripts", "presentations", "mission_templates", "scenes"):
        table = atlas["tables"].get(table_name)
        if not table:
            continue
        for e in table["entries"]:
            lab = entry_label(table, e)
            if lab and lab not in by_id:
                by_id[lab] = e
    for rid in referenced:
        entry = by_id.get(rid)
        if entry is None:
            continue
        fields = block(entry["value"])
        kind = stub_kind(rid)
        goes = []
        if kind == "script":
            if len(fields) > 1:
                goes = goes_of(fields[1])
        elif kind == "presentation":
            if len(fields) > 3:
                collect_recursive(fields[3], goes)
        elif kind == "mission_template":
            for fi in (4, 5):
                if len(fields) > fi:
                    collect_recursive(fields[fi], goes)
        else:
            collect_recursive(entry["value"], goes)
        for op, to, vc in dedup(goes):
            edges.append({"from": rid, "to": to, "op": op, "via_option": None,
                          "option_index": None, "via_condition": vc})

    # Every arrow target gets a node: things that are not menus become small "stub" nodes.
    known = set(n["id"] for n in nodes)
    for ed in edges:
        t = ed["to"]
        if t in known:
            continue
        known.add(t)
        nodes.append({"id": t, "kind": stub_kind(t), "index": -1, "text": "",
                      "source": "", "on_enter_goes_to": [], "options": [], "stub": True})
    roots = []
    if nodes:
        roots.append({"id": nodes[0]["id"], "why": "menu #0: the engine opens it on New Game"})
    for e in menus:
        if e.get("id") == "menu_start_phase_2":
            lab = entry_label(atlas["tables"]["menus"], e)
            if all(r["id"] != lab for r in roots):
                roots.append({"id": lab, "why": "the engine opens it after character creation (D4)"})
            break
    out = {"format": "uw-flow/1", "generator": "py/flow_export.py", "kit_hash": atlas.get("kit_hash"), "roots": roots,
           "nodes": nodes, "edges": edges}
    with open(a.out, "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=1)
    print("nodes %d, options %d, edges %d -> %s" % (
        len(nodes), sum(len(n["options"]) for n in nodes), len(edges), a.out))


if __name__ == "__main__":
    main()
