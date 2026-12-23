//! `uw_core::native::traps`: each trap goes off where it should, and stays quiet beside it.

use std::collections::BTreeSet;

use uw_atlas::Atlas;
use uw_core::native::traps::{self, Level, Stands};
use uw_core::native::{Arg, Native, Op};

/// `["remove_party :band", "try_begin"]` as operations.
fn ops(atlas: &Atlas, lines: &[&str]) -> Vec<Op> {
    let read = |line: &&str| {
        let mut words = line.split(' ');
        let name = words.next().unwrap_or("");
        // the fixture knows these two by the kit's other name for them
        let code = atlas.op(name).or_else(|| atlas.op(if name == "try_end" { "end_try" } else { "else_try_begin" })).unwrap_or_else(|| panic!("operation {name}")).code;
        Op { code, args: words.map(|word| word.parse().map_or_else(|_| Arg::Str(word.to_owned()), Arg::Int)).collect() }
    };
    lines.iter().map(read).collect()
}

#[test]
fn every_trap_goes_off_and_its_neighbour_does_not() {
    let atlas = Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json")).expect("the kit fixture loads");
    let mut atlas = atlas;
    // the fixture says nothing of what an operation takes
    for (name, takes) in [("troop_add_gold", "(troop_add_gold,<troop_id>,<value>),"), ("agent_set_scripted_destination", "(agent_set_scripted_destination,<agent_id>,<position_no>,<auto>,<no_rethink>),")] {
        atlas.ops.iter_mut().find(|op| op.name == name).expect(name).signature = takes.to_owned();
    }
    let native = Native::new(&atlas).expect("the fixture has operations");
    let map = Stands { table: "simple_triggers", ..Default::default() };
    let mission = |on| Stands { table: "mission_templates", on: Some(on), ..Default::default() };
    let (spawn, before) = (mission(-25.0), mission(-19.0));
    let menu = Stands { table: "menus", opens: Some("mnu_pit"), ..Default::default() };
    let script = Stands { table: "scripts", script: Some("script_again"), ..Default::default() };
    // the trap, where, what sets it off, on which operation, and what does not
    let cases: Vec<(&str, &Stands, &[&str], usize, &[&str])> = vec![
        ("divide-by-zero", &map, &["assign :x 4", "val_div :x 0"], 1, &["assign :x 4", "val_div :x 2"]),
        ("remove-fixed-party", &map, &["remove_party p_town_6"], 0, &["remove_party :band"]),
        ("calls-itself", &script, &["call_script script_again"], 0, &["gt $x 5", "call_script script_again"]),
        ("gold-to-player-party", &map, &["add_gold_to_party 10 p_main_party"], 0, &["add_gold_to_party 10 :band"]),
        ("used-after-removal", &map, &["remove_party :band", "party_set_flags :band 1 1"], 1, &["try_begin", "remove_party :band", "else_try", "party_set_flags :band 1 1", "try_end"]),
        ("used-after-removal", &map, &["remove_party :band", "party_set_flags :band 1 1"], 1, &["remove_party :band", "assign :band 5", "party_set_flags :band 1 1"]),
        ("trigger-has-no-such-value", &spawn, &["store_trigger_param_2 :x"], 0, &["store_trigger_param_1 :x"]),
        ("fraction-size-not-set", &script, &["store_sqrt :x 100"], 0, &["set_fixed_point_multiplier 100", "store_sqrt :x 100"]),
        ("messages-stay-off", &map, &["set_show_messages 0"], 0, &["set_show_messages 0", "set_show_messages 1"]),
        ("note-line", &map, &["add_troop_note_from_sreg trp_player 8 0 0"], 0, &["add_troop_note_from_sreg trp_player 7 0 0"]),
        ("empty-range", &map, &["store_random_in_range :x 5 5"], 0, &["store_random_in_range :x 5 6"]),
        ("value-missing", &map, &["troop_add_gold trp_player"], 0, &["troop_add_gold trp_player 5"]),
        ("value-missing", &spawn, &["agent_set_scripted_destination :x"], 0, &["agent_set_scripted_destination :x pos1"]),
        ("hour-of-the-day", &before, &["scene_set_day_time 24"], 0, &["scene_set_day_time 23"]),
        ("party-size-limits", &map, &["set_party_creation_random_limits 0 200"], 0, &["set_party_creation_random_limits 0 100"]),
        ("menu-opens-itself", &menu, &["jump_to_menu mnu_pit"], 0, &["try_begin", "gt $x 1", "jump_to_menu mnu_pit", "try_end"]),
        ("only-in-a-scene", &map, &["agent_is_alive 1"], 0, &["party_is_active 1"]),
        ("only-in-a-presentation", &menu, &["create_text_overlay :x 0 0"], 0, &["assign :x 0"]),
        ("only-in-its-first-moment", &spawn, &["scene_set_day_time 5"], 0, &["assign :x 5"]),
        ("only-in-a-conversation-scene", &map, &["conversation_screen_is_active"], 0, &["map_free"]),
        ("only-in-a-menu", &map, &["start_background_presentation 1"], 0, &["start_presentation 1"]),
        ("only-on-the-map", &spawn, &["set_camera_follow_party 1"], 0, &["assign :x 1"]),
        ("cheat-mode-only", &spawn, &["mission_set_time_speed 50"], 0, &["assign :x 1"]),
    ];
    let mut tried: BTreeSet<&str> = ["wounded-not-hero", "too-many-names", "menu-without-way-out"].into();
    for (id, stands, bad, at, good) in &cases {
        tried.insert(id);
        let found = traps::look(&native, &ops(&atlas, bad), stands);
        assert_eq!(found.iter().map(|found| (found.id, found.op)).collect::<Vec<_>>(), [(*id, *at)], "{bad:?}");
        assert!(!found[0].message.contains("{0}"), "{}", found[0].message);
        assert_eq!(traps::look(&native, &ops(&atlas, good), stands), [], "{good:?}");
    }

    let names: Vec<String> = (0..129).map(|n| format!("assign :x{n} 0")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(traps::look(&native, &ops(&atlas, &names), &map).iter().map(|found| found.id).collect::<Vec<_>>(), ["too-many-names"]);
    assert_eq!(traps::look(&native, &ops(&atlas, &names[1..]), &map), []);

    let (nothing, leaves) = (ops(&atlas, &["assign :x 0"]), ops(&atlas, &["change_screen_return"]));
    assert!(traps::no_way_out(&native, &[], std::slice::from_ref(&nothing)).is_some());
    assert!(traps::no_way_out(&native, &[], &[nothing.clone(), leaves.clone()]).is_none() && traps::no_way_out(&native, &leaves, &[]).is_none());

    // a rule nobody tries is not known to work
    let all: BTreeSet<&str> = traps::TRAPS.iter().filter(|trap| trap.level != Level::Silent).map(|trap| trap.id.as_str()).collect();
    assert_eq!(tried, all);
}
