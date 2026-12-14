//! Module System operation interpreter with `header_operations.py` line citations.

use std::collections::BTreeMap;

use crate::str_fmt::format_string;
use crate::{Arg, Op, Overlay, PartyStack, Pos, PropInstance, SimError, SlotSpace, TableauCall, Vm};

/// Exact list of operation names supported by `uw_sim`.
pub fn supported_ops() -> &'static [&'static str] {
    &[
        // Assignment & arithmetic
        "assign",
        "store_add",
        "store_sub",
        "store_mul",
        "store_div",
        "store_mod",
        "store_and",
        "store_or",
        "val_add",
        "val_sub",
        "val_mul",
        "val_div",
        "val_mod",
        "val_min",
        "val_max",
        "val_clamp",
        "val_abs",
        "val_and",
        "val_or",
        "val_lshift",
        "val_rshift",
        "set_fixed_point_multiplier",
        "convert_to_fixed_point",
        "convert_from_fixed_point",
        "store_sin",
        "store_cos",
        "store_tan",
        "store_asin",
        "store_acos",
        "store_atan",
        "store_atan2",
        "store_random",
        "store_random_in_range",
        // Control flow & scripts
        "try_begin",
        "else_try",
        "try_end",
        "try_for_range",
        "try_for_range_backwards",
        "try_for_agents",
        "try_for_parties",
        "call_script",
        "store_script_param",
        "store_script_param_1",
        "store_script_param_2",
        "set_trigger_result",
        "store_trigger_param",
        "store_trigger_param_1",
        "set_result_string",
        // Conditions
        "eq",
        "neq",
        "gt",
        "ge",
        "lt",
        "le",
        "is_between",
        "troop_is_hero",
        "check_quest_active",
        "check_quest_succeeded",
        "check_quest_failed",
        "check_quest_concluded",
        // Slots
        "troop_set_slot",
        "troop_get_slot",
        "troop_slot_eq",
        "troop_slot_ge",
        "party_set_slot",
        "party_get_slot",
        "party_slot_eq",
        "party_slot_ge",
        "agent_set_slot",
        "agent_get_slot",
        "agent_slot_eq",
        "agent_slot_ge",
        "faction_set_slot",
        "faction_get_slot",
        "faction_slot_eq",
        "faction_slot_ge",
        "item_set_slot",
        "item_get_slot",
        "item_slot_eq",
        "item_slot_ge",
        "scene_set_slot",
        "scene_get_slot",
        "scene_slot_eq",
        "scene_slot_ge",
        // Strings
        "str_clear",
        "str_store_string",
        "str_store_string_reg",
        // Sim-only inverse of `set_result_string` (Scripts, above): copies
        // `Vm.result_string` into a string register so a caller script can read a
        // `-> text` hook's answer. Not a kit operation (no header_operations.py
        // line, and no emitter produces this name); it exists only so the sim can
        // model the caller side of that channel (tests/text_windows.rs).
        "str_store_result_string",
        "str_store_troop_name",
        "str_store_party_name",
        "str_store_agent_name",
        "str_store_faction_name",
        "str_store_troop_name_plural",
        "str_store_troop_name_by_count",
        "str_store_item_name",
        "str_store_item_name_plural",
        "str_store_item_name_by_count",
        "str_store_quest_name",
        "str_store_info_page_name",
        "str_store_class_name",
        "str_is_empty",
        "troop_set_name",
        // Positions
        "init_position",
        "copy_position",
        "position_set_x",
        "position_set_y",
        "position_set_z",
        "position_get_x",
        "position_get_y",
        "position_get_z",
        "position_move_x",
        "position_move_y",
        "position_move_z",
        "position_get_rotation_around_z",
        "position_rotate_z",
        "get_distance_between_positions",
        "agent_get_position",
        "party_get_position",
        "party_set_position",
        "position_copy_origin",
        "position_copy_rotation",
        "position_transform_position_to_parent",
        "position_transform_position_to_local",
        "position_rotate_z_floating",
        "position_normalize_origin",
        "position_get_rotation_around_x",
        "position_get_rotation_around_y",
        "position_rotate_x",
        "position_rotate_y",
        "position_rotate_x_floating",
        "position_rotate_y_floating",
        "position_get_scale_x",
        "position_get_scale_y",
        "position_get_scale_z",
        "position_set_scale_x",
        "position_set_scale_y",
        "position_set_scale_z",
        // Party map AI (dispatch recorded, movement over time not simulated)
        "party_set_ai_behavior",
        "get_party_ai_behavior",
        "get_party_ai_current_behavior",
        "party_set_ai_object",
        "get_party_ai_object",
        "get_party_ai_current_object",
        "party_set_ai_target_position",
        "party_get_ai_target_position",
        "party_set_ai_patrol_radius",
        "party_set_ai_initiative",
        "party_get_ai_initiative",
        // Party rosters (member/prisoner stacks recorded, never simulated over time)
        "party_add_members",
        "party_add_prisoners",
        "party_force_add_members",
        "party_force_add_prisoners",
        "party_add_leader",
        "party_remove_members",
        "party_remove_prisoners",
        "party_wound_members",
        "party_clear",
        "party_count_members_of_type",
        "party_count_prisoners_of_type",
        "party_count_companions_of_type",
        "party_get_num_companions",
        "party_get_num_companion_stacks",
        "party_get_num_prisoners",
        "party_get_num_prisoner_stacks",
        "party_stack_get_troop_id",
        "party_stack_get_size",
        "party_stack_get_num_wounded",
        "party_prisoner_stack_get_troop_id",
        "party_prisoner_stack_get_size",
        // Factions, relations, quests & troop gear
        "store_relation",
        "set_relation",
        "store_troop_faction",
        "store_faction_of_troop",
        "troop_set_faction",
        "troop_add_item",
        // Quest lifecycle
        "start_quest",
        "complete_quest",
        "succeed_quest",
        "fail_quest",
        "cancel_quest",
        "conclude_quest",
        "set_quest_progression",
        // Menus & screens
        "jump_to_menu",
        "change_screen_return",
        "set_game_menu_tableau_mesh",
        "change_screen_mission",
        "jump_to_scene",
        "set_jump_mission",
        "modify_visitors_at_site",
        "set_visitor",
        "start_presentation",
        "presentation_set_duration",
        "mission_cam_set_mode",
        "mission_cam_animate_to_position",
        // Time & messages
        "display_message",
        "display_log_message",
        "store_current_hours",
        "store_time_of_day",
        "store_current_day",
        "store_mission_timer_a_msec",
        "store_mission_timer_b_msec",
        "store_mission_timer_c_msec",
        "store_mission_timer_a",
        "store_mission_timer_b",
        "store_mission_timer_c",
        "reset_mission_timer_a",
        "reset_mission_timer_b",
        "reset_mission_timer_c",
        // Character level & gold purses (host truth in Seed; unseeded reads 0)
        "store_character_level",
        "player_get_gold",
        "player_set_gold",
        "store_troop_gold",
        "troop_add_gold",
        "troop_remove_gold",
        // Presentation overlays (recorded dispatch state, see `Overlay`)
        "create_text_overlay",
        "create_mesh_overlay",
        "create_button_overlay",
        "create_image_button_overlay",
        "create_slider_overlay",
        "create_progress_overlay",
        "create_combo_button_overlay",
        "create_text_box_overlay",
        "create_check_box_overlay",
        "create_simple_text_box_overlay",
        "create_game_button_overlay",
        "create_in_game_button_overlay",
        "create_number_box_overlay",
        "create_listbox_overlay",
        "create_combo_label_overlay",
        "create_image_button_overlay_with_tableau_material",
        "create_mesh_overlay_with_tableau_material",
        "create_mesh_overlay_with_item_id",
        "overlay_set_text",
        "overlay_set_color",
        "overlay_set_alpha",
        "overlay_set_hilight_color",
        "overlay_set_hilight_alpha",
        "overlay_set_size",
        "overlay_set_position",
        "overlay_set_val",
        "overlay_set_boundaries",
        "overlay_set_area_size",
        "overlay_set_mesh_rotation",
        "overlay_add_item",
        "overlay_set_display",
        "overlay_set_tooltip",
        "overlay_set_container_overlay",
        "overlay_set_additional_render_height",
        "overlay_set_material",
        "overlay_obtain_focus",
        "overlay_get_position",
        "overlay_animate_to_color",
        "overlay_animate_to_alpha",
        "overlay_animate_to_highlight_color",
        "overlay_animate_to_highlight_alpha",
        "overlay_animate_to_size",
        "overlay_animate_to_position",
        "set_container_overlay",
        "show_object_details_overlay",
        // Tableau cursor (recorded dispatch, see `TableauCall`)
        "cur_tableau_add_tableau_mesh",
        "cur_item_set_tableau_material",
        "cur_scene_prop_set_tableau_material",
        "cur_map_icon_set_tableau_material",
        "cur_tableau_render_as_alpha_mask",
        "cur_tableau_set_background_color",
        "cur_agent_set_banner_tableau_material",
        "cur_tableau_set_ambient_light",
        "cur_tableau_set_camera_position",
        "cur_tableau_set_camera_parameters",
        "cur_tableau_add_point_light",
        "cur_tableau_add_sun_light",
        "cur_tableau_add_mesh",
        "cur_tableau_add_mesh_with_vertex_color",
        "cur_tableau_add_map_icon",
        "cur_tableau_add_troop",
        "cur_tableau_add_horse",
        "cur_tableau_set_override_flags",
        "cur_tableau_clear_override_items",
        "cur_tableau_add_override_item",
        "cur_tableau_add_mesh_with_scale_and_vertex_color",
        "add_troop_note_tableau_mesh",
        "add_faction_note_tableau_mesh",
        "add_party_note_tableau_mesh",
        "add_quest_note_tableau_mesh",
        "add_info_page_note_tableau_mesh",
        // Scene-prop instances (recorded state, see `PropInstance`)
        "scene_prop_get_num_instances",
        "scene_prop_get_instance",
        "scene_prop_get_visibility",
        "scene_prop_set_visibility",
        "scene_prop_set_hit_points",
        "scene_prop_get_hit_points",
        "scene_prop_get_max_hit_points",
        "scene_prop_get_team",
        "scene_prop_set_team",
        "scene_prop_set_prune_time",
        "scene_prop_set_cur_hit_points",
        "scene_prop_fade_out",
        "scene_prop_fade_in",
        "prop_instance_is_valid",
        "prop_instance_get_variation_id",
        "prop_instance_get_variation_id_2",
        "prop_instance_get_position",
        "prop_instance_get_starting_position",
        "prop_instance_get_scale",
        "prop_instance_get_scene_prop_kind",
        "prop_instance_set_scale",
        "prop_instance_set_position",
        "prop_instance_animate_to_position",
        "prop_instance_stop_animating",
        "prop_instance_is_animating",
        "prop_instance_get_animation_target_position",
        "prop_instance_enable_physics",
        "prop_instance_rotate_to_position",
        "prop_instance_initialize_rotation_angles",
        "prop_instance_refill_hit_points",
        "prop_instance_dynamics_set_properties",
        "prop_instance_dynamics_set_velocity",
        "prop_instance_dynamics_set_omega",
        "prop_instance_dynamics_apply_impulse",
        "prop_instance_receive_damage",
        "prop_instance_play_sound",
        "prop_instance_stop_sound",
        "prop_instance_clear_attached_missiles",
        "prop_instance_add_particle_system",
        "prop_instance_stop_all_particle_systems",
        "replace_prop_instance",
        "replace_scene_props",
    ]
}

/// The supported names grouped by class (ROADMAP H5): the same comment
/// groups as [`supported_ops`], made machine-readable so `uw sim --list`
/// can print the exact boundary. The classes classify 326 names (323 kit
/// natives from `kit-meta/easy/ops.json` plus the macro aliases
/// `neq`/`lt`/`le`, which the compiler emits as `neg|eq` / `neg|ge` /
/// `neg|gt`); the one remaining supported name is sim-only (see
/// [`sim_only_ops`]). The inventory test in
/// `crates/uw_sim/tests/coverage_classes.rs` pins these lists against its
/// per-class scenario expectations, so a name cannot change class (or
/// enter the sim) without a scenario saying so.
pub fn op_classes() -> &'static [(&'static str, &'static [&'static str])] {
    &[
        ("arithmetic", &[
            "assign", "store_add", "store_sub", "store_mul", "store_div", "store_mod", "store_and", "store_or",
            "val_add", "val_sub", "val_mul", "val_div", "val_mod", "val_min", "val_max", "val_clamp", "val_abs",
            "val_and", "val_or", "val_lshift", "val_rshift", "set_fixed_point_multiplier", "convert_to_fixed_point",
            "convert_from_fixed_point", "store_sin", "store_cos", "store_tan", "store_asin", "store_acos", "store_atan",
            "store_atan2", "store_random", "store_random_in_range",
        ]),
        ("control", &[
            "try_begin", "else_try", "try_end", "try_for_range", "try_for_range_backwards", "try_for_agents",
            "try_for_parties", "call_script", "store_script_param", "store_script_param_1", "store_script_param_2",
            "set_trigger_result", "store_trigger_param", "store_trigger_param_1", "set_result_string",
        ]),
        ("conditions", &[
            "eq", "neq", "gt", "ge", "lt", "le", "is_between", "troop_is_hero", "check_quest_active",
            "check_quest_succeeded", "check_quest_failed", "check_quest_concluded",
        ]),
        ("slots", &[
            "troop_set_slot", "troop_get_slot", "troop_slot_eq", "troop_slot_ge", "party_set_slot", "party_get_slot",
            "party_slot_eq", "party_slot_ge", "agent_set_slot", "agent_get_slot", "agent_slot_eq", "agent_slot_ge",
            "faction_set_slot", "faction_get_slot", "faction_slot_eq", "faction_slot_ge", "item_set_slot",
            "item_get_slot", "item_slot_eq", "item_slot_ge", "scene_set_slot", "scene_get_slot", "scene_slot_eq",
            "scene_slot_ge",
        ]),
        ("strings", &[
            "str_clear", "str_store_string", "str_store_string_reg", "str_store_troop_name", "str_store_party_name",
            "str_store_agent_name", "str_store_faction_name", "str_store_troop_name_plural",
            "str_store_troop_name_by_count", "str_store_item_name", "str_store_item_name_plural",
            "str_store_item_name_by_count", "str_store_quest_name", "str_store_info_page_name",
            "str_store_class_name", "str_is_empty", "troop_set_name",
        ]),
        ("positions", &[
            "init_position", "copy_position", "position_set_x", "position_set_y", "position_set_z", "position_get_x",
            "position_get_y", "position_get_z", "position_move_x", "position_move_y", "position_move_z",
            "position_get_rotation_around_z", "position_rotate_z", "get_distance_between_positions",
            "agent_get_position", "party_get_position", "party_set_position", "position_copy_origin",
            "position_copy_rotation", "position_transform_position_to_parent",
            "position_transform_position_to_local", "position_rotate_z_floating",
            "position_normalize_origin", "position_get_rotation_around_x", "position_get_rotation_around_y",
            "position_rotate_x", "position_rotate_y", "position_rotate_x_floating", "position_rotate_y_floating",
            "position_get_scale_x", "position_get_scale_y", "position_get_scale_z", "position_set_scale_x",
            "position_set_scale_y", "position_set_scale_z",
        ]),
        ("party_ai", &[
            "party_set_ai_behavior", "get_party_ai_behavior", "get_party_ai_current_behavior",
            "party_set_ai_object", "get_party_ai_object", "get_party_ai_current_object",
            "party_set_ai_target_position", "party_get_ai_target_position", "party_set_ai_patrol_radius",
            "party_set_ai_initiative", "party_get_ai_initiative",
        ]),
        ("party_roster", &[
            "party_add_members", "party_add_prisoners", "party_force_add_members", "party_force_add_prisoners",
            "party_add_leader", "party_remove_members", "party_remove_prisoners",
            "party_wound_members", "party_clear", "party_count_members_of_type", "party_count_prisoners_of_type",
            "party_count_companions_of_type", "party_get_num_companions", "party_get_num_companion_stacks",
            "party_get_num_prisoners", "party_get_num_prisoner_stacks", "party_stack_get_troop_id",
            "party_stack_get_size", "party_stack_get_num_wounded", "party_prisoner_stack_get_troop_id",
            "party_prisoner_stack_get_size",
        ]),
        ("factions_gear", &[
            "store_relation", "set_relation", "store_troop_faction", "store_faction_of_troop", "troop_set_faction",
            "troop_add_item",
        ]),
        ("quest_lifecycle", &[
            "start_quest", "complete_quest", "succeed_quest", "fail_quest", "cancel_quest", "conclude_quest",
            "set_quest_progression",
        ]),
        ("menus_screens", &[
            "jump_to_menu", "change_screen_return", "set_game_menu_tableau_mesh", "change_screen_mission",
            "jump_to_scene", "set_jump_mission", "modify_visitors_at_site", "set_visitor", "start_presentation",
            "presentation_set_duration", "mission_cam_set_mode", "mission_cam_animate_to_position",
        ]),
        ("time_messages", &[
            "display_message", "display_log_message", "store_current_hours", "store_time_of_day",
            "store_current_day",
            "store_mission_timer_a_msec", "store_mission_timer_b_msec", "store_mission_timer_c_msec",
            "store_mission_timer_a", "store_mission_timer_b", "store_mission_timer_c", "reset_mission_timer_a",
            "reset_mission_timer_b", "reset_mission_timer_c",
        ]),
        ("character", &[
            "store_character_level", "player_get_gold", "player_set_gold", "store_troop_gold",
            "troop_add_gold", "troop_remove_gold",
        ]),
        ("overlays", &[
            "create_text_overlay", "create_mesh_overlay", "create_button_overlay",
            "create_image_button_overlay", "create_slider_overlay", "create_progress_overlay",
            "create_combo_button_overlay", "create_text_box_overlay", "create_check_box_overlay",
            "create_simple_text_box_overlay", "create_game_button_overlay",
            "create_in_game_button_overlay", "create_number_box_overlay", "create_listbox_overlay",
            "create_combo_label_overlay", "create_image_button_overlay_with_tableau_material",
            "create_mesh_overlay_with_tableau_material", "create_mesh_overlay_with_item_id",
            "overlay_set_text", "overlay_set_color", "overlay_set_alpha", "overlay_set_hilight_color",
            "overlay_set_hilight_alpha", "overlay_set_size", "overlay_set_position", "overlay_set_val",
            "overlay_set_boundaries", "overlay_set_area_size", "overlay_set_mesh_rotation",
            "overlay_add_item", "overlay_set_display", "overlay_set_tooltip",
            "overlay_set_container_overlay", "overlay_set_additional_render_height",
            "overlay_set_material", "overlay_obtain_focus", "overlay_get_position",
            "overlay_animate_to_color", "overlay_animate_to_alpha",
            "overlay_animate_to_highlight_color", "overlay_animate_to_highlight_alpha",
            "overlay_animate_to_size", "overlay_animate_to_position", "set_container_overlay",
            "show_object_details_overlay",
        ]),
        ("tableau", &[
            "cur_tableau_add_tableau_mesh", "cur_item_set_tableau_material",
            "cur_scene_prop_set_tableau_material", "cur_map_icon_set_tableau_material",
            "cur_tableau_render_as_alpha_mask", "cur_tableau_set_background_color",
            "cur_agent_set_banner_tableau_material", "cur_tableau_set_ambient_light",
            "cur_tableau_set_camera_position", "cur_tableau_set_camera_parameters",
            "cur_tableau_add_point_light", "cur_tableau_add_sun_light", "cur_tableau_add_mesh",
            "cur_tableau_add_mesh_with_vertex_color", "cur_tableau_add_map_icon",
            "cur_tableau_add_troop", "cur_tableau_add_horse", "cur_tableau_set_override_flags",
            "cur_tableau_clear_override_items", "cur_tableau_add_override_item",
            "cur_tableau_add_mesh_with_scale_and_vertex_color", "add_troop_note_tableau_mesh",
            "add_faction_note_tableau_mesh", "add_party_note_tableau_mesh",
            "add_quest_note_tableau_mesh", "add_info_page_note_tableau_mesh",
        ]),
        ("scene_props", &[
            "scene_prop_get_num_instances", "scene_prop_get_instance", "scene_prop_get_visibility",
            "scene_prop_set_visibility", "scene_prop_set_hit_points", "scene_prop_get_hit_points",
            "scene_prop_get_max_hit_points", "scene_prop_get_team", "scene_prop_set_team",
            "scene_prop_set_prune_time", "scene_prop_set_cur_hit_points", "scene_prop_fade_out",
            "scene_prop_fade_in", "prop_instance_is_valid", "prop_instance_get_variation_id",
            "prop_instance_get_variation_id_2", "prop_instance_get_position",
            "prop_instance_get_starting_position", "prop_instance_get_scale",
            "prop_instance_get_scene_prop_kind", "prop_instance_set_scale",
            "prop_instance_set_position", "prop_instance_animate_to_position",
            "prop_instance_stop_animating", "prop_instance_is_animating",
            "prop_instance_get_animation_target_position", "prop_instance_enable_physics",
            "prop_instance_rotate_to_position", "prop_instance_initialize_rotation_angles",
            "prop_instance_refill_hit_points", "prop_instance_dynamics_set_properties",
            "prop_instance_dynamics_set_velocity", "prop_instance_dynamics_set_omega",
            "prop_instance_dynamics_apply_impulse", "prop_instance_receive_damage",
            "prop_instance_play_sound", "prop_instance_stop_sound",
            "prop_instance_clear_attached_missiles", "prop_instance_add_particle_system",
            "prop_instance_stop_all_particle_systems", "replace_prop_instance",
            "replace_scene_props",
        ]),
    ]
}

/// Supported names with no kit operation behind them: the sim-only inverse
/// of `set_result_string` (see the Strings group in [`supported_ops`]).
/// They are listed separately so `--list` never presents them as kit ops.
pub fn sim_only_ops() -> &'static [&'static str] {
    &["str_store_result_string"]
}

#[derive(Debug, Clone)]
enum BlockFrame {
    Try {
        /// Branch indexes (`else_try` positions) + final `try_end` index.
        next_else: Option<usize>,
        end: usize,
    },
    Loop {
        var_arg: Arg,
        step: LoopStep,
        body_start: usize,
        end: usize,
    },
}

/// How a running loop gets its next turn. `try_for_agents`/`try_for_parties` and
/// `try_for_range_backwards` copy their list once; a `try_for_range` keeps its upper bound as an argument
/// and reads it again every turn (see [`Vm::loop_next`]), so a `break` that lowers the bound ends the loop.
#[derive(Debug, Clone)]
enum LoopStep {
    Range {
        /// The value the next turn's variable gets.
        next: i64,
        /// The upper bound as an argument, read again on every turn.
        upper: Arg,
    },
    Fixed {
        items: Vec<i64>,
        cursor: usize,
    },
    /// `try_for_range_backwards`: yields `next - 1`, `next - 2`, … down to `lo`.
    /// Lazy like the forward range — materialising `lo..hi` up front would allocate
    /// the whole span (and hang/OOM on a huge one) before the first turn.
    BackRange {
        /// The value yielded on the previous turn.
        next: i64,
        /// Stop before going below this bound.
        lo: i64,
    },
}

struct JumpTable {
    /// For each `try_begin` / `else_try`, the next `else_try` (if any) and matching `try_end`.
    try_next_else: BTreeMap<usize, usize>,
    block_end: BTreeMap<usize, usize>,
}

fn build_jumps(ops: &[Op]) -> Result<JumpTable, SimError> {
    let mut try_next_else = BTreeMap::new();
    let mut block_end = BTreeMap::new();
    // Stack entries: (is_try, list of branch header pcs)
    let mut stack: Vec<(bool, Vec<usize>)> = Vec::new();

    for (pc, op) in ops.iter().enumerate() {
        match op.name.as_str() {
            "try_begin" => stack.push((true, vec![pc])),
            "try_for_range"
            | "try_for_range_backwards"
            | "try_for_agents"
            | "try_for_parties" => stack.push((false, vec![pc])),
            "else_try" => {
                let Some((is_try, headers)) = stack.last_mut() else {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                };
                if !*is_try {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                }
                if let Some(&prev) = headers.last() {
                    try_next_else.insert(prev, pc);
                }
                headers.push(pc);
            }
            "try_end" => {
                let Some((_, headers)) = stack.pop() else {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                };
                for h in headers {
                    block_end.insert(h, pc);
                }
            }
            _ => {}
        }
    }
    if let Some((_, headers)) = stack.pop() {
        let pc = headers[0];
        return Err(SimError::UnbalancedBlock { op: ops[pc].name.clone(), pc });
    }
    Ok(JumpTable { try_next_else, block_end })
}

fn parse_reg_name(name: &str, prefix: &str) -> Option<usize> {
    let idx = name.strip_prefix(prefix)?.parse::<usize>().ok()?;
    (idx < 128).then_some(idx)
}

impl Vm {
    pub(crate) fn exec_frame(
        &mut self,
        ops: &[Op],
        params: &[i64],
        depth: usize,
    ) -> Result<bool, SimError> {
        if depth > self.call_depth_limit {
            return Err(SimError::CallDepthExceeded(self.call_depth_limit));
        }
        let jumps = build_jumps(ops)?;
        let mut locals: BTreeMap<String, i64> = BTreeMap::new();
        let mut blocks: Vec<BlockFrame> = Vec::new();
        let mut pc = 0usize;

        while pc < ops.len() {
            // `steps` is a public field: saturate instead of overflowing when a caller
            // presets it near usize::MAX (the limit check below still fires).
            self.steps = self.steps.saturating_add(1);
            if self.steps > self.step_limit {
                return Err(SimError::StepLimitExceeded(self.step_limit));
            }
            let op = &ops[pc];

            // A register operand outside reg0..reg127 is refused up front, for
            // reads exactly as for writes: `write_val` already errors on
            // `Arg::Reg(128..=255)`, but a *read* used to fall through to a
            // silent 0 (`regs.get(..).unwrap_or(0)`), so the same bad operand
            // was an error in destination position and invisible in source
            // position. One check here covers both (and block ops, whose
            // destinations `write_val` only reaches when the loop runs).
            for arg in &op.args {
                match arg {
                    Arg::Reg(r) if (*r as usize) >= self.regs.len() => {
                        return Err(SimError::BadTarget { op: op.name.clone(), arg: format!("reg{r}") });
                    }
                    _ => {}
                }
            }

            // Handle block delimiters first.
            match op.name.as_str() {
                // header_operations.py:17 (try_begin)
                "try_begin" => {
                    let end = jumps.block_end[&pc];
                    let next_else = jumps.try_next_else.get(&pc).copied();
                    blocks.push(BlockFrame::Try { next_else, end });
                    pc += 1;
                    continue;
                }
                // header_operations.py:19 (else_try)
                // Reached normally at the end of a succeeding branch -> jump to try_end.
                "else_try" => {
                    let Some(BlockFrame::Try { end, .. }) = blocks.pop() else {
                        return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                    };
                    pc = end + 1;
                    continue;
                }
                // header_operations.py:16 (try_end)
                "try_end" => {
                    match blocks.pop() {
                        Some(BlockFrame::Try { .. }) => {
                            pc += 1;
                        }
                        Some(BlockFrame::Loop { var_arg, step, body_start, end }) => {
                            match self.loop_next(step, &locals) {
                                Some((step, val)) => {
                                    self.write_val(&mut locals, &var_arg, val, "try_end")?;
                                    blocks.push(BlockFrame::Loop { var_arg, step, body_start, end });
                                    pc = body_start;
                                }
                                None => pc = end + 1,
                            }
                        }
                        None => return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc }),
                    }
                    continue;
                }
                // header_operations.py:21 (try_for_range, <dest>, <lower>, <upper>)
                "try_for_range" => {
                    require_arity(op, 3)?;
                    let lo = self.read_val(&locals, &op.args[1]);
                    let end = jumps.block_end[&pc];
                    let step = LoopStep::Range { next: lo, upper: op.args[2].clone() };
                    match self.loop_next(step, &locals) {
                        Some((step, val)) => {
                            self.write_val(&mut locals, &op.args[0], val, &op.name)?;
                            blocks.push(BlockFrame::Loop {
                                var_arg: op.args[0].clone(),
                                step,
                                body_start: pc + 1,
                                end,
                            });
                            pc += 1;
                        }
                        None => pc = end + 1,
                    }
                    continue;
                }
                // header_operations.py:24 (try_for_range_backwards, <dest>, <lower>, <upper>)
                "try_for_range_backwards" => {
                    require_arity(op, 3)?;
                    let lo = self.read_val(&locals, &op.args[1]);
                    let hi = self.read_val(&locals, &op.args[2]);
                    let end = jumps.block_end[&pc];
                    if lo >= hi {
                        pc = end + 1;
                    } else {
                        // hi > lo >= i64::MIN, so hi - 1 cannot underflow.
                        let first = hi - 1;
                        self.write_val(&mut locals, &op.args[0], first, &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::BackRange { next: first, lo },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                // header_operations.py:27 (try_for_agents, <dest>, [<position_no>],
                // [<radius_fixed_point>]): with a position + radius, only agents
                // inside the radius are visited (an agent with no seeded position
                // reads as the zero position, like `agent_get_position`). A
                // position without a radius has no evidenced default, so it is
                // refused rather than silently visiting everyone.
                "try_for_agents" => {
                    require_arity_range(op, 1, 3)?;
                    let end = jumps.block_end[&pc];
                    let items = match op.args.len() {
                        1 => self.agents.clone(),
                        2 => return Err(SimError::UnsupportedOp(op.name.clone())),
                        _ => {
                            let center = self.read_pos_reg(&locals, &op.args[1], &op.name)?;
                            let c = self.positions[center];
                            if self.fixed_point_multiplier == 0 {
                                return Err(SimError::DivisionByZero { op: op.name.clone() });
                            }
                            let radius_fp = self.read_val(&locals, &op.args[2]);
                            let radius_um =
                                (radius_fp as i128 * 1_000_000) / self.fixed_point_multiplier as i128;
                            if radius_um < 0 {
                                Vec::new()
                            } else {
                                let radius2 = radius_um * radius_um;
                                self.agents
                                    .iter()
                                    .copied()
                                    .filter(|&agent| {
                                        let a = self
                                            .agent_positions
                                            .get(&agent)
                                            .copied()
                                            .unwrap_or_default();
                                        let dx = a.x_um as i128 - c.x_um as i128;
                                        let dy = a.y_um as i128 - c.y_um as i128;
                                        let dz = a.z_um as i128 - c.z_um as i128;
                                        dx * dx + dy * dy + dz * dz <= radius2
                                    })
                                    .collect()
                            }
                        }
                    };
                    if items.is_empty() {
                        pc = end + 1;
                    } else {
                        self.write_val(&mut locals, &op.args[0], items[0], &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::Fixed { items, cursor: 0 },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                // header_operations.py:26 (try_for_parties, <dest>)
                "try_for_parties" => {
                    require_arity(op, 1)?;
                    let end = jumps.block_end[&pc];
                    let items = self.parties.clone();
                    if items.is_empty() {
                        pc = end + 1;
                    } else {
                        self.write_val(&mut locals, &op.args[0], items[0], &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::Fixed { items, cursor: 0 },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                _ => {}
            }

            // Regular op or can-fail condition op.
            let cond_result = self.exec_single(op, &mut locals, params, depth)?;
            if let Some(raw_ok) = cond_result {
                let passed = if op.neg { !raw_ok } else { raw_ok };
                if op.this_or_next {
                    if passed {
                        // Short-circuit the rest of the `this_or_next` OR-chain.
                        let mut skip = pc;
                        while skip < ops.len() && ops[skip].this_or_next {
                            skip += 1;
                        }
                        // Also skip the final operand of the OR-chain.
                        pc = (skip + 1).min(ops.len());
                    } else {
                        // Try the next condition in the OR-chain.
                        pc += 1;
                    }
                } else if passed {
                    pc += 1;
                } else {
                    // Condition failed -> fail innermost block or return false from script.
                    match blocks.pop() {
                        Some(BlockFrame::Try { next_else, end }) => {
                            if let Some(else_pc) = next_else {
                                let after_else = jumps.try_next_else.get(&else_pc).copied();
                                blocks.push(BlockFrame::Try { next_else: after_else, end });
                                pc = else_pc + 1;
                            } else {
                                pc = end + 1;
                            }
                        }
                        Some(BlockFrame::Loop { var_arg, step, body_start, end }) => {
                            // Warband: failing a condition inside a loop skips to the next iteration.
                            match self.loop_next(step, &locals) {
                                Some((step, val)) => {
                                    self.write_val(&mut locals, &var_arg, val, "loop_next")?;
                                    blocks.push(BlockFrame::Loop { var_arg, step, body_start, end });
                                    pc = body_start;
                                }
                                None => pc = end + 1,
                            }
                        }
                        None => return Ok(false),
                    }
                }
            } else {
                // `exec_single` ran an unconditional statement op, so `neg` /
                // `this_or_next` have nothing to negate or short-circuit: a
                // flagged unconditional op (`Op::neg("assign", …)`) used to run
                // flag-less in silence. Refuse it instead.
                if op.neg || op.this_or_next {
                    return Err(SimError::BadTarget {
                        op: op.name.clone(),
                        arg: if op.neg { "neg".to_owned() } else { "this_or_next".to_owned() },
                    });
                }
                pc += 1;
            }
        }
        Ok(true)
    }

    /// The next turn of a loop: the value its variable gets and the step that follows it, or `None` at its end.
    /// A `try_for_range` reads its upper bound from the current locals again on every turn (the compiler's `break`
    /// writes a smaller bound there, and a `while` drops it to 0 to stop); the other loops go over a list they
    /// copied when they started.
    fn loop_next(&mut self, step: LoopStep, locals: &BTreeMap<String, i64>) -> Option<(LoopStep, i64)> {
        match step {
            LoopStep::Range { next, upper } => {
                let hi = self.read_val(locals, &upper);
                (next < hi).then(|| (LoopStep::Range { next: next + 1, upper }, next))
            }
            LoopStep::Fixed { items, mut cursor } => {
                cursor += 1;
                if cursor < items.len() {
                    let val = items[cursor];
                    Some((LoopStep::Fixed { items, cursor }, val))
                } else {
                    None
                }
            }
            LoopStep::BackRange { next, lo } => {
                // next > lo >= i64::MIN here, so next - 1 cannot underflow.
                (next > lo).then(|| (LoopStep::BackRange { next: next - 1, lo }, next - 1))
            }
        }
    }

    /// Executes one non-block operation. Returns `Ok(Some(bool))` for can-fail / condition ops
    /// (including `call_script`) and `Ok(None)` for unconditional statement ops.
    fn exec_single(
        &mut self,
        op: &Op,
        locals: &mut BTreeMap<String, i64>,
        params: &[i64],
        depth: usize,
    ) -> Result<Option<bool>, SimError> {
        let name = op.name.as_str();
        match name {
            // === Assignment & arithmetic ===
            // header_operations.py:1191 (assign, <dest>, <val>)
            "assign" => {
                require_arity(op, 2)?;
                let v = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1168 (store_add, <dest>, <a1>, <a2>)
            "store_add" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_add(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1170 (store_sub, <dest>, <a1>, <a2>)
            "store_sub" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_sub(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1172 (store_mul, <dest>, <a1>, <a2>)
            "store_mul" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_mul(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1174 (store_div, <dest>, <a1>, <a2>)
            "store_div" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                if b == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], a.wrapping_div(b), name)?;
                Ok(None)
            }
            // header_operations.py:1166 (store_mod, <dest>, <a1>, <a2>)
            "store_mod" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                if b == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], a.wrapping_rem(b), name)?;
                Ok(None)
            }
            // header_operations.py:1163 (store_and, <dest>, <a1>, <a2>)
            "store_and" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]) & self.read_val(locals, &op.args[2]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1161 (store_or, <dest>, <a1>, <a2>)
            "store_or" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]) | self.read_val(locals, &op.args[2]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1184-1186,1199-1202 (store_sin/cos/tan/asin/
            // acos/atan/atan2): dest and inputs are `*_fixed_point` — degrees
            // (sin/cos/tan in, asin/acos/atan/atan2 out) scaled by the *current*
            // `fixed_point_multiplier` (engine default 1, `:1177-1179`), NOT a
            // baked-in ×1000: lowered flows set ×1000 before these ops, a
            // ×100 scenario reads its own scale. A zero multiplier (only via
            // direct field writes; the setter refuses 0) is a DivisionByZero,
            // like the other fixed-point readers. The inverse ops clamp their
            // ratio input to [-1, 1] (the engine's fixed-point domain).
            // `store_atan2`'s two inputs share one scale, so their ratio — and
            // the angle — is scale-free; only the degree output is scaled.
            "store_sin" | "store_cos" | "store_tan" => {
                require_arity(op, 2)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let rad = fp_degrees_to_radians(self.read_val(locals, &op.args[1]), self.fixed_point_multiplier);
                let v = match name {
                    "store_sin" => rad.sin(),
                    "store_cos" => rad.cos(),
                    _ => rad.tan(),
                };
                self.write_val(locals, &op.args[0], (v * self.fixed_point_multiplier as f64).round() as i64, name)?;
                Ok(None)
            }
            // header_operations.py:1199 (store_asin, <dest>, <fixed_point>)
            "store_asin" => {
                require_arity(op, 2)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let x = (self.read_val(locals, &op.args[1]) as f64 / self.fixed_point_multiplier as f64).clamp(-1.0, 1.0);
                self.write_val(locals, &op.args[0], radians_to_fp_degrees(x.asin(), self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1200 (store_acos, <dest>, <fixed_point>)
            "store_acos" => {
                require_arity(op, 2)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let x = (self.read_val(locals, &op.args[1]) as f64 / self.fixed_point_multiplier as f64).clamp(-1.0, 1.0);
                self.write_val(locals, &op.args[0], radians_to_fp_degrees(x.acos(), self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1201 (store_atan, <dest>, <fixed_point>)
            "store_atan" => {
                require_arity(op, 2)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let x = self.read_val(locals, &op.args[1]) as f64 / self.fixed_point_multiplier as f64;
                self.write_val(locals, &op.args[0], radians_to_fp_degrees(x.atan(), self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1202 (store_atan2, <dest>, <y>, <x>)
            "store_atan2" => {
                require_arity(op, 3)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let y = self.read_val(locals, &op.args[1]) as f64;
                let x = self.read_val(locals, &op.args[2]) as f64;
                self.write_val(locals, &op.args[0], radians_to_fp_degrees(y.atan2(x), self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1196 (store_random_in_range, <dest>, <low>, <high>):
            // [low, high) from the seeded stream (see `Vm::next_rand_u64`).
            "store_random_in_range" => {
                require_arity(op, 3)?;
                let low = self.read_val(locals, &op.args[1]);
                let high = self.read_val(locals, &op.args[2]);
                if high <= low {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low, high });
                }
                let span = (high as i128 - low as i128) as u64;
                let v = low.wrapping_add((self.next_rand_u64() % span) as i64);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1195 (store_random, <dest>, <max>): the
            // deprecated [0, max) form of the range op above.
            "store_random" => {
                require_arity(op, 2)?;
                let max = self.read_val(locals, &op.args[1]);
                if max <= 0 {
                    return Err(SimError::InvalidRange { op: name.to_owned(), low: 0, high: max });
                }
                let v = (self.next_rand_u64() % max as u64) as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1139 (val_add, <dest>, <operand>)
            "val_add" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_add(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1141 (val_sub, <dest>, <operand>)
            "val_sub" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_sub(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1143 (val_mul, <dest>, <operand>)
            "val_mul" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_mul(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1145 (val_div, <dest>, <operand>)
            "val_div" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                if rhs == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_div(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1147 (val_mod, <dest>, <operand>)
            "val_mod" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                if rhs == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_rem(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1149 (val_min, <dest>, <operand>)
            "val_min" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.min(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1151 (val_max, <dest>, <operand>)
            "val_max" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.max(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1153 (val_clamp, <dest>, <lower>, <upper_exclusive>)
            // dest = max(min(dest, upper_bound - 1), lower_bound)
            "val_clamp" => {
                require_arity(op, 3)?;
                let cur = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi_excl = self.read_val(locals, &op.args[2]);
                let clamped = cur.min(hi_excl.saturating_sub(1)).max(lo);
                self.write_val(locals, &op.args[0], clamped, name)?;
                Ok(None)
            }
            // header_operations.py:1155 (val_abs, <dest>)
            "val_abs" => {
                require_arity(op, 1)?;
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_abs(), name)?;
                Ok(None)
            }
            // header_operations.py:1159 (val_and, <dest>, <operand>)
            "val_and" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur & rhs, name)?;
                Ok(None)
            }
            // header_operations.py:1157 (val_or, <dest>, <operand>)
            "val_or" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur | rhs, name)?;
                Ok(None)
            }
            // header_operations.py:1136 (val_lshift, <dest>, <shift>) — the kit
            // says only "shifts the bits … by value amount"; a negative or ≥64
            // amount has no evidenced engine meaning, so it is refused
            // (`InvalidShift`) instead of being masked to a 0..64 shift.
            "val_lshift" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let sh = self.read_val(locals, &op.args[1]);
                if !(0..64).contains(&sh) {
                    return Err(SimError::InvalidShift { op: name.to_owned(), shift: sh });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_shl(sh as u32), name)?;
                Ok(None)
            }
            // header_operations.py:1137 (val_rshift, <dest>, <shift>), same rule.
            "val_rshift" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let sh = self.read_val(locals, &op.args[1]);
                if !(0..64).contains(&sh) {
                    return Err(SimError::InvalidShift { op: name.to_owned(), shift: sh });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_shr(sh as u32), name)?;
                Ok(None)
            }
            // header_operations.py:1177 (set_fixed_point_multiplier, <value>)
            "set_fixed_point_multiplier" => {
                require_arity(op, 1)?;
                let m = self.read_val(locals, &op.args[0]);
                if m == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.fixed_point_multiplier = m;
                Ok(None)
            }
            // header_operations.py:1188 (convert_to_fixed_point, <dest>)
            "convert_to_fixed_point" => {
                require_arity(op, 1)?;
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_mul(self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1189 (convert_from_fixed_point, <dest>)
            "convert_from_fixed_point" => {
                require_arity(op, 1)?;
                // The multiplier is a public field; `set_fixed_point_multiplier` guards
                // zero, a direct assignment may not. Dividing by it must not panic.
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_div(self.fixed_point_multiplier), name)?;
                Ok(None)
            }

            // === Scripts & triggers ===
            // header_operations.py:14 (call_script, <script_id>, [params...]) —
            // variadic by signature: every trailing arg is a script parameter,
            // so there is no upper arity bound to enforce here (the other
            // optional-arg ops use `require_arity_range` against their kit max).
            "call_script" => {
                require_min_arity(op, 1)?;
                // The target may be carried in a local (an indirect call through
                // a function value, B3.6): the local holds the numeric id the
                // name resolved to, so resolve the id back to its script name.
                let callee = match &op.args[0] {
                    Arg::Name(s) | Arg::Text(s) => {
                        let bare = s.strip_prefix("script_").unwrap_or(s);
                        self.scripts
                            .get(bare)
                            .cloned()
                            .ok_or_else(|| SimError::UnknownScript(s.clone()))?
                    }
                    other => {
                        let id = self.read_val(locals, other);
                        let by_id = self
                            .named_ids
                            .iter()
                            .find(|(_, value)| **value == id)
                            .map(|(script_name, _)| script_name.clone());
                        let found = by_id.and_then(|script_name| {
                            let bare = script_name.strip_prefix("script_").unwrap_or(&script_name);
                            self.scripts.get(bare).cloned()
                        });
                        found.ok_or_else(|| SimError::UnknownScript(format!("script id {id}")))?
                    }
                };
                // A string register passed here travels as its register number: script
                // params are integers (`store_script_param*` writes them into numeric
                // locals), and a local/reg holding that number is how `read_str_reg`
                // (`str_store_string_reg`, `set_result_string`, ...) finds the text
                // again. Previously `Name("s37")` went through `read_val` ->
                // `resolve_name` and became a fresh auto-id (>= 1000), so the callee's
                // string-register read of its own parameter was a BadTarget. This is a
                // register-number channel into the one shared register file, not a
                // snapshot: a callee that overwrites s37 before reading the parameter
                // changes what it sees, exactly like the window convention above.
                let call_args: Vec<i64> = op.args[1..]
                    .iter()
                    .map(|a| match a {
                        Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                            parse_reg_name(s, "s").unwrap() as i64
                        }
                        _ => self.read_val(locals, a),
                    })
                    .collect();
                let ok = self.exec_frame(&callee, &call_args, depth + 1)?;
                Ok(Some(ok))
            }
            // header_operations.py:34 (store_script_param, <dest>, <1-based index>)
            "store_script_param" => {
                require_arity(op, 2)?;
                let idx = self.read_val(locals, &op.args[1]);
                let val = if idx >= 1 {
                    params.get((idx - 1) as usize).copied().unwrap_or(0)
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:32 (store_script_param_1, <dest>)
            "store_script_param_1" => {
                require_arity(op, 1)?;
                let val = params.first().copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:33 (store_script_param_2, <dest>)
            "store_script_param_2" => {
                require_arity(op, 1)?;
                let val = params.get(1).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1113 (set_trigger_result, <val>)
            "set_trigger_result" => {
                require_arity(op, 1)?;
                self.trigger_result = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:63 (set_result_string, <string_register>): the text a `-> text` hook gives back.
            "set_result_string" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                self.result_string = self.strings[sreg].clone();
                Ok(None)
            }
            // header_operations.py:1110 (store_trigger_param_1, <dest>)
            "store_trigger_param_1" => {
                require_arity(op, 1)?;
                let val = self.trigger_params.first().copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1109 (store_trigger_param, <dest>, <1-based index>)
            "store_trigger_param" => {
                require_arity(op, 2)?;
                let idx = self.read_val(locals, &op.args[1]);
                let val = if idx >= 1 {
                    self.trigger_params.get((idx - 1) as usize).copied().unwrap_or(0)
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }

            // === Conditions ===
            // header_operations.py:41 (eq, <a>, <b>)
            "eq" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) == self.read_val(locals, &op.args[1])))
            }
            // macro neg|eq emitted directly by uw_core
            "neq" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) != self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:42 (gt, <a>, <b>)
            "gt" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) > self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:40 (ge, <a>, <b>)
            "ge" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) >= self.read_val(locals, &op.args[1])))
            }
            // macro neg|ge emitted directly by uw_core
            "lt" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) < self.read_val(locals, &op.args[1])))
            }
            // macro neg|gt emitted directly by uw_core
            "le" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) <= self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:44 (is_between, <val>, <lower>, <upper_exclusive>)
            "is_between" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi = self.read_val(locals, &op.args[2]);
                Ok(Some(v >= lo && v < hi))
            }
            // header_operations.py:593 (troop_is_hero, <troop_id>): hero is a troop-record
            // flag (`tf_hero`, docs/bilgi/anlam/asker-ve-birlik.md §6); the sim has no record
            // table, so only host-marked troops (`hero_troops`) read as heroes.
            "troop_is_hero" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                Ok(Some(self.hero_troops.contains(&trp)))
            }
            // header_operations.py:1221 (store_character_level, <destination>, [troop_id]):
            // the troop argument is optional in the header; every Native call site
            // passes one explicitly (module_dialogs.py:1470 etc.), and the omitted
            // form reads the player troop (builtin id 0), matching the header's
            // bracket convention. Unseeded troops read level 0, like unseen slots.
            "store_character_level" => {
                if op.args.is_empty() || op.args.len() > 2 {
                    return Err(SimError::BadArity { op: op.name.clone(), expected: "1..=2", got: op.args.len() });
                }
                let trp = if op.args.len() == 2 { self.read_val(locals, &op.args[1]) } else { 0 };
                let level = self.troop_levels.get(&trp).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], level, name)?;
                Ok(None)
            }
            // Gold purses (header_operations.py:152-153 player_get/set_gold,
            // :611-612 troop_add/remove_gold, :1204 store_troop_gold): one
            // per-troop purse map; unseeded troops read 0. `player_set_gold`'s
            // third argument is the cap ("set max_value to 0 if no limit is
            // wanted", :153); a purse never goes negative in the engine's
            // economy, so writes clamp at 0 (and at the cap when given).
            "player_get_gold" | "store_troop_gold" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[1]);
                let gold = self.troop_gold.get(&trp).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], gold, name)?;
                Ok(None)
            }
            "player_set_gold" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let mut value = self.read_val(locals, &op.args[1]).max(0);
                let cap = self.read_val(locals, &op.args[2]);
                if cap > 0 {
                    value = value.min(cap);
                }
                self.troop_gold.insert(trp, value);
                Ok(None)
            }
            "troop_add_gold" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let purse = self.troop_gold.entry(trp).or_insert(0);
                *purse = (*purse).saturating_add(value).max(0);
                Ok(None)
            }
            "troop_remove_gold" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let purse = self.troop_gold.entry(trp).or_insert(0);
                *purse = (*purse).saturating_sub(value).max(0);
                Ok(None)
            }
            // header_operations.py:101/:103 (check_quest_active / check_quest_succeeded,
            // <quest_id>): condition readings of host-marked quest state, like hero above.
            "check_quest_active" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                Ok(Some(self.quest_active.contains(&qst)))
            }
            "check_quest_succeeded" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                Ok(Some(self.quest_succeeded.contains(&qst)))
            }
            // header_operations.py:104/:105 (check_quest_failed / check_quest_concluded,
            // <quest_id>): condition readings of host-marked quest state, like active above.
            // `check_quest_finished` (:102) is deliberately not modeled (it stays
            // `UnsupportedOp`): the kit evidence was re-checked for the 2026-12-12
            // audit and still does not pin it down — `header_operations.py:550-552`
            // says only that succeed/fail "#also conclude", `complete_quest` carries
            // no comment at all, and Native's own uses (`module_dialogs.py:2605,2624`
            // gating reward talk on finished+succeeded/active mixes,
            // `module_scripts.py:31709-31767` succeed/end-quest scripts) show
            // finished being read alongside succeeded/active without ever stating
            // which of succeeded/failed/concluded/completed it unions. Modeling it
            // as any one of those would be inventing engine semantics the repo
            // does not evidence; it needs a game experiment (docs/CHECKUP.md).
            "check_quest_failed" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                Ok(Some(self.quest_failed.contains(&qst)))
            }
            "check_quest_concluded" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                Ok(Some(self.quest_concluded.contains(&qst)))
            }

            // === Slots (header_operations.py:239-283) ===
            "troop_set_slot" => self.slot_set(SlotSpace::Troop, op, locals),
            "troop_get_slot" => self.slot_get(SlotSpace::Troop, op, locals),
            "troop_slot_eq" => self.slot_eq(SlotSpace::Troop, op, locals),
            "troop_slot_ge" => self.slot_ge(SlotSpace::Troop, op, locals),
            "party_set_slot" => self.slot_set(SlotSpace::Party, op, locals),
            "party_get_slot" => self.slot_get(SlotSpace::Party, op, locals),
            "party_slot_eq" => self.slot_eq(SlotSpace::Party, op, locals),
            "party_slot_ge" => self.slot_ge(SlotSpace::Party, op, locals),
            "agent_set_slot" => self.slot_set(SlotSpace::Agent, op, locals),
            "agent_get_slot" => self.slot_get(SlotSpace::Agent, op, locals),
            "agent_slot_eq" => self.slot_eq(SlotSpace::Agent, op, locals),
            "agent_slot_ge" => self.slot_ge(SlotSpace::Agent, op, locals),
            "faction_set_slot" => self.slot_set(SlotSpace::Faction, op, locals),
            "faction_get_slot" => self.slot_get(SlotSpace::Faction, op, locals),
            // header_operations.py:280 (faction_slot_ge), :267 (faction_slot_eq)
            "faction_slot_eq" => self.slot_eq(SlotSpace::Faction, op, locals),
            "faction_slot_ge" => self.slot_ge(SlotSpace::Faction, op, locals),
            "item_set_slot" => self.slot_set(SlotSpace::Item, op, locals),
            "item_get_slot" => self.slot_get(SlotSpace::Item, op, locals),
            // header_operations.py:272 (item_slot_eq), :285 (item_slot_ge)
            "item_slot_eq" => self.slot_eq(SlotSpace::Item, op, locals),
            "item_slot_ge" => self.slot_ge(SlotSpace::Item, op, locals),
            "scene_set_slot" => self.slot_set(SlotSpace::Scene, op, locals),
            "scene_get_slot" => self.slot_get(SlotSpace::Scene, op, locals),
            // header_operations.py:268 (scene_slot_eq), :281 (scene_slot_ge)
            "scene_slot_eq" => self.slot_eq(SlotSpace::Scene, op, locals),
            "scene_slot_ge" => self.slot_ge(SlotSpace::Scene, op, locals),

            // === Strings (header_operations.py:588, 1297-1308) ===
            "str_clear" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[sreg].clear();
                Ok(None)
            }
            "str_store_string" => {
                require_arity(op, 2)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                let text = self.resolve_string_arg(&op.args[1]);
                let formatted = format_string(&text, &self.regs, &self.strings);
                self.strings[sreg] = formatted;
                Ok(None)
            }
            "str_store_string_reg" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let src = self.read_str_reg(locals, &op.args[1], name)?;
                let copied = self.strings[src].clone();
                self.strings[dst] = copied;
                Ok(None)
            }
            // Sim-only (see supported_ops): the inverse of `set_result_string`,
            // copying the hook answer `Vm.result_string` into a string register.
            // A snapshot (clone), like `set_result_string` itself, so later writes
            // to either side do not leak into the other.
            "str_store_result_string" => {
                require_arity(op, 1)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let answer = self.result_string.clone();
                self.strings[dst] = answer;
                Ok(None)
            }
            "str_store_troop_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let trp = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.troop_names.get(&trp).cloned().unwrap_or_default();
                Ok(None)
            }
            "str_store_party_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let pty = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.party_names.get(&pty).cloned().unwrap_or_default();
                Ok(None)
            }
            "str_store_agent_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.agent_names.get(&ag).cloned().unwrap_or_default();
                Ok(None)
            }
            // header_operations.py:1309 (str_store_faction_name, <string_register>, <faction_id>)
            "str_store_faction_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let fac = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.faction_names.get(&fac).cloned().unwrap_or_default();
                Ok(None)
            }
            // Host-seeded name stores (same pattern as troop/party/agent/
            // faction above): the *_by_count forms pick the plural name
            // unless the count is exactly 1 (module_scripts.py:16041 passes
            // the stack size). Unseeded ids read empty.
            "str_store_troop_name_plural" | "str_store_troop_name_by_count"
            | "str_store_item_name" | "str_store_item_name_plural" | "str_store_item_name_by_count"
            | "str_store_quest_name" | "str_store_info_page_name" | "str_store_class_name" => {
                let by_count = name.ends_with("_by_count");
                require_arity_range(op, if by_count { 3 } else { 2 }, if by_count { 3 } else { 2 })?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let id = self.read_val(locals, &op.args[1]);
                let text = match name {
                    "str_store_troop_name_plural" => {
                        self.troop_name_plurals.get(&id).cloned().unwrap_or_default()
                    }
                    "str_store_troop_name_by_count" => {
                        let n = self.read_val(locals, &op.args[2]);
                        let map = if n == 1 { &self.troop_names } else { &self.troop_name_plurals };
                        map.get(&id).cloned().unwrap_or_default()
                    }
                    "str_store_item_name" => self.item_names.get(&id).cloned().unwrap_or_default(),
                    "str_store_item_name_plural" => {
                        self.item_name_plurals.get(&id).cloned().unwrap_or_default()
                    }
                    "str_store_item_name_by_count" => {
                        let n = self.read_val(locals, &op.args[2]);
                        let map = if n == 1 { &self.item_names } else { &self.item_name_plurals };
                        map.get(&id).cloned().unwrap_or_default()
                    }
                    "str_store_quest_name" => self.quest_names.get(&id).cloned().unwrap_or_default(),
                    "str_store_info_page_name" => {
                        self.info_page_names.get(&id).cloned().unwrap_or_default()
                    }
                    _ => self.class_names.get(&id).cloned().unwrap_or_default(),
                };
                self.strings[dst] = text;
                Ok(None)
            }
            "str_is_empty" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                Ok(Some(self.strings[sreg].is_empty()))
            }
            "troop_set_name" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let text = match &op.args[1] {
                    Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                        let idx = parse_reg_name(s, "s").unwrap();
                        self.strings[idx].clone()
                    }
                    other => {
                        let raw = self.resolve_string_arg(other);
                        format_string(&raw, &self.regs, &self.strings)
                    }
                };
                self.troop_names.insert(trp, text);
                Ok(None)
            }

            // === Factions, relations & troop gear ===
            // header_operations.py:1232 (store_relation, <destination>, <faction_id_1>, <faction_id_2>)
            "store_relation" => {
                require_arity(op, 3)?;
                let f1 = self.read_val(locals, &op.args[1]);
                let f2 = self.read_val(locals, &op.args[2]);
                let v = self.relation(f1, f2);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:543 (set_relation, <faction_id>, <faction_id>, <value>):
            // recorded for the ordered pair as written; see `Vm::relations` on why the
            // reverse pair is not mirrored here.
            "set_relation" => {
                require_arity(op, 3)?;
                let f1 = self.read_val(locals, &op.args[0]);
                let f2 = self.read_val(locals, &op.args[1]);
                let v = self.read_val(locals, &op.args[2]);
                self.set_relation(f1, f2, v);
                Ok(None)
            }
            // header_operations.py:1224/:1225 (store_troop_faction / store_faction_of_troop,
            // <destination>, <troop_id>): two names for the same engine code (2173).
            "store_troop_faction" | "store_faction_of_troop" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[1]);
                let v = self.troop_faction(trp);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:631 (troop_set_faction, <troop_id>, <faction_id>)
            "troop_set_faction" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let fac = self.read_val(locals, &op.args[1]);
                self.set_troop_faction(trp, fac);
                Ok(None)
            }
            // header_operations.py:613 (troop_add_item, <troop_id>, <item_id>, [modifier])
            "troop_add_item" => {
                require_arity_range(op, 2, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let modifier = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.troop_items.entry(trp).or_default().push((item, modifier));
                Ok(None)
            }

            // === Quest lifecycle (header_operations.py:549-557) ===
            // Recording semantics over the seeded sets above, no engine side effects
            // beyond the state the check ops read: start activates; succeed/fail also
            // conclude (their own header comments say so) and stop being active;
            // complete marks the quest done without concluding it (the succeed/fail
            // comments' "also concludes" is what sets them apart from complete);
            // cancel stops it being active, nothing more (no failed/concluded mark is
            // evidenced for it); conclude marks it concluded and not active.
            // header_operations.py:549 (start_quest, <quest_id>)
            "start_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_active.insert(qst);
                Ok(None)
            }
            // header_operations.py:550 (complete_quest, <quest_id>)
            "complete_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_active.remove(&qst);
                Ok(None)
            }
            // header_operations.py:551 (succeed_quest, <quest_id>), #also concludes the quest
            "succeed_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_succeeded.insert(qst);
                self.quest_concluded.insert(qst);
                self.quest_active.remove(&qst);
                Ok(None)
            }
            // header_operations.py:552 (fail_quest, <quest_id>), #also concludes the quest
            "fail_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_failed.insert(qst);
                self.quest_concluded.insert(qst);
                self.quest_active.remove(&qst);
                Ok(None)
            }
            // header_operations.py:553 (cancel_quest, <quest_id>)
            "cancel_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_active.remove(&qst);
                Ok(None)
            }
            // header_operations.py:557 (conclude_quest, <quest_id>)
            "conclude_quest" => {
                require_arity(op, 1)?;
                let qst = self.read_val(locals, &op.args[0]);
                self.quest_concluded.insert(qst);
                self.quest_active.remove(&qst);
                Ok(None)
            }
            // header_operations.py:555 (set_quest_progression, <quest_id>, <value>):
            // recorded per quest; the kit has no getter op for progression.
            "set_quest_progression" => {
                require_arity(op, 2)?;
                let qst = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.quest_progression.insert(qst, v);
                Ok(None)
            }

            // === Positions (header_operations.py:300-344) ===
            "init_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p] = Pos::default();
                self.set_pos_rot_xy(p, 0, 0);
                for axis in 0..3 {
                    self.set_pos_scale_mm(p, axis, 1000);
                }
                Ok(None)
            }
            "copy_position" => {
                require_arity(op, 2)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let src = self.read_pos_reg(locals, &op.args[1], name)?;
                self.positions[dst] = self.positions[src];
                self.copy_pos_meta(dst, src);
                Ok(None)
            }
            "position_set_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                // See convert_from_fixed_point: never divide by a zero multiplier.
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].x_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_set_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].y_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_set_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].z_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_get_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].x_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].y_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].z_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:319-322 (position_move_x/y/z, <pos>, <cm>,
            // [0 = local; 1 = global]): movement is in centimeters. The flag
            // decides the axes — 1 (or any nonzero) moves along the world axes;
            // 0/absent (the engine default) moves along the position's own
            // rotated axes. The old code ignored the flag and always moved
            // globally, silently wrong on every rotated position.
            "position_move_x" | "position_move_y" | "position_move_z" => {
                require_arity_range(op, 2, 3)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let cm = self.read_val(locals, &op.args[1]);
                let global = op.args.get(2).is_some_and(|a| self.read_val(locals, a) != 0);
                let axis = match name {
                    "position_move_x" => 0,
                    "position_move_y" => 1,
                    _ => 2,
                };
                self.move_position(p, axis, cm, global);
                Ok(None)
            }
            "position_get_rotation_around_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let rot = self.positions[p].rot_z_deg;
                self.write_val(locals, &op.args[0], rot, name)?;
                Ok(None)
            }
            // header_operations.py:326 (position_rotate_z, <pos>, <degrees>,
            // [use_global_z_axis]): the flag picks the axis the turn is around —
            // the world Z when set, the position's own (local) Z otherwise. In
            // this sim's scalar rotation model (yaw in `Pos::rot_z_deg`, x/y
            // turns as slot meta) a world-Z turn is exactly a yaw increment, and
            // a local-Z turn is the same increment when the position is not
            // pitched/rolled (local Z *is* world Z then). A local-Z turn of a
            // pitched/rolled position mixes yaw and roll in a way the scalar
            // model cannot represent, so it is refused (`UnsupportedOp`) instead
            // of silently keeping only the yaw part. The origin never moves:
            // the kit's one flagged use rotates a door prop's orientation
            // in place (`module_scripts.py:10321-10326`).
            "position_rotate_z" => {
                require_arity_range(op, 2, 3)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let deg = self.read_val(locals, &op.args[1]);
                let use_global = op.args.get(2).is_some_and(|a| self.read_val(locals, a) != 0);
                let (rx, ry) = self.pos_rot_xy(p);
                if !use_global && (rx != 0 || ry != 0) {
                    return Err(SimError::UnsupportedOp(name.to_owned()));
                }
                self.positions[p].rot_z_deg =
                    self.positions[p].rot_z_deg.wrapping_add(deg).rem_euclid(360);
                Ok(None)
            }
            // header_operations.py (position_copy_origin, <dst>, <src>): origin only.
            "position_copy_origin" => {
                require_arity(op, 2)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let src = self.read_pos_reg(locals, &op.args[1], name)?;
                let (x, y, z) = {
                    let s = self.positions[src];
                    (s.x_um, s.y_um, s.z_um)
                };
                self.positions[dst].x_um = x;
                self.positions[dst].y_um = y;
                self.positions[dst].z_um = z;
                Ok(None)
            }
            // header_operations.py (position_copy_rotation, <dst>, <src>)
            "position_copy_rotation" => {
                require_arity(op, 2)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let src = self.read_pos_reg(locals, &op.args[1], name)?;
                self.positions[dst].rot_z_deg = self.positions[src].rot_z_deg;
                let (rx, ry) = self.pos_rot_xy(src);
                self.set_pos_rot_xy(dst, rx, ry);
                Ok(None)
            }
            // Rotations around x/y are stored as milli-degrees in the Position
            // slot space, and that is the unit `position_get_rotation_around_x/y`
            // hands back (the kit says only "returned as angle",
            // `header_operations.py:349-350`; milli-degrees is this sim's
            // documented unit, locked by the round-trip tests: a 30° turn reads
            // back 30_000 however it was written). The plain ops take whole
            // degrees; the *_floating ops take degrees × the *current* fixed
            // point multiplier (`header_operations.py:340-341`), converted to
            // milli-degrees through that multiplier — at ×1000 the two forms
            // agree, at any other multiplier they now still describe the same
            // angle instead of drifting apart.
            "position_get_rotation_around_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let (rx, _) = self.pos_rot_xy(p);
                self.write_val(locals, &op.args[0], rx, name)?;
                Ok(None)
            }
            "position_get_rotation_around_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let (_, ry) = self.pos_rot_xy(p);
                self.write_val(locals, &op.args[0], ry, name)?;
                Ok(None)
            }
            "position_rotate_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let deg = self.read_val(locals, &op.args[1]);
                let (rx, ry) = self.pos_rot_xy(p);
                self.set_pos_rot_xy(p, rx.wrapping_add(deg.wrapping_mul(1000)).rem_euclid(360_000), ry);
                Ok(None)
            }
            "position_rotate_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let deg = self.read_val(locals, &op.args[1]);
                let (rx, ry) = self.pos_rot_xy(p);
                self.set_pos_rot_xy(p, rx, ry.wrapping_add(deg.wrapping_mul(1000)).rem_euclid(360_000));
                Ok(None)
            }
            // Rigid transforms between position frames (usages:
            // module_scripts.py:26955-26966 team orders, :30442 map
            // projection). `to_local` expresses the third position in the
            // second position's frame (translate by -origin, rotate by
            // -origin yaw); `to_parent` is its inverse. Only the sim's
            // scalar yaw model exists (rot_z_deg), so pitch/roll of either
            // frame is ignored — the same limitation `position_rotate_z`
            // documents. All inputs are read before the destination is
            // written, so dest may alias a source register.
            "position_transform_position_to_local" | "position_transform_position_to_parent" => {
                require_arity(op, 3)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let origin = self.positions[self.read_pos_reg(locals, &op.args[1], name)?];
                let point = self.positions[self.read_pos_reg(locals, &op.args[2], name)?];
                let theta = (origin.rot_z_deg as f64).to_radians();
                let (sin, cos) = theta.sin_cos();
                let to_local = name == "position_transform_position_to_local";
                let (dx, dy) = if to_local {
                    (point.x_um - origin.x_um, point.y_um - origin.y_um)
                } else {
                    (point.x_um, point.y_um)
                };
                let (rx, ry) = if to_local {
                    (dx as f64 * cos + dy as f64 * sin, -dx as f64 * sin + dy as f64 * cos)
                } else {
                    (dx as f64 * cos - dy as f64 * sin, dx as f64 * sin + dy as f64 * cos)
                };
                let mut result = Pos {
                    x_um: rx.round() as i64,
                    y_um: ry.round() as i64,
                    z_um: 0,
                    rot_z_deg: 0,
                };
                if to_local {
                    result.z_um = point.z_um - origin.z_um;
                    result.rot_z_deg = (point.rot_z_deg - origin.rot_z_deg).rem_euclid(360);
                } else {
                    result.x_um += origin.x_um;
                    result.y_um += origin.y_um;
                    result.z_um = origin.z_um + point.z_um;
                    result.rot_z_deg = (origin.rot_z_deg + point.rot_z_deg).rem_euclid(360);
                }
                self.positions[dst] = result;
                Ok(None)
            }
            // header_operations.py (position_normalize_origin, <destination>,
            // <position_no>): the destination receives the length of the
            // position's origin vector (module_scripts.py:26956 reads the
            // enemy distance out of it, then converts from fixed point).
            "position_normalize_origin" => {
                require_arity(op, 2)?;
                let p = self.positions[self.read_pos_reg(locals, &op.args[1], name)?];
                let len = ((p.x_um as f64).powi(2) + (p.y_um as f64).powi(2) + (p.z_um as f64).powi(2))
                    .sqrt()
                    .round() as i64;
                self.write_val(locals, &op.args[0], len, name)?;
                Ok(None)
            }
            // Fixed-point sibling of `position_rotate_z` (angle in degrees ×
            // the current multiplier): same yaw-only model and the same
            // pitched/rolled local-turn refusal, milli-degree math like the
            // x/y floating rotations below.
            "position_rotate_z_floating" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let (rx, ry) = self.pos_rot_xy(p);
                if rx != 0 || ry != 0 {
                    return Err(SimError::UnsupportedOp(name.to_owned()));
                }
                let fp_deg = self.read_val(locals, &op.args[1]);
                let mdeg = ((fp_deg as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                let deg = mdeg / 1000;
                self.positions[p].rot_z_deg = self.positions[p].rot_z_deg.wrapping_add(deg).rem_euclid(360);
                Ok(None)
            }
            // Degrees × current multiplier in, milli-degrees stored (see the
            // scale note above the getters); a zero multiplier is refused like
            // the other fixed-point readers.
            "position_rotate_x_floating" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let fp_deg = self.read_val(locals, &op.args[1]);
                let mdeg = ((fp_deg as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                let (rx, ry) = self.pos_rot_xy(p);
                self.set_pos_rot_xy(p, rx.wrapping_add(mdeg).rem_euclid(360_000), ry);
                Ok(None)
            }
            "position_rotate_y_floating" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let fp_deg = self.read_val(locals, &op.args[1]);
                let mdeg = ((fp_deg as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                let (rx, ry) = self.pos_rot_xy(p);
                self.set_pos_rot_xy(p, rx, ry.wrapping_add(mdeg).rem_euclid(360_000));
                Ok(None)
            }
            // Scale: stored internally in milli-meters (default 1 m); the ops
            // speak fixed-point meters through the current multiplier, like
            // position_set_x/get_x speak fixed-point micrometers.
            "position_get_scale_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = ((self.pos_scale_mm(p, 0) as i128 * self.fixed_point_multiplier as i128) / 1000) as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_scale_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = ((self.pos_scale_mm(p, 1) as i128 * self.fixed_point_multiplier as i128) / 1000) as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_scale_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = ((self.pos_scale_mm(p, 2) as i128 * self.fixed_point_multiplier as i128) / 1000) as i64;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_set_scale_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let v = self.read_val(locals, &op.args[1]);
                let mm = ((v as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                self.set_pos_scale_mm(p, 0, mm);
                Ok(None)
            }
            "position_set_scale_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let v = self.read_val(locals, &op.args[1]);
                let mm = ((v as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                self.set_pos_scale_mm(p, 1, mm);
                Ok(None)
            }
            "position_set_scale_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let v = self.read_val(locals, &op.args[1]);
                let mm = ((v as i128 * 1000) / self.fixed_point_multiplier as i128) as i64;
                self.set_pos_scale_mm(p, 2, mm);
                Ok(None)
            }
            "get_distance_between_positions" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                // Subtract in i128: opposite-sign extremes overflow i64 (and panicked in debug).
                let dx = (self.positions[p1].x_um as i128 - self.positions[p2].x_um as i128) as f64 / 10_000.0;
                let dy = (self.positions[p1].y_um as i128 - self.positions[p2].y_um as i128) as f64 / 10_000.0;
                let dz = (self.positions[p1].z_um as i128 - self.positions[p2].z_um as i128) as f64 / 10_000.0;
                let cm = (dx * dx + dy * dy + dz * dz).sqrt().round() as i64;
                self.write_val(locals, &op.args[0], cm, name)?;
                Ok(None)
            }

            // header_operations.py:770 (agent_get_position, <position_no>, <agent_id>):
            // copies the host-seeded agent position into the register; an agent the host
            // never placed hands over the zero position, like an unseen name reads empty.
            "agent_get_position" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.agent_positions.get(&ag).copied().unwrap_or_default();
                Ok(None)
            }

            // === Party positions & map AI (header_operations.py:669-670, 683-688, 1280-1282) ===
            // Recording semantics only, like every other family here: a set op stores the
            // dispatch (behavior/object/radius/initiative literally, positions as a snapshot
            // of the register at call time) and a get op reads that store back. Nothing
            // walks a party toward its target over time — that movement is the engine's,
            // and no op here advances a party position except the explicit
            // `party_set_position` teleport dispatch below. The current-pair getters
            // (:1283-1284) read the recorded dispatch too (see their arms): how the
            // engine's current pair can diverge from the planned one has no evidenced
            // reading in the repo docs, so no divergence is modeled.
            // header_operations.py:669 (party_get_position, <position_no>, <party_id>):
            // copies the recorded party position into the register; an unseen party
            // hands over the zero position, like `agent_get_position`.
            "party_get_position" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let pty = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.party_position(pty);
                Ok(None)
            }
            // header_operations.py:670 (party_set_position, <party_id>, <position_no>):
            // a snapshot of the register, like `set_game_menu_tableau_mesh`.
            "party_set_position" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                self.set_party_position(pty, pos);
                Ok(None)
            }
            // header_operations.py:685 (party_set_ai_behavior, <party_id>, <ai_bhvr>)
            "party_set_ai_behavior" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let mut ai = self.party_ai_state(pty);
                ai.behavior = v;
                self.set_party_ai(pty, ai);
                Ok(None)
            }
            // header_operations.py:1280 (get_party_ai_behavior, <destination>, <party_id>)
            "get_party_ai_behavior" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_ai_state(pty).behavior;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:686 (party_set_ai_object, <party_id>, <party_id>):
            // the second party is the AI target party.
            "party_set_ai_object" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let target = self.read_val(locals, &op.args[1]);
                let mut ai = self.party_ai_state(pty);
                ai.object = target;
                self.set_party_ai(pty, ai);
                Ok(None)
            }
            // header_operations.py:1281 (get_party_ai_object, <destination>, <party_id>)
            "get_party_ai_object" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_ai_state(pty).object;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1283-1284 (get_party_ai_current_behavior / _object,
            // <destination>, <party_id>): the behavior/object the AI is *currently*
            // executing, as opposed to the planned pair above. Native's own use
            // (module_simple_triggers.py:2192,2200 — detecting a hero fleeing with
            // ai_bhvr_avoid_party) reads it exactly like the planned pair. How the
            // engine's current pair can diverge from the planned one (arrivals,
            // interruptions) has no kit evidence, so the sim records dispatch state
            // only: current reads back the recorded behavior/object, and movement
            // over time is never integrated.
            "get_party_ai_current_behavior" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_ai_state(pty).behavior;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "get_party_ai_current_object" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_ai_state(pty).object;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:687 (party_set_ai_target_position, <party_id>, <position_no>):
            // a snapshot of the register at call time, like `party_set_position`.
            "party_set_ai_target_position" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                let mut ai = self.party_ai_state(pty);
                ai.target_position = pos;
                self.set_party_ai(pty, ai);
                Ok(None)
            }
            // header_operations.py:1282 (party_get_ai_target_position, <position_no>, <party_id>)
            "party_get_ai_target_position" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let pty = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.party_ai_state(pty).target_position;
                Ok(None)
            }
            // header_operations.py:688 (party_set_ai_patrol_radius, <party_id>, <radius_in_km>):
            // recorded literally; the kit has no getter op for the patrol radius.
            "party_set_ai_patrol_radius" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let mut ai = self.party_ai_state(pty);
                ai.patrol_radius_km = v;
                self.set_party_ai(pty, ai);
                Ok(None)
            }
            // header_operations.py:684 (party_set_ai_initiative, <party_id>, <value>),
            // #value is between 0-100 — recorded as written, not clamped here.
            "party_set_ai_initiative" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let mut ai = self.party_ai_state(pty);
                ai.initiative = v;
                self.set_party_ai(pty, ai);
                Ok(None)
            }
            // header_operations.py:683 (party_get_ai_initiative, <destination>, <party_id>),
            // #result is between 0-100
            "party_get_ai_initiative" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_ai_state(pty).initiative;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }

            // === Party rosters (header_operations.py:641-702) ===
            // Stacks are recorded per troop type; movement/recruitment over
            // time is the engine's, never simulated. Add/remove report the
            // recorded delta in reg0, as the kit docs state.
            "party_add_members" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let added = self.roster_add(false, pty, troop, n);
                self.regs[0] = added;
                Ok(None)
            }
            "party_add_prisoners" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let added = self.roster_add(true, pty, troop, n);
                self.regs[0] = added;
                Ok(None)
            }
            // header_operations.py:1612 (party_add_leader, <party_id>, <troop_id>[,<number>]):
            // the number is optional (default 1); the recorded leader is
            // observable state only (the kit has no getter op for it).
            "party_add_leader" => {
                require_arity_range(op, 2, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = if op.args.len() == 3 { self.read_val(locals, &op.args[2]) } else { 1 };
                if self.roster_add(false, pty, troop, n) > 0 {
                    self.party_leaders.insert(pty, troop);
                }
                Ok(None)
            }
            // header_operations.py:1613-1614 (party_force_add_members/prisoners):
            // the engine bypasses join capacity; the roster records the same
            // stacks (capacity rules are not modeled here).
            "party_force_add_members" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let added = self.roster_add(false, pty, troop, n);
                self.regs[0] = added;
                Ok(None)
            }
            "party_force_add_prisoners" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let added = self.roster_add(true, pty, troop, n);
                self.regs[0] = added;
                Ok(None)
            }
            "party_remove_members" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let removed = self.roster_remove(false, pty, troop, n);
                self.regs[0] = removed;
                Ok(None)
            }
            "party_remove_prisoners" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                let removed = self.roster_remove(true, pty, troop, n);
                self.regs[0] = removed;
                Ok(None)
            }
            "party_wound_members" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let n = self.read_val(locals, &op.args[2]);
                if n > 0 {
                    if let Some(list) = self.party_member_stacks.get_mut(&pty) {
                        if let Some(s) = list.iter_mut().find(|s| s.troop == troop) {
                            // Saturating: a plain `+` panicked in debug builds and
                            // wrapped in release near i64::MAX (the `.min(count)`
                            // still caps the result at the stack size).
                            s.wounded = s.wounded.saturating_add(n).min(s.count);
                        }
                    }
                }
                Ok(None)
            }
            "party_clear" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                self.party_member_stacks.remove(&pty);
                self.party_prisoner_stacks.remove(&pty);
                self.party_leaders.remove(&pty);
                Ok(None)
            }
            "party_count_members_of_type" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let troop = self.read_val(locals, &op.args[2]);
                let v = self.roster_count_of(false, pty, troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_count_prisoners_of_type" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let troop = self.read_val(locals, &op.args[2]);
                let v = self.roster_count_of(true, pty, troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // Companions are heroes: a "companion of type" count reads the
            // member stack only when the troop is a recorded hero.
            "party_count_companions_of_type" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let troop = self.read_val(locals, &op.args[2]);
                let v = if self.hero_troops.contains(&troop) {
                    self.roster_count_of(false, pty, troop)
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_companions" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let heroes = &self.hero_troops;
                let v = self
                    .party_member_stacks
                    .get(&pty)
                    .map_or(0, |list| list.iter().filter(|s| heroes.contains(&s.troop)).map(|s| s.count).sum());
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_companion_stacks" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let heroes = &self.hero_troops;
                let v = self
                    .party_member_stacks
                    .get(&pty)
                    .map_or(0, |list| list.iter().filter(|s| heroes.contains(&s.troop)).count() as i64);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_prisoners" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.roster_total(true, pty);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_prisoner_stacks" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_prisoner_stacks.get(&pty).map_or(0, |list| list.len() as i64);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_stack_get_troop_id" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.roster_stack(false, pty, idx).map_or(0, |s| s.troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_stack_get_size" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.roster_stack(false, pty, idx).map_or(0, |s| s.count);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_stack_get_num_wounded" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.roster_stack(false, pty, idx).map_or(0, |s| s.wounded);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_prisoner_stack_get_troop_id" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.roster_stack(true, pty, idx).map_or(0, |s| s.troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_prisoner_stack_get_size" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let v = self.roster_stack(true, pty, idx).map_or(0, |s| s.count);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }

            // === Menus & screens ===
            // header_operations.py:1100 (jump_to_menu,<menu_id>)
            "jump_to_menu" => {
                require_arity(op, 1)?;
                self.current_menu = Some(self.read_val(locals, &op.args[0]));
                self.screen_returned = false;
                Ok(None)
            }
            // header_operations.py:1080 (change_screen_return),
            "change_screen_return" => {
                require_arity(op, 0)?;
                self.current_menu = None;
                self.screen_returned = true;
                Ok(None)
            }
            // header_operations.py:1076 (set_game_menu_tableau_mesh, <tableau_material_id>, <value>, <position_register_no>), #value is passed to tableau_material
            "set_game_menu_tableau_mesh" => {
                require_arity(op, 3)?;
                let material = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let preg = self.read_pos_reg(locals, &op.args[2], name)?;
                self.menu_tableau_material = material;
                self.menu_tableau_value = value;
                self.menu_tableau_position = self.positions[preg];
                self.menu_tableau_position_register = preg as i64;
                Ok(None)
            }

            // header_operations.py:1088 (change_screen_mission): recorded like
            // `change_screen_return` records its marker; the menu state is left alone.
            "change_screen_mission" => {
                require_arity(op, 0)?;
                self.mission_screen = true;
                Ok(None)
            }
            // header_operations.py:984 (set_jump_mission, <mission_template_id>)
            "set_jump_mission" => {
                require_arity(op, 1)?;
                self.jump_mission_template = Some(self.read_val(locals, &op.args[0]));
                Ok(None)
            }
            // header_operations.py:983 (jump_to_scene, <scene_id>, <entry_no>)
            "jump_to_scene" => {
                require_arity(op, 2)?;
                self.current_scene = Some(self.read_val(locals, &op.args[0]));
                self.scene_entry = self.read_val(locals, &op.args[1]);
                Ok(None)
            }
            // header_operations.py:536 (modify_visitors_at_site, <scene_id>)
            "modify_visitors_at_site" => {
                require_arity(op, 1)?;
                self.modified_visitor_scene = Some(self.read_val(locals, &op.args[0]));
                Ok(None)
            }
            // header_operations.py:538 (set_visitor, <entry_no>, <troop_id>, [<dna>]):
            // the dna text is recorded as the string it resolves to ("" when omitted).
            "set_visitor" => {
                if !(2..=3).contains(&op.args.len()) {
                    return Err(SimError::BadArity { op: name.to_owned(), expected: "2..=3", got: op.args.len() });
                }
                let entry = self.read_val(locals, &op.args[0]);
                let trp = self.read_val(locals, &op.args[1]);
                let dna = op.args.get(2).map(|a| self.resolve_string_arg(a)).unwrap_or_default();
                self.visitors.insert(entry, (trp, dna));
                Ok(None)
            }
            // header_operations.py:363 (start_presentation, <presentation_id>)
            "start_presentation" => {
                require_arity(op, 1)?;
                self.current_presentation = Some(self.read_val(locals, &op.args[0]));
                Ok(None)
            }
            // header_operations.py:365 (presentation_set_duration, <duration-in-1/100-seconds>):
            // the kit requires an active presentation; the sim records the duration
            // either way, like the tableau call records before any menu opens.
            "presentation_set_duration" => {
                require_arity(op, 1)?;
                self.presentation_duration = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:1049 (mission_cam_set_mode, <mission_cam_mode>,
            // <duration-in-1/1000-seconds>, <value>)
            "mission_cam_set_mode" => {
                require_arity(op, 3)?;
                self.mission_cam_mode = self.read_val(locals, &op.args[0]);
                self.mission_cam_mode_duration = self.read_val(locals, &op.args[1]);
                self.mission_cam_mode_value = self.read_val(locals, &op.args[2]);
                Ok(None)
            }
            // header_operations.py:1061 (mission_cam_animate_to_position,
            // <position_register_no>, <duration-in-1/1000-seconds>, <value>):
            // a snapshot of the register, like `set_game_menu_tableau_mesh`.
            "mission_cam_animate_to_position" => {
                require_arity(op, 3)?;
                let preg = self.read_pos_reg(locals, &op.args[0], name)?;
                self.mission_cam_target_position = self.positions[preg];
                self.mission_cam_target_register = preg as i64;
                self.mission_cam_animate_duration = self.read_val(locals, &op.args[1]);
                self.mission_cam_animate_value = self.read_val(locals, &op.args[2]);
                Ok(None)
            }

            // === Presentation overlays (header_operations.py:367-415, 910-961) ===
            // Recorded dispatch state (see `Overlay`): creations mint sequential
            // ids and write them to the destination; setters snapshot string
            // registers and position registers at call time. Creation ops take
            // an optional trailing flags word in Native presentations
            // (`create_text_overlay, dest, s1, tf_*`, module_presentations.py:62),
            // so arity is the header count or header+1, the extra word recorded
            // as `flags`. The `cur_tableau_*` cursor family is NOT here yet (its
            // own class); `set_game_menu_tableau_mesh` above already records.
            "create_text_overlay" | "create_button_overlay" | "create_game_button_overlay"
            | "create_in_game_button_overlay" => {
                require_arity_range(op, 2, 3)?;
                let kind = match name {
                    "create_text_overlay" => "text",
                    "create_button_overlay" => "button",
                    "create_game_button_overlay" => "game_button",
                    _ => "in_game_button",
                };
                let text = self.overlay_text(locals, &op.args[1]);
                let flags = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), text, flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "create_mesh_overlay" | "create_mesh_overlay_with_item_id" => {
                require_arity_range(op, 2, 3)?;
                let kind = if name == "create_mesh_overlay" { "mesh" } else { "mesh_with_item_id" };
                let mesh = self.read_val(locals, &op.args[1]);
                let flags = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), mesh, flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "create_image_button_overlay" => {
                require_arity_range(op, 3, 4)?;
                let mesh = self.read_val(locals, &op.args[1]);
                let mesh2 = self.read_val(locals, &op.args[2]);
                let flags = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: "image_button".into(), mesh, mesh2, flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "create_image_button_overlay_with_tableau_material"
            | "create_mesh_overlay_with_tableau_material" => {
                require_arity_range(op, 4, 5)?;
                let kind = if name.starts_with("create_image") { "image_button_with_tableau_material" } else { "mesh_with_tableau_material" };
                let mesh = self.read_val(locals, &op.args[1]);
                let mesh2 = self.read_val(locals, &op.args[2]);
                let value = self.read_val(locals, &op.args[3]);
                let flags = op.args.get(4).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), mesh, mesh2, value, flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "create_slider_overlay" | "create_progress_overlay" | "create_number_box_overlay" => {
                require_arity_range(op, 3, 4)?;
                let kind = match name {
                    "create_slider_overlay" => "slider",
                    "create_progress_overlay" => "progress",
                    _ => "number_box",
                };
                let value = self.read_val(locals, &op.args[1]);
                let value2 = self.read_val(locals, &op.args[2]);
                let flags = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), value, value2, flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "create_combo_button_overlay" | "create_text_box_overlay" | "create_check_box_overlay"
            | "create_simple_text_box_overlay" | "create_listbox_overlay" | "create_combo_label_overlay" => {
                require_arity_range(op, 1, 2)?;
                let kind = match name {
                    "create_combo_button_overlay" => "combo_button",
                    "create_text_box_overlay" => "text_box",
                    "create_check_box_overlay" => "check_box",
                    "create_simple_text_box_overlay" => "simple_text_box",
                    "create_listbox_overlay" => "listbox",
                    _ => "combo_label",
                };
                let flags = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), flags, display: true, container: self.container_overlay, ..Default::default() })
            }
            "overlay_set_text" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_entry(id).text = text;
                Ok(None)
            }
            "overlay_set_color" | "overlay_set_alpha" | "overlay_set_hilight_color"
            | "overlay_set_hilight_alpha" | "overlay_set_val" | "overlay_set_additional_render_height" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let entry = self.overlay_entry(id);
                match name {
                    "overlay_set_color" => entry.color = v,
                    "overlay_set_alpha" => entry.alpha = v,
                    "overlay_set_hilight_color" => entry.hilight_color = v,
                    "overlay_set_hilight_alpha" => entry.hilight_alpha = v,
                    "overlay_set_val" => entry.value = v,
                    _ => entry.additional_render_height = v,
                }
                Ok(None)
            }
            "overlay_set_boundaries" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi = self.read_val(locals, &op.args[2]);
                self.overlay_entry(id).boundaries = (lo, hi);
                Ok(None)
            }
            "overlay_set_size" | "overlay_set_position" | "overlay_set_area_size"
            | "overlay_set_mesh_rotation" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let preg = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[preg];
                let entry = self.overlay_entry(id);
                match name {
                    "overlay_set_size" => entry.size = pos,
                    "overlay_set_position" => entry.position = pos,
                    "overlay_set_area_size" => entry.area_size = pos,
                    _ => entry.mesh_rotation = pos,
                }
                Ok(None)
            }
            "overlay_add_item" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_entry(id).items.push(text);
                Ok(None)
            }
            "overlay_set_display" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let shown = self.read_val(locals, &op.args[1]) != 0;
                self.overlay_entry(id).display = shown;
                Ok(None)
            }
            "overlay_set_tooltip" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_entry(id).tooltip = text;
                Ok(None)
            }
            "overlay_set_material" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_entry(id).material = text;
                Ok(None)
            }
            "overlay_set_container_overlay" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let container = self.read_val(locals, &op.args[1]);
                self.overlay_entry(id).container = container;
                Ok(None)
            }
            "overlay_obtain_focus" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.overlay_entry(id).focus = true;
                Ok(None)
            }
            "overlay_get_position" => {
                require_arity(op, 2)?;
                let preg = self.read_pos_reg(locals, &op.args[0], name)?;
                let id = self.read_val(locals, &op.args[1]);
                self.positions[preg] = self.overlays.get(&id).map(|o| o.position).unwrap_or_default();
                Ok(None)
            }
            "overlay_animate_to_color" | "overlay_animate_to_alpha"
            | "overlay_animate_to_highlight_color" | "overlay_animate_to_highlight_alpha" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                let target = self.read_val(locals, &op.args[2]);
                let what = match name {
                    "overlay_animate_to_color" => "color",
                    "overlay_animate_to_alpha" => "alpha",
                    "overlay_animate_to_highlight_color" => "highlight_color",
                    _ => "highlight_alpha",
                };
                self.overlay_entry(id).animate = Some((what.to_owned(), duration, target, 0));
                Ok(None)
            }
            "overlay_animate_to_size" | "overlay_animate_to_position" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                let preg = self.read_pos_reg(locals, &op.args[2], name)?;
                let pos = self.positions[preg];
                let what = if name == "overlay_animate_to_size" { "size" } else { "position" };
                self.overlay_entry(id).animate = Some((what.to_owned(), duration, pos.x_um, pos.y_um));
                Ok(None)
            }
            "set_container_overlay" => {
                require_arity(op, 1)?;
                self.container_overlay = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            "show_object_details_overlay" => {
                require_arity(op, 1)?;
                self.object_details_visible = self.read_val(locals, &op.args[0]) != 0;
                Ok(None)
            }

            // === Tableau cursor (header_operations.py:1021-1046, 485-489) ===
            // Recorded dispatch only (see `TableauCall`): the tableau is
            // engine-rendered inside ti_on_init_* triggers, so the sim
            // records every call with resolved numeric args and position
            // snapshots, plus the setter state below. Nothing is drawn.
            "cur_tableau_add_mesh" | "cur_tableau_add_mesh_with_vertex_color" => {
                require_arity_range(op, 4, 5)?;
                let mesh = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let v1 = self.read_val(locals, &op.args[2]);
                let v2 = self.read_val(locals, &op.args[3]);
                let mut args = vec![mesh, v1, v2];
                if let Some(extra) = op.args.get(4) {
                    args.push(self.read_val(locals, extra));
                }
                self.record_tableau_call(name, args, Some(pos), None);
                Ok(None)
            }
            "cur_tableau_add_mesh_with_scale_and_vertex_color" => {
                require_arity(op, 5)?;
                let mesh = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let scale_pos = self.tableau_pos(locals, &op.args[2], name)?;
                let v = self.read_val(locals, &op.args[3]);
                let color = self.read_val(locals, &op.args[4]);
                self.record_tableau_call(name, vec![mesh, v, color], Some(pos), Some(scale_pos));
                Ok(None)
            }
            "cur_tableau_add_tableau_mesh" => {
                require_arity(op, 3)?;
                let mat = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let pos = self.tableau_pos(locals, &op.args[2], name)?;
                self.record_tableau_call(name, vec![mat, value], Some(pos), None);
                Ok(None)
            }
            "cur_tableau_add_point_light" | "cur_tableau_add_sun_light" => {
                require_arity(op, 5)?;
                let icon = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let r = self.read_val(locals, &op.args[2]);
                let g = self.read_val(locals, &op.args[3]);
                let b = self.read_val(locals, &op.args[4]);
                self.record_tableau_call(name, vec![icon, r, g, b], Some(pos), None);
                Ok(None)
            }
            "cur_tableau_add_map_icon" => {
                require_arity(op, 3)?;
                let icon = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let value = self.read_val(locals, &op.args[2]);
                self.record_tableau_call(name, vec![icon, value], Some(pos), None);
                Ok(None)
            }
            "cur_tableau_add_troop" => {
                require_arity(op, 4)?;
                let troop = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let anim = self.read_val(locals, &op.args[2]);
                let instance = self.read_val(locals, &op.args[3]);
                self.record_tableau_call(name, vec![troop, anim, instance], Some(pos), None);
                Ok(None)
            }
            "cur_tableau_add_horse" => {
                require_arity(op, 3)?;
                let item = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let anim = self.read_val(locals, &op.args[2]);
                self.record_tableau_call(name, vec![item, anim], Some(pos), None);
                Ok(None)
            }
            "cur_item_set_tableau_material" | "cur_scene_prop_set_tableau_material"
            | "cur_map_icon_set_tableau_material" => {
                require_arity(op, 2)?;
                let mat = self.read_val(locals, &op.args[0]);
                let instance = self.read_val(locals, &op.args[1]);
                let owner_kind = match name {
                    "cur_item_set_tableau_material" => "item",
                    "cur_scene_prop_set_tableau_material" => "scene_prop",
                    _ => "map_icon",
                };
                self.tableau_materials_set.push((owner_kind.to_owned(), mat, instance));
                self.record_tableau_call(name, vec![mat, instance], None, None);
                Ok(None)
            }
            "cur_agent_set_banner_tableau_material" => {
                require_arity(op, 1)?;
                let mat = self.read_val(locals, &op.args[0]);
                self.tableau_materials_set.push(("agent_banner".to_owned(), mat, 0));
                self.record_tableau_call(name, vec![mat], None, None);
                Ok(None)
            }
            "cur_tableau_render_as_alpha_mask" => {
                require_arity(op, 0)?;
                self.tableau_alpha_mask = true;
                self.record_tableau_call(name, vec![], None, None);
                Ok(None)
            }
            "cur_tableau_set_background_color" | "cur_tableau_set_override_flags" => {
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                if name == "cur_tableau_set_background_color" {
                    self.tableau_background_color = v;
                } else {
                    self.tableau_override_flags = v;
                }
                self.record_tableau_call(name, vec![v], None, None);
                Ok(None)
            }
            "cur_tableau_set_ambient_light" => {
                require_arity(op, 3)?;
                let r = self.read_val(locals, &op.args[0]);
                let g = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                self.tableau_ambient_light = (r, g, b);
                self.record_tableau_call(name, vec![r, g, b], None, None);
                Ok(None)
            }
            "cur_tableau_set_camera_position" => {
                require_arity(op, 1)?;
                let pos = self.tableau_pos(locals, &op.args[0], name)?;
                self.tableau_camera_position = pos;
                self.record_tableau_call(name, vec![], Some(pos), None);
                Ok(None)
            }
            "cur_tableau_set_camera_parameters" => {
                require_arity(op, 5)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                let c = self.read_val(locals, &op.args[2]);
                let d = self.read_val(locals, &op.args[3]);
                let e = self.read_val(locals, &op.args[4]);
                self.tableau_camera_parameters = (a, b, c, d, e);
                self.record_tableau_call(name, vec![a, b, c, d, e], None, None);
                Ok(None)
            }
            "cur_tableau_add_override_item" => {
                require_arity(op, 1)?;
                let item = self.read_val(locals, &op.args[0]);
                self.tableau_override_items.push(item);
                self.record_tableau_call(name, vec![item], None, None);
                Ok(None)
            }
            "cur_tableau_clear_override_items" => {
                require_arity(op, 0)?;
                self.tableau_override_items.clear();
                self.record_tableau_call(name, vec![], None, None);
                Ok(None)
            }
            "add_troop_note_tableau_mesh" | "add_faction_note_tableau_mesh"
            | "add_party_note_tableau_mesh" | "add_quest_note_tableau_mesh"
            | "add_info_page_note_tableau_mesh" => {
                require_arity(op, 2)?;
                let owner = self.read_val(locals, &op.args[0]);
                let mat = self.read_val(locals, &op.args[1]);
                let kind = match name {
                    "add_troop_note_tableau_mesh" => "troop",
                    "add_faction_note_tableau_mesh" => "faction",
                    "add_party_note_tableau_mesh" => "party",
                    "add_quest_note_tableau_mesh" => "quest",
                    _ => "info_page",
                };
                self.note_tableau_meshes.insert((kind.to_owned(), owner), mat);
                Ok(None)
            }

            // === Scene-prop instances (header_operations.py:900-914, 931-973) ===
            // Recorded state (see `PropInstance`): `scene_prop_get_instance`
            // mints-or-returns the handle for (kind, instance_no); setters
            // snapshot position registers; animation/dynamics/sound/particle
            // calls are recorded, never integrated (the mission-owned physics
            // has no headless model). `prop_instance_intersects_with_prop_instance`
            // (:959) is deliberately not modeled: it needs the props' physics
            // bodies, which the sim's Pos-only state does not carry.
            "scene_prop_get_instance" => {
                require_arity(op, 3)?;
                let kind = self.read_val(locals, &op.args[1]);
                let instance_no = self.read_val(locals, &op.args[2]);
                let handle = self.prop_handle(kind, instance_no);
                self.write_val(locals, &op.args[0], handle, name)?;
                Ok(None)
            }
            "scene_prop_get_num_instances" => {
                require_arity(op, 2)?;
                let kind = self.read_val(locals, &op.args[1]);
                let count = self.prop_instances.values().filter(|p| p.kind == kind).count() as i64;
                self.write_val(locals, &op.args[0], count, name)?;
                Ok(None)
            }
            "scene_prop_get_visibility" | "scene_prop_get_hit_points"
            | "scene_prop_get_max_hit_points" | "scene_prop_get_team" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[1]);
                let inst = self.prop_instances.get(&id);
                let v = match name {
                    "scene_prop_get_visibility" => i64::from(inst.is_none_or(|p| p.visible)),
                    "scene_prop_get_hit_points" => inst.map(|p| p.cur_hit_points).unwrap_or(0),
                    "scene_prop_get_max_hit_points" => inst.map(|p| p.hit_points).unwrap_or(0),
                    _ => inst.map(|p| p.team).unwrap_or(0),
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "scene_prop_set_visibility" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]) != 0;
                self.prop_entry(id).visible = v;
                Ok(None)
            }
            "scene_prop_set_hit_points" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let inst = self.prop_entry(id);
                inst.hit_points = v;
                inst.cur_hit_points = v;
                Ok(None)
            }
            "scene_prop_set_cur_hit_points" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.prop_entry(id).cur_hit_points = v;
                Ok(None)
            }
            "scene_prop_set_team" | "scene_prop_set_prune_time" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let inst = self.prop_entry(id);
                if name == "scene_prop_set_team" {
                    inst.team = v;
                } else {
                    inst.prune_time = v;
                }
                Ok(None)
            }
            "scene_prop_fade_out" | "scene_prop_fade_in" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let time = self.read_val(locals, &op.args[1]);
                self.prop_entry(id).fade = Some((name == "scene_prop_fade_out", time));
                Ok(None)
            }
            "prop_instance_is_valid" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(self.prop_instances.contains_key(&id)))
            }
            "prop_instance_get_variation_id" | "prop_instance_get_variation_id_2"
            | "prop_instance_get_scene_prop_kind" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[1]);
                let inst = self.prop_instances.get(&id);
                let v = match name {
                    "prop_instance_get_variation_id" => inst.map(|p| p.variation_id).unwrap_or(0),
                    "prop_instance_get_variation_id_2" => inst.map(|p| p.variation_id_2).unwrap_or(0),
                    _ => inst.map(|p| p.kind).unwrap_or(0),
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "prop_instance_get_position" | "prop_instance_get_starting_position"
            | "prop_instance_get_scale" | "prop_instance_get_animation_target_position" => {
                require_arity(op, 2)?;
                let preg = self.read_pos_reg(locals, &op.args[0], name)?;
                let id = self.read_val(locals, &op.args[1]);
                let inst = self.prop_instances.get(&id);
                self.positions[preg] = match name {
                    "prop_instance_get_position" => inst.map(|p| p.position).unwrap_or_default(),
                    "prop_instance_get_starting_position" => {
                        inst.map(|p| p.starting_position).unwrap_or_default()
                    }
                    "prop_instance_get_scale" => {
                        let s = inst.map(|p| p.scale).unwrap_or((0, 0, 0));
                        Pos { x_um: s.0, y_um: s.1, z_um: s.2, rot_z_deg: 0 }
                    }
                    _ => inst.map(|p| p.animation_target).unwrap_or_default(),
                };
                Ok(None)
            }
            "prop_instance_set_scale" => {
                require_arity(op, 4)?;
                let id = self.read_val(locals, &op.args[0]);
                let x = self.read_val(locals, &op.args[1]);
                let y = self.read_val(locals, &op.args[2]);
                let z = self.read_val(locals, &op.args[3]);
                self.prop_entry(id).scale = (x, y, z);
                Ok(None)
            }
            "prop_instance_set_position" => {
                require_arity_range(op, 2, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                self.prop_entry(id).position = pos;
                Ok(None)
            }
            "prop_instance_animate_to_position" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let duration = self.read_val(locals, &op.args[2]);
                let inst = self.prop_entry(id);
                inst.animating = true;
                inst.animation_target = pos;
                inst.animation_duration = duration;
                Ok(None)
            }
            "prop_instance_rotate_to_position" => {
                require_arity(op, 4)?;
                let id = self.read_val(locals, &op.args[0]);
                let pos = self.tableau_pos(locals, &op.args[1], name)?;
                let duration = self.read_val(locals, &op.args[2]);
                let angle = self.read_val(locals, &op.args[3]);
                let inst = self.prop_entry(id);
                inst.animating = true;
                inst.animation_target = pos;
                inst.animation_duration = duration;
                inst.rotate_angle = angle;
                Ok(None)
            }
            "prop_instance_stop_animating" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.prop_entry(id).animating = false;
                Ok(None)
            }
            "prop_instance_is_animating" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[1]);
                let v = i64::from(self.prop_instances.get(&id).is_some_and(|p| p.animating));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "prop_instance_enable_physics" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]) != 0;
                self.prop_entry(id).physics_enabled = v;
                Ok(None)
            }
            "prop_instance_initialize_rotation_angles" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.prop_entry(id).rotation_initialized = true;
                Ok(None)
            }
            "prop_instance_refill_hit_points" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                let inst = self.prop_entry(id);
                inst.cur_hit_points = inst.hit_points;
                Ok(None)
            }
            "prop_instance_dynamics_set_properties" | "prop_instance_dynamics_set_velocity"
            | "prop_instance_dynamics_set_omega" | "prop_instance_dynamics_apply_impulse" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let inst = self.prop_entry(id);
                match name {
                    "prop_instance_dynamics_set_properties" => inst.dyn_mass_friction = v,
                    "prop_instance_dynamics_set_velocity" => inst.dyn_velocity = v,
                    "prop_instance_dynamics_set_omega" => inst.dyn_omega = v,
                    _ => inst.dyn_impulse = v,
                }
                Ok(None)
            }
            "prop_instance_receive_damage" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let damage = self.read_val(locals, &op.args[2]);
                let inst = self.prop_entry(id);
                inst.cur_hit_points = inst.cur_hit_points.saturating_sub(damage).max(0);
                Ok(None)
            }
            "prop_instance_play_sound" => {
                require_arity_range(op, 2, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let sound = self.read_val(locals, &op.args[1]);
                self.prop_entry(id).sound = sound;
                Ok(None)
            }
            "prop_instance_stop_sound" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.prop_entry(id).sound = 0;
                Ok(None)
            }
            "prop_instance_clear_attached_missiles" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.prop_entry(id).attached_missiles = 0;
                Ok(None)
            }
            "prop_instance_add_particle_system" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let par_sys = self.read_val(locals, &op.args[1]);
                self.prop_entry(id).particle_systems.push(par_sys);
                Ok(None)
            }
            "prop_instance_stop_all_particle_systems" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.prop_entry(id).particle_systems.clear();
                Ok(None)
            }
            "replace_prop_instance" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let new_kind = self.read_val(locals, &op.args[1]);
                if let Some(inst) = self.prop_instances.get_mut(&id) {
                    let old_key = (inst.kind, inst.instance_no);
                    inst.kind = new_kind;
                    self.prop_instance_handles.remove(&old_key);
                    let key = (new_kind, inst.instance_no);
                    self.prop_instance_handles.insert(key, id);
                }
                Ok(None)
            }
            "replace_scene_props" => {
                require_arity(op, 2)?;
                let old_kind = self.read_val(locals, &op.args[0]);
                let new_kind = self.read_val(locals, &op.args[1]);
                let handles: Vec<i64> = self
                    .prop_instances
                    .iter()
                    .filter(|(_, p)| p.kind == old_kind)
                    .map(|(h, _)| *h)
                    .collect();
                for id in handles {
                    if let Some(inst) = self.prop_instances.get_mut(&id) {
                        let old_key = (inst.kind, inst.instance_no);
                        inst.kind = new_kind;
                        self.prop_instance_handles.remove(&old_key);
                        let key = (new_kind, inst.instance_no);
                        self.prop_instance_handles.insert(key, id);
                    }
                }
                Ok(None)
            }

            // === Time & messages ===
            // header_operations.py:482 (display_message, <string_id>, [color])
            "display_message" => {
                require_arity_range(op, 1, 2)?;
                let msg = match &op.args[0] {
                    Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                        self.strings[parse_reg_name(s, "s").unwrap()].clone()
                    }
                    other => {
                        let raw = self.resolve_string_arg(other);
                        format_string(&raw, &self.regs, &self.strings)
                    }
                };
                let color = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0xFFFFFF);
                self.messages.push((msg, color));
                Ok(None)
            }
            // header_operations.py:481 (display_log_message, <string_id>, [hex_colour_code]):
            // the log-window sibling of `display_message` (:482); same string resolution,
            // its own channel (`log_messages`) so a log line is never reported as an
            // on-screen message.
            "display_log_message" => {
                require_arity_range(op, 1, 2)?;
                let msg = match &op.args[0] {
                    Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                        self.strings[parse_reg_name(s, "s").unwrap()].clone()
                    }
                    other => {
                        let raw = self.resolve_string_arg(other);
                        format_string(&raw, &self.regs, &self.strings)
                    }
                };
                let color = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0xFFFFFF);
                self.log_messages.push((msg, color));
                Ok(None)
            }
            // header_operations.py:1273
            "store_current_hours" => {
                require_arity(op, 1)?;
                let h = self.current_hours;
                self.write_val(locals, &op.args[0], h, name)?;
                Ok(None)
            }
            // header_operations.py:1274
            "store_time_of_day" => {
                require_arity(op, 1)?;
                let h = self.time_of_day;
                self.write_val(locals, &op.args[0], h, name)?;
                Ok(None)
            }
            // header_operations.py:1275 (store_current_day, <destination>):
            // whole days on the campaign clock — the same counter
            // `store_current_hours` reads, divided by 24 (Native uses it as
            // an elapsed-days counter, e.g. quest deadlines at
            // module_scripts.py:18656).
            "store_current_day" => {
                require_arity(op, 1)?;
                let day = self.current_hours.div_euclid(24);
                self.write_val(locals, &op.args[0], day, name)?;
                Ok(None)
            }
            // header_operations.py:1329-1331 (store_mission_timer_<t>_msec, <dest>):
            // the mission timers a/b/c in milliseconds since the mission began or the
            // timer was last reset. The lowered mission dispatcher reads timer c
            // (`lower/time.rs`) to measure each frame, so without it no lowered flow
            // program can run here at all.
            "store_mission_timer_a_msec" | "store_mission_timer_b_msec" | "store_mission_timer_c_msec" => {
                require_arity(op, 1)?;
                let ms = match name {
                    "store_mission_timer_a_msec" => self.mission_timer_a_msec,
                    "store_mission_timer_b_msec" => self.mission_timer_b_msec,
                    _ => self.mission_timer_c_msec,
                };
                self.write_val(locals, &op.args[0], ms, name)?;
                Ok(None)
            }
            // header_operations.py:1333-1335 (store_mission_timer_<t>, <dest>): the same
            // timers in whole seconds (truncated, as the engine's seconds count).
            "store_mission_timer_a" | "store_mission_timer_b" | "store_mission_timer_c" => {
                require_arity(op, 1)?;
                let ms = match name {
                    "store_mission_timer_a" => self.mission_timer_a_msec,
                    "store_mission_timer_b" => self.mission_timer_b_msec,
                    _ => self.mission_timer_c_msec,
                };
                self.write_val(locals, &op.args[0], ms / 1000, name)?;
                Ok(None)
            }
            // header_operations.py:1337-1339 (reset_mission_timer_<t>): that timer starts
            // again from 0; the other two keep their running values.
            "reset_mission_timer_a" | "reset_mission_timer_b" | "reset_mission_timer_c" => {
                require_arity(op, 0)?;
                match name {
                    "reset_mission_timer_a" => self.mission_timer_a_msec = 0,
                    "reset_mission_timer_b" => self.mission_timer_b_msec = 0,
                    _ => self.mission_timer_c_msec = 0,
                }
                Ok(None)
            }

            // Never silently skip unknown operations (ROADMAP B0.7).
            other => Err(SimError::UnsupportedOp(other.to_owned())),
        }
    }

    /// Position-register metadata in the `Position` slot space (see
    /// `SlotSpace::Position`): rot x/y in milli-degrees (slots 0/1), scale
    /// x/y/z in milli-meters (slots 2/3/4, absent reads as 1 m). The z
    /// rotation stays in `Pos::rot_z_deg` (whole degrees, pre-existing).
    fn pos_rot_xy(&self, p: usize) -> (i64, i64) {
        (
            self.slot(SlotSpace::Position, p as i64, 0),
            self.slot(SlotSpace::Position, p as i64, 1),
        )
    }

    fn set_pos_rot_xy(&mut self, p: usize, rot_x: i64, rot_y: i64) {
        self.set_slot(SlotSpace::Position, p as i64, 0, rot_x);
        self.set_slot(SlotSpace::Position, p as i64, 1, rot_y);
    }

    fn pos_scale_mm(&self, p: usize, axis: usize) -> i64 {
        let key = (SlotSpace::Position, p as i64, 2 + axis as i64);
        self.slots.get(&key).copied().unwrap_or(1000)
    }

    fn set_pos_scale_mm(&mut self, p: usize, axis: usize, mm: i64) {
        self.set_slot(SlotSpace::Position, p as i64, 2 + axis as i64, mm);
    }

    fn copy_pos_meta(&mut self, dst: usize, src: usize) {
        for slot_no in 0..5 {
            let key = (SlotSpace::Position, src as i64, slot_no);
            let dst_key = (SlotSpace::Position, dst as i64, slot_no);
            match self.slots.get(&key).copied() {
                Some(v) => {
                    self.slots.insert(dst_key, v);
                }
                None => {
                    self.slots.remove(&dst_key);
                }
            }
        }
    }

    /// One `position_move_x/y/z` step: `cm` centimeters (the kit's unit) along
    /// `axis` (0/1/2), world axes when `global`, the position's own rotated
    /// axes otherwise. The local direction is the axis unit vector turned by
    /// the position's stored rotations, applied X then Y then Z (the scalar
    /// model has no matrix to compose beyond that); for a position turned on
    /// only one axis every composition order agrees, which is the case the
    /// tests pin. Turns use the right-handed convention (a +90° yaw sends
    /// local +X to world +Y); the kit does not state handedness, so the sim
    /// documents this one rather than hiding it — round to whole µm.
    fn move_position(&mut self, p: usize, axis: usize, cm: i64, global: bool) {
        let dist_um = cm.wrapping_mul(10_000);
        let (dx, dy, dz) = if global {
            match axis {
                0 => (dist_um, 0, 0),
                1 => (0, dist_um, 0),
                _ => (0, 0, dist_um),
            }
        } else {
            let (rx_mdeg, ry_mdeg) = self.pos_rot_xy(p);
            rotated_axis_um(axis, rx_mdeg, ry_mdeg, self.positions[p].rot_z_deg, dist_um)
        };
        let pos = &mut self.positions[p];
        pos.x_um = pos.x_um.wrapping_add(dx);
        pos.y_um = pos.y_um.wrapping_add(dy);
        pos.z_um = pos.z_um.wrapping_add(dz);
    }

    /// Roster stacks of one list (members unless `prisoners`), merged by
    /// troop type like the engine's stacks. Returns the recorded count added.
    fn roster_add(&mut self, prisoners: bool, party: i64, troop: i64, number: i64) -> i64 {
        if number <= 0 {
            return 0;
        }
        let stacks = if prisoners {
            &mut self.party_prisoner_stacks
        } else {
            &mut self.party_member_stacks
        };
        let list = stacks.entry(party).or_default();
        match list.iter_mut().find(|s| s.troop == troop) {
            Some(s) => s.count = s.count.wrapping_add(number),
            None => list.push(PartyStack { troop, count: number, wounded: 0 }),
        }
        number
    }

    /// Removes up to `number` from the troop's stack; wounded shrink to fit.
    /// Returns the recorded count actually removed.
    fn roster_remove(&mut self, prisoners: bool, party: i64, troop: i64, number: i64) -> i64 {
        if number <= 0 {
            return 0;
        }
        let stacks = if prisoners {
            &mut self.party_prisoner_stacks
        } else {
            &mut self.party_member_stacks
        };
        let Some(list) = stacks.get_mut(&party) else { return 0 };
        let Some(idx) = list.iter().position(|s| s.troop == troop) else { return 0 };
        let removed = number.min(list[idx].count);
        list[idx].count -= removed;
        if list[idx].wounded > list[idx].count {
            list[idx].wounded = list[idx].count;
        }
        if list[idx].count == 0 {
            list.remove(idx);
        }
        removed
    }

    fn roster_count_of(&self, prisoners: bool, party: i64, troop: i64) -> i64 {
        let stacks = if prisoners {
            &self.party_prisoner_stacks
        } else {
            &self.party_member_stacks
        };
        stacks
            .get(&party)
            .and_then(|list| list.iter().find(|s| s.troop == troop))
            .map_or(0, |s| s.count)
    }

    fn roster_stack(&self, prisoners: bool, party: i64, stack_no: i64) -> Option<PartyStack> {
        let stacks = if prisoners {
            &self.party_prisoner_stacks
        } else {
            &self.party_member_stacks
        };
        usize::try_from(stack_no)
            .ok()
            .and_then(|idx| stacks.get(&party).and_then(|list| list.get(idx).copied()))
    }

    fn roster_total(&self, prisoners: bool, party: i64) -> i64 {
        let stacks = if prisoners {
            &self.party_prisoner_stacks
        } else {
            &self.party_member_stacks
        };
        stacks
            .get(&party)
            .map_or(0, |list| list.iter().map(|s| s.count).sum())
    }

    fn slot_set(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        self.set_slot(space, ent, slot, val);
        Ok(None)
    }

    fn slot_get(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &mut BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[1]);
        let slot = self.read_val(locals, &op.args[2]);
        let val = self.slot(space, ent, slot);
        self.write_val(locals, &op.args[0], val, &op.name)?;
        Ok(None)
    }

    fn slot_eq(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        Ok(Some(self.slot(space, ent, slot) == val))
    }

    fn slot_ge(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        Ok(Some(self.slot(space, ent, slot) >= val))
    }

    fn read_val(&mut self, locals: &BTreeMap<String, i64>, arg: &Arg) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            Arg::Local(name) => locals.get(name).copied().unwrap_or(0),
            Arg::Global(name) => self.globals.get(name).copied().unwrap_or(0),
            Arg::Reg(r) => self.regs.get(*r as usize).copied().unwrap_or(0),
            Arg::Name(s) => {
                if let Some(r) = parse_reg_name(s, "reg") {
                    self.regs[r]
                } else {
                    self.resolve_name(s)
                }
            }
            Arg::Text(s) => self.resolve_name(s),
        }
    }

    fn write_val(
        &mut self,
        locals: &mut BTreeMap<String, i64>,
        arg: &Arg,
        val: i64,
        op: &str,
    ) -> Result<(), SimError> {
        match arg {
            Arg::Local(name) => {
                locals.insert(name.clone(), val);
                Ok(())
            }
            Arg::Global(name) => {
                self.globals.insert(name.clone(), val);
                Ok(())
            }
            Arg::Reg(r) => {
                if (*r as usize) < self.regs.len() {
                    self.regs[*r as usize] = val;
                    Ok(())
                } else {
                    Err(SimError::BadTarget { op: op.to_owned(), arg: format!("reg{r}") })
                }
            }
            Arg::Name(s) if parse_reg_name(s, "reg").is_some() => {
                let r = parse_reg_name(s, "reg").unwrap();
                self.regs[r] = val;
                Ok(())
            }
            other => Err(SimError::BadTarget { op: op.to_owned(), arg: format!("{other:?}") }),
        }
    }

    /// Mints the next overlay id, stores the overlay, and writes the id to
    /// the creation op's destination argument.
    fn mint_overlay(
        &mut self,
        locals: &mut BTreeMap<String, i64>,
        dest: &Arg,
        op: &str,
        overlay: Overlay,
    ) -> Result<Option<bool>, SimError> {
        let id = self.next_overlay_id;
        self.next_overlay_id = self.next_overlay_id.wrapping_add(1);
        self.overlays.insert(id, overlay);
        self.write_val(locals, dest, id, op)?;
        Ok(None)
    }

    /// The handle for `(kind, instance_no)`, minting a fresh instance
    /// record on first lookup (seeded instances already have handles).
    fn prop_handle(&mut self, kind: i64, instance_no: i64) -> i64 {
        if let Some(&handle) = self.prop_instance_handles.get(&(kind, instance_no)) {
            return handle;
        }
        let handle = self.next_prop_instance_id;
        self.next_prop_instance_id = self.next_prop_instance_id.wrapping_add(1);
        self.prop_instance_handles.insert((kind, instance_no), handle);
        self.prop_instances.insert(
            handle,
            PropInstance { kind, instance_no, ..Default::default() },
        );
        handle
    }

    /// The recorded instance for `handle`, or a default entry when the
    /// handle was never minted (setters create their record, like overlays).
    fn prop_entry(&mut self, handle: i64) -> &mut PropInstance {
        self.prop_instances.entry(handle).or_default()
    }

    /// Appends one recorded tableau dispatch (see [`TableauCall`]).
    fn record_tableau_call(&mut self, op: &str, args: Vec<i64>, position: Option<Pos>, position2: Option<Pos>) {
        self.tableau_calls.push(TableauCall { op: op.to_owned(), args, position, position2 });
    }

    /// Snapshots a position register for a tableau call (or the zero
    /// position when the register argument is not a position).
    fn tableau_pos(
        &mut self,
        locals: &BTreeMap<String, i64>,
        arg: &Arg,
        op: &str,
    ) -> Result<Pos, SimError> {
        Ok(self.positions[self.read_pos_reg(locals, arg, op)?])
    }

    /// The recorded overlay for `id`, or a default entry when the id was
    /// never minted (setters on an unseen overlay create its record with
    /// the default state, like an unseen slot reads 0).
    fn overlay_entry(&mut self, id: i64) -> &mut Overlay {
        self.overlays.entry(id).or_default()
    }

    /// The text an overlay string argument names right now: a string
    /// register's current contents (`s12`), or a literal/resolved string
    /// formatted like `troop_set_name` does.
    fn overlay_text(&self, _locals: &BTreeMap<String, i64>, arg: &Arg) -> String {
        match arg {
            Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                self.strings[parse_reg_name(s, "s").unwrap()].clone()
            }
            other => {
                let raw = self.resolve_string_arg(other);
                format_string(&raw, &self.regs, &self.strings)
            }
        }
    }

    fn read_str_reg(
        &mut self,
        locals: &BTreeMap<String, i64>,
        arg: &Arg,
        op: &str,
    ) -> Result<usize, SimError> {
        let idx = match arg {
            Arg::Name(s) => parse_reg_name(s, "s"),
            Arg::Int(n) => (*n >= 0 && (*n as usize) < self.strings.len()).then_some(*n as usize),
            Arg::Local(_) | Arg::Global(_) | Arg::Reg(_) => {
                let v = self.read_val(locals, arg);
                (v >= 0 && (v as usize) < self.strings.len()).then_some(v as usize)
            }
            Arg::Text(_) => None,
        };
        idx.ok_or_else(|| SimError::BadTarget { op: op.to_owned(), arg: format!("{arg:?}") })
    }

    fn read_pos_reg(
        &mut self,
        locals: &BTreeMap<String, i64>,
        arg: &Arg,
        op: &str,
    ) -> Result<usize, SimError> {
        let idx = match arg {
            Arg::Name(s) => parse_reg_name(s, "pos"),
            Arg::Int(n) => (*n >= 0 && (*n as usize) < self.positions.len()).then_some(*n as usize),
            Arg::Local(_) | Arg::Global(_) | Arg::Reg(_) => {
                let v = self.read_val(locals, arg);
                (v >= 0 && (v as usize) < self.positions.len()).then_some(v as usize)
            }
            Arg::Text(_) => None,
        };
        idx.ok_or_else(|| SimError::BadTarget { op: op.to_owned(), arg: format!("{arg:?}") })
    }

    fn resolve_string_arg(&self, arg: &Arg) -> String {
        match arg {
            Arg::Text(s) => s.clone(),
            Arg::Name(s) => {
                if let Some(idx) = parse_reg_name(s, "s") {
                    self.strings[idx].clone()
                } else {
                    s.clone()
                }
            }
            other => format!("{other:?}"),
        }
    }
}

/// The `axis` unit vector (0/1/2 = x/y/z) rotated by X (`rot_x` milli-degrees),
/// then Y (`rot_y` milli-degrees), then Z (`rot_z` whole degrees), scaled by
/// `dist_um` and rounded to whole µm. See [`Vm::move_position`] for the model.
fn rotated_axis_um(axis: usize, rot_x_mdeg: i64, rot_y_mdeg: i64, rot_z_deg: i64, dist_um: i64) -> (i64, i64, i64) {
    let (mut x, mut y, mut z) = match axis {
        0 => (1.0f64, 0.0, 0.0),
        1 => (0.0, 1.0, 0.0),
        _ => (0.0, 0.0, 1.0),
    };
    // Around X: (y, z) -> (y·cos − z·sin, y·sin + z·cos)
    let a = rot_x_mdeg as f64 * std::f64::consts::PI / 180_000.0;
    let (y2, z2) = (y * a.cos() - z * a.sin(), y * a.sin() + z * a.cos());
    y = y2;
    z = z2;
    // Around Y: (x, z) -> (x·cos + z·sin, −x·sin + z·cos)
    let a = rot_y_mdeg as f64 * std::f64::consts::PI / 180_000.0;
    let (x2, z2) = (x * a.cos() + z * a.sin(), -x * a.sin() + z * a.cos());
    x = x2;
    z = z2;
    // Around Z: (x, y) -> (x·cos − y·sin, x·sin + y·cos)
    let a = rot_z_deg as f64 * std::f64::consts::PI / 180.0;
    let (x2, y2) = (x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos());
    x = x2;
    y = y2;
    let d = dist_um as f64;
    ((x * d).round() as i64, (y * d).round() as i64, (z * d).round() as i64)
}

fn fp_to_um(val_fp: i64, mult: i64) -> i64 {
    ((val_fp as i128) * 1_000_000 / (mult as i128)) as i64
}

fn um_to_fp(um: i64, mult: i64) -> i64 {
    ((um as i128) * (mult as i128) / 1_000_000) as i64
}

/// Fixed-point degrees (× current multiplier) to radians for the
/// `store_sin/cos/tan` inputs. Callers guarantee `mult != 0`.
fn fp_degrees_to_radians(fp_degrees: i64, mult: i64) -> f64 {
    fp_degrees as f64 / mult as f64 * std::f64::consts::PI / 180.0
}

/// Radians to fixed-point degrees (× current multiplier) for the inverse trig
/// results. Callers guarantee `mult != 0`.
fn radians_to_fp_degrees(radians: f64, mult: i64) -> i64 {
    (radians * 180.0 / std::f64::consts::PI * mult as f64).round() as i64
}

fn require_arity(op: &Op, n: usize) -> Result<(), SimError> {
    if op.args.len() != n {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match n {
                1 => "1",
                2 => "2",
                3 => "3",
                _ => "exact",
            },
            got: op.args.len(),
        });
    }
    Ok(())
}

fn require_min_arity(op: &Op, min: usize) -> Result<(), SimError> {
    if op.args.len() < min {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match min {
                1 => ">=1",
                2 => ">=2",
                _ => ">=N",
            },
            got: op.args.len(),
        });
    }
    Ok(())
}

/// The bounded form for ops whose kit signature has optional trailing args:
/// at least `min`, at most `max` (the real maximum from `header_operations.py`),
/// so a stray extra argument is a `BadArity` instead of silently ignored.
/// Below the minimum the message matches `require_min_arity` (`>=N`), above it
/// names the range. Only the ranges the signatures use are spelled out, since
/// `BadArity.expected` is a `&'static str`.
fn require_arity_range(op: &Op, min: usize, max: usize) -> Result<(), SimError> {
    if op.args.len() < min {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match min {
                1 => ">=1",
                2 => ">=2",
                _ => ">=N",
            },
            got: op.args.len(),
        });
    }
    if op.args.len() > max {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match (min, max) {
                (1, 2) => "1..=2",
                (1, 3) => "1..=3",
                (2, 3) => "2..=3",
                _ => "range",
            },
            got: op.args.len(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Arg;

    fn g(name: &str) -> Arg {
        Arg::Global(format!("${name}"))
    }

    fn l(name: &str) -> Arg {
        Arg::Local(format!(":{name}"))
    }

    fn o(name: &str, args: Vec<Arg>) -> Op {
        Op::new(name, args)
    }

    /// The lowered mission dispatcher header, in the exact shape `lower/time.rs` writes it
    /// (golden `flow_wait_start`: `uw_mission_frame` minus its flow-step call): read timer c,
    /// measure the frame against `$uw_frame_last`, clamp, and feed `$uw_clock_ms`.
    fn mission_frame_header() -> Vec<Op> {
        vec![
            o("store_mission_timer_c_msec", vec![l("uw_timer")]),
            o("assign", vec![l("uw_frame_ms"), Arg::Int(0)]),
            Op::new("try_begin", vec![]),
            o("ge", vec![g("uw_frame_last"), Arg::Int(0)]),
            o("store_sub", vec![l("uw_frame_ms"), l("uw_timer"), g("uw_frame_last")]),
            o("val_clamp", vec![l("uw_frame_ms"), Arg::Int(0), Arg::Int(1001)]),
            Op::new("try_end", vec![]),
            o("assign", vec![g("uw_frame_last"), l("uw_timer")]),
            o("val_add", vec![g("uw_clock_ms"), l("uw_frame_ms")]),
        ]
    }

    #[test]
    fn op_classes_partition_supported_ops_with_the_one_sim_only_name() {
        let mut classified: Vec<&str> = Vec::new();
        for (label, ops) in op_classes() {
            assert!(!ops.is_empty(), "class {label} is not empty");
            classified.extend_from_slice(ops);
        }
        assert_eq!(classified.len(), 326, "the 16 classes classify 326 names");
        let mut deduped = classified.clone();
        deduped.sort_unstable();
        deduped.dedup();
        assert_eq!(deduped.len(), classified.len(), "the classes are disjoint");
        assert_eq!(sim_only_ops(), &["str_store_result_string"], "the only sim-only name");
        let mut expected = classified;
        expected.extend_from_slice(sim_only_ops());
        expected.sort_unstable();
        let mut supported = supported_ops().to_vec();
        supported.sort_unstable();
        assert_eq!(supported, expected, "classes + sim-only names == supported_ops()");
    }

    #[test]
    fn trig_store_ops_round_trip_in_fixed_point_degrees() {
        for name in ["store_sin", "store_cos", "store_tan", "store_asin", "store_acos", "store_atan", "store_atan2"] {
            assert!(supported_ops().contains(&name), "{name} must be advertised");
        }
        let mut vm = Vm::new();
        // The trig ops read the *current* multiplier: this scenario declares
        // the ×1000 precision its milli-degree inputs are written in (the
        // engine default is ×1, where 90_000 would be 90_000 degrees).
        let ops = vec![
            o("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
            o("store_sin", vec![Arg::Reg(0), Arg::Int(90_000)]),
            o("store_cos", vec![Arg::Reg(1), Arg::Int(180_000)]),
            o("store_tan", vec![Arg::Reg(2), Arg::Int(45_000)]),
            o("store_asin", vec![Arg::Reg(3), Arg::Int(500)]),
            o("store_acos", vec![Arg::Reg(4), Arg::Int(500)]),
            o("store_atan", vec![Arg::Reg(5), Arg::Int(1000)]),
            o("store_atan2", vec![Arg::Reg(6), Arg::Int(0), Arg::Int(-1000)]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!(&vm.regs[0..7], &[1000, -1000, 1000, 30_000, 60_000, 45_000, 180_000]);
        // Out-of-domain ratios clamp to the fixed-point range instead of NaN.
        assert!(vm.run_ops(&[o("store_asin", vec![Arg::Reg(0), Arg::Int(2000)])]).unwrap());
        assert_eq!(vm.regs[0], 90_000);
    }

    #[test]
    fn position_scale_and_xy_rotation_meta_round_trip() {
        for name in [
            "position_copy_origin", "position_copy_rotation", "position_get_rotation_around_x",
            "position_get_rotation_around_y", "position_rotate_x", "position_rotate_y",
            "position_rotate_x_floating", "position_rotate_y_floating", "position_get_scale_x",
            "position_get_scale_y", "position_get_scale_z", "position_set_scale_x",
            "position_set_scale_y", "position_set_scale_z",
        ] {
            assert!(supported_ops().contains(&name), "{name} must be advertised");
        }
        let mut vm = Vm::new();
        let ops = vec![
            o("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
            o("init_position", vec![Arg::Name("pos0".into())]),
            o("position_set_x", vec![Arg::Name("pos0".into()), Arg::Int(2500)]),
            o("position_rotate_x", vec![Arg::Name("pos0".into()), Arg::Int(30)]),
            o("position_rotate_y_floating", vec![Arg::Name("pos0".into()), Arg::Int(45_500)]),
            o("position_set_scale_x", vec![Arg::Name("pos0".into()), Arg::Int(2000)]),
            // copy_origin takes only the origin; copy_position takes everything
            o("position_copy_origin", vec![Arg::Name("pos1".into()), Arg::Name("pos0".into())]),
            o("position_get_rotation_around_x", vec![Arg::Reg(0), Arg::Name("pos1".into())]),
            o("position_get_scale_x", vec![Arg::Reg(1), Arg::Name("pos1".into())]),
            o("copy_position", vec![Arg::Name("pos2".into()), Arg::Name("pos0".into())]),
            o("position_get_rotation_around_x", vec![Arg::Reg(2), Arg::Name("pos2".into())]),
            o("position_get_rotation_around_y", vec![Arg::Reg(3), Arg::Name("pos2".into())]),
            o("position_get_scale_x", vec![Arg::Reg(4), Arg::Name("pos2".into())]),
            o("position_get_scale_y", vec![Arg::Reg(5), Arg::Name("pos2".into())]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!(vm.regs[0], 0, "copy_origin leaves rotation behind");
        assert_eq!(vm.regs[1], 1000, "copy_origin leaves scale at the 1 m default");
        assert_eq!(&vm.regs[2..6], &[30_000, 45_500, 2000, 1000], "copy_position carries rot/scale meta");
        assert_eq!(vm.positions[1].x_um, 2_500_000, "copy_origin did copy the origin");
    }

    #[test]
    fn random_store_ops_follow_the_seeded_stream_and_refuse_empty_ranges() {
        for name in ["store_random", "store_random_in_range"] {
            assert!(supported_ops().contains(&name), "{name} must be advertised");
        }
        let mut vm = Vm::with_seed(crate::Seed::new().rng_seed(42));
        let ops = vec![
            o("store_random_in_range", vec![Arg::Reg(0), Arg::Int(10), Arg::Int(20)]),
            o("store_random_in_range", vec![Arg::Reg(1), Arg::Int(10), Arg::Int(20)]),
            o("store_random", vec![Arg::Reg(2), Arg::Int(100)]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!(&vm.regs[0..3], &[15, 12, 68], "seed-42 LCG stream, range [10,20) then [0,100)");
        assert_eq!(
            vm.run_ops(&[o("store_random_in_range", vec![Arg::Reg(0), Arg::Int(20), Arg::Int(20)])]),
            Err(crate::SimError::InvalidRange { op: "store_random_in_range".into(), low: 20, high: 20 })
        );
        // An unseeded Vm is reproducible too: two fresh streams agree.
        let mut a = Vm::new();
        let mut b = Vm::new();
        a.run_ops(&[o("store_random", vec![Arg::Reg(0), Arg::Int(1000)])]).unwrap();
        b.run_ops(&[o("store_random", vec![Arg::Reg(0), Arg::Int(1000)])]).unwrap();
        assert_eq!(a.regs[0], b.regs[0]);
    }

    #[test]
    fn mission_timers_a_b_c_read_in_msec_and_seconds_and_reset_apart() {
        let mut vm = Vm::new();
        vm.advance_mission_ms(2_500);
        // reset only b, then advance everyone again: a and c kept running, b restarted
        assert!(vm.run_ops(&[Op::new("reset_mission_timer_b", vec![])]).unwrap());
        vm.advance_mission_ms(700);
        let ops = vec![
            o("store_mission_timer_a_msec", vec![Arg::Reg(0)]),
            o("store_mission_timer_b_msec", vec![Arg::Reg(1)]),
            o("store_mission_timer_c_msec", vec![Arg::Reg(2)]),
            o("store_mission_timer_a", vec![Arg::Reg(3)]),
            o("store_mission_timer_b", vec![Arg::Reg(4)]),
            o("store_mission_timer_c", vec![Arg::Reg(5)]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!(&vm.regs[0..6], &[3200, 700, 3200, 3, 0, 3], "msec readings, then whole seconds");
        // a reset takes no argument, and is refused rather than passed over with one
        assert_eq!(
            vm.run_ops(&[Op::new("reset_mission_timer_a", vec![Arg::Int(1)])]),
            Err(SimError::BadArity { op: "reset_mission_timer_a".into(), expected: "exact", got: 1 })
        );
        assert_eq!(vm.mission_timer_a_msec, 3200, "the refused reset changed nothing");
        assert!(supported_ops().contains(&"store_mission_timer_c_msec"));
        assert!(supported_ops().contains(&"reset_mission_timer_c"));
    }

    #[test]
    fn the_lowered_mission_frame_header_runs_and_feeds_the_saved_clock() {
        let mut vm = Vm::new();
        vm.add_script("uw_mission_frame", mission_frame_header());
        // `ti_before_mission_start`: the first frame measures nothing
        assert!(vm.run_ops(&[o("assign", vec![g("uw_frame_last"), Arg::Int(-1)])]).unwrap());
        for _ in 0..3 {
            vm.advance_mission_ms(16);
            assert!(vm.call("uw_mission_frame", &[]).unwrap());
        }
        assert_eq!(vm.global("uw_clock_ms"), 32, "frames 2 and 3 count; the first measures 0");
        // a stall longer than the dispatcher's cap counts as one capped second, not a burst
        vm.advance_mission_ms(5_000);
        assert!(vm.call("uw_mission_frame", &[]).unwrap());
        assert_eq!(vm.global("uw_clock_ms"), 1032, "32 + the 1000 ms cap");
    }

    /// A one-wait flow in the lowered shape (`lower/flow.rs`): a start script that takes the
    /// free place, stamps the generation, sets the due time on the saved mission clock and
    /// waits in state 1; a step script whose state-1 branch goes on once the clock is due.
    fn waiting_flow() -> (Vec<Op>, Vec<Op>) {
        let state = g("f__state");
        let start = vec![
            Op::new("try_begin", vec![]),
            o("eq", vec![state.clone(), Arg::Int(0)]),
            o("assign", vec![state.clone(), Arg::Int(-2)]),
            o("val_add", vec![g("f__gen"), Arg::Int(1)]),
            o("store_add", vec![g("f__due"), g("uw_clock_ms"), Arg::Int(3000)]),
            o("assign", vec![g("stage"), Arg::Int(1)]),
            o("store_mul", vec![l("_uw_flow_handle"), g("f__gen"), Arg::Int(65536)]),
            o("val_add", vec![l("_uw_flow_handle"), Arg::Int(1)]),
            Op::new("try_begin", vec![]),
            o("lt", vec![state.clone(), Arg::Int(0)]),
            o("assign", vec![state.clone(), Arg::Int(0)]),
            Op::new("try_end", vec![]),
            o("assign", vec![state.clone(), Arg::Int(1)]),
            o("assign", vec![Arg::Reg(0), l("_uw_flow_handle")]),
            Op::new("else_try", vec![]),
            o("assign", vec![Arg::Reg(0), Arg::Int(-1)]),
            Op::new("try_end", vec![]),
        ];
        let step = vec![
            o("assign", vec![l("_uw_flow_state"), state.clone()]),
            Op::new("try_begin", vec![]),
            o("eq", vec![l("_uw_flow_state"), Arg::Int(1)]),
            o("ge", vec![g("uw_clock_ms"), g("f__due")]),
            o("assign", vec![state.clone(), Arg::Int(-1)]),
            o("assign", vec![g("stage"), Arg::Int(2)]),
            Op::new("try_end", vec![]),
            Op::new("try_begin", vec![]),
            o("lt", vec![state.clone(), Arg::Int(0)]),
            o("assign", vec![state.clone(), Arg::Int(0)]),
            Op::new("try_end", vec![]),
        ];
        (start, step)
    }

    fn flow_vm() -> Vm {
        let (start, step) = waiting_flow();
        let mut vm = Vm::new();
        vm.add_script("f", start);
        vm.add_script("f__step", step);
        let mut frame = mission_frame_header();
        frame.push(o("call_script", vec![Arg::Name("script_f__step".into())]));
        vm.add_script("uw_mission_frame", frame);
        assert!(vm.run_ops(&[o("assign", vec![g("uw_frame_last"), Arg::Int(-1)])]).unwrap());
        vm
    }

    fn frame_ms(vm: &mut Vm, ms: i64) {
        vm.advance_mission_ms(ms);
        assert!(vm.call("uw_mission_frame", &[]).unwrap());
    }

    #[test]
    fn a_flow_waiting_on_the_mission_clock_goes_on_when_due() {
        let mut vm = flow_vm();
        assert!(vm.call("f", &[]).unwrap());
        assert_eq!(vm.regs[0], 65537, "the handle: generation 1, flow 1");
        assert_eq!((vm.global("stage"), vm.global("f__state")), (1, 1), "started, now waiting");
        // a second start finds the place taken (`max 1`) and is refused with `none`
        assert!(vm.call("f", &[]).unwrap());
        assert_eq!(vm.regs[0], -1);
        assert_eq!(vm.global("f__gen"), 1, "the refused start made no new generation");
        // three seconds of frames: the first measures 0 (mission just started), so the due
        // time on the saved clock is reached on the fourth
        for _ in 0..3 {
            frame_ms(&mut vm, 1000);
        }
        assert_eq!((vm.global("stage"), vm.global("f__state")), (1, 1), "still waiting at 2000 ms");
        frame_ms(&mut vm, 1000);
        assert_eq!((vm.global("stage"), vm.global("f__state")), (2, 0), "due: the flow went on and ended");
    }

    #[test]
    fn cancelling_a_waiting_flow_ends_it_before_its_due_time() {
        let mut vm = flow_vm();
        assert!(vm.call("f", &[]).unwrap());
        // `f.cancel_all()` in the lowered shape: the state goes to 0 (`lower/flow.rs`)
        assert!(vm.run_ops(&[o("assign", vec![g("f__state"), Arg::Int(0)])]).unwrap());
        for _ in 0..5 {
            frame_ms(&mut vm, 1000);
        }
        assert_eq!(vm.global("stage"), 1, "the cancelled flow never went on, due time or not");
        assert_eq!(vm.global("f__state"), 0);
        // and the place is free again: a fresh start runs with the next generation, so the
        // cancelled run's handle (generation 1) is stale from here on
        assert!(vm.call("f", &[]).unwrap());
        assert_eq!(vm.regs[0], 2 * 65536 + 1, "generation 2: the old handle names no live run");
    }

    #[test]
    fn the_game_clock_reads_hours_and_time_of_day_as_the_lowering_fits_them() {
        // `clock_now` for game time (`lower/items.rs`): current hours, fitted up to the
        // time of day on a new game, then `val_max` of the two.
        let now = || {
            vec![
                o("store_current_hours", vec![l("now")]),
                o("store_time_of_day", vec![l("of_day")]),
                o("val_max", vec![l("now"), l("of_day")]),
                o("assign", vec![Arg::Reg(0), l("now")]),
            ]
        };
        let mut vm = Vm::new();
        assert!(vm.run_ops(&now()).unwrap());
        assert_eq!(vm.regs[0], 6, "a new game: hours read 0, fitted up to the 6 am start");
        vm.advance_game_hours(30);
        assert!(vm.run_ops(&now()).unwrap());
        assert_eq!(vm.regs[0], 30, "past the first day the hour count itself is the clock");
        assert_eq!((vm.current_hours, vm.time_of_day), (30, 12), "30 hours on, 6 am + 30 h wraps to noon");
        assert_eq!(vm.mission_timer_c_msec, 0, "the game clock never moves a mission timer");
    }

    #[test]
    fn character_level_gold_purses_and_current_day_follow_the_seed() {
        let mut vm = Vm::with_seed(
            crate::Seed::new()
                .troop_level(7, 12)
                .troop_level(0, 3)
                .troop_gold(0, 250),
        );
        // store_current_day reads the campaign clock in whole days.
        assert!(vm.run_ops(&[o("store_current_day", vec![g("day")])]).unwrap());
        assert_eq!(vm.global("day"), 0, "a new game is day 0");
        vm.advance_game_hours(49);
        assert!(vm.run_ops(&[o("store_current_day", vec![g("day")])]).unwrap());
        assert_eq!(vm.global("day"), 2, "49 hours on is day 2");
        // store_character_level: seeded troop, unseeded troop (0), omitted troop (player 0).
        assert!(vm.run_ops(&[o("store_character_level", vec![g("lvl"), Arg::Int(7)])]).unwrap());
        assert_eq!(vm.global("lvl"), 12);
        assert!(vm.run_ops(&[o("store_character_level", vec![g("lvl"), Arg::Int(99)])]).unwrap());
        assert_eq!(vm.global("lvl"), 0, "unseeded troop reads level 0");
        assert!(vm.run_ops(&[o("store_character_level", vec![Arg::Reg(3)])]).unwrap());
        assert_eq!(vm.regs[3], 3, "omitted troop reads the player (builtin id 0)");
        // Gold: seeded read, add, remove clamped at 0, set with cap and floor.
        assert!(vm.run_ops(&[o("player_get_gold", vec![g("gold"), Arg::Int(0)])]).unwrap());
        assert_eq!(vm.global("gold"), 250);
        assert!(vm.run_ops(&[o("troop_add_gold", vec![Arg::Int(0), Arg::Int(50)])]).unwrap());
        assert!(vm.run_ops(&[o("store_troop_gold", vec![g("gold"), Arg::Int(0)])]).unwrap());
        assert_eq!(vm.global("gold"), 300);
        assert!(vm.run_ops(&[o("troop_remove_gold", vec![Arg::Int(0), Arg::Int(999)])]).unwrap());
        assert!(vm.run_ops(&[o("player_get_gold", vec![g("gold"), Arg::Int(0)])]).unwrap());
        assert_eq!(vm.global("gold"), 0, "a purse never goes negative");
        assert!(vm
            .run_ops(&[o("player_set_gold", vec![Arg::Int(0), Arg::Int(5000), Arg::Int(400)])])
            .unwrap());
        assert!(vm.run_ops(&[o("player_get_gold", vec![g("gold"), Arg::Int(0)])]).unwrap());
        assert_eq!(vm.global("gold"), 400, "the max_value cap applies");
        assert!(vm
            .run_ops(&[o("player_set_gold", vec![Arg::Int(0), Arg::Int(-5), Arg::Int(0)])])
            .unwrap());
        assert!(vm.run_ops(&[o("player_get_gold", vec![g("gold"), Arg::Int(0)])]).unwrap());
        assert_eq!(vm.global("gold"), 0, "negative set clamps to an empty purse");
        assert_eq!(vm.troop_gold.get(&0), Some(&0));
    }

    #[test]
    fn overlay_lifecycle_records_creation_setters_and_animations() {
        let mut vm = Vm::new();
        // Seed a string register and a position register the way a
        // presentation script does before creating its overlays.
        assert!(vm
            .run_ops(&[o("str_store_string", vec![Arg::Name("s1".into()), Arg::Text("@Merhaba".into())])])
            .unwrap());
        vm.positions[1] = Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 0, rot_z_deg: 0 };
        assert!(vm
            .run_ops(&[o("create_text_overlay", vec![g("title"), Arg::Name("s1".into()), Arg::Int(16)])])
            .unwrap());
        let title = vm.global("title");
        assert_eq!(title, 1, "first minted overlay id");
        let created = &vm.overlays[&title];
        assert_eq!(created.kind, "text");
        assert_eq!(created.text, "Merhaba", "the quick-string marker is stripped at store time");
        assert_eq!(created.flags, 16, "the optional creation flags word is recorded");
        assert!(created.display, "created overlays start shown");
        assert!(vm.run_ops(&[o("create_slider_overlay", vec![g("vol"), Arg::Int(0), Arg::Int(100)])]).unwrap());
        let vol = vm.global("vol");
        assert_eq!(vol, 2, "ids mint sequentially");
        assert_eq!((vm.overlays[&vol].value, vm.overlays[&vol].value2), (0, 100));
        // Setters snapshot registers at call time.
        assert!(vm
            .run_ops(&[
                o("overlay_set_position", vec![g("title"), Arg::Name("pos1".into())]),
                o("overlay_set_text", vec![g("title"), Arg::Name("s1".into())]),
                o("overlay_set_val", vec![g("vol"), Arg::Int(42)]),
                o("overlay_add_item", vec![g("vol"), Arg::Name("s1".into())]),
                o("overlay_set_display", vec![g("title"), Arg::Int(0)]),
            ])
            .unwrap());
        let title_rec = &vm.overlays[&title];
        assert_eq!((title_rec.position.x_um, title_rec.position.y_um), (3_000_000, 4_000_000));
        assert!(!title_rec.display);
        assert_eq!(vm.overlays[&vol].value, 42);
        assert_eq!(vm.overlays[&vol].items, vec!["Merhaba".to_owned()]);
        // Live register edits after the fact do not move the snapshot, and
        // overlay_get_position hands the snapshot back.
        vm.positions[1] = Pos { x_um: 9, y_um: 9, z_um: 0, rot_z_deg: 0 };
        assert!(vm
            .run_ops(&[o("overlay_get_position", vec![Arg::Name("pos2".into()), g("title")])])
            .unwrap());
        assert_eq!((vm.positions[2].x_um, vm.positions[2].y_um), (3_000_000, 4_000_000));
        // Animation recording + container/details state.
        assert!(vm
            .run_ops(&[
                o("overlay_animate_to_position", vec![g("title"), Arg::Int(500), Arg::Name("pos1".into())]),
                o("set_container_overlay", vec![g("vol")]),
                o("show_object_details_overlay", vec![Arg::Int(1)]),
            ])
            .unwrap());
        assert_eq!(vm.overlays[&title].animate, Some(("position".to_owned(), 500, 9, 9)));
        assert_eq!(vm.container_overlay, vol);
        assert!(vm.object_details_visible);
    }

    #[test]
    fn tableau_cursor_calls_record_their_dispatch_in_order() {
        let mut vm = Vm::new();
        vm.positions[1] = Pos { x_um: 10, y_um: 20, z_um: 0, rot_z_deg: 90 };
        vm.positions[2] = Pos { x_um: 1000, y_um: 1000, z_um: 0, rot_z_deg: 0 };
        assert!(vm
            .run_ops(&[
                o("cur_tableau_set_background_color", vec![Arg::Int(0x112233)]),
                o("cur_tableau_set_camera_parameters", vec![Arg::Int(1), Arg::Int(800), Arg::Int(600), Arg::Int(100), Arg::Int(100000)]),
                o("cur_tableau_add_mesh", vec![Arg::Int(41), Arg::Name("pos1".into()), Arg::Int(7), Arg::Int(8)]),
                o("cur_tableau_add_mesh_with_scale_and_vertex_color", vec![Arg::Int(42), Arg::Name("pos1".into()), Arg::Name("pos2".into()), Arg::Int(9), Arg::Int(0xFF0000)]),
                o("cur_item_set_tableau_material", vec![Arg::Int(3), Arg::Int(2)]),
                o("cur_tableau_set_override_flags", vec![Arg::Int(5)]),
                o("cur_tableau_add_override_item", vec![Arg::Int(77)]),
                o("cur_tableau_add_override_item", vec![Arg::Int(78)]),
                o("cur_tableau_clear_override_items", vec![]),
                o("cur_tableau_add_troop", vec![Arg::Int(5), Arg::Name("pos1".into()), Arg::Int(11), Arg::Int(0)]),
                o("add_troop_note_tableau_mesh", vec![Arg::Int(5), Arg::Int(3)]),
            ])
            .unwrap());
        assert_eq!(vm.tableau_background_color, 0x112233);
        assert_eq!(vm.tableau_camera_parameters, (1, 800, 600, 100, 100000));
        assert_eq!(vm.tableau_override_flags, 5);
        assert!(vm.tableau_override_items.is_empty(), "the clear emptied the override list");
        assert_eq!(vm.tableau_materials_set, vec![("item".to_owned(), 3, 2)]);
        assert_eq!(vm.note_tableau_meshes.get(&("troop".to_owned(), 5)), Some(&3));
        let ops: Vec<&str> = vm.tableau_calls.iter().map(|c| c.op.as_str()).collect();
        assert_eq!(ops, [
            "cur_tableau_set_background_color",
            "cur_tableau_set_camera_parameters",
            "cur_tableau_add_mesh",
            "cur_tableau_add_mesh_with_scale_and_vertex_color",
            "cur_item_set_tableau_material",
            "cur_tableau_set_override_flags",
            "cur_tableau_add_override_item",
            "cur_tableau_add_override_item",
            "cur_tableau_clear_override_items",
            "cur_tableau_add_troop",
        ]);
        let mesh_call = &vm.tableau_calls[2];
        assert_eq!(mesh_call.args, vec![41, 7, 8]);
        assert_eq!(mesh_call.position.map(|p| (p.x_um, p.y_um, p.rot_z_deg)), Some((10, 20, 90)));
        let scaled = &vm.tableau_calls[3];
        assert_eq!(scaled.args, vec![42, 9, 0xFF0000]);
        assert!(scaled.position2.is_some(), "the scale position snapshot is kept");
    }

    #[test]
    fn name_stores_and_position_transforms_follow_their_seeds() {
        let mut vm = Vm::with_seed(
            crate::Seed::new()
                .item_name(9, "Kilic")
                .item_name_plural(9, "Kiliclar")
                .troop_name_plural(4, "Atli Okcular")
                .quest_name(3, "Cete Gorev")
                .class_name(1, "Piyade"),
        );
        assert!(vm.run_ops(&[o("set_fixed_point_multiplier", vec![Arg::Int(1000)])]).unwrap());
        assert!(vm
            .run_ops(&[
                o("str_store_item_name", vec![Arg::Name("s1".into()), Arg::Int(9)]),
                o("str_store_item_name_by_count", vec![Arg::Name("s2".into()), Arg::Int(9), Arg::Int(1)]),
                o("str_store_item_name_by_count", vec![Arg::Name("s3".into()), Arg::Int(9), Arg::Int(5)]),
                o("str_store_item_name", vec![Arg::Name("s4".into()), Arg::Int(12345)]),
                o("str_store_troop_name_by_count", vec![Arg::Name("s5".into()), Arg::Int(4), Arg::Int(3)]),
                o("str_store_quest_name", vec![Arg::Name("s6".into()), Arg::Int(3)]),
                o("str_store_class_name", vec![Arg::Name("s7".into()), Arg::Int(1)]),
            ])
            .unwrap());
        assert_eq!(vm.strings[1], "Kilic");
        assert_eq!(vm.strings[2], "Kilic", "count 1 reads the singular");
        assert_eq!(vm.strings[3], "Kiliclar", "count 5 reads the plural");
        assert_eq!(vm.strings[4], "", "unseeded item reads empty");
        assert_eq!(vm.strings[5], "Atli Okcular");
        assert_eq!(vm.strings[6], "Cete Gorev");
        assert_eq!(vm.strings[7], "Piyade");

        // Rigid transforms round-trip: origin at (1000, 2000) yawed 90°,
        // point 3000 µm along its local +x lands 3000 µm along world +y.
        vm.positions[1] = Pos { x_um: 1000, y_um: 2000, z_um: 500, rot_z_deg: 90 };
        vm.positions[2] = Pos { x_um: 1000, y_um: 5000, z_um: 1500, rot_z_deg: 90 };
        assert!(vm
            .run_ops(&[o("position_transform_position_to_local", vec![
                Arg::Name("pos3".into()), Arg::Name("pos1".into()), Arg::Name("pos2".into()),
            ])])
            .unwrap());
        let local = vm.positions[3];
        assert_eq!((local.x_um, local.y_um, local.z_um, local.rot_z_deg), (3000, 0, 1000, 0));
        assert!(vm
            .run_ops(&[o("position_transform_position_to_parent", vec![
                Arg::Name("pos4".into()), Arg::Name("pos1".into()), Arg::Name("pos3".into()),
            ])])
            .unwrap());
        let back = vm.positions[4];
        assert_eq!((back.x_um, back.y_um, back.z_um, back.rot_z_deg), (1000, 5000, 1500, 90));
        // normalize_origin: 3-4(-0) triangle in micrometers.
        vm.positions[5] = Pos { x_um: 3000, y_um: 4000, z_um: 0, rot_z_deg: 0 };
        assert!(vm
            .run_ops(&[o("position_normalize_origin", vec![g("len"), Arg::Name("pos5".into())])])
            .unwrap());
        assert_eq!(vm.global("len"), 5000);
        // rotate_z_floating at multiplier 1000: 90_000 fp-degrees = 90°.
        assert!(vm
            .run_ops(&[o("position_rotate_z_floating", vec![Arg::Name("pos5".into()), Arg::Int(90_000)])])
            .unwrap());
        assert_eq!(vm.positions[5].rot_z_deg, 90);
    }

    #[test]
    fn scene_prop_instances_follow_their_handles_and_hit_points() {
        let mut vm = Vm::with_seed(crate::Seed::new().prop_instance_position(
            41,
            2,
            Pos { x_um: 7000, y_um: 0, z_um: 0, rot_z_deg: 0 },
        ));
        // The seeded (kind 41, instance 2) minted handle 1 at apply time.
        assert_eq!(vm.prop_instance_handles.get(&(41, 2)), Some(&1));
        assert!(vm.run_ops(&[
            o("scene_prop_get_instance", vec![g("door"), Arg::Int(41), Arg::Int(2)]),
            o("scene_prop_get_num_instances", vec![g("n"), Arg::Int(41)]),
            o("prop_instance_get_starting_position", vec![Arg::Name("pos1".into()), g("door")]),
            o("scene_prop_set_hit_points", vec![g("door"), Arg::Int(1600)]),
            o("prop_instance_receive_damage", vec![g("door"), Arg::Int(0), Arg::Int(400)]),
            o("prop_instance_is_valid", vec![g("door")]),
        ]).unwrap());
        assert_eq!(vm.global("door"), 1, "seeded handle is returned, not re-minted");
        assert_eq!(vm.global("n"), 1);
        assert_eq!(vm.positions[1].x_um, 7000);
        assert_eq!(vm.prop_instances[&1].cur_hit_points, 1200, "1600 pool minus 400 damage");
        // A fresh lookup mints the next handle and reads the zero position.
        assert!(vm.run_ops(&[
            o("scene_prop_get_instance", vec![g("other"), Arg::Int(41), Arg::Int(3)]),
            o("prop_instance_get_position", vec![Arg::Name("pos2".into()), g("other")]),
            o("prop_instance_is_valid", vec![g("other")]),
            o("scene_prop_get_num_instances", vec![g("n2"), Arg::Int(41)]),
        ]).unwrap());
        assert_eq!(vm.global("other"), 2);
        assert_eq!(vm.positions[2], Pos::default());
        assert_eq!(vm.global("n2"), 2);
        // Animation + replace: animate records the target, replace re-kinds.
        vm.positions[3] = Pos { x_um: 1, y_um: 2, z_um: 3, rot_z_deg: 0 };
        assert!(vm.run_ops(&[
            o("prop_instance_animate_to_position", vec![g("door"), Arg::Name("pos3".into()), Arg::Int(250)]),
            o("prop_instance_is_animating", vec![g("anim"), g("door")]),
            o("replace_prop_instance", vec![g("door"), Arg::Int(99)]),
            o("prop_instance_get_scene_prop_kind", vec![g("kind"), g("door")]),
        ]).unwrap());
        assert_eq!(vm.global("anim"), 1);
        assert_eq!(vm.prop_instances[&1].animation_target.x_um, 1);
        assert_eq!(vm.global("kind"), 99);
        assert_eq!(vm.prop_instance_handles.get(&(99, 2)), Some(&1), "handle map follows the replace");
    }

    #[test]
    fn jump_to_menu_records_the_menu_and_change_screen_return_closes_it() {
        let mut vm = Vm::new();
        assert_eq!(vm.current_menu, None, "no menu has been opened yet");
        assert!(!vm.screen_returned);
        // a symbolic menu id, followed later by a numeric one
        assert!(vm.run_ops(&[o("jump_to_menu", vec![Arg::Name("mnu_uw_camp_site".into())])]).unwrap());
        let site_id = vm.resolve_name("mnu_uw_camp_site");
        assert_eq!(vm.current_menu, Some(site_id));
        assert!(!vm.screen_returned, "jumping to a menu is not a return");
        assert!(vm
            .run_ops(&[
                o("assign", vec![l("next"), Arg::Int(3)]),
                o("jump_to_menu", vec![l("next")]),
            ])
            .unwrap());
        assert_eq!(vm.current_menu, Some(3), "the id a variable holds is the menu opened");
        // returning closes the menu screen and raises the return marker
        assert!(vm.run_ops(&[Op::new("change_screen_return", vec![])]).unwrap());
        assert_eq!(vm.current_menu, None, "the menu closed");
        assert!(vm.screen_returned);
        // a fresh jump clears the marker again; and `change_screen_return` takes no argument
        assert!(vm.run_ops(&[o("jump_to_menu", vec![Arg::Int(1)])]).unwrap());
        assert_eq!((vm.current_menu, vm.screen_returned), (Some(1), false));
        assert_eq!(
            vm.run_ops(&[o("change_screen_return", vec![Arg::Int(0)])]),
            Err(SimError::BadArity { op: "change_screen_return".into(), expected: "exact", got: 1 })
        );
        assert_eq!(
            vm.run_ops(&[Op::new("jump_to_menu", vec![])]),
            Err(SimError::BadArity { op: "jump_to_menu".into(), expected: "1", got: 0 })
        );
        assert!(supported_ops().contains(&"jump_to_menu"));
        assert!(supported_ops().contains(&"change_screen_return"));
    }

    #[test]
    fn position_move_local_moves_along_the_rotated_axes_global_along_the_world() {
        let mut vm = Vm::new();
        let pos = Arg::Name("pos3".into());
        assert!(vm
            .run_ops(&[
                o("position_rotate_z", vec![pos.clone(), Arg::Int(90)]),
                o("position_move_x", vec![pos.clone(), Arg::Int(100)]), // local: +X is world +Y at yaw 90
                o("position_move_y", vec![pos.clone(), Arg::Int(50)]),  // local: +Y is world -X
                o("position_move_z", vec![pos.clone(), Arg::Int(25)]),  // local z is world z under a yaw
            ])
            .unwrap());
        assert_eq!(
            (vm.positions[3].x_um, vm.positions[3].y_um, vm.positions[3].z_um),
            (-500_000, 1_000_000, 250_000),
            "the omitted flag is the engine default: local"
        );
        // the global flag (1) moves along the world axes regardless of the yaw
        assert!(vm.run_ops(&[o("position_move_x", vec![pos.clone(), Arg::Int(100), Arg::Int(1)])]).unwrap());
        assert_eq!((vm.positions[3].x_um, vm.positions[3].y_um), (500_000, 1_000_000));
        // an explicit local (0) is the same as the omitted flag
        assert!(vm.run_ops(&[o("position_move_x", vec![pos, Arg::Int(100), Arg::Int(0)])]).unwrap());
        assert_eq!((vm.positions[3].x_um, vm.positions[3].y_um), (500_000, 2_000_000));
        // a fourth argument is beyond the kit signature: refused, not ignored
        assert_eq!(
            vm.run_ops(&[o(
                "position_move_x",
                vec![Arg::Name("pos3".into()), Arg::Int(1), Arg::Int(1), Arg::Int(1)]
            )]),
            Err(SimError::BadArity { op: "position_move_x".into(), expected: "2..=3", got: 4 })
        );
    }

    #[test]
    fn position_rotate_z_global_flag_and_pitched_local_refusal() {
        let mut vm = Vm::new();
        let pos = Arg::Name("pos4".into());
        // flat position: local and global turns are the same yaw increment
        assert!(vm
            .run_ops(&[
                o("position_rotate_z", vec![pos.clone(), Arg::Int(30), Arg::Int(1)]),
                o("position_rotate_z", vec![pos.clone(), Arg::Int(15)]),
            ])
            .unwrap());
        assert_eq!(vm.positions[4].rot_z_deg, 45);
        // pitched: a local-Z turn mixes yaw and roll beyond the scalar model...
        assert!(vm.run_ops(&[o("position_rotate_x", vec![pos.clone(), Arg::Int(10)])]).unwrap());
        assert_eq!(
            vm.run_ops(&[o("position_rotate_z", vec![pos.clone(), Arg::Int(5)])]),
            Err(SimError::UnsupportedOp("position_rotate_z".into()))
        );
        // ...but the global-Z turn is a plain yaw increment and still works
        assert!(vm.run_ops(&[o("position_rotate_z", vec![pos.clone(), Arg::Int(5), Arg::Int(1)])]).unwrap());
        assert_eq!(vm.positions[4].rot_z_deg, 50);
        assert!(matches!(
            vm.run_ops(&[o(
                "position_rotate_z",
                vec![pos, Arg::Int(1), Arg::Int(1), Arg::Int(1)]
            )]),
            Err(SimError::BadArity { .. })
        ));
    }

    #[test]
    fn trig_ops_read_the_current_multiplier_not_a_baked_in_thousand() {
        let mut vm = Vm::new();
        assert!(vm
            .run_ops(&[
                o("set_fixed_point_multiplier", vec![Arg::Int(100)]),
                o("store_sin", vec![Arg::Reg(0), Arg::Int(9_000)]), // 90° at ×100
                o("store_cos", vec![Arg::Reg(1), Arg::Int(0)]),
                o("store_asin", vec![Arg::Reg(2), Arg::Int(50)]), // ratio 0.5 → 30° at ×100
                o("store_atan", vec![Arg::Reg(3), Arg::Int(100)]),
                o("store_atan2", vec![Arg::Reg(4), Arg::Int(0), Arg::Int(-5)]),
            ])
            .unwrap());
        assert_eq!(&vm.regs[0..5], &[100, 100, 3_000, 4_500, 18_000]);
        // at ×1000 the same angles scale up (the shape lowered flows use)
        assert!(vm
            .run_ops(&[
                o("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
                o("store_sin", vec![Arg::Reg(0), Arg::Int(90_000)]),
                o("store_asin", vec![Arg::Reg(2), Arg::Int(500)]),
            ])
            .unwrap());
        assert_eq!((vm.regs[0], vm.regs[2]), (1000, 30_000));
        // a directly-preset zero multiplier is a DivisionByZero, never a panic
        let mut vm = Vm::new();
        vm.fixed_point_multiplier = 0;
        assert_eq!(
            vm.run_ops(&[o("store_sin", vec![Arg::Reg(0), Arg::Int(1)])]),
            Err(SimError::DivisionByZero { op: "store_sin".into() })
        );
    }

    #[test]
    fn floating_rotation_reads_degrees_times_the_current_multiplier() {
        let mut vm = Vm::new();
        let pos = Arg::Name("pos5".into());
        assert!(vm
            .run_ops(&[
                o("set_fixed_point_multiplier", vec![Arg::Int(100)]),
                o("position_rotate_x", vec![pos.clone(), Arg::Int(30)]),
                o("position_rotate_y_floating", vec![pos.clone(), Arg::Int(4_550)]), // 45.5° at ×100
                o("position_get_rotation_around_x", vec![Arg::Reg(0), pos.clone()]),
                o("position_get_rotation_around_y", vec![Arg::Reg(1), pos]),
            ])
            .unwrap());
        assert_eq!(
            (vm.regs[0], vm.regs[1]),
            (30_000, 45_500),
            "plain and floating forms describe the same angle, read back in milli-degrees"
        );
    }

    #[test]
    fn try_for_agents_visits_only_the_agents_inside_the_radius() {
        let mut vm = Vm::new();
        vm.agents = vec![1, 2, 3];
        vm.agent_positions.insert(1, Pos::default());
        vm.agent_positions.insert(2, Pos { x_um: 3_000_000, ..Default::default() });
        vm.agent_positions.insert(3, Pos { x_um: 10_000_000, ..Default::default() });
        let ops = vec![
            o("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
            o("try_for_agents", vec![l("a"), Arg::Name("pos1".into()), Arg::Int(5_000)]), // 5 m at ×1000
            o("val_add", vec![g("seen"), l("a")]),
            o("val_add", vec![g("count"), Arg::Int(1)]),
            Op::new("try_end", vec![]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!((vm.global("count"), vm.global("seen")), (2, 3), "agents 1 and 2 are inside 5 m");
        // without pos/radius every agent is visited, as before
        let ops = vec![
            o("try_for_agents", vec![l("a")]),
            o("val_add", vec![g("all"), Arg::Int(1)]),
            Op::new("try_end", vec![]),
        ];
        assert!(vm.run_ops(&ops).unwrap());
        assert_eq!(vm.global("all"), 3);
        // a position without a radius has no evidenced default: refused
        assert_eq!(
            vm.run_ops(&[
                o("try_for_agents", vec![l("a"), Arg::Name("pos1".into())]),
                Op::new("try_end", vec![]),
            ]),
            Err(SimError::UnsupportedOp("try_for_agents".into()))
        );
        // and a fourth operand is beyond the kit signature
        assert!(matches!(
            vm.run_ops(&[
                o(
                    "try_for_agents",
                    vec![l("a"), Arg::Name("pos1".into()), Arg::Int(1), Arg::Int(1)]
                ),
                Op::new("try_end", vec![]),
            ]),
            Err(SimError::BadArity { .. })
        ));
    }

    #[test]
    fn shift_amounts_outside_0_to_63_are_refused_not_masked() {
        let mut vm = Vm::new();
        assert!(vm
            .run_ops(&[
                o("assign", vec![Arg::Reg(0), Arg::Int(1)]),
                o("val_lshift", vec![Arg::Reg(0), Arg::Int(63)]),
            ])
            .unwrap());
        assert_eq!(vm.regs[0], i64::MIN, "63 is still a legal shift");
        assert_eq!(
            vm.run_ops(&[o("val_lshift", vec![Arg::Reg(0), Arg::Int(64)])]),
            Err(SimError::InvalidShift { op: "val_lshift".into(), shift: 64 })
        );
        assert_eq!(
            vm.run_ops(&[o("val_rshift", vec![Arg::Reg(0), Arg::Int(-1)])]),
            Err(SimError::InvalidShift { op: "val_rshift".into(), shift: -1 })
        );
    }

    #[test]
    fn a_flag_on_an_unconditional_op_is_refused_not_dropped() {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[Op::neg("assign", vec![Arg::Reg(0), Arg::Int(1)])]),
            Err(SimError::BadTarget { op: "assign".into(), arg: "neg".into() })
        );
        assert_eq!(
            vm.run_ops(&[Op::or("assign", vec![Arg::Reg(0), Arg::Int(1)])]),
            Err(SimError::BadTarget { op: "assign".into(), arg: "this_or_next".into() })
        );
        // (The refusal is raised from `exec_frame` after `exec_single` returns
        // `None` — conditionality is only known from that result — so the run
        // aborts with the error above rather than continuing flag-less.)
    }

    #[test]
    fn an_out_of_range_register_read_is_refused_like_a_write() {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[o("assign", vec![Arg::Reg(200), Arg::Int(1)])]),
            Err(SimError::BadTarget { op: "assign".into(), arg: "reg200".into() })
        );
        assert_eq!(
            vm.run_ops(&[o("assign", vec![Arg::Reg(0), Arg::Reg(200)])]),
            Err(SimError::BadTarget { op: "assign".into(), arg: "reg200".into() }),
            "a source-position reg200 used to read as a silent 0"
        );
    }

    #[test]
    fn wounding_a_stack_at_the_i64_edge_saturates_instead_of_wrapping() {
        let mut vm = Vm::new();
        vm.party_member_stacks
            .insert(42, vec![PartyStack { troop: 9, count: i64::MAX, wounded: i64::MAX - 1 }]);
        assert!(vm
            .run_ops(&[o("party_wound_members", vec![Arg::Int(42), Arg::Int(9), Arg::Int(10)])])
            .unwrap());
        assert_eq!(vm.party_member_stacks[&42][0].wounded, i64::MAX);
    }

    #[test]
    fn set_game_menu_tableau_mesh_stores_material_value_and_position_snapshot() {
        let mut vm = Vm::new();
        vm.positions[3] = Pos { x_um: 65_000_000, y_um: 30_000_000, z_um: 170_000_000, rot_z_deg: 90 };
        // the lowered shape: a symbolic tableau id, a value, and a position register
        assert!(vm
            .run_ops(&[o(
                "set_game_menu_tableau_mesh",
                vec![Arg::Name("tableau_center_note_mesh".into()), Arg::Int(42), Arg::Name("pos3".into())],
            )])
            .unwrap());
        let center_note = vm.resolve_name("tableau_center_note_mesh");
        assert_eq!(vm.menu_tableau_material, center_note);
        assert_eq!(vm.menu_tableau_value, 42);
        assert_eq!(vm.menu_tableau_position_register, 3);
        assert_eq!(
            vm.menu_tableau_position,
            Pos { x_um: 65_000_000, y_um: 30_000_000, z_um: 170_000_000, rot_z_deg: 90 },
            "a snapshot of pos3 at call time"
        );
        // moving the register afterwards does not rewrite the stored snapshot
        vm.positions[3].x_um = 0;
        assert_eq!(vm.menu_tableau_position.x_um, 65_000_000);
        // a second call replaces all three stored values, position register included
        vm.positions[0] = Pos::default();
        assert!(vm
            .run_ops(&[o(
                "set_game_menu_tableau_mesh",
                vec![Arg::Name("tableau_faction_note_mesh_banner".into()), Arg::Int(7), Arg::Int(0)],
            )])
            .unwrap());
        let banner = vm.resolve_name("tableau_faction_note_mesh_banner");
        assert_eq!(vm.menu_tableau_material, banner);
        assert_eq!((vm.menu_tableau_value, vm.menu_tableau_position_register), (7, 0));
        assert_eq!(vm.menu_tableau_position, Pos::default());
        // wrong arities are refused rather than passed over
        assert_eq!(
            vm.run_ops(&[o("set_game_menu_tableau_mesh", vec![Arg::Int(0), Arg::Int(0)])]),
            Err(SimError::BadArity { op: "set_game_menu_tableau_mesh".into(), expected: "3", got: 2 })
        );
        assert!(supported_ops().contains(&"set_game_menu_tableau_mesh"));
    }
}
