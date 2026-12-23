//! Native records a project took out (second text only).
//!
//! A removed record keeps its place: the numbers of the records after it, the places the engine counts on
//! and a player's save all stay as they were. What stands there does nothing any more: a script or menu is
//! empty, an item is sold nowhere, a party is switched off. What still uses the record is an error that
//! names the file and the line.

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

/// The records of `entries` that `present` does not have, and an error for each the engine needs.
pub(super) fn find(
    atlas: &Atlas,
    schema: &Schema,
    present: &[Parsed],
    unread: &HashSet<(String, String)>,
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
        let name = entry.id.as_deref().and_then(|id| atlas.game_name(id)).unwrap_or(&id).to_owned();
        // it is there, it only does not read: its own error says so
        if [&id, &name].iter().any(|name| unread.contains(&(schema.table.clone(), (*name).clone()))) {
            continue;
        }
        out.push(Removed {
            table: schema.table.clone(),
            kind: schema.kind.clone(),
            name,
            index: entry.index,
            range: matches!(schema.table.as_str(), "troops" | "parties").then(|| range_of(atlas, &schema.table, entry.index)).flatten(),
            fixed: false,
        });
    }
    if !out.is_empty() {
        let fixed = hardwired();
        for gone in &mut out {
            let entry = &table.entries[gone.index];
            let id = entry.id.clone().unwrap_or_default();
            let called = schema.table == "scripts" && entry.name.as_deref().is_some_and(|name| name.starts_with("game_"));
            if called || fixed.contains(&(schema.table.clone(), id)) {
                gone.fixed = true;
                errors.push(format!(
                    "{} {}: the game itself uses this one; change it, but do not remove it (put the record back)",
                    super::kind_said(&gone.kind), gone.name
                ));
            }
        }
    }
    out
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
        "music" => put(schema.fields.get(2).map_or("", |field| field.name.as_str()), &|_| Some(json!(0))),
        _ => {}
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
                    errors.push(format!("{}: line {}: uses {} `{}`, which this project removed", record.file.display(), record.line(line), super::kind_said(&gone.kind), gone.name));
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

/// The lines of a record (from 0) that say `name`.
fn lines_with(text: &str, name: &str) -> Vec<usize> {
    let inside = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let says = |line: &str| {
        let code = line.split("//").next().unwrap_or(line);
        code.match_indices(name).any(|(at, _)| !inside(code[..at].chars().next_back()) && !inside(code[at + name.len()..].chars().next()))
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
