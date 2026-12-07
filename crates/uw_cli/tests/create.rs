//! G2.1: `uw create <mod name>` starts a core-language mod (`main.uw` + `features/`), and `uw check` /
//! `uw build` classify every project folder identically (including mixed `uw.lock` + core `main.uw`).

use std::path::PathBuf;
use std::process::Command;

const KIT_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

const TINY_LOCK_ATLAS: &str = r#"{
  "schema": 1, "kit_hash": "g21", "ops": [], "hooks": [], "ranges": [],
  "constants": [],
  "tables": {
    "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
      "entries": []}
  }
}"#;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-create-g21-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let dir = dir.canonicalize().expect("canonical scratch");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

#[test]
fn uw_create_scaffolds_a_core_mod_that_accepts_var_and_import() {
    let root = scratch("scaffold");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["create", "my_mod"])
        .current_dir(&root)
        .output()
        .expect("uw create runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "uw create failed:\n{stdout}\n{stderr}");

    let mod_dir = root.join("my_mod");
    assert!(mod_dir.join("main.uw").is_file(), "main.uw created");
    assert!(mod_dir.join("features").is_dir(), "features/ created");
    assert!(!mod_dir.join("uw.lock").exists(), "a core mod must not create a whole-Native uw.lock");

    // Default starter passes `uw check`.
    let check0 = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&mod_dir)
        .args(["--atlas", KIT_ATLAS])
        .output()
        .expect("uw check runs");
    assert!(
        check0.status.success(),
        "default starter must pass uw check:\n{}\n{}",
        String::from_utf8_lossy(&check0.stdout),
        String::from_utf8_lossy(&check0.stderr)
    );

    // Adding `var` and `import` works cleanly in `uw check`.
    std::fs::write(
        mod_dir.join("features").join("trade.uw"),
        "var bonus = 10\nfn add() {\n    bonus += 5\n}\n",
    )
    .expect("trade.uw");
    std::fs::write(
        mod_dir.join("main.uw"),
        "import trade\nvar started = 0\non game.start {\n    started = 1\n    trade.add()\n}\n",
    )
    .expect("main.uw");
    let check1 = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&mod_dir)
        .args(["--atlas", KIT_ATLAS])
        .output()
        .expect("uw check runs");
    assert!(
        check1.status.success(),
        "core mod with var + import must pass uw check:\n{}\n{}",
        String::from_utf8_lossy(&check1.stdout),
        String::from_utf8_lossy(&check1.stderr)
    );

    // Calling `uw create my_mod` again must fail without overwriting main.uw.
    let again = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["create", "my_mod"])
        .current_dir(&root)
        .output()
        .expect("uw create runs");
    assert!(!again.status.success(), "existing folder must be refused");
    assert!(
        std::fs::read_to_string(mod_dir.join("main.uw")).unwrap().contains("import trade"),
        "existing main.uw must stay intact"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mixed_uw_lock_and_core_main_uw_fails_identically_in_check_and_build() {
    let root = scratch("mixed");
    std::fs::write(root.join("uw.lock"), "schema = 1\nkit_hash = \"g21\"\n").expect("uw.lock");
    std::fs::write(root.join("main.uw"), "var gold_bonus = 50\nfn f() {\n    gold_bonus += 1\n}\n").expect("main.uw");

    let check = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&root)
        .args(["--atlas", KIT_ATLAS])
        .output()
        .expect("uw check runs");
    assert!(
        !check.status.success(),
        "uw check must reject a mixed uw.lock + core main.uw folder:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let check_err = String::from_utf8_lossy(&check.stderr).into_owned();

    let check_json = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&root)
        .args(["--json", "--atlas", KIT_ATLAS])
        .output()
        .expect("uw check --json runs");
    assert!(!check_json.status.success(), "uw check --json must fail on mixed folder");
    let json_out = String::from_utf8_lossy(&check_json.stdout);
    let first: serde_json::Value =
        serde_json::from_str(json_out.lines().next().expect("json error line")).expect("valid json");
    assert!(first["message"].as_str().unwrap_or("").contains("uw.lock"), "{first}");

    let build = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&root)
        .args(["--no-install", "--atlas", KIT_ATLAS])
        .output()
        .expect("uw build runs");
    assert!(!build.status.success(), "uw build must reject a mixed uw.lock + core main.uw folder");
    let build_err = String::from_utf8_lossy(&build.stderr).into_owned();

    assert_eq!(check_err, build_err, "uw check and uw build must give the exact same error");
    assert!(check_err.contains("uw.lock") && check_err.contains("uw create"), "{check_err}");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn core_keywords_in_a_uw_lock_folder_tell_the_modder_to_use_uw_create() {
    let root = scratch("lock-core-file");
    let atlas = root.join("atlas.json");
    std::fs::write(&atlas, TINY_LOCK_ATLAS).expect("atlas.json");
    let proj = root.join("exported");
    std::fs::create_dir_all(&proj).expect("proj");
    std::fs::write(proj.join("uw.lock"), "schema = 1\nkit_hash = \"g21\"\n").expect("uw.lock");
    std::fs::write(proj.join("trade.uw"), "var profit = 100\n").expect("trade.uw");

    let check = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("check")
        .arg(&proj)
        .args(["--atlas", atlas.to_str().unwrap()])
        .output()
        .expect("uw check runs");
    assert!(!check.status.success());
    let check_err = String::from_utf8_lossy(&check.stderr);
    assert!(
        check_err.contains("uw create") && check_err.contains("uw.lock"),
        "uw check must tell the user what to do:\n{check_err}"
    );

    let build = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&proj)
        .args(["--no-install", "--atlas", atlas.to_str().unwrap()])
        .output()
        .expect("uw build runs");
    assert!(!build.status.success());
    let build_err = String::from_utf8_lossy(&build.stderr);
    assert!(
        build_err.contains("uw create") && build_err.contains("uw.lock"),
        "uw build must tell the user what to do:\n{build_err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
