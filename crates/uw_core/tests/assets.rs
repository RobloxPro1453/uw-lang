//! SAL-D03 (J3): asset fields in the record schemas (`kind = "asset"` in
//! `kit-meta/records/*.toml`) and the matching `Ty::Asset` typing of `mesh.x`.
//!
//! The schema side is declaration-only in this lane: `kind`/`asset_kind` are
//! additive keys alongside the existing `ty` declaration, so every existing
//! schema reader keeps working (C14 owns the `ty` vocabulary itself). The exact field set below is the evidenced one — each
//! field's kit header comment names the value a mesh/texture/material name or
//! an audio file (see the `source` citation on every marked field). Fields the
//! kit leaves ambiguous (`scenes.body_name`, `scene_props.physics_object_name`,
//! `skins.skeleton_name`, `troops.troop_image`) are deliberately not marked.

use uw_core::ast::{Expr, Ident, Path, Span};
use uw_core::ty::{type_of, Ty};

fn span() -> Span {
    Span {
        start: 0,
        end: 0,
        line: 1,
    }
}

fn path(parts: &[&str]) -> Expr {
    Expr::Path(Path {
        parts: parts
            .iter()
            .map(|part| Ident {
                text: (*part).to_owned(),
                span: span(),
            })
            .collect(),
        span: span(),
    })
}

/// `(table, field, asset_kind)` for every `kind = "asset"` declaration, sorted.
fn asset_declarations() -> Vec<(String, String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit-meta/records");
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("kit-meta/records readable")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in &paths {
        let text = std::fs::read_to_string(path).expect("schema readable");
        let table = text
            .lines()
            .find_map(|line| line.strip_prefix("table = \"")?.strip_suffix('"'))
            .expect("table line");
        // Line scan over [[fields]] blocks: the block's `name`, then its
        // `kind`/`asset_kind`/`source` keys. Strict on pairing: a `kind = "asset"`
        // without an `asset_kind` (or vice versa) in the same block fails here.
        let mut field: Option<String> = None;
        let mut kind: Option<String> = None;
        let mut asset_kind: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if line == "[[fields]]" {
                flush(table, &field, &mut kind, &mut asset_kind, &mut out);
                field = None;
            } else if let Some(name) = line
                .strip_prefix("name = \"")
                .and_then(|s| s.strip_suffix('"'))
            {
                // `[[fields.parts]]`/`[[fields.enums]]` sub-blocks also carry a
                // `name`; only the first `name` of a [[fields]] block counts.
                if field.is_none() {
                    field = Some(name.to_owned());
                }
            } else if line == "kind = \"asset\"" {
                kind = Some("asset".to_owned());
            } else if let Some(sub) = line
                .strip_prefix("asset_kind = \"")
                .and_then(|s| s.strip_suffix('"'))
            {
                asset_kind = Some(sub.to_owned());
            }
        }
        flush(table, &field, &mut kind, &mut asset_kind, &mut out);
    }
    out.sort();
    out
}

/// Drains one [[fields]] block's pending asset declaration, if any: `kind` and
/// `asset_kind` must be declared together, and `kind` must be exactly "asset".
fn flush(
    table: &str,
    field: &Option<String>,
    kind: &mut Option<String>,
    asset_kind: &mut Option<String>,
    out: &mut Vec<(String, String, String)>,
) {
    assert_eq!(
        kind.is_some(),
        asset_kind.is_some(),
        "{}:{}: kind/asset_kind must be declared together",
        table,
        field.as_deref().unwrap_or("?")
    );
    if let (Some(field), Some(kind), Some(asset_kind)) = (field, kind.clone(), asset_kind.clone()) {
        assert_eq!(kind, "asset", "{}:{field}", table);
        out.push((table.to_owned(), field.clone(), asset_kind));
    }
    *kind = None;
    *asset_kind = None;
}

#[test]
fn asset_fields_are_exactly_the_evidenced_set() {
    let expected: &[(&str, &str, &str)] = &[
        ("dialogs", "voice_over", "audio"),
        ("items", "meshes", "mesh"),
        ("map_icons", "mesh_name", "mesh"),
        ("menus", "mesh_name", "mesh"),
        ("meshes", "resource_name", "mesh"),
        ("music", "track_file", "audio"),
        ("particle_systems", "mesh_name", "mesh"),
        ("scene_props", "mesh_name", "mesh"),
        ("scenes", "mesh_name", "mesh"),
        ("skins", "beard_meshes", "mesh"),
        ("skins", "beard_textures", "texture"),
        ("skins", "body_mesh", "mesh"),
        ("skins", "calf_mesh", "mesh"),
        ("skins", "face_textures", "texture"),
        ("skins", "hair_meshes", "mesh"),
        ("skins", "hair_textures", "texture"),
        ("skins", "hand_mesh", "mesh"),
        ("skins", "head_mesh", "mesh"),
        ("sounds", "field_3", "audio"),
        ("tableau_materials", "sample_material_name", "material"),
    ];
    let owned = asset_declarations();
    let got: Vec<(&str, &str, &str)> = owned
        .iter()
        .map(|(t, f, k)| (t.as_str(), f.as_str(), k.as_str()))
        .collect();
    assert_eq!(
        got, expected,
        "kind = \"asset\" declarations over the 27 schemas"
    );
}

#[test]
fn asset_fields_keep_their_source_and_still_load_as_schemas() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit-meta/records");
    let schemas = uw_atlas::RecordSchema::load_dir(&dir).expect("record schemas load");
    assert_eq!(schemas.len(), 27);
    let total: usize = schemas.values().map(|schema| schema.fields.len()).sum();
    assert_eq!(total, 203, "declarations add keys, never fields");
    for (table, field, _) in asset_declarations() {
        let schema = &schemas[&table];
        let declared = schema
            .field(&field)
            .unwrap_or_else(|| panic!("{table}.{field} declared"));
        assert!(
            !declared.source.is_empty(),
            "{table}.{field}: every asset declaration cites its kit line"
        );
        assert!(
            !declared.ty.is_empty(),
            "{table}.{field}: the existing `ty` declaration stays alongside the asset keys"
        );
    }
    // The deliberately unmarked ambiguous names stay unmarked.
    for (table, field) in [
        ("scenes", "body_name"),
        ("scene_props", "physics_object_name"),
        ("skins", "skeleton_name"),
        ("skins", "voices"),
        ("troops", "troop_image"),
    ] {
        assert!(
            !asset_declarations()
                .iter()
                .any(|(t, f, _)| t == table && f == field),
            "{table}.{field} must not be marked without kit evidence"
        );
    }
}

#[test]
fn mesh_path_types_as_asset_not_assumed_number() {
    let ty = type_of(&path(&["mesh", "kendi_kilicim"]));
    assert_eq!(ty, Ty::Asset("mesh".to_owned()));
    assert_eq!(ty.name(), "mesh");
    assert_eq!(
        ty.assumed_number(span()),
        None,
        "a known asset is not a guessed number"
    );
    assert_eq!(ty.scale(), None);
    assert!(!ty.is_number() && !ty.is_unknown());
}

#[test]
fn only_the_evidenced_mesh_head_is_an_asset() {
    // Bare `mesh` and deeper paths are not asset identities.
    assert_eq!(type_of(&path(&["mesh"])), Ty::Unknown);
    assert_eq!(type_of(&path(&["mesh", "a", "b"])), Ty::Unknown);
    // No evidenced UW head for texture/audio/material yet: not invented here.
    assert_eq!(type_of(&path(&["texture", "wood"])), Ty::Unknown);
    assert_eq!(type_of(&path(&["sound", "click"])), Ty::Unknown);
    // A record-kind head is not an asset head.
    assert_eq!(type_of(&path(&["troop", "swadian_knight"])), Ty::Unknown);
}
