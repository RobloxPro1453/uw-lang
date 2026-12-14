//! Positions (`pos`, DIL_V1 §4, ROADMAP B2.6): a place and a facing in a scene.
//!
//! - `let p = agent.position` / `let p = (x, y, z)`: the name is one of the compiler's position registers
//!   (`kit-meta/registers.toml`, never `pos63`); `p.x`, `p.y`, `p.z` read numbers (metres, thousandths).
//! - A `pos` never becomes a number by itself: `n = p` is an error that names `p.x` / `p.y` / `p.z`.
//! - `var home: pos` (a feature variable) is four globals kept in the save: x, y, z (fixed point 1000) and the
//!   turn around z. Written with `position_get_x/y/z` + `position_get_rotation_around_z`; read back with
//!   `init_position` + `position_set_x/y/z` + `position_rotate_z`. Only the turn around z is kept (warning W1).
//! - `fn f(p: pos)`: a `pos` parameter crosses the call as the same four numbers and is built again inside, so
//!   the function has a copy of its own (a change inside never reaches the caller's position).
//! - `fn spot() -> pos`: the answer comes back as the same four numbers in the compiler's own number registers
//!   (`uw_pool`, the tuple channel), copied right after `call_script` and built again in a caller's register.
//! - `var troop.home: pos` (every object of a kind): four object fields `home__x` … `home__rot_z`, a slot each
//!   from `slots.lock`; `t.home` builds a position, `t.home = p` writes the four slots, `t.home.x` reads one (W1).
//!
//! Every operation name is the kit's own (`kit-meta/easy/ops.json`).

use super::*;

/// The four numbers a `pos` is kept as (a feature variable, a parameter): x, y, z and the turn around z.
const COLUMNS: [&str; 4] = ["x", "y", "z", "rot_z"];

impl Ctx<'_> {
    /// `var home: pos`: four feature globals; `var troop.home: pos`: four slots on every object of the kind.
    pub(super) fn declare_pos_var(&mut self, decl: &VarDecl) -> Result<(), Error> {
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a `pos` variable starts at (0, 0, 0); set it in code (`home = a.position`)"));
        }
        if let Some(kind) = &decl.kind {
            return self.declare_pos_field(decl, kind);
        }
        let key = (self.feature.clone(), decl.name.text.clone());
        for column in COLUMNS {
            let hidden = (key.0.clone(), format!("{}__{column}", key.1));
            if self.globals.contains_key(&hidden) || self.global_lists.contains_key(&hidden) {
                return Err(self.error(
                    decl.span,
                    &format!("'{}' would share a global with `var {}`: pick another name", key.1, hidden.1),
                ));
            }
        }
        if self.pos_globals.contains(&key) || self.globals.contains_key(&key) || self.global_lists.contains_key(&key) {
            return Err(self.error(decl.span, &format!("'{}' is declared twice", decl.name.text)));
        }
        self.pos_globals.insert(key);
        // W0301 (W1_SAVED_POS, DIL_V1 §4): canonical long token only in the messages below — no short
        // parenthetical (W7-11 K4), matching the rendered `warning[W0301]` frame; a saved position
        // keeps only its turn around z
        self.item_warnings.push(Error { code: "",
            file: self.feature.clone(),
            line: decl.span.line,
            message: format!(
                "W0301: `var {}: pos` keeps x, y, z and the turn around z only (a tilt is not saved)",
                decl.name.text
            ),
            span: Some((decl.span.start, decl.span.end)),
        });
        Ok(())
    }

    /// `var troop.home: pos`: four object fields (`home__x`, `home__y`, `home__z`, `home__rot_z`), each a slot of
    /// its own taken from `slots.lock` like any other field.
    fn declare_pos_field(&mut self, decl: &VarDecl, kind: &Ident) -> Result<(), Error> {
        if !self.is_kind(&kind.text) {
            return Err(self.error(kind.span, &format!("'{}' is not a kind of object", kind.text)));
        }
        let name = &decl.name.text;
        let key = (kind.text.clone(), name.clone());
        if self.pos_fields.contains(&key)
            || self.fields.contains_key(&key)
            || self.field_lists.contains_key(&key)
        {
            return Err(self.error(decl.span, &format!("field '{}.{name}' is declared twice", kind.text)));
        }
        for column in COLUMNS {
            let hidden = (kind.text.clone(), format!("{name}__{column}"));
            if self.fields.contains_key(&hidden) || self.field_lists.contains_key(&hidden) {
                return Err(self.error(
                    decl.span,
                    &format!("'{}.{name}' would share a slot with `var {}.{}`: pick another name", kind.text, kind.text, hidden.1),
                ));
            }
        }
        let native_top = self.highest_slot(&kind.text);
        for column in COLUMNS {
            let hidden = format!("{name}__{column}");
            let slot = self
                .slot_for_result(&kind.text, &hidden)
                .map_err(|m| self.error(decl.span, &m))?;
            if slot <= native_top {
                return Err(self.error(
                    decl.span,
                    &format!(
                        "field '{}.{hidden}' has slot {slot} in slots.lock, but the kit uses slots up to {native_top} on \
                         every {}: delete its line from slots.lock to give it a free number (old saves lose this value)",
                        kind.text, kind.text
                    ),
                ));
            }
            let field = Field { slot, range: None, file: self.feature.clone(), line: decl.span.line };
            self.fields.insert((kind.text.clone(), hidden), field);
        }
        self.pos_fields.insert(key);
        self.item_warnings.push(Error { code: "",
            file: self.feature.clone(),
            line: decl.span.line,
            message: format!(
                "W0301: `var {}.{name}: pos` keeps x, y, z and the turn around z only (a tilt is not saved)",
                kind.text
            ),
            span: Some((decl.span.start, decl.span.end)),
        });
        Ok(())
    }

    /// The kind of object and the four slots of an object `pos` field that `parts` names (`a.home`).
    pub(super) fn pos_field(&self, parts: &[String]) -> Option<(String, [i64; 4])> {
        let (name, object) = parts.split_last()?;
        if object.is_empty() || self.pos_fields.is_empty() {
            return None;
        }
        let words = self.kind_words(object);
        let kind = words.last()?;
        if !self.pos_fields.contains(&(kind.clone(), name.clone())) {
            return None;
        }
        let mut slots = [0; 4];
        for (slot, column) in slots.iter_mut().zip(COLUMNS) {
            *slot = self.fields.get(&(kind.clone(), format!("{name}__{column}")))?.slot;
        }
        Some((kind.clone(), slots))
    }

    /// An object `pos` field read as a position (`a.home`): its four slots built again in a fresh register.
    pub(super) fn pos_field_value(&mut self, path: &Path, kind: &str, slots: [i64; 4]) -> Result<Arg, Error> {
        let span = path.span;
        let object = self.object_of(path)?;
        let mut numbers = Vec::with_capacity(4);
        for _ in slots {
            numbers.push(self.temp());
        }
        let guarded = self.open_object_guard(&object, None, span)?;
        for (slot, dest) in slots.into_iter().zip(&numbers) {
            self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), object.clone(), Arg::Int(slot)], span)?;
        }
        if guarded {
            // (0, 0, 0) on `none`
            self.emit("else_try", Vec::new(), span)?;
            for dest in &numbers {
                self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
            }
            if self.debug {
                let place = if self.path.is_empty() { self.file.clone() } else { self.path.clone() };
                let text = format!("@[uw {place}:{}] {} on none: read as (0, 0, 0)", span.line, dotted(path));
                self.emit("display_message", vec![Arg::Text(text)], span)?;
            }
            self.emit("try_end", Vec::new(), span)?;
        }
        self.pos_from_numbers(numbers, span)
    }

    /// `a.home.x`: the number an object `pos` field keeps for that axis, as it is.
    pub(super) fn pos_field_axis(&mut self, path: &Path) -> Result<Option<Arg>, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let Some((axis, prefix)) = parts.split_last() else { return Ok(None) };
        let Some(index) = ["x", "y", "z"].iter().position(|a| a == axis) else { return Ok(None) };
        let Some((kind, slots)) = self.pos_field(prefix) else { return Ok(None) };
        let field_path = Path { parts: path.parts[..path.parts.len() - 1].to_vec(), span: path.span };
        let object = self.object_of(&field_path)?;
        self.field_get(&kind, slots[index], object, &dotted(path), path.span).map(Some)
    }

    /// True when `parts` names a function that gives a `pos` (`fn spot() -> pos`).
    pub(super) fn pos_fn(&self, parts: &[String]) -> bool {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return false,
        };
        self.pos_fns.contains(&key)
    }

    /// A call of a `-> pos` function: its four numbers come back in the compiler's own number registers
    /// (`uw_pool`, the tuple channel) and are built again in a fresh position register of the caller's.
    pub(super) fn pos_call_value(&mut self, call: &Call) -> Result<Arg, Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some((script, arity, _)) = self.user_fn(&parts) else {
            return Err(self.error(call.span, "a position is written `(x, y)` or `(x, y, z)`"));
        };
        self.emit_user_call(&parts, &script, arity, call)?;
        let mut numbers = Vec::with_capacity(4);
        for index in 0..COLUMNS.len() {
            // copied right after the call, before anything else can reuse the registers
            let holder = self.temp();
            let reg = self.data.registers.numeric.uw_pool[index] as u8;
            self.emit("assign", vec![holder.clone(), Arg::Reg(reg)], call.span)?;
            numbers.push(holder);
        }
        self.pos_from_numbers(numbers, call.span)
    }

    /// `return p` in a `-> pos` function: the position's four numbers go into the compiler's own registers.
    pub(super) fn return_pos(&mut self, value: Option<&Expr>, span: Span) -> Result<(), Error> {
        let Some(value) = value else {
            return Err(self.error(span, "this function gives a pos: return one (`return a.position`)"));
        };
        if !self.is_position_expr(value) {
            return Err(self.not_a_pos("the answer of this function", value));
        }
        let pos = self.position_value(value, span)?;
        let regs: Vec<Arg> =
            (0..COLUMNS.len()).map(|index| Arg::Reg(self.data.registers.numeric.uw_pool[index] as u8)).collect();
        self.pos_to_numbers(pos, &regs, span)
    }

    /// The (feature, name) of a feature `pos` variable that `parts` names (`home`, `camp.home`).
    pub(super) fn pos_global(&self, parts: &[String]) -> Option<(String, String)> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] if self.local(feature).is_none() => (feature.clone(), name.clone()),
            _ => return None,
        };
        self.pos_globals.contains(&key).then_some(key)
    }

    /// One of the four globals of a feature `pos` variable (`$uw_camp_home__x`).
    fn pos_column(&self, key: &(String, String), column: &str) -> Arg {
        Arg::Global(self.global_for(&key.0, &format!("{}__{column}", key.1)))
    }

    /// `home.x` (a feature `pos` variable's part): the number it keeps, as it is.
    pub(super) fn pos_global_axis(&self, parts: &[String]) -> Option<Arg> {
        let (axis, prefix) = parts.split_last()?;
        if !matches!(axis.as_str(), "x" | "y" | "z") {
            return None;
        }
        let key = self.pos_global(prefix)?;
        Some(self.pos_column(&key, axis))
    }

    /// A feature `pos` variable read as a position: built again in a fresh position register.
    pub(super) fn pos_global_value(&mut self, key: &(String, String), span: Span) -> Result<Arg, Error> {
        let numbers: Vec<Arg> = COLUMNS.iter().map(|c| self.pos_column(key, c)).collect();
        self.pos_from_numbers(numbers, span)
    }

    /// A position built from its four numbers (x, y, z at fixed point 1000, then the turn around z).
    pub(super) fn pos_from_numbers(&mut self, numbers: Vec<Arg>, span: Span) -> Result<Arg, Error> {
        let pos = self.pos_reg(span)?;
        self.pos_fill(pos.clone(), numbers, span)?;
        Ok(pos)
    }

    /// Fills `pos` from its four numbers (x, y, z at fixed point 1000, then the turn around z).
    fn pos_fill(&mut self, pos: Arg, numbers: Vec<Arg>, span: Span) -> Result<(), Error> {
        self.emit("init_position", vec![pos.clone()], span)?;
        self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        let mut numbers = numbers.into_iter();
        for axis in ["x", "y", "z"] {
            let value = numbers.next().expect("four numbers");
            self.emit(&format!("position_set_{axis}"), vec![pos.clone(), value], span)?;
        }
        let rot = numbers.next().expect("four numbers");
        self.emit("position_rotate_z", vec![pos, rot], span)
    }

    /// Before a call to a UW function: the four numbers of every position the caller still holds (its `let`
    /// positions, and the ones pinned by the expression being worked out). Position registers are shared by
    /// every script, so the function called may write them; [`Self::restore_positions`] puts them back.
    /// True when the caller holds a position a UW call must save and restore ([`Self::save_positions`]).
    pub(super) fn holds_positions(&self) -> bool {
        !self.pos_pins.is_empty()
            || self.locals.iter().flat_map(|scope| scope.values()).any(|local| local.kind.as_deref() == Some(POSITION_KIND))
    }

    pub(super) fn save_positions(&mut self, span: Span) -> Result<Vec<(String, Vec<Arg>)>, Error> {
        let mut live: Vec<String> = self
            .locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(POSITION_KIND))
            .map(|local| local.name.clone())
            .chain(self.pos_pins.iter().cloned())
            .collect();
        live.sort();
        live.dedup();
        let mut saved = Vec::with_capacity(live.len());
        for reg in live {
            let numbers = vec![self.temp(), self.temp(), self.temp(), self.temp()];
            self.pos_to_numbers(Arg::Name(reg.clone()), &numbers, span)?;
            saved.push((reg, numbers));
        }
        Ok(saved)
    }

    /// After the call: every saved position back in its own register (only its turn around z is kept, as W1).
    pub(super) fn restore_positions(&mut self, saved: Vec<(String, Vec<Arg>)>, span: Span) -> Result<(), Error> {
        for (reg, numbers) in saved {
            self.pos_fill(Arg::Name(reg), numbers, span)?;
        }
        Ok(())
    }

    /// `var home__x` next to `var home: pos` would share a global with one of `home`'s four numbers.
    pub(super) fn pos_column_clash(&self, feature: &str, name: &str) -> Option<String> {
        let (base, column) = name.rsplit_once("__")?;
        (COLUMNS.contains(&column) && self.pos_globals.contains(&(feature.to_owned(), base.to_owned()))).then(|| {
            format!("'{name}' is the name of one of the numbers `var {base}: pos` is kept as: pick another name")
        })
    }

    /// Writes a position's four numbers into `into` (x, y, z at fixed point 1000, then the turn around z).
    pub(super) fn pos_to_numbers(&mut self, pos: Arg, into: &[Arg], span: Span) -> Result<(), Error> {
        self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        for (axis, dest) in ["x", "y", "z"].iter().zip(into) {
            self.emit(&format!("position_get_{axis}"), vec![dest.clone(), pos.clone()], span)?;
        }
        self.emit("position_get_rotation_around_z", vec![into[3].clone(), pos], span)
    }

    /// The error for a value that must be a position but is not one.
    pub(super) fn not_a_pos(&self, what: &str, value: &Expr) -> Error {
        self.error(
            value.span(),
            &format!(
                "{what} is a pos (a place and a facing), but this value is not one\n\
                 give it a position: `a.position`, `(x, y)` or `(x, y, z)`, another pos"
            ),
        )
    }

    /// `home = a.position` / `p = (1, 2)`: a `pos` place takes a position (only with `=`). `None` when `place` is
    /// not a `pos`.
    pub(super) fn pos_place_set(
        &mut self,
        parts: &[String],
        op: AssignOp,
        value: &Expr,
        span: Span,
    ) -> Option<Result<(), Error>> {
        let global = self.pos_global(parts);
        let local = match parts {
            [name] if self.local_kind(name).as_deref() == Some(POSITION_KIND) => self.local(name),
            _ => None,
        };
        let field = if global.is_none() && local.is_none() { self.pos_field(parts) } else { None };
        if global.is_none() && local.is_none() && field.is_none() {
            return None;
        }
        let what = format!("'{}'", parts.join("."));
        if let Some((kind, slots)) = field {
            return Some((|| {
                if op != AssignOp::Set {
                    return Err(self.error(span, &format!("{what} is a pos: it only takes `=`")));
                }
                if !self.is_position_expr(value) {
                    return Err(self.not_a_pos(&what, value));
                }
                let pos = self.position_value(value, span)?;
                let numbers = [self.temp(), self.temp(), self.temp(), self.temp()];
                self.pos_to_numbers(pos, &numbers, span)?;
                let idents: Vec<Ident> = parts.iter().map(|text| Ident { text: text.clone(), span }).collect();
                let object = self.object_of(&Path { parts: idents, span })?;
                let guarded = self.open_object_guard(&object, None, span)?;
                for (slot, number) in slots.into_iter().zip(numbers) {
                    self.emit(&format!("{kind}_set_slot"), vec![object.clone(), Arg::Int(slot), number], span)?;
                }
                self.close_object_guard(guarded, &parts.join("."), "not written", span)
            })());
        }
        Some((|| {
            if op != AssignOp::Set {
                return Err(self.error(
                    span,
                    &format!("{what} is a pos: it only takes `=`; move it with the kit's words (`pos.move_y({what}, 300)`)"),
                ));
            }
            if !self.is_position_expr(value) {
                return Err(self.not_a_pos(&what, value));
            }
            let pos = self.position_value(value, span)?;
            match (global, local) {
                (Some(key), _) => {
                    let columns: Vec<Arg> = COLUMNS.iter().map(|c| self.pos_column(&key, c)).collect();
                    self.pos_to_numbers(pos, &columns, span)
                }
                (None, Some(reg)) if pos == Arg::Name(reg.clone()) => Ok(()),
                (None, Some(reg)) => self.emit("copy_position", vec![Arg::Name(reg), pos], span),
                (None, None) => Err(self.error(span, "checked above")),
            }
        })())
    }

    /// The error for a `pos` used where a number is wanted (`n = p`).
    pub(super) fn pos_as_number(&self, name: &str, span: Span) -> Error {
        self.error(
            span,
            &format!(
                "'{name}' is a pos (a place and a facing), not a number\n\
                 use one of its numbers: `{name}.x`, `{name}.y` or `{name}.z` (metres)"
            ),
        )
    }

    /// The `pos` parameters of a function (by its call path): true where a parameter is a `pos`.
    pub(super) fn fn_positions(&self, parts: &[String]) -> Vec<bool> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => (feature.clone(), name.clone()),
            _ => return Vec::new(),
        };
        self.fn_params.get(&key).map(|p| p.positions.clone()).unwrap_or_default()
    }

    /// A `pos` argument of a call: its four numbers, read now (a later argument may reuse its register).
    pub(super) fn pos_arg(&mut self, arg: &Expr, param: &str) -> Result<[Arg; 4], Error> {
        if !self.is_position_expr(arg) {
            return Err(self.not_a_pos(&format!("parameter '{param}'"), arg));
        }
        let span = arg.span();
        let pos = self.position_value(arg, span)?;
        let numbers = [self.temp(), self.temp(), self.temp(), self.temp()];
        self.pos_to_numbers(pos, &numbers, span)?;
        Ok(numbers)
    }

    /// A `pos` parameter inside its function: four engine parameters from `slot_no + 1`, built again in a
    /// position register of the function's own. Returns the last engine parameter number used.
    pub(super) fn pos_param(&mut self, param: &Ident, slot_no: i64) -> Result<i64, Error> {
        let mut numbers = Vec::with_capacity(4);
        let mut slot = slot_no;
        for column in COLUMNS {
            slot += 1;
            let local = Arg::Local(format!(":_uwpos_{}_{column}", param.text));
            // (store_script_param,<destination>,<script_param_no>)
            self.emit("store_script_param", vec![local.clone(), Arg::Int(slot)], param.span)?;
            numbers.push(local);
        }
        let Arg::Name(reg) = self.pos_from_numbers(numbers, param.span)? else {
            return Err(self.error(param.span, "a position is held in a position register"));
        };
        self.declare_local(&param.text, &reg, Some(POSITION_KIND.to_owned()));
        // UIR (B0.6 M1/K2, recorder-only): a `pos` parameter is a real def at the
        // head, built again from its four numbers above — mirroring a text
        // parameter in `bind_text`. Without it the first read only minted a
        // synthetic def that the window plan excluded, so the parameter was
        // invisible to the function's needs.
        self.uir_rec.def_pos(&param.text, &reg, param.span.line);
        Ok(slot)
    }

    /// `pos` itself when no live position local holds it; otherwise a copy in a free position register.
    pub(super) fn own_position(&mut self, pos: Arg, span: Span) -> Result<Arg, Error> {
        let Arg::Name(reg) = &pos else { return Ok(pos) };
        let held = self
            .locals
            .iter()
            .flat_map(|scope| scope.values())
            .any(|local| local.kind.as_deref() == Some(POSITION_KIND) && &local.name == reg);
        if !held {
            return Ok(pos);
        }
        let own = self.pos_reg(span)?;
        self.emit("copy_position", vec![own.clone(), pos], span)?;
        Ok(own)
    }

    /// A `pos` parameter of an `inline fn`: a copy of the argument in a position register of its own.
    pub(super) fn inline_pos_param(&mut self, arg: &Expr, param: &str) -> Result<String, Error> {
        if !self.is_position_expr(arg) {
            return Err(self.not_a_pos(&format!("parameter '{param}'"), arg));
        }
        let span = arg.span();
        let value = self.position_value(arg, span)?;
        let prev = self.pos_pins.len();
        if let Arg::Name(reg) = &value {
            self.pos_pins.push(reg.clone());
        }
        let own = self.pos_reg(span);
        let drained: Vec<String> = self.pos_pins.split_off(prev);
        let own = own?;
        self.emit("copy_position", vec![own.clone(), value], span)?;
        // Mint liveness (W8-2 pin hook): the source position was consumed by
        // the copy just emitted, so its mint dies here (the copy escapes).
        let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for name in &drained {
            if seen.insert(name.as_str()) {
                if let Some(mint) = self.uir_rec.latest_mint(RegKind::Pos, name) {
                    self.uir_rec.record_mint_dead(mint);
                }
            }
        }
        let Arg::Name(reg) = own else {
            return Err(self.error(span, "a position is held in a position register"));
        };
        Ok(reg)
    }
}
