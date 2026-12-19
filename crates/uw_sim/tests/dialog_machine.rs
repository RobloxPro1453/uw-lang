//! V11: dialog state machine and `uw_core` dialog-record bridge tests.
//!
//! Covers table validation, explicit phases (NotStarted -> NpcLine /
//! Choosing -> Ended), condition evaluation with side effects, consequence
//! execution, player option selection and its invalid-id paths, first-NPC
//! wins, close_window exits, unknown/no-matching states, step limits on NPC
//! cycles, simulator error propagation, the `talk`/`reply` + `override
//! dialog.<state>[n]` bridge, and real compiler output through the test
//! bridge.

mod common;

use common::bridge::{
    compile_fresh, dialog_table_from_lowered, to_sim_dialog_edit, to_sim_dialog_edits,
    to_sim_ops,
};
use common::{global, local, name, op};

use uw_sim::{
    Arg, DialogEdit, DialogEditChange, DialogEnd, DialogError, DialogLine, DialogLineKind,
    DialogLineRecord, DialogMachine, DialogPhase, DialogTable, Op, SimError, Vm, CLOSE_WINDOW,
    DEFAULT_DIALOG_STEP_LIMIT, DEFAULT_INITIAL_STATE,
};

fn set(global_name: &str, value: i64) -> Op {
    op("assign", vec![global(global_name), Arg::Int(value)])
}

fn inc(global_name: &str) -> Op {
    op("val_add", vec![global(global_name), Arg::Int(1)])
}

fn eq_const(a: i64, b: i64) -> Op {
    op("eq", vec![Arg::Int(a), Arg::Int(b)])
}

fn op_names(ops: &[Op]) -> Vec<&str> {
    ops.iter().map(|o| o.name.as_str()).collect()
}

// ---------------------------------------------------------------- table validation

#[test]
fn table_validation_and_lookup() {
    let mut table = DialogTable::new();
    assert!(table.is_empty());
    assert!(!table.has_state("start"));
    assert!(table.states().is_empty());
    assert!(table.state_lines("start").is_empty());
    assert_eq!(table.validate(), Ok(()));

    // Empty / duplicate ids and empty state names are refused unchanged.
    assert_eq!(table.add_line(DialogLine::npc("", "start", CLOSE_WINDOW, "x")), Err(DialogError::EmptyLineId));
    assert_eq!(
        table.add_line(DialogLine::npc("a", "", CLOSE_WINDOW, "x")),
        Err(DialogError::EmptyStateName { line_id: "a".into(), field: "from" })
    );
    assert_eq!(
        table.add_line(DialogLine::npc("a", "start", "", "x")),
        Err(DialogError::EmptyStateName { line_id: "a".into(), field: "to" })
    );
    assert!(table.is_empty(), "refused lines leave the table unchanged");

    table.add_line(DialogLine::npc("n", "start", "hall", "Hello")).unwrap();
    assert_eq!(
        table.add_line(DialogLine::player("n", "start", CLOSE_WINDOW, "Dup")),
        Err(DialogError::DuplicateLineId("n".into()))
    );
    assert_eq!(table.len(), 1);
    table.add_line(DialogLine::player("p", "start", CLOSE_WINDOW, "Bye").with_origin("features/x.uw:4")).unwrap();
    table.add_line(DialogLine::npc("m", "hall", CLOSE_WINDOW, "Done")).unwrap();

    // Add order is scan order inside a state; first-seen order for states.
    let ids: Vec<&str> = table.state_lines("start").iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, vec!["n", "p"]);
    assert_eq!(table.states(), vec!["start", "hall"]);
    assert!(table.has_state("hall") && !table.has_state("nowhere"));
    let p = table.line("p").unwrap();
    assert!(p.player && !p.from.is_empty());
    assert_eq!(p.origin.as_deref(), Some("features/x.uw:4"));
    assert!(table.line("missing").is_none());
    assert_eq!(table.lines().len(), 3);
    assert_eq!(table.validate(), Ok(()));

    // from_lines rejects the same errors.
    assert_eq!(
        DialogTable::from_lines([
            DialogLine::npc("a", "s", CLOSE_WINDOW, "x"),
            DialogLine::npc("a", "s", CLOSE_WINDOW, "y"),
        ]),
        Err(DialogError::DuplicateLineId("a".into()))
    );
    assert!(DialogTable::from_lines([]).unwrap().is_empty());
}

// ---------------------------------------------------------------- phases & errors

#[test]
fn start_unknown_state_and_wrong_phase_errors_leave_the_machine_alone() {
    let table = DialogTable::from_lines([
        DialogLine::npc("n1", DEFAULT_INITIAL_STATE, CLOSE_WINDOW, "Hi"),
    ])
    .unwrap();
    let mut vm = Vm::new();
    let mut machine = DialogMachine::new(&mut vm, &table);
    assert_eq!(machine.phase(), &DialogPhase::NotStarted);
    assert_eq!(machine.active_state(), None);
    assert!(machine.active_line().is_none());
    assert!(machine.options().is_empty());
    assert_eq!(machine.step_limit(), DEFAULT_DIALOG_STEP_LIMIT);
    assert_eq!(machine.steps(), 0);

    // Validation errors before any block runs: phase and step count stay put.
    assert_eq!(
        machine.advance(),
        Err(DialogError::WrongPhase { action: "advance", phase: "not started" })
    );
    assert_eq!(
        machine.select("n1"),
        Err(DialogError::WrongPhase { action: "select", phase: "not started" })
    );
    assert_eq!(machine.start("missing"), Err(DialogError::UnknownState("missing".into())));
    assert_eq!(machine.start(""), Err(DialogError::UnknownState("".into())));
    assert_eq!(machine.phase(), &DialogPhase::NotStarted);
    assert_eq!(machine.steps(), 0);
    assert!(machine.run_until_input().unwrap() == &DialogPhase::NotStarted);

    // start selects the first matching NPC line; the phase holds the line.
    machine.start(DEFAULT_INITIAL_STATE).unwrap();
    assert_eq!(
        machine.phase(),
        &DialogPhase::NpcLine { line_id: "n1".into(), state: "start".into() }
    );
    assert_eq!(machine.active_state(), Some("start"));
    assert_eq!(machine.active_line().unwrap().id, "n1");
    assert_eq!(machine.steps(), 1, "one condition block evaluated");
    assert_eq!(
        machine.start(DEFAULT_INITIAL_STATE),
        Err(DialogError::WrongPhase { action: "start", phase: "npc line" })
    );
    assert_eq!(
        machine.select("n1"),
        Err(DialogError::WrongPhase { action: "select", phase: "npc line" })
    );
    assert_eq!(machine.phase().name(), "npc line");
}

#[test]
fn npc_line_runs_its_consequence_on_advance_and_exits_at_close_window() {
    let table = DialogTable::from_lines([DialogLine::npc("hello", "start", CLOSE_WINDOW, "Hello")
        .with_condition(vec![set("scanned", 1)])
        .with_consequence(vec![set("spoke", 1), inc("spoke")])
        .with_origin("features/story.uw:7")])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("start").unwrap();
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "hello".into(), state: "start".into() }
        );
        assert_eq!(machine.active_line().unwrap().text, "Hello");
        assert!(machine.options().is_empty());
        assert!(machine.history().is_empty(), "the consequence has not run yet");
        assert_eq!(machine.active_state(), Some("start"));

        machine.advance().unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert_eq!(machine.active_state(), Some(CLOSE_WINDOW));
        assert!(machine.is_ended());
        assert!(machine.active_line().is_none());
        assert_eq!(machine.steps(), 2, "condition + consequence");
        assert_eq!(machine.history().len(), 1);
        let said = &machine.history()[0];
        assert_eq!(
            (said.line_id.as_str(), said.player, said.from.as_str(), said.to.as_str()),
            ("hello", false, "start", CLOSE_WINDOW)
        );
        assert_eq!(said.text, "Hello");
        assert_eq!(said.origin.as_deref(), Some("features/story.uw:7"));

        // Ended is final for this machine.
        assert_eq!(
            machine.advance(),
            Err(DialogError::WrongPhase { action: "advance", phase: "ended" })
        );
        assert_eq!(
            machine.select("hello"),
            Err(DialogError::WrongPhase { action: "select", phase: "ended" })
        );
        assert_eq!(
            machine.start("start"),
            Err(DialogError::WrongPhase { action: "start", phase: "ended" })
        );
    }
    assert_eq!(vm.global("scanned"), 1, "condition side effect ran during the scan");
    assert_eq!(vm.global("spoke"), 2, "consequence ran once on advance");
}

// ---------------------------------------------------------------- player options & selection

#[test]
fn player_options_filter_conditions_run_side_effects_and_select_by_id() {
    let next = DialogTable::from_lines([
        DialogLine::player("p_true", "start", "next", "Ask {s1}")
            .with_condition(vec![
                op("str_store_string", vec![name("s1"), Arg::Text("@world".into())]),
                eq_const(1, 1),
            ])
            .with_consequence(vec![set("picked", 7)]),
        DialogLine::player("p_false", "start", "next", "Hidden")
            .with_condition(vec![eq_const(1, 0)])
            .with_consequence(vec![set("bad", 1)]),
        DialogLine::player("p_bye", "start", CLOSE_WINDOW, "Bye")
            .with_consequence(vec![set("bye", 1)]),
        DialogLine::npc("n_next", "next", CLOSE_WINDOW, "Done")
            .with_consequence(vec![set("done", 1)]),
    ])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &next);
        machine.start("start").unwrap();
        match machine.phase() {
            DialogPhase::Choosing { state, options } => {
                assert_eq!(state, "start");
                let ids: Vec<&str> = options.iter().map(|o| o.line_id.as_str()).collect();
                assert_eq!(ids, vec!["p_true", "p_bye"], "only matching player lines are offered");
                assert_eq!(options[0].text, "Ask {s1}");
                assert_eq!(options[0].to, "next");
                assert_eq!(options[0].kind, DialogLineKind::Native);
            }
            other => panic!("expected choosing, got {other:?}"),
        }
        assert_eq!(machine.options().len(), 2);
        assert!(machine.active_line().is_none(), "no single NPC line while choosing");
        assert_eq!(machine.active_state(), Some("start"));
        let steps_before = machine.steps();
        assert_eq!(machine.steps(), 3, "three condition blocks evaluated in scan order");

        // Text holes expand through the VM registers the condition block wrote.
        assert_eq!(machine.format_text(&machine.options()[0].text), "Ask world");

        // Invalid selection paths leave phase and step count unchanged.
        assert_eq!(machine.select("ghost"), Err(DialogError::UnknownLine("ghost".into())));
        assert_eq!(machine.select("n_next"), Err(DialogError::NotAnOption("n_next".into())));
        assert_eq!(machine.select("p_false"), Err(DialogError::NotAnOption("p_false".into())));
        assert_eq!(machine.steps(), steps_before);
        assert!(matches!(machine.phase(), DialogPhase::Choosing { .. }));

        // Picking a valid option runs its consequence and resolves its ending state.
        machine.select("p_true").unwrap();
        assert_eq!(machine.steps(), 5, "consequence + next state's condition block");
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "n_next".into(), state: "next".into() }
        );
        assert_eq!(machine.active_state(), Some("next"));
        assert_eq!(machine.history().len(), 1);
        assert!(machine.history()[0].player);
        assert_eq!(machine.history()[0].line_id, "p_true");

        machine.advance().unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert_eq!(machine.history().len(), 2);
        assert_eq!(machine.history()[1].line_id, "n_next");
    }
    assert_eq!(vm.global("picked"), 7);
    assert_eq!(vm.global("bad"), 0, "condition-false option consequence never runs");
    assert_eq!(vm.global("done"), 1);

    // Selecting an option that goes straight to close_window ends at once, no NPC phase.
    let mut inner_vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut inner_vm, &next);
        machine.start("start").unwrap();
        machine.select("p_bye").unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert_eq!(machine.history().len(), 1);
        assert_eq!(machine.history()[0].line_id, "p_bye");
    }
    assert_eq!(inner_vm.global("bye"), 1);
}

// ---------------------------------------------------------------- first NPC wins, no match, unknown jumps

#[test]
fn first_matching_npc_line_wins_and_stops_the_scan() {
    let table = DialogTable::from_lines([
        DialogLine::npc("n1", "start", CLOSE_WINDOW, "First")
            .with_condition(vec![set("first", 1), eq_const(1, 1)]),
        DialogLine::npc("n2", "start", CLOSE_WINDOW, "Second")
            .with_condition(vec![set("second", 1), eq_const(1, 1)]),
        DialogLine::player("p1", "start", CLOSE_WINDOW, "Option")
            .with_condition(vec![set("option_checked", 1), eq_const(1, 1)]),
    ])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("start").unwrap();
        // Guess: a matching NPC line stops the scan; later conditions do not run.
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "n1".into(), state: "start".into() }
        );
        assert!(machine.options().is_empty());
        assert_eq!(machine.steps(), 1);
    }
    assert_eq!(vm.global("first"), 1);
    assert_eq!(vm.global("second"), 0);
    assert_eq!(vm.global("option_checked"), 0);
}

#[test]
fn no_matching_line_ends_the_state_without_an_error() {
    let table = DialogTable::from_lines([
        DialogLine::npc("n", "start", "dead_end", "Go")
            .with_condition(vec![eq_const(1, 1)]),
        DialogLine::npc("n_dead", "dead_end", CLOSE_WINDOW, "Never")
            .with_condition(vec![eq_const(1, 0)]),
        DialogLine::player("p_dead", "dead_end", CLOSE_WINDOW, "Never either")
            .with_condition(vec![eq_const(0, 1)]),
    ])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("start").unwrap();
        machine.advance().unwrap();
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::NoMatchingLine { state: "dead_end".into() })
        );
        assert_eq!(machine.active_state(), Some("dead_end"));
        assert!(machine.is_ended());
        assert_eq!(machine.history().len(), 1);
    }
    // Starting directly in a state whose lines all fail is also NoMatchingLine.
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        assert!(machine.start("dead_end").is_ok());
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::NoMatchingLine { state: "dead_end".into() })
        );
    }
}

#[test]
fn jumping_to_an_unknown_state_is_refused_before_the_consequence_runs() {
    let table = DialogTable::from_lines([
        DialogLine::npc("n", "start", "ghost", "Boo")
            .with_consequence(vec![set("ran", 1)]),
        DialogLine::player("p", "choice", "ghost", "Choose")
            .with_consequence(vec![set("ran", 1)]),
    ])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("start").unwrap();
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "n".into(), state: "start".into() }
        );
        assert_eq!(
            machine.advance(),
            Err(DialogError::UnknownState("ghost".into()))
        );
        // Validation failed before the consequence ran; the same line is still pending.
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "n".into(), state: "start".into() }
        );
    }
    assert_eq!(vm.global("ran"), 0, "no side effect on a refused jump");

    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("choice").unwrap();
        assert!(matches!(machine.phase(), DialogPhase::Choosing { .. }));
        assert_eq!(
            machine.select("p"),
            Err(DialogError::UnknownState("ghost".into()))
        );
        assert!(matches!(machine.phase(), DialogPhase::Choosing { .. }));
    }
    assert_eq!(vm.global("ran"), 0, "select checks the target state before running ops");
}

// ---------------------------------------------------------------- step limit & runaway cycles

#[test]
fn npc_cycle_hits_the_machine_step_limit_and_exact_budget_passes() {
    let cycle = DialogTable::from_lines([
        DialogLine::npc("a", "a", "b", "A"),
        DialogLine::npc("b", "b", "a", "B"),
    ])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::with_step_limit(&mut vm, &cycle, 6);
        assert_eq!(machine.step_limit(), 6);
        let error = machine.start_and_run("a").unwrap_err();
        assert_eq!(error, DialogError::StepLimitExceeded(6));
        assert_eq!(machine.steps(), 6);
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "b".into() })
        );
        assert!(machine.is_ended());
        assert_eq!(machine.history().len(), 3, "three NPC lines completed before the limit");
    }

    // Exact boundary: one condition block + one consequence block = 2 steps.
    let single = DialogTable::from_lines([DialogLine::npc("n", "start", CLOSE_WINDOW, "One")]).unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::with_step_limit(&mut vm, &single, 2);
        machine.start("start").unwrap();
        assert_eq!(machine.steps(), 1);
        machine.advance().unwrap();
        assert_eq!(machine.steps(), 2);
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
    }
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::with_step_limit(&mut vm, &single, 1);
        machine.start("start").unwrap();
        assert_eq!(machine.steps(), 1);
        assert_eq!(machine.advance(), Err(DialogError::StepLimitExceeded(1)));
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "start".into() })
        );
        assert_eq!(machine.steps(), 1);
        assert_eq!(
            machine.advance(),
            Err(DialogError::WrongPhase { action: "advance", phase: "ended" })
        );
    }
    // Zero budget refuses even the first condition block.
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::with_step_limit(&mut vm, &single, 10);
        machine.set_step_limit(0);
        assert_eq!(machine.start("start"), Err(DialogError::StepLimitExceeded(0)));
        assert_eq!(machine.steps(), 0);
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "start".into() })
        );
    }
}

#[test]
fn run_until_input_stops_at_a_player_choice_without_spending_more_steps() {
    let table = DialogTable::from_lines([
        DialogLine::npc("n1", "start", "mid", "One"),
        DialogLine::npc("n2", "mid", "choice", "Two"),
        DialogLine::player("p", "choice", CLOSE_WINDOW, "Pick"),
    ])
    .unwrap();
    let mut vm = Vm::new();
    let mut machine = DialogMachine::new(&mut vm, &table);
    machine.start_and_run("start").unwrap();
    assert!(matches!(machine.phase(), DialogPhase::Choosing { state, .. } if state == "choice"));
    let steps = machine.steps();
    let history = machine.history().len();
    // Already waiting for input: no-op, no extra steps or history.
    machine.run_until_input().unwrap();
    assert_eq!(machine.steps(), steps);
    assert_eq!(machine.history().len(), history);
    assert_eq!(history, 2);
    machine.select("p").unwrap();
    assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
}

// ---------------------------------------------------------------- VM error propagation

#[test]
fn vm_errors_end_the_machine_in_failed_and_propagate_as_dialog_errors() {
    // Condition error.
    let bad_cond = DialogTable::from_lines([DialogLine::npc("n", "start", CLOSE_WINDOW, "X")
        .with_condition(vec![Op::new("definitely_not_a_kit_op", vec![])])])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &bad_cond);
        assert_eq!(
            machine.start("start"),
            Err(DialogError::Vm(SimError::UnsupportedOp("definitely_not_a_kit_op".into())))
        );
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "start".into() })
        );
        assert_eq!(machine.steps(), 1);
        assert_eq!(
            machine.start("start"),
            Err(DialogError::WrongPhase { action: "start", phase: "ended" })
        );
    }

    // Consequence error.
    let bad_cons = DialogTable::from_lines([DialogLine::npc("n", "start", CLOSE_WINDOW, "X")
        .with_consequence(vec![Op::new("definitely_not_a_kit_op", vec![])])])
    .unwrap();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &bad_cons);
        machine.start("start").unwrap();
        assert_eq!(
            machine.advance(),
            Err(DialogError::Vm(SimError::UnsupportedOp("definitely_not_a_kit_op".into())))
        );
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "start".into() })
        );
        assert!(machine.history().is_empty(), "a line that failed is not recorded as spoken");
    }

    // A runaway loop inside a condition block is the VM's own step limit,
    // wrapped as DialogError::Vm (distinct from the machine's step limit).
    let looping = DialogTable::from_lines([DialogLine::npc("n", "start", CLOSE_WINDOW, "Loop")
        .with_condition(vec![
            Op::new(
                "try_for_range",
                vec![Arg::Local(":i".into()), Arg::Int(0), Arg::Int(100_000)],
            ),
            op("val_add", vec![local("i"), Arg::Int(1)]),
            op("try_end", vec![]),
            eq_const(1, 1),
        ])])
    .unwrap();
    let mut vm = Vm::new();
    vm.step_limit = 50;
    {
        let mut machine = DialogMachine::new(&mut vm, &looping);
        assert_eq!(
            machine.start("start"),
            Err(DialogError::Vm(SimError::StepLimitExceeded(50)))
        );
        assert_eq!(
            machine.phase(),
            &DialogPhase::Ended(DialogEnd::Failed { state: "start".into() })
        );
    }

    // From<SimError> wraps the same way; Display is non-empty.
    let wrapped: DialogError = SimError::UnknownScript("s".into()).into();
    assert_eq!(wrapped, DialogError::Vm(SimError::UnknownScript("s".into())));
    assert!(wrapped.to_string().contains("unknown script"));
    assert!(!DialogError::DuplicateLineId("x".into()).to_string().is_empty());
}

// ---------------------------------------------------------------- records bridge

fn rec(
    player: bool,
    from: &str,
    to: &str,
    text: &str,
    condition: Vec<Op>,
    consequence: Vec<Op>,
    origin: &str,
) -> DialogLineRecord {
    DialogLineRecord {
        player,
        from: from.into(),
        to: to.into(),
        text: text.into(),
        condition,
        consequence,
        origin: origin.into(),
    }
}

fn bridge_native() -> Vec<DialogLineRecord> {
    vec![
        rec(false, "s", CLOSE_WINDOW, "n0", vec![eq_const(1, 1)], vec![set("n0", 1)], "module_dialogs.py:10"),
        rec(true, "s", CLOSE_WINDOW, "n1", vec![eq_const(1, 1)], vec![set("n1", 1)], "module_dialogs.py:11"),
        rec(false, "t", CLOSE_WINDOW, "t0", vec![eq_const(1, 1)], vec![set("t0", 1)], "module_dialogs.py:12"),
        rec(false, "s", CLOSE_WINDOW, "n3", vec![eq_const(1, 0)], vec![set("n3", 1)], "module_dialogs.py:13"),
    ]
}

fn bridge_uw() -> Vec<DialogLineRecord> {
    vec![
        rec(
            false,
            "s",
            "t",
            "uw npc",
            vec![op("eq", vec![global("flag"), Arg::Int(1)])],
            vec![set("uw0", 1)],
            "features/story.uw:3",
        ),
        rec(true, "s", "t", "uw option", vec![eq_const(1, 1)], vec![set("uw1", 1)], "features/story.uw:4"),
        rec(false, "t", CLOSE_WINDOW, "uw t npc", vec![eq_const(1, 1)], vec![set("uw2", 1)], "features/story.uw:5"),
    ]
}

#[test]
fn from_records_orders_uw_before_native_and_numbers_each_state_separately() {
    let native = bridge_native();
    let uw = bridge_uw();
    let table = DialogTable::from_records(&native, &uw, &[]).unwrap();
    assert_eq!(table.len(), 7);
    assert_eq!(table.validate(), Ok(()));
    let s_ids: Vec<&str> = table.state_lines("s").iter().map(|l| l.id.as_str()).collect();
    assert_eq!(s_ids, vec!["uw:s:0", "uw:s:1", "native:s[0]", "native:s[1]", "native:s[2]"]);
    let t_ids: Vec<&str> = table.state_lines("t").iter().map(|l| l.id.as_str()).collect();
    assert_eq!(t_ids, vec!["uw:t:0", "native:t[0]"]);
    assert_eq!(table.states(), vec!["s", "t"]);

    let n0 = table.line("native:s[0]").unwrap();
    assert_eq!(n0.kind, DialogLineKind::Native);
    assert_eq!(n0.native_index, Some(0));
    assert!(!n0.player);
    assert_eq!(n0.origin.as_deref(), Some("module_dialogs.py:10"));
    assert!(n0.override_origin.is_none());
    let n3 = table.line("native:s[2]").unwrap();
    assert_eq!(n3.native_index, Some(2), "the place counts Native lines of state s only");
    let t0 = table.line("native:t[0]").unwrap();
    assert_eq!(t0.native_index, Some(0), "n counts Native lines of its own state");
    let uw0 = table.line("uw:s:0").unwrap();
    assert_eq!(uw0.kind, DialogLineKind::Uw);
    assert!(uw0.native_index.is_none());
    assert_eq!(uw0.origin.as_deref(), Some("features/story.uw:3"));

    // Original table: the UW talk line is in front of the Native lines and
    // wins the scan when its condition holds; its jump enters state `t`,
    // where the UW talk line comes before the Native `t` line.
    let mut vm = Vm::new();
    vm.set_global("flag", 1);
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("s").unwrap();
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "uw:s:0".into(), state: "s".into() }
        );
        machine.advance().unwrap();
        assert_eq!(
            machine.phase(),
            &DialogPhase::NpcLine { line_id: "uw:t:0".into(), state: "t".into() }
        );
        assert_eq!(machine.history().len(), 1);
        assert_eq!(machine.history()[0].kind, DialogLineKind::Uw);
        machine.advance().unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert_eq!(machine.history().len(), 2);
    }
    assert_eq!((vm.global("uw0"), vm.global("uw2")), (1, 1));
    assert_eq!(vm.global("n0"), 0);

    // With the flag off the UW NPC lines fail their conditions; the edited
    // Native lines are scanned in Native order and their edits take effect.
    let edits = vec![
        DialogEdit {
            state: "s".into(),
            n: 0,
            change: DialogEditChange::ReplaceCondition(vec![eq_const(1, 0)]),
            origin: "features/edit.uw:1".into(),
        },
        DialogEdit {
            state: "s".into(),
            n: 1,
            change: DialogEditChange::Text("edited n1".into()),
            origin: "features/edit.uw:2".into(),
        },
        DialogEdit {
            state: "s".into(),
            n: 1,
            change: DialogEditChange::PrependConsequence(vec![set("pre", 1)]),
            origin: "features/edit.uw:3".into(),
        },
    ];
    let edited = DialogTable::from_records(&native, &uw, &edits).unwrap();
    let hidden = edited.line("native:s[0]").unwrap();
    assert_eq!(hidden.kind, DialogLineKind::Override);
    assert!(!hidden.condition[0].name.is_empty());
    assert_eq!(hidden.override_origin.as_deref(), Some("features/edit.uw:1"));
    let changed = edited.line("native:s[1]").unwrap();
    assert_eq!(changed.text, "edited n1");
    assert_eq!(changed.kind, DialogLineKind::Override);
    assert_eq!(changed.override_origin.as_deref(), Some("features/edit.uw:3"));
    assert_eq!(
        op_names(&changed.consequence),
        vec!["assign", "assign"],
        "prepended ops run before the Native consequence"
    );
    assert_eq!(edited.line("native:t[0]").unwrap().kind, DialogLineKind::Native);

    let mut vm = Vm::new();
    vm.set_global("flag", 0);
    {
        let mut machine = DialogMachine::new(&mut vm, &edited);
        machine.start("s").unwrap();
        let ids: Vec<&str> = machine.options().iter().map(|o| o.line_id.as_str()).collect();
        assert_eq!(ids, vec!["uw:s:1", "native:s[1]"], "edited Native option is offered under its Native id");
        assert_eq!(machine.options()[1].text, "edited n1");
        assert_eq!(machine.options()[1].kind, DialogLineKind::Override);
        assert_eq!(machine.select("uw:s:0"), Err(DialogError::NotAnOption("uw:s:0".into())));
        machine.select("native:s[1]").unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert!(machine.history()[0].player);
        assert_eq!(machine.history()[0].line_id, "native:s[1]");
    }
    assert_eq!((vm.global("pre"), vm.global("n1")), (1, 1));

    // Edits naming a Native line that does not exist are refused.
    let missing_line = DialogEdit {
        state: "s".into(),
        n: 99,
        change: DialogEditChange::Text("x".into()),
        origin: "features/edit.uw:9".into(),
    };
    assert_eq!(
        DialogTable::from_records(&native, &uw, &[missing_line]),
        Err(DialogError::UnknownEditTarget { state: "s".into(), n: 99 })
    );
    let missing_state = DialogEdit {
        state: "nowhere".into(),
        n: 0,
        change: DialogEditChange::Text("x".into()),
        origin: "features/edit.uw:10".into(),
    };
    assert_eq!(
        DialogTable::from_records(&native, &uw, &[missing_state]),
        Err(DialogError::UnknownEditTarget { state: "nowhere".into(), n: 0 })
    );
}

#[test]
fn conditional_consequence_override_runs_the_matching_arm_and_restores_reg0() {
    fn run_case(cond: Vec<Op>, keep_reg0: bool) -> Vm {
        let native = vec![rec(
            false,
            "start",
            CLOSE_WINDOW,
            "conditional",
            Vec::new(),
            vec![set("native", 1)],
            "module_dialogs.py:20",
        )];
        let edits = vec![DialogEdit {
            state: "start".into(),
            n: 0,
            change: DialogEditChange::ConditionalConsequence {
                cond,
                body: vec![set("body", 1)],
                keep_reg0,
            },
            origin: "features/edit.uw:5".into(),
        }];
        let table = DialogTable::from_records(&native, &[], &edits).unwrap();
        let line = table.line("native:start[0]").unwrap();
        assert_eq!(line.kind, DialogLineKind::Override);
        assert_eq!(line.override_origin.as_deref(), Some("features/edit.uw:5"));
        let names = op_names(&line.consequence);
        if keep_reg0 {
            assert_eq!(names.first(), Some(&"assign"), "reg0 is saved before the branch");
        } else {
            assert_eq!(names.first(), Some(&"try_begin"));
        }
        assert!(names.contains(&"try_begin") && names.contains(&"try_end"));
        assert_eq!(names.last(), Some(&"try_end"));
        assert!(names.contains(&"else_try"), "the Native arm lives in else_try: {names:?}");

        let mut vm = Vm::new();
        vm.regs[0] = 7;
        {
            let mut machine = DialogMachine::new(&mut vm, &table);
            machine.start("start").unwrap();
            machine.advance().unwrap();
            assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        }
        vm
    }

    // Condition true, reg0 preservation on: body runs, Native does not, and
    // reg0 written by the condition is restored before the body.
    let vm = run_case(
        vec![op("assign", vec![Arg::Reg(0), Arg::Int(99)]), eq_const(1, 1)],
        true,
    );
    assert_eq!((vm.global("body"), vm.global("native")), (1, 0));
    assert_eq!(vm.regs[0], 7);

    // Condition true, preservation off: the condition's reg0 write survives.
    let vm = run_case(
        vec![op("assign", vec![Arg::Reg(0), Arg::Int(99)]), eq_const(1, 1)],
        false,
    );
    assert_eq!((vm.global("body"), vm.global("native")), (1, 0));
    assert_eq!(vm.regs[0], 99);

    // Condition false: the Native consequence runs instead.
    let vm = run_case(
        vec![op("assign", vec![Arg::Reg(0), Arg::Int(99)]), eq_const(1, 0)],
        true,
    );
    assert_eq!((vm.global("body"), vm.global("native")), (0, 1));
    assert_eq!(vm.regs[0], 7);
    let vm = run_case(vec![eq_const(0, 1)], false);
    assert_eq!((vm.global("body"), vm.global("native")), (0, 1));
}

#[test]
fn compiler_native_edit_conversion_maps_every_dialog_path_and_rejects_others() {
    use uw_core::{BlockEdit, EditAt, EditChange, NativeEdit, Op as CoreOp};

    fn core_op() -> Vec<CoreOp> {
        vec![CoreOp {
            name: "eq".into(),
            args: vec![uw_core::Arg::Int(1), uw_core::Arg::Int(1)],
            neg: false,
            this_or_next: false,
        }]
    }
    fn core_ops() -> Vec<CoreOp> {
        core_op()
    }
    let line_at = |state: &str, n: usize| EditAt::Line { state: state.into(), n };
    let edit = |at: EditAt, change: EditChange| NativeEdit {
        at,
        change,
        origin: "features/edit.uw:3".into(),
    };

    let mapped = to_sim_dialog_edit(&edit(
        line_at("start", 2),
        EditChange::Text { path: vec![3], text: "new".into() },
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        (mapped.state.as_str(), mapped.n, mapped.origin.as_str(), mapped.change),
        ("start", 2, "features/edit.uw:3", DialogEditChange::Text("new".into()))
    );

    for (path, how, expected_kind) in [
        (vec![2], BlockEdit::Replace, "replace_condition"),
        (vec![2], BlockEdit::Prepend, "prepend_condition"),
        (vec![2], BlockEdit::Append, "append_condition"),
        (vec![5], BlockEdit::Replace, "replace_consequence"),
        (vec![5], BlockEdit::Prepend, "prepend_consequence"),
        (vec![5], BlockEdit::Append, "append_consequence"),
    ] {
        let mapped = to_sim_dialog_edit(&edit(
            line_at("start", 0),
            EditChange::Ops { path, how, ops: core_ops() },
        ))
        .unwrap()
        .unwrap();
        let (got_kind, ops) = match mapped.change {
            DialogEditChange::ReplaceCondition(ops) => ("replace_condition", ops),
            DialogEditChange::PrependCondition(ops) => ("prepend_condition", ops),
            DialogEditChange::AppendCondition(ops) => ("append_condition", ops),
            DialogEditChange::ReplaceConsequence(ops) => ("replace_consequence", ops),
            DialogEditChange::PrependConsequence(ops) => ("prepend_consequence", ops),
            DialogEditChange::AppendConsequence(ops) => ("append_consequence", ops),
            other => panic!("unexpected change {other:?}"),
        };
        assert_eq!(got_kind, expected_kind);
        assert_eq!(ops, to_sim_ops(&core_ops()), "ops are converted to uw_sim operands");
    }

    let mapped = to_sim_dialog_edit(&edit(
        line_at("hall", 4),
        EditChange::Conditional {
            path: vec![5],
            cond: core_ops(),
            body: core_ops(),
            keep_reg0: true,
        },
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        mapped.change,
        DialogEditChange::ConditionalConsequence {
            cond: to_sim_ops(&core_ops()),
            body: to_sim_ops(&core_ops()),
            keep_reg0: true,
        }
    );

    // Non-dialog Native edits are skipped by the dialog bridge.
    assert_eq!(
        to_sim_dialog_edit(&edit(
            EditAt::Entry { table: "menus".into(), name: "camp".into() },
            EditChange::Text { path: vec![2], text: "x".into() },
        )),
        Ok(None)
    );

    // Paths the dialog bridge does not model are explicit errors, not silence.
    for change in [
        EditChange::Text { path: vec![0], text: "x".into() },
        EditChange::Ops { path: vec![4], how: BlockEdit::Replace, ops: core_ops() },
        EditChange::Conditional {
            path: vec![2],
            cond: core_ops(),
            body: core_ops(),
            keep_reg0: false,
        },
        EditChange::Record { kind: "dialog".into(), body: "x".into() },
    ] {
        let result = to_sim_dialog_edit(&edit(line_at("start", 0), change));
        assert!(result.is_err(), "unsupported edit path must be reported");
    }
}

#[test]
fn every_dialog_edit_kind_applies_and_record_validation_rejects_empty_states() {
    let native = vec![rec(
        false,
        "s",
        CLOSE_WINDOW,
        "base",
        Vec::new(),
        vec![set("base", 1)],
        "module_dialogs.py:30",
    )];
    let edits = vec![
        DialogEdit {
            state: "s".into(),
            n: 0,
            change: DialogEditChange::PrependCondition(vec![set("pre_cond", 1)]),
            origin: "features/edit.uw:1".into(),
        },
        DialogEdit {
            state: "s".into(),
            n: 0,
            change: DialogEditChange::AppendCondition(vec![eq_const(1, 1)]),
            origin: "features/edit.uw:2".into(),
        },
        DialogEdit {
            state: "s".into(),
            n: 0,
            change: DialogEditChange::ReplaceConsequence(vec![set("replaced", 1)]),
            origin: "features/edit.uw:3".into(),
        },
        DialogEdit {
            state: "s".into(),
            n: 0,
            change: DialogEditChange::AppendConsequence(vec![set("appended", 1)]),
            origin: "features/edit.uw:4".into(),
        },
    ];
    let table = DialogTable::from_records(&native, &[], &edits).unwrap();
    let line = table.line("native:s[0]").unwrap();
    assert_eq!(op_names(&line.condition), vec!["assign", "eq"], "prepend then append");
    assert_eq!(op_names(&line.consequence), vec!["assign", "assign"], "replace then append");
    assert_eq!(line.kind, DialogLineKind::Override);
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start("s").unwrap();
        machine.advance().unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
    }
    assert_eq!(
        (
            vm.global("pre_cond"),
            vm.global("replaced"),
            vm.global("appended"),
            vm.global("base"),
        ),
        (1, 1, 1, 0),
        "the condition prefix ran; the replaced Native body did not"
    );

    // A failing prepended or appended condition hides the line.
    for (edit, tag) in [
        (DialogEditChange::PrependCondition(vec![eq_const(1, 0)]), "prepend"),
        (DialogEditChange::AppendCondition(vec![eq_const(1, 0)]), "append"),
    ] {
        let hide = vec![DialogEdit {
            state: "s".into(),
            n: 0,
            change: edit,
            origin: "features/edit.uw:5".into(),
        }];
        let hidden = DialogTable::from_records(&native, &[], &hide).unwrap();
        let mut vm = Vm::new();
        {
            let mut machine = DialogMachine::new(&mut vm, &hidden);
            machine.start("s").unwrap();
            assert_eq!(
                machine.phase(),
                &DialogPhase::Ended(DialogEnd::NoMatchingLine { state: "s".into() }),
                "{tag} false hides the Native line"
            );
        }
    }

    // An empty table refuses every start state; record builders refuse empty
    // from/to state names with the offending field named.
    let empty = DialogTable::new();
    let mut vm = Vm::new();
    {
        let mut machine = DialogMachine::new(&mut vm, &empty);
        assert_eq!(machine.start("start"), Err(DialogError::UnknownState("start".into())));
        assert_eq!(machine.phase(), &DialogPhase::NotStarted);
    }
    let bad_from = vec![DialogLineRecord {
        player: false,
        from: String::new(),
        to: CLOSE_WINDOW.into(),
        text: "x".into(),
        condition: Vec::new(),
        consequence: Vec::new(),
        origin: String::new(),
    }];
    assert!(matches!(
        DialogTable::from_records(&bad_from, &[], &[]),
        Err(DialogError::EmptyStateName { field: "from", .. })
    ));
    let bad_to = vec![DialogLineRecord {
        player: false,
        from: "s".into(),
        to: String::new(),
        text: "x".into(),
        condition: Vec::new(),
        consequence: Vec::new(),
        origin: String::new(),
    }];
    assert!(matches!(
        DialogTable::from_records(&bad_to, &[], &[]),
        Err(DialogError::EmptyStateName { field: "to", .. })
    ));
    let bad_uw = vec![DialogLineRecord {
        player: true,
        from: "s".into(),
        to: CLOSE_WINDOW.into(),
        text: "x".into(),
        condition: Vec::new(),
        consequence: Vec::new(),
        origin: String::new(),
    }];
    // A UW line with valid from/to still builds (origin empty becomes None).
    let table = DialogTable::from_records(&[], &bad_uw, &[]).unwrap();
    assert_eq!(table.line("uw:s:0").unwrap().origin, None);
}

#[test]
fn real_compiler_talk_reply_lines_run_through_the_dialog_bridge() {
    let source = "talk start -> hall \"Ah, my friend!\"\nreply hall -> close_window \"Farewell.\"\n";
    let build = compile_fresh(&[("story", source)]);
    assert_eq!(build.lowered.dialog_lines.len(), 2);
    assert!(to_sim_dialog_edits(&build.lowered).unwrap().is_empty());
    assert!(!build.lowered.dialog_lines[0].player);
    assert!(build.lowered.dialog_lines[1].player);

    let table = dialog_table_from_lowered(&build.lowered, &[]).unwrap();
    assert_eq!(table.len(), 2);
    let start = table.state_lines("start");
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].id, "uw:start:0");
    assert!(start[0].origin.as_deref().is_some_and(|o| o.contains("story") && o.contains(':')));
    assert_eq!(start[0].kind, DialogLineKind::Uw);
    let hall = table.state_lines("hall");
    assert_eq!(hall.len(), 1);
    assert_eq!(hall[0].id, "uw:hall:0");
    assert!(hall[0].player, "`reply` lowers to a player line");

    let mut vm = build.vm().unwrap();
    {
        let mut machine = DialogMachine::new(&mut vm, &table);
        machine.start_and_run(DEFAULT_INITIAL_STATE).unwrap();
        match machine.phase() {
            DialogPhase::Choosing { state, options } => {
                assert_eq!(state, "hall");
                assert_eq!(options.len(), 1);
                assert_eq!(options[0].line_id, "uw:hall:0");
                assert_eq!(options[0].to, CLOSE_WINDOW);
            }
            other => panic!("expected the reply option, got {other:?}"),
        }
        assert_eq!(machine.history().len(), 1);
        assert_eq!(machine.history()[0].text, "Ah, my friend!");
        machine.select("uw:hall:0").unwrap();
        assert_eq!(machine.phase(), &DialogPhase::Ended(DialogEnd::CloseWindow));
        assert_eq!(machine.history().len(), 2);
        assert_eq!(machine.history()[1].text, "Farewell.");
    }
}


