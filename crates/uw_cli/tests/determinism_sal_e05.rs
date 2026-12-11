//! SAL-E05 (plan §8, M5) senior determinism gate: two real `uw build` runs of the same small
//! fixture, in two independent scratch roots, must produce byte-identical emitted files, and no
//! emitted file may leak an absolute path or a timestamp.
//!
//! This complements `tests/determinism.rs`, which re-runs the in-process lowering twice over an
//! existing example (and skips without a real atlas). Here the CLI binary itself runs twice with
//! different project folders and different `UW_HOME`s, so path-dependent or home-dependent output
//! cannot hide behind "same folder, same home" byte equality: the two roots differ as strings,
//! so any leaked root makes both the byte comparison and the explicit path scan fail.
//!
//! Two levels, mirroring the existing suites:
//! - `two_generated_builds_are_byte_identical_and_leak_no_paths_or_timestamps` runs everywhere:
//!   the fixture atlas plus an explicit stub kit and a deliberately missing Python 2.7 stop each
//!   build deterministically right after the `generated` stage (the pattern
//!   `tests/build_json.rs` uses for a clean mod). The emitted overlay under
//!   `<UW_HOME>/build/<mod>/overlay` is the output under test; the kit compilation step itself
//!   is covered by the full level below and by `kit_identity.rs`.
//! - `two_full_kit_builds_are_byte_identical_and_leak_no_paths_or_timestamps` needs the real kit,
//!   atlas and Python 2.7 (found like `build_json.rs`'s alex-copy test: `UW_KIT_DIR`/`UW_ATLAS`/
//!   `UW_PYTHON`, else the checkout or a parent folder). Without them it says so and passes.
//!   It compares the kit's staging `out` trees of two `--no-install` builds.
//!
//! On failure the assertion names the file and the first differing byte (with context), which is
//! the evidence a follow-up lane needs; this lane adds no production change.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
const MOD_NAME: &str = "sal_det";

/// The fixture project: two files in sorted order, native operations only (all present in the
/// fixture atlas), one menu override and one `game.start` hook, so emission produces the menus
/// wrapper, the scripts wrapper and `uw_runtime.py`. File names appear in `# <file>:<line>`
/// origin comments, which must stay relative.
const FIXTURE_FILES: [(&str, &str); 2] = [
    (
        "a_menu.uw",
        "mod sal_det\n\n\
         override menu start_phase_2 {\n    \
         on enter {\n        \
         party_relocate_near_party(p_main_party, p_town_6, 3)\n        \
         change_screen_map()\n    \
         }\n}\n",
    ),
    (
        "b_script.uw",
        "on game.start {\n    \
         assign($g_x, reg0)\n    \
         troop_set_type(trp_player, tf_male)\n    \
         display_message(\"@SAL-E05 determinism\")\n}\n",
    ),
];

/// The native modules the fixture's patches touch (`uw_emit` copies `<module>.py` from the kit
/// into the overlay as `native_<module>.py`); the generated-stage test supplies stub copies.
const STUB_MODULES: [&str; 2] = ["module_game_menus", "module_scripts"];

/// A scratch root under the system temp dir (`first`/`second` differ as strings on purpose: a
/// leaked absolute root path then also breaks byte equality). Removed first if a crashed run
/// left it behind.
fn scratch(label: &str, which: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-sal-e05-{label}-{which}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    plain(dir.canonicalize().expect("canonical scratch folder"))
}

/// Windows canonical paths carry a `\\?\` long-path prefix; the plain form is what `uw build`
/// prints and what a leak would show.
fn plain(dir: PathBuf) -> PathBuf {
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(stripped) => PathBuf::from(stripped),
        None => dir,
    }
}

/// Writes the fixture project (and, for the generated-stage test, the stub kit) under `root`.
fn write_fixture(root: &Path, with_stub_kit: bool) -> (PathBuf, PathBuf) {
    let proj = root.join("proj");
    std::fs::create_dir_all(&proj).expect("project folder");
    for (name, text) in FIXTURE_FILES {
        std::fs::write(proj.join(name), text).expect("fixture file");
    }
    let kit = root.join("kit");
    if with_stub_kit {
        std::fs::create_dir_all(&kit).expect("stub kit folder");
        for module in STUB_MODULES {
            std::fs::write(kit.join(format!("{module}.py")), "# SAL-E05 stub native module\n")
                .expect("stub native module");
        }
    }
    (proj, kit)
}

struct BuildRun {
    code: Option<i32>,
    events: Vec<serde_json::Value>,
    stdout: String,
    stderr: String,
}

/// Runs `uw build <proj>` in an isolated home under `root` (no machine state can leak in) and
/// returns the raw exit code with the parsed NDJSON events and raw stdout/stderr.
fn run_build(root: &Path, proj: &Path, atlas: &Path, kit: &Path, python: &Path) -> BuildRun {
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("uw home");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(proj)
        .arg("--json")
        .arg("--no-install")
        .arg("--atlas")
        .arg(atlas)
        .arg("--kit")
        .arg(kit)
        .arg("--python")
        .arg(python)
        .current_dir(root)
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .env_remove("UW_KIT")
        .env_remove("UW_KIT_DIR")
        .env_remove("UW_ATLAS")
        .env_remove("UW_PYTHON")
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let events = stdout
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}\nstdout:\n{stdout}"))
        })
        .collect();
    BuildRun {
        code: out.status.code(),
        events,
        stdout,
        stderr: String::from_utf8(out.stderr).expect("utf-8 stderr"),
    }
}

fn event_names(run: &BuildRun) -> Vec<&str> {
    run.events.iter().map(|v| v["event"].as_str().expect("event field")).collect()
}

/// Every file under `dir` by POSIX-style relative path, bytes verbatim (no newline folding:
/// byte-identical means byte-identical).
fn collect_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    collect_into(dir, dir, &mut out);
    out
}

fn collect_into(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .collect();
    for path in entries {
        if path.is_dir() {
            collect_into(base, &path, out);
        } else {
            let rel = path
                .strip_prefix(base)
                .expect("walk stays under base")
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            out.insert(rel, bytes);
        }
    }
}

/// The two trees must hold the same relative paths with the same bytes. On a mismatch the
/// message names the file, both lengths and the first differing byte with context, so a
/// follow-up lane has evidence without re-running anything.
fn assert_trees_equal(first: &BTreeMap<String, Vec<u8>>, second: &BTreeMap<String, Vec<u8>>, label: &str) {
    let first_keys: Vec<&String> = first.keys().collect();
    let second_keys: Vec<&String> = second.keys().collect();
    assert_eq!(first_keys, second_keys, "{label}: emitted file sets differ\nfirst: {first_keys:?}\nsecond: {second_keys:?}");
    for (name, a) in first {
        let b = &second[name];
        if a == b {
            continue;
        }
        let at = a.iter().zip(b.iter()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let lo = at.saturating_sub(40);
        let ctx = |bytes: &[u8]| String::from_utf8_lossy(&bytes[lo..(lo + 120).min(bytes.len())]).into_owned();
        panic!(
            "{label}: {name} is not byte-identical ({} vs {} bytes, first difference at byte {at})\nfirst:  {:?}\nsecond: {:?}",
            a.len(),
            b.len(),
            ctx(a),
            ctx(b)
        );
    }
}

/// Both separator spellings of a path: a leak may use either, and on Windows the two roots
/// differ only after canonicalisation, so checking the plain form alone is not enough.
fn needle_variants(path: &Path) -> Vec<String> {
    let shown = path.display().to_string();
    let mut needles = vec![
        shown.clone(),
        shown.replace('\\', "/"),
        shown.replace('/', "\\"),
    ];
    needles.sort();
    needles.dedup();
    needles
}

/// The first timestamp-shaped substring of `text`, if any: an ISO date (`YYYY-MM-DD`, month and
/// day in range) or a clock time (`HH:MM:SS`, in range). Hand-rolled (no regex dependency);
/// range checks keep ordinary generated numbers (`1:2` slices, small ids) from matching.
fn find_timestamp(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    let num = |i: usize, len: usize| b[i..i + len].iter().fold(0usize, |n, c| n * 10 + (c - b'0') as usize);
    let context = |start: usize, len: usize| slice_around(text, start, len);
    let mut i = 0;
    while i + 8 <= b.len() {
        // YYYY-MM-DD
        if i + 10 <= b.len()
            && digit(i) && digit(i + 1) && digit(i + 2) && digit(i + 3)
            && b[i + 4] == b'-'
            && digit(i + 5) && digit(i + 6)
            && b[i + 7] == b'-'
            && digit(i + 8) && digit(i + 9)
            && (1..=12).contains(&num(i + 5, 2))
            && (1..=31).contains(&num(i + 8, 2))
        {
            return Some(context(i, 10));
        }
        // HH:MM:SS
        if digit(i) && digit(i + 1)
            && b[i + 2] == b':'
            && digit(i + 3) && digit(i + 4)
            && b[i + 5] == b':'
            && digit(i + 6) && digit(i + 7)
            && num(i, 2) < 24 && num(i + 3, 2) < 60 && num(i + 6, 2) < 60
        {
            return Some(context(i, 8));
        }
        i += 1;
    }
    None
}

/// About 20 chars of context around `text[start..start+len]`, kept on char boundaries.
fn slice_around(text: &str, start: usize, len: usize) -> String {
    let mut lo = start.saturating_sub(20);
    while lo > 0 && !text.is_char_boundary(lo) {
        lo -= 1;
    }
    let mut hi = (start + len + 20).min(text.len());
    while hi < text.len() && !text.is_char_boundary(hi) {
        hi += 1;
    }
    text[lo..hi].to_owned()
}

/// A Windows drive prefix (`C:\` or `C:/`, uppercase letter at a word boundary) anywhere in the
/// text. The boundary and case checks keep ordinary text such as `http://` from matching.
fn find_drive_prefix(text: &str) -> Option<String> {
    let b = text.as_bytes();
    for i in 0..b.len().saturating_sub(2) {
        let at_boundary = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        if at_boundary
            && b[i].is_ascii_uppercase()
            && b[i + 1] == b':'
            && (b[i + 2] == b'\\' || b[i + 2] == b'/')
        {
            return Some(slice_around(text, i, 2));
        }
    }
    None
}

/// Scans every emitted file for this build's own and the other build's absolute roots (and the
/// temp dir and this repository root) in either separator spelling, for any drive-prefixed
/// path, and for timestamp-shaped text. Stdout/stderr are deliberately not scanned: `--json`
/// reports the build folder in its `dir` fields by contract.
fn scan_tree(tree: &BTreeMap<String, Vec<u8>>, roots: &[PathBuf], label: &str) {
    let mut needles: Vec<String> = Vec::new();
    for root in roots {
        needles.extend(needle_variants(root));
    }
    needles.extend(needle_variants(&std::env::temp_dir()));
    needles.extend(needle_variants(&repo_root()));
    // A bare temp-dir needle would also match inside the roots above; keep only distinct,
    // non-empty needles, longest first so the reported leak is the most specific one.
    needles.retain(|n| n.len() > 1);
    needles.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    needles.dedup();

    for (name, bytes) in tree {
        let text = String::from_utf8_lossy(bytes);
        for needle in &needles {
            assert!(
                !text.contains(needle.as_str()),
                "{label}: {name} leaks the absolute path {needle:?}"
            );
        }
        if let Some(hit) = find_drive_prefix(&text) {
            panic!("{label}: {name} contains a drive-prefixed absolute path near {hit:?}");
        }
        if let Some(hit) = find_timestamp(&text) {
            panic!("{label}: {name} contains a timestamp near {hit:?}");
        }
    }
}

fn repo_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("the repository root");
    plain(root)
}

/// Replaces both scratch roots with one placeholder, for comparing the two builds' event
/// streams (whose `dir` fields legitimately differ by root).
fn normalized(text: &str, roots: &[PathBuf]) -> String {
    let mut out = text.to_owned();
    for root in roots {
        for needle in needle_variants(root) {
            out = out.replace(&needle, "<ROOT>");
            // Inside a JSON string every backslash of the path is escaped (`C:\\Users\\…`).
            out = out.replace(&needle.replace('\\', "\\\\"), "<ROOT>");
        }
    }
    out
}

/// The unconditional level: two CLI builds into two roots, stopping after `generated` (stub kit
/// supplies the native-module copies, a missing Python 2.7 stops the build). The overlays must
/// be byte-identical, carry no absolute path or timestamp, and the two event streams must match
/// once the roots are masked.
#[test]
fn two_generated_builds_are_byte_identical_and_leak_no_paths_or_timestamps() {
    let roots = [scratch("generated", "first"), scratch("generated", "second")];
    let mut runs = Vec::new();
    let mut trees = Vec::new();
    for root in &roots {
        let (proj, kit) = write_fixture(root, true);
        let missing_python = root.join("no-python.exe");
        let run = run_build(root, &proj, Path::new(FIXTURE_ATLAS), &kit, &missing_python);
        assert_eq!(
            event_names(&run),
            ["start", "checked", "generated", "error", "done"],
            "generated-stage build must stop at the missing Python 2.7:\n{}\n{}",
            run.stdout,
            run.stderr
        );
        assert_eq!(run.code, Some(1), "without Python 2.7 the build must stop:\n{}\n{}", run.stdout, run.stderr);
        let generated = run.events.iter().find(|v| v["event"] == "generated").expect("generated event");
        assert!(generated["files"].as_u64().expect("generated count") >= 3, "{generated}");

        let overlay = root.join("home").join("build").join(MOD_NAME).join("overlay");
        let tree = collect_tree(&overlay);
        assert!(!tree.is_empty(), "overlay must not be empty: {}", overlay.display());
        for expected in ["module_game_menus.py", "module_scripts.py", "uw_runtime.py"] {
            assert!(tree.contains_key(expected), "overlay is missing {expected}: {:?}", tree.keys().collect::<Vec<_>>());
        }
        let menus = String::from_utf8_lossy(&tree["module_game_menus.py"]);
        assert!(menus.contains("party_relocate_near_party"), "menus wrapper lost its op:\n{menus}");
        let scripts = String::from_utf8_lossy(&tree["module_scripts.py"]);
        assert!(scripts.contains("display_message"), "scripts wrapper lost its op:\n{scripts}");

        runs.push(run);
        trees.push(tree);
    }

    assert_trees_equal(&trees[0], &trees[1], "generated overlay");
    scan_tree(&trees[0], &roots, "generated overlay (first)");
    scan_tree(&trees[1], &roots, "generated overlay (second)");
    assert_eq!(
        normalized(&runs[0].stdout, &roots),
        normalized(&runs[1].stdout, &roots),
        "generated-stage event streams differ beyond their roots"
    );
    assert_eq!(
        normalized(&runs[0].stderr, &roots),
        normalized(&runs[1].stderr, &roots),
        "generated-stage stderr differs beyond their roots"
    );

    for root in &roots {
        std::fs::remove_dir_all(root).ok();
    }
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `rel` under the repository root or one of its parents (a worktree sits inside the checkout).
fn find_up(rel: &str) -> Option<PathBuf> {
    repo_root().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

/// The full level: two complete `--no-install` kit builds of the same fixture into two roots;
/// the staging `out` trees must be byte-identical and leak-free. Skips (with a note, following
/// `build_json.rs`) when the real kit, atlas or Python 2.7 is not on the machine.
#[test]
#[ignore = "heavy: two full kit builds byte-identity; run with -- --ignored"]
fn two_full_kit_builds_are_byte_identical_and_leak_no_paths_or_timestamps() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON")
        .or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe")))
        .filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("sal-e05 full builds skipped: kit, atlas or Python 2.7 missing");
        return;
    };

    let roots = [scratch("full", "first"), scratch("full", "second")];
    let mut trees = Vec::new();
    for root in &roots {
        let (proj, _) = write_fixture(root, false);
        let run = run_build(root, &proj, &atlas, &kit, &python);
        assert_eq!(run.code, Some(0), "the full fixture build must succeed:\n{}\n{}", run.stdout, run.stderr);
        assert_eq!(
            event_names(&run).last(),
            Some(&"done"),
            "full build must close with done:\n{}",
            run.stdout
        );
        let out = root.join("home").join("build").join(MOD_NAME).join("staging").join("out");
        let tree = collect_tree(&out);
        assert!(!tree.is_empty(), "staging out must not be empty: {}", out.display());
        assert!(tree.keys().any(|k| k.ends_with("scripts.txt")), "staging out lacks scripts.txt: {:?}", tree.keys().collect::<Vec<_>>());
        trees.push(tree);
    }

    assert_trees_equal(&trees[0], &trees[1], "full staging out");
    scan_tree(&trees[0], &roots, "full staging out (first)");
    scan_tree(&trees[1], &roots, "full staging out (second)");

    for root in &roots {
        std::fs::remove_dir_all(root).ok();
    }
}
