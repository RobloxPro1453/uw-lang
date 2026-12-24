//! Native records a project took out (second text only).
//!
//! A removed record keeps its place: the numbers of the records after it, the places the engine counts on
//! and a player's save all stay as they were. What stands there does nothing any more: a script or menu is
//! empty, an item is sold nowhere, a party is switched off, and it is called `removed_7`. What still uses the
//! record is an error that names the file and the line.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Value as Json};
use uw_atlas::{Atlas, Entry};

use crate::records::{form, Schema};

use super::load::Parsed;

/// One record of Native that no file of the project holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub table: String,
    pub kind: String,
    /// The name the project's files know it by.
    pub name: String,
    pub index: usize,
    /// `lords`, when the game goes through a run of records this one stands in.
    pub range: Option<String>,
    /// `mine.uw: line 3`, where the modder said `remove …`; nothing when its text was taken out of the game's file.
    pub(super) at: Option<String>,
    /// The engine needs it, so it cannot go; who else uses it does not matter then.
    pub(super) fixed: bool,
}

#[derive(serde::Deserialize)]
struct Hardwired {
    record: Vec<HardwiredRecord>,
}

#[derive(serde::Deserialize)]
struct HardwiredRecord {
    table: String,
    id: String,
}

/// The records the engine itself reads, as `(table, id)`.
fn hardwired() -> HashSet<(String, String)> {
    let text = include_str!("../../../../kit-meta/hardwired.toml");
    let read: Hardwired = toml::from_str(text).expect("kit-meta/hardwired.toml is checked by its own test");
    read.record.into_iter().map(|record| (record.table, record.id)).collect()
}

/// The name the project's files know a record of the game by.
fn called(atlas: &Atlas, schema: &Schema, entry: &Entry) -> String {
    // a people has a number only, and says its name itself
    let own = || (schema.table == "skins").then(|| parts(&mut entry.value.clone())?.first()?.as_str().map(str::to_owned)).flatten();
    entry.id.as_deref().and_then(|id| atlas.game_name(id)).map(str::to_owned).or_else(own).unwrap_or_else(|| super::record_id(schema, entry))
}

/// The records of `entries` that `present` does not have, and an error for each the engine needs.
pub(super) fn find(
    atlas: &Atlas,
    schema: &Schema,
    present: &[Parsed],
    unread: &HashSet<(String, String)>,
    told: &dyn Fn(&str, &str) -> Option<String>,
    errors: &mut Vec<String>,
) -> Vec<Removed> {
    let Some(table) = atlas.tables.get(&schema.table) else { return Vec::new() };
    let mut left: HashMap<&str, usize> = HashMap::new();
    for record in present {
        *left.entry(record.id.as_str()).or_default() += 1;
    }
    let mut out = Vec::new();
    for entry in &table.entries {
        let id = super::record_id(schema, entry);
        if let Some(count) = left.get_mut(id.as_str()).filter(|count| **count > 0) {
            *count -= 1;
            continue;
        }
        let name = called(atlas, schema, entry);
        // it is there, it only does not read: its own error says so
        if [&id, &name].iter().any(|name| unread.contains(&(schema.table.clone(), (*name).clone()))) {
            continue;
        }
        out.push(Removed {
            table: schema.table.clone(),
            kind: schema.kind.clone(),
            at: told(&schema.kind, &name).or_else(|| told(&schema.kind, &id)),
            name,
            index: entry.index,
            range: matches!(schema.table.as_str(), "troops" | "parties").then(|| range_of(atlas, &schema.table, entry.index)).flatten(),
            fixed: false,
        });
    }
    if !out.is_empty() {
        let fixed = hardwired();
        for gone in &mut out {
            if let Some(why) = stays(atlas, schema, gone, &fixed) {
                gone.fixed = true;
                errors.push(why);
            }
        }
    }
    out
}

/// Why the engine or the game cannot do without it, and what to write instead.
fn stays(atlas: &Atlas, schema: &Schema, gone: &Removed, fixed: &HashSet<(String, String)>) -> Option<String> {
    let entry = &atlas.tables.get(&schema.table)?.entries[gone.index];
    // a modder who says `remove` wants it gone, and the game goes through these by their numbers
    if let Some(at) = gone.at.as_ref()
        && let Some(why) = met(atlas, gone)
    {
        return Some(format!("{at}: {why}"));
    }
    let id = entry.id.clone().unwrap_or_default();
    // the engine asks for these by their name, and has a number of its own for each movement and people
    let called = matches!(schema.table.as_str(), "scripts" | "presentations" | "particle_systems" | "tableau_materials")
        && entry.name.as_deref().is_some_and(|name| name.starts_with("game_"));
    let counted = matches!(schema.table.as_str(), "animations" | "skins");
    if !called && !counted && !fixed.contains(&(schema.table.clone(), id)) {
        return None;
    }
    let Some(at) = &gone.at else {
        return Some(format!("{} {}: the game itself uses this one; change it, but do not remove it (put the record back)", super::kind_said(&gone.kind), gone.name));
    };
    let what = super::change::shown(&gone.kind, &gone.name);
    let bare = what.replace('`', "");
    let instead = match schema.table.as_str() {
        "scripts" => format!("to have it do nothing write `override {bare}; begin end;`"),
        _ => format!("change it with `extend {bare};`, or leave it as it is and use another one"),
    };
    Some(format!("{at}: the engine itself uses {what}, so it cannot be taken out; {instead}"))
}

/// What is wrong with taking out what `extended` takes out, for an editor: each `mine.uw: line 3: …`. And what may be
/// taken out, for [`used`]: kind, name and where that is said.
pub fn told(atlas: &Atlas, schemas: &[Schema], extended: &super::extend::Extended) -> (Vec<String>, Vec<(String, String, String)>) {
    let fixed = hardwired();
    let (mut wrong, mut left) = (Vec::new(), Vec::new());
    for (kind, name, at) in extended.all_gone() {
        let Some(schema) = schemas.iter().find(|schema| schema.kind == kind) else { continue };
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let is = |entry: &&Entry| super::record_id(schema, entry) == name || called(atlas, schema, entry) == name;
        let Some(entry) = table.entries.iter().find(is) else { continue };
        let gone = Removed { table: schema.table.clone(), kind: kind.to_owned(), name: name.to_owned(), index: entry.index, range: None, at: Some(at.to_owned()), fixed: false };
        match stays(atlas, schema, &gone, &fixed) {
            Some(why) => wrong.push(why),
            None => left.push((kind.to_owned(), name.to_owned(), at.to_owned())),
        }
    }
    (wrong, left)
}

/// The lines of a record (from 0) that use what is taken out, and what is said of each.
pub fn used(gone: &[(String, String, String)], record: &str) -> Vec<(usize, String)> {
    let of = |(kind, name, at): &(String, String, String)| lines_with(record, name).into_iter().map(|line| (line, uses_it(kind, name, Some(at)))).collect::<Vec<_>>();
    gone.iter().flat_map(of).collect()
}

fn uses_it(kind: &str, name: &str, at: Option<&String>) -> String {
    let who = at.map_or_else(|| "this project removed".to_owned(), |at| format!("{} removes", super::extend::short(at)));
    format!("uses {} `{}`, which {who}", uw_core::pascal::camel(super::kind_said(kind), false), uw_core::pascal::camel(name, true))
}

/// Why a kingdom, a place that belongs to one, or a lord cannot be taken out, and what to write instead: prices,
/// towns and wars are kept by its place in its row, so the rest would go on with what is not there.
fn met(atlas: &Atlas, gone: &Removed) -> Option<String> {
    let name = uw_core::pascal::camel(&gone.name, true);
    let range = range_of(atlas, &gone.table, gone.index)?;
    let start = |lines: &str| format!("`extend procedure GameStart after; begin {lines} end;`");
    Some(match (gone.table.as_str(), range.as_str()) {
        ("factions", "kingdoms" | "npc_kingdoms") => format!(
            "the game counts through all kingdoms by their numbers, so `{name}` has to stay in its place; to have it ended when a game begins, its lands and lords another kingdom's (`Other`), write {}",
            start(&format!("for place in centers where place.faction = {name} do GiveCenterToFaction(place, Other); for lord in activeNpcs where lord.faction = {name} do ChangeTroopFaction(lord, Other); {name}.state := factionState.defeated;"))
        ),
        ("parties", "towns" | "castles" | "villages" | "walled_centers" | "centers") => format!(
            "the game counts through all towns, castles and villages by their numbers, so `{name}` has to stay in its place; give it another `name`, `owner` or place on the map in an `extend`, or make it part of another kingdom (`Other`) when a game begins: {}",
            start(&format!("GiveCenterToFaction({name}, Other);"))
        ),
        ("troops", "lords" | "kings" | "pretenders" | "companions" | "kingdom_ladies" | "active_npcs" | "original_kingdom_heroes" | "heroes") => format!(
            "the game counts through all lords, ladies and companions by their numbers, so `{name}` has to stay in its place; to keep a lord off the map write {}",
            start(&format!("{name}.occupation := occupation.inactive;"))
        ),
        _ => return None,
    })
}

/// The narrowest `x_begin..x_end` of the kit around a record.
fn range_of(atlas: &Atlas, table: &str, index: usize) -> Option<String> {
    let at = |name: &str| {
        let value = atlas.ranges.iter().find(|range| range.name == name)?.value.as_str()?;
        atlas.entry_by_id(value).filter(|(found, _)| *found == table).map(|(_, entry)| entry.index)
    };
    atlas
        .ranges
        .iter()
        .filter_map(|range| range.name.strip_suffix("_begin"))
        .filter_map(|stem| {
            let (begin, end) = (at(&format!("{stem}_begin"))?, at(&format!("{stem}_end"))?);
            (begin <= index && index < end).then_some((end - begin, stem))
        })
        .min()
        .map(|(_, stem)| stem.to_owned())
}

fn parts(value: &mut Json) -> Option<&mut Vec<Json>> {
    match value {
        Json::Array(items) => Some(items),
        Json::Object(map) => map.get_mut("list")?.as_array_mut(),
        _ => None,
    }
}

/// What stands in the place of a removed record. `blocks` are the paths of its operation blocks.
pub(super) fn placeholder(atlas: &Atlas, schema: &Schema, entry: &Entry, blocks: &[Vec<usize>]) -> Json {
    let mut value = entry.value.clone();
    for path in blocks {
        let mut at = Some(&mut value);
        for step in path {
            at = at.and_then(parts).and_then(|items| items.get_mut(*step));
        }
        if let Some(block) = at {
            *block = json!({ "list": [] });
        }
    }
    let field = |name: &str| schema.fields.iter().position(|field| field.name == name);
    let flag = |name: &str| atlas.constant(name).and_then(|constant| constant.value.as_u64()).unwrap_or(0);
    let mut put = |name: &str, change: &dyn Fn(&Json) -> Option<Json>| {
        if let Some(slot) = field(name).and_then(|at| parts(&mut value)?.get_mut(at))
            && let Some(new) = change(slot)
        {
            *slot = new;
        }
    };
    match schema.table.as_str() {
        "menus" => put("options", &|_| Some(json!({ "list": [] }))),
        "items" => put("item_flags", &|old| Some(json!(old.as_u64()? & !flag("itp_merchandise")))),
        "parties" => put("party_flags", &|old| Some(json!(old.as_u64()? | flag("pf_disabled")))),
        "music" => {
            put(schema.fields.get(2).map_or("", |field| field.name.as_str()), &|_| Some(json!(0)));
            // the file has to be there no more
            let first = atlas.tables["music"].entries.first().and_then(|first| parts(&mut first.value.clone())?.get(1).cloned());
            put(schema.fields.get(1).map_or("", |field| field.name.as_str()), &|_| first.clone());
        }
        "info_pages" => [1, 2].into_iter().for_each(|n| put(schema.fields.get(n).map_or("", |field| field.name.as_str()), &|_| Some(json!(" ")))),
        _ => {}
    }
    // the first one of a run gives the run its name (`trp_walkers_begin`), the one behind it too
    let named = |name: &str| atlas.ranges.iter().any(|range| range.value.as_str() == Some(name));
    let tag = atlas.tables.get(&schema.table).and_then(|table| table.ref_tag.as_deref()).unwrap_or_default();
    let (id, name) = (entry.id.as_deref().unwrap_or_default(), entry.name.as_deref().unwrap_or_default());
    if !named(id) && !named(&format!("{tag}_{name}"))
        && let Some(first) = parts(&mut value).and_then(|parts| parts.first_mut()).filter(|first| first.as_str().is_some_and(|first| first == name))
    {
        *first = json!(format!("removed_{}", entry.index));
    }
    value
}

/// One error for every line of the project that still uses a removed record, and for every talk line that
/// goes on in a state nobody answers in any more.
pub(super) fn uses(atlas: &Atlas, schemas: &[Schema], removed: &[Removed], records: &BTreeMap<String, Vec<Parsed>>, errors: &mut Vec<String>) {
    let mut references: HashMap<String, &Removed> = HashMap::new();
    // `walkers_end` is the record after the last walker: code that goes through the walkers does not use it
    let edges: HashSet<&str> = atlas.ranges.iter().filter_map(|range| range.value.as_str()).collect();
    for gone in removed.iter().filter(|gone| !gone.fixed) {
        let Some(table) = atlas.tables.get(&gone.table) else { continue };
        let entry = &table.entries[gone.index];
        if let Some(id) = &entry.id {
            references.insert(id.clone(), gone);
        }
        if let (Some(tag), Some(name)) = (&table.ref_tag, &entry.name) {
            references.insert(format!("{tag}_{name}"), gone);
        }
    }
    let answered: HashSet<&str> = records.get("dialogs").into_iter().flatten().filter_map(|line| state(&line.value, 1)).collect();
    let native: HashSet<&str> =
        atlas.tables.get("dialogs").into_iter().flat_map(|table| &table.entries).filter_map(|entry| state(&entry.value, 1)).collect();
    // a line that cannot be read is no line that is missing
    let unread: Vec<String> = errors.clone();
    let is_read = |file: &std::path::Path| !unread.iter().any(|error| error.starts_with(&format!("{}: ", file.display())));
    unheard(records, &native, &is_read, errors);
    for schema in schemas {
        for record in records.get(&schema.table).into_iter().flatten() {
            let mut found: Vec<&Removed> = Vec::new();
            texts(&record.value, &mut |text| {
                if let Some(gone) = references.get(text) {
                    found.push(gone);
                }
            });
            for (kind, at) in form::field_references(atlas, schema, &record.value) {
                found.extend(removed.iter().filter(|gone| !gone.fixed && gone.table == kind && gone.index == at));
            }
            found.sort_by_key(|gone| (&gone.table, gone.index));
            found.dedup();
            for gone in found {
                let mut lines = lines_with(&record.text, &gone.name);
                if lines.is_empty() {
                    let tag = atlas.tables.get(&gone.table).and_then(|table| table.ref_tag.as_deref()).unwrap_or_default();
                    let id = atlas.tables.get(&gone.table).and_then(|table| table.entries[gone.index].id.as_deref());
                    if id.is_some_and(|id| edges.contains(id)) || edges.contains(format!("{tag}_{}", gone.name).as_str()) {
                        continue;
                    }
                    lines.push(0);
                }
                for line in lines {
                    errors.push(format!("{}: line {}: {}", record.file.display(), record.line(line), uses_it(&gone.kind, &gone.name, gone.at.as_ref())));
                }
            }
            if schema.table == "dialogs"
                && let Some(to) = state(&record.value, 4).filter(|to| !answered.contains(to) && !super::talk::FIXED.contains(to))
            {
                if !native.contains(to) && !is_read(&record.file) {
                    continue;
                }
                let why = if native.contains(to) { "this project removed every line that starts there" } else { "there is no such talk" };
                errors.push(format!("{}: line {}: the talk goes on in `{to}`, but {why}", record.file.display(), record.last_line()));
            }
        }
    }
}

/// A talk of the modder's that nothing leads to is never held: `talk TavernKeeper;`, where the game's is
/// `tavernkeeperTalk`.
fn unheard(records: &BTreeMap<String, Vec<Parsed>>, native: &HashSet<&str>, is_read: &dyn Fn(&std::path::Path) -> bool, errors: &mut Vec<String>) {
    let lines = || records.get("dialogs").into_iter().flatten();
    let led_to: HashSet<&str> = lines().filter_map(|line| state(&line.value, 4)).collect();
    let mut told = HashSet::new();
    for record in lines() {
        let Some(from) = state(&record.value, 1) else { continue };
        if native.contains(from) || led_to.contains(from) || super::talk::FIXED.contains(&from) || !is_read(&record.file) || !told.insert(from) {
            continue;
        }
        let bare = |name: &str| name.replace('_', "").to_ascii_lowercase();
        let mut near: Vec<&str> = native.iter().copied().filter(|name| bare(name).starts_with(&bare(from))).collect();
        // `tavernkeeper_talk` before `tavernkeeper_job_search`
        near.sort_by_key(|name| (!name.ends_with("_talk"), name.len(), *name));
        let near: Vec<String> = near.iter().take(3).map(|name| format!("`talk {};`", uw_core::pascal::camel(name, false))).collect();
        let said = uw_core::pascal::camel(from, false);
        let so = match near.is_empty() {
            true => format!("a talk begins with `talk start with Ymira;`, or another line goes on here with `goto {said};`"),
            false => format!("to add to one of the game's: {}", near.join(", ")),
        };
        errors.push(format!("{}: line {}: nothing leads to the talk `{said}`, so nobody ever holds it; {so}", record.file.display(), record.line(0)));
    }
}

fn state(value: &Json, at: usize) -> Option<&str> {
    value.get("list")?.get(at)?.as_str()
}

fn texts<'j>(value: &'j Json, each: &mut impl FnMut(&'j str)) {
    match value {
        Json::String(text) => each(text),
        Json::Array(items) => items.iter().for_each(|item| texts(item, each)),
        Json::Object(map) => map.values().for_each(|item| texts(item, each)),
        _ => {}
    }
}

/// The line with blanks for its comment and for what its texts say; what `{…}` in one asks for stays.
fn without_texts(line: &str) -> String {
    let (mut quoted, mut depth, mut before) = (false, 0usize, ' ');
    let mut out = String::with_capacity(line.len());
    for (at, c) in line.char_indices() {
        let escaped = quoted && before == '\\';
        before = if escaped { ' ' } else { c };
        match c {
            '/' if !quoted && line[at..].starts_with("//") => break,
            '"' if !escaped => (quoted, depth) = (!quoted, 0),
            '{' if quoted => depth += 1,
            '}' if quoted => depth = depth.saturating_sub(1),
            _ if quoted && depth == 0 => {
                out.push(' ');
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// The lines of a record (from 0) that say `name`.
fn lines_with(text: &str, name: &str) -> Vec<usize> {
    let inside = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let says = |line: &str| {
        let code = without_texts(line);
        // an option may be called as the menu it opens
        code.match_indices(name).any(|(at, _)| !code[..at].ends_with("option ") && !inside(code[..at].chars().next_back()) && !inside(code[at + name.len()..].chars().next()))
    };
    text.lines().enumerate().filter(|(_, line)| says(line)).map(|(n, _)| n).collect()
}

/// The paths of the operation blocks of every record, by `(table, index)`.
pub(super) fn block_paths(atlas: &Atlas) -> HashMap<(String, usize), Vec<Vec<usize>>> {
    let mut paths: HashMap<(String, usize), Vec<Vec<usize>>> = HashMap::new();
    for block in crate::extract::all(atlas) {
        paths.entry((block.table, block.index)).or_default().push(block.path);
    }
    paths
}

#[test]
fn a_name_in_a_text_is_no_use_of_the_thing() {
    let says = "script x {\n    message(\"sword of old\")\n    message(\"{sword.name} // sword\")\n    a = sword // sword\n    b = 1 // sword\n}\n";
    assert_eq!(lines_with(says, "sword"), [2, 3]);
}

#[test]
fn an_option_called_as_a_menu_does_not_use_it() {
    let menu = "menu camp {\n    option camp_cheat \"Go\" {\n        menu.camp_cheat.jump()\n    }\n}\n";
    assert_eq!(lines_with(menu, "camp_cheat"), [2]);
}

/// The name a record that does not read is written with: `menu camp {` -> `camp`.
pub(super) fn header_name(text: &str) -> Option<String> {
    let rest = text.trim_start().split_once(char::is_whitespace)?.1.trim_start();
    let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    (!name.is_empty()).then_some(name)
}

impl Removed {
    /// One line for the one who builds.
    pub fn note(&self) -> String {
        let more = self
            .range
            .as_deref()
            .map(|range| format!("; it still counts as one of `{range}`, so code that goes through all of them meets it"))
            .unwrap_or_default();
        format!("removed: {} {}{more}", super::kind_said(&self.kind), self.name)
    }
}
