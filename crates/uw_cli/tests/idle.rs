//! A line that would do nothing in the game is not taken in silence. Runs where the game's atlas is; elsewhere each test
//! says on stderr that it tried nothing.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Mod {
    root: PathBuf,
    atlas: PathBuf,
}

impl Drop for Mod {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Mod {
    fn new(name: &str) -> Option<Mod> {
        let atlas = std::env::var_os("UW_ATLAS").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json"));
        if !atlas.is_file() {
            // written past the test's own capture, so that it is seen without `--nocapture` too
            let _ = writeln!(std::io::stderr(), "\nSKIPPED, NOTHING WAS TRIED: idle `{name}` needs the game's atlas, and there is none at {}", atlas.display());
            return None;
        }
        let root = std::env::temp_dir().join(format!("uw-idle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        let made = Mod { root, atlas: std::fs::canonicalize(atlas).expect("atlas") };
        let (ok, text) = made.uw(&["new", "modum"]);
        assert!(ok, "{text}");
        Some(made)
    }

    fn uw(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).current_dir(&self.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    /// Whether it builds, and what is said.
    fn build(&self, text: &str) -> (bool, String) {
        std::fs::write(self.root.join("modum/mine.uw"), text).expect("write");
        self.uw(&["build", "modum", "--no-install"])
    }

    /// The lines of the fight `mst_lead_charge` that run at the moment `code`.
    fn at(&self, code: &str) -> String {
        let built = std::fs::read_to_string(self.root.join("target/uw-build/modum/staging/out/mission_templates.txt")).expect("built");
        let mission = built.split("\nmst_").find(|mission| mission.starts_with("lead_charge ")).expect("the field battle");
        mission.lines().filter(|line| line.starts_with(code)).collect::<Vec<_>>().join("\n")
    }

    /// The operations of a procedure.
    fn script(&self, name: &str) -> String {
        let scripts = std::fs::read_to_string(self.root.join("target/uw-build/modum/staging/out/scripts.txt")).expect("built");
        scripts.lines().skip_while(|line| line.split_whitespace().next() != Some(name)).nth(1).expect(name).trim_end().to_owned()
    }

    /// Each of these is a mistake, told in these words.
    fn refuses(&self, all: &[(String, &str)]) {
        for (what, said) in all {
            let (ok, text) = self.build(what);
            assert!(!ok && text.contains(said), "wanted: {said}\n{what}\n{text}");
        }
    }
}

/// The first local of a block, and `reg0`, as the built files have them.
const LOCAL: u64 = 1224979098644774912;
const REG0: u64 = 72057594037927936;

fn hit(what: &str) -> String {
    format!("extend mission LeadCharge;\nbegin\n  on agentHit(victim, attacker, damage) {what}\nend;\n")
}

fn killed(what: &str) -> String {
    format!("extend mission LeadCharge;\nbegin\n  on agentKilledOrWounded(dead, killer) {what}\nend;\n")
}

fn extended(name: &str, what: &str) -> String {
    format!("extend function {name};\nbegin\n  {what}\nend;\n")
}

/// The engine reads the trigger's result, never the name the mod gave the value.
#[test]
fn a_changed_blow_reaches_the_game() {
    let Some(here) = Mod::new("blow") else { return };
    let damage = LOCAL + 2;
    for (what, handed) in [
        ("do damage := damage * 2;", format!(" 2122 3 {damage} {damage} 2 2075 1 {damage} ")),
        ("do if damage > 10 then inc(damage, 5);", format!(" 2105 2 {damage} 5 2075 1 {damage} 3 0 ")),
        ("do result := 5;", " 2075 1 5 ".to_owned()),
        ("when damage > 5 do damage := 0;", format!(" 2133 2 {damage} 0 2075 1 {damage} ")),
        // the engine's own operations change it as well
        ("do val_mul(damage, 2);", format!(" 2107 2 {damage} 2 2075 1 {damage} ")),
        ("do store_random_in_range(damage, 1, 10);", format!(" 2136 3 {damage} 1 10 2075 1 {damage} ")),
        ("do agent_get_slot(damage, attacker, 5);", format!(" 525 3 {damage} {} 5 2075 1 {damage} ", LOCAL + 1)),
        ("do store_random_in_range(result, 1, 10);", format!(" 2136 3 {REG0} 1 10 2075 1 {REG0} ")),
    ] {
        let (ok, text) = here.build(&hit(what));
        assert!(ok, "{what}\n{text}");
        assert!(here.at("-28.0").contains(&handed), "{what}: {handed}\n{}", here.at("-28.0"));
    }
    // read by hand, as the game's own text does it
    let by_hand = "extend mission LeadCharge;\nbegin\n  on agentHit do\n  begin\n    damage := trigger.param_3;\n    damage := damage * 2;\n  end;\nend;\n";
    let (ok, text) = here.build(by_hand);
    assert!(ok, "{text}");
    assert!(here.at("-28.0").contains(&format!(" 2122 3 {LOCAL} {LOCAL} 2 2075 1 {LOCAL} ")), "{}", here.at("-28.0"));
    // only looked at, or handed over in the modder's own words: nothing is added
    for (what, times) in [("do if damage > 5 then message('ouch');", 0), ("do begin attacker := trigger.param_3; attacker := attacker * 2; game.triggerResult := attacker; end;", 1)] {
        let (ok, text) = here.build(&hit(what));
        assert!(ok && !here.at("-28.0").is_empty(), "{what}\n{text}");
        assert_eq!(here.at("-28.0").matches(" 2075 ").count(), times, "{what}\n{}", here.at("-28.0"));
    }
}

#[test]
fn a_change_that_does_nothing_is_a_mistake() {
    let Some(here) = Mod::new("nothing") else { return };
    let no_result = "the game asks for no `result` at this moment, so giving one does nothing; to keep a number for later lines, tell a variable: `var n: integer;`";
    let line = |n: usize| format!("line {n}: {no_result}");
    let [three, four, five, one] = [3, 4, 5, 1].map(line);
    here.refuses(&[
        (hit("do\n  begin\n    message('a');\n    victim := none;\n  end;"), "line 6: `victim` is value 1 of what the game tells you here, and changing it does nothing; what the game takes back here is `damage`"),
        (hit("do\n  begin\n    val_add(victim, 1);\n    message('a');\n  end;"), "line 5: `victim` is value 1"),
        (hit("once when damage > 5 do damage := 0;"), "ask with `if` inside it"),
        (killed("do killer := none;"), "line 3: `killer` is value 2 of what the game tells you here, and changing it does nothing"),
        ("on agentKilledOrWounded(dead, killer) do\n  message('x');\n".to_owned(), "line 1: nobody would hear of `on agentKilledOrWounded` here, on the map; it is said inside a fight: `extend mission LeadCharge;"),
        // wherever it stands
        (killed("do result := 1;"), three.as_str()),
        (killed("do\n  begin\n    result := 1;\n    message('x');\n  end;"), five.as_str()),
        (killed("do\n    if dead = killer then result := 1 else message('x');"), four.as_str()),
        // an operation by its name, and the word of the engine, are the same mistake
        (killed("do val_add(result, 5);"), three.as_str()),
        (killed("do assign(result, 5);"), three.as_str()),
        (killed("do store_random_in_range(result, 1, 5);"), three.as_str()),
        (killed("do game.triggerResult := 5;"), three.as_str()),
        (killed("do game.resultString := 'x';"), three.as_str()),
        // read only after it was given another value, or in the other branch
        (killed("do\n  begin\n    result := 1;\n    result := 2;\n    message('{result}');\n  end;"), five.as_str()),
        ("every 3 hours do result := 1;\n".to_owned(), one.as_str()),
        (extended("GameOnDisembark", "result := 1;"), "line 3: the game asks `GameOnDisembark` for no `result`"),
    ]);
    // the header of the kit does not say that this one belongs to a fight
    let (ok, text) = here.build("on questionAnswered(a) do\n  message('{a}');\n");
    assert!(ok, "{text}");
    for right in [
        // the register itself may be filled for a text of the game's that shows it
        "do begin assign(reg0, 5); message('x'); end;",
        "do begin reg0 := 5; message('{reg0} left'); end;",
        // and `result` where something reads it: a text, another line, the next round of a loop
        "do begin result := 1; message('{result}'); end;",
        "do begin result := 5; if result > 3 then message('x'); end;",
        "do begin if dead = killer then result := 1; message('{result}'); end;",
        "do begin val_add(result, 5); message('{result}'); end;",
        // a procedure may read it, as some of the game's own do
        "do begin result := 5; ShowMultiplayerMessage(1, 0); end;",
        "do\n    for n := 1 to 3 do\n    begin\n      message('{result}');\n      result := n;\n    end;",
    ] {
        let (ok, text) = here.build(&killed(right));
        assert!(ok, "{right}\n{text}");
    }
}

/// The game's own text puts numbers into `result` only to show them, and such a line can be changed.
#[test]
fn a_line_of_the_games_own_can_be_changed() {
    let Some(here) = Mod::new("theirs") else { return };
    for (file, old, new) in [
        ("multiplayer_ccoop", "result := multiplayerCcoopEnemyRespawnSecs div 60;", "result := multiplayerCcoopEnemyRespawnSecs div 30;"),
        ("multiplayer_bt", "result := multiplayerRespawnPeriod;", "result := multiplayerRespawnPeriod + 1;"),
    ] {
        let path = here.root.join(format!("modum/missions/{file}.uw"));
        let before = std::fs::read_to_string(&path).expect("the game's own fight");
        assert!(before.contains(old), "{file}");
        std::fs::write(&path, before.replace(old, new)).expect("write");
    }
    let (ok, text) = here.uw(&["build", "modum", "--no-install"]);
    assert!(ok, "{text}");
}

/// A number and a text have two places in the engine, and it looks into one.
#[test]
fn an_answer_is_of_the_kind_the_game_asks_for() {
    let Some(here) = Mod::new("kinds") else { return };
    let number = "the game asks for a number here, and this is a text: write `result := 5;`";
    here.refuses(&[
        (extended("GameGetMoneyText", "result := 5;"), "line 3: the game asks for a text here, and this is a number: write `result := '5';`"),
        (extended("GameGetMoneyText", "result := Player.gold;"), "line 3: the game asks for a text here, and this is a number: write `result := '{Player.gold}';`"),
        (extended("GameGetSceneName", "result := 5;"), "write `result := '5';`"),
        (extended("GameGetMoneyText", "result := 'a' + 'b';"), "write `result := '…';`"),
        ("function GameGetPartySpeedMultiplier(p: Party): text;\nbegin\n  result := 'x';\nend;\n".to_owned(), "the game asks `GameGetPartySpeedMultiplier` for a number, not for a text: write `function GameGetPartySpeedMultiplier(…): integer;`"),
        (hit("do return damage * 2;"), "line 3: the answer to the game is given with `result` here: `result := damage * 2;`"),
        (extended("GameGetItemBuyPriceFactor", "result := 'lots';"), number),
        (hit("do result := 'x';"), number),
        ("function Foo: integer;\nbegin\n  result := 'x';\nend;\n".to_owned(), "line 3: `Foo` answers with a number, and this is a text; one that answers with a text says so: `function Foo: text;`"),
        ("function Foo: text;\nbegin\n  result := 5;\nend;\n".to_owned(), "line 3: a text is kept here, and this is a number: write it into a text, `'5'`"),
        ("function GameGetPartySpeedMultiplier(p: Party): integer;\nbegin\n  return 'fast';\nend;\n".to_owned(), number),
    ]);
    // what the mod told itself is known as well, and an operation by its name puts nothing else there
    let own = |body: &str| format!("var gg: integer;\n\nfunction Num: integer;\nbegin\n  result := 4;\nend;\n\n{body}");
    let text = "the game asks for a text here, and this is a number: write `result := '";
    let whole = "the game asks for a whole number here, and this is a fraction: write `";
    here.refuses(&[
        (own(&extended("GameGetMoneyText", "result := Num;")), text),
        (own(&extended("GameGetMoneyText", "result := gg;")), text),
        (own(&extended("GameGetSceneName", "result := Num;")), text),
        (own(&extended("GameGetSceneName", "result := gg;")), text),
        (extended("GameGetMoneyText", "result := playerHonor;"), text),
        (extended("GameGetSceneName", "n := 5; result := n;"), text),
        (extended("GameGetMoneyText", "result := 1.5;"), "write `result := '1.5';`"),
        (extended("GameGetMoneyText", "store_troop_gold(result, Player);"), "write `result := '…';`"),
        (extended("GameGetSceneName", "assign(result, 5);"), "write `result := '5';`"),
        (extended("GameGetSceneName", "assign(result, 'x');"), "the game asks for a text here"),
        (extended("GameGetMoneyText", "game.resultString := 5;"), "write `result := '5';`"),
        (extended("GameGetPartyPrisonerLimit", "assign(result, 'x');"), number),
        (extended("GameGetPartyPrisonerLimit", "result := 'x';"), number),
        (extended("GameGetPartyPrisonerLimit", "result := result * 1.5;"), "write `result := round("),
        (hit("do damage := 'x';"), "the game asks for a number here, and this is a text: write `damage := 5;`"),
        (hit("do assign(damage, 'x');"), "this is a text: write `damage := 5;`"),
        (hit("do game.triggerResult := 'x';"), number),
        (hit("do result := 1.5;"), "write `result := round(1.5);`"),
        (hit("do damage := damage * 1.5;"), "write `damage := round(damage * 1.5);`"),
        (hit("do game.triggerResult := 1.5;"), whole),
        ("function GameGetPartySpeedMultiplier(p: Party): integer;\nbegin\n  result := 1.5;\nend;\n".to_owned(), whole),
        ("function GameGetPartySpeedMultiplier(p: Party): real;\nbegin\n  result := 1.5;\nend;\n".to_owned(), "the game asks `GameGetPartySpeedMultiplier` for a whole number: write `function GameGetPartySpeedMultiplier(…): integer;`"),
    ]);
    // a number rounded, and a text put there by the operation of the engine
    for right in [hit("do damage := round(damage * 1.5);"), extended("GameGetMoneyText", "result := '{Player.gold}';"), extended("GameGetSceneName", "str_store_string(result, 'x');")] {
        let (ok, text) = here.build(&right);
        assert!(ok, "{right}\n{text}");
    }
}

#[test]
fn a_number_the_game_asks_for_reaches_it() {
    let Some(here) = Mod::new("number") else { return };
    let speed = |body: &str| format!("function GameGetPartySpeedMultiplier(p: Party): integer;\nbegin\n  {body}\nend;\n");
    for (body, handed) in [
        ("result := 150;", " 2075 1 150".to_owned()),
        ("return 150;", " 2075 1 150".to_owned()),
        ("result := 150; result := result * 2;", format!(" 2122 3 {REG0} {REG0} 2 2075 1 {REG0}")),
    ] {
        let (ok, text) = here.build(&speed(body));
        assert!(ok, "{body}\n{text}");
        let built = here.script("game_get_party_speed_multiplier");
        assert!(built.ends_with(&handed), "{body}: {handed}\n{built}");
    }
    // the kit says `reg0` of this one, and nothing of the trigger's result
    let (ok, text) = here.build("extend function GameGetCheatMode;\nbegin\n  result := 1;\nend;\n");
    assert!(ok, "{text}");
    let built = here.script("game_get_cheat_mode");
    assert!(built.contains(&format!(" 2133 2 {REG0} 1")) && !built.contains(" 2075 "), "{built}");
    // `result` there is the answer, not the game's own variable it is taken from
    assert!(!built.contains(" 2133 2 144115"), "{built}");
    // the game's answer is changed before it is given
    let (ok, text) = here.build(&extended("GameGetUpgradeCost", "result := result * 2;"));
    assert!(ok, "{text}");
    let built = here.script("game_get_upgrade_cost");
    let (before, answer) = built.rsplit_once(" 2075 1 ").expect("an answer");
    assert!(before.ends_with(&format!(" 2122 3 {answer} {answer} 2")), "{built}");
}

#[test]
fn what_nobody_asks_for_is_told() {
    let Some(here) = Mod::new("unasked") else { return };
    let (ok, text) = here.build("procedure Lost;\nvar a, b: integer;\nbegin\n  a := 5;\n  b := 2;\n  message('{b}');\nend;\n\nprocedure Used;\nbegin\n  message('x');\nend;\n\nextend mission LeadCharge;\nbegin\n  on afterMissionStart do Used;\nend;\n");
    assert!(ok, "{text}");
    assert!(text.contains("line 4: `a` is given a value here, and nothing asks for it afterwards"), "{text}");
    assert!(text.contains("nothing in the mod calls `Lost`; "), "{text}");
}

/// Names the game has too, and what stands in one procedure inside another.
#[test]
fn what_is_ones_own_is_run_and_handed_over() {
    let Some(here) = Mod::new("held") else { return };
    let outside = "type Judge = function(gold: integer): integer;\nvar currentTown: Judge;\n\nfunction Double(gold: integer): integer;\nbegin\n  result := gold * 2;\nend;\n\n";
    let text = format!("{outside}procedure Outer(seed: integer);\nvar party: Judge;\n  procedure Inner;\n  var copy: integer := seed;\n  begin\n    message('{{copy}}');\n  end;\nbegin\n  currentTown := Double;\n  party := Double;\n  message('{{currentTown(4)}} {{party(5)}}');\n  if party(4) = 8 then Inner;\nend;\n\nevery 1 day do Outer(3);\n");
    let (ok, said) = here.build(&text);
    assert!(ok && !said.contains("nothing asks for it"), "{said}");
    // the compiler's own mark
    let (ok, said) = here.build("var bank__own, bank: integer;\n");
    assert!(!ok && said.contains("line 1: a name cannot have two underscores and then `own` in it"), "{said}");
    // what was read once is not read again for each bracket around it
    let deep = format!("{}9{}", "Ports[".repeat(40), "]".repeat(40));
    let (ok, said) = here.build(&format!("const Ports = [1, 2];\n\nprocedure Deep;\nbegin\n  message('{{{deep}}}');\nend;\n"));
    assert!(!ok && said.contains("line 5: `Ports` goes from `Ports[0]` to `Ports[1]`"), "{said}");
    // an answer that is changed in its place was asked for
    let (ok, said) = here.build("every 1 day do\nbegin\n  result := 5;\n  inc(result);\n  message('{result}');\nend;\n");
    assert!(ok, "{said}");
}

/// The engine reads the texts it asks a procedure for from the result string or from `s0`, never from a number.
#[test]
fn a_text_the_game_asks_for_reaches_it() {
    let Some(here) = Mod::new("text") else { return };
    let (ok, text) = here.build(&[
        extended("GameGetMoneyText", "result := '{result}!';"),
        extended("GameGetSceneName", "result := 'Home';"),
        extended("GameGetQuestNote", "result := 'Mine';"),
        extended("GameGetStatisticsLine", "if Player.gold = 3014 then result := 'Told otherwise.';"),
    ].join("\n"));
    assert!(ok, "{text}");
    let last = |name: &str| here.script(name).rsplit(' ').take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
    // the text of the result is what stands in the register the text was put in
    let money = here.script("game_get_money_text");
    let (_, end) = money.rsplit_once(" 2320 2 ").expect("a text is stored");
    let register = end.split(' ').next().expect("a register");
    assert!(end.ends_with(&format!(" 60 1 {register}")), "{money}");
    assert_eq!(last("game_get_scene_name"), "60 1 0", "{}", here.script("game_get_scene_name"));
    // a note stands in `s0`, and a 1 says that it does
    let note = here.script("game_get_quest_note");
    assert!(note.contains(" 2075 1 0 2320 2 0 ") && note.ends_with(" 2075 1 1"), "{note}");
    let line = here.script("game_get_statistics_line");
    assert!(line.contains(" 3014 2320 2 0 ") && line.ends_with(" 60 1 0 3 0"), "{line}");
}

/// A file of the game with a line changed is judged like a file of the mod: nothing is read again until it passes.
#[test]
fn a_wrong_answer_in_a_file_of_the_games_is_told() {
    let Some(here) = Mod::new("edited") else { return };
    let path = here.root.join("modum/functions/game_get_scene_name.uw");
    let before = std::fs::read_to_string(&path).expect("the game's own procedure");
    let own = "    words := stringId;\n";
    let line = before.lines().position(|line| line == own.trim_end()).expect("its line") + 2;
    let edited = |added: &str| {
        std::fs::write(&path, before.replace(own, &format!("{own}{added}"))).expect("write");
        here.build("")
    };
    for (added, line) in [("    words := 5;\n", line), ("    message('x');\n    words := sceneNo + 1;\n", line + 1)] {
        let (ok, text) = edited(added);
        assert!(!ok && text.contains(&format!("game_get_scene_name.uw: line {line}: a text is kept here, and this is a number: write it into a text")), "{added}\n{text}");
    }
    // numbers of the game's texts, worked out
    for (added, sum) in [
        ("    words := stringId + 1;\n", " 2120 3 "),
        ("  end\n  else if sceneNo = 5 then\n  begin\n    words := sceneNo - multiplayerScenesBegin + multiplayerSceneNamesBegin;\n", " 2105 2 "),
    ] {
        let (ok, text) = edited(added);
        assert!(ok, "{added}\n{text}");
        let built = here.script("game_get_scene_name");
        assert!(built.matches(" 2320 2 0 ").count() == 2 && built.contains(sum), "{added}\n{built}");
    }
}

/// What holds a text, or the number of one of the game's, is no number to show.
#[test]
fn a_text_under_a_name_is_a_text() {
    let Some(here) = Mod::new("named") else { return };
    for name in ["GameGetMoneyText", "GameGetSceneName"] {
        for (head, body) in [
            ("const HI = 'x';\n\n", "result := HI;"),
            ("const Songs = ['a', 'b'];\n\n", "for s in Songs do result := s;"),
            ("", "n := NoString + 2; result := n;"),
            ("", "result := NoString + 2;"),
            ("", "n := Player.gold; strStoreString(result, n);"),
            ("", "n := Player.gold; str_store_string(result, n);"),
        ] {
            let (ok, text) = here.build(&format!("{head}{}", extended(name, body)));
            assert!(ok, "{name}: {body}\n{text}");
            let built = here.script(&name.replace("GameGetMoneyText", "game_get_money_text").replace("GameGetSceneName", "game_get_scene_name"));
            let given = built.rsplit(" 2320 2 ").next().expect("a text is stored");
            let register = given.split(' ').next().expect("a register");
            assert!(built.contains(" 2320 2 ") && given.contains(&format!(" 60 1 {register}")), "{name}: {body}\n{built}");
        }
    }
    here.refuses(&[
        (extended("GameGetMoneyText", "n := playerHonor; result := n;"), "write `strStoreString(result, n);`"),
        (killed("do begin reg0 := 1.5; message('{reg0}'); end;"), "`reg0`"),
        (killed("do begin reg00 := 5; message('{reg0}'); end;"), "there is no `reg00`"),
        (killed("do begin reg0 := 5; message('{reg00}'); end;"), "the player would read `{reg00}`"),
        ("const HI = 'x';\n\n".to_owned() + &extended("GameGetPartyPrisonerLimit", "result := HI;"), "the game asks for a number here, and this is a text"),
    ]);
}
