//! A modder's own fields (`record Town; … end;`) and the mod's own lists (`var prices: array[1..20] of integer;`),
//! on the whole game: written, read, saved, and their numbers kept. Runs where the game's atlas is.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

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
    fn uw(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).current_dir(&self.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.root.join("modum").join(file), text).expect("write");
    }

    fn lock(&self) -> String {
        std::fs::read_to_string(self.root.join("modum/fields.lock")).expect("fields.lock")
    }

    fn builds(&self) -> String {
        let (ok, text) = self.uw(&["build", "modum", "--no-install"]);
        assert!(ok, "{text}");
        text
    }

    /// What is said of the last lines when `more` stands behind the file.
    fn refused(&self, more: &str) -> String {
        self.write("wrong.uw", more);
        let (ok, text) = self.uw(&["build", "modum", "--no-install"]);
        assert!(!ok, "{more}\n{text}");
        std::fs::remove_file(self.root.join("modum/wrong.uw")).expect("remove");
        text
    }
}

const FIELDS: &str = "const most = 5;

record Town;   // every town has these too
  warehouse: integer;
  keeper: Troop;
  open: boolean;
  stock: array[1..most] of integer;
  sister: Town;
end;

record Troop; grudge: integer; rival: Troop; end;
record Faction; tax: integer; end;
record Item; made: integer; end;
record Village; warehouse: integer; end;

var
  prices: array[1..20] of integer;
  route: array[0..9] of Town;
  lastTown: Town;
";

const CODE: &str = "
procedure FillAll;
begin
  Praven.warehouse := 3;
  Praven.stock[2] += 4;
  for i := 1 to 5 do Praven.stock[i] += i * 10;
  Praven.keeper := KingHarlaus;
  Praven.sister := Suno;
  Praven.open := true;
  KingHarlaus.grudge := 7;
  KingHarlaus.rival := Praven.keeper;
  Swadia.tax := 12;
  Bread.made := Swadia.tax + 1;
  for i := 1 to 20 do prices[i] := i * i;
  prices[3] += 1;
  route[0] := Praven;
  route[1] := Praven.sister;
  lastTown := route[1];
  lastTown.warehouse := 9;
end;

procedure SeeAll;
var place: Town;
begin
  place := route[0];
  global.sumStock := 0;
  for i := 1 to 5 do global.sumStock += place.stock[i];
  global.numRich := 0;
  for center in towns where center.warehouse > 0 do global.numRich += 1;
  global.numEmpty := 0;
  for center in towns do
    if center.keeper = none then global.numEmpty += 1;
  global.allKept := 0;
  if place.keeper = KingHarlaus and not (place.sister = none) and place.open and place.keeper then global.allKept := 1;
  global.allFree := 0;
  if not Suno.open and not Suno.keeper and route[5] = none and lastTown <> Praven then global.allFree := 1;
  global.nobody := Suno.keeper;
  global.made := Bread.made;
  message('{place.name}: {place.warehouse}, {place.keeper.name}, {place.stock[2]}, {prices[3]}, {lastTown.name}, {place.sister.warehouse}');
  if place.warehouse in 3..4 and place.keeper in [KingRagnar, KingHarlaus] then message('both {place.keeper.rival.grudge}');
end;

procedure ClearAll;
begin
  Praven.warehouse := 0;
  prices[3] := 0;
  Praven.keeper := none;
  if Praven.keeper = none then message('nobody');
end;

procedure Heal(who: Troop; much: integer);
begin
  who.health := much;
end;

function Worth(place: Town): integer;
begin
  if place.warehouse > 5 then return 50;
  for i := 1 to 5 do
    if place.stock[i] = 24 then return i;
  return 7;
end;

function Rank(who: Troop): text;
begin
  if who = KingHarlaus then return 'king';
  return 'nobody';
end;

procedure SayAll;
begin
  Player.heal(50);
  message('{Praven.worth} {Suno.worth} {Tihr.worth} {Player.health} {KingHarlaus.rank} {Rank(Player)} {Praven.keeper.rank}');
  if Praven.worth > 1 and not (Tihr.worth <> 7) then message('worth it');
end;
";

const PLAY: &str = "run fill_all
run see_all
expect text \"Praven: 3, King Harlaus, 24, 10, Suno, 9\"
expect text \"both 7\"
expect $sum_stock = 154
expect $num_rich = 2
expect $num_empty = 21
expect $all_kept = 1
expect $all_free = 1
expect $nobody = -1
expect $made = 13
run say_all
expect text \"2 50 7 50 king nobody king\"
expect text \"worth it\"
save
run clear_all
expect text \"nobody\"
wait 30 hours
load
run see_all
expect text \"Praven: 3, King Harlaus, 24, 10, Suno, 9\"
";

#[test]
fn own_fields_and_lists_hold_and_their_numbers_stay() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let root = std::env::temp_dir().join(format!("uw-own-fields-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let project = Project { root, atlas: std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\").to_owned() };
    let (ok, text) = project.uw(&["new", "modum"]);
    assert!(ok, "{text}");
    project.write("mine.uw", &format!("{FIELDS}{CODE}"));
    project.write("play.txt", PLAY);

    // only a build writes the lock
    let (ok, text) = project.uw(&["new", "--check", "modum"]);
    assert!(ok && text.contains(" 7 different"), "{text}");
    assert!(!project.root.join("modum/fields.lock").exists());
    project.builds();
    let first = project.lock();
    let (ok, text) = project.uw(&["play", "modum", "--script", "modum/play.txt"]);
    assert!(ok && text.contains(" 0 failed"), "{text}");
    // no number of the game's own, and no two alike
    let numbers: Vec<i64> = first.lines().filter_map(|line| line.split_once(" = ")?.1.trim_matches('"').split(' ').next()?.parse().ok()).collect();
    assert!(numbers.len() == 12 && numbers.iter().all(|n| *n >= 1000), "{first}");

    // one gone, new ones in front, another order, a longer list: every old one is where it was
    let changed = FIELDS
        .replace("  warehouse: integer;\n  keeper: Troop;\n", "  cellar: integer;\n  keeper: Troop;\n  attic: array[1..3] of Troop;\n")
        .replace("  sister: Town;\n", "")
        .replace("record Town;   // every town has these too\n", "record Town;\n  sister: Town;\n")
        .replace("const most = 5", "const most = 9")
        .replace("var\n", "var\n  ages: array[1..4] of integer;\n")
        .replace("record Village; warehouse: integer; end;\n", "");
    project.write("mine.uw", &changed);
    let text = project.builds();
    assert!(text.contains("record effect: silent"), "{text}");
    let second = project.lock();
    first.lines().for_each(|line| assert!(second.contains(line), "`{line}` has moved\n{second}"));
    assert!(["cellar", "attic", "ages"].iter().all(|name| second.contains(&format!("\"{name}: "))), "{second}");
    // the first ones again: nothing of the game is where it was not
    project.write("mine.uw", &format!("{FIELDS}{CODE}"));
    project.builds();
    assert_eq!(project.lock(), second);
    let (ok, text) = project.uw(&["play", "modum", "--script", "modum/play.txt"]);
    assert!(ok && text.contains(" 0 failed"), "{text}");

    // a list with no room to grow would lose its values: refused, and the lock is as it was
    project.write("mine.uw", &format!("{}{CODE}", FIELDS.replace("const most = 5", "const most = 60")));
    let (ok, text) = project.uw(&["build", "modum", "--no-install"]);
    assert!(!ok && text.contains("its values are lost") && text.contains("--save-break-ok"), "{text}");
    assert_eq!(project.lock(), second);
    project.write("mine.uw", &format!("{FIELDS}{CODE}"));

    let slot = first.lines().find_map(|line| line.strip_prefix("\"warehouse: integer\" = ")).expect("it has one");
    let bad = |line: &str| project.refused(&format!("procedure Bad(place: Town);\nbegin\n  {line}\nend;\n"));
    for (line, said) in [
        ("Praven.stock[6] := 1;", "line 3: `stock` has no 6: it goes from 1 to 5"),
        ("message('{prices[0]}');", "`prices` has no 0"),
        ("place.warehous := 1;", "did you mean your own `.warehouse`?"),
        ("KingHarlaus.warehouse := 1;", "`troop` has no `.warehouse`; to give it one of your own: `record Troop; warehouse: integer; end;`"),
        ("Player.addGold;", "a value is missing: this takes 2 (troop id, value), and there is only 1"),
        ("Player.gold;", "`.gold` is a value; give it one with `:=`"),
        ("Player.addGlod;", "has no `.addGlod`"),
        ("place.stock := 2;", "say which one of it: `stock[1]`"),
        ("place.keeper := Praven;", "`keeper` holds a troop, and this is a party"),
        ("if place.keeper = 0 then place.warehouse := 1;", "`none` is no troop"),
        ("if place.isBesieged then place.warehouse := 1;", "`party` has no `.isBesieged`; there is `.isBesiegedBy`"),
        ("if place.isBesiegedBy then place.warehouse := 1;", "ask `….isBesiegedBy > 0`"),
        ("currentVillage.warehouse := 1;", "`currentTown`, a village or a castle too"),
        ("message('{place.prisoners}');", "how many it has is `numPrisoners`"),
        (&format!("place.slots[{slot}] := 1;"), "is where your own `warehouse` is kept"),
    ] {
        let text = bad(line);
        assert!(text.contains(said), "{line}\n{text}");
    }
    for (text, said) in [
        ("\nrecord Town; lord: Troop; end;\n", "wrong.uw: line 2: a party of the game already has `.lord`"),
        ("record Castle; warehouse: Troop; end;\n", "a party already has `warehouse` as something else"),
        ("var real: integer;\n", "`real` is a word of the language"),
        ("record Town; note: text; end;\n", "cannot hold texts"),
        ("on castleTaken do\n  message('x');\n", "`extend procedure GiveCenterToFaction;`"),
        ("talk TavernKeeper;\nbegin\n  say 'Yes?';\nend;\n", "nothing leads to the talk `TavernKeeper`, so nobody ever holds it; to add to one of the game's: `talk tavernkeeperTalk;`"),
        ("const two = [Ymira, Rolf];\nprocedure Q;\nbegin\n  message('{two[2].name}');\nend;\n", "`two` goes from `two[0]` to `two[1]`"),
    ] {
        let found = project.refused(text);
        assert!(found.contains(said), "{text}\n{found}");
    }

    // one of the mod's own beside the game's goes by the name it was given
    project.write("own.uw", "quest DeliverMessage;\nbegin\n  name := 'A letter';\n  days := 5;\nend;\n");
    let (ok, text) = project.uw(&["check", "modum"]);
    std::fs::remove_file(project.root.join("modum/own.uw")).expect("remove");
    assert!(ok && text.contains("`DeliverMessageQuestStart`") && !text.contains("__own"), "{text}");

    // the game's rows and the modder's lists by number, a troop like a companion, whether anybody is there
    project.write("rows.uw", ROWS);
    project.write("rows.txt", "camp\npick \"Sing\"\nexpect text \"Aldric: b of 2, 22 towns, Sargoth first\"\nexpect text \"1 2 7\"\nexpect text \"Harlaus\"\nexpect no text \"nobody\"\n");
    let (ok, text) = project.uw(&["play", "modum", "--script", "modum/rows.txt"]);
    assert!(ok && text.contains(" 0 failed"), "{text}");
    ["rows.uw", "rows.txt"].iter().for_each(|file| std::fs::remove_file(project.root.join("modum").join(file)).expect("remove"));

    an_editor_offers_them(&project);
}

const ROWS: &str = "const
  songs = ['a', 'b'];
  singers = [Bard, Ymira];

var
  best: Troop;

troop Bard like Ymira;
begin
  name := 'Aldric';
end;

extend menu Camp;
begin
  option 'Sing' do
  begin
    var who := singers[0];
    message('{who.name}: {songs[1]} of {songs.count}, {towns.count} towns, {towns[0].name} first');
    for var i := 1 to 2 do
      best := none;
    var n: integer := 7;
    if best >= 0 then message('nobody');
    message('1 2 {n}');
    best := KingHarlaus;
    if best >= 0 then message('{best.name}');
    if Random(lords) < 0 or Random(songs.count) > 1 then message('nobody');
  end;
end;
";

fn an_editor_offers_them(project: &Project) {
    let mut server = Command::new(env!("CARGO_BIN_EXE_uw")).arg("lsp").env("UW_ATLAS", &project.atlas).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("uw lsp runs");
    let mut to = server.stdin.take().expect("stdin");
    let mut from = BufReader::new(server.stdout.take().expect("stdout"));
    let mut send = |message: Value| {
        let body = message.to_string();
        write!(to, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| to.flush()).expect("write");
    };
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
    let file = project.root.join("modum/mine.uw");
    let text = std::fs::read_to_string(&file).expect("read");
    let uri = format!("file:///{}", file.display().to_string().replace('\\', "/").trim_start_matches('/'));
    send(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }));
    send(json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "uw", "version": 1, "text": text } } }));
    let told = wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == 1);
    assert_eq!(told["params"]["diagnostics"], json!([]));
    for (id, typed, wanted) in [(2, "Praven.wareh", "warehouse"), (3, "Praven.keeper.grud", "grudge"), (4, "pric", "prices"), (5, "lastT", "lastTown")] {
        let typing = format!("{text}\nprocedure Mine;\nbegin\n  {typed}");
        send(json!({ "jsonrpc": "2.0", "method": "textDocument/didChange", "params": { "textDocument": { "uri": uri, "version": id }, "contentChanges": [{ "text": typing }] } }));
        let (line, character) = (typing.matches('\n').count(), typed.len() + 2);
        send(json!({ "jsonrpc": "2.0", "id": id, "method": "textDocument/completion", "params": { "textDocument": { "uri": uri }, "position": { "line": line, "character": character } } }));
        let offered = wait(&|message| message["id"] == id)["result"]["items"].clone();
        assert!(offered.as_array().is_some_and(|items| items.iter().any(|item| item["label"] == wanted)), "{wanted}: {offered}");
    }
    send(json!({ "jsonrpc": "2.0", "id": 9, "method": "shutdown" }));
    send(json!({ "jsonrpc": "2.0", "method": "exit" }));
    server.wait().expect("the server ends");
}
