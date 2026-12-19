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
    assert_eq!(lock.get("list_end_troop", "uwlist_s_nums"), Some(base + 10));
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
    assert_eq!(lowered.slot_lock.get("list_end_agent", "marks"), Some(base + 3));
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

#[test]
fn a_list_does_not_overwrite_a_scalar_field_named_with_end_suffix() {
    let data = CoreData::builtin().unwrap();
    let src = "var troop.items_end\nvar troop.items: list[4]\n";
    let first = lower_locked(&parse_files(&[("s", src)]), &atlas(), &data, &SlotLock::new()).unwrap();
    let scalar_slot = first.slot_lock.get("troop", "items_end").expect("scalar field locked");
    let list_base = first.slot_lock.get("troop", "items").expect("list base locked");
    let list_end = first.slot_lock.get("list_end_troop", "items").expect("list end in separate table");
    assert_ne!(scalar_slot, list_base);
    assert_ne!(scalar_slot, list_end);
    assert_eq!(list_end, list_base + 4);
    let roundtrip = SlotLock::parse(&first.slot_lock.to_text()).unwrap();
    let second = lower_locked(&parse_files(&[("s", src)]), &atlas(), &data, &roundtrip).unwrap();
    assert_eq!(second.slot_lock.get("troop", "items_end"), Some(scalar_slot));
    assert_eq!(second.slot_lock.get("troop", "items"), Some(list_base));
    assert!(second.warnings.is_empty(), "{:?}", second.warnings);

    // Reverse declaration order works identically.
    let rev = lower_locked(
        &parse_files(&[("s", "var troop.items: list[4]\nvar troop.items_end\n")]),
        &atlas(),
        &data,
        &SlotLock::new(),
    )
    .unwrap();
    assert_ne!(rev.slot_lock.get("troop", "items_end"), rev.slot_lock.get("list_end_troop", "items"));
}

#[test]
fn a_legacy_list_end_lock_entry_is_preserved_unambiguously() {
    let data = CoreData::builtin().unwrap();
    let lock = SlotLock::parse("[troop]\nitems = 500\nitems_end = 504\n").unwrap();
    let lowered = lower_locked(&parse_files(&[("s", "var troop.items: list[4]\n")]), &atlas(), &data, &lock).unwrap();
    assert_eq!(lowered.slot_lock.get("troop", "items"), Some(500));
    assert!(lowered.warnings.is_empty(), "legacy list_end produces no warning: {:?}", lowered.warnings);
}

#[test]
fn a_locked_list_overlapping_the_kits_slots_is_refused() {
    let data = CoreData::builtin().unwrap();
    // In common::atlas(), slot_troop_occupation = 2; lock a list at base 2 (overlapping kit slots up to 2).
    let lock = SlotLock::parse("[troop]\nitems = 2\n[list_end_troop]\nitems = 5\n").unwrap();
    // Unchanged length still overlaps kit slot 2 -> refused.
    let err_same = lower_locked(&parse_files(&[("s", "var troop.items: list[3]\n")]), &atlas(), &data, &lock)
        .expect_err("unchanged locked list overlapping kit slot space must fail");
    assert!(err_same[0].message.contains("overlaps Native's data"), "{err_same:?}");
    // Growing length (2 + 8 = 10 > 2) ALSO overlaps kit slot 2 -> refused!
    let err_grow = lower_locked(&parse_files(&[("s", "var troop.items: list[8]\n")]), &atlas(), &data, &lock)
        .expect_err("growing locked list overlapping kit slot space must fail");
    assert!(err_grow[0].message.contains("overlaps Native's data"), "{err_grow:?}");
}

#[test]
fn scalar_fields_with_end_suffix_do_not_block_unrelated_list_growth() {
    let data = CoreData::builtin().unwrap();
    // Scalar `foo` at 100 and scalar `foo_end` at 106 must NOT make `foo` look like a 100..106 list blocking `items` at 101..105 -> 106.
    let lock = SlotLock::parse("[troop]\nfoo = 100\nitems = 101\nfoo_end = 106\n[list_end_troop]\nitems = 105\n").unwrap();
    let grown = lower_locked(
        &parse_files(&[("s", "var troop.foo\nvar troop.foo_end\nvar troop.items: list[5]\n")]),
        &atlas(),
        &data,
        &lock,
    )
    .expect("growing items into free slot 105 must succeed");
    assert_eq!(grown.slot_lock.get("list_end_troop", "items"), Some(106));

    // Same when the growing list is declared before the scalar fields.
    let grown_rev = lower_locked(
        &parse_files(&[("s", "var troop.items: list[5]\nvar troop.foo\nvar troop.foo_end\n")]),
        &atlas(),
        &data,
        &lock,
    )
    .expect("growing items declared before scalar fields must also succeed");
    assert_eq!(grown_rev.slot_lock.get("list_end_troop", "items"), Some(106));
}

#[test]
fn an_overlay_written_into_a_plain_list_warns_and_suggests_of_ui() {
    // The calculator exam's root: `var keys: list[16]` stores the overlay raw, but a plain list reads
    // its elements as UW numbers (thousandths), so `o == keys[k]` divides the overlay id by 1000.
    let lowered = lower_ok(&[(
        "a",
        "var keys: list[16]\nvar b: ui\nfn f() {\n  b = ui.button(\"7\")\n  keys[0] = b\n}\n",
    )]);
    let warnings: Vec<_> = lowered.warnings.iter().filter(|w| w.message.contains("of ui")).collect();
    assert_eq!(warnings.len(), 1, "one warning for the plain list write: {:?}", lowered.warnings);
    assert_eq!(warnings[0].line, 5, "{:?}", warnings[0]);
    assert!(warnings[0].message.contains("var keys: list[16] of ui"), "{}", warnings[0].message);
    // Writing the overlay call directly warns the same way.
    let direct = lower_ok(&[("a", "var keys: list[16]\nfn f() {\n  keys[3] = ui.button(\"7\")\n}\n")]);
    let warnings: Vec<_> = direct.warnings.iter().filter(|w| w.message.contains("of ui")).collect();
    assert_eq!(warnings.len(), 1, "{:?}", direct.warnings);
    assert_eq!(warnings[0].line, 3, "{:?}", warnings[0]);
    assert!(warnings[0].message.contains("list[16] of ui"), "{}", warnings[0].message);
}

#[test]
fn typed_overlay_lists_and_number_lists_do_not_warn_about_of_ui() {
    let typed = lower_ok(&[(
        "a",
        "var keys: list[16] of ui\nvar b: ui\nfn f() {\n  b = ui.button(\"7\")\n  keys[0] = b\n}\n",
    )]);
    assert!(typed.warnings.is_empty(), "an `of ui` list takes overlays quietly: {:?}", typed.warnings);
    let numbers = lower_ok(&[("a", "var nums: list[4]\nfn f() {\n  nums[0] = 7\n}\n")]);
    assert!(numbers.warnings.is_empty(), "a number list stays quiet: {:?}", numbers.warnings);
    // An overlay on an object field list without a kind gets the same warning, naming `of ui`.
    let field = lower_ok(&[(
        "a",
        "var troop.boxes: list[4]\nfn f(t: troop) {\n  t.boxes[0] = ui.button(\"7\")\n}\n",
    )]);
    let warnings: Vec<_> = field.warnings.iter().filter(|w| w.message.contains("of ui")).collect();
    assert_eq!(warnings.len(), 1, "field list write warns: {:?}", field.warnings);
    assert!(warnings[0].message.contains("list[4] of ui"), "{}", warnings[0].message);
}

#[test]
fn a_dynamic_indexed_property_write_is_guarded_before_resolving_the_object() {
    let lowered = common::lower_ok(&[(
        "a",
        "var rows: list[3] of ui\nfn move_row(i) {\n  rows[i].position = (0.5, 0.5)\n}\n",
    )]);
    let ops = script(&lowered, "move_row");
    let guard = ops.iter().position(|op| op.name == "is_between").expect("bounds check");
    let read = ops.iter().position(|op| op.name == "troop_get_slot").expect("element read");
    let set = ops.iter().position(|op| op.name == "overlay_set_position").expect("property write");
    let end = ops.iter().rposition(|op| op.name == "try_end").expect("closing try_end");
    assert!(guard < read && read < set && set < end, "guard -> read -> set -> try_end: {ops:?}");
}
