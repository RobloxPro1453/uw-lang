//! Shared by the core tests that go through the real parser: a small inline atlas (the tests must not
//! depend on a kit dump) and lowering helpers.
#![allow(dead_code)]

use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};
use uw_core::{parse, Error, Lowered};

fn op_entry(name: &str, code: u32, lhs: bool, can_fail: bool) -> String {
    format!(
        r#"{{"name": "{name}", "code": {code}, "line": null, "signature": "", "lhs": {lhs}, "can_fail": {can_fail}, "global_lhs": {lhs}}}"#
    )
}

pub fn atlas() -> Atlas {
    let lhs = [
        "assign",
        "val_add",
        "val_sub",
        "val_mul",
        "val_div",
        "val_clamp",
        "val_min",
        "val_max",
        "store_add",
        "store_sub",
        "store_mul",
        "store_div",
        "store_script_param",
        "store_script_param_1",
        "get_player_agent_no",
        "agent_get_slot",
        "store_current_hours",
        "store_time_of_day",
        "store_current_scene",
        "store_mission_timer_c_msec",
        "position_get_x",
        "position_get_y",
        "position_get_z",
        "val_abs",
        "get_distance_between_positions",
        "store_agent_hit_points",
        "create_mesh_overlay",
        "create_text_overlay",
        "store_troop_gold",
        "agent_get_team",
        "party_get_num_companions",
        "troop_get_slot",
        "store_random_in_range",
        "create_button_overlay",
        "store_trigger_param_1",
        "agent_get_troop_id",
        "party_stack_get_troop_id",
        "party_stack_get_size",
        "party_get_num_companion_stacks",
        "get_distance_between_positions_in_meters",
        "party_get_icon",
        "agent_get_horse",
        // a getter whose one object is not its subject (`game.character_level(troop.player)`)
        "store_character_level",
        // remainder and bit operations (B3.7)
        "store_mod",
        "store_and",
        "store_or",
        "val_mod",
        "val_lshift",
        "val_rshift",
        // a position's rotation around z (B2.6)
        "position_get_rotation_around_z",
        // player_* / team_* getters (Tur27 wave 42)
        "player_get_agent_id",
        "player_get_banner_id",
        "player_get_death_count",
        "player_get_gender",
        "player_get_gold",
        "player_get_is_muted",
        "player_get_item_id",
        "player_get_kill_count",
        "player_get_ping",
        "player_get_score",
        "player_get_slot",
        "player_get_team_no",
        "player_get_troop_id",
        "player_get_unique_id",
        "player_get_value_of_original_items",
        "team_get_bot_death_count",
        "team_get_bot_kill_count",
        "team_get_faction",
        "team_get_gap_distance",
        "team_get_hold_fire_order",
        "team_get_kill_count",
        "team_get_leader",
        "team_get_movement_order",
        "team_get_riding_order",
        "team_get_score",
        "team_get_slot",
        "team_get_weapon_usage_order",
        // bare player/team identity (Tur27 wave 42)
        "multiplayer_get_my_player",
        "multiplayer_get_my_team",
        // remaining miscellaneous getters (Tur27 wave 43)
        "party_get_ignore_with_player_party",
        "scene_spawned_item_get_instance",
        "store_trigger_param",
        // shared slot families (party space get, view/lowering tests)
        "party_get_slot",
    ];
    let conds = [
        "str_is_empty",
        "eq",
        "neq",
        "lt",
        "le",
        "gt",
        "ge",
        "key_is_down",
        "key_clicked",
        "game_key_is_down",
        "game_key_clicked",
        "is_presentation_active",
        "agent_is_alive",
        "troop_is_hero",
        "is_between",
        // a kit operation with several results that can fail (tuples, B2.7)
        "cast_ray",
        // player_* / team_* conditions (Tur27 wave 42)
        "player_has_item",
        "player_is_active",
        "player_is_admin",
        "player_is_busy_with_menus",
        "player_item_slot_is_picked_up",
        "player_slot_eq",
        "player_slot_ge",
        "team_slot_eq",
        "team_slot_ge",
        // remaining miscellaneous conditions (Tur27 wave 43)
        "main_party_has_troop",
        "scene_item_get_instance",
        // shared slot-family tests (view slot_eq/ge rendering)
        "party_slot_eq",
        "party_slot_ge",
    ];
    let plain = [
        "try_begin",
        "else_try",
        "try_end",
        "try_for_range",
        "try_for_range_backwards",
        "try_for_agents",
        "try_for_parties",
        "try_for_players",
        "troop_set_slot",
        "display_message",
        "set_trigger_result",
        "agent_set_slot",
        "agent_set_speed_modifier",
        "call_script",
        "troop_set_name",
        "set_fixed_point_multiplier",
        "position_set_x",
        "position_set_y",
        "overlay_set_position",
        "overlay_set_size",
        "overlay_set_color",
        "overlay_set_alpha",
        "overlay_set_display",
        "overlay_set_text",
        "start_presentation",
        "presentation_set_duration",
        "agent_get_speed",
        "init_position",
        "agent_set_hit_points",
        // the start flow (D4b)
        "str_store_string",
        "troop_set_face_keys",
        "player_set_face_keys",
        "party_relocate_near_party",
        "set_jump_mission",
        "jump_to_scene",
        "change_screen_mission",
        "change_screen_map",
        "troop_raise_attribute",
        "jump_to_menu",
        // text values (D5)
        "str_store_troop_name",
        "str_store_party_name",
        "str_store_date",
        "party_set_name",
        "str_clear",
        "str_store_string_reg",
        "str_encode_url",
        // a reader and a writer sharing one word (K-SİMGE)
        "party_set_icon",
        // kit operations with several results (tuples, B2.7)
        "get_scene_boundaries",
        "mouse_get_world_projection",
        // positions (B2.6)
        "agent_get_position",
        "position_set_z",
        "position_rotate_z",
        "copy_position",
        "position_move_x",
        "position_move_y",
        // player_* / team_* setters and methods (Tur27 wave 42)
        "player_add_spawn_item",
        "player_control_agent",
        "player_save_picked_up_items_for_next_spawn",
        "player_set_death_count",
        "player_set_gold",
        "player_set_is_admin",
        "player_set_is_muted",
        "player_set_kill_count",
        "player_set_score",
        "player_set_slot",
        "player_set_team_no",
        "player_set_troop_id",
        "player_spawn_new_agent",
        "ban_player_using_saved_ban_info",
        "team_give_order",
        "team_get_order_position",
        "team_set_bot_death_count",
        "team_set_bot_kill_count",
        "team_set_faction",
        "team_set_leader",
        "team_set_order_listener",
        "team_set_order_position",
        "team_set_relation",
        "team_set_score",
        "team_set_slot",
        // remaining miscellaneous operations (Tur27 wave 43)
        "add_info_page_note_from_dialog",
        "add_info_page_note_from_sreg",
        "add_info_page_note_tableau_mesh",
        "add_missile",
        "add_reinforcements_to_entry",
        "add_troop_to_site",
        "class_set_name",
        "cur_tableau_add_override_item",
        "cur_tableau_add_troop",
        "entry_point_get_position",
        "entry_point_set_position",
        "is_camera_in_first_person",
        "kick_player",
        "mission_tpl_entry_add_override_item",
        "mission_tpl_entry_clear_override_items",
        "mission_tpl_entry_set_override_flags",
        "modify_visitors_at_site",
        "omit_key_once",
        "party_remove_prisoners",
        "save_ban_info_of_player",
        "set_item_probability_in_merchandise",
        "set_price_rate_for_item_type",
        "set_quest_progression",
        "show_troop_details",
        "spawn_horse",
        "spawn_item_without_refill",
        "start_multiplayer_mission",
        "tutorial_message_set_position",
        "tutorial_message_set_size",
        "try_for_prop_instances",
        // shared slot families (party space set, view/lowering tests)
        "party_set_slot",
        // K1 scale rendering tests (milli fixed setter + raw time_hours setter)
        "agent_set_animation_progress",
        "scene_set_day_time",
        // bare-local kind inference tests (unique-property subjects)
        "agent_equip_item",
        "agent_get_group",
    ];
    let mut ops = Vec::new();
    let mut code = 1;
    for name in lhs {
        ops.push(op_entry(name, code, true, false));
        code += 1;
    }
    for name in conds {
        ops.push(op_entry(name, code, false, true));
        code += 1;
    }
    for name in plain {
        ops.push(op_entry(name, code, false, false));
        code += 1;
    }
    let json = format!(
        r#"{{
  "schema": 1,
  "ops": [{}],
  "hooks": ["game_start", "game_get_troop_wage", "game_event_party_encounter", "game_get_multiplayer_game_type_enum", "game_get_money_text", "game_get_scene_name", "game_get_troop_note", "game_get_item_extra_text", "game_get_multiplayer_server_option_for_mission_template"],
  "ranges": [{{"name": "slot_town_trade_good_prices_begin", "value": 250, "line": null}}],
  "constants": [
    {{"name": "slot_town_trade_good_prices_begin", "value": 250, "module": "module_constants.py", "line": null}},
    {{"name": "num_trade_goods", "value": 34, "module": "module_constants.py", "line": null}},
    {{"name": "slot_troop_occupation", "value": 2, "module": "module_constants.py", "line": null}},
    {{"name": "slot_town_lord", "value": 7, "module": "module_constants.py", "line": null}},
    {{"name": "slot_town_elder", "value": 25, "module": "module_constants.py", "line": null}},
    {{"name": "slto_kingdom_hero", "value": 2, "module": "module_constants.py", "line": null}},
    {{"name": "slot_agent_health", "value": 3, "module": "module_constants.py", "line": null}},
    {{"name": "trp_player", "value": 0, "module": "module_troops.py", "line": null}},
    {{"name": "key_left_alt", "value": 56, "module": "header_triggers.py", "line": null}},
    {{"name": "key_q", "value": 16, "module": "header_triggers.py", "line": null}},
    {{"name": "gk_kick", "value": 38, "module": "header_triggers.py", "line": null}},
    {{"name": "pos1", "value": 1, "module": "header_common.py", "line": null}},
    {{"name": "pos61", "value": 61, "module": "header_common.py", "line": null}},
    {{"name": "ca_strength", "value": 0, "module": "header_troops.py", "line": null}},
    {{"name": "ti_on_presentation_load", "value": -60, "module": "header_triggers.py", "line": null}},
    {{"name": "ti_on_presentation_run", "value": -61, "module": "header_triggers.py", "line": null}},
    {{"name": "ti_on_presentation_event_state_change", "value": -62, "module": "header_triggers.py", "line": null}},
    {{"name": "key_escape", "value": 1, "module": "header_triggers.py", "line": null}},
    {{"name": "ti_on_agent_hit", "value": -28, "module": "header_triggers.py", "line": null}},
    {{"name": "ti_on_scene_prop_hit", "value": -42, "module": "header_triggers.py", "line": null}},
    {{"name": "prsntf_read_only", "value": 1, "module": "header_presentations.py", "line": null}}
  ],
  "globals": ["current_town", "g_cheat_mode"],
  "tables": {{
    "troops": {{
      "module": "module_troops.py", "var": "troops", "id_file": null, "id_prefix": "trp", "ref_tag": "trp",
      "entries": [{{"index": 0, "name": "player", "id": "trp_player", "dup": null, "line": null, "value": "trp_player"}}]
    }},
    "parties": {{
      "module": "module_parties.py", "var": "parties", "id_file": null, "id_prefix": "p", "ref_tag": "p",
      "entries": [{{"index": 0, "name": "main_party", "id": "p_main_party", "dup": null, "line": null, "value": "p_main_party"}}, {{"index": 1, "name": "town_6", "id": "p_town_6", "dup": null, "line": null, "value": "p_town_6"}}]
    }},
    "scenes": {{
      "module": "module_scenes.py", "var": "scenes", "id_file": null, "id_prefix": "scn", "ref_tag": "scn",
      "entries": [{{"index": 0, "name": "town_6_center", "id": "scn_town_6_center", "dup": null, "line": null, "value": "scn_town_6_center"}}]
    }},
    "scene_props": {{
      "module": "module_scene_props.py", "var": "scene_props", "id_file": null, "id_prefix": "spr_", "ref_tag": "spr",
      "entries": [{{"index": 0, "name": "cuttable_tree", "id": "spr_cuttable_tree", "dup": null, "line": null, "value": "spr_cuttable_tree"}}]
    }},
    "mission_templates": {{
      "module": "module_mission_templates.py", "var": "mission_templates", "id_file": null, "id_prefix": "mt", "ref_tag": "mt",
      "entries": [{{"index": 0, "name": "town_center", "id": "mt_town_center", "dup": null, "line": null, "value": "mt_town_center"}}]
    }},
    "scripts": {{
      "module": "module_scripts.py", "var": "scripts", "id_file": null, "id_prefix": "script", "ref_tag": "script",
      "entries": [{{"index": 0, "name": "game_start", "id": "script_game_start", "dup": null, "line": null, "value": "script_game_start"}}, {{"index": 1, "name": "game_get_troop_wage", "id": "script_game_get_troop_wage", "dup": null, "line": null, "value": "script_game_get_troop_wage"}}, {{"index": 2, "name": "game_event_party_encounter", "id": "script_game_event_party_encounter", "dup": null, "line": null, "value": "script_game_event_party_encounter"}}, {{"index": 3, "name": "game_get_multiplayer_game_type_enum", "id": "script_game_get_multiplayer_game_type_enum", "dup": null, "line": null, "value": "script_game_get_multiplayer_game_type_enum"}}, {{"index": 4, "name": "give_center_to_lord", "id": "script_give_center_to_lord", "dup": null, "line": null, "value": "script_give_center_to_lord"}}, {{"index": 5, "name": "game_get_money_text", "id": "script_game_get_money_text", "dup": null, "line": null, "value": "script_game_get_money_text"}}, {{"index": 6, "name": "game_get_scene_name", "id": "script_game_get_scene_name", "dup": null, "line": null, "value": "script_game_get_scene_name"}}, {{"index": 7, "name": "game_get_troop_note", "id": "script_game_get_troop_note", "dup": null, "line": null, "value": "script_game_get_troop_note"}}, {{"index": 8, "name": "game_get_item_extra_text", "id": "script_game_get_item_extra_text", "dup": null, "line": null, "value": "script_game_get_item_extra_text"}}, {{"index": 9, "name": "cf_multiplayer_evaluate_poll", "id": "script_cf_multiplayer_evaluate_poll", "dup": null, "line": null, "value": "script_cf_multiplayer_evaluate_poll"}}, {{"index": 10, "name": "game_get_multiplayer_server_option_for_mission_template", "id": "script_game_get_multiplayer_server_option_for_mission_template", "dup": null, "line": null, "value": "script_game_get_multiplayer_server_option_for_mission_template"}}]
    }},
    "menus": {{
      "module": "module_game_menus.py", "var": "menus", "id_file": null, "id_prefix": "mnu", "ref_tag": "mnu",
      "entries": [{{"index": 0, "name": "start_game_0", "id": "mnu_start_game_0", "dup": null, "line": null, "value": "mnu_start_game_0"}}, {{"index": 1, "name": "start_phase_2", "id": "mnu_start_phase_2", "dup": null, "line": null, "value": "mnu_start_phase_2"}}, {{"index": 2, "name": "camp", "id": "menu_camp", "dup": null, "line": null, "value": ["camp", 4096, "You set up camp.", "none", {{"list": []}}, {{"list": [["camp_action", {{"list": []}}, "Take an action.", {{"list": []}}], ["camp_wait_here", {{"list": []}}, "Wait here for some time.", {{"list": []}}]]}}]}}]
    }},
    "dialogs": {{
      "module": "module_dialogs.py", "var": "dialogs", "id_file": null, "id_prefix": "dlga", "ref_tag": null,
      "entries": [{{"index": 0, "name": null, "id": "dlga_start:close_window", "dup": null, "line": null, "value": {{"list": [4095, "start", {{"list": []}}, "Hello.", "close_window", {{"list": []}}]}}}}, {{"index": 1, "name": null, "id": "dlga_start:member_chat", "dup": null, "line": null, "value": {{"list": [4095, "start", {{"list": []}}, "Yes?", "member_chat", {{"list": []}}]}}}}, {{"index": 2, "name": null, "id": "dlga_member_chat:close_window", "dup": null, "line": null, "value": {{"list": [69631, "member_chat", {{"list": []}}, "Never mind.", "close_window", {{"list": []}}]}}}}]
    }},
    "meshes": {{
      "module": "module_meshes.py", "var": "meshes", "id_file": null, "id_prefix": "mesh", "ref_tag": "mesh",
      "entries": [{{"index": 0, "name": "white_plane", "id": "mesh_white_plane", "dup": null, "line": null, "value": "mesh_white_plane"}}]
    }},
    "map_icons": {{
      "module": "module_map_icons.py", "var": "map_icons", "id_file": null, "id_prefix": "icon", "ref_tag": "icon",
      "entries": [{{"index": 0, "name": "town", "id": "icon_town", "dup": null, "line": null, "value": "icon_town"}}]
    }},
    "triggers": {{
      "module": "module_triggers.py", "var": "triggers", "id_file": null, "id_prefix": null, "ref_tag": null,
      "entries": [{{"index": 0, "name": null, "id": null, "dup": null, "line": null, "value": {{"list": [0.0, 0.0, 0.0, {{"list": []}}, {{"list": []}}]}}}}, {{"index": 1, "name": null, "id": null, "dup": null, "line": null, "value": {{"list": [1.0, 0.0, 0.0, {{"list": []}}, {{"list": []}}]}}}}]
    }},
    "simple_triggers": {{
      "module": "module_simple_triggers.py", "var": "simple_triggers", "id_file": null, "id_prefix": null, "ref_tag": null,
      "entries": [{{"index": 0, "name": null, "id": null, "dup": null, "line": null, "value": {{"list": [0.0, {{"list": []}}]}}}}, {{"index": 1, "name": null, "id": null, "dup": null, "line": null, "value": {{"list": [1.0, {{"list": []}}]}}}}]
    }},
    "mission_templates": {{
      "module": "module_mission_templates.py", "var": "mission_templates", "id_file": null, "id_prefix": "mt", "ref_tag": "mt",
      "entries": [{{"index": 0, "name": "town_default", "id": "mt_town_default", "dup": null, "line": null, "value": {{"list": ["town_default", 0, -1, "Default", {{"list": []}}, {{"list": [[0.0, 0.0, 0.0, {{"list": []}}, {{"list": []}}], [1.0, 0.0, 0.0, {{"list": []}}, {{"list": []}}]]}}]}}}}]
    }},
    "presentations": {{
      "module": "module_presentations.py", "var": "presentations", "id_file": null, "id_prefix": "prsnt", "ref_tag": "prsnt",
      "entries": [{{"index": 0, "name": "game_credits", "id": "prsnt_game_credits", "dup": null, "line": null, "value": {{"list": ["game_credits", 0, 0, {{"list": [[-60.0, {{"list": []}}]]}}]}}}}]
    }}
  }}
}}"#,
        ops.join(",\n    ")
    );
    Atlas::from_str(&json).expect("the inline atlas is valid")
}

pub fn parse_files(sources: &[(&str, &str)]) -> Vec<uw_core::ast::File> {
    sources
        .iter()
        .map(|(feature, text)| {
            parse(feature, &format!("features/{feature}.uw"), text)
                .unwrap_or_else(|errors| panic!("{feature} does not parse: {errors:?}"))
        })
        .collect()
}

pub fn try_lower(sources: &[(&str, &str)]) -> Result<Lowered, Vec<Error>> {
    let data = CoreData::builtin().expect("the committed properties.toml is valid");
    lower(&parse_files(sources), &atlas(), &data)
}

pub fn lower_ok(sources: &[(&str, &str)]) -> Lowered {
    try_lower(sources).unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

/// All parse errors a source gives, joined (a parse failure never reaches lowering).
pub fn parse_err(sources: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (feature, text) in sources {
        let errors = parse(feature, &format!("features/{feature}.uw"), text)
            .err()
            .unwrap_or_else(|| panic!("expected parse errors in {feature}, got a file"));
        for e in errors {
            out.push_str(&e.message);
            out.push('\n');
        }
    }
    out
}

/// The one error a source gives.
pub fn lower_err(sources: &[(&str, &str)]) -> String {
    match try_lower(sources) {
        Ok(lowered) => panic!("expected an error, got {lowered:?}"),
        Err(errors) => {
            assert_eq!(errors.len(), 1, "{errors:?}");
            errors[0].message.clone()
        }
    }
}
