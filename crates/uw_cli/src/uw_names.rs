//! The words of UW as a mod writes them (`party.countMembersOfType`), found by a part of their name.

use std::collections::BTreeMap;

use uw_atlas::Atlas;
use uw_core::native::words::{head_meant, head_said, Role, Word, Words, LINES};
use uw_core::pascal::{camel, snake};

/// `party.countMembersOfType(troop)`.
fn written(word: &Word) -> String {
    if word.word == "slot" && word.has_object() {
        return format!("{}[slotNo]", camel(head_said(&word.subject), false));
    }
    let name: Vec<String> = word.word.split('.').map(|part| camel(part, false)).collect();
    // two values of one kind: the kit's list numbers them, `faction_id__dup2`
    let given: Vec<String> = word.given().map(|name| camel(&name.replace("__dup", "_"), false)).collect();
    let given = if given.is_empty() { String::new() } else { format!("({})", given.join(", ")) };
    format!("{}.{}{given}", camel(head_said(&word.subject), false), name.join("."))
}

/// What it is, in one line: the kit's meaning of the operation behind it.
fn what(word: &Word) -> String {
    let how = match word.role {
        Role::Get => "value",
        Role::Set => "can be set",
        _ => "",
    };
    let meaning = uw_core::lower::kit::op_note(&word.op).unwrap_or_default();
    [how, meaning, &format!("[{}]", word.op)].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("  ")
}

/// Every word of UW that contains `query`, the nearest first: as written, and what it is.
pub fn matching(atlas: &Atlas, query: &str) -> Vec<(String, String)> {
    let kits = query.trim().to_owned();
    let query = query.to_lowercase().replace('_', "");
    let words = Words::new(atlas);
    let mut found: BTreeMap<(bool, usize, String, String), ()> = BTreeMap::new();
    for word in words.all() {
        let name = written(word);
        let path = name.split('(').next().unwrap_or("").to_lowercase();
        // the kit's own name of an operation finds how it is written, too
        let of_kit = word.op.split([' ', '+', '…']).any(|op| op == kits);
        if of_kit || path.contains(&query) {
            let exact = of_kit || path == query || path.rsplit('.').next() == Some(&query);
            found.insert((!exact, path.len(), name, what(word)), ());
        }
    }
    for (_, line) in LINES.iter().filter(|(op, _)| *op == kits) {
        found.insert((false, 0, (*line).to_owned(), format!("[{kits}]")), ());
    }
    // what the game's own code has under a name: its variables, and the functions a mod may call or extend
    let globals = atlas.globals.iter().map(|name| (camel(atlas.said_global(name), false), "a variable of the game's own"));
    let functions = atlas.tables.get("scripts").into_iter().flat_map(|table| &table.entries).filter_map(|entry| entry.id.as_deref()).map(|id| id.strip_prefix("script_").unwrap_or(id));
    let functions = functions.map(|name| (camel(name, true), "a function of the game's, in `functions/`"));
    for (name, what) in globals.chain(functions) {
        let path = name.to_lowercase().replace('_', "");
        if path.contains(&query) {
            found.insert((path != query, path.len(), name, what.to_owned()), ());
        }
    }
    found.into_keys().map(|(_, _, name, what)| (name, what)).collect()
}

/// How a mod writes the operation the kit calls `op`: `party.addMembers(troopId, number)`.
pub fn said(atlas: &Atlas, op: &str) -> Option<String> {
    let line = || LINES.iter().find(|(own, _)| *own == op).map(|(_, line)| (*line).to_owned());
    Words::new(atlas).all().find(|word| word.op == op).map(written).or_else(line)
}

/// The operations written with exactly this name, `countMembersOfType` or `party.countMembersOfType`, each with
/// how it is written.
pub fn operations(atlas: &Atlas, query: &str) -> Vec<(String, String)> {
    let query = query.trim().trim_end_matches("()");
    let (head, name) = match query.split_once('.') {
        Some((head, name)) => (Some(snake(head)), snake(name)),
        None => (None, snake(query)),
    };
    let words = Words::new(atlas);
    let mut out: Vec<(String, String)> = Vec::new();
    for word in words.all().filter(|word| word.word == name && head.as_ref().is_none_or(|head| head_meant(head) == word.subject || *head == word.subject)) {
        if !out.iter().any(|(_, op)| *op == word.op) {
            out.push((written(word), word.op.clone()));
        }
    }
    out
}
