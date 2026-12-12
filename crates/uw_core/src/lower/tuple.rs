//! Tuples (DIL_V1 §4.5, §7; ROADMAP B2.7): several values given at once.
//!
//! - A function gives a tuple with `return (a, b)`; its kinds may be written `fn f(…): (agent, number)` (a value
//!   with no kind written is a number). The values travel in the compiler's own number registers
//!   (`kit-meta/registers.toml` `[numeric] uw_pool`, never one Native uses, §16): the function writes them as its
//!   last act, the caller copies them into locals right after `call_script`, so nothing runs in between.
//! - A kit operation that writes more than one result (`scene.boundaries()`, `ray.cast(p)`), called as a value,
//!   gives a tuple of those results. Which operations those are comes from the kit's meaning data
//!   ([`kit::multi_output_ops`]), never a hand list.
//! - `let (a, b) = …` unpacks one; `let t = …` keeps it whole and `t.0`, `t.1` read one value.
//! - A tuple holds plain values: no tuple inside a tuple, no tuple in a list, and it is never one number.

use super::kit::{self, MultiOp};
use super::{Ctx, Local, Scaled, Var, POSITION_KIND, TEXT_KIND};
use crate::ast::{AssignOp, Block, Call, Expr, Ident, Span, Stmt};
use crate::uir::RegKind;
use crate::{Arg, Error};

/// Color kind inside a tuple (`-> (text, color)` for `game_get_item_extra_text`).
pub(super) const COLOR_KIND: &str = "color";
/// Bool kind inside a tuple (`-> (text, bool)` for note hooks with 0/1 visibility).
pub(super) const BOOL_KIND: &str = "bool";

/// The kind a tuple local carries (`let t = f()`): not a kind of object, only a marker; its values are the
/// locals `t.0`, `t.1`, … (a name no source text can spell, so they never clash with the modder's).
pub(super) const TUPLE_KIND: &str = "(tuple)";

/// One value of a tuple: where it is held now and the kind of object it is (`None` = a number).
type Element = (Arg, Option<String>);

const NESTED_HELP: &str = "a tuple cannot hold another tuple\n\
    unpack the inner one first (`let (x, y) = …`), then write its values one by one: `(x, y, z)`";

const LIST_HELP: &str = "a list element holds one value, not a tuple\n\
    unpack the tuple first (`let (a, b) = …`) and store each value in its own element";

impl Ctx<'_> {
    /// The tuple a function gives, from its written kinds (`: (agent, number)`) or its `return (…)`s; `None` for a
    /// function that gives one value or none. Checked before any body is lowered, so callers know it.
    pub(super) fn fn_tuple(
        &self,
        name: &str,
        written: &[Ident],
        body: &Block,
    ) -> Result<Option<Vec<Option<String>>>, (Span, String)> {
        let mut returns = Vec::new();
        tuple_returns(body, &mut returns);
        let declared = if written.is_empty() {
            None
        } else {
            let mut kinds = Vec::with_capacity(written.len());
            for kind in written {
                if kind.text == "number" {
                    kinds.push(None);
                } else if kind.text == "bool" {
                    kinds.push(Some(BOOL_KIND.to_owned()));
                } else if kind.text == "text" {
                    kinds.push(Some(TEXT_KIND.to_owned()));
                } else if kind.text == "color" {
                    kinds.push(Some(COLOR_KIND.to_owned()));
                } else if kind.text == "ui" {
                    // An overlay handle: a builtin kind of object (like `presentation`/`menu`
                    // values), held in a number register; std.ui's bar pair returns two.
                    kinds.push(Some("ui".to_owned()));
                } else if self.is_kind(&kind.text) {
                    kinds.push(Some(kind.text.clone()));
                } else {
                    return Err((
                        kind.span,
                        format!(
                            "'{}' is not a kind a tuple can hold\nwrite `number`, `bool`, `text`, `color` or a kind of object (agent, troop, party, …)",
                            kind.text
                        ),
                    ));
                }
            }
            if kinds.iter().filter(|k| k.as_deref() == Some(TEXT_KIND)).count() > 1 {
                return Err((
                    written.first().map(|k| k.span).unwrap_or_default(),
                    format!("function '{name}' returns more than one `text` in a tuple; only one text element is supported"),
                ));
            }
            Some(kinds)
        };
        let first = returns.iter().find_map(|(len, span)| len.map(|len| (len, *span)));
        let kinds = match (declared, first) {
            (Some(kinds), _) => kinds,
            (None, Some((len, _))) => vec![None; len],
            (None, None) => return Ok(None),
        };
        let arity = kinds.len();
        if arity < 2 {
            return Err((
                first.map(|(_, span)| span).or(written.first().map(|kind| kind.span)).unwrap_or_default(),
                format!("function '{name}' gives a tuple of {arity} value(s)\na tuple holds two values or more: `return (a, b)`"),
            ));
        }
        let pool = self.data.registers.numeric.uw_pool.len();
        if arity > pool {
            return Err((
                first.map(|(_, span)| span).or(written.first().map(|kind| kind.span)).unwrap_or_default(),
                format!(
                    "function '{name}' gives {arity} values; a tuple holds at most {pool} (the compiler's own registers)\n\
                     split it in two functions, or keep the values in variables"
                ),
            ));
        }
        // a `return` giving another number of values is caught where it is lowered (`return_tuple`)
        Ok(Some(kinds))
    }

    /// The number of values `e` gives when it is a tuple: a call of a function or kit operation that gives one, or
    /// a tuple local. A written `(x, y)` is not counted here (it is a position where one value is wanted).
    pub(super) fn tuple_arity(&self, e: &Expr) -> Option<usize> {
        match e {
            Expr::Call(call) => self.call_tuple(call).map(|kinds| kinds.len()),
            Expr::Path(path) => {
                let [name] = path.parts.as_slice() else { return None };
                self.tuple_local(&name.text).map(|elements| elements.len())
            }
            _ => None,
        }
    }

    /// The kinds of the values a call gives, when it gives a tuple.
    pub(super) fn call_tuple(&self, call: &Call) -> Option<Vec<Option<String>>> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if self.user_fn(&parts).is_some() {
            let key = match parts.as_slice() {
                [name] => (self.feature.clone(), name.clone()),
                [feature, name] => (feature.clone(), name.clone()),
                _ => return None,
            };
            return self.fn_tuples.get(&key).cloned();
        }
        let op = self.multi_op(&parts)?;
        Some(op.outputs().map(|param| self.output_kind(&param.kind)).collect())
    }

    /// The kit operation with several results a call names (`scene.boundaries`), unless the first word is a name
    /// of the modder's own.
    fn multi_op(&self, parts: &[String]) -> Option<&'static MultiOp> {
        let [head, _] = parts else { return None };
        let key = (self.feature.clone(), head.clone());
        if self.local(head).is_some() || self.globals.contains_key(&key) || self.global_kinds.contains_key(&key) {
            return None;
        }
        let easy = parts.join(".");
        kit::multi_output_ops().iter().find(|op| op.easy == easy)
    }

    /// The kind of a kit result: a position, an object of a kind, or a number.
    fn output_kind(&self, kind: &str) -> Option<String> {
        if kind == "pos" {
            Some(POSITION_KIND.to_owned())
        } else if self.is_kind(kind) {
            Some(kind.to_owned())
        } else {
            None
        }
    }

    /// The values of a tuple local (`let t = f()`), in order: their locals.
    fn tuple_local(&self, name: &str) -> Option<Vec<Local>> {
        if self.local_kind(name).as_deref() != Some(TUPLE_KIND) {
            return None;
        }
        // only the scope that declares this `t`: an inner `let t = …` never borrows values of an outer `t`
        let scope = self.locals.iter().rev().find(|scope| scope.contains_key(name))?;
        let mut elements = Vec::new();
        while let Some(local) = scope.get(&format!("{name}.{}", elements.len())) {
            elements.push(local.clone());
        }
        Some(elements)
    }

    /// `t.0`: the local holding that value, when `parts` names a value of a tuple local. `Err` for a tuple local
    /// read any other way (`t`, `t.7`, `t.size`).
    fn tuple_path(&self, parts: &[String], span: Span) -> Result<Option<Local>, Error> {
        let Some(name) = parts.first() else { return Ok(None) };
        let Some(elements) = self.tuple_local(name) else { return Ok(None) };
        let last = elements.len().saturating_sub(1);
        match parts {
            [_] => Err(self.error(
                span,
                &format!(
                    "'{name}' holds {} values (a tuple), not one number\nread one of them: `{name}.0` … `{name}.{last}`, or unpack it: `let ({}) = {name}`",
                    elements.len(),
                    (0..elements.len()).map(|i| format!("v{i}")).collect::<Vec<_>>().join(", ")
                ),
            )),
            [_, index] => match index.parse::<usize>().ok().and_then(|i| elements.get(i)) {
                Some(local) => Ok(Some(local.clone())),
                None => Err(self.error(
                    span,
                    &format!("'{name}' holds {} values: `{name}.0` … `{name}.{last}`", elements.len()),
                )),
            },
            _ => Err(self.error(
                span,
                &format!(
                    "'{name}' is a tuple: take one value out first (`let v = {name}.0`), then use its properties"
                ),
            )),
        }
    }

    /// A tuple path's value (`t.0`), for [`Ctx::value_path_lang`].
    pub(super) fn tuple_path_value(&self, parts: &[String], span: Span) -> Result<Option<Scaled>, Error> {
        Ok(self.tuple_path(parts, span)?.map(|local| match local.kind.as_deref() {
            Some(POSITION_KIND) => Scaled::Engine(Arg::Name(local.name)),
            Some(_) => Scaled::Engine(Arg::Local(local.name)),
            None => Scaled::Lang(Arg::Local(local.name)),
        }))
    }

    /// The kind of `t.0`: `Some(kind)` when `parts` names a value of a tuple local.
    pub(super) fn tuple_path_kind(&self, parts: &[String]) -> Option<Option<String>> {
        let name = parts.first()?;
        let elements = self.tuple_local(name)?;
        match parts {
            [_, index] => Some(index.parse::<usize>().ok().and_then(|i| elements.get(i)).and_then(|l| l.kind.clone())),
            _ => Some(None),
        }
    }

    /// The register of `t.0` when that value is a position.
    pub(super) fn tuple_position(&self, parts: &[String]) -> Option<String> {
        let [name, index] = parts else { return None };
        let local = self.tuple_local(name)?.into_iter().nth(index.parse::<usize>().ok()?)?;
        (local.kind.as_deref() == Some(POSITION_KIND)).then_some(local.name)
    }

    /// `t.0 = v`: writes one value of a tuple local. `None` when `parts` is no tuple's.
    pub(super) fn tuple_place_set(
        &mut self,
        parts: &[String],
        op: AssignOp,
        value: &Expr,
        span: Span,
    ) -> Option<Result<(), Error>> {
        let local = match self.tuple_path(parts, span) {
            Ok(Some(local)) => local,
            Ok(None) => return None,
            Err(error) => return Some(Err(error)),
        };
        Some(match local.kind.as_deref() {
            None => self.assign_var(Var::Local(local.name.clone()), op, value, span, self.local_kind(&local.name).is_some()),
            Some(POSITION_KIND) => Err(self.error(span, "a position in a tuple is read-only: copy it out first (`let p = t.0`)")),
            Some(_) if op == AssignOp::Set => {
                let value = self.engine_value(value);
                value.and_then(|value| self.emit("assign", vec![Arg::Local(local.name), value], span))
            }
            Some(kind) => Err(self.error(span, &format!("this value of the tuple is a {kind}: it only takes `=`"))),
        })
    }

    /// The error for a tuple used where one value is wanted (`f() + 1`, `x = f()`).
    pub(super) fn tuple_as_number(&self, call: &Call, arity: usize) -> Error {
        let callee: Vec<&str> = call.callee.parts.iter().map(|part| part.text.as_str()).collect();
        let callee = callee.join(".");
        let names: Vec<String> = (0..arity).map(|i| format!("v{i}")).collect();
        self.error(
            call.span,
            &format!(
                "`{callee}()` gives {arity} values (a tuple), not one number\nunpack it: `let ({}) = {callee}(…)`, or keep it: `let t = {callee}(…)` and read `t.0`",
                names.join(", ")
            ),
        )
    }

    /// True when `value` is a tuple: written `(a, b)` or one that gives several values.
    pub(super) fn is_tuple_value(&self, value: &Expr) -> bool {
        matches!(value, Expr::Tuple { .. }) || self.tuple_arity(value).is_some()
    }

    /// A tuple written where a list element goes (`cells[i] = f()`).
    pub(super) fn tuple_in_list(&self, value: &Expr) -> Error {
        self.error(value.span(), LIST_HELP)
    }

    /// The values of a tuple, each in a holder of its own (a fresh local, or a position register), so writing them
    /// to their names never reads one that was just written (`let (a, b) = (b, a)`).
    fn tuple_parts(&mut self, e: &Expr, span: Span) -> Result<Vec<Element>, Error> {
        match e {
            Expr::Tuple { items, .. } => {
                let pins = self.pos_pins.len();
                let result = self.literal_parts(items);
                self.pos_pins.truncate(pins);
                result
            }
            Expr::Call(call) => {
                if let Some(aspect) = self.player_call(call)? {
                    return self.tuple_parts(&Expr::Call(aspect), span);
                }
                let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
                if let Some((script, arity, _)) = self.user_fn(&parts) {
                    let Some(kinds) = self.call_tuple(call) else {
                        return Err(self.not_a_tuple(e));
                    };
                    self.emit_user_call(&parts, &script, arity, call)?;
                    let mut out = Vec::with_capacity(kinds.len());
                    for (index, kind) in kinds.into_iter().enumerate() {
                        if kind.as_deref() == Some(TEXT_KIND) {
                            let dest = self.str_reg(call.span)?;
                            let src = Arg::Name(self.text_param_reg(0));
                            self.emit("str_store_string_reg", vec![dest.clone(), src], call.span)?;
                            out.push((dest, kind));
                            continue;
                        }
                        let holder = self.temp();
                        let reg = self.data.registers.numeric.uw_pool[index] as u8;
                        self.emit("assign", vec![holder.clone(), Arg::Reg(reg)], call.span)?;
                        out.push((holder, kind));
                    }
                    return Ok(out);
                }
                match self.multi_op(&parts) {
                    Some(op) => self.kit_parts(op, call),
                    None => Err(self.not_a_tuple(e)),
                }
            }
            Expr::Path(path) if path.parts.len() == 1 => {
                let Some(elements) = self.tuple_local(&path.parts[0].text) else {
                    return Err(self.not_a_tuple(e));
                };
                let mut out = Vec::with_capacity(elements.len());
                for local in elements {
                    if local.kind.as_deref() == Some(POSITION_KIND) {
                        out.push((Arg::Name(local.name), local.kind));
                        continue;
                    }
                    let holder = self.temp();
                    self.emit("assign", vec![holder.clone(), Arg::Local(local.name)], span)?;
                    out.push((holder, local.kind));
                }
                Ok(out)
            }
            _ => Err(self.not_a_tuple(e)),
        }
    }

    fn literal_parts(&mut self, items: &[Expr]) -> Result<Vec<Element>, Error> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            if matches!(item, Expr::Tuple { .. }) || self.tuple_arity(item).is_some() {
                return Err(self.error(item.span(), NESTED_HELP));
            }
            if self.is_position_expr(item) {
                let pos = self.position_value(item, item.span())?;
                if let Arg::Name(reg) = &pos {
                    self.pos_pins.push(reg.clone());
                }
                out.push((pos, Some(POSITION_KIND.to_owned())));
                continue;
            }
            let kind = self.expr_kind(item);
            let value = if kind.is_some() { self.expr(item)? } else { self.lang_value(item)? };
            if matches!(&value, Arg::Text(_)) || matches!(&value, Arg::Name(name) if super::is_str_reg(name)) {
                return Err(self.error(
                    item.span(),
                    "a text cannot be in a tuple yet\na tuple holds numbers, objects and positions; show the text where it is used",
                ));
            }
            let holder = self.temp();
            self.emit("assign", vec![holder.clone(), value], item.span())?;
            out.push((holder, kind));
        }
        Ok(out)
    }

    /// Runs a kit operation with several results; each result lands in a holder of its own.
    fn kit_parts(&mut self, op: &'static MultiOp, call: &Call) -> Result<Vec<Element>, Error> {
        let inputs = op.inputs().count();
        let given = call.args.len();
        if given < op.required_inputs || given > inputs {
            let count = if op.required_inputs == inputs {
                inputs.to_string()
            } else {
                format!("{} to {inputs}", op.required_inputs)
            };
            return Err(self.error(call.span, &format!("'{}' takes {count} argument(s)", op.easy)));
        }
        let pins = self.pos_pins.len();
        let result = self.kit_parts_pinned(op, call);
        let drained: Vec<String> = self.pos_pins.split_off(pins);
        // Mint liveness (W8-2 pin hook): the pinned inputs were consumed by
        // the operation emitted inside `kit_parts_pinned`, so their mints die
        // here; pinned outputs escape as tuple elements and are not drained.
        if let Ok(out) = &result {
            let out_regs: std::collections::BTreeSet<&str> = out
                .iter()
                .filter(|(_, kind)| kind.as_deref() == Some(POSITION_KIND))
                .filter_map(|(holder, _)| match holder {
                    Arg::Name(reg) => Some(reg.as_str()),
                    _ => None,
                })
                .collect();
            let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for name in &drained {
                if out_regs.contains(name.as_str()) {
                    continue;
                }
                if seen.insert(name.as_str()) {
                    if let Some(mint) = self.uir_rec.latest_mint(RegKind::Pos, name) {
                        self.uir_rec.record_mint_dead(mint);
                    }
                }
            }
        }
        result
    }

    fn kit_parts_pinned(&mut self, op: &'static MultiOp, call: &Call) -> Result<Vec<Element>, Error> {
        let span = call.span;
        let mut args = Vec::with_capacity(op.params.len());
        let mut out = Vec::new();
        let mut fixed = false;
        let mut next_arg = call.args.iter();
        for param in &op.params {
            if param.out {
                let kind = self.output_kind(&param.kind);
                let holder = if kind.as_deref() == Some(POSITION_KIND) {
                    let pos = self.pos_reg(span)?;
                    if let Arg::Name(reg) = &pos {
                        self.pos_pins.push(reg.clone());
                    }
                    pos
                } else {
                    self.temp()
                };
                args.push(holder.clone());
                out.push((holder, kind));
                continue;
            }
            // an optional input left out: it and every one after it (they are trailing) take the engine's default
            let Some(arg) = next_arg.next() else { break };
            let unit = if param.kind == "pos" { "position" } else { kit::param_unit(&param.name) };
            let value = match (unit, arg) {
                ("position", other) => {
                    let pos = self.position_value(other, span)?;
                    if let Arg::Name(reg) = &pos {
                        self.pos_pins.push(reg.clone());
                    }
                    pos
                }
                ("text", other) => {
                    let value = self.expr(other)?;
                    self.unit_value(value, Some("text"), span)?
                }
                ("fixed", other) => {
                    fixed = true;
                    self.expr(other)?
                }
                (_, Expr::Path(path)) => self.value_path_in(path, true)?,
                (_, other) => self.engine_value(other)?,
            };
            args.push(value);
        }
        if fixed {
            self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        }
        if op.can_fail {
            // when it fails (`ray.cast` hits nothing) an object result is none (-1) and a number result 0
            for (holder, kind) in &out {
                if kind.as_deref() != Some(POSITION_KIND) {
                    let empty = if kind.is_some() { -1 } else { 0 };
                    self.emit("assign", vec![holder.clone(), Arg::Int(empty)], span)?;
                }
            }
            self.emit("try_begin", Vec::new(), span)?;
            self.emit(&op.native, args, span)?;
            self.emit("try_end", Vec::new(), span)?;
        } else {
            self.emit(&op.native, args, span)?;
        }
        for (holder, kind) in &out {
            if kind.is_none() {
                // a number result is in whole units; the language counts thousandths
                self.emit("val_mul", vec![holder.clone(), Arg::Int(1000)], span)?;
            }
        }
        Ok(out)
    }

    fn not_a_tuple(&self, e: &Expr) -> Error {
        self.error(
            e.span(),
            "this gives one value, not a tuple\n`let (a, b) = …` unpacks a function that returns `(…)`, a kit operation with several results, or `(x, y)`",
        )
    }

    /// `let (a, b) = f()`.
    pub(super) fn let_tuple(&mut self, names: &[Ident], value: &Expr, span: Span) -> Result<(), Error> {
        if let Some(arity) = self.written_arity(value) {
            if arity != names.len() {
                let written: Vec<&str> = names.iter().map(|name| name.text.as_str()).collect();
                let wanted: Vec<String> = (0..arity).map(|i| written.get(i).map_or(format!("v{i}"), |s| (*s).to_owned())).collect();
                return Err(self.error(
                    span,
                    &format!(
                        "this gives {arity} values, but {} name(s) are written\nwrite one name per value: `let ({}) = …` (`_` skips one)",
                        names.len(),
                        wanted.join(", ")
                    ),
                ));
            }
        }
        let parts = self.tuple_parts(value, span)?;
        for (name, (holder, kind)) in names.iter().zip(parts) {
            if name.text == "_" {
                continue;
            }
            self.bind(&name.text, holder, kind, name.span)?;
        }
        Ok(())
    }

    /// `let t = f()`: the tuple kept whole, its values in `t.0`, `t.1`, ….
    pub(super) fn let_tuple_local(&mut self, name: &Ident, value: &Expr, span: Span) -> Result<(), Error> {
        let parts = self.tuple_parts(value, span)?;
        if parts.iter().any(|(_, kind)| kind.as_deref() == Some(TEXT_KIND)) {
            // a text lives in a string register, which a tuple kept whole has no place for
            let names: Vec<String> = (0..parts.len()).map(|i| format!("v{i}")).collect();
            return Err(self.error(
                span,
                &format!("a tuple with a text in it cannot be kept whole\ngive each value a name: `let ({}) = …`", names.join(", ")),
            ));
        }
        // fresh holders per `let`, so an inner `let t = …` never overwrites an outer `t`'s values
        let Arg::Local(base) = self.temp() else { return Err(self.error(span, "temp gives a local")) };
        // a shorter redeclaration in the same scope must not keep the old `t.2`
        if let Some(scope) = self.locals.last_mut() {
            let stale = format!("{}.", name.text);
            scope.retain(|key, _| !key.starts_with(&stale));
        }
        self.declare_local(&name.text, &format!(":{}{}", self.local_prefix, name.text), Some(TUPLE_KIND.to_owned()));
        for (index, (holder, kind)) in parts.into_iter().enumerate() {
            let element = format!("{}.{index}", name.text);
            if kind.as_deref() == Some(POSITION_KIND) {
                let Arg::Name(reg) = holder else {
                    return Err(self.error(span, "a position is held in a position register"));
                };
                self.declare_local(&element, &reg, kind);
                continue;
            }
            let local = format!("{base}_{}_{index}", name.text);
            self.emit("assign", vec![Arg::Local(local.clone()), holder], span)?;
            self.declare_local(&element, &local, kind);
        }
        Ok(())
    }

    /// One name of `let (a, b)`: a position names its register, any other value is copied into `:name`.
    fn bind(&mut self, name: &str, holder: Arg, kind: Option<String>, span: Span) -> Result<(), Error> {
        if kind.as_deref() == Some(POSITION_KIND) {
            let Arg::Name(reg) = holder else {
                return Err(self.error(span, "a position is held in a position register"));
            };
            self.declare_local(name, &reg, kind);
            return Ok(());
        }
        if kind.as_deref() == Some(TEXT_KIND) {
            let Arg::Name(reg) = holder else {
                return Err(self.error(span, "a text is held in a string register"));
            };
            self.bind_text(name, &reg);
            return Ok(());
        }
        let local = self.new_native(name, self.locals.len().saturating_sub(1));
        self.emit("assign", vec![Arg::Local(local.clone()), holder], span)?;
        self.declare_local(name, &local, kind);
        Ok(())
    }

    /// The number of values `e` gives as written: a tuple's items or [`Ctx::tuple_arity`].
    fn written_arity(&self, e: &Expr) -> Option<usize> {
        match e {
            Expr::Tuple { items, .. } => Some(items.len()),
            other => self.tuple_arity(other),
        }
    }

    /// `return (a, b)` in a function that gives a tuple: the values go into the compiler's own registers, in order.
    pub(super) fn return_tuple(&mut self, value: Option<&Expr>, span: Span) -> Result<(), Error> {
        let kinds = self.ret_tuple.clone().unwrap_or_default();
        let arity = kinds.len();
        let Some(value) = value else {
            return Err(self.error(span, &format!("this function gives {arity} values\nreturn them all: `return (a, b)`")));
        };
        match self.written_arity(value) {
            Some(len) if len == arity => {}
            Some(len) => {
                return Err(self.error(
                    span,
                    &format!("this function gives {arity} values, but this `return` gives {len}\nevery `return` gives the same number of values"),
                ))
            }
            None => {
                return Err(self.error(
                    span,
                    &format!("this function gives {arity} values, but this `return` gives one\nreturn them all: `return (a, b)`"),
                ))
            }
        }
        if let Expr::Tuple { items, .. } = value {
            // Mixed tuples with a `text` element (e.g. `-> (text, color)` or `-> (text, bool)` for engine hooks):
            // lower each element according to its declared kind so text goes to the text return register and
            // numbers/colors go to `uw_pool`.
            if kinds.iter().any(|k| k.as_deref() == Some(TEXT_KIND)) {
                let mut numeric_holders: Vec<(usize, Arg)> = Vec::new();
                for (index, (item, kind)) in items.iter().zip(&kinds).enumerate() {
                    if kind.as_deref() == Some(TEXT_KIND) {
                        continue;
                    }
                    let val = if kind.as_deref() == Some(BOOL_KIND) && !matches!(item, Expr::Bool { .. }) {
                        self.cond_value(item)?
                    } else if kind.is_some() && !matches!(kind.as_deref(), Some(COLOR_KIND) | Some(BOOL_KIND)) {
                        self.expr(item)?
                    } else {
                        self.lang_value(item)?
                    };
                    let holder = self.temp();
                    self.emit("assign", vec![holder.clone(), val], item.span())?;
                    numeric_holders.push((index, holder));
                }
                // the text last: a number's call may take a text of its own in the same register
                for (item, _) in items.iter().zip(&kinds).filter(|(_, kind)| kind.as_deref() == Some(TEXT_KIND)) {
                    let dest = Arg::Name(self.text_param_reg(0));
                    let val = self.expr(item)?;
                    match val {
                        Arg::Text(t) => {
                            self.emit("str_store_string", vec![dest, Arg::Text(t)], item.span())?;
                        }
                        Arg::Name(reg) if super::is_str_reg(&reg) => {
                            self.emit("str_store_string_reg", vec![dest, Arg::Name(reg)], item.span())?;
                        }
                        _ => {
                            return Err(self.error(
                                item.span(),
                                "this tuple position expects a text: write `\"…\"` or a text variable",
                            ));
                        }
                    }
                }
                for (index, holder) in numeric_holders {
                    let reg = self.data.registers.numeric.uw_pool[index] as u8;
                    self.emit("assign", vec![Arg::Reg(reg), holder], span)?;
                }
                return Ok(());
            }
            for (index, (item, kind)) in items.iter().zip(&kinds).enumerate() {
                if let (Some(found), None) = (self.expr_kind(item), kind) {
                    return Err(self.error(
                        item.span(),
                        &format!(
                            "value {index} of this tuple is a {found}, but the function says nothing of its kinds\nwrite them after the parameters: `fn f(…): ({})`",
                            kinds
                                .iter()
                                .enumerate()
                                .map(|(i, k)| if i == index { found.clone() } else { k.clone().unwrap_or_else(|| "number".to_owned()) })
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    ));
                }
            }
        }
        let parts = self.tuple_parts(value, span)?;
        for (index, (holder, kind)) in parts.into_iter().enumerate() {
            if kind.as_deref() == Some(POSITION_KIND) {
                return Err(self.error(
                    span,
                    "a function cannot give a position in a tuple yet\ngive its numbers instead: `return (p.x, p.y)`",
                ));
            }
            if kind.as_deref() == Some(TEXT_KIND) {
                let dest = Arg::Name(self.text_param_reg(0));
                self.emit("str_store_string_reg", vec![dest, holder], span)?;
                continue;
            }
            let reg = self.data.registers.numeric.uw_pool[index] as u8;
            self.emit("assign", vec![Arg::Reg(reg), holder], span)?;
        }
        Ok(())
    }
}

/// Every `return <value>` of a body (inside `if`/`for` too): the number of values when it is a written tuple.
fn tuple_returns(body: &Block, out: &mut Vec<(Option<usize>, Span)>) {
    for stmt in body {
        match stmt {
            Stmt::Return { value: Some(Expr::Tuple { items, .. }), span } => out.push((Some(items.len()), *span)),
            Stmt::Return { value: Some(_), span } => out.push((None, *span)),
            Stmt::If { then, otherwise, .. } => {
                tuple_returns(then, out);
                if let Some(otherwise) = otherwise {
                    tuple_returns(otherwise, out);
                }
            }
            Stmt::For { body, .. } | Stmt::While { body, .. } => tuple_returns(body, out),
            _ => {}
        }
    }
}
