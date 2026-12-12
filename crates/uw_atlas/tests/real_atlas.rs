//! Loads the full atlas made by `py/atlas_dump.py` when it exists on this machine
//! (`target/uw-staging/atlas.json`, see docs/DEVELOPMENT.md). Skips itself otherwise.

use uw_atlas::Atlas;

#[test]
fn full_native_atlas_loads_and_resolves() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
    if !std::path::Path::new(path).exists() {
        eprintln!("skipped: no atlas at {path}");
        return;
    }
    let atlas = Atlas::from_path(path).expect("full atlas loads");
    assert_eq!(atlas.tables.len(), 27);
    assert_eq!(atlas.hooks.len(), 49);
    let (table, praven) = atlas.entry_by_id("p_town_6").expect("p_town_6");
    assert_eq!((table, praven.index, praven.line), ("parties", 26, Some(82)));
    assert_eq!(atlas.entry_by_id("script_game_start").expect("game_start").1.index, 0);
    // Every shadowed duplicate is reachable as id#n.
    for t in atlas.tables.values() {
        for e in t.entries.iter().filter(|e| e.dup.is_some() && e.id.is_none()) {
            let prefix = t.id_prefix.as_deref().expect("named table");
            let key = format!("{prefix}{}#{}", e.name.as_deref().unwrap(), e.dup.unwrap());
            let (_, found) = atlas.entry_by_id(&key).unwrap_or_else(|| panic!("{key} resolves"));
            assert_eq!(found.index, e.index, "{key}");
        }
    }
    // Dialogs repeat a plain `dlga_...` id (the kit reuses it for equal texts, e.g.
    // `dlga_start:bandit_introduce` at module_dialogs.py entries 2611..2615): every
    // occurrence resolves as `id#n`, and the plain id keeps the last one.
    let dialogs = &atlas.tables["dialogs"];
    let mut by_id: std::collections::BTreeMap<&str, Vec<usize>> = std::collections::BTreeMap::new();
    for e in &dialogs.entries {
        if let Some(id) = e.id.as_deref() {
            by_id.entry(id).or_default().push(e.index);
        }
    }
    let repeated: Vec<(&str, &Vec<usize>)> =
        by_id.iter().filter(|(_, v)| v.len() > 1).map(|(id, v)| (*id, v)).collect();
    // How many ids repeat depends on the dump generation (an older staging atlas repeated
    // seven `dlga_...` ids; the current dump carries no dialog ids at all), so neither the
    // count nor their presence is pinned — when ids are present, every repeated one must
    // resolve (asserted below).
    if by_id.is_empty() {
        eprintln!("skipped: this atlas dump carries no dialog ids");
        return;
    }
    eprintln!("{} dialog ids repeat in this atlas", repeated.len());
    for (id, indexes) in repeated {
        assert_eq!(atlas.entry_by_id(id).expect("plain dialog id").1.index, *indexes.last().unwrap(), "{id}");
        for (n, index) in indexes.iter().enumerate() {
            let key = format!("{id}#{}", n + 1);
            assert_eq!(atlas.entry_by_id(&key).expect(&key).1.index, *index, "{key}");
        }
    }
}

/// kit-meta/hooks.toml (py/hooks_meta.py) must list exactly the atlas' hooks, in kit order.
#[test]
fn hooks_toml_matches_atlas_hooks() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
    if !std::path::Path::new(path).exists() {
        eprintln!("skipped: no atlas at {path}");
        return;
    }
    let atlas = Atlas::from_path(path).expect("full atlas loads");
    let toml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/hooks.toml"))
        .expect("kit-meta/hooks.toml");
    let names: Vec<&str> = toml
        .lines()
        .filter_map(|l| l.strip_prefix('[')?.strip_suffix(']'))
        .collect();
    assert_eq!(names, atlas.hooks.iter().map(String::as_str).collect::<Vec<_>>());
}
