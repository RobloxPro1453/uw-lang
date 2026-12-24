//! Records written the way a person would write them, for `uw new <mod>`.
//!
//! The plain form names every field and wraps every body in `ops { … }`. This one gives the tables that hold
//! code a shape of their own: a script has parameters and a body, a menu has `option`s, a mission has
//! `on before_mission_start { … }` and `every 1 second { … }`, a dialog line says who answers what. A field
//! that holds its usual value is left out. [`super::parse_with_blocks`] reads both forms.

use uw_core::native::answers;
use super::*;
use std::collections::HashMap;

/// What the printer needs from the one who knows the operations.
pub trait Blocks {
    /// The block at `path` of the record as text. `said` is the text the game shows right after it; it comes
    /// back with the block's values in it (`{center.name}`), and the block without the lines that fetched them.
    fn text(&mut self, path: &[usize], block: &Json, said: Option<&str>) -> (String, Option<String>);
    /// The text of a condition's block the way `when { … }` holds it.
    fn bare(&self, text: &str) -> String;
    /// Does `text`, with what is said after it, compile to this very block?
    fn reads_as(&mut self, text: &str, block: &Json, said: Option<(&str, &str)>) -> bool;
}

/// What happens on the map has no moment of its own: the game does it in a procedure, which can be extended.
fn in_the_world(name: &str) -> Option<&'static str> {
    let has = |words: &[&str]| words.iter().any(|word| name.split('_').any(|part| part.starts_with(word)));
    let place = has(&["castle", "town", "village", "center", "fief"]);
    Some(match () {
        () if place && has(&["taken", "take", "captur", "conquer", "lost", "lose", "fall", "fell", "chang", "won"]) => "`extend procedure GiveCenterToFaction;`, where `center` is the place and `factionNo` who has it now",
        () if has(&["battle", "victory", "fight"]) && has(&["won", "win", "victory"]) || has(&["enemy"]) && has(&["defeat", "beat"]) => "`extend procedure EventPlayerDefeatedEnemyParty;`",
        () if has(&["battle"]) && has(&["end", "over", "finish"]) => "`extend procedure GameEventBattleEnd;`",
        () if has(&["player"]) && has(&["captur", "caught", "prison"]) => "`extend procedure EventPlayerCapturedAsPrisoner;`",
        () if has(&["lord", "hero"]) && has(&["captur", "caught", "prison"]) => "`extend procedure EventHeroTakenPrisonerByPlayer;`, where `troopNo` is the prisoner",
        () if has(&["war"]) => "`extend procedure DiplomacyStartWarBetweenKingdoms;`, where `kingdomA` and `kingdomB` begin it",
        () if has(&["peace"]) => "`extend procedure EventKingdomMakePeaceWithKingdom;`, where `sourceKingdom` and `targetKingdom` make it",
        () if has(&["buy", "bought"]) => "`extend procedure GameEventBuyItem;`, where `itemKind` is what was bought",
        () if has(&["sell", "sold"]) => "`extend procedure GameEventSellItem;`, where `itemKind` is what was sold",
        () if has(&["game"]) && has(&["start", "new", "begin"]) => "`extend procedure GameStart;`",
        () if has(&["day", "daily", "hour", "week"]) => "`every 1 day do`, `every 1 hour do`, `every 7 days do`",
        () => return None,
    })
}

/// The line that stands for a text shown after a block.
pub fn said_line(text: &str) -> String {
    let mut out = String::from("message(");
    write_str(text, &mut out);
    out + ")"
}

/// Code not compiled yet, and where it stands.
pub(super) struct Code {
    text: String,
    at: (usize, usize),
}

const INDENT: &str = "    ";
/// A line longer than this is broken where its list allows it.
const WIDE: usize = 110;
/// The moments of a mission or a thing the game knows, as they stand behind `on`: `after_mission_start`.
pub fn moments(atlas: &Atlas) -> impl Iterator<Item = &str> {
    atlas.constants.iter().filter_map(|constant| constant.name.strip_prefix("ti_")).filter(|name| *name != "once").map(|name| name.strip_prefix("on_").unwrap_or(name))
}

/// `ti_once`: a trigger with this re-arm time runs once.
const ONCE: &str = "100000000";

/// What a `spawn` line says of a place, and how the kit's names for it begin.
const SPAWN_FLAGS: [(&str, &str); 3] = [("", "mtef_"), (" outfit", "af_"), (" ai", "aif_")];

/// How a table's triggers are built: `(when, body)` or `(when, delay, re-arm, condition, body)`.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Trigger {
    Simple,
    Full,
}

/// The trigger a table's records are, or hold a list of.
pub(super) fn trigger_of(table: &str) -> Option<Trigger> {
    match table {
        "triggers" | "mission_templates" => Some(Trigger::Full),
        "simple_triggers" | "presentations" | "scene_props" | "items" | "map_icons" => Some(Trigger::Simple),
        _ => None,
    }
}

/// The map counts its triggers in hours, everything else in seconds.
fn unit(table: &str) -> &'static str {
    if matches!(table, "triggers" | "simple_triggers") { "hour" } else { "second" }
}

/// `7 days` in hours, `2 minutes` in seconds.
fn times(n: &Value, by: f64) -> Value {
    let (Value::Int(text) | Value::Float(text)) = n else { return n.clone() };
    let much = text.parse::<f64>().unwrap_or_default() * by;
    if much.fract() == 0.0 { Value::Int(format!("{much:.0}")) } else { Value::Float(much.to_string()) }
}

/// What a field holds when the text does not say it.
pub(super) fn default_of(field: &Field) -> Option<Value> {
    match &field.default {
        Some(toml::Value::Integer(n)) => Some(Value::Int(n.to_string())),
        Some(toml::Value::Array(items)) if items.is_empty() => Some(Value::List(Vec::new())),
        Some(_) => None,
        None => match field.name.as_str() {
            "triggers" | "options" | "operations" | "ranks" | "stacks" => Some(Value::List(Vec::new())),
            name if name.starts_with("translation_") || name.starts_with("rotation_") => Some(Value::Int("0".into())),
            "scale_x" | "scale_y" | "scale_z" => Some(Value::Int("1".into())),
            "reserved" | "troop_image" | "tableau_flags" => Some(Value::Int("0".into())),
            "mesh_name" => Some(Value::Ident("none".into())),
            _ if field.ty == "bits" || field.ty.starts_with("flags:") => Some(Value::Int("0".into())),
            _ if field.ty.starts_with("ref:") => match &field.none {
                Some(toml::Value::Integer(n)) => Some(Value::Int(n.to_string())),
                _ => None,
            },
            _ => None,
        },
    }
}

/// What a new record may leave out though Native always says it. Only for reading: the text of Native's own
/// records does say it.
pub(super) fn unsaid(schema: &Schema, values: &mut [Option<Value>]) {
    let at = |name: &str| schema.fields.iter().position(|field| field.name == name);
    let name = at("name").and_then(|at| values.get(at).cloned().flatten());
    // the kit's own `upgrade` fills these with 0 before it writes where a troop goes next
    if schema.table == "troops" {
        let last = values.iter().rposition(Option::is_some).unwrap_or(0);
        for field in ["face_code_2", "troop_image", "upgrade_1"] {
            if let Some(slot @ None) = at(field).filter(|at| *at < last).and_then(|at| values.get_mut(at)) {
                *slot = Some(Value::Int("0".into()));
            }
        }
    }
    let corner = |at: i32| Value::Tuple(vec![Value::Int(at.to_string()), Value::Int(at.to_string())]);
    let known = [
        ("troops", "plural_name", name),
        ("troops", "face_code", Some(Value::Int("0".into()))),
        ("quests", "description", Some(Value::Str(String::new()))),
        ("factions", "coherence", Some(Value::Float("0.5".into()))),
        ("factions", "ranks", Some(Value::List(Vec::new()))),
        ("map_icons", "sound", Some(Value::Int("0".into()))),
        ("presentations", "background_mesh", Some(Value::Int("0".into()))),
        ("skins", "skeleton_name", Some(Value::Str("skel_human".into()))),
        ("skins", "scale", Some(Value::Float("1.0".into()))),
        // what most of Native's own places inside a house say
        ("scenes", "body_name", Some(Value::Str("none".into()))),
        ("scenes", "min_position", Some(corner(-100))),
        ("scenes", "max_position", Some(corner(100))),
        ("scenes", "water_level", Some(Value::Int("-100".into()))),
        ("scenes", "terrain_code", Some(Value::Str("0".into()))),
        ("mission_templates", "mission_type", Some(Value::Int("-1".into()))),
        ("mission_templates", "description", Some(Value::Str(String::new()))),
    ];
    for (table, field, value) in known {
        if schema.table == table
            && let Some(slot @ None) = at(field).and_then(|at| values.get_mut(at))
        {
            *slot = value;
        }
    }
}

fn usual_of(field: &Field, at: usize) -> Option<Value> {
    fn value(usual: &toml::Value) -> Option<Value> {
        match usual {
            toml::Value::Integer(n) => Some(Value::Int(n.to_string())),
            toml::Value::Array(items) => Some(Value::Tuple(items.iter().map(value).collect::<Option<_>>()?)),
            _ => None,
        }
    }
    let first = field.pieces.len().checked_sub(field.usual.len())?;
    value(field.usual.get(at.checked_sub(first)?)?)
}

/// `[3.0, anim_human, 50, 52]` with the names of its parts. What is as usual stays out, but the last one says how
/// long the list is.
fn with_names(field: &Field, value: Value) -> Value {
    if field.pieces.is_empty() {
        return value;
    }
    let tuple = matches!(value, Value::Tuple(_));
    match value {
        // more than one of them
        Value::List(items) if items.iter().any(|item| matches!(item, Value::List(_) | Value::Tuple(_))) && items.iter().all(|item| matches!(item, Value::List(_) | Value::Tuple(_))) => {
            Value::List(items.into_iter().map(|item| with_names(field, item)).collect())
        }
        Value::List(items) | Value::Tuple(items) => {
            let named = || {
                let last = items.len().checked_sub(1)?;
                let needed = (field.pieces.len() - field.usual.len()).max(field.least);
                if items.len() < needed || items.len() > field.pieces.len() || tuple != field.ty.contains("tuple:") {
                    return None;
                }
                let said = items.iter().enumerate().filter(|(at, item)| *at == last || usual_of(field, *at).as_ref() != Some(*item));
                Some(Value::Struct(said.map(|(at, item)| (field.pieces[at].clone(), item.clone())).collect()))
            };
            named().unwrap_or(if tuple { Value::Tuple(items) } else { Value::List(items) })
        }
        other => other,
    }
}

/// The other way round: `(first: 50; last: 52; …)` as the list the game has.
pub(super) fn without_names(field: &Field, value: Value) -> Result<Value, String> {
    if field.pieces.is_empty() {
        return Ok(value);
    }
    match value {
        Value::Struct(pairs) => {
            let mut parts: Vec<Option<Value>> = vec![None; field.pieces.len()];
            for (name, value) in pairs {
                let Some(at) = field.pieces.iter().position(|piece| *piece == name) else {
                    let there: Vec<String> = field.pieces.iter().map(|piece| format!("`{piece}`")).collect();
                    return Err(format!("has no part `{name}`; there is {}", there.join(", ")));
                };
                if parts[at].replace(value).is_some() {
                    return Err(format!("says `{name}` twice"));
                }
            }
            let needed = (field.pieces.len() - field.usual.len()).max(field.least);
            parts.truncate(needed.max(parts.iter().rposition(Option::is_some).map_or(0, |last| last + 1)));
            let mut whole = Vec::with_capacity(parts.len());
            for (at, part) in parts.into_iter().enumerate() {
                whole.push(part.or_else(|| usual_of(field, at)).ok_or_else(|| format!("needs `{}` as well", field.pieces[at]))?);
            }
            Ok(if field.ty.contains("tuple:") { Value::Tuple(whole) } else { Value::List(whole) })
        }
        Value::List(items) if field.again && !items.is_empty() && items.iter().all(|item| matches!(item, Value::Struct(_) | Value::List(_) | Value::Tuple(_))) => {
            Err(format!("is one of them; write `{0} := (…);` for the first and `{0} := (…);` for the next", field.called.as_ref().unwrap_or(&field.name)))
        }
        Value::List(items) => Ok(Value::List(items.into_iter().map(|item| without_names(field, item)).collect::<Result<_, _>>()?)),
        other => Ok(other),
    }
}

/// The tables whose fields have a better name than the kit gives them.
const CALLED: &[&str] = &[
    include_str!("../../../../kit-meta/records/animations.toml"),
    include_str!("../../../../kit-meta/records/info_pages.toml"),
    include_str!("../../../../kit-meta/records/particle_systems.toml"),
    include_str!("../../../../kit-meta/records/scenes.toml"),
    include_str!("../../../../kit-meta/records/sounds.toml"),
    include_str!("../../../../kit-meta/records/strings.toml"),
];

/// The one name of a field: `per_second` for the kit's `number_particles_per_second`, `files` for `field_3` of a sound.
pub(crate) fn one_name<'w>(kind: &str, word: &'w str) -> &'w str {
    static BOOK: std::sync::OnceLock<HashMap<(String, String), String>> = std::sync::OnceLock::new();
    let book = BOOK.get_or_init(|| {
        let schemas = CALLED.iter().map(|text| Schema::from_toml(text).expect("the metadata of this repository has a test"));
        schemas.flat_map(|schema| schema.fields.into_iter().filter_map(move |field| Some(((schema.kind.clone(), field.name), field.called?)))).collect()
    });
    book.get(&(kind.to_owned(), word.to_owned())).map_or(word, String::as_str)
}

/// The field that has a group of flags called `word`, and how the names in that group begin: `volume 9`.
pub(super) fn one_flag<'s>(schema: &'s Schema, word: &str) -> Option<(usize, &'s uw_atlas::schema::FlagEnum)> {
    schema.fields.iter().enumerate().find_map(|(at, field)| Some((at, field.enums.iter().find(|group| group.said.as_deref() == Some(word))?)))
}

/// Whether a record of this kind takes `word`, by any of its names.
pub(crate) fn takes(schema: &Schema, word: &str) -> bool {
    one_flag(schema, word).is_some()
        || one_of_many(schema, word).is_some()
        || schema.fields.iter().any(|field| field.name == word || field.called.as_deref() == Some(word) || field.name.strip_prefix(&*schema.kind) == Some(&format!("_{word}")))
}

/// `file` where a sound has `files`: the one there is.
pub(super) fn one_of_many(schema: &Schema, word: &str) -> Option<usize> {
    schema.fields.iter().position(|field| field.ty.starts_with("list:") && field.called.as_deref().and_then(|many| many.strip_suffix('s')) == Some(word))
}

/// `troop_flags` of a troop reads as `flags`.
pub(crate) fn short_name<'f>(schema: &Schema, field: &'f Field) -> &'f str {
    if let Some(called) = &field.called {
        return called;
    }
    let short = field.name.strip_prefix(schema.kind.as_str()).and_then(|rest| rest.strip_prefix('_'));
    short.filter(|short| schema.fields.iter().all(|other| other.name != *short)).unwrap_or(&field.name)
}

pub fn print(atlas: &Atlas, schema: &Schema, entry: &Entry, paths: &[Vec<usize>], blocks: &mut dyn Blocks) -> String {
    let mut form = Form { atlas, schema, entry, paths, blocks, out: String::new(), given: Vec::new() };
    let values: Vec<&Json> = items(&entry.value).map(|items| items.iter().collect()).unwrap_or_default();
    if form.special(&values).is_none() {
        form.out.clear();
        form.fields(&values);
    }
    form.out
}

struct Form<'a, 'b> {
    atlas: &'a Atlas,
    schema: &'a Schema,
    entry: &'a Entry,
    paths: &'a [Vec<usize>],
    blocks: &'b mut dyn Blocks,
    out: String,
    /// what the head of the trigger at hand names
    given: Vec<String>,
}

impl Form<'_, '_> {
    fn header(&mut self) {
        let id = printed_id(Some(self.atlas), self.schema, &record_id(self.schema, self.entry));
        self.out.push_str(&self.schema.kind);
        self.out.push(' ');
        if is_word(&id) {
            self.out.push_str(&id);
        } else {
            write_str(&id, &mut self.out);
        }
    }

    fn is_block(&self, path: &[usize]) -> bool {
        self.paths.iter().any(|block| block == path)
    }

    fn line(&mut self, depth: usize, text: &str) {
        self.out.push_str(&INDENT.repeat(depth));
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn lines(&mut self, depth: usize, text: &str) {
        for line in text.lines() {
            if line.is_empty() { self.out.push('\n') } else { self.line(depth, line) }
        }
    }

    /// The tables whose records are no list of fields. `None`: write this one as fields after all.
    fn special(&mut self, values: &[&Json]) -> Option<()> {
        match self.schema.table.as_str() {
            "scripts" => {
                let [_, body] = values else { return None };
                if !self.is_block(&[1]) {
                    return None;
                }
                let (text, _) = self.blocks.text(&[1], body, None);
                let (params, text) = match text.strip_prefix("params ").map(|rest| rest.split_once('\n').unwrap_or((rest, ""))) {
                    Some((params, rest)) => (format!("({params})"), rest.to_owned()),
                    None => (String::new(), text),
                };
                self.header();
                self.out.push_str(&format!("{params} {{\n"));
                self.lines(1, &text);
                self.line(0, "}");
            }
            "strings" => {
                let [Json::String(id), Json::String(text)] = values else { return None };
                if *id != record_id(self.schema, self.entry) {
                    return None;
                }
                self.header();
                self.out.push(' ');
                write_str(text, &mut self.out);
                self.out.push('\n');
            }
            "simple_triggers" | "triggers" => {
                self.header();
                self.out.push(' ');
                self.trigger(&self.entry.value.clone(), &[], 0)?;
            }
            "dialogs" => self.dialog(values)?,
            _ => return None,
        }
        Some(())
    }

    /// `[when …] { body }` after what is already on the line.
    fn arm(&mut self, depth: usize, cond: Option<(&[usize], &Json)>, body: (&[usize], &Json)) -> Option<()> {
        let mut inner = String::new();
        if let Some((path, cond)) = cond {
            match self.condition(path, cond, None)?.0 {
                Condition::None => {}
                Condition::Line(text) => self.out.push_str(&format!(" when {text}")),
                Condition::Lines(text) => inner = text,
            }
        }
        self.out.push_str(" {\n");
        if !inner.is_empty() {
            self.line(depth + 1, "when {");
            self.lines(depth + 2, &inner);
            self.line(depth + 1, "}");
        }
        if !self.is_block(body.0) {
            return None;
        }
        let (text, _) = self.blocks.text(body.0, body.1, None);
        self.lines(depth + 1, &text);
        self.line(depth, "}");
        Some(())
    }

    /// The condition, and `said` with the values it fetched for it.
    fn condition(&mut self, path: &[usize], cond: &Json, said: Option<&str>) -> Option<(Condition, Option<String>)> {
        if !self.is_block(path) {
            return None;
        }
        let (text, shown) = self.blocks.text(path, cond, said);
        if text.trim().is_empty() {
            return Some((Condition::None, shown));
        }
        let parts: Option<Vec<&str>> = text.lines().map(|line| line.strip_prefix("require ")).collect();
        if let Some(parts) = parts {
            let joined = joined(&parts);
            let said = said.zip(shown.as_deref());
            if joined.len() <= WIDE && !joined.contains('{') && self.blocks.reads_as(&format!("require {joined}"), cond, said) {
                return Some((Condition::Line(joined), shown));
            }
        }
        Some((Condition::Lines(self.blocks.bare(&text)), shown))
    }

    /// `every 1 hour { … }`, `on agent_spawn { … }`, with the delay and re-arm time of the full kind.
    fn trigger(&mut self, trigger: &Json, path: &[usize], depth: usize) -> Option<()> {
        let parts = items(trigger)?;
        let head = self.interval(parts.first()?)?;
        self.out.push_str(&head);
        let at = |n: usize| [path, &[n]].concat();
        match parts.as_slice() {
            [_, body] => {
                // what such a trigger asks first is its `when`
                let path = at(1);
                if !self.is_block(&path) {
                    return None;
                }
                let text = self.handed(&path, body, &head);
                let asked: Vec<&str> = text
                    .lines()
                    .map_while(|line| line.strip_prefix("require "))
                    .filter(|line| ![",", "[", " and", " or"].iter().any(|end| line.ends_with(end)))
                    .collect();
                let rest: String = text.lines().skip(asked.len()).map(|line| format!("{line}\n")).collect();
                let cond = joined(&asked);
                let fits = !asked.is_empty() && cond.len() <= WIDE && !cond.contains('{') && !rest.trim().is_empty();
                let when = fits && {
                    let given = self.given_lines();
                    self.blocks.reads_as(&format!("{given}require {cond}\n{rest}"), body, None)
                };
                self.out.push_str(&if when { format!(" when {cond} {{\n") } else { " {\n".to_owned() });
                self.lines(depth + 1, if when { &rest } else { &text });
                self.line(depth, "}");
                Some(())
            }
            [_, delay, again, cond, body] => {
                let (delay, again) = (number_text(delay)?, number_text(again)?);
                if delay != "0" {
                    self.out.push_str(&format!(" delay {delay}"));
                }
                if again == ONCE {
                    self.out.push_str(" once");
                } else if again != "0" {
                    self.out.push_str(&format!(" rearm {again}"));
                }
                if items(cond).is_some_and(|ops| ops.is_empty()) && head.starts_with("on ") && delay == "0" && again == "0" && self.is_block(&at(4)) {
                    let text = self.handed(&at(4), body, &head);
                    self.out.push_str(" {\n");
                    self.lines(depth + 1, &text);
                    self.line(depth, "}");
                    return Some(());
                }
                self.arm(depth, Some((&at(3), cond)), (&at(4), body))
            }
            _ => None,
        }
    }

    /// The body of a trigger. What the game hands it goes into the head, `on agent_spawn(agent)`, when the body
    /// begins by naming it.
    fn handed(&mut self, path: &[usize], body: &Json, head: &str) -> String {
        let (text, _) = self.blocks.text(path, body, None);
        let mut names: Vec<&str> = Vec::new();
        for line in text.lines().filter(|_| head.starts_with("on ")) {
            let Some((name, n)) = line.split_once(" = trigger.param_") else { break };
            let Ok(n) = n.parse::<usize>() else { break };
            if !is_word(name) || n <= names.len() || n > 8 {
                break;
            }
            names.resize(n - 1, "_");
            names.push(name);
        }
        self.given = names.iter().map(|name| (*name).to_owned()).collect();
        if names.is_empty() {
            return text;
        }
        self.out.push_str(&format!("({})", names.join(", ")));
        let used = names.iter().filter(|name| **name != "_").count();
        text.lines().skip(used).map(|line| format!("{line}\n")).collect()
    }

    fn given_lines(&self) -> String {
        given_lines(&self.given)
    }

    fn interval(&self, interval: &Json) -> Option<String> {
        let text = number_text(interval)?;
        if text == "0" {
            return Some("every frame".to_owned());
        }
        let event = self.atlas.constants.iter().find(|c| c.name.starts_with("ti_") && c.name != "ti_once" && number_text(&c.value).as_deref() == Some(&text));
        if let Some(event) = event {
            let name = &event.name[3..];
            return Some(format!("on {}", name.strip_prefix("on_").unwrap_or(name)));
        }
        let unit = unit(&self.schema.table);
        Some(if text == "1" { format!("every 1 {unit}") } else { format!("every {text} {unit}s") })
    }

    fn dialog(&mut self, values: &[&Json]) -> Option<()> {
        let [partner, Json::String(from), cond, Json::String(text), Json::String(to), body, voice @ ..] = values else {
            return None;
        };
        if !is_word(from) || !is_word(to) || voice.len() > 1 {
            return None;
        }
        self.out.push_str(&format!("dialog {from} -> {to} {{\n"));
        let (who, flags, player) = self.partner(partner)?;
        if who != "anyone" || !flags.is_empty() {
            let flags = if flags.is_empty() { String::new() } else { format!(" [{}]", flags.join(", ")) };
            self.line(1, &format!("with {who}{flags}"));
        }
        let (cond, shown) = self.condition(&[2], cond, Some(text))?;
        match cond {
            Condition::None => {}
            Condition::Line(text) => self.line(1, &format!("when {text}")),
            Condition::Lines(text) => {
                self.line(1, "when {");
                self.lines(2, &text);
                self.line(1, "}");
            }
        }
        let mut said = String::new();
        write_str(shown.as_ref().unwrap_or(text), &mut said);
        self.line(1, &format!("{} {said}", if player { "reply" } else { "say" }));
        if let [Json::String(voice)] = voice {
            let mut quoted = String::new();
            write_str(voice, &mut quoted);
            self.line(1, &format!("voice {quoted}"));
        } else if !voice.is_empty() {
            return None;
        }
        if !self.is_block(&[5]) {
            return None;
        }
        let (body, _) = self.blocks.text(&[5], body, None);
        if !body.trim().is_empty() {
            self.line(1, "do {");
            self.lines(2, &body);
            self.line(1, "}");
        }
        self.line(0, "}");
        Some(())
    }

    /// Who is talked to, the line's other marks, and whether the player says it (`plyr`).
    fn partner(&self, partner: &Json) -> Option<(String, Vec<String>, bool)> {
        let constant = |name: &str| self.atlas.constant(name).and_then(|c| c.value.as_u64());
        let number = partner.as_u64()?;
        let (anyone, plyr, template) = (constant("anyone")?, constant("plyr")?, constant("party_tpl")?);
        let troop = |index: u64| -> Option<String> {
            let entry = self.atlas.tables.get("troops")?.entries.get(index as usize)?;
            Some(format!("troop.{}", self.atlas.game_name(entry.id.as_deref()?).or(entry.name.as_deref())?))
        };
        let mut marks = number & !anyone & !plyr & !template;
        let mut flags = Vec::new();
        // `other(trp_x)`: somebody else who stands there says it
        if marks >> OTHER != 0 {
            flags.push(troop(marks >> OTHER)?);
            marks &= (1 << OTHER) - 1;
        }
        for name in DIALOG_MARKS {
            let Some(bit) = constant(name).filter(|bit| *bit != 0) else { continue };
            let mask = if name.starts_with("repeat_for_") { 0xf000 } else { bit };
            if marks & mask == bit {
                flags.push((*name).to_owned());
                marks &= !mask;
            }
        }
        if marks != 0 {
            return None;
        }
        let who = if number & anyone == anyone {
            if number & template != 0 {
                return None;
            }
            "anyone".to_owned()
        } else {
            let (head, table) = if number & template != 0 { ("party_template", "party_templates") } else { ("troop", "troops") };
            let entry = self.atlas.tables.get(table)?.entries.get((number & anyone) as usize)?;
            let name = self.atlas.game_name(entry.id.as_deref()?).or(entry.name.as_deref())?;
            format!("{head}.{name}")
        };
        Some((who, flags, number & plyr != 0))
    }

    // ---- fields ----------------------------------------------------------------------------------------

    fn fields(&mut self, values: &[&Json]) {
        self.header();
        self.out.push_str(" {\n");
        let schema = self.schema;
        let last = values.len().saturating_sub(1);
        let bare = record_id(schema, self.entry);
        let mut triggers = None;
        // a menu's text with the values `on open` fetches for it, and what is left of `on open`
        let mut menu = self.menu(values);
        for (i, value) in values.iter().enumerate() {
            let field = schema.fields.get(i);
            if i == 0 && field.is_some_and(|f| short_name(schema, f) == "id") && value.as_str().is_some_and(|id| id == bare || id == printed_id(Some(self.atlas), schema, &bare)) {
                continue;
            }
            if self.holds_triggers(i, value) {
                triggers = Some((i, *value));
                continue;
            }
            if let Some(field) = field {
                if (!field.optional || i < last) && default_of(field).is_some_and(|usual| usual == from_json(value)) {
                    continue;
                }
            }
            let start = self.out.len();
            let done = match (schema.table.as_str(), field.map(|f| f.name.as_str())) {
                ("menus", Some("text")) if menu.is_some() => {
                    let mut line = String::from("text ");
                    write_str(&menu.as_ref().expect("just looked").0, &mut line);
                    self.line(1, &line);
                    Some(())
                }
                ("menus", Some("operations")) if menu.is_some() => {
                    let (_, open) = menu.take().expect("just looked");
                    if !open.trim().is_empty() {
                        self.out.push_str(&format!("\n{INDENT}on open {{\n"));
                        self.lines(2, &open);
                        self.line(1, "}");
                    }
                    Some(())
                }
                ("menus", Some("operations")) => self.menu_open(i, value),
                ("menus", Some("options")) => self.options(i, value),
                ("mission_templates", Some("spawn_records")) if self.atlas.speaks() => self.spawns(i, value),
                _ => None,
            };
            if done.is_none() {
                self.out.truncate(start);
                self.field(i, value);
            }
        }
        if let Some((i, value)) = triggers {
            let start = self.out.len();
            let written = items(value).into_iter().flatten().enumerate().try_for_each(|(n, trigger)| {
                self.out.push('\n');
                self.out.push_str(INDENT);
                self.trigger(trigger, &[i, n], 1)
            });
            if written.is_none() {
                self.out.truncate(start);
                self.field(i, value);
            }
        }
        self.line(0, "}");
    }

    /// Who stands where when a mission begins, a place a line:
    /// `spawn 4 [attackers, team_1] outfit [override_horse] ai [start_alarmed] count 12`.
    fn spawns(&mut self, i: usize, value: &Json) -> Option<()> {
        self.out.push('\n');
        for (n, spawn) in items(value)?.iter().enumerate() {
            let parts = items(spawn)?;
            let [place, wears @ .., count, given] = parts.as_slice() else { return None };
            let mut line = format!("spawn {}", number_text(place)?);
            for ((word, start), (k, flags)) in SPAWN_FLAGS.iter().zip(wears.iter().enumerate()) {
                let total = number_text(flags)?;
                if total == "0" {
                    continue;
                }
                let names = self.entry.names.get(&format!("{i}.{n}.{}", k + 1)).map(|names| names.replace(' ', ""));
                let names = names.filter(|names| constants_value(self.atlas, names).as_ref() == Some(&total))?;
                let names: Option<Vec<&str>> = names.split('|').map(|name| name.strip_prefix(start)).collect();
                line.push_str(&format!("{word} [{}]", names?.join(", ")));
            }
            if number_text(count)? != "1" {
                line.push_str(&format!(" count {}", number_text(count)?));
            }
            self.line(1, &line);
            if items(given).is_some_and(|given| !given.is_empty()) {
                let Value::List(given) = from_json(given) else { return None };
                let field = &self.schema.fields[i];
                let mut names = Vec::new();
                for item in &given {
                    let whole = decode_ref(self.atlas, "items", field, item)?;
                    let short = self.tidy(field, whole.clone());
                    // an item's short name may be what another one is called
                    let same = encode_ref(self.atlas, "items", field, &short).as_ref() == Some(item);
                    names.push(item_text(if same { &short } else { &whole }));
                }
                self.out.pop();
                self.out.push_str(&format!(" items [{}]\n", names.join(", ")));
            }
        }
        Some(())
    }

    fn holds_triggers(&self, i: usize, value: &Json) -> bool {
        let Some(kind) = trigger_of(&self.schema.table) else { return false };
        let body = if kind == Trigger::Full { 4 } else { 1 };
        value.get("list").and_then(Json::as_array).is_some_and(|list| !list.is_empty()) && self.is_block(&[i, 0, body])
    }

    fn menu(&mut self, values: &[&Json]) -> Option<(String, String)> {
        let at = |name: &str| self.schema.fields.iter().position(|f| f.name == name);
        let (text, open) = (at("text")?, at("operations")?);
        if self.schema.table != "menus" || text > open || !self.is_block(&[open]) {
            return None;
        }
        let said = values.get(text)?.as_str()?;
        let (code, shown) = self.blocks.text(&[open], values.get(open)?, Some(said));
        Some((shown?, code))
    }

    fn menu_open(&mut self, i: usize, value: &Json) -> Option<()> {
        if !self.is_block(&[i]) {
            return None;
        }
        if items(value).is_some_and(|ops| ops.is_empty()) {
            return Some(());
        }
        self.out.push_str(&format!("\n{INDENT}on open"));
        self.arm(1, None, (&[i], value))
    }

    fn options(&mut self, i: usize, value: &Json) -> Option<()> {
        for (n, option) in items(value)?.iter().enumerate() {
            let [Json::String(id), cond, Json::String(text), body, door @ ..] = items(option)?.as_slice() else { return None };
            if !is_word(id) {
                return None;
            }
            self.out.push_str(&format!("\n{INDENT}option {id} "));
            write_str(text, &mut self.out);
            match door {
                [] => {}
                [Json::String(door)] => {
                    self.out.push_str(" door ");
                    write_str(door, &mut self.out);
                }
                _ => return None,
            }
            self.arm(1, Some((&[i, n, 1], cond)), (&[i, n, 3], body))?;
        }
        Some(())
    }

    fn field(&mut self, i: usize, value: &Json) {
        let field = self.schema.fields.get(i);
        let name = match field {
            Some(field) => short_name(self.schema, field).to_owned(),
            None => match self.schema.fields.last().filter(|last| last.again) {
                Some(last) => short_name(self.schema, last).to_owned(),
                None => format!("field_{}", i + 1),
            },
        };
        self.out.push_str(&format!("{INDENT}{name} "));
        if self.paths.iter().any(|path| path.first() == Some(&i)) {
            let Form { paths, blocks, out, .. } = self;
            write_blocks(value, &mut vec![i], paths, *blocks, 4, out);
            out.push('\n');
            return;
        }
        let original = from_json(value);
        let typed = field.filter(|f| f.ty != "raw").and_then(|field| {
            let readable = typed_value(self.atlas, field, &original)?;
            let tidy = self.tidy(field, readable.clone());
            let back = encode_field(self.atlas, field, &from_text_numbers(tidy.clone()));
            Some(if back.as_ref() == Some(&original) { tidy } else { readable })
        });
        let mut shown = typed.unwrap_or(original);
        if let Value::Int(text) = &shown
            && name.starts_with("face_code")
        {
            shown = Value::Ident(hex(text));
        }
        let mut shown = self.named(shown, &mut vec![i]);
        if let Some(field) = field.or_else(|| self.schema.fields.last().filter(|last| last.again)) {
            shown = with_names(field, shown);
        }
        layout(&shown, 1, name.len() + 1, &mut self.out);
        self.out.push('\n');
    }

    /// The value without what says nothing: `itm_` before an item where only items go, packed parts that are 0.
    fn tidy(&self, field: &Field, value: Value) -> Value {
        match value {
            Value::Ident(id) => {
                let bare = match self.atlas.reference_for(&id) {
                    Some(_) => None,
                    None => self.atlas.resolve_ref(&id).and_then(|(_, entry)| entry.name.clone()),
                };
                Value::Ident(bare.filter(|_| field.ty.contains("ref:")).unwrap_or(id))
            }
            Value::List(items) => Value::List(items.into_iter().map(|item| self.tidy(field, item)).collect()),
            Value::Tuple(items) => Value::Tuple(items.into_iter().map(|item| self.tidy(field, item)).collect()),
            Value::Struct(pairs) => {
                let filler = field.filler.as_deref();
                let had_rest = pairs.iter().any(|(name, _)| name == "rest");
                let mut kept: Vec<(String, Value)> = pairs
                    .into_iter()
                    .filter(|(name, value)| match value {
                        Value::Int(text) if name == "rest" => Some(text.as_str()) != filler,
                        Value::Int(text) => text != "0",
                        Value::List(items) => !items.is_empty(),
                        Value::Ident(text) => text != "none",
                        _ => true,
                    })
                    .collect();
                if filler.is_some() && !had_rest {
                    kept.push(("rest".into(), Value::Int("0".into())));
                }
                for (name, value) in &mut kept {
                    if let Value::Int(text) = value
                        && name.contains("color")
                    {
                        *value = Value::Ident(hex(text));
                    }
                }
                if self.atlas.speaks() {
                    kept = said_parts(field, kept);
                }
                match kept.as_slice() {
                    [(name, Value::List(flags))] if field.parts.first().is_some_and(|part| part.name == *name) => Value::List(flags.clone()),
                    _ => Value::Struct(kept),
                }
            }
            other => other,
        }
    }

    /// Numbers the kit's source wrote by name get the name back.
    fn named(&self, value: Value, path: &mut Vec<usize>) -> Value {
        let mut each = |items: Vec<Value>| -> Vec<Value> {
            let mut out = Vec::with_capacity(items.len());
            for (n, item) in items.into_iter().enumerate() {
                path.push(n);
                out.push(self.named(item, path));
                path.pop();
            }
            out
        };
        match value {
            Value::List(items) => Value::List(each(items)),
            Value::Tuple(items) => Value::Tuple(each(items)),
            Value::Int(text) => {
                let at = path.iter().map(usize::to_string).collect::<Vec<_>>().join(".");
                let name = self.entry.names.get(&at).map(|name| name.replace(' ', ""));
                match name.filter(|name| constants_value(self.atlas, name).as_ref() == Some(&text)) {
                    Some(name) => Value::Ident(name.split('|').map(|name| self.atlas.said(name)).collect::<Vec<_>>().join("|")),
                    None => Value::Int(text),
                }
            }
            other => other,
        }
    }
}

enum Condition {
    None,
    Line(String),
    Lines(String),
}

/// The marks a dialog line may carry next to who is talked to (`header_dialogs.py`).
pub(super) const DIALOG_MARKS: &[&str] = &[
    "repeat_for_factions",
    "repeat_for_parties",
    "repeat_for_troops",
    "repeat_for_100",
    "repeat_for_1000",
    "auto_proceed",
    "multi_line",
];

/// Where a dialog line keeps the troop of `other(trp_x)` (`suf_other_bits`).
const OTHER: u32 = 20;

/// `mtef_visitor_source|mtef_team_1` as the number it is; `None` unless every name is a kit constant.
pub(super) fn constants_value(atlas: &Atlas, text: &str) -> Option<String> {
    let mut total = Big::zero();
    for name in text.split('|') {
        total = total.or(&constant_big(atlas, name)?);
    }
    Some(total.to_decimal())
}

/// What is in each value the game hands over at a moment (`ti_on_agent_hit`: an agent, an agent, a number).
fn handed_over(moment: &str) -> &'static [String] {
    static BOOK: std::sync::OnceLock<std::collections::HashMap<String, Vec<String>>> = std::sync::OnceLock::new();
    let book = BOOK.get_or_init(|| {
        let read: std::collections::HashMap<String, Json> = serde_json::from_str(include_str!("../../../../kit-meta/anlam/kancalar/ti.json")).expect("ti.json has a test");
        let kind = |given: &Json| given["tur"].as_str().unwrap_or_default().to_owned();
        read.into_iter().map(|(name, about)| (name, about["params"].as_array().map(|given| given.iter().map(kind).collect()).unwrap_or_default())).collect()
    });
    book.get(moment).map_or(&[], Vec::as_slice)
}

/// The kit's book of moments.
fn moment_book() -> &'static std::collections::HashMap<String, Json> {
    static BOOK: std::sync::OnceLock<std::collections::HashMap<String, Json>> = std::sync::OnceLock::new();
    BOOK.get_or_init(|| serde_json::from_str(include_str!("../../../../kit-meta/anlam/kancalar/ti.json")).expect("ti.json has a test"))
}

/// Which of the values of a moment the game takes back: its place from 1, or 0 when only a `result` is asked for.
fn takes_back(moment: &str) -> Option<usize> {
    Some(moment_book().get(moment)?["answer"].as_u64()? as usize)
}

/// Where a moment that never comes on the map belongs.
fn only_in(moment: &str) -> Option<&'static str> {
    let about = moment_book().get(moment)?;
    // the kit's header sets no limit for a few of them
    if about["anywhere"] == true {
        return None;
    }
    Some(match about["tablolar"][0].as_str()? {
        "mission_templates" => "a fight: `extend mission LeadCharge; begin on … do …; end;` for the battles in the field",
        "scene_props" => "a prop: `sceneProp … like …; begin on … do …; end;`",
        "items" => "an item: `item … like …; begin on … do …; end;`",
        "map_icons" => "a map icon: `mapIcon … like …; begin on … do …; end;`",
        "presentations" => "a `screen`",
        _ => return None,
    })
}

/// The lines before a block that say what the moment asks for, where the block has to do with it.
fn asked(moment: &str, names: &[String], text: &str) -> String {
    let says = |name: &str| uw_core::native::says(text, name);
    if !says("reg0") && !says("return") && !text.contains("trigger") && !text.contains("result_string") && !names.iter().any(|name| says(name)) {
        return String::new();
    }
    answers::marks(takes_back(moment), names)
}

/// [`given_lines`] for a moment of the game, with what each is where its name does not say so.
fn given_at(moment: &str, names: &[String]) -> String {
    let mut out = given_lines(names);
    for (name, kind) in names.iter().zip(handed_over(moment)) {
        let kind = match kind.as_str() {
            "number" | "bool" | "" => continue,
            "scene_prop" => "prop",
            kind => kind,
        };
        if name != "_" && uw_core::native::words::kind_of_name(name) != Some(kind) {
            out.insert_str(0, &format!("var {name} = {kind}\n"));
        }
    }
    out
}

/// What a trigger's head names, as the lines that fetch it.
fn given_lines(names: &[String]) -> String {
    names.iter().enumerate().filter(|(_, name)| *name != "_").map(|(n, name)| format!("{name} = trigger.param_{}\n", n + 1)).collect()
}

/// Conditions that must all hold, on one line.
fn joined(parts: &[&str]) -> String {
    let many = parts.len() > 1;
    let parts: Vec<String> = parts.iter().map(|part| if many && part.contains(" or ") { format!("({part})") } else { (*part).to_owned() }).collect();
    parts.join(" and ")
}

/// `168.0` is `168`.
fn number_text(value: &Json) -> Option<String> {
    let text = matches!(value, Json::Number(_)).then(|| value.to_string())?;
    Some(text.strip_suffix(".0").map(str::to_owned).unwrap_or(text))
}

/// A big number as the face generator shows it.
fn hex(decimal: &str) -> String {
    let Some(big) = Big::parse(decimal) else { return decimal.to_owned() };
    let digits: String = big.0.iter().rev().map(|limb| format!("{limb:08x}")).collect();
    let digits = digits.trim_start_matches('0');
    format!("0x{}", if digits.is_empty() { "0" } else { digits })
}

/// `0x…` back to a decimal number.
pub(super) fn from_hex(text: &str) -> Option<String> {
    let digits = text.strip_prefix("0x").filter(|digits| !digits.is_empty())?;
    let mut big = Big::zero();
    for c in digits.chars() {
        big = big.mul_small(16).add_small(c.to_digit(16)?);
    }
    Some(big.to_decimal())
}

/// Writes a value, its list broken over lines when it is too long for one.
fn layout(value: &Value, depth: usize, used: usize, out: &mut String) {
    let mut flat = String::new();
    write_value(value, &mut flat);
    let (open, close, parts): (char, char, Vec<String>) = match value {
        Value::List(items) => ('[', ']', items.iter().map(item_text).collect()),
        Value::Struct(pairs) => (
            '{',
            '}',
            pairs.iter().map(|pair| { let mut text = String::new(); write_struct(std::slice::from_ref(pair), &mut text); text[1..text.len() - 1].to_owned() }).collect(),
        ),
        _ => return out.push_str(&flat),
    };
    if 4 * depth + used + flat.len() <= WIDE {
        return out.push_str(&flat);
    }
    out.push(open);
    let own_lines = matches!(value, Value::List(items) if items.iter().all(|item| matches!(item, Value::Tuple(_) | Value::List(_))));
    let mut width = usize::MAX;
    for part in parts {
        if own_lines || width.saturating_add(part.len() + 2) > WIDE {
            out.push('\n');
            out.push_str(&INDENT.repeat(depth + 1));
            width = 4 * (depth + 1);
        } else {
            out.push(' ');
            width += 1;
        }
        out.push_str(&part);
        out.push(',');
        width += part.len() + 1;
    }
    out.push('\n');
    out.push_str(&INDENT.repeat(depth));
    out.push(close);
}

/// The records a record's fields point at, as `(table, index)`: `faction swadia`, an inventory, who is
/// talked to. What its code points at stands in the code as text.
pub fn field_references(atlas: &Atlas, schema: &Schema, value: &Json) -> Vec<(String, usize)> {
    fn names(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Ident(name) => out.push(name.clone()),
            Value::List(items) | Value::Tuple(items) => items.iter().for_each(|item| names(item, out)),
            Value::Struct(pairs) => pairs.iter().for_each(|(_, item)| names(item, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let Some(values) = items(value) else { return out };
    if schema.table == "dialogs" {
        let mask = |name: &str| atlas.constant(name).and_then(|c| c.value.as_u64()).unwrap_or(0);
        let number = values.first().and_then(Json::as_u64);
        if let Some(other) = number.map(|number| number >> OTHER).filter(|other| *other != 0) {
            out.push(("troops".to_owned(), other as usize));
        }
        if let Some(number) = number.filter(|n| n & mask("anyone") != mask("anyone")) {
            let table = if number & mask("party_tpl") != 0 { "party_templates" } else { "troops" };
            out.push((table.to_owned(), (number & mask("anyone")) as usize));
        }
        return out;
    }
    for (field, value) in schema.fields.iter().zip(values) {
        let parts = || field.parts.iter().any(|part| part.ty.as_deref().is_some_and(|ty| ty.contains("ref:")));
        if !field.ty.contains("ref:") && !parts() {
            continue;
        }
        let mut found = Vec::new();
        if let Some(typed) = typed_value(atlas, field, &from_json(value)) {
            names(&typed, &mut found);
        }
        for name in found {
            let reference = atlas.reference_for(&name).unwrap_or(&name).to_owned();
            if let Some((table, entry)) = atlas.resolve_ref(&reference) {
                out.push((table.to_owned(), entry.index));
            }
        }
    }
    out
}

/// What the reader makes of `0x…`.
fn from_text_numbers(value: Value) -> Value {
    match value {
        Value::Ident(text) => from_hex(&text).map(Value::Int).unwrap_or(Value::Ident(text)),
        Value::Struct(pairs) => Value::Struct(pairs.into_iter().map(|(name, value)| (name, from_text_numbers(value))).collect()),
        other => other,
    }
}

fn item_text(item: &Value) -> String {
    let mut text = String::new();
    write_seq('[', ']', std::slice::from_ref(item), &mut text);
    text[1..text.len() - 1].to_owned()
}

/// [`write_json_value`] for a [`Blocks`], which wants to know where a block is.
fn write_blocks(value: &Json, path: &mut Vec<usize>, paths: &[Vec<usize>], blocks: &mut dyn Blocks, indent: usize, out: &mut String) {
    let mut texts = Vec::new();
    collect_blocks(value, path, paths, blocks, &mut texts);
    let mut texts = texts.into_iter();
    write_json_value(value, path, paths, &mut |_| texts.next().unwrap_or_default(), indent, out);
}

fn collect_blocks(value: &Json, path: &mut Vec<usize>, paths: &[Vec<usize>], blocks: &mut dyn Blocks, out: &mut Vec<String>) {
    if paths.iter().any(|block| block == path) {
        out.push(blocks.text(path, value, None).0);
        return;
    }
    for (n, item) in items(value).into_iter().flatten().enumerate() {
        path.push(n);
        collect_blocks(item, path, paths, blocks, out);
        path.pop();
    }
}

// ---- reading ---------------------------------------------------------------------------------------------

/// Where the parser stands, to come back to.
struct Mark<'t> {
    chars: std::str::Chars<'t>,
    peeked: Option<char>,
    line: usize,
    col: usize,
}

impl<'t> Parser<'t, '_> {
    fn mark(&self) -> Mark<'t> {
        Mark { chars: self.chars.clone(), peeked: self.peeked, line: self.line, col: self.col }
    }

    fn back(&mut self, mark: Mark<'t>) {
        (self.chars, self.peeked, self.line, self.col) = (mark.chars, mark.peeked, mark.line, mark.col);
    }

    /// Takes `word` if it comes next.
    fn take(&mut self, word: &str) -> bool {
        let mark = self.mark();
        self.skip_gaps();
        if self.word() == word {
            return true;
        }
        self.back(mark);
        false
    }

    fn expect(&mut self, what: char) -> Result<(), String> {
        self.skip_gaps();
        let line = self.line;
        match self.bump() {
            Some(c) if c == what => Ok(()),
            Some(c) => Err(format!("line {line}: expected `{what}`, found `{c}`")),
            None => Err(format!("line {line}: expected `{what}`")),
        }
    }

    fn quoted(&mut self, what: &str) -> Result<String, String> {
        self.skip_gaps();
        if self.peek() != Some('"') {
            return Err(format!("line {}: expected {what} in quotes", self.line));
        }
        self.string(self.line)
    }

    fn needed_word(&mut self, what: &str) -> Result<String, String> {
        self.skip_gaps();
        let word = self.word();
        if word.is_empty() { Err(format!("line {}: expected {what}", self.line)) } else { Ok(word) }
    }

    /// [`Parser::code`] for a text that `first`, lines the file has no place for, go before.
    fn code_after(&mut self, first: &str, text: &str, (line, col): (usize, usize)) -> Result<Value, String> {
        let marks = match &self.moment {
            Some((moment, names)) => asked(moment, names, text),
            None => String::new(),
        };
        if first.is_empty() && marks.is_empty() {
            return self.code(None, text, (line, col));
        }
        let first = &format!("{marks}{first}");
        // a `when` at the start has to stay there
        let more = first.matches('\n').count();
        let joined = match text.strip_prefix("when ") {
            Some(rest) => format!("when {first}{rest}"),
            None => format!("{first}{text}"),
        };
        let compile = self.compile.as_mut().ok_or_else(|| format!("line {line}: code cannot be read here"))?;
        compile(&joined).map(Value::Block).map_err(|error| {
            let own = error.strip_prefix("line ").and_then(|rest| rest.split_once(':')).and_then(|(n, rest)| Some((n.parse::<usize>().ok()?, rest)));
            match own {
                Some((n, rest)) if n > more => shift_position(format!("line {}:{rest}", n - more), line, col),
                _ => format!("line {line}: {}", own.map_or(error.as_str(), |(_, rest)| rest.trim_start())),
            }
        })
    }

    /// Compiles `first` (a line of its own) and the text after it, which starts at `line`:`col`.
    fn code(&mut self, first: Option<&str>, text: &str, (line, col): (usize, usize)) -> Result<Value, String> {
        let Some(compile) = self.compile.as_mut() else {
            return Err(format!("line {line}: code cannot be read here"));
        };
        let joined;
        let (text, line) = match first {
            Some(first) => {
                joined = format!("{first}\n{text}");
                (joined.as_str(), line.saturating_sub(1))
            }
            None => (text, line),
        };
        compile(text).map(Value::Block).map_err(|error| shift_position(error, line, col))
    }

    /// The rest of a condition on this line: up to the `{` of its body, or the end of the line.
    fn condition_text(&mut self) -> String {
        let mut text = String::new();
        let mut quoted = false;
        while let Some(c) = self.peek() {
            if c == '\n' || c == '{' && !quoted {
                break;
            }
            self.bump();
            text.push(c);
            match c {
                '"' => quoted = !quoted,
                '\\' if quoted => text.extend(self.bump()),
                _ => {}
            }
            if !quoted && text.ends_with("//") {
                text.truncate(text.len() - 2);
                while self.peek().is_some_and(|c| c != '\n') {
                    self.bump();
                }
            }
        }
        text
    }

    /// After the word `when`: a condition on the line, or `{ … }`.
    fn when(&mut self) -> Result<Value, String> {
        let Code { text, at } = self.when_code()?;
        self.code(None, &text, at)
    }

    fn when_code(&mut self) -> Result<Code, String> {
        self.skip_spaces();
        if self.peek() == Some('{') {
            self.bump();
            // the text begins with `when`: its lines may be conditions
            let at = (self.line, self.col.saturating_sub("when ".len()).max(1));
            return Ok(Code { text: format!("when {}", self.block_text()?), at });
        }
        // the word `require ` takes the columns of `when `, which is three shorter
        let at = (self.line, self.col.saturating_sub("require ".len()).max(1));
        let text = self.condition_text();
        if text.trim().is_empty() {
            return Err(format!("line {}: expected a condition after `when`", at.0));
        }
        Ok(Code { text: format!("require {}", text.trim_end()), at })
    }

    /// A block and the text shown right after it, which may say the block's values: `{center.name}`.
    /// Answers the block that fetches them, and the text with the registers the game fills in.
    fn said(&mut self, code: Option<Code>, said: String, line: usize) -> Result<(Value, String), String> {
        let code = code.unwrap_or(Code { text: String::new(), at: (line, 1) });
        if !said.contains('{') {
            return Ok((self.code(None, &code.text, code.at)?, said));
        }
        let own = code.text.matches('\n').count() + 1;
        let joined = format!("{}\n{}", code.text, said_line(&said));
        let compile = self.compile.as_mut().ok_or_else(|| format!("line {line}: code cannot be read here"))?;
        let block = compile(&joined).map_err(|error| {
            let at = error.strip_prefix("line ").and_then(|rest| rest.split_once(':')).and_then(|(n, rest)| Some((n.parse::<usize>().ok()?, rest)));
            match at {
                Some((n, rest)) if n > own => format!("line {line}:{rest}"),
                _ => shift_position(error, code.at.0, code.at.1),
            }
        })?;
        let mut ops = crate::parse_ops(&block).unwrap_or_default();
        let text = ops.pop().and_then(|op| match op.args.into_iter().next() {
            Some(crate::RawArg::Str(text)) => text.strip_prefix('@').map(str::to_owned),
            _ => None,
        });
        Ok((Value::Block(ops_to_json(&ops)), text.unwrap_or(said)))
    }

    /// `[when …] { [when { … }] body }`: the condition and the body.
    fn arm(&mut self, given: &str) -> Result<(Value, Value), String> {
        self.arm_with(given, None)
    }

    /// [`Parser::arm`]; with `asked` the condition's code is put there, not compiled.
    fn arm_with(&mut self, given: &str, mut asked: Option<&mut Option<Code>>) -> Result<(Value, Value), String> {
        let mut when = |p: &mut Self| match &mut asked {
            Some(asked) => {
                **asked = Some(p.when_code()?);
                Ok(empty_block())
            }
            None => p.when(),
        };
        let mut cond = if self.take("when") { Some(when(self)?) } else { None };
        self.expect('{')?;
        let mark = self.mark();
        if cond.is_none() && self.take("when") {
            self.skip_gaps();
            if self.peek() == Some('{') {
                cond = Some(when(self)?);
            } else {
                self.back(mark);
            }
        }
        let at = (self.line, self.col);
        let text = self.block_text()?;
        let body = self.code_after(given, &text, at)?;
        Ok((cond.unwrap_or_else(empty_block), body))
    }

    fn number(&mut self, what: &str) -> Result<Value, String> {
        let line = self.line;
        let word = self.needed_word(what)?;
        number(&word).ok_or_else(|| format!("line {line}: expected {what}, found `{word}`"))
    }

    /// A trigger whose first word (`every` or `on`) is already read.
    fn trigger(&mut self, atlas: &Atlas, first: &str, kind: Trigger, table: &str) -> Result<Value, String> {
        let line = self.line;
        let mut moment = "";
        let interval = if first == "on" {
            let name = self.needed_word("what happens (`on before_mission_start`)")?;
            let constant = [format!("ti_on_{name}"), format!("ti_{name}")].iter().find_map(|name| atlas.constant(name));
            match constant {
                Some(constant) => {
                    moment = &constant.name;
                    if matches!(table, "simple_triggers" | "triggers")
                        && let Some(place) = only_in(moment)
                    {
                        return Err(format!("line {line}: nobody would hear of `on {}` here, on the map; it is said inside {place}", uw_core::pascal::camel(&name, false)));
                    }
                    from_json(&constant.value)
                }
                None if name.starts_with("key.") || name.starts_with("key_") || name.contains("press") => {
                    let key = name.strip_prefix("key.").and_then(|rest| rest.split('.').next()).filter(|key| *key != "pressed" && *key != "clicked").unwrap_or("x");
                    return Err(format!("line {line}: a key is asked in every frame: `every frame do if key.{}.clicked then …`", uw_core::pascal::camel(key, false)));
                }
                None if let Some(does) = in_the_world(&name) => return Err(format!("line {line}: `on {}` is no moment of the game's; it is told with {does}", uw_core::pascal::camel(&name, false))),
                None => {
                    let near: Vec<String> = uw_atlas::near::near(&name, moments(atlas)).iter().map(|name| format!("`on {name}`")).collect();
                    let near = if near.is_empty() { String::new() } else { format!("; there is {}", near.join(", ")) };
                    return Err(format!("line {line}: the game has no moment called `{name}`{near}"));
                }
            }
        } else if self.take("frame") {
            Value::Int("0".into())
        } else {
            let n = self.number("how often (`every 3 seconds`)")?;
            let (here, bigger) = if unit(table) == "hour" { ("`hours` or `days`", ("day", 24.0)) } else { ("`seconds` or `minutes`", ("minute", 60.0)) };
            let word = self.needed_word(here)?;
            let said = word.strip_suffix('s').unwrap_or(&word);
            match said {
                _ if said == unit(table) => n,
                _ if said == bigger.0 => times(&n, bigger.1),
                "second" | "minute" => return Err(format!("line {line}: time on the map is counted in {here}; `{word}` pass only in a scene")),
                "hour" | "day" => return Err(format!("line {line}: time in a scene is counted in {here}; `{word}` pass only on the map")),
                _ => return Err(format!("line {line}: expected {here}, found `{word}`")),
            }
        };
        let mut given = Vec::new();
        if first == "on" {
            self.skip_spaces();
            if self.peek() == Some('(') {
                self.bump();
                loop {
                    given.push(self.needed_word("a name for what the game hands over")?);
                    self.skip_spaces();
                    match self.bump() {
                        Some(',') => {}
                        Some(')') => break,
                        _ => return Err(format!("line {line}: expected `,` or `)`: `on agent_killed_or_wounded(dead, killer)`")),
                    }
                }
            }
        }
        self.moment = Some((moment.to_owned(), given.clone()));
        let out = self.trigger_rest(interval, &given_at(moment, &given), kind);
        self.moment = None;
        out
    }

    /// A trigger from behind its moment on.
    fn trigger_rest(&mut self, interval: Value, given: &str, kind: Trigger) -> Result<Value, String> {
        let zero = || Value::Int("0".into());
        let (mut delay, mut again) = (zero(), zero());
        if kind == Trigger::Full {
            if self.take("delay") {
                delay = self.number("the delay")?;
            }
            if self.take("once") {
                again = Value::Float(format!("{ONCE}.0"));
            } else if self.take("rearm") {
                again = self.number("the re-arm time")?;
            }
        }
        if kind == Trigger::Full {
            // a condition that asks for what the game hands over (`when damage > 5`) stands in the body: only there
            // the names are known. A trigger that rests after its turn would then rest without having had one.
            let mark = self.mark();
            if self.take("when") {
                let cond = self.when_code()?;
                let names = self.moment.iter().flat_map(|(_, names)| names);
                if names.into_iter().any(|name| uw_core::native::says(&cond.text, name)) {
                    if [&delay, &again].iter().any(|time| !matches!(time, Value::Int(n) if n == "0")) {
                        return Err(format!("line {}: a trigger that waits or runs `once` cannot ask here for what the game hands over; ask with `if` inside it", cond.at.0));
                    }
                    let body = self.asked_body(given, Some(cond))?;
                    return Ok(Value::Tuple(vec![interval, delay, again, empty_block(), body]));
                }
                self.back(mark);
            }
            let (cond, body) = self.arm(given)?;
            return Ok(Value::Tuple(vec![interval, delay, again, cond, body]));
        }
        // this kind has one block: what it asks stands at its start
        let cond = if self.take("when") { Some(self.when_code()?) } else { None };
        let body = self.asked_body(given, cond)?;
        Ok(Value::Tuple(vec![interval, body]))
    }

    /// The one block of a trigger, with what was asked before it as its first lines.
    fn asked_body(&mut self, given: &str, cond: Option<Code>) -> Result<Value, String> {
        self.expect('{')?;
        let at = (self.line, self.col);
        let text = self.block_text()?;
        match cond {
            None => self.code_after(given, &text, at),
            Some(cond) => {
                // the lines between the two keep their places
                let gap = at.0.saturating_sub(cond.at.0 + cond.text.matches('\n').count()).saturating_sub(usize::from(text.starts_with('\n')));
                let joined = format!("{}{}\n{text}", cond.text, "\n".repeat(gap));
                let shift = usize::from(!text.starts_with('\n') && gap == 0);
                let joined = if text.starts_with('\n') { joined.replacen(&format!("\n{text}"), &text, 1) } else { joined };
                self.code_after(given, &joined, (cond.at.0 - shift.min(cond.at.0 - 1), cond.at.1))
            }
        }
    }

    /// A `spawn` line, its first word read.
    fn spawn(&mut self, atlas: &Atlas, field: &Field) -> Result<Value, String> {
        let place = self.number("the number of the place in the scene (`spawn 4 [attackers]`)")?;
        let mut out = vec![place, Value::Int("0".into()), Value::Int("0".into()), Value::Int("0".into()), Value::Int("1".into()), Value::List(Vec::new())];
        loop {
            self.skip_spaces();
            let line = self.line;
            let mark = self.mark();
            let word = if self.peek() == Some('[') { String::new() } else { self.word() };
            let at = match word.as_str() {
                "" if self.peek() == Some('[') => 1,
                "outfit" => 2,
                "ai" => 3,
                "count" => {
                    out[4] = self.number("how many")?;
                    continue;
                }
                "items" => 5,
                _ => {
                    self.back(mark);
                    return Ok(Value::Tuple(out));
                }
            };
            self.skip_spaces();
            let Value::List(names) = self.value()? else { return Err(format!("line {line}: expected names in `[ ]`")) };
            if at == 5 {
                let items = names.iter().map(|item| encode_ref(atlas, "items", field, item).ok_or_else(|| format!("line {line}: there is no item called `{}`", item_text(item))));
                out[5] = Value::List(items.collect::<Result<_, _>>()?);
                continue;
            }
            let mut total = Big::zero();
            for name in &names {
                let said = item_text(name);
                let start = SPAWN_FLAGS[at - 1].1;
                let flag = constant_big(atlas, &format!("{start}{said}")).ok_or_else(|| format!("line {line}: a spawn has no mark called `{said}`"))?;
                total = total.or(&flag);
            }
            out[at] = Value::Int(total.to_decimal());
        }
    }

    fn option(&mut self) -> Result<Value, String> {
        let id = self.needed_word("the option's name")?;
        if id == "for" {
            return Err(format!("line {}: a menu cannot make an option for each thing of a list; a screen can: `list town in towns at (50, 100) size (900, 500) do`", self.line));
        }
        let text = self.quoted("what the option says")?;
        let line = self.line;
        let door = if self.take("door") { Some(self.quoted("the door's name")?) } else { None };
        let mut asked = None;
        let shows = text.contains('{') && self.compile.is_some();
        let (mut cond, body) = self.arm_with("", shows.then_some(&mut asked))?;
        // the game asks an option's condition right before it shows its text: what the text says is worked out there
        let mut text = text;
        let alone = |p: &mut Self| p.said(None, text.clone(), line).ok().filter(|(block, _)| *block == empty_block());
        if shows {
            (cond, text) = match alone(self) {
                Some((_, said)) => (asked.map(|code| self.code(None, &code.text, code.at)).transpose()?.unwrap_or_else(empty_block), said),
                None => self.said(asked, text, line)?,
            };
        }
        let mut parts = vec![Value::Str(id), cond, Value::Str(text), body];
        parts.extend(door.map(Value::Str));
        Ok(Value::Tuple(parts))
    }

    fn dialog(&mut self, atlas: &Atlas, from: String) -> Result<(String, Vec<Value>), String> {
        self.expect('>')?;
        let to = self.needed_word("the state the talk goes on in")?;
        self.expect('{')?;
        let mask = |name: &str| atlas.constant(name).and_then(|c| c.value.as_u64()).unwrap_or(0);
        let (mut who, mut marks) = (mask("anyone"), 0);
        // somebody the project adds: their number is known once every record is
        let mut own: Option<String> = None;
        let (mut cond, mut said, mut body, mut voice) = (None, None, None, None);
        loop {
            self.skip_gaps();
            let line = self.line;
            if self.peek() == Some('}') {
                self.bump();
                break;
            }
            let again = |seen: bool, word: &str| if seen { Err(format!("line {line}: `{word}` appears twice")) } else { Ok(()) };
            let word = self.word();
            match word.as_str() {
                "with" => {
                    let name = self.needed_word("who is talked to")?;
                    if name != "anyone" {
                        own = None;
                        match partner(atlas, &name) {
                            Some((index, flag)) => who = index | if flag { mask("party_tpl") } else { 0 },
                            None if name.starts_with("troop.") => (who, own) = (0, Some(name)),
                            None if name.starts_with("party_template.") => (who, own) = (mask("party_tpl"), Some(name)),
                            None => return Err(format!("line {line}: there is nobody called `{name}` (write `troop.<name>` or `party_template.<name>`)")),
                        }
                    }
                    self.skip_spaces();
                    if self.peek() == Some('[') {
                        self.bump();
                        for mark in self.items(']')? {
                            match &mark {
                                Value::Ident(name) if DIALOG_MARKS.contains(&name.as_str()) => marks |= mask(name),
                                Value::Ident(name) if name.starts_with("troop.") => match partner(atlas, name) {
                                    Some((index, false)) => marks |= index << OTHER,
                                    _ => return Err(format!("line {line}: there is nobody called `{name}` to say this")),
                                },
                                _ => return Err(format!("line {line}: expected one of: {}, or somebody else who says it (`troop.<name>`)", DIALOG_MARKS.join(", "))),
                            }
                        }
                    }
                }
                "when" => {
                    again(cond.is_some(), "when")?;
                    cond = Some(self.when_code()?);
                }
                "say" | "reply" => {
                    again(said.is_some(), &word)?;
                    if word == "reply" {
                        marks |= mask("plyr");
                    }
                    said = Some((self.quoted("what is said")?, line));
                }
                "voice" => voice = Some(self.quoted("the sound file")?),
                "do" => {
                    again(body.is_some(), "do")?;
                    self.expect('{')?;
                    let at = (self.line, self.col);
                    let text = self.block_text()?;
                    body = Some(self.code(None, &text, at)?);
                }
                "" => return Err(format!("line {line}: expected `with`, `when`, `say`, `reply`, `do` or `}}`")),
                other => {
                    return Err(format!("line {line}: a dialog line has no `{other}`; it has `with`, `when`, `say` or `reply`, `do`, `voice`"));
                }
            }
        }
        let Some((said, line)) = said else {
            return Err(format!("line {}: nothing is said here: add `say \"…\"`, or `reply \"…\"` when the player says it", self.line));
        };
        let (cond, said) = self.said(cond, said, line)?;
        let id = format!("dlga_{from}:{to}");
        let mut values = vec![
            match own {
                Some(name) => {
                    let (head, id) = name.split_once('.').unwrap_or(("", &name));
                    own_ref(if head == "troop" { "troops" } else { "party_templates" }, id, who | marks)
                }
                None => Value::Int((who | marks).to_string()),
            },
            Value::Str(from),
            cond,
            Value::Str(said),
            Value::Str(to),
            body.unwrap_or_else(empty_block),
        ];
        values.extend(voice.map(Value::Str));
        Ok((id, values))
    }
}

fn empty_block() -> Value {
    Value::Block(ops_to_json(&[]))
}

/// Stands for the number of a record the project adds, which is known once every record is read. No text a
/// person writes begins so.
const OWN: &str = "\u{1}own ";

/// `my_guard` of `troops`, still without its number; `marks` are or-ed into it.
pub(super) fn own_ref(table: &str, id: &str, marks: u64) -> Value {
    Value::Str(format!("{OWN}{table} {id} {marks}"))
}

pub(super) fn owned(text: &str) -> Option<(&str, &str, u64)> {
    let mut words = text.strip_prefix(OWN)?.split(' ');
    Some((words.next()?, words.next()?, words.next()?.parse().ok()?))
}

/// The records of the project's own that a value names: `(table, id)`.
pub fn own_refs<'v>(value: &'v Json, out: &mut Vec<(&'v str, &'v str)>) {
    match value {
        Json::String(text) => out.extend(owned(text).map(|(table, id, _)| (table, id))),
        Json::Array(items) => items.iter().for_each(|item| own_refs(item, out)),
        Json::Object(map) => map.values().for_each(|item| own_refs(item, out)),
        _ => {}
    }
}

/// Puts the numbers in. `find` gives the place of a record in its table.
pub fn place_own_refs(value: &mut Json, find: &dyn Fn(&str, &str) -> Option<usize>) -> Result<(), String> {
    match value {
        Json::String(text) => {
            if let Some((table, id, marks)) = owned(text) {
                let at = find(table, id).ok_or_else(|| format!("nothing in {table} is called `{id}`"))?;
                *value = Json::from(marks | at as u64);
            }
            Ok(())
        }
        Json::Array(items) => items.iter_mut().try_for_each(|item| place_own_refs(item, find)),
        Json::Object(map) => map.values_mut().try_for_each(|item| place_own_refs(item, find)),
        _ => Ok(()),
    }
}

/// `troop.arena_master` as its table number, and whether it is a party template.
fn partner(atlas: &Atlas, name: &str) -> Option<(u64, bool)> {
    let (head, name) = name.split_once('.')?;
    let (tag, template) = match head {
        "troop" => ("trp_", false),
        "party_template" => ("pt_", true),
        _ => return None,
    };
    let reference = atlas.reference_for(name).filter(|r| r.starts_with(tag)).map(str::to_owned).unwrap_or_else(|| format!("{tag}{name}"));
    Some((atlas.resolve_ref(&reference)?.1.index as u64, template))
}

/// A record whose header already says it is in this form. The kind and id are read; `None` leaves the parser
/// where it was, for the fields to be read.
pub(super) fn parse_special(p: &mut Parser<'_, '_>, atlas: &Atlas, schema: &Schema, id: &str) -> Result<Option<(String, Vec<Value>)>, String> {
    let mark = p.mark();
    p.skip_gaps();
    let bare = parsed_id(Some(atlas), schema, id);
    match schema.table.as_str() {
        "strings" if p.peek() == Some('"') => {
            let text = p.string(p.line)?;
            return Ok(Some((bare.clone(), vec![Value::Str(bare), Value::Str(text)])));
        }
        "scripts" if matches!(p.peek(), Some('(' | '{')) => {
            let mut params = String::new();
            if p.peek() == Some('(') {
                p.bump();
                let line = p.line;
                loop {
                    match p.bump() {
                        Some(')') => break,
                        Some(c) if c != '{' && c != '\n' => params.push(c),
                        _ => return Err(format!("line {line}: expected `)` after the script's parameters")),
                    }
                }
            }
            p.expect('{')?;
            let at = (p.line, p.col);
            let text = p.block_text()?;
            let mut words = text.split_whitespace();
            if params.is_empty() && words.next() == Some("id") && words.nth(1) == Some("operation_block") {
                p.back(mark);
                return Ok(None);
            }
            let first = (!params.trim().is_empty()).then(|| format!("params {}", params.trim()));
            let body = p.code(first.as_deref(), &text, at)?;
            return Ok(Some((bare.clone(), vec![Value::Str(bare), body])));
        }
        "simple_triggers" | "triggers" if p.peek() != Some('{') => {
            let kind = trigger_of(&schema.table).expect("both hold triggers");
            let line = p.line;
            let first = p.word();
            if first != "every" && first != "on" {
                return Err(format!("line {line}: expected `every …` after `{} {id}`", schema.kind));
            }
            let Value::Tuple(values) = p.trigger(atlas, &first, kind, &schema.table)? else { unreachable!("a trigger is a tuple") };
            return Ok(Some((bare, values)));
        }
        // the id word takes the `-` of `->` when no space stands before it
        "dialogs" if p.peek() == Some('-') || p.peek() == Some('>') && id.ends_with('-') => {
            if p.peek() == Some('-') {
                p.bump();
            }
            return p.dialog(atlas, id.trim_end_matches('-').to_owned()).map(Some);
        }
        _ => {}
    }
    p.back(mark);
    Ok(None)
}

/// Compiles a menu's `on open` together with the menu's text, once both are read.
pub(super) fn menu_text(p: &mut Parser<'_, '_>, schema: &Schema, values: &mut [Option<Value>], line: usize) -> Result<(), String> {
    let at = |name: &str| schema.fields.iter().position(|f| f.name == name);
    let (Some(text), Some(open)) = (at("text"), at("operations")) else { return Ok(()) };
    let code = p.open.take();
    let written_as_field = code.is_none() && values.get(open).is_some_and(Option::is_some);
    if let Some(Some(Value::Str(said))) = values.get(text).filter(|_| !written_as_field && p.compile.is_some()) {
        let (block, said) = p.said(code, said.clone(), line)?;
        values[open] = Some(block);
        values[text] = Some(Value::Str(said));
    } else if let Some(Code { text, at }) = code {
        values[open] = Some(p.code(None, &text, at)?);
    }
    Ok(())
}

/// The words a record's body may hold next to its fields: an `option`, `on open`, a trigger. Answers the
/// field it belongs to and its value there.
pub(super) fn parse_member(p: &mut Parser<'_, '_>, atlas: &Atlas, schema: &Schema, word: &str, next: usize) -> Result<Option<(usize, Value, bool)>, String> {
    let field = |name: &str| schema.fields.iter().position(|f| f.name == name);
    if schema.table == "menus" {
        return Ok(match word {
            "option" => Some((field("options").unwrap_or(5), p.option()?, true)),
            "on" => {
                let line = p.line;
                let what = p.needed_word("`open`")?;
                if what != "open" {
                    return Err(format!("line {line}: a menu has `on open`, not `on {what}`"));
                }
                p.expect('{')?;
                let at = (p.line, p.col);
                p.open = Some(Code { text: p.block_text()?, at });
                Some((field("operations").unwrap_or(4), empty_block(), false))
            }
            _ => None,
        });
    }
    if schema.table == "mission_templates" && word == "spawn" {
        let at = field("spawn_records").unwrap_or(next);
        return Ok(Some((at, p.spawn(atlas, &schema.fields[at])?, true)));
    }
    let Some(kind) = trigger_of(&schema.table).filter(|_| matches!(word, "on" | "every")) else { return Ok(None) };
    Ok(Some((field("triggers").unwrap_or(next), p.trigger(atlas, word, kind, &schema.table)?, true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_with_better_names_is_known() {
        let all = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records")).expect("the folder is there");
        let texts = all.map(|file| std::fs::read_to_string(file.expect("a file").path()).expect("reads").replace("\r\n", "\n"));
        for text in texts.filter(|text| text.contains("\ncalled = ")) {
            assert!(CALLED.iter().any(|known| known.replace("\r\n", "\n") == text), "not in CALLED: {}", &text[..200]);
        }
        assert_eq!(one_name("sound", "field_3"), "files");
        assert_eq!(one_name("troop", "flags"), "flags");
    }
}
