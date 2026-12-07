//! ROADMAP D3k: flows with `wait` inside `if`/`for`/`while` and with `return`, run here operation by operation.
//! The little machine below knows only the operations these programs lower to (an unknown one is a panic), with the
//! engine's rules: a failed condition leaves its `try` block (to `else_try` if there is one), `try_for_range` reads
//! its upper bound again every turn.

use std::collections::BTreeMap;

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

type Locals = BTreeMap<String, i64>;

struct Machine {
    scripts: BTreeMap<String, Vec<Op>>,
    globals: BTreeMap<String, i64>,
    slots: BTreeMap<(String, i64), i64>,
    regs: BTreeMap<i64, i64>,
    hours: i64,
    ops: usize,
}

impl Machine {
    fn new(source: &str) -> Machine {
        let lowered: Lowered = lower_ok(&[("m", source)]);
        let mut machine = Machine {
            scripts: lowered.scripts.iter().cloned().collect(),
            globals: BTreeMap::new(),
            slots: BTreeMap::new(),
            regs: BTreeMap::new(),
            hours: 0,
            ops: 0,
        };
        for (_, ops) in lowered.script_appends.iter().filter(|(script, _)| script == "game_start") {
            machine.block(ops, &mut Locals::new(), &[]);
        }
        machine
    }

    fn get(&self, arg: &Arg, locals: &Locals) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            Arg::Local(name) => *locals.get(name).unwrap_or_else(|| panic!("{name} is read before it is written")),
            Arg::Global(name) => self.globals.get(name).copied().unwrap_or(0),
            Arg::Reg(n) => self.regs.get(&(*n as i64)).copied().unwrap_or(0),
            other => panic!("no value: {other:?}"),
        }
    }

    fn set(&mut self, arg: &Arg, value: i64, locals: &mut Locals) {
        match arg {
            Arg::Local(name) => locals.insert(name.clone(), value),
            Arg::Global(name) => self.globals.insert(name.clone(), value),
            Arg::Reg(n) => self.regs.insert(*n as i64, value),
            other => panic!("no place: {other:?}"),
        };
    }

    /// The index after the block that starts at `from`: its `else_try` (if `stop_at_else`) or its `try_end`.
    fn skip(ops: &[Op], from: usize, stop_at_else: bool) -> usize {
        let mut depth = 0;
        for (index, op) in ops.iter().enumerate().skip(from) {
            match op.name.as_str() {
                "try_begin" | "try_for_range" => depth += 1,
                "else_try" if depth == 0 && stop_at_else => return index,
                "try_end" if depth == 0 => return index,
                "try_end" => depth -= 1,
                _ => {}
            }
        }
        panic!("a try without its end");
    }

    /// Runs a block to its end; false when a condition of its own level failed.
    fn block(&mut self, ops: &[Op], locals: &mut Locals, params: &[i64]) -> bool {
        let mut at = 0;
        while at < ops.len() {
            let op = &ops[at];
            self.ops += 1;
            assert!(self.ops < 2_000_000, "the program does not stop");
            assert!(!op.this_or_next, "not known here: {op:?}");
            match op.name.as_str() {
                "try_begin" => {
                    let mut from = at + 1;
                    loop {
                        let end = Self::skip(ops, from, true);
                        let done = self.block(&ops[from..end], locals, params);
                        if done || ops[end].name == "try_end" {
                            at = Self::skip(ops, from, false);
                            break;
                        }
                        from = end + 1;
                    }
                }
                "try_for_range" => {
                    let end = Self::skip(ops, at + 1, false);
                    let mut turn = self.get(&op.args[1], locals);
                    while turn < self.get(&op.args[2], locals) {
                        self.set(&op.args[0], turn, locals);
                        self.block(&ops[at + 1..end], locals, params);
                        turn += 1;
                    }
                    at = end;
                }
                "call_script" => {
                    let Arg::Name(name) = &op.args[0] else { panic!("{op:?}") };
                    let args: Vec<i64> = op.args[1..].iter().map(|arg| self.get(arg, locals)).collect();
                    self.call(name.trim_start_matches("script_"), &args);
                }
                "store_script_param" => {
                    let value = params[self.get(&op.args[1], locals) as usize - 1];
                    self.set(&op.args[0], value, locals);
                }
                "store_current_hours" => self.set(&op.args[0], self.hours, locals),
                "troop_get_slot" | "troop_set_slot" | "party_get_slot" | "party_set_slot" => {
                    let set = op.name.ends_with("_set_slot");
                    let (holder, slot, value) =
                        if set { (&op.args[0], &op.args[1], &op.args[2]) } else { (&op.args[1], &op.args[2], &op.args[0]) };
                    let key = (format!("{holder:?}"), self.get(slot, locals));
                    if set {
                        let value = self.get(value, locals);
                        self.slots.insert(key, value);
                    } else {
                        let held = self.slots.get(&key).copied().unwrap_or(0);
                        self.set(value, held, locals);
                    }
                }
                name @ ("assign" | "val_add" | "val_sub" | "val_mul" | "val_div") => {
                    let value = self.get(&op.args[1], locals);
                    let value = match name {
                        "assign" => value,
                        "val_add" => self.get(&op.args[0], locals) + value,
                        "val_sub" => self.get(&op.args[0], locals) - value,
                        "val_mul" => self.get(&op.args[0], locals) * value,
                        _ => self.get(&op.args[0], locals) / value,
                    };
                    self.set(&op.args[0], value, locals);
                }
                name @ ("store_add" | "store_sub" | "store_mul" | "store_div") => {
                    let (a, b) = (self.get(&op.args[1], locals), self.get(&op.args[2], locals));
                    let value = match name {
                        "store_add" => a + b,
                        "store_sub" => a - b,
                        "store_mul" => a * b,
                        _ => a / b,
                    };
                    self.set(&op.args[0], value, locals);
                }
                name @ ("eq" | "neq" | "lt" | "le" | "gt" | "ge" | "is_between") => {
                    let (a, b) = (self.get(&op.args[0], locals), self.get(&op.args[1], locals));
                    let holds = match name {
                        "eq" => a == b,
                        "neq" => a != b,
                        "lt" => a < b,
                        "le" => a <= b,
                        "gt" => a > b,
                        "ge" => a >= b,
                        _ => a >= b && a < self.get(&op.args[2], locals),
                    };
                    if holds == op.neg {
                        return false;
                    }
                }
                other => panic!("the machine does not know `{other}`: {op:?}"),
            }
            at += 1;
        }
        true
    }

    fn call(&mut self, script: &str, args: &[i64]) {
        let ops = self.scripts.get(script).unwrap_or_else(|| panic!("no script {script}")).clone();
        self.block(&ops, &mut Locals::new(), args);
    }

    /// Calls the mod's `go()`.
    fn go(&mut self) {
        self.call("uw_m_go", &[]);
    }

    /// One frame, `ms` later.
    fn frame(&mut self, ms: i64) {
        *self.globals.entry("$uw_clock_ms".into()).or_insert(0) += ms;
        self.call("uw_flow_step", &[]);
    }

    /// The whole number in the mod's variable `name`.
    fn var(&self, name: &str) -> i64 {
        self.globals.get(&format!("$uw_m_{name}")).copied().unwrap_or(0) / 1000
    }

    fn running(&self) -> bool {
        self.globals.get("$uw_m_f__state").copied().unwrap_or(0) != 0
    }

    /// `seen` after each of `frames` frames, one second apart.
    fn seen(&mut self, frames: usize) -> Vec<i64> {
        (0..frames)
            .map(|_| {
                self.frame(1000);
                self.var("seen")
            })
            .collect()
    }
}

/// `note(n)` writes the digit `n` at the end of `seen`.
const NOTE: &str = "var seen = 0\nfn note(n: number) {\n  seen = seen * 10 + n\n}\nfn go() {\n  start f()\n}\n";

fn machine(flow: &str) -> Machine {
    let mut machine = Machine::new(&format!("{NOTE}{flow}"));
    machine.go();
    machine
}

#[test]
fn a_for_waits_in_every_turn() {
    let mut m = machine("fn f() {\n  for i in 1..4 {\n    note(i)\n    wait 1 second\n  }\n  note(9)\n}\n");
    assert_eq!(m.var("seen"), 1, "the first turn runs at the start");
    m.frame(500);
    assert_eq!(m.var("seen"), 1, "the wait is not over");
    m.frame(500);
    assert_eq!(m.var("seen"), 12, "the next turn starts in the frame the wait ends in");
    assert_eq!(m.seen(3), [123, 1239, 1239]);
    assert!(!m.running());
}

#[test]
fn paths_of_an_if_meet_again() {
    let flow = "var c = 0\nfn f() {\n  let kept = 7\n  if c == 1 {\n    note(1)\n    wait 1 second\n    note(2)\n  } else {\n    note(3)\n  }\n  note(kept)\n  wait 1 second\n  note(8)\n}\n";
    let mut m = Machine::new(&format!("{NOTE}{flow}"));
    m.go();
    assert_eq!(m.var("seen"), 37, "the path without a wait runs on at once");
    assert_eq!(m.seen(2), [378, 378]);
    assert!(!m.running());
    m.globals.insert("$uw_m_c".into(), 1000);
    m.globals.insert("$uw_m_seen".into(), 0);
    m.go();
    assert_eq!(m.var("seen"), 1);
    assert_eq!(m.seen(2), [127, 1278]);
}

#[test]
fn a_while_reads_its_condition_every_turn() {
    let mut m = machine("var left = 3\nfn f() {\n  while left > 0 {\n    note(left)\n    left -= 1\n    wait 1 second\n  }\n  note(9)\n}\n");
    assert_eq!(m.var("seen"), 3);
    assert_eq!(m.seen(3), [32, 321, 3219]);
}

#[test]
fn while_max_stops_after_that_many_turns() {
    let mut m = machine("fn f() {\n  while seen >= 0 max 2 {\n    note(1)\n    wait 1 second\n  }\n  note(9)\n}\n");
    assert_eq!(m.seen(3), [11, 119, 119]);
}

#[test]
fn break_and_continue_leave_the_waiting_loop() {
    let flow = "fn f() {\n  for i in 1..9 {\n    if i == 2 {\n      continue\n    }\n    if i == 5 {\n      break\n    }\n    note(i)\n    wait 1 second\n  }\n  note(9)\n}\n";
    let mut m = machine(flow);
    assert_eq!(m.var("seen"), 1);
    assert_eq!(m.seen(4), [13, 134, 1349, 1349]);
    assert!(!m.running());
}

#[test]
fn a_jump_after_the_wait_works_too() {
    let flow = "fn f() {\n  for i in 1..9 where i != 3 {\n    wait 1 second\n    if i == 2 {\n      continue\n    } else if i == 5 {\n      break\n    }\n    note(i)\n  }\n  note(9)\n}\n";
    let mut m = machine(flow);
    assert_eq!(m.seen(5), [1, 1, 14, 149, 149]);
}

#[test]
fn loops_nest() {
    let flow = "fn f() {\n  for i in 1..3 {\n    for j in 1..3 {\n      note(i)\n      note(j)\n      wait 1 second\n    }\n    note(0)\n  }\n  note(9)\n}\n";
    let mut m = machine(flow);
    assert_eq!(m.var("seen"), 11);
    assert_eq!(m.seen(4), [1112, 1112021, 111202122, 11120212209]);
}

#[test]
fn return_ends_the_flow_from_anywhere() {
    // before the first wait, behind one, and out of a loop that waits
    let mut m = machine("fn f() {\n  if seen == 0 {\n    return\n  }\n  wait 1 second\n  note(1)\n}\n");
    assert!(!m.running());
    assert_eq!(m.seen(2), [0, 0]);
    let mut m = machine("fn f() {\n  for i in 1..9 {\n    note(i)\n    if i == 3 {\n      return\n    }\n    wait 1 second\n  }\n  note(9)\n}\n");
    assert_eq!(m.seen(4), [12, 123, 123, 123]);
    assert!(!m.running());
    m.go();
    assert!(m.running(), "a flow that returned can start again");
}

#[test]
fn return_inside_a_plain_loop_leaves_every_loop() {
    let flow = "fn f() {\n  wait 1 second\n  for i in 1..4 {\n    for j in 1..4 {\n      note(j)\n      if j == 2 {\n        return\n      }\n    }\n    note(8)\n  }\n  note(9)\n}\n";
    let mut m = machine(flow);
    assert_eq!(m.seen(2), [12, 12]);
    assert!(!m.running());
}

#[test]
fn a_guard_does_not_make_a_text_cross_a_wait() {
    // only one path comes out of the `if`: it runs on, the text stays in its register
    lower_ok(&[("a", "var n = 0\nfn f() {\n  let line = \"Hello\"\n  if n == 1 {\n    return\n  }\n  display.message(line)\n  wait 1 second\n}\n")]);
    // made again in every turn: never crosses
    lower_ok(&[("a", "fn f() {\n  for i in 0..3 {\n    let line = \"Hello {i}\"\n    display.message(line)\n    wait 1 second\n  }\n}\n")]);
    let message = lower_err(&[("a", "fn f() {\n  let line = \"Hello\"\n  for i in 0..3 {\n    display.message(line)\n    wait 1 second\n  }\n}\n")]);
    assert!(message.contains("`line` is text and is read in or after this block, which waits"), "{message}");
}

#[test]
fn a_tuple_does_not_cross_a_wait() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  let t = pair()\n  wait 1 second\n  n = t.1\n}\nfn pair() -> (number, number) {\n  return (1, 2)\n}\n")]);
    assert!(message.contains("`t` is a tuple and lives past this `wait`"), "{message}");
}

#[test]
fn a_name_of_a_closed_block_stays_closed_after_a_wait() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  if n == 0 {\n    let inner = 5\n    wait 1 second\n    n = inner\n  }\n  n = inner\n}\n")]);
    assert!(message.contains("inner"), "{message}");
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  if n == 0 {\n    let inner = 5\n    wait 1 second\n    n = inner\n  } else {\n    return\n  }\n  n = inner\n}\n")]);
    assert!(message.contains("inner"), "{message}");
}

#[test]
fn a_list_is_walked_by_index() {
    let source = "var seen = 0\nvar row: list[3] of number\nfn go() {\n  row[0] = 4\n  row[1] = 5\n  row[2] = 6\n  start f()\n}\nfn f() {\n  for x in row {\n    seen = seen * 10 + x\n    wait 1 second\n  }\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 4);
    assert_eq!(m.seen(3), [45, 456, 456]);
    assert!(!m.running());
}

#[test]
fn engine_objects_are_not_walked_across_a_wait() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  for a in agent {\n    n += 1\n    wait 1 second\n  }\n}\n")]);
    assert!(message.contains("goes over a range (`0..5`) or a list"), "{message}");
}

#[test]
fn cancel_inside_its_own_steps_stops_the_flow() {
    let flow = "fn f() {\n  for i in 1..9 {\n    note(i)\n    if i == 2 {\n      f.cancel_all()\n    }\n    wait 1 second\n  }\n}\n";
    let mut m = machine(flow);
    assert_eq!(m.seen(3), [12, 12, 12]);
    assert!(!m.running());
}

#[test]
fn a_loop_that_rarely_waits_goes_on_in_the_next_frame() {
    // 250 turns without a wait: no turn is lost, and no frame runs them all
    let mut m = machine("var turns = 0\nfn f() {\n  for i in 0..250 {\n    turns += 1\n    if seen == 5 {\n      wait 1 second\n    }\n  }\n  note(9)\n}\n");
    assert!(m.var("turns") < 250 && m.running());
    assert_eq!(m.seen(3).last(), Some(&9));
    assert_eq!(m.var("turns"), 250);
    assert!(!m.running());
}

#[test]
fn bounds_are_read_once_and_whole() {
    let mut m = machine("var top = 3.5\nfn f() {\n  for i in 1..top {\n    note(i)\n    top = 9\n    wait 1 second\n  }\n}\n");
    assert_eq!(m.seen(4), [12, 12, 12, 12], "like `for i in 1..3.5` without a wait: 1, 2");
}

#[test]
fn days_in_a_loop_use_the_game_clock() {
    let mut m = machine("fn f() {\n  for i in 1..4 {\n    wait 2 days\n    note(i)\n  }\n}\n");
    for (hours, seen) in [(47, 0), (48, 1), (95, 1), (96, 12), (200, 123)] {
        m.hours = hours;
        m.frame(0);
        assert_eq!(m.var("seen"), seen, "at hour {hours}");
    }
}

#[test]
fn a_bool_and_a_parameter_live_through_the_loop() {
    let source = "var seen = 0\nfn go() {\n  start f(4)\n}\nfn f(add: number) {\n  let first = true\n  for i in 0..3 {\n    if first {\n      seen = 1\n    } else {\n      seen += add\n    }\n    first = false\n    wait 1 second\n  }\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 1);
    assert_eq!(m.seen(3), [5, 9, 9]);
}

#[test]
fn list_of_number_is_the_plain_list() {
    let program = |of: &str| {
        format!("class Box max 2 {{\n  row: list[2]{of}\n}}\nvar l: list[3]{of}\nvar n = 0\nfn first(x: list{of}) -> number {{\n  return x[0]\n}}\nfn g() {{\n  l[1] = 2\n  n = first(l)\n}}\n")
    };
    let (plain, written) = (lower_ok(&[("a", &program(""))]), lower_ok(&[("a", &program(" of number"))]));
    assert_eq!(plain.scripts, written.scripts);
}

#[test]
fn a_flow_gives_no_value_and_its_jumps_end_their_block() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  wait 1 second\n  for i in 0..3 {\n    if i == n {\n      return 5\n    }\n  }\n}\n")]);
    assert!(message.contains("a flow cannot give a value yet"), "{message}");
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  wait 1 second\n  return\n  n = 1\n}\n")]);
    assert!(message.contains("`return` must end its block"), "{message}");
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  for i in 0..3 {\n    wait 1 second\n    break\n    n = 1\n  }\n}\n")]);
    assert!(message.contains("`break` must end its block"), "{message}");
}

#[test]
fn a_shadowing_name_keeps_its_own_value() {
    // the inner `n` is kept over the wait, the outer one is read after the block
    let mut m = machine("fn f() {\n  let n = 1\n  if seen == 0 {\n    let n = n + 1\n    wait 1 second\n    note(n)\n    let n = n + 1\n    wait 1 second\n    note(n)\n  }\n  note(n)\n}\n");
    assert_eq!(m.seen(2), [2, 231]);
    // a parameter, a loop variable and a `let` of the loop's own name
    let source = "var seen = 0\nfn go() {\n  start f(7)\n}\nfn f(i: number) {\n  for i in 1..3 {\n    wait 1 second\n    seen = seen * 10 + i\n    let i = 5\n    wait 1 second\n    seen = seen * 10 + i\n  }\n  seen = seen * 10 + i\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(4), [1, 15, 152, 15257]);
}

#[test]
fn shadowing_in_tuples_folds_and_plain_loops() {
    let pair = "fn pair() -> (number, number) {\n  return (4, 5)\n}\n";
    let flow = "fn f() {\n  let a = 1\n  let b = 2\n  if seen == 0 {\n    let (a, b) = pair()\n    wait 1 second\n    note(a)\n    note(b)\n  }\n  note(a)\n  note(b)\n}\n";
    let mut m = machine(&format!("{pair}{flow}"));
    assert_eq!(m.seen(1), [4512]);
    // a fold's variable and a loop that does not wait
    let mut m = machine("fn f() {\n  let n = 1\n  wait 1 second\n  note(sum n for n in 1..4)\n  for n in 7..9 {\n    note(n)\n  }\n  note(n)\n}\n");
    assert_eq!(m.seen(1), [6781]);
}

#[test]
fn a_shadowing_name_is_shown_as_written() {
    let message = lower_err(&[("a", "var c = 0\nfn f() {\n  let n = 1\n  if c == 0 {\n    let n = \"Hello {n}\"\n    wait 1 second\n    display.message(n)\n  }\n  c = n\n}\n")]);
    assert!(message.contains("`n` is text and lives past this `wait`"), "{message}");
}

#[test]
fn a_name_that_shadows_nothing_keeps_its_global() {
    let m = Machine::new("var c = 0\nfn f(n: number) {\n  let m = n\n  wait 1 second\n  let n = 2\n  wait 1 second\n  if c == 0 {\n    let k = m + n\n    wait 1 second\n    c = k\n  }\n}\n");
    let written = format!("{:?}", m.scripts);
    assert!(["l_n", "l_m", "l_k"].iter().all(|kept| written.contains(&format!("$uw_m_f__{kept}\""))), "{written}");
    assert!(!written.contains("shadow"), "{written}");
}
