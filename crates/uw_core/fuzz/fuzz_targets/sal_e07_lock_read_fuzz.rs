//! SAL-E07 / M7 fuzz target: the `.lock` readers (`slots.lock`, `native.lock`,
//! `flows.lock` — each `parse`d as TOML text, then written back with `to_text`
//! and re-read, so the writer is exercised on whatever the reader accepted).
//!
//! Invariant (ROADMAP M-K6): arbitrary bytes must never panic a lock reader or
//! its writer. `Ok` and `Err` are both passes; only a panic/abort is a
//! finding. `run` returns how many of the three readers accepted the input
//! (0..=3), deterministic for a given input (asserted by the seed-corpus test).
//! Round-trip *equality* is intentionally not asserted here: whether a
//! re-read of written-back text compares equal is a correctness question for
//! golden tests, not a crash question for fuzzing.
//!
//! Run it:
//! - fuzzing: `cargo fuzz run sal_e07_lock_read_fuzz --features libfuzzer`
//!   (from this `fuzz/` package; needs cargo-fuzz + nightly);
//! - smoke:   the plain binary below reads one file argument, or stdin when
//!   given none, and feeds it to `run` once (exit 2 only on a read error).

use uw_core::flows_lock::FlowsLock;
use uw_core::native_lock::NativeLock;
use uw_core::slots::SlotLock;

/// Feeds `data` to all three lock readers (and, on acceptance, to each
/// reader's writer plus one re-read of the written text).
pub fn run(data: &[u8]) -> usize {
    // No reader tolerates invalid UTF-8 as distinct from a TOML error, and
    // lossy reading still reaches every reader branch a flipped byte can.
    let text = String::from_utf8_lossy(data);
    let mut accepted = 0usize;

    if let Ok(lock) = SlotLock::parse(&text) {
        accepted += 1;
        let written = lock.to_text();
        std::hint::black_box(SlotLock::parse(&written).is_ok());
    }
    if let Ok(lock) = NativeLock::parse(&text) {
        accepted += 1;
        let written = lock.to_text();
        std::hint::black_box(NativeLock::parse(&written).is_ok());
    }
    if let Ok(lock) = FlowsLock::parse(&text) {
        accepted += 1;
        let written = lock.to_text();
        std::hint::black_box(FlowsLock::parse(&written).is_ok());
    }

    std::hint::black_box(accepted);
    accepted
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
                eprintln!("sal_e07_lock_read_fuzz: cannot read {path}: {e}");
                std::process::exit(2);
            }
        },
        None => {
            let mut bytes = Vec::new();
            match std::io::stdin().read_to_end(&mut bytes) {
                Ok(_) => bytes,
                Err(e) => {
                    eprintln!("sal_e07_lock_read_fuzz: cannot read stdin: {e}");
                    std::process::exit(2);
                }
            }
        }
    };
    let _ = run(&data);
}
