//! What a condition may do (C2.2, B3.4) and which functions may call themselves (B3.3).
//!
//! - A `when` condition only reads: it may use the kit's conditions and readers, work in its own locals and
//!   registers, and call `-> bool` functions that do the same. Anything that changes the game (a kit action, a
//!   field or a feature variable written, a function that does one of these) is an error naming the line.
//!   Which kit operations change the game is read from the kit vocabulary (`kit-meta/easy/ops.json`: the kind
//!   and subject the generator gave each operation) and the atlas (`lhs`: the operation writes only its first
//!   operand), never from a hand list of names.
//! - A `-> bool` function used as a condition is called as its `cf_` copy: the same body, ending in a check that
//!   fails the block when the answer is false, which is how Native writes its condition scripts.
//! - A function that calls itself again (directly or through others) must not keep a text or a pos: those live
//!   in the compiler's shared registers, and the inner call would overwrite the outer call's value.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use super::*;

/// A lowered `when` condition waiting for the side-effect check.
#[derive(Debug, Clone)]
pub(super) struct WhenCheck {
    file: String,
    what: String,
    ops: Vec<Op>,
    lines: Vec<u32>,
    /// True for `override script.x when c`: must not call kit scripts that can clobber input registers
    /// (`reg0`, `s0`, `pos0`, …) before Native's body runs.
    script_override: bool,
}

/// (kind, subject) of every kit operation, from the committed vocabulary.
fn kit_kinds() -> &'static HashMap<String, (String, String)> {
    static MAP: OnceLock<HashMap<String, (String, String)>> = OnceLock::new();
    MAP.get_or_init(|| kit::kit_ops().into_iter().map(|op| (op.native, (op.kind, op.subject))).collect())
}

/// The kit operation's easy name, for messages (`troop_add_gold` → `troop.add_gold`).
fn easy_name(native: &str) -> String {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| kit::kit_ops().into_iter().map(|op| (op.native, op.easy)).collect())
        .get(native)
        .cloned()
        .unwrap_or_else(|| native.to_owned())
}

impl Ctx<'_> {
    /// A `when` condition: lowered like any condition, and kept for the side-effect check that runs once every
    /// function is built (a condition may call a function written further down).
    pub(super) fn when_cond(&mut self, condition: &Expr, what: &str) -> Result<(), Error> {
        self.when_cond_mode(condition, what, false)
    }

    /// A `when` condition on `override script.x when c`: checked for side effects and also for kit script calls
    /// that could overwrite engine/caller input registers before Native's body runs.
    pub(super) fn when_cond_script(&mut self, condition: &Expr, what: &str) -> Result<(), Error> {
        self.when_cond_mode(condition, what, true)
    }

    fn when_cond_mode(&mut self, condition: &Expr, what: &str, script_override: bool) -> Result<(), Error> {
        // C2.3/C3: `mission.template` has no runtime reader, so no condition that reaches the game may contain
        // it. The one place it resolves is the `when` of an `on mission.…` listener, which
        // `mission_event_item` splits off (into `MissionTarget::Named`) before this is called; every leftover
        // — another shape there, or any other `when` — is this error instead of an unknown-name guess.
        let mut leftover: Option<Span> = None;
        visit_exprs(condition, &mut |inner| {
            if leftover.is_none() {
                if let Expr::Path(path) = inner {
                    if path.parts.len() == 2
                        && path.parts[0].text == "mission"
                        && path.parts[1].text == "template"
                    {
                        leftover = Some(path.span);
                    }
                }
            }
        });
        if let Some(span) = leftover {
            return Err(self.error(
                span,
                "`mission.template` cannot be read while the game runs: write `when mission.template == \
                 mission_template.<name>` on an `on mission.…` listener and the trigger is placed on that \
                 template alone; anywhere else there is nothing to compare it with",
            ));
        }
        let depth = self.blocks.len();
        let start = self.blocks.last().map_or(0, Vec::len);
        self.cond(condition)?;
        let start = if self.blocks.len() == depth { start } else { 0 };
        if let (Some(block), Some(lines)) = (self.blocks.last(), self.block_lines.last()) {
            self.when_checks.push(WhenCheck {
                file: self.file.clone(),
                what: what.to_owned(),
                ops: block.get(start..).unwrap_or_default().to_vec(),
                lines: lines.get(start..).unwrap_or_default().to_vec(),
                script_override,
            });
        }
        Ok(())
    }

    /// The `cf_` script of a plain `-> bool` function (`script_cf_uw_<feature>_<name>`) and its arity.
    pub(super) fn cf_script(&mut self, parts: &[String]) -> Option<(String, usize)> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return None,
        };
        if !self.bool_fns.contains(&key) || self.inline_key(parts).is_some() {
            return None;
        }
        let (script, arity, _) = self.user_fn(parts)?;
        let plain = script.strip_prefix("script_")?.to_owned();
        let cf = format!("script_cf_{plain}");
        self.cf_used.insert(plain);
        Some((cf, arity))
    }

    /// Why an operation changes the game, or `None` when it only reads or works in the condition's own locals
    /// and registers. `call_script` is judged by its callee ([`Ctx::script_effects`]).
    fn op_effect(&self, op: &Op) -> Option<String> {
        let known = self.atlas.op(&op.name);
        if known.is_some_and(|known| known.can_fail) {
            return None;
        }
        // the compiler keeps the fixed-point multiplier at 1000 everywhere: setting it before a read changes nothing
        if op.name == "set_fixed_point_multiplier" && op.args.first() == Some(&Arg::Int(1000)) {
            return None;
        }
        let (kind, subject) = kit_kinds().get(&op.name).cloned().unwrap_or_default();
        match kind.as_str() {
            // conditions, `try_*` lines, readers and string-register work only read the game
            "condition" | "flow" | "property_get" | "text" => return None,
            // position registers are the condition's own scratch space
            _ if subject == "pos" => return None,
            _ => {}
        }
        // an operation that writes only its first operand (arithmetic on a value, or a `store_` reader the kit lists
        // in its `lhs_operations`): into a local it is fine, into a feature variable it is a write
        let writes_only_dest = matches!(subject.as_str(), "value" | "math")
            || (known.is_some_and(|known| known.lhs) && op.name.starts_with("store_"));
        if writes_only_dest {
            return match op.args.first() {
                Some(Arg::Global(name)) => Some(format!("writes the variable `{name}`")),
                _ => None,
            };
        }
        Some(format!("runs `{}`, which changes the game", easy_name(&op.name)))
    }

    /// Every UW script that changes the game, with the first reason found (`file:line: …`), following calls.
    fn script_effects(&self) -> BTreeMap<String, String> {
        let origins: BTreeMap<&str, &crate::ScriptOrigin> =
            self.script_origins.iter().map(|origin| (origin.script.as_str(), origin)).collect();
        let mut effects: BTreeMap<String, String> = BTreeMap::new();
        loop {
            let mut changed = false;
            for (script, ops) in &self.scripts {
                if effects.contains_key(script) {
                    continue;
                }
                let origin = origins.get(script.as_str());
                for (index, op) in ops.iter().enumerate() {
                    let line = origin.and_then(|o| o.ops.get(index)).map_or(0, |(_, line)| *line);
                    let file = origin.map_or("", |o| o.file.as_str());
                    let reason = if op.name == "call_script" {
                        self.call_effect(op, &effects)
                    } else {
                        self.op_effect(op)
                    };
                    if let Some(reason) = reason {
                        effects.insert(script.clone(), format!("{file}:{line}: {reason}"));
                        changed = true;
                        break;
                    }
                }
            }
            if !changed {
                return effects;
            }
        }
    }

    /// Why a `call_script` changes the game: the callee is a UW function that does. A kit script's body is the
    /// kit's (not in the atlas), so the modder answers for it, as in Native; a script number chosen while the game
    /// runs (`call.script(n)`) is a kit script too.
    fn call_effect(&self, op: &Op, effects: &BTreeMap<String, String>) -> Option<String> {
        let Some(Arg::Name(target)) = op.args.first() else { return None };
        let script = target.trim_start_matches("script_");
        // whoever listens, now or later, may change anything: raising an event is never only reading
        if let Some(event) = self.event_of_script(script) {
            return Some(format!("emits the event `{event}`"));
        }
        let plain = script.strip_prefix("cf_").filter(|s| s.starts_with("uw_")).unwrap_or(script);
        effects.get(plain).map(|why| format!("calls `{}`, which changes the game ({why})", self.fn_name(plain)))
    }

    /// Every UW script that directly or transitively calls a kit script (not a UW function): a kit script can
    /// overwrite arbitrary input registers (`reg0`, `s0`, `pos0`, …) before a conditional override's Native body runs.
    fn kit_script_callers(&self) -> BTreeMap<String, String> {
        let mut callers: BTreeMap<String, String> = BTreeMap::new();
        loop {
            let mut changed = false;
            for (script, ops) in &self.scripts {
                if callers.contains_key(script) {
                    continue;
                }
                for op in ops.iter().filter(|op| op.name == "call_script") {
                    if let Some(found) = self.kit_call_target(op, &callers) {
                        callers.insert(script.clone(), found);
                        changed = true;
                        break;
                    }
                }
            }
            if !changed {
                return callers;
            }
        }
    }

    /// Names the kit script called by `op` (directly or through a UW function in `callers`), or `None` when the
    /// call stays inside UW functions.
    fn kit_call_target(&self, op: &Op, callers: &BTreeMap<String, String>) -> Option<String> {
        let Some(Arg::Name(target)) = op.args.first() else {
            return Some("a dynamic script".to_owned());
        };
        let script = target.trim_start_matches("script_");
        let plain = script.strip_prefix("cf_").filter(|s| s.starts_with("uw_")).unwrap_or(script);
        if plain.starts_with("uw_") {
            callers.get(plain).map(|inner| format!("`{}` (through `{}`)", inner, self.fn_name(plain)))
        } else {
            Some(script.to_owned())
        }
    }

    /// Side-effect check of every `when` condition (C2.2), after all functions are built.
    pub(super) fn check_when_conditions(&self) -> Vec<Error> {
        let effects = self.script_effects();
        let kit_callers = self.kit_script_callers();
        let mut errors = Vec::new();
        for check in &self.when_checks {
            let mut reported = false;
            for (index, op) in check.ops.iter().enumerate() {
                let reason =
                    if op.name == "call_script" { self.call_effect(op, &effects) } else { self.op_effect(op) };
                if let Some(reason) = reason {
                    errors.push(Error {
                        file: check.file.clone(),
                        line: check.lines.get(index).copied().unwrap_or(0),
                        message: format!(
                            "the `when` condition of `{}` must only read, but it {reason}\n  \
                             do the change in the block's body, or in a function called from there",
                            check.what
                        ),
                        ..Default::default()
                    });
                    reported = true;
                    break;
                }
            }
            if !reported && check.script_override {
                for (index, op) in check.ops.iter().enumerate() {
                    if op.name != "call_script" {
                        continue;
                    }
                    if let Some(target) = self.kit_call_target(op, &kit_callers) {
                        errors.push(Error {
                            file: check.file.clone(),
                            line: check.lines.get(index).copied().unwrap_or(0),
                            message: format!(
                                "the `when` condition of `{}` calls kit script {target}, which may overwrite \
                                 input registers (`reg0`, `s0`, `pos0`, …) before Native's body runs\n  \
                                 call only pure UW functions in a script override's `when`, or check inside the body",
                                check.what
                            ),
                            ..Default::default()
                        });
                        break;
                    }
                }
            }
        }
        errors
    }

    /// B3.3: a function that can call itself again must not hold a text or a pos (shared registers).
    pub(super) fn check_recursion(&self) -> Vec<Error> {
        let calls: BTreeMap<&str, Vec<String>> = self
            .scripts
            .iter()
            .map(|(name, ops)| {
                let called = ops
                    .iter()
                    .filter(|op| op.name == "call_script")
                    .filter_map(|op| match op.args.first() {
                        Some(Arg::Name(target)) => {
                            let script = target.trim_start_matches("script_");
                            Some(script.strip_prefix("cf_").unwrap_or(script).to_owned())
                        }
                        _ => None,
                    })
                    .collect();
                (name.as_str(), called)
            })
            .collect();
        let mut errors = Vec::new();
        for (script, (file, held, line)) in &self.fn_regs {
            // does `script` reach itself?
            let mut seen: Vec<&str> = Vec::new();
            let mut todo: Vec<&str> = calls.get(script.as_str()).map(|c| c.iter().map(String::as_str).collect()).unwrap_or_default();
            let mut cycle = false;
            while let Some(next) = todo.pop() {
                if next == script {
                    cycle = true;
                    break;
                }
                if seen.contains(&next) {
                    continue;
                }
                seen.push(next);
                if let Some(more) = calls.get(next) {
                    todo.extend(more.iter().map(String::as_str));
                }
            }
            if cycle {
                errors.push(Error {
                    file: file.clone(),
                    line: *line,
                    message: format!(
                        "`{}` calls itself again (directly or through another function), but it keeps {held}: a text \
                         or a pos lives in a shared register, so the inner call would overwrite it\n  \
                         keep only numbers and objects in a function that calls itself, or keep the value in a `var`",
                        self.fn_name(script)
                    ),
                    ..Default::default()
                });
            }
        }
        errors
    }

    /// The UW name of a function script (`uw_<feature>_<name>` → `feature.name`), for messages.
    pub(super) fn fn_name(&self, script: &str) -> String {
        let rest = script.strip_prefix("cf_").unwrap_or(script);
        self.fns
            .keys()
            .find(|(feature, name)| format!("uw_{}_{name}", self.pre(feature)) == rest)
            .map_or_else(|| rest.to_owned(), |(feature, name)| format!("{feature}.{name}"))
    }

    /// Adds the `cf_` copy of every `-> bool` function used as a condition: its body, then a check that fails the
    /// block when the answer (in `reg0`) is false.
    pub(super) fn add_cf_scripts(&mut self) {
        for plain in std::mem::take(&mut self.cf_used) {
            let Some((_, ops)) = self.scripts.iter().find(|(name, _)| *name == plain) else { continue };
            let mut ops = ops.clone();
            let check = self.plain_op("neq", vec![Arg::Reg(0), Arg::Int(0)], false, false);
            ops.push(check.clone());
            let cf = format!("cf_{plain}");
            if let Some(origin) = self.script_origins.iter().find(|origin| origin.script == plain) {
                let mut origin = origin.clone();
                let last = origin.ops.last().map_or(origin.line, |(_, line)| *line);
                origin.ops.push((check.name.clone(), last));
                origin.script = cf.clone();
                self.script_origins.push(origin);
            }
            self.scripts.push((cf, ops));
        }
    }
}
