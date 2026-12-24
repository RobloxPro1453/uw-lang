//! The words Native code is written with: which `object.word` stands for which kit operation.
//!
//! Everything but the short [`EXTRA`] list comes from the kit vocabulary the rest of the language uses
//! (`kit_properties`, `slots.json`), so a word means the same in a Native file and in a mod's own code.

use std::collections::{BTreeMap, HashMap, HashSet};

use uw_atlas::Atlas;

use crate::lower::kit::{kit_ops, kit_properties};
use crate::lower::singular;

/// How a word is used: read into a place, written, tested, or run as a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Get,
    Set,
    Test,
    Run,
}

/// What stands in one operand of the operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Dest,
    Object,
    Value,
    /// A call argument, with the kit's name for it.
    Given(String),
}

#[derive(Debug, Clone)]
pub struct Word {
    /// `party`, `troop`, … for an object's word; `math`, `game`, … when no object stands before the dot.
    pub subject: String,
    pub word: String,
    pub role: Role,
    pub op: String,
    pub parts: Vec<Part>,
}

impl Word {
    pub fn has_object(&self) -> bool {
        self.parts.contains(&Part::Object)
    }
    pub fn given(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|part| match part {
            Part::Given(name) => Some(name.as_str()),
            _ => None,
        })
    }
}

/// Operations whose kit word does not read as a property of the thing it belongs to (the kit files
/// `store_faction_of_party` under `faction`), and the text registers' readers: `s5 = town.name`.
/// `d` is the place read into, `o` the object, anything else a call argument.
const EXTRA: &[(&str, &str, Role, &str, &str)] = &[
    ("party", "faction", Role::Get, "store_faction_of_party", "d o"),
    ("troop", "faction", Role::Get, "store_troop_faction", "d o"),
    ("troop", "name", Role::Get, "str_store_troop_name", "d o"),
    ("troop", "name_plural", Role::Get, "str_store_troop_name_plural", "d o"),
    ("troop", "name_by_count", Role::Get, "str_store_troop_name_by_count", "d o count"),
    ("troop", "name_link", Role::Get, "str_store_troop_name_link", "d o"),
    ("party", "name", Role::Get, "str_store_party_name", "d o"),
    ("party", "name_link", Role::Get, "str_store_party_name_link", "d o"),
    ("faction", "name", Role::Get, "str_store_faction_name", "d o"),
    ("faction", "name_link", Role::Get, "str_store_faction_name_link", "d o"),
    ("quest", "name", Role::Get, "str_store_quest_name", "d o"),
    ("quest", "name_link", Role::Get, "str_store_quest_name_link", "d o"),
    ("item", "name", Role::Get, "str_store_item_name", "d o"),
    ("item", "name_plural", Role::Get, "str_store_item_name_plural", "d o"),
    ("item", "name_by_count", Role::Get, "str_store_item_name_by_count", "d o count"),
    ("info_page", "name", Role::Get, "str_store_info_page_name", "d o"),
    ("info_page", "name_link", Role::Get, "str_store_info_page_name_link", "d o"),
    ("agent", "name", Role::Get, "str_store_agent_name", "d o"),
    ("player", "name", Role::Get, "str_store_player_username", "d o"),
    ("troop", "class_name", Role::Get, "str_store_class_name", "d o"),
    ("party", "distance_to", Role::Get, "store_distance_to_party_from_party", "d o party"),
    ("faction", "relation", Role::Get, "store_relation", "d o faction"),
    ("troop", "level", Role::Get, "store_character_level", "d o"),
    ("troop", "attribute_level", Role::Get, "store_attribute_level", "d o attribute"),
    ("troop", "proficiency_level", Role::Get, "store_proficiency_level", "d o proficiency"),
    ("troop", "skill_level", Role::Get, "store_skill_level", "d skill o"),
    ("party", "ai_behavior", Role::Get, "get_party_ai_behavior", "d o"),
    ("party", "ai_object", Role::Get, "get_party_ai_object", "d o"),
    ("pos", "x", Role::Get, "position_get_x", "d o"),
    ("pos", "y", Role::Get, "position_get_y", "d o"),
    ("pos", "z", Role::Get, "position_get_z", "d o"),
    ("pos", "scale_x", Role::Get, "position_get_scale_x", "d o"),
    ("pos", "scale_y", Role::Get, "position_get_scale_y", "d o"),
    ("pos", "scale_z", Role::Get, "position_get_scale_z", "d o"),
    ("pos", "distance_to_terrain", Role::Get, "position_get_distance_to_terrain", "d o"),
    ("party", "size", Role::Get, "store_party_size", "d o"),
    ("party", "size_without_prisoners", Role::Get, "store_party_size_wo_prisoners", "d o"),
    ("math", "sqrt", Role::Get, "store_sqrt", "d value"),
    ("troop", "start_map_conversation", Role::Run, "start_map_conversation", "o"),
    ("pos", "distance_to", Role::Get, "get_distance_between_positions", "d o position"),
    ("pos", "distance_to_in_meters", Role::Get, "get_distance_between_positions_in_meters", "d o position"),
];

/// The slot spaces the kit has operations for (`<space>_get_slot`).
const SLOT_SPACES: &[&str] =
    &["troop", "party", "party_template", "faction", "scene", "quest", "agent", "team", "player", "item", "scene_prop"];

#[derive(serde::Deserialize)]
struct SlotRow {
    easy: String,
    native: String,
    value: i64,
    family: String,
}

pub struct Words {
    /// word -> everything it can mean
    by_word: HashMap<String, Vec<Word>>,
    /// operation -> its words, the best first
    by_op: HashMap<String, Vec<Word>>,
    /// operation -> the kit's parameter names
    pub params: HashMap<String, Vec<String>>,
    /// (space, short slot word) -> slot constant; absent when the short word means two slots
    slot_by_word: HashMap<(String, String), String>,
    /// slot constant -> (space, short word when it is unambiguous)
    slots: HashMap<String, (String, Option<String>)>,
    /// `town` -> the table it names (`party.town_1`)
    pub heads: BTreeMap<String, String>,
    subjects: HashSet<String>,
}

impl Words {
    pub fn new(atlas: &Atlas) -> Words {
        let ops = kit_ops();
        let mut out = Words {
            by_word: HashMap::new(),
            by_op: HashMap::new(),
            params: ops.iter().map(|op| (op.native.clone(), op.params.clone())).collect(),
            slot_by_word: HashMap::new(),
            slots: HashMap::new(),
            heads: BTreeMap::new(),
            subjects: HashSet::new(),
        };
        for (subject, word, role, op, shape) in EXTRA {
            if atlas.op(op).is_none() {
                continue;
            }
            let parts = shape
                .split(' ')
                .map(|part| match part {
                    "d" => Part::Dest,
                    "o" => Part::Object,
                    other => Part::Given(other.to_owned()),
                })
                .collect();
            out.add(Word {
                subject: (*subject).to_owned(),
                word: (*word).to_owned(),
                role: *role,
                op: (*op).to_owned(),
                parts,
            });
        }
        for prop in kit_properties(&ops) {
            let Some((subject, word)) = prop.path.split('(').next().and_then(|path| path.rsplit_once('.')) else {
                continue;
            };
            for (role, steps) in
                [(Role::Get, &prop.get), (Role::Set, &prop.set), (Role::Test, &prop.cond), (Role::Run, &prop.run)]
            {
                let [step] = steps.as_slice() else { continue };
                let parts: Option<Vec<Part>> = step
                    .args
                    .iter()
                    .map(|arg| {
                        let name = arg.strip_prefix('{')?.strip_suffix('}')?;
                        Some(match name {
                            "dest" => Part::Dest,
                            "object" => Part::Object,
                            "value" if role == Role::Set => Part::Value,
                            other => Part::Given(other.to_owned()),
                        })
                    })
                    .collect();
                let Some(parts) = parts else { continue };
                // `pos.x(pos1, 70)` has its object among the arguments: `pos1.x = 70` is the same operation
                if let Some((role, parts)) = own_object(subject, role, &step.op, &parts) {
                    out.add(Word { subject: subject.to_owned(), word: word.to_owned(), role, op: step.op.clone(), parts });
                }
                out.add(Word {
                    subject: subject.to_owned(),
                    word: word.to_owned(),
                    role,
                    op: step.op.clone(),
                    parts,
                });
            }
        }
        for (table, rows) in &atlas.tables {
            if rows.ref_tag.is_some() {
                out.heads.insert(singular(table), table.clone());
            }
        }
        out.read_slots(atlas);
        out
    }

    fn add(&mut self, word: Word) {
        self.subjects.insert(word.subject.clone());
        self.by_word.entry(word.word.clone()).or_default().push(word.clone());
        self.by_op.entry(word.op.clone()).or_default().push(word);
    }

    fn read_slots(&mut self, atlas: &Atlas) {
        let rows: Vec<SlotRow> =
            serde_json::from_str(include_str!("../../../../kit-meta/easy/slots.json")).unwrap_or_default();
        let families = crate::lower::CoreData::slot_families_from_toml(
            include_str!("../../../../kit-meta/slot_bases.toml"),
            "kit-meta/slot_bases.toml",
        )
        .unwrap_or_default();
        let space_of = |family: &str| -> Option<String> {
            families
                .iter()
                .find(|(space, members)| *space == family || members.iter().any(|m| m == family))
                .map(|(space, _)| space.clone())
                .or_else(|| SLOT_SPACES.contains(&family).then(|| family.to_owned()))
        };
        let mut short: HashMap<(String, String), Vec<(String, i64)>> = HashMap::new();
        for row in &rows {
            if atlas.constant(&row.native).and_then(|c| c.value.as_i64()) != Some(row.value) {
                continue;
            }
            let Some(space) = space_of(&row.family) else { continue };
            let Some((_, tail)) = row.easy.split_once('.') else { continue };
            self.slots.insert(row.native.clone(), (space.clone(), None));
            if tail.starts_with(|c: char| c.is_ascii_alphabetic()) {
                short.entry((space, tail.to_owned())).or_default().push((row.native.clone(), row.value));
            }
        }
        for ((space, tail), natives) in short {
            // One word for two slot numbers says nothing; those keep the constant's full name. A word the
            // object already has (`party.faction`) stays the object's.
            let taken = self.by_word.get(&tail).is_some_and(|words| words.iter().any(|w| w.has_object() && w.subject == space));
            // `slot_center_npc_volunteer_troop_type` and `slot_center_mercenary_troop_type` are one number; the
            // word is the one that is spelled like it.
            let spelled: Vec<&(String, i64)> = natives.iter().filter(|(native, _)| native.ends_with(&format!("_{tail}"))).collect();
            let native = match (natives.as_slice(), spelled.as_slice()) {
                ([(native, _)], _) | (_, [(native, _)]) => native,
                _ => continue,
            };
            if taken {
                continue;
            }
            if let Some(slot) = self.slots.get_mut(native) {
                slot.1 = Some(tail.clone());
            }
            self.slot_by_word.insert((space, tail), native.clone());
        }
    }

    /// The words that write `op`, the best first.
    pub fn of_op(&self, op: &str) -> &[Word] {
        self.by_op.get(op).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The word after a dot for a slot constant: its short name, or the constant itself.
    pub fn slot_word<'a>(&'a self, native: &'a str) -> &'a str {
        self.slots.get(native).and_then(|(_, short)| short.as_deref()).unwrap_or(native)
    }

    /// `object.word` as a slot: `(space, slot constant)`.
    pub fn slot(&self, kind: Option<&str>, word: &str) -> Option<(String, String)> {
        let space = kind.map(slot_space);
        if let Some((home, _)) = self.slots.get(word) {
            // a slot constant names its own space; a known object wins over it (the kit shares numbers)
            return Some((space.filter(|s| SLOT_SPACES.contains(s)).unwrap_or(home).to_owned(), word.to_owned()));
        }
        if let Some(space) = space {
            if let Some(native) = self.slot_by_word.get(&(space.to_owned(), word.to_owned())) {
                return Some((space.to_owned(), native.clone()));
            }
        }
        let mut found = SLOT_SPACES
            .iter()
            .filter_map(|space| Some((*space, self.slot_by_word.get(&((*space).to_owned(), word.to_owned()))?)));
        let first = found.next()?;
        found.next().is_none().then(|| (first.0.to_owned(), first.1.clone()))
    }

    /// `object.word` / `object.word(a, b)` as an operation. Without a known kind the word must mean one
    /// operation only. `None`: nothing is called so ([`Words::no_such`] says it).
    pub fn object_word(&self, kind: Option<&str>, word: &str, role: Role, given: usize) -> Result<&Word, Option<String>> {
        let fits: Vec<&Word> = self
            .by_word
            .get(word)
            .into_iter()
            .flatten()
            .filter(|w| w.role == role && w.has_object() && w.word != "slot" && fits_count(w, given))
            .collect();
        let exact = |w: &&&Word| w.given().count() == given;
        // the thing's own word first, even with a value left out: `scene.x.jump()` is never a menu's `jump`
        if let Some(kind) = kind {
            let own: Vec<&Word> = fits.iter().copied().filter(|w| w.subject == kind).collect();
            if let Some(found) = own.iter().find(exact).or(own.first()) {
                return Ok(found);
            }
        }
        let fits: Vec<&Word> = match fits.iter().any(|w| exact(&w)) {
            true => fits.iter().filter(exact).copied().collect(),
            false => fits,
        };
        match fits.as_slice() {
            [] => Err(None),
            [first, rest @ ..] if rest.iter().all(|w| w.op == first.op) => Ok(first),
            many => {
                let mut kinds: Vec<&str> = many.iter().map(|w| w.subject.as_str()).collect();
                kinds.sort_unstable();
                kinds.dedup();
                let word = crate::pascal::camel(word, false);
                let said: Vec<String> = kinds.iter().map(|kind| format!("`{}(…).{word}`", crate::pascal::camel(kind, false))).collect();
                Err(Some(match kind {
                    Some(kind) => format!("a {} has no `.{word}` of its own; there is {}", crate::pascal::camel(kind, false), said.join(" and ")),
                    None => format!("say whose `.{word}` this is: {}", said.join(" or ")),
                }))
            }
        }
    }

    /// The kinds that have an action of this name, when it is not the same for all: `.jump` of a menu and of a scene.
    pub fn whose(&self, word: &str) -> Vec<&str> {
        let fits: Vec<&Word> = self.by_word.get(word).into_iter().flatten().filter(|w| w.role == Role::Run && w.has_object()).collect();
        let mut kinds: Vec<&str> = fits.iter().map(|w| w.subject.as_str()).collect();
        kinds.sort_unstable();
        kinds.dedup();
        if fits.windows(2).all(|two| two[0].op == two[1].op) { Vec::new() } else { kinds }
    }

    /// Nothing is called `.word`: what comes near it, or everything there is when that is little.
    pub fn no_such(&self, kind: Option<&str>, word: &str) -> String {
        let own = |found: &&Word| found.has_object() && found.word != "slot" && kind.is_none_or(|kind| kind == found.subject);
        let words: BTreeMap<&str, bool> = self.all().filter(own).map(|found| (found.word.as_str(), found.given().next().is_some())).collect();
        let slots: HashSet<&str> = self.slot_words(kind).map(|(slot, _)| slot).collect();
        let mut near = uw_atlas::near::near(word, words.keys().copied().chain(slots.iter().copied()));
        if near.is_empty() && kind.is_some() && slots.is_empty() && words.len() <= 8 {
            near = words.keys().copied().collect();
        }
        let camel = |name: &str| crate::pascal::camel(name, false);
        let shown = camel(word);
        let whose = kind.map_or("nothing here is called".to_owned(), |kind| format!("`{}` has no", camel(kind)));
        if near.first() == Some(&word) {
            let whose = camel(kind.unwrap_or("thing"));
            let asked = self.all().any(|found| found.word == word && found.role == Role::Get && kind.is_none_or(|kind| kind == found.subject));
            return match asked {
                true => format!("`.{shown}` of a `{whose}` can be read, but the game has no way to set it"),
                false => format!("`.{shown}` of a `{whose}` can be given a value, but the game has no way to read it"),
            };
        }
        let said: Vec<String> = near.iter().map(|name| format!("`.{}{}`", camel(name), if words.get(name) == Some(&true) { "(…)" } else { "" })).collect();
        match said.is_empty() {
            true => format!("{whose} `.{shown}`"),
            false => format!("{whose} `.{shown}`; there is {}", said.join(", ")),
        }
    }

    /// `math.random_in_range(…)`, `game.current_hours`: a word with no object before the dot.
    pub fn plain_word(&self, subject: &str, word: &str, role: Role, given: usize) -> Option<&Word> {
        let mut fits = self.by_word.get(word)?.iter().filter(|w| w.subject == subject && w.role == role && !w.has_object() && fits_count(w, given));
        let first = fits.next()?;
        Some(std::iter::once(first).chain(fits).find(|w| w.given().count() == given).unwrap_or(first))
    }

    /// The words `subject` has with no object before the dot (`game.background_mesh`).
    pub fn plain_words<'s>(&'s self, subject: &'s str) -> impl Iterator<Item = &'s str> {
        self.by_word.values().flatten().filter(move |word| word.subject == subject && !word.has_object()).map(|word| word.word.as_str())
    }

    /// Every word there is, for an editor to offer.
    pub fn all(&self) -> impl Iterator<Item = &Word> {
        self.by_word.values().flatten()
    }

    /// Every name that starts a path.
    pub fn all_heads(&self) -> impl Iterator<Item = &str> {
        self.heads.keys().map(String::as_str).chain(self.subjects.iter().map(String::as_str))
    }

    /// The slot words of an object of `kind` (of any, when it is not known) and whose they are.
    pub fn slot_words<'s>(&'s self, kind: Option<&'s str>) -> impl Iterator<Item = (&'s str, &'s str)> {
        let space = kind.map(slot_space);
        self.slots.iter().filter(move |(_, (home, _))| space.is_none_or(|space| space == home)).map(|(native, (home, short))| (short.as_deref().unwrap_or(native), home.as_str()))
    }

    /// What an object with slots of `space` is called before a dot.
    pub fn subject_of_space<'s>(&self, space: &'s str) -> &'s str {
        if space == "scene_prop" { "prop" } else { space }
    }

    /// True for a name a local may not take: it already starts a path (`party.…`, `math.…`).
    pub fn is_head(&self, name: &str) -> bool {
        self.heads.contains_key(name) || self.subjects.contains(name) || super::read::is_called(name)
    }
}

/// What a variable told to be a `town` is: a party.
pub fn type_meant(word: &str) -> &str {
    match word {
        "town" | "castle" | "village" | "center" => "party",
        "king" | "lord" | "lady" | "companion" => "troop",
        "kingdom" | "culture" => "faction",
        "scene_prop" => "prop",
        "position" => "pos",
        word => head_meant(word),
    }
}

/// `mission.lead_charge` is a `mission_template` of the kit.
pub fn head_meant(head: &str) -> &str {
    if head == "mission" { "mission_template" } else { head }
}

/// What a kind of thing is called before a dot.
pub fn head_said(head: &str) -> &str {
    if head == "mission_template" { "mission" } else { head }
}

/// The same word with its first argument before the dot, when that is the thing the word belongs to.
fn own_object(subject: &str, role: Role, op: &str, parts: &[Part]) -> Option<(Role, Vec<Part>)> {
    if parts.contains(&Part::Object) {
        return None;
    }
    let at = parts.iter().position(|part| matches!(part, Part::Given(_)))?;
    let Part::Given(name) = &parts[at] else { return None };
    let own = match subject {
        "pos" => name.contains("pos"),
        "prop" => name.contains("instance") || name.starts_with("scene_prop"),
        "player" => name.starts_with("player"),
        _ => false,
    };
    if !own || parts[..at].iter().any(|part| *part != Part::Dest) {
        return None;
    }
    let mut parts = parts.to_vec();
    parts[at] = Part::Object;
    let sets = role == Role::Run && op.contains("_set_") && parts.len() == 2;
    if sets {
        parts[1] = Part::Value;
    }
    Some((if sets { Role::Set } else { role }, parts))
}

/// Does a call with `given` values fit the word? Something to do may leave its last values out: the kit has
/// operations with optional ones (`display_message`'s colour) and says so only in a comment.
fn fits_count(word: &Word, given: usize) -> bool {
    let takes = word.given().count();
    let optional = matches!(word.role, Role::Run | Role::Test)
        && word.parts.iter().skip_while(|part| !matches!(part, Part::Given(_))).all(|part| matches!(part, Part::Given(_)));
    given == takes || optional && given < takes
}

pub(super) fn space_of_kind(kind: &str) -> Option<&str> {
    Some(slot_space(kind)).filter(|space| SLOT_SPACES.contains(space))
}

/// The slot space of an object of `kind`.
fn slot_space(kind: &str) -> &str {
    match kind {
        "prop" | "prop_instance" | "instance" => "scene_prop",
        other => other,
    }
}

/// What a variable holds, read off its name (`g_talk_troop` is a troop, `cur_center` a party). Only a
/// hint: it chooses between the meanings of one word, and an unclear one is an error, never a guess.
pub fn kind_of_name(name: &str) -> Option<&'static str> {
    let word = name
        .trim_end_matches(crate::pascal::names::OWN)
        .split('_')
        .rev()
        .map(|part| part.trim_end_matches(|c: char| c.is_ascii_digit()))
        .find(|part| !part.is_empty() && !matches!(*part, "no" | "id"))?;
    if word == "template" {
        return Some("party_template");
    }
    Some(match word {
        "troop" | "lord" | "lady" | "king" | "leader" | "npc" | "companion" | "hero" | "merchant" | "lover" | "giver" => "troop",
        "party" | "center" | "town" | "castle" | "village" | "caravan" | "encountered" => "party",
        "faction" | "kingdom" => "faction",
        "agent" | "horse" => "agent",
        "quest" => "quest",
        "item" => "item",
        "instance" => "prop",
        "player" => "player",
        "scene" => "scene",
        "menu" => "menu",
        "team" => "team",
        _ => return None,
    })
}
