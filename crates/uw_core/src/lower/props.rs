//! Property entries (`kit-meta/core/properties.toml`): finding the entry for a path or call and emitting its steps.

use super::*;

/// Which capability of a kit property a lookup site needs (used to disambiguate untyped bare
/// locals and Native globals: e.g. `ui.size` is the only setter named `size`, while `party.size`
/// is the only getter named `size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PropRole {
    Any,
    Get,
    Set,
    Run,
    Cond,
}

impl PropRole {
    fn prop_matches(self, prop: &Property) -> bool {
        let has_obj = |steps: &[Step]| steps.iter().any(|s| s.args.iter().any(|a| a == "{object}"));
        match self {
            PropRole::Any => true,
            PropRole::Get => has_obj(&prop.get) || has_obj(&prop.cond),
            PropRole::Set => has_obj(&prop.set),
            PropRole::Run => has_obj(&prop.run),
            PropRole::Cond => has_obj(&prop.cond),
        }
    }
}

impl Ctx<'_> {
    /// The property a call names, with its arguments.
    pub(super) fn resolve_call(&mut self, call: &Call) -> Result<(Property, Vec<(String, SubArg)>), Error> {
        self.resolve_call_for(call, PropRole::Any)
    }

    pub(super) fn resolve_call_for(
        &mut self,
        call: &Call,
        role: PropRole,
    ) -> Result<(Property, Vec<(String, SubArg)>), Error> {
        self.no_names(call)?;
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some(hit) = self
            .find_property_for(&parts, Some(call.args.len()), role)
            .or_else(|| {
                (role != PropRole::Any)
                    .then(|| self.find_property_for(&parts, Some(call.args.len()), PropRole::Any))
                    .flatten()
            })
        else {
            // `var display: ui` hides the kit's `display.message(…)`: say so instead of a bare "unknown".
            let head = &parts[0];
            let own = self.local(head).is_some()
                || self.global_kinds.contains_key(&(self.feature.clone(), head.clone()))
                || self.globals.contains_key(&(self.feature.clone(), head.clone()));
            let kit_word = self.data.properties.iter().any(|prop| prop.path.split('.').next() == Some(head.as_str()));
            if own && kit_word && parts.len() >= 2 {
                return Err(self.error(
                    call.span,
                    &format!(
                        "'{head}' is a name of yours here, so `{}` looks for one of its properties; the kit's `{head}.{}` is hidden by it: give your '{head}' another name",
                        parts.join("."),
                        parts[1..].join(".")
                    ),
                ));
            }
            return Err(self.error(call.span, &format!("unknown property '{}()'{}", parts.join("."), self.suggest(&parts))));
        };
        let prop = self.data.properties[hit.prop].clone();
        let args = self.call_bindings(&prop, &call.args, call.span)?;
        Ok((prop, args))
    }

    /// Binds call arguments to the placeholders of the pattern; a bare name stays a name (`key.held(alt)`).
    pub(super) fn call_bindings(
        &mut self,
        prop: &Property,
        args: &[Expr],
        span: Span,
    ) -> Result<Vec<(String, SubArg)>, Error> {
        let names = placeholders(&prop.path);
        if names.len() != args.len() {
            return Err(self.error(
                span,
                &format!("'{}' takes {} argument(s)", prop.path, names.len()),
            ));
        }
        let mut out = Vec::with_capacity(names.len());
        let prev_pins = self.pos_pins.len();
        let result = (|| -> Result<(), Error> {
            for (name, arg) in names.into_iter().zip(args) {
                if prop.kit {
                    // A kit action's parameter takes the engine's own value: an id as it is, a number in
                    // whole units, a text through a string register (CORE-v0 §4).
                    let value = match (kit::param_unit(&name), arg) {
                        ("position", other) => {
                            let pos = self.position_value(other, span)?;
                            if let Arg::Name(reg) = &pos {
                                self.pos_pins.push(reg.clone());
                            }
                            pos
                        }
                        ("text", other) => {
                            let value = self.expr(other)?;
                            self.unit_value(value, Some("text"), span)?
                        }
                        ("fixed", other) => self.expr(other)?,
                        (_, Expr::Path(path)) => self.value_path_in(path, true)?,
                        (_, other) => self.engine_value(other)?,
                    };
                    out.push((name, SubArg::Arg(value)));
                    continue;
                }
                let sub = match arg {
                    Expr::Path(path) if path.parts.len() == 1 && self.is_bare_name(&path.parts[0].text) => {
                        let text = path.parts[0].text.clone();
                        SubArg::Name(prop.aliases.get(&text).cloned().unwrap_or(text))
                    }
                    // a vocabulary step passes its argument to the engine: `true` there is the engine's 1
                    Expr::Bool { value, .. } => SubArg::Arg(Arg::Int(i64::from(*value))),
                    other => SubArg::Arg(self.expr(other)?),
                };
                out.push((name, sub));
            }
            Ok(())
        })();
        self.pos_pins.truncate(prev_pins);
        // Mint liveness: deliberately no hook here. The pinned positions
        // leave in `out` (through `resolve_call`) and are consumed only by
        // the caller's `emit_steps`, emitted after this returns; ending
        // their mints at this truncate would close the intervals before
        // that use. The consuming site owns the death (the vector-call
        // caller re-pins the arguments and ends them after its steps; the
        // other callers keep the ops-segment fallback).
        result?;
        Ok(out)
    }

    /// A name that stands for itself (not a local, a global or a constant of this feature).
    pub(super) fn is_bare_name(&self, name: &str) -> bool {
        let key = (self.feature.clone(), name.to_owned());
        self.local(name).is_none() && !self.globals.contains_key(&key) && !self.consts.contains_key(&key)
    }

    /// The entry whose pattern names the path's last part, with the pattern's other parts ending the object
    /// (`player.agent.speed` matches `agent.speed`). A longer pattern wins.
    pub(super) fn find_property(&self, parts: &[String], arity: Option<usize>) -> Option<Hit> {
        self.find_property_for(parts, arity, PropRole::Any)
    }

    pub(super) fn find_property_for(
        &self,
        parts: &[String],
        arity: Option<usize>,
        role: PropRole,
    ) -> Option<Hit> {
        let last = parts.last()?;
        let object = &self.kind_words(&parts[..parts.len() - 1]);
        let mut best: Option<(usize, usize)> = None;
        for (index, prop) in self.data.properties.iter().enumerate() {
            let pattern: Vec<&str> = prop.path.split('.').collect();
            let (name, count) = match pattern.last() {
                Some(last) => match call_signature(last) {
                    Some((name, count)) => (name, count),
                    None => ((*last).to_owned(), 0),
                },
                None => continue,
            };
            if name != *last {
                continue;
            }
            match arity {
                Some(arity) if arity != count => continue,
                // A value or a place never matches a call pattern (`scene.jump({entry_no})`).
                None if pattern.last().is_some_and(|last| last.contains('(')) => continue,
                _ => {}
            }
            let prefix = &pattern[..pattern.len() - 1];
            if prefix.len() > object.len() {
                continue;
            }
            let tail = &object[object.len() - prefix.len()..];
            // `troop.player.name` matches `troop.name`: the object is a kit thing, and only the words of its
            // own kind apply to it (`player.face_keys` is a multiplayer player's, not `troop.player`'s).
            let matches = if object.len() == 2 && self.record_ref(object).is_some() {
                prefix.len() == 1 && object[0] == prefix[0]
            } else {
                prefix.iter().zip(tail).all(|(a, b)| *a == b.as_str())
            };
            if !matches {
                continue;
            }
            if best.is_none_or(|(_, len)| pattern.len() > len) {
                best = Some((index, pattern.len()));
            }
        }
        if best.is_none() {
            // Bare-local kind inference: a path on one untyped local (`player_agent.equip_item`)
            // whose tail names exactly one subject's property (for this role) takes that subject —
            // the local is read as holding that kind for this lookup (stateless: the same inference
            // re-derives at every use). A tail several subjects carry (`position`, `name`)
            // stays unknown, and a typed local is never overridden.
            if let Some(hit) = self.infer_bare_local_property(parts, arity, role) {
                return Some(hit);
            }
        }
        best.map(|(prop, _)| Hit { prop })
    }

    /// The unique-subject property an untyped bare local (`a.equip_item`) or Native global
    /// (`global.g_presentation_obj_1.size`) names, if exactly one subject carries that tail
    /// for `role` (after the same arity rule as [`Self::find_property`]).
    fn infer_bare_local_property(
        &self,
        parts: &[String],
        arity: Option<usize>,
        role: PropRole,
    ) -> Option<Hit> {
        let tail = match parts {
            [name, tail] if self.local(name).is_some() && self.local_kind(name).is_none() => tail,
            [g, name, tail]
                if g == "global" && self.local("global").is_none() && self.atlas.has_global(name) =>
            {
                tail
            }
            _ => return None,
        };
        let mut found: Option<(usize, &str)> = None;
        for (index, prop) in self.data.properties.iter().enumerate() {
            if !role.prop_matches(prop) {
                continue;
            }
            let pattern: Vec<&str> = prop.path.split('.').collect();
            let (word, count) = match pattern.last() {
                Some(last) => match call_signature(last) {
                    Some((name, count)) => (name, count),
                    None => ((*last).to_owned(), 0),
                },
                None => continue,
            };
            if word != *tail || pattern.len() != 2 {
                continue;
            }
            match arity {
                Some(arity) if arity != count => continue,
                None if pattern.last().is_some_and(|last| last.contains('(')) => continue,
                _ => {}
            }
            let subject = pattern[0];
            match found {
                None => found = Some((index, subject)),
                Some((_, known)) if known == subject => {
                    // A second property of the same subject with the same tail: ambiguous.
                    return None;
                }
                Some(_) => return None,
            }
        }
        found.map(|(prop, _)| Hit { prop })
    }

    /// Emits the operations of a property entry.
    pub(super) fn emit_steps(&mut self, steps: &[Step], subst: &Subst, span: Span) -> Result<(), Error> {
        for step in steps {
            let mut args = Vec::with_capacity(step.args.len());
            for token in &step.args {
                args.push(self.template(token, subst, span)?);
            }
            self.emit(&step.op, args, span)?;
        }
        Ok(())
    }

    /// One template argument: a whole placeholder substitutes a value or a name, otherwise the text is
    /// filled in (`key_{key}` → `key_left_alt`).
    pub(super) fn template(&mut self, token: &str, subst: &Subst, span: Span) -> Result<Arg, Error> {
        if let Some(name) = whole_placeholder(token) {
            if name == "object" {
                return match subst.object {
                    Some(path) => self.object_of(path),
                    None => Err(self.error(span, "this entry needs an object in front of the property")),
                };
            }
            if let Some(arg) = subst.arg(name) {
                return Ok(arg.clone());
            }
            if let Some(text) = subst.text(name) {
                return self.literal(text, span);
            }
            return Err(self.error(span, &format!("'{{{name}}}' is not available here")));
        }
        let name = substitute_text(token, subst).map_err(|missing| {
            self.error(span, &format!("'{{{missing}}}' cannot be written inside a name"))
        })?;
        self.literal(&name, span)
    }

    /// A literal template argument: `@text` (a quick string), a global (`$uw_x`), a number, or an atlas name.
    pub(super) fn literal(&mut self, token: &str, span: Span) -> Result<Arg, Error> {
        if token.starts_with('@') {
            return Ok(Arg::Text(token.to_owned())); // a quick string keeps its `@`, like `text_value`
        }
        if let Some(name) = token.strip_prefix('$') {
            if token == time::CLOCK_MS {
                self.mission_clock = true; // `mission.time` reads the saved clock: keep it moving
            }
            return Ok(Arg::Global(format!("${name}")));
        }
        if let Ok(number) = token.parse::<i64>() {
            return Ok(Arg::Int(number));
        }
        if self.atlas.constant(token).is_some() || self.atlas.entry_by_id(token).is_some() {
            return Ok(Arg::Name(token.to_owned()));
        }
        Err(self.error(span, &format!("the atlas has no '{token}'")))
    }

    /// A UW value in the unit the property declares (CORE-v0 §4).
    pub(super) fn unit_value(&mut self, value: Arg, unit: Option<&str>, span: Span) -> Result<Arg, Error> {
        match unit {
            // The engine counts whole units; UW numbers are thousandths.
            Some("int") => match value {
                Arg::Int(milli) => Ok(Arg::Int(milli / 1000)),
                // A text is already the engine's form (see `to_engine`): never
                // divide a quick-string index into garbage.
                Arg::Text(_) => Ok(value),
                Arg::Name(ref name) if is_str_reg(name) => Ok(value),
                other => {
                    let temp = self.temp();
                    self.emit("store_div", vec![temp.clone(), other, Arg::Int(1000)], span)?;
                    Ok(temp)
                }
            },
            // A text goes in through one of the compiler's string registers: every kit operation that reads
            // a string reads a register (`troop_set_face_keys` reads nothing else in Native).
            Some("text") => match value {
                Arg::Text(text) => {
                    let reg = self.str_reg(span)?;
                    self.emit("str_store_string", vec![reg.clone(), Arg::Text(text)], span)?;
                    Ok(reg)
                }
                other => Ok(other),
            },
            // A percent is the number as written; a thing's id and a fixed-point number go in as they are.
            Some("percent" | "id" | "fixed") | None => Ok(value),
            Some(other) => {
                Err(self.error(span, &format!("unknown unit '{other}' (int, percent or text)")))
            }
        }
    }
}
