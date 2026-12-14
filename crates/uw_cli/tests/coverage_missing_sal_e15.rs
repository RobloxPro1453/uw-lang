//! SAL-E15 (ROADMAP O0.1): `uw coverage` 100% threshold MEASUREMENT — the missing-ops list.
//!
//! Audit lane, not a gate: this test runs the real `uw coverage --all --json` (repo goldens,
//! real atlas, real `kit-meta/hooks.toml`) and cross-checks every count against the kit
//! denominator (`kit-meta/easy/ops.json` native names — never a number typed in here).
//! It does NOT assert 100%: O0.1 is unmet today, and a permanently red test would hide, not
//! close, the gaps. What it asserts is that the measurement is internally exact, so the
//! printed missing lists can be trusted at face value:
//!
//! - kit denominator == atlas ops (same set, no duplicates on either side);
//! - ops filled + empty == total for every grid, and the `--all` empty list partitions by
//!   grid prefix exactly (`op.*` silver-missing vs `hook.*`/`game_hook.*`/table cells);
//! - gold op cells are a subset of silver-filled ops and match the `ops.gold` count;
//! - the "named" axis replicated from `CoreData::builtin()` (the same step walk
//!   `coverage.rs::core_words` does) reproduces `core.reachable`, so
//!   `kit_ops - reachable` is the true named-missing list;
//! - the probe-failure words listed by the `--all` text output count exactly
//!   `core.words - core.lowered`;
//! - every printed percent recomputes from its counts (one-decimal rounding).
//!
//! Run with `--nocapture` to see the full measured lists. Denominator notes: `core.words` /
//! `core.lowered` count probeable kit words (skipped non-agent subjects excluded —
//! `core.skipped` is a count only; `uw coverage` names no skipped word), while the named /
//! silver / gold op axes all divide by the kit op count.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const REAL_ATLAS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/uw-staging/atlas.json"
);
const KIT_OPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
const REAL_HOOKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/hooks.toml");

fn root_path(rel: &str) -> PathBuf {
    Path::new(ROOT).join(rel)
}

/// The real-repo `uw coverage` arguments (the command's own defaults, pinned to the repo root
/// so the measure does not depend on how `uw_home` resolves under the test harness).
fn coverage_args(atlas: &str) -> Vec<String> {
    vec![
        "coverage".to_owned(),
        "--all".to_owned(),
        "--atlas".to_owned(),
        atlas.to_owned(),
        "--golden".to_owned(),
        root_path("crates/uw_cli/tests/golden")
            .display()
            .to_string(),
        "--core-golden".to_owned(),
        root_path("crates/uw_core/tests/golden")
            .display()
            .to_string(),
        "--gold".to_owned(),
        root_path("docs/coverage-gold.txt").display().to_string(),
        "--hooks".to_owned(),
        REAL_HOOKS.to_owned(),
    ]
}

fn run_coverage(json: bool) -> (bool, String) {
    let mut args = coverage_args(REAL_ATLAS);
    if json {
        args.push("--json".to_owned());
    }
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(&args)
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
    )
}

fn num(value: &serde_json::Value, what: &str) -> u64 {
    value
        .as_u64()
        .unwrap_or_else(|| panic!("{what} must be a number in coverage JSON: {value}"))
}

/// One grid of the JSON report (`tables`/`hooks`/`game_hooks`/`ops`/`core` share this shape
/// for the fields checked here).
fn grid<'a>(json: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    json[name]
        .as_object()
        .unwrap_or_else(|| panic!("{name} grid missing: {json}"));
    &json[name]
}

fn percent(filled: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * filled as f64 / total as f64
    }
}

#[test]
#[ignore = "heavy audit lane (not a gate): two full coverage runs; run with -- --ignored"]
fn sal_e15_missing_ops_against_the_kit_denominator() {
    // Measurement needs the staged real atlas + the kit inventory; without them there is
    // nothing honest to print (same skip shape as the real-atlas test in coverage.rs).
    for (label, path) in [
        ("real atlas", REAL_ATLAS),
        ("kit ops", KIT_OPS),
        ("real hooks", REAL_HOOKS),
    ] {
        if !Path::new(path).is_file() {
            eprintln!("SAL-E15: no {label} at {path}: skipping the O0.1 measurement");
            return;
        }
    }
    for dir in ["crates/uw_cli/tests/golden", "crates/uw_core/tests/golden"] {
        if !root_path(dir).is_dir() {
            eprintln!("SAL-E15: no golden folder {dir}: skipping the O0.1 measurement");
            return;
        }
    }

    // --- Denominator: kit ops.json native names, cross-checked against the atlas its ops.
    let kit_text = std::fs::read_to_string(KIT_OPS).expect("kit ops.json");
    let kit_json: serde_json::Value =
        serde_json::from_str(&kit_text).expect("kit ops.json is JSON");
    let kit_ops_list: Vec<&str> = kit_json["ops"]
        .as_array()
        .expect("kit ops.json ops array")
        .iter()
        .filter_map(|op| op["native"].as_str())
        .collect();
    let kit_ops: BTreeSet<&str> = kit_ops_list.iter().copied().collect();
    assert!(
        !kit_ops.is_empty(),
        "kit ops.json must hold the denominator"
    );
    assert_eq!(
        kit_ops.len(),
        kit_ops_list.len(),
        "duplicate native names in kit ops.json would inflate the denominator"
    );

    let atlas_text = std::fs::read_to_string(REAL_ATLAS).expect("the real atlas");
    let atlas_json: serde_json::Value =
        serde_json::from_str(&atlas_text).expect("the atlas is JSON");
    let atlas_ops: BTreeSet<&str> = atlas_json["ops"]
        .as_array()
        .expect("atlas ops array")
        .iter()
        .filter_map(|op| op["name"].as_str())
        .collect();
    assert_eq!(
        atlas_ops, kit_ops,
        "atlas ops and kit ops.json native names must be the same set (denominator drift)"
    );
    let denominator = kit_ops.len() as u64;

    // --- The measured run.
    let (ok, out) = run_coverage(true);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    for name in ["tables", "hooks", "game_hooks", "ops"] {
        let g = grid(&json, name);
        let filled = num(&g["filled"], name);
        let total = num(&g["total"], name);
        let printed = g["percent"].as_f64().expect("percent");
        assert!(
            (percent(filled, total) - printed).abs() < 0.051,
            "{name} percent {printed} does not recompute from {filled}/{total}"
        );
    }
    assert_eq!(
        num(&grid(&json, "ops")["total"], "ops.total"),
        denominator,
        "ops.total is the kit denominator"
    );
    assert_eq!(
        num(&grid(&json, "core")["total"], "core.total"),
        denominator,
        "core.total is the kit denominator"
    );
    let core = grid(&json, "core");
    let core_percent = core["percent"].as_f64().expect("core percent");
    assert!(
        (percent(num(&core["reachable"], "core.reachable"), denominator) - core_percent).abs()
            < 0.051,
        "core percent {core_percent} does not recompute from reachable counts"
    );

    // --- Empty cells partition by grid, exactly (with --all every grid lists its empties).
    let empty: Vec<&str> = json["empty"]
        .as_array()
        .expect("empty array")
        .iter()
        .filter_map(|cell| cell.as_str())
        .collect();
    let by_prefix =
        |prefix: &str| empty.iter().filter(|cell| cell.starts_with(prefix)).count() as u64;
    let silver_missing: BTreeSet<&str> = empty
        .iter()
        .filter_map(|cell| cell.strip_prefix("op."))
        .collect();
    let ops_filled = num(&grid(&json, "ops")["filled"], "ops.filled");
    assert_eq!(
        silver_missing.len() as u64 + ops_filled,
        denominator,
        "silver-filled ops + op.* empties must rebuild the kit denominator"
    );
    assert!(
        silver_missing.iter().all(|op| kit_ops.contains(op)),
        "every op.* empty cell must be a kit op"
    );
    for (name, prefix) in [("hooks", "hook."), ("game_hooks", "game_hook.")] {
        let g = grid(&json, name);
        assert_eq!(
            by_prefix(prefix) + num(&g["filled"], name),
            num(&g["total"], name),
            "{name} empties in the --all list must rebuild its total"
        );
    }
    let tables = grid(&json, "tables");
    let table_cells =
        empty.len() as u64 - by_prefix("op.") - by_prefix("hook.") - by_prefix("game_hook.");
    assert_eq!(
        table_cells + num(&tables["filled"], "tables.filled"),
        num(&tables["total"], "tables.total"),
        "table empties (the unprefixed remainder) must rebuild the tables total"
    );

    // --- Gold ops: filled, and counted.
    let gold_cells: Vec<&str> = json["gold_cells"]
        .as_array()
        .expect("gold_cells array")
        .iter()
        .filter_map(|cell| cell.as_str())
        .collect();
    let gold_ops: BTreeSet<&str> = gold_cells
        .iter()
        .filter_map(|cell| cell.strip_prefix("op."))
        .collect();
    assert_eq!(
        gold_ops.len() as u64,
        num(&grid(&json, "ops")["gold"], "ops.gold"),
        "gold op cells vs ops.gold"
    );
    assert!(
        gold_ops
            .iter()
            .all(|op| kit_ops.contains(op) && !silver_missing.contains(op)),
        "a gold op must be a kit op that is silver-filled"
    );

    // --- Named axis: replicate coverage.rs::core_words' step walk over CoreData::builtin().
    let data = uw_core::lower::CoreData::builtin().expect("core data");
    let reachable_all: BTreeSet<&str> = data
        .properties
        .iter()
        .flat_map(|prop| {
            prop.get
                .iter()
                .chain(&prop.set)
                .chain(&prop.cond)
                .chain(&prop.run)
        })
        .map(|step| step.op.as_str())
        .collect();
    assert_eq!(
        reachable_all.len() as u64,
        num(&core["reachable"], "core.reachable"),
        "the replicated reachable walk must reproduce core.reachable (coverage.rs drift)"
    );
    let reachable_kit: BTreeSet<&str> = reachable_all.intersection(&kit_ops).copied().collect();
    let outside_kit: Vec<&str> = reachable_all.difference(&kit_ops).copied().collect();
    let named_missing: Vec<&str> = kit_ops.difference(&reachable_all).copied().collect();
    assert_eq!(
        named_missing.len() as u64 + reachable_kit.len() as u64,
        denominator,
        "named-missing + reachable kit ops must rebuild the denominator"
    );

    // --- Lowered axis: the --all text output names every probe word that failed to lower.
    let (ok, text) = run_coverage(false);
    assert!(ok, "coverage text run must succeed:\n{text}");
    let core_line = text
        .lines()
        .position(|line| line.trim_start().starts_with("core language:"))
        .expect("--all text output must carry the core language line");
    let failed_words: BTreeSet<&str> = text
        .lines()
        .skip(core_line + 1)
        .filter_map(|line| {
            // Lines are "  <word path>: <first error line>"; the path itself holds no ": ".
            line.strip_prefix("  ")
                .and_then(|rest| rest.split_once(": "))
                .map(|(word, _)| word.trim())
                .filter(|word| !word.is_empty())
        })
        .collect();
    let words = num(&core["words"], "core.words");
    let lowered = num(&core["lowered"], "core.lowered");
    assert_eq!(
        failed_words.len() as u64 + lowered,
        words,
        "failed probe words listed in --all text must rebuild core.words"
    );

    // --- The measurement itself: counts first, then the full missing lists (audit output).
    let silver_missing_sorted: Vec<&str> = silver_missing.iter().copied().collect();
    eprintln!(
        "SAL-E15 O0.1 MEASUREMENT (base coverage run, kit denominator = {} ops)",
        denominator
    );
    eprintln!(
        "  named    (core.reachable): {}/{} ({:.1}%) — missing {} {}",
        num(&core["reachable"], "core.reachable"),
        denominator,
        percent(num(&core["reachable"], "core.reachable"), denominator),
        named_missing.len(),
        if named_missing.len() == 1 {
            "op"
        } else {
            "ops"
        },
    );
    eprintln!("  named-missing ops: {}", named_missing.join(", "));
    eprintln!(
        "  lowered  (probeable words): {}/{} — failed {}, skipped {} (count only; coverage names no skipped word)",
        lowered,
        words,
        failed_words.len(),
        num(&core["skipped"], "core.skipped"),
    );
    eprintln!(
        "  lowered-failed words: {}",
        failed_words.iter().copied().collect::<Vec<_>>().join(", ")
    );
    eprintln!(
        "  silver   (golden-proven ops): {}/{} ({:.1}%) — missing {} ops",
        ops_filled,
        denominator,
        percent(ops_filled, denominator),
        silver_missing.len(),
    );
    eprintln!("  silver-missing ops: {}", silver_missing_sorted.join(", "));
    eprintln!(
        "  gold     (in-game-proven ops): {}/{} ({:.1}%) — missing {} ops; gold ops: {}",
        gold_ops.len(),
        denominator,
        percent(gold_ops.len() as u64, denominator),
        denominator - gold_ops.len() as u64,
        gold_ops.iter().copied().collect::<Vec<_>>().join(", "),
    );
    for name in ["tables", "hooks", "game_hooks"] {
        let g = grid(&json, name);
        eprintln!(
            "  {name}: {}/{} ({}%) gold {}",
            num(&g["filled"], name),
            num(&g["total"], name),
            g["percent"],
            num(&g["gold"], name),
        );
    }
    eprintln!(
        "  reachable step-ops outside the kit denominator: {} {}",
        outside_kit.len(),
        outside_kit.join(", "),
    );
    eprintln!(
        "  O0.1 distance to 100%: named {} missing, silver {} missing, gold {} missing (threshold NOT asserted — audit lane)",
        named_missing.len(),
        silver_missing.len(),
        denominator - gold_ops.len() as u64,
    );
}
