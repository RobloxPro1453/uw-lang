//! W8-32 (W7-15 K4): the `Seed` channel. The sim has no troop-record or
//! quest tables, so hero/quest/agent/faction truth is host-seeded state on
//! `Vm`; `Seed` is how a scenario (in future, an NDJSON line the integrator
//! in `uw_cli` wires up) hands that truth in before any op runs, instead of
//! a test reaching into the fields. An unseeded `Vm` — and a `Vm` seeded
//! with `Seed::default()` — reads exactly the neutral way it always has.

use std::collections::{BTreeMap, BTreeSet};

use uw_sim::{Arg, Op, Pos, Seed, Vm};

fn global(name: &str) -> Arg {
    Arg::Global(format!("${name}"))
}

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn name(s: &str) -> Arg {
    Arg::Name(s.into())
}

/// Wraps `condition` in the try_begin shape the compiler writes for a guard:
/// the guarded assign runs only when the condition holds.
fn guarded(condition: Op, flag: &str) -> Vec<Op> {
    vec![
        Op::new("try_begin", vec![]),
        condition,
        op("assign", vec![global(flag), Arg::Int(1)]),
        Op::new("try_end", vec![]),
    ]
}

#[test]
fn seeded_hero_reads_true_and_unseeded_troop_reads_false() {
    let mut ops = guarded(op("troop_is_hero", vec![Arg::Int(42)]), "hero");
    ops.extend(guarded(
        Op::neg("troop_is_hero", vec![Arg::Int(7)]),
        "not_hero",
    ));
    ops.extend(guarded(op("troop_is_hero", vec![Arg::Int(7)]), "bad_hero"));

    let mut seeded = Vm::with_seed(Seed::new().hero_troop(42));
    assert!(seeded.run_ops(&ops).unwrap());
    assert_eq!(seeded.global("hero"), 1, "the seeded troop is a hero");
    assert_eq!(seeded.global("not_hero"), 1, "the unseeded troop is not");
    assert_eq!(seeded.global("bad_hero"), 0);

    // The unseeded default reads the same block neutrally: nobody is a hero.
    let mut plain = Vm::new();
    assert!(plain.run_ops(&ops).unwrap());
    assert_eq!(plain.global("hero"), 0, "no hero without a seed");
    assert_eq!(plain.global("not_hero"), 1);
}

#[test]
fn seeded_quests_read_active_and_succeeded_independently() {
    let seed = Seed::new().active_quest(10).succeeded_quest(11);
    let mut vm = Vm::with_seed(seed);
    let mut ops = guarded(op("check_quest_active", vec![Arg::Int(10)]), "a_active");
    ops.extend(guarded(
        Op::neg("check_quest_succeeded", vec![Arg::Int(10)]),
        "a_not_succeeded",
    ));
    ops.extend(guarded(
        op("check_quest_succeeded", vec![Arg::Int(11)]),
        "s_succeeded",
    ));
    ops.extend(guarded(
        Op::neg("check_quest_active", vec![Arg::Int(11)]),
        "s_not_active",
    ));
    ops.extend(guarded(
        op("check_quest_active", vec![Arg::Int(12)]),
        "unknown_active",
    ));
    ops.extend(guarded(
        op("check_quest_succeeded", vec![Arg::Int(12)]),
        "unknown_succeeded",
    ));
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        (
            vm.global("a_active"),
            vm.global("a_not_succeeded"),
            vm.global("s_succeeded"),
            vm.global("s_not_active"),
            vm.global("unknown_active"),
            vm.global("unknown_succeeded")
        ),
        (1, 1, 1, 1, 0, 0),
        "active and succeeded are seeded independently; an unknown quest is neither"
    );
}

#[test]
fn seeded_agent_position_is_handed_to_the_position_register() {
    let placed = Pos {
        x_um: 2_000_000,
        y_um: 3_000_000,
        z_um: 100_000,
        rot_z_deg: 90,
    };
    let ops = vec![
        op("agent_get_position", vec![name("pos37"), Arg::Int(7)]),
        op("agent_get_position", vec![name("pos38"), Arg::Int(99)]),
    ];

    let mut seeded = Vm::with_seed(Seed::new().agent_position(7, placed));
    assert!(seeded.run_ops(&ops).unwrap());
    assert_eq!(
        seeded.positions[37], placed,
        "the seeded agent hands over its seeded position"
    );
    assert_eq!(
        seeded.positions[38],
        Pos::default(),
        "an agent the host never placed hands over zero"
    );

    let mut plain = Vm::new();
    assert!(plain.run_ops(&ops).unwrap());
    assert_eq!(
        plain.positions[37],
        Pos::default(),
        "unseeded, even agent 7 reads zero"
    );
}

#[test]
fn seeded_relation_and_troop_faction_read_through_the_store_ops() {
    let seed = Seed::new().relation(1, 2, 30).troop_faction(5, 9);
    let mut vm = Vm::with_seed(seed);
    let ops = vec![
        op(
            "store_relation",
            vec![Arg::Reg(0), Arg::Int(1), Arg::Int(2)],
        ),
        op(
            "store_relation",
            vec![Arg::Reg(1), Arg::Int(2), Arg::Int(1)],
        ),
        op(
            "store_relation",
            vec![Arg::Reg(2), Arg::Int(3), Arg::Int(4)],
        ),
        op("store_troop_faction", vec![Arg::Reg(3), Arg::Int(5)]),
        op("store_faction_of_troop", vec![Arg::Reg(4), Arg::Int(5)]),
        op("store_troop_faction", vec![Arg::Reg(5), Arg::Int(6)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(
        &vm.regs[0..6],
        &[30, 0, 0, 9, 9, 0],
        "seeded ordered relation and troop faction read back; the reverse pair, an unknown pair \
         and an unseen troop read 0, both store names agree"
    );
    assert_eq!(vm.relation(1, 2), 30);
    assert_eq!(vm.troop_faction(5), 9);
}

#[test]
fn apply_seed_merges_into_an_existing_vm_after_names_are_resolved() {
    // The symbolic flow an NDJSON integrator follows: resolve names on the
    // Vm first (deterministic ids), then seed with those ids, then run ops
    // that name the same symbols.
    let mut vm = Vm::new();
    let hero = vm.resolve_name("trp_knight_1_1");
    let quest = vm.resolve_name("qst_cause_provocation");
    vm.hero_troops.insert(123); // pre-existing host truth the seed must not wipe
    vm.apply_seed(Seed {
        hero_troops: BTreeSet::from([hero]),
        quest_active: BTreeSet::from([quest]),
        ..Seed::default()
    });
    let mut ops = guarded(op("troop_is_hero", vec![name("trp_knight_1_1")]), "hero");
    ops.extend(guarded(
        op("check_quest_active", vec![name("qst_cause_provocation")]),
        "quest",
    ));
    ops.extend(guarded(
        op("troop_is_hero", vec![Arg::Int(123)]),
        "preexisting_hero",
    ));
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.global("hero"), 1);
    assert_eq!(vm.global("quest"), 1);
    assert_eq!(
        vm.global("preexisting_hero"),
        1,
        "seed sets union with what the host already marked"
    );
    assert_eq!(vm.hero_troops, BTreeSet::from([123, hero]));
}

#[test]
fn apply_seed_overwrites_map_entries_and_unions_sets() {
    let mut vm = Vm::new();
    vm.set_relation(1, 2, 5);
    vm.set_troop_faction(5, 1);
    vm.hero_troops.insert(1);
    vm.apply_seed(
        Seed::new()
            .hero_troop(2)
            .relation(1, 2, 30)
            .troop_faction(5, 9),
    );
    assert_eq!(
        vm.relation(1, 2),
        30,
        "the seeded relation replaces the recorded one"
    );
    assert_eq!(
        vm.troop_faction(5),
        9,
        "the seeded faction replaces the recorded one"
    );
    assert_eq!(vm.hero_troops, BTreeSet::from([1, 2]), "heroes union");
}

#[test]
fn the_default_seed_is_the_unseeded_vm() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.hero_troops, plain.hero_troops);
    assert_eq!(seeded.quest_active, plain.quest_active);
    assert_eq!(seeded.quest_succeeded, plain.quest_succeeded);
    assert_eq!(seeded.agent_positions, plain.agent_positions);
    assert_eq!(seeded.troop_factions, plain.troop_factions);
    assert_eq!(seeded.relations, plain.relations);
    assert_eq!(
        Seed::new(),
        Seed::default(),
        "the builder starts from the empty seed"
    );

    // Seeding does not disturb name resolution: the built-in bindings and the
    // deterministic auto-id sequence are the ones `Vm::new` starts with.
    let mut seeded = seeded;
    assert_eq!(seeded.resolve_name("trp_player"), 0);
    assert_eq!(seeded.resolve_name("p_main_party"), 0);
    assert_eq!(seeded.resolve_name("fac_kingdom_1"), 1000);
}

#[test]
fn seed_fields_are_plain_collections_a_caller_can_fill_directly() {
    // Beyond the builder methods, the fields are the Vm's own collection
    // types, so a decoder can deserialize straight into them.
    let mut seed = Seed::default();
    seed.agent_positions.insert(
        7,
        Pos {
            x_um: -500_000,
            y_um: 0,
            z_um: 0,
            rot_z_deg: 0,
        },
    );
    seed.relations.insert((2, 1), -10);
    let mut vm = Vm::with_seed(seed);
    assert!(
        vm.run_ops(&[
            op("agent_get_position", vec![name("pos1"), Arg::Int(7)]),
            op(
                "store_relation",
                vec![Arg::Reg(0), Arg::Int(2), Arg::Int(1)]
            ),
        ])
        .unwrap()
    );
    assert_eq!(vm.positions[1].x_um, -500_000);
    assert_eq!(vm.regs[0], -10);
    assert_eq!(vm.agent_positions, BTreeMap::from([(7, vm.positions[1])]));
}
