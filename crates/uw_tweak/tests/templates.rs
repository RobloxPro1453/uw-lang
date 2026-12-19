//! Template kit-span / native.lock fingerprints, parameter substitution and stale checks.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use uw_core::native_lock::NativeLock;
use uw_tweak::template::{parse_span, span_sha256};
use uw_tweak::{StaleReason, TemplateStatus, Templates, TweakError};

use common::{cleanup, pinned_lock, repo_root, temp_project, LOCK_TEXT};

#[test]
fn three_templates_are_registered_with_metadata() {
    let templates = Templates::builtin().unwrap();
    assert_eq!(templates.all().len(), 3);
    let names: Vec<&str> = templates.all().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["game_get_troop_wage", "game_get_party_companion_limit", "party_get_ideal_size"]);

    let wage = templates.get("game_get_troop_wage").unwrap();
    assert_eq!(wage.status, TemplateStatus::Enabled);
    assert_eq!(wage.uw_form, "p1_hook_body");
    assert_eq!(wage.kit_target, "script.game_get_troop_wage");
    assert_eq!(wage.kit_span, "module_scripts.py:4057-4115");
    assert_eq!(
        wage.native_lock.fingerprint,
        "47cf11dd8a71740aa2d8c6139178a2352bae9ea1"
    );
    assert_eq!(wage.placeholders.len(), 7);
    assert!(wage.body.contains("override script.game_get_troop_wage(troop: troop, party: party) -> number {"));

    let companion = templates.get("game_get_party_companion_limit").unwrap();
    assert_eq!(companion.status, TemplateStatus::Enabled);
    assert_eq!(companion.kit_span, "module_scripts.py:4486-4507");
    assert_eq!(
        companion.native_lock.fingerprint,
        "992ebb05012e36fc9390629a9b1ebbc2156b39df"
    );
    assert_eq!(
        companion.placeholders,
        ["PartySize_BaseSize", "PartySize_LeadershipBonus", "PartySize_RenownForMoreTroops"]
    );

    let ideal = templates.get("party_get_ideal_size").unwrap();
    assert_eq!(ideal.status, TemplateStatus::DisabledPendingE6);
    assert_eq!(ideal.uw_form, "p1_script_body");
    assert_eq!(ideal.kit_span, "module_scripts.py:13751-13810");
    assert_eq!(
        ideal.native_lock.fingerprint,
        "6a6a3458caf60291dbb5d95eae76dd03821d6e79"
    );
    assert_eq!(ideal.placeholders.len(), 6);
    // Approval S29: the plain-script reg0 pattern is not emitted before E6.
    assert!(!ideal.body.contains("(assign, reg0"));
    assert!(!ideal.body.contains("override script.party_get_ideal_size"));

    for t in templates.all() {
        assert_eq!(t.kit_span_sha256.len(), 64);
        assert_eq!(t.native_lock.table, "scripts");
        assert_eq!(t.native_lock.id, t.name);
    }
}

#[test]
fn native_lock_fingerprints_are_checked_strictly() {
    let templates = Templates::builtin().unwrap();
    let lock = pinned_lock();
    for t in templates.all() {
        assert!(t.stale_against_lock(&lock).is_empty(), "{} should match", t.name);
    }

    // changed fingerprint
    let changed = NativeLock::parse(&LOCK_TEXT.replace(
        "992ebb05012e36fc9390629a9b1ebbc2156b39df",
        "0000000000000000000000000000000000000000",
    ))
    .unwrap();
    let reasons = templates
        .get("game_get_party_companion_limit")
        .unwrap()
        .stale_against_lock(&changed);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(matches!(
        &reasons[0],
        StaleReason::LockFingerprintChanged { table, id, .. } if table == "scripts" && id == "game_get_party_companion_limit"
    ));

    // missing entry
    let missing = NativeLock::parse(
        "[scripts]\ngame_get_troop_wage = \"47cf11dd8a71740aa2d8c6139178a2352bae9ea1\"\n",
    )
    .unwrap();
    let reasons = templates
        .get("game_get_party_companion_limit")
        .unwrap()
        .stale_against_lock(&missing);
    assert!(matches!(&reasons[0], StaleReason::LockMissing { id, .. } if id == "game_get_party_companion_limit"));

    // unused marker
    let unused = NativeLock::parse(
        "[scripts]\ngame_get_party_companion_limit = { fingerprint = \"992ebb05012e36fc9390629a9b1ebbc2156b39df\", unused = true }\n",
    )
    .unwrap();
    let reasons = templates
        .get("game_get_party_companion_limit")
        .unwrap()
        .stale_against_lock(&unused);
    assert!(matches!(&reasons[0], StaleReason::LockUnused { .. }));

    // The committed probe lock is the real kit fingerprint for game_get_troop_wage.
    let probe = repo_root().join("examples/probes/override_probe/native.lock");
    if let Ok(text) = fs::read_to_string(&probe) {
        let probe_lock = NativeLock::parse(&text).unwrap();
        assert!(
            templates
                .get("game_get_troop_wage")
                .unwrap()
                .stale_against_lock(&probe_lock)
                .is_empty(),
            "override_probe native.lock must agree with template fingerprint"
        );
    }
}

fn write_kit_with_span(dir: &Path, t: &uw_tweak::Template, mutate_line: Option<usize>, real: &str) {
    let (file, start, end) = parse_span(&t.kit_span).unwrap();
    let normal = real.replace("\r\n", "\n");
    let real_lines: Vec<&str> = normal.split('\n').collect();
    let mut lines = vec![String::from("placeholder"); end + 2];
    for line_no in start..=end {
        lines[line_no - 1] = real_lines[line_no - 1].to_owned();
    }
    if let Some(line_no) = mutate_line {
        lines[line_no - 1].push_str("  # changed");
    }
    fs::create_dir_all(dir.join(Path::new(&file).parent().unwrap())).unwrap();
    fs::write(dir.join(&file), lines.join("\n")).unwrap();
}

#[test]
fn kit_spans_match_the_real_kit_and_detect_changes() {
    let templates = Templates::builtin().unwrap();
    let kit = repo_root().join("Module_system 1.171");
    let scripts = kit.join("module_scripts.py");
    let Ok(real) = fs::read_to_string(&scripts) else {
        eprintln!("uw_tweak: real kit not present, skipping kit span comparison");
        return;
    };
    for t in templates.all() {
        let reasons = t.stale_against_kit(&kit);
        assert!(reasons.is_empty(), "{} stale against real kit: {reasons:?}", t.name);
        // Normalisation: CRLF and LF give the same span hash.
        let (_, start, end) = parse_span(&t.kit_span).unwrap();
        let lf = real.replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(
            span_sha256(&lf, start, end).unwrap(),
            span_sha256(&crlf, start, end).unwrap()
        );
    }

    let dir = temp_project("kit_span");
    // Missing kit file is stale, not silently accepted.
    let reasons = templates.get("game_get_troop_wage").unwrap().stale_against_kit(&dir);
    assert!(matches!(&reasons[0], StaleReason::KitSourceMissing { .. }));

    // A one-line change inside the pinned span is detected.
    let wage = templates.get("game_get_troop_wage").unwrap();
    write_kit_with_span(&dir, wage, Some(4079), &real);
    let reasons = wage.stale_against_kit(&dir);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(matches!(&reasons[0], StaleReason::KitSpanChanged { .. }));

    // The exact span passes.
    let dir_ok = temp_project("kit_span_ok");
    write_kit_with_span(&dir_ok, wage, None, &real);
    assert!(wage.stale_against_kit(&dir_ok).is_empty());
    cleanup(&dir);
    cleanup(&dir_ok);
}

#[test]
fn placeholders_substitute_and_disabled_template_refuses_generation() {
    let templates = Templates::builtin().unwrap();
    let wage = templates.get("game_get_troop_wage").unwrap();
    let mut values: BTreeMap<String, i64> = BTreeMap::new();
    for id in &wage.placeholders {
        values.insert(id.clone(), 4);
    }
    let rendered = wage.render(&values).unwrap();
    assert!(!rendered.contains("{{"), "{rendered}");
    assert!(rendered.contains("(val_div, :wage, 4)"), "{rendered}");
    assert!(rendered.ends_with('\n'));

    values.remove("TroopWages_BaseWageDivider");
    assert!(matches!(wage.render(&values), Err(TweakError::Template(_))));

    let ideal = templates.get("party_get_ideal_size").unwrap();
    let mut ideal_values = BTreeMap::new();
    for id in &ideal.placeholders {
        ideal_values.insert(id.clone(), 1);
    }
    // Substitution itself works (documents the planned parameter slots), but rendering
    // for generation is refused by the disabled status.
    let doc = ideal.substitute(&ideal_values).unwrap();
    assert!(!doc.contains("{{"), "{doc}");
    let err = ideal.render(&ideal_values).unwrap_err();
    assert!(matches!(err, TweakError::TemplateDisabled { template, .. } if template == "party_get_ideal_size"));
}

#[test]
fn template_index_rejects_missing_placeholder_or_bad_hash() {
    let mut bodies = BTreeMap::new();
    bodies.insert("x.uw".to_owned(), "override script.game_get_troop_wage() -> number {\n    return 1\n}\n".to_owned());
    let bad = r#"{"schema":1,"templates":[{"name":"x","file":"x.uw","uw_form":"p1_hook_body","status":"enabled","kit_target":"script.game_get_troop_wage","kit_span":"module_scripts.py:1-2","kit_span_sha256":"0000000000000000000000000000000000000000000000000000000000000000","native_lock":{"table":"scripts","id":"game_get_troop_wage","fingerprint":"47cf11dd8a71740aa2d8c6139178a2352bae9ea1"},"placeholders":["Nope"]}]}"#;
    let err = Templates::from_parts(bad, &bodies).unwrap_err();
    assert!(matches!(err, TweakError::Template(_)));

    let bad_hash = bad.replace(&"0".repeat(64), "not-a-hash");
    let err = Templates::from_parts(&bad_hash, &bodies).unwrap_err();
    assert!(matches!(err, TweakError::Template(_)));
}
