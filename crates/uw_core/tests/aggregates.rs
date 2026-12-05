//! Aggregates (DIL_V1 §4.5, ROADMAP B3.8): `count|any|all v in S where c`, `sum|min|max e for v in S where c`.
//! Each is a value usable anywhere an expression is. The scripts are run here on a tiny interpreter of the few
//! Warband operations they use (try blocks, `try_for_range`, `this_or_next`, arithmetic), so the tests check
//! the numbers the game would compute, not only which operations are written.

use std::collections::HashMap;

use uw_core::{parse, Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once");
    &found[0].1
}

// ---- a tiny Warband interpreter -----------------------------------------------------------------

struct Vm<'a> {
    ops: &'a [Op],
    vars: HashMap<String, i64>,
    /// how many turns of every loop ran their body past the first condition (for the early-stop test)
    steps: usize,
}

impl<'a> Vm<'a> {
    fn key(arg: &Arg) -> String {
        match arg {
            Arg::Local(name) => name.clone(),
            Arg::Global(name) => name.clone(),
            Arg::Reg(n) => format!("reg{n}"),
            other => panic!("not a place: {other:?}"),
        }
    }

    fn get(&self, arg: &Arg) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            other => *self.vars.get(&Self::key(other)).unwrap_or(&0),
        }
    }

    fn set(&mut self, arg: &Arg, value: i64) {
        self.vars.insert(Self::key(arg), value);
    }

    /// The `else_try`s and the `try_end` that belong to the block opened at `open`.
    fn block_parts(&self, open: usize) -> (Vec<usize>, usize) {
        let mut depth = 0;
        let mut elses = Vec::new();
        for (i, op) in self.ops.iter().enumerate().skip(open) {
            match op.name.as_str() {
                n if n == "try_begin" || n.starts_with("try_for_") => depth += 1,
                "else_try" if depth == 1 => elses.push(i),
                "try_end" => {
                    depth -= 1;
                    if depth == 0 {
                        return (elses, i);
                    }
                }
                _ => {}
            }
        }
        panic!("block at {open} never ends: {:?}", self.ops);
    }

    /// Runs `ops[from..to]`; `false` when a condition failed (the rest of the block is skipped).
    fn run(&mut self, from: usize, to: usize) -> bool {
        let mut i = from;
        let mut or_held = false;
        while i < to {
            let op = &self.ops[i];
            let a = |k: usize| op.args.get(k).cloned().unwrap_or(Arg::Int(0));
            match op.name.as_str() {
                "try_begin" => {
                    let (elses, end) = self.block_parts(i);
                    let mut starts = vec![i + 1];
                    starts.extend(elses.iter().map(|e| e + 1));
                    let mut ends = elses.clone();
                    ends.push(end);
                    for (s, e) in starts.into_iter().zip(ends) {
                        if self.run(s, e) {
                            break;
                        }
                    }
                    i = end + 1;
                    continue;
                }
                "try_for_range" => {
                    let (_, end) = self.block_parts(i);
                    let (lo, hi) = (self.get(&a(1)), self.get(&a(2)));
                    for n in lo..hi {
                        self.set(&a(0), n);
                        self.run(i + 1, end);
                    }
                    i = end + 1;
                    continue;
                }
                "eq" | "gt" | "ge" | "lt" | "le" | "neq" => {
                    let (l, r) = (self.get(&a(0)), self.get(&a(1)));
                    let mut holds = match op.name.as_str() {
                        "eq" => l == r,
                        "neq" => l != r,
                        "gt" => l > r,
                        "ge" => l >= r,
                        "lt" => l < r,
                        _ => l <= r,
                    };
                    if op.neg {
                        holds = !holds;
                    }
                    if op.this_or_next {
                        or_held |= holds;
                    } else {
                        let holds = holds || or_held;
                        or_held = false;
                        if !holds {
                            return false;
                        }
                    }
                }
                "assign" => {
                    let v = self.get(&a(1));
                    self.set(&a(0), v);
                }
                "val_add" => {
                    let v = self.get(&a(0)) + self.get(&a(1));
                    self.set(&a(0), v);
                }
                "val_div" => {
                    let v = self.get(&a(0)) / self.get(&a(1));
                    self.set(&a(0), v);
                }
                "store_add" => {
                    let v = self.get(&a(1)) + self.get(&a(2));
                    self.set(&a(0), v);
                }
                "store_sub" => {
                    let v = self.get(&a(1)) - self.get(&a(2));
                    self.set(&a(0), v);
                }
                "store_div" => {
                    let v = self.get(&a(1)) / self.get(&a(2));
                    self.set(&a(0), v);
                }
                "store_mul" => {
                    let v = self.get(&a(1)) * self.get(&a(2));
                    self.set(&a(0), v);
                    self.steps += 1; // the range loop's `store_mul` and every multiplication of a turn
                }
                other => panic!("the test interpreter does not know '{other}': {:?}", self.ops),
            }
            i += 1;
        }
        true
    }
}

/// Runs a lowered function and gives what it returns (reg0, in thousandths) and the work counter.
fn run_fn(src: &str, name: &str) -> (i64, usize) {
    let lowered = lower_ok(&[("agg", src)]);
    let ops = script(&lowered, name);
    let mut vm = Vm { ops, vars: HashMap::new(), steps: 0 };
    vm.run(0, ops.len());
    (vm.get(&Arg::Reg(0)), vm.steps)
}

fn value_of(expr: &str) -> i64 {
    run_fn(&format!("fn f() {{\n  return {expr}\n}}\n"), "f").0
}

// ---- each form ----------------------------------------------------------------------------------

#[test]
fn count_counts_in_thousandths() {
    assert_eq!(value_of("count i in 0..10 where i > 6"), 3000, "7, 8, 9: three, held as 3000 like every number");
    assert_eq!(value_of("count i in 0..4"), 4000, "no `where`: every turn counts");
}

#[test]
fn any_and_all_are_true_or_false() {
    assert_eq!(value_of("any i in 0..10 where i == 7"), 1000);
    assert_eq!(value_of("any i in 0..10 where i == 70"), 0);
    assert_eq!(value_of("all i in 0..10 where i < 10"), 1000);
    assert_eq!(value_of("all i in 0..10 where i < 9"), 0);
}

#[test]
fn sum_keeps_the_numbers_scale() {
    assert_eq!(value_of("sum i for i in 0..5"), 10_000, "0+1+2+3+4 = 10");
    assert_eq!(value_of("sum i * 0.5 for i in 0..5 where i > 2"), 3_500, "(3+4)/2 = 3.5, a fraction stays exact");
}

#[test]
fn min_and_max_take_the_first_value_whatever_it_is() {
    assert_eq!(value_of("min 10 - i for i in 0..5"), 6_000, "10-4");
    assert_eq!(value_of("max 10 - i for i in 0..5"), 10_000);
    assert_eq!(value_of("max i - 20 for i in 0..5"), -16_000, "all negative: 0 is not the starting best");
    assert_eq!(value_of("min i + 3 for i in 0..5 where i > 1"), 5_000);
}

#[test]
fn an_empty_set_gives_zero_and_all_of_nothing_holds() {
    for (expr, want) in [
        ("count i in 0..0", 0),
        ("sum i for i in 5..5", 0),
        ("min i for i in 3..1", 0),
        ("max i for i in 0..10 where i > 50", 0),
        ("any i in 0..0", 0),
        ("all i in 0..0 where i > 50", 1000),
    ] {
        assert_eq!(value_of(expr), want, "{expr}");
    }
}

// ---- where it can stand -------------------------------------------------------------------------

#[test]
fn in_a_condition_a_let_and_a_comparison() {
    let src = "fn f() {\n  let n = count i in 0..10 where i > 4\n  let r = 0\n  if any i in 0..n where i == 3 {\n    r += 1\n  }\n  if (sum i for i in 0..3) == 3 and n > 4 {\n    r += 10\n  }\n  if not all i in 0..3 where i > 0 {\n    r += 100\n  }\n  return r\n}\n";
    assert_eq!(run_fn(src, "f").0, 111_000);
}

#[test]
fn in_a_text_hole_the_count_is_shown_in_whole_units() {
    let lowered = lower_ok(&[(
        "agg",
        "fn f() {\n  display.message(\"{count a in agent where a.is_alive} alive\")\n}\n",
    )]);
    let ops = script(&lowered, "f");
    let pos = |name: &str| ops.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}: {ops:?}"));
    assert!(pos("try_for_agents") < pos("agent_is_alive") && pos("agent_is_alive") < pos("display_message"), "{ops:?}");
    let text = ops
        .iter()
        .find_map(|o| match o.args.as_slice() {
            [.., Arg::Text(text)] if text.contains(" alive") => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the shown text: {ops:?}"));
    assert!(text.contains("{reg") && text.ends_with(" alive"), "{text}");
    // the hole's register gets the count divided back to whole agents
    assert!(ops.iter().any(|o| o.name == "val_div" || o.name == "store_div"), "{ops:?}");
}

#[test]
fn over_every_agent_the_variable_has_the_kinds_words() {
    let lowered = lower_ok(&[(
        "agg",
        "fn f() {\n  return sum a.hit_points for a in agent where a.is_alive\n}\n",
    )]);
    let ops = script(&lowered, "f");
    let looped = ops.iter().find(|o| o.name == "try_for_agents").expect("the kit's agent loop");
    let alive = ops.iter().find(|o| o.name == "agent_is_alive").expect("the filter");
    assert_eq!(alive.args, looped.args, "the filter tests the loop's own agent");
    let hp = ops.iter().find(|o| o.name == "store_agent_hit_points").expect("the value");
    assert_eq!(hp.args[1], looped.args[0], "the agent id goes in as it is");
}

#[test]
fn nested_where_and_the_same_name_inside_a_for() {
    // how many i in 0..5 have some j below them with j == 2: i = 3, 4
    assert_eq!(value_of("count i in 0..5 where any j in 0..i where j == 2"), 2000);
    // an aggregate over `i` inside `for i`: each has its own variable
    let src = "fn f() {\n  let t = 0\n  for i in 0..3 {\n    t += count i in 0..10 where i > 7\n    t += i\n  }\n  return t\n}\n";
    assert_eq!(run_fn(src, "f").0, 9_000, "3 × 2 + (0+1+2)");
}

#[test]
fn any_stops_working_once_it_has_found_one() {
    // every turn after the first match fails its first test, before the value is multiplied out again
    let (found, early) = run_fn("fn f() {\n  return any i in 0..100 where i * 2 == 4\n}\n", "f");
    let (_, late) = run_fn("fn f() {\n  return any i in 0..100 where i * 2 == 400\n}\n", "f");
    assert_eq!(found, 1000);
    assert!(early < late, "found early: {early} steps, never found: {late}");
}

// ---- names and errors ---------------------------------------------------------------------------

#[test]
fn the_words_stay_names_where_no_aggregate_can_start() {
    let src = "var max = 3\nfn f() {\n  let count = 0\n  count += max\n  let all = count * 2\n  if count > 2 and all == 6 {\n    count += 1\n  }\n  return \"{all} {count}\"\n}\n";
    lower_ok(&[("agg", src)]);
}

#[test]
fn a_name_minus_a_number_is_not_an_aggregate() {
    // `sum - 1` with a variable called `sum` is subtraction; `sum -i for …` still folds
    let src = "fn f() {\n  let sum = 5\n  return sum - 1\n}\n";
    assert_eq!(run_fn(src, "f").0, 4000);
    assert_eq!(value_of("sum -i for i in 0..3"), -3000);
}

fn parse_error(src: &str) -> String {
    let errors = parse("agg", "features/agg.uw", src).expect_err("a parse error");
    errors.into_iter().map(|e| e.message).collect::<Vec<_>>().join(" | ")
}

#[test]
fn a_missing_for_or_in_says_how_to_write_it() {
    let msg = parse_error("fn f() {\n  return sum a.hp in agent\n}\n");
    assert!(msg.contains("expected 'for' after the value of `sum`") && msg.contains("for a in agent"), "{msg}");
    let msg = parse_error("fn f() {\n  return count a of agent\n}\n");
    assert!(msg.contains("expected 'in' after `count … a`") && msg.contains("count a in agent"), "{msg}");
}

#[test]
fn summing_objects_or_texts_is_refused() {
    let msg = lower_err(&[("agg", "fn f() {\n  return sum a for a in agent\n}\n")]);
    assert!(msg.contains("`sum` folds numbers") && msg.contains("agent"), "{msg}");
    let msg = lower_err(&[("agg", "fn f() {\n  return max \"x\" for i in 0..3\n}\n")]);
    assert!(msg.contains("not a number"), "{msg}");
}
