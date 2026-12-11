//! G2.2: Every kit reader operation in `kit-meta/easy/ops.json` (fixed-point getters like `item.weight`,
//! stale-alias header comments, non-`destination` output params, and position getters of every arity) is
//! closed by general rules in `uw_easy::ops` and `uw_core::lower::kit` — never by hand-listing ops.

mod common;

use std::collections::BTreeSet;
use uw_atlas::Atlas;
use uw_core::lower::kit::{kit_ops, kit_properties, multi_output_ops};
use uw_core::lower::{lower, CoreData};
use uw_core::{Arg, Lowered, Op};

fn kit_atlas() -> Atlas {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json");
    Atlas::from_path(path).expect("atlas_kit fixture")
}

fn compile_kit(source: &str) -> Lowered {
    let atlas = kit_atlas();
    let data = CoreData::builtin().expect("builtin CoreData");
    let file = uw_core::parse("r", "features/r.uw", source).unwrap_or_else(|e| panic!("parse failed: {e:?}"));
    lower(&[file], &atlas, &data).unwrap_or_else(|e| panic!("lower failed:\n{e:?}\nsource:\n{source}"))
}

fn compile_kit_err(source: &str) -> String {
    let atlas = kit_atlas();
    let data = CoreData::builtin().expect("builtin CoreData");
    let file = uw_core::parse("r", "features/r.uw", source).expect("parses");
    let errs = lower(&[file], &atlas, &data).expect_err("expected error");
    errs.into_iter().map(|e| e.message).collect::<Vec<_>>().join("\n")
}

fn body(lowered: &Lowered) -> Vec<Op> {
    lowered.scripts.iter().flat_map(|(_, ops)| ops.clone()).collect()
}

#[test]
fn fixed_point_zero_extra_arg_getters_are_properties() {
    let ops = body(&compile_kit(
        "fn f() {\n\
           let w = item.practice_sword.weight\n\
           let sh = item.practice_sword.shield_height\n\
           let hs = item.practice_sword.horse_scale\n\
           let ts = mission.time_speed\n\
           let z = game.zoom_amount\n\
           return w + sh + hs + ts + z\n\
         }\n",
    ));
    let names: Vec<&str> = ops.iter().map(|o| o.name.as_str()).collect();
    for expected in [
        "item_get_weight",
        "item_get_shield_height",
        "item_get_horse_scale",
        "mission_get_time_speed",
        "store_zoom_amount",
    ] {
        let pos = names.iter().position(|n| *n == expected).unwrap_or_else(|| panic!("missing {expected} in {names:?}"));
        assert_eq!(names[pos - 1], "set_fixed_point_multiplier", "{expected} needs fixed point 1000");
        assert_eq!(ops[pos - 1].args, vec![Arg::Int(1000)]);
        // Fixed-point value is already in thousandths: never multiplied again by 1000.
        assert!(ops.get(pos + 1).is_none_or(|next| next.name != "val_mul"), "must not double-scale {expected}: {ops:?}");
    }
    let w = ops.iter().find(|o| o.name == "item_get_weight").unwrap();
    assert_eq!(w.args[1], Arg::Name("itm_practice_sword".into()));
}

#[test]
fn stale_op_alias_readers_are_reachable() {
    let ops = body(&compile_kit(
        "fn f(a: agent, p: prop) {\n\
           let r1 = a.time_elapsed_since_removed\n\
           let r2 = p.scene_prop_kind\n\
           let r3 = party.main_party.num_regular_prisoners\n\
           let r4 = game.num_regular_prisoners(party.main_party)\n\
           let r5 = faction.of_troop(troop.player)\n\
           let r6 = party.main_party.prisoner_stack_get_troop_id(0)\n\
           let r7 = party.main_party.prisoner_stack_get_size(0)\n\
           return r1 + r2 + r3 + r4 + r5 + r6 + r7\n\
         }\n",
    ));
    let names: Vec<&str> = ops.iter().map(|o| o.name.as_str()).collect();
    for expected in [
        "agent_get_time_elapsed_since_removed",
        "prop_instance_get_scene_prop_kind",
        "store_num_regular_prisoners",
        "store_faction_of_troop",
        "party_prisoner_stack_get_troop_id",
        "party_prisoner_stack_get_size",
    ] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
}

#[test]
fn meaning_recovered_and_non_destination_readers_are_reachable() {
    let ops = body(&compile_kit(
        "fn f(p: prop, pl: player, o: ui) {\n\
           let c = faction.kingdom_1.color\n\
           o.color = c\n\
           let tm = p.team\n\
           let anim = p.is_animating\n\
           let rep = game.repeat_object\n\
           let val = pl.value_of_original_items\n\
           let key_name = game.key_get_mapped_key_name(game_key.attack)\n\
           display.message(\"{key_name}\")\n\
           return tm + anim + rep + val\n\
         }\n",
    ));
    let names: Vec<&str> = ops.iter().map(|o| o.name.as_str()).collect();
    for expected in [
        "faction_get_color",
        "overlay_set_color",
        "scene_prop_get_team",
        "prop_instance_is_animating",
        "store_repeat_object",
        "player_get_value_of_original_items",
        "game_key_get_mapped_key_name",
    ] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
    // `faction.color` is a raw RGB color: never multiplied by 1000 on read and never divided on `o.color = c`.
    let color_at = names.iter().position(|n| *n == "faction_get_color").unwrap();
    assert!(ops.get(color_at + 1).is_none_or(|n| n.name != "val_mul"), "faction.color must not ×1000: {ops:?}");
    assert!(!names.contains(&"store_div"), "o.color = c must not divide raw color: {ops:?}");
}

#[test]
fn position_getters_of_every_shape_are_reachable() {
    let ops = body(&compile_kit(
        "fn bare_pos() {\n\
           let p0 = pos.trigger_object\n\
           let p1 = game.startup_sun_light\n\
           let p2 = game.startup_ambient_light\n\
           let p3 = game.startup_ground_ambient_light\n\
           let p4 = mission.cam_get_position\n\
           let p5 = pos.mouse_get\n\
           return p0.x + p1.x + p2.x + p3.x + p4.x + p5.x\n\
         }\n\
         fn obj_pos(a: agent, p: prop, t: team, o: ui) {\n\
           let q0 = p.animation_target_position\n\
           let q1 = o.position\n\
           let q2 = entry_point.position(0)\n\
           let q3 = a.bone_position(0, 1)\n\
           let q4 = t.order_position(0)\n\
           return q0.x + q1.x + q2.x + q3.x + q4.x\n\
         }\n\
         fn map_pos(p: prop) {\n\
           let q0 = p.position\n\
           let q5 = pos.screen_projection(q0)\n\
           let q6 = map.random_position_around_position(q0, 5)\n\
           let q7 = map.land_position_around_position(q0, 5)\n\
           let q8 = map.water_position_around_position(q0, 5)\n\
           return q5.x + q6.x + q7.x + q8.x\n\
         }\n",
    ));
    let names: Vec<&str> = ops.iter().map(|o| o.name.as_str()).collect();
    for expected in [
        "get_trigger_object_position",
        "get_startup_sun_light",
        "get_startup_ambient_light",
        "get_startup_ground_ambient_light",
        "mission_cam_get_position",
        "mouse_get_position",
        "prop_instance_get_animation_target_position",
        "overlay_get_position",
        "entry_point_get_position",
        "agent_get_bone_position",
        "team_get_order_position",
        "position_get_screen_projection",
        "map_get_random_position_around_position",
        "map_get_land_position_around_position",
        "map_get_water_position_around_position",
    ] {
        let op = ops.iter().find(|o| o.name == expected).unwrap_or_else(|| panic!("missing {expected} in {names:?}"));
        assert!(
            matches!(op.args.first(), Some(Arg::Name(reg)) if reg.starts_with("pos")),
            "{expected} must write into a position register: {op:?}"
        );
    }

    // Assigning a callable position getter to a number variable must report the pos-as-number error.
    let err = compile_kit_err("var n = 0\nfn f() {\n  n = entry_point.position(0)\n}\n");
    assert!(err.contains("pos") && err.contains(".x"), "{err}");
}

#[test]
fn repaired_param_ops_are_lowerable() {
    // F9: the operations whose committed `ops.json` parameter names were prose fragments
    // (`party_id to attach to`, `side (0:players side`, `1 = exchange_leader`, …) read their
    // names from their own kit comment in `kit_ops()`; each now lowers under its easy name.
    let ops = body(&compile_kit(
        "fn f(a: agent) {\n\
           party.main_party.attach_to_party(party.main_party)\n\
           party.main_party.collect_attachments_to_party(party.main_party)\n\
           party.main_party.quick_attach_to_current_battle(1)\n\
           screen.exchange_members(1, party.main_party)\n\
           troop.player.health = 50\n\
           a.speed_limit = 5\n\
         }\n",
    ));
    let names: Vec<&str> = ops.iter().map(|o| o.name.as_str()).collect();
    for expected in [
        "party_attach_to_party",
        "party_collect_attachments_to_party",
        "party_quick_attach_to_current_battle",
        "change_screen_exchange_members",
        "troop_set_health",
        "agent_set_speed_limit",
    ] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
    // The repaired second parameter goes in as the party value it names, not a fragment.
    let attach = ops.iter().find(|o| o.name == "party_attach_to_party").unwrap();
    assert_eq!(attach.args.len(), 2, "attach takes (party, party to attach to): {attach:?}");
}

#[test]
fn every_documented_property_get_in_ops_json_is_lowerable() {
    let props = kit_properties(&kit_ops());
    let multi: BTreeSet<&str> = multi_output_ops().iter().map(|m| m.native.as_str()).collect();
    let get_ops: BTreeSet<&str> = props
        .iter()
        .filter(|p| !p.get.is_empty())
        .flat_map(|p| p.get.iter().map(|s| s.op.as_str()))
        .collect();

    // Known kit-header gaps with no destination in header_operations.py and no written param in anlam:
    // - `store_troop_kind_count`: marked deprecated in header_operations.py with no parameter signature.
    // - `party_get_ignore_with_player_party`: header comment lists only `<party_id>` (no destination).
    let kit_header_gaps: BTreeSet<&str> =
        ["store_troop_kind_count", "party_get_ignore_with_player_party"].into_iter().collect();

    let mut total = 0usize;
    let mut covered = 0usize;
    let mut missing = Vec::new();
    for op in kit_ops() {
        if op.kind != "property_get" {
            continue;
        }
        total += 1;
        if get_ops.contains(op.native.as_str()) || multi.contains(op.native.as_str()) {
            covered += 1;
        } else if !kit_header_gaps.contains(op.native.as_str()) {
            missing.push(format!("{} ({}, params={:?})", op.native, op.easy, op.params));
        }
    }
    eprintln!("property_get coverage: {covered}/{total} (kit header gaps: {})", kit_header_gaps.len());
    assert!(missing.is_empty(), "unreachable property_get operations ({}): {missing:#?}", missing.len());
}
