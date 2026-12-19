//! V09 tests: the remaining 421 callable kit ops (map/math/core, screen/UI
//! input, players, multiplayer/server/team, options, geometry/time, sound,
//! graphics/particles, prop deform, spawn/battle, quest/encounter, economy
//! helpers). Driver probes every added op's accepted arities and error path;
//! family tests cover normal, boundary and error behaviour.

use std::collections::{BTreeMap, BTreeSet};

use uw_sim::{
    op_classes, supported_ops, AgentState, Arg, Op, PlayerState, Pos, Seed, SimError, SlotSpace,
    TroopInventorySlot, Vm,
};
mod common;
use common::{global, local, name, op, pos_reg, sreg};

const BLOCK_OPS: &[&str] = &["else_try_begin", "end_try", "try_for_players", "try_for_prop_instances"];

fn new_ops() -> Vec<&'static str> {
    let mut out = Vec::new();
    for (label, ops) in op_classes() {
        if label.starts_with("v09_") {
            out.extend_from_slice(ops);
        }
    }
    out.sort_unstable();
    out
}

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

fn adhoc(vm: &mut Vm, op_name: &str, args: Vec<Arg>) -> Result<bool, SimError> {
    vm.regs[0] = 1;
    vm.regs[1] = 2;
    vm.run_ops(&[Op::new(op_name, args)])
}

fn ok(vm: &mut Vm, op_name: &str, args: Vec<Arg>) {
    assert_eq!(adhoc(vm, op_name, args), Ok(true), "{op_name}");
}

fn g(vm: &Vm, key: &str) -> i64 {
    vm.global(key)
}

#[test]
fn driver_probes_arity_ranges_for_every_added_callable_op() {
    let ops = new_ops();
    assert_eq!(ops.len(), 421, "V09 adds 421 callable ops");
    let blocks: BTreeSet<&str> = BLOCK_OPS.iter().copied().collect();
    let mut ran = BTreeSet::new();
    for &op_name in &ops {
        if blocks.contains(op_name) {
            continue;
        }
        let mut accepted = Vec::new();
        for n in 0..=17usize {
            let args: Vec<Arg> = if n == 3
                && matches!(
                    op_name,
                    "store_random_party_in_range"
                        | "store_random_quest_in_range"
                        | "store_random_troop_to_capture"
                        | "store_random_troop_to_raise"
                ) {
                vec![Arg::Reg(0), Arg::Reg(0), Arg::Reg(1)]
            } else if op_name == "store01_random_parties_in_range" && n == 2 {
                vec![Arg::Reg(0), i(3)]
            } else {
                (0..n).map(|idx| if idx % 2 == 0 { Arg::Reg(0) } else { Arg::Reg(1) }).collect()
            };
            let mut vm = Vm::new();
            vm.regs[0] = 1;
            vm.regs[1] = 2;
            match vm.run_ops(&[Op::new(op_name, args)]) {
                Ok(_) => accepted.push(n),
                Err(SimError::BadArity { op: err_op, .. }) => assert_eq!(err_op, op_name, "{op_name} arity {n}"),
                Err(other) => panic!("{op_name} arity {n}: unexpected error {other:?}"),
            }
        }
        assert!(!accepted.is_empty(), "{op_name} accepts at least one arity");
        for w in accepted.windows(2) {
            assert_eq!(w[1], w[0] + 1, "{op_name} accepts a contiguous arity range: {accepted:?}");
        }
        assert!(*accepted.last().unwrap() <= 16, "{op_name} has a bounded arity: {accepted:?}");
        ran.insert(op_name);
    }
    let expected: BTreeSet<&str> = ops.iter().copied().filter(|n| !blocks.contains(n)).collect();
    assert_eq!(ran, expected, "driver covered every non-block V09 op");
}

#[test]
fn sim_eksik_cross_check_and_class_inventory() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut listed = BTreeSet::new();
    for block in text.split("```text").skip(1) {
        let body = block.split_once("```").map(|(b, _)| b).expect("closed code block");
        for line in body.lines() {
            let line = line.trim();
            if line.contains(":A") {
                listed.insert(line.split(':').next().unwrap().to_owned());
            }
        }
    }
    assert_eq!(listed.len(), 737, "SIM_EKSIK lists all 737 V02-V09 missing ops");
    for op_name in &listed {
        if op_name == "neg" || op_name == "this_or_next" {
            assert!(!supported_ops().contains(&op_name.as_str()), "{op_name} is a prefix flag only");
        } else {
            assert!(supported_ops().contains(&op_name.as_str()), "{op_name} is supported after V09");
        }
    }
    let json_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let json = std::fs::read_to_string(json_path).unwrap_or_else(|e| panic!("{json_path}: {e}"));
    let kit: BTreeSet<String> = json
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("\"native\": \""))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect();
    assert_eq!(kit.len(), 1060);
    let missing: Vec<&String> = kit.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    assert_eq!(missing.len(), 2, "only prefix flags remain unlisted: {missing:?}");
    assert!(missing.iter().any(|n| n.as_str() == "neg") && missing.iter().any(|n| n.as_str() == "this_or_next"));
    assert_eq!(supported_ops().len(), 1062);
    assert_eq!(op_classes().len(), 35);
    let classified: usize = op_classes().iter().map(|(_, ops)| ops.len()).sum();
    assert_eq!(classified, 1061);
    let new = new_ops();
    assert_eq!(new.len(), 421);
    for op_name in &new {
        assert!(supported_ops().contains(op_name), "{op_name}");
    }
    // V08 driver compatibility op still supported.
    assert!(supported_ops().contains(&"overlay_set_text"));
}

#[test]
fn map_math_core_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    assert_eq!(adhoc(&mut vm, "map_free", vec![]), Ok(true));
    vm.v09.encounter_active = true;
    assert_eq!(adhoc(&mut vm, "map_free", vec![]), Ok(false));
    vm.v09.encounter_active = false;

    vm.run_ops(&[
        op("init_position", vec![name("pos1")]),
        op("position_set_x", vec![name("pos1"), i(100)]),
        op("position_set_y", vec![name("pos1"), i(200)]),
        op("map_get_random_position_around_position", vec![pos_reg(2), pos_reg(1), i(0)]),
    ])
    .unwrap();
    assert_eq!(vm.positions[2], vm.positions[1], "zero radius keeps source");
    let mut a = Vm::with_seed(Seed::new());
    let mut b = Vm::with_seed(Seed::new());
    for v in [&mut a, &mut b] {
        v.run_ops(&[op(
            "map_get_land_position_around_position",
            vec![pos_reg(1), pos_reg(2), i(1)],
        )])
        .unwrap();
    }
    assert_eq!(a.positions[1], b.positions[1], "seeded map offset is deterministic");
    assert_eq!(
        adhoc(&mut vm, "map_get_water_position_around_position", vec![pos_reg(1), pos_reg(2), i(-1)]),
        Err(SimError::InvalidValue { op: "map_get_water_position_around_position".into(), arg: "radius", value: -1 })
    );

    let mut vm = Vm::new();
    vm.run_ops(&[
        op("set_fixed_point_multiplier", vec![i(1000)]),
        op("store_sqrt", vec![global("sq"), i(4000)]),
        op("store_pow", vec![global("pw"), i(2000), i(3000)]),
        op("store_trigger_param_2", vec![global("tp2")]),
        op("store_trigger_param_3", vec![global("tp3")]),
        op("store_trigger_param_2", vec![global("tp2")]),
    ])
    .unwrap();
    assert_eq!((g(&vm, "sq"), g(&vm, "pw")), (2000, 8000), "fixed-point sqrt/pow with x1000");
    assert_eq!((g(&vm, "tp2"), g(&vm, "tp3")), (0, 0));
    vm.trigger_params = vec![7, 8, 9];
    vm.run_ops(&[
        op("store_trigger_param_2", vec![global("tp2")]),
        op("store_trigger_param_3", vec![global("tp3")]),
    ])
    .unwrap();
    assert_eq!((g(&vm, "tp2"), g(&vm, "tp3")), (8, 9));
    assert_eq!(
        adhoc(&mut vm, "store_sqrt", vec![global("bad"), i(-1000)]),
        Err(SimError::InvalidValue { op: "store_sqrt".into(), arg: "value", value: -1000 })
    );
    assert!(matches!(
        adhoc(&mut vm, "store_pow", vec![global("bad"), i(-1000), i(500)]),
        Err(SimError::InvalidValue { arg: "value", .. })
    ));

    let mut vm = Vm::with_seed(Seed::new());
    let before: Vec<i64> = vec![1, 2, 3, 4, 5];
    for (r, v) in before.iter().enumerate() {
        vm.regs[r] = *v;
    }
    vm.run_ops(&[op("shuffle_range", vec![i(0), i(4)])]).unwrap();
    let mut sorted = vm.regs[0..5].to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, before, "shuffle preserves the multiset");
    assert_eq!(
        adhoc(&mut vm, "shuffle_range", vec![i(5), i(3)]),
        Err(SimError::InvalidRange { op: "shuffle_range".into(), low: 5, high: 3 })
    );
    assert_eq!(
        adhoc(&mut vm, "shuffle_range", vec![i(128), i(3)]),
        Err(SimError::InvalidValue { op: "shuffle_range".into(), arg: "reg_no", value: 128 })
    );

    // else_try_begin / end_try aliases behave as else_try / try_end.
    let mut vm = Vm::new();
    vm.run_ops(&[
        op("assign", vec![global("x"), i(1)]),
        op("try_begin", vec![]),
        op("eq", vec![global("x"), i(0)]),
        op("assign", vec![global("branch"), i(1)]),
        op("else_try_begin", vec![]),
        op("assign", vec![global("branch"), i(2)]),
        op("end_try", vec![]),
    ])
    .unwrap();
    assert_eq!(g(&vm, "branch"), 2);

    // try_for_players / try_for_prop_instances loops + skip_server + kind filter.
    let mut vm = Vm::new();
    vm.v09.players.insert(1, PlayerState::default());
    vm.v09.players.insert(2, PlayerState::default());
    vm.v09.mp_is_server = true;
    vm.v09.mp_my_player = 2;
    vm.run_ops(&[
        op("try_for_players", vec![local("p"), i(1)]),
        op("val_add", vec![global("sum"), local("p")]),
        op("try_end", vec![]),
    ])
    .unwrap();
    assert_eq!(g(&vm, "sum"), 1, "skip_server skipped local/server player 2");
    let bad_players = vec![
        op("try_for_players", vec![local("p"), i(0), i(0)]),
        op("try_end", vec![]),
    ];
    assert_eq!(
        vm.run_ops(&bad_players),
        Err(SimError::BadArity { op: "try_for_players".into(), expected: "1..=2", got: 3 })
    );

    let mut vm = Vm::new();
    for (kind, inst) in [(10, 0), (10, 1), (11, 0)] {
        vm.run_ops(&[op("scene_prop_get_instance", vec![global("h"), i(kind), i(inst)])]).unwrap();
    }
    vm.run_ops(&[
        op("try_for_prop_instances", vec![local("h"), i(10)]),
        op("val_add", vec![global("count"), i(1)]),
        op("try_end", vec![]),
        op("try_for_prop_instances", vec![local("h")]),
        op("val_add", vec![global("all"), i(1)]),
        op("try_end", vec![]),
    ])
    .unwrap();
    assert_eq!((g(&vm, "count"), g(&vm, "all")), (2, 3));
    let bad_props = vec![
        op("try_for_prop_instances", vec![local("h"), i(10), i(0)]),
        op("try_end", vec![]),
    ];
    assert_eq!(
        vm.run_ops(&bad_props),
        Err(SimError::BadArity { op: "try_for_prop_instances".into(), expected: "1..=2", got: 3 })
    );
}

#[test]
fn screen_ui_input_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    for name0 in [
        "change_screen_buy_mercenaries",
        "change_screen_controls",
        "change_screen_map",
        "change_screen_options",
        "change_screen_trade_prisoners",
        "change_screen_training",
        "change_screen_view_character",
    ] {
        ok(&mut vm, name0, vec![]);
        assert_eq!(vm.v09.current_screen, name0.strip_prefix("change_screen_").unwrap());
        assert!(vm.v09.screen_args.is_empty());
    }
    ok(&mut vm, "change_screen_quit", vec![]);
    assert!(vm.v09.screen_quit);
    ok(&mut vm, "change_screen_loot", vec![i(5)]);
    assert_eq!(vm.v09.screen_args, vec![5]);
    ok(&mut vm, "change_screen_exchange_members", vec![i(1)]);
    assert_eq!(vm.v09.screen_args, vec![1, 0], "optional party defaults 0");
    ok(&mut vm, "change_screen_exchange_members", vec![i(0), i(9)]);
    assert_eq!(vm.v09.screen_args, vec![0, 9]);
    ok(&mut vm, "change_screen_give_members", vec![]);
    assert_eq!(vm.v09.screen_args, vec![0]);
    ok(&mut vm, "change_screen_give_members", vec![i(4)]);
    ok(&mut vm, "change_screen_notes", vec![i(3), i(42)]);
    assert_eq!(vm.v09.screen_args, vec![3, 42]);
    ok(&mut vm, "change_screen_map_conversation", vec![i(7)]);
    assert!(vm.v09.conversation_active);
    ok(&mut vm, "store_conversation_troop", vec![global("ct")]);
    assert_eq!(g(&vm, "ct"), 7);

    ok(&mut vm, "set_conversation_speaker_agent", vec![i(11)]);
    ok(&mut vm, "set_conversation_speaker_troop", vec![i(12)]);
    ok(&mut vm, "store_conversation_agent", vec![global("ca")]);
    assert_eq!(g(&vm, "ca"), 11);
    assert_eq!(adhoc(&mut vm, "conversation_screen_is_active", vec![]), Ok(true));

    // keys / game keys / mouse / projection / zoom.
    vm.v09.keys_down.insert(10);
    vm.v09.keys_clicked.insert(11);
    vm.v09.game_keys_down.insert(20);
    vm.v09.game_keys_clicked.insert(21);
    assert_eq!(adhoc(&mut vm, "key_is_down", vec![i(10)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "key_clicked", vec![i(11)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "key_is_down", vec![i(12)]), Ok(false));
    assert_eq!(adhoc(&mut vm, "game_key_is_down", vec![i(20)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "game_key_clicked", vec![i(21)]), Ok(true));
    ok(&mut vm, "omit_key_once", vec![i(30)]);
    assert!(vm.v09.omitted_keys_once.contains(&30));
    ok(&mut vm, "clear_omitted_keys", vec![]);
    assert!(vm.v09.omitted_keys_once.is_empty());
    ok(&mut vm, "game_key_get_mapped_key_name", vec![sreg(1), i(20)]);
    assert_eq!(vm.strings[1], "game_key_20");
    vm.v09.game_key_names.insert(20, "Space".into());
    ok(&mut vm, "game_key_get_mapped_key_name", vec![sreg(1), i(20)]);
    assert_eq!(vm.strings[1], "Space");

    ok(&mut vm, "init_position", vec![pos_reg(1)]);
    vm.run_ops(&[op("position_set_x", vec![pos_reg(1), i(120)]), op("position_set_y", vec![pos_reg(1), i(34)])]).unwrap();
    ok(&mut vm, "mouse_get_position", vec![pos_reg(2)]);
    assert_eq!(vm.positions[2], Pos::default());
    vm.v09.mouse_position = Pos { x_um: 50, y_um: 60, z_um: 0, rot_z_deg: 0 };
    ok(&mut vm, "mouse_get_position", vec![pos_reg(2)]);
    assert_eq!(vm.positions[2], vm.v09.mouse_position);
    vm.v09.mouse_world_camera = vm.positions[1];
    vm.v09.mouse_world_projection = vm.positions[2];
    ok(&mut vm, "mouse_get_world_projection", vec![pos_reg(2), pos_reg(3)]);
    assert_eq!(vm.positions[2], vm.v09.mouse_world_camera);
    assert_eq!(vm.positions[3], vm.v09.mouse_world_projection);
    ok(&mut vm, "position_get_screen_projection", vec![pos_reg(2), pos_reg(1)]);
    assert_eq!(vm.positions[2], vm.positions[1]);

    ok(&mut vm, "set_zoom_amount", vec![i(1500)]);
    ok(&mut vm, "store_zoom_amount", vec![global("zoom")]);
    assert_eq!(g(&vm, "zoom"), 1500);
    assert_eq!(adhoc(&mut vm, "is_zoom_disabled", vec![]), Ok(false));
    vm.v09.zoom_disabled = true;
    assert_eq!(adhoc(&mut vm, "is_zoom_disabled", vec![]), Ok(true));

    // item/troop details panels and close.
    vm.run_ops(&[op("set_fixed_point_multiplier", vec![i(1000)]), op("init_position", vec![pos_reg(1)]), op("position_set_x", vec![pos_reg(1), i(1000)])]).unwrap();
    ok(&mut vm, "show_item_details", vec![i(5), pos_reg(1), i(120)]);
    let d = vm.v09.item_details.clone().unwrap();
    assert_eq!((d.kind.as_str(), d.item, d.modifier, d.price), ("item", 5, 0, 120));
    assert_eq!(d.position.x_um, 1_000_000);
    ok(&mut vm, "show_item_details_with_modifier", vec![i(5), i(2), pos_reg(1), i(90)]);
    assert_eq!(vm.v09.item_details.as_ref().unwrap().modifier, 2);
    ok(&mut vm, "show_troop_details", vec![i(7), pos_reg(1), i(300)]);
    assert_eq!(vm.v09.item_details.as_ref().unwrap().troop, 7);
    ok(&mut vm, "close_item_details", vec![]);
    assert!(vm.v09.item_details.is_none());

    // face keys: all fields + morph boundary 0/7 + errors.
    for (opn, field) in [
        ("face_keys_set_age", "age"),
        ("face_keys_set_beard", "beard"),
        ("face_keys_set_face_texture", "face_texture"),
        ("face_keys_set_hair", "hair"),
        ("face_keys_set_hair_color", "hair_color"),
        ("face_keys_set_hair_texture", "hair_texture"),
        ("face_keys_set_skin_color", "skin_color"),
    ] {
        ok(&mut vm, opn, vec![sreg(2), i(9)]);
        let _ = field;
    }
    ok(&mut vm, "face_keys_set_morph_key", vec![sreg(2), i(0), i(11)]);
    ok(&mut vm, "face_keys_set_morph_key", vec![sreg(2), i(7), i(22)]);
    let fk = vm.v09.face_keys.get(&2).cloned().unwrap_or_default();
    assert_eq!((fk.age, fk.hair, fk.skin_color, fk.morph[0], fk.morph[7]), (9, 9, 9, 11, 22));
    for (opn, want) in [
        ("face_keys_get_age", 9),
        ("face_keys_get_beard", 9),
        ("face_keys_get_face_texture", 9),
        ("face_keys_get_hair", 9),
        ("face_keys_get_hair_color", 9),
        ("face_keys_get_hair_texture", 9),
        ("face_keys_get_skin_color", 9),
    ] {
        ok(&mut vm, opn, vec![global("fk"), sreg(2)]);
        assert_eq!(g(&vm, "fk"), want, "{opn}");
    }
    ok(&mut vm, "face_keys_get_morph_key", vec![global("fk"), sreg(2), i(7)]);
    assert_eq!(g(&vm, "fk"), 22);
    for bad_key in [-1, 8] {
        assert_eq!(
            adhoc(&mut vm, "face_keys_set_morph_key", vec![sreg(2), i(bad_key), i(1)]),
            Err(SimError::InvalidValue { op: "face_keys_set_morph_key".into(), arg: "key_no".into(), value: bad_key })
        );
        assert_eq!(
            adhoc(&mut vm, "face_keys_get_morph_key", vec![global("fk"), sreg(2), i(bad_key)]),
            Err(SimError::InvalidValue { op: "face_keys_get_morph_key".into(), arg: "key_no".into(), value: bad_key })
        );
    }

    ok(&mut vm, "set_current_color", vec![i(10), i(20), i(30)]);
    assert_eq!(vm.v09.current_color, (10, 20, 30));
    ok(&mut vm, "set_background_mesh", vec![i(42)]);
    assert_eq!(vm.v09.background_mesh, 42);
    ok(&mut vm, "set_passage_menu", vec![i(7)]);
    assert_eq!(vm.v09.passage_menu, 7);
    ok(&mut vm, "omit_key_once", vec![i(99)]);
    assert_eq!(adhoc(&mut vm, "set_zoom_amount", vec![i(2000)]), Ok(true));
    ok(&mut vm, "store_repeat_object", vec![global("rep")]);
    assert_eq!(g(&vm, "rep"), 0);
    vm.v09.repeat_object = 6;
    ok(&mut vm, "store_repeat_object", vec![global("rep")]);
    assert_eq!(g(&vm, "rep"), 6);

    ok(&mut vm, "context_menu_add_item", vec![Arg::Text("@Strike".into()), i(77)]);
    assert_eq!(vm.v09.context_menu_items, vec![("Strike".to_owned(), 77)]);
    ok(&mut vm, "disable_menu_option", vec![]);
    assert_eq!(vm.v09.menu_option_disabled_count, 1);
    vm.v09.order_menu_open = true;
    ok(&mut vm, "close_order_menu", vec![]);
    assert!(!vm.v09.order_menu_open);
    ok(&mut vm, "cur_item_add_mesh", vec![Arg::Text("@mesh_a".into())]);
    ok(&mut vm, "cur_item_add_mesh", vec![Arg::Text("@mesh_b".into()), i(1), i(4)]);
    assert_eq!(vm.v09.cur_item_meshes.len(), 2);
    assert_eq!(vm.v09.cur_item_meshes[1], ("mesh_b".to_owned(), 1, 4));
    vm.strings[4] = "steel".into();
    ok(&mut vm, "cur_item_set_material", vec![sreg(4), i(-1)]);
    ok(&mut vm, "cur_item_set_material", vec![sreg(4), i(0), i(1), i(2)]);
    assert_eq!(vm.v09.cur_item_materials.len(), 2);
    assert_eq!(vm.v09.cur_item_materials[0], ("steel".to_owned(), -1, 0, 0));

    assert_eq!(
        adhoc(&mut vm, "change_screen_map", vec![i(1)]),
        Err(SimError::BadArity { op: "change_screen_map".into(), expected: "exact", got: 1 })
    );
    assert_eq!(
        adhoc(&mut vm, "mouse_get_position", vec![i(1), i(2)]),
        Err(SimError::BadArity { op: "mouse_get_position".into(), expected: "1", got: 2 })
    );
    assert_eq!(
        adhoc(&mut vm, "key_is_down", vec![]),
        Err(SimError::BadArity { op: "key_is_down".into(), expected: "1", got: 0 })
    );
    assert!(matches!(
        adhoc(&mut vm, "face_keys_get_age", vec![global("fk"), Arg::Name("not_a_string_reg".into())]),
        Err(SimError::BadTarget { .. })
    ));
}

#[test]
fn player_profile_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    assert_eq!(adhoc(&mut vm, "player_is_active", vec![i(0)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_is_active", vec![i(9)]), Ok(false));
    let seeded = PlayerState {
        active: true,
        team_no: 2,
        troop_id: 12,
        agent_id: 34,
        banner_id: 56,
        score: 78,
        kill_count: 9,
        death_count: 10,
        is_admin: true,
        is_muted: true,
        mute_for_everyone: true,
        ping: 55,
        gender: 1,
        unique_id: 777,
        is_busy_with_menus: true,
        value_of_original_items: 900,
        spawn_items: BTreeMap::from([(0, 101)]),
        picked_up_items: BTreeMap::from([(1, 202)]),
        face_keys: ["k1".into(), "k2".into()],
    };
    vm.v09.players.insert(9, seeded);
    for (op_name, field_dest, want) in [
        ("player_get_team_no", "team", 2),
        ("player_get_troop_id", "troop", 12),
        ("player_get_agent_id", "agent", 34),
        ("player_get_banner_id", "banner", 56),
        ("player_get_score", "score", 78),
        ("player_get_kill_count", "kills", 9),
        ("player_get_death_count", "deaths", 10),
        ("player_get_is_muted", "muted", 1),
        ("player_get_ping", "ping", 55),
        ("player_get_gender", "gender", 1),
        ("player_get_unique_id", "uid", 777),
        ("player_get_value_of_original_items", "orig", 900),
    ] {
        ok(&mut vm, op_name, vec![global(field_dest), i(9)]);
        assert_eq!(g(&vm, field_dest), want, "{op_name}");
    }
    assert_eq!(adhoc(&mut vm, "player_is_admin", vec![i(9)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_is_busy_with_menus", vec![i(9)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_has_item", vec![i(101)]), Ok(false));
    // local player (0) item conditions
    ok(&mut vm, "player_add_spawn_item", vec![i(0), i(3), i(401)]);
    ok(&mut vm, "player_get_item_id", vec![global("it"), i(0), i(3)]);
    assert_eq!(g(&vm, "it"), 401);
    assert_eq!(adhoc(&mut vm, "player_has_item", vec![i(401)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_item_slot_is_picked_up", vec![i(0), i(3)]), Ok(false));
    vm.v09.players.entry(0).or_default().picked_up_items.insert(4, 402);
    assert_eq!(adhoc(&mut vm, "player_item_slot_is_picked_up", vec![i(0), i(4)]), Ok(true));
    ok(&mut vm, "player_save_picked_up_items_for_next_spawn", vec![i(0)]);
    assert_eq!(vm.v09.players.get(&0).unwrap().spawn_items.get(&4), Some(&402));

    ok(&mut vm, "player_set_troop_id", vec![i(3), i(21)]);
    ok(&mut vm, "player_set_team_no", vec![i(3), i(4)]);
    ok(&mut vm, "player_set_kill_count", vec![i(3), i(5)]);
    ok(&mut vm, "player_set_death_count", vec![i(3), i(6)]);
    ok(&mut vm, "player_set_score", vec![i(3), i(7)]);
    ok(&mut vm, "player_set_is_admin", vec![i(3), i(1)]);
    ok(&mut vm, "player_set_is_muted", vec![i(3), i(1), i(1)]);
    assert_eq!(adhoc(&mut vm, "player_is_admin", vec![i(3)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_is_active", vec![i(3)]), Ok(true));
    let p3 = vm.v09.players.get(&3).unwrap();
    assert_eq!((p3.troop_id, p3.team_no, p3.kill_count, p3.death_count, p3.score), (21, 4, 5, 6, 7));
    assert!(p3.is_muted && p3.mute_for_everyone);

    ok(&mut vm, "player_set_slot", vec![i(3), i(5), i(88)]);
    ok(&mut vm, "player_get_slot", vec![global("ps"), i(3), i(5)]);
    assert_eq!(g(&vm, "ps"), 88);
    assert_eq!(adhoc(&mut vm, "player_slot_eq", vec![i(3), i(5), i(88)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "player_slot_ge", vec![i(3), i(5), i(89)]), Ok(false));

    ok(&mut vm, "str_store_string", vec![sreg(5), Arg::Text("@face".into())]);
    ok(&mut vm, "player_set_face_keys", vec![i(4), sreg(5)]);
    assert_eq!(vm.v09.players.get(&4).unwrap().face_keys[0], "face");
    ok(&mut vm, "player_control_agent", vec![i(4), i(77)]);
    assert_eq!(vm.agent_state(77).player_id, 4);
    ok(&mut vm, "player_get_agent_id", vec![global("pa"), i(4)]);
    assert_eq!(g(&vm, "pa"), 77);
    ok(&mut vm, "player_spawn_new_agent", vec![i(4), i(3)]);
    let spawned = vm.v09.players.get(&4).unwrap().agent_id;
    assert!(vm.agents.contains(&spawned));
    assert_eq!(vm.agent_state(spawned).entry_no, 3);
    assert_eq!(vm.agent_state(spawned).player_id, 4);

    ok(&mut vm, "profile_set_banner_id", vec![i(123)]);
    ok(&mut vm, "profile_get_banner_id", vec![global("pb")]);
    assert_eq!(g(&vm, "pb"), 123);
    ok(&mut vm, "set_player_troop", vec![i(99)]);
    assert_eq!(vm.v09.players.get(&0).unwrap().troop_id, 99);
    ok(&mut vm, "player_get_item_id", vec![global("empty"), i(9), i(2)]);
    assert_eq!(g(&vm, "empty"), -1);
    assert_eq!(
        adhoc(&mut vm, "player_get_slot", vec![global("ps"), i(3)]),
        Err(SimError::BadArity { op: "player_get_slot".into(), expected: "3", got: 2 })
    );
    assert_eq!(
        adhoc(&mut vm, "player_set_is_muted", vec![i(1)]),
        Err(SimError::BadArity { op: "player_set_is_muted".into(), expected: ">=2", got: 1 })
    );
    assert_eq!(
        adhoc(&mut vm, "player_get_agent_id", vec![global("pa"), i(4), i(0)]),
        Err(SimError::BadArity { op: "player_get_agent_id".into(), expected: "2", got: 3 })
    );
}

#[test]
fn multiplayer_server_team_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    // server set/get pairs
    for (setn, getn, field, val) in [
        ("server_set_add_to_game_servers_list", "server_get_add_to_game_servers_list", "srv_add", 1),
        ("server_set_anti_cheat", "server_get_anti_cheat", "srv_ac", 1),
        ("server_set_combat_speed", "server_get_combat_speed", "srv_cs", 2),
        ("server_set_control_block_dir", "server_get_control_block_dir", "srv_cbd", 1),
        ("server_set_friendly_fire", "server_get_friendly_fire", "srv_ff", 1),
        ("server_set_friendly_fire_damage_friend_ratio", "server_get_friendly_fire_damage_friend_ratio", "srv_ffd", 80),
        ("server_set_friendly_fire_damage_self_ratio", "server_get_friendly_fire_damage_self_ratio", "srv_ffs", 25),
        ("server_set_ghost_mode", "server_get_ghost_mode", "srv_gm", 1),
        ("server_set_max_num_players", "server_get_max_num_players", "srv_mnp", 64),
        ("server_set_melee_friendly_fire", "server_get_melee_friendly_fire", "srv_mff", 1),
    ] {
        ok(&mut vm, setn, vec![i(val)]);
        ok(&mut vm, getn, vec![global(field)]);
        assert_eq!(g(&vm, field), val, "{getn}");
    }
    ok(&mut vm, "server_get_changing_game_type_allowed", vec![global("cga")]);
    ok(&mut vm, "server_get_renaming_server_allowed", vec![global("rsa")]);
    assert_eq!((g(&vm, "cga"), g(&vm, "rsa")), (0, 0));
    vm.v09.server.changing_game_type_allowed = 1;
    vm.v09.server.renaming_server_allowed = 1;
    ok(&mut vm, "server_get_changing_game_type_allowed", vec![global("cga")]);
    ok(&mut vm, "server_get_renaming_server_allowed", vec![global("rsa")]);
    assert_eq!((g(&vm, "cga"), g(&vm, "rsa")), (1, 1));
    ok(&mut vm, "server_set_name", vec![Arg::Text("@MyServer".into())]);
    ok(&mut vm, "server_set_password", vec![Arg::Text("@pw".into())]);
    ok(&mut vm, "server_set_welcome_message", vec![Arg::Text("@Welcome".into())]);
    assert_eq!((vm.server_name.as_str(), vm.server_password.as_str(), vm.welcome_message.as_str()), ("MyServer", "pw", "Welcome"));
    ok(&mut vm, "server_add_message_to_log", vec![Arg::Text("@line".into())]);
    assert_eq!(vm.v09.server.log, vec!["line".to_owned()]);

    // multiplayer getters / sends / actions
    vm.v09.mp_max_players = 32;
    ok(&mut vm, "get_max_players", vec![global("mpmax")]);
    assert_eq!(g(&vm, "mpmax"), 32);
    vm.v09.mp_my_gold = 500;
    vm.v09.mp_my_player = 1;
    vm.v09.mp_my_team = 2;
    vm.v09.mp_my_troop = 3;
    for (opn, field, want) in [
        ("multiplayer_get_my_gold", "mg", 500),
        ("multiplayer_get_my_player", "mp", 1),
        ("multiplayer_get_my_team", "mt", 2),
        ("multiplayer_get_my_troop", "mtr", 3),
    ] {
        ok(&mut vm, opn, vec![global(field)]);
        assert_eq!(g(&vm, field), want);
    }
    assert_eq!(adhoc(&mut vm, "multiplayer_is_server", vec![]), Ok(false));
    assert_eq!(adhoc(&mut vm, "multiplayer_is_dedicated_server", vec![]), Ok(false));
    vm.v09.mp_is_server = true;
    vm.v09.mp_dedicated_server = true;
    assert_eq!(adhoc(&mut vm, "multiplayer_is_server", vec![]), Ok(true));
    assert_eq!(adhoc(&mut vm, "multiplayer_is_dedicated_server", vec![]), Ok(true));
    ok(&mut vm, "multiplayer_set_my_troop", vec![i(9)]);
    assert_eq!(vm.v09.mp_my_troop, 9);
    ok(&mut vm, "multiplayer_find_spawn_point", vec![global("sp"), i(0), i(1), i(0)]);
    assert_eq!(g(&vm, "sp"), 0);
    vm.v09.mp_spawn_point = 5;
    ok(&mut vm, "multiplayer_find_spawn_point", vec![global("sp"), i(0), i(1), i(0)]);
    assert_eq!(g(&vm, "sp"), 5);

    ok(&mut vm, "multiplayer_send_message_to_player", vec![i(4), i(10)]);
    ok(&mut vm, "multiplayer_send_message_to_server", vec![i(11)]);
    ok(&mut vm, "multiplayer_send_int_to_player", vec![i(4), i(12), i(77)]);
    ok(&mut vm, "multiplayer_send_int_to_server", vec![i(13), i(78)]);
    ok(&mut vm, "multiplayer_send_2_int_to_player", vec![i(4), i(14), i(1), i(2)]);
    ok(&mut vm, "multiplayer_send_2_int_to_server", vec![i(15), i(3), i(4)]);
    ok(&mut vm, "multiplayer_send_3_int_to_player", vec![i(4), i(16), i(1), i(2), i(3)]);
    ok(&mut vm, "multiplayer_send_3_int_to_server", vec![i(17), i(1), i(2), i(3)]);
    ok(&mut vm, "multiplayer_send_4_int_to_player", vec![i(4), i(18), i(1), i(2), i(3), i(4)]);
    ok(&mut vm, "multiplayer_send_4_int_to_server", vec![i(19), i(1), i(2), i(3), i(4)]);
    vm.strings[6] = "hello".into();
    ok(&mut vm, "multiplayer_send_string_to_player", vec![i(4), i(20), sreg(6)]);
    ok(&mut vm, "multiplayer_send_string_to_server", vec![i(21), sreg(6)]);
    let msgs = &vm.v09.mp_messages;
    assert_eq!(msgs.len(), 12);
    assert_eq!((msgs[0].to, msgs[0].kind.as_str(), msgs[0].message_type), (Some(4), "message", 10));
    assert_eq!((msgs[1].to, msgs[1].message_type), (None, 11));
    assert_eq!((msgs[2].kind.as_str(), msgs[2].values.as_slice()), ("1_int", &[77][..]));
    assert_eq!(msgs[3].values.as_slice(), &[78]);
    assert_eq!(msgs[4].values.as_slice(), &[1, 2]);
    assert_eq!(msgs[6].values.as_slice(), &[1, 2, 3]);
    assert_eq!(msgs[8].values.as_slice(), &[1, 2, 3, 4]);
    assert_eq!(msgs[10].to, Some(4));
    assert_eq!(msgs[10].text.as_deref(), Some("hello"));
    assert_eq!(msgs[11].to, None);
    assert_eq!(msgs[11].text.as_deref(), Some("hello"));
    ok(&mut vm, "kick_player", vec![i(9)]);
    ok(&mut vm, "ban_player", vec![i(9), i(1), i(2)]);
    ok(&mut vm, "ban_player_using_saved_ban_info", vec![]);
    assert!(!vm.v09.mp_saved_ban_info);
    ok(&mut vm, "save_ban_info_of_player", vec![i(9)]);
    assert!(vm.v09.mp_saved_ban_info);
    ok(&mut vm, "select_enemy", vec![i(2)]);
    ok(&mut vm, "multiplayer_clear_scene", vec![]);
    vm.v09.mp_actions.clear();
    ok(&mut vm, "multiplayer_make_everyone_enemy", vec![]);
    assert!(vm.v09.mp_actions.iter().any(|(n, _)| n == "multiplayer_make_everyone_enemy"));

    ok(&mut vm, "start_multiplayer_mission", vec![i(5), i(8), i(1)]);
    assert_eq!(vm.current_scene, Some(8));
    assert_eq!(vm.v09.mp_last_mission, Some((5, 8, true)));

    // team records + slots + orders + relations
    for (setn, getn, field, team, val) in [
        ("team_set_score", "team_get_score", "ts", 1, 40),
        ("team_set_bot_kill_count", "team_get_bot_kill_count", "tbk", 1, 3),
        ("team_set_bot_death_count", "team_get_bot_death_count", "tbd", 1, 4),
        ("team_set_faction", "team_get_faction", "tf", 1, 2),
        ("team_set_leader", "team_get_leader", "tl", 1, 6),
    ] {
        ok(&mut vm, setn, vec![i(team), i(val)]);
        ok(&mut vm, getn, vec![global(field), i(team)]);
        assert_eq!(g(&vm, field), val, "{getn}");
    }
    ok(&mut vm, "team_set_slot", vec![i(1), i(5), i(99)]);
    ok(&mut vm, "team_get_slot", vec![global("tsl"), i(1), i(5)]);
    assert_eq!(g(&vm, "tsl"), 99);
    assert_eq!(adhoc(&mut vm, "team_slot_eq", vec![i(1), i(5), i(99)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "team_slot_ge", vec![i(1), i(5), i(100)]), Ok(false));
    ok(&mut vm, "team_set_order_position", vec![i(1), i(2), i(3)]);
    vm.v09.team_orders.get_mut(&(1, 2)).unwrap().position = Pos { x_um: 7, y_um: 8, z_um: 9, rot_z_deg: 0 };
    ok(&mut vm, "team_get_order_position", vec![pos_reg(1), i(1), i(2)]);
    assert_eq!(vm.positions[1].x_um, 7);
    ok(&mut vm, "team_give_order", vec![i(1), i(2), i(13)]);
    assert_eq!(vm.v09.team_orders.get(&(1, 2)).unwrap().order_id, 13);
    for (getn, field, want) in [
        ("team_get_gap_distance", "gap", 5),
        ("team_get_hold_fire_order", "hold", 1),
        ("team_get_movement_order", "move", 2),
        ("team_get_riding_order", "ride", 3),
        ("team_get_weapon_usage_order", "weapon", 4),
    ] {
        if want != 0 {
            let o = vm.v09.team_orders.get_mut(&(1, 2)).unwrap();
            match field {
                "gap" => o.gap_distance = want,
                "hold" => o.hold_fire = want,
                "move" => o.movement_order = want,
                "ride" => o.riding_order = want,
                _ => o.weapon_usage_order = want,
            }
        }
        ok(&mut vm, getn, vec![global(field), i(1), i(2)]);
        assert_eq!(g(&vm, field), want, "{getn}");
    }
    ok(&mut vm, "team_set_order_listener", vec![i(1), i(2), i(1)]);
    assert_eq!(adhoc(&mut vm, "class_is_listening_order", vec![i(1), i(2)]), Ok(true));
    ok(&mut vm, "team_set_order_listener", vec![i(1), i(2), i(0)]);
    assert_eq!(adhoc(&mut vm, "class_is_listening_order", vec![i(1), i(2)]), Ok(false));
    ok(&mut vm, "team_set_order_listener", vec![i(1), i(2), i(1)]);
    ok(&mut vm, "team_set_order_listener", vec![i(1), i(-1), i(0)]);
    assert_eq!(adhoc(&mut vm, "class_is_listening_order", vec![i(1), i(2)]), Ok(false));

    ok(&mut vm, "team_set_relation", vec![i(1), i(2), i(-1)]);
    assert_eq!(adhoc(&mut vm, "teams_are_enemies", vec![i(1), i(2)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "teams_are_enemies", vec![i(2), i(1)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "teams_are_enemies", vec![i(1), i(1)]), Ok(false));
    ok(&mut vm, "team_set_relation", vec![i(1), i(2), i(1)]);
    assert_eq!(adhoc(&mut vm, "teams_are_enemies", vec![i(1), i(2)]), Ok(false));

    // team counts from live agents
    let mut vm = Vm::new();
    vm.agents = vec![1, 2];
    vm.agent_states.insert(1, AgentState { team: 0, ..Default::default() });
    vm.agent_states.insert(2, AgentState { team: 1, ..Default::default() });
    assert_eq!(adhoc(&mut vm, "num_active_teams_le", vec![i(2)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "num_active_teams_le", vec![i(1)]), Ok(false));
    ok(&mut vm, "store_normalized_team_count", vec![global("ntc"), i(0)]);
    assert_eq!(g(&vm, "ntc"), 1);
    ok(&mut vm, "store_remaining_team_no", vec![global("rtn")]);
    assert_eq!(g(&vm, "rtn"), 0);

    assert_eq!(
        adhoc(&mut vm, "server_set_anti_cheat", vec![]),
        Err(SimError::BadArity { op: "server_set_anti_cheat".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        adhoc(&mut vm, "team_set_relation", vec![i(1), i(2)]),
        Err(SimError::BadArity { op: "team_set_relation".into(), expected: "3", got: 2 })
    );
    assert_eq!(
        adhoc(&mut vm, "multiplayer_send_4_int_to_server", vec![i(1); 4]),
        Err(SimError::BadArity { op: "multiplayer_send_4_int_to_server".into(), expected: "exact", got: 4 })
    );
}

#[test]
fn options_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    for (setn, getn, field, val) in [
        ("options_set_battle_size", "options_get_battle_size", "bs", 750),
        ("options_set_campaign_ai", "options_get_campaign_ai", "cai", 2),
        ("options_set_combat_ai", "options_get_combat_ai", "coai", 0),
        ("options_set_combat_speed", "options_get_combat_speed", "cs", 4),
        ("options_set_damage_to_friends", "options_get_damage_to_friends", "df", 1),
        ("options_set_damage_to_player", "options_get_damage_to_player", "dp", 0),
    ] {
        ok(&mut vm, setn, vec![i(val)]);
        ok(&mut vm, getn, vec![global(field)]);
        assert_eq!(g(&vm, field), val, "{getn}");
    }
    ok(&mut vm, "allow_ironman", vec![i(1)]);
    assert_eq!(vm.v09.options.ironman_allowed, 1);
    ok(&mut vm, "auto_save", vec![]);
    ok(&mut vm, "auto_save", vec![]);
    assert_eq!(vm.v09.options.auto_save_calls, 2);
    ok(&mut vm, "auto_set_meta_mission_at_end_commited", vec![]);
    assert!(vm.v09.options.auto_set_meta_mission_committed);
    vm.v09.options.reduce_campaign_ai = 3;
    vm.v09.options.average_game_difficulty = 4;
    ok(&mut vm, "game_get_reduce_campaign_ai", vec![global("rca")]);
    ok(&mut vm, "get_average_game_difficulty", vec![global("agd")]);
    assert_eq!((g(&vm, "rca"), g(&vm, "agd")), (3, 4));
    assert_eq!(adhoc(&mut vm, "game_in_multiplayer_mode", vec![]), Ok(false));
    assert_eq!(adhoc(&mut vm, "in_meta_mission", vec![]), Ok(false));
    assert_eq!(adhoc(&mut vm, "is_edit_mode_enabled", vec![]), Ok(false));
    assert_eq!(adhoc(&mut vm, "is_trial_version", vec![]), Ok(false));
    vm.v09.options.in_multiplayer_mode = true;
    vm.v09.options.meta_mission = true;
    vm.v09.options.edit_mode_enabled = true;
    vm.v09.options.trial_version = true;
    assert_eq!(adhoc(&mut vm, "game_in_multiplayer_mode", vec![]), Ok(true));
    assert_eq!(adhoc(&mut vm, "in_meta_mission", vec![]), Ok(true));
    assert_eq!(adhoc(&mut vm, "is_edit_mode_enabled", vec![]), Ok(true));
    assert_eq!(adhoc(&mut vm, "is_trial_version", vec![]), Ok(true));
    assert_eq!(
        adhoc(&mut vm, "options_get_battle_size", vec![]),
        Err(SimError::BadArity { op: "options_get_battle_size".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        adhoc(&mut vm, "auto_save", vec![i(0)]),
        Err(SimError::BadArity { op: "auto_save".into(), expected: "exact", got: 1 })
    );
    assert_eq!(
        adhoc(&mut vm, "game_in_multiplayer_mode", vec![i(0)]),
        Err(SimError::BadArity { op: "game_in_multiplayer_mode".into(), expected: "exact", got: 1 })
    );
}

#[test]
fn geometry_time_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    vm.run_ops(&[op("set_fixed_point_multiplier", vec![i(1000)])]).unwrap();
    vm.positions[1] = Pos { x_um: 0, y_um: 0, z_um: 0, rot_z_deg: 0 };
    vm.positions[2] = Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 1_000_000, rot_z_deg: 0 };
    ok(&mut vm, "get_distance_between_positions_in_meters", vec![global("m"), pos_reg(1), pos_reg(2)]);
    assert_eq!(g(&vm, "m"), 5, "3-4-5 m with 1 m z rounds to 5?");
    // 3-4-1 => sqrt(26)=5.099 -> 5
    ok(&mut vm, "get_sq_distance_between_positions", vec![global("sqc"), pos_reg(1), pos_reg(2)]);
    assert!((g(&vm, "sqc") - 260_000).abs() <= 2, "sq cm approx 260000, got {}", g(&vm, "sqc"));
    ok(&mut vm, "get_sq_distance_between_positions_in_meters", vec![global("sqm"), pos_reg(1), pos_reg(2)]);
    assert!((g(&vm, "sqm") - 26).abs() <= 1);
    ok(&mut vm, "get_sq_distance_between_position_heights", vec![global("sqh"), pos_reg(1), pos_reg(2)]);
    assert_eq!(g(&vm, "sqh"), 10_000);
    vm.positions[2] = Pos { x_um: 1_000_000, y_um: 0, z_um: 0, rot_z_deg: 0 };
    ok(&mut vm, "get_angle_between_positions", vec![global("ang"), pos_reg(1), pos_reg(2)]);
    assert_eq!(g(&vm, "ang"), 0);
    vm.positions[2] = Pos { x_um: 0, y_um: 1_000_000, z_um: 0, rot_z_deg: 0 };
    ok(&mut vm, "get_angle_between_positions", vec![global("ang"), pos_reg(1), pos_reg(2)]);
    assert_eq!(g(&vm, "ang"), 90_000);
    vm.fixed_point_multiplier = 0;
    assert_eq!(
        adhoc(&mut vm, "get_angle_between_positions", vec![global("ang"), pos_reg(1), pos_reg(2)]),
        Err(SimError::DivisionByZero { op: "get_angle_between_positions".into() })
    );
    vm.fixed_point_multiplier = 1000;

    vm.v09.scene_min = Pos { x_um: -10, y_um: -20, z_um: -30, rot_z_deg: 0 };
    vm.v09.scene_max = Pos { x_um: 40, y_um: 50, z_um: 60, rot_z_deg: 0 };
    ok(&mut vm, "get_scene_boundaries", vec![pos_reg(3), pos_reg(4)]);
    assert_eq!((vm.positions[3].x_um, vm.positions[4].z_um), (-10, 60));
    vm.v09.trigger_object_position = vm.positions[4];
    ok(&mut vm, "get_trigger_object_position", vec![pos_reg(5)]);
    assert_eq!(vm.positions[5], vm.positions[4]);
    vm.v09.level_boundaries.insert(3, 77);
    ok(&mut vm, "get_level_boundary", vec![global("lb"), i(3)]);
    assert_eq!(g(&vm, "lb"), 77);
    ok(&mut vm, "get_level_boundary", vec![global("lb0"), i(4)]);
    assert_eq!(g(&vm, "lb0"), 0);
    vm.v09.operation_set_version = 7;
    ok(&mut vm, "get_operation_set_version", vec![global("osv")]);
    assert_eq!(g(&vm, "osv"), 7);
    ok(&mut vm, "set_physics_delta_time", vec![i(25)]);
    assert_eq!(vm.v09.physics_delta_time_fp, 25);
    ok(&mut vm, "set_position_delta", vec![i(1), i(2), i(3)]);
    assert_eq!(vm.v09.position_delta, (1, 2, 3));
    assert_eq!(adhoc(&mut vm, "cast_ray", vec![i(0), pos_reg(1), pos_reg(2)]), Ok(false));
    assert_eq!(adhoc(&mut vm, "cast_ray", vec![i(0), pos_reg(1), pos_reg(2), i(100)]), Ok(false));
    assert_eq!(
        adhoc(&mut vm, "cast_ray", vec![i(0), pos_reg(1), pos_reg(2), i(-1)]),
        Err(SimError::InvalidValue { op: "cast_ray".into(), arg: "ray_length".into(), value: -1 })
    );

    vm.positions[1] = Pos { x_um: 0, y_um: 0, z_um: 2_000_000, rot_z_deg: 0 };
    ok(&mut vm, "position_get_distance_to_ground_level", vec![global("gld"), pos_reg(1)]);
    assert_eq!(g(&vm, "gld"), 200, "2 m = 200 cm (guess unit)");
    ok(&mut vm, "position_get_distance_to_terrain", vec![global("trd"), pos_reg(1)]);
    assert_eq!(g(&vm, "trd"), 2000, "2 m fixed-point x1000");
    ok(&mut vm, "position_set_z_to_ground_level", vec![pos_reg(1)]);
    assert_eq!(vm.positions[1].z_um, 0);
    assert_eq!(adhoc(&mut vm, "position_has_line_of_sight_to_position", vec![pos_reg(1), pos_reg(2)]), Ok(true));
    vm.v09.line_of_sight_clear = false;
    assert_eq!(adhoc(&mut vm, "position_has_line_of_sight_to_position", vec![pos_reg(1), pos_reg(2)]), Ok(false));
    // position_is_behind_position: p2 facing +x, p1 at -x is behind
    vm.positions[1] = Pos { x_um: -1_000_000, y_um: 0, z_um: 0, rot_z_deg: 0 };
    vm.positions[2] = Pos { x_um: 0, y_um: 0, z_um: 0, rot_z_deg: 0 };
    assert_eq!(adhoc(&mut vm, "position_is_behind_position", vec![pos_reg(1), pos_reg(2)]), Ok(true));
    vm.positions[1] = Pos { x_um: 1_000_000, y_um: 0, z_um: 0, rot_z_deg: 0 };
    assert_eq!(adhoc(&mut vm, "position_is_behind_position", vec![pos_reg(1), pos_reg(2)]), Ok(false));

    vm.time_of_day = 22;
    assert_eq!(adhoc(&mut vm, "is_currently_night", vec![]), Ok(true));
    vm.time_of_day = 12;
    assert_eq!(adhoc(&mut vm, "is_currently_night", vec![]), Ok(false));
    vm.current_scene = Some(42);
    ok(&mut vm, "store_current_scene", vec![global("sc")]);
    assert_eq!(g(&vm, "sc"), 42);
    vm.current_scene = None;
    ok(&mut vm, "store_current_scene", vec![global("sc")]);
    assert_eq!(g(&vm, "sc"), -1);
    let hours = vm.current_hours;
    ok(&mut vm, "rest_for_hours", vec![i(5), i(1), i(1)]);
    assert_eq!(vm.current_hours, hours + 5);
    ok(&mut vm, "rest_for_hours_interactive", vec![i(3)]);
    assert_eq!(vm.current_hours, hours + 8);
    assert_eq!(vm.v09.rest_calls.len(), 2);

    assert_eq!(
        adhoc(&mut vm, "set_physics_delta_time", vec![]),
        Err(SimError::BadArity { op: "set_physics_delta_time".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        adhoc(&mut vm, "rest_for_hours", vec![i(1), i(1), i(1), i(1)]),
        Err(SimError::BadArity { op: "rest_for_hours".into(), expected: "1..=3", got: 4 })
    );
}

#[test]
fn sound_music_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    ok(&mut vm, "music_set_culture", vec![i(2)]);
    ok(&mut vm, "music_set_situation", vec![i(3)]);
    assert_eq!((vm.v09.music_culture, vm.v09.music_situation), (2, 3));
    ok(&mut vm, "play_cue_track", vec![i(10)]);
    assert_eq!(vm.v09.cue_track, 10);
    ok(&mut vm, "play_sound", vec![i(11), i(1)]);
    ok(&mut vm, "play_sound", vec![i(12)]);
    assert_eq!((vm.v09.last_sound_channel, vm.v09.next_sound_channel), (2, 3));
    vm.positions[1] = Pos { x_um: 10, y_um: 20, z_um: 30, rot_z_deg: 0 };
    ok(&mut vm, "play_sound_at_position", vec![i(13), pos_reg(1), i(2)]);
    ok(&mut vm, "play_sound_at_position", vec![i(14), pos_reg(1)]);
    assert_eq!(vm.v09.last_sound_channel, 4);
    ok(&mut vm, "store_last_sound_channel", vec![global("ch")]);
    assert_eq!(g(&vm, "ch"), 4);
    ok(&mut vm, "play_track", vec![i(15)]);
    ok(&mut vm, "play_track", vec![i(16), i(1)]);
    assert_eq!((vm.v09.track, vm.v09.track_options), (16, 1));
    ok(&mut vm, "stop_sound_channel", vec![i(4)]);
    assert_eq!(vm.v09.stopped_sound_channels, vec![4]);
    ok(&mut vm, "stop_all_sounds", vec![]);
    ok(&mut vm, "stop_all_sounds", vec![i(1)]);
    assert_eq!(vm.v09.stop_all_sounds_calls, 2);
    assert_eq!(vm.v09.sound_dispatches.len(), 10);
    assert_eq!(vm.v09.sound_dispatches[2].3, None);
    assert_eq!(vm.v09.sound_dispatches[4].3, Some(vm.positions[1]));
    assert_eq!(
        adhoc(&mut vm, "play_cue_track", vec![]),
        Err(SimError::BadArity { op: "play_cue_track".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        adhoc(&mut vm, "play_sound", vec![i(1), i(0), i(0)]),
        Err(SimError::BadArity { op: "play_sound".into(), expected: "1..=2", got: 3 })
    );
}

#[test]
fn graphics_shader_particles_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    ok(&mut vm, "set_global_cloud_amount", vec![i(150)]);
    ok(&mut vm, "set_global_haze_amount", vec![i(-5)]);
    ok(&mut vm, "get_global_cloud_amount", vec![global("cl")]);
    ok(&mut vm, "get_global_haze_amount", vec![global("hz")]);
    assert_eq!((g(&vm, "cl"), g(&vm, "hz")), (100, 0), "clamped 0..100");
    ok(&mut vm, "set_startup_sun_light", vec![i(1), i(2), i(3)]);
    ok(&mut vm, "set_startup_ambient_light", vec![i(4), i(5), i(6)]);
    ok(&mut vm, "set_startup_ground_ambient_light", vec![i(7), i(8), i(9)]);
    ok(&mut vm, "get_startup_sun_light", vec![pos_reg(1)]);
    ok(&mut vm, "get_startup_ambient_light", vec![pos_reg(2)]);
    ok(&mut vm, "get_startup_ground_ambient_light", vec![pos_reg(3)]);
    assert_eq!((vm.positions[1].x_um, vm.positions[1].z_um), (1, 3));
    assert_eq!((vm.positions[2].y_um, vm.positions[3].x_um), (5, 7));

    ok(&mut vm, "set_fog_distance", vec![i(150)]);
    ok(&mut vm, "set_fog_distance", vec![i(200), i(0xFF736252)]);
    assert_eq!((vm.v09.fog_distance, vm.v09.fog_color), (200, 0xFF736252));
    ok(&mut vm, "set_rain", vec![i(1), i(100)]);
    assert_eq!((vm.v09.rain_type, vm.v09.rain_strength), (1, 100));
    ok(&mut vm, "set_skybox", vec![i(2), i(3)]);
    assert_eq!(vm.v09.skybox, (2, 3));
    ok(&mut vm, "set_river_shader_to_mud", vec![]);
    assert!(vm.v09.river_mud);
    ok(&mut vm, "rebuild_shadow_map", vec![]);
    assert_eq!(vm.v09.shadow_rebuild_calls, 1);
    ok(&mut vm, "set_postfx", vec![]);
    assert_eq!(vm.v09.postfx_calls, 1);
    assert_eq!(
        adhoc(&mut vm, "set_postfx", vec![i(0); 17]),
        Err(SimError::BadArity { op: "set_postfx".into(), expected: "range", got: 17 })
    );

    ok(&mut vm, "set_shader_param_int", vec![Arg::Text("@i_param".into()), i(-7)]);
    ok(&mut vm, "set_shader_param_float", vec![Arg::Text("@f_param".into()), i(1500)]);
    ok(&mut vm, "set_shader_param_float4", vec![Arg::Text("@v4".into()), i(1), i(2), i(3), i(4)]);
    ok(&mut vm, "set_shader_param_float4x4", vec![Arg::Text("@m4".into()), i(1), i(2), i(3), i(4), i(5), i(6), i(7), i(8), i(9), i(10), i(11), i(12)]);
    assert_eq!(vm.v09.shader_ints.get("i_param"), Some(&-7));
    assert_eq!(vm.v09.shader_floats.get("f_param"), Some(&1500));
    assert_eq!(vm.v09.shader_float4s.get("v4"), Some(&[1, 2, 3, 4]));
    assert_eq!(vm.v09.shader_float4x4s.get("m4").map(|m| (m[0], m[11])), Some((1, 12)));

    ok(&mut vm, "add_point_light", vec![i(10), i(30)]);
    ok(&mut vm, "add_point_light", vec![]);
    ok(&mut vm, "add_point_light_to_entity", vec![i(0), i(0)]);
    assert_eq!(vm.v09.point_lights.len(), 2);
    assert_eq!(vm.v09.point_lights_to_entity, vec![(0, 0)]);
    for bad in [-1, 101] {
        assert_eq!(
            adhoc(&mut vm, "add_point_light", vec![i(bad), i(10)]),
            Err(SimError::InvalidValue { op: "add_point_light".into(), arg: "flicker_magnitude".into(), value: bad })
        );
    }
    ok(&mut vm, "particle_system_add_new", vec![i(5)]);
    ok(&mut vm, "particle_system_add_new", vec![i(6), pos_reg(1)]);
    assert_eq!(vm.v09.particle_systems_added.len(), 2);
    ok(&mut vm, "particle_system_burst", vec![i(5), pos_reg(1), i(100)]);
    ok(&mut vm, "particle_system_burst", vec![i(5), pos_reg(1)]);
    ok(&mut vm, "particle_system_burst_no_sync", vec![i(6), pos_reg(1), i(50)]);
    assert_eq!(vm.v09.particle_bursts.len(), 3);
    assert_eq!(vm.v09.particle_bursts[1].2, 0);
    assert!(vm.v09.particle_bursts[2].3);
    ok(&mut vm, "particle_system_emit", vec![i(5), i(9000000)]);
    ok(&mut vm, "particle_system_emit", vec![i(5), i(10), i(20)]);
    assert_eq!(vm.v09.particle_emits, vec![(5, 9000000, 0), (5, 10, 20)]);
    ok(&mut vm, "ai_mesh_face_group_show_hide", vec![i(3), i(1)]);
    assert_eq!(vm.v09.ai_mesh_face_groups.get(&3), Some(&true));
    ok(&mut vm, "ai_mesh_face_group_show_hide", vec![i(3), i(0)]);
    assert_eq!(vm.v09.ai_mesh_face_groups.get(&3), Some(&false));
    assert_eq!(
        adhoc(&mut vm, "add_point_light", vec![i(1), i(2), i(3)]),
        Err(SimError::BadArity { op: "add_point_light".into(), expected: "range", got: 3 })
    );
    assert_eq!(
        adhoc(&mut vm, "set_skybox", vec![i(1)]),
        Err(SimError::BadArity { op: "set_skybox".into(), expected: "2", got: 1 })
    );
}

#[test]
fn prop_deform_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    vm.run_ops(&[op("scene_prop_get_instance", vec![global("h1"), i(10), i(0)])]).unwrap();
    let h1 = vm.global("h1");
    vm.run_ops(&[op("scene_prop_get_instance", vec![global("h2"), i(10), i(1)])]).unwrap();
    let h2 = vm.global("h2");
    ok(&mut vm, "prop_instance_deform_to_time", vec![i(h1), i(42)]);
    ok(&mut vm, "prop_instance_get_current_deform_frame", vec![global("fr"), i(h1)]);
    ok(&mut vm, "prop_instance_get_current_deform_progress", vec![global("pr"), i(h1)]);
    assert_eq!((g(&vm, "fr"), g(&vm, "pr")), (42, 100));
    ok(&mut vm, "prop_instance_deform_in_range", vec![i(h1), i(0), i(10), i(1000)]);
    vm.advance_mission_ms(250);
    ok(&mut vm, "prop_instance_get_current_deform_frame", vec![global("fr"), i(h1)]);
    ok(&mut vm, "prop_instance_get_current_deform_progress", vec![global("pr"), i(h1)]);
    assert_eq!((g(&vm, "fr"), g(&vm, "pr")), (3, 25), "round to nearest at 25%");
    vm.advance_mission_ms(1000);
    ok(&mut vm, "prop_instance_get_current_deform_frame", vec![global("fr"), i(h1)]);
    ok(&mut vm, "prop_instance_get_current_deform_progress", vec![global("pr"), i(h1)]);
    assert_eq!((g(&vm, "fr"), g(&vm, "pr")), (10, 100), "finished range holds end frame");
    ok(&mut vm, "prop_instance_deform_in_cycle_loop", vec![i(h2), i(0), i(4), i(1000)]);
    vm.advance_mission_ms(250);
    ok(&mut vm, "prop_instance_get_current_deform_frame", vec![global("fr"), i(h2)]);
    ok(&mut vm, "prop_instance_get_current_deform_progress", vec![global("pr"), i(h2)]);
    assert_eq!((g(&vm, "fr"), g(&vm, "pr")), (1, 25));
    vm.advance_mission_ms(750);
    ok(&mut vm, "prop_instance_get_current_deform_frame", vec![global("fr"), i(h2)]);
    ok(&mut vm, "prop_instance_get_current_deform_progress", vec![global("pr"), i(h2)]);
    assert_eq!((g(&vm, "fr"), g(&vm, "pr")), (0, 0), "cycle wraps to start");
    assert_eq!(adhoc(&mut vm, "prop_instance_intersects_with_prop_instance", vec![i(h1), i(h1)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "prop_instance_intersects_with_prop_instance", vec![i(h1), i(h2)]), Ok(false));
    assert_eq!(adhoc(&mut vm, "prop_instance_intersects_with_prop_instance", vec![i(h1), i(-1)]), Ok(true));
    vm.strings[7] = "iron".into();
    ok(&mut vm, "prop_instance_set_material", vec![i(h1), i(-1), sreg(7)]);
    ok(&mut vm, "prop_instance_set_material", vec![i(h1), i(2), sreg(7)]);
    assert_eq!(vm.prop_instances.get(&h1).unwrap().materials.get(&-1).map(String::as_str), Some("iron"));
    assert_eq!(
        adhoc(&mut vm, "prop_instance_deform_in_range", vec![i(h1), i(0), i(10), i(-1)]),
        Err(SimError::InvalidValue { op: "prop_instance_deform_in_range".into(), arg: "duration".into(), value: -1 })
    );
    assert_eq!(
        adhoc(&mut vm, "prop_instance_deform_to_time", vec![i(h1)]),
        Err(SimError::BadArity { op: "prop_instance_deform_to_time".into(), expected: "2", got: 1 })
    );
}

#[test]
fn spawn_battle_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    vm.positions[1] = Pos { x_um: 111, y_um: 222, z_um: 0, rot_z_deg: 0 };
    ok(&mut vm, "set_spawn_position", vec![pos_reg(1)]);
    assert_eq!(vm.v09.spawn_position, vm.positions[1]);
    ok(&mut vm, "spawn_agent", vec![i(5)]);
    let a1 = vm.regs[0];
    assert!(a1 > 0 && vm.agents.contains(&a1));
    assert_eq!(vm.agent_state(a1).troop, 5);
    assert_eq!(vm.agent_positions.get(&a1), Some(&vm.positions[1]));
    ok(&mut vm, "spawn_horse", vec![i(9), i(1)]);
    let horse = vm.regs[0];
    assert_ne!(horse, a1);
    assert!(vm.agent_state(horse).is_horse);
    assert_eq!(vm.agent_state(horse).horse_item, 9);
    ok(&mut vm, "spawn_item", vec![i(20), i(1), i(30)]);
    ok(&mut vm, "spawn_item", vec![i(20)]);
    ok(&mut vm, "spawn_item_without_refill", vec![i(21), i(0), i(0)]);
    assert_eq!(vm.v09.spawned_items.len(), 3);
    assert_eq!(vm.v09.spawned_items[0].seconds_before_pruning, 30);
    assert_eq!(vm.v09.spawned_items[1].modifier, 0);
    assert!(vm.v09.spawned_items[2].without_refill);
    assert!(vm.prop_instances.contains_key(&vm.v09.spawned_items[0].handle));

    ok(&mut vm, "spawn_scene_prop", vec![i(40)]);
    let p1 = vm.regs[0];
    ok(&mut vm, "spawn_scene_prop", vec![i(40), i(0)]);
    let p2 = vm.regs[0];
    assert_ne!(p1, p2, "extra Native operand ignored, fresh handle minted");
    assert_eq!(vm.prop_instances.len() >= 5, true);
    assert_eq!(vm.prop_instances.get(&p1).unwrap().position, vm.positions[1]);

    vm.parties.push(5);
    vm.party_positions.insert(5, Pos { x_um: 1000, y_um: 2000, z_um: 0, rot_z_deg: 0 });
    ok(&mut vm, "spawn_around_party", vec![i(5), i(9)]);
    let np = vm.regs[0];
    assert!(vm.parties.contains(&np));
    assert_eq!(vm.party_position(np).x_um, 1000);
    assert_eq!(vm.party_state(np).template_id, 9);
    assert_eq!(vm.v09.created_parties.get(&9), Some(&1));

    ok(&mut vm, "add_missile", vec![i(a1), pos_reg(1), i(1500), i(20), i(0), i(21), i(0)]);
    assert_eq!(vm.v09.missiles.len(), 1);
    assert_eq!((vm.v09.missiles[0].agent, vm.v09.missiles[0].speed_fp), (a1, 1500));
    ok(&mut vm, "add_reinforcements_to_entry", vec![i(2), i(10)]);
    ok(&mut vm, "add_reinforcements_to_entry", vec![i(2), i(5)]);
    assert_eq!(vm.v09.reinforcements.get(&2), Some(&15));
    ok(&mut vm, "add_troop_to_site", vec![i(7), i(3), i(1)]);
    assert_eq!(vm.v09.site_troops, vec![(7, 3, 1)]);
    ok(&mut vm, "remove_troop_from_site", vec![i(7), i(3)]);
    assert!(vm.v09.site_troops.is_empty());
    ok(&mut vm, "add_visitors_to_current_scene", vec![i(1), i(5), i(2), i(0), i(0)]);
    ok(&mut vm, "add_visitors_to_current_scene", vec![i(1), i(5), i(3), i(0), i(0)]);
    assert_eq!(vm.v09.visitor_placements.get(&1), Some(&(5, 5, 0, 0)));
    ok(&mut vm, "set_visitors", vec![i(2), i(6), i(4)]);
    assert_eq!(vm.v09.visitor_placements.get(&2), Some(&(6, 4, 0, 0)));
    vm.visitors.insert(1, (5, "d".into()));
    ok(&mut vm, "reset_visitors", vec![]);
    assert!(vm.v09.visitor_placements.is_empty() && vm.visitors.is_empty());

    // entries / mission result / camera / counters
    assert_eq!(adhoc(&mut vm, "entry_point_is_auto_generated", vec![i(9)]), Ok(true));
    ok(&mut vm, "entry_point_set_position", vec![i(9), pos_reg(1)]);
    assert_eq!(adhoc(&mut vm, "entry_point_is_auto_generated", vec![i(9)]), Ok(false));
    ok(&mut vm, "entry_point_get_position", vec![pos_reg(2), i(9)]);
    assert_eq!(vm.positions[2], vm.positions[1]);
    ok(&mut vm, "finish_mission", vec![i(2)]);
    assert!(vm.v09.mission_finished);
    assert_eq!(vm.v09.finish_mission_delay, Some(2));
    ok(&mut vm, "set_mission_result", vec![i(1)]);
    assert_eq!(vm.v09.mission_result, 1);
    ok(&mut vm, "set_jump_entry", vec![i(4)]);
    assert_eq!(vm.v09.jump_entry, 4);
    ok(&mut vm, "set_party_battle_mode", vec![]);
    assert!(vm.v09.party_battle_mode);
    ok(&mut vm, "finish_party_battle_mode", vec![]);
    assert!(!vm.v09.party_battle_mode);
    ok(&mut vm, "set_battle_advantage", vec![i(25)]);
    ok(&mut vm, "get_battle_advantage", vec![global("adv")]);
    assert_eq!(g(&vm, "adv"), 25);
    ok(&mut vm, "set_camera_in_first_person", vec![i(1)]);
    assert_eq!(adhoc(&mut vm, "is_camera_in_first_person", vec![]), Ok(true));
    ok(&mut vm, "set_camera_follow_party", vec![i(5)]);
    assert_eq!(vm.v09.camera_follow_party, 5);
    ok(&mut vm, "set_cheer_at_no_enemy", vec![i(1)]);
    assert_eq!(vm.v09.cheer_at_no_enemy, 1);
    ok(&mut vm, "set_spawn_radius", vec![i(30)]);
    assert_eq!(vm.v09.spawn_radius, 30);
    ok(&mut vm, "set_spawn_effector_scene_prop_id", vec![i(44)]);
    ok(&mut vm, "set_spawn_effector_scene_prop_kind", vec![i(2), i(45)]);
    assert_eq!(vm.v09.spawn_effector_scene_prop_id, 44);
    assert_eq!(vm.v09.spawn_effector_scene_prop_kind.get(&2), Some(&45));
    assert_eq!(vm.v09.site_troops.is_empty(), true);
    vm.v09.main_hero_fallen_flag = true;
    assert_eq!(adhoc(&mut vm, "main_hero_fallen", vec![]), Ok(true));
    vm.v09.own_troop_kill_count = 6;
    vm.v09.own_troop_wounded_count = 2;
    ok(&mut vm, "get_player_agent_own_troop_kill_count", vec![global("ok"), i(0)]);
    ok(&mut vm, "get_player_agent_own_troop_kill_count", vec![global("ow"), i(1)]);
    assert_eq!((g(&vm, "ok"), g(&vm, "ow")), (6, 2));
    vm.agent_states.entry(0).or_default().kill_count = 9;
    vm.agent_states.entry(0).or_default().wounded_count = 4;
    ok(&mut vm, "get_player_agent_kill_count", vec![global("pk"), i(0)]);
    ok(&mut vm, "get_player_agent_kill_count", vec![global("pw"), i(1)]);
    assert_eq!((g(&vm, "pk"), g(&vm, "pw")), (9, 4));
    ok(&mut vm, "get_player_agent_no", vec![global("pan")]);
    assert_eq!(g(&vm, "pan"), 0);
    ok(&mut vm, "inflict_casualties_to_party_group", vec![i(1), i(3), i(2)]);
    assert_eq!(vm.v09.casualty_inflicts, vec![(1, 3, 2)]);

    // agent counts / hit points / troop health / end_battle / remove_agent / replace
    let mut vm2 = Vm::new();
    vm2.agents = vec![1, 2, 3];
    vm2.agent_states.insert(1, AgentState { ally: true, hp: 50, max_hp: 200, ..Default::default() });
    vm2.agent_states.insert(2, AgentState { ally: false, ..Default::default() });
    vm2.agent_states.insert(3, AgentState { ally: false, defender: true, ..Default::default() });
    for (opn, field, want) in [
        ("store_ally_count", "al", 1),
        ("store_friend_count", "fr", 1),
        ("store_enemy_count", "en", 2),
        ("store_attacker_count", "att", 2),
        ("store_defender_count", "def", 1),
    ] {
        ok(&mut vm2, opn, vec![global(field)]);
        assert_eq!(g(&vm2, field), want, "{opn}");
    }
    assert_eq!(adhoc(&mut vm2, "all_enemies_defeated", vec![]), Ok(false));
    ok(&mut vm2, "store_agent_hit_points", vec![global("ahp"), i(1), i(1)]);
    ok(&mut vm2, "store_agent_hit_points", vec![global("ahr"), i(1), i(0)]);
    assert_eq!((g(&vm2, "ahp"), g(&vm2, "ahr")), (50, 25));
    vm2.troop_state_mut(2).health = 150;
    ok(&mut vm2, "store_troop_health", vec![global("tha"), i(2), i(1)]);
    ok(&mut vm2, "store_troop_health", vec![global("thr"), i(2), i(0)]);
    assert_eq!((g(&vm2, "tha"), g(&vm2, "thr")), (150, 100));
    vm2.party_state_mut(1).battle_opponent = 2;
    vm2.party_state_mut(2).battle_opponent = 1;
    ok(&mut vm2, "end_current_battle", vec![]);
    assert_eq!((vm2.party_state(1).battle_opponent, vm2.party_state(2).battle_opponent), (-1, -1));
    assert_eq!(vm2.v09.battle_end_calls, 1);
    ok(&mut vm2, "remove_agent", vec![i(3)]);
    assert!(!vm2.agents.contains(&3));
    assert!(!vm2.agent_state(3).active && !vm2.agent_state(3).alive);

    vm2.scene_item_positions.insert(2, vec![Pos { x_um: 1, y_um: 2, z_um: 3, rot_z_deg: 0 }; 2]);
    ok(&mut vm2, "replace_scene_items_with_scene_props", vec![i(2), i(30)]);
    assert!(vm2.scene_item_positions.get(&2).is_none());
    let replaced = vm2
        .prop_instances
        .values()
        .filter(|p| p.kind == 30 && p.origin == uw_sim::PropOrigin::SceneProp)
        .count();
    assert_eq!(replaced, 2);

    assert_eq!(
        adhoc(&mut vm2, "spawn_agent", vec![]),
        Err(SimError::BadArity { op: "spawn_agent".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        adhoc(&mut vm2, "add_missile", vec![i(0); 6]),
        Err(SimError::BadArity { op: "add_missile".into(), expected: "exact", got: 6 })
    );
    assert_eq!(
        adhoc(&mut vm2, "remove_agent", vec![]),
        Err(SimError::BadArity { op: "remove_agent".into(), expected: "1", got: 0 })
    );
}

#[test]
fn quest_encounter_notes_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    for (kind, dialog_op, sreg_op) in [
        ("faction", "add_faction_note_from_dialog", "add_faction_note_from_sreg"),
        ("info_page", "add_info_page_note_from_dialog", "add_info_page_note_from_sreg"),
        ("party", "add_party_note_from_dialog", "add_party_note_from_sreg"),
        ("quest", "add_quest_note_from_dialog", "add_quest_note_from_sreg"),
        ("troop", "add_troop_note_from_dialog", "add_troop_note_from_sreg"),
    ] {
        ok(&mut vm, dialog_op, vec![i(4), i(0), i(1)]);
        ok(&mut vm, sreg_op, vec![i(4), i(7), Arg::Text("@note_text".into()), i(0)]);
        let dialog = vm.v09.notes.get(&(kind.to_owned(), 4, 0)).cloned().unwrap();
        assert_eq!((dialog.text.as_deref(), dialog.value), (None, 1), "{dialog_op}");
        let sreg = vm.v09.notes.get(&(kind.to_owned(), 4, 7)).cloned().unwrap();
        assert_eq!((sreg.text.as_deref(), sreg.value), (Some("note_text"), 0), "{sreg_op}");
        assert_eq!(
            adhoc(&mut vm, dialog_op, vec![i(4), i(8), i(1)]),
            Err(SimError::InvalidValue { op: dialog_op.into(), arg: "note_slot_no".into(), value: 8 })
        );
        assert_eq!(
            adhoc(&mut vm, sreg_op, vec![i(4), i(-1), Arg::Text("@x".into()), i(1)]),
            Err(SimError::InvalidValue { op: sreg_op.into(), arg: "note_slot_no".into(), value: -1 })
        );
    }

    ok(&mut vm, "add_xp_as_reward", vec![i(50)]);
    assert_eq!(vm.v09.reward_xp, 50);
    ok(&mut vm, "add_xp_to_troop", vec![i(25)]);
    ok(&mut vm, "add_xp_to_troop", vec![i(30), i(2)]);
    ok(&mut vm, "add_gold_as_xp", vec![i(10), i(1)]);
    assert_eq!((vm.troop_state(0).xp, vm.troop_state(1).xp, vm.troop_state(2).xp), (25, 10, 30));

    assert_eq!(adhoc(&mut vm, "check_quest_finished", vec![i(11)]), Ok(false));
    vm.run_ops(&[op("succeed_quest", vec![i(11)]), op("fail_quest", vec![i(12)]), op("conclude_quest", vec![i(13)])]).unwrap();
    assert_eq!(adhoc(&mut vm, "check_quest_finished", vec![i(11)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "check_quest_finished", vec![i(12)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "check_quest_finished", vec![i(13)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "check_quest_finished", vec![i(14)]), Ok(false));

    ok(&mut vm, "store_encountered_party", vec![global("ep")]);
    assert_eq!(g(&vm, "ep"), -1);
    ok(&mut vm, "store_encountered_party2", vec![global("ep2")]);
    assert_eq!(g(&vm, "ep2"), -1);
    ok(&mut vm, "set_encountered_party", vec![i(5)]);
    ok(&mut vm, "store_encountered_party", vec![global("ep")]);
    assert_eq!(g(&vm, "ep"), 5);
    assert_eq!(adhoc(&mut vm, "encountered_party_is_attacker", vec![]), Ok(false));
    vm.v09.encountered_party_attacker = true;
    assert_eq!(adhoc(&mut vm, "encountered_party_is_attacker", vec![]), Ok(true));
    ok(&mut vm, "start_encounter", vec![i(9)]);
    assert_eq!(vm.v09.encountered_party, 9);
    assert!(vm.v09.encounter_active);
    assert_eq!(adhoc(&mut vm, "map_free", vec![]), Ok(false));
    ok(&mut vm, "encounter_attack", vec![]);
    assert_eq!(vm.v09.encounter_attack_calls, 1);
    ok(&mut vm, "leave_encounter", vec![]);
    assert!(!vm.v09.encounter_active);
    assert_eq!(vm.v09.leave_encounter_calls, 1);
    assert_eq!(adhoc(&mut vm, "map_free", vec![]), Ok(true));

    assert_eq!(adhoc(&mut vm, "entering_town", vec![i(3)]), Ok(false));
    vm.v09.entering_town_id = 3;
    assert_eq!(adhoc(&mut vm, "entering_town", vec![i(3)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "entering_town", vec![i(4)]), Ok(false));
    assert_eq!(adhoc(&mut vm, "race_completed_by_player", vec![]), Ok(false));
    vm.v09.race_completed = true;
    assert_eq!(adhoc(&mut vm, "race_completed_by_player", vec![]), Ok(true));

    ok(&mut vm, "set_achievement_stat", vec![i(2), i(1), i(40)]);
    ok(&mut vm, "get_achievement_stat", vec![global("ast"), i(2), i(1)]);
    assert_eq!(g(&vm, "ast"), 40);
    ok(&mut vm, "unlock_achievement", vec![i(2)]);
    assert!(vm.v09.unlocked_achievements.contains(&2));

    ok(&mut vm, "setup_quest_giver", vec![i(6), Arg::Text("@giver".into())]);
    ok(&mut vm, "setup_quest_text", vec![i(6)]);
    assert_eq!(vm.v09.quest_givers.get(&6).map(String::as_str), Some("giver"));
    assert!(vm.v09.quest_text_setups.contains(&6));
    vm.v09.partner_quest = 21;
    vm.v09.partner_faction = 22;
    ok(&mut vm, "store_partner_quest", vec![global("pq")]);
    ok(&mut vm, "store_partner_faction", vec![global("pf")]);
    assert_eq!((g(&vm, "pq"), g(&vm, "pf")), (21, 22));
    for opn in ["store_quest_item", "store_quest_number", "store_quest_troop"] {
        ok(&mut vm, opn, vec![global("qi"), i(37)]);
        assert_eq!(g(&vm, "qi"), 37, "{opn}");
    }
    ok(&mut vm, "start_map_conversation", vec![i(8)]);
    assert!(vm.v09.conversation_active);
    ok(&mut vm, "store_conversation_troop", vec![global("ct")]);
    assert_eq!(g(&vm, "ct"), 8);
    ok(&mut vm, "start_mission_conversation", vec![i(9)]);
    ok(&mut vm, "set_conversation_speaker_agent", vec![i(1)]);
    ok(&mut vm, "set_conversation_speaker_troop", vec![i(2)]);
    ok(&mut vm, "store_conversation_agent", vec![global("ca")]);
    ok(&mut vm, "store_conversation_troop", vec![global("ct")]);
    assert_eq!((g(&vm, "ca"), g(&vm, "ct")), (1, 2));
    assert_eq!(
        adhoc(&mut vm, "add_faction_note_from_dialog", vec![i(1), i(0)]),
        Err(SimError::BadArity { op: "add_faction_note_from_dialog".into(), expected: "3", got: 2 })
    );
    assert_eq!(
        adhoc(&mut vm, "check_quest_finished", vec![]),
        Err(SimError::BadArity { op: "check_quest_finished".into(), expected: "1", got: 0 })
    );
}

#[test]
fn economy_helpers_normal_boundary_and_errors() {
    let mut vm = Vm::new();
    ok(&mut vm, "add_companion_party", vec![i(7)]);
    let cp = *vm.parties.last().unwrap();
    assert_eq!(vm.party_leaders.get(&cp), Some(&7));
    assert_eq!(vm.party_member_stacks.get(&cp).map(|l| l[0].count), Some(1));
    ok(&mut vm, "add_gold_to_party", vec![i(50), i(2)]);
    ok(&mut vm, "add_gold_to_party", vec![i(-20), i(2)]);
    assert_eq!(vm.v09.party_gold.get(&2), Some(&30));
    ok(&mut vm, "class_set_name", vec![i(3), Arg::Text("@Infantry".into())]);
    assert_eq!(vm.class_names.get(&3).map(String::as_str), Some("Infantry"));
    vm.parties = vec![4];
    assert_eq!(adhoc(&mut vm, "party_is_active", vec![i(4)]), Ok(true));
    ok(&mut vm, "disable_party", vec![i(4)]);
    assert_eq!(adhoc(&mut vm, "party_is_active", vec![i(4)]), Ok(false));
    ok(&mut vm, "enable_party", vec![i(4)]);
    assert_eq!(adhoc(&mut vm, "party_is_active", vec![i(4)]), Ok(true));
    vm.party_member_stacks.insert(1, vec![uw_sim::PartyStack { troop: 2, count: 5, wounded: 3 }]);
    ok(&mut vm, "heal_party", vec![i(1)]);
    assert_eq!(vm.party_member_stacks.get(&1).unwrap()[0].wounded, 0);
    vm.party_member_stacks.insert(1, vec![uw_sim::PartyStack { troop: 2, count: 3, wounded: 0 }]);
    ok(&mut vm, "distribute_party_among_party_group", vec![i(1), i(2)]);
    assert!(vm.party_member_stacks.get(&1).is_none());
    assert_eq!(vm.party_member_stacks.get(&2).unwrap()[0].count, 3);
    assert_eq!(vm.v09.distributed_parties, vec![(1, 2)]);

    vm.party_state_mut(0).companion_capacity = 1;
    vm.party_state_mut(0).prisoner_capacity = 0;
    vm.party_member_stacks.remove(&0);
    vm.party_prisoner_stacks.remove(&0);
    assert_eq!(adhoc(&mut vm, "hero_can_join", vec![]), Ok(true));
    assert_eq!(adhoc(&mut vm, "hero_can_join", vec![i(0)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "hero_can_join_as_prisoner", vec![]), Ok(false));
    vm.party_state_mut(0).prisoner_capacity = 1;
    assert_eq!(adhoc(&mut vm, "hero_can_join_as_prisoner", vec![i(0)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "troops_can_join", vec![i(1)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "troops_can_join", vec![i(2)]), Ok(false));
    assert_eq!(adhoc(&mut vm, "troops_can_join_as_prisoner", vec![i(1)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "troops_can_join_as_prisoner", vec![i(2)]), Ok(false));

    ok(&mut vm, "party_add_members", vec![i(0), i(5), i(2)]);
    assert_eq!(adhoc(&mut vm, "main_party_has_troop", vec![i(5)]), Ok(true));
    assert_eq!(adhoc(&mut vm, "main_party_has_troop", vec![i(6)]), Ok(false));
    ok(&mut vm, "remove_member_from_party", vec![i(5), i(0)]);
    assert_eq!(vm.party_member_stacks.get(&0).unwrap()[0].count, 1);

    vm.parties.push(8);
    vm.party_state_mut(8).template_id = 4;
    ok(&mut vm, "remove_party", vec![i(8)]);
    assert!(!vm.parties.contains(&8));
    assert_eq!(vm.v09.destroyed_parties.get(&4), Some(&1));

    vm.hero_troops.insert(7);
    vm.party_prisoner_stacks.insert(3, vec![
        uw_sim::PartyStack { troop: 7, count: 1, wounded: 0 },
        uw_sim::PartyStack { troop: 8, count: 2, wounded: 0 },
    ]);
    ok(&mut vm, "store_num_regular_prisoners", vec![global("regp"), i(3)]);
    assert_eq!(g(&vm, "regp"), 2);
    ok(&mut vm, "remove_regular_prisoners", vec![i(3)]);
    assert_eq!(vm.party_prisoner_stacks.get(&3).unwrap().len(), 1);
    assert_eq!(vm.party_prisoner_stacks.get(&3).unwrap()[0].troop, 7);
    ok(&mut vm, "store_troop_count_prisoners", vec![global("pc"), i(7), i(3)]);
    assert_eq!(g(&vm, "pc"), 1);
    vm.party_member_stacks.insert(0, vec![uw_sim::PartyStack { troop: 5, count: 3, wounded: 0 }]);
    ok(&mut vm, "store_troop_count_companions", vec![global("cc"), i(5)]);
    assert_eq!(g(&vm, "cc"), 3);
    ok(&mut vm, "remove_troops_from_companions", vec![i(5), i(2)]);
    assert_eq!(vm.party_member_stacks.get(&0).unwrap()[0].count, 1);
    vm.party_prisoner_stacks.insert(0, vec![uw_sim::PartyStack { troop: 6, count: 4, wounded: 0 }]);
    ok(&mut vm, "remove_troops_from_prisoners", vec![i(6), i(3)]);
    assert_eq!(vm.party_prisoner_stacks.get(&0).unwrap()[0].count, 1);
    ok(&mut vm, "store_party_size", vec![global("psz"), i(0)]);
    ok(&mut vm, "store_party_size_wo_prisoners", vec![global("psz2"), i(0)]);
    assert_eq!((g(&vm, "psz"), g(&vm, "psz2")), (2, 1));
    ok(&mut vm, "store_party_size", vec![global("psz3")]);

    ok(&mut vm, "store_troop_kind_count", vec![global("tkc"), i(5)]);
    assert_eq!(g(&vm, "tkc"), 1);
    ok(&mut vm, "set_price_rate_for_item", vec![i(5), i(120)]);
    ok(&mut vm, "set_price_rate_for_item_type", vec![i(2), i(80)]);
    ok(&mut vm, "set_item_probability_in_merchandise", vec![i(9), i(50)]);
    ok(&mut vm, "set_merchandise_max_value", vec![i(900)]);
    ok(&mut vm, "set_merchandise_modifier_quality", vec![i(110)]);
    ok(&mut vm, "set_mercenary_source_party", vec![i(3)]);
    assert_eq!(vm.v09.price_rate_items.get(&5), Some(&120));
    assert_eq!(vm.v09.price_rate_types.get(&2), Some(&80));
    assert_eq!(vm.v09.item_probabilities.get(&9), Some(&50));
    assert_eq!((vm.v09.merchandise_max_value, vm.v09.merchandise_modifier_quality), (900, 110));
    assert_eq!(vm.v09.mercenary_source_party, 3);
    ok(&mut vm, "reset_item_probabilities", vec![]);
    ok(&mut vm, "reset_price_rates", vec![]);
    assert!(vm.v09.item_probabilities.is_empty());
    assert!(vm.v09.price_rate_items.is_empty() && vm.v09.price_rate_types.is_empty());

    ok(&mut vm, "set_party_creation_random_limits", vec![i(10), i(90)]);
    assert_eq!((vm.v09.party_creation_min, vm.v09.party_creation_max), (10, 90));
    for (args, want) in [
        (vec![i(-1), i(50)], SimError::InvalidValue { op: "set_party_creation_random_limits".into(), arg: "min_value".into(), value: -1 }),
        (vec![i(10), i(101)], SimError::InvalidValue { op: "set_party_creation_random_limits".into(), arg: "max_value".into(), value: 101 }),
        (vec![i(80), i(20)], SimError::InvalidRange { op: "set_party_creation_random_limits".into(), low: 80, high: 20 }),
    ] {
        assert_eq!(adhoc(&mut vm, "set_party_creation_random_limits", args), Err(want));
    }
    let mut ra = Vm::with_seed(Seed::new());
    let mut rb = Vm::with_seed(Seed::new());
    for v in [&mut ra, &mut rb] {
        ok(v, "store01_random_parties_in_range", vec![i(10), i(20)]);
    }
    assert_eq!((ra.regs[0], ra.regs[1]), (rb.regs[0], rb.regs[1]));
    assert!(ra.regs[0] != ra.regs[1] && (10..20).contains(&ra.regs[0]) && (10..20).contains(&ra.regs[1]));
    assert_eq!(
        adhoc(&mut ra, "store01_random_parties_in_range", vec![i(5), i(6)]),
        Err(SimError::InvalidRange { op: "store01_random_parties_in_range".into(), low: 5, high: 6 })
    );

    let st = vm.troop_state_mut(2);
    st.attributes.insert(1, 5);
    st.skills.insert(3, 4);
    st.proficiencies.insert(4, 6);
    ok(&mut vm, "store_attribute_level", vec![global("attr"), i(2), i(1)]);
    ok(&mut vm, "store_skill_level", vec![global("skl"), i(3), i(2)]);
    ok(&mut vm, "store_proficiency_level", vec![global("prof"), i(2), i(4)]);
    assert_eq!((g(&vm, "attr"), g(&vm, "skl"), g(&vm, "prof")), (5, 4, 6));
    ok(&mut vm, "store_skill_level", vec![global("skl0"), i(3)]);
    assert_eq!(g(&vm, "skl0"), 0);

    vm.party_positions.insert(1, Pos { x_um: 0, y_um: 0, z_um: 0, rot_z_deg: 0 });
    vm.party_positions.insert(2, Pos { x_um: 3_000_000, y_um: 4_000_000, z_um: 0, rot_z_deg: 0 });
    ok(&mut vm, "store_distance_to_party_from_party", vec![global("dist"), i(1), i(2)]);
    assert_eq!(g(&vm, "dist"), 500);
    vm.party_state_mut(3).faction = 7;
    ok(&mut vm, "store_faction_of_party", vec![global("fop"), i(3)]);
    assert_eq!(g(&vm, "fop"), 7);

    vm.troop_state_mut(1).inventory.insert(0, TroopInventorySlot { item: 5, modifier: 0, amount: 3, max_amount: 3 });
    ok(&mut vm, "store_free_inventory_capacity", vec![global("cap"), i(1)]);
    ok(&mut vm, "store_free_inventory_capacity", vec![global("cap0")]);
    assert_eq!((g(&vm, "cap"), g(&vm, "cap0")), (105, 106));
    ok(&mut vm, "store_item_kind_count", vec![global("cnt"), i(5), i(1)]);
    ok(&mut vm, "store_item_kind_count", vec![global("cnt0"), i(5), i(0)]);
    assert_eq!((g(&vm, "cnt"), g(&vm, "cnt0")), (3, 0));
    // Too few arguments is covered by the driver probe; keep a bad-target check here.
    vm.regs[0] = 1;
    vm.item_values.insert(5, 77);
    ok(&mut vm, "store_item_value", vec![global("iv"), i(5)]);
    assert_eq!(g(&vm, "iv"), 77);

    ok(&mut vm, "store_num_free_stacks", vec![global("fs"), i(2)]);
    ok(&mut vm, "store_num_free_prisoner_stacks", vec![global("fps"), i(2)]);
    assert_eq!(g(&vm, "fs"), 63);
    assert_eq!(g(&vm, "fps"), 64);
    vm.v09.troop_values.insert(4, 55);
    ok(&mut vm, "store_troop_value", vec![global("tv"), i(4)]);
    assert_eq!(g(&vm, "tv"), 55);

    let mut rm = Vm::with_seed(Seed::new());
    rm.item_types.insert(10, 1);
    rm.item_types.insert(11, 12);
    rm.item_types.insert(12, 5);
    ok(&mut rm, "store_random_horse", vec![global("rh")]);
    ok(&mut rm, "store_random_armor", vec![global("ra")]);
    ok(&mut rm, "store_random_equipment", vec![global("re")]);
    assert_eq!((g(&rm, "rh"), g(&rm, "ra"), g(&rm, "re")), (10, 11, 12));
    assert_eq!(adhoc(&mut Vm::new(), "store_random_horse", vec![global("rh0")]), Ok(true));
    for opn in ["store_random_party_in_range", "store_random_quest_in_range", "store_random_troop_to_capture", "store_random_troop_to_raise"] {
        let mut a = Vm::with_seed(Seed::new());
        let mut b = Vm::with_seed(Seed::new());
        ok(&mut a, opn, vec![global("rr"), i(4), i(8)]);
        ok(&mut b, opn, vec![global("rr"), i(4), i(8)]);
        assert_eq!(g(&a, "rr"), g(&b, "rr"), "{opn}");
        assert!((4..8).contains(&g(&a, "rr")), "{opn}");
        assert_eq!(
            adhoc(&mut a, opn, vec![global("rr"), i(8), i(8)]),
            Err(SimError::InvalidRange { op: opn.into(), low: 8, high: 8 })
        );
    }
    let mut rp = Vm::with_seed(Seed::new());
    rp.parties = vec![1, 2];
    rp.party_state_mut(2).template_id = 3;
    assert_eq!(adhoc(&mut rp, "store_random_party_of_template", vec![global("pt"), i(3)]), Ok(true));
    assert_eq!(g(&rp, "pt"), 2);
    assert_eq!(adhoc(&mut rp, "store_random_party_of_template", vec![global("pt"), i(4)]), Ok(false));
    ok(&mut rp, "spawn_around_party", vec![i(5), i(9)]);
    ok(&mut rp, "store_num_parties_created", vec![global("npc"), i(9)]);
    assert_eq!(g(&rp, "npc"), 1);
    ok(&mut rp, "store_num_parties_of_template", vec![global("npot"), i(9)]);
    assert_eq!(g(&rp, "npot"), 1);
    ok(&mut rp, "store_num_parties_destroyed", vec![global("npd"), i(9)]);
    ok(&mut rp, "store_num_parties_destroyed_by_player", vec![global("npdp"), i(9)]);
    assert_eq!((g(&rp, "npd"), g(&rp, "npdp")), (0, 0));

    assert_eq!(
        adhoc(&mut vm, "store_item_kind_count", vec![global("cnt")]),
        Err(SimError::BadArity { op: "store_item_kind_count".into(), expected: ">=2", got: 1 })
    );
    assert_eq!(
        adhoc(&mut vm, "store_num_free_stacks", vec![global("fs")]),
        Err(SimError::BadArity { op: "store_num_free_stacks".into(), expected: "2", got: 1 })
    );
    assert_eq!(
        adhoc(&mut vm, "hero_can_join", vec![i(0), i(0)]),
        Err(SimError::BadArity { op: "hero_can_join".into(), expected: "range", got: 2 })
    );
    assert_eq!(
        adhoc(&mut rp, "spawn_around_party", vec![i(1)]),
        Err(SimError::BadArity { op: "spawn_around_party".into(), expected: "2", got: 1 })
    );
}

#[test]
fn condition_flags_statement_refusals_and_prefix_flags() {
    let mut vm = Vm::new();
    vm.v09.encounter_active = true;
    // map_free is false -> neg succeeds; this_or_next OR-chain short-circuits.
    assert_eq!(vm.run_ops(&[Op::neg("map_free", vec![])]), Ok(true));
    vm.v09.keys_down.insert(10);
    let ops = vec![
        Op::or("key_is_down", vec![i(10)]),
        Op::new("key_is_down", vec![i(11)]),
    ];
    assert_eq!(vm.run_ops(&ops), Ok(true), "short-circuit OR-chain");
    // Statement with a condition flag is refused, like all other families.
    assert_eq!(
        vm.run_ops(&[Op::neg("change_screen_map", vec![])]),
        Err(SimError::BadTarget { op: "change_screen_map".into(), arg: "neg".into() })
    );
    assert_eq!(
        vm.run_ops(&[Op::or("set_cheer_at_no_enemy", vec![i(1)])]),
        Err(SimError::BadTarget { op: "set_cheer_at_no_enemy".into(), arg: "this_or_next".into() })
    );
    // Prefix flag names are never callable ops.
    for flag in ["neg", "this_or_next"] {
        assert!(!supported_ops().contains(&flag));
        assert_eq!(
            vm.run_ops(&[Op::new(flag, vec![])]),
            Err(SimError::UnsupportedOp(flag.to_owned()))
        );
    }
    // Unknown op still refuses loudly.
    assert_eq!(
        vm.run_ops(&[Op::new("unknown_v09_op", vec![])]),
        Err(SimError::UnsupportedOp("unknown_v09_op".into()))
    );
    // SlotSpace::Player and SlotSpace::Team are exposed through public slot API.
    vm.set_slot(SlotSpace::Player, 1, 2, 33);
    vm.set_slot(SlotSpace::Team, 1, 2, 44);
    assert_eq!((vm.slot(SlotSpace::Player, 1, 2), vm.slot(SlotSpace::Team, 1, 2)), (33, 44));
}

