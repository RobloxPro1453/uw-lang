//! Module System operation interpreter with `header_operations.py` line citations.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use crate::str_fmt::format_string;
use crate::{
    Arg, DialogBoxRecord, NameLinkRecord, Op, Overlay, PartyExtraIcon, PartyStack, Pos,
    PropInstance, PropOrigin, QuestionBoxRecord, SimError, SlotSpace, TableauCall,
    TroopInventorySlot, TutorialMessageState, Vm, AGENT_ITEM_SLOTS, AGENT_WEAPON_SLOTS,
    ITP_TYPE_ANIMAL, ITP_TYPE_BODY_ARMOR, ITP_TYPE_FOOT_ARMOR, ITP_TYPE_HAND_ARMOR,
    ITP_TYPE_HEAD_ARMOR, ITP_TYPE_HORSE, SF_NO_HORSES, TF_GUARANTEE_HORSE, TF_GUARANTEE_RANGED,
    TF_MOUNTED, TROOP_EQUIPMENT_SLOTS, TROOP_INVENTORY_CAPACITY,
};

#[path = "v09.rs"]
mod v09;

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
        "str_store_date",
        "str_store_troop_name_link",
        "str_store_party_name_link",
        "str_store_faction_name_link",
        "str_store_quest_name_link",
        "str_store_info_page_name_link",
        "str_store_player_username",
        "str_store_server_password",
        "str_store_server_name",
        "str_store_welcome_message",
        "str_encode_url",
        "str_store_player_face_keys",
        "str_store_troop_face_keys",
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
        // Party state, templates, attachments & battles (V02)
        "party_set_flags",
        "party_set_marshall",
        "party_set_extra_text",
        "party_set_aggressiveness",
        "party_set_courage",
        "party_get_current_terrain",
        "party_get_template_id",
        "party_remove_members_wounded_first",
        "party_set_faction",
        "party_relocate_near_party",
        "party_get_free_companions_capacity",
        "party_get_free_prisoners_capacity",
        "party_ignore_player",
        "party_set_bandit_attraction",
        "party_get_helpfulness",
        "party_set_helpfulness",
        "party_set_ignore_with_player_party",
        "party_get_ignore_with_player_party",
        "party_stack_get_troop_dna",
        "party_prisoner_stack_get_troop_dna",
        "party_attach_to_party",
        "party_detach",
        "party_collect_attachments_to_party",
        "party_quick_attach_to_current_battle",
        "party_get_cur_town",
        "party_leave_cur_battle",
        "party_set_next_battle_simulation_time",
        "party_set_note_available",
        "party_set_name",
        "party_add_xp_to_stack",
        "party_get_morale",
        "party_set_morale",
        "party_upgrade_with_xp",
        "party_add_xp",
        "party_add_template",
        "party_set_icon",
        "party_set_banner_icon",
        "party_add_particle_system",
        "party_clear_particle_systems",
        "party_get_battle_opponent",
        "party_get_icon",
        "party_set_extra_icon",
        "party_get_skill_level",
        "party_get_attached_to",
        "party_get_num_attached_parties",
        "party_get_attached_party_with_rank",
        "party_template_set_slot",
        "party_template_get_slot",
        "party_template_slot_eq",
        "party_template_slot_ge",
        "party_can_join",
        "party_can_join_as_prisoner",
        "party_can_join_party",
        "party_end_battle",
        "party_is_in_town",
        "party_is_in_any_town",
        "party_is_active",
        "party_join",
        "party_join_as_prisoner",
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
        "start_background_presentation",
        "presentation_set_duration",
        "is_presentation_active",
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
        // Text, dialogs, tutorial messages & talk info (V05; recorded dispatch)
        "dialog_box",
        "display_debug_message",
        "question_box",
        "send_message_to_url",
        "set_show_messages",
        "set_tooltip_text",
        "talk_info_set_line",
        "talk_info_set_relation_bar",
        "talk_info_show",
        "tutorial_box",
        "tutorial_message",
        "tutorial_message_set_background",
        "tutorial_message_set_center_justify",
        "tutorial_message_set_position",
        "tutorial_message_set_size",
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
        // Troop state, inventory & traits (V03)
        "troop_add_items",
        "troop_add_merchandise",
        "troop_add_merchandise_with_faction",
        "troop_add_proficiency_points",
        "troop_clear_inventory",
        "troop_ensure_inventory_space",
        "troop_equip_items",
        "troop_get_class",
        "troop_get_inventory_capacity",
        "troop_get_inventory_slot",
        "troop_get_inventory_slot_modifier",
        "troop_get_type",
        "troop_get_upgrade_troop",
        "troop_get_xp",
        "troop_has_item_equipped",
        "troop_inventory_slot_get_item_amount",
        "troop_inventory_slot_get_item_max_amount",
        "troop_inventory_slot_set_item_amount",
        "troop_is_guarantee_horse",
        "troop_is_guarantee_ranged",
        "troop_is_mounted",
        "troop_is_wounded",
        "troop_join",
        "troop_join_as_prisoner",
        "troop_loot_troop",
        "troop_raise_attribute",
        "troop_raise_proficiency",
        "troop_raise_proficiency_linear",
        "troop_raise_skill",
        "troop_remove_item",
        "troop_remove_items",
        "troop_set_age",
        "troop_set_auto_equip",
        "troop_set_class",
        "troop_set_face_key_from_current_profile",
        "troop_set_face_keys",
        "troop_set_health",
        "troop_set_inventory_slot",
        "troop_set_inventory_slot_modifier",
        "troop_set_note_available",
        "troop_set_plural_name",
        "troop_set_type",
        "troop_sort_inventory",
        // Agent state, combat, AI & equipment (V04)
        "agent_add_offer_with_timeout",
        "agent_add_relation_with_agent",
        "agent_ai_get_behavior_target",
        "agent_ai_get_cached_enemy",
        "agent_ai_get_look_target",
        "agent_ai_get_move_target",
        "agent_ai_get_num_cached_enemies",
        "agent_ai_set_aggressiveness",
        "agent_ai_set_always_attack_in_melee",
        "agent_ai_set_can_crouch",
        "agent_ai_set_interact_with_player",
        "agent_check_offer_from_agent",
        "agent_clear_relations_with_agents",
        "agent_clear_scripted_mode",
        "agent_deliver_damage_to_agent",
        "agent_deliver_damage_to_agent_advanced",
        "agent_equip_item",
        "agent_fade_out",
        "agent_force_rethink",
        "agent_get_accuracy_modifier",
        "agent_get_action_dir",
        "agent_get_ammo",
        "agent_get_ammo_for_slot",
        "agent_get_animation",
        "agent_get_attached_scene_prop",
        "agent_get_attack_action",
        "agent_get_bone_position",
        "agent_get_class",
        "agent_get_combat_state",
        "agent_get_crouch_mode",
        "agent_get_damage_modifier",
        "agent_get_defend_action",
        "agent_get_division",
        "agent_get_entry_no",
        "agent_get_group",
        "agent_get_horse",
        "agent_get_item_cur_ammo",
        "agent_get_item_id",
        "agent_get_item_slot",
        "agent_get_kill_count",
        "agent_get_look_position",
        "agent_get_number_of_enemies_following",
        "agent_get_party_id",
        "agent_get_player_id",
        "agent_get_reload_speed_modifier",
        "agent_get_rider",
        "agent_get_scripted_destination",
        "agent_get_simple_behavior",
        "agent_get_speed",
        "agent_get_speed_modifier",
        "agent_get_team",
        "agent_get_time_elapsed_since_removed",
        "agent_get_troop_id",
        "agent_get_use_speed_modifier",
        "agent_get_wielded_item",
        "agent_has_item_equipped",
        "agent_is_active",
        "agent_is_alarmed",
        "agent_is_alive",
        "agent_is_ally",
        "agent_is_defender",
        "agent_is_human",
        "agent_is_in_line_of_sight",
        "agent_is_in_parried_animation",
        "agent_is_in_special_mode",
        "agent_is_non_player",
        "agent_is_routed",
        "agent_is_wounded",
        "agent_play_sound",
        "agent_refill_ammo",
        "agent_refill_wielded_shield_hit_points",
        "agent_set_accuracy_modifier",
        "agent_set_ammo",
        "agent_set_animation",
        "agent_set_animation_progress",
        "agent_set_attached_scene_prop",
        "agent_set_attached_scene_prop_x",
        "agent_set_attached_scene_prop_y",
        "agent_set_attached_scene_prop_z",
        "agent_set_attack_action",
        "agent_set_crouch_mode",
        "agent_set_damage_modifier",
        "agent_set_defend_action",
        "agent_set_division",
        "agent_set_group",
        "agent_set_hit_points",
        "agent_set_horse_speed_factor",
        "agent_set_invulnerable_shield",
        "agent_set_is_alarmed",
        "agent_set_kick_allowed",
        "agent_set_look_target_agent",
        "agent_set_look_target_position",
        "agent_set_max_hit_points",
        "agent_set_no_death_knock_down_only",
        "agent_set_no_dynamics",
        "agent_set_position",
        "agent_set_ranged_damage_modifier",
        "agent_set_reload_speed_modifier",
        "agent_set_scripted_destination",
        "agent_set_scripted_destination_no_attack",
        "agent_set_speed_limit",
        "agent_set_speed_modifier",
        "agent_set_stand_animation",
        "agent_set_team",
        "agent_set_use_speed_modifier",
        "agent_set_visibility",
        "agent_set_walk_forward_animation",
        "agent_set_wielded_item",
        "agent_start_running_away",
        "agent_stop_running_away",
        "agent_stop_sound",
        "agent_unequip_item",
        // Mission camera, time, talk & template-entry overrides (V04)
        "mission_cam_animate_to_aperture",
        "mission_cam_animate_to_position_and_aperture",
        "mission_cam_animate_to_screen_color",
        "mission_cam_clear_target_agent",
        "mission_cam_get_aperture",
        "mission_cam_get_position",
        "mission_cam_set_animation",
        "mission_cam_set_aperture",
        "mission_cam_set_position",
        "mission_cam_set_screen_color",
        "mission_cam_set_target_agent",
        "mission_disable_talk",
        "mission_enable_talk",
        "mission_get_time_speed",
        "mission_set_duel_mode",
        "mission_set_time_speed",
        "mission_time_speed_move_to_value",
        "mission_tpl_are_all_agents_spawned",
        "mission_tpl_entry_add_override_item",
        "mission_tpl_entry_clear_override_items",
        "mission_tpl_entry_set_override_flags",
        // Item record readers & conditions (V06)
        "item_get_abundance",
        "item_get_accuracy",
        "item_get_body_armor",
        "item_get_difficulty",
        "item_get_food_quality",
        "item_get_head_armor",
        "item_get_hit_points",
        "item_get_horse_charge_damage",
        "item_get_horse_maneuver",
        "item_get_horse_scale",
        "item_get_horse_speed",
        "item_get_leg_armor",
        "item_get_max_ammo",
        "item_get_missile_speed",
        "item_get_shield_height",
        "item_get_speed_rating",
        "item_get_swing_damage",
        "item_get_swing_damage_type",
        "item_get_thrust_damage",
        "item_get_thrust_damage_type",
        "item_get_type",
        "item_get_value",
        "item_get_weapon_length",
        "item_get_weight",
        "item_has_capability",
        "item_has_faction",
        "item_has_modifier",
        "item_has_property",
        // Faction, quest & scene records (V07)
        "faction_get_color",
        "faction_set_color",
        "faction_set_name",
        "faction_set_note_available",
        "quest_get_slot",
        "quest_set_note_available",
        "quest_set_slot",
        "quest_slot_eq",
        "quest_slot_ge",
        "scene_allows_mounted_units",
        "scene_item_get_instance",
        "scene_item_get_num_instances",
        "scene_set_day_time",
        "scene_spawned_item_get_instance",
        "scene_spawned_item_get_num_instances",
        "scene_prop_enable_after_time",
        "scene_prop_get_slot",
        "scene_prop_has_agent_on_it",
        "scene_prop_set_slot",
        "scene_prop_slot_eq",
        "scene_prop_slot_ge",
        // V09 additions
        "map_free", "map_get_land_position_around_position", "map_get_random_position_around_position", "map_get_water_position_around_position", "else_try_begin", "end_try",
        "shuffle_range", "store_pow", "store_sqrt", "store_trigger_param_2", "store_trigger_param_3", "try_for_players",
        "try_for_prop_instances", "change_screen_buy_mercenaries", "change_screen_controls", "change_screen_equip_other", "change_screen_exchange_members", "change_screen_exchange_with_party",
        "change_screen_give_members", "change_screen_loot", "change_screen_map", "change_screen_map_conversation", "change_screen_notes", "change_screen_options",
        "change_screen_quit", "change_screen_trade", "change_screen_trade_prisoners", "change_screen_training", "change_screen_view_character", "clear_omitted_keys",
        "close_item_details", "close_order_menu", "context_menu_add_item", "conversation_screen_is_active", "cur_item_add_mesh", "cur_item_set_material",
        "disable_menu_option", "face_keys_get_age", "face_keys_get_beard", "face_keys_get_face_texture", "face_keys_get_hair", "face_keys_get_hair_color",
        "face_keys_get_hair_texture", "face_keys_get_morph_key", "face_keys_get_skin_color", "face_keys_set_age", "face_keys_set_beard", "face_keys_set_face_texture",
        "face_keys_set_hair", "face_keys_set_hair_color", "face_keys_set_hair_texture", "face_keys_set_morph_key", "face_keys_set_skin_color", "game_key_clicked",
        "game_key_get_mapped_key_name", "game_key_is_down", "is_zoom_disabled", "key_clicked", "key_is_down", "mouse_get_position",
        "mouse_get_world_projection", "omit_key_once", "position_get_screen_projection", "set_background_mesh", "set_conversation_speaker_agent", "set_conversation_speaker_troop",
        "set_current_color", "set_passage_menu", "set_zoom_amount", "show_item_details", "show_item_details_with_modifier", "show_troop_details",
        "store_conversation_agent", "store_conversation_troop", "store_repeat_object", "store_zoom_amount", "player_add_spawn_item", "player_control_agent",
        "player_get_agent_id", "player_get_banner_id", "player_get_death_count", "player_get_gender", "player_get_is_muted", "player_get_item_id",
        "player_get_kill_count", "player_get_ping", "player_get_score", "player_get_slot", "player_get_team_no", "player_get_troop_id",
        "player_get_unique_id", "player_get_value_of_original_items", "player_has_item", "player_is_active", "player_is_admin", "player_is_busy_with_menus",
        "player_item_slot_is_picked_up", "player_save_picked_up_items_for_next_spawn", "player_set_death_count", "player_set_face_keys", "player_set_is_admin", "player_set_is_muted",
        "player_set_kill_count", "player_set_score", "player_set_slot", "player_set_team_no", "player_set_troop_id", "player_slot_eq",
        "player_slot_ge", "player_spawn_new_agent", "profile_get_banner_id", "profile_set_banner_id", "set_player_troop", "ban_player",
        "ban_player_using_saved_ban_info", "get_max_players", "kick_player", "multiplayer_clear_scene", "multiplayer_find_spawn_point", "multiplayer_get_my_gold",
        "multiplayer_get_my_player", "multiplayer_get_my_team", "multiplayer_get_my_troop", "multiplayer_is_dedicated_server", "multiplayer_is_server", "multiplayer_make_everyone_enemy",
        "multiplayer_send_2_int_to_player", "multiplayer_send_2_int_to_server", "multiplayer_send_3_int_to_player", "multiplayer_send_3_int_to_server", "multiplayer_send_4_int_to_player", "multiplayer_send_4_int_to_server",
        "multiplayer_send_int_to_player", "multiplayer_send_int_to_server", "multiplayer_send_message_to_player", "multiplayer_send_message_to_server", "multiplayer_send_string_to_player", "multiplayer_send_string_to_server",
        "multiplayer_set_my_troop", "num_active_teams_le", "save_ban_info_of_player", "select_enemy", "server_add_message_to_log", "server_get_add_to_game_servers_list",
        "server_get_anti_cheat", "server_get_changing_game_type_allowed", "server_get_combat_speed", "server_get_control_block_dir", "server_get_friendly_fire", "server_get_friendly_fire_damage_friend_ratio",
        "server_get_friendly_fire_damage_self_ratio", "server_get_ghost_mode", "server_get_max_num_players", "server_get_melee_friendly_fire", "server_get_renaming_server_allowed", "server_set_add_to_game_servers_list",
        "server_set_anti_cheat", "server_set_combat_speed", "server_set_control_block_dir", "server_set_friendly_fire", "server_set_friendly_fire_damage_friend_ratio", "server_set_friendly_fire_damage_self_ratio",
        "server_set_ghost_mode", "server_set_max_num_players", "server_set_melee_friendly_fire", "server_set_name", "server_set_password", "server_set_welcome_message",
        "store_normalized_team_count", "store_remaining_team_no", "team_get_bot_death_count", "team_get_bot_kill_count", "team_get_faction", "team_get_gap_distance",
        "team_get_hold_fire_order", "team_get_kill_count", "team_get_leader", "team_get_movement_order", "team_get_order_position", "team_get_riding_order",
        "team_get_score", "team_get_slot", "team_get_weapon_usage_order", "team_give_order", "team_set_bot_death_count", "team_set_bot_kill_count",
        "team_set_faction", "team_set_leader", "team_set_order_listener", "team_set_order_position", "team_set_relation", "team_set_score",
        "team_set_slot", "team_slot_eq", "team_slot_ge", "teams_are_enemies", "allow_ironman", "auto_save",
        "auto_set_meta_mission_at_end_commited", "game_get_reduce_campaign_ai", "game_in_multiplayer_mode", "get_average_game_difficulty", "in_meta_mission", "is_edit_mode_enabled",
        "is_trial_version", "options_get_battle_size", "options_get_campaign_ai", "options_get_combat_ai", "options_get_combat_speed", "options_get_damage_to_friends",
        "options_get_damage_to_player", "options_set_battle_size", "options_set_campaign_ai", "options_set_combat_ai", "options_set_combat_speed", "options_set_damage_to_friends",
        "options_set_damage_to_player", "cast_ray", "get_angle_between_positions", "get_distance_between_positions_in_meters", "get_level_boundary", "get_operation_set_version",
        "get_scene_boundaries", "get_sq_distance_between_position_heights", "get_sq_distance_between_positions", "get_sq_distance_between_positions_in_meters", "get_trigger_object_position", "is_currently_night",
        "position_get_distance_to_ground_level", "position_get_distance_to_terrain", "position_has_line_of_sight_to_position", "position_is_behind_position", "position_set_z_to_ground_level", "rest_for_hours",
        "rest_for_hours_interactive", "set_physics_delta_time", "set_position_delta", "store_current_scene", "music_set_culture", "music_set_situation",
        "play_cue_track", "play_sound", "play_sound_at_position", "play_track", "stop_all_sounds", "stop_sound_channel",
        "store_last_sound_channel", "add_point_light", "add_point_light_to_entity", "get_global_cloud_amount", "get_global_haze_amount", "get_startup_ambient_light",
        "get_startup_ground_ambient_light", "get_startup_sun_light", "particle_system_add_new", "particle_system_burst", "particle_system_burst_no_sync", "particle_system_emit",
        "rebuild_shadow_map", "set_fog_distance", "set_global_cloud_amount", "set_global_haze_amount", "set_postfx", "set_rain",
        "set_river_shader_to_mud", "set_shader_param_float", "set_shader_param_float4", "set_shader_param_float4x4", "set_shader_param_int", "set_skybox",
        "set_startup_ambient_light", "set_startup_ground_ambient_light", "set_startup_sun_light", "prop_instance_deform_in_cycle_loop", "prop_instance_deform_in_range", "prop_instance_deform_to_time",
        "prop_instance_get_current_deform_frame", "prop_instance_get_current_deform_progress", "prop_instance_intersects_with_prop_instance", "prop_instance_set_material", "add_missile", "add_reinforcements_to_entry",
        "add_troop_to_site", "add_visitors_to_current_scene", "ai_mesh_face_group_show_hide", "all_enemies_defeated", "end_current_battle", "entry_point_get_position",
        "entry_point_is_auto_generated", "entry_point_set_position", "finish_mission", "finish_party_battle_mode", "get_battle_advantage", "get_player_agent_kill_count",
        "get_player_agent_no", "get_player_agent_own_troop_kill_count", "inflict_casualties_to_party_group", "is_camera_in_first_person", "main_hero_fallen", "remove_agent",
        "remove_troop_from_site", "replace_scene_items_with_scene_props", "reset_visitors", "set_battle_advantage", "set_camera_follow_party", "set_camera_in_first_person",
        "set_cheer_at_no_enemy", "set_jump_entry", "set_mission_result", "set_party_battle_mode", "set_spawn_effector_scene_prop_id", "set_spawn_effector_scene_prop_kind",
        "set_spawn_position", "set_spawn_radius", "set_visitors", "spawn_agent", "spawn_around_party", "spawn_horse",
        "spawn_item", "spawn_item_without_refill", "spawn_scene_prop", "start_multiplayer_mission", "store_agent_hit_points", "store_ally_count",
        "store_attacker_count", "store_defender_count", "store_enemy_count", "store_friend_count", "store_troop_health", "add_faction_note_from_dialog",
        "add_faction_note_from_sreg", "add_gold_as_xp", "add_info_page_note_from_dialog", "add_info_page_note_from_sreg", "add_party_note_from_dialog", "add_party_note_from_sreg",
        "add_quest_note_from_dialog", "add_quest_note_from_sreg", "add_troop_note_from_dialog", "add_troop_note_from_sreg", "add_xp_as_reward", "add_xp_to_troop",
        "check_quest_finished", "encounter_attack", "encountered_party_is_attacker", "entering_town", "get_achievement_stat", "leave_encounter",
        "race_completed_by_player", "set_achievement_stat", "set_encountered_party", "setup_quest_giver", "setup_quest_text", "start_encounter",
        "start_map_conversation", "start_mission_conversation", "store_encountered_party", "store_encountered_party2", "store_partner_quest", "store_quest_item",
        "store_quest_number", "store_quest_troop", "unlock_achievement", "add_companion_party", "add_gold_to_party", "class_is_listening_order",
        "class_set_name", "disable_party", "distribute_party_among_party_group", "enable_party", "heal_party", "hero_can_join",
        "hero_can_join_as_prisoner", "main_party_has_troop", "remove_member_from_party", "remove_party", "remove_regular_prisoners", "remove_troops_from_companions",
        "remove_troops_from_prisoners", "reset_item_probabilities", "reset_price_rates", "set_item_probability_in_merchandise", "set_mercenary_source_party", "set_merchandise_max_value",
        "set_merchandise_modifier_quality", "set_party_creation_random_limits", "set_price_rate_for_item", "set_price_rate_for_item_type", "store01_random_parties_in_range", "store_attribute_level",
        "store_distance_to_party_from_party", "store_faction_of_party", "store_free_inventory_capacity", "store_item_kind_count", "store_item_value", "store_num_free_prisoner_stacks",
        "store_num_free_stacks", "store_num_parties_created", "store_num_parties_destroyed", "store_num_parties_destroyed_by_player", "store_num_parties_of_template", "store_num_regular_prisoners",
        "store_partner_faction", "store_party_size", "store_party_size_wo_prisoners", "store_proficiency_level", "store_random_armor", "store_random_equipment",
        "store_random_horse", "store_random_party_in_range", "store_random_party_of_template", "store_random_quest_in_range", "store_random_troop_to_capture", "store_random_troop_to_raise",
        "store_skill_level", "store_troop_count_companions", "store_troop_count_prisoners", "store_troop_kind_count", "store_troop_value", "troops_can_join",
        "troops_can_join_as_prisoner",
    ]
}

/// The supported names grouped by class (ROADMAP H5): the same comment
/// groups as [`supported_ops`], made machine-readable so `uw sim --list`
/// can print the exact boundary. The classes classify 1061 names (1058 kit
/// natives from `kit-meta/easy/ops.json` plus the macro aliases
/// `neq`/`lt`/`le`, which the compiler emits as `neg|eq` / `neg|ge` /
/// `neg|gt`); the kit prefix flags `neg`/`this_or_next` are not callable
/// operations and are not listed; the one remaining supported name is sim-only (see
/// [`sim_only_ops`]). The inventory test in
/// `crates/uw_sim/tests/coverage_classes.rs` pins these lists against its
/// per-class scenario expectations, so a name cannot change class (or
/// enter the sim) without a scenario saying so.
pub fn op_classes() -> &'static [(&'static str, &'static [&'static str])] {
    &[
        ("arithmetic", &[
            "assign", "store_add", "store_sub", "store_mul", "store_div", "store_mod",
            "store_and", "store_or", "val_add", "val_sub", "val_mul", "val_div",
            "val_mod", "val_min", "val_max", "val_clamp", "val_abs", "val_and",
            "val_or", "val_lshift", "val_rshift", "set_fixed_point_multiplier", "convert_to_fixed_point", "convert_from_fixed_point",
            "store_sin", "store_cos", "store_tan", "store_asin", "store_acos", "store_atan",
            "store_atan2", "store_random", "store_random_in_range",
        ]),
        ("control", &[
            "try_begin", "else_try", "try_end", "try_for_range", "try_for_range_backwards", "try_for_agents",
            "try_for_parties", "call_script", "store_script_param", "store_script_param_1", "store_script_param_2", "set_trigger_result",
            "store_trigger_param", "store_trigger_param_1", "set_result_string",
        ]),
        ("conditions", &[
            "eq", "neq", "gt", "ge", "lt", "le",
            "is_between", "troop_is_hero", "check_quest_active", "check_quest_succeeded", "check_quest_failed", "check_quest_concluded",
        ]),
        ("slots", &[
            "troop_set_slot", "troop_get_slot", "troop_slot_eq", "troop_slot_ge", "party_set_slot", "party_get_slot",
            "party_slot_eq", "party_slot_ge", "agent_set_slot", "agent_get_slot", "agent_slot_eq", "agent_slot_ge",
            "faction_set_slot", "faction_get_slot", "faction_slot_eq", "faction_slot_ge", "item_set_slot", "item_get_slot",
            "item_slot_eq", "item_slot_ge", "scene_set_slot", "scene_get_slot", "scene_slot_eq", "scene_slot_ge",
        ]),
        ("strings", &[
            "str_clear", "str_store_string", "str_store_string_reg", "str_store_troop_name", "str_store_party_name", "str_store_agent_name",
            "str_store_faction_name", "str_store_troop_name_plural", "str_store_troop_name_by_count", "str_store_item_name", "str_store_item_name_plural", "str_store_item_name_by_count",
            "str_store_quest_name", "str_store_info_page_name", "str_store_class_name", "str_is_empty", "troop_set_name",
        ]),
        ("positions", &[
            "init_position", "copy_position", "position_set_x", "position_set_y", "position_set_z", "position_get_x",
            "position_get_y", "position_get_z", "position_move_x", "position_move_y", "position_move_z", "position_get_rotation_around_z",
            "position_rotate_z", "get_distance_between_positions", "agent_get_position", "party_get_position", "party_set_position", "position_copy_origin",
            "position_copy_rotation", "position_transform_position_to_parent", "position_transform_position_to_local", "position_rotate_z_floating", "position_normalize_origin", "position_get_rotation_around_x",
            "position_get_rotation_around_y", "position_rotate_x", "position_rotate_y", "position_rotate_x_floating", "position_rotate_y_floating", "position_get_scale_x",
            "position_get_scale_y", "position_get_scale_z", "position_set_scale_x", "position_set_scale_y", "position_set_scale_z",
        ]),
        ("party_ai", &[
            "party_set_ai_behavior", "get_party_ai_behavior", "get_party_ai_current_behavior", "party_set_ai_object", "get_party_ai_object", "get_party_ai_current_object",
            "party_set_ai_target_position", "party_get_ai_target_position", "party_set_ai_patrol_radius", "party_set_ai_initiative", "party_get_ai_initiative",
        ]),
        ("party_roster", &[
            "party_add_members", "party_add_prisoners", "party_force_add_members", "party_force_add_prisoners", "party_add_leader", "party_remove_members",
            "party_remove_prisoners", "party_wound_members", "party_clear", "party_count_members_of_type", "party_count_prisoners_of_type", "party_count_companions_of_type",
            "party_get_num_companions", "party_get_num_companion_stacks", "party_get_num_prisoners", "party_get_num_prisoner_stacks", "party_stack_get_troop_id", "party_stack_get_size",
            "party_stack_get_num_wounded", "party_prisoner_stack_get_troop_id", "party_prisoner_stack_get_size",
        ]),
        ("party_state", &[
            "party_set_flags", "party_set_marshall", "party_set_extra_text", "party_set_aggressiveness", "party_set_courage", "party_get_current_terrain",
            "party_get_template_id", "party_remove_members_wounded_first", "party_set_faction", "party_relocate_near_party", "party_get_free_companions_capacity", "party_get_free_prisoners_capacity",
            "party_ignore_player", "party_set_bandit_attraction", "party_get_helpfulness", "party_set_helpfulness", "party_set_ignore_with_player_party", "party_get_ignore_with_player_party",
            "party_stack_get_troop_dna", "party_prisoner_stack_get_troop_dna", "party_attach_to_party", "party_detach", "party_collect_attachments_to_party", "party_quick_attach_to_current_battle",
            "party_get_cur_town", "party_leave_cur_battle", "party_set_next_battle_simulation_time", "party_set_note_available", "party_set_name", "party_add_xp_to_stack",
            "party_get_morale", "party_set_morale", "party_upgrade_with_xp", "party_add_xp", "party_add_template", "party_set_icon",
            "party_set_banner_icon", "party_add_particle_system", "party_clear_particle_systems", "party_get_battle_opponent", "party_get_icon", "party_set_extra_icon",
            "party_get_skill_level", "party_get_attached_to", "party_get_num_attached_parties", "party_get_attached_party_with_rank", "party_template_set_slot", "party_template_get_slot",
            "party_template_slot_eq", "party_template_slot_ge", "party_can_join", "party_can_join_as_prisoner", "party_can_join_party", "party_end_battle",
            "party_is_in_town", "party_is_in_any_town", "party_is_active", "party_join", "party_join_as_prisoner",
        ]),
        ("factions_gear", &[
            "store_relation", "set_relation", "store_troop_faction", "store_faction_of_troop", "troop_set_faction", "troop_add_item",
        ]),
        ("quest_lifecycle", &[
            "start_quest", "complete_quest", "succeed_quest", "fail_quest", "cancel_quest", "conclude_quest",
            "set_quest_progression",
        ]),
        ("menus_screens", &[
            "jump_to_menu", "change_screen_return", "set_game_menu_tableau_mesh", "change_screen_mission", "jump_to_scene", "set_jump_mission",
            "modify_visitors_at_site", "set_visitor", "start_presentation", "start_background_presentation", "presentation_set_duration", "is_presentation_active",
            "mission_cam_set_mode", "mission_cam_animate_to_position",
        ]),
        ("time_messages", &[
            "display_message", "display_log_message", "store_current_hours", "store_time_of_day", "store_current_day", "store_mission_timer_a_msec",
            "store_mission_timer_b_msec", "store_mission_timer_c_msec", "store_mission_timer_a", "store_mission_timer_b", "store_mission_timer_c", "reset_mission_timer_a",
            "reset_mission_timer_b", "reset_mission_timer_c",
        ]),
        ("character", &[
            "store_character_level", "player_get_gold", "player_set_gold", "store_troop_gold", "troop_add_gold", "troop_remove_gold",
        ]),
        ("overlays", &[
            "create_text_overlay", "create_mesh_overlay", "create_button_overlay", "create_image_button_overlay", "create_slider_overlay", "create_progress_overlay",
            "create_combo_button_overlay", "create_text_box_overlay", "create_check_box_overlay", "create_simple_text_box_overlay", "create_game_button_overlay", "create_in_game_button_overlay",
            "create_number_box_overlay", "create_listbox_overlay", "create_combo_label_overlay", "create_image_button_overlay_with_tableau_material", "create_mesh_overlay_with_tableau_material", "create_mesh_overlay_with_item_id",
            "overlay_set_text", "overlay_set_color", "overlay_set_alpha", "overlay_set_hilight_color", "overlay_set_hilight_alpha", "overlay_set_size",
            "overlay_set_position", "overlay_set_val", "overlay_set_boundaries", "overlay_set_area_size", "overlay_set_mesh_rotation", "overlay_add_item",
            "overlay_set_display", "overlay_set_tooltip", "overlay_set_container_overlay", "overlay_set_additional_render_height", "overlay_set_material", "overlay_obtain_focus",
            "overlay_get_position", "overlay_animate_to_color", "overlay_animate_to_alpha", "overlay_animate_to_highlight_color", "overlay_animate_to_highlight_alpha", "overlay_animate_to_size",
            "overlay_animate_to_position", "set_container_overlay", "show_object_details_overlay",
        ]),
        ("tableau", &[
            "cur_tableau_add_tableau_mesh", "cur_item_set_tableau_material", "cur_scene_prop_set_tableau_material", "cur_map_icon_set_tableau_material", "cur_tableau_render_as_alpha_mask", "cur_tableau_set_background_color",
            "cur_agent_set_banner_tableau_material", "cur_tableau_set_ambient_light", "cur_tableau_set_camera_position", "cur_tableau_set_camera_parameters", "cur_tableau_add_point_light", "cur_tableau_add_sun_light",
            "cur_tableau_add_mesh", "cur_tableau_add_mesh_with_vertex_color", "cur_tableau_add_map_icon", "cur_tableau_add_troop", "cur_tableau_add_horse", "cur_tableau_set_override_flags",
            "cur_tableau_clear_override_items", "cur_tableau_add_override_item", "cur_tableau_add_mesh_with_scale_and_vertex_color", "add_troop_note_tableau_mesh", "add_faction_note_tableau_mesh", "add_party_note_tableau_mesh",
            "add_quest_note_tableau_mesh", "add_info_page_note_tableau_mesh",
        ]),
        ("scene_props", &[
            "scene_prop_get_num_instances", "scene_prop_get_instance", "scene_prop_get_visibility", "scene_prop_set_visibility", "scene_prop_set_hit_points", "scene_prop_get_hit_points",
            "scene_prop_get_max_hit_points", "scene_prop_get_team", "scene_prop_set_team", "scene_prop_set_prune_time", "scene_prop_set_cur_hit_points", "scene_prop_fade_out",
            "scene_prop_fade_in", "prop_instance_is_valid", "prop_instance_get_variation_id", "prop_instance_get_variation_id_2", "prop_instance_get_position", "prop_instance_get_starting_position",
            "prop_instance_get_scale", "prop_instance_get_scene_prop_kind", "prop_instance_set_scale", "prop_instance_set_position", "prop_instance_animate_to_position", "prop_instance_stop_animating",
            "prop_instance_is_animating", "prop_instance_get_animation_target_position", "prop_instance_enable_physics", "prop_instance_rotate_to_position", "prop_instance_initialize_rotation_angles", "prop_instance_refill_hit_points",
            "prop_instance_dynamics_set_properties", "prop_instance_dynamics_set_velocity", "prop_instance_dynamics_set_omega", "prop_instance_dynamics_apply_impulse", "prop_instance_receive_damage", "prop_instance_play_sound",
            "prop_instance_stop_sound", "prop_instance_clear_attached_missiles", "prop_instance_add_particle_system", "prop_instance_stop_all_particle_systems", "replace_prop_instance", "replace_scene_props",
        ]),
        ("troop_state", &[
            "troop_add_items", "troop_add_merchandise", "troop_add_merchandise_with_faction", "troop_add_proficiency_points", "troop_clear_inventory", "troop_ensure_inventory_space",
            "troop_equip_items", "troop_get_class", "troop_get_inventory_capacity", "troop_get_inventory_slot", "troop_get_inventory_slot_modifier", "troop_get_type",
            "troop_get_upgrade_troop", "troop_get_xp", "troop_has_item_equipped", "troop_inventory_slot_get_item_amount", "troop_inventory_slot_get_item_max_amount", "troop_inventory_slot_set_item_amount",
            "troop_is_guarantee_horse", "troop_is_guarantee_ranged", "troop_is_mounted", "troop_is_wounded", "troop_join", "troop_join_as_prisoner",
            "troop_loot_troop", "troop_raise_attribute", "troop_raise_proficiency", "troop_raise_proficiency_linear", "troop_raise_skill", "troop_remove_item",
            "troop_remove_items", "troop_set_age", "troop_set_auto_equip", "troop_set_class", "troop_set_face_key_from_current_profile", "troop_set_face_keys",
            "troop_set_health", "troop_set_inventory_slot", "troop_set_inventory_slot_modifier", "troop_set_note_available", "troop_set_plural_name", "troop_set_type",
            "troop_sort_inventory",
        ]),
        ("agent_state", &[
            "agent_add_offer_with_timeout", "agent_add_relation_with_agent", "agent_ai_get_behavior_target", "agent_ai_get_cached_enemy", "agent_ai_get_look_target", "agent_ai_get_move_target",
            "agent_ai_get_num_cached_enemies", "agent_ai_set_aggressiveness", "agent_ai_set_always_attack_in_melee", "agent_ai_set_can_crouch", "agent_ai_set_interact_with_player", "agent_check_offer_from_agent",
            "agent_clear_relations_with_agents", "agent_clear_scripted_mode", "agent_deliver_damage_to_agent", "agent_deliver_damage_to_agent_advanced", "agent_equip_item", "agent_fade_out",
            "agent_force_rethink", "agent_get_accuracy_modifier", "agent_get_action_dir", "agent_get_ammo", "agent_get_ammo_for_slot", "agent_get_animation",
            "agent_get_attached_scene_prop", "agent_get_attack_action", "agent_get_bone_position", "agent_get_class", "agent_get_combat_state", "agent_get_crouch_mode",
            "agent_get_damage_modifier", "agent_get_defend_action", "agent_get_division", "agent_get_entry_no", "agent_get_group", "agent_get_horse",
            "agent_get_item_cur_ammo", "agent_get_item_id", "agent_get_item_slot", "agent_get_kill_count", "agent_get_look_position", "agent_get_number_of_enemies_following",
            "agent_get_party_id", "agent_get_player_id", "agent_get_reload_speed_modifier", "agent_get_rider", "agent_get_scripted_destination", "agent_get_simple_behavior",
            "agent_get_speed", "agent_get_speed_modifier", "agent_get_team", "agent_get_time_elapsed_since_removed", "agent_get_troop_id", "agent_get_use_speed_modifier",
            "agent_get_wielded_item", "agent_has_item_equipped", "agent_is_active", "agent_is_alarmed", "agent_is_alive", "agent_is_ally",
            "agent_is_defender", "agent_is_human", "agent_is_in_line_of_sight", "agent_is_in_parried_animation", "agent_is_in_special_mode", "agent_is_non_player",
            "agent_is_routed", "agent_is_wounded", "agent_play_sound", "agent_refill_ammo", "agent_refill_wielded_shield_hit_points", "agent_set_accuracy_modifier",
            "agent_set_ammo", "agent_set_animation", "agent_set_animation_progress", "agent_set_attached_scene_prop", "agent_set_attached_scene_prop_x", "agent_set_attached_scene_prop_y",
            "agent_set_attached_scene_prop_z", "agent_set_attack_action", "agent_set_crouch_mode", "agent_set_damage_modifier", "agent_set_defend_action", "agent_set_division",
            "agent_set_group", "agent_set_hit_points", "agent_set_horse_speed_factor", "agent_set_invulnerable_shield", "agent_set_is_alarmed", "agent_set_kick_allowed",
            "agent_set_look_target_agent", "agent_set_look_target_position", "agent_set_max_hit_points", "agent_set_no_death_knock_down_only", "agent_set_no_dynamics", "agent_set_position",
            "agent_set_ranged_damage_modifier", "agent_set_reload_speed_modifier", "agent_set_scripted_destination", "agent_set_scripted_destination_no_attack", "agent_set_speed_limit", "agent_set_speed_modifier",
            "agent_set_stand_animation", "agent_set_team", "agent_set_use_speed_modifier", "agent_set_visibility", "agent_set_walk_forward_animation", "agent_set_wielded_item",
            "agent_start_running_away", "agent_stop_running_away", "agent_stop_sound", "agent_unequip_item",
        ]),
        ("mission_state", &[
            "mission_cam_animate_to_aperture", "mission_cam_animate_to_position_and_aperture", "mission_cam_animate_to_screen_color", "mission_cam_clear_target_agent", "mission_cam_get_aperture", "mission_cam_get_position",
            "mission_cam_set_animation", "mission_cam_set_aperture", "mission_cam_set_position", "mission_cam_set_screen_color", "mission_cam_set_target_agent", "mission_disable_talk",
            "mission_enable_talk", "mission_get_time_speed", "mission_set_duel_mode", "mission_set_time_speed", "mission_time_speed_move_to_value", "mission_tpl_are_all_agents_spawned",
            "mission_tpl_entry_add_override_item", "mission_tpl_entry_clear_override_items", "mission_tpl_entry_set_override_flags",
        ]),
        ("text_messages", &[
            "dialog_box", "display_debug_message", "question_box", "send_message_to_url", "set_show_messages", "set_tooltip_text",
            "str_encode_url", "str_store_date", "str_store_faction_name_link", "str_store_info_page_name_link", "str_store_party_name_link", "str_store_player_face_keys",
            "str_store_player_username", "str_store_quest_name_link", "str_store_server_name", "str_store_server_password", "str_store_troop_face_keys", "str_store_troop_name_link",
            "str_store_welcome_message", "talk_info_set_line", "talk_info_set_relation_bar", "talk_info_show", "tutorial_box", "tutorial_message",
            "tutorial_message_set_background", "tutorial_message_set_center_justify", "tutorial_message_set_position", "tutorial_message_set_size",
        ]),
        ("item_records", &[
            "item_get_abundance", "item_get_accuracy", "item_get_body_armor", "item_get_difficulty", "item_get_food_quality", "item_get_head_armor",
            "item_get_hit_points", "item_get_horse_charge_damage", "item_get_horse_maneuver", "item_get_horse_scale", "item_get_horse_speed", "item_get_leg_armor",
            "item_get_max_ammo", "item_get_missile_speed", "item_get_shield_height", "item_get_speed_rating", "item_get_swing_damage", "item_get_swing_damage_type",
            "item_get_thrust_damage", "item_get_thrust_damage_type", "item_get_type", "item_get_value", "item_get_weapon_length", "item_get_weight",
            "item_has_capability", "item_has_faction", "item_has_modifier", "item_has_property",
        ]),
        ("faction_quest_scene", &[
            "faction_get_color", "faction_set_color", "faction_set_name", "faction_set_note_available", "quest_get_slot", "quest_set_note_available",
            "quest_set_slot", "quest_slot_eq", "quest_slot_ge", "scene_allows_mounted_units", "scene_item_get_instance", "scene_item_get_num_instances",
            "scene_set_day_time", "scene_spawned_item_get_instance", "scene_spawned_item_get_num_instances", "scene_prop_enable_after_time", "scene_prop_get_slot", "scene_prop_has_agent_on_it",
            "scene_prop_set_slot", "scene_prop_slot_eq", "scene_prop_slot_ge",
        ]),
        ("v09_map_math_core", &[
            "else_try_begin", "end_try", "map_free", "map_get_land_position_around_position", "map_get_random_position_around_position", "map_get_water_position_around_position",
            "shuffle_range", "store_pow", "store_sqrt", "store_trigger_param_2", "store_trigger_param_3", "try_for_players",
            "try_for_prop_instances",
        ]),
        ("v09_screen_input", &[
            "change_screen_buy_mercenaries", "change_screen_controls", "change_screen_equip_other", "change_screen_exchange_members", "change_screen_exchange_with_party", "change_screen_give_members",
            "change_screen_loot", "change_screen_map", "change_screen_map_conversation", "change_screen_notes", "change_screen_options", "change_screen_quit",
            "change_screen_trade", "change_screen_trade_prisoners", "change_screen_training", "change_screen_view_character", "clear_omitted_keys", "close_item_details",
            "close_order_menu", "context_menu_add_item", "conversation_screen_is_active", "cur_item_add_mesh", "cur_item_set_material", "disable_menu_option",
            "face_keys_get_age", "face_keys_get_beard", "face_keys_get_face_texture", "face_keys_get_hair", "face_keys_get_hair_color", "face_keys_get_hair_texture",
            "face_keys_get_morph_key", "face_keys_get_skin_color", "face_keys_set_age", "face_keys_set_beard", "face_keys_set_face_texture", "face_keys_set_hair",
            "face_keys_set_hair_color", "face_keys_set_hair_texture", "face_keys_set_morph_key", "face_keys_set_skin_color", "game_key_clicked", "game_key_get_mapped_key_name",
            "game_key_is_down", "is_zoom_disabled", "key_clicked", "key_is_down", "mouse_get_position", "mouse_get_world_projection",
            "omit_key_once", "position_get_screen_projection", "set_background_mesh", "set_conversation_speaker_agent", "set_conversation_speaker_troop", "set_current_color",
            "set_passage_menu", "set_zoom_amount", "show_item_details", "show_item_details_with_modifier", "show_troop_details", "store_conversation_agent",
            "store_conversation_troop", "store_repeat_object", "store_zoom_amount",
        ]),
        ("v09_player_profile", &[
            "player_add_spawn_item", "player_control_agent", "player_get_agent_id", "player_get_banner_id", "player_get_death_count", "player_get_gender",
            "player_get_is_muted", "player_get_item_id", "player_get_kill_count", "player_get_ping", "player_get_score", "player_get_slot",
            "player_get_team_no", "player_get_troop_id", "player_get_unique_id", "player_get_value_of_original_items", "player_has_item", "player_is_active",
            "player_is_admin", "player_is_busy_with_menus", "player_item_slot_is_picked_up", "player_save_picked_up_items_for_next_spawn", "player_set_death_count", "player_set_face_keys",
            "player_set_is_admin", "player_set_is_muted", "player_set_kill_count", "player_set_score", "player_set_slot", "player_set_team_no",
            "player_set_troop_id", "player_slot_eq", "player_slot_ge", "player_spawn_new_agent", "profile_get_banner_id", "profile_set_banner_id",
            "set_player_troop",
        ]),
        ("v09_multiplayer_server_team", &[
            "ban_player", "ban_player_using_saved_ban_info", "get_max_players", "kick_player", "multiplayer_clear_scene", "multiplayer_find_spawn_point",
            "multiplayer_get_my_gold", "multiplayer_get_my_player", "multiplayer_get_my_team", "multiplayer_get_my_troop", "multiplayer_is_dedicated_server", "multiplayer_is_server",
            "multiplayer_make_everyone_enemy", "multiplayer_send_2_int_to_player", "multiplayer_send_2_int_to_server", "multiplayer_send_3_int_to_player", "multiplayer_send_3_int_to_server", "multiplayer_send_4_int_to_player",
            "multiplayer_send_4_int_to_server", "multiplayer_send_int_to_player", "multiplayer_send_int_to_server", "multiplayer_send_message_to_player", "multiplayer_send_message_to_server", "multiplayer_send_string_to_player",
            "multiplayer_send_string_to_server", "multiplayer_set_my_troop", "num_active_teams_le", "save_ban_info_of_player", "select_enemy", "server_add_message_to_log",
            "server_get_add_to_game_servers_list", "server_get_anti_cheat", "server_get_changing_game_type_allowed", "server_get_combat_speed", "server_get_control_block_dir", "server_get_friendly_fire",
            "server_get_friendly_fire_damage_friend_ratio", "server_get_friendly_fire_damage_self_ratio", "server_get_ghost_mode", "server_get_max_num_players", "server_get_melee_friendly_fire", "server_get_renaming_server_allowed",
            "server_set_add_to_game_servers_list", "server_set_anti_cheat", "server_set_combat_speed", "server_set_control_block_dir", "server_set_friendly_fire", "server_set_friendly_fire_damage_friend_ratio",
            "server_set_friendly_fire_damage_self_ratio", "server_set_ghost_mode", "server_set_max_num_players", "server_set_melee_friendly_fire", "server_set_name", "server_set_password",
            "server_set_welcome_message", "store_normalized_team_count", "store_remaining_team_no", "team_get_bot_death_count", "team_get_bot_kill_count", "team_get_faction",
            "team_get_gap_distance", "team_get_hold_fire_order", "team_get_kill_count", "team_get_leader", "team_get_movement_order", "team_get_order_position",
            "team_get_riding_order", "team_get_score", "team_get_slot", "team_get_weapon_usage_order", "team_give_order", "team_set_bot_death_count",
            "team_set_bot_kill_count", "team_set_faction", "team_set_leader", "team_set_order_listener", "team_set_order_position", "team_set_relation",
            "team_set_score", "team_set_slot", "team_slot_eq", "team_slot_ge", "teams_are_enemies",
        ]),
        ("v09_options", &[
            "allow_ironman", "auto_save", "auto_set_meta_mission_at_end_commited", "game_get_reduce_campaign_ai", "game_in_multiplayer_mode", "get_average_game_difficulty",
            "in_meta_mission", "is_edit_mode_enabled", "is_trial_version", "options_get_battle_size", "options_get_campaign_ai", "options_get_combat_ai",
            "options_get_combat_speed", "options_get_damage_to_friends", "options_get_damage_to_player", "options_set_battle_size", "options_set_campaign_ai", "options_set_combat_ai",
            "options_set_combat_speed", "options_set_damage_to_friends", "options_set_damage_to_player",
        ]),
        ("v09_geometry_time", &[
            "cast_ray", "get_angle_between_positions", "get_distance_between_positions_in_meters", "get_level_boundary", "get_operation_set_version", "get_scene_boundaries",
            "get_sq_distance_between_position_heights", "get_sq_distance_between_positions", "get_sq_distance_between_positions_in_meters", "get_trigger_object_position", "is_currently_night", "position_get_distance_to_ground_level",
            "position_get_distance_to_terrain", "position_has_line_of_sight_to_position", "position_is_behind_position", "position_set_z_to_ground_level", "rest_for_hours", "rest_for_hours_interactive",
            "set_physics_delta_time", "set_position_delta", "store_current_scene",
        ]),
        ("v09_sound", &[
            "music_set_culture", "music_set_situation", "play_cue_track", "play_sound", "play_sound_at_position", "play_track",
            "stop_all_sounds", "stop_sound_channel", "store_last_sound_channel",
        ]),
        ("v09_graphics_particles", &[
            "add_point_light", "add_point_light_to_entity", "get_global_cloud_amount", "get_global_haze_amount", "get_startup_ambient_light", "get_startup_ground_ambient_light",
            "get_startup_sun_light", "particle_system_add_new", "particle_system_burst", "particle_system_burst_no_sync", "particle_system_emit", "rebuild_shadow_map",
            "set_fog_distance", "set_global_cloud_amount", "set_global_haze_amount", "set_postfx", "set_rain", "set_river_shader_to_mud",
            "set_shader_param_float", "set_shader_param_float4", "set_shader_param_float4x4", "set_shader_param_int", "set_skybox", "set_startup_ambient_light",
            "set_startup_ground_ambient_light", "set_startup_sun_light",
        ]),
        ("v09_prop_deform", &[
            "prop_instance_deform_in_cycle_loop", "prop_instance_deform_in_range", "prop_instance_deform_to_time", "prop_instance_get_current_deform_frame", "prop_instance_get_current_deform_progress", "prop_instance_intersects_with_prop_instance",
            "prop_instance_set_material",
        ]),
        ("v09_spawn_battle", &[
            "add_missile", "add_reinforcements_to_entry", "add_troop_to_site", "add_visitors_to_current_scene", "ai_mesh_face_group_show_hide", "all_enemies_defeated",
            "end_current_battle", "entry_point_get_position", "entry_point_is_auto_generated", "entry_point_set_position", "finish_mission", "finish_party_battle_mode",
            "get_battle_advantage", "get_player_agent_kill_count", "get_player_agent_no", "get_player_agent_own_troop_kill_count", "inflict_casualties_to_party_group", "is_camera_in_first_person",
            "main_hero_fallen", "remove_agent", "remove_troop_from_site", "replace_scene_items_with_scene_props", "reset_visitors", "set_battle_advantage",
            "set_camera_follow_party", "set_camera_in_first_person", "set_cheer_at_no_enemy", "set_jump_entry", "set_mission_result", "set_party_battle_mode",
            "set_spawn_effector_scene_prop_id", "set_spawn_effector_scene_prop_kind", "set_spawn_position", "set_spawn_radius", "set_visitors", "spawn_agent",
            "spawn_around_party", "spawn_horse", "spawn_item", "spawn_item_without_refill", "spawn_scene_prop", "start_multiplayer_mission",
            "store_agent_hit_points", "store_ally_count", "store_attacker_count", "store_defender_count", "store_enemy_count", "store_friend_count",
            "store_troop_health",
        ]),
        ("v09_quest_encounter", &[
            "add_faction_note_from_dialog", "add_faction_note_from_sreg", "add_gold_as_xp", "add_info_page_note_from_dialog", "add_info_page_note_from_sreg", "add_party_note_from_dialog",
            "add_party_note_from_sreg", "add_quest_note_from_dialog", "add_quest_note_from_sreg", "add_troop_note_from_dialog", "add_troop_note_from_sreg", "add_xp_as_reward",
            "add_xp_to_troop", "check_quest_finished", "encounter_attack", "encountered_party_is_attacker", "entering_town", "get_achievement_stat",
            "leave_encounter", "race_completed_by_player", "set_achievement_stat", "set_encountered_party", "setup_quest_giver", "setup_quest_text",
            "start_encounter", "start_map_conversation", "start_mission_conversation", "store_encountered_party", "store_encountered_party2", "store_partner_quest",
            "store_quest_item", "store_quest_number", "store_quest_troop", "unlock_achievement",
        ]),
        ("v09_economy_helpers", &[
            "add_companion_party", "add_gold_to_party", "class_is_listening_order", "class_set_name", "disable_party", "distribute_party_among_party_group",
            "enable_party", "heal_party", "hero_can_join", "hero_can_join_as_prisoner", "main_party_has_troop", "remove_member_from_party",
            "remove_party", "remove_regular_prisoners", "remove_troops_from_companions", "remove_troops_from_prisoners", "reset_item_probabilities", "reset_price_rates",
            "set_item_probability_in_merchandise", "set_mercenary_source_party", "set_merchandise_max_value", "set_merchandise_modifier_quality", "set_party_creation_random_limits", "set_price_rate_for_item",
            "set_price_rate_for_item_type", "store01_random_parties_in_range", "store_attribute_level", "store_distance_to_party_from_party", "store_faction_of_party", "store_free_inventory_capacity",
            "store_item_kind_count", "store_item_value", "store_num_free_prisoner_stacks", "store_num_free_stacks", "store_num_parties_created", "store_num_parties_destroyed",
            "store_num_parties_destroyed_by_player", "store_num_parties_of_template", "store_num_regular_prisoners", "store_partner_faction", "store_party_size", "store_party_size_wo_prisoners",
            "store_proficiency_level", "store_random_armor", "store_random_equipment", "store_random_horse", "store_random_party_in_range", "store_random_party_of_template",
            "store_random_quest_in_range", "store_random_troop_to_capture", "store_random_troop_to_raise", "store_skill_level", "store_troop_count_companions", "store_troop_count_prisoners",
            "store_troop_kind_count", "store_troop_value", "troops_can_join", "troops_can_join_as_prisoner",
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

#[derive(Debug)]
struct JumpTable {
    /// For each `try_begin` / `else_try`, the next `else_try` (if any) and matching `try_end`.
    try_next_else: BTreeMap<usize, usize>,
    block_end: BTreeMap<usize, usize>,
    /// Which operations only open, part or close a block.
    delimits: Vec<bool>,
}

/// The jump tables of scripts that ran before, by where their operations lie; shared by every copy of a game.
/// The operations are kept with them, so that no other script can come to lie there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Jumps(Arc<Mutex<HashMap<usize, (Arc<Vec<Op>>, Arc<JumpTable>)>>>);

impl Jumps {
    fn of(&self, ops: &Arc<Vec<Op>>, hosted: bool) -> Result<Arc<JumpTable>, SimError> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, table)) = known.get(&(Arc::as_ptr(ops) as usize)) {
            return Ok(Arc::clone(table));
        }
        let table = Arc::new(build_jumps(ops, hosted)?);
        known.insert(Arc::as_ptr(ops) as usize, (Arc::clone(ops), Arc::clone(&table)));
        Ok(table)
    }
}

/// A name is copied only the first time it gets a value.
fn put(values: &mut BTreeMap<String, i64>, name: &str, value: i64) {
    match values.get_mut(name) {
        Some(held) => *held = value,
        None => drop(values.insert(name.to_owned(), value)),
    }
}

fn build_jumps(ops: &[Op], hosted: bool) -> Result<JumpTable, SimError> {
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
            | "try_for_parties"
            | "try_for_players"
            | "try_for_prop_instances" => stack.push((false, vec![pc])),
            "else_try" | "else_try_begin" => {
                let Some((is_try, headers)) = stack.last_mut() else {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                };
                if !*is_try && hosted {
                    // Native itself has this; see the `else_try` arm of `exec_frame`.
                    continue;
                }
                if !*is_try {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                }
                if let Some(&prev) = headers.last() {
                    try_next_else.insert(prev, pc);
                }
                headers.push(pc);
            }
            "try_end" | "end_try" => {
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
    let delimits = |op: &Op| op.name.starts_with("try_") || matches!(op.name.as_str(), "else_try" | "else_try_begin" | "end_try");
    let delimits = ops.iter().map(delimits).collect();
    Ok(JumpTable { delimits, try_next_else, block_end })
}

fn parse_reg_name(name: &str, prefix: &str) -> Option<usize> {
    let idx = name.strip_prefix(prefix)?.parse::<usize>().ok()?;
    (idx < 128).then_some(idx)
}

// Overlay widget-kind capabilities (creation kind strings minted below).
// The kit documents the key cases in its header comments: `overlay_set_val`
// "can be used for sliders, combo buttons and check boxes" plus the Native
// listbox/number-box/progress/combo-label uses, `overlay_add_item` "adds an
// item to the combo box" plus Native listbox/combo-label uses,
// `overlay_obtain_focus` "works for textboxes only", and `overlay_set_text`
// names "buttons, text boxes etc.". Guess where the header is silent:
// `overlay_set_boundaries` allows every ranged widget and
// `overlay_set_mesh_rotation` every mesh-bearing widget.
fn overlay_kind_takes_text(kind: &str) -> bool {
    matches!(
        kind,
        "text" | "button" | "game_button" | "in_game_button" | "text_box" | "simple_text_box"
            | "listbox" | "combo_button"
    )
}

fn overlay_kind_is_value(kind: &str) -> bool {
    matches!(
        kind,
        "slider" | "progress" | "combo_button" | "combo_label" | "check_box" | "listbox"
            | "number_box"
    )
}

fn overlay_kind_has_range(kind: &str) -> bool {
    matches!(kind, "slider" | "progress" | "number_box")
}

fn overlay_kind_is_mesh(kind: &str) -> bool {
    matches!(
        kind,
        "mesh" | "mesh_with_item_id" | "mesh_with_tableau_material" | "image_button"
            | "image_button_with_tableau_material"
    )
}

fn overlay_kind_is_focusable(kind: &str) -> bool {
    matches!(kind, "text_box" | "simple_text_box")
}

fn overlay_kind_takes_items(kind: &str) -> bool {
    matches!(kind, "combo_button" | "combo_label" | "listbox")
}

impl Vm {
    pub(crate) fn exec_frame(
        &mut self,
        ops: &[Op],
        params: &[i64],
        depth: usize,
    ) -> Result<bool, SimError> {
        let jumps = build_jumps(ops, self.host.is_some())?;
        self.exec_with(ops, &jumps, params, depth)
    }

    /// [`Vm::exec_frame`] for a script, whose jumps are worked out once.
    pub(crate) fn exec_script(&mut self, ops: &Arc<Vec<Op>>, params: &[i64], depth: usize) -> Result<bool, SimError> {
        let jumps = self.jumps.of(ops, self.host.is_some())?;
        self.exec_with(ops, &jumps, params, depth)
    }

    fn exec_with(&mut self, ops: &[Op], jumps: &JumpTable, params: &[i64], depth: usize) -> Result<bool, SimError> {
        if depth > self.call_depth_limit {
            return Err(SimError::CallDepthExceeded(self.call_depth_limit));
        }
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
            match if jumps.delimits[pc] { op.name.as_str() } else { "" } {
                // header_operations.py:17 (try_begin)
                "try_begin" => {
                    let end = jumps.block_end[&pc];
                    let next_else = jumps.try_next_else.get(&pc).copied();
                    blocks.push(BlockFrame::Try { next_else, end });
                    pc += 1;
                    continue;
                }
                // header_operations.py:18 (else_try_begin, deprecated alias of else_try)
                // header_operations.py:19 (else_try)
                // Reached normally at the end of a succeeding branch -> jump to try_end.
                "else_try" | "else_try_begin" => {
                    // An `else_try` straight inside a loop (a loaded module only; Native's game_start has one).
                    // Assumption: it ends the turn, and its own branch never runs.
                    if self.host.is_some()
                        && let Some(BlockFrame::Loop { end, .. }) = blocks.last()
                    {
                        pc = *end;
                        if let Some(host) = self.host.as_mut() {
                            host.problem("an else_try straight inside a loop: its branch never runs");
                        }
                        continue;
                    }
                    let Some(BlockFrame::Try { end, .. }) = blocks.pop() else {
                        return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                    };
                    pc = end + 1;
                    continue;
                }
                // header_operations.py:15 (end_try, deprecated alias of try_end)
                // header_operations.py:16 (try_end)
                "try_end" | "end_try" => {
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
                // header_operations.py:17 (try_for_players, <destination>, [skip_server])
                "try_for_players" => {
                    require_arity_range(op, 1, 2)?;
                    let skip_server = op.args.get(1).is_some_and(|a| self.read_val(&locals, a) != 0);
                    let end = jumps.block_end[&pc];
                    let mut items: Vec<i64> = self.v09.players.keys().copied().collect();
                    if !items.contains(&0) {
                        items.push(0);
                        items.sort_unstable();
                    }
                    if skip_server && self.v09.mp_is_server {
                        let srv = self.v09.mp_my_player;
                        items.retain(|&p| p != srv);
                    }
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
                // header_operations.py:16 (try_for_prop_instances, <destination>, [<scene_prop_id>])
                "try_for_prop_instances" => {
                    require_arity_range(op, 1, 2)?;
                    let kind = op.args.get(1).map(|a| self.read_val(&locals, a));
                    let end = jumps.block_end[&pc];
                    let items: Vec<i64> = self
                        .prop_instances
                        .iter()
                        .filter(|(_, p)| kind.is_none_or(|k| p.kind == k))
                        .map(|(&h, _)| h)
                        .collect();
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
            let with_text = self.host_text(op, &locals);
            let op = with_text.as_ref().unwrap_or(op);
            self.host_watch(op, &locals);
            let cond_result = match self.exec_single(op, &mut locals, params, depth) {
                Ok(result) => result,
                Err(SimError::BadArity { got, .. }) if self.host.is_some() => {
                    self.host_fit(op, got, &mut locals, params, depth)?
                }
                Err(error) => self.host_recover(op, error)?,
            };
            if let Some(host) = self.host.as_mut()
                && crate::host::RECORDED_ONLY.contains(&op.name.as_str())
            {
                *host.recorded.entry(op.name.clone()).or_insert(0) += 1;
            }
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

    /// Runs an operation written with too many or too few operands, which the kit builds and the game runs:
    /// Native does both. Assumption: extra operands are not read, missing ones are 0.
    fn host_fit(
        &mut self,
        op: &Op,
        got: usize,
        locals: &mut BTreeMap<String, i64>,
        params: &[i64],
        depth: usize,
    ) -> Result<Option<bool>, SimError> {
        let mut last = SimError::BadArity { op: op.name.clone(), expected: "other", got };
        for count in (0..got).rev().chain(got + 1..=got + 3) {
            let mut fitted = op.clone();
            fitted.args.resize(count, Arg::Int(0));
            match self.exec_single(&fitted, locals, params, depth) {
                Err(error @ SimError::BadArity { .. }) => last = error,
                Ok(result) => {
                    if count > got
                        && let Some(host) = self.host.as_mut()
                    {
                        host.problem(format!("'{}' has {got} operands, {count} needed; the missing ones count as 0", op.name));
                    }
                    return Ok(result);
                }
                Err(error) => return self.host_recover(op, error),
            }
        }
        self.host_recover(op, last)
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
                        // Exact key first: `add_script` stores the bare name, but a host
                        // script put directly into `scripts` under a `script_`-prefixed key
                        // is found by that key; otherwise strip the usual `script_` prefix.
                        self.scripts
                            .get(s.as_str())
                            .or_else(|| self.scripts.get(bare))
                            .cloned()
                            .ok_or_else(|| SimError::UnknownScript(s.clone()))?
                    }
                    other => {
                        let id = self.read_val(locals, other);
                        // A loaded module numbers every table from 0, so only its script ids can answer.
                        let by_id = match &self.host {
                            Some(host) => host.script_names.get(&id).cloned(),
                            None => self
                                .named_ids
                                .iter()
                                .find(|(_, value)| **value == id)
                                .map(|(script_name, _)| script_name.clone()),
                        };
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
                if self.host.is_some() {
                    let called = match &op.args[0] {
                        Arg::Name(s) | Arg::Text(s) => s.clone(),
                        other => format!("script {}", self.read_val(locals, other)),
                    };
                    if let Some(host) = self.host.as_mut() {
                        if let Some(watch) = &host.watch {
                            watch.runs(&called);
                        }
                        host.context.push(called);
                    }
                }
                let ok = self.exec_script(&callee, &call_args, depth + 1)?;
                // left in place on an error, so the host still sees which record it came from
                if let Some(host) = self.host.as_mut() {
                    host.context.pop();
                }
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

            // === Item record readers & conditions (V06) ===
            // header_operations.py:638 (item_get_type), :1378-1400
            // (item_get_* stats), :1401-1404 (item_has_* conditions).
            // Record data is host-seeded (`Seed` / `ItemStats`); an unseeded
            // item reads zero stats (stored abundance 0 reads 100,
            // `header_items.py:266-270`), zero value/type and empty flags,
            // capabilities, modifier mask and faction list. Fixed-point
            // destinations (weight, horse_scale, shield_height) scale by the
            // current `fixed_point_multiplier` (kit scale "milli"); rules the
            // kit leaves open are marked "guess" at the arm.
            // header_operations.py:1378 (item_get_weight, <destination_fixed_point>,
            // <item_kind_no>): header_items.py:165-172 get_weight is 0.25 * field,
            // so the fixed-point result is quarters * multiplier / 4 (guess for
            // truncation at small multipliers; exact at x1000: 250 * quarters).
            "item_get_weight" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let quarters = self.item_stats_of(item).weight_quarters & 0xff;
                let val = ((quarters as i128) * (self.fixed_point_multiplier as i128) / 4) as i64;
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1379 (item_get_value, <destination>, <item_kind_no>):
            // host-seeded item value; an unseen/negative item reads 0.
            "item_get_value" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let val = self.item_values.get(&item).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:638 (item_get_type, <destination>, <item_id>):
            // returns the itp_type_* value; `item_types` is the host seed, with
            // the low byte of `item_flags` (the record's type byte) as fallback.
            "item_get_type" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let val = self.item_types.get(&item).copied().unwrap_or_else(|| {
                    self.item_flags.get(&item).copied().unwrap_or(0) & 0xff
                });
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1390/:1391 (item_get_shield_height /
            // item_get_horse_scale, <destination_fixed_point>, <item_kind_no>):
            // shared bits per header_items.py:216-226 (shield_height = shoot_speed,
            // horse_scale = weapon_length), both 10-bit. Guess: the fixed-point
            // destination scales the raw field by the current multiplier; whether
            // the engine stores the field in hundredths is a game experiment.
            "item_get_shield_height" | "item_get_horse_scale" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let st = self.item_stats_of(item);
                let raw = match name {
                    "item_get_shield_height" => st.shoot_speed & 0x3ff,
                    _ => st.weapon_length & 0x3ff,
                };
                let val = raw.wrapping_mul(self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1380-1389, :1392-1399, :1400 (item_get_* raw
            // stat readers, <destination>, <item_kind_no>): each reads its
            // unmasked field in ItemStats per header_items.py:137-273. Shared
            // bits: food_quality = head_armor (:260-261), accuracy = leg_armor
            // (:272-273), weapon_length :228-229, horse_maneuver = speed_rating
            // (:254-255), missile_speed = shoot_speed (:213-214), horse_speed =
            // shoot_speed (:251-252), horse_charge_damage = thrust_damage
            // (:257-258), abundance 0 reads 100 (:266-270; the kit getter does
            // this — the op applying the same default is a guess). Guess: the
            // damage readers split the 10-bit field into 8-bit damage and 2-bit
            // type (kit get_swing_damage masks all 10 bits, :241-249) because
            // the kit exposes separate `_damage_type` ops.
            "item_get_difficulty" | "item_get_head_armor" | "item_get_body_armor"
            | "item_get_leg_armor" | "item_get_hit_points" | "item_get_weapon_length"
            | "item_get_speed_rating" | "item_get_missile_speed" | "item_get_max_ammo"
            | "item_get_accuracy" | "item_get_horse_speed" | "item_get_horse_maneuver"
            | "item_get_food_quality" | "item_get_abundance" | "item_get_thrust_damage"
            | "item_get_thrust_damage_type" | "item_get_swing_damage"
            | "item_get_swing_damage_type" | "item_get_horse_charge_damage" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let st = self.item_stats_of(item);
                let val = match name {
                    "item_get_difficulty" => st.difficulty & 0xff,
                    "item_get_head_armor" | "item_get_food_quality" => st.head_armor & 0xff,
                    "item_get_body_armor" => st.body_armor & 0xff,
                    "item_get_leg_armor" | "item_get_accuracy" => st.leg_armor & 0xff,
                    "item_get_hit_points" => st.hit_points & 0xffff,
                    "item_get_weapon_length" => st.weapon_length & 0x3ff,
                    "item_get_speed_rating" | "item_get_horse_maneuver" => st.speed_rating & 0xff,
                    "item_get_missile_speed" | "item_get_horse_speed" => st.shoot_speed & 0x3ff,
                    "item_get_max_ammo" => st.max_ammo & 0xff,
                    "item_get_abundance" => {
                        let a = st.abundance & 0xff;
                        if a == 0 { 100 } else { a }
                    }
                    "item_get_thrust_damage" | "item_get_horse_charge_damage" => st.thrust_damage & 0xff,
                    "item_get_thrust_damage_type" => st.thrust_damage_type & 0x3,
                    "item_get_swing_damage" => st.swing_damage & 0xff,
                    "item_get_swing_damage_type" => st.swing_damage_type & 0x3,
                    _ => unreachable!("raw item stat arm list"),
                };
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1401-1404 (item_has_property, item_has_capability,
            // item_has_modifier, item_has_faction): condition ops, so `neg` and
            // `this_or_next` work through the normal condition path. Guess: a
            // combined property/capability mask is satisfied by any shared bit
            // (kit wording does not distinguish any vs all). `item_has_modifier`
            // takes the imod_* index (not the imodbit_* bit value) and tests
            // `1 << index` in modifier_bits; an index outside 0..64 fails.
            // `item_has_faction` tests membership in the item's sold_in list.
            "item_has_capability" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let capability = self.read_val(locals, &op.args[1]);
                let caps = self.item_capabilities.get(&item).copied().unwrap_or(0);
                Ok(Some((caps & capability) != 0))
            }
            "item_has_property" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let property = self.read_val(locals, &op.args[1]);
                let flags = self.item_flags_of(item);
                Ok(Some((flags & property) != 0))
            }
            "item_has_modifier" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let modifier = self.read_val(locals, &op.args[1]);
                let bits = self.item_modifier_bits.get(&item).copied().unwrap_or(0) as u64;
                let ok = (0..64).contains(&modifier) && (bits & (1u64 << modifier)) != 0;
                Ok(Some(ok))
            }
            "item_has_faction" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[0]);
                let faction = self.read_val(locals, &op.args[1]);
                let ok = self.item_factions.get(&item).is_some_and(|list| list.contains(&faction));
                Ok(Some(ok))
            }
            "scene_set_slot" => self.slot_set(SlotSpace::Scene, op, locals),
            "scene_get_slot" => self.slot_get(SlotSpace::Scene, op, locals),
            // header_operations.py:268 (scene_slot_eq), :281 (scene_slot_ge)
            "scene_slot_eq" => self.slot_eq(SlotSpace::Scene, op, locals),
            "scene_slot_ge" => self.slot_ge(SlotSpace::Scene, op, locals),
            // header_operations.py:249/:262/:275/:288 (scene_prop_*_slot):
            // scene-prop instance slot space (entity is a prop-instance handle).
            "scene_prop_set_slot" => self.slot_set(SlotSpace::SceneProp, op, locals),
            "scene_prop_get_slot" => self.slot_get(SlotSpace::SceneProp, op, locals),
            "scene_prop_slot_eq" => self.slot_eq(SlotSpace::SceneProp, op, locals),
            "scene_prop_slot_ge" => self.slot_ge(SlotSpace::SceneProp, op, locals),
            // header_operations.py:541 (scene_set_day_time, <value>): hours
            // 0-23 intended for ti_before_mission_start triggers; recorded
            // literally in `scene_day_time` (out-of-range values are stored as
            // written — engine validation/open-scene effect not evidenced, guess).
            "scene_set_day_time" => {
                require_arity(op, 1)?;
                self.scene_day_time = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:927 (scene_allows_mounted_units): condition,
            // true when the current scene exists and its `sf_*` flags lack
            // `sf_no_horses` (header_scenes.py:18 "#Horses are not avaible");
            // an unseeded scene reads flags 0 -> allowed, no current scene ->
            // false (guess).
            "scene_allows_mounted_units" => {
                require_arity(op, 0)?;
                let allowed = self.current_scene.is_some_and(|scn| {
                    self.scene_flags.get(&scn).copied().unwrap_or(0) & SF_NO_HORSES == 0
                });
                Ok(Some(allowed))
            }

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
            // === V05 string stores (header_operations.py:1312-1324, 1406-1408) ===
            // header_operations.py:1312 (str_store_date, <string_register>,
            // <number_of_hours_to_add_to_the_current_date>): the campaign clock
            // (`Vm::current_hours`) plus the hour offset, formatted by the
            // Native calendar rule (guess for the exact text; see `sim_date_text`).
            "str_store_date" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let add_hours = self.read_val(locals, &op.args[1]);
                self.strings[dst] = sim_date_text(self.current_hours, add_hours);
                Ok(None)
            }
            // header_operations.py:1313-1317 (str_store_*_name_link, <string_register>,
            // <id>): clickable name stores. The kit says "clickable link" but not
            // the markup format, so the register gets the same plain display name
            // its non-link sibling would store (guess) and the link target is
            // recorded in `Vm::string_links`. Unseeded ids read empty.
            "str_store_troop_name_link" | "str_store_party_name_link"
            | "str_store_faction_name_link" | "str_store_quest_name_link"
            | "str_store_info_page_name_link" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let id = self.read_val(locals, &op.args[1]);
                let (kind, text) = match name {
                    "str_store_troop_name_link" => {
                        ("troop", self.troop_names.get(&id).cloned().unwrap_or_default())
                    }
                    "str_store_party_name_link" => {
                        ("party", self.party_names.get(&id).cloned().unwrap_or_default())
                    }
                    "str_store_faction_name_link" => {
                        ("faction", self.faction_names.get(&id).cloned().unwrap_or_default())
                    }
                    "str_store_quest_name_link" => {
                        ("quest", self.quest_names.get(&id).cloned().unwrap_or_default())
                    }
                    _ => ("info_page", self.info_page_names.get(&id).cloned().unwrap_or_default()),
                };
                self.strings[dst] = text.clone();
                self.string_links.push(NameLinkRecord { string_register: dst, kind, target_id: id, name: text });
                Ok(None)
            }
            // header_operations.py:1319 (str_store_player_username, <string_register>,
            // <player_id>): host-seeded per-player username; unseeded reads empty.
            "str_store_player_username" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let player = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.player_usernames.get(&player).cloned().unwrap_or_default();
                Ok(None)
            }
            // header_operations.py:1320-1322 (str_store_server_password/_name/
            // _welcome_message, <string_register>): host-seeded server strings;
            // empty until seeded (the kit notes they are multiplayer-server data).
            "str_store_server_password" => {
                require_arity(op, 1)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[dst] = self.server_password.clone();
                Ok(None)
            }
            "str_store_server_name" => {
                require_arity(op, 1)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[dst] = self.server_name.clone();
                Ok(None)
            }
            "str_store_welcome_message" => {
                require_arity(op, 1)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[dst] = self.welcome_message.clone();
                Ok(None)
            }
            // header_operations.py:1324 (str_encode_url, <string_register>):
            // in-place percent-encoding of the register (the meaning is low
            // confidence, `d`/`~`, but the persistent-world mods store a value
            // into s3, call this on s3 and embed `{s3}` in the URL template:
            // mods/10-persistent-kingdoms/module_scripts.py:4817-4819).
            // Guess: RFC 3986 unreserved bytes pass, all other UTF-8 bytes
            // become uppercase %XX.
            "str_encode_url" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[sreg] = encode_url_component(&self.strings[sreg]);
                Ok(None)
            }
            // header_operations.py:1406 (str_store_player_face_keys, <string_no>,
            // <player_id>) and :1408 (str_store_troop_face_keys, <string_no>,
            // <troop_no>, [<alt>]): face keys are already stored as strings by
            // `troop_set_face_keys` / `Vm::profile_face_keys`; copy them out.
            // `alt` non-zero selects the second pair; Native calls the 2-arg form
            // (module_scripts.py:50730).
            "str_store_player_face_keys" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let player = self.read_val(locals, &op.args[1]);
                let text = self.player_face_key(player).to_owned();
                self.strings[dst] = text;
                Ok(None)
            }
            "str_store_troop_face_keys" => {
                require_arity_range(op, 2, 3)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let troop = self.read_val(locals, &op.args[1]);
                let alt = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let text = self.troop_state(troop).face_keys[usize::from(alt)].clone();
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
            // === V07 faction record ops (header_operations.py:469, 544-546) ===
            // `faction_get_color` (:546, <color>, <faction_id>) is classified
            // property_get by ops.json, so the first operand is the destination;
            // colors are opaque engine words (e.g. 0xFF0000 at
            // module_dialogs.py:1746) recorded literally (unseen faction reads 0).
            // `faction_set_name` (:544) has meaning note `~` (inferred from the
            // name): it stores the display text read by str_store_faction_name /
            // _name_link, resolving the string operand like `troop_set_name`.
            // `faction_set_color` (:545) has meaning note `~`; stores the literal.
            // `faction_set_note_available` (:469) stores value != 0 (1 = available).
            "faction_get_color" => {
                require_arity(op, 2)?;
                let fac = self.read_val(locals, &op.args[1]);
                let value = self.faction_colors.get(&fac).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], value, name)?;
                Ok(None)
            }
            "faction_set_color" => {
                require_arity(op, 2)?;
                let fac = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.faction_colors.insert(fac, value);
                Ok(None)
            }
            "faction_set_name" => {
                require_arity(op, 2)?;
                let fac = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.faction_names.insert(fac, text);
                Ok(None)
            }
            "faction_set_note_available" => {
                require_arity(op, 2)?;
                let fac = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]) != 0;
                self.faction_note_available.insert(fac, value);
                Ok(None)
            }
            // header_operations.py:613 (troop_add_item, <troop_id>, <item_id>, [modifier]):
            // a single item copy in the first free backpack slot (V03 inventory model;
            // the old flat list is now the `troop_items` mirror of that inventory).
            "troop_add_item" => {
                require_arity_range(op, 2, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let modifier = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.troop_inventory_add(trp, item, modifier, 1, 1);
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
            // === V07 quest record ops (header_operations.py:245-288, 471) ===
            // quest_*_slot use the Quest slot space (entity = quest id, unseen
            // slot reads 0, same rules as the other slot spaces); the `~` note
            // on meaning confidence does not apply here (all high-confidence).
            "quest_set_slot" => self.slot_set(SlotSpace::Quest, op, locals),
            "quest_get_slot" => self.slot_get(SlotSpace::Quest, op, locals),
            // header_operations.py:271 (quest_slot_eq), :284 (quest_slot_ge)
            "quest_slot_eq" => self.slot_eq(SlotSpace::Quest, op, locals),
            "quest_slot_ge" => self.slot_ge(SlotSpace::Quest, op, locals),
            // header_operations.py:471 (quest_set_note_available, <quest_id>,
            // <value>), #1 = available, 0 = not available: recorded per quest
            // as value != 0 (default false, like the party/troop note flags).
            "quest_set_note_available" => {
                require_arity(op, 2)?;
                let qst = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]) != 0;
                self.quest_note_available.insert(qst, value);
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
                if n > 0
                    && let Some(list) = self.party_member_stacks.get_mut(&pty)
                    && let Some(s) = list.iter_mut().find(|s| s.troop == troop)
                {
                    // Saturating: a plain `+` panicked in debug builds and
                    // wrapped in release near i64::MAX (the `.min(count)`
                    // still caps the result at the stack size).
                    s.wounded = s.wounded.saturating_add(n).min(s.count);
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
            // kit meaning (`kit-meta/aciklama/ops.json`): companions are the
            // party's regular member stacks of that troop type (heroes and
            // ordinary troops alike; mods count cattle and sergeants with it).
            "party_count_companions_of_type" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let troop = self.read_val(locals, &op.args[2]);
                let v = self.roster_count_of(false, pty, troop);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_companions" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.roster_total(false, pty);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_companion_stacks" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self
                    .party_member_stacks
                    .get(&pty)
                    .map_or(0, |list| list.len() as i64);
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

            // === Party state, templates, attachments & battles (V02) ===
            // Kit signatures and comments are cited at each arm's
            // header_operations.py line. Recorded state only: nothing is
            // simulated over time (AI, battles, XP, upgrades and templates are
            // literal values / dispatch records). Defaults follow the kit where
            // stated (helpfulness 100, `header_operations.py:692`; template 0 =
            // pt_none, `module_parties.py:15`) and otherwise read neutral
            // (0/empty/-1). Explicitly inferred choices are marked "guess".
            // header_operations.py:643 (party_set_flags, <party_id>, <flag>, <clear_or_set>)
            // Native passes 1 to set and 0 to clear (:22738 vs :22103).
            "party_set_flags" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let flag = self.read_val(locals, &op.args[1]);
                let set = self.read_val(locals, &op.args[2]) != 0;
                let st = self.party_state_mut(pty);
                if set {
                    st.flags |= flag;
                } else {
                    st.flags &= !flag;
                }
                Ok(None)
            }
            // header_operations.py:644 (party_set_marshal, <party_id>, <value>)
            "party_set_marshall" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).marshall = v;
                Ok(None)
            }
            // header_operations.py:645 (party_set_extra_text, <party_id>, <string>);
            // Native passes string registers, quick strings and string ids
            // (:20705, :22095).
            "party_set_extra_text" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.party_state_mut(pty).extra_text = text;
                Ok(None)
            }
            // header_operations.py:646/:647/:690 (party_set_aggressiveness/courage/
            // bandit_attraction, <party_id>, <number>): recorded literally, not
            // clamped (the bandit comment names 0..100 but does not say clamp;
            // the morale comment below does).
            "party_set_aggressiveness" | "party_set_courage" | "party_set_bandit_attraction" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let st = self.party_state_mut(pty);
                match name {
                    "party_set_aggressiveness" => st.aggressiveness = v,
                    "party_set_courage" => st.courage = v,
                    _ => st.bandit_attraction = v,
                }
                Ok(None)
            }
            // 2-arg party property getters: (destination, party_id) reading the
            // recorded state (template / terrain / cur_town / battle opponent /
            // morale / helpfulness / icon). Unseen parties read the defaults
            // documented on `PartyState`.
            "party_get_current_terrain" | "party_get_template_id" | "party_get_cur_town"
            | "party_get_battle_opponent" | "party_get_morale" | "party_get_helpfulness"
            | "party_get_icon" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let st = self.party_state(pty);
                let v = match name {
                    "party_get_current_terrain" => st.current_terrain,
                    "party_get_template_id" => st.template_id,
                    "party_get_cur_town" => st.cur_town,
                    "party_get_battle_opponent" => st.battle_opponent,
                    "party_get_morale" => st.morale,
                    "party_get_helpfulness" => st.helpfulness,
                    _ => st.icon,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:666 (party_set_faction, <party_id>, <faction_id>)
            "party_set_faction" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let faction = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).faction = faction;
                Ok(None)
            }
            // header_operations.py:667 (party_relocate_near_party,<party_id>,
            // <target_party_id>,<value_spawn_radius>): the radius distribution
            // is engine-owned and has no kit evidence, so the deterministic
            // default places the party on the target's recorded position and
            // records the call (guess; radius 0 is the exact native pattern at
            // module_simple_triggers.py:94).
            "party_relocate_near_party" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let target = self.read_val(locals, &op.args[1]);
                let radius = self.read_val(locals, &op.args[2]);
                let pos = self.party_position(target);
                self.set_party_position(pty, pos);
                self.party_relocate_calls.push((pty, target, radius));
                Ok(None)
            }
            // header_operations.py:663-664 (party_remove_members_wounded_first,
            // <party_id>, <troop_id>, <number>): stores number removed to reg0;
            // wounded members leave first (name, anlam note `~`).
            "party_remove_members_wounded_first" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let troop = self.read_val(locals, &op.args[1]);
                let number = self.read_val(locals, &op.args[2]);
                let removed = self.roster_remove_wounded_first(pty, troop, number);
                self.regs[0] = removed;
                Ok(None)
            }
            // header_operations.py:680-681 (party_get_free_companions_capacity /
            // party_get_free_prisoners_capacity, <destination>, <party_id>):
            // host-seeded capacity minus the recorded roster total, floored at
            // 0. The engine's leadership/charisma formula is not in the kit, so
            // this deterministic capacity rule is a sim default (guess).
            "party_get_free_companions_capacity" | "party_get_free_prisoners_capacity" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let companions = name == "party_get_free_companions_capacity";
                let v = self.party_free_capacity(pty, companions);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:689 (party_ignore_player, <party_id>,
            // <duration_in_hours>): no getter op exists; recorded as a convenience
            // timestamp current_hours + duration (guess, never consulted for AI).
            "party_ignore_player" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let hours = self.read_val(locals, &op.args[1]);
                let until = self.current_hours.wrapping_add(hours);
                self.party_state_mut(pty).ignore_player_until_hours = until;
                Ok(None)
            }
            // header_operations.py:692-693 (party_set_helpfulness /
            // party_set_ignore_with_player_party, <party_id>, <number>)
            "party_set_helpfulness" | "party_set_ignore_with_player_party" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let st = self.party_state_mut(pty);
                if name == "party_set_helpfulness" {
                    st.helpfulness = v;
                } else {
                    st.ignore_with_player_party = v;
                }
                Ok(None)
            }
            // header_operations.py:694 (party_get_ignore_with_player_party, <party_id>):
            // single argument, no destination parameter. The anlam note infers the
            // result arrives in reg0 (like party_remove_members_wounded_first's
            // documented reg0 channel); writing reg0 is a guess.
            "party_get_ignore_with_player_party" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                self.regs[0] = self.party_state(pty).ignore_with_player_party;
                Ok(None)
            }
            // header_operations.py:701/:704 (party_stack_get_troop_dna /
            // party_prisoner_stack_get_troop_dna): troop DNA is special engine
            // stack data the kit does not define (aciklama low confidence, note
            // `~`); deterministic default 0 for every stack, existing or not.
            "party_stack_get_troop_dna" | "party_prisoner_stack_get_troop_dna" => {
                require_arity(op, 3)?;
                let _pty = self.read_val(locals, &op.args[1]);
                let _stack_no = self.read_val(locals, &op.args[2]);
                self.write_val(locals, &op.args[0], 0, name)?;
                Ok(None)
            }
            // header_operations.py:706 (party_attach_to_party, <party_id>,
            // <party_id to attach to>)
            "party_attach_to_party" => {
                require_arity(op, 2)?;
                let child = self.read_val(locals, &op.args[0]);
                let host = self.read_val(locals, &op.args[1]);
                self.attach_party(child, host);
                Ok(None)
            }
            // header_operations.py:707 (party_detach, <party_id>)
            "party_detach" => {
                require_arity(op, 1)?;
                let child = self.read_val(locals, &op.args[0]);
                self.detach_party(child);
                Ok(None)
            }
            // header_operations.py:708 (party_collect_attachments_to_party,
            // <party_id>, <destination party_id>): re-attaches the first party's
            // directly attached children to the destination in their recorded
            // order (name/anlam reading; exact group flattening is unstated).
            "party_collect_attachments_to_party" => {
                require_arity(op, 2)?;
                let from = self.read_val(locals, &op.args[0]);
                let dest = self.read_val(locals, &op.args[1]);
                if from != dest {
                    let children = self.party_attachments.remove(&from).unwrap_or_default();
                    for child in children {
                        self.attach_party(child, dest);
                    }
                }
                Ok(None)
            }
            // header_operations.py:709 (party_quick_attach_to_current_battle,
            // <party_id>, <side (0:players side, 1:enemy side)>): records the
            // side; how the engine picks/link the battle is not in the kit, so
            // the opponent fields are left untouched (guess).
            "party_quick_attach_to_current_battle" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let side = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).battle_side = Some(side);
                Ok(None)
            }
            // header_operations.py:713/:90 (party_leave_cur_battle / party_end_battle):
            // both clear the party's battle record and its reciprocal pair link
            // (sim pair model; multi-party battle groups are not modeled).
            "party_leave_cur_battle" | "party_end_battle" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                self.clear_battle_pair(pty);
                Ok(None)
            }
            // header_operations.py:714 (party_set_next_battle_simulation_time,
            // <party_id>, <next_simulation_time_in_hours>): recorded literally
            // (Native passes -1, module_game_menus.py:5077).
            "party_set_next_battle_simulation_time" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let hours = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).next_battle_simulation_time = hours;
                Ok(None)
            }
            // header_operations.py:470 (party_set_note_available, <party_id>,
            // <value>), #1 = available, 0 = not available. Any non-zero value
            // records available, like a boolean operand in Native.
            "party_set_note_available" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).note_available = v != 0;
                Ok(None)
            }
            // header_operations.py:716 (party_set_name, <party_id>, <string_no>):
            // the operand is a string register / quick string / string id in
            // Native (:40, module_game_menus.py:10850); stored in the same
            // `party_names` map `str_store_party_name` reads.
            "party_set_name" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.party_names.insert(pty, text);
                Ok(None)
            }
            // header_operations.py:718 (party_add_xp_to_stack, <party_id>,
            // <stack_no>, <xp_amount>): recorded per existing member stack
            // (index key like the stack getters); an absent stack is a no-op.
            // The function name is the only evidence for the effect (`~`).
            "party_add_xp_to_stack" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let stack_no = self.read_val(locals, &op.args[1]);
                let xp = self.read_val(locals, &op.args[2]);
                if self.roster_stack(false, pty, stack_no).is_some() {
                    let entry = self.party_state_mut(pty).stack_xp.entry(stack_no).or_insert(0);
                    *entry = entry.wrapping_add(xp);
                }
                Ok(None)
            }
            // header_operations.py:721 (party_set_morale, <party_id>, <value>),
            // #value is clamped to range [0...100].
            "party_set_morale" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]).clamp(0, 100);
                self.party_state_mut(pty).morale = v;
                Ok(None)
            }
            // header_operations.py:723-725 (party_upgrade_with_xp / party_add_xp):
            // XP totals are recorded; upgrade_path (0 random, 1 first, 2 second)
            // and the per-stack upgrade rules are troop data the sim has no
            // table for, so the call is recorded and no stack is rewritten.
            "party_upgrade_with_xp" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let xp = self.read_val(locals, &op.args[1]);
                let path = self.read_val(locals, &op.args[2]);
                let st = self.party_state_mut(pty);
                st.xp = st.xp.wrapping_add(xp);
                self.party_upgrade_calls.push((pty, xp, path));
                Ok(None)
            }
            "party_add_xp" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let xp = self.read_val(locals, &op.args[1]);
                let st = self.party_state_mut(pty);
                st.xp = st.xp.wrapping_add(xp);
                Ok(None)
            }
            // header_operations.py:727 (party_add_template, <party_id>,
            // <party_template_id>, [reverse_prisoner_status]): template stack
            // tables are not carried by the sim, so the dispatch is recorded
            // with the optional flag defaulted to 0 and the roster is unchanged
            // (reversing prisoner status is unstated in the kit).
            "party_add_template" => {
                require_arity_range(op, 2, 3)?;
                let pty = self.read_val(locals, &op.args[0]);
                let template = self.read_val(locals, &op.args[1]);
                let reverse = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.party_template_adds.push((pty, template, reverse));
                self.host_add_template(pty, template);
                Ok(None)
            }
            // header_operations.py:729-730 (party_set_icon / party_set_banner_icon,
            // <party_id>, <map_icon_id>): both set the one map icon
            // `party_get_icon` reads (native Warband has no separate banner
            // getter; WSE2's party_get_banner_icon is not in this op set).
            "party_set_icon" | "party_set_banner_icon" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let icon = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).icon = icon;
                Ok(None)
            }
            // header_operations.py:731-732 (party_add_particle_system /
            // party_clear_particle_systems): recorded effect list; nothing is
            // rendered. Native adds two fire/smoke systems back to back
            // (module_simple_triggers.py:3921-3922).
            "party_add_particle_system" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[0]);
                let psys = self.read_val(locals, &op.args[1]);
                self.party_state_mut(pty).particle_systems.push(psys);
                Ok(None)
            }
            "party_clear_particle_systems" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                self.party_state_mut(pty).particle_systems.clear();
                Ok(None)
            }
            // header_operations.py:736 (party_set_extra_icon, <party_id>,
            // <map_icon_id>, <up_down_distance_fixed_point>,
            // <up_down_frequency_fixed_point>, <rotate_frequency_fixed_point>,
            // <fade_in_out_frequency_fixed_point>): low-confidence meaning (`d`,
            // `~`); all six values are recorded verbatim (guess).
            "party_set_extra_icon" => {
                require_arity(op, 6)?;
                let pty = self.read_val(locals, &op.args[0]);
                let icon = PartyExtraIcon {
                    map_icon_id: self.read_val(locals, &op.args[1]),
                    up_down_distance_fp: self.read_val(locals, &op.args[2]),
                    up_down_frequency_fp: self.read_val(locals, &op.args[3]),
                    rotate_frequency_fp: self.read_val(locals, &op.args[4]),
                    fade_in_out_frequency_fp: self.read_val(locals, &op.args[5]),
                };
                self.party_state_mut(pty).extra_icon = Some(icon);
                Ok(None)
            }
            // header_operations.py:738 (party_get_skill_level, <destination>,
            // <party_id>, <skill_no>): host-seeded per-party skill map; an
            // unseen party/skill reads 0.
            "party_get_skill_level" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let skill = self.read_val(locals, &op.args[2]);
                let v = self.party_state(pty).skills.get(&skill).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:745-747 (party_get_attached_to /
            // party_get_num_attached_parties / party_get_attached_party_with_rank):
            // unattached reads -1 (Native checks `lt < 0` after the getter,
            // module_simple_triggers.py:1764-1765); an out-of-range rank reads
            // -1 (guess, the same "no party" sentinel).
            "party_get_attached_to" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_attached_to.get(&pty).copied().unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_num_attached_parties" => {
                require_arity(op, 2)?;
                let pty = self.read_val(locals, &op.args[1]);
                let v = self.party_attachments.get(&pty).map_or(0, |l| l.len() as i64);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "party_get_attached_party_with_rank" => {
                require_arity(op, 3)?;
                let pty = self.read_val(locals, &op.args[1]);
                let rank = self.read_val(locals, &op.args[2]);
                let v = usize::try_from(rank)
                    .ok()
                    .and_then(|idx| self.party_attachments.get(&pty).and_then(|l| l.get(idx).copied()))
                    .unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:243/:256/:269/:282 (party_template slot
            // family): the same slot store as the six entity spaces, in its own
            // `SlotSpace::PartyTemplate`.
            "party_template_set_slot" => self.slot_set(SlotSpace::PartyTemplate, op, locals),
            "party_template_get_slot" => self.slot_get(SlotSpace::PartyTemplate, op, locals),
            "party_template_slot_eq" => self.slot_eq(SlotSpace::PartyTemplate, op, locals),
            "party_template_slot_ge" => self.slot_ge(SlotSpace::PartyTemplate, op, locals),
            // header_operations.py:85-86 (party_can_join / party_can_join_as_prisoner,
            // no arguments): the kit gives no condition detail and Native calls
            // them in dialogue context; the sim has no conversation context, so
            // the deterministic default checks whether p_main_party (id 0,
            // `Vm::new`) has room for one more member / prisoner (guess).
            "party_can_join" => {
                require_arity(op, 0)?;
                Ok(Some(self.party_free_capacity(0, true) >= 1))
            }
            "party_can_join_as_prisoner" => {
                require_arity(op, 0)?;
                Ok(Some(self.party_free_capacity(0, false) >= 1))
            }
            // header_operations.py:89 (party_can_join_party, <joiner_party_id>,
            // <host_party_id>, [flip_prisoners]): the aciklama is empty, so the
            // condition is a documented sim default (guess): the host's free
            // companion capacity must cover the joiner's member total and its
            // free prisoner capacity the joiner's prisoner total; a non-zero
            // flip_prisoners swaps the two totals.
            "party_can_join_party" => {
                require_arity_range(op, 2, 3)?;
                let joiner = self.read_val(locals, &op.args[0]);
                let host = self.read_val(locals, &op.args[1]);
                let flip = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let members = self.roster_total(false, joiner);
                let prisoners = self.roster_total(true, joiner);
                let (need_members, need_prisoners) = if flip { (prisoners, members) } else { (members, prisoners) };
                let ok = self.party_free_capacity(host, true) >= need_members
                    && self.party_free_capacity(host, false) >= need_prisoners;
                Ok(Some(ok))
            }
            // header_operations.py:92-94 (party_is_in_town / party_is_in_any_town /
            // party_is_active): recorded host truth — cur_town >= 0 for "in a
            // town" and membership in `Vm::parties` for "active".
            "party_is_in_town" => {
                require_arity(op, 2)?;
                let p1 = self.read_val(locals, &op.args[0]);
                let town = self.read_val(locals, &op.args[1]);
                let cur = self.party_state(p1).cur_town;
                Ok(Some(cur >= 0 && cur == town))
            }
            "party_is_in_any_town" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                Ok(Some(self.party_state(pty).cur_town >= 0))
            }
            "party_is_active" => {
                require_arity(op, 1)?;
                let pty = self.read_val(locals, &op.args[0]);
                Ok(Some(self.parties.contains(&pty)))
            }
            // header_operations.py:517-518 (party_join / party_join_as_prisoner,
            // no arguments): anlam confidence low (`d`, `~`) — the ops act on
            // the engine's current encounter context (Native calls `party_join`
            // inside a dialog action, module_dialogs.py:23218). The sim has no
            // encounter context, so the dispatch is recorded and nothing else
            // changes (guess).
            "party_join" => {
                require_arity(op, 0)?;
                self.party_join_calls.push(false);
                Ok(None)
            }
            "party_join_as_prisoner" => {
                require_arity(op, 0)?;
                self.party_join_calls.push(true);
                Ok(None)
            }

            // === Troop state, inventory & traits (V03) ===
            // Signatures/comments are cited per arm (`header_operations.py:96-99`,
            // `:468`, `:519-520`, `:586-635`, `:1409`). Recorded state only: the sim
            // carries no item-type/price/equipment-choice tables (V06), so rules
            // that depend on them are dispatch records or deterministic defaults
            // marked "guess" at the arm.
            // header_operations.py:621 (troop_add_items, <troop_id>, <item_id>, <number>),
            // anlam note `~`: one new stack in the first free backpack slot with
            // amount = max_amount = number (guess; Native's add_items fills the
            // loot pool `module_scripts.py:21657` and the backpack range slots are
            // the stock area `module_game_menus.py:7691`). number <= 0 or a full
            // backpack changes nothing.
            "troop_add_items" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let number = self.read_val(locals, &op.args[2]);
                if number > 0 {
                    self.troop_inventory_add(trp, item, 0, number, number);
                }
                Ok(None)
            }
            // header_operations.py:598 (troop_add_merchandise, <troop_id>,
            // <item_type_id>, <value>), anlam note `~`: the item type probability
            // table and stock synthesis are engine-owned host data the sim has no
            // table for, so the dispatch is recorded and the inventory is left
            // unchanged (guess, like party_add_template).
            "troop_add_merchandise" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item_type = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.troop_merchandise_adds.push((trp, item_type, value));
                Ok(None)
            }
            // header_operations.py:599 (troop_add_merchandise_with_faction,
            // <troop_id>, <faction_id>, <item_type_id>, <value>): the comment says
            // faction_id checks eligibility; that table is host data, so the
            // dispatch is recorded as written (guess).
            "troop_add_merchandise_with_faction" => {
                require_arity(op, 4)?;
                let trp = self.read_val(locals, &op.args[0]);
                let faction = self.read_val(locals, &op.args[1]);
                let item_type = self.read_val(locals, &op.args[2]);
                let value = self.read_val(locals, &op.args[3]);
                self.troop_merchandise_faction_adds.push((trp, faction, item_type, value));
                Ok(None)
            }
            // header_operations.py:610 (troop_add_proficiency_points, <troop_id>,
            // <value>), anlam note `~`: the pool add is recorded; how points are
            // spent is not in the kit (guess).
            "troop_add_proficiency_points" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let st = self.troop_state_mut(trp);
                st.proficiency_points = st.proficiency_points.wrapping_add(value);
                Ok(None)
            }
            // header_operations.py:615 (troop_clear_inventory, <troop_id>): empties
            // every inventory slot (equipment and backpack).
            "troop_clear_inventory" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                if let Some(st) = self.troop_states.get_mut(&trp) {
                    st.inventory.clear();
                }
                self.sync_troop_items(trp);
                Ok(None)
            }
            // header_operations.py:596 (troop_ensure_inventory_space, <troop_id>,
            // <value>), anlam note `~`: literal "at least value free slots" reading
            // (guess): if the free slot count is below value, the capacity grows to
            // occupied + value. The dispatch is recorded either way.
            "troop_ensure_inventory_space" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_ensure_inventory_space_calls.push((trp, value));
                let capacity = self
                    .troop_states
                    .get(&trp)
                    .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
                let used = self
                    .troop_states
                    .get(&trp)
                    .map_or(0, |s| s.inventory.values().filter(|slot| slot.item >= 0).count() as i64);
                let needed = used.saturating_add(value.max(0));
                if needed > capacity {
                    self.troop_state_mut(trp).inventory_capacity = needed;
                }
                Ok(None)
            }
            // header_operations.py:616 (troop_equip_items, <troop_id>),
            // "#equips the items in the inventory automatically": picking the best
            // items needs the item-type table (V06), so the dispatch is recorded
            // and no slot moves (guess, like party_upgrade_with_xp).
            "troop_equip_items" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                self.troop_equip_calls.push(trp);
                Ok(None)
            }
            // header_operations.py:600/:601/:592/:1515/:1516/:1517 (troop_get_xp,
            // troop_get_class, troop_get_type, troop_set_class, troop_set_type, and
            // the class/type/gender getters): plain recorded per-troop scalars.
            "troop_set_class" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).class = value;
                Ok(None)
            }
            "troop_set_type" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).gender = value;
                Ok(None)
            }
            "troop_get_xp" | "troop_get_class" | "troop_get_type" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[1]);
                let v = self.troop_states.get(&trp).map_or(0, |s| match name {
                    "troop_get_xp" => s.xp,
                    "troop_get_class" => s.class,
                    _ => s.gender,
                });
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:635 (troop_get_upgrade_troop, <destination>,
            // <troop_id>, <upgrade_path>): 0 = first node, 1 = second node; any
            // missing/unseeded node or other path reads -1 ("returns -1 if not
            // available"; the tree table is host-seeded from Seed).
            "troop_get_upgrade_troop" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[1]);
                let path = self.read_val(locals, &op.args[2]);
                let v = if path == 0 || path == 1 {
                    self.troop_upgrades.get(&(trp, path)).copied().unwrap_or(-1)
                } else {
                    -1
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:626-630 (troop_get_inventory_capacity, slot
            // item/modifier getters, set item/modifier):
            //   - empty/out-of-range slot reads -1 (item: Native checks
            //     `ge item_id 0`, `module_scripts.py:15018`), modifier 0
            //     (`imod_plain = 0`, `header_item_modifiers.py:1`);
            //   - setting a slot to a negative value clears it (Native passes -1,
            //     `module_game_menus.py:7895`); writing a different item id resets
            //     modifier/amount to 0/1/1; writing the same id keeps them (guess);
            //   - out-of-range slot numbers are ignored (no slot exists there).
            "troop_get_inventory_capacity" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[1]);
                let v = self
                    .troop_states
                    .get(&trp)
                    .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "troop_get_inventory_slot" | "troop_get_inventory_slot_modifier"
            | "troop_inventory_slot_get_item_amount"
            | "troop_inventory_slot_get_item_max_amount" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[1]);
                let slot_no = self.read_val(locals, &op.args[2]);
                let v = self.troop_slot(trp, slot_no).map_or_else(
                    || if name == "troop_get_inventory_slot" { -1 } else { 0 },
                    |slot| match name {
                        "troop_get_inventory_slot" => slot.item,
                        "troop_get_inventory_slot_modifier" => slot.modifier,
                        "troop_inventory_slot_get_item_amount" => slot.amount,
                        _ => slot.max_amount,
                    },
                );
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "troop_set_inventory_slot" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let slot_no = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.troop_set_inventory_slot(trp, slot_no, value);
                Ok(None)
            }
            "troop_set_inventory_slot_modifier" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let slot_no = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                let capacity = self
                    .troop_states
                    .get(&trp)
                    .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
                if slot_no >= 0 && slot_no < capacity {
                    let mut changed = false;
                    if let Some(st) = self.troop_states.get_mut(&trp)
                        && let Some(slot) = st.inventory.get_mut(&slot_no)
                            && slot.item >= 0 {
                                slot.modifier = value;
                                changed = true;
                            }
                    if changed {
                        self.sync_troop_items(trp);
                    }
                }
                Ok(None)
            }
            // header_operations.py:617/:534 (troop_inventory_slot_set_item_amount,
            // <troop_id>, <inventory_slot_no>, <value>), anlam note `~`: sets the
            // stack amount of an occupied slot, floored at 0 (guess; Native
            // decrements food stacks down to 0 while keeping the item,
            // `module_scripts.py:30922-30924`, `45395-45399`). Empty/out-of-range
            // slots are ignored.
            "troop_inventory_slot_set_item_amount" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let slot_no = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                let capacity = self
                    .troop_states
                    .get(&trp)
                    .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
                if slot_no >= 0 && slot_no < capacity
                    && let Some(st) = self.troop_states.get_mut(&trp)
                        && let Some(slot) = st.inventory.get_mut(&slot_no)
                            && slot.item >= 0 {
                                slot.amount = value.max(0);
                            }
                Ok(None)
            }
            // header_operations.py:96 (troop_has_item_equipped, <troop_id>,
            // <item_id>), condition: true when an occupied equipment slot
            // (0..TROOP_EQUIPMENT_SLOTS = ek_item_0..ek_food, header_items.py:110-124)
            // holds the item. Whether ek_food counts as "equipped" and how Native
            // treats a hero's backpack is not evidenced (guess); backpack items
            // are never reported equipped here.
            "troop_has_item_equipped" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let equipped = self.troop_states.get(&trp).is_some_and(|st| {
                    st.inventory.iter().any(|(slot_no, slot)| {
                        *slot_no < TROOP_EQUIPMENT_SLOTS && slot.item >= 0 && slot.item == item
                    })
                });
                Ok(Some(equipped))
            }
            // header_operations.py:97-99 / :593-594 (troop_is_mounted,
            // troop_is_guarantee_ranged, troop_is_guarantee_horse, troop_is_wounded),
            // conditions:
            //   - the three trait conditions test the kit `tf_*` record bits
            //     (`header_troops.py:19,29,27`) on host-seeded flags (0 unseeded);
            //   - troop_is_wounded is "only for heroes!" (`header_operations.py:594`):
            //     true only for a hero (`hero_troops`) whose recorded health is <= 0
            //     (Native wounds with troop_set_health 0, `module_scripts.py:20188`;
            //     any positive health reads fit, guess).
            "troop_is_mounted" | "troop_is_guarantee_ranged" | "troop_is_guarantee_horse" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                let flags = self.troop_states.get(&trp).map_or(0, |s| s.flags);
                let mask = match name {
                    "troop_is_mounted" => TF_MOUNTED,
                    "troop_is_guarantee_ranged" => TF_GUARANTEE_RANGED,
                    _ => TF_GUARANTEE_HORSE,
                };
                Ok(Some(flags & mask != 0))
            }
            "troop_is_wounded" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                let hero = self.hero_troops.contains(&trp);
                let health = self.troop_states.get(&trp).map_or(100, |s| s.health);
                Ok(Some(hero && health <= 0))
            }
            // header_operations.py:519-520 (troop_join / troop_join_as_prisoner,
            // <troop_id>), anlam note `~`: singleplayer has one receiving side, so
            // the deterministic default adds one head of the troop to p_main_party
            // (party id 0, `Vm::new`) as member / prisoner and records the dispatch
            // (guess; Native calls troop_join from a dialog action,
            // `module_dialogs.py:15548`).
            "troop_join" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                self.roster_add(false, 0, trp, 1);
                self.troop_join_calls.push((trp, false));
                Ok(None)
            }
            "troop_join_as_prisoner" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                self.roster_add(true, 0, trp, 1);
                self.troop_join_calls.push((trp, true));
                Ok(None)
            }
            // header_operations.py:624 (troop_loot_troop, <target_troop>,
            // <source_troop_id>, <probability>): Native calls it once per stack
            // member with a loot probability (`module_scripts.py:15150`). The sim has
            // no loot table, so the deterministic default (guess) walks the source
            // troop's occupied slots in slot order, draws a seeded roll in [0, 100)
            // and copies each item that rolls below `probability` into the target's
            // backpack (one copy, same modifier). The source inventory is unchanged.
            "troop_loot_troop" => {
                require_arity(op, 3)?;
                let target = self.read_val(locals, &op.args[0]);
                let source = self.read_val(locals, &op.args[1]);
                let probability = self.read_val(locals, &op.args[2]);
                let items: Vec<(i64, i64)> = self
                    .troop_states
                    .get(&source)
                    .map(|st| {
                        st.inventory
                            .values()
                            .filter(|slot| slot.item >= 0)
                            .map(|slot| (slot.item, slot.modifier))
                            .collect()
                    })
                    .unwrap_or_default();
                for (item, modifier) in items {
                    let roll = (self.next_rand_u64() % 100) as i64;
                    if roll < probability && self.troop_inventory_add(target, item, modifier, 1, 1).is_none() {
                        break;
                    }
                }
                self.troop_loot_calls.push((target, source, probability));
                Ok(None)
            }
            // header_operations.py:604-608, :610 (troop_raise_attribute /
            // troop_raise_skill / troop_raise_proficiency /
            // troop_raise_proficiency_linear), anlam notes `~`: recorded per-troop
            // maps; values add wrapping (Native lowers attributes with -1,
            // `module_scripts.py:40861`). The non-linear proficiency variant is
            // "limited by weapon master skill" (`:606-607`) but that cap formula is
            // not in the kit, so both proficiency ops record the same add (guess).
            "troop_raise_attribute" | "troop_raise_skill" | "troop_raise_proficiency"
            | "troop_raise_proficiency_linear" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let key = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                let st = self.troop_state_mut(trp);
                let map = match name {
                    "troop_raise_attribute" => &mut st.attributes,
                    "troop_raise_skill" => &mut st.skills,
                    _ => &mut st.proficiencies,
                };
                let entry = map.entry(key).or_insert(0);
                *entry = entry.wrapping_add(value);
                Ok(None)
            }
            // header_operations.py:614/:631-623 (troop_remove_item,
            // <troop_id>, <item_id>): removes one unit from the first matching slot
            // in slot order; a stack that reaches 0 frees the slot. anlam note `~`.
            "troop_remove_item" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let key = self
                    .troop_states
                    .get(&trp)
                    .and_then(|st| st.inventory.iter().find(|(_, s)| s.item == item).map(|(k, _)| *k));
                if let Some(slot_no) = key {
                    let mut remove_slot = false;
                    if let Some(st) = self.troop_states.get_mut(&trp)
                        && let Some(slot) = st.inventory.get_mut(&slot_no) {
                            if slot.amount > 1 {
                                slot.amount -= 1;
                            } else {
                                remove_slot = true;
                            }
                        }
                    if remove_slot
                        && let Some(st) = self.troop_states.get_mut(&trp) {
                            st.inventory.remove(&slot_no);
                        }
                    self.sync_troop_items(trp);
                }
                Ok(None)
            }
            // header_operations.py:621-623 (troop_remove_items, <troop_id>,
            // <item_id>, <number>), "# puts cost of items to reg0": removes up to
            // `number` units across matching slots in slot order and writes the
            // removed count times the seeded item value to reg0 (price/modifier
            // rules are V06; unseeded item value is 0 — guess).
            "troop_remove_items" => {
                require_arity(op, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let number = self.read_val(locals, &op.args[2]);
                let mut remaining = number.max(0);
                let mut removed = 0i64;
                if remaining > 0 {
                    if let Some(st) = self.troop_states.get_mut(&trp) {
                        let keys: Vec<i64> = st
                            .inventory
                            .iter()
                            .filter(|(_, s)| s.item == item)
                            .map(|(k, _)| *k)
                            .collect();
                        let mut empty = Vec::new();
                        for key in keys {
                            if remaining <= 0 {
                                break;
                            }
                            if let Some(slot) = st.inventory.get_mut(&key) {
                                let take = slot.amount.max(0).min(remaining);
                                if take > 0 {
                                    slot.amount -= take;
                                    removed += take;
                                    remaining -= take;
                                    if slot.amount == 0 {
                                        empty.push(key);
                                    }
                                }
                            }
                        }
                        for key in empty {
                            st.inventory.remove(&key);
                        }
                    }
                    if removed > 0 {
                        self.sync_troop_items(trp);
                    }
                }
                let value = self.item_values.get(&item).copied().unwrap_or(0);
                self.regs[0] = removed.wrapping_mul(value);
                Ok(None)
            }
            // header_operations.py:632 (troop_set_age, <troop_id>, <age_slider_pos>),
            // "#Enter a value between 0..100": recorded literally (instruction to the
            // caller, no clamp stated).
            "troop_set_age" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).age_slider = value;
                Ok(None)
            }
            // header_operations.py:595 (troop_set_auto_equip, <troop_id>, <value>),
            // "#disables otr enables auto-equipping": any non-zero enables.
            "troop_set_auto_equip" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).auto_equip = value != 0;
                Ok(None)
            }
            // header_operations.py:590 (troop_set_face_key_from_current_profile,
            // <troop_id>), anlam note `~`: copies the first face-key pair from
            // `Vm::profile_face_keys` (profile state is host/V08-owned; guess which
            // pair a profile carries).
            "troop_set_face_key_from_current_profile" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                let key = self.profile_face_keys[0].clone();
                self.troop_state_mut(trp).face_keys[0] = key;
                Ok(None)
            }
            // header_operations.py:1409 (troop_set_face_keys, <troop_no>,
            // <string_no>, [<alt>]): "if [<alt>] is non-zero the second pair of
            // face keys is set"; the string operand resolves like troop_set_name.
            "troop_set_face_keys" => {
                require_arity_range(op, 2, 3)?;
                let trp = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                let alt = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                self.troop_state_mut(trp).face_keys[usize::from(alt)] = text;
                Ok(None)
            }
            // header_operations.py:633 (troop_set_health, <troop_id>, <relative
            // health (0-100)>): clamped to [0, 100] (guess from the declared range).
            "troop_set_health" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).health = value.clamp(0, 100);
                Ok(None)
            }
            // header_operations.py:468 (troop_set_note_available, <troop_id>,
            // <value>), "#1 = available, 0 = not available": any non-zero sets it.
            "troop_set_note_available" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.troop_state_mut(trp).note_available = value != 0;
                Ok(None)
            }
            // header_operations.py:589 (troop_set_plural_name, <troop_id>,
            // <string_no>), anlam note `~`: same string resolution as troop_set_name,
            // stored in the map `str_store_troop_name_plural` / `_by_count` read.
            "troop_set_plural_name" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let text = self.text_operand(&op.args[1]);
                self.troop_name_plurals.insert(trp, text);
                Ok(None)
            }
            // header_operations.py:597 (troop_sort_inventory, <troop_id>), anlam
            // note `~`: the real ordering key needs item data (V06), so the
            // deterministic default compacts occupied slots toward the start of the
            // equipment region (0..10) and of the backpack region (10..capacity)
            // preserving relative order, and records the dispatch (guess).
            "troop_sort_inventory" => {
                require_arity(op, 1)?;
                let trp = self.read_val(locals, &op.args[0]);
                self.troop_sort_inventory(trp);
                self.troop_sort_calls.push(trp);
                Ok(None)
            }

            // === Agent state, combat, AI & equipment (V04) ===
            // Signatures/comments are cited per arm (`header_operations.py:739-1134`).
            // Optional-argument ranges also accept the shorter forms Native itself
            // calls: `agent_set_scripted_destination` 2..=4 and
            // `agent_set_scripted_destination_no_attack` 2..=3
            // (`module_mission_templates.py:1469,5658`), `agent_set_attack_action`
            // 2..=3 (`:5078`), `agent_get_ammo` 2..=3 (`:3610`),
            // `agent_deliver_damage_to_agent` 2..=4 (`module_scripts.py:27969`).
            // Recorded state only (see `AgentState`): no movement, AI decision,
            // animation playback or hit physics is simulated; rules the kit does not
            // settle are marked "guess" at the arm.
            // header_operations.py:769 (agent_get_look_position, <position_no>, <agent_id>)
            "agent_get_look_position" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.agent_state(ag).look_position;
                Ok(None)
            }
            // header_operations.py:771 (agent_set_position, <agent_id>, <position_no>):
            // a snapshot of the register, like `party_set_position`.
            "agent_set_position" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                self.agent_positions.insert(ag, pos);
                Ok(None)
            }
            // header_operations.py:739 (agent_get_speed, <position_no>, <agent_id>),
            // "#will return speed in x and y": recorded x/y raw (unit not stated, guess).
            "agent_get_speed" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.agent_state(ag).speed;
                Ok(None)
            }
            // header_operations.py:1115 (agent_get_bone_position, <position_no>,
            // <agent_no>, <bone_no>, [<local_or_global>]): the sim has no skeleton;
            // guess: local (0/omitted) writes the zero position, global (non-zero)
            // writes the agent's recorded position.
            "agent_get_bone_position" => {
                require_arity_range(op, 3, 4)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                let _bone = self.read_val(locals, &op.args[2]);
                let global = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                self.positions[p] = if global {
                    self.agent_positions.get(&ag).copied().unwrap_or_default()
                } else {
                    Pos::default()
                };
                Ok(None)
            }
            // header_operations.py:774 (agent_set_look_target_agent, <agent_id>,
            // <agent_id>), "#second agent_id is the target".
            "agent_set_look_target_agent" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let target = self.read_val(locals, &op.args[1]);
                self.agent_state_mut(ag).look_target_agent = target;
                Ok(None)
            }
            // header_operations.py:812 (agent_set_look_target_position, <agent_id>,
            // <position_no>): position-register snapshot.
            "agent_set_look_target_position" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                self.agent_state_mut(ag).look_target_position = Some(pos);
                Ok(None)
            }
            // header_operations.py:798 (agent_get_scripted_destination, <position_no>,
            // <agent_id>).
            "agent_get_scripted_destination" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.positions[p] = self.agent_state(ag).scripted_destination;
                Ok(None)
            }
            // header_operations.py:797 (agent_set_scripted_destination, <agent_id>,
            // <position_no>, [<auto_set_z_to_ground_level>], [<no_rethink>]): the
            // flags are optional in Native calls (2..=4 args) and default 0 (guess).
            "agent_set_scripted_destination" => {
                require_arity_range(op, 2, 4)?;
                let ag = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                let auto_z = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let no_rethink = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let st = self.agent_state_mut(ag);
                st.scripted_mode = true;
                st.scripted_destination = pos;
                st.scripted_auto_z = auto_z;
                st.scripted_no_rethink = no_rethink;
                st.scripted_no_attack = false;
                Ok(None)
            }
            // header_operations.py:816 (agent_set_scripted_destination_no_attack,
            // <agent_id>, <position_no>, [<auto_set_z_to_ground_level>]): Native calls
            // the 2-arg form (`module_mission_templates.py:5658`), auto_z defaults 0.
            "agent_set_scripted_destination_no_attack" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[p];
                let auto_z = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let st = self.agent_state_mut(ag);
                st.scripted_mode = true;
                st.scripted_destination = pos;
                st.scripted_auto_z = auto_z;
                st.scripted_no_rethink = false;
                st.scripted_no_attack = true;
                Ok(None)
            }
            // header_operations.py:802 (agent_clear_scripted_mode, <agent_id>):
            // clears the scripted destination and its flags (guess: the getter then
            // reads the zero position).
            "agent_clear_scripted_mode" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state_mut(ag);
                st.scripted_mode = false;
                st.scripted_destination = Pos::default();
                st.scripted_auto_z = false;
                st.scripted_no_rethink = false;
                st.scripted_no_attack = false;
                Ok(None)
            }
            // header_operations.py:775-780, :788 (agent_get_horse, agent_get_rider,
            // agent_get_party_id, agent_get_entry_no, agent_get_troop_id,
            // agent_get_item_id, agent_get_player_id): recorded/seedable scalars;
            // horse/rider/item_id/player_id use -1 for "none" (Native checks
            // `eq ":agent_horse_id", -1`, `module_mission_templates.py:145-146`,
            // and `agent_get_item_id` "returns -1 otherwise").
            "agent_get_horse" | "agent_get_rider" | "agent_get_party_id" | "agent_get_entry_no"
            | "agent_get_troop_id" | "agent_get_item_id" | "agent_get_player_id" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let st = self.agent_state(ag);
                let v = match name {
                    "agent_get_horse" => st.horse,
                    "agent_get_rider" => st.rider,
                    "agent_get_party_id" => st.party_id,
                    "agent_get_entry_no" => st.entry_no,
                    "agent_get_troop_id" => st.troop,
                    "agent_get_item_id" => if st.is_horse { st.horse_item } else { -1 },
                    _ => st.player_id,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:784 (agent_set_hit_points, <agent_id>, <value>,
            // [absolute]): absolute=1 stores hp literally; otherwise value is a
            // percentage of max_hp clamped to [0..100] (guess). hp <= 0 marks the
            // agent dead and wounded (guess).
            "agent_set_hit_points" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let absolute = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let st = self.agent_state_mut(ag);
                let hp = if absolute {
                    value.max(0)
                } else {
                    (st.max_hp.max(0) as i128 * value.clamp(0, 100).max(0) as i128 / 100) as i64
                };
                st.hp = hp;
                st.alive = hp > 0;
                st.wounded = hp <= 0;
                Ok(None)
            }
            // header_operations.py:1124 (agent_set_max_hit_points, <agent_id>,
            // <value>, [absolute]): absolute=1 stores max hp literally; otherwise
            // value is relative in [0..100] (guess: percent of the 100 base).
            "agent_set_max_hit_points" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let absolute = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                self.agent_state_mut(ag).max_hp = if absolute { value.max(0) } else { value.clamp(0, 100) };
                Ok(None)
            }
            // header_operations.py:786 (agent_deliver_damage_to_agent, <deliverer>,
            // <agent_id>, [<value>], [item_id]): Native also calls the 2-arg form
            // with value omitted (`module_scripts.py:27969`); missing value -> <= 0.
            // value <= 0 needs item damage tables (V06), so it deals 0 (guess);
            // value > 0 subtracts from the target's hp (floor 0).
            "agent_deliver_damage_to_agent" => {
                require_arity_range(op, 2, 4)?;
                let _deliverer = self.read_val(locals, &op.args[0]);
                let target = self.read_val(locals, &op.args[1]);
                let value = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                if let Some(a) = op.args.get(3) {
                    let _item = self.read_val(locals, a);
                }
                if value > 0 {
                    self.apply_agent_damage(target, value);
                }
                Ok(None)
            }
            // header_operations.py:917 (agent_deliver_damage_to_agent_advanced,
            // <destination>, <deliverer>, <agent_id>, <value>, [item_id]):
            // "#1- the delivered damage is returned. 2- the damage delivery is done
            // after checking the relationship between agents. this might cause no
            // damage, or even damage to the shooter agent because of a friendly
            // fire." Guess: an explicit ally relation (1) reflects the damage onto the
            // deliverer; every other relation (enemy -1 / neutral 0 / unset) damages
            // the target. The applied damage is written to destination.
            "agent_deliver_damage_to_agent_advanced" => {
                require_arity_range(op, 4, 5)?;
                let deliverer = self.read_val(locals, &op.args[1]);
                let target = self.read_val(locals, &op.args[2]);
                let value = self.read_val(locals, &op.args[3]);
                if let Some(a) = op.args.get(4) {
                    let _item = self.read_val(locals, a);
                }
                let relation = self.agent_state(deliverer).relations.get(&target).copied().unwrap_or(0);
                let delivered = if value > 0 {
                    if relation == 1 {
                        self.apply_agent_damage(deliverer, value)
                    } else {
                        self.apply_agent_damage(target, value)
                    }
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], delivered, name)?;
                Ok(None)
            }
            // header_operations.py:787 (agent_get_kill_count, <destination>,
            // <agent_id>, [get_wounded]): seeded counters; get_wounded non-zero
            // selects the wounded count.
            "agent_get_kill_count" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let get_wounded = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                let st = self.agent_state(ag);
                let v = if get_wounded { st.wounded_count } else { st.kill_count };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:789 (agent_set_invulnerable_shield, <agent_id>):
            // one-way enable (no value argument in the kit).
            "agent_set_invulnerable_shield" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                self.agent_state_mut(ag).invulnerable_shield = true;
                Ok(None)
            }
            // header_operations.py:790 (agent_get_wielded_item, <destination>,
            // <agent_id>, <hand_no>): Native passes hand_no 0 (weapon) and 1
            // (shield) (`module_mission_templates.py:5878-5880`); other hands read -1.
            "agent_get_wielded_item" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let hand = self.read_val(locals, &op.args[2]);
                let st = self.agent_state(ag);
                let v = usize::try_from(hand).ok().and_then(|h| st.wielded_items.get(h).copied()).unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:815 (agent_set_wielded_item, <agent_id>,
            // <item_id>): recorded as hand 0's wielded item (guess; -1 clears).
            "agent_set_wielded_item" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                self.agent_state_mut(ag).wielded_items[0] = item;
                Ok(None)
            }
            // header_operations.py:791 (agent_get_ammo, <destination>, <agent_id>,
            // [<value>]): Native calls the 2-arg form (`module_mission_templates.py:3610`),
            // value default 0 (guess). value=1 reads the wielded item's ammo; value=0
            // sums the ammo of the distinct items equipped in weapon slots 0..3 (guess).
            "agent_get_ammo" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let value = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.agent_state(ag);
                let v = if value != 0 {
                    let item = st.wielded_items[0];
                    if item < 0 { 0 } else { st.ammo_by_item.get(&item).copied().unwrap_or(0) }
                } else {
                    let mut seen: Vec<i64> = Vec::new();
                    let mut total = 0i64;
                    for slot in 0..AGENT_WEAPON_SLOTS as usize {
                        let item = st.item_slots[slot];
                        if item >= 0 && !seen.contains(&item) {
                            seen.push(item);
                            total = total.wrapping_add(st.ammo_by_item.get(&item).copied().unwrap_or(0));
                        }
                    }
                    total
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:793 (agent_refill_ammo, <agent_id>): max ammo is
            // item data (V06), so the call is counted and ammo values are left as
            // recorded (guess).
            "agent_refill_ammo" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state_mut(ag);
                st.ammo_refill_count = st.ammo_refill_count.wrapping_add(1);
                Ok(None)
            }
            // header_operations.py:855 (agent_set_ammo, <agent_id>, <item_id>, <value>):
            // stores ammo per item id; negative clamps to 0 (guess; the upper bound is
            // item max ammo, V06).
            "agent_set_ammo" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.agent_state_mut(ag).ammo_by_item.insert(item, value.max(0));
                Ok(None)
            }
            // header_operations.py:915 (agent_get_ammo_for_slot, <destination>,
            // <agent_id>, <slot_no>), slot 0-3: ammo recorded for the item in that
            // weapon slot (0 when empty/out of range/unrecorded).
            "agent_get_ammo_for_slot" | "agent_get_item_cur_ammo" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let slot_no = self.read_val(locals, &op.args[2]);
                let v = self.agent_ammo_in_slot(ag, slot_no);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:795 (agent_has_item_equipped, <agent_id>, <item_id>):
            // condition over the 8 item slots (weapon 0..3 + armor 4..7).
            "agent_has_item_equipped" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let equipped = item >= 0 && self.agent_state(ag).item_slots.contains(&item);
                Ok(Some(equipped))
            }
            // header_operations.py:860 (agent_equip_item, <agent_id>, <item_id>,
            // [weapon_slot_no], [modifier]): see `Vm::agent_equip_item` (guess: armor
            // types use slots 4..7, everything else needs an empty weapon slot 0..3;
            // weapon_slot_no 1..4 is the 1-based weapon slot).
            "agent_equip_item" => {
                require_arity_range(op, 2, 4)?;
                let ag = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let slot_no = op.args.get(2).map(|a| self.read_val(locals, a));
                let modifier = op.args.get(3).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.agent_equip_item(ag, item, slot_no, modifier);
                Ok(None)
            }
            // header_operations.py:852 (agent_unequip_item, <agent_id>, <item_id>,
            // [weapon_slot_no]): Native passes armor slot indices 4..7 as the optional
            // slot (`module_scripts.py:50237`), so the optional slot is the literal
            // item-slot index 0..7 (guess); it must hold `item_id`. Without a slot the
            // first matching slot is cleared. Also clears a matching wielded hand.
            "agent_unequip_item" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let item = self.read_val(locals, &op.args[1]);
                let slot_arg = op.args.get(2).map(|a| self.read_val(locals, a));
                let st = self.agent_state_mut(ag);
                let target = match slot_arg {
                    Some(slot_no) => usize::try_from(slot_no).ok().filter(|&i| i < AGENT_ITEM_SLOTS && st.item_slots[i] == item),
                    None if item >= 0 => st.item_slots.iter().position(|&it| it == item),
                    None => None,
                };
                if let Some(idx) = target {
                    st.item_slots[idx] = -1;
                    st.item_modifiers[idx] = 0;
                }
                for hand in &mut st.wielded_items {
                    if *hand == item {
                        *hand = -1;
                    }
                }
                Ok(None)
            }
            // header_operations.py:892 (agent_get_item_slot, <destination>, <agent_id>,
            // <value>), value 0-7 = weapon1..4, head, body, leg, hand armor; empty or
            // out-of-range reads -1.
            "agent_get_item_slot" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let slot_no = self.read_val(locals, &op.args[2]);
                let st = self.agent_state(ag);
                let v = usize::try_from(slot_no).ok().and_then(|i| st.item_slots.get(i).copied()).unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1692 (agent_refill_wielded_shield_hit_points,
            // <agent_id>): shield hit points live in item data (V06), so the call is
            // counted (guess).
            "agent_refill_wielded_shield_hit_points" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state_mut(ag);
                st.shield_refill_count = st.shield_refill_count.wrapping_add(1);
                Ok(None)
            }
            // header_operations.py:1763-1768, :1765, :1770, :1772-1773, :1738-1739,
            // :2097, :1756, :1760-1761 (agent_get_attack_action, agent_get_defend_action,
            // agent_get_group, agent_get_team, agent_get_class, agent_get_division,
            // agent_get_simple_behavior, agent_get_combat_state, agent_get_crouch_mode,
            // agent_get_attached_scene_prop, agent_get_time_elapsed_since_removed,
            // agent_get_number_of_enemies_following): recorded/seedable scalars.
            // agent_get_time_elapsed_since_removed is low-confidence (`d`): the unit
            // is not stated in the kit, Native compares it with mission seconds
            // (`module_mission_templates.py:8029-8031`, guess seconds); the value is
            // recorded verbatim.
            "agent_get_attack_action" | "agent_get_defend_action" | "agent_get_group"
            | "agent_get_team" | "agent_get_class" | "agent_get_division"
            | "agent_get_simple_behavior" | "agent_get_combat_state" | "agent_get_crouch_mode"
            | "agent_get_attached_scene_prop" | "agent_get_time_elapsed_since_removed"
            | "agent_get_number_of_enemies_following" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let st = self.agent_state(ag);
                let v = match name {
                    "agent_get_attack_action" => st.attack_state,
                    "agent_get_defend_action" => st.defend_state,
                    "agent_get_group" => st.group,
                    "agent_get_team" => st.team,
                    "agent_get_class" => st.class,
                    "agent_get_division" => st.division,
                    "agent_get_simple_behavior" => st.simple_behavior,
                    "agent_get_combat_state" => st.combat_state,
                    "agent_get_crouch_mode" => st.crouch_mode,
                    "agent_get_attached_scene_prop" => st.attached_scene_prop,
                    "agent_get_time_elapsed_since_removed" => st.time_elapsed_since_removed,
                    _ => st.enemies_following,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:843 (agent_get_action_dir, <destination>, <agent_id>),
            // #invalid = -1, down = 0, right = 1, left = 2, up = 3: derived from the
            // last `agent_set_attack_action` direction (guess).
            "agent_get_action_dir" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let action = self.agent_state(ag).attack_action;
                let v = if (0..=3).contains(&action) { action } else { -1 };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:844 (agent_get_animation, <destination>, <agent_id>,
            // <body_part>), #0 = lower body part, 1 = upper body part; other parts read 0.
            "agent_get_animation" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let part = self.read_val(locals, &op.args[2]);
                let st = self.agent_state(ag);
                let v = match part {
                    0 => st.animation_lower,
                    1 => st.animation_upper,
                    _ => 0,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1103-1107, :1126-1134 (agent_get_damage_modifier,
            // agent_get_accuracy_modifier, agent_get_speed_modifier,
            // agent_get_reload_speed_modifier, agent_get_use_speed_modifier, and the
            // setter family): percentage values, 100 default; set/store literal.
            "agent_get_damage_modifier" | "agent_get_accuracy_modifier" | "agent_get_speed_modifier"
            | "agent_get_reload_speed_modifier" | "agent_get_use_speed_modifier" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let st = self.agent_state(ag);
                let v = match name {
                    "agent_get_damage_modifier" => st.damage_modifier,
                    "agent_get_accuracy_modifier" => st.accuracy_modifier,
                    "agent_get_speed_modifier" => st.speed_modifier,
                    "agent_get_reload_speed_modifier" => st.reload_speed_modifier,
                    _ => st.use_speed_modifier,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "agent_set_damage_modifier" | "agent_set_ranged_damage_modifier"
            | "agent_set_accuracy_modifier" | "agent_set_speed_modifier"
            | "agent_set_reload_speed_modifier" | "agent_set_use_speed_modifier" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let st = self.agent_state_mut(ag);
                match name {
                    "agent_set_damage_modifier" => st.damage_modifier = value,
                    "agent_set_ranged_damage_modifier" => st.ranged_damage_modifier = value,
                    "agent_set_accuracy_modifier" => st.accuracy_modifier = value,
                    "agent_set_speed_modifier" => st.speed_modifier = value,
                    "agent_set_reload_speed_modifier" => st.reload_speed_modifier = value,
                    _ => st.use_speed_modifier = value,
                }
                Ok(None)
            }
            // header_operations.py:800-804, :1131-1133, :1117, :1122 (bool setters:
            // agent_set_no_death_knock_down_only, agent_set_horse_speed_factor is a
            // scalar below, agent_ai_set_always_attack_in_melee, agent_set_kick_allowed,
            // agent_set_no_dynamics, agent_set_is_alarmed, agent_ai_set_can_crouch,
            // agent_ai_set_interact_with_player, agent_set_visibility): any non-zero
            // enables. `agent_set_no_dynamics` stores the literal polarity
            // (`no_dynamics = value != 0`); KNOWLEDGE.md records that in game 1 holds
            // the player in place while the kit comment reads reversed.
            "agent_set_no_death_knock_down_only" | "agent_ai_set_always_attack_in_melee"
            | "agent_set_kick_allowed" | "agent_set_no_dynamics" | "agent_set_is_alarmed"
            | "agent_ai_set_can_crouch" | "agent_ai_set_interact_with_player"
            | "agent_set_visibility" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let on = self.read_val(locals, &op.args[1]) != 0;
                let st = self.agent_state_mut(ag);
                match name {
                    "agent_set_no_death_knock_down_only" => st.no_death_knock_down_only = on,
                    "agent_ai_set_always_attack_in_melee" => st.always_attack_in_melee = on,
                    "agent_set_kick_allowed" => st.kick_allowed = on,
                    "agent_set_no_dynamics" => st.no_dynamics = on,
                    "agent_set_is_alarmed" => st.alarmed = on,
                    "agent_ai_set_can_crouch" => st.can_crouch = on,
                    "agent_ai_set_interact_with_player" => st.interact_with_player = on,
                    _ => st.visible = on,
                }
                Ok(None)
            }
            // header_operations.py:801, :803, :811, :821, :828-830, :841, :848, :851, :866,
            // :1734, :1757, :1758, :1759, :1766, :1771, :1783 (scalar setters:
            // agent_set_horse_speed_factor, agent_set_speed_limit,
            // agent_set_animation_progress, agent_ai_set_aggressiveness,
            // agent_set_attached_scene_prop(_x/_y/_z), agent_set_group, agent_set_team,
            // agent_set_division): recorded literally.
            "agent_set_horse_speed_factor" | "agent_set_speed_limit"
            | "agent_set_animation_progress" | "agent_ai_set_aggressiveness"
            | "agent_set_attached_scene_prop" | "agent_set_attached_scene_prop_x"
            | "agent_set_attached_scene_prop_y" | "agent_set_attached_scene_prop_z"
            | "agent_set_group" | "agent_set_team" | "agent_set_division" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let st = self.agent_state_mut(ag);
                match name {
                    "agent_set_horse_speed_factor" => st.horse_speed_factor = value,
                    "agent_set_speed_limit" => st.speed_limit_kmh = value,
                    "agent_set_animation_progress" => st.animation_progress = value,
                    "agent_ai_set_aggressiveness" => st.aggressiveness = value,
                    "agent_set_attached_scene_prop" => st.attached_scene_prop = value,
                    "agent_set_attached_scene_prop_x" => st.attached_scene_prop_x = value,
                    "agent_set_attached_scene_prop_y" => st.attached_scene_prop_y = value,
                    "agent_set_attached_scene_prop_z" => st.attached_scene_prop_z = value,
                    "agent_set_group" => st.group = value,
                    "agent_set_team" => st.team = value,
                    _ => st.division = value,
                }
                Ok(None)
            }
            // header_operations.py:1133 (agent_set_crouch_mode, <agent_id>, <value>),
            // "# 0-1": normalized to 0 standing / 1 crouched (guess).
            "agent_set_crouch_mode" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.agent_state_mut(ag).crouch_mode = if value != 0 { 1 } else { 0 };
                Ok(None)
            }
            // header_operations.py:808 (agent_set_animation, <agent_id>, <anim_id>,
            // [channel_no]), "#channel_no default is 0. Top body only animations should
            // have channel_no value as 1": channel 1 writes the upper body, else lower.
            "agent_set_animation" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let anim = self.read_val(locals, &op.args[1]);
                let channel = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.agent_state_mut(ag);
                if channel == 1 {
                    st.animation_upper = anim;
                } else {
                    st.animation_lower = anim;
                }
                Ok(None)
            }
            // header_operations.py:809-810 (agent_set_stand_animation,
            // agent_set_walk_forward_animation, <agent_id>, <anim_id>): recorded
            // (the kit header names the comments' aliases agent_set_stand_action /
            // agent_set_walk_forward_action; the native names are these).
            "agent_set_stand_animation" | "agent_set_walk_forward_animation" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let anim = self.read_val(locals, &op.args[1]);
                let st = self.agent_state_mut(ag);
                if name == "agent_set_stand_animation" {
                    st.stand_animation = anim;
                } else {
                    st.walk_forward_animation = anim;
                }
                Ok(None)
            }
            // header_operations.py:813 (agent_set_attack_action, <agent_id>, <value>,
            // [<value>]): Native calls the 2-arg form (`module_mission_templates.py:5078`,
            // hold defaults 0); value -2 clears, -1 cancels (Native comment "#cancel",
            // `:5987`), 0..3 = thrust/slashright/slashleft/overswing. Guess for the
            // attack_state read by agent_get_attack_action: -1 -> 7 (cancelling),
            // 0..3 with hold != 0 -> 1 (readying_attack), else 2 (releasing_attack),
            // everything else -> 0 (free).
            "agent_set_attack_action" => {
                require_arity_range(op, 2, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let hold = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let st = self.agent_state_mut(ag);
                st.attack_action = value;
                st.attack_hold = hold;
                st.attack_state = match value {
                    -1 => 7,
                    0..=3 => if hold != 0 { 1 } else { 2 },
                    _ => 0,
                };
                Ok(None)
            }
            // header_operations.py:814 (agent_set_defend_action, <agent_id>, <value>,
            // <duration-in-1/1000-seconds>), value_1 -2 clear, 0..3 defend_down..up:
            // recorded; defend_state guess: -2 -> 0 (free), 0..3 -> 2 (blocking).
            "agent_set_defend_action" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let duration = self.read_val(locals, &op.args[2]);
                let st = self.agent_state_mut(ag);
                st.defend_action = value;
                st.defend_duration_ms = duration;
                st.defend_state = match value {
                    -2 => 0,
                    0..=3 => 2,
                    _ => 0,
                };
                Ok(None)
            }
            // header_operations.py:817 (agent_fade_out, <agent_id>): recorded flag only
            // (no fade animation or removal over time; alive/active unchanged, guess).
            "agent_fade_out" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                self.agent_state_mut(ag).faded_out = true;
                Ok(None)
            }
            // header_operations.py:799 (agent_force_rethink, <agent_id>): counted.
            "agent_force_rethink" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state_mut(ag);
                st.rethink_count = st.rethink_count.wrapping_add(1);
                Ok(None)
            }
            // header_operations.py:818, :897 (agent_play_sound, agent_stop_sound):
            // last sound id per agent; stop resets to 0.
            "agent_play_sound" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let sound = self.read_val(locals, &op.args[1]);
                self.agent_state_mut(ag).sound = sound;
                Ok(None)
            }
            "agent_stop_sound" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                self.agent_state_mut(ag).sound = 0;
                Ok(None)
            }
            // header_operations.py:819 (agent_start_running_away, <agent_id>,
            // [position_no]), "#pos0 is not allowed (will be ignored)": sets routed;
            // a non-zero position register is snapshotted as the escape destination
            // (pos0 leaves the destination untouched, guess).
            "agent_start_running_away" => {
                require_arity_range(op, 1, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let dest = match op.args.get(1) {
                    Some(arg) => {
                        let p = self.read_pos_reg(locals, arg, name)?;
                        if p == 0 { None } else { Some(self.positions[p]) }
                    }
                    None => None,
                };
                let st = self.agent_state_mut(ag);
                st.routed = true;
                if dest.is_some() {
                    st.run_away_destination = dest;
                }
                Ok(None)
            }
            // header_operations.py:820 (agent_stop_running_away, <agent_id>): clears
            // routed and the escape destination.
            "agent_stop_running_away" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state_mut(ag);
                st.routed = false;
                st.run_away_destination = None;
                Ok(None)
            }
            // header_operations.py:890 (agent_add_relation_with_agent, <agent_id>,
            // <agent_id>, <value>), #-1 enemy, 0 neutral, 1 ally: stored on both
            // agents (guess: relations are symmetric).
            "agent_add_relation_with_agent" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[0]);
                let b = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.agent_state_mut(a).relations.insert(b, value);
                self.agent_state_mut(b).relations.insert(a, value);
                Ok(None)
            }
            // header_operations.py:889 (agent_clear_relations_with_agents, <agent_id>):
            // removes the agent's relation entries and the reverse entries other
            // agents hold for it.
            "agent_clear_relations_with_agents" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                {
                    let st = self.agent_states.entry(ag).or_default();
                    st.relations.clear();
                }
                for other in self.agent_states.values_mut() {
                    other.relations.remove(&ag);
                }
                Ok(None)
            }
            // header_operations.py:857 (agent_add_offer_with_timeout, <agent_id>,
            // <agent_id>, <duration-in-1/1000-seconds>), "#second agent_id is offerer,
            // 0 value for duration is an infinite offer": a duration <= 0 stores an
            // infinite offer, otherwise the deadline is `mission_clock_ms + duration`
            // (guess: clock advanced by `advance_mission_ms`).
            "agent_add_offer_with_timeout" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[0]);
                let offerer = self.read_val(locals, &op.args[1]);
                let duration = self.read_val(locals, &op.args[2]);
                let deadline = if duration <= 0 { None } else { Some(self.mission_clock_ms.wrapping_add(duration)) };
                self.agent_state_mut(ag).offers.insert(offerer, deadline);
                Ok(None)
            }
            // header_operations.py:1119-1121 (agent_ai_get_look_target,
            // agent_ai_get_move_target, agent_ai_get_behavior_target): recorded
            // targets (-1 = none; low-confidence `~` notes say the id was inferred
            // from the name); look_target_agent is the same field
            // agent_set_look_target_agent writes (guess).
            "agent_ai_get_look_target" | "agent_ai_get_move_target" | "agent_ai_get_behavior_target" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let st = self.agent_state(ag);
                let v = match name {
                    "agent_ai_get_look_target" => st.look_target_agent,
                    "agent_ai_get_move_target" => st.ai_move_target,
                    _ => st.ai_behavior_target,
                };
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1375 (agent_ai_get_num_cached_enemies,
            // <destination>, <agent_no>): seeded cache length.
            "agent_ai_get_num_cached_enemies" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[1]);
                let n = self.agent_state(ag).cached_enemies.len() as i64;
                self.write_val(locals, &op.args[0], n, name)?;
                Ok(None)
            }
            // header_operations.py:1376 (agent_ai_get_cached_enemy, <destination>,
            // <agent_no>, <cache_index>), "#this operation may return -1 if the cached
            // enemy is not active anymore": out of range, negative entry or an entry
            // whose recorded state is inactive reads -1.
            "agent_ai_get_cached_enemy" => {
                require_arity(op, 3)?;
                let ag = self.read_val(locals, &op.args[1]);
                let idx = self.read_val(locals, &op.args[2]);
                let cached = self.agent_state(ag).cached_enemies;
                let v = usize::try_from(idx)
                    .ok()
                    .and_then(|i| cached.get(i).copied())
                    .filter(|&entry| entry >= 0 && self.agent_state(entry).active)
                    .unwrap_or(-1);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:744, :750, :758-765, :845, :895, :1806 (conditions:
            // agent_is_in_special_mode, agent_is_routed, agent_is_alive,
            // agent_is_wounded, agent_is_human, agent_is_ally, agent_is_non_player,
            // agent_is_defender, agent_is_active, agent_is_in_parried_animation,
            // agent_is_alarmed): read the seeded/recorded flags (see `AgentState`).
            "agent_is_in_special_mode" | "agent_is_routed" | "agent_is_alive"
            | "agent_is_wounded" | "agent_is_human" | "agent_is_ally" | "agent_is_non_player"
            | "agent_is_defender" | "agent_is_active" | "agent_is_in_parried_animation"
            | "agent_is_alarmed" => {
                require_arity(op, 1)?;
                let ag = self.read_val(locals, &op.args[0]);
                let st = self.agent_state(ag);
                let v = match name {
                    "agent_is_in_special_mode" => st.in_special_mode,
                    "agent_is_routed" => st.routed,
                    "agent_is_alive" => st.alive,
                    "agent_is_wounded" => st.wounded,
                    "agent_is_human" => st.human,
                    "agent_is_ally" => st.ally,
                    "agent_is_non_player" => st.non_player,
                    "agent_is_defender" => st.defender,
                    "agent_is_active" => st.active,
                    "agent_is_in_parried_animation" => st.in_parried_animation,
                    _ => st.alarmed,
                };
                Ok(Some(v))
            }
            // header_operations.py:858 (agent_check_offer_from_agent, <agent_id>,
            // <agent_id>), condition: true while the agent holds the offerer's offer
            // and it has not expired against `mission_clock_ms` (deadline is exclusive,
            // guess).
            "agent_check_offer_from_agent" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let offerer = self.read_val(locals, &op.args[1]);
                let now = self.mission_clock_ms;
                let active = self.agent_state(ag).offers.get(&offerer).is_some_and(|deadline| match deadline {
                    None => true,
                    Some(d) => now < *d,
                });
                Ok(Some(active))
            }
            // header_operations.py:916 (agent_is_in_line_of_sight, <agent_id>,
            // <position_no>), "# rotation of the position register is not used":
            // terrain/occlusion are engine-owned, the condition reads the seedable
            // `line_of_sight` truth (default true, guess); the position argument is
            // still validated as a position register.
            "agent_is_in_line_of_sight" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let _p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = self.agent_state(ag).line_of_sight;
                Ok(Some(v))
            }

            // === Mission talk, time speed, camera & template overrides (V04) ===
            // header_operations.py:989-990 (mission_enable_talk, mission_disable_talk):
            // recorded toggle (default false, guess).
            "mission_enable_talk" => {
                require_arity(op, 0)?;
                self.mission_talk_enabled = true;
                Ok(None)
            }
            "mission_disable_talk" => {
                require_arity(op, 0)?;
                self.mission_talk_enabled = false;
                Ok(None)
            }
            // header_operations.py:992 (mission_tpl_entry_set_override_flags,
            // <mission_template_id>, <entry_no>, <value>): recorded literally; the
            // flag bits follow `af_override_*` (`kit-meta/easy/constants.json`).
            "mission_tpl_entry_set_override_flags" => {
                require_arity(op, 3)?;
                let tpl = self.read_val(locals, &op.args[0]);
                let entry = self.read_val(locals, &op.args[1]);
                let value = self.read_val(locals, &op.args[2]);
                self.mission_template_entries.entry((tpl, entry)).or_default().override_flags = value;
                Ok(None)
            }
            // header_operations.py:993 (mission_tpl_entry_clear_override_items,
            // <mission_template_id>, <entry_no>): empties the entry's item list.
            "mission_tpl_entry_clear_override_items" => {
                require_arity(op, 2)?;
                let tpl = self.read_val(locals, &op.args[0]);
                let entry = self.read_val(locals, &op.args[1]);
                self.mission_template_entries.entry((tpl, entry)).or_default().override_items.clear();
                Ok(None)
            }
            // header_operations.py:994 (mission_tpl_entry_add_override_item,
            // <mission_template_id>, <entry_no>, <item_kind_id>): appends in call order.
            "mission_tpl_entry_add_override_item" => {
                require_arity(op, 3)?;
                let tpl = self.read_val(locals, &op.args[0]);
                let entry = self.read_val(locals, &op.args[1]);
                let item = self.read_val(locals, &op.args[2]);
                self.mission_template_entries.entry((tpl, entry)).or_default().override_items.push(item);
                Ok(None)
            }
            // header_operations.py:995 (mission_tpl_are_all_agents_spawned), condition:
            // reads the seedable truth (default false; spawning itself is V09).
            "mission_tpl_are_all_agents_spawned" => {
                require_arity(op, 0)?;
                Ok(Some(self.mission_all_agents_spawned))
            }
            // header_operations.py:1051-1052 (mission_get_time_speed,
            // mission_set_time_speed): fixed-point multiplier; unset reads 1x in the
            // current `fixed_point_multiplier` units. The setter is documented as
            // cheat-mode-only; the sim has no cheat flag and records it (guess).
            "mission_get_time_speed" => {
                require_arity(op, 1)?;
                let v = self.mission_time_speed_fp.unwrap_or(self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "mission_set_time_speed" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.mission_time_speed_fp = Some(value);
                Ok(None)
            }
            // header_operations.py:1053 (mission_time_speed_move_to_value, the header
            // comment calls it mission_speed_move_to_value, <value_fixed_point>,
            // <duration-in-1/1000-seconds>): cheat-mode-only; the progressive ramp is
            // not simulated, the target is adopted at once and the call's duration is
            // recorded in `mission_time_speed_move` (guess).
            "mission_time_speed_move_to_value" => {
                require_arity(op, 2)?;
                let value = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                self.mission_time_speed_fp = Some(value);
                self.mission_time_speed_move = Some((value, duration));
                Ok(None)
            }
            // header_operations.py:1054 (mission_set_duel_mode, <value>), #value: 0 = off, 1 = on
            "mission_set_duel_mode" => {
                require_arity(op, 1)?;
                self.mission_duel_mode = self.read_val(locals, &op.args[0]) != 0;
                Ok(None)
            }
            // header_operations.py:1056 (mission_cam_set_screen_color, <value>),
            // #value is color together with alpha: stored raw (bit layout not stated).
            "mission_cam_set_screen_color" => {
                require_arity(op, 1)?;
                self.mission_cam_screen_color = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:1057 (mission_cam_animate_to_screen_color, <value>,
            // <duration-in-1/1000-seconds>): recorded as (target color, duration); the
            // current color changes only after time passes, which the sim never does.
            "mission_cam_animate_to_screen_color" => {
                require_arity(op, 2)?;
                let value = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                self.mission_cam_animate_screen_color = Some((value, duration));
                Ok(None)
            }
            // header_operations.py:1059-1060 (mission_cam_get_position /
            // mission_cam_set_position, <position_register_no>): read/write the
            // recorded camera position (zero until first set).
            "mission_cam_get_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p] = self.mission_cam_position;
                Ok(None)
            }
            "mission_cam_set_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.mission_cam_position = self.positions[p];
                Ok(None)
            }
            // header_operations.py:1062-1063 (mission_cam_get_aperture /
            // mission_cam_set_aperture, <value>): recorded raw (unit/range not stated).
            "mission_cam_get_aperture" => {
                require_arity(op, 1)?;
                let v = self.mission_cam_aperture;
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "mission_cam_set_aperture" => {
                require_arity(op, 1)?;
                self.mission_cam_aperture = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:1064 (mission_cam_animate_to_aperture, <value>,
            // <duration-in-1/1000-seconds>, <value>): recorded
            // (target aperture, duration, linearity), like mission_cam_set_mode.
            "mission_cam_animate_to_aperture" => {
                require_arity(op, 3)?;
                let value = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                let linearity = self.read_val(locals, &op.args[2]);
                self.mission_cam_animate_aperture = Some((value, duration, linearity));
                Ok(None)
            }
            // header_operations.py:1065 (mission_cam_animate_to_position_and_aperture,
            // <position_register_no>, <value>, <duration-in-1/1000-seconds>, <value>):
            // a snapshot of the register plus (register no, aperture, duration,
            // linearity), kept apart from the single-target camera fields above.
            "mission_cam_animate_to_position_and_aperture" => {
                require_arity(op, 4)?;
                let preg = self.read_pos_reg(locals, &op.args[0], name)?;
                let pos = self.positions[preg];
                let aperture = self.read_val(locals, &op.args[1]);
                let duration = self.read_val(locals, &op.args[2]);
                let linearity = self.read_val(locals, &op.args[3]);
                self.mission_cam_animate_position_and_aperture =
                    Some((pos, preg as i64, aperture, duration, linearity));
                Ok(None)
            }
            // header_operations.py:1066-1067 (mission_cam_set_target_agent /
            // mission_cam_clear_target_agent): target agent (-1 none) and whether the
            // agent's rotation is used.
            "mission_cam_set_target_agent" => {
                require_arity(op, 2)?;
                let ag = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                self.mission_cam_target_agent = ag;
                self.mission_cam_target_agent_use_rotation = value != 0;
                Ok(None)
            }
            "mission_cam_clear_target_agent" => {
                require_arity(op, 0)?;
                self.mission_cam_target_agent = -1;
                self.mission_cam_target_agent_use_rotation = false;
                Ok(None)
            }
            // header_operations.py:1068 (mission_cam_set_animation, <anim_id>),
            // anlam low-confidence `~`: recorded literally.
            "mission_cam_set_animation" => {
                require_arity(op, 1)?;
                self.mission_cam_animation = self.read_val(locals, &op.args[0]);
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
            // header_operations.py:363-364 (start_presentation /
            // start_background_presentation, <presentation_id>): the engine
            // shows one presentation at a time, so opening one closes the
            // previous one and destroys its overlays (KNOWLEDGE.md:106,
            // Deney 1). Background starts share the slot with a recorded
            // `presentation_background` flag (guess: the kit only says the
            // background form is for game menus and Native never calls it).
            // Both run the registered on_load trigger body when the host
            // registered one (`Vm::register_presentation`).
            "start_presentation" | "start_background_presentation" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                if id < 0 {
                    return Err(SimError::InvalidValue {
                        op: name.to_owned(),
                        arg: "presentation_id",
                        value: id,
                    });
                }
                self.open_presentation(id, name == "start_background_presentation", depth)?;
                Ok(None)
            }
            // header_operations.py:365 (presentation_set_duration, <duration-in-1/100-seconds>):
            // the kit requires an active presentation; 0 closes it and
            // destroys the overlays it owns. A non-zero duration stays active
            // until replaced, closed, or elapsed in `Vm::presentation_frame`.
            "presentation_set_duration" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                if value < 0 {
                    return Err(SimError::InvalidValue {
                        op: name.to_owned(),
                        arg: "duration",
                        value,
                    });
                }
                if self.current_presentation.is_none() {
                    return Err(SimError::NoActivePresentation { op: name.to_owned() });
                }
                if value == 0 {
                    self.close_presentation();
                } else {
                    self.presentation_duration = value;
                }
                Ok(None)
            }
            // header_operations.py:366 (is_presentation_active, <presentation_id>),
            // condition: true while that presentation owns the active slot.
            "is_presentation_active" => {
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                Ok(Some(self.current_presentation == Some(id)))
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
            // Recorded screen state (see `Overlay`): creations mint sequential
            // ids, write them to the destination, tag the active presentation
            // and layer, and snapshot string/position registers at call time.
            // Signatures follow the kit: header comments plus the optional
            // flags words / mesh pairs Native presentations actually pass
            // (kit-meta/anlam/islemler/ops-02.json, docs/bilgi/UI_ENVANTER.md
            // §3.2). The `cur_tableau_*` cursor family is separate below.
            "create_text_overlay" | "create_button_overlay" | "create_game_button_overlay"
            | "create_in_game_button_overlay" => {
                // dest, string_id, [flags]: Native passes the tf_* word in
                // 349/355 text and 84/86 button calls (`ops-02.json`).
                require_arity_range(op, 2, 3)?;
                let kind = match name {
                    "create_text_overlay" => "text",
                    "create_button_overlay" => "button",
                    "create_game_button_overlay" => "game_button",
                    _ => "in_game_button",
                };
                let text = self.overlay_text(locals, &op.args[1]);
                let flags = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), text, flags, ..Default::default() })
            }
            "create_mesh_overlay" | "create_mesh_overlay_with_item_id" => {
                // dest, mesh_id (or item_id stored in `mesh`).
                require_arity(op, 2)?;
                let kind = if name == "create_mesh_overlay" { "mesh" } else { "mesh_with_item_id" };
                let mesh = self.read_val(locals, &op.args[1]);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), mesh, ..Default::default() })
            }
            "create_image_button_overlay" => {
                // dest, normal mesh, pressed mesh.
                require_arity(op, 3)?;
                let mesh = self.read_val(locals, &op.args[1]);
                let mesh2 = self.read_val(locals, &op.args[2]);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: "image_button".into(), mesh, mesh2, ..Default::default() })
            }
            "create_image_button_overlay_with_tableau_material"
            | "create_mesh_overlay_with_tableau_material" => {
                // dest, mesh_id, tableau_material_id, value; mesh_id -1 asks
                // the engine for the default mesh (hdr-ops comments).
                require_arity(op, 4)?;
                let kind = if name.starts_with("create_image") { "image_button_with_tableau_material" } else { "mesh_with_tableau_material" };
                let mesh = self.read_val(locals, &op.args[1]);
                let mesh2 = self.read_val(locals, &op.args[2]);
                let value = self.read_val(locals, &op.args[3]);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), mesh, mesh2, value, ..Default::default() })
            }
            "create_slider_overlay" | "create_progress_overlay" | "create_number_box_overlay" => {
                // dest, min_value, max_value: the range is stored in
                // `value`/`value2`; max below min is refused.
                require_arity(op, 3)?;
                let kind = match name {
                    "create_slider_overlay" => "slider",
                    "create_progress_overlay" => "progress",
                    _ => "number_box",
                };
                let value = self.read_val(locals, &op.args[1]);
                let value2 = self.read_val(locals, &op.args[2]);
                if value2 < value {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "max_value", value: value2 });
                }
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), value, value2, ..Default::default() })
            }
            "create_check_box_overlay" => {
                // header says only dest, but Native passes (dest, off mesh,
                // on mesh) in 22/22 calls (`ops-02.json`); accept the header
                // form and the Native form (and a partial off mesh).
                require_arity_range(op, 1, 3)?;
                let mesh = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                let mesh2 = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: "check_box".into(), mesh, mesh2, ..Default::default() })
            }
            "create_listbox_overlay" => {
                // header says only dest, but Native passes (dest, string_id,
                // flags) in 4/4 calls (`ops-02.json`: "str_space", 0).
                require_arity_range(op, 1, 3)?;
                let text = op.args.get(1).map(|a| self.overlay_text(locals, a)).unwrap_or_default();
                let flags = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: "listbox".into(), text, flags, ..Default::default() })
            }
            "create_combo_button_overlay" | "create_text_box_overlay"
            | "create_simple_text_box_overlay" | "create_combo_label_overlay" => {
                // dest only (header signature; no Native call passes flags).
                require_arity(op, 1)?;
                let kind = match name {
                    "create_combo_button_overlay" => "combo_button",
                    "create_text_box_overlay" => "text_box",
                    "create_simple_text_box_overlay" => "simple_text_box",
                    _ => "combo_label",
                };
                self.mint_overlay(locals, &op.args[0], name, Overlay { kind: kind.into(), ..Default::default() })
            }
            // Setters operate on live overlays only: an unknown or retired id
            // is `InvalidOverlay`, widget-specific ops check the creation
            // kind, and value ranges follow the kit comments.
            "overlay_set_text" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_for_kind(name, id, overlay_kind_takes_text, "a text-bearing overlay")?.text = text;
                Ok(None)
            }
            "overlay_set_color" | "overlay_set_hilight_color" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let entry = self.overlay_mut(name, id)?;
                if name == "overlay_set_color" {
                    entry.color = v;
                    entry.color_set = true;
                } else {
                    entry.hilight_color = v;
                }
                Ok(None)
            }
            "overlay_set_alpha" | "overlay_set_hilight_alpha" => {
                // header: alpha is one byte (0xAA form); 0..=255.
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                if !(0..=255).contains(&v) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "alpha", value: v });
                }
                let entry = self.overlay_mut(name, id)?;
                if name == "overlay_set_alpha" {
                    entry.alpha = v;
                    entry.alpha_set = true;
                } else {
                    entry.hilight_alpha = v;
                }
                Ok(None)
            }
            "overlay_set_val" => {
                // header: sliders, combo boxes and check boxes; Native also
                // sets listbox, number-box, progress and combo-label values.
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.overlay_for_kind(name, id, overlay_kind_is_value, "a value-bearing overlay")?.value = v;
                Ok(None)
            }
            "overlay_set_additional_render_height" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                self.overlay_mut(name, id)?.additional_render_height = v;
                Ok(None)
            }
            "overlay_set_boundaries" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi = self.read_val(locals, &op.args[2]);
                let entry = self.overlay_for_kind(name, id, overlay_kind_has_range, "a ranged overlay")?;
                if hi < lo {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "max_value", value: hi });
                }
                entry.boundaries = (lo, hi);
                Ok(None)
            }
            "overlay_set_size" | "overlay_set_position" | "overlay_set_area_size"
            | "overlay_set_mesh_rotation" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let preg = self.read_pos_reg(locals, &op.args[1], name)?;
                let pos = self.positions[preg];
                let entry = if name == "overlay_set_mesh_rotation" {
                    self.overlay_for_kind(name, id, overlay_kind_is_mesh, "a mesh overlay")?
                } else {
                    self.overlay_mut(name, id)?
                };
                match name {
                    "overlay_set_size" => entry.size = pos,
                    "overlay_set_position" => entry.position = pos,
                    "overlay_set_area_size" => entry.area_size = pos,
                    _ => entry.mesh_rotation = pos,
                }
                Ok(None)
            }
            "overlay_add_item" => {
                // header: adds an item to the combo box; Native listboxes and
                // combo labels use the same call.
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_for_kind(name, id, overlay_kind_takes_items, "a combo or list overlay")?.items.push(text);
                Ok(None)
            }
            "overlay_set_display" => {
                // header: 1 = show, 0 = hide.
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let v = self.read_val(locals, &op.args[1]);
                let shown = match v {
                    0 => false,
                    1 => true,
                    _ => return Err(SimError::InvalidValue { op: name.to_owned(), arg: "display", value: v }),
                };
                self.overlay_mut(name, id)?.display = shown;
                Ok(None)
            }
            "overlay_set_tooltip" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_mut(name, id)?.tooltip = text;
                Ok(None)
            }
            "overlay_set_material" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let text = self.overlay_text(locals, &op.args[1]);
                self.overlay_mut(name, id)?.material = text;
                Ok(None)
            }
            "overlay_set_container_overlay" => {
                // -1 resets; otherwise the container must be a live overlay
                // distinct from the child (self-parenting is refused).
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let container = self.read_val(locals, &op.args[1]);
                self.overlay_mut(name, id)?;
                if container != -1 {
                    if container == id {
                        return Err(SimError::InvalidValue {
                            op: name.to_owned(),
                            arg: "container_overlay_id",
                            value: container,
                        });
                    }
                    if !self.overlays.contains_key(&container) {
                        return Err(SimError::InvalidOverlay { op: name.to_owned(), id: container });
                    }
                }
                self.overlays.get_mut(&id).expect("checked above").container = container;
                Ok(None)
            }
            "overlay_obtain_focus" => {
                // header: works for text boxes only; focus moves to this one.
                require_arity(op, 1)?;
                let id = self.read_val(locals, &op.args[0]);
                self.overlay_for_kind(name, id, overlay_kind_is_focusable, "a text box overlay")?;
                for entry in self.overlays.values_mut() {
                    entry.focus = false;
                }
                self.overlays.get_mut(&id).expect("checked above").focus = true;
                Ok(None)
            }
            "overlay_get_position" => {
                require_arity(op, 2)?;
                let preg = self.read_pos_reg(locals, &op.args[0], name)?;
                let id = self.read_val(locals, &op.args[1]);
                let pos = self
                    .overlays
                    .get(&id)
                    .ok_or_else(|| SimError::InvalidOverlay { op: name.to_owned(), id })?
                    .position;
                self.positions[preg] = pos;
                Ok(None)
            }
            "overlay_animate_to_color" | "overlay_animate_to_alpha"
            | "overlay_animate_to_highlight_color" | "overlay_animate_to_highlight_alpha" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                let target = self.read_val(locals, &op.args[2]);
                if duration < 0 {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "duration", value: duration });
                }
                let what = match name {
                    "overlay_animate_to_color" => "color",
                    "overlay_animate_to_alpha" => "alpha",
                    "overlay_animate_to_highlight_color" => "highlight_color",
                    _ => "highlight_alpha",
                };
                if matches!(what, "alpha" | "highlight_alpha") && !(0..=255).contains(&target) {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "alpha", value: target });
                }
                self.overlay_mut(name, id)?.animate = Some((what.to_owned(), duration, target, 0));
                Ok(None)
            }
            "overlay_animate_to_size" | "overlay_animate_to_position" => {
                require_arity(op, 3)?;
                let id = self.read_val(locals, &op.args[0]);
                let duration = self.read_val(locals, &op.args[1]);
                if duration < 0 {
                    return Err(SimError::InvalidValue { op: name.to_owned(), arg: "duration", value: duration });
                }
                let preg = self.read_pos_reg(locals, &op.args[2], name)?;
                let pos = self.positions[preg];
                let what = if name == "overlay_animate_to_size" { "size" } else { "position" };
                self.overlay_mut(name, id)?.animate = Some((what.to_owned(), duration, pos.x_um, pos.y_um));
                Ok(None)
            }
            "set_container_overlay" => {
                // -1 resets; any other value must be a live overlay id.
                require_arity(op, 1)?;
                let container = self.read_val(locals, &op.args[0]);
                if container != -1 && !self.overlays.contains_key(&container) {
                    return Err(SimError::InvalidOverlay { op: name.to_owned(), id: container });
                }
                self.container_overlay = container;
                Ok(None)
            }
            "show_object_details_overlay" => {
                // header: 0 = hide, 1 = show.
                require_arity(op, 1)?;
                let v = self.read_val(locals, &op.args[0]);
                self.object_details_visible = match v {
                    0 => false,
                    1 => true,
                    _ => return Err(SimError::InvalidValue { op: name.to_owned(), arg: "value", value: v }),
                };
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

            // === V07 scene item, spawned item & prop timer/position ops ===
            // header_operations.py:923 (scene_item_get_num_instances, <destination>,
            // <item_id>): count of static scene item placements seeded per item
            // (scene .sco placement is host data; an unseeded item reads 0).
            "scene_item_get_num_instances" | "scene_spawned_item_get_num_instances" => {
                require_arity(op, 2)?;
                let item = self.read_val(locals, &op.args[1]);
                let count = if name == "scene_item_get_num_instances" {
                    self.scene_item_positions.get(&item).map_or(0, |v| v.len() as i64)
                } else {
                    self.scene_spawned_item_positions.get(&item).map_or(0, |v| v.len() as i64)
                };
                self.write_val(locals, &op.args[0], count, name)?;
                Ok(None)
            }
            // header_operations.py:924 (scene_item_get_instance, <destination>,
            // <item_id>, <instance_no>): can-fail condition (`header_operations.py:1884`).
            // In range it writes the item's prop handle (which prop_instance_get_position
            // reads, module_scripts.py:46389-46390) and passes; out of range / unseen
            // item fails without touching the destination (guess: can-fail op leaves
            // its destination unwritten on failure).
            "scene_item_get_instance" => {
                require_arity(op, 3)?;
                let item = self.read_val(locals, &op.args[1]);
                let instance_no = self.read_val(locals, &op.args[2]);
                let Some(&handle) = self.scene_item_handles.get(&(item, instance_no)) else {
                    return Ok(Some(false));
                };
                self.write_val(locals, &op.args[0], handle, name)?;
                Ok(Some(true))
            }
            // header_operations.py:926 (scene_spawned_item_get_instance, <destination>,
            // <item_id>, <instance_no>): property_get, NOT in can_fail_operations
            // (anlam note); in range writes the spawned item's prop handle; out of
            // range / unseen writes 0 (invalid handle, never minted) (guess).
            "scene_spawned_item_get_instance" => {
                require_arity(op, 3)?;
                let item = self.read_val(locals, &op.args[1]);
                let instance_no = self.read_val(locals, &op.args[2]);
                let handle = self
                    .scene_spawned_item_handles
                    .get(&(item, instance_no))
                    .copied()
                    .unwrap_or(0);
                self.write_val(locals, &op.args[0], handle, name)?;
                Ok(None)
            }
            // header_operations.py:886 (scene_prop_enable_after_time, <scene_prop_id>,
            // <value>): recorded on the prop instance as (raw value, due mission ms).
            // Meaning confidence is low (`d`); see PropInstance::enable_after.
            "scene_prop_enable_after_time" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let value = self.read_val(locals, &op.args[1]);
                let due = self.mission_clock_ms.saturating_add(value.saturating_mul(10));
                self.prop_entry(id).enable_after = Some((value, due));
                Ok(None)
            }
            // header_operations.py:887 (scene_prop_has_agent_on_it, <scene_prop_id>,
            // <agent_id>): condition, can-fail; terrain collision geometry is
            // engine-owned and the sim carries only Pos records, so "on it" stands
            // in as the agent's recorded position equalling the prop's recorded
            // x/y/z (rotation ignored), both records present (guess).
            "scene_prop_has_agent_on_it" => {
                require_arity(op, 2)?;
                let id = self.read_val(locals, &op.args[0]);
                let agent = self.read_val(locals, &op.args[1]);
                let on_it = match (self.prop_instances.get(&id), self.agent_positions.get(&agent)) {
                    (Some(prop), Some(agent_pos)) => {
                        prop.position.x_um == agent_pos.x_um
                            && prop.position.y_um == agent_pos.y_um
                            && prop.position.z_um == agent_pos.z_um
                    }
                    _ => false,
                };
                Ok(Some(on_it))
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
                let count = self
                    .prop_instances
                    .values()
                    .filter(|p| p.origin == PropOrigin::SceneProp && p.kind == kind)
                    .count() as i64;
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
                    .filter(|(_, p)| p.origin == PropOrigin::SceneProp && p.kind == old_kind)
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

            // === V05 text, dialog, tutorial & talk-info ops (recorded dispatch) ===
            // Nothing is drawn and no network request is made: each op resolves
            // its text operand (string register / literal / symbolic id, with
            // the same quick-string formatting as display_message) and records
            // the dispatch. Optional ranges follow the kit and the shorter
            // forms Native and mod code really call (tests/text_ops.rs).
            // header_operations.py:502 (dialog_box, <text_string_id>,
            // <title_string_id>); tutorial_box (:501) is its deprecated alias on
            // the same code 1120. The one-argument call omits the title
            // (mods/13-catplomacy/module_triggers.py:34) and records it empty.
            "dialog_box" | "tutorial_box" => {
                require_arity_range(op, 1, 2)?;
                let text = self.text_operand(&op.args[0]);
                let title = op.args.get(1).map(|a| self.text_operand(a)).unwrap_or_default();
                self.dialog_boxes.push(DialogBoxRecord { text, title });
                Ok(None)
            }
            // header_operations.py:503 (question_box, <string_id>,
            // [<yes_string_id>], [<no_string_id>])
            "question_box" => {
                require_arity_range(op, 1, 3)?;
                let text = self.text_operand(&op.args[0]);
                let yes = op.args.get(1).map(|a| self.text_operand(a));
                let no = op.args.get(2).map(|a| self.text_operand(a));
                self.question_boxes.push(QuestionBoxRecord { text, yes, no });
                Ok(None)
            }
            // header_operations.py:504 (tutorial_message, <string_id>, <color>,
            // <auto_close_time>): "#set string_id = -1 for hiding the message".
            // Native calls it with just -1 to hide (module_dialogs.py:545), so
            // 1..=3 args are accepted; an omitted color/auto_close_time records 0
            // (guess). A numeric -1 hides; any other operand is the message text.
            "tutorial_message" => {
                require_arity_range(op, 1, 3)?;
                let hide = match &op.args[0] {
                    Arg::Int(-1) => true,
                    Arg::Local(_) | Arg::Global(_) | Arg::Reg(_) => {
                        self.read_val(locals, &op.args[0]) == -1
                    }
                    _ => false,
                };
                if hide {
                    self.tutorial_message = None;
                } else {
                    let text = self.text_operand(&op.args[0]);
                    let color = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0);
                    let auto_close_time = op.args.get(2).map(|a| self.read_val(locals, a)).unwrap_or(0);
                    self.tutorial_message = Some(TutorialMessageState { text, color, auto_close_time });
                }
                Ok(None)
            }
            // header_operations.py:505 (tutorial_message_set_position, <position_x>, <position_y>):
            // screen coordinates recorded literally.
            "tutorial_message_set_position" => {
                require_arity(op, 2)?;
                let x = self.read_val(locals, &op.args[0]);
                let y = self.read_val(locals, &op.args[1]);
                self.tutorial_message_position = (x, y);
                Ok(None)
            }
            // header_operations.py:506 (tutorial_message_set_size, <size_x>, <size_y>)
            "tutorial_message_set_size" => {
                require_arity(op, 2)?;
                let x = self.read_val(locals, &op.args[0]);
                let y = self.read_val(locals, &op.args[1]);
                self.tutorial_message_size = (x, y);
                Ok(None)
            }
            // header_operations.py:507 (tutorial_message_set_center_justify, <val>):
            // "#set not 0 for center justify, 0 for not center justify".
            "tutorial_message_set_center_justify" => {
                require_arity(op, 1)?;
                let val = self.read_val(locals, &op.args[0]);
                self.tutorial_message_center_justify = val != 0;
                Ok(None)
            }
            // header_operations.py:508 (tutorial_message_set_background, <value>):
            // "#1 = on, 0 = off, default is off".
            "tutorial_message_set_background" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.tutorial_message_background = value != 0;
                Ok(None)
            }
            // header_operations.py:480 (display_debug_message, <string_id>,
            // [hex_colour_code]): debug channel; recorded separately from the
            // on-screen `messages` and the log-window `log_messages`.
            "display_debug_message" => {
                require_arity_range(op, 1, 2)?;
                let msg = self.text_operand(&op.args[0]);
                let color = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0xFFFFFF);
                self.debug_messages.push((msg, color));
                Ok(None)
            }
            // header_operations.py:483 (set_show_messages, <value>):
            // "#0 disables window messages 1 re-enables them" (default enabled).
            // Recorded as a flag; the recorded message channels are not filtered
            // (dispatch recording, guess).
            "set_show_messages" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.show_messages = value != 0;
                Ok(None)
            }
            // header_operations.py:510 (set_tooltip_text, <string_id>): the kit
            // gives no comment; record the resolved tooltip text.
            "set_tooltip_text" => {
                require_arity(op, 1)?;
                let text = self.text_operand(&op.args[0]);
                self.tooltip_text = Some(text);
                Ok(None)
            }
            // header_operations.py:130 (send_message_to_url, <string_id>,
            // <encode_url>): external HTTP call, not made by the offline sim.
            // Recorded dispatch `(url_text, encode_url != 0)`. Mods call the
            // one-argument form (mods/05-persistent-world/module_scripts.py:3830).
            "send_message_to_url" => {
                require_arity_range(op, 1, 2)?;
                let url = self.text_operand(&op.args[0]);
                let encode = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0) != 0;
                self.url_requests.push((url, encode));
                Ok(None)
            }
            // header_operations.py:1070 (talk_info_show, <hide_or_show>): 0 hide,
            // 1 show; non-zero shows.
            "talk_info_show" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.talk_info_visible = value != 0;
                Ok(None)
            }
            // header_operations.py:1071 (talk_info_set_relation_bar, <value>):
            // "value between -100 to 100, enter an invalid value to hide the bar".
            "talk_info_set_relation_bar" => {
                require_arity(op, 1)?;
                let value = self.read_val(locals, &op.args[0]);
                self.talk_info_relation_bar = (-100..=100).contains(&value).then_some(value);
                Ok(None)
            }
            // header_operations.py:1072 (talk_info_set_line, <line_no>, <string_no>):
            // the second operand is a string register (Native: s61/s62/s63,
            // module_scripts.py:14039-14042). Snapshots the register into the line.
            "talk_info_set_line" => {
                require_arity(op, 2)?;
                let line_no = self.read_val(locals, &op.args[0]);
                let sreg = self.read_str_reg(locals, &op.args[1], name)?;
                let text = self.strings[sreg].clone();
                self.talk_info_lines.insert(line_no, text);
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
            other => match self.exec_v09(op, locals)? {
                Some(result) => Ok(result),
                None => Err(SimError::UnsupportedOp(other.to_owned())),
            },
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

    /// Removes up to `number` members of `troop` from `party`, taking wounded
    /// members first (the inverse of `party_remove_members`' healthy-first
    /// shrink). Returns the count actually removed.
    fn roster_remove_wounded_first(&mut self, party: i64, troop: i64, number: i64) -> i64 {
        if number <= 0 {
            return 0;
        }
        let Some(list) = self.party_member_stacks.get_mut(&party) else { return 0 };
        let Some(idx) = list.iter().position(|s| s.troop == troop) else { return 0 };
        let removed = number.min(list[idx].count);
        list[idx].count -= removed;
        list[idx].wounded = list[idx].wounded.saturating_sub(removed).max(0).min(list[idx].count);
        if list[idx].count == 0 {
            list.remove(idx);
        }
        removed
    }

    /// Free room in the host-seeded capacity for `party`: capacity minus the
    /// recorded roster total, floored at 0 (`companions` picks the member
    /// capacity and total; otherwise prisoners).
    fn party_free_capacity(&self, party: i64, companions: bool) -> i64 {
        let st = self.party_state(party);
        let capacity = if companions { st.companion_capacity } else { st.prisoner_capacity };
        let used = self.roster_total(!companions, party);
        capacity.saturating_sub(used).max(0)
    }

    /// Clears `party`'s recorded battle record and any reciprocal pair link
    /// pointing at it (both sides lose their opponent and quick-attach side).
    fn clear_battle_pair(&mut self, party: i64) {
        let opponent = self.party_states.get(&party).map_or(-1, |s| s.battle_opponent);
        if let Some(st) = self.party_states.get_mut(&party) {
            st.battle_opponent = -1;
            st.battle_side = None;
        }
        let mut pointing: Vec<i64> = self
            .party_states
            .iter()
            .filter(|(p, s)| **p != party && s.battle_opponent == party)
            .map(|(p, _)| *p)
            .collect();
        if opponent != -1 && opponent != party {
            pointing.push(opponent);
        }
        for p in pointing {
            if let Some(st) = self.party_states.get_mut(&p)
                && st.battle_opponent == party {
                    st.battle_opponent = -1;
                    st.battle_side = None;
                }
        }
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

    /// Rebuilds the `Vm::troop_items` compatibility mirror of `troop`'s
    /// inventory: `(item, modifier)` per occupied slot, in slot order.
    pub(crate) fn sync_troop_items(&mut self, troop: i64) {
        let items: Vec<(i64, i64)> = self
            .troop_states
            .get(&troop)
            .map(|st| {
                st.inventory
                    .iter()
                    .filter(|(_, slot)| slot.item >= 0)
                    .map(|(_, slot)| (slot.item, slot.modifier))
                    .collect()
            })
            .unwrap_or_default();
        if items.is_empty() {
            self.troop_items.remove(&troop);
        } else {
            self.troop_items.insert(troop, items);
        }
    }

    /// The occupied inventory slot `slot_no` of `troop`, or `None` when the
    /// slot is negative, out of the troop's capacity, absent or empty.
    fn troop_slot(&self, troop: i64, slot_no: i64) -> Option<TroopInventorySlot> {
        if slot_no < 0 {
            return None;
        }
        let st = self.troop_states.get(&troop)?;
        if slot_no >= st.inventory_capacity {
            return None;
        }
        st.inventory.get(&slot_no).copied().filter(|slot| slot.item >= 0)
    }

    /// Adds one stack to the first free backpack slot
    /// (`TROOP_EQUIPMENT_SLOTS..inventory_capacity`) of `troop`; returns the
    /// slot number written, or `None` when the item is negative, the amount is
    /// non-positive, or no backpack slot is free. Rebuilds the mirror.
    fn troop_inventory_add(
        &mut self,
        troop: i64,
        item: i64,
        modifier: i64,
        amount: i64,
        max_amount: i64,
    ) -> Option<i64> {
        if item < 0 || amount <= 0 {
            return None;
        }
        let capacity = self
            .troop_states
            .get(&troop)
            .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
        let st = self.troop_states.entry(troop).or_default();
        let mut free = None;
        for slot_no in TROOP_EQUIPMENT_SLOTS..capacity {
            let occupied = st.inventory.get(&slot_no).is_some_and(|slot| slot.item >= 0);
            if !occupied {
                free = Some(slot_no);
                break;
            }
        }
        if let Some(slot_no) = free {
            st.inventory.insert(slot_no, TroopInventorySlot { item, modifier, amount, max_amount });
        }
        if free.is_some() {
            self.sync_troop_items(troop);
        }
        free
    }

    /// Writes `item` into absolute slot `slot_no`: a negative value clears the
    /// slot, a different item id resets modifier/amount (0/1/1), the same id
    /// keeps them; out-of-range slot numbers are ignored. Rebuilds the mirror.
    fn troop_set_inventory_slot(&mut self, troop: i64, slot_no: i64, item: i64) {
        if slot_no < 0 {
            return;
        }
        let capacity = self
            .troop_states
            .get(&troop)
            .map_or(TROOP_INVENTORY_CAPACITY, |s| s.inventory_capacity);
        if slot_no >= capacity {
            return;
        }
        let st = self.troop_states.entry(troop).or_default();
        if item < 0 {
            st.inventory.remove(&slot_no);
        } else {
            let same = st.inventory.get(&slot_no).is_some_and(|slot| slot.item == item);
            if !same {
                st.inventory.insert(
                    slot_no,
                    TroopInventorySlot { item, modifier: 0, amount: 1, max_amount: 1 },
                );
            }
        }
        self.sync_troop_items(troop);
    }

    /// Stable compaction of `troop`'s occupied slots inside each inventory
    /// region (equipment `0..TROOP_EQUIPMENT_SLOTS`, then backpack
    /// `TROOP_EQUIPMENT_SLOTS..capacity`), preserving relative slot order.
    fn troop_sort_inventory(&mut self, troop: i64) {
        {
            let Some(st) = self.troop_states.get_mut(&troop) else { return };
            let capacity = st.inventory_capacity;
            let old = std::mem::take(&mut st.inventory);
            let mut equipment: Vec<TroopInventorySlot> = Vec::new();
            let mut backpack: Vec<TroopInventorySlot> = Vec::new();
            for (slot_no, slot) in old {
                if slot.item < 0 || slot_no < 0 || slot_no >= capacity {
                    continue;
                }
                if slot_no < TROOP_EQUIPMENT_SLOTS {
                    equipment.push(slot);
                } else {
                    backpack.push(slot);
                }
            }
            for (i, slot) in equipment.into_iter().enumerate() {
                let target = i as i64;
                if target < capacity {
                    st.inventory.insert(target, slot);
                }
            }
            for (i, slot) in backpack.into_iter().enumerate() {
                let target = TROOP_EQUIPMENT_SLOTS + i as i64;
                if target < capacity {
                    st.inventory.insert(target, slot);
                }
            }
        }
        self.sync_troop_items(troop);
    }

    /// Subtracts `damage` from `agent`'s recorded hit points (floor 0) and marks
    /// it dead/wounded when hp reaches 0 (guess); returns the damage actually
    /// applied. Used by the `agent_deliver_damage_to_agent*` pair.
    fn apply_agent_damage(&mut self, agent: i64, damage: i64) -> i64 {
        if damage <= 0 {
            return 0;
        }
        let st = self.agent_state_mut(agent);
        let before = st.hp.max(0);
        // `.max(0)`: explicit floor, matching the rest of this file's saturating
        // subtracts (the local toolchain's saturating_sub underflows here).
        let after = before.saturating_sub(damage).max(0);
        st.hp = after;
        if after == 0 {
            st.alive = false;
            st.wounded = true;
        }
        before - after
    }

    /// Places `item` into `agent`'s 8 item slots for `agent_equip_item`: armor
    /// types (`itp_type_*_armor` 12..=15) take their fixed slots 4..=7; every
    /// other known or unseeded type needs an empty weapon slot 0..=3. The
    /// optional `slot_no` is the kit's 1-based weapon slot 1..=4 (armor ignores
    /// it; out-of-range hints are ignored). Returns whether a slot was written
    /// (guess; the kit only says a weapon needs an empty weapon slot).
    fn agent_equip_item(&mut self, agent: i64, item: i64, slot_no: Option<i64>, modifier: i64) -> bool {
        if item < 0 {
            return false;
        }
        let item_type = self.item_types.get(&item).copied();
        if matches!(item_type, Some(ITP_TYPE_HORSE) | Some(ITP_TYPE_ANIMAL)) {
            return false;
        }
        let armor_slot = match item_type {
            Some(ITP_TYPE_HEAD_ARMOR) => Some(4usize),
            Some(ITP_TYPE_BODY_ARMOR) => Some(5),
            Some(ITP_TYPE_FOOT_ARMOR) => Some(6),
            Some(ITP_TYPE_HAND_ARMOR) => Some(7),
            _ => None,
        };
        let st = self.agent_states.entry(agent).or_default();
        if let Some(idx) = armor_slot {
            st.item_slots[idx] = item;
            st.item_modifiers[idx] = modifier;
            return true;
        }
        let idx = match slot_no {
            Some(s) if (1..=AGENT_WEAPON_SLOTS).contains(&s) => {
                let idx = (s - 1) as usize;
                if st.item_slots[idx] >= 0 {
                    return false;
                }
                idx
            }
            Some(_) => return false,
            None => match (0..AGENT_WEAPON_SLOTS as usize).find(|&i| st.item_slots[i] < 0) {
                Some(i) => i,
                None => return false,
            },
        };
        st.item_slots[idx] = item;
        st.item_modifiers[idx] = modifier;
        true
    }

    /// Ammo recorded for the item in item slot `slot_no` of `agent`
    /// (`agent_get_ammo_for_slot` / `agent_get_item_cur_ammo`); 0 when the slot
    /// is empty, out of range or the item has no recorded ammo.
    fn agent_ammo_in_slot(&self, agent: i64, slot_no: i64) -> i64 {
        usize::try_from(slot_no)
            .ok()
            .filter(|&i| i < AGENT_ITEM_SLOTS)
            .and_then(|i| {
                let st = self.agent_states.get(&agent)?;
                let item = st.item_slots[i];
                (item >= 0).then(|| st.ammo_by_item.get(&item).copied().unwrap_or(0))
            })
            .unwrap_or(0)
    }

    /// The unpacked [`crate::ItemStats`] of `item`, or zero stats for an
    /// unseeded id.
    fn item_stats_of(&self, item: i64) -> crate::ItemStats {
        self.item_stats.get(&item).copied().unwrap_or_default()
    }

    /// `item_flags` view for `item_has_property`: the seeded record flags
    /// OR the low-byte type from `item_types` (the kit stores the type in
    /// the low byte of `item_flags`, `header_items.py:13-32`,
    /// `kit-meta/records/items.toml:30-39`), so a host seeding only
    /// `item_type` still answers `itp_type_*` property tests.
    fn item_flags_of(&self, item: i64) -> i64 {
        let flags = self.item_flags.get(&item).copied().unwrap_or(0);
        let type_byte = self.item_types.get(&item).copied().unwrap_or(0) & 0xff;
        flags | type_byte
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

    pub(crate) fn read_val(&mut self, locals: &BTreeMap<String, i64>, arg: &Arg) -> i64 {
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
                put(locals, name, val);
                Ok(())
            }
            Arg::Global(name) => {
                put(&mut self.globals, name, val);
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

    /// Mints the next overlay id, tags it with its layer (creation order),
    /// owning presentation, shown state and active container, writes the id
    /// to the creation op's destination argument, and only then stores the
    /// record: a refused destination consumes no id and leaves no overlay.
    fn mint_overlay(
        &mut self,
        locals: &mut BTreeMap<String, i64>,
        dest: &Arg,
        op: &str,
        mut overlay: Overlay,
    ) -> Result<Option<bool>, SimError> {
        let id = self.next_overlay_id;
        overlay.layer = id;
        overlay.presentation = self.current_presentation;
        overlay.container = self.container_overlay;
        overlay.display = true;
        self.write_val(locals, dest, id, op)?;
        self.next_overlay_id = id.wrapping_add(1);
        self.overlays.insert(id, overlay);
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

    /// The live overlay for `id`, or `InvalidOverlay` when it was never minted
    /// or was removed with its closed presentation.
    fn overlay_mut(&mut self, op: &str, id: i64) -> Result<&mut Overlay, SimError> {
        self.overlays
            .get_mut(&id)
            .ok_or_else(|| SimError::InvalidOverlay { op: op.to_owned(), id })
    }

    /// The live overlay for `id` after checking its creation kind with
    /// `allowed`; unknown ids are `InvalidOverlay`, wrong kinds are
    /// `OverlayKindMismatch`.
    fn overlay_for_kind(
        &mut self,
        op: &str,
        id: i64,
        allowed: fn(&str) -> bool,
        expected: &'static str,
    ) -> Result<&mut Overlay, SimError> {
        let kind = match self.overlays.get(&id) {
            Some(entry) => entry.kind.clone(),
            None => return Err(SimError::InvalidOverlay { op: op.to_owned(), id }),
        };
        if !allowed(&kind) {
            return Err(SimError::OverlayKindMismatch {
                op: op.to_owned(),
                id,
                kind,
                expected,
            });
        }
        Ok(self.overlays.get_mut(&id).expect("checked above"))
    }

    /// The text an overlay string argument names right now: a string
    /// register's current contents (`s12`), or a literal/resolved string
    /// formatted like `troop_set_name` does.
    /// Resolves a string operand the way Native stores names/extra text: a
    /// register name (`sN`) copies that string register verbatim; everything
    /// else is expanded through the quick-string formatter (`@` prefix
    /// stripped, `{regN}` / `{sN}` interpolated). A symbolic string id such as
    /// `str_empty_string` has no table in the sim, so it stays its own text,
    /// like the existing `troop_set_name`/`str_store_string` handling.
    fn text_operand(&self, arg: &Arg) -> String {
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

/// Calendar text for `str_store_date` (`header_operations.py:1312`): the
/// campaign clock plus an hour offset.
///
/// The calendar follows Native's own date hook `script_game_get_date_text`
/// (`module_scripts.py:4380-4467`): day 0 is 23 March 1257, months step by
/// their lengths and a year divisible by 4 is a leap year (no century
/// exception). Month names come from `module_strings.py:253-264` ("March
/// {reg1}, {reg2}"). The exact text `str_store_date` itself builds is not
/// evidenced in the kit (guess: "Month D, YYYY", no leading zero); negative
/// offsets step backwards by whole days.
fn sim_date_text(current_hours: i64, add_hours: i64) -> String {
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    fn days_before_year(year: i128) -> i128 {
        let n = year - 1;
        365 * n + n.div_euclid(4)
    }
    fn is_leap(year: i128) -> bool {
        year.rem_euclid(4) == 0
    }
    fn month_length(year: i128, month: usize) -> i128 {
        match month {
            1 => {
                if is_leap(year) {
                    29
                } else {
                    28
                }
            }
            3 | 5 | 8 | 10 => 30,
            _ => 31,
        }
    }
    let total_hours = current_hours as i128 + add_hours as i128;
    let day_offset = total_hours.div_euclid(24);
    // Native's base: 1257-03-23 (day 0). Absolute day number counts from year 1.
    let base_year = 1257i128;
    let mut base = days_before_year(base_year);
    for month in 0..2 {
        base += month_length(base_year, month);
    }
    base += 23 - 1;
    let target = base + day_offset;
    // Estimate the year with the Julian average 1461/4 days per year, then
    // correct exactly so `days_before_year(year) <= target < days_before_year(year+1)`.
    let mut year = ((target + 1) * 4 / 1461).max(1);
    let mut start = days_before_year(year);
    while start > target {
        year -= 1;
        start = days_before_year(year);
    }
    loop {
        let next = days_before_year(year + 1);
        if target < next {
            break;
        }
        year += 1;
        start = next;
    }
    let mut day_of_year = target - start;
    let mut month = 0usize;
    while month < 11 {
        let len = month_length(year, month);
        if day_of_year < len {
            break;
        }
        day_of_year -= len;
        month += 1;
    }
    format!("{} {}, {}", MONTHS[month], day_of_year + 1, year)
}

/// In-place percent-encoding for `str_encode_url` (`header_operations.py:1324`).
/// The unreserved RFC 3986 bytes (`A-Z`, `a-z`, `0-9`, `-`, `.`, `_`, `~`) pass
/// through; every other UTF-8 byte becomes `%XX` with uppercase hex (guess:
/// exact character set/case is not evidenced in the kit, the meaning is `d`/`~`).
fn encode_url_component(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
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
                3 => ">=3",
                4 => ">=4",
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
                (2, 4) => "2..=4",
                (3, 4) => "3..=4",
                (4, 5) => "4..=5",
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
        assert_eq!(classified.len(), 1061, "the 35 classes classify 1061 names");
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
        assert!(vm.run_ops(&[o("create_combo_button_overlay", vec![g("combo")])]).unwrap());
        let combo = vm.global("combo");
        assert_eq!(combo, 3, "ids mint sequentially");
        assert_eq!((vm.overlays[&combo].layer, vm.overlays[&combo].presentation), (3, None));
        // Setters snapshot registers at call time.
        assert!(vm
            .run_ops(&[
                o("overlay_set_position", vec![g("title"), Arg::Name("pos1".into())]),
                o("overlay_set_text", vec![g("title"), Arg::Name("s1".into())]),
                o("overlay_set_val", vec![g("vol"), Arg::Int(42)]),
                o("overlay_add_item", vec![g("combo"), Arg::Name("s1".into())]),
                o("overlay_set_display", vec![g("title"), Arg::Int(0)]),
            ])
            .unwrap());
        let title_rec = &vm.overlays[&title];
        assert_eq!((title_rec.position.x_um, title_rec.position.y_um), (3_000_000, 4_000_000));
        assert!(!title_rec.display);
        assert_eq!(vm.overlays[&vol].value, 42);
        assert_eq!(vm.overlays[&combo].items, vec!["Merhaba".to_owned()]);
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
