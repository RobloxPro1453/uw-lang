//! Values with a kind and `for` over every object of a kind (docs/arsiv/meclis-cekirdek/KARAR.md, dilim 1).
//! A local that holds an object takes that kind's words: `a.hit_points` for `for a in agent`, with no
//! context word (`mission.agents`) and no kind written in the path.

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once");
    &found[0].1
}

fn op<'a>(ops: &'a [Op], name: &str) -> &'a Op {
    ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("no {name} in {ops:?}"))
}

fn local(name: &str) -> Arg {
    Arg::Local(name.to_owned())
}

#[test]
fn every_agent_with_a_filter_uses_the_kits_loop_and_the_kinds_words() {
    let lowered = lower_ok(&[(
        "count",
        "fn living() {\n  let n = 0\n  for a in agent where a.is_alive {\n    n += a.hit_points\n  }\n  return n\n}\n",
    )]);
    let ops = script(&lowered, "living");
    assert_eq!(op(ops, "try_for_agents").args, vec![local(":a")]);
    assert_eq!(op(ops, "agent_is_alive").args, vec![local(":a")], "the filter is the kind's condition on the loop variable");
    let hp = op(ops, "store_agent_hit_points");
    assert_eq!(hp.args[1], local(":a"), "the id goes in as it is, not divided by 1000: {hp:?}");
    let start = ops.iter().position(|o| o.name == "try_for_agents").unwrap();
    let filter = ops.iter().position(|o| o.name == "agent_is_alive").unwrap();
    let body = ops.iter().position(|o| o.name == "store_agent_hit_points").unwrap();
    assert!(start < filter && filter < body, "{ops:?}");
}

#[test]
fn a_field_of_the_kind_works_on_the_loop_variable() {
    let lowered = lower_ok(&[(
        "tired",
        "var agent.stamina = 100 in 0..100\nfn drain() {\n  for a in agent {\n    a.stamina -= 10\n  }\n}\n",
    )]);
    let ops = script(&lowered, "drain");
    let get = op(ops, "agent_get_slot");
    let set = op(ops, "agent_set_slot");
    assert_eq!(get.args[1], local(":a"), "{get:?}");
    assert_eq!(set.args[0], local(":a"), "{set:?}");
}

#[test]
fn every_kit_thing_of_a_table_goes_over_the_tables_ids() {
    // The test atlas has one troop, so the loop is ids 0 up to 1.
    let lowered = lower_ok(&[(
        "rich",
        "fn heroes() {\n  let g = 0\n  for t in troop where t.is_hero {\n    g += t.gold\n  }\n  return g\n}\n",
    )]);
    let ops = script(&lowered, "heroes");
    assert_eq!(op(ops, "try_for_range").args, vec![local(":t"), Arg::Int(0), Arg::Int(1)]);
    assert_eq!(op(ops, "troop_is_hero").args, vec![local(":t")]);
    assert_eq!(op(ops, "store_troop_gold").args[1], local(":t"));
}

#[test]
fn a_range_counts_in_whole_numbers_and_the_variable_is_a_uw_number() {
    let lowered = lower_ok(&[("sum", "fn total() {\n  let s = 0\n  for i in 0..10 {\n    s += i\n  }\n  return s\n}\n")]);
    let ops = script(&lowered, "total");
    assert_eq!(op(ops, "try_for_range").args, vec![local(":i_n"), Arg::Int(0), Arg::Int(10)], "10 times, not 10000");
    assert_eq!(op(ops, "store_mul").args, vec![local(":i"), local(":i_n"), Arg::Int(1000)]);
}

#[test]
fn the_tuple_range_means_the_same() {
    let lowered = lower_ok(&[("sum", "fn total() {\n  let s = 0\n  for i in (2, 5) {\n    s += i\n  }\n  return s\n}\n")]);
    assert_eq!(op(script(&lowered, "total"), "try_for_range").args, vec![local(":i_n"), Arg::Int(2), Arg::Int(5)]);
}

#[test]
fn a_parameter_with_a_kind_takes_the_kinds_words() {
    let lowered = lower_ok(&[("hp", "fn health(a: agent) {\n  return a.hit_points\n}\n")]);
    let ops = script(&lowered, "health");
    assert_eq!(op(ops, "store_agent_hit_points").args[1], local(":a"));
}

#[test]
fn a_let_from_an_object_keeps_its_kind() {
    let lowered = lower_ok(&[("hp", "fn health(x: agent) {\n  let a = x\n  return a.hit_points\n}\n")]);
    assert_eq!(op(script(&lowered, "health"), "store_agent_hit_points").args[1], local(":a"));
}

#[test]
fn an_object_passed_to_a_function_goes_as_its_id() {
    let lowered = lower_ok(&[(
        "hp",
        "fn health(a: agent) {\n  return a.hit_points\n}\nfn all() {\n  let s = 0\n  for a in agent {\n    s += health(a)\n  }\n  return s\n}\n",
    )]);
    let call = op(script(&lowered, "all"), "call_script");
    assert_eq!(call.args[1], local(":a"), "{call:?}");
}

#[test]
fn a_context_word_is_not_a_collection() {
    let err = lower_err(&[("x", "fn f() {\n  for a in mission.agents {\n    let b = 1\n  }\n}\n")]);
    assert!(err.contains("every object of a kind"), "{err}");
}

#[test]
fn an_unknown_kind_is_an_error_with_the_rule() {
    let err = lower_err(&[("x", "fn f() {\n  for a in dragon {\n    let b = 1\n  }\n}\n")]);
    assert!(err.contains("'dragon' is not a kind of object"), "{err}");
    let err = lower_err(&[("x", "fn f(a: dragon) {\n  let b = 1\n}\n")]);
    assert!(err.contains("'dragon' is not a kind of object"), "{err}");
}

#[test]
fn a_number_local_is_not_an_object() {
    // `n` holds a number: `n.hit_points` must not quietly become an agent's.
    let err = lower_err(&[("x", "fn f() {\n  let n = 3\n  let h = n.hit_points\n}\n")]);
    assert!(!err.is_empty());
}

#[test]
fn a_getter_named_after_a_kind_gives_that_kind() {
    // `agent.troop_id` gives a troop: chained (`a.troop_id.gold`) or kept (`let t = a.troop_id`), it takes troop
    // words, and the id is never ×1000.
    let lowered = lower_ok(&[(
        "k",
        "fn wealth() {\n  let g = 0\n  for a in agent {\n    g += a.troop_id.gold\n    let t = a.troop_id\n    g += t.gold\n  }\n  return g\n}\n",
    )]);
    let ops = script(&lowered, "wealth");
    let ids: Vec<&Op> = ops.iter().filter(|o| o.name == "agent_get_troop_id").collect();
    assert_eq!(ids.len(), 2, "{ops:?}");
    for id in &ids {
        let dest = &id.args[0];
        assert!(!ops.iter().any(|o| o.name == "val_mul" && o.args.first() == Some(dest)), "an id is not ×1000: {ops:?}");
    }
    assert_eq!(ops.iter().filter(|o| o.name == "store_troop_gold").count(), 2);
    assert!(ops.iter().any(|o| o.name == "store_troop_gold" && o.args[1] == Arg::Local(":t".to_owned())));
}

#[test]
fn an_unknown_word_suggests_close_kit_words_with_their_turkish_note() {
    let err = lower_err(&[("k", "fn f(a: agent) {\n  return a.hitpoints\n}\n")]);
    assert!(err.contains("did you mean `agent.hit_points`"), "{err}");
    assert!(err.contains('('), "the kit's note from kit-meta/aciklama follows: {err}");
}

#[test]
fn a_game_getter_that_makes_nothing_is_a_number() {
    // `game.distance_between_positions_in_meters` gives metres: ×1000 like every number, so `< 25` compares right.
    let lowered = lower_ok(&[("k", "fn near(a: agent) {\n  return game.distance_between_positions_in_meters((1, 1), (2, 2)) < 25\n}\n")]);
    let ops = script(&lowered, "near");
    let d = ops.iter().find(|o| o.name == "get_distance_between_positions_in_meters").expect("distance");
    assert!(ops.iter().any(|o| o.name == "val_mul" && o.args.first() == d.args.first()), "{ops:?}");
}
