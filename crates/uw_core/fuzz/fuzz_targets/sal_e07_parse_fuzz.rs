//! SAL-E07 / M7 fuzz target: the UW core parser (`uw_core::parse`, lexer included).
//!
//! Invariant (ROADMAP M-K6): arbitrary bytes must never panic the lexer/parser.
//! `Ok` and `Err` are both passes; only a panic/abort is a finding. `run`
//! returns the item count on success and the error count on failure, which is
//! deterministic for a given input (the seed-corpus test asserts that).
//!
//! Run it:
//! - fuzzing: `cargo fuzz run sal_e07_parse_fuzz --features libfuzzer`
//!   (from this `fuzz/` package; needs cargo-fuzz + nightly);
//! - smoke:   the plain binary below reads one file argument, or stdin when
//!   given none, and feeds it to `run` once (exit 2 only on a read error).

/// Feeds `data` to the parser exactly once. Bytes that are not valid UTF-8 are
/// read lossily, so one flipped byte still reaches the lexer as text instead
/// of being skipped before it could exercise anything.
pub fn run(data: &[u8]) -> usize {
    let text = String::from_utf8_lossy(data);
    match uw_core::parse::parse("sal_e07_fuzz", "sal_e07_fuzz.uw", &text) {
        Ok(file) => {
            let n = file.items.len();
            std::hint::black_box(n);
            n
        }
        Err(errors) => {
            let n = errors.len();
            std::hint::black_box(n);
            n
        }
    }
}

#[cfg(feature = "libfuzzer")]
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = run(data);
});

#[cfg(not(feature = "libfuzzer"))]
fn main() {
    use std::io::Read;

    let data: Vec<u8> = match std::env::args().nth(1) {
        Some(path) => match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("sal_e07_parse_fuzz: cannot read {path}: {e}");
                std::process::exit(2);
            }
        },
        None => {
            let mut bytes = Vec::new();
            match std::io::stdin().read_to_end(&mut bytes) {
                Ok(_) => bytes,
                Err(e) => {
                    eprintln!("sal_e07_parse_fuzz: cannot read stdin: {e}");
                    std::process::exit(2);
                }
            }
        }
    };
    let _ = run(&data);
}
