//! The engine's own words.
//!
//! The core language does not invent engine vocabulary: every property it knows about the engine comes from
//! `kit-meta/easy/ops.json`, the easy names generated from the kit's `header_operations.py` (D0: 1060/1060
//! named). This module turns the entries whose parameter list has a plain shape into [`Property`] entries,
//! the same data the hand-made `kit-meta/core/properties.toml` holds; the lowering cannot tell them apart.
//!
//! Shapes taken (anything else is left out until the language has a construct for it):
//! - `property_get (destination, <subject>_id)` → `agent.horse` reads into `{dest}` from `{object}`;
//! - `property_get (destination)` → `mission.timer_c_msec` (no object: the subject is the whole game);
//! - `property_get (position_no, <subject>_id)` → a position value (`agent.speed`, `agent.position`);
//! - `property_set (<subject>_id, value | string…)` and `property_set (value)`;
//! - `condition (<subject>_id)` → `agent.is_alive`;
//! - `method`/`function (<subject>_id, params…)` → an action on a thing: `scene.town_6_center.jump(0)`;
//! - `method`/`function (params…)` → an action of the whole game: `screen.mission()`, `display.message("hi")`.
//!
//! A setter or action parameter that names a thing (`troop_id`, `mission_template_id`) takes the engine's id
//! as it is (`troop.player`, `mission_template.town_center`); a position parameter is not taken yet.
//!
//! Numbers: the engine counts whole units, the language thousandths, so a kit value is `unit = "int"`
//! (× 1000 when read, ÷ 1000 when written); a string parameter is `unit = "text"`.

use serde::Deserialize;

use super::{Property, Step};

/// The generated easy vocabulary as committed (`uw easy` writes it).
pub const OPS_PATH: &str = "kit-meta/easy/ops.json";
const OPS_JSON: &str = include_str!("../../../../kit-meta/easy/ops.json");

#[derive(Debug, Deserialize)]
struct OpsFile {
    ops: Vec<KitOp>,
}

/// One entry of `ops.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct KitOp {
    /// Easy name (`agent.hit_points`): `<subject>.<name>`.
    pub easy: String,
    /// The Native operation (`agent_set_hit_points`).
    pub native: String,
    /// `property_get`, `property_set`, `condition`, `method`, `function`, `text`, `flow`.
    pub kind: String,
    /// The object kind the operation works on (`agent`, `troop`, `mission`, …).
    pub subject: String,
    /// Parameter names from the kit's comment (`destination`, `agent_id`, `value`, …); empty when the kit
    /// documents the operation in a form the generator could not read.
    #[serde(default)]
    pub params: Vec<String>,
    /// The kit's comment; a parameter written `[name]` there is optional (the engine defaults it to 0).
    #[serde(default)]
    pub doc: String,
}

/// The kit's constants by their easy names (`ca.strength` → `ca_strength`), as `uw easy` writes them.
pub const CONSTANTS_PATH: &str = "kit-meta/easy/constants.json";
const CONSTANTS_JSON: &str = include_str!("../../../../kit-meta/easy/constants.json");

#[derive(Debug, Deserialize)]
struct KitConstant {
    easy: String,
    native: String,
}

fn constant_list() -> Vec<KitConstant> {
    serde_json::from_str::<Vec<KitConstant>>(CONSTANTS_JSON).unwrap_or_default()
}

/// The Native name of a kit constant written by its easy name (`ca.strength` → `ca_strength`).
pub fn kit_constant(easy: &str) -> Option<&'static str> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| constant_list().into_iter().map(|c| (c.easy, c.native)).collect())
        .get(easy)
        .map(String::as_str)
}

const SLOTS_JSON: &str = include_str!("../../../../kit-meta/easy/slots.json");

/// The Native slot constant for a bare slot tail (`lord` on a party) searched over the slot
/// families that share the object's slot space (`town.lord` → `slot_town_lord`, from
/// `[families]` in kit-meta/slot_bases.toml): a party's slots are the town/center/village/
/// castle/cattle/production families' constants as much as the party family's own, and a
/// troop's are the lady/lord families' too. `None` when no family in the space carries the
/// tail, or two families carry it as different constants (an ambiguous spelling reads as no
/// slot at all, never as a guess).
pub fn kit_slot_in_families(tail: &str, families: &[String]) -> Option<&'static str> {
    let mut found: Option<&'static str> = None;
    for family in families {
        if let Some(native) = kit_slot(&format!("{family}.{tail}")) {
            if found.is_some_and(|known| known != native) {
                return None;
            }
            found = Some(native);
        }
    }
    found
}

/// The unique `(slot_space, native_slot_constant)` across all slot spaces when `tail` names a
/// slot that belongs to only one slot space (`renown` → `("troop", "slot_troop_renown")`,
/// `lord` → `("party", "slot_town_lord")`). Returns `None` when `tail` is unknown or shared by
/// more than one slot space so an untyped object (`global.g_talk_troop.renown`) never guesses.
pub fn kit_slot_unique_space(
    tail: &str,
    spaces: &std::collections::BTreeMap<String, Vec<String>>,
) -> Option<(String, &'static str)> {
    let mut found: Option<(String, &'static str)> = None;
    for (space, families) in spaces {
        let native = kit_slot(&format!("{space}.{tail}"))
            .or_else(|| kit_slot_in_families(tail, families));
        if let Some(native) = native {
            if let Some((prev_space, prev_native)) = &found {
                if prev_space != space || *prev_native != native {
                    return None;
                }
            } else {
                found = Some((space.clone(), native));
            }
        }
    }
    found
}

/// The Native slot constant of a kit slot written by its easy name (`troop.occupation` → `slot_troop_occupation`,
/// kit-meta/easy/slots.json).
pub fn kit_slot(easy: &str) -> Option<&'static str> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        serde_json::from_str::<Vec<KitConstant>>(SLOTS_JSON).unwrap_or_default().into_iter().map(|c| (c.easy, c.native)).collect()
    })
    .get(easy)
    .map(String::as_str)
}

/// The other way: Native constant → easy name (`ca_strength` → `ca.strength`), for the read-only view.
pub fn kit_constant_names() -> std::collections::HashMap<String, String> {
    constant_list().into_iter().map(|c| (c.native, c.easy)).collect()
}

/// Every operation of the committed easy vocabulary, with its parameter names repaired (F9).
pub fn kit_ops() -> Vec<KitOp> {
    let mut ops = serde_json::from_str::<OpsFile>(OPS_JSON).map(|file| file.ops).unwrap_or_default();
    for op in &mut ops {
        op.params = repair_params(op);
    }
    ops
}

/// True for a parameter name the kit could have written as one name (`party_id`,
/// `duration-in-1/1000-seconds`): a non-empty identifier of letters, digits, `_`, `-` or `/`
/// starting with a letter or `_`. Anything else (`party_id to attach to`,
/// `side (0:players side`, `1 = exchange_leader`, `0][0`) is the generator mistaking the kit's
/// explanatory comment for a parameter name.
fn is_clean_param(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '/')
}

/// The parameter descriptors of an operation's kit comment: the `<...>` and `[...]` groups of its
/// invocation, in order (`(party_attach_to_party, <party_id>, <party_id to attach to>),` gives
/// `party_id` and `party_id to attach to`). Empty when the comment is prose, not an invocation.
fn doc_descriptors(doc: &str) -> Vec<String> {
    let head = doc.trim_start();
    if !head.starts_with('(') {
        return Vec::new();
    }
    // The invocation ends at its closing `),`; descriptors may hold their own parentheses.
    let segment = match head.find("),") {
        Some(end) => &head[..end],
        None => head,
    };
    let mut out = Vec::new();
    let mut chars = segment.char_indices();
    while let Some((_, ch)) = chars.next() {
        let closer = match ch {
            '<' => '>',
            '[' => ']',
            _ => continue,
        };
        let mut text = String::new();
        let mut closed = false;
        for (_, inner) in chars.by_ref() {
            if inner == closer {
                closed = true;
                break;
            }
            text.push(inner);
        }
        if !closed {
            return Vec::new();
        }
        out.push(text);
    }
    out
}

/// One descriptor as a parameter name, from the descriptor's own words only (never invented):
/// the part after `=` when the kit writes the meanings (`0,1 = exchange_leader` →
/// `exchange_leader`), cut at a descriptive `(` (`side (0:players side` → `side`,
/// `relative health (0-100)` → `relative_health`, `speed_limit(kilometers/hour)` →
/// `speed_limit`), remaining words joined with `_` (`party_id to attach to` →
/// `party_id_to_attach_to`). `None` when no identifier comes out (`[0][0]` matrix indexes).
fn descriptor_name(descriptor: &str) -> Option<String> {
    let text = descriptor.split_once('=').map_or(descriptor, |(_, after)| after).trim();
    let head = text.split('(').next().unwrap_or(text);
    let mut name = String::new();
    for word in head.split_whitespace() {
        let word: String = word.chars().filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '/')).collect();
        if word.is_empty() {
            continue;
        }
        if !name.is_empty() {
            name.push('_');
        }
        name.push_str(&word);
    }
    is_clean_param(&name).then_some(name)
}

/// The operation's parameters with generator damage undone (F9): when a committed parameter name
/// is not a clean kit name, re-read the names from the operation's own kit comment in `ops.json`
/// (`doc`), descriptor by descriptor. Clean lists pass through untouched, and a comment that
/// yields no clean names keeps the committed list (the operation stays visibly unreachable
/// instead of gaining invented names).
fn repair_params(op: &KitOp) -> Vec<String> {
    if op.params.iter().all(|param| is_clean_param(param)) {
        return op.params.clone();
    }
    let descriptors = doc_descriptors(&op.doc);
    if descriptors.is_empty() || !op.doc.contains(&op.native) {
        return op.params.clone();
    }
    let Some(repaired) = descriptors.iter().map(|d| descriptor_name(d)).collect::<Option<Vec<_>>>() else {
        return op.params.clone();
    };
    repaired
}

/// Bare nouns that name an engine object directly without `_id` / `_no`.
const BARE_OBJECTS: &[&str] = &[
    "agent", "troop", "party", "party_template", "faction", "item", "quest", "scene", "menu",
    "skill", "sound", "mesh", "presentation", "player", "team", "overlay", "prop_instance",
    "scene_prop", "tableau", "anim", "mission_template", "track", "map_icon",
];

fn base_param(name: &str) -> &str {
    match name.split_once("__dup") {
        Some((stem, _)) => stem,
        None => name,
    }
}

/// True for a parameter that names the object the operation works on (`agent_id`, `troop_no`).
fn is_object_param(raw: &str) -> bool {
    let name = base_param(raw);
    BARE_OBJECTS.contains(&name)
        || ((name.ends_with("_id") || name.ends_with("_no"))
            && !is_position_param(name)
            && !is_text_param(name)
            && name != "slot_no")
}

fn is_text_param(raw: &str) -> bool {
    base_param(raw).starts_with("string")
}

fn is_position_param(raw: &str) -> bool {
    let name = base_param(raw);
    name == "pos"
        // `position_x` / `position_y` (tutorial_message_set_position) are screen
        // coordinates, not places: every other position-prefixed parameter in the
        // vocabulary is a position register number or a position value.
        || name == "position"
        || name.starts_with("position_no")
        || name.starts_with("position_register")
        || name == "position_max"
        || name == "position_min"
        || name.starts_with("pos_")
        || name.ends_with("_position_no")
        // `add_missile`'s `starting_position` is the one parameter in the vocabulary
        // spelled with the suffix alone (anlam tur: pos); without this its written
        // position argument was refused as a number. `cast_ray`'s two position
        // registers are the only other infix spellings in the vocabulary.
        || name.ends_with("_position")
        || name.ends_with("_position_register")
}

fn is_fixed_param(raw: &str) -> bool {
    base_param(raw).ends_with("_fixed_point")
}

fn is_color_param(raw: &str) -> bool {
    let name = base_param(raw);
    name == "color" || name.ends_with("_color")
}

/// How a value goes into a kit parameter: `id` (a thing's reference or raw RGB color, as it is), `text`,
/// `fixed`, or `int` (whole units).
pub fn param_unit(name: &str) -> &'static str {
    if is_position_param(name) {
        "position" // written `(x, y)` or `(x, y, z)`: the compiler fills one of its position registers
    } else if is_text_param(name) {
        "text"
    } else if is_fixed_param(name) {
        "fixed"
    } else if is_object_param(name) || is_color_param(name) {
        "id"
    } else {
        "int"
    }
}

/// The unit of a setter's value: a thing's id or color goes in as it is (no unit), a text, or whole units.
fn value_unit(name: &str) -> Option<String> {
    match param_unit(name) {
        "id" | "fixed" => None,
        unit => Some(unit.to_owned()),
    }
}

/// True when the parameter is the thing the operation works on: an object parameter of the subject's kind
/// (`scene_id` of `scene.jump`), an alias the easy vocabulary uses (`overlay_id` for `ui`, `center_*` for
/// `party`, `prop_instance_*` / `scene_prop_instance*` for `prop`), or confirmed by `kit-meta/anlam` when the
/// kit's own comment mistyped the parameter name (such as `team_get_slot` writing `<player_id>`).
fn is_subject_param(raw: &str, subject: &str) -> bool {
    // `game` is a namespace with no object identity a written subject could supply:
    // `game_key_id` merely starts with the letters, and treating it as the subject
    // shaped `game.key_clicked` as a field condition on a `game` value that cannot
    // be written. Its operations take the key as an ordinary argument.
    if subject == "game" {
        return false;
    }
    let name = base_param(raw);
    is_object_param(name)
        && (name == subject
            || name.strip_prefix(subject).is_some_and(|rest| rest.starts_with('_'))
            || (subject == "party" && name.starts_with("center_"))
            || (subject == "ui" && (name == "overlay" || name.starts_with("overlay_")))
            || (subject == "prop"
                && (name == "prop_instance"
                    || name.starts_with("prop_instance_")
                    || name.starts_with("scene_prop_instance"))))
}

fn is_subject_param_for(raw: &str, op: &KitOp, meaning_tur: Option<&str>) -> bool {
    if is_subject_param(raw, &op.subject) {
        return true;
    }
    let name = base_param(raw);
    if !is_object_param(name) {
        return false;
    }
    if op.subject == "prop" && op.native.starts_with("prop_instance_") && name == "scene_prop_id" {
        return true;
    }
    meaning_tur.is_some_and(|tur| tur == op.subject)
}

/// Normalizes parameter names into unique identifier placeholders (`duration-in-ms` → `duration_in_ms`,
/// duplicate `value` → `value__dup1`, `value__dup2`); `None` if any parameter is a position register or unusable.
fn clean_params(params: &[&str]) -> Option<Vec<String>> {
    let mut normalized = Vec::with_capacity(params.len());
    for raw in params {
        if raw.is_empty() {
            return None;
        }
        let mut clean = String::with_capacity(raw.len());
        for ch in raw.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                clean.push(ch);
            } else if ch == '-' || ch == '/' {
                clean.push('_');
            } else {
                return None;
            }
        }
        if clean.is_empty() {
            return None;
        }
        normalized.push(clean);
    }
    let mut out = Vec::with_capacity(normalized.len());
    for (i, name) in normalized.iter().enumerate() {
        let total = normalized.iter().filter(|other| *other == name).count();
        if total == 1 {
            out.push(name.clone());
        } else {
            let ord = normalized[..=i].iter().filter(|other| *other == name).count();
            out.push(format!("{name}__dup{ord}"));
        }
    }
    Some(out)
}

fn sig_key(path: &str) -> (&str, Option<usize>) {
    match path.split_once('(') {
        Some((head, inner)) => {
            let inner = inner.trim_end_matches(')').trim();
            let arity = if inner.is_empty() { 0 } else { inner.split(',').count() };
            (head, Some(arity))
        }
        None => (path, None),
    }
}

fn step(op: &str, args: &[&str]) -> Step {
    Step { op: op.to_owned(), args: args.iter().map(|arg| (*arg).to_owned()).collect() }
}

fn empty(path: &str) -> Property {
    Property {
        path: path.to_owned(),
        unit: None,
        set_unit: None,
        get: Vec::new(),
        set: Vec::new(),
        cond: Vec::new(),
        run: Vec::new(),
        aliases: Default::default(),
        vector: false,
        kit: true,
    }
}

/// The properties the kit vocabulary gives, one per easy name (a getter and a setter of the same name
/// share one entry, the first operation of a kind wins). `ops` is usually [`kit_ops`].
pub fn kit_properties(ops: &[KitOp]) -> Vec<Property> {
    let mut out: Vec<Property> = Vec::new();
    // added last, so an operation of the kind itself keeps its word (`troop.x` of a `troop_*` op wins)
    let mut foreign: Vec<Property> = Vec::new();
    let meaning = meaning_map();
    for op in ops {
        let note = meaning.get(&op.native);
        // If a reader's header comment omitted its leading `<destination>` (e.g. `store_repeat_object`,
        // `player_get_value_of_original_items`), recover the kit-verified parameter list from `anlam`.
        let recovered: Vec<String>;
        let all: Vec<&str> = match note {
            Some(note)
                if op.kind == "property_get"
                    && note.params.len() > op.params.len()
                    && note.params.iter().filter(|p| p.yazilir).count() == 1
                    && note.params.iter().any(|p| p.no == 1 && p.yazilir) =>
            {
                let mut sorted: Vec<&MeaningParam> = note.params.iter().collect();
                sorted.sort_by_key(|p| p.no);
                recovered = sorted.into_iter().map(|p| p.ad.clone()).collect();
                recovered.iter().map(String::as_str).collect()
            }
            _ => op.params.iter().map(String::as_str).collect(),
        };
        // Trailing optional parameters (`[time_speed]`) may be left out (the engine's default) or written:
        // `game.rest(8)` and `game.rest(8, 5, 1)` are one word with three lengths, so nothing of the kit is out of reach.
        let mut required = all.len();
        while required > 0 && {
            let last = all[required - 1];
            op.doc.contains(&format!("[{last}]")) || op.doc.contains(&format!("[<{last}>]"))
        } {
            required -= 1;
        }
        if let Some(entry) = name_getter(op) {
            add_or_merge(&mut out, entry);
        }
        foreign.extend(foreign_object_getters(op));
        for len in required..=all.len() {
            let Some(entry) = shape(op, &all[..len], note) else { continue };
            let key = sig_key(&entry.path);
            match out.iter_mut().find(|prop| sig_key(&prop.path) == key) {
                Some(prop) if prop.path == entry.path => merge(prop, entry),
                // Same signature (head + arity), different spelling (param names): the first
                // shape wins by design — one signature, one property.
                Some(_) => {}
                None => out.push(entry),
            }
        }
        // When `anlam` documents kit-proven extra trailing parameters omitted by `header_operations.py`
        // (such as `flags` on `create_text_overlay` or `(mesh_off_id, mesh_on_id)` on `create_check_box_overlay`),
        // expose that full call arity alongside the shorter `ops.json` arity.
        if let Some(note) = note {
            if op.kind != "property_get"
                && !op.params.is_empty()
                && note.params.len() > op.params.len()
            {
                let mut sorted: Vec<&MeaningParam> = note.params.iter().collect();
                sorted.sort_by_key(|p| p.no);
                let extended: Vec<&str> = sorted.iter().map(|p| p.ad.as_str()).collect();
                if extended.first().copied() == op.params.first().map(String::as_str) {
                    if let Some(entry) = shape(op, &extended, Some(note)) {
                        add_or_merge(&mut out, entry);
                    }
                }
            }
        }
    }
    for entry in foreign {
        add_or_merge(&mut out, entry);
    }
    out
}

/// `str_store_<thing>_name(<string_register>, <thing>)` also reads `<thing>.name` (`troop.player.name`), next to
/// the setter `<thing>_set_name` the kit already names `<thing>.name`. A general pairing, the same for every thing.
fn name_getter(op: &KitOp) -> Option<Property> {
    let subject = op.native.strip_prefix("str_store_")?.strip_suffix("_name")?;
    if !BARE_OBJECTS.contains(&subject) {
        return None;
    }
    let [register, object] = op.params.as_slice() else { return None };
    if !base_param(register).starts_with("str") || base_param(object) != format!("{subject}_id") {
        return None;
    }
    let mut prop = empty(&format!("{subject}.name"));
    prop.unit = Some("text".to_owned());
    prop.get = vec![step(&op.native, &["{dest}", "{object}"])];
    Some(prop)
}

/// A getter whose one object is not its own subject (`store_character_level(<destination>, <troop_id>)`, easy
/// `game.character_level`): the object-property form `shape` gives (`game.character_level` read from `{object}`) can
/// never be written, since nothing in front of it is a `game`. So the same operation is also
/// - a call taking the object: `game.character_level(troop.player)`, for every such getter;
/// - when the subject is the whole game, a word of the object's own kind: `troop.character_level`
///   (`troop.player.character_level`, `player.character_level`), as `name_getter` does for `troop.name`.
/// The same rule for every operation of this shape; nothing is listed by hand.
fn foreign_object_getters(op: &KitOp) -> Vec<Property> {
    let mut out = Vec::new();
    if op.kind != "property_get" || op.easy.split('.').count() != 2 || op.easy.contains('(') {
        return out;
    }
    let [dest, object] = op.params.as_slice() else { return out };
    if dest != "destination" || !is_object_param(object) || is_subject_param(object, &op.subject) {
        return out;
    }
    let Some(clean) = clean_params(&[object.as_str()]) else { return out };
    let mut call = empty(&action_path(&op.easy, &clean));
    call.unit = Some("int".to_owned());
    call.get = vec![step(&op.native, &["{dest}", &format!("{{{}}}", clean[0])])];
    out.push(call);
    let base = base_param(object);
    let kind = base.strip_suffix("_id").or_else(|| base.strip_suffix("_no")).unwrap_or(base);
    if op.subject == "game" && BARE_OBJECTS.contains(&kind) {
        let name = op.easy.split_once('.').map_or("", |(_, name)| name);
        let mut prop = empty(&format!("{kind}.{name}"));
        prop.unit = Some("int".to_owned());
        prop.get = vec![step(&op.native, &["{dest}", "{object}"])];
        out.push(prop);
    }
    out
}

fn add_or_merge(out: &mut Vec<Property>, entry: Property) {
    let key = sig_key(&entry.path);
    match out.iter_mut().find(|prop| sig_key(&prop.path) == key) {
        Some(prop) if prop.path == entry.path => merge(prop, entry),
        // Same signature, different spelling: first wins (see the shape loop above).
        Some(_) => {}
        None => out.push(entry),
    }
}

/// One kit operation as a property, if its parameters have a shape the language can use.
fn shape(op: &KitOp, params: &[&str], note: Option<&MeaningOp>) -> Option<Property> {
    if op.easy.split('.').count() != 2 || op.easy.contains('(') {
        return None;
    }
    let native = op.native.as_str();
    if matches!(native, "eq" | "neq" | "gt" | "ge" | "lt" | "le" | "is_between") {
        return None;
    }
    let mut prop = empty(&op.easy);
    let written_count = note.map_or(0, |n| n.params.iter().filter(|p| p.yazilir).count());
    let first_meaning = note.and_then(|n| n.params.iter().find(|p| p.no == 1));
    let second_tur = note.and_then(|n| n.params.iter().find(|p| p.no == 2)).map(|p| p.tur.as_str());
    let single_written_first = written_count == 1 && first_meaning.is_some_and(|p| p.yazilir);
    let is_reader_name = op.kind == "property_get" || native.contains("_get_") || native.starts_with("get_");
    let is_meaning_color = |tur: Option<&str>| matches!(tur, Some("other:color" | "other:renk"));

    // Multi-output ops (e.g. `mouse_get_world_projection`) are lowered as tuples via `multi_output_ops`.
    if written_count >= 2 && op.kind == "property_get" {
        return None;
    }

    // Position getters of every arity (0-arg, 1-subject-arg, multi-arg on subject or namespace):
    // recognized by `position_*`/`pos` first param OR `anlam` saying param 1 is a written `pos` (such as
    // `overlay_get_position` whose header comment calls it `<destination>`). Mutators (`pos.move_x`,
    // `pos.copy`, `pos.init`) are excluded by `is_reader_name` so they stay actions.
    if is_reader_name
        && !params.is_empty()
        && (first_meaning.is_some_and(|p| p.yazilir && p.tur == "pos") || is_position_param(params[0]))
    {
        prop.vector = true;
        match params {
            [_] => {
                prop.get = vec![step(native, &["{dest}"])];
                return Some(prop);
            }
            [_, object] if is_subject_param_for(object, op, second_tur) => {
                prop.get = vec![step(native, &["{dest}", "{object}"])];
                return Some(prop);
            }
            [_, object, rest @ ..] if !rest.is_empty() && is_subject_param_for(object, op, second_tur) => {
                let clean = clean_params(rest)?;
                prop.path = action_path(&op.easy, &clean);
                let mut args = vec!["{dest}".to_owned(), "{object}".to_owned()];
                args.extend(clean.iter().map(|name| format!("{{{name}}}")));
                prop.get = vec![Step { op: native.to_owned(), args }];
                return Some(prop);
            }
            [_, rest @ ..] if !rest.is_empty() => {
                let clean = clean_params(rest)?;
                prop.path = action_path(&op.easy, &clean);
                let mut args = vec!["{dest}".to_owned()];
                args.extend(clean.iter().map(|name| format!("{{{name}}}")));
                prop.get = vec![Step { op: native.to_owned(), args }];
                return Some(prop);
            }
            _ => {}
        }
    }

    // Text getters outside the `text` kind whose first parameter is a written string register
    // (such as `game_key_get_mapped_key_name(<string_register>, <game_key>)`).
    if is_reader_name
        && op.kind != "text"
        && single_written_first
        && first_meaning.is_some_and(|p| p.tur == "string_reg")
        && params.len() >= 2
        && base_param(params[0]).starts_with("str")
    {
        let clean = clean_params(&params[1..])?;
        prop.unit = Some("text".to_owned());
        prop.path = action_path(&op.easy, &clean);
        let mut args = vec!["{dest}".to_owned()];
        args.extend(clean.iter().map(|name| format!("{{{name}}}")));
        prop.get = vec![Step { op: native.to_owned(), args }];
        return Some(prop);
    }

    // A kit `function` that writes a result first (`store_random_in_range(<destination>, lo, hi)`) gives a value,
    // the same shape as a getter: `math.random_in_range(1, 100)`.
    let kind = match (op.kind.as_str(), params.first()) {
        ("function" | "method", Some(first)) if first.starts_with("destination") => "property_get",
        (kind, _) => kind,
    };
    let function = matches!(op.kind.as_str(), "function" | "method");
    // Some `property_get` ops name their destination parameter `<color>` or `<value>` instead of `<destination>`
    // (`faction_get_color`, `scene_prop_get_team`); treat any single-written first param of `property_get` the same.
    let scalar_dest = |first: &str| {
        first == "destination" || (op.kind == "property_get" && single_written_first && !is_fixed_param(first))
    };
    let scalar_unit = |first: &str| {
        if is_color_param(first) { None } else { Some("int".to_owned()) }
    };
    match (kind, params) {
        // A function's other thing is an argument (`ui.mesh(mesh.x)` makes an overlay of that mesh), unless it is
        // the function's own subject.
        ("property_get", [first, object])
            if scalar_dest(first)
                && is_object_param(object)
                && (!function || is_subject_param_for(object, op, second_tur)) =>
        {
            prop.unit = scalar_unit(first);
            prop.get = vec![step(native, &["{dest}", "{object}"])];
        }
        ("property_get", [first]) if scalar_dest(first) => {
            prop.unit = scalar_unit(first);
            if function {
                prop.path = action_path(&op.easy, &[]);
            }
            prop.get = vec![step(native, &["{dest}"])];
        }
        // A one-parameter getter about its own subject (`party_get_ignore_with_player_party(party_id)`,
        // result in the destination register): no destination is written in the signature, so the
        // arm above cannot see it and the word used to exist only as a setter.
        ("property_get", [object]) if is_subject_param_for(object, op, second_tur) => {
            prop.unit = scalar_unit(object);
            prop.get = vec![step(native, &["{dest}", "{object}"])];
        }
        ("property_get", ["destination_fixed_point", object, rest @ ..])
            if is_subject_param_for(object, op, second_tur) =>
        {
            let clean = clean_params(rest)?;
            if !clean.is_empty() {
                prop.path = action_path(&op.easy, &clean);
            }
            let mut args = vec!["{dest}".to_owned(), "{object}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.get = vec![
                step("set_fixed_point_multiplier", &["1000"]),
                Step { op: native.to_owned(), args },
            ];
        }
        ("property_get", ["destination_fixed_point", rest @ ..]) => {
            let clean = clean_params(rest)?;
            if !clean.is_empty() {
                prop.path = action_path(&op.easy, &clean);
            }
            let mut args = vec!["{dest}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.get = vec![
                step("set_fixed_point_multiplier", &["1000"]),
                Step { op: native.to_owned(), args },
            ];
        }
        ("property_get", [first, object, rest @ ..])
            if scalar_dest(first) && !rest.is_empty() && is_subject_param_for(object, op, second_tur) =>
        {
            let clean = clean_params(rest)?;
            prop.unit = scalar_unit(first);
            prop.path = action_path(&op.easy, &clean);
            let mut args = vec!["{dest}".to_owned(), "{object}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.get = vec![Step { op: native.to_owned(), args }];
        }
        ("property_get", [first, rest @ ..]) if scalar_dest(first) && !rest.is_empty() => {
            let clean = clean_params(rest)?;
            prop.unit = scalar_unit(first);
            prop.path = action_path(&op.easy, &clean);
            let mut args = vec!["{dest}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.get = vec![Step { op: native.to_owned(), args }];
        }
        // The object parameter must be the operation's own subject: a two-parameter
        // setter about something else (`set_spawn_effector_scene_prop_kind(team_no,
        // scene_prop_kind_no)` — a `game` word whose first parameter is a team) is a
        // plain call with named arguments (the generic arm below), not a field write
        // whose `{object}` would have to evaluate the `game` namespace itself. The
        // `prop` subject's own parameter is spelled `scene_prop_id` in the kit
        // (`scene_prop_set_visibility(scene_prop_id, value)`), which the general
        // subject test does not recognise; it counts here only, so the method arm
        // below keeps the namespace-call shapes the goldens write.
        ("property_set", [object, value])
            if is_object_param(object)
                && (is_subject_param_for(object, op, second_tur)
                    || (op.subject == "prop" && matches!(base_param(object), "scene_prop_id" | "scene_prop_no"))) =>
        {
            if is_meaning_color(second_tur) {
                prop.unit = None;
                prop.set_unit = Some("id".to_owned());
            } else {
                prop.unit = value_unit(value);
                prop.set_unit = Some(param_unit(value).to_owned());
            }
            prop.set = vec![step(native, &["{object}", "{value}"])];
        }
        // `agent_set_invulnerable_shield(<agent_id>)` (header_operations.py:789) is the one
        // property_set whose only operand is the subject itself: there is no value operand
        // to write into, so the set step carries the object alone and the generic
        // single-parameter arm below would emit the written value instead of the agent.
        ("property_set", [object])
            if native == "agent_set_invulnerable_shield" && is_subject_param(object, &op.subject) =>
        {
            prop.set = vec![step(native, &["{object}"])];
        }
        ("property_set", [value]) => {
            prop.unit = value_unit(value);
            prop.set_unit = Some(param_unit(value).to_owned());
            prop.set = vec![step(native, &["{value}"])];
        }
        ("property_set" | "method" | "function", [object, rest @ ..])
            if is_subject_param(object, &op.subject) =>
        {
            let clean = clean_params(rest)?;
            prop.path = action_path(&op.easy, &clean);
            let mut args = vec!["{object}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.run = vec![Step { op: native.to_owned(), args }];
        }
        ("property_set" | "method" | "function", params) => {
            if params.first().is_some_and(|first| is_subject_param(first, &op.subject)) {
                return None;
            }
            let clean = clean_params(params)?;
            prop.path = action_path(&op.easy, &clean);
            prop.run = vec![Step {
                op: native.to_owned(),
                args: clean.iter().map(|name| format!("{{{name}}}")).collect(),
            }];
        }
        // `str_store_troop_name(<string_register>, <troop_id>)` → a value: `text.store_troop_name(troop.player)`
        // is a text (the register is the compiler's, CORE-v0 §4). Operations that change a register in place
        // (`str_clear`, `str_encode_url`) or test one (`str_is_empty`) take a `let` text (B2.5):
        // `text.encode_url(t)`, `if text.is_empty(t)`.
        ("text", [register]) if native.starts_with("str_") && base_param(register).starts_with("str") => {
            let clean = clean_params(&[register])?;
            prop.path = action_path(&op.easy, &clean);
            let steps = vec![Step { op: native.to_owned(), args: vec![format!("{{{}}}", clean[0])] }];
            if native.starts_with("str_is_") {
                prop.cond = steps;
            } else {
                prop.run = steps;
            }
        }
        ("text", [register, rest @ ..]) if native.starts_with("str_store_") && base_param(register).starts_with("str") => {
            let clean = clean_params(rest)?;
            prop.unit = Some("text".to_owned());
            prop.path = action_path(&op.easy, &clean);
            let mut args = vec!["{dest}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.get = vec![Step { op: native.to_owned(), args }];
        }
        // `agent.is_alive` tests its own subject; a condition about another thing takes it as an argument
        // (`game.is_presentation_active(sheet)`).
        ("condition", [object]) if is_object_param(object) && is_subject_param(object, &op.subject) => {
            prop.cond = vec![step(native, &["{object}"])];
        }
        ("condition", [object, rest @ ..])
            if !rest.is_empty() && is_subject_param(object, &op.subject) =>
        {
            let clean = clean_params(rest)?;
            prop.path = action_path(&op.easy, &clean);
            let mut args = vec!["{object}".to_owned()];
            args.extend(clean.iter().map(|name| format!("{{{name}}}")));
            prop.cond = vec![Step { op: native.to_owned(), args }];
        }
        ("condition", params) => {
            let clean = clean_params(params)?;
            prop.path = action_path(&op.easy, &clean);
            prop.cond = vec![Step {
                op: native.to_owned(),
                args: clean.iter().map(|name| format!("{{{name}}}")).collect(),
            }];
        }
        _ => return None,
    }
    Some(prop)
}

/// The call pattern of an action: `scene.jump` with `entry_no` → `scene.jump({entry_no})`.
fn action_path(easy: &str, params: &[String]) -> String {
    let inner: Vec<String> = params.iter().map(|name| format!("{{{name}}}")).collect();
    format!("{easy}({})", inner.join(", "))
}

/// Adds the operations of `more` to `prop` where `prop` has none of that kind (getter + setter pairs).
fn merge(prop: &mut Property, more: Property) {
    if prop.get.is_empty() && !more.get.is_empty() {
        prop.get = more.get;
        prop.vector = more.vector;
        // the reader keeps its own unit (e.g. a raw color reader is never ×1000 even if its setter came first)
        prop.unit = more.unit.clone();
    }
    if prop.set.is_empty() && !more.set.is_empty() {
        prop.set = more.set;
        // the writer keeps its own unit: a reader's `int` never divides the id a writer takes (K-SİMGE)
        prop.set_unit = more.set_unit.clone().or_else(|| more.unit.clone());
        // and a reader without one (a colour, a fixed-point value) keeps none
        if prop.unit.is_none() && prop.get.is_empty() {
            prop.unit = more.unit;
        }
    }
    if prop.cond.is_empty() && !more.cond.is_empty() {
        prop.cond = more.cond;
    }
    if prop.run.is_empty() && !more.run.is_empty() {
        prop.run = more.run;
    }
}

/// The Turkish note on a kit operation from `kit-meta/aciklama/ops.json` (its `kisa` line: what it does), for
/// messages and help. `None` when the file has no note for it.
pub fn op_note(native: &str) -> Option<&'static str> {
    op_doc(native).map(|(short, _)| short)
}

/// The kit's Turkish notes on an operation: (`kisa`, `uzun`) from `kit-meta/aciklama/ops.json`, compiled in.
pub fn op_doc(native: &str) -> Option<(&'static str, &'static str)> {
    static NOTES: std::sync::OnceLock<std::collections::HashMap<String, (String, String)>> = std::sync::OnceLock::new();
    let notes = NOTES.get_or_init(|| {
        let text = include_str!("../../../../kit-meta/aciklama/ops.json");
        let value: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
        value
            .as_object()
            .map(|ops| {
                ops.iter()
                    .filter_map(|(name, note)| {
                        let short = note.get("kisa")?.as_str()?.to_owned();
                        let long = note.get("uzun").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
                        Some((name.clone(), (short, long)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    notes.get(native).map(|(short, long)| (short.as_str(), long.as_str()))
}
/// The kit's meaning notes on every operation (`kit-meta/anlam/islemler/ops-*.json`): which parameters the
/// operation writes (`yazilir`), their kind (`tur`), and whether it can fail (`kosul`).
const MEANING_JSON: [&str; 6] = [
    include_str!("../../../../kit-meta/anlam/islemler/ops-01.json"),
    include_str!("../../../../kit-meta/anlam/islemler/ops-02.json"),
    include_str!("../../../../kit-meta/anlam/islemler/ops-03.json"),
    include_str!("../../../../kit-meta/anlam/islemler/ops-04.json"),
    include_str!("../../../../kit-meta/anlam/islemler/ops-05.json"),
    include_str!("../../../../kit-meta/anlam/islemler/ops-06.json"),
];

#[derive(Debug, Deserialize)]
struct MeaningOp {
    #[serde(default)]
    params: Vec<MeaningParam>,
    #[serde(default)]
    kosul: bool,
}

#[derive(Debug, Deserialize)]
struct MeaningParam {
    no: usize,
    ad: String,
    #[serde(default)]
    tur: String,
    #[serde(default)]
    yazilir: bool,
}

/// One parameter of a kit operation with several results.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiParam {
    /// The kit's parameter name, cleaned (`hit_position_register`).
    pub name: String,
    /// The kit's kind of the value (`pos`, `scene_prop`, `fixed_point`, …), from the meaning notes.
    pub kind: String,
    /// True when the operation writes this parameter: one element of the tuple it gives.
    pub out: bool,
}

/// A kit operation that writes more than one result (`get_scene_boundaries(<position_min>, <position_max>)`):
/// called as a value it gives a tuple (DIL_V1 §4.5). Found from the kit's meaning data, never a hand list.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiOp {
    /// Easy name (`scene.boundaries`).
    pub easy: String,
    pub native: String,
    /// Every parameter in the kit's order.
    pub params: Vec<MultiParam>,
    /// How many of the inputs must be written (the rest are optional, `[ray_length_fixed_point]`).
    pub required_inputs: usize,
    /// The operation can fail (`cast_ray` hits nothing).
    pub can_fail: bool,
}

impl MultiOp {
    pub fn inputs(&self) -> impl Iterator<Item = &MultiParam> {
        self.params.iter().filter(|param| !param.out)
    }

    pub fn outputs(&self) -> impl Iterator<Item = &MultiParam> {
        self.params.iter().filter(|param| param.out)
    }
}

fn meaning_map() -> &'static std::collections::HashMap<String, MeaningOp> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<String, MeaningOp>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut meaning: HashMap<String, MeaningOp> = HashMap::new();
        for text in MEANING_JSON {
            if let Ok(part) = serde_json::from_str::<HashMap<String, MeaningOp>>(text) {
                meaning.extend(part);
            }
        }
        meaning
    })
}

/// Every kit operation with more than one written parameter, named as `ops.json` names it.
pub fn multi_output_ops() -> &'static [MultiOp] {
    use std::sync::OnceLock;
    static OPS: OnceLock<Vec<MultiOp>> = OnceLock::new();
    OPS.get_or_init(|| {
        let meaning = meaning_map();
        let mut out = Vec::new();
        for op in kit_ops() {
            let Some(note) = meaning.get(&op.native) else { continue };
            if note.params.iter().filter(|param| param.yazilir).count() < 2 || op.easy.split('.').count() != 2 {
                continue;
            }
            let mut params: Vec<&MeaningParam> = note.params.iter().collect();
            params.sort_by_key(|param| param.no);
            let names: Vec<&str> = params.iter().map(|param| param.ad.as_str()).collect();
            let Some(clean) = clean_params(&names) else { continue };
            let params: Vec<MultiParam> = params
                .iter()
                .zip(clean)
                .map(|(param, name)| MultiParam { name, kind: param.tur.clone(), out: param.yazilir })
                .collect();
            let inputs: Vec<&MultiParam> = params.iter().filter(|param| !param.out).collect();
            let mut required_inputs = inputs.len();
            while required_inputs > 0 && {
                let last = &inputs[required_inputs - 1].name;
                op.doc.contains(&format!("[{last}]")) || op.doc.contains(&format!("[<{last}>]"))
            } {
                required_inputs -= 1;
            }
            out.push(MultiOp {
                easy: op.easy.clone(),
                native: op.native.clone(),
                params,
                required_inputs,
                can_fail: note.kosul,
            });
        }
        out
    })
}

/// The kit's engine hooks with their return channels (`py/hooks_meta.py` writes it from the kit).
pub const HOOKS_PATH: &str = "kit-meta/hooks.toml";
const HOOKS_TOML: &str = include_str!("../../../../kit-meta/hooks.toml");
/// Engine hooks the kit does not define but the engine looks for (names from the engine's own log).
pub const ENGINE_HOOKS_PATH: &str = "kit-meta/engine_hooks.toml";
const ENGINE_HOOKS_TOML: &str = include_str!("../../../../kit-meta/engine_hooks.toml");

/// Where an engine hook script comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookSource {
    /// The kit defines the script: `on game.<name>` appends to its body.
    Kit,
    /// Only the engine knows the name: `on game.<name>` makes the script.
    EngineOnly,
}

/// One engine hook: its script name (`game_get_troop_wage`), where it comes from, and the channels the engine
/// reads back after it runs (`trigger_result`, `result_string`, `s0`, `reg0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub script: String,
    pub source: HookSource,
    pub channels: Vec<String>,
    /// The kit's comment above the script (`param1: troop_id, param2: party-id`).
    pub comment: Vec<String>,
}

impl Hook {
    /// The kind of parameter `no` (1-based) as the kit's comment names it (`param1: troop_id` → `troop`,
    /// `param2: party-id` → `party`, `INPUT: arg1 = troop_no` → `troop`, `arg1 = item_kind_id` → `item`);
    /// `None` when the comment does not say.
    pub fn param_kind(&self, no: usize) -> Option<String> {
        let param_key = format!("param{no}");
        let arg_key = format!("arg{no}");
        for line in &self.comment {
            let lower = line.to_ascii_lowercase();
            let body = lower.strip_prefix("input:").or_else(|| lower.strip_prefix("input")).unwrap_or(&lower);
            for piece in body.split(',') {
                let Some((name, what)) = piece.split_once(':').or_else(|| piece.split_once('=')) else { continue };
                let key = name.trim();
                if key != param_key && key != arg_key {
                    continue;
                }
                let word: String = what.trim().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
                let stem = word
                    .strip_suffix("_id")
                    .or_else(|| word.strip_suffix("-id"))
                    .or_else(|| word.strip_suffix("_no"));
                if let Some(stem) = stem {
                    let normalized = match stem {
                        "item_kind" => "item",
                        "center" => "party",
                        other => other,
                    };
                    return Some(normalized.to_owned());
                }
                // Some kit comments omit `_id`/`_no` (e.g. `game_event_party_encounter` writes
                // `param1: encountered_party`). Recognize exact kind or `_<kind>` suffix cleanly.
                for (suffix, kind) in [
                    ("party", "party"),
                    ("center", "party"),
                    ("troop", "troop"),
                    ("agent", "agent"),
                    ("faction", "faction"),
                    ("scene", "scene"),
                    ("item", "item"),
                ] {
                    if word == suffix || word.ends_with(&format!("_{suffix}")) {
                        return Some(kind.to_owned());
                    }
                }
            }
        }
        None
    }
}

fn read_hooks(text: &str, source: HookSource) -> Vec<Hook> {
    let table: toml::Table = text.parse().expect("hooks file is valid TOML");
    // Non-text list entries warn instead of vanishing: a dropped channel changes how a hook
    // lowers, and the generated file is ours to keep honest.
    let string_list = |entry: &toml::Value, field: &str, script: &str| -> Vec<String> {
        entry
            .get(field)
            .and_then(toml::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|v| match v.as_str() {
                        Some(s) => Some(s.to_owned()),
                        None => {
                            eprintln!("uw: hooks entry {script} {field}: ignoring non-text value {v}");
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    table
        .into_iter()
        .map(|(script, entry)| {
            let channels = string_list(&entry, "channels", &script);
            let comment = string_list(&entry, "comment", &script);
            Hook { script, source: source.clone(), channels, comment }
        })
        .collect()
}

/// Every engine hook UW knows: the kit's (`hooks.toml`) and the engine-only ones (`engine_hooks.toml`).
pub fn engine_hooks() -> &'static [Hook] {
    static HOOKS: std::sync::OnceLock<Vec<Hook>> = std::sync::OnceLock::new();
    HOOKS.get_or_init(|| {
        let mut hooks = read_hooks(HOOKS_TOML, HookSource::Kit);
        hooks.extend(read_hooks(ENGINE_HOOKS_TOML, HookSource::EngineOnly));
        hooks
    })
}

/// The engine hook with this script name (`game_get_troop_wage`), matched without case: a modder may write
/// `script.Game_Get_Troop_Wage`.
pub fn engine_hook(script: &str) -> Option<&'static Hook> {
    engine_hooks().iter().find(|hook| hook.script.eq_ignore_ascii_case(script))
}

/// Where the player aspects live, relative to the repository root (ROADMAP A0.9, expanded by C4.2).
pub const ASPECTS_PATH: &str = "kit-meta/core/aspects.toml";
const ASPECTS_TOML: &str = include_str!("../../../../kit-meta/core/aspects.toml");

/// Where the engine-hardwired records live, relative to the repository root.
pub const HARDWIRED_PATH: &str = "kit-meta/hardwired.toml";
const HARDWIRED_TOML: &str = include_str!("../../../../kit-meta/hardwired.toml");

/// Where one side of the player (`agent`, `troop`, `party`) comes from.
///
/// ROADMAP C4.2 writes this in `aspects.toml`: a getter by its name
/// (`agent = "mission.player_agent"`) or a hardwired record by table and position
/// (`troop = { hardwired = "troops", pos = 0 }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AspectSource {
    /// The easy name (or Native name) of the operation that yields the base id, as written in the data.
    Getter(String),
    /// The record at `pos` in the hardwired table (`kit-meta/hardwired.toml`).
    Hardwired { table: String, pos: usize },
}

/// One side of the player: the object `player.<word>` resolves through when the word belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerAspect {
    /// The facet's name in `aspects.toml` (`agent`, `troop`, `party`).
    pub name: String,
    /// The path prefix checked when resolving `player.<word>` (`["player", "agent"]`, …).
    pub path: Vec<String>,
    /// Where the base object itself comes from (ROADMAP C4.2).
    pub source: AspectSource,
}

/// The three player sides as they resolve today, used whenever `aspects.toml` does not say (the A0.9
/// file in the tree lists only the paths): the agent through its player-agent getter op (easy
/// `game.player_agent_no`, the getter of the hand-made `player.agent` property), the troop and the
/// party as the hardwired records at position 0 (the player troop and the main party).
fn fallback_player_aspects() -> Vec<PlayerAspect> {
    vec![
        PlayerAspect {
            name: "agent".to_owned(),
            path: vec!["player".to_owned(), "agent".to_owned()],
            source: AspectSource::Getter("game.player_agent_no".to_owned()),
        },
        PlayerAspect {
            name: "troop".to_owned(),
            path: vec!["troop".to_owned(), "player".to_owned()],
            source: AspectSource::Hardwired { table: "troops".to_owned(), pos: 0 },
        },
        PlayerAspect {
            name: "party".to_owned(),
            path: vec!["party".to_owned(), "main_party".to_owned()],
            source: AspectSource::Hardwired { table: "parties".to_owned(), pos: 0 },
        },
    ]
}

/// The player aspects of `aspects.toml` text, in both spellings the file has carried: the A0.9
/// `[[aspect]] path = [...]` prefixes and the C4.2 sources (`agent = "<getter>"`,
/// `troop = { hardwired = "troops", pos = 0 }`). A facet the text does not mention keeps its
/// fallback ([`fallback_player_aspects`]: today's behaviour), so an empty or old-format file
/// resolves exactly as before.
pub fn player_aspects_from_toml(text: &str) -> Vec<PlayerAspect> {
    let mut aspects = fallback_player_aspects();
    let Ok(toml::Value::Table(table)) = text.parse::<toml::Value>() else { return aspects };
    for aspect in &mut aspects {
        match table.get(&aspect.name) {
            Some(toml::Value::String(getter)) => {
                aspect.source = AspectSource::Getter(getter.clone());
            }
            Some(toml::Value::Table(entry)) => {
                if let Some(hardwired) = entry.get("hardwired").and_then(toml::Value::as_str) {
                    let pos = entry.get("pos").and_then(toml::Value::as_integer).unwrap_or(0).max(0) as usize;
                    aspect.source = AspectSource::Hardwired { table: hardwired.to_owned(), pos };
                } else if let Some(getter) = entry.get("op").or_else(|| entry.get("getter")).and_then(toml::Value::as_str) {
                    aspect.source = AspectSource::Getter(getter.to_owned());
                }
            }
            _ => {}
        }
    }
    if let Some(list) = table.get("aspect").and_then(toml::Value::as_array) {
        for entry in list {
            let Some(path) = entry.get("path").and_then(toml::Value::as_array).map(|parts| {
                parts.iter().filter_map(toml::Value::as_str).map(str::to_owned).collect::<Vec<String>>()
            }) else {
                continue;
            };
            if path.is_empty() || aspects.iter().any(|aspect| aspect.path == path) {
                continue;
            }
            let name = path.last().cloned().unwrap_or_default();
            aspects.push(PlayerAspect { source: AspectSource::Getter(path.join(".")), name, path });
        }
    }
    aspects
}

/// The player aspects of the committed `kit-meta/core/aspects.toml`.
pub fn player_aspects() -> &'static [PlayerAspect] {
    use std::sync::OnceLock;
    static ASPECTS: OnceLock<Vec<PlayerAspect>> = OnceLock::new();
    ASPECTS.get_or_init(|| player_aspects_from_toml(ASPECTS_TOML))
}

/// The player aspect named `agent`, `troop` or `party`.
pub fn player_aspect(name: &str) -> Option<&'static PlayerAspect> {
    player_aspects().iter().find(|aspect| aspect.name == name)
}

/// The kit operation a [`AspectSource::Getter`] names, by its easy or its Native name.
pub fn aspect_getter<'a>(aspect: &PlayerAspect, ops: &'a [KitOp]) -> Option<&'a KitOp> {
    match &aspect.source {
        AspectSource::Getter(name) => ops.iter().find(|op| &op.easy == name || &op.native == name),
        AspectSource::Hardwired { .. } => None,
    }
}

#[derive(Debug, Deserialize)]
struct HardwiredRecord {
    table: String,
    id: String,
    position: usize,
}

#[derive(Debug, Deserialize)]
struct HardwiredFile {
    #[serde(default, rename = "record")]
    records: Vec<HardwiredRecord>,
}

/// The id of the hardwired record at `pos` in `table`, read from `kit-meta/hardwired.toml`
/// (position 0 of `troops` is the player troop, of `parties` the main party).
pub fn hardwired_record(table: &str, pos: usize) -> Option<&'static str> {
    use std::sync::OnceLock;
    static RECORDS: OnceLock<Vec<HardwiredRecord>> = OnceLock::new();
    let records = RECORDS.get_or_init(|| {
        toml::from_str::<HardwiredFile>(HARDWIRED_TOML).map(|file| file.records).unwrap_or_default()
    });
    records.iter().find(|record| record.table == table && record.position == pos).map(|record| record.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op_with(native: &str, params: &[&str], doc: &str) -> KitOp {
        KitOp {
            easy: "x.y".to_owned(),
            native: native.to_owned(),
            kind: "method".to_owned(),
            subject: "x".to_owned(),
            params: params.iter().map(|p| (*p).to_owned()).collect(),
            doc: doc.to_owned(),
        }
    }

    #[test]
    fn damaged_param_names_are_repaired_from_the_kits_own_comment() {
        // The six committed lists the generator damaged, with the comment each carries in ops.json.
        let cases: &[(&str, &[&str], &str, &[&str])] = &[
            (
                "troop_set_health",
                &["troop_id", "relative health (0-100"],
                "(troop_set_health,<troop_id>,<relative health (0-100)>),",
                &["troop_id", "relative_health"],
            ),
            (
                "party_attach_to_party",
                &["party_id", "party_id to attach to"],
                "(party_attach_to_party, <party_id>, <party_id to attach to>),",
                &["party_id", "party_id_to_attach_to"],
            ),
            (
                "party_collect_attachments_to_party",
                &["party_id", "destination party_id"],
                "(party_collect_attachments_to_party, <party_id>, <destination party_id>),",
                &["party_id", "destination_party_id"],
            ),
            (
                "party_quick_attach_to_current_battle",
                &["party_id", "side (0:players side", "1:enemy side"],
                "(party_quick_attach_to_current_battle, <party_id>, <side (0:players side, 1:enemy side)>),",
                &["party_id", "side"],
            ),
            (
                "agent_set_speed_limit",
                &["agent_id", "speed_limit(kilometers/hour"],
                "(agent_set_speed_limit,<agent_id>,<speed_limit(kilometers/hour)>), #Affects AI only",
                &["agent_id", "speed_limit"],
            ),
            (
                "change_screen_exchange_members",
                &["0", "1 = exchange_leader", "party_id"],
                "(change_screen_exchange_members, [0,1 = exchange_leader], [party_id]), #if party id is not given, current party will be used",
                &["exchange_leader", "party_id"],
            ),
        ];
        for (native, damaged, doc, fixed) in cases {
            let op = op_with(native, damaged, doc);
            assert_eq!(repair_params(&op), *fixed, "{native}");
        }
        // The committed vocabulary itself: those six read repaired, everything clean passes through.
        let ops = kit_ops();
        for (native, _, _, fixed) in cases {
            let op = ops.iter().find(|op| op.native == *native).unwrap_or_else(|| panic!("{native} in ops.json"));
            assert_eq!(op.params, *fixed, "{native}");
        }
    }

    #[test]
    fn clean_params_and_unnameable_descriptors_are_left_alone() {
        // A clean list is never re-read, however its comment is shaped.
        let clean = op_with("some_op", &["party_id", "duration-in-1/1000-seconds"], "prose, no invocation");
        assert_eq!(repair_params(&clean), ["party_id", "duration-in-1/1000-seconds"]);
        // Matrix indexes are not identifiers: the committed list stands, no name is invented.
        let matrix = op_with(
            "set_shader_param_float4x4",
            &["parameter_name", "0][0"],
            "(set_shader_param_float4x4, <parameter_name>, [0][0]),",
        );
        assert_eq!(repair_params(&matrix), ["parameter_name", "0][0"]);
        // Prose comments name no parameters.
        let prose = op_with("some_op", &["0"], "stores something, eventually");
        assert_eq!(repair_params(&prose), ["0"]);
    }

    #[test]
    fn compiled_aspects_are_the_current_three_bases() {
        let aspects = player_aspects();
        assert_eq!(aspects.len(), 3, "agent, troop and party: {aspects:?}");
        let agent = player_aspect("agent").expect("agent aspect");
        assert_eq!(agent.path, ["player", "agent"]);
        let troop = player_aspect("troop").expect("troop aspect");
        assert_eq!(troop.path, ["troop", "player"]);
        let party = player_aspect("party").expect("party aspect");
        assert_eq!(party.path, ["party", "main_party"]);
    }

    #[test]
    fn each_compiled_aspect_resolves_to_its_kit_source() {
        let ops = kit_ops();
        for aspect in player_aspects() {
            match &aspect.source {
                AspectSource::Getter(_) => {
                    let op = aspect_getter(aspect, &ops)
                        .unwrap_or_else(|| panic!("aspect {} names no kit op: {:?}", aspect.name, aspect.source));
                    assert!(op.native.ends_with("player_agent_no"), "the player.agent getter: {}", op.native);
                    assert_eq!(op.easy, "game.player_agent_no");
                }
                AspectSource::Hardwired { table, pos } => {
                    let id = hardwired_record(table, *pos)
                        .unwrap_or_else(|| panic!("aspect {} names no hardwired record: {:?}", aspect.name, aspect.source));
                    assert!(!id.is_empty(), "aspect {} hardwired id", aspect.name);
                }
            }
        }
        assert!(hardwired_record("troops", 0).is_some_and(|id| id.ends_with("player")), "troops 0 is the player troop");
        assert!(hardwired_record("parties", 0).is_some_and(|id| id.ends_with("main_party")), "parties 0 is the main party");
    }

    #[test]
    fn roadmap_c42_format_parses_verbatim() {
        let text = "agent = \"mission.player_agent\"\ntroop = { hardwired = \"troops\", pos = 0 }\nparty = { hardwired = \"parties\", pos = 0 }\n";
        let aspects = player_aspects_from_toml(text);
        assert_eq!(aspects.len(), 3);
        assert_eq!(aspects[0].source, AspectSource::Getter("mission.player_agent".to_owned()));
        assert_eq!(
            aspects[1].source,
            AspectSource::Hardwired { table: "troops".to_owned(), pos: 0 }
        );
        assert_eq!(
            aspects[2].source,
            AspectSource::Hardwired { table: "parties".to_owned(), pos: 0 }
        );
        // The prefixes `player.<word>` resolves through do not change with the spelling.
        assert_eq!(aspects[0].path, ["player", "agent"]);
        assert_eq!(aspects[1].path, ["troop", "player"]);
        assert_eq!(aspects[2].path, ["party", "main_party"]);
    }

    #[test]
    fn empty_old_format_and_broken_files_fall_back_to_current_bases() {
        let fallback = fallback_player_aspects();
        assert_eq!(player_aspects_from_toml(""), fallback);
        // The committed A0.9 file (paths only) resolves to the same three bases as today.
        assert_eq!(player_aspects_from_toml(ASPECTS_TOML), fallback);
        assert_eq!(player_aspects_from_toml("not toml ="), fallback);
    }
}
