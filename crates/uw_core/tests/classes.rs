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
}

#[test]
fn a_class_is_a_kind_for_parameters_and_other_files() {
    lower_ok(&[
        ("c", CAMP),
        ("m", "var v = 0\nfn keep(k: Camp) {\n  k.rest()\n  v = k.nights\n}\nfn f() {\n  let k = Camp(owner = troop.player)\n  keep(k)\n}\n"),
    ]);
}

#[test]
fn class_mistakes_are_explained() {
    let err = lower_err(&[("c", &format!("{CAMP}fn f() {{\n  let k = Camp(days = 2)\n}}\n"))]);
    assert!(err.contains("has no field 'days'") && err.contains("nights, owner"), "{err}");
    let err = lower_err(&[("c", "class Note max 4 {\n  text_: text\n}\n")]);
    assert!(err.contains("B2.3"), "{err}");
    let err = lower_err(&[("c", "class Bad max 0 {\n  n = 0\n}\n")]);
    assert!(err.contains("1 to 4096"), "{err}");
    let errors = uw_core::parse("c", "features/c.uw", "class NoMax {\n  n = 0\n}\n").expect_err("max needed");
    assert!(errors[0].message.contains("how many of it can live"), "{errors:?}");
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
    assert!(lowered.warnings.iter().any(|w| w.message.contains("W1")), "{:?}", lowered.warnings);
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
