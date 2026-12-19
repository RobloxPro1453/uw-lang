//! V11: presentation bridge and trigger-parameter tests.
//!
//! `Vm::load_presentations` takes compiler-shaped [`PresentationRecord`]s,
//! binds each `prsnt_<name>` id, registers all five trigger bodies and keeps
//! name/flags/mesh metadata for the active-slot queries. These tests cover the
//! happy path, single-slot dispatch between two loaded presentations, the
//! trigger parameter contract (`store_trigger_param_1/2/3` and the 1-based
//! `store_trigger_param`, defaults, clearing between invocations, invalid
//! arity/flags), atomic load errors, and a real compiled `screen` through the
//! compiler bridge.

mod common;

use common::bridge::{compile_fresh, to_sim_presentations};
use common::{global, name, op};

use uw_sim::{
    Arg, Op, PresentationInfo, PresentationLoadError, PresentationRecord, SimError, Vm,
};

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

fn assign(global_name: &str, value: i64) -> Op {
    op("assign", vec![global(global_name), i(value)])
}

fn add(global_name: &str, value: i64) -> Op {
    op("val_add", vec![global(global_name), i(value)])
}

fn store_param(dest: &str, index: i64) -> Op {
    op("store_trigger_param", vec![global(dest), i(index)])
}

fn p1(dest: &str) -> Op {
    op("store_trigger_param_1", vec![global(dest)])
}

fn p2(dest: &str) -> Op {
    op("store_trigger_param_2", vec![global(dest)])
}

fn p3(dest: &str) -> Op {
    op("store_trigger_param_3", vec![global(dest)])
}

/// Ops that record every trigger parameter form into globals named
/// `<tag>_p1` … `<tag>_p3`, `<tag>_g1/g2/g3/g0/gneg/g4/gdyn`.
fn capture(tag: &str) -> Vec<Op> {
    let mut ops = Vec::new();
    for suffix in ["p1", "p2", "p3"] {
        ops.push(assign(&format!("{tag}_{suffix}"), -9));
    }
    ops.push(p1(&format!("{tag}_p1")));
    ops.push(p2(&format!("{tag}_p2")));
    ops.push(p3(&format!("{tag}_p3")));
    for (key, index) in [
        ("g1", 1),
        ("g2", 2),
        ("g3", 3),
        ("g0", 0),
        ("gneg", -1),
        ("g4", 4),
        ("gbig", 1_000),
    ] {
        ops.push(assign(&format!("{tag}_{key}"), -9));
        ops.push(store_param(&format!("{tag}_{key}"), index));
    }
    ops.push(assign(&format!("{tag}_gdyn"), -9));
    ops.push(op(
        "store_trigger_param",
        vec![global(&format!("{tag}_gdyn")), global("dynamic_index")],
    ));
    ops
}

fn record(name: &str, on_load: Vec<Op>, on_run: Vec<Op>, others: Vec<(String, Vec<Op>)>) -> PresentationRecord {
    PresentationRecord {
        name: name.into(),
        flags: Vec::new(),
        mesh: None,
        on_load,
        on_run,
        others,
    }
}

// ---------------------------------------------------------------- loading, names, metadata

#[test]
fn load_presentations_binds_names_registers_triggers_and_exposes_info() {
    let load = vec![
        op("str_store_string", vec![name("s1"), Arg::Text("@Title".into())]),
        op("create_text_overlay", vec![global("title"), name("s1"), i(16)]),
        op("presentation_set_duration", vec![i(999_999)]),
    ];
    let calc = PresentationRecord {
        name: "uw_c_calc".into(),
        flags: vec!["prsntf_read_only".into(), "prsntf_manual_end_only".into()],
        mesh: Some("mesh_white_plane".into()),
        on_load: load,
        on_run: vec![p1("elapsed")],
        others: vec![
            (
                "ti_on_presentation_event_state_change".into(),
                vec![p1("ev_p1"), p2("ev_p2"), p3("ev_p3"), add("events", 1)],
            ),
            (
                "ti_on_presentation_mouse_enter_leave".into(),
                vec![p1("mouse_p1"), p2("mouse_p2"), p3("mouse_p3")],
            ),
            (
                "ti_on_presentation_mouse_press".into(),
                vec![p1("press_p1"), p2("press_p2"), p3("press_p3")],
            ),
        ],
    };
    // A name already carrying the prefix is not prefixed twice.
    let manual = record(
        "prsnt_manual",
        vec![assign("manual_load", 1), op("presentation_set_duration", vec![i(999_999)])],
        Vec::new(),
        Vec::new(),
    );
    let mut vm = Vm::new();
    let infos = vm.load_presentations(&[calc, manual]).expect("both records load");
    assert_eq!(infos.len(), 2);
    let calc_info = infos.iter().find(|info| info.name == "prsnt_uw_c_calc").unwrap();
    assert_eq!(
        calc_info,
        &PresentationInfo {
            id: calc_info.id,
            name: "prsnt_uw_c_calc".into(),
            flags: vec!["prsntf_read_only".into(), "prsntf_manual_end_only".into()],
            mesh: Some("mesh_white_plane".into()),
        }
    );
    let manual_info = infos.iter().find(|info| info.name == "prsnt_manual").unwrap();
    assert_ne!(calc_info.id, manual_info.id);
    assert_eq!(manual_info.flags, Vec::<String>::new());
    assert_eq!(manual_info.mesh, None);

    // The engine names are bound, not left as invented/unbound names.
    assert_eq!(vm.presentation_id("uw_c_calc"), Some(calc_info.id));
    assert_eq!(vm.presentation_id("prsnt_uw_c_calc"), Some(calc_info.id));
    assert_eq!(vm.presentation_id("manual"), Some(manual_info.id));
    assert_eq!(vm.presentation_id("prsnt_manual"), Some(manual_info.id));
    assert_eq!(vm.presentation_id("missing"), None);
    assert!(!vm.unbound_names.iter().any(|n| n == "prsnt_uw_c_calc" || n == "prsnt_manual"));
    assert_eq!(vm.resolve_name("prsnt_uw_c_calc"), calc_info.id, "name resolves to the bridge id");
    assert_eq!(vm.presentation_info(calc_info.id), Some(calc_info));
    assert_eq!(vm.presentation_info(999), None);
    assert_eq!(vm.current_presentation_info(), None, "nothing is active before start");

    // Start by the lowered symbolic name: on_load runs with no trigger params.
    vm.run_ops(&[op("start_presentation", vec![name("prsnt_uw_c_calc")])]).unwrap();
    assert_eq!(vm.current_presentation, Some(calc_info.id));
    assert_eq!(vm.current_presentation_info(), Some(calc_info));
    assert_eq!(vm.global("elapsed"), 0, "on_load saw no trigger params");
    let title = vm.global("title");
    let overlay = vm.overlay(title).expect("on_load created the overlay");
    assert_eq!((overlay.kind.as_str(), overlay.text.as_str(), overlay.flags), ("text", "Title", 16));
    assert_eq!(overlay.presentation, Some(calc_info.id));
    assert_eq!(vm.presentation_duration, 999_999);

    // is_presentation_active on the symbolic name is true for the active one.
    let active = vm
        .run_ops(&[op("is_presentation_active", vec![name("prsnt_uw_c_calc")])])
        .unwrap();
    assert!(active);
    let other = vm
        .run_ops(&[op("is_presentation_active", vec![name("prsnt_manual")])])
        .unwrap();
    assert!(!other);

    // Each mapped trigger reaches its body with the documented parameters.
    vm.presentation_frame(40).unwrap();
    assert_eq!(vm.global("elapsed"), 40);
    vm.presentation_event_state_change(title, 42, None).unwrap();
    assert_eq!(
        (vm.global("ev_p1"), vm.global("ev_p2"), vm.global("ev_p3"), vm.global("events")),
        (title, 42, 0, 1)
    );
    vm.presentation_mouse_enter_leave(title, false).unwrap();
    assert_eq!((vm.global("mouse_p1"), vm.global("mouse_p2"), vm.global("mouse_p3")), (title, 0, 0));
    vm.presentation_mouse_enter_leave(title, true).unwrap();
    assert_eq!((vm.global("mouse_p1"), vm.global("mouse_p2"), vm.global("mouse_p3")), (title, 1, 0));
    vm.presentation_mouse_press(title, 2).unwrap();
    assert_eq!((vm.global("press_p1"), vm.global("press_p2"), vm.global("press_p3")), (title, 2, 0));

    // Starting the second presentation by `prsnt_manual` replaces the slot,
    // closes the first one's overlay and runs only the second on_load.
    vm.run_ops(&[op("start_background_presentation", vec![name("prsnt_manual")])]).unwrap();
    assert_eq!(vm.current_presentation, Some(manual_info.id));
    assert_eq!(vm.current_presentation_info(), Some(manual_info));
    assert!(vm.presentation_background);
    assert_eq!(vm.global("manual_load"), 1);
    assert!(vm.overlay(title).is_none(), "A's overlay went away with A's presentation");
    assert_eq!(vm.global("elapsed"), 40, "B's on_load did not run A's on_run");
}

// ---------------------------------------------------------------- single active slot

#[test]
fn only_the_active_presentation_receives_events_and_params_clear_between_calls() {
    let a = record(
        "a",
        vec![
            add("a_loads", 1),
            op("create_text_overlay", vec![global("a_ov"), name("s1"), i(0)]),
            op("presentation_set_duration", vec![i(999_999)]),
        ],
        vec![add("a_runs", 1), p1("a_run_p1"), p2("a_run_p2"), p3("a_run_p3")],
        vec![
            (
                "ti_on_presentation_event_state_change".into(),
                vec![add("a_events", 1), p1("a_ev1"), p2("a_ev2"), p3("a_ev3")],
            ),
            (
                "ti_on_presentation_mouse_enter_leave".into(),
                vec![p1("a_mouse"), p2("a_leave"), p3("a_mouse_p3")],
            ),
            (
                "ti_on_presentation_mouse_press".into(),
                vec![p1("a_press1"), p2("a_press2"), p3("a_press3")],
            ),
        ],
    );
    let b = record(
        "b",
        vec![
            add("b_loads", 1),
            op("create_mesh_overlay", vec![global("b_ov"), i(41)]),
            op("presentation_set_duration", vec![i(50)]),
        ],
        vec![add("b_runs", 1), p1("b_run_p1"), p2("b_run_p2"), p3("b_run_p3")],
        vec![(
            "ti_on_presentation_event_state_change".into(),
            vec![add("b_events", 1), p1("b_ev1"), p2("b_ev2"), p3("b_ev3")],
        )],
    );
    let mut vm = Vm::new();
    let infos = vm.load_presentations(&[a, b]).unwrap();
    let b_id = infos[1].id;

    vm.run_ops(&[op("start_presentation", vec![name("prsnt_a")])]).unwrap();
    assert_eq!((vm.global("a_loads"), vm.global("b_loads")), (1, 0));
    let a_ov = vm.global("a_ov");
    assert!(vm.overlay(a_ov).is_some());
    assert_eq!(vm.current_presentation_info().map(|info| info.name.as_str()), Some("prsnt_a"));

    vm.presentation_frame(10).unwrap();
    assert_eq!((vm.global("a_runs"), vm.global("b_runs")), (1, 0));
    assert_eq!(
        (vm.global("a_run_p1"), vm.global("a_run_p2"), vm.global("a_run_p3")),
        (10, 0, 0)
    );
    // Previous run / later frame parameters do not leak between invocations.
    vm.presentation_event_state_change(a_ov, 42, None).unwrap();
    assert_eq!((vm.global("a_events"), vm.global("b_events")), (1, 0));
    assert_eq!(
        (vm.global("a_ev1"), vm.global("a_ev2"), vm.global("a_ev3"), vm.global("b_ev1")),
        (a_ov, 42, 0, 0),
        "A's event ran; inactive B's handler did not"
    );
    vm.presentation_frame(15).unwrap();
    assert_eq!((vm.global("a_runs"), vm.global("b_runs")), (2, 0));
    assert_eq!(
        (vm.global("a_run_p1"), vm.global("a_run_p2"), vm.global("a_run_p3")),
        (25, 0, 0),
        "the next on_run frame sees only its own elapsed param; p2 is not 42"
    );
    vm.presentation_mouse_enter_leave(a_ov, true).unwrap();
    assert_eq!((vm.global("a_mouse"), vm.global("a_leave"), vm.global("a_mouse_p3")), (a_ov, 1, 0));
    vm.presentation_mouse_enter_leave(a_ov, false).unwrap();
    assert_eq!((vm.global("a_mouse"), vm.global("a_leave"), vm.global("a_mouse_p3")), (a_ov, 0, 0));
    vm.presentation_mouse_press(a_ov, 1).unwrap();
    assert_eq!((vm.global("a_press1"), vm.global("a_press2"), vm.global("a_press3")), (a_ov, 1, 0));

    // Switch to B: A's overlay closes, A stops receiving events/runs, B's
    // missing mouse triggers are simply absent and do not touch A.
    let a_runs_before = vm.global("a_runs");
    let a_events_before = vm.global("a_events");
    vm.run_ops(&[op("start_presentation", vec![name("prsnt_b")])]).unwrap();
    assert_eq!(vm.current_presentation, Some(b_id));
    assert!(vm.overlay(a_ov).is_none(), "A's text overlay closed with A");
    assert_eq!(vm.current_presentation_info().map(|info| info.name.as_str()), Some("prsnt_b"));
    assert_eq!(vm.global("b_loads"), 1);
    assert_eq!(vm.global("b_run_p1"), 0, "on_load clears params and sets none");
    let b_ov = vm.global("b_ov");
    assert_eq!(vm.overlay(b_ov).unwrap().presentation, Some(b_id));

    vm.presentation_frame(100).unwrap();
    assert_eq!((vm.global("b_runs"), vm.global("a_runs")), (1, a_runs_before));
    assert_eq!(
        (vm.global("b_run_p1"), vm.global("b_run_p2"), vm.global("b_run_p3")),
        (100, 0, 0)
    );
    vm.presentation_event_state_change(500, 7, Some("x")).unwrap();
    assert_eq!(vm.global("b_events"), 1);
    assert_eq!(
        (vm.global("b_ev1"), vm.global("b_ev2"), vm.global("b_ev3")),
        (500, 7, 0)
    );
    assert_eq!(vm.global("a_events"), a_events_before, "inactive A got no event");
    vm.presentation_mouse_enter_leave(500, true).unwrap();
    vm.presentation_mouse_press(500, 0).unwrap();
    assert_eq!(vm.global("a_events"), a_events_before);
    assert_eq!(vm.global("a_run_p1"), 25, "inactive A ran nothing");

    // B's duration is 50 cs = 500 ms; 100 ms already elapsed, 400 ms closes it.
    assert!(vm.is_presentation_active(b_id));
    assert_eq!(vm.global("a_runs"), a_runs_before);
    vm.presentation_frame(400).unwrap();
    assert!(!vm.is_presentation_active(b_id));
    assert_eq!(vm.current_presentation, None);
    assert_eq!(vm.current_presentation_info(), None, "no active presentation after close");
    let b_runs_after_close = vm.global("b_runs");
    vm.presentation_frame(100).unwrap();
    vm.presentation_event_state_change(1, 1, None).unwrap();
    assert_eq!(vm.global("b_runs"), b_runs_after_close, "frame/event after close are no-ops");
}

// ---------------------------------------------------------------- trigger parameter contract

#[test]
fn trigger_params_1_2_3_and_generic_index_defaults_and_clearing() {
    let probe = record(
        "probe",
        capture("load"),
        capture("run"),
        vec![
            ("ti_on_presentation_event_state_change".into(), capture("event")),
            ("ti_on_presentation_mouse_enter_leave".into(), capture("mouse")),
            ("ti_on_presentation_mouse_press".into(), capture("press")),
        ],
    );
    let mut vm = Vm::new();
    vm.load_presentations(&[probe]).unwrap();
    vm.set_global("dynamic_index", 2);

    let check = |vm: &Vm, tag: &str, exp1: i64, exp2: i64, exp3: i64| {
        assert_eq!(
            (vm.global(&format!("{tag}_p1")), vm.global(&format!("{tag}_p2")), vm.global(&format!("{tag}_p3"))),
            (exp1, exp2, exp3),
            "{tag}: _1/_2/_3"
        );
        assert_eq!(
            (
                vm.global(&format!("{tag}_g1")),
                vm.global(&format!("{tag}_g2")),
                vm.global(&format!("{tag}_g3")),
            ),
            (exp1, exp2, exp3),
            "{tag}: 1-based store_trigger_param 1/2/3"
        );
        assert_eq!(vm.global(&format!("{tag}_gdyn")), exp2, "{tag}: dynamic index 2");
        // Zero, negative, past-the-end and huge indexes read 0 (default).
        for key in ["g0", "gneg", "g4", "gbig"] {
            assert_eq!(vm.global(&format!("{tag}_{key}")), 0, "{tag}: out-of-range index {key}");
        }
    };

    // on_load runs with no parameters at all: every form reads 0.
    vm.run_ops(&[op("start_presentation", vec![name("prsnt_probe")])]).unwrap();
    check(&vm, "load", 0, 0, 0);
    assert!(vm.trigger_params.is_empty(), "on_load passes no trigger parameters");

    // on_run: only param 1 (elapsed milliseconds) is supplied; 2 and 3 default 0.
    vm.presentation_frame(250).unwrap();
    check(&vm, "run", 250, 0, 0);
    assert_eq!(vm.trigger_params, vec![250]);

    // event_state_change: p1 = overlay id, p2 = value (0 when unavailable), p3 = 0.
    vm.presentation_event_state_change(123, 42, Some("typed")).unwrap();
    check(&vm, "event", 123, 42, 0);
    assert_eq!(vm.strings[0], "typed", "text content arrives as s0");
    assert_eq!(vm.trigger_params, vec![123, 42]);
    vm.presentation_event_state_change(124, 0, None).unwrap();
    check(&vm, "event", 124, 0, 0);

    // mouse_enter_leave: p1 = overlay id, p2 = 0 enter / 1 leave, p3 = 0.
    vm.presentation_mouse_enter_leave(55, false).unwrap();
    check(&vm, "mouse", 55, 0, 0);
    assert_eq!(vm.trigger_params, vec![55, 0]);
    vm.presentation_mouse_enter_leave(55, true).unwrap();
    check(&vm, "mouse", 55, 1, 0);

    // mouse_press: p1 = overlay id, p2 = 0 left / 1 right / 2 middle, p3 = 0.
    for button in [0, 1, 2] {
        vm.presentation_mouse_press(66, button).unwrap();
        check(&vm, "press", 66, button, 0);
        assert_eq!(vm.trigger_params, vec![66, button]);
    }

    // Invalid button is refused before the parameters are touched and the
    // trigger does not run.
    let before = (
        vm.global("press_p1"),
        vm.global("press_p2"),
        vm.trigger_params.clone(),
    );
    for bad in [3, -1] {
        assert_eq!(
            vm.presentation_mouse_press(66, bad),
            Err(SimError::InvalidValue {
                op: "ti_on_presentation_mouse_press".into(),
                arg: "button".into(),
                value: bad,
            })
        );
    }
    assert_eq!(
        (vm.global("press_p1"), vm.global("press_p2"), vm.trigger_params.clone()),
        before,
        "a refused event changes neither params nor the recorded trigger state"
    );

    // Arity and statement flags on store_trigger_param_2/3, checked directly.
    let mut fresh = Vm::new();
    fresh.trigger_params = vec![10, 20, 30];
    assert_eq!(
        fresh.run_ops(&[op("store_trigger_param_2", vec![])]),
        Err(SimError::BadArity { op: "store_trigger_param_2".into(), expected: "1", got: 0 })
    );
    assert_eq!(
        fresh.run_ops(&[op("store_trigger_param_3", vec![global("x"), global("y")])]),
        Err(SimError::BadArity { op: "store_trigger_param_3".into(), expected: "1", got: 2 })
    );
    assert_eq!(
        fresh.run_ops(&[Op::neg("store_trigger_param_2", vec![global("x")])]),
        Err(SimError::BadTarget { op: "store_trigger_param_2".into(), arg: "neg".into() })
    );
    assert_eq!(
        fresh.run_ops(&[Op::or("store_trigger_param_3", vec![global("x")])]),
        Err(SimError::BadTarget { op: "store_trigger_param_3".into(), arg: "this_or_next".into() })
    );
    // With only param 1, _2/_3 still read 0; with all three, exact values.
    fresh.trigger_params = vec![7];
    fresh.run_ops(&[p2("only1_2"), p3("only1_3")]).unwrap();
    assert_eq!((fresh.global("only1_2"), fresh.global("only1_3")), (0, 0));
    fresh.trigger_params = vec![11, 22, 33];
    fresh.run_ops(&[p1("all_1"), p2("all_2"), p3("all_3")]).unwrap();
    assert_eq!(
        (fresh.global("all_1"), fresh.global("all_2"), fresh.global("all_3")),
        (11, 22, 33)
    );
}

// ---------------------------------------------------------------- load errors are atomic

#[test]
fn load_refuses_bad_records_atomically_and_keeps_vm_untouched() {
    use std::collections::BTreeMap;

    fn assert_untouched(vm: &Vm, saved_named: &BTreeMap<String, i64>, saved_unbound: &[String]) {
        assert!(vm.presentation_infos.is_empty());
        assert!(vm.presentations.is_empty());
        assert_eq!(&vm.named_ids, saved_named);
        assert_eq!(&vm.unbound_names, saved_unbound);
    }

    let mut vm = Vm::new();
    let saved_named = vm.named_ids.clone();
    let saved_unbound = vm.unbound_names.clone();
    let good = || record("ok", vec![assign("ok_load", 1)], Vec::new(), Vec::new());

    // Valid first record followed by any invalid one: nothing is committed.
    for (bad, expected) in [
        (
            record("   ", Vec::new(), Vec::new(), Vec::new()),
            PresentationLoadError::EmptyName,
        ),
        (
            record("has space", Vec::new(), Vec::new(), Vec::new()),
            PresentationLoadError::InvalidName { name: "has space".into() },
        ),
        (
            record("prsnt_", Vec::new(), Vec::new(), Vec::new()),
            PresentationLoadError::InvalidName { name: "prsnt_".into() },
        ),
        (
            record("ok", Vec::new(), Vec::new(), Vec::new()),
            PresentationLoadError::DuplicateName { name: "prsnt_ok".into() },
        ),
        (
            record(
                "x",
                Vec::new(),
                Vec::new(),
                vec![("ti_on_presentation_click".into(), Vec::new())],
            ),
            PresentationLoadError::UnknownTrigger {
                presentation: "prsnt_x".into(),
                trigger: "ti_on_presentation_click".into(),
            },
        ),
        (
            record(
                "x",
                Vec::new(),
                Vec::new(),
                vec![
                    ("ti_on_presentation_mouse_press".into(), Vec::new()),
                    ("ti_on_presentation_mouse_press".into(), Vec::new()),
                ],
            ),
            PresentationLoadError::DuplicateTrigger {
                presentation: "prsnt_x".into(),
                trigger: "ti_on_presentation_mouse_press".into(),
            },
        ),
        (
            record(
                "x",
                Vec::new(),
                Vec::new(),
                vec![("ti_on_presentation_load".into(), Vec::new())],
            ),
            PresentationLoadError::DuplicateTrigger {
                presentation: "prsnt_x".into(),
                trigger: "ti_on_presentation_load".into(),
            },
        ),
        (
            record(
                "x",
                Vec::new(),
                Vec::new(),
                vec![("ti_on_presentation_run".into(), Vec::new())],
            ),
            PresentationLoadError::DuplicateTrigger {
                presentation: "prsnt_x".into(),
                trigger: "ti_on_presentation_run".into(),
            },
        ),
    ] {
        let result = vm.load_presentations(&[good(), bad]);
        assert_eq!(result, Err(expected));
        assert_untouched(&vm, &saved_named, &saved_unbound);
    }

    // Empty batch is a no-op success.
    assert_eq!(vm.load_presentations(&[]), Ok(Vec::new()));
    assert_untouched(&vm, &saved_named, &saved_unbound);
    // No auto-id was consumed by any refused batch: the probe gets the fresh
    // Vm's first auto id (1000), not a later one.
    let mut fresh = Vm::new();
    assert_eq!(vm.resolve_name("probe_name"), fresh.resolve_name("probe_name"));

    // Pre-bound names that collide on one id: the whole batch is refused and
    // the host's name bindings are restored.
    let mut vm = Vm::new();
    vm.bind_name("prsnt_x", 7);
    vm.bind_name("prsnt_y", 7);
    let saved_named = vm.named_ids.clone();
    let saved_unbound = vm.unbound_names.clone();
    let result = vm.load_presentations(&[
        record("x", Vec::new(), Vec::new(), Vec::new()),
        record("y", Vec::new(), Vec::new(), Vec::new()),
    ]);
    assert_eq!(
        result,
        Err(PresentationLoadError::DuplicateId { id: 7, name: "prsnt_y".into() })
    );
    assert_untouched(&vm, &saved_named, &saved_unbound);
    assert_eq!(vm.resolve_name("prsnt_x"), 7, "host binding survives the rollback");

    // An id already owned by a manual trigger registration is refused too;
    // the existing trigger stays registered.
    let mut vm = Vm::new();
    let occupied = vm.resolve_name("prsnt_taken");
    vm.register_presentation(occupied, Default::default());
    let before_named = vm.named_ids.clone();
    let before_unbound = vm.unbound_names.clone();
    let result = vm.load_presentations(&[record("taken", Vec::new(), Vec::new(), Vec::new())]);
    assert_eq!(
        result,
        Err(PresentationLoadError::DuplicateId { id: occupied, name: "prsnt_taken".into() })
    );
    assert_eq!(vm.named_ids, before_named);
    assert_eq!(vm.unbound_names, before_unbound);
    assert_eq!(vm.presentations.len(), 1);
    assert!(vm.presentation_infos.is_empty());
    // The refused load consumed no auto id after the occupied one.
    let mut reference = Vm::new();
    let occupied_ref = reference.resolve_name("prsnt_taken");
    assert_eq!(occupied, occupied_ref);
    assert_eq!(vm.resolve_name("after_failure"), reference.resolve_name("after_failure"));

    // Loading an already loaded name again (bare or prefixed) is refused.
    let mut vm = Vm::new();
    let infos = vm.load_presentations(&[record("dup", Vec::new(), Vec::new(), Vec::new())]).unwrap();
    assert_eq!(infos.len(), 1);
    assert_eq!(
        vm.load_presentations(&[record("dup", Vec::new(), Vec::new(), Vec::new())]),
        Err(PresentationLoadError::DuplicateName { name: "prsnt_dup".into() })
    );
    assert_eq!(
        vm.load_presentations(&[record("prsnt_dup", Vec::new(), Vec::new(), Vec::new())]),
        Err(PresentationLoadError::DuplicateName { name: "prsnt_dup".into() })
    );
    assert_eq!(vm.presentation_infos.len(), 1);

    // Error texts are readable and non-empty.
    for error in [
        PresentationLoadError::EmptyName,
        PresentationLoadError::InvalidName { name: "a b".into() },
        PresentationLoadError::DuplicateName { name: "p".into() },
        PresentationLoadError::DuplicateId { id: 1, name: "p".into() },
        PresentationLoadError::UnknownTrigger { presentation: "p".into(), trigger: "t".into() },
        PresentationLoadError::DuplicateTrigger { presentation: "p".into(), trigger: "t".into() },
    ] {
        assert!(!error.to_string().is_empty());
        let _: &dyn std::error::Error = &error;
    }
}

// ---------------------------------------------------------------- real compiled screen

#[test]
fn compiled_screen_is_loaded_automatically_and_dispatches_events() {
    let source = "\
var shown: ui
screen calc {
    on load {
        shown = ui.button(\"0\")
    }
    on event_state_change(o) {
        if o == shown {
            shown.text = \"hit\"
        }
    }
}
fn open() {
    calc.start()
}
";
    let build = compile_fresh(&[("c", source)]);
    let records = to_sim_presentations(&build.lowered);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].name, "uw_c_calc");
    assert_eq!(records[0].others.len(), 1);
    assert_eq!(records[0].others[0].0, "ti_on_presentation_event_state_change");

    // `Build::vm` goes through `vm_from_lowered`, which loads the lowered
    // presentations automatically through the V11 bridge.
    let mut vm = build.vm().unwrap();
    let id = vm.presentation_id("uw_c_calc").expect("screen is auto-loaded");
    assert_eq!(id, vm.resolve_name("prsnt_uw_c_calc"));
    let info = vm.presentation_info(id).expect("bridge metadata").clone();
    assert_eq!(info.name, "prsnt_uw_c_calc");
    assert_eq!(vm.current_presentation_info(), None);
    assert!(!vm.unbound_names.iter().any(|n| n == "prsnt_uw_c_calc"));

    // Opening through the lowered `open` script starts the presentation by
    // its symbolic name and runs the generated on_load body.
    vm.call("uw_c_open", &[]).unwrap();
    assert_eq!(vm.current_presentation, Some(id));
    assert_eq!(vm.current_presentation_info(), Some(&info));
    assert_eq!(vm.presentation_duration, 999_999);
    let button = vm.global("uw_c_shown");
    let overlay = vm.overlay(button).expect("on_load created the button overlay");
    assert_eq!(overlay.kind, "button");
    assert_eq!(overlay.text, "0");
    assert_eq!(overlay.presentation, Some(id));
    assert_eq!(vm.presentation_overlays(id).len(), 1);

    // The compiler-bound event handler receives the overlay as param 1 and
    // changes the button text: "hit".
    vm.presentation_event_state_change(button, 0, None).unwrap();
    assert_eq!(vm.overlay(button).unwrap().text, "hit");

    // A different overlay id does not match the generated guard.
    vm.presentation_event_state_change(button + 99, 0, None).unwrap();
    assert_eq!(vm.overlay(button).unwrap().text, "hit");

    // Closing the screen the kit way (`presentation_set_duration 0`) retires
    // the button and clears the active-presentation metadata query.
    vm.run_ops(&[op("presentation_set_duration", vec![i(0)])]).unwrap();
    assert!(!vm.is_presentation_active(id));
    assert_eq!(vm.current_presentation_info(), None);
    assert!(vm.overlay(button).is_none());
}
