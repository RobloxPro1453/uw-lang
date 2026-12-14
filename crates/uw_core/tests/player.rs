//! The player as one object (core council S3, dilim 6): `player.X` goes to the one aspect that has X — the body
//! in a mission (`player.agent`), the troop (`troop.player`) or the main party (`party.main_party`).

use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    &lowered.scripts.iter().find(|(script, _)| script.ends_with(name)).expect("script").1
}

#[test]
fn a_body_field_goes_to_the_players_agent() {
    let lowered = lower_ok(&[("p", "var agent.stamina = 100 in 0..100\nfn tire() {\n  player.stamina -= 5\n}\n")]);
    let ops = script(&lowered, "tire");
    assert!(ops.iter().any(|op| op.name == "get_player_agent_no"), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "agent_set_slot"));
}

#[test]
fn a_troop_word_goes_to_the_players_troop() {
    let lowered = lower_ok(&[("p", "fn rich() {\n  return player.gold\n}\n")]);
    let gold = script(&lowered, "rich").iter().find(|op| op.name == "store_troop_gold").expect("troop gold");
    assert_eq!(gold.args[1], Arg::Name("trp_player".to_owned()));
}

#[test]
fn a_word_on_two_sides_asks_which() {
    let err = lower_err(&[("p", "var agent.mark = 0\nvar troop.mark\nfn f() {\n  player.mark = 1\n}\n")]);
    assert!(err.contains("player.agent.mark") && err.contains("troop.player.mark"), "{err}");
}

#[test]
fn the_heros_name_is_the_troops_and_the_parties() {
    let lowered = lower_ok(&[("p", "fn name() {\n  player.name = \"Alex\"\n}\n")]);
    let ops = script(&lowered, "name");
    assert!(ops.iter().any(|op| op.name == "troop_set_name"));
    assert!(ops.iter().any(|op| op.name == "party_set_name"));
}

#[test]
fn the_party_side_lists_its_troops_with_the_kits_words() {
    // The inventory exam: no roster word; the kit's party words on the player, and the id the kit names after a
    // kind (`stack_get_troop_id`) is a troop.
    let lowered = lower_ok(&[(
        "p",
        "fn gold_of_party() {\n  let g = 0\n  for i in 0..player.num_companion_stacks {\n    let t = player.stack_get_troop_id(i)\n    g += t.gold * player.stack_get_size(i)\n  }\n  return g\n}\n",
    )]);
    let ops = script(&lowered, "gold_of_party");
    let id = ops.iter().find(|op| op.name == "party_stack_get_troop_id").expect("stack troop");
    assert_eq!(id.args[1], Arg::Name("p_main_party".to_owned()));
    assert!(!ops.iter().any(|op| op.name == "val_mul" && op.args.first() == id.args.first()), "a troop id is not ×1000");
    assert!(ops.iter().any(|op| op.name == "store_troop_gold" && op.args[1] == Arg::Local(":t".to_owned())));
}

#[test]
fn a_top_level_let_is_a_live_name() {
    // Core council S4: no copy that goes stale; every read asks the engine again.
    let lowered = lower_ok(&[("p", "let gold = player.gold\nfn twice() {\n  return gold + gold\n}\n")]);
    let ops = script(&lowered, "twice");
    assert_eq!(ops.iter().filter(|op| op.name == "store_troop_gold").count(), 2, "{ops:?}");
}
