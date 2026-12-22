//! What one module has another way than the other: record by record, found by name. A number that points at a
//! record is that record's name here ([`crate::merge`]), so a thing put in the middle of a list changes nothing else.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

use crate::merge::{is_local, items, items_mut, locals, named, pairs, rename, said};
use crate::records::Schema;

/// How two modules stand to each other in one table. Records are given by their place in it.
#[derive(Debug, Default, PartialEq)]
pub struct Table {
    pub name: String,
    /// how many records each of the two has
    pub total: (usize, usize),
    /// in both, and not the same
    pub changed: Vec<(usize, usize)>,
    pub added: Vec<usize>,
    pub gone: Vec<usize>,
    /// in both and the same, in another place among the others; only where the place says something
    pub moved: usize,
}

/// Below this share of common parts two lines of talk are two lines, not one that was changed.
const ALIKE: f64 = 0.5;

/// Every table of the two, compared.
pub fn tables(schemas: &[Schema], old: &Atlas, new: &Atlas) -> Vec<Table> {
    let ([a, b], none) = ([old, new].map(|atlas| named(atlas, schemas)), Vec::new());
    let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let compared = names.into_iter().map(|name| {
        let (a, b) = (a.get(name).unwrap_or(&none), b.get(name).unwrap_or(&none));
        let keyed = [old, new].iter().any(|atlas| atlas.tables.get(name).is_some_and(|table| table.entries.iter().any(|entry| entry.name.is_some())));
        let mut table = if keyed { by_name(a, b) } else { by_what_they_say(name, a, b) };
        table.name = name.clone();
        table.total = (a.len(), b.len());
        table
    });
    compared.collect()
}

fn by_name(a: &[(String, Json)], b: &[(String, Json)]) -> Table {
    let mut left: HashMap<String, usize> = a.iter().enumerate().map(|(at, (key, _))| (key.to_lowercase(), at)).collect();
    let mut out = Table::default();
    for (at, (key, value)) in b.iter().enumerate() {
        match left.remove(&key.to_lowercase()) {
            Some(old) if said(&a[old].1) == said(value) => {}
            Some(old) => out.changed.push((old, at)),
            None => out.added.push(at),
        }
    }
    out.gone = left.into_values().collect();
    out.gone.sort_unstable();
    out
}

/// Talk lines and map events have no name. The same ones are found first, then those that are nearly the same.
fn by_what_they_say(table: &str, a: &[(String, Json)], b: &[(String, Json)]) -> Table {
    let mut same: HashMap<String, VecDeque<usize>> = HashMap::new();
    a.iter().enumerate().for_each(|(at, (_, value))| same.entry(said(value)).or_default().push_back(at));
    let (mut found, mut left_b) = (Vec::new(), Vec::new());
    for (at, (_, value)) in b.iter().enumerate() {
        match same.get_mut(&said(value)).and_then(VecDeque::pop_front) {
            Some(old) => found.push(old),
            None => left_b.push(at),
        }
    }
    let mut left_a: Vec<usize> = same.into_values().flatten().collect();
    left_a.sort_unstable();
    let mut out = Table { moved: found.len() - longest_rising(&found), ..Table::default() };

    // a line of talk is changed only into one of the same state
    let mut groups: BTreeMap<String, Vec<(usize, Vec<String>)>> = BTreeMap::new();
    for at in left_a {
        groups.entry(group(table, &a[at].1)).or_default().push((at, parts(&a[at].1)));
    }
    let mut near = Vec::new();
    for new in &left_b {
        let own = parts(&b[*new].1);
        for (old, theirs) in groups.get(&group(table, &b[*new].1)).into_iter().flatten() {
            let share = common(theirs, &own);
            if share >= ALIKE {
                near.push((share, *old, *new));
            }
        }
    }
    near.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let (mut used_a, mut used_b) = (HashSet::new(), HashSet::new());
    for (_, old, new) in near {
        if !used_a.contains(&old) && !used_b.contains(&new) {
            used_a.insert(old);
            used_b.insert(new);
            out.changed.push((old, new));
        }
    }
    out.changed.sort_by_key(|(_, new)| *new);
    out.added = left_b.into_iter().filter(|at| !used_b.contains(at)).collect();
    out.gone = groups.into_values().flatten().map(|(at, _)| at).filter(|at| !used_a.contains(at)).collect();
    out.gone.sort_unstable();
    out
}

fn group(table: &str, value: &Json) -> String {
    let part = match table {
        "dialogs" => items(value).and_then(|parts| parts.get(1)),
        "skins" => items(value).and_then(|parts| parts.first()),
        _ => None,
    };
    part.map(said).unwrap_or_default()
}

/// What a record is made of, sorted: its fields, and each operation of its code.
fn parts(value: &Json) -> Vec<String> {
    let mut out = Vec::new();
    for (at, part) in items(value).into_iter().flatten().enumerate() {
        match part.get("list").and_then(Json::as_array) {
            Some(list) => out.extend(list.iter().map(said)),
            None => out.push(format!("{at} {}", said(part))),
        }
    }
    out.sort_unstable();
    out
}

/// How much of the two sorted lists is in both, 0 to 1.
fn common(a: &[String], b: &[String]) -> f64 {
    let (mut i, mut j, mut both) = (0, 0, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, both) = (i + 1, j + 1, both + 1),
        }
    }
    (2 * both) as f64 / (a.len() + b.len()).max(1) as f64
}

/// The length of the longest run of numbers that only goes up; what is not in it was moved.
fn longest_rising(numbers: &[usize]) -> usize {
    let mut ends: Vec<usize> = Vec::new();
    for number in numbers {
        let at = ends.partition_point(|end| end < number);
        if at == ends.len() { ends.push(*number) } else { ends[at] = *number }
    }
    ends.len()
}

/// Calls the local variables of `new` what `old`, the same record, calls them, and gives what both hold the same
/// names of numbers. The reader names a mod's variables and slots, and two mods need not get the same names for the
/// same thing.
pub fn call_alike(old: &mut Entry, new: &mut Entry) {
    let mut beside = HashMap::new();
    values_alike(&old.value, &mut new.value, (String::new(), String::new()), &mut beside);
    let back: HashMap<String, String> = beside.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
    let there = |names: &BTreeMap<String, String>, beside: &HashMap<String, String>| -> Vec<(String, String)> {
        let place = |path: &str| path.match_indices('.').map(|(at, _)| at).chain([path.len()]).find_map(|at| Some(format!("{}{}", beside.get(&path[..at])?, &path[at..])));
        names.iter().filter_map(|(path, name)| Some((place(path)?, name.clone()))).collect()
    };
    let (to_new, to_old) = (there(&old.names, &beside), there(&new.names, &back));
    new.names.extend(to_new);
    for (path, name) in to_old {
        old.names.entry(path).or_insert(name);
    }
}

/// `at`: where the two stand in their records; `beside` gets the places of what is the same in both.
fn values_alike(old: &Json, new: &mut Json, at: (String, String), beside: &mut HashMap<String, String>) {
    let step = |(a, b): &(String, String), i: usize, j: usize| {
        let put = |path: &str, n: usize| if path.is_empty() { n.to_string() } else { format!("{path}.{n}") };
        (put(a, i), put(b, j))
    };
    // the record itself: its fields stand where they stand (a line of talk is a list too)
    if at.0.is_empty()
        && let (Some(a), Some(b)) = (items(old), items_mut(new))
    {
        a.iter().zip(b).enumerate().for_each(|(n, (a, b))| values_alike(a, b, step(&at, n, n), beside));
        return;
    }
    let is_op = |item: &Json| item.is_u64() || item.as_array().is_some_and(|parts| parts.first().is_some_and(Json::is_u64));
    if let (Some(a), Some(b)) = (old.get("list").and_then(Json::as_array), new.get("list").and_then(Json::as_array)) {
        let holds_code = |items: &[Json]| items.iter().any(|item| item.get("list").is_some() || items_of(item).iter().any(|part| part.get("list").is_some()));
        if b.iter().all(is_op) && !holds_code(a) && !holds_code(b) {
            let b = renamed(a, b);
            let texts = |code: &[Json]| code.iter().map(Json::to_string).collect::<Vec<_>>();
            beside.extend(pairs(&texts(a), &texts(&b)).into_iter().enumerate().filter_map(|(i, j)| Some(step(&at, i, j?))));
            *new = serde_json::json!({ "list": b });
            return;
        }
        // options of a menu, events of a mission: the same one may have another number
        let texts = |items: &[Json]| items.iter().map(|item| said(items_of(item).iter().find(|part| part.get("list").is_none()).unwrap_or(item))).collect::<Vec<_>>();
        let found = pairs(&texts(a), &texts(b));
        let Some(b) = new.get_mut("list").and_then(Json::as_array_mut) else { return };
        for (i, (old, j)) in a.iter().zip(found).enumerate() {
            if let Some(j) = j {
                values_alike(old, &mut b[j], step(&at, i, j), beside);
            }
        }
    } else if let (Some(a), Some(b)) = (old.as_array(), new.as_array_mut()) {
        a.iter().zip(b).enumerate().for_each(|(n, (a, b))| values_alike(a, b, step(&at, n, n), beside));
    } else if old == new {
        beside.insert(at.0, at.1);
    }
}

fn items_of(value: &Json) -> &[Json] {
    items(value).map_or(&[], Vec::as_slice)
}

/// `code` with the names of `base`; a variable only `code` has keeps its own name where that is free.
fn renamed(base: &[Json], code: &[Json]) -> Vec<Json> {
    let known = locals(base);
    let mut out = rename(base, code, &mut known.clone());
    let mut own: HashMap<String, String> = HashMap::new();
    let mut taken = known.clone();
    for (now, was) in out.iter_mut().zip(code) {
        for (now, was) in now.as_array_mut().into_iter().flatten().zip(was.as_array().into_iter().flatten()) {
            let (Some(name), Some(was)) = (is_local(now).map(str::to_owned), is_local(was)) else { continue };
            if known.contains(&name) {
                continue;
            }
            let name = own.entry(name).or_insert_with(|| {
                let mut free = was.to_owned();
                let mut n = 2;
                while !taken.insert(free.clone()) {
                    free = format!("{was}_{n}");
                    n += 1;
                }
                free
            });
            *now = Json::from(name.clone());
        }
    }
    out
}

/// Do the two hold the same, whatever their variables are called?
pub fn is_same(a: &Json, b: &Json) -> bool {
    said(a) == said(b)
}

/// The options of a menu, the events of a mission, an item or a presentation: the part of a record that is a list
/// of things with code.
pub fn events(record: &Json) -> Option<&[Json]> {
    let has_code = |item: &Json| items_of(item).iter().any(|part| part.get("list").is_some());
    let lists = items_of(record).iter().rev().filter_map(|part| part.get("list")?.as_array());
    lists.map(Vec::as_slice).find(|list| !list.is_empty() && list.iter().all(has_code))
}

/// The ones that are in both lists, wherever they stand: their places in the two.
pub fn same_ones(a: &[Json], b: &[Json]) -> Vec<(usize, usize)> {
    let mut left: HashMap<String, VecDeque<usize>> = HashMap::new();
    a.iter().enumerate().for_each(|(at, one)| left.entry(said(one)).or_default().push_back(at));
    b.iter().enumerate().filter_map(|(at, one)| Some((left.get_mut(&said(one))?.pop_front()?, at))).collect()
}

/// For each line of `a`, the line of `b` that is it, in order.
pub fn same_lines(a: &[String], b: &[String]) -> Vec<Option<usize>> {
    pairs(a, b)
}

/// The kit's source may write a number of an operation as `(28)` with a comma behind it; it is that number.
pub fn plain_operands(atlas: &mut Atlas) {
    fn walk(value: &mut Json) {
        if value.get("list").is_some() && crate::parse_ops(value).is_some() {
            for operand in items_mut(value).into_iter().flatten().filter_map(Json::as_array_mut).flat_map(|op| op.iter_mut().skip(1)) {
                if let Some([one]) = operand.as_array().map(Vec::as_slice) {
                    *operand = one.clone();
                }
            }
            return;
        }
        items_mut(value).into_iter().flatten().for_each(walk);
    }
    atlas.tables.values_mut().flat_map(|table| &mut table.entries).for_each(|entry| walk(&mut entry.value));
}

/// `atlas` with other records in its tables: a project as it is now, on what it stands on.
pub fn with_records(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>) -> Atlas {
    let mut out = atlas.clone();
    let mut globals: HashSet<String> = out.globals.iter().cloned().collect();
    for (name, table) in &mut out.tables {
        let Some(values) = records.get(name) else { continue };
        for value in values {
            globals_of(value, &mut globals, &mut out.globals);
        }
        let id = |value: &Json| {
            let word = |at: usize| items_of(value).get(at).and_then(Json::as_str).unwrap_or_default();
            format!("dlga_{}:{}", word(1), word(4))
        };
        let found = values.iter().map(|value| (id(value), value.clone())).collect();
        table.entries = crate::open::entries(table.id_prefix.as_deref(), name, found, &atlas.tables[name].entries);
        // the source's names of the parts of a record that are still there, whichever place it has now
        let (mut same, mut called): (HashMap<String, Vec<&Entry>>, HashMap<&str, &Entry>) = Default::default();
        for entry in atlas.tables[name].entries.iter().rev() {
            same.entry(entry.value.to_string()).or_default().push(entry);
            if let Some(name) = entry.name.as_deref() {
                called.insert(name, entry);
            }
        }
        for entry in &mut table.entries {
            if let Some(twin) = same.get_mut(&entry.value.to_string()).and_then(Vec::pop) {
                entry.names.clone_from(&twin.names);
            } else if let Some(twin) = entry.name.as_deref().and_then(|name| called.get(name)) {
                let value = &entry.value;
                let there = |path: &str| at(&twin.value, path).is_some_and(|part| at(value, path) == Some(part));
                // `….3.0` is the only part of what stands at `….3`
                let names = twin.names.iter().filter(|(path, _)| there(path) || path.strip_suffix(".0").is_some_and(there));
                entry.names = names.map(|(path, name)| (path.clone(), name.clone())).collect();
            }
        }
    }
    out.reindexed()
}

fn at<'v>(value: &'v Json, path: &str) -> Option<&'v Json> {
    path.split('.').try_fold(value, |value, n| items(value)?.get(n.parse::<usize>().ok()?))
}

fn globals_of(value: &Json, known: &mut HashSet<String>, out: &mut Vec<String>) {
    match value {
        Json::String(text) => {
            if let Some(name) = text.strip_prefix('$').filter(|name| !known.contains(*name)) {
                known.insert(name.to_owned());
                out.push(name.to_owned());
            }
        }
        Json::Array(items) => items.iter().for_each(|item| globals_of(item, known, out)),
        Json::Object(map) => map.values().for_each(|item| globals_of(item, known, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rows(values: &[(&str, Json)]) -> Vec<(String, Json)> {
        values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect()
    }

    fn entry(value: Json, names: &[(&str, &str)]) -> Entry {
        Entry { index: 0, name: None, id: None, dup: None, line: None, value, names: names.iter().map(|(path, name)| (path.to_string(), name.to_string())).collect() }
    }

    #[test]
    fn a_number_in_brackets_is_that_number() {
        let whole = json!({"schema": 1, "kit_hash": "x", "ops": [], "constants": [], "globals": [], "ranges": [], "hooks": [], "tables": {"menus": {"module": "", "var": "", "id_file": null, "id_prefix": "menu_", "entries": [
            {"index": 0, "name": "a", "id": null, "dup": null, "line": null, "value": ["a", [7], {"list": [[3, [28], ":b"], 4]}]}
        ]}}});
        let mut atlas = Atlas::from_str(&whole.to_string()).unwrap();
        plain_operands(&mut atlas);
        assert_eq!(atlas.tables["menus"].entries[0].value, json!(["a", [7], {"list": [[3, 28, ":b"], 4]}]));
    }

    #[test]
    fn records_are_found_by_name_wherever_they_stand() {
        let a = rows(&[("ox", json!(["ox", 1])), ("hen", json!(["hen", 2])), ("cat", json!(["cat", 3]))]);
        let b = rows(&[("pig", json!(["pig", 9])), ("Ox", json!(["ox", 1.0])), ("cat", json!(["cat", 4]))]);
        assert_eq!(by_name(&a, &b), Table { changed: vec![(2, 2)], added: vec![0], gone: vec![1], ..Table::default() });
        assert_eq!(by_name(&a, &a), Table::default());
    }

    #[test]
    fn a_number_that_points_at_a_moved_record_is_no_change() {
        let atlas = |factions: &[&str], of: usize| {
            let entry = |index: usize, name: &str, value: Json| json!({"index": index, "name": name, "id": null, "dup": null, "line": null, "value": value});
            let factions: Vec<Json> = factions.iter().enumerate().map(|(at, name)| entry(at, name, json!([name, "x"]))).collect();
            let table = |tag: &str, entries: Json| json!({"module": "", "var": "", "id_file": null, "id_prefix": format!("{tag}_"), "ref_tag": tag, "entries": entries});
            let whole = json!({"schema": 1, "kit_hash": "x", "tables": {"factions": table("fac", json!(factions)), "troops": table("trp", json!([entry(0, "guard", json!(["guard", of]))]))}, "ops": [], "constants": [], "globals": [], "ranges": [], "hooks": []});
            Atlas::from_str(&whole.to_string()).unwrap()
        };
        let schema = |table: &str, ty: &str| Schema::from_toml(&format!("table = \"{table}\"\nkind = \"x\"\nid_prefix = \"\"\n[[fields]]\nname = \"id\"\nty = \"raw\"\nsource = \"\"\n[[fields]]\nname = \"of\"\nty = \"{ty}\"\nsource = \"\"\n")).unwrap();
        let schemas = [schema("factions", "raw"), schema("troops", "ref:factions")];
        let old = atlas(&["red", "blue"], 1);
        let of = |new: &Atlas| tables(&schemas, &old, new).into_iter().map(|table| (table.changed.len(), table.added.len())).collect::<Vec<_>>();
        assert_eq!(of(&atlas(&["red", "green", "blue"], 2)), [(0, 1), (0, 0)]);
        assert_eq!(of(&atlas(&["red", "green", "blue"], 1)), [(0, 1), (1, 0)]);
    }

    #[test]
    fn a_line_of_talk_is_the_same_wherever_it_stands_and_changed_when_nearly_the_same() {
        let line = |state: &str, text: &str, to: &str| json!({"list": [1, state, {"list": [[30, "$a", 1]]}, text, to, {"list": []}]});
        let a = rows(&[("", line("start", "Hello.", "hi")), ("", line("hi", "Bye.", "end")), ("", line("hi", "Stay.", "more"))]);
        let b = rows(&[("", line("hi", "Stay.", "more")), ("", line("start", "Hello!", "hi")), ("", line("new", "Bye.", "end")), ("", line("hi", "Bye.", "end"))]);
        let table = by_what_they_say("dialogs", &a, &b);
        assert_eq!((table.changed, table.added, table.gone, table.moved), (vec![(0, 1)], vec![2], vec![], 1));
    }

    #[test]
    fn variables_are_called_alike_and_a_new_one_keeps_its_name() {
        let mut old = entry(json!(["x", {"list": [[1, ":men", 5], [2, ":town", ":men"]]}]), &[("1.0.2", "five")]);
        let mut new = entry(json!(["x", {"list": [[9, ":value"], [1, ":count", 5], [2, ":men", ":count"], [3, ":men", ":value"]]}]), &[("0", "ex")]);
        call_alike(&mut old, &mut new);
        // the number both hold has one name, wherever it stands now
        assert_eq!(new.names, entry(Json::Null, &[("0", "ex"), ("1.1.2", "five")]).names);
        assert_eq!(old.names, entry(Json::Null, &[("0", "ex"), ("1.0.2", "five")]).names);
        assert_eq!(new.value, json!(["x", {"list": [[9, ":value"], [1, ":men", 5], [2, ":town", ":men"], [3, ":town", ":value"]]}]));
    }

    #[test]
    fn events_that_are_in_both_are_found_wherever_they_stand() {
        let event = |n: u32, var: &str| json!([n, 0, {"list": [[1, var, n]]}]);
        let old = json!(["m", {"list": [1, 2]}, {"list": [event(1, ":a"), event(2, ":a")]}]);
        let new = json!(["m", {"list": [1, 2]}, {"list": [event(3, ":x"), event(2, ":x"), event(1, ":x")]}]);
        let (old, new) = (events(&old).unwrap(), events(&new).unwrap());
        assert_eq!(same_ones(old, new), [(1, 1), (0, 2)]);
        assert!(events(&json!(["troop", {"list": [1, 2]}])).is_none());
    }

    #[test]
    fn a_menus_options_are_matched_by_name() {
        let option = |name: &str, var: &str| json!([name, {"list": [[1, var, 5]]}, "text"]);
        let mut old = entry(json!(["m", {"list": [option("go", ":a"), option("stay", ":b")]}]), &[]);
        let mut new = entry(json!(["m", {"list": [option("eat", ":z"), option("go", ":q"), option("stay", ":r")]}]), &[]);
        call_alike(&mut old, &mut new);
        assert_eq!(new.value, json!(["m", {"list": [option("eat", ":z"), option("go", ":a"), option("stay", ":b")]}]));
        // a line of talk is a list itself: its code is found though it changed
        let line = |code: Json| entry(json!({"list": [1, "start", {"list": code}, "Hi.", "end", {"list": []}]}), &[]);
        let (mut old, mut new) = (line(json!([[1, ":men", 5], [2, ":men"]])), line(json!([[1, ":l0", 5], [2, ":l0"], [3, ":l0"]])));
        call_alike(&mut old, &mut new);
        assert_eq!(new.value, line(json!([[1, ":men", 5], [2, ":men"], [3, ":men"]])).value);
    }
}
