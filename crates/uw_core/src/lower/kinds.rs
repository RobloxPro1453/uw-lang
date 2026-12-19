//! Names and kinds: locals, which kind of object an expression is, and "did you mean" suggestions.

use super::*;

/// True when the block (or one inside it) gives the name a new value.
fn writes(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Assign { place, .. } => place.parts.len() == 1 && place.parts[0].text == name,
        Stmt::If { then, otherwise, .. } => writes(then, name) || otherwise.as_ref().is_some_and(|o| writes(o, name)),
        Stmt::For { body, .. } | Stmt::While { body, .. } => writes(body, name),
        Stmt::Attempt { arms, .. } => arms.iter().any(|arm| writes(arm, name)),
        _ => false,
    })
}

impl<'a> Ctx<'a> {
    /// The declared variable a path names (a `let`/parameter local, or a UW global).
    pub(super) fn var_target(&self, parts: &[String]) -> Option<Var> {
        match parts {
            [name] => {
                if let Some(local) = self.local(name) {
                    return Some(Var::Local(local));
                }
                let key = (self.feature.clone(), name.clone());
                self.globals.get(&key).map(|range| Var::Global {
                    name: self.global_for(&self.feature, name),
                    range: *range,
                })
            }
            [feature, name] => {
                let (feature, name) = self.qualify(feature, name);
                let key = (feature.clone(), name.clone());
                self.globals.get(&key).map(|range| Var::Global {
                    name: self.global_for(&feature, &name),
                    range: *range,
                })
            }
            _ => None,
        }
    }

    pub(super) fn local(&self, name: &str) -> Option<String> {
        self.locals.iter().rev().find_map(|scope| scope.get(name)).map(|local| local.name.clone())
    }

    /// The kind of the object a local holds (`agent` for `for a in agent`), if it holds one.
    pub(super) fn local_kind(&self, name: &str) -> Option<String> {
        self.locals.iter().rev().find_map(|scope| scope.get(name)).and_then(|local| local.kind.clone())
    }

    /// The Native local for a new `name` in the block at level `inner` of `self.locals`. A block's own name must not write over the one it
    /// hides: Native has one set of locals per script, so a name that is taken outside gets a number.
    pub(super) fn new_native(&self, name: &str, inner: usize) -> String {
        let plain = format!(":{}{name}", self.local_prefix);
        let taken = |native: &str| {
            self.locals.iter().enumerate().any(|(level, scope)| {
                scope.iter().any(|(other, local)| local.name == native && (level < inner || other != name))
            })
        };
        if !taken(&plain) {
            return plain;
        }
        (2..).map(|n| format!("{plain}__{n}")).find(|native| !taken(native)).unwrap_or(plain)
    }

    pub(super) fn declare_local(&mut self, name: &str, native: &str, kind: Option<String>) {
        if self.cur_fn_reg.is_none() {
            match kind.as_deref() {
                Some(TEXT_KIND) => self.cur_fn_reg = Some((format!("the text '{name}'"), self.cur_line)),
                Some(POSITION_KIND) => self.cur_fn_reg = Some((format!("the pos '{name}'"), self.cur_line)),
                _ => {}
            }
        }
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name.to_owned(), Local { name: native.to_owned(), kind, certain: false });
        }
    }

    /// The variable of a `for` just declared: an object the loop itself gives is never `none`; an element of a list
    /// may be, and so may a variable the body writes (anywhere: an inner loop comes back to the lines before it).
    pub(super) fn mark_loop_object(&mut self, name: &str, iter: &Expr, body: &[Stmt]) {
        let word = match iter {
            Expr::Path(path) if path.parts.len() == 1 => &path.parts[0].text,
            Expr::Call(call) if call.callee.parts.len() == 1 => &call.callee.parts[0].text,
            _ => return,
        };
        // a list may be called `agent` too: its elements may be `none`
        if self.global_lists.contains_key(&(self.feature.clone(), word.clone()))
            || self.local_kind(word).is_some_and(|kind| is_list_kind(&kind))
        {
            return;
        }
        if let Some(local) = self.locals.last_mut().and_then(|scope| scope.get_mut(name)) {
            local.certain = local.kind.as_ref() == Some(word) && !writes(body, name);
        }
    }

    /// A kind of object: the singular of an atlas table operations can name (`troop`, `party`, `item`), or the
    /// subject of the kit's operations (`agent`, `prop_instance`, `player`: `agent_*`, `prop_instance_*`).
    pub(super) fn is_kind(&self, word: &str) -> bool {
        self.classes.contains_key(word)
            || self.table_of_kind(word).is_some() || self.loop_op_of_kind(word).is_some() || self.is_vocab_subject(word) || {
            let prefix = format!("{word}_");
            self.atlas.ops.iter().any(|op| op.name.starts_with(&prefix))
        }
    }

    /// A word the vocabulary uses as an object: some `word.*` entry works on `{object}` (`ui.text` on an
    /// overlay, `prop.position` on a prop instance). Read from the vocabulary, never a hand list.
    pub(super) fn is_vocab_subject(&self, word: &str) -> bool {
        let prefix = format!("{word}.");
        self.data.properties.iter().any(|prop| {
            prop.path.starts_with(&prefix)
                && [&prop.get, &prop.set, &prop.run, &prop.cond]
                    .iter()
                    .any(|steps| steps.iter().any(|step| step.args.iter().any(|arg| arg == "{object}")))
        })
    }

    /// The kind of object a kit call gives: a getter of the whole game whose word is a kind
    /// (`ui.button("7")` makes an overlay, so its value is a `ui`). `None` for a number (`math.random_in_range`).
    pub(super) fn call_kind(&self, call: &Call) -> Option<String> {
        if let Ok(Some(aspect)) = self.player_call(call) {
            return self.call_kind(&aspect);
        }
        if let Some(method) = self.method_call(call) {
            return self.call_kind(&method);
        }
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        // `Camp(…)` makes a Camp
        if let [name] = parts.as_slice() {
            if self.classes.contains_key(name) && self.user_fn(&parts).is_none() {
                return Some(name.clone());
            }
        }
        if self.user_fn(&parts).is_some() {
            let key = match parts.as_slice() {
                [name] => (self.feature.clone(), name.clone()),
                [feature, name] => self.qualify(feature, name),
                _ => return None,
            };
            return self.fn_kinds.get(&key).cloned();
        }
        if parts.len() < 2 {
            return None;
        }
        let hit = self.find_property(&parts, Some(call.args.len()))?;
        let prop = &self.data.properties[hit.prop];
        if !prop.kit || prop.get.is_empty() {
            return None;
        }
        let on_object = prop.get.iter().any(|step| step.args.iter().any(|arg| arg == "{object}"));
        if on_object {
            // A getter of a thing named after a kind (`p.stack_get_troop_id(i)` gives a troop).
            let word = parts.last()?;
            let kind = word.strip_suffix("_id").or_else(|| word.strip_suffix("_no"))?;
            let kind = kind.rsplit('_').next().unwrap_or(kind);
            return self.is_kind(kind).then(|| kind.to_owned());
        }
        // A getter of the whole game gives an object only when the kit's operation makes one: the kit names those
        // `create_*` (`create_button_overlay` → a `ui`). Any other (`game.distance_between_positions`) is a number.
        let makes = prop.get.iter().any(|step| step.op.starts_with("create_"));
        if parts.len() != 2 || !makes || !self.is_vocab_subject(&parts[0]) {
            return None;
        }
        Some(parts[0].clone())
    }

    /// The atlas table whose entries are objects of `kind` (`troop` → `troops`).
    pub(super) fn table_of_kind(&self, kind: &str) -> Option<&'a uw_atlas::Table> {
        let atlas = self.atlas;
        atlas.tables.iter().find(|(name, table)| table.ref_tag.is_some() && singular(name) == kind).map(|(_, table)| table)
    }

    /// The kit's loop over every object of `kind` (`agent` → `try_for_agents`): read from the operation names,
    /// never a hand list.
    pub(super) fn loop_op_of_kind(&self, kind: &str) -> Option<String> {
        // `try_for_prop_instances` goes over `prop` objects when the vocabulary calls them `prop` (its words are
        // `prop.*`): the loop's word is cut back to the vocabulary's word.
        self.atlas.ops.iter().find_map(|op| {
            let plural = op.name.strip_prefix("try_for_")?;
            if plural.starts_with("range") {
                return None;
            }
            let one = singular(plural);
            let fits = one == kind
                || (one.starts_with(&format!("{kind}_")) && self.is_vocab_subject(kind) && !self.is_vocab_subject(&one));
            fits.then(|| op.name.clone())
        })
    }

    /// The kind of object an expression gives, when the compiler knows it: a kit thing (`party.town_6`) or a
    /// local that holds an object.
    pub(super) fn expr_kind(&self, e: &Expr) -> Option<String> {
        if let Expr::Path(path) = e {
            // a `let` text is a value, not an object
            if path.parts.len() == 1 && self.local_kind(&path.parts[0].text).as_deref() == Some(TEXT_KIND) {
                return None;
            }
            // A bare fn name (slice 1): its declared fn type, so `let g = double`
            // declares an fn-typed local that can be called through.
            let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
            if self.user_fn(&parts).is_some() && self.inline_key(&parts).is_none() {
                if let Some(text) = self.fn_type_text_of(&parts) {
                    return Some(text);
                }
            }
        }
        let path = match e {
            Expr::Path(path) => path,
            Expr::Call(call) | Expr::Wait { call, .. } => return self.call_kind(call),
            Expr::Start { .. } | Expr::After { .. } => return Some("flow".to_owned()),
            Expr::Index { list, .. } => {
                if let [name] = list.parts.as_slice() {
                    if let Some(kind) = self.local_kind(&name.text).filter(|kind| is_list_kind(kind)) {
                        return kind.strip_prefix("list:").map(str::to_owned);
                    }
                }
                let key = match list.parts.as_slice() {
                    [name] => Some((self.feature.clone(), name.text.clone())),
                    [feature, name] => Some(self.qualify(&feature.text, &name.text)),
                    _ => None,
                };
                if let Some(kind) = key.and_then(|key| self.list_kinds.get(&key).cloned()) {
                    return Some(kind);
                }
                // `t.crew[i]` with `var troop.crew: list[4] of agent`
                if list.parts.len() >= 2 {
                    let parts: Vec<String> = list.parts.iter().map(|p| p.text.clone()).collect();
                    // `c.items[i]` with a class field `items: list[4] of troop`
                    if let Some((class, index, _)) = self.class_field(&parts, list.span) {
                        let field = &self.classes[&class].fields[index];
                        return field.list.and(field.kind.clone());
                    }
                    let object = self.kind_words(&parts[..parts.len() - 1]);
                    let object_kind = if object.len() == 2 && self.record_ref(&object).is_some() {
                        Some(object[0].clone())
                    } else {
                        object.last().cloned()
                    };
                    if let Some(kind) = object_kind {
                        return self.field_list_kinds.get(&(kind, parts[parts.len() - 1].clone())).cloned();
                    }
                }
                return None;
            }
            _ => return None,
        };
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        if let Some(kind) = self.tuple_path_kind(&parts) {
            return kind;
        }
        if parts.len() >= 2 {
            if let Some((class, index, _)) = self.class_field(&parts, path.span) {
                return self.classes[&class].fields[index].kind.clone();
            }
        }
        if let Some(kind) = self.getter_kind(&parts) {
            return Some(kind);
        }
        match parts.as_slice() {
            [name] if self.local(name).is_some() => self.local_kind(name),
            [name] if self.screens.contains_key(&(self.feature.clone(), name.clone())) => Some("presentation".to_owned()),
            [name] if self.menus.contains_key(&(self.feature.clone(), name.clone())) => Some("menu".to_owned()),
            [name] => self.global_kinds.get(&(self.feature.clone(), name.clone())).cloned(),
            [feature, name] => {
                let key = self.qualify(feature, name);
                if self.screens.contains_key(&key) {
                    return Some("presentation".to_owned());
                }
                if self.menus.contains_key(&key) {
                    return Some("menu".to_owned());
                }
                if let Some(kind) = self.global_kinds.get(&key) {
                    return Some(kind.clone());
                }
                self.record_ref(&parts).is_some().then(|| feature.clone())
            }
            _ => None,
        }
    }

    /// The kind of object a kit getter gives, read from its word: `agent.troop_id` gives a `troop`, `x.<kind>_no` a
    /// `<kind>` (the kit names an id after its kind). `None` for a number.
    pub(super) fn getter_kind(&self, parts: &[String]) -> Option<String> {
        if parts.len() < 2 || (parts.len() == 2 && self.record_ref(parts).is_some()) {
            return None;
        }
        let word = parts.last()?;
        let kind = word.strip_suffix("_id").or_else(|| word.strip_suffix("_no"))?;
        if !self.is_kind(kind) {
            return None;
        }
        let hit = self.find_property(parts, None)?;
        let prop = &self.data.properties[hit.prop];
        (prop.kit && !prop.get.is_empty() && !prop.vector).then(|| kind.to_owned())
    }

    /// Up to three kit words close to the one written, each with what it does (the kit's Turkish note from
    /// `kit-meta/aciklama`), for an "unknown" message: the same word on this kind, or a word spelled nearly alike.
    pub(super) fn suggest(&self, parts: &[String]) -> String {
        let Some(word) = parts.last() else { return String::new() };
        let kinds = self.kind_words(&parts[..parts.len() - 1]);
        let kind = kinds.last().cloned().unwrap_or_default();
        let mut scored: Vec<(usize, &Property)> = Vec::new();
        for prop in &self.data.properties {
            let head = prop.path.split('(').next().unwrap_or(&prop.path);
            let Some((subject, name)) = head.rsplit_once('.') else { continue };
            let distance = edit_distance(word, name);
            let close = distance <= (word.len() / 3).max(1) || (word.len() >= 4 && name.contains(word.as_str()));
            if !close {
                continue;
            }
            let same_kind = subject.rsplit('.').next() == Some(kind.as_str());
            scored.push((distance + if same_kind { 0 } else { 3 }, prop));
        }
        scored.sort_by_key(|(score, prop)| (*score, prop.path.clone()));
        scored.dedup_by(|a, b| a.1.path == b.1.path);
        let lines: Vec<String> = scored
            .iter()
            .take(3)
            .map(|(_, prop)| {
                let native = prop
                    .get
                    .iter()
                    .chain(&prop.set)
                    .chain(&prop.run)
                    .chain(&prop.cond)
                    .find(|step| step.op != "set_fixed_point_multiplier")
                    .map(|step| step.op.as_str());
                match native.and_then(kit::op_note) {
                    Some(note) => format!("\n  did you mean `{}`? ({note})", prop.path),
                    None => format!("\n  did you mean `{}`?", prop.path),
                }
            })
            .collect();
        lines.concat()
    }

    /// The object path as kind words for matching the vocabulary: a local holding an object stands for its kind
    /// (`a` of `for a in agent` → `agent`), so `a.hit_points` finds `agent.hit_points`.
    pub(super) fn kind_words(&self, object: &[String]) -> Vec<String> {
        if let [name] = object {
            if let Some(local) = self.locals.iter().rev().find_map(|scope| scope.get(name)) {
                return match &local.kind {
                    Some(kind) => vec![kind.clone()],
                    // the word it was written with names the kind (`let agent = …`), also where a flow renamed it
                    None => vec![flow_names::written(name)],
                };
            }
            if let Some(kind) = self.global_kinds.get(&(self.feature.clone(), name.clone())) {
                return vec![kind.clone()];
            }
            if self.screens.contains_key(&(self.feature.clone(), name.clone())) {
                return vec!["presentation".to_owned()];
            }
            if self.menus.contains_key(&(self.feature.clone(), name.clone())) {
                return vec!["menu".to_owned()];
            }
        }
        if let [feature, name] = object {
            let key = self.qualify(feature, name);
            if let Some(kind) = self.global_kinds.get(&key) {
                return vec![kind.clone()];
            }
            if self.screens.contains_key(&key) {
                return vec!["presentation".to_owned()];
            }
            if self.menus.contains_key(&key) {
                return vec!["menu".to_owned()];
            }
        }
        // A kit thing (`troop.player`) is an object of its kind: `troop.player.mark` is the troop field `mark`.
        if object.len() == 2 && self.record_ref(object).is_some() {
            return vec![object[0].clone()];
        }
        // A getter that gives an object (`a.troop_id`): `a.troop_id.name` is the troop's name.
        if let Some(kind) = self.getter_kind(object) {
            return vec![kind];
        }
        object.to_vec()
    }

    /// The field a path names: `(kind, slot, range)`. The last part is the field name and its kind must end
    /// the object, so `player.agent.stamina` is the stamina of the player's agent.
    pub(super) fn field_target(&self, parts: &[String]) -> Option<(String, i64, Option<(i64, i64)>)> {
        let last = parts.last()?;
        let object = &self.kind_words(&parts[..parts.len() - 1]);
        let mut found = None;
        for ((kind, name), field) in &self.fields {
            if name != last || !object.last().is_some_and(|tail| tail == kind) {
                continue;
            }
            if found.is_some() {
                return None; // two kinds declare this name
            }
            found = Some((kind.clone(), field.slot, field.range));
        }
        found
    }
}
