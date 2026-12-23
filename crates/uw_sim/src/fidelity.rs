//! What a pass here proves: how near each operation comes to what the game does.
//!
//! No class says that the game was asked. `Exact` is the kit's own description carried out, `Rough` a stand-in for
//! something the kit does not describe, and where a class of operations holds both, the lesser one is said.

use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fidelity {
    /// Does what the kit says it does.
    Exact,
    /// Works on a simple model of the map or of a fight.
    Rough,
    /// Written down, and nothing else comes of it outside the game.
    NoEffect,
    /// Not carried out at all.
    Unknown,
}

impl Fidelity {
    pub fn name(self) -> &'static str {
        match self {
            Fidelity::Exact => "exact",
            Fidelity::Rough => "rough",
            Fidelity::NoEffect => "no_effect",
            Fidelity::Unknown => "unknown",
        }
    }
}

fn of_class(class: &str) -> Fidelity {
    match class {
        "arithmetic" | "control" | "conditions" | "slots" | "strings" | "positions" | "party_roster" | "party_state" | "factions_gear" | "quest_lifecycle"
        | "menus_screens" | "time_messages" | "character" | "overlays" | "troop_state" | "item_records" | "faction_quest_scene" | "v09_map_math_core"
        | "v09_economy_helpers" | "v09_quest_encounter" => Fidelity::Exact,
        "tableau" | "text_messages" | "v09_screen_input" | "v09_player_profile" | "v09_multiplayer_server_team" | "v09_options" | "v09_sound"
        | "v09_graphics_particles" | "v09_prop_deform" => Fidelity::NoEffect,
        // party_ai, agent_state, mission_state, scene_props, v09_spawn_battle, v09_geometry_time, and what comes later
        _ => Fidelity::Rough,
    }
}

/// Where an operation differs from its class.
fn alone(op: &str) -> Option<Fidelity> {
    if crate::host::RECORDED_ONLY.contains(&op) || op.starts_with("mission_cam_") {
        return Some(Fidelity::NoEffect);
    }
    Some(match op {
        "agent_get_position" | "party_get_position" | "party_get_current_terrain" | "party_relocate_near_party" | "party_get_battle_opponent" | "party_quick_attach_to_current_battle"
        | "party_collect_attachments_to_party" | "party_leave_cur_battle" | "party_end_battle" | "party_set_next_battle_simulation_time" | "party_get_cur_town" | "party_is_in_town"
        | "party_is_in_any_town" | "party_add_xp" | "party_add_xp_to_stack" | "party_set_bandit_attraction" | "party_ignore_player" | "party_set_ignore_with_player_party"
        | "party_set_aggressiveness" | "party_set_courage" | "party_set_helpfulness" | "party_get_skill_level" | "party_get_free_companions_capacity"
        | "party_get_free_prisoners_capacity" | "party_can_join" | "party_can_join_as_prisoner" | "party_can_join_party" | "map_get_land_position_around_position"
        | "map_get_random_position_around_position" | "map_get_water_position_around_position" | "store_distance_to_party_from_party" | "distribute_party_among_party_group"
        | "store_random_party_in_range" | "store01_random_parties_in_range" | "store_random_armor" | "store_random_equipment" | "store_random_horse" | "store_random_troop_to_raise"
        | "store_random_troop_to_capture" | "heal_party" | "encounter_attack" | "leave_encounter" | "encountered_party_is_attacker" | "start_encounter" | "hero_can_join"
        | "hero_can_join_as_prisoner" | "troops_can_join" | "troops_can_join_as_prisoner" => Fidelity::Rough,
        "party_set_icon" | "party_set_extra_icon" | "party_set_banner_icon" | "party_add_particle_system" | "party_clear_particle_systems" | "set_game_menu_tableau_mesh"
        | "unlock_achievement" | "party_set_extra_text" => Fidelity::NoEffect,
        "is_currently_night" | "is_between" | "get_angle_between_positions" | "get_distance_between_positions_in_meters" | "get_sq_distance_between_position_heights"
        | "get_sq_distance_between_positions" | "get_sq_distance_between_positions_in_meters" | "position_is_behind_position" | "store_current_scene" | "remove_party"
        | "key_clicked" | "key_is_down" | "game_key_clicked" | "game_key_is_down" | "store_troop_health" | "set_visitors" | "reset_visitors" | "set_jump_entry"
        | "str_store_date" | "str_store_faction_name_link" | "str_store_party_name_link" | "str_store_troop_name_link" | "str_store_quest_name_link"
        | "get_player_agent_no" | "agent_get_troop_id" | "agent_get_team" | "agent_get_entry_no" | "agent_is_alive" | "agent_is_human" | "agent_is_non_player" | "agent_get_party_id"
        | "agent_set_hit_points" | "store_agent_hit_points" => Fidelity::Exact,
        _ => return None,
    })
}

static ALL: LazyLock<HashMap<&'static str, Fidelity>> = LazyLock::new(|| {
    let classes = crate::op_classes();
    classes.iter().flat_map(|(class, ops)| ops.iter().map(|op| (*op, alone(op).unwrap_or_else(|| of_class(class))))).collect()
});

/// How near `op` comes to the game.
pub fn fidelity(op: &str) -> Fidelity {
    let own = crate::sim_only_ops().contains(&op).then_some(Fidelity::Exact);
    ALL.get(op).copied().or(own).unwrap_or(Fidelity::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_says_what_it_proves() {
        assert_eq!(fidelity("val_add"), Fidelity::Exact);
        assert_eq!(fidelity("agent_deliver_damage_to_agent"), Fidelity::Rough);
        assert_eq!(fidelity("party_set_ai_behavior"), Fidelity::Rough);
        assert_eq!(fidelity("play_sound"), Fidelity::NoEffect);
        assert_eq!(fidelity("no_such_operation"), Fidelity::Unknown);
        for op in crate::host::RECORDED_ONLY {
            assert_eq!(fidelity(op), Fidelity::NoEffect, "{op}");
        }
        assert!(crate::supported_ops().iter().all(|op| fidelity(op) != Fidelity::Unknown));
    }
}
