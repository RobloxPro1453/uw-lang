//! The registration pass: every file's declarations (variables, records, functions, …) are known before any body is lowered.

use super::*;

impl Ctx<'_> {
    /// Collects constants, functions, feature variables and object fields of every file before lowering starts.
    pub(super) fn declare(&mut self, files: &[File], errors: &mut Vec<Error>) {
        // Class names are kinds before any function's parameters are read (`fn f(c: Camp)`).
        self.register_class_names(files, errors);
        // Constants and user functions first: range bounds and cross-feature calls may name them.
        for file in files {
            for item in &file.items {
                match item {
                    Item::Const { name, value, span, live } => {
                        let key = (file.feature.clone(), name.text.clone());
                        if self.consts.insert(key, value.clone()).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: if *live {
                                    format!("`let` '{}' is declared twice", name.text)
                                } else {
                                    format!("constant '{}' is declared twice", name.text)
                                },
                                ..Default::default()
                            });
                        }
                    }
                    Item::Fn {
                        inline,
                        name,
                        params,
                        param_kinds,
                        param_defaults,
                        ret_kind,
                        ret_tuple,
                        max,
                        body,
                        span,
                    } => {
                        if let Some(error) =
                            self.declare_flow(file, *inline, name, params, max.as_ref(), body)
                        {
                            errors.push(error);
                        }
                        if *inline {
                            for kind in param_kinds.iter().flatten() {
                                if let Some(message) = self.param_type_problem(&kind.text) {
                                    errors.push(Error { code: "",
                                        file: file.feature.clone(),
                                        line: kind.span.line,
                                        message,
                                        span: Some((kind.span.start, kind.span.end)),
                                    });
                                }
                            }
                            let inferred =
                                matches!(self.fn_tuple(&name.text, ret_tuple, body), Ok(Some(_)));
                            let problem = if inferred && ret_tuple.is_empty() {
                                Some("an inline function cannot give a tuple; write a plain `fn`")
                            } else {
                                inline_body_problem(ret_tuple, body)
                            };
                            if let Some(message) = problem {
                                errors.push(Error { code: "",
                                    file: file.feature.clone(),
                                    line: name.span.line,
                                    message: format!("inline fn '{}': {message}", name.text),
                                    span: Some((name.span.start, name.span.end)),
                                });
                            }
                            self.inline_fns.insert(
                                (file.feature.clone(), name.text.clone()),
                                InlineFn {
                                    params: params.iter().map(|p| p.text.clone()).collect(),
                                    kinds: param_kinds
                                        .iter()
                                        .map(|k| {
                                            k.as_ref().map(|k| k.text.clone()).filter(|k| {
                                                !matches!(k.as_str(), "number" | "bool")
                                            })
                                        })
                                        .collect(),
                                    body: body.clone(),
                                },
                            );
                        }
                        if let Some(kind) = ret_kind {
                            let key = (file.feature.clone(), name.text.clone());
                            match kind.text.as_str() {
                                "number" if !*inline => {
                                    self.number_fns.insert(key);
                                }
                                "number" => {
                                    if !block_returns_value(body) {
                                        errors.push(Error { code: "",
                                            file: file.feature.clone(),
                                            line: name.span.line,
                                            message: "an `inline fn` with `-> number` must end with `return <expr>`".to_owned(),
                                            span: Some((name.span.start, name.span.end)),
                                        });
                                    }
                                }
                                "bool" => {
                                    self.bool_fns.insert(key);
                                }
                                "text" if !*inline => {
                                    self.text_fns.insert(key);
                                }
                                "pos" if !*inline => {
                                    self.pos_fns.insert(key);
                                }
                                "text" | "pos" => errors.push(Error { code: "",
                                    file: file.feature.clone(),
                                    line: kind.span.line,
                                    message: format!(
                                        "an `inline fn` cannot give back a {}: make it a plain `fn`",
                                        kind.text
                                    ),
                                    span: Some((kind.span.start, kind.span.end)),
                                }),
                                _ => {
                                    self.fn_kinds.insert(key, kind.text.clone());
                                }
                            }
                        }
                        for (default, kind) in param_defaults.iter().zip(param_kinds) {
                            let Some(default) = default else { continue };
                            if kind.as_ref().is_some_and(|k| is_list_kind(&k.text)) {
                                let at = default.span();
                                errors.push(Error { code: "",
                                    file: file.feature.clone(),
                                    line: at.line,
                                    message: "a list parameter has no default: a call always names the list".to_owned(),
                                    span: Some((at.start, at.end)),
                                });
                                continue;
                            }
                            if !is_plain_value(default) {
                                let at = default.span();
                                errors.push(Error { code: "",
                                    file: file.feature.clone(),
                                    line: at.line,
                                    message: "a parameter's default must be a plain value (`1`, `0.5`, `true`, \
                                              `-2`, `#FF0000`): it is written into every call that leaves it out"
                                        .to_owned(),
                                    span: Some((at.start, at.end)),
                                });
                            }
                        }
                        self.fn_params.insert(
                            (file.feature.clone(), name.text.clone()),
                            FnParams::new(params, param_kinds, param_defaults),
                        );
                        // C4.1 (K7): a `fn` whose first parameter is an object kind is that
                        // kind's method (`talker.is_lord()`), so its name may not be a kit
                        // word on that kind — the call would mean two things. The UFCS call
                        // resolution itself lives at the call sites (see `player_call` in
                        // `expr.rs`, beside `method_call` in `class.rs`); the declaration
                        // side — the first-parameter kind in `FnParams::kinds`, kept above —
                        // and this clash check are what `declare` owns.
                        if let Some(kind) = param_kinds.first().and_then(|k| k.as_ref()) {
                            let subject = kind.text.as_str();
                            let object_subject = !matches!(subject, "number" | "bool" | "text" | "pos")
                                && !is_list_kind(subject)
                                && !self.classes.contains_key(subject);
                            if object_subject {
                                if let Some(prop) =
                                    kit_word_on(subject, &name.text, &self.data.properties)
                                {
                                    errors.push(Error { code: "",
                                        file: file.feature.clone(),
                                        line: name.span.line,
                                        message: format!(
                                            "function '{}' cannot be a method on `{subject}`: the kit already \
                                             has `{prop}`, and a method call would mean two things; rename the function",
                                            name.text
                                        ),
                                        span: Some((name.span.start, name.span.end)),
                                    });
                                }
                            }
                        }
                        match self.fn_tuple(&name.text, ret_tuple, body) {
                            Ok(Some(kinds)) => {
                                self.fn_tuples
                                    .insert((file.feature.clone(), name.text.clone()), kinds);
                            }
                            Ok(None) => {}
                            Err((at, message)) => errors.push(Error { code: "",
                                file: file.feature.clone(),
                                line: at.line,
                                message,
                                span: (at.end > at.start).then_some((at.start, at.end)),
                            }),
                        }
                        let engine_params = engine_params(params, param_kinds);
                        if engine_params > 15 && !*inline {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!(
                                    "function '{}' has {} parameters (a list counts 3); the engine allows at most 15",
                                    name.text,
                                    engine_params
                                ),
                                ..Default::default()
                            });
                        }
                        let key = (file.feature.clone(), name.text.clone());
                        if block_is_pure(body) {
                            self.pure_fns.insert(key.clone());
                        }
                        let gives = block_returns_value(body)
                            || ret_kind
                                .as_ref()
                                .is_some_and(|k| matches!(k.text.as_str(), "bool" | "number"));
                        if self.fns.insert(key, (params.len(), gives)).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("function '{}' is declared twice", name.text),
                                ..Default::default()
                            });
                        }
                    }
                    Item::NewRecord {
                        kind,
                        id,
                        like,
                        body,
                        // C5.4: the body's `on`/`every` handlers are not fields — `body` alone is
                        // rendered below, so no handler code reaches the kit-layout text; the
                        // lowering (`items.rs`) turns them into this record's own triggers.
                        handlers: _,
                        span,
                    } => {
                        // W8-21: a partial `spawn_records` entry must fail here - the field is
                        // `raw`, so nothing downstream checks the kit tuple's completeness.
                        errors.extend(spawn_records_completeness_errors(file, body));
                        // Every atlas table is a record kind, `ref_tag`-less ones included
                        // (`info_pages`, `postfx_params`, `skins`, `dialogs`, `triggers`,
                        // `simple_triggers`): the reference a new record answers to is
                        // `<ref_tag>_<id>` where the atlas tags the table, `<id_prefix><id>`
                        // where it only prefixes (`ip_`, `pfx_`), and the bare id where the
                        // kit names records by themselves (`man`).
                        let found = self.atlas.tables.iter().find(|(table_name, _)| {
                            singular(table_name) == kind.text
                                || (table_name.as_str() == "music" && kind.text == "track")
                        });
                        // `town`, `castle`, `village` are parties: their reference takes the parties' tag
                        let is_party_kind =
                            matches!(kind.text.as_str(), "town" | "castle" | "village");
                        let table = found
                            .map(|(table_name, _)| table_name.clone())
                            .or_else(|| is_party_kind.then(|| "parties".to_owned()));
                        let reference = match found {
                            Some((_, t)) if t.ref_tag.is_some() => {
                                Some(format!("{}_{}", t.ref_tag.as_ref().unwrap(), id.text))
                            }
                            Some((_, t))
                                if t.id_prefix.as_ref().is_some_and(|p| !p.is_empty()) =>
                            {
                                Some(format!("{}{}", t.id_prefix.as_ref().unwrap(), id.text))
                            }
                            Some(_) => Some(id.text.clone()),
                            None if is_party_kind => Some(format!("p_{}", id.text)),
                            None => None,
                        };
                        match (reference, table) {
                            (Some(tag), Some(table)) => {
                                // C5.3: every written field is typed and checked against the kit's
                                // record schema (`kit-meta/records/<table>.toml`), with English
                                // errors and suggestions for unknown fields and wrong values.
                                super::records::validate_record(file, &kind.text, &table, body, errors);
                                if id.text.contains('{') {
                                    errors.push(super::records::unexpanded_template_error(file, id, &kind.text));
                                }
                                if let Err(message) = self.lock_appended_result(&table, &id.text) {
                                    errors.push(Error { code: "",
                                        file: file.feature.clone(),
                                        line: span.line,
                                        message,
                                        span: Some((span.start, span.end)),
                                    });
                                }
                                let key = (kind.text.clone(), id.text.clone());
                                if self
                                    .new_refs
                                    .insert(key, tag)
                                    .is_some()
                                {
                                    errors.push(Error {
                                        file: file.feature.clone(),
                                        line: span.line,
                                        message: format!(
                                            "{} '{}' is made twice",
                                            kind.text, id.text
                                        ),
                                        ..Default::default()
                                    });
                                }
                                self.new_records.push(crate::NewRecord {
                                    kind: kind.text.clone(),
                                    table,
                                    id: id.text.clone(),
                                    like: like.text.clone(),
                                    // `lib.rs`'s `NewRecord.body` is still the kit-layout text the record
                                    // layer reads; it is written here from the parsed fields (each field on
                                    // its own line, as the layout `uw new --from native` writes), not kept
                                    // as the raw text the parser used to pass through.
                                    body: record_body_text(&file.source, body),
                                    origin: format!("{}:{}", file.feature, span.line),
                                });
                            }
                            _ => errors.push(Error {
                                file: file.feature.clone(),
                                line: kind.span.line,
                                message: format!(
                                    "'{}' is not a kind of record the kit has",
                                    kind.text
                                ),
                                ..Default::default()
                            }),
                        }
                    }
                    Item::Menu { name, span, .. } => {
                        let key = (file.feature.clone(), name.text.clone());
                        let id = format!("mnu_uw_{}_{}", self.pre(&file.feature), name.text);
                        if self.menus.insert(key, id).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("menu '{}' is declared twice", name.text),
                                ..Default::default()
                            });
                        }
                    }
                    Item::Screen { name, span, .. } => {
                        let key = (file.feature.clone(), name.text.clone());
                        let id = format!("prsnt_uw_{}_{}", self.pre(&file.feature), name.text);
                        if self.screens.insert(key, id).is_some() {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: span.line,
                                message: format!("screen '{}' is declared twice", name.text),
                                ..Default::default()
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        self.declare_events(files, errors);
        self.check_live_lets(files, errors);
        // Pre-collect scalar object field identities so list-bound checks recognize scalars declared
        // after a list without altering slot allocation order.
        for file in files {
            for item in &file.items {
                let Item::Var(decl) = item else { continue };
                let Some(kind) = &decl.kind else { continue };
                match &decl.ty {
                    None => {
                        self.declared_scalars
                            .insert((slot_space(&kind.text).to_owned(), decl.name.text.clone()));
                    }
                    // `var troop.home: pos` is four scalar fields (`home__x` … `home__rot_z`)
                    Some(ty) if ty.name.text == "pos" && ty.size.is_none() && ty.of.is_none() => {
                        for column in ["x", "y", "z", "rot_z"] {
                            self.declared_scalars.insert((
                                slot_space(&kind.text).to_owned(),
                                format!("{}__{column}", decl.name.text),
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
        }
        for file in files {
            self.enter(file);
            for item in &file.items {
                if let Item::Class {
                    name,
                    max,
                    fields,
                    span,
                } = item
                {
                    if let Err(error) = self.declare_class(name, max, fields, *span) {
                        errors.push(error);
                    }
                    continue;
                }
                let Item::Var(decl) = item else { continue };
                let is_text = match &decl.ty {
                    Some(ty) => {
                        ty.name.text == "text"
                            && ty.size.is_none()
                            && ty.of.is_none()
                            && ty.max.is_none()
                    }
                    None => matches!(decl.init, Some(Expr::Text { .. })),
                };
                if is_text && decl.kind.is_none() {
                    if let Err(error) = self.declare_text(decl) {
                        errors.push(error);
                    }
                    continue;
                }
                if let Some(ty) = &decl.ty {
                    // kept texts in numbers (B2.3): `list[N] of text`, `var party.nick: text max N`
                    let text_list = ty.name.text == "list"
                        && ty.of.as_ref().is_some_and(|of| of.text == "text");
                    let text_field = ty.name.text == "text" && ty.size.is_none() && ty.of.is_none();
                    let result = if text_list {
                        self.text_list_len(ty)
                            .and_then(|len| self.declare_text_list(decl, len))
                    } else if let (true, Some(kind)) = (text_field, &decl.kind) {
                        self.declare_text_field(decl, kind, ty)
                    } else if let (true, Some(max)) = (text_field, &ty.max) {
                        Err(self.error(
                            max.span(),
                            "one text needs no `max`: write `var title: text`",
                        ))
                    } else if let Some(max) = &ty.max {
                        Err(self.error(max.span(), "`max` here is for a text on every object (`var party.nick: text max 256`)"))
                    } else {
                        self.declare_list(decl, ty)
                    };
                    if let Err(error) = result {
                        errors.push(error);
                    }
                    continue;
                }
                let range = match &decl.range {
                    Some((lo, hi)) => match (self.const_value(lo), self.const_value(hi)) {
                        (Ok(lo), Ok(hi)) => Some((lo, hi)),
                        (Err(error), _) | (_, Err(error)) => {
                            errors.push(error);
                            None
                        }
                    },
                    None => None,
                };
                match &decl.kind {
                    Some(kind) => {
                        let key = (kind.text.clone(), decl.name.text.clone());
                        if let Some(old) = self.fields.get(&key) {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "field '{}.{}' is already declared at {}:{}",
                                    kind.text, decl.name.text, old.file, old.line
                                ),
                                ..Default::default()
                            });
                            continue;
                        }
                        if self.field_lists.contains_key(&key) {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "'{}.{}' is already declared as a list",
                                    kind.text, decl.name.text
                                ),
                                ..Default::default()
                            });
                            continue;
                        }
                        let space = slot_space(&kind.text);
                        let end_table = format!("{LIST_END_LOCK}{space}");
                        let clashes_legacy_end =
                            decl.name.text.strip_suffix("_end").is_some_and(|stem| {
                                self.field_lists
                                    .keys()
                                    .any(|(lk, ln)| slot_space(lk) == space && ln == stem)
                                    && self.lock.get(&end_table, stem).is_none()
                                    && self.lock.get(space, &decl.name.text).is_some()
                            });
                        if clashes_legacy_end {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "'{}.{}' matches an existing legacy list-end entry in slots.lock; migrate or remove that legacy line first, or pick another name",
                                    kind.text, decl.name.text
                                ),
                                ..Default::default()
                            });
                            continue;
                        }
                        // C4.1 (K7): a field may not take a kit word's name on its kind
                        // (`var troop.gold` would shadow the kit's `troop.gold` reads).
                        if let Some(prop) = kit_word_on(&kind.text, &decl.name.text, &self.data.properties)
                            .or_else(|| {
                                (space != kind.text)
                                    .then(|| kit_word_on(space, &decl.name.text, &self.data.properties))
                                    .flatten()
                            })
                        {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "field '{}.{}' cannot use the kit's name `{prop}` on a {}: a read would \
                                     mean two things; rename the field",
                                    kind.text, decl.name.text, kind.text
                                ),
                                ..Default::default()
                            });
                            continue;
                        }
                        // C4.1 (`[base]`, `slots.rs` format 2): a real object field's slot
                        // sits at or above its kind's locked base (`[base] <space>`, the
                        // first free slot the kit scan found — `kit_highest_slot` from
                        // `kit-meta/slot_bases.toml`, A0.1). A format-2 lock that has no
                        // base for this space yet locks it now, at the first slot this
                        // space gives out; a format-1 lock keeps its old bytes exactly
                        // (`slots.rs`: no format-2 data, no format-2 text), so existing
                        // goldens do not move. `slot_for` (in `mod.rs`) is the one place
                        // every allocation path shares — list blocks, `pos` columns and
                        // text fields included; teaching it the base floor there is the
                        // general hook, this pre-seed covers the scalar declaration.
                        if self.lock.get(space, &decl.name.text).is_none() {
                            let above_kit =
                                self.highest_slot(&kind.text).saturating_add(1);
                            let above_lock = self
                                .lock
                                .highest(space)
                                .map_or(above_kit, |h| h.saturating_add(1));
                            let next = self.next_slot.get(space).copied().unwrap_or(above_kit);
                            let desired = above_kit.max(above_lock).max(next);
                            if let Some(base) = self.lock.base(space) {
                                if let Err(message) =
                                    self.lock.insert(space, &decl.name.text, desired.max(base))
                                {
                                    errors.push(Error { code: "",
                                        file: file.feature.clone(),
                                        line: decl.span.line,
                                        message,
                                        span: Some((decl.span.start, decl.span.end)),
                                    });
                                    continue;
                                }
                            } else if self.lock.lock_format() == 2 {
                                let first = self
                                    .lock
                                    .fields()
                                    .filter(|(locked_kind, _, _)| *locked_kind == space)
                                    .map(|(_, _, locked_slot)| locked_slot)
                                    .min()
                                    .unwrap_or(desired);
                                if let Err(message) = self.lock.set_base(space, first) {
                                    errors.push(Error {
                                        file: file.feature.clone(),
                                        line: decl.span.line,
                                        message,
                                        ..Default::default()
                                    });
                                    continue;
                                }
                            }
                        }
                        let slot = match self.slot_for_result(&kind.text, &decl.name.text) {
                            Ok(slot) => slot,
                            Err(message) => {
                                errors.push(Error { code: "",
                                    file: file.feature.clone(),
                                    line: decl.span.line,
                                    message,
                                    span: Some((decl.span.start, decl.span.end)),
                                });
                                continue;
                            }
                        };
                        if let Some(base) = self.lock.base(space) {
                            if slot < base {
                                errors.push(Error {
                                    file: file.feature.clone(),
                                    line: decl.span.line,
                                    message: format!(
                                        "field '{}.{}' has slot {slot} in slots.lock, but `[base] {space}` is {base}: \
                                         its number sits below the locked base (saved fields were numbered above it). \
                                         Delete its line from slots.lock to give it a free number (old saves lose \
                                         this field's value)",
                                        kind.text, decl.name.text
                                    ),
                                    ..Default::default()
                                });
                                continue;
                            }
                        }
                        let native_top = self.highest_slot(&kind.text);
                        if slot <= native_top {
                            errors.push(Error {
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message: format!(
                                    "field '{}.{}' has slot {slot} in slots.lock, but the kit uses slots up to {native_top} on every {} \
                                     (its slot_* constants and ranges): this field shares a slot with Native's data. Delete its line \
                                     from slots.lock to give it a free number (old saves lose this field's value)",
                                    kind.text, decl.name.text, kind.text
                                ),
                                ..Default::default()
                            });
                            continue;
                        }
                        let field = Field {
                            slot,
                            range,
                            file: file.feature.clone(),
                            line: decl.span.line,
                        };
                        self.fields.insert(key, field);
                    }
                    None => {
                        if let Some(message) = self.pos_column_clash(&file.feature, &decl.name.text)
                        {
                            errors.push(Error { code: "",
                                file: file.feature.clone(),
                                line: decl.span.line,
                                message,
                                span: Some((decl.span.start, decl.span.end)),
                            });
                            continue;
                        }
                        self.globals
                            .insert((file.feature.clone(), decl.name.text.clone()), range);
                        // `var on = false` / `var on: bool`: only true/false (or a condition) goes in (B1.3)
                        if matches!(decl.init, Some(Expr::Bool { .. })) {
                            self.bool_vars
                                .insert(self.global_for(&file.feature, &decl.name.text));
                        }
                    }
                }
            }
        }
    }

    /// A function with `wait` in it is a flow (DIL_V1 §11): it gets a flow number; `max` is checked (E-M1-06).
    fn declare_flow(
        &mut self,
        file: &File,
        inline: bool,
        name: &Ident,
        params: &[Ident],
        max: Option<&Expr>,
        body: &Block,
    ) -> Option<Error> {
        let error = |span: Span, message: String| {
            Some(Error { code: "",
                file: file.feature.clone(),
                line: span.line,
                message,
                span: Some((span.start, span.end)),
            })
        };
        let waits = flow::block_waits(body);
        let Some(_) = waits else {
            return max.and_then(|max| {
                error(
                    max.span(),
                    format!(
                        "`max` limits the copies of a flow, and '{}' has no `wait`",
                        name.text
                    ),
                )
            });
        };
        // known as a flow even when its signature has an error below, so its body gives no second error.
        // The fid comes from the flows lock (D6, wired 2026-12-11): a flow keeps its number across
        // builds and reorders, and a retired fid is never reused.
        let fid = fid_for_flow(&mut self.flows_lock, &file.feature, &name.text);
        // D3k-b: the written `max` (when it is a whole number in range; the checks below report
        // anything else) is the copies count the lock carries, so codegen and the next build agree.
        let copies = match max {
            Some(Expr::Number { milli, .. }) if *milli % 1000 == 0 && (1..=255).contains(&(*milli / 1000)) => {
                *milli / 1000
            }
            _ => 1,
        };
        self.flows_lock.set_copies(&file.feature, &name.text, copies);
        let def = flow::FlowDef {
            span: name.span,
            path: file.path.clone(),
            source: file.source.clone(),
            params: params.iter().map(|p| p.text.clone()).collect(),
            body: body.clone(),
        };
        self.flows.insert(
            (file.feature.clone(), name.text.clone()),
            flow::FlowInfo {
                fid,
                def: Rc::new(def),
            },
        );
        // E-M1-02: an answer to the engine is wanted now, not after a `wait`
        if let (Some(hook), Some(at)) = (name.text.strip_prefix("override__"), waits) {
            return error(
                at,
                format!(
                    "`wait` is not possible here: `{hook}` gives its answer to the engine at once\n\
                     help: keep the value in a `var` that a flow changes, and `return` that variable here"
                ),
            );
        }
        if fid > flow::FLOWS_MAX {
            return error(
                name.span,
                format!(
                    "a mod has at most {} functions that `wait`; '{}' is one more",
                    flow::FLOWS_MAX,
                    name.text
                ),
            );
        }
        if inline {
            return error(
                name.span,
                format!(
                    "inline fn '{}' cannot `wait`: make it a plain `fn`",
                    name.text
                ),
            );
        }
        if let Some(max) = max {
            let count = match max {
                Expr::Number { milli, .. } if milli % 1000 == 0 => milli / 1000,
                _ => return error(max.span(), "`max` takes a whole number: `max 8`".to_owned()),
            };
            if !(1..=255).contains(&count) {
                return error(
                    max.span(),
                    format!("`max {count}`: a flow keeps at most 255 copies at once"),
                );
            }
            // D3k-b: every count in 1..=255 is built (one global set per copy).
        }
        None
    }
}

/// The kit word `<kind>.<name>` if the kit vocabulary already has one (C4.1, K7): a user
/// field or a first-parameter method with that name would make a read or a call ambiguous.
/// Only kit-generated words count (`Property::kit`); hand-made mechanism entries and
/// user words never clash. A call-shaped path (`key.held({key})`) compares by its head.
fn kit_word_on(kind: &str, name: &str, properties: &[Property]) -> Option<String> {
    let want = format!("{kind}.{name}");
    properties
        .iter()
        .find(|prop| prop.kit && prop.path.split('(').next() == Some(want.as_str()))
        .map(|prop| prop.path.split('(').next().unwrap_or(&prop.path).to_owned())
}

/// The fid a flow locks in `flows.lock` (ROADMAP D6): the locked one if it has one (retired
/// included — looking a fid up never resurrects it; that is `grow`'s job), otherwise the next
/// above every locked fid, recorded with the initial gen for the build's `grow` to fingerprint.
/// `declare_flow` calls this (the `Ctx::slot_for` idiom for `slots.lock`).
pub(super) fn fid_for_flow(
    lock: &mut crate::flows_lock::FlowsLock,
    feature: &str,
    name: &str,
) -> i64 {
    lock.fid_for(feature, name)
}

/// How many engine parameters a signature takes: a list takes three (holder, first slot, size), a pos four; a text
/// none (it arrives in its string register, B2.1).
pub(super) fn engine_params(params: &[Ident], kinds: &[Option<Ident>]) -> usize {
    params.len() - kinds.iter().flatten().filter(|k| k.text == "text").count()
        + 2 * kinds
            .iter()
            .flatten()
            .filter(|k| is_list_kind(&k.text))
            .count()
        + 3 * kinds.iter().flatten().filter(|k| k.text == "pos").count()
}

impl FnParams {
    /// What a call needs to know of a written signature (a `fn`'s or an `event`'s).
    pub(super) fn new(
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        param_defaults: &[Option<Expr>],
    ) -> FnParams {
        FnParams {
            names: params.iter().map(|p| p.text.clone()).collect(),
            defaults: param_defaults.to_vec(),
            lists: param_kinds
                .iter()
                .map(|k| {
                    k.as_ref()
                        .map(|k| k.text.clone())
                        .filter(|k| is_list_kind(k))
                })
                .collect(),
            positions: param_kinds
                .iter()
                .map(|k| k.as_ref().is_some_and(|k| k.text == "pos"))
                .collect(),
            texts: param_kinds
                .iter()
                .map(|k| k.as_ref().is_some_and(|k| k.text == "text"))
                .collect(),
            kinds: param_kinds
                .iter()
                .map(|k| k.as_ref().map(|k| k.text.clone()))
                .collect(),
            scalars: param_kinds
                .iter()
                .map(|k| {
                    k.as_ref()
                        .map(|k| k.text.clone())
                        .filter(|k| matches!(k.as_str(), "number" | "bool"))
                })
                .collect(),
        }
    }
}

/// The six fields of one kit spawn record, in kit-tuple order (`module_mission_templates.py:21-27`
/// fields 5.1–5.6; `process_mission_tmps.py:27-35` writes `entry[0]..entry[5]` unconditionally). A
/// constant, not `[[fields.parts]]` in `kit-meta/records/mission_templates.toml`: the schema parts
/// shape is packed bits (`BitPart { shift, width }`) and `spawn_records` is `ty = "raw"` — a
/// positional tuple, not packed bits — and `uw_atlas::FieldSchema` carries no parts at all. Same
/// unnamed-inner-tuple gap `items.rs` keeps as its `MENU_OPTION_*` constants.
const SPAWN_RECORD_FIELDS: [&str; 6] =
    ["entry", "spawn_flags", "alter_flags", "ai_flags", "count", "equipment"];

/// Completeness errors for a written `spawn_records` value (W8-21): each literal entry must carry
/// all six kit-tuple fields. A partial entry used to render a truncated struct tuple
/// (`[{entry 0, count 3}, …]`) with no error, because the field is `raw` and nothing downstream
/// checks it (the typed `bits` fields, by contrast, fail to encode when a part is unseen). A
/// non-literal value (a name, a call) cannot be checked and is left alone.
fn spawn_records_completeness_errors(file: &File, body: &[(Ident, Expr)]) -> Vec<Error> {
    let mut errors = Vec::new();
    for (field, value) in body {
        if field.text != "spawn_records" {
            continue;
        }
        let items: Vec<&Expr> = match value {
            Expr::Tuple { items, .. } => items.iter().collect(),
            other if matches!(other, Expr::Record { .. }) => vec![other],
            _ => continue,
        };
        for (index, item) in items.iter().enumerate() {
            let problem = match item {
                Expr::Record { fields, .. } => {
                    let missing: Vec<&str> = SPAWN_RECORD_FIELDS
                        .iter()
                        .copied()
                        .filter(|want| !fields.iter().any(|(name, _)| name.text == *want))
                        .collect();
                    (!missing.is_empty()).then(|| {
                        format!(
                            "spawn_records[{index}] is missing field(s): {} (the kit tuple needs all six: {})",
                            missing.join(", "),
                            SPAWN_RECORD_FIELDS.join(", ")
                        )
                    })
                }
                Expr::Tuple { items, .. } if items.len() != SPAWN_RECORD_FIELDS.len() => {
                    Some(format!(
                        "spawn_records[{index}] has {} item(s) (the kit tuple needs all six: {})",
                        items.len(),
                        SPAWN_RECORD_FIELDS.join(", ")
                    ))
                }
                _ => None,
            };
            if let Some(message) = problem {
                let at = item.span();
                errors.push(Error { code: "",
                    file: file.feature.clone(),
                    line: at.line,
                    message,
                    span: (at.end > at.start).then_some((at.start, at.end)),
                });
            }
        }
    }
    errors
}

/// The kit-layout text of a `new` record's written fields (`lib.rs`'s `NewRecord.body`): one field per
/// line as `field value`, the layout the record layer reads. Written from the parsed fields, so the
/// `field = expr` and older `field expr` spellings of a record give the same text.
fn record_body_text(source: &str, body: &[(Ident, Expr)]) -> String {
    let mut out = String::new();
    for (field, value) in body {
        out.push_str("\n  ");
        out.push_str(&field.text);
        out.push(' ');
        out.push_str(&record_value_text(source, value));
    }
    if !body.is_empty() {
        out.push('\n');
    }
    out
}

/// One field value as kit-layout text, from its parsed expression (`source` is the file it was written
/// in; a `[...]` list keeps its brackets, a `(...)` tuple its parentheses).
fn record_value_text(source: &str, expr: &Expr) -> String {
    match expr {
        Expr::Number { milli, .. } => record_milli(*milli),
        Expr::Percent { value, .. } => format!("{value}%"),
        Expr::Rate { milli, unit, .. } => {
            let unit = match unit {
                RateUnit::Second => "second",
                RateUnit::Minute => "minute",
                RateUnit::Hour => "hour",
            };
            format!("{} per {unit}", record_milli(*milli))
        }
        Expr::Duration { milli, unit, .. } => format!("{} {}", record_milli(*milli), unit.word()),
        Expr::Color { rgb, .. } => format!("#{rgb:06X}"),
        Expr::Bool { value, .. } => {
            if *value {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        Expr::Text { parts, .. } => {
            let mut out = String::from("\"");
            for part in parts {
                match part {
                    TextPart::Literal(text) => {
                        for c in text.chars() {
                            match c {
                                '"' => out.push_str("\\\""),
                                '\\' => out.push_str("\\\\"),
                                '\n' => out.push_str("\\n"),
                                '\t' => out.push_str("\\t"),
                                '\r' => out.push_str("\\r"),
                                other => out.push(other),
                            }
                        }
                    }
                    TextPart::Expr(inner) => {
                        out.push('{');
                        out.push_str(&record_value_text(source, inner));
                        out.push('}');
                    }
                }
            }
            out.push('"');
            out
        }
        Expr::Path(path) => record_path(path),
        // A sub-record as the record layer's struct text `{field value, …}` (the shape
        // `uw_decomp::records` prints and reads back: `write_struct`/`pairs`), so a nested
        // `{ entry = 0, count = 1 }` comes out as `{entry 0, count 1}`.
        Expr::Record { fields, .. } => {
            let pairs: Vec<String> = fields
                .iter()
                .map(|(name, value)| format!("{} {}", name.text, record_value_text(source, value)))
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Expr::Tuple { items, span } => {
            let (open, close) = if source.as_bytes().get(span.start) == Some(&b'[') {
                ("[", "]")
            } else {
                ("(", ")")
            };
            let items: Vec<String> = items
                .iter()
                .map(|item| record_value_text(source, item))
                .collect();
            format!("{open}{}{close}", items.join(", "))
        }
        Expr::Index { list, index, .. } => format!(
            "{}[{}]",
            record_path(list),
            record_value_text(source, index)
        ),
        Expr::Call(call) => {
            // `rest 123` is one pair in the kit layout, written without parentheses.
            let written = source
                .get(call.span.start..call.span.end)
                .unwrap_or_default();
            if call.callee.parts.len() == 1
                && call.callee.parts[0].text == "rest"
                && !written.contains('(')
            {
                if let [arg] = call.args.as_slice() {
                    return format!("rest {}", record_value_text(source, arg));
                }
            }
            let mut args = Vec::new();
            for (arg, name) in call.args.iter().zip(&call.names) {
                match name {
                    Some(name) => args.push(format!(
                        "{} = {}",
                        name.text,
                        record_value_text(source, arg)
                    )),
                    None => args.push(record_value_text(source, arg)),
                }
            }
            format!("{}({})", record_path(&call.callee), args.join(", "))
        }
        Expr::Unary { neg, expr, .. } => {
            if *neg {
                format!("-{}", record_value_text(source, expr))
            } else {
                format!("not {}", record_value_text(source, expr))
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            format!(
                "{} {} {}",
                record_operand(source, left),
                record_op(*op),
                record_operand(source, right)
            )
        }
        // A fold or a flow cannot be a record value yet (fields are typed from the schema in C5.3's
        // later half): keep the written words so nothing is silently dropped.
        Expr::Aggregate { span, .. }
        | Expr::Start { span, .. }
        | Expr::Wait { span, .. }
        | Expr::After { span, .. } => source
            .get(span.start..span.end)
            .unwrap_or_default()
            .to_owned(),
    }
}

/// A binary operand as written, parenthesized when it is itself a binary expression.
fn record_operand(source: &str, expr: &Expr) -> String {
    let text = record_value_text(source, expr);
    if matches!(expr, Expr::Binary { .. }) {
        format!("({text})")
    } else {
        text
    }
}

fn record_path(path: &Path) -> String {
    let dotted = path
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join(".");
    // Record text is the kit's layout: a flag/constant in a record value must be the kit constant
    // (`tf_hero`), not the UW easy name (`troop.flag.hero`). The easy name comes from
    // kit-meta/easy/constants.json; the record layer (`uw_decomp::records`) only knows kit names
    // (plus the dotted-underscores spelling for families whose easy name happens to match). Map
    // through the kit vocabulary so every family (troop.flag.*, overlay.flag.*, text.flag.*, …)
    // reaches the record writer as its constant; references and plain paths stay as written.
    if let Some(native) = kit::kit_constant(&dotted) {
        return native.to_owned();
    }
    dotted
}

fn record_op(op: BinOp) -> &'static str {
    match op {
        BinOp::Or => "or",
        BinOp::And => "and",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    }
}

impl Ctx<'_> {
    /// C4.3 / K10: a top-level `let` is a live, read-only name. Check after every file's functions
    /// and events are declared that its expression has no side effects (the C2.2 rule for `when`
    /// conditions). Assignment and the let/var name mix are checked earlier, in `modules` (before
    /// any lowering runs), so those errors come back on their own.
    pub(super) fn check_live_lets(&mut self, files: &[File], errors: &mut Vec<Error>) {
        for file in files {
            self.enter(file);
            for item in &file.items {
                if let Item::Const { name, value, span, live: true } = item {
                    let mut seen = Vec::new();
                    if let Some(reason) = self.live_side_effect(value, &mut seen) {
                        errors.push(Error {
                            code: "",
                            file: file.feature.clone(),
                            line: span.line,
                            message: format!(
                                "the top-level `let` `{}` is a live name and must be side-effect free \
                                 (it is worked out again at every read), but it {reason}\n  \
                                 keep the expression pure; do the change in an event, function or `when` body",
                                name.text
                            ),
                            span: Some((span.start, span.end)),
                        });
                    }
                }
            }
        }
    }

    /// The first side effect in a live `let`'s expression, in the C2.2 sense: a kit action
    /// (`run` property), a non-pure user function, a kit script, a flow start/wait/after, or a
    /// top-level name whose own expression has one (followed through `consts`).
    fn live_side_effect(&self, e: &Expr, seen: &mut Vec<(String, String)>) -> Option<String> {
        let mut found: Option<String> = None;
        let mut names: Vec<(String, String)> = Vec::new();
        visit_exprs(e, &mut |inner| {
            if found.is_some() {
                return;
            }
            match inner {
                Expr::Start { .. } => found = Some("starts a flow (`start`)".to_owned()),
                Expr::Wait { .. } => found = Some("waits (`wait`)".to_owned()),
                Expr::After { .. } => found = Some("starts a delayed block (`after`)".to_owned()),
                Expr::Call(call) => {
                    let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
                    if let Some((script, _, _)) = self.user_fn(&parts) {
                        let key = match parts.as_slice() {
                            [name] => (self.feature.clone(), name.clone()),
                            [feature, name] => self.qualify(feature, name),
                            _ => return,
                        };
                        if !self.pure_fns.contains(&key) {
                            found = Some(format!(
                                "calls `{}`, which changes the game",
                                script.trim_start_matches("script_")
                            ));
                        }
                    } else if let Some(script) = self.kit_script(&parts) {
                        found = Some(format!(
                            "calls `{}`, which changes the game",
                            script.trim_start_matches("script_")
                        ));
                    } else if let Some(hit) =
                        self.find_property_for(&parts, Some(call.args.len()), props::PropRole::Any)
                    {
                        let prop = &self.data.properties[hit.prop];
                        let pure_value_ns = prop.path.starts_with("math.")
                            || prop.path.starts_with("value.");
                        if !prop.run.is_empty() && !pure_value_ns {
                            found = Some(format!("calls `{}`, which changes the game", prop.path));
                        }
                    } else if parts.len() == 1 && self.classes.contains_key(&parts[0]) {
                        found = Some(format!("calls the class constructor `{}`, which allocates a row", parts[0]));
                    }
                }
                Expr::Path(path) => {
                    let parts: Vec<&str> = path.parts.iter().map(|p| p.text.as_str()).collect();
                    let key = match parts.as_slice() {
                        [name] => (self.feature.clone(), (*name).to_owned()),
                        [feature, name] => self.qualify(feature, name),
                        _ => return,
                    };
                    if self.consts.contains_key(&key) {
                        names.push(key);
                    }
                }
                _ => {}
            }
        });
        if found.is_some() {
            return found;
        }
        for key in names {
            if seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            if let Some(value) = self.consts.get(&key) {
                if let Some(reason) = self.live_side_effect(value, seen) {
                    return Some(reason);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{fid_for_flow, kit_word_on};
    use crate::ast::{Expr, File, Ident, Path, Span};
    use crate::flows_lock::FlowsLock;
    use crate::lower::Property;
    use std::collections::BTreeMap;

    fn kit_prop(path: &str, kit: bool) -> Property {
        Property {
            path: path.to_owned(),
            unit: None,
            set_unit: None,
            get: Vec::new(),
            set: Vec::new(),
            cond: Vec::new(),
            run: Vec::new(),
            aliases: BTreeMap::new(),
            vector: false,
            kit,
        }
    }

    #[test]
    fn record_value_text_writes_a_sub_record_as_struct_text() {
        // C5.4: the nested `{ … }` renders in the record layer's struct shape (`{name value, …}`,
        // `uw_decomp::records::write_struct`), a list inside it keeping its brackets.
        let word = |text: &str| Ident {
            text: text.to_owned(),
            span: Span::default(),
        };
        let path = |text: &str| {
            Expr::Path(Path {
                parts: vec![word(text)],
                span: Span::default(),
            })
        };
        let list = Expr::Tuple {
            items: vec![path("itm_pilgrim_hood")],
            span: Span { start: 0, end: 18, line: 1 },
        };
        let sub = Expr::Record {
            fields: vec![
                (word("entry"), Expr::Number { milli: 0, span: Span::default() }),
                (word("spawn_flags"), path("mtef_scene_source")),
                (word("equipment"), list),
            ],
            span: Span::default(),
        };
        let body = vec![(word("spawn_records"), Expr::Tuple {
            items: vec![sub],
            span: Span { start: 0, end: 19, line: 1 },
        })];
        let text = super::record_body_text("[itm_pilgrim_hood]", &body);
        assert_eq!(
            text,
            "\n  spawn_records [{entry 0, spawn_flags mtef_scene_source, equipment [itm_pilgrim_hood]}]\n"
        );
    }

    #[test]
    fn record_value_text_writes_easy_constants_as_kit_constants() {
        // DIL_V1 §12.1 + kit-meta/easy/constants.json: `troop.flag.hero` is the UW easy name of
        // the kit constant `tf_hero`; record text is kit layout and must carry the kit name so
        // the record layer encodes the flag list to the packed number (E0218 regression).
        let word = |text: &str| Ident { text: text.to_owned(), span: Span::default() };
        let path = |text: &str| {
            Expr::Path(Path { parts: vec![word(text)], span: Span::default() })
        };
        let dotted = |text: &str| {
            Expr::Path(Path {
                parts: text.split('.').map(word).collect(),
                span: Span::default(),
            })
        };
        let list = |items: Vec<Expr>| Expr::Tuple {
            items,
            span: Span { start: 0, end: 1, line: 1 },
        };
        let body = vec![
            (word("troop_flags"), list(vec![dotted("troop.flag.hero"), dotted("troop.flag.female")])),
            (word("presentation_flags"), list(vec![dotted("overlay.flag.read_only")])),
            (word("flags"), list(vec![dotted("mnf.enable_hot_keys"), dotted("mnf_scope_x")])),
            // kit names stay as written; a record reference is not a constant.
            (word("mesh_flags"), list(vec![path("render_order_plus_1")])),
            (word("icon"), path("map_icon.town")),
        ];
        let text = super::record_body_text("[", &body);
        assert!(text.contains("troop_flags [tf_hero, tf_female]"), "{text}");
        assert!(text.contains("presentation_flags [prsntf_read_only]"), "{text}");
        assert!(text.contains("flags [mnf_enable_hot_keys, mnf_scope_x]"), "{text}");
        assert!(text.contains("mesh_flags [render_order_plus_1]"), "{text}");
        assert!(text.contains("icon map_icon.town"), "{text}");
    }

    fn probe_file() -> File {
        File {
            feature: "probe".to_owned(),
            module: String::new(),
            items: Vec::new(),
            imports: Vec::new(),
            bindings: Default::default(),
            path: String::new(),
            source: String::new(),
            warnings: Vec::new(),
        }
    }

    fn probe_record(names: &[&str], span: Span) -> Expr {
        Expr::Record {
            fields: names
                .iter()
                .map(|name| {
                    (
                        Ident { text: (*name).to_owned(), span },
                        Expr::Number { milli: 0, span },
                    )
                })
                .collect(),
            span,
        }
    }

    #[test]
    fn declare_spawn_records_partial_entry_is_an_error_naming_the_missing_fields() {
        // W8-21: `{ entry = 0, count = 3 }` used to render a truncated kit tuple with no error.
        let at = Span { start: 10, end: 40, line: 7 };
        let body = vec![(
            Ident { text: "spawn_records".to_owned(), span: Span::default() },
            Expr::Tuple {
                items: vec![
                    probe_record(&["entry", "count"], at),
                    probe_record(
                        &["entry", "spawn_flags", "alter_flags", "ai_flags", "count", "equipment"],
                        Span { start: 50, end: 90, line: 8 },
                    ),
                ],
                span: Span::default(),
            },
        )];
        let errors = super::spawn_records_completeness_errors(&probe_file(), &body);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].message,
            "spawn_records[0] is missing field(s): spawn_flags, alter_flags, ai_flags, equipment \
             (the kit tuple needs all six: entry, spawn_flags, alter_flags, ai_flags, count, equipment)"
        );
        assert_eq!(errors[0].file, "probe");
        assert_eq!(errors[0].line, 7);
        assert_eq!(errors[0].span, Some((10, 40)));
    }

    #[test]
    fn declare_spawn_records_second_partial_and_positional_entries_are_checked() {
        let full = &["entry", "spawn_flags", "alter_flags", "ai_flags", "count", "equipment"];
        let span = |line| Span { start: 0, end: 9, line };
        let list = |items: Vec<Expr>| {
            vec![(
                Ident { text: "spawn_records".to_owned(), span: Span::default() },
                Expr::Tuple { items, span: Span::default() },
            )]
        };
        // all six written: no error (the `mission_template_new` golden shape)
        let body = list(vec![probe_record(full, span(1))]);
        assert!(super::spawn_records_completeness_errors(&probe_file(), &body).is_empty());
        // the second entry is the partial one: the index names it
        let body = list(vec![probe_record(full, span(1)), probe_record(&["entry"], span(2))]);
        let errors = super::spawn_records_completeness_errors(&probe_file(), &body);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.starts_with("spawn_records[1] is missing field(s): "), "{}", errors[0].message);
        assert_eq!(errors[0].line, 2);
        // a positional tuple of six is complete; of two it is the same truncation written positionally
        let six: Vec<Expr> = (0..6).map(|_| Expr::Number { milli: 0, span: span(1) }).collect();
        let two: Vec<Expr> = (0..2).map(|_| Expr::Number { milli: 0, span: span(3) }).collect();
        assert!(super::spawn_records_completeness_errors(&probe_file(), &list(vec![Expr::Tuple { items: six, span: span(1) }])).is_empty());
        let errors =
            super::spawn_records_completeness_errors(&probe_file(), &list(vec![Expr::Tuple { items: two, span: span(3) }]));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].message,
            "spawn_records[0] has 2 item(s) (the kit tuple needs all six: entry, spawn_flags, alter_flags, ai_flags, count, equipment)"
        );
    }

    #[test]
    fn declare_spawn_check_leaves_typed_bits_fields_to_the_downstream_encoder() {
        // Boundary (W8-21 check): troop `attributes = { strength = 12 }` is partial too, but its
        // field is typed `bits` — the downstream encoder refuses unseen parts and the record apply
        // reports the shape error, so `declare` must not duplicate that check here. A non-literal
        // `spawn_records` value likewise cannot be checked statically.
        let span = Span { start: 0, end: 9, line: 1 };
        let body = vec![(
            Ident { text: "attributes".to_owned(), span },
            probe_record(&["strength"], span),
        )];
        assert!(super::spawn_records_completeness_errors(&probe_file(), &body).is_empty());
        let body = vec![(
            Ident { text: "spawn_records".to_owned(), span },
            Expr::Path(Path {
                parts: vec![Ident { text: "mine".to_owned(), span }],
                span,
            }),
        )];
        assert!(super::spawn_records_completeness_errors(&probe_file(), &body).is_empty());
    }

    #[test]
    fn declare_kit_word_on_matches_only_kit_words_on_the_kind() {
        // C4.1/K7: `troop.gold` is a kit word, `troop.loyalty` is the modder's field.
        let props = vec![
            kit_prop("troop.gold", true),
            kit_prop("troop.loyalty", false),
            kit_prop("key.held({key})", true),
        ];
        assert_eq!(kit_word_on("troop", "gold", &props).as_deref(), Some("troop.gold"));
        assert_eq!(kit_word_on("troop", "loyalty", &props), None);
        assert_eq!(kit_word_on("party", "gold", &props), None);
        // a call-shaped kit word compares by its head
        assert_eq!(kit_word_on("key", "held", &props).as_deref(), Some("key.held"));
    }

    #[test]
    fn declare_fid_for_flow_starts_at_one_and_is_stable() {
        let mut lock = FlowsLock::new();
        assert_eq!(fid_for_flow(&mut lock, "escort", "follow"), 1);
        assert_eq!(fid_for_flow(&mut lock, "escort", "follow"), 1, "asking twice renumbers nothing");
        assert_eq!(fid_for_flow(&mut lock, "escort", "guard"), 2);
    }

    #[test]
    fn declare_fid_for_flow_reuses_a_retired_fid_without_resurrecting_it() {
        let mut lock = FlowsLock::parse(
            "[escort]\nfollow = { fid = 7, gen = 3, fingerprint = \"aa11\", retired = true }\n",
        )
        .unwrap();
        assert_eq!(fid_for_flow(&mut lock, "escort", "follow"), 7);
        assert!(
            lock.get("escort", "follow").unwrap().retired,
            "a fid lookup alone does not bring a retired flow back"
        );
    }

    #[test]
    fn declare_fid_for_flow_allocates_above_every_locked_fid() {
        let mut lock = FlowsLock::parse(
            "[escort]\nfollow = { fid = 7, gen = 1, fingerprint = \"aa11\", retired = true }\n",
        )
        .unwrap();
        assert_eq!(fid_for_flow(&mut lock, "escort", "guard"), 8, "the retired fid 7 stays taken");
        assert_eq!(fid_for_flow(&mut lock, "sistemler", "stamina"), 9);
    }
}
