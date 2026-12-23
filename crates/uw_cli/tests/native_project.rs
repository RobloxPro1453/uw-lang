//! The modder's way in: `uw new <mod>` writes all of Native, `uw new --check` names what was changed.
//! The test on the whole game runs where its atlas is (`target/uw-staging/atlas.json`); it is never in the repository.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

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

/// Takes the record that begins with `line` out of `file`.
fn take_out(file: &Path, line: &str) {
    let text = std::fs::read_to_string(file).expect("read");
    let from = text.find(line).unwrap_or_else(|| panic!("`{line}` is not in {}", file.display()));
    let to = from + text[from..].find("\nend;\n").expect("the record ends") + 6;
    std::fs::write(file, format!("{}{}", &text[..from], &text[to..])).expect("write");
}

/// `uw lsp` on the project, the way Zed and VS Code talk to it.
fn an_editor_is_told_what_is_wrong_and_where_things_are(dir: &Path, atlas: &str) {
    let mut server = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("lsp")
        .env("UW_ATLAS", std::fs::canonicalize(atlas).expect("atlas"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("uw lsp runs");
    let mut to = server.stdin.take().expect("stdin");
    let mut from = BufReader::new(server.stdout.take().expect("stdout"));
    let mut send = |message: Value| {
        let body = message.to_string();
        write!(to, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| to.flush()).expect("write");
    };
    // the first message `wanted` says yes to
    let mut wait = |wanted: &dyn Fn(&Value) -> bool| loop {
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(from.read_line(&mut line).expect("read") > 0, "the server stopped");
            match line.trim() {
                "" => break,
                header => length = header.strip_prefix("Content-Length: ").map_or(length, |n| n.parse().expect("length")),
            }
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body).expect("body");
        let message: Value = serde_json::from_slice(&body).expect("json");
        if wanted(&message) {
            return message;
        }
    };
    let file = dir.join("menus/camp.uw");
    let text = std::fs::read_to_string(&file).expect("camp");
    let uri = format!("file:///{}", file.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let marks = |version: i64| move |message: &Value| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == version;
    send(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }));
    send(json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "uw", "version": 1, "text": text } } }));
    assert_eq!(wait(&marks(1))["params"]["diagnostics"], json!([]));

    let typo = text.replacen("campMode := true", "campMod := true", 1);
    let change = |version: i64, text: &str| json!({ "jsonrpc": "2.0", "method": "textDocument/didChange",
        "params": { "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] } });
    send(change(2, &typo));
    let told = wait(&marks(2))["params"]["diagnostics"].clone();
    let line = typo.lines().position(|line| line.contains("campMod := true")).expect("just written");
    assert!(told[0]["message"].as_str().is_some_and(|message| message.contains("did you mean `campMode`")), "{told}");
    assert_eq!(told[0]["range"]["start"]["line"], line);

    let ask = |id: i64, method: &str, text: &str, at: usize| {
        let line = text[..at].matches('\n').count();
        let character = at - text[..at].rfind('\n').map_or(0, |n| n + 1);
        json!({ "jsonrpc": "2.0", "id": id, "method": method,
            "params": { "textDocument": { "uri": uri }, "position": { "line": line, "character": character } } })
    };
    let at = typo.find("CampAction.jump").expect("camp leads to camp_action") + 3;
    send(ask(2, "textDocument/definition", &typo, at));
    let found = wait(&|message| message["id"] == 2)["result"].clone();
    assert!(found[0]["uri"].as_str().is_some_and(|uri| uri.ends_with("menus/camp_action.uw")), "{found}");

    let typing = format!("{text}\nprocedure Mine(troopNo);\nbegin\n  troopNo.removeG");
    send(change(3, &typing));
    send(ask(3, "textDocument/completion", &typing, typing.len()));
    let offered = wait(&|message| message["id"] == 3)["result"]["items"].clone();
    assert_eq!(offered[0]["label"], "removeGold", "{offered}");
    // a thing of the game by its name alone, and what can be said of it
    // and the word a card begins with, where a card can begin
    for (id, typed, wanted) in [(5, "\nbegin\n  KingHarl", "KingHarlaus"), (6, "\nbegin\n  KingHarlaus.renow", "renown"), (7, "\nbegin\nend;\n\nking", "kingdom")] {
        let typing = format!("{text}\nprocedure Mine(troopNo);{typed}");
        send(change(id, &typing));
        send(ask(id, "textDocument/completion", &typing, typing.len()));
        let offered = wait(&|message| message["id"] == id)["result"]["items"].clone();
        assert!(offered.as_array().is_some_and(|items| items.iter().any(|item| item["label"] == wanted)), "{wanted}: {offered}");
    }
    send(json!({ "jsonrpc": "2.0", "id": 4, "method": "shutdown" }));
    send(json!({ "jsonrpc": "2.0", "method": "exit" }));
    server.wait().expect("the server ends");
}

fn a_text_says_what_it_can_and_the_rest_is_an_error(dir: &Path, atlas: &str) {
    let own = dir.join("own_texts.uw");
    let project = dir.to_str().expect("utf-8 path");
    let check = |text: &str| {
        std::fs::write(&own, text).expect("write");
        uw(&["new", "--check", project, "--atlas", atlas])
    };
    let menu = |label: &str| format!("const ownPrice = 20;\nmenu OwnMenu;\nbegin\n  text := 'x';\n  option OwnOption '{label}' when Player.gold > ownPrice do\n    screen.return();\nend;\n");
    let (ok, text) = check(&menu("{Player} has {Player.gold}, {ownPrice + 1} needed, {Player[900]}"));
    assert!(ok, "{text}");
    let (ok, text) = check(&menu("{ownPrize}"));
    assert!(!ok && text.contains("own_texts.uw: line 5") && text.contains("did you mean `{ownPrice}`"), "{text}");
    let quest = |text: &str| format!("const ownPrice = 20;\nquest OwnQuest;\nbegin\n  name := '{text}';\n  description := 'y';\nend;\n");
    let (ok, text) = check(&quest("costs {ownPrice * 2}, {sir/madam}"));
    assert!(ok, "{text}");
    let (ok, text) = check(&quest("costs {Player.gold}"));
    assert!(ok, "a quest of the modder's own works its text out when it starts: {text}");
    std::fs::remove_file(&own).expect("remove");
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

    an_editor_is_told_what_is_wrong_and_where_things_are(&dir, atlas);
    a_text_says_what_it_can_and_the_rest_is_an_error(&dir, atlas);

    // one change, one added record, one removed line of talk
    change(&dir.join("menus/camp.uw"), "Resume travelling.", "Yola devam.");
    let line = "  reply 'About the melee fights...' do\n    goto arenaMasterMeleePretalk;\n";
    let talks = dir.join("talks");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&talks).expect("dialogs").flatten().map(|entry| entry.path()) {
        if entry.is_dir() { files.extend(std::fs::read_dir(entry).expect("folder").flatten().map(|entry| entry.path())) } else { files.push(entry) }
    }
    assert!(files.len() < 250, "{} files of talk", files.len());
    let file = files.iter().find(|file| std::fs::read_to_string(file).is_ok_and(|text| text.contains(line))).expect("the line is somewhere");
    change(file, line, "");
    std::fs::write(
        dir.join("mine.uw"),
        "const wage = 12;\n\nprocedure PayGuard(troopNo);\nbegin\n  troopNo.removeGold(wage);\n  global.paid := 1;\nend;\n\nevery 24 hours do\n  PayGuard(Player);\n",
    )
    .expect("write");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(ok, "{text}");
    for line in ["changed  menu camp", "removed  talk arena_master_talk: \"About the melee fights...\"", "added    fn pay_guard", "added    map event simple_trigger", " 4 different"] {
        assert!(text.contains(line), "`{line}` is not in:\n{text}");
    }

    // a mistake is named with its file and line
    change(&dir.join("mine.uw"), "troopNo.removeGold(wage)", "troopNo.removeGold(wagee)");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(!ok, "{text}");
    assert!(text.contains("mine.uw: line 5") && text.contains("wagee"), "{text}");
    change(&dir.join("mine.uw"), "wagee", "wage");

    // what a project adds can name each other, in any order and in any file
    let own = "\
function Rank(someone: Troop): text;
begin
  if someone.level > 20 then
    result := 'veteran'
  else
    result := 'recruit';
end;

procedure Tax(place: Town; gold: integer);
var
  owner: Lord;
begin
  owner := place.lord;
  owner.addGold(gold);
  message('{Rank(owner)} {owner.name} takes {gold} from {place.name}.');
end;

menu MyMenu;
begin
  text := 'You have {purse} denars.';

  on open do
  begin
    purse := Player.gold;
  end;

  option myGive 'Give {purse}.' when purse > 5 do
    Player.removeGold(purse);
end;

talk start with MyGuard;
begin
  say 'Halt!';
  close;
end;

party MyFort;
begin
  name := 'Fort';
  faction := MyLand;
  flags := (icon: myIcon);
  initialCoordinates := (1, 2);
  stacks := [(MyGuard, 5, 0)];
end;

troop MyGuard;
begin
  name := 'Guard';
  faction := MyLand;
  inventory := [MyBlade];
  upgrade_1 := MyCaptain;
end;

troop MyCaptain;
begin
  name := 'Captain';
  faction := MyLand;
end;

item MyBlade;
begin
  name := 'Blade';
  value := 5;
end;

mapIcon MyIcon;
begin
  meshName := bandit_a;
  scale := 0.1;
end;

faction MyLand;
begin
  name := 'Land';
  coherence := 0.9;
end;

town MyTown;
begin
  name := 'My Town';
  owner := MyLand;
  initialCoordinates := (-60, 20);
end;

lord MyLord;
begin
  name := 'My Lord';
  pluralName := 'My Lord';
  faction := MyLand;
  spouse := MyLady;
end;

lady MyLady;
begin
  name := 'My Lady';
  pluralName := 'My Lady';
  faction := MyLand;
  spouse := MyLord;
end;

companion MyFriend;
begin
  name := 'Friend';
  pluralName := 'Friends';
  home := MyTown;
  townWithContacts := Praven;
  likes := Borcha;
  intro := 'Well met.';
end;
";
    std::fs::write(dir.join("own.uw"), own).expect("write");
    let praven = dir.join("parties/towns/praven.uw");
    let before = std::fs::read_to_string(&praven).expect("praven");
    std::fs::write(&praven, before.replacen("owner := Swadia", "owner := MyLand", 1).replacen("lord := KingHarlaus", "lord := MyCaptain", 1)).expect("write");
    let (ok, text) = uw(&["new", "--check", project, "--atlas", atlas]);
    assert!(ok, "{text}");
    // a town brings its scenes and people, a companion all that companions say
    for line in ["added    scene my_town_center", "added    scene my_town_walls", "added    troop my_town_weaponsmith", "added    string my_friend_intro", "added    string my_friend_turn_against", "changed  fn initialize_npcs"] {
        assert!(text.contains(line), "`{line}` is not in:\n{text}");
    }
    std::fs::write(&praven, before).expect("write");
    // what is wrong in a record is said by name
    let wrong = [
        ("faction := MyLand;\n  inventory", "faction := MyLnd;\n  inventory", "nothing in factions is called `MyLnd`"),
        ("inventory := [MyBlade]", "flags := [isMerchnt]", "`flags` has no `isMerchnt`; it has `isMerchant`"),
        ("inventory := [MyBlade]", "skills := (ridding: 3)", "`skills` has no `ridding`; it has `riding`"),
        ("  value := 5;\n", "", "this item still needs `value`"),
        ("with MyGuard", "with MyGurd", "there is nobody called `MyGurd`"),
        ("faction MyLand;", "country MyLand;", "a file has no `country`"),
    ];
    std::fs::remove_file(dir.join("own.uw")).expect("remove");
    for (n, (from, to, _)) in wrong.iter().enumerate() {
        assert!(own.contains(from), "{from}");
        std::fs::write(dir.join(format!("own{n}.uw")), own.replacen(from, to, 1)).expect("write");
    }
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(!ok, "{text}");
    for (n, (.., said)) in wrong.iter().enumerate() {
        assert!(text.lines().any(|line| line.contains(&format!("own{n}.uw: line ")) && line.contains(said)), "`{said}` is not said of own{n}.uw:\n{text}");
        std::fs::remove_file(dir.join(format!("own{n}.uw"))).expect("remove");
    }

    // so is a name nobody has, and everything that still uses what was taken out
    change(&dir.join("menus/camp.uw"), "campMode := true", "campMod := true");
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(!ok && text.contains("`campMod`") && text.contains("`campMode`"), "{text}");
    change(&dir.join("menus/camp.uw"), "campMod := true", "campMode := true");
    std::fs::remove_file(dir.join("menus/camp_action.uw")).expect("remove");
    // the only answer to a line of talk: the talk would stop there
    take_out(file, "talk arenaIntro_1;");
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(!ok && text.contains("camp.uw: line ") && text.contains("uses menu `CampAction`, which this project removed"), "{text}");
    assert!(text.contains("the talk goes on in `arenaIntro_1`, but this project removed every line that starts there"), "{text}");
}

/// What the game's own code gets away with is never held against a modder who changed another line of it.
#[test]
fn a_changed_block_of_the_game_is_not_blamed_for_the_games_own_lines() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let atlas = atlas.to_str().expect("utf-8 path");
    let root = Scratch::new("lenient");
    let dir = root.0.join("modum");
    let project = dir.to_str().expect("utf-8 path");
    let (ok, text) = uw(&["new", project, "--atlas", atlas]);
    assert!(ok, "{text}");

    // each has a line of the game's own that a modder would be told about, and gets one more at its end
    let theirs = ["functions/diplomacy_start_war_between_kingdoms.uw", "functions/get_relevant_comment_for_log_entry.uw", "functions/game_get_troop_note.uw", "functions/cf_create_kingdom_party.uw"];
    for name in theirs {
        let file = dir.join(name);
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        let end = text.rfind("end;").expect("it ends");
        std::fs::write(&file, format!("{}  message('hello');\n{}", &text[..end], &text[end..])).expect("write");
    }
    // and a title that is only moved
    let budget = dir.join("presentations/budget_report.uw");
    let text = std::fs::read_to_string(&budget).expect("budget report");
    let moved = text.lines().map(|line| if line.contains("260") { line.replace("260", "261") } else { line.to_owned() }).collect::<Vec<_>>().join("\n");
    assert!(moved != text, "nothing stands at 260 any more");
    std::fs::write(&budget, moved + "\n").expect("write");
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(ok && text.contains("No mistakes"), "{text}");

    // the same line is the modder's own once they write it elsewhere, and what nothing opens is said
    let mine = dir.join("mine.uw");
    std::fs::write(&mine, "hud Purse;\nbegin\n  label '{Player.gold}';\nend;\n\nmenu Mill;\nbegin\n  text := 'A mill.';\n  option 'Leave.' do\n    Town.jump;\nend;\n").expect("write");
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(ok && text.contains("nothing opens the screen `Purse`") && text.contains("nothing opens the menu `Mill`"), "{text}");
    change(&mine, "hud Purse;", "hud Purse over LeadCharge;");
    change(&mine, "Town.jump", "Mill.jump");
    let (ok, text) = uw(&["check", project, "--atlas", atlas]);
    assert!(ok && !text.contains("`Purse`") && text.contains("`Mill`"), "{text}");
}
