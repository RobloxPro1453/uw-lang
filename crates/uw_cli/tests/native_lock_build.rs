//! E8: `uw build` of a core project that overrides and wraps kit scripts writes `native.lock` with the kit's own
//! fingerprints, a second build with the same kit holds, and a locked fingerprint the kit no longer gives stops the
//! build (nothing installed) with the `--relock` line; `--relock` accepts it.
//!
//! Builds a copy of `examples/probes/override_probe` (never the example itself). Needs the real kit, the atlas and
//! Python 2.7 (like `kit_identity.rs`: found in the checkout or a parent folder, or `UW_KIT_DIR`, `UW_ATLAS`,
//! `UW_PYTHON`); without them it says so and passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().unwrap();
    match root.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

fn find_up(rel: &str) -> Option<PathBuf> {
    repo().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn build(copy: &Path, home: &Path, tools: &(PathBuf, PathBuf, PathBuf), extra: &[&str]) -> (bool, String) {
    let (kit, atlas, python) = tools;
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(copy)
        .args(["--no-install", "--kit"])
        .arg(kit)
        .arg("--atlas")
        .arg(atlas)
        .arg("--python")
        .arg(python)
        .args(extra)
        .current_dir(repo())
        .env("UW_HOME", home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw build");
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[test]
#[ignore = "heavy: 8 full kit builds in one test (~4 min); run with -- --ignored"]
fn native_lock_is_written_held_and_guards_kit_changes() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("native_lock_build: skipped (kit, atlas or Python 2.7 missing)");
        return;
    };
    let tools = (kit, atlas, python);
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-lock-build");
    let _ = fs::remove_dir_all(&root);
    let copy = root.join("override_probe");
    fs::create_dir_all(&copy).unwrap();
    let example = repo().join("examples").join("probes").join("override_probe");
    for entry in fs::read_dir(&example).unwrap().flatten() {
        fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
    }
    let _ = fs::remove_file(copy.join("native.lock"));
    // E8k: a whole-record override, replaced menu enter block, menu option override, and dialog line override
    // are all locked (in the copy only)
    let mut main = fs::read_to_string(copy.join("main.uw")).unwrap();
    main.push_str(
        "\noverride troop.swadian_recruit { level 22 }\n\
         \noverride menu.camp {\n    display.message(\"UW override: camp opens\")\n}\n\
         \noverride menu.camp.camp_action \"UW Camp Action\" {\n    display.message(\"UW camp action\")\n}\n\
         \noverride dialog.start[1] \"UW greeting\" {\n    display.message(\"UW dialog\")\n}\n",
    );
    fs::write(copy.join("main.uw"), main).unwrap();
    let home = root.join("home");

    let (ok, out) = build(&copy, &home, &tools, &[]);
    assert!(ok, "{out}");
    assert!(out.contains("wrote     native.lock"), "{out}");
    let lock = fs::read_to_string(copy.join("native.lock")).unwrap();
    let line = lock
        .lines()
        .find(|l| l.starts_with("game_get_troop_wage = \""))
        .unwrap_or_else(|| panic!("the overridden script is locked:\n{lock}"))
        .to_owned();

    // a kit that gives another fingerprint than the locked one: the lock holds a made-up one
    let fake = "game_get_troop_wage = \"0000000000000000000000000000000000000000\"";
    fs::write(copy.join("native.lock"), lock.replace(&line, fake)).unwrap();
    let (ok, out) = build(&copy, &home, &tools, &[]);
    assert!(!ok, "{out}");
    assert!(out.contains("--relock scripts.game_get_troop_wage"), "{out}");
    assert!(fs::read_to_string(copy.join("native.lock")).unwrap().contains(fake), "a stopped build keeps the lock");

    let (ok, out) = build(&copy, &home, &tools, &["--relock", "scripts.game_get_troop_wage"]);
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(copy.join("native.lock")).unwrap(), lock, "relock takes the kit's fingerprint back");

    // the overridden record and the menu whose enter block is replaced are locked by the kit's own fingerprint
    let section = |name: &str| -> Vec<String> {
        let rest = lock.split(&format!("[{name}]\n")).nth(1).unwrap_or("");
        rest.lines().take_while(|l| !l.starts_with('[')).map(str::to_owned).collect()
    };
    let troop = section("troops")
        .into_iter()
        .find(|l| l.starts_with("swadian_recruit = \""))
        .unwrap_or_else(|| panic!("the overridden troop is locked:\n{lock}"));
    assert!(section("menus").iter().any(|l| l.starts_with("camp = \"")), "the replaced menu is locked:\n{lock}");
    let fake = "swadian_recruit = \"1111111111111111111111111111111111111111\"";
    fs::write(copy.join("native.lock"), lock.replace(&troop, fake)).unwrap();
    let (ok, out) = build(&copy, &home, &tools, &[]);
    assert!(!ok, "{out}");
    assert!(out.contains("--relock troops.swadian_recruit"), "{out}");
    assert!(fs::read_to_string(copy.join("native.lock")).unwrap().contains(fake), "a stopped build keeps the lock");
    let (ok, out) = build(&copy, &home, &tools, &["--relock", "troops.swadian_recruit"]);
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(copy.join("native.lock")).unwrap(), lock, "relock takes the record's fingerprint back");

    // E8k remaining: menu option and dialog line are locked and guard kit changes with --relock
    let opt_line = section("menus")
        .into_iter()
        .find(|l| l.starts_with("\"camp.camp_action\" = \""))
        .unwrap_or_else(|| panic!("the overridden menu option is locked:\n{lock}"));
    let dlg_line = section("dialogs")
        .into_iter()
        .find(|l| l.starts_with("\"start[1]\" = \""))
        .unwrap_or_else(|| panic!("the overridden dialog line is locked:\n{lock}"));
    let fake_opt = "\"camp.camp_action\" = \"2222222222222222222222222222222222222222\"";
    let fake_dlg = "\"start[1]\" = \"3333333333333333333333333333333333333333\"";
    fs::write(copy.join("native.lock"), lock.replace(&opt_line, fake_opt).replace(&dlg_line, fake_dlg)).unwrap();
    let (ok, out) = build(&copy, &home, &tools, &[]);
    assert!(!ok, "{out}");
    assert!(out.contains("--relock menus.camp.camp_action"), "{out}");
    assert!(out.contains("--relock dialogs.start[1]"), "{out}");
    let (ok, out) = build(
        &copy,
        &home,
        &tools,
        &["--relock", "menus.camp.camp_action", "--relock", "dialogs.start[1]"],
    );
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(copy.join("native.lock")).unwrap(), lock, "relock restores option + dialog fingerprints");

    // E8k remaining: deleting native.lock after a build stops the build with a restore hint
    fs::remove_file(copy.join("native.lock")).unwrap();
    let (ok, out) = build(&copy, &home, &tools, &[]);
    assert!(!ok, "missing native.lock after previous build must fail:\n{out}");
    assert!(out.contains("native.lock is missing"), "{out}");
    assert!(!copy.join("native.lock").exists(), "failed build must not silently recreate native.lock");

    let _ = fs::remove_dir_all(&root);
}
