//! B1.1: the generated parameter scales (`kit-meta/easy/scales.toml`) and result types
//! (`kit-meta/easy/types.toml`) — the rules on fixtures, the committed counts (recomputed from
//! the generated files, not from prose), and byte-identical regeneration like `ops.json`.
//!
//! Literal counts below were taken from the generated output of this run
//! (`uw easy` on the staging atlas): scales rows=2043 (milli=96 raw=1915 time_ms=19
//! time_100ms=5 time_hours=8, milli_ops=55, of which the 46 `*_fixed_point` operations are
//! a subset); types rows=1060 (bool=116 number_raw=201 number_milli=23 text=28
//! subject_kind=99 unknown=593; 105 conditions, all bool; 28 text operations, all text).
//! (store_troop_kind_count gained its proven (destination, troop_id) params in wave 44:
//! +2 raw scale rows, unknown -> number_raw.)

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::Deserialize;
use uw_atlas::Atlas;
use uw_easy::ops::{Kind, Manual, Record, Report};
use uw_easy::typemeta::{load_anlam_from, scales_toml, types_toml, AnlamMap, AnlamOp, AnlamParam};

#[derive(Debug, Deserialize)]
struct ScalesFile {
    scale: Vec<ScaleRow>,
}

#[derive(Debug, Deserialize)]
struct ScaleRow {
    native: String,
    #[allow(dead_code)]
    easy: String,
    param: String,
    scale: String,
}

#[derive(Debug, Deserialize)]
struct TypesFile {
    #[serde(rename = "type")]
    types: Vec<TypeRow>,
}

#[derive(Debug, Deserialize)]
struct TypeRow {
    native: String,
    easy: String,
    kind: String,
    result: String,
    source: String,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn parse_scales(text: &str) -> Vec<ScaleRow> {
    toml::from_str::<ScalesFile>(text).expect("scales.toml parses").scale
}

fn parse_types(text: &str) -> Vec<TypeRow> {
    toml::from_str::<TypesFile>(text).expect("types.toml parses").types
}

fn rec(native: &str, code: u64, kind: Kind, params: &[&str], doc: &str) -> Record {
    Record {
        easy: format!("widget.{native}"),
        native: native.to_owned(),
        code,
        kind,
        subject: "widget".to_owned(),
        params: params.iter().map(|param| param.to_string()).collect(),
        rule: "R2".to_owned(),
        doc: doc.to_owned(),
        line: None,
    }
}

fn aparam(ad: &str, tur: &str, birim: &str, yazilir: bool) -> AnlamParam {
    AnlamParam { ad: ad.to_owned(), tur: tur.to_owned(), birim: birim.to_owned(), yazilir }
}

fn anlam_of(entries: &[(&str, Vec<AnlamParam>)]) -> AnlamMap {
    entries.iter().map(|(native, params)| (native.to_string(), AnlamOp { params: params.clone() })).collect()
}

fn scale_of<'a>(rows: &'a [ScaleRow], native: &str, param: &str) -> &'a str {
    rows.iter()
        .find(|row| row.native == native && row.param == param)
        .unwrap_or_else(|| panic!("no scale row for {native} {param}"))
        .scale
        .as_str()
}

fn type_of<'a>(rows: &'a [TypeRow], native: &str) -> &'a TypeRow {
    rows.iter().find(|row| row.native == native).unwrap_or_else(|| panic!("no type row for {native}"))
}

#[test]
fn scale_name_rules() {
    let records = vec![
        rec("widget_get_charge", 1, Kind::PropertyGet, &["destination_fixed_point", "value_fixed_point", "plain"], ""),
        rec("widget_wait", 2, Kind::Method, &["duration-in-1/1000-seconds"], ""),
        rec("widget_wait_long", 3, Kind::Method, &["duration-in-1/100-seconds"], ""),
        rec("widget_rest", 4, Kind::Method, &["duration_in_hours", "next_simulation_time_in_hours"], ""),
    ];
    let rows = parse_scales(&scales_toml(&records, &[], &AnlamMap::new()));
    // The return slot is milli like every other fixed-point parameter.
    assert_eq!(scale_of(&rows, "widget_get_charge", "destination_fixed_point"), "milli");
    assert_eq!(scale_of(&rows, "widget_get_charge", "value_fixed_point"), "milli");
    assert_eq!(scale_of(&rows, "widget_get_charge", "plain"), "raw");
    assert_eq!(scale_of(&rows, "widget_wait", "duration-in-1/1000-seconds"), "time_ms");
    assert_eq!(scale_of(&rows, "widget_wait_long", "duration-in-1/100-seconds"), "time_100ms");
    assert_eq!(scale_of(&rows, "widget_rest", "duration_in_hours"), "time_hours");
    assert_eq!(scale_of(&rows, "widget_rest", "next_simulation_time_in_hours"), "time_hours");
}

#[test]
fn scale_anlam_overrides_and_conflicts_are_listed() {
    let records = vec![
        rec("widget_downgrade", 1, Kind::Method, &["value_fixed_point"], ""),
        rec("widget_tur_wins", 2, Kind::Method, &["value_fixed_point"], ""),
        rec("widget_upgrade", 3, Kind::Method, &["duration"], ""),
    ];
    let anlam = anlam_of(&[
        ("widget_downgrade", vec![aparam("value_fixed_point", "number", "raw", false)]),
        ("widget_tur_wins", vec![aparam("value_fixed_point", "fixed_point", "raw", false)]),
        ("widget_upgrade", vec![aparam("duration", "number", "ms", false)]),
    ]);
    let text = scales_toml(&records, &[], &anlam);
    let rows = parse_scales(&text);
    // Name says milli, anlam birim says raw: the anlam wins, and the clash is listed.
    assert_eq!(scale_of(&rows, "widget_downgrade", "value_fixed_point"), "raw");
    assert!(
        text.contains("# CONFLICT widget_downgrade param=value_fixed_point name=milli anlam=raw -> raw (anlam wins)"),
        "{text}"
    );
    assert!(text.contains("# conflicts: name_vs_anlam=1 tur_vs_birim=1"), "{text}");
    // Anlam tur and birim disagree: the tur wins (milli), also listed.
    assert_eq!(scale_of(&rows, "widget_tur_wins", "value_fixed_point"), "milli");
    assert!(
        text.contains("# CONFLICT widget_tur_wins param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)"),
        "{text}"
    );
    // A plain parameter the anlam gives a unit: upgraded, no conflict.
    assert_eq!(scale_of(&rows, "widget_upgrade", "duration"), "time_ms");
    assert!(!text.contains("CONFLICT widget_upgrade"), "{text}");
}

#[test]
fn type_rules_follow_the_order() {
    let records = vec![
        rec("widget_is_ready", 1, Kind::Condition, &["destination"], ""),
        rec("str_store_widget_name", 2, Kind::Text, &["destination"], ""),
        rec("widget_get_owner", 3, Kind::PropertyGet, &["destination"], ""),
        rec("widget_get_charge", 4, Kind::PropertyGet, &["destination_fixed_point"], ""),
        rec("widget_get_morale", 5, Kind::PropertyGet, &["destination"], ""),
        rec("widget_get_open", 6, Kind::PropertyGet, &["destination"], ""),
        rec("widget_get_label", 7, Kind::PropertyGet, &["destination"], ""),
        rec("widget_create_overlay", 8, Kind::Function, &["destination"], ""),
        rec("widget_get_tint", 9, Kind::PropertyGet, &["destination"], ""),
        rec("widget_set_morale", 10, Kind::PropertySet, &["value"], ""),
        rec("widget_measure", 11, Kind::Function, &["destination"], "(widget_measure,<destination>),"),
        rec("convert_widget_to_fixed_point", 12, Kind::Function, &[], ""),
        rec("is_widget_open", 13, Kind::Function, &[], ""),
        rec("widget_probe", 14, Kind::Function, &["thing_id", "thing_no"], "(widget_probe,<thing_id>,<thing_no>),"),
    ];
    let anlam = anlam_of(&[
        ("widget_is_ready", vec![aparam("destination", "number", "raw", true)]),
        ("str_store_widget_name", vec![aparam("destination", "number", "raw", true)]),
        ("widget_get_owner", vec![aparam("destination", "agent", "raw", true)]),
        ("widget_get_charge", vec![aparam("destination_fixed_point", "fixed_point", "fixed_point", true)]),
        ("widget_get_morale", vec![aparam("destination", "number", "percent", true)]),
        ("widget_get_open", vec![aparam("destination", "bool", "raw", true)]),
        ("widget_get_label", vec![aparam("destination", "string_reg", "raw", true)]),
        ("widget_create_overlay", vec![aparam("destination", "other:overlay", "raw", true)]),
        ("widget_get_tint", vec![aparam("destination", "other:color", "raw", true)]),
        ("widget_set_morale", vec![aparam("value", "number", "raw", false)]),
    ]);
    let rows = parse_types(&types_toml(&records, &[], &anlam));
    // Kind beats anlam.
    assert_eq!((type_of(&rows, "widget_is_ready").result.as_str(), type_of(&rows, "widget_is_ready").source.as_str()), ("bool", "kind:condition"));
    assert_eq!((type_of(&rows, "str_store_widget_name").result.as_str(), type_of(&rows, "str_store_widget_name").source.as_str()), ("text", "kind:text"));
    // Anlam destination tur/birim.
    assert_eq!((type_of(&rows, "widget_get_owner").result.as_str(), type_of(&rows, "widget_get_owner").source.as_str()), ("subject_kind", "anlam:destination"));
    assert_eq!(type_of(&rows, "widget_get_charge").result, "number_milli");
    assert_eq!(type_of(&rows, "widget_get_morale").result, "number_raw");
    assert_eq!((type_of(&rows, "widget_get_open").result.as_str(), type_of(&rows, "widget_get_open").source.as_str()), ("bool", "anlam:destination"));
    assert_eq!(type_of(&rows, "widget_get_label").result, "text");
    assert_eq!(type_of(&rows, "widget_create_overlay").result, "subject_kind");
    assert_eq!(type_of(&rows, "widget_get_tint").result, "number_raw");
    // A setter never reads its input as a result.
    assert_eq!((type_of(&rows, "widget_set_morale").result.as_str(), type_of(&rows, "widget_set_morale").source.as_str()), ("unknown", "kind:no-result"));
    // Doc, then name.
    assert_eq!((type_of(&rows, "widget_measure").result.as_str(), type_of(&rows, "widget_measure").source.as_str()), ("number_raw", "doc:destination"));
    assert_eq!((type_of(&rows, "convert_widget_to_fixed_point").result.as_str(), type_of(&rows, "convert_widget_to_fixed_point").source.as_str()), ("number_milli", "name:fixed_point"));
    assert_eq!((type_of(&rows, "is_widget_open").result.as_str(), type_of(&rows, "is_widget_open").source.as_str()), ("bool", "name:is-prefix"));
    // No anlam, no doc slot, no name rule: unknown — the parameter names alone say nothing.
    assert_eq!((type_of(&rows, "widget_probe").result.as_str(), type_of(&rows, "widget_probe").source.as_str()), ("unknown", "unknown"));
}

#[test]
fn manual_only_operations_still_get_rows() {
    let manual = vec![
        Manual { native: "frobnicate_thing".into(), code: 1, kind: Kind::Function, note: String::new(), doc: "(frobnicate_thing,<thing_id>),".into(), line: None },
        Manual { native: "widget_maybe_ready".into(), code: 2, kind: Kind::Condition, note: String::new(), doc: "(widget_maybe_ready),".into(), line: None },
    ];
    let rows = parse_types(&types_toml(&[], &manual, &AnlamMap::new()));
    let thing = type_of(&rows, "frobnicate_thing");
    assert_eq!((thing.easy.as_str(), thing.result.as_str(), thing.source.as_str()), ("", "unknown", "manual:kind"));
    assert_eq!((type_of(&rows, "widget_maybe_ready").result.as_str(), type_of(&rows, "widget_maybe_ready").source.as_str()), ("bool", "kind:condition"));
    let scales = parse_scales(&scales_toml(&[], &manual, &AnlamMap::new()));
    assert_eq!(scale_of(&scales, "frobnicate_thing", "thing_id"), "raw");
}

/// The committed `scales.toml` against the committed vocabulary, with the counts of the
/// generated output held literal so a drift in the data is visible here first.
#[test]
fn committed_scales_counts() {
    let dir = root().join("kit-meta/easy");
    let scales_text = std::fs::read_to_string(dir.join("scales.toml")).expect("committed scales.toml");
    let rows = parse_scales(&scales_text);
    assert_eq!(rows.len(), 2043, "one row per vocabulary parameter");
    let count = |scale: &str| rows.iter().filter(|row| row.scale == scale).count();
    assert_eq!((count("milli"), count("raw"), count("time_ms"), count("time_100ms"), count("time_hours")), (96, 1915, 19, 5, 8));

    let ops_text = std::fs::read_to_string(dir.join("ops.json")).expect("committed ops.json");
    let ops: serde_json::Value = serde_json::from_str(&ops_text).expect("ops.json is JSON");
    let mut params_by_native: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut fixed_point_ops: BTreeSet<&str> = BTreeSet::new();
    for op in ops["ops"].as_array().expect("ops") {
        let native = op["native"].as_str().expect("native");
        let params: Vec<&str> = op["params"].as_array().expect("params").iter().map(|p| p.as_str().expect("param name")).collect();
        if params.iter().any(|param| param.ends_with("_fixed_point")) {
            fixed_point_ops.insert(native);
        }
        params_by_native.insert(native, params);
    }
    assert_eq!(fixed_point_ops.len(), 46, "operations with a *_fixed_point parameter");
    // Every vocabulary parameter, in order.
    let mut scale_params: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in &rows {
        scale_params.entry(row.native.as_str()).or_default().push(row.param.as_str());
    }
    for (native, params) in &params_by_native {
        if params.is_empty() {
            assert!(!scale_params.contains_key(native), "{native} has no parameters and no scale rows");
        } else {
            assert_eq!(scale_params.get(native), Some(&params.to_vec()), "{native}");
        }
    }
    // All 46 fixed-point operations carry a milli parameter (55 operations own milli in total).
    let milli_ops: BTreeSet<&str> = rows.iter().filter(|row| row.scale == "milli").map(|row| row.native.as_str()).collect();
    assert_eq!(milli_ops.len(), 55);
    assert!(fixed_point_ops.iter().all(|native| milli_ops.contains(native)), "every *_fixed_point operation has a milli row");
    assert!(rows.iter().filter(|row| row.native == "store_sqrt").any(|row| row.param == "destination_fixed_point" && row.scale == "milli"));
    // The header lists exactly the five intra-anlam tur/birim clashes of the current data.
    let conflict_lines = scales_text.lines().filter(|line| line.starts_with("# CONFLICT ")).count();
    assert_eq!(conflict_lines, 5);
    assert!(scales_text.contains("# conflicts: name_vs_anlam=0 tur_vs_birim=5"), "{scales_text}");
}

/// The committed `types.toml`: every operation once, every condition a bool.
#[test]
fn committed_types_counts() {
    let dir = root().join("kit-meta/easy");
    let rows = parse_types(&std::fs::read_to_string(dir.join("types.toml")).expect("committed types.toml"));
    assert_eq!(rows.len(), 1060);
    let count = |result: &str| rows.iter().filter(|row| row.result == result).count();
    assert_eq!(
        (count("bool"), count("number_raw"), count("number_milli"), count("text"), count("subject_kind"), count("unknown")),
        (116, 201, 23, 28, 99, 593)
    );
    let conditions: Vec<&TypeRow> = rows.iter().filter(|row| row.kind == "condition").collect();
    assert_eq!(conditions.len(), 105);
    assert!(conditions.iter().all(|row| row.result == "bool"), "every condition operation is bool");
    let texts: Vec<&TypeRow> = rows.iter().filter(|row| row.kind == "text").collect();
    assert_eq!(texts.len(), 28);
    assert!(texts.iter().all(|row| row.result == "text"));
    // Tur9-T36 pin: `str_is_empty` is a condition that can fail with no result slot, not a
    // text op — the R12 blanket `str_*` rule used to type it text, and the checker then
    // refused every `if text.is_empty(..)` (values_kit spot run found it, 2026-12-11).
    let empty = type_of(&rows, "str_is_empty");
    assert_eq!((empty.kind.as_str(), empty.result.as_str()), ("condition", "bool"));

    let ops_text = std::fs::read_to_string(dir.join("ops.json")).expect("committed ops.json");
    let ops: serde_json::Value = serde_json::from_str(&ops_text).expect("ops.json is JSON");
    let mut natives: BTreeSet<&str> = BTreeSet::new();
    for op in ops["ops"].as_array().expect("ops") {
        let native = op["native"].as_str().expect("native");
        assert!(natives.insert(native), "duplicate native in ops.json: {native}");
        let row = type_of(&rows, native);
        assert_eq!(row.kind, op["kind"].as_str().expect("kind"), "{native}");
        assert_eq!(row.easy, op["easy"].as_str().expect("easy"), "{native}");
    }
    assert_eq!(natives.len(), rows.len(), "types.toml covers exactly the vocabulary");
}

/// By construction there is no name-suffix heuristic in the generator: no parameter name is
/// ever inspected for an id/no ending. The needles are built at runtime so this file does
/// not contain them either.
#[test]
fn no_id_no_suffix_heuristic_in_the_generator() {
    let source = std::fs::read_to_string(root().join("crates/uw_easy/src/typemeta.rs")).expect("typemeta.rs");
    for stem in ["id", "no"] {
        for call in ["ends_with", "strip_suffix"] {
            let needle = format!("{call}(\"_{stem}\")");
            assert!(!source.contains(&needle), "typemeta.rs contains the suffix heuristic {needle}");
        }
    }
    // Behavioural twin: a parameter spelled like that changes nothing on its own.
    let records = vec![rec("widget_get_owner", 1, Kind::PropertyGet, &["destination", "thing_id", "thing_no"], "")];
    let rows = parse_types(&types_toml(&records, &[], &AnlamMap::new()));
    assert_eq!(type_of(&rows, "widget_get_owner").result, "number_raw", "doc destination, not a guessed subject");
}

/// The real kit: the atlas when this lane has one, else the kit header it is dumped from
/// (the same fallback as `tests/ops.rs`).
fn kit_atlas() -> Option<Atlas> {
    let atlas = root().join("target/uw-staging/atlas.json");
    if atlas.is_file() {
        if let Ok(atlas) = Atlas::from_path(&atlas) {
            return Some(atlas);
        }
    }
    let header = root().join("target/ref/kit/header_operations.py");
    if header.is_file() {
        if let Ok(atlas) = uw_easy::ops::atlas_from_header(&header) {
            return Some(atlas);
        }
    }
    None
}

/// Byte-identical regeneration of both new files (seeded with the committed manual.toml,
/// written to a temp folder exactly like the vocabulary test does).
#[test]
fn committed_scales_and_types_regenerate_byte_identical() {
    let Some(atlas) = kit_atlas() else {
        eprintln!("skipped: no target/uw-staging/atlas.json and no target/ref/kit/header_operations.py");
        return;
    };
    let report = uw_easy::ops::Report::generate(&atlas);
    let committed_dir = root().join("kit-meta/easy");
    let committed_manual = std::fs::read_to_string(committed_dir.join("manual.toml")).expect("committed manual.toml");
    let dir = std::env::temp_dir().join(format!("uw-easy-scales-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("manual.toml"), &committed_manual).expect("seed manual.toml");
    report.write(&dir).expect("generate scales and types");
    for name in ["scales.toml", "types.toml"] {
        let fresh = std::fs::read_to_string(dir.join(name)).expect(name);
        let committed = std::fs::read_to_string(committed_dir.join(name)).expect(name);
        assert_eq!(committed, fresh, "kit-meta/easy/{name} is stale; regenerate it with `uw easy`");
    }
    std::fs::remove_dir_all(&dir).expect("clean up");
}

fn temp_case(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("uw-easy-{tag}-{}", std::process::id()))
}

/// The five committed conflict rows, each asserted present with its correct sides,
/// cross-checked against the anlam source they were derived from (not just mirrored).
#[test]
fn committed_conflict_rows_are_the_five_tur_birim_clashes_with_correct_sides() {
    let dir = root().join("kit-meta/easy");
    let scales_text = std::fs::read_to_string(dir.join("scales.toml")).expect("committed scales.toml");
    let conflict_lines: Vec<&str> = scales_text
        .lines()
        .filter(|line| line.starts_with("# CONFLICT ") && *line != "# CONFLICT none")
        .collect();
    assert_eq!(
        conflict_lines,
        vec![
            "# CONFLICT store_asin param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)",
            "# CONFLICT store_acos param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)",
            "# CONFLICT store_atan param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)",
            "# CONFLICT store_atan2 param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)",
            "# CONFLICT store_atan2 param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)",
        ],
        "exactly the five tur/birim clashes, in file order (store_atan2 lists both of its value_fixed_point parameters)"
    );
    assert!(scales_text.contains("# conflicts: name_vs_anlam=0 tur_vs_birim=5"), "{scales_text}");
    assert!(!scales_text.contains("name=milli anlam=raw"), "no cross name-vs-anlam conflict in the committed data");

    // Independent source check: the anlam rows behind each conflict really say
    // tur=fixed_point / birim=raw for `value_fixed_point`, and agree on the destination.
    let anlam_dir = root().join("kit-meta/anlam/islemler");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&anlam_dir)
        .expect("anlam dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    let mut params_by_native: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("anlam file");
        let parsed: serde_json::Value = serde_json::from_str(&text).expect("anlam file is JSON");
        for (native, op) in parsed.as_object().expect("anlam object") {
            let params = op["params"].as_array().expect("anlam params").clone();
            params_by_native.entry(native.clone()).or_insert(params);
        }
    }
    let expected_clash_params: &[(&str, usize)] = &[
        ("store_asin", 1),
        ("store_acos", 1),
        ("store_atan", 1),
        ("store_atan2", 2),
    ];
    for (native, expected) in expected_clash_params {
        let params = &params_by_native[*native];
        let clashes = params
            .iter()
            .filter(|param| {
                param["ad"] == "value_fixed_point" && param["tur"] == "fixed_point" && param["birim"] == "raw"
            })
            .count();
        assert_eq!(clashes, *expected, "{native}: anlam tur/birim clash parameters");
        let destination = params
            .iter()
            .find(|param| param["ad"] == "destination_fixed_point")
            .unwrap_or_else(|| panic!("{native} destination_fixed_point in anlam"));
        assert_eq!(destination["tur"], "fixed_point", "{native} destination tur");
        assert_eq!(destination["birim"], "fixed_point", "{native} destination birim agrees, so no conflict");
        let listed = conflict_lines.iter().filter(|line| line.contains(&format!("CONFLICT {native} "))).count();
        assert_eq!(listed, *expected, "{native}: one conflict line per clashing parameter");
        assert!(
            conflict_lines
                .iter()
                .filter(|line| line.contains(&format!("CONFLICT {native} ")))
                .all(|line| line.contains("param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)")),
            "{native}: conflict sides are tur=fixed_point birim=raw(raw) -> milli"
        );
    }

    // The tur wins in the rows too: every parameter of the four operations is milli.
    let rows = parse_scales(&scales_text);
    let mut milli_rows = 0usize;
    for (native, _) in expected_clash_params {
        let op_rows: Vec<&ScaleRow> = rows.iter().filter(|row| row.native == *native).collect();
        assert!(!op_rows.is_empty(), "{native} has scale rows");
        assert!(op_rows.iter().all(|row| row.scale == "milli"), "{native}: tur wins, milli rows: {op_rows:?}");
        milli_rows += op_rows.len();
    }
    assert_eq!(milli_rows, 9, "asin/acos/atan: destination+value; atan2: destination+value+value");
}

/// Same fixture input -> same output bytes, however the records/manual/anlam entries are ordered.
#[test]
fn scales_and_types_toml_are_byte_deterministic_on_a_fixture_subset() {
    let records = vec![
        rec("widget_get_charge", 3, Kind::PropertyGet, &["destination_fixed_point", "value_fixed_point"], ""),
        rec("widget_wait", 1, Kind::Method, &["duration-in-1/1000-seconds"], ""),
        rec("widget_set_charge", 4, Kind::PropertySet, &["value_fixed_point"], ""),
        rec("widget_is_ready", 2, Kind::Condition, &["destination"], ""),
    ];
    let manual = vec![Manual {
        native: "frobnicate_thing".into(),
        code: 5,
        kind: Kind::Function,
        note: String::new(),
        doc: "(frobnicate_thing,<thing_id>),".into(),
        line: None,
    }];
    let anlam_entries: &[(&str, Vec<AnlamParam>)] = &[
        (
            "widget_get_charge",
            vec![
                aparam("destination_fixed_point", "fixed_point", "fixed_point", true),
                aparam("value_fixed_point", "fixed_point", "raw", false),
            ],
        ),
        ("widget_set_charge", vec![aparam("value_fixed_point", "number", "raw", false)]),
    ];
    let anlam = anlam_of(anlam_entries);

    let scales_first = scales_toml(&records, &manual, &anlam);
    let types_first = types_toml(&records, &manual, &anlam);
    assert_eq!(scales_toml(&records, &manual, &anlam).as_bytes(), scales_first.as_bytes(), "scales regenerate byte-identically");
    assert_eq!(types_toml(&records, &manual, &anlam).as_bytes(), types_first.as_bytes(), "types regenerate byte-identically");

    // Input order must not matter: rows are sorted by operation code, then native name.
    let mut reversed_records = records.clone();
    reversed_records.reverse();
    let mut reversed_manual = manual.clone();
    reversed_manual.reverse();
    let mut reversed_entries: Vec<(&str, Vec<AnlamParam>)> = anlam_entries.to_vec();
    reversed_entries.reverse();
    let reversed_anlam = anlam_of(&reversed_entries);
    assert_eq!(
        scales_toml(&reversed_records, &reversed_manual, &reversed_anlam).as_bytes(),
        scales_first.as_bytes(),
        "scales bytes are independent of input order"
    );
    assert_eq!(
        types_toml(&reversed_records, &reversed_manual, &reversed_anlam).as_bytes(),
        types_first.as_bytes(),
        "types bytes are independent of input order"
    );
    // The fixture really exercises both conflict kinds and every output file shape.
    assert!(scales_first.contains("# CONFLICT widget_get_charge param=value_fixed_point tur=fixed_point birim=raw(raw) -> milli (tur wins)"));
    assert!(scales_first.contains("# CONFLICT widget_set_charge param=value_fixed_point name=milli anlam=raw -> raw (anlam wins)"));
    assert!(types_first.contains("native = \"widget_is_ready\""));
    assert!(types_first.contains("result = \"bool\""));
}

const DET_FIXTURE: &str = r#"{
 "schema": 1,
 "kit_hash": "fixture",
 "ops": [
  {"name": "agent_get_position", "code": 1, "line": 770, "signature": "(agent_get_position,<position_no>,<agent_id>),", "lhs": true, "can_fail": false, "global_lhs": false},
  {"name": "store_sqrt", "code": 2140, "line": 1190, "signature": "(store_sqrt,<destination_fixed_point>,<value_fixed_point>),", "lhs": true, "can_fail": false, "global_lhs": false},
  {"name": "key_is_down", "code": 3, "line": 70, "signature": "(key_is_down, <key_id>),", "lhs": false, "can_fail": true, "global_lhs": false},
  {"name": "frobnicate_thing", "code": 14, "line": 999, "signature": "does something the rules do not know", "lhs": false, "can_fail": false, "global_lhs": false}
 ],
 "hooks": [],
 "ranges": [],
 "tables": {}
}"#;

/// The whole `Report::write` path (ops.json, manual.toml, scales.toml, types.toml) is
/// byte-deterministic for the same fixture atlas, written to two different temp folders.
#[test]
fn report_write_is_byte_deterministic_on_a_fixture_atlas() {
    let atlas = Atlas::from_str(DET_FIXTURE).expect("fixture atlas");
    let first = Report::generate(&atlas);
    let second = Report::generate(&atlas);
    assert_eq!(first, second, "Report::generate is deterministic for the same atlas");

    let dir_a = temp_case("det43-a");
    let dir_b = temp_case("det43-b");
    for dir in [&dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(dir);
    }
    first.write(&dir_a).expect("write to A");
    second.write(&dir_b).expect("write to B");
    for name in ["ops.json", "manual.toml", "scales.toml", "types.toml"] {
        let bytes_a = std::fs::read(dir_a.join(name)).unwrap_or_else(|_| panic!("{name} in A"));
        let bytes_b = std::fs::read(dir_b.join(name)).unwrap_or_else(|_| panic!("{name} in B"));
        assert_eq!(bytes_a, bytes_b, "{name} bytes differ between two writes of the same atlas");
    }
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

/// A malformed anlam row (or file) must fail the generation loudly: the current silent
/// skip drops the whole file and quietly falls back to the repository anlam data
/// (or to no anlam at all), producing wrong scales/types with no error.
#[test]
fn malformed_anlam_fails_loudly_instead_of_silently_falling_back() {
    let cases: &[(&str, &str)] = &[
        (
            "missing-ad",
            r#"{"widget_get_charge": {"params": [
             {"ad": "destination_fixed_point", "tur": "fixed_point", "birim": "fixed_point", "yazilir": true},
             {"tur": "number", "birim": "raw", "yazilir": false}
            ]}}"#,
        ),
        (
            "yazilir-not-bool",
            r#"{"widget_get_charge": {"params": [
             {"ad": "destination_fixed_point", "tur": "fixed_point", "birim": "fixed_point", "yazilir": "yes"}
            ]}}"#,
        ),
        ("truncated", r#"{"widget_get_charge": {"params": [{"ad": "#),
        ("top-level-array", "[]"),
    ];
    for (tag, bad_json) in cases {
        let base = temp_case(&format!("bad43-{tag}"));
        let _ = std::fs::remove_dir_all(&base);
        let out = base.join("out");
        // Candidate for out dir: <out>/../anlam/islemler.
        let anlam_dir = base.join("anlam/islemler");
        std::fs::create_dir_all(&anlam_dir).expect("anlam temp dir");
        std::fs::write(anlam_dir.join("bad.json"), bad_json).expect("malformed anlam file");

        let err = Report::default()
            .write(&out)
            .expect_err(&format!("{tag}: malformed anlam must fail loudly, but Report::write succeeded (silent skip)"));
        assert!(err.to_string().contains("bad.json"), "{tag}: error names the malformed file: {err}");
        assert!(!out.join("scales.toml").exists(), "{tag}: no scales.toml is written from malformed anlam");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A malformed hand-written `manual.toml` must fail loudly and must not be overwritten:
/// silently discarding it erases the hand-filled names on the next write.
#[test]
fn malformed_manual_toml_fails_loudly_and_is_not_overwritten() {
    let cases: &[(&str, &str)] = &[
        (
            "native-not-a-string",
            "[[op]]\neasy = \"thing.frobnicate\"\nnative = 5\nkind = \"function\"\ncode = 14\ndoc = \"x\"\n",
        ),
        ("missing-native", "[[op]]\neasy = \"thing.frobnicate\"\n"),
        ("syntax-broken", "[[op]\neasy = \"thing.frobnicate\"\n"),
    ];
    for (tag, bad_toml) in cases {
        let out = temp_case(&format!("badmanual43-{tag}"));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).expect("temp dir");
        let manual_path = out.join("manual.toml");
        std::fs::write(&manual_path, bad_toml).expect("malformed manual.toml");

        let err = Report::default()
            .write(&out)
            .expect_err(&format!("{tag}: malformed manual.toml must fail loudly, but Report::write succeeded (silent skip)"));
        assert!(err.to_string().contains("manual.toml"), "{tag}: error names manual.toml: {err}");
        assert_eq!(
            std::fs::read_to_string(&manual_path).expect("manual.toml still there"),
            *bad_toml,
            "{tag}: the malformed manual.toml is not overwritten"
        );
        let _ = std::fs::remove_dir_all(&out);
    }
}

/// `load_anlam_from` on a fixture folder: same files -> same map (first entry per
/// operation wins, files in name order), and one malformed file fails the whole load
/// with the file named instead of dropping just that file's rows.
#[test]
fn load_anlam_from_is_deterministic_and_loud_on_malformed_files() {
    let dir = temp_case("load43");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture anlam dir");
    std::fs::write(
        dir.join("a.json"),
        r#"{"widget_get_charge": {"params": [{"ad": "destination_fixed_point", "tur": "fixed_point", "birim": "fixed_point", "yazilir": true}]},
            "widget_wait": {"params": [{"ad": "duration", "tur": "number", "birim": "ms", "yazilir": false}]}}"#,
    )
    .expect("a.json");
    std::fs::write(
        dir.join("b.json"),
        r#"{"widget_get_charge": {"params": [{"ad": "other", "tur": "number", "birim": "raw", "yazilir": false}]},
            "widget_is_ready": {"params": []}}"#,
    )
    .expect("b.json");
    std::fs::write(dir.join("notes.txt"), "not json, not an anlam file").expect("notes.txt");

    let first = load_anlam_from(&dir).expect("fixture anlam loads");
    let second = load_anlam_from(&dir).expect("fixture anlam loads again");
    assert_eq!(first, second, "same folder -> same map");
    assert_eq!(first.len(), 3);
    // a.json sorts before b.json, so its widget_get_charge entry wins.
    assert_eq!(first["widget_get_charge"].params.len(), 1);
    assert_eq!(first["widget_get_charge"].params[0].ad, "destination_fixed_point");

    std::fs::write(dir.join("b.json"), r#"{"widget_is_ready": {"params": [{"tur": "bool"}]}}"#)
        .expect("malformed b.json");
    let err = load_anlam_from(&dir).expect_err("one malformed row (missing ad) fails the whole load");
    assert!(err.to_string().contains("b.json"), "error names the malformed file: {err}");

    let missing = load_anlam_from(&dir.join("does-not-exist"));
    assert!(missing.is_err(), "a missing anlam folder is an error for the direct loader, not an empty map");

    let _ = std::fs::remove_dir_all(&dir);
}
