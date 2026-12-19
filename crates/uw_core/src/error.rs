//! The B0.5 error-model skeleton for the core checker (ROADMAP B0.5, M4 §3).
//!
//! Code catalog (M4 §3, `docs/arsiv/meclis-v2-calisma/E4/M4-tur.md:114-124`): the short
//! `E1`…`E8` / `W1`…`W3` strings below are the stable *meanings*; the diagnostics print
//! the canonical long four-digit token in `error[Exxxx]:` / `warning[Wxxxx]:`
//! ([`canonical_code`]: `E2` → `E0302`, `W2` → `W0302`; the `03` family is the `uw_core`
//! checker range, suffix = the short number, so no meaning is renumbered). The full
//! texts are filled in during B1–B3.
//!
//! One catalog, owned by `uw_diag`: `uw_diag::CATALOG` is the single source of truth
//! (short + long + severity per code, including the legacy `E0001`/`E01xx`/`E02xx`
//! long codes). `uw_diag` is a leaf crate (no dependencies), so `uw_core` depending on
//! it is one-way and acyclic; the reverse (catalog in `uw_core`, `uw_diag` depending
//! here) would drag the whole core into every `uw_diag` consumer and cycle as soon as
//! `uw_core` adopts `uw_diag` rendering — hence the catalog lives in `uw_diag`.
//!
//! Wired (W7-11 K1 steps 1–2): this module re-exports the `uw_diag` catalog names
//! (`canonical_code`/`short_code`/`severity_of`/`Severity`/`CATALOG` and every
//! short/long constant) under their original `uw_core::error::*` paths, so read-only
//! consumers (`check.rs` stores the short constants in `DiagKind::code()` and
//! re-exports `Severity` as `uw_core::check::Severity`; `uw_cli` names
//! `uw_core::error::*` constants) compile unchanged. The one dropped name is the
//! inherent `Severity::of_code`: `uw_diag::Severity` has no such method and inherent
//! impls cannot be added to a foreign type from `uw_core` — use [`severity_of`].
//! Every rendered string is byte-identical to the pre-unification output except the
//! code token itself (`E2` → `E0302`, `W3` → `W0303`, …): the mappings above are
//! exactly the old mirror's (catalog lookup, else `W…` warns, else error).
//!
//! Converted (W8-29 step 3, the `check.rs` lane): `check.rs` now stores
//! `uw_diag::Diagnostic` directly (catalog-constant code, severity derived from
//! the code), so this module's legacy `render_diagnostic` mirror renderer is
//! deleted — its only caller was `check.rs`, which renders through
//! `uw_diag::Diagnostic::render` now, byte-identically (the checker's
//! `rendered_*` tests pin the frames). [`line_col`] stays as a free function
//! over `&str`: `uw_cli`'s checker reporting calls it without owning a
//! `SourceFile`, and the `uw_diag` equivalent is a method on that owned type.
//!
//! Producer status (dated snapshot audited 2026-12-11, re-audited 2026-12-12 — every short
//! code has a producer; the E0306 checker absence below is intentional, see DEVIR):
//! `check.rs` emits E0302/E0303/W0302/W0303;
//! lowering emits E0308/W0301 (class/pos). The rest are covered outside the checker:
//! E0301 — the parser's class-without-`max` refusal is coded E1 (`error_coded` in
//! `parse.rs` `class_item`, pinned by `class_without_max_carries_the_e1_catalog_code`);
//! E0304 — parser old-word errors are coded E4 (`error_coded` in `parse.rs`, pinned by
//! `old_word_errors_carry_the_e4_catalog_code`); E0305 —
//! regalloc emits coded E5 errors for recursive/pool-full register use, and the
//! flow lowering's text-across-`wait` refusal is coded E5 (Tur6-T23); E0307 — slots scale guards emit coded
//! E7 errors (`SlotLock::set_scale`/`set_store_column`, Tur4-T13). E0306 — lowering's
//! `player_aspect` refusal (a `player.<word>` on more than one side) is coded E6
//! (Tur5-T18); the checker itself still has no E0306 producer. `uw_core::Error` carries a `code` field (Tur2-T9); the remaining
//! plain errors take catalog codes one by one.

// The M4 §3 short codes (`E1`…`E8`, `W1`…`W3`), their long canonical spellings, the
// catalog lookups and `CATALOG`: re-exported from `uw_diag` (the single source of
// truth; see module docs) under the historical `uw_core::error::*` paths. Per-code
// meanings live on the `uw_diag` constants of the same names.
pub use uw_diag::{
    CATALOG, E0001_UNKNOWN_NAME, E1_CLASS_NEEDS_SIZE, E2_TYPE_MISUSE, E3_NOT_A_TYPE, E4_OLD_WORD, E5_REGISTER_LIFETIME,
    E6_AMBIGUOUS_NAME, E7_SAVE_BREAK, E8_CLASS_GREW, E0301_CLASS_NEEDS_SIZE, E0302_TYPE_MISUSE,
    E0303_NOT_A_TYPE, E0304_OLD_WORD, E0305_REGISTER_LIFETIME, E0306_AMBIGUOUS_NAME,
    E0307_SAVE_BREAK, E0308_CLASS_GREW, Severity, W_ASSUMED_NUMBER, W1_SAVED_POS,
    W2_FRACTION_TO_WHOLE, W3_ASSUMED_NUMBER, W0301_SAVED_POS, W0302_FRACTION_TO_WHOLE,
    W0303_ASSUMED_NUMBER, canonical_code, severity_of, short_code,
};

/// 1-based `(line, column)` of a byte `offset` in `text`, counting chars (one column per
/// visible character, like `uw_diag::SourceFile::line_col`). Offsets past the end map to
/// the end position. Kept as a free function over `&str`: the `uw_diag` equivalent is a
/// method on its owned `SourceFile`, so delegating would copy the whole text per call.
pub fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let mut line = 1;
    let mut col = 1;
    for (index, ch) in text.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_codes_are_stable() {
        // M4 §3 skeleton, locked: renumbering a code is a breaking change for goldens,
        // `uw explain` and saved build reports.
        let catalog = [
            (E1_CLASS_NEEDS_SIZE, "E1"),
            (E2_TYPE_MISUSE, "E2"),
            (E3_NOT_A_TYPE, "E3"),
            (E4_OLD_WORD, "E4"),
            (E5_REGISTER_LIFETIME, "E5"),
            (E6_AMBIGUOUS_NAME, "E6"),
            (E7_SAVE_BREAK, "E7"),
            (E8_CLASS_GREW, "E8"),
            (W1_SAVED_POS, "W1"),
            (W2_FRACTION_TO_WHOLE, "W2"),
            (W_ASSUMED_NUMBER, "W3"),
        ];
        for (code, expected) in catalog {
            assert_eq!(code, expected);
        }
        // No two distinct catalog entries share a printed code.
        let mut sorted: Vec<&str> = catalog.iter().map(|(code, _)| *code).collect();
        sorted.dedup();
        assert_eq!(sorted.len(), catalog.len());
    }

    #[test]
    fn short_codes_map_to_stable_long_codes() {
        // The unified mapping (mirrors `uw_diag::CATALOG`): short -> long, suffix kept.
        let pairs = [
            (E1_CLASS_NEEDS_SIZE, E0301_CLASS_NEEDS_SIZE),
            (E2_TYPE_MISUSE, E0302_TYPE_MISUSE),
            (E3_NOT_A_TYPE, E0303_NOT_A_TYPE),
            (E4_OLD_WORD, E0304_OLD_WORD),
            (E5_REGISTER_LIFETIME, E0305_REGISTER_LIFETIME),
            (E6_AMBIGUOUS_NAME, E0306_AMBIGUOUS_NAME),
            (E7_SAVE_BREAK, E0307_SAVE_BREAK),
            (E8_CLASS_GREW, E0308_CLASS_GREW),
            (W1_SAVED_POS, W0301_SAVED_POS),
            (W2_FRACTION_TO_WHOLE, W0302_FRACTION_TO_WHOLE),
            (W_ASSUMED_NUMBER, W0303_ASSUMED_NUMBER),
        ];
        for (short, long) in pairs {
            assert_eq!(canonical_code(short), long, "{short}");
            assert_eq!(canonical_code(long), long, "{long}");
            assert_eq!(short_code(long), Some(short), "{long}");
            assert_eq!(short_code(short), Some(short), "{short}");
        }
        // Legacy long codes and unknown codes pass through unchanged.
        for code in ["E0001", "E0100", "E0221", "E9999", ""] {
            assert_eq!(canonical_code(code), code, "{code}");
            assert_eq!(short_code(code), None, "{code}");
        }
    }

    #[test]
    fn severity_follows_the_code_in_either_spelling() {
        // `Severity::of_code` was the mirror's inherent helper; the re-exported
        // `uw_diag::Severity` has none, so `severity_of` is the one spelling now.
        for code in ["E1", "E2", "E8", "E0301", "E0308", "E0001", ""] {
            assert_eq!(severity_of(code), Severity::Error, "{code}");
        }
        for code in ["W1", "W2", "W3", "W0301", "W0302", "W0303"] {
            assert_eq!(severity_of(code), Severity::Warning, "{code}");
            assert!(severity_of(code).is_warning(), "{code}");
        }
    }

    #[test]
    fn line_col_counts_chars_past_multibyte_text() {
        let text = "ab\nçğü gold\n";
        assert_eq!(line_col(text, 0), (1, 1));
        assert_eq!(line_col(text, 10), (2, 5));
        assert_eq!(line_col(text, 9999), (3, 1));
    }
}
