//! Adversarial limits for the `.uw` parser: deeply nested / composed / huge
//! inputs and unterminated or NUL-containing text must produce a
//! `Diagnostic`, never a panic, abort (stack overflow) or hang.
//!
//! The parser's own guards are `MAX_DEPTH` (100, block / `not` / unary /
//! parenthesis recursion) and `MAX_CHAIN_TERMS` (512, one `a + a + ...` or
//! `a * a * ...` chain) in `src/lib.rs`. These tests also cover the cases
//! those guards do not spell out: flat huge token counts (which must stay
//! linear and parse), EOF right after lookahead keywords, and expression
//! trees whose *composed* depth (a 400-term chain — legal on its own —
//! inside each of ~90 parenthesis levels) would overflow the stack when
//! the tree is dropped
//! or walked by a reader.

use uw_syntax::{
    parse, parse_block, Item, Member, Stmt, E0100_UNEXPECTED, E0101_UNCLOSED, E0102_STRAY_CLOSE,
    E0103_BAD_TOKEN,
};

fn block_err(text: &str) -> (String, String) {
    match parse_block(text) {
        Ok(stmts) => panic!("expected an error, parsed {} statements", stmts.len()),
        Err(d) => (d.code.to_string(), d.message),
    }
}

fn block_err_code(text: &str) -> String {
    block_err(text).0
}

fn file_err(text: &str) -> (String, String) {
    match parse(text) {
        Ok(file) => panic!("expected an error, parsed {} items", file.items.len()),
        Err(d) => (d.code.to_string(), d.message),
    }
}

#[test]
fn deeply_nested_blocks_conditions_and_unary_are_errors_not_crashes() {
    // Blocks nested through three different statement kinds.
    let text = format!("{}{}", "if $a == 1 {\n".repeat(20_000), "}\n".repeat(20_000));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "deep `if` blocks: {msg}");

    let text = format!("{}{}", "attempt {\n".repeat(10_000), "}\n".repeat(10_000));
    assert!(parse_block(&text).is_err(), "deep `attempt` blocks");

    let text = format!(
        "{}{}",
        "for :i in range(0, 1) {\n".repeat(10_000),
        "}\n".repeat(10_000)
    );
    assert!(parse_block(&text).is_err(), "deep `for` blocks");

    // `not` chains, grouped-condition parentheses, arithmetic parentheses.
    let text = format!("if {} $a == 1 {{}}", "not ".repeat(50_000));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "deep `not`: {msg}");
    assert!(msg.contains("too deeply"), "{msg}");

    let text = format!("if {} $a == 1 {} {{}}", "(".repeat(50_000), ")".repeat(50_000));
    assert!(parse_block(&text).is_err(), "deep grouped-condition parentheses");

    let text = format!(":x = {}1{}", "(".repeat(50_000), ")".repeat(50_000));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "deep expression parentheses: {msg}");

    let text = format!(":x = {}1", "-".repeat(50_000));
    assert!(parse_block(&text).is_err(), "deep unary `-` chain");

    // Mixed `not (` nests through both guards at once.
    let text = format!("if {}$a == 1{} {{}}", "not (".repeat(20_000), ")".repeat(20_000));
    assert!(parse_block(&text).is_err(), "deep mixed `not (`");

    // Ordinary nesting far below the bound still parses.
    let mut text = String::from("if not not $a == 1 {\n");
    for _ in 0..40 {
        text.push_str("if $b == 2 {\n");
    }
    text.push_str(":x = (((-1)))\n");
    for _ in 0..40 {
        text.push_str("}\n");
    }
    text.push_str("}\n");
    assert!(parse_block(&text).is_ok(), "40 nested blocks parse");
    assert!(parse_block("if not not not not $a == 1 {}\n").is_ok(), "short `not` chain parses");
}

#[test]
fn composed_expression_chains_do_not_build_an_unbounded_tree() {
    // The composed-depth hole: one parenthesis level holds a near-maximum
    // chain (400 operators, under MAX_CHAIN_TERMS on its own), and the
    // chain counter resets per invocation, so at 90 levels the parser used
    // to build a ~36k-deep `Expr` tree. Parsing succeeded; dropping or
    // walking that tree recursed ~36k frames (stack-overflow abort).
    let text = format!(":x = {}1{}", "(".repeat(90), ("*1".repeat(400) + ")").repeat(90));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "composed `*` chains: {msg}");
    assert!(msg.contains("too deeply"), "{msg}");

    let text = format!(":x = {}1{}", "(".repeat(90), ("+1".repeat(400) + ")").repeat(90));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "composed `+` chains: {msg}");

    // Negation composed the same way: -( -( ...(1 * 1...) * 1...) ).
    let text = format!(":x = {}1{}", "-(".repeat(40), ("*1".repeat(400) + ")").repeat(40));
    assert!(parse_block(&text).is_err(), "composed `-`/chain nesting");

    // Legal composed depth (2 levels x 200 muls) and plain long chains parse.
    let text = format!(":x = {}1{}", "(".repeat(2), ("*1".repeat(200) + ")").repeat(2));
    assert!(parse_block(&text).is_ok(), "composed depth 400 parses");
    assert!(parse_block(&format!(":x = 1{}", "*1".repeat(400))).is_ok(), "400-term `*` chain parses");
    assert!(parse_block(&format!(":x = 1{}", "+1".repeat(400))).is_ok(), "400-term `+` chain parses");

    // Single chains far past MAX_CHAIN_TERMS are errors, via both loops.
    let text = format!(":x = 1{}", "+1".repeat(5_000));
    let (code, msg) = block_err(&text);
    assert_eq!(code, E0100_UNEXPECTED, "long `+` chain: {msg}");
    let text = format!(":x = 1{}", "*1".repeat(5_000));
    assert!(parse_block(&text).is_err(), "long `*` chain");

    // The same composed tree as a condition operand (not only assignment).
    let text = format!("if {}1{} > 2 {{}}", "(".repeat(90), ("*1".repeat(400) + ")").repeat(90));
    assert!(parse_block(&text).is_err(), "composed chains in a condition");
}

#[test]
fn huge_flat_token_counts_parse_or_error_in_linear_time() {
    // Long flat `and` / `or` chains are Vecs, not deep trees.
    let text = format!("if {}f() {{}}", "f() and ".repeat(20_000));
    assert!(parse_block(&text).is_ok(), "20k-term `and` chain parses");

    let text = format!("require {}f()", "f() or ".repeat(20_000));
    assert!(parse_block(&text).is_ok(), "20k-term `or` chain parses");

    // Long else-if chains are one flat arms Vec.
    let mut text = String::from("if $a == 1 {\n}\n");
    for _ in 0..20_000 {
        text.push_str("else if $a == 2 {\n}\n");
    }
    text.push_str("else {\n}\n");
    assert!(parse_block(&text).is_ok(), "20k else-if arms parse");

    // Huge call argument lists, terminated and not.
    let text = format!("f({}1)", "1,".repeat(49_999));
    match parse_block(&text) {
        Ok(stmts) => {
            assert_eq!(stmts[0].as_call().unwrap().args.len(), 50_000);
        }
        Err(d) => panic!("50k call args should parse: {d:?}"),
    }
    let text = format!("f({}", "1,".repeat(50_000));
    assert_eq!(block_err_code(&text), E0101_UNCLOSED, "unterminated 50k-arg call");

    // A dotted name is one flat string.
    let text = format!(":x = {}a", "a.".repeat(50_000));
    match parse_block(&text) {
        Ok(stmts) => match &stmts[0] {
            Stmt::Assign { value: uw_syntax::Expr::Value(uw_syntax::Arg::Name(name)), .. } => {
                assert_eq!(name.text.len(), 100_001);
            }
            other => panic!("expected dotted-name assignment, got {other:?}"),
        },
        Err(d) => panic!("50k-dot name should parse: {d:?}"),
    }

    // Many statements / separators / comments.
    assert_eq!(parse_block(&"a()\n".repeat(20_000)).map(|s| s.len()), Ok(20_000));
    let text = format!("{}{}\n//{}", "\n".repeat(50_000), ";".repeat(50_000), "x".repeat(200_000));
    assert!(parse(&text).map(|f| f.items.len()) == Ok(0), "50k separators + huge comment parse");

    // A field value of 20k nested braces is record text, scanned flat.
    let text = format!("troop t like x {{\n  level {}\n}}\n", "{".repeat(20_000));
    match parse(&text) {
        Ok(file) => match &file.items[0] {
            Item::Like { fields, .. } => assert_eq!(fields[0].value.len(), 20_000),
            other => panic!("expected a copy item, got {other:?}"),
        },
        Err(d) => panic!("20k-brace field value should parse: {d:?}"),
    }
}

#[test]
fn unterminated_strings_tuples_and_calls_are_errors() {
    // Strings: at EOF, at a newline, trailing backslash, bad escape, curly quote.
    assert_eq!(block_err_code("f(\"abc"), E0101_UNCLOSED);
    assert_eq!(block_err_code("f(\"abc\n\")"), E0101_UNCLOSED);
    assert!(parse_block("f(\"abc\\").is_err(), "string ending in a backslash");
    assert_eq!(block_err_code("f(\"abc\\q\")"), E0103_BAD_TOKEN);
    assert_eq!(block_err_code("f(\u{201c}abc"), E0101_UNCLOSED);
    assert_eq!(block_err_code(":x = \"abc"), E0101_UNCLOSED);
    assert_eq!(block_err_code("f(\"abc\\"), E0103_BAD_TOKEN, "trailing backslash is a bad escape");

    // Parenthesised expressions / tuples.
    assert_eq!(block_err_code(":x = (1 + 2"), E0101_UNCLOSED);
    assert_eq!(block_err_code(":x = (1 + 2}"), E0101_UNCLOSED);
    assert_eq!(block_err_code(":x = (1, 2)"), E0100_UNEXPECTED);
    assert_eq!(block_err_code("if $a == (1 {}"), E0101_UNCLOSED);
    assert!(parse_block("if ($a == 1 {}").is_err(), "unterminated grouped condition");

    // Calls.
    assert_eq!(block_err_code("f(1, 2"), E0101_UNCLOSED);
    assert_eq!(block_err_code("f((1, 2))"), E0100_UNEXPECTED);
    assert_eq!(block_err_code("f(1, (2)"), E0100_UNEXPECTED);

    // `fn` parameter lists: a `{` where the next parameter is due is the
    // unclosed-`(` error; after a parameter it is "expected ',' or ')'".
    assert_eq!(file_err_code("fn f(:a, {}"), E0101_UNCLOSED);
    assert_eq!(file_err_code("fn f(:a, :b {}"), E0100_UNEXPECTED);
    assert_eq!(file_err_code("fn f(:a, :b"), E0100_UNEXPECTED);
    assert_eq!(file_err_code("fn f(:a :b) {}"), E0100_UNEXPECTED);

    // `area` corner tuples.
    assert_eq!(file_err_code("area a [(1, 2)"), E0100_UNEXPECTED);
    assert_eq!(file_err_code("area a [(1, 2]"), E0100_UNEXPECTED);
    assert_eq!(file_err_code("area a [(1, 2), (3, 4"), E0100_UNEXPECTED);
    assert!(parse("area a [(1, 2), (3, 4)]\n").is_ok(), "closed area list parses");

    // Dialog text running to EOF.
    assert_eq!(file_err_code("dialog t n {\n  player: \"hi }"), E0101_UNCLOSED);
}

fn file_err_code(text: &str) -> String {
    file_err(text).0
}

#[test]
fn nul_bytes_are_errors_wherever_they_hide() {
    // Bare NUL.
    let (code, msg) = file_err("\u{0}");
    assert_eq!(code, E0103_BAD_TOKEN);
    assert!(msg.contains("NUL"), "{msg}");

    // NUL mid-line points at the NUL byte.
    match parse_block("f(1\u{0}2)") {
        Ok(_) => panic!("NUL in a call should fail"),
        Err(d) => {
            assert_eq!(d.code, E0103_BAD_TOKEN);
            assert_eq!(d.span.start, 3, "span points at the NUL byte");
        }
    }

    // NUL inside a string, a line comment and a block comment: still an
    // error (the lexer must not silently swallow it as content).
    assert_eq!(block_err_code("f(\"a\u{0}b\")"), E0103_BAD_TOKEN);
    assert_eq!(block_err_code("// a\u{0}b\nf()"), E0103_BAD_TOKEN);
    assert_eq!(block_err_code("/* \u{0} */ f()"), E0103_BAD_TOKEN);

    // NUL right after a valid prefix.
    assert!(parse("mod m\u{0}").is_err(), "trailing NUL");
    assert!(parse("mod\u{0}m").is_err(), "NUL inside a keyword span");

    // Other control bytes outside strings/comments are bad tokens too.
    assert_eq!(block_err_code("f(\u{1})"), E0103_BAD_TOKEN);
    assert_eq!(block_err_code("f(\u{7f})"), E0103_BAD_TOKEN);
}

#[test]
fn eof_after_keywords_and_lookaheads_is_an_error_not_a_panic() {
    // Every prefix that ends right where a lookahead (peek past newlines,
    // `on enter` area scan, `copy_ahead`) reads on: EOF must be a clean
    // error, never an index panic.
    let files: Vec<String> = vec![
        "on".into(),
        "on enter".into(),
        format!("on enter{}", "\n".repeat(10_000)),
        "on enter ".into(),
        "override".into(),
        format!("override menu{}", "\n".repeat(10_000)),
        format!("override menu x{}", "\n".repeat(10_000)),
        "in".into(),
        format!("in menu{}", "\n".repeat(10_000)),
        "fn".into(),
        "fn f".into(),
        "fn f(".into(),
        "fn f(:a".into(),
        "every".into(),
        "every 6".into(),
        "save".into(),
        "save x =".into(),
        "dialog".into(),
        "dialog t".into(),
        "dialog t n {".into(),
        "area".into(),
        "area a".into(),
        "area a [".into(),
        "new".into(),
        "mod".into(),
    ];
    for text in &files {
        assert!(parse(text).is_err(), "EOF prefix should fail: {text:?}");
    }

    let blocks: Vec<String> = vec![
        "if".into(),
        "if not".into(),
        "for".into(),
        "attempt".into(),
        "require".into(),
        ":x =".into(),
        ":x = -".into(),
        "f(".into(),
        "f(1,".into(),
    ];
    for text in &blocks {
        assert!(parse_block(text).is_err(), "EOF block prefix should fail: {text:?}");
    }

    // Empty / whitespace-only input is a valid empty file, not an error.
    assert!(parse("").map(|f| f.items.is_empty()) == Ok(true));
    assert!(parse("\n\n  \n").map(|f| f.items.is_empty()) == Ok(true));
    assert!(parse_block("").map(|s| s.is_empty()) == Ok(true));
}

#[test]
fn integer_edges_are_errors_not_overflows() {
    assert!(parse_block("f(9223372036854775807)").is_ok(), "i64::MAX parses");
    assert!(parse_block("f(-9223372036854775808)").is_ok(), "i64::MIN parses");
    assert_eq!(block_err_code("f(9223372036854775808)"), E0103_BAD_TOKEN);
    assert_eq!(block_err_code("f(-9223372036854775809)"), E0103_BAD_TOKEN);
    let text = format!("f({})", "9".repeat(100_000));
    assert_eq!(block_err_code(&text), E0103_BAD_TOKEN, "100k-digit integer");
    assert!(parse_block(":x = - -9223372036854775808").is_ok(), "negated i64::MIN stays a Neg");
}

#[test]
fn many_anonymous_options_stay_unique_without_quadratic_scan() {
    // 1500 id-less options with the same text: ids must stay unique and
    // keep the `_2`, `_3` ... sequence, skipping ids taken explicitly.
    let mut text = String::from("override menu_x {\n  option uw_option_2 \"Explicit\" {}\n");
    for _ in 0..1500 {
        text.push_str("  option \"\u{2026}\" {}\n");
    }
    text.push_str("}\n");
    let file = parse(&text).expect("1500 anonymous options parse");
    let Item::Override { members, .. } = &file.items[0] else { panic!("not an override") };
    assert_eq!(members.len(), 1501);
    let ids: Vec<&str> = members
        .iter()
        .map(|m| match m {
            Member::Option { id, .. } => id.text.as_str(),
            other => panic!("not an option: {other:?}"),
        })
        .collect();
    assert_eq!(ids[0], "uw_option_2");
    assert_eq!(ids[1], "uw_option");
    assert_eq!(ids[2], "uw_option_3", "skips the explicitly taken _2");
    assert_eq!(ids[1500], "uw_option_1501");
    let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "all option ids unique");
}

#[test]
fn stray_closes_and_garbage_bytes_are_errors() {
    assert_eq!(block_err_code("}"), E0102_STRAY_CLOSE);
    let text = "}".repeat(10_000);
    assert_eq!(block_err_code(&text), E0102_STRAY_CLOSE, "first stray close reported");
    assert_eq!(file_err_code("mod m\n}\n"), E0102_STRAY_CLOSE);
    // Multi-byte garbage: spans are char boundaries, so this is an error,
    // never a slicing panic.
    assert!(parse_block("f(\u{1f600})").is_err(), "emoji as a value");
    assert!(parse_block("f(\u{e9})").is_err(), "non-ASCII letter as a value");
    assert!(parse_block(":x = \"\u{1f600}\u{e9}\"").is_ok(), "emoji inside a string parses");
}
