//! The modder's way in: `uw new <mod>` writes all of Native, `uw new --check` names what was changed.
//! The test on the whole game runs where its atlas is (`target/uw-staging/atlas.json`); it is never in the repository.

use std::path::{Path, PathBuf};
use std::process::Command;

fn uw(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).output().expect("uw runs");
    (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("uw-native-project-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        Scratch(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn change(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert!(text.contains(from), "`{from}` is not in {}:\n{text}", file.display());
    std::fs::write(file, text.replacen(from, to, 1)).expect("write");
}

#[test]
fn the_whole_game_is_written_read_back_and_changed_in_place() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let atlas = atlas.to_str().expect("utf-8 path");
    let root = Scratch::new("whole");
    let dir = root.0.join("modum");
    let project = dir.to_str().expect("utf-8 path");

    // no flag needed: the mod's name is enough
    let (ok, text) = uw(&["new", project, "--atlas", atlas]);
    assert!(ok, "{text}");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(ok && text.contains(" 0 different"), "{text}");

    // one change, one added record, one removed line of talk
    change(&dir.join("menus/camp.uw"), "Resume travelling.", "Yola devam.");
    std::fs::remove_file(dir.join("dialogs/arena_intro_1.uw")).expect("remove");
    std::fs::write(
        dir.join("mine.uw"),
        "const wage = 12\n\nscript pay_guard(troop_no) {\n    troop_no.remove_gold(wage)\n    global.paid = 1\n}\n",
    )
    .expect("write");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(ok, "{text}");
    for line in ["changed  menu camp", "removed  dialog arena_intro_1 -> arena_intro_2", "added    script pay_guard", " 3 different"] {
        assert!(text.contains(line), "`{line}` is not in:\n{text}");
    }

    // a mistake is named with its file and line
    change(&dir.join("mine.uw"), "troop_no.remove_gold(wage)", "troop_no.remove_gold(wagee)");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(!ok, "{text}");
    assert!(text.contains("mine.uw: line 4") && text.contains("wagee"), "{text}");
}
