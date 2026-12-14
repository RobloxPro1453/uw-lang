//! F11 (lane SAL-B09): `uw view --verify` recompiles every written view line over a corpus and
//! compares operation lists. Two layers:
//!
//! 1. Always runs: a tiny synthetic atlas with known written lines (`scene.town_6_center.jump(0)`,
//!    `troop.player.raise_attribute(ca.strength, 3)`, `screen.map()`), one operation the language
//!    cannot write yet (`assign` to a Native global — counted as left, never as verified), and one
//!    `try_begin/else_try/try_end` block that must render as `if/else` and recompile whole.
//! 2. Real corpus subset, when this checkout has one: the Native atlas compile
//!    (`target/uw-staging/atlas.json`, first 60 blocks) and the compiled Diplado `.txt` folder
//!    (`ornek-modlar/Diplado`, first 60 blocks). On a clean checkout without them the layer prints
//!    its skip reason and passes — the synthetic layer above still proves the mechanism; the full
//!    manual measurement is `uw view --verify` (add `--limit N` for a subset, `--txt <folder>` for
//!    a compiled mod folder).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run_view(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("view")
        .args(args)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw view");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The four counts of the report's `operations:` line, in order:
/// total, written, verified identical, mismatched.
fn operation_counts(out: &str) -> Option<[usize; 4]> {
    let line = out.lines().find(|line| line.starts_with("operations: "))?;
    let nums: Vec<usize> = line
        .split_whitespace()
        .filter_map(|token| token.trim_end_matches(',').parse::<usize>().ok())
        .collect();
    match nums.as_slice() {
        [total, written, verified, mismatched] => Some([*total, *written, *verified, *mismatched]),
        _ => None,
    }
}

/// The three counts of the report's `blocks:` line, in order:
/// examined, fully written, recompiled identical.
fn block_counts(out: &str) -> Option<[usize; 3]> {
    let line = out.lines().find(|line| line.starts_with("blocks: "))?;
    let nums: Vec<usize> = line
        .split_whitespace()
        .filter_map(|token| token.trim_end_matches(',').parse::<usize>().ok())
        .collect();
    match nums.as_slice() {
        [examined, full, verified] => Some([*examined, *full, *verified]),
        _ => None,
    }
}

fn op(name: &str, code: u64, lhs: bool, can_fail: bool) -> String {
    format!(
        r#"{{"name": "{name}", "code": {code}, "line": null, "signature": "", "lhs": {lhs}, "can_fail": {can_fail}, "global_lhs": {lhs}}}"#
    )
}

fn entry(index: usize, name: &str, id: &str, value: &str) -> String {
    format!(r#"{{"index": {index}, "name": "{name}", "id": "{id}", "dup": null, "line": null, "value": {value}}}"#)
}

fn table(name: &str, module: &str, var: &str, ref_tag: &str, entries: &[String]) -> String {
    format!(
        r#""{name}": {{"module": "{module}", "var": "{var}", "id_file": null, "id_prefix": null, "ref_tag": "{ref_tag}", "entries": [{}]}}"#,
        entries.join(", ")
    )
}

#[test]
fn verify_recompiles_written_lines_and_counts_the_left_ones() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("uw-view-verify");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // `neg`/`this_or_next` carry the flag bits core_op splits off a raw code (1073741824 | 31,
    // 2147483648 | 31 below).
    let ops = [
        op("neg", 2147483648, false, false),
        op("this_or_next", 1073741824, false, false),
        op("try_begin", 1, false, false),
        op("else_try", 2, false, false),
        op("try_end", 3, false, false),
        op("eq", 31, false, true),
        op("assign", 2133, true, false),
        op("jump_to_scene", 2060, false, false),
        op("change_screen_map", 2052, false, false),
        op("change_screen_mission", 2053, false, false),
        op("troop_raise_attribute", 1520, false, false),
    ]
    .join(", ");
    let tables = [
        table(
            "troops",
            "module_troops",
            "troops",
            "trp",
            &[entry(0, "player", "trp_player", "null")],
        ),
        table(
            "scenes",
            "module_scenes",
            "scenes",
            "scn",
            &[entry(0, "town_6_center", "scn_town_6_center", "null")],
        ),
        table(
            "parties",
            "module_parties",
            "parties",
            "p",
            &[
                entry(0, "main_party", "p_main_party", "null"),
                entry(1, "town_6", "p_town_6", "null"),
            ],
        ),
        table(
            "scripts",
            "module_scripts",
            "scripts",
            "script",
            &[
                entry(
                    0,
                    "game_start",
                    "script_game_start",
                    r#"["game_start", {"list": [[2060, "scn_town_6_center", 0], [1520, "trp_player", "ca_strength", 3], [2052], [2133, "$g_x", 1]]}]"#,
                ),
                entry(
                    1,
                    "if_block",
                    "script_if_block",
                    r#"["if_block", {"list": [1, [1073741855, ":town", "p_town_6"], [31, ":town", "p_main_party"], [2147483679, ":x", 0], [2052], 2, [2053], 3]}]"#,
                ),
            ],
        ),
    ]
    .join(",\n    ");
    let atlas_json = format!(
        "{{\n  \"schema\": 1,\n  \"kit_hash\": \"view-verify\",\n  \"ops\": [{ops}],\n  \
         \"hooks\": [\"game_start\"],\n  \"ranges\": [],\n  \"constants\": [{{\"name\": \"ca_strength\", \
         \"value\": 0, \"module\": \"module_constants.py\", \"line\": null}}],\n  \"tables\": {{\n    {tables}\n  }}\n}}"
    );
    let atlas_path = dir.join("atlas.json");
    fs::write(&atlas_path, atlas_json).unwrap();
    let atlas = atlas_path.to_str().unwrap();

    let (ok, out) = run_view(&["--verify", "--atlas", atlas]);
    assert!(out.contains("uw view --verify (F11)"), "{out}");
    let [total, written, verified, mismatched] =
        operation_counts(&out).unwrap_or_else(|| panic!("no operations line in:\n{out}"));
    let [examined, fully_written, blocks_verified] =
        block_counts(&out).unwrap_or_else(|| panic!("no blocks line in:\n{out}"));
    eprintln!("synthetic corpus: {out}");

    // Both script bodies are the whole corpus (scripts is the only block table here).
    assert_eq!(examined, 2, "{out}");
    // Accounted for: every written line either verified or mismatched — no silent skips.
    assert_eq!(written, verified + mismatched, "{out}");
    // The three known written statement lines verify; the `if` block's two screen ops are written
    // lines too, so at least those five statement lines are attempted and the first three pass.
    assert!(verified >= 3, "the known kit lines must recompile identical:\n{out}");
    assert!(out.contains("assign"), "the unwritable assign is named as left:\n{out}");
    assert!(total > written, "conditions and structural ops are counted in total:\n{out}");
    assert!(ok || mismatched > 0 || blocks_verified < fully_written, "{out}");
    assert_eq!(ok, mismatched == 0 && blocks_verified == fully_written, "{out}");
    assert!(fully_written >= 1, "the if/else block renders fully written:\n{out}");

    // Flag discipline: --verify takes no target; --txt/--limit belong to --verify.
    let (ok, out) = run_view(&["--verify", "menu.camp", "--atlas", atlas]);
    assert!(!ok, "{out}");
    assert!(out.contains("takes no target"), "{out}");
    let (ok, out) = run_view(&["--txt", "somewhere", "--atlas", atlas]);
    assert!(!ok, "{out}");
    assert!(out.contains("go with --verify"), "{out}");

    let _ = fs::remove_dir_all(&dir);
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("manifest dir has a repo root two levels up")
        .to_path_buf()
}

#[test]
#[ignore = "heavy: full-corpus verify (limit 5 alone measured 75s after the skip_std fix, 567s before); run with -- --ignored"]
fn verify_measures_a_real_native_corpus_subset() {
    let root = repo_root();
    let atlas_path = root.join("target/uw-staging/atlas.json");
    if !atlas_path.is_file() {
        eprintln!("skipped: no Native atlas at {} (run `uw build` or `uw setup` once)", atlas_path.display());
        return;
    }
    let atlas = atlas_path.to_str().unwrap();

    // Native corpus subset: the first 60 atlas blocks. The pass rate is measured, not blessed:
    // every written line is accounted as verified or mismatched, whatever the share is today.
    let (ok, out) = run_view(&["--verify", "--atlas", atlas, "--limit", "60"]);
    let [total, written, verified, mismatched] =
        operation_counts(&out).unwrap_or_else(|| panic!("no operations line in:\n{out}"));
    let [examined, fully_written, blocks_verified] =
        block_counts(&out).unwrap_or_else(|| panic!("no blocks line in:\n{out}"));
    eprintln!(
        "native atlas subset: {examined} blocks, {total} ops, {written} written, {verified} verified, \
         {mismatched} mismatched, {fully_written} fully written blocks, {blocks_verified} recompiled identical"
    );
    assert_eq!(examined, 60, "{out}");
    assert!(total > 0 && written > 0, "{out}");
    assert_eq!(written, verified + mismatched, "no written line is skipped silently:\n{out}");
    assert_eq!(ok, mismatched == 0 && blocks_verified == fully_written, "{out}");
    assert!(out.contains("left in the kit's form") || written == total, "{out}");

    // Real compiled .txt corpus subset (Diplado ships in this checkout's ornek-modlar).
    let txt_folder = root.join("ornek-modlar/Diplado");
    if !txt_folder.join("scripts.txt").is_file() {
        eprintln!("skipped: no compiled txt corpus at {}", txt_folder.display());
        return;
    }
    let (ok, out) = run_view(&["--verify", "--atlas", atlas, "--txt", txt_folder.to_str().unwrap(), "--limit", "60"]);
    let [total, written, verified, mismatched] =
        operation_counts(&out).unwrap_or_else(|| panic!("no operations line in:\n{out}"));
    let [examined, fully_written, blocks_verified] =
        block_counts(&out).unwrap_or_else(|| panic!("no blocks line in:\n{out}"));
    eprintln!(
        "Diplado txt subset: {examined} blocks, {total} ops, {written} written, {verified} verified, \
         {mismatched} mismatched, {fully_written} fully written blocks, {blocks_verified} recompiled identical"
    );
    assert_eq!(examined, 60, "{out}");
    assert!(total > 0 && written > 0, "{out}");
    assert_eq!(written, verified + mismatched, "no written line is skipped silently:\n{out}");
    assert_eq!(ok, mismatched == 0 && blocks_verified == fully_written, "{out}");
}
