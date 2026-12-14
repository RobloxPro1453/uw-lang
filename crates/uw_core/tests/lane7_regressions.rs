//! Lane-7 cleanup regressions: lexer saturation and unicode words, parser nesting limits (no stack
//! overflow on deeply nested input), lock-file round-trips, and the viewer's bare-local objects.

use uw_core::lex::{lex, Tok};
use uw_core::native_lock::NativeLock;
use uw_core::slots::SlotLock;
use uw_core::view::Viewer;
use uw_core::{parse, Arg, Op};

mod common;
use common::atlas;

fn first_tok(src: &str) -> Tok {
    lex("t.uw", src).0.into_iter().next().map(|t| t.tok).expect("a token")
}

#[test]
fn a_huge_number_saturates_instead_of_becoming_zero() {
    // Before: the integer part overflowed `i64` parsing and silently read as 0 (500 with a fraction).
    assert_eq!(first_tok("99999999999999999999999999"), Tok::Num(i64::MAX));
    assert_eq!(first_tok("99999999999999999999999999.5"), Tok::Num(i64::MAX));
    assert_eq!(first_tok("99999999999999999999999999%"), Tok::Percent(i64::MAX / 1000));
    // Ordinary numbers are unchanged.
    assert_eq!(first_tok("12"), Tok::Num(12_000));
    assert_eq!(first_tok("0.5"), Tok::Num(500));
}

#[test]
fn fraction_digits_past_the_third_round_half_up() {
    // Before: digits past the third were silently cut (`0.1239` read as 123 milli even
    // though it is nearer 124). The fourth digit now rounds half up, like a percent does.
    assert_eq!(first_tok("0.1239"), Tok::Num(124));
    assert_eq!(first_tok("0.1234"), Tok::Num(123));
    assert_eq!(first_tok("0.1235"), Tok::Num(124));
    assert_eq!(first_tok("1.9999"), Tok::Num(2000));
    assert_eq!(first_tok("0.123"), Tok::Num(123));
}

#[test]
fn an_oversized_literal_clamps_with_a_warning_not_silence() {
    let (toks, errors, warnings) = lex("t.uw", "99999999999999999999999999");
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(toks[0].tok, Tok::Num(i64::MAX));
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("too large"), "{}", warnings[0].message);
    // An ordinary literal warns about nothing.
    let (_, _, warnings) = lex("t.uw", "12.5");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn lock_numbers_past_the_ceiling_are_refused_not_wrapped() {
    // Before: only the lower bound was checked, so `i64::MAX` slot/fid values overflowed
    // the `base + len` overlap sums and the fid/generation increments — a panic in debug,
    // a silently bypassed overlap check in release.
    let err = SlotLock::parse("[agent]\na = 9223372036854775807\n").unwrap_err();
    assert!(err.contains("stop at"), "{err}");

    let store = "[schema]\nformat = 2\n\n[store]\nslots = 5\n\"troop.x\" = { store = 0, base = 9223372036854775807, len = 5, reserved = 5 }\n";
    let err = SlotLock::parse(store).unwrap_err();
    assert!(err.contains("stop at"), "{err}");

    let flows = "[f]\nx = { fid = 9223372036854775807, gen = 1, fingerprint = \"aa11\" }\n";
    let err = uw_core::flows_lock::FlowsLock::parse(flows).unwrap_err();
    assert!(err.contains("stop at"), "{err}");
    let flows = "[f]\nx = { fid = 1, gen = 9223372036854775807, fingerprint = \"aa11\" }\n";
    let err = uw_core::flows_lock::FlowsLock::parse(flows).unwrap_err();
    assert!(err.contains("stop at"), "{err}");
}

#[test]
fn the_deepest_legal_trees_lower_without_aborting() {
    // The parser admits 1024-deep trees (two full spine chains); the lowering walk used to
    // overflow the stack on them (depth ~350-400 on a 2 MiB debug thread, less composed
    // inside blocks). The lowering entry now runs on a big stack, so the deepest legal
    // trees lower instead of aborting the process.
    let atlas = atlas();
    let data = uw_core::lower::CoreData::builtin().expect("builtin data loads");
    let legal_deep = format!("fn f() {{ let x = 1{}+1{} }}", "*1".repeat(511), "+1".repeat(511));
    let file = parse("main", "t.uw", &legal_deep).expect("the deepest legal spine parses");
    assert!(uw_core::lower::lower(&[file], &atlas, &data).is_ok(), "a 1022-deep spine lowers");

    // The composed case: a full legal spine (tree depth ~1022 built by looping, not
    // syntactic nesting) inside 30 nested blocks — statement-walk frames plus the deep
    // expression walk together.
    let mut blocks = String::from("fn f() {\n");
    for _ in 0..30 {
        blocks.push_str("if true {\n");
    }
    blocks.push_str("let x = 1");
    blocks.push_str(&"*1".repeat(511));
    blocks.push_str(&"+1".repeat(511));
    blocks.push_str("\n");
    for _ in 0..30 {
        blocks.push_str("}\n");
    }
    blocks.push_str("}\n");
    let file = parse("main", "t.uw", &blocks).expect("deep-in-blocks parses");
    assert!(uw_core::lower::lower(&[file], &atlas, &data).is_ok(), "deep spine inside 30 blocks lowers");
}

#[test]
fn an_overflowing_constant_fold_is_an_error_not_a_wrap() {
    let atlas = atlas();
    let data = uw_core::lower::CoreData::builtin().expect("builtin data loads");
    let src = "fn f() { let x = 9999999999999 * 9999999999999 }";
    let file = parse("main", "t.uw", src).expect("parses");
    let err = uw_core::lower::lower(&[file], &atlas, &data).expect_err("the fold overflows i64");
    let messages: Vec<String> = err.iter().map(|e| e.message.clone()).collect();
    assert!(messages.iter().any(|m| m.contains("too large for the engine")), "{messages:?}");
}

#[test]
fn a_unicode_word_is_one_word() {
    // Before: `şehir` lexed as an unknown character plus the word `ehir`.
    let (toks, errors, _) = lex("t.uw", "let şehir = 1");
    assert!(errors.is_empty(), "{errors:?}");
    assert!(toks.iter().any(|t| t.tok == Tok::Word("şehir".into())), "{toks:?}");
    // And it parses as a name.
    assert!(parse("main", "t.uw", "fn f() { let şehir = 1 }").is_ok());
}

fn parse_err(src: &str) -> String {
    match parse("main", "t.uw", src) {
        Ok(_) => panic!("expected a parse error for {src:.40}…"),
        Err(errors) => errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n"),
    }
}

#[test]
fn deeply_nested_input_is_refused_not_a_crash() {
    // Each of these overflowed the stack before the nesting limits existed.
    let parens = format!("fn f() {{ let x = {}1{} }}", "(".repeat(2000), ")".repeat(2000));
    assert!(parse_err(&parens).contains("nested too deeply"), "parens");

    let nots = format!("fn f() {{ let x = {}true }}", "not ".repeat(2000));
    assert!(parse_err(&nots).contains("nested too deeply"), "nots");

    let calls = format!("fn f() {{ let x = {}g(1){} }}", "h(".repeat(500), ")".repeat(500));
    assert!(parse_err(&calls).contains("nested too deeply"), "calls");

    let chain = format!("fn f() {{ let x = {} }}", "1+".repeat(5000) + "1");
    assert!(parse_err(&chain).contains("nested too deeply"), "binary chain");

    let mut blocks = String::from("fn f() {\n");
    for _ in 0..200 {
        blocks.push_str("if true {\n");
    }
    for _ in 0..200 {
        blocks.push_str("}\n");
    }
    blocks.push_str("}\n");
    assert!(parse_err(&blocks).contains("nested too deeply"), "blocks");
}

#[test]
fn ordinary_nesting_still_parses() {
    let parens = format!("fn f() {{ let x = {}1{} }}", "(".repeat(40), ")".repeat(40));
    assert!(parse("main", "t.uw", &parens).is_ok());

    // A long `and` chain is a flat spine, not recursion: hundreds of terms stay fine.
    let chain = format!("fn f() {{ let x = {} }}", "true and ".repeat(200) + "true");
    assert!(parse("main", "t.uw", &chain).is_ok());

    let mut blocks = String::from("fn f() {\n");
    for _ in 0..20 {
        blocks.push_str("if true {\n");
    }
    for _ in 0..20 {
        blocks.push_str("}\n");
    }
    blocks.push_str("}\n");
    assert!(parse("main", "t.uw", &blocks).is_ok());
}

#[test]
fn composed_chains_through_parentheses_are_refused_not_built() {
    // The composed-depth hole (the `uw_syntax` W8 fix, mirrored here): one parenthesis level holds a
    // legal 400-operator chain and the *next* level wraps that whole tree again, so the built tree is
    // ~90 * 400 deep while every single chain and every parenthesis level is legal on its own. Parsing
    // succeeded before; dropping or walking that tree recursed off the stack.
    let mul = format!("fn f() {{ let x = {}1{} }}", "(".repeat(90), ("*1".repeat(400) + ")").repeat(90));
    assert!(parse_err(&mul).contains("nested too deeply"), "composed `*` chains");

    let add = format!("fn f() {{ let x = {}1{} }}", "(".repeat(90), ("+1".repeat(400) + ")").repeat(90));
    assert!(parse_err(&add).contains("nested too deeply"), "composed `+` chains");

    // Negation composed the same way: -( -( ...(1 * 1...) * 1...) ).
    let neg = format!("fn f() {{ let x = {}1{} }}", "-(".repeat(40), ("*1".repeat(400) + ")").repeat(40));
    assert!(parse_err(&neg).contains("nested too deeply"), "composed `-`/chain nesting");

    // Legal composed depth still parses: two levels of 200 muls, and one full chain under another
    // (a 511-`*` first term inside 511 `+` wraps is a 1022-deep spine — the bound is two full
    // 512-chains, so plain precedence compositions stay legal).
    let ok = format!("fn f() {{ let x = {}1{} }}", "(".repeat(2), ("*1".repeat(200) + ")").repeat(2));
    assert!(parse("main", "t.uw", &ok).is_ok(), "composed depth 400 parses");
    let flat = format!("fn f() {{ let x = 1{}+1{} }}", "*1".repeat(511), "+1".repeat(511));
    assert!(parse("main", "t.uw", &flat).is_ok(), "one full `*` chain under a full `+` chain parses");
    let past = format!("fn f() {{ let x = 1{} }}", "*1".repeat(600));
    assert!(parse_err(&past).contains("nested too deeply"), "a single chain past the spine limit");
}

#[test]
fn deeply_nested_records_and_else_if_chains_are_refused_not_a_crash() {
    // A sub-record inside a sub-record recursed through `record_literal` with no guard at all.
    let mut record = String::from("new troop x like y {\n  level = ");
    for _ in 0..200 {
        record.push_str("{ level = ");
    }
    record.push('1');
    for _ in 0..200 {
        record.push_str(" }");
    }
    record.push_str("\n}\n");
    assert!(parse_err(&record).contains("nested too deeply"), "nested sub-records");

    // An `else if` chain recurses straight through `if_stmt` with no block in between.
    let mut chain = String::from("fn f() { if true { }");
    for _ in 0..200 {
        chain.push_str(" else if true { }");
    }
    chain.push_str(" }\n");
    assert!(parse_err(&chain).contains("nested too deeply"), "else-if chain");
}

#[test]
fn adversarial_inputs_are_refused_on_a_two_mib_thread() {
    // The test harness thread is not the only stack UW parses on: worker threads run on 2 MiB.
    // Every adversarial shape (deep recursion, composed chains, deep blocks — and the worst
    // composition, deep blocks around a legal-looking deep expression) inside one.
    let parens = format!("fn f() {{ let x = {}1{} }}", "(".repeat(2000), ")".repeat(2000));
    let composed = format!("fn f() {{ let x = {}1{} }}", "(".repeat(90), ("*1".repeat(400) + ")").repeat(90));
    let mut blocks = String::from("fn f() {\n");
    for _ in 0..200 {
        blocks.push_str("if true {\n");
    }
    blocks.push_str("let x = ");
    blocks.push_str(&"(".repeat(200));
    blocks.push('1');
    blocks.push_str(&")".repeat(200));
    blocks.push('\n');
    for _ in 0..200 {
        blocks.push_str("}\n");
    }
    blocks.push_str("}\n");
    let legal_deep = format!("fn f() {{ let x = 1{}+1{} }}", "*1".repeat(511), "+1".repeat(511));
    let inputs = [parens, composed, blocks, legal_deep];
    let expected_ok = [false, false, false, true];
    let joined = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            inputs
                .iter()
                .map(|src| parse("main", "t.uw", src).is_ok())
                .collect::<Vec<_>>()
        })
        .expect("spawn the 2 MiB probe thread")
        .join()
        .expect("the 2 MiB thread finished (it did not overflow)");
    assert_eq!(joined, expected_ok);
}

#[test]
fn slot_lock_refuses_negative_slots_and_round_trips_quoted_names() {
    assert!(SlotLock::parse("[agent]\na = -5\n").is_err());

    // Before: `to_text` wrote keys bare, so a quoted name in a hand-written lock could not be read back.
    let lock = SlotLock::parse("[\"my kind\"]\n\"a b\" = 3\n").expect("quoted keys parse");
    let text = lock.to_text();
    let again = SlotLock::parse(&text).expect("the written lock reads back");
    assert_eq!(again.get("my kind", "a b"), Some(3));
    assert_eq!(again, lock);
}

#[test]
fn native_lock_writes_a_fingerprint_it_cannot_misquote() {
    // Before: a fingerprint containing a quote was written raw, producing a lock no TOML reader could parse.
    let mut lock = NativeLock::new();
    lock.grow([("scripts", "a", "not\"sha1")]);
    let text = lock.to_text();
    let err = NativeLock::parse(&text).unwrap_err();
    assert!(err.contains("not a sha1 fingerprint"), "the TOML itself parsed, only the fingerprint is refused: {err}");
}

#[test]
fn the_viewer_writes_an_action_on_a_bare_local() {
    // Before: `line` refused a bare local object while `condition` allowed it.
    let viewer = Viewer::new();
    let native = Op {
        name: "troop_raise_attribute".into(),
        args: vec![Arg::Local(":t".into()), Arg::Name("ca_strength".into()), Arg::Int(3)],
        neg: false,
        this_or_next: false,
    };
    assert_eq!(viewer.line(&atlas(), &native).as_deref(), Some("t.raise_attribute(ca.strength, 3)"));
    // A dotted object of the wrong kind is still refused.
    let wrong = Op {
        args: vec![Arg::Name("p_town_6".into()), Arg::Name("ca_strength".into()), Arg::Int(3)],
        ..native
    };
    assert_eq!(viewer.line(&atlas(), &wrong), None);
}
