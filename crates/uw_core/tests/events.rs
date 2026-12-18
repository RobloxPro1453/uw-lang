//! Engine events (dilim 5): `on mission.<event>` is the kit's `ti_on_<event>` in every mission with the player;
//! the bound name gets the event's first value, with the kind written after it. Further down: events of the modder's
//! own (`event`, `emit`, `on`).

use std::collections::BTreeMap;

use uw_core::{Arg, Op, TriggerWhen};

mod common;
use common::{lower_err, lower_ok, try_lower};

#[test]
fn a_mission_event_is_the_kits_trigger_with_a_typed_bound_name() {
    let lowered = lower_ok(&[("e", "var hits = 0\non mission.agent_hit(a: agent) when a.is_alive {\n  hits += a.hit_points\n}\n")]);
    let trigger = lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == TriggerWhen::Event("ti_on_agent_hit".to_owned()))
        .expect("a ti_on_agent_hit trigger");
    assert_eq!(trigger.body[0].name, "store_trigger_param_1");
    // The `when` is the trigger's condition (a failing one leaves the event to the engine), reading the value itself.
    assert_eq!(trigger.conditions[0].name, "store_trigger_param_1");
    assert_eq!(trigger.conditions[1].name, "agent_is_alive", "{:?}", trigger.conditions);
    assert!(!trigger.body.iter().any(|op| op.name == "agent_is_alive"), "{:?}", trigger.body);
    let hp = trigger.body.iter().find(|op| op.name == "store_agent_hit_points").expect("a's words are agent's");
    assert_eq!(hp.args[1], Arg::Local(":a".to_owned()));
}

#[test]
fn an_unknown_event_says_where_names_come_from() {
    let err = lower_err(&[("e", "on mission.dragon_flies {\n  let a = 1\n}\n")]);
    assert!(err.contains("ti_on_dragon_flies"), "{err}");
}

#[test]
fn a_scene_prop_event_under_mission_says_where_it_belongs() {
    let err = common::lower_err(&[("a", "on mission.scene_prop_hit {\n}\n")]);
    assert!(err.contains("on scene_prop.<name>.hit"), "{err}");
}

#[test]
fn wrong_table_kit_events_under_mission_report_the_right_table() {
    let err_item = lower_err(&[("a", "on mission.init_item {\n}\n")]);
    assert!(err_item.contains("ti_on_init_item") && err_item.contains("items"), "{err_item}");

    let err_prsnt = lower_err(&[("a", "on mission.presentation_load {\n}\n")]);
    assert!(err_prsnt.contains("ti_on_presentation_load") && err_prsnt.contains("presentations"), "{err_prsnt}");

    let err_simple = lower_err(&[("a", "on mission.simulate_battle {\n}\n")]);
    assert!(err_simple.contains("ti_simulate_battle") && err_simple.contains("simple_triggers"), "{err_simple}");
}

#[test]
fn every_kit_trigger_has_an_entry_in_event_tables_toml() {
    let data = uw_core::lower::CoreData::builtin().expect("load builtin CoreData");
    assert!(data.event_tables.len() >= 45, "expected >=45 ti_* entries, got {}", data.event_tables.len());
    assert_eq!(data.event_tables.get("ti_on_agent_hit").map(String::as_str), Some("mission_templates"));
    assert_eq!(data.event_tables.get("ti_on_scene_prop_hit").map(String::as_str), Some("scene_props"));
    assert_eq!(data.event_tables.get("ti_on_init_item").map(String::as_str), Some("items"));
    assert_eq!(data.event_tables.get("ti_on_presentation_load").map(String::as_str), Some("presentations"));
    assert_eq!(data.event_tables.get("ti_simulate_battle").map(String::as_str), Some("simple_triggers"));
    assert_eq!(data.event_tables.get("ti_on_init_map_icon").map(String::as_str), Some("map_icons"));
}

// ---- events of the modder's own (DIL_V1 §10, ROADMAP D5) ----------------------------------------
//
// The programs below run here, operation by operation. The machine knows only the operations they lower to (an
// unknown one is a panic), with the engine's rules; unlike the one of `flow_run.rs` it also takes the strict reading
// of `call_script`: a condition that fails in the called script's outermost block fails the caller's block too (what
// the kit's `cf_` scripts rely on), so a listener that is not closed off would be seen.

type Locals = BTreeMap<String, i64>;

struct Machine {
    scripts: BTreeMap<String, Vec<Op>>,
    globals: BTreeMap<String, i64>,
    slots: BTreeMap<(i64, i64), i64>,
    regs: BTreeMap<i64, i64>,
    /// Kit names used as values, numbered as they are met.
    names: Vec<String>,
    ops: usize,
}

impl Machine {
    fn new(sources: &[(&str, &str)]) -> Machine {
        let lowered = lower_ok(sources);
        let mut machine = Machine {
            scripts: lowered.scripts.iter().cloned().collect(),
            globals: BTreeMap::new(),
            slots: BTreeMap::new(),
            regs: BTreeMap::new(),
            names: Vec::new(),
            ops: 0,
        };
        for (_, ops) in lowered.script_appends.iter().filter(|(script, _)| script == "game_start") {
            machine.block(ops, &mut Locals::new(), &[]);
        }
        // Mission context, as in flow_run's machine: `$uw_in_mission` already reads 1, so a
        // mission-bound flow's steps run inside its start call and in `frame`.
        machine.globals.insert("$uw_in_mission".into(), 1);
        machine
    }

    fn id(&mut self, name: &str) -> i64 {
        let at = self.names.iter().position(|n| n == name).unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        });
        at as i64 + 500
    }

    fn get(&mut self, arg: &Arg, locals: &Locals) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            Arg::Local(name) => *locals.get(name).unwrap_or_else(|| panic!("{name} is read before it is written")),
            Arg::Global(name) => self.globals.get(name).copied().unwrap_or(0),
            Arg::Reg(n) => self.regs.get(&(*n as i64)).copied().unwrap_or(0),
            Arg::Name(name) => self.id(name),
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
            assert!(self.ops < 1_000_000, "the program does not stop");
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
                    if !self.call(name.trim_start_matches("script_"), &args) {
                        return false;
                    }
                }
                "store_script_param" => {
                    let value = params[self.get(&op.args[1], locals) as usize - 1];
                    self.set(&op.args[0], value, locals);
                }
                "troop_get_slot" => {
                    let key = (self.get(&op.args[1], locals), self.get(&op.args[2], locals));
                    let held = self.slots.get(&key).copied().unwrap_or(0);
                    self.set(&op.args[0], held, locals);
                }
                "troop_set_slot" => {
                    let key = (self.get(&op.args[0], locals), self.get(&op.args[1], locals));
                    let value = self.get(&op.args[2], locals);
                    self.slots.insert(key, value);
                }
                // no key is ever held here: a condition that fails wherever it is written
                "key_is_down" => return false,
                name @ ("assign" | "val_add" | "val_sub" | "val_mul" | "val_div" | "val_mod" | "val_max" | "val_min") => {
                    let value = self.get(&op.args[1], locals);
                    let value = match name {
                        "assign" => value,
                        "val_add" => self.get(&op.args[0], locals) + value,
                        "val_sub" => self.get(&op.args[0], locals) - value,
                        "val_mul" => self.get(&op.args[0], locals) * value,
                        "val_mod" => self.get(&op.args[0], locals) % value,
                        "val_max" => self.get(&op.args[0], locals).max(value),
                        "val_min" => self.get(&op.args[0], locals).min(value),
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

    fn call(&mut self, script: &str, args: &[i64]) -> bool {
        let ops = self.scripts.get(script).unwrap_or_else(|| panic!("no script {script}")).clone();
        self.block(&ops, &mut Locals::new(), args)
    }

    /// One mission frame of the flows, `ms` later.
    fn frame(&mut self, ms: i64) {
        *self.globals.entry("$uw_clock_ms".into()).or_insert(0) += ms;
        self.globals.insert("$uw_in_mission".into(), 1);
        self.call("uw_flow_step", &[]);
    }

    /// The whole number in the variable `seen` of `m`.
    fn seen(&self) -> i64 {
        self.globals.get("$uw_m_seen").copied().unwrap_or(0) / 1000
    }
}

/// `note(n)` writes the digit `n` at the end of `seen`.
const NOTE: &str = "var seen = 0\nfn note(n: number) {\n  seen = seen * 10 + n\n}\n";

/// Runs `go()` of the one-file mod `source` and gives what was noted.
fn run(source: &str) -> i64 {
    let mut machine = Machine::new(&[("m", &format!("{NOTE}{source}"))]);
    assert!(machine.call("uw_m_go", &[]), "nothing inside an `emit` fails the code that raised it");
    machine.seen()
}

fn ops_of<'a>(lowered: &'a uw_core::Lowered, name: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(script, _)| script == name).unwrap_or_else(|| panic!("no script {name}")).1
}

/// The one error a source gives, with its file and line.
fn error_of(sources: &[(&str, &str)]) -> (String, u32, String) {
    let errors = try_lower(sources).expect_err("an error");
    assert_eq!(errors.len(), 1, "{errors:?}");
    (errors[0].file.clone(), errors[0].line, errors[0].message.clone())
}

#[test]
fn listeners_run_at_the_emit_in_the_order_of_the_files_and_lines() {
    let m = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n}}\non done(n) {{\n  note(n + 1)\n}}\nfn go() {{\n  note(1)\n  emit done(3)\n  note(2)\n}}\n");
    let first = "on m.done(x) {\n  m.note(7)\n}\n";
    let last = "import m as quests\non quests.done {\n  m.note(8)\n}\n";
    let mut machine = Machine::new(&[("a", first), ("m", &m), ("z", last)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 173482);
    // the order is the files' as given, not their names'
    let mut machine = Machine::new(&[("z", last), ("m", &m), ("a", first)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 183472);
}

#[test]
fn an_event_of_another_file_is_raised_with_its_file_in_front() {
    let m = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n}}\n");
    let mut machine = Machine::new(&[("m", &m), ("b", "fn go() {\n  emit m.done(4)\n}\n")]);
    machine.call("uw_b_go", &[]);
    assert_eq!(machine.seen(), 4);
    // `_` keeps an event in its file, like every other name
    let message = lower_err(&[("m", "event _done(q: number)\n"), ("b", "fn go() {\n  emit m._done(4)\n}\n")]);
    assert!(message.contains("`_done` is private"), "{message}");
}

#[test]
fn when_filters_a_listener_and_not_the_next_one() {
    let source = "event done(q: number)\non done(q) when q == 3 {\n  note(q)\n}\non done(q) {\n  note(9)\n}\nfn go() {\n  emit done(2)\n  emit done(3)\n}\n";
    assert_eq!(run(source), 939);
    // a `when` block around listeners joins their own condition
    let source = "var open = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) when q == 3 {\n    note(q)\n  }\n}\nfn go() {\n  emit done(3)\n  open = 1\n  emit done(2)\n  emit done(3)\n}\n";
    assert_eq!(run(source), 3);
}

#[test]
fn a_when_block_and_the_listeners_own_when_each_hold_the_event_back() {
    // the block's condition alone: `q == 3` holds, but `open` is still 0
    let source = "var open = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) when q == 3 {\n    note(q)\n  }\n}\nfn go() {\n  emit done(3)\n}\n";
    assert_eq!(run(source), 0, "the `when` block stops the listener on its own");
    // the listener's own condition alone: `open` is 1, but `q` is 2
    let source = "var open = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) when q == 3 {\n    note(q)\n  }\n}\nfn go() {\n  open = 1\n  emit done(2)\n}\n";
    assert_eq!(run(source), 0, "the listener's own `when` stops it on its own");
    // one after the other: `done(3)` arrives before `open` is 1, `done(2)` arrives with the wrong `q`
    let source = "var open = 0\nevent done(q: number)\nwhen open == 1 {\n  on done(q) when q == 3 {\n    note(q)\n  }\n}\nfn go() {\n  emit done(3)\n  open = 1\n  emit done(2)\n  emit done(3)\n}\n";
    assert_eq!(run(source), 3, "only the `emit` with both conditions holding is noted");
}

#[test]
fn a_return_or_a_failed_condition_ends_only_its_own_listener() {
    let source = "event done(q: number)\non done(q) {\n  note(1)\n  if q == 5 {\n    return\n  }\n  note(2)\n}\n\
                  on done(q) {\n  note(3)\n  key.held(left_alt)\n  note(4)\n}\non done(q) when key.held(left_alt) {\n  note(5)\n}\n\
                  on done(q) {\n  note(6)\n}\nfn go() {\n  emit done(5)\n  note(7)\n  emit done(0)\n  note(8)\n}\n";
    assert_eq!(run(source), 136_712_368);
}

#[test]
fn numbers_bools_objects_and_lists_arrive_as_they_were_given() {
    let source = "var troop.mark\nvar cells: list[3]\nevent done(q: number, good: bool, giver: troop, l: list)\n\
                  on done(q, good, giver, l) when good and q == 2.5 {\n  note(q * 2)\n  giver.mark = 6\n  l[1] = 7\n}\n\
                  on done(q, good, giver, l) when giver == troop.player {\n  note(giver.mark)\n  note(l[1])\n}\n\
                  fn go() {\n  emit done(2.5, true, troop.player, cells)\n  emit done(2.5, false, troop.player, cells)\n  note(troop.player.mark)\n}\n";
    assert_eq!(run(source), 567_676);
    // named values may come in any order
    let source = "event done(a: number, b: number)\non done(a, b) {\n  note(a)\n  note(b)\n}\nfn go() {\n  emit done(b = 2, a = 1)\n}\n";
    assert_eq!(run(source), 12);
}

#[test]
fn a_pos_travels_as_its_four_numbers() {
    let lowered = lower_ok(&[("m", "var x = 0\nevent seen(at: pos, n: number)\non seen(at, n) {\n  x = at.x\n}\non seen(at, n) {\n  x = at.y + n\n}\nfn go() {\n  emit seen(player.agent.position, 2)\n}\n")]);
    let event = ops_of(&lowered, "uw_m_seen");
    assert_eq!(event.iter().filter(|op| op.name == "store_script_param").count(), 5);
    let calls: Vec<&Op> = event.iter().filter(|op| op.name == "call_script").collect();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.args.len() == 6 && call.args[1..] == calls[0].args[1..]), "{calls:?}");
    // the second listener builds its own pos from the numbers, whatever the first one did to the registers
    assert_eq!(ops_of(&lowered, "uwon_m_seen_2").iter().filter(|op| op.name == "position_set_x").count(), 1);
}

#[test]
fn listeners_may_raise_other_events() {
    let source = "event done(q: number)\nevent paid(n: number)\non done(q) {\n  note(1)\n  emit paid(q)\n  note(2)\n}\non done(q) {\n  note(3)\n}\non paid(n) {\n  note(n)\n}\nfn go() {\n  emit done(8)\n}\n";
    assert_eq!(run(source), 1823);
}

#[test]
fn an_event_nobody_hears_is_valid() {
    let source = "event done(q: number)\nevent tick()\nfn next() -> number {\n  note(4)\n  return 1\n}\nfn go() {\n  emit done(next())\n  emit tick()\n  note(5)\n}\n";
    assert_eq!(run(source), 45, "the value is still worked out");
    let lowered = lower_ok(&[("m", "event done(q: number)\nfn go() {\n  emit done(1)\n}\n")]);
    assert!(ops_of(&lowered, "uw_m_done").is_empty());
}

#[test]
fn an_event_without_values_and_a_listener_without_names() {
    let source = "event tick()\nevent done(q: number)\non tick {\n  note(1)\n}\non tick() {\n  note(2)\n}\non done {\n  note(3)\n}\nfn go() {\n  emit tick()\n  emit done(9)\n}\n";
    assert_eq!(run(source), 123);
}

#[test]
fn a_flow_emits_between_its_waits() {
    let source = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n}}\nfn f(n: number) {{\n  emit done(n)\n  wait 1 second\n  for i in 0..2 {{\n    emit done(n + 1)\n    wait 1 second\n  }}\n  emit done(9)\n}}\nfn go() {{\n  start f(3)\n}}\n");
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    let mut seen = vec![machine.seen()];
    for _ in 0..4 {
        machine.frame(1000);
        seen.push(machine.seen());
    }
    assert_eq!(seen, [3, 34, 344, 3449, 3449]);
}

#[test]
fn a_listener_may_start_the_flow_that_raises_its_event_again() {
    // the flow is already running when the event comes back, so nothing goes round
    let source = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n  start f()\n}}\nfn f() {{\n  emit done(2)\n  wait 1 second\n  emit done(3)\n}}\nfn go() {{\n  emit done(1)\n}}\n");
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 12);
    machine.frame(1000);
    assert_eq!(machine.seen(), 123);
}

#[test]
fn an_emit_before_the_first_wait_without_a_cancel_stays_a_plain_max_one_start() {
    // the flow raises the event in front of its first `wait` and a listener starts it again: the start script
    // writes the run's state before its own steps, so the second start finds the copy running and is ignored
    let source = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n  start f()\n}}\nfn f() {{\n  emit done(2)\n  wait 1 second\n}}\nfn go() {{\n  emit done(1)\n}}\n");
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 12, "the flow's `emit` reaches the listener once more, then `start` is ignored");
    machine.frame(1000);
    assert_eq!(machine.seen(), 12, "nothing goes round: the flow ends after its wait");
}

#[test]
fn a_cancel_before_the_first_wait_makes_the_emit_loop_an_error() {
    // E-M1-08 through a flow: the flow clears its own running mark (`f.cancel_all()`) before its first `wait`
    // and raises the event that starts it again, so the second start is no longer ignored (`max 1`) and the
    // same steps run inside themselves, for ever
    let (file, line, message) = error_of(&[(
        "m",
        "var n = 0\nevent done(q: number)\non done(q) {\n  n = q\n  start f()\n}\nfn f() {\n  f.cancel_all()\n  emit done(2)\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n",
    )]);
    assert_eq!((file.as_str(), line), ("m", 8), "the `f.cancel_all()` that frees the place");
    assert!(message.contains("`f` calls itself forever"), "{message}");
    assert!(message.contains("`f.cancel_all()` clears the mark"), "{message}");
    // the cancel may sit in the listener instead: the way back is the same
    let (file, line, message) = error_of(&[(
        "m",
        "var n = 0\nevent done(q: number)\non done(q) {\n  n = q\n  f.cancel_all()\n  start f()\n}\nfn f() {\n  emit done(2)\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n",
    )]);
    assert_eq!((file.as_str(), line), ("m", 5), "the listener's `f.cancel_all()`");
    assert!(message.contains("`f` calls itself forever"), "{message}");
}

#[test]
fn a_cancel_and_a_start_before_the_first_wait_is_an_error() {
    // the plain form, with no event: `f.cancel_all(); start f()` among the flow's first steps runs the same
    // steps inside themselves, without ever reaching the `wait` that would end a turn
    let (file, line, message) = error_of(&[(
        "m",
        "var seen = 0\nfn f() {\n  f.cancel_all()\n  start f()\n  wait 1 second\n  seen += 1\n}\nfn go() {\n  start f()\n}\n",
    )]);
    assert_eq!((file.as_str(), line), ("m", 3));
    assert!(message.contains("`f` calls itself forever"), "{message}");
    assert!(message.contains("`start f()` that follows it"), "{message}");
    // the restart idiom puts both in a block that runs once, and after a `wait` the old run is not on the stack
    lower_ok(&[(
        "m",
        "var again = 1\nfn f() {\n  if again == 1 {\n    again = 0\n    f.cancel_all()\n    start f()\n  }\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n",
    )]);
    lower_ok(&[("m", "fn f() {\n  wait 1 second\n  f.cancel_all()\n  start f()\n}\nfn go() {\n  start f()\n}\n")]);
}

#[test]
fn an_emit_after_the_cancel_of_the_first_entry_is_no_loop() {
    // the guard is cleared only after the `emit`: the listener's `start` still finds the copy running, so the
    // order of the two lines is what makes the circle — and the flow ends at its cancelled `wait`
    let source = format!("{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n  start f()\n}}\nfn f() {{\n  emit done(2)\n  f.cancel_all()\n  wait 1 second\n}}\nfn go() {{\n  emit done(1)\n}}\n");
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 12);
    machine.frame(1000);
    assert_eq!(machine.seen(), 12, "the flow was cancelled before its wait, so nothing follows it");
}

#[test]
fn a_restart_after_the_first_wait_or_behind_a_guard_is_no_error() {
    // the documented restart idiom: cancel and start after a `wait`, where the old run is not on the stack
    lower_ok(&[("m", "event done()\nfn f() {\n  wait 1 second\n  f.cancel_all()\n  start f()\n}\nfn go() {\n  start f()\n}\n")]);
    // a guarded restart before the first `wait`: the second entry skips it (`again`), so it stays bounded
    lower_ok(&[(
        "m",
        "var again = 1\nevent tick()\nfn f() {\n  if again == 1 {\n    again = 0\n    f.cancel_all()\n    start f()\n  }\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n",
    )]);
    // a flow that clears another flow's run and then raises its event is no circle of its own
    lower_ok(&[(
        "m",
        "event done()\nfn g() {\n  wait 1 second\n}\nfn f() {\n  g.cancel_all()\n  emit done()\n  wait 1 second\n}\nfn go() {\n  start f()\n}\n",
    )]);
}

#[test]
fn emit_works_wherever_statements_do() {
    let lowered = lower_ok(&[(
        "m",
        "event done(q: number)\non game.start {\n  emit done(1)\n}\non key.pressed(q) {\n  emit done(2)\n}\non mission.agent_hit(a: agent) {\n  emit done(3)\n}\n\
         every 1 hour {\n  emit done(4)\n}\nevery frame {\n  emit done(5)\n}\nextend menu.camp {\n  option raise \"Raise\" {\n    emit done(6)\n  }\n}\n\
         fn later() {\n  after 1 hour {\n    emit done(7)\n  }\n}\ninline fn now(n: number) {\n  emit done(n)\n}\nfn go() {\n  now(8)\n}\n",
    )]);
    let dump = format!("{lowered:?}");
    assert_eq!(dump.matches("Name(\"script_uw_m_done\")").count(), 8, "{dump}");
}

#[test]
fn a_listener_keeps_the_library_functions_it_calls() {
    let source = "event done(q: number)\non done(q) {\n  note(math.clamp(q, 0, 5))\n}\nfn go() {\n  emit done(8)\n}\n";
    assert_eq!(run(source), 5);
}

#[test]
fn a_text_does_not_live_across_an_emit() {
    // the listeners reuse the string registers, as any called function does
    let call = lower_err(&[("m", "fn done() {\n  let a = 1\n}\nfn go() {\n  let t = \"Hello\"\n  done()\n  display.message(t)\n}\n")]);
    let emit = lower_err(&[("m", "event done()\nfn go() {\n  let t = \"Hello\"\n  emit done()\n  display.message(t)\n}\n")]);
    assert_eq!(call, emit);
    assert!(emit.contains("made before a function call"), "{emit}");
}

#[test]
fn a_when_condition_must_not_emit() {
    let (_, line, message) = error_of(&[(
        "m",
        "var n = 0\nevent done(q: number)\nfn check() -> bool {\n  emit done(1)\n  return true\n}\non key.pressed(q) when check() {\n  n = 1\n}\n",
    )]);
    assert_eq!(line, 7);
    assert!(message.contains("must only read") && message.contains("emits the event `m.done`"), "{message}");
    // a listener's own `when` is checked too
    let message = lower_err(&[("m", "var n = 0\nevent done(q: number)\nfn change() -> bool {\n  n = 1\n  return true\n}\non done(q) when change() {\n  n = 2\n}\n")]);
    assert!(message.contains("the `when` condition of `on done` must only read"), "{message}");
}

#[test]
fn engine_events_stay_the_engines() {
    // a file called `game` with an event `start`: `on game.start` is still the engine's
    let lowered = lower_ok(&[("game", "event start()\n"), ("m", "var n = 0\non game.start {\n  n = 1\n}\n")]);
    assert!(ops_of(&lowered, "uw_game_start").is_empty());
    let message = lower_err(&[("m", "var n = 0\non mission.agent_hit(a: agent, b: agent) {\n  n = 1\n}\n")]);
    assert!(message.contains("binds one name"), "{message}");
}

#[test]
fn unknown_events_name_the_closest_one() {
    let message = lower_err(&[("m", "event quest_done(q: number)\nfn go() {\n  emit quest_dne(1)\n}\n")]);
    assert!(message.contains("there is no event `quest_dne`") && message.contains("did you mean `emit quest_done`?"), "{message}");
    let message = lower_err(&[("m", "event quest_done(q: number)\n"), ("b", "var n = 0\non quest_done(q) {\n  n = q\n}\n")]);
    assert!(message.contains("did you mean `on m.quest_done`?"), "{message}");
    let message = lower_err(&[("m", "var n = 0\non sunrise {\n  n = 1\n}\n")]);
    assert!(message.contains("`event sunrise(…)`") && message.contains("`on game.…`"), "{message}");
    let message = lower_err(&[("m", "fn f() {\n}\nfn go() {\n  emit f()\n}\n")]);
    assert!(message.contains("`f` is a function, not an event"), "{message}");
    let message = lower_err(&[("m", "event done(q: number)\nfn go() {\n  done(1)\n}\n")]);
    assert!(message.contains("write `emit done(…)`"), "{message}");
}

#[test]
fn values_are_checked_like_a_functions() {
    let emit = |line: &str| lower_err(&[("m", &format!("event done(q: number, ok: bool, giver: troop)\nfn go(a: agent) {{\n  emit {line}\n}}\n"))]);
    let message = emit("done(3)");
    assert!(message.contains("takes 3 value(s) (q, ok, giver), but this `emit` gives 1"), "{message}");
    let message = emit("done(3, 1, troop.player)");
    assert!(message.contains("parameter 'ok' of 'done' is a bool"), "{message}");
    let message = emit("done(3, true, a)");
    assert!(message.contains("'done' takes a troop for 'giver', but this is a agent"), "{message}");
    let on = |head: &str| lower_err(&[("m", &format!("var n = 0\nevent done(q: number, giver: troop)\non {head} {{\n  n = 1\n}}\n"))]);
    let message = on("done(q)");
    assert!(message.contains("gives 2 value(s), but 1 name(s)") && message.contains("`on done(q, giver)`"), "{message}");
    let message = on("done(q, g: agent)");
    assert!(message.contains("'g' is a troop here"), "{message}");
    let message = on("done(q, q)");
    assert!(message.contains("'q' is written twice"), "{message}");
    lower_ok(&[("m", "var n = 0\nevent done(q: number, giver: troop)\non done(q: number, g: troop) {\n  n = q\n}\n")]);
}

#[test]
fn declarations_are_checked() {
    let (_, line, message) = error_of(&[("m", "event done(q: number)\nevent done(q: number)\n")]);
    assert!(line == 2 && message.contains("declared twice (the first one is on line 1)"), "{message}");
    let message = lower_err(&[("m", "event done(q: number)\nfn done() {\n}\n")]);
    assert!(message.contains("already a function of this file"), "{message}");
    let message = lower_err(&[("m", "event done(t: text)\n")]);
    assert!(message.contains("an event cannot carry a text") && message.contains("`var`"), "{message}");
    let message = lower_err(&[("m", "event done(q: dragon)\n")]);
    assert!(message.contains("'dragon' is not a type"), "{message}");
    let message = lower_err(&[("m", "event done(a: pos, b: pos, c: pos, d: pos)\n")]);
    assert!(message.contains("has 16 values"), "{message}");
    let message = lower_err(&[("m", "event done(a: number, a: number)\n")]);
    assert!(message.contains("two values called 'a'"), "{message}");
    for (source, wanted) in [("event done(q: number = 1)\n", "no default"), ("event done(q: number) -> number\n", "gives nothing back")] {
        let errors = uw_core::parse("m", "features/m.uw", source).expect_err("an error");
        assert!(errors[0].message.contains(wanted), "{errors:?}");
    }
}

#[test]
fn an_event_raised_from_its_own_listener_is_an_error() {
    // E-M1-08, directly
    let (file, line, message) = error_of(&[("m", "var n = 0\nevent done(q: number)\non done(q) {\n  n = q\n  emit done(q + 1)\n}\n")]);
    assert_eq!((file.as_str(), line), ("m", 5));
    assert!(message.contains("`emit done` inside a listener of `done` would call itself forever"), "{message}");
    // through a function of another file, behind an `if`
    let (file, line, message) = error_of(&[
        ("m", "event done(q: number)\non done(q) {\n  if q < 5 {\n    b.next(q)\n  }\n}\n"),
        ("b", "fn next(q: number) {\n  emit m.done(q + 1)\n}\n"),
    ]);
    assert_eq!((file.as_str(), line), ("b", 2));
    assert!(message.contains("(m.done -> b.next -> m.done)"), "{message}");
    // through another event: one circle, one error
    let (_, line, message) = error_of(&[("m", "event ping()\nevent pong()\non ping {\n  emit pong()\n}\non pong {\n  emit ping()\n}\n")]);
    assert_eq!(line, 7);
    assert!(message.contains("(m.ping -> m.pong -> m.ping)"), "{message}");
    // through a condition's function, which is called as its `cf_` copy
    let (_, line, _) = error_of(&[("m", "event done()\nfn check() -> bool {\n  emit done()\n  return true\n}\non done {\n  if check() {\n    return\n  }\n}\n")]);
    assert_eq!(line, 3);
    // raised later, it is no circle
    lower_ok(&[("m", "event done()\non done {\n  after 1 hour {\n    emit done()\n  }\n}\n")]);
}

// ---- a listener that waits: an unnamed flow, `max 1` (D5k-b, DIL_V1 §11) --------------------------

#[test]
fn a_waiting_listener_resumes_after_its_wait_and_drops_a_second_emit_while_it_runs() {
    // `max 1` written: the second `emit` finds the copy running (its state is not 0) and is dropped;
    // after the `wait` the first copy notes 9, and a later `emit` starts it again.
    let source = format!(
        "{NOTE}event done(q: number)\non done(q) max 1 {{\n  note(q)\n  wait 1 second\n  note(9)\n}}\n\
         fn go() {{\n  emit done(3)\n  emit done(4)\n}}\n"
    );
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 3, "the entry steps run at the emit; the second emit is dropped (`max 1`)");
    machine.frame(1000);
    assert_eq!(machine.seen(), 39, "the copy resumes after its wait");
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 393, "finished, the listener starts again");
    machine.frame(1000);
    assert_eq!(machine.seen(), 3939);
    // no `max` written: the same unnamed flow (`max 1` by default, DIL_V1 §11)
    let source = format!(
        "{NOTE}event done(q: number)\non done(q) {{\n  note(q)\n  wait 1 second\n  note(9)\n}}\n\
         fn go() {{\n  emit done(3)\n  emit done(4)\n}}\n"
    );
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 3);
    machine.frame(1000);
    assert_eq!(machine.seen(), 39);
}

#[test]
fn a_waiting_listener_with_max_two_runs_two_copies() {
    // D3k-b: `max 2` on a waiting listener is a two-copy unnamed flow: two emits start two
    // copies, the third finds both busy and is dropped, and both resume after the wait.
    let source = format!(
        "{NOTE}event done(q: number)\non done(q) max 2 {{\n  note(q)\n  wait 1 second\n  note(9)\n}}\n\
         fn go() {{\n  emit done(3)\n  emit done(4)\n  emit done(5)\n}}\n"
    );
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 34, "two copies started, the third emit dropped");
    machine.frame(1000);
    assert_eq!(machine.seen(), 3499, "both copies resumed after their wait");
}

#[test]
fn a_waiting_listeners_when_is_tested_before_the_running_mark_is_taken() {
    // `done(4)` fails the `when`, so it does not start (and does not burn the one copy); `done(3)` starts it.
    let source = format!(
        "{NOTE}event done(q: number)\non done(q) when q == 3 max 1 {{\n  note(q)\n  wait 1 second\n  note(9)\n}}\n\
         fn go() {{\n  emit done(4)\n  emit done(3)\n}}\n"
    );
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 3);
    machine.frame(1000);
    assert_eq!(machine.seen(), 39);
    // `max` before the `when` is the same listener
    let source = source.replace("when q == 3 max 1", "max 1 when q == 3");
    let mut machine = Machine::new(&[("m", &source)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 3);
    machine.frame(1000);
    assert_eq!(machine.seen(), 39);
}

#[test]
fn a_listeners_max_is_checked_like_an_fns() {
    let on = |head: &str, body: &str| lower_err(&[("m", &format!("event done(q: number)\non {head} {{\n{body}}}\n"))]);
    let waiting = "  wait 1 second\n";
    let message = on("done(q) max 0", waiting);
    assert!(
        message.contains("`max 0`")
            && message.contains("at most 255 copies")
            && message.contains("at least 1")
            && message.contains("help:"),
        "{message}"
    );
    let message = on("done(q) max 256", waiting);
    assert!(
        message.contains("`max 256`")
            && message.contains("at most 255 copies")
            && message.contains("help:"),
        "{message}"
    );
    let message = on("done(q) max q", waiting);
    assert!(message.contains("`max` takes a whole number") && message.contains("help:"), "{message}");
    let message = on("done(q) max 1.5", waiting);
    assert!(message.contains("`max` takes a whole number") && message.contains("help:"), "{message}");
    // D3k-b: a listener with `max 2` and a `wait` lowers (one global set per copy).
    lower_ok(&[("m", "event done(q: number)\non done(q) max 2 {\n  wait 1 second\n}\n")]);
    // without a `wait` there is no second copy to limit: an error, as on an `fn`
    let message = on("done(q) max 1", "  note(q)\n");
    assert!(message.contains("has no `wait`"), "{message}");
    // an `fn`'s own `max` is unchanged
    let message = lower_err(&[("m", "fn f() max 1 {\n}\n")]);
    assert!(message.contains("has no `wait`"), "{message}");
    lower_ok(&[("m", "fn f() max 2 {\n  wait 1 second\n}\n")]);
    // an engine listener cannot wait, so it takes no `max`
    let message = lower_err(&[("m", "var n = 0\non mission.agent_hit(a: agent) max 1 {\n  n = 1\n}\n")]);
    assert!(message.contains("takes no `max`") || message.contains("is for a listener of an event of your own"), "{message}");
    // `max` twice is a parse error
    let errors = uw_core::parse("m", "features/m.uw", "event done(q: number)\non done(q) max 1 when true max 1 {\n  wait 1 second\n}\n").expect_err("an error");
    assert!(errors.iter().any(|e| e.message.contains("`max` is written twice")), "{errors:?}");
    // a screen event takes no `max` either
    let errors = uw_core::parse("m", "features/m.uw", "screen s {\n  on load max 1 {\n  }\n}\n").expect_err("an error");
    assert!(errors.iter().any(|e| e.message.contains("takes no `max`")), "{errors:?}");
}

#[test]
fn missing_condition_or_count_after_when_and_max_gives_plain_errors_with_help() {
    let parse_errors = |source: &str| {
        uw_core::parse("m", "features/m.uw", source)
            .expect_err("a parse error")
            .into_iter()
            .map(|error| error.message)
            .collect::<Vec<_>>()
            .join("\n")
    };
    // `max` without its count, before and after `when`
    for source in [
        "event done(q: number)\non done(q) max {\n  wait 1 second\n}\n",
        "event done(q: number)\non done(q) max 2 when q == 3 max {\n  wait 1 second\n}\n",
    ] {
        let message = parse_errors(source);
        assert!(message.contains("`max` on a listener needs a count after it"), "{message}");
        assert!(message.contains("1 to 255") && message.contains("help:"), "{message}");
    }
    // `when` without its condition on a listener, before and after `max`
    for source in [
        "event done(q: number)\non done(q) when {\n  wait 1 second\n}\n",
        "event done(q: number)\non done(q) max 1 when\n{\n  wait 1 second\n}\n",
    ] {
        let message = parse_errors(source);
        assert!(message.contains("`when` on a listener needs a condition after it"), "{message}");
        assert!(message.contains("q == 3") && message.contains("help:"), "{message}");
    }
    // `wait <event> when` with no condition after `when`
    for source in [
        "event done(q: number)\nfn f() {\n  wait done(q) when\n}\n",
        "event done(q: number)\nfn f() {\n  wait done(q) when }\n}\n",
    ] {
        let message = parse_errors(source);
        assert!(message.contains("`wait done(..) when` needs a condition after `when`"), "{message}");
        assert!(message.contains("wait done(q) when q == 3") && message.contains("help:"), "{message}");
    }
}

#[test]
fn a_waiting_listener_of_another_files_event_is_a_flow_of_the_listeners_file() {
    // The unnamed flow's body is lowered in the listener's file, not in the event's file: a
    // waiting listener (with `max N`) of another file's event must find its synthetic flow.
    let event = format!("{NOTE}event done(q: number)\nfn go() {{\n  emit done(3)\n  emit done(4)\n  emit done(5)\n}}\n");
    let listener = "import m\non m.done(q) max 2 {\n  m.note(q)\n  wait 1 second\n  m.note(9)\n}\n";
    let mut machine = Machine::new(&[("b", listener), ("m", &event)]);
    machine.call("uw_m_go", &[]);
    assert_eq!(machine.seen(), 34, "two copies start across files; the third emit is dropped");
    machine.frame(1000);
    assert_eq!(machine.seen(), 3499, "both copies resume after their wait");
}
