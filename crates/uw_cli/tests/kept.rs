//! What a project was last read as is kept (`src/kept.rs`). Whatever is kept, or broken, or out of date, a build
//! makes the very same files as one that keeps nothing.
//! It needs the game's atlas (`target/uw-staging/atlas.json`), which is never in the repository.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

type Files = BTreeMap<PathBuf, Vec<u8>>;

struct Mod {
    root: PathBuf,
    atlas: PathBuf,
}

impl Drop for Mod {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn files(dir: &Path) -> Files {
    fn walk(dir: &Path, top: &Path, out: &mut Files) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if !path.is_dir() {
                out.insert(path.strip_prefix(top).unwrap().to_owned(), std::fs::read(&path).unwrap());
            } else if entry.file_name() != "target" {
                walk(&path, top, out);
            }
        }
    }
    let mut out = Files::new();
    walk(dir, dir, &mut out);
    out
}

impl Mod {
    fn dir(&self) -> PathBuf {
        self.root.join("kept_mod")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut uw = Command::new(env!("CARGO_BIN_EXE_uw"));
        uw.args(args).current_dir(&self.root).env("UW_ATLAS", &self.atlas).env("UW_NO_SELF_UPDATE", "1").env("UW_PACE", "1").env_remove("UW_NO_CACHE");
        uw
    }

    /// Whether the kept records were taken, and what was said, times aside.
    fn run(&self, args: &[&str], cache: bool) -> (bool, String) {
        let mut uw = self.command(args);
        if !cache {
            uw.env("UW_NO_CACHE", "1");
        }
        let out = uw.output().expect("uw runs");
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{args:?}: {said}");
        let taken = said.contains("the records are as they were");
        (taken, said.lines().filter(|line| !line.starts_with("pace") && !line.starts_with("built ")).collect::<Vec<_>>().join("\n"))
    }

    fn build(&self, cache: bool) -> (bool, Files) {
        let (taken, _) = self.run(&["build", "kept_mod", "--no-install", "--save-break-ok"], cache);
        let made = files(&self.root.join("target/uw-build/kept_mod/staging/out"));
        assert!(made.len() > 25, "{}", made.len());
        (taken, made)
    }

    /// Reads anew, keeps it, takes it, and compares both with a build that keeps nothing.
    fn same(&self, what: &str) -> Files {
        let (_, first) = self.build(true);
        // the first build may have written the locks
        self.build(true);
        let (taken, second) = self.build(true);
        assert!(taken, "{what}: an unchanged project is not read again");
        let (taken, plain) = self.build(false);
        assert!(!taken);
        assert!(first == plain && second == plain, "{what}: the files differ");
        let check = |cache| self.run(&["check", "kept_mod"], cache);
        let ((taken, kept), (_, plain)) = (check(true), check(false));
        assert!(taken, "{what}: check takes what the build kept");
        assert_eq!(kept, plain, "{what}");
        // `uw play` has the folder as it was typed, the others have it whole
        assert!(self.run(&["play", "kept_mod", "--script", "none.play"], true).0, "{what}: play takes what the build kept");
        assert!(self.run(&["check", "kept_mod"], true).0, "{what}: and leaves it to the others");
        second
    }
}

#[test]
fn a_build_makes_the_same_files_whatever_is_kept() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let root = std::env::temp_dir().join(format!("uw-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let it = Mod { root, atlas: std::fs::canonicalize(atlas).unwrap() };
    it.run(&["new", "kept_mod"], true);
    let write = |file: &str, text: &str| std::fs::write(it.dir().join(file), text).unwrap();

    std::fs::write(it.root.join("none.play"), "").unwrap();
    // a record of its own; one taken away and one said in two files, of which something is said each time
    std::fs::remove_file(it.dir().join("factions/dark_knights.uw")).unwrap();
    write("one.uw", "extend troop Farmer;\nbegin\n  level := 3;\nend;\n");
    write("two.uw", "extend troop Farmer;\nbegin\n  level := 4;\nend;\n");
    write("mine.uw", "troop KeptGuard;\nbegin\n  name := 'Kept Guard';\n  pluralName := 'Kept Guards';\n  faction := Commoners;\nend;\n");
    let first = it.same("a new record");
    assert!(String::from_utf8_lossy(&first[Path::new("troops.txt")]).contains("Kept_Guard"));

    // checking changes nothing of the modder's
    let before = files(&it.dir());
    let said = it.run(&["check", "kept_mod"], true).1;
    assert!(said.contains("removed: ") && said.contains("two.uw: line 3: ") && said.contains("one.uw: line 3 too"), "{said}");
    assert!(before == files(&it.dir()));

    // broken, cut off, another's, empty
    let kept = it.dir().join("target/uw-cache/records.json");
    let whole = std::fs::read(&kept).unwrap();
    let mut wrong = whole.clone();
    let middle = wrong.len() / 2;
    wrong[middle] ^= 1;
    let mut foreign = whole.clone();
    foreign[0] = if foreign[0] == b'0' { b'1' } else { b'0' };
    for (what, bytes) in [("cut off", whole[..middle].to_vec()), ("wrong", wrong), ("another's", foreign), ("empty", Vec::new())] {
        std::fs::write(&kept, bytes).unwrap();
        let (taken, made) = it.build(true);
        assert!(!taken && made == first, "{what}");
        assert!(it.build(true).0, "{what}: it is kept again");
    }

    // two at once, on what both have to read anew
    std::fs::remove_file(&kept).unwrap();
    let running: Vec<_> = (0..3).map(|_| it.command(&["check", "kept_mod"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap()).collect();
    for mut one in running {
        assert!(one.wait().unwrap().success());
    }
    let (taken, made) = it.build(true);
    assert!(taken && made == first);
    let left: Vec<_> = std::fs::read_dir(kept.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert!(left.iter().all(|name| name.to_string_lossy().ends_with(".json")), "{left:?}");

    // changed: one of the modder's and one of the game's
    write("mine.uw", "troop KeptGuard;\nbegin\n  name := 'Other Guard';\n  pluralName := 'Kept Guards';\n  faction := Commoners;\nend;\n");
    let menus = std::fs::read_dir(it.dir().join("menus")).unwrap().flatten().map(|entry| entry.path());
    let (menu, text) = menus
        .filter(|path| path.is_file())
        .map(|path| (path.clone(), std::fs::read_to_string(path).unwrap()))
        .find(|(_, text)| text.contains("'Leave.'"))
        .expect("a menu one can leave");
    std::fs::write(&menu, text.replacen("'Leave.'", "'Kept leave.'", 1)).unwrap();
    let changed = it.same("two changed files");
    assert!(String::from_utf8_lossy(&changed[Path::new("troops.txt")]).contains("Other_Guard"));
    assert!(String::from_utf8_lossy(&changed[Path::new("menus.txt")]).contains("Kept_leave."));

    // renamed: the same game, but places are told by the new name
    std::fs::rename(it.dir().join("mine.uw"), it.dir().join("yours.uw")).unwrap();
    assert!(it.same("a renamed file") == changed);

    // taken away, and put back
    std::fs::write(&menu, text).unwrap();
    std::fs::remove_file(it.dir().join("yours.uw")).unwrap();
    let without = it.same("a removed file");
    assert!(!String::from_utf8_lossy(&without[Path::new("troops.txt")]).contains("Other_Guard"));
}
