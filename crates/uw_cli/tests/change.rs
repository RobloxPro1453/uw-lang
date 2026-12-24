//! The game changed from a file of the mod's own: another procedure in the place of the game's (`override`), lines
//! that come when it is over (`extend … after`), options, triggers and whole cards taken out (`remove`), on the whole
//! game. Runs where the game's atlas is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Project {
    root: PathBuf,
    atlas: String,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Project {
    /// A new project in a folder of its own; `None` where neither the game nor the kit is.
    fn new(name: &str) -> Option<Project> {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|home| Path::new(&home).join(".uw/atlas.json"));
        let Some(atlas) = std::env::var_os("UW_ATLAS").map(PathBuf::from).into_iter().chain([here]).chain(home).find(|path| path.is_file()) else {
            eprintln!("skipped: no atlas of the game here, so nothing was tried");
            return None;
        };
        let atlas = std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\").into();
        let root = std::env::temp_dir().join(format!("uw-change-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        let project = Project { root, atlas };
        let (ok, text) = project.uw(&["new", "modum"]);
        assert!(ok, "{text}");
        Some(project)
    }

    fn uw(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).current_dir(&self.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.root.join("modum").join(file), text).expect("write");
    }

    /// Builds it; what was said, and the built files.
    fn builds(&self) -> (String, BTreeMap<String, String>) {
        let (ok, said) = self.uw(&["build", "modum", "--no-install"]);
        assert!(ok, "{said}");
        let out = std::fs::read_dir(self.root.join("target/uw-build/modum/staging/out")).expect("the built files");
        let files = out.map(|entry| entry.expect("entry").path()).filter(|path| path.extension().is_some_and(|ext| ext == "txt"));
        (said, files.map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), String::from_utf8_lossy(&std::fs::read(&path).expect("read")).into_owned())).collect())
    }

    /// What `uw check` says of these lines, which have a mistake.
    fn refused(&self, text: &str) -> String {
        self.write("wrong.uw", text);
        let (ok, said) = self.uw(&["check", "modum"]);
        std::fs::remove_file(self.root.join("modum/wrong.uw")).expect("remove");
        assert!(!ok, "{text}\n{said}");
        said
    }

    fn plays(&self, script: &str) -> String {
        self.write("play.txt", script);
        let (ok, text) = self.uw(&["play", "modum", "--script", "modum/play.txt"]);
        assert!(ok && text.contains(" 0 failed"), "{text}");
        text
    }
}

/// The name of each record of a built file, in its order.
fn records(files: &BTreeMap<String, String>, file: &str, start: &str) -> Vec<String> {
    files[file].lines().filter_map(|line| line.split_whitespace().next()).filter(|word| word.starts_with(start)).map(str::to_owned).collect()
}

/// `inherited` runs what was there with what is given, its answer goes on to whoever asked, and what comes before and
/// after it does not disturb that answer.
const OVERRIDES: &str = "var
  calls, amount, centers_, wage, before_, found, lost, much, hero, whose: integer;
  town: Party;

function Busy: integer;
begin
  inc(calls);
  s1 := 'busy';
  result := 555;
end;

// nothing is added: all is handed on
override procedure ChangeTroopRenown;
begin
  inherited;
  inc(calls);
end;

override function GetTroopItemAmount(who, what);
begin
  result := inherited * 2 + 1;
  hero := Busy;
end;

// only now and then
override function GetNumberOfHeroCenters(who);
begin
  if who = Player then
  begin
    result := 77;
    exit;
  end;
  inherited;
  hero := Busy;
end;

// the engine asks this one
override function GameGetTroopWage(who, unused);
begin
  inherited;
  hero := Busy;
  if who = Looter then
    result := result + 1000;
  hero := Busy;
end;

// it may say no, and so may the new one
override function CfSelectRandomTownWithFaction(which);
begin
  inc(calls);
  inherited;
  hero := Busy;
end;

override function CfSelectRandomVillageWithFaction;
begin
  result := inherited(Nords);
end;

procedure TryAll;
begin
  much := Player.renown;
  ChangeTroopRenown(Player, 5);
  much := Player.renown - much;
  amount := GetTroopItemAmount(Player, ManualOfArms);
  centers_ := GetNumberOfHeroCenters(Player);
  hero := GetNumberOfHeroCenters(KingHarlaus);
  before_ := hero;
  wage := GameGetTroopWage(Looter, 0);
  town := CfSelectRandomTownWithFaction(Swadia);
  if town in towns then
    found := 1;
  if CfSelectRandomTownWithFaction(Outlaws) then
    lost := 1
  else
    lost := 2;
  town := CfSelectRandomVillageWithFaction(Swadia);
  whose := town.faction;
end;
";

#[test]
fn an_override_may_call_what_was_there() {
    let Some(project) = Project::new("override") else { return };
    let (_, before) = project.builds();
    project.write("mine.uw", OVERRIDES);
    let (_, after) = project.builds();
    project.plays(
        "run try_all
expect $much = 5
expect $amount = 1
expect $centers_ = 77
expect $before_ > 0
expect $before_ < 77
expect $wage = 1001
expect $found = 1
expect $lost = 2
expect $whose = Nords
",
    );
    // saves count on the numbers of the procedures: each has the one it had
    let scripts = |files: &BTreeMap<String, String>| files["scripts.txt"].lines().filter(|line| line.ends_with(" -1")).map(|line| line.trim_end_matches(" -1").to_owned()).collect::<Vec<_>>();
    let (before, after) = (scripts(&before), scripts(&after));
    assert_eq!(before, after[..before.len()]);

    // without it nothing is left of the game's own
    project.write("mine.uw", "var seen: integer;\n\noverride procedure ChangeTroopRenown;\nbegin\n  inc(seen);\nend;\n\nprocedure TryIt;\nbegin\n  ChangeTroopRenown(Player, 5);\nend;\n");
    let (_, files) = project.builds();
    assert!(!files["scripts.txt"].contains("the_games_"), "the old lines are there, and nobody calls them");
    project.plays("run try_it\nexpect $seen = 1\n");

    // what is wrong is said with what to write
    for (text, said) in [
        ("override function GetTroopItemAmount(who);\nbegin\n  result := 1;\nend;\n", "`override procedure GetTroopItemAmount(troopNo, itemNo);`"),
        ("override procedure ChangeTroopRenow;\nbegin\nend;\n", "ChangeTroopRenown"),
        ("procedure TryThat;\nbegin\n  inherited;\nend;\n", "override"),
        ("override procedure ChangeTroopRenown;\nbegin\n  Playr.gold := 1;\nend;\n", "line 3"),
    ] {
        let told = project.refused(text);
        assert!(told.contains("wrong.uw") && told.contains(said), "{text}\n{told}");
    }
}

/// What is said with `after` comes whatever ended the lines before it, and whoever called gets the answer it got.
const AFTERS: &str = "var
  ran, first, second_, calls, amount, centers_, no, answer, wage, whose: integer;
  town: Party;

function Busy: integer;
begin
  inc(calls);
  result := 555;
end;

// `exit` ends the one that takes the game's place, not what comes after
override procedure ChangeTroopRenown(who, much);
begin
  require much <> 2;
  if much = 1 then
    exit;
  inc(ran);
end;

extend procedure ChangeTroopRenown after;
begin
  inc(first);
  if first = 100 then
    exit;
  inc(calls);
end;

extend procedure ChangeTroopRenown before;
begin
  inc(second_);
  require second_ > 1000;
  inc(second_);
end;

// its answer stays
extend procedure GetTroopItemAmount after;
begin
  answer := Busy;
end;

// and can be changed
extend function GameGetTroopWage after;
begin
  answer := Busy;
  result := result * 10;
  answer := Busy;
end;

// `return` hands on what it says, and a variable may be called as it likes
extend function GetNumberOfHeroCenters after;
var
  uwAnswer: integer;
begin
  uwAnswer := 3;
  answer := Busy;
  return result + uwAnswer;
end;

// one that may say no still does, and only then
extend procedure CfSelectRandomTownWithFaction after;
begin
  inc(ran, 100);
  answer := Busy;
end;

procedure TryAll;
begin
  ChangeTroopRenown(Player, 1);
  ChangeTroopRenown(Player, 3);
  amount := GetTroopItemAmount(Player, ManualOfArms);
  wage := GameGetTroopWage(Looter, 0);
  centers_ := GetNumberOfHeroCenters(Player);
  if CfSelectRandomTownWithFaction(Outlaws) then
    no := 1
  else
    no := 2;
  town := CfSelectRandomTownWithFaction(Swadia);
  whose := town.faction;
end;

// a condition that fails outside all blocks ends it, and whoever called it, as it did
procedure TryNo;
begin
  ChangeTroopRenown(Player, 2);
  inc(ran, 1000);
end;
";

#[test]
fn after_runs_on_every_way_out() {
    let Some(project) = Project::new("after") else { return };
    project.write("mine.uw", AFTERS);
    project.builds();
    project.plays(
        "run try_all
expect $first = 2
expect $ran = 201
expect $amount = 0
expect $wage = 10
expect $centers_ = 3
expect $no = 2
expect $whose = Swadia
run try_no
expect $first = 3
expect $second_ = 3
expect $ran = 201
",
    );
}

/// The number of a menu's option is counted by nobody but the order on the screen; the others stay as they were.
#[test]
fn an_option_goes_and_the_others_keep_their_place() {
    let Some(project) = Project::new("option") else { return };
    let options = |files: &BTreeMap<String, String>| {
        let line = files["menus.txt"].lines().skip_while(|line| !line.starts_with("menu_camp ")).nth(1).expect("the menu has options").to_owned();
        line.split_whitespace().filter(|word| word.starts_with("mno_")).map(str::to_owned).collect::<Vec<_>>()
    };
    let (_, before) = project.builds();
    let all = options(&before);
    project.write(
        "mine.uw",
        "extend menu Camp;
begin
  remove option campAction;
  replace option campWaitHere 'Sleep.' do
    Player.gold := 4321;
end;

extend mission LeadCharge;
begin
  remove on tabPressed;
end;
",
    );
    let (_, after) = project.builds();
    let left: Vec<String> = all.iter().filter(|name| *name != "mno_camp_action").cloned().collect();
    assert_eq!(options(&after), left);
    project.plays("menu camp\npick Sleep\nexpect gold = 4321\n");
    let tabs = |files: &BTreeMap<String, String>| {
        let text = &files["mission_templates.txt"];
        let from = text.find("mst_lead_charge ").expect("the mission");
        let mission = &text[from..text[from + 4..].find("\nmst_").map_or(text.len(), |at| from + 4 + at)];
        mission.lines().filter(|line| line.starts_with("-21.000000 ")).count()
    };
    assert_eq!((tabs(&before), tabs(&after)), (1, 0));

    for (text, said) in [
        ("extend menu Camp;\nbegin\n  remove option campWaitHer;\nend;\n", "did you mean `option campWaitHere`?"),
        ("extend menu Camp;\nbegin\n  replace option sleep 'Sleep.' do\n    Town.jump;\nend;\n", "camp.uw"),
        ("extend mission LeadCharge;\nbegin\n  remove on agentSpaw;\nend;\n", "`on agentSpawn`"),
        ("extend menu Camp;\nbegin\n  remove text;\nend;\n", "text := …;"),
        ("remove option campAction;\n", "extend menu"),
    ] {
        let told = project.refused(text);
        assert!(told.contains("wrong.uw") && told.contains(said), "{text}\n{told}");
    }
}

#[test]
fn two_mods_that_override_one_procedure_are_told() {
    let Some(project) = Project::new("two") else { return };
    // the game's own files are where the two are put together, and each mod is what `uw build` makes of it
    let keep = |to: &str| {
        let (_, files) = project.builds();
        let to = project.root.join(to);
        std::fs::create_dir_all(&to).expect("folder");
        files.iter().for_each(|(name, text)| std::fs::write(to.join(name), text).expect("write"));
        std::fs::write(to.join("module.ini"), "module_name = x\n").expect("write");
    };
    let mine = "override procedure ChangeTroopRenown;\nbegin\n  inherited;\nend;\n";
    keep("Modules/Native");
    project.write("mine.uw", mine);
    keep("First");
    project.write("mine.uw", "override procedure ChangeTroopRenown(who, much);\nbegin\n  message('{much}');\nend;\n");
    keep("Second");
    project.write("mine.uw", "extend procedure ChangeTroopRenown after;\nbegin\n  inc(Player.gold);\nend;\n");
    keep("Third");
    let join = |name: &str, with: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(["new", name, "--from", "First", "--with", with]).env("UW_ATLAS", &project.atlas).env("UW_MODULES", project.root.join("Modules")).current_dir(&project.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    let (ok, said) = join("both", "Second");
    assert!(!ok && said.contains("`ChangeTroopRenown`") && said.contains("First") && said.contains("Second") && said.contains("extend procedure … after;"), "{said}");
    let (ok, said) = join("other", "Third");
    assert!(ok, "{said}");

    project.write("mine.uw", mine);
    // the same in two files of one mod
    let told = project.refused(mine);
    assert!(told.contains("mine.uw") && told.contains("wrong.uw") && told.contains("ChangeTroopRenown"), "{told}");
    // one that takes its place and one that only adds go together
    project.write("more.uw", "extend procedure ChangeTroopRenown after;\nbegin\n  inc(Player.gold);\nend;\n");
    project.builds();
}

#[test]
fn what_uses_a_removed_thing_is_named() {
    let Some(project) = Project::new("removed") else { return };
    let (_, before) = project.builds();
    // the mod's own file and the game's, each with its line
    let told = project.refused("remove item ManualOfArms;\n\nfunction HasIt: integer;\nbegin\n  result := GetTroopItemAmount(Player, ManualOfArms);\nend;\n");
    assert!(told.contains("wrong.uw: line 5") && told.contains("ManualOfArms"), "{told}");
    assert!(told.lines().any(|line| line.contains(".uw: line ") && line.contains("functions") && !line.contains("/wrong.uw: line ")), "{told}");

    let told = project.refused("remove menu CampCheat;\n");
    assert!(told.contains("camp.uw: line ") && told.contains("CampCheat"), "{told}");
    // gone where it was used too: the menu goes, and every other keeps its number
    project.write("mine.uw", "remove menu CampCheat;\n\nextend menu Camp;\nbegin\n  remove option campCheat;\nend;\n");
    let (_, after) = project.builds();
    let (before, after) = (records(&before, "menus.txt", "menu_"), records(&after, "menus.txt", "menu_"));
    assert_eq!(before.len(), after.len());
    let other: Vec<usize> = (0..before.len()).filter(|n| before[*n] != after[*n]).collect();
    assert_eq!(other.iter().map(|n| before[*n].as_str()).collect::<Vec<_>>(), ["menu_camp_cheat"]);

    // what the engine itself counts on stays
    for (text, said) in [("remove troop Player;\n", "engine"), ("remove animation StandStaff;\n", "engine"), ("remove menu CampActon;\n", "`CampAction`")] {
        let told = project.refused(text);
        assert!(told.contains("wrong.uw") && told.contains(said), "{text}\n{told}");
    }
}

/// Prices, wars and towns are kept by a kingdom's place among the kingdoms: it stays there, with no land and no lords,
/// and the build says how. What it says is what is played here.
#[test]
fn a_kingdom_can_be_taken_out() {
    let Some(project) = Project::new("kingdom") else { return };
    for (text, said) in [
        ("remove kingdom Nords;\n", "Nords.state := factionState.defeated;"),
        ("remove town Sargoth;\n", "GiveCenterToFaction(Sargoth, Other);"),
        ("remove troop KingRagnar;\n", "KingRagnar.occupation := occupation.inactive;"),
    ] {
        let told = project.refused(text);
        assert!(told.contains("wrong.uw: line 1") && told.contains(said), "{text}\n{told}");
        assert!(told.matches("wrong.uw: line").count() == 1, "one line says it: {told}");
    }
    let told = project.refused("remove kingdom Nords;\n");
    let write = told.split_once("write `").and_then(|(_, rest)| rest.split_once('`')).expect("what to write").0.replace("Other", "Swadia");
    project.write(
        "mine.uw",
        &format!(
            "var places, lords_, lost, over: integer;

{write}

procedure Count;
begin
  places := 0;
  lords_ := 0;
  over := 0;
  for place in centers where place.faction = Nords do
    inc(places);
  for lord in activeNpcs where lord.faction = Nords do
    inc(lords_);
  if Nords.state = factionState.defeated then
    over := 1;
end;
"
        ),
    );
    project.builds();
    let count = "run count\nexpect $places = 0\nexpect $lords_ = 0\nexpect $over = 1\n";
    project.plays(&format!("{count}wait 30 days\n{count}"));
    let (ok, text) = project.uw(&["test", "modum", "--days", "30"]);
    assert!(ok && text.contains("The robot found nothing wrong in what you wrote."), "{text}");
}
