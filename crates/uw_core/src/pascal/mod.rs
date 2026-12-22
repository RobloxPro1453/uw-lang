//! UW as a modder reads and writes it: Pascal (`docs/DIL_PASCAL.md`).
//!
//! The compiler proper works on its plain text (`uw_core::native`, `uw_decomp::records::form`). This module turns
//! that text into Pascal and back. Both directions go through one tree ([`tree`]), and the plain text a Pascal
//! file becomes keeps every statement on the line the modder wrote it on, so an error names the right line.

mod cards;
mod plain;
mod read;
mod token;
mod write;

use std::collections::HashMap;

pub use cards::{Cards, Made};
pub use read::read;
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
}

/// Whose name it is when several kinds have it: `Praven` is the town, its scene is `scene.praven`.
const FIRST: &[&str] = &["troop", "faction", "party", "item", "quest", "menu", "presentation", "mission", "party_template", "scene", "map_icon", "sound", "track", "mesh", "scene_prop"];

fn rank(kind: &str) -> usize {
    FIRST.iter().position(|first| *first == kind).unwrap_or(FIRST.len())
}

impl Things {
    pub fn add(&mut self, kind: &str, name: &str) {
        let known = self.kinds.entry(name.to_owned()).or_insert_with(|| kind.to_owned());
        if (rank(kind), kind) < (rank(known), known.as_str()) {
            *known = kind.to_owned();
        }
    }

    /// Adds every card of a file in the compiler's plain text.
    pub fn add_plain(&mut self, text: &str, meant: &dyn Fn(&str) -> String) {
        for line in text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase())) {
            let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
            if let (Some(kind), Some(name)) = (words.next(), words.next())
                && !matches!(kind, "fn" | "on" | "every" | "talk")
                && line[kind.len()..].starts_with(' ')
            {
                self.add(&meant(kind), name);
            }
        }
    }

    /// Adds every card of a Pascal file; `meant` says what kind of record a card's word is.
    pub fn add_pascal(&mut self, text: &str, meant: &dyn Fn(&str) -> String) {
        for line in text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_alphabetic())) {
            let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '&')).filter(|word| !word.is_empty());
            if let (Some(kind), Some(name)) = (words.next(), words.next()) {
                let kind = snake(kind);
                if !matches!(kind.as_str(), "procedure" | "function" | "on" | "every" | "talk" | "begin" | "end" | "extend" | "card") && line[kind.len()..].starts_with(' ') {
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
        lines.sort();
        lines.concat()
    }

    /// What kind of thing the name alone means.
    pub fn kind(&self, name: &str) -> Option<&str> {
        self.kinds.get(name).map(String::as_str)
    }

    fn has(&self, name: &str) -> bool {
        self.kinds.contains_key(name)
    }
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
            "fn pay(town, amount) {\n    if town.lord == troop.king_harlaus and not amount != 3 {\n        town.gold += amount\n    } else if amount > 5 {\n        message(\"Don't\")\n        spend(amount = 2)\n    } else {\n        return 1\n    }\n    for x in towns where x != party.praven and x != scene.praven {\n        x.gold = x.gold % 2\n    }\n}\n",
            "procedure Pay(town, amount);\nbegin\n  if town.lord = KingHarlaus and not amount <> 3 then\n    town.gold += amount\n  else if amount > 5 then\n  begin\n    Message(\"Don't\");\n    Spend(amount := 2);\n  end\n  else\n    return 1;\n  for x in towns where x <> Praven and x <> scene.praven do\n    x.gold := x.gold mod 2;\nend;\n",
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
