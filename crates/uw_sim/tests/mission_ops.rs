//! V04: the 133 `agent_*` and `mission_*` kit operations added for agent
//! state/combat/AI/equipment and mission talk/time/camera/template overrides.
//!
//! Every operation has normal, boundary and error-path coverage; the driver
//! table runs each of the 133 names once, pins the 133 names from
//! `docs/bilgi/SIM_EKSIK.md` §6, and cross-checks `supported_ops()` against
//! every `agent_*`/`mission_*` native in `kit-meta/easy/ops.json` (117/117
//! and 23/23). Rules the kit does not settle are marked "guess" in `ops.rs`
//! and in the comments here.

use std::collections::BTreeSet;

use uw_sim::{
    op_classes, sim_only_ops, supported_ops, AgentState, Arg, Op, Pos, Seed, SimError, Vm,
    AGENT_ITEM_SLOTS,
};

mod common;
use common::{global, name, op, pos_reg};

const NEW_OPS: &[&str] = &[
    "agent_add_offer_with_timeout", "agent_add_relation_with_agent",
    "agent_ai_get_behavior_target", "agent_ai_get_cached_enemy", "agent_ai_get_look_target",
    "agent_ai_get_move_target", "agent_ai_get_num_cached_enemies", "agent_ai_set_aggressiveness",
    "agent_ai_set_always_attack_in_melee", "agent_ai_set_can_crouch",
    "agent_ai_set_interact_with_player", "agent_check_offer_from_agent",
    "agent_clear_relations_with_agents", "agent_clear_scripted_mode",
    "agent_deliver_damage_to_agent", "agent_deliver_damage_to_agent_advanced",
    "agent_equip_item", "agent_fade_out", "agent_force_rethink",
    "agent_get_accuracy_modifier", "agent_get_action_dir", "agent_get_ammo",
    "agent_get_ammo_for_slot", "agent_get_animation", "agent_get_attached_scene_prop",
    "agent_get_attack_action", "agent_get_bone_position", "agent_get_class",
    "agent_get_combat_state", "agent_get_crouch_mode", "agent_get_damage_modifier",
    "agent_get_defend_action", "agent_get_division", "agent_get_entry_no", "agent_get_group",
    "agent_get_horse", "agent_get_item_cur_ammo", "agent_get_item_id", "agent_get_item_slot",
    "agent_get_kill_count", "agent_get_look_position", "agent_get_number_of_enemies_following",
    "agent_get_party_id", "agent_get_player_id", "agent_get_reload_speed_modifier",
    "agent_get_rider", "agent_get_scripted_destination", "agent_get_simple_behavior",
    "agent_get_speed", "agent_get_speed_modifier", "agent_get_team",
    "agent_get_time_elapsed_since_removed", "agent_get_troop_id", "agent_get_use_speed_modifier",
    "agent_get_wielded_item", "agent_has_item_equipped", "agent_is_active", "agent_is_alarmed",
    "agent_is_alive", "agent_is_ally", "agent_is_defender", "agent_is_human",
    "agent_is_in_line_of_sight", "agent_is_in_parried_animation", "agent_is_in_special_mode",
    "agent_is_non_player", "agent_is_routed", "agent_is_wounded", "agent_play_sound",
    "agent_refill_ammo", "agent_refill_wielded_shield_hit_points",
    "agent_set_accuracy_modifier", "agent_set_ammo", "agent_set_animation",
    "agent_set_animation_progress", "agent_set_attached_scene_prop",
    "agent_set_attached_scene_prop_x", "agent_set_attached_scene_prop_y",
    "agent_set_attached_scene_prop_z", "agent_set_attack_action", "agent_set_crouch_mode",
    "agent_set_damage_modifier", "agent_set_defend_action", "agent_set_division",
    "agent_set_group", "agent_set_hit_points", "agent_set_horse_speed_factor",
    "agent_set_invulnerable_shield", "agent_set_is_alarmed", "agent_set_kick_allowed",
    "agent_set_look_target_agent", "agent_set_look_target_position", "agent_set_max_hit_points",
    "agent_set_no_death_knock_down_only", "agent_set_no_dynamics", "agent_set_position",
    "agent_set_ranged_damage_modifier", "agent_set_reload_speed_modifier",
    "agent_set_scripted_destination", "agent_set_scripted_destination_no_attack",
    "agent_set_speed_limit", "agent_set_speed_modifier", "agent_set_stand_animation",
    "agent_set_team", "agent_set_use_speed_modifier", "agent_set_visibility",
    "agent_set_walk_forward_animation", "agent_set_wielded_item", "agent_start_running_away",
    "agent_stop_running_away", "agent_stop_sound", "agent_unequip_item",
    "mission_cam_animate_to_aperture", "mission_cam_animate_to_position_and_aperture",
    "mission_cam_animate_to_screen_color", "mission_cam_clear_target_agent",
    "mission_cam_get_aperture", "mission_cam_get_position", "mission_cam_set_animation",
    "mission_cam_set_aperture", "mission_cam_set_position", "mission_cam_set_screen_color",
    "mission_cam_set_target_agent", "mission_disable_talk", "mission_enable_talk",
    "mission_get_time_speed", "mission_set_duel_mode", "mission_set_time_speed",
    "mission_time_speed_move_to_value", "mission_tpl_are_all_agents_spawned",
    "mission_tpl_entry_add_override_item", "mission_tpl_entry_clear_override_items",
    "mission_tpl_entry_set_override_flags",
];

/// Optional-argument operation arities from `header_operations.py` plus the
/// shorter forms Native itself calls (`module_mission_templates.py:1469,3610,
/// 4872,5078,5658`, `module_scripts.py:27969`).
const OPTIONAL_RANGES: &[(&str, usize, usize)] = &[
    ("agent_start_running_away", 1, 2),
    ("agent_set_scripted_destination", 2, 4),
    ("agent_set_scripted_destination_no_attack", 2, 3),
    ("agent_set_attack_action", 2, 3),
    ("agent_get_ammo", 2, 3),
    ("agent_deliver_damage_to_agent", 2, 4),
    ("agent_equip_item", 2, 4),
    ("agent_unequip_item", 2, 3),
    ("agent_set_hit_points", 2, 3),
    ("agent_set_max_hit_points", 2, 3),
    ("agent_get_kill_count", 2, 3),
    ("agent_set_animation", 2, 3),
    ("agent_get_bone_position", 3, 4),
    ("agent_deliver_damage_to_agent_advanced", 4, 5),
];

const AGENT: i64 = 7;

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

// ---- defaults -------------------------------------------------------------------

#[test]
fn fresh_agent_reads_documented_defaults_and_creates_no_state() {
    let mut vm = Vm::new();
    let ops = vec![
        op("agent_get_accuracy_modifier", vec![Arg::Reg(0), i(99)]),
        op("agent_get_action_dir", vec![Arg::Reg(1), i(99)]),
        op("agent_get_animation", vec![Arg::Reg(2), i(99), i(0)]),
        op("agent_get_ammo", vec![Arg::Reg(3), i(99)]),
        op("agent_get_ammo_for_slot", vec![Arg::Reg(4), i(99), i(0)]),
        op("agent_get_attached_scene_prop", vec![Arg::Reg(5), i(99)]),
        op("agent_get_attack_action", vec![Arg::Reg(6), i(99)]),
        op("agent_get_class", vec![Arg::Reg(7), i(99)]),
        op("agent_get_combat_state", vec![Arg::Reg(8), i(99)]),
        op("agent_get_crouch_mode", vec![Arg::Reg(9), i(99)]),
        op("agent_get_damage_modifier", vec![Arg::Reg(10), i(99)]),
        op("agent_get_defend_action", vec![Arg::Reg(11), i(99)]),
        op("agent_get_division", vec![Arg::Reg(12), i(99)]),
        op("agent_get_entry_no", vec![Arg::Reg(13), i(99)]),
        op("agent_get_group", vec![Arg::Reg(14), i(99)]),
        op("agent_get_horse", vec![Arg::Reg(15), i(99)]),
        op("agent_get_item_cur_ammo", vec![Arg::Reg(16), i(99), i(0)]),
        op("agent_get_item_id", vec![Arg::Reg(17), i(99)]),
        op("agent_get_item_slot", vec![Arg::Reg(18), i(99), i(0)]),
        op("agent_get_kill_count", vec![Arg::Reg(19), i(99)]),
        op("agent_get_kill_count", vec![Arg::Reg(20), i(99), i(1)]),
        op("agent_get_number_of_enemies_following", vec![Arg::Reg(21), i(99)]),
        op("agent_get_party_id", vec![Arg::Reg(22), i(99)]),
        op("agent_get_player_id", vec![Arg::Reg(23), i(99)]),
        op("agent_get_reload_speed_modifier", vec![Arg::Reg(24), i(99)]),
        op("agent_get_rider", vec![Arg::Reg(25), i(99)]),
        op("agent_get_simple_behavior", vec![Arg::Reg(26), i(99)]),
        op("agent_get_speed_modifier", vec![Arg::Reg(27), i(99)]),
        op("agent_get_team", vec![Arg::Reg(28), i(99)]),
        op("agent_get_time_elapsed_since_removed", vec![Arg::Reg(29), i(99)]),
        op("agent_get_troop_id", vec![Arg::Reg(30), i(99)]),
        op("agent_get_use_speed_modifier", vec![Arg::Reg(31), i(99)]),
        op("agent_get_wielded_item", vec![Arg::Reg(32), i(99), i(0)]),
        op("agent_ai_get_behavior_target", vec![Arg::Reg(33), i(99)]),
        op("agent_ai_get_look_target", vec![Arg::Reg(34), i(99)]),
        op("agent_ai_get_move_target", vec![Arg::Reg(35), i(99)]),
        op("agent_ai_get_num_cached_enemies", vec![Arg::Reg(36), i(99)]),
        op("agent_is_active", vec![i(99)]),
        op("agent_is_human", vec![i(99)]),
        op("agent_is_non_player", vec![i(99)]),
        op("agent_is_in_line_of_sight", vec![i(99), pos_reg(1)]),
        op("mission_get_time_speed", vec![Arg::Reg(37)]),
        op("mission_cam_get_aperture", vec![Arg::Reg(38)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 100, "accuracy default 100");
    assert_eq!(vm.regs[6], 0, "attack state free");
    assert_eq!(vm.regs[9], 0, "standing");
    assert_eq!(vm.regs[10], 100, "damage modifier default 100");
    assert_eq!(vm.regs[11], 0, "defend free");
    assert_eq!(vm.regs[15], -1, "no horse");
    assert_eq!(vm.regs[17], -1, "non-horse item id -1");
    assert_eq!(vm.regs[18], -1, "empty item slot -1");
    assert_eq!(vm.regs[19], 0, "kill count 0");
    assert_eq!(vm.regs[20], 0, "wounded count 0");
    assert_eq!(vm.regs[23], -1, "AI player id -1");
    assert_eq!(vm.regs[24], 100, "reload modifier 100");
    assert_eq!(vm.regs[25], -1, "not a ridden rider");
    assert_eq!(vm.regs[27], 100, "speed modifier 100");
    assert_eq!(vm.regs[31], 100, "use speed modifier 100");
    assert_eq!(&vm.regs[32..39], &[-1, -1, -1, -1, 0, 1, 0], "wielded/AI targets/cache/default speed/aperture");
    assert_eq!(vm.regs[1], -1, "action dir invalid");
    assert_eq!(vm.regs[5], -1, "no attached prop");
    assert!(vm.run_ops(&[op("agent_is_alive", vec![i(99)])]).unwrap());
    assert!(vm.run_ops(&[op("agent_is_wounded", vec![i(99)])]).unwrap() == false);
    assert!(vm.agent_states.is_empty(), "reading getters and conditions creates no state");
    assert_eq!(vm.agent_state(99), AgentState::default());
    assert_eq!(vm.agent_state(99).hp, 100);
    assert_eq!(vm.agent_state(99).max_hp, 100);
    assert_eq!(vm.agent_state(99).aggressiveness, 100);
    assert_eq!(vm.agent_state(99).horse_speed_factor, 100);
    assert_eq!(vm.agent_state(99).visible, true);
    assert_eq!(vm.agent_state(99).item_slots, [-1; AGENT_ITEM_SLOTS]);
    assert!(!vm.mission_duel_mode);
    assert!(!vm.mission_talk_enabled);
    assert!(!vm.mission_all_agents_spawned);
    assert_eq!(vm.mission_template_entry(1, 0).override_flags, 0);
}

// ---- seed, identity getters, conditions -------------------------------------------

#[test]
fn seeded_identity_conditions_and_negation_flags() {
    let mut st = AgentState::default();
    st.troop = 55;
    st.party_id = 4;
    st.entry_no = 3;
    st.player_id = 0;
    st.team = 2;
    st.group = 5;
    st.division = 6;
    st.class = 1;
    st.is_horse = true;
    st.horse_item = 8080;
    st.horse = 12;
    st.rider = 7;
    st.ally = true;
    st.defender = true;
    st.in_special_mode = true;
    st.routed = true;
    st.in_parried_animation = true;
    st.alarmed = true;
    st.line_of_sight = false;
    st.kill_count = 4;
    st.wounded_count = 2;
    st.enemies_following = 9;
    st.time_elapsed_since_removed = 42;
    st.simple_behavior = 4;
    st.combat_state = 2;
    st.attack_action = 3;
    st.attack_state = 3;
    st.defend_state = 1;
    st.crouch_mode = 1;
    st.attached_scene_prop = 77;
    let mut vm = Vm::with_seed(Seed::new().agent_state(12, st.clone()).agent_state(7, AgentState::default()));
    let ops = vec![
        op("agent_get_troop_id", vec![Arg::Reg(0), i(12)]),
        op("agent_get_party_id", vec![Arg::Reg(1), i(12)]),
        op("agent_get_entry_no", vec![Arg::Reg(2), i(12)]),
        op("agent_get_player_id", vec![Arg::Reg(3), i(12)]),
        op("agent_get_team", vec![Arg::Reg(4), i(12)]),
        op("agent_get_group", vec![Arg::Reg(5), i(12)]),
        op("agent_get_division", vec![Arg::Reg(6), i(12)]),
        op("agent_get_class", vec![Arg::Reg(7), i(12)]),
        op("agent_get_horse", vec![Arg::Reg(8), i(12)]),
        op("agent_get_rider", vec![Arg::Reg(9), i(12)]),
        op("agent_get_item_id", vec![Arg::Reg(10), i(12)]),
        op("agent_get_item_id", vec![Arg::Reg(11), i(7)]),
        op("agent_get_kill_count", vec![Arg::Reg(12), i(12)]),
        op("agent_get_kill_count", vec![Arg::Reg(13), i(12), i(5)]),
        op("agent_get_number_of_enemies_following", vec![Arg::Reg(14), i(12)]),
        op("agent_get_time_elapsed_since_removed", vec![Arg::Reg(15), i(12)]),
        op("agent_get_simple_behavior", vec![Arg::Reg(16), i(12)]),
        op("agent_get_combat_state", vec![Arg::Reg(17), i(12)]),
        op("agent_get_attack_action", vec![Arg::Reg(18), i(12)]),
        op("agent_get_defend_action", vec![Arg::Reg(19), i(12)]),
        op("agent_get_action_dir", vec![Arg::Reg(20), i(12)]),
        op("agent_get_crouch_mode", vec![Arg::Reg(21), i(12)]),
        op("agent_get_attached_scene_prop", vec![Arg::Reg(22), i(12)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..11], &[55, 4, 3, 0, 2, 5, 6, 1, 12, 7, 8080]);
    assert_eq!(vm.regs[11], -1, "non-horse reads -1");
    assert_eq!(&vm.regs[12..23], &[4, 2, 9, 42, 4, 2, 3, 1, 3, 1, 77]);
    // Conditions with neg / this_or_next.
    let conditions = [
        "agent_is_active", "agent_is_alive", "agent_is_human", "agent_is_non_player",
        "agent_is_ally", "agent_is_defender", "agent_is_in_special_mode", "agent_is_routed",
        "agent_is_in_parried_animation", "agent_is_alarmed",
    ];
    for name in conditions {
        let mut vm2 = Vm::with_seed(Seed::new().agent_state(12, st.clone()));
        let positive = vm2.run_ops(&[op(name, vec![i(12)])]).unwrap();
        let negated = vm2.run_ops(&[Op::neg(name, vec![i(12)])]).unwrap();
        assert_eq!(negated, !positive, "{name}: neg flips the result");
    }
    let in_los = vm.run_ops(&[op("agent_is_in_line_of_sight", vec![i(12), pos_reg(1)])]).unwrap();
    assert!(!in_los, "seeded line_of_sight=false reads false");
    assert!(vm.run_ops(&[Op::neg("agent_is_in_line_of_sight", vec![i(12), pos_reg(1)])]).unwrap());
    // OR-chain: true first condition short-circuits the chain.
    let mut or_vm = Vm::new();
    let chain = [
        Op::or("agent_is_alive", vec![i(1)]),
        Op::neg("agent_is_alive", vec![i(1)]),
    ];
    assert!(or_vm.run_ops(&chain).unwrap(), "this_or_next short-circuit keeps the true result");
    let chain2 = [
        Op::or("agent_is_wounded", vec![i(1)]),
        Op::or("agent_is_routed", vec![i(1)]),
        Op::neg("agent_is_alive", vec![i(1)]),
    ];
    assert!(!or_vm.run_ops(&chain2).unwrap(), "all OR operands false leaves the chain false");
}

// ---- hit points, damage, advanced damage ------------------------------------------

#[test]
fn hit_points_damage_and_advanced_relation_rules() {
    let mut vm = Vm::new();
    let ops = vec![
        op("agent_set_hit_points", vec![i(AGENT), i(50)]),
        op("agent_set_hit_points", vec![i(AGENT), i(250), i(1)]),
        op("agent_set_max_hit_points", vec![i(AGENT), i(300), i(1)]),
        op("agent_set_max_hit_points", vec![i(AGENT), i(50)]),
        op("agent_set_hit_points", vec![i(AGENT), i(100)]),
        op("agent_set_hit_points", vec![i(AGENT), i(200), i(1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!((vm.agent_state(AGENT).max_hp, vm.agent_state(AGENT).hp), (50, 200), "absolute hp not clamped above max");
    assert!(vm.agent_state(AGENT).alive && !vm.agent_state(AGENT).wounded);
    // relative hp is a percentage of max_hp, clamped to [0..100] (value 120 -> 100%)
    assert!(vm.run_ops(&[op("agent_set_max_hit_points", vec![i(AGENT), i(200), i(1)])]).unwrap());
    assert!(vm.run_ops(&[op("agent_set_hit_points", vec![i(AGENT), i(25)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).hp, 50, "25% of 200");
    assert!(vm.run_ops(&[op("agent_set_hit_points", vec![i(AGENT), i(120)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).hp, 200, "relative value clamps at 100%");
    assert!(vm.run_ops(&[op("agent_set_hit_points", vec![i(AGENT), i(-5)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).hp, 0, "negative relative clamps to 0");
    assert!(!vm.agent_state(AGENT).alive && vm.agent_state(AGENT).wounded, "hp 0 marks dead/wounded");
    // plain damage: value > 0 subtracts, 2-arg form has value omitted (0 damage), <= 0 no item table -> 0
    assert!(vm
        .run_ops(&[
            op("agent_set_hit_points", vec![i(AGENT), i(100), i(1)]),
            op("agent_deliver_damage_to_agent", vec![i(1), i(AGENT), i(30)]),
            op("agent_deliver_damage_to_agent", vec![i(1), i(AGENT)]),
            op("agent_deliver_damage_to_agent", vec![i(1), i(AGENT), i(0), i(55)]),
            op("agent_deliver_damage_to_agent", vec![i(1), i(AGENT), i(-4), i(55)]),
        ])
        .unwrap());
    assert_eq!(vm.agent_state(AGENT).hp, 70);
    // advanced: destination gets the delivered amount; ally relation reflects to deliverer
    let ops = vec![
        op("agent_add_relation_with_agent", vec![i(2), i(AGENT), i(1)]),
        op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(0), i(2), i(AGENT), i(20)]),
        op("agent_add_relation_with_agent", vec![i(2), i(AGENT), i(-1)]),
        op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(1), i(2), i(AGENT), i(15), i(99)]),
        op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(2), i(2), i(AGENT), i(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.regs[0], 20, "ally friendly fire hit the deliverer and returned 20");
    assert_eq!(vm.agent_state(2).hp, 80, "deliverer took the reflected 20");
    assert_eq!(vm.regs[1], 15, "enemy relation hit the target and returned 15");
    assert_eq!(vm.agent_state(AGENT).hp, 55, "70 - 15");
    assert_eq!(vm.regs[2], 0, "value <= 0 deals 0 and returns 0");
    assert!(vm.run_ops(&[op("agent_deliver_damage_to_agent_advanced", vec![Arg::Reg(3), i(2), i(AGENT), i(999)])]).unwrap());
    assert_eq!(vm.regs[3], 55, "damage is capped by remaining hp");
    assert_eq!(vm.agent_state(AGENT).hp, 0);
    assert!(!vm.agent_state(AGENT).alive && vm.agent_state(AGENT).wounded);
    // damaged unseen target creates its default state
    assert!(vm.run_ops(&[op("agent_deliver_damage_to_agent", vec![i(1), i(500), i(10)])]).unwrap());
    assert_eq!(vm.agent_state(500).hp, 90);
    // error: advanced destination must be writable
    assert_eq!(
        vm.run_ops(&[op("agent_deliver_damage_to_agent_advanced", vec![i(5), i(1), i(2), i(3)])]),
        Err(SimError::BadTarget { op: "agent_deliver_damage_to_agent_advanced".into(), arg: "Int(5)".into() })
    );
}

// ---- animation / combat actions ---------------------------------------------------

#[test]
fn animation_attack_and_defend_records() {
    let mut vm = Vm::new();
    let ops = vec![
        op("agent_set_animation", vec![i(AGENT), i(11)]),
        op("agent_set_animation", vec![i(AGENT), i(22), i(1)]),
        op("agent_set_animation", vec![i(AGENT), i(33), i(2)]),
        op("agent_set_stand_animation", vec![i(AGENT), i(44)]),
        op("agent_set_walk_forward_animation", vec![i(AGENT), i(55)]),
        op("agent_set_animation_progress", vec![i(AGENT), i(500)]),
        op("agent_get_animation", vec![Arg::Reg(0), i(AGENT), i(0)]),
        op("agent_get_animation", vec![Arg::Reg(1), i(AGENT), i(1)]),
        op("agent_get_animation", vec![Arg::Reg(2), i(AGENT), i(9)]),
        op("agent_set_attack_action", vec![i(AGENT), i(2), i(1)]),
        op("agent_get_attack_action", vec![Arg::Reg(3), i(AGENT)]),
        op("agent_get_action_dir", vec![Arg::Reg(4), i(AGENT)]),
        op("agent_set_attack_action", vec![i(AGENT), i(3)]),
        op("agent_get_attack_action", vec![Arg::Reg(5), i(AGENT)]),
        op("agent_get_action_dir", vec![Arg::Reg(6), i(AGENT)]),
        op("agent_set_attack_action", vec![i(AGENT), i(-1), i(0)]),
        op("agent_get_attack_action", vec![Arg::Reg(7), i(AGENT)]),
        op("agent_get_action_dir", vec![Arg::Reg(8), i(AGENT)]),
        op("agent_set_attack_action", vec![i(AGENT), i(-2)]),
        op("agent_get_attack_action", vec![Arg::Reg(9), i(AGENT)]),
        op("agent_set_defend_action", vec![i(AGENT), i(2), i(750)]),
        op("agent_get_defend_action", vec![Arg::Reg(10), i(AGENT)]),
        op("agent_set_defend_action", vec![i(AGENT), i(-2), i(0)]),
        op("agent_get_defend_action", vec![Arg::Reg(11), i(AGENT)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..3], &[33, 22, 0], "channel != 1 writes the lower body (guess), channel 1 upper, other part 0");
    assert_eq!(&vm.regs[3..9], &[1, 2, 2, 3, 7, -1], "hold=readying/slashright, release=releasing/overswing, cancel");
    assert_eq!(&vm.regs[9..12], &[0, 2, 0], "clear=free, defend blocking, clear=free");
    let st = vm.agent_state(AGENT);
    assert_eq!((st.stand_animation, st.walk_forward_animation, st.animation_progress), (44, 55, 500));
    assert_eq!((st.attack_action, st.attack_hold, st.attack_state), (-2, 0, 0));
    assert_eq!((st.defend_action, st.defend_duration_ms, st.defend_state), (-2, 0, 0));
}

// ---- movement targets, AI records, error paths ------------------------------------

#[test]
fn movement_targets_ai_and_position_errors() {
    let pos1 = Pos { x_um: 1_000_000, y_um: 2_000_000, z_um: 3_000_000, rot_z_deg: 45 };
    let look = Pos { x_um: 9_000_000, y_um: 0, z_um: 0, rot_z_deg: 0 };
    let mut st = AgentState::default();
    st.look_position = look;
    st.speed = Pos { x_um: 150_000, y_um: -50_000, z_um: 0, rot_z_deg: 0 };
    st.ai_behavior_target = 41;
    st.ai_move_target = 42;
    st.cached_enemies = vec![5, -1, 6];
    let mut dead = AgentState::default();
    dead.active = false;
    let mut vm = Vm::with_seed(
        Seed::new()
            .agent_state(AGENT, st)
            .agent_state(6, dead)
            .agent_state(5, AgentState::default())
            .agent_position(AGENT, pos1),
    );
    vm.positions[9] = pos1;
    let ops = vec![
        op("agent_get_look_position", vec![pos_reg(1), i(AGENT)]),
        op("agent_get_speed", vec![pos_reg(2), i(AGENT)]),
        op("agent_set_look_target_agent", vec![i(AGENT), i(5)]),
        op("agent_ai_get_look_target", vec![Arg::Reg(0), i(AGENT)]),
        op("agent_set_look_target_position", vec![i(AGENT), pos_reg(1)]),
        op("agent_ai_get_behavior_target", vec![Arg::Reg(1), i(AGENT)]),
        op("agent_ai_get_move_target", vec![Arg::Reg(2), i(AGENT)]),
        op("agent_ai_get_num_cached_enemies", vec![Arg::Reg(3), i(AGENT)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(4), i(AGENT), i(0)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(5), i(AGENT), i(1)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(6), i(AGENT), i(2)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(7), i(AGENT), i(9)]),
        op("agent_ai_get_cached_enemy", vec![Arg::Reg(8), i(AGENT), i(-1)]),
        op("agent_set_scripted_destination", vec![i(AGENT), pos_reg(9)]),
        op("agent_get_scripted_destination", vec![pos_reg(3), i(AGENT)]),
        op("agent_set_scripted_destination", vec![i(AGENT), pos_reg(9), i(1)]),
        op("agent_clear_scripted_mode", vec![i(AGENT)]),
        op("agent_get_scripted_destination", vec![pos_reg(4), i(AGENT)]),
        op("agent_set_scripted_destination_no_attack", vec![i(AGENT), pos_reg(9), i(0)]),
        op("agent_get_scripted_destination", vec![pos_reg(5), i(AGENT)]),
        op("agent_start_running_away", vec![i(AGENT), pos_reg(9)]),
        op("agent_is_routed", vec![i(AGENT)]),
        op("agent_stop_running_away", vec![i(AGENT)]),
        Op::neg("agent_is_routed", vec![i(AGENT)]),
        op("agent_set_position", vec![i(AGENT), pos_reg(9)]),
        op("agent_get_position", vec![pos_reg(6), i(AGENT)]),
        op("agent_get_bone_position", vec![pos_reg(7), i(AGENT), i(0)]),
        op("agent_get_bone_position", vec![pos_reg(8), i(AGENT), i(0), i(1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.positions[1], look, "look position snapshot");
    assert_eq!(vm.positions[2].x_um, 150_000);
    assert_eq!(vm.regs[0], 5, "look target agent shared with agent_set_look_target_agent");
    assert_eq!(&vm.regs[1..4], &[41, 42, 3]);
    assert_eq!(&vm.regs[4..9], &[5, -1, -1, -1, -1], "cached: active 5 -> 5, -1 stays -1, inactive 6 reads -1, out of range and negative -1");
    assert_eq!(vm.positions[3], pos1);
    assert_eq!(vm.positions[4], Pos::default(), "clear_scripted_mode zeroed destination");
    assert_eq!(vm.positions[5], pos1, "no_attack destination snapshotted");
    assert_eq!(vm.positions[7], Pos::default(), "local bone position is zero (guess)");
    assert_eq!(vm.positions[8], pos1, "global bone position is the agent position (guess)");
    let st = vm.agent_state(AGENT);
    assert_eq!(st.look_target_agent, 5);
    assert_eq!(st.look_target_position, Some(look));
    assert!(st.scripted_mode && st.scripted_no_attack && !st.scripted_no_rethink);
    assert!(st.run_away_destination.is_none(), "stop_running_away cleared destination");
    // pos0 is ignored as escape destination; omitted optional arg also accepted
    assert!(vm.run_ops(&[op("agent_start_running_away", vec![i(AGENT), pos_reg(0)])]).unwrap());
    assert!(vm.agent_state(AGENT).run_away_destination.is_none());
    assert!(vm.run_ops(&[op("agent_start_running_away", vec![i(AGENT)])]).unwrap());
    // position-register argument errors
    assert_eq!(
        vm.run_ops(&[op("agent_get_scripted_destination", vec![Arg::Int(500), i(AGENT)])]),
        Err(SimError::BadTarget { op: "agent_get_scripted_destination".into(), arg: "Int(500)".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_set_scripted_destination", vec![i(AGENT), Arg::Int(500)])]),
        Err(SimError::BadTarget { op: "agent_set_scripted_destination".into(), arg: "Int(500)".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_is_in_line_of_sight", vec![i(AGENT), Arg::Int(500)])]),
        Err(SimError::BadTarget { op: "agent_is_in_line_of_sight".into(), arg: "Int(500)".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_set_look_target_position", vec![i(AGENT), Arg::Text("@x".into())])]),
        Err(SimError::BadTarget { op: "agent_set_look_target_position".into(), arg: "Text(\"@x\")".into() })
    );
}

// ---- equipment and ammo -----------------------------------------------------------

#[test]
fn equipment_slots_hints_armor_unequip_and_ammo() {
    let mut vm = Vm::with_seed(
        Seed::new()
            // kit itp_type_* constants: head 12, body 13, foot 14, hand 15, horse 1, animal 19
            .item_type(204, 12)
            .item_type(205, 13)
            .item_type(206, 14)
            .item_type(207, 15)
            .item_type(208, 1)
            .item_type(209, 19),
    );
    let ops = vec![
        // unseeded type defaults to the first empty weapon slot
        op("agent_equip_item", vec![i(AGENT), i(101)]),
        // explicit 1-based weapon slot 2 -> index 1 with modifier
        op("agent_equip_item", vec![i(AGENT), i(102), i(2), i(3)]),
        // explicit slot 2 is occupied -> refused
        op("agent_equip_item", vec![i(AGENT), i(103), i(2)]),
        // out-of-range hints refused
        op("agent_equip_item", vec![i(AGENT), i(103), i(0)]),
        op("agent_equip_item", vec![i(AGENT), i(103), i(5)]),
        op("agent_equip_item", vec![i(AGENT), i(-1)]),
        // armor goes to its fixed slot even if a weapon hint is present
        op("agent_equip_item", vec![i(AGENT), i(204)]),
        op("agent_equip_item", vec![i(AGENT), i(205), i(1), i(7)]),
        op("agent_equip_item", vec![i(AGENT), i(206)]),
        op("agent_equip_item", vec![i(AGENT), i(207)]),
        // horse/animal types cannot be equipped into item slots
        op("agent_equip_item", vec![i(AGENT), i(208)]),
        op("agent_equip_item", vec![i(AGENT), i(209)]),
        op("agent_get_item_slot", vec![Arg::Reg(0), i(AGENT), i(0)]),
        op("agent_get_item_slot", vec![Arg::Reg(1), i(AGENT), i(1)]),
        op("agent_get_item_slot", vec![Arg::Reg(2), i(AGENT), i(2)]),
        op("agent_get_item_slot", vec![Arg::Reg(3), i(AGENT), i(4)]),
        op("agent_get_item_slot", vec![Arg::Reg(4), i(AGENT), i(5)]),
        op("agent_get_item_slot", vec![Arg::Reg(5), i(AGENT), i(6)]),
        op("agent_get_item_slot", vec![Arg::Reg(6), i(AGENT), i(7)]),
        op("agent_get_item_slot", vec![Arg::Reg(7), i(AGENT), i(8)]),
        op("agent_get_item_slot", vec![Arg::Reg(8), i(AGENT), i(-1)]),
        op("agent_has_item_equipped", vec![i(AGENT), i(101)]),
        op("agent_has_item_equipped", vec![i(AGENT), i(205)]),
        Op::neg("agent_has_item_equipped", vec![i(AGENT), i(208)]),
        Op::neg("agent_has_item_equipped", vec![i(AGENT), i(-1)]),
        // ammo lives per item id; getters resolve it through the slot's item
        op("agent_set_wielded_item", vec![i(AGENT), i(101)]),
        op("agent_set_ammo", vec![i(AGENT), i(101), i(12)]),
        op("agent_set_ammo", vec![i(AGENT), i(102), i(-5)]),
        op("agent_set_ammo", vec![i(AGENT), i(999), i(50)]),
        op("agent_get_ammo", vec![Arg::Reg(9), i(AGENT), i(1)]),
        op("agent_get_ammo", vec![Arg::Reg(10), i(AGENT), i(0)]),
        op("agent_get_ammo", vec![Arg::Reg(11), i(AGENT)]),
        op("agent_get_ammo_for_slot", vec![Arg::Reg(12), i(AGENT), i(0)]),
        op("agent_get_ammo_for_slot", vec![Arg::Reg(13), i(AGENT), i(1)]),
        op("agent_get_ammo_for_slot", vec![Arg::Reg(14), i(AGENT), i(2)]),
        op("agent_get_item_cur_ammo", vec![Arg::Reg(15), i(AGENT), i(0)]),
        op("agent_get_item_cur_ammo", vec![Arg::Reg(16), i(AGENT), i(9)]),
        op("agent_set_wielded_item", vec![i(AGENT), i(102)]),
        op("agent_get_ammo", vec![Arg::Reg(17), i(AGENT), i(1)]),
        op("agent_get_wielded_item", vec![Arg::Reg(18), i(AGENT), i(0)]),
        op("agent_get_wielded_item", vec![Arg::Reg(19), i(102), i(1)]),
        op("agent_get_wielded_item", vec![Arg::Reg(20), i(AGENT), i(2)]),
        op("agent_refill_ammo", vec![i(AGENT)]),
        // unequip by item (first match) and by explicit armor slot 4..7
        op("agent_unequip_item", vec![i(AGENT), i(101)]),
        op("agent_unequip_item", vec![i(AGENT), i(205), i(5)]),
        // wrong slot for item -> no change
        op("agent_unequip_item", vec![i(AGENT), i(204), i(5)]),
        Op::neg("agent_has_item_equipped", vec![i(AGENT), i(101)]),
        Op::neg("agent_has_item_equipped", vec![i(AGENT), i(205)]),
        op("agent_get_wielded_item", vec![Arg::Reg(21), i(AGENT), i(0)]),
        op("agent_get_ammo", vec![Arg::Reg(22), i(AGENT), i(1)]),
        op("agent_equip_item", vec![i(AGENT), i(101)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..9], &[101, 102, -1, 204, 205, 206, 207, -1, -1]);
    assert_eq!(&vm.regs[9..18], &[12, 12, 12, 12, 0, 0, 12, 0, 0], "ammo: wielded, total=12, 2-arg default 0 -> total, per slot, neg clamped, unseen ignored, re-wielded slot1 0");
    assert_eq!(&vm.regs[18..21], &[102, -1, -1], "wielded hand 0, hand 1 none, hand 2 none");
    assert_eq!(vm.regs[21], 102, "unequipping item 101 left the wielded 102 in hand 0");
    assert_eq!(vm.regs[22], 0, "wielded 102 recorded ammo is clamped to 0");
    let st = vm.agent_state(AGENT);
    assert_eq!(st.item_modifiers[1], 3);
    assert_eq!(st.item_modifiers[5], 0, "armor slot 5 was cleared");
    assert_eq!(st.ammo_refill_count, 1);
    assert!(!st.item_slots.contains(&208) && !st.item_slots.contains(&209));
    assert_eq!(st.item_slots[0], 101, "re-equipped 101 filled the freed weapon slot 0");
    // unequip with explicit slot requires matching item; slot 1 (weapon2) still holds 102
    assert!(vm.run_ops(&[op("agent_unequip_item", vec![i(AGENT), i(102), i(1)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).item_slots[1], -1);
    // 4-arg equip with slot 4 and modifier works when the slot is free
    assert!(vm.run_ops(&[op("agent_equip_item", vec![i(AGENT), i(103), i(4), i(2)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).item_slots[3], 103);
    // arity bounds for equip / unequip
    assert_eq!(
        vm.run_ops(&[op("agent_equip_item", vec![i(AGENT)])]),
        Err(SimError::BadArity { op: "agent_equip_item".into(), expected: ">=2".into(), got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_equip_item", vec![i(AGENT), i(1), i(1), i(0), i(0)])]),
        Err(SimError::BadArity { op: "agent_equip_item".into(), expected: "2..=4".into(), got: 5 })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_unequip_item", vec![i(AGENT), i(1), i(0), i(0)])]),
        Err(SimError::BadArity { op: "agent_unequip_item".into(), expected: "2..=3".into(), got: 4 })
    );
}

// ---- modifiers, flags, attached prop, sound, counters ------------------------------

#[test]
fn modifiers_flags_attached_prop_sound_and_counters_record_literally() {
    let mut vm = Vm::new();
    let ops = vec![
        op("agent_set_damage_modifier", vec![i(AGENT), i(120)]),
        op("agent_set_ranged_damage_modifier", vec![i(AGENT), i(80)]),
        op("agent_set_accuracy_modifier", vec![i(AGENT), i(250)]),
        op("agent_set_speed_modifier", vec![i(AGENT), i(90)]),
        op("agent_set_reload_speed_modifier", vec![i(AGENT), i(110)]),
        op("agent_set_use_speed_modifier", vec![i(AGENT), i(70)]),
        op("agent_get_damage_modifier", vec![Arg::Reg(0), i(AGENT)]),
        op("agent_get_accuracy_modifier", vec![Arg::Reg(1), i(AGENT)]),
        op("agent_get_speed_modifier", vec![Arg::Reg(2), i(AGENT)]),
        op("agent_get_reload_speed_modifier", vec![Arg::Reg(3), i(AGENT)]),
        op("agent_get_use_speed_modifier", vec![Arg::Reg(4), i(AGENT)]),
        op("agent_set_visibility", vec![i(AGENT), i(0)]),
        op("agent_set_crouch_mode", vec![i(AGENT), i(1)]),
        op("agent_get_crouch_mode", vec![Arg::Reg(5), i(AGENT)]),
        op("agent_set_crouch_mode", vec![i(AGENT), i(0)]),
        op("agent_ai_set_can_crouch", vec![i(AGENT), i(0)]),
        op("agent_ai_set_interact_with_player", vec![i(AGENT), i(0)]),
        op("agent_ai_set_always_attack_in_melee", vec![i(AGENT), i(1)]),
        op("agent_set_kick_allowed", vec![i(AGENT), i(0)]),
        op("agent_set_no_dynamics", vec![i(AGENT), i(1)]),
        op("agent_set_no_death_knock_down_only", vec![i(AGENT), i(1)]),
        op("agent_set_invulnerable_shield", vec![i(AGENT)]),
        op("agent_set_is_alarmed", vec![i(AGENT), i(1)]),
        op("agent_is_alarmed", vec![i(AGENT)]),
        op("agent_ai_set_aggressiveness", vec![i(AGENT), i(150)]),
        op("agent_set_horse_speed_factor", vec![i(AGENT), i(75)]),
        op("agent_set_speed_limit", vec![i(AGENT), i(12)]),
        op("agent_set_attached_scene_prop", vec![i(AGENT), i(300)]),
        op("agent_get_attached_scene_prop", vec![Arg::Reg(6), i(AGENT)]),
        op("agent_set_attached_scene_prop_x", vec![i(AGENT), i(11)]),
        op("agent_set_attached_scene_prop_y", vec![i(AGENT), i(22)]),
        op("agent_set_attached_scene_prop_z", vec![i(AGENT), i(33)]),
        op("agent_play_sound", vec![i(AGENT), i(404)]),
        op("agent_force_rethink", vec![i(AGENT)]),
        op("agent_force_rethink", vec![i(AGENT)]),
        op("agent_refill_wielded_shield_hit_points", vec![i(AGENT)]),
        op("agent_fade_out", vec![i(AGENT)]),
        op("agent_set_group", vec![i(AGENT), i(3)]),
        op("agent_set_team", vec![i(AGENT), i(1)]),
        op("agent_set_division", vec![i(AGENT), i(2)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[0..7], &[120, 250, 90, 110, 70, 1, 300]);
    let st = vm.agent_state(AGENT);
    assert_eq!(st.ranged_damage_modifier, 80);
    assert_eq!(st.crouch_mode, 0);
    assert!(!st.visible && !st.can_crouch && !st.interact_with_player && !st.kick_allowed);
    assert!(st.always_attack_in_melee && st.no_dynamics && st.no_death_knock_down_only);
    assert!(st.invulnerable_shield && st.alarmed && st.faded_out);
    assert_eq!(st.aggressiveness, 150);
    assert_eq!(st.horse_speed_factor, 75);
    assert_eq!(st.speed_limit_kmh, 12);
    assert_eq!((st.attached_scene_prop, st.attached_scene_prop_x, st.attached_scene_prop_y, st.attached_scene_prop_z), (300, 11, 22, 33));
    assert_eq!(st.sound, 404);
    assert_eq!(st.rethink_count, 2);
    assert_eq!(st.shield_refill_count, 1);
    assert_eq!((st.team, st.group, st.division), (1, 3, 2));
    assert!(vm.run_ops(&[op("agent_stop_sound", vec![i(AGENT)])]).unwrap());
    assert_eq!(vm.agent_state(AGENT).sound, 0);
    // toggles can turn back off
    assert!(vm
        .run_ops(&[
            op("agent_set_visibility", vec![i(AGENT), i(1)]),
            op("agent_set_kick_allowed", vec![i(AGENT), i(1)]),
            op("agent_set_is_alarmed", vec![i(AGENT), i(0)]),
            op("agent_set_no_dynamics", vec![i(AGENT), i(0)]),
        ])
        .unwrap());
    let st = vm.agent_state(AGENT);
    assert!(st.visible && st.kick_allowed && !st.alarmed && !st.no_dynamics);
    assert!(!vm.run_ops(&[op("agent_is_alarmed", vec![i(AGENT)])]).unwrap());
}

// ---- relations and offers ---------------------------------------------------------

#[test]
fn relations_are_symmetric_and_offers_expire_on_the_mission_clock() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("agent_add_relation_with_agent", vec![i(1), i(2), i(1)]),
            op("agent_add_relation_with_agent", vec![i(1), i(3), i(-1)]),
            op("agent_add_relation_with_agent", vec![i(1), i(1), i(0)]),
            op("agent_add_offer_with_timeout", vec![i(1), i(2), i(1000)]),
            op("agent_add_offer_with_timeout", vec![i(1), i(3), i(0)]),
            op("agent_add_offer_with_timeout", vec![i(1), i(4), i(-5)]),
        ])
        .unwrap());
    assert_eq!(vm.agent_state(1).relations.get(&2), Some(&1));
    assert_eq!(vm.agent_state(2).relations.get(&1), Some(&1), "relation mirrored on the other agent");
    assert_eq!(vm.agent_state(3).relations.get(&1), Some(&-1));
    assert_eq!(vm.agent_state(1).relations.get(&1), Some(&0));
    assert!(vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(2)])]).unwrap());
    assert!(vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(3)])]).unwrap(), "duration 0 is infinite");
    assert!(vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(4)])]).unwrap(), "negative duration treated as infinite (guess)");
    assert!(!vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(2), i(1)])]).unwrap(), "offer is held by the receiver only");
    vm.advance_mission_ms(999);
    assert!(vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(2)])]).unwrap());
    vm.advance_mission_ms(1);
    assert!(!vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(2)])]).unwrap(), "expired at the exact deadline (guess)");
    assert!(vm.run_ops(&[Op::neg("agent_check_offer_from_agent", vec![i(1), i(2)])]).unwrap());
    assert!(vm.run_ops(&[op("agent_check_offer_from_agent", vec![i(1), i(3)])]).unwrap(), "infinite offer survives");
    // clearing relations removes both directions but leaves offers alone
    assert!(vm.run_ops(&[op("agent_clear_relations_with_agents", vec![i(1)])]).unwrap());
    assert!(vm.agent_state(1).relations.is_empty());
    assert!(!vm.agent_state(2).relations.contains_key(&1));
    assert!(!vm.agent_state(3).relations.contains_key(&1));
    assert!(!vm.agent_state(1).offers.get(&3).is_none());
    // clearing one agent's relations twice is idempotent
    assert!(vm.run_ops(&[op("agent_clear_relations_with_agents", vec![i(99)])]).unwrap());
}

// ---- mission talk, duel, time speed -----------------------------------------------

#[test]
fn mission_talk_duel_and_time_speed_ops() {
    let mut vm = Vm::new();
    assert_eq!(vm.mission_time_speed_fp, None);
    // default speed reads 1x in the current fixed-point multiplier units
    assert!(vm.run_ops(&[op("mission_get_time_speed", vec![Arg::Reg(0)])]).unwrap());
    assert_eq!(vm.regs[0], 1);
    assert!(vm.run_ops(&[op("set_fixed_point_multiplier", vec![i(1000)])]).unwrap());
    assert!(vm.run_ops(&[op("mission_get_time_speed", vec![Arg::Reg(1)])]).unwrap());
    assert_eq!(vm.regs[1], 1000, "unset default follows the multiplier");
    let ops = vec![
        op("mission_enable_talk", vec![]),
        op("mission_set_duel_mode", vec![i(1)]),
        op("mission_set_time_speed", vec![i(2000)]),
        op("mission_get_time_speed", vec![Arg::Reg(2)]),
        op("mission_time_speed_move_to_value", vec![i(500), i(1500)]),
        op("mission_get_time_speed", vec![Arg::Reg(3)]),
        op("mission_set_duel_mode", vec![i(0)]),
        op("mission_disable_talk", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.regs[2..4], &[2000, 500]);
    assert_eq!(vm.mission_time_speed_move, Some((500, 1500)));
    assert!(!vm.mission_duel_mode);
    assert!(!vm.mission_talk_enabled);
    // bad destination / arity
    assert_eq!(
        vm.run_ops(&[op("mission_get_time_speed", vec![i(5)])]),
        Err(SimError::BadTarget { op: "mission_get_time_speed".into(), arg: "Int(5)".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("mission_enable_talk", vec![i(1)])]),
        Err(SimError::BadArity { op: "mission_enable_talk".into(), expected: "exact".into(), got: 1 })
    );
}

// ---- mission camera ---------------------------------------------------------------

#[test]
fn mission_camera_position_aperture_color_target_and_animation() {
    let mut vm = Vm::new();
    let p1 = Pos { x_um: 4_000_000, y_um: 5_000_000, z_um: 6_000_000, rot_z_deg: 30 };
    vm.positions[1] = p1;
    let ops = vec![
        op("mission_cam_get_position", vec![pos_reg(2)]),
        op("mission_cam_set_position", vec![pos_reg(1)]),
        op("mission_cam_get_position", vec![pos_reg(3)]),
        op("mission_cam_get_aperture", vec![Arg::Reg(0)]),
        op("mission_cam_set_aperture", vec![i(55)]),
        op("mission_cam_get_aperture", vec![Arg::Reg(1)]),
        op("mission_cam_animate_to_aperture", vec![i(70), i(800), i(1)]),
        op("mission_cam_get_aperture", vec![Arg::Reg(2)]),
        op("mission_cam_set_screen_color", vec![i(0x11223344)]),
        op("mission_cam_animate_to_screen_color", vec![i(0x55667788), i(250)]),
        op("mission_cam_set_target_agent", vec![i(AGENT), i(1)]),
        op("mission_cam_set_animation", vec![i(91)]),
        op("mission_cam_animate_to_position_and_aperture", vec![pos_reg(1), i(30), i(400), i(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.positions[2], Pos::default(), "camera starts at the zero position");
    assert_eq!(vm.positions[3], p1, "set_position snapshot round-trips");
    assert_eq!(&vm.regs[0..3], &[0, 55, 55], "aperture starts 0, set, animation target does not change it");
    assert_eq!(vm.mission_cam_animate_aperture, Some((70, 800, 1)));
    assert_eq!(vm.mission_cam_screen_color, 0x11223344);
    assert_eq!(vm.mission_cam_animate_screen_color, Some((0x55667788, 250)));
    assert_eq!(vm.mission_cam_target_agent, AGENT);
    assert!(vm.mission_cam_target_agent_use_rotation);
    assert_eq!(vm.mission_cam_animation, 91);
    assert_eq!(vm.mission_cam_animate_position_and_aperture, Some((p1, 1, 30, 400, 0)));
    assert!(vm.run_ops(&[op("mission_cam_set_target_agent", vec![i(AGENT), i(0)])]).unwrap());
    assert!(!vm.mission_cam_target_agent_use_rotation);
    assert!(vm.run_ops(&[op("mission_cam_clear_target_agent", vec![])]).unwrap());
    assert_eq!(vm.mission_cam_target_agent, -1);
    // error: position register must be a register, destination must be writable
    assert_eq!(
        vm.run_ops(&[op("mission_cam_set_position", vec![Arg::Int(500)])]),
        Err(SimError::BadTarget { op: "mission_cam_set_position".into(), arg: "Int(500)".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("mission_cam_get_aperture", vec![i(5)])]),
        Err(SimError::BadTarget { op: "mission_cam_get_aperture".into(), arg: "Int(5)".into() })
    );
}

// ---- mission template overrides & spawn condition ---------------------------------

#[test]
fn mission_template_overrides_and_all_agents_spawned_condition() {
    let mut vm = Vm::new();
    assert!(!vm.run_ops(&[op("mission_tpl_are_all_agents_spawned", vec![])]).unwrap());
    assert!(vm.run_ops(&[Op::neg("mission_tpl_are_all_agents_spawned", vec![])]).unwrap());
    let ops = vec![
        op("mission_tpl_entry_set_override_flags", vec![i(3), i(1), i(0x1F)]),
        op("mission_tpl_entry_add_override_item", vec![i(3), i(1), i(101)]),
        op("mission_tpl_entry_add_override_item", vec![i(3), i(1), i(102)]),
        op("mission_tpl_entry_add_override_item", vec![i(3), i(1), i(101)]),
        op("mission_tpl_entry_set_override_flags", vec![i(3), i(2), i(0x02)]),
        op("mission_tpl_entry_add_override_item", vec![i(4), i(1), i(200)]),
        op("mission_tpl_entry_clear_override_items", vec![i(3), i(1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.mission_template_entry(3, 1).override_flags, 0x1F);
    assert!(vm.mission_template_entry(3, 1).override_items.is_empty(), "clear empties only that entry");
    assert_eq!(vm.mission_template_entry(3, 2).override_flags, 0x02);
    assert_eq!(vm.mission_template_entry(4, 1).override_items, vec![200]);
    // add again after clear appends in call order (duplicates allowed)
    assert!(vm.run_ops(&[
        op("mission_tpl_entry_add_override_item", vec![i(3), i(1), i(101)]),
        op("mission_tpl_entry_add_override_item", vec![i(3), i(1), i(101)]),
    ]).unwrap());
    assert_eq!(vm.mission_template_entry(3, 1).override_items, vec![101, 101]);
    // seeded truth drives the condition
    let mut seeded = Vm::with_seed(Seed::new().all_agents_spawned(true));
    assert!(seeded.run_ops(&[op("mission_tpl_are_all_agents_spawned", vec![])]).unwrap());
    assert!(!seeded.run_ops(&[Op::neg("mission_tpl_are_all_agents_spawned", vec![])]).unwrap());
    // OR-chain with the condition
    let chain = [
        Op::or("mission_tpl_are_all_agents_spawned", vec![]),
        Op::neg("mission_tpl_are_all_agents_spawned", vec![]),
    ];
    assert!(seeded.run_ops(&chain).unwrap());
}

// ---- optional arities accepted ----------------------------------------------------

#[test]
fn optional_argument_forms_are_all_accepted() {
    let mut vm = Vm::new();
    let forms: Vec<(&str, Vec<Vec<Arg>>)> = vec![
        ("agent_start_running_away", vec![vec![i(1)], vec![i(1), pos_reg(1)]]),
        ("agent_set_scripted_destination", vec![
            vec![i(1), pos_reg(1)],
            vec![i(1), pos_reg(1), i(1)],
            vec![i(1), pos_reg(1), i(0), i(1)],
        ]),
        ("agent_set_scripted_destination_no_attack", vec![vec![i(1), pos_reg(1)], vec![i(1), pos_reg(1), i(1)]]),
        ("agent_set_attack_action", vec![vec![i(1), i(0)], vec![i(1), i(0), i(1)]]),
        ("agent_get_ammo", vec![vec![Arg::Reg(0), i(1)], vec![Arg::Reg(0), i(1), i(1)]]),
        ("agent_deliver_damage_to_agent", vec![
            vec![i(1), i(2)],
            vec![i(1), i(2), i(3)],
            vec![i(1), i(2), i(3), i(4)],
        ]),
        ("agent_equip_item", vec![vec![i(1), i(2)], vec![i(1), i(2), i(1)], vec![i(1), i(2), i(1), i(0)]]),
        ("agent_unequip_item", vec![vec![i(1), i(2)], vec![i(1), i(2), i(1)]]),
        ("agent_set_hit_points", vec![vec![i(1), i(50)], vec![i(1), i(50), i(1)]]),
        ("agent_set_max_hit_points", vec![vec![i(1), i(50)], vec![i(1), i(150), i(1)]]),
        ("agent_get_kill_count", vec![vec![Arg::Reg(0), i(1)], vec![Arg::Reg(0), i(1), i(1)]]),
        ("agent_set_animation", vec![vec![i(1), i(2)], vec![i(1), i(2), i(1)]]),
        ("agent_get_bone_position", vec![vec![pos_reg(1), i(1), i(0)], vec![pos_reg(1), i(1), i(0), i(1)]]),
        ("agent_deliver_damage_to_agent_advanced", vec![
            vec![Arg::Reg(0), i(1), i(2), i(3)],
            vec![Arg::Reg(0), i(1), i(2), i(3), i(4)],
        ]),
    ];
    let listed: BTreeSet<&str> = OPTIONAL_RANGES.iter().map(|(n, _, _)| *n).collect();
    let forms_listed: BTreeSet<&str> = forms.iter().map(|(n, _)| *n).collect();
    assert_eq!(listed, forms_listed, "every optional op is exercised here");
    for (name, arg_lists) in &forms {
        for args in arg_lists {
            let result = vm.run_ops(&[op(name, args.clone())]);
            assert_eq!(result, Ok(true), "{name} with {} args should run, got {result:?}", args.len());
        }
    }
}

// ---- driver table, arity, destinations, seed --------------------------------------

fn driver_args(name: &str) -> Vec<Arg> {
    let d = Arg::Reg(0);
    let p = pos_reg(1);
    match name {
        // 0 args
        "mission_enable_talk" | "mission_disable_talk" | "mission_tpl_are_all_agents_spawned"
        | "mission_cam_clear_target_agent" => vec![],
        // 1 arg: agent id / destination / position
        "agent_refill_wielded_shield_hit_points" | "agent_force_rethink" | "agent_clear_scripted_mode"
        | "agent_fade_out" | "agent_stop_running_away" | "agent_stop_sound" | "agent_refill_ammo"
        | "agent_set_invulnerable_shield" | "agent_clear_relations_with_agents" => vec![i(1)],
        "agent_is_active" | "agent_is_alarmed" | "agent_is_alive" | "agent_is_ally"
        | "agent_is_defender" | "agent_is_human" | "agent_is_in_parried_animation"
        | "agent_is_in_special_mode" | "agent_is_non_player" | "agent_is_routed"
        | "agent_is_wounded" => vec![i(1)],
        "mission_set_time_speed" | "mission_set_duel_mode" | "mission_cam_set_screen_color"
        | "mission_cam_set_aperture" | "mission_cam_set_animation" => vec![i(1)],
        "mission_cam_get_position" | "mission_cam_set_position" => vec![p],
        "mission_get_time_speed" | "mission_cam_get_aperture" => vec![Arg::Reg(0)],
        // 2 args, destination first (position destinations)
        "agent_get_look_position" | "agent_get_scripted_destination" | "agent_get_speed" => vec![p, i(1)],
        // 2 args, destination first (scalar destinations)
        "agent_get_accuracy_modifier" | "agent_get_action_dir" | "agent_get_attached_scene_prop"
        | "agent_get_attack_action" | "agent_get_class" | "agent_get_combat_state"
        | "agent_get_crouch_mode" | "agent_get_damage_modifier" | "agent_get_defend_action"
        | "agent_get_division" | "agent_get_entry_no" | "agent_get_group" | "agent_get_horse"
        | "agent_get_item_id" | "agent_get_number_of_enemies_following" | "agent_get_party_id"
        | "agent_get_player_id" | "agent_get_reload_speed_modifier" | "agent_get_rider"
        | "agent_get_simple_behavior" | "agent_get_speed_modifier" | "agent_get_team"
        | "agent_get_time_elapsed_since_removed" | "agent_get_troop_id"
        | "agent_get_use_speed_modifier" | "agent_ai_get_behavior_target"
        | "agent_ai_get_look_target" | "agent_ai_get_move_target"
        | "agent_ai_get_num_cached_enemies" | "agent_get_ammo" | "agent_get_kill_count" => {
            vec![d, i(1)]
        }
        // 2 args, statements / conditions
        "agent_ai_set_aggressiveness" | "agent_ai_set_always_attack_in_melee"
        | "agent_ai_set_can_crouch" | "agent_ai_set_interact_with_player"
        | "agent_set_accuracy_modifier" | "agent_set_animation_progress"
        | "agent_set_attached_scene_prop" | "agent_set_attached_scene_prop_x"
        | "agent_set_attached_scene_prop_y" | "agent_set_attached_scene_prop_z"
        | "agent_set_crouch_mode" | "agent_set_damage_modifier" | "agent_set_division"
        | "agent_set_group" | "agent_set_horse_speed_factor" | "agent_set_is_alarmed"
        | "agent_set_kick_allowed" | "agent_set_look_target_agent"
        | "agent_set_max_hit_points" | "agent_set_no_death_knock_down_only"
        | "agent_set_no_dynamics" | "agent_set_ranged_damage_modifier"
        | "agent_set_reload_speed_modifier" | "agent_set_speed_limit"
        | "agent_set_speed_modifier" | "agent_set_stand_animation" | "agent_set_team"
        | "agent_set_use_speed_modifier" | "agent_set_visibility"
        | "agent_set_walk_forward_animation" | "agent_set_wielded_item"
        | "agent_play_sound" | "agent_has_item_equipped" | "agent_equip_item"
        | "agent_set_animation" | "agent_set_attack_action" | "agent_unequip_item" => {
            vec![i(1), i(2)]
        }
        "agent_check_offer_from_agent" => vec![i(1), i(2)],
        "agent_deliver_damage_to_agent" => vec![i(1), i(2), i(3)],
        "agent_is_in_line_of_sight" | "agent_set_look_target_position" => vec![i(1), p],
        "agent_set_scripted_destination" | "agent_set_scripted_destination_no_attack" => {
            vec![i(1), p]
        }
        "agent_set_position" => vec![i(1), p],
        "agent_start_running_away" => vec![i(1)],
        "mission_time_speed_move_to_value" | "mission_cam_set_target_agent"
        | "mission_tpl_entry_clear_override_items" => vec![i(1), i(2)],
        "mission_cam_animate_to_screen_color" => vec![i(1), i(2)],
        // 3 args, destination first
        "agent_get_ammo_for_slot" | "agent_get_animation" | "agent_get_item_cur_ammo"
        | "agent_get_item_slot" | "agent_get_wielded_item" | "agent_ai_get_cached_enemy" => {
            vec![d, i(1), i(0)]
        }
        "agent_get_bone_position" => vec![p, i(1), i(0)],
        // 3+ args, statements
        "agent_add_offer_with_timeout" | "agent_add_relation_with_agent" => {
            vec![i(1), i(2), i(3)]
        }
        "agent_deliver_damage_to_agent_advanced" => vec![d, i(1), i(2), i(3)],
        "agent_set_ammo" | "agent_set_defend_action" | "agent_set_hit_points"
        | "mission_cam_animate_to_aperture" | "mission_tpl_entry_add_override_item"
        | "mission_tpl_entry_set_override_flags" => vec![i(1), i(2), i(3)],
        "mission_cam_animate_to_position_and_aperture" => vec![p, i(1), i(2), i(0)],
        other => panic!("no driver args for {other}"),
    }
}

fn expected_exact(n: usize) -> &'static str {
    match n {
        1 => "1",
        2 => "2",
        3 => "3",
        _ => "exact",
    }
}

#[test]
fn all_133_v04_ops_are_supported_classified_and_execute_through_the_driver() {
    assert_eq!(NEW_OPS.len(), 133, "SIM_EKSIK V04 list size");
    let unique: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(unique.len(), NEW_OPS.len(), "no duplicate names");
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    for (label, ops) in op_classes() {
        if *label == "agent_state" {
            assert_eq!(ops.len(), 112, "agent_state class size");
        }
        if *label == "mission_state" {
            assert_eq!(ops.len(), 21, "mission_state class size");
        }
        classified.extend(ops.iter().copied());
    }
    for name in NEW_OPS {
        assert!(supported_ops().contains(name), "{name} is in supported_ops()");
        assert!(classified.contains(name), "{name} is classified for uw sim --list");
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert!(result.is_ok(), "{name} driver call failed: {result:?}");
    }
    // driver args cover every optional range exactly once
    for (name, min, max) in OPTIONAL_RANGES {
        let args = driver_args(name);
        assert!(args.len() >= *min && args.len() <= *max, "{name} driver args in range");
    }
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn every_kit_agent_and_mission_native_is_now_supported() {
    // Cross-check against kit-meta/easy/ops.json: after V04 there must be no
    // `agent_*` / `mission_*` kit native left outside supported_ops().
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut kit_agent = Vec::new();
    let mut kit_mission = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"") {
            if let Some(end) = rest.find('"') {
                let native = &rest[..end];
                if native.starts_with("agent_") {
                    kit_agent.push(native);
                } else if native.starts_with("mission_") {
                    kit_mission.push(native);
                }
            }
        }
    }
    assert_eq!(kit_agent.len(), 117, "kit has 117 agent_* natives");
    assert_eq!(kit_mission.len(), 23, "kit has 23 mission_* natives");
    let missing_agent: Vec<&&str> = kit_agent.iter().filter(|n| !supported_ops().contains(n)).collect();
    let missing_mission: Vec<&&str> = kit_mission.iter().filter(|n| !supported_ops().contains(n)).collect();
    assert!(missing_agent.is_empty(), "unsupported agent_* kit natives remain: {missing_agent:?}");
    assert!(missing_mission.is_empty(), "unsupported mission_* kit natives remain: {missing_mission:?}");
}

#[test]
fn new_ops_match_sim_eksik_section_6_exactly() {
    // Cross-check the 133 names against docs/bilgi/SIM_EKSIK.md §6 (V04 list).
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let section = text
        .split_once("## 6. V04")
        .and_then(|(_, rest)| rest.split_once("\n## 7."))
        .map(|(sec, _)| sec)
        .expect("SIM_EKSIK section 6");
    let in_block = section.split_once("```text").and_then(|(_, rest)| rest.split_once("```")).map(|(b, _)| b).expect("code block");
    let listed: BTreeSet<&str> = in_block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split(':').next())
        .collect();
    let ours: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(listed.len(), 133, "SIM_EKSIK §6 lists 133 missing ops");
    assert_eq!(listed, ours, "the implemented V04 list equals SIM_EKSIK §6");
}

#[test]
fn wrong_arity_is_refused_for_every_v04_op() {
    for name in NEW_OPS {
        let optional = OPTIONAL_RANGES.iter().find(|(n, _, _)| n == name);
        let (min, max) = match optional {
            Some((_, min, max)) => (*min, *max),
            None => {
                let len = driver_args(name).len();
                (len, len)
            }
        };
        // too few
        if min > 0 {
            let got = min - 1;
            let expected = if optional.is_some() {
                match min {
                    1 => ">=1",
                    2 => ">=2",
                    3 => ">=3",
                    4 => ">=4",
                    _ => ">=N",
                }
            } else {
                expected_exact(min)
            };
            let mut vm = Vm::new();
            let args: Vec<Arg> = (0..got).map(|_| i(0)).collect();
            assert_eq!(
                vm.run_ops(&[op(name, args)]),
                Err(SimError::BadArity { op: (*name).to_owned(), expected, got }),
                "{name} too few args"
            );
        }
        // too many
        let got = max + 1;
        let expected = if optional.is_some() {
            match (min, max) {
                (1, 2) => "1..=2",
                (2, 3) => "2..=3",
                (2, 4) => "2..=4",
                (3, 4) => "3..=4",
                (4, 5) => "4..=5",
                _ => "range",
            }
        } else {
            expected_exact(max)
        };
        let mut vm = Vm::new();
        let args: Vec<Arg> = (0..got).map(|_| i(0)).collect();
        assert_eq!(
            vm.run_ops(&[op(name, args)]),
            Err(SimError::BadArity { op: (*name).to_owned(), expected, got }),
            "{name} too many args"
        );
    }
}

#[test]
fn getter_destinations_and_condition_ops_refuse_bad_operands_and_flags() {
    let scalar_getters = [
        "agent_get_accuracy_modifier", "agent_get_action_dir", "agent_get_ammo",
        "agent_get_ammo_for_slot", "agent_get_animation", "agent_get_attached_scene_prop",
        "agent_get_attack_action", "agent_get_class", "agent_get_combat_state",
        "agent_get_crouch_mode", "agent_get_damage_modifier", "agent_get_defend_action",
        "agent_get_division", "agent_get_entry_no", "agent_get_group", "agent_get_horse",
        "agent_get_item_cur_ammo", "agent_get_item_id", "agent_get_item_slot",
        "agent_get_kill_count", "agent_get_number_of_enemies_following", "agent_get_party_id",
        "agent_get_player_id", "agent_get_reload_speed_modifier", "agent_get_rider",
        "agent_get_simple_behavior", "agent_get_speed_modifier", "agent_get_team",
        "agent_get_time_elapsed_since_removed", "agent_get_troop_id",
        "agent_get_use_speed_modifier", "agent_get_wielded_item", "agent_ai_get_behavior_target",
        "agent_ai_get_cached_enemy", "agent_ai_get_look_target", "agent_ai_get_move_target",
        "agent_ai_get_num_cached_enemies", "mission_get_time_speed", "mission_cam_get_aperture",
    ];
    for name in scalar_getters {
        let mut args = driver_args(name);
        args[0] = i(5);
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name, args)]),
            Err(SimError::BadTarget { op: name.to_owned(), arg: "Int(5)".to_owned() }),
            "{name} refuses an unwritable destination"
        );
    }
    let pos_getters = [
        "agent_get_look_position", "agent_get_scripted_destination", "agent_get_speed",
        "agent_get_bone_position", "mission_cam_get_position",
    ];
    for name in pos_getters {
        let mut args = driver_args(name);
        args[0] = i(500);
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[op(name, args)]),
            Err(SimError::BadTarget { op: name.to_owned(), arg: "Int(500)".to_owned() }),
            "{name} refuses a non-position destination"
        );
    }
    // out-of-range register operands are refused before the op runs (read or write)
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[op("agent_get_team", vec![Arg::Reg(128), i(1)])]),
        Err(SimError::BadTarget { op: "agent_get_team".into(), arg: "reg128".into() })
    );
    assert_eq!(
        vm.run_ops(&[op("agent_is_alive", vec![Arg::Reg(200)])]),
        Err(SimError::BadTarget { op: "agent_is_alive".into(), arg: "reg200".into() })
    );
    // condition-only ops return a bool result and flip under neg
    for name in [
        "agent_is_in_special_mode", "agent_is_routed", "agent_is_alive", "agent_is_wounded",
        "agent_is_human", "agent_is_ally", "agent_is_non_player", "agent_is_defender",
        "agent_is_active", "agent_is_in_parried_animation", "agent_is_alarmed",
        "agent_has_item_equipped", "agent_check_offer_from_agent", "agent_is_in_line_of_sight",
        "mission_tpl_are_all_agents_spawned",
    ] {
        let mut vm = Vm::new();
        let positive = vm.run_ops(&[op(name, driver_args(name))]);
        let negated = vm.run_ops(&[Op::neg(name, driver_args(name))]);
        assert!(matches!(positive, Ok(true) | Ok(false)), "{name} returns a condition result, got {positive:?}");
        assert_eq!(positive, negated.map(|b| !b), "{name} neg flips the result");
    }
    // neg / this_or_next on unconditional statement ops are refused with BadTarget
    let mut vm = Vm::new();
    assert_eq!(
        vm.run_ops(&[Op::neg("agent_set_team", vec![i(1), i(2)])]),
        Err(SimError::BadTarget { op: "agent_set_team".into(), arg: "neg".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::or("agent_play_sound", vec![i(1), i(2)])]),
        Err(SimError::BadTarget { op: "agent_play_sound".into(), arg: "this_or_next".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::neg("mission_enable_talk", vec![])]),
        Err(SimError::BadTarget { op: "mission_enable_talk".into(), arg: "neg".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::or("mission_get_time_speed", vec![Arg::Reg(0)])]),
        Err(SimError::BadTarget { op: "mission_get_time_speed".into(), arg: "this_or_next".into() })
    );
}

#[test]
fn default_seed_keeps_every_new_v04_state_neutral() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.agent_states, plain.agent_states);
    assert_eq!(seeded.item_types, plain.item_types);
    assert_eq!(seeded.mission_talk_enabled, plain.mission_talk_enabled);
    assert_eq!(seeded.mission_duel_mode, plain.mission_duel_mode);
    assert_eq!(seeded.mission_all_agents_spawned, plain.mission_all_agents_spawned);
    assert_eq!(seeded.mission_time_speed_fp, plain.mission_time_speed_fp);
    assert_eq!(seeded.mission_time_speed_move, plain.mission_time_speed_move);
    assert_eq!(seeded.mission_cam_position, plain.mission_cam_position);
    assert_eq!(seeded.mission_cam_aperture, plain.mission_cam_aperture);
    assert_eq!(seeded.mission_cam_target_agent, plain.mission_cam_target_agent);
    assert_eq!(seeded.mission_template_entries, plain.mission_template_entries);
    assert_eq!(seeded.mission_clock_ms, plain.mission_clock_ms);
    assert_eq!(seeded.agent_state(AGENT), AgentState::default());
    assert_eq!(Seed::new(), Seed::default());
}

#[test]
fn seed_builders_feed_agent_state_and_apply_seed_overwrites() {
    let mut st = AgentState::default();
    st.troop = 91;
    st.team = 3;
    st.line_of_sight = false;
    st.item_slots[0] = 501;
    st.item_modifiers[0] = 2;
    st.ammo_by_item.insert(501, 40);
    let mut vm = Vm::with_seed(
        Seed::new()
            .agent_state(AGENT, st)
            .item_type(205, 13)
            .all_agents_spawned(true),
    );
    assert_eq!(vm.agent_state(AGENT).troop, 91);
    assert_eq!(vm.agent_state(AGENT).item_slots[0], 501);
    assert_eq!(vm.item_types.get(&205), Some(&13));
    assert!(vm.mission_all_agents_spawned);
    assert_eq!(vm.run_ops(&[op("agent_has_item_equipped", vec![i(AGENT), i(501)])]), Ok(true));
    assert_eq!(vm.run_ops(&[op("agent_get_ammo_for_slot", vec![Arg::Reg(0), i(AGENT), i(0)])]), Ok(true));
    assert_eq!(vm.regs[0], 40);
    // whole-state replacement on apply_seed
    let mut replacement = AgentState::default();
    replacement.troop = 92;
    vm.apply_seed(Seed::new().agent_state(AGENT, replacement));
    assert_eq!(vm.agent_state(AGENT).troop, 92);
    assert_eq!(vm.agent_state(AGENT).team, 0, "whole entry replaced");
    assert!(vm.mission_all_agents_spawned, "an empty/true-omitted seed leaves the flag alone");
    // symbolic agent names resolve like the rest of the sim
    let mut named = Vm::new();
    let ag = named.resolve_name("agent_hero");
    assert!(named
        .run_ops(&[
            op("agent_set_team", vec![name("agent_hero"), i(4)]),
            op("agent_get_team", vec![Arg::Reg(0), name("agent_hero")]),
        ])
        .unwrap());
    assert_eq!(named.regs[0], 4);
    assert_eq!(named.agent_state(ag).team, 4);
}

#[test]
fn agent_and_mission_state_support_failed_conditions_inside_try_blocks() {
    let mut vm = Vm::with_seed(Seed::new().agent_state(AGENT, {
        let mut st = AgentState::default();
        st.wounded = true;
        st.alive = false;
        st
    }));
    let ops = vec![
        op("try_begin", vec![]),
        op("agent_is_alive", vec![i(AGENT)]),
        op("assign", vec![global("branch"), i(1)]),
        op("else_try", vec![]),
        op("agent_is_wounded", vec![i(AGENT)]),
        op("assign", vec![global("branch"), i(2)]),
        op("try_end", vec![]),
        op("try_begin", vec![]),
        op("mission_tpl_are_all_agents_spawned", vec![]),
        op("assign", vec![global("spawned"), i(1)]),
        op("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("branch"), 2, "failing alive condition took else_try wounded branch");
    assert_eq!(vm.global("spawned"), 0);
}
