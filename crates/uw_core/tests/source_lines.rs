//! The source map `uw log` reads (ROADMAP A1.3): every `fn` script keeps its file, its line and, per
//! operation, the UW line that made it, in the same order as the script's operations.

mod common;
use common::lower_ok;

#[test]
fn every_operation_of_a_fn_script_keeps_its_line() {
    let lowered = lower_ok(&[("s", "var a = 0\nvar b = 0\n\nfn f(x) {\n  a = x\n  b = a + 2\n}\n")]);
    let origin = lowered.script_origins.iter().find(|o| o.script == "uw_s_f").expect("an origin for f");
    let (_, ops) = lowered.scripts.iter().find(|(name, _)| name == "uw_s_f").unwrap();
    assert_eq!(origin.line, 4);
    assert_eq!(origin.ops.len(), ops.len(), "one line per operation: {:?}", origin.ops);
    for ((name, _), op) in origin.ops.iter().zip(ops) {
        assert_eq!(name, &op.name);
    }
    assert_eq!(origin.ops[0], ("store_script_param".to_owned(), 4), "the parameter is read on the fn line");
    assert!(origin.ops.iter().any(|(_, line)| *line == 5), "{:?}", origin.ops);
    assert_eq!(origin.ops.last().unwrap().1, 6, "{:?}", origin.ops);
    assert!(origin.ops.iter().all(|(_, line)| (4..=6).contains(line)), "{:?}", origin.ops);
}
