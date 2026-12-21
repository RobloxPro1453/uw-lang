"""Finds every place where the kit ties one record to another without saying so.

A silent link is a relation a modder cannot see on the record itself: a picture found by adding a kingdom's
position to the first picture, a list that is "everything between two records", a value written on a record by
a script at game start, a special case for one named record. Reads the kit's source as text (never imports
it) and writes one JSON object per place.

    python py/silent_links.py <kit> <out.jsonl>
"""
import ast
import collections
import glob
import json
import os
import re
import sys

PREFIX = ('trp_', 'itm_', 'fac_', 'p_', 'pt_', 'scn_', 'spr_', 'mesh_', 'str_', 'snd_', 'icon_', 'mnu_', 'qst_',
          'prsnt_', 'tableau_', 'psys_', 'track_', 'mt_', 'skl_', 'anim_', 'pfx_', 'ip_', 'script_')
SHIFT = {'store_add', 'store_sub', 'val_add', 'val_sub', 'store_mul', 'store_mod', 'store_div', 'val_mod'}
RANGE = {'try_for_range', 'try_for_range_backwards', 'is_between', 'store_random_in_range'}
COMPARE = {'eq', 'neq', 'ge', 'gt', 'lt', 'le'}


def ref(node):
    """The record or list border a node names, or None."""
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        return node.value if node.value.startswith(PREFIX) else None
    if isinstance(node, ast.Name) and re.search(r'_(begin|end)$', node.id):
        return node.id
    if isinstance(node, ast.BinOp):
        return ref(node.left) or ref(node.right)
    return None


def op_name(node):
    while isinstance(node, ast.BinOp):
        node = node.right
    return node.id if isinstance(node, ast.Name) else None


def owner_name(node):
    if isinstance(node, (ast.Tuple, ast.List)) and node.elts:
        first = node.elts[0]
        if isinstance(first, ast.Constant) and isinstance(first.value, str):
            return first.value
    return None


def kind_of(name, args):
    refs = [r for r in map(ref, args) if r]
    if name in SHIFT and refs:
        return 'shift'
    if name in RANGE and refs:
        return 'random' if name == 'store_random_in_range' else 'range'
    if name in COMPARE and refs:
        return 'border' if any(re.search(r'_(begin|end)$', r) for r in refs) else 'special-case'
    if '_set_slot' in name and args and ref(args[0]):
        return 'written-by-script'
    if refs and re.match(r'(troop|faction|party|item|quest|scene)_set_|set_(relation|trigger)', name):
        return 'written-by-script'
    return None


def main(kit, out):
    ops = {m.group(1) for m in re.finditer(r'^(\w+)\s*=', open(os.path.join(kit, 'header_operations.py'),
                                                              encoding='latin1').read(), re.M)}
    found = []
    for path in sorted(glob.glob(os.path.join(kit, 'module_*.py'))):
        file = os.path.basename(path)
        text = open(path, encoding='latin1').read()
        lines = text.split('\n')
        for top in ast.parse(text).body:
            if not isinstance(top, ast.Assign) or not isinstance(top.value, ast.List):
                continue
            for at, record in enumerate(top.value.elts):
                owner = owner_name(record) or '%s#%d' % (top.targets[0].id, at)
                for node in ast.walk(record):
                    if not isinstance(node, ast.Tuple) or not node.elts:
                        continue
                    name = op_name(node.elts[0])
                    if name not in ops:
                        continue
                    kind = kind_of(name, node.elts[1:])
                    if kind:
                        refs = [r for r in map(ref, node.elts[1:]) if r]
                        found.append(dict(kind=kind, op=name, refs=refs, owner=owner, at='%s:%d' % (file, node.lineno),
                                          line=lines[node.lineno - 1].strip()))
    with open(out, 'w', encoding='utf8') as f:
        for one in found:
            f.write(json.dumps(one) + '\n')
    count = collections.Counter(one['kind'] for one in found)
    print(len(found), dict(count))
    for kind in count:
        top = collections.Counter(r for one in found if one['kind'] == kind for r in one['refs'])
        print(kind, len(top), top.most_common(14))


if __name__ == '__main__':
    main(*sys.argv[1:])
