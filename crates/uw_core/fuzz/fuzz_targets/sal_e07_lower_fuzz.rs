//! SAL-E07 / M7 fuzz target: the checker and the lowering (`uw_core::check::check_file`,
//! `uw_core::lower::lower_with_outcome`) over a parsed file.
//!
//! Invariant (ROADMAP M-K6): arbitrary bytes must never panic the checker or the lowering —
//! the parse target covers the front half, this one the back half, where planner/lowering
//! invariants used to be `expect`s. `Ok` and `Err` are both passes; only a panic/abort is a
//! finding. `run` returns a deterministic summary count for a given input.
//!
//! Run it:
//! - fuzzing: `cargo fuzz run sal_e07_lower_fuzz --features libfuzzer`
//!   (from this `fuzz/` package; needs cargo-fuzz + nightly);
//! - smoke:   the plain binary below reads one file argument, or stdin when
//!   given none, and feeds it to `run` once (exit 2 only on a read error).

use std::sync::OnceLock;

/// The empty kit the lowering runs against: enough vocabulary to lower the seams, no ops.
/// Built once — rebuilding it per input would drown the signal in setup cost.
fn fuzz_atlas() -> &'static uw_atlas::Atlas {
    static ATLAS: OnceLock<uw_atlas::Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        uw_atlas::Atlas::from_str(
            r#"{"schema": 1, "kit_hash": "sal_e07_fuzz", "ops": [], "hooks": [], "ranges": [], "constants": [], "tables": {}}"#,
        )
        .expect("the fuzz atlas loads")
    })
}

/// The built-in core data (embedded kit-meta), built once for the same reason.
fn fuzz_data() -> &'static uw_core::lower::CoreData {
    static DATA: OnceLock<uw_core::lower::CoreData> = OnceLock::new();
    DATA.get_or_init(|| uw_core::lower::CoreData::builtin().expect("built-in core data loads"))
}

/// Feeds `data` through parse → check → lower exactly once. The return value is a
/// deterministic summary (item/error/warning counts), never the lowered output itself.
pub fn run(data: &[u8]) -> usize {
    let text = String::from_utf8_lossy(data);
    let file = match uw_core::parse::parse("sal_e07_fuzz", "sal_e07_fuzz.uw", &text) {
        Ok(file) => file,
        Err(errors) => {
            let n = errors.len();
            std::hint::black_box(n);
            return n;
        }
    };
    let _ = uw_core::check::check_file(&file);
    let lock = uw_core::slots::SlotLock::new();
    match uw_core::lower::lower_with_outcome(
        std::slice::from_ref(&file),
        fuzz_atlas(),
        fuzz_data(),
        &lock,
        uw_core::lower::LowerOptions::default(),
    ) {
        Ok(lowered) => {
            let n = 1000 + lowered.warnings.len();
            std::hint::black_box(n);
            n
        }
        Err(failure) => {
            let n = failure.errors.len() + failure.warnings.len();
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
                eprintln!("sal_e07_lower_fuzz: cannot read {path}: {e}");
                std::process::exit(2);
            }
        },
        None => {
            let mut bytes = Vec::new();
            match std::io::stdin().read_to_end(&mut bytes) {
                Ok(_) => bytes,
                Err(e) => {
                    eprintln!("sal_e07_lower_fuzz: cannot read stdin: {e}");
                    std::process::exit(2);
                }
            }
        }
    };
    let _ = run(&data);
}
