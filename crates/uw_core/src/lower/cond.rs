//! Conditions: `cond`, comparisons, `and`/`or`/`not`, a condition used as a value, and the `--debug` view of a `when`.

use super::*;

impl Ctx<'_> {
    /// A condition as a value: 1 when it holds, 0 when it does not.
    pub(super) fn cond_value(&mut self, e: &Expr) -> Result<Arg, Error> {
        let span = e.span();
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.cond(e)?;
        // true is the number 1, which UW holds as 1000 like every number (`is_lord(t) == 1` must hold)
        self.emit("assign", vec![flag.clone(), Arg::Int(1000)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        Ok(flag)
    }

    /// With `--debug`, writes in front of a `when` the operations that print each of its `and`/`or` parts in game:
    /// `[uw features/mill.uw:20] village/build_mill: player.gold >= 500 -> NO (400)`. `what` names the place.
    /// `throttle` (mission events, which can fire many times a second) prints at most every 2 seconds of mission
    /// time. A `when` that calls a function that may change things is left whole (it would run twice) and the
    /// build says so. Without `--debug` this writes nothing.
    pub(super) fn debug_when(&mut self, when: &Expr, what: &str, throttle: bool) -> Result<(), Error> {
        if !self.debug {
            return Ok(());
        }
        let span = when.span();
        let impure = self.impure_call(when, &mut Vec::new());
        if let Some(script) = impure {
            self.debug_notes.push(Error { code: "",
                file: self.file.clone(),
                line: span.line,
                message: format!(
                    "--debug: the `when` of {what} is not printed in game: it calls `{}`, which may change things, and \
                     printing would run it twice",
                    script.trim_start_matches("script_")
                ),
                span: Some((span.start, span.end)),
            });
            return Ok(());
        }
        let mut parts = Vec::new();
        chain_parts(when, &mut parts);
        let place = format!("[uw {}:{}] {what}", if self.path.is_empty() { &self.file } else { &self.path }, span.line);
        if throttle {
            // print at most every 2 s of mission time; a new mission starts its clock at 0 again (`< 0`)
            let last = Arg::Global(format!("$uw_dbg_{}", self.debug_globals));
            self.debug_globals += 1;
            let now = self.clock_now(Clock::Mission, span)?;
            let gap = self.temp();
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("store_sub", vec![gap.clone(), now.clone(), last.clone()], span)?;
            self.push(self.checked_op("lt", vec![gap.clone(), Arg::Int(0)], false, true, span)?);
            self.emit("ge", vec![gap, Arg::Int(2000)], span)?;
            self.emit("assign", vec![last, now], span)?;
        }
        for part in parts {
            let words = self.source.get(part.span().start..part.span().end).filter(|w| !w.trim().is_empty());
            let words = debug_words(words.unwrap_or("(condition)"));
            let flag = self.cond_value(part)?;
            // the left side's value of a number comparison: `player.gold >= 500 -> NO (400)`
            let value = match part {
                Expr::Binary { op: BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, left, .. }
                    if !matches!(**left, Expr::Number { .. } | Expr::Percent { .. } | Expr::Text { .. })
                        && self.expr_kind(left).is_none() =>
                {
                    let shown = vec![TextPart::Literal(" (".into()), TextPart::Expr((**left).clone()), TextPart::Literal(")".into())];
                    match self.text_value(&shown, span) {
                        Ok(Arg::Text(text)) => text.trim_start_matches('@').to_owned(),
                        _ => String::new(),
                    }
                }
                _ => String::new(),
            };
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("eq", vec![flag, Arg::Int(0)], span)?;
            self.emit("display_message", vec![Arg::Text(format!("@{place}: {words} -> NO{value}"))], span)?;
            self.emit("else_try", Vec::new(), span)?;
            self.emit("display_message", vec![Arg::Text(format!("@{place}: {words} -> yes{value}"))], span)?;
            self.emit("try_end", Vec::new(), span)?;
        }
        if throttle {
            self.emit("try_end", Vec::new(), span)?;
        }
        Ok(())
    }

    /// The first call inside `e` that may change things, for `--debug` (which runs a `when` once more): a project
    /// function that is not pure ([`block_is_pure`]) or any kit script. A constant or live name (`let` at the top)
    /// is followed into its value, since lowering writes that value at each use; `seen` stops a cycle.
    pub(super) fn impure_call(&self, e: &Expr, seen: &mut Vec<(String, String)>) -> Option<String> {
        let mut found = None;
        let mut names: Vec<(String, String)> = Vec::new();
        visit_exprs(e, &mut |inner| {
            match inner {
                Expr::Call(call) if found.is_none() => {
                    let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
                    if let Some(script) = self.kit_script(&parts) {
                        found = Some(script);
                    } else if let Some((script, _, _)) = self.user_fn(&parts) {
                        let key = match parts.as_slice() {
                            [name] => (self.feature.clone(), name.clone()),
                            [feature, name] => (feature.clone(), name.clone()),
                            _ => return,
                        };
                        if !self.pure_fns.contains(&key) {
                            found = Some(script);
                        }
                    }
                }
                Expr::Path(path) => {
                    let parts: Vec<&str> = path.parts.iter().map(|p| p.text.as_str()).collect();
                    let key = match parts.as_slice() {
                        [name] => (self.feature.clone(), (*name).to_owned()),
                        [feature, name] => ((*feature).to_owned(), (*name).to_owned()),
                        _ => return,
                    };
                    if self.consts.contains_key(&key) {
                        names.push(key);
                    }
                }
                _ => {}
            }
        });
        if found.is_some() {
            return found;
        }
        for key in names {
            if seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            if let Some(value) = self.consts.get(&key) {
                if let Some(script) = self.impure_call(value, seen) {
                    return Some(script);
                }
            }
        }
        None
    }

    /// Writes the conditions of an expression into the current block: they hold, or the block fails.
    pub(super) fn cond(&mut self, e: &Expr) -> Result<(), Error> {
        match e {
            Expr::Binary { op, left, right, span } => match op {
                BinOp::And => {
                    self.cond(left)?;
                    self.cond(right)
                }
                BinOp::Or => self.cond_or(left, right, *span),
                BinOp::Eq => self.compare("eq", left, right, *span),
                BinOp::Ne => self.compare("neq", left, right, *span),
                BinOp::Lt => self.compare("lt", left, right, *span),
                BinOp::Le => self.compare("le", left, right, *span),
                BinOp::Gt => self.compare("gt", left, right, *span),
                BinOp::Ge => self.compare("ge", left, right, *span),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::BitAnd | BinOp::BitOr
                | BinOp::BitXor | BinOp::Shl | BinOp::Shr => self.cond_of_value(e),
            },
            Expr::Unary { not: true, expr, span, .. } => self.cond_not(expr, *span),
            Expr::Call(call) => {
                let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
                if self.player_call(call)?.is_none() {
                    if let Some((_, _, has_ret)) = self.user_fn(&parts) {
                        if !has_ret {
                            return Err(self.error(
                                call.span,
                                &format!("'{}' returns no value: it cannot be a condition", parts.join(".")),
                            ));
                        }
                        if self.inline_key(&parts).is_some() {
                            // an inline function joins the condition itself, like Native's `cf_` lines
                            return self.inline_call(&parts, call, InlineUse::Cond).map(|_| ());
                        }
                        // a `-> bool` function as a condition: its `cf_` copy fails the block itself, as Native's
                        // `cf_` scripts do (B3.4). Not while the caller holds a position: a failing call would skip
                        // the restore after it, so the answer is read as a value instead.
                        if !self.holds_positions() {
                            if let Some((script, arity)) = self.cf_script(&parts) {
                                return self.emit_user_call(&parts, &script, arity, call);
                            }
                        }
                        // a UW function wins over a kit property of the same name, as in values and statements
                        return self.cond_of_value(e);
                    }
                }
                if self.cond_entry(call)? {
                    return Ok(());
                }
                self.cond_of_value(e)
            }
            Expr::Path(path) => {
                if let Some(aspect) = self.player_aspect(path, None, false)? {
                    return self.cond(&Expr::Path(aspect));
                }
                if self.cond_path(path)? {
                    return Ok(());
                }
                self.cond_of_value(e)
            }
            other => self.cond_of_value(other),
        }
    }

    /// A property with a condition and no value used as a condition (`player.agent.moving`): emits the
    /// condition directly. `false` when the path is a variable, a field, a constant or another property.
    pub(super) fn cond_path(&mut self, path: &Path) -> Result<bool, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if self.var_target(&parts).is_some() || self.field_target(&parts).is_some() {
            return Ok(false);
        }
        if parts.len() == 1 && self.consts.contains_key(&(self.feature.clone(), parts[0].clone())) {
            return Ok(false);
        }
        let Some(hit) = self.find_property_for(&parts, None, props::PropRole::Cond) else { return Ok(false) };
        let prop = self.data.properties[hit.prop].clone();
        if prop.cond.is_empty() || !prop.get.is_empty() {
            return Ok(false);
        }
        let subst = Subst { object: Some(path), value: None, args: Vec::new() };
        self.emit_steps(&prop.cond, &subst, path.span)?;
        Ok(true)
    }

    /// A value used as a condition: it holds when it is not zero.
    pub(super) fn cond_of_value(&mut self, e: &Expr) -> Result<(), Error> {
        let span = e.span();
        let value = self.expr(e)?;
        self.emit("neq", vec![value, Arg::Int(0)], span)
    }

    pub(super) fn compare(&mut self, name: &str, left: &Expr, right: &Expr, span: Span) -> Result<(), Error> {
        // An object (a kit thing such as `scene.town_6_center`, a typed object value) holds a raw engine ID:
        // compare both sides in engine units so ids are never scaled by 1000.
        if self.expr_kind(left).is_some() || self.expr_kind(right).is_some() {
            let left = self.engine_value(left)?;
            let right = self.engine_value(right)?;
            return self.emit(name, vec![left, right], span);
        }
        // A kit global or kit slot holds whole engine units (or a raw constant/id). Keep raw comparisons
        // against other engine values or exact whole-integer constants, and scale to thousandths against
        // fractional or runtime UW numbers so fractional precision is never truncated (`1 == 1.5` is false).
        if self.is_kit_global(left) || self.is_kit_global(right) {
            let left_s = self.scaled_value(left)?;
            let right_s = self.scaled_value(right)?;
            let (Scaled::Engine(la) | Scaled::Lang(la)) = &left_s;
            let (Scaled::Engine(ra) | Scaled::Lang(ra)) = &right_s;
            if is_text_arg(la) || is_text_arg(ra) {
                return Err(self.error(span, "cannot compare a text with a kit global or slot"));
            }
            let (l, r) = match (left_s, right_s) {
                (Scaled::Engine(l), Scaled::Engine(r)) => (l, r),
                (Scaled::Engine(l), Scaled::Lang(Arg::Int(m))) if m % 1000 == 0 => (l, Arg::Int(m / 1000)),
                (Scaled::Lang(Arg::Int(m)), Scaled::Engine(r)) if m % 1000 == 0 => (Arg::Int(m / 1000), r),
                (Scaled::Engine(l), Scaled::Lang(r)) => {
                    let scaled = self.temp();
                    self.emit("store_mul", vec![scaled.clone(), l, Arg::Int(1000)], span)?;
                    (scaled, r)
                }
                (Scaled::Lang(l), Scaled::Engine(r)) => {
                    let scaled = self.temp();
                    self.emit("store_mul", vec![scaled.clone(), r, Arg::Int(1000)], span)?;
                    (l, scaled)
                }
                (Scaled::Lang(l), Scaled::Lang(r)) => (l, r),
            };
            return self.emit(name, vec![l, r], span);
        }
        let left = self.expr(left)?;
        let right = self.expr(right)?;
        if is_text_arg(&left) || is_text_arg(&right) {
            // Warband 1.171 has one text test, `str_is_empty`: a text compares only with "".
            let empty = |arg: &Arg| matches!(arg, Arg::Text(t) if t == "@" || t.is_empty());
            let other = match (empty(&left), empty(&right)) {
                (_, true) => left,
                (true, false) => right,
                _ => {
                    return Err(self.error(
                        span,
                        "Warband cannot compare two texts (the kit has only `str_is_empty`); compare with \"\" or keep a number beside the text",
                    ))
                }
            };
            let neg = match name {
                "eq" => false,
                "neq" => true,
                _ => return Err(self.error(span, "a text only takes `==` and `!=` (with \"\")")),
            };
            let reg = self.text_reg(other, span)?;
            self.push(self.checked_op("str_is_empty", vec![reg], neg, false, span)?);
            return Ok(());
        }
        self.emit(name, vec![left, right], span)
    }

    /// `a or b`. One condition on the left joins the group of `b` (`this_or_next|`); a left side with
    /// several conditions needs the try-block form.
    pub(super) fn cond_or(&mut self, left: &Expr, right: &Expr, span: Span) -> Result<(), Error> {
        self.begin_block();
        let result = self.cond(left);
        let (mut left_ops, left_lines) = self.end_block_lines();
        result?;
        self.begin_block();
        let result = self.cond(right);
        let (right_ops, right_lines) = self.end_block_lines();
        result?;
        // `this_or_next|A` ORs A with the very next operation only: `this_or_next|A, B, C` is (A or B) and C. So the
        // two sides join only when the right side is a pure OR chain (conditions only, each but the last marked
        // `this_or_next`): anything else after A (a second condition of an `and`, a `store_*` that always holds)
        // would change the meaning. The left side may compute temporaries before its one condition.
        let right_pure = !right_ops.is_empty()
            && right_ops.iter().all(|op| self.can_fail(op))
            && right_ops[..right_ops.len() - 1].iter().all(|op| op.this_or_next);
        // the left side: temporaries then one condition, or itself a pure OR chain (`a or b` of `a or b or c`)
        let left_single = left_ops.last().is_some_and(|last| self.can_fail(last))
            && (left_ops[..left_ops.len() - 1].iter().all(|op| !self.can_fail(op))
                || left_ops[..left_ops.len() - 1].iter().all(|op| self.can_fail(op) && op.this_or_next));
        if right_pure && left_single {
            if let Some(last) = left_ops.last_mut() {
                last.this_or_next = true;
            }
            for (op, line) in left_ops.into_iter().zip(left_lines.iter().copied().chain(std::iter::repeat(0))).chain(right_ops.into_iter().zip(right_lines.iter().copied().chain(std::iter::repeat(0)))) {
                self.push_at(op, line);
            }
            return Ok(());
        }
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        for (op, line) in left_ops.into_iter().zip(left_lines.iter().copied().chain(std::iter::repeat(0))) {
            self.push_at(op, line);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("else_try", Vec::new(), span)?;
        for (op, line) in right_ops.into_iter().zip(right_lines.iter().copied().chain(std::iter::repeat(0))) {
            self.push_at(op, line);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("neq", vec![flag, Arg::Int(0)], span)
    }

    /// `not e`: one condition flips its `neg`; several are measured and the opposite is required.
    pub(super) fn cond_not(&mut self, inner: &Expr, span: Span) -> Result<(), Error> {
        self.begin_block();
        let result = self.cond(inner);
        let (mut ops, lines) = self.end_block_lines();
        result?;
        if let Some(mut last) = ops.pop() {
            // Native never writes `neg|call_script` (no line of the kit does): a failing script is negated with a
            // local flag around it, as below, not with `neg`, which the engine is not known to honour on a script call
            if self.can_fail(&last) && last.name != "call_script" && ops.iter().all(|op| !self.can_fail(op)) {
                last.neg = !last.neg;
                let last_line = lines.get(ops.len()).copied().unwrap_or(self.cur_line);
                for (op, line) in ops.into_iter().zip(lines.iter().copied().chain(std::iter::repeat(0))) {
                    self.push_at(op, line);
                }
                self.push_at(last, last_line);
                return Ok(());
            }
            ops.push(last);
        }
        let flag = self.temp();
        self.emit("assign", vec![flag.clone(), Arg::Int(0)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        for (op, line) in ops.into_iter().zip(lines.iter().copied().chain(std::iter::repeat(0))) {
            self.push_at(op, line);
        }
        self.emit("assign", vec![flag.clone(), Arg::Int(1)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("eq", vec![flag, Arg::Int(0)], span)
    }

    /// Emits the property's condition, if the call names one; `false` when it does not.
    pub(super) fn cond_entry(&mut self, call: &Call) -> Result<bool, Error> {
        if let Some(call) = self.player_call(call)? {
            return self.cond_entry(&call);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some(hit) = self.find_property_for(&parts, Some(call.args.len()), props::PropRole::Cond) else {
            return Ok(false);
        };
        if self.data.properties[hit.prop].cond.is_empty() {
            return Ok(false);
        }
        let (prop, args) = self.resolve_call_for(call, props::PropRole::Cond)?;
        let subst = Subst { object: Some(&call.callee), value: None, args };
        self.emit_steps(&prop.cond, &subst, call.span)?;
        Ok(true)
    }
}
