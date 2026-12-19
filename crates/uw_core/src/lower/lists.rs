//! Lists: declaring them, their targets, element slots, indexing and list arguments.

use super::*;

/// Sentinel first key for the fixed element counts of function-local list descriptors kept in
/// `Ctx::list_kinds`; a real feature name is never empty/NUL-prefixed.
const FIXED_FN_LIST: &str = "\u{0}fn_list";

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
    /// unlike a `let` copy. (Texts take the other storage, hidden troops — see `declare_fn_text_list`.)
    /// The name is bound as a list descriptor (holder/base/len locals, the shape a list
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
                // SAL-A05 (text arm; SAL-A06's pos arm below is the merge neighbour)
                return self.declare_fn_text_list(name, len, init, span);
            }
            Some(of) if of.text == "pos" => {
                // SAL-A06 (pos arm; SAL-A05's text arm above returns early): a function-local list of
                // positions shares this numeric allocation, but its block is stride-4 (see the
                // `list_block` call below) and its elements read/write through the `fn_pos_list_*`
                // helpers further down, never through the one-slot paths.
                let _ = of;
                "list:position".to_owned()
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
        // SAL-A06: a list of positions keeps four numbers per element (x, y, z, turn around z — the
        // `pos` columns of `pos.rs`), so its slot block is `4 * len` while the descriptor's `len`
        // stays the element count every size question (`length`, bounds guards) reads.
        let slots = if kind == "list:position" { len * 4 } else { len };
        let base = self.list_block("troop", &lock_name, slots, span, false)?;
        // declared like a feature list's block, so the store troop and the block are kept without warnings
        self.class_columns.insert(lock_name);
        // the descriptor a list parameter arrives in (holder, first slot, size), filled with this list's own
        let native = self.list_local();
        // A function-local list's element count is known at compile time (unlike a list parameter's),
        // so remember it against the compiler's own descriptor local: `list_target` reads it back to
        // refuse a written index outside the list. (No `Ctx` field of its own is owned by this lane;
        // the sentinel feature key never matches a real feature.)
        self.list_kinds.insert((FIXED_FN_LIST.into(), native.clone()), len.to_string());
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

    /// `let log: list[N] of text` (SAL-A05): a function-local list of texts, stored like a feature list of
    /// texts (`text_runs::declare_text_list`) — a run of hidden troops whose names are the elements,
    /// `uwtext_uwfn_<feature>_<name>_<line>`, so the elements start empty and keep their values between
    /// calls. Unlike a numeric fn-local list it gets **no local**: the run is keyed `(feature, name)` in
    /// `text_lists`, which is the map the ordinary text-list paths read (`text_list_target`, hence element
    /// reads/writes, `for`, `.length`, and the list-parameter refusal in `list_arg`, exactly as for a
    /// feature list — a list of texts cannot be passed). The price of having no local is that the entry
    /// stays registered for the rest of this feature's lowering, and a later declaration of the same name in
    /// this feature replaces it (its own run still owns the troops its body's ops already named): a
    /// scoped entry would need a function-exit hook this lane does not own (k-item, see the lane report).
    /// SAL-A06's pos helper belongs beside this one; both hang off the `ty.of` match in `declare_fn_list`.
    pub(super) fn declare_fn_text_list(
        &mut self,
        name: &Ident,
        len: i64,
        init: Option<&Expr>,
        span: Span,
    ) -> Result<(), Error> {
        // starting elements are checked before anything is allocated, like the numeric path's init below
        let starting: Vec<&Expr> = match init {
            None => Vec::new(),
            Some(Expr::Tuple { items, span: init_span }) => {
                if items.len() as i64 > len {
                    return Err(self.error(
                        *init_span,
                        &format!("this gives {} starting elements, but the list holds {len}", items.len()),
                    ));
                }
                items.iter().collect()
            }
            Some(other) => {
                return Err(self.error(
                    other.span(),
                    &format!(
                        "'{0}' starts with every element empty: give starting elements as `= [\"one\"]` or write them \
                         with `{0}[i] = \"…\"`",
                        name.text
                    ),
                ));
            }
        };
        let run = self.text_run(
            &format!("uwtext_uwfn_{}_{}_{}", self.here(), name.text, span.line),
            len,
            span,
        )?;
        self.text_lists.insert((self.feature.clone(), name.text.clone()), run);
        // static storage is shared by every call, like the numeric fn-local list's block (see there)
        if self.cur_fn_reg.is_none() {
            self.cur_fn_reg = Some((
                format!("the list '{}' in storage every call shares", name.text),
                span.line,
            ));
        }
        let list = Path { parts: vec![Ident { text: name.text.clone(), span }], span };
        for (at, item) in starting.iter().enumerate() {
            let index = Expr::Number { milli: at as i64 * 1000, span };
            let _ = self.text_index_set(&list, &index, AssignOp::Set, item, span)?;
        }
        Ok(())
    }

    // ---- SAL-A06: function-local `list[N] of pos` (stride-4 slot block) ----
    // Integrator merge note: these helpers are deliberately separate functions (the `fn_pos_list_*`
    // prefix) beside SAL-A05's `declare_fn_text_list`, so the text and pos lanes merge by keeping
    // both blocks; the only shared edits are the `ty.of` match arm + block size in `declare_fn_list`
    // above and the one-line hooks in `index_value`/`index_set`/`list_arg` below.

    /// The descriptor local of the function-local list of positions `path` names, when it is one
    /// (a single-part name whose local kind is `list:position` — the kind `declare_fn_list` binds).
    /// Pure (`&self`): `is_position_expr` asks it speculatively.
    pub(super) fn fn_pos_list_local(&self, path: &Path) -> Option<String> {
        let [name] = path.parts.as_slice() else { return None };
        (self.local_kind(&name.text).as_deref() == Some("list:position"))
            .then(|| self.local(&name.text))
            .flatten()
    }

    /// The descriptor (holder/base/len) of a function-local list of positions, read through the same
    /// `list_target` a list parameter uses. `None` when `path` is not one.
    fn fn_pos_list_target(&mut self, path: &Path) -> Result<Option<(ListRef, Arg)>, Error> {
        if self.fn_pos_list_local(path).is_none() {
            return Ok(None);
        }
        let Some((list, _kind, holder)) = self.list_target(path)? else {
            return Err(self.error(path.span, "checked above"));
        };
        Ok(Some((list, holder)))
    }

    /// The first slot of element `index` of a list of positions: `base + index * 4`, with the index
    /// in whole units and the same whole/outside checks (and runtime bounds guard value) as
    /// [`Ctx::element_slot`]. The other three numbers of the element are at `+1`, `+2`, `+3`.
    fn fn_pos_list_element_slot(
        &mut self,
        list: &ListRef,
        index: &Expr,
        span: Span,
    ) -> Result<(Arg, Option<Arg>), Error> {
        if let Expr::Unary { neg: true, not: false, expr, .. } = index {
            if matches!(**expr, Expr::Number { .. } | Expr::Percent { .. }) {
                return Err(self.error(span, "an index counts from 0: a negative index is outside every list"));
            }
        }
        if let Expr::Number { milli, .. } = index {
            if milli % 1000 != 0 || *milli < 0 {
                return Err(self.error(span, &format!("index {} is not a whole number from 0", record_milli(*milli))));
            }
            if let Some(size) = list.size.filter(|size| milli / 1000 >= *size) {
                return Err(self.error(span, &format!("index {} is outside the list (0 to {})", milli / 1000, size - 1)));
            }
            if let (Arg::Int(base), Arg::Int(_)) = (&list.base, &list.len) {
                return Ok((Arg::Int(base + milli / 1000 * 4), None));
            }
        }
        let whole = match index {
            Expr::Number { milli, .. } => Arg::Int(milli / 1000),
            _ => {
                let value = self.expr(index)?;
                self.to_engine(value, span)?
            }
        };
        let stride = self.temp();
        self.emit("store_mul", vec![stride.clone(), whole.clone(), Arg::Int(4)], span)?;
        let slot = self.temp();
        self.emit("store_add", vec![slot.clone(), stride, list.base.clone()], span)?;
        Ok((slot, Some(whole)))
    }

    /// Slot `column` (0=x, 1=y, 2=z, 3=turn around z) of the element starting at `element`.
    fn fn_pos_list_column_slot(&mut self, element: &Arg, column: i64, span: Span) -> Result<Arg, Error> {
        if column == 0 {
            return Ok(element.clone());
        }
        if let Arg::Int(base) = element {
            return Ok(Arg::Int(base + column));
        }
        let slot = self.temp();
        self.emit("store_add", vec![slot.clone(), element.clone(), Arg::Int(column)], span)?;
        Ok(slot)
    }

    /// `squares[i]` as a position: its four numbers read from the stride-4 block into a fresh position
    /// register, or `(0, 0, 0)` when `i` is outside (the numbers are preset to 0 and the reads sit in
    /// the same bounds guard a numeric element read uses). `None` when the list is not a function-local
    /// list of positions — the caller (`position_value`) checks that itself.
    pub(super) fn fn_pos_list_value(
        &mut self,
        list_path: &Path,
        index: &Expr,
        span: Span,
    ) -> Result<Option<Arg>, Error> {
        let Some((list, holder)) = self.fn_pos_list_target(list_path)? else { return Ok(None) };
        let (element, whole) = self.fn_pos_list_element_slot(&list, index, span)?;
        let numbers: Vec<Arg> = (0..4).map(|_| self.temp()).collect();
        for number in &numbers {
            self.emit("assign", vec![number.clone(), Arg::Int(0)], span)?;
        }
        let guarded = self.open_object_guard(&holder, None, span)?;
        if let Some(whole) = &whole {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(0), list.len.clone()], span)?;
        }
        for column in 0..4i64 {
            let slot = self.fn_pos_list_column_slot(&element, column, span)?;
            self.emit("troop_get_slot", vec![numbers[column as usize].clone(), holder.clone(), slot], span)?;
        }
        if whole.is_some() {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.close_object_guard(guarded, &dotted(list_path), "read as (0, 0, 0)", span)?;
        self.pos_from_numbers(numbers, span).map(Some)
    }

    /// `squares[i] = p`: the position's four numbers written into slots `base + i*4 .. +3`, inside the
    /// same bounds guard as a numeric element write (a write outside is skipped). Only `=` — a position
    /// element has no arithmetic (`+=` and friends are refused like a `pos` variable's). `None` when
    /// the list is not a function-local list of positions.
    pub(super) fn fn_pos_list_set(
        &mut self,
        list_path: &Path,
        index: &Expr,
        op: AssignOp,
        value: &Expr,
        span: Span,
    ) -> Result<Option<()>, Error> {
        let Some((list, holder)) = self.fn_pos_list_target(list_path)? else { return Ok(None) };
        // the index is worked out before the value, as in `index_set`
        let (element, whole) = self.fn_pos_list_element_slot(&list, index, span)?;
        let shown = dotted(list_path);
        if op != AssignOp::Set {
            return Err(self.error(
                span,
                &format!("'{shown}[i]' is a pos: it only takes `=` (write the whole position: `{shown}[i] = (x, y)`)"),
            ));
        }
        if !self.is_position_expr(value) {
            return Err(self.not_a_pos(&format!("'{shown}[i]'"), value));
        }
        let pos = self.position_value(value, span)?;
        let numbers = [self.temp(), self.temp(), self.temp(), self.temp()];
        self.pos_to_numbers(pos, &numbers, span)?;
        let guarded = self.open_object_guard(&holder, None, span)?;
        if let Some(whole) = &whole {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(0), list.len.clone()], span)?;
        }
        for column in 0..4i64 {
            let slot = self.fn_pos_list_column_slot(&element, column, span)?;
            self.emit("troop_set_slot", vec![holder.clone(), slot, numbers[column as usize].clone()], span)?;
        }
        if whole.is_some() {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.close_object_guard(guarded, &shown, "not written", span)?;
        Ok(Some(()))
    }

    /// A position register for the variable of `for p in squares` when `iter` is a function-local list
    /// of positions, like `text_iter_reg` for a list of texts: the loop variable is a position, not a
    /// number local. `None` for every other iterable.
    pub(super) fn fn_pos_list_iter_reg(&mut self, iter: &Expr, span: Span) -> Result<Option<String>, Error> {
        let Expr::Path(path) = iter else { return Ok(None) };
        if self.fn_pos_list_local(path).is_none() {
            return Ok(None);
        }
        let Arg::Name(reg) = self.pos_reg(span)? else {
            return Err(self.error(span, "a position is held in a position register"));
        };
        Ok(Some(reg))
    }

    /// `for p in squares`: the loop head over a function-local list of positions. The counter walks
    /// `0..len` (the descriptor's element count); every turn reads the element's four numbers at
    /// `base + counter*4` and copies the position built from them into the loop variable's register
    /// (allocated by [`Ctx::fn_pos_list_iter_reg`]). The counter bounds the reads, so no per-turn
    /// `is_between` guard is needed — the same reasoning as the numeric list loop in `for_head`.
    pub(super) fn fn_pos_list_for_head(
        &mut self,
        local: &str,
        path: &Path,
        span: Span,
        end: Option<&str>,
    ) -> Result<Option<(Option<String>, Option<String>)>, Error> {
        let Some((list, holder)) = self.fn_pos_list_target(path)? else { return Ok(None) };
        if !(local.starts_with("pos") && local[3..].bytes().all(|b| b.is_ascii_digit())) {
            return Err(self.error(
                span,
                "a loop over a list of positions keeps its variable in a position register, and this loop \
                 form has none for it yet: write the `for` as a loop (`for p in squares { … }`)",
            ));
        }
        let Arg::Local(counter) = self.temp_for() else { return Err(self.error(span, "temp_for gives a local")) };
        let hi = self.loop_bound(list.len.clone(), end, span)?;
        self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), hi], span)?;
        let stride = self.temp();
        self.emit("store_mul", vec![stride.clone(), Arg::Local(counter.clone()), Arg::Int(4)], span)?;
        let element = self.temp();
        self.emit("store_add", vec![element.clone(), stride, list.base.clone()], span)?;
        let mut numbers = Vec::with_capacity(4);
        for column in 0..4i64 {
            let slot = self.fn_pos_list_column_slot(&element, column, span)?;
            let number = self.temp();
            self.emit("troop_get_slot", vec![number.clone(), holder.clone(), slot], span)?;
            numbers.push(number);
        }
        let built = self.pos_from_numbers(numbers, span)?;
        // the built position may already be the loop variable's own register
        if built != Arg::Name(local.to_owned()) {
            self.emit("copy_position", vec![Arg::Name(local.to_owned()), built], span)?;
        }
        Ok(Some((Some(POSITION_KIND.to_owned()), end.map(|_| counter))))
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
                // a list parameter's size arrives at run time; a function-local list's is fixed here
                let size = self
                    .list_kinds
                    .get(&(FIXED_FN_LIST.to_owned(), native.clone()))
                    .and_then(|len| len.parse::<i64>().ok());
                return Ok(Some((
                    ListRef { base: Arg::Local(format!("{native}_base")), len: Arg::Local(format!("{native}_len")), size },
                    "troop".to_owned(),
                    Arg::Local(format!("{native}_holder")),
                )));
            }
        }
        let feature_key = match parts.as_slice() {
            [name] if self.local(name).is_none() => Some((self.feature.clone(), name.clone())),
            [feature, name] => Some(self.qualify(feature, name)),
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
                return Err(self.error(span, &format!("index {} is not a whole number from 0", record_milli(*milli))));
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
            // SAL-A06: a function-local list of positions is stride-4; a list parameter reads one
            // slot per element, so passing it on would silently read the wrong numbers — refuse it
            // until a parameter side knows the stride (k-item in the lane report).
            if self.fn_pos_list_local(path).is_some() {
                return Err(self.error(
                    span,
                    &format!(
                        "'{param}' takes a list of numbers or objects; '{}' is a list of positions, which cannot be passed yet: read its elements (`{}[i]`)",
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
        // SAL-A06: `squares[i]` of a function-local list of positions is a position, not a slot number
        if let Some(pos) = self.fn_pos_list_value(list_path, index, span)? {
            return Ok(pos);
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
        // SAL-A06: `squares[i] = p` writes the position's four numbers (stride-4), not one slot
        if self.fn_pos_list_set(list_path, index, op, value, span)?.is_some() {
            return Ok(());
        }
        let Some((list, kind, holder)) = self.list_target(list_path)? else {
            return Err(self.error(span, &format!("'{}' is not a list", dotted(list_path))));
        };
        let (slot, whole) = self.element_slot(&list, index, span)?;
        let value_kind = self.expr_kind(value);
        let value = self.expr(value)?;
        if value_kind.as_deref() == Some("ui") {
            self.warn_overlay_in_plain_list(list_path, &list, span);
        }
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

    /// Warns when an overlay (`ui`) is written into a list declared without `of ui` (`var keys: list[16]`):
    /// the slot keeps the raw overlay id, but reading an element of a plain list gives a UW number
    /// (thousandths), so an engine word or comparison divides it by 1000 and `o == keys[k]` never matches.
    /// The fix is declaring the list's element kind; the warning names `of ui` and the declaration.
    fn warn_overlay_in_plain_list(&mut self, list_path: &Path, list: &ListRef, span: Span) {
        // The same probe `expr_kind` uses for a read: a declared element kind (`list[16] of ui`) answers it.
        let probe = Expr::Index {
            list: list_path.clone(),
            index: Box::new(Expr::Number { milli: 0, span }),
            span,
        };
        if self.expr_kind(&probe).is_some() {
            return;
        }
        let shown = dotted(list_path);
        let size = match list.len {
            Arg::Int(n) => format!("[{n}]"),
            _ => "[N]".to_owned(),
        };
        let example = match list_path.parts.as_slice() {
            [name] if self.local(&name.text).is_some() => format!("list{size} of ui"),
            [name] => format!("var {}: list{size} of ui", name.text),
            _ => format!("list{size} of ui"),
        };
        let message = format!(
            "writing an overlay (`ui`) into '{shown}', a plain list of numbers: the element is stored raw, \
             but a plain list reads it back as a UW number (thousandths), so engine words and comparisons \
             divide it by 1000 and an overlay id never matches\n\
             help: declare the list `of ui`: `{example}`"
        );
        let warning = self.error(span, &message);
        if !self
            .item_warnings
            .iter()
            .any(|w| w.file == warning.file && w.line == warning.line && w.message == warning.message)
        {
            self.item_warnings.push(warning);
        }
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
            [feature, name] => self.qualify(feature, name),
            _ => return Vec::new(),
        };
        self.fn_params.get(&key).map(|p| p.lists.clone()).unwrap_or_default()
    }
}
