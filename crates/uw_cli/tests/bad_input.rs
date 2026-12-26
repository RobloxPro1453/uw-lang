//! Bad user input must be a clean error (exit 1, a message naming the problem), never a
//! silent fallback, a panic, or a half-made output folder.

use std::path::PathBuf;
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-bad-input-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn run(args: &[&str], cwd: &std::path::Path) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A flag that needs a value but gets none is an error naming the flag. It used to be
/// silently dropped (`atlas = it.next().map(...)`), so `uw graph x --atlas` quietly used
/// whatever atlas was found lying around — and `uw roundtrip --atlas` ran the whole
/// (minutes-long) measure against the repo atlas.
#[test]
fn a_flag_without_a_value_is_an_error() {
    let dir = scratch("flags");
    for (args, needle) in [
        (&["graph", "praven", "--atlas"][..], "--atlas needs a path"),
        (&["graph", "praven", "--tr"][..], "--tr needs a path"),
        (&["view", "--atlas"][..], "--atlas needs a path"),
        (&["roundtrip", "--atlas"][..], "--atlas needs a path"),
        (&["roundtrip", "--out"][..], "--out needs a folder"),
    ] {
        let (ok, out, err) = run(args, &dir);
        assert!(!ok, "`uw {}` must fail:\n{out}\n{err}", args.join(" "));
        assert!(
            err.contains(needle),
            "`uw {}` must name the missing value ({needle}):\n{out}\n{err}",
            args.join(" ")
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `uw decompile` with a missing atlas must not create the output folder: inputs are
/// validated before anything is written.
#[test]
fn decompile_with_a_missing_atlas_creates_no_output_folder() {
    let dir = scratch("decompile");
    let moduledir = dir.join("mymod");
    std::fs::create_dir_all(&moduledir).expect("mod folder");
    let out_dir = dir.join("out");
    let (ok, out, err) = run(
        &[
            "decompile",
            moduledir.to_str().expect("utf-8 path"),
            "--out",
            out_dir.to_str().expect("utf-8 path"),
            "--atlas",
            dir.join("no-such-atlas.json").to_str().expect("utf-8 path"),
        ],
        &dir,
    );
    assert!(
        !ok,
        "decompile with a missing atlas must fail:\n{out}\n{err}"
    );
    assert!(
        !out_dir.exists(),
        "a failed decompile must not create its output folder"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `uw check --json` on a setup failure (here: the atlas file does not exist) prints one
/// JSON error object and the summary on stdout — every stdout line is JSON, as an editor
/// reading NDJSON expects — instead of plain stderr text plus a bare summary.
#[test]
fn check_json_setup_failure_is_json() {
    let dir = scratch("check-json");
    std::fs::write(dir.join("main.uw"), "fn f() {}\n").expect("main.uw");
    let missing = dir.join("no-such-atlas.json");
    let (ok, out, err) = run(
        &[
            "check",
            dir.to_str().expect("utf-8 path"),
            "--json",
            "--atlas",
            missing.to_str().expect("utf-8 path"),
        ],
        &dir,
    );
    assert!(!ok, "check with a missing atlas must fail:\n{out}\n{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "one JSON error and the summary, nothing else:\n{out}\nstderr:\n{err}"
    );
    let error: serde_json::Value = serde_json::from_str(lines[0]).expect("first line is JSON");
    assert_eq!(error["severity"], "error");
    assert!(
        error["message"]
            .as_str()
            .unwrap_or("")
            .contains("no-such-atlas.json"),
        "{error}"
    );
    let summary: serde_json::Value = serde_json::from_str(lines[1]).expect("last line is JSON");
    assert_eq!(summary["summary"]["errors"], 1);
    assert_eq!(summary["summary"]["warnings"], 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What `uw check` says of a mod with one file: `line 3: …`. `None` without the game's atlas.
fn mistakes_of(dir: &std::path::Path, text: &str) -> Option<Vec<(usize, String)>> {
    let atlas = std::env::var_os("UW_ATLAS").map(PathBuf::from).unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json"));
    let Ok(atlas) = std::fs::canonicalize(&atlas) else {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return None;
    };
    let uw = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &atlas).current_dir(dir).output().expect("uw runs");
    if !dir.join("modum").is_dir() {
        assert!(uw(&["new", "modum"]).status.success());
    }
    std::fs::write(dir.join("modum/zz.uw"), text).expect("write");
    let out = uw(&["check", "modum"]);
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let told: Vec<(usize, String)> = said.lines().filter_map(|line| line.split_once("zz.uw: line ")?.1.split_once(": ")).map(|(line, message)| (line.parse().expect("a line"), message.to_owned())).collect();
    assert_eq!(out.status.success(), told.is_empty(), "{said}");
    Some(told)
}

#[test]
fn every_mistake_is_told_at_once() {
    let dir = scratch("every-mistake");
    // the text, and for each line that is wrong a part of what is said of it
    let cases: [(&str, &[(usize, &str)]); 10] = [
        // a procedure
        ("procedure P;\nbegin\n  Player.golld := 5;\n  Player.strenght := 5;\nend;\n", &[(3, "`.golld`"), (4, "`.strenght`")]),
        // a name told in a wrong line is not missed after it
        ("procedure P;\nbegin\n  coins := Player.golld;\n  message('{coins}');\nend;\n", &[(3, "`.golld`")]),
        // what cannot be read hides nothing below it
        ("every 1 hour do\nbegin\n  Player.gold := 1.5;\n  x := ;\n  with Player do gold := 5;\n  foo();\nend;\n", &[(3, "`round(1.5)`"), (4, "a value is missing"), (5, "there is no `with`"), (6, "`foo`")]),
        // a card: each value of the wrong kind, a word it does not have, and what it lacks
        ("troop Bard;\nbegin\n  faction := Praven;\n  inventory := [Swrd];\n  scene := Ymira;\n  zork := 3;\n  name := 5;\nend;\n", &[(3, "takes a faction, and `Praven` is a party"), (4, "`Swrd`"), (5, "takes a scene, and `Ymira` is a troop"), (6, "`.zork`"), (7, "is a text, which stands between quotes: `'5'`")]),
        ("troop Bard;\nbegin\n  faction := Praven;\nend;\n", &[(1, "still needs `name`"), (3, "takes a faction")]),
        ("item Horn like PracticeSword;\nbegin\n  value := 'a';\n  name := Horn;\nend;\n", &[(3, "is a number, and this is a text"), (4, "is a text, which stands between quotes: `'Horn'`")]),
        // what is added to one of the game's
        ("extend troop Ymira;\nbegin\n  scene := Praven;\n  level := 'x';\nend;\n", &[(3, "takes a scene"), (4, "`level`")]),
        // two things in one file
        ("procedure P;\nbegin\n  foo();\nend;\n\nprocedure Q;\nbegin\n  if 3 the bar();\nend;\n", &[(3, "`foo`"), (8, "`then` is missing")]),
        ("procedure P;\nvar\n  visited: list of Twon;\nbegin\n  foo();\nend;\n", &[(3, "`Twon`"), (5, "`foo`")]),
        ("procedure P;\nvar n: integer := 5;\nbegin\n  message('{n}');\nend;\n", &[]),
    ];
    for (text, wanted) in cases {
        let Some(told) = mistakes_of(&dir, text) else { return };
        assert_eq!(told.iter().map(|(line, _)| *line).collect::<Vec<_>>(), wanted.iter().map(|(line, _)| *line).collect::<Vec<_>>(), "{text}\n{told:#?}");
        for ((_, message), (_, part)) in told.iter().zip(wanted) {
            assert!(message.contains(part), "{text}\n{message}\nand not: {part}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
