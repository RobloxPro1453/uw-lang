//! Top-level items: `fn`, `on`, `every`, `after`, keys, screens, menus, talk, records and their initial values.

use super::events::is_engine_event;
use super::*;

impl Ctx<'_> {
    pub(super) fn item(&mut self, item: &Item) -> Result<(), Error> {
        // U06 UI trap warnings: checked on the written item before lowering; never changes output.
        self.note_ui_item_warnings(item);
        match item {
            // Constants only stand for their value.
            Item::Const { .. } => Ok(()),
            // Handled by `lower` (`init_var`) and `declare`.
            Item::Var(_) => Ok(()),
            // an `inline fn` has no script: its body is written into each call ([`Ctx::inline_call`])
            Item::Fn { inline: true, .. } => Ok(()),
            Item::Fn {
                name,
                params,
                param_kinds,
                body,
                ..
            } => self.fn_item(name, params, param_kinds, body),
            // a class is its columns (declared with the variables) and its methods (plain functions)
            Item::Class { .. } => Ok(()),
            Item::On {
                event,
                bound,
                bound_kind,
                more,
                when,
                max,
                body,
                span,
            } => {
                if !is_engine_event(event) {
                    let bound: Vec<_> = bound
                        .iter()
                        .map(|b| (b.clone(), bound_kind.clone()))
                        .chain(more.iter().cloned())
                        .collect();
                    return self.listener_item_max(event, &bound, when.as_ref(), max.as_ref(), body, *span);
                }
                if let Some(max) = max {
                    return Err(self.error(
                        max.span(),
                        &format!(
                            "`max` is for a listener of an event of your own (`on <event>(…) max 1 {{ … }}`): \
                             `on {}` runs inside the engine's own code, so it cannot `wait` for a second copy; \
                             start a flow from it instead (`start f()`)",
                            dotted(event)
                        ),
                    ));
                }
                if let Some((extra, _)) = more.first() {
                    return Err(self.error(
                        extra.span,
                        &format!("`on {}` binds one name; only an event of your own (`event …`) gives several", dotted(event)),
                    ));
                }
                self.on_item(event, bound, bound_kind, when, body, *span)
            }
            Item::Every {
                period,
                when,
                body,
                span,
            } => self.every_item(period, when.as_ref(), body, *span),
            Item::Screen {
                name,
                fields,
                handlers,
                span,
            } => self.screen_item(name, fields, handlers, *span),
            Item::Menu {
                name,
                fields,
                handlers,
                options,
                span,
            } => self.menu_item(name, fields, handlers, options, *span),
            Item::Extend {
                target,
                options,
                span,
            } => self.extend_item(target, options, *span),
            Item::Talk {
                player,
                from,
                to,
                text,
                when,
                body,
                span,
            } => self.talk_item(*player, from, to, text, when.as_ref(), body, *span),
            // The record itself is collected by `declare` and built by the record layer; its body's
            // handlers (C5.4) are lowered here, into that record's own trigger list.
            Item::NewRecord {
                kind,
                id,
                handlers,
                ..
            } => self.new_record_handlers(kind, id, handlers),
            Item::Override {
                target,
                index,
                params,
                param_kinds,
                answer,
                text,
                when,
                disable,
                body,
                record,
                span,
            } => {
                if target.parts.first().is_some_and(|p| p.text == "script") {
                    if let Some(extra) = text.as_ref().map(Expr::span).or(index.map(|(_, s)| s)) {
                        return Err(self.error(
                            extra,
                            "a script override takes a body, `when <condition> { … }` or `when false`: a text or a `[n]` belong to a menu option or a dialog line",
                        ));
                    }
                    let parts = ScriptOverride {
                        params,
                        param_kinds,
                        answer: answer.as_ref(),
                        when: when.as_ref(),
                        disable: *disable,
                        body: body.as_ref(),
                    };
                    self.override_item(target, &parts, *span)
                } else {
                    let what = OverrideParts {
                        index: *index,
                        params,
                        text: text.as_ref(),
                        when: when.as_ref(),
                        disable: *disable,
                        body: body.as_ref(),
                        record: record.as_deref(),
                    };
                    self.override_entry(target, &what, *span)
                }
            }
            Item::Event { .. } => Ok(()), // collected by `declare_events`; its script is made by `build_events`
        }
    }

    /// `screen NAME { on <event> (o)? { … } }`: one presentation. Each event is the kit's
    /// `ti_on_presentation_<event>`; the bound name gets the event's overlay (`store_trigger_param_1`), and the
    /// event's other values are the kit's `trigger.param_2` …. The screen stays up until the code sets
    /// `presentation.duration = 0`.
    pub(super) fn screen_item(
        &mut self,
        name: &Ident,
        fields: &[(Ident, Expr)],
        handlers: &[crate::ast::ScreenOn],
        span: Span,
    ) -> Result<(), Error> {
        // The presentation record's own fields, by the kit's names (kit-meta/records/presentations.toml).
        let mut mesh = None;
        let mut flags = Vec::new();
        for (field, value) in fields {
            match field.text.as_str() {
                "background_mesh" => {
                    let reference = match value {
                        Expr::Path(path) => {
                            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
                            self.record_ref(&parts).filter(|_| parts.first().is_some_and(|kind| kind == "mesh"))
                        }
                        _ => None,
                    };
                    let Some(reference) = reference else {
                        return Err(self.error(value.span(), "`background_mesh` takes one of the kit's meshes: `mesh.load_window`"));
                    };
                    mesh = Some(reference);
                }
                "presentation_flags" => {
                    let items = match value {
                        Expr::Tuple { items, .. } => items.clone(),
                        other => vec![other.clone()],
                    };
                    for item in &items {
                        let native = match item {
                            Expr::Path(path) => kit::kit_constant(&dotted(path)).filter(|native| {
                                native.starts_with("prsntf_") && self.atlas.constant(native).is_some()
                            }),
                            _ => None,
                        };
                        let Some(native) = native else {
                            return Err(self.error(item.span(), "`presentation_flags` takes the kit's `prsntf_*` flags by their easy names: `overlay.flag.read_only`, `(overlay.flag.read_only, overlay.flag.manual_end_only)`"));
                        };
                        flags.push(native.to_owned());
                    }
                }
                other => {
                    return Err(self.error(
                        field.span,
                        &format!("a screen has no field '{other}'; the kit's presentation fields are `presentation_flags` and `background_mesh`"),
                    ))
                }
            }
        }
        let mut on_load = Vec::new();
        let mut on_run = Vec::new();
        let mut others: Vec<(String, Vec<Op>)> = Vec::new();
        let mut seen = Vec::new();
        for handler in handlers {
            let event = dotted(&handler.event);
            let trigger = format!("ti_on_presentation_{event}");
            if self.atlas.constant(&trigger).is_none() {
                let known: Vec<String> = self
                    .atlas
                    .constants
                    .iter()
                    .filter_map(|c| {
                        c.name
                            .strip_prefix("ti_on_presentation_")
                            .map(str::to_owned)
                    })
                    .collect();
                return Err(self.error(
                    handler.event.span,
                    &format!(
                        "a screen has no event '{event}'; the kit's are: {}",
                        known.join(", ")
                    ),
                ));
            }
            if seen.contains(&event) {
                return Err(self.error(
                    handler.span,
                    &format!("`on {event}` is written twice in this screen"),
                ));
            }
            seen.push(event.clone());
            self.begin_block();
            self.locals.push(BTreeMap::new());
            let mut result = Ok(());
            if event == "load" {
                result = self.emit(
                    "presentation_set_duration",
                    vec![Arg::Int(999_999)],
                    handler.span,
                );
            }
            if let (Some(bound), true) = (&handler.bound, result.is_ok()) {
                let local = format!(":{}", bound.text);
                result = self.emit(
                    "store_trigger_param_1",
                    vec![Arg::Local(local.clone())],
                    bound.span,
                );
                self.declare_local(&bound.text, &local, Some("ui".to_owned()));
            }
            if result.is_ok() {
                result = self.in_code_context(CodeContext::Screen, |ctx| ctx.stmts(&handler.body));
            }
            self.locals.pop();
            let ops = self.end_block();
            result?;
            match event.as_str() {
                "load" => on_load = ops,
                "run" => on_run = ops,
                _ => others.push((trigger, ops)),
            }
        }
        if on_load.is_empty() {
            self.begin_block();
            let result = self.emit("presentation_set_duration", vec![Arg::Int(999_999)], span);
            on_load = self.end_block();
            result?;
        }
        self.screen_presentations.push(crate::Presentation {
            name: format!("uw_{}_{}", self.here(), name.text),
            flags,
            mesh,
            on_load,
            on_run,
            others,
        });
        Ok(())
    }

    /// `menu NAME { text = "…" on enter { … } option … }` → a new `game_menus` record.
    pub(super) fn menu_item(
        &mut self,
        name: &Ident,
        fields: &[(Ident, Expr)],
        handlers: &[crate::ast::ScreenOn],
        options: &[crate::ast::MenuOption],
        span: Span,
    ) -> Result<(), Error> {
        let mut text_expr = None;
        // The menu record's own fields (kit-meta/records/menus.toml), by their kit names — the screen's
        // `presentation_flags`/`background_mesh` precedent. `flags` packs the record's two parts: the
        // `mnf_*` menu flags (shift 0) and the text colour (shift 32, the kit's `menu_text_color(c) = c << 32`).
        // A UW colour is `#RRGGBB`; the kit passes ARGB (`menu_text_color(0xFF000000)` for black), so the
        // opaque alpha `0xFF` is supplied here: `text_color(#000000)` is the kit's `menu_text_color(0xFF000000)`.
        let mut flags: u64 = 0;
        let mut flags_seen = false;
        let mut mesh = "none".to_owned();
        for (field, value) in fields {
            match field.text.as_str() {
                "text" => text_expr = Some(value),
                "flags" => {
                    if flags_seen {
                        return Err(self.error(field.span, "`flags` is written twice in this menu"));
                    }
                    flags_seen = true;
                    let items = match value {
                        Expr::Tuple { items, .. } => items.clone(),
                        other => vec![other.clone()],
                    };
                    let mut colour_seen = false;
                    for item in &items {
                        match item {
                            Expr::Path(path) => {
                                let native = kit::kit_constant(&dotted(path)).filter(|native| {
                                    native.starts_with("mnf_") && self.atlas.constant(native).is_some()
                                });
                                let Some(native) = native else {
                                    return Err(self.error(
                                        item.span(),
                                        "`flags` takes the kit's `mnf_*` menu flags by their easy names: `mnf.disable_all_keys`, `(mnf.enable_hot_keys, mnf.scale_picture)`, and one text colour `text_color(#000000)`",
                                    ));
                                };
                                let Some(value) = self
                                    .atlas
                                    .constant(native)
                                    .and_then(|c| c.value.as_u64().or_else(|| c.value.as_i64().filter(|v| *v >= 0).map(|v| v as u64)))
                                else {
                                    return Err(self.error(
                                        item.span(),
                                        &format!("the kit constant `{native}` has no whole-number value to pack into `flags`"),
                                    ));
                                };
                                flags |= value;
                            }
                            Expr::Call(call)
                                if call.callee.parts.len() == 1 && call.callee.parts[0].text == "text_color" =>
                            {
                                if colour_seen {
                                    return Err(
                                        self.error(item.span(), "a menu's text colour is written once: `text_color(#000000)`")
                                    );
                                }
                                colour_seen = true;
                                match call.args.as_slice() {
                                    [Expr::Color { rgb, .. }] => flags |= (0xFF00_0000u64 | u64::from(*rgb)) << 32,
                                    _ => {
                                        return Err(
                                            self.error(item.span(), "`text_color` takes one colour: `text_color(#000000)`")
                                        )
                                    }
                                }
                            }
                            _ => {
                                return Err(self.error(
                                    item.span(),
                                    "`flags` takes the kit's `mnf_*` menu flags by their easy names: `mnf.disable_all_keys`, `(mnf.enable_hot_keys, mnf.scale_picture)`, and one text colour `text_color(#000000)`",
                                ))
                            }
                        }
                    }
                }
                "mesh_name" => {
                    let parts: Vec<String> = match value {
                        Expr::Path(path) => path.parts.iter().map(|part| part.text.clone()).collect(),
                        _ => Vec::new(),
                    };
                    let reference =
                        self.record_ref(&parts).filter(|_| parts.first().is_some_and(|kind| kind == "mesh"));
                    let Some(reference) = reference else {
                        return Err(self.error(value.span(), "`mesh_name` takes one of the kit's meshes: `mesh.pic_camp`"));
                    };
                    // The menu tuple's mesh slot is a BRF resource name the engine looks up as-is
                    // (`get_object failed for mesh: mesh_pic_camp` in game, 2026-12-18), not a
                    // `mesh_` reference: every kit mesh's id equals its resource name
                    // (`kit-meta/core/meshes_atlas_tokens.txt`, 555/555).
                    mesh = reference.strip_prefix("mesh_").map(str::to_owned).unwrap_or(reference);
                }
                other => {
                    return Err(self.error(
                        field.span,
                        &format!(
                            "a menu has no field '{other}'; it has `text`, `flags`, `mesh_name`, `on enter` and `option`s"
                        ),
                    ));
                }
            }
        }
        let Some(text_expr) = text_expr else {
            return Err(self.error(span, "a menu needs its text: `text = \"You make camp.\"`"));
        };
        let mut enter_body: Option<&crate::ast::ScreenOn> = None;
        for handler in handlers {
            if dotted(&handler.event) != "enter" || handler.bound.is_some() {
                return Err(self.error(
                    handler.event.span,
                    "a menu has one event, `on enter { … }`: it runs each time the menu opens",
                ));
            }
            if enter_body.replace(handler).is_some() {
                return Err(self.error(handler.span, "`on enter` is written twice in this menu"));
            }
        }
        // The enter block: the modder's code first (it may change what the text shows), then the text's holes.
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = match enter_body {
            Some(handler) => self.in_code_context(CodeContext::Menu, |ctx| ctx.stmts(&handler.body)),
            None => Ok(()),
        };
        let text = match result {
            Ok(()) => self.in_code_context(CodeContext::Menu, |ctx| ctx.record_text(text_expr)),
            Err(error) => Err(error),
        };
        self.locals.pop();
        let enter = self.end_block();
        let text = text?;
        let options = self.in_code_context(CodeContext::Menu, |ctx| ctx.menu_options_of(options))?;
        self.own_menus.push(crate::Menu {
            name: format!("uw_{}_{}", self.here(), name.text),
            text,
            flags,
            mesh,
            enter,
            options,
        });
        Ok(())
    }

    /// `talk start -> lord_start "Ah, my friend!" when … { … }`: a dialog line. Its text's holes and `when` go into the
    /// line's condition (the kit shows the line only while it holds), the block into its consequence.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn talk_item(
        &mut self,
        player: bool,
        from: &Ident,
        to: &Ident,
        text: &Expr,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = match when {
            Some(when) => {
                let what = format!("talk {} -> {}", from.text, to.text);
                self.debug_when(when, &what, false)
                    .and_then(|()| self.cond(when))
            }
            None => Ok(()),
        };
        let shown = match result {
            Ok(()) => self.record_text(text),
            Err(error) => Err(error),
        };
        self.locals.pop();
        let condition = self.end_block();
        let shown = shown?;
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let result = self.stmts(body);
        self.locals.pop();
        let consequence = self.end_block();
        result?;
        self.dialog_lines.push(crate::DialogLine {
            player,
            from: from.text.clone(),
            to: to.text.clone(),
            text: shown,
            condition,
            consequence,
            origin: format!("{}:{}", self.file, span.line),
        });
        Ok(())
    }

    /// `extend menu.camp { option … }`: options appended to a kit menu.
    pub(super) fn extend_item(
        &mut self,
        target: &Path,
        options: &[crate::ast::MenuOption],
        span: Span,
    ) -> Result<(), Error> {
        let parts: Vec<String> = target.parts.iter().map(|part| part.text.clone()).collect();
        let [kind, menu] = parts.as_slice() else {
            return Err(self.error(
                target.span,
                "`extend` takes a kit menu: `extend menu.camp { option … }`",
            ));
        };
        if kind != "menu" {
            return Err(self.error(
                target.span,
                &format!("only menus can be extended yet (`extend menu.<name>`), not '{kind}'"),
            ));
        }
        if self.record_ref(&parts).is_none() {
            return Err(self.error(target.span, &format!("the kit has no menu '{menu}'")));
        }
        if options.is_empty() {
            return Err(self.error(span, "`extend` needs at least one `option`"));
        }
        for option in self.in_code_context(CodeContext::Menu, |ctx| ctx.menu_options_of(options))? {
            self.menu_options.push((menu.clone(), option));
        }
        Ok(())
    }

    /// The options of a menu block: the text's holes and `when` go into the option's condition, the block into its
    /// consequence. Ids get the feature's prefix so two features never share one (`mno_uw_<feature>_<id>`).
    pub(super) fn menu_options_of(
        &mut self,
        options: &[crate::ast::MenuOption],
    ) -> Result<Vec<crate::MenuOpt>, Error> {
        let mut out: Vec<crate::MenuOpt> = Vec::new();
        for option in options {
            let id = format!("uw_{}_{}", self.here(), option.id.text);
            if out.iter().any(|o| o.id == id) {
                return Err(self.error(
                    option.id.span,
                    &format!("option '{}' is written twice here", option.id.text),
                ));
            }
            self.begin_block();
            self.locals.push(BTreeMap::new());
            let mut result = match &option.when {
                Some(when) => {
                    let what = format!("option {}", option.id.text);
                    self.debug_when(when, &what, false)
                        .and_then(|()| self.cond(when))
                }
                None => Ok(()),
            };
            let text = match result {
                Ok(()) => self.record_text(&option.text),
                Err(error) => Err(error),
            };
            self.locals.pop();
            let condition = self.end_block();
            let text = text?;
            self.begin_block();
            self.locals.push(BTreeMap::new());
            result = self.stmts(&option.body);
            self.locals.pop();
            let consequence = self.end_block();
            result?;
            // The placement the option was written with (`new menu.<m>.<o> before …`, E4): the anchor
            // path's last part is the existing option's bare name. Ordinary `option`s carry `End`.
            let place = match &option.place {
                crate::ast::OptionPlace::End => crate::OptionPlace::End,
                crate::ast::OptionPlace::After(anchor) => crate::OptionPlace::After(
                    anchor
                        .parts
                        .last()
                        .map(|p| p.text.clone())
                        .unwrap_or_default(),
                ),
                crate::ast::OptionPlace::Before(anchor) => crate::OptionPlace::Before(
                    anchor
                        .parts
                        .last()
                        .map(|p| p.text.clone())
                        .unwrap_or_default(),
                ),
            };
            out.push(crate::MenuOpt {
                id,
                text,
                condition,
                consequence,
                place,
            });
        }
        Ok(out)
    }

    /// A text written into a record field (a menu's or an option's text): the engine fills its `{reg}`/`{s}` holes
    /// when it shows it, so the operations that fill them are emitted into the current block. Never empty: the kit
    /// writes a record text as one word, and an empty one would break the file.
    pub(super) fn record_text(&mut self, expr: &Expr) -> Result<String, Error> {
        let span = expr.span();
        if !matches!(expr, Expr::Text { .. }) {
            return Err(self.error(
                span,
                "a menu text is written in quotes: `\"Rest for {hours} hours\"`",
            ));
        }
        match self.expr(expr)? {
            Arg::Text(text) => {
                let text = text.strip_prefix('@').unwrap_or(&text).to_owned();
                if text.trim().is_empty() {
                    return Err(self.error(span, "a menu text cannot be empty"));
                }
                Ok(text)
            }
            Arg::Name(reg) if is_str_reg(&reg) => Ok(format!("{{{reg}}}")),
            _ => Err(self.error(span, "a menu text is written in quotes")),
        }
    }

    /// `var agent.stamina = 100`: the start value written into the spawned agent's slot, clamped.
    /// A static-table kind (`var troop.loyalty = 50`, DIL_V1 B4): the clamped value is written
    /// into every record of the table at `game_start`, enumerated the way a `for t in troop`
    /// loop is (`stmt.rs::for_head`: the kit's `try_for_<kind>s` when it has one — `party` —
    /// else `try_for_range` over the atlas table's entry count).
    pub(super) fn init_field(&mut self, kind: &Ident, decl: &VarDecl) -> Result<(), Error> {
        let Some(init) = &decl.init else {
            return Ok(());
        };
        let key = (kind.text.clone(), decl.name.text.clone());
        let Some(field) = self.fields.get(&key) else {
            return Ok(());
        };
        let (slot, range) = (field.slot, field.range);
        self.begin_block();
        let result = (|| -> Result<(), Error> {
            let value = self.expr(init)?;
            let target = self.temp();
            self.emit("assign", vec![target.clone(), value], decl.span)?;
            self.clamp(&target, range, decl.span)?;
            if kind.text == "agent" {
                return self.emit(
                    "agent_set_slot",
                    vec![Arg::Local(AGENT_LOCAL.to_owned()), Arg::Int(slot), target],
                    decl.span,
                );
            }
            // a town, castle or village shares the party slot array (and its table/loop)
            let space = slot_space(&kind.text);
            let holder = self.temp_for();
            if let Some(op) = self.loop_op_of_kind(space) {
                self.emit(&op, vec![holder.clone()], decl.span)?;
            } else if let Some(table) = self.table_of_kind(space) {
                let count = table.entries.len() as i64;
                self.emit(
                    "try_for_range",
                    vec![holder.clone(), Arg::Int(0), Arg::Int(count)],
                    decl.span,
                )?;
            } else {
                return Err(self.error(
                    decl.span,
                    &format!(
                        "a start value for `{}` fields is not built yet (no table of {} to write it into at game start); leave it out, a new field starts at 0",
                        kind.text, kind.text
                    ),
                ));
            }
            self.uir_rec.begin_loop(decl.span.line);
            let set = self.emit(
                &format!("{space}_set_slot"),
                vec![holder, Arg::Int(slot), target],
                decl.span,
            );
            self.uir_rec.end_loop();
            set?;
            self.emit("try_end", Vec::new(), decl.span)
        })();
        let ops = self.end_block();
        result?;
        if kind.text == "agent" {
            self.agent_init.extend(ops);
        } else {
            self.start.extend(ops);
        }
        Ok(())
    }

    /// `var x = 5` at game start: the UW global gets its declared value, clamped to its range.
    pub(super) fn init_var(&mut self, decl: &VarDecl) -> Result<(), Error> {
        self.begin_block();
        let result = self.init_var_ops(decl);
        let ops = self.end_block();
        self.start.extend(ops);
        result
    }

    pub(super) fn init_var_ops(&mut self, decl: &VarDecl) -> Result<(), Error> {
        let name = self.global_for(&self.feature, &decl.name.text);
        let target = Arg::Global(name);
        if let Some(init) = &decl.init {
            let value = self.expr(init)?;
            self.emit("assign", vec![target.clone(), value], decl.span)?;
        }
        let key = (self.feature.clone(), decl.name.text.clone());
        let range = self.globals.get(&key).copied().flatten();
        self.clamp(&target, range, decl.span)
    }

    pub(super) fn fn_item(
        &mut self,
        name: &Ident,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        body: &Block,
    ) -> Result<(), Error> {
        // Wrap/copy distinction (ROADMAP E6): the parser turns an answer override's body into a plain function
        // (`override__<script>`), so a copy-form `native(…)` there is refused here by name; in any other fn,
        // `native(…)` as a value is refused too (`native()` keeps Native's body only inside an `override`).
        if let Some(at) = block_native_copy_span(body, false) {
            let message = match name.text.strip_prefix("override__") {
                Some(script) => format!("`native(…)` used as a value is the copy form, which is not built yet (ROADMAP E6): Native's body is not copied into the override. Write the wrap form instead — `native()` alone on its own line (`override script.{script} {{ …; native(); … }}`) — or a body that answers itself (`override script.{script} -> number {{ return … }}`)"),
                None => "`native(…)` gives no value: `native()` keeps Native's own body only as a line of its own inside an `override` (the wrap form, ROADMAP E6); used as a value it would be the copy form, which is not built yet".to_owned(),
            };
            return Err(self.error(at, &message));
        }
        let script = format!("uw_{}_{}", self.here(), name.text);
        self.ret_tuple = self
            .fn_tuples
            .get(&(self.feature.clone(), name.text.clone()))
            .cloned();
        self.ret_bool = self
            .bool_fns
            .contains(&(self.feature.clone(), name.text.clone()));
        self.ret_number = self
            .number_fns
            .contains(&(self.feature.clone(), name.text.clone()));
        self.ret_text = self
            .text_fns
            .contains(&(self.feature.clone(), name.text.clone()));
        self.ret_pos = self
            .pos_fns
            .contains(&(self.feature.clone(), name.text.clone()));
        let flow = self
            .flows
            .contains_key(&(self.feature.clone(), name.text.clone()));
        if flow {
            // its start script gives the handle; a `return` is [`Ctx::flow_body`]'s
            (self.ret_tuple, self.ret_number, self.ret_text, self.ret_pos) =
                (None, false, false, false);
        }
        if self.ret_bool {
            if let Some(at) = bare_return(body) {
                self.ret_bool = false;
                return Err(self.error(at, "a `-> bool` function returns true or false on every path: write `return false`"));
            }
        }
        self.ret_bool &= !flow;
        if self.ret_number {
            if let Some(at) = bare_return(body) {
                self.ret_number = false;
                return Err(self.error(
                    at,
                    "a `-> number` function returns a number on every path: write `return 0`",
                ));
            }
            if !block_always_returns_value(body) {
                self.ret_number = false;
                return Err(self.error(
                    name.span,
                    "a `-> number` function must return a number on every path",
                ));
            }
        }
        if self.ret_text {
            if let Some(at) = bare_return(body) {
                self.ret_text = false;
                return Err(self.error(
                    at,
                    "a `-> text` function returns a text on every path: write `return \"\"`",
                ));
            }
            if !block_always_returns_value(body) {
                self.ret_text = false;
                return Err(self.error(
                    name.span,
                    "a `-> text` function must return a text on every path",
                ));
            }
        }
        if self
            .ret_tuple
            .as_ref()
            .is_some_and(|ks| ks.iter().any(|k| k.as_deref() == Some(TEXT_KIND)))
        {
            if let Some(at) = bare_return(body) {
                self.ret_tuple = None;
                return Err(self.error(
                    at,
                    "a tuple function with `text` must return its tuple on every path",
                ));
            }
            if !block_always_returns_value(body) {
                self.ret_tuple = None;
                return Err(self.error(
                    name.span,
                    "a tuple function with `text` must return its tuple on every path",
                ));
            }
        }
        for kind in param_kinds.iter().flatten() {
            if let Some(message) = self.param_type_problem(&kind.text) {
                return Err(self.error(kind.span, &message));
            }
        }
        // UIR fn boundary (B0.6 M1, recorder-only): opens this function's recorded
        // region; `close_script` ends it. Emission is unaffected.
        self.uir_rec.begin_fn(script.clone(), name.span.line);
        self.begin_block();
        self.locals.push(BTreeMap::new());
        self.cur_fn_reg = None;
        self.cur_line = name.span.line;
        let mut result = self.take_params(params, param_kinds);
        if result.is_ok() && self.ret_bool {
            // the answer is kept in a local (a call inside the body may change reg0) and starts false, so a path
            // that ends without `return` gives false, never the previous call's answer
            result = self.emit(
                "assign",
                vec![Arg::Local(BOOL_RET.to_owned()), Arg::Int(0)],
                name.span,
            );
        }
        if result.is_ok() {
            result = if flow {
                self.flow_body(name)
            } else {
                self.stmts(body)
            };
        }
        if result.is_ok() && self.ret_bool {
            result = self.emit(
                "assign",
                vec![Arg::Reg(0), Arg::Local(BOOL_RET.to_owned())],
                name.span,
            );
        }
        self.close_script(script, name.span.line, result)
    }

    /// Reads a script's parameters into locals of the written names: the opening of a `fn` and of a listener.
    pub(super) fn take_params(
        &mut self,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
    ) -> Result<(), Error> {
        let mut result = Ok(());
        // the engine's parameter number: a list parameter takes three (holder, first slot, size)
        let mut slot_no = 0;
        let mut text_no = 0;
        for (index, param) in params.iter().enumerate() {
            let local = format!(":{}", param.text);
            if param_kinds
                .get(index)
                .cloned()
                .flatten()
                .is_some_and(|kind| kind.text == "text")
            {
                // a text parameter arrives in its string register, not as an engine parameter (B2.1)
                if text_no == self.text_param_max() {
                    result = Err(self.error(
                        param.span,
                        &format!(
                            "a function takes at most {} text parameters (string registers)",
                            self.text_param_max()
                        ),
                    ));
                    break;
                }
                let reg = self.text_param_reg(text_no);
                text_no += 1;
                self.bind_text(&param.text, &reg);
                continue;
            }
            let list_kind = param_kinds
                .get(index)
                .cloned()
                .flatten()
                .map(|k| k.text)
                .filter(|k| is_list_kind(k));
            if let Some(list_kind) = list_kind {
                // the descriptor's locals are the compiler's own (`:_uwlist3_len`), never a written name
                let local = self.list_local();
                self.declare_local(&param.text, &local, Some(list_kind));
                for part in ["holder", "base", "len"] {
                    slot_no += 1;
                    // (store_script_param,<destination>,<script_param_no>)
                    result = self.emit(
                        "store_script_param",
                        vec![Arg::Local(format!("{local}_{part}")), Arg::Int(slot_no)],
                        param.span,
                    );
                    if result.is_err() {
                        break;
                    }
                }
                if result.is_err() {
                    break;
                }
                continue;
            }
            if param_kinds
                .get(index)
                .cloned()
                .flatten()
                .is_some_and(|k| k.text == "pos")
            {
                // a `pos` takes four engine parameters (x, y, z, turn around z) and is built again here
                match self.pos_param(param, slot_no) {
                    Ok(last) => slot_no = last,
                    Err(error) => {
                        result = Err(error);
                        break;
                    }
                }
                continue;
            }
            slot_no += 1;
            if param_kinds
                .get(index)
                .cloned()
                .flatten()
                .is_some_and(|k| k.text == "bool")
            {
                self.bool_vars.insert(local.clone());
            }
            let kind = param_kinds
                .get(index)
                .cloned()
                .flatten()
                .map(|kind| kind.text)
                .filter(|kind| !matches!(kind.as_str(), "number" | "bool"));
            self.declare_local(&param.text, &local, kind);
            // (store_script_param,<destination>,<script_param_no>)
            result = self.emit(
                "store_script_param",
                vec![Arg::Local(local), Arg::Int(slot_no)],
                param.span,
            );
            if result.is_err() {
                break;
            }
        }
        result
    }

    /// Ends the script whose block and scope are open: keeps its operations and where they come from.
    pub(super) fn close_script(
        &mut self,
        script: String,
        line: u32,
        result: Result<(), Error>,
    ) -> Result<(), Error> {
        self.locals.pop();
        // the parameters' bool marks end with the function (feature variables start with `$`)
        self.bool_vars.retain(|name| !name.starts_with(':'));
        self.ret_tuple = None;
        self.ret_number = false;
        self.ret_text = false;
        self.ret_bool = false;
        self.ret_pos = false;
        let (ops, lines) = self.end_block_lines();
        // UIR fn boundary (B0.6 M1): closes the region `fn_item` opened (for an
        // event script, the lazily opened anonymous one).
        self.uir_rec.end_fn();
        if let Some(held) = self.cur_fn_reg.take() {
            self.fn_regs
                .insert(script.clone(), (self.file.clone(), held.0, held.1));
        }
        result?;
        self.script_origins.push(crate::ScriptOrigin {
            script: script.clone(),
            file: self.path.clone(),
            line,
            ops: ops
                .iter()
                .zip(lines.iter().chain(std::iter::repeat(&0)))
                .map(|(op, line)| (op.name.clone(), *line))
                .collect(),
        });
        self.scripts.push((script, ops));
        Ok(())
    }

    pub(super) fn on_item(
        &mut self,
        event: &Path,
        bound: &Option<Ident>,
        bound_kind: &Option<Ident>,
        when: &Option<Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let name: Vec<&str> = event.parts.iter().map(|part| part.text.as_str()).collect();
        if let ["mission", trigger] = name.as_slice() {
            if trigger.starts_with("scene_prop_") {
                return Err(self.error(
                    event.span,
                    &format!("the kit runs `ti_on_{trigger}` only in a scene prop's own triggers: write `on scene_prop.<name>.{}`", trigger.trim_start_matches("scene_prop_")),
                ));
            }
            return self.mission_event_item(
                trigger,
                event,
                bound.as_ref(),
                bound_kind.as_ref(),
                when.as_ref(),
                body,
                None,
            );
        }
        if let ["scene_prop", prop, trigger] = name.as_slice() {
            return self.scene_prop_event_item(
                prop,
                trigger,
                event,
                bound.as_ref(),
                bound_kind.as_ref(),
                when.as_ref(),
                body,
            );
        }
        if let ["item", item, trigger] = name.as_slice() {
            return self.item_event_item(
                item,
                trigger,
                event,
                bound.as_ref(),
                bound_kind.as_ref(),
                when.as_ref(),
                body,
            );
        }
        if let ["map_icon", icon, trigger] = name.as_slice() {
            return self.map_icon_event_item(
                icon,
                trigger,
                event,
                bound.as_ref(),
                bound_kind.as_ref(),
                when.as_ref(),
                body,
            );
        }
        if let ["simple_trigger", event_name] = name.as_slice() {
            return self.simple_trigger_event_item(
                event_name,
                event,
                bound.as_ref(),
                bound_kind.as_ref(),
                when.as_ref(),
                body,
            );
        }
        if bound_kind.is_some() {
            return Err(self.error(
                span,
                "only a mission event's bound name takes a kind (`on mission.agent_hit(a: agent)`)",
            ));
        }
        if let ["key", edge @ ("pressed" | "released")] = name.as_slice() {
            let pressed = *edge == "pressed";
            return self.key_item(pressed, event, bound.as_ref(), when.as_ref(), body, span);
        }
        if let ["menu", menu, "enter"] = name.as_slice() {
            return self.menu_enter_item(menu, event, bound.as_ref(), when.as_ref(), body, span);
        }
        if let ["game", hook] = name.as_slice() {
            return self.game_hook_item(hook, event, bound.as_ref(), when.as_ref(), body, span);
        }
        Err(self.error(
            event.span,
            &format!("`on {}` is not lowered yet", name.join(".")),
        ))
    }

    /// A written `game.<hook>` resolved as `on game.<hook>` resolves it (and as a `wait game.<hook>`
    /// must, D5k-a): the canonical script name (`game_<hook>` without case), where the script comes
    /// from (a kit hook the build appends to, or an engine-only one the build makes) and the channels
    /// it answers through (`kit-meta/hooks.toml`/`engine_hooks.toml`). An unknown hook is the same
    /// error both ways.
    pub(super) fn game_hook_resolved(
        &self,
        hook: &str,
        event: &Path,
    ) -> Result<(String, super::kit::HookSource, Vec<String>), Error> {
        let written = format!("game_{hook}");
        // the hook's canonical name: `on game.Get_Troop_Wage` is `game_get_troop_wage`, so the build names (and
        // finds) the script the engine looks for
        let script = super::kit::engine_hook(&written).map_or(written, |h| h.script.clone());
        let source = match super::kit::engine_hook(&script) {
            Some(found)
                if found.source == super::kit::HookSource::EngineOnly
                    && !self.atlas.is_hook(&script) =>
            {
                super::kit::HookSource::EngineOnly
            }
            _ if self.atlas.is_hook(&script) => super::kit::HookSource::Kit,
            _ => {
                let mut names: Vec<String> = self
                    .atlas
                    .hooks
                    .iter()
                    .map(|h| h.replacen("game_", "game.", 1))
                    .collect();
                names.extend(
                    super::kit::engine_hooks()
                        .iter()
                        .filter(|h| h.source == super::kit::HookSource::EngineOnly)
                        .map(|h| h.script.replacen("game_", "game.", 1)),
                );
                let near = names
                    .iter()
                    .find(|n| n.contains(hook) || hook.contains(n.trim_start_matches("game.")));
                let hint = near.map_or_else(
                    || "engine hooks are the kit's `game_*` scripts (`kit-meta/hooks.toml`) and `kit-meta/engine_hooks.toml`".to_owned(),
                    |n| format!("did you mean `{n}`?"),
                );
                return Err(self.error(
                    event.span,
                    &format!("`game.{hook}` is not an engine hook: {hint}"),
                ));
            }
        };
        let channels = super::kit::engine_hook(&script)
            .map(|h| h.channels.clone())
            .unwrap_or_default();
        Ok((script, source, channels))
    }

    /// `on game.<hook> (a)? (when …)? { … }` (DIL_V1 §14): a listener of the engine hook script `game_<hook>`,
    /// one rule for every hook, none named by hand. A kit hook (`kit-meta/hooks.toml`, defined by the kit) gets the
    /// block at the end of its Native body, after the Native answer; an engine-only hook (`kit-meta/engine_hooks.toml`,
    /// names from the engine's own log) gets a script of that name made of its listeners. Each listener is its own
    /// `try_begin … try_end`, so a failing `when` never stops Native's code or another listener; on a hook whose
    /// answer is `reg0` the register is kept around the block. The bound name gets the hook's first parameter.
    /// Listeners do not answer: owning the answer is `override script.game_<hook>` (E10).
    pub(super) fn game_hook_item(
        &mut self,
        hook: &str,
        event: &Path,
        bound: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let (script, source, channels) = self.game_hook_resolved(hook, event)?;
        let what = format!("on game.{hook}");
        if script == "game_start" && bound.is_some() {
            return Err(self.error(span, "`on game.start` takes no bound object"));
        }
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        if let Some(bound) = bound {
            let local = format!(":{}", bound.text);
            // (store_script_param,<destination>,<script_param_no>): the Native body may read `_1` itself, and the
            // kit warns when `store_script_param_1` comes twice in one script
            result = self.emit(
                "store_script_param",
                vec![Arg::Local(local.clone()), Arg::Int(1)],
                bound.span,
            );
            // Infer the first parameter's object kind from hooks.toml (e.g. `game_event_party_encounter`
            // param1 is `party`) so comparisons like `enc == party.my_town` stay in engine units instead
            // of dividing raw IDs by 1000.
            let bound_kind = self
                .hook_param_kinds(&script, std::slice::from_ref(bound), &[None])
                .into_iter()
                .next()
                .flatten()
                .map(|ident| ident.text);
            self.declare_local(&bound.text, &local, bound_kind);
        }
        if let (Ok(()), Some(condition)) = (&result, when) {
            result = self
                .debug_when(condition, &what, false)
                .and_then(|()| self.when_cond(condition, &what));
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let inner = self.end_block();
        result?;
        let ops = listener_ops(inner, channels.iter().any(|c| c == "reg0"), &script);
        if script == "game_start" {
            self.start.extend(ops);
            return Ok(());
        }
        let list = match source {
            super::kit::HookSource::Kit => &mut self.hook_appends,
            super::kit::HookSource::EngineOnly => &mut self.hook_scripts,
        };
        match list.iter_mut().find(|(name, _)| *name == script) {
            Some((_, existing)) => existing.extend(ops),
            None => list.push((script, ops)),
        }
        Ok(())
    }

    /// ROADMAP D5k-a (game family): the one forwarding block of a `wait game.<hook>` (per hook): in the
    /// hook script itself — appended to a kit hook's Native body (`hook_appends`, or `self.start` for
    /// `game_start`, where `on game.start` goes), or in the script the build makes for an engine-only
    /// hook (`hook_scripts`) — it reads the hook's first script parameter (`store_script_param …, 1`,
    /// the value an `on game.<hook>(a)` bound name gets; a `game_*` script has no trigger parameters)
    /// and calls the synthetic event's dispatch script with it, so every hidden listener of a wait on
    /// this hook runs in written order (each behind its own flow-state guard -- see `flow.rs`). It is
    /// one listener block like `on game.<hook>`'s own (`listener_ops`: its own `try_begin … try_end`,
    /// and `reg0` kept around it when the hook answers in `reg0`), so it never stops Native's answer or
    /// another listener. Made once; a second wait reuses it.
    pub(super) fn game_wait_forward(
        &mut self,
        script: &str,
        source: &super::kit::HookSource,
        channels: &[String],
        hook: &str,
    ) {
        let dispatch = Arg::Name(format!(
            "script_{}",
            self.event_script(&("game".to_owned(), hook.to_owned()))
        ));
        let calls_dispatch = |ops: &[Op]| {
            ops.iter()
                .any(|op| op.name == "call_script" && op.args.first() == Some(&dispatch))
        };
        if script == "game_start" {
            if calls_dispatch(&self.start) {
                return;
            }
        } else {
            let list = match source {
                super::kit::HookSource::Kit => &self.hook_appends,
                super::kit::HookSource::EngineOnly => &self.hook_scripts,
            };
            if list.iter().any(|(name, ops)| name == script && calls_dispatch(ops)) {
                return;
            }
        }
        let plain = |name: &str, args: Vec<Arg>| Op {
            name: name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        };
        let value = Arg::Local(":uw_game_value".to_owned());
        let inner = vec![
            plain(
                "store_script_param",
                vec![value.clone(), Arg::Int(1)],
            ),
            plain("call_script", vec![dispatch, value]),
        ];
        let ops = listener_ops(
            inner,
            channels.iter().any(|channel| channel == "reg0"),
            script,
        );
        if script == "game_start" {
            self.start.extend(ops);
            return;
        }
        let list = match source {
            super::kit::HookSource::Kit => &mut self.hook_appends,
            super::kit::HookSource::EngineOnly => &mut self.hook_scripts,
        };
        match list.iter_mut().find(|(name, _)| name == script) {
            Some((_, existing)) => existing.extend(ops),
            None => list.push((script.to_owned(), ops)),
        }
    }

    /// `on mission.<event> (a: kind)? (when …)? { … }`: a trigger of every mission with the player, on the kit's
    /// `ti_on_<event>` (or `ti_<event>`: `mission.before_mission_start`). One rule for all of the kit's mission
    /// events (`agent_hit`, `agent_killed_or_wounded`, `item_picked_up`, …), none named by hand. The bound name
    /// gets the event's first value (`store_trigger_param_1`), typed with the written kind; the others are the
    /// kit's `trigger.param_2` …, and `game.trigger_result = v` answers events that take one.
    /// The kit trigger constant of `mission.<trigger>` (`ti_on_<trigger>`, or `ti_<trigger>`), with the
    /// same checks `on mission.*` makes: it exists, the kit runs it in mission templates (not scene props,
    /// presentations or another record), and the atlas defines it. Shared with `wait mission.*` (D5k-a).
    pub(super) fn mission_trigger_constant(&self, trigger: &str, event: &Path) -> Result<String, Error> {
        let constant = [format!("ti_on_{trigger}"), format!("ti_{trigger}")]
            .into_iter()
            .find(|name| {
                self.atlas.constant(name).is_some() || self.data.event_tables.contains_key(name)
            });
        let Some(constant) = constant else {
            return Err(self.error(
                event.span,
                &format!("the kit has no mission event `ti_on_{trigger}`; `on mission.<event>` takes the kit's `ti_on_*` names without `ti_on_`"),
            ));
        };
        if let Some(table) = self.data.event_tables.get(&constant) {
            if table != "mission_templates" && table != "any" {
                let hint = match table.as_str() {
                    "scene_props" => format!(
                        "; write `on scene_prop.<name>.{}`",
                        trigger.trim_start_matches("scene_prop_")
                    ),
                    "presentations" => {
                        "; put it inside `screen <name> { on <event> { ... } }`".to_owned()
                    }
                    other => format!("; attach it to a `{other}` record instead of `on mission.*`"),
                };
                return Err(self.error(
                    event.span,
                    &format!("the kit runs `{constant}` only in `{table}` triggers, not `mission_templates`{hint}"),
                ));
            }
        }
        if self.atlas.constant(&constant).is_none() {
            return Err(self.error(
                event.span,
                &format!("the atlas does not define `{constant}`"),
            ));
        }
        Ok(constant)
    }

    /// ROADMAP D5k-a: the one forwarding trigger of a `wait mission.<trigger>` (per trigger and placement):
    /// on the kit's `ti_*` event it reads the trigger's first parameter and calls the synthetic event's
    /// dispatch script with it, so every hidden listener of a wait on this event runs in written order
    /// (each behind its own flow-state guard -- see `flow.rs`). Made once; a second wait (or the same wait
    /// written into a flow by `wait f()` and again in `f` itself) reuses it.
    pub(super) fn mission_wait_forward(&mut self, trigger: &str, constant: &str, target: &crate::MissionTarget) {
        let dispatch = Arg::Name(format!(
            "script_{}",
            self.event_script(&("mission".to_owned(), trigger.to_owned()))
        ));
        let forwarded = self.mission_events.iter().any(|t| {
            t.when == crate::TriggerWhen::Event(constant.to_owned())
                && &t.target == target
                && t.body
                    .iter()
                    .any(|op| op.name == "call_script" && op.args.first() == Some(&dispatch))
        });
        if forwarded {
            return;
        }
        let plain = |name: &str, args: Vec<Arg>| Op {
            name: name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        };
        let value = Arg::Local(":uw_mission_value".to_owned());
        self.mission_events.push(crate::MissionTrigger {
            when: crate::TriggerWhen::Event(constant.to_owned()),
            conditions: Vec::new(),
            body: vec![
                plain("store_trigger_param_1", vec![value.clone()]),
                plain("call_script", vec![dispatch, value]),
            ],
            target: target.clone(),
        });
    }

    /// `new_record_handlers`' per-handler door: the same lowering as a top-level `on mission.<event>`
    /// ([`mission_event_item`](Self::mission_event_item) with the target forced), so the event
    /// validation ([`mission_trigger_constant`](Self::mission_trigger_constant): the kit constant
    /// exists and runs in mission templates), the bound name's kind check and the `when` split are
    /// one rule, written once.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mission_event_item(
        &mut self,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        forced: Option<&crate::MissionTarget>,
    ) -> Result<(), Error> {
        let constant = self.mission_trigger_constant(trigger, event)?;
        if let Some(kind) = bound_kind {
            if !self.is_kind(&kind.text) {
                return Err(self.error(
                    kind.span,
                    &format!("'{}' is not a kind of object", kind.text),
                ));
            }
        }
        // C2.3 (DIL_V1 §10, C3): a top-level conjunct `mission.template == mission_template.<name>` has no
        // runtime reader, so it is resolved here at compile time: the trigger goes to that template alone
        // (`MissionTarget::Named`) and the conjunct leaves the condition. The rest of the `when` stays in the
        // trigger's conditions; a `mission.template` in any other shape is left there for `when_cond` to reject.
        let (target, condition) = match when {
            Some(when) => self.template_target(when)?,
            None => (crate::MissionTarget::WithPlayer, None),
        };
        // A handler written inside a `new mission_template` body (C5.4) already belongs to that
        // template: the forced target wins, and a `when` conjunct naming a different template is an
        // error rather than a trigger that silently never runs (the same rule as two conjuncts).
        let target = match forced {
            None => target,
            Some(forced) => {
                if target != crate::MissionTarget::WithPlayer && &target != forced {
                    let here = match forced {
                        crate::MissionTarget::Named(names) => names.join("`, `mission_template."),
                        crate::MissionTarget::WithPlayer => String::new(),
                    };
                    let there = match &target {
                        crate::MissionTarget::Named(names) => names.join("`, `mission_template."),
                        crate::MissionTarget::WithPlayer => unreachable!(),
                    };
                    return Err(self.error(
                        event.span,
                        &format!(
                            "this handler is inside `mission_template.{here}`, but its `when` names \
                             `mission_template.{there}`: write the handler in that template, or drop \
                             the conjunct (inside its own template it needs no placement)"
                        ),
                    ));
                }
                forced.clone()
            }
        };
        // The `when` goes into the trigger's conditions: when it fails the trigger does not fire at all, so the
        // engine does what it does without it (an `escape_pressed` with a failing `when` leaves Esc to the game).
        // Conditions and body run apart in the engine, so each reads the event's value itself.
        let mut conditions = Vec::new();
        let mut result = Ok(());
        for part in 0..2 {
            if part == 0 && condition.is_none() {
                continue;
            }
            self.begin_block();
            self.locals.push(BTreeMap::new());
            if let Some(bound) = bound {
                let local = format!(":{}", bound.text);
                result = self.emit(
                    "store_trigger_param_1",
                    vec![Arg::Local(local.clone())],
                    bound.span,
                );
                self.declare_local(
                    &bound.text,
                    &local,
                    bound_kind.map(|kind| kind.text.clone()),
                );
            }
            if result.is_ok() {
                result = match (part, condition.as_ref()) {
                    (0, Some(condition)) => {
                        let what = format!("on mission.{trigger}");
                        self.debug_when(condition, &what, true)
                            .and_then(|()| self.when_cond(condition, &what))
                    }
                    _ => self.stmts(body),
                };
            }
            self.locals.pop();
            let ops = self.end_block();
            result.clone()?;
            if part == 0 {
                conditions = ops;
            } else {
                self.mission_events.push(crate::MissionTrigger {
                    when: crate::TriggerWhen::Event(constant.clone()),
                    conditions: std::mem::take(&mut conditions),
                    body: ops,
                    target: target.clone(),
                });
            }
        }
        Ok(())
    }

    /// The handlers written inside a `new` record's body (ROADMAP C5.4, U7): `on <event> { … }` and
    /// `every <period> { … }` between the fields become triggers of that record alone — the scene-prop
    /// precedent (`on scene_prop.<name>.<event>` goes into the prop record's own list) applied to a
    /// mission template, whose triggers are its last field. Only a `mission_template` has such a list
    /// to receive them; on any other record the handler is refused, with the top-level spelling named.
    /// The target is the template's written name (as a top-level `when mission.template ==
    /// mission_template.<name>` over a `new` template resolves it, [`template_names`](Self::template_names)),
    /// so the build's `AppendTriggers` patch lands on the record the `new` patch just made.
    pub(super) fn new_record_handlers(
        &mut self,
        kind: &Ident,
        id: &Ident,
        handlers: &[crate::ast::RecordHandler],
    ) -> Result<(), Error> {
        if handlers.is_empty() {
            return Ok(());
        }
        if kind.text != "mission_template" {
            let span = match &handlers[0] {
                crate::ast::RecordHandler::On { span, .. } => *span,
                crate::ast::RecordHandler::Every { span, .. } => *span,
            };
            return Err(self.error(
                span,
                &format!(
                    "`on`/`every` inside a `new {}` record would go into that record's own trigger \
                     list, and only a `mission_template` has one: write the handler at the top level \
                     (`on mission.agent_hit(a: agent) {{ … }}` / `every 5 seconds {{ … }}`), or make \
                     the record a mission template",
                    kind.text
                ),
            ));
        }
        let target = crate::MissionTarget::Named(vec![id.text.clone()]);
        for handler in handlers {
            match handler {
                crate::ast::RecordHandler::On {
                    event,
                    bound,
                    bound_kind,
                    when,
                    body,
                    ..
                } => {
                    // Inside the template the event is the bare trigger name (`agent_hit`); the
                    // top-level `mission.agent_hit` spelling is the same trigger and also accepted.
                    let parts: Vec<&str> = event.parts.iter().map(|part| part.text.as_str()).collect();
                    let trigger = match parts.as_slice() {
                        [one] => *one,
                        ["mission", one] => *one,
                        _ => {
                            return Err(self.error(
                                event.span,
                                &format!(
                                    "`on {}` inside a mission template takes a mission event name \
                                     alone (`on agent_hit(a: agent) {{ … }}`), not a path",
                                    dotted(event)
                                ),
                            ))
                        }
                    };
                    if trigger.starts_with("scene_prop_") {
                        return Err(self.error(
                            event.span,
                            &format!("the kit runs `ti_on_{trigger}` only in a scene prop's own triggers: write `on scene_prop.<name>.{}`", trigger.trim_start_matches("scene_prop_")),
                        ));
                    }
                    self.mission_event_item(
                        trigger,
                        event,
                        bound.as_ref(),
                        bound_kind.as_ref(),
                        when.as_ref(),
                        body,
                        Some(&target),
                    )?;
                }
                crate::ast::RecordHandler::Every {
                    period,
                    when,
                    body,
                    span,
                } => self.template_every_item(period, when.as_ref(), body, *span, &target)?,
            }
        }
        Ok(())
    }

    /// `every <period> (when …)? { … }` inside a `new mission_template` body (C5.4): an interval
    /// trigger of that template alone. A mission template's intervals are mission time (the kit's
    /// trigger interval is in seconds, `0` every frame), so a game-clock period (`6 hours`) is
    /// refused here — top-level `every` on the game clock runs in every mission through the campaign
    /// dispatcher, which is a different promise than "in this template only".
    pub(super) fn template_every_item(
        &mut self,
        period: &Expr,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
        target: &crate::MissionTarget,
    ) -> Result<(), Error> {
        let frame_const = self
            .consts
            .contains_key(&(self.feature.clone(), "frame".to_owned()));
        let seconds = if !frame_const
            && matches!(period, Expr::Path(p) if p.parts.len() == 1 && p.parts[0].text == "frame")
        {
            0.0
        } else {
            let (clock, ticks, text) = self.duration_ticks(period, "every")?;
            if clock != Clock::Mission {
                return Err(self.error(
                    span,
                    &format!(
                        "`every {text}` inside a mission template is mission time only (`every 5 seconds`): \
                         a game-clock period belongs to a top-level `every`, which runs in every mission"
                    ),
                ));
            }
            ticks as f64 / 1000.0
        };
        // The `when` goes into the trigger's conditions, as in `mission_event_item`: conditions and
        // body run apart in the engine, so each part is lowered in its own block.
        let mut conditions = Vec::new();
        let mut result = Ok(());
        for part in 0..2 {
            if part == 0 && when.is_none() {
                continue;
            }
            self.begin_block();
            self.locals.push(BTreeMap::new());
            if result.is_ok() {
                result = match (part, when) {
                    (0, Some(condition)) => {
                        let what = "every (in a mission template)".to_owned();
                        self.debug_when(condition, &what, false)
                            .and_then(|()| self.when_cond(condition, &what))
                    }
                    _ => self.stmts(body),
                };
            }
            self.locals.pop();
            let ops = self.end_block();
            result.clone()?;
            if part == 0 {
                conditions = ops;
            } else {
                self.mission_events.push(crate::MissionTrigger {
                    when: crate::TriggerWhen::Interval(seconds),
                    conditions: std::mem::take(&mut conditions),
                    body: ops,
                    target: target.clone(),
                });
            }
        }
        Ok(())
    }

    /// Splits a mission listener's `when` into its compile-time template placement and the condition that
    /// stays (C2.3): every top-level `and` conjunct of the form `mission.template == mission_template.<name>`
    /// (either side, the name also through a `const`) becomes [`MissionTarget::Named`]; the conjuncts left
    /// over are rejoined with `and` into the runtime condition. Two conjuncts naming different templates can
    /// never hold together, so they are an error rather than a trigger that silently never runs.
    pub(super) fn template_target(
        &mut self,
        when: &Expr,
    ) -> Result<(crate::MissionTarget, Option<Expr>), Error> {
        fn conjuncts<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
            match e {
                Expr::Binary {
                    op: BinOp::And,
                    left,
                    right,
                    ..
                } => {
                    conjuncts(left, out);
                    conjuncts(right, out);
                }
                other => out.push(other),
            }
        }
        let mut parts = Vec::new();
        conjuncts(when, &mut parts);
        let mut names: Vec<String> = Vec::new();
        let mut written: Vec<String> = Vec::new();
        let mut rest: Vec<Expr> = Vec::new();
        for part in parts {
            let Some((name, span)) = self.template_eq(part) else {
                rest.push(part.clone());
                continue;
            };
            let resolved = self.template_names(&name, span)?;
            if !names.is_empty() && resolved != names {
                return Err(self.error(
                    span,
                    &format!(
                        "this listener can only be in one mission template, but its `when` names both \
                         `mission_template.{}` and `mission_template.{}`: write one of them",
                        written.join("`, `mission_template."),
                        name
                    ),
                ));
            }
            names = resolved;
            written.push(name);
        }
        let rest = rest
            .into_iter()
            .reduce(|joined, next| Expr::Binary {
                op: BinOp::And,
                span: joined.span(),
                left: Box::new(joined),
                right: Box::new(next),
            });
        let target = if names.is_empty() {
            crate::MissionTarget::WithPlayer
        } else {
            crate::MissionTarget::Named(names)
        };
        Ok((target, rest))
    }

    /// `mission.template == <template>` (either operand order) → the written template name and the span of
    /// the `<template>` side. `None` for every other shape: the conjunct then stays in the runtime condition,
    /// where `when_cond` rejects a leftover `mission.template` with the C3 message.
    fn template_eq(&self, e: &Expr) -> Option<(String, Span)> {
        let Expr::Binary {
            op: BinOp::Eq,
            left,
            right,
            ..
        } = e
        else {
            return None;
        };
        let is_template = |side: &Expr| {
            matches!(side, Expr::Path(path)
                if path.parts.len() == 2 && path.parts[0].text == "mission" && path.parts[1].text == "template")
        };
        for (side, other) in [(left, right), (right, left)] {
            if is_template(side) {
                return self.template_path(other).map(|name| (name, other.span()));
            }
        }
        None
    }

    /// A written template (`mission_template.town_center`, or a `const` naming one) → the bare name after
    /// `mission_template.`. Anything else is not a compile-time template.
    fn template_path(&self, e: &Expr) -> Option<String> {
        let Expr::Path(path) = e else { return None };
        let parts: Vec<&str> = path.parts.iter().map(|part| part.text.as_str()).collect();
        match parts.as_slice() {
            ["mission_template", name] => Some((*name).to_owned()),
            [name] => self.template_const(&self.feature.clone(), name, 0),
            [feature, name] => {
                let (feature, _) = self.qualify(feature, name);
                self.template_const(&feature, name, 0)
            }
            _ => None,
        }
    }

    /// Follows a `const` chain to a `mission_template.<name>` path (cycles and a bounded chase stop it).
    fn template_const(&self, feature: &str, name: &str, depth: usize) -> Option<String> {
        if depth >= 8 {
            return None;
        }
        match self.consts.get(&(feature.to_owned(), name.to_owned()))? {
            Expr::Path(path) => {
                let parts: Vec<&str> =
                    path.parts.iter().map(|part| part.text.as_str()).collect();
                match parts.as_slice() {
                    ["mission_template", written] => Some((*written).to_owned()),
                    [next] => self.template_const(feature, next, depth + 1),
                    [next_feature, next] => {
                        let (next_feature, next) = self.qualify_in(feature, next_feature, next);
                        self.template_const(&next_feature, &next, depth + 1)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A written template name → the atlas entries bearing it, as the build names them (`name`, or `name#n`
    /// for every occurrence of a repeated name: the trigger then goes to each of them). A template this
    /// project makes itself (`new mission_template.<name>`) keeps its written name; an unknown one is an
    /// error with a did-you-mean, like every other atlas name.
    fn template_names(&self, written: &str, span: Span) -> Result<Vec<String>, Error> {
        let table = self.atlas.tables.get("mission_templates");
        let entries: Vec<&uw_atlas::Entry> = table
            .into_iter()
            .flat_map(|t| &t.entries)
            .filter(|e| entry_name(e).is_some_and(|n| n.eq_ignore_ascii_case(written)))
            .collect();
        if entries.is_empty() {
            if self
                .new_refs
                .contains_key(&("mission_template".to_owned(), written.to_owned()))
            {
                return Ok(vec![written.to_owned()]);
            }
            let near = nearest(
                written,
                table
                    .into_iter()
                    .flat_map(|t| &t.entries)
                    .filter_map(entry_name),
            );
            return Err(self.error(
                span,
                &format!(
                    "the kit has no mission_template '{written}'{}",
                    did_you_mean(near, |n| format!("mission_template.{n}"))
                ),
            ));
        }
        let repeated = entries.len() > 1;
        let mut names: Vec<String> = Vec::new();
        for entry in &entries {
            let name = entry_name(entry).unwrap_or(written);
            let found = match entry.dup {
                Some(dup) if repeated => format!("{name}#{dup}"),
                _ => name.to_owned(),
            };
            if !names.contains(&found) {
                names.push(found);
            }
        }
        Ok(names)
    }

    /// The kit constants a written scene-prop trigger name can mean, in the order they are
    /// tried: `ti_on_scene_prop_<trigger>` first, then the `ti_scene_prop_<trigger>`
    /// spelling (for `deformation_finished`, which breaks the `ti_on_` pattern), with
    /// the `ti_on_init_scene_prop` alias constant (header_triggers.py:41) answering to
    /// its own short name `on_init` ahead of both. Shared by listeners and waits, so
    /// the two spellings can never drift apart.
    pub(super) fn scene_prop_constants(trigger: &str) -> Vec<String> {
        let mut constants = vec![
            format!("ti_on_scene_prop_{trigger}"),
            format!("ti_scene_prop_{trigger}"),
        ];
        if trigger == "on_init" {
            constants.insert(0, "ti_on_init_scene_prop".to_owned());
        }
        constants
    }

    /// A written `scene_prop.<prop>.<trigger>` resolved as `on scene_prop.<prop>.<trigger>` resolves
    /// it (and as a `wait scene_prop.<prop>.<trigger>` must, D5k-a): the same kit constant
    /// candidates the listener tries ([`Self::scene_prop_constants`]) and the prop record's
    /// build name without its `spr_` tag.
    pub(super) fn scene_prop_wait_parts(
        &self,
        prop: &str,
        trigger: &str,
        event: &Path,
    ) -> Result<(String, String), Error> {
        let candidates = Self::scene_prop_constants(trigger);
        let Some(constant) = candidates
            .iter()
            .find(|constant| self.atlas.constant(constant).is_some())
            .cloned()
        else {
            return Err(self.error(
                event.span,
                &format!(
                    "the kit has no scene prop event `{}`",
                    candidates.join("` or `")
                ),
            ));
        };
        let Some(reference) = self.record_ref(&["scene_prop".to_owned(), prop.to_owned()]) else {
            return Err(self.error(
                event.span,
                &format!("the kit has no scene prop '{prop}' (nor does this project make one)"),
            ));
        };
        let name = reference.strip_prefix("spr_").unwrap_or(&reference).to_owned();
        Ok((name, constant))
    }

    /// ROADMAP D5k-a (scene-prop family): the one forwarding block of a
    /// `wait scene_prop.<prop>.<trigger>` (per prop and trigger): in that prop's own trigger list, on
    /// the kit's `ti_on_scene_prop_<trigger>`, it reads the trigger's first parameter
    /// (`store_trigger_param_1` -- for `hit`/`init`/`destroy` the prop instance, for `use` the agent,
    /// as in `on scene_prop.<prop>.<trigger>(p)`) and calls the synthetic event's dispatch script with
    /// it, so every hidden listener of a wait on this event runs in written order (each behind its own
    /// flow-state guard -- see `flow.rs`). Made once; a second wait reuses it.
    pub(super) fn scene_prop_wait_forward(
        &mut self,
        name: &str,
        constant: &str,
        prop: &str,
        trigger: &str,
    ) {
        let dispatch = Arg::Name(format!(
            "script_{}",
            self.event_script(&(
                "scene_prop".to_owned(),
                format!("{prop}_{trigger}"),
            ))
        ));
        if self.scene_prop_triggers.iter().any(|(entry, when, ops)| {
            entry == name
                && when == constant
                && ops.iter()
                    .any(|op| op.name == "call_script" && op.args.first() == Some(&dispatch))
        }) {
            return;
        }
        let plain = |op_name: &str, args: Vec<Arg>| Op {
            name: op_name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        };
        let value = Arg::Local(":uw_scene_prop_value".to_owned());
        self.scene_prop_triggers.push((
            name.to_owned(),
            constant.to_owned(),
            vec![
                plain("store_trigger_param_1", vec![value.clone()]),
                plain("call_script", vec![dispatch, value]),
            ],
        ));
    }

    /// `on scene_prop.<name>.<event>(p: prop_instance) (when …)? { … }`: a trigger in the scene prop record's own list
    /// (`ti_on_scene_prop_<event>`; the kit runs those nowhere else). The bound name gets the event's first value
    /// (for `hit`, `init`, `destroy` the prop instance; for `use` the agent): its kind is the one written. A scene
    /// prop trigger has no condition block, so `when` opens the body.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn scene_prop_event_item(
        &mut self,
        prop: &str,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        // `ti_scene_prop_deformation_finished` breaks the `ti_on_scene_prop_*` pattern,
        // so both spellings are candidates, the `ti_on_` one first. The alias constant
        // `ti_on_init_scene_prop` (header_triggers.py:41, same -40.0 as
        // `ti_on_scene_prop_init`) answers to its own short name `on_init`.
        let constants = Self::scene_prop_constants(trigger);
        let (name, constant, ops) = self.record_trigger_item(
            "scene_prop",
            "scene_props",
            prop,
            &constants,
            "spr_",
            event,
            bound,
            bound_kind,
            when,
            body,
        )?;
        self.scene_prop_triggers.push((name, constant, ops));
        Ok(())
    }

    /// `on item.<name>.<event>(bound)?`: a trigger in the item's own trigger list
    /// (`module_items.py` field 9; `ti_on_init_item`, `ti_on_weapon_attack`,
    /// `ti_on_shield_hit`, `ti_on_missile_hit`).
    pub(super) fn item_event_item(
        &mut self,
        item: &str,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        // `ti_on_init_item` breaks the `ti_on_<event>` pattern the other item
        // events follow, so the `_item` spelling is a second candidate.
        let constants = [format!("ti_on_{trigger}"), format!("ti_on_{trigger}_item")];
        let (name, constant, ops) = self.record_trigger_item(
            "item",
            "items",
            item,
            &constants,
            "itm_",
            event,
            bound,
            bound_kind,
            when,
            body,
        )?;
        self.item_triggers.push((name, constant, ops));
        Ok(())
    }

    /// `on map_icon.<name>.init(bound)?`: the icon's own trigger list
    /// (`ti_on_init_map_icon`, header_triggers.py:111).
    pub(super) fn map_icon_event_item(
        &mut self,
        icon: &str,
        trigger: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        let constants = [format!("ti_on_{trigger}_map_icon")];
        let (name, constant, ops) = self.record_trigger_item(
            "map_icon",
            "map_icons",
            icon,
            &constants,
            "icon_",
            event,
            bound,
            bound_kind,
            when,
            body,
        )?;
        self.map_icon_triggers.push((name, constant, ops));
        Ok(())
    }

    /// `on simple_trigger.<event> { … }`: one event simple trigger in
    /// `module_simple_triggers` — the kit's deprecated `ti_on_party_encounter`,
    /// `ti_simulate_battle` and `ti_on_switch_to_map`, whose tuple's first field
    /// is the `ti_*` constant instead of a check interval. The kit passes these
    /// events no parameter, so a bound name is refused rather than bound to
    /// whatever register happens to hold a value.
    pub(super) fn simple_trigger_event_item(
        &mut self,
        event_name: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        if let Some(bound) = bound {
            return Err(self.error(
                bound.span,
                &format!(
                    "`on simple_trigger.{event_name}` takes no bound value: the kit passes this event none"
                ),
            ));
        }
        if let Some(kind) = bound_kind {
            return Err(self.error(
                kind.span,
                &format!(
                    "`on simple_trigger.{event_name}` takes no bound value: the kit passes this event none"
                ),
            ));
        }
        let constants = [
            format!("ti_on_{event_name}"),
            format!("ti_{event_name}"),
        ];
        let constant = constants
            .iter()
            .find(|constant| {
                self.atlas.constant(constant).is_some()
                    && self
                        .data
                        .event_tables
                        .get(constant.as_str())
                        .is_none_or(|owner| owner == "simple_triggers" || owner == "any")
            })
            .cloned();
        let Some(constant) = constant else {
            return Err(self.error(
                event.span,
                &format!(
                    "the kit has no simple trigger event `{}`",
                    constants.first().map_or("", String::as_str)
                ),
            ));
        };
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        if let Some(condition) = when {
            let what = format!("on simple_trigger.{event_name}");
            result = self
                .debug_when(condition, &what, true)
                .and_then(|()| self.when_cond(condition, &what));
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let ops = self.end_block();
        result?;
        self.simple_event_triggers.push(crate::SimpleTrigger {
            interval: 0.0,
            event: Some(constant),
            body: ops,
        });
        Ok(())
    }

    /// Shared lowering of `on <kind>.<name>.<event>`: binds the first trigger
    /// parameter, runs the `when` as a leading condition and the body, and
    /// returns (record name without its tag, the kit constant, body ops) for
    /// the record's own trigger list. The constant is the first candidate the
    /// atlas defines whose `event_tables` table is this record's table.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_trigger_item(
        &mut self,
        kind_word: &str,
        table: &str,
        name: &str,
        constants: &[String],
        tag_prefix: &str,
        event: &Path,
        bound: Option<&Ident>,
        bound_kind: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(String, String, Vec<Op>), Error> {
        let constant = constants
            .iter()
            .find(|constant| {
                self.atlas.constant(constant).is_some()
                    && self
                        .data
                        .event_tables
                        .get(constant.as_str())
                        .is_none_or(|owner| owner == table || owner == "any")
            })
            .cloned();
        let Some(constant) = constant else {
            return Err(self.error(
                event.span,
                &format!(
                    "the kit has no {kind_word} event `{}`",
                    constants.first().map_or("", String::as_str)
                ),
            ));
        };
        let Some(reference) = self.record_ref(&[kind_word.to_owned(), name.to_owned()]) else {
            return Err(self.error(
                event.span,
                &format!("the kit has no {kind_word} '{name}' (nor does this project make one)"),
            ));
        };
        if let Some(kind) = bound_kind {
            if !self.is_kind(&kind.text) {
                return Err(self.error(
                    kind.span,
                    &format!("'{}' is not a kind of object", kind.text),
                ));
            }
        }
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        if let Some(bound) = bound {
            let local = format!(":{}", bound.text);
            result = self.emit(
                "store_trigger_param_1",
                vec![Arg::Local(local.clone())],
                bound.span,
            );
            self.declare_local(
                &bound.text,
                &local,
                bound_kind.map(|kind| kind.text.clone()),
            );
        }
        if let (Ok(()), Some(condition)) = (&result, when) {
            let what = format!("on {kind_word}.{name}.{}", event.parts.last().map_or("", |p| p.text.as_str()));
            result = self
                .debug_when(condition, &what, true)
                .and_then(|()| self.when_cond(condition, &what));
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let ops = self.end_block();
        result?;
        let name = reference.strip_prefix(tag_prefix).unwrap_or(&reference).to_owned();
        Ok((name, constant, ops))
    }

    /// `on menu.start_game_0.enter { … }`: the block runs whenever the kit's menu opens, after the menu's own
    /// enter operations (CORE-v0 §4 "Kit things"). The menu is the kit's: its name comes from the atlas.
    pub(super) fn menu_enter_item(
        &mut self,
        menu: &str,
        event: &Path,
        bound: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        if bound.is_some() {
            return Err(self.error(span, "`on menu.<name>.enter` takes no bound object"));
        }
        if self
            .record_ref(&["menu".to_owned(), menu.to_owned()])
            .is_none()
        {
            return Err(self.error(event.span, &format!("the kit has no menu '{menu}'")));
        }
        self.begin_block();
        let mut result = Ok(());
        if let Some(condition) = when {
            let what = format!("on menu.{menu}.enter");
            result = self
                .debug_when(condition, &what, false)
                .and_then(|()| self.when_cond(condition, &what));
        }
        if result.is_ok() {
            result = self.in_code_context(CodeContext::Menu, |ctx| ctx.block(body));
        }
        let ops = listener_ops(self.end_block(), false, menu);
        result?;
        match self.menu_appends.iter_mut().find(|(name, _)| name == menu) {
            Some((_, list)) => list.extend(ops),
            None => self.menu_appends.push((menu.to_owned(), ops)),
        }
        Ok(())
    }

    /// A thing of the kit named by its kind and its name in the kit (`party.town_6` → `p_town_6`,
    /// `menu.start_game_0` → `mnu_start_game_0`): the reference operations take.
    /// The kind is the singular of the atlas table (`parties` → `party`); names are never invented, the atlas
    /// must have the entry.
    pub(super) fn record_ref(&self, parts: &[String]) -> Option<String> {
        let [kind, name] = parts else { return None };
        for (table_name, table) in &self.atlas.tables {
            let Some(tag) = &table.ref_tag else { continue };
            if singular(table_name) != *kind {
                continue;
            }
            let reference = format!("{tag}_{name}");
            return match self.atlas.resolve_ref(&reference) {
                Some((found, _)) if found == table_name => Some(reference),
                _ => self.new_refs.get(&(kind.clone(), name.clone())).cloned(),
            };
        }
        // a new town/castle/village is a party
        self.new_refs.get(&(kind.clone(), name.clone())).cloned()
    }

    /// A `while` block: one `try_begin … try_end` inside the mission dispatcher, so a failing condition
    /// never stops another feature.
    pub(super) fn continuous_item(
        &mut self,
        cond: Option<&Expr>,
        body: &Block,
        otherwise: Option<&Block>,
        what: String,
        span: Span,
    ) -> Result<(), Error> {
        self.begin_block();
        let was = std::mem::replace(&mut self.continuous, true);
        let result = self.continuous_ops(cond, body, otherwise, &what, span);
        self.continuous = was;
        let ops = self.end_block();
        result?;
        self.frame_items.push(time::FrameItem {
            file: self.file.clone(),
            line: span.line,
            what,
            ops: ops.len(),
        });
        self.frame.extend(ops);
        Ok(())
    }

    pub(super) fn continuous_ops(
        &mut self,
        cond: Option<&Expr>,
        body: &Block,
        otherwise: Option<&Block>,
        what: &str,
        span: Span,
    ) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        if let Some(cond) = cond {
            self.when_cond(cond, what)?;
        }
        self.guarded_body(body, otherwise.is_some(), span)?;
        if let Some(otherwise) = otherwise {
            self.emit("else_try", Vec::new(), span)?;
            self.block(otherwise)?;
        }
        self.emit("try_end", Vec::new(), span)
    }

    /// The `then` part of a block that has an `else`/`otherwise`: in the engine any operation of it that fails also
    /// jumps to `else_try`, so it gets a `try_begin … try_end` of its own and only the condition decides the branch.
    pub(super) fn guarded_body(
        &mut self,
        body: &Block,
        has_else: bool,
        span: Span,
    ) -> Result<(), Error> {
        if !has_else {
            return self.block(body);
        }
        self.emit("try_begin", Vec::new(), span)?;
        self.block(body)?;
        self.emit("try_end", Vec::new(), span)
    }

    /// Lowers a block that runs later from a dispatcher: its own scope (no outer `let`), not continuous.
    pub(super) fn detached_block(
        &mut self,
        body: &Block,
        when: Option<(&Expr, &str)>,
    ) -> Result<Vec<Op>, Error> {
        self.begin_block();
        let locals = std::mem::take(&mut self.locals);
        let reach: BTreeSet<String> = locals
            .iter()
            .flat_map(|scope| scope.iter())
            .filter(|(_, local)| local.kind.as_deref() == Some(TEXT_KIND))
            .map(|(name, _)| name.clone())
            .collect();
        let reach = std::mem::replace(&mut self.texts_out_of_reach, reach);
        let was = std::mem::replace(&mut self.continuous, false);
        let depth = std::mem::replace(&mut self.stmts_depth, 0); // its own outermost block (early `return`)
        let loops = std::mem::take(&mut self.loops); // a `break` here cannot leave a loop it runs after
        let calls = self.text_clobbers;
        let result = match when {
            // `every … when c`: the block runs only while `c` holds, checked like every `when` (C2.2)
            Some((cond, what)) => (|| {
                self.emit("try_begin", Vec::new(), cond.span())?;
                self.when_cond(cond, what)?;
                self.block(body)?;
                self.emit("try_end", Vec::new(), cond.span())
            })(),
            None => self.block(body),
        };
        // the block runs later: its calls do not run between this point and the next statement
        self.text_clobbers = calls;
        self.texts_out_of_reach = reach;
        self.loops = loops;
        self.stmts_depth = depth;
        self.continuous = was;
        self.locals = locals;
        let ops = self.end_block();
        result.map(|()| ops)
    }

    pub(super) fn every_item(
        &mut self,
        period: &Expr,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        // `every frame { … }` (C2.4): a continuous block run on each mission frame by the mission dispatcher;
        // `when c { every frame { … } }` is what the old item-level `while c { … }` wrote
        let frame_const = self
            .consts
            .contains_key(&(self.feature.clone(), "frame".to_owned()));
        if !frame_const
            && matches!(period, Expr::Path(p) if p.parts.len() == 1 && p.parts[0].text == "frame")
        {
            return self.continuous_item(when, body, None, "every frame".to_owned(), span);
        }
        let (clock, ticks, text) = self.duration_ticks(period, "every")?;
        let here = self.here();
        let count = self.every_count.entry(self.feature.clone()).or_default();
        let global = format!("$uw_{here}_every{count}");
        *count += 1;
        let what = format!("every {text}");
        let body = self.detached_block(body, when.map(|when| (when, what.as_str())))?;
        self.timed.push(time::Timed {
            clock,
            kind: time::TimedKind::Every { period: ticks },
            global,
            body,
            file: self.file.clone(),
            line: span.line,
            what: format!("every {text}"),
        });
        Ok(())
    }

    /// `after 3 days (as NAME) { … }`: here the due time is written; the block runs from the dispatcher.
    pub(super) fn after_stmt(
        &mut self,
        delay: &Expr,
        name: Option<&Ident>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        if self.continuous {
            return Err(self.error(
                span,
                "`after` inside a continuous block would start again on every frame and never run; \
                 use a ready-time variable (`mission.time + 2 seconds`) or `every`",
            ));
        }
        let (clock, ticks, text) = self.duration_ticks(delay, "after")?;
        // the steps of a flow are written again for every `wait f()`: its `after` is still one timer, set again
        let place = (self.feature.clone(), span.start);
        // (an `inline fn` has a timer per call, as ever)
        let own = self.inline_stack.is_empty();
        if let Some(global) = self.after_built.get(&place).filter(|_| own).cloned() {
            return self.after_due(global, clock, ticks, span);
        }
        let (global, what) = match name {
            Some(name) => {
                let key = (self.feature.clone(), name.text.clone());
                if let Some(line) = self.after_names.get(&key) {
                    return Err(self.error(
                        name.span,
                        &format!(
                            "`after … as {}` is already used at line {line} of this feature",
                            name.text
                        ),
                    ));
                }
                self.after_names.insert(key, span.line);
                (
                    format!("$uw_{}_after_{}", self.here(), name.text),
                    format!("after {text} as {}", name.text),
                )
            }
            None => {
                let here = self.here();
                let count = self.after_count.entry(self.feature.clone()).or_default();
                let global = format!("$uw_{here}_after{count}");
                *count += 1;
                (global, format!("after {text}"))
            }
        };
        if own {
            self.after_built.insert(place, global.clone());
        }
        self.after_due(global.clone(), clock, ticks, span)?;
        let body = self.detached_block(body, None)?;
        self.legacy_after_clear(&global);
        self.timed.push(time::Timed {
            clock,
            kind: time::TimedKind::After,
            global,
            body,
            file: self.file.clone(),
            line: span.line,
            what,
        });
        Ok(())
    }

    /// D4k-c: a statement `after`'s due global (`$uw_<feature>_after_<name>` named, `$uw_<feature>_after<k>`
    /// anonymous — the names [`after_stmt`](Self::after_stmt) mints) gets an `assign …, 0` at the front of the
    /// `game_start` appends, so a due time saved by an older build cannot fire at its stale hour/millisecond
    /// after the save is loaded with this build (`0` = nothing pending, the dispatcher's own cancel).
    /// Enumeration is the [`Ctx::timed`] registry itself: the distinct `After` globals already registered are
    /// exactly the clears already spliced into `self.start`, and every other writer of `self.start` only
    /// appends, so the clears stay a prefix of it — in front of the variable initializers and of any
    /// `on game.start` listener that re-arms the same timer in the same run. Called just before the new entry
    /// is pushed, so the entry itself is not counted yet. An `every` global is never cleared here.
    fn legacy_after_clear(&mut self, global: &str) {
        let at = self
            .timed
            .iter()
            .filter(|block| matches!(block.kind, time::TimedKind::After))
            .map(|block| block.global.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        self.start.insert(
            at,
            Op {
                name: "assign".to_owned(),
                args: vec![Arg::Global(global.to_owned()), Arg::Int(0)],
                neg: false,
                this_or_next: false,
            },
        );
    }

    /// Sets the timer of an `after`.
    fn after_due(
        &mut self,
        global: String,
        clock: Clock,
        ticks: i64,
        span: Span,
    ) -> Result<(), Error> {
        let now = self.clock_now(clock, span)?;
        let due = Arg::Global(global);
        self.emit("store_add", vec![due.clone(), now, Arg::Int(ticks)], span)?;
        // 0 means "nothing pending", so a due time is never 0.
        self.emit("val_max", vec![due, Arg::Int(1)], span)
    }

    /// A duration as (clock, ticks, text): `6 hours` → (game, 6), `0.5 seconds` → (mission, 500 ms).
    /// A constant naming a duration works too.
    pub(super) fn duration_ticks(
        &mut self,
        e: &Expr,
        what: &str,
    ) -> Result<(Clock, i64, String), Error> {
        let needs = format!("`{what}` needs a duration such as `6 hours` or `0.5 seconds`");
        let (milli, unit, span) = match e {
            Expr::Duration { milli, unit, span } => (*milli, *unit, *span),
            Expr::Path(path) if path.parts.len() == 1 => {
                let key = (self.feature.clone(), path.parts[0].text.clone());
                match self.consts.get(&key) {
                    Some(Expr::Duration { milli, unit, .. }) => (*milli, *unit, path.span),
                    _ => return Err(self.error(path.span, &needs)),
                }
            }
            other => return Err(self.error(other.span(), &needs)),
        };
        let scaled = milli.saturating_mul(unit.ticks());
        let text = format!("{} {}", record_milli(milli), unit.word());
        if scaled % 1000 != 0 || scaled < 1000 {
            let message = match unit.clock() {
                Clock::Game => format!(
                    "game time moves in whole hours: `{what} {text}` is not possible (hours, days and weeks \
                     are campaign time; seconds and minutes are mission time)"
                ),
                Clock::Mission => format!("`{what} {text}` is shorter than a millisecond"),
            };
            return Err(self.error(span, &message));
        }
        Ok((unit.clock(), scaled / 1000, text))
    }

    /// The clock's current value: game hours (`store_current_hours`) or mission milliseconds (`$uw_clock_ms`).
    pub(super) fn clock_now(&mut self, clock: Clock, span: Span) -> Result<Arg, Error> {
        match clock {
            Clock::Mission => {
                self.mission_clock = true;
                Ok(Arg::Global(time::CLOCK_MS.to_owned()))
            }
            Clock::Game => {
                let now = self.temp();
                self.emit("store_current_hours", vec![now.clone()], span)?;
                // a new game starts at 6 in the morning, but the counter was read as 0 there and fitted the time of
                // day again later (game test 2026-12-07: `wait 1 day` ended after 18 hours). It is never below the
                // time of day otherwise.
                let of_day = self.temp();
                self.emit("store_time_of_day", vec![of_day.clone()], span)?;
                self.emit("val_max", vec![now.clone(), of_day], span)?;
                Ok(now)
            }
        }
    }

    /// `15 per second` inside a continuous block: the amount for this frame, in thousandths.
    pub(super) fn rate_amount(
        &mut self,
        milli: i64,
        unit: RateUnit,
        span: Span,
    ) -> Result<Arg, Error> {
        if !self.continuous {
            return Err(self.error(
                span,
                "a rate (`15 per second`) only makes sense in a continuous block (`while …`), where time \
                 passes between runs; in `every`/`after` write the amount for one run",
            ));
        }
        let per = match unit {
            RateUnit::Second => 1_000,
            RateUnit::Minute => 60_000,
            RateUnit::Hour => 3_600_000,
        };
        let amount = self.temp();
        self.emit(
            "store_mul",
            vec![
                amount.clone(),
                Arg::Int(milli),
                Arg::Local(time::FRAME_MS.to_owned()),
            ],
            span,
        )?;
        self.emit("val_div", vec![amount.clone(), Arg::Int(per)], span)?;
        Ok(amount)
    }

    /// `on key.pressed(q) { … }` / `on key.released(q) { … }`: runs in the mission dispatcher on the frame
    /// the key goes down (the engine's own edge: `key_clicked`) or comes up (the dispatcher keeps the key's
    /// state of the previous frame in a global). A name the kit has as `key_<name>` is a keyboard key;
    /// otherwise `gk_<name>` is a game control the player can rebind (`kick`, `jump`, …).
    pub(super) fn key_item(
        &mut self,
        pressed: bool,
        event: &Path,
        key: Option<&Ident>,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let edge = if pressed { "pressed" } else { "released" };
        let Some(key) = key else {
            return Err(self.error(
                event.span,
                &format!("`on key.{edge}` needs the key: `on key.{edge}(q)`"),
            ));
        };
        let (family, name) = self.resolve_key(key)?;
        let what = format!("on key.{edge}({})", key.text);
        self.begin_block();
        let was = std::mem::replace(&mut self.continuous, false);
        let locals = std::mem::take(&mut self.locals);
        let result = (|| -> Result<(), Error> {
            if pressed {
                self.emit("try_begin", Vec::new(), span)?;
                self.key_cond(family, "pressed", &name, span)?;
            } else {
                let here = self.here();
                let count = self.key_count.entry(self.feature.clone()).or_default();
                let previous = Arg::Global(format!("$uw_{here}_key{count}"));
                *count += 1;
                let down = self.temp();
                self.emit("assign", vec![down.clone(), Arg::Int(0)], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.key_cond(family, "held", &name, span)?;
                self.emit("assign", vec![down.clone(), Arg::Int(1)], span)?;
                self.emit("try_end", Vec::new(), span)?;
                // Remember this frame's state before the body, so a failing body cannot skip it.
                let was_down = self.temp();
                self.emit("assign", vec![was_down.clone(), previous.clone()], span)?;
                self.emit("assign", vec![previous, down.clone()], span)?;
                self.emit("try_begin", Vec::new(), span)?;
                self.emit("eq", vec![was_down, Arg::Int(1)], span)?;
                self.emit("eq", vec![down, Arg::Int(0)], span)?;
            }
            if let Some(condition) = when {
                let what = format!("on key.{edge}");
                self.debug_when(condition, &what, false)?;
                self.when_cond(condition, &what)?;
            }
            self.block(body)?;
            self.emit("try_end", Vec::new(), span)
        })();
        self.locals = locals;
        self.continuous = was;
        let ops = self.end_block();
        result?;
        self.frame_items.push(time::FrameItem {
            file: self.file.clone(),
            line: span.line,
            what,
            ops: ops.len(),
        });
        self.frame.extend(ops);
        Ok(())
    }

    /// A key name → (`key` or `control`, the name as the kit spells it). Spellings from the `key.held`
    /// property's aliases (`alt` → `left_alt`) are accepted.
    pub(super) fn resolve_key(&self, key: &Ident) -> Result<(&'static str, String), Error> {
        let mut name = key.text.clone();
        if let Some(prop) = self
            .data
            .properties
            .iter()
            .find(|p| p.path.starts_with("key.held("))
        {
            if let Some(alias) = prop.aliases.get(&name) {
                name = alias.clone();
            }
        }
        if self.atlas.constant(&format!("key_{name}")).is_some() {
            return Ok(("key", name));
        }
        if self.atlas.constant(&format!("gk_{name}")).is_some() {
            return Ok(("control", name));
        }
        Err(self.error(
            key.span,
            &format!(
                "unknown key `{}`: the kit has neither `key_{name}` nor `gk_{name}`",
                key.text
            ),
        ))
    }

    /// The condition of the `<family>.<edge>({…})` property (kit-meta/core/properties.toml) for one key.
    pub(super) fn key_cond(
        &mut self,
        family: &str,
        edge: &str,
        name: &str,
        span: Span,
    ) -> Result<(), Error> {
        let prefix = format!("{family}.{edge}(");
        let Some(prop) = self
            .data
            .properties
            .iter()
            .find(|p| p.path.starts_with(&prefix))
            .cloned()
        else {
            return Err(self.error(span, &format!("properties.toml has no `{prefix}…)` entry")));
        };
        let placeholder = placeholders(&prop.path)
            .into_iter()
            .next()
            .unwrap_or_default();
        let subst = Subst {
            object: None,
            value: None,
            args: vec![(placeholder, SubArg::Name(name.to_owned()))],
        };
        self.emit_steps(&prop.cond, &subst, span)
    }

    /// The key constant (`key_q`, `gk_kick`) as the value a `wait key.*` dispatch carries: its raw
    /// kit number when the atlas holds one (the usual case), else the constant's name for the engine
    /// to resolve. Raw on purpose, like a mission trigger's first parameter: an id, not a UW
    /// thousandths number.
    pub(super) fn key_constant_arg(&self, constant: &str) -> Arg {
        match self.atlas.constant(constant).and_then(|found| found.value.as_i64()) {
            Some(value) => Arg::Int(value),
            None => Arg::Name(constant.to_owned()),
        }
    }

    /// ROADMAP D5k-a (key family): the one polling block of a waited key, in the mission dispatcher
    /// next to the `on key.*` blocks (`key_item` above; a wait-only program has no `key_item` call to
    /// hang it on, so the planner makes it, as the mission/game/scene-prop forwards are made). Every
    /// frame it reads whether the key is down -- the family's `held` property test from
    /// `properties.toml`, through `key_cond` exactly as `key_item`'s released edge does -- keeps
    /// that state in the key's one prev-state global (`$uw_key__uw_keyprev_<family>_<name>`,
    /// updated before any dispatch so a dispatched listener cannot skip it), and on the rising edge
    /// calls the `key.pressed` synthetic dispatch, on the falling edge the `key.released` one, each
    /// with the key constant's number -- so a flow's bound name (the optional second name of
    /// `wait key.pressed(q, k)`) gets that number, the `when` is tested in the hidden listener at
    /// the dispatch, and an edge that arrives while no flow waits at that state is dropped by the
    /// listener's guard (the prev state still moves on, so holding the key is one edge, never a
    /// level). Made once per key: both edges share the prev global and this block (the planner
    /// declares both synthetic events), and a later wait for either edge of the same key finds the
    /// global already polled in `self.frame` and reuses the block.
    pub(super) fn key_wait_forward(
        &mut self,
        family: &str,
        name: &str,
        value: &Arg,
        span: Span,
    ) -> Result<(), Error> {
        let var = format!("_uw_keyprev_{family}_{name}");
        let previous = Arg::Global(self.global_for("key", &var));
        if self.frame.iter().any(|op| op.args.contains(&previous)) {
            return Ok(());
        }
        // The held test, made in a block of its own (as a probe in a waited loop is) so its
        // operations land in the dispatcher block below, not in the script the planner is
        // building around this call.
        self.begin_block();
        let held = self.key_cond(family, "held", name, span);
        let held_ops = self.end_block();
        held?;
        let plain = |op_name: &str, args: Vec<Arg>| Op {
            name: op_name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        };
        let down = Arg::Local(":uw_key_down".to_owned());
        let was = Arg::Local(":uw_key_was".to_owned());
        let dispatch = |edge: &str| {
            Arg::Name(format!(
                "script_{}",
                self.event_script(&("key".to_owned(), edge.to_owned()))
            ))
        };
        let mut ops = vec![
            plain("assign", vec![down.clone(), Arg::Int(0)]),
            plain("try_begin", Vec::new()),
        ];
        ops.extend(held_ops);
        ops.extend([
            plain("assign", vec![down.clone(), Arg::Int(1)]),
            plain("try_end", Vec::new()),
            plain("assign", vec![was.clone(), previous.clone()]),
            plain("assign", vec![previous, down.clone()]),
        ]);
        for (edge, was_down, is_down) in [("pressed", 0, 1), ("released", 1, 0)] {
            ops.extend([
                plain("try_begin", Vec::new()),
                plain("eq", vec![was.clone(), Arg::Int(was_down)]),
                plain("eq", vec![down.clone(), Arg::Int(is_down)]),
                plain("call_script", vec![dispatch(edge), value.clone()]),
                plain("try_end", Vec::new()),
            ]);
        }
        self.frame_items.push(time::FrameItem {
            file: self.file.clone(),
            line: span.line,
            what: format!("wait key edge poll ({name})"),
            ops: ops.len(),
        });
        self.frame.extend(ops);
        Ok(())
    }
}

/// Whether a `when` condition may change `reg0` (a `-> bool` fn answers in it), so the build keeps the caller's.
fn uses_reg0(cond: &[Op]) -> bool {
    cond.iter()
        .any(|op| op.name == "call_script" || op.args.first() == Some(&Arg::Reg(0)))
}

/// One listener appended to Native code (a hook body, a menu's enter block): its own `try_begin … try_end`, so a
/// failing condition stops only this listener, never the Native code before it nor a listener after it. When the
/// engine reads `reg0` back from the script, the listener keeps it (`:_uw_keep_reg0_<script>`).
fn listener_ops(inner: Vec<Op>, keep_reg0: bool, owner: &str) -> Vec<Op> {
    if inner.is_empty() {
        return inner;
    }
    let plain = |name: &str, args: Vec<Arg>| Op {
        name: name.to_owned(),
        args,
        neg: false,
        this_or_next: false,
    };
    let keep = format!(":_uw_keep_reg0_{owner}");
    let mut ops = Vec::with_capacity(inner.len() + 4);
    if keep_reg0 {
        ops.push(plain("assign", vec![Arg::Local(keep.clone()), Arg::Reg(0)]));
    }
    ops.push(plain("try_begin", vec![]));
    ops.extend(inner);
    ops.push(plain("try_end", vec![]));
    if keep_reg0 {
        ops.push(plain("assign", vec![Arg::Reg(0), Arg::Local(keep)]));
    }
    ops
}

impl Ctx<'_> {
    /// `override script.<name> …` (DIL_V1 §14, ROADMAP E, M3 K1–K6): a Native script changed by its name.
    /// - `{ … }` without `native()`: the body is replaced (one owner per script).
    /// - `{ a; native(); b }`: `a` runs before Native's own body and `b` after it, each in its own
    ///   `try_begin … try_end` so a failing condition never skips Native; several such wraps chain in import order.
    /// - `when false`: the body is emptied.
    /// - `(p) -> number { … return v }` on an engine hook: the body is the plain function the parser made of it,
    ///   and the hook becomes "read the parameters, give back what the function returns" through the hook's
    ///   channel (`kit-meta/hooks.toml`; `trigger_result` only so far).
    /// The script's parameters are the bound names, read with `store_script_param`.
    /// - `when c { … }` (with or without `-> kind`): when `c` holds the new body runs, else Native's own body
    ///   (`try_begin, c, try_begin, <new>, try_end, else_try, <Native>, try_end`).
    pub(super) fn override_item(
        &mut self,
        target: &Path,
        what: &ScriptOverride<'_>,
        span: Span,
    ) -> Result<(), Error> {
        let ScriptOverride {
            params,
            param_kinds,
            answer,
            when,
            disable,
            body,
        } = *what;
        let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
        let ["script", name] = parts.as_slice() else {
            return Err(self.error(
                target.span,
                &format!(
                    "`override {}`: only `override script.<name>` is built so far; menus, dialog lines and records come next (ROADMAP E11)",
                    parts.join(".")
                ),
            ));
        };
        let written = (*name).to_owned();
        // A hook's name is its canonical one: `script.Game_Get_Troop_Wage` is `game_get_troop_wage`, so its
        // parameters, its channels and the script the build makes all take the canonical name.
        let hook = super::kit::engine_hook(&written);
        let script = hook.map_or(written, |h| h.script.clone());
        let engine_only = hook.is_some_and(|h| {
            h.source == super::kit::HookSource::EngineOnly && !self.atlas.is_hook(&script)
        });
        let script = if engine_only {
            script
        } else {
            self.resolve_table_entry("scripts", "script", &script, target.span)?
                .0
        };
        let cond_native = body.and_then(|b| split_conditional_native(b));
        let wraps = body.is_some_and(|b| b.iter().any(is_native_call));
        if let (Some(_), Some(_)) = (when, &cond_native) {
            return Err(self.error(
                span,
                "`when c { … }` already keeps Native's body for when `c` fails: do not also write `if … else { native() }`",
            ));
        }
        let effective_when = when
            .cloned()
            .or_else(|| cond_native.as_ref().map(|(c, _)| c.clone()));
        let effective_body: Option<&[Stmt]> = cond_native
            .as_ref()
            .map(|(_, b)| *b)
            .or_else(|| body.map(Vec::as_slice));
        // Wrap/copy distinction (ROADMAP E6, DIL_V1 §12.2): `native()` alone on its own line wraps (Native's body
        // stays in place); `native(…)` used as a value is the copy form (Native's body copied under a name),
        // which is not built yet — it is named and refused here, never lowered into a wrong shape.
        let copy_span = if let Some((cond, new_body)) = &cond_native {
            expr_native_copy_span(cond).or_else(|| block_native_copy_span(new_body, false))
        } else if answer.is_some() {
            body.and_then(|b| block_native_copy_span(b, false))
        } else {
            body.and_then(|b| block_native_copy_span(b, true))
        };
        if let Some(at) = copy_span {
            return Err(self.error(
                at,
                &format!("`native(…)` used as a value is the copy form, which is not built yet (ROADMAP E6): Native's body is not copied into the override. Write the wrap form instead — `native()` alone on its own line (`override script.{script} {{ …; native(); … }}`) — or a body that answers itself (`override script.{script} -> number {{ return … }}`)"),
            ));
        }
        if let Some(cond) = effective_when.as_ref() {
            if effective_body.is_none() && answer.is_none() {
                return Err(self.error(
                    cond.span(),
                    &format!("`override script.{script} when c` needs the body that runs when `c` holds: `override script.{script} when c {{ … }}`"),
                ));
            }
            if wraps {
                return Err(self.error(
                    cond.span(),
                    "`when c { … }` already keeps Native's body for when `c` fails: it takes no `native()` (write the wrap as its own override)",
                ));
            }
            if engine_only {
                return Err(self.error(
                    cond.span(),
                    &format!("'{script}' has no Native body to fall back to: write the condition inside the body (`if c {{ … }}`)"),
                ));
            }
            if script.starts_with("cf_") {
                return Err(self.error(
                    cond.span(),
                    &format!("'{script}' is a condition script (its failing is its answer): write the condition inside the body"),
                ));
            }
        }
        if !wraps {
            if let Some((file, line)) = self.override_owners.get(&script) {
                return Err(self.error(
                    span,
                    &format!("script '{script}' is already overridden in {file} (line {line}): one override owns a script; a `native()` wrap can be added to it"),
                ));
            }
            self.override_owners
                .insert(script.clone(), (self.feature.clone(), span.line));
        }
        if disable {
            if engine_only {
                // no Native body to empty: the build makes an empty script of that name
                self.put_engine_script(script, Vec::new());
            } else {
                self.native_replaced.push((script, Vec::new()));
            }
            return Ok(());
        }
        if let Some(answer) = answer {
            if !engine_only && !self.atlas.is_hook(&script) {
                return Err(self.error(
                    span,
                    &format!("`-> kind` answers an engine hook; '{script}' is a plain script: write `override script.{script} {{ … }}` (its callers read what it leaves themselves)"),
                ));
            }
            let channels = super::kit::engine_hook(&script)
                .map(|h| h.channels.clone())
                .unwrap_or_default();
            let has = |c: &str| channels.iter().any(|x| x == c);
            let shown = if channels.is_empty() {
                "nothing the kit shows".to_owned()
            } else {
                channels.join(" + ")
            };
            let call = crate::ast::Call {
                callee: Path {
                    parts: vec![answer.clone()],
                    span: answer.span,
                },
                args: params
                    .iter()
                    .map(|p| {
                        Expr::Path(Path {
                            parts: vec![p.clone()],
                            span: p.span,
                        })
                    })
                    .collect(),
                names: vec![None; params.len()],
                span,
            };
            if let Some(tuple_kinds) = self
                .fn_tuples
                .get(&(self.feature.clone(), answer.text.clone()))
                .cloned()
            {
                // Multi-channel engine hooks (DIL_V1 K5: mixed channels = tuple):
                // - ["trigger_result", "result_string"] (game_get_item_extra_text): (text, color|number) -> set_result_string + raw RGB set_trigger_result
                // - ["trigger_result", "s0"] (note hooks): (text, bool|number) -> s0 + whole-number set_trigger_result (0/1)
                // - ["trigger_result", "reg0"] (game_get_multiplayer_server_option_for_mission_template):
                //   (available, value) -> whole reg0 value + whole-number set_trigger_result
                // - ["reg0", "reg1"] (game_get_multiplayer_game_type_enum): (number, number) -> whole reg0 + reg1
                let op = |name: &str, args: Vec<Arg>| Op {
                    name: name.into(),
                    args,
                    neg: false,
                    this_or_next: false,
                };
                let pool0 = Arg::Reg(self.data.registers.numeric.uw_pool[0] as u8);
                let pool1 = Arg::Reg(self.data.registers.numeric.uw_pool[1] as u8);
                let text_reg = Arg::Name(self.text_param_reg(0));
                let is_text = |k: &Option<String>| k.as_deref() == Some(TEXT_KIND);
                let channels_slice: Vec<&str> = channels.iter().map(String::as_str).collect();
                match channels_slice.as_slice() {
                    ["trigger_result", "result_string"] => {
                        if tuple_kinds.len() != 2
                            || !is_text(&tuple_kinds[0])
                            || is_text(&tuple_kinds[1])
                        {
                            return Err(self.error(
                                span,
                                &format!("'{script}' answers through {shown}: write `-> (text, color)` (or `-> text` for default color)"),
                            ));
                        }
                        let mut ops =
                            self.override_part(params, param_kinds, &[Stmt::Call(call)])?;
                        ops.push(op("set_result_string", vec![text_reg]));
                        // Color values (#RRGGBB and 0) are already raw RGB, never scaled by 1000.
                        ops.push(op("set_trigger_result", vec![pool1]));
                        return self.place_override(
                            script,
                            ops,
                            engine_only,
                            params,
                            param_kinds,
                            effective_when.as_ref(),
                            span,
                        );
                    }
                    ["trigger_result", "s0"] => {
                        if tuple_kinds.len() != 2
                            || !is_text(&tuple_kinds[0])
                            || is_text(&tuple_kinds[1])
                        {
                            return Err(self.error(
                                span,
                                &format!("'{script}' answers through {shown}: write `-> (text, bool)` (or `-> text`)"),
                            ));
                        }
                        let mut ops =
                            self.override_part(params, param_kinds, &[Stmt::Call(call)])?;
                        ops.push(op(
                            "str_store_string_reg",
                            vec![Arg::Name("s0".into()), text_reg],
                        ));
                        let whole = Arg::Local(":_uw_hook_tr".into());
                        ops.push(op("store_div", vec![whole.clone(), pool1, Arg::Int(1000)]));
                        ops.push(op("set_trigger_result", vec![whole]));
                        return self.place_override(
                            script,
                            ops,
                            engine_only,
                            params,
                            param_kinds,
                            effective_when.as_ref(),
                            span,
                        );
                    }
                    ["trigger_result", "reg0"] => {
                        if tuple_kinds.len() != 2 || tuple_kinds.iter().any(Option::is_some) {
                            return Err(self.error(
                                span,
                                &format!(
                                    "'{script}' answers through {shown}: write `-> (number, number)`"
                                ),
                            ));
                        }
                        let mut ops =
                            self.override_part(params, param_kinds, &[Stmt::Call(call)])?;
                        // the option value first: the engine reads it from reg0 whole
                        ops.push(op("store_div", vec![Arg::Reg(0), pool1, Arg::Int(1000)]));
                        let whole = Arg::Local(":_uw_hook_tr".into());
                        ops.push(op("store_div", vec![whole.clone(), pool0, Arg::Int(1000)]));
                        ops.push(op("set_trigger_result", vec![whole]));
                        return self.place_override(
                            script,
                            ops,
                            engine_only,
                            params,
                            param_kinds,
                            effective_when.as_ref(),
                            span,
                        );
                    }
                    ["reg0", "reg1"] => {
                        if tuple_kinds.len() != 2 || tuple_kinds.iter().any(Option::is_some) {
                            return Err(self.error(
                                span,
                                &format!("'{script}' answers through {shown}: write `-> (number, number)`"),
                            ));
                        }
                        let mut ops =
                            self.override_part(params, param_kinds, &[Stmt::Call(call)])?;
                        ops.push(op("store_div", vec![Arg::Reg(0), pool0, Arg::Int(1000)]));
                        ops.push(op("store_div", vec![Arg::Reg(1), pool1, Arg::Int(1000)]));
                        return self.place_override(
                            script,
                            ops,
                            engine_only,
                            params,
                            param_kinds,
                            effective_when.as_ref(),
                            span,
                        );
                    }
                    _ => {
                        return Err(self.error(
                            span,
                            &format!("'{script}' answers through {shown}: it does not take a tuple return"),
                        ));
                    }
                }
            }
            if let Some(reg) = self.text_fn_reg(std::slice::from_ref(&answer.text)) {
                // `-> text`: the hook's text channel (hooks.toml, from the kit's `OUTPUT:` comment)
                if !has("s0") && !has("result_string") {
                    return Err(self.error(
                        span,
                        &format!(
                            "'{script}' answers through {shown}, not a text: write `-> number`"
                        ),
                    ));
                }
                let mut ops = self.override_part(params, param_kinds, &[Stmt::Call(call)])?;
                let op = |name: &str, args: Vec<Arg>| Op {
                    name: name.into(),
                    args,
                    neg: false,
                    this_or_next: false,
                };
                if has("s0") {
                    // (str_store_string_reg, <string_register>, <string_no>)
                    ops.push(op(
                        "str_store_string_reg",
                        vec![Arg::Name("s0".into()), Arg::Name(reg.clone())],
                    ));
                    if has("trigger_result") {
                        // the note hooks: Native sets 1 where it gives a note, 0 for none (module_scripts.py:4527, 4613)
                        ops.push(op("set_trigger_result", vec![Arg::Int(1)]));
                    }
                }
                if has("result_string") {
                    // (set_result_string, <string_register>)
                    ops.push(op("set_result_string", vec![Arg::Name(reg)]));
                    if has("trigger_result") {
                        // game_get_item_extra_text: "trigger_result = text color (0 for default)"
                        ops.push(op("set_trigger_result", vec![Arg::Int(0)]));
                    }
                }
                return self.place_override(
                    script,
                    ops,
                    engine_only,
                    params,
                    param_kinds,
                    when,
                    span,
                );
            }
            if channels != ["trigger_result"] && channels != ["reg0"] {
                let hint = if has("s0") || has("result_string") {
                    "its answer is a text: write `-> text`"
                } else if has("reg0") && channels.len() > 1 {
                    "it expects more than one output register: write `-> (number, number)` or a plain body `{ … }`"
                } else {
                    "it takes no `-> kind`"
                };
                return Err(
                    self.error(span, &format!("'{script}' answers through {shown}: {hint}"))
                );
            }
            let call = Expr::Call(call);
            let set = Stmt::Assign {
                place: Path {
                    parts: vec![
                        Ident {
                            text: "game".into(),
                            span: target.span,
                        },
                        Ident {
                            text: "trigger_result".into(),
                            span: target.span,
                        },
                    ],
                    span: target.span,
                },
                op: AssignOp::Set,
                value: call,
                span,
            };
            let mut ops = self.override_part(params, param_kinds, std::slice::from_ref(&set))?;
            // Native's own scripts call a hook and read its answer from reg0 (`game_get_total_wage` calls
            // `game_get_troop_wage` and sums reg0; hooks.toml `reg0_writes`): the answer goes there too, as the
            // same whole number the engine gets (game test 2026-12-06: the total was the answer × 1000).
            if let Some(at) = ops.iter().rposition(|op| op.name == "set_trigger_result") {
                let value = ops[at].args.first().cloned().unwrap_or(Arg::Int(0));
                if channels == ["reg0"] {
                    // a reg0-only hook (`OUTPUT: reg0 = …`): the whole number goes to reg0 alone
                    ops[at] =
                        self.checked_op("assign", vec![Arg::Reg(0), value], false, false, span)?;
                } else {
                    ops.push(self.checked_op(
                        "assign",
                        vec![Arg::Reg(0), value],
                        false,
                        false,
                        span,
                    )?);
                }
            }
            return self.place_override(script, ops, engine_only, params, param_kinds, when, span);
        }
        let body = effective_body.map(<[Stmt]>::to_vec).unwrap_or_default();
        if !wraps {
            if body.is_empty() && effective_when.is_none() {
                self.item_warnings.push(Error { code: "",
                    file: self.feature.clone(),
                    line: span.line,
                    message: format!(
                        "`override script.{script} {{ }}` has an empty body; write `override script.{script} when false` to turn it off explicitly"
                    ),
                    span: Some((span.start, span.end)),
                });
            }
            let ops = self.override_part(params, param_kinds, &body)?;
            return self.place_override(
                script,
                ops,
                engine_only,
                params,
                param_kinds,
                effective_when.as_ref(),
                span,
            );
        }
        let at = body.iter().position(is_native_call).unwrap_or(0);
        if body.iter().filter(|s| is_native_call(s)).count() > 1 {
            return Err(self.error(
                span,
                "`native()` may come once in an override: Native's body runs once",
            ));
        }
        if engine_only {
            return Err(self.error(span, &format!("'{script}' has no Native body to keep: write `on game.{}` or a body without `native()`", script.trim_start_matches("game_"))));
        }
        let channels: Vec<String> = super::kit::engine_hook(&script)
            .map(|h| h.channels.clone())
            .unwrap_or_default();
        // K5 channel descent (ROADMAP E6): Native's answer must reach the engine through the hook's channel
        // (`kit-meta/hooks.toml`). A call in the after part answers in `reg0`, so `reg0` is kept across it also
        // on a `trigger_result` hook (Native scripts read a hook's answer from `reg0` — see the `-> number` form
        // above), and `reg1` on a register hook. A trailing `return v` after `native()` answers the hook itself:
        // it descends to the channel instead (see `wrap_hook_descent`) and nothing is kept.
        let descent = self.wrap_hook_descent(&script, &channels, &body[..at], &body[at + 1..])?;
        let keep_reg0 = descent.is_none()
            && !block_sets_trigger_result(&body[at + 1..])
            && channels.iter().any(|c| c == "reg0" || c == "trigger_result");
        let keep_reg1 = descent.is_none() && channels.iter().any(|c| c == "reg1");
        // one scope for both halves: a name made before `native()` is read after it (`let saved = …; native();
        // player.gold = saved`); each half is still its own block below
        self.locals.push(BTreeMap::new());
        let before = self.override_block(params, param_kinds, &body[..at]);
        let after = before.as_ref().ok().map(|_| {
            let mut stmts: Vec<Stmt> = body[at + 1..].to_vec();
            if let Some((kind, value, ret_span)) = &descent {
                stmts.pop();
                match kind {
                    HookDescent::Trigger | HookDescent::Reg0 => {
                        self.declare_local("_uw_hook_ret", ":_uw_hook_ret", None);
                        self.declare_local("_uw_hook_whole", ":_uw_hook_whole", None);
                    }
                    HookDescent::S0 | HookDescent::ResultString => {
                        let reg = self.text_param_reg(0);
                        self.declare_local("_uw_hook_ret", &reg, Some(TEXT_KIND.to_owned()));
                    }
                }
                stmts.push(Stmt::Assign {
                    place: Path {
                        parts: vec![Ident { text: "_uw_hook_ret".to_owned(), span: *ret_span }],
                        span: *ret_span,
                    },
                    op: AssignOp::Set,
                    value: value.clone(),
                    span: *ret_span,
                });
            }
            self.override_block(params, param_kinds, &stmts)
        });
        self.locals.pop();
        let before = before?;
        let mut after = after.unwrap_or_else(|| Ok(Vec::new()))?;
        if let Some((kind, _, _)) = &descent {
            let plain = |name: &str, args: Vec<Arg>| Op {
                name: name.to_owned(),
                args,
                neg: false,
                this_or_next: false,
            };
            let ret = Arg::Local(":_uw_hook_ret".into());
            let whole = Arg::Local(":_uw_hook_whole".into());
            match kind {
                HookDescent::Trigger => {
                    after.push(plain("store_div", vec![whole.clone(), ret, Arg::Int(1000)]));
                    after.push(plain("set_trigger_result", vec![whole.clone()]));
                    after.push(plain("assign", vec![Arg::Reg(0), whole]));
                }
                HookDescent::Reg0 => {
                    after.push(plain("store_div", vec![Arg::Reg(0), ret, Arg::Int(1000)]))
                }
                HookDescent::S0 => {
                    let reg = Arg::Name(self.text_param_reg(0));
                    after.push(plain("str_store_string_reg", vec![Arg::Name("s0".into()), reg]));
                }
                HookDescent::ResultString => {
                    let reg = Arg::Name(self.text_param_reg(0));
                    after.push(plain("set_result_string", vec![reg]));
                }
            }
        }
        let before = listener_ops(before, false, &script);
        let mut after = listener_ops(after, keep_reg0, &script);
        if keep_reg1 {
            after = keep_reg_around(after, 1, &script);
        }
        if !before.is_empty() {
            match self.native_prepends.iter_mut().find(|(n, _)| *n == script) {
                // a later wrap runs outside an earlier one: its `before` comes first
                Some((_, existing)) => {
                    let rest = std::mem::take(existing);
                    *existing = before;
                    existing.extend(rest);
                }
                None => self.native_prepends.push((script.clone(), before)),
            }
        }
        if !after.is_empty() {
            match self.hook_appends.iter_mut().find(|(n, _)| *n == script) {
                Some((_, existing)) => existing.extend(after),
                None => self.hook_appends.push((script, after)),
            }
        }
        Ok(())
    }

    /// K5 descent of a wrap's own `return` (ROADMAP E6): on a hook with a channel, a `return <value>` in the
    /// after part descends to that channel only as the after part's last line (a `return` before `native()`, or
    /// one nested in a branch, would be lost when Native's body answers after it — those are refused by name).
    /// A multi-channel hook takes no single `return`. No `return` at all: `Ok(None)`, Native's channel stands.
    fn wrap_hook_descent(
        &self,
        script: &str,
        channels: &[String],
        before: &[Stmt],
        after: &[Stmt],
    ) -> Result<Option<(HookDescent, Expr, Span)>, Error> {
        if channels.is_empty() {
            return Ok(None);
        }
        let shown = channels.join(" + ");
        if let Some(span) = block_value_return_span(before) {
            return Err(self.error(span, &format!("`return …` before `native()` in a wrap of '{script}' never reaches the engine: Native's body runs after it and answers through {shown}; put the `return` after `native()` as its last line, or write the answer form `override script.{script} -> … {{ return … }}`")));
        }
        let trailing = match after.last() {
            Some(Stmt::Return { value: Some(value), span }) => Some((value.clone(), *span)),
            _ => None,
        };
        let prefix: &[Stmt] = if trailing.is_some() { &after[..after.len() - 1] } else { after };
        if let Some(span) = block_value_return_span(prefix) {
            return Err(self.error(span, &format!("a `return` inside a wrap of '{script}' after `native()` descends only as its last line (`{{ …; native(); …; return v }}`): write the answer here, or the answer form `override script.{script} -> … {{ return … }}`")));
        }
        let Some((value, span)) = trailing else {
            return Ok(None);
        };
        let refs: Vec<&str> = channels.iter().map(String::as_str).collect();
        let number_word = format!("'{script}' answers through {shown}, a number: write a number after `native()` (`return 5`), or the answer form `override script.{script} -> number {{ return … }}`");
        let text_word = format!("'{script}' answers through {shown}, a text: write a text after `native()` (`return \"…\"`), or the answer form `override script.{script} -> text {{ return … }}`");
        let kind = match refs.as_slice() {
            ["trigger_result"] => {
                if matches!(value, Expr::Text { .. } | Expr::Tuple { .. }) {
                    return Err(self.error(span, &number_word));
                }
                HookDescent::Trigger
            }
            ["reg0"] => {
                if matches!(value, Expr::Text { .. } | Expr::Tuple { .. }) {
                    return Err(self.error(span, &number_word));
                }
                HookDescent::Reg0
            }
            ["s0"] => {
                if matches!(
                    value,
                    Expr::Number { .. }
                        | Expr::Bool { .. }
                        | Expr::Color { .. }
                        | Expr::Percent { .. }
                        | Expr::Rate { .. }
                        | Expr::Duration { .. }
                        | Expr::Tuple { .. }
                ) {
                    return Err(self.error(span, &text_word));
                }
                HookDescent::S0
            }
            ["result_string"] => {
                if matches!(
                    value,
                    Expr::Number { .. }
                        | Expr::Bool { .. }
                        | Expr::Color { .. }
                        | Expr::Percent { .. }
                        | Expr::Rate { .. }
                        | Expr::Duration { .. }
                        | Expr::Tuple { .. }
                ) {
                    return Err(self.error(span, &text_word));
                }
                HookDescent::ResultString
            }
            _ => {
                return Err(self.error(span, &format!("'{script}' answers through {shown}: a single `return` cannot fill every channel; write the answer form `override script.{script} -> … {{ return … }}`")));
            }
        };
        Ok(Some((kind, value, span)))
    }

    /// The kinds of an override's parameters: the written one, else the kit's comment of the hook
    /// (`param1: troop_id` → `troop`), else the parameter's own name when it is a kind (`(troop, party)`). An
    /// object read as a plain number would be divided like a UW number (game test 2026-12-06: every troop
    /// became troop 0, the player).
    pub(super) fn hook_param_kinds(
        &self,
        script: &str,
        params: &[Ident],
        written: &[Option<Ident>],
    ) -> Vec<Option<Ident>> {
        let hook = super::kit::engine_hook(script);
        params
            .iter()
            .enumerate()
            .map(|(index, param)| {
                if let Some(Some(kind)) = written.get(index) {
                    return Some(kind.clone());
                }
                let from_kit = hook
                    .and_then(|h| h.param_kind(index + 1))
                    .filter(|k| self.is_kind(k));
                let guessed =
                    from_kit.or_else(|| self.is_kind(&param.text).then(|| param.text.clone()));
                guessed.map(|text| Ident {
                    text,
                    span: param.span,
                })
            })
            .collect()
    }

    /// Where a script override's new body goes: in place of Native's body, or (`when c`) as a first-class
    /// conditional edit ([`crate::EditChange::Conditional`]) that the build applies around Native's body before
    /// any `native()` wraps, variable initializers (`game_start`), or `on game.<hook>` listeners.
    #[allow(clippy::too_many_arguments)]
    fn place_override(
        &mut self,
        script: String,
        ops: Vec<Op>,
        engine_only: bool,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        when: Option<&Expr>,
        span: Span,
    ) -> Result<(), Error> {
        let Some(cond) = when else {
            if engine_only {
                self.put_engine_script(script, ops);
            } else {
                self.native_replaced.push((script, ops));
            }
            return Ok(());
        };
        self.locals.push(BTreeMap::new());
        self.begin_block();
        let mut result = self.read_override_params(params, param_kinds);
        if result.is_ok() {
            let what = format!("override script.{script}");
            result = self
                .debug_when(cond, &format!("script.{script}"), false)
                .and_then(|()| self.when_cond_script(cond, &what));
        }
        let head = self.end_block();
        self.locals.pop();
        result?;
        let keep_reg0 = uses_reg0(&head);
        let origin = format!("{}:{}", self.file, span.line);
        self.native_edits.push(crate::NativeEdit {
            at: crate::EditAt::Entry {
                table: "scripts".into(),
                name: script,
            },
            change: crate::EditChange::Conditional {
                path: vec![1],
                cond: head,
                body: ops,
                keep_reg0,
            },
            origin,
        });
        Ok(())
    }

    /// The script's parameters read into the bound names (`store_script_param`), in the current scope.
    fn read_override_params(
        &mut self,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
    ) -> Result<(), Error> {
        for (index, param) in params.iter().enumerate() {
            let local = format!(":{}", param.text);
            let kind = param_kinds
                .get(index)
                .cloned()
                .flatten()
                .map(|k| k.text)
                .filter(|k| k != "number");
            // (store_script_param,<destination>,<script_param_no>)
            self.emit(
                "store_script_param",
                vec![Arg::Local(local.clone()), Arg::Int(index as i64 + 1)],
                param.span,
            )?;
            if kind.is_none() {
                // Native and the engine pass whole numbers; a UW number is kept × 1000 (`amount >= 100` is
                // `(ge, ":amount", 100000)`), so a plain number parameter is scaled once on reading
                self.emit(
                    "val_mul",
                    vec![Arg::Local(local.clone()), Arg::Int(1000)],
                    param.span,
                )?;
            }
            self.declare_local(&param.text, &local, kind);
        }
        Ok(())
    }

    /// The script an engine-only hook becomes: this body first, then any `on game.<hook>` listeners.
    fn put_engine_script(&mut self, script: String, ops: Vec<Op>) {
        match self.hook_scripts.iter_mut().find(|(n, _)| *n == script) {
            Some((_, existing)) => {
                let rest = std::mem::take(existing);
                *existing = ops;
                existing.extend(rest);
            }
            None => self.hook_scripts.insert(0, (script, ops)),
        }
    }

    /// One part of an override in a scope of its own: [`Ctx::override_block`].
    fn override_part(
        &mut self,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        stmts: &[Stmt],
    ) -> Result<Vec<Op>, Error> {
        self.locals.push(BTreeMap::new());
        let ops = self.override_block(params, param_kinds, stmts);
        self.locals.pop();
        ops
    }

    /// One part of an override in the current scope: the script's parameters read into the bound names, then
    /// the statements.
    fn override_block(
        &mut self,
        params: &[Ident],
        param_kinds: &[Option<Ident>],
        stmts: &[Stmt],
    ) -> Result<Vec<Op>, Error> {
        self.begin_block();
        let mut result = Ok(());
        if !stmts.is_empty() {
            result = self.read_override_params(params, param_kinds);
        }
        if result.is_ok() {
            result = self.stmts(&stmts.to_vec());
        }
        let ops = self.end_block();
        result.map(|()| ops)
    }
}

/// `native()` on its own line: where an override keeps Native's own body.
fn is_native_call(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Call(call) if call.args.is_empty() && call.callee.parts.len() == 1 && call.callee.parts[0].text == "native")
}

/// Whether `path` is the bare word `native` (the wrap/copy marker of DIL_V1 §12.2, never a fn of the mod's).
fn is_native_callee(path: &Path) -> bool {
    path.parts.len() == 1 && path.parts[0].text == "native"
}

/// The span of a copy-form `native(…)` in `expr` (ROADMAP E6): `native(…)` used as a value (`return native(t, p)`,
/// `let x = native()`, `native(args)` as a statement) asks for Native's body copied under a name, which is not
/// built yet; only `native()` alone on its own line (the wrap) and the sole `if … else { native() }` keep it.
fn expr_native_copy_span(expr: &Expr) -> Option<Span> {
    match expr {
        Expr::Call(call) => call_native_copy_span(call),
        Expr::Text { parts, .. } => parts.iter().find_map(|part| match part {
            TextPart::Expr(e) => expr_native_copy_span(e),
            TextPart::Literal(_) => None,
        }),
        Expr::Tuple { items, .. } => items.iter().find_map(expr_native_copy_span),
        Expr::Index { index, .. } => expr_native_copy_span(index),
        Expr::Unary { expr, .. } => expr_native_copy_span(expr),
        Expr::Binary { left, right, .. } => {
            expr_native_copy_span(left).or_else(|| expr_native_copy_span(right))
        }
        Expr::Aggregate { value, iter, filter, .. } => value
            .as_deref()
            .and_then(expr_native_copy_span)
            .or_else(|| expr_native_copy_span(iter))
            .or_else(|| filter.as_ref().and_then(|e| expr_native_copy_span(e))),
        Expr::Start { call, .. } | Expr::Wait { call, .. } => call_native_copy_span(call),
        _ => None,
    }
}

fn call_native_copy_span(call: &Call) -> Option<Span> {
    if is_native_callee(&call.callee) {
        return Some(call.span);
    }
    call.args.iter().find_map(expr_native_copy_span)
}

/// The span of a copy-form `native(…)` in `stmt` (see [`expr_native_copy_span`]). `wrap_line` is true only for
/// the override block's own statements: a bare `native()` there is the wrap and is left alone.
fn stmt_native_copy_span(stmt: &Stmt, wrap_line: bool) -> Option<Span> {
    match stmt {
        Stmt::Call(call) => {
            if wrap_line && is_native_call(stmt) {
                None
            } else {
                call_native_copy_span(call)
            }
        }
        Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } | Stmt::Return { value: Some(value), .. } => {
            expr_native_copy_span(value)
        }
        Stmt::Assign { value, .. } => expr_native_copy_span(value),
        Stmt::SetIndex { index, value, .. } => {
            expr_native_copy_span(index).or_else(|| expr_native_copy_span(value))
        }
        Stmt::If { cond, then, otherwise, .. } => expr_native_copy_span(cond)
            .or_else(|| block_native_copy_span(then, false))
            .or_else(|| otherwise.as_ref().and_then(|b| block_native_copy_span(b, false))),
        Stmt::For { iter, filter, body, .. } => expr_native_copy_span(iter)
            .or_else(|| filter.as_ref().and_then(expr_native_copy_span))
            .or_else(|| block_native_copy_span(body, false)),
        Stmt::While { cond, max, body, .. } => expr_native_copy_span(cond)
            .or_else(|| max.as_ref().and_then(expr_native_copy_span))
            .or_else(|| block_native_copy_span(body, false)),
        Stmt::After { delay, body, .. } => expr_native_copy_span(delay)
            .or_else(|| block_native_copy_span(body, false)),
        Stmt::Start { call, .. } | Stmt::Emit { call, .. } => call_native_copy_span(call),
        Stmt::Wait { what, .. } => match what {
            crate::ast::Wait::Time(e) | crate::ast::Wait::Until(e) => expr_native_copy_span(e),
            crate::ast::Wait::On { call, when } => call_native_copy_span(call)
                .or_else(|| when.as_ref().and_then(expr_native_copy_span)),
        },
        _ => None,
    }
}

fn block_native_copy_span(stmts: &[Stmt], wrap_line: bool) -> Option<Span> {
    stmts.iter().find_map(|s| stmt_native_copy_span(s, wrap_line))
}

/// The span of the first `return <value>` in `stmts`, looking into nested blocks (an `if`/`for`/`while` an
/// `after`): a bare `return` gives nothing back and is not counted.
fn block_value_return_span(stmts: &[Stmt]) -> Option<Span> {
    stmts.iter().find_map(|stmt| match stmt {
        Stmt::Return { value: Some(_), span } => Some(*span),
        Stmt::If { then, otherwise, .. } => block_value_return_span(then)
            .or_else(|| otherwise.as_ref().and_then(|b| block_value_return_span(b))),
        Stmt::For { body, .. } | Stmt::While { body, .. } | Stmt::After { body, .. } => {
            block_value_return_span(body)
        }
        _ => None,
    })
}

/// How a wrap's trailing `return` descends to a hook's channel (K5, `kit-meta/hooks.toml`): one kind per
/// single-channel hook; a multi-channel hook takes no single `return` (the tuple answer form owns it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HookDescent {
    Trigger,
    Reg0,
    S0,
    ResultString,
}

/// Whether `stmts` answers a `trigger_result` channel itself (`game.trigger_result = …`, or the raw op in an
/// `ms { … }`): then the part's own answer stands and the kept `reg0` is not restored over it (K5).
fn block_sets_trigger_result(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        Stmt::Assign { place, .. } => {
            place.parts.len() == 2
                && place.parts[0].text == "game"
                && place.parts[1].text == "trigger_result"
        }
        Stmt::Ms { ops, .. } => ops.iter().any(|op| op.name == "set_trigger_result"),
        Stmt::If { then, otherwise, .. } => block_sets_trigger_result(then)
            || otherwise.as_ref().is_some_and(|b| block_sets_trigger_result(b)),
        Stmt::For { body, .. } | Stmt::While { body, .. } | Stmt::After { body, .. } => {
            block_sets_trigger_result(body)
        }
        _ => false,
    })
}

/// Keeps numeric register `reg` across an appended part (the `listener_ops` reg0 pattern for one more register):
/// saved before the part's `try_begin` and restored after it, so a call inside the part (answers in `reg0`, a kit
/// script may write `reg1`) cannot lose what Native's body left for the engine.
fn keep_reg_around(ops: Vec<Op>, reg: u8, owner: &str) -> Vec<Op> {
    if ops.is_empty() {
        return ops;
    }
    let plain = |name: &str, args: Vec<Arg>| Op {
        name: name.to_owned(),
        args,
        neg: false,
        this_or_next: false,
    };
    let keep = Arg::Local(format!(":_uw_keep_reg{reg}_{owner}"));
    let mut out = Vec::with_capacity(ops.len() + 2);
    out.push(plain("assign", vec![keep.clone(), Arg::Reg(reg)]));
    out.extend(ops);
    out.push(plain("assign", vec![Arg::Reg(reg), keep]));
    out
}

/// `if c { <new> } else { native() }` or `if c { native() } else { <new> }` as the sole statement of an
/// override block: returns `(effective_cond, new_body)` where `new_body` runs when `effective_cond` holds
/// and Native's own block runs otherwise.
fn split_conditional_native(body: &[Stmt]) -> Option<(Expr, &[Stmt])> {
    let [
        Stmt::If {
            cond,
            then,
            otherwise: Some(else_block),
            ..
        },
    ] = body
    else {
        return None;
    };
    if else_block.len() == 1 && is_native_call(&else_block[0]) && !then.iter().any(is_native_call) {
        return Some((cond.clone(), then.as_slice()));
    }
    if then.len() == 1 && is_native_call(&then[0]) && !else_block.iter().any(is_native_call) {
        let inverted = Expr::Unary {
            neg: false,
            not: true,
            expr: Box::new(cond.clone()),
            span: cond.span(),
        };
        return Some((inverted, else_block.as_slice()));
    }
    None
}

/// The bare entry name used for lookup in an atlas table: `entry.name` when set, else field 0 when it is a
/// string (tables like `skins` have `entry.name = None` and field 0 `"man"`/`"woman"`).
fn entry_name(entry: &uw_atlas::Entry) -> Option<&str> {
    entry
        .name
        .as_deref()
        .or_else(|| value_list(&entry.value)?.first()?.as_str())
}

/// The parts of a script `override` ([`Ctx::override_item`]).
#[derive(Clone, Copy)]
pub(super) struct ScriptOverride<'a> {
    pub params: &'a [Ident],
    pub param_kinds: &'a [Option<Ident>],
    pub answer: Option<&'a Ident>,
    pub when: Option<&'a Expr>,
    pub disable: bool,
    pub body: Option<&'a Block>,
}

/// The parts of an `override` of an entry that is not a script ([`Ctx::override_entry`]).
pub(super) struct OverrideParts<'a> {
    pub index: Option<(i64, Span)>,
    pub params: &'a [Ident],
    pub text: Option<&'a Expr>,
    pub when: Option<&'a Expr>,
    pub disable: bool,
    pub body: Option<&'a Block>,
    pub record: Option<&'a str>,
}

/// Where the parts of one Native entry are: its condition block, its text and its operation block, as field paths
/// from the entry down (module_game_menus.py:20-32, module_dialogs.py:9-17, module_triggers.py:12-18).
struct EntryFields {
    condition: Option<Vec<usize>>,
    text: Option<Vec<usize>>,
    body: Vec<usize>,
}

/// A table entry's value as a list: the atlas writes a record as a list, or as `{"list": […]}`.
fn value_list(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value
        .as_array()
        .or_else(|| value.get("list").and_then(serde_json::Value::as_array))
}

/// The closest of `names` to `wanted`, when it is close enough to be a misspelling.
fn nearest<'a>(wanted: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    names
        .into_iter()
        .map(|name| (super::util::edit_distance(wanted, name), name))
        .filter(|(distance, name)| {
            *distance <= (name.len().max(wanted.len()) / 3).max(2)
                || name.starts_with(wanted)
                || wanted.starts_with(name)
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, name)| name)
}

fn did_you_mean(near: Option<&str>, written: impl Fn(&str) -> String) -> String {
    near.map(|n| format!("\n  did you mean `{}`?", written(n)))
        .unwrap_or_default()
}

impl Ctx<'_> {
    /// `override` of a Native entry that is not a script (ROADMAP E11): the same verb on every table.
    /// - `override menu.x { … }`: the menu's enter block replaced; `{ a; native(); b }` wraps it; `when false`
    ///   empties it; a quoted text replaces the menu's text.
    /// - `override menu.x.option ("text")? (when c)? { … }`: an option's consequence, text and condition;
    ///   `when false` hides it (its condition becomes `(eq, 1, 0)`, K2).
    /// - `override dialog.state[n] …`: the same on the `n`-th (from 0) Native line of `state` (K8).
    /// - `override troop.x { <record layout> }`: a record replaced in place with the written fields changed.
    /// Every name is the kit's (the atlas): a name it does not have is an error, never a guess.
    pub(super) fn override_entry(
        &mut self,
        target: &Path,
        what: &OverrideParts<'_>,
        span: Span,
    ) -> Result<(), Error> {
        let parts: Vec<String> = target.parts.iter().map(|p| p.text.clone()).collect();
        if let Some(param) = what.params.first() {
            return Err(self.error(param.span, "only a script override takes parameters"));
        }
        let origin = format!("{}:{}", self.file, span.line);
        if let Some(body) = what.record {
            return self.override_record(target, &parts, what.index, body, origin);
        }
        // Record positions come from the kit-meta/records schemas (see `override_layouts`).
        let layouts = override_layouts();
        let (at, fields, shown) = match parts.as_slice() {
            [kind, menu] if kind == "menu" => {
                let (name, _) = self.native_menu(target, menu)?;
                let fields = EntryFields { condition: None, text: Some(vec![layouts.menu_text]), body: vec![layouts.menu_enter] };
                (crate::EditAt::Entry { table: "menus".into(), name }, fields, format!("menu.{menu}"))
            }
            [kind, menu, option] if kind == "menu" => {
                let (name, options) = self.native_menu(target, menu)?;
                let ids: Vec<String> = options.iter().filter_map(|o| value_list(o)?.first()?.as_str().map(str::to_owned)).collect();
                let Some(at) = ids.iter().position(|id| id == option) else {
                    let near = nearest(option, ids.iter().map(String::as_str));
                    return Err(self.error(
                        target.span,
                        &format!(
                            "menu '{menu}' of the kit has no option '{option}'{}",
                            did_you_mean(near, |n| format!("menu.{menu}.{n}"))
                        ),
                    ));
                };
                let fields = EntryFields {
                    condition: Some(vec![layouts.menu_options, at, MENU_OPTION_CONDITION]),
                    text: Some(vec![layouts.menu_options, at, MENU_OPTION_TEXT]),
                    body: vec![layouts.menu_options, at, MENU_OPTION_BODY],
                };
                (crate::EditAt::Entry { table: "menus".into(), name }, fields, format!("menu.{menu}.{option}"))
            }
            [kind, state] if kind == "dialog" => {
                let Some((n, _)) = what.index else {
                    return Err(self.error(
                        target.span,
                        &format!("a dialog state has many lines: say which, from 0 in the kit's order: `override dialog.{state}[0] …`"),
                    ));
                };
                let n = self.native_line(target, state, n)?;
                let fields = EntryFields {
                    condition: Some(vec![layouts.dialog_condition]),
                    text: Some(vec![layouts.dialog_text]),
                    body: vec![layouts.dialog_body],
                };
                (crate::EditAt::Line { state: state.clone(), n }, fields, format!("dialog.{state}[{n}]"))
            }
            [kind] if kind == "trigger" => {
                let Some((n, index_span)) = what.index else {
                    return Err(self.error(
                        target.span,
                        "a trigger is named by its place in `module_triggers.py`, from 0: `override trigger[0] …`",
                    ));
                };
                let n = self.native_indexed(index_span, "triggers", "trigger", n)?;
                let fields = EntryFields { condition: Some(vec![layouts.trigger_condition]), text: None, body: vec![layouts.trigger_body] };
                (crate::EditAt::Indexed { table: "triggers".into(), index: n }, fields, format!("trigger[{n}]"))
            }
            [kind] if kind == "simple_trigger" => {
                let Some((n, index_span)) = what.index else {
                    return Err(self.error(
                        target.span,
                        "a simple trigger is named by its place in `module_simple_triggers.py`, from 0: `override simple_trigger[0] …`",
                    ));
                };
                let n = self.native_indexed(index_span, "simple_triggers", "simple_trigger", n)?;
                let fields = EntryFields { condition: None, text: None, body: vec![layouts.simple_trigger_body] };
                (crate::EditAt::Indexed { table: "simple_triggers".into(), index: n }, fields, format!("simple_trigger[{n}]"))
            }
            [kind, mt] if kind == "mission_template" => {
                let Some((n, index_span)) = what.index else {
                    return Err(self.error(
                        target.span,
                        &format!("name a trigger of '{mt}' by place from 0 (`override mission_template.{mt}[0] …`) or change its fields in braces"),
                    ));
                };
                let (name, entry) = self.resolve_table_entry("mission_templates", "mission_template", mt, target.span)?;
                let count = value_list(&entry.value)
                    .and_then(|record| record.get(layouts.mt_triggers))
                    .and_then(value_list)
                    .map(Vec::len)
                    .unwrap_or(0);
                let n = usize::try_from(n).unwrap_or(usize::MAX);
                if count == 0 || n >= count {
                    return Err(self.error(
                        index_span,
                        &format!("mission_template '{mt}' has {count} trigger(s): write a place from 0 to {}", count.saturating_sub(1)),
                    ));
                }
                let fields = EntryFields {
                    condition: Some(vec![layouts.mt_triggers, n, layouts.mt_trigger_condition]),
                    text: None,
                    body: vec![layouts.mt_triggers, n, layouts.mt_trigger_body],
                };
                (crate::EditAt::Entry { table: "mission_templates".into(), name }, fields, format!("mission_template.{mt}[{n}]"))
            }
            [kind, prsnt] if kind == "presentation" => {
                let Some((n, index_span)) = what.index else {
                    return Err(self.error(
                        target.span,
                        &format!("name a trigger of '{prsnt}' by place from 0 (`override presentation.{prsnt}[0] …`) or change its fields in braces"),
                    ));
                };
                let (name, entry) = self.resolve_table_entry("presentations", "presentation", prsnt, target.span)?;
                let count = value_list(&entry.value)
                    .and_then(|record| record.get(layouts.pres_triggers))
                    .and_then(value_list)
                    .map(Vec::len)
                    .unwrap_or(0);
                let n = usize::try_from(n).unwrap_or(usize::MAX);
                if count == 0 || n >= count {
                    return Err(self.error(
                        index_span,
                        &format!("presentation '{prsnt}' has {count} trigger(s): write a place from 0 to {}", count.saturating_sub(1)),
                    ));
                }
                let fields = EntryFields { condition: None, text: None, body: vec![3, n, 1] };
                (crate::EditAt::Entry { table: "presentations".into(), name }, fields, format!("presentation.{prsnt}[{n}]"))
            }
            _ => {
                return Err(self.error(
                    target.span,
                    &format!(
                        "`override {}`: write `menu.<menu>`, `menu.<menu>.<option>`, `dialog.<state>[n]`, `trigger[n]`, `simple_trigger[n]`, `mission_template.<name>[n]`, `presentation.<name>[n]`, `script.<script>` or a record `<kind>.<name> {{ … }}`",
                        parts.join(".")
                    ),
                ))
            }
        };
        if let (Some((_, index_span)), Some("menu")) =
            (what.index, parts.first().map(String::as_str))
        {
            return Err(self.error(
                index_span,
                "`[n]` names a dialog line or a trigger; a menu and its options go by name",
            ));
        }
        if let (Some(text), None) = (what.text, &fields.text) {
            return Err(self.error(text.span(), &format!("{shown} has no text field")));
        }
        // the owner key is the resolved entry (its table/menu/line and the block's place), not the written name
        let key = format!("{at:?}{:?}", fields.body);
        if fields.condition.is_none() {
            if let Some(when) = what.when {
                return self.override_block_when(
                    &at,
                    &fields,
                    (&shown, &key),
                    when,
                    what,
                    origin,
                    span,
                );
            }
        }
        let cond_native = what.body.and_then(|b| split_conditional_native(b));
        let wraps = what.body.is_some_and(|b| b.iter().any(is_native_call));
        // Wrap/copy distinction (ROADMAP E6): `native()` alone on its own line wraps the block; `native(…)` used
        // as a value is the copy form, which is not built yet (see `override_item`).
        let copy_span = if let Some((cond, new_body)) = &cond_native {
            expr_native_copy_span(cond).or_else(|| block_native_copy_span(new_body, false))
        } else {
            what.body.and_then(|b| block_native_copy_span(b, true))
        };
        if let Some(at) = copy_span {
            return Err(self.error(
                at,
                &format!("`native(…)` used as a value is the copy form, which is not built yet (ROADMAP E6): Native's block is not copied into the override. Write the wrap form instead — `native()` alone on its own line (`override {shown} {{ …; native(); … }}`)"),
            ));
        }
        // one owner for each entry it replaces (M3 K6); a `native()` wrap that changes nothing else only adds
        let owns = !wraps || what.text.is_some() || what.when.is_some() || what.disable;
        let code_context = match parts.first().map(String::as_str) {
            Some("menu") => CodeContext::Menu,
            Some("presentation") => CodeContext::Screen,
            _ => CodeContext::Other,
        };
        if owns {
            if let Some((file, line)) = self.override_owners.get(&key) {
                return Err(self.error(
                    span,
                    &format!("{shown} is already overridden in {file} (line {line}): one override owns an entry; a `native()` wrap can be added to it"),
                ));
            }
            self.override_owners
                .insert(key, (self.feature.clone(), span.line));
        }
        let mut edits = Vec::new();
        let mut wrap_edits = Vec::new();
        let edit = |change| crate::NativeEdit {
            at: at.clone(),
            change,
            origin: origin.clone(),
        };
        // the condition (and the text's holes, which the engine fills from it before it shows the text)
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        let set_condition = fields.condition.is_some() && (what.disable || what.when.is_some());
        if fields.condition.is_some() && what.disable {
            // (eq, 1, 0): never true, so the option, line or trigger is never shown/fired (K2)
            result = self.emit("eq", vec![Arg::Int(1), Arg::Int(0)], span);
        } else if let Some(when) = what.when {
            let what_name = format!("override {shown}");
            result = self
                .debug_when(when, &shown, false)
                .and_then(|()| self.when_cond(when, &what_name));
        }
        let text = match (result, what.text) {
            (Ok(()), Some(text)) => self.record_text(text).map(Some),
            (Ok(()), None) => Ok(None),
            (Err(error), _) => Err(error),
        };
        self.locals.pop();
        let condition = self.end_block();
        let text = text?;
        if let (Some(text), Some(text_path)) = (text, &fields.text) {
            edits.push(edit(crate::EditChange::Text {
                path: text_path.clone(),
                text,
            }));
        }
        let mut text_fill = None;
        match &fields.condition {
            Some(path) if set_condition => edits.push(edit(crate::EditChange::Ops {
                path: path.clone(),
                how: crate::BlockEdit::Replace,
                ops: condition,
            })),
            Some(path) if !condition.is_empty() => wrap_edits.push(edit(crate::EditChange::Ops {
                path: path.clone(),
                how: crate::BlockEdit::Prepend,
                ops: condition,
            })),
            // a menu's text is filled by its enter block, before the menu shows: at the block's end, so its holes
            // show what the enter block (Native's or the override's) has just set
            None if !condition.is_empty() => text_fill = Some(condition),
            _ => {}
        }
        if what.disable && fields.condition.is_none() {
            edits.push(edit(crate::EditChange::Ops {
                path: fields.body.clone(),
                how: crate::BlockEdit::Replace,
                ops: Vec::new(),
            }));
        }
        if let Some((cond_expr, new_body)) = cond_native {
            self.locals.push(BTreeMap::new());
            self.begin_block();
            let what_name = format!("override {shown}");
            let cond_res = self
                .debug_when(&cond_expr, &shown, false)
                .and_then(|()| self.when_cond(&cond_expr, &what_name));
            let head = self.end_block();
            self.locals.pop();
            cond_res?;
            let ops = self.in_code_context(code_context, |ctx| ctx.override_part(&[], &[], new_body))?;
            let keep_reg0 = uses_reg0(&head);
            edits.push(edit(crate::EditChange::Conditional {
                path: fields.body.clone(),
                cond: head,
                body: ops,
                keep_reg0,
            }));
        } else if let Some(body) = what.body {
            if !wraps {
                let ops = self.in_code_context(code_context, |ctx| ctx.override_part(&[], &[], body))?;
                edits.push(edit(crate::EditChange::Ops {
                    path: fields.body.clone(),
                    how: crate::BlockEdit::Replace,
                    ops,
                }));
            } else {
                if body.iter().filter(|s| is_native_call(s)).count() > 1 {
                    return Err(self.error(
                        span,
                        "`native()` may come once in an override: Native's block runs once",
                    ));
                }
                let at = body.iter().position(is_native_call).unwrap_or(0);
                self.locals.push(BTreeMap::new());
                let before = self.in_code_context(code_context, |ctx| {
                    ctx.override_block(&[], &[], &body[..at])
                });
                let after = before
                    .as_ref()
                    .ok()
                    .map(|_| self.in_code_context(code_context, |ctx| {
                        ctx.override_block(&[], &[], &body[at + 1..])
                    }));
                self.locals.pop();
                let before = listener_ops(before?, false, &shown);
                let after = listener_ops(after.unwrap_or_else(|| Ok(Vec::new()))?, false, &shown);
                if !before.is_empty() {
                    wrap_edits.push(edit(crate::EditChange::Ops {
                        path: fields.body.clone(),
                        how: crate::BlockEdit::Prepend,
                        ops: before,
                    }));
                }
                if !after.is_empty() {
                    wrap_edits.push(edit(crate::EditChange::Ops {
                        path: fields.body.clone(),
                        how: crate::BlockEdit::Append,
                        ops: after,
                    }));
                }
            }
        }
        if let Some(fill) = text_fill {
            // after this override's own wrap: the holes show what the whole enter block set
            wrap_edits.push(edit(crate::EditChange::Ops {
                path: fields.body.clone(),
                how: crate::BlockEdit::Append,
                ops: fill,
            }));
        }
        // replacements first, so a wrap or a text's holes land on the block that is kept
        self.native_edits.extend(edits);
        self.native_edits.extend(wrap_edits);
        Ok(())
    }

    /// `override <entry> when c { … }` for an entry without its own condition block (a menu enter block,
    /// simple_trigger or presentation trigger): `c` chooses the block — the new body when `c` holds, Native's
    /// own otherwise (`try_begin, c, try_begin, <new>, try_end, else_try, <Native>, try_end`).
    #[allow(clippy::too_many_arguments)]
    fn override_block_when(
        &mut self,
        at: &crate::EditAt,
        fields: &EntryFields,
        (shown, key): (&str, &str),
        when: &Expr,
        what: &OverrideParts<'_>,
        origin: String,
        span: Span,
    ) -> Result<(), Error> {
        let Some(body) = what.body else {
            return Err(self.error(when.span(), &format!("`override {shown} when c` needs the body that runs when `c` holds: `override {shown} when c {{ … }}`")));
        };
        if let Some(text) = what.text {
            return Err(self.error(text.span(), "a menu's `when` chooses its enter block only; change its text in an override without `when`"));
        }
        if body.iter().any(is_native_call) || split_conditional_native(body).is_some() {
            return Err(self.error(
                when.span(),
                "`when c { … }` already keeps Native's block for when `c` fails: it takes no `native()` (write the wrap as its own override)",
            ));
        }
        if let Some(at) = block_native_copy_span(body, false) {
            return Err(self.error(
                at,
                &format!("`native(…)` used as a value is the copy form, which is not built yet (ROADMAP E6): Native's block is not copied into the override. Write the wrap form instead — `native()` alone on its own line (`override {shown} {{ …; native(); … }}`)"),
            ));
        }
        if let Some((file, line)) = self.override_owners.get(key) {
            return Err(self.error(
                span,
                &format!("{shown} is already overridden in {file} (line {line}): one override owns an entry; a `native()` wrap can be added to it"),
            ));
        }
        self.override_owners
            .insert(key.to_owned(), (self.feature.clone(), span.line));
        self.locals.push(BTreeMap::new());
        self.begin_block();
        let what_name = format!("override {shown}");
        let result = self
            .debug_when(when, shown, false)
            .and_then(|()| self.when_cond(when, &what_name));
        let head = self.end_block();
        self.locals.pop();
        result?;
        let code_context = if shown.starts_with("menu.") {
            CodeContext::Menu
        } else if shown.starts_with("presentation.") {
            CodeContext::Screen
        } else {
            CodeContext::Other
        };
        let ops = self.in_code_context(code_context, |ctx| ctx.override_part(&[], &[], body))?;
        let keep_reg0 = uses_reg0(&head);
        self.native_edits.push(crate::NativeEdit {
            at: at.clone(),
            change: crate::EditChange::Conditional {
                path: fields.body.clone(),
                cond: head,
                body: ops,
                keep_reg0,
            },
            origin,
        });
        Ok(())
    }

    /// Resolves a named entry in `table_name`, supporting `name#n` (1-based occurrence) when the kit repeats a
    /// name and rejecting bare repeated names with the explicit `#1 .. #N` hint.
    fn resolve_table_entry<'t>(
        &'t self,
        table_name: &str,
        kind: &str,
        written: &str,
        span: Span,
    ) -> Result<(String, &'t uw_atlas::Entry), Error> {
        let (base, occ) = match written.split_once('#') {
            Some((b, n)) => {
                let parsed = n.parse::<usize>().ok().filter(|&n| n >= 1);
                let Some(parsed) = parsed else {
                    return Err(self.error(
                        span,
                        &format!("'{written}': occurrence after `#` must be a number from 1"),
                    ));
                };
                (b, Some(parsed))
            }
            None => (written, None),
        };
        let table = self.atlas.tables.get(table_name);
        let entries: Vec<&uw_atlas::Entry> = table
            .into_iter()
            .flat_map(|t| &t.entries)
            .filter(|e| entry_name(e).is_some_and(|n| n.eq_ignore_ascii_case(base)))
            .collect();
        if entries.is_empty() {
            let near = nearest(
                base,
                table
                    .into_iter()
                    .flat_map(|t| &t.entries)
                    .filter_map(entry_name),
            );
            return Err(self.error(
                span,
                &format!(
                    "the kit has no {kind} '{written}'{}",
                    did_you_mean(near, |n| format!("{kind}.{n}"))
                ),
            ));
        }
        let entry = match occ {
            Some(n) => {
                let Some(&entry) = entries.get(n - 1) else {
                    return Err(self.error(
                        span,
                        &format!(
                            "'{written}': the kit has {} {kind}(s) named '{base}'; write `{kind}.{base}#1` .. `{kind}.{base}#{}`",
                            entries.len(),
                            entries.len()
                        ),
                    ));
                };
                entry
            }
            None if entries.len() == 1 => entries[0],
            None => {
                return Err(self.error(
                    span,
                    &format!(
                        "the kit has {} {kind}s named '{base}'; write `{kind}.{base}#1` .. `{kind}.{base}#{}`",
                        entries.len(),
                        entries.len()
                    ),
                ));
            }
        };
        let canonical = entry_name(entry).unwrap_or(base);
        let resolved = if entries.len() > 1 {
            let n = occ.or(entry.dup.map(|d| d as usize)).unwrap_or(1);
            format!("{canonical}#{n}")
        } else {
            canonical.to_owned()
        };
        Ok((resolved, entry))
    }

    /// Checks a 0-based index into an unnamed table (`triggers`, `simple_triggers`).
    fn native_indexed(
        &self,
        span: Span,
        table_name: &str,
        kind: &str,
        n: i64,
    ) -> Result<usize, Error> {
        let count = self
            .atlas
            .tables
            .get(table_name)
            .map(|t| t.entries.len())
            .unwrap_or(0);
        let n = usize::try_from(n).unwrap_or(usize::MAX);
        if count == 0 || n >= count {
            return Err(self.error(
                span,
                &format!(
                    "the kit has {count} {kind}(s): write a place from 0 to {}",
                    count.saturating_sub(1)
                ),
            ));
        }
        Ok(n)
    }

    /// A Native menu by its bare name: its atlas name (`name#n` when the kit repeats it) and its options.
    fn native_menu(
        &self,
        target: &Path,
        menu: &str,
    ) -> Result<(String, Vec<serde_json::Value>), Error> {
        let (name, entry) = self.resolve_table_entry("menus", "menu", menu, target.span)?;
        let options_at = override_layouts().menu_options;
        let options = value_list(&entry.value)
            .and_then(|record| record.get(options_at))
            .and_then(value_list)
            .cloned();
        match options {
            Some(options) => Ok((name, options)),
            // the atlas holds the whole record of every menu; one without it is an old dump
            None => Err(self.error(
                target.span,
                &format!("the atlas has no record of menu '{menu}' (an old dump?): rebuild it (docs/DEVELOPMENT.md, Atlas)"),
            )),
        }
    }

    /// The `n`-th Native line of dialog state `state`, checked against the kit's dialog table.
    fn native_line(&self, target: &Path, state: &str, n: i64) -> Result<usize, Error> {
        let state_at = override_layouts().dialog_state;
        let lines: Vec<&serde_json::Value> = self
            .atlas
            .tables
            .get("dialogs")
            .into_iter()
            .flat_map(|t| &t.entries)
            .filter_map(|e| value_list(&e.value)?.get(state_at))
            .collect();
        let count = lines.iter().filter(|s| s.as_str() == Some(state)).count();
        if count == 0 {
            let mut states: Vec<&str> = lines.iter().filter_map(|s| s.as_str()).collect();
            states.sort_unstable();
            states.dedup();
            let near = nearest(state, states.iter().copied());
            return Err(self.error(
                target.span,
                &format!(
                    "the kit has no dialog line in state '{state}'{}",
                    did_you_mean(near, |s| format!("dialog.{s}[0]"))
                ),
            ));
        }
        let n = usize::try_from(n).unwrap_or(usize::MAX);
        if n >= count {
            return Err(self.error(
                target.span,
                &format!(
                    "dialog state '{state}' has {count} Native line(s): write a place from 0 to {}",
                    count - 1
                ),
            ));
        }
        Ok(n)
    }

    /// `override <kind>.<name> { <record layout> }`: a Native record replaced in place, with the written fields
    /// changed (the record layer checks the fields, as it does for `new`).
    fn override_record(
        &mut self,
        target: &Path,
        parts: &[String],
        index: Option<(i64, Span)>,
        body: &str,
        origin: String,
    ) -> Result<(), Error> {
        if let Some((_, index_span)) = index {
            return Err(self.error(
                index_span,
                "`[n]` names a dialog line or a trigger; a record goes by its name",
            ));
        }
        let [kind, name] = parts else {
            return Err(self.error(
                target.span,
                "a record is named `<kind>.<name>`: `override troop.swadian_recruit { level 22 }`",
            ));
        };
        // `town`, `castle`, `village` are parties; `track` is the schema kind of `music`.
        let lookup = match kind.as_str() {
            "town" | "castle" | "village" => "party",
            "track" => "music",
            other => other,
        };
        let Some((table_name, _)) = self.atlas.tables.iter().find(|(table_name, _)| {
            !matches!(
                table_name.as_str(),
                "dialogs" | "triggers" | "simple_triggers"
            ) && singular(table_name) == lookup
        }) else {
            return Err(self.error(
                target.span,
                &format!("'{kind}' is not a kind of record the kit has"),
            ));
        };
        let table_name = table_name.clone();
        let (resolved, _) = self.resolve_table_entry(&table_name, kind, name, target.span)?;
        let owner_key = format!("{table_name}.{resolved}");
        let shown = format!("{kind}.{resolved}");
        if let Some((file, line)) = self.override_owners.get(&owner_key) {
            return Err(self.error(
                target.span,
                &format!("{shown} is already overridden in {file} (line {line}): put both changes in one `override`"),
            ));
        }
        self.override_owners
            .insert(owner_key, (self.feature.clone(), target.span.line));
        self.native_edits.push(crate::NativeEdit {
            at: crate::EditAt::Entry {
                table: table_name,
                name: resolved,
            },
            change: crate::EditChange::Record {
                kind: kind.clone(),
                body: body.to_owned(),
            },
            origin,
        });
        Ok(())
    }
}

/// Record schemas for the `override` paths above (`kit-meta/records/<table>.toml`), embedded
/// like `registers.toml` in `mod.rs` so loading never depends on the working directory.
/// `uw_atlas::schema` carries no explicit position: a field's index is its order in the
/// schema's `fields` list, and [`schema_field_index`] reads the order straight off the
/// parsed schema. The kit layouts these schemas mirror: a menu record is
/// (id, flags, text, mesh, enter operations, options) (module_game_menus.py:15-32);
/// a dialog line is (partner, state, conditions, text, end state, consequences, voice-over)
/// (module_dialogs.py); a trigger is (check, delay, rearm, conditions, consequences)
/// (module_triggers.py); a simple trigger is (check, operations)
/// (module_simple_triggers.py); a mission template ends with its triggers
/// (module_mission_templates.py:28); a presentation ends with its triggers
/// (module_presentations.py).
const MENUS_TOML: &str = include_str!("../../../../kit-meta/records/menus.toml");
const DIALOGS_TOML: &str = include_str!("../../../../kit-meta/records/dialogs.toml");
const TRIGGERS_TOML: &str = include_str!("../../../../kit-meta/records/triggers.toml");
const SIMPLE_TRIGGERS_TOML: &str = include_str!("../../../../kit-meta/records/simple_triggers.toml");
const MISSION_TEMPLATES_TOML: &str = include_str!("../../../../kit-meta/records/mission_templates.toml");
const PRESENTATIONS_TOML: &str = include_str!("../../../../kit-meta/records/presentations.toml");

/// A field's index in a record schema: its place in the schema's `fields` order.
fn schema_field_index(toml: &str, field: &str) -> Option<usize> {
    uw_atlas::RecordSchema::from_toml_str(toml).ok()?.fields.iter().position(|f| f.name == field)
}

/// The record positions the `override` paths walk, derived from the schemas above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OverrideLayouts {
    menu_text: usize,
    menu_enter: usize,
    menu_options: usize,
    dialog_state: usize,
    dialog_condition: usize,
    dialog_text: usize,
    dialog_body: usize,
    trigger_condition: usize,
    trigger_body: usize,
    simple_trigger_body: usize,
    mt_triggers: usize,
    mt_trigger_condition: usize,
    mt_trigger_body: usize,
    pres_triggers: usize,
}

/// Fallback positions (the kit layouts cited above), used only if a schema fails to parse
/// or names no such field, so lowering stays total. The test below pins derived ==
/// fallback for every field, so a schema edit cannot silently drift from these.
const OVERRIDE_LAYOUT_FALLBACK: OverrideLayouts = OverrideLayouts {
    menu_text: 2,
    menu_enter: 4,
    menu_options: 5,
    dialog_state: 1,
    dialog_condition: 2,
    dialog_text: 3,
    dialog_body: 5,
    trigger_condition: 3,
    trigger_body: 4,
    simple_trigger_body: 1,
    mt_triggers: 5,
    mt_trigger_condition: 3,
    mt_trigger_body: 4,
    pres_triggers: 3,
};

/// The schema-derived layouts, parsed once. Each position is the field's place in its
/// `kit-meta/records/<table>.toml` order; a missing field keeps the fallback above.
/// The inner positions of a mission-template trigger come from `triggers.toml`:
/// module_mission_templates.py:28-29 defers trigger tuples to module_triggers.py.
fn override_layouts() -> OverrideLayouts {
    static LAYOUTS: std::sync::OnceLock<OverrideLayouts> = std::sync::OnceLock::new();
    *LAYOUTS.get_or_init(|| {
        let at = |toml: &str, field: &str, fallback: usize| schema_field_index(toml, field).unwrap_or(fallback);
        let f = OVERRIDE_LAYOUT_FALLBACK;
        OverrideLayouts {
            menu_text: at(MENUS_TOML, "text", f.menu_text),
            menu_enter: at(MENUS_TOML, "operations", f.menu_enter),
            menu_options: at(MENUS_TOML, "options", f.menu_options),
            dialog_state: at(DIALOGS_TOML, "starting_dialog_state", f.dialog_state),
            dialog_condition: at(DIALOGS_TOML, "conditions_block", f.dialog_condition),
            dialog_text: at(DIALOGS_TOML, "dialog_text", f.dialog_text),
            dialog_body: at(DIALOGS_TOML, "consequences_block", f.dialog_body),
            trigger_condition: at(TRIGGERS_TOML, "conditions_block", f.trigger_condition),
            trigger_body: at(TRIGGERS_TOML, "consequences_block", f.trigger_body),
            simple_trigger_body: at(SIMPLE_TRIGGERS_TOML, "operation_block", f.simple_trigger_body),
            mt_triggers: at(MISSION_TEMPLATES_TOML, "triggers", f.mt_triggers),
            mt_trigger_condition: at(TRIGGERS_TOML, "conditions_block", f.mt_trigger_condition),
            mt_trigger_body: at(TRIGGERS_TOML, "consequences_block", f.mt_trigger_body),
            pres_triggers: at(PRESENTATIONS_TOML, "triggers", f.pres_triggers),
        }
    })
}

/// Gap: a menu-option tuple is (id, conditions, text, consequences)
/// (module_game_menus.py fields 6.2-6.4), but `menus.toml` types `options` as `raw` and no
/// schema names the inner tuple, so these positions stay constants until one does.
const MENU_OPTION_CONDITION: usize = 1;
const MENU_OPTION_TEXT: usize = 2;
const MENU_OPTION_BODY: usize = 3;

#[cfg(test)]
mod override_layout_tests {
    use super::*;

    fn field_names(toml: &str) -> Vec<String> {
        uw_atlas::RecordSchema::from_toml_str(toml)
            .expect("record schema parses")
            .fields
            .iter()
            .map(|f| f.name.clone())
            .collect()
    }

    /// Drift guard (F11): the schema order is the index source, so a reordered `[[fields]]`
    /// in `kit-meta/records/menus.toml`/`dialogs.toml` (or the other tables the override
    /// paths walk) must move the derived position with it — and these tests fail until the
    /// fallback below is updated to say the layout really changed.
    #[test]
    fn derived_indices_equal_schema_order() {
        let f = OVERRIDE_LAYOUT_FALLBACK;
        assert_eq!(field_names(MENUS_TOML), ["id", "flags", "text", "mesh_name", "operations", "options"]);
        assert_eq!(schema_field_index(MENUS_TOML, "text"), Some(f.menu_text));
        assert_eq!(schema_field_index(MENUS_TOML, "operations"), Some(f.menu_enter));
        assert_eq!(schema_field_index(MENUS_TOML, "options"), Some(f.menu_options));

        assert_eq!(
            field_names(DIALOGS_TOML),
            ["dialogue_partner", "starting_dialog_state", "conditions_block", "dialog_text", "ending_dialog_state", "consequences_block", "voice_over"]
        );
        assert_eq!(schema_field_index(DIALOGS_TOML, "starting_dialog_state"), Some(f.dialog_state));
        assert_eq!(schema_field_index(DIALOGS_TOML, "conditions_block"), Some(f.dialog_condition));
        assert_eq!(schema_field_index(DIALOGS_TOML, "dialog_text"), Some(f.dialog_text));
        assert_eq!(schema_field_index(DIALOGS_TOML, "consequences_block"), Some(f.dialog_body));

        assert_eq!(field_names(TRIGGERS_TOML), ["check_interval", "delay_interval", "rearm_interval", "conditions_block", "consequences_block"]);
        assert_eq!(schema_field_index(TRIGGERS_TOML, "conditions_block"), Some(f.trigger_condition));
        assert_eq!(schema_field_index(TRIGGERS_TOML, "consequences_block"), Some(f.trigger_body));
        assert_eq!(schema_field_index(TRIGGERS_TOML, "conditions_block"), Some(f.mt_trigger_condition));
        assert_eq!(schema_field_index(TRIGGERS_TOML, "consequences_block"), Some(f.mt_trigger_body));

        assert_eq!(field_names(SIMPLE_TRIGGERS_TOML), ["check_interval", "operation_block"]);
        assert_eq!(schema_field_index(SIMPLE_TRIGGERS_TOML, "operation_block"), Some(f.simple_trigger_body));

        assert_eq!(
            field_names(MISSION_TEMPLATES_TOML),
            ["id", "mission_template_flags", "mission_type", "description", "spawn_records", "triggers"]
        );
        assert_eq!(schema_field_index(MISSION_TEMPLATES_TOML, "triggers"), Some(f.mt_triggers));

        assert_eq!(field_names(PRESENTATIONS_TOML), ["id", "presentation_flags", "background_mesh", "triggers"]);
        assert_eq!(schema_field_index(PRESENTATIONS_TOML, "triggers"), Some(f.pres_triggers));

        assert_eq!(override_layouts(), f);
    }
}

#[cfg(test)]
mod legacy_after_clear_tests {
    use super::*;
    use crate::ast::TimeUnit;
    use crate::{Arg, Lowered, Op};

    fn lower_file(file: crate::ast::File) -> Lowered {
        let atlas = uw_atlas::Atlas::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/atlas_kit.json"
        ))
        .expect("the kit atlas fixture");
        let data = crate::lower::CoreData::builtin().expect("the committed properties.toml is valid");
        crate::lower::lower(&[file], &atlas, &data).expect("the file lowers")
    }

    fn lower_src(src: &str) -> Lowered {
        let file = crate::parse::parse("a", "features/a.uw", src).expect("the source parses");
        lower_file(file)
    }

    /// The `game_start` appends, or empty when the build made none.
    fn game_start(lowered: &Lowered) -> Vec<Op> {
        lowered
            .script_appends
            .iter()
            .find(|(name, _)| name == "game_start")
            .map(|(_, ops)| ops.clone())
            .unwrap_or_default()
    }

    fn clear(global: &str) -> Op {
        Op {
            name: "assign".to_owned(),
            args: vec![Arg::Global(global.to_owned()), Arg::Int(0)],
            neg: false,
            this_or_next: false,
        }
    }

    /// The `assign $uw_…_after…, 0` clears among `ops`, in order.
    fn clears(ops: &[Op]) -> Vec<Op> {
        ops.iter()
            .filter(|op| {
                op.name == "assign"
                    && op.args.len() == 2
                    && matches!(&op.args[0], Arg::Global(g) if g.contains("_after"))
                    && op.args[1] == Arg::Int(0)
            })
            .cloned()
            .collect()
    }

    fn ident(text: &str) -> Ident {
        Ident {
            text: text.to_owned(),
            span: Span::default(),
        }
    }

    fn duration(milli: i64, unit: TimeUnit) -> Expr {
        Expr::Duration {
            milli,
            unit,
            span: Span::default(),
        }
    }

    /// `after <delay> (as <name>)? { n = 1 }`, built by hand: the parser refuses the named spelling
    /// today (E-M1-07), so a named legacy timer only reaches the lowering as an old AST — exactly the
    /// shape a save made by an older build still holds.
    fn after_stmt(at: usize, delay: Expr, name: Option<&str>) -> Stmt {
        // `at` differs per statement: the lowering keys a timer by its place (`after_built`), so three
        // statements sharing one span start would dedup into the first one's global.
        let span = Span {
            start: at,
            end: at + 1,
            line: 1,
        };
        Stmt::After {
            delay,
            name: name.map(ident),
            body: vec![Stmt::Assign {
                place: crate::ast::Path {
                    parts: vec![ident("n")],
                    span,
                },
                op: AssignOp::Set,
                value: Expr::Number {
                    milli: 1000,
                    span,
                },
                span,
            }],
            span,
        }
    }

    fn fn_f(body: Vec<Stmt>) -> Item {
        Item::Fn {
            inline: false,
            name: ident("f"),
            params: Vec::new(),
            param_kinds: Vec::new(),
            param_defaults: Vec::new(),
            ret_kind: None,
            ret_tuple: Vec::new(),
            max: None,
            body,
            span: Span::default(),
        }
    }

    fn var_n() -> Item {
        Item::Var(VarDecl {
            kind: None,
            name: ident("n"),
            init: Some(Expr::Number {
                milli: 0,
                span: Span::default(),
            }),
            range: None,
            ty: None,
            span: Span::default(),
        })
    }

    fn file(items: Vec<Item>) -> crate::ast::File {
        crate::ast::File {
            feature: "a".to_owned(),
            module: "a".to_owned(),
            items,
            imports: Vec::new(),
            bindings: Default::default(),
            path: "features/a.uw".to_owned(),
            source: String::new(),
            warnings: Vec::new(),
        }
    }

    /// D4k-c: anonymous statement `after`s on both clocks leave an `assign …, 0` clear of their due
    /// global at the front of the `game_start` appends — before the variable initializer and before an
    /// `on game.start` listener that re-arms them — and an `every` global is never cleared.
    #[test]
    fn anonymous_afters_both_clocks_are_cleared_first() {
        let lowered = lower_src(
            "var n = 0\nevery 6 hours {\n  n += 1\n}\nfn f() {\n  after 1 day {\n    n = 1\n  }\n  after 2 seconds {\n    n = 2\n  }\n}\n\
             on game.start {\n  f()\n}\n",
        );
        let start = game_start(&lowered);
        // game clock first (`after0`), then mission clock (`after1`), in registration order.
        assert_eq!(start[0], clear("$uw_a_after0"), "{start:?}");
        assert_eq!(start[1], clear("$uw_a_after1"), "{start:?}");
        assert_eq!(clears(&start).len(), 2, "{start:?}");
        assert!(
            !start.iter().any(|op| op.args.first() == Some(&Arg::Global("$uw_a_every0".to_owned()))),
            "an `every` due global is not cleared: {start:?}"
        );
        // the clears precede everything re-arming them: the `n` initializer and the listener's call.
        let call_at = start
            .iter()
            .position(|op| op.name == "call_script")
            .expect("the start listener calls f");
        assert!(call_at > 1, "clears come before the listener: {start:?}");
    }

    /// D4k-c: named legacy timers (`$uw_<feature>_after_<name>`) clear like anonymous ones, on both
    /// clocks, and naming does not consume an anonymous number.
    #[test]
    fn named_legacy_afters_both_clocks_are_cleared() {
        let lowered = lower_file(file(vec![
            var_n(),
            fn_f(vec![
                after_stmt(10, duration(3000, TimeUnit::Day), Some("truce")),
                after_stmt(20, duration(2000, TimeUnit::Second), Some("boom")),
                after_stmt(30, duration(6_000, TimeUnit::Hour), None),
            ]),
        ]));
        let start = game_start(&lowered);
        assert_eq!(start[0], clear("$uw_a_after_truce"), "{start:?}");
        assert_eq!(start[1], clear("$uw_a_after_boom"), "{start:?}");
        assert_eq!(start[2], clear("$uw_a_after0"), "{start:?}");
        assert_eq!(clears(&start).len(), 3, "{start:?}");
    }

    /// D4k-c: a mod with no statement `after` gains no operations at all — the `game_start` appends are
    /// exactly the variable initializer it already had.
    #[test]
    fn no_statement_after_no_ops_added() {
        let lowered = lower_src("var n = 1\nfn f() {\n  n = 2\n}\n");
        let start = game_start(&lowered);
        assert!(clears(&start).is_empty(), "{start:?}");
        assert_eq!(
            start,
            vec![Op {
                name: "assign".to_owned(),
                args: vec![Arg::Global("$uw_a_n".to_owned()), Arg::Int(1000)],
                neg: false,
                this_or_next: false,
            }],
            "{start:?}"
        );
    }
}
