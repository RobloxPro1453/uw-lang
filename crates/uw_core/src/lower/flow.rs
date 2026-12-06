//! Flows (DIL_V1 §11, ROADMAP D): a function with `wait` in it runs alongside the rest of the mod.
//!
//! A flow `f` of feature `F` becomes two scripts:
//!
//! - `script_uw_F_f` (the start, called by `start f(..)`): takes the parameters, runs the steps up to the first
//!   `wait`, keeps the locals the later steps read and gives the flow's handle in `reg0` (`-1` = `none` when the
//!   flow is already running: `max 1`);
//! - `script_uw_F_f__step` (no parameters): one branch per `wait`; a branch goes on when its wait is over.
//!
//! Every step script is called from `script_uw_flow_step`, which the mission dispatcher calls every frame and an
//! interval-0 simple trigger calls on the map. Where a flow is lives in globals: `$uw_F_f__state` (0 = not running,
//! `k` = waiting at its `k`-th `wait`), `$uw_F_f__due` (when a time wait is over) and one `$uw_F_f__<name>` per
//! local that lives past a `wait`. A step goes on at most one `wait` per call ("the rest goes on at the next step").

use super::*;
use crate::ast::Wait;

/// The script that calls every flow's step script.
pub const FLOW_STEP: &str = "uw_flow_step";
/// The local holding a flow's state at the start of its step (one branch per call).
const STATE_NOW: &str = ":_uw_flow_state";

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

/// Every name an expression reads (the first word of each path, call and list).
fn expr_names(e: &Expr, out: &mut BTreeSet<String>) {
    visit_exprs(e, &mut |inner| match inner {
        Expr::Path(path) => {
            out.insert(path.parts[0].text.clone());
        }
        Expr::Call(call) | Expr::Start { call, .. } => {
            out.insert(call.callee.parts[0].text.clone());
            if let Expr::Start { call, .. } = inner {
                for arg in &call.args {
                    expr_names(arg, out);
                }
            }
        }
        Expr::Index { list, .. } => {
            out.insert(list.parts[0].text.clone());
        }
        Expr::Aggregate { var, .. } => {
            out.insert(var.text.clone());
        }
        _ => {}
    });
}

/// Every name a block reads or writes.
fn block_names(body: &[Stmt], out: &mut BTreeSet<String>) {
    for stmt in body {
        match stmt {
            Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } => expr_names(value, out),
            Stmt::Assign { place, value, .. } => {
                out.insert(place.parts[0].text.clone());
                expr_names(value, out);
            }
            Stmt::SetIndex { list, index, value, .. } => {
                out.insert(list.parts[0].text.clone());
                expr_names(index, out);
                expr_names(value, out);
            }
            Stmt::Call(call) | Stmt::Start { call, .. } | Stmt::Emit { call, .. } => {
                expr_names(&Expr::Call(call.clone()), out);
            }
            Stmt::If { cond, then, otherwise, .. } => {
                expr_names(cond, out);
                block_names(then, out);
                if let Some(otherwise) = otherwise {
                    block_names(otherwise, out);
                }
            }
            Stmt::For { iter, filter, body, .. } => {
                expr_names(iter, out);
                if let Some(filter) = filter {
                    expr_names(filter, out);
                }
                block_names(body, out);
            }
            Stmt::While { cond, max, body, .. } => {
                expr_names(cond, out);
                if let Some(max) = max {
                    expr_names(max, out);
                }
                block_names(body, out);
            }
            Stmt::Return { value: Some(value), .. } => expr_names(value, out),
            Stmt::After { body, .. } => block_names(body, out),
            Stmt::Wait { what, .. } => wait_names(what, out),
            _ => {}
        }
    }
}

fn wait_names(what: &Wait, out: &mut BTreeSet<String>) {
    match what {
        Wait::Time(e) | Wait::Until(e) => expr_names(e, out),
        Wait::On { call, when } => {
            expr_names(&Expr::Call(call.clone()), out);
            if let Some(when) = when {
                expr_names(when, out);
            }
        }
    }
}

/// The names a block declares at its own level (`let x`, `let (a, b)`).
fn block_lets(body: &[Stmt], out: &mut Vec<String>) {
    for stmt in body {
        match stmt {
            Stmt::Let { name, .. } => out.push(name.text.clone()),
            Stmt::LetTuple { names, .. } => out.extend(names.iter().map(|n| n.text.clone())),
            _ => {}
        }
    }
}

/// A flow body cut at its own `wait`s: the steps before the first one, then each `wait` with the steps after it.
struct Split<'b> {
    first: &'b [Stmt],
    waits: Vec<(&'b Wait, Span, &'b [Stmt])>,
}

fn split(body: &Block) -> Split<'_> {
    let mut cuts: Vec<usize> = body.iter().enumerate().filter(|(_, s)| matches!(s, Stmt::Wait { .. })).map(|(i, _)| i).collect();
    let first = &body[..cuts.first().copied().unwrap_or(body.len())];
    cuts.push(body.len());
    let waits = cuts
        .windows(2)
        .map(|pair| {
            let Stmt::Wait { what, span } = &body[pair[0]] else { unreachable!("cut at a wait") };
            (what, *span, &body[pair[0] + 1..pair[1]])
        })
        .collect();
    Split { first, waits }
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
        let feature = self.feature.clone();
        let info = self.flows[&(feature.clone(), name.text.clone())].clone();
        let split = split(body);
        if let Some(at) = split.waits.iter().flat_map(|(_, _, steps)| steps.iter()).chain(split.first).find_map(|s| match s {
            Stmt::If { .. } | Stmt::For { .. } | Stmt::While { .. } => block_waits(std::slice::from_ref(s)),
            _ => None,
        }) {
            return Err(self.error(
                at,
                "a `wait` inside `if`/`for`/`while` is not built yet: put the `wait` on the flow's own level \
                 (D3k in the roadmap)",
            ));
        }
        if let Some(at) = bare_return(body).or_else(|| block_has_return(body).then_some(name.span)) {
            return Err(self.error(at, "`return` in a flow is not built yet: let the flow reach its end (D3k)"));
        }
        // the names each wait must keep: declared before it, read after it
        let params: Vec<String> = self.locals.last().map(|scope| scope.keys().cloned().collect()).unwrap_or_default();
        let mut declared: Vec<String> = params;
        block_lets(split.first, &mut declared);
        let mut carried: Vec<Vec<String>> = Vec::new();
        for (index, (_, _, steps)) in split.waits.iter().enumerate() {
            let mut read = BTreeSet::new();
            for (what, _, later) in &split.waits[index..] {
                wait_names(what, &mut read);
                block_names(later, &mut read);
            }
            let mut keep: Vec<String> = declared.iter().filter(|n| read.contains(*n)).cloned().collect();
            keep.sort();
            keep.dedup();
            carried.push(keep);
            block_lets(steps, &mut declared);
        }
        let state = self.flow_global(&feature, &name.text, "state");
        let span = name.span;
        let mut kinds: BTreeMap<String, (Option<String>, bool)> = BTreeMap::new();

        // the start script: runs only when no copy is running (max 1)
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("eq", vec![state.clone(), Arg::Int(0)], span)?;
        self.emit("assign", vec![state.clone(), Arg::Int(1)], span)?;
        self.stmts(&split.first.to_vec())?;
        self.flow_arm(&feature, &name.text, 1, &split.waits, &carried, &mut kinds)?;
        self.emit("assign", vec![Arg::Reg(0), Arg::Int(info.fid)], span)?;
        self.emit("else_try", Vec::new(), span)?;
        if self.debug {
            let line = format!("[uw] {}: already running (max 1), start ignored", name.text);
            self.emit("display_message", vec![Arg::Text(line)], span)?;
        }
        self.emit("assign", vec![Arg::Reg(0), Arg::Int(-1)], span)?;
        self.emit("try_end", Vec::new(), span)?;

        // the step script: one branch per wait, chosen by the state at the start of the call
        let outer_locals = std::mem::take(&mut self.locals);
        let outer_bools = self.bool_vars.clone();
        self.begin_block();
        let result = (|| {
            self.emit("assign", vec![Arg::Local(STATE_NOW.to_owned()), state.clone()], span)?;
            for (index, (what, at, steps)) in split.waits.iter().enumerate() {
                let k = index as i64 + 1;
                self.locals.push(BTreeMap::new());
                self.emit("try_begin", Vec::new(), *at)?;
                self.emit("eq", vec![Arg::Local(STATE_NOW.to_owned()), Arg::Int(k)], *at)?;
                for local in &carried[index] {
                    let (kind, is_bool) = kinds.get(local).cloned().unwrap_or((None, false));
                    let native = format!(":{local}");
                    self.emit("assign", vec![Arg::Local(native.clone()), self.flow_global(&feature, &name.text, local)], *at)?;
                    if is_bool {
                        self.bool_vars.insert(native.clone());
                    }
                    self.declare_local(local, &native, kind);
                }
                self.flow_resume(&feature, &name.text, what, *at)?;
                self.emit("assign", vec![state.clone(), Arg::Int(k + 1)], *at)?;
                self.stmts(&steps.to_vec())?;
                self.flow_arm(&feature, &name.text, k + 1, &split.waits, &carried, &mut kinds)?;
                self.emit("try_end", Vec::new(), *at)?;
                self.locals.pop();
            }
            Ok(())
        })();
        let ops = self.end_block();
        self.locals = outer_locals;
        self.bool_vars = outer_bools;
        result?;
        let step = format!("uw_{}_{}__step", self.pre(&feature), name.text);
        self.flow_steps.push(step.clone());
        self.scripts.push((step, ops));
        Ok(())
    }

    /// At the end of a step: if the flow is still at wait `k` (it was not cancelled meanwhile), the wait starts
    /// (its due time is set) and the locals it keeps are saved; after the last step the flow ends.
    fn flow_arm(
        &mut self,
        feature: &str,
        name: &str,
        k: i64,
        waits: &[(&Wait, Span, &[Stmt])],
        carried: &[Vec<String>],
        kinds: &mut BTreeMap<String, (Option<String>, bool)>,
    ) -> Result<(), Error> {
        let state = self.flow_global(feature, name, "state");
        let Some((what, at, _)) = waits.get(k as usize - 1) else {
            // the last step is over: the flow ends
            self.emit("try_begin", Vec::new(), Span::default())?;
            self.emit("eq", vec![state.clone(), Arg::Int(k)], Span::default())?;
            self.emit("assign", vec![state, Arg::Int(0)], Span::default())?;
            return self.emit("try_end", Vec::new(), Span::default());
        };
        let at = *at;
        self.emit("try_begin", Vec::new(), at)?;
        self.emit("eq", vec![state, Arg::Int(k)], at)?;
        match what {
            Wait::Time(delay) => {
                let (clock, ticks, _) = self.duration_ticks(delay, "wait")?;
                let now = self.clock_now(clock, at)?;
                self.emit("store_add", vec![self.flow_global(feature, name, "due"), now, Arg::Int(ticks)], at)?;
            }
            Wait::Until(_) => {}
            Wait::On { call, .. } => {
                return Err(self.error(
                    call.span,
                    "`wait f()` and `wait event(..)` are not built yet (D3k/D5 in the roadmap); \
                     use `wait until …` with a variable the other part sets",
                ));
            }
        }
        for local in &carried[k as usize - 1] {
            let Some(native) = self.local(local) else { continue };
            let kind = self.local_kind(local);
            if matches!(kind.as_deref(), Some(TEXT_KIND) | Some(POSITION_KIND)) || kind.as_deref().is_some_and(is_list_kind) {
                let what = match kind.as_deref() {
                    Some(TEXT_KIND) => "text",
                    Some(POSITION_KIND) => "a position",
                    _ => "a list",
                };
                return Err(self.error(
                    at,
                    &format!(
                        "`{local}` is {what} and lives past this `wait`; text, positions and lists cannot cross a \
                         `wait` in v1\nhelp: keep it in a `var` (saved) or build it again after the wait"
                    ),
                ));
            }
            let is_bool = self.bool_vars.contains(&native);
            kinds.insert(local.clone(), (kind, is_bool));
            self.emit("assign", vec![self.flow_global(feature, name, local), Arg::Local(native)], at)?;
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
