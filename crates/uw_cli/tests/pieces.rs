//! Every piece that comes with UW (`uw add <name>`), all of them in one mod: they build together, and what each one's
//! `.play` file expects holds. Runs where the game's atlas is.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The smaller things of the language no piece uses.
const MORE: &str = "
var
  wins: integer := 3;
  lucky: boolean;
  tries: integer := 2 * 2;
  shade: integer := 255;
  mapPicture: Mesh := PicTown1;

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

record Town;
  votes: integer;
end;

extend menu Camp;
begin
  option 'Count the votes.' do
    Votes.start;
end;

function Verdict: text;
begin
  return 'Votes so far: {tries}';
end;

screen Votes;
begin
  label Verdict at (200, 700) color shade tip 'Now {tries}';
  checkbox lucky 'Lucky with {tries}' at (tries, 640);
  image mapPicture at (700, 640) size 0.2;
  list town in towns by town.votes at (50, 100) size (900, 500) do
  begin
    label '{town.name}' at 0;
    link 'Vote' at 400 do
    begin
      inc(town.votes);
      inc(tries);
      inc(shade, 10);
      mapPicture := PicCamp;
      message('One more for {town.name}: {town.votes}.');
    end;
  end;
end;
";
const PLAY: &str = "set gold 500
run TryAll
expect text \"Lucky 1, prize 42.\"
expect text \"Yes, truly.\"
expect no text \"No.\"
expect text \"Rich: 0\"
expect $tries = 43
camp
pick \"Count the votes\"
pick \"Suno: Vote\"
expect text \"One more for Suno: 1.\"
expect text \"Votes so far: 44\"
expect text \"Lucky with 44\"
2
expect text \"One more for Suno: 2.\"
pick \"Praven: Vote\"
3
expect text \"One more for Praven: 2.\"
";

/// What an editor writes for a snippet when nothing is changed in it.
fn written(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let inside = &rest[at + 2..];
        let mut open = 1;
        let end = inside.find(|c| {
            open += i32::from(c == '{') - i32::from(c == '}');
            open == 0
        });
        let end = end.expect("a place to fill in is closed");
        out.push_str(inside[..end].split_once(':').expect("a place to fill in has a text").1);
        rest = &inside[end + 1..];
    }
    (out + rest).replace("$0", "message('.');")
}

/// The snippets of the editor, each in a file of its own.
fn snippets(folder: &Path) {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors/vscode/snippets/uw.json")).expect("snippets");
    let all: serde_json::Value = serde_json::from_str(&text).expect("json");
    std::fs::create_dir_all(folder).expect("folder");
    for (n, (_, snippet)) in all.as_object().expect("snippets").iter().enumerate() {
        let lines: Vec<&str> = snippet["body"].as_array().expect("body").iter().filter_map(|line| line.as_str()).collect();
        let body = written(&lines.join("\n"));
        let body = match snippet["prefix"].as_str().expect("prefix") {
            "option" => format!("extend menu Camp;\nbegin\n{body}\nend;\n"),
            "if" | "if else" | "for in" | "for to" | "while" | "case" | "message" => format!("procedure Snippet{n};\nbegin\n{body}\nend;\n"),
            _ => body,
        };
        std::fs::write(folder.join(format!("snippet{n}.uw")), body).expect("write");
    }
}

/// The examples of the guide as one mod; they lean on one another (`OldMill`), as its reader's do.
fn guide(folder: &Path) {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide.md")).expect("guide").replace("\r\n", "\n");
    let examples: Vec<&str> = text.split("```uw\n").skip(1).map(|rest| rest.split("```").next().unwrap_or_default()).collect();
    assert!(examples.len() >= 10, "{}", examples.len());
    std::fs::create_dir_all(folder).expect("folder");
    for (n, example) in examples.iter().enumerate() {
        std::fs::write(folder.join(format!("guide{n}.uw")), example).expect("write");
    }
    // the files its reader has
    let assets = folder.join("../assets");
    std::fs::create_dir_all(&assets).expect("folder");
    for model in ["hunting_horn.obj", "standing_stone.obj"] {
        std::fs::write(assets.join(model), "v 0 0 0\nv 0 1 0\nv 0.1 1 0\nf 1 2 3\n").expect("write");
    }
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 0, 0, 255])).save(assets.join("red_jerkin.png")).expect("a picture");
    std::fs::write(assets.join("horn_call.ogg"), "OggS").expect("write");
    let play = text.split("```text\n").last().and_then(|rest| rest.split("```").next()).expect("a test").to_owned();
    std::fs::write(folder.join("../../guide.play"), play).expect("write");
}

/// Two mods, for the guide's names are its own.
#[test]
fn what_the_guide_shows_builds_and_plays() {
    let Some((root, uw)) = begin("guide") else { return };
    guide(&root.join("modum/guide"));
    let (ok, text) = uw(&["check", "modum"]);
    assert!(ok, "{text}");
    let (ok, text) = uw(&["play", "modum", "--script", "guide.play"]);
    assert!(ok, "{text}");
    // what a function answers is what is asked
    std::fs::write(root.join("modum/asks.uw"), ASKS).expect("write");
    std::fs::write(root.join("asks.play"), "run Asks\nexpect $rightOnes = 5\nexpect $wrongOnes = 0\nexpect text \"Honour first\"\nexpect text \"Praven: For Player!\"\nexpect no text \"{!}\"\n").expect("write");
    let (ok, text) = uw(&["play", "modum", "--script", "asks.play"]);
    assert!(ok, "{text}");
    std::fs::write(root.join("modum/asks.uw"), "procedure Same;\nbegin\n  s5 := Praven.name;\n  if s5 = 'Praven' then\n    message('same');\nend;\n").expect("write");
    let (ok, text) = uw(&["check", "modum"]);
    assert!(!ok && text.contains("two texts cannot be compared"), "{text}");
    // `.jump` is a menu's and a scene's: nobody may guess
    let ring = |kind: &str| format!("procedure Ringing;\nvar\n  ring: {kind};\nbegin\n  ring := currentTown.arena;\n  ring.jump;\nend;\n");
    std::fs::write(root.join("modum/asks.uw"), ring("integer")).expect("write");
    let (ok, text) = uw(&["check", "modum"]);
    assert!(!ok && text.contains("line 6: say whose `.jump` this is"), "{text}");
    std::fs::write(root.join("modum/asks.uw"), ring("Scene")).expect("write");
    let (ok, text) = uw(&["check", "modum"]);
    assert!(ok, "{text}");
    std::fs::remove_file(root.join("modum/asks.uw")).expect("remove");
    // the mod README.md begins with
    let readme = include_str!("../../../README.md").replace("\r\n", "\n");
    let mill = readme.split("```pascal\n").nth(1).and_then(|rest| rest.split("\n```").next()).expect("an example");
    std::fs::write(root.join("modum/mill.uw"), mill).expect("write");
    std::fs::write(root.join("mill.play"), "set gold 1000\ngo Praven\npick \"Build a mill\"\nexpect gold = 700\nwait 3 days\nexpect gold = 760\n").expect("write");
    let (ok, text) = uw(&["play", "modum", "--script", "mill.play"]);
    assert!(ok && text.contains("Praven has a mill."), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

/// First values, what the game works out, and what an event gives.
const CHANGES: &str = r"
var
  begun: integer;

procedure Begins;
var
  best, worst: integer := 7;
  place: Town := Praven;
begin
  begun := best + worst;
  message('In {place.name}.');
end;

function Doubled(much: integer): integer;
var
  times: integer := 2;
begin
  result := much * times;
end;

every 3 hours do
var
  step: integer := 3;
begin
  inc(begun, step);
end;

extend function GameGetTroopWage(troopId: Troop);
var
  more: integer := 1000;
begin
  if troopId = SwadianKnight then
    result := result + more;
end;

extend function GameGetUpgradeCost;
begin
  result := result * 3 + 1;
  message('Cost {result}');
end;

item HeavyMail like MailHauberk;
begin
  bodyArmor := 60;
  swingDamage := 5;
  kilos := 15;
end;

card Beast(what, meat);

Beast Hare;
begin
  what := 'a hare';
  meat := 1;
end;

Beast Bison;
begin
  what := 'a bison';
  meat := 7;
end;

procedure Beasts;
var
  sum: integer := 0;
  rolled: integer;
begin
  for n := 1 to Beast.count do
    inc(sum, Beast[n].meat);
  message('Meat {sum}, last {Beast[Beast.count].what}.');
  for n := 1 to 50 do
  begin
    rolled := Random(3);
    if rolled < 0 or rolled > 2 then
      message('Never!');
    rolled := RandomRange(4, 6);
    if rolled < 4 or rolled > 5 then
      message('Never!');
  end;
end;

extend function GameGetCheatMode;
begin
  result := 6;
end;

extend mission LeadCharge;
begin
  on agentKilledOrWounded(dead, killer) do
    if killer = game.playerAgentNo and dead.troop.isHero then
      message('{dead.troop.name} has fallen!', red);
end;
";

#[test]
fn a_first_value_counts_and_what_the_game_works_out_can_be_changed() {
    let Some((root, uw)) = begin("changes") else { return };
    let mine = root.join("modum/mine.uw");
    std::fs::write(&mine, CHANGES).expect("write");
    std::fs::write(root.join("changes.play"), "run Begins\nexpect $begun = 14\nexpect text \"In Praven.\"\nrun Doubled 21\nexpect reg0 = 42\nrun GameGetTroopWage SwadianKnight 0\nexpect reg0 > 1000\nrun GameGetTroopWage SwadianFootman 0\nexpect reg0 < 1000\nrun GameGetUpgradeCost SwadianKnight\nexpect text \"Cost 481\"\nrun GameGetCheatMode\nexpect reg0 = 6\nrun Beasts\nexpect text \"Meat 8, last a bison.\"\nexpect no text \"Never!\"\n").expect("write");
    let (ok, text) = uw(&["play", "modum", "--script", "changes.play"]);
    assert!(ok, "{text}");
    let (ok, text) = uw(&["words", "honor"]);
    assert!(ok && text.contains("playerHonor ") && text.contains("\nChangePlayerHonor "), "{text}");
    for (wrong, said) in [
        ("procedure Where;\nbegin\n  message('{game.currentTown.name}');\nend;\n", "`currentTown` alone is enough"),
        ("procedure Heal;\nbegin\n  Player.agent.hp += 5;\nend;\n", "how much life is left is `hitPoints`"),
        ("item MyPike like Spear;\nbegin\n  price := 5;\nend;\n", "on its card it is `value`"),
        ("partyTemplat Foes like Looters;\nbegin\nend;\n", "`partyTemplat` is no kind of record; did you mean `partyTemplate`?"),
        ("procedure Dark;\nbegin\n  if isNight then\n    message('Dark.');\nend;\n", "did you mean `game.isCurrentlyNight`"),
        ("procedure Counts;\nvar\n  who: Troop;\nbegin\n  message('{who.name}');\nend;\n", "`who` has no value yet here"),
        ("extend mission LeadCharge;\nbegin\n  on key.x.clicked do\n    message('X');\nend;\n", "`every frame do if key.x.clicked then …`"),
        ("procedure Kind;\nbegin\n  inc(Player.honor);\nend;\n", "the player's is `playerHonor`"),
        ("type\n  Prey = (Hare, End);\n", "`End` is a word of the language"),
        ("type Troop = (Poor, Good);\n", "call yours `MyTroop`"),
        ("extend menu Camp;\nbegin\n  option for town in twons 'Go' do\n    Camp.jump;\nend;\n", "nothing says what `twons` holds"),
    ] {
        std::fs::write(&mine, wrong).expect("write");
        let (ok, text) = uw(&["check", "modum"]);
        assert!(!ok && text.contains(said), "{text}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Questions that are functions, alone and among others.
const ASKS: &str = r"
const
  FirstOnes = 6;
  SecondOnes = 2;

var
  rightOnes: integer;
  wrongOnes: integer;
  motto: text;
  oath: text := 'Honour first';

function Solved(first, second: integer): boolean;
begin
  if rightOnes >= 0 then
  begin
    if first = FirstOnes then
      return true;
    if second = SecondOnes then
      return true;
  end;
  return false;
end;

procedure Asks;
var
  value: integer;
begin
  if Solved(5, 0) then
    inc(wrongOnes);
  if Solved(6, 0) then
    inc(rightOnes);
  if not Solved(5, 0) then
    inc(rightOnes);
  if not Solved(5, 2) then
    inc(wrongOnes);
  if rightOnes > 0 and Solved(5, 0) then
    inc(wrongOnes);
  if Solved(5, 0) or Solved(5, 2) then
    inc(rightOnes);
  value := 1;
  while Solved(value, 2) and value < 3 do
    inc(value);
  if value = 3 then
    inc(rightOnes);
  if MainParty.size > 0 and Player.hasItem(Beef) = false then
    inc(rightOnes);
  message('{motto} {oath}');
  motto := 'For {Player.name}';
  oath := Praven.name;
  motto := '{motto}!';
  message(Both);
  message(oath);
end;

function Both: text;
begin
  return '{oath}: {motto}';
end;
";

type Uw = Box<dyn Fn(&[&str]) -> (bool, String) + Sync>;

/// An empty mod, and how to run `uw` beside it. Nothing where the game's atlas is not.
fn begin(name: &str) -> Option<(PathBuf, Uw)> {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return None;
    }
    let atlas = std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\").to_owned();
    let root = std::env::temp_dir().join(format!("uw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let at = root.clone();
    let uw: Uw = Box::new(move |args| {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &atlas).current_dir(&at).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    });
    let (ok, text) = uw(&["new", "modum"]);
    assert!(ok, "{text}");
    Some((root, uw))
}

#[test]
fn the_pieces_that_come_with_uw_hold_together() {
    let Some((root, uw)) = begin("pieces") else { return };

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
    snippets(&root.join("modum/snippets"));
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

const FIRST: &str = "
quest Zebra;
begin
  name := 'The zebra';
  days := 3;
  reward := 20;
  on fail do
    message('No zebra.');
end;

procedure Hunt;
begin
  Zebra.start(KingHarlaus);
end;

procedure Again(what: Quest);
begin
  what.start(KingHarlaus);
end;

procedure HuntAgain;
begin
  Zebra.finish;
  Zebra.finish;
  Again(Zebra);
end;
";
const SECOND: &str = "
quest Ant;
begin
  name := 'The ant of {Praven.name}';
  every 1 day do
    Ant.note('Day by day.');
end;

procedure HuntAnt;
begin
  Ant.start;
end;
";

/// A quest that is new in the next version of a mod comes behind the ones a saved game knows, wherever its file stands;
/// and one that ran before the mod counted its days is counted from then on.
#[test]
fn a_saved_game_still_fits_when_a_quest_is_added() {
    let Some((root, uw)) = begin("quests") else { return };
    let quests = || -> Vec<String> {
        let (ok, text) = uw(&["build", "modum", "--no-install"]);
        assert!(ok, "{text}");
        let out = text.split("output in ").nth(1).and_then(|rest| rest.split(" (not installed").next()).expect("where it is");
        let text = std::fs::read_to_string(Path::new(out).join("quests.txt")).expect("quests.txt");
        text.lines().filter_map(|line| line.split(' ').next().filter(|word| word.starts_with("qst_")).map(str::to_owned)).collect()
    };
    let game = quests();
    std::fs::write(root.join("modum/zebra.uw"), FIRST).expect("write");
    let before = quests();
    std::fs::write(root.join("modum/ant.uw"), SECOND).expect("write");
    let after = quests();
    assert!(game.len() > 80, "{}", game.len());
    assert_eq!((&before[..game.len()], &before[game.len()..]), (&game[..], &["qst_zebra".to_owned()][..]));
    assert_eq!((&after[..before.len()], &after[before.len()..]), (&before[..], &["qst_ant".to_owned()][..]));

    // both are 0 in a game saved before the mod had them; the two finishes pay once, and one started through a variable lives too
    let play = "set gold 0\nrun Hunt\nrun Hunt\nexpect quest zebra = 1\nset $zebraRuns 0\nset $zebraUntil 0\nrun HuntAgain\nexpect gold = 20\nexpect quest zebra = 1\nrun Hunt\nset $zebraRuns 0\nset $zebraUntil 0\nrun HuntAnt\ndo quest_set_slot zebra 23 2\nwait 1 days\nexpect no text \"No zebra.\"\nwait 2 days\nexpect text \"No zebra.\"\nexpect quest zebra = 3\nexpect quest ant = 1\n";
    std::fs::write(root.join("zebra.play"), play).expect("write");
    let (ok, text) = uw(&["play", "modum", "--script", "zebra.play"]);
    assert!(ok, "{text}");
    let _ = std::fs::remove_dir_all(&root);
}
