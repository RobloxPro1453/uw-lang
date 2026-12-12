//! SAL-E07 / M7 seed-corpus smoke test for the fuzz targets beside this file.
//!
//! cargo-fuzz is not available on every machine (it was not on the one this
//! lane ran on), so this test is the always-runnable half of the harness: it
//! drives the exact `run` entry points of `sal_e07_parse_fuzz` and
//! `sal_e07_lock_read_fuzz` over a fixed seed corpus plus deterministic
//! mutations of it (a tiny xorshift PRNG, no extra dependency). The property
//! under test is ROADMAP M-K6's: arbitrary input must not panic the parser or
//! a lock reader; a clean `Err` passes, a panic fails the test.
//!
//! Run: `cargo test --manifest-path crates/uw_core/fuzz/Cargo.toml`
//! (the fuzz package is standalone on purpose — see its Cargo.toml).

use uw_core::flows_lock::FlowsLock;
use uw_core::native_lock::NativeLock;
use uw_core::slots::SlotLock;

#[path = "../fuzz_targets/sal_e07_parse_fuzz.rs"]
#[allow(dead_code)]
mod sal_e07_parse_fuzz;

#[path = "../fuzz_targets/sal_e07_lock_read_fuzz.rs"]
#[allow(dead_code)]
mod sal_e07_lock_read_fuzz;

#[path = "../fuzz_targets/sal_e07_lower_fuzz.rs"]
#[allow(dead_code)]
mod sal_e07_lower_fuzz;

/// A valid program, an empty file, non-UTF-8 junk, an unterminated string,
/// nesting well inside the parser's depth budget, a long operator chain, and
/// one very long token — the shapes a fuzzer reaches for first.
fn parse_seeds() -> Vec<Vec<u8>> {
    let deep = format!(
        "var agent.deep = {}1{}\n",
        "(".repeat(60),
        ")".repeat(60)
    );
    let chain = format!("var agent.chain = {}1\n", "1 + ".repeat(300));
    vec![
        b"var agent.stamina = 100 in 0..100\nvar agent.rage = 0\n".to_vec(),
        b"".to_vec(),
        b"\x00\xff\xfe garbage {{{ (((\n".to_vec(),
        b"fn broken {\n    let s = \"unterminated\n".to_vec(),
        deep.into_bytes(),
        chain.into_bytes(),
        "var agent.héllo = \"wörld…\"\n".repeat(64).into_bytes(),
        vec![b'a'; 4096],
    ]
}

/// Empty text (every reader accepts it), one hand-written valid lock per
/// reader, and the malformed shapes lock files actually arrive with:
/// broken TOML, wrong types, an out-of-range format, duplicate slots,
/// fid 0, a non-sha1 fingerprint, and an integer past i64.
fn lock_seeds() -> Vec<Vec<u8>> {
    vec![
        b"".to_vec(),
        b"[schema]\nformat = 2\n\n[agent]\nstamina = 6\nrage = 7\n".to_vec(),
        b"[scripts]\ngame_start = \"0123456789abcdef0123456789abcdef01234567\"\n".to_vec(),
        b"[escort]\nfollow = { fid = 2, gen = 1, fingerprint = \"aa11\" }\n".to_vec(),
        b"[[[\nnot toml at all\n".to_vec(),
        b"[schema]\nformat = \"2\"\n".to_vec(),
        b"[schema]\nformat = 99\n".to_vec(),
        b"[agent]\nstamina = 6\nrage = 6\n".to_vec(),
        b"[escort]\nfollow = { fid = 0, gen = 1, fingerprint = \"aa11\" }\n".to_vec(),
        b"[scripts]\ngame_start = \"not-a-sha1\"\n".to_vec(),
        b"[agent]\nstamina = 99999999999999999999999999\n".to_vec(),
        b"[agent]\nstamina = 6\nstamina = 7\n".to_vec(),
        b"\x00\xff\xfe[agent]\nstamina = \xff\n".to_vec(),
    ]
}

/// xorshift64* — deterministic, dependency-free, good enough to shuffle a
/// seed corpus; the seeds themselves stay fixed, so a failure reproduces.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// One mutation of a seed: flip a byte, truncate, or splice in bytes from a
/// punctuation/keyword alphabet, then (sometimes) append junk — whatever a
/// coverage-guided fuzzer would try before it gets clever.
fn mutate(rng: &mut Rng, seed: &[u8]) -> Vec<u8> {
    const ALPHABET: &[u8] = b"{}()[]<>=+-*/\"'#\n\t fnletiforvw0123456789._";
    let mut data = seed.to_vec();
    match rng.below(4) {
        0 if !data.is_empty() => {
            let i = rng.below(data.len());
            data[i] ^= 1 + rng.below(255) as u8;
        }
        1 if !data.is_empty() => data.truncate(rng.below(data.len())),
        2 => {
            let at = if data.is_empty() { 0 } else { rng.below(data.len() + 1) };
            let splice: Vec<u8> = (0..=rng.below(8)).map(|_| ALPHABET[rng.below(ALPHABET.len())]).collect();
            data.splice(at..at, splice);
        }
        _ => {}
    }
    if rng.below(3) == 0 {
        let extra: Vec<u8> = (0..rng.below(16)).map(|_| ALPHABET[rng.below(ALPHABET.len())]).collect();
        data.extend_from_slice(&extra);
    }
    data
}

#[test]
fn sal_e07_parse_seeds_do_not_panic_and_are_deterministic() {
    for seed in parse_seeds() {
        let first = sal_e07_parse_fuzz::run(&seed);
        let second = sal_e07_parse_fuzz::run(&seed);
        assert_eq!(first, second, "parse summary must be deterministic for {seed:?}");
    }
}

#[test]
fn sal_e07_valid_parse_seed_parses() {
    let text = "var agent.stamina = 100 in 0..100\nvar agent.rage = 0\n";
    let file = uw_core::parse::parse("sal_e07_fuzz", "sal_e07_fuzz.uw", text)
        .expect("the valid parse seed must parse");
    assert_eq!(file.items.len(), 2);
    assert!(sal_e07_parse_fuzz::run(text.as_bytes()) > 0);
    assert_eq!(sal_e07_parse_fuzz::run(b""), 0, "empty input parses to zero items");
}

#[test]
fn sal_e07_lock_seeds_do_not_panic_and_are_deterministic() {
    for seed in lock_seeds() {
        let first = sal_e07_lock_read_fuzz::run(&seed);
        let second = sal_e07_lock_read_fuzz::run(&seed);
        assert_eq!(first, second, "lock summary must be deterministic for {seed:?}");
        assert!(first <= 3, "at most the three readers can accept: {first}");
    }
    assert_eq!(
        sal_e07_lock_read_fuzz::run(b""),
        3,
        "empty text is an empty lock for all three readers"
    );
}

#[test]
fn sal_e07_valid_lock_seeds_parse_and_round_trip() {
    let slots = SlotLock::parse("[schema]\nformat = 2\n\n[agent]\nstamina = 6\nrage = 7\n")
        .expect("valid slots.lock seed");
    assert_eq!(
        SlotLock::parse(&slots.to_text()).expect("slots.lock written back must re-read"),
        slots
    );

    let native = NativeLock::parse(
        "[scripts]\ngame_start = \"0123456789abcdef0123456789abcdef01234567\"\n",
    )
    .expect("valid native.lock seed");
    assert_eq!(
        NativeLock::parse(&native.to_text()).expect("native.lock written back must re-read"),
        native
    );

    let flows = FlowsLock::parse("[escort]\nfollow = { fid = 2, gen = 1, fingerprint = \"aa11\" }\n")
        .expect("valid flows.lock seed");
    assert_eq!(
        FlowsLock::parse(&flows.to_text()).expect("flows.lock written back must re-read"),
        flows
    );
}

#[test]
fn sal_e07_lower_seeds_do_not_panic_and_are_deterministic() {
    // The checker + lowering half: same seeds, fewer mutations (lowering is the slow leg).
    for seed in parse_seeds() {
        let first = sal_e07_lower_fuzz::run(&seed);
        assert_eq!(first, sal_e07_lower_fuzz::run(&seed), "lowering summary must be deterministic for {seed:?}");
    }
    let mut rng = Rng(0x5A17_0E07_0000_0002);
    for seed in parse_seeds() {
        for _ in 0..16 {
            let data = mutate(&mut rng, &seed);
            let first = sal_e07_lower_fuzz::run(&data);
            assert_eq!(first, sal_e07_lower_fuzz::run(&data), "lowering must stay deterministic under mutation");
        }
    }
}

#[test]
fn sal_e07_mutated_seeds_do_not_panic() {
    let mut rng = Rng(0x5A17_0E07_0000_0001);
    for seed in parse_seeds() {
        for _ in 0..64 {
            let data = mutate(&mut rng, &seed);
            let first = sal_e07_parse_fuzz::run(&data);
            assert_eq!(first, sal_e07_parse_fuzz::run(&data), "parse must stay deterministic under mutation");
        }
    }
    for seed in lock_seeds() {
        for _ in 0..64 {
            let data = mutate(&mut rng, &seed);
            let first = sal_e07_lock_read_fuzz::run(&data);
            assert_eq!(first, sal_e07_lock_read_fuzz::run(&data), "lock readers must stay deterministic under mutation");
        }
    }
}
