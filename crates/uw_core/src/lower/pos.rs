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
//!
//! Every operation name is the kit's own (`kit-meta/easy/ops.json`).

use super::*;

/// The four numbers a `pos` is kept as (a feature variable, a parameter): x, y, z and the turn around z.
const COLUMNS: [&str; 4] = ["x", "y", "z", "rot_z"];

impl Ctx<'_> {
    /// `var home: pos`: four feature globals. A `pos` on every object waits for B2.4/B2.6 (store columns).
    pub(super) fn declare_pos_var(&mut self, decl: &VarDecl, ty: &crate::ast::TypeExpr) -> Result<(), Error> {
        if decl.kind.is_some() {
            return Err(self.error(
                ty.span,
                "a `pos` on every object is not kept yet: keep its numbers in fields (`var agent.home_x = 0`, …) \
                 or keep one feature `var home: pos`",
            ));
        }
        if decl.init.is_some() || decl.range.is_some() {
            return Err(self.error(decl.span, "a `pos` variable starts at (0, 0, 0); set it in code (`home = a.position`)"));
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
        // W1 (DIL_V1 §4): a saved position keeps only its turn around z
        self.item_warnings.push(Error {
            file: self.feature.clone(),
            line: decl.span.line,
            message: format!(
                "W1: `var {}: pos` keeps x, y, z and the turn around z only (a tilt is not saved)",
                decl.name.text
            ),
            span: Some((decl.span.start, decl.span.end)),
        });
        Ok(())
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
    fn pos_column(key: &(String, String), column: &str) -> Arg {
        Arg::Global(Self::global_for(&key.0, &format!("{}__{column}", key.1)))
    }

    /// `home.x` (a feature `pos` variable's part): the number it keeps, as it is.
    pub(super) fn pos_global_axis(&self, parts: &[String]) -> Option<Arg> {
        let (axis, prefix) = parts.split_last()?;
        if !matches!(axis.as_str(), "x" | "y" | "z") {
            return None;
        }
        let key = self.pos_global(prefix)?;
        Some(Self::pos_column(&key, axis))
    }

    /// A feature `pos` variable read as a position: built again in a fresh position register.
    pub(super) fn pos_global_value(&mut self, key: &(String, String), span: Span) -> Result<Arg, Error> {
        let numbers: Vec<Arg> = COLUMNS.iter().map(|c| Self::pos_column(key, c)).collect();
        self.pos_from_numbers(numbers, span)
    }

    /// A position built from its four numbers (x, y, z at fixed point 1000, then the turn around z).
    fn pos_from_numbers(&mut self, numbers: Vec<Arg>, span: Span) -> Result<Arg, Error> {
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
    fn pos_to_numbers(&mut self, pos: Arg, into: &[Arg], span: Span) -> Result<(), Error> {
        self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        for (axis, dest) in ["x", "y", "z"].iter().zip(into) {
            self.emit(&format!("position_get_{axis}"), vec![dest.clone(), pos.clone()], span)?;
        }
        self.emit("position_get_rotation_around_z", vec![into[3].clone(), pos], span)
    }

    /// The error for a value that must be a position but is not one.
    fn not_a_pos(&self, what: &str, value: &Expr) -> Error {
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
        if global.is_none() && local.is_none() {
            return None;
        }
        let what = format!("'{}'", parts.join("."));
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
                    let columns: Vec<Arg> = COLUMNS.iter().map(|c| Self::pos_column(&key, c)).collect();
                    self.pos_to_numbers(pos, &columns, span)
                }
                (None, Some(reg)) if pos == Arg::Name(reg.clone()) => Ok(()),
                (None, Some(reg)) => self.emit("copy_position", vec![Arg::Name(reg), pos], span),
                (None, None) => unreachable!("checked above"),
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
        self.pos_pins.truncate(prev);
        let own = own?;
        self.emit("copy_position", vec![own.clone(), value], span)?;
        let Arg::Name(reg) = own else {
            return Err(self.error(span, "a position is held in a position register"));
        };
        Ok(reg)
    }
}
