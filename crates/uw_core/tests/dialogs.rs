//! Dialog lines (`talk` / `reply`) and the kit's own object slots (`t.occupation`), read as the engine holds them.

use uw_core::Arg;

mod common;
use common::{lower_err, lower_ok};

#[test]
fn a_talk_line_goes_in_front_of_the_kits_lines_of_its_state() {
    let lowered = lower_ok(&[(
        "f",
        "var met = 0\ntalk start -> lord_start \"Ah, my friend! ({met})\" when met > 0 {\n  met += 1\n}\nreply lord_start -> close_window \"Farewell.\"\n",
    )]);
    let [npc, player] = lowered.dialog_lines.as_slice() else { panic!("{:?}", lowered.dialog_lines) };
    assert!(!npc.player && player.player);
    assert_eq!((npc.from.as_str(), npc.to.as_str()), ("start", "lord_start"));
    assert!(npc.text.starts_with("Ah, my friend! ({reg"), "{}", npc.text);
    assert!(npc.condition.iter().any(|op| op.name == "gt"), "`when` is the line's condition: {:?}", npc.condition);
    assert!(npc.consequence.iter().any(|op| op.name == "val_add"));
    assert!(player.condition.is_empty() && player.consequence.is_empty());
    let errors = uw_core::parse("f", "features/f.uw", "talk start lord_start \"x\"\n").unwrap_err();
    assert!(errors[0].message.contains("'->'"), "{errors:?}");
    let _ = lower_err;
}

#[test]
fn a_kit_slot_is_read_as_the_engine_holds_it_and_true_is_one() {
    let lowered = lower_ok(&[(
        "f",
        "fn is_lord(t: troop) {\n  return t.occupation == slto.kingdom_hero\n}\nfn f() {\n  if is_lord(troop.player) == 1 {\n    display.message(\"lord\")\n  }\n}\n",
    )]);
    let (_, is_lord) = lowered.scripts.iter().find(|(name, _)| name.ends_with("is_lord")).unwrap();
    let get = is_lord.iter().find(|op| op.name == "troop_get_slot").expect("the kit's slot is read");
    assert_eq!(get.args[2], Arg::Name("slot_troop_occupation".into()));
    let eq = is_lord.iter().find(|op| op.name == "eq").unwrap();
    assert_eq!(eq.args[1], Arg::Name("slto_kingdom_hero".into()), "a kit constant is not divided: {is_lord:?}");
    assert!(is_lord.iter().any(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(1000))), "true is the number 1");
}
