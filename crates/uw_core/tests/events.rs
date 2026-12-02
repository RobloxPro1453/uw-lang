//! Engine events (dilim 5): `on mission.<event>` is the kit's `ti_on_<event>` in every mission with the player;
//! the bound name gets the event's first value, with the kind written after it.

use uw_core::{Arg, TriggerWhen};

mod common;
use common::{lower_err, lower_ok};

#[test]
fn a_mission_event_is_the_kits_trigger_with_a_typed_bound_name() {
    let lowered = lower_ok(&[("e", "var hits = 0\non mission.agent_hit(a: agent) when a.is_alive {\n  hits += a.hit_points\n}\n")]);
    let trigger = lowered
        .mission_triggers
        .iter()
        .find(|t| t.when == TriggerWhen::Event("ti_on_agent_hit".to_owned()))
        .expect("a ti_on_agent_hit trigger");
    assert_eq!(trigger.body[0].name, "store_trigger_param_1");
    // The `when` is the trigger's condition (a failing one leaves the event to the engine), reading the value itself.
    assert_eq!(trigger.conditions[0].name, "store_trigger_param_1");
    assert_eq!(trigger.conditions[1].name, "agent_is_alive", "{:?}", trigger.conditions);
    assert!(!trigger.body.iter().any(|op| op.name == "agent_is_alive"), "{:?}", trigger.body);
    let hp = trigger.body.iter().find(|op| op.name == "store_agent_hit_points").expect("a's words are agent's");
    assert_eq!(hp.args[1], Arg::Local(":a".to_owned()));
}

#[test]
fn an_unknown_event_says_where_names_come_from() {
    let err = lower_err(&[("e", "on mission.dragon_flies {\n  let a = 1\n}\n")]);
    assert!(err.contains("ti_on_dragon_flies"), "{err}");
}

#[test]
fn a_scene_prop_event_under_mission_says_where_it_belongs() {
    let err = common::lower_err(&[("a", "on mission.scene_prop_hit {\n}\n")]);
    assert!(err.contains("on scene_prop.<name>.hit"), "{err}");
}

#[test]
fn wrong_table_kit_events_under_mission_report_the_right_table() {
    let err_item = lower_err(&[("a", "on mission.init_item {\n}\n")]);
    assert!(err_item.contains("ti_on_init_item") && err_item.contains("items"), "{err_item}");

    let err_prsnt = lower_err(&[("a", "on mission.presentation_load {\n}\n")]);
    assert!(err_prsnt.contains("ti_on_presentation_load") && err_prsnt.contains("presentations"), "{err_prsnt}");

    let err_simple = lower_err(&[("a", "on mission.simulate_battle {\n}\n")]);
    assert!(err_simple.contains("ti_simulate_battle") && err_simple.contains("simple_triggers"), "{err_simple}");
}

#[test]
fn every_kit_trigger_has_an_entry_in_event_tables_toml() {
    let data = uw_core::lower::CoreData::builtin().expect("load builtin CoreData");
    assert!(data.event_tables.len() >= 45, "expected >=45 ti_* entries, got {}", data.event_tables.len());
    assert_eq!(data.event_tables.get("ti_on_agent_hit").map(String::as_str), Some("mission_templates"));
    assert_eq!(data.event_tables.get("ti_on_scene_prop_hit").map(String::as_str), Some("scene_props"));
    assert_eq!(data.event_tables.get("ti_on_init_item").map(String::as_str), Some("items"));
    assert_eq!(data.event_tables.get("ti_on_presentation_load").map(String::as_str), Some("presentations"));
    assert_eq!(data.event_tables.get("ti_simulate_battle").map(String::as_str), Some("simple_triggers"));
    assert_eq!(data.event_tables.get("ti_on_init_map_icon").map(String::as_str), Some("map_icons"));
}
