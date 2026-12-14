# -*- coding: utf-8 -*-
"""Unit tests for uw_runtime.py; run with Python 3 or the kit's Python 2.7:

    python py/test_uw_runtime.py
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import uw_runtime as uw  # noqa: E402

KEY = str.lower  # stand-in for the kit's convert_to_identifier outside the kit


class Runtime(unittest.TestCase):
    def setUp(self):
        self.shared = (0, 0, 0, [], [(1, "script_a")])  # one trigger object used by two entries
        self.lst = [
            ("alpha", 0, [(1, "script_x")], [self.shared]),
            ("Spear", 1, []),
            ("beta", 2, [], [self.shared]),
            ("spear", 3, []),
        ]
        self.before = repr(self.lst)

    def unchanged(self):
        self.assertEqual(repr(self.lst), self.before, "input list was mutated")

    def test_find_plain_and_occurrence(self):
        self.assertEqual(uw.find(self.lst, "alpha", KEY), 0)
        self.assertEqual(uw.find(self.lst, "spear#1", KEY), 1)
        self.assertEqual(uw.find(self.lst, "SPEAR#2", KEY), 3)

    def test_find_refuses_to_guess(self):
        for ref in ("spear", "spear#3", "spear#0", "spear#x", "gamma"):
            self.assertRaises(uw.UwRuntimeError, uw.find, self.lst, ref, KEY)

    def test_append_copies_only_the_changed_path(self):
        out = uw.append_ops(self.lst, "alpha", (3, 0, 4), [(2, "script_b")], KEY)
        self.unchanged()
        self.assertIsNot(out, self.lst)
        for i in (1, 2, 3):
            self.assertIs(out[i], self.lst[i])
        # The other user of the shared trigger keeps the original object, untouched.
        self.assertIs(out[2][3][0], self.shared)
        self.assertEqual(self.shared[4], [(1, "script_a")])
        self.assertEqual(out[0][3][0][4], [(1, "script_a"), (2, "script_b")])
        self.assertIsInstance(out[0], tuple)
        self.assertIsInstance(out[0][3], list)
        self.assertIsInstance(out[0][3][0], tuple)
        self.assertIsInstance(out[0][3][0][4], list)

    def test_prepend_and_replace_body(self):
        out = uw.prepend_ops(self.lst, "alpha", 2, [(9,)], KEY)
        self.assertEqual(out[0][2], [(9,), (1, "script_x")])
        out = uw.replace_body(self.lst, "spear#2", 2, [(7,)], KEY)
        self.assertEqual(out[3][2], [(7,)])
        self.assertIs(out[1], self.lst[1])
        self.unchanged()

    def test_ops_list_is_copied_not_shared(self):
        ops = [(5, "x")]
        out = uw.append_ops(self.lst, "alpha", 2, ops, KEY)
        ops.append((6,))
        self.assertEqual(out[0][2][-1], (5, "x"))

    def test_block_path_must_end_at_a_list(self):
        self.assertRaises(uw.UwRuntimeError, uw.append_ops, self.lst, "alpha", 1, [], KEY)
        self.assertRaises(uw.UwRuntimeError, uw.append_ops, self.lst, "alpha", 9, [], KEY)
        self.unchanged()

    def test_append_triggers_grows_a_record_without_the_field(self):
        # An item-shaped record ending before its trigger field (index 8):
        # the field appears as the first trigger list, nothing else moves.
        items = [("sword", 0, 0, 0, 0, 0, 0, 0), ("axe", 0, 0, 0, 0, 0, 0, 0, [(1, "old")])]
        out = uw.append_triggers(items, "sword", 8, [(2, "new")], KEY)
        self.assertEqual(out[0], ("sword", 0, 0, 0, 0, 0, 0, 0, [(2, "new")]))
        self.assertIs(out[1], items[1])
        # A record that already carries the field keeps and extends it.
        out = uw.append_triggers(items, "axe", 8, [(2, "new")], KEY)
        self.assertEqual(out[1][8], [(1, "old"), (2, "new")])
        self.assertIs(out[0], items[0])

    def test_append_triggers_pads_missing_offsets_with_zero(self):
        # A map-icon-shaped record of 5 fields: offsets at 5..7 read as the
        # kit's absent defaults (0), the trigger list lands at index 8.
        icons = [("town", 0, "town", 1, 0)]
        out = uw.append_triggers(icons, "town", 8, [(3, "init")], KEY)
        self.assertEqual(out[0], ("town", 0, "town", 1, 0, 0, 0, 0, [(3, "init")]))
        self.assertEqual(icons[0], ("town", 0, "town", 1, 0))

    def test_replace_field_and_entry(self):
        out = uw.replace_field(self.lst, "spear#1", 1, 42, KEY)
        self.assertEqual(out[1], ("Spear", 42, []))
        self.assertIs(out[3], self.lst[3])
        out = uw.replace_entry(self.lst, "beta", ("beta", 9), KEY)
        self.assertEqual(out[2], ("beta", 9))
        self.unchanged()

    def test_extend_rejects_name_clash(self):
        out = uw.extend(self.lst, [("gamma", 4)], KEY)
        self.assertEqual(out[-1], ("gamma", 4))
        self.assertEqual(len(out), 5)
        self.assertRaises(uw.UwRuntimeError, uw.extend, self.lst, [("ALPHA", 5)], KEY)
        self.assertRaises(uw.UwRuntimeError, uw.extend, self.lst, [("d", 1), ("D", 2)], KEY)
        self.unchanged()

    def test_tag_all_prepends_to_every_block(self):
        lst = [("a", [], [(1,)]), ("b", 0, "not a block"), ("c", 0)]
        out = uw.tag_all(lst, 2, lambda e: [(9, e[0])])
        self.assertEqual(out[0], ("a", [], [(9, "a"), (1,)]))
        self.assertIs(out[1], lst[1])
        self.assertIs(out[2], lst[2])
        self.assertEqual(lst[0], ("a", [], [(1,)]))

    def test_unnamed_table_helpers(self):
        lst = ["a", "b", "c"]
        self.assertEqual(uw.insert_before(lst, 0, ["x"]), ["x", "a", "b", "c"])
        self.assertEqual(uw.insert_before(lst, 3, ["x"]), ["a", "b", "c", "x"])
        self.assertEqual(uw.insert_after(lst, 2, ["x"]), ["a", "b", "c", "x"])
        self.assertRaises(uw.UwRuntimeError, uw.insert_after, lst, 3, ["x"])
        self.assertRaises(uw.UwRuntimeError, uw.insert_before, lst, 4, ["x"])
        self.assertEqual(uw.remove_where(lst, lambda i, e: i == 1), ["a", "c"])
        self.assertEqual(lst, ["a", "b", "c"])

    def test_append_entry_keeps_the_existing_entries(self):
        """A simple trigger is `(check_interval, ops)`: unnamed, so it needs no name check."""
        lst = [(24, [(1,)]), (6, [(2,)])]
        out = uw.append_entry(lst, (1, [(3,)]))
        self.assertEqual(out, [(24, [(1,)]), (6, [(2,)]), (1, [(3,)])])
        self.assertIs(out[0], lst[0])
        self.assertEqual(len(lst), 2)


class Menus(unittest.TestCase):
    """Menu layout module_game_menus.py:20-32: (id, flags, text, mesh, enter ops, options)."""

    def setUp(self):
        self.menus = [
            ("camp", 0, "Old", "none", [], [
                ("wait", [], "Wait", [(1, "a")]),
                ("leave", [(2,)], "Leave", [], "Door"),
            ]),
            ("other", 0, "X", "none", [], []),
        ]
        self.before = repr(self.menus)

    def tearDown(self):
        self.assertEqual(repr(self.menus), self.before, "input list was mutated")

    def opts(self, menus):
        return [o[0] for o in menus[0][5]]

    def test_set_text(self):
        out = uw.set_text(self.menus, "camp", 2, "New", key=KEY)
        self.assertEqual(out[0][2], "New")
        self.assertIs(out[1], self.menus[1])

    def test_add_option_positions(self):
        new = ("uw_x", [], "X", [])
        self.assertEqual(self.opts(uw.add_option(self.menus, "camp", 5, new, key=KEY)), ["wait", "leave", "uw_x"])
        self.assertEqual(self.opts(uw.add_option(self.menus, "camp", 5, new, after="wait", key=KEY)), ["wait", "uw_x", "leave"])
        self.assertEqual(self.opts(uw.add_option(self.menus, "camp", 5, new, before="wait", key=KEY)), ["uw_x", "wait", "leave"])
        self.assertRaises(uw.UwRuntimeError, uw.add_option, self.menus, "camp", 5, ("wait", [], "W", []), key=KEY)
        self.assertRaises(uw.UwRuntimeError, uw.add_option, self.menus, "camp", 5, new, after="nope", key=KEY)

    def test_change_option_keeps_unnamed_parts(self):
        out = uw.change_option(self.menus, "camp", 5, "leave", text="Go", key=KEY)
        self.assertEqual(out[0][5][1], ("leave", [(2,)], "Go", [], "Door"))
        out = uw.change_option(self.menus, "camp", 5, "wait", condition=[(3,)], consequence=[], key=KEY)
        self.assertEqual(out[0][5][0], ("wait", [(3,)], "Wait", []))

    def test_remove_option(self):
        self.assertEqual(self.opts(uw.remove_option(self.menus, "camp", 5, "wait", key=KEY)), ["leave"])
        self.assertRaises(uw.UwRuntimeError, uw.remove_option, self.menus, "camp", 5, "nope", key=KEY)

    def test_add_entry(self):
        out = uw.add_entry(self.menus, ("uw_ask", 0, "Q", "none", [], []), key=KEY)
        self.assertEqual([m[0] for m in out], ["camp", "other", "uw_ask"])
        self.assertRaises(uw.UwRuntimeError, uw.add_entry, self.menus, ("camp", 0, "", "none", [], []), key=KEY)


class Dialogs(unittest.TestCase):
    """Dialog lines module_dialogs.py:15-44: (speaker, starting state, conditions, text, ending
    state, consequences[, voice-over]); the kit scans them top to bottom."""

    def setUp(self):
        # The kit's conversation-preparation line: never displayed, it fills $g_talk_troop and the
        # other globals in its condition block (module_dialogs.py:47-188).
        self.preparation = [None, "start", [(1, "store_conversation_troop", "$g_talk_troop"), (31, 1, 0)],
                            "Warning: This line is never displayed.", "close_window", []]
        self.dialogs = [
            self.preparation,
            [None, "start", [], "Do I know you?", "lord_meet_neutral", []],
            [None, "lord_meet_neutral", [], "A name.", "lord_intro", []],
        ]
        self.before = repr(self.dialogs)

    def tearDown(self):
        self.assertEqual(repr(self.dialogs), self.before, "input list was mutated")

    def test_lines_go_before_native_lines_of_the_same_state(self):
        lines = [[None, "start", [], "Who are you?", "uw_first_meeting_0", []]]
        out = uw.insert_before_state(self.dialogs, "start", lines)
        self.assertIsNot(out, self.dialogs)
        self.assertEqual([e[3] for e in out], [
            "Warning: This line is never displayed.",
            "Who are you?",
            "Do I know you?",
            "A name.",
        ])
        self.assertEqual(out[1], lines[0])
        # The preparation line stays at the head, so $g_talk_troop is written before the new line
        # is scanned; every entry the patch does not name stays the same object.
        self.assertIs(out[0], self.preparation)
        self.assertIs(out[2], self.dialogs[1])
        self.assertIs(out[3], self.dialogs[2])

    def test_a_state_of_the_mod_goes_at_the_end(self):
        lead = [[None, "start", [], "Tell me of the roads.", "uw_roads", []]]
        out = uw.insert_before_state(self.dialogs, "start", lead)
        lines = [[None, "uw_roads", [], "Bandits by the river.", "close_window", []]]
        out2 = uw.insert_before_state(out, "uw_roads", lines)
        self.assertEqual(out2[-1], lines[0])
        self.assertEqual(out2[:-1], out)

    def test_a_state_native_never_plays_is_an_error(self):
        self.assertRaises(uw.UwRuntimeError, uw.insert_before_state, self.dialogs, "uw_none_0", [[]])

    def test_a_line_is_changed_by_its_state_and_place(self):
        # `override dialog.start[1] "Who goes there?" when false`: the 2nd line of "start", counted from 0
        out = uw.line_text(self.dialogs, "start", 1, 3, "Who goes there?")
        out = uw.line_ops(out, "start", 1, 2, [(31, 1, 0)], "replace")
        self.assertEqual(out[1], [None, "start", [(31, 1, 0)], "Who goes there?", "lord_meet_neutral", []])
        self.assertIs(out[0], self.preparation)
        self.assertIs(out[2], self.dialogs[2])
        out = uw.line_ops(self.dialogs, "lord_meet_neutral", 0, 5, [(2133, "$x", 1)], "append")
        self.assertEqual(out[2][5], [(2133, "$x", 1)])

    def test_a_line_that_is_not_there_is_an_error(self):
        self.assertRaises(uw.UwRuntimeError, uw.line_text, self.dialogs, "start", 2, 3, "x")
        self.assertRaises(uw.UwRuntimeError, uw.line_ops, self.dialogs, "nowhere", 0, 2, [], "replace")

    def test_index_ops_edits_unnamed_triggers_without_mutating(self):
        triggers = [(24.0, [(1, "a")]), (1.0, [(2, "b")])]
        before = repr(triggers)
        out = uw.index_ops(triggers, 0, 1, [(9,)], "prepend")
        out = uw.index_ops(out, 1, 1, [], "replace")
        self.assertEqual(out[0], (24.0, [(9,), (1, "a")]))
        self.assertEqual(out[1], (1.0, []))
        self.assertEqual(repr(triggers), before)
        self.assertRaises(uw.UwRuntimeError, uw.index_ops, triggers, 2, 1, [], "replace")
        self.assertRaises(uw.UwRuntimeError, uw.index_ops, triggers, -1, 1, [], "replace")

    def test_find_line_and_find_option_return_exact_entries_for_fingerprinting(self):
        self.assertEqual(uw.find_line(self.dialogs, "start", 1), self.dialogs[1])
        self.assertRaises(uw.UwRuntimeError, uw.find_line, self.dialogs, "start", 9)
        menus = [("camp", 0, "Old", "none", [], [("wait", [], "Wait", []), ("leave", [], "Leave", [])])]
        self.assertEqual(uw.find_option(menus, "camp", "leave", key=KEY), ("leave", [], "Leave", []))
        self.assertRaises(uw.UwRuntimeError, uw.find_option, menus, "camp", "missing", key=KEY)


# Operation numbers from the kit's header_operations.py (set_trigger_result 2075, set_result_string 60,
# assign 2133, str_store_string 2320).
CODES = {"set_trigger_result": 2075, "set_result_string": 60, "assign": 2133, "str_store_string": 2320}


class Fingerprints(unittest.TestCase):
    def setUp(self):
        self.lst = [
            ("game_get_troop_wage", [(2075, 0), (60, "str_x")]),
            ("other", []),
        ]

    def test_same_entry_same_hash(self):
        a = ("alpha", 0, [(1, "script_x")], [(0, 0, 0, [], [])])
        b = ("alpha", 0, [(1, "script_x")], [(0, 0, 0, [], [])])
        self.assertEqual(uw.fingerprint(a), uw.fingerprint(b))
        self.assertEqual(len(uw.fingerprint(a)), 40)

    def test_field_change_new_hash(self):
        a = ("alpha", 0, [(1, "script_x")])
        self.assertNotEqual(uw.fingerprint(a), uw.fingerprint(("alpha", 1, [(1, "script_x")])))
        self.assertNotEqual(uw.fingerprint(a), uw.fingerprint(("alpha", 0, [(1, "script_y")])))
        # A tuple and a list with the same items are different kit data.
        self.assertNotEqual(uw.fingerprint(a), uw.fingerprint(["alpha", 0, [(1, "script_x")]]))

    def test_expect_passes_and_names_the_origin_on_change(self):
        h = uw.fingerprint(self.lst[1])
        self.assertEqual(uw.expect(self.lst, "other", h, "features/a.uw:3", KEY), 1)
        try:
            uw.expect(self.lst, "game_get_troop_wage", h, "features/a.uw:7", KEY)
        except uw.UwRuntimeError as e:
            self.assertIn("features/a.uw:7", str(e))
            self.assertIn("game_get_troop_wage", str(e))
        else:
            self.fail("a changed fingerprint must stop the build")

    def test_expect_still_finds_like_find(self):
        self.assertRaises(uw.UwRuntimeError, uw.expect, self.lst, "gamma", "0" * 40, "x.uw:1", KEY)

    def test_results_to_pool(self):
        body = [(1, "x"), (2075, ":wage"), (60, "str_wage"), (2075, 0)]
        out = uw.results_to_pool(body, "reg0", "s0", CODES)
        self.assertEqual(out, [(1, "x"), (2133, "reg0", ":wage"), (2320, "s0", "str_wage"), (2133, "reg0", 0)])
        self.assertIsInstance(out, list)
        self.assertEqual(body[1], (2075, ":wage"), "input block was mutated")
        self.assertIsInstance(uw.results_to_pool(tuple(body), 0, 0, CODES), tuple)


if __name__ == "__main__":
    unittest.main()
