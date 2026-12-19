//! Embedded record schemas for the Table Editor backend.
//!
//! The 27 `kit-meta/records/*.toml` files are compiled in with `include_str!`
//! (the same table `uw_cli`'s `embedded_meta` carries), so typed record
//! reading works in an installed Studio exe with no repository checkout.
//! Only the schema *layout* is embedded; record *values* still need an atlas
//! (see `table_records::find_atlas`).

use uw_atlas::schema::{RecordSchema, Schema};

/// All 27 record schema TOML files (filename, source text) — mirrors
/// `crates/uw_cli/src/embedded_meta.rs` RECORD_SCHEMAS.
const RECORD_SCHEMAS: &[(&str, &str)] = &[
    ("animations.toml", include_str!("../../../kit-meta/records/animations.toml")),
    ("dialogs.toml", include_str!("../../../kit-meta/records/dialogs.toml")),
    ("factions.toml", include_str!("../../../kit-meta/records/factions.toml")),
    ("info_pages.toml", include_str!("../../../kit-meta/records/info_pages.toml")),
    ("items.toml", include_str!("../../../kit-meta/records/items.toml")),
    ("map_icons.toml", include_str!("../../../kit-meta/records/map_icons.toml")),
    ("menus.toml", include_str!("../../../kit-meta/records/menus.toml")),
    ("meshes.toml", include_str!("../../../kit-meta/records/meshes.toml")),
    ("mission_templates.toml", include_str!("../../../kit-meta/records/mission_templates.toml")),
    ("music.toml", include_str!("../../../kit-meta/records/music.toml")),
    ("particle_systems.toml", include_str!("../../../kit-meta/records/particle_systems.toml")),
    ("parties.toml", include_str!("../../../kit-meta/records/parties.toml")),
    ("party_templates.toml", include_str!("../../../kit-meta/records/party_templates.toml")),
    ("postfx_params.toml", include_str!("../../../kit-meta/records/postfx_params.toml")),
    ("presentations.toml", include_str!("../../../kit-meta/records/presentations.toml")),
    ("quests.toml", include_str!("../../../kit-meta/records/quests.toml")),
    ("scene_props.toml", include_str!("../../../kit-meta/records/scene_props.toml")),
    ("scenes.toml", include_str!("../../../kit-meta/records/scenes.toml")),
    ("scripts.toml", include_str!("../../../kit-meta/records/scripts.toml")),
    ("simple_triggers.toml", include_str!("../../../kit-meta/records/simple_triggers.toml")),
    ("skills.toml", include_str!("../../../kit-meta/records/skills.toml")),
    ("skins.toml", include_str!("../../../kit-meta/records/skins.toml")),
    ("sounds.toml", include_str!("../../../kit-meta/records/sounds.toml")),
    ("strings.toml", include_str!("../../../kit-meta/records/strings.toml")),
    ("tableau_materials.toml", include_str!("../../../kit-meta/records/tableau_materials.toml")),
    ("triggers.toml", include_str!("../../../kit-meta/records/triggers.toml")),
    ("troops.toml", include_str!("../../../kit-meta/records/troops.toml")),
];

/// Parses all embedded record schemas.
pub(crate) fn load_embedded_schemas() -> Result<Vec<Schema>, String> {
    let mut schemas = Vec::with_capacity(RECORD_SCHEMAS.len());
    for (name, text) in RECORD_SCHEMAS {
        schemas.push(
            Schema::from_toml(text)
                .map_err(|e| format!("embedded:kit-meta/records/{name}: {e}"))?,
        );
    }
    Ok(schemas)
}

/// Parses the same embedded schemas through the defaults-aware reader
/// (`RecordSchema`), which carries the `default` column and `is_required`.
pub(crate) fn load_embedded_record_schemas() -> Result<Vec<RecordSchema>, String> {
    let mut schemas = Vec::with_capacity(RECORD_SCHEMAS.len());
    for (name, text) in RECORD_SCHEMAS {
        schemas.push(
            RecordSchema::from_toml_str(text)
                .map_err(|e| format!("embedded:kit-meta/records/{name}: {e}"))?,
        );
    }
    Ok(schemas)
}

/// The table a record kind word belongs to: the schema whose `kind` matches,
/// with the compiler's party exception (`town`/`castle`/`village` are
/// parties — `uw_core::lower::declare`).
pub(crate) fn table_for_kind<'a>(schemas: &'a [Schema], kind: &str) -> Option<&'a Schema> {
    if let Some(schema) = schemas.iter().find(|s| s.kind == kind) {
        return Some(schema);
    }
    if matches!(kind, "town" | "castle" | "village") {
        return schemas.iter().find(|s| s.table == "parties");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_27_record_schemas_parse_from_embedded_sources() {
        let schemas = load_embedded_schemas().expect("embedded schemas parse");
        assert_eq!(schemas.len(), 27);
        assert!(schemas.iter().any(|s| s.table == "troops" && s.kind == "troop"));
        assert!(schemas.iter().any(|s| s.table == "quests"));
        // party-kind exception resolves through the parties schema
        let parties = table_for_kind(&schemas, "town").expect("town is a party kind");
        assert_eq!(parties.table, "parties");
        assert!(table_for_kind(&schemas, "no_such_kind").is_none());
    }
}
