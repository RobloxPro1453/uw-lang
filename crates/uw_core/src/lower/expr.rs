//! Values: `expr`, paths, kit globals, positions, calls used as values, text, arithmetic.

use super::*;

impl Ctx<'_> {
    /// `global.current_town`: one of the kit's own global variables (`$current_town`, from the kit's `variables.txt`).
    /// Its value is the engine's, as it is: an object's id or a whole number (`global.g_cheat_mode == 1`).
    pub(super) fn kit_global(&self, parts: &[String], span: Span) -> Result<Option<Arg>, Error> {
        let [head, name] = parts else { return Ok(None) };
        if head != "global" || self.local(head).is_some() || self.globals.contains_key(&(self.feature.clone(), head.clone())) {
            return Ok(None);
        }
        if self.atlas.globals.is_empty() {
            return Err(self.error(span, "this atlas has no list of the kit's globals; dump it again (docs/DEVELOPMENT.md, atlas)"));
        }
        if !self.atlas.has_global(name) {
            return Err(self.error(span, &format!("the kit has no global variable '{name}' (its globals are in variables.txt)")));
        }
        Ok(Some(Arg::Global(format!("${name}"))))
    }

    /// True when `e` is a kit global (`global.x`) or a kit slot (`t.occupation`): it holds the engine's whole value,
    /// not thousandths.
    pub(super) fn is_kit_global(&self, e: &Expr) -> bool {
        let Expr::Path(path) = e else { return false };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        (parts.len() == 2 && parts[0] == "global" && self.local("global").is_none() && self.atlas.has_global(&parts[1]))
            || self.kit_slot_target(&parts).is_some()
    }

    /// `t.occupation`: one of the kit's own slots of an object (`slot_troop_occupation`, from kit-meta/easy/slots.json),
    /// when the name is no UW field. Read and written as the engine holds it (an id or a whole number).
    ///
    /// The object's slot *space* (`party` for a town/castle/village) carries several slot
    /// families (`slot_bases.toml` `[families]`): `party.town_6.lord` is `slot_town_lord` read
    /// and written through `party_get_slot`/`party_set_slot`, exactly as `party.town_6.ai_object`
    /// is the party family's own. The object's own family spelling wins when it exists;
    /// otherwise the tail must name one constant across the space's families
    /// ([`kit::kit_slot_in_families`]).
    pub(super) fn kit_slot_target(&self, parts: &[String]) -> Option<(String, String)> {
        if parts.len() < 2 || self.field_target(parts).is_some() {
            return None;
        }
        let last = parts.last()?;
        let object = self.kind_words(&parts[..parts.len() - 1]);
        if let Some(kind) = object.last() {
            let space = slot_space(kind);
            if let Some(native) = kit::kit_slot(&format!("{space}.{last}"))
                .or_else(|| kit::kit_slot_in_families(last, &slot_families(self.data, space)))
            {
                if self.atlas.constant(native).is_some() {
                    return Some((space.to_owned(), native.to_owned()));
                }
            }
        }
        // Untyped Native global (`global.g_talk_troop.renown`) or bare untyped local (`t.renown`):
        // infer the slot space only when `last` uniquely belongs to one slot space across the kit.
        let untyped_object = match parts {
            [g, name, _] if g == "global" && self.local("global").is_none() && self.atlas.has_global(name) => true,
            [name, _] if self.local(name).is_some() && self.local_kind(name).is_none() => true,
            _ => false,
        };
        if untyped_object {
            let (space, native) = kit::kit_slot_unique_space(last, &self.data.slot_families)?;
            self.atlas.constant(native)?;
            return Some((space, native.to_owned()));
        }
        None
    }

    /// A value as UW numbers are held (thousandths): a kit global or slot, which holds whole units, is scaled up.
    pub(super) fn lang_value(&mut self, e: &Expr) -> Result<Arg, Error> {
        if !self.is_kit_global(e) {
            return self.expr(e);
        }
        let span = e.span();
        let raw = self.expr(e)?;
        let temp = self.temp();
        self.emit("store_mul", vec![temp.clone(), raw, Arg::Int(1000)], span)?;
        Ok(temp)
    }

    /// A value with its scale: a colour (`#RRGGBB`), a bool, an object-typed expression, or a path to an
    /// engine value is the engine's own number; every other expression is a UW number (thousandths).
    pub(super) fn scaled_value(&mut self, e: &Expr) -> Result<Scaled, Error> {
        match e {
            Expr::Color { rgb, .. } => Ok(Scaled::Engine(Arg::Int(i64::from(*rgb)))),
            Expr::Bool { value, .. } => Ok(Scaled::Engine(Arg::Int(i64::from(*value)))),
            Expr::Path(path) => self.value_path_lang(path, false),
            other if self.expr_kind(other).is_some() => self.expr(other).map(Scaled::Engine),
            other => self.expr(other).map(Scaled::Lang),
        }
    }

    /// A value as the engine holds it: a number in whole units, an object/colour/bool as its raw value.
    pub(super) fn engine_value(&mut self, value: &Expr) -> Result<Arg, Error> {
        if let Expr::Color { rgb, .. } = value {
            return Ok(Arg::Int(i64::from(*rgb)));
        }
        if let Expr::Bool { value, .. } = value {
            return Ok(Arg::Int(i64::from(*value)));
        }
        if self.is_kit_global(value) || self.expr_kind(value).is_some() {
            return self.expr(value);
        }
        if let Expr::Path(path) = value {
            // a kit constant (`slto.kingdom_hero`), kit getter, or other engine value stays as it is
            return self.value_path_in(path, true);
        }
        let span = value.span();
        let arg = self.expr(value)?;
        self.to_engine(arg, span)
    }

    /// The hidden troop of the text variable a path names (`title`, `other.title`), if it is one.
    pub(super) fn text_target(&self, parts: &[String]) -> Option<String> {
        let key = match parts {
            [name] if self.local(name).is_none() => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return None,
        };
        self.texts.get(&key).cloned()
    }

    /// A text value as a string register: a quick string is stored into one, a register is used as it is.
    pub(super) fn text_reg(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        match value {
            Arg::Text(text) => {
                let reg = self.str_reg(span)?;
                self.emit("str_store_string", vec![reg.clone(), Arg::Text(text)], span)?;
                Ok(reg)
            }
            Arg::Name(name) if is_str_reg(&name) => Ok(Arg::Name(name)),
            _ => Err(self.error(span, "a text variable holds text; to keep a number as text write it inside one: `\"{n}\"`")),
        }
    }

    /// The value an expression stands for, written into the current block.
    pub fn expr(&mut self, e: &Expr) -> Result<Arg, Error> {
        match e {
            Expr::Number { milli, .. } => Ok(Arg::Int(*milli)),
            // A percent stays the number as written (`150%` → 150): that is the engine's percent unit.
            // `150%` is the number 150 (CORE-v0 §4): the engine's percent fields take it as written.
            Expr::Percent { value, .. } => Ok(Arg::Int(*value * 1000)),
            Expr::Color { rgb, .. } => Ok(Arg::Int(i64::from(*rgb))),
            // `true` is the number 1, held as 1000 like every UW number and like a condition's value
            // ([`Ctx::cond_value`]), so `done == true` and `x = a > 1; x == true` agree (B1.3)
            Expr::Bool { value, .. } => Ok(Arg::Int(i64::from(*value) * 1000)),
            Expr::Rate { milli, unit, span } => self.rate_amount(*milli, *unit, *span),
            // A duration as a value is an amount of its clock (CORE-v0 §4 "Time"): seconds for mission time
            // (`mission.time + 2 seconds`), hours for game time (`game.current_hours + 1 day`).
            Expr::Duration { milli, unit, .. } => Ok(Arg::Int(match unit.clock() {
                Clock::Mission => milli.saturating_mul(unit.ticks()) / 1_000,
                Clock::Game => milli.saturating_mul(unit.ticks()),
            })),
            Expr::Text { parts, span } => self.text_value(parts, *span),
            Expr::Tuple { span, .. } => Err(self.error(
                *span,
                "`(a, b)` is a tuple (or a position), not one number
unpack it with `let (a, b) = …`, or read one value: `t.0`",
            )),
            Expr::Record { span, .. } => Err(self.error(
                *span,
                "a `{ … }` record is a field value of a `new` record (a spawn record, say), not a computed value
write it inside the `new … { … }` body whose field takes it",
            )),
            Expr::Path(path) => self.value_path(path),
            Expr::Call(call) => self.call_value(call),
            Expr::Start { call, span } => self.start_flow(call, *span),
            Expr::After { delay, body, span } => self.after_flow(delay, body, *span),
            // the planner takes the places where a flow can stop; any other one is here
            Expr::Wait { call, span } => {
                let shown = dotted(&call.callee);
                Err(self.error(
                    *span,
                    &format!(
                        "`wait {shown}(..)` cannot stand inside a longer line or outside a function's own steps\n\
                         help: in a `fn`, give it a line of its own first: `let x = wait {shown}(..)`, then use `x`"
                    ),
                ))
            }
            Expr::Index { list, index, span } => match self.text_index_value(list, index, *span)? {
                Some(text) => Ok(text),
                // SAL-A06: a function-local list of positions read as a number is a pos used as a
                // number (`n = squares[0]`); position contexts reach it through `position_value`
                None if self.fn_pos_list_local(list).is_some() => Err(self.pos_as_number(&dotted(list), *span)),
                None => self.index_value(list, index, *span),
            },
            Expr::Unary { neg, not, expr, span } => match (neg, not) {
                (_, true) => self.cond_value(e),
                (true, false) => {
                    let value = self.expr(expr)?;
                    self.arith(Arg::Int(0), "store_sub", value, *span)
                }
                (false, false) => self.expr(expr),
            },
            Expr::Binary { op, left, right, span } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::BitAnd | BinOp::BitOr
                | BinOp::BitXor | BinOp::Shl | BinOp::Shr => self.arith_expr(*op, left, right, *span),
                BinOp::Or | BinOp::And | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt
                | BinOp::Ge => self.cond_value(e),
            },
            Expr::Aggregate { kind, value, var, iter, filter, span } => {
                self.aggregate_value(*kind, value.as_deref(), var, iter, filter.as_deref(), *span)
            }
        }
    }

    /// `after <delay> { … }` as a value (D4k sugar): a hidden once-only flow whose body is
    /// `wait <delay>` then the block; the value is its `flow` handle. Re-running the same
    /// site first cancels its previous run (the legacy named-`after` re-arm), so assigning
    /// it again never orphans a run. Outer locals the block reads become its parameters;
    /// globals and kit names stay reachable by name, as in a written flow.
    pub(super) fn after_flow(
        &mut self,
        delay: &Expr,
        body: &Block,
        span: Span,
    ) -> Result<Arg, Error> {
        let feature = self.feature.clone();
        let name = format!("__after_{}_{}", span.line, span.start);
        let key = (feature.clone(), name.clone());
        if !self.flows.contains_key(&key) {
            let reads = super::flow_plan::block_reads(body);
            let captures: Vec<String> = reads
                .into_iter()
                .filter(|r| self.locals.iter().any(|scope| scope.contains_key(r)))
                .collect();
            let mut full: Block = vec![Stmt::Wait {
                what: crate::ast::Wait::Time(delay.clone()),
                span,
            }];
            full.extend(body.iter().cloned());
            let fid = super::declare::fid_for_flow(&mut self.flows_lock, &feature, &name);
            self.flows.insert(
                key.clone(),
                super::flow::FlowInfo {
                    fid,
                    def: std::rc::Rc::new(super::flow::FlowDef {
                        span,
                        path: self.path.clone(),
                        source: self.source.clone(),
                        params: captures.clone(),
                        body: full,
                    }),
                },
            );
            self.fns.insert(key, (captures.len(), false));
        }
        self.flow_cancel_all(&feature, &name, span)?;
        let captures = self.flows[&(feature, name.clone())].def.params.clone();
        let ident = |text: &str| Ident {
            text: text.to_owned(),
            span,
        };
        let call = Call {
            callee: Path {
                parts: vec![ident(&name)],
                span,
            },
            args: captures
                .iter()
                .map(|c| {
                    Expr::Path(Path {
                        parts: vec![ident(c)],
                        span,
                    })
                })
                .collect(),
            names: captures.iter().map(|_| None).collect(),
            span,
        };
        self.start_flow(&call, span)
    }

    /// `player.X` with the player as one object (core council S3): the hero is a body in a mission (`player.agent`),
    /// a troop (`troop.player`) and the main party (`party.main_party`). The word goes to the one aspect that has
    /// it; two aspects with it is an error naming both; none leaves the path as it is (the kit's own `player.*`,
    /// a multiplayer player's). A hand-made `player.*` mechanism word (`player.agent`, `player.name`) stays itself.
    pub(super) fn player_aspect(&self, path: &Path, arity: Option<usize>, write: bool) -> Result<Option<Path>, Error> {
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let [first, word] = parts.as_slice() else { return Ok(None) };
        if first != "player" || self.local("player").is_some() {
            return Ok(None);
        }
        let own = format!("player.{word}");
        if self.data.properties.iter().any(|prop| !prop.kit && prop.path.split('(').next() == Some(own.as_str())) {
            return Ok(None);
        }
        let mut found: Vec<Vec<String>> = Vec::new();
        for aspect in &self.data.aspects {
            if aspect.path.is_empty() {
                continue;
            }
            let base = aspect.path.clone();
            if base[0] != "player" && self.record_ref(&base).is_none() {
                continue;
            }
            let mut full = base;
            full.push(word.clone());
            let has = self.field_target(&full).is_some()
                || self.find_property(&full, arity).is_some_and(|hit| {
                    let prop = &self.data.properties[hit.prop];
                    if write { !prop.set.is_empty() } else { arity.is_some() || !prop.get.is_empty() || !prop.cond.is_empty() }
                });
            if has {
                found.push(full);
            }
        }
        match found.len() {
            0 => Ok(None),
            1 => {
                let parts = found.remove(0).into_iter().map(|text| Ident { text, span: path.span }).collect();
                Ok(Some(Path { parts, span: path.span }))
            }
            _ => {
                let options: Vec<String> = found.iter().map(|full| format!("`{}`", full.join("."))).collect();
                Err(self.error_coded(
                    crate::error::E6_AMBIGUOUS_NAME,
                    path.span,
                    &format!(
                        "`player.{word}` is ambiguous: it matches more than one field of the player\n\
                         write the full path instead: {}",
                        options.join(" or ")
                    ),
                ))
            }
        }
    }

    /// A call rewritten before it is read as written: `c.rest()` on a class instance is the
    /// method `Camp__rest(c)`, `t.loyalty()` on a typed value is `loyalty(t)` (UFCS, see
    /// [`Ctx::ufcs_call`]), and `player.X(…)` is the player's aspect (see [`Ctx::player_aspect`]).
    /// Pure (`&self`, nothing emitted), so a caller may ask twice — as `call_kind` does after
    /// `call_value` — and a rewritten call resolves no further: its callee is a plain `fn` name
    /// (or `feature.fn`, which `ufcs_call` leaves alone).
    pub(super) fn player_call(&self, call: &Call) -> Result<Option<Call>, Error> {
        if let Some(method) = self.method_call(call) {
            return Ok(Some(method));
        }
        if let Some(ufcs) = self.ufcs_call(call) {
            return Ok(Some(ufcs));
        }
        Ok(self
            .player_aspect(&call.callee, Some(call.args.len()), false)?
            .map(|callee| Call { callee, args: call.args.clone(), names: call.names.clone(), span: call.span }))
    }

    pub(super) fn value_path(&mut self, path: &Path) -> Result<Arg, Error> {
        self.value_path_in(path, false)
    }

    /// The engine's number for a language value (thousandths → whole units).
    /// A text is already the engine's own form (a quick string or a string
    /// register): dividing it by 1000 would corrupt the string's index, so a
    /// text passes through untouched wherever a whole number was expected of a
    /// numeric-looking argument slot.
    pub(super) fn to_engine(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        if matches!(value, Arg::Text(_)) {
            return Ok(value);
        }
        if let Arg::Name(name) = &value {
            if is_str_reg(name) {
                return Ok(value);
            }
        }
        match value {
            Arg::Int(milli) => Ok(Arg::Int(milli / 1000)),
            other => {
                let temp = self.temp();
                self.emit("store_div", vec![temp.clone(), other, Arg::Int(1000)], span)?;
                Ok(temp)
            }
        }
    }

    /// A position register for a vector value (`agent.speed`). Rotates over the Native-free pool
    /// measured in `kit-meta/registers.toml` (`pos53..pos59`; `pos63` is banned by U8), skipping
    /// every register held by a live `let` position local or pinned by the current expression.
    pub(super) fn pos_reg(&mut self, span: Span) -> Result<Arg, Error> {
        // B0.6 M2 pass 2 (lane W8-1): the k-th mint of the current `fn` takes her
        // k-th window register (clamped to the window; the plan's windows are
        // already clamped to the pool). Asked for before `reserved` borrows
        // the locals. No window (pass 1, or code outside a `fn`): the pool
        // rotation below, exactly as pass 1 does it.
        let mint_regs = self.mint_window_regs(RegKind::Pos);
        let mut reserved: std::collections::BTreeSet<&str> = self
            .locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(POSITION_KIND))
            .map(|local| local.name.as_str())
            .collect();
        for pin in &self.pos_pins {
            reserved.insert(pin.as_str());
        }
        if let Some(regs) = mint_regs {
            if !regs.is_empty() {
                let k = self.mint_pos;
                self.mint_pos += 1;
                // From the k-th window register on (clamped to the last one),
                // wrapping: the first that no live position local or pin
                // holds — the guards the rotation below applies. Every
                // window register held falls through to the rotation, as
                // pass 1 would hand one out (pass 2's finish reports such a
                // function pool-full as an error and discards the output).
                let start = k.min(regs.len() - 1);
                for offset in 0..regs.len() {
                    let reg = &regs[(start + offset) % regs.len()];
                    if !reserved.contains(reg.as_str()) {
                        self.uir_rec.note_mint(RegKind::Pos, reg);
                        return Ok(Arg::Name(reg.clone()));
                    }
                }
            }
        }
        let pool = &self.data.registers.position.uw_pool;
        let len = pool.len();
        for offset in 0..len {
            let idx = (self.next_pos + offset) % len;
            let reg = format!("pos{}", pool[idx]);
            if !reserved.contains(reg.as_str()) {
                self.next_pos = idx + 1;
                // UIR (B0.6 K1, recorder-only): the central mint hook — every
                // `pos_reg` caller (vector temps, position literals, copies)
                // is recorded here once; a later bind def consumes the token.
                self.uir_rec.note_mint(RegKind::Pos, &reg);
                return Ok(Arg::Name(reg));
            }
        }
        Err(self.error(
            span,
            &format!(
                "all {len} position registers are held by live `let` position variables; \
                 keep fewer live position locals in the same scope"
            ),
        ))
    }

    /// A position written `(x, y)` or `(x, y, z)` (UW numbers): one of the compiler's position registers, filled
    /// with the kit's position operations at fixed point 1000, so `(0.5, 0.25)` is half across and a quarter up
    /// on screen, or metres in a scene.
    pub(super) fn position_value(&mut self, e: &Expr, span: Span) -> Result<Arg, Error> {
        if let Some(reg) = self.position_local(e) {
            // UIR (M0, recorder-only): an actual position-local read, recorded at
            // this consumption site — `position_local` itself stays a pure `&self`
            // query (it is also used speculatively by `is_position_expr`).
            let name = match e {
                Expr::Path(path) => path.parts.first().map(|part| part.text.as_str()).unwrap_or_default(),
                _ => "",
            };
            self.uir_rec.record_use(RegKind::Pos, &reg, name, e.span().line);
            return Ok(Arg::Name(reg));
        }
        // SAL-A06: an element of a function-local list of positions (`squares[i]`), built again from
        // its four numbers in the stride-4 block.
        if let Expr::Index { list, index, span: index_span } = e {
            if let Some(pos) = self.fn_pos_list_value(list, index, *index_span)? {
                return Ok(pos);
            }
        }
        // A feature `pos` variable (`var home: pos`): built again from the four numbers it keeps.
        if let Expr::Path(path) = e {
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            if let Some(key) = self.pos_global(&parts) {
                return self.pos_global_value(&key, span);
            }
            // An object `pos` field (`var troop.home: pos`): built again from its four slots.
            if let Some((kind, slots)) = self.pos_field(&parts) {
                return self.pos_field_value(path, &kind, slots);
            }
            // A class `pos` field (`c.home`, C3.3): built again from its four columns.
            if let Some((class, index, object)) = self.class_pos(&parts, span) {
                return self.class_pos_value(&class, index, &object, span);
            }
        }
        // A `-> pos` function's answer, or a kit call returning a position (`entry_point.position(0)`, `a.bone_position(0, 1)`).
        if let Expr::Call(call) = e {
            let resolved = self.player_call(call)?.unwrap_or_else(|| call.clone());
            let parts: Vec<String> = resolved.callee.parts.iter().map(|part| part.text.clone()).collect();
            if self.pos_fn(&parts) {
                return self.pos_call_value(&resolved);
            }
            if self.vector_call(&resolved).is_some() {
                let (prop, args) = self.resolve_call(&resolved)?;
                let prev_pins = self.pos_pins.len();
                for (_, arg) in &args {
                    if let SubArg::Arg(Arg::Name(reg)) = arg {
                        if reg.starts_with("pos") {
                            self.pos_pins.push(reg.clone());
                        }
                    }
                }
                let pos = self.pos_reg(resolved.span);
                let drained: Vec<String> = self.pos_pins.split_off(prev_pins);
                let pos = pos?;
                let subst = Subst { object: Some(&resolved.callee), value: Some(pos.clone()), args };
                self.emit_steps(&prop.get, &subst, resolved.span)?;
                // Mint liveness (W8-2 pin hook): the pinned argument positions
                // were consumed by the getter steps just emitted, so their
                // mints die here (the result position escapes and is not drained).
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for name in &drained {
                    if seen.insert(name.as_str()) {
                        if let Some(mint) = self.uir_rec.latest_mint(RegKind::Pos, name) {
                            self.uir_rec.record_mint_dead(mint);
                        }
                    }
                }
                return Ok(pos);
            }
        }
        // A position value of the kit (`a.position`, `player.agent.look_position`) goes in as it is.
        if let Expr::Path(path) = e {
            let path = self.player_aspect(path, None, false)?.unwrap_or_else(|| path.clone());
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            if let Some(index) = self.vector_property(&parts) {
                let prop = self.data.properties[index].clone();
                return self.vector_get(&path, &prop);
            }
        }
        let Expr::Tuple { items, .. } = e else {
            return Err(self.error(e.span(), "a position is written `(x, y)` or `(x, y, z)`"));
        };
        if !(2..=3).contains(&items.len()) {
            return Err(self.error(e.span(), "a position is written `(x, y)` or `(x, y, z)`"));
        }
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(self.expr(item)?);
        }
        let pos = self.pos_reg(span)?;
        self.emit("init_position", vec![pos.clone()], span)?;
        self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
        for (axis, value) in ["x", "y", "z"].iter().zip(values) {
            self.emit(&format!("position_set_{axis}"), vec![pos.clone(), value], span)?;
        }
        Ok(pos)
    }

    /// The register of a position local (`let p = player.agent.position`), when `e` names one.
    pub(super) fn position_local(&self, e: &Expr) -> Option<String> {
        let Expr::Path(path) = e else { return None };
        let [part] = path.parts.as_slice() else {
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            return self.tuple_position(&parts);
        };
        (self.local_kind(&part.text).as_deref() == Some(POSITION_KIND)).then(|| self.local(&part.text)).flatten()
    }

    /// True when `e` is a position: `(x, y)` / `(x, y, z)`, a kit position value or a position local.
    pub(super) fn is_position_expr(&self, e: &Expr) -> bool {
        match e {
            // SAL-A06: an element of a function-local list of positions
            Expr::Index { list, .. } => self.fn_pos_list_local(list).is_some(),
            Expr::Tuple { items, .. } => (2..=3).contains(&items.len()),
            Expr::Path(path) => {
                let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
                self.position_local(e).is_some()
                    || self.pos_global(&parts).is_some()
                    || self.pos_field(&parts).is_some()
                    || self.class_pos(&parts, path.span).is_some()
                    || self.vector_property(&parts).is_some()
                    || {
                    // `player.agent.position`: the player's aspect resolves to the agent's word
                    let aspect = (parts.first().map(String::as_str) == Some("player"))
                        .then(|| parts.iter().skip(1).cloned().collect::<Vec<_>>());
                    aspect.is_some_and(|rest| {
                        let mut agent = vec!["agent".to_owned()];
                        agent.extend(rest.into_iter().skip_while(|p| p == "agent"));
                        self.vector_property(&agent).is_some()
                    })
                }
            }
            Expr::Call(call) => {
                let resolved = self.player_call(call).ok().flatten().unwrap_or_else(|| call.clone());
                let parts: Vec<String> = resolved.callee.parts.iter().map(|part| part.text.clone()).collect();
                self.pos_fn(&parts) || self.vector_call(&resolved).is_some()
            }
            _ => false,
        }
    }

    /// A string register for a text value. Rotates over the Native-free string register pool
    /// measured in `kit-meta/registers.toml` (`s27, s28, s29, s36, s37`; `s64..s67` are banned by U8),
    /// skipping every register held by a live `let` text or pinned by the current expression (B2.1).
    pub(super) fn str_reg(&mut self, span: Span) -> Result<Arg, Error> {
        let held = self.held_text_regs();
        // B0.6 M2 pass 2 (lane W8-1): the k-th mint of the current `fn` takes her
        // k-th window register. The plan clamps each window to the prefix
        // below the function's `text_limit`, so a minted register is never
        // one of her own text-parameter channels; parameter channels are
        // bound directly (`bind_text`), never minted, so they never advance
        // this counter. From the k-th register on (clamped to the last one),
        // wrapping, the first no live `let` text or pin holds — the guards
        // the rotation below applies; when every window register is held,
        // the rotation hands one out as pass 1 would (pass 2's finish
        // reports such a function pool-full as an error). No window (pass 1,
        // or code outside a `fn`): the rotation, exactly as pass 1 does it.
        if let Some(regs) = self.mint_window_regs(RegKind::Text) {
            if !regs.is_empty() {
                let k = self.mint_text;
                self.mint_text += 1;
                let start = k.min(regs.len() - 1);
                for offset in 0..regs.len() {
                    let reg = &regs[(start + offset) % regs.len()];
                    if !held.contains(reg) && !self.str_pins.contains(reg) {
                        self.uir_rec.note_mint(RegKind::Text, reg);
                        return Ok(Arg::Name(reg.clone()));
                    }
                }
            }
        }
        let pool = &self.data.registers.string.uw_pool;
        let len = pool.len();
        for offset in 0..len {
            let idx = (self.next_str + offset) % len;
            let reg = format!("s{}", pool[idx]);
            if !held.contains(&reg) && !self.str_pins.contains(&reg) {
                self.next_str = idx + 1;
                // UIR (B0.6 K1, recorder-only): the central mint hook — every
                // `str_reg` caller (getter dests, troop-name reads, call-arg
                // staging) is recorded here once; a later `bind_text` def
                // consumes the token, ephemeral mints stay extra.
                self.uir_rec.note_mint(RegKind::Text, &reg);
                return Ok(Arg::Name(reg));
            }
        }
        Err(self.error(
            span,
            &format!(
                "a text can show at most {len} text values at once ({held} held by `let` texts); \
                 split it into two texts or keep fewer `let` texts alive",
                held = held.len()
            ),
        ))
    }

    /// The string register a `let` text or `text` parameter named `name` holds, checked to still hold its
    /// words: a call (or the engine between an `after`'s two moments) reuses the string registers (B2.1).
    pub(super) fn text_local_read(&mut self, name: &str, span: Span) -> Result<Option<Arg>, Error> {
        if self.local(name).is_none() && self.texts_out_of_reach.contains(name) {
            return Err(self.error(
                span,
                &format!(
                    "the text '{name}' does not live into this block: it runs later, when the engine has reused \
                     its string register; build the text inside the block, or keep it in a `var … : text`"
                ),
            ));
        }
        if self.local_kind(name).as_deref() != Some(TEXT_KIND) {
            return Ok(None);
        }
        let Some(reg) = self.local(name) else { return Ok(None) };
        let (born, serial, _) = self.text_born.get(&reg).copied().unwrap_or((self.text_clobbers, 0, 0));
        if born != self.text_clobbers {
            return Err(self.error(
                span,
                &format!(
                    "the text '{name}' was made before a function call, and the call reused its string register; \
                     make the text after the call, or keep it in a `var … : text`"
                ),
            ));
        }
        self.text_reads.push((reg.clone(), serial, span, name.to_owned()));
        // UIR (M0, recorder-only): a successful text-local read.
        self.uir_rec.record_use(RegKind::Text, &reg, name, span.line);
        Ok(Some(Arg::Name(reg)))
    }

    /// Writes a text value into string register `reg`: a quick string is stored, another register copied.
    pub(super) fn store_text(&mut self, reg: &str, value: Arg, span: Span) -> Result<(), Error> {
        match value {
            Arg::Text(text) => self.emit("str_store_string", vec![Arg::Name(reg.to_owned()), Arg::Text(text)], span),
            Arg::Name(src) if is_str_reg(&src) => {
                if src == reg {
                    return Ok(());
                }
                // (str_store_string_reg,<string_register>,<string_no>): copies one string register to another
                self.emit("str_store_string_reg", vec![Arg::Name(reg.to_owned()), Arg::Name(src)], span)
            }
            _ => Err(self.error(span, "a text variable holds text; to keep a number as text write it inside one: `\"{n}\"`")),
        }
    }

    /// Where a getter writes: a text goes into a string register, anything else into a fresh local.
    pub(super) fn dest_for(&mut self, prop: &Property, span: Span) -> Result<Arg, Error> {
        if prop.unit.as_deref() == Some("text") {
            self.str_reg(span)
        } else {
            Ok(self.temp())
        }
    }

    /// Reads a vector property (`player.agent.speed`) into a fresh position register.
    pub(super) fn vector_get(&mut self, path: &Path, prop: &Property) -> Result<Arg, Error> {
        let pos = self.pos_reg(path.span)?;
        let subst = Subst { object: Some(path), value: Some(pos.clone()), args: Vec::new() };
        self.emit_steps(&prop.get, &subst, path.span)?;
        Ok(pos)
    }

    /// `path` names a vector property: its index.
    pub(super) fn vector_property(&self, parts: &[String]) -> Option<usize> {
        let hit = self.find_property(parts, None)?;
        self.data.properties[hit.prop].vector.then_some(hit.prop)
    }

    /// `call` invokes a kit getter returning a position (`entry_point.position(0)`): its property index.
    pub(super) fn vector_call(&self, call: &Call) -> Option<usize> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let hit = self.find_property(&parts, Some(call.args.len()))?;
        let prop = &self.data.properties[hit.prop];
        (prop.vector && !prop.get.is_empty()).then_some(hit.prop)
    }

    /// A value path. `raw` asks for the engine's own number (an object id for `{object}`): language numbers
    /// are thousandths, so a variable is divided and a kit getter is left unscaled.
    pub(super) fn value_path_in(&mut self, path: &Path, raw: bool) -> Result<Arg, Error> {
        let value = self.value_path_lang(path, raw)?;
        match value {
            Scaled::Lang(arg) if raw => self.to_engine(arg, path.span),
            Scaled::Lang(arg) | Scaled::Engine(arg) => Ok(arg),
        }
    }

    pub(super) fn value_path_lang(&mut self, path: &Path, raw: bool) -> Result<Scaled, Error> {
        if let Some(aspect) = self.player_aspect(path, None, false)? {
            return self.value_path_lang(&aspect, raw);
        }
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let span = path.span;
        // `none`: no object (DIL_V1 K11), the engine's -1, never a real id or class row
        if parts.len() == 1 && parts[0] == "none" && self.local("none").is_none() {
            return Ok(Scaled::Engine(Arg::Int(-1)));
        }
        // `f.count` (a flow) and `h.running` (a flow handle)
        if let Some((last, object)) = parts.split_last() {
            if let Some(error) = self.flow_none_use(&parts, span) {
                return Err(error);
            }
            if last == "count" {
                if let Some((feature, name, _)) = self.flow_of(object) {
                    return self.flow_count(&feature, &name, span).map(Scaled::Lang);
                }
            }
            if last == "running" && !object.is_empty() {
                let handle = Expr::Path(Path { parts: path.parts[..object.len()].to_vec(), span });
                if self.expr_kind(&handle).as_deref() == Some("flow") {
                    let handle = self.expr(&handle)?;
                    let running = self
                        .flow_handle(handle, false, span)?
                        .ok_or_else(|| self.error(span, "this flow handle has no value for `running`"))?;
                    return Ok(Scaled::Lang(running));
                }
            }
        }
        if parts.len() >= 2 {
            if let Some(column) = self.class_pos_axis(&parts, span)? {
                return Ok(Scaled::Lang(column));
            }
            if self.class_pos(&parts, span).is_some() {
                return Err(self.pos_as_number(&parts.join("."), span));
            }
            if let Some((class, index, object)) = self.class_field(&parts, span) {
                let object = self.expr(&Expr::Path(object))?;
                let value = self.class_get(&class, index, object, span)?;
                let field = &self.classes[&class].fields[index];
                return Ok(if field.kind.is_some() || field.text.is_some() { Scaled::Engine(value) } else { Scaled::Lang(value) });
            }
        }
        if let [name] = parts.as_slice() {
            if self.local_kind(name).is_some_and(|kind| is_list_kind(&kind)) {
                return Err(self.error(
                    span,
                    &format!("'{name}' is a list: use its elements (`{name}[i]`, `for x in {name}`) or pass it on to a `list` parameter"),
                ));
            }
        }
        if let Some(value) = self.tuple_path_value(&parts, span)? {
            return Ok(value);
        }
        if let [name] = parts.as_slice() {
            if let Some(reg) = self.text_local_read(name, span)? {
                return Ok(Scaled::Engine(reg));
            }
            if self.local_kind(name).as_deref() == Some(POSITION_KIND) || self.pos_global(&parts).is_some() {
                // a pos is never a number by itself (DIL_V1 §4: `n = p` was a silent copy of the register)
                return Err(self.pos_as_number(name, span));
            }
            if let (Some(local), Some(_)) = (self.local(name), self.local_kind(name)) {
                // An object (`a` of `for a in agent`): the engine's id, as it is.
                return Ok(Scaled::Engine(Arg::Local(local)));
            }
        }
        let own_key = match parts.as_slice() {
            [name] if self.local(name).is_none() => Some((self.feature.clone(), name.clone())),
            [feature, name] => Some(self.qualify(feature, name)),
            _ => None,
        };
        if let Some(key) = own_key {
            if self.global_kinds.contains_key(&key) {
                return Ok(Scaled::Engine(Arg::Global(self.global_for(&key.0, &key.1))));
            }
            if let Some(id) = self.screens.get(&key).or_else(|| self.menus.get(&key)) {
                return Ok(Scaled::Engine(Arg::Name(id.clone())));
            }
        }
        if let Some(troop) = self.text_target(&parts) {
            let reg = self.str_reg(span)?;
            self.troop_name_steps(Arg::Name(troop), reg.clone(), false, span)?;
            return Ok(Scaled::Engine(reg));
        }
        if let Some(text) = self.text_field_value(path, &parts, span)? {
            return Ok(Scaled::Engine(text));
        }
        if let Some(global) = self.kit_global(&parts, span)? {
            return Ok(Scaled::Engine(global));
        }
        if let Some(var) = self.var_target(&parts) {
            return Ok(Scaled::Lang(match var {
                Var::Local(name) => Arg::Local(name),
                Var::Global { name, .. } => Arg::Global(name),
            }));
        }
        let const_key = match parts.as_slice() {
            [name] if self.local(name).is_none() => Some((self.feature.clone(), name.clone())),
            [feature, name] => Some(self.qualify(feature, name)),
            _ => None,
        };
        if let Some(key) = const_key {
            if let Some(constant) = self.consts.get(&key).cloned() {
                if self.resolving.contains(&key) {
                    return Err(self.error(span, &format!("constant '{}' uses itself", key.1)));
                }
                self.resolving.push(key);
                // A colour is the engine's own number (`#FF0000` is its raw rgb): it must not be read as
                // thousandths, or a bit operation would take `rgb / 1000`. Every other constant keeps the
                // language's scale (a number, a bool as 1000, a duration).
                let value = match &constant {
                    Expr::Color { rgb, .. } => Ok(Scaled::Engine(Arg::Int(i64::from(*rgb)))),
                    // A path alias keeps the expression's own scale/kind (a kit global or record
                    // stays engine-sized, a number getter stays language thousandths).
                    Expr::Path(path) => self.value_path_lang(path, raw),
                    other => self.expr(other).map(Scaled::Lang),
                };
                self.resolving.pop();
                return value;
            }
        }
        // Bare `player` / `team`: this client's own multiplayer identity — the object the
        // player_* / team_* property shapes substitute in. Reached only when no local,
        // global, screen, menu or constant owns the name, and after the player aspects
        // above have claimed the hero words (`player.gold`, `player.agent`, …), so those
        // keep their single-player meaning untouched.
        if let [name] = parts.as_slice() {
            let op = match name.as_str() {
                "player" => Some("multiplayer_get_my_player"),
                "team" => Some("multiplayer_get_my_team"),
                _ => None,
            };
            if let Some(op) = op {
                if self.local(name).is_none() {
                    let dest = self.temp();
                    self.emit(op, vec![dest.clone()], span)?;
                    return Ok(Scaled::Engine(dest));
                }
            }
        }
        // `cells.length`: the number of elements (a list's size is fixed).
        if parts.len() >= 2 && parts.last().is_some_and(|last| last == "length") {
            let list_path = Path { parts: path.parts[..parts.len() - 1].to_vec(), span };
            if let Some((list, _, _)) = self.list_target(&list_path)? {
                if let Arg::Int(len) = list.len {
                    return Ok(Scaled::Lang(Arg::Int(len * 1000)));
                }
                let dest = self.temp();
                self.emit("store_mul", vec![dest.clone(), list.len, Arg::Int(1000)], span)?;
                return Ok(Scaled::Lang(dest));
            }
        }
        if self.pos_field(&parts).is_some() {
            return Err(self.pos_as_number(&parts.join("."), span));
        }
        if let Some(column) = self.pos_field_axis(path)? {
            return Ok(Scaled::Lang(column));
        }
        if let Some((kind, slot, _range)) = self.field_target(&parts) {
            let object = self.object_of(path)?;
            return self.field_get(&kind, slot, object, &parts.join("."), span).map(Scaled::Lang);
        }
        // A kit thing by name (`troop.player`): the engine's reference, as it is (an id, not a number).
        if let Some(reference) = self.record_ref(&parts) {
            return Ok(Scaled::Engine(Arg::Name(reference)));
        }
        // `home.x` of a feature `pos` variable: the number it keeps.
        if let Some(column) = self.pos_global_axis(&parts) {
            return Ok(Scaled::Lang(column));
        }
        // `speed.x`: one component of a vector value, in metres (thousandths, like every number).
        if let Some((axis, prefix)) = parts.split_last() {
            if matches!(axis.as_str(), "x" | "y" | "z") && prefix.len() == 1 {
                // `p.x` of a position local (`let p = player.agent.position`)
                let named = Expr::Path(Path { parts: path.parts[..1].to_vec(), span });
                if let Some(reg) = self.position_local(&named) {
                    // UIR (M0, recorder-only): `p.x` is an actual position-local read.
                    self.uir_rec.record_use(RegKind::Pos, &reg, &parts[0], span.line);
                    self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
                    let dest = self.temp();
                    self.emit(&format!("position_get_{axis}"), vec![dest.clone(), Arg::Name(reg)], span)?;
                    return Ok(Scaled::Lang(dest));
                }
            }
            if matches!(axis.as_str(), "x" | "y" | "z") && prefix.len() >= 2 {
                if let Some(index) = self.vector_property(prefix) {
                    let prop = self.data.properties[index].clone();
                    let vector_path = Path { parts: path.parts[..prefix.len()].to_vec(), span };
                    let pos = self.vector_get(&vector_path, &prop)?;
                    self.emit("set_fixed_point_multiplier", vec![Arg::Int(1000)], span)?;
                    let dest = self.temp();
                    self.emit(&format!("position_get_{axis}"), vec![dest.clone(), pos], span)?;
                    return Ok(Scaled::Lang(dest));
                }
            }
        }
        if let Some(hit) = self.find_property_for(&parts, None, props::PropRole::Get) {
            let prop = self.data.properties[hit.prop].clone();
            if prop.get.is_empty() && !prop.cond.is_empty() {
                // A yes/no property read as a value: the number 1 when its condition holds, 0 otherwise.
                let dest = self.temp();
                self.emit("assign", vec![dest.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                let subst = Subst { object: Some(path), value: None, args: Vec::new() };
                self.emit_steps(&prop.cond, &subst, span)?;
                self.emit("assign", vec![dest.clone(), Arg::Int(1000)], span)?;
                self.emit("try_end", Vec::new(), span)?;
                return Ok(Scaled::Lang(dest));
            }
            if prop.get.is_empty() {
                return Err(self.error(span, &format!("'{}' has no value", prop.path)));
            }
            if prop.vector {
                // A vector used as a number is its length (metres): the distance from the origin.
                let pos = self.vector_get(path, &prop)?;
                let prev_pins = self.pos_pins.len();
                if let Arg::Name(reg) = &pos {
                    self.pos_pins.push(reg.clone());
                }
                let origin = self.pos_reg(span);
                let drained: Vec<String> = self.pos_pins.split_off(prev_pins);
                let origin = origin?;
                self.emit("init_position", vec![origin.clone()], span)?;
                let dest = self.temp();
                self.emit("get_distance_between_positions", vec![dest.clone(), pos, origin], span)?;
                // Mint liveness (W8-2 pin hook): the pinned position was read
                // by the distance operation just emitted, so its mint dies here.
                let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
                for name in &drained {
                    if seen.insert(name.as_str()) {
                        if let Some(mint) = self.uir_rec.latest_mint(RegKind::Pos, name) {
                            self.uir_rec.record_mint_dead(mint);
                        }
                    }
                }
                self.emit("val_mul", vec![dest.clone(), Arg::Int(10)], span)?; // centimetres → thousandths of a metre
                return Ok(Scaled::Lang(dest));
            }
            let dest = self.dest_for(&prop, span)?;
            let subst = Subst { object: Some(path), value: Some(dest.clone()), args: Vec::new() };
            self.emit_steps(&prop.get, &subst, span)?;
            if prop.unit.as_deref() == Some("int") && !raw && self.getter_kind(&parts).is_none() {
                // The engine's whole units → the language's thousandths (an object's id stays as it is).
                self.emit("val_mul", vec![dest.clone(), Arg::Int(1000)], span)?;
                return Ok(Scaled::Lang(dest));
            }
            return Ok(Scaled::Engine(dest));
        }
        // A function name as a value (slice 1): the script's index, carried by an
        // fn-typed parameter or local to an indirect call. An inline fn has no
        // script of its own to carry; a flow fn cannot travel as a plain value.
        if let Some((script, _, _)) = self.user_fn(&parts) {
            if self.inline_key(&parts).is_some() {
                return Err(self.error(
                    span,
                    &format!(
                        "`{}` is an inline function: it has no script of its own to carry as a value; call it by name",
                        parts.join(".")
                    ),
                ));
            }
            self.plain_flow_call(&parts, span)?;
            return Ok(Scaled::Engine(Arg::ScriptIndex(script)));
        }
        // A kit constant by its easy name (`ca.strength`): the engine's value, as it is. The atlas must know it.
        if let Some(native) = kit::kit_constant(&parts.join(".")) {
            if self.atlas.constant(native).is_some() {
                return Ok(Scaled::Engine(Arg::Name(native.to_owned())));
            }
        }
        // `t.occupation`: a slot of the kit's own (`slot_troop_occupation`), the engine's value as it is.
        if let Some((kind, native)) = self.kit_slot_target(&parts) {
            let object = self.object_of(path)?;
            let dest = self.temp();
            self.emit(&format!("{kind}_get_slot"), vec![dest.clone(), object, Arg::Name(native)], span)?;
            return Ok(Scaled::Engine(dest));
        }
        let name = parts.join(".");
        let advice = self.suggest(&parts);
        let message = if advice.is_empty() {
            format!(
                "'{name}' is not a Native operation, kit constant or local variable\n\
                 `uw browse` lists every Native operation"
            )
        } else {
            format!("'{name}' is not a Native operation, kit constant or local variable{advice}")
        };
        Err(self.error_coded(crate::error::E0001_UNKNOWN_NAME, span, &message))
    }

    pub(super) fn call_value(&mut self, call: &Call) -> Result<Arg, Error> {
        if let Some(call) = self.player_call(call)? {
            return self.call_value(&call);
        }
        if let [name] = call.callee.parts.as_slice() {
            if self.classes.contains_key(&name.text) && self.user_fn(std::slice::from_ref(&name.text)).is_none() {
                return self.class_new(&name.text.clone(), call);
            }
        }
        if let Some(kinds) = self.call_tuple(call) {
            return Err(self.tuple_as_number(call, kinds.len()));
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(error) = self.flow_none_use(&parts, call.span) {
            return Err(error);
        }
        // An fn-typed local shadows a top-level function of the same name: the
        // caller supplied this function value, so the call goes through it, not
        // through the named function it happens to share a name with.
        if parts.len() == 1 {
            if let Some(tyfn) = self.fn_type_of_local(&parts[0]) {
                if let crate::ty::Ty::Fn { ret, .. } = &tyfn {
                    if matches!(**ret, crate::ty::Ty::Unit) {
                        return Err(self.error(
                            call.span,
                            &format!("'{}' returns no value: call it as a statement of its own", parts[0]),
                        ));
                    }
                }
                self.emit_indirect_call(&parts[0], &tyfn, call)?;
                let dest = self.temp();
                self.emit("assign", vec![dest.clone(), Arg::Reg(0)], call.span)?;
                return Ok(dest);
            }
        }
        if self.inline_key(&parts).is_some() {
            if !self.user_fn(&parts).is_some_and(|(_, _, has_ret)| has_ret) {
                return Err(self.error(
                    call.span,
                    &format!("'{}' returns no value: call it as a statement of its own", parts.join(".")),
                ));
            }
            return self.inline_call(&parts, call, InlineUse::Value).map(|v| v.unwrap_or(Arg::Int(0)));
        }
        if self.pos_fn(&parts) {
            return Err(self.error(
                call.span,
                &format!(
                    "`{0}()` gives a pos (a place and a facing), not a number\n\
                     keep it: `let p = {0}(…)` and read `p.x`, `p.y` or `p.z`",
                    parts.join(".")
                ),
            ));
        }
        if let Some((script, arity, has_ret)) = self.user_fn(&parts) {
            if !has_ret {
                return Err(self.error(
                    call.span,
                    &format!("'{}' returns no value: call it as a statement of its own", parts.join(".")),
                ));
            }
            self.emit_user_call(&parts, &script, arity, call)?;
            if let Some(reg) = self.text_fn_reg(&parts) {
                // a `-> text` function's answer is in the return string register until the next call
                return Ok(Arg::Name(reg));
            }
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Reg(0)], call.span)?;
            return Ok(dest);
        }
        if let Some(script) = self.kit_script(&parts) {
            // a kit script's answer is in reg0, as the engine holds it
            self.emit_kit_script(&script, call)?;
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Reg(0)], call.span)?;
            return Ok(dest);
        }
        // Slice 1 (fn-value, B3.6): an fn-typed local is called above, before any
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
        let makes_object = self.call_kind(call).is_some();
        let (prop, args) = self.resolve_call(call)?;
        let object = Some(&call.callee);
        if !prop.get.is_empty() {
            if prop.vector {
                return Err(self.pos_as_number(&prop.path, call.span));
            }
            let dest = self.dest_for(&prop, call.span)?;
            let subst = Subst { object, value: Some(dest.clone()), args };
            self.emit_steps(&prop.get, &subst, call.span)?;
            if prop.unit.as_deref() == Some("int") && !makes_object {
                self.emit("val_mul", vec![dest.clone(), Arg::Int(1000)], call.span)?;
            }
            return Ok(dest);
        }
        if !prop.cond.is_empty() {
            let dest = self.temp();
            self.emit("assign", vec![dest.clone(), Arg::Int(0)], call.span)?;
            self.emit("try_begin", Vec::new(), call.span)?;
            let subst = Subst { object, value: None, args };
            self.emit_steps(&prop.cond, &subst, call.span)?;
            // true is the number 1, held as 1000 like `true` and a condition's value (`key.held(alt) == true`)
            self.emit("assign", vec![dest.clone(), Arg::Int(1000)], call.span)?;
            self.emit("try_end", Vec::new(), call.span)?;
            return Ok(dest);
        }
        if !prop.run.is_empty() {
            return Err(self.error(
                call.span,
                &format!("'{}' is an action: write it as a statement of its own, it has no value", prop.path),
            ));
        }
        Err(self.error(call.span, &format!("'{}' has no value", prop.path)))
    }

    /// `"Gold: {gold}"` → a quick string the engine fills in when it shows it. A number goes into one of
    /// the compiler's own registers (`reg52..reg59`, never used by Native) as whole units; a text value is
    /// inlined (a literal) or referenced by its string register (`{s27}`..`{s37}`). Registers never show (CORE-v0 §4).
    pub(super) fn text_value(&mut self, parts: &[TextPart], span: Span) -> Result<Arg, Error> {
        // the string registers this text reads stay pinned until it is whole, so a later part never gets one
        let pins = self.str_pins.len();
        let result = self.text_value_parts(parts, pins, span);
        let drained: Vec<String> = self.str_pins.split_off(pins);
        // Mint liveness (W8-2 pin hook): the text is whole now — its parts are
        // embedded in the returned literal — so the pinned string mints die here.
        let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for name in &drained {
            if seen.insert(name.as_str()) {
                if let Some(mint) = self.uir_rec.latest_mint(RegKind::Text, name) {
                    self.uir_rec.record_mint_dead(mint);
                }
            }
        }
        result
    }

    fn text_value_parts(&mut self, parts: &[TextPart], pins: usize, span: Span) -> Result<Arg, Error> {
        let mut text = String::from("@");
        let mut regs = 0usize;
        let num_pool_len = self.data.registers.numeric.uw_pool.len();
        // numbers go into their registers only once every part is worked out: a later part may call UW code
        // that reuses the same registers, so until then each value waits in a local (or a global, which holds)
        let mut pending: Vec<(u8, Arg)> = Vec::new();
        for part in parts {
            match part {
                TextPart::Literal(literal) => text.push_str(literal),
                TextPart::Expr(expr) if self.is_kit_global(expr) => {
                    // a kit global or slot already holds whole units: shown as it is
                    if regs == num_pool_len {
                        return Err(self.error(span, &format!("a text can show at most {num_pool_len} numbers; split it into two texts")));
                    }
                    let reg = self.data.registers.numeric.uw_pool[self.next_text_reg % num_pool_len] as u8;
                    self.next_text_reg += 1;
                    regs += 1;
                    let raw = self.expr(expr)?;
                    let held = self.hold_for_text(raw, span)?;
                    pending.push((reg, held));
                    text.push_str(&format!("{{reg{reg}}}"));
                }
                TextPart::Expr(expr) => {
                    let calls = self.text_clobbers;
                    let value = self.expr(expr)?;
                    if self.str_pins.len() > pins && self.text_clobbers != calls {
                        // the call ran other UW code that reused the registers this text already reads
                        return Err(self.error(
                            expr.span(),
                            "this part calls a function after an earlier text value of the same text, and the call \
                             reuses the string registers; put the call first, or show it in a text of its own",
                        ));
                    }
                    match &value {
                        Arg::Name(name) if is_str_reg(name) => self.str_pins.push(name.clone()),
                        Arg::Text(inner) => {
                            for reg in str_refs(inner) {
                                self.str_pins.push(reg);
                            }
                        }
                        _ => {}
                    }
                    match value {
                        Arg::Text(inner) => text.push_str(inner.strip_prefix('@').unwrap_or(&inner)),
                        Arg::Name(name) if is_str_reg(&name) => {
                            text.push('{');
                            text.push_str(&name);
                            text.push('}');
                        }
                        number => {
                            if regs == num_pool_len {
                                return Err(self.error(
                                    span,
                                    &format!("a text can show at most {num_pool_len} numbers; split it into two texts"),
                                ));
                            }
                            // Rotating over the whole build keeps two texts of one operation apart.
                            let reg = self.data.registers.numeric.uw_pool[self.next_text_reg % num_pool_len] as u8;
                            self.next_text_reg += 1;
                            regs += 1;
                            let whole = self.to_engine(number, span)?;
                            let held = self.hold_for_text(whole, span)?;
                            pending.push((reg, held));
                            text.push_str(&format!("{{reg{reg}}}"));
                        }
                    }
                }
            }
        }
        for (reg, value) in pending {
            self.emit("assign", vec![Arg::Reg(reg), value], span)?;
        }
        Ok(Arg::Text(text))
    }

    /// A number a text shows, kept where a later call in the same text cannot change it: a constant, a global
    /// or a local stays as it is; anything else (a register a call answered in) is copied into a local first.
    fn hold_for_text(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        if matches!(value, Arg::Int(_) | Arg::Global(_) | Arg::Local(_)) {
            return Ok(value);
        }
        let held = self.temp();
        self.emit("assign", vec![held.clone(), value], span)?;
        Ok(held)
    }

    pub(super) fn arith_expr(&mut self, op: BinOp, left: &Expr, right: &Expr, span: Span) -> Result<Arg, Error> {
        match op {
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                self.bit_op_expr(op, left, right, span)
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Or | BinOp::And
            | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let left = self.lang_value(left)?;
                let left = self.kept_over(left, right, span)?;
                let right = self.lang_value(right)?;
                let name = match arith_name(op) {
                    Some(name) => name,
                    None => return Err(self.error(span, "this operator has no value")),
                };
                self.arith(left, name, right, span)
            }
        }
    }

    /// Folds two numbers; otherwise writes the operation into a fresh local, keeping thousandths scale.
    pub(super) fn arith(&mut self, left: Arg, name: &str, right: Arg, span: Span) -> Result<Arg, Error> {
        if is_text_arg(&left) || is_text_arg(&right) {
            return Err(self.error(span, "a text is not a number: it cannot be added, taken away, multiplied or divided"));
        }
        if (name == "store_div" || name == "store_mod") && matches!(right, Arg::Int(0)) {
            return Err(self.error(span, "division by zero"));
        }
        if let (Arg::Int(left), Arg::Int(right)) = (&left, &right) {
            // Checked, like the bit-op fold below: an overflowing constant fold is a named
            // error, never a silent wrap to a different number than the runtime op would hold.
            let folded: Option<Option<i64>> = match name {
                "store_add" => Some(left.checked_add(*right)),
                "store_sub" => Some(left.checked_sub(*right)),
                "store_mul" => Some(i64::try_from((*left as i128 * *right as i128) / 1000).ok()),
                "store_div" => Some(i64::try_from((*left as i128 * 1000) / (*right as i128)).ok()),
                "store_mod" => Some(left.checked_rem(*right)),
                _ => None,
            };
            if let Some(folded) = folded {
                return folded
                    .map(Arg::Int)
                    .ok_or_else(|| self.error(span, "this number is too large for the engine"));
            }
        }
        let dest = self.temp();
        match name {
            "store_mul" => {
                self.emit("store_mul", vec![dest.clone(), left, right], span)?;
                self.emit("val_div", vec![dest.clone(), Arg::Int(1000)], span)?;
            }
            "store_div" => {
                self.emit("store_mul", vec![dest.clone(), left, Arg::Int(1000)], span)?;
                self.emit("val_div", vec![dest.clone(), right], span)?;
            }
            _ => {
                self.emit(name, vec![dest.clone(), left, right], span)?;
            }
        }
        Ok(dest)
    }

    /// `&`, `|`, `^`, `<<`, `>>` on expressions: kit constants and other engine values stay raw (never
    /// divided by 1000), while UW numbers are converted to whole numbers via [`Self::whole`].
    pub(super) fn bit_op_expr(&mut self, op: BinOp, left: &Expr, right: &Expr, span: Span) -> Result<Arg, Error> {
        let a = self.whole_expr(left, span)?;
        let a = self.kept_over(a, right, span)?;
        let b = self.whole_expr(right, span)?;
        self.bit_op_whole(op, a, b, span)
    }

    /// `x + f()` where `f` may change the variable `x`: the left side's value as it was before the call.
    fn kept_over(&mut self, left: Arg, right: &Expr, span: Span) -> Result<Arg, Error> {
        let mut runs_code = false;
        visit_calls(right, &mut |call| {
            let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
            // A call through an fn-typed local runs code too: its target may
            // write the very global the left side read.
            runs_code |= self.user_fn(&parts).is_some()
                || parts.first().is_some_and(|first| first == "script")
                || (parts.len() == 1 && self.fn_type_of_local(&parts[0]).is_some());
        });
        if !runs_code || !matches!(left, Arg::Global(_)) {
            return Ok(left);
        }
        let held = self.temp();
        self.emit("assign", vec![held.clone(), left], span)?;
        Ok(held)
    }

    fn whole_expr(&mut self, value: &Expr, span: Span) -> Result<Arg, Error> {
        match self.scaled_value(value)? {
            Scaled::Engine(arg) => {
                if is_text_arg(&arg) {
                    return Err(self.error(span, "a text is not a number: bit operations take whole numbers"));
                }
                Ok(arg)
            }
            Scaled::Lang(arg) => {
                if is_text_arg(&arg) {
                    return Err(self.error(span, "a text is not a number: bit operations take whole numbers"));
                }
                self.whole(arg, span)
            }
        }
    }

    fn bit_op_whole(&mut self, op: BinOp, a: Arg, b: Arg, span: Span) -> Result<Arg, Error> {
        let shift_ok = |n: i64| (0..63).contains(&n);
        if let (Arg::Int(a), Arg::Int(b)) = (&a, &b) {
            let (a, b) = (*a, *b);
            let value = match op {
                BinOp::BitAnd => a & b,
                BinOp::BitOr => a | b,
                BinOp::BitXor => a ^ b,
                BinOp::Shl | BinOp::Shr if !shift_ok(b) => {
                    return Err(self.error(span, &format!("a shift moves 0 to 62 places, not {b}")));
                }
                BinOp::Shl => a.checked_shl(b as u32).unwrap_or(0),
                _ => a >> b,
            };
            return value
                .checked_mul(1000)
                .map(Arg::Int)
                .ok_or_else(|| self.error(span, "this number is too large for the engine"));
        }
        if let (BinOp::Shl | BinOp::Shr, Arg::Int(b)) = (op, &b) {
            if !shift_ok(*b) {
                return Err(self.error(span, &format!("a shift moves 0 to 62 places, not {b}")));
            }
        }
        let dest = self.temp();
        match op {
            BinOp::BitAnd => self.emit("store_and", vec![dest.clone(), a, b], span)?,
            BinOp::BitOr => self.emit("store_or", vec![dest.clone(), a, b], span)?,
            BinOp::BitXor => {
                let both = self.temp();
                self.emit("store_and", vec![both.clone(), a.clone(), b.clone()], span)?;
                self.emit("store_or", vec![dest.clone(), a, b], span)?;
                self.emit("val_sub", vec![dest.clone(), both], span)?;
            }
            _ => {
                let shift = if op == BinOp::Shl { "val_lshift" } else { "val_rshift" };
                self.emit("assign", vec![dest.clone(), a], span)?;
                self.emit(shift, vec![dest.clone(), b], span)?;
            }
        }
        self.emit("val_mul", vec![dest.clone(), Arg::Int(1000)], span)?;
        Ok(dest)
    }

    /// A UW number (thousandths) as the whole number a bit operation takes; a constant with a fraction is an error.
    pub(super) fn whole(&mut self, value: Arg, span: Span) -> Result<Arg, Error> {
        if let Arg::Int(milli) = value {
            if milli % 1000 != 0 {
                return Err(self.error(
                    span,
                    &format!("bit operations take whole numbers, not {}", record_milli(milli)),
                ));
            }
        }
        self.to_engine(value, span)
    }
}

/// The string registers a quick string reads (`"@{s27} and {s28}"` → `s27`, `s28`).
pub(super) fn str_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        if is_str_reg(&rest[..close]) {
            out.push(rest[..close].to_owned());
        }
        rest = &rest[close + 1..];
    }
    out
}
