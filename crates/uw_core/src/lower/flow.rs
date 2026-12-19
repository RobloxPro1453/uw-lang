//! Flows (DIL_V1 §11, ROADMAP D): a function with `wait` in it runs alongside the rest of the mod.
//!
//! A flow `f` of feature `F` becomes two scripts:
//!
//! - `script_uw_F_f` (the start, called by `start f(..)`): takes the parameters, runs the steps up to the first
//!   `wait`, keeps the locals the later steps read and gives the flow's handle in `reg0` (`-1` = `none` when the
//!   flow is already running: `max 1`);
//! - `script_uw_F_f__step` (no parameters): one branch per state; a `wait`'s branch goes on when its wait is over.
//!
//! [`super::flow_plan`] cuts the body into states: every `wait` is one, and so is every place where paths meet or a
//! loop turns around a `wait`. A path runs on through such a place in the same call; only a `wait` stops it.
//!
//! Every step script is called from `script_uw_flow_step`, which the mission dispatcher calls every frame and an
//! interval-0 simple trigger calls on the map. Where a flow is lives in globals: `$uw_F_f__state` (0 = not running,
//! `k` = at its `k`-th state, `-k` = the steps of state `k` run right now), `$uw_F_f__due` (when a time wait is over)
//! and one `$uw_F_f__l_<name>` per local a later state reads. A step goes on at most one `wait` per call ("the rest
//! goes on at the next step").
//!
//! With `max N > 1` (D3k-b) every copy has its own set of those globals, addressed by a per-copy suffix:
//! `$uw_F_f__copy<i>__state`/`__due`/`__gen` and kept locals `$uw_F_f__copy<i>__l_<name>` for `i` in `0..N`
//! (the count lives in `flows.lock`, see `flows_lock::FlowsLock::set_copies`). A flow with `max 1` (the default)
//! keeps the unsuffixed names byte-identically. The start script tries the copies in order and runs into the
//! first empty one; the step script has one branch set per copy. `f.count` counts the running copies,
//! `f.cancel_all()` clears every copy, and an event wait's pending globals are per copy (the hidden listener
//! wakes the first copy waiting at that state).
//!
//! A handle names one run: `((generation * 256) + copy) * 256 + flow number`, `none` = -1. `$uw_F_f__gen` counts the
//! starts of `f`, so a handle of an earlier run finds another number there. The copy byte carries the copy index
//! (`0` as long as `max` is 1, so a single-copy handle is unchanged): `h.cancel()`/`h.running` decode it and test
//! that one copy's generation, which keeps two copies started equally often from naming the same run.
//!
//! A flow is *mission-bound* (D3k-c, M1-wait §1) when a plan state waits on the mission clock or a kept local
//! is an `agent`/scene prop instance (`prop_instance` / `prop`): its step script then only steps while
//! `$uw_in_mission` is 1 (written every frame by the mission dispatcher), and the map stepper
//! (`script_uw_flow_map`) cancels its copies the first map turn after a mission - the flag still reads 1 from
//! the last mission frame - and clears the flag. Cancelling a copy sets its `state` global to 0 and clears its
//! pending `due` timer (when it has a time wait). The same cancellation runs in the next mission's
//! `ti_before_mission_start` trigger, so a copy never resumes when no map turn happened between two missions
//! (e.g. the map was paused, or the scene was left through a menu).
//!
//! `wait f(x)` inside a flow has the steps of `f` written into it (a frame of the plan): they run with the names of
//! the file `f` is in, and their locals are `:_uw_call<n>_<name>`, kept in `$uw_F_f__c<n>_<name>`.
//!
//! `wait <event>(<names>) when <cond>` (D5k-a) is a state with a hidden listener, made per wait in
//! [`Ctx::flow_scripts`] and registered with the event's own listeners (so it runs at the `emit`, in the order the
//! flow is written among them). The listener stores the event's values in pending globals
//! (`$uw_<frame file>__uw_ev_<F>_<f>_<k>` for the flag and `..._p<i>` per value) and sets the flag -- but only
//! while this flow is at that state (`$uw_F_f__state == k`) and no earlier event is still pending for it. An
//! event that arrives at any other time, and a second event that arrives before the step branch has consumed the
//! pending one, is dropped: the ROADMAP "busy → none" rule. The `when` is tested in the listener, at the `emit`,
//! over the bound names and `var` globals (a `let` from before the `wait` is not in the listener's scope). The
//! step branch polls the flag like `wait until` polls its condition, fills the bound names from the pending
//! globals and clears the flag, so the continuation runs at the next step, never inside the `emit` itself. Entering
//! the state clears the flag, so a cancelled or restarted run never resumes from a stale event. Waiting for an
//! engine event (`wait mission.…`) is not built (the planner says so); list, position and text event values
//! cannot be waited for in v1.
//!
//! A `for` with a `wait` over the engine's own objects (`for a in agent`, SAL-A12) is counted
//! once at its head and re-walked at every turn to its counter-th object (see
//! [`super::flow_plan::Item::EngineCount`]): no snapshot is stored, so nothing stale is held
//! across a `wait`, and an object gone by its turn shifts the later turns by one index (a turn
//! past the shrunken end does not run its body). Its counter and count are ordinary kept
//! locals — already per-copy under `max N > 1`, unlike a shared hidden list.

use super::flow_plan::{Code, Frame, Item, Name, Plan, Planner, Term};
use super::tuple::TUPLE_KIND;
use super::*;
use crate::ast::Wait;

/// The script that calls every flow's step script.
pub const FLOW_STEP: &str = "uw_flow_step";
/// The map side's step caller (D3k-c): cancels mission-bound copies after a mission, then steps.
const FLOW_MAP: &str = "uw_flow_map";
/// The local holding the state whose branch of the step script runs next.
const STATE_NOW: &str = ":_uw_flow_state";
/// In a multi-copy start script: set once a copy has taken the run, so later copies stay empty.
const COPY_FOUND: &str = ":_uw_flow_found";
/// The counter and the bound of the step script's loop (only in a flow with a loop that waits).
// the kit warns about a local nobody reads unless its name starts with `unused` (process_operations.py:456)
const TURN: &str = ":unused_uw_flow_turn";
const TURNS_END: &str = ":_uw_flow_turns";
/// The most turns of a waiting loop one step runs without meeting a `wait`. The next step goes on from there, so such
/// a loop neither freezes the game nor loses a turn.
const TURNS_PER_STEP: i64 = 100;

/// The handle of the run a start script started.
const HANDLE: &str = ":_uw_flow_handle";
/// One generation further in a handle (above the copy and the flow number, 8 bits each).
const GENERATION: i64 = 256 * 256;
/// The generations before the count starts again: the highest handle still fits the engine's 32-bit numbers.
const GENERATIONS: i64 = (1 << 31) / GENERATION;
/// The most flows of a mod: the flow number's 8 bits in a handle.
pub(super) const FLOWS_MAX: i64 = 255;

/// What a flow can return: it has to outlive the step it was made in.
pub(super) const GIVES: &str = "a flow gives a number, a bool or an object: text, positions and tuples cannot cross a `wait` in v1\n\
     help: keep it in a `var` and read that after the wait";

/// A flow function, known from the declarations.
#[derive(Debug, Clone)]
pub(super) struct FlowInfo {
    /// The handle's flow number (1, 2, …, in declaration order).
    pub fid: i64,
    pub def: Rc<FlowDef>,
}

/// ROADMAP D3k-d/D4k-d: a flow's state structure, computed from its numbered [`super::flow_plan::Plan`] in
/// `flow_scripts` (where a plan exists) and carried out of lowering for the report. Sibling of [`FlowInfo`]
/// (which is built at declaration time, before any plan exists): the integrator stores one per flow on `Ctx`
/// (mod.rs) and exposes them as `Lowered::flows` (lib.rs). See `Plan::structure` for the fingerprint encoding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct FlowStructure {
    /// FNV-1a (64-bit) over the canonical state-structure encoding (`Plan::structure`): waits (kind and literal
    /// clock), keeps (count and frame per state), code-item shapes, graph edges and state numbering. Body text,
    /// spans and names never enter it, so a body-only edit keeps the fingerprint and a structural edit changes it.
    pub fingerprint: u64,
    /// How many states the numbered plan has (`Plan::states.len()`).
    pub state_count: usize,
    /// The clocks of the plan's time waits: literal durations from the plan, constant-path waits resolved in
    /// `flow_scripts` (in their own frame's feature). Empty for a flow with no time wait.
    pub clocks: BTreeSet<Clock>,
}

/// A flow as written, and the file it is in.
#[derive(Debug)]
pub(super) struct FlowDef {
    /// Its name.
    pub span: Span,
    pub path: String,
    pub source: String,
    pub params: Vec<String>,
    pub body: Block,
}

/// The file whose names are looked up, and the prefix of the locals (see [`Ctx::flow_enter`]).
pub(super) struct FlowPlace {
    feature: String,
    file: String,
    path: String,
    source: String,
    local_prefix: String,
}

/// True when `wait` appears anywhere in the block (an `after` block is its own body and does not count).
pub(super) fn block_waits(body: &[Stmt]) -> Option<Span> {
    body.iter().find_map(|stmt| match stmt {
        Stmt::Wait { span, .. } => Some(*span),
        _ if waited_value(stmt).is_some() => waited_value(stmt).map(|call| call.span),
        Stmt::If {
            then, otherwise, ..
        } => block_waits(then).or_else(|| otherwise.as_ref().and_then(|o| block_waits(o))),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_waits(body),
        _ => None,
    })
}

/// The call in `let x = wait f()`, `x = wait f()` and `return wait f()`: the lines that can stop for a value.
pub(super) fn waited_value(stmt: &Stmt) -> Option<&Call> {
    match stmt {
        Stmt::Let {
            value: Expr::Wait { call, .. },
            ..
        }
        | Stmt::Assign {
            value: Expr::Wait { call, .. },
            ..
        }
        | Stmt::Return {
            value: Some(Expr::Wait { call, .. }),
            ..
        } => Some(call),
        _ => None,
    }
}

/// A flow that waits on the mission clock: its script, its shown name, its file and the `wait`.
pub(super) struct MissionFlow {
    script: String,
    name: String,
    file: String,
    at: Span,
}

/// E-M1-04: a flow that waits seconds but is started only on the map (a menu, an `every` on game time), where mission
/// time stands still. A warning and not an error: a menu may start a flow and then open the scene it plays in, so a
/// start whose code also opens a mission is left alone.
pub(super) fn warn_map_starts(lowered: &mut Lowered, flows: &[MissionFlow]) {
    if flows.is_empty() {
        return;
    }
    let bodies: BTreeMap<&str, &[Op]> = lowered
        .scripts
        .iter()
        .map(|(name, ops)| (name.as_str(), ops.as_slice()))
        .collect();
    // every script a block reaches, and whether one of them (or the block) opens a mission
    let reach = |root: &[Op]| -> (BTreeSet<String>, bool) {
        let (mut seen, mut opens, mut todo) = (BTreeSet::new(), false, vec![root]);
        while let Some(ops) = todo.pop() {
            for op in ops {
                opens |= op.name == "change_screen_mission";
                if let (true, Some(Arg::Name(target))) = (op.name == "call_script", op.args.first())
                {
                    let script = target.trim_start_matches("script_");
                    if seen.insert(script.to_owned()) {
                        todo.push(bodies.get(script).copied().unwrap_or_default());
                    }
                }
            }
        }
        (seen, opens)
    };
    let options = lowered
        .menus
        .iter()
        .flat_map(|menu| &menu.options)
        .chain(lowered.menu_options.iter().map(|(_, option)| option));
    let map: Vec<&[Op]> = (lowered.menus.iter().map(|menu| menu.enter.as_slice()))
        .chain(options.map(|option| option.consequence.as_slice()))
        .chain(lowered.menu_appends.iter().map(|(_, ops)| ops.as_slice()))
        .chain(
            lowered
                .simple_triggers
                .iter()
                .map(|trigger| trigger.body.as_slice()),
        )
        .collect();
    let (mut on_map, mut fine) = (BTreeSet::new(), BTreeSet::new());
    for root in map {
        // the flows' own stepper runs on the map and in missions
        let (seen, opens) = reach(root);
        if opens || seen.contains(FLOW_STEP) {
            fine.extend(seen)
        } else {
            on_map.extend(seen)
        }
    }
    // called by something that may run in a mission (a script of the mod's own is looked at through its callers)
    let elsewhere_calls = |script: &str| -> bool {
        let wanted = Arg::Name(format!("script_{script}"));
        let calls = |ops: &[Op]| {
            ops.iter()
                .any(|op| op.name == "call_script" && op.args.first() == Some(&wanted))
        };
        lowered
            .mission_triggers
            .iter()
            .any(|t| calls(&t.body) || calls(&t.conditions))
            || lowered
                .script_appends
                .iter()
                .chain(&lowered.script_prepends)
                .any(|(_, ops)| calls(ops))
            || lowered
                .overrides
                .iter()
                .any(|(_, _, ops)| ops.as_ref().is_some_and(|ops| calls(ops)))
            || lowered.native_edits.iter().any(|edit| match &edit.change {
                crate::EditChange::Ops { ops, .. } => calls(ops),
                crate::EditChange::Conditional { body, .. } => calls(body),
                _ => false,
            })
            || lowered
                .dialog_lines
                .iter()
                .any(|line| calls(&line.consequence))
            || lowered
                .scene_prop_triggers
                .iter()
                .any(|(_, _, ops)| calls(ops))
            || lowered.presentations.iter().any(|p| {
                calls(&p.on_load) || calls(&p.on_run) || p.others.iter().any(|(_, ops)| calls(ops))
            })
            || lowered
                .scripts
                .iter()
                .any(|(name, ops)| !name.starts_with("uw") && calls(ops)) // a hook the engine calls
    };
    let mut warnings = Vec::new();
    for flow in flows
        .iter()
        .filter(|flow| on_map.contains(&flow.script) && !fine.contains(&flow.script))
    {
        // the flow itself and every function on the way to it
        let mut todo = vec![flow.script.clone()];
        let mut way = BTreeSet::new();
        let mut elsewhere = false;
        while let Some(script) = todo.pop() {
            if !way.insert(script.clone()) {
                continue;
            }
            elsewhere |= elsewhere_calls(&script);
            let wanted = Arg::Name(format!("script_{script}"));
            let from = lowered.scripts.iter().filter(|(_, ops)| {
                ops.iter()
                    .any(|op| op.name == "call_script" && op.args.first() == Some(&wanted))
            });
            todo.extend(from.map(|(name, _)| name.clone()));
        }
        if !elsewhere {
            warnings.push(Error { code: "",
                file: flow.file.clone(),
                line: flow.at.line,
                message: format!(
                    "`{}` waits on mission time (seconds, minutes) but is only started on the map, where that time stands \
                     still: it goes on when the player enters a scene\n\
                     help: on the map wait in `hours`, `days` or `weeks`",
                    flow.name
                ),
                span: Some((flow.at.start, flow.at.end)),
            });
        }
    }
    lowered.warnings.extend(warnings);
}

/// The flow being lowered.
struct FlowRun {
    feature: String,
    name: String,
    /// Its step script.
    step: String,
    /// What each kept local of each state holds: its kind, and whether it is a bool.
    kinds: BTreeMap<(i64, Name), (Option<String>, bool)>,
    /// The frame whose steps are being written (its names are `Ctx::locals`).
    frame: usize,
    /// The names of the frames that wait for it.
    outer: BTreeMap<usize, Scopes>,
    /// The copy whose steps are being written: `None` for the single-copy shape (the unsuffixed
    /// global names, byte-identical), `Some(i)` for copy `i` of a `max N > 1` flow (D3k-b).
    copy: Option<i64>,
}

type Scopes = Vec<BTreeMap<String, Local>>;

/// In front of the engine's names of a waited flow's locals.
fn frame_prefix(frame: usize) -> String {
    if frame == 0 {
        String::new()
    } else {
        format!("_uw_call{frame}_")
    }
}

impl Ctx<'_> {
    /// The flows with a wait on the mission clock, for [`warn_map_starts`].
    pub(super) fn mission_clock_flows(&self) -> Vec<MissionFlow> {
        let waits = |(key, info): (&(String, String), &FlowInfo)| {
            let script = format!("uw_{}_{}", self.pre(&key.0), key.1);
            let at =
                self.mission_wait(&key.0, &info.def.body, &mut BTreeSet::from([key.clone()]))?;
            Some(MissionFlow {
                script,
                name: key.1.clone(),
                file: key.0.clone(),
                at,
            })
        };
        self.flows.iter().filter_map(waits).collect()
    }

    /// The first wait on the mission clock in a flow's body: `wait 5 seconds`, `wait delay` (a constant), or `wait f()`
    /// when `f` has one (its steps become this flow's own).
    fn mission_wait(
        &self,
        feature: &str,
        body: &[Stmt],
        seen: &mut BTreeSet<(String, String)>,
    ) -> Option<Span> {
        for stmt in body {
            let call = match stmt {
                Stmt::Wait {
                    what: Wait::Time(time),
                    span,
                } => {
                    let time = match time {
                        Expr::Path(path) if path.parts.len() == 1 => self
                            .consts
                            .get(&(feature.to_owned(), path.parts[0].text.clone()))
                            .unwrap_or(time),
                        _ => time,
                    };
                    if matches!(time, Expr::Duration { unit, .. } if unit.clock() == Clock::Mission)
                    {
                        return Some(*span);
                    }
                    continue;
                }
                Stmt::Wait {
                    what: Wait::On { call, .. },
                    ..
                } => call,
                Stmt::If {
                    then, otherwise, ..
                } => {
                    let inner = self.mission_wait(feature, then, seen);
                    let inner = inner.or_else(|| {
                        self.mission_wait(feature, otherwise.as_deref().unwrap_or_default(), seen)
                    });
                    if inner.is_some() {
                        return inner;
                    }
                    continue;
                }
                Stmt::For { body, .. } | Stmt::While { body, .. } => {
                    let inner = self.mission_wait(feature, body, seen);
                    if inner.is_some() {
                        return inner;
                    }
                    continue;
                }
                _ => match waited_value(stmt) {
                    Some(call) => call,
                    None => continue,
                },
            };
            let key = match call.callee.parts.as_slice() {
                [name] => (feature.to_owned(), name.text.clone()),
                [module, name] => self.qualify_in(feature, &module.text, &name.text),
                _ => continue,
            };
            let Some(info) = self.flows.get(&key).filter(|_| seen.insert(key.clone())) else {
                continue;
            };
            if self.mission_wait(&key.0, &info.def.body, seen).is_some() {
                return Some(call.span);
            }
        }
        None
    }

    /// The flow a call names (`f`, `mill.f`), if it is one.
    pub(super) fn flow_of(&self, parts: &[String]) -> Option<(String, String, FlowInfo)> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return None,
        };
        let info = self.flows.get(&key)?.clone();
        Some((key.0, key.1, info))
    }

    fn flow_global(&self, feature: &str, name: &str, part: &str) -> Arg {
        Arg::Global(format!("$uw_{}_{name}__{part}", self.pre(feature)))
    }

    /// How many copies of a flow may run at once (`max N`, D3k-b): the count `flows.lock` carries
    /// for it (recorded at declaration), 1 when it has none.
    fn flow_copies(&self, feature: &str, name: &str) -> i64 {
        self.flows_lock.copies_of(feature, name)
    }

    /// A flow global for one copy of a `max N > 1` flow: `$uw_F_f__copy<i>__<part>`. `None` is the
    /// single-copy shape and gives the plain [`Ctx::flow_global`] name, so `max 1` output never moves.
    fn flow_global_c(&self, feature: &str, name: &str, part: &str, copy: Option<i64>) -> Arg {
        match copy {
            None => self.flow_global(feature, name, part),
            Some(i) => Arg::Global(format!("$uw_{}_{name}__copy{i}__{part}", self.pre(feature))),
        }
    }

    /// The pending flag of an event wait at state `k`: a written name in the wait's own file, so the hidden
    /// listener can assign it as a `var` (its global is [`Ctx::global_for`] of the name in that file) and this
    /// flow can poll the same global. `outer` is the flow whose plan holds the state. A multi-copy flow
    /// (`copy = Some(i)`, D3k-b) pends each copy separately, under a `__copy<i>` suffix.
    fn ev_flag_var(&self, outer: &str, name: &str, k: i64, copy: Option<i64>) -> String {
        match copy {
            None => format!("_uw_ev_{}_{name}_{k}", self.pre(outer)),
            Some(i) => format!("_uw_ev_{}_{name}_{k}__copy{i}", self.pre(outer)),
        }
    }

    /// The pending global of the `i`-th value of the event wait at state `k` (see [`Ctx::ev_flag_var`]).
    fn ev_param_var(&self, outer: &str, name: &str, k: i64, i: usize, copy: Option<i64>) -> String {
        format!("{}_p{i}", self.ev_flag_var(outer, name, k, copy))
    }

    /// The global a pending flag or value lives in: `$uw_<file of the wait>_<var>`.
    fn ev_global(&self, frame_feature: &str, var: &str) -> Arg {
        Arg::Global(self.global_for(frame_feature, var))
    }

    /// Special errors for the literal `none` used as a flow handle: `none.running` reads and
    /// `none.cancel()` cancels, but `none` names no run — there is nothing to read or cancel.
    /// A `var h: flow` (itself starting as `none`) is the handle to call them on. `None` for
    /// every other path or call.
    pub(super) fn flow_none_use(&self, parts: &[String], span: Span) -> Option<Error> {
        let (last, object) = parts.split_last()?;
        if object.len() != 1 || object[0] != "none" || self.local("none").is_some() {
            return None;
        }
        match last.as_str() {
            "running" => Some(self.error(
                span,
                "`none` is no flow handle: it names no run, so `none.running` has nothing to read\n\
                 help: keep the handle in a `var h: flow` (it starts as `none`) and set it with `h = start f()`; \
                 then `h.running` is false until that run ends, and `f.count` counts a flow's running copies\n  \
                 did you mean `h.running` or `f.count`?",
            )),
            "cancel" => Some(self.error(
                span,
                "`none` is no flow handle: it names no run, so `none.cancel()` has nothing to cancel\n\
                 help: a `var h: flow` starts as `none`, and `h.cancel()` on it does nothing; \
                 to stop a run write `h.cancel()` on the handle `h = start f()` kept, or `f.cancel_all()` for every copy of a flow\n  \
                 did you mean `h.cancel()` or `f.cancel_all()`?",
            )),
            _ => None,
        }
    }

    /// E-M1-01: a flow is never called like a plain function.
    pub(super) fn plain_flow_call(&self, parts: &[String], span: Span) -> Result<(), Error> {
        if self.allow_flow_call {
            return Ok(());
        }
        let Some((_, name, _)) = self.flow_of(parts) else {
            return Ok(());
        };
        if name.starts_with("override__") {
            return Ok(()); // the hook's own call of its answer: its `wait` is already an error (E-M1-02)
        }
        let shown = parts.join(".");
        Err(self.error(
            span,
            &format!(
                "`{name}` waits, so it cannot be called like a normal function\n\
                 help: `start {shown}(..)` runs it alongside and returns a `flow`; inside another flow, \
                 `wait {shown}(..)` runs it to its end"
            ),
        ))
    }

    /// `start f(x)`: runs the flow up to its first `wait`; the value is its handle (`none` when it is already
    /// running).
    pub(super) fn start_flow(&mut self, call: &Call, span: Span) -> Result<Arg, Error> {
        self.run_flow(call, span)?;
        let handle = self.temp();
        self.emit("assign", vec![handle.clone(), Arg::Reg(0)], span)?;
        Ok(handle)
    }

    /// `start f(x)` on its own line: the handle stays in `reg0`, nobody reads it.
    pub(super) fn run_flow(&mut self, call: &Call, span: Span) -> Result<(), Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let shown = parts.join(".");
        let Some((script, arity, _)) = self.user_fn(&parts) else {
            return Err(self.error(
                span,
                &format!(
                    "`start` runs a function written with `fn`; '{shown}' is not one\n\
                     help: write `fn {shown}(..) {{ wait … }}` first, or call a kit action without `start`"
                ),
            ));
        };
        if self.flow_of(&parts).is_none() {
            return Err(self.error(
                span,
                &format!(
                    "`{shown}` has no `wait`, so it is not a flow: call it as `{shown}(..)`\n\
                     help: a flow is a `fn` with `wait` in it; use `start {shown}(..)` only for one, and \
                     call a plain function as `{shown}(..)`"
                ),
            ));
        }
        if self.continuous {
            return Err(self.error(
                span,
                "`start` inside an every-frame block would try again on every frame; start it from a listener\n\
                 help: start the flow in an `on … { … }` listener or before the continuous block, and let the \
                 listener check whether it is needed",
            ));
        }
        self.allow_flow_call = true;
        let result = self.emit_user_call(&parts, &script, arity, call);
        self.allow_flow_call = false;
        result
    }

    /// `f.count` (the running copies, D3k-b) as a UW number.
    pub(super) fn flow_count(
        &mut self,
        feature: &str,
        name: &str,
        span: Span,
    ) -> Result<Arg, Error> {
        let copies = self.flow_copies(feature, name);
        let dest = self.temp();
        self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
        if copies <= 1 {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit(
                "neq",
                vec![self.flow_global(feature, name, "state"), Arg::Int(0)],
                span,
            )?;
            self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
            self.emit("try_end", Vec::new(), span)?;
            return Ok(dest);
        }
        for i in 0..copies {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit(
                "neq",
                vec![self.flow_global_c(feature, name, "state", Some(i)), Arg::Int(0)],
                span,
            )?;
            self.emit("val_add", vec![dest.clone(), Arg::Int(1000)], span)?;
            self.emit("try_end", Vec::new(), span)?;
        }
        Ok(dest)
    }

    /// `f.cancel_all()`: no copy of `f` goes on.
    pub(super) fn flow_cancel_all(
        &mut self,
        feature: &str,
        name: &str,
        span: Span,
    ) -> Result<(), Error> {
        let copies = self.flow_copies(feature, name);
        if copies <= 1 {
            return self.emit(
                "assign",
                vec![self.flow_global(feature, name, "state"), Arg::Int(0)],
                span,
            );
        }
        for i in 0..copies {
            self.emit(
                "assign",
                vec![self.flow_global_c(feature, name, "state", Some(i)), Arg::Int(0)],
                span,
            )?;
        }
        Ok(())
    }

    /// `h.running` (true while the run the handle names goes on) or `h.cancel()` on a handle: one test per flow
    /// of the mod, since a handle may name any of them. `none` (-1) names no flow.
    pub(super) fn flow_handle(
        &mut self,
        handle: Arg,
        cancel: bool,
        span: Span,
    ) -> Result<Option<Arg>, Error> {
        let flows: Vec<(String, String, i64, i64)> = self
            .flows
            .iter()
            .map(|((feature, name), info)| {
                (feature.clone(), name.clone(), info.fid, self.flow_copies(feature, name))
            })
            .collect();
        let dest = if cancel { None } else { Some(self.temp()) };
        if let Some(dest) = &dest {
            self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
        }
        // Only a mod with a multi-copy flow decodes the copy byte (a single-copy run's byte is 0,
        // and a mod without one must lower handle ops exactly as before, D3k-b).
        if !flows.iter().any(|flow| flow.3 > 1) {
            let (number, generation) = (self.temp(), self.temp());
            self.emit(
                "store_mod",
                vec![number.clone(), handle.clone(), Arg::Int(GENERATION)],
                span,
            )?;
            self.emit(
                "store_div",
                vec![generation.clone(), handle, Arg::Int(GENERATION)],
                span,
            )?;
            for (feature, name, fid, _) in flows {
                let state = self.flow_global(&feature, &name, "state");
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("eq", vec![number.clone(), Arg::Int(fid)], span)?;
                self.emit(
                    "eq",
                    vec![generation.clone(), self.flow_global(&feature, &name, "gen")],
                    span,
                )?;
                match &dest {
                    Some(dest) => {
                        self.emit("neq", vec![state, Arg::Int(0)], span)?;
                        self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
                    }
                    None => self.emit("assign", vec![state, Arg::Int(0)], span)?,
                }
                self.emit("try_end", Vec::new(), span)?;
            }
            return Ok(dest);
        }
        let (number, generation, copy_index) = (self.temp(), self.temp(), self.temp());
        self.emit(
            "store_mod",
            vec![number.clone(), handle.clone(), Arg::Int(256)],
            span,
        )?;
        self.emit(
            "store_div",
            vec![copy_index.clone(), handle.clone(), Arg::Int(256)],
            span,
        )?;
        self.emit(
            "store_mod",
            vec![copy_index.clone(), copy_index.clone(), Arg::Int(256)],
            span,
        )?;
        self.emit(
            "store_div",
            vec![generation.clone(), handle, Arg::Int(GENERATION)],
            span,
        )?;
        for (feature, name, fid, copies) in flows {
            // One branch per copy (copy 0 alone for a single-copy flow): the copy byte must name
            // it and that copy's generation must match, so a stale handle touches nothing.
            for i in 0..copies.max(1) {
                let copy = if copies <= 1 { None } else { Some(i) };
                let state = self.flow_global_c(&feature, &name, "state", copy);
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("eq", vec![number.clone(), Arg::Int(fid)], span)?;
                self.emit("eq", vec![copy_index.clone(), Arg::Int(i)], span)?;
                self.emit(
                    "eq",
                    vec![generation.clone(), self.flow_global_c(&feature, &name, "gen", copy)],
                    span,
                )?;
                match &dest {
                    Some(dest) => {
                        self.emit("neq", vec![state, Arg::Int(0)], span)?;
                        self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
                    }
                    None => self.emit("assign", vec![state, Arg::Int(0)], span)?,
                }
                self.emit("try_end", Vec::new(), span)?;
            }
        }
        Ok(dest)
    }

    /// Looks names up in the file of `frame` from here on; gives where they were looked up before.
    pub(super) fn flow_enter(&mut self, frame: &Frame, number: usize) -> FlowPlace {
        self.flow_place(FlowPlace {
            feature: frame.flow.0.clone(),
            file: frame.flow.0.clone(),
            path: frame.def.path.clone(),
            source: frame.def.source.clone(),
            local_prefix: frame_prefix(number),
        })
    }

    pub(super) fn flow_place(&mut self, place: FlowPlace) -> FlowPlace {
        FlowPlace {
            feature: std::mem::replace(&mut self.feature, place.feature),
            file: std::mem::replace(&mut self.file, place.file),
            path: std::mem::replace(&mut self.path, place.path),
            source: std::mem::replace(&mut self.source, place.source),
            local_prefix: std::mem::replace(&mut self.local_prefix, place.local_prefix),
        }
    }

    /// Generates the scripts of flows registered during lowering whose body nobody
    /// requested — the hidden `after` flows (D4k sugar, registered by
    /// [`Ctx::after_flow`] wherever the site is lowered: a plain `fn`, a listener,
    /// or midway through another flow's states). A flow counts as generated when
    /// its step script exists. Loops because generating one can register more.
    pub(super) fn drain_pending_flows(&mut self) -> Result<(), Error> {
        loop {
            let pending = self
                .flows
                .keys()
                .find(|(feature, name)| {
                    !self
                        .flow_steps
                        .contains(&format!("uw_{}_{}__step", self.pre(feature), name))
                })
                .cloned();
            let Some((feature, name)) = pending else {
                return Ok(());
            };
            let info = self.flows[&(feature.clone(), name.clone())].clone();
            let span = info.def.span;
            let back = self.flow_place(FlowPlace {
                feature: feature.clone(),
                file: feature.clone(),
                path: info.def.path.clone(),
                source: info.def.source.clone(),
                local_prefix: String::new(),
            });
            let script = format!("script_uw_{}_{}", self.pre(&feature), name);
            self.begin_block();
            self.locals.push(BTreeMap::new());
            self.cur_fn_reg = None;
            self.cur_line = span.line;
            let params: Vec<Ident> = info
                .def
                .params
                .iter()
                .map(|p| Ident {
                    text: p.clone(),
                    span,
                })
                .collect();
            let kinds = vec![None; params.len()];
            let ident = Ident {
                text: name.clone(),
                span,
            };
            let result = (|| {
                self.take_params(&params, &kinds)?;
                self.flow_body(&ident)
            })();
            let closed = self.close_script(script, span.line, result);
            self.flow_place(back);
            closed?;
        }
    }

    /// The body of a flow's start script (the parameters are already taken) and its step script.
    pub(super) fn flow_body(&mut self, name: &Ident) -> Result<(), Error> {
        let info = self.flows[&(self.feature.clone(), name.text.clone())].clone();
        let here = Frame {
            flow: (self.feature.clone(), name.text.clone()),
            def: info.def.clone(),
            caller: None,
        };
        let locals = self.locals.clone();
        let result = self.flow_scripts(name, &info);
        // an error may come out of the middle of a waited flow, in another file
        self.flow_enter(&here, 0);
        self.locals = locals;
        result.map_err(|error| Error {
            message: flow_names::written(&error.message),
            ..error
        })
    }

    fn flow_scripts(&mut self, name: &Ident, info: &FlowInfo) -> Result<(), Error> {
        let feature = self.feature.clone();
        let plan =
            Planner::new(self).plan((feature.clone(), name.text.clone()), info.def.clone())?;
        // D3k-d/D4k-d capture point: the plan's structure (fingerprint, state count, clocks). Constant-path time
        // waits are resolved to their clock in their frame's feature; one that does not resolve stays unknown
        // here and errors where it always did (nothing is propagated). The integrator stores `structure` on
        // `Ctx` (mod.rs) and exposes it as `Lowered::flows` (lib.rs).
        let mut structure = plan.structure();
        let back = self.flow_enter(&plan.frames[0], 0);
        for place in &plan.states {
            if let Some(Wait::Time(delay @ Expr::Path(_))) = &place.wait {
                self.flow_enter(&plan.frames[place.frame], place.frame);
                if let Ok((clock, _, _)) = self.duration_ticks(delay, "wait") {
                    structure.clocks.insert(clock);
                }
            }
        }
        self.flow_place(back);
        // D3k-b: the copies count is part of the saved-state shape (a different count, a different
        // set of globals), so it is mixed into the fingerprint: changing `max` bumps the gen in
        // `flows.lock` (`grow`) exactly like a state-structure change, and saved copies of the old
        // shape are cancelled on load. `max 1` mixes nothing and keeps its fingerprint.
        let copies = self.flow_copies(&feature, &name.text);
        if copies > 1 {
            structure.fingerprint ^= (copies as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
        let multi = copies > 1;
        self.flow_structures
            .insert((feature.clone(), name.text.clone()), structure);
        let state = self.flow_global(&feature, &name.text, "state");
        let span = name.span;
        let step = format!("uw_{}_{}__step", self.pre(&feature), name.text);
        let mut run = FlowRun {
            feature: feature.clone(),
            name: name.text.clone(),
            step: step.clone(),
            kinds: BTreeMap::new(),
            frame: 0,
            outer: BTreeMap::new(),
            copy: None,
        };
        let feature = run.feature.clone();

        // the start script: runs only when no copy is running (max 1). Its steps have the number after the last state
        let entry = plan.states.len() as i64 + 1;
        if !multi {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("eq", vec![state.clone(), Arg::Int(0)], span)?;
            self.emit("assign", vec![state.clone(), Arg::Int(-entry)], span)?;
            // worked out before the steps: they may cancel this run and start the next one
            let (generation, handle) = (
                self.flow_global(&run.feature, &run.name, "gen"),
                Arg::Local(HANDLE.to_owned()),
            );
            self.emit("val_add", vec![generation.clone(), Arg::Int(1)], span)?;
            self.emit(
                "val_mod",
                vec![generation.clone(), Arg::Int(GENERATIONS)],
                span,
            )?;
            self.emit(
                "store_mul",
                vec![handle.clone(), generation, Arg::Int(GENERATION)],
                span,
            )?;
            self.emit("val_add", vec![handle.clone(), Arg::Int(info.fid)], span)?;
            // in a block of its own: a step that fails must not fall into the `else_try` below
            self.emit("try_begin", Vec::new(), span)?;
            self.flow_code(&mut run, &plan, &plan.entry, entry)?;
            self.emit("try_end", Vec::new(), span)?;
            self.flow_over(&state, span)?;
            self.emit("assign", vec![Arg::Reg(0), handle], span)?;
            self.emit("else_try", Vec::new(), span)?;
            if self.debug {
                let line = format!("[uw] {}: already running (max 1), start ignored", name.text);
                self.emit("display_message", vec![Arg::Text(line)], span)?;
            }
            self.emit("assign", vec![Arg::Reg(0), Arg::Int(-1)], span)?;
            self.emit("try_end", Vec::new(), span)?;
        } else {
            // D3k-b: try the copies in order; the first empty one takes the run (the found local
            // keeps later copies out once one has). Each copy's steps are written out with that
            // copy's globals, and its handle carries the copy in the middle byte.
            let found = Arg::Local(COPY_FOUND.to_owned());
            let handle = Arg::Local(HANDLE.to_owned());
            self.emit("assign", vec![found.clone(), Arg::Int(0)], span)?;
            for i in 0..copies {
                run.copy = Some(i);
                let copy_state = self.flow_global_c(&feature, &name.text, "state", Some(i));
                let generation = self.flow_global_c(&feature, &name.text, "gen", Some(i));
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("eq", vec![found.clone(), Arg::Int(0)], span)?;
                self.emit("eq", vec![copy_state.clone(), Arg::Int(0)], span)?;
                self.emit("assign", vec![found.clone(), Arg::Int(1000)], span)?;
                self.emit("assign", vec![copy_state.clone(), Arg::Int(-entry)], span)?;
                self.emit("val_add", vec![generation.clone(), Arg::Int(1)], span)?;
                self.emit(
                    "val_mod",
                    vec![generation.clone(), Arg::Int(GENERATIONS)],
                    span,
                )?;
                self.emit(
                    "store_mul",
                    vec![handle.clone(), generation, Arg::Int(GENERATION)],
                    span,
                )?;
                if i > 0 {
                    self.emit("val_add", vec![handle.clone(), Arg::Int(i * 256)], span)?;
                }
                self.emit("val_add", vec![handle.clone(), Arg::Int(info.fid)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.flow_code(&mut run, &plan, &plan.entry, entry)?;
                self.emit("try_end", Vec::new(), span)?;
                self.flow_over(&copy_state, span)?;
                self.emit("assign", vec![Arg::Reg(0), handle.clone()], span)?;
                self.emit("else_try", Vec::new(), span)?;
            }
            run.copy = None;
            if self.debug {
                let line = format!(
                    "[uw] {}: already running (max {copies}), all copies busy, start ignored",
                    name.text
                );
                self.emit("display_message", vec![Arg::Text(line)], span)?;
            }
            self.emit("assign", vec![Arg::Reg(0), Arg::Int(-1)], span)?;
            for _ in 0..copies {
                self.emit("try_end", Vec::new(), span)?;
            }
        }

        // the step script: one branch per state (per copy, D3k-b: one branch set per copy, each
        // reading and writing that copy's globals; a single-copy flow keeps the one set)
        let outer_locals = std::mem::take(&mut self.locals);
        let outer_bools = self.bool_vars.clone();
        self.begin_block();
        let result = if multi {
            let mut result = Ok(());
            for i in 0..copies {
                run.copy = Some(i);
                let copy_state = self.flow_global_c(&feature, &name.text, "state", Some(i));
                result = self.flow_step_body(&mut run, &plan, &copy_state, span);
                if result.is_err() {
                    break;
                }
            }
            run.copy = None;
            result
        } else {
            self.flow_step_body(&mut run, &plan, &state, span)
        };
        let mut ops = self.end_block();
        self.locals = outer_locals;
        self.bool_vars = outer_bools;
        result?;
        // D3k-c: a mission-bound flow's step script steps only inside a mission. The guard wraps
        // the whole branch set (one test at step entry); the map stepper additionally cancels the
        // copies (see `flow_dispatch`), so a skipped step never leaves a run half-advanced there.
        if self.plan_mission_bound(&plan, &run) {
            self.flows_lock
                .set_mission_bound(&feature, &name.text, true);
            let mut guarded = vec![
                self.plain_op("try_begin", Vec::new(), false, false),
                self.plain_op(
                    "eq",
                    vec![Arg::Global(time::IN_MISSION.to_owned()), Arg::Int(1)],
                    false,
                    false,
                ),
            ];
            guarded.append(&mut ops);
            guarded.push(self.plain_op("try_end", Vec::new(), false, false));
            ops = guarded;
            // D3k-c: cancel every copy the same way the map stepper does - state to 0, and the pending due
            // timer to 0 when the flow has a time wait (`flow_dispatch` puts these in the map prelude and in
            // the `ti_before_mission_start` trigger).
            let has_time_wait = plan
                .states
                .iter()
                .any(|place| matches!(place.wait, Some(Wait::Time(_))));
            let mut cancel = Vec::new();
            for i in 0..copies {
                let copy = if multi { Some(i) } else { None };
                cancel.push(self.plain_op(
                    "assign",
                    vec![
                        self.flow_global_c(&feature, &name.text, "state", copy),
                        Arg::Int(0),
                    ],
                    false,
                    false,
                ));
                if has_time_wait {
                    cancel.push(self.plain_op(
                        "assign",
                        vec![
                            self.flow_global_c(&feature, &name.text, "due", copy),
                            Arg::Int(0),
                        ],
                        false,
                        false,
                    ));
                }
            }
            self.flow_mission_cancels
                .insert((feature.clone(), name.text.clone()), cancel);
        }
        self.flow_steps.push(step.clone());
        self.scripts.push((step, ops));
        // D5k-a: one hidden listener per event wait of this plan, registered with the event's own listeners
        // before `build_events` runs (it is called after every item), so an `emit` reaches it like any `on`.
        self.flow_event_listeners(&run, &plan)
    }

    /// D3k-c: is this plan mission-bound (M1-wait §1)? Conservatively: any state waits on the
    /// mission clock (a literal `seconds`/`minutes`/`frame` duration, or a constant resolving to
    /// one in its frame's file), or any kept local's kind is `agent` or a scene prop instance
    /// (`prop_instance`, the durable loop/param kind, or `prop` as event/record params write it)
    /// — an engine object that dies with the mission. `run.kinds` is complete by the time this
    /// runs (the start and step scripts are generated); a wait that does not resolve here simply
    /// does not bind (its own lowering reports it, as before).
    fn plan_mission_bound(&mut self, plan: &Plan, run: &FlowRun) -> bool {
        for ((_, _), (kind, _)) in &run.kinds {
            if matches!(
                kind.as_deref(),
                Some("agent") | Some("scene_prop") | Some("prop_instance") | Some("prop")
            ) {
                return true;
            }
        }
        let back = self.flow_enter(&plan.frames[0], 0);
        let mut bound = false;
        for place in &plan.states {
            let Some(Wait::Time(delay)) = &place.wait else { continue };
            let mission = match delay {
                Expr::Duration { unit, .. } => unit.clock() == Clock::Mission,
                Expr::Path(_) => {
                    self.flow_enter(&plan.frames[place.frame], place.frame);
                    self.duration_ticks(delay, "wait")
                        .map(|(clock, _, _)| clock == Clock::Mission)
                        .unwrap_or(false)
                }
                _ => false,
            };
            if mission {
                bound = true;
                break;
            }
        }
        self.flow_place(back);
        bound
    }

    fn flow_step_body(
        &mut self,
        run: &mut FlowRun,
        plan: &Plan,
        state: &Arg,
        span: Span,
    ) -> Result<(), Error> {
        let local = |name: &str| Arg::Local(name.to_owned());
        self.emit("assign", vec![local(STATE_NOW), state.clone()], span)?;
        if plan.turns {
            // the `while` idiom (`Ctx::while_stmt`): the bound is read again every turn, and only a path going back
            // to the head of a loop raises it
            self.emit(
                "assign",
                vec![local(TURNS_END), Arg::Int(TURNS_PER_STEP)],
                span,
            )?;
            self.emit(
                "try_for_range",
                vec![local(TURN), Arg::Int(0), local(TURNS_END)],
                span,
            )?;
            self.emit("assign", vec![local(TURNS_END), Arg::Int(0)], span)?;
        }
        for (index, place) in plan.states.iter().enumerate() {
            let k = index as i64 + 1;
            let at = place.span;
            self.flow_enter(&plan.frames[place.frame], place.frame);
            self.emit("try_begin", Vec::new(), at)?;
            self.emit("eq", vec![local(STATE_NOW), Arg::Int(k)], at)?;
            let chain = plan.chain(place.frame, &place.scopes);
            let mut names: BTreeMap<usize, Scopes> = chain
                .iter()
                .map(|(frame, scopes)| (*frame, vec![BTreeMap::new(); scopes.len()]))
                .collect();
            for kept in &place.keeps {
                let (frame, name) = kept;
                let (kind, is_bool) = run
                    .kinds
                    .get(&(k, kept.clone()))
                    .cloned()
                    .unwrap_or((None, false));
                let native = format!(":{}{name}", frame_prefix(*frame));
                self.emit(
                    "assign",
                    vec![Arg::Local(native.clone()), self.flow_kept(run, kept)],
                    at,
                )?;
                if is_bool {
                    self.bool_vars.insert(native.clone());
                } else {
                    self.bool_vars.remove(&native);
                }
                let scopes = chain
                    .iter()
                    .find(|(number, _)| number == frame)
                    .map(|(_, scopes)| *scopes);
                let level = scopes
                    .and_then(|s| s.iter().rposition(|scope| scope.contains(name)))
                    .unwrap_or(0);
                if let Some(scope) = names
                    .get_mut(frame)
                    .and_then(|scopes| scopes.get_mut(level))
                {
                    scope.insert(
                        name.clone(),
                        Local {
                            name: native,
                            kind,
                            certain: false,
                        },
                    );
                }
            }
            self.locals = names.remove(&place.frame).unwrap_or_default();
            run.frame = place.frame;
            run.outer = names;
            if let Some(what) = &place.wait {
                self.flow_resume(run, plan, place.frame, k, what, at)?;
            }
            self.emit("assign", vec![state.clone(), Arg::Int(-k)], at)?;
            self.flow_code(run, plan, &place.code, k)?;
            self.emit("try_end", Vec::new(), at)?;
        }
        self.flow_enter(&plan.frames[0], 0);
        if plan.turns {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.flow_over(state, span)
    }

    /// The global a local is kept in between two states (per copy for a `max N > 1` flow:
    /// `$uw_F_f__copy<i>__l_<name>`, see [`Ctx::flow_global_c`]).
    fn flow_kept(&self, run: &FlowRun, (frame, name): &Name) -> Arg {
        let inside = if *frame == 0 {
            format!("l_{name}")
        } else {
            format!("c{frame}_{name}")
        };
        let part = match run.copy {
            None => inside,
            Some(i) => format!("copy{i}__{inside}"),
        };
        self.flow_global(&run.feature, &run.name, &part)
    }

    /// After a step: a path that went to no other state (the end, a `return`) left the state at `-k`; the flow is over.
    fn flow_over(&mut self, state: &Arg, span: Span) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("lt", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("assign", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// The steps of state `k`, up to where each path goes to another state or ends.
    fn flow_code(
        &mut self,
        run: &mut FlowRun,
        plan: &Plan,
        code: &Code,
        k: i64,
    ) -> Result<(), Error> {
        let locals = self.locals.clone();
        let bools = self.bool_vars.clone();
        let (frame, outer) = (run.frame, run.outer.clone());
        // where the steps of another file start in this script, and the line that waits for them
        let mut foreign: Option<(usize, u32)> = None;
        let mut pending: Block = Vec::new();
        for item in &code.items {
            if let Item::Do(stmt) = item {
                pending.push(stmt.clone());
                continue;
            }
            self.stmts(&std::mem::take(&mut pending))?;
            match item {
                Item::Do(_) => {}
                Item::Enter => self.locals.push(BTreeMap::new()),
                Item::Leave => {
                    self.locals.pop();
                }
                Item::Give { value, span } => self.flow_give(run, plan, value, *span)?,
                Item::Call { frame, call } => {
                    let root = &plan.frames[0].def.path;
                    if foreign.is_none()
                        && self.path == *root
                        && plan.frames[*frame].def.path != *root
                    {
                        foreign =
                            Some((self.block_lines.last().map_or(0, Vec::len), call.span.line));
                    }
                    self.flow_call(run, plan, call, *frame)?;
                }
                Item::Bounds {
                    counter,
                    end,
                    lo,
                    hi,
                    span,
                } => {
                    // whole numbers, like the bounds of every `for` (`Ctx::for_head`)
                    for (name, value) in [(counter, lo), (end, hi)] {
                        let value = self.expr(value)?;
                        let value = self.to_engine(value, *span)?;
                        let native = format!(":{}{name}", self.local_prefix);
                        self.emit(
                            "store_mul",
                            vec![Arg::Local(native.clone()), value, Arg::Int(1000)],
                            *span,
                        )?;
                        self.declare_local(name, &native, None);
                    }
                }
                Item::EngineCount {
                    count,
                    kind,
                    op,
                    args,
                    span,
                } => self.flow_engine_count(count, kind, op, args, *span)?,
                Item::EngineTake {
                    var,
                    kind,
                    op,
                    args,
                    index,
                    found,
                    span,
                } => self.flow_engine_take(var, kind, op, args, index, found, *span)?,
            }
        }
        self.stmts(&pending)?;
        match &code.term {
            Term::End => {}
            Term::To(target) => self.flow_go(run, plan, *target, k)?,
            Term::If {
                cond,
                then,
                otherwise,
                span,
            } => {
                self.emit("try_begin", Vec::new(), *span)?;
                self.cond(cond)?;
                let empty = |code: &Code| code.items.is_empty() && matches!(code.term, Term::End);
                let (has_else, guard) = (!empty(otherwise), !empty(otherwise) && !empty(then));
                if guard {
                    // only the condition chooses the branch (`Ctx::guarded_body`)
                    self.emit("try_begin", Vec::new(), *span)?;
                }
                self.locals.push(BTreeMap::new());
                self.flow_code(run, plan, then, k)?;
                self.locals.pop();
                if guard {
                    self.emit("try_end", Vec::new(), *span)?;
                }
                if has_else {
                    self.emit("else_try", Vec::new(), *span)?;
                    self.locals.push(BTreeMap::new());
                    self.flow_code(run, plan, otherwise, k)?;
                    self.locals.pop();
                }
                self.emit("try_end", Vec::new(), *span)?;
            }
        }
        if let (Some((from, line)), Some(lines)) = (foreign, self.block_lines.last_mut()) {
            // a script has one source file (`ScriptOrigin`): steps of another one show the `wait` that brought them in
            lines[from..].fill(line);
            self.cur_line = line;
        }
        self.locals = locals;
        self.bool_vars = bools;
        self.flow_enter(&plan.frames[frame], frame);
        (run.frame, run.outer) = (frame, outer);
        Ok(())
    }

    // SAL-A12 (merge note for SAL-A13, nested `wait f()` copy addressing): the two hooks below
    // are deliberately separate small functions, not woven into `flow_code`'s other items.
    // They need no copy addressing of their own — the counter and count they read/write are
    // ordinary kept locals, which `flow_kept` already saves per copy — so a copy-aware change
    // to frame items should not have to touch them beyond sharing `run.copy` if it ever must.

    /// The arguments of an engine walk, worked out as [`Ctx::for_head`] works out a plain
    /// loop's: a path as the value it names, anything else as an engine value. The kind word
    /// must not be a local of this branch (a `let agent` the planner's scopes did not hold,
    /// e.g. one a waited frame brought in): the walk then means the kind, as in a plain loop.
    fn flow_engine_args(
        &mut self,
        kind: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Vec<Arg>, Error> {
        if self.local(kind).is_some() {
            return Err(self.error(span, FOR_HELP));
        }
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            out.push(match arg {
                Expr::Path(path) => self.value_path_in(path, true)?,
                other => self.engine_value(other)?,
            });
        }
        Ok(out)
    }

    /// SAL-A12: count one engine walk into `count` (thousandths, like every hidden counter):
    /// the loop's bound, read once at its head like a range's. Nothing else is kept — the
    /// objects themselves are re-walked per turn ([`Ctx::flow_engine_take`]), because a
    /// snapshot's storage has no honest size: the kit names no maximum for agents, parties or
    /// prop instances, and a capped block would drop the rest in silence.
    fn flow_engine_count(
        &mut self,
        count: &str,
        kind: &str,
        op: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<(), Error> {
        let mut head = vec![self.temp()];
        head.extend(self.flow_engine_args(kind, args, span)?);
        let native = format!(":{}{count}", self.local_prefix);
        self.emit("assign", vec![Arg::Local(native.clone()), Arg::Int(0)], span)?;
        self.emit(op, head, span)?;
        self.emit("val_add", vec![Arg::Local(native.clone()), Arg::Int(1000)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.declare_local(count, &native, None);
        Ok(())
    }

    /// SAL-A12: bind `var` (with the walk's kind) to the `index`-th object of the engine
    /// walk *now*, and set `found` (thousandths) when there is one. The walk runs to its end
    /// every turn — objects are few next to a `wait`, and a `wait`less turn is already capped
    /// per step by the plan's turns — so an object gone since the count simply shifts the
    /// later turns by one index, and a turn past the walk's (shrunken) end finds nothing and
    /// its body does not run. The variable starts at `-1` (`none`), as a local no turn filled.
    fn flow_engine_take(
        &mut self,
        var: &str,
        kind: &str,
        op: &str,
        args: &[Expr],
        index: &str,
        found: &str,
        span: Span,
    ) -> Result<(), Error> {
        let mut head = vec![self.temp()];
        head.extend(self.flow_engine_args(kind, args, span)?);
        let Some(item) = head.first().cloned() else {
            return Err(self.error(span, FOR_HELP));
        };
        let index_native = self
            .local(index)
            .ok_or_else(|| self.error(span, "the loop's counter is not in scope here"))?;
        let (var_native, found_native) = (
            format!(":{}{var}", self.local_prefix),
            format!(":{}{found}", self.local_prefix),
        );
        let seen = self.temp();
        let at = |arg: &Arg| arg.clone();
        self.emit("assign", vec![Arg::Local(var_native.clone()), Arg::Int(-1)], span)?;
        self.emit("assign", vec![Arg::Local(found_native.clone()), Arg::Int(0)], span)?;
        self.emit("assign", vec![at(&seen), Arg::Int(0)], span)?;
        self.emit(op, head, span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("eq", vec![Arg::Local(found_native.clone()), Arg::Int(0)], span)?;
        self.emit("eq", vec![seen.clone(), Arg::Local(index_native)], span)?;
        self.emit("assign", vec![Arg::Local(var_native.clone()), item], span)?;
        self.emit(
            "assign",
            vec![Arg::Local(found_native.clone()), Arg::Int(1000)],
            span,
        )?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("val_add", vec![seen, Arg::Int(1000)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.declare_local(var, &var_native, Some(kind.to_owned()));
        self.declare_local(found, &found_native, None);
        Ok(())
    }

    /// `wait f(x)`: the arguments are worked out here and become the parameters of `frame`, whose steps follow.
    fn flow_call(
        &mut self,
        run: &mut FlowRun,
        plan: &Plan,
        call: &Call,
        frame: usize,
    ) -> Result<(), Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let shown = parts.join(".");
        let params = self.fn_params[&plan.frames[frame].flow].clone();
        let args = self.ordered_args(&parts, params.names.len(), call)?;
        let prefix = frame_prefix(frame);
        let mut text_since: Option<usize> = None;
        // bound under names of their own until all are there: an argument never reads a parameter, and a text or a
        // position already bound keeps its register
        self.locals.push(BTreeMap::new());
        for (index, (param, arg)) in params.names.iter().zip(&args).enumerate() {
            let at = arg.span();
            let bound = format!("{prefix}{param}");
            if let Some(list_kind) = params.lists[index].clone() {
                let local = self.list_local();
                let list = self.list_arg(arg, param, &list_kind)?;
                for (part, value) in ["holder", "base", "len"].into_iter().zip(list) {
                    self.emit(
                        "assign",
                        vec![Arg::Local(format!("{local}_{part}")), value],
                        at,
                    )?;
                }
                self.declare_local(&bound, &local, Some(list_kind));
                continue;
            }
            if params.positions[index] {
                let reg = self.inline_pos_param(arg, param)?;
                self.declare_local(&bound, &reg, Some(POSITION_KIND.to_owned()));
                continue;
            }
            let value = self.expr(arg)?;
            if params.texts[index] != is_text_arg(&value) {
                let message = if params.texts[index] {
                    format!(
                        "'{shown}' takes a text here: write it in quotes (`\"{{n}}\"` shows a number)"
                    )
                } else {
                    format!(
                        "'{shown}' takes no text for '{param}': write `{param}: text` in the `fn`"
                    )
                };
                return Err(self.error(at, &message));
            }
            if params.texts[index] {
                self.let_text(&bound, value, at)?;
                text_since.get_or_insert(self.text_clobbers);
                continue;
            }
            let native = format!(":{bound}");
            self.emit("assign", vec![Arg::Local(native.clone()), value], at)?;
            if params.scalars[index].as_deref() == Some("bool") {
                self.bool_vars.insert(native.clone());
            }
            let kind = params.kinds[index]
                .clone()
                .filter(|_| params.scalars[index].is_none());
            self.declare_local(&bound, &native, kind);
        }
        if text_since.is_some_and(|calls| calls != self.text_clobbers) {
            return Err(self.error(
                call.span,
                &format!(
                    "an argument of '{shown}' calls a function after a text argument, and the call reuses the string \
                     registers; work that argument out into a `let` before the call"
                ),
            ));
        }
        let bound = self.locals.pop().unwrap_or_default();
        if let Some(value) = plan.frames[frame]
            .caller
            .as_ref()
            .and_then(|caller| caller.value.clone())
        {
            let body = &plan.frames[frame].def.body;
            if !block_always_returns_value(body) || bare_return(body).is_some() {
                // a path that ends without a value gives 0, false or `none`, never what the last call gave
                let kind = self.fn_kinds.get(&plan.frames[frame].flow).cloned();
                let native = format!(":{}{value}", frame_prefix(run.frame));
                let nothing = if kind.is_some() { -1 } else { 0 };
                self.emit(
                    "assign",
                    vec![Arg::Local(native.clone()), Arg::Int(nothing)],
                    call.span,
                )?;
                self.declare_local(&value, &native, kind);
            }
        }
        let own = bound
            .into_iter()
            .map(|(name, local)| (name[prefix.len()..].to_owned(), local))
            .collect();
        run.outer
            .insert(run.frame, std::mem::replace(&mut self.locals, vec![own]));
        run.frame = frame;
        self.flow_enter(&plan.frames[frame], frame);
        Ok(())
    }

    /// `return e`: the value goes to the line that waits for this frame. Nobody waits for the flow itself: `e` is
    /// still worked out, as in any function.
    fn flow_give(
        &mut self,
        run: &mut FlowRun,
        plan: &Plan,
        value: &Expr,
        span: Span,
    ) -> Result<(), Error> {
        let frame = &plan.frames[run.frame];
        let is_bool = self.bool_fns.contains(&frame.flow) && !matches!(value, Expr::Bool { .. });
        let given = if is_bool {
            self.cond_value(value)?
        } else if self.is_position_expr(value) || matches!(value, Expr::Tuple { .. }) {
            return Err(self.error(span, GIVES));
        } else {
            self.lang_value(value)?
        };
        if is_text_arg(&given) {
            return Err(self.error(span, GIVES));
        }
        let waiting = frame
            .caller
            .as_ref()
            .and_then(|caller| Some((caller.frame, caller.value.clone()?)));
        let Some((caller, name)) = waiting else {
            if matches!(given, Arg::Int(_)) {
                return Ok(());
            }
            // the kit warns about a local nobody reads unless its name starts with `unused`
            return self.emit(
                "assign",
                vec![Arg::Local(":unused_uw_flow_value".to_owned()), given],
                span,
            );
        };
        let native = format!(":{}{name}", frame_prefix(caller));
        self.emit("assign", vec![Arg::Local(native.clone()), given], span)?;
        let kind = self.fn_kinds.get(&frame.flow).cloned();
        if let Some(scope) = run
            .outer
            .get_mut(&caller)
            .and_then(|scopes| scopes.last_mut())
        {
            scope.insert(
                name,
                Local {
                    name: native,
                    kind,
                    certain: false,
                },
            );
        }
        Ok(())
    }

    /// State `from` hands over to another one, unless the flow was cancelled meanwhile: the locals that one reads are
    /// saved; a `wait` starts (its due time is set), any other state runs on at once.
    fn flow_go(
        &mut self,
        run: &mut FlowRun,
        plan: &Plan,
        to: usize,
        from: i64,
    ) -> Result<(), Error> {
        let target = &plan.states[to];
        let k = to as i64 + 1;
        let at = target.span;
        let state = self.flow_global_c(&run.feature, &run.name, "state", run.copy);
        self.emit("try_begin", Vec::new(), at)?;
        self.emit("eq", vec![state.clone(), Arg::Int(-from)], at)?;
        self.emit("assign", vec![state, Arg::Int(k)], at)?;
        match &target.wait {
            Some(Wait::Time(delay)) => {
                let (clock, ticks, _) = self.duration_ticks(delay, "wait")?;
                let now = self.clock_now(clock, at)?;
                let due = self.flow_global_c(&run.feature, &run.name, "due", run.copy);
                self.emit("store_add", vec![due, now, Arg::Int(ticks)], at)?;
            }
            Some(Wait::Until(_)) | None => {}
            Some(Wait::On { .. }) => {
                // an event wait starts empty: an event stored by an earlier visit to this state (a cancelled or
                // restarted run, a loop turn) must not resume it -- only one that arrives while it waits counts
                let frame_feature = &plan.frames[target.frame].flow.0;
                let flag = self.ev_flag_var(&run.feature, &run.name, k, run.copy);
                self.emit(
                    "assign",
                    vec![self.ev_global(frame_feature, &flag), Arg::Int(0)],
                    at,
                )?;
            }
        }
        for kept in &target.keeps {
            let (frame, name) = kept;
            let scopes = if *frame == run.frame {
                Some(&self.locals)
            } else {
                run.outer.get(frame)
            };
            let Some(Local {
                name: native, kind, ..
            }) = scopes
                .and_then(|scopes| scopes.iter().rev().find_map(|scope| scope.get(name)))
                .cloned()
            else {
                continue;
            };
            let held = match kind.as_deref() {
                Some(TEXT_KIND) => Some("text"),
                Some(POSITION_KIND) => Some("a position"),
                Some(TUPLE_KIND) => Some("a tuple"),
                Some(kind) if is_list_kind(kind) => Some("a list"),
                _ => None,
            };
            if let Some(held) = held {
                // a name of a frame that waits for this one crosses the whole `wait f()` written there
                let mut waits = None;
                let mut inner = run.frame;
                while inner != *frame {
                    let Some(caller) = &plan.frames[inner].caller else {
                        break;
                    };
                    (waits, inner) = (Some(caller.span), caller.frame);
                }
                self.flow_enter(&plan.frames[*frame], *frame);
                return Err(self.error_coded(
                    crate::error::E5_REGISTER_LIFETIME,
                    waits.unwrap_or(at),
                    &format!(
                        "`{name}` holds {held} across a `wait`, which v1 does not allow\n\
                         keep it in a `var` (saved) or build it again after the wait"
                    ),
                ));
            }
            let is_bool = self.bool_vars.contains(&native);
            run.kinds
                .entry((k, kept.clone()))
                .or_insert((kind, is_bool));
            self.emit(
                "assign",
                vec![self.flow_kept(run, kept), Arg::Local(native)],
                at,
            )?;
        }
        if target.wait.is_none() {
            if from > plan.states.len() as i64 {
                // the start script: the step script has the rest
                self.emit(
                    "call_script",
                    vec![Arg::Name(format!("script_{}", run.step))],
                    at,
                )?;
            } else {
                self.emit(
                    "assign",
                    vec![Arg::Local(STATE_NOW.to_owned()), Arg::Int(k)],
                    at,
                )?;
                if k <= from {
                    self.emit(
                        "assign",
                        vec![Arg::Local(TURNS_END.to_owned()), Arg::Int(TURNS_PER_STEP)],
                        at,
                    )?;
                }
            }
        }
        self.emit("try_end", Vec::new(), at)
    }

    /// The test that a wait is over, inside its branch of the step script.
    fn flow_resume(
        &mut self,
        run: &FlowRun,
        plan: &Plan,
        frame: usize,
        k: i64,
        what: &Wait,
        at: Span,
    ) -> Result<(), Error> {
        match what {
            Wait::Time(delay) => {
                let (clock, _, _) = self.duration_ticks(delay, "wait")?;
                let now = self.clock_now(clock, at)?;
                self.emit(
                    "ge",
                    vec![now, self.flow_global_c(&run.feature, &run.name, "due", run.copy)],
                    at,
                )
            }
            Wait::Until(cond) => self.when_cond(cond, "wait until"),
            Wait::On { call, .. } => self.flow_resume_event(run, plan, frame, k, call, at),
        }
    }

    /// An event wait is over when its hidden listener has stored an event (see [`Ctx::flow_event_listeners`]):
    /// the flag is the test, like `wait until`'s condition. On the way over, the bound names are filled from the
    /// stored values and the flag is cleared, so the next event (even in a loop) starts from empty. A failed
    /// flag test leaves the branch at once, before anything is filled or cleared.
    fn flow_resume_event(
        &mut self,
        run: &FlowRun,
        plan: &Plan,
        frame: usize,
        k: i64,
        call: &Call,
        at: Span,
    ) -> Result<(), Error> {
        let frame_feature = &plan.frames[frame].flow.0;
        let flag = self.ev_flag_var(&run.feature, &run.name, k, run.copy);
        let flag_global = self.ev_global(frame_feature, &flag);
        self.emit("neq", vec![flag_global.clone(), Arg::Int(0)], at)?;
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let key = self.event_key(&parts).ok_or_else(|| {
            self.error(at, &format!("event `{}` has no declared parameters (internal planner mismatch)", parts.join(".")))
        })?;
        let params = self.fn_params.get(&key).cloned().ok_or_else(|| {
            self.error(at, &format!("event `{}` has no declared parameters (internal planner mismatch)", parts.join(".")))
        })?;
        for (index, arg) in call.args.iter().enumerate() {
            let Expr::Path(path) = arg else {
                return Err(self.error(at, "the planner checked it is a name"));
            };
            let bound = &path.parts[0].text;
            if bound != "_" {
                let var = self.ev_param_var(&run.feature, &run.name, k, index, run.copy);
                let native = format!(":{}{bound}", frame_prefix(frame));
                self.emit(
                    "assign",
                    vec![
                        Arg::Local(native.clone()),
                        self.ev_global(frame_feature, &var),
                    ],
                    at,
                )?;
                let kind = params
                    .kinds
                    .get(index)
                    .cloned()
                    .flatten()
                    .filter(|kind| !matches!(kind.as_str(), "number" | "bool"));
                self.declare_local(bound, &native, kind);
                if params.scalars.get(index).and_then(|s| s.as_deref()) == Some("bool") {
                    self.bool_vars.insert(native);
                } else {
                    self.bool_vars.remove(&native);
                }
            }
        }
        self.emit("assign", vec![flag_global, Arg::Int(0)], at)
    }

    /// D5k-a: the hidden listener of every event wait in `plan`, made with the event machinery
    /// ([`Ctx::listener_item`]) so its `when` is tested at the `emit` and it runs among the event's listeners
    /// in written order. Its body is synthetic: while this flow is at that state and nothing is pending yet,
    /// store each bound value and set the flag (busy → dropped, see the module doc). The pending and state
    /// globals are not `var`s anyone wrote, so their names are entered in `globals` for the body's lowering
    /// and taken out again right after; a name a written `var` already owns is left as it is.
    fn flow_event_listeners(&mut self, run: &FlowRun, plan: &Plan) -> Result<(), Error> {
        for (index, place) in plan.states.iter().enumerate() {
            let k = index as i64 + 1;
            let Some(Wait::On { call, when }) = &place.wait else {
                continue;
            };
            let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
            // The wait was written in its frame's file, so an unqualified event name resolves there,
            // not in the outer flow's file (SAL-A13): a waited flow of another file waits on its own
            // file's event, and resolving from here would miss it and never register this listener.
            let back = self.flow_enter(&plan.frames[place.frame], place.frame);
            if self.event_key(&parts).is_none() {
                self.flow_place(back);
                continue; // a waited flow: the planner wrote its steps out, there is no event to hear
            }
            let at = place.span;
            let frame_feature = plan.frames[place.frame].flow.0.clone();
            let outer_feature = run.feature.clone();
            // the bound names, as the listener's parameters (all of the event's values, or none)
            let mut bound: Vec<(Ident, Option<Ident>)> = Vec::with_capacity(call.args.len());
            for arg in &call.args {
                let Expr::Path(path) = arg else {
                    return Err(self.error(at, "the planner checked it is a name"));
                };
                bound.push((path.parts[0].clone(), None));
            }
            let path_of = |names: &[String]| Path {
                parts: names
                    .iter()
                    .map(|text| Ident {
                        text: text.clone(),
                        span: at,
                    })
                    .collect(),
                span: at,
            };
            let number = |milli: i64| Expr::Number { milli, span: at };
            let is = |left: Path, right: Expr| Expr::Binary {
                op: BinOp::Eq,
                left: Box::new(Expr::Path(left)),
                right: Box::new(right),
                span: at,
            };
            // D3k-b: one guard per copy, chained else-if so an event wakes only the first copy
            // waiting at this state (the rest keep waiting; a second event wakes the next). A
            // single-copy flow builds exactly the one guard it always did.
            let copies = self.flow_copies(&outer_feature, &run.name);
            let copy_of = |i: i64| if copies <= 1 { None } else { Some(i) };
            let mut otherwise: Option<Block> = None;
            let mut names: Vec<(String, String)> = Vec::new();
            for i in (0..copies.max(1)).rev() {
                let copy = copy_of(i);
                let flag_var = self.ev_flag_var(&outer_feature, &run.name, k, copy);
                let state_var = match copy {
                    None => format!("{}__state", run.name),
                    Some(i) => format!("{}__copy{i}__state", run.name),
                };
                let flag_path = path_of(&[flag_var.clone()]);
                // the flow's state, read in the wait's file: its own name there, or `feature.name` from another file
                let state_path = if frame_feature == outer_feature {
                    path_of(&[state_var.clone()])
                } else {
                    path_of(&[outer_feature.clone(), state_var.clone()])
                };
                let mut inner: Block = bound
                    .iter()
                    .enumerate()
                    .map(|(index, (name, _))| {
                        let var = self.ev_param_var(&outer_feature, &run.name, k, index, copy);
                        Stmt::Assign {
                            place: path_of(&[var]),
                            op: AssignOp::Set,
                            value: Expr::Path(path_of(&[name.text.clone()])),
                            span: at,
                        }
                    })
                    .collect();
                inner.push(Stmt::Assign {
                    place: flag_path.clone(),
                    op: AssignOp::Set,
                    value: number(1000),
                    span: at,
                });
                // the state global holds the plain state number (`k`), not a UW thousandths value, so the synthetic
                // comparison uses that many thousandths (`k` milli): a written `== k` would compare against `k * 1000`
                let cond = Expr::Binary {
                    op: BinOp::And,
                    left: Box::new(is(state_path, number(k))),
                    right: Box::new(is(flag_path, number(0))),
                    span: at,
                };
                otherwise = Some(vec![Stmt::If {
                    cond,
                    then: inner,
                    otherwise,
                    span: at,
                }]);
                names.push((frame_feature.clone(), flag_var));
                names.push((outer_feature.clone(), state_var));
                for index in 0..bound.len() {
                    names.push((
                        frame_feature.clone(),
                        self.ev_param_var(&outer_feature, &run.name, k, index, copy),
                    ));
                }
            }
            let body: Block = otherwise.unwrap_or_default();
            // let the synthetic body name the pending and state globals, in the wait's file
            let mut entered: Vec<(String, String)> = Vec::new();
            for key in names {
                if !self.globals.contains_key(&key) {
                    self.globals.insert(key.clone(), None);
                    entered.push(key);
                }
            }
            let bools = self.bool_vars.clone();
            let reg = self.cur_fn_reg.take();
            let result = self.listener_item(&call.callee, &bound, when.as_ref(), &body, at);
            self.bool_vars = bools;
            self.cur_fn_reg = reg;
            self.flow_place(back);
            for key in entered {
                self.globals.remove(&key);
            }
            result?;
        }
        Ok(())
    }

    /// `script_uw_flow_step` and its two callers: the mission dispatcher (every frame) and an interval-0 simple
    /// trigger (the map). D3k-c: when a mission-bound flow exists, the mission side first writes
    /// `$uw_in_mission = 1` (every frame, in this dispatcher part) and the map side calls
    /// `script_uw_flow_map` instead, which cancels the mission-bound copies when the flag still
    /// reads 1 from the last mission frame (the kit has no mission-end trigger) and clears it.
    pub(super) fn flow_dispatch(&mut self) {
        if self.flow_steps.is_empty() {
            return;
        }
        let ops: Vec<Op> = self
            .flow_steps
            .iter()
            .map(|step| {
                self.plain_op(
                    "call_script",
                    vec![Arg::Name(format!("script_{step}"))],
                    false,
                    false,
                )
            })
            .collect();
        let count = ops.len();
        self.scripts.push((FLOW_STEP.to_owned(), ops));
        let any_bound = !self.flow_mission_cancels.is_empty();
        if any_bound {
            self.frame.push(self.plain_op(
                "assign",
                vec![Arg::Global(time::IN_MISSION.to_owned()), Arg::Int(1)],
                false,
                false,
            ));
        }
        self.frame.push(self.plain_op(
            "call_script",
            vec![Arg::Name(format!("script_{FLOW_STEP}"))],
            false,
            false,
        ));
        self.frame_items.push(time::FrameItem {
            file: "(flows)".to_owned(),
            line: 0,
            what: format!("flow steps ({count} flow(s); also every map frame)"),
            ops: if any_bound { 2 + count } else { 1 + count },
        });
        if any_bound {
            let mut map = vec![
                self.plain_op("try_begin", Vec::new(), false, false),
                self.plain_op(
                    "eq",
                    vec![Arg::Global(time::IN_MISSION.to_owned()), Arg::Int(1)],
                    false,
                    false,
                ),
            ];
            map.extend(self.flow_mission_cancels.values().flatten().cloned());
            map.push(self.plain_op(
                "assign",
                vec![Arg::Global(time::IN_MISSION.to_owned()), Arg::Int(0)],
                false,
                false,
            ));
            map.push(self.plain_op("try_end", Vec::new(), false, false));
            map.push(self.plain_op(
                "call_script",
                vec![Arg::Name(format!("script_{FLOW_STEP}"))],
                false,
                false,
            ));
            self.scripts.push((FLOW_MAP.to_owned(), map));
            self.flow_map_trigger = Some(self.plain_op(
                "call_script",
                vec![Arg::Name(format!("script_{FLOW_MAP}"))],
                false,
                false,
            ));
        } else {
            self.flow_map_trigger = Some(self.plain_op(
                "call_script",
                vec![Arg::Name(format!("script_{FLOW_STEP}"))],
                false,
                false,
            ));
        }
    }
}
