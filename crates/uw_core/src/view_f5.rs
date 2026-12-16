//! F5 (ROADMAP F, lane SAL-B03): the `call_script` view — a Native script call written back as
//! `script.<ad>(…)`, the form the lowering reads (`lower::stmt::kit_script`/`emit_kit_script`, CORE-v0
//! "Kit scripts"). Standalone on purpose: the integrator wires it into `view::Viewer` (check
//! [`call_script_line`] in `Viewer::line` before the property table, and [`fuse_assign_line`] in
//! `Viewer::block`'s statement loop); nothing here edits `view.rs`.
//!
//! Rules (ROADMAP F5 plus the F design decisions):
//! - The script operand must be a name the atlas resolves in its `scripts` table; the written name is
//!   the entry's own name after `script_`. Nothing is invented: an unknown script, a register or
//!   number operand (the indirect-call shape of probe B-fnv), or an argument the language cannot
//!   write yet (a register value, an unnameable constant) gives `None`, and the caller
//!   shows the kit's raw form. A Native global reads `global.<name>` and a text reads through
//!   the F8 escaping, exactly as `Viewer::arg` writes them.
//! - A statement call is `script.<ad>(…)`; as a value its answer is `reg0`, as the engine holds it
//!   (`lower::expr` reads a kit script's answer from `reg0`). Where the kit knows the exit channel
//!   (`kit::engine_hook`, `hooks.toml`) and it is `reg0`/`trigger_result` — which Native reads back
//!   through `reg0` — a following `(assign, :dest, reg0)` fuses to `let dest = script.<ad>(…)`
//!   ([`fuse_assign_line`]). Without a known channel `reg0` stays explicit: the call stays a
//!   statement and the assignment is not fused.
//! - `neg`/`this_or_next` calls give `None`: a `cf_` script in condition position (its failure is
//!   the answer) belongs to `Viewer::condition`, which the integrator wires separately.

use std::collections::HashMap;
use std::sync::OnceLock;

use uw_atlas::Atlas;

use crate::lower::kit::{engine_hook, kit_constant_names};
use crate::lower::singular;
use crate::{Arg, Op};

/// Where a called script's answer comes back, when the kit says (`kit-meta/hooks.toml` channels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallChannel {
    /// `reg0`.
    Reg0,
    /// `trigger_result` (Native reads a hook's answer back from `reg0`, `lower::items`).
    TriggerResult,
    /// `s0` / `result_string`: the answer is text, not a number.
    Text,
    /// Anything else the kit lists (several channels, a `regN`): kept as written, never fused.
    Other(String),
}

/// One `call_script` operation read as a script call: the callee, its rendered arguments, the
/// statement text, and the exit channel when the kit knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptCall {
    /// The full kit id (`script_change_troop_renown`).
    pub script: String,
    /// The name after `script_` (`change_troop_renown`).
    pub plain: String,
    /// The arguments as the language writes them.
    pub args: Vec<String>,
    /// The statement form: `script.change_troop_renown(troop.player, 5)`.
    pub text: String,
    /// The kit's exit channel for an engine hook script, when it has one.
    pub channel: Option<CallChannel>,
}

impl ScriptCall {
    /// True when the answer is read from `reg0` (a `reg0` or single `trigger_result` channel):
    /// the only case a following `(assign, :dest, reg0)` may fuse into a `let`.
    pub fn answers_in_reg0(&self) -> bool {
        matches!(self.channel, Some(CallChannel::Reg0 | CallChannel::TriggerResult))
    }

    /// True for a `cf_` condition script: called in condition position, its failure is the answer.
    pub fn is_condition_script(&self) -> bool {
        self.plain.starts_with("cf_")
    }
}

/// Native constant → easy name, built once (the same table `view::Viewer` reads).
fn constant_names() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(kit_constant_names)
}

/// One argument as the language writes it — the same shapes `view::Viewer::arg` accepts (a kit
/// thing, a kit constant, a number, a quick string through the F8 escaping, a block local, a
/// Native global as `global.<name>`); `None` for the rest (a register value has no spelling
/// the language reads back as an argument).
fn arg_text(atlas: &Atlas, arg: &Arg) -> Option<String> {
    match arg {
        Arg::Int(n) => Some(n.to_string()),
        Arg::Text(_) => crate::view_text::TextPosView.text_arg(arg),
        Arg::Global(name) => {
            let name = name.strip_prefix('$').unwrap_or(name.as_str());
            let mut chars = name.chars();
            let ident = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            ident.then(|| format!("global.{name}"))
        }
        Arg::Name(name) => {
            if crate::view_h1::is_register_name(name) {
                return Some(name.clone());
            }
            if let Some(easy) = constant_names().get(name) {
                if atlas.constant(name).is_some() {
                    return Some(easy.clone());
                }
            }
            let (table, entry) = atlas.resolve_ref(name)?;
            let entry_name = entry.name.as_deref()?;
            // Only a name the language can read back as one path part.
            if !entry_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            Some(format!("{}.{}", singular(table), entry_name.to_lowercase()))
        }
        // A local of the block (`:town` → `town`).
        Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
        Arg::Reg(_) | Arg::ScriptIndex(_) => None,
    }
}

/// The exit channel the kit records for a script's plain name (`game_get_troop_wage` → its hook),
/// or `None` when the script is no engine hook or the kit lists no channel.
fn channel_of(plain: &str) -> Option<CallChannel> {
    let hook = engine_hook(plain)?;
    let channels: Vec<&str> = hook.channels.iter().map(String::as_str).collect();
    match channels.as_slice() {
        [] => None,
        ["reg0"] => Some(CallChannel::Reg0),
        ["trigger_result"] => Some(CallChannel::TriggerResult),
        ["s0"] | ["result_string"] => Some(CallChannel::Text),
        other => Some(CallChannel::Other(other.join(", "))),
    }
}

/// A `call_script` operation as a [`ScriptCall`], or `None` when the language cannot write it yet
/// (see the module doc). Following the lowering, the script name resolves case-insensitively
/// through the atlas' `scripts` table.
pub fn parse_call_script(atlas: &Atlas, op: &Op) -> Option<ScriptCall> {
    if op.name != "call_script" || op.neg || op.this_or_next {
        return None;
    }
    let (first, rest) = op.args.split_first()?;
    let Arg::Name(reference) = first else { return None };
    let (table, entry) = atlas.resolve_ref(reference)?;
    if table != "scripts" {
        return None;
    }
    let plain = entry.name.as_deref()?.to_owned();
    if plain.is_empty() || !plain.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let mut args = Vec::with_capacity(rest.len());
    for arg in rest {
        args.push(arg_text(atlas, arg)?);
    }
    let text = format!("script.{plain}({})", args.join(", "));
    let channel = channel_of(&plain);
    Some(ScriptCall { script: format!("script_{plain}"), plain, args, text, channel })
}

/// One `call_script` operation as a statement line of the language, or `None` (the caller then
/// shows the kit's raw form, as `Viewer::line` does for every other unwritten operation).
pub fn call_script_line(atlas: &Atlas, op: &Op) -> Option<String> {
    parse_call_script(atlas, op).map(|call| call.text)
}

/// The pair `(call_script, …), (assign, :dest, reg0)` as one `let dest = script.<ad>(…)` line —
/// only when the kit's exit channel says the answer is in `reg0` (see [`ScriptCall::answers_in_reg0`]);
/// otherwise `None` and `reg0` stays explicit, per ROADMAP F5.
pub fn fuse_assign_line(atlas: &Atlas, call_op: &Op, assign_op: &Op) -> Option<String> {
    let call = parse_call_script(atlas, call_op)?;
    if !call.answers_in_reg0() {
        return None;
    }
    if assign_op.name != "assign" || assign_op.neg || assign_op.this_or_next {
        return None;
    }
    let [Arg::Local(dest), Arg::Reg(0)] = assign_op.args.as_slice() else { return None };
    let dest = dest.trim_start_matches(':');
    if dest.is_empty()
        || !dest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || dest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(format!("let {dest} = {}", call.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stripped real kit atlas the lowering tests read: every name below is resolved through
    /// it (610 scripts, the full tables), so a golden that passes here names things the kit has.
    fn atlas() -> Atlas {
        Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
            .expect("the kit atlas fixture")
    }

    fn op(args: Vec<Arg>) -> Op {
        Op { name: "call_script".to_owned(), args, neg: false, this_or_next: false }
    }
    fn name(text: &str) -> Arg {
        Arg::Name(text.to_owned())
    }
    fn local(text: &str) -> Arg {
        Arg::Local(text.to_owned())
    }
    fn call(script: &str, args: Vec<Arg>) -> Op {
        let mut all = vec![name(script)];
        all.extend(args);
        op(all)
    }

    /// Twenty real Native calls (`Module_system 1.171`, the kit the view reads), each with the
    /// line the language writes for it. Provenance is the kit file and line of the call.
    #[test]
    fn twenty_real_native_calls_read_as_script_calls() {
        let atlas = atlas();
        let goldens: Vec<(Op, &str)> = vec![
            // module_game_menus.py:187 — no arguments.
            (call("script_get_player_party_morale_values", vec![]), "script.get_player_party_morale_values()"),
            // module_game_menus.py:1461
            (call("script_change_player_honor", vec![Arg::Int(3)]), "script.change_player_honor(3)"),
            // module_game_menus.py:1675
            (
                call("script_change_troop_renown", vec![name("trp_player"), Arg::Int(5)]),
                "script.change_troop_renown(troop.player, 5)",
            ),
            // module_game_menus.py:2102
            (
                call("script_troop_get_relation_with_troop", vec![name("trp_player"), local(":lady")]),
                "script.troop_get_relation_with_troop(troop.player, lady)",
            ),
            // module_game_menus.py:2166
            (
                call("script_troop_get_player_relation", vec![local(":active_npc")]),
                "script.troop_get_player_relation(active_npc)",
            ),
            // module_game_menus.py:2526
            (
                call("script_evaluate_realm_stability", vec![local(":faction_no")]),
                "script.evaluate_realm_stability(faction_no)",
            ),
            // module_game_menus.py:2583 — a negative argument.
            (
                call(
                    "script_troop_change_relation_with_troop",
                    vec![local(":lord"), local(":faction_liege"), Arg::Int(-200)],
                ),
                "script.troop_change_relation_with_troop(lord, faction_liege, -200)",
            ),
            // module_game_menus.py:2651 — no arguments.
            (call("script_init_ai_calculation", vec![]), "script.init_ai_calculation()"),
            // module_game_menus.py:2779
            (
                call("script_get_number_of_hero_centers", vec![name("trp_player")]),
                "script.get_number_of_hero_centers(troop.player)",
            ),
            // module_game_menus.py:2784
            (
                call("script_troop_get_leaded_center_with_index", vec![name("trp_player"), local(":i_center")]),
                "script.troop_get_leaded_center_with_index(troop.player, i_center)",
            ),
            // module_game_menus.py:3008 — no arguments.
            (call("script_setup_random_scene", vec![]), "script.setup_random_scene()"),
            // module_game_menus.py:3089
            (
                call("script_update_troop_political_notes", vec![local(":hero")]),
                "script.update_troop_political_notes(hero)",
            ),
            // module_game_menus.py:3108
            (
                call("script_update_troop_location_notes", vec![local(":lady"), Arg::Int(0)]),
                "script.update_troop_location_notes(lady, 0)",
            ),
            // module_game_menus.py:3371
            (
                call("script_change_player_party_morale", vec![local(":morale_change")]),
                "script.change_player_party_morale(morale_change)",
            ),
            // module_game_menus.py:3780 — two number arguments.
            (
                call("script_let_nearby_parties_join_current_battle", vec![Arg::Int(0), Arg::Int(0)]),
                "script.let_nearby_parties_join_current_battle(0, 0)",
            ),
            // module_game_menus.py:3805
            (
                call("script_party_count_members_with_full_health", vec![name("p_main_party_backup")]),
                "script.party_count_members_with_full_health(party.main_party_backup)",
            ),
            // module_game_menus.py:3999 — a kit constant and a string entry.
            (
                call("script_objectionable_action", vec![name("tmt_aristocratic"), name("str_flee_battle")]),
                "script.objectionable_action(tmt.aristocratic, string.flee_battle)",
            ),
            // module_game_menus.py:4021
            (
                call("script_get_max_skill_of_player_party", vec![name("skl_tactics")]),
                "script.get_max_skill_of_player_party(skill.tactics)",
            ),
            // module_game_menus.py:4139
            (
                call("script_party_calculate_strength", vec![name("p_main_party"), Arg::Int(1)]),
                "script.party_calculate_strength(party.main_party, 1)",
            ),
            // module_game_menus.py:4459
            (
                call("script_succeed_quest", vec![name("qst_track_down_bandits")]),
                "script.succeed_quest(quest.track_down_bandits)",
            ),
        ];
        assert_eq!(goldens.len(), 20, "the F5 golden count");
        for (native, written) in &goldens {
            assert_eq!(call_script_line(&atlas, native).as_deref(), Some(*written), "{native:?}");
        }
    }

    #[test]
    fn a_tableau_argument_and_a_cf_script_read_too() {
        let atlas = atlas();
        // module_items.py:549 — the tableau is a `tableau_materials` entry (`tableau_material.…`).
        let shield = call(
            "script_shield_item_set_banner",
            vec![name("tableau_heraldic_armor_a"), local(":agent_no"), local(":troop_no")],
        );
        assert_eq!(
            call_script_line(&atlas, &shield).as_deref(),
            Some("script.shield_item_set_banner(tableau_material.heraldic_armor_a, agent_no, troop_no)")
        );
        // module_scripts.py:684 — a `cf_` condition script, called as a statement here.
        let cf = call("script_cf_reinforce_party", vec![local(":center_no")]);
        let parsed = parse_call_script(&atlas, &cf).expect("a cf_ call");
        assert_eq!(parsed.text, "script.cf_reinforce_party(center_no)");
        assert!(parsed.is_condition_script());
        // module_scripts.py:18075 — a kit constant argument (`slto.kingdom_hero`).
        let cf_const = call(
            "script_cf_troop_get_random_enemy_troop_with_occupation",
            vec![local(":giver_troop"), name("slto_kingdom_hero")],
        );
        assert_eq!(
            call_script_line(&atlas, &cf_const).as_deref(),
            Some("script.cf_troop_get_random_enemy_troop_with_occupation(giver_troop, slto.kingdom_hero)")
        );
    }

    /// A Native global argument reads `global.<name>` and a text with quotes reads through
    /// the F8 escaping, exactly as `Viewer::arg` writes them; a register value still gives
    /// `None` (no spelling the language reads back as an argument).
    #[test]
    fn global_and_text_arguments_read_like_the_viewer() {
        let atlas = atlas();
        let with_global = call(
            "script_change_troop_renown",
            vec![name("trp_player"), Arg::Global("$g_cheat_mode".into())],
        );
        assert_eq!(
            call_script_line(&atlas, &with_global).as_deref(),
            Some("script.change_troop_renown(troop.player, global.g_cheat_mode)")
        );
        let with_text = call(
            "script_change_troop_renown",
            vec![name("trp_player"), Arg::Text("@Say \"hi\" now".into())],
        );
        assert_eq!(
            call_script_line(&atlas, &with_text).as_deref(),
            Some("script.change_troop_renown(troop.player, \"Say \\\"hi\\\" now\")")
        );
        let with_register = call(
            "script_change_troop_renown",
            vec![name("trp_player"), Arg::Reg(0)],
        );
        assert_eq!(call_script_line(&atlas, &with_register), None);
    }

    #[test]
    fn a_reg0_assign_fuses_only_behind_a_known_channel() {
        let atlas = atlas();
        // module_game_menus.py:533-534: `game_get_party_companion_limit` is a hook whose answer
        // (`trigger_result`) Native reads from `reg0` — the pair fuses to a `let`.
        let call_op = call("script_game_get_party_companion_limit", vec![]);
        let assign = Op {
            name: "assign".to_owned(),
            args: vec![local(":party_size_limit"), Arg::Reg(0)],
            neg: false,
            this_or_next: false,
        };
        let parsed = parse_call_script(&atlas, &call_op).expect("the companion-limit call");
        assert_eq!(parsed.channel, Some(CallChannel::TriggerResult));
        assert!(parsed.answers_in_reg0());
        assert_eq!(
            fuse_assign_line(&atlas, &call_op, &assign).as_deref(),
            Some("let party_size_limit = script.game_get_party_companion_limit()")
        );
        // module_scripts.py:4129: `game_get_troop_wage` answers the same way.
        let wage = parse_call_script(&atlas, &call("script_game_get_troop_wage", vec![local(":stack_troop"), Arg::Int(0)]))
            .expect("the wage call");
        assert_eq!(wage.channel, Some(CallChannel::TriggerResult));

        // module_game_menus.py:3726: `get_meeting_scene` is no hook — the kit lists no channel,
        // so `reg0` stays explicit and the pair does not fuse.
        let meeting = call("script_get_meeting_scene", vec![]);
        let meeting_assign = Op {
            name: "assign".to_owned(),
            args: vec![local(":meeting_scene"), Arg::Reg(0)],
            neg: false,
            this_or_next: false,
        };
        let parsed = parse_call_script(&atlas, &meeting).expect("the meeting-scene call");
        assert_eq!(parsed.channel, None);
        assert_eq!(fuse_assign_line(&atlas, &meeting, &meeting_assign), None);
        assert_eq!(call_script_line(&atlas, &meeting).as_deref(), Some("script.get_meeting_scene()"));

        // A `let` needs the assign's exact shape: a register destination or a non-reg0 source no.
        let reg_dest = Op {
            name: "assign".to_owned(),
            args: vec![Arg::Reg(5), Arg::Reg(0)],
            neg: false,
            this_or_next: false,
        };
        assert_eq!(fuse_assign_line(&atlas, &call_op, &reg_dest), None);
        let other_source = Op {
            name: "assign".to_owned(),
            args: vec![local(":party_size_limit"), Arg::Int(0)],
            neg: false,
            this_or_next: false,
        };
        assert_eq!(fuse_assign_line(&atlas, &call_op, &other_source), None);
    }

    #[test]
    fn what_the_language_cannot_write_stays_unwritten() {
        let atlas = atlas();
        // module_game_menus.py:2652: a Native global argument reads `global.<name>`, as
        // `Viewer::arg` writes it (see `global_and_text_arguments_read_like_the_viewer`).
        assert_eq!(
            call_script_line(&atlas, &call("script_decide_faction_ai", vec![Arg::Global("$g_cheat_selected_faction".into())])).as_deref(),
            Some("script.decide_faction_ai(global.g_cheat_selected_faction)")
        );
        // module_game_menus.py:2561: `kingdoms_end` is in no easy-constant list and no table —
        // naming it would invent a word, so the call stays raw.
        assert_eq!(
            call_script_line(&atlas, &call("script_get_next_active_kingdom", vec![name("kingdoms_end")])),
            None
        );
        // A register argument, a register script operand, a number script operand (the B-fnv
        // indirect shape), an unknown script, and a first argument from another table.
        assert_eq!(call_script_line(&atlas, &call("script_change_player_honor", vec![Arg::Reg(0)])), None);
        assert_eq!(call_script_line(&atlas, &op(vec![Arg::Reg(0)])), None);
        assert_eq!(call_script_line(&atlas, &op(vec![Arg::Int(7)])), None);
        assert_eq!(call_script_line(&atlas, &call("script_no_such_script", vec![])), None);
        assert_eq!(call_script_line(&atlas, &op(vec![name("trp_player")])), None);
        // Not a call at all, and a negated / this_or_next call (condition position is the
        // integrator's `Viewer::condition` business, not a statement line).
        let other = Op { name: "assign".to_owned(), args: vec![], neg: false, this_or_next: false };
        assert_eq!(call_script_line(&atlas, &other), None);
        let mut negated = call("script_change_player_honor", vec![Arg::Int(3)]);
        negated.neg = true;
        assert_eq!(call_script_line(&atlas, &negated), None);
        let mut joined = call("script_change_player_honor", vec![Arg::Int(3)]);
        joined.this_or_next = true;
        assert_eq!(call_script_line(&atlas, &joined), None);
        // No script operand at all.
        assert_eq!(call_script_line(&atlas, &op(vec![])), None);
    }
}
