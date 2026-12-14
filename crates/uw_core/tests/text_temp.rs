//! DIL_V1 B2.1 temporary text (`let t = "…"`, `s: text`, `-> text` in string registers) and B2.5 text
//! operations by their kit names (`text.encode_url`, `text.is_empty`, `text.store_date`).

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once in {:?}", lowered.scripts.iter().map(|s| &s.0).collect::<Vec<_>>());
    &found[0].1
}

fn texts(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .flat_map(|op| op.args.iter())
        .filter_map(|arg| if let Arg::Text(text) = arg { Some(text.clone()) } else { None })
        .collect()
}

fn op<'a>(ops: &'a [Op], name: &str) -> &'a Op {
    ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("no {name} in {ops:?}"))
}

fn names_of(ops: &[Op]) -> Vec<String> {
    ops.iter().map(|op| format!("{} {:?}", op.name, op.args)).collect()
}

#[test]
fn a_let_text_holds_its_own_string_register() {
    let lowered = lower_ok(&[(
        "a",
        "var gold = 3\nfn show() {\n  let t = \"Gold {gold}\"\n  let u = \"Sir {troop.player.name}\"\n  display.message(\"{t} / {u}\")\n}\n",
    )]);
    let ops = script(&lowered, "show");
    let stores: Vec<&Op> = ops.iter().filter(|op| op.name.starts_with("str_store_string")).collect();
    let Arg::Name(t) = &stores[0].args[0] else { panic!("{stores:?}") };
    let last = texts(ops).into_iter().last().unwrap();
    assert!(last.contains(&format!("{{{t}}}")), "the message reads t's register: {last} / {:?}", names_of(ops));
    let regs: std::collections::BTreeSet<String> =
        stores.iter().filter_map(|op| if let Arg::Name(r) = &op.args[0] { Some(r.clone()) } else { None }).collect();
    assert!(regs.len() >= 2, "two live texts never share a register: {:?}", names_of(ops));
}

#[test]
fn a_let_text_grows_and_is_set_again() {
    let lowered = lower_ok(&[("a", "fn show() {\n  let t = \"A\"\n  t += \"B\"\n  t = \"C{t}\"\n  display.message(t)\n}\n")]);
    let ops = script(&lowered, "show");
    let Arg::Name(t) = &op(ops, "str_store_string").args[0] else { panic!() };
    assert!(texts(ops).contains(&format!("@{{{t}}}B")), "{:?}", names_of(ops));
    assert!(texts(ops).contains(&format!("@C{{{t}}}")), "{:?}", names_of(ops));
}

#[test]
fn text_parameters_and_answers_travel_in_string_registers() {
    let lowered = lower_ok(&[(
        "a",
        "fn greet(who: text, n) -> text {\n  return \"Hi {who} x{n}\"\n}\nfn go() {\n  let g = greet(\"Bob\", 2)\n  display.message(g)\n}\n",
    )]);
    let greet = script(&lowered, "greet");
    // the text parameter takes no engine parameter: `n` is script parameter 1
    assert!(greet.iter().any(|op| op.name == "store_script_param" && op.args[1] == Arg::Int(1)), "{:?}", names_of(greet));
    assert!(!greet.iter().any(|op| op.name == "store_script_param" && op.args[1] == Arg::Int(2)), "{:?}", names_of(greet));
    let store = op(greet, "str_store_string");
    assert_eq!(store.args[0], Arg::Name("s37".into()), "the answer goes into the return register: {store:?}");
    assert!(texts(greet).iter().any(|t| t.contains("{s37}")), "the parameter is read from s37: {:?}", texts(greet));
    let go = script(&lowered, "go");
    let call = go.iter().position(|op| op.name == "call_script").unwrap();
    let placed = go.iter().position(|op| op.name.starts_with("str_store_string") && op.args[0] == Arg::Name("s37".into()));
    assert!(placed.is_some_and(|p| p < call), "the argument is in s37 before the call: {:?}", names_of(go));
    assert_eq!(go[call].args.len(), 2, "script + the number only: {:?}", go[call]);
}

#[test]
fn swapped_text_arguments_go_through_a_free_register() {
    let lowered = lower_ok(&[(
        "a",
        "fn two(a: text, b: text) {\n  display.message(\"{a}{b}\")\n}\nfn flip(a: text, b: text) {\n  two(b, a)\n}\n",
    )]);
    let flip = script(&lowered, "flip");
    let copies: Vec<&Op> = flip.iter().filter(|op| op.name == "str_store_string_reg").collect();
    assert_eq!(copies.len(), 3, "a swap needs one free register: {:?}", names_of(flip));
}

#[test]
fn a_text_does_not_outlive_a_call_or_reach_a_later_block() {
    let err = lower_err(&[("a", "fn f() {\n}\nfn show() {\n  let t = \"A\"\n  f()\n  display.message(t)\n}\n")]);
    assert!(err.contains("made before a function call"), "{err}");
    let err = lower_err(&[("a", "fn show() {\n  let t = \"A\"\n  after 2 seconds {\n    display.message(t)\n  }\n}\n")]);
    assert!(err.contains("does not live into this block"), "{err}");
    let err = lower_err(&[(
        "a",
        "fn f() {\n}\nfn show() {\n  let t = \"A\"\n  for i in 0..3 {\n    display.message(t)\n    f()\n  }\n}\n",
    )]);
    assert!(err.contains("made before this loop"), "{err}");
    // made inside the loop, after the call: fine
    lower_ok(&[("a", "fn f() {\n}\nfn show() {\n  for i in 0..3 {\n    f()\n    let t = \"A\"\n    display.message(t)\n  }\n}\n")]);
    // a call inside one text after an earlier text value of it
    let err = lower_err(&[(
        "a",
        "fn name() -> text {\n  return \"N\"\n}\nfn show() {\n  let t = \"A\"\n  display.message(\"{t} {name()}\")\n}\n",
    )]);
    assert!(err.contains("calls a function after an earlier text value"), "{err}");
}

#[test]
fn a_call_on_one_path_or_in_a_while_loop_is_seen() {
    // a write in the other branch does not make the text whole again after the call
    let err = lower_err(&[(
        "a",
        "var c = 1\nfn f() {\n}\nfn show() {\n  let t = \"A\"\n  if c > 0 {\n    f()\n  } else {\n    t = \"B\"\n  }\n  display.message(t)\n}\n",
    )]);
    assert!(err.contains("made before a function call"), "{err}");
    let err = lower_err(&[(
        "a",
        "fn f() {\n}\nfn show() {\n  let t = \"A\"\n  while t != \"\" max 3 {\n    f()\n  }\n}\n",
    )]);
    assert!(err.contains("made before this loop"), "{err}");
    // a number shown before a call in the same text is fine: numbers reach their registers after every call
    let lowered = lower_ok(&[(
        "a",
        "var n = 1\nfn name() -> text {\n  return \"N\"\n}\nfn show() {\n  display.message(\"{n} {name()}\")\n}\n",
    )]);
    let ops = names_of(script(&lowered, "show"));
    let call = ops.iter().position(|n| n.starts_with("call_script")).unwrap();
    let fill = ops.iter().position(|n| n.starts_with("assign")).unwrap();
    assert!(call < fill, "the number reaches its register after the call: {ops:?}");
    // a text part shown before a call in the same text is still refused
    let err = lower_err(&[(
        "a",
        "fn name() -> text {\n  return \"N\"\n}\nfn show() {\n  let t = \"A\"\n  display.message(\"{t} {name()}\")\n}\n",
    )]);
    assert!(err.contains("calls a function after an earlier") || err.contains("made before a function call"), "{err}");
}

#[test]
fn a_text_variable_grows_with_its_own_registers_even_when_lets_hold_most() {
    let lowered = lower_ok(&[(
        "a",
        "var title: text = \"T\"\nfn show() {\n  let a = \"1\"\n  let b = \"2\"\n  let c = \"3\"\n  title += \"!\"\n  display.message(\"{a}{b}{c}\")\n}\n",
    )]);
    let ops = script(&lowered, "show");
    let joined = ops.iter().rev().find(|op| op.name == "str_store_string" && matches!(&op.args[1], Arg::Text(t) if t.matches('{').count() == 2)).unwrap();
    let Arg::Text(text) = &joined.args[1] else { unreachable!() };
    let Arg::Name(dest) = &joined.args[0] else { unreachable!() };
    assert!(!text.contains(&format!("{{{dest}}}{{{dest}}}")), "old words and piece in different registers: {:?}", names_of(ops));
}

#[test]
fn too_many_live_texts_is_an_error() {
    let err = lower_err(&[(
        "a",
        "fn show() {\n  let a = \"1\"\n  let b = \"2\"\n  let c = \"3\"\n  let d = \"4\"\n  let e = \"5\"\n}\n",
    )]);
    assert!(err.contains("at most 4 `let` texts"), "{err}");
}

#[test]
fn kit_text_operations_work_on_a_let_text() {
    let lowered = lower_ok(&[(
        "a",
        "fn show() {\n  let d = text.store_date(24)\n  text.encode_url(d)\n  if text.is_empty(d) {\n    d = \"none\"\n  }\n  display.message(d)\n}\n",
    )]);
    let ops = script(&lowered, "show");
    let Arg::Name(d) = &op(ops, "str_store_date").args[0] else { panic!() };
    assert_eq!(op(ops, "str_encode_url").args, vec![Arg::Name(d.clone())]);
    assert_eq!(op(ops, "str_is_empty").args, vec![Arg::Name(d.clone())]);
}

#[test]
fn two_texts_still_do_not_compare() {
    let err = lower_err(&[(
        "a",
        "fn show() {\n  let a = \"x\"\n  let b = \"y\"\n  if a == b {\n    display.message(a)\n  }\n}\n",
    )]);
    assert!(err.contains("cannot compare two texts"), "{err}");
}
