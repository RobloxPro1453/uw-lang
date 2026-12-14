//! Empty base (`uw.toml`: `base = "empty"`) for engine hooks and `native()` (ROADMAP I4,
//! docs/meclis/v2/DIL_V1.md §9/§12.2/§14). Collision-free lane SAL-C13: this file is new and
//! unwired — the integrator adds `mod core_build_native_empty;` to `main.rs`. `core_build.rs`
//! is not edited here, and the base selection itself is SAL-C11's (`core_build_empty::Base`,
//! with its `base.lock`): this module only supplies the hook half of the empty base and refuses
//! what an empty base cannot mean.
//!
//! The seam SAL-C11 already landed (`core_build_empty::SeedPlan`, read-only evidence):
//! `SeedPlan.scripts` holds one [`SeedScript`](crate::core_build_empty::SeedScript) per hook
//! script, in the supplied order — "the hook lane's order is the script list's order" — and
//! `with_seeds` puts those `NewScript` patches in front of the build's own patches, so a
//! listener append or an answer replacement lands on the seeded (empty) script. This module
//! supplies exactly that list ([`seed_scripts`]) plus the reporting and refusals around it:
//!
//! - Every kit hook script always exists: [`seed_scripts`] is the kit's 49 `game_*` hooks in
//!   `kit-meta/hooks.toml` order (the kit's own script order), each with no ops. No answer is
//!   invented for an unwritten hook — no `set_trigger_result 0`, no empty string — so it
//!   answers exactly as an empty body answers in the kit.
//! - A hook the mod writes (`on game.<hook>`, `override script.game_<hook> -> …`, the
//!   `game_start` start block) lowers to appends/replacements recorded in `Lowered`; on the
//!   empty base they land on the seed. Their ops keep the `try_begin … try_end` wrapping the
//!   lowering gave each listener (`listener_ops`, `crates/uw_core/src/lower/items.rs:2519-2544`,
//!   read-only evidence, not edited here) — nothing here rewraps or unwraps them. A conditional
//!   `override script.game_<hook> when …` likewise keeps its else branch: on the empty base
//!   that branch is the seeded empty body (K-item: confirm in the empty-base golden at
//!   integration that the emitter splices the seed this way).
//! - Unwritten hooks that answer through a channel (30 of the 49 in `hooks.toml`) are reported
//!   (W2, [`EmptyHookReport::warning_lines`]): the engine reads a value back and gets whatever
//!   an empty body leaves. Channel-less hooks (19) are seeded silently. A hook marked
//!   `required = true` in `hooks.toml` ([DENEY I1] evidence; none today) that the mod does not
//!   write is a build error, never a silent placeholder.
//! - `native()` (wrap or copy) is an error on an empty base (DIL_V1 §12.2): there is no Native
//!   body to keep or copy, even though the seeded body is empty. [`native_call_problems`] finds
//!   every bare `native` call in the kept parsed files before lowering;
//!   [`check_empty_base_hooks`] additionally refuses wrap prepends (the lowered form of a
//!   wrap, in case a form escapes the AST scan) and a hook answered twice over.
//!
//! Read-only evidence this file relies on (none edited): the hook inventory and channels come
//! from `uw_core::lower::kit::engine_hooks()` (`crates/uw_core/src/lower/kit.rs:821-914`,
//! embedding `kit-meta/hooks.toml`); campaign order and the `required` flags are read from that
//! same embedded text. Routing facts: `game_hook_item` (`lower/items.rs:1094-1154`) sends a
//! kit hook's listeners to `hook_appends` (→ `script_appends`) and an engine-only hook's to
//! `hook_scripts` (→ `scripts`); `Lowered` assembly (`lower/mod.rs:1735-1748`) merges appends,
//! the `game_start` start block and replacements into the public `Lowered` fields this module
//! reads.
//!
//! Wiring for the integrator: in `main.rs`, `mod core_build_native_empty;`. In
//! `core_build::lower_project_inner`, gated on SAL-C11's `Base::Empty`: after `imported_files`,
//! run [`native_call_problems`] on the kept files and return its problems as
//! `LowerProjectError::Problems` when non-empty; after `lower_with`, run
//! [`check_empty_base_hooks`] (errors fail the build the same way; `warning_lines()` join the
//! build warnings) and put [`seed_scripts`] into SAL-C11's `SeedPlan.scripts` (its
//! `with_seeds`/`check_patches` then do the rest). On a native base none of this runs.

use std::collections::BTreeSet;
use std::sync::Arc;

use uw_core::ast::{Block, Expr, File, Item, MsArg, RecordHandler, ScreenOn, Stmt, TypeExpr};
use uw_core::lower::kit::{engine_hooks, HookSource};
use uw_core::{EditAt, Lowered};

use crate::core_build_empty::SeedScript;

/// One kit engine hook: its script name, the channels the engine reads back (`hooks.toml`),
/// and whether [DENEY I1] evidence marks it `required`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookPlaceholder {
    pub script: String,
    pub channels: Vec<String>,
    pub required: bool,
}

const HOOKS_TOML: &str = include_str!("../../../kit-meta/hooks.toml");

/// The line up to a `#` comment that is not inside a quoted string.
fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match quote {
            Some(q) if c == '\\' && q == '"' => escaped = true,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' => return &line[..i],
            None => {}
        }
    }
    line
}

/// The `[table]` names of a `hooks.toml`-shaped text in file order (the kit's script order,
/// as `py/hooks_meta.py` writes it), de-duplicated.
pub fn hook_order_from_toml(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if let Some(head) = line.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            let name = head.trim().trim_matches(['"', '\'']).to_owned();
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// Every `[table]` name in `hooks.toml` text carrying `required = true`, sorted, de-duplicated.
/// Line-based on purpose: it reads only this one flag from the one file `uw_core` already
/// embeds for the inventory (`lower/kit.rs:823`), so no second TOML grammar has to agree.
pub fn required_hooks_from_toml(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut table: Option<String> = None;
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if let Some(head) = line.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            table = Some(head.trim().trim_matches(['"', '\'']).to_owned());
            continue;
        }
        let Some(current) = &table else { continue };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "required" && value.trim() == "true" && !out.contains(current) {
            out.push(current.clone());
        }
    }
    out.sort();
    out
}

/// The kit's 49 hooks, in `hooks.toml` order (the script list's order SAL-C11 seeds in), with
/// their channels and `required` flags. A name the embedded inventory knows but the file order
/// missed (metadata drift) is appended sorted rather than dropped silently.
pub fn hook_placeholders() -> Vec<HookPlaceholder> {
    let required = required_hooks_from_toml(HOOKS_TOML);
    let by_name: std::collections::BTreeMap<&str, &uw_core::lower::kit::Hook> = engine_hooks()
        .iter()
        .filter(|h| h.source == HookSource::Kit)
        .map(|h| (h.script.as_str(), h))
        .collect();
    let make = |script: &str, h: &uw_core::lower::kit::Hook| HookPlaceholder {
        script: script.to_owned(),
        channels: h.channels.clone(),
        required: required.iter().any(|r| r == script),
    };
    let mut out: Vec<HookPlaceholder> = Vec::with_capacity(by_name.len());
    for name in hook_order_from_toml(HOOKS_TOML) {
        if let Some(h) = by_name.get(name.as_str()) {
            out.push(make(&name, h));
        }
    }
    for (name, h) in &by_name {
        if !out.iter().any(|p| p.script == *name) {
            out.push(make(name, h));
        }
    }
    out
}

/// SAL-C11's seed scripts for the empty base: every kit `game_*` hook, in kit order, with an
/// empty body. Engine-only hooks (`engine_hooks.toml`, 6) are not seeded: unwritten, the
/// engine only logs that it cannot map them (that file's own evidence), and whether an empty
/// script of that name answers better is an [DENEY I1] question (K-item in the lane report).
/// A written engine-only hook already becomes a script through the lowering.
pub fn seed_scripts() -> Vec<SeedScript> {
    hook_placeholders()
        .into_iter()
        .map(|h| SeedScript {
            name: h.script,
            ops: Vec::new(),
        })
        .collect()
}

/// What [`check_empty_base_hooks`] learned about the lowered project, for the build report.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EmptyHookReport {
    /// Kit hooks considered (49 today).
    pub kit_hooks: usize,
    /// Hooks the mod writes something for, sorted.
    pub written: Vec<String>,
    /// Kit hooks written nothing for (seeded empty), sorted.
    pub unwritten: Vec<String>,
    /// Unwritten hooks the engine reads an answer back through: (`script`, channels). The W2 list.
    pub unwritten_channeled: Vec<(String, Vec<String>)>,
}

impl EmptyHookReport {
    /// The W2 warning lines: one line, unwritten channeled hooks grouped by channel signature,
    /// or nothing when every channeled hook is written. Channel-less seeds stay silent by
    /// design (nothing is read back from them).
    pub fn warning_lines(&self) -> Vec<String> {
        if self.unwritten_channeled.is_empty() {
            return Vec::new();
        }
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for (script, channels) in &self.unwritten_channeled {
            let key = channels.join(" + ");
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, names)) => names.push(script),
                None => groups.push((key, vec![script])),
            }
        }
        let shown: Vec<String> = groups
            .iter()
            .map(|(channels, names)| format!("{channels}: {}", names.join(", ")))
            .collect();
        vec![format!(
            "warning: empty base: {} engine hook script(s) are not written and stay empty \
             (no answer is invented), but the engine reads them back through {} — write \
             `on game.<hook> {{ … }}` or `override script.game_<hook> -> … {{ … }}` for the \
             ones that must answer",
            self.unwritten_channeled.len(),
            shown.join("; ")
        )]
    }
}

/// Whether the mod writes anything for this kit hook in the lowered form: listener ops, an
/// override answer/replacement, a conditional script edit, or a script of its name already
/// made (written engine-only style). Pure read; `lowered` is never mutated by this module.
fn hook_written(lowered: &Lowered, name: &str) -> bool {
    lowered.script_appends.iter().any(|(n, _)| n == name)
        || lowered.scripts.iter().any(|(n, _)| n == name)
        || lowered.overrides.iter().any(|(table, n, _)| table == "scripts" && n == name)
        || lowered.native_edits.iter().any(|edit| {
            matches!(&edit.at, EditAt::Entry { table, name: n } if table == "scripts" && n == name)
        })
}

/// The empty-base report over an already-lowered project, or the refusals (together, sorted):
/// a `required` hook the mod does not write; a `required` name in `hooks.toml` that is not a
/// kit hook (stale metadata); any `script_prepends` entry (a `native()` wrap's before-part —
/// there is no Native body to keep it in front of); a hook both replaced by an override and
/// made as a new script (the lowering never produces this; seeding both would duplicate the
/// script entry silently).
pub fn check_empty_base_hooks(lowered: &Lowered) -> Result<EmptyHookReport, Vec<String>> {
    check_with_inventory(
        lowered,
        &hook_placeholders(),
        &required_hooks_from_toml(HOOKS_TOML),
    )
}

fn check_with_inventory(
    lowered: &Lowered,
    inventory: &[HookPlaceholder],
    required_names: &[String],
) -> Result<EmptyHookReport, Vec<String>> {
    let mut errors: Vec<String> = Vec::new();
    let kit: BTreeSet<&str> = inventory.iter().map(|h| h.script.as_str()).collect();
    for name in required_names {
        if !kit.contains(name.as_str()) {
            errors.push(format!(
                "empty base: kit-meta/hooks.toml marks `{name}` `required = true`, but it is \
                 not one of the kit's engine hooks (stale metadata); fix hooks.toml or the \
                 experiment that marked it"
            ));
        }
    }
    let mut report = EmptyHookReport {
        kit_hooks: inventory.len(),
        ..Default::default()
    };
    for hook in inventory {
        if hook_written(lowered, &hook.script) {
            report.written.push(hook.script.clone());
        } else {
            if hook.required {
                errors.push(format!(
                    "empty base: `script.{}` is marked `required = true` in kit-meta/hooks.toml \
                     ([DENEY I1]: the engine does not tolerate it missing or empty), but the \
                     mod writes nothing for it; write `on game.{}` or `override script.{}`",
                    hook.script,
                    hook.script.trim_start_matches("game_"),
                    hook.script,
                ));
            }
            report.unwritten.push(hook.script.clone());
            if !hook.channels.is_empty() {
                report
                    .unwritten_channeled
                    .push((hook.script.clone(), hook.channels.clone()));
            }
        }
    }
    for (name, _) in &lowered.script_prepends {
        errors.push(format!(
            "empty base: script '{name}' is prepended to (`native()` wrap): an empty base has \
             no Native body to keep, so `native()` cannot be used; write the whole body \
             yourself or change the base to native"
        ));
    }
    for (table, name, _) in &lowered.overrides {
        if table == "scripts"
            && kit.contains(name.as_str())
            && lowered.scripts.iter().any(|(n, _)| n == name)
        {
            errors.push(format!(
                "empty base: script '{name}' is both replaced by an override and made as a \
                 new script in the same build (the lowering never does this); refusing to \
                 guess which body the engine should run"
            ));
        }
    }
    if !errors.is_empty() {
        errors.sort();
        errors.dedup();
        return Err(errors);
    }
    report.written.sort();
    report.unwritten.sort();
    report.unwritten_channeled.sort();
    Ok(report)
}

/// Every `native()` call in the kept parsed files, as build problems with their place.
///
/// A call is the bare word `native` as the whole callee path — exactly the marker the lowering
/// recognises (`is_native_callee`, `lower/items.rs:3290-3293`): `native()` the wrap line,
/// `native(args)` and `let x = native()` the copy form are all refused on an empty base, the
/// wrap because there is no Native body to keep and the copy because there is none to copy.
/// `x.native()` and a fn named `native_x` are the modder's own names and are not flagged.
pub fn native_call_problems(files: &[File]) -> Vec<crate::core_build::Problem> {
    let mut problems = Vec::new();
    for file in files {
        let mut spans = Vec::new();
        for item in &file.items {
            walk_item(item, &mut spans);
        }
        if spans.is_empty() {
            continue;
        }
        let text: Arc<str> = Arc::from(file.source.as_str());
        for span in spans {
            let err = uw_core::Error { code: "",
                file: file.path.clone(),
                line: span.line,
                message: "empty base: `native()` cannot keep or copy a Native body there — \
                          an empty base (`base = \"empty\"`) has no Native script to wrap; \
                          write the body yourself, or change the base to native"
                    .to_owned(),
                span: Some((span.start, span.end)),
            };
            problems.push(crate::core_build::Problem::from_error(
                &err,
                file.path.clone(),
                Some(&text),
            ));
        }
    }
    problems
}

fn walk_item(item: &Item, out: &mut Vec<uw_core::ast::Span>) {
    match item {
        Item::Const { value, .. } => walk_expr(value, out),
        Item::Var(decl) => {
            if let Some(init) = &decl.init {
                walk_expr(init, out);
            }
            if let Some((lo, hi)) = &decl.range {
                walk_expr(lo, out);
                walk_expr(hi, out);
            }
            if let Some(ty) = &decl.ty {
                walk_type(ty, out);
            }
        }
        Item::Fn {
            param_defaults,
            max,
            body,
            ..
        } => {
            for expr in param_defaults.iter().flatten() {
                walk_expr(expr, out);
            }
            if let Some(max) = max {
                walk_expr(max, out);
            }
            walk_block(body, out);
        }
        Item::Event { .. } => {}
        Item::On {
            when, max, body, ..
        } => {
            if let Some(when) = when {
                walk_expr(when, out);
            }
            if let Some(max) = max {
                walk_expr(max, out);
            }
            walk_block(body, out);
        }
        Item::Every {
            period, when, body, ..
        } => {
            walk_expr(period, out);
            if let Some(when) = when {
                walk_expr(when, out);
            }
            walk_block(body, out);
        }
        Item::Screen {
            fields, handlers, ..
        } => {
            for (_, expr) in fields {
                walk_expr(expr, out);
            }
            for handler in handlers {
                walk_screen_on(handler, out);
            }
        }
        Item::Menu {
            fields,
            handlers,
            options,
            ..
        } => {
            for (_, expr) in fields {
                walk_expr(expr, out);
            }
            for handler in handlers {
                walk_screen_on(handler, out);
            }
            for option in options {
                walk_expr(&option.text, out);
                if let Some(when) = &option.when {
                    walk_expr(when, out);
                }
                walk_block(&option.body, out);
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                walk_expr(&option.text, out);
                if let Some(when) = &option.when {
                    walk_expr(when, out);
                }
                walk_block(&option.body, out);
            }
        }
        Item::Talk {
            text, when, body, ..
        } => {
            walk_expr(text, out);
            if let Some(when) = when {
                walk_expr(when, out);
            }
            walk_block(body, out);
        }
        Item::NewRecord { body, handlers, .. } => {
            for (_, expr) in body {
                walk_expr(expr, out);
            }
            for handler in handlers {
                match handler {
                    RecordHandler::On { when, body, .. } => {
                        if let Some(when) = when {
                            walk_expr(when, out);
                        }
                        walk_block(body, out);
                    }
                    RecordHandler::Every {
                        period, when, body, ..
                    } => {
                        walk_expr(period, out);
                        if let Some(when) = when {
                            walk_expr(when, out);
                        }
                        walk_block(body, out);
                    }
                }
            }
        }
        Item::Class { max, fields, .. } => {
            walk_expr(max, out);
            for field in fields {
                if let Some(size) = &field.size {
                    walk_expr(size, out);
                }
                if let Some(default) = &field.default {
                    walk_expr(default, out);
                }
            }
        }
        Item::Override {
            text, when, body, ..
        } => {
            if let Some(text) = text {
                walk_expr(text, out);
            }
            if let Some(when) = when {
                walk_expr(when, out);
            }
            if let Some(body) = body {
                walk_block(body, out);
            }
        }
    }
}

fn walk_screen_on(handler: &ScreenOn, out: &mut Vec<uw_core::ast::Span>) {
    walk_block(&handler.body, out);
}

fn walk_type(ty: &TypeExpr, out: &mut Vec<uw_core::ast::Span>) {
    if let Some(size) = &ty.size {
        walk_expr(size, out);
    }
    if let Some(max) = &ty.max {
        walk_expr(max, out);
    }
}

fn walk_block(block: &Block, out: &mut Vec<uw_core::ast::Span>) {
    for stmt in block {
        walk_stmt(stmt, out);
    }
}

fn walk_stmt(stmt: &Stmt, out: &mut Vec<uw_core::ast::Span>) {
    match stmt {
        Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } | Stmt::Assign { value, .. } => {
            walk_expr(value, out)
        }
        Stmt::LetList { init, ty, .. } => {
            walk_type(ty, out);
            if let Some(init) = init {
                walk_expr(init, out);
            }
        }
        Stmt::SetIndex { index, value, .. } => {
            walk_expr(index, out);
            walk_expr(value, out);
        }
        Stmt::Call(call) | Stmt::Start { call, .. } | Stmt::Emit { call, .. } => {
            walk_call(call, out)
        }
        Stmt::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            walk_expr(cond, out);
            walk_block(then, out);
            if let Some(otherwise) = otherwise {
                walk_block(otherwise, out);
            }
        }
        Stmt::For {
            iter, filter, body, ..
        } => {
            walk_expr(iter, out);
            if let Some(filter) = filter {
                walk_expr(filter, out);
            }
            walk_block(body, out);
        }
        Stmt::While {
            cond, max, body, ..
        } => {
            walk_expr(cond, out);
            if let Some(max) = max {
                walk_expr(max, out);
            }
            walk_block(body, out);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                walk_expr(value, out);
            }
        }
        Stmt::After { delay, body, .. } => {
            walk_expr(delay, out);
            walk_block(body, out);
        }
        Stmt::Wait { what, .. } => match what {
            uw_core::ast::Wait::Time(expr) | uw_core::ast::Wait::Until(expr) => {
                walk_expr(expr, out)
            }
            uw_core::ast::Wait::On { call, when } => {
                walk_call(call, out);
                if let Some(when) = when {
                    walk_expr(when, out);
                }
            }
        },
        Stmt::Require { cond, .. } => walk_expr(cond, out),
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                walk_block(arm, out);
            }
        }
        Stmt::Ms { ops, .. } => {
            for op in ops {
                for arg in &op.args {
                    if let MsArg::Expr(expr) = arg {
                        walk_expr(expr, out);
                    }
                }
            }
        }
    }
}

fn walk_expr(expr: &Expr, out: &mut Vec<uw_core::ast::Span>) {
    match expr {
        Expr::Number { .. }
        | Expr::Percent { .. }
        | Expr::Rate { .. }
        | Expr::Duration { .. }
        | Expr::Color { .. }
        | Expr::Bool { .. }
        | Expr::Path(_) => {}
        Expr::Text { parts, .. } => {
            for part in parts {
                if let uw_core::ast::TextPart::Expr(inner) = part {
                    walk_expr(inner, out);
                }
            }
        }
        Expr::Tuple { items, .. } => {
            for item in items {
                walk_expr(item, out);
            }
        }
        Expr::Record { fields, .. } => {
            for (_, value) in fields {
                walk_expr(value, out);
            }
        }
        Expr::Call(call) => walk_call(call, out),
        Expr::Index { index, .. } => walk_expr(index, out),
        Expr::Unary { expr, .. } => walk_expr(expr, out),
        Expr::Binary { left, right, .. } => {
            walk_expr(left, out);
            walk_expr(right, out);
        }
        Expr::Aggregate {
            value,
            iter,
            filter,
            ..
        } => {
            if let Some(value) = value {
                walk_expr(value, out);
            }
            walk_expr(iter, out);
            if let Some(filter) = filter {
                walk_expr(filter, out);
            }
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => walk_call(call, out),
        Expr::After { delay, body, .. } => {
            walk_expr(delay, out);
            walk_block(body, out);
        }
    }
}

fn walk_call(call: &uw_core::ast::Call, out: &mut Vec<uw_core::ast::Span>) {
    if call.callee.parts.len() == 1 && call.callee.parts[0].text == "native" {
        out.push(call.span);
    }
    for arg in &call.args {
        walk_expr(arg, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_core::{EditChange, NativeEdit, Op};

    fn op(name: &str) -> Op {
        Op {
            name: name.into(),
            args: Vec::new(),
            neg: false,
            this_or_next: false,
        }
    }

    #[test]
    fn the_inventory_is_the_kits_49_hooks_30_chanelled_19_silent_in_kit_order() {
        let hooks = hook_placeholders();
        assert_eq!(
            hooks.len(),
            49,
            "kit-meta/hooks.toml lists the kit's 49 game_* scripts"
        );
        let channeled: Vec<&HookPlaceholder> =
            hooks.iter().filter(|h| !h.channels.is_empty()).collect();
        assert_eq!(channeled.len(), 30);
        assert_eq!(hooks.len() - channeled.len(), 19);
        let wage = hooks
            .iter()
            .find(|h| h.script == "game_get_troop_wage")
            .unwrap();
        assert_eq!(wage.channels, ["trigger_result"]);
        let start = hooks.iter().find(|h| h.script == "game_start").unwrap();
        assert!(start.channels.is_empty(), "game_start answers nothing");
        // kit order is the file order the seed list keeps (SAL-C11: "the hook lane's order is
        // the script list's order"), and the set is exactly the kit inventory, no drift
        assert_eq!(hooks[0].script, "game_start");
        assert_eq!(hooks[48].script, "game_get_skill_modifier_for_troop");
        let file_order = hook_order_from_toml(HOOKS_TOML);
        assert_eq!(
            hooks.iter().map(|h| h.script.clone()).collect::<Vec<_>>(),
            file_order
        );
        let kit: BTreeSet<&str> = engine_hooks()
            .iter()
            .filter(|h| h.source == HookSource::Kit)
            .map(|h| h.script.as_str())
            .collect();
        assert_eq!(
            hooks
                .iter()
                .map(|h| h.script.as_str())
                .collect::<BTreeSet<_>>(),
            kit
        );
        assert!(
            hooks.iter().all(|h| !h.required),
            "no required flag ships in hooks.toml today"
        );
    }

    #[test]
    fn seed_scripts_are_the_49_hooks_empty_and_in_kit_order() {
        let seeds = seed_scripts();
        assert_eq!(seeds.len(), 49);
        assert!(
            seeds.iter().all(|s| s.ops.is_empty()),
            "a placeholder invents no answer"
        );
        let names: Vec<&str> = seeds.iter().map(|s| s.name.as_str()).collect();
        let unique: BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(
            unique.len(),
            49,
            "no hook seeded twice (SAL-C11 refuses duplicates)"
        );
        assert_eq!(names[0], "game_start");
        assert_eq!(names[48], "game_get_skill_modifier_for_troop");
        assert!(names.contains(&"game_get_troop_wage"));
    }

    #[test]
    fn required_and_order_are_read_from_hooks_toml_text() {
        let text = "\
[game_start]\nchannels = []\n\n[game_quick_start] # trailing comment\nrequired = true # must exist\n\
[game_get_troop_wage]\nrequired = false\nchannels = [\"trigger_result\"]\nbase = true\n";
        assert_eq!(required_hooks_from_toml(text), ["game_quick_start"]);
        assert_eq!(
            hook_order_from_toml(text),
            ["game_start", "game_quick_start", "game_get_troop_wage"]
        );
        assert!(
            required_hooks_from_toml(HOOKS_TOML).is_empty(),
            "no required flag in the shipped hooks.toml"
        );
    }

    #[test]
    fn an_unwritten_mod_reports_30_chanelled_hooks_and_stays_silent_on_19() {
        let lowered = Lowered::default();
        let report = check_empty_base_hooks(&lowered).expect("an empty mod is fine, just reported");
        assert_eq!(report.kit_hooks, 49);
        assert!(report.written.is_empty());
        assert_eq!(report.unwritten.len(), 49);
        assert_eq!(report.unwritten_channeled.len(), 30);
        let lines = report.warning_lines();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("30 engine hook"), "{}", lines[0]);
        assert!(lines[0].contains("game_get_troop_wage"), "{}", lines[0]);
        assert!(lines[0].contains("trigger_result"), "{}", lines[0]);
        assert!(lines[0].contains("no answer is invented"), "{}", lines[0]);
        assert!(
            !lines[0].contains("game_start,"),
            "channel-less hooks stay out of the warning: {}",
            lines[0]
        );
    }

    #[test]
    fn written_hooks_leave_the_warning_list_however_they_are_written() {
        // a listener (`on game.get_troop_wage`), an override answer, the game_start start
        // block, and a conditional override all count as written
        let mut lowered = Lowered::default();
        lowered.script_appends.push((
            "game_get_troop_wage".into(),
            vec![op("try_begin"), op("try_end")],
        ));
        lowered.overrides.push((
            "scripts".into(),
            "game_get_join_cost".into(),
            Some(vec![op("assign")]),
        ));
        lowered
            .script_appends
            .push(("game_start".into(), vec![op("assign")]));
        lowered.native_edits.push(NativeEdit {
            at: EditAt::Entry {
                table: "scripts".into(),
                name: "game_get_upgrade_cost".into(),
            },
            change: EditChange::Conditional {
                path: vec![1],
                cond: vec![op("eq")],
                body: vec![op("assign")],
                keep_reg0: false,
            },
            origin: "features/x.uw:1".into(),
        });
        let before = lowered.clone();
        let report = check_empty_base_hooks(&lowered).expect("written hooks are fine");
        assert_eq!(
            lowered, before,
            "the check never mutates the lowered project"
        );
        for name in [
            "game_get_troop_wage",
            "game_get_join_cost",
            "game_start",
            "game_get_upgrade_cost",
        ] {
            assert!(report.written.contains(&name.to_owned()), "{name} written");
            assert!(
                !report.unwritten.contains(&name.to_owned()),
                "{name} not unwritten"
            );
        }
        assert_eq!(
            report.unwritten_channeled.len(),
            27,
            "30 channeled minus the 3 written ones"
        );
        assert!(
            !report
                .unwritten_channeled
                .iter()
                .any(|(n, _)| n == "game_get_troop_wage"),
            "a written channeled hook is not warned about"
        );
    }

    #[test]
    fn a_required_unwritten_hook_is_an_error() {
        let inventory = vec![
            HookPlaceholder {
                script: "game_start".into(),
                channels: vec![],
                required: true,
            },
            HookPlaceholder {
                script: "game_quick_start".into(),
                channels: vec![],
                required: false,
            },
        ];
        let mut lowered = Lowered::default();
        lowered
            .script_appends
            .push(("game_quick_start".into(), vec![op("assign")]));
        let errors = check_with_inventory(&lowered, &inventory, &["game_start".into()])
            .expect_err("required must refuse");
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains("required") && errors[0].contains("game_start"),
            "{}",
            errors[0]
        );

        // the same inventory with the required hook written is fine
        lowered
            .script_appends
            .push(("game_start".into(), vec![op("assign")]));
        let report = check_with_inventory(&lowered, &inventory, &["game_start".into()])
            .expect("written required hook");
        assert_eq!(report.written.len(), 2);
        assert!(report.warning_lines().is_empty());
    }

    #[test]
    fn a_stale_required_name_is_an_error() {
        let inventory = vec![HookPlaceholder {
            script: "game_start".into(),
            channels: vec![],
            required: false,
        }];
        let lowered = Lowered::default();
        let errors = check_with_inventory(&lowered, &inventory, &["game_no_such_hook".into()])
            .expect_err("stale metadata must refuse");
        assert!(
            errors
                .iter()
                .any(|e| e.contains("game_no_such_hook") && e.contains("stale")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_wrap_prepend_is_refused_on_an_empty_base() {
        let mut lowered = Lowered::default();
        lowered
            .script_prepends
            .push(("give_center_to_lord".into(), vec![op("assign")]));
        let errors =
            check_empty_base_hooks(&lowered).expect_err("a wrap has no Native body to keep");
        assert!(
            errors
                .iter()
                .any(|e| e.contains("native()") && e.contains("give_center_to_lord")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_hook_answered_twice_over_is_refused() {
        let mut lowered = Lowered::default();
        lowered.overrides.push((
            "scripts".into(),
            "game_get_troop_wage".into(),
            Some(vec![op("assign")]),
        ));
        lowered
            .scripts
            .push(("game_get_troop_wage".into(), vec![op("assign")]));
        let errors =
            check_empty_base_hooks(&lowered).expect_err("two owners would duplicate the script");
        assert!(
            errors.iter().any(|e| e.contains("game_get_troop_wage")),
            "{errors:?}"
        );
    }

    fn parsed(src: &str) -> File {
        uw_core::parse("main", "main.uw", src).expect("test source parses")
    }

    #[test]
    fn native_calls_are_found_wherever_they_hide() {
        // the wrap line of an override
        let f = parsed("override script.give_center_to_lord {\n    native()\n}\n");
        let problems = native_call_problems(&[f]);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].line, 2);
        assert!(
            problems[0].message.contains("empty base"),
            "{}",
            problems[0].message
        );

        // the copy form as a value, nested in an expression
        let f = parsed("fn f() {\n    let x = native(1) + 2\n}\n");
        assert_eq!(native_call_problems(&[f]).len(), 1);

        // inside a listener's nested block, and in a menu option body (DIL_V1 E1 code areas)
        let f = parsed("on game.start {\n    if true {\n        native()\n    }\n}\n");
        assert_eq!(native_call_problems(&[f]).len(), 1);
        let f = parsed("menu camp {\n    text = \"Camp\"\n    option rest \"Rest\" {\n        native()\n    }\n}\n");
        assert_eq!(native_call_problems(&[f]).len(), 1);

        // the modder's own names are not the marker
        let f = parsed("fn native_x() {\n}\nfn g() {\n    native_x()\n    y.native()\n}\n");
        assert!(native_call_problems(&[f]).is_empty());
    }
}
