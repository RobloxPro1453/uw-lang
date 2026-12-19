//! ROADMAP D3k: flows with `wait` inside `if`/`for`/`while` and with `return`, run here operation by operation.
//! The little machine below knows only the operations these programs lower to (an unknown one is a panic), with the
//! engine's rules: a failed condition leaves its `try` block (to `else_try` if there is one), `try_for_range` reads
//! its upper bound again every turn.

use std::collections::{BTreeMap, BTreeSet};

use uw_core::{Arg, Lowered, Op, TriggerWhen};

mod common;
use common::{lower_err, lower_ok, try_lower};

type Locals = BTreeMap<String, i64>;

struct Machine {
    scripts: BTreeMap<String, Vec<Op>>,
    globals: BTreeMap<String, i64>,
    /// By kind of holder, holder and slot.
    slots: BTreeMap<(bool, i64, i64), i64>,
    regs: BTreeMap<i64, i64>,
    /// The current mission trigger's parameters (`store_trigger_param_N`), set by the test firing an event.
    trigger_params: Vec<i64>,
    hours: i64,
    /// `store_time_of_day`, where it does not fit `hours` (the start of a new game).
    of_day: Option<i64>,
    /// The kit key/control constants (`key_q`, `gk_kick`) held down right now, as the test sets
    /// them between dispatcher frames (`key_is_down` reads this, `key_clicked` this minus the
    /// previous frame's set, as the engine's own edge does).
    keys_down: BTreeSet<String>,
    keys_down_last: BTreeSet<String>,
    /// `store_mission_timer_c_msec`: the mission clock the dispatcher header reads.
    mission_timer: i64,
    ops: usize,
}

impl Machine {
    fn new(source: &str) -> Machine {
        Machine::of(&[("m", source)])
    }

    fn of(files: &[(&str, &str)]) -> Machine {
        let lowered: Lowered = lower_ok(files);
        let mut machine = Machine {
            scripts: lowered.scripts.iter().cloned().collect(),
            globals: BTreeMap::new(),
            slots: BTreeMap::new(),
            regs: BTreeMap::new(),
            trigger_params: Vec::new(),
            hours: 0,
            of_day: None,
            keys_down: BTreeSet::new(),
            keys_down_last: BTreeSet::new(),
            mission_timer: 0,
            ops: 0,
        };
        // These programs start their flows from a mission context (`go()` as a mission listener
        // would): the dispatcher's `$uw_in_mission = 1` is already written, so a mission-bound
        // flow's synchronous first steps run inside its `start` call, as they always did.
        machine.globals.insert("$uw_in_mission".into(), 1);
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
            // a record's name is its number
            Arg::Name(name) if name == "trp_player" => 0,
            Arg::Name(name) if name == "trp_uwstore" => 1,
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
                "store_trigger_param_1" | "store_trigger_param_2" | "store_trigger_param_3" => {
                    let n: usize = op.name.rsplit('_').next().unwrap().parse().unwrap();
                    let value = self.trigger_params[n - 1];
                    self.set(&op.args[0], value, locals);
                }
                "store_current_hours" => self.set(&op.args[0], self.hours, locals),
                "store_mission_timer_c_msec" => self.set(&op.args[0], self.mission_timer, locals),
                "val_clamp" => {
                    // in place: `val_clamp <dest>, <lo>, <hi-exclusive>` clamps dest itself
                    let value = self.get(&op.args[0], locals);
                    let lo = self.get(&op.args[1], locals);
                    let hi = self.get(&op.args[2], locals);
                    let value = if hi > lo { value.clamp(lo, hi - 1) } else { lo };
                    self.set(&op.args[0], value, locals);
                }
                name @ ("key_is_down" | "game_key_is_down" | "key_clicked" | "game_key_clicked") => {
                    let Arg::Name(key) = &op.args[0] else { panic!("{op:?}") };
                    let holds = if name.contains("clicked") {
                        self.keys_down.contains(key) && !self.keys_down_last.contains(key)
                    } else {
                        self.keys_down.contains(key)
                    };
                    if holds == op.neg {
                        return false;
                    }
                }
                "store_time_of_day" => self.set(&op.args[0], self.of_day.unwrap_or(self.hours % 24), locals),
                "troop_get_slot" | "troop_set_slot" | "party_get_slot" | "party_set_slot" => {
                    let set = op.name.ends_with("_set_slot");
                    let (holder, slot, value) =
                        if set { (&op.args[0], &op.args[1], &op.args[2]) } else { (&op.args[1], &op.args[2], &op.args[0]) };
                    let key = (op.name.starts_with("troop"), self.get(holder, locals), self.get(slot, locals));
                    if set {
                        let value = self.get(value, locals);
                        self.slots.insert(key, value);
                    } else {
                        let held = self.slots.get(&key).copied().unwrap_or(0);
                        self.set(value, held, locals);
                    }
                }
                name @ ("assign" | "val_add" | "val_sub" | "val_mul" | "val_div" | "val_mod" | "val_max") => {
                    let value = self.get(&op.args[1], locals);
                    let value = match name {
                        "assign" => value,
                        "val_add" => self.get(&op.args[0], locals) + value,
                        "val_sub" => self.get(&op.args[0], locals) - value,
                        "val_mul" => self.get(&op.args[0], locals) * value,
                        "val_mod" => self.get(&op.args[0], locals) % value,
                        "val_max" => self.get(&op.args[0], locals).max(value),
                        _ => self.get(&op.args[0], locals) / value,
                    };
                    self.set(&op.args[0], value, locals);
                }
                name @ ("store_add" | "store_sub" | "store_mul" | "store_div" | "store_mod") => {
                    let (a, b) = (self.get(&op.args[1], locals), self.get(&op.args[2], locals));
                    let value = match name {
                        "store_add" => a + b,
                        "store_sub" => a - b,
                        "store_mul" => a * b,
                        "store_mod" => a % b,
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

    /// One frame, `ms` later. This is a mission frame (the mission clock moves, and D3k-c's
    /// `$uw_in_mission` reads 1 as the mission dispatcher writes it), so mission-bound flows step.
    fn frame(&mut self, ms: i64) {
        *self.globals.entry("$uw_clock_ms".into()).or_insert(0) += ms;
        self.globals.insert("$uw_in_mission".into(), 1);
        self.call("uw_flow_step", &[]);
    }

    /// One map frame: the interval-0 simple trigger's script (`uw_flow_map` when mission-bound
    /// flows exist — it cancels them if the flag still reads 1 from the last mission frame —
    /// else `uw_flow_step` itself).
    fn map_frame(&mut self) {
        if self.scripts.contains_key("uw_flow_map") {
            self.call("uw_flow_map", &[]);
        } else {
            self.call("uw_flow_step", &[]);
        }
    }

    /// One mission-dispatcher frame (`uw_mission_frame`): the header measures the frame, the
    /// key polls and `on key.*` blocks run, then the flow steps are called -- so a key edge
    /// detected this frame resumes a waiting flow this frame. The held-key set is the test's
    /// (`press`/`release`); it becomes the previous frame's set when the frame is done.
    fn key_frame(&mut self, ms: i64) {
        self.mission_timer += ms;
        self.call("uw_mission_frame", &[]);
        self.keys_down_last = self.keys_down.clone();
    }

    fn press(&mut self, key: &str) {
        self.keys_down.insert(key.to_owned());
    }

    fn release(&mut self, key: &str) {
        self.keys_down.remove(key);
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
    assert!(message.contains("`line` holds text across a `wait`, which v1 does not allow"), "{message}");
}

#[test]
fn a_tuple_does_not_cross_a_wait() {
    let message = lower_err(&[("a", "var n = 0\nfn f() {\n  let t = pair()\n  wait 1 second\n  n = t.1\n}\nfn pair() -> (number, number) {\n  return (1, 2)\n}\n")]);
    assert!(message.contains("`t` holds a tuple across a `wait`"), "{message}");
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
fn engine_objects_are_walked_across_a_wait_by_rewalking() {
    // SAL-A12 replaced the old refusal: the flow counts the engine walk once and re-walks it
    // each turn (no snapshot), so the loop variable is rebound per turn after the wait.
    let lowered = lower_ok(&[("a", "var n = 0\nfn f() {\n  for a in agent {\n    n += 1\n    wait 1 second\n  }\n}\n")]);
    let walked = lowered
        .scripts
        .iter()
        .chain(lowered.script_appends.iter())
        .any(|(_, ops)| ops.iter().any(|op| op.name == "try_for_agents"));
    assert!(walked, "the flow's turns re-walk the engine loop (try_for_agents)");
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
fn a_day_is_a_whole_day_at_the_start_of_a_new_game() {
    // the engine's counter says 0 at 6 in the morning; on the map it is 6, 7, …
    let mut m = Machine::new(&format!("{NOTE}fn f() {{
  wait 1 day
  note(1)
}}
"));
    m.of_day = Some(6);
    m.go();
    m.of_day = None;
    for (hours, seen) in [(7, 0), (24, 0), (29, 0), (30, 1)] {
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
fn the_jumps_of_a_flow_end_their_block() {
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
    assert!(message.contains("`n` holds text across a `wait`"), "{message}");
}

#[test]
fn a_name_that_shadows_nothing_keeps_its_global() {
    let m = Machine::new("var c = 0\nfn f(n: number) {\n  let m = n\n  wait 1 second\n  let n = 2\n  wait 1 second\n  if c == 0 {\n    let k = m + n\n    wait 1 second\n    c = k\n  }\n}\n");
    let written = format!("{:?}", m.scripts);
    assert!(["l_n", "l_m", "l_k"].iter().all(|kept| written.contains(&format!("$uw_m_f__{kept}\""))), "{written}");
    assert!(!written.contains("shadow"), "{written}");
}

#[test]
fn a_flow_waits_for_another_one_to_end() {
    let mut m = machine("fn g(n: number) {\n  note(n)\n  wait 1 second\n  note(n + 1)\n}\nfn f() {\n  wait g(1)\n  note(5)\n  wait 1 second\n  note(6)\n}\n");
    assert_eq!(m.var("seen"), 1);
    assert_eq!(m.seen(3), [125, 1256, 1256]);
    assert!(!m.running());
}

#[test]
fn waited_twice_with_the_same_names_on_both_sides() {
    let g = "fn g(n: number, by: number = 1) {\n  let k = n + by\n  for i in 0..2 {\n    wait 1 second\n    note(k + i)\n  }\n}\n";
    let mut m = machine(&format!("{g}fn f() {{\n  let k = 9\n  let i = 8\n  let n = 1\n  wait g(n)\n  wait g(by = 3, n = n + 1)\n  note(k)\n  note(i)\n  note(n)\n}}\n"));
    // 1+1, then 2+3
    assert_eq!(m.seen(5), [2, 23, 235, 2356981, 2356981]);
    assert!(!m.running());
}

#[test]
fn waited_in_a_loop_and_three_deep() {
    let deep = "fn h(x: number) {\n  wait 1 second\n  note(x)\n}\nfn g(x: number) {\n  let y = x + 1\n  wait h(x)\n  wait h(y)\n  x = 0\n}\n";
    let mut m = machine(&format!("{deep}fn f() {{\n  for x in 1..9 {{\n    if x == 3 {{\n      continue\n    }}\n    if x == 5 {{\n      break\n    }}\n    wait g(x)\n    note(x)\n  }}\n  note(0)\n}}\n"));
    // per turn x, x + 1 from `h`, then x: 1 2 1, 2 3 2, (3 skipped), 4 5 4, (5 leaves), 0
    assert_eq!(m.seen(6), [1, 121, 1212, 121232, 1212324, 1212324540]);
    assert!(!m.running());
}

#[test]
fn return_ends_only_the_waited_flow() {
    let g = "fn g(n: number) {\n  if n == 1 {\n    return\n  }\n  for i in 0..9 {\n    wait 1 second\n    note(n)\n    if i == 1 {\n      return\n    }\n  }\n  note(8)\n}\n";
    let mut m = machine(&format!("{g}fn f() {{\n  wait g(1)\n  note(4)\n  wait g(2)\n  note(5)\n}}\n"));
    assert_eq!(m.var("seen"), 4, "a waited flow that ends at once does not stop the caller");
    assert_eq!(m.seen(3), [42, 4225, 4225]);
    assert!(!m.running());
}

#[test]
fn cancelling_the_caller_stops_the_waited_flow() {
    let g = "fn g() {\n  for i in 1..9 {\n    note(i)\n    wait 1 second\n  }\n}\nfn f() {\n  wait g()\n  note(9)\n}\nfn stop() {\n  f.cancel_all()\n}\n";
    let mut m = machine(g);
    assert_eq!(m.seen(2), [12, 123]);
    m.call("uw_m_stop", &[]);
    assert_eq!(m.seen(3), [123, 123, 123]);
    // also from inside the waited flow's own steps
    let mut m = machine("fn g() {\n  wait 1 second\n  f.cancel_all()\n}\nfn f() {\n  wait g()\n  note(9)\n}\n");
    assert_eq!(m.seen(2), [0, 0]);
    assert!(!m.running());
}

#[test]
fn a_waited_flow_needs_no_free_copy() {
    let mut m = machine("fn g(n: number) {\n  wait 1 second\n  note(n)\n  wait 1 second\n  note(n)\n}\nfn f() {\n  start g(1)\n  wait g(2)\n  note(3)\n}\n");
    let seen = m.seen(2);
    assert_eq!(seen.last(), Some(&if seen[0] == 12 { 12123 } else { 21231 }));
}

#[test]
fn a_waited_flow_of_another_file_sees_its_own_names() {
    // both files have `n`, `STEP`, `helper` and a delay; the caller has a local called like a variable of `other`
    let other = "const PAUSE = 2 seconds\nconst STEP = 5\nvar n = 1\nvar row: list[2] of number\nfn helper() -> number {\n  return 3\n}\nfn g(x: number) {\n  row[1] = x\n  for e in row {\n    n += e\n  }\n  wait PAUSE\n  n = n * 10 + helper()\n  wait until n > STEP\n  n += x\n}\n";
    let main = "const PAUSE = 1 second\nconst STEP = 900\nvar seen = 0\nvar n = 50\nfn helper() -> number {\n  return 8\n}\nfn go() {\n  start f()\n}\nfn f() {\n  let row = 4\n  let x = 6\n  wait other.g(2)\n  wait PAUSE\n  seen = row * 100 + x * 10 + helper()\n}\n";
    for files in [[("m", main), ("other", other)], [("other", other), ("m", main)]] {
        let mut m = Machine::of(&files);
        m.go();
        let theirs = |m: &Machine| m.globals["$uw_other_n"] / 1000;
        assert_eq!(theirs(&m), 3);
        m.frame(1000);
        assert_eq!(theirs(&m), 3, "their PAUSE is two seconds");
        m.frame(1000);
        assert_eq!(theirs(&m), 33);
        m.frame(0);
        assert_eq!((theirs(&m), m.var("n"), m.var("seen")), (35, 50, 0));
        m.frame(1000);
        assert_eq!(m.var("seen"), 468);
    }
}

#[test]
fn bools_texts_and_lists_go_into_a_waited_flow() {
    let source = "var seen = 0\nvar row: list[2] of number\nfn go() {\n  row[0] = 4\n  row[1] = 5\n  start f()\n}\nfn g(l: list of number, on: bool, who: troop) {\n  seen = l[0] + l[1]\n  wait 1 second\n  if on {\n    seen += 1\n  }\n}\nfn f() {\n  wait g(row, true, troop.player)\n  wait g(row, false, troop.player)\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 9);
    m.globals.insert("$uw_m_seen".into(), 0);
    assert_eq!(m.seen(2), [9, 9], "true adds 1, then the second call writes 9 again");
    lower_ok(&[("a", "fn g(line: text, n: number) {\n  display.message(line)\n  wait 1 second\n}\nfn f() {\n  wait g(\"Hello\", 2)\n}\n")]);
    let message = lower_err(&[("a", "fn g(n: number) {\n  wait 1 second\n}\nfn f() {\n  wait g(\"Hello\")\n}\n")]);
    assert!(message.contains("takes no text for 'n'"), "{message}");
    let message = lower_err(&[("a", "fn g(n: number) {\n  wait 1 second\n}\nfn f() {\n  wait g()\n}\n")]);
    assert!(message.contains("'g' takes 1 argument(s): 'n' has no value"), "{message}");
}

#[test]
fn an_after_in_a_waited_flow_is_one_timer() {
    // D4k sugar: the `after` value is a hidden flow of its own, registered once
    // for the site however often the waited flow runs.
    let source = "var n = 0\nvar later: flow\nfn g() {\n  later = after 5 seconds {\n    n += 1\n  }\n  wait 1 second\n}\nfn f() {\n  wait g()\n  wait g()\n}\n";
    let lowered = lower_ok(&[("m", source)]);
    assert_eq!(
        lowered
            .scripts
            .iter()
            .filter(|(name, _)| name.contains("__after") && name.ends_with("__step"))
            .count(),
        1,
        "one hidden after-flow (its step script): {:?}",
        lowered.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
}

#[test]
fn what_cannot_be_waited_for() {
    let message = lower_err(&[("a", "fn f() {\n  wait 1 second\n  wait f()\n}\n")]);
    assert!(message.contains("`wait f()` makes a loop of flows: f -> f"), "{message}");
    let errors = try_lower(&[("a", "fn top() {\n  wait f()\n}\nfn f() {\n  wait g()\n}\nfn g() {\n  wait f()\n}\n")]).unwrap_err();
    let shown: Vec<(u32, &str)> = errors.iter().map(|e| (e.line, e.message.lines().next().unwrap())).collect();
    assert_eq!(shown, [(8, "`wait f()` makes a loop of flows: f -> g -> f"), (5, "`wait g()` makes a loop of flows: g -> f -> g")]);
    let message = lower_err(&[("a", "var n = 0\nfn g() {\n  n = 1\n}\nfn f() {\n  wait g()\n}\n")]);
    assert!(message.contains("`g` has no `wait`") && message.contains("call it as `g(..)`"), "{message}");
}

#[test]
fn errors_point_into_the_right_file() {
    // a text of the caller crosses the call: told at the caller's `wait`, also when `g` may end at once
    let g = "var c = 0\nfn g() {\n  if c == 1 {\n    return\n  }\n\n\n\n  wait 1 second\n}\n";
    let f = "fn f() {\n  let line = \"Hello\"\n  wait b.g()\n  display.message(line)\n}\nfn bad() {\n  return nothing_here\n}\n";
    let errors = try_lower(&[("a", f), ("b", g)]).unwrap_err();
    assert_eq!((errors[0].file.as_str(), errors[0].line), ("a", 3), "{errors:?}");
    assert!(errors[0].message.contains("`line` holds text across a `wait`"), "{errors:?}");
    // the next function of the file is still looked up in its own file
    assert_eq!((errors.len(), errors[1].file.as_str(), errors[1].line), (2, "a", 7), "{errors:?}");
    // a mistake in the waited flow is told once, where it is
    let errors = try_lower(&[("a", "fn f() {\n  wait b.g()\n  wait b.g()\n}\n"), ("b", "fn g() {\n  wait 1 second\n  nothing_here = 1\n}\n")]).unwrap_err();
    assert_eq!((errors.len(), errors[0].file.as_str(), errors[0].line), (1, "b", 3), "{errors:?}");
}

#[test]
fn a_waited_flow_gives_a_value() {
    let ask = "fn ask(n: number) -> number {\n  if n == 1 {\n    return 7\n  }\n  wait 1 second\n  for i in 1..9 {\n    if i * i == n {\n      return i\n    }\n  }\n  while n > 50 {\n    wait 1 second\n    return 5\n  }\n}\n";
    let mut m = machine(&format!("{ask}var kept = 0\nfn f() {{\n  let x = wait ask(1)\n  note(x)\n  let x = wait ask(16)\n  note(x)\n  kept = wait ask(60)\n  note(kept)\n  kept += wait ask(4)\n  note(kept)\n  x = wait ask(3)\n  note(x)\n}}\n"));
    assert_eq!(m.var("seen"), 7);
    // 16 -> 4; 60 takes two seconds -> 5; 5 + 2; no `return` on the way -> 0
    assert_eq!(m.seen(5), [74, 74, 745, 7457, 74570]);
    assert!(!m.running());
}

#[test]
fn bools_objects_and_passed_on_values() {
    let flows = "fn big(n: number) -> bool {\n  wait 1 second\n  for i in 0..3 {\n    if i == 2 {\n      return n > i\n    }\n  }\n}\nfn pass(n: number) -> bool {\n  return wait big(n)\n}\nfn who(n: number) -> troop {\n  wait 1 second\n  if n == 1 {\n    return troop.player\n  }\n}\n";
    let mut m = machine(&format!("{flows}fn f() {{\n  let yes = wait pass(3)\n  if yes {{\n    note(1)\n  }}\n  let no = wait pass(2)\n  if not no {{\n    note(2)\n  }}\n  let t = wait who(1)\n  if t == troop.player {{\n    note(3)\n  }}\n  t = wait who(2)\n  if t == none {{\n    note(4)\n  }}\n}}\n"));
    assert_eq!(m.seen(4), [1, 12, 123, 1234]);
    // started, nobody takes the value: the start still gives the handle
    let mut m = Machine::new("var h: flow\nvar seen = 0\nfn big(n: number) -> bool {\n  wait 1 second\n  return n > 1\n}\nfn go() {\n  h = start big(4)\n  if h.running {\n    seen = 1\n  }\n}\n");
    m.go();
    assert_eq!(m.seen(1), [1]);
    assert_eq!(m.globals["$uw_m_big__state"], 0);
}

#[test]
fn values_a_flow_cannot_give() {
    for source in [
        "fn g() -> text {\n  wait 1 second\n  return \"a\"\n}\n",
        "fn g() -> (number, number) {\n  wait 1 second\n  return (1, 2)\n}\n",
        "fn g() {\n  wait 1 second\n  return (1, 2)\n}\n",
        "fn g() {\n  wait 1 second\n  let line = \"a\"\n  return line\n}\n",
    ] {
        let message = lower_err(&[("a", source)]);
        assert!(message.contains("a flow gives a number, a bool or an object"), "{source}\n{message}");
    }
    let message = lower_err(&[("a", "var n = 0\nfn g() {\n  wait 1 second\n  let line = \"a\"\n  for i in 0..2 {\n    if i == n {\n      return line\n    }\n  }\n}\n")]);
    assert!(message.contains("a text is not a number"), "{message}");
    let message = lower_err(&[("a", "var n = 0\nfn g() {\n  wait 1 second\n}\nfn f() {\n  n = wait g()\n}\n")]);
    assert!(message.contains("`g` gives no value"), "{message}");
    let message = lower_err(&[("a", "var n = 0\nfn g() -> number {\n  wait 1 second\n  return 2\n}\nfn f() {\n  n = 1 + wait g()\n}\n")]);
    assert!(message.contains("`let x = wait g(..)`, then use `x`"), "{message}");
}

const HANDLES: &str = "var old: flow\nvar new: flow\nvar ran = 0\nfn f() {\n  wait 1 second\n  ran += 1\n}\nfn g() {\n  wait 1 second\n}\nfn first() {\n  old = start f()\n}\nfn go() {\n  new = start f()\n}\nvar look = 0\nfn see() {\n  look = 0\n  if old.running {\n    look += 1\n  }\n  if new.running {\n    look += 2\n  }\n}\nfn stop_old() {\n  old.cancel()\n}\nfn stop_new() {\n  new.cancel()\n}\n";

fn look(m: &mut Machine) -> i64 {
    m.call("uw_m_see", &[]);
    m.var("look")
}

#[test]
fn an_old_handle_is_not_the_new_run() {
    let mut m = Machine::new(HANDLES);
    assert_eq!(look(&mut m), 0, "`none` is no run");
    m.call("uw_m_first", &[]);
    assert_eq!(look(&mut m), 1);
    m.go();
    assert_eq!((look(&mut m), m.globals["$uw_m_new"]), (1, -1), "already running: `none`");
    m.frame(1000);
    assert_eq!((look(&mut m), m.var("ran")), (0, 1));
    m.go();
    assert_eq!(look(&mut m), 2);
    m.call("uw_m_stop_old", &[]);
    assert_eq!(look(&mut m), 2, "cancelling the old run leaves the new one alone");
    m.frame(1000);
    assert_eq!((look(&mut m), m.var("ran")), (0, 2));
    m.go();
    m.call("uw_m_stop_new", &[]);
    m.frame(1000);
    assert_eq!((look(&mut m), m.var("ran")), (0, 2));
}

#[test]
fn handles_stay_inside_32_bits() {
    let mut m = Machine::new(HANDLES);
    m.globals.insert("$uw_m_f__gen".into(), 32_766);
    m.call("uw_m_first", &[]);
    let last = m.globals["$uw_m_old"];
    assert!(last > 0 && last <= i64::from(i32::MAX), "{last}");
    assert_eq!(look(&mut m), 1);
    m.frame(1000);
    m.go();
    assert_eq!(look(&mut m), 2, "the count starts again");
    assert!(m.globals["$uw_m_new"] > 0 && m.globals["$uw_m_new"] < 65_536);
}

#[test]
fn a_run_that_starts_the_next_one_keeps_its_own_handle() {
    // the first steps of the first run cancel it and start another: `old` names the cancelled one
    let source = "var old: flow\nvar new: flow\nvar seen = 0\nvar again = 1\nfn f() {\n  if again == 1 {\n    again = 0\n    f.cancel_all()\n    new = start f()\n  }\n  wait 1 second\n  seen += 1\n}\nfn go() {\n  old = start f()\n}\nvar look = 0\nfn see() {\n  look = 0\n  if old.running {\n    look += 1\n  }\n  if new.running {\n    look += 2\n  }\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(look(&mut m), 2);
    assert_eq!(m.seen(2), [1, 1]);
}

#[test]
fn a_handle_has_room_for_255_flows() {
    let flows = |count: usize| (0..count).map(|n| format!("fn f{n}() {{\n  wait 1 second\n}}\n")).collect::<String>();
    lower_ok(&[("a", &flows(255))]);
    let message = lower_err(&[("a", &flows(256))]);
    assert!(message.contains("at most 255 functions that `wait`; 'f255' is one more"), "{message}");
}

#[test]
fn a_plain_return_in_a_loop_of_a_giving_flow_gives_nothing() {
    let who = "fn who(n: number) -> troop {\n  wait 1 second\n  for i in 0..3 {\n    for k in 0..3 {\n      if n == 1 {\n        return troop.player\n      }\n      if n == 2 {\n        return\n      }\n    }\n  }\n}\n";
    let mut m = machine(&format!("{who}fn f() {{\n  let a = wait who(1)\n  if a == troop.player {{\n    note(1)\n  }}\n  let b = wait who(2)\n  if b == none {{\n    note(2)\n  }}\n}}\n"));
    assert_eq!(m.seen(2), [1, 12]);
}

#[test]
fn the_left_side_is_read_before_a_call_that_changes_it() {
    let source = "var seen = 0\nvar x = 0\nfn bump() -> number {\n  x = 4\n  return 1\n}\nfn go() {\n  x = 2\n  seen = x + bump()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 3);
}

/// Fires the mission trigger `constant` of `lowered` with the given trigger parameters, as the engine
/// would: its body runs now (capturing through `store_trigger_param_N` into the wait's hidden listener).
fn fire(m: &mut Machine, lowered: &Lowered, constant: &str, params: &[i64]) {
    m.trigger_params = params.to_vec();
    let trigger = lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == TriggerWhen::Event(constant.to_owned()))
        .unwrap_or_else(|| panic!("no {constant} trigger"));
    let mut locals = Locals::new();
    m.block(&trigger.body.clone(), &mut locals, &[]);
}

#[test]
fn a_flow_waits_for_a_mission_event() {
    // D5k-a (engine waits): the event captured while `f` waits at that state resumes it at the next step
    // (never inside the firing itself); an event fired while `f` is not waiting, and a second one fired
    // while the first is still pending, are dropped (busy -> none, as for a user event).
    let source = format!("{NOTE}fn f() {{\n  wait mission.agent_hit(a) when a > 0\n  note(1)\n}}\n");
    let files = [("m", source.as_str())];
    let lowered = lower_ok(&files);
    let mut m = Machine::of(&files);
    fire(&mut m, &lowered, "ti_on_agent_hit", &[5]);
    assert_eq!(m.var("seen"), 0, "an event while the flow is not waiting is dropped");
    m.go();
    m.frame(1000);
    assert_eq!(m.var("seen"), 0, "the dropped event does not resume the flow later");
    fire(&mut m, &lowered, "ti_on_agent_hit", &[5]);
    assert_eq!(m.var("seen"), 0, "the continuation runs at the next step, not inside the firing");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&1000), "the pending flag is set");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "the trigger parameter is stored");
    fire(&mut m, &lowered, "ti_on_agent_hit", &[9]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "a second event while one is pending is dropped");
    m.frame(1000);
    assert_eq!(m.var("seen"), 1, "the flow resumed with the captured event");
    assert!(!m.running());
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&0), "the flag is consumed on resume");
}

/// Calls the game hook `script` of `lowered` with the given script parameters, as the engine would:
/// a kit hook runs its appends (the forwarding block among them, reading through
/// `store_script_param`), an engine-only hook runs the script the build made for it.
fn fire_game(m: &mut Machine, lowered: &Lowered, script: &str, params: &[i64]) {
    if let Some((_, ops)) = lowered.script_appends.iter().find(|(s, _)| s == script) {
        let mut locals = Locals::new();
        m.block(&ops.clone(), &mut locals, params);
    } else {
        m.call(script, params);
    }
}

/// Fires the scene-prop trigger `constant` for `prop` of `lowered` with the given trigger
/// parameters, as the engine would (its forwarding block among the prop's triggers).
fn fire_scene_prop(m: &mut Machine, lowered: &Lowered, prop: &str, constant: &str, params: &[i64]) {
    m.trigger_params = params.to_vec();
    let (_, _, ops) = lowered
        .scene_prop_triggers
        .iter()
        .find(|(entry, when, _)| entry == prop && when == constant)
        .unwrap_or_else(|| panic!("no {constant} trigger for {prop}"));
    let mut locals = Locals::new();
    m.block(&ops.clone(), &mut locals, &[]);
}

#[test]
fn a_flow_waits_for_a_game_hook() {
    // D5k-a (game family): a hook call captured while `f` waits at that state resumes it at the next
    // step (never inside the call itself); a call while `f` is not waiting, and a second one while
    // the first is still pending, are dropped (busy -> none, as for a user event).
    let source = format!("{NOTE}fn f() {{\n  wait game.event_party_encounter(p) when p > 0\n  note(1)\n}}\n");
    let files = [("m", source.as_str())];
    let lowered = lower_ok(&files);
    let mut m = Machine::of(&files);
    fire_game(&mut m, &lowered, "game_event_party_encounter", &[5]);
    assert_eq!(m.var("seen"), 0, "a call while the flow is not waiting is dropped");
    m.go();
    m.frame(1000);
    assert_eq!(m.var("seen"), 0, "the dropped call does not resume the flow later");
    fire_game(&mut m, &lowered, "game_event_party_encounter", &[5]);
    assert_eq!(m.var("seen"), 0, "the continuation runs at the next step, not inside the call");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&1000), "the pending flag is set");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "the hook's first parameter is stored");
    fire_game(&mut m, &lowered, "game_event_party_encounter", &[9]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "a second call while one is pending is dropped");
    m.frame(1000);
    assert_eq!(m.var("seen"), 1, "the flow resumed with the captured call");
    assert!(!m.running());
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&0), "the flag is consumed on resume");
}

#[test]
fn a_flow_waits_for_a_scene_prop_event() {
    // D5k-a (scene-prop family): the same capture through the prop's trigger list.
    let source = format!("{NOTE}fn f() {{\n  wait scene_prop.cuttable_tree.hit(p) when p > 0\n  note(1)\n}}\n");
    let files = [("m", source.as_str())];
    let lowered = lower_ok(&files);
    let mut m = Machine::of(&files);
    fire_scene_prop(&mut m, &lowered, "cuttable_tree", "ti_on_scene_prop_hit", &[5]);
    assert_eq!(m.var("seen"), 0, "a trigger while the flow is not waiting is dropped");
    m.go();
    m.frame(1000);
    assert_eq!(m.var("seen"), 0, "the dropped trigger does not resume the flow later");
    fire_scene_prop(&mut m, &lowered, "cuttable_tree", "ti_on_scene_prop_hit", &[5]);
    assert_eq!(m.var("seen"), 0, "the continuation runs at the next step, not inside the trigger");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&1000), "the pending flag is set");
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "the trigger parameter is stored");
    fire_scene_prop(&mut m, &lowered, "cuttable_tree", "ti_on_scene_prop_hit", &[9]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&5), "a second trigger while one is pending is dropped");
    m.frame(1000);
    assert_eq!(m.var("seen"), 1, "the flow resumed with the captured trigger");
    assert!(!m.running());
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&0), "the flag is consumed on resume");
}

#[test]
fn a_flow_waits_for_a_key_pressed_edge() {
    // D5k-a (key family): the dispatcher polls `q` every frame into its prev-state global
    // (`$uw_key__uw_keyprev_key_q`); the rising edge dispatches `key.pressed` with `key_q`'s
    // number (16, raw), the hidden listener stores it for the bound name `k` (its `when k > 0`
    // tested there), and the flow steps later in the same dispatcher frame resume `f`. Holding
    // the key is one edge, not a level; the falling edge answers the `key.released` wait.
    let source = format!("var got = 0\n{NOTE}fn f() {{\n  wait key.pressed(q, k) when k > 0\n  got = k\n  note(1)\n  wait key.released(q)\n  note(2)\n}}\n");
    let mut m = Machine::new(&source);
    m.go();
    m.key_frame(16);
    assert_eq!(m.var("seen"), 0, "no edge while `q` is up");
    assert_eq!(m.globals.get("$uw_key__uw_keyprev_key_q"), Some(&0), "the prev state is tracked every frame");
    m.press("key_q");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 1, "the rising edge resumes `f` in the same dispatcher frame");
    assert_eq!(m.globals.get("$uw_m_got"), Some(&16), "the bound name gets the key constant's number, raw");
    assert_eq!(m.globals.get("$uw_key__uw_keyprev_key_q"), Some(&1));
    m.key_frame(16);
    assert_eq!(m.var("seen"), 1, "still held: no second edge");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 1, "still held: the pressed wait is not a level");
    m.release("key_q");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 12, "the falling edge resumes the released wait");
    assert!(!m.running());
    assert_eq!(m.globals.get("$uw_key__uw_keyprev_key_q"), Some(&0));
    m.press("key_q");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 12, "an edge after the flow ended is dropped by the listener's guard");
}

#[test]
fn a_key_wait_when_filter_drops_the_edge_at_the_dispatch() {
    // The prev state moves on whether or not a flow is waiting, and a `when` that fails at the
    // dispatch drops that edge for good (busy -> none, as for every event wait): holding the key
    // afterwards does not latch it, only a fresh press while the `when` holds resumes the flow.
    let source = format!("var gate = 0\n{NOTE}fn f() {{\n  wait key.pressed(q) when gate == 1\n  note(1)\n}}\n");
    let mut m = Machine::new(&source);
    m.press("key_q");
    m.key_frame(16);
    assert_eq!(m.globals.get("$uw_key__uw_keyprev_key_q"), Some(&1), "the poll tracks `q` before any flow waits");
    m.go();
    m.key_frame(16);
    assert_eq!(m.var("seen"), 0, "held since before the wait began: no rising edge");
    m.release("key_q");
    m.key_frame(16);
    m.press("key_q");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 0, "`when gate == 1` fails at the dispatch: the edge is dropped");
    assert_eq!(m.globals.get("$uw_key__uw_keyprev_key_q"), Some(&1), "the dropped edge still moved the prev state");
    m.globals.insert("$uw_m_gate".into(), 1000);
    m.key_frame(16);
    assert_eq!(m.var("seen"), 0, "still held with the gate open: the dropped edge is not latched");
    m.release("key_q");
    m.key_frame(16);
    m.press("key_q");
    m.key_frame(16);
    assert_eq!(m.var("seen"), 1, "a fresh press while the `when` holds resumes the flow");
    assert!(!m.running());
}

/// D3k-a snapshot semantics, pinned per value kind (what is captured at flow/wait/loop entry
/// vs read live later):
/// - captured at entry: `start`/`wait f(..)` arguments (copied at the call, left to right), a
///   kept local's value at the wait it crosses, `for` bounds and `while ... max` (worked out
///   once at loop entry; an inner loop reworks them out at each entry), a list loop's element
///   (taken at the turn, before its wait), and an event wait's values and `when` (captured by
///   the hidden listener at the emit, never latched).
/// - read live: `var`s after a wait, and the `wait until` condition (re-read at every step).
/// - a flow runs synchronously from `start` to its first `wait`.
#[test]
fn start_args_are_copied_at_start() {
    let source = "var seen = 0\nfn f(n: number) {\n  wait 1 second\n  seen = n\n}\nfn go() {\n  let x = 3\n  start f(x)\n  x = 9\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(1), [3], "the parameter keeps the value worked out at `start`, not the caller's later write");
}

#[test]
fn vars_are_read_live_after_a_wait() {
    let source = "var seen = 0\nvar g = 1\nfn f() {\n  wait 1 second\n  seen = g\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    m.globals.insert("$uw_m_g".into(), 7000);
    assert_eq!(m.seen(1), [7], "a `var` read after the wait sees the value it has then, not at flow start");
}

#[test]
fn wait_until_rereads_its_condition_each_step() {
    let source = "var seen = 0\nvar g = 0\nfn f() {\n  wait until g == 1\n  seen = 7\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(1), [0]);
    m.globals.insert("$uw_m_g".into(), 1000);
    assert_eq!(m.seen(1), [7], "`wait until` is not a snapshot: the condition is read at every step");
}

#[test]
fn start_runs_to_the_first_wait_at_once() {
    let source = "var seen = 0\nfn f() {\n  seen = 1\n  wait 1 second\n  seen = 2\n}\nfn go() {\n  start f()\n  seen = seen * 10 + 5\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 15, "the steps before the first `wait` ran inside the `start` call");
    assert_eq!(m.seen(1), [2]);
}

#[test]
fn for_lo_is_worked_out_at_loop_entry() {
    let mut m = machine("var lo = 1\nfn f() {\n  for i in lo..3 {\n    note(i)\n    lo = 0\n    wait 1 second\n  }\n}\n");
    assert_eq!(m.seen(3), [12, 12, 12], "the counter starts at the `lo` worked out at loop entry");
}

#[test]
fn an_event_bound_name_shadows_the_outer_local() {
    let source = "var seen = 0\nevent done(q: number)\nfn f() {\n  let q = 1\n  if seen == 0 {\n    wait done(q)\n    seen = q\n  }\n  wait 1 second\n  seen = seen * 10 + q\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    m.call("uwon_m_done_1", &[7000]);
    assert_eq!(m.seen(2), [7, 71], "inside the block `q` is the event's value; after it, the outer `q` is 1 again");
}

#[test]
fn a_when_over_a_pre_wait_let_is_an_error() {
    // the hidden listener runs at the emit over the bound names and `var`s only: a `let` from
    // before the wait is not in its scope, and that is an error, not a silent default
    let message = lower_err(&[("a", "event done(q: number)\nfn f() {\n  let gate = 1\n  wait done(q) when gate == 1\n}\n")]);
    assert!(message.contains("'gate' is not a Native operation, kit constant or local variable"), "{message}");
}

#[test]
fn for_bounds_from_a_parameter_are_worked_out_once() {
    let source = "var seen = 0\nfn f(top: number) {\n  for i in 1..top {\n    seen = seen * 10 + i\n    top = 9\n    wait 1 second\n  }\n}\nfn go() {\n  start f(3)\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(3), [12, 12, 12], "the bound is worked out at loop entry; writing the parameter in the body does not extend the loop");
    assert!(!m.running());
}

#[test]
fn for_bound_expressions_run_once_at_loop_entry() {
    let source = "var seen = 0\nvar calls = 0\nvar top = 3\nfn topfn() -> number {\n  calls += 1\n  return top\n}\nfn f() {\n  for i in 1..topfn() {\n    seen = seen * 10 + i\n    top = 9\n    wait 1 second\n  }\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(3), [12, 12, 12]);
    assert_eq!(m.var("calls"), 1, "the bound expression is evaluated once at loop entry, not per turn or per resume");
}

#[test]
fn list_element_is_taken_at_the_turn() {
    let source = "var seen = 0\nvar row: list[2] of number\nfn poke() {\n  row[0] = 9\n}\nfn go() {\n  row[0] = 4\n  row[1] = 5\n  start f()\n}\nfn f() {\n  for x in row {\n    wait 1 second\n    seen = seen * 10 + x\n  }\n}\n";
    let mut m = Machine::new(source);
    m.go();
    m.call("uw_m_poke", &[]);
    assert_eq!(m.seen(2), [4, 45], "the turn's element was taken before the wait; changing the list during the wait does not rewrite it");
    assert!(!m.running());
}

#[test]
fn while_max_is_read_once_at_loop_entry() {
    let source = "var seen = 0\nvar cap = 2\nfn f() {\n  while seen >= 0 max cap {\n    seen = seen * 10 + 1\n    cap = 9\n    wait 1 second\n  }\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(3), [11, 11, 11], "`max` is read at loop entry, not re-read per turn");
    assert!(!m.running());
}

#[test]
fn inner_loop_bounds_are_reworked_out_each_outer_turn() {
    let source = "var seen = 0\nvar top = 2\nfn f() {\n  for i in 0..2 {\n    for j in 0..top {\n      seen = seen * 10 + j\n      wait 1 second\n    }\n    top = 1\n  }\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(3), [1, 10, 10], "first outer turn: j=0,1; second: j=0 only (bounds snapshot at each inner-loop entry)");
}

#[test]
fn local_written_on_one_path_keeps_its_value_over_a_wait() {
    let mut m = machine("var c = 0\nfn f() {\n  let x = 1\n  if c == 1 {\n    x = 2\n  }\n  wait 1 second\n  note(x)\n}\n");
    assert_eq!(m.seen(1), [1]);
    m.globals.insert("$uw_m_c".into(), 1000);
    m.globals.insert("$uw_m_seen".into(), 0);
    m.go();
    assert_eq!(m.seen(1), [2]);
}

#[test]
fn event_values_and_when_are_captured_at_the_emit() {
    let source = "var seen = 0\nvar gate = 1\nevent done(q: number)\nfn f() {\n  wait done(q) when gate == 1\n  seen = q\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    m.call("uwon_m_done_1", &[7000]);
    m.globals.insert("$uw_m_gate".into(), 0);
    assert_eq!(m.seen(1), [7], "captured at the emit: closing the gate before the next step does not drop it");
    assert!(!m.running());
    // a fresh run: an event emitted while the gate is shut is dropped for good
    m.go();
    m.call("uwon_m_done_1", &[8000]);
    m.globals.insert("$uw_m_gate".into(), 1000);
    assert_eq!(m.seen(1), [7], "not latched: opening the gate later does not resume from the dropped event");
    m.call("uwon_m_done_1", &[8000]);
    assert_eq!(m.seen(1), [8]);
}

#[test]
fn event_bound_name_replaces_an_outer_local_in_its_scope() {
    let source = "var seen = 0\nevent done(q: number)\nfn f() {\n  let q = 1\n  wait done(q)\n  seen = q\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    m.call("uwon_m_done_1", &[7000]);
    assert_eq!(m.seen(1), [7], "the bound name gets the event's value, overwriting the outer local");
}

#[test]
fn a_new_event_bound_name_is_filled_on_resume() {
    let source = "var seen = 0\nevent done(q: number)\nfn f() {\n  wait done(q)\n  seen = q\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.globals.get("$uw_m_f__state"), Some(&1), "at the wait state after go: {:?}", m.globals);
    // a user event's number parameter travels in thousandths, as `emit done(7)` would send it
    m.call("uwon_m_done_1", &[7000]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1"), Some(&1000), "pending flag set by the listener: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1_p0"), Some(&7000), "pending value stored: {:?}", m.globals);
    assert_eq!(m.seen(1), [7]);
}

#[test]
fn a_mission_bound_flow_is_cancelled_on_the_map_after_the_mission() {
    // D3k-c: `wait 1 second` is the mission clock, so the flow is mission-bound. The mission
    // dispatcher wrote `$uw_in_mission = 1`; the first map frame after the mission still reads
    // 1, cancels the copy and clears the flag — the run never resumes ("baştan oynar").
    let source = "var seen = 0\nfn f() {\n  seen = 1\n  wait 1 second\n  seen = 2\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 1);
    assert!(m.scripts.contains_key("uw_flow_map"), "a mission-bound flow gets the map prelude");
    m.map_frame();
    assert_eq!(m.globals.get("$uw_in_mission"), Some(&0), "the map stepper cleared the flag");
    assert_eq!(m.globals.get("$uw_m_f__state"), Some(&0), "the mission-bound copy was cancelled");
    assert_eq!(m.seen(1), [1], "cancelled: the steps after the wait never ran");
}

#[test]
fn a_game_clock_flow_survives_the_mission_end_and_steps_on_the_map() {
    // Not mission-bound (no mission-clock wait, no agent kept): no map prelude script is made,
    // and the flow steps on the map as before.
    let source = "var seen = 0\nvar open = 1\nfn f() {\n  wait until open == 0\n  seen = 2\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert!(!m.scripts.contains_key("uw_flow_map"), "no mission-bound flow, no map prelude: {:?}", m.scripts.keys().collect::<Vec<_>>());
    m.globals.insert("$uw_in_mission".into(), 1);
    m.globals.insert("$uw_m_open".into(), 0);
    m.map_frame();
    assert_eq!(m.var("seen"), 2, "the until-wait flow resumed on the map");
}

#[test]
fn waited_flow_args_are_worked_out_left_to_right_at_the_call() {
    let source = "var seen = 0\nvar x = 3\nfn bump() -> number {\n  x = 9\n  return 1\n}\nfn g(a: number, b: number) {\n  wait 1 second\n  seen = a * 10 + b\n}\nfn f() {\n  wait g(bump(), x)\n}\nfn go() {\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(1), [19], "args evaluated in order at the call: bump() runs before `x` is read, and both values are the callee's own");
}

#[test]
fn max_two_copies_run_side_by_side_with_their_own_kept_locals() {
    // D3k-b: `max 2` keeps one global set per copy. The third start finds both copies busy and
    // gives none; `f.count` counts the running copies; each copy resumes with its own parameter.
    let source = "var seen = 0\nvar cnt = 0\nvar third: flow\nfn note(n: number) {\n  seen = seen * 10 + n\n}\nfn f(n: number) max 2 {\n  note(1)\n  wait 1 second\n  note(n)\n}\nfn go() {\n  start f(7)\n  start f(8)\n  third = start f(9)\n  cnt = f.count\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 11, "both copies ran to their first wait: {:?}", m.globals);
    assert_eq!(m.var("cnt"), 2, "f.count counts running copies");
    assert_eq!(m.globals.get("$uw_m_third"), Some(&-1), "a third start while both copies run gives none: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&1));
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&1));
    assert_eq!(m.seen(1), [1178], "copy 0 resumes with 7, copy 1 with 8, in copy order");
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&0));
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&0));
}

#[test]
fn an_event_wakes_one_waiting_copy_at_a_time() {
    // D3k-b: two copies wait on the same event; the first emit wakes copy 0 (its pending globals
    // are per copy), the second emit wakes copy 1.
    let source = "var seen = 0\nevent done(q: number)\nfn f() max 2 {\n  wait done(q)\n  seen = seen * 10 + q\n}\nfn go() {\n  start f()\n  start f()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&1));
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&1));
    m.call("uwon_m_done_1", &[7000]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy0"), Some(&1000), "copy 0 pended: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy1"), Some(&0), "copy 1 still waiting (its flag was cleared on entry, not set)");
    assert_eq!(m.seen(1), [7]);
    m.call("uwon_m_done_1", &[8000]);
    assert_eq!(m.seen(1), [78], "the second emit wakes copy 1");
}

#[test]
fn cancelling_one_handle_leaves_the_other_copy_running() {
    let source = "var seen = 0\nvar first: flow\nfn note(n: number) {\n  seen = seen * 10 + n\n}\nfn f(n: number) max 2 {\n  note(1)\n  wait 1 second\n  note(n)\n}\nfn go() {\n  first = start f(7)\n  start f(8)\n  first.cancel()\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.var("seen"), 11);
    assert_eq!(m.seen(1), [118], "only the second copy resumes after its handle was cancelled");
}

#[test]
fn stale_copy_handle_does_not_touch_the_new_run() {
    // The second run of copy 0 bumps its generation: the first run's handle (same copy byte,
    // older generation) must not cancel or see it.
    let source = "var seen = 0\nvar old: flow\nvar fresh: flow\nvar runme = 0\nfn f() max 2 {\n  wait 1 second\n  seen += 1\n}\nfn go() {\n  if runme == 0 {\n    old = start f()\n    old.cancel()\n    fresh = start f()\n    runme = 1\n  } else {\n    old.cancel()\n  }\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.seen(1), [1], "the fresh run finishes");
    m.go();
    assert_eq!(m.seen(1), [1], "the stale handle can neither cancel nor revive anything");
}

// SAL-A13 probe: an event wait nested inside a waited flow (`wait g()`), itself
// waited from a `max 2` outer flow. Each copy must pend, resume and return
// through its own copy-addressed globals.
#[test]
fn sal_a13_nested_event_wait_through_copies() {
    let source = "var seen = 0\nevent done(q: number)\nfn g(n: number) -> number {\n  wait done(q)\n  return n * 10 + q\n}\nfn f(n: number) max 2 {\n  let r = wait g(n)\n  seen = seen * 100 + r\n}\nfn go() {\n  start f(1)\n  start f(2)\n}\n";
    let mut m = Machine::new(source);
    m.go();
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&1), "copy0 at nested event state: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&1), "copy1 at nested event state: {:?}", m.globals);
    // Emit through the event's dispatcher (`uw_m_done`), which calls every listener in
    // order: `uwon_m_done_1` is `g`'s own standalone listener (its guard on `g`'s state
    // drops the event while `g` runs only inlined inside `f`), `uwon_m_done_2` is the
    // inlined one guarding `f`'s per-copy states. Calling `_1` alone (as an earlier
    // probe did) never reaches the nested listener.
    m.call("uw_m_done", &[7000]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy0"), Some(&1000), "copy0 pended: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy1"), Some(&0), "copy1 not pended: {:?}", m.globals);
    assert_eq!(m.seen(1), [17], "copy0 resumes with its own n=1 and returns 17");
    m.call("uw_m_done", &[8000]);
    assert_eq!(m.seen(1), [1728], "copy1 resumes with its own n=2 and returns 28");
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&0));
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&0));
}

#[test]
fn sal_a13_nested_mission_event_wait_through_copies() {
    // Same nesting through an engine event: `fire` runs the whole mission trigger
    // body (every listener in order), so `g`'s standalone listener drops and the
    // inlined one pends the first waiting copy.
    let source = "var seen = 0\nfn g(n: number) -> number {\n  wait mission.agent_hit(a) when a > 0\n  return n * 10 + a\n}\nfn f(n: number) max 2 {\n  let r = wait g(n)\n  seen = seen * 100 + r\n}\nfn go() {\n  start f(1)\n  start f(2)\n}\n";
    let files = [("m", source)];
    let lowered = lower_ok(&files);
    let mut m = Machine::of(&files);
    m.go();
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&1), "copy0 at nested event state: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&1), "copy1 at nested event state: {:?}", m.globals);
    fire(&mut m, &lowered, "ti_on_agent_hit", &[5000]);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy0"), Some(&1000), "copy0 pended: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy0_p0"), Some(&5000), "copy0's pending value: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m__uw_ev_m_f_1__copy1"), Some(&0), "copy1 still waiting: {:?}", m.globals);
    assert_eq!(m.seen(1), [15], "copy0 resumes with n=1, a=5 and returns 15");
    fire(&mut m, &lowered, "ti_on_agent_hit", &[6000]);
    assert_eq!(m.seen(1), [1526], "copy1 resumes with n=2, a=6 and returns 26");
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&0));
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&0));
}

#[test]
fn sal_a13_nested_event_wait_through_copies_across_files() {
    // The waited flow lives in another file than the `max 2` outer: the nested
    // listener (in the waited flow's file) must still guard the outer flow's
    // per-copy state globals, qualified from that file.
    let other = "event done(q: number)\nfn g(n: number) -> number {\n  wait done(q)\n  return n * 10 + q\n}\n";
    let main = "var seen = 0\nfn f(n: number) max 2 {\n  let r = wait other.g(n)\n  seen = seen * 100 + r\n}\nfn go() {\n  start f(1)\n  start f(2)\n}\n";
    let files = [("m", main), ("other", other)];
    let mut m = Machine::of(&files);
    m.go();
    assert_eq!(m.globals.get("$uw_m_f__copy0__state"), Some(&1), "copy0 at nested event state: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_m_f__copy1__state"), Some(&1), "copy1 at nested event state: {:?}", m.globals);
    // The event is `other`'s: its dispatcher calls every listener in order (the
    // standalone `g` one drops; the inlined one pends a copy of `f`).
    m.call("uw_other_done", &[7000]);
    assert_eq!(m.globals.get("$uw_other__uw_ev_m_f_1__copy0"), Some(&1000), "copy0 pended in the waited file: {:?}", m.globals);
    assert_eq!(m.globals.get("$uw_other__uw_ev_m_f_1__copy1"), Some(&0), "copy1 still waiting: {:?}", m.globals);
    assert_eq!(m.seen(1), [17], "copy0 resumes with n=1, q=7 and returns 17");
    m.call("uw_other_done", &[8000]);
    assert_eq!(m.seen(1), [1728], "copy1 resumes with n=2, q=8 and returns 28");
}
