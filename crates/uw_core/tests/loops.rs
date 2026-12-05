//! B3.1: statement `while … (max N)`, `break`, `continue` (DIL_V1 §6). Values are checked by running the lowered
//! operations (`sim`): the loops must stop where the source says, not only look right.

use uw_core::Op;

mod common;
mod sim;
use common::{lower_err, lower_ok};
use sim::Sim;

fn script(body: &str) -> Vec<Op> {
    let lowered = lower_ok(&[("a", &format!("fn f() {{\n{body}\n}}\n"))]);
    lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap().1.clone()
}

/// What `fn f` returns, in thousandths.
fn value(body: &str) -> i64 {
    Sim::run(&script(body)).reg0()
}

fn fn_err(body: &str) -> String {
    lower_err(&[("a", &format!("fn f() {{\n{body}\n}}\n"))])
}

#[test]
fn while_runs_while_its_condition_holds() {
    let src = "let i = 0\nlet s = 0\nwhile i < 5 {\ns += i\ni += 1\n}\nreturn s";
    assert_eq!(value(src), 10_000, "0+1+2+3+4");
    let ops = script(src);
    assert!(ops.iter().any(|op| op.name == "try_for_range"), "a while is the kit's try_for_range: {ops:?}");
    // a condition false from the start: no turn
    assert_eq!(value("let s = 0\nwhile s > 1 {\ns += 1\n}\nreturn s"), 0);
}

#[test]
fn while_stops_at_max() {
    assert_eq!(value("let n = 0\nwhile true max 3 {\nn += 1\n}\nreturn n"), 3000);
    const MAX: &str = "const LIMIT = 4\nfn f() {\nlet n = 0\nwhile n < 100 max LIMIT {\nn += 1\n}\nreturn n\n}\n";
    let lowered = lower_ok(&[("a", MAX)]);
    let ops = &lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap().1;
    assert_eq!(Sim::run(ops).reg0(), 4000, "a constant is a max too");
}

#[test]
fn while_without_max_stops_at_the_default_cap() {
    assert_eq!(value("let n = 0\nwhile true {\nn += 1\n}\nreturn n"), 10_000_000, "10 000 turns, then it stops");
}

#[test]
fn max_must_be_at_least_one() {
    let msg = fn_err("let n = 0\nwhile true max 0 {\nn += 1\n}\nreturn n");
    assert!(msg.contains("at least 1"), "{msg}");
}

#[test]
fn break_leaves_a_range_loop() {
    let src = "let s = 0\nfor i in 0..10 {\nif i == 4 {\nbreak\n}\ns += i\n}\nreturn s";
    assert_eq!(value(src), 6000, "0+1+2+3");
    let sim = Sim::run(&script(src));
    assert!(sim.steps < 200, "no turn runs after the break ({} steps)", sim.steps);
}

#[test]
fn continue_skips_the_rest_of_the_turn() {
    assert_eq!(value("let s = 0\nfor i in 0..6 {\nif i % 2 == 1 {\ncontinue\n}\ns += i\n}\nreturn s"), 6000, "0+2+4");
    let src = "let i = 0\nlet s = 0\nwhile i < 6 {\ni += 1\nif i == 3 {\ncontinue\n}\ns += i\n}\nreturn s";
    assert_eq!(value(src), 18_000, "1+2+4+5+6");
}

#[test]
fn break_leaves_a_while() {
    let src = "let i = 0\nwhile true {\nif i >= 7 {\nbreak\n}\ni += 1\n}\nreturn i";
    assert_eq!(value(src), 7000);
    assert!(Sim::run(&script(src)).steps < 500, "the break ends the loop long before the cap");
}

#[test]
fn break_in_the_else_part_and_at_the_end_of_a_turn() {
    let src = "let s = 0\nfor i in 0..10 {\nif i < 3 {\ns += 1\n} else {\nbreak\n}\n}\nreturn s";
    assert_eq!(value(src), 3000);
    assert_eq!(value("let s = 0\nfor i in 0..10 {\ns += 1\nbreak\n}\nreturn s"), 1000);
}

#[test]
fn break_leaves_only_the_inner_loop() {
    let src = "let s = 0\nfor i in 0..3 {\nfor j in 0..10 {\nif j == 2 {\nbreak\n}\ns += 1\n}\ns += 100\n}\nreturn s";
    assert_eq!(value(src), 306_000, "3 × (2 + 100)");
}

#[test]
fn break_leaves_a_loop_over_the_engines_objects() {
    // `try_for_agents` has no bound to lower: a flag makes the later turns do nothing
    let src = "let n = 0\nfor a in agent {\nif a == 3 {\nbreak\n}\nn += 1\n}\nreturn n";
    let ops = script(src);
    assert!(ops.iter().any(|op| op.name == "try_for_agents"), "{ops:?}");
    let mut sim = Sim { agents: vec![1, 2, 3, 4, 5], ..Sim::default() };
    sim.exec(&ops);
    assert_eq!(sim.reg0(), 2000, "agents 1 and 2 counted, then break");
}

#[test]
fn return_inside_a_while_stops_the_function() {
    let src = "let i = 0\nwhile true {\nif i * i > 10 {\nreturn i\n}\ni += 1\n}\nreturn -1";
    assert_eq!(value(src), 4000, "the first i with i*i > 10");
    let src = "for i in 0..10 {\nwhile true {\nif i == 2 {\nreturn i\n}\nbreak\n}\n}\nreturn -1";
    assert_eq!(value(src), 2000, "a return two loops deep");
}

#[test]
fn break_and_continue_outside_a_loop_are_errors() {
    for word in ["break", "continue"] {
        let msg = fn_err(&format!("let n = 0\nif n == 0 {{\n{word}\n}}"));
        assert!(msg.contains(&format!("`{word}` is only allowed inside a `for` or `while`")), "{msg}");
        assert!(msg.contains("use `return`"), "the help line names the way out of a function: {msg}");
    }
    // an `after` inside a loop runs later, outside it
    let msg = fn_err("for i in 0..3 {\nafter 2 seconds {\nbreak\n}\n}");
    assert!(msg.contains("only allowed inside"), "{msg}");
}

#[test]
fn break_must_end_its_block() {
    let msg = fn_err("let s = 0\nfor i in 0..3 {\nbreak\ns += 1\n}");
    assert!(msg.contains("must end its block"), "{msg}");
}

#[test]
fn max_is_still_a_name_outside_a_while() {
    // `max` is a word only after a `while` condition
    assert_eq!(value("let max = 2\nreturn max"), 2000);
}

#[test]
fn a_list_may_still_be_called_break() {
    // `break[0] = 1` is an element of a list, not the loop word
    let lowered = lower_ok(&[("a", "var break: list[2]\nvar continue: list[2]\nfn f() {\nbreak[0] = 1\ncontinue[1] = 2\n}\n")]);
    assert!(lowered.scripts.iter().any(|(name, _)| name.ends_with("_f")));
}

#[test]
fn an_or_group_does_not_leak_into_the_next_condition() {
    // the runner itself: `(a or b) and false` must be false
    assert_eq!(value("let r = 0\nif (1 == 1 or 2 == 2) and 0 == 1 {\nr = 1\n}\nreturn r"), 0);
}
