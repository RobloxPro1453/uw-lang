//! Every field of the game has a name, and a new record says only what is needed. Runs where the game's atlas is.

use std::path::{Path, PathBuf};
use std::process::Command;

fn uw(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).output().expect("uw runs");
    (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn atlas() -> Option<PathBuf> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    std::env::var_os("UW_ATLAS").map(PathBuf::from).into_iter().chain([here]).find(|path| path.is_file())
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "uw") {
            out.push(path);
        }
    }
}

#[test]
fn no_field_of_the_game_is_a_number() {
    let Some(atlas) = atlas() else { return eprintln!("skipped: no atlas of the game here") };
    let atlas = atlas.to_str().expect("path");
    let root = std::env::temp_dir().join(format!("uw-field-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let dir = root.join("modum");
    let mod_dir = dir.to_str().expect("path");
    let (ok, said) = uw(&["new", mod_dir, "--atlas", atlas]);
    assert!(ok, "{said}");
    let mut all = Vec::new();
    files(&dir, &mut all);
    let numbered: Vec<String> = all
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file).expect("read");
            let name = file.display().to_string();
            text.lines().filter(|line| line.trim_start().to_lowercase().starts_with("field_") && line.contains(" := ")).map(|line| format!("{name}: {line}")).take(1).collect::<Vec<_>>()
        })
        .collect();
    assert!(numbered.is_empty(), "{}", numbered.join("\n"));
    let sounds = std::fs::read_to_string(dir.join("sounds.uw")).expect("sounds");
    assert!(sounds.contains("sound Click;\nbegin\n  flags := [vol_3, sf_2d];\n  files := ['drum_3.ogg'];\nend;"), "{}", &sounds[..400]);
    let animations = std::fs::read_to_string(dir.join("animations.uw")).expect("animations");
    assert!(animations.contains("step := (duration: 3.0; resource: animHuman; first: 50; last: 52;"), "{}", &animations[..800]);
    assert!(std::fs::read_to_string(dir.join("skins.uw")).expect("skins").contains("\nskin Man;\nbegin\n  bodyMesh"));
    let unchanged = |what: &str| {
        let (ok, said) = uw(&["check", mod_dir, "--atlas", atlas]);
        assert!(ok, "{what}: {said}");
        said
    };
    unchanged("as it came");
    let (ok, said) = uw(&["new", "--check", mod_dir, "--atlas", atlas]);
    assert!(ok && said.contains(" 0 different"), "{said}");
    std::fs::create_dir_all(dir.join("mine")).expect("mine");
    let mine = dir.join("mine/new.uw");
    let new = |text: &str| std::fs::write(&mine, text).expect("write");
    new("sound MyHorn;\nbegin\n  files := ['my_horn.ogg'];\nend;\n\nscene MyCellar;\nbegin\n  meshName := 'interior_prison_o';\nend;\n\n\
         animation MyBow;\nbegin\n  step := (duration: 1.0; resource: animHuman; first: 50; last: 52);\n  \
         step := (duration: 2.0; resource: animHuman; first: 60; last: 62; flags: 0; unknown_8: 0.5);\nend;\n\n\
         infoPage MyPage;\nbegin\n  name := 'Of trade';\n  text := 'Buy low.';\nend;\n");
    unchanged("the new names");
    // what a mod of an earlier UW says is read as before
    new("sound MyHorn;\nbegin\n  field_1 := MyHorn;\n  field_2 := [vol_3];\n  field_3 := ['my_horn.ogg'];\nend;\n");
    unchanged("the old names");
    for (text, told) in [
        ("animation MyBow;\nbegin\n  step := (duration: 1.0; resource: animHuman; last: 52);\nend;\n", "first"),
        ("animation MyBow;\nbegin\n  step := (duration: 1.0; resorce: animHuman; first: 50; last: 52);\nend;\n", "resource"),
        ("infoPage MyPage;\nbegin\n  name := 'Of trade';\nend;\n", "text"),
    ] {
        new(text);
        let (ok, said) = uw(&["check", mod_dir, "--atlas", atlas]);
        assert!(!ok && said.contains(told), "{text}\n{said}");
    }
    // the steps said are all there are, however many the other one has
    let step = |time: &str| format!("  step := (duration: {time}; resource: animHuman; first: 50; last: 52);\n");
    let steps = |name: &str| {
        let folder = dir.file_name().expect("a name");
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).arg("build").arg(folder).arg("--no-install").env("UW_ATLAS", atlas).current_dir(&root).output().expect("uw runs");
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let text = std::fs::read_to_string(root.join("target/uw-build").join(folder).join("staging/out/actions.txt")).expect("actions");
        let line = text.lines().skip_while(|line| !line.starts_with(&format!(" {name} "))).collect::<Vec<_>>();
        let count: usize = line[0].split_whitespace().last().and_then(|n| n.parse().ok()).expect("a count");
        line[1..=count].iter().map(|line| line.split_whitespace().next().expect("duration").trim_end_matches('0').to_owned()).collect::<Vec<_>>()
    };
    for (head, name) in [("animation MyBow like StandMan", "my_bow"), ("animation MyBow like Stand", "my_bow"), ("extend animation StandMan", "stand_man"), ("extend animation Stand", "stand")] {
        for times in [&["7.5"][..], &["7.5", "8.5"]] {
            new(&format!("{head};\nbegin\n{}end;\n", times.iter().map(|time| step(time)).collect::<String>()));
            assert_eq!(steps(name), times, "{head}");
        }
    }
    new(&format!("animation MyBow;\nbegin\n  step := [{0}, {0}];\nend;\n", "(duration: 1.0; resource: animHuman; first: 50; last: 52)"));
    let (ok, said) = uw(&["check", mod_dir, "--atlas", atlas]);
    assert!(!ok && said.contains("for the next"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}
