//! B2.5, C3.3, B1.3: text operations, class fields of every type and fields on an object that may be `none` go through
//! the real Module System 1.171 (Python 2.7). Skipped, with a line saying so, where the kit, its atlas or Python 2.7 is
//! missing (found like in `override_tables.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().unwrap();
    match root.to_str().and_then(|s| s.strip_prefix(r"\?\")) {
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

const MAIN: &str = r#"var title: text
var agent.hits = 0
var agent.post: pos
var last: agent
var n = 0

class Camp max 8 {
    nights = 0
    open = false
    owner: troop
    name: text
    place: pos
    stock: list[4]

    fn rest(self, by: number = 1) {
        self.nights += by
    }
}

fn texts() {
    let t = "a b"
    text.encode_url(t)
    if text.is_empty(t) {
        n = 1
    }
    title = t
    text.clear(t)
}

fn camps() {
    let c = Camp(nights = 2, owner = troop.player, name = "North")
    c.rest(by = 2)
    c.stock[3] = 5
    c.stock[n] += 1
    c.name = "South"
    n = count k in Camp where k.nights > 1
    c.free()
}

fn fields() {
    last = none
    last.hits += 1
    n = last.hits
    for a in agent {
        a.hits = 3
        a.post = a.position
    }
}

every 5 seconds {
    texts()
    camps()
    fields()
}
"#;

#[test]
#[ignore = "heavy: two full kit builds; run with -- --ignored"]
fn text_operations_class_fields_and_none_guards_build_with_the_real_kit() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("values_kit: skipped (kit, atlas or Python 2.7 missing)");
        return;
    };
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("values-kit");
    let _ = fs::remove_dir_all(&root);
    let mod_dir = root.join("values_mod");
    fs::create_dir_all(&mod_dir).unwrap();
    fs::write(mod_dir.join("main.uw"), MAIN).unwrap();
    for debug in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_uw"));
        command.arg("build").arg(&mod_dir).args(["--no-install", "--kit"]).arg(&kit);
        command.arg("--atlas").arg(&atlas).arg("--python").arg(&python);
        if debug {
            command.arg("--debug");
        }
        let out = command
            .current_dir(repo())
            .env("UW_HOME", root.join("home"))
            .env("UW_NO_AUTO_SETUP", "1")
            .output()
            .expect("run uw build");
        let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "build (debug: {debug}) failed:\n{text}");
    }
    let _ = fs::remove_dir_all(&root);
}
