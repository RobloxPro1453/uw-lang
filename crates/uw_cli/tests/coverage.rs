//! T-120: `uw coverage` — the cells of the Module System inventory a golden test proves, the tags
//! that have no proof behind them, and the cell totals read from the atlas (never typed in here).
//! The `game_*` cells come from a hooks.toml the test writes (never the repo's, never typed in),
//! and the core goldens are a scratch folder the test fills by hand: their `expected.ops` proves
//! named cells (ops, ti_* hooks, game_* hooks) but never a table cell.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_coverage.json");
const REAL_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
const REAL_HOOKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/hooks.toml");

/// A scratch folder under the system temp dir; the test that makes it removes it again.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-coverage-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// The gold list of the test: a header line and the given cells.
fn gold_list(dir: &Path, cells: &[&str]) -> PathBuf {
    let path = dir.join("gold.txt");
    let mut text = String::from("# in-game proofs\n");
    for cell in cells {
        text.push_str(cell);
        text.push('\n');
    }
    std::fs::write(&path, text).expect("gold list");
    path
}

/// The gold list of the test: a header line and nothing else.
fn empty_gold(dir: &Path) -> PathBuf {
    gold_list(dir, &[])
}

fn coverage(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("coverage")
        .args(args)
        .args(["--atlas", FIXTURE])
        .output()
        .expect("uw runs");
    (out.status.success(), String::from_utf8(out.stdout).expect("utf-8 stdout"))
}

/// One golden test folder: its `input.uw` and the one file its `expected/` holds. The
/// expected text carries a patch call, which is what a table cell's proof now requires.
fn golden(case: &Path, name: &str, input: &str, expected: &str) {
    golden_text(case, name, input, expected, "# generated\ngame_menus = _uw.add_entry(game_menus, [])\n");
}

/// One golden test folder whose expected file carries the given text (the named-cell proof).
fn golden_text(case: &Path, name: &str, input: &str, expected: &str, text: &str) {
    let dir = case.join(name);
    std::fs::create_dir_all(dir.join("expected")).expect("expected folder");
    std::fs::write(dir.join("input.uw"), input).expect("input.uw");
    std::fs::write(dir.join("expected").join(format!("{expected}.py")), text).expect("expected file");
}

/// An empty folder under `dir` (a golden folder with no cases).
fn empty_dir(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir_all(&path).expect("empty folder");
    path
}

/// A hooks.toml inventory of the given `game_*` names: one `[name]` table each, like the real
/// `kit-meta/hooks.toml` (only the headers are read, so the bodies stay out).
fn hooks_toml(dir: &Path, names: &[&str]) -> PathBuf {
    let path = dir.join("hooks.toml");
    let mut text = String::from("# engine hooks (test)\n");
    for name in names {
        text.push_str(&format!("[{name}]\nchannels = []\n"));
    }
    std::fs::write(&path, text).expect("hooks.toml");
    path
}

/// One core golden case: its `input.uw` and its `expected.ops` side by side (no folder, no module
/// file — that is exactly what a core case is).
fn core_case(case: &Path, name: &str, input: &str, ops: &str) {
    let dir = case.join(name);
    std::fs::create_dir_all(&dir).expect("core case folder");
    std::fs::write(dir.join("input.uw"), input).expect("input.uw");
    std::fs::write(dir.join("expected.ops"), ops).expect("expected.ops");
}

#[test]
fn a_tag_without_its_table_in_the_expected_output_does_not_count() {
    let dir = scratch("tables");
    let case = dir.join("golden");
    // Proven: the tag says a menu is created and the expected output is module_game_menus.py.
    golden(&case, "good_menu", "mod coverage\n\n// covers: menus.new\nnew menu start2 {\n    text \"@Hi\"\n}\n", "module_game_menus");
    // A lie: the tag says the menu is overridden, the expected output is another module.
    golden(&case, "bad_menu", "mod coverage\n\n// covers: menus.override\n", "module_scripts");

    // Gold: a cell the file lists counts only when a golden test proves it too.
    let gold = gold_list(&dir, &["menus.new", "menus.override"]);
    // No core cases here, and one game hook: the grids must not leak the repo's real folders.
    let core = empty_dir(&dir, "core-golden");
    let core_arg = core.display().to_string();
    let hooks = hooks_toml(&dir, &["game_start"]);
    let hooks_arg = hooks.display().to_string();
    let (ok, out) = coverage(&["--json", "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &hooks_arg]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    assert_eq!(json["tables"]["filled"], 1, "{json}");
    assert_eq!(json["hooks"]["filled"], 0, "{json}");
    assert_eq!(json["game_hooks"]["filled"], 0, "{json}");
    assert_eq!(json["game_hooks"]["total"], 1, "{json}");
    assert_eq!(json["ops"]["filled"], 0, "{json}");
    assert_eq!(json["tables"]["gold"], 1, "menus.override has no proof, so only menus.new is gold: {json}");
    assert_eq!(json["gold_cells"], serde_json::json!(["menus.new"]), "{json}");
    let unproven = json["tags_without_proof"].as_array().expect("tags_without_proof");
    assert_eq!(unproven.len(), 1, "{json}");
    assert_eq!(unproven[0]["test"], "bad_menu");
    assert_eq!(unproven[0]["cell"], "menus.override");

    let empty: Vec<&str> = json["empty"].as_array().expect("empty").iter().filter_map(|cell| cell.as_str()).collect();
    assert!(empty.contains(&"menus.like"), "{json}");
    assert!(!empty.iter().any(|cell| cell.starts_with("hook.")), "the table grid alone without --all: {json}");
    assert!(!empty.iter().any(|cell| cell.starts_with("game_hook.")), "the table grid alone without --all: {json}");

    // The plain output names the same things.
    let (ok, text) = coverage(&["--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &hooks_arg]);
    assert!(ok, "coverage must succeed:\n{text}");
    assert!(text.contains("tag without proof: 1"), "{text}");
    assert!(text.contains("bad_menu: menus.override"), "{text}");
    assert!(text.contains("game"), "{text}");

    // `--all` adds the empty hook, game hook and op cells to the list.
    let (ok, out) = coverage(&[
        "--json",
        "--all",
        "--golden",
        &case.display().to_string(),
        "--gold",
        &gold.display().to_string(),
        "--core-golden",
        &core_arg,
        "--hooks",
        &hooks_arg,
    ]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    let empty: Vec<&str> = json["empty"].as_array().expect("empty").iter().filter_map(|cell| cell.as_str()).collect();
    assert!(empty.contains(&"hook.ti_on_game_start"), "{json}");
    assert!(empty.contains(&"game_hook.game_start"), "{json}");
    assert!(empty.contains(&"op.assign"), "{json}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_cell_totals_are_the_counts_of_the_atlas() {
    let text = std::fs::read_to_string(FIXTURE).expect("the coverage atlas fixture");
    let atlas: serde_json::Value = serde_json::from_str(&text).expect("the fixture is JSON");
    let tables = atlas["tables"].as_object().expect("tables").len() * 5;
    let hooks = atlas["constants"]
        .as_array()
        .expect("constants")
        .iter()
        .filter_map(|constant| constant["name"].as_str())
        .filter(|name| name.starts_with("ti_") && *name != "ti_once" && *name != "ti_never")
        .collect::<BTreeSet<&str>>()
        .len();
    let ops = atlas["ops"]
        .as_array()
        .expect("ops")
        .iter()
        .filter_map(|op| op["name"].as_str())
        .collect::<BTreeSet<&str>>()
        .len();
    assert!(tables > 0 && hooks > 0 && ops > 0, "the fixture must hold every grid");

    let dir = scratch("totals");
    let case = dir.join("golden");
    std::fs::create_dir_all(&case).expect("golden folder");
    let gold = empty_gold(&dir);
    // The game_* total is the count of the hooks.toml handed over, not of the fixture atlas.
    let game_names = ["game_start", "game_get_troop_wage"];
    let game_hooks = hooks_toml(&dir, &game_names);
    let game_hooks_arg = game_hooks.display().to_string();
    let core = empty_dir(&dir, "core-golden");
    let core_arg = core.display().to_string();
    let (ok, out) = coverage(&["--json", "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &game_hooks_arg]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    assert_eq!(json["tables"]["total"], tables, "{json}");
    assert_eq!(json["hooks"]["total"], hooks, "{json}");
    assert_eq!(json["game_hooks"]["total"], game_names.len(), "{json}");
    assert_eq!(json["ops"]["total"], ops, "{json}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
#[ignore = "heavy: coverage probe loop over every kit word on the real atlas; run with -- --ignored"]
fn the_core_language_reaches_the_kits_words_on_the_real_atlas() {
    if !Path::new(REAL_ATLAS).exists() {
        eprintln!("no real atlas at {REAL_ATLAS}: skipping the core language measure");
        return;
    }
    let dir = scratch("core-words");
    let case = dir.join("golden");
    std::fs::create_dir_all(&case).expect("golden folder");
    let gold = empty_gold(&dir);
    let core = empty_dir(&dir, "core-golden");
    let core_arg = core.display().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("coverage")
        .args(["--json", "--atlas", REAL_ATLAS, "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", REAL_HOOKS])
        .output()
        .expect("uw runs");
    assert!(out.status.success(), "coverage must succeed:\n{}", String::from_utf8_lossy(&out.stdout));
    let json: serde_json::Value =
        serde_json::from_str(String::from_utf8(out.stdout).expect("utf-8 stdout").trim()).expect("one JSON object");

    let core = &json["core"];
    // SAL-B07 widened the probe (subjects beyond the player agent): measured on the real atlas
    // (`uw coverage --json`, 2026-12-10) — words 1075, lowered 1068, skipped 33, reachable
    // 1042 of 1060 ops. The gates pin those measured values as floors/ceilings, not ceilings of
    // ambition: growth is welcome, shrinkage is the regression this test exists to catch.
    assert!(core["reachable"].as_u64().unwrap_or(0) >= 1042, "{json}");
    assert_eq!(core["total"], 1060, "{json}");
    let words = core["words"].as_u64().expect("core.words");
    let lowered = core["lowered"].as_u64().expect("core.lowered");
    let skipped = core["skipped"].as_u64().expect("core.skipped");
    assert!(words >= 1075, "only {words} kit words are probeable: {json}");
    assert!(lowered >= words * 99 / 100, "only {lowered}/{words} kit words lower: {json}");
    assert!(skipped <= 33, "{skipped} kit words have no probeable form: {json}");

    // The old keys still count what the real atlas holds.
    let text = std::fs::read_to_string(REAL_ATLAS).expect("the real atlas");
    let atlas: serde_json::Value = serde_json::from_str(&text).expect("the atlas is JSON");
    let tables = atlas["tables"].as_object().expect("tables").len() * 5;
    let hooks = atlas["constants"]
        .as_array()
        .expect("constants")
        .iter()
        .filter_map(|constant| constant["name"].as_str())
        .filter(|name| name.starts_with("ti_") && *name != "ti_once" && *name != "ti_never")
        .collect::<BTreeSet<&str>>()
        .len();
    let ops = atlas["ops"]
        .as_array()
        .expect("ops")
        .iter()
        .filter_map(|op| op["name"].as_str())
        .collect::<BTreeSet<&str>>()
        .len();
    assert_eq!(json["tables"]["total"], tables, "{json}");
    assert_eq!(json["hooks"]["total"], hooks, "{json}");
    // The game_* grid counts the [game_*] tables of the real hooks.toml, read here the same way.
    let hooks_text = std::fs::read_to_string(REAL_HOOKS).expect("the real hooks.toml");
    let game_hooks = hooks_text
        .lines()
        .filter_map(|line| line.trim().strip_prefix('[').and_then(|rest| rest.strip_suffix(']')))
        .filter(|name| name.starts_with("game_"))
        .collect::<BTreeSet<&str>>()
        .len();
    assert!(game_hooks > 0, "the real hooks.toml must hold the game_* inventory");
    assert_eq!(json["game_hooks"]["total"], game_hooks, "{json}");
    assert_eq!(json["ops"]["total"], ops, "{json}");
    assert!(json["overall"].is_number(), "{json}");
    assert!(json["gold_cells"].is_array(), "{json}");
    assert!(json["empty"].is_array(), "{json}");
    assert!(json["tags_without_proof"].is_array(), "{json}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_core_golden_tag_counts_named_cells_and_a_table_cell_with_its_record_section() {
    let dir = scratch("core-tags");
    let case = dir.join("golden");
    std::fs::create_dir_all(&case).expect("golden folder");
    let core = dir.join("core-golden");
    // Proven from expected.ops: an op, a ti_* hook and a game_* hook, all whole words.
    core_case(
        &core,
        "named_good",
        "// covers: op.assign, hook.ti_on_game_start, game_hook.game_start\nvar x = 1\n",
        "== script_append game_start\n  assign $x, 1\n== mission_trigger (event ti_on_game_start)\n",
    );
    // A lie by substring: display_message inside a longer word is not the op.
    core_case(&core, "wordy_bad", "// covers: op.display_message\n", "(display_message_count, 1)\n");
    // A table cell from a core case: expected.ops has no module file and no record section
    // for it, so it cannot count.
    core_case(&core, "table_lie", "// covers: menus.new\n", "assign $x, 1\n");
    // The same kind of tag with the dump's new-record section counts: `like` with a source.
    core_case(
        &core,
        "table_good",
        "// covers: menus.like\n",
        "== new menu menus en_camp like camp (t:1)\n  name \"Camp\"\n",
    );
    // A record override section counts for menus.override.
    core_case(
        &core,
        "table_override",
        "// covers: menus.override\n",
        "== native_edit menus camp record menu (t:1)\n  text \"Camp\"\n",
    );
    // An error_ core case proves nothing, even when its text names the op.
    core_case(&core, "error_bad", "// covers: op.party_add_members\n", "party_add_members $x\n");

    let hooks = hooks_toml(&dir, &["game_start", "game_get_troop_wage"]);
    let hooks_arg = hooks.display().to_string();
    let core_arg = core.display().to_string();
    let gold = gold_list(&dir, &["op.assign", "game_hook.game_start"]);
    let (ok, out) = coverage(&["--json", "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &hooks_arg]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    assert_eq!(json["tables"]["filled"], 2, "only the section-backed core table cells count: {json}");
    assert_eq!(json["hooks"]["filled"], 1, "{json}");
    assert_eq!(json["game_hooks"]["filled"], 1, "{json}");
    assert_eq!(json["game_hooks"]["total"], 2, "{json}");
    assert_eq!(json["game_hooks"]["gold"], 1, "{json}");
    assert_eq!(json["ops"]["filled"], 1, "only the proven assign counts: {json}");
    assert_eq!(json["ops"]["gold"], 1, "{json}");

    let unproven = json["tags_without_proof"].as_array().expect("tags_without_proof");
    let by_cell = |cell: &str| {
        unproven
            .iter()
            .find(|item| item["cell"] == cell)
            .unwrap_or_else(|| panic!("{cell} must be listed without proof: {json}"))
    };
    let wordy = by_cell("op.display_message");
    assert_eq!(wordy["test"], "core:wordy_bad", "{json}");
    let table = by_cell("menus.new");
    assert_eq!(table["test"], "core:table_lie", "{json}");
    assert!(table["reason"].as_str().expect("reason").contains("core golden"), "{json}");
    let error = by_cell("op.party_add_members");
    assert_eq!(error["test"], "core:error_bad", "{json}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_game_hook_cell_counts_from_a_cli_golden_that_names_it() {
    let dir = scratch("game-hooks");
    let case = dir.join("golden");
    // Proven: the expected module text names the game_* script as a whole word.
    golden_text(
        &case,
        "wage",
        "mod coverage\n\n// covers: game_hook.game_get_troop_wage\n",
        "module_scripts",
        "game_get_troop_wage (set_trigger_result, 1)\n",
    );
    // A lie: the tag names game_start, the expected output never mentions it.
    golden(&case, "start_lie", "mod coverage\n\n// covers: game_hook.game_start\n", "module_scripts");

    let core = empty_dir(&dir, "core-golden");
    let core_arg = core.display().to_string();
    let hooks = hooks_toml(&dir, &["game_start", "game_get_troop_wage"]);
    let hooks_arg = hooks.display().to_string();
    let gold = empty_gold(&dir);
    let (ok, out) = coverage(&["--json", "--all", "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &hooks_arg]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    assert_eq!(json["game_hooks"]["filled"], 1, "{json}");
    assert_eq!(json["game_hooks"]["total"], 2, "the total is the hooks.toml handed over: {json}");
    let unproven = json["tags_without_proof"].as_array().expect("tags_without_proof");
    assert_eq!(unproven.len(), 1, "{json}");
    assert_eq!(unproven[0]["test"], "start_lie");
    assert_eq!(unproven[0]["cell"], "game_hook.game_start");

    let empty: Vec<&str> = json["empty"].as_array().expect("empty").iter().filter_map(|cell| cell.as_str()).collect();
    assert!(empty.contains(&"game_hook.game_start"), "{json}");
    assert!(!empty.contains(&"game_hook.game_get_troop_wage"), "{json}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_gold_entry_that_is_no_inventory_cell_is_listed_without_proof() {
    let dir = scratch("gold-typo");
    let case = dir.join("golden");
    golden(&case, "good_menu", "mod coverage\n\n// covers: menus.new\nnew menu start2 {\n    text \"@Hi\"\n}\n", "module_game_menus");

    // One real cell proved in game, one typo that is no cell of the inventory at all: the
    // typo can never count, so it must be named instead of vanishing silently.
    let gold = gold_list(&dir, &["menus.new", "menu.new"]);
    let core = empty_dir(&dir, "core-golden");
    let core_arg = core.display().to_string();
    let hooks = hooks_toml(&dir, &["game_start"]);
    let hooks_arg = hooks.display().to_string();
    let (ok, out) = coverage(&["--json", "--golden", &case.display().to_string(), "--gold", &gold.display().to_string(), "--core-golden", &core_arg, "--hooks", &hooks_arg]);
    assert!(ok, "coverage must succeed:\n{out}");
    let json: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");

    assert_eq!(json["tables"]["gold"], 1, "only menus.new counts: {json}");
    assert_eq!(json["gold_cells"], serde_json::json!(["menus.new"]), "{json}");
    let unproven = json["tags_without_proof"].as_array().expect("tags_without_proof");
    let typo = unproven
        .iter()
        .find(|item| item["cell"] == "menu.new")
        .unwrap_or_else(|| panic!("the gold typo menu.new must be listed without proof: {json}"));
    assert!(
        typo["reason"].as_str().expect("reason").contains("not a cell of the atlas inventory"),
        "{json}"
    );

    std::fs::remove_dir_all(&dir).ok();
}
