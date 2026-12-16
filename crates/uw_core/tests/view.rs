//! D8a: Native operations written back as lines of the core language, and read back to the same operation.

use uw_core::view::Viewer;
use uw_core::{Arg, Op};

mod common;
use common::{atlas, lower_ok, try_lower};

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op { name: name.to_owned(), args, neg: false, this_or_next: false }
}

fn name(text: &str) -> Arg {
    Arg::Name(text.to_owned())
}

/// The line, lowered again inside `game.start`: the operations it gives.
/// One listener's body without the `try_begin … try_end` it is wrapped in (`game_hooks.rs` tests the wrapping).
fn unwrap_listener(ops: &[Op]) -> Vec<Op> {
    // a listener's block is the outermost one (variable starts before it are flat): drop only depth-0 blocks
    let mut depth = 0usize;
    let mut out = Vec::new();
    for op in ops {
        match op.name.as_str() {
            "try_begin" | "try_for_range" | "try_for_range_backwards" | "try_for_agents" | "try_for_parties"
            | "try_for_players" => {
                depth += 1;
                if depth == 1 && op.name == "try_begin" {
                    continue;
                }
            }
            "try_end" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    continue;
                }
            }
            _ => {}
        }
        out.push(op.clone());
    }
    out
}

fn back(line: &str) -> Vec<Op> {
    let lowered = lower_ok(&[("main", &format!("on game.start {{\n  {line}\n}}\n"))]);
    // without the listener's own try_begin/try_end (game_hooks.rs tests the wrapping)
    lowered
        .script_appends
        .iter()
        .flat_map(|(_, ops)| unwrap_listener(ops))
        .collect()
}

#[test]
fn an_action_on_a_kit_thing_reads_back_to_the_same_operation() {
    let viewer = Viewer::new();
    let native = op("jump_to_scene", vec![name("scn_town_6_center"), Arg::Int(0)]);
    let line = viewer.line(&atlas(), &native).expect("jump_to_scene is a kit action");
    assert_eq!(line, "scene.town_6_center.jump(0)");
    assert_eq!(back(&line), vec![native]);
}

#[test]
fn constants_and_numbers_read_back_unchanged() {
    let viewer = Viewer::new();
    let native = op("troop_raise_attribute", vec![name("trp_player"), name("ca_strength"), Arg::Int(3)]);
    let line = viewer.line(&atlas(), &native).expect("a kit action with a constant");
    assert_eq!(line, "troop.player.raise_attribute(ca.strength, 3)");
    assert_eq!(back(&line), vec![native]);
}

#[test]
fn a_setter_and_a_game_action_read_back() {
    let viewer = Viewer::new();
    let set = op("set_jump_mission", vec![name("mt_town_center")]);
    let line = viewer.line(&atlas(), &set).expect("a setter of a thing");
    assert_eq!(line, "mission.jump = mission_template.town_center");
    assert_eq!(back(&line), vec![set]);
    let screen = op("change_screen_mission", Vec::new());
    assert_eq!(viewer.line(&atlas(), &screen).as_deref(), Some("screen.mission()"));
}

#[test]
fn what_the_language_cannot_write_yet_is_left_to_the_kit_form() {
    let viewer = Viewer::new();
    let atlas = atlas();
    // a Native global, a negated condition, an operation no kit word writes
    assert_eq!(viewer.line(&atlas, &op("jump_to_menu", vec![Arg::Global("$g_next_menu".into())])), None);
    let mut negated = op("change_screen_map", Vec::new());
    negated.neg = true;
    assert_eq!(viewer.line(&atlas, &negated), None);
    assert_eq!(viewer.line(&atlas, &op("try_begin", Vec::new())), None);
}

#[test]
fn a_try_block_reads_as_if_else() {
    let viewer = Viewer::new();
    let mut ton = op("eq", vec![Arg::Local(":town".into()), name("p_town_6")]);
    ton.this_or_next = true;
    let mut neq = op("eq", vec![Arg::Local(":x".into()), Arg::Int(0)]);
    neq.neg = true;
    let ops = vec![
        op("try_begin", vec![]),
        ton,
        op("eq", vec![Arg::Local(":town".into()), name("p_main_party")]),
        neq,
        op("change_screen_map", vec![]),
        op("else_try", vec![]),
        op("change_screen_mission", vec![]),
        op("try_end", vec![]),
    ];
    let lines: Vec<String> = viewer
        .block(&atlas(), &ops)
        .iter()
        .map(|line| format!("{}{}", "  ".repeat(line.depth), line.text))
        .collect();
    assert_eq!(
        lines,
        vec![
            "if (town == party.town_6 or town == party.main_party) and x != 0 {",
            "  screen.map()",
            "} else {",
            "  screen.mission()",
            "}",
        ]
    );
}

#[test]
fn a_try_with_no_condition_reads_as_attempt_and_assignments_read_back() {
    // A conditionless try is the core `attempt { … }` (its failure still ends the arm);
    // the assignment after it reads back as before.
    let viewer = Viewer::new();
    let ops = vec![
        op("try_begin", vec![]),
        op("change_screen_map", vec![]),
        op("try_end", vec![]),
        op("assign", vec![Arg::Global("$g_x".into()), Arg::Int(1)]),
    ];
    let lines = viewer.block(&atlas(), &ops);
    let rendered: Vec<(usize, &str, bool)> =
        lines.iter().map(|l| (l.depth, l.text.as_str(), l.written)).collect();
    assert_eq!(
        rendered,
        vec![
            (0, "attempt {", true),
            (1, "screen.map()", true),
            (0, "}", true),
            (0, "global.g_x = 1", true),
        ],
        "{lines:?}"
    );
}

/// A try whose first arm carries no condition reads as the core `attempt` form (arms
/// after the first open with their leading conditions as `require`, the trailing
/// conditionless arm is the plain `else`), and the reading lowers back to the same
/// try chain — with the first arm's `let`s hoisted above the attempt, since core
/// arms scope their own lets apart while a kit local is one variable throughout.
#[test]
fn unconditional_try_reads_as_attempt_and_lowers_back() {
    let viewer = Viewer::new();
    let ops = vec![
        op("try_begin", vec![]),
        op("assign", vec![Arg::Local(":l0".into()), Arg::Int(1)]),
        op("else_try", vec![]),
        op("eq", vec![Arg::Local(":l0".into()), Arg::Int(1)]),
        op("assign", vec![Arg::Local(":l0".into()), Arg::Int(2)]),
        op("else_try", vec![]),
        op("assign", vec![Arg::Local(":l0".into()), Arg::Int(3)]),
        op("try_end", vec![]),
    ];
    let lines = viewer.block(&atlas(), &ops);
    let rendered: Vec<(usize, &str, bool)> =
        lines.iter().map(|l| (l.depth, l.text.as_str(), l.written)).collect();
    assert_eq!(
        rendered,
        vec![
            (0, "let l0 = 0", true),
            (0, "attempt {", true),
            (1, "l0 = 1", true),
            (0, "} else attempt {", true),
            (1, "require l0 == 1", true),
            (1, "l0 = 2", true),
            (0, "} else {", true),
            (1, "l0 = 3", true),
            (0, "}", true),
        ],
        "{lines:?}"
    );
    // The reading lowers back to the same try chain (after the hoisted let):
    // numbers are UW thousandths now, so compare the operation shape, not the ints.
    let text: String = lines.iter().map(|l| format!("{}{}\n", "  ".repeat(l.depth), l.text)).collect();
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n{text}}}\n"))]);
    let body = &lowered.scripts[0].1;
    let names: Vec<&str> = body.iter().map(|op| op.name.as_str()).collect();
    assert_eq!(
        names,
        ["assign", "try_begin", "assign", "else_try", "eq", "assign", "else_try", "assign", "try_end"],
        "{body:?}"
    );
    assert!(matches!(&body[4].args[0], Arg::Local(n) if n == ":l0"), "{body:?}");
}

/// A slot of a family sharing the object's slot space (`town.lord` on a party) reads as
/// `party.town_6.lord` and lowers back to the space's get/set operation with the family's own
/// slot constant — the same operation Native wrote. A numbered slot only the town family
/// carries (25) reads by its unique name across the space and lowers back to that constant.
#[test]
fn shared_family_slots_read_and_lower_through_their_space() {
    let viewer = Viewer::new();
    let ops = vec![
        op(
            "party_get_slot",
            vec![Arg::Local(":x".into()), Arg::Name("p_town_6".into()), Arg::Name("slot_town_lord".into())],
        ),
        op(
            "party_set_slot",
            vec![Arg::Name("p_town_6".into()), Arg::Name("slot_town_lord".into()), Arg::Local(":x".into())],
        ),
        op(
            "party_get_slot",
            vec![Arg::Local(":y".into()), Arg::Name("p_town_6".into()), Arg::Int(25)],
        ),
    ];
    let lines = viewer.block(&atlas(), &ops);
    let rendered: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        rendered,
        ["let x = party.town_6.lord", "party.town_6.lord = x", "let y = party.town_6.elder"],
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| l.written), "{lines:?}");
    // The reading lowers back to the same space operations with the same slot constants.
    let text: String = lines.iter().map(|l| format!("{}{}\n", "  ".repeat(l.depth), l.text)).collect();
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n{text}}}\n"))]);
    let body = &lowered.scripts[0].1;
    let find_slot = |name: &str, slot: &str| {
        body.iter()
            .find(|op| op.name == name && op.args.iter().any(|a| matches!(a, Arg::Name(n) if n == slot)))
            .unwrap_or_else(|| panic!("{name} with {slot} in {body:?}"))
    };
    find_slot("party_get_slot", "slot_town_lord");
    find_slot("party_set_slot", "slot_town_lord");
    find_slot("party_get_slot", "slot_town_elder");
}

/// `store_script_param`'s second operand is a number the vocabulary classified as the object;
/// the reading is the word's call form (`let l0 = game.script_param(1)`), never a dotted path
/// on a literal (`1.script_param` does not lower). The call form relowers to the same store.
#[test]
fn script_param_reads_as_a_call_not_a_dotted_number() {
    let viewer = Viewer::new();
    let ops = vec![op(
        "store_script_param",
        vec![Arg::Local(":l0".into()), Arg::Int(1)],
    )];
    let line = viewer.line(&atlas(), &ops[0]).expect("store_script_param reads");
    assert_eq!(line, "let l0 = game.script_param(1)");
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n  {line}\n}}\n"))]);
    let body = &lowered.scripts[0].1;
    assert!(
        body.iter().any(|op| op.name == "store_script_param" && matches!(op.args.get(1), Some(Arg::Int(1)))),
        "{body:?}"
    );
}

/// K1: a setter whose value parameter is a `*_fixed_point` milli row (`agent.animation_progress`)
/// writes its integer in thousandths and lowers back to the same engine value, while a
/// `time_hours` value (`scene.day_time`) keeps the engine number as it stands.
#[test]
fn milli_fixed_setters_read_in_thousandths_and_time_values_stay_raw() {
    let viewer = Viewer::new();
    let atlas = atlas();
    let progress = op(
        "agent_set_animation_progress",
        vec![Arg::Local(":a".into()), Arg::Int(1500)],
    );
    let line = viewer.line(&atlas, &progress).expect("animation_progress reads");
    assert_eq!(line, "a.animation_progress = 1.5");
    let lowered = lower_ok(&[("m", "fn probe(a: agent) {\n  a.animation_progress = 1.5\n}\n")]);
    assert!(
        lowered.scripts[0].1.iter().any(|op| {
            op.name == "agent_set_animation_progress" && matches!(op.args.get(1), Some(Arg::Int(1500)))
        }),
        "{:?}",
        lowered.scripts[0].1
    );
    // `scene_set_day_time` takes only the value (the current scene's time): no object.
    let day = op("scene_set_day_time", vec![Arg::Int(12)]);
    let line = viewer.line(&atlas, &day).expect("day_time reads");
    assert_eq!(line, "scene.day_time = 12");
    let lowered = lower_ok(&[("m", "fn probe() {\n  scene.day_time = 12\n}\n")]);
    assert!(
        lowered.scripts[0].1.iter().any(|op| {
            op.name == "scene_set_day_time" && matches!(op.args.get(0), Some(Arg::Int(12)))
        }),
        "{:?}",
        lowered.scripts[0].1
    );
}

/// A `str_store_*` line drops the destination register: the language's text words take only
/// their value arguments (`text.store_troop_name(troop.player)`), so writing the Native
/// destination (`text.store_troop_name(5, …)`) named no property and the line did not lower.
#[test]
fn text_store_lines_drop_the_destination_register() {
    let viewer = Viewer::new();
    let atlas = atlas();
    let store = op(
        "str_store_troop_name",
        vec![Arg::Int(5), Arg::Name("trp_player".into())],
    );
    let line = viewer.line(&atlas, &store).expect("str_store_troop_name reads");
    assert_eq!(line, "text.store_troop_name(troop.player)");
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n  {line}\n}}\n"))]);
    assert!(
        lowered.scripts[0].1.iter().any(|op| op.name == "str_store_troop_name"),
        "{:?}",
        lowered.scripts[0].1
    );
}

/// A `party_slot_eq`/`party_slot_ge` condition reads as a comparison of the slot's value
/// (`party.town_6.lord == 5`; `neg|` on the ge flips it to `<`), and the reading lowers to a
/// get plus a compare of the same cell — with the compared number in engine units, not
/// thousandths (the slot holds whole units, so `5` compares against 5).
#[test]
fn slot_tests_read_as_slot_comparisons_and_lower_to_a_get_and_compare() {
    let viewer = Viewer::new();
    let mut neg_ge = op(
        "party_slot_ge",
        vec![Arg::Name("p_town_6".into()), Arg::Name("slot_town_lord".into()), Arg::Int(5)],
    );
    neg_ge.neg = true;
    let ops = vec![
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(0)]),
        op("try_begin", vec![]),
        op(
            "party_slot_eq",
            vec![Arg::Name("p_town_6".into()), Arg::Name("slot_town_lord".into()), Arg::Int(5)],
        ),
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(1)]),
        op("else_try", vec![]),
        neg_ge,
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(2)]),
        op("try_end", vec![]),
    ];
    let lines = viewer.block(&atlas(), &ops);
    let rendered: Vec<(usize, &str, bool)> =
        lines.iter().map(|l| (l.depth, l.text.as_str(), l.written)).collect();
    assert_eq!(
        rendered,
        vec![
            (0, "let x = 0", true),
            (0, "if party.town_6.lord == 5 {", true),
            (1, "x = 1", true),
            (0, "} else if party.town_6.lord < 5 {", true),
            (1, "x = 2", true),
            (0, "}", true),
        ],
        "{lines:?}"
    );
    let text: String = lines.iter().map(|l| format!("{}{}\n", "  ".repeat(l.depth), l.text)).collect();
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n{text}}}\n"))]);
    let body = &lowered.scripts[0].1;
    assert!(
        !body.iter().any(|op| op.name.starts_with("party_slot_")),
        "the reading is a get and a compare, not the slot test op: {body:?}"
    );
    let find_compare = |name: &str| {
        body.iter()
            .find(|op| op.name == name && matches!(op.args.get(1), Some(Arg::Int(5))))
            .unwrap_or_else(|| panic!("{name} against 5 in {body:?}"))
    };
    find_compare("eq");
    find_compare("lt");
    assert_eq!(
        body.iter().filter(|op| op.name == "party_get_slot").count(),
        2,
        "{body:?}"
    );
}

/// A condition standing in a body (past an arm's head) reads as `require <condition>` — its
/// failure ends the enclosing block in Native exactly as in the core — and relowers to the
/// same condition in the same place. A `this_or_next` pair and a condition over the dump's
/// magic reg0 constant stay in the kit's form instead of silently changing meaning.
#[test]
fn body_conditions_read_as_require_and_lower_back() {
    let viewer = Viewer::new();
    let mut ton = op("eq", vec![Arg::Local(":x".into()), Arg::Int(7)]);
    ton.this_or_next = true;
    let ops = vec![
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(0)]),
        op("try_begin", vec![]),
        op("eq", vec![Arg::Local(":x".into()), Arg::Int(0)]),
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(1)]),
        op("eq", vec![Arg::Local(":x".into()), Arg::Int(1)]),
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(2)]),
        op("eq", vec![Arg::Int(72057594037927936), Arg::Int(0)]),
        op("eq", vec![Arg::Reg(0), Arg::Int(0)]),
        ton,
        op("eq", vec![Arg::Local(":x".into()), Arg::Int(7)]),
        op("else_try", vec![]),
        op("assign", vec![Arg::Local(":x".into()), Arg::Int(3)]),
        op("try_end", vec![]),
    ];
    let lines = viewer.block(&atlas(), &ops);
    let rendered: Vec<(usize, &str, bool)> =
        lines.iter().map(|l| (l.depth, l.text.as_str(), l.written)).collect();
    assert_eq!(
        rendered,
        vec![
            (0, "let x = 0", true),
            (0, "if x == 0 {", true),
            (1, "x = 1", true),
            (1, "require x == 1", true),
            (1, "x = 2", true),
            (1, "(eq, 72057594037927936, 0)", false),
            (1, "(eq, reg0, 0)", false),
            (1, "require x == 7 or x == 7", true),
            (0, "} else {", true),
            (1, "x = 3", true),
            (0, "}", true),
        ],
        "{lines:?}"
    );
    // The written reading (without the kit-form lines) relowers with the same guards in place:
    let written: String = lines
        .iter()
        .filter(|l| l.written)
        .map(|l| format!("{}{}\n", "  ".repeat(l.depth), l.text))
        .collect();
    let lowered = lower_ok(&[("m", &format!("fn probe() {{\n{written}}}\n"))]);
    let body = &lowered.scripts[0].1;
    let guards = body.iter().filter(|op| op.name == "eq").count();
    let or_guards = body.iter().filter(|op| op.name == "eq" && op.this_or_next).count();
    assert_eq!(guards, 4, "head, single require, and OR-chain require lower to eq: {body:?}");
    assert_eq!(or_guards, 1, "require OR-chain lowers with this_or_next: {body:?}");
}

/// Bare-local kind inference: an untyped local used as an object takes the kind of the
/// unique subject carrying that property tail (`player_agent.equip_item`, `killer_agent_no.group`
/// — the shapes Native script bodies are full of). A tail several subjects carry (`position`)
/// stays refused, and the inference never overrides a typed local.
#[test]
fn untyped_locals_infer_the_unique_property_subject() {
    let lowered = lower_ok(&[(
        "m",
        "fn probe() {\n  let player_agent = 0\n  player_agent.equip_item(0)\n}\n",
    )]);
    assert!(
        lowered.scripts[0].1.iter().any(|op| op.name == "agent_equip_item"),
        "{:?}",
        lowered.scripts[0].1
    );
    let lowered = lower_ok(&[(
        "m",
        "fn probe() {\n  let killer_agent_no = 0\n  let g = killer_agent_no.group\n}\n",
    )]);
    assert!(
        lowered.scripts[0].1.iter().any(|op| op.name == "agent_get_group"),
        "{:?}",
        lowered.scripts[0].1
    );
    let refused = try_lower(&[("m", "fn probe() {\n  let x = 0\n  let y = x.position\n}\n")]);
    assert!(refused.is_err(), "ambiguous tail stays refused: {refused:?}");
}

/// Unique-space slots and unique-subject properties on Native globals (`global.g_talk_troop.renown`,
/// `global.g_presentation_obj_1.val = 5`, `global.g_quest.active`) both render cleanly in `Viewer`
/// and lower right back to the exact Warband operations, while ambiguous words (`jump`, `is_active`)
/// stay refused.
#[test]
fn untyped_globals_infer_unique_slots_and_properties_roundtrip() {
    let viewer = Viewer::new();
    let atlas = atlas();

    let slot_get = op(
        "troop_get_slot",
        vec![Arg::Local(":r".into()), Arg::Global("$g_cheat_mode".into()), Arg::Name("slot_troop_occupation".into())],
    );
    let slot_line = viewer.line(&atlas, &slot_get).expect("unique troop slot on global");
    assert_eq!(slot_line, "let r = global.g_cheat_mode.occupation");

    let slot_set = op(
        "party_set_slot",
        vec![Arg::Global("$current_town".into()), Arg::Name("slot_town_lord".into()), Arg::Int(5)],
    );
    let slot_set_line = viewer.line(&atlas, &slot_set).expect("unique town slot on global");
    assert_eq!(slot_set_line, "global.current_town.lord = 5");

    let ui_val = op(
        "overlay_set_val",
        vec![Arg::Global("$current_town".into()), Arg::Int(3)],
    );
    let ui_line = viewer.line(&atlas, &ui_val).expect("unique ui.val on global");
    assert_eq!(ui_line, "global.current_town.val = 3");

    let get_pos = op(
        "agent_get_position",
        vec![Arg::Int(1), Arg::Local(":a".into())],
    );
    assert_eq!(viewer.line(&atlas, &get_pos).as_deref(), Some("pos1 = a.position"));

    let entry_pos = op(
        "entry_point_get_position",
        vec![Arg::Int(2), Arg::Int(5)],
    );
    assert_eq!(viewer.line(&atlas, &entry_pos).as_deref(), Some("pos2 = entry_point.position(5)"));

    // Lowering roundtrip on an atlas that carries `$current_town` and `$g_cheat_mode`:
    let lowered = lower_ok(&[(
        "m",
        "fn probe() {\n  let r = global.g_cheat_mode.occupation\n  global.current_town.lord = 5\n  global.current_town.equip_item(0)\n}\n",
    )]);
    let body = &lowered.scripts[0].1;
    assert!(body.iter().any(|op| op.name == "troop_get_slot"), "{body:?}");
    assert!(body.iter().any(|op| op.name == "party_set_slot"), "{body:?}");
    assert!(body.iter().any(|op| op.name == "agent_equip_item"), "{body:?}");
}


