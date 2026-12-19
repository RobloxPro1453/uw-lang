mod common;

use common::leaf_text;
use uw_cst::syntax_kind::SyntaxKind;
use uw_cst::tree::comments;
use uw_cst::parse;

fn assert_lossless(source: &str) -> uw_cst::Parsed {
    let parsed = parse(source);
    assert_eq!(parsed.root.kind(), SyntaxKind::FILE);
    assert_eq!(parsed.root.text().to_string().as_bytes(), source.as_bytes());
    assert_eq!(leaf_text(&parsed.root).as_bytes(), source.as_bytes());
    parsed
}

#[test]
fn empty_and_trivia_only_files() {
    for source in [
        "",
        "\n",
        "\n\n\n",
        "\r\n",
        "\r",
        "   \t  ",
        "\u{feff}",
        "\u{feff}\r\n",
        "// only a comment",
        "// one\n// two\n",
        "\n  // spaced\n\n",
        "\r\n// crlf\r\n",
    ] {
        let parsed = assert_lossless(source);
        assert!(!parsed.has_errors(), "trivia-only source should parse cleanly: {source:?}");
        assert!(parsed.root.descendants().all(|n| n.kind() != SyntaxKind::ERROR));
    }
}

#[test]
fn byte_order_mark_crlf_and_lone_cr_are_preserved() {
    let source = "\u{feff}const X = 150%\r\n// not\nconst Y = 6 hours\rconst Z = 1\r\n";
    let parsed = assert_lossless(source);
    let text = parsed.root.text().to_string();
    assert!(text.starts_with('\u{feff}'));
    assert_eq!(text.matches("\r\n").count(), 2);
    assert_eq!(comments(&parsed.root), vec!["// not".to_string()]);
    let whitespace: Vec<String> = parsed
        .root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == SyntaxKind::WHITESPACE)
        .map(|t| t.text().to_string())
        .collect();
    assert!(whitespace.iter().any(|w| w == "\u{feff}"), "BOM stays a whitespace token");
    assert!(whitespace.iter().any(|w| w == "\r"), "lone CR stays whitespace");
}

#[test]
fn unicode_text_and_identifiers_are_lossless() {
    let source = "// Türkçe yorum 🌍\nconst ÖLÇÜ = 1\nconst Metin = \"Merhaba {ÖLÇÜ} 🌍 你好\"\n";
    let parsed = assert_lossless(source);
    assert!(!parsed.has_errors(), "diagnostics: {:?}", parsed.diagnostics);
    assert_eq!(comments(&parsed.root), vec!["// Türkçe yorum 🌍".to_string()]);
}

#[test]
fn unclosed_and_malformed_inputs_stay_lossless_with_error_nodes() {
    let cases: &[&str] = &[
        "const X = \"acik\n",
        "const X = \"acik",
        "fn f() {\n  let x = 1\n",
        "fn f() { let x = (1 + 2 }\n",
        "new troop.guard like troop.recruit {\n  level 1\n",
        "override troop.x { level 1",
        "screen S { on load {",
        "menu M { option a \"A\" {",
        "when true {\n every frame {\n",
        "class C max 4 {",
        "ms {\n (agent_set_speed_modifier, :a, 150)\n",
        "const X = #12\n",
        "const X = #GGGGGG\n",
        "const X = $ad\n",
        "const X = @ @@ ! ? ` ~ \\\n",
        "/* legacy comment */\n",
        "# legacy comment\n",
        "const X = 1 + + 2\n",
        "thissyntaxisnotvalid\n",
        "import\n",
        "import a..b\n",
        "let (a, b = f()\n",
        "fn f(a,: number) -> { }\n",
        "every { }\n",
        "new troop.x like troop.y { a = [1, 2 }\n",
    ];
    for source in cases {
        let parsed = assert_lossless(source);
        assert!(parsed.has_errors(), "expected diagnostics for {source:?}");
        assert!(
            parsed.root.descendants().any(|n| n.kind() == SyntaxKind::ERROR),
            "expected an ERROR node for {source:?}"
        );
    }
}

#[test]
fn deeply_nested_inputs_do_not_overflow_or_lose_bytes() {
    let parens = format!("fn f() {{\n  let x = {}1{}\n}}\n", "(".repeat(10_000), ")".repeat(10_000));
    let parsed = assert_lossless(&parens);
    assert!(parsed.has_errors());
    assert!(parsed.root.descendants().any(|n| n.kind() == SyntaxKind::ERROR));

    let braces = format!("fn f() {{\n{}", "if true {\n".repeat(10_000));
    let parsed = assert_lossless(&braces);
    assert!(parsed.has_errors());

    let records = format!("new troop.x {{ a = {}1{} }}\n", "[".repeat(5_000), "]".repeat(5_000));
    let parsed = assert_lossless(&records);
    assert!(parsed.has_errors());
}

#[test]
fn comments_and_spacing_inside_expressions_survive() {
    let source = "// baslik\nfn f(a: number) -> number {\n    // own line\n    let x = (a + // after plus\n        1) * 2 // trailing\n    return x // son\n}\n// dosya sonu";
    let parsed = assert_lossless(source);
    assert!(!parsed.has_errors(), "diagnostics: {:?}", parsed.diagnostics);
    assert_eq!(
        comments(&parsed.root),
        vec![
            "// baslik".to_string(),
            "// own line".to_string(),
            "// after plus".to_string(),
            "// trailing".to_string(),
            "// son".to_string(),
            "// dosya sonu".to_string(),
        ]
    );
}

#[test]
fn adjacent_constructs_and_dollar_escape_hatch_use_gaps() {
    let template = assert_lossless("new troop.guard_{i} like troop.recruit { level 1 }\n");
    assert!(!template.has_errors(), "diagnostics: {:?}", template.diagnostics);
    assert!(template.root.descendants().any(|n| n.kind() == SyntaxKind::RECORD_ID_TEMPLATE));

    let plain = assert_lossless("new troop.guard_ { level 1 }\n");
    assert!(!plain.has_errors(), "diagnostics: {:?}", plain.diagnostics);
    assert!(!plain.root.descendants().any(|n| n.kind() == SyntaxKind::RECORD_ID_TEMPLATE));

    let spaced = assert_lossless("new troop.guard_ {i}\n");
    assert!(spaced.has_errors(), "a separated `{{` is a record body, not an identity template");

    let dollar = assert_lossless("every frame {\n  ms {\n    (agent_set_speed_modifier, :a, $g)\n  }\n}\n");
    assert!(!dollar.has_errors(), "diagnostics: {:?}", dollar.diagnostics);
    let ms_args: Vec<String> = dollar
        .root
        .descendants()
        .filter(|n| n.kind() == SyntaxKind::MS_ARG)
        .map(|n| n.text().to_string())
        .collect();
    assert!(ms_args.iter().any(|a| a.trim() == "$g"), "ms args: {ms_args:?}");

    let dollar_spaced = assert_lossless("every frame {\n  ms {\n    (agent_set_speed_modifier, :a, $ g)\n  }\n}\n");
    assert!(dollar_spaced.has_errors(), "`$ g` is not a global argument");
}

#[test]
fn parser_never_panics_on_arbitrary_prefixes() {
    let seed = "\u{feff}// c\r\nimport a.b as c\nconst X = 150% + 6 hours\nfn f(a: agent) -> number {\n  let t = (1, \"x\")\n  if a.is_alive and not false {\n    ms { (neg|agent_set_speed_modifier, :a, 150) }\n  }\n  return 0\n}\n";
    // Every byte prefix and a set of cut points must parse losslessly.
    for (idx, _) in seed.char_indices() {
        let prefix = &seed[..idx];
        let parsed = assert_lossless(prefix);
        let _ = parsed.diagnostics.len();
    }
    let parsed = assert_lossless(seed);
    assert!(!parsed.has_errors(), "seed diagnostics: {:?}", parsed.diagnostics);
}
