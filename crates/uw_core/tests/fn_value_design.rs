//! SAL-A07 skeleton pin for B3.6 (function values, `fn(T) -> U`): the designed
//! surface lives in `examples/probes/fn_value_syntax` and its design in
//! `docs/bilgi/fn-degeri-tasarimi.md`. The parser does not read the fn-type
//! yet, so the probe must be refused cleanly — a spanned parse error, never a
//! panic and never a silent misread. When the integrator lands the parser
//! skeleton (design doc §5.2), this test flips: the syntax file must parse,
//! and the case moves to the golden `fn_value_*` net.

fn syntax_source() -> String {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/probes/fn_value_syntax"
    );
    std::fs::read_to_string(format!("{root}/features/syntax.uw"))
        .expect("fn_value_syntax/features/syntax.uw reads")
}

#[test]
fn fn_value_syntax_is_refused_cleanly_until_the_skeleton_lands() {
    let text = syntax_source();
    // The designed shapes are really in the file (guards against the probe
    // rotting into a comment-only stub while the test keeps passing).
    for needle in [
        "by: fn(number, number) -> number",
        "const heal = damage",
        "let key = damage",
        "key(21, 2)",
    ] {
        assert!(text.contains(needle), "syntax probe keeps its {needle:?}");
    }
    match uw_core::parse("syntax", "features/syntax.uw", &text) {
        Err(errors) => {
            assert!(!errors.is_empty(), "a refusal carries at least one error");
            assert!(
                errors.iter().all(|e| e.line >= 1),
                "every refusal error carries a source line: {errors:?}"
            );
        }
        Ok(_) => panic!(
            "the fn-value syntax parsed already: flip this pin, bless the \
             fn_value_* goldens (docs/bilgi/fn-degeri-tasarimi.md §5.2/§7)"
        ),
    }
}
