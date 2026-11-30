//! Lists (docs/arsiv/meclis-cekirdek/KARAR.md S1, dilim 2): `var cells: list[10]` is ten numbers in consecutive
//! hidden slots, `cells[i]` an element, `cells.length` its size, `for x in cells` its elements. A wrong index
//! reads 0 and writes nothing, so it can never touch another field's slot.

use uw_core::lower::{lower_locked, CoreData};
use uw_core::slots::SlotLock;
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{atlas, lower_err, lower_ok, parse_files};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once");
    &found[0].1
}

fn ops_named<'a>(ops: &'a [Op], name: &str) -> Vec<&'a Op> {
    ops.iter().filter(|op| op.name == name).collect()
}

fn holder() -> Arg {
    // a hidden troop of the mod's own (A0.3): the kit's first troop is the player, whose slots hold Native data
    Arg::Name("trp_uwstore".to_owned())
}

#[test]
fn a_feature_list_takes_a_block_of_troop_slots_in_the_lock() {
    let lowered = lower_ok(&[("s", "var nums: list[10]\nvar other: list[3]\nfn f() {\n  nums[2] = 7\n}\n")]);
    let lock = &lowered.slot_lock;
    let base = lock.get("troop", "uwlist_s_nums").expect("nums in the lock");
    assert_eq!(lock.get("troop", "uwlist_s_nums_end"), Some(base + 10));
    let other = lock.get("troop", "uwlist_s_other").expect("other in the lock");
    assert!(other > base + 10, "the next list starts after the whole block: {other} vs {base}");
    let set = ops_named(script(&lowered, "f"), "troop_set_slot");
    assert_eq!(set[0].args[0], holder());
    assert_eq!(set[0].args[1], Arg::Int(base + 2), "a constant index is the slot itself");
    assert!(lowered.warnings.is_empty(), "list lines are not 'no longer declared': {:?}", lowered.warnings);
}

#[test]
fn a_variable_index_is_guarded() {
    let lowered = lower_ok(&[("s", "var nums: list[10]\nfn get(i) {\n  return nums[i]\n}\nfn put(i) {\n  nums[i] += 1\n}\n")]);
    let get = script(&lowered, "get");
    let between = ops_named(get, "is_between");
    assert_eq!(between.len(), 1, "{get:?}");
    assert_eq!(&between[0].args[1..], &[Arg::Int(0), Arg::Int(10)]);
    let read = get.iter().position(|op| op.name == "troop_get_slot").unwrap();
    let guard = get.iter().position(|op| op.name == "is_between").unwrap();
    assert!(guard < read, "{get:?}");
    let put = script(&lowered, "put");
    assert_eq!(ops_named(put, "is_between").len(), 1);
    assert_eq!(ops_named(put, "troop_get_slot").len(), 1, "+= reads the element first");
    assert_eq!(ops_named(put, "troop_set_slot").len(), 1);
}

#[test]
fn length_is_the_size_and_for_goes_over_the_elements() {
    let lowered = lower_ok(&[(
        "s",
        "var nums: list[4]\nfn total() {\n  let s = 0\n  for x in nums {\n    s += x\n  }\n  return s + nums.length\n}\n",
    )]);
    let ops = script(&lowered, "total");
    let range = ops_named(ops, "try_for_range");
    assert_eq!(&range[0].args[1..], &[Arg::Int(0), Arg::Int(4)]);
    let get = ops_named(ops, "troop_get_slot");
    assert_eq!(get[0].args[0], Arg::Local(":x".to_owned()));
    assert!(ops.iter().any(|op| op.args.contains(&Arg::Int(4000))), "length 4 is the UW number 4: {ops:?}");
}

#[test]
fn an_object_list_lives_on_each_object() {
    let lowered = lower_ok(&[(
        "s",
        "var agent.marks: list[3]\nfn mark(a: agent) {\n  a.marks[0] = 1\n  return a.marks.length\n}\n",
    )]);
    let ops = script(&lowered, "mark");
    let set = ops_named(ops, "agent_set_slot");
    assert_eq!(set[0].args[0], Arg::Local(":a".to_owned()));
    let base = lowered.slot_lock.get("agent", "marks").unwrap();
    assert_eq!(set[0].args[1], Arg::Int(base));
    assert_eq!(lowered.slot_lock.get("agent", "marks_end"), Some(base + 3));
}

#[test]
fn bubble_sort_written_in_uw_compiles() {
    // The sort exam: no compiler word for sorting, only lists, loops and `if`.
    let source = "\
var nums: list[10]
fn sort() {
  for i in 0..nums.length {
    for j in 0..nums.length - 1 - i {
      if nums[j] > nums[j + 1] {
        let t = nums[j]
        nums[j] = nums[j + 1]
        nums[j + 1] = t
      }
    }
  }
}
";
    let lowered = lower_ok(&[("s", source)]);
    let ops = script(&lowered, "sort");
    assert_eq!(ops_named(ops, "try_for_range").len(), 2);
    assert_eq!(ops_named(ops, "troop_set_slot").len(), 2);
}

#[test]
fn the_block_is_kept_between_builds_and_cannot_grow_into_another_field() {
    let data = CoreData::builtin().unwrap();
    let first = lower_locked(&parse_files(&[("s", "var nums: list[4]\nvar troop.rank\n")]), &atlas(), &data, &SlotLock::new())
        .unwrap();
    let lock = first.slot_lock.clone();
    let base = lock.get("troop", "uwlist_s_nums").unwrap();
    // Same list again: same slots.
    let again = lower_locked(&parse_files(&[("s", "var nums: list[4]\nvar troop.rank\n")]), &atlas(), &data, &lock).unwrap();
    assert_eq!(again.slot_lock.get("troop", "uwlist_s_nums"), Some(base));
    // Growing over `rank` (declared right after it) must be refused: saved values would mix.
    let grown = lower_locked(&parse_files(&[("s", "var nums: list[8]\nvar troop.rank\n")]), &atlas(), &data, &lock);
    let errors = grown.expect_err("growing into rank is refused");
    assert!(errors[0].message.contains("give the bigger list a new name"), "{errors:?}");
}

#[test]
fn mistakes_are_explained() {
    assert!(lower_err(&[("s", "var nums: list\n")]).contains("number of elements"));
    assert!(lower_err(&[("s", "var nums: list[0]\n")]).contains("1 to 4096"));
    assert!(lower_err(&[("s", "var nums: list[3] = 1\n")]).contains("starts with every element 0"));
    assert!(lower_err(&[("s", "var nums: list[3]\nfn f() {\n  nums[3] = 1\n}\n")]).contains("outside the list"));
    assert!(lower_err(&[("s", "var n = 1\nfn f() {\n  n[0] = 1\n}\n")]).contains("is not a list"));
}

#[test]
fn a_list_of_objects_gives_its_elements_their_kind() {
    let lowered = lower_ok(&[(
        "s",
        "var marks: list[2] of agent\nfn hp() {\n  let a = marks[1]\n  let s = 0\n  for b in marks {\n    s += b.hit_points\n  }\n  return a.hit_points + s\n}\n",
    )]);
    let ops = script(&lowered, "hp");
    let reads = ops_named(ops, "store_agent_hit_points");
    assert_eq!(reads.len(), 2, "{ops:?}");
    assert!(reads.iter().any(|op| op.args[1] == Arg::Local(":a".to_owned())));
    assert!(reads.iter().any(|op| op.args[1] == Arg::Local(":b".to_owned())));
}

#[test]
fn an_elements_property_is_set_through_the_element() {
    let lowered = common::lower_ok(&[(
        "a",
        "var rows: list[3] of ui\nvar nums: list[3]\nscreen s {\n  on load {\n    rows[1] = ui.text(\"x\")\n    rows[1].position = (0.5, 0.5)\n  }\n}\n",
    )]);
    let load = &lowered.presentations.iter().find(|p| p.name.ends_with("_s")).unwrap().on_load;
    let set = load.iter().find(|op| op.name == "overlay_set_position").expect("the element's position is set");
    assert_eq!(set.args[0], uw_core::Arg::Local(":_uw_element".into()), "{load:?}");
    let err = common::lower_err(&[("a", "var nums: list[3]\nfn f() {\n  nums[0].position = (0.5, 0.5)\n}\n")]);
    assert!(err.contains("give the list a kind"), "{err}");
}

#[test]
fn feature_lists_live_on_a_hidden_troop_appended_once() {
    let lowered = lower_ok(&[("s", "var a: list[4]
var b: list[2]
fn f() {
  a[1] = 1
  b[0] = 2
}
")]);
    let hidden: Vec<_> = lowered.appended.iter().filter(|(table, id)| table == "troops" && id == "uwstore").collect();
    assert_eq!(hidden.len(), 1, "one store troop for every list: {:?}", lowered.appended);
    assert!(!ops_named(script(&lowered, "f"), "troop_set_slot").iter().any(|op| op.args[0] == Arg::Name("trp_player".into())));
}

#[test]
fn a_party_field_goes_above_the_kits_town_ranges_and_towns_share_the_party_numbering() {
    // A0: a town is a party, and the kit keeps a town's trade good prices in slots 250.. (num_trade_goods of them);
    // a field at 250 read Native's prices (the flagship mod's rumours, the alex mill).
    let lowered = lower_ok(&[("s", "var party.rumor\nvar town.favor\nfn f() {\n}\n")]);
    let lock = &lowered.slot_lock;
    let rumor = lock.get("party", "rumor").expect("rumor");
    let favor = lock.get("party", "favor").expect("a town field is numbered with the party fields");
    assert!(rumor > 250 + 34 && favor > 250 + 34, "above the kit's range: {rumor}, {favor}");
    assert_ne!(rumor, favor);
}
