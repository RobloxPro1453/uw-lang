//! What the numbers in a compiled module stand for. The game's files say `2`; the kit's source said
//! `slto_kingdom_hero`. What a number means is told by where it stands: the third part of `troop_set_slot` with
//! slot 2, what is compared with `$talk_context`, the fourth thing given to a script. `kit-meta/easy/meanings.json`
//! holds the names by such places; [`learn`] writes it from an atlas of the kit, and [`name`] reads it back into the
//! records of a module.
//!
//! A place, as the book has it:
//!   `troop.slot`        a slot of a troop, by its number
//!   `troop.2`           what that slot holds
//!   `$talk_context`     what a variable holds
//!   `script_x.1`        what a script is given, `script_x=` what it answers
//!   `team_give_order.3` a part of an operation, `item_get_type=` what it answers
//!   `range`             two records a group begins and ends with: `towns`, or `towns_begin..castles_end`
//!   `mission_templates 4.*.1`  a part of a record

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

use crate::{items, Block, RawArg, RawOp};

/// Place -> value -> the name of it. An empty name: the kit's source has the bare number there, though the value
/// has a name in other places.
pub type Book = BTreeMap<String, BTreeMap<String, String>>;

const RANGE: &str = "range";
/// Registers and everything else with a tag on it is no constant.
pub(crate) const TAGGED: i64 = 1 << 56;

pub fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(|| serde_json::from_str(include_str!("../../../kit-meta/easy/meanings.json")).expect("the metadata of this repository reads"))
}

/// A block with the names of its operations.
pub(crate) struct Code<'a> {
    pub ops: &'a [RawOp],
    pub names: Vec<&'a str>,
    pub script: Option<&'a str>,
}

impl<'a> Code<'a> {
    pub fn new(atlas: &'a Atlas, block: &'a Block) -> Code<'a> {
        let names = block.ops.iter().map(|op| atlas.op_for_code(op.code).map_or("", |op| op.name.as_str())).collect();
        let script = atlas.tables[&block.table].entries[block.index].name.as_deref().filter(|_| block.table == "scripts");
        Code { ops: &block.ops, names, script }
    }

    pub fn local(arg: &RawArg) -> Option<&str> {
        if let RawArg::Str(text) = arg { text.strip_prefix(':') } else { None }
    }

    /// The object and the slot of `troop_get_slot`, `troop_set_slot`, `troop_slot_eq`: `(troop, the slot's operand)`.
    pub fn slot(&self, i: usize) -> Option<(&'a str, usize)> {
        let name = self.names[i];
        let ways = [("_get_slot", 3), ("_set_slot", 2), ("_slot_eq", 2), ("_slot_ge", 2)];
        let (space, at) = ways.iter().find_map(|(way, at)| Some((name.strip_suffix(way)?, *at)))?;
        (self.ops[i].args.len() >= at).then_some((space, at))
    }

    /// The place whose value operand `n` (from 1) of operation `i` is, or is compared with.
    fn place(&self, i: usize, n: usize) -> Option<String> {
        let (name, args) = (self.names[i], &self.ops[i].args);
        if let Some((space, at)) = self.slot(i) {
            let holds = if at == 3 { 1 } else { 3 };
            return match args.get(at - 1) {
                Some(RawArg::Int(slot)) if n == holds => Some(format!("{space}.{slot}")),
                _ if n == at => Some(format!("{space}.slot")),
                _ => None,
            };
        }
        match name {
            "call_script" => match args.first() {
                Some(RawArg::Str(script)) if n > 1 => Some(format!("{script}.{}", n - 1)),
                _ => None,
            },
            "store_script_param" => match (self.script, args.get(1)) {
                (Some(script), Some(RawArg::Int(at))) if n == 1 => Some(format!("script_{script}.{at}")),
                _ => None,
            },
            "store_script_param_1" | "store_script_param_2" => self.script.map(|script| format!("script_{script}.{}", &name[name.len() - 1..])),
            "assign" | "eq" | "ge" | "gt" | "is_between" | "" => None,
            _ if n == 1 && ["_get_", "store_", "get_"].iter().any(|part| name.contains(part)) => Some(format!("{name}=")),
            _ => Some(format!("{name}.{n}")),
        }
    }

    /// Every place the value of a local comes from or goes to.
    pub fn places(&self) -> HashMap<&'a str, Vec<String>> {
        let mut out: HashMap<&str, Vec<String>> = HashMap::new();
        let mut same: Vec<(&str, &str)> = Vec::new();
        for (i, op) in self.ops.iter().enumerate() {
            for (n, arg) in op.args.iter().enumerate() {
                if let (Some(local), Some(place)) = (Self::local(arg), self.place(i, n + 1)) {
                    out.entry(local).or_default().push(place);
                }
            }
            if !matches!(self.names[i], "assign" | "eq") {
                continue;
            }
            match op.args.as_slice() {
                [a, b] if Self::local(a).is_some() && Self::local(b).is_some() => same.extend(Self::local(a).zip(Self::local(b))),
                [RawArg::Str(global), local] | [local, RawArg::Str(global)] if global.starts_with('$') => {
                    if let Some(local) = Self::local(local) {
                        out.entry(local).or_default().push(global.clone());
                    }
                }
                [local, RawArg::Int(TAGGED)] if self.names[i] == "assign" => {
                    let answers = self.ops[..i].last().filter(|_| self.names[i - 1] == "call_script").and_then(|call| call.args.first());
                    if let (Some(local), Some(RawArg::Str(script))) = (Self::local(local), answers) {
                        out.entry(local).or_default().push(format!("{script}="));
                    }
                }
                [RawArg::Int(TAGGED), local] if self.names[i] == "assign" => {
                    if let (Some(local), Some(script)) = (Self::local(local), self.script) {
                        out.entry(local).or_default().push(format!("script_{script}="));
                    }
                }
                _ => {}
            }
        }
        for (a, b) in same {
            for (from, to) in [(a, b), (b, a)] {
                let more = out.get(from).cloned().unwrap_or_default();
                let known = out.entry(to).or_default();
                more.into_iter().for_each(|place| if !known.contains(&place) { known.push(place) });
            }
        }
        out
    }

    /// Where the book may know operand `n` of operation `i` from, the surest first.
    fn asked(&self, i: usize, n: usize, places: &HashMap<&str, Vec<String>>) -> [Vec<String>; 2] {
        let (name, args) = (self.names[i], &self.ops[i].args);
        // what one slot holds tells nothing of another
        if self.slot(i).is_some_and(|(_, at)| at < n && matches!(args[at - 1], RawArg::Int(_))) {
            return [self.place(i, n).into_iter().collect(), Vec::new()];
        }
        if let Some((space, at)) = self.slot(i).filter(|(_, at)| *at == n) {
            // some records keep a list of their own in their slots: `trp_multiplayer_data`
            let own = match &args[at - 2] {
                RawArg::Str(thing) if is_record(thing) => vec![format!("{thing}.slot")],
                _ => Vec::new(),
            };
            return [own, vec![format!("{space}.slot")]];
        }
        let compared = match (name, n) {
            ("assign" | "eq" | "ge" | "gt" | "val_add" | "val_sub", 2) | ("is_between", 2 | 3) => args.first(),
            _ => None,
        };
        let first = match compared {
            Some(RawArg::Str(global)) if global.starts_with('$') => vec![global.clone()],
            Some(RawArg::Int(TAGGED)) => self.script.map(|script| format!("script_{script}=")).into_iter().collect(),
            Some(local) => Self::local(local).and_then(|local| places.get(local)).cloned().unwrap_or_default(),
            None => self.place(i, n).into_iter().collect(),
        };
        [first, vec![format!("{name}.{n}")]]
    }

    /// The two ends of a range that begins at operand `n`.
    fn ends(&self, i: usize, n: usize) -> Option<String> {
        match self.ops[i].args.get(n - 1..=n)? {
            [RawArg::Str(from), RawArg::Str(to)] if is_record(from) && is_record(to) => Some(format!("{from}..{to}")),
            _ => None,
        }
    }
}

fn is_record(text: &str) -> bool {
    !text.starts_with([':', '$', '@']) && text.contains('_')
}

fn text_of(arg: &RawArg) -> Option<String> {
    match arg {
        RawArg::Int(n) if *n < TAGGED => Some(n.to_string()),
        RawArg::Str(text) if is_record(text) => Some(text.clone()),
        _ => None,
    }
}

/// `4.12.1` -> `mission_templates 4.*.1`
fn part_place(table: &str, path: &str) -> Option<String> {
    let (field, rest) = path.split_once('.')?;
    let mut steps: Vec<&str> = rest.split('.').map(|_| "*").collect();
    if table == "mission_templates" && steps.len() == 2 {
        // who stands at a place, where, how, dressed and led: each its own list
        steps[1] = rest.rsplit('.').next()?;
    }
    Some(format!("{table} {field}.{}", steps.join(".")))
}

fn at<'v>(value: &'v Json, path: &str) -> Option<&'v Json> {
    path.split('.').try_fold(value, |value, step| items(value)?.get(step.parse::<usize>().ok()?))
}

fn base_of(block: &Block) -> String {
    block.path.iter().map(|step| format!("{step}.")).collect()
}

/// The slots of one record: `trp_multiplayer_data.slot`.
fn own_list(place: &str) -> bool {
    place.strip_suffix(".slot").is_some_and(|thing| ["trp_", "p_", "fac_", "qst_", "itm_", "scn_", "pt_"].iter().any(|tag| thing.starts_with(tag)))
}

/// Writes the book from an atlas that has the names.
pub fn learn(atlas: &Atlas) -> Book {
    let mut seen: BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>> = BTreeMap::new();
    let mut count = |place: &str, value: &str, name: &str| {
        *seen.entry(place.to_owned()).or_default().entry(value.to_owned()).or_default().entry(name.to_owned()).or_default() += 1;
    };
    let mut in_code: std::collections::HashSet<(String, usize, String)> = Default::default();
    for block in crate::extract::all(atlas) {
        let code = Code::new(atlas, &block);
        let entry = &atlas.tables[&block.table].entries[block.index];
        let (base, places) = (base_of(&block), code.places());
        in_code.insert((block.table.clone(), block.index, base.clone()));
        let said = |i: usize, n: usize| {
            let at = format!("{base}{i}.{n}");
            entry.names.get(&at).or_else(|| entry.names.get(&format!("{at}.0"))).map_or(String::new(), |name| name.replace(' ', ""))
        };
        for (i, op) in block.ops.iter().enumerate() {
            let mut ended = 0;
            for (n, arg) in op.args.iter().enumerate().map(|(n, arg)| (n + 1, arg)) {
                let Some(value) = text_of(arg).filter(|_| ended != n) else { continue };
                if let Some(ends) = code.ends(i, n) {
                    let (from, to) = (said(i, n), said(i, n + 1));
                    let both = if from.is_empty() || to.is_empty() { String::new() } else { format!("{from}..{to}") };
                    let stem = from.strip_suffix("_begin").filter(|stem| to == format!("{stem}_end"));
                    count(RANGE, &ends, stem.unwrap_or(&both));
                    ended = n + 1;
                    continue;
                }
                code.asked(i, n, &places).iter().flatten().collect::<std::collections::BTreeSet<_>>().into_iter().for_each(|place| count(place, &value, &said(i, n)));
            }
        }
    }
    for (table, rows) in &atlas.tables {
        for entry in &rows.entries {
            for (path, name) in &entry.names {
                let bases = path.match_indices('.').map(|(at, _)| &path[..=at]);
                if bases.into_iter().any(|base| in_code.contains(&(table.clone(), entry.index, base.to_owned()))) {
                    continue;
                }
                if let (Some(place), Some(value)) = (part_place(table, path), at(&entry.value, path)) {
                    count(&place, &value.to_string(), &name.replace(' ', ""));
                }
            }
        }
    }
    let mut book = Book::new();
    for (place, mut values) in seen {
        if !place.contains(' ') && !place.ends_with(".slot") && place != RANGE {
            only_its_list(&mut values);
        }
        let values: BTreeMap<String, String> = values
            .into_iter()
            .filter(|(_, names)| own_list(&place) || names.keys().any(|name| !name.is_empty()))
            // the most said one; of two as often said a name wins over none
            .filter_map(|(value, names)| Some((value, names.into_iter().rev().max_by_key(|(name, times)| (*times, !name.is_empty()))?.0)))
            .collect();
        if own_list(&place) || values.values().any(|name| !name.is_empty()) {
            book.insert(place, values);
        }
    }
    // what a record's own slots are called only counts where it is not what everyone's are called
    let spaces: Vec<(String, String)> = book.keys().filter_map(|place| {
        let tag = place.strip_suffix(".slot")?.split_once('_')?.0;
        Some((place.clone(), format!("{}.slot", ["trp:troop", "p:party", "fac:faction", "qst:quest", "itm:item", "scn:scene", "pt:party_template"].iter().find_map(|pair| pair.strip_prefix(tag)?.strip_prefix(':'))?)))
    }).collect();
    for (place, all) in spaces {
        let all = book.get(&all).cloned().unwrap_or_default();
        let own = book.get_mut(&place).expect("it was there");
        own.retain(|value, name| all.get(value).map_or("", String::as_str) != name);
        if own.is_empty() {
            book.remove(&place);
        }
    }
    book
}

/// One local may carry two things one after the other. The names at a place are of one list; what is seldom there is
/// from the other thing, and where hardly any number has a name they all are.
fn only_its_list(values: &mut BTreeMap<String, BTreeMap<String, usize>>) {
    // `s12` and `pos3` are of the lists `s` and `pos`; the ends of groups are one list
    let list = |name: &str| match name.strip_suffix("_begin").or(name.strip_suffix("_end")) {
        Some(_) => "_".to_owned(),
        None => name.split('_').next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit()).to_owned(),
    };
    let mut lists: BTreeMap<String, usize> = BTreeMap::new();
    for (name, times) in values.values().flatten() {
        *lists.entry(list(name)).or_default() += times;
    }
    let all: usize = lists.values().sum();
    let bare = lists.remove("").unwrap_or(0);
    if 4 * (all - bare) < all {
        return values.clear();
    }
    let named = all - bare;
    values.values_mut().for_each(|names| names.retain(|name, _| name.is_empty() || 8 * lists[&list(name)] >= named));
}

fn look<'b>(book: &'b Book, places: &[Vec<String>; 2], value: &str) -> Option<&'b str> {
    places.iter().find_map(|places| most_said(book, places, value)).filter(|name| !name.is_empty())
}

fn most_said<'b>(book: &'b Book, places: &[String], value: &str) -> Option<&'b str> {
    let mut votes: Vec<(&str, usize)> = Vec::new();
    for name in places.iter().filter_map(|place| book.get(place)?.get(value)) {
        match votes.iter_mut().find(|(known, _)| known == name) {
            Some((_, times)) => *times += 1,
            None => votes.push((name, 1)),
        }
    }
    let most = votes.iter().map(|(_, times)| *times).max();
    let best = votes.iter().filter(|(_, times)| Some(*times) == most).map(|(name, _)| *name);
    best.clone().find(|name| !name.is_empty()).or_else(|| best.clone().next())
}

/// `4100` as `mtef_scene_source|mtef_team_0`, from the flags the book has at `place`.
fn flags<'b>(atlas: &Atlas, book: &'b Book, place: &str, value: u64) -> Option<String> {
    let names = book.get(place)?.values();
    if !names.clone().any(|name| name.contains('|')) {
        return None;
    }
    let known: BTreeMap<u64, &'b str> = names.flat_map(|name| name.split('|')).filter_map(|name| Some((atlas.constant(name)?.value.as_u64()?, name))).filter(|(bits, _)| *bits != 0).collect();
    let (mut left, mut said) = (value, Vec::new());
    for (bits, name) in known.iter().rev() {
        if left & bits == *bits {
            left -= bits;
            said.push(*name);
        }
    }
    said.reverse();
    (left == 0 && !said.is_empty()).then(|| said.join("|"))
}

/// Gives the numbers of every record the names they have in the places they stand, where it has none yet.
pub fn name(atlas: &mut Atlas) {
    let book = book();
    let mut given: Vec<(String, usize, String, String)> = Vec::new();
    for block in crate::extract::all(atlas) {
        let code = Code::new(atlas, &block);
        let (base, places) = (base_of(&block), code.places());
        let mut give = |i: usize, n: usize, name: String| given.push((block.table.clone(), block.index, format!("{base}{i}.{n}"), name));
        for (i, op) in block.ops.iter().enumerate() {
            let mut ended = 0;
            for (n, arg) in op.args.iter().enumerate().map(|(n, arg)| (n + 1, arg)) {
                let Some(value) = text_of(arg).filter(|_| ended != n) else { continue };
                if let Some(stem) = code.ends(i, n).and_then(|ends| book.get(RANGE)?.get(&ends)) {
                    if let Some((from, to)) = stem.split_once("..") {
                        give(i, n, from.to_owned());
                        give(i, n + 1, to.to_owned());
                    } else if !stem.is_empty() {
                        give(i, n, format!("{stem}_begin"));
                        give(i, n + 1, format!("{stem}_end"));
                    }
                    ended = n + 1;
                    continue;
                }
                let places = code.asked(i, n, &places);
                if let Some(name) = look(book, &places, &value) {
                    give(i, n, name.to_owned());
                } else if let (RawArg::Int(number @ 1..), Some(place)) = (arg, places.iter().flatten().last())
                    && let Some(name) = flags(atlas, book, place, *number as u64)
                {
                    give(i, n, name);
                }
            }
        }
    }
    for (table, rows) in &atlas.tables {
        let mut fields: Vec<usize> = book.keys().filter_map(|place| place.strip_prefix(table.as_str())?.strip_prefix(' ')?.split_once('.')?.0.parse().ok()).collect();
        fields.dedup();
        for entry in &rows.entries {
            for field in &fields {
                let Some(value) = items(&entry.value).and_then(|parts| parts.get(*field)) else { continue };
                numbers(value, &mut field.to_string(), &mut |path, value| {
                    let Some(place) = part_place(table, path) else { return };
                    let name = book.get(&place).and_then(|values| values.get(&value.to_string())).cloned();
                    let name = name.or_else(|| flags(atlas, book, &place, value.as_u64().filter(|bits| *bits != 0)?));
                    if let Some(name) = name.filter(|name| !name.is_empty()) {
                        given.push((table.clone(), entry.index, path.to_owned(), name));
                    }
                });
            }
        }
    }
    for (table, index, path, name) in given {
        let entry: &mut Entry = &mut atlas.tables.get_mut(&table).expect("a table of the atlas").entries[index];
        entry.names.entry(path).or_insert(name);
    }
}

fn numbers(value: &Json, path: &mut String, found: &mut dyn FnMut(&str, &Json)) {
    if value.is_number() {
        return found(path, value);
    }
    for (n, item) in items(value).into_iter().flatten().enumerate() {
        let was = path.len();
        path.push_str(&format!(".{n}"));
        numbers(item, path, found);
        path.truncate(was);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> Option<Atlas> {
        Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json")).ok()
    }

    /// `UW_LEARN=1` writes the book anew.
    #[test]
    fn the_book_is_what_the_kit_says() {
        let Some(kit) = kit() else { return };
        let learnt = learn(&kit);
        if std::env::var_os("UW_LEARN").is_some() {
            let text = "{\n".to_owned() + &learnt.iter().map(|(place, names)| format!("{}: {}", serde_json::json!(place), serde_json::json!(names))).collect::<Vec<_>>().join(",\n") + "\n}\n";
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/meanings.json"), text).unwrap();
            return;
        }
        assert!(learnt == *book(), "UW_LEARN=1 cargo test -p uw_decomp --lib the_book_is_what_the_kit_says");
        let mut bare = kit.clone();
        bare.tables.values_mut().flat_map(|table| &mut table.entries).for_each(|entry| entry.names.clear());
        name(&mut bare);
        let (mut same, mut other, mut none, mut more) = (0, 0, 0, 0);
        let mut shown: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (table, rows) in &kit.tables {
            for (entry, bare) in rows.entries.iter().zip(&bare.tables[table].entries) {
                for (path, name) in entry.names.iter().filter(|(path, _)| path.contains('.')) {
                    let name = name.replace(' ', "");
                    match bare.names.get(path.strip_suffix(".0").filter(|path| bare.names.contains_key(*path)).unwrap_or(path)) {
                        Some(own) if *own == name => same += 1,
                        own => {
                            *(if own.is_some() { &mut other } else { &mut none }) += 1;
                            *shown.entry((name, own.cloned().unwrap_or_default())).or_default() += 1;
                        }
                    }
                }
                more += bare.names.keys().filter(|path| !entry.names.contains_key(*path) && !entry.names.contains_key(&format!("{path}.0"))).count();
            }
        }
        println!("{same} the same, {other} other, {none} not named, {more} the kit left bare");
        let mut shown: Vec<_> = shown.into_iter().collect();
        shown.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        shown.iter().take(50).for_each(|((name, own), times)| println!("{times} {name} / {own}"));
        assert!(same > 12 * (other + none), "{same} {other} {none}");
    }
}
