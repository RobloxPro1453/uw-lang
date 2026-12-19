//! Kit-run cache safety on a tiny fake kit. The fake kit's steps are Python 2.7 scripts (the kit
//! runner's contract is `python -B -E -s <step>`), so the tests skip when Python 2.7 is missing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier};

use uw_kitrun::*;

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "uw_kitrun_cache_{tag}_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

const FAKE_INIT: &str = r#"
import os
out = os.path.join(os.getcwd(), "out")
if not os.path.isdir(out):
    os.makedirs(out)
f = open(os.path.join(out, "variables.txt"), "w")
if os.path.exists("variables.txt"):
    f.write(open("variables.txt", "r").read())
f.close()
open(os.path.join(os.path.dirname(os.getcwd()), "runs.log"), "a").write("init\n")
"#;

const FAKE_A: &str = r#"
import os
out = os.path.join(os.getcwd(), "out")
open("ID_x.py", "w").write("x_one = 42\n")
if os.path.exists("obsolete.txt"):
    os.remove("obsolete.txt")
open(os.path.join(out, "module_x.txt"), "w").write(open("module_x.py").read())
if os.path.exists("ov.txt"):
    open(os.path.join(out, "ov.txt"), "w").write(open("ov.txt").read())
open(os.path.join(os.path.dirname(os.getcwd()), "runs.log"), "a").write("a\n")
"#;

const FAKE_B: &str = r#"
import os
out = os.path.join(os.getcwd(), "out")
vars = open(os.path.join(out, "variables.txt")).read()
qs = "none"
qpath = os.path.join(out, "quick_strings.txt")
if os.path.exists(qpath):
    qs = open(qpath, "r").read()
text = "vars=" + vars.replace("\n", ",") + ";qs=" + qs.replace("\n", ",")
open(os.path.join(out, "scripts.txt"), "w").write(text)
open(os.path.join(os.path.dirname(os.getcwd()), "runs.log"), "a").write("b\n")
"#;

fn fake_kit(root: &Path) -> PathBuf {
    let kit = root.join("kit");
    write(
        &kit.join("build_module.bat"),
        "@echo off\r\npython.exe process_init.py\r\npython.exe process_a.py\r\npython.exe process_b.py\r\n",
    );
    write(&kit.join("module_x.py"), "x = [1]\n");
    write(&kit.join("ID_x.py"), "x_one = 0\n");
    write(&kit.join("module_info.py"), "export_dir = \"C:/somewhere/\"\n");
    write(&kit.join("variables.txt"), "v1\nv2\n");
    write(&kit.join("obsolete.txt"), "remove me\n");
    write(&kit.join("sub/data.txt"), "d\n");
    write(&kit.join("process_init.py"), FAKE_INIT);
    write(&kit.join("process_a.py"), FAKE_A);
    write(&kit.join("process_b.py"), FAKE_B);
    kit
}

fn fake_opts(root: &Path) -> StageOptions {
    let kit = fake_kit(root);
    let overlay = root.join("overlay");
    write(&overlay.join("module_x.py"), "x = [2]\n");
    write(&overlay.join("ov.txt"), "ov1\n");
    StageOptions {
        kit,
        staging: root.join("staging"),
        no_ids: false,
        overlay: Some(overlay),
        kept: Kept::default(),
    }
}

fn cache_opts(dir: &Path) -> CacheOptions {
    CacheOptions { enabled: true, dir: Some(dir.to_path_buf()) }
}

fn python_or_skip() -> Option<PathBuf> {
    let python = python27();
    if !python.is_file() {
        eprintln!("skipped: Python 2.7 missing at {}", python.display());
        return None;
    }
    Some(python)
}

fn run_log_lines(root: &Path) -> usize {
    fs::read_to_string(root.join("runs.log")).map(|t| t.lines().count()).unwrap_or(0)
}

/// Every file in `dir` (except `report.json`), keyed by `/`-separated relative path.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let rel = format!("{rel}{name}");
            if entry.file_type().unwrap().is_dir() {
                walk(&path, &format!("{rel}/"), out);
            } else if rel != "report.json" {
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

/// The cache entry directories (not temp/trash folders).
fn entry_dirs(cache: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(cache)
        .map(|it| it.map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.retain(|p| {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit())
    });
    dirs.sort();
    dirs
}

fn leftover_work_dirs(cache: &Path) -> Vec<String> {
    fs::read_dir(cache)
        .map(|it| {
            it.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with(".tmp-") || n.starts_with(".trash-"))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn cache_hit_restores_identical_staging_and_outputs_without_running_steps() {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new("hit");
    let o = fake_opts(&t.0);
    let cache_dir = t.0.join("cache");

    let full = build_with_cache(&o, &python, &cache_opts(&cache_dir)).unwrap();
    assert_eq!(run_log_lines(&t.0), 3, "first run executes every step");
    assert!(full.failed_steps.is_empty());
    assert_eq!(full.outputs.len(), 4);
    let full_tree = tree(&o.staging);
    assert_eq!(entry_dirs(&cache_dir).len(), 1);
    assert!(leftover_work_dirs(&cache_dir).is_empty());

    let hit = build_with_cache(&o, &python, &cache_opts(&cache_dir)).unwrap();
    assert_eq!(run_log_lines(&t.0), 3, "cache hit must not run any Python step");
    assert_eq!(hit.outputs, full.outputs);
    assert_eq!(hit.kit_hash, full.kit_hash);
    assert_eq!(hit.failed_steps, full.failed_steps);
    assert!(hit.steps.iter().all(|s| s.seconds == 0.0));
    assert_eq!(hit.steps.iter().map(|s| &s.step).collect::<Vec<_>>(), full.steps.iter().map(|s| &s.step).collect::<Vec<_>>());
    assert_eq!(tree(&o.staging), full_tree, "cached staging must match the full build byte for byte");
    assert!(o.staging.join("report.json").is_file());
    let on_disk: Report = serde_json::from_str(&fs::read_to_string(o.staging.join("report.json")).unwrap()).unwrap();
    assert_eq!(on_disk.outputs, full.outputs);

    // Disabling the cache always runs the full path and produces the same bytes.
    let uncached = build_with_cache(&o, &python, &CacheOptions { enabled: false, dir: Some(cache_dir.clone()) }).unwrap();
    assert_eq!(run_log_lines(&t.0), 6);
    assert_eq!(uncached.outputs, full.outputs);
    assert_eq!(tree(&o.staging), full_tree);
    assert_eq!(entry_dirs(&cache_dir).len(), 1);
}

#[test]
fn changed_inputs_miss_the_cache_and_rebuild() {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new("miss");
    let mut o = fake_opts(&t.0);
    let cache_dir = t.0.join("cache");
    let cache = cache_opts(&cache_dir);

    let first = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 3);
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 3, "unchanged inputs hit");

    // Overlay content changes: miss, new output reflects it, then hit.
    write(&t.0.join("overlay/ov.txt"), "ov2\n");
    let second = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 6);
    assert_ne!(second.outputs, first.outputs);
    assert_eq!(fs::read_to_string(o.staging.join("out/ov.txt")).unwrap().replace("\r\n", "\n"), "ov2\n");
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 6);

    // Kept variables change: miss.
    o.kept.variables = Some("v1\nkept_v\n".into());
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 9);
    assert_eq!(fs::read_to_string(o.staging.join("out/variables.txt")).unwrap().replace("\r\n", "\n"), "v1\nkept_v\nv2\n");
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 9);

    // Kept quick strings change: miss.
    o.kept.quick_strings = Some("1\nqstr_Probe Probe\n".into());
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 12);
    assert!(fs::read_to_string(o.staging.join("out/scripts.txt")).unwrap().contains("qstr_Probe"));
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 12);

    // Kit content changes: miss even when the overlay file masks module_x.py.
    write(&o.kit.join("module_x.py"), "x = [9]\n");
    let mut changed_kit = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 15);
    assert_ne!(changed_kit.kit_hash, first.kit_hash);
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 15);

    // Dropping the overlay changes the inputs and the module_x output.
    changed_kit.overlay = None;
    o.overlay = None;
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 18);
    assert_eq!(fs::read_to_string(o.staging.join("out/module_x.txt")).unwrap().replace("\r\n", "\n"), "x = [9]\n");
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 18);

    // Another staging path needs its own staging copy and misses.
    let mut other = o.clone();
    other.staging = t.0.join("staging_other");
    build_with_cache(&other, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 21);
    assert_eq!(fs::read_to_string(other.staging.join("out/module_x.txt")).unwrap().replace("\r\n", "\n"), "x = [9]\n");
    build_with_cache(&other, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 21);
}

fn corrupt_case(tag: &str, mutate: impl FnOnce(&Path)) {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new(tag);
    let o = fake_opts(&t.0);
    let cache_dir = t.0.join("cache");
    let cache = cache_opts(&cache_dir);

    let full = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 3);
    let full_tree = tree(&o.staging);
    let entries = entry_dirs(&cache_dir);
    assert_eq!(entries.len(), 1);
    mutate(&entries[0]);

    let recovered = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 6, "{tag}: a corrupt cache entry must fall back to a full build");
    assert_eq!(recovered.outputs, full.outputs, "{tag}");
    assert_eq!(tree(&o.staging), full_tree, "{tag}");

    let again = build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 6, "{tag}: the fallback build must replace the cache entry");
    assert_eq!(again.outputs, full.outputs);
    assert_eq!(entry_dirs(&cache_dir).len(), 1);
    assert!(leftover_work_dirs(&cache_dir).is_empty());
}

#[test]
fn corrupt_or_incomplete_cache_falls_back_to_full_build() {
    corrupt_case("missing_file", |entry| {
        fs::remove_file(entry.join("delta/out/scripts.txt")).unwrap();
    });
    corrupt_case("corrupt_bytes", |entry| {
        let p = entry.join("delta/out/scripts.txt");
        let mut bytes = fs::read(&p).unwrap();
        bytes[0] ^= 0xff;
        fs::write(&p, bytes).unwrap();
    });
    corrupt_case("missing_manifest", |entry| {
        fs::remove_file(entry.join("manifest.json")).unwrap();
    });
    corrupt_case("bad_json", |entry| {
        fs::write(entry.join("manifest.json"), "{not json").unwrap();
    });
    corrupt_case("wrong_format", |entry| {
        let p = entry.join("manifest.json");
        let mut v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        v["format"] = 999.into();
        fs::write(&p, serde_json::to_string(&v).unwrap()).unwrap();
    });
    corrupt_case("wrong_output_hash", |entry| {
        let p = entry.join("manifest.json");
        let mut v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        v["report"]["outputs"]["scripts.txt"]["sha256"] = "0".repeat(64).into();
        fs::write(&p, serde_json::to_string(&v).unwrap()).unwrap();
    });
    corrupt_case("unsafe_path", |entry| {
        let p = entry.join("manifest.json");
        let mut v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        v["files"][0]["path"] = "../escaped.txt".into();
        fs::write(&p, serde_json::to_string(&v).unwrap()).unwrap();
        assert!(!entry.parent().unwrap().join("escaped.txt").exists());
    });
}

#[test]
fn no_cache_never_creates_a_cache_entry() {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new("nocache");
    let o = fake_opts(&t.0);
    let cache_dir = t.0.join("cache");
    let no_cache = CacheOptions { enabled: false, dir: Some(cache_dir.clone()) };
    let report = build_with_cache(&o, &python, &no_cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 3);
    build_with_cache(&o, &python, &no_cache).unwrap();
    assert_eq!(run_log_lines(&t.0), 6);
    assert!(!cache_dir.exists(), "disabled cache must not write anything");
    assert!(!report.outputs.is_empty());
}

#[test]
fn cache_folder_inside_kit_or_staging_is_refused() {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new("overlap");
    let o = fake_opts(&t.0);
    let kit_before = tree(&o.kit);

    // A cache folder inside the kit would write to the kit: refused, kit untouched.
    let in_kit = CacheOptions { enabled: true, dir: Some(o.kit.join("cache")) };
    build_with_cache(&o, &python, &in_kit).unwrap();
    assert!(!o.kit.join("cache").exists());
    assert_eq!(tree(&o.kit), kit_before);
    assert_eq!(run_log_lines(&t.0), 3);
    build_with_cache(&o, &python, &in_kit).unwrap();
    assert_eq!(run_log_lines(&t.0), 6, "an overlapping cache folder stays disabled");

    // A cache folder that contains the staging folder is refused as well.
    let around_staging = CacheOptions { enabled: true, dir: Some(t.0.clone()) };
    build_with_cache(&o, &python, &around_staging).unwrap();
    assert_eq!(run_log_lines(&t.0), 9);
    assert!(entry_dirs(&t.0).is_empty());
}

#[test]
fn cache_prunes_old_entries_to_the_limit() {
    let Some(python) = python_or_skip() else { return };
    let t = Temp::new("prune");
    let o = fake_opts(&t.0);
    let cache_dir = t.0.join("cache");
    let cache = cache_opts(&cache_dir);
    for i in 0..6 {
        write(&t.0.join("overlay/ov.txt"), &format!("v{i}\n"));
        build_with_cache(&o, &python, &cache).unwrap();
    }
    assert_eq!(entry_dirs(&cache_dir).len(), 4);
    assert!(leftover_work_dirs(&cache_dir).is_empty());
    let runs = run_log_lines(&t.0);
    build_with_cache(&o, &python, &cache).unwrap();
    assert_eq!(run_log_lines(&t.0), runs, "the newest entry is kept and hits");
    assert_eq!(
        fs::read_to_string(o.staging.join("out/ov.txt")).unwrap().replace("\r\n", "\n"),
        "v5\n"
    );
}

#[test]
fn concurrent_builds_sharing_a_cache_dir_are_safe() {
    let Some(python) = python_or_skip() else { return };
    let shared = Temp::new("concurrent");
    let cache_dir = shared.0.join("cache");
    let barrier = Arc::new(Barrier::new(3));
    let mut handles = Vec::new();
    for i in 0..3 {
        let cache_dir = cache_dir.clone();
        let python = python.clone();
        let barrier = barrier.clone();
        handles.push(std::thread::spawn(move || {
            let t = Temp::new(&format!("conc{i}"));
            let o = fake_opts(&t.0);
            write(&t.0.join("overlay/ov.txt"), &format!("concurrent-{i}\n"));
            let cache = cache_opts(&cache_dir);
            barrier.wait();
            let first = build_with_cache(&o, &python, &cache).unwrap();
            let tree_after_full = tree(&o.staging);
            let hit = build_with_cache(&o, &python, &cache).unwrap();
            assert_eq!(hit.outputs, first.outputs);
            assert_eq!(tree(&o.staging), tree_after_full);
            assert_eq!(run_log_lines(&t.0), 3);
            assert_eq!(fs::read_to_string(o.staging.join("out/ov.txt")).unwrap().replace("\r\n", "\n"), format!("concurrent-{i}\n"));
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(entry_dirs(&cache_dir).len(), 3);
    assert!(leftover_work_dirs(&cache_dir).is_empty(), "atomic temp folders must be cleaned up: {:?}", leftover_work_dirs(&cache_dir));
}
