//! `uw play` without the game: parties that hunt each other and the player, and missions that are played through, not
//! only won or lost. What is held here is that the mod's own code runs as it should; how a fight or a chase goes is a
//! rough model of `uw play`, and says nothing about the game. Runs where the game's atlas is.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const YARD: &str = r#"// A yard to try a mission in: F heals, the wounds close by themselves, every man down counts.

var
  menDown: integer;
  breaths: integer;

extend menu Camp;
begin
  option GoToTheYard 'Go to the yard.' do
  begin
    menDown := 0;
    breaths := 0;
    arenaScene := Praven.arena;
    arenaScene.modifyVisitors();
    game.resetVisitors();
    game.visitor(0, Player);
    game.visitors(16, ArenaTrainingFighter_1, 2);
    mission.jump := mission.yardFight;
    arenaScene.jump();
    screen.mission();
  end;
end;

mission YardFight;
begin
  flags := [arenaFight];
  missionType := -1;
  description := 'The yard.';

  spawn 0 [visitorSource, team_0] outfit [overrideAll] ai [startAlarmed] items [practiceSword];
  spawn 16 [visitorSource, team_1] outfit [overrideAll] ai [startAlarmed] items [practiceSword];

  every frame when key.f.clicked do
  begin
    me := game.playerAgentNo;
    me.hitPoints := 100;
    message('You catch your breath.');
  end;

  every 2 seconds do
    inc(breaths);

  on AgentKilledOrWounded(dead, killer) do
  begin
    if killer = game.playerAgentNo then
      inc(menDown);
  end;

  every 1 second delay 2 once when game.numActiveTeamsLe(1) do
    mission.finish();
end;
"#;

const COURT: &str = r#"// The same yard with more to it: J raises the shield as long as it is held, K frightens the nearest man, L calls for
// more, and who wants to leave is asked.

var
  shieldUp: boolean;
  coward: Agent;
  scared: boolean;
  farBefore: integer;
  ranAway: boolean;

function FarFromMe(who: Agent): integer;
begin
  pos1 := who.position;
  pos2 := game.playerAgentNo.position;
  return pos1.distanceTo(pos2);
end;

extend menu Camp;
begin
  option GoToTheCourt 'Go to the court.' do
  begin
    arenaScene := Praven.arena;
    arenaScene.modifyVisitors();
    game.resetVisitors();
    game.visitor(0, Player);
    game.visitors(16, ArenaTrainingFighter_1, 2);
    mission.jump := mission.courtFight;
    arenaScene.jump();
    screen.mission();
  end;
end;

mission CourtFight;
begin
  flags := [arenaFight];
  missionType := -1;
  description := 'The court.';

  spawn 0 [visitorSource, team_0] outfit [overrideAll] ai [startAlarmed] items [practiceSword];
  spawn 16 [visitorSource, team_1] outfit [overrideAll] ai [startAlarmed] items [practiceSword];

  every frame do
    if key.j.isDown then
      shieldUp := true
    else
      shieldUp := false;

  every frame when key.k.clicked do
  begin
    for one in agents where one.isHuman and one <> game.playerAgentNo do
      coward := one;
    farBefore := FarFromMe(coward);
    coward.startRunningAway;
    scared := true;
  end;

  every 1 second when scared do
    if FarFromMe(coward) > farBefore + 100 then
      ranAway := true;

  every frame when key.l.clicked do
    Mission(1).entryAddReinforcements(2);

  on tabPressed do
    dialog.ask('Leave the court?');

  on questionAnswered do
  begin
    require trigger.param_1 = 0;
    message('You leave the court.');
    mission.finish();
  end;
end;
"#;

const AMBUSH: &str = r#"// Robbers on the road, many enough for a caravan and for a player alone.

var
  robbers: Party;

partyTemplate RoadRobbers;
begin
  name := 'Road Robbers';
  partyFlags := (icon: iconAxeman);
  faction := Outlaws;
  personality := (courage: 9; aggressiveness: 9);
  stacks := [(Looter, 40, 40)];
end;

procedure Ambush(prey: Party);
begin
  game.spawnRadius := 2;
  prey.spawnAround(RoadRobbers);
  robbers := result;
end;

procedure AmbushTheCaravan;
begin
  Ambush(myCaravan);
end;

procedure AmbushMe;
begin
  Ambush(MainParty);
end;

var
  lookedAt: integer;
  myCourage: integer := 60;

hud Courage over LeadCharge;
begin
  bar myCourage from 0 to 100 at (40, 60) size (200, 18) color green;
  every 1 seconds do
    inc(lookedAt);
end;
"#;

const LATER: &str = r#"// What happens later: on the map by the hour, in a fight by the second.

var
  owed, turns, sum: integer;
  told, two, five, steps, loops, late, called, answered: integer;

procedure Promise(who: Troop; much: integer);
begin
  after 3 days do
  begin
    who.gold := who.gold + much;
    inc(owed, much);
    message('{who.name} is paid {much}.');
  end;
  after 1 day do inc(told);
end;

procedure PromiseTwo;
begin
  Promise(Troop.knight_1_1, 500);
  Promise(Troop.knight_1_2, 70);
end;

procedure CountSlowly;
var
  n, all: integer;
begin
  for n := 1 to 5 do
  begin
    if n = 4 then break;
    if n = 2 then
    begin
      wait 2 hours;
      continue;
    end;
    wait 1 hour;
    inc(turns);
    all := all + n;
  end;
  sum := all;
end;

procedure PromiseTooMany;
var
  n: integer;
begin
  for n := 1 to 40 do
    after 1 hour do inc(turns);
end;

procedure InAnyFight(much: integer);
begin
  wait 1 second;
  inc(called, much);
end;

mission SlowFight;
begin
  flags := [arenaFight];
  missionType := -1;
  description := 'The slow yard.';

  spawn 0 [visitorSource, team_0] outfit [overrideAll] ai [startAlarmed] items [practiceSword];
  spawn 16 [visitorSource, team_1] outfit [overrideAll] ai [startAlarmed] items [practiceSword];

  every frame when key.f.clicked do
  begin
    steps := 1;
    after 2 seconds do inc(two);
    after 5 seconds do inc(five);
    wait 1.5 seconds;
    steps := 2;
    while loops < 3 do
    begin
      wait 1 second;
      inc(loops);
    end;
    steps := 3;
  end;

  every frame when key.g.clicked do
    after 30 seconds do inc(late);

  every frame when key.k.clicked do
  begin
    InAnyFight(3);
    InAnyFight(4);
  end;

  on agentKilledOrWounded(dead, killer) do
  begin
    if not dead.isHuman then exit;
    wait 1 second;
    if dead.isHuman then inc(answered);
  end;
end;

extend menu Camp;
begin
  option GoToTheSlowYard 'Go to the slow yard.' do
  begin
    arenaScene := Praven.arena;
    arenaScene.modifyVisitors();
    game.resetVisitors();
    game.visitor(0, Player);
    game.visitors(16, ArenaTrainingFighter_1, 2);
    mission.jump := mission.slowFight;
    arenaScene.jump();
    screen.mission();
  end;
end;
"#;

/// One mod for all of these: the caravan and the challenge that come with UW, and the two above.
/// One for each: in a menu, in a talk and on a screen.
const EACH: &str = r#"var
  guests: list[20] of Troop;
  marks: array[1..3, 1..3] of integer;

procedure GiveTwo;
begin
  Suno.lord := Player;
  Tihr.lord := Player;
end;

procedure Invite;
begin
  guests.add(Ymira);
  guests.add(Rolf);
end;

menu Riders;
begin
  text := 'Where to?';
  option for place in towns 'To {place.name}.' do
  begin
    message('Off to {place.name}.');
    Riders.jump;
  end;
  option for place in towns where place.lord = Player 'My {place.name}.' do
    message('Mine is {place.name}.');
  option 'Back.' do Town.jump;
end;

talk tavernkeeperTalk;
begin
  reply for guest in guests 'Where is {guest.name}?' do
  begin
    say '{guest.name} left.';
    reply 'Pity.' do message('Farewell, {guest.name}.');
  end;
  reply 'Am I rich?' do
  begin
    case Player.gold of
      0..99: say 'No.';
      100..999, 1234: say 'You will do.';
    else
      say 'Very.';
    end;
    reply 'I see.';
  end;
end;

screen Marks;
begin
  for row := 1 to 3 do
    for n := 1 to 3 do
      link '{row}{n} is {marks[row, n]}' at (100 + n * 90, 300 + row * 40) do inc(marks[row, n]);
  for place in towns do
    if place.lord = Player then
      button '{place.name}' at (500, 100 + place.lord * 3) do message('{place.name}!')
    else
      label '{place.name} of others' at (700, 100);
  button 'Done' do close;
end;

extend menu Camp;
begin
  option 'Riders.' do Riders.jump;
  option 'Marks.' do Marks.start;
end;
"#;

fn modum() -> Option<&'static (PathBuf, PathBuf)> {
    static MOD: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    MOD.get_or_init(|| {
        let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
        if !atlas.is_file() {
            eprintln!("skipped: no atlas at {}", atlas.display());
            return None;
        }
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("play_alive");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        for args in [&["new", "modum"][..], &["add", "caravan", "--mod", "modum"], &["add", "challenge", "--mod", "modum"]] {
            let (ok, text) = uw(&root, &atlas, args);
            assert!(ok, "{args:?}: {text}");
        }
        std::fs::write(root.join("modum/yard.uw"), YARD).expect("write");
        std::fs::write(root.join("modum/court.uw"), COURT).expect("write");
        std::fs::write(root.join("modum/ambush.uw"), AMBUSH).expect("write");
        std::fs::write(root.join("modum/later.uw"), LATER).expect("write");
        std::fs::write(root.join("modum/each.uw"), EACH).expect("write");
        let (ok, text) = uw(&root, &atlas, &["check", "modum"]);
        assert!(ok, "{text}");
        Some((root, atlas))
    })
    .as_ref()
}

fn uw(root: &Path, atlas: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", atlas).current_dir(root).output().expect("uw runs");
    (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// Plays `script`, whose expectations have to hold; what was shown, without the time it took to load.
fn plays(name: &str, script: &str) -> Option<String> {
    let (root, atlas) = modum()?;
    std::fs::write(root.join(name), script).expect("write");
    let (ok, text) = uw(root, atlas, &["play", "modum", "--script", name]);
    assert!(ok, "{name}:\n{text}");
    Some(text.lines().filter(|line| !line.starts_with("Loaded") && !line.starts_with("New game")).collect::<Vec<_>>().join("\n"))
}

#[test]
fn a_caravan_is_chased_and_taken_on_the_road() {
    let script = "set gold 2000
go praven
pick \"Fit out a caravan\"
leave
wait 5 hours
expect $onTheRoad = 1
run AmbushTheCaravan
wait 4 days
expect $onTheRoad = 0
expect text \"Word comes that your caravan was taken\"
";
    let Some(first) = plays("caravan.play", script) else { return };
    // the same seed, the same game
    let again = plays("caravan_again.play", script);
    assert_eq!(Some(first), again);
}

#[test]
fn in_peace_nobody_hunts() {
    let script = "peace on\nset gold 2000\ngo praven\npick \"Fit out a caravan\"\nleave\nwait 5 hours\nrun AmbushTheCaravan\nwait 4 days\nexpect $onTheRoad = 1\n";
    let _ = plays("peace.play", script);
}

#[test]
fn robbers_catch_the_player_on_the_road_and_not_in_a_town() {
    let town = "go praven\nleave\nrun AmbushMe\nwait 5 hours\nexpect no text \"catches up with you\"\n";
    if plays("in_town.play", town).is_none() {
        return;
    }
    let road = "set gold 2000
go praven
pick \"Fit out a caravan\"
leave
wait 5 hours
go $myCaravan
leave
run AmbushMe
wait 5 hours
expect text \"Road Robbers catches up with you\"
";
    let shown = plays("on_the_road.play", road).expect("the atlas is there");
    assert!(shown.contains("(stopped after"), "{shown}");
}

#[test]
fn the_fight_of_the_challenge_is_fought() {
    let script = "set gold 100
go praven
pick \"Ask in the arena\"
pick \"Step into the ring\"
expect enemies = 2
expect health of player = 100
press tab
expect text \"Do you give up?\"
answer no
hit enemy 200
expect enemies = 1
hit enemy 200
expect enemies = 0
expect kills = 2
fight
expect text \"The crowd shouts your name.\"
pick \"Take your 100 denars.\"
expect gold = 200
pick \"Ask in the arena\"
pick \"Step into the ring\"
hit player 200
expect health of player = 0
wait 10 seconds
expect text \"You wake on a bench\"
expect RingFight.won = 0
pick \"Limp back\"
pick \"Ask in the arena\"
pick \"Step into the ring\"
press tab
answer yes
expect text \"You wake on a bench\"
";
    let Some(shown) = plays("challenge.play", script) else { return };
    // the scene of the arena, and not a menu that happens to have its number
    assert!(shown.contains("_arena (mt_ring_fight)"), "{shown}");
    // blows of the model, until one side is down
    let fought = plays("fought.play", "go praven\npick \"Ask in the arena\"\npick \"Step into the ring\"\nfight\nexpect menu = challenge_over\n").expect("the atlas is there");
    assert!(fought.contains(" is down, by "), "{fought}");
}

#[test]
fn a_key_a_clock_and_hit_points_of_a_mission_are_tried() {
    let script = "menu Camp
pick \"Go to the yard.\"
expect enemies = 2
hit player 25
expect health of player < 40
press f
expect health of player = 100
expect text \"You catch your breath.\"
wait 5 seconds
expect $breaths >= 2
expect $breaths <= 3
hit enemy 200
expect enemies = 1
expect $menDown = 1
hit enemy 200
wait 4 seconds
expect text \"by its own triggers\"
expect menu = camp
";
    let Some(shown) = plays("yard.play", script) else { return };
    assert!(shown.contains("By a rough model"), "{shown}");
}

#[test]
fn a_held_key_a_fleeing_man_more_men_and_a_question_are_tried() {
    let script = "menu Camp
pick \"Go to the court.\"
hold j
wait 2 seconds
expect $shieldUp = 1
release j
expect $shieldUp = 0
expect enemies = 2
press l
wait 1 seconds
expect enemies = 4
press k
expect $ranAway = 0
wait 5 seconds
expect $ranAway = 1
press tab
expect text \"Leave the court?\"
answer no
expect enemies = 4
expect no text \"You leave the court.\"
press tab
answer yes
expect text \"You leave the court.\"
expect menu = camp
";
    plays("court.play", script);
}

#[test]
fn a_battle_of_the_game_brings_in_those_who_wait() {
    // thirty-nine robbers, of whom twelve are there at first
    let mut script = "run AmbushMe\ngo $robbers\n1\nmenu simple_encounter\n1\nexpect enemies = 12\n".to_owned();
    script += &"hit enemy 200\n".repeat(11);
    script += "expect enemies = 1\nwait 15 seconds\nexpect enemies > 1\n";
    plays("battle.play", &script);
}

#[test]
fn a_hud_is_there_in_the_battle_and_comes_back() {
    let mut battle = "run AmbushMe\ngo $robbers\n1\nmenu simple_encounter\nexpect $lookedAt = 0\n1\n".to_owned();
    battle += &"hit enemy 200\n".repeat(11);
    battle += "wait 3 seconds\nexpect $lookedAt >= 2\n";
    // the game shows one thing at a time: once the orders took its place and are closed, it is there again
    let script = format!("{battle}do presentation_set_duration 0\nset $lookedAt 0\nwait 3 seconds\nexpect $lookedAt >= 2\n");
    plays("hud.play", &script);
}

#[test]
fn later_comes_at_its_hour() {
    plays("later.play", "run PromiseTwo\nwait 23 hours\nexpect $told = 0\nwait 2 hours\nexpect $told = 2\nwait 45 hours\nexpect $owed = 0\nwait 3 hours\nexpect $owed = 570\n");
}

#[test]
fn two_of_one_kind_do_not_mix() {
    let script = "run PromiseTwo\nwait 5 hours\nrun PromiseTwo\nwait 80 hours\nexpect $owed = 1140\nexpect text \"is paid 500.\"\nexpect text \"is paid 70.\"\n";
    plays("later_two.play", script);
}

#[test]
fn what_waits_is_in_the_save() {
    let script = "wait 1 hour\nsave\nrun PromiseTwo\nwait 80 hours\nexpect $owed = 570\nload\nexpect $owed = 0\nwait 80 hours\nexpect $owed = 0\nrun PromiseTwo\nsave\nwait 10 hours\nload\nwait 74 hours\nexpect $owed = 570\n";
    plays("later_saved.play", script);
}

#[test]
fn a_loop_that_waits_goes_on_where_it_was() {
    plays("later_loop.play", "run CountSlowly\nexpect $turns = 0\nwait 2 hours\nexpect $turns = 1\nexpect $sum = 0\nwait 6 hours\nexpect $turns = 2\nexpect $sum = 4\n");
}

#[test]
fn more_than_there_is_room_for_is_told() {
    let Some(shown) = plays("later_many.play", "run PromiseTooMany\nwait 3 hours\nexpect $turns = 32\n") else { return };
    assert!(shown.contains("a list had no place for this"), "{shown}");
}

const SLOW: &str = "menu Camp\npick \"Go to the slow yard.\"\n";

#[test]
fn a_scene_told_in_steps() {
    let script = "press f\nexpect $steps = 1\nexpect $two = 0\nwait 1 second\nexpect $steps = 1\nwait 1 second\nexpect $steps = 2\nwait 1 second\nexpect $two = 1\nexpect $five = 0\nexpect $loops < 3\nwait 3 seconds\nexpect $loops = 3\nexpect $steps = 3\nexpect $five = 1\nexpect $two = 1\n";
    plays("steps.play", &format!("{SLOW}{script}"));
    plays("steps_any.play", &format!("{SLOW}press k\nexpect $called = 0\nwait 2 seconds\nexpect $called = 7\nhit enemy 200\nexpect $answered = 0\nwait 2 seconds\nexpect $answered = 1\n"));
}

#[test]
fn what_waits_ends_with_the_fight() {
    let out = "leave\nmenu Camp\n";
    plays("over.play", &format!("{SLOW}press g\n{out}pick \"Go to the slow yard.\"\nwait 40 seconds\nexpect $late = 0\npress g\nwait 31 seconds\nexpect $late = 1\n"));
}

#[test]
fn a_menu_offers_each_town() {
    let first = "menu Riders\nexpect text \"1. To Sargoth.\"\nexpect text \"8. To Reyvadin.\"\nexpect no text \"Khudan\"\nexpect no text \"My \"\n";
    let next = "pick More\nexpect text \"1. To Khudan.\"\npick More\npick Shariz\nexpect text \"Off to Shariz.\"\npick More\nexpect text \"To Sargoth.\"\n";
    plays("each_menu.play", &format!("{first}{next}run GiveTwo\nmenu Riders\nexpect text \"My Tihr.\"\npick \"My Suno.\"\nexpect text \"Mine is Suno.\"\n"));
}

#[test]
fn a_talk_offers_each_thing() {
    let to = "talk town_1_tavernkeeper from tavernkeeper_talk\n";
    plays("each_talk.play", &format!("{to}expect no text \"Where is\"\nbye\nrun Invite\n{to}pick \"Where is Rolf?\"\nexpect text \"Rolf left.\"\npick Pity\nexpect text \"Farewell, Rolf.\"\nset gold 50\n{to}pick rich\nexpect text \"No.\"\nbye\nset gold 1234\n{to}pick rich\nexpect text \"You will do.\"\nbye\nset gold 1235\n{to}pick rich\nexpect text \"Very.\"\n"));
}

#[test]
fn a_screen_draws_each_place() {
    let marks = "menu Camp\npick Marks\npick \"21 is 0\"\nexpect text \"21 is 1\"\nexpect text \"12 is 0\"\npick \"33 is 0\"\nexpect text \"33 is 1\"\n";
    plays("each_screen.play", &format!("run GiveTwo\n{marks}pick Suno\nexpect text \"Suno!\"\nexpect text \"Praven of others\"\n"));
}
