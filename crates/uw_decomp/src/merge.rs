//! Two modules made from the same one, as one: what either changed in Native is taken, record by record, and inside
//! a record operation by operation. Where both changed the same line, the first one's stands and the report says so.
//!
//! All three are read from their compiled files ([`crate::open`]), so the same thing looks the same in each.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

use crate::records::Schema;

/// Marks a number that points at records by place: `<mark>rest;table,shift,name#n;…`.
const POINTS: char = '\u{1}';

/// What was done, for the modder.
#[derive(Debug, Default)]
pub struct Report {
    /// records only the second one changed
    pub taken: usize,
    /// records only the second one has
    pub added: usize,
    /// records both changed, put together
    pub joined: Vec<String>,
    /// places both changed another way: the first one's stands
    pub clashes: Vec<String>,
    /// slots and variables both had their own use for: the second one's got another number or name
    pub moved: Vec<String>,
    /// what the modder should know besides: `{1}` and `{2}` stand for the names of the two mods
    pub notes: Vec<String>,
}

pub(crate) type Records = BTreeMap<String, Vec<(String, Json)>>;

/// The tables of `first` with what `second` changed in `native` put in.
pub fn modules(schemas: &[Schema], native: &Atlas, first: &Atlas, second: &Atlas) -> Result<(Atlas, Report), String> {
    let mut report = Report::default();
    let [n, a, mut b] = [native, first, second].map(|atlas| named(atlas, schemas));
    overridden(&n, &a, &b)?;
    apart(&slot_words(first), &n, &a, &mut b, &mut report);
    let tables = first.tables.iter().filter_map(|(name, table)| Some((table.ref_tag.as_deref()?, name))).collect();
    own_names(&tables, &n, &a, &mut b, &mut report);
    let renamed = variables(&native.globals, &second.globals, &n, &a, &mut b, &mut report);
    let mut merged: Records = BTreeMap::new();
    let whole_b = &b;
    for (table, ours) in a {
        let empty = Vec::new();
        let (n, b) = (n.get(&table).unwrap_or(&empty), whole_b.get(&table).unwrap_or(&empty));
        let keyed = first.tables[&table].entries.iter().any(|entry| entry.name.is_some());
        let rows = if keyed { keyed_table(&table, n, ours, b, &mut report) } else { listed_table(&table, n, &ours, b, &mut report) };
        merged.insert(table, rows);
    }
    report.added += bring_needed(first, &mut merged, whole_b);
    // the places are known now that every table is whole
    let places: HashMap<String, HashMap<String, usize>> =
        merged.iter().map(|(table, rows)| (table.clone(), rows.iter().enumerate().map(|(at, (key, _))| (key.clone(), at)).collect())).collect();
    let mut out = first.clone();
    for (name, table) in &mut out.tables {
        let mut rows = merged.remove(name).ok_or_else(|| format!("{name}: the module has none"))?;
        for (key, value) in &mut rows {
            put_places(value, &places).map_err(|message| format!("{name} {key}: {message}"))?;
        }
        let found = rows.into_iter().map(|(key, value)| (key.split('#').next().unwrap_or_default().to_owned(), value)).collect();
        table.entries = crate::open::entries(table.id_prefix.as_deref(), name, found, &first.tables[name].entries);
    }
    let known: HashSet<&String> = first.globals.iter().collect();
    let theirs = second.globals.iter().map(|name| renamed.get(name).unwrap_or(name));
    out.globals.extend(theirs.filter(|name| !known.contains(name)).cloned());
    Ok((out.reindexed(), report))
}

/// Two mods that each `override` one procedure of the game's: only one of the two can run, and lines of both in one
/// would be neither.
fn overridden(n: &Records, a: &Records, b: &Records) -> Result<(), String> {
    type Scripts = HashMap<String, (String, HashSet<String>)>;
    let scripts = |records: &Records| -> Scripts {
        let of = |value: &Json| {
            let ops = items(value).and_then(|parts| parts.iter().find_map(list)).into_iter().flatten();
            // one without anything behind it (`try_end`) is in every script, and so is what fetches the first value
            let ops = ops.filter(|op| items(op).is_some_and(|op| op.len() > 1 && !(is_local(&op[1]).is_some() && op.len() == 3 && op[2].is_u64())));
            (said(value), ops.map(said).collect())
        };
        records.get("scripts").into_iter().flatten().map(|(key, value)| (key.to_lowercase(), of(value))).collect()
    };
    let [n, a, b] = [n, a, b].map(scripts);
    // `inherited` leaves the old lines there under another name; without it nothing is left of them
    let keeps = |records: &Scripts, name: &str| records.contains_key(&uw_core::native::read::woven::the_games(name));
    // (an operation or two may still be the same by chance)
    let gone = |records: &Scripts, name: &str| records.get(name).is_some_and(|(_, ops)| 4 * ops.intersection(&n[name].1).count() < n[name].1.len());
    let mut both: Vec<&String> = n
        .keys()
        .filter(|name| {
            let (a_gone, b_gone) = (gone(&a, name), gone(&b, name));
            // (of a few lines nothing is left soon: two that change those are told line by line)
            keeps(&a, name) && (keeps(&b, name) || b_gone) || keeps(&b, name) && a_gone || a_gone && b_gone && n[*name].1.len() >= 4
        })
        .filter(|name| a.get(*name).map(|(said, _)| said) != b.get(*name).map(|(said, _)| said))
        .collect();
    both.sort();
    match both.as_slice() {
        [] => Ok(()),
        names => {
            let names: Vec<String> = names.iter().map(|name| format!("`{}`", uw_core::pascal::camel(name, true))).collect();
            Err(format!("{{1}} and {{2}} both have an `override procedure` for {}; the game can run only one of the two: in one of them write `extend procedure … after;` instead, or take it out", names.join(", ")))
        }
    }
}

/// The operations on slots, by number: whose (`troop`), and which part of the operation is the slot.
fn slot_words(atlas: &Atlas) -> HashMap<u64, (String, usize)> {
    let word = |op: &uw_atlas::Op| {
        let (whose, at) = [("_set_slot", 2), ("_get_slot", 3), ("_slot_eq", 2), ("_slot_ge", 2)].iter().find_map(|(end, at)| Some((op.name.strip_suffix(end)?, *at)))?;
        Some((op.code, (whose.to_owned(), at)))
    };
    atlas.ops.iter().filter_map(word).collect()
}

type Slot = (String, u64);

/// Calls `each` with every slot a value's code names, and whether it does so by a number.
fn slots(words: &HashMap<u64, (String, usize)>, value: &mut Json, each: &mut dyn FnMut(&str, &mut Json)) {
    match value {
        Json::Array(items) => {
            // `neg` and `this_or_next` stand in the highest bits
            let word = items.first().and_then(Json::as_u64).and_then(|code| words.get(&(code & 0x3fff_ffff)));
            if let Some((whose, at)) = word.filter(|(_, at)| items.len() > *at && items.len() <= at + 2) {
                each(whose, &mut items[*at]);
            }
            items.iter_mut().for_each(|item| slots(words, item, each));
        }
        Json::Object(map) => map.values_mut().for_each(|item| slots(words, item, each)),
        _ => {}
    }
}

/// Two mods may each have taken slot 200 of a troop, for things of their own: the second one's gets a free number.
/// Not when a record both brought alike uses it (then it is one thing), nor when that mod works the number of a slot
/// out as it runs; that is said.
fn apart(words: &HashMap<u64, (String, usize)>, n: &Records, a: &Records, b: &mut Records, report: &mut Report) {
    let used = |records: &Records, only: &dyn Fn(&str, &str, &Json) -> bool| {
        let (mut found, mut worked_out): (HashSet<Slot>, HashSet<String>) = Default::default();
        for (table, rows) in records {
            for (key, value) in rows.iter().filter(|(key, value)| only(table, key, value)) {
                let _ = key;
                slots(words, &mut value.clone(), &mut |whose, slot| match slot.as_u64() {
                    Some(number) => drop(found.insert((whose.to_owned(), number))),
                    None => drop(worked_out.insert(whose.to_owned())),
                });
            }
        }
        (found, worked_out)
    };
    fn index(records: &Records) -> HashMap<(&str, &str), &Json> {
        records.iter().flat_map(|(table, rows)| rows.iter().map(move |(key, value)| ((table.as_str(), key.as_str()), value))).collect()
    }
    let (in_n, in_b) = (index(n), index(b));
    let own = |table: &str, key: &str, value: &Json| in_n.get(&(table, key)) != Some(&value);
    let known = used(n, &|_, _, _| true).0;
    let (ours, _) = used(a, &own);
    let (theirs, worked_out) = used(b, &own);
    let (alike, _) = used(a, &|table, key, value| own(table, key, value) && in_b.get(&(table, key)) == Some(&value));
    let mut both: Vec<&Slot> = ours.intersection(&theirs).filter(|slot| !known.contains(slot) && !alike.contains(slot)).collect();
    both.sort();
    let mut taken: HashSet<Slot> = known.iter().chain(&ours).chain(&theirs).cloned().collect();
    let mut new: HashMap<Slot, u64> = HashMap::new();
    for (whose, number) in both {
        if worked_out.contains(whose) {
            report.clashes.push(format!("{whose} slot {number}: both mods keep something of their own there"));
            continue;
        }
        let highest = taken.iter().filter(|(other, _)| other == whose).map(|(_, number)| *number).filter(|number| *number < 100_000).max().unwrap_or(0);
        taken.insert((whose.clone(), highest + 1));
        new.insert((whose.clone(), *number), highest + 1);
        report.moved.push(format!("{whose} slot {number} is {} now", highest + 1));
    }
    if new.is_empty() {
        return;
    }
    for (_, value) in b.values_mut().flatten() {
        slots(words, value, &mut |whose, slot| {
            let to = slot.as_u64().and_then(|number| new.get(&(whose.to_owned(), number)));
            if let Some(to) = to {
                *slot = Json::from(*to);
            }
        });
    }
}

/// Two mods may each have a script `pay`, or an item, of their own: the second one's gets another name, and what
/// that mod says of it goes along, so that its code never meets the first one's. Not when a record both have alike
/// speaks of it: then one of the two is an older copy, the first one's stands, and that is said (`keyed_table`).
fn own_names(tables: &HashMap<&str, &String>, n: &Records, a: &Records, b: &mut Records, report: &mut Report) {
    type Names = HashMap<(String, String), String>;
    let low = |rows: &[(String, Json)]| -> HashMap<String, String> { rows.iter().map(|(key, value)| (key.to_lowercase(), said(value))).collect() };
    let none = Vec::new();
    let of = |value: &Json| {
        let mut spoken = Vec::new();
        speaks_of(value, tables, &mut spoken);
        spoken.into_iter().collect::<HashSet<_>>()
    };
    // what the records both have alike speak of
    let mut together: HashSet<(String, String)> = HashSet::new();
    for (table, rows) in a {
        let theirs: HashMap<String, &Json> = b.get(table).unwrap_or(&none).iter().map(|(key, value)| (key.to_lowercase(), value)).collect();
        for (key, value) in rows.iter().filter(|(key, _)| !key.is_empty()) {
            if let Some(other) = theirs.get(&key.to_lowercase())
                && said(other) == said(value)
            {
                together.extend(of(value).intersection(&of(other)).filter(|(at, name)| at != table || *name != key.to_lowercase()).cloned());
            }
        }
    }
    let mut new: Names = HashMap::new();
    for (table, rows) in b.iter().filter(|(table, _)| tables.values().any(|known| known == table)) {
        let (native, ours) = (low(n.get(table).unwrap_or(&none)), low(a.get(table).unwrap_or(&none)));
        let mut taken: HashSet<String> = ours.keys().cloned().chain(rows.iter().map(|(key, _)| key.to_lowercase())).collect();
        for (key, value) in rows.iter().filter(|(key, _)| !key.is_empty() && !key.contains('#')) {
            let known = key.to_lowercase();
            if native.contains_key(&known) || ours.get(&known).is_none_or(|own| *own == said(value)) || together.contains(&(table.clone(), known.clone())) {
                continue;
            }
            let to = (2..).map(|n| format!("{key}_{n}")).find(|to| !taken.contains(&to.to_lowercase())).expect("there is always a next number");
            taken.insert(to.to_lowercase());
            report.moved.push(format!("{} {key} is {to} now", one_of(table)));
            new.insert((table.clone(), known), to);
        }
    }
    fn say(value: &mut Json, tables: &HashMap<&str, &String>, new: &Names) {
        match value {
            Json::String(text) => match text.strip_prefix(POINTS) {
                Some(said) => {
                    let part = |part: &str| {
                        let mut words = part.splitn(3, ',');
                        let (table, shift, name) = (words.next()?, words.next()?, words.next()?);
                        Some(format!("{table},{shift},{}", new.get(&(table.to_owned(), name.to_lowercase()))?))
                    };
                    let parts: Vec<String> = said.split(';').map(|one| part(one).unwrap_or_else(|| one.to_owned())).collect();
                    *text = format!("{POINTS}{}", parts.join(";"));
                }
                None => {
                    let to = text.split_once('_').and_then(|(tag, name)| Some(format!("{tag}_{}", new.get(&((*tables.get(tag)?).clone(), name.to_lowercase()))?)));
                    if let Some(to) = to {
                        *text = to;
                    }
                }
            },
            Json::Array(items) => items.iter_mut().for_each(|item| say(item, tables, new)),
            Json::Object(map) => map.values_mut().for_each(|item| say(item, tables, new)),
            _ => {}
        }
    }
    if new.is_empty() {
        return;
    }
    for (table, rows) in b.iter_mut() {
        for (key, value) in rows {
            if let Some(to) = new.get(&(table.clone(), key.to_lowercase())) {
                // the record says its own name first
                if let Some(Json::String(own)) = items_mut(value).and_then(|items| items.first_mut())
                    && own.eq_ignore_ascii_case(key)
                {
                    *own = to.clone();
                }
                *key = to.clone();
            }
            say(value, tables, &new);
        }
    }
}

/// Two mods may each have a variable called `rank`, for things of their own: the second one's gets another name.
/// One that a record both brought uses is one variable; that is said. The second one's names and their new ones.
fn variables(native: &[String], theirs: &[String], n: &Records, a: &Records, b: &mut Records, report: &mut Report) -> HashMap<String, String> {
    fn each(value: &mut Json, act: &mut dyn FnMut(&mut String)) {
        match value {
            Json::String(text) if text.starts_with('$') => act(text),
            Json::Array(items) => items.iter_mut().for_each(|item| each(item, act)),
            Json::Object(map) => map.values_mut().for_each(|item| each(item, act)),
            _ => {}
        }
    }
    let used = |records: &Records, only: &dyn Fn(&str, &str) -> bool| {
        let mut found: std::collections::BTreeSet<String> = Default::default();
        for (table, rows) in records {
            for (_, value) in rows.iter().filter(|(key, _)| only(table, key)) {
                each(&mut value.clone(), &mut |name| {
                    found.insert(name[1..].to_owned());
                });
            }
        }
        found
    };
    let keys = |records: &Records| -> HashSet<(String, String)> { records.iter().flat_map(|(table, rows)| rows.iter().map(move |(key, _)| (table.clone(), key.to_lowercase()))).collect() };
    let (in_n, in_b) = (keys(n), keys(b));
    let known: HashSet<&String> = native.iter().collect();
    let (ours, second) = (used(a, &|_, _| true), used(b, &|_, _| true));
    // lines of talk and map events have no name to know them by
    let brought = used(a, &|table, key| !key.is_empty() && !in_n.contains(&(table.to_owned(), key.to_lowercase())) && in_b.contains(&(table.to_owned(), key.to_lowercase())));
    let mut taken: HashSet<String> = ours.iter().chain(&second).chain(native).chain(theirs).cloned().collect();
    let mut new = HashMap::new();
    for name in ours.intersection(&second).filter(|name| !known.contains(name)) {
        if brought.contains(name) {
            report.notes.push(format!("variable {name}: {{1}} and {{2}} both have it, and something both brought uses it; they share it"));
            continue;
        }
        let to = (2..).map(|n| format!("{name}_{n}")).find(|to| !taken.contains(to)).expect("there is always a next number");
        taken.insert(to.clone());
        report.moved.push(format!("variable {name} is {to} now"));
        new.insert(name.clone(), to);
    }
    if !new.is_empty() {
        for (_, value) in b.values_mut().flatten() {
            each(value, &mut |name| {
                if let Some(to) = new.get(&name[1..]) {
                    *name = format!("${to}");
                }
            });
        }
    }
    new
}

/// `menus` holds each `menu`.
fn one_of(table: &str) -> &str {
    if table == "parties" { "party" } else { table.trim_end_matches('s') }
}

/// `an item`, `a party template`.
pub fn a_kind(table: &str) -> String {
    let one = one_of(table).replace('_', " ");
    format!("{} {one}", if one.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
}

/// The options of a menu that both mods added under one name.
fn twin_options(n: &Json, a: &Json, b: &Json) -> Vec<String> {
    let names = |menu: &Json| -> HashSet<String> {
        let options = items(menu).and_then(|parts| parts.get(5)).and_then(|options| items(options).or_else(|| list(options)));
        options.into_iter().flatten().filter_map(|option| Some(items(option).or_else(|| list(option))?.first()?.as_str()?.to_owned())).collect()
    };
    let (n, a, b) = (names(n), names(a), names(b));
    let mut both: Vec<String> = a.intersection(&b).filter(|name| !n.contains(*name)).cloned().collect();
    both.sort();
    both
}

/// What a taken record speaks of and the first mod threw away (a scythe, in a world without them) comes too, and
/// what that one speaks of. The number of records brought.
fn bring_needed(first: &Atlas, merged: &mut Records, second: &Records) -> usize {
    let tables: HashMap<&str, &String> = first.tables.iter().filter_map(|(name, table)| Some((table.ref_tag.as_deref()?, name))).collect();
    let low = |rows: &Records| -> HashMap<String, HashMap<String, usize>> {
        rows.iter().map(|(table, rows)| (table.clone(), rows.iter().enumerate().map(|(at, (key, _))| (key.to_lowercase(), at)).collect())).collect()
    };
    let (mut known, there) = (low(merged), low(second));
    let mut look: Vec<Json> = merged.values().flatten().map(|(_, value)| value.clone()).collect();
    let mut brought = 0;
    while !look.is_empty() {
        let mut spoken = Vec::new();
        look.iter().for_each(|value| speaks_of(value, &tables, &mut spoken));
        look.clear();
        for (table, name) in spoken {
            if known.get(&table).is_none_or(|known| known.contains_key(&name)) {
                continue;
            }
            let Some(at) = there.get(&table).and_then(|rows| rows.get(&name)) else { continue };
            let row = second[&table][*at].clone();
            look.push(row.1.clone());
            let rows = merged.get_mut(&table).expect("it is one of the tables");
            known.get_mut(&table).expect("it is one of the tables").insert(name, rows.len());
            rows.push(row);
            brought += 1;
        }
    }
    brought
}

/// The records a value names, in code or by number: table and name.
fn speaks_of(value: &Json, tables: &HashMap<&str, &String>, out: &mut Vec<(String, String)>) {
    match value {
        Json::String(text) => match text.strip_prefix(POINTS) {
            Some(said) => out.extend(said.split(';').skip(1).filter_map(|part| {
                let mut words = part.splitn(3, ',');
                Some((words.next()?.to_owned(), words.nth(1)?.to_lowercase()))
            })),
            None => {
                let tagged = text.split_once('_').and_then(|(tag, name)| Some((tables.get(tag)?.to_string(), name.to_lowercase())));
                out.extend(tagged.filter(|(_, name)| name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')));
            }
        },
        Json::Array(items) => items.iter().for_each(|item| speaks_of(item, tables, out)),
        Json::Object(map) => map.values().for_each(|item| speaks_of(item, tables, out)),
        _ => {}
    }
}

// ---- records by name ---------------------------------------------------------------------------------------

/// `name#2`: the second one called that.
fn keys(entries: &[Entry]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    entries
        .iter()
        .map(|entry| {
            let name = entry.name.as_deref().or(entry.id.as_deref()).unwrap_or("").to_owned();
            let nth = seen.entry(name.to_lowercase()).or_default();
            *nth += 1;
            if *nth == 1 { name } else { format!("{name}#{nth}") }
        })
        .collect()
}

/// Every record, the ones its numbers point at said by name.
pub(crate) fn named(atlas: &Atlas, schemas: &[Schema]) -> Records {
    let keys: BTreeMap<&String, Vec<String>> = atlas.tables.iter().map(|(name, table)| (name, keys(&table.entries))).collect();
    let name = |table: &str, at: u64| keys.get(&table.to_owned())?.get(usize::try_from(at).ok()?).map(String::as_str);
    let constant = |name: &str| atlas.constant(name).and_then(|constant| constant.value.as_u64()).unwrap_or(0);
    let (anyone, template) = (constant("anyone"), constant("party_tpl"));
    atlas
        .tables
        .iter()
        .map(|(table, rows)| {
            let schema = schemas.iter().find(|schema| schema.table == *table);
            let rows = rows.entries.iter().zip(&keys[table]).map(|(entry, key)| {
                let mut value = entry.value.clone();
                if table == "dialogs" {
                    if let Some(partner) = items_mut(&mut value).and_then(|items| items.first_mut())
                        && let Some(number) = partner.as_u64()
                    {
                        let mut points = Vec::new();
                        if number & anyone != anyone {
                            points.push((if number & template != 0 { "party_templates" } else { "troops" }, 0, 12));
                        }
                        if number >> 20 != 0 {
                            points.push(("troops", 20, 44));
                        }
                        point(partner, &points, &name);
                    }
                } else if let Some(schema) = schema {
                    let fields = items_mut(&mut value).into_iter().flatten();
                    for (field, value) in schema.fields.iter().zip(fields) {
                        let parts: Vec<(&str, u32, u32)> =
                            field.parts.iter().filter_map(|part| Some((part.ty.as_deref()?.strip_prefix("ref:")?, part.shift, part.width))).collect();
                        if parts.is_empty() { by_type(value, field.project_ty.as_deref().unwrap_or(&field.ty), &name) } else { point(value, &parts, &name) }
                    }
                }
                (key.clone(), value)
            });
            (table.clone(), rows.collect())
        })
        .collect()
}

fn by_type<'n>(value: &mut Json, ty: &str, name: &dyn Fn(&str, u64) -> Option<&'n str>) {
    if let Some(table) = ty.strip_prefix("ref:") {
        // what stands above is the item's quality
        point(value, &[(table, 0, if table == "items" { 24 } else { 63 })], name);
    } else if let Some(each) = ty.strip_prefix("list:") {
        items_mut(value).into_iter().flatten().for_each(|value| by_type(value, each, name));
    } else if let Some(each) = ty.strip_prefix("tuple:") {
        // a list in a tuple is its last part
        let (plain, list) = each.split_once(",list:").map_or((each, None), |(plain, list)| (plain, Some(format!("list:{list}"))));
        let types = plain.split(',').map(str::to_owned).chain(list);
        items_mut(value).into_iter().flatten().zip(types).for_each(|(value, ty)| by_type(value, &ty, name));
    }
}

fn point<'n>(value: &mut Json, points: &[(&str, u32, u32)], name: &dyn Fn(&str, u64) -> Option<&'n str>) {
    let Some(number) = value.as_u64() else { return };
    let (mut rest, mut said) = (number, String::new());
    for (table, shift, width) in points {
        let mask = if *width >= 64 { u64::MAX } else { (1 << width) - 1 };
        let at = (number >> shift) & mask;
        let Some(name) = name(table, at) else { continue };
        rest &= !(mask << shift);
        said.push_str(&format!(";{table},{shift},{name}"));
    }
    if !said.is_empty() {
        *value = Json::from(format!("{POINTS}{rest}{said}"));
    }
}

fn put_places(value: &mut Json, places: &HashMap<String, HashMap<String, usize>>) -> Result<(), String> {
    match value {
        Json::String(text) => {
            let Some(said) = text.strip_prefix(POINTS) else { return Ok(()) };
            let mut parts = said.split(';');
            let mut number: u64 = parts.next().and_then(|rest| rest.parse().ok()).ok_or("a number is lost")?;
            for part in parts {
                let mut words = part.splitn(3, ',');
                let (table, shift, name) = (words.next().unwrap_or(""), words.next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0), words.next().unwrap_or(""));
                let at = places.get(table).and_then(|table| table.get(name)).ok_or_else(|| format!("nothing in {table} is called `{name}`"))?;
                number |= (*at as u64) << shift;
            }
            *value = Json::from(number);
            Ok(())
        }
        Json::Array(items) => items.iter_mut().try_for_each(|item| put_places(item, places)),
        Json::Object(map) => map.values_mut().try_for_each(|item| put_places(item, places)),
        _ => Ok(()),
    }
}

// ---- tables ------------------------------------------------------------------------------------------------

fn keyed_table(table: &str, n: &[(String, Json)], mut ours: Vec<(String, Json)>, b: &[(String, Json)], report: &mut Report) -> Vec<(String, Json)> {
    let low = |rows: &[(String, Json)]| -> HashMap<String, usize> { rows.iter().enumerate().map(|(at, (key, _))| (key.to_lowercase(), at)).collect() };
    let was = low(n);
    let mut last: Option<String> = None;
    let mut at = low(&ours);
    for (key, theirs) in b {
        let low_key = key.to_lowercase();
        let native = was.get(&low_key).map(|at| &n[*at].1);
        match (at.get(&low_key).copied(), native) {
            (Some(at), Some(native)) => {
                let (own, base, new) = (said(&ours[at].1), said(native), said(theirs));
                if new == base || new == own {
                } else if own == base {
                    ours[at].1 = theirs.clone();
                    report.taken += 1;
                } else {
                    let clashes = report.clashes.len();
                    let label = format!("{} {key}", one_of(table));
                    if table == "menus" {
                        let twins = twin_options(native, &ours[at].1, theirs);
                        report.notes.extend(twins.iter().map(|name| format!("{label}: {{1}} and {{2}} both add an option called {name}; look whether both should be in the menu")));
                    }
                    ours[at].1 = value(native, &ours[at].1, theirs, &label, report);
                    if report.clashes.len() == clashes {
                        report.joined.push(label);
                    }
                }
            }
            (Some(at), None) if said(&ours[at].1) != said(theirs) => {
                report.clashes.push(format!("{} {key}: both mods have their own, and what the second one does with it now meets the first one's", one_of(table)));
            }
            (Some(_), None) => {}
            (None, Some(native)) => {
                if said(native) != said(theirs) {
                    report.notes.push(format!("{} {key}: {{1}} took it out and {{2}} changes it; it stays out", one_of(table)));
                }
            }
            (None, None) => {
                let place = last.as_ref().and_then(|last| at.get(last)).map_or(ours.len(), |at| at + 1);
                ours.insert(place, (key.clone(), theirs.clone()));
                at.values_mut().filter(|at| **at >= place).for_each(|at| *at += 1);
                at.insert(low_key.clone(), place);
                report.added += 1;
            }
        }
        if at.contains_key(&low_key) {
            last = Some(low_key);
        }
    }
    // the other way round it stays, with what the first one did to it
    let theirs = low(b);
    for (key, native) in n.iter().filter(|(key, _)| !theirs.contains_key(&key.to_lowercase())) {
        if let Some(at) = at.get(&key.to_lowercase())
            && said(&ours[*at].1) != said(native)
        {
            report.notes.push(format!("{} {key}: {{2}} took it out and {{1}} changes it; it stays in, as {{1}} has it", one_of(table)));
        }
    }
    ours
}

/// Talk lines and map events have no name: their order is what they are.
fn listed_table(table: &str, n: &[(String, Json)], a: &[(String, Json)], b: &[(String, Json)], report: &mut Report) -> Vec<(String, Json)> {
    let texts = |rows: &[(String, Json)]| rows.iter().map(|(_, value)| said(value)).collect::<Vec<_>>();
    let mut out = Vec::new();
    for (n_at, a_at, b_at) in hunks(&texts(n), &texts(a), &texts(b)) {
        let (n, a, b) = (&n[n_at.0..n_at.1], &a[a_at.0..a_at.1], &b[b_at.0..b_at.1]);
        let (same_a, same_b, alike) = (texts(n) == texts(a), texts(n) == texts(b), texts(a) == texts(b));
        if same_b || alike {
            out.extend_from_slice(a);
        } else if same_a {
            let (more, less) = (b.len().saturating_sub(n.len()), n.len());
            report.added += more;
            report.taken += less;
            out.extend_from_slice(b);
        } else if n.is_empty() {
            report.added += b.len();
            out.extend_from_slice(a);
            out.extend_from_slice(b);
        } else if n.len() == a.len() && n.len() == b.len() {
            for ((n, a), b) in n.iter().zip(a).zip(b) {
                let clashes = report.clashes.len();
                let label = format!("{} {}", one_of(table), a.0);
                out.push((a.0.clone(), value(&n.1, &a.1, &b.1, &label, report)));
                if report.clashes.len() == clashes {
                    report.joined.push(label);
                }
            }
        } else {
            report.clashes.push(format!("{} {}: both mods change these {} lines", one_of(table), a.first().or(n.first()).map_or("", |row| &row.0), n.len()));
            out.extend_from_slice(a);
        }
    }
    out
}

// ---- values ------------------------------------------------------------------------------------------------

pub(crate) fn items(value: &Json) -> Option<&Vec<Json>> {
    value.as_array().or_else(|| value.get("list")?.as_array())
}

pub(crate) fn items_mut(value: &mut Json) -> Option<&mut Vec<Json>> {
    match value {
        Json::Array(items) => Some(items),
        Json::Object(map) => map.get_mut("list")?.as_array_mut(),
        _ => None,
    }
}

fn list(value: &Json) -> Option<&Vec<Json>> {
    value.get("list")?.as_array()
}

pub(crate) fn is_local(value: &Json) -> Option<&str> {
    value.as_str().filter(|text| text.starts_with(':'))
}

/// A value as text to compare by: how a list's locals are called says nothing.
pub(crate) fn said(value: &Json) -> String {
    fn walk(value: &Json, locals: &mut HashMap<String, usize>, out: &mut String) {
        if let Some(items) = list(value) {
            let mut own = HashMap::new();
            out.push('{');
            items.iter().for_each(|item| walk(item, &mut own, out));
            out.push('}');
        } else if let Some(items) = value.as_array() {
            out.push('[');
            items.iter().for_each(|item| walk(item, locals, out));
            out.push(']');
        } else if let Some(name) = is_local(value) {
            let next = locals.len();
            out.push_str(&format!(":{},", locals.entry(name.to_owned()).or_insert(next)));
        } else {
            match value.as_f64() {
                Some(number) if number.abs() < 1e15 => out.push_str(&format!("{number},")),
                _ => out.push_str(&format!("{value},")),
            }
        }
    }
    let mut out = String::new();
    walk(value, &mut HashMap::new(), &mut out);
    out
}

fn value(n: &Json, a: &Json, b: &Json, label: &str, report: &mut Report) -> Json {
    let (said_n, said_a, said_b) = (said(n), said(a), said(b));
    if said_b == said_n || said_b == said_a {
        return a.clone();
    }
    if said_a == said_n {
        return b.clone();
    }
    if let (Some(n), Some(a), Some(b)) = (list(n), list(a), list(b)) {
        return serde_json::json!({ "list": join(n, a, b, label, report) });
    }
    if let (Some(n), Some(a), Some(b)) = (items(n), items(a), items(b))
        && n.len() == a.len()
        && n.len() == b.len()
    {
        return Json::Array(n.iter().zip(a).zip(b).map(|((n, a), b)| value(n, a, b, label, report)).collect());
    }
    let short = |value: &Json| value.to_string().replace(POINTS, "").chars().take(60).collect::<String>();
    report.clashes.push(format!("{label}: {} here, {} there", short(a), short(b)));
    a.clone()
}

/// Two lists that grew out of one.
fn join(n: &[Json], a: &[Json], b: &[Json], label: &str, report: &mut Report) -> Vec<Json> {
    let holds_lists = |items: &[Json]| items.iter().any(|item| list(item).is_some() || item.as_array().is_some_and(|parts| parts.iter().any(|part| list(part).is_some())));
    if holds_lists(n) || holds_lists(a) || holds_lists(b) {
        let texts = |items: &[Json]| items.iter().map(said).collect::<Vec<_>>();
        return put_together(n, a, b, &[texts(n), texts(a), texts(b)], label, report, true);
    }
    // code: the same variable has to be called the same in all three
    let mut taken = locals(n);
    let a = rename(n, a, &mut taken);
    let b = rename(n, b, &mut taken);
    let texts = |items: &[Json]| items.iter().map(Json::to_string).collect::<Vec<_>>();
    let clashes = report.clashes.len();
    let out = put_together(n, &a, &b, &[texts(n), texts(&a), texts(&b)], label, report, false);
    if is_whole(&out) || !is_whole(&a) {
        return out;
    }
    report.clashes.truncate(clashes);
    report.clashes.push(format!("{label}: the changes do not fit together"));
    a
}

fn put_together(n: &[Json], a: &[Json], b: &[Json], texts: &[Vec<String>; 3], label: &str, report: &mut Report, deep: bool) -> Vec<Json> {
    let mut out = Vec::new();
    for ((n0, n1), (a0, a1), (b0, b1)) in hunks(&texts[0], &texts[1], &texts[2]) {
        let (text_n, text_a, text_b) = (&texts[0][n0..n1], &texts[1][a0..a1], &texts[2][b0..b1]);
        let (own_n, own_a, own_b) = (&n[n0..n1], &a[a0..a1], &b[b0..b1]);
        if text_b == text_n || text_a == text_b {
            out.extend_from_slice(own_a);
        } else if text_a == text_n {
            out.extend_from_slice(own_b);
        } else if own_n.is_empty() {
            out.extend_from_slice(own_a);
            out.extend_from_slice(own_b);
        } else if deep && own_n.len() == own_a.len() && own_n.len() == own_b.len() {
            out.extend(own_n.iter().zip(own_a).zip(own_b).map(|((n, a), b)| value(n, a, b, label, report)));
        } else {
            report.clashes.push(format!("{label}: both mods change the same {}", if deep { "part" } else { "lines" }));
            out.extend_from_slice(own_a);
        }
    }
    out
}

/// Does every `try_…` have its `try_end` (`header_operations.py`)?
fn is_whole(code: &[Json]) -> bool {
    let mut open = 0i32;
    for op in code {
        match op.as_u64().or_else(|| op.get(0)?.as_u64()) {
            Some(4 | 6 | 7 | 11 | 12 | 16 | 17) => open += 1,
            Some(3) => open -= 1,
            Some(5) if open < 1 => return false,
            _ => {}
        }
        if open < 0 {
            return false;
        }
    }
    open == 0
}

pub(crate) fn locals(code: &[Json]) -> HashSet<String> {
    code.iter().filter_map(Json::as_array).flatten().filter_map(is_local).map(str::to_owned).collect()
}

/// `code` with its locals called as `base` calls them; the ones it adds get names nobody has.
pub(crate) fn rename(base: &[Json], code: &[Json], taken: &mut HashSet<String>) -> Vec<Json> {
    let blank = |op: &Json| match op.as_array() {
        Some(parts) => parts.iter().map(|part| if is_local(part).is_some() { ":,".to_owned() } else { format!("{part},") }).collect(),
        None => op.to_string(),
    };
    let texts = |code: &[Json]| code.iter().map(blank).collect::<Vec<String>>();
    let mut votes: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (at, own) in pairs(&texts(base), &texts(code)).into_iter().enumerate() {
        let Some(own) = own else { continue };
        for (theirs, ours) in base[at].as_array().into_iter().flatten().zip(code[own].as_array().into_iter().flatten()) {
            if let (Some(theirs), Some(ours)) = (is_local(theirs), is_local(ours)) {
                *votes.entry((ours, theirs)).or_default() += 1;
            }
        }
    }
    let mut votes: Vec<_> = votes.into_iter().collect();
    votes.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let (mut names, mut used): (HashMap<String, String>, HashSet<&str>) = Default::default();
    for ((ours, theirs), _) in votes {
        if !names.contains_key(ours) && used.insert(theirs) {
            names.insert(ours.to_owned(), theirs.to_owned());
        }
    }
    let mut next = 0;
    code.iter()
        .map(|op| {
            let Some(parts) = op.as_array() else { return op.clone() };
            let mut part = |part: &Json| {
                let Some(name) = is_local(part) else { return part.clone() };
                let known = names.entry(name.to_owned()).or_insert_with(|| loop {
                    let free = format!(":l{next}");
                    next += 1;
                    if taken.insert(free.clone()) {
                        break free;
                    }
                });
                Json::from(known.clone())
            };
            Json::Array(parts.iter().map(&mut part).collect())
        })
        .collect()
}

// ---- lines -------------------------------------------------------------------------------------------------

type Span = (usize, usize);

/// Where `a` and `b` stand to `n`, piece by piece: pieces all three have, and what is between them.
fn hunks(n: &[String], a: &[String], b: &[String]) -> Vec<(Span, Span, Span)> {
    let (in_a, in_b) = (pairs(n, a), pairs(n, b));
    let mut out = Vec::new();
    let (mut n0, mut a0, mut b0) = (0, 0, 0);
    for at in 0..=n.len() {
        let (a1, b1) = if at == n.len() {
            (a.len(), b.len())
        } else if let (Some(a1), Some(b1)) = (in_a[at], in_b[at]) {
            (a1, b1)
        } else {
            continue;
        };
        if (n0, a0, b0) != (at, a1, b1) {
            out.push(((n0, at), (a0, a1), (b0, b1)));
        }
        if at < n.len() {
            out.push(((at, at + 1), (a1, a1 + 1), (b1, b1 + 1)));
            (n0, a0, b0) = (at + 1, a1 + 1, b1 + 1);
        }
    }
    out
}

/// For each line of `n`, the line of `a` that is it, in order: the longest such run.
pub(crate) fn pairs(n: &[String], a: &[String]) -> Vec<Option<usize>> {
    let start = n.iter().zip(a).take_while(|(n, a)| n == a).count();
    let end = n[start..].iter().rev().zip(a[start..].iter().rev()).take_while(|(n, a)| n == a).count();
    let mut out: Vec<Option<usize>> = (0..n.len()).map(|at| (at < start).then_some(at)).collect();
    (0..end).for_each(|back| out[n.len() - 1 - back] = Some(a.len() - 1 - back));
    // numbers compare quicker than texts
    let mut ids: HashMap<&String, u32> = HashMap::new();
    let mut number = |line| {
        let next = ids.len() as u32;
        *ids.entry(line).or_insert(next)
    };
    let x: Vec<u32> = n[start..n.len() - end].iter().map(&mut number).collect();
    let y: Vec<u32> = a[start..a.len() - end].iter().map(&mut number).collect();
    let width = y.len() + 1;
    let mut best = vec![0u32; (x.len() + 1) * width];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            best[i * width + j] = if x[i] == y[j] { best[(i + 1) * width + j + 1] + 1 } else { best[(i + 1) * width + j].max(best[i * width + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i] == y[j] {
            out[start + i] = Some(start + j);
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * width + j] >= best[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn code(value: Json) -> Vec<Json> {
        value.as_array().unwrap().clone()
    }

    #[test]
    fn both_mods_lines_stand_in_one_script_and_their_new_variables_stay_apart() {
        let n = code(json!([[1, ":l0", 5], [2, ":l1", ":l0"], [3000, ":l1"]]));
        // one puts a line with its own variable first, the other one last
        let a = code(json!([[9, ":l0"], [1, ":l1", 5], [2, ":l2", ":l1"], [3000, ":l2"]]));
        let b = code(json!([[1, ":l0", 5], [2, ":l1", ":l0"], [3000, ":l1"], [8, ":l2", ":l0"]]));
        let mut report = Report::default();
        let out = join(&n, &a, &b, "script x", &mut report);
        assert_eq!(json!(out), json!([[9, ":l2"], [1, ":l0", 5], [2, ":l1", ":l0"], [3000, ":l1"], [8, ":l3", ":l0"]]));
        assert!(report.clashes.is_empty());
    }

    #[test]
    fn a_line_both_change_stays_the_first_ones_and_is_said() {
        let (n, a, b) = (code(json!([[1, 5], [2, 7]])), code(json!([[1, 6], [2, 7]])), code(json!([[1, 9], [2, 7], [3000, 1]])));
        let mut report = Report::default();
        assert_eq!(join(&n, &a, &b, "script x", &mut report), code(json!([[1, 6], [2, 7], [3000, 1]])));
        assert_eq!(report.clashes, ["script x: both mods change the same lines"]);
    }

    #[test]
    fn a_block_is_never_left_open() {
        let n = code(json!([4, [1, 5], 3]));
        let a = code(json!([[1, 5]]));
        let b = code(json!([4, [1, 5], [2, 2], 3]));
        let out = join(&n, &a, &b, "script x", &mut Report::default());
        assert!(is_whole(&out), "{out:?}");
    }

    #[test]
    fn two_that_each_took_a_scripts_place_are_told() {
        let of = |list: &[(&str, i64)]| -> Records { BTreeMap::from([("scripts".to_owned(), list.iter().map(|(key, n)| ((*key).to_owned(), json!([key, { "list": [[1, "$a", n]] }]))).collect())]) };
        let n = of(&[("pay", 0)]);
        let (a, b) = (of(&[("pay", 1), ("the_games_pay", 0)]), of(&[("pay", 2), ("the_games_pay", 0)]));
        assert!(overridden(&n, &a, &b).unwrap_err().starts_with("{1} and {2} both have an `override procedure` for `Pay`;"));
        assert!(overridden(&n, &a, &of(&[("pay", 2)])).is_err(), "nothing of the old one is left there");
        assert_eq!(overridden(&n, &a, &n), Ok(()));
        assert_eq!(overridden(&n, &a, &a), Ok(()));
    }

    #[test]
    fn a_slot_both_took_for_themselves_is_two_slots() {
        let words = HashMap::from([(500, ("troop".to_owned(), 2)), (520, ("troop".to_owned(), 3))]);
        let of = |rows: &[(&str, Json)]| -> Records { BTreeMap::from([("scripts".to_owned(), rows.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect())]) };
        let native = ("n", json!([[500, ":l0", 7, 1]]));
        let alike = ("osp", json!([[500, ":l0", 9, 1]]));
        let n = of(&[native.clone()]);
        let a = of(&[native.clone(), alike.clone(), ("x", json!([[500, ":l0", 8, 1]]))]);
        let mut b = of(&[native.clone(), alike.clone(), ("y", json!([[500, ":l0", 8, 2], [2147484168u64, ":l1", ":l0", 8], [500, ":l0", 7, 8], [500, ":l0", 9, 8]]))]);
        let mut report = Report::default();
        apart(&words, &n, &a, &mut b, &mut report);
        assert_eq!(b["scripts"][2].1, json!([[500, ":l0", 10, 2], [2147484168u64, ":l1", ":l0", 10], [500, ":l0", 7, 8], [500, ":l0", 9, 8]]));
        assert_eq!(report.moved, ["troop slot 8 is 10 now"]);
        // a number that is worked out as the mod runs may be any
        let mut b = of(&[native, ("y", json!([[500, ":l0", 8, 2], [500, ":l0", ":l1", 2]]))]);
        let mut report = Report::default();
        apart(&words, &n, &a, &mut b, &mut report);
        assert_eq!((report.moved.len(), report.clashes.len()), (0, 1));
    }

    fn rows(rows: &[(&str, Json)]) -> Vec<(String, Json)> {
        rows.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect()
    }

    #[test]
    fn a_record_both_made_up_is_two_records() {
        let of = |list: &[(&str, Json)]| -> Records { BTreeMap::from([("scripts".to_owned(), rows(list))]) };
        let calls = |name: &str, n: i64| json!([name, { "list": [[1, "script_pay", n]] }]);
        let pay = |n: i64| json!(["pay", { "list": [[2, n]] }]);
        let scripts = "scripts".to_owned();
        let tables = HashMap::from([("script", &scripts)]);
        let n = of(&[("old", json!(["old", 0]))]);
        let a = of(&[("old", json!(["old", 0])), ("pay", pay(1)), ("one", calls("one", 1))]);
        let mut b = of(&[("old", json!(["old", 0])), ("pay", pay(2)), ("two", calls("two", 2))]);
        let mut report = Report::default();
        own_names(&tables, &n, &a, &mut b, &mut report);
        assert_eq!(b["scripts"][1], ("pay_2".to_owned(), json!(["pay_2", { "list": [[2, 2]] }])));
        assert_eq!(b["scripts"][2].1, json!(["two", { "list": [[1, "script_pay_2", 2]] }]));
        assert_eq!(report.moved, ["script pay is pay_2 now"]);
        // a script of the game where each put its own call: two scripts still
        let town = |n: i64| of(&[("old", json!(["old", { "list": [[1, "script_pay", n]] }])), ("pay", pay(n))]);
        let (a, mut b) = (town(1), town(2));
        own_names(&tables, &n, &a, &mut b, &mut Report::default());
        assert_eq!(b["scripts"][0].1, json!(["old", { "list": [[1, "script_pay_2", 2]] }]));
        // something both have calls it: it is one script in two versions, and which stands is said
        let shared = |n: i64| of(&[("old", json!(["old", 0])), ("pay", pay(n)), ("both", calls("both", 7))]);
        let (a, mut b) = (shared(1), shared(2));
        let before = b.clone();
        let mut report = Report::default();
        own_names(&tables, &n, &a, &mut b, &mut report);
        assert_eq!((b, report.moved.len()), (before, 0));
    }

    #[test]
    fn a_variable_both_made_up_is_two_variables() {
        let of = |list: &[(&str, Json)]| -> Records { BTreeMap::from([("scripts".to_owned(), rows(list))]) };
        let old = ("old", json!([[1, "$game", 0]]));
        let osp = ("osp", json!([[1, "$shared", 0]]));
        let a = of(&[old.clone(), osp.clone(), ("x", json!([[1, "$rank", 1], [1, "$game", 1]]))]);
        let mut b = of(&[old.clone(), osp, ("y", json!([[1, "$rank", 9], [1, "$rank_2", 9], [1, "$shared", 9], [1, "$game", 9], [3, "@$rank"]]))]);
        let mut report = Report::default();
        let new = variables(&["game".to_owned()], &["rank".to_owned(), "rank_2".to_owned()], &of(&[old]), &a, &mut b, &mut report);
        assert_eq!(b["scripts"][2].1, json!([[1, "$rank_3", 9], [1, "$rank_2", 9], [1, "$shared", 9], [1, "$game", 9], [3, "@$rank"]]));
        assert_eq!(new, HashMap::from([("rank".to_owned(), "rank_3".to_owned())]));
        assert_eq!(report.moved, ["variable rank is rank_3 now"]);
        assert_eq!(report.notes, ["variable shared: {1} and {2} both have it, and something both brought uses it; they share it"]);
    }

    #[test]
    fn what_one_took_out_and_the_other_changed_is_said() {
        let n = rows(&[("mine", json!(1)), ("theirs", json!(1)), ("same", json!(1))]);
        let (a, b) = (rows(&[("theirs", json!(5)), ("same", json!(1)), ("new", json!(1))]), rows(&[("mine", json!(5)), ("new", json!(2))]));
        let mut report = Report::default();
        assert_eq!(keyed_table("parties", &n, a.clone(), &b, &mut report), a);
        assert_eq!(report.notes, ["party mine: {1} took it out and {2} changes it; it stays out", "party theirs: {2} took it out and {1} changes it; it stays in, as {1} has it"]);
        assert_eq!(report.clashes, ["party new: both mods have their own, and what the second one does with it now meets the first one's"]);
    }

    #[test]
    fn an_option_both_add_to_a_menu_is_said() {
        let menu = |options: &[&str]| json!(["town", 0, "Town.", "none", { "list": [] }, options.iter().map(|name| json!([name, { "list": [] }, "Go.", { "list": [] }])).collect::<Vec<_>>()]);
        let (n, a, b) = (rows(&[("town", menu(&["leave"]))]), rows(&[("town", menu(&["bank", "leave"]))]), rows(&[("town", menu(&["leave", "bank"]))]));
        let mut report = Report::default();
        keyed_table("menus", &n, a, &b, &mut report);
        assert_eq!(report.notes, ["menu town: {1} and {2} both add an option called bank; look whether both should be in the menu"]);
    }

    /// Native with a mod put in is that mod. `UW_OPEN` names the mod's folder; without it, or the game, nothing is tried.
    #[test]
    fn native_with_a_mod_is_the_mod() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (Ok(folder), Ok(kit)) = (std::env::var("UW_OPEN"), Atlas::from_path(format!("{root}/target/uw-staging/atlas.json"))) else { return };
        let schemas: Vec<Schema> = std::fs::read_dir(format!("{root}/kit-meta/records"))
            .unwrap()
            .map(|file| toml::from_str(&std::fs::read_to_string(file.unwrap().path()).unwrap()).unwrap())
            .collect();
        let folder = std::path::PathBuf::from(folder);
        let native = crate::open::module(&kit, &folder.with_file_name("Native")).unwrap();
        let other = crate::open::module(&kit, &folder).unwrap();
        let (merged, report) = modules(&schemas, &native, &native, &other).unwrap();
        assert!(report.clashes.is_empty() && report.joined.is_empty(), "{report:?}");
        let (merged, other) = (named(&merged, &schemas), named(&other, &schemas));
        for (table, rows) in &other {
            let have: HashMap<&String, String> = merged[table].iter().map(|(key, value)| (key, said(value))).collect();
            for (key, value) in rows {
                assert_eq!(have.get(key), Some(&said(value)), "{table} {key}");
            }
            println!("{table}: {} records, {} there", merged[table].len(), rows.len());
        }
    }

    #[test]
    fn records_keep_pointing_at_the_same_thing() {
        let mut value = json!([4096 + 2, 7]);
        let name = |_: &str, at: u64| ["a", "b", "c"].get(at as usize).copied();
        point(&mut value[0], &[("troops", 0, 12)], &name);
        let places = HashMap::from([("troops".to_owned(), HashMap::from([("c".to_owned(), 9)]))]);
        put_places(&mut value, &places).unwrap();
        assert_eq!(value, json!([4096 + 9, 7]));
    }
}
