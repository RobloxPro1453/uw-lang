# -*- coding: utf-8 -*-
"""uw_runtime: the helpers UW's generated `module_X.py` wrappers call (Python 2.7, runs inside the
kit staging copy; also importable by Python 3 for tests). MIT OR Apache-2.0.

A wrapper looks like:

    from native_module_scripts import *
    import uw_runtime as uw
    scripts = uw.append_ops(scripts, "game_start", 1, [(assign, reg0, reg0)])

Rules:
  * Nothing is changed in place. Every helper returns a NEW list: the list itself is a shallow
    copy, the one entry being changed is a deep copy, every other entry is the very same object.
    Objects Native shares between entries (one trigger tuple in 21 mission templates) therefore
    stay shared and unchanged for every entry the patch does not name.
  * Entries are found by name the way the kit's ID writer names them: the kit's own
    `convert_to_identifier(name)` (lower case). A name that repeats must be written `name#n`
    (1-based occurrence in list order); a bare repeated name is an error, never a guess.
  * Tuples stay tuples and lists stay lists (the kit tells them apart).
  * A path is a field index or a tuple of indices from the entry down to an operation block,
    e.g. 1 for a script's body, (5, 3, 4) for the consequences of trigger 3 of a mission template.
"""
import copy
import hashlib


class UwRuntimeError(Exception):
    pass


def _identifier(name):
    try:
        from process_common import convert_to_identifier
    except ImportError:  # outside the kit (unit tests): only reached when no kit is importable
        raise UwRuntimeError("process_common (the kit) is not importable")
    return convert_to_identifier(name).lower()


def find(lst, ref, key=None):
    """Index of the entry `ref` ("name" or "name#n") in a named table list."""
    key = key or _identifier
    name, _, occ = ref.partition("#")
    wanted = key(name)
    hits = [i for i, e in enumerate(lst) if key(e[0]) == wanted]
    if not hits:
        raise UwRuntimeError("no entry named %r" % name)
    if occ:
        try:
            n = int(occ)
        except ValueError:
            raise UwRuntimeError("bad occurrence in %r" % ref)
        if not 1 <= n <= len(hits):
            raise UwRuntimeError("%r: there are %d entries named %r" % (ref, len(hits), name))
        return hits[n - 1]
    if len(hits) > 1:
        raise UwRuntimeError("%r names %d entries; write %s#1 .. %s#%d"
                             % (name, len(hits), name, name, len(hits)))
    return hits[0]


def _with(lst, index, new_entry):
    out = list(lst)
    out[index] = new_entry
    return out


def _rebuild(seq, items):
    """Same container type as `seq` (tuple or list) with `items`."""
    return tuple(items) if isinstance(seq, tuple) else list(items)


def _path(path):
    return (path,) if isinstance(path, int) else tuple(path)


def _set_in(node, path, fn, pad=False):
    """Copy of `node` with fn(old) placed at `path`; containers on the path are rebuilt.

    With `pad`, a final path index at or past the end of the record grows it:
    zeros up to the index, then fn([]) as the new last field. That is how a
    trigger list lands on records that carry no trigger field yet (most items
    end at field 8, most map icons before their offsets) — the kit's own
    exporters read those zeros as the absent-field defaults
    (process_map_icons.py writes `0 0 0` for missing offsets)."""
    if not path:
        return fn(node)
    head, rest = path[0], path[1:]
    if not isinstance(node, (list, tuple)):
        raise UwRuntimeError("path index %r does not exist" % (head,))
    items = list(node)
    if pad and not rest and head >= len(items):
        while len(items) < head:
            items.append(0)
        items.append(fn([]))
        return _rebuild(node, items)
    if not -len(node) <= head < len(node):
        raise UwRuntimeError("path index %r does not exist" % (head,))
    items[head] = _set_in(items[head], rest, fn, pad)
    return _rebuild(node, items)


def _block(old, ops, how):
    if not isinstance(old, list):
        raise UwRuntimeError("path does not end at an operation block (a list), found %s"
                             % type(old).__name__)
    ops = copy.deepcopy(list(ops))
    if how == "prepend":
        return ops + old
    if how == "append":
        return old + ops
    return ops


def _patch(lst, ref, path, fn, key, pad=False):
    i = find(lst, ref, key)
    entry = copy.deepcopy(lst[i])
    return _with(lst, i, _set_in(entry, _path(path), fn, pad))


def replace_entry(lst, ref, new_entry, key=None):
    """Whole entry replaced (a deep copy of `new_entry`)."""
    return _with(lst, find(lst, ref, key), copy.deepcopy(new_entry))


def replace_field(lst, ref, path, value, key=None):
    """One field (any depth) of the entry set to a deep copy of `value`."""
    return _patch(lst, ref, path, lambda _old: copy.deepcopy(value), key)


def replace_body(lst, ref, path, ops, key=None):
    return _patch(lst, ref, path, lambda old: _block(old, ops, "replace"), key)


def prepend_ops(lst, ref, path, ops, key=None):
    return _patch(lst, ref, path, lambda old: _block(old, ops, "prepend"), key)


def append_ops(lst, ref, path, ops, key=None):
    return _patch(lst, ref, path, lambda old: _block(old, ops, "append"), key)


def append_triggers(lst, ref, path, triggers, key=None):
    """Append trigger tuples to the trigger-list field at `path` of one entry,
    growing the record with zeros when the field is absent (see `_set_in`)."""
    return _patch(lst, ref, path, lambda old: _block(old, triggers, "append"), key, pad=True)


def extend(lst, entries, key=None):
    """New entries at the end. A name already in the list is an error.

    Unnamed entries (dialog lines: the first field is the partner-flags int, not a name)
    have no name to clash and append directly (Tur15-U1)."""
    key = key or _identifier
    taken = set(key(e[0]) for e in lst if isinstance(e[0], str))
    out = list(lst)
    for e in entries:
        if not isinstance(e[0], str):
            out.append(copy.deepcopy(e))
            continue
        k = key(e[0])
        if k in taken:
            raise UwRuntimeError("new entry %r clashes with an existing name" % e[0])
        taken.add(k)
        out.append(copy.deepcopy(e))
    return out


def tag_all(lst, path, make_ops):
    """Debug builds only: every entry whose `path` is an operation block gets make_ops(entry) in
    front of it (deep copy of that entry); entries without such a block stay the same object."""
    out = []
    for e in lst:
        try:
            node = e
            for i in _path(path):
                node = node[i]
        except (IndexError, TypeError, KeyError):
            out.append(e)
            continue
        if not isinstance(node, list):
            out.append(e)
            continue
        ops = make_ops(e)
        out.append(_set_in(copy.deepcopy(e), _path(path), lambda old: _block(old, ops, "prepend")))
    return out


# Unnamed tables (dialogs, triggers, simple_triggers): the plan gives list indices.

def append_entry(lst, entry):
    """One new unnamed entry at the end of the list (a simple trigger): there is no name to
    clash, so the existing entries and their indexes stay as they are."""
    return list(lst) + [copy.deepcopy(entry)]


def insert_before(lst, index, entries):
    if not 0 <= index <= len(lst):
        raise UwRuntimeError("index %d out of range" % index)
    return list(lst[:index]) + copy.deepcopy(list(entries)) + list(lst[index:])


def insert_after(lst, index, entries):
    if not 0 <= index < len(lst):
        raise UwRuntimeError("index %d out of range" % index)
    return insert_before(lst, index + 1, entries)


def remove_where(lst, predicate):
    """Entries for which predicate(index, entry) is true are left out."""
    return [e for i, e in enumerate(lst) if not predicate(i, e)]


# Dialog lines (module_dialogs.py:15-44): one list per line, fields speaker, starting state,
# conditions, text, ending state, consequences[, voice-over]. The kit scans the table from top to
# bottom and the first matching NPC line wins (module_dialogs.py:16-18), so a mod's line has to come
# before Native's lines of the same state or it never fires.

def _never_displays(entry):
    """A conversation-preparation line: its condition block ends with `(eq, 1, 0)`, so it is never
    displayed, but the operations before that one still run and fill `$g_talk_troop`,
    `$g_talk_troop_met` …."""
    block = entry[2]
    if not isinstance(block, list) or not block:
        return False
    last = block[-1]
    return isinstance(last, (tuple, list)) and len(last) == 3 and last[1] == 1 and last[2] == 0


def insert_before_state(lst, state, entries):
    """New dialog lines in front of the first line Native plays in `state`. The preparation lines at
    the head of the table are stepped over: a line put before them would read `$g_talk_troop` before
    the preparation line writes it. Two calls for one state put the last one's lines first."""
    at = None
    for i, entry in enumerate(lst):
        if entry[1] == state and not _never_displays(entry):
            at = i
            break
    if at is None:
        # A state of the mod's own: no Native line plays it, but a line already in the table leads to it
        # (field 4, the next state). Its lines go at the end, in the order written. A state nothing plays
        # and nothing leads to stays an error (a misspelled state would otherwise be silently dead).
        if any(len(entry) > 4 and entry[4] == state for entry in lst):
            return list(lst) + copy.deepcopy(list(entries))
        raise UwRuntimeError("no dialog line starts at or leads to state %r (a line leading to a new state "
                             "must come before the lines of that state)" % (state,))
    return insert_before(lst, at, entries)


def _line_index(lst, state, n):
    """Index of the `n`-th (from 0) line of dialog state `state`, in list order. Dialog lines have no name
    (field 0 is the speaker), so a line is named by its state (field 1) and its place among that state's lines."""
    hits = [i for i, entry in enumerate(lst) if entry[1] == state]
    if not hits:
        raise UwRuntimeError("no dialog line in state %r" % (state,))
    if not 0 <= n < len(hits):
        raise UwRuntimeError("dialog state %r has %d lines; there is no line %d" % (state, len(hits), n))
    return hits[n]


def find_line(lst, state, n):
    """The `n`-th (from 0) dialog line of state `state`, for fingerprinting (`native.lock`)."""
    return lst[_line_index(lst, state, n)]


def line_ops(lst, state, n, path, ops, how):
    """The operation block at `path` of a dialog line replaced (`how` "replace") or `ops` put in front of
    ("prepend") / after ("append") it. Call it before lines are inserted for the same state (the build does):
    the place counts the lines in the list as it is."""
    i = _line_index(lst, state, n)
    entry = copy.deepcopy(lst[i])
    return _with(lst, i, _set_in(entry, _path(path), lambda old: _block(old, ops, how)))


def line_text(lst, state, n, path, text):
    """The text field at `path` of a dialog line set to `text`."""
    i = _line_index(lst, state, n)
    entry = copy.deepcopy(lst[i])
    return _with(lst, i, _set_in(entry, _path(path), lambda _old: text))


def index_ops(lst, index, path, ops, how):
    """The operation block at `path` of the `index`-th entry of an unnamed table (`triggers`,
    `simple_triggers`) replaced (`how` "replace") or `ops` put in front of ("prepend") / after
    ("append") it."""
    if not 0 <= index < len(lst):
        raise UwRuntimeError("index %d out of range (table has %d entries)" % (index, len(lst)))
    entry = copy.deepcopy(lst[index])
    return _with(lst, index, _set_in(entry, _path(path), lambda old: _block(old, ops, how)))


# Menu text and options.
# Menu layout module_game_menus.py:20-32: field 2 text, field 5 option list; an option is
# (id, condition block, text, consequence block[, door text]). Option ids are written without the
# `mno_` the kit adds, and compared exactly.

def set_text(lst, ref, path, text, key=None):
    """The text field at `path` set to `text`."""
    return replace_field(lst, ref, path, text, key)


def find_option(lst, ref, option_id, key=None):
    """One option tuple of menu `ref` by its bare `option_id`, for fingerprinting (`native.lock`)."""
    menu = lst[find(lst, ref, key)]
    options = menu[5]
    return options[_option_index(options, option_id)]


def _option_index(options, option_id):
    for i, option in enumerate(options):
        if option[0] == option_id:
            return i
    raise UwRuntimeError("menu option %r does not exist" % (option_id,))


def _options(lst, ref, path, fn, key):
    def change(old):
        if not isinstance(old, list):
            raise UwRuntimeError("path does not end at an option list, found %s" % type(old).__name__)
        return fn(list(old))
    return _patch(lst, ref, path, change, key)


def add_option(lst, ref, path, option, after=None, before=None, key=None):
    """A new option: at the end, or right after / before the option with that id."""
    def add(options):
        if any(o[0] == option[0] for o in options):
            raise UwRuntimeError("menu option %r already exists" % (option[0],))
        new = copy.deepcopy(option)
        if after is not None:
            at = _option_index(options, after) + 1
        elif before is not None:
            at = _option_index(options, before)
        else:
            at = len(options)
        return options[:at] + [new] + options[at:]
    return _options(lst, ref, path, add, key)


def change_option(lst, ref, path, option_id, text=None, condition=None, consequence=None, key=None):
    """Parts of an existing option replaced; a part given as None keeps Native's."""
    def change(options):
        i = _option_index(options, option_id)
        items = list(options[i])
        if condition is not None:
            items[1] = copy.deepcopy(list(condition))
        if text is not None:
            items[2] = text
        if consequence is not None:
            items[3] = copy.deepcopy(list(consequence))
        options[i] = _rebuild(options[i], items)
        return options
    return _options(lst, ref, path, change, key)


def remove_option(lst, ref, path, option_id, key=None):
    def remove(options):
        i = _option_index(options, option_id)
        return options[:i] + options[i + 1:]
    return _options(lst, ref, path, remove, key)


def add_entry(lst, entry, key=None):
    """One new entry at the end of the list (new menu); its name must be new."""
    return extend(lst, [entry], key)


# Native fingerprints (K7): a mod that changes a Native entry records the entry's fingerprint in
# `native.lock`; the build checks it, so a Native record that changed under the mod stops the build
# instead of being silently patched. There is no delete helper: an entry is closed (`when false`), never
# removed, because saved games number records by place.

def fingerprint(entry):
    """sha1 hex of repr(entry): the same entry gives the same text, any field change a new one."""
    text = repr(entry)
    if not isinstance(text, bytes):
        text = text.encode("utf-8")
    return hashlib.sha1(text).hexdigest()


def expect(lst, ref, hash, origin, key=None):
    """Index of `ref` (as find()), after checking that the entry still has the fingerprint `hash`
    the mod was written against; `origin` (`features/x.uw:12`) names the line that patches it."""
    i = find(lst, ref, key)
    found = fingerprint(lst[i])
    if found != hash:
        raise UwRuntimeError("%s: the Native entry %r changed since it was locked (native.lock has %s, "
                             "the kit now gives %s); check the change, then relock it"
                             % (origin, ref, hash, found))
    return i


def _result_codes():
    try:
        import header_operations as h
    except ImportError:  # outside the kit (unit tests): only reached when no codes are given
        raise UwRuntimeError("header_operations (the kit) is not importable")
    return {"set_trigger_result": h.set_trigger_result, "set_result_string": h.set_result_string,
            "assign": h.assign, "str_store_string": h.str_store_string}


def results_to_pool(ops, reg, sreg, codes=None):
    """Copy of an operation block in which `(set_trigger_result, v)` becomes `(assign, reg, v)` and
    `(set_result_string, s)` becomes `(str_store_string, sreg, s)`: a Native body copied into a
    script of its own (K1 copy form) leaves its results in the pool instead of ending the trigger.
    `codes` maps those four names to their operation numbers (default: the kit's header_operations)."""
    codes = codes or _result_codes()
    out = []
    for op in ops:
        if isinstance(op, (tuple, list)) and op and op[0] == codes["set_trigger_result"]:
            out.append(_rebuild(op, (codes["assign"], reg) + tuple(op[1:])))
        elif isinstance(op, (tuple, list)) and op and op[0] == codes["set_result_string"]:
            out.append(_rebuild(op, (codes["str_store_string"], sreg) + tuple(op[1:])))
        else:
            out.append(copy.deepcopy(op))
    return _rebuild(ops, out)
