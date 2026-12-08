//! B3.7: `%`, `&`, `|`, `^`, `<<`, `>>` and the chained-comparison error (DIL_V1 §3 `bit_expr`, §5). Values are
//! checked by running the lowered operations (`sim`), both folded at compile time and computed in game.

use uw_core::Op;

mod common;
mod sim;
use common::{lower_err, lower_ok};
use sim::Sim;

fn script(body: &str) -> Vec<Op> {
    let lowered = lower_ok(&[("a", &format!("fn f() {{\n{body}\n}}\n"))]);
    lowered.scripts.iter().find(|(name, _)| name.ends_with("_f")).unwrap().1.clone()
}

/// What `fn f` returns, in thousandths (UW numbers are fixed-point).
fn value(body: &str) -> i64 {
    Sim::run(&script(body)).reg0()
}

fn uses(ops: &[Op], name: &str) -> bool {
    ops.iter().any(|op| op.name == name)
}

fn fn_err(body: &str) -> String {
    lower_err(&[("a", &format!("fn f() {{\n{body}\n}}\n"))])
}

#[test]
fn remainder_of_constants_is_folded() {
    assert_eq!(value("return 7 % 3"), 1000);
    assert_eq!(value("return 7.5 % 2"), 1500, "the remainder works on fractions too");
    assert_eq!(value("return -7 % 3"), -1000, "the sign follows the left side, like the engine's store_mod");
    assert!(!uses(&script("return 7 % 3"), "store_mod"), "two constants need no operation");
}

#[test]
fn remainder_in_game_uses_store_mod_on_thousandths() {
    let ops = script("let x = 7.5\nreturn x % 2");
    assert!(uses(&ops, "store_mod"), "{ops:?}");
    assert_eq!(Sim::run(&ops).reg0(), 1500);
    assert_eq!(value("let x = 17\nlet y = 5\nreturn x % y"), 2000);
}

#[test]
fn percent_sign_still_reads_as_a_percent() {
    // `150%` touching its digits with nothing after it stays the number 150 (×1000 like every number)
    assert_eq!(value("return 150%"), 150_000);
    assert_eq!(value("return 10 % 3"), 1000, "with spaces it is the remainder");
    assert_eq!(value("return 10%3"), 1000, "a value after it makes it the remainder");
    assert_eq!(value("let x = 10\nx %= 4\nreturn x"), 2000, "`%=` keeps the remainder");
    // a word that joins or ends an expression keeps the percent
    assert_eq!(value("let r = 0\nif 150% and 2 > 1 {\nr = 1\n}\nreturn r"), 1000);
    assert_eq!(value("let r = 0\nif 0 > 150% or 2 > 1 {\nr = 1\n}\nreturn r"), 1000);
}

#[test]
fn bit_operations_of_constants_are_folded() {
    assert_eq!(value("return 6 & 3"), 2000);
    assert_eq!(value("return 6 | 3"), 7000);
    assert_eq!(value("return 6 ^ 3"), 5000);
    assert_eq!(value("return 1 << 4"), 16_000);
    assert_eq!(value("return 256 >> 2"), 64_000);
    assert_eq!(value("return (6 & 3) + 1"), 3000, "the result is a UW number again");
    for src in ["return 6 & 3", "return 6 ^ 3", "return 1 << 4"] {
        let ops = script(src);
        assert!(ops.iter().all(|op| op.name == "assign"), "{src} folds: {ops:?}");
    }
}

#[test]
fn bit_operations_in_game_give_the_same_values() {
    let cases = [("&", 2000), ("|", 7000), ("^", 5000)];
    for (op, want) in cases {
        let ops = script(&format!("let x = 6\nlet y = 3\nreturn x {op} y"));
        assert_eq!(Sim::run(&ops).reg0(), want, "6 {op} 3: {ops:?}");
    }
    let ops = script("let x = 1\nlet n = 4\nreturn x << n");
    assert!(uses(&ops, "val_lshift"), "{ops:?}");
    assert_eq!(Sim::run(&ops).reg0(), 16_000);
    let ops = script("let x = 256\nreturn x >> 2");
    assert!(uses(&ops, "val_rshift"), "{ops:?}");
    assert_eq!(Sim::run(&ops).reg0(), 64_000);
    // a fraction made in game is cut to a whole number first
    assert_eq!(value("let x = 7.9\nreturn x & 3"), 3000);
}

#[test]
fn exclusive_or_is_built_from_the_kits_and_and_or() {
    // the kit has no xor operation; nothing is invented
    let ops = script("let x = 12\nlet y = 10\nreturn x ^ y");
    assert!(uses(&ops, "store_and") && uses(&ops, "store_or"), "{ops:?}");
    assert!(!ops.iter().any(|op| op.name.contains("xor")), "{ops:?}");
    assert_eq!(Sim::run(&ops).reg0(), 6000);
}

#[test]
fn bit_operations_sit_between_comparison_and_addition() {
    // DIL_V1 §3: `1 + 2 & 3` is `(1 + 2) & 3`, and `6 & 3 == 2` compares the bit result
    assert_eq!(value("return 1 + 2 & 3"), 3000);
    assert_eq!(value("let x = 6\nlet r = 0\nif x & 3 == 2 {\nr = 1\n}\nreturn r"), 1000);
    assert_eq!(value("let x = 5\nlet r = 0\nif x & 1 {\nr = 1\n}\nreturn r"), 1000, "a bit result as a condition");
}

#[test]
fn bit_operations_take_whole_numbers() {
    let msg = fn_err("return 0.5 & 1");
    assert!(msg.contains("whole numbers"), "{msg}");
    let msg = fn_err("let x = 1\nreturn x << 70");
    assert!(msg.contains("0 to 62 places"), "{msg}");
}

#[test]
fn a_colour_constant_reaches_a_bit_operation_raw() {
    // `#FF0000` is the engine's own number: `RENK | x` must take its raw rgb, never `rgb / 1000`
    let src = "const RENK = #FF0000\nvar c = 0\nfn f() -> number {\n  return RENK | c\n}\n";
    let ops = lower_ok(&[("a", src)]).scripts.iter().find(|(name, _)| name.ends_with("_f")).expect("f is built").1.clone();
    let or = ops.iter().find(|op| op.name == "store_or").unwrap_or_else(|| panic!("a => store_or: {ops:?}"));
    assert_eq!(or.args[1], uw_core::Arg::Int(0xFF0000), "the raw rgb, not rgb / 1000: {ops:?}");
}

#[test]
fn a_colour_constant_folds_as_its_raw_rgb() {
    // folded at compile time, the same constant ors its raw rgb (`0xFF0000 | 255`) and only then becomes a UW
    // number (thousandths)
    let src = "const RENK = #FF0000\nfn f() -> number {\n  return RENK | 255\n}\n";
    let ops = lower_ok(&[("a", src)]).scripts.iter().find(|(name, _)| name.ends_with("_f")).expect("f is built").1.clone();
    assert!(ops.iter().all(|op| op.name == "assign"), "two constants fold: {ops:?}");
    assert!(ops.iter().any(|op| op.args.contains(&uw_core::Arg::Int((0xFF0000 | 255) * 1000))), "{ops:?}");
}

#[test]
fn remainder_by_zero_is_an_error() {
    let msg = fn_err("let x = 4\nreturn x % 0");
    assert!(msg.contains("division by zero"), "{msg}");
    let msg = fn_err("let x = 4\nx %= 0\nreturn x");
    assert!(msg.contains("division by zero"), "{msg}");
}

#[test]
fn chained_comparison_is_an_error_with_the_fix() {
    let src = "fn f() {\nlet a = 1\nlet b = 2\nlet c = 3\nif a < b < c {\na = 0\n}\n}\n";
    let errors = uw_core::parse("a", "features/a.uw", src).expect_err("a < b < c must not parse");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].line, 5);
    assert!(errors[0].message.contains("write `a < b and b < c`"), "{}", errors[0].message);
    // one comparison, and `and` between two, still parse
    uw_core::parse("a", "features/a.uw", "fn f() {\nlet a = 1\nif a < 2 and 2 < 3 {\na = 0\n}\n}\n").expect("parses");
}
