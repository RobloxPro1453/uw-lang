//! Kept texts in numbers (DIL_V1 §4.3, ROADMAP B2.3): `var log: list[32] of text` (a feature's list of texts) and
//! `var party.nick: text max 256` (a text on every object of a kind). The engine keeps no text between frames except
//! the names of objects, so each element is a hidden troop whose name is the value (`uwtext_<owner>_<name>_<i>`, the
//! same idiom as a single `var title: text`), appended in a run.
//!
//! Element `i` is the troop `first + i`. The run's place among the troops is kept in `slots.lock` (`[new_troops]`):
//! growing the list later appends a new segment after everything that exists, and no old troop ever moves, so an
//! old save keeps every text where it left it. An index the build cannot see is checked in game: a read outside
//! gives an empty text and a write outside is skipped.

use super::*;

/// A run of hidden troops that hold texts.
#[derive(Debug, Clone, Default)]
pub(super) struct TextRun {
    /// The record id without the element number (`uwtext_<feature>_<name>`); element `i` is `<id>_<i>`.
    pub id: String,
    pub len: i64,
    /// Consecutive pieces of the run among the troops: (first element, how many).
    pub segments: Vec<(i64, i64)>,
}

impl TextRun {
    fn troop(&self, i: i64) -> String {
        format!("trp_{}_{i}", self.id)
    }
}

impl Ctx<'_> {
    /// Appends (or finds in `slots.lock`) the hidden troops of a run of `len` texts and works out its segments.
    pub(super) fn text_run(&mut self, id: &str, len: i64, span: Span) -> Result<TextRun, Error> {
        let mut segments: Vec<(i64, i64)> = Vec::new();
        let mut last: Option<i64> = None;
        for i in 0..len {
            let record = format!("{id}_{i}");
            if !self.text_records.insert(record.clone()) {
                return Err(self.error(span, &format!("the hidden troop '{record}' is already another text's; pick another name")));
            }
            self.lock_appended_result("troops", &record)
                .map_err(|m| self.error(span, &m))?;
            let place = self.lock.get(&format!("{APPENDED_LOCK}troops"), &record).expect("just locked");
            match (segments.last_mut(), last) {
                (Some(segment), Some(prev)) if place == prev + 1 => segment.1 += 1,
                _ => segments.push((i, 1)),
            }
            last = Some(place);
        }
        Ok(TextRun { id: id.to_owned(), len, segments })
    }

    /// The size of `list[N] of text`.
    pub(super) fn text_list_len(&mut self, ty: &crate::ast::TypeExpr) -> Result<i64, Error> {
        let Some(size) = &ty.size else {
            return Err(self.error(ty.span, "a list needs its number of elements: `list[10] of text`"));
        };
        let milli = self.const_value(size)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(ty.span, "a list has a whole number of elements, 1 to 4096"));
        }
        Ok(milli / 1000)
    }

    /// `var log: list[32] of text`.
    pub(super) fn declare_text_list(&mut self, decl: &VarDecl, len: i64) -> Result<(), Error> {
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a list of texts starts with every text empty; set them with `name[i] = \"…\"`"));
        }
        if decl.kind.is_some() {
            return Err(self.error(
                decl.span,
                "a list of texts on every object is not there yet; keep one text per object (`var party.nick: text max 256`)",
            ));
        }
        let key = (self.feature.clone(), decl.name.text.clone());
        if self.texts.contains_key(&key)
            || self.text_lists.contains_key(&key)
            || self.globals.contains_key(&key)
            || self.global_lists.contains_key(&key)
        {
            return Err(self.error(decl.span, &format!("'{}' is declared twice", decl.name.text)));
        }
        let run = self.text_run(&text_record(&format!("{}_{}", self.here(), decl.name.text)), len, decl.span)?;
        self.text_lists.insert(key, run);
        Ok(())
    }

    /// `var party.nick: text max 256`: a text on every object of a kind, for objects `0..max`.
    pub(super) fn declare_text_field(&mut self, decl: &VarDecl, kind: &Ident, ty: &crate::ast::TypeExpr) -> Result<(), Error> {
        if !self.is_kind(&kind.text) {
            return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
        }
        if slot_space(&kind.text) == "agent" {
            return Err(self.error(
                decl.span,
                "an agent cannot keep a text: agents end with their mission. Keep it on the troop \
                 (`var troop.nick: text max 1024`) or in a feature list",
            ));
        }
        if self.classes.contains_key(&kind.text) {
            return Err(self.error(decl.span, &format!("write a text field inside class {} (`nick: text`)", kind.text)));
        }
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a text field starts empty; set it in code (`p.nick = \"…\"`)"));
        }
        let Some(max) = &ty.max else {
            return Err(self.error(
                ty.span,
                &format!(
                    "say for how many {0} objects the text is kept: `var {0}.{1}: text max 256` (each one is a hidden troop)",
                    kind.text, decl.name.text
                ),
            ));
        };
        let milli = self.const_value(max)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(max.span(), "a text field's `max` is a whole number, 1 to 4096"));
        }
        let key = (kind.text.clone(), decl.name.text.clone());
        if self.text_fields.contains_key(&key) || self.fields.contains_key(&key) || self.field_lists.contains_key(&key) {
            return Err(self.error(decl.span, &format!("'{}.{}' is declared twice", kind.text, decl.name.text)));
        }
        // `uwtextof_` keeps a field's troops apart from a feature list's (`var nick: list[8] of text` in feature `party`)
        let run = self.text_run(&format!("uwtextof_{}_{}", kind.text, decl.name.text), milli / 1000, decl.span)?;
        self.text_fields.insert(key, run);
        Ok(())
    }

    /// The feature list of texts a path names (`log`, `other.log`).
    pub(super) fn text_list_target(&self, parts: &[String]) -> Option<TextRun> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return None,
        };
        self.text_lists.get(&key).cloned()
    }

    /// The text field a path names (`p.nick`, `party.main_party.nick`).
    pub(super) fn text_field_target(&self, parts: &[String]) -> Option<TextRun> {
        let (last, object) = parts.split_last()?;
        if object.is_empty() {
            return None;
        }
        let words = self.kind_words(object);
        let tail = words.last()?;
        let mut found = None;
        for ((kind, name), run) in &self.text_fields {
            if name == last && kind == tail {
                if found.is_some() {
                    return None;
                }
                found = Some(run.clone());
            }
        }
        found
    }

    /// The troop of element `whole` (an engine number known to be inside the run): `first + i` of its segment.
    pub(super) fn text_element_troop(&mut self, run: &TextRun, whole: Arg, span: Span) -> Result<Arg, Error> {
        let troop = self.temp();
        if let [(first, _)] = run.segments.as_slice() {
            self.emit("store_add", vec![troop.clone(), whole, Arg::Name(run.troop(*first))], span)?;
            return Ok(troop);
        }
        let offset = self.temp();
        for (n, (first, count)) in run.segments.iter().enumerate() {
            self.emit(if n == 0 { "try_begin" } else { "else_try" }, Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(*first), Arg::Int(first + count)], span)?;
            self.emit("store_sub", vec![offset.clone(), whole.clone(), Arg::Int(*first)], span)?;
            self.emit("store_add", vec![troop.clone(), offset.clone(), Arg::Name(run.troop(*first))], span)?;
        }
        self.emit("try_end", Vec::new(), span)?;
        Ok(troop)
    }

    /// Works out which element an index names: `Ok(Err(troop))` when the build knows it (a written number), else
    /// `Ok(Ok(whole))`, the index as an engine number to be checked in game.
    fn text_index(&mut self, run: &TextRun, index: &Expr, span: Span) -> Result<Result<Arg, Arg>, Error> {
        if let Expr::Unary { neg: true, not: false, expr, .. } = index {
            if matches!(**expr, Expr::Number { .. } | Expr::Percent { .. }) {
                return Err(self.error(span, "an index counts from 0: a negative index is outside every list"));
            }
        }
        if let Expr::Number { milli, .. } = index {
            if milli % 1000 != 0 || *milli < 0 {
                return Err(self.error(span, &format!("index {} is not a whole number from 0", *milli as f64 / 1000.0)));
            }
            if milli / 1000 >= run.len {
                return Err(self.error(span, &format!("index {} is outside the list (0 to {})", milli / 1000, run.len - 1)));
            }
            return Ok(Err(Arg::Name(run.troop(milli / 1000))));
        }
        let value = self.expr(index)?;
        let whole = self.to_engine(value, span)?;
        // held in a local of its own: the guard and the troop's sum both read it
        let held = self.temp();
        self.emit("assign", vec![held.clone(), whole], span)?;
        Ok(Ok(held))
    }

    /// Runs `body` with the troop of element `whole` (or the known troop), inside a bounds guard when needed.
    pub(super) fn with_text_element(
        &mut self,
        run: &TextRun,
        at: Result<Arg, Arg>,
        span: Span,
        body: impl FnOnce(&mut Self, Arg) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match at {
            Err(troop) => body(self, troop),
            Ok(whole) => {
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("is_between", vec![whole.clone(), Arg::Int(0), Arg::Int(run.len)], span)?;
                let troop = self.text_element_troop(run, whole, span)?;
                body(self, troop)?;
                self.emit("try_end", Vec::new(), span)
            }
        }
    }

    /// Reads element `at` into a fresh string register (empty outside the run).
    pub(super) fn text_run_read(&mut self, run: &TextRun, at: Result<Arg, Arg>, span: Span) -> Result<Arg, Error> {
        let reg = self.str_reg(span)?;
        let Arg::Name(name) = &reg else { return Err(self.error(span, "str_reg gives a register")) };
        // pinned while the guard and the troop's number are worked out
        self.str_pins.push(name.clone());
        if at.is_ok() {
            self.emit("str_clear", vec![reg.clone()], span)?;
        }
        let into = reg.clone();
        let result = self.with_text_element(run, at, span, |ctx, troop| ctx.troop_name_steps(troop, into, false, span));
        self.str_pins.pop();
        // Mint liveness: no hook here -- `reg` escapes as this read's result
        // and is consumed (bound, embedded or moved) by the caller, which
        // owns its mint's death; ending it at this pop would close the
        // interval before that use.
        result.map(|()| reg)
    }

    /// `log[i]` when `log` is a list of texts.
    pub(super) fn text_index_value(&mut self, list: &Path, index: &Expr, span: Span) -> Result<Option<Arg>, Error> {
        let parts: Vec<String> = list.parts.iter().map(|p| p.text.clone()).collect();
        let Some(run) = self.text_list_target(&parts) else { return Ok(None) };
        let at = self.text_index(&run, index, span)?;
        self.text_run_read(&run, at, span).map(Some)
    }

    /// `log[i] = "…"` / `+=` when `log` is a list of texts.
    pub(super) fn text_index_set(&mut self, list: &Path, index: &Expr, op: AssignOp, value: &Expr, span: Span) -> Result<Option<()>, Error> {
        let parts: Vec<String> = list.parts.iter().map(|p| p.text.clone()).collect();
        let Some(run) = self.text_list_target(&parts) else { return Ok(None) };
        let at = self.text_index(&run, index, span)?;
        self.with_text_element(&run, at, span, |ctx, troop| ctx.assign_text(troop, op, value, span))?;
        Ok(Some(()))
    }

    /// `p.nick` when `nick` is a text field: the object's id is the element.
    pub(super) fn text_field_value(&mut self, path: &Path, parts: &[String], span: Span) -> Result<Option<Arg>, Error> {
        let Some(run) = self.text_field_target(parts) else { return Ok(None) };
        let object = self.object_of(path)?;
        let held = self.temp();
        self.emit("assign", vec![held.clone(), object], span)?;
        self.text_run_read(&run, Ok(held), span).map(Some)
    }

    /// `p.nick = "…"` / `+=` when `nick` is a text field.
    pub(super) fn text_field_set(&mut self, path: &Path, parts: &[String], op: AssignOp, value: &Expr, span: Span) -> Result<Option<()>, Error> {
        let Some(run) = self.text_field_target(parts) else { return Ok(None) };
        let object = self.object_of(path)?;
        let held = self.temp();
        self.emit("assign", vec![held.clone(), object], span)?;
        self.with_text_element(&run, Ok(held), span, |ctx, troop| ctx.assign_text(troop, op, value, span))?;
        Ok(Some(()))
    }

    /// The loop variable of `for s in <text list>`: `Some(reg)` when `iter` names a list of texts (a feature list
    /// `log`/`other.log`, or a class list `c.log`), with a fresh string register for it. The caller passes that
    /// register as the loop's local, so the variable is declared as the text it is (B2.1) instead of a Native local.
    pub(super) fn text_iter_reg(&mut self, iter: &Expr, span: Span) -> Result<Option<String>, Error> {
        let Expr::Path(path) = iter else { return Ok(None) };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if self.text_list_target(&parts).is_none() && self.class_text_list(&parts, path.span).is_none() {
            return Ok(None);
        }
        let Arg::Name(reg) = self.str_reg(span)? else { return Err(self.error(span, "str_reg gives a register")) };
        Ok(Some(reg))
    }

    /// Binds the loop variable of a text-list `for` (its register was allocated by [`Ctx::text_iter_reg`]).
    /// The head re-reads the element into the register on every turn, so the variable counts as made at the
    /// head, inside the loop: a call later in the body does not stop the next turn's read (B2.1), while a read
    /// after a call in the same turn is refused like every text-local read.
    pub(super) fn bind_text_loop_var(&mut self, name: &str, reg: &str) {
        self.bind_text(name, reg);
        if let Some(born) = self.text_born.get_mut(reg) {
            born.1 = self.text_serial;
        }
    }

    /// `for s in <text list>`: the loop head. Every turn re-reads the element's text into the loop variable's
    /// string register (`local`, a register from [`Ctx::text_iter_reg`]), guarded like every element read, so a
    /// turn outside the run (a class instance that is `none`) gives an empty text. `None` when `path` is not a
    /// list of texts. The counter is a `try_for_range` counter like every list loop's, so `break` works.
    pub(super) fn text_for_head(
        &mut self,
        local: &str,
        path: &Path,
        span: Span,
        end: Option<&str>,
    ) -> Result<Option<(Option<String>, Option<String>)>, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let feature = self.text_list_target(&parts);
        let class = if feature.is_none() { self.class_text_list(&parts, path.span) } else { None };
        if feature.is_none() && class.is_none() {
            return Ok(None);
        }
        if !is_str_reg(local) {
            return Err(self.error(
                span,
                "a loop over a list of texts keeps its variable in a string register, and this loop form has none for it yet: \
                 write the `for` as a loop (`for s in log { … }`)",
            ));
        }
        // the turns: a feature list's elements; a class list's `N` elements of this instance (the run holds
        // every reserved row's, `reserved * N`, and the flat element picks this instance's slice of it)
        let (run, len) = match (&feature, &class) {
            (Some(run), _) => (run.clone(), run.len),
            (None, Some((_, _, run, n, _))) => (run.clone(), *n),
            (None, None) => return Err(self.error(span, "checked above")),
        };
        let Arg::Local(counter) = self.temp_for() else { return Err(self.error(span, "temp_for gives a local")) };
        let hi = self.loop_bound(Arg::Int(len), end, span)?;
        self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), hi], span)?;
        // the element this turn names: the counter itself for a feature list; for a class list the flat
        // element `row * N + counter`, worked out again every turn (like `class_text_flat`; its `--debug`
        // note stays with the index reads, the loop reads each element once per turn anyway)
        let at = if let Some((name, _index, _run, n, object)) = &class {
            let held = self.expr(&Expr::Path(object.clone()))?;
            let row = self.temp();
            self.emit("assign", vec![row.clone(), held], span)?;
            let flat = self.temp();
            self.emit("assign", vec![flat.clone(), Arg::Int(-1)], span)?;
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![row.clone(), Arg::Int(0), Arg::Int(self.classes[name].max)], span)?;
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![Arg::Local(counter.clone()), Arg::Int(0), Arg::Int(*n)], span)?;
            self.emit("store_mul", vec![flat.clone(), row, Arg::Int(*n)], span)?;
            self.emit("val_add", vec![flat.clone(), Arg::Local(counter.clone())], span)?;
            self.emit("try_end", Vec::new(), span)?;
            self.emit("try_end", Vec::new(), span)?;
            flat
        } else {
            Arg::Local(counter.clone())
        };
        // pinned while the guard and the element's troop are worked out, like every element read
        self.str_pins.push(local.to_owned());
        self.emit("str_clear", vec![Arg::Name(local.to_owned())], span)?;
        let head = self.with_text_element(&run, Ok(at), span, |ctx, troop| {
            ctx.troop_name_steps(troop, Arg::Name(local.to_owned()), false, span)
        });
        self.str_pins.pop();
        // Mint liveness: no hook here -- `local` escapes as the loop variable
        // for the whole body (re-read at every turn's head), so it is not
        // dead at this pop; only the head's guard and element work needed
        // the pin.
        head?;
        Ok(Some((Some(TEXT_KIND.to_owned()), end.map(|_| counter))))
    }
}
