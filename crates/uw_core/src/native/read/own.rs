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
use super::{uw_nearest, Arg, Block, Cond, Expr, Kind, Res, Role};
use crate::pascal::{camel, fields::{Told, ASTRAY, EMPTY}};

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
    /// a position, packed into one number ([`Block::packed`])
    Place,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// whose it is (`party`); `None` for the mod's own
    pub of: Option<String>,
    pub name: String,
    pub is: Is,
    /// a list's first and last place
    pub bounds: Option<(i64, i64)>,
    /// the same of its other sides: `array[1..8, 1..8]`
    pub across: Vec<(i64, i64)>,
    /// how many there are changes: it has one place more than it holds, for what is on its way
    pub grows: bool,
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
            Is::Place => "position",
            Is::Thing(kind) => kind,
        }
    }

    /// `array[1..5] of integer, kept on the party`
    pub fn said(&self) -> String {
        let list = match self.bounds {
            None => String::new(),
            Some((_, high)) if self.grows => format!("list[{}] of ", high - 1),
            Some(first) => {
                let sides: Vec<String> = std::iter::once(&first).chain(&self.across).map(|(low, high)| format!("{low}..{high}")).collect();
                format!("array[{}] of ", sides.join(", "))
            }
        };
        let of = self.of.as_ref().map_or("the mod's own".to_owned(), |of| format!("yours, kept on the {of}"));
        format!("{list}{}, {of}", camel(self.is_word(), matches!(self.is, Is::Thing(_) | Is::Place)))
    }

    fn slots(&self) -> std::ops::RangeInclusive<i64> {
        self.slot..=self.slot + self.len() - 1
    }

    /// How many slots it takes.
    pub fn len(&self) -> i64 {
        self.bounds.iter().chain(&self.across).map(|(low, high)| high - low + 1).product()
    }

    /// The places of its row of slots, as `fields.lock` has them; a grid's are counted from 0.
    pub fn places(&self) -> Option<(i64, i64)> {
        if self.across.is_empty() { self.bounds } else { Some((0, self.len() - 1)) }
    }

    /// `list of integer`: another shape is another field, as the old values would stand elsewhere.
    pub fn kept_as(&self) -> String {
        match self.bounds {
            None => self.is_word().to_owned(),
            Some(_) if self.grows => format!("growing list of {}", self.is_word()),
            Some(_) if self.across.is_empty() => format!("list of {}", self.is_word()),
            Some((low, _)) => {
                let across: Vec<String> = self.across.iter().map(|(low, high)| format!("{low}..{high}")).collect();
                format!("list from {low} by {} of {}", across.join(" by "), self.is_word())
            }
        }
    }
}

/// Around the number that is a position of the mod, and around a position that becomes one.
pub(super) const PLACE_IN: &str = "uw_place_in";
pub(super) const INTO_PLACE: &str = "uw_into_place";

/// How far a kept position reaches, in centimetres: 2.6 kilometres to each side, 327 metres up and down.
const SIDES: [(&str, i64); 3] = [("x", 1 << 19), ("y", 1 << 19), ("z", 1 << 16)];

/// The middle of all three.
const MIDDLE: i64 = (1 << 18) + (1 << 37) + (1 << 53);

impl Native<'_> {
    /// What the modder told, checked; its slot is still to be given. That it is told twice is not looked at.
    pub fn field_told(&self, told: &Told) -> Result<Field, String> {
        let shown = camel(&told.name, false);
        // `deal.price` is the price of `deal`
        let first = told.name.split('.').next().unwrap_or_default();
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
                let word = self.words.all().any(|word| word.word == first && word.has_object() && word.subject == *kind);
                let slot = self.words.slot(Some(kind), first).is_some_and(|(space, _)| Some(&*space) == space_of_kind(kind));
                if word || slot || first == "slots" {
                    return Err(format!("a {kind} of the game already has `.{shown}`; pick another name"));
                }
            }
            None if self.is_the_games(first) || self.constant(first).is_some() => {
                return Err(format!("`{shown}` already means something in the game; pick another name"));
            }
            None if self.game_calls(first) => {
                return Err(format!("the game's own code uses `{shown}` for something of its own; pick another name: `{}`", camel(&format!("my_{}", told.name), false)));
            }
            None => {}
        }
        let is = match told.is.as_str() {
            "integer" | "number" => Is::Number,
            "real" => Is::Real,
            "boolean" => Is::Flag,
            "text" | "string" if of.as_deref() == Some("agent") => return Err(format!("`{shown}` cannot be a text: too many agents come and go in a battle. Give it to their troop: `record Troop; {shown}: text; end;`")),
            "text" | "string" => Is::Text,
            "position" | "pos" => Is::Place,
            word => match type_meant(word) {
                kind if self.words.is_head(kind) && (super::is_called(kind) || self.words.heads.contains_key(kind) || space_of_kind(kind).is_some()) => Is::Thing(kind.to_owned()),
                _ => return Err(format!("nothing is a `{}`; a field is an integer, a boolean, a Troop, a Town, a Faction, an Item …", camel(word, true))),
            },
        };
        let ends = |(low, high): &(String, String)| -> Result<(i64, i64), String> {
            {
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
                Ok((low, high))
            }
        };
        let mut bounds = told.bounds.as_ref().map(ends).transpose()?;
        if let Some((_, high)) = bounds.as_mut().filter(|_| told.grows) {
            *high += 1;
        }
        let across = told.across.iter().map(ends).collect::<Result<Vec<_>, _>>()?;
        let field = Field { of, name: told.name.clone(), is, bounds, across, grows: told.grows, slot: 0 };
        if field.len() > LONGEST {
            return Err(format!("`{shown}` is too long: it would have {} places, and a list has {LONGEST} at most", field.len()));
        }
        Ok(field)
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
    format!("uw_text_{}", in_one_word(name))
}

/// `words_of_diary` for `diary.words`.
fn in_one_word(name: &str) -> String {
    crate::pascal::names::as_said(name).rsplit('.').collect::<Vec<_>>().join("_of_")
}

/// So many texts the things of one kind can have in one field.
const TEXTS: i64 = 200;

/// The troops whose names are the texts of a list, or of what `of` has. They stand in runs, as a list that grows later
/// gets more of them behind whatever the mod has by then: each run's first, without its number, and how many it has.
pub fn text_runs(of: Option<&str>, name: &str, places: i64) -> Vec<(String, i64)> {
    let whose = of.map_or(String::new(), |of| format!("_of_each_{}", type_meant(of)));
    let places = if of.is_some() { TEXTS } else { places };
    let (mut out, mut from) = (Vec::new(), 0);
    while from < places {
        // 10, 10, 20, 20, 40, 40 …
        let many = 10 << (out.len() / 2);
        out.push((format!("{}{whose}_{}", text_holder(name), out.len() + 1), many));
        from += many;
    }
    out
}

/// How many of [`text_runs`] have a text by now.
pub fn texts_taken(of: Option<&str>, name: &str) -> String {
    let whose = of.map_or(String::new(), |of| format!("_of_each_{}", type_meant(of)));
    format!("uw_taken_{}{whose}", in_one_word(name))
}

/// The value of a place of a list of texts by itself: the number of the troop whose name the text is.
pub(super) const RAW: &str = "uw_holder";
/// That troop, for the text to be read ([`TEXT_AT`]) or given ([`TEXT_TO`]).
pub(super) const TEXT_AT: &str = "uw_text_at";
pub(super) const TEXT_TO: &str = "uw_text_to";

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
        Ok(self.found(expr)?.map(|(_, field, _)| field.is_word().to_owned()))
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
            Kind::Set(place, value) => match self.cell(place, true)? {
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
                        Is::Place => self.into_a_place(value),
                        _ => value,
                    })
                }
                None => Kind::Set(self.place_of(place)?, self.into_place(place, value, self.value(value)?)?),
            },
            Kind::Change(sign, place, value) => match self.cell(place, true)? {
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
            ("troop", "is_female" | "female" | "is_woman" | "is_male" | "sex" | "gender" | "is_man") => return Some("; a woman is one whose `type` is 1: `if Player.type = 1 then …`".to_owned()),
            ("troop", "talk" | "speak" | "conversation" | "start_conversation" | "start_talk") => {
                return Some("; to talk on the map it is `Ymira.startMapConversation`, in a fight or a scene `mission.startConversation(Ymira)`".to_owned());
            }
            ("presentation" | "mission_template" | "mission", "open" | "show" | "run" | "begin") => return Some("; it is opened with `.start`".to_owned()),
            ("menu", "open" | "show" | "start" | "run") => return Some("; it is opened with `.jump`".to_owned()),
            ("party" | "town" | "castle" | "village", "x" | "y" | "coordinates" | "place") => return Some("; where one stands is `position := (5, 7.5);` in its card, and `Wolves.position` in the lines".to_owned()),
            ("faction", "set_relation" | "relation_with") => return Some("; how two of them stand is set with `game.relation(Swadia, Nords, -50)`".to_owned()),
            ("agent", "hp" | "health" | "life") => return Some("; how much life is left is `hitPoints`".to_owned()),
            ("agent", "kill" | "die" | "damage") => return Some("; a blow is `one.hit(who, damage)`, one that kills has more damage than `one.hitPoints`".to_owned()),
            ("agent", "weapon" | "hand") => return Some("; what is in the hand is `wieldedItem(0)`, in the other one `wieldedItem(1)`".to_owned()),
            ("agent", "give" | "give_item" | "add_item") => return Some("; it is `equipItem(Sword)`".to_owned()),
            ("agent", "target" | "goal" | "go_to" | "walk_to") => return Some("; to send it to a place it is `moveTo(place)`".to_owned()),
            ("agent" | "party" | "prop", "distance" | "distance_to") => return Some("; how far it is, in centimetres: `one.position.distanceTo(other.position)`".to_owned()),
            ("agent" | "party" | "prop", "pos" | "place" | "teleport" | "location") => return Some("; `place := Wolves.position;` asks where it is, and `Wolves.position := place;` puts it there".to_owned()),
            ("party", "attack" | "target" | "goal" | "follow") => return Some("; what it does is `aiBehavior`, and to whom `aiObject`: `Wolves.aiBehavior := behavior.attackParty; Wolves.aiObject := MainParty;`".to_owned()),
            (_, "slot") => return Some(format!("; its numbered places stand in brackets, `{}[50]`, but a field of your own needs no number: `record {}; … end;`", camel(kind, false), camel(kind, true))),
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

    /// The modder's own field `word` of `object`, if it has one.
    pub(super) fn whose(&self, object: &Expr, word: &str) -> Res<Option<(Expr, &'n Field)>> {
        let native = self.native;
        let named = || native.fields.iter().filter(|field| field.of.is_some() && field.name == *word);
        if named().next().is_none() || matches!(object, Expr::Name(head) if matches!(head.as_str(), "global" | "local") || native.words.plain_word(head, word, Role::Get, 0).is_some()) {
            return Ok(None);
        }
        if let Expr::Name(head) = object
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

    /// The slot a field, or a place of a list, is. `write`: it is given a value.
    fn cell(&self, expr: &Expr, write: bool) -> Res<Option<(Expr, &Field)>> {
        static NUMBER: Field = Field { of: None, name: String::new(), is: Is::Number, bounds: None, across: Vec::new(), grows: false, slot: 0 };
        let raw = match expr {
            Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == RAW) => args.first().map(|(_, inner)| inner),
            _ => None,
        };
        let Some((object, field, ats)) = self.found(raw.unwrap_or(expr))? else { return Ok(None) };
        let rows = field.bounds.is_some() || field.of.is_some();
        if field.is == Is::Text && rows && raw.is_none() {
            let kind = field.of.as_deref().unwrap_or(HOLDER.0).to_owned();
            let object = Expr::Call(Box::new(Expr::Name(kind)), vec![(None, object)]);
            // outside the list there is only one that is empty
            let slot = self.slot_at(&object, field, ats, false)?;
            let which = self.native.fields.iter().position(|one| std::ptr::eq(one, field)).ok_or("a list of texts belongs to the whole mod")?;
            let at = Expr::Slot(Box::new(object), Box::new(slot));
            let troop = Expr::Call(Box::new(Expr::Name(if write { TEXT_TO } else { TEXT_AT }.into())), vec![(None, at), (None, Expr::Int(which as i64))]);
            let troop = Expr::Call(Box::new(Expr::Name("troop".into())), vec![(None, troop)]);
            return Ok(Some((Expr::Dot(Box::new(troop), "name".into()), field)));
        }
        if field.is == Is::Text && !rows {
            if !ats.is_empty() {
                return Err(format!("`{}` is one text, not a list", camel(&field.name, false)));
            }
            let troop = Expr::Dot(Box::new(Expr::Name("troop".into())), text_holder(&field.name));
            return Ok(Some((Expr::Dot(Box::new(troop), "name".into()), field)));
        }
        let kind = field.of.as_deref().unwrap_or(HOLDER.0).to_owned();
        let object = Expr::Call(Box::new(Expr::Name(kind)), vec![(None, object)]);
        let slot = self.slot_at(&object, field, ats, write)?;
        Ok(Some((Expr::Slot(Box::new(object), Box::new(slot)), if raw.is_some() { &NUMBER } else { field })))
    }

    /// The troop of a text of a list, or of a thing. One that has none yet gets the next free one when it is written.
    pub(super) fn text_place(&mut self, args: &[(Option<String>, Expr)], write: bool) -> Res<Arg> {
        let [(_, Expr::Slot(object, slot)), (_, Expr::Int(which))] = args else { return Err("a place of a list is missing".to_owned()) };
        let field = self.native.fields[*which as usize].clone();
        let (space, object, slot) = self.slot(object, slot)?;
        let (slot, holder) = (self.in_a_name(slot), self.temp());
        let codes = &self.native.codes;
        let (try_begin, try_end, else_try, assign, eq) = (codes.try_begin, codes.try_end, codes.else_try, codes.assign, codes.eq);
        let troop = |name: &str| Arg::Str(format!("trp_{name}"));
        let set = self.code(&format!("{space}_set_slot"))?;
        let get = self.code(&format!("{space}_get_slot"))?;
        self.push(get, vec![holder.clone(), object.clone(), slot.clone()]);
        self.push(try_begin, Vec::new());
        if !write {
            self.push(eq, vec![holder.clone(), Arg::Int(0)]);
            self.push(assign, vec![holder.clone(), troop(&text_holder(EMPTY))]);
            self.push(try_end, Vec::new());
            return Ok(holder);
        }
        self.push(eq, vec![slot.clone(), Arg::Int(super::lists::NOTHING)]);
        self.push(assign, vec![holder.clone(), troop(&text_holder(ASTRAY))]);
        self.push(else_try, Vec::new());
        self.push(eq, vec![holder.clone(), Arg::Int(0)]);
        let taken = Expr::Name(texts_taken(field.of.as_deref(), &field.name));
        let Some((Expr::Slot(mods, at), _)) = self.cell(&taken, false)? else { return Err("the texts of this list were not counted".to_owned()) };
        let (_, mods, at) = self.slot(&mods, &at)?;
        let (get, put, n) = (self.code("troop_get_slot")?, self.code("troop_set_slot")?, self.temp());
        self.push(get, vec![n.clone(), mods.clone(), at.clone()]);
        self.push(assign, vec![holder.clone(), troop(&text_holder(ASTRAY))]);
        let (mut from, runs) = (0, text_runs(field.of.as_deref(), &field.name, field.len()));
        if let Some((last, many)) = runs.last()
            && !self.native.own.contains(&format!("trp_{last}_{}", many - 1))
        {
            return Err(format!("how many texts `{}` holds has to be a plain number, or a constant that is one: `const most = 20;`", camel(&field.name, false)));
        }
        let (ge, add, sub) = (self.native.codes.ge, self.code("val_add")?, self.code("val_sub")?);
        for (first, many) in &runs {
            self.push(try_begin, Vec::new());
            self.push(ge, vec![n.clone(), Arg::Int(from)]);
            self.push(ge | self.native.codes.neg, vec![n.clone(), Arg::Int(from + many)]);
            self.push(assign, vec![holder.clone(), troop(&format!("{first}_0"))]);
            self.push(add, vec![holder.clone(), n.clone()]);
            if from > 0 {
                self.push(sub, vec![holder.clone(), Arg::Int(from)]);
            }
            self.push(set, vec![object.clone(), slot.clone(), holder.clone()]);
            self.push(add, vec![n.clone(), Arg::Int(1)]);
            self.push(put, vec![mods.clone(), at.clone(), n.clone()]);
            // the next run is not for this one
            self.push(assign, vec![n.clone(), Arg::Int(-1)]);
            self.push(try_end, Vec::new());
            from += many;
        }
        self.push(try_end, Vec::new());
        Ok(holder)
    }

    /// A value under a name of its own, as what follows asks for it more than once.
    fn in_a_name(&mut self, value: Arg) -> Arg {
        if matches!(value, Arg::Int(_)) {
            return value;
        }
        let one = self.temp();
        self.push(self.native.codes.assign, vec![one.clone(), value]);
        one
    }

    /// `message(Praven.name)` is `message('{Praven.name}')`: the game takes a text of a thing only from inside another.
    fn in_a_text(&self, value: Expr) -> Expr {
        fn written(expr: &Expr) -> Option<String> {
            match expr {
                Expr::Name(name) => Some(name.clone()),
                Expr::Int(n) => Some(n.to_string()),
                Expr::Dot(object, word) => Some(format!("{}.{word}", written(object)?)),
                Expr::Slot(object, slot) => Some(format!("{}.slots[{}]", written(object)?, written(slot)?)),
                Expr::Bin(sign, a, b) => Some(format!("({} {sign} {})", written(a)?, written(b)?)),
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

    pub(super) fn value(&self, expr: &Expr) -> Res<Expr> {
        if let Expr::Call(callee, _) = expr
            && matches!(&**callee, Expr::Name(name) if name == TEXT_AT)
        {
            return Ok(expr.clone());
        }
        if let Some(name) = self.member_here(expr) {
            return Ok(name);
        }
        if let Some((cell, field)) = self.cell(expr, false)? {
            return Ok(match &field.is {
                Is::Thing(kind) => {
                    let value = Expr::Bin("-", Box::new(cell), Box::new(Expr::Int(1)));
                    Expr::Call(Box::new(Expr::Name(kind.clone())), vec![(None, value)])
                }
                Is::Real => is_real(cell),
                Is::Place => {
                    self.counts.set(true);
                    Expr::Call(Box::new(Expr::Name(PLACE_IN.to_owned())), vec![(None, cell)])
                }
                _ => cell,
            });
        }
        if let Some(value) = self.of_a_range(expr)? {
            return Ok(value);
        }
        // `Player.agent`: only the player has one the game can tell
        if let Expr::Dot(object, word) = expr
            && word == "agent"
            && matches!(&**object, Expr::Dot(head, who) if who == "player" && matches!(&**head, Expr::Name(head) if head == "troop"))
        {
            return Ok(Expr::Dot(Box::new(Expr::Name("game".into())), "player_agent_no".into()));
        }
        if let Some(value) = self.random_of(expr)? {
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
        if let Some(name) = self.member_here(expr) {
            return Ok(name);
        }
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

    /// `ray(from, hit)`, `ray(from, hit, 50)`: is something in the way? The place where goes into `hit`.
    fn ray(&self, expr: &Expr) -> Res<Option<Expr>> {
        let Expr::Call(callee, args) = expr else { return Ok(None) };
        if !matches!(&**callee, Expr::Name(name) if name == "ray" && self.native.script_params(name).is_none()) {
            return Ok(None);
        }
        let ([(None, from), (None, hit @ Expr::Name(_))] | [(None, from), (None, hit @ Expr::Name(_)), _]) = args.as_slice() else {
            return Err("a ray goes from a position, and tells in a variable where it hits something: `if ray(who.lookPosition, hit) then`".to_owned());
        };
        let mut all = vec![(None, Expr::Name("uw_ray".to_owned())), (None, hit.clone()), (None, self.value(from)?)];
        if let Some((_, far)) = args.get(2) {
            all.push((None, self.value(far)?));
        }
        Ok(Some(Expr::Call(Box::new(Expr::Name("cast_ray".to_owned())), all)))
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
        if let Some(cond) = self.in_a_list(cond)? {
            return Ok(cond);
        }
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
                let is_text = |value: &Expr| matches!(value, Expr::Text(_)) || self.is_text(value) || matches!(value, Expr::Name(name) if matches!(self.register(name), Some((super::super::Register::Text, _))));
                // `motto = ''`: that much the game can tell
                for (text, other) in [(left, right), (right, left)] {
                    if !self.of_game && matches!(*sign, "==" | "!=") && *other == Expr::Text(String::new()) && !matches!(text, Expr::Text(_)) && self.value(text).is_ok_and(|text| is_text(&text)) {
                        let empty = Cond::Test(Expr::Call(Box::new(Expr::Name(super::lists::HAS.to_owned())), vec![(None, text.clone())]));
                        return Ok(if *sign == "==" { empty } else { Cond::Not(Box::new(empty)) });
                    }
                }
                for (sign, own, other) in [(*sign, left, right), (turned, right, left)] {
                    if !self.of_game && matches!(self.cell(own, false), Ok(Some((_, field))) if field.is == Is::Text) {
                        break;
                    }
                    if let Some((cell, field)) = self.cell(own, false)? {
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
                if !self.of_game && (is_text(&left) || is_text(&right)) {
                    return Err("two texts cannot be compared: the game has no question for that. Keep a number or a thing beside the text and ask about it; on a screen, `choice` gives a number".to_owned());
                }
                Cond::Compare(sign, left, right)
            }
            Cond::In(value, Expr::List(items)) if self.cell(value, false)?.is_some() => {
                let parts = items.iter().map(|item| self.asked(&Cond::Compare("==", value.clone(), item.clone()))).collect::<Res<Vec<_>>>()?;
                if parts.is_empty() {
                    return Err("nothing can be in an empty list".to_owned());
                }
                Cond::Or(parts)
            }
            Cond::In(value, range) => Cond::In(self.value(value)?, self.value(range)?),
            Cond::Test(expr) if let Some(key) = Self::key_asked(expr) => Cond::Test(key),
            Cond::Test(expr) if let Some(ray) = self.ray(expr)? => Cond::Test(ray),
            Cond::Test(expr) => match self.cell(expr, false)? {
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

    fn into_a_place(&self, value: Expr) -> Expr {
        self.counts.set(true);
        Expr::Call(Box::new(Expr::Name(INTO_PLACE.to_owned())), vec![(None, value)])
    }

    /// The position a number of [`Self::packed`] is.
    pub(super) fn unpacked(&mut self, args: &[(Option<String>, Expr)], dest: Option<Arg>) -> Res<Arg> {
        let [(_, cell)] = args else { return Err("a position is missing".to_owned()) };
        let at = match dest {
            Some(Arg::Int(n)) if n < super::REG0 => Arg::Int(n),
            None => self.free_position(),
            Some(_) => return Err("this is a position, and here a number is needed".to_owned()),
        };
        let rest = self.temp();
        self.compute(cell, Some(rest.clone()))?;
        let [add, sub, modulo, mul, div] = ["val_add", "val_sub", "store_mod", "val_mul", "val_div"].map(|op| self.code(op));
        let (add, sub, modulo, mul, div) = (add?, sub?, modulo?, mul?, div?);
        self.push(add, vec![rest.clone(), Arg::Int(MIDDLE)]);
        let mut parts = Vec::new();
        for (_, wide) in SIDES {
            let part = self.temp();
            self.push(modulo, vec![part.clone(), rest.clone(), Arg::Int(wide)]);
            self.push(div, vec![rest.clone(), Arg::Int(wide)]);
            self.push(sub, vec![part.clone(), Arg::Int(wide / 2)]);
            self.push(mul, vec![part.clone(), Arg::Int(10)]);
            parts.push(part);
        }
        let (init, turn) = (self.code("init_position")?, self.code("position_rotate_z")?);
        self.push(init, vec![at.clone()]);
        self.push(turn, vec![at.clone(), rest]);
        for ((axis, _), part) in SIDES.iter().zip(parts) {
            let set = self.code(&format!("position_set_{axis}"))?;
            self.push(set, vec![at.clone(), part]);
        }
        Ok(at)
    }

    /// A position as one number, which any place of the mod can hold: where it is to the centimetre, and which way it
    /// looks to the degree. 0 is the middle of the world, so a place nobody gave a value is one too.
    pub(super) fn packed(&mut self, args: &[(Option<String>, Expr)], dest: Option<Arg>) -> Res<Arg> {
        let [(_, value)] = args else { return Err("a position is missing".to_owned()) };
        let at = self.atom(value)?;
        let whole = self.temp();
        let [add, sub, mul, div, modulo, clamp] = ["val_add", "val_sub", "val_mul", "val_div", "val_mod", "val_clamp"].map(|op| self.code(op));
        let (add, sub, mul, div, modulo, clamp) = (add?, sub?, mul?, div?, modulo?, clamp?);
        let turned = self.code("position_get_rotation_around_z")?;
        self.push(turned, vec![whole.clone(), at.clone()]);
        self.push(add, vec![whole.clone(), Arg::Int(720)]);
        self.push(modulo, vec![whole.clone(), Arg::Int(360)]);
        for (axis, wide) in SIDES.iter().rev() {
            let part = self.temp();
            let get = self.code(&format!("position_get_{axis}"))?;
            self.push(get, vec![part.clone(), at.clone()]);
            // half a centimetre more, and never below zero when it is divided
            self.push(add, vec![part.clone(), Arg::Int(wide * 5 + 5)]);
            self.push(div, vec![part.clone(), Arg::Int(10)]);
            self.push(clamp, vec![part.clone(), Arg::Int(0), Arg::Int(*wide)]);
            self.push(mul, vec![whole.clone(), Arg::Int(*wide)]);
            self.push(add, vec![whole.clone(), part]);
        }
        self.push(sub, vec![whole.clone(), Arg::Int(MIDDLE)]);
        if let Some(dest) = dest {
            self.push(self.native.codes.assign, vec![dest.clone(), whole]);
            return Ok(dest);
        }
        Ok(whole)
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
            Is::Place => {
                return match self.kind(value).as_deref() {
                    Some("pos") => Ok(()),
                    _ => Err(format!("`{shown}` holds a position: `{shown} := MainParty.position;`, `{shown} := (10, 20);`")),
                };
            }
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
