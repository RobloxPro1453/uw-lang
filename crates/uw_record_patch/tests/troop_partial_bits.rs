//! SAL-A18 pin: a troop `attributes` literal that names only some packed parts
//! (`{strength 12}`, missing agility/intelligence/charisma/level) is refused
//! downstream by `apply_record_fields` — `None` plus a single `E0218` — instead
//! of silently zeroing the unseen bits. This is the downstream half of the
//! boundary `uw_core`'s spawn-records completeness check relies on: it leaves
//! typed `bits` fields to this encoder (see
//! `declare_spawn_check_leaves_typed_bits_fields_to_the_downstream_encoder`).
//!
//! Kept against the public API in `tests/` so it survives the `uw_check`
//! schema-reader move (SAL-A15) without touching `lib.rs`.

use uw_atlas::Atlas;
use uw_decomp::records::Schema;
use uw_diag::{Diagnostic, Span};
use uw_record_patch::{apply_record_fields, E0218_TROOP_FIELD};

/// The same tiny atlas `lib.rs`'s own tests use: one Native troop.
fn troop_atlas() -> Atlas {
    let text = r#"{
      "schema": 1, "kit_hash": "troop",
      "ops": [], "hooks": ["game_start"], "ranges": [], "constants": [],
      "tables": {
        "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
          "entries": [
            {"index":0,"name":"swadian_crossbowman","id":"trp_swadian_crossbowman","dup":null,"line":378,
             "value":{"list":["swadian_crossbowman","Swadian Crossbowman","Swadian Crossbowmen",1041,0,0,15,{"list":[]},107374184469,153,0,"face_a","face_b"]}}
          ]}
      }
    }"#;
    Atlas::from_str(text).expect("the troop atlas loads")
}

/// The troop layout of the kit (`kit-meta/records/troops.toml`).
fn troops_schema() -> Schema {
    Schema::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records/troops.toml"))
        .expect("the troops schema loads")
}

#[test]
fn partial_attributes_literal_is_refused_with_a_single_e0218() {
    let atlas = troop_atlas();
    let schema = troops_schema();
    let copied = atlas.tables["troops"].entries[0].clone();

    // One whole-field write of `attributes` naming only `strength`: the record
    // text for a `bits` field, but partial — agility/intelligence/charisma/level
    // are unseen, so the downstream encoder must refuse the write.
    let text = "attributes {strength 12}";
    let name_span = Span { start: 0, end: "attributes".len() };
    let field_span = Span { start: 0, end: text.len() };
    let fields = vec![("attributes".to_owned(), "{strength 12}".to_owned(), name_span, field_span)];

    let mut errors: Vec<Diagnostic> = Vec::new();
    let result = {
        let mut sink = |d: Diagnostic| errors.push(d);
        apply_record_fields(
            &atlas,
            "troop",
            &schema,
            &copied,
            None,
            &fields,
            Span { start: 0, end: text.len() },
            &mut sink,
        )
    };

    assert_eq!(result, None, "a partial `attributes` literal makes no record");
    assert_eq!(errors.len(), 1, "exactly one diagnostic, got: {errors:?}");
    assert_eq!(errors[0].code, E0218_TROOP_FIELD, "the single diagnostic is E0218");
    assert_eq!(errors[0].code, "E0218");
    assert!(
        errors[0].message.contains("attributes"),
        "the diagnostic names the field: {}",
        errors[0].message
    );
    assert_eq!(errors[0].span, field_span, "the diagnostic points at the written field");
}
