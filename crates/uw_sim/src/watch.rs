//! What a test of a whole module wants to know while it runs: which scripts ran, and which operations were given
//! a party, troop or other record that is not there (the game writes `SCRIPT ERROR ... Invalid Party ID` for it).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use crate::known::Known;
use crate::ready::Op;

/// What an operand has to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// A party that is there now.
    Party,
    /// A record of a table: what it is called, and how many there are.
    Record(&'static str, i64),
}

#[derive(Debug, Default)]
pub struct Watch {
    /// Operation -> which operands have to be what.
    operands: Vec<Vec<(usize, Wanted)>>,
    /// The same for operations the simulator has no code for.
    others: HashMap<String, Vec<(usize, Wanted)>>,
    ran: Mutex<BTreeSet<String>>,
}

/// What an operand's name in the kit's signature means, and the table it is from.
const RECORDS: &[(&str, &str, &str)] = &[
    ("troop_id", "troop", "troops"),
    ("faction_id", "faction", "factions"),
    ("quest_id", "quest", "quests"),
    ("item_id", "item", "items"),
    ("item_kind_id", "item", "items"),
    ("scene_id", "scene", "scenes"),
    ("party_template_id", "party template", "party_templates"),
    ("mission_template_id", "mission", "mission_templates"),
    ("presentation_id", "screen", "presentations"),
    ("menu_id", "menu", "menus"),
];

impl Watch {
    /// `signatures`: operation and what the kit writes for it, `(party_get_slot,<destination>,<party_id>,<slot_no>)`.
    /// An operation that only asks whether something is there may be given anything.
    pub fn new<'a>(signatures: impl Iterator<Item = (&'a str, &'a str)>, counts: &BTreeMap<String, usize>) -> Watch {
        let mut operands = vec![Vec::new(); Known::COUNT];
        let mut others = HashMap::new();
        for (op, signature) in signatures.filter(|(op, _)| !op.ends_with("_is_active")) {
            let Some(inside) = signature.split_once('(').and_then(|(_, rest)| rest.split_once(')')).map(|(inside, _)| inside) else { continue };
            let wanted = inside.split(',').skip(1).enumerate().filter_map(|(index, name)| {
                let name = name.trim().strip_prefix('<')?.strip_suffix('>')?;
                if name == "party_id" {
                    return Some((index, Wanted::Party));
                }
                let (_, said, table) = RECORDS.iter().find(|(known, ..)| *known == name)?;
                Some((index, Wanted::Record(said, *counts.get(*table)? as i64)))
            });
            let wanted: Vec<_> = wanted.collect();
            match Known::of(op) {
                _ if wanted.is_empty() => {}
                Known::Other => drop(others.insert(op.to_owned(), wanted)),
                known => operands[known as usize] = wanted,
            }
        }
        Watch { operands, others, ran: Mutex::default() }
    }

    pub(crate) fn wants(&self, op: &Op) -> &[(usize, Wanted)] {
        let known = self.operands.get(op.known as usize);
        known.or_else(|| self.others.get(&op.name)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn runs(&self, script: &str) {
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        if !ran.contains(script) {
            ran.insert(script.to_owned());
        }
    }

    /// Every script that ran, as `script_<name>`.
    pub fn ran(&self) -> BTreeSet<String> {
        self.ran.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether a script ran, by its name with `script_`.
    pub fn has_run(&self, script: &str) -> bool {
        self.ran.lock().unwrap_or_else(PoisonError::into_inner).contains(script)
    }
}

/// Whether `parties` has `party`. They are in the order of their numbers most of the time, so it is mostly found at
/// its number or by halving; only one that is not there costs a look at them all.
pub(crate) fn holds(parties: &[i64], party: i64) -> bool {
    usize::try_from(party).is_ok_and(|at| parties.get(at) == Some(&party)) || parties.binary_search(&party).is_ok() || parties.contains(&party)
}

impl Wanted {
    /// What is wrong with `value` here, if anything is.
    pub(crate) fn wrong(&self, value: i64, parties: &[i64]) -> Option<String> {
        let (said, there) = match self {
            Wanted::Party => ("party", holds(parties, value)),
            Wanted::Record(said, count) => (*said, (0..*count).contains(&value)),
        };
        match (there, value < 0) {
            (true, _) => None,
            (_, true) => Some(format!("no {said} at all ({value})")),
            _ => Some(format!("a {said} that is not there")),
        }
    }
}
