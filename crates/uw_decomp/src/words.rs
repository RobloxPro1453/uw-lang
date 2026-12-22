//! The words a module is read with, without the kit: the engine's operations, the constants and the names of the
//! groups, from `kit-meta/`. What the records are comes from the game's own files ([`crate::open::module`]).

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use serde_json::{json, Value as Json};
use uw_atlas::Atlas;

const OPERATIONS: &str = include_str!("../../../kit-meta/easy/ops.json");
const CONSTANTS: &str = include_str!("../../../kit-meta/easy/constants.json");
const SLOTS: &str = include_str!("../../../kit-meta/easy/slots.json");
/// What those three leave out (`py/words.py`).
const REST: &str = include_str!("../../../kit-meta/words.json");

#[derive(Deserialize)]
struct Operations {
    ops: Vec<Operation>,
}

#[derive(Deserialize)]
struct Operation {
    native: String,
    code: u64,
    doc: String,
    line: Option<u32>,
}

#[derive(Deserialize)]
struct Constant {
    native: String,
    value: Json,
    /// `slot_agent_team = 7 (module_constants.py:67)`
    doc: String,
    line: Option<u32>,
}

impl Constant {
    fn module(&self) -> &str {
        self.doc.rsplit_once('(').and_then(|(_, place)| place.split_once(".py")).map_or("module_constants", |(module, _)| module)
    }
}

#[derive(Deserialize)]
struct Rest {
    kit_hash: String,
    native: String,
    sets: Vec<String>,
    fails: Vec<String>,
    sets_global: Vec<String>,
    tables: serde_json::Map<String, Json>,
    groups: serde_json::Map<String, Json>,
    /// table -> name in the game's files -> the kit's name
    called: BTreeMap<String, BTreeMap<String, String>>,
}

fn read<'t, T: Deserialize<'t>>(text: &'t str) -> T {
    serde_json::from_str(text).expect("the metadata of this repository reads")
}

/// An atlas that has every word and no record.
pub fn atlas() -> Atlas {
    let (operations, rest): (Operations, Rest) = (read(OPERATIONS), read(REST));
    let mut constants: Vec<Constant> = read(CONSTANTS);
    constants.extend(read::<Vec<Constant>>(SLOTS));
    // where two say the same number the kit's first one counts, so they stand as the kit has them
    constants.sort_by(|a, b| (a.module(), a.line).cmp(&(b.module(), b.line)));
    let is = |names: &[String], name: &str| names.iter().any(|known| known == name);
    let mut operations = operations.ops;
    operations.sort_by_key(|op| op.line);
    let ops: Vec<Json> = operations
        .iter()
        .map(|op| {
            let name = &op.native;
            json!({
                "name": name, "code": op.code, "line": op.line, "signature": op.doc,
                "lhs": is(&rest.sets, name), "can_fail": is(&rest.fails, name), "global_lhs": is(&rest.sets_global, name),
            })
        })
        .collect();
    let numbers = constants.iter().filter(|constant| ["_begin", "_end"].iter().any(|end| constant.native.ends_with(end)));
    let ranges: Vec<Json> = numbers
        .map(|constant| json!({ "name": constant.native, "value": constant.value, "line": constant.line }))
        .chain(rest.groups.iter().map(|(name, value)| json!({ "name": name, "value": value, "line": null })))
        .collect();
    let constants: Vec<Json> = constants
        .iter()
        .map(|constant| json!({ "name": constant.native, "value": constant.value, "module": constant.module(), "line": constant.line }))
        .collect();
    let mut tables = rest.tables;
    for table in tables.values_mut() {
        table["entries"] = json!([]);
    }
    let words = json!({
        "schema": uw_atlas::SCHEMA, "kit_hash": null, "ops": ops, "hooks": [], "ranges": ranges, "constants": constants,
        "globals": [], "tables": tables,
    });
    serde_json::from_value::<Atlas>(words).expect("the metadata of this repository makes an atlas").reindexed()
}

/// The kit whose Native a module is, by the sums of its files: a project of one goes on with the other.
pub fn kit_of(sums: &str) -> Option<String> {
    let rest: Rest = read(REST);
    (rest.native == sums).then_some(rest.kit_hash)
}

/// Gives the records of the game's Native the names the kit has for them, where its files say another.
pub fn call_as_the_kit(mut atlas: Atlas) -> Atlas {
    fn walk(value: &mut Json, names: &HashMap<String, String>) {
        match value {
            Json::String(text) => {
                if let Some(name) = names.get(text) {
                    text.clone_from(name);
                }
            }
            Json::Array(items) => items.iter_mut().for_each(|item| walk(item, names)),
            Json::Object(map) => map.values_mut().for_each(|item| walk(item, names)),
            _ => {}
        }
    }
    let rest: Rest = read(REST);
    let mut references = HashMap::new();
    for (table, names) in &rest.called {
        // only a scene prop is spoken of as it is written
        let said = |name: &str| if table == "scene_props" { name.to_owned() } else { name.to_lowercase() };
        let Some(table) = atlas.tables.get_mut(table) else { continue };
        let (tag, prefix) = (table.ref_tag.clone().unwrap_or_default(), table.id_prefix.clone().unwrap_or_default());
        for entry in &mut table.entries {
            let Some(name) = entry.name.as_ref().and_then(|name| names.get(name)) else { continue };
            let was = entry.name.replace(name.clone()).unwrap_or_default();
            entry.id = entry.id.take().map(|_| format!("{prefix}{}", said(name)));
            if let Some(first) = crate::items_mut(&mut entry.value).and_then(|parts| parts.first_mut()) {
                *first = Json::from(name.clone());
            }
            references.insert(format!("{tag}_{}", said(&was)), format!("{tag}_{}", said(name)));
        }
    }
    atlas.tables.values_mut().flat_map(|table| &mut table.entries).for_each(|entry| walk(&mut entry.value, &references));
    atlas.reindexed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_kits() {
        let words = atlas();
        assert_eq!((words.ops.len(), words.tables.len()), (1060, 27));
        assert!(words.op("eq").unwrap().can_fail && words.op("store_add").unwrap().lhs && !words.op("call_script").unwrap().lhs);
        assert_eq!(words.op_for_code(3).unwrap().name, "try_end");
        assert_eq!(words.table_for_tag("mnu"), Some("menus"));
        assert!(words.constant("slot_troop_occupation").is_some() && words.constant("plyr").is_some());
        assert!(words.ranges.iter().any(|range| range.name == "npc_kingdoms_begin" && range.value == "fac_kingdom_1"));
        assert_eq!(kit_of("something else"), None);
    }

    /// What `py/words.py` and `uw easy` wrote is still what the kit says, where there is one.
    #[test]
    fn the_words_say_the_same_as_an_atlas_of_the_kit() {
        let Ok(kit) = Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json")) else { return };
        let words = atlas();
        for op in &kit.ops {
            let own = words.op(&op.name).unwrap_or_else(|| panic!("no {}", op.name));
            assert_eq!((own.code, &own.signature, own.lhs, own.can_fail, own.global_lhs), (op.code, &op.signature, op.lhs, op.can_fail, op.global_lhs), "{}", op.name);
            assert_eq!(words.op_for_code(op.code).map(|op| &op.name), kit.op_for_code(op.code).map(|op| &op.name));
        }
        for constant in &kit.constants {
            assert_eq!(words.constant(&constant.name).map(|own| &own.value), kit.constant(&constant.name).map(|kit| &kit.value));
        }
        for range in &kit.ranges {
            assert!(words.ranges.iter().any(|own| own.name == range.name && own.value == range.value), "{}", range.name);
        }
    }
}
