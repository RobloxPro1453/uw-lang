//! User function calls: argument order and names, list parameters, and `inline fn` expansion.

use super::*;

impl Ctx<'_> {
    pub(super) fn user_fn(&self, parts: &[String]) -> Option<(String, usize, bool)> {
        if let Some(hit) = self.user_fn_direct(parts) {
            return Some(hit);
        }
        // Slice 0 (fn-value): a `const` alias to a named function (`const heal = damage`)
        // resolves to that function at compile time, so the alias call lowers to the
        // direct call in both lowering routes (design doc §8).
        let target = self.resolve_alias(parts);
        if target.as_slice() != parts {
            return self.user_fn_direct(&target);
        }
        None
    }

    fn user_fn_direct(&self, parts: &[String]) -> Option<(String, usize, bool)> {
        match parts {
            [name] => {
                let &(arity, has_ret) = self.fns.get(&(self.feature.clone(), name.clone()))?;
                Some((format!("script_uw_{}_{}", self.here(), name), arity, has_ret))
            }
            [feature, name] => {
                let (feature, name) = self.qualify(feature, name);
                let &(arity, has_ret) = self.fns.get(&(feature.clone(), name.clone()))?;
                Some((format!("script_uw_{}_{name}", self.pre(&feature)), arity, has_ret))
            }
            _ => None,
        }
    }

    /// Follows `const` aliases (`const a = b`, `const b = damage`) to the name underneath;
    /// the parts themselves when the head is no alias. Bounded, so a const cycle ends.
    pub(super) fn resolve_alias(&self, parts: &[String]) -> Vec<String> {
        let mut cur: Vec<String> = parts.to_vec();
        for _ in 0..8 {
            let key = match cur.as_slice() {
                [name] => (self.feature.clone(), name.clone()),
                [feature, name] => self.qualify(feature, name),
                _ => return cur,
            };
            let Some(Expr::Path(path)) = self.consts.get(&key) else { return cur };
            let target: Vec<String> = path.parts.iter().map(|p| p.text.clone()).collect();
            if target.len() == 1 || target.len() == 2 {
                cur = target;
            } else {
                return cur;
            }
        }
        cur
    }

    /// A kit operation, property or script has no parameter names to match: `f(x = 1)` is only for UW functions.
    pub(super) fn no_names(&self, call: &Call) -> Result<(), Error> {
        match call.names.iter().flatten().next() {
            Some(name) => Err(self.error(
                name.span,
                &format!(
                    "'{}' is not a UW function: named arguments (`{} = …`) work for functions written with `fn`; \
                     pass the values in order",
                    call.callee.parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("."),
                    name.text
                ),
            )),
            None => Ok(()),
        }
    }

    /// The arguments of a call of a UW function in parameter order: written ones in order, then named ones in their
    /// place, then each left-out parameter's default (B3.3).
    pub(super) fn ordered_args(&self, parts: &[String], arity: usize, call: &Call) -> Result<Vec<Expr>, Error> {
        let shown = parts.join(".");
        // A `const` alias orders its arguments by the target function's parameters.
        let resolved = self.resolve_alias(parts);
        let key = match resolved.as_slice() {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return Ok(call.args.clone()),
        };
        let Some(params) = self.fn_params.get(&key) else { return Ok(call.args.clone()) };
        let mut slots: Vec<Option<Expr>> = vec![None; arity];
        let mut seen_named = false;
        for (index, arg) in call.args.iter().enumerate() {
            match call.names.get(index).cloned().flatten() {
                None => {
                    if seen_named {
                        return Err(self.error(
                            arg.span(),
                            &format!("in '{shown}(…)' a value without a name cannot follow a named one (`x = …`)"),
                        ));
                    }
                    if index >= arity {
                        return Err(self.error(call.span, &format!("'{shown}' takes {arity} argument(s)")));
                    }
                    slots[index] = Some(arg.clone());
                }
                Some(name) => {
                    seen_named = true;
                    let Some(at) = params.names.iter().position(|p| *p == name.text) else {
                        let near = params
                            .names
                            .iter()
                            .map(|p| (edit_distance(&name.text, p), p))
                            .filter(|(distance, p)| *distance <= (p.len() / 3).max(1))
                            .min_by_key(|(distance, _)| *distance)
                            .map(|(_, p)| format!("\n  did you mean `{p} = …`?"))
                            .unwrap_or_default();
                        return Err(self.error(
                            name.span,
                            &format!(
                                "'{shown}' has no parameter '{}' (it has: {}){near}",
                                name.text,
                                params.names.join(", ")
                            ),
                        ));
                    };
                    if slots[at].is_some() {
                        return Err(self.error(name.span, &format!("'{}' is given twice in this call", name.text)));
                    }
                    slots[at] = Some(arg.clone());
                }
            }
        }
        let mut out = Vec::with_capacity(arity);
        for (at, slot) in slots.into_iter().enumerate() {
            match slot.or_else(|| params.defaults.get(at).cloned().flatten()) {
                Some(value) => out.push(value),
                None => {
                    return Err(self.error(
                        call.span,
                        &format!(
                            "'{shown}' takes {arity} argument(s): '{}' has no value (write `{shown}(…, {} = …)` \
                             or give it a default in the `fn`)",
                            params.names[at], params.names[at]
                        ),
                    ))
                }
            }
        }
        for (at, value) in out.iter().enumerate() {
            let scalar = params.scalars.get(at).cloned().flatten();
            if let Some(scalar) = scalar {
                let name = &params.names[at];
                self.scalar_value_check(name, scalar == "bool", value, &format!("parameter '{name}' of '{shown}'"))?;
            }
            let Some(want) = params.kinds.get(at).cloned().flatten() else { continue };
            // An fn-typed parameter: only a function value of exactly that
            // signature may ride it (a number or a differently-shaped function
            // would be called through the declared type at runtime).
            if let Some(want_ty) = crate::ty::fn_kind_ty(&want) {
                self.fn_value_check(
                    &want_ty,
                    value,
                    value.span(),
                    &format!("parameter '{}' of '{shown}'", params.names[at]),
                )?;
                continue;
            }
            if want == "pos" || !self.is_kind(&want) {
                continue; // `number`, `bool`, `text`, `pos`, a list: checked where the value is lowered
            }
            let Some(have) = self.expr_kind(value).filter(|have| *have != want) else { continue };
            return Err(self.error(value.span(), &self.kind_mismatch(&shown, &params.names[at], &want, &have, value)));
        }
        Ok(out)
    }

    /// "`f` takes a troop for 'who', this is an agent", with the kit getter that turns one into the other when
    /// there is one (`a.troop_id`).
    fn kind_mismatch(&self, shown: &str, param: &str, want: &str, have: &str, value: &Expr) -> String {
        let mut message = format!("'{shown}' takes a {want} for '{param}', but this is a {have}");
        if let Expr::Path(path) = value {
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            for suffix in ["_id", "_no"] {
                let mut candidate = parts.clone();
                candidate.push(format!("{want}{suffix}"));
                if self.getter_kind(&candidate).as_deref() == Some(want) {
                    message.push_str(&format!("\n  did you mean `{}`?", candidate.join(".")));
                    return message;
                }
            }
        }
        message.push_str(&format!("\n  pass a {want} here, or change the parameter to `{param}: {have}`"));
        message
    }

    /// B1.3: what may go into a `bool` / `number` place. A bool takes `true`, `false` or a condition, never a
    /// number; `none` (no object) only goes into an object or class place.
    pub(super) fn scalar_value_check(&self, name: &str, is_bool: bool, value: &Expr, what: &str) -> Result<(), Error> {
        if is_none_expr(value) && self.local("none").is_none() {
            let ty = if is_bool { "bool" } else { "number" };
            return Err(self.error(
                value.span(),
                &format!("{what} is a {ty}: `none` (no object) only goes into an object or class value; write `0`{}", if is_bool { " or `false`" } else { "" }),
            ));
        }
        if is_bool && is_number_expr(value) {
            return Err(self.error(
                value.span(),
                &format!("{what} is a bool: it takes `true`, `false` or a condition, not a number; for \"n is not zero\" write `n != 0` (`{name} = n != 0`)"),
            ));
        }
        Ok(())
    }

    pub(super) fn fn_param_name(&self, parts: &[String], index: usize) -> String {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return String::new(),
        };
        self.fn_params.get(&key).and_then(|p| p.names.get(index).cloned()).unwrap_or_default()
    }

    /// Why a parameter type is not accepted, if it is not: `number`, `bool`, a kind, `list`, `list of <kind>`.
    pub(super) fn param_type_problem(&self, kind: &str) -> Option<String> {
        match kind {
            "number" | "bool" | "list" | "text" => None,
            // Slice 0 fn-value: an fn-type parameter is accepted (stored as a plain
            // script-parameter local); calling through it is refused at the call site.
            k if k.starts_with("fn(") && crate::ty::fn_kind_ty(k).is_some() => None,
            list if list.starts_with("list:") => {
                let of = &list["list:".len()..];
                (!self.is_kind(of)).then(|| format!("'{of}' is not a kind of object for `list of …` (agent, troop, …)"))
            }
            "pos" => None,
            _ if self.is_kind(kind) => None,
            _ => Some(format!("'{kind}' is not a type (number, bool, agent, troop, party, item, …)")),
        }
    }

    /// The (feature, name) of an `inline fn` that `parts` names, if it names one.
    pub(super) fn inline_key(&self, parts: &[String]) -> Option<(String, String)> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return None,
        };
        self.inline_fns.contains_key(&key).then_some(key)
    }

    /// Writes an `inline fn`'s body where it is called (B3.5): each argument is worked out once into a local of
    /// its own, the body runs with the function's own names (feature, `let` locals under a fresh prefix, no
    /// enclosing loop), and a `return` gives the value (`Value`), joins the condition (`Cond`), or is dropped (`Stmt`).
    pub(super) fn inline_call(&mut self, parts: &[String], call: &Call, use_: InlineUse) -> Result<Option<Arg>, Error> {
        let key = self.inline_key(parts).ok_or_else(|| {
            self.error(call.span, &format!("'{}' is not an inline fn (internal mismatch)", parts.join(".")))
        })?;
        if self.inline_stack.contains(&key) {
            return Err(self.error(
                call.span,
                &format!("inline fn '{}' calls itself: its body would never end; write a plain `fn`", parts.join(".")),
            ));
        }
        let inline = self.inline_fns.get(&key).cloned().ok_or_else(|| {
            self.error(call.span, &format!("'{}' is not an inline fn (internal mismatch)", parts.join(".")))
        })?;
        let arity = inline.params.len();
        let args = self.ordered_args(parts, arity, call)?;
        let prefix = format!("_uw_inl{}_", self.inline_count);
        self.inline_count += 1;
        let mut bound = Vec::with_capacity(arity);
        // `pos` arguments stay pinned until the body has run; their copy
        // registers are collected so their mints can end when the body scope
        // closes (see the hook at the pin truncate below).
        let mut arg_pos_copies: Vec<String> = Vec::new();
        let arg_pins = self.pos_pins.len();
        let arg_str_pins = self.str_pins.len();
        let mut calls_after_text: Option<usize> = None;
        let bound_result = (|| -> Result<(), Error> {
            for ((param, kind), arg) in inline.params.iter().zip(&inline.kinds).zip(&args) {
                if let Some(list_kind) = kind.clone().filter(|k| is_list_kind(k)) {
                    let local = self.list_local();
                    let [holder, base, len] = self.list_arg(arg, param, &list_kind)?;
                    for (part, value) in [("holder", holder), ("base", base), ("len", len)] {
                        self.emit("assign", vec![Arg::Local(format!("{local}_{part}")), value], arg.span())?;
                    }
                    bound.push((param.clone(), local, Some(list_kind)));
                    continue;
                }
                if kind.as_deref() == Some("pos") {
                    let reg = self.inline_pos_param(arg, param)?;
                    // pinned until the body runs, so a later argument never takes its register
                    self.pos_pins.push(reg.clone());
                    arg_pos_copies.push(reg.clone());
                    bound.push((param.clone(), reg, Some(POSITION_KIND.to_owned())));
                    continue;
                }
                if kind.as_deref() == Some("text") {
                    let value = self.expr(arg)?;
                    if !is_text_arg(&value) {
                        return Err(self.error(
                            arg.span(),
                            &format!(
                                "'{}' takes a text here: write it in quotes (`\"{{n}}\"` shows a number)",
                                parts.join(".")
                            ),
                        ));
                    }
                    let reg = self.inline_text_arg(value, arg.span())?;
                    self.str_pins.push(reg.clone());
                    calls_after_text.get_or_insert(self.text_clobbers);
                    bound.push((param.clone(), reg, Some(TEXT_KIND.to_owned())));
                    continue;
                }
                let kind = kind.clone().or_else(|| self.expr_kind(arg));
                let value = self.expr(arg)?;
                if is_text_arg(&value) {
                    if kind.is_none() {
                        // an untyped inline parameter takes a text too: it becomes a text local of the body
                        let reg = self.inline_text_arg(value, arg.span())?;
                        self.str_pins.push(reg.clone());
                        calls_after_text.get_or_insert(self.text_clobbers);
                        bound.push((param.clone(), reg, Some(TEXT_KIND.to_owned())));
                        continue;
                    }
                    return Err(self.error(arg.span(), "a text cannot be passed to a function yet (DIL_V1 B2.1)"));
                }
                let local = format!(":{prefix}{param}");
                self.emit("assign", vec![Arg::Local(local.clone()), value], arg.span())?;
                bound.push((param.clone(), local, kind));
            }
            if calls_after_text.is_some_and(|calls| calls != self.text_clobbers) {
                return Err(self.error(
                    call.span,
                    &format!(
                        "an argument of '{}' calls a function after a text argument, and the call reuses the \
                         string registers; work that argument out into a `let` before the call",
                        parts.join(".")
                    ),
                ));
            }
            Ok(())
        })();
        if bound_result.is_err() {
            self.str_pins.truncate(arg_str_pins);
            self.pos_pins.truncate(arg_pins);
        }
        bound_result?;
        let ret_bool = self.bool_fns.contains(&key);
        let saved_feature = std::mem::replace(&mut self.feature, key.0.clone());
        let saved_prefix = std::mem::replace(&mut self.local_prefix, prefix);
        let saved_loops = std::mem::take(&mut self.loops);
        let saved_locals = std::mem::take(&mut self.locals);
        // the caller's names are hidden from the body, but its live positions and texts keep their registers
        let prev_pins = self.pos_pins.len();
        let live: Vec<String> = saved_locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(POSITION_KIND))
            .map(|local| local.name.clone())
            .collect();
        let live_text: Vec<String> = saved_locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(TEXT_KIND))
            .map(|local| local.name.clone())
            .collect();
        self.pos_pins.extend(live);
        self.str_pins.extend(live_text);
        self.inline_stack.push(key);
        self.locals.push(BTreeMap::new());
        for (param, local, kind) in &bound {
            if kind.as_deref() == Some(TEXT_KIND) {
                self.bind_text(param, local);
            } else {
                self.declare_local(param, local, kind.clone());
            }
        }
        let result = (|| -> Result<Option<Arg>, Error> {
            match inline.body.split_last() {
                Some((Stmt::Return { value: Some(value), .. }, lets)) => {
                    self.stmts(&lets.to_vec())?;
                    match use_ {
                        InlineUse::Cond => self.cond(value).map(|_| None),
                        InlineUse::Value if ret_bool && !matches!(value, Expr::Bool { .. }) => {
                            self.cond_value(value).map(Some)
                        }
                        InlineUse::Value => {
                            // copied now, as a script's `reg0` would be: `read() + bump()` must not see bump's change
                            let result = self.lang_value(value)?;
                            if is_text_arg(&result) {
                                return Err(self.error(
                                    value.span(),
                                    "an inline fn cannot give back a text: make it a plain `fn`",
                                ));
                            }
                            let dest = self.temp();
                            self.emit("assign", vec![dest.clone(), result], value.span())?;
                            Ok(Some(dest))
                        }
                        InlineUse::Stmt => {
                            let result = self.expr(value)?;
                            if is_text_arg(&result) {
                                return Err(self.error(
                                    value.span(),
                                    "an inline fn cannot give back a text: make it a plain `fn`",
                                ));
                            }
                            Ok(None)
                        }
                    }
                }
                _ => self.stmts(&inline.body).map(|_| None),
            }
        })();
        self.locals = saved_locals;
        self.str_pins.truncate(arg_str_pins);
        self.pos_pins.truncate(prev_pins.min(arg_pins));
        // Mint liveness (W8-2 pin hook): the pinned `pos` argument copies were
        // consumed by the body just run (a returned copy by the `assign` into
        // the result temp) and their scope is restored away, so their mints
        // die here. The caller's live positions re-pinned for the body are
        // deliberately not in `arg_pos_copies`: they escape back to the caller.
        if result.is_ok() {
            let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for reg in &arg_pos_copies {
                if seen.insert(reg.as_str()) {
                    if let Some(mint) = self.uir_rec.latest_mint(RegKind::Pos, reg) {
                        self.uir_rec.record_mint_dead(mint);
                    }
                }
            }
        }
        self.inline_stack.pop();
        self.loops = saved_loops;
        self.local_prefix = saved_prefix;
        self.feature = saved_feature;
        result
    }

    pub(super) fn emit_user_call(&mut self, parts: &[String], script: &str, arity: usize, call: &Call) -> Result<(), Error> {
        let span = call.span;
        self.plain_flow_call(parts, span)?;
        let args = self.ordered_args(parts, arity, call)?;
        let lists = self.fn_lists(parts);
        let positions = self.fn_positions(parts);
        let texts = self.fn_texts(parts);
        let mut call_args = Vec::with_capacity(1 + args.len());
        call_args.push(Arg::Name(script.to_owned()));
        // text arguments: worked out first (pinned), moved into the parameter registers just before the call
        let pins = self.str_pins.len();
        let mut moves: Vec<(String, String)> = Vec::new();
        // Text arguments already standing in their parameter register
        // (`src == dst`): `move_text_args` retains those moves away, so they
        // are collected for the mint hook at the pin drain below.
        let mut in_place_text: Vec<String> = Vec::new();
        let mut calls_after_text: Option<usize> = None;
        let result = (|| {
        for (index, arg) in args.iter().enumerate() {
            if positions.get(index).copied().unwrap_or(false) {
                let name = self.fn_param_name(parts, index);
                call_args.extend(self.pos_arg(arg, &name)?);
                continue;
            }
            if texts.get(index).copied().unwrap_or(false) {
                let value = self.expr(arg)?;
                if !is_text_arg(&value) {
                    return Err(self.error(
                        arg.span(),
                        &format!("'{}' takes a text here: write it in quotes (`\"{{n}}\"` shows a number)", parts.join(".")),
                    ));
                }
                let Arg::Name(reg) = self.text_reg(value, arg.span())? else { return Err(self.error(arg.span(), "text_reg gives a register")) };
                self.str_pins.push(reg.clone());
                let dst = self.text_param_reg(moves.len());
                if reg == dst {
                    in_place_text.push(reg.clone());
                }
                moves.push((reg, dst));
                calls_after_text.get_or_insert(self.text_clobbers);
                continue;
            }
            if let Some(list_kind) = lists.get(index).cloned().flatten() {
                let name = self.fn_param_name(parts, index);
                let [holder, base, len] = self.list_arg(arg, &name, &list_kind)?;
                // the holder as it is now: a later argument may change the object it names
                let held = self.temp();
                self.emit("assign", vec![held.clone(), holder], arg.span())?;
                call_args.extend([held, base, len]);
                continue;
            }
            let value = self.expr(arg)?;
            // A text is shown, never stored (§6): as a script parameter it would arrive as the quick string's
            // number and show some other text of the game. Refused until texts can travel (DIL_V1 B2.1).
            if matches!(&value, Arg::Text(_)) || matches!(&value, Arg::Name(name) if is_str_reg(name)) {
                return Err(self.error(
                    arg.span(),
                    &format!(
                        "a text cannot be passed to '{}' yet: it would arrive as a number and show another text; \
                         write the text where it is used (`b = ui.button(\"Pay\")`), or pass a number and pick \
                         the text with if/else inside the function",
                        parts.join(".")
                    ),
                ));
            }
            call_args.push(value);
        }
        if calls_after_text.is_some_and(|calls| calls != self.text_clobbers) {
            return Err(self.error(
                span,
                &format!(
                    "an argument of '{}' calls a function after a text argument, and the call reuses the string                      registers; work that argument out into a `let` before the call",
                    parts.join(".")
                ),
            ));
        }
        self.move_text_args(std::mem::take(&mut moves), span)
        })();
        self.str_pins.truncate(pins);
        // Mint liveness (W8-2 pin hook): an in-place text argument (`src ==
        // dst`) never enters `move_text_args`, so nothing ended its mint
        // there; end it here, at the pin drain -- the same point where the
        // moved arguments' mints end inside `move_text_args`. Moved
        // arguments are not ended again.
        if result.is_ok() {
            let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for reg in &in_place_text {
                if seen.insert(reg.as_str()) {
                    if let Some(mint) = self.uir_rec.latest_mint(RegKind::Text, reg) {
                        self.uir_rec.record_mint_dead(mint);
                    }
                }
            }
        }
        result?;
        // the function called may write the shared position registers: keep the caller's live ones
        let saved = self.save_positions(span)?;
        self.emit("call_script", call_args, span)?;
        self.restore_positions(saved, span)
    }

    /// The declared `fn(…)` type text of the function `parts` names, synthesized from
    /// its parameter kinds and return-set membership (slice 1: a bare fn name in a
    /// `let` gets this kind so the local can be called through). Covers number/bool/
    /// text/pos and unit returns; an object-kind return has no stored word here.
    pub(super) fn fn_type_text_of(&self, parts: &[String]) -> Option<String> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return None,
        };
        let params = self.fn_params.get(&key)?;
        let (_, has_ret) = self.fns.get(&key)?;
        let words: Vec<String> = params
            .kinds
            .iter()
            .map(|kind| kind.clone().unwrap_or_else(|| "number".to_owned()))
            .collect();
        let ret = if self.number_fns.contains(&key) {
            "number"
        } else if self.bool_fns.contains(&key) {
            "bool"
        } else if self.text_fns.contains(&key) {
            "text"
        } else if self.pos_fns.contains(&key) {
            "pos"
        } else {
            ""
        };
        if *has_ret && ret.is_empty() {
            return None;
        }
        if ret.is_empty() {
            Some(format!("fn({})", words.join(", ")))
        } else {
            Some(format!("fn({}) -> {ret}", words.join(", ")))
        }
    }

    /// The declared `fn(…)` type of a local holding a function value, if it has one.
    pub(super) fn fn_type_of_local(&self, name: &str) -> Option<crate::ty::Ty> {
        let kind = self.local_kind(name)?;
        crate::ty::fn_kind_ty(&kind)
    }

    /// The fn type of an expression that is a function value: a named function
    /// (through a `const` alias too), or a local/parameter already holding one.
    /// `None` for anything else (a number, a call, …) — the places that require
    /// a function value refuse on that, so a plain value can never slip into an
    /// fn-typed parameter or variable and be called as if it were a script.
    pub(super) fn fn_value_ty(&self, e: &Expr) -> Option<crate::ty::Ty> {
        let Expr::Path(path) = e else { return None };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if parts.len() == 1 {
            if let Some(ty) = self.fn_type_of_local(&parts[0]) {
                return Some(ty);
            }
        }
        if self.user_fn(&parts).is_some() && self.inline_key(&parts).is_none() {
            let resolved = self.resolve_alias(&parts);
            let text = self.fn_type_text_of(&resolved)?;
            return crate::ty::fn_kind_ty(&text);
        }
        None
    }

    /// Whether `value` may stand where a function value of type `want` is required
    /// (an fn-typed parameter or variable): the signature must match exactly,
    /// since the indirect call is emitted from the declared type, not the target's.
    pub(super) fn fn_value_check(&self, want: &crate::ty::Ty, value: &Expr, span: Span, what: &str) -> Result<(), Error> {
        match self.fn_value_ty(value) {
            Some(have) if have == *want => Ok(()),
            Some(have) => Err(self.error(
                span,
                &format!("{what} takes a `{}` function value, but this is a `{}`: the signatures must match exactly, or the call would pass its arguments by the wrong shape", want.name(), have.name()),
            )),
            None => Err(self.error(
                span,
                &format!("{what} takes a function value, but this is not one: pass a function's name (or a variable holding one)"),
            )),
        }
    }

    /// Calling a function value held in a local (slice 1, B3.6): the local carries
    /// the target script's index, so the call is the direct call's own shape with
    /// the script operand read from the local. Arguments ride the declared fn
    /// type: plain values (number/bool/object/fn) travel as themselves; list, pos
    /// and text parameters take the multi-register machinery a named call has and
    /// are refused here until it is shared. The answer rides reg0 like any
    /// script's (`-> text` travels its own channel and is refused too).
    pub(super) fn emit_indirect_call(
        &mut self,
        name: &str,
        tyfn: &crate::ty::Ty,
        call: &Call,
    ) -> Result<(), Error> {
        let crate::ty::Ty::Fn { params, ret } = tyfn else {
            return Err(self.error(call.span, &format!("'{name}' does not hold a function value")));
        };
        if matches!(**ret, crate::ty::Ty::Text) {
            return Err(self.error(
                call.span,
                &format!("'{name}' returns a text: calling a function value that returns text is not built yet"),
            ));
        }
        // A `-> pos` (or tuple) answer does not ride reg0 like a number does: a
        // direct call reads the position registers (or the tuple registers)
        // instead, in machinery an indirect call does not share yet. Refuse
        // loudly rather than read reg0 and hand back the wrong channel.
        if matches!(**ret, crate::ty::Ty::Pos) {
            return Err(self.error(
                call.span,
                &format!("'{name}' returns a pos: calling a function value that returns a pos is not built yet; call the function by name"),
            ));
        }
        if matches!(**ret, crate::ty::Ty::Tuple(_)) {
            return Err(self.error(
                call.span,
                &format!("'{name}' returns a tuple: calling a function value that returns a tuple is not built yet; call the function by name"),
            ));
        }
        if self.allow_flow_call {
            return Err(self.error(
                call.span,
                &format!(
                    "`{name}(…)` inside a flow is not built yet: a function value's target is only known at runtime, \
                     so the flow machinery cannot stand behind the call; call the function by name here"
                ),
            ));
        }
        if call.args.len() != params.len() {
            return Err(self.error(
                call.span,
                &format!("'{name}' takes {} argument(s) (its fn type says so), got {}", params.len(), call.args.len()),
            ));
        }
        let native = self.local(name).expect("a local the caller checked");
        let mut call_args = vec![Arg::Local(native)];
        for (index, (arg, param)) in call.args.iter().zip(params.iter()).enumerate() {
            match param {
                crate::ty::Ty::Num(_) | crate::ty::Ty::Bool | crate::ty::Ty::Obj(_) | crate::ty::Ty::Asset(_) | crate::ty::Ty::Fn { .. } | crate::ty::Ty::Unknown => {
                    let value = self.expr(arg)?;
                    if matches!(&value, Arg::Text(_)) || matches!(&value, Arg::Name(n) if is_str_reg(n)) {
                        return Err(self.error(
                            arg.span(),
                            &format!(
                                "a text cannot be passed through '{name}' yet: it would arrive as a number and show another text; \
                                 work the text out where it is used instead"
                            ),
                        ));
                    }
                    call_args.push(value);
                }
                crate::ty::Ty::List(..) | crate::ty::Ty::Pos | crate::ty::Ty::Text | crate::ty::Ty::Tuple(_) | crate::ty::Ty::Class(_) | crate::ty::Ty::Unit => {
                    let _ = index;
                    return Err(self.error(
                        arg.span(),
                        &format!(
                            "argument {} of '{name}' is a list/pos/text/class here: passing one through a function value is not built yet (slice 1 covers number, bool, object and fn arguments)",
                            index + 1
                        ),
                    ));
                }
            }
        }
        let span = call.span;
        let saved = self.save_positions(span)?;
        self.emit("call_script", call_args, span)?;
        self.restore_positions(saved, span)
    }
}

/// `none` written as it is (B1.3).
pub(super) fn is_none_expr(value: &Expr) -> bool {
    matches!(value, Expr::Path(path) if path.parts.len() == 1 && path.parts[0].text == "none")
}

/// A value that is plainly a number, never true/false (B1.3): a number literal, a negated one, or arithmetic.
pub(super) fn is_number_expr(value: &Expr) -> bool {
    match value {
        Expr::Number { .. } => true,
        Expr::Unary { neg: true, expr, .. } => is_number_expr(expr),
        Expr::Binary { op, .. } => matches!(
            op,
            BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Rem
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr
        ),
        _ => false,
    }
}
