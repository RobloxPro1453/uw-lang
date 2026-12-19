//! C3.1–C3.2 (DIL_V1 §8): `class Camp max 16 { … }` — columns on the hidden list troop, an instance is its row,
//! `none` is -1; constructor, fields, methods with `self`, `free()`, `for k in Camp`.

use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a uw_core::Lowered, suffix: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(name, _)| name.ends_with(suffix)).unwrap_or_else(|| panic!("no {suffix}")).1
}

const CAMP: &str = "class Camp max 16 {\n  nights = 0\n  owner: troop\n  fn rest(self, by: number = 1) {\n    self.nights += by\n  }\n  fn tired(self) -> bool {\n    return self.nights > 3\n  }\n}\n";

#[test]
fn a_class_takes_a_column_per_field_and_one_for_alive_in_the_lock() {
    let lowered = lower_ok(&[("c", CAMP)]);
    let lock = format!("{:?}", lowered.slot_lock);
    for column in ["uwclass_c_4Camp_nights", "uwclass_c_4Camp_owner", "uwclass_c_4Camp__alive"] {
        assert!(lock.contains(column), "{column} in {lock}");
    }
}

#[test]
fn the_constructor_takes_the_first_free_row_or_gives_none() {
    let lowered = lower_ok(&[("c", &format!("{CAMP}var v = 0\nfn f() {{\n  let k = Camp(nights = 2)\n  if k != none {{\n    v = 1\n  }}\n}}\n"))]);
    let ops = script(&lowered, "_f");
    let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
    assert!(names.contains(&"try_for_range"), "{names:?}");
    // starts as none, marks the row taken, writes nights = 2 (2000) and owner = none
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(-1))), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "troop_set_slot" && op.args.get(2) == Some(&Arg::Int(1))), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(2000))), "{ops:?}");
    // `k != none` compares the raw row with -1
    assert!(ops.iter().any(|op| op.name == "neq" && op.args.contains(&Arg::Int(-1))), "{ops:?}");
}

#[test]
fn fields_are_read_and_written_through_the_row_with_a_guard() {
    let lowered = lower_ok(&[("c", &format!("{CAMP}var v = 0\nfn f() {{\n  let k = Camp()\n  k.nights = 5\n  v = k.nights\n}}\n"))]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().filter(|op| op.name == "is_between").count() >= 2, "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "troop_get_slot"), "{ops:?}");
}

#[test]
fn a_method_is_a_function_with_self_and_is_called_on_an_instance() {
    let lowered = lower_ok(&[("c", &format!("{CAMP}var v = 0\nfn f() {{\n  let k = Camp()\n  k.rest(by = 2)\n  if k.tired() {{\n    v = 1\n  }}\n}}\n"))]);
    let rest = script(&lowered, "_Camp__rest");
    assert!(rest.iter().any(|op| op.name == "troop_set_slot"), "{rest:?}");
    let ops = script(&lowered, "_f");
    let calls: Vec<&Op> = ops.iter().filter(|op| op.name == "call_script").collect();
    assert_eq!(calls[0].args[0], Arg::Name("script_uw_c_Camp__rest".into()));
    assert_eq!(calls[0].args.len(), 3, "self and by: {calls:?}");
    assert_eq!(calls[1].args[0], Arg::Name("script_uw_c_Camp__tired".into()));
}

#[test]
fn for_goes_over_live_rows_and_free_gives_a_row_back() {
    let lowered = lower_ok(&[("c", &format!("{CAMP}var n = 0\nfn f() {{\n  for k in Camp where k.nights > 3 {{\n    k.free()\n  }}\n  n = count k in Camp\n}}\n"))]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().filter(|op| op.name == "try_for_range").count() >= 2, "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "troop_set_slot" && op.args.get(2) == Some(&Arg::Int(0))), "free: {ops:?}");
    // free gives back only a live row (1), never one a constructor holds (2)
    let free_at = ops.iter().position(|op| op.name == "troop_set_slot" && op.args.get(2) == Some(&Arg::Int(0))).unwrap();
    assert!(ops[free_at - 1].name == "eq" && ops[free_at - 1].args.get(1) == Some(&Arg::Int(1)), "{ops:?}");
}

#[test]
fn a_class_is_a_kind_for_parameters_and_other_files() {
    lower_ok(&[
        ("c", CAMP),
        ("m", "var v = 0\nfn keep(k: Camp) {\n  k.rest()\n  v = k.nights\n}\nfn f() {\n  let k = Camp(owner = troop.player)\n  keep(k)\n}\n"),
    ]);
}

#[test]
fn each_text_value_is_stored_before_the_next_argument_runs() {
    // two calls return text in the same string register: the first is kept in its row before the second runs
    let src = "class Camp max 4 {\n  first: text\n  second: text\n}\nfn first_word() -> text {\n  return \"a\"\n}\nfn second_word() -> text {\n  return \"b\"\n}\nfn f() {\n  let k = Camp(first = first_word(), second = second_word())\n}\n";
    let lowered = lower_ok(&[("c", src)]);
    let ops = script(&lowered, "_f");
    let calls: Vec<usize> = ops.iter().enumerate().filter(|(_, op)| op.name == "call_script").map(|(i, _)| i).collect();
    let names: Vec<usize> = ops.iter().enumerate().filter(|(_, op)| op.name == "troop_set_name").map(|(i, _)| i).collect();
    assert_eq!(calls.len(), 2, "{ops:?}");
    assert!(names.iter().any(|&n| calls[0] < n && n < calls[1]), "first stored between the calls: {ops:?}");
    assert!(names.iter().any(|&n| n > calls[1]), "{ops:?}");
    // the row is reserved (2, which `for k in Camp` skips) while the calls run, and live (1) only after them
    let set_alive = |v: i64| ops.iter().position(|op| op.name == "troop_set_slot" && op.args.get(2) == Some(&Arg::Int(v)));
    let (reserved, live) = (set_alive(2).expect("reserved"), set_alive(1).expect("live"));
    assert!(reserved < calls[0] && calls[1] < live, "{ops:?}");
}

#[test]
fn a_constructor_without_texts_does_not_run_out_of_string_registers() {
    let fields: String = (0..8).map(|i| format!("  t{i}: text\n")).collect();
    let src = format!("class Many max 2 {{\n{fields}}}\nfn f() {{\n  let k = Many()\n}}\n");
    let lowered = lower_ok(&[("c", &src)]);
    let ops = script(&lowered, "_f");
    assert_eq!(ops.iter().filter(|op| op.name == "str_clear").count(), 1, "one cleared register: {ops:?}");
    assert_eq!(ops.iter().filter(|op| op.name == "troop_set_name").count(), 8, "{ops:?}");
}

#[test]
fn class_mistakes_are_explained() {
    let err = lower_err(&[("c", &format!("{CAMP}fn f() {{\n  let k = Camp(days = 2)\n}}\n"))]);
    assert!(err.contains("has no field 'days'") && err.contains("nights, owner"), "{err}");
    let err = lower_err(&[("c", "class Note max 4 {\n  t: text = 1\n}\n")]);
    assert!(err.contains("a text field starts empty"), "{err}");
    let err = lower_err(&[("c", "class Bad max 0 {\n  n = 0\n}\n")]);
    assert!(err.contains("1 to 4096"), "{err}");
    let errors = uw_core::parse("c", "features/c.uw", "class NoMax {\n  n = 0\n}\n").expect_err("max needed");
    assert!(errors[0].message.contains("a `class` needs its maximum size"), "{errors:?}");
    assert_eq!(errors[0].code, "E1");
}

#[test]
fn coderabbit_class_review() {
    // keys stay one-to-one
    let lowered = lower_ok(&[("c", "class A_b max 2 {
  c = 0
}
class A max 2 {
  b_c = 0
}
")]);
    let lock = format!("{:?}", lowered.slot_lock);
    assert!(lock.contains("uwclass_c_3A_b_c") && lock.contains("uwclass_c_1A_b_c"), "{lock}");
    // `_alive` and `free` are the class's own words
    let err = lower_err(&[("c", "class C max 1 {
  _alive = 0
}
")]);
    assert!(err.contains("class's own word"), "{err}");
    // an object field on `none` is `none`
    let lowered = lower_ok(&[("c", "class Node max 2 {
  next: Node
  value = 0
}
fn f() {
  let n = Node()
  let m = n.next
}
")]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(-1))), "{ops:?}");
    // a method's self is its own class
    let errors = uw_core::parse("c", "features/c.uw", "class A max 1 {
  n = 0
  fn m(self: B) {
    self.n = 1
  }
}
").expect_err("self kind");
    assert!(errors[0].message.contains("`self` is a A"), "{errors:?}");
}

// C3.3: a `pos` field is four columns (x, y, z, turn around z), like `var troop.home: pos`.
const SPOT: &str = "class Spot max 4 {\n  home: pos\n  n = 0\n}\n";

#[test]
fn a_pos_field_takes_four_columns_and_warns_w1() {
    let lowered = lower_ok(&[("c", SPOT)]);
    let lock = format!("{:?}", lowered.slot_lock);
    for column in ["home__x", "home__y", "home__z", "home__rot_z"] {
        assert!(lock.contains(&format!("uwclass_c_4Spot_{column}")), "{column} in {lock}");
    }
    assert!(lowered.warnings.iter().any(|w| w.message.contains("W0301")), "{:?}", lowered.warnings);
}

#[test]
fn a_pos_field_is_built_written_and_read_by_axis() {
    let src = format!(
        "{SPOT}var v = 0\nfn f() {{\n  let s = Spot(home = (1, 2, 3))\n  s.home = (4, 5)\n  let p = s.home\n  v = s.home.y + p.x\n}}\n"
    );
    let lowered = lower_ok(&[("c", &src)]);
    let ops = script(&lowered, "_f");
    let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
    // constructor and `s.home = …` take the position apart; reading builds it again
    assert!(names.iter().filter(|n| **n == "position_get_rotation_around_z").count() >= 2, "{names:?}");
    assert!(names.contains(&"position_rotate_z"), "{names:?}");
    // 4 columns at construction + 1 alive mark + 1 for n, then 4 for the write
    assert!(names.iter().filter(|n| **n == "troop_set_slot").count() >= 10, "{names:?}");
}

#[test]
fn pos_field_mistakes_are_explained() {
    let err = lower_err(&[("c", &format!("{SPOT}var v = 0\nfn f() {{\n  let s = Spot()\n  v = s.home\n}}\n"))]);
    assert!(err.contains("not a number") && err.contains(".x"), "{err}");
    let err = lower_err(&[("c", &format!("{SPOT}fn f() {{\n  let s = Spot()\n  s.home += (1, 2)\n}}\n"))]);
    assert!(err.contains("only takes `="), "{err}");
    let err = lower_err(&[("c", &format!("{SPOT}fn f() {{\n  let s = Spot(home = 5)\n}}\n"))]);
    assert!(err.contains("is a pos"), "{err}");
    let err = lower_err(&[("c", "class S max 2 {\n  home: pos = 0\n}\n")]);
    assert!(err.contains("starts at (0, 0, 0)"), "{err}");
    let err = lower_err(&[("c", "class S max 2 {\n  home: pos\n  home__x = 0\n}\n")]);
    assert!(err.contains("pick another name"), "{err}");
}

// C3.3: text and list fields, and the reserved rows a class may grow into.

const NOTE: &str = "class Note max 3 {\n  title: text\n  marks: list[2]\n}\n";

#[test]
fn a_text_field_is_a_hidden_troop_per_reserved_row() {
    let lowered = lower_ok(&[("c", &format!("{NOTE}fn f() {{\n  let n = Note(title = \"Hi\")\n  n.title += \"!\"\n  let t = n.title\n}}\n"))]);
    let lock = lowered.slot_lock.to_text();
    // max 3 reserves 4 rows: one troop each
    for row in 0..4 {
        assert!(lock.contains(&format!("uwtext_c_4Note_title_{row} ")), "{lock}");
    }
    assert!(!lock.contains("uwtext_c_4Note_title_4 "), "{lock}");
    let ops = script(&lowered, "_f");
    let first = Arg::Name("trp_uwtext_c_4Note_title_0".into());
    assert!(ops.iter().filter(|op| op.name == "store_add" && op.args[2] == first).count() >= 3, "constructor, write, read: {ops:?}");
    // `none` (-1) is outside the run: a read is empty, a write skipped
    assert!(ops.iter().any(|op| op.name == "is_between" && op.args[1] == Arg::Int(0) && op.args[2] == Arg::Int(4)), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "str_clear"), "{ops:?}");
}

#[test]
fn a_list_field_takes_n_slots_per_row_and_is_empty_on_none() {
    let lowered = lower_ok(&[("c", &format!("{NOTE}fn f(n: Note) {{\n  n.marks[1] = 5\n  let m = n.marks[1]\n}}\n"))]);
    let ops = script(&lowered, "_f");
    // row `n` starts at base + n * 2; on `none` the length stays 0 so the index guard fails
    assert!(ops.iter().any(|op| op.name == "store_mul" && op.args[2] == Arg::Int(2)), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "is_between" && op.args[2] == Arg::Int(3)), "row guard by max: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args[1] == Arg::Int(2)), "{ops:?}");
    let lock = lowered.slot_lock.to_text();
    let base = lowered.slot_lock.get("troop", "uwclass_c_4Note_marks").expect("marks column");
    let end = lowered.slot_lock.get("list_end_troop", "uwclass_c_4Note_marks").expect("marks end");
    assert_eq!(end - base, 8, "4 reserved rows x 2 elements: {lock}");
}

#[test]
fn a_list_of_objects_field_gives_objects_and_the_constructor_zeroes_lists() {
    let lowered = lower_ok(&[(
        "c",
        "class Crew max 2 {\n  men: list[3] of troop\n}\nfn f(t: troop) {\n  let c = Crew()\n  c.men[0] = t\n  let first = c.men[0]\n  first.name = \"Ser\"\n}\n",
    )]);
    let ops = script(&lowered, "_f");
    assert!(ops.iter().any(|op| op.name == "troop_set_slot" && op.args[2] == Arg::Int(0)), "zeroed: {ops:?}");
}

#[test]
fn text_and_list_field_mistakes_are_explained() {
    let err = lower_err(&[("c", &format!("{NOTE}fn f(n: Note) {{\n  n.marks = 2\n}}\n"))]);
    assert!(err.contains("is a list"), "{err}");
    let err = lower_err(&[("c", &format!("{NOTE}fn f(n: Note) {{\n  let x = n.marks\n}}\n"))]);
    assert!(err.contains("is a list"), "{err}");
    let err = lower_err(&[("c", &format!("{NOTE}fn f() {{\n  let n = Note(marks = 1)\n}}\n"))]);
    assert!(err.contains("starts with every element 0"), "{err}");
    let err = lower_err(&[("c", "class B max 2 {\n  rows: list[2] of list\n}\n")]);
    assert!(err.contains("one level only"), "{err}");
    let err = lower_err(&[("c", "class B max 2 {\n  rows: list\n}\n")]);
    assert!(err.contains("needs its number of elements"), "{err}");
}

#[test]
fn a_class_grows_inside_its_reserved_rows_and_past_them_is_e8() {
    use uw_core::lower::{lower_locked, CoreData};
    let first = lower_ok(&[("c", "class G max 5 {\n  n = 0\n}\n")]);
    let lock = uw_core::slots::SlotLock::parse(&first.slot_lock.to_text()).expect("lock text");
    let build = |source: &str| {
        let files = common::parse_files(&[("c", source)]);
        lower_locked(&files, &common::atlas(), &CoreData::builtin().unwrap(), &lock)
    };
    // 5 → 8: inside the 8 reserved rows, the same slots
    let grown = build("class G max 8 {\n  n = 0\n}\n").expect("grows silently");
    assert_eq!(grown.slot_lock, first.slot_lock);
    let errors = build("class G max 9 {\n  n = 0\n}\n").expect_err("past the reserved rows");
    assert!(
        errors.iter().any(|e| e.code == "E8" && e.message.contains("grows past the 8 rows already saved for it in slots.lock")),
        "{errors:?}"
    );
}

#[test]
fn a_list_field_keeps_its_width_and_max_is_only_for_texts() {
    use uw_core::lower::{lower_locked, CoreData};
    let first = lower_ok(&[("c", "class L max 2 {\n  items: list[4]\n}\n")]);
    let lock = uw_core::slots::SlotLock::parse(&first.slot_lock.to_text()).expect("lock text");
    let files = common::parse_files(&[("c", "class L max 2 {\n  items: list[2]\n}\n")]);
    let errors = lower_locked(&files, &common::atlas(), &CoreData::builtin().unwrap(), &lock).expect_err("width changed");
    assert!(errors.iter().any(|e| e.message.contains("4 elements wide")), "{errors:?}");
    let errors = uw_core::parse("c", "features/c.uw", "var ready: bool max 8\n").expect_err("max on a bool");
    assert!(errors[0].message.contains("`max` here is for a text"), "{errors:?}");
}

/// C3.3: a written index past the end of a class's list field stops the build (an index known only in game stays guarded).
#[test]
fn a_written_index_outside_a_list_field_is_an_error() {
    let class = "class Bag max 4 {\n  items: list[3]\n}\n";
    for line in ["b.items[3] = 1", "let x = b.items[7]"] {
        let errors = lower_err(&[("c", &format!("{class}fn f(b: Bag) {{\n  {line}\n}}\n"))]);
        assert!(format!("{errors:?}").contains("is outside the list (0 to 2)"), "{line}: {errors:?}");
    }
    lower_ok(&[("c", &format!("{class}fn f(b: Bag, i: number) {{\n  b.items[2] = 1\n  b.items[i] = 2\n}}\n"))]);
}
