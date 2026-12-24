//! What a card says beyond the kit's own fields (`kingdom MyLand; begin king := …; towns := […]; end;`), put where
//! the game looks for it. Which lists go hand in hand is data, `kit-meta/links.toml`; this file knows only the
//! ways a thing can be tied to another one: a value set when the game starts, a partner at the same place of
//! another list, and what is said on the other one's card.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value as Json;
use uw_atlas::Atlas;

use super::place::{name_of, Place};
use crate::records::Schema;

/// What the game's own records are called.
pub const RECORDS: [&str; 27] = [
    "animation", "dialog", "faction", "info_page", "item", "map_icon", "menu", "mesh", "mission_template", "track", "particle_system", "party", "party_template",
    "postfx_param", "presentation", "quest", "scene_prop", "scene", "script", "simple_trigger", "skill", "skin", "sound", "string", "tableau_material", "trigger", "troop",
];

#[derive(Debug, Deserialize)]
struct Book {
    card: Vec<Kind>,
    list: Vec<List>,
    #[serde(default)]
    watched: Vec<Watched>,
}

/// A group the game looks after by itself.
#[derive(Debug, Deserialize)]
struct Watched {
    table: String,
    group: String,
    /// what does not happen to those outside
    missed: String,
}

/// A note for each new record that stands outside a group the game looks after.
pub fn unwatched(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>) -> Vec<String> {
    let mut out = Vec::new();
    for watched in &book().watched {
        let (Some(values), Some(table)) = (records.get(&watched.table), atlas.tables.get(&watched.table)) else { continue };
        let Ok(end) = super::place::end_of(atlas, &watched.table, &watched.group) else { continue };
        let theirs: HashSet<&str> = table.entries.iter().filter_map(|entry| entry.name.as_deref()).collect();
        // a quest of the modder's own counts its days itself
        let lives = |name: &str| watched.table == "quests" && records.get("scripts").is_some_and(|scripts| scripts.iter().any(|script| name_of(script) == Some(&format!("{name}_quest_begun"))));
        let behind = values.iter().filter_map(name_of).skip_while(|name| *name != end).filter(|name| !theirs.contains(name) && !lives(name));
        out.extend(behind.map(|name| {
            let (name, group) = (uw_core::pascal::camel(name, true), uw_core::pascal::camel(&watched.group, true));
            format!("note: {name} is not one of `{group}`, so {}; for that write `group := {group};` in it (a saved game from before will not fit)", watched.missed)
        }));
    }
    out
}

/// A note for each new screen, menu and fight that nothing in the whole mod opens: it is right, and nobody will see it.
pub fn unopened(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>) -> Vec<String> {
    fn mentions(value: &Json, whole: &str) -> bool {
        match value {
            Json::String(text) => text == whole,
            Json::Array(items) => items.iter().any(|item| mentions(item, whole)),
            Json::Object(map) => map.values().any(|item| mentions(item, whole)),
            _ => false,
        }
    }
    let mut out = Vec::new();
    for (table, prefix, said, how) in [("presentations", "prsnt_", "screen", ".start"), ("menus", "mnu_", "menu", ".jump"), ("mission_templates", "mt_", "fight", ".jump")] {
        let (Some(values), Some(known)) = (records.get(table), atlas.tables.get(table)) else { continue };
        let theirs: HashSet<&str> = known.entries.iter().filter_map(|entry| entry.name.as_deref()).collect();
        for name in values.iter().filter_map(name_of).filter(|name| !theirs.contains(name)) {
            let whole = format!("{prefix}{name}");
            // what it says of itself opens nothing
            let elsewhere = |(other, record): (&String, &Json)| !(other == table && name_of(record) == Some(name)) && mentions(record, &whole);
            if records.iter().flat_map(|(other, records)| records.iter().map(move |record| (other, record))).any(elsewhere) {
                continue;
            }
            let name = uw_core::pascal::camel(name, true);
            let hud = if table == "presentations" { format!(", or `hud {name} over LeadCharge;` for a hud of the field battle") } else { String::new() };
            out.push(format!("note: nothing opens the {said} `{name}`, so nobody will see it; write `{name}{how};` where it should come up{hud}"));
        }
    }
    out
}

/// One note for the procedures of the mod's own that nothing calls. `added`: the text of the pieces that were added,
/// which may bring more than is used. The engine calls `game_…` itself.
pub fn uncalled(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, added: &str) -> Option<String> {
    fn called<'v>(value: &'v Json, out: &mut HashSet<&'v str>) {
        match value {
            Json::String(text) => out.extend(text.strip_prefix("script_")),
            Json::Array(items) => items.iter().for_each(|item| called(item, out)),
            Json::Object(map) => map.values().for_each(|item| called(item, out)),
            _ => {}
        }
    }
    let theirs: HashSet<&str> = atlas.tables.get("scripts")?.entries.iter().filter_map(|entry| entry.name.as_deref()).collect();
    let words: HashSet<String> = added.split(|c: char| !c.is_alphanumeric() && c != '_').map(uw_core::pascal::snake).collect();
    let piece = |name: &str| words.contains(uw_core::native::text_answer(name).map_or(name, |(short, _)| short));
    let own: Vec<&str> = records.get("scripts")?.iter().filter_map(name_of).filter(|name| !theirs.contains(name) && !name.starts_with("game_") && !name.starts_with("wse_") && !piece(name)).collect();
    if own.is_empty() {
        return None;
    }
    let mut asked = HashSet::new();
    for (table, records) in records {
        for record in records {
            // a procedure that calls itself is not called by that
            let mut here = HashSet::new();
            called(record, &mut here);
            if table == "scripts" {
                name_of(record).map(|name| here.remove(name));
            }
            asked.extend(here);
        }
    }
    let idle: Vec<String> = own.into_iter().filter(|name| !asked.contains(name)).map(|name| format!("`{}`", uw_core::pascal::camel(&uw_core::pascal::names::as_said(uw_core::native::text_answer(name).map_or(name, |(short, _)| short)), true))).collect();
    let more = idle.len().saturating_sub(5);
    let said = idle.get(..5.min(idle.len()))?.join(", ");
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    (!idle.is_empty()).then(|| format!("note: nothing in the mod calls {said}{more}; the lines inside run only when they are called"))
}

/// A kind of card the game has no kind of record for.
#[derive(Debug, Deserialize)]
pub struct Kind {
    pub word: String,
    /// the kind of record it is
    pub is: String,
    pub group: String,
    #[serde(default)]
    also: BTreeMap<String, String>,
    #[serde(default)]
    gives: Vec<String>,
    #[serde(default)]
    needs: Vec<String>,
    #[serde(default)]
    usual: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct List {
    first: String,
    end: String,
    most: Option<usize>,
    beside: Vec<Beside>,
    counted: Option<Counted>,
}

/// A number in the game's code that is how many a list has.
#[derive(Debug, Deserialize)]
struct Counted {
    script: String,
    op: String,
    number: usize,
}

#[derive(Debug, Deserialize)]
struct Beside {
    property: String,
    first: String,
    #[serde(default = "one")]
    every: usize,
    /// a record of its own, which the game also keeps in a slot
    #[serde(default)]
    slot: bool,
}

fn one() -> usize {
    1
}

fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(|| toml::from_str(include_str!("../../../../kit-meta/links.toml")).expect("kit-meta/links.toml has a test"))
}

/// The card a file may begin with this word.
pub fn kind(word: &str) -> Option<&'static Kind> {
    book().card.iter().find(|kind| kind.word == word)
}

impl Kind {
    /// Fills in what a new card leaves unsaid and the game cannot do without.
    pub(super) fn fill(&self, record: &mut String) {
        let said = |word: &str| record.lines().any(|line| line.trim_start().strip_prefix(word).is_some_and(|rest| rest.starts_with(' ')));
        let missing: String = self.usual.iter().filter(|(word, _)| !said(word)).map(|(word, value)| format!(" {word} {value}\n")).collect();
        // before the last brace, so every line said stays where it was
        if let Some(end) = record.rfind('}').filter(|_| !missing.is_empty()) {
            record.insert_str(end, &missing);
        }
    }
}

/// The words of all those cards.
pub fn words() -> impl Iterator<Item = &'static str> {
    book().card.iter().map(|kind| kind.word.as_str())
}

/// The kinds of records the game keeps values for while it runs.
const KEEPERS: [&str; 7] = ["troops", "factions", "items", "parties", "scenes", "quests", "party_templates"];
/// Words of a record that are no field of it and no property either: `on use do`, `every 3 seconds do`.
const NOT_GIVEN: [&str; 4] = ["on", "every", "owner", "lord"];

/// Ends a line of a card this one is like that is only the other's, unless it is a field of the record.
pub(super) const OF_THE_OTHER: &str = " // of the other";

/// `banner := …;` of a card.
#[derive(Debug, Clone)]
pub(super) struct Given {
    pub word: String,
    pub value: String,
    /// its line in the record's text, from 0
    pub line: usize,
}

/// A record that says more than its fields, or the word of a card.
pub(super) struct Card {
    pub table: String,
    pub tag: String,
    pub id: String,
    pub kind: Option<&'static Kind>,
    pub given: Vec<Given>,
    /// `file: line n` of a line of its text
    pub said: Box<dyn Fn(usize) -> String>,
}

impl Card {
    fn given(&self, property: &str) -> Option<&Given> {
        self.given.iter().find(|given| given.word == property)
    }

    /// The word a modder knows a property by.
    fn known_as<'a>(&'a self, property: &'a str) -> &'a str {
        let other = self.kind.and_then(|kind| kind.also.iter().find(|(_, meant)| *meant == property));
        other.map_or(property, |(word, _)| word)
    }

    fn reference(&self) -> String {
        format!("{}_{}", self.tag, self.id)
    }
}

/// `level 12` said by itself is `attributes {level 12}`: a value that is part of a field goes to the others there.
fn gather(record: &mut String, schema: &Schema) {
    let mut lines: Vec<String> = record.split('\n').map(str::to_owned).collect();
    let mut changed = false;
    for n in 1..lines.len() {
        let Some((word, value)) = lines[n].strip_prefix("    ").and_then(|line| line.split_once(' ')) else { continue };
        if word.is_empty() || !word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || is_field(schema, word) {
            continue;
        }
        let mut holders = schema.fields.iter().filter(|field| field.parts.iter().any(|part| part.unit.as_ref().map_or(&part.name, |unit| &unit.name) == word));
        let (Some(field), None) = (holders.next(), holders.next()) else { continue };
        let (word, value) = (word.to_owned(), without_comment(value).trim().to_owned());
        let there = format!("    {} ", field.name);
        let short = format!("    {} ", crate::records::form::short_name(schema, field));
        let at = lines.iter().position(|line| line.starts_with(&there) || line.starts_with(&short));
        let there = if at.is_some_and(|at| lines[at].starts_with(&short)) { short } else { there };
        match at {
            None => lines[n] = format!("{there}{{{word} {value}}}"),
            Some(at) => {
                let Some((before, end)) = lines[at].rsplit_once('}').filter(|_| lines[at][there.len()..].starts_with('{')) else { continue };
                // what is said twice is an error of its own
                lines[at] = format!("{before}, {word} {value}}}{end}");
                lines[n].clear();
            }
        }
        changed = true;
    }
    if changed {
        *record = lines.join("\n");
    }
}

/// The statement a word of a card stands for.
pub(super) fn code_of(table: &str, id: &str, word: &str, value: &str) -> String {
    format!("script uw_given() {{\n    {}.{id}.{word} = {value}\n}}", head(table))
}

/// Does the kind of card, or a list its things stand in, know the word?
pub(super) fn is_told(kind: Option<&'static Kind>, word: &str) -> bool {
    kind.is_some_and(|kind| kind.gives.iter().any(|given| given == word)) || book().list.iter().flat_map(|list| &list.beside).any(|beside| beside.property == word)
}

/// Takes the lines that are no field of the record out of its text.
pub(super) fn take(record: &mut String, schema: &Schema, kind: Option<&'static Kind>) -> Vec<Given> {
    if !KEEPERS.contains(&schema.table.as_str()) {
        return Vec::new();
    }
    gather(record, schema);
    let mut taken: Vec<Given> = Vec::new();
    // which of them are only the other's
    let mut theirs: Vec<bool> = Vec::new();
    let mut kept = String::with_capacity(record.len());
    let (mut depth, mut in_string) = (0i32, false);
    // the brackets a value still has open
    let mut open = 0i32;
    for (n, line) in record.split_inclusive('\n').enumerate() {
        let trimmed = line.trim();
        let word: String = trimmed.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let begins = depth == 1
            && open == 0
            && trimmed.as_bytes().get(word.len()) == Some(&b' ')
            && !trimmed.ends_with('{')
            && !NOT_GIVEN.contains(&word.as_str())
            // `name_tr "…"` is the name in another language, and one that could not be read is an error of its own
            && !word.starts_with("name_")
            && !is_field(schema, &word);
        if begins || open > 0 {
            let text = without_comment(if begins { &trimmed[word.len()..] } else { trimmed }).trim();
            open += text.matches(['[', '(']).count() as i32 - text.matches([']', ')']).count() as i32;
            match taken.last_mut().filter(|_| !begins) {
                Some(given) => given.value.extend([" ", text]),
                None => {
                    let word = kind.and_then(|kind| kind.also.get(&word)).cloned().unwrap_or(word);
                    taken.push(Given { word, value: text.to_owned(), line: n });
                    theirs.push(line.trim_end().ends_with(OF_THE_OTHER));
                }
            }
            kept.push('\n');
        } else {
            kept.push_str(line);
        }
        super::scan_braces(line, &mut depth, &mut in_string);
    }
    if !taken.is_empty() {
        *record = kept;
    }
    let mut theirs = theirs.into_iter();
    taken.retain(|_| !theirs.next().unwrap_or_default());
    taken
}

fn without_comment(text: &str) -> &str {
    let mut inside = false;
    for (at, c) in text.char_indices() {
        match c {
            '"' if !text[..at].ends_with('\\') => inside = !inside,
            '/' if !inside && text[at..].starts_with("//") => return &text[..at],
            _ => {}
        }
    }
    text
}

type Tables = BTreeMap<String, Vec<Json>>;

/// The project's cards on their way into the game's tables.
pub(super) struct Cards<'a> {
    pub atlas: &'a Atlas,
    pub cards: Vec<Card>,
    /// table and name of every record the project adds
    pub own: HashSet<(String, String)>,
    pub errors: Vec<String>,
    /// new scene -> the one it is a copy of, whose layout (`scn_<name>.sco`) it needs too
    pub copies: BTreeMap<String, String>,
}

/// Reads one record's text: `(kind of record, text)`.
type Parse<'p> = dyn FnMut(&str, &str) -> Result<Json, String> + 'p;

impl Cards<'_> {
    /// `towns := [Praven];` as the owner of Praven.
    pub fn owners(&mut self, owners: &mut BTreeMap<String, String>) {
        let cards = std::mem::take(&mut self.cards);
        let native = super::owners(self.atlas);
        for card in &cards {
            let gives = card.kind.map(|kind| kind.gives.as_slice()).unwrap_or(&[]);
            for given in card.given.iter().filter(|given| gives.contains(&given.word)) {
                let Some(names) = given.value.strip_prefix('[').and_then(|value| value.strip_suffix(']')) else {
                    self.errors.push(format!("{}: `{}` is a list: `{} := [Praven, Suno];`", (card.said)(given.line), given.word, given.word));
                    continue;
                };
                for name in names.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                    let Some(party) = super::load::reference_id(self.atlas, "parties", name) else {
                        self.errors.push(format!("{}: nothing in parties is called `{name}`", (card.said)(given.line)));
                        continue;
                    };
                    let before = owners.insert(party.clone(), card.reference());
                    if before.as_ref().is_some_and(|before| native.get(&party) != Some(before) && *before != card.reference()) {
                        self.errors.push(format!("{}: `{name}` has another owner on its own card or on another kingdom's", (card.said)(given.line)));
                    }
                }
            }
        }
        self.cards = cards;
    }

    /// What a new card cannot do without.
    pub fn needs(&mut self) {
        let cards = std::mem::take(&mut self.cards);
        for card in cards.iter().filter(|card| self.own.contains(&(card.table.clone(), card.id.clone()))) {
            for need in card.kind.map(|kind| kind.needs.as_slice()).unwrap_or(&[]) {
                if card.given(need).is_none() {
                    let word = card.kind.map_or("", |kind| kind.word.as_str());
                    self.errors.push(format!("{}: a {word} needs its {}: `{} := …;`", (card.said)(0), card.known_as(need), card.known_as(need)));
                }
            }
        }
        self.cards = cards;
    }

    /// Gives every new record in a list its partners in the lists beside it.
    pub fn partners(&mut self, tables: &mut Tables, parse: &mut Parse<'_>) {
        let cards = std::mem::take(&mut self.cards);
        for list in &book().list {
            let (Some((table, first)), Some((_, end))) = (self.native(&list.first), self.native(&list.end)) else { continue };
            let at = |tables: &Tables, table: &str, name: &str| tables.get(table)?.iter().position(|value| name_of(value) == Some(name));
            let (Some(from), Some(to)) = (at(tables, &table, &first), at(tables, &table, &end)) else { continue };
            let members: Vec<String> = tables[&table][from..to].iter().filter_map(|value| name_of(value).map(str::to_owned)).collect();
            if let Some(counted) = list.counted.as_ref().filter(|counted| members.len() != counted.number) {
                let op = self.atlas.op(&counted.op).map(|op| Json::from(op.code));
                let script = tables.get_mut("scripts").and_then(|scripts| scripts.iter_mut().find(|script| name_of(script) == Some(&counted.script)));
                let body = script.and_then(|script| items_mut(items_mut(script)?.get_mut(1)?));
                for statement in body.into_iter().flatten().filter_map(items_mut).filter(|statement| statement.first() == op.as_ref()) {
                    if let Some(last) = statement.last_mut().filter(|last| last.as_u64() == Some(counted.number as u64)) {
                        *last = Json::from(members.len());
                    }
                }
            }
            for (n, id) in members.iter().enumerate() {
                let card = cards.iter().find(|card| card.table == table && card.id == *id);
                if !self.own.contains(&(table.clone(), id.clone())) {
                    for (beside, given) in card.into_iter().flat_map(|card| list.beside.iter().filter_map(|beside| Some((beside, card.given(&beside.property)?)))) {
                        let Some((other, start)) = self.native(&beside.first).filter(|_| !beside.slot) else { continue };
                        let Some(spot) = at(tables, &other, &start).map(|start| start + n * beside.every) else { continue };
                        if let Err(message) = self.change(tables, &other, spot, &given.value)
                            && let Some(card) = card
                        {
                            self.errors.push(format!("{}: {message}", (card.said)(given.line)));
                        }
                    }
                    continue;
                }
                let said = |property: &str| card.map_or(id.clone(), |card| (card.said)(card.given(property).map_or(0, |given| given.line)));
                if list.most.is_some_and(|most| members.len() > most) {
                    self.errors.push(format!("{}: the game has room for {} of these, and `{id}` makes {}", said(""), list.most.unwrap_or(0), members.len()));
                    break;
                }
                for beside in &list.beside {
                    let Some((other, start)) = self.native(&beside.first) else { continue };
                    let Some(start) = at(tables, &other, &start) else { continue };
                    let spot = start + n * beside.every;
                    let given = card.and_then(|card| card.given(&beside.property)).map(|given| given.value.as_str());
                    let new = format!("{id}_{}", beside.property);
                    let mut source = Some(spot.wrapping_sub(beside.every));
                    let made = match given {
                        Some(name) if self.own.contains(&(other.clone(), name.to_owned())) => {
                            // one of the project's own: it moves here
                            let Some(now) = at(tables, &other, name) else { continue };
                            let value = tables.get_mut(&other).expect("found in it").remove(now);
                            tables.get_mut(&other).expect("found in it").insert(spot - usize::from(now < spot), value);
                            continue;
                        }
                        Some(name) if beside.slot => Err(format!("`{name}` is one of the game's own; a new one needs a card here (`group := …;`)")),
                        Some(text) if text.starts_with('"') && other == "strings" => parse("string", &format!("string {new} {text}")),
                        Some(text) if text.starts_with('"') && other == "meshes" => self.like(tables, &other, spot - beside.every, &new).map(|mut value| {
                            if let Some(resource) = items_mut(&mut value).and_then(|items| items.get_mut(2)) {
                                *resource = Json::from(text.trim_matches('"'));
                            }
                            value
                        }),
                        Some(name) => match super::load::reference_id(self.atlas, &other, name).and_then(|id| self.atlas.entry_by_id(&id)).and_then(|(_, entry)| entry.name.clone()) {
                            Some(name) => at(tables, &other, &name).ok_or_else(|| format!("`{name}` is gone")).and_then(|at| {
                                source = Some(at);
                                self.like(tables, &other, at, &new)
                            }),
                            None => Err(format!("nothing in {other} is called `{name}`")),
                        },
                        None if beside.slot => Err(format!("it needs its {}", card.map_or(beside.property.as_str(), |card| card.known_as(&beside.property)))),
                        None => self.like(tables, &other, spot - beside.every, &new),
                    };
                    match made {
                        Ok(value) => {
                            let source = source.filter(|_| other == "scenes").and_then(|at| name_of(tables[&other].get(at)?).map(str::to_owned));
                            if let Some(source) = source {
                                let first = self.copies.get(&source).cloned().unwrap_or(source);
                                self.copies.insert(new.clone(), first);
                            }
                            tables.get_mut(&other).expect("found in it").insert(spot, value);
                            self.own.insert((other, new));
                        }
                        Err(message) => self.errors.push(format!("{}: {message}", said(&beside.property))),
                    }
                }
            }
        }
        self.cards = cards;
    }

    /// Gives the partner of one of Native's own what its card says; what Native has already is left alone, so
    /// a change made on the partner's own card counts too.
    fn change(&self, tables: &mut Tables, table: &str, at: usize, value: &str) -> Result<(), String> {
        let place = match table {
            "strings" => 1,
            "meshes" => 2,
            _ => 0,
        };
        let now = tables.get(table).and_then(|values| values.get(at)).and_then(name_of).unwrap_or("").to_owned();
        let native = self.atlas.tables[table].entries.iter().find(|entry| entry.name.as_deref() == Some(&now));
        if !value.starts_with('"') || place == 0 {
            let said = super::load::reference_id(self.atlas, table, value);
            return if said.is_some() && said == native.and_then(|entry| entry.id.clone()) {
                Ok(())
            } else if place > 0 {
                Err(format!("write a text here: `'…'`, not `{value}`"))
            } else {
                Err(format!("the game always takes `{now}` here; change what is on that card instead"))
            };
        }
        let text = text_of(value);
        if native.and_then(|entry| crate::items(&entry.value)?.get(place)?.as_str()) != Some(&text)
            && let Some(own) = tables.get_mut(table).and_then(|values| items_mut(values.get_mut(at)?)?.get_mut(place))
        {
            *own = Json::from(text);
        }
        Ok(())
    }

    /// The table and name of one of Native's records.
    fn native(&self, reference: &str) -> Option<(String, String)> {
        let (table, entry) = self.atlas.resolve_ref(reference)?;
        Some((table.to_owned(), entry.name.clone()?))
    }

    /// The same record again under another name.
    fn like(&self, tables: &Tables, table: &str, at: usize, name: &str) -> Result<Json, String> {
        let mut value = tables.get(table).and_then(|values| values.get(at)).cloned().ok_or_else(|| format!("{table} has nothing to take after"))?;
        if let Some(first) = items_mut(&mut value).and_then(|items| items.first_mut()) {
            *first = Json::from(name);
        }
        Ok(value)
    }

    /// The values the game is given when a new game starts. `kinds` puts `troop.` before a troop's name.
    pub fn start(&mut self, tables: &mut Tables, kinds: &dyn Fn(&str) -> String, parse: &mut Parse<'_>) {
        let cards = std::mem::take(&mut self.cards);
        let native = given_by_native(self.atlas);
        for card in &cards {
            let gives = card.kind.map(|kind| kind.gives.as_slice()).unwrap_or(&[]);
            if card.given.iter().all(|given| gives.contains(&given.word)) {
                continue;
            }
            let partners: Vec<&str> = self.beside(tables, card).filter(|beside| !beside.slot).map(|beside| beside.property.as_str()).collect();
            for given in card.given.iter().filter(|given| !gives.contains(&given.word) && !partners.contains(&given.word.as_str())) {
                let mut value = kinds(&given.value);
                let text = value.starts_with('"').then(|| std::mem::replace(&mut value, "string.no_string".to_owned()));
                let code = |value: &str| code_of(&card.table, &card.id, &given.word, value);
                // `weight := 0.1`: that there is no such word matters more than how its value is written
                let made = parse("script", &code(&value)).map_err(|message| parse("script", &code("1")).err().unwrap_or(message));
                let mut statements = match made {
                    Ok(record) => crate::items(&record).and_then(|items| crate::items(items.get(1)?)).cloned().unwrap_or_default(),
                    Err(message) => {
                        let message = message.split_once(": ").filter(|(line, _)| line.starts_with("line ")).map_or(message.as_str(), |(_, rest)| rest);
                        self.errors.push(format!("{}: {message}", (card.said)(given.line)));
                        continue;
                    }
                };
                let before = self.before(tables, card);
                if before.is_none() && !self.own.contains(&(card.table.clone(), card.id.clone())) && is_native(&native, &statements, text.as_deref()) {
                    continue;
                }
                if let (Some(text), Some(at)) = (&text, self.said_by_native(&native, &statements, tables)) {
                    if let Err(message) = self.change(tables, "strings", at, text) {
                        self.errors.push(format!("{}: {message}", (card.said)(given.line)));
                    }
                    continue;
                }
                if let Some(text) = text {
                    let new = format!("{}_{}", card.id, given.word);
                    match parse("string", &format!("string {new} {text}")) {
                        Ok(record) => tables.entry("strings".to_owned()).or_default().push(record),
                        Err(message) => self.errors.push(format!("{}: {message}", (card.said)(given.line))),
                    }
                    for part in statements.iter_mut().filter_map(items_mut).flatten().filter(|part| part.as_str() == Some("str_no_string")) {
                        *part = Json::from(format!("str_{new}"));
                    }
                }
                set(self.atlas, tables, &card.reference(), before.as_deref(), statements);
            }
        }
        self.cards = cards;
    }

    /// Where the text stands that Native gives the same record for the same thing.
    fn said_by_native(&self, native: &[((String, usize), Json)], statements: &[Json], tables: &Tables) -> Option<usize> {
        let new = crate::items(statements.first()?)?;
        let own = native.iter().filter_map(|(_, own)| crate::items(own)).find(|own| own.len() > 3 && own.get(..3) == new.get(..3))?;
        let (table, entry) = self.atlas.entry_by_id(own[3].as_str()?)?;
        let name = entry.name.as_deref().filter(|_| table == "strings")?;
        tables.get("strings")?.iter().position(|value| name_of(value) == Some(name))
    }

    /// The lists a card's record stands in, as what stands beside them.
    fn beside<'c>(&'c self, tables: &'c Tables, card: &'c Card) -> impl Iterator<Item = &'static Beside> + 'c {
        let place = |id: &str| tables.get(&card.table)?.iter().position(|value| name_of(value) == Some(id));
        let lists = book().list.iter().filter(move |list| {
            let ends = self.native(&list.first).filter(|(table, _)| *table == card.table).zip(self.native(&list.end));
            ends.is_some_and(|((_, first), (_, end))| place(&card.id).is_some_and(|at| place(&first) <= Some(at) && Some(at) < place(&end)))
        });
        lists.flat_map(|list| &list.beside)
    }

    /// Native's last record before a new one; nothing for one of Native's own.
    fn before(&self, tables: &Tables, card: &Card) -> Option<String> {
        let own = |id: &str| self.own.contains(&(card.table.clone(), id.to_owned()));
        if !own(&card.id) {
            return None;
        }
        let values = tables.get(&card.table)?;
        let at = values.iter().position(|value| name_of(value) == Some(card.id.as_str()))?;
        let id = values[..at].iter().rev().filter_map(name_of).find(|id| !own(id))?;
        Some(format!("{}_{id}", card.tag))
    }
}

/// Native gives this very value: a change made where Native gives it counts too.
fn is_native(native: &[((String, usize), Json)], statements: &[Json], text: Option<&str>) -> bool {
    text.is_none() && statements.len() == 1 && native.iter().any(|(_, own)| *own == statements[0])
}

/// The text between the quotes.
fn text_of(value: &str) -> String {
    serde_json::from_str(value).unwrap_or_else(|_| value.trim_matches('"').to_owned())
}

/// Every value Native gives a record, whatever happens, when a game starts, with the script and the place in it.
fn given_by_native(atlas: &Atlas) -> Vec<((String, usize), Json)> {
    let scripts: Vec<Json> = atlas.tables.get("scripts").into_iter().flat_map(|table| &table.entries).map(|entry| entry.value.clone()).collect();
    let tables = Tables::from([("scripts".to_owned(), scripts)]);
    let starts = starts(atlas, &tables);
    let code = |name: &str| atlas.op(name).map(|op| Json::from(op.code));
    let sets: Vec<Json> = ["troop", "faction", "item", "party", "scene", "quest", "party_template"].iter().filter_map(|kind| code(&format!("{kind}_set_slot"))).collect();
    let opens: Vec<Json> = atlas.ops.iter().filter(|op| op.name == "try_begin" || op.name.starts_with("try_for_")).map(|op| Json::from(op.code)).collect();
    let close = code("try_end");
    let mut out = Vec::new();
    for script in &tables["scripts"] {
        let Some(name) = name_of(script).filter(|name| starts.contains(*name)) else { continue };
        let mut depth = 0;
        for (n, statement) in crate::items(script).and_then(|items| crate::items(items.get(1)?)).into_iter().flatten().enumerate() {
            // the kit writes `try_end` with and without a comma behind it
            let alone = [statement.clone()];
            let Some(parts) = crate::items(statement).map(Vec::as_slice).or(Some(&alone)).filter(|parts| !parts.is_empty()) else { continue };
            if opens.contains(&parts[0]) {
                depth += 1;
            } else if Some(&parts[0]) == close.as_ref() {
                depth -= 1;
            } else if depth == 0 && parts.len() == 4 && sets.contains(&parts[0]) && parts[1].is_string() && parts[1..].iter().all(|part| !part.as_str().is_some_and(|part| part.starts_with([':', '$']))) {
                out.push(((name.to_owned(), n), statement.clone()));
            }
        }
    }
    out
}

/// Writes one statement, given the kit's words for its parts.
type Say<'s> = &'s dyn Fn(&Json, &dyn Fn(usize) -> Option<String>) -> Option<String>;

/// What the cards of Native's own records say beyond their fields, `(table, record)` to the card's word and its
/// lines. `say` writes one statement: `faction.swadia.banner = mesh.banner_kingdom_f`.
pub fn of_native(atlas: &Atlas, schemas: &[Schema], say: Say<'_>) -> HashMap<(String, usize), (Option<&'static str>, Vec<(String, String)>)> {
    let mut out: HashMap<(String, usize), (Option<&'static str>, Vec<(String, String)>)> = HashMap::new();
    for kind in &book().card {
        let end = |which: &str| atlas.ranges.iter().find(|range| range.name == format!("{}_{which}", kind.group)).and_then(|range| atlas.resolve_ref(range.value.as_str()?));
        if let (Some((table, first)), Some((_, last))) = (end("begin"), end("end")) {
            (first.index..last.index).for_each(|at| out.entry((table.to_owned(), at)).or_default().0 = Some(&kind.word));
        }
    }
    // a value given twice, and not the same, is not the card's to say
    let mut given: BTreeMap<(String, usize, String), Option<String>> = BTreeMap::new();
    for ((script, n), statement) in given_by_native(atlas) {
        let Some((table, entry)) = crate::items(&statement).and_then(|parts| atlas.resolve_ref(parts[1].as_str()?)) else { continue };
        let words = atlas.entries_named("scripts", &script).next().map(|entry| &entry.names);
        let Some(said) = say(&statement, &|part| words?.get(&format!("1.{n}.{part}")).cloned()) else { continue };
        let Some((who, value)) = said.trim().split_once(" = ") else { continue };
        let Some((_, word)) = who.rsplit_once('.').filter(|(who, _)| who.matches('.').count() == 1) else { continue };
        let known = schemas.iter().filter(|schema| schema.table == table).any(|schema| is_field(schema, word));
        if known || NOT_GIVEN.contains(&word) || !KEEPERS.contains(&table) || value.contains('\n') || !word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let string = crate::items(&statement).and_then(|parts| atlas.entry_by_id(parts[3].as_str()?)).filter(|(table, _)| *table == "strings");
        let value = match string.and_then(|(_, entry)| crate::items(&entry.value)?.get(1)?.as_str()) {
            Some(text) => Json::from(text).to_string(),
            None => value.to_owned(),
        };
        given.entry((table.to_owned(), entry.index, word.to_owned())).and_modify(|old| *old = old.take().filter(|old| *old == value)).or_insert(Some(value));
    }
    for ((table, index, word), value) in given {
        if let Some(value) = value {
            let card = out.entry((table, index)).or_default();
            let word = card.0.and_then(kind).and_then(|kind| kind.also.iter().find(|(_, meant)| **meant == word)).map_or(word.as_str(), |(said, _)| said);
            card.1.push((word.to_owned(), value));
        }
    }
    for list in &book().list {
        let (Some((table, first)), Some((_, end))) = (atlas.resolve_ref(&list.first), atlas.resolve_ref(&list.end)) else { continue };
        for beside in list.beside.iter().filter(|beside| !beside.slot) {
            let Some((other, start)) = atlas.resolve_ref(&beside.first) else { continue };
            for n in 0..end.index - first.index {
                let Some(partner) = atlas.tables[other].entries.get(start.index + n * beside.every) else { break };
                let text = |at: usize| crate::items(&partner.value)?.get(at)?.as_str().map(|text| Json::from(text).to_string());
                let value = match other {
                    "strings" => text(1),
                    "meshes" => text(2),
                    // which one goes with it is fixed; its own card says so in its name
                    _ => None,
                };
                if let Some(value) = value.filter(|_| KEEPERS.contains(&table)) {
                    out.entry((table.to_owned(), first.index + n)).or_default().1.push((beside.property.clone(), value));
                }
            }
        }
    }
    out
}

fn is_field(schema: &Schema, word: &str) -> bool {
    // `flags` is the kit's `troop_flags`
    crate::records::form::takes(schema, word)
}

fn head(table: &str) -> &str {
    match table {
        "troops" => "troop",
        "factions" => "faction",
        "items" => "item",
        "parties" => "party",
        "scenes" => "scene",
        "quests" => "quest",
        other => other.strip_suffix('s').unwrap_or(other),
    }
}

fn items_mut(value: &mut Json) -> Option<&mut Vec<Json>> {
    super::place::items_mut(value)
}

/// Puts `statements`, which give `who` its values, where Native gives them: in the place of Native's own, or right
/// after the same for the record `before` it; at the end of the start of the game when Native does neither.
fn set(atlas: &Atlas, tables: &mut Tables, who: &str, before: Option<&str>, statements: Vec<Json>) {
    let starts = starts(atlas, tables);
    let Some(scripts) = tables.get_mut("scripts") else { return };
    let mut late = Vec::new();
    for statement in statements {
        let mut done = false;
        let part = |value: &Json, n: usize| crate::items(value).and_then(|items| items.get(n)).cloned();
        let same = |other: &Json, of: &str| {
            part(other, 0) == part(&statement, 0) && part(other, 2) == part(&statement, 2) && part(other, 1).and_then(|who| who.as_str().map(|who| who.eq_ignore_ascii_case(of))) == Some(true)
        };
        if part(&statement, 3).is_some() && part(&statement, 1).and_then(|part| part.as_str().map(|part| part.eq_ignore_ascii_case(who))) == Some(true) {
            for script in scripts.iter_mut().filter(|script| name_of(script).is_some_and(|name| starts.contains(name))) {
                let Some(body) = items_mut(script).and_then(|items| items_mut(items.get_mut(1)?)) else { continue };
                match before {
                    None => {
                        for own in body.iter_mut().filter(|other| same(other, who)) {
                            *own = statement.clone();
                            done = true;
                        }
                    }
                    Some(before) => {
                        if let Some(at) = body.iter().rposition(|other| same(other, before)) {
                            // the ones of the new records before this one stay before it
                            let more = body[at + 1..].iter().take_while(|other| part(other, 0) == part(&statement, 0) && part(other, 2) == part(&statement, 2)).count();
                            body.insert(at + 1 + more, statement.clone());
                            done = true;
                        }
                    }
                }
            }
        }
        if !done {
            late.push(statement);
        }
    }
    let start = scripts.iter_mut().find(|script| name_of(script) == Some("game_start"));
    if let Some(body) = start.and_then(|script| items_mut(items_mut(script)?.get_mut(1)?)) {
        body.extend(late);
    }
}

/// The scripts that set a new game up: the ones the game calls, and what they call.
fn starts(atlas: &Atlas, tables: &Tables) -> HashSet<String> {
    let mut found: HashSet<String> = ["game_start", "game_quick_start"].map(str::to_owned).into();
    let call = atlas.op("call_script").map(|op| Json::from(op.code));
    for script in tables.get("scripts").into_iter().flatten().filter(|script| name_of(script) == Some("game_start")) {
        let body = crate::items(script).and_then(|items| crate::items(items.get(1)?));
        for statement in body.into_iter().flatten().filter_map(crate::items) {
            if statement.first() == call.as_ref()
                && let Some(name) = statement.get(1).and_then(Json::as_str).and_then(|name| name.strip_prefix("script_"))
            {
                found.insert(name.to_owned());
            }
        }
    }
    found
}

/// Where a card's word puts its record.
pub(super) fn place(kind: Option<&'static Kind>) -> Option<Place> {
    kind.map(|kind| Place::Group(kind.group.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every list of the book is in the kit, and is as long as the ones beside it.
    #[test]
    fn the_book_names_what_the_kit_has() {
        assert!(kind("kingdom").is_some_and(|kind| kind.is == "faction"));
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
        let Ok(atlas) = Atlas::from_path(path) else { return };
        let index = |reference: &str| atlas.resolve_ref(reference).unwrap_or_else(|| panic!("{reference}")).1.index;
        for kind in &book().card {
            let table = atlas.tables.keys().find(|table| head(table) == kind.is).expect("a kind of record");
            assert!(super::super::place::groups(&atlas, table).contains(kind.group.as_str()), "{}", kind.word);
        }
        for list in &book().list {
            assert!(index(&list.first) < index(&list.end), "{}", list.first);
            for beside in &list.beside {
                index(&beside.first);
            }
        }
    }

    #[test]
    fn a_card_says_more_than_its_record() {
        let field = |name: &str, ty: &str| format!("[[fields]]\nname = \"{name}\"\nty = \"{ty}\"\nsource = \"x\"\n");
        let head = "table = \"factions\"\nkind = \"faction\"\nid_prefix = \"fac_\"\n";
        let schema = Schema::from_toml(&format!("{head}{}{}{}", field("id", "raw"), field("name", "text"), field("faction_color", "raw"))).unwrap();
        let mut text = "faction a {\n    name \"A // b\"\n    king harlaus  // him\n    color 5\n    towns [praven,\n        suno]\n}\n".to_owned();
        let given = take(&mut text, &schema, kind("kingdom"));
        let given: Vec<_> = given.iter().map(|given| (given.word.as_str(), given.value.as_str(), given.line)).collect();
        assert_eq!(given, [("leader", "harlaus", 2), ("towns", "[praven, suno]", 4)]);
        assert_eq!(text, "faction a {\n    name \"A // b\"\n\n    color 5\n\n\n}\n");
    }

    /// Two more kingdoms: every list that goes with the kingdoms gets both at the same place, the start of the
    /// game gives them their values next to the ones before them, and Native's own keep theirs.
    #[test]
    fn a_new_kingdom_has_everything_the_others_have() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
        let Ok(atlas) = Atlas::from_path(path) else { return };
        let mut tables: Tables = atlas.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect();
        let at = |tables: &Tables, table: &str, name: &str| tables[table].iter().position(|value| name_of(value) == Some(name)).unwrap_or_else(|| panic!("{name}"));
        let (mut own, mut cards) = (HashSet::new(), Vec::new());
        for (id, king) in [("one", "king_one"), ("two", "king_two")] {
            let end = at(&tables, "factions", "kingdoms_end");
            tables.get_mut("factions").unwrap().insert(end, serde_json::json!([id, id, 0, 0, [], []]));
            // the king stands anywhere; his place is found
            let mut troop = tables["troops"][at(&tables, "troops", "kingdom_1_lord")].clone();
            items_mut(&mut troop).unwrap()[0] = Json::from(king);
            tables.get_mut("troops").unwrap().push(troop);
            own.extend([("factions".to_owned(), id.to_owned()), ("troops".to_owned(), king.to_owned())]);
            let given = [("leader", king), ("king_title", "\"Chief {s0}\""), ("towns", "[town_6]")];
            let given = given.map(|(word, value)| Given { word: word.into(), value: value.into(), line: 1 }).into();
            cards.push(Card { table: "factions".into(), tag: "fac".into(), id: id.into(), kind: kind("kingdom"), given, said: Box::new(|n| format!("x.uw: line {}", n + 1)) });
        }
        let mut book_of = Cards { atlas: &atlas, cards, own, errors: Vec::new(), copies: BTreeMap::new() };
        // stands in for the schema's reader: `string id "text"`, `faction.id.leader = value`
        let mut read = |kind: &str, text: &str| {
            let words: Vec<&str> = text.split_whitespace().collect();
            Ok(match kind {
                "string" => serde_json::json!([words[1], text.split('"').nth(1)]),
                _ => serde_json::json!(["uw_given", [[502, format!("fac_{}", words[3].split('.').nth(1).unwrap()), 11, format!("trp_{}", words[5])]]]),
            })
        };
        book_of.needs();
        assert_eq!(std::mem::take(&mut book_of.errors), ["culture", "banner"].repeat(2).iter().map(|word| format!("x.uw: line 1: a kingdom needs its {word}: `{word} := …;`")).collect::<Vec<_>>());
        book_of.partners(&mut tables, &mut read);
        book_of.start(&mut tables, &str::to_owned, &mut read);
        assert_eq!(book_of.errors, [""; 0]);

        let first = at(&tables, "factions", "kingdom_1");
        for (n, id) in [(6, "one"), (7, "two")] {
            assert_eq!(at(&tables, "factions", id), first + n);
            let place = |table: &str, start: &str| name_of(&tables[table][at(&tables, table, start) + n]).unwrap().to_owned();
            assert_eq!(place("troops", "kingdom_1_lord"), format!("king_{id}"));
            assert_eq!(place("meshes", "pic_arms_swadian"), format!("{id}_arms"));
            assert_eq!(place("strings", "swadian_rebellion_pretender_story_2"), format!("{id}_pretender_story_2"));
            assert_eq!(tables["strings"][at(&tables, "strings", "faction_title_male_player") + n + 1][1], "Chief {s0}");
        }
        let mut owners = BTreeMap::new();
        book_of.owners(&mut owners);
        assert_eq!(std::mem::take(&mut book_of.errors), ["x.uw: line 2: `town_6` has another owner on its own card or on another kingdom's"]);
        // Native's own start of the game, with the two new kings right after the last one
        let start = &tables["scripts"][at(&tables, "scripts", "game_start")][1];
        let leaders: Vec<&str> = crate::items(start).unwrap().iter().filter(|statement| statement[0] == 502 && statement[2] == 11).filter_map(|statement| statement[3].as_str()).collect();
        assert_eq!(leaders[leaders.len() - 3..], ["trp_kingdom_6_lord", "trp_king_one", "trp_king_two"]);
        // a change on one of Native's own cards, and one that changes nothing
        let swadia = [("arms", "\"my_arms\""), ("king_title", "\"Baron {s0}\""), ("queen_title", "\"Countess {s0}\"")];
        let given = swadia.map(|(word, value)| Given { word: word.into(), value: value.into(), line: 3 }).into();
        let before = tables["strings"].len();
        book_of.cards = vec![Card { table: "factions".into(), tag: "fac".into(), id: "kingdom_1".into(), kind: kind("kingdom"), given, said: Box::new(|_| String::new()) }];
        book_of.own.clear();
        book_of.partners(&mut tables, &mut read);
        assert_eq!(tables["meshes"][at(&tables, "meshes", "pic_arms_swadian")][2], "my_arms");
        assert_eq!(tables["strings"][at(&tables, "strings", "faction_title_male_1")][1], "Baron {s0}");
        assert_eq!((tables["strings"].len(), &tables["strings"][at(&tables, "strings", "faction_title_female_1")][1]), (before, &Json::from("Countess {s0}")));
        assert_eq!(book_of.errors, [""; 0]);
    }
}
