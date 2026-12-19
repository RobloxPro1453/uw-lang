//! `class` (DIL_V1 §8, ROADMAP C3.1–C3.2): a kind of the modder's own. Every field is a column of `max` slots on
//! the hidden list troop (like a feature list), plus a hidden `_alive` column; an instance is its row number (a raw
//! engine number, like an object's id), `none` is -1. `Camp(…)` takes the first free row (or gives `none` when all
//! are taken), `c.free()` gives the row back, `for k in Camp` goes over the live rows, and `c.rest()` calls the
//! method `Camp__rest(c)` the parser wrote out.

use super::*;

/// `_alive` of a row its constructor has taken but not yet filled (0 = free, 1 = live). A script runs whole
/// between two saves, so no saved game holds it.
const ROW_RESERVED: i64 = 2;

/// A declared class: where its columns are.
#[derive(Debug, Clone, Default)]
pub(super) struct ClassInfo {
    pub feature: String,
    pub max: i64,
    pub fields: Vec<ClassFieldInfo>,
    /// First slot of the `_alive` column (1 = the row is taken).
    pub alive: i64,
    /// Rows laid out in every column (`max` rounded up to a power of two, or what `slots.lock` already holds):
    /// `max` may grow up to it later without moving a saved row (C3.3).
    pub reserved: i64,
}

#[derive(Debug, Clone)]
pub(super) struct ClassFieldInfo {
    pub name: String,
    /// The kind of object the field holds (`troop`, another class), `None` for a number or bool.
    pub kind: Option<String>,
    pub default: Option<Expr>,
    /// First slot of the field's column.
    pub base: i64,
    /// A `pos` field (C3.3): the first slots of its four columns (x, y, z, turn around z); `base` is the x one.
    pub pos: Option<[i64; 4]>,
    /// A `text` field (C3.3): one hidden troop per reserved row (B2.3 run).
    pub text: Option<super::text_runs::TextRun>,
    /// A `list[N]` field (C3.3): `N` slots per reserved row from `base` (row `r` starts at `base + r * N`).
    pub list: Option<i64>,
    /// A `list[N] of text` field (B2.4k): one hidden troop per element of every reserved row, flat
    /// (row `r`, element `i` is the run's element `r * N + i`); `base` is unused then.
    pub list_text: Option<super::text_runs::TextRun>,
}

/// The four numbers a `pos` field is kept as (the same as `var troop.home: pos`, W1).
const POS_COLUMNS: [&str; 4] = ["x", "y", "z", "rot_z"];

impl Ctx<'_> {
    /// First pass: every class name is a kind before any function is read (`fn f(c: Camp)`).
    pub(super) fn register_class_names(&mut self, files: &[File], errors: &mut Vec<Error>) {
        for file in files {
            for item in &file.items {
                let Item::Class { name, span, .. } = item else { continue };
                if self.classes.contains_key(&name.text) || self.is_kind(&name.text) {
                    errors.push(Error { code: "",
                        file: file.feature.clone(),
                        line: span.line,
                        message: format!("'{}' is already a kind; give the class another name", name.text),
                        span: Some((name.span.start, name.span.end)),
                    });
                    continue;
                }
                self.classes.insert(name.text.clone(), ClassInfo { feature: file.feature.clone(), ..Default::default() });
            }
        }
    }

    /// The columns of `class NAME max N { … }`: one block of `max` slots per field and one for `_alive`, kept in
    /// `slots.lock` like a feature list (`uwclass_<feature>_<Class>_<field>`).
    pub(super) fn declare_class(&mut self, name: &Ident, max: &Expr, fields: &[crate::ast::ClassField], span: Span) -> Result<(), Error> {
        let milli = self.const_value(max)?;
        if milli % 1000 != 0 || !(1_000..=4_096_000).contains(&milli) {
            return Err(self.error(max.span(), "a class's `max` is a whole number, 1 to 4096"));
        }
        let max_at = max.span();
        let max = milli / 1000;
        self.list_holder(span)?;
        self.lock_appended_result("troops", LIST_STORE)
            .map_err(|m| self.error(span, &m))?;
        // the class name's length keeps the key one-to-one (`A_b` + `c` and `A` + `b_c` would meet otherwise)
        let prefix = format!("uwclass_{}_{}{}", self.here(), name.text.len(), name.text);
        let lock = |field: &str| format!("{prefix}_{field}");
        // the rows every column lays out: kept from an earlier build (saved rows never move), else room to grow
        let alive_key = lock("_alive");
        let locked = match (self.lock.get("troop", &alive_key), self.lock.get(&format!("{LIST_END_LOCK}troop"), &alive_key)) {
            (Some(base), Some(end)) if end > base => Some(end - base),
            _ => None,
        };
        let reserved = match locked {
            Some(reserved) if max > reserved => {
                // E0308 (E8_CLASS_GREW): the code rides on the Error's `code` field (the build
                // prints `error[E0308]`), never as a text prefix in the message.
                return Err(self.error_coded(
                    crate::error::E8_CLASS_GREW,
                    max_at,
                    &format!(
                        "class {} grows past the {reserved} rows already saved for it in slots.lock (max {max} > {reserved})\n\
                         keep 'max' at {reserved} or less, or give the bigger class a new name",
                        name.text
                    ),
                ))
            }
            Some(reserved) => reserved,
            None => (max as u64).next_power_of_two().min(4096) as i64,
        };
        let mut infos = Vec::with_capacity(fields.len());
        for field in fields {
            if matches!(field.name.text.as_str(), "free" | "_alive") {
                return Err(self.error(field.name.span, &format!("'{}' is the class's own word; name the field otherwise", field.name.text)));
            }
            if infos.iter().any(|f: &ClassFieldInfo| f.name == field.name.text) {
                return Err(self.error(field.name.span, &format!("'{}' is declared twice in class {}", field.name.text, name.text)));
            }
            let ty = field.ty.as_ref().map(|t| t.text.as_str());
            if ty == Some("pos") {
                if let Some(default) = &field.default {
                    return Err(self.error(
                        default.span(),
                        "a pos field starts at (0, 0, 0); give it a place in the constructor (`Camp(home = a.position)`)",
                    ));
                }
                let mut bases = [0; 4];
                for (base, column) in bases.iter_mut().zip(POS_COLUMNS) {
                    let column = lock(&format!("{}__{column}", field.name.text));
                    self.class_columns.insert(column.clone());
                    *base = self.list_block("troop", &column, reserved, field.span, false)?;
                }
                // W0301 (W1_SAVED_POS, DIL_V1 §4): canonical long token only in the message below — no
                // short parenthetical (W7-11 K4); a kept position keeps only its turn around z
                self.item_warnings.push(Error { code: "",
                    file: self.feature.clone(),
                    line: field.span.line,
                    message: format!(
                        "W0301: `{}.{}: pos` keeps x, y, z and the turn around z only (a tilt is not saved)",
                        name.text, field.name.text
                    ),
                    span: Some((field.span.start, field.span.end)),
                });
                infos.push(ClassFieldInfo {
                    name: field.name.text.clone(),
                    kind: None,
                    default: None,
                    base: bases[0],
                    pos: Some(bases),
                    text: None,
                    list: None,
                    list_text: None,
                });
                continue;
            }
            if ty == Some("text") {
                if let Some(default) = &field.default {
                    return Err(self.error(default.span(), "a text field starts empty; give it words in the constructor (`Camp(name = \"…\")`)"));
                }
                let id = format!("uwtext_{}_{}{}_{}", self.here(), name.text.len(), name.text, field.name.text);
                let run = self.text_run(&id, reserved, field.span)?;
                infos.push(ClassFieldInfo { name: field.name.text.clone(), kind: None, default: None, base: 0, pos: None, text: Some(run), list: None, list_text: None });
                continue;
            }
            if ty == Some("list") {
                let Some(size) = &field.size else {
                    return Err(self.error(field.span, "a list field needs its number of elements: `items: list[4]`"));
                };
                let n = self.const_value(size)?;
                if n % 1000 != 0 || !(1_000..=4_096_000).contains(&n) {
                    return Err(self.error(size.span(), "a list has a whole number of elements, 1 to 4096"));
                }
                let n = n / 1000;
                if field.of.as_ref().is_some_and(|of| of.text == "text") {
                    // B2.4k: `log: list[N] of text` — one hidden troop per element of every reserved row,
                    // flat (row `r`, element `i` is element `r * N + i` of the run)
                    if field.default.is_some() {
                        return Err(self.error(field.span, "a list of texts starts with every text empty; set them with `c.items[i] = \"…\"`"));
                    }
                    let id = format!("uwtext_{}_{}{}_{}__list", self.here(), name.text.len(), name.text, field.name.text);
                    // a saved row is `n` texts wide: another width would read the next row's texts
                    let mut laid = 0;
                    while self.lock.get(&format!("{APPENDED_LOCK}troops"), &format!("{id}_{laid}")).is_some() {
                        laid += 1;
                    }
                    if laid > 0 && laid != reserved * n {
                        return Err(self.error(
                            field.span,
                            &format!(
                                "list field '{}' was laid out {} texts wide in slots.lock; saved rows would shift with {n}: keep its size, or give the field a new name",
                                field.name.text,
                                laid / reserved.max(1)
                            ),
                        ));
                    }
                    let run = self.text_run(&id, reserved * n, field.span)?;
                    infos.push(ClassFieldInfo { name: field.name.text.clone(), kind: None, default: None, base: 0, pos: None, text: None, list: Some(n), list_text: Some(run) });
                    continue;
                }
                let kind = match &field.of {
                    None => None,
                    Some(of) if of.text == "number" || of.text == "bool" => None,
                    Some(of) if self.is_kind(&of.text) => Some(of.text.clone()),
                    Some(of) => {
                        return Err(self.error(
                            of.span,
                            &format!("a list field holds numbers or objects (`list[4] of troop`); '{}' is not one (one level only)", of.text),
                        ))
                    }
                };
                if field.default.is_some() {
                    return Err(self.error(field.span, "a list field starts with every element 0; set elements with `c.items[i] = v`"));
                }
                // a saved row is `n` slots wide: another width would read the next row's elements
                let column = lock(&field.name.text);
                if let (Some(base), Some(end)) = (self.lock.get("troop", &column), self.lock.get(&format!("{LIST_END_LOCK}troop"), &column)) {
                    if end - base != reserved * n {
                        return Err(self.error(
                            field.span,
                            &format!(
                                "list field '{}' was laid out {} elements wide in slots.lock; saved rows would shift with {n}:                                  keep its size, or give the field a new name",
                                field.name.text,
                                (end - base) / reserved.max(1)
                            ),
                        ));
                    }
                }
                self.class_columns.insert(column.clone());
                let base = self.list_block("troop", &column, reserved * n, field.span, false)?;
                infos.push(ClassFieldInfo { name: field.name.text.clone(), kind, default: None, base, pos: None, text: None, list: Some(n), list_text: None });
                continue;
            }
            if field.size.is_some() {
                return Err(self.error(field.span, "only a `list` has a size in `[ ]`"));
            }
            let kind = match ty {
                None | Some("number") | Some("bool") => None,
                Some(t) if self.is_kind(t) => Some(t.to_owned()),
                Some(t) => {
                    return Err(self.error(field.span, &format!("'{t}' is not a type (number, bool, pos, troop, a class, …)")))
                }
            };
            if let Some(default) = &field.default {
                if !is_plain_value(default) {
                    return Err(self.error(default.span(), "a field's start value is a plain value (`0`, `0.5`, `true`)"));
                }
                if kind.is_some() {
                    return Err(self.error(default.span(), "an object field starts empty (`none`); set it in the constructor"));
                }
            }
            self.class_columns.insert(lock(&field.name.text));
            let base = self.list_block("troop", &lock(&field.name.text), reserved, field.span, false)?;
            infos.push(ClassFieldInfo { name: field.name.text.clone(), kind, default: field.default.clone(), base, pos: None, text: None, list: None, list_text: None });
        }
        // `home__x` next to `home: pos` would share a column key with one of `home`'s four numbers
        for info in infos.iter().filter(|f| f.pos.is_none()) {
            if let Some((base, column)) = info.name.rsplit_once("__") {
                if POS_COLUMNS.contains(&column) && infos.iter().any(|f| f.pos.is_some() && f.name == base) {
                    return Err(self.error(
                        span,
                        &format!("'{}' is the name of one of the numbers `{base}: pos` is kept as: pick another name", info.name),
                    ));
                }
            }
        }
        self.class_columns.insert(alive_key.clone());
        let alive = self.list_block("troop", &alive_key, reserved, span, false)?;
        let info = self.classes.entry(name.text.clone()).or_default();
        info.max = max;
        info.reserved = reserved;
        info.fields = infos;
        info.alive = alive;
        Ok(())
    }

    /// The class an expression's value belongs to, if it is a class instance.
    pub(super) fn class_of(&self, e: &Expr) -> Option<String> {
        self.expr_kind(e).filter(|kind| self.classes.contains_key(kind))
    }

    /// `c.nights` (or `self.owner`): (class, field index, the instance's path).
    pub(super) fn class_field(&self, parts: &[String], span: Span) -> Option<(String, usize, Path)> {
        let (field, object) = parts.split_last()?;
        if object.is_empty() {
            return None;
        }
        let object = Path { parts: object.iter().map(|p| Ident { text: p.clone(), span }).collect(), span };
        let class = self.class_of(&Expr::Path(object.clone()))?;
        let index = self.classes[&class].fields.iter().position(|f| &f.name == field)?;
        Some((class, index, object))
    }

    /// `c.items` when `items` is a `list[N]` field: the row's `N` slots, or an empty list (length 0, so every index
    /// is outside) when `c` is `none`.
    pub(super) fn class_list(&mut self, path: &Path, parts: &[String]) -> Result<Option<(ListRef, String, Arg)>, Error> {
        let span = path.span;
        let Some((class, index, object)) = self.class_field(parts, span) else { return Ok(None) };
        let info = self.classes[&class].clone();
        let field = &info.fields[index];
        let Some(n) = field.list else { return Ok(None) };
        let row = self.expr(&Expr::Path(object))?;
        let holder = self.list_holder(span)?;
        let base = self.temp();
        let len = self.temp();
        self.emit("assign", vec![len.clone(), Arg::Int(0)], span)?;
        self.emit("assign", vec![base.clone(), Arg::Int(field.base)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![row.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("assign", vec![len.clone(), Arg::Int(n)], span)?;
        self.emit("store_mul", vec![base.clone(), row.clone(), Arg::Int(n)], span)?;
        self.emit("val_add", vec![base.clone(), Arg::Int(field.base)], span)?;
        // the field a list is reached through says it once, however many elements are read or written
        self.debug_free(&class, index, &row, &holder, "accessed", span)?;
        self.emit("try_end", Vec::new(), span)?;
        Ok(Some((ListRef { base, len, size: Some(n) }, "troop".to_owned(), holder)))
    }

    /// `c.log` when `log` is a `list[N] of text` field (B2.4k): (class, field index, the run, `N`, the
    /// instance's path). The flat element of row `r`, element `i` is `r * N + i` in the run.
    pub(super) fn class_text_list(&self, parts: &[String], span: Span) -> Option<(String, usize, super::text_runs::TextRun, i64, Path)> {
        let (class, index, object) = self.class_field(parts, span)?;
        let field = &self.classes[&class].fields[index];
        let run = field.list_text.clone()?;
        Some((class, index, run, field.list?, object))
    }

    /// The flat element (`row * N + i`) of element `index` of the instance `object` in a list of texts:
    /// -1 when the instance is `none` or (for a written index) outside `0..N`, so a read gives an empty
    /// text and a write is skipped; a constant index outside is a compile error, like every list's.
    fn class_text_flat(&mut self, class: &str, fidx: usize, n: i64, object: &Path, index: &Expr, span: Span) -> Result<Arg, Error> {
        if let Expr::Unary { neg: true, not: false, expr, .. } = index {
            if matches!(**expr, Expr::Number { .. } | Expr::Percent { .. }) {
                return Err(self.error(span, "an index counts from 0: a negative index is outside every list"));
            }
        }
        let whole = match index {
            Expr::Number { milli, .. } => {
                if milli % 1000 != 0 || *milli < 0 {
                    return Err(self.error(span, &format!("index {} is not a whole number from 0", record_milli(*milli))));
                }
                if milli / 1000 >= n {
                    return Err(self.error(span, &format!("index {} is outside the list (0 to {})", milli / 1000, n - 1)));
                }
                Arg::Int(milli / 1000)
            }
            _ => {
                let value = self.expr(index)?;
                self.to_engine(value, span)?
            }
        };
        let held = self.expr(&Expr::Path(object.clone()))?;
        let row = self.temp();
        self.emit("assign", vec![row.clone(), held], span)?;
        let max = self.classes[class].max;
        let holder = self.list_holder(span)?;
        let flat = self.temp();
        self.emit("assign", vec![flat.clone(), Arg::Int(-1)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![row.clone(), Arg::Int(0), Arg::Int(max)], span)?;
        self.debug_free(class, fidx, &row, &holder, "accessed", span)?;
        // a written index is checked here; a constant one was refused above
        let dynamic = !matches!(whole, Arg::Int(_));
        if dynamic {
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("is_between", vec![whole.clone(), Arg::Int(0), Arg::Int(n)], span)?;
        }
        self.emit("store_mul", vec![flat.clone(), row, Arg::Int(n)], span)?;
        self.emit("val_add", vec![flat.clone(), whole], span)?;
        if dynamic {
            self.emit("try_end", Vec::new(), span)?;
        }
        self.emit("try_end", Vec::new(), span)?;
        Ok(flat)
    }

    /// `c.log[i]` when `log` is a list of texts (B2.4k): the element's text, empty on `none`/outside.
    pub(super) fn class_text_value(&mut self, parts: &[String], index: &Expr, span: Span) -> Result<Option<Arg>, Error> {
        let Some((class, fidx, run, n, object)) = self.class_text_list(parts, span) else { return Ok(None) };
        let flat = self.class_text_flat(&class, fidx, n, &object, index, span)?;
        self.text_run_read(&run, Ok(flat), span).map(Some)
    }

    /// `c.log[i] = "…"` / `+=` when `log` is a list of texts (B2.4k).
    pub(super) fn class_text_set(&mut self, parts: &[String], index: &Expr, op: AssignOp, value: &Expr, span: Span) -> Result<Option<()>, Error> {
        let Some((class, fidx, run, n, object)) = self.class_text_list(parts, span) else { return Ok(None) };
        let flat = self.class_text_flat(&class, fidx, n, &object, index, span)?;
        self.with_text_element(&run, Ok(flat), span, |ctx, troop| ctx.assign_text(troop, op, value, span))?;
        Ok(Some(()))
    }

    /// Reads a field of instance `object` (0 when the instance is `none` or out of range).
    pub(super) fn class_get(&mut self, class: &str, index: usize, object: Arg, span: Span) -> Result<Arg, Error> {
        let field = self.classes[class].fields[index].clone();
        if let Some(run) = &field.text {
            // an empty text on `none`
            let row = self.temp();
            self.emit("assign", vec![row.clone(), object], span)?;
            // the run covers every reserved row: only the row guard tells a free instance from a live one
            self.debug_field(class, index, &row, "read", "read as an empty text", span)?;
            return self.text_run_read(run, Ok(row), span);
        }
        if field.list.is_some() {
            return Err(self.error(span, &format!("'{class}.{}' is a list: use its elements (`c.{0}[i]`)", field.name)));
        }
        if self.classes[class].fields[index].pos.is_some() {
            let name = format!("{}.{}", class, self.classes[class].fields[index].name);
            return Err(self.pos_as_number(&name, span));
        }
        let base = self.classes[class].fields[index].base;
        self.class_read(class, index, base, object, span)
    }

    /// Reads the column that starts at `base` for instance `object` (an object field gives `none` on `none`, so
    /// `n.next.next.x = 1` writes nowhere; a number gives 0).
    fn class_read(&mut self, class: &str, index: usize, base: i64, object: Arg, span: Span) -> Result<Arg, Error> {
        self.class_read_note(class, index, base, object, Some("read as 0"), span)
    }

    /// [`Ctx::class_read`] with a say in whether `--debug` adds its lines here (`None`: not at all; `Some(w)`: the
    /// free-instance note, and `w` for the `none` one). The four columns of a `pos` field are one value, so only the
    /// first column speaks: the other three would repeat it.
    fn class_read_note(&mut self, class: &str, index: usize, base: i64, object: Arg, note: Option<&str>, span: Span) -> Result<Arg, Error> {
        let info = self.classes[class].clone();
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        let dest = self.temp();
        let empty = if info.fields[index].kind.is_some() { -1 } else { 0 };
        self.emit("assign", vec![dest.clone(), Arg::Int(empty)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("store_add", vec![slot.clone(), object.clone(), Arg::Int(base)], span)?;
        self.emit("troop_get_slot", vec![dest.clone(), holder.clone(), slot], span)?;
        if let Some(none_what) = note {
            self.debug_free(class, index, &object, &holder, "read", span)?;
            self.debug_none(class, index, none_what, span)?;
        }
        self.emit("try_end", Vec::new(), span)?;
        Ok(dest)
    }

    /// `c.home` when `home` is a `pos` field: (class, field index, the instance's path).
    pub(super) fn class_pos(&self, parts: &[String], span: Span) -> Option<(String, usize, Path)> {
        self.class_field(parts, span).filter(|(class, index, _)| self.classes[class].fields[*index].pos.is_some())
    }

    /// `c.home` read as a position: its four columns built again in a fresh position register ((0, 0, 0) on
    /// `none`).
    pub(super) fn class_pos_value(&mut self, class: &str, index: usize, object: &Path, span: Span) -> Result<Arg, Error> {
        let bases = self
            .classes[class]
            .fields[index]
            .pos
            .ok_or_else(|| self.error(span, "internal: a pos field without its bases (planner mismatch)"))?;
        let object = self.expr(&Expr::Path(object.clone()))?;
        let mut numbers = Vec::with_capacity(4);
        // the four columns are one value: the first one carries the field's note, the rest stay quiet (`none` reads
        // as (0, 0, 0), like an object's `pos` field)
        for (column, base) in bases.into_iter().enumerate() {
            let note = (column == 0).then_some("read as (0, 0, 0)");
            numbers.push(self.class_read_note(class, index, base, object.clone(), note, span)?);
        }
        self.pos_from_numbers(numbers, span)
    }

    /// `c.home.x`: the number a `pos` field keeps for that axis, as it is.
    pub(super) fn class_pos_axis(&mut self, parts: &[String], span: Span) -> Result<Option<Arg>, Error> {
        let Some((axis, prefix)) = parts.split_last() else { return Ok(None) };
        let Some(column) = ["x", "y", "z"].iter().position(|a| a == axis) else { return Ok(None) };
        let Some((class, index, object)) = self.class_pos(prefix, span) else { return Ok(None) };
        let base = self.classes[&class].fields[index]
            .pos
            .ok_or_else(|| self.error(span, "internal: a pos field without its bases (planner mismatch)"))?[column];
        let object = self.expr(&Expr::Path(object))?;
        self.class_read(&class, index, base, object, span).map(Some)
    }

    /// `c.home = p`: the position's four numbers into the row's four columns (only `=`; nothing on `none`).
    fn class_pos_set(&mut self, class: &str, index: usize, object: &Path, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let what = format!("'{}.{}'", class, self.classes[class].fields[index].name);
        if op != AssignOp::Set {
            return Err(self.error(span, &format!("{what} is a pos: it only takes `=`")));
        }
        if !self.is_position_expr(value) {
            return Err(self.not_a_pos(&what, value));
        }
        let info = self.classes[class].clone();
        let bases = info
            .fields[index]
            .pos
            .ok_or_else(|| self.error(span, "internal: a pos field without its bases (planner mismatch)"))?;
        // the row is copied first: working out the value (a `-> pos` call) may change the variable holding it
        let held = self.expr(&Expr::Path(object.clone()))?;
        let object = self.temp();
        self.emit("assign", vec![object.clone(), held], span)?;
        let pos = self.position_value(value, span)?;
        let numbers = [self.temp(), self.temp(), self.temp(), self.temp()];
        self.pos_to_numbers(pos, &numbers, span)?;
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        // one note for the field: the four columns are one value
        self.debug_free(class, index, &object, &holder, "written", span)?;
        for (base, number) in bases.into_iter().zip(numbers) {
            self.emit("store_add", vec![slot.clone(), object.clone(), Arg::Int(base)], span)?;
            self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), number], span)?;
        }
        self.debug_none(class, index, "not written", span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// `c.nights = v` (and `+=` …); nothing happens on `none`.
    pub(super) fn class_set(&mut self, class: &str, index: usize, object: &Path, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        if self.classes[class].fields[index].pos.is_some() {
            return self.class_pos_set(class, index, object, op, value, span);
        }
        let field = self.classes[class].fields[index].clone();
        if field.list.is_some() {
            return Err(self.error(span, &format!("'{class}.{}' is a list: set its elements (`c.{0}[i] = v`)", field.name)));
        }
        if let Some(run) = &field.text {
            // nothing happens on `none` (the row is outside the run)
            let held = self.expr(&Expr::Path(object.clone()))?;
            let row = self.temp();
            self.emit("assign", vec![row.clone(), held], span)?;
            self.debug_field(class, index, &row, "written", "not written", span)?;
            return self.with_text_element(run, Ok(row), span, |ctx, troop| ctx.assign_text(troop, op, value, span));
        }
        let info = self.classes[class].clone();
        let object = self.expr(&Expr::Path(object.clone()))?;
        let value = self.expr(value)?;
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        let target = self.temp();
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("store_add", vec![slot.clone(), object.clone(), Arg::Int(info.fields[index].base)], span)?;
        self.debug_free(class, index, &object, &holder, "written", span)?;
        if op != AssignOp::Set {
            self.emit("troop_get_slot", vec![target.clone(), holder.clone(), slot.clone()], span)?;
        }
        self.emit_compound(&target, op, value, span)?;
        self.emit("troop_set_slot", vec![holder, slot, target], span)?;
        self.debug_none(class, index, "not written", span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// `uw build --debug` (B1.3): a class field used through `none` (or a row past `max`) says so in game.
    fn debug_none(&mut self, class: &str, index: usize, what: &str, span: Span) -> Result<(), Error> {
        if !self.debug {
            return Ok(());
        }
        let place = if self.path.is_empty() { self.file.clone() } else { self.path.clone() };
        let field = self.classes[class].fields[index].name.clone();
        self.emit("else_try", Vec::new(), span)?;
        let text = format!("@[uw {place}:{}] {class}.{field} on none: {what}", span.line);
        self.emit("display_message", vec![Arg::Text(text)], span)
    }

    /// `uw build --debug` (C3.2): a field of a row that is free (`c.free()` was called, or never taken) says so in
    /// game; the access still goes through (a free row keeps its values).
    fn debug_free(&mut self, class: &str, index: usize, object: &Arg, holder: &Arg, what: &str, span: Span) -> Result<(), Error> {
        if !self.debug {
            return Ok(());
        }
        let alive = self.classes[class].alive;
        let place = if self.path.is_empty() { self.file.clone() } else { self.path.clone() };
        let field = self.classes[class].fields[index].name.clone();
        let at = self.temp();
        let taken = self.temp();
        self.emit("store_add", vec![at.clone(), object.clone(), Arg::Int(alive)], span)?;
        self.emit("troop_get_slot", vec![taken.clone(), holder.clone(), at], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("eq", vec![taken, Arg::Int(0)], span)?;
        let text = format!("@[uw {place}:{}] {class}.{field} {what} on a free instance (freed, or never taken)", span.line);
        self.emit("display_message", vec![Arg::Text(text)], span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// `uw build --debug` (C3.3): one note for a field whose row is `object`, whether the row is free (still holding
    /// its values) or `none`/past `max`. A text field reaches its hidden troop through the run, not through a column,
    /// so this is the guard its row gets; its two branches also stand in for the `else_try` of the value's own
    /// `try_begin` (the caller adds neither).
    fn debug_field(&mut self, class: &str, index: usize, object: &Arg, what: &str, none_what: &str, span: Span) -> Result<(), Error> {
        if !self.debug {
            return Ok(());
        }
        let holder = self.list_holder(span)?;
        let max = self.classes[class].max;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(max)], span)?;
        self.debug_free(class, index, object, &holder, what, span)?;
        self.debug_none(class, index, none_what, span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// `Camp(place = …, nights = 2)`: the first free row, its fields set (written ones, else their start value,
    /// else 0); `none` (-1) when every row is taken.
    pub(super) fn class_new(&mut self, class: &str, call: &Call) -> Result<Arg, Error> {
        let info = self.classes[class].clone();
        let span = call.span;
        let mut given: Vec<Option<&Expr>> = vec![None; info.fields.len()];
        for (i, arg) in call.args.iter().enumerate() {
            let at = match call.names.get(i).cloned().flatten() {
                Some(name) => info.fields.iter().position(|f| f.name == name.text).ok_or_else(|| {
                    let names: Vec<&str> = info.fields.iter().map(|f| f.name.as_str()).collect();
                    self.error(name.span, &format!("class {class} has no field '{}' (it has: {})", name.text, names.join(", ")))
                })?,
                None if i < info.fields.len() => i,
                None => return Err(self.error(arg.span(), &format!("class {class} has {} field(s)", info.fields.len()))),
            };
            if given[at].replace(arg).is_some() {
                return Err(self.error(arg.span(), &format!("'{}' is given twice", info.fields[at].name)));
            }
        }
        // the first free row is taken before the values are worked out: each text value goes into its row's text
        // troop as soon as it is made, so a later value (a call that returns text in the same string register,
        // or runs code reusing the registers) cannot overwrite it first
        let holder = self.list_holder(span)?;
        let dest = self.temp();
        let row = self.temp();
        let slot = self.temp();
        let taken = self.temp();
        self.emit("assign", vec![dest.clone(), Arg::Int(-1)], span)?;
        self.emit("try_for_range", vec![row.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        // a failing test ends this turn of the loop: rows after the first free one are left alone
        self.emit("eq", vec![dest.clone(), Arg::Int(-1)], span)?;
        self.emit("store_add", vec![slot.clone(), row.clone(), Arg::Int(info.alive)], span)?;
        self.emit("troop_get_slot", vec![taken.clone(), holder.clone(), slot.clone()], span)?;
        self.emit("eq", vec![taken, Arg::Int(0)], span)?;
        // 2 = reserved while the values are worked out: no other constructor takes it (it looks for 0) and
        // `for k in Camp` (which looks for 1) does not see a half-made row, so a value's code cannot free it
        self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), Arg::Int(ROW_RESERVED)], span)?;
        self.emit("assign", vec![dest.clone(), row.clone()], span)?;
        self.emit("try_end", Vec::new(), span)?;
        // every value is worked out once, in order, whether or not a row was free
        let (values, empty_texts) = self.class_new_values(class, &info, &given, &dest, span)?;
        if !empty_texts.is_empty() {
            // every text field not given starts empty: one cleared register serves them all
            let reg = self.str_reg(span)?;
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("ge", vec![dest.clone(), Arg::Int(0)], span)?;
            self.emit("str_clear", vec![reg.clone()], span)?;
            for run in empty_texts {
                let troop = self.text_element_troop(&run, dest.clone(), span)?;
                self.troop_name_steps(troop, reg.clone(), true, span)?;
            }
            self.emit("try_end", Vec::new(), span)?;
        }
        // a row taken again starts with every text of its text lists empty (B2.4k)
        for field in info.fields.iter().filter(|field| field.list_text.is_some()) {
            let run = field
                .list_text
                .clone()
                .ok_or_else(|| self.error(span, "internal: a text-list field without its run (planner mismatch)"))?;
            let n = field
                .list
                .ok_or_else(|| self.error(span, "internal: a text-list field without its length (planner mismatch)"))?;
            let reg = self.str_reg(span)?;
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("ge", vec![dest.clone(), Arg::Int(0)], span)?;
            self.emit("str_clear", vec![reg.clone()], span)?;
            let k = self.temp();
            let flat = self.temp();
            self.emit("try_for_range", vec![k.clone(), Arg::Int(0), Arg::Int(n)], span)?;
            self.emit("store_mul", vec![flat.clone(), dest.clone(), Arg::Int(n)], span)?;
            self.emit("val_add", vec![flat.clone(), k], span)?;
            let troop = self.text_element_troop(&run, flat, span)?;
            self.troop_name_steps(troop, reg, true, span)?;
            self.emit("try_end", Vec::new(), span)?;
            self.emit("try_end", Vec::new(), span)?;
        }
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("ge", vec![dest.clone(), Arg::Int(0)], span)?;
        // the row is whole: it is live from now on
        self.emit("store_add", vec![slot.clone(), dest.clone(), Arg::Int(info.alive)], span)?;
        self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), Arg::Int(1)], span)?;
        let bases = info
            .fields
            .iter()
            .filter(|field| field.text.is_none() && field.list.is_none())
            .flat_map(|field| field.pos.map_or_else(|| vec![field.base], |b| b.to_vec()));
        for (base, value) in bases.zip(values) {
            self.emit("store_add", vec![slot.clone(), dest.clone(), Arg::Int(base)], span)?;
            self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), value], span)?;
        }
        // a row taken again starts with every list element 0 (a list of texts is cleared below instead)
        for field in info.fields.iter().filter(|field| field.list.is_some() && field.list_text.is_none()) {
            let n = field.list.ok_or_else(|| self.error(span, "internal: a list field without its length (planner mismatch)"))?;
            let first = self.temp();
            let k = self.temp();
            let at = self.temp();
            self.emit("store_mul", vec![first.clone(), dest.clone(), Arg::Int(n)], span)?;
            self.emit("val_add", vec![first.clone(), Arg::Int(field.base)], span)?;
            self.emit("try_for_range", vec![k.clone(), Arg::Int(0), Arg::Int(n)], span)?;
            self.emit("store_add", vec![at.clone(), first, k], span)?;
            self.emit("troop_set_slot", vec![holder.clone(), at, Arg::Int(0)], span)?;
            self.emit("try_end", Vec::new(), span)?;
        }
        self.emit("try_end", Vec::new(), span)?;
        if self.debug {
            let place = if self.path.is_empty() { self.file.clone() } else { self.path.clone() };
            self.emit("try_begin", Vec::new(), span)?;
            self.emit("eq", vec![dest.clone(), Arg::Int(-1)], span)?;
            let text = format!("@[uw {place}:{}] {class}(...): no free row (max {}), gives none", span.line, info.max);
            self.emit("display_message", vec![Arg::Text(text)], span)?;
            self.emit("try_end", Vec::new(), span)?;
        }
        Ok(dest)
    }

    /// The constructor's values (number/object/pos slots, held in locals); each given text is stored into the
    /// row `dest` right away (when a row was free). Returns the values and the text fields not given.
    fn class_new_values(
        &mut self,
        class: &str,
        info: &ClassInfo,
        given: &[Option<&Expr>],
        dest: &Arg,
        span: Span,
    ) -> Result<(Vec<Arg>, Vec<super::text_runs::TextRun>), Error> {
        let mut values = Vec::with_capacity(info.fields.len());
        let mut empty_texts = Vec::new();
        for (field, value) in info.fields.iter().zip(given) {
            if field.list.is_some() {
                if let Some(value) = value {
                    let starts = if field.list_text.is_some() { "it starts with every text empty" } else { "it starts with every element 0" };
                    return Err(self.error(value.span(), &format!("'{}' is a list: {starts}", field.name)));
                }
                continue;
            }
            if let Some(run) = &field.text {
                let Some(value) = value else {
                    empty_texts.push(run.clone());
                    continue;
                };
                let arg = self.expr(value)?;
                let reg = self.text_reg(arg, span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("ge", vec![dest.clone(), Arg::Int(0)], span)?;
                let troop = self.text_element_troop(run, dest.clone(), span)?;
                self.troop_name_steps(troop, reg, true, span)?;
                self.emit("try_end", Vec::new(), span)?;
                continue;
            }
            if field.pos.is_some() {
                // a `pos` field: four numbers, (0, 0, 0) when none is given
                match value {
                    Some(value) => {
                        if !self.is_position_expr(value) {
                            return Err(self.not_a_pos(&format!("'{class}.{}'", field.name), value));
                        }
                        let pos = self.position_value(value, span)?;
                        let numbers = [self.temp(), self.temp(), self.temp(), self.temp()];
                        self.pos_to_numbers(pos, &numbers, span)?;
                        values.extend(numbers);
                    }
                    None => values.extend([Arg::Int(0), Arg::Int(0), Arg::Int(0), Arg::Int(0)]),
                }
                continue;
            }
            let arg = match (value, &field.default) {
                (Some(value), _) => self.expr(value)?,
                (None, Some(default)) => self.expr(default)?,
                (None, None) if field.kind.is_some() => Arg::Int(-1),
                (None, None) => Arg::Int(0),
            };
            let held = self.temp();
            self.emit("assign", vec![held.clone(), arg], span)?;
            values.push(held);
        }
        Ok((values, empty_texts))
    }

    /// `c.free()`: the row is free again (its fields keep their values until the row is taken).
    pub(super) fn class_free(&mut self, class: &str, object: &Path, span: Span) -> Result<(), Error> {
        let info = self.classes[class].clone();
        let object = self.expr(&Expr::Path(object.clone()))?;
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("store_add", vec![slot.clone(), object, Arg::Int(info.alive)], span)?;
        // only a live row: a row a constructor holds (reserved) is never given away under it
        let alive = self.temp();
        self.emit("troop_get_slot", vec![alive.clone(), holder.clone(), slot.clone()], span)?;
        self.emit("eq", vec![alive, Arg::Int(1)], span)?;
        self.emit("troop_set_slot", vec![holder, slot, Arg::Int(0)], span)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// `for k in Camp`: every taken row, in order; `k` is the instance.
    pub(super) fn class_for_head(&mut self, class: &str, local: &str, span: Span, end: Option<&str>) -> Result<Option<String>, Error> {
        let info = self.classes[class].clone();
        let holder = self.list_holder(span)?;
        let counter = format!("{local}_n");
        let hi = self.loop_bound(Arg::Int(info.max), end, span)?;
        self.emit("try_for_range", vec![Arg::Local(counter.clone()), Arg::Int(0), hi], span)?;
        let slot = self.temp();
        let taken = self.temp();
        self.emit("store_add", vec![slot.clone(), Arg::Local(counter.clone()), Arg::Int(info.alive)], span)?;
        self.emit("troop_get_slot", vec![taken.clone(), holder, slot], span)?;
        self.emit("eq", vec![taken, Arg::Int(1)], span)?;
        self.emit("assign", vec![Arg::Local(local.to_owned()), Arg::Local(counter.clone())], span)?;
        Ok(end.map(|_| counter))
    }

    /// `c.rest(x)` → `Camp__rest(c, x)` (the method the parser wrote out next to the class).
    pub(super) fn method_call(&self, call: &Call) -> Option<Call> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let (method, object) = parts.split_last()?;
        if object.is_empty() || method == "free" {
            return None;
        }
        let span = call.span;
        let object = Path { parts: call.callee.parts[..object.len()].to_vec(), span };
        let class = self.class_of(&Expr::Path(object.clone()))?;
        let feature = self.classes[&class].feature.clone();
        // only a method the class has: anything else (`c.nights`, a typo) is left to the usual words
        if !self.fns.contains_key(&(feature.clone(), format!("{class}__{method}"))) {
            return None;
        }
        let name = Ident { text: format!("{class}__{method}"), span };
        let callee = if feature == self.feature {
            Path { parts: vec![name], span }
        } else {
            Path { parts: vec![Ident { text: feature, span }, name], span }
        };
        let mut args = vec![Expr::Path(object)];
        args.extend(call.args.iter().cloned());
        let mut names = vec![None];
        names.extend(call.names.iter().cloned());
        Some(Call { callee, args, names, span })
    }

    /// `t.loyalty(x)` → `loyalty(t, x)` (C4.1 UFCS): a `fn` whose first typed parameter is the
    /// subject's kind becomes that kind's method, called on a value of the kind. The subject is a
    /// path whose kind the compiler knows (`expr_kind`): a typed local or parameter (`t`), a kit
    /// thing (`troop.player`) or a value of that kind. A kit word on the kind already errors at
    /// the declaration (K7, in `declare.rs`), so a matching call never means two things. Only a
    /// real `fn` counts (an event's parameters live in `fn_params` too, but not in `fns`). This
    /// feature's own method wins; with none here, a single method in another feature is used
    /// (feature-qualified, like `method_call`); several would be ambiguous, so the call is left
    /// alone. A direct `feature.fn(..)` call is left alone too — unless its first word is a
    /// local object, in which case the object reading wins, as in `method_call` — which also
    /// stops a rewritten `[feature, fn]` call from resolving a second time.
    pub(super) fn ufcs_call(&self, call: &Call) -> Option<Call> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let (method, object) = parts.split_last()?;
        if object.is_empty() {
            return None;
        }
        let span = call.span;
        let object_path = Path { parts: call.callee.parts[..object.len()].to_vec(), span };
        let kind = self.expr_kind(&Expr::Path(object_path.clone()))?;
        // `c.free()` on a class stays the class's own word (see `call_stmt`)
        if method == "free" && self.classes.contains_key(&kind) {
            return None;
        }
        // a direct `feature.fn(..)`: its first word is no local object, and it names a `fn` as it stands
        if object.len() == 1 && self.local(&object[0]).is_none() && self.user_fn(&parts).is_some() {
            return None;
        }
        let wanted = |key: &(String, String)| {
            key.1 == *method
                && self.fns.contains_key(key)
                && self.fn_params.get(key).is_some_and(|params| {
                    params.kinds.first().and_then(|k| k.as_deref()) == Some(kind.as_str())
                })
        };
        let own = (self.feature.clone(), method.clone());
        let chosen = if wanted(&own) {
            Some(own)
        } else {
            let mut found = self.fn_params.keys().filter(|key| wanted(key));
            match (found.next(), found.next()) {
                (Some(one), None) => Some(one.clone()),
                _ => None,
            }
        }?;
        let feature = chosen.0;
        let name = Ident { text: method.clone(), span };
        let callee = if feature == self.feature {
            Path { parts: vec![name], span }
        } else {
            Path { parts: vec![Ident { text: feature, span }, name], span }
        };
        let mut args = vec![Expr::Path(object_path)];
        args.extend(call.args.iter().cloned());
        let mut names = vec![None];
        names.extend(call.names.iter().cloned());
        Some(Call { callee, args, names, span })
    }
}
