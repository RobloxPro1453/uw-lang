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
fn a_unicode_word_is_one_word() {
    // Before: `şehir` lexed as an unknown character plus the word `ehir`.
    let (toks, errors) = lex("t.uw", "let şehir = 1");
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
