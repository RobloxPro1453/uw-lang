//! B2.1k / B2.3k / B2.4k lane regression tests: function-local lists (number, text, pos),
//! text lists' `.length` and `for`, compile-time bounds checks and inline-fn text arguments.

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once in {:?}", lowered.scripts.iter().map(|s| &s.0).collect::<Vec<_>>());
    &found[0].1
}

fn ops_named<'a>(ops: &'a [Op], name: &str) -> Vec<&'a Op> {
    ops.iter().filter(|op| op.name == name).collect()
}

#[test]
fn a_function_local_number_list_is_private_static_storage() {
    let lowered = lower_ok(&[(
        "a",
        "fn tally(i: number) {\n  let l: list[3] of number = [1, 2]\n  l[i] = 9\n  l[2] += 1\n  return l[0] + l[i] + l.length\n}\n",
    )]);
    let ops = script(&lowered, "_tally");
    // a variable index is guarded to 0..3
    assert!(
        ops_named(ops, "is_between")
            .iter()
            .any(|op| op.args.get(1) == Some(&Arg::Int(0))
                && matches!(op.args.get(2), Some(Arg::Local(l)) if l.ends_with("_len"))),
        "{ops:?}"
    );
    assert!(
        ops.iter().any(|op| op.name == "assign"
            && matches!(op.args.first(), Some(Arg::Local(l)) if l.ends_with("_holder"))
            && op.args.get(1) == Some(&Arg::Name("trp_uwstore".into()))),
        "the descriptor holder is the hidden store troop: {ops:?}"
    );
    assert!(
        ops_named(ops, "troop_set_slot")
            .iter()
            .all(|op| matches!(op.args.first(), Some(Arg::Local(l)) if l.ends_with("_holder"))),
        "writes go through the descriptor's hidden holder, never trp_player: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op.name == "store_mul"
            && matches!(op.args.get(1), Some(Arg::Local(l)) if l.ends_with("_len"))
            && op.args.get(2) == Some(&Arg::Int(1000))),
        "length of the descriptor is the fixed count as a UW number: {ops:?}"
    );
    let lock = lowered.slot_lock.to_text();
    assert!(lock.contains("uwfn_a_l_2"), "the fn-local list has a locked block: {lock}");
}

#[test]
fn constant_indices_outside_a_list_are_compile_errors() {
    // feature number list: read and write
    let err = lower_err(&[("a", "var nums: list[3]\nfn f() {\n  let x = nums[5]\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
    let err = lower_err(&[("a", "var nums: list[3]\nfn f() {\n  nums[3] = 1\n}\n")]);
    assert!(err.contains("index 3 is outside the list (0 to 2)"), "{err}");
    // function-local number list
    let err = lower_err(&[("a", "fn f() {\n  let l: list[3]\n  l[5] = 0\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
    let err = lower_err(&[("a", "fn f() -> number {\n  let l: list[3]\n  return l[3]\n}\n")]);
    assert!(err.contains("index 3 is outside the list (0 to 2)"), "{err}");
    // object list on a kind
    let err = lower_err(&[("a", "var troop.marks: list[3]\nfn f(t: troop) {\n  let x = t.marks[5]\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
    // feature text list and function-local text list
    let err = lower_err(&[("a", "var log: list[3] of text\nfn f() {\n  let t = log[5]\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
    let err = lower_err(&[("a", "fn f() {\n  let log: list[3] of text\n  log[5] = \"x\"\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
    // function-local pos list (stride-4 storage still checks element indices)
    let err = lower_err(&[("a", "fn f() {\n  let sq: list[3] of pos\n  let p = sq[5]\n}\n")]);
    assert!(err.contains("index 5 is outside the list (0 to 2)"), "{err}");
}

#[test]
fn text_list_length_and_for_loop_work() {
    let lowered = lower_ok(&[(
        "a",
        "var log: list[3] of text\nfn keep() {\n  log[0] = \"one\"\n  log[1] = \"two\"\n  let n = log.length\n  for s in log {\n    display.message(s)\n  }\n}\n",
    )]);
    let ops = script(&lowered, "_keep");
    let range = ops_named(ops, "try_for_range");
    assert_eq!(range.len(), 1, "{ops:?}");
    assert_eq!(&range[0].args[1..], &[Arg::Int(0), Arg::Int(3)], "for walks 0..3: {ops:?}");
    assert!(ops.iter().any(|op| op.args.contains(&Arg::Int(3000))), "log.length is 3: {ops:?}");
    assert!(ops.iter().any(|op| op.name == "str_clear"), "the loop clears its text register each turn: {ops:?}");
    let lock = lowered.slot_lock.to_text();
    for i in 0..3 {
        assert!(lock.contains(&format!("uwtext_a_log_{i} = {i}")), "{lock}");
    }
}

#[test]
fn function_local_text_and_pos_lists_work() {
    let lowered = lower_ok(&[(
        "a",
        "fn note() {\n  let log: list[2] of text\n  log[0] = \"a\"\n  log[1] = \"b\"\n  for s in log {\n    display.message(s)\n  }\n  return log.length\n}\n",
    )]);
    let ops = script(&lowered, "_note");
    assert_eq!(
        &ops_named(ops, "try_for_range")[0].args[1..],
        &[Arg::Int(0), Arg::Int(2)],
        "the text loop walks 0..2: {ops:?}"
    );
    assert!(ops.iter().any(|op| op.args.contains(&Arg::Int(2000))), "length 2: {ops:?}");
    let lock = lowered.slot_lock.to_text();
    assert!(lock.contains("uwtext_uwfn_a_log_2_0"), "{lock}");
    assert!(lock.contains("uwtext_uwfn_a_log_2_1"), "{lock}");

    let lowered = lower_ok(&[(
        "a",
        "fn spots(i: number) {\n  let sq: list[2] of pos = [(1, 2)]\n  sq[i] = (3, 4)\n  let p = sq[1]\n  for q in sq {\n    let d = q.x\n  }\n  return sq.length + p.y\n}\n",
    )]);
    let ops = script(&lowered, "_spots");
    assert!(
        ops_named(ops, "is_between")
            .iter()
            .any(|op| op.args.get(1) == Some(&Arg::Int(0))
                && matches!(op.args.get(2), Some(Arg::Local(l)) if l.ends_with("_len"))),
        "the dynamic pos index is guarded by the descriptor's element count: {ops:?}"
    );
    assert!(
        ops.iter().any(|op| op.name == "store_mul"
            && matches!(op.args.get(1), Some(Arg::Local(l)) if l.ends_with("_len"))
            && op.args.get(2) == Some(&Arg::Int(1000))),
        "sq.length is the element count as a UW number: {ops:?}"
    );
    let lock = lowered.slot_lock.to_text();
    let base = lowered.slot_lock.get("troop", "uwfn_a_sq_2").expect("pos list block");
    assert_eq!(lowered.slot_lock.get("list_end_troop", "uwfn_a_sq_2"), Some(base + 8), "stride-4 block: {lock}");
}

#[test]
fn inline_fn_text_parameter_is_copied_not_aliased() {
    // A typed `: text` inline parameter and an untyped one both copy the argument.
    let lowered = lower_ok(&[(
        "a",
        "inline fn show(who: text) {\n  display.message(who)\n  who = \"changed\"\n  display.message(who)\n}\nfn go() {\n  let t = \"keep\"\n  show(\"plain\")\n  show(t)\n  display.message(t)\n}\n",
    )]);
    let ops = script(&lowered, "_go");
    assert!(!ops.iter().any(|op| op.name == "call_script"), "inline expansion emits no call: {ops:?}");
    assert_eq!(ops_named(ops, "display_message").len(), 5, "{ops:?}");
    // The caller's `keep` register is written once by its `let` and never overwritten by the body.
    let keep_reg = ops
        .iter()
        .find_map(|op| match (op.name.as_str(), &op.args[..]) {
            ("str_store_string", [Arg::Name(reg), Arg::Text(text)]) if text == "keep" || text == "@keep" => {
                Some(reg.clone())
            }
            _ => None,
        })
        .expect("the let text stores its own register");
    let writes = ops
        .iter()
        .filter(|op| op.name == "str_store_string" && op.args.first() == Some(&Arg::Name(keep_reg.clone())))
        .count();
    assert_eq!(writes, 1, "only the caller's own `let` writes its register: {ops:?}");
    assert_eq!(
        ops.last().and_then(|op| op.args.first()),
        Some(&Arg::Name(keep_reg)),
        "the caller still reads its own unchanged text after the inline body: {ops:?}"
    );
}
