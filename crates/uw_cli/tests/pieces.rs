//! Every piece that comes with UW (`uw add <name>`), all of them in one mod: they build together, and what each one's
//! `.play` file expects holds. Runs where the game's atlas is.

use std::path::Path;
use std::process::Command;

/// The smaller things of the language no piece uses.
const MORE: &str = "
var
  wins: integer := 3;
  lucky: boolean;
  tries: integer := 2 * 2;

function Prize: integer;
begin
  return 40 + 2;
end;

function IsRich(who: Troop): boolean;
begin
  return who.gold > 100 and who.level >= 0;
end;

procedure TryAll;
begin
  lucky := wins = 3 and not (tries > 4);
  message('Lucky {lucky}, prize {Prize}.', red);
  tries := Prize + 1;
  message('{lucky ? \"Yes, truly.\" : \"No.\"}', $FF8800);
  lucky := wins > 3 or tries <> 43;
  if IsRich(Player) = true then
    message('Rich: {lucky}');
end;
";
const PLAY: &str = "set gold 500
run TryAll
expect text \"Lucky 1, prize 42.\"
expect text \"Yes, truly.\"
expect no text \"No.\"
expect text \"Rich: 0\"
expect $tries = 43
";

#[test]
fn the_pieces_that_come_with_uw_hold_together() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let atlas = std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\").to_owned();
    let root = std::env::temp_dir().join(format!("uw-pieces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let uw = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &atlas).current_dir(&root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    let (ok, text) = uw(&["new", "modum"]);
    assert!(ok, "{text}");

    let mut names: Vec<String> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pieces"))
        .expect("pieces")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(names.len() >= 7, "{names:?}");
    for name in &names {
        // by its name: it has to be one of those inside the program
        let (ok, text) = uw(&["add", name, "--mod", "modum"]);
        assert!(ok, "{name}: {text}");
    }
    std::fs::write(root.join("modum/more.uw"), MORE).expect("write");
    std::fs::write(root.join("more.play"), PLAY).expect("write");
    let (ok, text) = uw(&["check", "modum"]);
    assert!(ok, "{text}");

    let mut scripts: Vec<String> = names.iter().map(|name| format!("modum/pieces/{name}/{name}.play")).collect();
    scripts.push("more.play".to_owned());
    std::thread::scope(|scope| {
        let runs: Vec<_> = scripts.iter().map(|script| (script, scope.spawn(|| uw(&["play", "modum", "--script", script])))).collect();
        for (script, run) in runs {
            let (ok, text) = run.join().expect("play");
            assert!(ok, "{script}:\n{text}");
        }
    });
    let _ = std::fs::remove_dir_all(&root);
}
