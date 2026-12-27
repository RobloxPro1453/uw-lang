//! UW as a modder reads and writes it: Pascal (`docs/DIL_PASCAL.md`).
//!
//! The compiler proper works on its plain text (`uw_core::native`, `uw_decomp::records::form`). This module turns
//! that text into Pascal and back. Both directions go through one tree ([`tree`]), and the plain text a Pascal
//! file becomes keeps every statement on the line the modder wrote it on, so an error names the right line.

pub mod brought;
mod cards;
pub mod change;
mod counts;
pub mod fields;
mod everyday;
mod front;
pub mod inner;
mod kinds;
mod later;
mod network;
mod options;
mod loops;
pub mod missions;
pub mod names;
mod plain;
pub mod quests;
mod read;
mod rows;
pub mod hints;
pub mod types;
pub mod screens;
mod token;
mod write;

use std::collections::HashMap;

pub use cards::{Cards, Made};
pub use front::{Front, Knows, Laid, Reading, Said, There, Wrong};
pub use rows::{Answer, Asked};
pub use read::{read, read_lines};
pub use token::{camel, snake, Error, RESERVED};
pub use write::write;

use token::Token;

/// What a file holds, line by line.
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Comment(String),
    Blank,
    Line(Line),
    /// `head { body }`. `more`: this one goes on what the one before began (`else`).
    Block { head: Line, body: Vec<Node>, more: bool },
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Line {
    at: usize,
    tokens: Vec<Token>,
    /// what is said behind it: `… // why`
    note: Option<String>,
}

/// The things of the game by their names: `king_harlaus` is a `troop`.
#[derive(Debug, Default, Clone)]
pub struct Things {
    /// name -> the kind it means when it stands alone
    kinds: HashMap<String, String>,
    /// functions that answer with a text, by the name the modder calls them -> the script's own
    /// (`get_prosperity_text` -> `get_prosperity_text_to_s50`)
    texts: HashMap<String, String>,
    /// the modder's own quests (see `quests.rs`)
    quests: std::collections::HashSet<String>,
    /// the modder's own missions (see `missions.rs`)
    missions: std::collections::HashSet<String>,
    /// the functions and the constants, by name
    functions: std::collections::HashSet<String>,
    /// the names the game has: what the mod adds changes nothing about them
    settled: std::sync::Arc<std::collections::HashSet<String>>,
}

/// Whose name it is when several kinds have it: `Praven` is the town, its scene is `scene.praven`.
const FIRST: &[&str] = &["troop", "faction", "party", "item", "quest", "menu", "presentation", "mission", "party_template", "scene", "map_icon", "sound", "track", "mesh", "scene_prop"];

fn rank(kind: &str) -> usize {
    FIRST.iter().position(|first| *first == kind).unwrap_or(FIRST.len())
}

impl Things {
    /// What the game or the mod has under this name: `troop`, `sound` …
    pub fn kind_of(&self, name: &str) -> Option<&str> {
        self.kinds.get(name).map(String::as_str)
    }

    /// From here on only the mod adds to them; its files say which of two they mean ([`names`]).
    pub fn settle(&mut self) {
        self.settled = std::sync::Arc::new(self.kinds.keys().cloned().collect());
    }

    pub fn add(&mut self, kind: &str, name: &str) {
        if self.settled.contains(name) {
            return;
        }
        let known = self.kinds.entry(name.to_owned()).or_insert_with(|| kind.to_owned());
        if (rank(kind), kind) < (rank(known), known.as_str()) {
            *known = kind.to_owned();
        }
    }

    /// Adds every card of a file in the compiler's plain text.
    pub fn add_plain(&mut self, text: &str, meant: &dyn Fn(&str) -> String) {
        let mut from = 0;
        for line in text.split_inclusive('\n') {
            let start = from;
            from += line.len();
            if !line.starts_with(|c: char| c.is_ascii_lowercase()) {
                continue;
            }
            let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
            let (kind, name) = (words.next(), words.next());
            if let (Some("fn" | "answers"), Some(script)) = (kind, name) {
                let body = text[start..].split("\n}").next().unwrap_or_default();
                let number = kind == Some("fn") && (body.contains("reg0 =") || body.contains(" return "));
                if let Some((short, _)) = crate::native::text_answer(script).filter(|_| !number) {
                    self.texts.entry(short.to_owned()).or_insert_with(|| script.to_owned());
                }
                continue;
            }
            if let (Some(kind), Some(name)) = (kind, name)
                && !matches!(kind, "fn" | "on" | "every" | "talk")
                && line[kind.len()..].starts_with(' ')
            {
                self.add(&meant(kind), name);
            }
        }
    }

    /// Adds every card of a Pascal file; `meant` says what kind of record a card's word is.
    pub fn add_pascal(&mut self, text: &str, meant: &dyn Fn(&str) -> String) {
        for (at, _) in text.match_indices(": text;") {
            // `function Title(someone): text;`: the first line may have been broken
            let head = text[..at].rfind("\nfunction ").map(|start| start + 1).or(text.starts_with("function ").then_some(0)).map(|start| &text[start + 9..at]);
            let Some(head) = head.filter(|head| !head.contains(":=") && !head.contains("begin")) else { continue };
            let name = snake(head.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or_default());
            if !name.is_empty() && crate::native::text_answer(&name).is_none() {
                self.texts.entry(name.clone()).or_insert_with(|| format!("{name}_to_s0"));
            }
        }
        self.quests.extend(text.lines().filter_map(|line| line.strip_prefix(quests::LIVES)).map(str::to_owned));
        self.missions.extend(text.lines().filter_map(|line| line.strip_prefix(missions::LIVES)).map(str::to_owned));
        for line in text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_alphabetic())) {
            let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '&')).filter(|word| !word.is_empty());
            if let (Some(kind), Some(name)) = (words.next(), words.next()) {
                // `questFrom := KingHarlaus;` tells of nothing
                let behind = line[kind.len()..].starts_with(' ') && !line[kind.len()..].trim_start().starts_with(":=");
                let kind = snake(kind);
                if matches!(kind.as_str(), "function" | "const") && behind {
                    self.functions.insert(snake(name));
                }
                if kind == "const" && line.contains("; const ") {
                    // the names of a `type` stand on one line
                    let pieces = cards::pieces(line, 0, 1);
                    let said = |n: usize| pieces.get(n).and_then(cards::word).unwrap_or_default();
                    self.functions.extend((0..pieces.len()).filter(|n| said(*n) == "const").map(|n| snake(said(n + 1))));
                }
                if !matches!(kind.as_str(), "procedure" | "function" | "const" | "on" | "every" | "talk" | "begin" | "end" | "extend" | "card" | "record" | "var" | "type") && behind {
                    self.add(&meant(&kind), &snake(name));
                }
            }
        }
    }

    /// A value of the plain text with the kind before every name that stands alone: `[praven]` is `[party.praven]`.
    pub fn with_kinds(&self, value: &str) -> String {
        let (mut out, mut inside) = (String::new(), false);
        let mut rest = value;
        while let Some(c) = rest.chars().next() {
            let word = if inside { 0 } else { rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len()) };
            if word == 0 {
                inside ^= c == '"' && !out.ends_with('\\');
                out.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
            let name = &rest[..word];
            // a record may be called `1`; here that is the number
            if let Some(kind) = self.kind(name).filter(|_| !name.starts_with(|c: char| c.is_ascii_digit()) && !out.ends_with('.') && !rest[word..].starts_with(['.', '('])) {
                out.extend([kind, "."]);
            }
            out.push_str(name);
            rest = &rest[word..];
        }
        out
    }

    /// The things as lines [`Things::add_plain`] reads.
    pub fn plain(&self) -> String {
        let mut lines: Vec<String> = self.kinds.iter().map(|(name, kind)| format!("{kind} {name}\n")).collect();
        lines.extend(self.texts.values().map(|script| format!("answers {script}\n")));
        lines.sort();
        lines.concat()
    }

    /// The names of the game's things and the mod's.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.kinds.keys().map(String::as_str)
    }

    /// What kind of thing the name alone means.
    pub fn kind(&self, name: &str) -> Option<&str> {
        self.kinds.get(name).map(String::as_str)
    }

    /// The script a function that answers with a text is, by the name the modder calls it.
    pub fn text_script(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    /// The name such a script goes by.
    pub fn text_name<'s>(&self, script: &'s str) -> Option<&'s str> {
        let (name, _) = crate::native::text_answer(script)?;
        (self.text_script(name) == Some(script)).then_some(name)
    }

    fn has(&self, name: &str) -> bool {
        self.kinds.contains_key(name)
    }
}

/// Does `step` to each, on as many threads as the machine has.
pub fn each<T: Send, U: Send>(items: Vec<T>, step: &(dyn Fn(T) -> U + Sync)) -> Vec<U> {
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let size = items.len().div_ceil(threads).max(1);
    let mut items = items.into_iter();
    let parts: Vec<Vec<T>> = std::iter::from_fn(|| Some(items.by_ref().take(size).collect::<Vec<_>>()).filter(|part| !part.is_empty())).collect();
    std::thread::scope(|scope| {
        let running: Vec<_> = parts.into_iter().map(|part| scope.spawn(move || part.into_iter().map(step).collect::<Vec<_>>())).collect();
        running.into_iter().flat_map(|thread| thread.join().expect("no step panics")).collect()
    })
}

/// Do two plain texts say the same, spaces, line breaks and comments aside?
pub fn same_plain(a: &str, b: &str) -> Result<(), String> {
    let (a, b) = (plain::parse(a).map_err(|e| e.to_string())?, plain::parse(b).map_err(|e| e.to_string())?);
    plain::difference(&a, &b).map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn things() -> Things {
        let mut things = Things::default();
        for (kind, name) in [("troop", "king_harlaus"), ("faction", "swadia"), ("party", "praven"), ("scene", "praven"), ("mesh", "pic_camp"), ("item", "bread")] {
            things.add(kind, name);
        }
        things
    }

    fn both(plain: &str, pascal: &str) {
        let written = write(plain, &things()).unwrap();
        assert_eq!(written, pascal);
        let back = read(&written, &things()).unwrap();
        same_plain(plain, &back).unwrap_or_else(|e| panic!("{e}\n{back}"));
    }

    #[test]
    fn each_constant_of_a_line_is_known() {
        let mut things = things();
        things.add_pascal("const Zork = 0; const Rain = 1; const ZorkNames = ['a; const Bee = 2', 'b'];\n", &str::to_owned);
        assert!(read("procedure Go;\nbegin\n  message('{Rain} {Zork}');\nend;\n", &things).unwrap().contains("{rain} {zork}"));
    }

    #[test]
    fn an_empty_row_is_not_an_empty_group() {
        let plain = "faction a {\n    relations ()\n    stats {}\n    ranks []\n    more [(), {}]\n}\n";
        let pascal = write(plain, &Things::default()).unwrap();
        assert!(pascal.contains("relations := (,);") && pascal.contains("stats := ();"), "{pascal}");
        same_plain(plain, &read(&pascal, &Things::default()).unwrap()).unwrap();
    }

    #[test]
    fn a_text_says_a_value_as_the_code_does() {
        both(
            "fn pay(troop_no) {\n    message(\"{troop_no.gold} of {troop.king_harlaus.name}, {sir/madam} {playername} {reg0?a:b} {He}\")\n    reg0 = 1\n}\n",
            "function Pay(troopNo);\nbegin\n  Message('{troopNo.gold} of {KingHarlaus.name}, {sir/madam} {playername} {result?a:b} {He}');\n  result := 1;\nend;\n",
        );
    }

    #[test]
    fn variables_of_an_event_and_the_branches_of_a_case() {
        let plain = read("every 1 hour do\nvar\n  n: integer;\nbegin\n  n := 1;\nend;\n", &things()).unwrap();
        assert!(plain.contains("var n = integer"), "{plain}");
        let error = |text: &str| read(text, &things()).unwrap_err().to_string();
        assert!(error("procedure A;\nbegin\n  case n of 1: B(); 1: C(); end;\nend;\n").contains("never runs"));
        assert!(error("procedure A;\nbegin\n  case n of 5..1: B(); end;\nend;\n").contains("`1..5`"));
        assert!(error("var n: integer;\n").contains("between its first line and its `begin`"));
    }

    #[test]
    fn a_card_of_a_kind_of_two_words_is_known() {
        let mut things = Things::default();
        things.add_pascal("partyTemplate MyBand;\nbegin\nend;\n", &|kind| kind.to_owned());
        assert_eq!(things.kind("my_band"), Some("party_template"));
    }

    #[test]
    fn a_thing_with_a_slot_in_a_text() {
        let plain = read("procedure A;\nbegin\n  Message('{KingHarlaus[5]} {KingHarlaus}');\nend;\n", &things()).unwrap();
        assert!(plain.contains("{troop.king_harlaus[5]} {troop.king_harlaus}"), "{plain}");
    }

    #[test]
    fn a_name_alone_gets_its_kind() {
        let mut things = Things::default();
        things.add_plain("troop harlaus {\nparty praven {\nanimation 1 {\nkingdom mine {\n", &|kind| if kind == "kingdom" { "faction" } else { kind }.to_owned());
        assert_eq!(things.with_kinds("[praven, party.harlaus, mine, -1, \"praven\", f(harlaus)]"), "[party.praven, party.harlaus, faction.mine, -1, \"praven\", f(troop.harlaus)]");
    }

    #[test]
    fn a_card() {
        both(
            "// Swadia\nfaction swadia {\n    name \"Kingdom of Swadia\"\n    coherence 0.9\n    relations [(outlaws, -0.05)]\n    look {color 0xff, icon none}\n}\n",
            "// Swadia\nfaction Swadia;\nbegin\n  name := 'Kingdom of Swadia';\n  coherence := 0.9;\n  relations := [(outlaws, -0.05)];\n  look := (color: 0xff; icon: none);\nend;\n",
        );
    }

    #[test]
    fn code() {
        both(
            "fn pay(town, amount) {\n    if town.lord == troop.king_harlaus and not amount != 3 {\n        town.gold += amount\n    } else if amount > 5 {\n        message(\"Don't\")\n        spend(amount = 2)\n    } else {\n        amount = 1\n    }\n    for x in towns where x != party.praven and x != scene.praven {\n        x.gold = x.gold % 2\n    }\n}\n",
            "procedure Pay(town, amount);\nbegin\n  if town.lord = KingHarlaus and not amount <> 3 then\n    town.gold += amount\n  else if amount > 5 then\n  begin\n    Message(\"Don't\");\n    Spend(amount := 2);\n  end\n  else\n    amount := 1;\n  for x in towns where x <> Praven and x <> scene.praven do\n    x.gold := x.gold mod 2;\nend;\n",
        );
    }

    #[test]
    fn events_and_talk() {
        both(
            "menu camp {\n    on open {\n        game.background_mesh = mesh.pic_camp\n    }\n\n    option rest \"Rest.\" when gold >= 5 { screen.return() }\n}\n\ntalk start with troop.king_harlaus {\n    say \"Hello, {playername}.\"\n    reply \"Bye.\" {\n        when {\n            gold > 1\n        }\n        close\n    }\n}\n",
            "menu Camp;\nbegin\n  on open do\n    game.backgroundMesh := PicCamp;\n\n  option rest 'Rest.' when gold >= 5 do\n    screen.return();\nend;\n\ntalk start with KingHarlaus;\nbegin\n  say 'Hello, {playername}.';\n  reply 'Bye.' do\n  begin\n    when\n    begin\n      gold > 1;\n    end;\n    close;\n  end;\nend;\n",
        );
    }

    #[test]
    fn a_statement_stays_on_its_line() {
        let back = read("procedure Pay(a);\nbegin\n  if a = 1 then\n  begin\n    b := 2;\n  end;\n  c := 3;\nend;\n", &things()).unwrap();
        let lines: Vec<&str> = back.lines().map(str::trim).collect();
        assert_eq!((lines[2], lines[4], lines[6]), ("if a == 1 {", "b = 2", "c = 3"));
    }

    #[test]
    fn mistakes_are_said() {
        let says = |text: &str| read(text, &things()).unwrap_err().to_string();
        assert!(says("menu X;\nbegin\n  name = 'a';\nend;\n").contains("line 3: `:=` gives a value"));
        assert!(says("procedure X;\nbegin\n  a = 1;\nend;\n").contains("line 3: `:=` gives a value"));
        assert!(says("menu X;\nbegin\n  name := 'a';\n").contains("`end` is missing"));
        assert!(says("menu X;\nbegin\n  name := 'a;\nend;\n").contains("line 3: this text has no closing `'`"));
        assert!(says("procedure X;\nbegin\n  if a = 1\n    b := 1;\nend;\n").contains("`then` is missing"));
    }

    #[test]
    fn a_function_that_answers_with_a_text() {
        let mut things = things();
        things.add_plain("fn wealth_to_s50(town) {\n    s50 = \"Poor\"\n}\n\nfn seek_to_s11(town) {\n    reg0 = 1\n}\n", &str::to_owned);
        let plain = "fn wealth_to_s50(town) {\n    s50 = \"Poor\"\n    s50 = \"{s50}, {reg0}\"\n    reg0 = seek_to_s11(town)\n}\n";
        let pascal = "function Wealth(town): text;\nbegin\n  result := 'Poor';\n  result := '{result}, {reg0}';\n  reg0 := SeekToS11(town);\nend;\n";
        assert_eq!(write(plain, &things).unwrap(), pascal);
        same_plain(plain, &read(pascal, &things).unwrap()).unwrap();
        // outside it `result` is a number again; the modder's own is found by its first line
        let own = "function Rank(who: Troop): text;\nbegin\n  result := Wealth(who.home);\nend;\n\nprocedure Pay;\nbegin\n  result := 1;\n  title := Rank(KingHarlaus);\nend;\n";
        things.add_pascal(own, &str::to_owned);
        let back = read(own, &things).unwrap();
        for line in ["fn rank_to_s0(who) {", "var who = troop", "s0 = wealth_to_s50(who.home)", "reg0 = 1", "title = rank_to_s0(troop.king_harlaus)"] {
            assert!(back.contains(line), "{line}\n{back}");
        }
    }

    #[test]
    fn loops_and_choices_become_what_the_game_has() {
        let of = |body: &str| {
            let plain = read(&format!("procedure X(n);\nbegin\n{body}\nend;\n"), &things()).unwrap();
            plain.lines().map(str::trim).filter(|line| !line.is_empty()).skip(1).collect::<Vec<_>>().join(" ").trim_end_matches(" }").to_owned()
        };
        assert_eq!(of("for i := 1 to 4 do inc(n, i);"), "for i in 1..5 { n += i");
        assert_eq!(of("for i := n downto 0 do dec(n);"), "for i in 0..n + 1 backwards { n -= 1");
        assert_eq!(of("while n > 3 do n -= 1;"), "loop_more_1 = 1000000 for loop_1 in 0..loop_more_1 { if n > 3 { n -= 1 } else { loop_more_1 = 0");
        assert_eq!(of("repeat n += 1; until n = 5;"), "loop_more_1 = 1000000 for loop_1 in 0..loop_more_1 { n += 1 if n == 5 { loop_more_1 = 0");
        assert_eq!(of("case n of 1: a := 1; 2, 5..9: a := 2; else a := 3; end;"), "if n == 1 { a = 1 } else if n == 2 or n in 5..10 { a = 2 } else { a = 3");
        // nothing after a `break` is done, in this turn or another
        assert_eq!(
            of("for i := 1 to 4 do begin if i = n then break; a := i; end;"),
            "loop_more_1 = 1 for i in 1..5 { if loop_more_1 == 1 { loop_turn_1 = 1 if i == n { loop_turn_1 = 0 loop_more_1 = 0 } if loop_turn_1 == 1 { a = i"
        );
        assert_eq!(of("if n = 1 then exit; a := 1;"), "loop_stay = 1 if n == 1 { loop_stay = 0 } if loop_stay == 1 { a = 1");
        // the game's own `continue` stays what it is
        assert_eq!(of("for i in 0..4 do begin if i = n then continue; a := i; end;"), "for i in 0..4 { if i == n { continue } a = i");
        let wrong = read("procedure X;\nbegin\n  break;\nend;\n", &things()).unwrap_err().to_string();
        assert!(wrong.contains("line 3: `break` stands in a loop"), "{wrong}");
    }

    #[test]
    fn a_return_ends_the_function() {
        let mut things = things();
        let of = |text: &str, things: &Things| read(text, things).unwrap().lines().map(str::trim).filter(|line| !line.is_empty()).skip(1).collect::<Vec<_>>().join(" ");
        assert_eq!(of("function X(n): integer;\nbegin\n  if n = 1 then return 5;\n  return 6;\nend;\n", &things), "loop_stay = 1 if n == 1 { reg0 = 5 loop_stay = 0 } if loop_stay == 1 { reg0 = 6 } }");
        // nothing comes after these
        assert_eq!(of("function X(n): integer;\nbegin\n  if n = 1 then return 5 else return 6;\nend;\n", &things), "if n == 1 { return 5 } else { return 6 } }");
        assert!(of("procedure X(n);\nbegin\n  for i := 1 to 4 do\n    if i = n then return;\nend;\n", &things).contains("loop_more_1 = 0"));
        let rank = "function Rank(who: Troop): text;\nbegin\n  if who.level > 5 then return 'old';\n  return 'new';\nend;\n";
        things.add_pascal(rank, &str::to_owned);
        assert!(of(rank, &things).contains("{ s0 = \"old\" loop_stay = 0 } if loop_stay == 1 { s0 = \"new\" }"), "{}", of(rank, &things));
    }

    #[test]
    fn a_line_that_became_three_is_still_that_line() {
        let (plain, lines) = read_lines("procedure X(a);\nbegin\n  if a = 1 then b := 2;\n  if a = 1 then b := 2;\n  c := 3;\nend;\n", &things()).unwrap();
        let at = plain.lines().position(|line| line.trim() == "c = 3").unwrap();
        assert_eq!(lines[at], 5);
    }

    #[test]
    fn a_constant() {
        for text in ["const wage = 12;\n", "const wage := 12;\n"] {
            assert_eq!(read(text, &things()).unwrap(), "const wage = 12\n");
        }
        assert_eq!(read("const king = KingHarlaus;\n", &things()).unwrap(), "const king = troop.king_harlaus\n");
    }

    #[test]
    fn odd_names_survive() {
        both("skin 0 {\n    id m_handL\n    end 3\n    town_1 x_2\n}\n", "skin 0;\nbegin\n  id := &m_handL;\n  &end := 3;\n  town_1 := x_2;\nend;\n");
    }

    /// All of an exported Native, to Pascal and back: `UW_EXPORT=<folder> cargo test -p uw_core --lib pascal -- --ignored`.
    /// With `UW_PASCAL=<folder>` the Pascal text is left there to look at.
    #[test]
    #[ignore = "needs a folder `uw new` made"]
    fn an_export_comes_back() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.path()) {
                if entry.is_dir() { files(&entry, out) } else if entry.extension().is_some_and(|e| e == "uw") { out.push(entry) }
            }
        }
        let dir = std::path::PathBuf::from(std::env::var("UW_EXPORT").unwrap());
        let mut all = Vec::new();
        files(&dir, &mut all);
        let texts: Vec<(std::path::PathBuf, String)> = all.into_iter().map(|path| (path.clone(), std::fs::read_to_string(path).unwrap())).collect();
        let mut things = Things::default();
        texts.iter().filter(|(path, _)| !path.ends_with("names.uw")).for_each(|(_, text)| things.add_plain(text, &str::to_owned));
        let mut wrong = Vec::new();
        for (path, text) in &texts {
            let name = path.strip_prefix(&dir).unwrap();
            let step = write(text, &things).map_err(|e| format!("write {e}")).and_then(|pascal| {
                if let Ok(out) = std::env::var("UW_PASCAL") {
                    let to = std::path::Path::new(&out).join(name);
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::fs::write(to, &pascal).unwrap();
                }
                let back = read(&pascal, &things).map_err(|e| format!("read {e}"))?;
                same_plain(text, &back)
            });
            wrong.extend(step.err().map(|e| format!("{}: {e}", name.display())));
        }
        wrong.iter().take(25).for_each(|line| println!("{line}"));
        assert!(wrong.is_empty(), "{} of {} files", wrong.len(), texts.len());
    }
}
