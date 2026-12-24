//! The modder's own fields (`place.warehouse`, `place.stock[2]`) and the mod's own lists (`prices[i]`): slots whose
//! numbers were given before (`uw_decomp::fields`). A line that names one is turned into the same line with
//! `x.slots[n]` before it is compiled, so everything a slot can do they can.
//!
//! A slot nobody has set is 0, and 0 is a thing of the game too (the player is troop 0). So a field that holds a
//! thing keeps its number plus one: 0 is empty, and reads as -1, which is `none`.

use std::collections::HashSet;

use std::borrow::Cow;

use super::super::words::{space_of_kind, type_meant};
use super::super::Native;
use super::real::{into_real, is_real, Of};
use super::{uw_nearest, Block, Cond, Expr, Kind, Res, Role};
use crate::pascal::{camel, fields::Told};

/// A mod's own lists are kept on the player, the one troop every mod and every saved game has.
const HOLDER: (&str, i64) = ("troop", 0);

/// So many places one list can have.
const LONGEST: i64 = 10_000;

/// What a field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Is {
    Number,
    /// a number with a fraction, in thousandths
    Real,
    /// yes or no
    Flag,
    /// a `troop`, a `party` …
    Thing(String),
    /// a text: the name of a troop of its own, the one text a saved game keeps
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// whose it is (`party`); `None` for the mod's own
    pub of: Option<String>,
    pub name: String,
    pub is: Is,
    /// a list's first and last place
    pub bounds: Option<(i64, i64)>,
    /// the slot of its value, or of its first one
    pub slot: i64,
}

impl Field {
    /// Whose slots it is one of.
    pub fn space(&self) -> &str {
        let of = self.of.as_deref().unwrap_or(HOLDER.0);
        space_of_kind(of).unwrap_or(of)
    }

    pub fn is_word(&self) -> &str {
        match &self.is {
            Is::Number => "integer",
            Is::Real => "real",
            Is::Flag => "boolean",
            Is::Text => "text",
            Is::Thing(kind) => kind,
        }
    }

    /// `array[1..5] of integer, kept on the party`
    pub fn said(&self) -> String {
        let list = self.bounds.map_or(String::new(), |(low, high)| format!("array[{low}..{high}] of "));
        let of = self.of.as_ref().map_or("the mod's own".to_owned(), |of| format!("yours, kept on the {of}"));
        format!("{list}{}, {of}", camel(self.is_word(), matches!(self.is, Is::Thing(_))))
    }

    fn slots(&self) -> std::ops::RangeInclusive<i64> {
        self.slot..=self.slot + self.bounds.map_or(0, |(low, high)| high - low)
    }
}

impl Native<'_> {
    /// What the modder told, checked; its slot is still to be given. That it is told twice is not looked at.
    pub fn field_told(&self, told: &Told) -> Result<Field, String> {
        let shown = camel(&told.name, false);
        let of = match &told.of {
            None => None,
            Some(of) => {
                let kind = type_meant(of);
                if !self.words.is_head(kind) || space_of_kind(kind).is_none() {
                    return Err(format!("a `{}` cannot be given fields; these can: Troop, Party (and Town, Castle, Village), Faction, Item, Quest, Scene, PartyTemplate, Agent", camel(of, true)));
                }
                Some(kind.to_owned())
            }
        };
        match &of {
            Some(kind) => {
                let word = self.words.all().any(|word| word.word == told.name && word.has_object() && word.subject == *kind);
                let slot = self.words.slot(Some(kind), &told.name).is_some_and(|(space, _)| Some(&*space) == space_of_kind(kind));
                if word || slot || told.name == "slots" {
                    return Err(format!("a {kind} of the game already has `.{shown}`; pick another name"));
                }
            }
            None if self.is_the_games(&told.name) || self.constant(&told.name).is_some() => {
                return Err(format!("`{shown}` already means something in the game; pick another name"));
            }
            None if self.game_calls(&told.name) => {
                return Err(format!("the game's own code uses `{shown}` for something of its own; pick another name: `{}`", camel(&format!("my_{}", told.name), false)));
            }
            None => {}
        }
        let is = match told.is.as_str() {
            "integer" | "number" => Is::Number,
            "real" => Is::Real,
            "boolean" => Is::Flag,
            "text" | "string" if told.of.is_none() && told.bounds.is_none() => Is::Text,
            "text" | "string" => return Err(format!("`{shown}` cannot hold texts: a saved game keeps a text only in a variable of the whole mod, `var {shown}: text;`")),
            "position" | "pos" => {
                return Err(format!("`{shown}` cannot hold a {}: a saved game keeps whole numbers, yes or no (`boolean`), and things (`Troop`, `Town` …)", told.is));
            }
            word => match type_meant(word) {
                kind if self.words.is_head(kind) && (super::is_called(kind) || self.words.heads.contains_key(kind) || space_of_kind(kind).is_some()) => Is::Thing(kind.to_owned()),
                _ => return Err(format!("nothing is a `{}`; a field is an integer, a boolean, a Troop, a Town, a Faction, an Item …", camel(word, true))),
            },
        };
        let bounds = match &told.bounds {
            None => None,
            Some((low, high)) => {
                let number = |said: &String| match said.parse::<i64>().ok().or_else(|| if let Some(super::Arg::Int(n)) = self.constant(said).filter(|_| !self.is_real_constant(said)) { Some(n) } else { None }) {
                    Some(n) if n.abs() <= 1_000_000 => Ok(n),
                    _ => Err(format!("`{}` is no whole number a list can begin or end with", camel(said, false))),
                };
                let (low, high) = (number(low)?, number(high)?);
                if high < low {
                    return Err(format!("`{shown}` ends before it begins: array[{low}..{high}]"));
                }
                if high - low >= LONGEST {
                    return Err(format!("`{shown}` is too long: a list has {LONGEST} places at most"));
                }
                Some((low, high))
            }
        };
        Ok(Field { of, name: told.name.clone(), is, bounds, slot: 0 })
    }

    pub fn add_field(&mut self, field: Field) {
        if !self.fields.contains(&field) {
            self.fields.push(field);
        }
    }

    /// The modder's own fields of a kind of thing (of any, when it is not known).
    pub fn own_fields<'s>(&'s self, kind: Option<&'s str>) -> impl Iterator<Item = &'s Field> {
        let space = kind.map(|kind| space_of_kind(type_meant(kind)));
        self.fields.iter().filter(move |field| field.of.is_some() && space.is_none_or(|space| space == Some(field.space())))
    }

    /// The mod's own variables and lists.
    pub fn own_lists(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|field| field.of.is_none())
    }

    /// Does the game's code call a variable of its own this, as it is written here?
    pub fn game_calls(&self, name: &str) -> bool {
        fn all(value: &serde_json::Value, out: &mut HashSet<String>) {
            match value {
                serde_json::Value::String(text) => {
                    let Some(local) = text.strip_prefix(':') else { return };
                    for name in [Some(local), local.strip_suffix("_no").or(local.strip_suffix("_id"))].into_iter().flatten() {
                        if !out.contains(name) {
                            out.insert(name.to_owned());
                        }
                    }
                }
                serde_json::Value::Array(items) => items.iter().for_each(|item| all(item, out)),
                serde_json::Value::Object(map) => map.values().for_each(|item| all(item, out)),
                _ => {}
            }
        }
        let calls = self.game_calls.get_or_init(|| {
            let mut out = HashSet::new();
            self.atlas.tables.values().flat_map(|table| &table.entries).for_each(|entry| all(&entry.value, &mut out));
            out
        });
        calls.contains(name)
    }

    /// Takes the modder's fields and variables out, to give them anew.
    pub fn take_fields(&mut self) -> Vec<Field> {
        std::mem::take(&mut self.fields)
    }
}

/// The troop whose name a text of the mod is.
pub fn text_holder(name: &str) -> String {
    format!("uw_text_{}", crate::pascal::names::as_said(name))
}

/// `x + 1`: a thing as a field keeps it.
fn kept(value: Expr) -> Expr {
    match value {
        Expr::Int(n) => Expr::Int(n + 1),
        // it was just read from one
        Expr::Call(callee, mut args) if matches!(args.as_slice(), [(None, Expr::Bin("-", cell, one))] if matches!((&**cell, &**one), (Expr::Slot(..), Expr::Int(1)))) => {
            match args.remove(0).1 {
                Expr::Bin(_, cell, _) => *cell,
                _ => Expr::Call(callee, args),
            }
        }
        other => Expr::Bin("+", Box::new(other), Box::new(Expr::Int(1))),
    }
}

impl<'n> Block<'n, '_> {
    /// Is there nothing of the modder's in what is read here?
    fn plain(&self) -> bool {
        self.native.fields.is_empty() && self.native.marks.is_none()
    }

    fn answers_alone(&self, name: &str) -> bool {
        self.strict() && !self.is_local(name) && self.native.needs(name) == Some(0) && self.name(name).is_err()
    }

    /// `someone.heal(5)` is `Heal(someone, 5)`: a procedure or function whose first value is such a thing is said after
    /// it, and `letter.start(giver)` is `StartQuest(letter, giver)`. What the game's own words mean stays theirs.
    fn as_script(&self, object: &Expr, word: &str, args: &[(Option<String>, Expr)]) -> Option<Expr> {
        let native = self.native;
        if !self.strict() {
            return None;
        }
        if let Expr::Name(head) = object
            && !self.is_set(head)
            && (matches!(head.as_str(), "script" | "global" | "local") || native.words.is_head(head))
        {
            return None;
        }
        let kind = self.kind(object);
        let fits = |name: &str| {
            let params = native.script_params(name)?;
            let count = args.len() + 1;
            let key = name.to_lowercase();
            if !(native.needs(name)?..=params.len()).contains(&count) && !native.calls.get(&key).is_some_and(|known| known.contains(&count)) {
                return None;
            }
            let told = native.script_kinds.get(&key).and_then(|kinds| kinds.first()?.as_deref());
            let first = told.or_else(|| super::kind_of_name(params.first()?)).map(type_meant)?;
            kind.as_deref().is_none_or(|kind| type_meant(kind) == first).then(|| name.to_owned())
        };
        let script = fits(word)
            .or_else(|| fits(&format!("{word}_{}", kind.as_deref()?)))
            .or_else(|| native.scripts.keys().find(|script| super::super::text_answer(script).is_some_and(|(name, _)| name == word) && native.text_of(script).is_some()).and_then(|script| fits(script)))?;
        let of_the_game = [Role::Run, Role::Get].into_iter().any(|role| self.member_there(kind.as_deref(), word, role, args.len()).is_ok());
        if of_the_game {
            return None;
        }
        let args = std::iter::once((None, object.clone())).chain(args.iter().cloned()).collect();
        Some(Expr::Call(Box::new(Expr::Name(script)), args))
    }

    /// A call of a procedure with all it is given; `first`: whose it is, before the dot.
    fn whole_call(&self, call: Expr, first: Option<&Expr>, said: &[(Option<String>, Expr)]) -> Res<Expr> {
        let Expr::Call(callee, args) = call else { return Ok(call) };
        let script = match &*callee {
            Expr::Name(name) if self.native.atlas.op(name).is_none() => name,
            Expr::Dot(head, name) if super::is_script_head(head) => name,
            _ => return Ok(Expr::Call(callee, args)),
        };
        let said: Vec<&Expr> = first.into_iter().chain(said.iter().map(|(_, arg)| arg)).collect();
        let args = self.all_given(script, &said, args)?;
        Ok(Expr::Call(callee, args))
    }

    /// The kind of thing a field, or a place of a list, holds.
    pub(super) fn field_of(&self, expr: &Expr) -> Res<Option<String>> {
        let list = if let Expr::Slot(list, _) = expr { list } else { expr };
        Ok(if matches!(list, Expr::Name(_) | Expr::Dot(..)) { self.whose(list)? } else { None }.map(|(_, field)| field.is_word().to_owned()))
    }

    /// `value`, of which `now` is what the block knows, on its way into `place`.
    fn into_place(&self, place: &Expr, value: &Expr, now: Expr) -> Res<Expr> {
        let kind = match place {
            Expr::Name(name) if name == "reg0" => self.returning.clone().filter(|kind| super::is_called(kind)),
            place => self.runs(place)?,
        };
        match kind {
            Some(kind) => self.wanted(&kind, value, now),
            None => Ok(now),
        }
    }

    /// A value with what is the modder's own in it as slots.
    pub(super) fn own_value<'e>(&self, expr: &'e Expr) -> Res<Cow<'e, Expr>> {
        if self.plain() { Ok(Cow::Borrowed(expr)) } else { self.value(expr).map(Cow::Owned) }
    }

    /// What a line runs; `Pay;` of a procedure that takes something says what is missing.
    fn run_value(&self, expr: &Expr) -> Res<Expr> {
        if let Some(script) = self.names_script(expr).filter(|script| self.native.needs(script).is_some_and(|needs| needs > 0)) {
            self.fits(&script, self.native.script_params(&script).unwrap_or(&[]), &[])?;
        }
        // `deed;`: what a variable holds is run by its name
        let held = self.held(expr);
        if let Expr::Name(_) = expr
            && let Some(kind) = self.runs(&held)?
        {
            return self.through(&kind, &held, self.value(&held)?, Vec::new());
        }
        self.value(expr)
    }

    /// `currentTown(1)`, where the mod's own `currentTown` holds a procedure and the game has one of that name too.
    fn held<'e>(&self, callee: &'e Expr) -> Cow<'e, Expr> {
        if let Expr::Name(name) = callee {
            let own = Expr::Name(format!("{name}{}", crate::pascal::names::OWN));
            if matches!(self.runs(&own), Ok(Some(_))) {
                return Cow::Owned(own);
            }
        }
        Cow::Borrowed(callee)
    }

    pub(super) fn own_cond<'e>(&self, cond: &'e Cond) -> Res<Cow<'e, Cond>> {
        if self.plain() { Ok(Cow::Borrowed(cond)) } else { self.asked(cond).map(Cow::Owned) }
    }

    pub(super) fn own_line<'e>(&self, line: &'e Kind) -> Res<Cow<'e, Kind>> {
        if self.plain() {
            return Ok(Cow::Borrowed(line));
        }
        Ok(Cow::Owned(match line {
            Kind::Set(place, value) => match self.cell(place)? {
                Some((cell, field)) => {
                    let mut value = self.into_place(place, value, self.value(value)?)?;
                    if !super::is_called(field.is_word()) {
                        self.field_takes(field, &value)?;
                    }
                    if field.is == Is::Text {
                        value = self.in_a_text(value);
                    }
                    self.no_fraction(field, &value)?;
                    Kind::Set(cell, match field.is {
                        Is::Thing(_) => kept(self.number(value)),
                        Is::Real => into_real(value),
                        _ => value,
                    })
                }
                None => Kind::Set(self.place_of(place)?, self.into_place(place, value, self.value(value)?)?),
            },
            Kind::Change(sign, place, value) => match self.cell(place)? {
                Some((cell, Field { is: Is::Real, .. })) => Kind::Set(cell.clone(), into_real(Expr::Bin(if *sign == "/" { "/~" } else { sign }, Box::new(is_real(cell)), Box::new(self.value(value)?)))),
                Some((_, field)) if field.is != Is::Number => return Err(format!("`{}` holds a {}, and only a number can be changed like this", camel(&field.name, false), field.is_word())),
                Some((cell, _)) => Kind::Change(sign, cell, self.value(value)?),
                None => Kind::Change(sign, self.place_of(place)?, self.value(value)?),
            },
            Kind::Run(expr) => Kind::Run(self.run_value(expr)?),
            Kind::Ask(expr) => Kind::Ask(self.run_value(expr)?),
            Kind::Return(expr) => Kind::Return(self.into_place(&Expr::Name("reg0".to_owned()), expr, self.value(expr)?)?),
            Kind::Require(cond) => Kind::Require(self.asked(cond)?),
            Kind::Var(names) => {
                if let Some((name, _)) = names.iter().find(|(name, _)| self.native.own_lists().any(|field| field.name == *name)) {
                    return Err(format!("`{}` is a variable of the whole mod already; pick another name", camel(name, false)));
                }
                return Ok(Cow::Borrowed(line));
            }
            Kind::Params(_) | Kind::Arms(_) | Kind::For { .. } | Kind::Continue => return Ok(Cow::Borrowed(line)),
        }))
    }

    /// What the word people try first is called here.
    fn first_tried(kind: &str, word: &str) -> Option<String> {
        let other = match (kind, word) {
            ("item", "price" | "cost") => Some("value"),
            ("item", "weight") => Some("kilos"),
            ("item", "damage") => Some("swingDamage` and `thrustDamage"),
            ("item", "armor" | "armour") => Some("bodyArmor`, `headArmor` and `legArmor"),
            ("troop", "items" | "equipment" | "gear") => Some("inventory"),
            ("troop", "talk" | "speak" | "conversation" | "start_conversation" | "start_talk") => {
                return Some("; to talk on the map it is `Ymira.startMapConversation`, in a fight or a scene `mission.startConversation(Ymira)`".to_owned());
            }
            ("presentation" | "mission_template" | "mission", "open" | "show" | "run" | "begin") => return Some("; it is opened with `.start`".to_owned()),
            ("menu", "open" | "show" | "start" | "run") => return Some("; it is opened with `.jump`".to_owned()),
            ("faction", "set_relation" | "relation_with") => return Some("; how two of them stand is set with `game.relation(Swadia, Nords, -50)`".to_owned()),
            ("party", "scene") => return Some("; a village's fields are its `exterior`, the streets of a town its `center`".to_owned()),
            ("party", "nearest_town" | "closest_town" | "nearest_center" | "closest_center" | "nearest_village") => {
                return Some("; the nearest town, castle or village is `GetClosestCenter(MainParty)`".to_owned());
            }
            ("party", "prisoners" | "prisoner_count") => return Some("; how many it has is `numPrisoners`, and `PartyRemoveAllPrisoners(…)` lets them all go".to_owned()),
            ("party", "count" | "troop_count" | "men") => return Some("; how many are in it is `size`".to_owned()),
            ("troop", "upgrade" | "upgrades" | "upgrade1" | "upgrade2" | "upgrades_to") => Some("upgrade_1` and `upgrade_2"),
            _ => None,
        };
        other.map(|other| format!("; on its card it is `{other}`"))
    }

    /// `; you can give it one: …`, when nothing of that name is there.
    pub(super) fn give_it(&self, kind: Option<&str>, word: &str, role: Role, given: usize) -> String {
        if let Some(tried) = kind.filter(|_| self.native.atlas.speaks()).and_then(|kind| Self::first_tried(kind, word)) {
            return tried;
        }
        let Some(kind) = kind.filter(|kind| given == 0 && role != Role::Run && self.native.atlas.speaks() && space_of_kind(kind).is_some()) else { return String::new() };
        if let Some(near) = uw_nearest(word, self.native.own_fields(Some(kind)).map(|field| field.name.as_str())) {
            return format!("; did you mean your own `.{}`?", camel(near, false));
        }
        // `Player.honor` is `playerHonor`
        let of_the_player = format!("player_{word}");
        if kind == "troop" && self.native.atlas.global(&of_the_player).is_some() {
            return format!("; the player's is `{}`", camel(&of_the_player, false));
        }
        // `Player.agent` is `game.playerAgentNo`
        if kind == "troop" && self.native.words.plain_words("game").any(|other| other == format!("player_{word}_no")) {
            return format!("; the player's is `game.{}`", camel(&format!("player_{word}_no"), false));
        }
        format!("; to give it one of your own: `record {}; {}: integer; end;`", camel(kind, true), camel(word, false))
    }

    /// The object and the field `x.stock` or `prices` names, if it is the modder's.
    fn whose(&self, expr: &Expr) -> Res<Option<(Expr, &'n Field)>> {
        let native = self.native;
        match expr {
            Expr::Name(name) => Ok(native.own_lists().find(|field| field.name == *name).map(|field| (Expr::Int(HOLDER.1), field))),
            Expr::Dot(object, word) => {
                let named = || native.fields.iter().filter(|field| field.of.is_some() && field.name == *word);
                if named().next().is_none() || matches!(&**object, Expr::Name(head) if matches!(head.as_str(), "global" | "local") || native.words.plain_word(head, word, Role::Get, 0).is_some()) {
                    return Ok(None);
                }
                if let Expr::Name(head) = &**object
                    && !self.is_set(head)
                    && native.words.heads.contains_key(head)
                {
                    // `item.bread`: a thing of the game
                    return Ok(None);
                }
                let object = self.value(object)?;
                let field = match self.kind(&object) {
                    Some(kind) => named().find(|field| space_of_kind(&kind) == Some(field.space())),
                    None => {
                        let mut all = named();
                        let first = all.next();
                        if let (Some(first), Some(other)) = (first, all.next()) {
                            let word = camel(word, false);
                            return Err(format!("`.{word}` could be a {}'s or a {}'s; say what it is: `var x: {};`", first.space(), other.space(), camel(first.space(), true)));
                        }
                        first
                    }
                };
                Ok(field.map(|field| (object, field)))
            }
            _ => Ok(None),
        }
    }

    /// The slot a field, or a place of a list, is.
    fn cell(&self, expr: &Expr) -> Res<Option<(Expr, &'n Field)>> {
        let (found, at) = match expr {
            Expr::Slot(list, at) => (self.whose(list)?, Some(&**at)),
            Expr::Name(_) | Expr::Dot(..) => (self.whose(expr)?, None),
            _ => return Ok(None),
        };
        let Some((object, field)) = found else { return Ok(None) };
        if field.is == Is::Text {
            if at.is_some() {
                return Err(format!("`{}` is one text, not a list", camel(&field.name, false)));
            }
            let troop = Expr::Dot(Box::new(Expr::Name("troop".into())), text_holder(&field.name));
            return Ok(Some((Expr::Dot(Box::new(troop), "name".into()), field)));
        }
        let shown = camel(&field.name, false);
        let slot = match (field.bounds, at) {
            (None, None) => Expr::Int(field.slot),
            (None, Some(_)) => return Err(format!("`{shown}` is one value, not a list")),
            (Some((low, _)), None) => return Err(format!("`{shown}` is a list; say which one of it: `{shown}[{low}]`")),
            (Some((low, high)), Some(at)) => {
                let at = self.value(at)?;
                match self.value_of(&at) {
                    Some(n) if n < super::REG0 && !(low..=high).contains(&n) => return Err(format!("`{shown}` has no {n}: it goes from {low} to {high}")),
                    Some(n) if n < super::REG0 => Expr::Int(field.slot + n - low),
                    // always a sum of its own, so that two mods can be put together (`uw_decomp::fields::apart`)
                    _ => Expr::Bin("+", Box::new(at), Box::new(Expr::Int(field.slot - low))),
                }
            }
        };
        let kind = field.of.as_deref().unwrap_or(HOLDER.0).to_owned();
        let object = Expr::Call(Box::new(Expr::Name(kind)), vec![(None, object)]);
        Ok(Some((Expr::Slot(Box::new(object), Box::new(slot)), field)))
    }

    /// `message(Praven.name)` is `message('{Praven.name}')`: the game takes a text of a thing only from inside another.
    fn in_a_text(&self, value: Expr) -> Expr {
        fn written(expr: &Expr) -> Option<String> {
            match expr {
                Expr::Name(name) => Some(name.clone()),
                Expr::Int(n) => Some(n.to_string()),
                Expr::Dot(object, word) => Some(format!("{}.{word}", written(object)?)),
                Expr::Call(callee, args) => {
                    let args: Option<Vec<_>> = args.iter().map(|(label, arg)| label.is_none().then(|| written(arg)).flatten()).collect();
                    Some(format!("{}({})", written(callee)?, args?.join(", ")))
                }
                _ => None,
            }
        }
        if !self.strict() || !matches!(value, Expr::Dot(..) | Expr::Call(..)) || !self.is_text(&value) {
            return value;
        }
        written(&value).map_or(value, |inside| Expr::Text(format!("{{{inside}}}")))
    }

    fn value(&self, expr: &Expr) -> Res<Expr> {
        if let Some((cell, field)) = self.cell(expr)? {
            return Ok(match &field.is {
                Is::Thing(kind) => {
                    let value = Expr::Bin("-", Box::new(cell), Box::new(Expr::Int(1)));
                    Expr::Call(Box::new(Expr::Name(kind.clone())), vec![(None, value)])
                }
                Is::Real => is_real(cell),
                _ => cell,
            });
        }
        if let Some(value) = self.of_a_range(expr)? {
            return Ok(value);
        }
        let boxed = |expr: &Expr| self.value(expr).map(Box::new);
        Ok(match expr {
            Expr::Dot(..) => match self.place_of(expr)? {
                Expr::Dot(object, word) => match (self.as_script(&object, &word, &[]), expr) {
                    (Some(call), Expr::Dot(first, _)) => self.whole_call(call, Some(first), &[])?,
                    _ => Expr::Dot(object, word),
                },
                other => other,
            },
            Expr::Slot(..) => self.place_of(expr)?,
            Expr::Call(callee, said) => {
                let args = said;
                let args: Vec<_> = args.iter().map(|(name, arg)| Ok((name.clone(), self.in_a_text(self.value(arg)?)))).collect::<Res<_>>()?;
                let held = self.held(callee);
                if let Some(kind) = matches!(&*held, Expr::Name(_) | Expr::Dot(..) | Expr::Slot(..)).then(|| self.runs(&held)).transpose()?.flatten() {
                    return self.through(&kind, &held, self.value(&held)?, args);
                }
                let callee = match &**callee {
                    Expr::Dot(first, word) => {
                        let object = boxed(first)?;
                        if let Some(call) = self.as_script(&object, word, &args) {
                            return self.whole_call(call, Some(first), said);
                        }
                        Expr::Dot(object, word.clone())
                    }
                    // Pascal's own: `Random(6)` is 0 to 5, `RandomRange(2, 5)` is 2 to 4
                    Expr::Name(name) if matches!((name.as_str(), args.as_slice()), ("random", [(None, _)]) | ("random_range", [(None, _), (None, _)])) && self.native.script_params(name).is_none() => {
                        let from = (args.len() == 1).then_some((None, Expr::Int(0)));
                        let args = from.into_iter().chain(args).collect();
                        return Ok(Expr::Call(Box::new(Expr::Dot(Box::new(Expr::Name("math".into())), "random_in_range".into())), args));
                    }
                    other => other.clone(),
                };
                self.whole_call(Expr::Call(Box::new(callee), args), None, said)?
            }
            Expr::Bin(sign, a, b) => Expr::Bin(sign, boxed(a)?, boxed(b)?),
            Expr::Range(a, b) => Expr::Range(boxed(a)?, boxed(b)?),
            Expr::List(items) => Expr::List(items.iter().map(|item| self.value(item)).collect::<Res<_>>()?),
            // a function that takes nothing is asked by its name
            Expr::Name(name) if self.answers_alone(name) => self.whole_call(Expr::Call(Box::new(expr.clone()), Vec::new()), None, &[])?,
            // and one that takes something is itself the value: `judge := ByWealth`
            Expr::Name(_) if let Some(script) = self.names_script(expr) => Expr::Dot(Box::new(Expr::Name("script".to_owned())), script),
            Expr::Int(_) | Expr::Real(_) | Expr::Text(_) | Expr::Name(_) => expr.clone(),
        })
    }

    /// `towns.count`, `towns[0]` and `Random(towns)` of the things the game has in a row.
    fn of_a_range(&self, expr: &Expr) -> Res<Option<Expr>> {
        let row = |expr: &Expr| match expr {
            Expr::Name(stem) if self.native.atlas.speaks() && self.native.ranges.contains(stem) && !self.is_set(stem) => {
                let side = |side: &str| Expr::Name(format!("{stem}_{side}"));
                let kind = self.kind_of_value(&self.range(stem)[0]);
                Some((side("begin"), side("end"), kind))
            }
            _ => None,
        };
        let of = |kind: Option<String>, value: Expr| match kind {
            Some(kind) => Expr::Call(Box::new(Expr::Name(kind)), vec![(None, value)]),
            None => value,
        };
        Ok(match expr {
            Expr::Dot(list, word) if word == "count" => row(list).map(|(begin, end, _)| Expr::Bin("-", Box::new(end), Box::new(begin))),
            Expr::Slot(list, at) => match row(list) {
                Some((begin, _, kind)) => Some(of(kind, Expr::Bin("+", Box::new(begin), Box::new(self.value(at)?)))),
                None => None,
            },
            Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == "random" && self.native.script_params(name).is_none()) => match args.as_slice() {
                [(None, list)] => row(list).map(|(begin, end, kind)| {
                    let random = Expr::Dot(Box::new(Expr::Name("math".into())), "random_in_range".into());
                    of(kind, Expr::Call(Box::new(random), vec![(None, begin), (None, end)]))
                }),
                _ => None,
            },
            _ => None,
        })
    }

    /// Something of the game's, which may stand on something of the modder's: `place.keeper.renown`.
    fn place_of(&self, expr: &Expr) -> Res<Expr> {
        Ok(match expr {
            Expr::Dot(object, word) => Expr::Dot(Box::new(self.value(object)?), word.clone()),
            Expr::Slot(object, at) => {
                let (object, at) = (self.value(object)?, self.value(at)?);
                if let (Some(kind), Some(n)) = (self.kind(&object), self.value_of(&at))
                    && let Some(field) = self.native.fields.iter().find(|field| space_of_kind(&kind) == Some(field.space()) && field.slots().contains(&n))
                {
                    return Err(format!("slot {n} of a {kind} is where your own `{}` is kept; take another number", camel(&field.name, false)));
                }
                Expr::Slot(Box::new(object), Box::new(at))
            }
            other => other.clone(),
        })
    }

    /// `game.keyIsDown(key.leftShift)`, `key.held(key.leftShift)`: a key of the keyboard is asked `key.leftShift.isDown`.
    /// `game.keyIsDown` is about what the player has bound (`gameKey.leave`), and would ask for another key.
    fn key_asked(expr: &Expr) -> Option<Expr> {
        let Expr::Call(callee, args) = expr else { return None };
        let [(None, key)] = args.as_slice() else { return None };
        let word = match &**callee {
            Expr::Name(name) => name.strip_prefix("key.")?,
            Expr::Dot(head, word) if matches!(&**head, Expr::Name(head) if head == "game" || head == "key") => word,
            _ => return None,
        };
        let word = match word {
            "key_is_down" | "is_down" | "held" | "down" => "is_down",
            "key_clicked" | "clicked" | "pressed" => "clicked",
            _ => return None,
        };
        matches!(key, Expr::Name(name) if name.starts_with("key.")).then(|| Expr::Dot(Box::new(key.clone()), word.to_owned()))
    }

    /// Can it only be asked (`Player.hasItem(Beef)`), and gives no value?
    fn only_asked(&self, expr: &Expr) -> bool {
        let (callee, given) = match expr {
            Expr::Call(callee, args) => (&**callee, args.len()),
            other => (other, 0),
        };
        let Expr::Dot(object, word) = callee else { return false };
        let kind = self.kind(object);
        let has = |role: Role| {
            self.member_there(kind.as_deref(), word, role, given).is_ok()
                || kind.as_deref() == Some("troop") && self.native.words.plain_word("player", word, role, given).is_some()
                || matches!(&**object, Expr::Name(head) if self.native.words.plain_word(head, word, role, given).is_some())
        };
        has(Role::Test) && !has(Role::Get)
    }

    fn asked(&self, cond: &Cond) -> Res<Cond> {
        let all = |parts: &[Cond]| parts.iter().map(|part| self.asked(part)).collect::<Res<Vec<_>>>();
        Ok(match cond {
            Cond::And(parts) => Cond::And(all(parts)?),
            Cond::Or(parts) => Cond::Or(all(parts)?),
            Cond::Not(inner) => Cond::Not(Box::new(self.asked(inner)?)),
            Cond::Compare(sign, left, right) => {
                let truth = |value: &Expr| match value {
                    Expr::Name(name) if name == "true" => Some(1),
                    Expr::Name(name) if name == "false" => Some(0),
                    value => self.fold(value),
                };
                // `Player.hasItem(Beef) = false`
                if let (true, Some(n @ 0..=1)) = (matches!(*sign, "==" | "!="), truth(right))
                    && (Self::key_asked(left).is_some() || self.only_asked(left))
                {
                    let test = self.asked(&Cond::Test(left.clone()))?;
                    return Ok(if (n == 1) == (*sign == "==") { test } else { Cond::Not(Box::new(test)) });
                }
                let turned = match *sign {
                    "<" => ">",
                    ">" => "<",
                    "<=" => ">=",
                    ">=" => "<=",
                    same => same,
                };
                for (sign, own, other) in [(*sign, left, right), (turned, right, left)] {
                    if let Some((cell, field)) = self.cell(own)? {
                        let other = self.into_place(own, other, self.value(other)?)?;
                        // `lord >= 0`: is there anybody?
                        let anybody = matches!(sign, ">=" | "<" | ">" | "<=") && matches!(self.fold(&other), Some(-1 | 0));
                        if !anybody && !super::is_called(field.is_word()) {
                            self.field_takes(field, &other)?;
                        }
                        let other = if matches!(field.is, Is::Thing(_)) { kept(self.number(other)) } else { other };
                        return Ok(Cond::Compare(sign, if field.is == Is::Real { is_real(cell) } else { cell }, other));
                    }
                }
                let (left, right) = (self.into_place(right, left, self.value(left)?)?, self.into_place(left, right, self.value(right)?)?);
                let said = |value: &Expr| matches!(value, Expr::Text(_)) || self.is_text(value) || matches!(value, Expr::Name(name) if matches!(self.register(name), Some((super::super::Register::Text, _))));
                if !self.of_game && (said(&left) || said(&right)) {
                    return Err("two texts cannot be compared: the game has no question for that. Keep a number or a thing beside the text and ask about it; on a screen, `choice` gives a number".to_owned());
                }
                Cond::Compare(sign, left, right)
            }
            Cond::In(value, Expr::List(items)) if self.cell(value)?.is_some() => {
                let parts = items.iter().map(|item| self.asked(&Cond::Compare("==", value.clone(), item.clone()))).collect::<Res<Vec<_>>>()?;
                if parts.is_empty() {
                    return Err("nothing can be in an empty list".to_owned());
                }
                Cond::Or(parts)
            }
            Cond::In(value, range) => Cond::In(self.value(value)?, self.value(range)?),
            Cond::Test(expr) if let Some(key) = Self::key_asked(expr) => Cond::Test(key),
            Cond::Test(expr) => match self.cell(expr)? {
                Some((cell, Field { is: Is::Flag, .. })) => Cond::Compare("==", cell, Expr::Int(1)),
                Some((cell, _)) => Cond::Compare("!=", cell, Expr::Int(0)),
                None => match self.value(expr)? {
                    // what a function answers is what is asked; the kit's own `cf_…` scripts fail instead of answering
                    Expr::Call(callee, args) if matches!(&*callee, Expr::Name(name) if super::given::is_run(name) || !name.starts_with("cf_") && self.native.atlas.op(name).is_none() && self.native.script_params(name).is_some()) => {
                        Cond::Compare("!=", Expr::Call(callee, args), Expr::Int(0))
                    }
                    value => Cond::Test(value),
                },
            },
        })
    }

    /// The number a value always has, if it does: `none` is -1.
    fn number(&self, value: Expr) -> Expr {
        match self.fold(&value) {
            Some(n) => Expr::Int(n),
            None => value,
        }
    }

    /// A number with a fraction only goes where one is kept.
    fn no_fraction(&self, field: &Field, value: &Expr) -> Res<()> {
        if self.fractions && field.is != Is::Real && self.real(value, false)?.1 == Of::Real {
            return Err(super::real::too_fine(&format!("`{}`", camel(&field.name, false)), value));
        }
        Ok(())
    }

    /// Can the field hold this? Only what is sure is refused.
    fn field_takes(&self, field: &Field, value: &Expr) -> Res<()> {
        // a variable of a talk is called as the modder wrote it
        let shown = field.name.strip_suffix("_in_talk").and_then(|name| name.strip_suffix(&format!("_{}", field.is_word()))).unwrap_or(&field.name);
        let shown = camel(shown, false);
        let what = match &field.is {
            Is::Thing(kind) => format!("a {kind}"),
            Is::Number | Is::Real => "a number".to_owned(),
            Is::Flag => "`true` or `false`".to_owned(),
            Is::Text => {
                return match self.plainly(value).filter(|got| got != "string") {
                    Some(got) => Err(format!("`{shown}` holds a text, and this is a {got}; write it into one: `'{{…}}'`")),
                    None => Ok(()),
                };
            }
        };
        if matches!(value, Expr::Text(_)) || self.is_text(value) {
            return Err(format!("`{shown}` holds {what}, not a text"));
        }
        let sure = match value {
            Expr::Name(name) => self.told.get(name).cloned(),
            Expr::Dot(object, word) if self.atom_is_plain(object, word) => self.kind(value),
            Expr::Call(callee, args) if args.len() == 1 && matches!(&**callee, Expr::Name(name) if self.native.words.is_head(name) && !self.is_callable(name)) => self.kind(value),
            _ => None,
        };
        match (&field.is, sure) {
            (Is::Thing(_), _) if matches!(value, Expr::Int(n) if *n != -1) => Err(format!("`{shown}` holds {what}, not a number; `none` is no {}", field.is_word())),
            (Is::Thing(kind), Some(sure)) if type_meant(&sure) != kind => Err(format!("`{shown}` holds {what}, and this is a {sure}")),
            (Is::Number | Is::Real | Is::Flag, Some(sure)) => Err(format!("`{shown}` holds {what}, and this is a {sure}")),
            _ => Ok(()),
        }
    }
}
