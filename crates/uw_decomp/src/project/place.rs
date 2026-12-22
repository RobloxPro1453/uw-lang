//! A new record inside one of the game's groups (`group := Kingdoms;`) or right after another record
//! (`after := …;`). The game takes "every kingdom" as a run of records, so a record at the end of its table is in
//! none of them. Whatever stands behind the new record gets another number, and so does everything that says it by
//! its number.

use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;
use uw_atlas::Atlas;

/// Where a record says it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    Group(String),
    After(String),
}

/// Takes the `group` or `after` line out of a record; with its line, counted from the record's first.
pub(super) fn take(record: &mut String) -> Option<(Place, usize)> {
    if let Some((group, line)) = super::take_line(record, "group ") {
        return Some((Place::Group(group), line));
    }
    super::take_line(record, "after ").map(|(name, line)| (Place::After(name), line))
}

/// Puts `placed` where they belong among the records of their table. `values` are the others, in order.
pub(super) fn put(atlas: &Atlas, table: &str, values: &mut Vec<Json>, placed: Vec<(Place, Json, String)>, errors: &mut Vec<String>) {
    let at = |values: &[Json], id: &str| values.iter().position(|value| name_of(value) == Some(id));
    // a second one after the same record stands behind the first
    let mut behind: HashMap<String, String> = HashMap::new();
    for (place, value, said) in placed {
        let own = name_of(&value).unwrap_or("").to_owned();
        let spot = match &place {
            Place::Group(group) => end_of(atlas, table, group).and_then(|end| at(values, &end).ok_or(format!("the end of the group `{group}` is gone"))),
            Place::After(name) => {
                let mut last = super::load::reference_id(atlas, table, name)
                    .and_then(|id| atlas.entry_by_id(&id).and_then(|(_, entry)| entry.name.clone()))
                    .unwrap_or_else(|| name.clone());
                while let Some(next) = behind.get(&last) {
                    last = next.clone();
                }
                behind.insert(last.clone(), own);
                at(values, &last).map(|at| at + 1).ok_or_else(|| format!("nothing in {table} is called `{name}`"))
            }
        };
        match spot {
            Ok(spot) => values.insert(spot, value),
            Err(message) => errors.push(format!("{said}: {message}")),
        }
    }
}

/// The name of the record a group ends before.
pub(super) fn end_of(atlas: &Atlas, table: &str, group: &str) -> Result<String, String> {
    let ends = atlas.ranges.iter().filter_map(|range| {
        let (found, entry) = atlas.resolve_ref(range.value.as_str()?)?;
        (found == table).then_some((range.name.strip_suffix("_end")?, entry))
    });
    let ends: Vec<_> = ends.collect();
    if let Some((_, entry)) = ends.iter().find(|(name, _)| *name == group) {
        return entry.name.clone().ok_or_else(|| format!("the group `{group}` has no end"));
    }
    let near = uw_atlas::near::near(group, ends.iter().map(|(name, _)| *name));
    Err(match near.first() {
        Some(near) => format!("{table} have no group `{group}`; did you mean `{near}`?"),
        None => {
            let mut names: Vec<&str> = ends.iter().map(|(name, _)| *name).collect();
            names.sort_unstable();
            format!("{table} have no group `{group}`; there is {}", names.join(", "))
        }
    })
}

pub(super) fn name_of(value: &Json) -> Option<&str> {
    crate::items(value)?.first()?.as_str()
}

/// The new numbers of Native's records in the tables where they changed.
#[derive(Debug, Default)]
pub struct Moves {
    tables: HashMap<String, Vec<u64>>,
    /// the statements of Native that say a record by its number: (table, record) -> (statement, argument, its table)
    said: HashMap<(String, String), Vec<(Json, usize, String)>>,
}

impl Moves {
    /// `order` gives a table's records in their new order.
    pub(super) fn of(atlas: &Atlas, order: &std::collections::BTreeMap<String, Vec<Json>>) -> Moves {
        let mut tables = HashMap::new();
        for (table, values) in order {
            let Some(native) = atlas.tables.get(table).map(|table| &table.entries) else { continue };
            if native.first().is_none_or(|entry| entry.name.is_none()) {
                continue;
            }
            // names do repeat: the same turn of a name is the same record
            let mut places: HashMap<&str, std::collections::VecDeque<u64>> = HashMap::new();
            for (at, value) in values.iter().enumerate() {
                places.entry(name_of(value).unwrap_or("")).or_default().push_back(at as u64);
            }
            let moved: Vec<u64> = native
                .iter()
                .map(|entry| name_of(&entry.value).and_then(|name| places.get_mut(name)?.pop_front()).unwrap_or(entry.index as u64))
                .collect();
            if moved.iter().enumerate().any(|(old, new)| old as u64 != *new) {
                tables.insert(table.clone(), moved);
            }
        }
        Moves::new(atlas, tables)
    }

    fn new(atlas: &Atlas, tables: HashMap<String, Vec<u64>>) -> Moves {
        let mut said: HashMap<(String, String), Vec<(Json, usize, String)>> = HashMap::new();
        if tables.is_empty() {
            return Moves { tables, said };
        }
        let prefixes: Vec<(&str, &String)> = atlas.tables.iter().filter_map(|(name, table)| Some((table.id_prefix.as_deref()?, name))).collect();
        for (name, table) in &atlas.tables {
            for entry in &table.entries {
                for (path, constant) in &entry.names {
                    let Some((_, meant)) = prefixes.iter().find(|(prefix, _)| constant.starts_with(prefix)) else { continue };
                    // `skl_max_level` of the headers begins like a skill
                    if !tables.contains_key(*meant) || atlas.entry_by_id(constant).is_none() {
                        continue;
                    }
                    let steps: Vec<usize> = path.split('.').filter_map(|step| step.parse().ok()).collect();
                    let Some((argument, to)) = steps.split_last().filter(|(_, to)| !to.is_empty()) else { continue };
                    let Some(statement) = to.iter().try_fold(&entry.value, |value, step| crate::items(value)?.get(*step)) else { continue };
                    // a statement begins with its number; the lists of a record do not count here
                    if is_statement(name, to) {
                        said.entry((name.clone(), key(name, &entry.value))).or_default().push((statement.clone(), *argument, (*meant).clone()));
                    }
                }
            }
        }
        Moves { tables, said }
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    fn to(&self, table: &str, old: u64) -> Option<u64> {
        self.tables.get(table)?.get(old as usize).copied()
    }

    /// Gives the numbers in one record of `table` their new value. Every place Native has such a number is here;
    /// the test below goes through all of Native.
    pub fn renumber(&self, table: &str, value: &mut Json) {
        if self.is_empty() {
            return;
        }
        if let Some(said) = self.said.get(&(table.to_owned(), key(table, value))) {
            self.statements(said, value);
        }
        let low = |bits: u32| (1u64 << bits) - 1;
        match table {
            "troops" => {
                self.field(value, 4, "scenes", low(16));
                self.field(value, 6, "factions", u64::MAX);
                self.list(value, 7, "items", None);
            }
            "items" => self.list(value, 9, "factions", None),
            "parties" => {
                self.field(value, 2, "map_icons", low(8));
                self.field(value, 4, "party_templates", u64::MAX);
                self.field(value, 5, "factions", u64::MAX);
                self.list(value, 10, "troops", Some(0));
            }
            "party_templates" => {
                self.field(value, 2, "map_icons", low(8));
                self.field(value, 4, "factions", u64::MAX);
                self.list(value, 6, "troops", Some(0));
            }
            "mission_templates" => {
                for point in at(value, 4).and_then(items_mut).into_iter().flatten() {
                    self.list(point, 5, "items", None);
                }
            }
            "presentations" => self.field(value, 2, "meshes", u64::MAX),
            "map_icons" => self.field(value, 4, "sounds", u64::MAX),
            "skins" => {
                self.field(value, 15, "particle_systems", u64::MAX);
                self.field(value, 16, "particle_systems", u64::MAX);
            }
            "dialogs" => self.partner(value),
            _ => {}
        }
    }

    /// Who a line of talk is with: a troop or a party template, marks, and maybe a second troop.
    fn partner(&self, value: &mut Json) {
        const NOBODY: u64 = 0xfff;
        const REPEATS: u64 = 0xf000;
        const TEMPLATE: u64 = 0x2_0000;
        let Some(field) = at(value, 0) else { return };
        let Some(all) = field.as_u64() else { return };
        let (who, second) = (all & NOBODY, all >> 20);
        let mut new = all;
        if all & REPEATS == 0 && who != NOBODY {
            let table = if all & TEMPLATE == 0 { "troops" } else { "party_templates" };
            new = new & !NOBODY | self.to(table, who).unwrap_or(who);
        }
        if second != 0 {
            new = new & 0xf_ffff | self.to("troops", second).unwrap_or(second) << 20;
        }
        if new != all {
            *field = Json::from(new);
        }
    }

    fn number(&self, field: &mut Json, table: &str, mask: u64) {
        if let Some(all) = field.as_u64()
            && let Some(new) = self.to(table, all & mask)
        {
            *field = Json::from(all & !mask | new);
        }
    }

    fn field(&self, value: &mut Json, n: usize, table: &str, mask: u64) {
        if self.tables.contains_key(table)
            && let Some(field) = at(value, n)
        {
            self.number(field, table, mask);
        }
    }

    /// The numbers of a list, or the ones at `inside` of its members.
    fn list(&self, value: &mut Json, n: usize, table: &str, inside: Option<usize>) {
        if !self.tables.contains_key(table) {
            return;
        }
        for member in at(value, n).and_then(items_mut).into_iter().flatten() {
            let inside = inside.or(member.is_array().then_some(0));
            let number = match inside {
                Some(n) => at(member, n),
                None => Some(member),
            };
            if let Some(number) = number {
                self.number(number, table, u64::MAX);
            }
        }
    }

    fn statements(&self, said: &[(Json, usize, String)], value: &mut Json) {
        let here: Vec<_> = said.iter().filter(|(statement, _, _)| statement == value).collect();
        for (_, argument, table) in &here {
            if let Some(argument) = at(value, *argument) {
                self.number(argument, table, u64::MAX);
            }
        }
        if !here.is_empty() {
            return;
        }
        items_mut(value).into_iter().flatten().for_each(|item| self.statements(said, item));
    }
}

/// Is what `to` leads to a statement of code, and not a member of a list?
fn is_statement(table: &str, to: &[usize]) -> bool {
    matches!((table, to.first()), ("scripts", Some(1)) | ("menus", Some(4 | 5)) | ("dialogs", Some(2 | 5)))
        || matches!(table, "triggers" | "simple_triggers")
        || matches!((table, to.first()), ("mission_templates", Some(5)) | ("presentations", Some(3)) | ("scene_props", Some(4)) | ("tableau_materials", Some(7)))
        || matches!((table, to.first()), ("items", Some(8)) | ("map_icons", Some(5..)))
}

/// What a record is known by; a line of talk by the two states it joins.
fn key(table: &str, value: &Json) -> String {
    let word = |n: usize| crate::items(value).and_then(|items| items.get(n)).and_then(Json::as_str).unwrap_or("");
    if table == "dialogs" { format!("{}:{}", word(1), word(4)) } else { word(0).to_owned() }
}

pub(super) fn items_mut(value: &mut Json) -> Option<&mut Vec<Json>> {
    match value {
        Json::Object(map) => map.get_mut("list")?.as_array_mut(),
        Json::Array(items) => Some(items),
        _ => None,
    }
}

fn at(value: &mut Json, n: usize) -> Option<&mut Json> {
    items_mut(value)?.get_mut(n)
}

/// The groups of a table a record can be put in.
pub fn groups<'a>(atlas: &'a Atlas, table: &str) -> HashSet<&'a str> {
    let ends = atlas.ranges.iter().filter_map(|range| Some((range.name.strip_suffix("_end")?, atlas.resolve_ref(range.value.as_str()?)?.0)));
    ends.filter(|(_, found)| *found == table).map(|(name, _)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_one_stands_inside_its_group() {
        let row = |n: usize, name: &str| serde_json::json!({"index": n, "id": format!("fac_{name}"), "name": name, "value": [name, 0]});
        let atlas = serde_json::json!({
            "schema": 1, "kit_hash": null, "ops": [], "hooks": [], "constants": [], "globals": [],
            "ranges": [{"name": "kingdoms_begin", "value": "fac_a", "line": 1}, {"name": "kingdoms_end", "value": "fac_end", "line": 2}],
            "tables": {"factions": {"module": "m", "var": "factions", "id_file": "ID_factions", "id_prefix": "fac_", "ref_tag": "fac",
                "entries": [row(0, "none"), row(1, "a"), row(2, "b"), row(3, "end"), row(4, "last")]}}});
        let atlas = Atlas::from_str(&atlas.to_string()).unwrap();
        let native: Vec<Json> = atlas.tables["factions"].entries.iter().map(|entry| entry.value.clone()).collect();
        let new = |place: Place, name: &str| (place, serde_json::json!([name, 0]), "x.uw: line 2".to_owned());
        let group = || Place::Group("kingdoms".into());
        let (mut values, mut errors) = (native.clone(), Vec::new());
        let placed = vec![new(group(), "c"), new(group(), "d"), new(Place::After("a".into()), "a1"), new(Place::After("a".into()), "a2")];
        put(&atlas, "factions", &mut values, placed, &mut errors);
        let names: Vec<_> = values.iter().filter_map(name_of).collect();
        assert_eq!((names, errors.as_slice()), (vec!["none", "a", "a1", "a2", "b", "c", "d", "end", "last"], &[][..]));

        let moves = Moves::of(&atlas, &std::collections::BTreeMap::from([("factions".to_owned(), values)]));
        let mut item = serde_json::json!(["bow", 0, 0, 0, 0, 0, 0, 0, 0, {"list": [1, 2, 3]}]);
        moves.renumber("items", &mut item);
        assert_eq!(item[9], serde_json::json!({"list": [1, 4, 7]}));

        put(&atlas, "factions", &mut native.clone(), vec![new(Place::Group("kingdom".into()), "e")], &mut errors);
        assert_eq!(errors, ["x.uw: line 2: factions have no group `kingdom`; did you mean `kingdoms`?"]);
    }

    /// Native dumped twice, the second time with every number of a record but 0 one higher (0 also means
    /// "none", and the first record of a table never moves): each of those numbers has to
    /// be found, and nothing else. `UW_ATLAS_A=<a.json> UW_ATLAS_B=<b.json> cargo test -p uw_decomp place -- --ignored`
    #[test]
    #[ignore = "needs two dumps of the kit"]
    fn every_number_of_native_is_known() {
        let open = |name: &str| Atlas::from_path(std::env::var(name).unwrap()).unwrap();
        let (a, b) = (open("UW_ATLAS_A"), open("UW_ATLAS_B"));
        // the kit's code takes its skills from a header, and the game fixes their order
        let tables = a.tables.iter().filter(|(name, table)| table.id_prefix.is_some() && *name != "skills");
        let moves = Moves::new(&a, tables.map(|(name, table)| (name.clone(), (0..table.entries.len() as u64).map(|n| if n == 0 { 0 } else { n + 1 }).collect())).collect());
        let mut wrong = Vec::new();
        for (name, table) in &a.tables {
            for (entry, wanted) in table.entries.iter().zip(&b.tables[name].entries) {
                let mut value = entry.value.clone();
                moves.renumber(name, &mut value);
                if value != wanted.value {
                    wrong.push(format!("{name} {:?}", entry.id));
                }
            }
        }
        assert!(wrong.is_empty(), "{} records: {:?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }
}
