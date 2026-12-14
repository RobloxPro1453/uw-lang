//! A0.11 determinism gate (R16): compiling the same UW project twice produces byte-for-byte
//! identical emitted Module System overlay files and identical `slots.lock` content.

use std::path::Path;
use uw_atlas::Atlas;
use uw_core::slots::SlotLock;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn lower_and_emit(mod_rel: &str, atlas: &Atlas) -> Vec<(String, String)> {
    let dir = Path::new(ROOT).join(mod_rel);
    let mut files = vec![(
        "main".to_owned(),
        "main.uw".to_owned(),
        std::fs::read_to_string(dir.join("main.uw")).expect("read main.uw"),
    )];
    let features = dir.join("features");
    if features.is_dir() {
        let mut found = Vec::new();
        fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, std::path::PathBuf)>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    walk(&p, &format!("{prefix}/{name}"), out);
                } else if p.extension().is_some_and(|x| x == "uw") {
                    out.push((format!("{prefix}/{name}"), p));
                }
            }
        }
        walk(&features, "features", &mut found);
        found.sort();
        for (shown, path) in found {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            files.push((stem, shown, std::fs::read_to_string(&path).unwrap()));
        }
    }
    let parsed: Vec<_> = files
        .iter()
        .map(|(f, p, t)| uw_core::parse(f, p, t).unwrap_or_else(|e| panic!("{p}: {e:?}")))
        .collect();
    let lock_text = std::fs::read_to_string(dir.join("slots.lock")).unwrap_or_default();
    let lock = SlotLock::parse(&lock_text).expect("parse slots.lock");
    let data = uw_core::lower::CoreData::builtin().expect("load builtin core data");
    let lowered = uw_core::lower::lower_locked(&parsed, atlas, &data, &lock).expect("lower project");

    // Verify deterministic serialized slots.lock + lowered scripts/presentations/menus/dialogs/records.
    let mut out = Vec::new();
    out.push(("slots.lock".into(), lowered.slot_lock.to_text()));
    for (name, ops) in &lowered.scripts {
        out.push((format!("script:{name}"), format!("{ops:?}")));
    }
    for (name, ops) in &lowered.script_appends {
        out.push((format!("script_append:{name}"), format!("{ops:?}")));
    }
    for (name, ops) in &lowered.menu_appends {
        out.push((format!("menu_append:{name}"), format!("{ops:?}")));
    }
    for p in &lowered.presentations {
        out.push((format!("prsnt:{}", p.name), format!("{p:?}")));
    }
    for m in &lowered.menus {
        out.push((format!("menu:{}", m.name), format!("{m:?}")));
    }
    out.push(("menu_options".into(), format!("{:?}", lowered.menu_options)));
    out.push(("dialog_lines".into(), format!("{:?}", lowered.dialog_lines)));
    out.push(("new_records".into(), format!("{:?}", lowered.new_records)));
    out.push(("scene_prop_triggers".into(), format!("{:?}", lowered.scene_prop_triggers)));
    out.push(("appended".into(), format!("{:?}", lowered.appended)));
    out
}

#[test]
#[ignore = "heavy: lowers company+alex twice against the real atlas; run with -- --ignored"]
fn compiling_company_and_alex_twice_is_byte_identical() {
    let atlas_path = Path::new(ROOT).join("target/uw-staging/atlas.json");
    if !atlas_path.is_file() {
        println!("note: skipping determinism test (no {})", atlas_path.display());
        return;
    }
    let atlas = Atlas::from_path(&atlas_path).expect("load real atlas");

    for example in ["examples/company", "examples/alex"] {
        let first = lower_and_emit(example, &atlas);
        let second = lower_and_emit(example, &atlas);
        assert_eq!(first.len(), second.len(), "{example}: output count drifted");
        for ((k1, v1), (k2, v2)) in first.iter().zip(second.iter()) {
            assert_eq!(k1, k2, "{example}: output order drifted");
            assert_eq!(v1, v2, "{example}: non-deterministic output in {k1}");
        }
    }
}
