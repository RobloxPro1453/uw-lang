//! Time (CORE-v0 §4 "Time", §5.1): the two hidden dispatchers and the tick cost report.
//!
//! Every `every`/`after` block and every continuous block (`while`) of every feature ends up in one of two
//! generated scripts, so the number of hidden triggers never grows with the mod §3):
//!
//! - game clock: ONE simple trigger every game hour calls `script_uw_game_clock`, which reads
//!   `store_current_hours` once and runs each block that is due;
//! - mission clock: ONE mission trigger every frame calls `script_uw_mission_frame`, which measures the
//!   frame's milliseconds, adds them to the saved clock `$uw_clock_ms` and runs the due timed blocks and
//!   every continuous block; ONE `ti_before_mission_start` trigger marks the first frame of a mission.
//!
//! An `every` block keeps its next due time in a global (`$uw_<feature>_every<k>`, 0 = not scheduled
//! yet): the first run is placed at a phase so blocks of the same cadence do not all fall on one tick.
//! An `after` keeps its due time in a global as well (0 = nothing pending; `cancel` writes 0).

use std::collections::BTreeMap;

use crate::ast::Clock;
use crate::{Arg, Lowered, MissionTarget, MissionTrigger, Op, ScheduleKind, Scheduled, SimpleTrigger, TriggerWhen};

/// The game-clock dispatcher script (without the `script_` prefix).
pub const GAME_CLOCK: &str = "uw_game_clock";
/// The mission-clock dispatcher script.
pub const MISSION_FRAME: &str = "uw_mission_frame";
/// Milliseconds spent in missions since the game started; saved with the game, never reset.
pub const CLOCK_MS: &str = "$uw_clock_ms";
/// Mission timer at the previous frame; -1 on the first frame of a mission.
pub const FRAME_LAST: &str = "$uw_frame_last";
/// Whether the player is in a mission right now (D3k-c): the mission dispatcher writes 1 every
/// frame (in `flow_dispatch`'s frame part, so a mod without mission-bound flows keeps its
/// dispatcher byte-identical) and the map stepper clears it after cancelling mission-bound
/// flows. Like the other `$uw_` globals it needs no declaration here: staging appends it to
/// `variables.txt` by first use.
pub const IN_MISSION: &str = "$uw_in_mission";
/// Milliseconds since the previous frame, inside `script_uw_mission_frame`.
pub const FRAME_MS: &str = ":uw_frame_ms";
/// Current hour, inside `script_uw_game_clock`.
const NOW_HOURS: &str = ":uw_now";
/// Mission timer this frame, inside `script_uw_mission_frame`.
const NOW_TIMER: &str = ":uw_timer";
/// A frame longer than this (a loading pause, a hitch) counts as this long, so a stall never fires a
/// burst of catch-up work.
pub const MAX_FRAME_MS: i64 = 1_000;

/// What a timed block is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TimedKind {
    /// `every`: period in clock ticks (hours or milliseconds).
    Every { period: i64 },
    /// `after`: runs once when its due time comes.
    After,
}

/// One `every`/`after` block waiting for its dispatcher.
#[derive(Debug, Clone)]
pub(crate) struct Timed {
    pub clock: Clock,
    pub kind: TimedKind,
    /// The global holding the next due time.
    pub global: String,
    pub body: Vec<Op>,
    pub file: String,
    pub line: u32,
    /// `every 6 hours`, `after 3 days as truce_end`.
    pub what: String,
}

/// One continuous block (`while`) of the mission dispatcher, for the report.
#[derive(Debug, Clone)]
pub(crate) struct FrameItem {
    pub file: String,
    pub line: u32,
    pub what: String,
    pub ops: usize,
}

/// The dispatchers are built from a finished `Lowered` alone (`build` below): no atlas and no span is
/// reachable on this path, so the name gets the shared `lt`/`neq`/`le` normalization and nothing more (F9).
fn op(name: &str, args: Vec<Arg>) -> Op {
    let (name, neg) = super::normalize_op_name(name, false);
    Op { name, args, neg, this_or_next: false }
}

/// The first-run offset of each timed block: the `every` blocks of one clock and cadence are spread
/// evenly over the period (three `every 24 hours` → hours 0, 8, 16). `after` blocks get 0.
pub(crate) fn phases(timed: &[Timed]) -> Vec<i64> {
    let mut groups: BTreeMap<(Clock, i64), Vec<usize>> = BTreeMap::new();
    for (index, block) in timed.iter().enumerate() {
        if let TimedKind::Every { period } = block.kind {
            groups.entry((block.clock, period)).or_default().push(index);
        }
    }
    let mut phases = vec![0; timed.len()];
    for ((_, period), members) in groups {
        let count = members.len() as i64;
        for (position, index) in members.into_iter().enumerate() {
            phases[index] = position as i64 * period / count;
        }
    }
    phases
}

/// The dispatcher's operations for one timed block, reading the clock from `now`.
pub(crate) fn timed_ops(block: &Timed, phase: i64, now: &Arg) -> Vec<Op> {
    let due = Arg::Global(block.global.clone());
    let mut ops = Vec::new();
    match block.kind {
        TimedKind::Every { period } => {
            // Not scheduled yet (a new game, or an old save that did not have this block): first run at
            // now + phase.
            ops.push(op("try_begin", vec![]));
            ops.push(op("eq", vec![due.clone(), Arg::Int(0)]));
            ops.push(op("store_add", vec![due.clone(), now.clone(), Arg::Int(phase)]));
            ops.push(op("try_end", vec![]));
            ops.push(op("try_begin", vec![]));
            ops.push(op("ge", vec![now.clone(), due.clone()]));
            // Next run one period from now, not from the missed due time: a long pause never fires a
            // burst of catch-up runs.
            ops.push(op("store_add", vec![due, now.clone(), Arg::Int(period)]));
        }
        TimedKind::After => {
            ops.push(op("try_begin", vec![]));
            ops.push(op("gt", vec![due.clone(), Arg::Int(0)]));
            ops.push(op("ge", vec![now.clone(), due.clone()]));
            ops.push(op("assign", vec![due, Arg::Int(0)]));
        }
    }
    ops.extend(block.body.iter().cloned());
    ops.push(op("try_end", vec![]));
    ops
}

/// Writes the dispatchers into `lowered`: scripts, the hidden triggers and the schedule for the report.
/// `mission_start_cancel` holds the D3k-c cancellation ops of every mission-bound flow copy (state and
/// pending `due` cleared); they run at `ti_before_mission_start`, before the new mission's first frame.
pub(crate) fn build(
    lowered: &mut Lowered,
    timed: &[Timed],
    frame: Vec<Op>,
    frame_items: &[FrameItem],
    mission_clock: bool,
    mission_start_cancel: &[Op],
) {
    let phases = phases(timed);
    let game_now = Arg::Local(NOW_HOURS.to_owned());
    let mission_now = Arg::Global(CLOCK_MS.to_owned());

    // Game clock.
    let mut game = vec![op("store_current_hours", vec![game_now.clone()])];
    for (block, phase) in timed.iter().zip(&phases).filter(|(block, _)| block.clock == Clock::Game) {
        let ops = timed_ops(block, *phase, &game_now);
        lowered.schedule.push(scheduled(block, *phase, ops.len()));
        game.extend(ops);
    }
    if game.len() > 1 {
        lowered.scripts.push((GAME_CLOCK.to_owned(), game));
        lowered.simple_triggers.push(SimpleTrigger {
            interval: 1.0,
            event: None,
            body: vec![op("call_script", vec![Arg::Name(format!("script_{GAME_CLOCK}"))])],
        });
    }

    // Mission clock.
    let elapsed = Arg::Local(FRAME_MS.to_owned());
    let timer = Arg::Local(NOW_TIMER.to_owned());
    let last = Arg::Global(FRAME_LAST.to_owned());
    let mut mission = vec![
        op("store_mission_timer_c_msec", vec![timer.clone()]),
        op("assign", vec![elapsed.clone(), Arg::Int(0)]),
        op("try_begin", vec![]),
        op("ge", vec![last.clone(), Arg::Int(0)]),
        op("store_sub", vec![elapsed.clone(), timer.clone(), last.clone()]),
        // `val_clamp`'s upper bound is exclusive (header_operations).
        op("val_clamp", vec![elapsed.clone(), Arg::Int(0), Arg::Int(MAX_FRAME_MS + 1)]),
        op("try_end", vec![]),
        op("assign", vec![last.clone(), timer]),
    ];
    // The saved clock moves only when something reads it (`mission.time` or a timed block).
    if mission_clock || timed.iter().any(|block| block.clock == Clock::Mission) {
        mission.push(op("val_add", vec![mission_now.clone(), elapsed]));
    }
    let header = mission.len();
    for (block, phase) in timed.iter().zip(&phases).filter(|(block, _)| block.clock == Clock::Mission) {
        let ops = timed_ops(block, *phase, &mission_now);
        lowered.schedule.push(scheduled(block, *phase, ops.len()));
        mission.extend(ops);
    }
    for item in frame_items {
        lowered.schedule.push(Scheduled {
            file: item.file.clone(),
            line: item.line,
            clock: Clock::Mission,
            what: item.what.clone(),
            kind: ScheduleKind::Continuous,
            phase: 0,
            ops: item.ops,
        });
    }
    mission.extend(frame);
    if mission.len() > header || mission_clock {
        lowered.scripts.push((MISSION_FRAME.to_owned(), mission));
        lowered.mission_triggers.push(MissionTrigger {
            when: TriggerWhen::Interval(0.0),
            conditions: Vec::new(),
            body: vec![op("call_script", vec![Arg::Name(format!("script_{MISSION_FRAME}"))])],
            target: MissionTarget::WithPlayer,
        });
        let mut before_start = mission_start_cancel.to_vec();
        before_start.push(op("assign", vec![last, Arg::Int(-1)]));
        lowered.mission_triggers.push(MissionTrigger {
            when: TriggerWhen::Event("ti_before_mission_start".to_owned()),
            conditions: Vec::new(),
            body: before_start,
            target: MissionTarget::WithPlayer,
        });
    }
}

fn scheduled(block: &Timed, phase: i64, ops: usize) -> Scheduled {
    Scheduled {
        file: block.file.clone(),
        line: block.line,
        clock: block.clock,
        what: block.what.clone(),
        kind: match block.kind {
            TimedKind::Every { period } => ScheduleKind::Every { period },
            TimedKind::After => ScheduleKind::After,
        },
        phase,
        ops,
    }
}

/// Operations a block costs on a tick where it is not due (the checks before its body).
fn idle_cost(entry: &Scheduled) -> usize {
    match entry.kind {
        ScheduleKind::Every { .. } => 6, // try_begin eq try_end try_begin ge (fails) + the skipped try_end
        ScheduleKind::After => 3,        // try_begin gt/ge (fails) + the skipped try_end
        ScheduleKind::Continuous => entry.ops,
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The longest cycle the report walks through (one year of game hours).
const REPORT_CYCLE_CAP: i64 = 24 * 365;

/// The cost report §3): how many operations each scheduled block runs, and how
/// heavy the busiest tick of each clock gets. Counted statically: a loop's body counts once.
pub fn report(lowered: &Lowered) -> String {
    let mut out = String::new();
    let game: Vec<&Scheduled> = lowered.schedule.iter().filter(|s| s.clock == Clock::Game).collect();
    let mission: Vec<&Scheduled> = lowered.schedule.iter().filter(|s| s.clock == Clock::Mission).collect();
    if game.is_empty() && mission.is_empty() {
        return "No timed or continuous blocks: no hidden triggers.\n".to_owned();
    }
    if !game.is_empty() {
        out.push_str(&format!("Game clock: 1 hidden trigger every game hour (script_{GAME_CLOCK})\n"));
        for entry in &game {
            let when = match entry.kind {
                ScheduleKind::Every { .. } => format!("first run at hour +{}", entry.phase),
                _ => "once, when due".to_owned(),
            };
            out.push_str(&format!("  {}:{}  {}  ({when})  {} ops\n", entry.file, entry.line, entry.what, entry.ops));
        }
        let cycle = game
            .iter()
            .filter_map(|entry| match entry.kind {
                ScheduleKind::Every { period } => Some(period),
                _ => None,
            })
            .fold(1i64, |acc, period| (acc / gcd(acc, period)).saturating_mul(period))
            .min(REPORT_CYCLE_CAP);
        let mut busiest = (0usize, 0i64);
        let mut quietest = usize::MAX;
        for hour in 0..cycle {
            let mut cost = 2; // the trigger's call + store_current_hours
            for entry in &game {
                cost += match entry.kind {
                    ScheduleKind::Every { period } if (hour - entry.phase).rem_euclid(period) == 0 => entry.ops,
                    _ => idle_cost(entry),
                };
            }
            if cost > busiest.0 {
                busiest = (cost, hour);
            }
            quietest = quietest.min(cost);
        }
        out.push_str(&format!(
            "  busiest hour: {} ops (hour {} of a {cycle}-hour cycle); quietest hour: {quietest} ops\n",
            busiest.0, busiest.1
        ));
        if game.iter().any(|entry| entry.kind == ScheduleKind::After) {
            out.push_str("  an `after` adds its full cost on the hour it comes due\n");
        }
    }
    if !mission.is_empty() {
        out.push_str(&format!(
            "Mission clock: 1 hidden trigger every frame + 1 at mission start (script_{MISSION_FRAME})\n"
        ));
        let mut every_frame = 11; // the trigger's call + the frame-time header
        let mut worst = 11;
        for entry in &mission {
            let when = match entry.kind {
                ScheduleKind::Continuous => "every frame".to_owned(),
                ScheduleKind::After => "once, when due".to_owned(),
                ScheduleKind::Every { .. } => format!("first run at +{} ms", entry.phase),
            };
            out.push_str(&format!("  {}:{}  {}  ({when})  {} ops\n", entry.file, entry.line, entry.what, entry.ops));
            every_frame += idle_cost(entry);
            worst += entry.ops;
        }
        out.push_str(&format!(
            "  a usual frame: {every_frame} ops; worst frame (every timed block due at once): {worst} ops\n"
        ));
    }
    out.push_str("(counted statically: a loop's body counts as if it ran once — a floor, not a bound)\n");
    out.push_str(&sal_e06_tick_report(lowered));
    out
}

// --- SAL-E06 (M6 tick report): a sound static upper bound, beside `report` above ---
//
// `report` counts a loop body once, so its numbers are a floor, not a bound. The
// functions below derive an actual upper bound on the operations one tick of a
// dispatcher script can execute: sequential ops count once, a `try_begin` counts
// every branch (the run takes at most one, so this overestimates soundly), and a
// `try_for_range`/`try_for_range_backwards` with literal bounds counts its body
// once per possible turn. Anything the op list alone cannot bound -- a dynamic
// bound (the break/`while` idiom lowers a local, the flow stepper re-arms one),
// an entity loop (`try_for_agents` & kin), an unresolved or recursive
// `call_script`, or an unbalanced block -- yields `None`: no finite static bound
// is claimed rather than a wrong one. The integrator wires these into `report`.

/// SAL-E06: the static upper bound on executed ops for one run of `ops`, or `None`
/// when no finite bound follows from the op list alone (see the module note above).
/// A standalone op list counts a `call_script` as the call alone; use
/// [`sal_e06_worst_tick_bound`] for a whole [`Lowered`], where callees resolve.
pub fn sal_e06_static_tick_bound(ops: &[Op]) -> Option<u64> {
    let mut pos = 0;
    let mut active = std::collections::BTreeSet::new();
    let bound = sal_e06_walk(ops, &mut pos, None, &mut active)?;
    (pos == ops.len()).then_some(bound)
}

/// SAL-E06: count one structured region of `ops` starting at `*pos`, stopping at the
/// `else_try`/`try_end` that closes the region (not consumed) or at the end.
fn sal_e06_walk(
    ops: &[Op],
    pos: &mut usize,
    scripts: Option<&BTreeMap<String, &[Op]>>,
    active: &mut std::collections::BTreeSet<String>,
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
                    match ops.get(*pos).map(|next| next.name.as_str()) {
                        Some("else_try") => {
                            *pos += 1;
                            total = total.checked_add(1)?;
                        }
                        Some("try_end") => {
                            *pos += 1;
                            total = total.checked_add(1)?;
                            break;
                        }
                        _ => return None, // unbalanced: the region never closes
                    }
                }
            }
            "try_for_range" | "try_for_range_backwards" => {
                let trips = sal_e06_literal_trips(op)?;
                *pos += 1;
                total = total.checked_add(1)?;
                let body = sal_e06_walk(ops, pos, scripts, active)?;
                if ops.get(*pos).map(|next| next.name.as_str()) != Some("try_end") {
                    return None; // unbalanced: the loop never closes
                }
                *pos += 1;
                // The header runs once; the body and its closing `try_end` run once per turn.
                let per_turn = body.checked_add(1)?;
                total = total.checked_add(trips.checked_mul(per_turn)?)?;
            }
            "call_script" => {
                *pos += 1;
                total = total.checked_add(1)?;
                if let Some(scripts) = scripts {
                    total = total.checked_add(sal_e06_call_bound(op, scripts, active)?)?;
                }
            }
            // Entity loops and any other loop header: their turn count is not in the op list.
            other if other.starts_with("try_for_") => return None,
            _ => {
                *pos += 1;
                total = total.checked_add(1)?;
            }
        }
    }
    Some(total)
}

/// SAL-E06: possible turns of a literal-bounded range loop (`hi - lo`, floored at 0,
/// computed in `i128` so extreme literals cannot wrap into a small, wrong bound).
fn sal_e06_literal_trips(op: &Op) -> Option<u64> {
    let (lo, hi) = match (op.args.get(1), op.args.get(2)) {
        (Some(Arg::Int(lo)), Some(Arg::Int(hi))) => (*lo, *hi),
        _ => return None, // a dynamic bound (local/global/register): not derivable here (SAL-B12 unblock: was `None`, a type error)
    };
    let trips = (hi as i128 - lo as i128).max(0);
    u64::try_from(trips).ok()
}

/// SAL-E06: the bound of the script a `call_script` invokes, resolved by bare name
/// (`script_uw_x` -> `uw_x`) in the lowered scripts. Unknown and recursive callees
/// have no finite derivable bound.
fn sal_e06_call_bound(
    op: &Op,
    scripts: &BTreeMap<String, &[Op]>,
    active: &mut std::collections::BTreeSet<String>,
) -> Option<u64> {
    let Arg::Name(target) = op.args.first()? else {
        return None;
    };
    let bare = target.strip_prefix("script_").unwrap_or(target);
    let body = scripts.get(bare)?;
    if !active.insert(bare.to_owned()) {
        return None; // recursion: no static bound
    }
    let mut pos = 0;
    let bound = sal_e06_walk(body, &mut pos, Some(scripts), active);
    active.remove(bare);
    let bound = bound?;
    (pos == body.len()).then_some(bound)
}

/// SAL-E06: the bound of one named script of a lowered mod, callees resolved.
fn sal_e06_script_bound(scripts: &BTreeMap<String, &[Op]>, name: &str) -> Option<u64> {
    let body = scripts.get(name)?;
    let mut pos = 0;
    let mut active = std::collections::BTreeSet::from([name.to_owned()]);
    let bound = sal_e06_walk(body, &mut pos, Some(scripts), &mut active)?;
    (pos == body.len()).then_some(bound)
}

/// SAL-E06: the worst tick either dispatcher can cost, as a static upper bound:
/// the larger of the game-clock and mission-frame script bounds. `Some(0)` when
/// neither dispatcher exists; `None` when any present dispatcher is unbounded.
pub fn sal_e06_worst_tick_bound(lowered: &Lowered) -> Option<u64> {
    let scripts: BTreeMap<String, &[Op]> =
        lowered.scripts.iter().map(|(name, ops)| (name.clone(), ops.as_slice())).collect();
    let mut worst = 0u64;
    for name in [GAME_CLOCK, MISSION_FRAME] {
        if scripts.contains_key(name) {
            worst = worst.max(sal_e06_script_bound(&scripts, name)?);
        }
    }
    Some(worst)
}

/// SAL-E06: the tick report's bound lines -- one per dispatcher the mod actually
/// has, naming the bound or honestly stating that none is derivable from the ops.
pub fn sal_e06_tick_report(lowered: &Lowered) -> String {
    let scripts: BTreeMap<String, &[Op]> =
        lowered.scripts.iter().map(|(name, ops)| (name.clone(), ops.as_slice())).collect();
    let mut out = String::new();
    for name in [GAME_CLOCK, MISSION_FRAME] {
        if let Some(bound) = sal_e06_script_bound(&scripts, name) {
            out.push_str(&format!("  script_{name}: at most {bound} ops in one tick (static upper bound)\n"));
        } else if scripts.contains_key(name) {
            out.push_str(&format!(
                "  script_{name}: no finite static bound (dynamic bound, entity loop or unresolved call)\n"
            ));
        }
    }
    match sal_e06_worst_tick_bound(lowered) {
        Some(worst) => out.push_str(&format!("  worst tick: at most {worst} ops\n")),
        None => out.push_str("  worst tick: unbounded statically (see above)\n"),
    }
    out
}

#[cfg(test)]
mod sal_e06_tests {
    use super::*;

    fn sal_e06_op(name: &str, args: Vec<Arg>) -> Op {
        Op { name: name.to_owned(), args, neg: false, this_or_next: false }
    }

    fn sal_e06_local(name: &str) -> Arg {
        Arg::Local(format!(":{name}"))
    }

    /// The `sum` loop of a tick body: a literal range whose turn is guarded by one
    /// `try_begin` (the shape `lower/stmt.rs` writes for a filtered `for`).
    fn sal_e06_fixture(first_ops: &[Op]) -> Vec<Op> {
        let mut ops: Vec<Op> = first_ops.to_vec();
        ops.push(sal_e06_op("try_for_range", vec![sal_e06_local("i_n"), Arg::Int(0), Arg::Int(4)]));
        ops.push(sal_e06_op("store_mul", vec![sal_e06_local("i"), sal_e06_local("i_n"), Arg::Int(1000)]));
        ops.push(sal_e06_op("try_begin", vec![]));
        ops.push(sal_e06_op("gt", vec![sal_e06_local("i"), Arg::Int(1000)]));
        ops.push(sal_e06_op("val_add", vec![Arg::Global("$acc".into()), sal_e06_local("i")]));
        ops.push(sal_e06_op("try_end", vec![]));
        ops.push(sal_e06_op("try_end", vec![]));
        ops
    }

    #[test]
    fn sal_e06_literal_loop_bound_multiplies_the_turn() {
        // 1 (assign) + 1 (loop header) + 4 turns * (5 body ops + the loop's try_end) = 26,
        // where the loop-once count of `report` would say 1 + 1 + 5 + 1 = 8.
        let ops = sal_e06_fixture(&[sal_e06_op("assign", vec![Arg::Global("$acc".into()), Arg::Int(0)])]);
        assert_eq!(sal_e06_static_tick_bound(&ops), Some(26));
    }

    #[test]
    fn sal_e06_dynamic_and_entity_loops_have_no_static_bound() {
        let dynamic = sal_e06_fixture(&[
            sal_e06_op("assign", vec![sal_e06_local("end"), Arg::Int(4)]),
            sal_e06_op("assign", vec![Arg::Global("$acc".into()), Arg::Int(0)]),
        ]);
        let mut dynamic = dynamic;
        dynamic[2].args[2] = sal_e06_local("end"); // the break/`while` idiom: bound in a local
        assert_eq!(sal_e06_static_tick_bound(&dynamic), None);

        let mut entity = sal_e06_fixture(&[sal_e06_op("assign", vec![Arg::Global("$acc".into()), Arg::Int(0)])]);
        entity[1].name = "try_for_agents".to_owned();
        entity[1].args = vec![sal_e06_local("i_n")];
        assert_eq!(sal_e06_static_tick_bound(&entity), None);
    }

    #[test]
    fn sal_e06_unbalanced_and_branchy_blocks() {
        // Every branch of a try chain counts: try_begin + (cond + assign) + else_try
        // + assign + try_end = 6, though one run executes at most one branch.
        let ops = vec![
            sal_e06_op("try_begin", vec![]),
            sal_e06_op("eq", vec![Arg::Int(1), Arg::Int(1)]),
            sal_e06_op("assign", vec![Arg::Global("$a".into()), Arg::Int(1)]),
            sal_e06_op("else_try", vec![]),
            sal_e06_op("assign", vec![Arg::Global("$a".into()), Arg::Int(2)]),
            sal_e06_op("try_end", vec![]),
        ];
        assert_eq!(sal_e06_static_tick_bound(&ops), Some(6));
        assert_eq!(sal_e06_static_tick_bound(&ops[..1]), None, "an unclosed try_begin");
        assert_eq!(
            sal_e06_static_tick_bound(&[sal_e06_op("try_end", vec![])]),
            None,
            "a stray try_end"
        );
    }

    #[test]
    fn sal_e06_worst_tick_resolves_calls_and_refuses_recursion() {
        let helper = vec![
            sal_e06_op("val_add", vec![Arg::Global("$acc".into()), Arg::Int(500)]),
            sal_e06_op("assign", vec![Arg::Reg(0), Arg::Int(1)]),
        ];
        let mut frame = sal_e06_fixture(&[sal_e06_op("assign", vec![Arg::Global("$acc".into()), Arg::Int(0)])]);
        frame.push(sal_e06_op("call_script", vec![Arg::Name("script_helper".into())]));
        let mut lowered = Lowered::default();
        lowered.scripts = vec![(MISSION_FRAME.to_owned(), frame), ("helper".to_owned(), helper)];
        // 26 (the loop) + 1 (call) + 2 (helper) = 29, and the report names it.
        assert_eq!(sal_e06_worst_tick_bound(&lowered), Some(29));
        assert!(sal_e06_tick_report(&lowered).contains("at most 29 ops in one tick"));

        // A script calling itself has no finite static bound.
        let mut loopy = Lowered::default();
        loopy.scripts = vec![(
            MISSION_FRAME.to_owned(),
            vec![sal_e06_op("call_script", vec![Arg::Name(format!("script_{MISSION_FRAME}"))])],
        )];
        assert_eq!(sal_e06_worst_tick_bound(&loopy), None);
        assert!(sal_e06_tick_report(&loopy).contains("no finite static bound"));

        // No dispatchers at all: the worst tick costs nothing.
        assert_eq!(sal_e06_worst_tick_bound(&Lowered::default()), Some(0));
    }
}
