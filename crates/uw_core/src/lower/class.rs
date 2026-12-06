//! `class` (DIL_V1 §8, ROADMAP C3.1–C3.2): a kind of the modder's own. Every field is a column of `max` slots on
//! the hidden list troop (like a feature list), plus a hidden `_alive` column; an instance is its row number (a raw
//! engine number, like an object's id), `none` is -1. `Camp(…)` takes the first free row (or gives `none` when all
//! are taken), `c.free()` gives the row back, `for k in Camp` goes over the live rows, and `c.rest()` calls the
//! method `Camp__rest(c)` the parser wrote out.

use super::*;

/// A declared class: where its columns are.
#[derive(Debug, Clone, Default)]
pub(super) struct ClassInfo {
    pub feature: String,
    pub max: i64,
    pub fields: Vec<ClassFieldInfo>,
    /// First slot of the `_alive` column (1 = the row is taken).
    pub alive: i64,
}

#[derive(Debug, Clone)]
pub(super) struct ClassFieldInfo {
    pub name: String,
    /// The kind of object the field holds (`troop`, another class), `None` for a number or bool.
    pub kind: Option<String>,
    pub default: Option<Expr>,
    /// First slot of the field's column.
    pub base: i64,
}

impl Ctx<'_> {
    /// First pass: every class name is a kind before any function is read (`fn f(c: Camp)`).
    pub(super) fn register_class_names(&mut self, files: &[File], errors: &mut Vec<Error>) {
        for file in files {
            for item in &file.items {
                let Item::Class { name, span, .. } = item else { continue };
                if self.classes.contains_key(&name.text) || self.is_kind(&name.text) {
                    errors.push(Error {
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
        let max = milli / 1000;
        self.list_holder(span)?;
        self.lock_appended("troops", LIST_STORE);
        // the class name's length keeps the key one-to-one (`A_b` + `c` and `A` + `b_c` would meet otherwise)
        let prefix = format!("uwclass_{}_{}{}", self.feature, name.text.len(), name.text);
        let lock = |field: &str| format!("{prefix}_{field}");
        let mut infos = Vec::with_capacity(fields.len());
        for field in fields {
            if matches!(field.name.text.as_str(), "free" | "_alive") {
                return Err(self.error(field.name.span, &format!("'{}' is the class's own word; name the field otherwise", field.name.text)));
            }
            if infos.iter().any(|f: &ClassFieldInfo| f.name == field.name.text) {
                return Err(self.error(field.name.span, &format!("'{}' is declared twice in class {}", field.name.text, name.text)));
            }
            let kind = match field.ty.as_ref().map(|t| t.text.as_str()) {
                None | Some("number") | Some("bool") => None,
                Some(t @ ("text" | "pos")) => {
                    return Err(self.error(
                        field.span,
                        &format!("a {t} field waits for ROADMAP C3.3; keep a number (an index, an id) for now"),
                    ))
                }
                Some(t) if self.is_kind(t) => Some(t.to_owned()),
                Some(t) => return Err(self.error(field.span, &format!("'{t}' is not a type (number, bool, troop, a class, …)"))),
            };
            if let Some(default) = &field.default {
                if !is_plain_value(default) {
                    return Err(self.error(default.span(), "a field's start value is a plain value (`0`, `0.5`, `true`)"));
                }
                if kind.is_some() {
                    return Err(self.error(default.span(), "an object field starts empty (`none`); set it in the constructor"));
                }
            }
            let base = self.list_block("troop", &lock(&field.name.text), max, field.span, false)?;
            infos.push(ClassFieldInfo { name: field.name.text.clone(), kind, default: field.default.clone(), base });
        }
        let alive = self.list_block("troop", &lock("_alive"), max, span, false)?;
        let info = self.classes.entry(name.text.clone()).or_default();
        info.max = max;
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

    /// Reads a field of instance `object` (0 when the instance is `none` or out of range).
    pub(super) fn class_get(&mut self, class: &str, index: usize, object: Arg, span: Span) -> Result<Arg, Error> {
        let info = self.classes[class].clone();
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        let dest = self.temp();
        // on `none`: an object field gives `none` (so `n.next.next.x = 1` writes nowhere), a number 0
        let empty = if info.fields[index].kind.is_some() { -1 } else { 0 };
        self.emit("assign", vec![dest.clone(), Arg::Int(empty)], span)?;
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("store_add", vec![slot.clone(), object.clone(), Arg::Int(info.fields[index].base)], span)?;
        self.emit("troop_get_slot", vec![dest.clone(), holder.clone(), slot], span)?;
        self.debug_free(class, index, &object, &holder, "read", span)?;
        self.debug_none(class, index, "read as 0", span)?;
        self.emit("try_end", Vec::new(), span)?;
        Ok(dest)
    }

    /// `c.nights = v` (and `+=` …); nothing happens on `none`.
    pub(super) fn class_set(&mut self, class: &str, index: usize, object: &Path, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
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
        // every value is worked out once, before the free row is looked for
        let mut values = Vec::with_capacity(info.fields.len());
        for (field, value) in info.fields.iter().zip(&given) {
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
        self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), Arg::Int(1)], span)?;
        self.emit("assign", vec![dest.clone(), row.clone()], span)?;
        for (field, value) in info.fields.iter().zip(values) {
            self.emit("store_add", vec![slot.clone(), row.clone(), Arg::Int(field.base)], span)?;
            self.emit("troop_set_slot", vec![holder.clone(), slot.clone(), value], span)?;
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

    /// `c.free()`: the row is free again (its fields keep their values until the row is taken).
    pub(super) fn class_free(&mut self, class: &str, object: &Path, span: Span) -> Result<(), Error> {
        let info = self.classes[class].clone();
        let object = self.expr(&Expr::Path(object.clone()))?;
        let holder = self.list_holder(span)?;
        let slot = self.temp();
        self.emit("try_begin", Vec::new(), span)?;
        self.emit("is_between", vec![object.clone(), Arg::Int(0), Arg::Int(info.max)], span)?;
        self.emit("store_add", vec![slot.clone(), object, Arg::Int(info.alive)], span)?;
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
}
