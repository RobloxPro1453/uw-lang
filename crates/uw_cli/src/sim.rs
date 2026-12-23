//! `uw sim <scenario.json>` — headless gate over the `uw_sim` Vm (night Paket B2).
//!
//! Scenario JSON (the whole input contract):
//! ```json
//! {
//!   "globals": {"$g_x": 5},
//!   "scripts": {"demo": [["assign", ":x", 7], ["store_add", ":x", ":x", 5]]},
//!   "run":   [["assign", ":y", 1]],
//!   "calls": [{"script": "demo", "params": [1, 2]}],
//!   "seed":  {"hero_troops": ["trp_player", 42],
//!             "relations": [["fac_kingdom_1", "fac_kingdom_2", 30]]}
//! }
//! ```
//! `run` (optional) executes first as a top-level block, then `calls` in order.
//!
//! `seed` (optional, W9-15) is the host truth [`uw_sim::Seed`] carries —
//! the troop/quest/agent/faction state the sim has no record tables for.
//! Shape: `hero_troops`, `quest_active`, `quest_succeeded` are arrays of
//! ids; `agent_positions` maps an agent id to
//! `{x_um, y_um, z_um, rot_z_deg}` (all four, plain integers);
//! `troop_factions` maps a troop id to a faction id; `troop_levels` and
//! `troop_gold` map a troop id to a plain integer (level / gold purse);
//! `item_names`, `item_name_plurals`, `troop_name_plurals`, `quest_names`,
//! `info_page_names` and `class_names` map an id to display text;
//! `prop_instance_positions` is an array of
//! `[kind, instance_no, x_um, y_um, z_um, rot_z_deg]` tuples;
//! `relations` is an array of `[faction_1, faction_2, value]` triples
//! (value a plain integer). Everywhere an id is expected, a part may be a plain JSON
//! integer (passed through unresolved, consuming no auto-id) or a
//! symbolic name string resolved with [`Vm::resolve_name`] — object keys
//! are always strings, so a numeric key resolves to that number and a
//! named key to its binding. Construction order is load-bearing:
//! `Vm::new()`, then every seeded symbol is resolved first (built-ins
//! are 0, auto-ids start at 1000 in first-resolve order), then the
//! [`Seed`] built from those ids is applied — all before any op runs, so
//! an op naming a seeded symbol reads the seeded id, and seeded ids are
//! allocated ahead of op-only names. Field resolution order is fixed:
//! `hero_troops`, `quest_active`, `quest_succeeded` (array order),
//! `agent_positions`, `troop_factions`, `troop_levels`, `troop_gold`,
//! `item_names`, `item_name_plurals`, `troop_name_plurals`, `quest_names`,
//! `info_page_names`, `class_names` (keys in lexicographic order,
//! key before value), `prop_instance_positions` (array order),
//! `relations`
//! (array order, faction_1 before
//! faction_2). A duplicate pair in `relations` overwrites the earlier
//! entry, as [`Seed::relation`] does. Decode is strict: unknown seed
//! keys (and unknown position keys) are rejected listing the valid
//! keys, missing position fields and wrong types are errors, and a
//! second top-level `"seed"` object is an error — every decode error is
//! one `error` line plus `done{status:"error"}` with exit 1 and no op
//! run at all (seed is only ever applied once, at scenario start).
//! An op is `[name, arg...]`; an arg is a JSON number (`Int`) or a string read
//! as: `:x` local, `$x` global, `reg0..127` register, `@...` quick-string text,
//! anything else a symbolic name. Op names may carry the kit prefixes
//! `neg|` / `this_or_next|`.
//!
//! `uw sim --list` (ROADMAP H5) prints one `list` JSON line instead of a
//! scenario: the operation classes the sim actually executes
//! ([`uw_sim::op_classes`]), the sim-only names with no kit op behind them
//! ([`uw_sim::sim_only_ops`]), and the counts pinning the two together.
//! Every other kit operation refuses with an `UnsupportedOp` error rather
//! than passing silently, so the list is the whole boundary.
//!
//! `uw sim --ui <project>` (U07, `STD_UI_TASARIM.md` §7) lowers a core UW
//! project with the real compiler, opens every `screen` presentation on a
//! fresh boot of `uw_sim::Vm` (its `on load`, then one `on run` frame), lays
//! its overlays out with [`uw_sim::ui::layout_overlays`] and prints NDJSON:
//! `ui_start`, one `ui_screen` per screen (counts plus `offscreen`,
//! `overlaps` and `black_on_dark` findings with their visible rectangles),
//! then `done` with the totals and the screens that have issues. A project
//! that does not lower or boot is an `error` line plus `done{status:"error"}`
//! and exit 1; a runtime error inside one screen is a `warnings` entry on
//! that screen and the report still runs. Without `--ui` the command is the
//! scenario runner and `--list` unchanged.
//!
//! Output is NDJSON on stdout (the `build --json` discipline): `start`, one
//! `message` per `display_message`, a closing `state`, then `done`. The
//! `state` line carries the original keys (`globals`, `trigger_result`,
//! `steps`) unchanged, plus (additively, W7-15 K5) the Vm fields JSON
//! scenarios otherwise could not see, mirroring `uw_sim::Vm` shapes:
//! `log_messages` (`[{text, color}]`, the `display_log_message` channel),
//! `visitors` (`{"<entry>": {troop, dna}}`), `camera` (the seven
//! `mission_cam_*` fields, the animate target position as
//! `{x_um, y_um, z_um, rot_z_deg}`), `current_presentation` and
//! `presentation_duration`, `current_menu` (both `null` until set),
//! `relations` (`[{faction_1, faction_2, value}]`, ordered pairs as
//! recorded), `troop_factions` (`{"<troop>": faction}`), `troop_levels`
//! and `troop_gold` (`{"<troop>": amount}`), `prop_instances`
//! (`{"<handle>": {kind, instance_no, position, …}}`), the seeded name maps
//! (`item_names`/`quest_names`/… as `{"<id>": text}`), the tableau-cursor recording
//! (`tableau_calls` plus the background/camera/override/materials-set/
//! note-attachment fields), `overlays`
//! (`{"<id>": {kind, text, mesh, value, value2, display, container,
//! position}}` plus `container_overlay`/`object_details_visible`) and
//! `troop_items`
//! (`{"<troop>": [[item, modifier], ...]}`). A scenario that fails to parse
//! or a `SimError` becomes one `error` line and `done` with
//! `status:"error"`, exit code 1.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::process::ExitCode;

use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Map, Value};
use uw_sim::{Arg, Op, Pos, Seed, Vm};

fn emit(value: &Value) {
    println!("{}", value);
}

fn fail_done(message: impl std::fmt::Display) -> ExitCode {
    emit(&json!({"event": "error", "message": message.to_string()}));
    emit(&json!({"event": "done", "status": "error"}));
    ExitCode::FAILURE
}

/// One JSON arg → Vm arg. Strings: `:x` local, `$x` global, `regN` register,
/// `@...` text, otherwise a symbolic name.
fn parse_arg(v: &Value) -> Result<Arg, String> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .map(Arg::Int)
            .ok_or_else(|| format!("argument {n} is not an integer")),
        Value::String(s) => {
            // uw_sim keeps the sigil inside the arg (`Arg::Local(":x")`,
            // `Arg::Global("$g")`); globals are keyed with the `$`.
            if s.starts_with(':') {
                Ok(Arg::Local(s.clone()))
            } else if s.starts_with('$') {
                Ok(Arg::Global(s.clone()))
            } else if let Some(digits) = s
                .strip_prefix("reg")
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            {
                // Only `reg<digits>` is a register: a name that merely starts with "reg"
                // (a troop called `reginald`) stays a name.
                digits
                    .parse::<u8>()
                    .map(Arg::Reg)
                    .map_err(|_| format!("register '{s}' is not reg0..127"))
            } else if s.starts_with('@') {
                Ok(Arg::Text(s.clone()))
            } else {
                Ok(Arg::Name(s.clone()))
            }
        }
        other => Err(format!("argument {other} is neither a number nor a string")),
    }
}

fn parse_op(v: &Value) -> Result<Op, String> {
    let items = v.as_array().ok_or_else(|| format!("op {v} is not an array"))?;
    let name = items
        .first()
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("op {v} has no name"))?;
    let (neg, this_or_next, bare) = (name.starts_with("neg|") || name.contains("|neg|"), name.contains("this_or_next|"), name);
    // Both flag orders (`neg|this_or_next|op`, `this_or_next|neg|op`) strip cleanly.
    let mut bare = bare;
    for _ in 0..2 {
        bare = bare.strip_prefix("neg|").unwrap_or(bare);
        bare = bare.strip_prefix("this_or_next|").unwrap_or(bare);
    }
    let mut args = Vec::with_capacity(items.len().saturating_sub(1));
    for a in &items[1..] {
        args.push(parse_arg(a)?);
    }
    Ok(Op { name: bare.to_owned(), args, neg, this_or_next })
}

fn parse_ops(v: &Value, what: &str) -> Result<Vec<Op>, String> {
    let items = v.as_array().ok_or_else(|| format!("{what} is not an array"))?;
    items.iter().map(parse_op).collect()
}

/// The seed keys a `"seed"` object may carry, in fixed resolution order.
const SEED_KEYS: [&str; 15] = [
    "hero_troops",
    "quest_active",
    "quest_succeeded",
    "agent_positions",
    "troop_factions",
    "troop_levels",
    "troop_gold",
    "item_names",
    "item_name_plurals",
    "troop_name_plurals",
    "quest_names",
    "info_page_names",
    "class_names",
    "prop_instance_positions",
    "relations",
];

/// The position fields an `agent_positions` entry must carry, all of them.
const POS_KEYS: [&str; 4] = ["x_um", "y_um", "z_um", "rot_z_deg"];

/// One seeded id: a plain integer passes through unresolved (consuming no
/// auto-id); a non-empty string is a symbolic name resolved on `vm` now,
/// before any op can allocate its own ids.
fn resolve_seed_id(vm: &mut Vm, v: &Value, what: &str) -> Result<i64, String> {
    match v {
        Value::Number(n) => {
            n.as_i64().ok_or_else(|| format!("{what}: {n} is not an integer"))
        }
        // A name the seed itself declares is bound by that declaration: resolve
        // mints its deterministic id, then bind_name clears the unbound record
        // resolve_name would otherwise leave for a merely encountered typo.
        Value::String(s) if !s.is_empty() => {
            let id = vm.resolve_name(s);
            vm.bind_name(s.clone(), id);
            Ok(id)
        }
        Value::String(_) => Err(format!("{what}: empty symbolic name")),
        other => Err(format!(
            "{what}: expected an integer id or a symbolic name string, got {other}"
        )),
    }
}

/// A seeded id that arrives as a JSON object key (always a string):
/// numeric keys resolve to their number, named keys to their binding.
fn resolve_seed_key(vm: &mut Vm, key: &str, what: &str) -> Result<i64, String> {
    if key.is_empty() {
        Err(format!("{what}: empty symbolic name"))
    } else {
        let id = vm.resolve_name(key);
        vm.bind_name(key.to_owned(), id);
        Ok(id)
    }
}

/// A seeded plain-integer field (position micrometers/degrees, a relation
/// value): numbers only, never a symbolic name.
fn seed_int(v: &Value, what: &str) -> Result<i64, String> {
    v.as_i64()
        .ok_or_else(|| format!("{what}: expected an integer, got {v}"))
}

fn seed_id_set(vm: &mut Vm, v: &Value, what: &str) -> Result<BTreeSet<i64>, String> {
    let items = v
        .as_array()
        .ok_or_else(|| format!("{what} is not an array"))?;
    let mut ids = BTreeSet::new();
    for item in items {
        ids.insert(resolve_seed_id(vm, item, what)?);
    }
    Ok(ids)
}

/// Object entries in lexicographic key order, so resolution of map keys
/// does not depend on how the JSON parser ordered the object.
fn sorted_entries(obj: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut entries: Vec<(&String, &Value)> = obj.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries
}

fn unknown_keys<'a>(obj: &'a Map<String, Value>, valid: &[&str]) -> Vec<&'a str> {
    let mut unknown: Vec<&str> = obj
        .keys()
        .map(String::as_str)
        .filter(|key| !valid.contains(key))
        .collect();
    unknown.sort_unstable();
    unknown
}

/// Decodes one `"seed"` object into a [`Seed`] of already-resolved ids.
///
/// Resolving mutates `vm`'s name table as it goes; callers must decode on
/// a fresh `Vm::new()` before any op runs (see the module docs for the
/// fixed field order). Any error aborts the whole scenario before a
/// single op has run — no partial run.
/// One seeded `id -> integer amount` object (`troop_levels`, `troop_gold`):
/// keys resolve like every seed id (lexicographic order via
/// [`sorted_entries`], numeric keys pass through), values are plain
/// integers only.
fn seed_int_map(vm: &mut Vm, v: &Value, what: &str) -> Result<BTreeMap<i64, i64>, String> {
    let obj = v.as_object().ok_or_else(|| format!("{what} is not an object"))?;
    let mut out = BTreeMap::new();
    for (key, value) in sorted_entries(obj) {
        let id = resolve_seed_key(vm, key, &format!("{what} key"))?;
        out.insert(id, seed_int(value, &format!("{what}[{key}]"))?);
    }
    Ok(out)
}

/// One seeded `id -> display text` object (the name-store maps): keys
/// resolve like every seed id, values must be strings.
fn seed_string_map(vm: &mut Vm, v: &Value, what: &str) -> Result<BTreeMap<i64, String>, String> {
    let obj = v.as_object().ok_or_else(|| format!("{what} is not an object"))?;
    let mut out = BTreeMap::new();
    for (key, value) in sorted_entries(obj) {
        let id = resolve_seed_key(vm, key, &format!("{what} key"))?;
        let text = value
            .as_str()
            .ok_or_else(|| format!("{what}[{key}] is not a string"))?
            .to_owned();
        out.insert(id, text);
    }
    Ok(out)
}

fn decode_seed(vm: &mut Vm, v: &Value) -> Result<Seed, String> {
    let obj = v.as_object().ok_or("seed is not an object")?;
    let unknown = unknown_keys(obj, &SEED_KEYS);
    if !unknown.is_empty() {
        return Err(format!(
            "seed has unknown key(s): {} (valid keys: {})",
            unknown.join(", "),
            SEED_KEYS.join(", ")
        ));
    }
    let mut seed = Seed::default();
    if let Some(v) = obj.get("hero_troops") {
        seed.hero_troops = seed_id_set(vm, v, "seed.hero_troops")?;
    }
    if let Some(v) = obj.get("quest_active") {
        seed.quest_active = seed_id_set(vm, v, "seed.quest_active")?;
    }
    if let Some(v) = obj.get("quest_succeeded") {
        seed.quest_succeeded = seed_id_set(vm, v, "seed.quest_succeeded")?;
    }
    if let Some(v) = obj.get("agent_positions") {
        let agents = v
            .as_object()
            .ok_or("seed.agent_positions is not an object")?;
        for (agent_key, pos_value) in sorted_entries(agents) {
            let agent = resolve_seed_key(vm, agent_key, "seed.agent_positions key")?;
            let what = format!("seed.agent_positions[{agent_key}]");
            let pos = pos_value
                .as_object()
                .ok_or_else(|| format!("{what} is not an object"))?;
            let unknown = unknown_keys(pos, &POS_KEYS);
            if !unknown.is_empty() {
                return Err(format!(
                    "{what} has unknown key(s): {} (valid keys: {})",
                    unknown.join(", "),
                    POS_KEYS.join(", ")
                ));
            }
            let missing: Vec<&str> = POS_KEYS
                .iter()
                .copied()
                .filter(|key| !pos.contains_key(*key))
                .collect();
            if !missing.is_empty() {
                return Err(format!(
                    "{what} is missing key(s): {} (valid keys: {})",
                    missing.join(", "),
                    POS_KEYS.join(", ")
                ));
            }
            let field = |key: &str| -> Result<i64, String> {
                seed_int(
                    pos.get(key).ok_or_else(|| format!("{what} is missing key(s): {key}"))?,
                    &format!("{what}.{key}"),
                )
            };
            seed.agent_positions.insert(
                agent,
                Pos {
                    x_um: field("x_um")?,
                    y_um: field("y_um")?,
                    z_um: field("z_um")?,
                    rot_z_deg: field("rot_z_deg")?,
                },
            );
        }
    }
    if let Some(v) = obj.get("troop_factions") {
        let factions = v
            .as_object()
            .ok_or("seed.troop_factions is not an object")?;
        for (troop_key, faction_value) in sorted_entries(factions) {
            let troop = resolve_seed_key(vm, troop_key, "seed.troop_factions key")?;
            let faction = resolve_seed_id(
                vm,
                faction_value,
                &format!("seed.troop_factions[{troop_key}]"),
            )?;
            seed.troop_factions.insert(troop, faction);
        }
    }
    if let Some(v) = obj.get("troop_levels") {
        seed.troop_levels = seed_int_map(&mut *vm, v, "seed.troop_levels")?;
    }
    if let Some(v) = obj.get("troop_gold") {
        seed.troop_gold = seed_int_map(&mut *vm, v, "seed.troop_gold")?;
    }
    if let Some(v) = obj.get("item_names") {
        seed.item_names = seed_string_map(&mut *vm, v, "seed.item_names")?;
    }
    if let Some(v) = obj.get("item_name_plurals") {
        seed.item_name_plurals = seed_string_map(&mut *vm, v, "seed.item_name_plurals")?;
    }
    if let Some(v) = obj.get("troop_name_plurals") {
        seed.troop_name_plurals = seed_string_map(&mut *vm, v, "seed.troop_name_plurals")?;
    }
    if let Some(v) = obj.get("quest_names") {
        seed.quest_names = seed_string_map(&mut *vm, v, "seed.quest_names")?;
    }
    if let Some(v) = obj.get("info_page_names") {
        seed.info_page_names = seed_string_map(&mut *vm, v, "seed.info_page_names")?;
    }
    if let Some(v) = obj.get("class_names") {
        seed.class_names = seed_string_map(&mut *vm, v, "seed.class_names")?;
    }
    if let Some(v) = obj.get("prop_instance_positions") {
        let items = v
            .as_array()
            .ok_or("seed.prop_instance_positions is not an array")?;
        for item in items {
            let tuple = item.as_array().filter(|t| t.len() == 6).ok_or_else(|| {
                format!("seed.prop_instance_positions entry {item} is not a [kind, instance_no, x_um, y_um, z_um, rot_z_deg] 6-tuple")
            })?;
            let kind = resolve_seed_id(vm, &tuple[0], "seed.prop_instance_positions kind")?;
            let instance_no = resolve_seed_id(vm, &tuple[1], "seed.prop_instance_positions instance_no")?;
            let pos = Pos {
                x_um: seed_int(&tuple[2], "seed.prop_instance_positions x_um")?,
                y_um: seed_int(&tuple[3], "seed.prop_instance_positions y_um")?,
                z_um: seed_int(&tuple[4], "seed.prop_instance_positions z_um")?,
                rot_z_deg: seed_int(&tuple[5], "seed.prop_instance_positions rot_z_deg")?,
            };
            seed.prop_instance_positions.insert((kind, instance_no), pos);
        }
    }
    if let Some(v) = obj.get("relations") {
        let items = v
            .as_array()
            .ok_or("seed.relations is not an array")?;
        for item in items {
            let triple = item.as_array().filter(|triple| triple.len() == 3).ok_or_else(|| {
                format!("seed.relations entry {item} is not a [faction_1, faction_2, value] triple")
            })?;
            let faction_1 = resolve_seed_id(vm, &triple[0], "seed.relations faction_1")?;
            let faction_2 = resolve_seed_id(vm, &triple[1], "seed.relations faction_2")?;
            let value = seed_int(&triple[2], "seed.relations value")?;
            seed.relations.insert((faction_1, faction_2), value);
        }
    }
    Ok(seed)
}

/// Checks the raw scenario text for a second top-level `"seed"` object.
/// Parsing into a `Value` would silently keep only the last one, so the
/// duplicate is detected on the text first; any other shape (not an
/// object, broken JSON) reports `false` and the normal parse decides.
struct TopLevelSeedCheck {
    duplicate_seed: bool,
}

impl<'de> serde::Deserialize<'de> for TopLevelSeedCheck {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct CheckVisitor;

        impl<'de> Visitor<'de> for CheckVisitor {
            type Value = TopLevelSeedCheck;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut seen_seed = false;
                let mut duplicate_seed = false;
                while let Some((key, _)) = map.next_entry::<String, IgnoredAny>()? {
                    if key == "seed" {
                        duplicate_seed = duplicate_seed || seen_seed;
                        seen_seed = true;
                    }
                }
                Ok(TopLevelSeedCheck { duplicate_seed })
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_string<E>(self, _: String) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(TopLevelSeedCheck { duplicate_seed: false })
            }
        }

        deserializer.deserialize_any(CheckVisitor)
    }
}

fn has_duplicate_top_level_seed(text: &str) -> bool {
    serde_json::from_str::<TopLevelSeedCheck>(text)
        .map(|check| check.duplicate_seed)
        .unwrap_or(false)
}

/// The closing `state` line: the original keys unchanged plus the Vm
/// fields `uw sim` used to hide (W7-15 K5), in the shapes documented at
/// the top of this module. Integer-keyed maps become JSON objects with
/// decimal string keys; tuple values become arrays/objects as documented.
fn state_value(vm: &Vm) -> Value {
    let mut visitors = serde_json::Map::new();
    for (entry, (troop, dna)) in &vm.visitors {
        visitors.insert(entry.to_string(), json!({"troop": troop, "dna": dna}));
    }
    let mut troop_factions = serde_json::Map::new();
    for (troop, faction) in &vm.troop_factions {
        troop_factions.insert(troop.to_string(), json!(faction));
    }
    let mut troop_levels = serde_json::Map::new();
    for (troop, level) in &vm.troop_levels {
        troop_levels.insert(troop.to_string(), json!(level));
    }
    let mut troop_gold = serde_json::Map::new();
    for (troop, amount) in &vm.troop_gold {
        troop_gold.insert(troop.to_string(), json!(amount));
    }
    let string_map = |map: &BTreeMap<i64, String>| {
        let mut out = serde_json::Map::new();
        for (id, text) in map {
            out.insert(id.to_string(), json!(text));
        }
        out
    };
    let mut troop_items = serde_json::Map::new();
    for (troop, items) in &vm.troop_items {
        let pairs: Vec<Value> = items.iter().map(|(item, modifier)| json!([item, modifier])).collect();
        troop_items.insert(troop.to_string(), Value::Array(pairs));
    }
    let mut overlays = serde_json::Map::new();
    for (id, o) in &vm.overlays {
        overlays.insert(
            id.to_string(),
            json!({
                "kind": o.kind,
                "text": o.text,
                "mesh": o.mesh,
                "value": o.value,
                "value2": o.value2,
                "display": o.display,
                "container": o.container,
                "position": {
                    "x_um": o.position.x_um,
                    "y_um": o.position.y_um,
                    "z_um": o.position.z_um,
                    "rot_z_deg": o.position.rot_z_deg,
                },
            }),
        );
    }
    let mut tableau_calls = Vec::new();
    for call in &vm.tableau_calls {
        let position = |p: &Option<uw_sim::Pos>| {
            p.map(|p| json!({"x_um": p.x_um, "y_um": p.y_um, "z_um": p.z_um, "rot_z_deg": p.rot_z_deg}))
        };
        tableau_calls.push(json!({
            "op": call.op,
            "args": call.args,
            "position": position(&call.position),
            "position2": position(&call.position2),
        }));
    }
    let mut note_tableau_meshes = serde_json::Map::new();
    for ((kind, owner), mat) in &vm.note_tableau_meshes {
        note_tableau_meshes.insert(format!("{kind}:{owner}"), json!(mat));
    }
    let mut prop_instances = serde_json::Map::new();
    for (handle, p) in &vm.prop_instances {
        let pos = |p: &uw_sim::Pos| {
            json!({"x_um": p.x_um, "y_um": p.y_um, "z_um": p.z_um, "rot_z_deg": p.rot_z_deg})
        };
        prop_instances.insert(
            handle.to_string(),
            json!({
                "kind": p.kind,
                "instance_no": p.instance_no,
                "position": pos(&p.position),
                "starting_position": pos(&p.starting_position),
                "scale": p.scale,
                "visible": p.visible,
                "hit_points": p.hit_points,
                "cur_hit_points": p.cur_hit_points,
                "team": p.team,
                "animating": p.animating,
            }),
        );
    }
    let cam = &vm.mission_cam_target_position;
    json!({
        "event": "state",
        "globals": vm.globals.to_map(),
        "trigger_result": vm.trigger_result,
        "steps": vm.steps,
        "log_messages": vm
            .log_messages
            .iter()
            .map(|(text, color)| json!({"text": text, "color": color}))
            .collect::<Vec<Value>>(),
        "visitors": visitors,
        "camera": {
            "mode": vm.mission_cam_mode,
            "mode_duration": vm.mission_cam_mode_duration,
            "mode_value": vm.mission_cam_mode_value,
            "target_position": {
                "x_um": cam.x_um,
                "y_um": cam.y_um,
                "z_um": cam.z_um,
                "rot_z_deg": cam.rot_z_deg,
            },
            "target_register": vm.mission_cam_target_register,
            "animate_duration": vm.mission_cam_animate_duration,
            "animate_value": vm.mission_cam_animate_value,
        },
        "current_presentation": vm.current_presentation,
        "presentation_duration": vm.presentation_duration,
        "current_menu": vm.current_menu,
        "relations": vm
            .relations
            .iter()
            .map(|((faction_1, faction_2), value)| {
                json!({"faction_1": faction_1, "faction_2": faction_2, "value": value})
            })
            .collect::<Vec<Value>>(),
        "troop_factions": troop_factions,
        "troop_levels": troop_levels,
        "troop_gold": troop_gold,
        "item_names": string_map(&vm.item_names),
        "item_name_plurals": string_map(&vm.item_name_plurals),
        "troop_name_plurals": string_map(&vm.troop_name_plurals),
        "quest_names": string_map(&vm.quest_names),
        "info_page_names": string_map(&vm.info_page_names),
        "class_names": string_map(&vm.class_names),
        "overlays": overlays,
        "container_overlay": vm.container_overlay,
        "object_details_visible": vm.object_details_visible,
        "tableau_calls": tableau_calls,
        "tableau_background_color": vm.tableau_background_color,
        "tableau_ambient_light": vm.tableau_ambient_light,
        "tableau_camera_position": {
            "x_um": vm.tableau_camera_position.x_um,
            "y_um": vm.tableau_camera_position.y_um,
            "z_um": vm.tableau_camera_position.z_um,
            "rot_z_deg": vm.tableau_camera_position.rot_z_deg,
        },
        "tableau_camera_parameters": vm.tableau_camera_parameters,
        "tableau_alpha_mask": vm.tableau_alpha_mask,
        "tableau_override_flags": vm.tableau_override_flags,
        "tableau_override_items": vm.tableau_override_items,
        "tableau_materials_set": vm
            .tableau_materials_set
            .iter()
            .map(|(kind, mat, instance)| json!([kind, mat, instance]))
            .collect::<Vec<Value>>(),
        "note_tableau_meshes": note_tableau_meshes,
        "prop_instances": prop_instances,
        "troop_items": troop_items,
    })
}

/// Emits one `warning` event naming every symbol the host never bound (a typo'd troop or
/// party name in an op list mints a fresh id silently in the Vm; the scenario author has to
/// see it). Seeded/bound names are removed from the list by `bind_name`, so only genuinely
/// unbound names remain.
fn emit_unbound_names(vm: &Vm) {
    if !vm.unbound_names.is_empty() {
        emit(&json!({"event": "warning", "unbound_names": vm.unbound_names}));
    }
}

/// Emits `message` events for every `display_message` queued since `seen`.
fn drain_messages(vm: &Vm, seen: &mut usize) {
    while *seen < vm.messages.len() {
        let (text, color) = &vm.messages[*seen];
        emit(&json!({"event": "message", "text": text, "color": color}));
        *seen += 1;
    }
}

/// The `uw sim --list` payload (ROADMAP H5): the classes `uw_sim` actually
/// executes, name by name, plus the sim-only names no kit op backs. Every
/// other kit operation refuses loudly instead of passing silently, so the
/// list is the whole boundary — there is no hidden third category.
fn list_value() -> Value {
    let classes: Vec<Value> = uw_sim::op_classes()
        .iter()
        .map(|(label, ops)| json!({"class": label, "count": ops.len(), "ops": ops}))
        .collect();
    let mut fidelity: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for op in uw_sim::supported_ops() {
        fidelity.entry(uw_sim::fidelity::fidelity(op).name()).or_default().push(op);
    }
    json!({
        "event": "list",
        "fidelity": fidelity,
        "supported_ops": uw_sim::supported_ops().len(),
        "classified_ops": uw_sim::op_classes().iter().map(|(_, ops)| ops.len()).sum::<usize>(),
        "sim_only_ops": uw_sim::sim_only_ops(),
        "classes": classes,
        "unsupported": "every other kit operation answers an UnsupportedOp error; game-owned state is never guessed",
    })
}

pub fn cmd(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) == Some("--list") {
        emit(&list_value());
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--ui") {
        return run_ui_cmd(&args[1..]);
    }
    let Some(file) = args.first() else {
        eprintln!("usage: uw sim <scenario.json> | uw sim --list | uw sim --ui <project>");
        return ExitCode::FAILURE;
    };
    emit(&json!({"event": "start", "file": file}));
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return fail_done(format!("{file}: {e}")),
    };
    let scenario: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return fail_done(format!("{file}: invalid JSON: {e}")),
    };
    if has_duplicate_top_level_seed(&text) {
        return fail_done(format!(
            "{file}: duplicate \"seed\" object: a scenario may carry only one \
             top-level \"seed\" (it is applied once, at scenario start)"
        ));
    }
    run_scenario(&scenario)
}

fn run_scenario(scenario: &Value) -> ExitCode {
    let mut vm = Vm::new();
    let mut seen = 0usize;
    let result = (|| -> Result<(), String> {
        // Seed first, always: resolve every seeded symbol on this fresh Vm,
        // build the Seed from those ids and apply it before any op runs.
        // A decode error here aborts before `run`/`calls`, so no partial run.
        if let Some(seed) = scenario.get("seed") {
            let seed = decode_seed(&mut vm, seed)?;
            vm.apply_seed(seed);
        }
        if let Some(globals) = scenario.get("globals") {
            let globals = globals.as_object().ok_or("globals is not an object")?;
            for (name, value) in globals {
                let n = value.as_i64().ok_or_else(|| format!("global {name} is not an integer"))?;
                vm.set_global(name, n);
            }
        }
        if let Some(scripts) = scenario.get("scripts") {
            let scripts = scripts.as_object().ok_or("scripts is not an object")?;
            for (name, ops) in scripts {
                vm.add_script(name, parse_ops(ops, &format!("script {name}"))?);
            }
        }
        if let Some(run) = scenario.get("run") {
            let ops = parse_ops(run, "run")?;
            vm.run_ops(&ops).map_err(|e| e.to_string())?;
            drain_messages(&vm, &mut seen);
        }
        if let Some(calls) = scenario.get("calls") {
            let calls = calls.as_array().ok_or("calls is not an array")?;
            for call in calls {
                let script = call
                    .get("script")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("call {call} has no script name"))?;
                let mut params = Vec::new();
                if let Some(p) = call.get("params") {
                    let p = p.as_array().ok_or("call params is not an array")?;
                    for v in p {
                        params.push(v.as_i64().ok_or_else(|| format!("param {v} is not an integer"))?);
                    }
                }
                vm.call(script, &params).map_err(|e| e.to_string())?;
                drain_messages(&vm, &mut seen);
            }
        }
        Ok(())
    })();
    if let Err(message) = result {
        drain_messages(&vm, &mut seen);
        emit_unbound_names(&vm);
        return fail_done(message);
    }
    drain_messages(&vm, &mut seen);
    emit_unbound_names(&vm);
    emit(&state_value(&vm));
    let mut done = json!({"event": "done", "status": "ok", "steps": vm.steps});
    if !vm.unbound_names.is_empty() {
        done["unbound_names"] = json!(vm.unbound_names);
    }
    emit(&done);
    ExitCode::SUCCESS
}

// --------------------------------------------------------------------------- `uw sim --ui <project>`

fn run_ui_cmd(args: &[String]) -> ExitCode {
    let Some(project) = args.first() else {
        eprintln!("usage: uw sim --ui <project>");
        return ExitCode::FAILURE;
    };
    if args.len() > 1 {
        eprintln!("usage: uw sim --ui <project>");
        return ExitCode::FAILURE;
    }
    emit(&json!({"event": "ui_start", "project": project}));
    match ui_project_report(project) {
        Ok((screens, done)) => {
            for screen in screens {
                emit(&screen);
            }
            emit(&done);
            ExitCode::SUCCESS
        }
        Err(message) => fail_done(message),
    }
}

/// Converts one compiler argument to the simulator argument.
fn ui_sim_arg(arg: &uw_core::Arg) -> Arg {
    match arg {
        uw_core::Arg::Int(n) => Arg::Int(*n),
        uw_core::Arg::Local(s) => Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => Arg::Reg(*r),
        uw_core::Arg::Name(s) => Arg::Name(s.clone()),
        uw_core::Arg::ScriptIndex(s) => Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => Arg::Text(s.clone()),
    }
}

/// Converts one compiler operation list to simulator operations.
fn ui_sim_ops(ops: &[uw_core::Op]) -> Vec<Op> {
    ops.iter()
        .map(|op| Op {
            name: op.name.clone(),
            args: op.args.iter().map(ui_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

/// Fresh VM for one screen: every lowered script where the engine keeps it, the `game_start`
/// appends (global initializers) run, and every `screen` registered with its triggers — the same
/// loader shape as `tests/common/bridge.rs`.
fn boot_ui_vm(lowered: &uw_core::Lowered) -> Result<Vm, String> {
    let mut vm = Vm::new();
    vm.step_limit = 20_000_000;
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), ui_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            let sim_ops = ui_sim_ops(ops);
            vm.run_ops(&sim_ops).map_err(|e| format!("game_start append: {e}"))?;
        }
    }
    for (table, id, body) in &lowered.overrides {
        if table == "scripts" {
            vm.add_script(id.clone(), ui_sim_ops(body.as_deref().unwrap_or(&[])));
        }
    }
    for (name, ops) in &lowered.script_prepends {
        vm.add_script(format!("__before_{name}"), ui_sim_ops(ops));
    }
    for (name, ops) in &lowered.script_appends {
        if name != "game_start" {
            vm.add_script(format!("__after_{name}"), ui_sim_ops(ops));
        }
    }
    for p in &lowered.presentations {
        let id = vm.resolve_name(&format!("prsnt_{}", p.name));
        let find = |ti: &str| {
            p.others
                .iter()
                .find(|(name, _)| name == ti)
                .map(|(_, ops)| ui_sim_ops(ops))
                .unwrap_or_default()
        };
        vm.register_presentation(
            id,
            uw_sim::PresentationTriggers {
                on_load: ui_sim_ops(&p.on_load),
                on_run: ui_sim_ops(&p.on_run),
                on_event_state_change: find("ti_on_presentation_event_state_change"),
                on_mouse_enter_leave: find("ti_on_presentation_mouse_enter_leave"),
                on_mouse_press: find("ti_on_presentation_mouse_press"),
            },
        );
    }
    Ok(vm)
}

fn round6(value: f64) -> f64 {
    let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn ui_rect_json(rect: uw_sim::ui::Rect) -> Value {
    json!([
        round6(rect.left),
        round6(rect.bottom),
        round6(rect.right),
        round6(rect.top),
    ])
}

fn hex_colour(rgb: u32) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

/// One `ui_screen` NDJSON value from a layout report (pure function: unit-tested).
fn ui_screen_value(
    screen: &str,
    layout: &uw_sim::ui::ScreenLayout,
    warnings: &[String],
) -> Value {
    let offscreen: Vec<Value> = layout
        .offscreen
        .iter()
        .map(|o| {
            json!({
                "id": o.id,
                "kind": o.kind,
                "text": o.text,
                "rect": ui_rect_json(o.rect),
                "sides": o.sides.iter().map(|side| side.as_str()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let overlaps: Vec<Value> = layout
        .overlaps
        .iter()
        .map(|o| {
            json!({
                "below": o.below,
                "above": o.above,
                "below_kind": o.below_kind,
                "above_kind": o.above_kind,
                "below_text": o.below_text,
                "above_text": o.above_text,
                "rect": ui_rect_json(o.intersection),
            })
        })
        .collect();
    let black_on_dark: Vec<Value> = layout
        .black_on_dark
        .iter()
        .map(|b| {
            json!({
                "id": b.id,
                "kind": b.kind,
                "text": b.text,
                "rect": ui_rect_json(b.rect),
                "text_color": hex_colour(b.text_color),
                "background": hex_colour(b.background),
            })
        })
        .collect();
    json!({
        "event": "ui_screen",
        "screen": screen,
        "counts": {
            "visible": layout.visible_count(),
            "offscreen": offscreen.len(),
            "overlaps": overlaps.len(),
            "black_on_dark": black_on_dark.len(),
        },
        "offscreen": offscreen,
        "overlaps": overlaps,
        "black_on_dark": black_on_dark,
        "warnings": warnings,
    })
}

/// Lowers the project at `project` (read-only: no lock is written) and lays out every screen.
/// Returns the `ui_screen` events (sorted by screen name) and the closing `done` summary.
fn ui_project_report(project: &str) -> Result<(Vec<Value>, Value), String> {
    ui_project_report_with_atlas(project, None)
}

/// [`ui_project_report`] with an explicit atlas override (tests pin the checked-in fixture atlas).
fn ui_project_report_with_atlas(
    project: &str,
    atlas_override: Option<PathBuf>,
) -> Result<(Vec<Value>, Value), String> {
    let given = PathBuf::from(project);
    if !given.is_dir() {
        return Err(format!("{project}: not a folder"));
    }
    let dir = crate::enter_home(&given).map_err(|e| format!("{project}: {e}"))?;
    let dir = dir.canonicalize().unwrap_or(dir);
    let dir = match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    };
    match crate::detect_project(&dir)? {
        crate::ProjectKind::Core => {}
        _ => {
            return Err(format!(
                "{project}: uw sim --ui needs a core UW project (an entry file such as main.uw)"
            ));
        }
    }
    let atlas_path = crate::atlas_path(atlas_override)?;
    let atlas = uw_atlas::Atlas::from_path(&atlas_path)
        .map_err(|error| format!("{}: {error}", atlas_path.display()))?;
    let lock_path = dir.join("slots.lock");
    let lock = match std::fs::read_to_string(&lock_path) {
        Ok(text) => uw_core::slots::SlotLock::parse(&text)
            .map_err(|message| format!("{}: {message}", lock_path.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => uw_core::slots::SlotLock::new(),
        Err(e) => return Err(format!("{}: {e}", lock_path.display())),
    };
    let lowered = crate::core_build::lower_project(&dir, &atlas, &lock, false).map_err(|problems| {
        problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    // Boot once to fail early when the lowered program cannot initialise; each screen then runs
    // on its own fresh boot so one screen's state changes cannot leak into the next.
    boot_ui_vm(&lowered).map_err(|e| format!("{project}: cannot start simulation: {e}"))?;
    let calibration = uw_sim::ui::Calibration::embedded();
    let mut presentations: Vec<&uw_core::Presentation> = lowered.presentations.iter().collect();
    presentations.sort_by(|a, b| a.name.cmp(&b.name));
    let mut screens = Vec::with_capacity(presentations.len());
    let (mut total_offscreen, mut total_overlaps, mut total_dark) = (0usize, 0usize, 0usize);
    let mut with_issues: Vec<String> = Vec::new();
    for p in &presentations {
        let screen_name = format!("prsnt_{}", p.name);
        let mut vm = boot_ui_vm(&lowered)
            .map_err(|e| format!("{project}: cannot start simulation: {e}"))?;
        let mut warnings = Vec::new();
        let open = [Op::new("start_presentation", vec![Arg::Name(screen_name.clone())])];
        if let Err(error) = vm.run_ops(&open) {
            warnings.push(format!("on load: {error}"));
        }
        if let Err(error) = vm.presentation_frame(0) {
            warnings.push(format!("on run: {error}"));
        }
        let id = vm.resolve_name(&screen_name);
        let overlays = vm.presentation_overlays(id);
        let layout = uw_sim::ui::layout_overlays(calibration, overlays);
        if layout.has_issues() {
            with_issues.push(screen_name.clone());
        }
        total_offscreen += layout.offscreen.len();
        total_overlaps += layout.overlaps.len();
        total_dark += layout.black_on_dark.len();
        screens.push(ui_screen_value(&screen_name, &layout, &warnings));
    }
    let done = json!({
        "event": "done",
        "status": "ok",
        "screens": presentations.len(),
        "offscreen": total_offscreen,
        "overlaps": total_overlaps,
        "black_on_dark": total_dark,
        "screens_with_issues": with_issues,
    });
    Ok((screens, done))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn list_value_reports_every_supported_op_once() {
        let list = super::list_value();
        assert_eq!(list["event"], "list");
        assert_eq!(list["supported_ops"], uw_sim::supported_ops().len());
        assert_eq!(list["sim_only_ops"], json!(["str_store_result_string"]));
        let classes = list["classes"].as_array().expect("classes array");
        assert_eq!(classes.len(), 35, "the 35 supported_ops groups");
        let mut names: Vec<String> = Vec::new();
        for class in classes {
            let ops = class["ops"].as_array().expect("ops array");
            assert_eq!(class["count"], ops.len(), "{class} count matches its ops");
            names.extend(ops.iter().map(|o| o.as_str().expect("op name").to_owned()));
        }
        assert_eq!(list["classified_ops"], names.len());
        names.extend(
            list["sim_only_ops"]
                .as_array()
                .expect("sim_only_ops array")
                .iter()
                .map(|o| o.as_str().expect("op name").to_owned()),
        );
        names.sort_unstable();
        let mut supported: Vec<String> =
            uw_sim::supported_ops().iter().map(|s| s.to_string()).collect();
        supported.sort_unstable();
        assert_eq!(names, supported, "classes + sim-only list every supported op exactly once");
    }

    #[test]
    fn args_read_by_prefix() {
        assert_eq!(parse_arg(&json!(7)).unwrap(), Arg::Int(7));
        assert_eq!(parse_arg(&json!(":x")).unwrap(), Arg::Local(":x".into()));
        assert_eq!(parse_arg(&json!("$g_old")).unwrap(), Arg::Global("$g_old".into()));
        assert_eq!(parse_arg(&json!("reg3")).unwrap(), Arg::Reg(3));
        assert_eq!(parse_arg(&json!("@hi {reg0}")).unwrap(), Arg::Text("@hi {reg0}".into()));
        assert_eq!(parse_arg(&json!("trp_player")).unwrap(), Arg::Name("trp_player".into()));
        assert_eq!(parse_arg(&json!("reginald")).unwrap(), Arg::Name("reginald".into()));
        assert_eq!(parse_arg(&json!("reg")).unwrap(), Arg::Name("reg".into()));
        assert!(parse_arg(&json!("reg999")).is_err());
        assert!(parse_arg(&json!(true)).is_err());
    }

    #[test]
    fn op_flag_prefixes_strip_in_either_order() {
        for name in ["neg|this_or_next|eq", "this_or_next|neg|eq"] {
            let op = parse_op(&json!([name, "reg0", 1])).unwrap();
            assert_eq!(op.name, "eq", "{name}");
            assert!(op.neg && op.this_or_next, "{name}");
        }
        let plain = parse_op(&json!(["eq", "reg0", 1])).unwrap();
        assert_eq!(plain.name, "eq");
        assert!(!plain.neg && !plain.this_or_next);
    }

    #[test]
    fn state_value_keeps_old_keys_and_adds_vm_fields() {
        let mut vm = Vm::new();
        vm.set_global("$g_x", 18);
        vm.trigger_result = 1;
        vm.steps = 7;
        vm.log_messages.push(("alliance formed".into(), 255));
        vm.visitors.insert(11, (42, "dna-text".into()));
        vm.mission_cam_mode = 1;
        vm.mission_cam_mode_duration = 10;
        vm.mission_cam_mode_value = 2;
        vm.mission_cam_target_position = uw_sim::Pos { x_um: 100_000, y_um: 2_400_000, z_um: 350_000, rot_z_deg: 90 };
        vm.mission_cam_target_register = 37;
        vm.mission_cam_animate_duration = 3000;
        vm.mission_cam_animate_value = 1;
        vm.current_presentation = Some(9);
        vm.presentation_duration = 250;
        vm.current_menu = Some(3);
        vm.set_relation(1, 2, 40);
        vm.set_troop_faction(10, 1);
        vm.troop_items.insert(10, vec![(20, 5), (21, 0)]);

        let state = state_value(&vm);
        // Pre-existing keys: same names, same shapes (additive-only change).
        assert_eq!(state["event"], "state");
        assert_eq!(state["globals"], json!({"$g_x": 18}));
        assert_eq!(state["trigger_result"], 1);
        assert_eq!(state["steps"], 7);
        // New keys, mirroring the Vm fields.
        assert_eq!(state["log_messages"], json!([{"text": "alliance formed", "color": 255}]));
        assert_eq!(state["visitors"], json!({"11": {"troop": 42, "dna": "dna-text"}}));
        assert_eq!(
            state["camera"],
            json!({
                "mode": 1,
                "mode_duration": 10,
                "mode_value": 2,
                "target_position": {"x_um": 100_000, "y_um": 2_400_000, "z_um": 350_000, "rot_z_deg": 90},
                "target_register": 37,
                "animate_duration": 3000,
                "animate_value": 1,
            })
        );
        assert_eq!(state["current_presentation"], 9);
        assert_eq!(state["presentation_duration"], 250);
        assert_eq!(state["current_menu"], 3);
        assert_eq!(state["relations"], json!([{"faction_1": 1, "faction_2": 2, "value": 40}]));
        assert_eq!(state["troop_factions"], json!({"10": 1}));
        assert_eq!(state["troop_items"], json!({"10": [[20, 5], [21, 0]]}));
    }

    #[test]
    fn state_value_reports_empty_vm_fields_instead_of_dropping_keys() {
        let state = state_value(&Vm::new());
        assert_eq!(state["globals"], json!({}));
        assert_eq!(state["trigger_result"], 0);
        assert_eq!(state["steps"], 0);
        assert_eq!(state["log_messages"], json!([]));
        assert_eq!(state["visitors"], json!({}));
        assert_eq!(state["camera"]["mode"], 0);
        assert_eq!(state["camera"]["target_register"], 0);
        assert_eq!(state["camera"]["target_position"], json!({"x_um": 0, "y_um": 0, "z_um": 0, "rot_z_deg": 0}));
        assert!(state["current_presentation"].is_null(), "unset presentation is null: {state}");
        assert_eq!(state["presentation_duration"], 0);
        assert!(state["current_menu"].is_null(), "unset menu is null: {state}");
        assert_eq!(state["relations"], json!([]));
        assert_eq!(state["troop_factions"], json!({}));
        assert_eq!(state["troop_items"], json!({}));
    }

    #[test]
    fn seed_resolves_first_in_fixed_order_and_ints_pass_through() {
        // The ordering proof: seeded symbols take the deterministic ids
        // (built-ins 0, auto from 1000 in first-resolve order) ahead of any
        // name an op resolves later, and plain integers consume nothing.
        let mut vm = Vm::new();
        let seed = decode_seed(
            &mut vm,
            &json!({
                "hero_troops": [42, "trp_player", "trp_knight"],
                "quest_active": ["qst_cause"],
                "quest_succeeded": [7],
                "agent_positions": {
                    "agent_bob": {"x_um": 1, "y_um": 2, "z_um": 3, "rot_z_deg": 90},
                    "9": {"x_um": 0, "y_um": 0, "z_um": 0, "rot_z_deg": 0}
                },
                "troop_factions": {"trp_knight": "fac_kingdom_1"},
                "relations": [["fac_kingdom_1", "fac_kingdom_2", 30], [1, 2, -5]]
            }),
        )
        .unwrap();
        assert_eq!(seed.hero_troops, BTreeSet::from([0, 42, 1000]), "built-in 0, int untouched, first auto id");
        assert_eq!(seed.quest_active, BTreeSet::from([1001]));
        assert_eq!(seed.quest_succeeded, BTreeSet::from([7]));
        assert_eq!(
            seed.agent_positions.get(&1002),
            Some(&Pos { x_um: 1, y_um: 2, z_um: 3, rot_z_deg: 90 }),
            "numeric key 9 consumed nothing; agent_bob took the next auto id"
        );
        assert_eq!(seed.agent_positions.get(&9), Some(&Pos::default()));
        assert_eq!(seed.troop_factions, BTreeMap::from([(1000, 1003)]));
        assert_eq!(seed.relations.get(&(1003, 1004)), Some(&30));
        assert_eq!(seed.relations.get(&(1, 2)), Some(&-5));
        assert_eq!(vm.resolve_name("fac_op_only"), 1005, "seed resolution consumed 1000..=1004 first");
        assert_eq!(vm.resolve_name("p_main_party"), 0, "built-ins stay 0");
    }

    #[test]
    fn seed_int_maps_resolve_keys_in_lexicographic_order() {
        let seed = decode_seed(
            &mut Vm::new(),
            &json!({
                "troop_levels": {"trp_b": 5, "trp_a": 2, "9": 1},
                "troop_gold": {"trp_a": 90},
            }),
        )
        .unwrap();
        // Lexicographic key order: "9" passes through as 9, then trp_a and
        // trp_b take the first auto-ids in sorted order; troop_gold resolves
        // after troop_levels and reuses trp_a's binding.
        assert_eq!(seed.troop_levels, BTreeMap::from([(9, 1), (1000, 2), (1001, 5)]));
        assert_eq!(seed.troop_gold, BTreeMap::from([(1000, 90)]));
        // Amounts are plain integers only: a symbolic amount is a decode error.
        assert!(decode_seed(&mut Vm::new(), &json!({"troop_gold": {"trp_a": "lots"}})).is_err());
    }

    #[test]
    fn seed_string_maps_resolve_ids_and_require_string_values() {
        let seed = decode_seed(
            &mut Vm::new(),
            &json!({
                "item_names": {"itm_sword": "Kilic", "7": "Kalkan"},
                "quest_names": {"qst_escort": "Eskort"},
            }),
        )
        .unwrap();
        // item_names resolves first (lexicographic keys): "7" passes through,
        // itm_sword takes the first auto-id; quest_names then binds its key.
        assert_eq!(seed.item_names, BTreeMap::from([(7, "Kalkan".to_owned()), (1000, "Kilic".to_owned())]));
        assert_eq!(seed.quest_names, BTreeMap::from([(1001, "Eskort".to_owned())]));
        assert!(decode_seed(&mut Vm::new(), &json!({"item_names": {"itm_x": 5}})).is_err());
    }

    #[test]
    fn seed_prop_instance_positions_resolve_kind_and_instance_ids() {
        let seed = decode_seed(
            &mut Vm::new(),
            &json!({
                "prop_instance_positions": [["spr_door", 2, 7000, 0, 0, 90], [41, 0, 1, 2, 3, 4]],
            }),
        )
        .unwrap();
        // Array order: spr_door takes the first auto-id (1000), plain 41 passes through.
        assert_eq!(
            seed.prop_instance_positions,
            BTreeMap::from([
                ((1000, 2), Pos { x_um: 7000, y_um: 0, z_um: 0, rot_z_deg: 90 }),
                ((41, 0), Pos { x_um: 1, y_um: 2, z_um: 3, rot_z_deg: 4 }),
            ])
        );
        assert!(decode_seed(&mut Vm::new(), &json!({"prop_instance_positions": [[1, 2, 3]]})).is_err());
    }

    #[test]
    fn seed_unknown_keys_are_rejected_listing_the_valid_ones() {
        let err = decode_seed(&mut Vm::new(), &json!({"heroes": [], "agent_positionz": {}}))
            .unwrap_err();
        assert!(err.contains("heroes") && err.contains("agent_positionz"), "{err}");
        for key in SEED_KEYS {
            assert!(err.contains(key), "error lists valid key {key}: {err}");
        }
        // Unknown keys inside a position object are rejected the same way.
        let err = decode_seed(
            &mut Vm::new(),
            &json!({"agent_positions": {"7": {"x_um": 0, "y_um": 0, "z_um": 0, "rot_z_deg": 0, "w_um": 1}}}),
        )
        .unwrap_err();
        assert!(err.contains("w_um") && err.contains("x_um"), "{err}");
    }

    #[test]
    fn seed_wrong_types_are_decode_errors() {
        let cases = [
            json!([]),
            json!("seed"),
            json!({"hero_troops": "trp_knight"}),
            json!({"hero_troops": [true]}),
            json!({"hero_troops": [1.5]}),
            json!({"hero_troops": [""]}),
            json!({"quest_active": [[]]}),
            json!({"agent_positions": []}),
            json!({"agent_positions": {"7": {"x_um": 1}}}),
            json!({"agent_positions": {"7": {"x_um": "1", "y_um": 2, "z_um": 3, "rot_z_deg": 0}}}),
            json!({"troop_factions": {"trp_knight": true}}),
            json!({"relations": [["fac_a", "fac_b"]]}),
            json!({"relations": [["fac_a", "fac_b", "lots"]]}),
            json!({"relations": {"fac_a": 1}}),
        ];
        for case in &cases {
            assert!(decode_seed(&mut Vm::new(), case).is_err(), "must reject: {case}");
        }
        let err = decode_seed(&mut Vm::new(), &json!({"hero_troops": "trp_knight"})).unwrap_err();
        assert!(err.contains("seed.hero_troops is not an array"), "{err}");
        let err = decode_seed(
            &mut Vm::new(),
            &json!({"agent_positions": {"7": {"x_um": 1}}}),
        )
        .unwrap_err();
        assert!(err.contains("missing") && err.contains("y_um"), "{err}");
    }

    #[test]
    fn duplicate_top_level_seed_object_is_detected_on_the_text() {
        assert!(has_duplicate_top_level_seed(r#"{"seed": {}, "seed": {}}"#));
        assert!(has_duplicate_top_level_seed(
            r#"{"run": [], "seed": {"hero_troops": [1]}, "calls": [], "seed": {}}"#
        ));
        assert!(!has_duplicate_top_level_seed(r#"{"seed": {}, "run": []}"#));
        assert!(!has_duplicate_top_level_seed(r#"{"seed": {"seed": {}}}"#), "nested seed key is data, not a second seed");
        assert!(!has_duplicate_top_level_seed(r#"{"scripts": {"seed": []}, "seed": {}}"#), "a script named seed is not a seed object");
        assert!(!has_duplicate_top_level_seed("[1, 2]"));
        assert!(!has_duplicate_top_level_seed("{not json"), "broken JSON falls through to the parse error");
    }

    #[test]
    fn prefixed_op_names_unpack() {
        let op = parse_op(&json!(["neg|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", true, false));
        let op = parse_op(&json!(["this_or_next|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", false, true));
    }

    #[test]
    fn ui_screen_value_lists_counts_and_findings_with_colours() {
        use uw_sim::ui::{layout_overlays, Calibration};
        use uw_sim::{Overlay, Pos};
        let at = |x_um: i64, y_um: i64| Pos { x_um, y_um, z_um: 0, rot_z_deg: 0 };
        // Dark panel across the screen bottom-left, with a default-black text on it and one
        // text spilling past the right edge.
        let panel = Overlay {
            kind: "mesh".into(),
            layer: 1,
            color: 0x202020,
            display: true,
            position: at(0, 0),
            // 40 x 30 raw mesh units = 0.8 x 0.6 screen units (white plane is 1/50 per unit).
            size: Pos { x_um: 40_000_000, y_um: 30_000_000, z_um: 0, rot_z_deg: 0 },
            ..Default::default()
        };
        let black_text = Overlay {
            kind: "text".into(),
            layer: 2,
            text: "Black".into(),
            display: true,
            position: at(200_000, 200_000),
            ..Default::default()
        };
        let offscreen_text = Overlay {
            kind: "text".into(),
            layer: 3,
            text: "Overflowing".into(),
            display: true,
            position: at(990_000, 300_000),
            ..Default::default()
        };
        let layout = layout_overlays(Calibration::embedded(), [&panel, &black_text, &offscreen_text]);
        let value = ui_screen_value("prsnt_demo", &layout, &[]);
        assert_eq!(value["event"], "ui_screen");
        assert_eq!(value["screen"], "prsnt_demo");
        assert_eq!(value["counts"]["visible"], 3);
        assert_eq!(value["counts"]["offscreen"], 1);
        assert_eq!(value["counts"]["black_on_dark"], 1);
        assert_eq!(value["offscreen"][0]["id"], 3);
        assert_eq!(value["offscreen"][0]["sides"], json!(["right"]));
        assert_eq!(value["black_on_dark"][0]["id"], 2);
        assert_eq!(value["black_on_dark"][0]["text_color"], "#000000");
        assert_eq!(value["black_on_dark"][0]["background"], "#202020");
        assert_eq!(value["warnings"], json!([]));
        let rect = value["black_on_dark"][0]["rect"].as_array().expect("rect array");
        assert_eq!(rect.len(), 4);
        assert!((rect[0].as_f64().unwrap() - 0.2).abs() < 1e-6);
    }

    #[test]
    fn ui_flag_rejects_a_missing_folder_as_an_error() {
        let dir = std::env::temp_dir().join(format!("uw-sim-ui-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let err = ui_project_report(&dir.to_string_lossy()).expect_err("missing folder is an error");
        assert!(err.contains("not a folder"), "{err}");
    }

    #[test]
    fn ui_flag_rejects_a_non_core_folder() {
        let dir = std::env::temp_dir().join(format!("uw-sim-ui-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let err = ui_project_report(&dir.to_string_lossy()).expect_err("an empty folder is not a project");
        assert!(err.contains("core UW project"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_flag_lays_out_a_temp_core_project_through_the_real_lowerer() {
        let dir = std::env::temp_dir().join(format!("uw-sim-ui-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("main.uw"),
            r#"screen demo {
    on load {
        let bg = ui.panel(0.1, 0.1, 0.8, 0.7)
        bg.color = #202020
        let t = ui.text("Hello")
        t.position = (0.2, 0.2)
        let b = ui.button("Go")
        b.position = (0.2, 0.3)
        let wide = ui.text("Wide text")
        wide.position = (0.99, 0.7)
        wide.color = #FFFFFF
        let a = ui.text("Same")
        a.position = (0.5, 0.5)
        a.color = #FFFFFF
        let c = ui.text("Same")
        c.position = (0.5, 0.5)
        c.color = #FFFFFF
    }
}
"#,
        )
        .unwrap();
        let atlas = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../uw_core/tests/fixtures/atlas_kit.json")
            .canonicalize()
            .expect("fixture atlas");
        let (screens, done) =
            ui_project_report_with_atlas(&dir.to_string_lossy(), Some(atlas)).expect("project report");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(screens.len(), 1);
        let screen = &screens[0];
        assert_eq!(screen["screen"], "prsnt_uw_main_demo");
        assert_eq!(
            screen["counts"],
            json!({"visible": 6, "offscreen": 1, "overlaps": 1, "black_on_dark": 2}),
            "{screen}"
        );
        assert_eq!(screen["offscreen"][0]["text"], "Wide text");
        assert_eq!(screen["offscreen"][0]["sides"], json!(["right"]));
        assert_eq!(screen["overlaps"][0]["below_text"], "Same");
        assert_eq!(screen["black_on_dark"][0]["text"], "Hello");
        assert_eq!(screen["black_on_dark"][0]["background"], "#202020");
        assert_eq!(screen["black_on_dark"][1]["text"], "Go");
        assert_eq!(done["status"], "ok");
        assert_eq!(done["screens"], 1);
        assert_eq!(done["offscreen"], 1);
        assert_eq!(done["overlaps"], 1);
        assert_eq!(done["black_on_dark"], 2);
        assert_eq!(done["screens_with_issues"], json!(["prsnt_uw_main_demo"]));
    }
}
