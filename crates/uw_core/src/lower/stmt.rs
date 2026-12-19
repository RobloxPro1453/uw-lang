//! Statements: blocks, assignments, loops, `while`, calls as statements.

use super::*;

impl Ctx<'_> {
    /// `title = "…"` / `title += "…"`: the value goes into the hidden troop's name.
    pub(super) fn assign_text(&mut self, troop: Arg, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let value = self.expr(value)?;
        let reg = match op {
            AssignOp::Set => self.text_reg(value, span)?,
            AssignOp::Add => {
                let Arg::Name(piece) = self.text_reg(value, span)? else { return Err(self.error(span, "text_reg gives a register")) };
                // the piece and the old words stay pinned so neither is handed out again for the joined text
                let pins = self.str_pins.len();
                self.str_pins.push(piece.clone());
                let old = self.str_reg(span);
                let old = old.and_then(|old| {
                    let Arg::Name(name) = &old else { return Err(self.error(span, "str_reg gives a register")) };
                    self.str_pins.push(name.clone());
                    Ok(old)
                });
                let joined = old.and_then(|old| {
                    self.troop_name_steps(troop.clone(), old.clone(), false, span)?;
                    // with no register left the joined text goes back into the piece's own: the engine reads both first
                    let joined = self.str_reg(span).unwrap_or_else(|_| Arg::Name(piece.clone()));
                    Ok((old, joined))
                });
                let drained: Vec<String> = self.str_pins.split_off(pins);
                let (old, joined) = joined?;
                let Arg::Name(old_name) = &old else { return Err(self.error(span, "str_reg gives a register")) };
                let text = format!("@{{{old_name}}}{{{piece}}}");
                self.emit("str_store_string", vec![joined.clone(), Arg::Text(text)], span)?;
                // Mint liveness (W8-2 pin hook): the piece and the old words
                // were read by the join just emitted, so their mints die here —
                // unless the join fell back to the piece's own register, which
                // then carries the joined text onward and is not dead yet.
                let joined_name = match &joined {
                    Arg::Name(name) => Some(name.clone()),
                    _ => None,
                };
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for name in &drained {
                    if joined_name.as_deref() == Some(name.as_str()) {
                        continue;
                    }
                    if seen.insert(name.as_str()) {
                        if let Some(mint) = self.uir_rec.latest_mint(RegKind::Text, name) {
                            self.uir_rec.record_mint_dead(mint);
                        }
                    }
                }
                joined
            }
            _ => return Err(self.error(span, "a text only takes `=` and `+=` (add text at its end)")),
        };
        self.troop_name_steps(troop, reg, true, span)
    }

    /// The kit's own `troop.name` getter (into `value`) or setter (from `value`) on a hidden troop: the
    /// storage of text variables.
    pub(super) fn troop_name_steps(&mut self, troop: Arg, value: Arg, set: bool, span: Span) -> Result<(), Error> {
        let steps = self
            .data
            .properties
            .iter()
            .filter(|prop| prop.path == "troop.name")
            .map(|prop| if set { prop.set.clone() } else { prop.get.clone() })
            .find(|steps| !steps.is_empty())
            .ok_or_else(|| self.error(span, "the kit has no `troop.name` to keep a text in"))?;
        for step in steps {
            let mut args = Vec::with_capacity(step.args.len());
            for arg in &step.args {
                args.push(match arg.as_str() {
                    "{object}" => troop.clone(),
                    "{dest}" | "{value}" => value.clone(),
                    other => self.literal(other, span)?,
                });
            }
            self.emit(&step.op, args, span)?;
        }
        Ok(())
    }

    /// Writes `value` into `place` with `op`, clamping where the place declares a range (CORE-v0 §4).
    pub fn place_set(&mut self, place: &Path, op: AssignOp, value: &Expr) -> Result<(), Error> {
        if let Some(aspect) = self.player_aspect(place, None, true)? {
            return self.place_set(&aspect, op, value);
        }
        let span = place.span;
        let parts: Vec<String> = place.parts.iter().map(|part| part.text.clone()).collect();
        if let [name] = parts.as_slice() {
            if self.local_kind(name).as_deref() == Some(TEXT_KIND) {
                return self.assign_text_local(name, op, value, span);
            }
            if self.local_kind(name).is_some_and(|kind| is_list_kind(&kind)) {
                return Err(self.error(
                    span,
                    &format!("'{name}' is a list: it cannot be assigned whole; write its elements (`{name}[i] = v`)"),
                ));
            }
        }
        if let Some(result) = self.tuple_place_set(&parts, op, value, span) {
            return result;
        }
        if let Some(result) = self.pos_place_set(&parts, op, value, span) {
            return result;
        }
        if parts.len() >= 2 {
            if let Some((class, index, object)) = self.class_field(&parts, span) {
                let field = &self.classes[&class].fields[index];
                if field.kind.is_none() && field.pos.is_none() && field.text.is_none() && field.list.is_none() {
                    self.scalar_value_check(&parts.join("."), false, value, &format!("'{}'", parts.join(".")))?;
                }
                return self.class_set(&class, index, &object, op, value, span);
            }
        }
        if let Some(troop) = self.text_target(&parts) {
            return self.assign_text(Arg::Name(troop), op, value, span);
        }
        if let Some(done) = self.text_field_set(place, &parts, op, value, span)? {
            return Ok(done);
        }
        if let Some(global) = self.kit_global(&parts, span)? {
            if op != AssignOp::Set {
                return Err(self.error(span, "a kit global only takes `=` (it holds the engine's whole value)"));
            }
            let value = self.engine_value(value)?;
            return self.emit("assign", vec![global, value], span);
        }
        if let Some(var) = self.var_target(&parts) {
            let holds_object = self.var_value_check(&parts, &var, op, value, span)?;
            return self.assign_var(var, op, value, span, holds_object);
        }
        if let Some((kind, slot, range)) = self.field_target(&parts) {
            let object = self.object_of(place)?;
            return self.assign_field(&kind, slot, range, object, op, value, &parts.join("."), span);
        }
        if let Some(hit) = self.find_property_for(&parts, None, props::PropRole::Set) {
            let prop = self.data.properties[hit.prop].clone();
            if prop.set.is_empty() {
                return Err(self.error(span, &format!("'{}' cannot be written", prop.path)));
            }
            if op != AssignOp::Set {
                return Err(self.error(span, &format!("'{}' only takes `=`", prop.path)));
            }
            let unit = prop.set_unit.clone().or_else(|| prop.unit.clone());
            if unit.as_deref() == Some("position") {
                let value = self.position_value(value, span)?;
                let subst = Subst { object: Some(place), value: Some(value), args: Vec::new() };
                return self.emit_steps(&prop.set, &subst, span);
            }
            // A value carries its own scale: the engine's own number (a colour, a record's id, a kit constant or
            // global, an object) goes in as it is; only a UW number (thousandths) takes the setter's unit.
            let value = match self.scaled_value(value)? {
                Scaled::Engine(arg) => arg,
                Scaled::Lang(arg) => self.unit_value(arg, unit.as_deref(), span)?,
            };
            let subst = Subst { object: Some(place), value: Some(value), args: Vec::new() };
            return self.emit_steps(&prop.set, &subst, span);
        }
        if let Some((kind, native)) = self.kit_slot_target(&parts) {
            if op != AssignOp::Set {
                return Err(self.error(span, "a kit slot only takes `=` (it holds the engine's whole value)"));
            }
            let object = self.object_of(place)?;
            let value = self.engine_value(value)?;
            return self.emit(&format!("{kind}_set_slot"), vec![object, Arg::Name(native), value], span);
        }
        Err(self.error(span, &format!("unknown place '{}'{}", parts.join("."), self.suggest(&parts))))
    }

    pub(super) fn stmts(&mut self, body: &Block) -> Result<(), Error> {
        self.stmts_depth += 1;
        let result = self.stmts_guarded(body);
        self.stmts_depth -= 1;
        result
    }

    /// The statements of one block. A statement with a `return` inside it (in an `if` or a `for`) can stop the
    /// function early: Native scripts cannot stop, so `return` sets `RET_FLAG` and every later statement of this
    /// block runs only while the flag is 0 (CORE-v0 §3 `return`; found in the flagship mod: `if gold < bet { …
    /// return }` went on to play the bet). A `return` that ends the outermost block needs none of this.
    pub(super) fn stmts_guarded(&mut self, body: &Block) -> Result<(), Error> {
        let mut guards = 0usize;
        let result = self.stmts_inner(body, &mut guards);
        for _ in 0..guards {
            self.emit("try_end", Vec::new(), Span::default())?;
        }
        result
    }

    pub(super) fn stmts_inner(&mut self, body: &Block, guards: &mut usize) -> Result<(), Error> {
        for (index, stmt) in body.iter().enumerate() {
            let early = stmt_returns_inside(stmt);
            // a `break`/`continue` inside an `if` here ends this turn of the loop around it
            let jumps = !self.loops.is_empty() && stmt_jumps_inside(stmt);
            if early && self.stmts_depth == 1 && *guards == 0 {
                // the flag starts at 0 in this run of the outermost block
                self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], stmt_span(stmt))?;
            }
            match stmt {
                Stmt::Let { name, value, span } if self.tuple_arity(value).is_some() => {
                    self.let_tuple_local(name, value, *span)?
                }
                Stmt::LetTuple { names, value, span } => self.let_tuple(names, value, *span)?,
                Stmt::LetList { name, ty, init, span } => {
                    self.declare_fn_list(name, ty, init.as_ref(), *span)?
                }
                // SAL-A06: a tuple written into a list of positions is a position literal, not a
                // tuple element — `fn_pos_list_set` takes it; every other list keeps the refusal
                Stmt::SetIndex { list, value, field, .. }
                    if field.is_empty() && self.is_tuple_value(value) && self.fn_pos_list_local(list).is_none() =>
                {
                    return Err(self.tuple_in_list(value))
                }
                Stmt::Let { name, value, span } if self.is_position_expr(value) => {
                    // `let p = player.agent.position` / `let p = (0.5, 0.5)`: the name is the position register the
                    // value was written into, so the kit's position words take it (`pos.move_y(p, -800)`).
                    let held = self.position_value(value, *span)?;
                    // `let q = p`: a copy of its own, so moving `q` never moves `p`
                    let Arg::Name(reg) = self.own_position(held, *span)? else {
                        return Err(self.error(*span, "a position is held in a position register"));
                    };
                    self.declare_local(&name.text, &reg, Some(POSITION_KIND.to_owned()));
                    // UIR (M0, recorder-only): a position def (`let p = …`).
                    self.uir_rec.def_pos(&name.text, &reg, span.line);
                }
                Stmt::Let { name, value, span } => {
                    let kind = self.expr_kind(value);
                    let value = self.expr(value)?;
                    if is_text_arg(&value) {
                        // `let t = "Hello {x}"`: a temporary text in a string register (B2.1)
                        self.let_text(&name.text, value, *span)?;
                    } else {
                        let local = self.new_native(&name.text, self.locals.len().saturating_sub(1));
                        self.emit("assign", vec![Arg::Local(local.clone()), value], *span)?;
                        self.declare_local(&name.text, &local, kind);
                    }
                }
                Stmt::Assign { place, op, value, .. } => self.place_set(place, *op, value)?,
                Stmt::SetIndex { list, index, field, op, value, span } if !field.is_empty() => {
                    // `rows[i].position = v`: read the element and apply the property setter inside the same
                    // bounds guard so an out-of-range index never writes to object ID 0.
                    let element = Expr::Index { list: list.clone(), index: Box::new(index.clone()), span: *span };
                    let Some(kind) = self.expr_kind(&element) else {
                        return Err(self.error(
                            *span,
                            &format!("the elements of '{}' are numbers; give the list a kind to use their properties (`list[N] of ui`)", dotted(list)),
                        ));
                    };
                    let Some((list_info, slot_kind, holder)) = self.list_target(list)? else {
                        return Err(self.error(*span, &format!("'{}' is not a list", dotted(list))));
                    };
                    let (slot, whole) = self.element_slot(&list_info, index, *span)?;
                    if let Some(whole) = &whole {
                        self.emit("try_begin", Vec::new(), *span)?;
                        self.emit("is_between", vec![whole.clone(), Arg::Int(0), list_info.len.clone()], *span)?;
                    }
                    let local = ":_uw_element".to_owned();
                    self.emit(&format!("{slot_kind}_get_slot"), vec![Arg::Local(local.clone()), holder, slot], *span)?;
                    self.locals.push(BTreeMap::new());
                    self.declare_local("_uw_element", &local, Some(kind));
                    let mut parts = vec![Ident { text: "_uw_element".to_owned(), span: *span }];
                    parts.extend(field.iter().cloned());
                    let result = self.place_set(&Path { parts, span: *span }, *op, value);
                    self.locals.pop();
                    result?;
                    if whole.is_some() {
                        self.emit("try_end", Vec::new(), *span)?;
                    }
                }
                Stmt::SetIndex { list, index, op, value, span, .. } => {
                    if self.text_index_set(list, index, *op, value, *span)?.is_none() {
                        self.index_set(list, index, *op, value, *span)?
                    }
                }
                Stmt::Call(call) => self.call_stmt(call)?,
                Stmt::If { cond, then, otherwise, span } => {
                    // UIR (M0, recorder-only): an `If` frame around the arms. On an
                    // error below the frame is left open (lowering aborts that item);
                    // the recorder never panics on the mismatch.
                    self.uir_rec.begin_if(span.line);
                    self.emit("try_begin", Vec::new(), *span)?;
                    self.cond(cond)?;
                    self.guarded_body(then, otherwise.is_some(), *span)?;
                    if let Some(otherwise) = otherwise {
                        self.uir_rec.begin_else();
                        self.emit("else_try", Vec::new(), *span)?;
                        self.block(otherwise)?;
                    }
                    self.emit("try_end", Vec::new(), *span)?;
                    self.uir_rec.end_if();
                }
                Stmt::For { var, iter, filter, body, span } => {
                    // its block opens after the loop head; over a list of texts the variable is a text,
                    // kept in a string register of its own (B2.1), not in a Native local; over a
                    // function-local list of positions (SAL-A06) it is a position register, likewise
                    let local = match self.text_iter_reg(iter, *span)? {
                        Some(reg) => reg,
                        None => match self.fn_pos_list_iter_reg(iter, *span)? {
                            Some(reg) => reg,
                            None => self.new_native(&var.text, self.locals.len()),
                        },
                    };
                    let jumps = block_jumps(body, false);
                    let names = jumps.then(|| self.loop_names());
                    if let (Some(names), true) = (&names, block_jumps(body, true)) {
                        // a `break` in a loop over the engine's objects is remembered here (see `LoopCtx::brk`)
                        self.emit("assign", vec![Arg::Local(names.brk.clone()), Arg::Int(0)], *span)?;
                    }
                    let end = names.as_ref().map(|n| n.end.clone());
                    let (kind, counter) = self.for_head(&local, iter, *span, end.as_deref())?;
                    self.locals.push(BTreeMap::new());
                    if kind.as_deref() == Some(TEXT_KIND) {
                        // re-read every turn by the head, so it counts as made inside the loop (B2.1)
                        self.bind_text_loop_var(&var.text, &local);
                    } else if kind.as_deref() == Some(POSITION_KIND) {
                        // SAL-A06: the variable over a list of positions is the position register
                        // the head copies into every turn (its making is the head, like a text's)
                        self.declare_local(&var.text, &local, kind);
                        self.uir_rec.def_pos(&var.text, &local, span.line);
                    } else {
                        self.declare_local(&var.text, &local, kind);
                    }
                    self.mark_loop_object(&var.text, iter, body);
                    let mut result = Ok(());
                    if let (Some(names), None, true) = (&names, &counter, block_jumps(body, true)) {
                        // after a `break` in an earlier turn, the remaining turns do nothing
                        result = self.emit("eq", vec![Arg::Local(names.brk.clone()), Arg::Int(0)], *span);
                    }
                    if result.is_ok() && block_returns(body) {
                        // after a `return` in an earlier turn, the remaining turns do nothing
                        result = self.emit("eq", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], *span);
                    }
                    if let (Ok(()), Some(condition)) = (&result, filter) {
                        result = self.cond(condition);
                    }
                    if result.is_ok() {
                        result = self.loop_body(names, counter, body, *span);
                    }
                    self.locals.pop();
                    self.emit("try_end", Vec::new(), *span)?;
                    result?;
                }
                Stmt::While { cond, max, body, span } => self.while_stmt(cond, max.as_ref(), body, *span)?,
                // `attempt { … } else attempt { … }` (SAL-B12): its own fn in `lower/attempt.rs`.
                Stmt::Attempt { arms, span } => self.attempt_stmt(arms, *span)?,
                // `require <cond>` (SAL-B12): the condition inline, as an `if` head writes it.
                Stmt::Require { cond, .. } => self.require_stmt(cond)?,
                Stmt::Break { span } | Stmt::Continue { span } => {
                    let word = if matches!(stmt, Stmt::Break { .. }) { "break" } else { "continue" };
                    if index + 1 != body.len() {
                        return Err(self.error(*span, &format!("`{word}` must end its block: nothing after it would run")));
                    }
                    let Some(lp) = self.loops.last() else {
                        return Err(self.error(
                            *span,
                            &format!("`{word}` is only allowed inside a `for` or `while` loop\nto leave a function early, use `return`"),
                        ));
                    };
                    let (skip, range, brk) = (lp.skip.clone(), lp.range.clone(), lp.brk.clone());
                    self.emit("assign", vec![Arg::Local(skip), Arg::Int(1)], *span)?;
                    if word == "break" {
                        match range {
                            Some((end, counter)) => {
                                self.emit("assign", vec![Arg::Local(end), Arg::Local(counter)], *span)?
                            }
                            None => self.emit("assign", vec![Arg::Local(brk), Arg::Int(1)], *span)?,
                        }
                    }
                }
                Stmt::After { delay, name, body, span } => self.after_stmt(delay, name.as_ref(), body, *span)?,
                Stmt::Start { call, span } => self.run_flow(call, *span)?,
                Stmt::Wait { span, .. } => {
                    // a flow's own-level `wait`s are cut out by [`Ctx::flow_body`]; any other one is here
                    return Err(self.error(
                        *span,
                        "`wait` belongs in a function's own steps: put it in a `fn` (the function becomes a flow) and \
                         `start` that function here",
                    ));
                }
                Stmt::Emit { call, .. } => self.emit_stmt(call)?,
                Stmt::Ms { ops, .. } => self.ms_block(ops)?,
                Stmt::Cancel { name, span } => {
                    let global = format!("$uw_{}_after_{}", self.here(), name.text);
                    self.emit("assign", vec![Arg::Global(global), Arg::Int(0)], *span)?;
                    self.cancels.push((self.feature.clone(), name.text.clone(), self.file.clone(), span.line));
                }
                Stmt::Return { value, span } => {
                    if index + 1 != body.len() {
                        return Err(self.error(
                            *span,
                            "`return` must end its block (a Native script cannot stop early)",
                        ));
                    }
                    // UIR (M0, recorder-only): recorded at the head of the arm (the
                    // sub-paths below `continue` past any single later point).
                    self.uir_rec.record_return(span.line);
                    if self.ret_tuple.is_some() {
                        self.return_tuple(value.as_ref(), *span)?;
                    } else if self.ret_pos {
                        self.return_pos(value.as_ref(), *span)?;
                    } else if let (true, Some(value)) = (self.ret_text, value) {
                        // `-> text`: the answer goes into the return string register
                        let value = self.expr(value)?;
                        let reg = self.text_param_reg(0);
                        self.store_text(&reg, value, *span)?;
                        if self.stmts_depth > 1 {
                            self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(1)], *span)?;
                        }
                        continue;
                    } else if let Some(value) = value {
                        // `-> bool`: whatever is returned is read as a condition (`return a.is_alive`,
                        // `return n > 10`), so the answer is always true (1) or false (0)
                        let bool_ret = self.ret_bool;
                        let value = if bool_ret && !matches!(value, Expr::Bool { .. }) {
                            self.cond_value(value)?
                        } else {
                            self.lang_value(value)?
                        };
                        if bool_ret {
                            // copied into reg0 when the function ends ([`Ctx::fn_item`])
                            self.emit("assign", vec![Arg::Local(BOOL_RET.to_owned()), value], *span)?;
                            if self.stmts_depth > 1 {
                                self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(1)], *span)?;
                            }
                            continue;
                        }
                        self.emit("assign", vec![Arg::Reg(0), value], *span)?;
                    }
                    if self.stmts_depth > 1 {
                        self.emit("assign", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(1)], *span)?;
                    }
                }
            }
            if (early || jumps) && index + 1 < body.len() {
                // what follows runs only if that statement did not return, break or continue
                self.emit("try_begin", Vec::new(), stmt_span(stmt))?;
                if early {
                    self.emit("eq", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], stmt_span(stmt))?;
                }
                if jumps {
                    let skip = self.loops.last().map(|l| l.skip.clone()).unwrap_or_default();
                    self.emit("eq", vec![Arg::Local(skip), Arg::Int(0)], stmt_span(stmt))?;
                }
                *guards += 1;
            }
        }
        Ok(())
    }

    pub(super) fn block(&mut self, body: &Block) -> Result<(), Error> {
        self.locals.push(BTreeMap::new());
        // UIR (M0, recorder-only): nested block open/close, closed even on error so
        // the recorder stack stays balanced while the error propagates unchanged.
        self.uir_rec.begin_block();
        let result = self.stmts(body);
        self.uir_rec.end_block();
        self.locals.pop();
        result
    }

    /// Fresh locals for one loop's `break`/`continue`.
    pub(super) fn loop_names(&mut self) -> LoopNames {
        let n = self.loop_count;
        self.loop_count += 1;
        LoopNames {
            skip: format!(":_uw_loop{n}_skip"),
            brk: format!(":_uw_loop{n}_brk"),
            end: format!(":_uw_loop{n}_end"),
            counter: format!(":_uw_loop{n}_n"),
        }
    }

    /// The statements of one turn of a loop. With `break`/`continue` inside (`names`), the turn starts with its
    /// stop flag at 0 and the loop is on `self.loops` while its body is lowered. `counter` is the counter of a
    /// `try_for_range` loop whose bound sits in `names.end`.
    pub(super) fn loop_body(&mut self, names: Option<LoopNames>, counter: Option<String>, body: &Block, span: Span) -> Result<(), Error> {
        let (serial, reads, calls) = (self.text_serial, self.text_reads.len(), self.text_clobbers);
        // UIR (M0, recorder-only): one `Loop` frame per loop-body lowering (both
        // `for` and `while` come through here), closed before the error propagates.
        let Some(names) = names else {
            self.uir_rec.begin_loop(span.line);
            let result = self.stmts(body);
            self.uir_rec.end_loop();
            result?;
            return self.text_loop_check(serial, reads, calls);
        };
        self.emit("assign", vec![Arg::Local(names.skip.clone()), Arg::Int(0)], span)?;
        let range = counter.map(|counter| (names.end.clone(), counter));
        self.loops.push(LoopCtx { skip: names.skip, range, brk: names.brk });
        self.uir_rec.begin_loop(span.line);
        let result = self.stmts(body);
        self.uir_rec.end_loop();
        self.loops.pop();
        result?;
        self.text_loop_check(serial, reads, calls)
    }

    /// `while <cond> (max <count>)? { … }`: Native's own unbounded-loop idiom (module_scripts.py: `assign` a bound,
    /// `try_for_range` up to it, set the bound to 0 to stop). Every turn first checks the condition; when it fails
    /// the bound drops to 0 and the turn does nothing, so the loop ends. Without `max` the loop stops after
    /// [`WHILE_DEFAULT_MAX`] turns.
    pub(super) fn while_stmt(&mut self, cond: &Expr, max: Option<&Expr>, body: &Block, span: Span) -> Result<(), Error> {
        let cap = match max {
            Some(max) => {
                let cap = self.engine_value(max)?;
                if matches!(cap, Arg::Int(n) if n < 1) {
                    return Err(self.error(max.span(), "`max` is the most turns the loop may run: at least 1"));
                }
                cap
            }
            None => Arg::Int(WHILE_DEFAULT_MAX),
        };
        let names = self.loop_names();
        let (end, counter) = (names.end.clone(), names.counter.clone());
        self.emit("assign", vec![Arg::Local(end.clone()), cap], span)?;
        self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), Arg::Local(end.clone())], span)?;
        let mut result = Ok(());
        let mut text_snap = None;
        if block_returns(body) {
            // after a `return` in an earlier turn, the remaining turns do nothing
            result = self.emit("eq", vec![Arg::Local(RET_FLAG.to_owned()), Arg::Int(0)], span);
        }
        if result.is_ok() {
            text_snap = Some((self.text_serial, self.text_reads.len(), self.text_clobbers));
            result = self.while_check(cond, &end, span);
        }
        if result.is_ok() {
            let names = block_jumps(body, false).then_some(names);
            self.locals.push(BTreeMap::new());
            result = self.loop_body(names, Some(counter), body, span);
            self.locals.pop();
        }
        self.emit("try_end", Vec::new(), span)?;
        if let (Ok(()), Some((serial, reads, calls))) = (&result, text_snap) {
            // the condition runs again after the body: a call in the body reaches the texts it reads
            return self.text_loop_check(serial, reads, calls);
        }
        result
    }

    /// The condition of a `while` at the start of a turn: when it fails, the loop's bound drops to 0 (no turn
    /// follows) and this turn stops here.
    pub(super) fn while_check(&mut self, cond: &Expr, end: &str, span: Span) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        self.cond(cond)?;
        self.emit("else_try", Vec::new(), span)?;
        self.emit("assign", vec![Arg::Local(end.to_owned()), Arg::Int(0)], span)?;
        self.emit("try_end", Vec::new(), span)?;
        self.emit("gt", vec![Arg::Local(end.to_owned()), Arg::Int(0)], span)
    }

    /// A statement call: a user function, a condition property gating the block, or an action/getter.
    /// `script.give_center_to_faction(…)`: one of the kit's own scripts (the atlas' `scripts` table), when the path
    /// names one and no project function has that name.
    pub(super) fn kit_script(&self, parts: &[String]) -> Option<String> {
        let [head, name] = parts else { return None };
        if head != "script" || self.local("script").is_some() {
            return None;
        }
        let reference = format!("script_{name}");
        matches!(self.atlas.resolve_ref(&reference), Some((table, _)) if table == "scripts").then_some(reference)
    }

    /// `call_script` of a kit script: every argument as the engine holds it (an id, or a UW number in whole units).
    pub(super) fn emit_kit_script(&mut self, script: &str, call: &Call) -> Result<(), Error> {
        self.no_names(call)?;
        let span = call.span;
        let mut call_args = vec![Arg::Name(script.to_owned())];
        for arg in &call.args {
            call_args.push(self.engine_value(arg)?);
        }
        self.emit("call_script", call_args, span)
    }

    pub(super) fn call_stmt(&mut self, call: &Call) -> Result<(), Error> {
        if let Some(call) = self.player_call(call)? {
            return self.call_stmt(&call);
        }
        // `c.free()`: the class row is free again
        if let Some((last, object)) = call.callee.parts.split_last() {
            if last.text == "free" && !object.is_empty() && call.args.is_empty() {
                let object = Path { parts: object.to_vec(), span: call.span };
                if let Some(class) = self.class_of(&Expr::Path(object.clone())) {
                    return self.class_free(&class, &object, call.span);
                }
            }
        }
        if let [name] = call.callee.parts.as_slice() {
            if self.classes.contains_key(&name.text) && self.user_fn(std::slice::from_ref(&name.text)).is_none() {
                return self.class_new(&name.text.clone(), call).map(|_| ());
            }
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(error) = self.flow_none_use(&parts, call.span) {
            return Err(error);
        }
        // `f.cancel_all()` (a flow) and `h.cancel()` (a flow handle)
        if let Some((last, object)) = parts.split_last() {
            if last == "cancel_all" && call.args.is_empty() {
                if let Some((feature, name, _)) = self.flow_of(object) {
                    return self.flow_cancel_all(&feature, &name, call.span);
                }
            }
            if last == "cancel" && call.args.is_empty() && !object.is_empty() {
                let handle = Expr::Path(Path { parts: call.callee.parts[..object.len()].to_vec(), span: call.span });
                if self.expr_kind(&handle).as_deref() == Some("flow") {
                    let handle = self.expr(&handle)?;
                    return self.flow_handle(handle, true, call.span).map(|_| ());
                }
            }
        }
        // An fn-typed local shadows a top-level function of the same name (see
        // the value route in `expr.rs`): the supplied function value is called.
        if parts.len() == 1 {
            if let Some(tyfn) = self.fn_type_of_local(&parts[0]) {
                return self.emit_indirect_call(&parts[0], &tyfn, call);
            }
        }
        if self.inline_key(&parts).is_some() {
            return self.inline_call(&parts, call, InlineUse::Stmt).map(|_| ());
        }
        if let Some((script, arity, _)) = self.user_fn(&parts) {
            return self.emit_user_call(&parts, &script, arity, call);
        }
        if self.event_key(&parts).is_some() {
            let shown = parts.join(".");
            return Err(self.error(call.span, &format!("`{shown}` is an event, not a function: write `emit {shown}(…)`")));
        }
        if let Some(script) = self.kit_script(&parts) {
            return self.emit_kit_script(&script, call);
        }
        // Slice 1 (fn-value): an fn-typed local is called above, before any
        // named function of the same name (it shadows it); a plain local still
        // cannot be called.
        if parts.len() == 1 {
            if self.local(&parts[0]).is_some() {
                return Err(self.error(
                    call.span,
                    &format!(
                        "`{}` is not a function value: declare it with an fn type (`f: fn(number) -> number`) to call through it",
                        parts[0]
                    ),
                ));
            }
        }
        if self.cond_entry(call)? {
            return Ok(());
        }
        let (prop, args) = self.resolve_call_for(call, props::PropRole::Run)?;
        if !prop.run.is_empty() {
            let subst = Subst { object: Some(&call.callee), value: None, args };
            return self.emit_steps(&prop.run, &subst, call.span);
        }
        if prop.get.is_empty() {
            return Err(self.error(call.span, &format!("'{}' has no operations to run", prop.path)));
        }
        let dest = self.temp();
        let subst = Subst { object: Some(&call.callee), value: Some(dest), args };
        self.emit_steps(&prop.get, &subst, call.span)
    }

    /// B1.3: a bool variable takes only `=` and no number; `none` goes only into a variable that holds an object.
    /// Returns whether the target holds an object (its value is the engine's own number).
    fn var_value_check(&self, parts: &[String], var: &Var, op: AssignOp, value: &Expr, span: Span) -> Result<bool, Error> {
        let shown = parts.join(".");
        let (native, holds_object) = match var {
            Var::Local(local) => (local.clone(), parts.len() == 1 && self.local_kind(&parts[0]).is_some()),
            Var::Global { name, .. } => {
                let key = match parts {
                    [name] => (self.feature.clone(), name.clone()),
                    [feature, name] => self.qualify(feature, name),
                    _ => (String::new(), String::new()),
                };
                (name.clone(), self.global_kinds.contains_key(&key))
            }
        };
        let is_bool = self.bool_vars.contains(&native);
        if is_bool && op != AssignOp::Set {
            return Err(self.error(span, &format!("'{shown}' is a bool: it only takes `=` (`{shown} = not {shown}` turns it over)")));
        }
        // A local holding a function value keeps that shape: only `=` of another
        // function value with the same signature may replace it. Without this a
        // plain number could be stored and later called as if it were the
        // target script's index.
        if let Var::Local(_) = var {
            if parts.len() == 1 {
                if let Some(want_ty) = self.fn_type_of_local(&parts[0]) {
                    if op != AssignOp::Set {
                        return Err(self.error(span, &format!("'{shown}' holds a function value: it only takes `=`")));
                    }
                    self.fn_value_check(&want_ty, value, span, &format!("'{shown}'"))?;
                }
            }
        }
        // a local of unknown kind may hold an object: only a bool or a feature number is checked for `none`
        let known_scalar = is_bool || matches!(var, Var::Global { .. }) && !holds_object;
        if known_scalar {
            self.scalar_value_check(&shown, is_bool, value, &format!("'{shown}'"))?;
        }
        Ok(holds_object)
    }

    pub(super) fn assign_var(
        &mut self,
        var: Var,
        op: AssignOp,
        value: &Expr,
        span: Span,
        holds_object: bool,
    ) -> Result<(), Error> {
        let (target, range) = match var {
            Var::Local(name) => (Arg::Local(name), None),
            Var::Global { name, range } => (Arg::Global(name), range),
        };
        // A variable that holds an object stores the engine's own number: a kit
        // global or slot read (`caravan_origin = global.current_town`, a party id)
        // must not be scaled into thousandths on the way in, or every later use
        // passes 24000 where the engine expects party 24. Number targets keep the
        // scaling (a kit global's whole value becomes a UW number).
        let value = if holds_object { self.expr(value)? } else { self.lang_value(value)? };
        self.emit_compound(&target, op, value, span)?;
        self.clamp(&target, range, span)
    }

    /// `agent.stamina = v`: read, combine, clamp, write the slot.
    pub(super) fn assign_field(
        &mut self,
        kind: &str,
        slot: i64,
        range: Option<(i64, i64)>,
        object: Arg,
        op: AssignOp,
        value: &Expr,
        shown: &str,
        span: Span,
    ) -> Result<(), Error> {
        let set_op = format!("{kind}_set_slot");
        let target = match op {
            AssignOp::Set => {
                let target = self.temp();
                let value = self.expr(value)?;
                self.emit("assign", vec![target.clone(), value], span)?;
                target
            }
            _ => {
                // silent on `none`: the write below says it once
                let target = self.temp();
                let guarded = self.open_object_guard(&object, Some(&target), span)?;
                self.emit(&format!("{kind}_get_slot"), vec![target.clone(), object.clone(), Arg::Int(slot)], span)?;
                if guarded {
                    self.emit("try_end", Vec::new(), span)?;
                }
                let value = self.expr(value)?;
                self.emit_compound(&target, op, value, span)?;
                target
            }
        };
        self.clamp(&target, range, span)?;
        let guarded = self.open_object_guard(&object, None, span)?;
        self.emit(&set_op, vec![object, Arg::Int(slot), target], span)?;
        self.close_object_guard(guarded, shown, "not written", span)
    }

    /// Reads a field of an engine object; 0 when the object is `none` (B1.3).
    pub(super) fn field_get(&mut self, kind: &str, slot: i64, object: Arg, shown: &str, span: Span) -> Result<Arg, Error> {
        let dest = self.temp();
        let guarded = self.open_object_guard(&object, Some(&dest), span)?;
        self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), object, Arg::Int(slot)], span)?;
        self.close_object_guard(guarded, shown, "read as 0", span)?;
        Ok(dest)
    }

    /// Opens `try_begin, (ge, object, 0)` in front of a slot access unless the object is certain (a kit record, the
    /// variable of a `for` over objects): the engine's slot operations on -1 are a script error. `dest` gets 0 first.
    pub(super) fn open_object_guard(&mut self, object: &Arg, dest: Option<&Arg>, span: Span) -> Result<bool, Error> {
        let certain = match object {
            Arg::Local(native) => self.locals.iter().flat_map(|scope| scope.values()).any(|l| &l.name == native && l.certain),
            Arg::Global(_) | Arg::Reg(_) => false,
            Arg::Int(_) | Arg::Name(_) | Arg::Text(_) | Arg::ScriptIndex(_) => true,
        };
        if certain {
            return Ok(false);
        }
        if let Some(dest) = dest {
            self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
        }
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("ge", vec![object.clone(), Arg::Int(0)], span)?;
        Ok(true)
    }

    /// Closes [`Ctx::open_object_guard`]; with `uw build --debug` the access through `none` says so in game.
    pub(super) fn close_object_guard(&mut self, guarded: bool, shown: &str, what: &str, span: Span) -> Result<(), Error> {
        if !guarded {
            return Ok(());
        }
        if self.debug {
            let place = if self.path.is_empty() { self.file.clone() } else { self.path.clone() };
            self.emit("else_try", Vec::new(), span)?;
            let text = format!("@[uw {place}:{}] {shown} on none: {what}", span.line);
            self.emit("display_message", vec![Arg::Text(text)], span)?;
        }
        self.emit("try_end", Vec::new(), span)
    }

    /// Combines `value` into `target` while preserving UW's fixed-point thousandths scale.
    pub(super) fn emit_compound(&mut self, target: &Arg, op: AssignOp, value: Arg, span: Span) -> Result<(), Error> {
        if is_text_arg(&value) {
            return Err(self.error(span, "a text is not a number: it can be shown (`\"{…}\"`), not stored or counted"));
        }
        match op {
            AssignOp::Set => self.emit("assign", vec![target.clone(), value], span),
            AssignOp::Add => self.emit("val_add", vec![target.clone(), value], span),
            AssignOp::Sub => self.emit("val_sub", vec![target.clone(), value], span),
            AssignOp::Mul => {
                self.emit("val_mul", vec![target.clone(), value], span)?;
                self.emit("val_div", vec![target.clone(), Arg::Int(1000)], span)
            }
            AssignOp::Div => {
                if matches!(value, Arg::Int(0)) {
                    return Err(self.error(span, "division by zero"));
                }
                self.emit("val_mul", vec![target.clone(), Arg::Int(1000)], span)?;
                self.emit("val_div", vec![target.clone(), value], span)
            }
            AssignOp::Rem => {
                if matches!(value, Arg::Int(0)) {
                    return Err(self.error(span, "division by zero"));
                }
                self.emit("val_mod", vec![target.clone(), value], span)
            }
        }
    }

    /// Emits `val_clamp` when the place declares a range. `in lo..hi` includes `hi`, while the operation's
    /// upper bound is exclusive (header_operations), so the bound goes in as `hi + 1`.
    pub(super) fn clamp(&mut self, target: &Arg, range: Option<(i64, i64)>, span: Span) -> Result<(), Error> {
        match range {
            Some((lo, hi)) => self.emit(
                "val_clamp",
                vec![target.clone(), Arg::Int(lo), Arg::Int(hi.saturating_add(1))],
                span,
            ),
            None => Ok(()),
        }
    }

    /// Opens the loop of a `for` and returns the kind of object its variable holds (`None` for a number).
    /// - `lo..hi` (or `(lo, hi)`): whole numbers from lo up to hi, hi excluded; the variable is a UW number.
    /// - a kind of engine object (`agent`, `party`, `player`, `prop_instance`): the kit's `try_for_<kind>s`,
    ///   with that operation's optional parameters written as call arguments (`prop_instance(scene_prop.x)`).
    /// - a kind of kit thing (`troop`, `item`, `faction`, …): every entry of its table, by id.
    /// The head of a `for`: the loop operation and the loop variable. Gives the kind of the variable and, when
    /// `end` is given and the loop is a `try_for_range`, its counter: the upper bound then sits in the local `end`,
    /// so a `break` can lower it (`LoopCtx::range`). Loops over the engine's objects give no counter.
    pub(super) fn for_head(
        &mut self,
        local: &str,
        iter: &Expr,
        span: Span,
        end: Option<&str>,
    ) -> Result<(Option<String>, Option<String>), Error> {
        let range_counter = |counter: &str| end.map(|_| counter.to_owned());
        if let Expr::Tuple { items, .. } = iter {
            if items.len() == 2 {
                let lo = self.expr(&items[0])?;
                let lo = self.to_engine(lo, span)?;
                let hi = self.expr(&items[1])?;
                let hi = self.to_engine(hi, span)?;
                let hi = self.loop_bound(hi, end, span)?;
                // (try_for_range,<destination>,<lower bound>,<upper bound>), upper exclusive. The engine counts in
                // whole numbers; the variable is a UW number (thousandths) like every other. The counter is a
                // compiler temp (`:_uwforN`), so a mod local named `<variable>_n` can never share its Native local.
                let Arg::Local(counter) = self.temp_for() else { return Err(self.error(span, "temp_for gives a local")) };
                self.emit("try_for_range", vec![Arg::Local(counter.clone()), lo, hi], span)?;
                self.emit("store_mul", vec![Arg::Local(local.to_owned()), Arg::Local(counter.clone()), Arg::Int(1000)], span)?;
                return Ok((None, range_counter(&counter)));
            }
        }
        // `for s in log`: every text of a list of texts, re-read into `s`'s register each turn.
        if let Expr::Path(path) = iter {
            if let Some(head) = self.text_for_head(local, path, span, end)? {
                return Ok(head);
            }
        }
        // SAL-A06: `for p in squares`: every position of a function-local list of positions,
        // built into `p`'s position register each turn from its stride-4 block.
        if let Expr::Path(path) = iter {
            if let Some(head) = self.fn_pos_list_for_head(local, path, span, end)? {
                return Ok(head);
            }
        }
        // `for x in cells`: every element of a list, in order.
        if let Expr::Path(path) = iter {
            if let Some((list, kind, holder)) = self.list_target(path)? {
                // a compiler temp, like the range branch: the mod's `x_n` is never the loop's counter
                let Arg::Local(counter) = self.temp_for() else { return Err(self.error(span, "temp_for gives a local")) };
                let hi = self.loop_bound(list.len.clone(), end, span)?;
                self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), hi], span)?;
                let slot = self.temp();
                self.emit("store_add", vec![slot.clone(), Arg::Local(counter.clone()), list.base.clone()], span)?;
                self.emit(&format!("{kind}_get_slot"), vec![Arg::Local(local.to_owned()), holder, slot], span)?;
                let probe = Expr::Index { list: path.clone(), index: Box::new(Expr::Number { milli: 0, span }), span };
                return Ok((self.expr_kind(&probe), range_counter(&counter)));
            }
        }
        let (kind, args) = match iter {
            Expr::Path(path) if path.parts.len() == 1 => (&path.parts[0], &[][..]),
            Expr::Call(call) if call.callee.parts.len() == 1 => (&call.callee.parts[0], call.args.as_slice()),
            other => return Err(self.error(other.span(), FOR_HELP)),
        };
        if self.local(&kind.text).is_some() || self.var_target(std::slice::from_ref(&kind.text)).is_some() {
            return Err(self.error(kind.span, FOR_HELP));
        }
        if self.classes.contains_key(&kind.text) {
            if !args.is_empty() {
                return Err(self.error(span, &format!("`for … in {}` takes no arguments", kind.text)));
            }
            let class = kind.text.clone();
            let counter = self.class_for_head(&class, local, span, end)?;
            return Ok((Some(class), counter));
        }
        if let Some(op) = self.loop_op_of_kind(&kind.text) {
            let mut op_args = vec![Arg::Local(local.to_owned())];
            for arg in args {
                let value = match arg {
                    Expr::Path(path) => self.value_path_in(path, true)?,
                    other => self.engine_value(other)?,
                };
                op_args.push(value);
            }
            self.emit(&op, op_args, span)?;
            return Ok((Some(kind.text.clone()), None));
        }
        if let Some(table) = self.table_of_kind(&kind.text) {
            if !args.is_empty() {
                return Err(self.error(span, &format!("`for … in {}` takes no arguments", kind.text)));
            }
            let count = table.entries.len() as i64;
            let hi = self.loop_bound(Arg::Int(count), end, span)?;
            self.emit("try_for_range", vec![Arg::Local(local.to_owned()), Arg::Int(0), hi], span)?;
            return Ok((Some(kind.text.clone()), range_counter(local)));
        }
        Err(self.error(kind.span, &format!("'{}' is not a kind of object. {FOR_HELP}", kind.text)))
    }

    /// SAL-A12: the engine/table walk a `for` iter names, for a flow loop that waits inside it
    /// (`for a in agent { … wait … }`): the kind word as written, the kit loop operation over it
    /// and its written arguments. A kind with a `try_for_*` operation (`agent`, `party`,
    /// `player`, `prop_instance`, and the vocabulary's cut-back words) keeps its arguments
    /// (`agent(pos, 5000)`); a kit table kind (`troop`, `item`, …) has no `try_for_*`, so it
    /// walks by its atlas count like [`Ctx::for_head`] does. `None` for ranges, lists, class
    /// rows and anything else — the caller keeps its own errors for those. Shadowing is *not*
    /// decided here: the planner's scopes (and, again at emission, the step branch's locals)
    /// say whether the word is a name of the mod's own.
    pub(super) fn engine_iter(&self, iter: &Expr, span: Span) -> Option<(String, String, Vec<Expr>)> {
        let (kind, args) = match iter {
            Expr::Path(path) if path.parts.len() == 1 => (&path.parts[0], Vec::new()),
            Expr::Call(call) if call.callee.parts.len() == 1 => (&call.callee.parts[0], call.args.clone()),
            _ => return None,
        };
        if self.classes.contains_key(&kind.text) {
            return None; // a class's rows are filtered by their alive flag, not walked raw
        }
        if let Some(op) = self.loop_op_of_kind(&kind.text) {
            return Some((kind.text.clone(), op, args));
        }
        if args.is_empty() {
            if let Some(table) = self.table_of_kind(&kind.text) {
                let count = table.entries.len() as i64;
                return Some((
                    kind.text.clone(),
                    "try_for_range".to_owned(),
                    vec![
                        Expr::Number { milli: 0, span },
                        Expr::Number { milli: count * 1000, span },
                    ],
                ));
            }
        }
        None
    }

    /// A `try_for_range` upper bound: written into the local `end` first when there is one (a `break` lowers it).
    pub(super) fn loop_bound(&mut self, hi: Arg, end: Option<&str>, span: Span) -> Result<Arg, Error> {
        let Some(end) = end else { return Ok(hi) };
        self.emit("assign", vec![Arg::Local(end.to_owned()), hi], span)?;
        Ok(Arg::Local(end.to_owned()))
    }

    /// The object in front of a place: the path without its last part (`player.agent` of `player.agent.speed`).
    pub(super) fn object_of(&mut self, path: &Path) -> Result<Arg, Error> {
        if path.parts.len() < 2 {
            return Err(self.error(
                path.span,
                &format!("'{}' needs an object in front of it", dotted(path)),
            ));
        }
        let mut parts = path.parts.clone();
        parts.pop();
        self.value_path_in(&Path { parts, span: path.span }, true)
    }
}
