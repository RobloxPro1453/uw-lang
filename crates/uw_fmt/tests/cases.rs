use uw_fmt::{FormatConfig, FormatRefusal, Indent, LineEnding, format_lines, format_text};

fn fmt_with(src: &str, cfg: &FormatConfig) -> String {
    let out = format_text(src, cfg).unwrap_or_else(|e| panic!("format failed: {e}\ninput: {src:?}"));
    let again = format_text(&out.text, cfg).unwrap_or_else(|e| panic!("second pass refused: {e}"));
    assert!(!again.changed, "second pass changed bytes:\nfirst:\n{}\nsecond:\n{}", out.text, again.text);
    assert_eq!(again.text, out.text);
    out.text
}

fn fmt(src: &str) -> String {
    fmt_with(src, &FormatConfig::default())
}

fn ast_of(src: &str) -> String {
    let file = uw_core::parse("t", "features/t.uw", src).unwrap_or_else(|e| panic!("parse failed: {e:?}\n{src:?}"));
    fn scrub(text: String) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find("Span { start: ") {
            out.push_str(&rest[..at]);
            let tail = &rest[at..];
            if let Some(close) = tail.find(" }") {
                out.push_str("Span { start: 0, end: 0, line: 0 }");
                rest = &tail[close + 2..];
            } else {
                out.push_str("Span { start: ");
                rest = &tail[14..];
            }
        }
        out.push_str(rest);
        out
    }
    scrub(format!("{:?}", (&file.items, &file.imports, &file.bindings, &file.warnings)))
}

fn fmt_same_ast(src: &str) -> String {
    let out = fmt(src);
    assert_eq!(ast_of(src), ast_of(&out), "formatted AST differs for input {src:?}\noutput:\n{out}");
    out
}

const LONG_IDENT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn atomic_spellings_keep_their_bytes() {
    let src = "const R=#3FA34D\nconst P=150%\nconst H=15 per second\nconst D=6 hours\nconst N=0.500\nconst S=\"Merhaba {ad} \\\"x\\\" \\n\"\nconst W=0.1239\nconst X=ad#2\nvar v: list[3] of number\n";
    let out = fmt_same_ast(src);
    assert!(out.contains("const R = #3FA34D\n"));
    assert!(out.contains("const P = 150%\n"));
    assert!(out.contains("const H = 15 per second\n"));
    assert!(out.contains("const D = 6 hours\n"));
    assert!(out.contains("const N = 0.500\n"));
    assert!(out.contains("const S = \"Merhaba {ad} \\\"x\\\" \\n\"\n"));
    assert!(out.contains("const W = 0.1239\n"));
    assert!(out.contains("const X = ad#2\n"));
    assert!(out.contains("var v: list[3] of number\n"));
}

#[test]
fn operators_unary_ranges_and_calls() {
    let src = "fn f(a:number,b:number)->number{\nlet c=(a+b)*2-(a-b)\nlet d=-1\nlet e=not(a==b)and a!=b or a<=b\nlet h=call( a , b , f(a,b) )\nif not c {\nreturn -d\n}\nreturn h+f(1,2)\n}\n";
    let out = fmt_same_ast(src);
    let expected = "fn f(a: number, b: number) -> number {\n    let c = (a + b) * 2 - (a - b)\n    let d = -1\n    let e = not (a == b) and a != b or a <= b\n    let h = call(a, b, f(a, b))\n    if not c {\n        return -d\n    }\n    return h + f(1, 2)\n}\n";
    assert_eq!(out, expected);
}

#[test]
fn record_override_and_templates() {
    let src = "new troop.c53_guard like swadian_recruit {\n  name=\"C53 Guard\"\n  attributes={level=12,agility=14}\n}\noverride troop.swadian_recruit { level   22\tname  =  \"x\"  }\nnew troop.guard_{i} like swadian_recruit {\n level 22\n}\n";
    let out = fmt_same_ast(src);
    assert!(out.contains("new troop.c53_guard like swadian_recruit {\n    name = \"C53 Guard\"\n    attributes = { level = 12, agility = 14 }\n}\n"), "{out}");
    assert!(out.contains("override troop.swadian_recruit { level   22\tname  =  \"x\"  }\n"), "raw record body must stay byte-for-byte: {out}");
    assert!(out.contains("new troop.guard_{i} like swadian_recruit {\n    level 22\n}\n"), "template adjacency and formatted new-record field: {out}");
}

#[test]
fn ms_block_keeps_raw_arguments_and_flags() {
    let src = "fn probe(a:agent){\nms{\n(agent_set_speed_modifier,a,120)\nset_fixed_point_multiplier(1000)\nneg|eq(a,0)\n(neg|this_or_next|eq,a,0)\n(assign,reg0,7)\n(assign,:dest,reg0)\n(assign,$g_cheat_mode,1)\n(dispatch, :x , $y )\n}\n}\n";
    let out = fmt_same_ast(src);
    assert!(out.contains("        (agent_set_speed_modifier, a, 120)\n"), "{out}");
    assert!(out.contains("        set_fixed_point_multiplier(1000)\n"), "{out}");
    assert!(out.contains("        neg|eq(a, 0)\n"), "{out}");
    assert!(out.contains("        (neg|this_or_next|eq, a, 0)\n"), "{out}");
    assert!(out.contains("        (assign, reg0, 7)\n"));
    assert!(out.contains("        (assign, :dest, reg0)\n"));
    assert!(out.contains("        (assign, $g_cheat_mode, 1)\n"));
    assert!(out.contains("        (dispatch, :x, $y)\n"), "{out}");
}

#[test]
fn comments_everywhere_survive_in_order() {
    let src = "// top\nfn f( a:number, // first\n b:number ) {\n// own   \nlet x=1//tight\nif x>0 and // why\n x<10 {\nreturn x // back\n}\n}\n";
    let out = fmt(src);
    let expected = "// top\nfn f(a: number, // first\n    b: number) {\n    // own   \n    let x = 1 //tight\n    if x > 0 and // why\n        x < 10 {\n        return x // back\n    }\n}\n";
    assert_eq!(out, expected);
    // Every comment survives byte for byte (including the trailing spaces), in source order.
    let mut at = 0usize;
    for comment in ["// top", "// first", "// own   ", "//tight", "// why", "// back"] {
        let found = out[at..].find(comment).unwrap_or_else(|| panic!("missing {comment:?} in {out:?}"));
        at += found + comment.len();
    }
}

#[test]
fn blank_lines_collapse_and_trim_after_braces() {
    let src = "\n\n\nconst A=1\n\n\n\nconst B=2\nfn f(){\n\n\nlet x=1\n\n\nreturn x\n\n}\n\n\n";
    let out = fmt(src);
    assert_eq!(out, "const A = 1\n\nconst B = 2\nfn f() {\n    let x = 1\n\n    return x\n}\n");
}

#[test]
fn comments_in_expressions_stay_put() {
    let src = "fn f(){\nlet x=call(\n// first\n1, // trailing\n// second\n2\n) // call end\nreturn x\n}\n";
    let out = fmt_same_ast(src);
    let expected_lines = [
        "fn f() {",
        "    let x = call(",
        "        // first",
        "        1, // trailing",
        "        // second",
        "        2",
        "    ) // call end",
        "    return x",
        "}",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), expected_lines);
}

#[test]
fn fmt_off_on_and_ignore_preserve_bytes() {
    let src = "fn f() {\n// uw fmt: off\n  let   x=1\nif x{\n// weird   \n}\n// uw fmt: on\nlet y=2\n// uw fmt: ignore\nlet   spaced  =  3  // raw\nlet z=4\n}\n";
    let out = fmt_same_ast(src);
    assert!(out.contains("// uw fmt: off\n  let   x=1\nif x{\n// weird   \n}\n// uw fmt: on\n"), "off region: {out}");
    assert!(out.contains("    let y = 2\n"), "formatted between: {out}");
    // The ignored statement keeps its own bytes; its trailing comment is outside the node and
    // is placed with the usual single space.
    assert!(out.contains("    // uw fmt: ignore\n    let   spaced  =  3 // raw\n"), "ignored item: {out}");
    assert!(out.contains("    let z = 4\n}\n"));
    // Unclosed off runs to EOF; an unknown directive is an ordinary comment.
    let src2 = "const A=1\n// uw fmt: off\nconst   B=2   // keep\n";
    let out2 = fmt(src2);
    assert_eq!(out2, "const A = 1\n// uw fmt: off\nconst   B=2   // keep\n");
    let src3 = "// uw fmt: offx\nconst   C=3\n";
    assert_eq!(fmt(src3), "// uw fmt: offx\nconst C = 3\n");
    // Ignoring a multi-line block statement keeps its inner bytes exactly; the first line takes
    // the canonical enclosing indentation.
    let src4 = "fn f() {\n// uw fmt: ignore\nif   a{\n  b  =  1 // inner\n}\nconst_unused = 1\n}\n";
    // `const_unused = 1` is a plain assignment statement; use a valid one.
    let src4 = src4.replace("const_unused = 1", "c  =  2");
    let out4 = fmt_same_ast(&src4);
    assert_eq!(
        out4,
        "fn f() {\n    // uw fmt: ignore\n    if   a{\n  b  =  1 // inner\n}\n    c = 2\n}\n"
    );
}

#[test]
fn line_endings_auto_and_explicit() {
    let lf = "const A=1\nconst B=2\n";
    let crlf = "const A=1\r\nconst B=2\r\n";
    assert_eq!(fmt(lf), "const A = 1\nconst B = 2\n");
    assert_eq!(fmt(crlf), "const A = 1\r\nconst B = 2\r\n");
    // Mixed: CRLF majority wins; a tie is LF.
    let mixed_more_crlf = "const A=1\r\nconst B=2\r\nconst C=3\n";
    assert_eq!(fmt(mixed_more_crlf), "const A = 1\r\nconst B = 2\r\nconst C = 3\r\n");
    let mixed_tie = "const A=1\r\nconst B=2\n";
    assert_eq!(fmt(mixed_tie), "const A = 1\nconst B = 2\n");
    // CRLF trailing/own-line comments must not keep their \r inside the comment line, and
    // comment-only trailing spaces stay intact.
    let comment_crlf = "const A=1 // one  \r\n// own  \r\nconst B=2\r\n";
    assert_eq!(fmt(comment_crlf), "const A = 1 // one  \r\n// own  \r\nconst B = 2\r\n");
    // A lone \r inside a line is whitespace, not a line ending.
    assert_eq!(fmt("const A\r=\r1\n"), "const A = 1\n");
    // Explicit options override Auto.
    let cfg_crlf = FormatConfig { line_ending: LineEnding::Crlf, ..FormatConfig::default() };
    assert_eq!(fmt_with(lf, &cfg_crlf), "const A = 1\r\nconst B = 2\r\n");
    let cfg_lf = FormatConfig { line_ending: LineEnding::Lf, ..FormatConfig::default() };
    assert_eq!(fmt_with(crlf, &cfg_lf), "const A = 1\nconst B = 2\n");
}

#[test]
fn bom_is_kept_and_never_added() {
    let cfg = FormatConfig::default();
    assert_eq!(format_text("\u{feff}const A=1\n", &cfg).unwrap().text, "\u{feff}const A = 1\n");
    assert_eq!(format_text("const A=1\n", &cfg).unwrap().text, "const A = 1\n");
    assert_eq!(format_text("\u{feff}", &cfg).unwrap().text, "\u{feff}");
    assert_eq!(format_text("", &cfg).unwrap(), uw_fmt::Formatted { text: String::new(), changed: false });
    // BOM followed by an off region keeps exactly one BOM and the raw region bytes.
    assert_eq!(
        format_text("\u{feff}// uw fmt: off\nconst   X=1\n", &cfg).unwrap().text,
        "\u{feff}// uw fmt: off\nconst   X=1\n"
    );
}

#[test]
fn comment_only_and_no_final_newline() {
    assert_eq!(fmt("// only a comment"), "// only a comment\n");
    assert_eq!(fmt("// one\n\n\n// two\n"), "// one\n\n// two\n");
    assert_eq!(fmt("const A=1"), "const A = 1\n");
    let no_newline = FormatConfig { trailing_newline: false, ..FormatConfig::default() };
    assert_eq!(fmt_with("const A=1\n", &no_newline), "const A = 1");
}

#[test]
fn long_call_params_and_closing_delimiter_wrap_idempotently() {
    let cfg = FormatConfig { max_width: 45, ..FormatConfig::default() };
    let src = format!(
        "fn f() {{\n    let result = call({LONG_IDENT}, {LONG_IDENT}, {LONG_IDENT})\n}}\n"
    );
    let out = fmt_same_ast_with(&src, &cfg);
    assert!(out.lines().all(|l| l.chars().count() <= 45), "lines must fit width 45:\n{out}");
    assert!(out.contains("call(\n"), "{out}");
    assert!(out.contains("    )\n"), "closing paren gets its own continuation line:\n{out}");
    assert!(out.lines().any(|l| l.starts_with("        ")), "continuation is indented:\n{out}");

    let params = format!(
        "fn long_name({LONG_IDENT}: number, {LONG_IDENT}: number) -> number {{\n    return 1\n}}\n"
    );
    let out = fmt_same_ast_with(&params, &cfg);
    assert!(out.lines().all(|l| l.chars().count() <= 45), "{out}");
    assert!(out.contains("fn long_name(\n"), "{out}");
    assert!(out.contains("\n) -> number {\n"), "closing paren dedents to the declaration:\n{out}");
}

fn fmt_same_ast_with(src: &str, cfg: &FormatConfig) -> String {
    let out = fmt_with(src, cfg);
    assert_eq!(ast_of(src), ast_of(&out), "formatted AST differs:\n{out}");
    out
}

#[test]
fn long_binary_chain_wraps_after_operator_with_continuation_indent() {
    let cfg = FormatConfig { max_width: 45, ..FormatConfig::default() };
    let src = "fn f() {\n    let ok = aaaaaaaaaaaaaaaaaaaa and bbbbbbbbbbbbbbbbbbbb and cccccccccccccccccccc\n    return ok\n}\n";
    let out = fmt_same_ast_with(src, &cfg);
    assert!(out.lines().all(|l| l.chars().count() <= 45), "{out}");
    assert!(out.contains("and\n"), "breaks only after the operator:\n{out}");
    for line in out.lines().skip(2).take(2) {
        assert!(line.starts_with("        "), "continuation lines take one extra level: {out:?}");
    }
    // At top level, a continuation gets one level (4 spaces).
    let top = "const X = aaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbb + cccccccccccccccccccc\n";
    let out = fmt_same_ast_with(top, &cfg);
    assert!(out.contains("\n    bbbbbbbbbbbbbbbbbbbb +\n"), "{out}");
}

#[test]
fn trailing_comment_does_not_force_wrapping_but_wraps_attached() {
    let cfg = FormatConfig { max_width: 30, ..FormatConfig::default() };
    let src = "const A = 1 // a very long trailing comment that exceeds the limit\n";
    assert_eq!(fmt_with(src, &cfg), src, "a comment alone must not force code wrapping");

    let long_code = format!("const X = call({LONG_IDENT}, {LONG_IDENT}) // tail\n");
    let out = fmt_same_ast_with(&long_code, &cfg);
    assert!(out.ends_with(") // tail\n"), "trailing comment stays on the last line:\n{out}");
}

#[test]
fn typed_bracket_list_never_breaks_where_the_parser_disallows_it() {
    let cfg = FormatConfig { max_width: 30, ..FormatConfig::default() };
    let src = format!("fn f() {{\n    let xs: list[8] of number = [{LONG_IDENT}, {LONG_IDENT}]\n}}\n");
    let out = fmt_same_ast_with(&src, &cfg);
    assert!(out.contains(&format!("let xs: list[8] of number = [{LONG_IDENT}, {LONG_IDENT}]\n")), "{out}");
}

#[test]
fn tabs_and_custom_indent_width() {
    let src = "fn f() {\nif true {\nreturn 1\n}\n}\n";
    let tabs = FormatConfig { indent: Indent::Tab, ..FormatConfig::default() };
    assert_eq!(fmt_with(src, &tabs), "fn f() {\n\tif true {\n\t\treturn 1\n\t}\n}\n");
    let two = FormatConfig { indent: Indent::Spaces(2), ..FormatConfig::default() };
    assert_eq!(fmt_with(src, &two), "fn f() {\n  if true {\n    return 1\n  }\n}\n");
}

#[test]
fn refusals_are_parse_or_legacy_and_never_produce_text() {
    let cfg = FormatConfig::default();
    for bad in [
        "fn broken( {\n",
        "const A = \"unterminated\n",
        "mod legacy\n",
        "const A = #12\n",
        "if true {\n",
    ] {
        match format_text(bad, &cfg) {
            Err(FormatRefusal::Parse(_)) | Err(FormatRefusal::NotSupported(_)) => {}
            other => panic!("{bad:?} should be refused, got {other:?}"),
        }
    }
}

#[test]
fn empty_braces_and_else_layout() {
    let src = "fn ok(){}\nfn f(a:number){\nif a>0{\nreturn 1\n}else{\nreturn 0\n}\n}\n";
    let out = fmt_same_ast(src);
    assert_eq!(out, "fn ok() {}\nfn f(a: number) {\n    if a > 0 {\n        return 1\n    } else {\n        return 0\n    }\n}\n");
}

#[test]
fn every_and_list_and_range_statements() {
    let src = "var xs: list[4]\nfn f(){\nfor i in 0..4{\nif i >= 1 and i <= 3{\nxs[i]=xs[i]+1\n}\n}\nfor x in xs where x>0{\nxs[0]+=x\n}\nwhile xs[0]>0 max 3{\nxs[0]-=1\n}\n}\n";
    let out = fmt_same_ast(src);
    assert!(out.contains("    for i in 0..4 {\n        if i >= 1 and i <= 3 {\n            xs[i] = xs[i] + 1\n        }\n    }\n"), "{out}");
    assert!(out.contains("    for x in xs where x > 0 {\n        xs[0] += x\n    }\n"));
    assert!(out.contains("    while xs[0] > 0 max 3 {\n        xs[0] -= 1\n    }\n"));
}

#[test]
fn format_lines_formats_only_complete_top_level_items_in_range() {
    let cfg = FormatConfig::default();
    let src = "const A=1\n\nconst B=2\nconst C=3\n";
    let out = format_lines(src, &cfg, 3, 3).unwrap();
    assert_eq!(out.text, "const A=1\n\nconst B = 2\nconst C=3\n");
    assert!(out.changed);
    // A range that does not cover a complete item leaves the text untouched.
    let none = format_lines(src, &cfg, 2, 2).unwrap();
    assert_eq!(none.text, src);
    assert!(!none.changed);
    // Lines inside off/verbatim regions stay byte-identical.
    let src2 = "// uw fmt: off\nconst   A=1\n// uw fmt: on\nconst B=2\n";
    assert_eq!(format_lines(src2, &cfg, 2, 2).unwrap().text, src2);
}
