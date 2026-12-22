//! The words of UW as a mod writes them (`party.countMembersOfType`), found by a part of their name.

use std::collections::BTreeMap;

use uw_atlas::Atlas;
use uw_core::native::words::{head_meant, head_said, Role, Word, Words};
use uw_core::pascal::{camel, snake};

/// `party.countMembersOfType(troop)`.
fn written(word: &Word) -> String {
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
    let meaning = crate::anlam::get().meanings_of(&word.op).first().map(|found| found.text.clone()).unwrap_or_default();
    [how, meaning.lines().next().unwrap_or(""), &format!("[{}]", word.op)].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("  ")
}

/// Every word of UW that contains `query`, the nearest first: as written, and what it is.
pub fn matching(atlas: &Atlas, query: &str) -> Vec<(String, String)> {
    let query = query.to_lowercase().replace('_', "");
    let words = Words::new(atlas);
    let mut found: BTreeMap<(bool, usize, String, String), ()> = BTreeMap::new();
    for word in words.all() {
        let name = written(word);
        let path = name.split('(').next().unwrap_or("").to_lowercase();
        if path.contains(&query) {
            let exact = path == query || path.rsplit('.').next() == Some(&query);
            found.insert((!exact, path.len(), name, what(word)), ());
        }
    }
    found.into_keys().map(|(_, _, name, what)| (name, what)).collect()
}

/// How a mod writes the operation the kit calls `op`: `party.addMembers(troopId, number)`.
pub fn said(atlas: &Atlas, op: &str) -> Option<String> {
    Words::new(atlas).all().find(|word| word.op == op).map(written)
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
