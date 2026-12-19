//! Generator: unchanged values emit nothing, id=value readback round-trips, invalid /
//! read-only / template-less / disabled / conflicting states fail closed.

mod common;

use std::collections::BTreeMap;

use uw_tweak::generator::default_state;
use uw_tweak::{generate, read_assignments, Catalog, Templates, TweakError};

use common::state;

fn setup() -> (Catalog, Templates) {
    (Catalog::builtin().unwrap(), Templates::builtin().unwrap())
}

#[test]
fn unchanged_values_produce_no_override() {
    let (catalog, templates) = setup();
    let empty = BTreeMap::new();
    let generated = generate(&catalog, &templates, &empty).unwrap();
    assert!(generated.skeleton);
    assert!(generated.changed.is_empty());
    assert!(generated.templates.is_empty());
    assert!(!generated.source.contains("override script."), "{}", generated.source);
    assert_eq!(
        generated.source.lines().filter(|l| l.starts_with("// ayar: ")).count(),
        0,
        "{}",
        generated.source
    );
    assert!(generated.source.contains("Değişen ayar yok"));
    assert_eq!(read_assignments(&generated.source, &catalog).unwrap(), empty);

    // Defaults in the state are unchanged too: no generation.
    let defaults = state(&[("PartySize_BaseSize", 30), ("TroopWages_BaseWageDivider", 25)]);
    let generated = generate(&catalog, &templates, &defaults).unwrap();
    assert!(generated.skeleton);
    assert!(generated.changed.is_empty());
    assert!(!generated.source.contains("override script."));
}

#[test]
fn single_change_generates_one_override_and_reads_back() {
    let (catalog, templates) = setup();
    let st = state(&[("PartySize_BaseSize", 40)]);
    let generated = generate(&catalog, &templates, &st).unwrap();
    assert!(!generated.skeleton);
    assert_eq!(generated.changed, st);
    assert_eq!(generated.templates.len(), 1);
    assert_eq!(generated.templates[0].name, "game_get_party_companion_limit");
    assert_eq!(generated.templates[0].changed_settings, ["PartySize_BaseSize"]);
    assert!(generated.source.contains("// ayar: PartySize_BaseSize=40\n"), "{}", generated.source);
    assert!(generated.source.contains("override script.game_get_party_companion_limit() -> number {"));
    assert!(generated.source.contains("let limit = 40\n"), "{}", generated.source);
    // Unchanged sibling values come from the kit defaults (5, 25) inside the same body.
    assert!(generated.source.contains("skill.leadership.level(troop.player) * 5"), "{}", generated.source);
    assert!(generated.source.contains("(store_div, :renown_bonus, :renown, 25)"), "{}", generated.source);
    assert!(!generated.source.contains("game_get_troop_wage"), "{}", generated.source);
    assert!(!generated.source.contains("{{"), "{}", generated.source);

    let read = read_assignments(&generated.source, &catalog).unwrap();
    assert_eq!(read, st);
    // Merging the readback into the defaults and regenerating gives identical bytes.
    let mut merged = default_state(&catalog);
    for (id, value) in &read {
        merged.insert(id.clone(), *value);
    }
    let again = generate(&catalog, &templates, &merged).unwrap();
    assert_eq!(again.source, generated.source);
}

#[test]
fn multiple_templates_and_round_trip_are_deterministic() {
    let (catalog, templates) = setup();
    let st = state(&[
        ("PartySize_BaseSize", 40),
        ("PartySize_LeadershipBonus", 7),
        ("PartySize_RenownForMoreTroops", 20),
        ("TroopWages_BaseWageDivider", 20),
        ("TroopWages_MountedMuliplier", 8),
        ("TroopWages_ReductionPerLeadership", 10),
    ]);
    let generated = generate(&catalog, &templates, &st).unwrap();
    let names: Vec<&str> = generated.templates.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["game_get_party_companion_limit", "game_get_troop_wage"]);
    for line in [
        "// ayar: PartySize_BaseSize=40",
        "// ayar: PartySize_LeadershipBonus=7",
        "// ayar: PartySize_RenownForMoreTroops=20",
        "// ayar: TroopWages_BaseWageDivider=20",
        "// ayar: TroopWages_MountedMuliplier=8",
        "// ayar: TroopWages_ReductionPerLeadership=10",
    ] {
        assert!(generated.source.contains(line), "missing {line} in:\n{}", generated.source);
    }
    assert!(generated.source.contains("let limit = 40\n"));
    assert!(generated.source.contains("skill.leadership.level(troop.player) * 7"));
    assert!(generated.source.contains("(store_div, :renown_bonus, :renown, 20)"));
    assert!(generated.source.contains("(val_div, :wage, 20)"));
    assert!(generated.source.contains("(val_mul, :wage, 8)"));
    assert!(generated.source.contains("(store_mul, :leadership_bonus, 10, :leadership_level)"));
    // Untouched wage placeholders use kit defaults.
    assert!(generated.source.contains("(val_mul, :wage, 3)"));
    assert!(generated.source.contains("(val_div, :wage, 2)"));

    let read = read_assignments(&generated.source, &catalog).unwrap();
    assert_eq!(read, st);
    let mut merged = default_state(&catalog);
    for (id, value) in &read {
        merged.insert(id.clone(), *value);
    }
    assert_eq!(generate(&catalog, &templates, &merged).unwrap().source, generated.source);

    // Setting a value back to its default removes it from output.
    let partial = state(&[("PartySize_BaseSize", 40), ("PartySize_LeadershipBonus", 5)]);
    let generated = generate(&catalog, &templates, &partial).unwrap();
    assert_eq!(generated.changed.len(), 1);
    assert!(!generated.source.contains("PartySize_LeadershipBonus="), "{}", generated.source);
    assert!(!generated.source.contains("// ayar: PartySize_LeadershipBonus"), "{}", generated.source);
}

#[test]
fn invalid_unknown_readonly_and_template_less_states_fail_closed() {
    let (catalog, templates) = setup();

    let err = generate(&catalog, &templates, &state(&[("Yok_Boyle_Ayar", 1)])).unwrap_err();
    assert!(matches!(err, TweakError::UnknownSetting(id) if id == "Yok_Boyle_Ayar"));

    let err = generate(&catalog, &templates, &state(&[("Color_PlayerKingdom_Scripts", 1)])).unwrap_err();
    assert!(matches!(err, TweakError::ReadOnly { safety, .. } if safety == "R"));

    let err = generate(&catalog, &templates, &state(&[("ImprovementsWFS_AcademyCost", 1)])).unwrap_err();
    assert!(matches!(err, TweakError::ReadOnly { safety, .. } if safety == "D"));

    for bad in [-1, 501] {
        let err = generate(&catalog, &templates, &state(&[("PartySize_BaseSize", bad)])).unwrap_err();
        assert!(
            matches!(&err, TweakError::OutOfRange { id, value, min: 0, max: 500, step: 1 } if id == "PartySize_BaseSize" && *value == bad),
            "{err:?}"
        );
    }

    // A G record whose UW template has not been written yet is not silently ignored.
    let err = generate(&catalog, &templates, &state(&[("Improvements_BuildSpeed", 120)])).unwrap_err();
    assert!(matches!(err, TweakError::MissingTemplate { id } if id == "Improvements_BuildSpeed"));

    // Plain-script party_get_ideal_size is registered but disabled pending E6.
    let err = generate(&catalog, &templates, &state(&[("AIPartySize_BasePartySize", 15)])).unwrap_err();
    assert!(matches!(err, TweakError::TemplateDisabled { template, .. } if template == "party_get_ideal_size"));
}

#[test]
fn two_templates_claiming_one_target_are_a_conflict() {
    let (mut catalog, _) = setup();
    let mut bodies = BTreeMap::new();
    bodies.insert(
        "companion.uw".to_owned(),
        "override script.game_get_party_companion_limit() -> number {\n    let limit = {{PartySize_BaseSize}}\n    let renown_bonus = 0\n    ms {\n        (store_div, :renown_bonus, :renown, {{PartySize_RenownForMoreTroops}})\n        (val_mul, :renown_bonus, :renown_bonus, 1000)\n    }\n    return limit + renown_bonus + {{PartySize_LeadershipBonus}}\n}\n".to_owned(),
    );
    bodies.insert(
        "other.uw".to_owned(),
        "override script.game_get_party_companion_limit() -> number {\n    return {{PartySize_BaseSize}}\n}\n".to_owned(),
    );
    let meta = |name: &str, file: &str, tpl: &str| {
        format!(
            r#"{{"name":"{name}","file":"{file}","uw_form":"p1_hook_body","status":"enabled","kit_target":"script.game_get_party_companion_limit","kit_span":"module_scripts.py:1-2","kit_span_sha256":"{sha}","native_lock":{{"table":"scripts","id":"game_get_party_companion_limit","fingerprint":"{fp}"}},"placeholders":[{tpl}]}}"#,
            sha = "a".repeat(64),
            fp = "b".repeat(40)
        )
    };
    let index = format!(
        r#"{{"schema":1,"templates":[{},{}]}}"#,
        meta(
            "companion",
            "companion.uw",
            "\"PartySize_BaseSize\",\"PartySize_LeadershipBonus\",\"PartySize_RenownForMoreTroops\""
        ),
        meta("other_companion", "other.uw", "\"PartySize_BaseSize\"")
    );
    let templates = Templates::from_parts(&index, &bodies).unwrap();
    // Point the two changed records at two different templates that own the same target.
    let setting = catalog.settings.iter_mut().find(|s| s.id == "PartySize_BaseSize").unwrap();
    setting.uw_template = Some("other_companion".into());
    let setting2 = catalog.settings.iter_mut().find(|s| s.id == "PartySize_LeadershipBonus").unwrap();
    setting2.uw_template = Some("companion".into());
    let err = generate(
        &catalog,
        &templates,
        &state(&[("PartySize_BaseSize", 40), ("PartySize_LeadershipBonus", 7)]),
    )
    .unwrap_err();
    match err {
        TweakError::Conflict { target, settings } => {
            assert_eq!(target, "script.game_get_party_companion_limit");
            assert_eq!(settings, ["PartySize_BaseSize", "PartySize_LeadershipBonus"]);
        }
        other => panic!("expected Conflict, got {other:?}"),
    }
}

#[test]
fn readback_rejects_unknown_malformed_readonly_and_conflicting_lines() {
    let (catalog, _) = setup();
    // Ordinary comments are ignored.
    let ok = read_assignments("// başlık\n// ayar: PartySize_BaseSize=40\n// ayar: PartySize_BaseSize=40\n", &catalog).unwrap();
    assert_eq!(ok, state(&[("PartySize_BaseSize", 40)]));

    for (source, want) in [
        ("// ayar: Yok_Boyle=1\n", "unknown"),
        ("// ayar: bozuk\n", "readback"),
        ("// ayar: PartySize_BaseSize=abc\n", "readback"),
        ("// ayar: PartySize_BaseSize=9999\n", "range"),
        ("// ayar: Color_PlayerKingdom_Scripts=1\n", "readonly"),
        ("// ayar: PartySize_BaseSize=40\n// ayar: PartySize_BaseSize=41\n", "readback"),
    ] {
        let err = read_assignments(source, &catalog).unwrap_err();
        let label = match &err {
            TweakError::UnknownSetting(_) => "unknown",
            TweakError::ReadOnly { .. } => "readonly",
            TweakError::OutOfRange { .. } => "range",
            TweakError::Readback(_) => "readback",
            _ => "other",
        };
        assert_eq!(label, want, "{source}: {err:?}");
    }
}
