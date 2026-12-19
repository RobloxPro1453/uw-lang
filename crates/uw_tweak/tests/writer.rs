//! Safe writer: atomic rename, backups (.uw-studio/backups/tweak + manifest, last 20),
//! TOCTOU, external override conflict, stale template refusal and change-write-read roundtrip.

mod common;

use std::fs;
use std::path::Path;

use uw_core::native_lock::NativeLock;
use uw_tweak::writer::{atomic_write_with_fault, AtomicFault, MAX_BACKUPS_PER_FILE};
use uw_tweak::{atomic_write, generate, read_assignments, BackupManager, Catalog, Templates, TweakError, Writer};

use common::{cleanup, norm, pinned_lock, state, temp_project};

fn setup() -> (Catalog, Templates, NativeLock) {
    (Catalog::builtin().unwrap(), Templates::builtin().unwrap(), pinned_lock())
}

#[test]
fn first_write_is_atomic_then_overwrite_makes_a_backup_and_round_trips() {
    let (catalog, templates, lock) = setup();
    let root = temp_project("apply_roundtrip");
    let first = generate(&catalog, &templates, &state(&[("PartySize_BaseSize", 40)])).unwrap();
    let writer = Writer::new(&root, &templates, None, Some(&lock));
    let result = writer.apply("ayarlar/denge.uw", &first, None).unwrap();
    assert!(result.created);
    assert!(result.backup.is_none());
    assert_eq!(result.bytes_written, first.source.len());
    let target = root.join("ayarlar/denge.uw");
    assert_eq!(norm(&fs::read_to_string(&target).unwrap()), first.source);
    assert!(!BackupManager::new(&root).manifest_path().exists(), "no backup before the first file exists");

    // Read back from disk.
    let before = fs::read(&target).unwrap();
    let read = read_assignments(&fs::read_to_string(&target).unwrap(), &catalog).unwrap();
    assert_eq!(read, state(&[("PartySize_BaseSize", 40)]));

    // Second write (with an expected snapshot) changes another setting, backs up the old bytes.
    let second = generate(
        &catalog,
        &templates,
        &state(&[("PartySize_BaseSize", 40), ("TroopWages_BaseWageDivider", 20)]),
    )
    .unwrap();
    let result = writer.apply("ayarlar/denge.uw", &second, Some(&before)).unwrap();
    assert!(!result.created);
    let backup = result.backup.expect("overwrite must create a backup");
    assert_eq!(backup.original, "ayarlar/denge.uw");
    assert_eq!(backup.bytes, before.len() as u64);
    assert_eq!(backup.sha256.len(), 64);
    assert!(backup.file.starts_with("denge_") && backup.file.ends_with(".uw"), "{}", backup.file);
    let backup_path = BackupManager::new(&root).dir().join(&backup.file);
    assert_eq!(fs::read(&backup_path).unwrap(), before, "backup holds the previous bytes");
    let manifest = BackupManager::new(&root).list().unwrap();
    assert_eq!(manifest, vec![backup.clone()]);
    assert_eq!(
        fs::read_to_string(BackupManager::new(&root).manifest_path()).unwrap(),
        norm(&serde_json::to_string_pretty(&manifest).unwrap()) + "\n"
    );
    assert_eq!(norm(&fs::read_to_string(&target).unwrap()), second.source);
    let read = read_assignments(&fs::read_to_string(&target).unwrap(), &catalog).unwrap();
    assert_eq!(
        read,
        state(&[("PartySize_BaseSize", 40), ("TroopWages_BaseWageDivider", 20)])
    );

    // A skeleton write (all defaults) is allowed and removes overrides.
    let skeleton = generate(&catalog, &templates, &Default::default()).unwrap();
    assert!(skeleton.skeleton);
    let before = fs::read(&target).unwrap();
    writer.apply("ayarlar/denge.uw", &skeleton, Some(&before)).unwrap();
    assert!(read_assignments(&fs::read_to_string(&target).unwrap(), &catalog).unwrap().is_empty());
    assert!(!fs::read_to_string(&target).unwrap().contains("override script."));
    cleanup(&root);
}

#[test]
fn toctou_stale_and_external_conflicts_never_touch_the_target() {
    let (catalog, templates, lock) = setup();
    let root = temp_project("guards");
    let generated = generate(&catalog, &templates, &state(&[("PartySize_BaseSize", 40)])).unwrap();
    let writer = Writer::new(&root, &templates, None, Some(&lock));

    // TOCTOU: the caller read old bytes, another process changed the file in between.
    let target = root.join("ayarlar/denge.uw");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "old").unwrap();
    let err = writer.apply("ayarlar/denge.uw", &generated, Some(b"different snapshot")).unwrap_err();
    assert!(matches!(err, TweakError::ConcurrentModification { .. }));
    assert_eq!(fs::read_to_string(&target).unwrap(), "old");
    assert!(!BackupManager::new(&root).manifest_path().exists(), "failed TOCTOU write must not create a backup");

    // TOCTOU: file existed when expected as missing, or disappeared.
    let missing_dir = temp_project("guards_missing");
    let missing_writer = Writer::new(&missing_dir, &templates, None, Some(&lock));
    let err = missing_writer.apply("ayarlar/denge.uw", &generated, Some(b"ghost")).unwrap_err();
    assert!(matches!(err, TweakError::ConcurrentModification { .. }));
    assert!(!missing_dir.join("ayarlar/denge.uw").exists());

    // Stale native.lock fingerprint refuses before writing.
    let stale_lock = NativeLock::parse(
        "[scripts]\ngame_get_party_companion_limit = \"0000000000000000000000000000000000000000\"\ngame_get_troop_wage = \"47cf11dd8a71740aa2d8c6139178a2352bae9ea1\"\n",
    )
    .unwrap();
    let stale_writer = Writer::new(&missing_dir, &templates, None, Some(&stale_lock));
    let err = stale_writer.apply("ayarlar/denge.uw", &generated, None).unwrap_err();
    assert!(matches!(err, TweakError::StaleTemplate { template, .. } if template == "game_get_party_companion_limit"));
    assert!(!missing_dir.join("ayarlar/denge.uw").exists());

    // Stale/missing kit source span also refuses.
    let kit_dir = temp_project("guards_kit");
    let kit_writer = Writer::new(&missing_dir, &templates, Some(&kit_dir), Some(&lock));
    let err = kit_writer.apply("ayarlar/denge.uw", &generated, None).unwrap_err();
    assert!(matches!(err, TweakError::StaleTemplate { .. }));
    assert!(!missing_dir.join("ayarlar/denge.uw").exists());

    // External override in another .uw file is a conflict; comments are ignored.
    let project = temp_project("external_conflict");
    fs::create_dir_all(project.join("ozellikler")).unwrap();
    let other = project.join("ozellikler/baska.uw");
    fs::write(&other, "// override script.game_get_party_companion_limit() -> number { return 1 }\n").unwrap();
    let writer2 = Writer::new(&project, &templates, None, Some(&lock));
    let first = writer2.apply("ayarlar/denge.uw", &generated, None).unwrap();
    assert!(first.created);
    fs::write(&other, "override script.game_get_party_companion_limit() -> number {\n    return 1\n}\n").unwrap();
    let before = fs::read(project.join("ayarlar/denge.uw")).unwrap();
    let err = writer2
        .apply("ayarlar/denge.uw", &generated, Some(&before))
        .unwrap_err();
    match err {
        TweakError::ExternalOverride { file, line, target } => {
            assert_eq!(file, "ozellikler/baska.uw");
            assert_eq!(line, 1);
            assert_eq!(target, "script.game_get_party_companion_limit");
        }
        other => panic!("expected ExternalOverride, got {other:?}"),
    }
    assert_eq!(fs::read(project.join("ayarlar/denge.uw")).unwrap(), before, "conflict leaves target untouched");

    // The target's own override lines are not external conflicts: re-applying works.
    fs::remove_file(&other).unwrap();
    let second = generate(
        &catalog,
        &templates,
        &state(&[("PartySize_BaseSize", 40), ("TroopWages_BaseWageDivider", 20)]),
    )
    .unwrap();
    let before = fs::read(project.join("ayarlar/denge.uw")).unwrap();
    writer2.apply("ayarlar/denge.uw", &second, Some(&before)).unwrap();
    assert_eq!(
        norm(&fs::read_to_string(project.join("ayarlar/denge.uw")).unwrap()),
        second.source
    );

    for dir in [&root, &missing_dir, &kit_dir, &project] {
        cleanup(dir);
    }
}

#[test]
fn atomic_write_keeps_the_old_file_when_rename_fails() {
    let dir = temp_project("atomic_fault");
    let file = dir.join("denge.uw");
    fs::write(&file, b"old bytes").unwrap();
    let err = atomic_write_with_fault(&file, b"new bytes", AtomicFault::BeforeRename).unwrap_err();
    assert!(matches!(err, TweakError::AtomicWriteFailed { .. }));
    assert_eq!(fs::read(&file).unwrap(), b"old bytes", "target must keep its old bytes");
    let leftovers: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    assert!(leftovers.is_empty(), "temp files must be cleaned up: {leftovers:?}");

    // A missing target stays missing on a failed write.
    let missing = dir.join("yok/denge.uw");
    let err = atomic_write_with_fault(&missing, b"new", AtomicFault::BeforeRename).unwrap_err();
    assert!(matches!(err, TweakError::AtomicWriteFailed { .. }));
    assert!(!missing.exists());

    // A successful write replaces the file in place (atomic rename over it).
    atomic_write(&file, b"replacement").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"replacement");
    cleanup(&dir);
}

#[test]
fn backups_are_capped_at_twenty_per_file_with_a_manifest() {
    let dir = temp_project("backup_retention");
    let manager = BackupManager::new(&dir);
    assert_eq!(manager.dir(), dir.join(".uw-studio/backups/tweak"));
    let mut last = None;
    for i in 0..25u64 {
        let content = format!("surum-{i}");
        let entry = manager
            .backup_at("ayarlar/denge.uw", content.as_bytes(), 1_700_000_000 + i)
            .unwrap();
        assert_eq!(entry.sha256.len(), 64);
        assert_eq!(entry.bytes, content.len() as u64);
        last = Some(entry);
    }
    let entries = manager.list().unwrap();
    assert_eq!(entries.len(), MAX_BACKUPS_PER_FILE);
    let files: Vec<String> = entries.iter().map(|e| e.file.clone()).collect();
    // Newest 20 kept: v5 .. v24.
    assert!(entries[0].bytes == "surum-5".len() as u64, "{entries:?}");
    assert_eq!(last.unwrap(), *entries.last().unwrap());
    let on_disk = fs::read_dir(manager.dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".uw"))
        .count();
    assert_eq!(on_disk, MAX_BACKUPS_PER_FILE);
    assert_eq!(files.iter().collect::<std::collections::BTreeSet<_>>().len(), 20);
    assert!(entries[0].file.contains("denge_"));

    // Another original file gets its own 20-backup budget.
    for i in 0..3u64 {
        manager
            .backup_at("ozellikler/baska.uw", format!("b-{i}").as_bytes(), 1_700_001_000 + i)
            .unwrap();
    }
    let entries = manager.list().unwrap();
    assert_eq!(entries.iter().filter(|e| e.original == "ayarlar/denge.uw").count(), 20);
    assert_eq!(entries.iter().filter(|e| e.original == "ozellikler/baska.uw").count(), 3);

    // Same-second backups get distinct names; the per-file cap still holds (20 + 3).
    let a = manager.backup_at("ayarlar/denge.uw", b"a", 1_700_002_000).unwrap();
    let b = manager.backup_at("ayarlar/denge.uw", b"a", 1_700_002_000).unwrap();
    assert_ne!(a.file, b.file);
    assert_eq!(manager.read_backup(&a.file).unwrap(), b"a");
    let after = manager.list().unwrap();
    assert_eq!(after.iter().filter(|e| e.original == "ayarlar/denge.uw").count(), 20);
    assert_eq!(after.iter().filter(|e| e.original == "ozellikler/baska.uw").count(), 3);

    // Fixed timestamp formatting is deterministic UTC.
    let dir2 = temp_project("backup_time");
    let manager2 = BackupManager::new(&dir2);
    let e = manager2.backup_at("ayarlar/denge.uw", b"x", 1_700_000_000).unwrap();
    assert_eq!(e.created_at, "2023-11-14T22:13:20Z");
    assert_eq!(e.file, "denge_20231114_221320.uw");

    // A corrupt manifest fails closed instead of being silently replaced.
    fs::write(manager2.manifest_path(), b"{ bozuk").unwrap();
    let err = manager2.backup_at("ayarlar/denge.uw", b"y", 1_700_000_001).unwrap_err();
    assert!(matches!(err, TweakError::Backup(_)));
    assert_eq!(fs::read(manager2.manifest_path()).unwrap(), b"{ bozuk");
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn writer_path_with_absolute_project_is_not_confused_by_relative_target() {
    let (catalog, templates, lock) = setup();
    let root = temp_project("relative_target");
    let generated = generate(&catalog, &templates, &state(&[("TroopWages_BaseWageDivider", 20)])).unwrap();
    let writer = Writer::new(&root, &templates, None, Some(&lock));
    let result = writer.apply("denge.uw", &generated, None).unwrap();
    assert!(result.path.ends_with(Path::new("denge.uw")));
    assert_eq!(norm(&fs::read_to_string(root.join("denge.uw")).unwrap()), generated.source);
    cleanup(&root);
}
