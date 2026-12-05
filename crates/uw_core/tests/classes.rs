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
    for column in ["uwclass_c_Camp_nights", "uwclass_c_Camp_owner", "uwclass_c_Camp__alive"] {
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
    assert!(err.contains("C3.3"), "{err}");
    let err = lower_err(&[("c", "class Bad max 0 {\n  n = 0\n}\n")]);
    assert!(err.contains("1 to 4096"), "{err}");
    let errors = uw_core::parse("c", "features/c.uw", "class NoMax {\n  n = 0\n}\n").expect_err("max needed");
    assert!(errors[0].message.contains("how many of it can live"), "{errors:?}");
}
