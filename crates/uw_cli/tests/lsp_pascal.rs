//! Writing a mod in an editor: `uw lsp` on a whole project of `uw new`, asked as VS Code and Zed ask it. Runs where the
//! game's atlas is.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

struct Editor {
    server: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    dir: PathBuf,
    asked: i64,
    version: i64,
    open: BTreeSet<String>,
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = self.dir.parent().map(std::fs::remove_dir_all);
    }
}

fn uri(path: &Path) -> String {
    format!("file:///{}", path.display().to_string().replace('\\', "/").trim_start_matches('/'))
}

impl Editor {
    fn open(dir: &Path, atlas: &Path) -> Editor {
        let mut server = Command::new(env!("CARGO_BIN_EXE_uw")).arg("lsp").env("UW_ATLAS", atlas).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("uw lsp runs");
        let to = server.stdin.take().expect("stdin");
        let from = BufReader::new(server.stdout.take().expect("stdout"));
        let mut editor = Editor { server, to, from, dir: dir.to_path_buf(), asked: 0, version: 0, open: BTreeSet::new() };
        let can = json!({ "textDocument": { "completion": { "completionItem": { "snippetSupport": true } }, "rename": { "prepareSupport": true } } });
        editor.ask("initialize", json!({ "capabilities": can, "rootUri": uri(dir) }));
        editor
    }

    fn send(&mut self, message: &Value) {
        let body = message.to_string();
        write!(self.to, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| self.to.flush()).expect("write");
    }

    fn wait(&mut self, wanted: &dyn Fn(&Value) -> bool) -> Value {
        loop {
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(self.from.read_line(&mut line).expect("read") > 0, "the server stopped");
                match line.trim() {
                    "" => break,
                    header => length = header.strip_prefix("Content-Length: ").map_or(length, |n| n.parse().expect("length")),
                }
            }
            let mut body = vec![0; length];
            self.from.read_exact(&mut body).expect("body");
            let message: Value = serde_json::from_slice(&body).expect("json");
            if wanted(&message) {
                return message;
            }
        }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let id = self.asked;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.wait(&|message| message["id"] == id && message.get("method").is_none())
    }

    /// Opens or changes a file without saving it; what is wrong in it as `(line from 1, message)`.
    fn write(&mut self, file: &str, text: &str) -> Vec<(u64, String)> {
        self.type_in(file, text);
        let version = self.version;
        let told = self.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == version);
        let told = told["params"]["diagnostics"].as_array().expect("diagnostics").clone();
        told.iter().map(|one| (one["range"]["start"]["line"].as_u64().expect("line") + 1, one["message"].as_str().expect("message").to_owned())).collect()
    }

    fn type_in(&mut self, file: &str, text: &str) {
        self.version += 1;
        let (uri, version) = (uri(&self.dir.join(file)), self.version);
        let message = if self.open.insert(uri.clone()) {
            json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "uw", "version": version, "text": text } } })
        } else {
            json!({ "jsonrpc": "2.0", "method": "textDocument/didChange", "params": { "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }] } })
        };
        self.send(&message);
    }

    /// Asks about the place of `|` in `mark`.
    fn at(&mut self, method: &str, file: &str, text: &str, mark: &str, more: Value) -> Value {
        let bare = mark.replace('|', "");
        let at = text.find(&bare).unwrap_or_else(|| panic!("no `{bare}`")) + mark.find('|').expect("a mark");
        self.at_byte(method, file, text, at, more)
    }

    fn at_byte(&mut self, method: &str, file: &str, text: &str, at: usize, more: Value) -> Value {
        let (line, character) = (text[..at].matches('\n').count(), at - text[..at].rfind('\n').map_or(0, |n| n + 1));
        let mut params = json!({ "textDocument": { "uri": uri(&self.dir.join(file)) }, "position": { "line": line, "character": character } });
        params.as_object_mut().expect("params").extend(more.as_object().cloned().unwrap_or_default());
        self.ask(&format!("textDocument/{method}"), params)
    }

    /// What is offered where `|` stands in `typed`, which takes the place of `// here`.
    fn offered(&mut self, text: &str, typed: &str) -> Vec<Value> {
        let at = text.find("// here").expect("a place") + typed.find('|').expect("a mark");
        let text = text.replacen("// here", &typed.replace('|', ""), 1);
        self.type_in("mine.uw", &text);
        self.at_byte("completion", "mine.uw", &text, at, json!({}))["result"]["items"].as_array().expect("items").clone()
    }

    fn offers(&mut self, text: &str, typed: &str, wanted: &[&str]) {
        let items = self.offered(text, typed);
        let labels: Vec<&str> = items.iter().filter_map(|item| item["label"].as_str()).collect();
        for word in wanted {
            assert!(labels.iter().take(12).any(|label| label == word), "`{typed}` has no `{word}` among the first: {labels:?}");
        }
    }
}

const MINE: &str = "// what a town owes
record Town;
  tax: integer;  // each week
  keeper: Troop;
end;

var
  myGoal: Town;

// Gives somebody denars.
procedure Reward(who: Troop; much: integer);
begin
  inc(who.gold, much);
end;

function PriceOf(place: Town): integer;
begin
  return place.tax * 2;
end;

procedure Meet(place: Town);
var
  cost: integer;
begin
  Reward(Player, 5);
  Player.reward(PriceOf(place));
  cost := place.priceOf;
  place.keeper := KingHarlaus;
  myGoal := place;
  message('{place.name}: {place.tax} {cost}');
  // here
end;
";

const OTHER: &str = "menu OldMill;
begin
  text := 'The wheel has not turned for years.';

  option 'Pay the miller.' do
    Reward(Player, 3);

  option 'Look at the ledger.' do
    Ledger.start;
end;

screen Ledger;
begin
  label 'What the mill owes' size 2;
  button 'Done' do
    close;
end;
";

#[test]
fn a_mod_is_written_in_an_editor() {
    let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
    if !atlas.is_file() {
        eprintln!("skipped: no atlas at {}", atlas.display());
        return;
    }
    let atlas = PathBuf::from(std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\"));
    let root = std::env::temp_dir().join(format!("uw_lsp_pascal_{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let made = Command::new(env!("CARGO_BIN_EXE_uw")).args(["new", "modum"]).env("UW_ATLAS", &atlas).current_dir(&root).output().expect("uw runs");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let dir = root.join("modum");
    let mut editor = Editor::open(&dir, &atlas);

    names_of_files_that_were_never_saved(&mut editor);
    a_name_is_gone_when_it_is_taken_back(&mut editor);
    what_can_stand_here(&mut editor);
    from_a_name_to_what_it_means(&mut editor);
    another_name(&mut editor, &dir);
    several_mistakes_at_once(&mut editor);
    a_quest_that_was_never_saved(&mut editor);
    a_fight_of_ones_own(&mut editor);
    a_list_and_a_talk_that_remembers(&mut editor);
    a_kind_of_your_own(&mut editor);
    the_words_of_the_language(&mut editor);
    a_trap_is_a_warning(&mut editor);
    a_save_takes_names_away(&mut editor, &dir);

    editor.ask("shutdown", json!({}));
    editor.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    editor.server.wait().expect("the server ends");
}

fn names_of_files_that_were_never_saved(editor: &mut Editor) {
    assert_eq!(editor.write("mine.uw", MINE), []);
    assert_eq!(editor.write("other.uw", OTHER), [], "`Reward` stands in the other open file");
}

fn a_name_is_gone_when_it_is_taken_back(editor: &mut Editor) {
    let more = format!("{MINE}\nconst toll = 7;\n\nprocedure Passing(who: Troop);\nbegin\n  inc(who.gold, toll);\nend;\n");
    let calls = OTHER.replace("Reward(Player, 3)", "Passing(Player)");
    assert_eq!((editor.write("mine.uw", &more), editor.write("other.uw", &calls)), (vec![], vec![]));
    editor.type_in("mine.uw", MINE);
    let other = uri(&editor.dir.join("other.uw"));
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["uri"] == other.as_str());
    assert!(told["params"]["diagnostics"][0]["message"].as_str().is_some_and(|told| told.to_lowercase().contains("passing")), "{told}");
    assert_eq!(editor.write("other.uw", OTHER), []);
}

fn what_can_stand_here(editor: &mut Editor) {
    // the mod's own come before the game's
    editor.offers(MINE, "place.|", &["tax", "keeper", "priceOf", "meet"]);
    editor.offers(MINE, "place.keeper.|", &["reward"]);
    editor.offers(MINE, "Player.rew|", &["reward"]);
    editor.offers(MINE, "Rew|", &["Reward"]);
    editor.offers(MINE, "myGo|", &["myGoal"]);
    editor.offers(MINE, "myGoal := |", &["myGoal", "place"]);
    editor.offers(MINE, "Reward(|", &["Player"]);
    editor.offers(MINE, "OldM|", &["OldMill"]);
    editor.offers(MINE, "for other in |", &["towns", "companions"]);
    editor.offers(MINE, "message('You owe {pl|", &["place"]);
    editor.offers(MINE, "message('You owe {place.t|", &["tax"]);
    assert_eq!(editor.offered(MINE, "message('pla|"), Vec::<Value>::new(), "words of a text are the modder's");
    assert_eq!(editor.offered(MINE, "// pla|"), Vec::<Value>::new());
    // the value it is called on is not asked for again
    let reward = editor.offered(MINE, "Player.rew|").remove(0);
    assert_eq!((&reward["labelDetails"]["detail"], &reward["documentation"]["value"]), (&json!("(much: integer)"), &json!("Gives somebody denars.")));
    assert_eq!(reward["textEdit"]["newText"], "reward($0)");
    // what a card, a menu, a screen and a talk hold
    let card = |head: &str| MINE.replace("procedure Meet", &format!("{head};\nbegin\n  // here\nend;\n\nprocedure Meet"));
    editor.offers(&card("quest FindIt"), "|", &["name", "days", "reward", "experience", "giver", "on start", "on finish", "on fail", "every"]);
    editor.offers(&card("quest FindIt"), "on |", &["start", "finish", "fail"]);
    let days = editor.offered(&card("quest FindIt"), "day|").remove(0);
    assert_eq!((&days["textEdit"]["newText"], &days["detail"]), (&json!("days := ${1:10};"), &json!("how long there is time for it")));
    editor.offers(&card("quest FindIt"), "group := |", &["AllQuests"]);
    editor.offers(&card("mission Bridge"), "|", &["scene", "spawn", "on win", "on lose", "every"]);
    editor.offers(&card("mission Bridge"), "on |", &["win", "lose", "afterMissionStart"]);
    editor.offers(&card("menu Gate"), "|", &["option", "text", "on open"]);
    editor.offers(&card("screen Ledger"), "|", &["label", "button", "heading", "column"]);
    for (typed, wanted) in [("li|", "list"), ("ro|", "row"), ("pa|", "page"), ("pa|", "panel"), ("on o|", "open")] {
        editor.offers(&card("screen Ledger"), typed, &[wanted]);
    }
    let on = |line: &str| card("screen Ledger").replace("  // here", &format!("  {line}"));
    editor.offers(&on("page 'One'\n  begin\n    column\n    begin\n      // here\n    end;\n  end;"), "pan|", &["panel"]);
    editor.offers(&on("list place in towns // here"), "|", &["by", "empty"]);
    editor.offers(&on("list place in towns do\n  begin\n    label 'A' // here\n  end;"), "un|", &["under"]);
    editor.offers(&card("talk start"), "|", &["say", "reply", "when"]);
    editor.offers(&card("mission Raid"), "|", &["every", "every frame"]);
    editor.offers(&card("mission Raid"), "on after|", &["afterMissionStart"]);
    editor.offers(&MINE.replace("cost: integer", "cost: // here").replace("  // here\nend;", "end;"), "te|", &["text"]);
    editor.offers(&card("talk start").replace("  // here", "  when game.conversationTroop = KingHarlaus;\n  say 'Yes?';\n\n  questions:\n  reply 'Again.' do\n    // here"), "goto |", &["questions"]);
    assert_eq!(editor.write("mine.uw", MINE), []);
}

fn from_a_name_to_what_it_means(editor: &mut Editor) {
    for (mark, file, line) in [("Player.rew|ard", "mine.uw", 10), ("{place.t|ax}", "mine.uw", 2), ("my|Goal := place", "mine.uw", 7), ("co|st := place", "mine.uw", 22), ("King|Harlaus", "king_harlaus.uw", 1)] {
        let found = editor.at("definition", "mine.uw", MINE, mark, json!({}))["result"].clone();
        assert!(found[0]["uri"].as_str().is_some_and(|uri| uri.ends_with(file)), "{mark}: {found}");
        assert_eq!(found[0]["range"]["start"]["line"], line, "{mark}: {found}");
    }
    for (mark, wanted) in [("Player.rew|ard", "procedure Reward(who: Troop; much: integer)"), ("place.t|ax *", "Town.tax: integer"), ("place.ke|eper", "Town.keeper: Troop"), ("PriceOf(pl|ace))", "place: Town"), ("who.go|ld", "Troop.gold")] {
        let told = editor.at("hover", "mine.uw", MINE, mark, json!({}))["result"]["contents"]["value"].clone();
        assert!(told.as_str().is_some_and(|told| told.contains(&format!("\n{wanted}\n"))), "{mark}: {told}");
    }
    let found = editor.at("definition", "other.uw", OTHER, "Led|ger.start", json!({}))["result"].clone();
    assert_eq!((found.as_array().map(Vec::len), &found[0]["range"]["start"]["line"]), (Some(1), &json!(11)), "a screen of a file nobody saved: {found}");
    let used = editor.at("references", "mine.uw", MINE, "Player.rew|ard", json!({ "context": { "includeDeclaration": true } }))["result"].clone();
    let lines: Vec<(bool, u64)> = used.as_array().expect("places").iter().map(|one| (one["uri"].as_str().is_some_and(|uri| uri.ends_with("other.uw")), one["range"]["start"]["line"].as_u64().unwrap_or(0))).collect();
    assert_eq!(lines, [(false, 10), (false, 24), (false, 25), (true, 5)]);
    let call = editor.at("signatureHelp", "mine.uw", MINE, "Reward(Player,| 5", json!({}))["result"].clone();
    assert_eq!((&call["signatures"][0]["label"], &call["activeParameter"]), (&json!("Reward(who: Troop; much: integer)"), &json!(1)));
    let found = editor.ask("workspace/symbol", json!({ "query": "reward" }))["result"].clone();
    assert_eq!(found[0]["name"], "Reward", "the modder's own first");
    let outline = editor.at("documentSymbol", "other.uw", OTHER, "|menu", json!({}))["result"].clone();
    assert_eq!((&outline[0]["name"], &outline[0]["children"][0]["name"]), (&json!("OldMill"), &json!("Pay the miller.")));
}

fn another_name(editor: &mut Editor, dir: &Path) {
    let mut rename = |mark: &str, new: &str| editor.at("rename", "mine.uw", MINE, mark, json!({ "newName": new }));
    let done = rename("Player.rew|ard", "Pay")["result"]["changes"].clone();
    let written = |file: &str| -> Vec<String> { done[uri(&dir.join(file))].as_array().map(|edits| edits.iter().map(|edit| edit["newText"].as_str().unwrap_or_default().to_owned()).collect()).unwrap_or_default() };
    // behind a dot it stays small
    assert_eq!((written("mine.uw"), written("other.uw")), (vec!["Pay".to_owned(), "Pay".into(), "pay".into()], vec!["Pay".to_owned()]), "{done}");
    let inside = rename("place.t|ax *", "duty")["result"]["changes"].clone();
    assert_eq!(inside[uri(&dir.join("mine.uw"))].as_array().map(Vec::len), Some(3), "the one in a text, too: {inside}");
    // nothing is changed where that could break something
    for (mark, new, why) in [("King|Harlaus", "Boss", "belongs to the game"), ("who.go|ld", "coins", "word of the game"), ("my|Goal := place", "cost", "something else in mine.uw line"), ("Player.rew|ard", "PriceOf", "means something else"), ("Player.rew|ard", "begin", "word of the language"), ("Player.rew|ard", "a b", "is no name")] {
        let told = rename(mark, new);
        assert!(told["error"]["message"].as_str().is_some_and(|told| told.contains(why)), "{mark} -> {new}: {told}");
    }
    // a saved game finds a field by its name
    std::fs::write(dir.join("fields.lock"), "party 300 = tax: integer\n").expect("write");
    let told = rename("place.t|ax *", "duty");
    std::fs::remove_file(dir.join("fields.lock")).expect("remove");
    assert!(told["error"]["message"].as_str().is_some_and(|told| told.contains("saved game")), "{told}");
}

fn several_mistakes_at_once(editor: &mut Editor) {
    let text = "procedure First;
var
  n: integer;
begin
  Rewrd(Player, 5);
  Player.gold = 5;
  n := 5;
  Reward(Player, n)
  if n > 5
    n := 6;
  Player.gld := n;
end;

procedure Second;
begin
  Ledgr.start;
  Pay(Player, 5);
  message('{Player.gld}');
end;

procedure Third;
begin
  if Player.gold > 5 then
  begin
    Player.gold := 5;
end;

procedure Fourth;
begin
  Player.gold := KingHarlus;
end;
";
    let told = editor.write("wrong.uw", text);
    let lines: Vec<u64> = told.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [5, 6, 8, 9, 11, 16, 17, 18, 26, 30], "{told:#?}");
    let whole = json!({ "textDocument": { "uri": uri(&editor.dir.join("wrong.uw")) }, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 99, "character": 0 } }, "context": { "diagnostics": [] } });
    let fixes = editor.ask("textDocument/codeAction", whole)["result"].as_array().expect("fixes").clone();
    let mut fix = |title: &str| {
        let edit = fixes.iter().find(|fix| fix["title"] == title).unwrap_or_else(|| panic!("no `{title}`: {fixes:#?}"))["edit"]["changes"].as_object().and_then(|all| all.values().next()).expect("a change")[0].clone();
        let place = |end: &str| {
            let (line, character) = (edit["range"][end]["line"].as_u64().expect("line") as usize, edit["range"][end]["character"].as_u64().expect("character") as usize);
            text.split_inclusive('\n').take(line).map(str::len).sum::<usize>() + character
        };
        let fixed = format!("{}{}{}", &text[..place("start")], edit["newText"].as_str().expect("text"), &text[place("end")..]);
        editor.write("wrong.uw", &fixed)
    };
    // each takes away its own mistake and makes no other
    let gone = [("Change to `Reward`", 5), ("Write `:=`, which gives a value", 6), ("Put a `;` at the end", 8), ("Write `then`", 9), ("Change to `gold`", 11), ("Make the screen `Ledgr`", 16), ("Make the procedure `Pay`", 17), ("Write the missing `end;`", 26)];
    for (title, line) in gone {
        let left = fix(title);
        assert!(!left.iter().any(|(at, _)| *at == line), "`{title}` leaves line {line}: {left:#?}");
        assert_eq!(left.len(), lines.len() - 1, "`{title}`: {left:#?}");
    }
    assert_eq!(editor.write("wrong.uw", ""), []);
}

/// A fight of the modder's own: what stands in it, and what stands behind its name.
fn a_fight_of_ones_own(editor: &mut Editor) {
    let fight = "mission Bridge;\nbegin\n  scene := RandomScenePlain;\n  spawn 3 SeaRaider;\n  // here\n  on lose do\n    message('Lost.');\nend;\n";
    let asks = "menu Shore;\nbegin\n  text := 'The shore.';\n\n  option 'Fight.' do\n    Bridge.start;\n\n  option 'Tell.' when Bridge.won do\n    OldMill.jump;\nend;\n";
    assert_eq!((editor.write("bridge.uw", fight), editor.write("shore.uw", asks)), (vec![], vec![]));
    let told = editor.at("hover", "shore.uw", asks, "Bridge.wo|n", json!({}))["result"]["contents"]["value"].clone();
    assert!(told.as_str().is_some_and(|told| told.contains("Mission.won") && told.contains("won the last time")), "{told}");
    editor.offers(MINE, "Bridge.|", &["start", "win", "lose", "won"]);
    // one that is only half written is a fight all the same
    assert!(!editor.write("bridge.uw", &fight.replace("spawn 3 SeaRaider;", "spawn foes SeaRaider;")).is_empty());
    assert_eq!(editor.write("shore.uw", &format!("{asks}\n")), []);
    editor.write("shore.uw", "");
    editor.write("bridge.uw", "");
    assert_eq!(editor.write("mine.uw", MINE), []);
}

/// `type Market = (Poor, Steady, Good);` before it is saved: its names are known, also in another file.
fn a_kind_of_your_own(editor: &mut Editor) {
    let workshop = include_str!("../../../pieces/workshop/workshop.uw");
    assert_eq!(editor.write("workshop.uw", workshop), []);
    let other = format!("{OTHER}\nprocedure Better;\nbegin\n  if market < Good then\n    market := Good;\n  message('{{Market[market]}} of {{Market.count}}');\nend;\n");
    assert_eq!(editor.write("other.uw", &other), []);
    let wrong = editor.write("workshop.uw", &workshop.replace("(Poor, Steady, Good)", "(Poor, Steady, Rain)"));
    assert!(wrong.iter().any(|(line, told)| *line == 2 && told.contains("`Rain` is a sound")), "{wrong:?}");
    editor.write("workshop.uw", workshop);
    editor.offers(MINE, "myGoal := Ste|", &["Steady"]);
    editor.write("other.uw", OTHER);
    editor.write("workshop.uw", "");
    editor.write("mine.uw", MINE);
}

/// What the piece `rumours` is made of is no mistake in an editor either, and a mistake is told where it stands.
fn a_list_and_a_talk_that_remembers(editor: &mut Editor) {
    let rumours = include_str!("../../../pieces/rumours/rumours.uw");
    assert_eq!(editor.write("rumours.uw", rumours), []);
    let wrong = editor.write("rumours.uw", &rumours.replace("place.name", "place.nome"));
    let line = rumours.lines().position(|line| line.contains("place.name")).expect("it says where");
    assert!(wrong.len() == 1 && wrong[0].0 == line as u64 + 1, "{wrong:?}");
    editor.write("rumours.uw", "");
    assert_eq!(editor.write("mine.uw", MINE), []);
}

/// A quest, a menu and a screen that stand only in the editor are there for the other files.
fn a_quest_that_was_never_saved(editor: &mut Editor) {
    let quest = "quest FindIt;
begin
  name := 'Find it';
  days := 10;
  reward := 200;

  on finish do
    message('Well done.');
end;
";
    let asks = "menu Lane;
begin
  text := 'A lane. {FindIt.daysLeft} days are left.';

  option 'Look for it.' when not FindIt.active do
  begin
    FindIt.start(KingHarlaus);
    FindIt.note('It was lost here.');
  end;

  option 'Here it is.' when FindIt.active do
    FindIt.finish;

  option 'Give up.' do
  begin
    FindIt.fail;
    OldMill.jump;
  end;

  option 'Read.' do
    Ledger.start;
end;
";
    assert_eq!(editor.write("lane.uw", quest.replace("  name := 'Find it';", "").as_str()).len(), 1);
    editor.write("lane.uw", "");
    assert_eq!(editor.write("quest.uw", quest), []);
    assert_eq!(editor.write("lane.uw", asks), []);
    let told = editor.at("hover", "lane.uw", asks, "FindIt.days|Left", json!({}))["result"]["contents"]["value"].clone();
    assert!(told.as_str().is_some_and(|told| told.contains("the days that are left")), "{told}");
    editor.offers(MINE, "FindIt.|", &["start", "finish", "fail", "note", "active", "daysLeft"]);
    // while it is being written it is a quest all the same
    let other = uri(&editor.dir.join("lane.uw"));
    assert!(!editor.write("quest.uw", &quest.replace("days := 10;", "days := 'ten';\n  every")).is_empty());
    let whole = json!({ "textDocument": { "uri": other }, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 99, "character": 0 } }, "context": { "diagnostics": [] } });
    assert_eq!(editor.ask("textDocument/codeAction", whole)["result"], json!([]));
    assert_eq!(editor.write("lane.uw", &format!("{asks}\n")), []);
    // and when it is gone, it is
    editor.write("quest.uw", "");
    assert!(!editor.write("lane.uw", asks).is_empty());
    assert_eq!((editor.write("lane.uw", ""), editor.write("mine.uw", MINE)), (vec![], vec![]));
}

fn the_words_of_the_language(editor: &mut Editor) {
    let text = "// a way through it
var
  motto: text;
  home: Town;

screen Book;
begin
  label 'Read.' at (50, 600);
  panel
  begin
    label 'More.';
  end;
end;

every 7 days do
begin
  motto := 'Pay your debts.';
  home := Praven;
end;

talk start;
begin
  when game.conversationTroop = KingHarlaus;
  say 'Yes?';

  questions:
  reply 'Again.' do
  begin
    say 'Again, then.';
    goto questions;
  end;

  reply 'Nothing.' do
    close;
end;
";
    assert_eq!(editor.write("words.uw", text), []);
    for (mark, wanted) in [("scr|een Book", "A page of your own"), ("ev|ery 7", "again and again"), ("home: To|wn", "a place on the map"), ("la|bel", "Words on a screen"), ("pan|el", "A frame behind"), ("motto: te|xt", "Words between"), ("go|to questions", "What people say")] {
        let told = editor.at("hover", "words.uw", text, mark, json!({}))["result"]["contents"]["value"].clone();
        let told = told.as_str().unwrap_or_else(|| panic!("nothing is said of {mark}"));
        assert!(told.contains(wanted), "{mark}: {told}");
    }
    let found = editor.at("definition", "words.uw", text, "goto quest|ions", json!({}))["result"].clone();
    assert_eq!(found[0]["range"]["start"]["line"], 25, "{found}");
    let named = editor.at("rename", "words.uw", text, "goto quest|ions", json!({ "newName": "again" }))["result"]["changes"].clone();
    assert_eq!(named.as_object().and_then(|all| all.values().next()).and_then(Value::as_array).map(Vec::len), Some(2), "{named}");
    // everything that is offered is said in English
    let turkish = |c: char| "çğışöüÇĞİŞÖÜ".contains(c);
    for typed in ["|", "Player.|", "troop.|", "scr|"] {
        let shown = Value::from(editor.offered(MINE, typed)).to_string();
        assert!(!shown.contains(turkish), "`{typed}`: {}", &shown[shown.find(turkish).unwrap_or(0).saturating_sub(80)..][..100]);
    }
    assert_eq!((editor.write("words.uw", ""), editor.write("mine.uw", MINE)), (vec![], vec![]));
}

fn a_trap_is_a_warning(editor: &mut Editor) {
    let text = "procedure Look;
begin
  message('A trap.');
end;

menu Stuck;
begin
  text := 'Nothing leads out of here.';

  option 'Wait.' do
    message('You wait.');
end;
";
    editor.type_in("stuck.uw", text);
    let version = editor.version;
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["version"] == version)["params"]["diagnostics"].clone();
    assert_eq!((told.as_array().map(Vec::len), &told[0]["severity"]), (Some(1), &json!(2)), "{told}");
    assert!(told[0]["range"]["start"]["line"].as_u64().is_some_and(|line| (5..10).contains(&line)), "{told}");
    // a mistake elsewhere takes nothing away from it, and lines left out for that make no new ones
    let told = editor.write("stuck.uw", &text.replace("    message('You wait.');", "    Stuk.jump;"));
    assert_eq!(told.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [11], "{told:?}");
    assert_eq!(editor.write("stuck.uw", ""), []);
}

fn a_save_takes_names_away(editor: &mut Editor, dir: &Path) {
    let less = MINE.replace("procedure Reward", "procedure Bestow").replace("  Reward(Player, 5);\n", "").replace("Player.reward(", "Player.bestow(");
    assert_eq!(editor.write("mine.uw", &less), []);
    std::fs::write(dir.join("mine.uw"), &less).expect("write");
    let saved = json!({ "jsonrpc": "2.0", "method": "textDocument/didSave", "params": { "textDocument": { "uri": uri(&dir.join("mine.uw")) } } });
    editor.send(&saved);
    // the other file still calls it, and hears of that without being touched
    let other = uri(&dir.join("other.uw"));
    let told = editor.wait(&|message| message["method"] == "textDocument/publishDiagnostics" && message["params"]["uri"] == other.as_str() && message["params"]["diagnostics"][0].is_object());
    assert!(told["params"]["diagnostics"][0]["message"].as_str().is_some_and(|told| told.contains("Reward")), "{told}");
}
