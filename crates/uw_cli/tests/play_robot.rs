//! `uw test`: the robot plays a mod by itself, and says what broke, what it reached and what it did not. Runs where the
//! game's atlas is.

use std::path::{Path, PathBuf};
use std::process::Command;

const FAULTS: &str = r#"// A mod with something wrong in every corner a robot has to go into by itself.

const breadTown = Praven;

var
  nothing: integer;
  gauge: integer := 5;
  owed: integer;
  lit: integer;

extend menu Camp;
begin
  option GoToTheCellar 'Go down into the cellar.' do
  begin
    arenaScene := Praven.arena;
    arenaScene.modifyVisitors();
    game.resetVisitors();
    game.visitor(0, Player);
    game.visitors(16, ArenaTrainingFighter_1, 2);
    mission.jump := mission.cellarFight;
    arenaScene.jump();
    screen.mission();
  end;
  option ReadTheGauge 'Read the gauge.' do
    GaugeBook.start;
  option BorrowMoney 'Borrow 100 denars.' when owed = 0 do
  begin
    owed := 100;
    inc(Player.gold, 100);
    PayItBack.start;
  end;
  option NeverThere 'Nobody sees this.' when owed = 7 do
    NeverCalled;
end;

mission CellarFight;
begin
  flags := [arenaFight];
  missionType := -1;
  description := 'The cellar.';

  spawn 0 [visitorSource, team_0] outfit [overrideAll] ai [startAlarmed] items [practiceSword];
  spawn 16 [visitorSource, team_1] outfit [overrideAll] ai [startAlarmed] items [practiceSword];

  every frame when key.l.clicked do
    lit := 10 div nothing;

  on AgentKilledOrWounded(dead, killer) do
    if dead = game.playerAgentNo then
      lit := 11 mod nothing;

  every 1 second when lit = 99 do
    message('Never.');

  every 1 second delay 2 once when game.numActiveTeamsLe(1) do
    mission.finish();
end;

quest PayItBack;
begin
  name := 'Pay it back';
  days := 4;

  on fail do
    owed := owed div nothing;
end;

screen GaugeBook;
begin
  label 'The gauge';
  slider gauge from 0 to 10 do
    lit := 100 div gauge;
  button 'Done' at (500, 50) do
    close;
end;

every 5 days when owed > 0 do
  owed := owed * 11 div nothing;

procedure NeverCalled;
begin
  message('Never.');
end;
"#;

/// The line of `FAULTS` in which `words` stand.
fn line(words: &str) -> String {
    format!("faults.uw: line {}", FAULTS.lines().position(|line| line.contains(words)).expect("it is there") + 1)
}

/// An empty mod, and how to run `uw` over it.
fn begin(name: &str) -> Option<(PathBuf, impl Fn(&[&str]) -> (bool, String))> {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return None;
    }
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let here = root.clone();
    let uw = move |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &atlas).current_dir(&here).output().expect("uw runs");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let (ok, text) = uw(&["new", "modum"]);
    assert!(ok, "{text}");
    Some((root.join("modum"), uw))
}

/// `  options         35 of 36` in the table of a report.
fn count(report: &str, kind: &str) -> (usize, usize) {
    let line = report.lines().find_map(|line| line.trim().strip_prefix(kind)).unwrap_or_else(|| panic!("no {kind} in\n{report}"));
    let mut words = line.split_whitespace();
    let mut number = || words.by_ref().find_map(|word| word.parse().ok()).expect("a number");
    (number(), number())
}

#[test]
fn what_breaks_in_a_fight_a_quest_a_screen_and_after_days_is_found() {
    let Some((folder, uw)) = begin("play_robot_faults") else { return };
    std::fs::write(folder.join("faults.uw"), FAULTS).expect("write");
    let play = || uw(&["test", "modum", "--longer", "0.25", "--days", "6"]);
    let (ok, report) = play();
    assert!(!ok, "{report}");
    let (found, left) = report.split_once("Yours, but not reached").unwrap_or_else(|| panic!("{report}"));
    // what breaks in a mission is told with the line the mission begins in
    for (words, times) in [("mission CellarFight", 2), ("on fail do", 1), ("screen GaugeBook", 1), ("every 5 days", 1)] {
        assert_eq!(found.matches(&format!("{}\n", line(words))).count(), times, "{words}: {report}");
    }
    for words in ["option NeverThere", "when lit = 99", "procedure NeverCalled"] {
        assert!(left.contains(&line(words)), "{words}: {report}");
    }
    assert_eq!([count(&report, "options"), count(&report, "missions"), count(&report, "timers"), count(&report, "procedures")], [(3, 4), (3, 4), (1, 1), (1, 2)], "{report}");
    // the same again: only the time it took may differ
    let same = |report: &str| report.lines().filter(|line| !line.starts_with("In all")).collect::<Vec<_>>().join("\n");
    assert_eq!(same(&report), same(&play().1));
}

#[test]
fn the_robot_plays_every_piece_that_comes_with_uw() {
    let Some((_, uw)) = begin("play_robot_pieces") else { return };
    let pieces = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pieces");
    for piece in std::fs::read_dir(&pieces).expect("the pieces").flatten().filter(|piece| piece.path().is_dir()) {
        let (ok, text) = uw(&["add", &piece.file_name().to_string_lossy(), "--mod", "modum"]);
        assert!(ok, "{text}");
    }
    let (ok, report) = uw(&["test", "modum", "--all"]);
    assert!(ok, "{report}");
    // everything of these; of the rest the greater part, for some of it waits for a full party or a grown player
    for kind in ["menus", "quests", "missions", "screens", "procedures"] {
        let (reached, all) = count(&report, kind);
        assert!(reached == all && all > 0, "{kind}: {report}");
    }
    for kind in ["options", "lines of talk", "timers"] {
        let (reached, all) = count(&report, kind);
        assert!(reached * 5 >= all * 4, "{kind}: {report}");
    }
}
