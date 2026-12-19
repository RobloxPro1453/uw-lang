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
    // the counter is a compiler temp (`:_uwforN`), never the mod's `i_n`
    assert_eq!(op(ops, "try_for_range").args, vec![local(":_uwfor0"), Arg::Int(0), Arg::Int(10)], "10 times, not 10000");
    assert_eq!(op(ops, "store_mul").args, vec![local(":i"), local(":_uwfor0"), Arg::Int(1000)]);
}

#[test]
fn the_tuple_range_means_the_same() {
    let lowered = lower_ok(&[("sum", "fn total() {\n  let s = 0\n  for i in (2, 5) {\n    s += i\n  }\n  return s\n}\n")]);
    assert_eq!(op(script(&lowered, "total"), "try_for_range").args, vec![local(":_uwfor0"), Arg::Int(2), Arg::Int(5)]);
}

#[test]
fn a_loop_counter_never_shares_the_mods_own_name() {
    // a mod may write `i_n` itself: the loop's Native counter must stay its own local
    let lowered = lower_ok(&[("sum", "fn total() {\n  let i_n = 7\n  let s = 0\n  for i in 0..10 {\n    s += i\n  }\n  return s + i_n\n}\n")]);
    let ops = script(&lowered, "total");
    let counter = op(ops, "try_for_range").args[0].clone();
    assert_ne!(counter, local(":i_n"), "the loop counter is not the mod's `i_n`");
    assert!(ops.iter().any(|op| op.name == "assign" && op.args.get(0) == Some(&local(":i_n"))), "the mod's own local is still there");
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
    assert!(err.contains("'dragon' is not a type"), "{err}");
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

#[test]
fn an_object_id_returned_by_a_function_is_not_divided_by_1000_in_kit_calls() {
    let lowered = lower_ok(&[(
        "k",
        "fn pick(): party {\n  return party.town_6\n}\nfn f() {\n  party.main_party.relocate_near_party(pick(), 2)\n}\n",
    )]);
    let ops = script(&lowered, "f");
    let call_idx = ops
        .iter()
        .position(|o| o.name == "call_script" && o.args.first() == Some(&Arg::Name("script_uw_k_pick".into())))
        .expect("call to pick");
    let reloc = ops.iter().find(|o| o.name == "party_relocate_near_party").expect("party_relocate_near_party");
    let party_arg = &reloc.args[1];
    assert!(
        !ops[call_idx..].iter().any(|o| o.name == "store_div" && o.args.first() == Some(party_arg)),
        "object ID from pick() must not be divided by 1000: {ops:?}"
    );
    assert_eq!(reloc.args[2], Arg::Int(2), "numeric radius argument still converts to whole units");
}

#[test]
fn position_locals_keep_their_registers_and_release_them_when_scope_ends() {
    // 10 position allocations after `let p = (1, 0)` must never reuse `p`'s register.
    let lowered = lower_ok(&[(
        "k",
        "var out = 0\nfn f() {\n  let p = (1, 0)\n  let a = game.distance_between_positions_in_meters((2, 0), (3, 0))\n  let b = game.distance_between_positions_in_meters((4, 0), (5, 0))\n  let c = game.distance_between_positions_in_meters((6, 0), (7, 0))\n  let d = game.distance_between_positions_in_meters((8, 0), (9, 0))\n  let e = game.distance_between_positions_in_meters((10, 0), (11, 0))\n  out = p.x + a + b + c + d + e\n}\n",
    )]);
    let ops = script(&lowered, "f");
    let first_init = ops.iter().find(|o| o.name == "init_position").expect("p init");
    let p_reg = first_init.args[0].clone();
    let reuses = ops.iter().filter(|o| o.name == "init_position" && o.args[0] == p_reg).count();
    assert_eq!(reuses, 1, "live position local {p_reg:?} must not be overwritten: {ops:?}");
    assert!(
        ops.iter().any(|o| o.name == "position_get_x" && o.args.get(1) == Some(&p_reg)),
        "p.x reads p's preserved register: {ops:?}"
    );
    assert!(
        !ops.iter().any(|o| o.args.contains(&Arg::Name("pos63".into()))),
        "pos63 is reserved by Native and must never be allocated: {ops:?}"
    );

    // Releasing positions when inner scopes end allows more than 7 positions in one function.
    lower_ok(&[(
        "k",
        "var x = 0\nfn f() {\n  if x == 0 {\n    let p1 = (1, 0)\n    let p2 = (2, 0)\n    let p3 = (3, 0)\n    let p4 = (4, 0)\n    let p5 = (5, 0)\n    out_x(p1.x + p2.x + p3.x + p4.x + p5.x)\n  }\n  if x == 0 {\n    let q1 = (6, 0)\n    let q2 = (7, 0)\n    let q3 = (8, 0)\n    let q4 = (9, 0)\n    let q5 = (10, 0)\n    out_x(q1.x + q2.x + q3.x + q4.x + q5.x)\n  }\n}\nfn out_x(v) {\n  x = v\n}\n",
    )]);

    // Eight live position locals at once exceed the 7-register safe pool (pos56..pos62).
    let err = lower_err(&[(
        "k",
        "fn f() {\n  let p1 = (1, 0)\n  let p2 = (2, 0)\n  let p3 = (3, 0)\n  let p4 = (4, 0)\n  let p5 = (5, 0)\n  let p6 = (6, 0)\n  let p7 = (7, 0)\n  let p8 = (8, 0)\n}\n",
    )]);
    assert!(err.contains("position registers are held"), "{err}");
}

/// B1.3: a field of an object that may be `none` is read as 0 and not written; the variable of a `for` over objects
/// is never `none`, so its fields cost nothing more.
#[test]
fn a_field_on_none_is_guarded_and_a_loop_object_is_not() {
    let src = "var agent.hits = 0\nvar n = 0\nfn f(a: agent) {\n  n = a.hits\n  a.hits += 1\n}\nfn g() {\n  for b in agent {\n    b.hits = 2\n  }\n}\nfn h() {\n  for c in agent {\n    c = none\n    c.hits = 2\n  }\n}\n";
    let lowered = common::lower_ok(&[("k", src)]);
    let names = |script: &str| -> Vec<String> {
        let ops = &lowered.scripts.iter().find(|(name, _)| name == script).unwrap().1;
        ops.iter().map(|op| op.name.clone()).collect()
    };
    let f = names("uw_k_f");
    for (at, name) in f.iter().enumerate().filter(|(_, name)| name.starts_with("agent_")) {
        assert_eq!(f[at - 2..at], ["try_begin", "ge"], "{name} is guarded: {f:?}");
    }
    assert_eq!(f.iter().filter(|name| name.starts_with("agent_")).count(), 3, "{f:?}");
    assert!(!names("uw_k_g").contains(&"ge".to_owned()));
    let h = names("uw_k_h");
    let set = h.iter().position(|name| name == "agent_set_slot").unwrap();
    assert_eq!(h[set - 2..set], ["try_begin", "ge"], "a loop variable written later in an inner loop may be none: {h:?}");
    // a list called like the kind: its elements may be none
    let src = "var agent.hits = 0
var agent: list[2] of agent
fn f() {
  for b in agent {
    b.hits = 2
  }
}
";
    let lowered = common::lower_ok(&[("k", src)]);
    assert!(lowered.scripts.iter().any(|(name, ops)| name == "uw_k_f" && ops.iter().any(|op| op.name == "ge")));
}

#[test]
fn ambiguous_player_word_carries_the_e6_catalog_code() {
    // Tur5-T18 (E0306 slice 1): `player.mark` exists on two sides of the player (the agent
    // facet and the troop facet both declare a `mark` field), so the write is refused with the
    // coded E6 error naming both spellings. The golden `error_player_two_sides` pins the same
    // refusal's text; this pins the code, and that an unambiguous player word still lowers.
    let errors = common::try_lower(&[(
        "amb",
        "var agent.mark = 0\nvar troop.mark\nfn f() {\n  player.mark = 1\n}\n",
    )])
    .expect_err("an ambiguous player word must be refused");
    assert!(
        errors.iter().any(|e| e.code == "E6" && e.message.contains("matches more than one field of the player")),
        "the refusal must carry E6, got {errors:?}"
    );
    common::lower_ok(&[("amb", "fn f() {\n  let g = player.gold\n}\n")]);
}
