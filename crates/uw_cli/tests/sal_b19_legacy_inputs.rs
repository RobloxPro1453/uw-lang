//! SAL-B19 (plan §5, G8): inventory of the legacy front-end test inputs and the
//! subset already ported to the core front end (`uw_core::parse`).
//!
//! The legacy crate is written below without its path separator (`uw_syntax`
//! alone) so this file itself adds nothing to a future
//! `grep "uw_syntax" + "::"` gate over the tests tree.
//!
//! ## Inventory (counts from `rg -c` on base 6db0324)
//!
//! Grep for the legacy crate prefix over `crates/**/*.rs` = 109 lines in
//! 14 files:
//!
//! | Lines | File | Kind |
//! |---:|---|
//! | 85 | `crates/uw_check/src/lib.rs` | production (legacy checker) |
//! | 5 | `crates/uw_decomp/src/decompile.rs` | production + its tests |
//! | 3 | `crates/uw_cli/src/build.rs` | production |
//! | 2 | `crates/uw_syntax/tests/adversarial_limits.rs` | test input |
//! | 2 | `crates/uw_cli/tests/golden.rs` | test input |
//! | 2 | `crates/uw_cli/tests/structured.rs` | test input |
//! | 2 | `crates/uw_cli/tests/migrate_locks.rs` (1 code, 1 comment) | test input |
//! | 2 | `crates/uw_decomp/tests/core_spellings.rs` | test input |
//! | 1 | `crates/uw_cli/tests/naming.rs` | test input |
//! | 1 | `crates/uw_cli/src/words.rs` | production |
//! | 1 | `crates/uw_cli/src/roundtrip.rs` | production |
//! | 1 | `crates/uw_cli/src/legacy_conv.rs` | production (its test) |
//! | 1 | `crates/uw_cli/src/core_build.rs` | production |
//! | 1 | `crates/uw_decomp/src/lib.rs` | doc comment |
//!
//! Test functions behind those inputs (`rg -c "#\[test\]"`):
//! `uw_syntax` lib = 51, `adversarial_limits.rs` = 9, `uw_cli/tests/golden.rs`
//! = 2 (over 28 case folders in `tests/golden/` plus `lib/core.uw`, the one
//! file under `lib/`), `structured.rs` = 7, `naming.rs` = 2,
//! `migrate_locks.rs` = 1, `menu_demo.rs` = 1 (already core, 0 legacy refs),
//! `roundtrip.rs` = 4 (binary-driven; legacy only through
//! `crates/uw_cli/src/roundtrip.rs`).
//!
//! Golden case folders (28): and_or_not, area_enter, assign_and_arith,
//! condition_words, debug_menus, dialog_first_meeting, error_local_temp,
//! error_option_exists, error_option_unknown, error_unknown_op, every_day,
//! faction_override, fn_words, game_names, hook_append, if_else_chain,
//! in_menu, item_like, lib_objects, lib_words, menu_text_and_options,
//! new_menu, object_words, override_menu_enter, save_values, skill_override,
//! town_like, troop_like.
//!
//! ## Ported here (parse level, core spelling)
//!
//! Each test below names the legacy input it ports. Only inputs the core
//! parser already accepts are ported; assertions are on the core AST shape.
//!
//! ## Not ported (blockers, "K" items)
//!
//! - K1 `require` / `attempt`: no core statement yet (SAL-B12 / G3a). Blocks
//!   most of `structured.rs` and the `for`/`attempt`/`require` unit tests.
//! - K2 Legacy `for :i in range(a, b)` / `for $p in parties()`: core `for`
//!   iterates `0..n` or a kind (SAL-B13 / G3b); only the range shape ports.
//! - K3 No core `parse_block` / `check_block`: the print-and-read-back chain
//!   in `structured.rs`, `naming.rs` and `roundtrip.rs` (src) has no core
//!   twin; blocks are wrapped in `fn probe()` here only where that suffices.
//! - K4 `area` + `on enter <area>`: no such core item (area_enter golden).
//! - K5 `lib/core.uw` words and object words (`player.gold`, `say`, ...) are
//!   an `uw_check` / easy-vocabulary layer, not parser shape (lib_words,
//!   lib_objects, object_words, condition_words, fn_words goldens).
//! - K6 Diagnostics differ: core errors carry file/line/message, no legacy
//!   `E01xx` codes; the 4 `error_*` goldens are `uw_check` `E02xx` texts.
//! - K7 `$g_` / `:local` spellings: core names are bare and declared
//!   (`var`); raw spellings live only in `ms { }`.
//! - K8 Legacy menu-patch members (`change option`, `remove option`, id
//!   generated from text): core spells these `override menu.<m>.<o>` /
//!   `extend menu.<m>` / `new menu.<m>.<o>`; no member-for-member port.
//! - K9 Full-scale adversarial inputs (50k call args, 20k else-if arms,
//!   1500 anonymous options, 100k-digit integers): core limits differ
//!   (shared depth budget 48) and are not re-proven at legacy scale here.
//! - K10 `#` comments, `/* */` block comments, curly-quote strings, NBSP
//!   scanning and digit-led names (`:400_x`, `$2ary`) have no core spelling
//!   (the core lexer rejects them); dropped in the ports below. Core also
//!   saturates an overflowing number to `i64::MAX` milli where the legacy
//!   lexer reported a bad-token error, and `(1, 2)` is a tuple value where
//!   the legacy parser refused it (both pinned in the tests).

use uw_core::ast::{AssignOp, BinOp, Expr, Item, Stmt, TextPart, TimeUnit};
use uw_core::parse;

fn ok(text: &str) -> uw_core::ast::File {
    parse("main", "main.uw", text)
        .unwrap_or_else(|errs| panic!("core parse failed: {errs:?}\n{text}"))
}

fn err(text: &str) -> Vec<uw_core::Error> {
    parse("main", "main.uw", text).expect_err("core parse should fail")
}

/// The body of the first `fn probe() { ... }` in a file parsed from `text`.
fn fn_body(text: &str) -> Vec<Stmt> {
    let file = ok(text);
    match &file.items[0] {
        Item::Fn { body, .. } => body.clone(),
        other => panic!("not an fn item: {other:?}"),
    }
}

fn number(expr: &Expr) -> i64 {
    match expr {
        Expr::Number { milli, .. } => *milli,
        other => panic!("not a number: {other:?}"),
    }
}

fn path_text(expr: &Expr) -> String {
    match expr {
        Expr::Path(p) => p
            .parts
            .iter()
            .map(|i| i.text.as_str())
            .collect::<Vec<_>>()
            .join("."),
        other => panic!("not a path: {other:?}"),
    }
}

/// Legacy `assignment_operators_parse` (in `on game.start`): `$x =`, `+=`,
/// `-=`, `*=`, `/=`, `%=`, `reg0 =`, `:loc = $x`. Core: bare names, `%=`
/// is `Rem`, a fresh name is `let`.
#[test]
fn assignment_operators_parse_in_core_spelling() {
    let stmts = fn_body(
        "fn probe() {\nlet x = 1\nx += 2\nx -= 3\nx *= 4\nx /= 5\nx %= 6\nreg0 = 7\nlet loc = x\n}\n",
    );
    let ops: Vec<AssignOp> = stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::Assign { op, .. } => Some(*op),
            _ => None,
        })
        .collect();
    // the opening `let x = 1` is the core spelling of the legacy first Set
    assert_eq!(
        ops,
        [
            AssignOp::Add,
            AssignOp::Sub,
            AssignOp::Mul,
            AssignOp::Div,
            AssignOp::Rem,
            AssignOp::Set
        ]
    );
    assert!(matches!(&stmts[0], Stmt::Let { value, .. } if number(value) == 1000));
    assert!(matches!(&stmts[6], Stmt::Assign { place, value, .. }
        if place.parts.len() == 1 && place.parts[0].text == "reg0" && number(value) == 7000));
    assert!(matches!(&stmts[7], Stmt::Let { name, value, .. }
        if name.text == "loc" && path_text(value) == "x"));
}

/// Legacy `expression_precedence`: `a + b * c` groups the product first;
/// parentheses override.
#[test]
fn expression_precedence_in_core_spelling() {
    let stmts = fn_body("fn probe() {\nlet x = a + b * c\nlet y = (a + b) * c\n}\n");
    let Stmt::Let { value, .. } = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    let Expr::Binary {
        op: BinOp::Add,
        left,
        right,
        ..
    } = value
    else {
        panic!("{value:?}")
    };
    assert_eq!(path_text(left), "a");
    assert!(matches!(&**right, Expr::Binary { op: BinOp::Mul, .. }));
    let Stmt::Let { value, .. } = &stmts[1] else {
        panic!("{:?}", stmts[1])
    };
    let Expr::Binary {
        op: BinOp::Mul,
        left,
        right,
        ..
    } = value
    else {
        panic!("{value:?}")
    };
    assert!(matches!(&**left, Expr::Binary { op: BinOp::Add, .. }));
    assert_eq!(path_text(right), "c");
}

/// Legacy condition tests (`condition_precedence_is_not_then_and_then_or`,
/// `parentheses_group_a_condition`, `parentheses_around_arithmetic_still_compare`,
/// `not_wraps_a_comparison`, `condition_continues_on_the_next_line_after_and`):
/// one `if` expression tree in core, `and` binding over `or`.
#[test]
fn condition_shape_in_core_spelling() {
    let stmts = fn_body(
        "fn probe() {\nif a() or b() and c() {\nlet x = 1\n}\nif x == 1 and (y == 2 or not z()) {\n}\nif ((x + 1) * 2) > 3 and y == 1 {\n}\nif not x < 10 {\n}\nif a1() and\nb1() {\n}\n}\n",
    );
    // or over and: top is Or, right arm is And(a(), And(b(), c()))-shaped.
    let Stmt::If { cond, .. } = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    let Expr::Binary {
        op: BinOp::Or,
        right,
        ..
    } = cond
    else {
        panic!("{cond:?}")
    };
    assert!(
        matches!(&**right, Expr::Binary { op: BinOp::And, .. }),
        "{right:?}"
    );
    // parentheses group the or; `not` is a unary over the call.
    let Stmt::If { cond, .. } = &stmts[1] else {
        panic!("{:?}", stmts[1])
    };
    let Expr::Binary {
        op: BinOp::And,
        right,
        ..
    } = cond
    else {
        panic!("{cond:?}")
    };
    let Expr::Binary {
        op: BinOp::Or,
        right,
        ..
    } = &**right
    else {
        panic!("{right:?}")
    };
    assert!(
        matches!(&**right, Expr::Unary { not: true, .. }),
        "{right:?}"
    );
    // parenthesised arithmetic still compares: top And of two comparisons.
    let Stmt::If { cond, .. } = &stmts[2] else {
        panic!("{:?}", stmts[2])
    };
    let Expr::Binary {
        op: BinOp::And,
        left,
        right,
        ..
    } = cond
    else {
        panic!("{cond:?}")
    };
    assert!(
        matches!(&**left, Expr::Binary { op: BinOp::Gt, .. }),
        "{left:?}"
    );
    assert!(
        matches!(&**right, Expr::Binary { op: BinOp::Eq, .. }),
        "{right:?}"
    );
    // `not` wraps the comparison (legacy spelling kept as-is).
    let Stmt::If { cond, .. } = &stmts[3] else {
        panic!("{:?}", stmts[3])
    };
    assert!(
        matches!(cond, Expr::Unary { not: true, expr, .. } if matches!(&**expr, Expr::Binary { op: BinOp::Lt, .. })),
        "{cond:?}"
    );
    // a condition continues on the next line after `and`.
    let Stmt::If { cond, .. } = &stmts[4] else {
        panic!("{:?}", stmts[4])
    };
    assert!(
        matches!(cond, Expr::Binary { op: BinOp::And, .. }),
        "{cond:?}"
    );
}

/// Legacy `else_if_chain_parses` and the `if_else_chain` golden theme.
#[test]
fn else_if_chain_parses_in_core_spelling() {
    let stmts = fn_body(
        "fn probe() {\nif x < 1 {\nlet y = 1\n} else if x < 2 {\nlet y = 2\n} else {\nlet y = 3\n}\n}\n",
    );
    let Stmt::If {
        then, otherwise, ..
    } = &stmts[0]
    else {
        panic!("{:?}", stmts[0])
    };
    assert_eq!(then.len(), 1);
    let otherwise = otherwise.as_ref().expect("an else part");
    assert_eq!(otherwise.len(), 1, "{otherwise:?}");
    assert!(matches!(&otherwise[0], Stmt::If { .. }), "{otherwise:?}");
}

/// Legacy `comments_and_wrapped_arguments`: only `//` comments and wrapped
/// call arguments port. `#` / `/* */` comments and a line continuing inside
/// a parenthesised expression (legacy `a_line_continues_inside_parentheses`)
/// do not (K10); both are pinned as core errors here.
#[test]
fn comments_and_wrapped_lines_in_core_spelling() {
    let stmts = fn_body("// lead\nfn probe() { // trailing\nf(a,\n b)\nlet x = (a + b) * c\n}\n");
    assert!(
        matches!(&stmts[0], Stmt::Call(call) if call.args.len() == 2),
        "{:?}",
        stmts[0]
    );
    let Stmt::Let { value, .. } = &stmts[1] else {
        panic!("{:?}", stmts[1])
    };
    assert!(
        matches!(value, Expr::Binary { op: BinOp::Mul, left, .. } if matches!(&**left, Expr::Binary { op: BinOp::Add, .. })),
        "{value:?}"
    );
    assert!(!err("fn probe() {\nlet x = (a\n + b) * c\n}\n").is_empty());
    assert!(!err("/* block */ fn probe() {\n}\n").is_empty());
    assert!(!err("# comment\nfn probe() {\n}\n").is_empty());
}

/// Legacy `negative_numbers_and_locals` / `negative_and_big_ints_in_calls`
/// (small values only; the `i64` extremes are K9).
#[test]
fn negative_numbers_in_core_spelling() {
    let stmts = fn_body("fn probe() {\nf(-5)\nlet x = -5\n}\n");
    let Stmt::Call(call) = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    assert!(
        matches!(&call.args[0], Expr::Unary { neg: true, expr, .. } if number(expr) == 5000),
        "{:?}",
        call.args[0]
    );
    let Stmt::Let { value, .. } = &stmts[1] else {
        panic!("{:?}", stmts[1])
    };
    assert!(matches!(value, Expr::Unary { neg: true, .. }), "{value:?}");
}

/// Legacy `every_reads_a_day_an_hour_or_a_number_of_hours` and the
/// `every_day` golden theme: core durations (`1 day`, `0.5 hours`).
#[test]
fn every_intervals_in_core_spelling() {
    let file = ok(
        "var n = 0\nevery 1 day {\nn += 1\n}\nevery 1 hour {\nn += 1\n}\nevery 6 hours {\nn += 1\n}\nevery 0.5 hours {\nn += 1\n}\n",
    );
    let read: Vec<(i64, TimeUnit)> = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Every {
                period: Expr::Duration { milli, unit, .. },
                ..
            } => Some((*milli, *unit)),
            _ => None,
        })
        .collect();
    assert_eq!(
        read,
        [
            (1000, TimeUnit::Day),
            (1000, TimeUnit::Hour),
            (6000, TimeUnit::Hour),
            (500, TimeUnit::Hour)
        ]
    );
}

/// Legacy `troop_reads_the_new_id_the_copied_one_and_its_field_lines`, the
/// `troop_like` / `item_like` / `town_like` goldens, and the core twin
/// already proven by `migrate_locks.rs`: `new <kind>` with `name = value`.
#[test]
fn new_record_like_in_core_spelling() {
    let file = ok(
        "new troop elite_crossbowman like swadian_crossbowman {\nname = \"Elite Crossbowman\"\nlevel = 22\nagility = 18\n}\nnew town riverhold like praven {\nname = \"Riverhold\"\ninitial_coordinates = (35, -12)\n}\n",
    );
    let Item::NewRecord {
        kind,
        id,
        like,
        body,
        ..
    } = &file.items[0]
    else {
        panic!("{:?}", file.items[0])
    };
    assert_eq!(
        (kind.text.as_str(), id.text.as_str(), like.text.as_str()),
        ("troop", "elite_crossbowman", "swadian_crossbowman")
    );
    let fields: Vec<&str> = body.iter().map(|(name, _)| name.text.as_str()).collect();
    assert_eq!(fields, ["name", "level", "agility"]);
    assert!(
        matches!(&body[0].1, Expr::Text { parts, .. } if parts.len() == 1 && matches!(&parts[0], TextPart::Literal(s) if s == "Elite Crossbowman"))
    );
    assert_eq!(number(&body[1].1), 22000);
    let Item::NewRecord {
        kind,
        id,
        like,
        body,
        ..
    } = &file.items[1]
    else {
        panic!("{:?}", file.items[1])
    };
    assert_eq!(
        (kind.text.as_str(), id.text.as_str(), like.text.as_str()),
        ("town", "riverhold", "praven")
    );
    let fields: Vec<&str> = body.iter().map(|(name, _)| name.text.as_str()).collect();
    assert_eq!(fields, ["name", "initial_coordinates"]);
}

/// Legacy `new_record_with_or_without_text` and the `new_menu` golden:
/// core `menu NAME { text = ...; option ID "..." when ... { } }`.
/// The legacy `before north` placement clause has no in-menu core form (K8).
#[test]
fn new_menu_in_core_spelling() {
    let file = ok(
        "menu uw_ask {\ntext = \"Where are you from?\"\non enter {\nlet x = 0\n}\noption north \"From the north.\" when asked == 0 {\nlet x = 1\n}\noption south \"From the south.\" {\nlet x = 2\n}\n}\nmenu uw_other {\ntext = \"Other?\"\n}\n",
    );
    let Item::Menu {
        name,
        handlers,
        options,
        ..
    } = &file.items[0]
    else {
        panic!("{:?}", file.items[0])
    };
    assert_eq!(name.text, "uw_ask");
    assert_eq!(handlers.len(), 1);
    let enter_parts: Vec<&str> = handlers[0]
        .event
        .parts
        .iter()
        .map(|p| p.text.as_str())
        .collect();
    assert_eq!(enter_parts, ["enter"]);
    assert_eq!(handlers[0].body.len(), 1);
    let ids: Vec<&str> = options.iter().map(|o| o.id.text.as_str()).collect();
    assert_eq!(ids, ["north", "south"]);
    assert!(
        options[0]
            .when
            .as_ref()
            .is_some_and(|w| matches!(w, Expr::Binary { op: BinOp::Eq, .. }))
    );
    assert!(options[1].when.is_none());
    let Item::Menu { name, options, .. } = &file.items[1] else {
        panic!("{:?}", file.items[1])
    };
    assert_eq!(name.text, "uw_other");
    assert!(options.is_empty());
}

/// Legacy `override_with_a_full_id_has_no_kind`, `a_record_override_body_is_fields`,
/// `parses_the_praven_example` (menu part) and the `override_menu_enter` /
/// `faction_override` / `skill_override` golden themes.
#[test]
fn override_forms_in_core_spelling() {
    let file = ok(
        "override menu.start_phase_2 \"New text\"\noverride troop.swadian_recruit {\nagility 18\nname \"Recruit\"\n}\nvar asked = 0\noverride menu.start_phase_2 {\nnative(1)\n}\n",
    );
    let Item::Override {
        target,
        text,
        record,
        ..
    } = &file.items[0]
    else {
        panic!("{:?}", file.items[0])
    };
    let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(parts, ["menu", "start_phase_2"]);
    assert!(matches!(text, Some(Expr::Text { .. })));
    assert!(record.is_none());
    let Item::Override { target, record, .. } = &file.items[1] else {
        panic!("{:?}", file.items[1])
    };
    let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(parts, ["troop", "swadian_recruit"]);
    let record = record.as_deref().expect("kit-layout record body");
    assert!(
        record.contains("agility 18") && record.contains("name \"Recruit\""),
        "{record}"
    );
    let Item::Override { target, body, .. } = &file.items[3] else {
        panic!("{:?}", file.items[3])
    };
    let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(parts, ["menu", "start_phase_2"]);
    assert!(body.as_ref().is_some_and(|b| !b.is_empty()));
}

/// Legacy `parses_the_praven_example` (hook part) and the `hook_append`
/// golden: core `on game.start { ... }` with a declared global.
#[test]
fn on_game_start_in_core_spelling() {
    let file = ok("var g_x = 0\non game.start {\ng_x = 1\ndisplay_message(\"@hi\")\n}\n");
    let Item::On { event, body, .. } = &file.items[1] else {
        panic!("{:?}", file.items[1])
    };
    let parts: Vec<&str> = event.parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(parts, ["game", "start"]);
    assert_eq!(body.len(), 2);
    assert!(
        matches!(&body[0], Stmt::Assign { place, .. } if place.parts.len() == 1 && place.parts[0].text == "g_x")
    );
    assert!(
        matches!(&body[1], Stmt::Call(call) if path_text(&Expr::Path(call.callee.clone())) == "display_message")
    );
}

/// Legacy `parse_block_reads_statements` + the `structured.rs` loop print
/// (`for :i in range(0, 3)`): core range form only (K2/K3).
#[test]
fn for_range_in_core_spelling() {
    let stmts = fn_body("fn probe() {\nfor i in 0..3 {\nchange_screen_map()\n}\n}\n");
    let Stmt::For {
        var, iter, body, ..
    } = &stmts[0]
    else {
        panic!("{:?}", stmts[0])
    };
    assert_eq!(var.text, "i");
    let Expr::Tuple { items, .. } = iter else {
        panic!("{iter:?}")
    };
    assert_eq!(items.len(), 2);
    assert_eq!(number(&items[0]), 0);
    assert_eq!(number(&items[1]), 3000);
    assert_eq!(body.len(), 1);
}

/// Legacy `flagged_call_names` (`neg|eq(a, b)`): core raw spelling `ms { }`.
#[test]
fn flagged_raw_op_in_ms_spelling() {
    let stmts = fn_body("fn probe() {\nms {\n(neg|eq, 1, 2)\n}\n}\n");
    let Stmt::Ms { ops, .. } = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].name, "eq");
    assert!(ops[0].neg);
    assert_eq!(ops[0].args.len(), 2);
}

/// Legacy `pasted_text_reads_the_same`: the CRLF/tab parts port; curly-quote
/// string delimiters, NBSP scanning and the `mod` line do not (K10).
#[test]
fn pasted_text_in_core_spelling() {
    let plain = "fn probe() {\n    f(\"hi\")\n}\n";
    let pasted = plain.replace('\n', "\r\n").replace("    ", "\t");
    let a = ok(&pasted);
    let b = ok(plain);
    assert_eq!(a.items.len(), b.items.len());
    let curly = plain.replace("\"hi\"", "\u{201c}hi\u{201d}");
    assert!(
        !err(&curly).is_empty(),
        "curly quotes are not core string delimiters"
    );
}

/// Adversarial subset (K9): the shapes, at moderate scale, that the core
/// parser must refuse cleanly instead of overflowing. Legacy codes
/// (`E0100`...) have no core twin (K6), so only failure is asserted.
#[test]
fn deep_nesting_is_an_error_not_a_crash_in_core() {
    let deep_blocks = format!(
        "fn probe() {{\n{}{}}}\n",
        "if x == 1 {\n".repeat(200),
        "}\n".repeat(200)
    );
    assert!(!err(&deep_blocks).is_empty());
    let deep_nots = format!(
        "fn probe() {{\nif {}x == 1 {{\n}}\n}}\n",
        "not ".repeat(5_000)
    );
    assert!(!err(&deep_nots).is_empty());
    let deep_parens = format!(
        "fn probe() {{\nlet x = {}1{}\n}}\n",
        "(".repeat(5_000),
        ")".repeat(5_000)
    );
    assert!(!err(&deep_parens).is_empty());
    // ordinary nesting below the core budget still parses
    let shallow = format!(
        "fn probe() {{\n{}let x = 1\n{}}}\n",
        "if x == 1 {\n".repeat(20),
        "}\n".repeat(20)
    );
    assert_eq!(ok(&shallow).items.len(), 1);
}

/// Adversarial subset: unterminated and bad inputs are errors (K6/K9).
#[test]
fn unterminated_and_bad_inputs_are_core_errors() {
    for text in [
        "fn probe() {\nf(\"abc\n}\n",
        "fn probe() {\nf(\"abc\\q\")\n}\n",
        "}\n",
        "fn probe() {\nf(\u{0})\n}\n",
        "fn f(",
        "every",
        "on game.start {\n",
    ] {
        assert!(!err(text).is_empty(), "should fail: {text:?}");
    }
    // emoji inside a string is content, not a bad token
    assert_eq!(ok("fn probe() {\nf(\"\u{1f600}\")\n}\n").items.len(), 1);
    // divergent from the legacy bad-token error (K10): an overflowing
    // number saturates to i64::MAX milli in the core lexer
    let stmts = fn_body("fn probe() {\nf(9223372036854775808)\n}\n");
    let Stmt::Call(call) = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    assert_eq!(number(&call.args[0]), i64::MAX);
    // likewise, a tuple is a first-class core value where the legacy
    // parser refused `(1, 2)` in an expression
    let stmts = fn_body("fn probe() {\nlet x = (1, 2)\n}\n");
    let Stmt::Let { value, .. } = &stmts[0] else {
        panic!("{:?}", stmts[0])
    };
    assert!(
        matches!(value, Expr::Tuple { items, .. } if items.len() == 2),
        "{value:?}"
    );
}
