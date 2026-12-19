//! Catalog schema, field counts and fail-closed invariants (S29a acceptance).

use std::collections::BTreeSet;

use uw_tweak::{Catalog, Templates};

#[test]
fn schema_target_and_mit_origin_are_pinned() {
    let catalog = Catalog::builtin().expect("embedded catalog parses");
    assert_eq!(catalog.schema, 1);
    assert_eq!(catalog.target.game, "1.174");
    assert_eq!(catalog.target.kit, "1.171");
    assert!(catalog.target.source.contains("Module_system 1.171"), "{}", catalog.target.source);
    assert_eq!(catalog.catalog_origin.license, "MIT");
    assert_eq!(catalog.catalog_origin.copyright, "Copyright (c) 2026 Gregor Dietrich");
    assert_eq!(
        catalog.catalog_origin.url,
        "https://github.com/Carpenter-Softworks/TweakMB-Reborn"
    );
    assert!(catalog.catalog_origin.name.contains("tweaks_native_1174.json"));
}

#[test]
fn all_491_records_are_unique_and_classified() {
    let catalog = Catalog::builtin().unwrap();
    assert_eq!(catalog.settings.len(), 491);
    let mut ids = BTreeSet::new();
    for s in &catalog.settings {
        assert!(ids.insert(s.id.as_str()), "duplicate id {}", s.id);
        assert!(!s.title_tr.trim().is_empty(), "{} has no title_tr", s.id);
        assert!(!s.category.trim().is_empty(), "{} has no category", s.id);
        assert!(!s.section.trim().is_empty(), "{} has no section", s.id);
        assert!(
            ["G", "R", "D"].contains(&s.safety.as_str()),
            "{} has bad safety {}",
            s.id,
            s.safety
        );
        assert!(
            ["kit_line", "unverified", "catalog_mismatch"].contains(&s.verified.as_str()),
            "{} has bad verified {}",
            s.id,
            s.verified
        );
        assert!(!s.kind.trim().is_empty(), "{} has no kind", s.id);
        assert!(!s.uw_form.trim().is_empty(), "{} has no uw_form", s.id);
    }

    let counts = catalog.counts();
    // The design tables have 152 G records. The remaining 339 split into 224 R and
    // 115 D/unverified: TweakMB-Reborn marks 3 of the G records available=false
    // (EscapeRates_CheckInterval, EscapeRates_EscapeChanceInTownNoTower,
    // Prisoners_PrisonerSellValue), so the closed leftover is 45 not 47.
    assert_eq!(counts.g, 152, "safety G count");
    assert_eq!(counts.r, 224, "safety R count");
    assert_eq!(counts.d, 115, "safety D count");
    assert_eq!(counts.g + counts.r + counts.d, 491);
    assert_eq!(counts.unverified, counts.r + counts.d);
    assert_eq!(counts.kit_line + counts.catalog_mismatch, counts.g);
    assert_eq!(counts.catalog_mismatch, 6);

    let unverified_g: Vec<&str> = catalog
        .settings
        .iter()
        .filter(|s| s.safety == "G" && s.verified == "unverified")
        .map(|s| s.id.as_str())
        .collect();
    assert!(unverified_g.is_empty(), "no G record may be unverified: {unverified_g:?}");
}

#[test]
fn safe_records_are_kit_verified_with_valid_ranges_and_defaults() {
    let catalog = Catalog::builtin().unwrap();
    let mut safe = 0;
    for s in &catalog.settings {
        if s.safety != "G" {
            continue;
        }
        safe += 1;
        assert!(!s.kit_sites.is_empty(), "{} has no kit_sites", s.id);
        assert!(
            matches!(s.verified.as_str(), "kit_line" | "catalog_mismatch"),
            "{} must be kit-verified",
            s.id
        );
        assert!(s.is_kit_verified(), "{} fails is_kit_verified", s.id);
        assert!(s.is_editable(), "{} should be editable", s.id);
        assert!(s.default.is_some(), "{} has no kit default", s.id);
        let range = s.range.as_ref().unwrap_or_else(|| panic!("{} has no range", s.id));
        assert!(range.min <= range.max && range.step >= 1, "{} bad range", s.id);
        assert!(
            s.kit_target.as_deref().is_some_and(|t| !t.is_empty()),
            "{} has no kit_target",
            s.id
        );
        // Every listed conflict must be a record sharing the same kit_target (or a known id).
        for conflict in &s.conflicts {
            let other = catalog.get(conflict).unwrap_or_else(|| panic!("{} conflict {conflict}", s.id));
            assert_eq!(
                other.kit_target, s.kit_target,
                "{} lists {conflict} as conflict but targets differ",
                s.id
            );
            assert_ne!(conflict, &s.id, "{} lists itself as conflict", s.id);
        }
    }
    assert_eq!(safe, 152);

    // Non-G records fail closed: validate_value refuses them as read-only.
    let r = catalog.get("Color_PlayerKingdom_Scripts").expect("R record");
    assert_eq!(r.safety, "R");
    assert!(matches!(r.validate_value(1), Err(uw_tweak::TweakError::ReadOnly { .. })));
    let d = catalog.get("ImprovementsWFS_AcademyCost").expect("D record");
    assert_eq!(d.safety, "D");
    assert_eq!(d.verified, "unverified");
    assert!(matches!(d.validate_value(1), Err(uw_tweak::TweakError::ReadOnly { .. })));
}

#[test]
fn design_mismatch_records_keep_kit_values() {
    let catalog = Catalog::builtin().unwrap();
    let cases = [
        ("PartySize_BaseSize", 30),
        ("AIPartySize_BasePartySize", 10),
        ("TroopWages_BaseWageDivider", 25),
        ("Food_TroopsFed", 3),
        ("EscapeRates_CheckInterval", 48),
        ("EscapeRates_EscapeChanceInParty", 50),
        ("EscapeRates_EscapeChanceInTownNoTower", 30),
        ("EscapeRates_EscapeChanceInTownWithTower", 5),
        ("Improvements_MillPermanentProsperityIncrease", 5),
        ("Prisoners_RecruitInterval", 24),
    ];
    for (id, kit_default) in cases {
        let s = catalog.get(id).unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(s.safety, "G", "{id}");
        assert_eq!(s.default, Some(kit_default), "{id} kit default");
    }
    for id in [
        "EscapeRates_CheckInterval",
        "EscapeRates_EscapeChanceInTownNoTower",
        "Improvements_MillPermanentProsperityIncrease",
        "Prisoners_RecruitInterval",
    ] {
        assert_eq!(catalog.get(id).unwrap().verified, "catalog_mismatch", "{id}");
    }
}

#[test]
fn every_template_reference_matches_its_template_metadata() {
    let catalog = Catalog::builtin().unwrap();
    let templates = Templates::builtin().unwrap();
    let members = catalog.template_members();
    assert_eq!(members.len(), 3);
    for template in templates.all() {
        let list = members
            .get(template.name.as_str())
            .unwrap_or_else(|| panic!("no catalog records use template {}", template.name));
        let mut ids: Vec<&str> = list.iter().map(|s| s.id.as_str()).collect();
        let mut expected = template.placeholders.iter().map(String::as_str).collect::<Vec<_>>();
        ids.sort_unstable();
        expected.sort_unstable();
        assert_eq!(ids, expected, "placeholder list differs for {}", template.name);
        for s in list {
            assert_eq!(s.safety, "G");
            assert_eq!(s.kit_target.as_deref(), Some(template.kit_target.as_str()));
            assert_eq!(s.uw_form, template.uw_form);
        }
    }
    // Also the reverse: a non-null uw_template must name an existing template.
    for s in &catalog.settings {
        if let Some(name) = &s.uw_template {
            let template = templates.get(name).unwrap_or_else(|| panic!("{} names unknown template {name}", s.id));
            assert_eq!(s.kit_target.as_deref(), Some(template.kit_target.as_str()), "{}", s.id);
            assert!(template.placeholders.contains(&s.id), "{} not in {name}", s.id);
        }
    }
    let with_template = catalog.settings.iter().filter(|s| s.uw_template.is_some()).count();
    assert_eq!(with_template, 7 + 3 + 6);
}
