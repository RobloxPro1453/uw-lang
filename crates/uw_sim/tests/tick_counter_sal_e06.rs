//! SAL-E06 (M6 tick report): the simulator's step counter against a static bound.
//!
//! Each fixture is an op list in the exact shape `lower` writes for a tick body
//! (a filtered `for` over a literal range, a `call_script` into a helper, the
//! break idiom's local bound). The bound is derived statically from the op list
//! by the walker in this file -- sequential ops once, every `try` branch counted,
//! a literal range loop multiplied by its possible turns, callees resolved in
//! the registered scripts -- applying the same rules as the compiler-side
//! `sal_e06_static_tick_bound` (`crates/uw_core/src/lower/time.rs`), which this
//! crate cannot import. The counter is `Vm.steps`, measured by running the
//! fixture. A bound that is not `>=` the measured counter is a wrong bound;
//! `None` means no finite static bound follows from the ops alone.

use std::collections::{BTreeMap, BTreeSet};

use uw_sim::{Arg, Op, Vm};

fn sal_e06_local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn sal_e06_global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn sal_e06_op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

/// The fixture's helper script: two ops, called once per tick.
fn sal_e06_helper() -> Vec<Op> {
    vec![
        sal_e06_op("val_add", vec![sal_e06_global("acc"), Arg::Int(500)]),
        sal_e06_op("assign", vec![Arg::Reg(0), Arg::Int(1)]),
    ]
}

/// A tick body in lowering shape: seed the accumulator, walk `0..4` keeping the
/// turns above 1000, then call the helper. `upper` is the loop bound as written.
fn sal_e06_fixture(upper: Arg) -> Vec<Op> {
    vec![
        sal_e06_op("assign", vec![sal_e06_global("acc"), Arg::Int(0)]),
        sal_e06_op("try_for_range", vec![sal_e06_local("i_n"), Arg::Int(0), upper]),
        sal_e06_op("store_mul", vec![sal_e06_local("i"), sal_e06_local("i_n"), Arg::Int(1000)]),
        Op::new("try_begin", vec![]),
        sal_e06_op("gt", vec![sal_e06_local("i"), Arg::Int(1000)]),
        sal_e06_op("val_add", vec![sal_e06_global("acc"), sal_e06_local("i")]),
        Op::new("try_end", vec![]),
        Op::new("try_end", vec![]),
        sal_e06_op("call_script", vec![Arg::Name("script_helper".into())]),
    ]
}

/// Static bound of one region, stopping at its closing `else_try`/`try_end`.
fn sal_e06_walk(
    ops: &[Op],
    pos: &mut usize,
    scripts: &BTreeMap<String, &[Op]>,
    active: &mut BTreeSet<String>,
) -> Option<u64> {
    let mut total: u64 = 0;
    while *pos < ops.len() {
        let op = &ops[*pos];
        match op.name.as_str() {
            "else_try" | "try_end" => break,
            "try_begin" => {
                *pos += 1;
                total = total.checked_add(1)?;
                loop {
                    total = total.checked_add(sal_e06_walk(ops, pos, scripts, active)?)?;
                    match ops.get(*pos).map(|o| o.name.as_str()) {
                        Some("else_try") => {
                            *pos += 1;
                            total = total.checked_add(1)?;
                        }
                        Some("try_end") => {
                            *pos += 1;
                            total = total.checked_add(1)?;
                            break;
                        }
                        _ => return None,
                    }
                }
            }
            "try_for_range" | "try_for_range_backwards" => {
                let (lo, hi) = match (op.args.get(1), op.args.get(2)) {
                    (Some(Arg::Int(lo)), Some(Arg::Int(hi))) => (*lo, *hi),
                    _ => return None, // dynamic bound: not derivable from the ops
                };
                let trips = u64::try_from((hi as i128 - lo as i128).max(0)).ok()?;
                *pos += 1;
                total = total.checked_add(1)?;
                let body = sal_e06_walk(ops, pos, scripts, active)?;
                if ops.get(*pos).map(|o| o.name.as_str()) != Some("try_end") {
                    return None;
                }
                *pos += 1;
                total = total.checked_add(trips.checked_mul(body.checked_add(1)?)?)?;
            }
            "call_script" => {
                *pos += 1;
                total = total.checked_add(1)?;
                let Arg::Name(target) = op.args.first()? else { return None };
                let bare = target.strip_prefix("script_").unwrap_or(target);
                let body = scripts.get(bare)?;
                if !active.insert(bare.to_owned()) {
                    return None; // recursive call
                }
                let mut at = 0;
                let inner = sal_e06_walk(body, &mut at, scripts, active);
                active.remove(bare);
                total = total.checked_add(inner?)?;
                if at != body.len() {
                    return None;
                }
            }
            other if other.starts_with("try_for_") => return None, // entity loop
            _ => {
                *pos += 1;
                total = total.checked_add(1)?;
            }
        }
    }
    Some(total)
}

/// The static upper bound of one whole run of `ops`, callees resolved in `scripts`.
fn sal_e06_static_bound(ops: &[Op], scripts: &BTreeMap<String, &[Op]>) -> Option<u64> {
    let mut pos = 0;
    let bound = sal_e06_walk(ops, &mut pos, scripts, &mut BTreeSet::new())?;
    (pos == ops.len()).then_some(bound)
}

#[test]
fn sal_e06_measured_counter_stays_within_the_static_bound() {
    let ops = sal_e06_fixture(Arg::Int(4));
    let helper = sal_e06_helper();
    let scripts: BTreeMap<String, &[Op]> = BTreeMap::from([("helper".to_owned(), helper.as_slice())]);

    // Statically: 1 seed + 1 loop header + 4 turns * (5 body ops + loop try_end)
    // + 1 call + 2 helper ops = 29. Counting the loop body once (the old tick
    // report's rule) would claim only 9 -- the length of the op list.
    let bound = sal_e06_static_bound(&ops, &scripts).expect("a literal range is bounded");
    assert_eq!(bound, 29, "the bound is derived from the ops, turn by turn");

    let mut vm = Vm::new();
    vm.add_script("helper", helper);
    assert!(vm.run_ops(&ops).expect("the fixture runs cleanly"));
    let measured = vm.steps as u64;

    // Hand-counted run: seed(1) + header(1) + turns of 4, 4, 6, 6 ops (a failed
    // `gt` skips the try block's body and its try_end, but the loop's own try_end
    // still runs to advance the loop) + call/helper(3) = 25.
    assert_eq!(measured, 25, "the simulator's counter, op by op");
    assert!(measured <= bound, "measured {measured} exceeds the static bound {bound}");
    assert!(
        (ops.len() as u64) < measured,
        "the loop-once count ({}) undercounts the real run ({measured})",
        ops.len()
    );
    assert_eq!(vm.global("acc"), 5_500, "2000 + 3000 kept, +500 from the helper");
}

#[test]
fn sal_e06_dynamic_bound_is_honestly_unbounded_statically() {
    // The break/`while` idiom as `lower` writes it: the end sits in a local the
    // body may lower (or a `while` may raise), so the op list alone proves no
    // finite bound -- even though this run terminates after the same 4 turns.
    let mut ops = sal_e06_fixture(sal_e06_local("end"));
    ops.insert(0, sal_e06_op("assign", vec![sal_e06_local("end"), Arg::Int(4)]));
    let helper = sal_e06_helper();
    let scripts: BTreeMap<String, &[Op]> = BTreeMap::from([("helper".to_owned(), helper.as_slice())]);
    assert_eq!(sal_e06_static_bound(&ops, &scripts), None);

    let mut vm = Vm::new();
    vm.add_script("helper", helper);
    assert!(vm.run_ops(&ops).expect("the fixture still runs cleanly"));
    assert_eq!(vm.global("acc"), 5_500, "the run is finite; only the static proof is not");
    assert_eq!(vm.steps, 26, "one more op than the literal fixture: the seed assign");
}

#[test]
fn sal_e06_entity_loop_has_no_static_bound() {
    let mut ops = sal_e06_fixture(Arg::Int(4));
    ops[1] = sal_e06_op("try_for_agents", vec![sal_e06_local("i_n")]);
    let helper = sal_e06_helper();
    let scripts: BTreeMap<String, &[Op]> = BTreeMap::from([("helper".to_owned(), helper.as_slice())]);
    assert_eq!(
        sal_e06_static_bound(&ops, &scripts),
        None,
        "the agent count is host state, not in the op list"
    );
}
