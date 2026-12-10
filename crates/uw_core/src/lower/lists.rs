//! Lists: declaring them, their targets, element slots, indexing and list arguments.

use super::*;

impl Ctx<'_> {
    /// `var cells: list[64]` (a feature's list) or `var troop.notes: list[8]` (a list on every object of a kind).
    pub(super) fn declare_list(&mut self, decl: &VarDecl, ty: &crate::ast::TypeExpr) -> Result<(), Error> {
        if ty.name.text == "pos" && ty.size.is_none() && ty.of.is_none() {
            return self.declare_pos_var(decl);
        }
        if ty.name.text == "flow" && ty.size.is_none() && ty.of.is_none() && decl.kind.is_none() {
            // `var h: flow`: a flow's handle, `none` until a `start` is kept in it (DIL_V1 §11)
            if decl.init.is_some() || decl.range.is_some() {
                return Err(self.error(decl.span, "a flow variable starts as `none`; set it with `h = start f()`"));
            }
            let key = (self.feature.clone(), decl.name.text.clone());
            self.globals.insert(key.clone(), None);
            self.global_kinds.insert(key, "flow".to_owned());
            let global = self.global_for(&self.feature, &decl.name.text);
            let flow_none = self.checked_op("assign", vec![Arg::Global(global), Arg::Int(-1)], false, false, decl.span)?;
            self.start.push(flow_none);
            return Ok(());
        }
        if ty.name.text != "list" && ty.size.is_none() && decl.kind.is_none() && self.is_kind(&ty.name.text) {
            // `var b: ui`: a feature variable that holds an object (the engine's id, as it is).
            if decl.init.is_some() || decl.range.is_some() {
                return Err(self.error(decl.span, "an object variable starts empty; set it in code (`b = ui.button(\"7\")`)"));
            }
            let key = (self.feature.clone(), decl.name.text.clone());
            self.globals.insert(key.clone(), None);
            self.global_kinds.insert(key, ty.name.text.clone());
            return Ok(());
        }
        if ty.name.text != "list" {
            return Err(self.error(ty.span, &format!("'{}' is not a type a variable can have yet; `list[N]` is", ty.name.text)));
        }
        let Some(size) = &ty.size else {
            return Err(self.error(ty.span, "a list needs its number of elements: `list[10]`"));
        };
        let milli = self.const_value(size)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(ty.span, "a list has a whole number of elements, 1 to 4096"));
        }
        let len = milli / 1000;
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a list starts with every element 0; set elements with `name[i] = v`"));
        }
        match &decl.kind {
            Some(kind) => {
                if !self.is_kind(&kind.text) {
                    return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
                }
                let key = (kind.text.clone(), decl.name.text.clone());
                if self.field_lists.contains_key(&key) || self.fields.contains_key(&key) {
                    return Err(self.error(decl.span, &format!("'{}.{}' is declared twice", kind.text, decl.name.text)));
                }
                let base = self.list_block(&kind.text, &decl.name.text, len, decl.span, true)?;
                if let Some(of) = &ty.of {
                    if !self.is_kind(&of.text) {
                        return Err(self.error(of.span, &format!("'{}' is not a kind of object", of.text)));
                    }
                    self.field_list_kinds.insert(key.clone(), of.text.clone());
                }
                self.field_lists.insert(key, List { base, len });
            }
            None => {
                self.list_holder(decl.span)?;
                self.lock_appended_result("troops", LIST_STORE)
                    .map_err(|m| self.error(decl.span, &m))?;
                let key = (self.feature.clone(), decl.name.text.clone());
                if self.global_lists.contains_key(&key) || self.globals.contains_key(&key) {
                    return Err(self.error(decl.span, &format!("'{}' is declared twice", decl.name.text)));
                }
                let lock_name = format!("uwlist_{}_{}", self.here(), decl.name.text);
                let base = self.list_block("troop", &lock_name, len, decl.span, false)?;
                if let Some(of) = &ty.of {
                    if !self.is_kind(&of.text) {
                        return Err(self.error(of.span, &format!("'{}' is not a kind of object", of.text)));
                    }
                    self.list_kinds.insert(key.clone(), of.text.clone());
                }
                self.global_lists.insert(key, List { base, len });
            }
        }
        Ok(())
    }

    /// `let l: list[8] of number` (DIL_V1 §22 B1, ROADMAP B2.4k): a function-local list. It lives in static
    /// per-function storage — a block of the hidden store troop's slots, allocated like a feature list's
    /// (`list_block` on `trp_uwstore`) — so its elements start at 0 and keep their values between calls,
    /// unlike a `let` copy. The name is bound as a list descriptor (holder/base/len locals, the shape a list
    /// parameter arrives in), so indexing, `.length`, `for` and passing it on read it through the same paths
    /// a parameter list does. Its lock name is keyed by feature, name and the declaration's line: there is
    /// no current-function name in the lowering context to key it by (k-item: a `cur_fn` field in `mod.rs`
    /// would keep the block's place when lines above the declaration move).
    pub(super) fn declare_fn_list(
        &mut self,
        name: &Ident,
        ty: &crate::ast::TypeExpr,
        init: Option<&Expr>,
        span: Span,
    ) -> Result<(), Error> {
        if ty.max.is_some() {
            return Err(self.error(
                ty.span,
                "`max` here is for a text on every object (`var party.nick: text max 256`), not for a list",
            ));
        }
        let Some(size) = &ty.size else {
            return Err(self.error(ty.span, "a list needs its number of elements: `list[10]`"));
        };
        let milli = self.const_value(size)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(ty.span, "a list has a whole number of elements, 1 to 4096"));
        }
        let len = milli / 1000;
        let kind = match &ty.of {
            None => "list".to_owned(),
            Some(of) if of.text == "text" => {
                return Err(self.error(
                    of.span,
                    &format!(
                        "a function-local list of texts is not there yet: keep them in a feature list \
                         (`var log: list[{len}] of text`) and work with their elements here"
                    ),
                ));
            }
            Some(of) if of.text == "pos" => {
                return Err(self.error(
                    of.span,
                    "a function-local list of positions is not there yet: keep one position in a local \
                     (`let p = a.position`) and the numbers in a `list[N] of number`",
                ));
            }
            Some(of) => {
                if !self.is_kind(&of.text) {
                    return Err(self.error(of.span, &format!("'{}' is not a kind of object", of.text)));
                }
                format!("list:{}", of.text)
            }
        };
        let holder = self.list_holder(span)?;
        self.lock_appended_result("troops", LIST_STORE)
            .map_err(|m| self.error(span, &m))?;
        let lock_name = format!("uwfn_{}_{}_{}", self.here(), name.text, span.line);
        let base = self.list_block("troop", &lock_name, len, span, false)?;
        // declared like a feature list's block, so the store troop and the block are kept without warnings
        self.class_columns.insert(lock_name);
        // the descriptor a list parameter arrives in (holder, first slot, size), filled with this list's own
        let native = self.list_local();
        for (part, value) in [
            ("holder", holder.clone()),
            ("base", Arg::Int(base)),
            ("len", Arg::Int(len)),
        ] {
            self.emit("assign", vec![Arg::Local(format!("{native}_{part}")), value], span)?;
        }
        self.declare_local(&name.text, &native, Some(kind));
        // static storage is shared by every call: a function that can call itself again would find the inner
        // call's elements where its own were (the text/pos rule of `declare_local`, through `check_recursion`)
        if self.cur_fn_reg.is_none() {
            self.cur_fn_reg = Some((
                format!("the list '{}' in storage every call shares", name.text),
                span.line,
            ));
        }
        if let Some(init) = init {
            let Expr::Tuple { items, span: init_span } = init else {
                return Err(self.error(
                    init.span(),
                    &format!(
                        "'{0}' starts with every element 0: give starting elements as `= [1, 2]` or write them \
                         with `{0}[i] = v`",
                        name.text
                    ),
                ));
            };
            if items.len() as i64 > len {
                return Err(self.error(
                    *init_span,
                    &format!("this gives {} starting elements, but the list holds {len}", items.len()),
                ));
            }
            let list = Path { parts: vec![Ident { text: name.text.clone(), span }], span };
            for (at, item) in items.iter().enumerate() {
                let index = Expr::Number { milli: at as i64 * 1000, span };
                self.index_set(&list, &index, AssignOp::Set, item, span)?;
            }
        }
        Ok(())
    }

    /// The object that holds feature lists: a hidden troop of the mod's own (`trp_uwstore`, appended like a text
    /// variable's troop), so no list ever writes into a slot the kit uses on its own troops (A0.3; the kit's first
    /// troop is the player, whose slots hold Native data). The modder never sees it.
    pub(super) fn list_holder(&self, span: Span) -> Result<Arg, Error> {
        if !self.atlas.tables.iter().any(|(name, table)| table.ref_tag.is_some() && singular(name) == "troop") {
            return Err(self.error(span, "a list needs the kit's troops table (a hidden troop holds the list)"));
        }
        Ok(Arg::Name(format!("trp_{LIST_STORE}")))
    }

    /// The list a path names, with its slot kind and the object holding it: `cells` / `other.cells` (a feature
    /// list) or `t.notes` / `troop.player.notes` (an object list). `None` when the path is not a list.
    pub(super) fn list_target(&mut self, path: &Path) -> Result<Option<(ListRef, String, Arg)>, Error> {
        let fixed = |list: List| ListRef { base: Arg::Int(list.base), len: Arg::Int(list.len), size: Some(list.len) };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        // a list parameter: its holder, first slot and size arrived as three script parameters
        if let [name] = parts.as_slice() {
            if self.local_kind(name).is_some_and(|kind| is_list_kind(&kind)) {
                let native = self.local(name).expect("a local with a kind");
                return Ok(Some((
                    ListRef { base: Arg::Local(format!("{native}_base")), len: Arg::Local(format!("{native}_len")), size: None },
                    "troop".to_owned(),
                    Arg::Local(format!("{native}_holder")),
                )));
            }
        }
        let feature_key = match parts.as_slice() {
            [name] if self.local(name).is_none() => Some((self.feature.clone(), name.clone())),
            [feature, name] => Some((feature.clone(), name.clone())),
            _ => None,
        };
        if let Some(key) = feature_key {
            if let Some(list) = self.global_lists.get(&key).copied() {
                return Ok(Some((fixed(list), "troop".to_owned(), self.list_holder(path.span)?)));
            }
            // a list of texts (`var log: list[3] of text`): its elements are texts in hidden troops, never
            // slots, so element reads/writes and loop heads take the text paths before ever reaching slots.
            // This shape only answers size questions (`log.length`, a flow loop's counting) with the run's size.
            if let Some(run) = self.text_list_target(&parts) {
                let list = List { base: 0, len: run.len };
                return Ok(Some((fixed(list), "troop".to_owned(), self.list_holder(path.span)?)));
            }
        }
        if parts.len() >= 2 {
            if let Some(found) = self.class_list(path, &parts)? {
                return Ok(Some(found));
            }
            let last = &parts[parts.len() - 1];
            let object = self.kind_words(&parts[..parts.len() - 1]);
            let object_kind = if object.len() == 2 && self.record_ref(&object).is_some() {
                Some(object[0].clone())
            } else {
                object.last().cloned()
            };
            if let Some(kind) = object_kind {
                if let Some(list) = self.field_lists.get(&(kind.clone(), last.clone())).copied() {
                    let holder = self.object_of(path)?;
                    return Ok(Some((fixed(list), kind, holder)));
                }
            }
        }
        Ok(None)
    }

    /// The slot of element `index` (a UW number): `base + index` in a fresh local, with the index in whole units.
    pub(super) fn element_slot(&mut self, list: &ListRef, index: &Expr, span: Span) -> Result<(Arg, Option<Arg>), Error> {
        if let Expr::Unary { neg: true, not: false, expr, .. } = index {
            if matches!(**expr, Expr::Number { .. } | Expr::Percent { .. }) {
                return Err(self.error(span, "an index counts from 0: a negative index is outside every list"));
            }
        }
        if let Expr::Number { milli, .. } = index {
            if milli % 1000 != 0 || *milli < 0 {
                return Err(self.error(span, &format!("index {} is not a whole number from 0", *milli as f64 / 1000.0)));
            }
            if let Some(size) = list.size.filter(|size| milli / 1000 >= *size) {
                return Err(self.error(span, &format!("index {} is outside the list (0 to {})", milli / 1000, size - 1)));
            }
            if let (Arg::Int(base), Arg::Int(_)) = (&list.base, &list.len) {
                return Ok((Arg::Int(base + milli / 1000), None));
            }
        }
        let whole = match index {
            // a list parameter's size is known only when it runs: a written index is checked then
            Expr::Number { milli, .. } => Arg::Int(milli / 1000),
            _ => {
                let value = self.expr(index)?;
                self.to_engine(value, span)?
            }
        };
        let slot = self.temp();
        self.emit("store_add", vec![slot.clone(), whole.clone(), list.base.clone()], span)?;
        Ok((slot, Some(whole)))
    }

    /// A list given to a `list` parameter (B2.4): its holder, first slot and size, as the three script parameters
    /// the function reads. Only lists held by troops (feature lists, `var troop.x: list[N]`) travel this way.
    pub(super) fn list_arg(&mut self, arg: &Expr, param: &str, param_kind: &str) -> Result<[Arg; 3], Error> {
        let span = arg.span();
        let found = match arg {
            Expr::Path(path) => self.list_target(path)?,
            _ => None,
        };
        if let Expr::Path(path) = arg {
            // a list of texts lives in hidden troops, not slots: it cannot travel as three parameters
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            if self.class_text_list(&parts, span).is_some() || self.text_list_target(&parts).is_some() {
                return Err(self.error(
                    span,
                    &format!(
                        "'{param}' takes a list of numbers or objects; '{}' is a list of texts, which cannot be passed yet: read its elements (`{}[i]`)",
                        dotted(path),
                        dotted(path)
                    ),
                ));
            }
        }
        if let (Some(_), Expr::Path(path)) = (&found, arg) {
            // what the elements are must match: a list of numbers is not a list of agents
            let probe = Expr::Index { list: path.clone(), index: Box::new(Expr::Number { milli: 0, span }), span };
            let have = self.expr_kind(&probe);
            let want = param_kind.strip_prefix("list:").map(str::to_owned);
            if have != want {
                let says = |kind: &Option<String>| match kind {
                    Some(kind) => format!("a list of {kind}"),
                    None => "a list of numbers".to_owned(),
                };
                return Err(self.error(
                    span,
                    &format!("'{param}' takes {}, and this is {}", says(&want), says(&have)),
                ));
            }
        }
        let Some((list, slot_kind, holder)) = found else {
            return Err(self.error(span, &format!("'{param}' takes a list: write the list's name (`top(scores)`)")));
        };
        if slot_kind != "troop" {
            return Err(self.error(
                span,
                &format!(
                    "a list held by a {slot_kind} cannot be passed yet: only feature lists and troop lists travel \
                     (`var scores: list[10]`, `var troop.notes: list[4]`)"
                ),
            ));
        }
        Ok([holder, list.base, list.len])
    }

    /// `cells[i]`: the element, or 0 when `i` is outside the list (the engine has no exceptions; a write outside
    /// is skipped the same way, so a wrong index can never touch another field's slot).
    pub(super) fn index_value(&mut self, list_path: &Path, index: &Expr, span: Span) -> Result<Arg, Error> {
        // `c.log[i]` of a class's list of texts (B2.4k): a hidden troop's name, not a slot
        let parts: Vec<String> = list_path.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(text) = self.class_text_value(&parts, index, span)? {
            return Ok(text);
        }
        let Some((list, kind, holder)) = self.list_target(list_path)? else {
            return Err(self.error(span, &format!("'{}' is not a list", dotted(list_path))));
        };
        let (slot, whole) = self.element_slot(&list, index, span)?;
        let dest = self.temp();
        let guarded = self.open_object_guard(&holder, Some(&dest), span)?;
        match whole {
            None => self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), holder, slot], span)?,
            Some(whole) => {
                self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("is_between", vec![whole, Arg::Int(0), list.len.clone()], span)?;
                self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), holder, slot], span)?;
                self.emit("try_end", Vec::new(), span)?;
            }
        }
        self.close_object_guard(guarded, &dotted(list_path), "read as 0", span)?;
        Ok(dest)
    }

    /// `cells[i] = v` (and `+=`, `-=`, `*=`, `/=`).
    pub(super) fn index_set(&mut self, list_path: &Path, index: &Expr, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        // `c.log[i] = "…"` of a class's list of texts (B2.4k)
        let parts: Vec<String> = list_path.parts.iter().map(|part| part.text.clone()).collect();
        if self.class_text_set(&parts, index, op, value, span)?.is_some() {
            return Ok(());
        }
        let Some((list, kind, holder)) = self.list_target(list_path)? else {
            return Err(self.error(span, &format!("'{}' is not a list", dotted(list_path))));
        };
        let (slot, whole) = self.element_slot(&list, index, span)?;
        let value = self.expr(value)?;
        let guarded = self.open_object_guard(&holder, None, span)?;
        if let Some(whole) = &whole {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(0), list.len.clone()], span)?;
        }
        let target = self.temp();
        if op == AssignOp::Set {
            self.emit_compound(&target, AssignOp::Set, value, span)?;
        } else {
            self.emit(&format!("{kind}_get_slot"), vec![target.clone(), holder.clone(), slot.clone()], span)?;
            self.emit_compound(&target, op, value, span)?;
        }
        self.emit(&format!("{kind}_set_slot"), vec![holder, slot, target], span)?;
        if whole.is_some() {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.close_object_guard(guarded, &dotted(list_path), "not written", span)
    }

    /// A fresh local for a list parameter's descriptor (`:_uwlist3`, with `_holder`, `_base`, `_len`).
    pub(super) fn list_local(&mut self) -> String {
        let n = self.inline_count;
        self.inline_count += 1;
        format!(":_uwlist{n}")
    }

    /// The list kind (`list`, `list:agent`) of each parameter of the UW function `parts` names; `None` for others.
    pub(super) fn fn_lists(&self, parts: &[String]) -> Vec<Option<String>> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return Vec::new(),
        };
        self.fn_params.get(&key).map(|p| p.lists.clone()).unwrap_or_default()
    }
}
