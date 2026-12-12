//! Record-field application: applying written fields to a copied Native record through its
//! schema, and the in-place `override <kind>.<name> { … }` patch built from it.
//!
//! Extracted from `uw_check` (E14 step 1a) so the schema/atlas-bound record machinery has its
//! own crate: `uw_check` re-exports these functions (and the `E0208`/`E0218` codes) so its
//! existing paths keep working. The pure record-text helpers stay in `uw_patch::record`, and
//! printing/parsing a record through its schema stays in `uw_decomp::records`; this crate is
//! the layer that combines them (a `uw_patch -> uw_decomp` edge itself would cycle through
//! `uw_lower`, which is why this code cannot live in `uw_patch`). The schema reader type itself
//! (`Schema`) comes from `uw_atlas::schema` (SAL-A15), not from `uw_decomp`.

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};
use uw_atlas::schema::Schema;
use uw_decomp::records;
use uw_diag::{suggest, Diagnostic, SourceFile, Span};
use uw_patch::record::{parse_record_fields, printed_field, py_record, record_text, same_shape, set_part};
use uw_patch::{Action, Patch};

/// The canonical long spellings come from the one shared resolver,
/// [`uw_diag::catalog_long`], so this crate owns no copy of the lookup (the
/// same technique `uw_check` uses for its remaining `E02xx` codes).
pub const E0208_BAD_ID: &str = uw_diag::catalog_long("E0208_BAD_ID");
/// A field or field value of a `<kind> … like …` copy that the copied record does not take
/// (T-092 troops, T-099 parties).
pub const E0218_TROOP_FIELD: &str = uw_diag::catalog_long("E0218_TROOP_FIELD");

fn diag(code: &'static str, message: String, span: Span, help: Option<String>) -> Diagnostic {
    Diagnostic { code, message, span, notes: Vec::new(), help }
}

/// The record text `text` read back as the atlas value of the `kind` record, or the reader's
/// complaint. Free function (E14 step 2): takes the atlas explicitly instead of `&self`.
pub fn read_record_value(atlas: &Atlas, kind: &str, schema: &Schema, text: &str) -> Result<Json, String> {
    let mut compile = |_block: &str| Err(format!("a {kind} record has no operation block"));
    records::parse_with_blocks(atlas, schema, text, &mut compile).map(|(_id, value)| value)
}

/// Applies `fields` to the copied record and returns it as Python source. Errors go to
/// `on_error`, and the
/// atlas is an explicit argument, so `patch_record_entry` needs no dummy `Ctx`. It lives in
/// this crate (not `uw_patch`) because it needs `uw_decomp::records::{print_with_blocks,
/// parse_with_blocks}`, and `uw_patch -> uw_decomp` cycles through `uw_lower`.
pub fn apply_record_fields(
    atlas: &Atlas,
    kind: &str,
    schema: &Schema,
    copied: &Entry,
    new_id: Option<&str>,
    fields: &[(String, String, Span, Span)],
    span: Span,
    on_error: &mut dyn FnMut(Diagnostic),
) -> Option<String> {
    // The copied record as record text (kit-meta/records layout), one `  <field> <value>` line
    // each: the same text `uw new --from native` writes, and it reads back exactly as the atlas
    // holds it (typed fields decode and encode through the schema).
    let text = records::print_with_blocks(atlas, schema, copied, &[], &mut |_| String::new());
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some(id) = new_id {
        // The first line names the record that was copied (`troop swadian_crossbowman {`).
        if let Some(first) = lines.first_mut() {
            *first = format!("{} {id} {{", schema.kind);
        }
        // The record's own id field names it too (`  id swadian_crossbowman`): the copy is `id`.
        let Some(named) = lines.iter_mut().find(|line| printed_field(line) == Some("id")) else {
            on_error(diag(
                E0218_TROOP_FIELD,
                format!("a copied {kind} needs the `id` field of its schema to take the new id"),
                span,
                Some(format!("kit-meta/records/{}.toml names the record id with `id`", schema.table)),
            ));
            return None;
        };
        *named = format!("  id {id}");
    }
    let mut read: Option<Json> = None;
    // Errors accumulate: every bad field is told about in one run (its line is rolled back),
    // instead of the user fixing one field per build.
    let mut failed = false;
    'fields: for (name, value, name_span, field_span) in fields {
        let name = name.as_str();
        let before_lines = lines.clone();
        if name == "id" {
            let (msg, help) = match new_id {
                Some(id) => (
                    format!("the id of the new {kind} comes from `{kind} {id} like …`, not from a field"),
                    format!("remove this line; the copy is `{id}`"),
                ),
                None => (
                    format!("the id of an overridden {kind} cannot be changed: references to it would break"),
                    "remove this line; an `override` keeps the Native record's id".into(),
                ),
            };
            on_error(diag(E0208_BAD_ID, msg, *name_span, Some(help)));
            failed = true;
            continue 'fields;
        }
        if schema.fields.iter().any(|whole| whole.name == name) {
            let Some(line) = lines.iter_mut().find(|line| printed_field(line) == Some(name)) else {
                on_error(diag(
                    E0218_TROOP_FIELD,
                    format!("`{}` has no `{name}` field to change", copied.name.as_deref().unwrap_or("this record")),
                    *name_span,
                    None,
                ));
                failed = true;
                continue 'fields;
            };
            *line = format!("  {name} {value}");
        } else if let Some(whole) = schema.fields.iter().find(|whole| whole.parts.iter().any(|part| part.name == name)) {
            // A part of a packed field: `agility 18` is a part of `attributes {…}`.
            let Some(line) = lines.iter_mut().find(|line| printed_field(line) == Some(whole.name.as_str())) else {
                on_error(diag(
                    E0218_TROOP_FIELD,
                    format!("`{}` has no `{}` field to change", copied.name.as_deref().unwrap_or("this record"), whole.name),
                    *name_span,
                    None,
                ));
                failed = true;
                continue 'fields;
            };
            match set_part(line, name, value) {
                Some(rewritten) => *line = rewritten,
                None => {
                    on_error(diag(
                        E0218_TROOP_FIELD,
                        format!("`{}` of this {kind} is not written as a named field set", whole.name),
                        *name_span,
                        Some(format!("write the whole field instead: `{} {value}`", whole.name)),
                    ));
                    failed = true;
                    continue 'fields;
                }
            }
        } else {
            let mut candidates: Vec<&str> = Vec::new();
            for whole in &schema.fields {
                candidates.push(whole.name.as_str());
                candidates.extend(whole.parts.iter().map(|part| part.name.as_str()));
            }
            let help = suggest(name, candidates).map(|s| format!("did you mean '{s}'?"));
            on_error(diag(
                E0218_TROOP_FIELD,
                format!("'{name}' is not a field of a {kind}"),
                *name_span,
                help.or_else(|| Some(format!("`uw new --from native` writes every {kind} field of the kit"))),
            ));
            failed = true;
            continue 'fields;
        }
        // Read the record back after every field, so a value the record does not take is
        // reported on the line that wrote it.
        let text = record_text(&lines);
        match read_record_value(atlas, kind, schema, &text) {
            Ok(value_json) if same_shape(&copied.value, &value_json) => read = Some(value_json),
            Ok(_) => {
                on_error(diag(
                    E0218_TROOP_FIELD,
                    format!("`{name} {value}` is not a value `{name}` takes"),
                    *field_span,
                    Some("write the value as record text writes it, e.g. `level 22` or `name \"Elite Crossbowman\"`".into()),
                ));
                lines = before_lines;
                failed = true;
                continue 'fields;
            }
            Err(problem) => {
                on_error(diag(
                    E0218_TROOP_FIELD,
                    format!("`{name} {value}` is not a value a {kind} field takes: {problem}"),
                    *field_span,
                    Some("write the value as record text writes it, e.g. `level 22` or `name \"Elite Crossbowman\"`".into()),
                ));
                lines = before_lines;
                failed = true;
                continue 'fields;
            }
        }
    }
    if failed {
        return None;
    }
    let value = match read {
        Some(value) => value,
        None => match read_record_value(atlas, kind, schema, &record_text(&lines)) {
            Ok(value) => value,
            Err(problem) => {
                on_error(diag(
                    E0218_TROOP_FIELD,
                    format!("this {kind} is not read as a {kind} record: {problem}"),
                    span,
                    None,
                ));
                return None;
            }
        },
    };
    Some(py_record(&value))
}

/// Applies an in-place core-language record override (`override <kind>.<name> { <body> }`) directly
/// against the resolved atlas entry (`table_name`, `entry_ref`, where `entry_ref` is `name` or `name#n`),
/// without going through legacy `uw_syntax` (so `#n` occurrences, `//` comments, tables without `ref_tag`
/// like `info_pages`/`postfx_params`/`skins`, and tables whose first field is `field_1` like `sounds`/`strings`
/// all work uniformly).
pub fn patch_record_entry(
    atlas: &Atlas,
    schemas: &[Schema],
    table_name: &str,
    entry_ref: &str,
    kind: &str,
    body: &str,
    origin: &str,
) -> Result<Patch, String> {
    patch_record(atlas, schemas, table_name, entry_ref, kind, body, origin, None)
}

/// The copy half of a core `new <kind> <id> like <like> { <body> }` declaration: copies the
/// `like_ref` entry (a name, or `name#n` for a repeated name), applies the written fields and
/// renames the copy to `new_id`, as an [`Action::NewRecord`] patch. This is the record-layer
/// replacement for the legacy text tour (`<kind> <id> like <like> { … }` re-parsed and checked
/// by `uw_check`'s old front end) that the core build used to take for appended records.
pub fn patch_new_record(
    atlas: &Atlas,
    schemas: &[Schema],
    table_name: &str,
    like_ref: &str,
    kind: &str,
    new_id: &str,
    body: &str,
    origin: &str,
) -> Result<Patch, String> {
    patch_record(atlas, schemas, table_name, like_ref, kind, body, origin, Some(new_id))
}

/// The label an entry answers to when a patch names it: its Native name, or the
/// first string of its record for unnamed tables (sounds/strings carry the id there).
fn entry_label(e: &Entry) -> Option<&str> {
    e.name.as_deref().or_else(|| {
        e.value
            .as_array()
            .or_else(|| e.value.get("list").and_then(Json::as_array))
            .and_then(|a| a.first())
            .and_then(Json::as_str)
    })
}

/// The one core both patch entry points share (they differed only in the final
/// [`Patch`] they build and in two error wordings): resolve `entry_ref` (`name` or
/// `name#n`) in `table_name`, apply `body`'s fields to that record, and — for a
/// copy (`new_id` given) — rename it to `new_id` as an [`Action::NewRecord`], else
/// replace it in place as an [`Action::ReplaceRecord`].
#[allow(clippy::too_many_arguments)] // the two public entry points' parameters, merged
fn patch_record(
    atlas: &Atlas,
    schemas: &[Schema],
    table_name: &str,
    entry_ref: &str,
    kind: &str,
    body: &str,
    origin: &str,
    new_id: Option<&str>,
) -> Result<Patch, String> {
    let Some(table) = atlas.tables.get(table_name) else {
        return Err(format!("{origin}: the atlas has no table '{table_name}'"));
    };
    let Some(schema) = schemas.iter().find(|s| s.table == table_name) else {
        return Err(format!("{origin}: no record schema loaded for table '{table_name}' (kit-meta/records/{table_name}.toml)"));
    };
    let (base, occ) = match entry_ref.split_once('#') {
        Some((b, n)) => (
            b,
            Some(n.parse::<usize>().map_err(|_| format!("{origin}: bad occurrence in '{entry_ref}'"))?),
        ),
        None => (entry_ref, None),
    };
    let hits: Vec<&Entry> = table
        .entries
        .iter()
        .filter(|e| entry_label(e).is_some_and(|n| n.eq_ignore_ascii_case(base)))
        .collect();
    // The refusal says which case it is: the name is absent, `#0` was written, the occurrence
    // runs past the hits, or the name is ambiguous without an occurrence. (Saying "no such
    // record" for an ambiguous name sends the user hunting for a record that exists.)
    let no_such = || match new_id {
        Some(_) => format!("{origin}: the atlas has no {kind} '{entry_ref}' in '{table_name}' to copy"),
        None => format!("{origin}: the atlas has no {kind} '{entry_ref}' in '{table_name}'"),
    };
    let copied = match occ {
        Some(0) => {
            return Err(format!(
                "{origin}: occurrence #0 in '{entry_ref}' is invalid; occurrences start at 1 ('{base}#1' is the first)"
            ));
        }
        Some(n) => hits.get(n - 1).copied().ok_or_else(|| {
            if hits.is_empty() {
                no_such()
            } else {
                format!(
                    "{origin}: '{base}' occurs {} time(s) in '{table_name}'; occurrence #{n} in '{entry_ref}' does not exist",
                    hits.len()
                )
            }
        })?,
        None if hits.is_empty() => return Err(no_such()),
        None if hits.len() == 1 => hits[0],
        None => {
            return Err(format!(
                "{origin}: '{base}' is ambiguous in '{table_name}': {} records share the name; name one with an occurrence, e.g. '{base}#1'",
                hits.len()
            ));
        }
    };

    let fields = parse_record_fields(body).map_err(|e| format!("{origin}: {e}"))?;
    let file = SourceFile::new(origin.to_owned(), body.to_owned());
    let span = Span { start: 0, end: body.len() };
    let mut errors: Vec<Diagnostic> = Vec::new();
    let value = {
        let mut sink = |d: Diagnostic| errors.push(d);
        apply_record_fields(atlas, kind, schema, copied, new_id, &fields, span, &mut sink)
    };
    if !errors.is_empty() {
        return Err(errors.iter().map(|e| e.render(&file)).collect::<Vec<_>>().join("\n"));
    }
    let Some(value) = value else {
        return Err(match new_id {
            Some(id) => format!("{origin}: `new {kind}.{id}` made no record"),
            None => format!("{origin}: `override {kind}.{entry_ref}` made no record"),
        });
    };
    let (entry, action) = match new_id {
        Some(id) => (id.to_owned(), Action::NewRecord { value }),
        None => (entry_ref.to_owned(), Action::ReplaceRecord { value }),
    };
    Ok(Patch {
        module: table.module.clone(),
        var: table.var.clone(),
        entry,
        path: Vec::new(),
        action,
        ops: Vec::new(),
        origin: origin.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny atlas with one Native troop (the same fixture `uw_check`'s copy/override tests use).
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
    fn patch_record_entry_replaces_one_entry_in_place() {
        let atlas = troop_atlas();
        let patch = patch_record_entry(
            &atlas,
            &[troops_schema()],
            "troops",
            "swadian_crossbowman",
            "troop",
            "agility 18",
            "mod.uw:1",
        )
        .expect("the override patches");
        assert_eq!(
            (patch.module.as_str(), patch.var.as_str(), patch.entry.as_str()),
            ("module_troops", "troops", "swadian_crossbowman")
        );
        assert!(patch.path.is_empty());
        let Action::ReplaceRecord { value } = &patch.action else { panic!("{:?}", patch.action) };
        assert!(value.starts_with("[\"swadian_crossbowman\""), "keeps its own id: {value}");

        let err = patch_record_entry(
            &atlas,
            &[troops_schema()],
            "troops",
            "swadian_crossbowman",
            "troop",
            "yokboyle_alan 1",
            "mod.uw:1",
        )
        .expect_err("an unknown field is reported");
        assert!(err.contains("yokboyle_alan"), "{err}");
        assert!(err.contains("E0218"), "{err}");
    }

    #[test]
    fn patch_new_record_copies_like_and_renames_the_id() {
        let atlas = troop_atlas();
        let patch = patch_new_record(
            &atlas,
            &[troops_schema()],
            "troops",
            "swadian_crossbowman",
            "troop",
            "elite_crossbowman",
            "agility 18",
            "mod.uw:1",
        )
        .expect("the new record patches");
        assert_eq!(
            (patch.module.as_str(), patch.var.as_str(), patch.entry.as_str()),
            ("module_troops", "troops", "elite_crossbowman")
        );
        assert!(patch.path.is_empty() && patch.ops.is_empty());
        let Action::NewRecord { value } = &patch.action else { panic!("{:?}", patch.action) };
        assert!(value.starts_with("[\"elite_crossbowman\""), "the copy carries the new id: {value}");

        let err = patch_new_record(
            &atlas,
            &[troops_schema()],
            "troops",
            "yokboyle_biri",
            "troop",
            "elite_crossbowman",
            "agility 18",
            "mod.uw:1",
        )
        .expect_err("an unknown like target is reported");
        assert!(err.contains("has no troop 'yokboyle_biri'"), "{err}");
    }

    /// The troop atlas with the same troop name twice (duplicate names do repeat in Native).
    fn dup_troop_atlas() -> Atlas {
        let text = r#"{
          "schema": 1, "kit_hash": "troop",
          "ops": [], "hooks": ["game_start"], "ranges": [], "constants": [],
          "tables": {
            "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
              "entries": [
                {"index":0,"name":"swadian_crossbowman","id":"trp_swadian_crossbowman","dup":null,"line":378,
                 "value":{"list":["swadian_crossbowman","Swadian Crossbowman","Swadian Crossbowmen",1041,0,0,15,{"list":[]},107374184469,153,0,"face_a","face_b"]}},
                {"index":1,"name":"swadian_crossbowman","id":"trp_swadian_crossbowman","dup":0,"line":379,
                 "value":{"list":["swadian_crossbowman","Swadian Crossbowman","Swadian Crossbowmen",1041,0,0,15,{"list":[]},107374184469,153,0,"face_a","face_b"]}}
              ]}
          }
        }"#;
        Atlas::from_str(text).expect("the dup troop atlas loads")
    }

    #[test]
    fn ambiguous_and_bad_occurrence_refs_say_what_is_wrong() {
        let atlas = dup_troop_atlas();
        let err = patch_record_entry(&atlas, &[troops_schema()], "troops", "swadian_crossbowman", "troop", "agility 18", "mod.uw:1")
            .expect_err("a bare duplicated name is ambiguous");
        assert!(err.contains("ambiguous") && err.contains("2 records share the name") && err.contains("swadian_crossbowman#1"), "{err}");
        let err = patch_record_entry(&atlas, &[troops_schema()], "troops", "swadian_crossbowman#0", "troop", "agility 18", "mod.uw:1")
            .expect_err("#0 is not an occurrence");
        assert!(err.contains("#0") && err.contains("occurrences start at 1"), "{err}");
        let err = patch_record_entry(&atlas, &[troops_schema()], "troops", "swadian_crossbowman#9", "troop", "agility 18", "mod.uw:1")
            .expect_err("#9 runs past the hits");
        assert!(err.contains("occurs 2 time(s)") && err.contains("#9") && err.contains("does not exist"), "{err}");
        // And the disambiguated form works.
        patch_record_entry(&atlas, &[troops_schema()], "troops", "swadian_crossbowman#2", "troop", "agility 18", "mod.uw:1")
            .expect("occurrence #2 patches");
    }

    #[test]
    fn every_bad_field_is_reported_in_one_run() {
        let atlas = troop_atlas();
        let err = patch_record_entry(
            &atlas,
            &[troops_schema()],
            "troops",
            "swadian_crossbowman",
            "troop",
            "yokboyle_alan 1\nbaska_yok 2",
            "mod.uw:1",
        )
        .expect_err("both unknown fields are reported together");
        assert!(err.contains("yokboyle_alan") && err.contains("baska_yok"), "{err}");
    }

    #[test]
    fn code_consts_match_the_diag_catalog() {
        for (value, name, long) in
            [(E0208_BAD_ID, "E0208_BAD_ID", "E0208"), (E0218_TROOP_FIELD, "E0218_TROOP_FIELD", "E0218")]
        {
            assert_eq!(value, long, "{name}");
            let entry =
                uw_diag::CATALOG.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("{name} catalogued"));
            assert_eq!(entry.long, value, "{name}");
            assert_eq!(uw_diag::canonical_code(value), value, "{name}");
        }
    }
}
