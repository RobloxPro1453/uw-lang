//! W7-15: the ops the c8_dip (deny/alliance) and farewell examples lower to,
//! run headlessly in the exact shapes their goldens write.
//!
//! The op lists below are trimmed copies of the lowered shapes in
//! `crates/uw_core/tests/golden/c8_deny_terms/expected.ops` (the notice queue
//! pop and the deny menu's enter block),
//! `crates/uw_core/tests/golden/c8_alliance/expected.ops` (relation bump,
//! treaty slots, the alliance log line), and the farewell lowering pinned in
//! `crates/uw_core/tests/farewell_lower.rs` (the village option seating the
//! father, the camera aim, the bow, `vn.say` opening its box). Signatures and
//! header lines come from `kit-meta/easy/ops.json`.

use uw_sim::{Arg, Op, Pos, SimError, SlotSpace, Vm};

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn local(name: &str) -> Arg {
    Arg::Local(format!(":{name}"))
}

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn name(s: &str) -> Arg {
    Arg::Name(s.into())
}

/// The deny_terms queue, trimmed: game start queues one refusal (menu and
/// faction in the troop-slot arrays at 464/481, count in UW thousandths), the
/// hourly pop copies slot 0 into the denied globals and jumps, and the menu's
/// enter block builds its tableau/text exactly as the golden writes it.
#[test]
fn deny_terms_pop_shows_the_queued_menu_with_the_faction_name() {
    const MENU: &str = "mnu_uw_c8_deny_terms_deny_terms";
    const STORE: &str = "trp_uwstore";
    let mut vm = Vm::new();
    let store_id = vm.resolve_name(STORE);
    let menu_id = vm.resolve_name(MENU);
    let swadia = vm.resolve_name("fac_kingdom_1");
    vm.faction_names.insert(swadia, "Swadia".into());

    let queue_and_pop = vec![
        // game_start trailing append: refuse_terms(faction.kingdom_1)
        op("troop_set_slot", vec![name(STORE), Arg::Int(464), name(MENU)]),
        op("troop_set_slot", vec![name(STORE), Arg::Int(481), name("fac_kingdom_1")]),
        op("troop_set_slot", vec![name(STORE), Arg::Int(498), name("fac_kingdom_1")]),
        op("assign", vec![global("uw_c8_deny_terms_notice_count"), Arg::Int(1000)]),
        // pop_notice: the ret flag, slot 0 copied out, count down, jump
        op("assign", vec![local("_uw_ret"), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        op("eq", vec![global("uw_c8_deny_terms_notice_count"), Arg::Int(0)]),
        op("assign", vec![local("_uw_ret"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        Op::new("try_begin", vec![]),
        op("eq", vec![local("_uw_ret"), Arg::Int(0)]),
        op("troop_get_slot", vec![global("uw_c8_deny_terms_denied_faction"), name(STORE), Arg::Int(481)]),
        op("troop_get_slot", vec![local("head"), name(STORE), Arg::Int(464)]),
        op("jump_to_menu", vec![local("head")]),
        op("val_sub", vec![global("uw_c8_deny_terms_notice_count"), Arg::Int(1000)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&queue_and_pop).unwrap());
    assert_eq!(vm.slot(SlotSpace::Troop, store_id, 464), menu_id, "the queue head is the deny menu");
    assert_eq!(vm.current_menu, Some(menu_id), "the pop jumped to the queued menu");
    assert_eq!(vm.global("uw_c8_deny_terms_notice_count"), 0, "the queue is drained");

    // the menu enter block, as the golden writes it (pos53, s27)
    let enter = vec![
        op("init_position", vec![name("pos53")]),
        op("set_fixed_point_multiplier", vec![Arg::Int(1000)]),
        op("position_set_x", vec![name("pos53"), Arg::Int(0)]),
        op("position_set_y", vec![name("pos53"), Arg::Int(0)]),
        op("position_set_z", vec![name("pos53"), Arg::Int(0)]),
        op(
            "set_game_menu_tableau_mesh",
            vec![name("tableau_faction_note_mesh_banner"), global("uw_c8_deny_terms_denied_faction"), name("pos53")],
        ),
        op("str_store_faction_name", vec![name("s27"), global("uw_c8_deny_terms_denied_faction")]),
        op("str_store_string", vec![name("s28"), Arg::Text("@The {s27} refuses your terms".into())]),
    ];
    assert!(vm.run_ops(&enter).unwrap());
    let banner = vm.resolve_name("tableau_faction_note_mesh_banner");
    assert_eq!(vm.menu_tableau_material, banner);
    assert_eq!(vm.menu_tableau_value, swadia, "the tableau shows the denied faction");
    assert_eq!(vm.strings[27], "Swadia", "str_store_faction_name filled the text hole");
    assert_eq!(vm.strings[28], "The Swadia refuses your terms");

    // a second pop on the empty queue is guarded out: the ret flag stops it,
    // so after the player returns, nothing reopens the menu
    assert!(vm.run_ops(&[Op::new("change_screen_return", vec![])]).unwrap());
    assert_eq!(vm.current_menu, None);
    let empty_pop = &queue_and_pop[4..];
    assert!(vm.run_ops(empty_pop).unwrap());
    assert_eq!(vm.current_menu, None, "no notice, no jump");
    assert!(supported_ops_contains("str_store_faction_name"));
}

/// start_alliance trimmed: seeded relation 30, +15 capped at 40 and written
/// back, treaty/war-damage faction slots both ways, the log line through
/// faction names. The relation is recorded for the ordered pair as written
/// (see `Vm::relations`); the reverse read is asserted 0 to pin that the sim
/// does not invent a mirroring the repo docs/kit-meta do not evidence.
#[test]
fn alliance_bumps_the_relation_writes_the_treaty_slots_and_logs() {
    let mut vm = Vm::new();
    let swadia = vm.resolve_name("fac_kingdom_1");
    let vaegirs = vm.resolve_name("fac_kingdom_2");
    vm.faction_names.insert(swadia, "Swadia".into());
    vm.faction_names.insert(vaegirs, "Vaegirs".into());
    vm.set_relation(swadia, vaegirs, 30);
    vm.set_slot(SlotSpace::Faction, swadia, 142, 9); // stale war damage to be reset

    let ops = vec![
        op("assign", vec![local("a"), name("fac_kingdom_1")]),
        op("assign", vec![local("b"), name("fac_kingdom_2")]),
        op("store_relation", vec![local("r"), local("a"), local("b")]),
        op("val_add", vec![local("r"), Arg::Int(15)]),
        Op::new("try_begin", vec![]),
        op("gt", vec![local("r"), Arg::Int(40)]),
        op("assign", vec![local("r"), Arg::Int(40)]),
        Op::new("try_end", vec![]),
        op("set_relation", vec![local("a"), local("b"), local("r")]),
        // treaty slots (80 days) both ways, war damage reset both ways
        op("faction_set_slot", vec![local("a"), Arg::Int(122), Arg::Int(80)]),
        op("faction_set_slot", vec![local("b"), Arg::Int(121), Arg::Int(80)]),
        op("faction_set_slot", vec![local("a"), Arg::Int(142), Arg::Int(0)]),
        op("faction_set_slot", vec![local("b"), Arg::Int(141), Arg::Int(0)]),
        // an active truce slot reads through the new faction_slot_ge condition
        op("assign", vec![global("truce_active"), Arg::Int(0)]),
        Op::new("try_begin", vec![]),
        op("faction_slot_ge", vec![local("a"), Arg::Int(122), Arg::Int(1)]),
        op("assign", vec![global("truce_active"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        // the alliance log line (golden: s29/s36 names, s37 text, display_log_message)
        op("str_store_faction_name", vec![name("s29"), local("a")]),
        op("str_store_faction_name", vec![name("s36"), local("b")]),
        op("str_store_string", vec![name("s37"), Arg::Text("@{s29} and {s36} have entered into an alliance".into())]),
        op("display_log_message", vec![name("s37")]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.relation(swadia, vaegirs), 40, "30 + 15, capped at 40");
    assert_eq!(vm.relation(vaegirs, swadia), 0, "the sim records the ordered pair only; engine mirroring is a K-item");
    assert_eq!(vm.slot(SlotSpace::Faction, swadia, 122), 80);
    assert_eq!(vm.slot(SlotSpace::Faction, vaegirs, 121), 80);
    assert_eq!(vm.slot(SlotSpace::Faction, swadia, 142), 0, "war damage reset from the stale 9");
    assert_eq!(vm.global("truce_active"), 1);
    assert_eq!(
        vm.log_messages,
        vec![("Swadia and Vaegirs have entered into an alliance".to_owned(), 0xFFFFFF)],
        "the log line went to the log channel"
    );
    assert!(vm.messages.is_empty(), "a log line is not an on-screen message");
    assert!(supported_ops_contains("store_relation"));
    assert!(supported_ops_contains("set_relation"));
    assert!(supported_ops_contains("display_log_message"));
}

/// The diplomacy-override reads: a troop's faction through both store names,
/// `troop_is_hero` (positive and `neg|`), item/scene slot conditions, and the
/// quest guards the start-war tail writes (`active` and `neg|succeeded`).
#[test]
fn diplomacy_reads_troop_faction_hero_slots_and_quest_state() {
    let mut vm = Vm::new();
    let hero = vm.resolve_name("trp_knight_1_1");
    let quest = vm.resolve_name("qst_cause_provocation");
    vm.hero_troops.insert(hero);
    vm.quest_active.insert(quest);
    let ops = vec![
        op("troop_set_faction", vec![name("trp_knight_1_1"), name("fac_kingdom_1")]),
        op("store_troop_faction", vec![Arg::Reg(0), name("trp_knight_1_1")]),
        op("store_faction_of_troop", vec![Arg::Reg(1), name("trp_knight_1_1")]),
        op("store_troop_faction", vec![Arg::Reg(2), name("trp_farmer")]),
        Op::new("try_begin", vec![]),
        op("troop_is_hero", vec![name("trp_knight_1_1")]),
        op("assign", vec![global("hero"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        Op::new("try_begin", vec![]),
        Op::neg("troop_is_hero", vec![name("trp_farmer")]),
        op("assign", vec![global("not_hero"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        // the start-war tail guard shape: quest active and not succeeded
        Op::new("try_begin", vec![]),
        op("check_quest_active", vec![name("qst_cause_provocation")]),
        Op::neg("check_quest_succeeded", vec![name("qst_cause_provocation")]),
        op("assign", vec![global("quest_guard"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        // item/scene slot conditions complete the troop/party/agent pattern
        op("item_set_slot", vec![Arg::Int(4), Arg::Int(2), Arg::Int(22)]),
        Op::new("try_begin", vec![]),
        op("item_slot_ge", vec![Arg::Int(4), Arg::Int(2), Arg::Int(20)]),
        op("assign", vec![global("item_ge"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        Op::new("try_begin", vec![]),
        op("item_slot_eq", vec![Arg::Int(4), Arg::Int(2), Arg::Int(23)]),
        op("assign", vec![global("item_eq_bad"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        op("scene_set_slot", vec![Arg::Int(6), Arg::Int(3), Arg::Int(33)]),
        Op::new("try_begin", vec![]),
        op("scene_slot_eq", vec![Arg::Int(6), Arg::Int(3), Arg::Int(33)]),
        op("assign", vec![global("scene_eq"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
        Op::new("try_begin", vec![]),
        op("scene_slot_ge", vec![Arg::Int(6), Arg::Int(3), Arg::Int(34)]),
        op("assign", vec![global("scene_ge_bad"), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    let swadia = vm.resolve_name("fac_kingdom_1");
    assert_eq!(&vm.regs[0..3], &[swadia, swadia, 0], "both store names read the same faction; unseen troop reads 0");
    assert_eq!(vm.global("hero"), 1);
    assert_eq!(vm.global("not_hero"), 1);
    assert_eq!(vm.global("quest_guard"), 1, "active and not succeeded");
    assert_eq!(vm.global("item_ge"), 1);
    assert_eq!(vm.global("item_eq_bad"), 0, "22 is not 23");
    assert_eq!(vm.global("scene_eq"), 1);
    assert_eq!(vm.global("scene_ge_bad"), 0, "33 is below 34");
    for n in ["troop_is_hero", "check_quest_active", "check_quest_succeeded", "store_troop_faction", "store_faction_of_troop", "troop_set_faction", "faction_slot_eq", "item_slot_ge", "scene_slot_eq"] {
        assert!(supported_ops_contains(n), "{n} is listed");
    }
}

/// The farewell village option, in the lowered order: modify visitors at the
/// village scene, seat the father at entry 11 with an empty dna string, aim
/// the jump at the village-centre mission template and scene, then screen.
#[test]
fn farewell_village_option_seats_the_father_and_jumps_to_the_mission() {
    let mut vm = Vm::new();
    let father = vm.resolve_name("trp_alex_father");
    let scene = vm.resolve_name("sc_village_1");
    let template = vm.resolve_name("mst_village_center");
    let ops = vec![
        op("modify_visitors_at_site", vec![name("sc_village_1")]),
        op("set_visitor", vec![Arg::Int(11), name("trp_alex_father"), Arg::Text(String::new())]),
        op("set_jump_mission", vec![name("mst_village_center")]),
        op("jump_to_scene", vec![name("sc_village_1"), Arg::Int(0)]),
        Op::new("change_screen_mission", vec![]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.modified_visitor_scene, Some(scene));
    assert_eq!(vm.visitors.get(&11), Some(&(father, String::new())), "entry 11: the father, empty dna");
    assert_eq!(vm.jump_mission_template, Some(template));
    assert_eq!(vm.current_scene, Some(scene));
    assert_eq!(vm.scene_entry, 0);
    assert!(vm.mission_screen);
    // arities are refused, not passed over: set_visitor takes 2..=3 args
    assert_eq!(
        vm.run_ops(&[op("set_visitor", vec![Arg::Int(11)])]),
        Err(SimError::BadArity { op: "set_visitor".into(), expected: "2..=3", got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("set_visitor", vec![Arg::Int(11), Arg::Int(1), Arg::Text(String::new()), Arg::Int(9)])]),
        Err(SimError::BadArity { op: "set_visitor".into(), expected: "2..=3", got: 4 })
    );
    assert_eq!(
        vm.run_ops(&[op("change_screen_mission", vec![Arg::Int(0)])]),
        Err(SimError::BadArity { op: "change_screen_mission".into(), expected: "exact", got: 1 })
    );
    for n in ["modify_visitors_at_site", "set_visitor", "set_jump_mission", "jump_to_scene", "change_screen_mission"] {
        assert!(supported_ops_contains(n), "{n} is listed");
    }
}

/// `_aim` trimmed: find the father among the agents, read his position into
/// pos37, step toward him (-60 cm on y, +25 cm on z), manual camera, then
/// animate to that register over 3000 ms. The stored target is a snapshot.
#[test]
fn farewell_camera_aim_reads_the_father_position_and_snapshots_it() {
    let mut vm = Vm::new();
    vm.agents = vec![7];
    vm.agent_positions.insert(
        7,
        Pos { x_um: 2_000_000, y_um: 3_000_000, z_um: 100_000, rot_z_deg: 0 },
    );
    let ops = vec![
        Op::new("try_for_agents", vec![local("a")]),
        op("agent_get_position", vec![name("pos37"), local("a")]),
        Op::new("try_end", vec![]),
        op("position_move_y", vec![name("pos37"), Arg::Int(-60)]),
        op("position_move_z", vec![name("pos37"), Arg::Int(25)]),
        op("mission_cam_set_mode", vec![Arg::Int(1), Arg::Int(0), Arg::Int(0)]),
        op("mission_cam_animate_to_position", vec![name("pos37"), Arg::Int(3000), Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.mission_cam_mode, 1, "manual camera mode in the aim");
    assert_eq!(vm.mission_cam_target_register, 37);
    assert_eq!((vm.mission_cam_animate_duration, vm.mission_cam_animate_value), (3000, 0));
    assert_eq!(
        vm.mission_cam_target_position,
        Pos { x_um: 2_000_000, y_um: 2_400_000, z_um: 350_000, rot_z_deg: 0 },
        "the father's position after the aim steps"
    );
    // the snapshot does not follow later moves of the register
    assert!(vm.run_ops(&[op("position_move_y", vec![name("pos37"), Arg::Int(600)])]).unwrap());
    assert_eq!(vm.mission_cam_target_position.y_um, 2_400_000);
    // an agent the host never placed hands over the zero position
    assert!(vm.run_ops(&[op("agent_get_position", vec![name("pos38"), Arg::Int(99)])]).unwrap());
    assert_eq!(vm.positions[38], Pos::default());
    for n in ["agent_get_position", "mission_cam_set_mode", "mission_cam_animate_to_position"] {
        assert!(supported_ops_contains(n), "{n} is listed");
    }
}

/// The farewell tail and the talk box head: the bow into the player's
/// inventory with the parting message, and `vn.say` opening its presentation
/// box which a pick then closes (`presentation_set_duration 0`).
#[test]
fn farewell_bow_reaches_the_player_and_vn_say_opens_its_box() {
    let mut vm = Vm::new();
    let bow = vm.resolve_name("itm_hunting_bow");
    let ops = vec![
        op("troop_add_item", vec![name("trp_player"), name("itm_hunting_bow")]),
        op("troop_add_item", vec![name("trp_player"), name("itm_hunting_bow"), Arg::Int(5)]),
        op("display_message", vec![Arg::Text("@You received your father's hunting bow.".into())]),
        // vn.say: globals set, box opens
        op("assign", vec![global("vn_open"), Arg::Int(1)]),
        op("start_presentation", vec![name("prsnt_vn_box")]),
        // the pick (on event_state_change): answer recorded, box closed
        op("assign", vec![global("vn_answer"), Arg::Int(2)]),
        op("assign", vec![global("vn_open"), Arg::Int(0)]),
        op("presentation_set_duration", vec![Arg::Int(0)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        vm.troop_items.get(&0),
        Some(&vec![(bow, 0), (bow, 5)]),
        "trp_player (id 0) carries the bow; the modifier is recorded, defaulting to 0"
    );
    assert_eq!(vm.messages, vec![("You received your father's hunting bow.".to_owned(), 0xFFFFFF)]);
    let box_id = vm.resolve_name("prsnt_vn_box");
    assert_eq!(vm.current_presentation, Some(box_id), "say() started vn_box");
    assert_eq!(vm.presentation_duration, 0, "the pick closed the box");
    assert_eq!((vm.global("vn_open"), vm.global("vn_answer")), (0, 2));
    // troop_add_item takes 2..=3 args; its modifier defaults rather than inventing one
    assert_eq!(
        vm.run_ops(&[op("troop_add_item", vec![Arg::Int(0)])]),
        Err(SimError::BadArity { op: "troop_add_item".into(), expected: ">=2", got: 1 })
    );
    for n in ["troop_add_item", "start_presentation", "presentation_set_duration"] {
        assert!(supported_ops_contains(n), "{n} is listed");
    }
}

/// Overlay creation is modeled dispatch state (2026-12-13 slice): the create
/// ops mint sequential sim-assigned ids (the engine's handle values are
/// opaque to scripts, which only pass them back), snapshot string-register
/// text and the optional trailing flags word, and the setters record onto
/// that state. This replaces the W7-15 refusal pin: the id space no longer
/// needs engine evidence because scripts only ever round-trip the returned
/// handle through locals/globals.
#[test]
fn overlay_creation_mints_sequential_ids_and_records_creation_args() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[op("str_store_string", vec![name("s1"), Arg::Text("@Merhaba".into())])])
        .unwrap());
    for (name_, args, dest) in [
        ("create_text_overlay", vec![global("txt"), name("s1"), Arg::Int(7)], "txt"),
        ("create_button_overlay", vec![global("btn"), name("s1")], "btn"),
        (
            "create_mesh_overlay_with_tableau_material",
            vec![global("mesh"), Arg::Int(41), Arg::Int(9), Arg::Int(3)],
            "mesh",
        ),
    ] {
        assert!(supported_ops_contains(name_), "{name_} is claimed");
        assert!(vm.run_ops(&[Op::new(name_, args)]).unwrap(), "{name_} runs");
        assert!(vm.global(dest) > 0, "{name_} wrote an overlay id to ${dest}");
    }
    assert_eq!(vm.global("txt"), 1, "first minted id");
    assert_eq!(vm.global("btn"), 2, "ids mint sequentially");
    assert_eq!(vm.global("mesh"), 3);
    let text_overlay = &vm.overlays[&1];
    assert_eq!(text_overlay.kind, "text");
    assert_eq!(text_overlay.text, "Merhaba", "quick-string marker stripped at store time");
    assert_eq!(text_overlay.flags, 7, "the optional creation flags word is recorded");
    assert!(text_overlay.display, "created overlays start shown");
    let tableau_overlay = &vm.overlays[&3];
    assert_eq!(tableau_overlay.kind, "mesh_with_tableau_material");
    assert_eq!((tableau_overlay.mesh, tableau_overlay.mesh2, tableau_overlay.value), (41, 9, 3));
}

fn supported_ops_contains(name_: &str) -> bool {
    uw_sim::supported_ops().contains(&name_)
}
