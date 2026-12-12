//! F6 slot view (ROADMAP F6, lane SAL-B04): a Native slot access written back as `x.<slot_name>`.
//!
//! ```text
//! (troop_set_slot, "trp_player", slot_troop_renown, 500) → `troop.player.renown = 500`
//! (troop_get_slot, ":x", "trp_player", slot_troop_occupation) → `let x = troop.player.occupation`
//! (party_get_slot, ":x", "p_town_6", slot_town_lord)        → None (raw kit form; see below)
//! (troop_get_slot, ":x", "trp_player", 999)                  → None (unknown slot)
//! ```
//!
//! Slot names, values, and families come from the kit's own slot table
//! (`kit-meta/easy/slots.json`, the same data `lower::kit::kit_slot` reads the other way round),
//! cross-checked against the atlas handed in: an entry counts only when the atlas carries its
//! Native constant at the same value. An alias constant (`slot_troop_courtship_state`, whose
//! canonical easy name is `troop.met`) renders under the canonical name, the only spelling the
//! lowering reads back (`kit_slot` is keyed by easy name).
//!
//! `None` is the honest fallback (the caller keeps the kit's own form, `written: false`): an
//! unknown or ambiguous slot, a dynamic slot index, a digit-leading tail (`troop.2ary_*`, not a
//! readable path part), and a slot whose family is not the operation's own family. That last
//! gate is deliberate: `town`/`center`/`lady`/… slots live in the `party`/`troop` slot spaces
//! (`kit-meta/slot_bases.toml` `[families]`), but the lowering's `kit_slot_target` looks the
//! slot up by the object's kind word and emits `{kind}_get_slot`, so `party.town_6.lord` does
//! not read back today. Rendering it anyway would lie; until the lowering searches the slot
//! space's families, those stay raw. For the same reason there is no `x.slot[n]` spelling here:
//! nothing reads an object index back yet, so an unknown slot is `None`, never an invented name.
//!
//! Integrator wiring (view.rs): build one [`SlotView`] from the atlas, try [`SlotView::line`]
//! before the raw fallback in `Viewer::line`, and [`SlotView::access`] where an argument is
//! rendered as a value. The `render` closure is `Viewer::arg` (object/value text). Two things
//! this file cannot see and the integrator must mind: a UW field shadowing the same tail on the
//! object's kind lowers as the field, not the kit slot (the lowering checks fields first), and
//! a register/global destination is left to F4's naming, so a get into one stays raw.

use std::collections::HashMap;

use serde::Deserialize;
use uw_atlas::Atlas;

use crate::{Arg, Op};

/// The kit's slot table as committed (`uw easy` writes it), the same file `lower::kit` reads.
const SLOTS_JSON: &str = include_str!("../../../kit-meta/easy/slots.json");

#[derive(Debug, Deserialize)]
struct SlotEntry {
    easy: String,
    native: String,
    value: i64,
    family: String,
}

/// The slot vocabulary, filtered to what one atlas actually carries. Build once per atlas.
#[derive(Debug, Default)]
pub struct SlotView {
    /// Native constant (`slot_troop_renown`) → distinct easy names (`troop.renown`).
    by_native: HashMap<String, Vec<String>>,
    /// (`family`, value) → distinct easy names. In the committed table this is never ambiguous
    /// (aliases share one easy name); a table that disagreed would read as `None`, not a guess.
    by_value: HashMap<(String, i64), Vec<String>>,
}

/// The `<family>` of a slot operation and whether it reads (`_get_slot`) or writes
/// (`_set_slot`): `party_template_get_slot` → `("party_template", true)`. `None` for any other
/// operation, including the `*_inventory_slot_modifier` pair (their suffix is not `_slot`).
pub fn slot_op(op_name: &str) -> Option<(&str, bool)> {
    match op_name.strip_suffix("_get_slot") {
        Some(family) => Some((family, true)),
        None => op_name.strip_suffix("_set_slot").map(|family| (family, false)),
    }
}

impl SlotView {
    /// The view over every slot of `kit-meta/easy/slots.json` that `atlas` confirms: the atlas
    /// must carry the Native constant, at the table's value. Data the two disagree on is dropped
    /// (the slot then reads as unknown, never as the wrong name).
    pub fn new(atlas: &Atlas) -> SlotView {
        let mut view = SlotView::default();
        for entry in serde_json::from_str::<Vec<SlotEntry>>(SLOTS_JSON).unwrap_or_default() {
            let Some(constant) = atlas.constant(&entry.native) else { continue };
            if constant.value.as_i64() != Some(entry.value) {
                continue; // the atlas and the slot table disagree: trust neither spelling
            }
            push_distinct(&mut view.by_native, entry.native.clone(), entry.easy.clone());
            push_distinct(&mut view.by_value, (entry.family, entry.value), entry.easy);
        }
        view
    }

    /// `<object>.<slot_name>` for one slot access, or `None` when the slot cannot honestly be
    /// named (see the module docs). `object` is already rendered (`troop.player`, a bare local
    /// `t`); a dotted object must be of the operation's own kind, as in `Viewer::line`.
    pub fn access(&self, object: &str, op_name: &str, slot: &Arg) -> Option<String> {
        let (family, _) = slot_op(op_name)?;
        if !valid_object(object, family) {
            return None;
        }
        let easy = match slot {
            Arg::Name(native) => self.by_native.get(native),
            Arg::Int(n) => self.by_value.get(&(family.to_owned(), *n)),
            _ => return None, // an index in a variable/register is not a name the view can see
        }?;
        let [easy] = easy.as_slice() else { return None }; // ambiguous in the data: no guess
        let (easy_family, tail) = easy.split_once('.')?;
        if easy_family != family {
            return None; // another family's slot on this operation's objects: not ours to name
        }
        if valid_tail(tail).is_none() {
            return None;
        }
        Some(format!("{object}.{tail}"))
    }

    /// One slot operation as a line of the language: a set is `x.<slot> = <value>`, a get into a
    /// local is `let <name> = x.<slot>`. `render` writes the object and value arguments (the
    /// viewer's `arg`); when it cannot, or the destination is a register/global (F4's naming),
    /// the line is `None` and stays in the kit's form.
    pub fn line(&self, op: &Op, render: &dyn Fn(&Arg) -> Option<String>) -> Option<String> {
        if op.neg || op.this_or_next {
            return None;
        }
        let (_, is_get) = slot_op(&op.name)?;
        if is_get {
            let [dest, object, slot] = op.args.as_slice() else { return None };
            let Arg::Local(dest) = dest else { return None };
            let dest = valid_tail(dest.trim_start_matches(':'))?;
            let access = self.access(&render(object)?, &op.name, slot)?;
            Some(format!("let {dest} = {access}"))
        } else {
            let [object, slot, value] = op.args.as_slice() else { return None };
            let access = self.access(&render(object)?, &op.name, slot)?;
            Some(format!("{access} = {}", render(value)?))
        }
    }
}

fn push_distinct<K: Eq + std::hash::Hash>(map: &mut HashMap<K, Vec<String>>, key: K, easy: String) {
    let names = map.entry(key).or_default();
    if !names.contains(&easy) {
        names.push(easy);
    }
}

/// A slot tail the language can write after a dot: an identifier, so a digit-leading tail
/// (`2ary_morality_type`) and anything with punctuation stay raw instead of unreadable.
fn valid_tail(tail: &str) -> Option<&str> {
    let mut chars = tail.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return None,
    }
    tail.chars().all(|c| c.is_ascii_alphanumeric() || c == '_').then_some(tail)
}

/// The object text a slot access may hang on: `troop.player`, or a bare local whose kind the
/// lowering resolves from its declaration. A dotted object's head must be the operation's
/// family (`prop` also stands for `scene_prop`, the easy subject of those operations) — a
/// `party.…` object under a `troop_*_slot` operation is a different object's slot, not this one.
fn valid_object(object: &str, family: &str) -> bool {
    if object.is_empty()
        || !object
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
    {
        return false;
    }
    match object.split('.').next() {
        Some(head) => {
            !head.is_empty()
                && !head.chars().next().is_some_and(|c| c.is_ascii_digit())
                && (!object.contains('.')
                    || head == family
                    || (family == "scene_prop" && head == "prop"))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small atlas: the real slot constants (name and value, as `slots.json` has them) the
    /// tests below name, minus `slot_agent_tournament_point` on purpose (the dropped-entry case).
    fn atlas() -> Atlas {
        let constant = |name: &str, value: i64| {
            format!(r#"{{"name": "{name}", "value": {value}, "module": "module_constants.py", "line": null}}"#)
        };
        let json = format!(
            r#"{{"schema": 1, "ops": [], "hooks": [], "ranges": [], "constants": [{}], "globals": [], "tables": {{}}}}"#,
            [
                constant("slot_troop_occupation", 2),
                constant("slot_troop_renown", 7),
                constant("slot_troop_met", 5),
                constant("slot_troop_courtship_state", 5),
                constant("slot_troop_2ary_morality_type", 64),
                constant("slot_town_lord", 7),
                constant("slot_party_ai_object", 5),
            ]
            .join(",")
        );
        Atlas::from_str(&json).expect("the test atlas is valid")
    }

    fn render(arg: &Arg) -> Option<String> {
        match arg {
            Arg::Name(n) if n == "trp_player" => Some("troop.player".to_owned()),
            Arg::Name(n) if n == "p_town_6" => Some("party.town_6".to_owned()),
            Arg::Name(other) => Some(other.clone()), // a value constant, as it stands
            Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
            Arg::Int(n) => Some(n.to_string()),
            Arg::Global(name) => Some(name.clone()),
            Arg::Reg(n) => Some(format!("reg{n}")),
            Arg::Text(text) => Some(text.clone()),
            Arg::ScriptIndex(_) => None,
        }
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op { name: name.to_owned(), args, neg: false, this_or_next: false }
    }

    fn name(text: &str) -> Arg {
        Arg::Name(text.to_owned())
    }

    #[test]
    fn known_slots_read_and_write_by_name() {
        let view = SlotView::new(&atlas());
        let set = op(
            "troop_set_slot",
            vec![name("trp_player"), name("slot_troop_renown"), Arg::Int(500)],
        );
        assert_eq!(view.line(&set, &render).as_deref(), Some("troop.player.renown = 500"));
        let get = op(
            "troop_get_slot",
            vec![Arg::Local(":x".into()), name("trp_player"), name("slot_troop_occupation")],
        );
        assert_eq!(view.line(&get, &render).as_deref(), Some("let x = troop.player.occupation"));
    }

    #[test]
    fn a_numbered_slot_names_its_unique_slot_and_an_alias_its_canonical_name() {
        let view = SlotView::new(&atlas());
        // 7 is troop.renown alone in the troop family; 5 is troop.met under both of its constants.
        assert_eq!(
            view.access("troop.player", "troop_get_slot", &Arg::Int(7)).as_deref(),
            Some("troop.player.renown")
        );
        for slot in [Arg::Int(5), name("slot_troop_courtship_state"), name("slot_troop_met")] {
            assert_eq!(
                view.access("troop.player", "troop_get_slot", &slot).as_deref(),
                Some("troop.player.met"),
                "{slot:?}"
            );
        }
        // A bare local carries no kind to check, like the rest of the viewer.
        assert_eq!(view.access("t", "troop_set_slot", &Arg::Int(7)).as_deref(), Some("t.renown"));
    }

    #[test]
    fn unknown_ambiguous_and_unseen_slots_stay_raw() {
        let view = SlotView::new(&atlas());
        for (op_name, slot) in [
            ("troop_get_slot", Arg::Int(999)),          // no such troop slot
            ("troop_get_slot", Arg::Int(-1)),           // not a slot number
            ("troop_get_slot", name("slot_troop_bogus")), // not in the kit's slot table
            ("agent_get_slot", name("slot_agent_tournament_point")), // real slot, absent from this atlas
            ("troop_get_slot", Arg::Int(64)),           // troop.2ary_morality_type: digit-leading tail
            ("troop_get_slot", name("slot_troop_2ary_morality_type")),
            ("troop_get_slot", Arg::Local(":i".into())), // a dynamic index cannot be named
            ("troop_get_slot", Arg::Reg(3)),
            ("party_get_slot", Arg::Int(7)), // value 7 in the party family is no slot (town.lord is another family)
        ] {
            let object = if op_name.starts_with("party") { "party.town_6" } else if op_name.starts_with("agent") { "a" } else { "troop.player" };
            assert_eq!(view.access(object, op_name, &slot), None, "{op_name} {slot:?}");
        }
    }

    #[test]
    fn a_shared_family_slot_is_not_the_operations_own_family() {
        // slot_town_lord lives in the party slot space, but `party.town_6.lord` does not read
        // back through the lowering today, so the honest answer is the kit form.
        let view = SlotView::new(&atlas());
        assert_eq!(view.access("party.town_6", "party_get_slot", &name("slot_town_lord")), None);
        let get = op(
            "party_get_slot",
            vec![Arg::Local(":x".into()), name("p_town_6"), name("slot_town_lord")],
        );
        assert_eq!(view.line(&get, &render), None);
        // The party family's own slot at the same table reads fine.
        assert_eq!(
            view.access("party.town_6", "party_set_slot", &name("slot_party_ai_object")).as_deref(),
            Some("party.town_6.ai_object")
        );
    }

    #[test]
    fn wrong_object_and_wrong_operation_stay_raw() {
        let view = SlotView::new(&atlas());
        assert_eq!(view.access("party.main_party", "troop_set_slot", &name("slot_troop_renown")), None);
        assert_eq!(view.access("5", "troop_set_slot", &name("slot_troop_renown")), None);
        assert_eq!(view.access("troop.player()", "troop_set_slot", &name("slot_troop_renown")), None);
        assert_eq!(view.access("troop.player", "troop_raise_attribute", &name("slot_troop_renown")), None);
        assert_eq!(view.access("troop.player", "troop_set_inventory_slot_modifier", &Arg::Int(7)), None);
    }

    #[test]
    fn gets_into_registers_globals_and_negations_stay_raw() {
        let view = SlotView::new(&atlas());
        for dest in [Arg::Reg(0), Arg::Global("$g_x".into()), Arg::Int(1)] {
            let get = op("troop_get_slot", vec![dest, name("trp_player"), name("slot_troop_renown")]);
            assert_eq!(view.line(&get, &render), None);
        }
        let mut negated = op(
            "troop_set_slot",
            vec![name("trp_player"), name("slot_troop_renown"), Arg::Int(1)],
        );
        negated.neg = true;
        assert_eq!(view.line(&negated, &render), None);
        let mut ton = op(
            "troop_get_slot",
            vec![Arg::Local(":x".into()), name("trp_player"), name("slot_troop_renown")],
        );
        ton.this_or_next = true;
        assert_eq!(view.line(&ton, &render), None);
    }

    #[test]
    fn a_value_the_viewer_cannot_write_keeps_the_whole_line_raw() {
        let view = SlotView::new(&atlas());
        let set = op(
            "troop_set_slot",
            vec![name("trp_player"), name("slot_troop_renown"), Arg::Global("$g_x".into())],
        );
        let no_globals = |arg: &Arg| match arg {
            Arg::Global(_) => None,
            other => render(other),
        };
        assert_eq!(view.line(&set, &no_globals), None);
        // And a malformed operation (a get with no destination) is not a slot line either.
        assert_eq!(view.line(&op("troop_get_slot", vec![Arg::Int(1)]), &render), None);
        assert_eq!(view.line(&op("troop_set_slot", vec![]), &render), None);
    }

    #[test]
    fn an_atlas_value_disagreeing_with_the_slot_table_drops_the_slot() {
        // slot_troop_renown is 7 in the table; an atlas saying 70 cannot be trusted for it.
        let json = r#"{"schema": 1, "ops": [], "hooks": [], "ranges": [], "constants": [
            {"name": "slot_troop_renown", "value": 70, "module": "module_constants.py", "line": null}
        ], "globals": [], "tables": {}}"#;
        let view = SlotView::new(&Atlas::from_str(json).unwrap());
        assert_eq!(view.access("troop.player", "troop_set_slot", &name("slot_troop_renown")), None);
        assert_eq!(view.access("troop.player", "troop_set_slot", &Arg::Int(7)), None);
    }
}
