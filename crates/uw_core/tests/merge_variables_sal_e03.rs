//! SAL-E03 (plan §8, M3): `merge_variables` semantics — the function that keeps
//! `variables.lock` numbers stable so a saved game never reads a global through
//! the wrong index (ROADMAP M3; risk R10: a shifted kit seed must not shift a
//! kept name's number).
//!
//! The function under test is production code in `crates/uw_kitrun/src/lib.rs`
//! (`pub fn merge_variables(kit_seed, kept)`), NOT a copy: this lane may add
//! only this one file, and `uw_core` has no `uw_kitrun` dependency, so the
//! production file is pulled in by `#[path]` — the same device
//! `crates/uw_cli/tests/effects_t117.rs` uses for its binary crate. Two
//! consequences of that inclusion, both deliberate and documented here:
//!
//! * `uw_kitrun`'s own `#[cfg(test)]` unit tests also run in this binary
//!   (pre-existing, unchanged). They are not SAL-E03 cases.
//! * `lib.rs` uses `sha2::{Digest, Sha256}` (only inside `kit_hash` /
//!   `sha256_file`) and `uw_core` does not depend on `sha2`, so a compile-only
//!   `sha2` shim is declared below at the crate root (the included file's
//!   `use sha2::...` resolves to it via `extern crate self as sha2`). The
//!   shim is NOT SHA-256: `finalize` returns the concatenated input. It
//!   exists only so `lib.rs` compiles; never exercise `kit_hash` /
//!   `sha256_file` through this inclusion. Only the pure `merge_variables`
//!   is under test. `dead_code` is allowed crate-wide for the same reason:
//!   most of the included production file is unused by these cases.
//!
//! K-item for the integrator (not fixed here, exceeds the one-file lane):
//! adding `uw_kitrun = { path = "../uw_kitrun" }` to `uw_core`'s
//! `[dev-dependencies]` would let this file drop the `#[path]` inclusion and
//! the shim in favour of `use uw_kitrun::merge_variables;`.
//!
//! Contract pinned by the cases below (from the function's doc comment):
//! deduped, trimmed `kept` lines come first in their existing order, then kit
//! seed names absent from `kept` follow in seed order. Hence the kept list is
//! an exact prefix of the output: no kept name's index can move, even when
//! the kit seed inserts, reorders or removes names in the middle.

#![allow(dead_code)]

// Compile-only stand-in for the `sha2` crate (see the module docs above):
// `extern crate self as sha2` makes the included `lib.rs`'s
// `use sha2::{Digest, Sha256}` resolve to the two items below at this crate
// root. NOT a hash: `finalize` returns the raw concatenated input.
extern crate self as sha2;

pub trait Digest {
    fn update(&mut self, data: &[u8]);
    fn finalize(self) -> Vec<u8>;
}

pub struct Sha256 {
    data: Vec<u8>,
}

impl Sha256 {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }
}

impl Digest for Sha256 {
    fn update(&mut self, data: &[u8]) {
        self.data.extend_from_slice(data);
    }

    fn finalize(self) -> Vec<u8> {
        self.data
    }
}

#[path = "../../uw_kitrun/src/lib.rs"]
mod kitrun_under_test;

use kitrun_under_test::merge_variables;

/// The output as a name list (the merge output is already normalised).
fn names(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.is_empty()).collect()
}

/// Index of `name` in a merged list — the number a saved game would use.
fn index_of(text: &str, name: &str) -> usize {
    names(text)
        .iter()
        .position(|n| *n == name)
        .unwrap_or_else(|| panic!("{name} missing from:\n{text}"))
}

/// The contract's kept-side transform, stated independently: trim each line,
/// drop blanks, first occurrence wins. Used as the prefix oracle below.
fn deduped_kept(kept: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in kept.lines() {
        let name = line.trim();
        if !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_owned());
        }
    }
    out
}

#[test]
fn kept_order_is_an_untouchable_prefix_when_the_kit_seed_inserts_in_the_middle() {
    // The M3/R10 case: the new kit inserts `g_new_mid` between `g_b` and
    // `g_c`. A naive seed-first merge would move `g_c` (and `uw_x`) up one
    // index and silently break saves; the merge must append it at the end.
    let merged = merge_variables("g_a\ng_b\ng_new_mid\ng_c\n", "g_a\ng_b\nuw_x\ng_c\n");
    assert_eq!(merged, "g_a\ng_b\nuw_x\ng_c\ng_new_mid\n");
    assert_eq!(index_of(&merged, "uw_x"), 2);
    assert_eq!(index_of(&merged, "g_c"), 3, "g_c keeps its saved index");
    assert_eq!(index_of(&merged, "g_new_mid"), 4, "the inserted name goes last");
}

#[test]
fn kit_seed_reorder_and_removal_never_move_a_kept_name() {
    // Reordered seed: kept order wins, the seed's swap is ignored.
    assert_eq!(merge_variables("g_b\ng_a\ng_c\n", "g_a\ng_b\n"), "g_a\ng_b\ng_c\n");
    // Removed seed name (`g_b` gone from the new kit): kept as a tombstone so
    // `g_c` does not shift down into its slot.
    assert_eq!(merge_variables("g_a\ng_c\n", "g_a\ng_b\ng_c\n"), "g_a\ng_b\ng_c\n");
}

#[test]
fn new_kit_seed_names_append_at_the_end_in_seed_order() {
    assert_eq!(
        merge_variables("g_a\ng_b\ng_d\ng_e\n", "g_a\ng_b\nuw_z\n"),
        "g_a\ng_b\nuw_z\ng_d\ng_e\n"
    );
}

#[test]
fn duplicates_collapse_first_occurrence_wins_on_both_sides() {
    // Within kept.
    assert_eq!(
        merge_variables("g_a\ng_b\ng_c\n", "g_a\ng_b\ng_a\ng_b\ng_b\n"),
        "g_a\ng_b\ng_c\n"
    );
    // Within the kit seed (first build: empty kept).
    assert_eq!(merge_variables("g_a\ng_a\ng_b\ng_a\n", ""), "g_a\ng_b\n");
    // Across the boundary, and only-equal-after-trimming counts as the same name.
    assert_eq!(merge_variables("g_a\ng_b\n", " g_a \ng_b\n"), "g_a\ng_b\n");
}

#[test]
fn blank_lines_and_surrounding_whitespace_are_dropped() {
    assert_eq!(
        merge_variables("g_a\n\n g_c \n", "  g_a  \n\n\t\ng_b\t\n"),
        "g_a\ng_b\ng_c\n"
    );
}

#[test]
fn crlf_input_is_normalized_to_lf_output() {
    let merged = merge_variables("g_b\r\ng_c\r\n", "g_a\r\ng_b\r\n");
    assert_eq!(merged, "g_a\ng_b\ng_c\n");
    assert!(!merged.contains('\r'), "no CR survives:\n{merged:?}");
}

#[test]
fn missing_trailing_newline_is_added_and_empty_inputs_stay_empty() {
    assert_eq!(merge_variables("g_a\ng_b", "g_a"), "g_a\ng_b\n");
    assert_eq!(merge_variables("", ""), "");
    assert_eq!(merge_variables("g_a\n", ""), "g_a\n");
    assert_eq!(merge_variables("", "\n\n"), "");
    // Kept-only build (seed text not read): kept order preserved verbatim.
    assert_eq!(merge_variables("", "g_x\ng_y"), "g_x\ng_y\n");
    assert_eq!(merge_variables("g_a\n", "g_x\ng_y"), "g_x\ng_y\ng_a\n");
}

#[test]
fn names_are_case_sensitive_identities() {
    // `G_VAR` and `g_var` are different globals; both survive, kept one first.
    assert_eq!(
        merge_variables("g_a\ng_var\nG_VAR\n", "g_a\nG_VAR\n"),
        "g_a\nG_VAR\ng_var\n"
    );
}

#[test]
fn merge_is_idempotent_and_a_fixed_point_for_its_own_output() {
    let seed = "g_a\ng_new\ng_b\n";
    let merged = merge_variables(seed, "g_a\nuw_x\ng_b\n");
    assert_eq!(merged, "g_a\nuw_x\ng_b\ng_new\n");
    assert_eq!(merge_variables(seed, &merged), merged, "re-merging with the same seed changes nothing");
    assert_eq!(merge_variables(&merged, &merged), merged);
    assert_eq!(merge_variables("", &merged), merged);
    assert_eq!(merge_variables(&merged, ""), merged);
}

#[test]
fn three_successive_builds_never_shift_a_saved_index() {
    // Build 1: no kept list yet; the kit then appends a global it used first
    // during the build, and that output becomes build 2's kept list.
    let build1 = merge_variables("g1\ng2\n", "");
    assert_eq!(build1, "g1\ng2\n");
    let after_build1 = "g1\ng2\nuw_used_in_build1\n";

    // Build 2: the kit seed gained `g_new` in the middle and `g3` at the end.
    let build2 = merge_variables("g1\ng2\ng_new\ng3\n", after_build1);
    assert_eq!(build2, "g1\ng2\nuw_used_in_build1\ng_new\ng3\n");
    for name in ["g1", "g2", "uw_used_in_build1"] {
        assert_eq!(
            index_of(&build2, name),
            index_of(after_build1, name),
            "{name} moved between build 1 and build 2"
        );
    }

    // Build 3: the kit dropped `g_new` again. It stays as a tombstone and
    // `g3` keeps the index build 2 gave it — nothing moves, ever.
    let build3 = merge_variables("g1\ng2\ng3\n", &build2);
    assert_eq!(build3, build2);
    assert_eq!(index_of(&build3, "g3"), 4);
}

#[test]
fn kept_prefix_invariant_on_a_deterministic_table_of_conflicts() {
    // (kit_seed, kept) pairs covering every conflict kind at once.
    let table: &[(&str, &str)] = &[
        ("g_a\ng_b\ng_c\n", "g_c\ng_a\n"),                    // kept is a reordering of seed names
        ("g_a\ng_b\n", "g_x\ng_a\ng_b\ng_x\n"),              // kept-only name + kept duplicate
        ("g_b\ng_a\n", "g_a\ng_a\n\n g_b \n"),               // blank, duplicate, padded
        ("", "g_b\ng_a\ng_b\n"),                             // seed empty
        ("g_c\ng_b\ng_a\n", ""),                             // kept empty: seed order verbatim
        ("reserved_01\nreserved_02\n", "reserved_02\nuw_mid\nreserved_01\n"),
        ("g_a\n", "g_a\ng_a\n g_a\t\n"),                     // kept collapses to one name
    ];
    for &(seed, kept) in table {
        let merged = merge_variables(seed, kept);
        let out = names(&merged);
        let prefix = deduped_kept(kept);

        // 1. The deduped kept list is an exact prefix: indices cannot move.
        assert_eq!(&out[..prefix.len()], prefix.as_slice(), "seed={seed:?} kept={kept:?} merged={merged:?}");
        // 2. No name appears twice.
        let mut sorted = out.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), out.len(), "duplicate in output:\n{merged}");
        // 3. Every seed name is present exactly once (checked by 2 + presence).
        for name in deduped_kept(seed) {
            assert!(out.contains(&name.as_str()), "{name} from the seed is missing:\n{merged}");
        }
        // 4. Seed-only names keep their relative seed order after the prefix.
        let appended: Vec<&str> = out[prefix.len()..].to_vec();
        let seed_only: Vec<String> = deduped_kept(seed)
            .into_iter()
            .filter(|n| !prefix.iter().any(|p| p == n))
            .collect();
        assert_eq!(appended, seed_only, "seed={seed:?} kept={kept:?} merged={merged:?}");
    }
}

#[test]
fn large_deterministic_case_keeps_every_kept_index() {
    // Kept (an earlier build's list): s0..s99, then UW names, then s100..s199.
    let mut kept_names: Vec<String> = (0..100).map(|i| format!("s{i}")).collect();
    kept_names.extend((0..50).map(|i| format!("uw{i}")));
    kept_names.extend((100..200).map(|i| format!("s{i}")));
    let kept = format!("{}\n", kept_names.join("\n"));

    // New kit seed: s0..s249 with `s_new` inserted mid-list, `s150` REMOVED,
    // and a duplicate `s10` line — all conflicts at once, at scale.
    let mut seed_names: Vec<String> = Vec::new();
    for i in 0..250 {
        if i == 50 {
            seed_names.push("s_new".to_owned());
        }
        if i == 150 {
            continue;
        }
        seed_names.push(format!("s{i}"));
        if i == 10 {
            seed_names.push("s10".to_owned());
        }
    }
    let seed = format!("{}\n", seed_names.join("\n"));

    // Expected by construction: the whole kept list (indices 0..200), then the
    // seed-only names in seed order (`s_new`, then s200..s249).
    let mut expected: Vec<String> = kept_names.clone();
    expected.push("s_new".to_owned());
    expected.extend((200..250).map(|i| format!("s{i}")));
    let expected_text = format!("{}\n", expected.join("\n"));

    let merged = merge_variables(&seed, &kept);
    assert_eq!(merged, expected_text);
    assert_eq!(index_of(&merged, "s150"), 200, "removed-from-seed name keeps its kept index");
    assert_eq!(index_of(&merged, "s199"), 249);
    assert_eq!(index_of(&merged, "s_new"), 250);
    assert_eq!(index_of(&merged, "s249"), 300);
}

#[test]
fn a_line_with_inner_space_is_one_verbatim_name() {
    // Current behaviour pin: the merge performs no name validation — a line
    // is the whole trimmed line, inner spaces included, and deduplicates as
    // such. (Lock files are machine-written, so this should never arise from
    // the kit; recorded here as an observed-semantics K-item, not endorsed.)
    assert_eq!(
        merge_variables("g_a\ng_a g_b\n", "g_a g_b\n"),
        "g_a g_b\ng_a\n",
    );
}
