//! Built-in record schemas (`kit-meta/records/*.toml`) and `lib/core.uw` embedded into `uw.exe`,
//! so standalone releases compile `new <kind> <id> like …` and `lib` words from any folder without
//! needing the Git repository checkout on disk.

use uw_decomp::records::Schema;

/// Built-in `lib/core.uw` fallback when no `lib/` folder exists on disk.
pub const BUILTIN_LIB_CORE: &str = include_str!("../../../lib/core.uw");

/// All 27 record schema TOML files (filename, source text).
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
pub fn load_builtin_schemas() -> Result<Vec<Schema>, String> {
    let mut schemas = Vec::with_capacity(RECORD_SCHEMAS.len());
    for (name, text) in RECORD_SCHEMAS {
        schemas.push(
            Schema::from_toml(text)
                .map_err(|e| format!("embedded:kit-meta/records/{name}: {e}"))?,
        );
    }
    Ok(schemas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_27_record_schemas_parse_from_embedded_sources() {
        let schemas = load_builtin_schemas().expect("embedded schemas parse");
        assert_eq!(schemas.len(), 27);
        assert!(schemas.iter().any(|s| s.table == "troops"));
        assert!(schemas.iter().any(|s| s.table == "scene_props"));
        assert!(schemas.iter().any(|s| s.table == "quests"));
    }
}
