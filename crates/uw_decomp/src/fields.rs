//! Which slot each of the modder's own fields and lists has. A saved game keeps their values under these numbers,
//! so a number once given stays: `fields.lock` in the project holds them, those of fields no longer there too.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value as Json;
use uw_atlas::Atlas;

/// Next to `variables.lock`.
pub const LOCK: &str = "fields.lock";
/// The same in the built module, for whoever opens it or puts it together with another.
pub const SHIPPED: &str = "uw_fields.txt";
/// The section of the mod's own lists, which are kept on the player.
pub const MOD: &str = "mod";

/// Below are the numbers the game and most mods use.
const FROM: i64 = 1000;
/// A slot a mod works out as it runs (`500 + n`) may be so far behind the number it says.
const NEAR: i64 = 300;

/// One field, or list, and its place.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    /// `party`, or [`MOD`]
    pub of: String,
    /// `warehouse: integer`; another type is another field, as the old values mean nothing to it
    pub what: String,
    pub slot: i64,
    /// a list: which places it has room for, `slot` being the first one's
    pub places: Option<(i64, i64)>,
}

impl Kept {
    fn space(&self) -> &str {
        if self.of == MOD { "troop" } else { &self.of }
    }

    fn len(&self) -> i64 {
        self.places.map_or(1, |(low, high)| high - low + 1)
    }

    /// Where place 0 is, or would be.
    fn zero(&self) -> i64 {
        self.slot - self.places.map_or(0, |(low, _)| low)
    }

    fn meets(&self, space: &str, from: i64, len: i64) -> bool {
        self.space() == space && self.slot < from + len && from < self.slot + self.len()
    }
}

/// Reads a `fields.lock`. What cannot be read is an error: guessing would move somebody's values.
pub fn parse(text: &str) -> Result<Vec<Kept>, String> {
    let mut of = String::new();
    let mut out = Vec::new();
    for (n, line) in text.lines().map(str::trim).enumerate().filter(|(_, line)| !line.is_empty() && !line.starts_with('#')) {
        if let Some(section) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            of = section.to_owned();
            continue;
        }
        let one = || {
            let (what, place) = line.split_once(" = ")?;
            let what = what.strip_prefix('"')?.strip_suffix('"')?.to_owned();
            let (slot, places) = match place.strip_prefix('"').and_then(|place| place.strip_suffix('"')) {
                None => (place, None),
                Some(list) => {
                    let (slot, places) = list.split_once(" for ")?;
                    let (low, high) = places.split_once("..")?;
                    (slot, Some((low.parse().ok()?, high.parse().ok()?)))
                }
            };
            Some(Kept { of: of.clone(), what, slot: slot.parse().ok()?, places }).filter(|one| !one.of.is_empty() && one.len() > 0)
        };
        out.push(one().ok_or_else(|| format!("line {}: this cannot be read; take the file back from your last copy, saved games depend on it", n + 1))?);
    }
    Ok(out)
}

pub fn print(kept: &[Kept]) -> String {
    let mut out = String::from("# Written by `uw build`: the slot of each of your own fields and lists. Saved games depend on it.\n");
    let sections: BTreeSet<&str> = kept.iter().map(|one| one.of.as_str()).collect();
    for section in sections {
        out.push_str(&format!("\n[{section}]\n"));
        for one in kept.iter().filter(|one| one.of == section) {
            match one.places {
                None => out.push_str(&format!("\"{}\" = {}\n", one.what, one.slot)),
                Some((low, high)) => out.push_str(&format!("\"{}\" = \"{} for {low}..{high}\"\n", one.what, one.slot)),
            }
        }
    }
    out
}

/// What a build did to the lock: values that are no longer where saved games have them, and how many are new.
pub fn moved(old: &str, new: &str) -> (Vec<String>, usize) {
    let (old, new) = match (parse(old), parse(new)) {
        (Ok(old), Ok(new)) => (old, new),
        (Err(error), _) | (_, Err(error)) => return (vec![format!("{LOCK}: {error}")], 0),
    };
    let same = |a: &Kept, b: &Kept| a.of == b.of && a.what == b.what;
    let mut out = Vec::new();
    for one in &old {
        match new.iter().find(|other| same(one, other)) {
            None => out.push(format!("{LOCK}: `{}` of {} is gone (it was {})", one.what, one.of, one.slot)),
            Some(other) if other.zero() != one.zero() => out.push(format!("{LOCK}: `{}` of {} has another place ({} -> {}): its values are lost", one.what, one.of, one.slot, other.slot)),
            Some(_) => {}
        }
    }
    (out, new.iter().filter(|one| !old.iter().any(|other| same(one, other))).count())
}

/// The slots a module uses already, by whose they are.
#[derive(Debug, Default)]
pub struct Used {
    exact: BTreeMap<String, BTreeSet<i64>>,
    /// numbers a slot may be worked out from
    near: BTreeMap<String, BTreeSet<i64>>,
    /// and those that could be anyone's
    anyones: BTreeSet<i64>,
    /// the operations a slot's number is made with
    makes: Vec<u64>,
    /// the fields of the mods the project was opened from
    taken: Vec<Kept>,
}

impl Used {
    pub fn of(atlas: &Atlas) -> Used {
        let makes = ["assign", "store_add", "val_add", "store_sub", "val_sub", "try_for_range", "try_for_range_backwards"];
        let mut used = Used { makes: makes.iter().filter_map(|name| Some(atlas.op(name)?.code)).collect(), ..Used::default() };
        let slots = slot_words(atlas);
        atlas.tables.values().flat_map(|table| &table.entries).for_each(|entry| used.look(&slots, &entry.value));
        used.anyones.extend(atlas.constants.iter().filter(|constant| constant.name.starts_with("slot_")).filter_map(|constant| constant.value.as_i64()));
        used
    }

    /// The numbers a file of the project says itself: `x.slots[900]`, `const slotWarehouse = 900`.
    pub fn text(&mut self, text: &str) {
        let numbers = |text: &str| -> Vec<i64> { text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter_map(|word| word.parse().ok()).collect() };
        for line in text.lines() {
            if line.starts_with("const ") || line.contains(".slots[") || line.contains("_slot(") || line.contains("_slot_eq(") || line.contains("_slot_ge(") {
                self.anyones.extend(numbers(line));
            }
        }
    }

    pub fn taken(&mut self, kept: Vec<Kept>) {
        self.taken.extend(kept);
    }

    fn look(&mut self, slots: &HashMap<u64, (String, usize)>, value: &Json) {
        let items = match value {
            Json::Array(items) => items,
            Json::Object(map) => return map.values().for_each(|item| self.look(slots, item)),
            _ => return,
        };
        for (whose, slot) in items.iter().filter_map(|op| slot_of(slots, op)) {
            match slot.as_i64() {
                Some(number) => drop(self.exact.entry(whose.to_owned()).or_default().insert(number)),
                None => {
                    let near = self.near.entry(whose.to_owned()).or_default();
                    let makes = |op: &&Vec<Json>| op.first().and_then(Json::as_u64).is_some_and(|code| self.makes.contains(&(code & CODE)));
                    let said = items.iter().filter_map(Json::as_array).filter(makes).flat_map(|op| op.iter().skip(1)).filter_map(Json::as_i64);
                    near.extend(said.filter(|n| (0..100_000).contains(n)));
                }
            }
        }
        items.iter().for_each(|item| self.look(slots, item));
    }

    /// The first slot from `from` on a free row begins at.
    fn free(&self, kept: &[Kept], space: &str, from: i64, len: i64) -> i64 {
        let mut at = from;
        while let Some(next) = self.in_the_way(kept, space, at, len) {
            at = next;
        }
        at
    }

    /// Where to look on when something stands in this row.
    fn in_the_way(&self, kept: &[Kept], space: &str, at: i64, len: i64) -> Option<i64> {
        let first = |numbers: &BTreeSet<i64>, back: i64| numbers.range(at - back..at + len).next_back().map(|n| n + back + 1);
        let exact = self.exact.get(space).and_then(|numbers| first(numbers, 0));
        let near = self.near.get(space).and_then(|numbers| first(numbers, NEAR));
        let row = kept.iter().chain(&self.taken).filter(|one| one.meets(space, at, len)).map(|one| one.slot + one.len()).max();
        exact.or(near).or(first(&self.anyones, NEAR)).or(row)
    }
}

/// Gives each field asked for (`of`, `what`, a list's first and last place) its slot, the old one where it had one.
/// `kept` then holds the new ones too.
pub fn give(kept: &mut Vec<Kept>, asked: &[(String, String, Option<(i64, i64)>)], used: &Used) -> Vec<i64> {
    let mut out = Vec::new();
    for (of, what, places) in asked {
        let at = kept.iter().position(|one| one.of == *of && one.what == *what);
        let mut new = Kept { of: of.clone(), what: what.clone(), slot: 0, places: *places };
        let old = at.map(|at| kept[at].clone());
        if let (Some(old), Some((low, high))) = (&old, *places) {
            let (from, to) = old.places.unwrap_or((low, high));
            let whole = (low.min(from), high.max(to));
            new.places = Some(whole);
            new.slot = old.slot - (from - whole.0);
            if new != *old {
                // longer than it was: what is behind it, or before it, has to be free
                let others: Vec<Kept> = kept.iter().filter(|one| *one != old).cloned().collect();
                let free = |at: i64, len: i64| len == 0 || used.in_the_way(&others, new.space(), at, len).is_none();
                if new.slot < FROM || new.zero() < 1 || !free(new.slot, from - whole.0) || !free(old.slot + old.len(), whole.1 - to) {
                    new.slot = 0;
                }
            }
        } else if let Some(old) = &old {
            new.slot = old.slot;
        }
        if new.slot == 0 {
            // room to grow
            new.places = places.map(|(low, high)| (low, high + (high - low + 1).max(8)));
            let low = new.places.map_or(0, |(low, _)| low);
            new.slot = used.free(kept, new.space(), FROM.max(low + 1), new.len());
        }
        out.push(new.zero() + places.map_or(0, |(low, _)| low));
        match at {
            Some(at) => kept[at] = new,
            None => kept.push(new),
        }
    }
    out
}

/// Two mods made with UW may both have their fields from 1000 on. The second one's that meet something of the first
/// get another place, in its code too. `taken`: what the first has. Says what was moved.
pub fn apart(first: &Atlas, taken: &[Kept], second: &mut Atlas, own: &mut [Kept]) -> Vec<String> {
    let slots = slot_words(second);
    let mut used = Used::of(first);
    used.taken(taken.to_vec());
    let theirs = if own.is_empty() { Used::default() } else { Used::of(second) };
    let mut ways: Vec<(Kept, i64)> = Vec::new();
    let mut said = Vec::new();
    for at in 0..own.len() {
        let one = own[at].clone();
        // the same field of the same mod, which both come from
        if taken.contains(&one) || used.in_the_way(&[], one.space(), one.slot, one.len()).is_none() {
            continue;
        }
        let from = FROM.max(one.places.map_or(0, |(low, _)| low) + 1);
        // free in both
        let mut to = from;
        while let Some(next) = used.in_the_way(own, one.space(), to, one.len()).or_else(|| theirs.in_the_way(&[], one.space(), to, one.len())) {
            to = next;
        }
        own[at].slot = to;
        said.push(format!("{} slot {} is {to} now (`{}`)", one.space(), one.slot, one.what));
        ways.push((one.clone(), to - one.slot));
    }
    if !ways.is_empty() {
        let sums: Vec<u64> = ["store_add", "val_add"].iter().filter_map(|name| Some(second.op(name)?.code)).collect();
        second.tables.values_mut().flat_map(|table| &mut table.entries).for_each(|entry| shift(&slots, &sums, &ways, &mut entry.value));
    }
    said
}

fn shift(slots: &HashMap<u64, (String, usize)>, sums: &[u64], ways: &[(Kept, i64)], value: &mut Json) {
    let items = match value {
        Json::Array(items) => items,
        Json::Object(map) => return map.values_mut().for_each(|item| shift(slots, sums, ways, item)),
        _ => return,
    };
    // (operation, operand) -> the new number; first all are found, as one sum may serve two of them
    let mut new: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for (n, op) in items.iter().enumerate() {
        let Some((whose, slot)) = slot_of(slots, op) else { continue };
        let at = slots[&(op[0].as_u64().unwrap_or(0) & CODE)].1;
        if let Some(number) = slot.as_i64() {
            let way = ways.iter().find(|(one, _)| one.meets(whose, number, 1));
            new.extend(way.map(|(_, way)| ((n, at), number + way)));
            continue;
        }
        // `stock[i]`: the number of its place 0 was added to `i` just before
        let sum = items[..n].iter().enumerate().rev().find(|(_, op)| op.get(1) == Some(slot) && op.get(0).and_then(Json::as_u64).is_some_and(|code| sums.contains(&(code & CODE))));
        let Some((sum, op)) = sum else { continue };
        let last = op.as_array().map_or(0, |op| op.len() - 1);
        let number = op[last].as_i64();
        let way = ways.iter().find(|(one, _)| one.space() == whose && one.places.is_some() && Some(one.zero()) == number);
        new.extend(way.map(|(one, way)| ((sum, last), one.zero() + way)));
    }
    for ((op, at), number) in new {
        items[op][at] = Json::from(number);
    }
    items.iter_mut().for_each(|item| shift(slots, sums, ways, item));
}

/// `neg` and `this_or_next` stand in the highest bits.
const CODE: u64 = 0x3fff_ffff;

/// The operations on slots, by number: whose (`troop`), and which part of the operation is the slot.
fn slot_words(atlas: &Atlas) -> HashMap<u64, (String, usize)> {
    let word = |op: &uw_atlas::Op| {
        let ends = [("_set_slot", 2), ("_get_slot", 3), ("_slot_eq", 2), ("_slot_ge", 2)];
        let (whose, at) = ends.iter().find_map(|(end, at)| Some((op.name.strip_suffix(end)?, *at)))?;
        Some((op.code, (whose.to_owned(), at)))
    };
    atlas.ops.iter().filter_map(word).collect()
}

fn slot_of<'o>(slots: &'o HashMap<u64, (String, usize)>, op: &'o Json) -> Option<(&'o str, &'o Json)> {
    let op = op.as_array()?;
    let (whose, at) = slots.get(&(op.first()?.as_u64()? & CODE))?;
    Some((whose.as_str(), op.get(*at)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(of: &str, what: &str, places: Option<(i64, i64)>) -> (String, String, Option<(i64, i64)>) {
        (of.to_owned(), what.to_owned(), places)
    }

    #[test]
    fn a_number_once_given_stays() {
        let used = Used::default();
        let mut kept = Vec::new();
        let first = give(&mut kept, &[ask("party", "a: integer", None), ask("party", "stock: list of integer", Some((1, 5))), ask("troop", "z: integer", None), ask(MOD, "prices: list of integer", Some((0, 3)))], &used);
        assert_eq!(first, [1000, 1001, 1000, 1001], "the mod's own lists are among the troops' slots");
        // another order, one gone, one new in front
        let text = print(&kept);
        let mut again = parse(&text).unwrap();
        assert!(again.len() == kept.len() && kept.iter().all(|one| again.contains(one)));
        let second = give(&mut again, &[ask("party", "new: integer", None), ask("party", "stock: list of integer", Some((1, 5)))], &used);
        assert_eq!(second[1], 1001);
        assert!(second[0] >= 1001 + 13, "{second:?}");
        assert_eq!(moved(&text, &print(&again)), (vec![], 1));
        // and back: the one that was gone still has its own
        assert_eq!(give(&mut again, &[ask("party", "a: integer", None)], &used), [1000]);
        // another type is another field
        assert_ne!(give(&mut again, &[ask("party", "a: troop", None)], &used), [1000]);
    }

    #[test]
    fn a_list_grows_where_it_is_or_says_that_its_values_are_lost() {
        let used = Used::default();
        let mut kept = Vec::new();
        let list = |low, high| [ask("party", "stock: list of integer", Some((low, high)))];
        assert_eq!(give(&mut kept, &list(1, 5), &used), [1000]);
        let before = print(&kept);
        assert_eq!(give(&mut kept, &list(1, 13), &used), [1000], "there was room");
        assert_eq!(give(&mut kept, &list(3, 50), &used), [1002], "and nothing behind it; place 3 is where it was");
        assert_eq!(moved(&before, &print(&kept)).0, Vec::<String>::new());
        give(&mut kept, &[ask("party", "b: integer", None)], &used);
        let slot = give(&mut kept, &list(1, 80), &used)[0];
        assert!(slot > 1050, "{slot}");
        assert!(moved(&before, &print(&kept)).0[0].contains("its values are lost"));
        assert!(kept.iter().enumerate().all(|(n, one)| kept[n + 1..].iter().all(|other| !one.meets(other.space(), other.slot, other.len()))));
    }

    #[test]
    fn a_field_that_moves_takes_its_code_along() {
        let slots = HashMap::from([(500, ("party".to_owned(), 2)), (520, ("party".to_owned(), 3))]);
        let one = |what: &str, slot, places| Kept { of: "party".into(), what: what.into(), slot, places };
        let ways = [(one("a: integer", 1000, None), 50), (one("stock: list of integer", 1001, Some((1, 5))), 50)];
        // 2120 is `store_add`, 2105 `val_add`
        let mut code = serde_json::json!([
            [500, "p_x", 1000, 1000],
            [2120, ":t", ":i", 1000], [520, ":now", "p_x", ":t"], [2105, ":now", 1000], [500, "p_x", ":t", ":now"],
            [2120, ":u", ":i", 1], [2105, ":u", 1000], [2147484168u64, ":v", "p_x", ":u"],
            [500, "p_x", 1003, 7], [500, "p_x", 7, 7]
        ]);
        shift(&slots, &[2120, 2105], &ways, &mut code);
        assert_eq!(code, serde_json::json!([
            [500, "p_x", 1050, 1000],
            [2120, ":t", ":i", 1050], [520, ":now", "p_x", ":t"], [2105, ":now", 1000], [500, "p_x", ":t", ":now"],
            [2120, ":u", ":i", 1], [2105, ":u", 1050], [2147484168u64, ":v", "p_x", ":u"],
            [500, "p_x", 1053, 7], [500, "p_x", 7, 7]
        ]));
    }

    #[test]
    fn what_the_module_uses_is_left_alone() {
        let mut used = Used::default();
        used.exact.insert("party".into(), [1003].into());
        used.near.insert("troop".into(), [990].into());
        assert_eq!(give(&mut Vec::new(), &[ask("party", "a: list of integer", Some((1, 2)))], &used), [1004]);
        assert_eq!(give(&mut Vec::new(), &[ask("troop", "a: integer", None)], &used), [1291]);
        used.text("const slotMine = 1500;\n  x.slots[1100] := 4;\n");
        assert_eq!(give(&mut Vec::new(), &[ask("faction", "a: integer", None)], &used), [1000]);
        assert_eq!(give(&mut Vec::new(), &[ask("faction", "a: list of integer", Some((1, 100)))], &used), [1801]);
        assert!(parse("[party]\n\"a: integer\" = x\n").is_err());
    }
}
