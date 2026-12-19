use uw_fmt::{FormatConfig, FormatRefusal, Indent, LineEnding, format_text};

fn fmt(src: &str) -> String {
    let out = format_text(src, &FormatConfig::default()).expect("formats");
    assert_eq!(out.text, {
        let again = format_text(&out.text, &FormatConfig::default()).expect("second pass formats");
        assert!(!again.changed, "second pass must be a fixed point: {:?}", again.text);
        again.text
    });
    out.text
}

#[test]
fn basic_spacing_and_indentation() {
    let src = "fn f( a:number,b : number )->number{\nlet x=a+b   // trailing\nif x>=3 and x!=4 {\nreturn x\n}\nreturn 0\n}\n";
    let expected = "fn f(a: number, b: number) -> number {\n    let x = a + b // trailing\n    if x >= 3 and x != 4 {\n        return x\n    }\n    return 0\n}\n";
    assert_eq!(fmt(src), expected);
}

#[test]
fn comments_directives_and_line_endings() {
    let src = "const A=150%\r\n// uw fmt: off\r\nconst   B=0.500\r\n// uw fmt: on\r\nconst C=#3FA34D\r\n";
    let out = fmt(src);
    assert!(out.contains("// uw fmt: off\r\nconst   B=0.500\r\n// uw fmt: on\r\n"), "{out:?}");
    assert!(out.contains("const A = 150%\r\n"));
    assert!(!out.contains("\n") || out.replace("\r\n", "").find('\n').is_none(), "{out:?}");
}

#[test]
fn refuses_invalid_and_keeps_input() {
    let src = "fn broken( {\n";
    assert!(matches!(format_text(src, &FormatConfig::default()), Err(FormatRefusal::Parse(_))));
}

#[test]
fn empty_and_whitespace() {
    let cfg = FormatConfig::default();
    assert_eq!(format_text("", &cfg).unwrap().text, "");
    assert_eq!(format_text("   \n\t\n", &cfg).unwrap().text, "");
    assert_eq!(format_text("\u{feff}const X=1\n", &cfg).unwrap().text, "\u{feff}const X = 1\n");
}

#[test]
fn tab_and_crlf_options() {
    let src = "fn f() {\nreturn 1\n}\n";
    let cfg = FormatConfig {
        indent: Indent::Tab,
        line_ending: LineEnding::Crlf,
        ..FormatConfig::default()
    };
    assert_eq!(format_text(src, &cfg).unwrap().text, "fn f() {\r\n\treturn 1\r\n}\r\n");
}
