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

use super::flow_plan::{Code, Item, Plan, Planner, Term};
use super::tuple::TUPLE_KIND;
use super::*;
use crate::ast::Wait;

/// The script that calls every flow's step script.
pub const FLOW_STEP: &str = "uw_flow_step";
/// The local holding the state whose branch of the step script runs next.
const STATE_NOW: &str = ":_uw_flow_state";
/// The counter and the bound of the step script's loop (only in a flow with a loop that waits).
// the kit warns about a local nobody reads unless its name starts with `unused` (process_operations.py:456)
const TURN: &str = ":unused_uw_flow_turn";
const TURNS_END: &str = ":_uw_flow_turns";
/// The most turns of a waiting loop one step runs without meeting a `wait`. The next step goes on from there, so such
/// a loop neither freezes the game nor loses a turn.
const TURNS_PER_STEP: i64 = 100;

/// A flow function, known from the declarations.
#[derive(Debug, Clone)]
pub(super) struct FlowInfo {
    /// The handle's flow number (1, 2, …, in declaration order).
    pub fid: i64,
}

/// True when `wait` appears anywhere in the block (an `after` block is its own body and does not count).
pub(super) fn block_waits(body: &[Stmt]) -> Option<Span> {
    body.iter().find_map(|stmt| match stmt {
        Stmt::Wait { span, .. } => Some(*span),
        Stmt::If { then, otherwise, .. } => block_waits(then).or_else(|| otherwise.as_ref().and_then(|o| block_waits(o))),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_waits(body),
        _ => None,
    })
}

/// The flow being lowered.
struct FlowRun {
    feature: String,
    name: String,
    /// Its step script.
    step: String,
    /// What each kept local of each state holds: its kind, and whether it is a bool.
    kinds: BTreeMap<(i64, String), (Option<String>, bool)>,
}

impl Ctx<'_> {
    /// The flow a call names (`f`, `mill.f`), if it is one.
    pub(super) fn flow_of(&self, parts: &[String]) -> Option<(String, String, FlowInfo)> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return None,
        };
        let info = self.flows.get(&key)?.clone();
        Some((key.0, key.1, info))
    }

    fn flow_global(&self, feature: &str, name: &str, part: &str) -> Arg {
        Arg::Global(format!("$uw_{}_{name}__{part}", self.pre(feature)))
    }

    /// E-M1-01: a flow is never called like a plain function.
    pub(super) fn plain_flow_call(&self, parts: &[String], span: Span) -> Result<(), Error> {
        if self.allow_flow_call {
            return Ok(());
        }
        let Some((_, name, _)) = self.flow_of(parts) else { return Ok(()) };
        let shown = parts.join(".");
        Err(self.error(
            span,
            &format!(
                "`{name}` waits, so it cannot be called like a normal function\n\
                 help: `start {shown}(..)` runs it alongside and returns a `flow`"
            ),
        ))
    }

    /// `start f(x)`: runs the flow up to its first `wait`; the value is its handle (`none` when it is already
    /// running).
    pub(super) fn start_flow(&mut self, call: &Call, span: Span) -> Result<Arg, Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let shown = parts.join(".");
        let Some((script, arity, _)) = self.user_fn(&parts) else {
            return Err(self.error(span, &format!("`start` runs a function written with `fn`; '{shown}' is not one")));
        };
        if self.flow_of(&parts).is_none() {
            return Err(self.error(
                span,
                &format!("`{shown}` has no `wait`, so it is not a flow: call it as `{shown}(..)`"),
            ));
        }
        if self.continuous {
            return Err(self.error(
                span,
                "`start` inside an every-frame block would try again on every frame; start it from a listener",
            ));
        }
        self.allow_flow_call = true;
        let result = self.emit_user_call(&parts, &script, arity, call);
        self.allow_flow_call = false;
        result?;
        let handle = self.temp();
        self.emit("assign", vec![handle.clone(), Arg::Reg(0)], span)?;
        Ok(handle)
    }

    /// `f.count` (0 or 1 with `max 1`) as a UW number.
    pub(super) fn flow_count(&mut self, feature: &str, name: &str, span: Span) -> Result<Arg, Error> {
        let dest = self.temp();
        self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("neq", vec![self.flow_global(feature, name, "state"), Arg::Int(0)], span)?;
        self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        Ok(dest)
    }

    /// `f.cancel_all()`: no copy of `f` goes on.
    pub(super) fn flow_cancel_all(&mut self, feature: &str, name: &str, span: Span) -> Result<(), Error> {
        self.emit("assign", vec![self.flow_global(feature, name, "state"), Arg::Int(0)], span)
    }

    /// `h.running` (true while the flow the handle names goes on) or `h.cancel()` on a handle: one test per flow
    /// of the mod, since a handle may name any of them. `none` (-1) names no flow.
    pub(super) fn flow_handle(&mut self, handle: Arg, cancel: bool, span: Span) -> Result<Option<Arg>, Error> {
        let flows: Vec<(String, String, i64)> =
            self.flows.iter().map(|((feature, name), info)| (feature.clone(), name.clone(), info.fid)).collect();
        let dest = if cancel { None } else { Some(self.temp()) };
        if let Some(dest) = &dest {
            self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
        }
        for (feature, name, fid) in flows {
            let state = self.flow_global(&feature, &name, "state");
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("eq", vec![handle.clone(), Arg::Int(fid)], span)?;
            match &dest {
                Some(dest) => {
                    self.emit("neq", vec![state, Arg::Int(0)], span)?;
                    self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
                }
                None => self.emit("assign", vec![state, Arg::Int(0)], span)?,
            }
            self.emit("try_end", Vec::new(), span)?;
        }
        Ok(dest)
    }

    /// The body of a flow's start script (the parameters are already taken) and its step script.
    pub(super) fn flow_body(&mut self, name: &Ident, body: &Block) -> Result<(), Error> {
        self.flow_scripts(name, body).map_err(|error| Error { message: flow_names::written(&error.message), ..error })
    }

    fn flow_scripts(&mut self, name: &Ident, body: &Block) -> Result<(), Error> {
        let feature = self.feature.clone();
        let info = self.flows[&(feature.clone(), name.text.clone())].clone();
        let params: Vec<String> = self.locals.last().map(|scope| scope.keys().cloned().collect()).unwrap_or_default();
        let body = flow_names::unshadowed(self, &params, body);
        let plan = Planner::new(self).plan(params, &body)?;
        let state = self.flow_global(&feature, &name.text, "state");
        let span = name.span;
        let step = format!("uw_{}_{}__step", self.pre(&feature), name.text);
        let mut run = FlowRun { feature, name: name.text.clone(), step: step.clone(), kinds: BTreeMap::new() };

        // the start script: runs only when no copy is running (max 1). Its steps have the number after the last state
        let entry = plan.states.len() as i64 + 1;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("eq", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("assign", vec![state.clone(), Arg::Int(-entry)], span)?;
        // in a block of its own: a step that fails must not fall into the `else_try` below
        self.emit("try_begin", Vec::new(), span)?;
        self.flow_code(&mut run, &plan, &plan.entry, entry)?;
        self.emit("try_end", Vec::new(), span)?;
        self.flow_over(&state, span)?;
        self.emit("assign", vec![Arg::Reg(0), Arg::Int(info.fid)], span)?;
        self.emit("else_try", Vec::new(), span)?;
        if self.debug {
            let line = format!("[uw] {}: already running (max 1), start ignored", name.text);
            self.emit("display_message", vec![Arg::Text(line)], span)?;
        }
        self.emit("assign", vec![Arg::Reg(0), Arg::Int(-1)], span)?;
        self.emit("try_end", Vec::new(), span)?;

        // the step script: one branch per state
        let outer_locals = std::mem::take(&mut self.locals);
        let outer_bools = self.bool_vars.clone();
        self.begin_block();
        let result = self.flow_step_body(&mut run, &plan, &state, span);
        let ops = self.end_block();
        self.locals = outer_locals;
        self.bool_vars = outer_bools;
        result?;
        self.flow_steps.push(step.clone());
        self.scripts.push((step, ops));
        Ok(())
    }

    fn flow_step_body(&mut self, run: &mut FlowRun, plan: &Plan, state: &Arg, span: Span) -> Result<(), Error> {
        let local = |name: &str| Arg::Local(name.to_owned());
        self.emit("assign", vec![local(STATE_NOW), state.clone()], span)?;
        if plan.turns {
            // the `while` idiom (`Ctx::while_stmt`): the bound is read again every turn, and only a path going back
            // to the head of a loop raises it
            self.emit("assign", vec![local(TURNS_END), Arg::Int(TURNS_PER_STEP)], span)?;
            self.emit("try_for_range", vec![local(TURN), Arg::Int(0), local(TURNS_END)], span)?;
            self.emit("assign", vec![local(TURNS_END), Arg::Int(0)], span)?;
        }
        for (index, place) in plan.states.iter().enumerate() {
            let k = index as i64 + 1;
            let at = place.span;
            self.locals = vec![BTreeMap::new(); place.scopes.len()];
            self.emit("try_begin", Vec::new(), at)?;
            self.emit("eq", vec![local(STATE_NOW), Arg::Int(k)], at)?;
            for name in &place.keeps {
                let (kind, is_bool) = run.kinds.get(&(k, name.clone())).cloned().unwrap_or((None, false));
                let native = format!(":{name}");
                self.emit("assign", vec![Arg::Local(native.clone()), self.flow_kept(run, name)], at)?;
                if is_bool {
                    self.bool_vars.insert(native.clone());
                } else {
                    self.bool_vars.remove(&native);
                }
                let level = place.scopes.iter().rposition(|scope| scope.contains(name)).unwrap_or(0);
                self.locals[level].insert(name.clone(), Local { name: native, kind });
            }
            if let Some(what) = &place.wait {
                self.flow_resume(&run.feature, &run.name, what, at)?;
            }
            self.emit("assign", vec![state.clone(), Arg::Int(-k)], at)?;
            self.flow_code(run, plan, &place.code, k)?;
            self.emit("try_end", Vec::new(), at)?;
        }
        if plan.turns {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.flow_over(state, span)
    }

    /// The global a local is kept in between two states.
    fn flow_kept(&self, run: &FlowRun, name: &str) -> Arg {
        self.flow_global(&run.feature, &run.name, &format!("l_{name}"))
    }

    /// After a step: a path that went to no other state (the end, a `return`) left the state at `-k`; the flow is over.
    fn flow_over(&mut self, state: &Arg, span: Span) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("lt", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("assign", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// The steps of state `k`, up to where each path goes to another state or ends.
    fn flow_code(&mut self, run: &mut FlowRun, plan: &Plan, code: &Code, k: i64) -> Result<(), Error> {
        let locals = self.locals.clone();
        let bools = self.bool_vars.clone();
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
                Item::Bounds { counter, end, lo, hi, span } => {
                    // whole numbers, like the bounds of every `for` (`Ctx::for_head`)
                    for (name, value) in [(counter, lo), (end, hi)] {
                        let value = self.expr(value)?;
                        let value = self.to_engine(value, *span)?;
                        let native = format!(":{name}");
                        self.emit("store_mul", vec![Arg::Local(native.clone()), value, Arg::Int(1000)], *span)?;
                        self.declare_local(name, &native, None);
                    }
                }
            }
        }
        self.stmts(&pending)?;
        match &code.term {
            Term::End => {}
            Term::To(target) => self.flow_go(run, plan, *target, k)?,
            Term::If { cond, then, otherwise, span } => {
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
        self.locals = locals;
        self.bool_vars = bools;
        Ok(())
    }

    /// State `from` hands over to another one, unless the flow was cancelled meanwhile: the locals that one reads are
    /// saved; a `wait` starts (its due time is set), any other state runs on at once.
    fn flow_go(&mut self, run: &mut FlowRun, plan: &Plan, to: usize, from: i64) -> Result<(), Error> {
        let target = &plan.states[to];
        let k = to as i64 + 1;
        let at = target.span;
        let state = self.flow_global(&run.feature, &run.name, "state");
        self.emit("try_begin", Vec::new(), at)?;
        self.emit("eq", vec![state.clone(), Arg::Int(-from)], at)?;
        self.emit("assign", vec![state, Arg::Int(k)], at)?;
        match &target.wait {
            Some(Wait::Time(delay)) => {
                let (clock, ticks, _) = self.duration_ticks(delay, "wait")?;
                let now = self.clock_now(clock, at)?;
                let due = self.flow_global(&run.feature, &run.name, "due");
                self.emit("store_add", vec![due, now, Arg::Int(ticks)], at)?;
            }
            Some(Wait::Until(_)) | None => {}
            Some(Wait::On { call, .. }) => {
                return Err(self.error(
                    call.span,
                    "`wait f()` and `wait event(..)` are not built yet (D3k/D5 in the roadmap); \
                     use `wait until …` with a variable the other part sets",
                ));
            }
        }
        for name in &target.keeps {
            let Some(native) = self.local(name) else { continue };
            let kind = self.local_kind(name);
            let held = match kind.as_deref() {
                Some(TEXT_KIND) => Some("text"),
                Some(POSITION_KIND) => Some("a position"),
                Some(TUPLE_KIND) => Some("a tuple"),
                Some(kind) if is_list_kind(kind) => Some("a list"),
                _ => None,
            };
            if let Some(held) = held {
                let lives = if target.wait.is_some() { "lives past this `wait`" } else { "is read in or after this block, which waits" };
                return Err(self.error(
                    at,
                    &format!(
                        "`{name}` is {held} and {lives}; text, positions, tuples and lists cannot cross a \
                         `wait` in v1\nhelp: keep it in a `var` (saved) or build it again after the wait"
                    ),
                ));
            }
            let is_bool = self.bool_vars.contains(&native);
            run.kinds.entry((k, name.clone())).or_insert((kind, is_bool));
            self.emit("assign", vec![self.flow_kept(run, name), Arg::Local(native)], at)?;
        }
        if target.wait.is_none() {
            if from > plan.states.len() as i64 {
                // the start script: the step script has the rest
                self.emit("call_script", vec![Arg::Name(format!("script_{}", run.step))], at)?;
            } else {
                self.emit("assign", vec![Arg::Local(STATE_NOW.to_owned()), Arg::Int(k)], at)?;
                if k <= from {
                    self.emit("assign", vec![Arg::Local(TURNS_END.to_owned()), Arg::Int(TURNS_PER_STEP)], at)?;
                }
            }
        }
        self.emit("try_end", Vec::new(), at)
    }

    /// The test that a wait is over, inside its branch of the step script.
    fn flow_resume(&mut self, feature: &str, name: &str, what: &Wait, at: Span) -> Result<(), Error> {
        match what {
            Wait::Time(delay) => {
                let (clock, _, _) = self.duration_ticks(delay, "wait")?;
                let now = self.clock_now(clock, at)?;
                self.emit("ge", vec![now, self.flow_global(feature, name, "due")], at)
            }
            Wait::Until(cond) => self.when_cond(cond, "wait until"),
            Wait::On { call, .. } => Err(self.error(call.span, "`wait f()` / `wait event(..)` are not built yet (D3k/D5)")),
        }
    }

    /// `script_uw_flow_step` and its two callers: the mission dispatcher (every frame) and an interval-0 simple
    /// trigger (the map).
    pub(super) fn flow_dispatch(&mut self) {
        if self.flow_steps.is_empty() {
            return;
        }
        let call = |script: &str| Op {
            name: "call_script".to_owned(),
            args: vec![Arg::Name(format!("script_{script}"))],
            neg: false,
            this_or_next: false,
        };
        let ops: Vec<Op> = self.flow_steps.iter().map(|step| call(step)).collect();
        let count = ops.len();
        self.scripts.push((FLOW_STEP.to_owned(), ops));
        self.frame.push(call(FLOW_STEP));
        self.frame_items.push(time::FrameItem {
            file: "(flows)".to_owned(),
            line: 0,
            what: format!("flow steps ({count} flow(s); also every map frame)"),
            ops: 1 + count,
        });
        self.flow_map_trigger = Some(call(FLOW_STEP));
    }
}
