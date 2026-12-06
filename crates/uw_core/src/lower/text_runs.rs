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
            self.lock_appended("troops", &record);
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
        let run = self.text_run(&text_record(&format!("{}_{}", self.feature, decl.name.text)), len, decl.span)?;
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
        let Arg::Name(name) = &reg else { unreachable!("str_reg gives a register") };
        // pinned while the guard and the troop's number are worked out
        self.str_pins.push(name.clone());
        if at.is_ok() {
            self.emit("str_clear", vec![reg.clone()], span)?;
        }
        let into = reg.clone();
        let result = self.with_text_element(run, at, span, |ctx, troop| ctx.troop_name_steps(troop, into, false, span));
        self.str_pins.pop();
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
}
