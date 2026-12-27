//! What can be written next in a Pascal file: the modder's own names first, then the game's, by what stands before
//! the cursor.

use std::collections::HashSet;

use uw_atlas::Atlas;
use uw_core::native::words::{self as native, type_meant, Role as Does};
use uw_core::native::Native;
use uw_core::pascal::{self, camel, missions, quests, snake, Things};
use uw_decomp::project::kind_said;

use super::code::{Code, Item, Kind, Part, Role, Token};
use super::index::{kind_meant, Decl, Index, Param};

pub(super) const FUNCTION: u32 = 3;
const FIELD: u32 = 5;
const VARIABLE: u32 = 6;
const VALUE: u32 = 12;
const KEYWORD: u32 = 14;
const SNIPPET: u32 = 15;
const CONSTANT: u32 = 21;

/// One thing to offer. `rank`: the lower, the sooner.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Offer {
    pub label: String,
    pub kind: u32,
    /// what stands right behind the name: `(who: Troop)`
    pub signature: String,
    pub detail: String,
    pub note: String,
    pub rank: u8,
    /// a snippet of the editor's, when more than the name is written
    pub snippet: Option<String>,
}

impl Offer {
    fn new(label: impl Into<String>, kind: u32, detail: impl Into<String>, rank: u8) -> Offer {
        Offer { label: label.into(), kind, signature: String::new(), detail: detail.into(), note: String::new(), rank, snippet: None }
    }
}

/// A kind as a modder writes it: `Troop`, `integer`.
pub(super) fn kind_word(is: &str) -> String {
    camel(is, !matches!(is, "integer" | "real" | "boolean" | "text" | "number" | "string"))
}

/// All that is known of the project while something is written in it.
pub(super) struct World<'w> {
    pub index: &'w Index,
    pub native: &'w Native<'static>,
    pub atlas: &'static Atlas,
    pub things: &'w Things,
}

/// The words that begin something in a file, and what comes with them.
const TOP: [(&str, &str, &str); 14] = [
    ("procedure", "something to do, by a name", "procedure ${1:Heal}(${2:who: Troop});\nbegin\n  $0\nend;"),
    ("function", "something to work out and answer", "function ${1:PriceOf}(${2:place: Town}): ${3:integer};\nbegin\n  return $0;\nend;"),
    ("menu", "a text and what can be chosen", "menu ${1:OldMill};\nbegin\n  text := '${2:The wheel has not turned for years.}';\n\n  option '${3:Leave.}' do\n    Town.jump;\nend;"),
    ("screen", "a screen of your own", "screen ${1:Ledger};\nbegin\n  label '${2:Your ledger}' size 2;\n  $0\n  button 'Done' do\n    close;\nend;"),
    ("hud", "stays on the screen while you play", "hud ${1:Purse};\nbegin\n  label '${2:{Player.gold\\} denars}';\nend;"),
    ("hud … over", "stays on the screen in the fights you name", "hud ${1:Breath} over ${2:LeadCharge};\nbegin\n  label '${3:{Player.gold\\} denars}';\nend;"),
    ("talk", "a talk with somebody", "talk start;\nbegin\n  when game.conversationTroop = ${1:KingHarlaus};\n  say '${2:Yes?}';\n\n  reply '${3:Nothing.}' do\n    close;\nend;"),
    ("every", "again and again on the map", "every ${1:7 days} do\nbegin\n  $0\nend;"),
    ("message", "what players tell each other", "message ${1:Scored}(${2:points: integer}) to ${3:players};\n\non ${1:Scored} do\n  $0"),
    ("record", "fields of your own for the things of the game", "record ${1:Town};\n  ${2:savings}: ${3:integer};\nend;"),
    ("var", "what the whole mod shares and the save keeps", "var\n  ${1:daysToGo}: ${2:integer};"),
    ("const", "a number that never changes", "const ${1:rent} = ${2:20};"),
    ("type", "a kind of your own, with names in place of numbers", "type ${1:Sky} = (${2:Clear, Rainy, Stormy});"),
    ("extend", "add to something the game has", "extend ${1:menu} ${2:Town};\nbegin\n  $0\nend;"),
];

/// What begins a statement.
const DOES: [(&str, &str); 16] = [
    ("if", "if ${1:Player.gold > 100} then\n  $0"),
    ("for", "for ${1:place} in ${2:towns} do\n  $0"),
    ("while", "while ${1:n < 5} do\n  $0"),
    ("repeat", "repeat\n  $0\nuntil ${1:n = 5};"),
    ("case", "case ${1:Player.level} of\n  1: $0;\nend;"),
    ("begin", "begin\n  $0\nend;"),
    ("after", "after ${1:3 days} do\n  $0"),
    ("wait", "wait ${1:2 seconds};"),
    ("message", "message('$1');"),
    ("inc", "inc(${1:Player.gold}, ${2:1});"),
    ("dec", "dec(${1:Player.gold}, ${2:1});"),
    ("return", "return"),
    ("break", "break;"),
    ("continue", "continue;"),
    ("else", "else"),
    ("end", "end;"),
];

const ASKS: [&str; 11] = ["and", "or", "not", "div", "mod", "in", "true", "false", "none", "min", "max"];

/// What the words of [`DOES`] and the others do is said where `uw explain` has it from.
fn told(offer: &mut Offer) {
    if offer.kind == KEYWORD && offer.note.is_empty() {
        offer.note = super::nav::language(&offer.label).unwrap_or_default();
    }
}

/// What stands in a talk.
const TALKS: [(&str, &str); 6] = [("say", "say '$1';"), ("reply", "reply '$1' do\n  $0"), ("reply for", "reply for ${1:place} in ${2:towns} '{${1:place}.name\\}' do\n  $0"), ("when", "when $0;"), ("goto", "goto $0;"), ("close", "close;")];

/// Where the cursor is.
struct Here<'c> {
    code: &'c Code,
    item: Option<&'c Item>,
    /// the byte of the file
    at: usize,
    /// the words before it; in a text those between its braces
    before: Vec<Token>,
    in_text: bool,
    /// the letters of the word that is being written, small
    typed: String,
}

impl Here<'_> {
    /// The variables that are known here.
    fn known(&self) -> Vec<&super::code::Var> {
        let Some(item) = self.item else { return Vec::new() };
        let mut seen = std::collections::HashSet::new();
        let all = item.known(self.at);
        let mut out: Vec<&super::code::Var> = Vec::new();
        for var in &all {
            if var.role != Role::Point && !seen.insert(&var.name) {
                continue;
            }
            // of two loops that call theirs the same, the last one that begins above
            let same = |other: &&&super::code::Var| var.role == Role::Loop && other.role == Role::Loop && other.name == var.name && other.scope == var.scope && self.code.tokens[other.token].start <= self.at;
            out.push(all.iter().rfind(same).unwrap_or(var));
        }
        out
    }

    /// Could this name be meant? Thousands are asked, so nothing is made for those that cannot.
    fn may_be(&self, name: &str) -> bool {
        self.typed.is_empty() || super::nav::holds(name, &self.typed)
    }
}

impl World<'_> {
    /// What a variable of `code` at this place is; empty when it is one and nobody said.
    fn variable(&self, here: &Here, name: &str, deep: u8) -> Option<String> {
        let item = here.item?;
        let var = here.known().into_iter().find(|var| var.name == name && matches!(var.role, Role::Param | Role::Local | Role::Loop))?;
        // `goal := Praven` gives the mod's own variable a value and makes none
        if var.value.is_some() && self.index.called(name).any(|(_, decl)| decl.kind == "var") {
            return None;
        }
        let Some(value) = var.value.filter(|_| var.is.is_empty() && deep < 4) else { return Some(var.is.clone()) };
        // `banker := place.keeper;`
        let mut end = value;
        while end < item.to && !here.code.is(end, ";") {
            end += 1;
        }
        let path = Code::path(&here.code.tokens[..end], &here.code.text, end);
        let first = path.as_ref().is_some_and(|_| path_start(&here.code.tokens[..end], &here.code.text) == value);
        Some(path.filter(|_| first).and_then(|path| self.is(here, &path, deep + 1)).unwrap_or_default())
    }

    /// What a path is: `place.keeper` a `troop`.
    fn is(&self, here: &Here, path: &[Part], deep: u8) -> Option<String> {
        let (first, rest) = path.split_first()?;
        let known = |is: String| Some(is).filter(|is| !is.is_empty());
        let mut kind = match self.variable(here, &first.name, deep) {
            Some(is) => known(is),
            None if first.called => self.index.procedure(&first.name).and_then(|(_, decl)| decl.answer.clone()),
            None => {
                let own = self.index.called(&first.name).find(|(_, decl)| decl.kind == "var").map(|(_, decl)| decl.is.clone());
                let answer = || self.index.procedure(&first.name).and_then(|(_, decl)| decl.answer.clone());
                let card = || self.index.called(&first.name).find(|(_, decl)| self.things.kind(&decl.name).is_none() && self.is_card(decl)).map(|(_, decl)| decl.kind.clone());
                own.or_else(|| self.things.kind(&first.name).map(str::to_owned)).or_else(card).or_else(answer)
            }
        };
        kind = kind.or_else(|| native::kind_of_name(&first.name).map(str::to_owned));
        for part in rest {
            let of = kind.unwrap_or_default();
            let field = self.index.field(&of, &part.name).map(|(_, decl)| decl.is.clone());
            kind = field.or_else(|| self.index.procedure(&part.name).and_then(|(_, decl)| decl.answer.clone())).or_else(|| native::kind_of_name(&part.name).map(str::to_owned));
        }
        kind
    }

    /// What a path is that stands at this byte of the file.
    pub fn kind_at(&self, code: &Code, offset: usize, path: &[Part]) -> Option<String> {
        self.is(&Here { code, item: code.item_at(offset), at: offset, before: Vec::new(), in_text: false, typed: String::new() }, path, 0).filter(|is| !is.is_empty())
    }

    fn is_card(&self, decl: &Decl) -> bool {
        !decl.is_procedure() && !matches!(decl.kind.as_str(), "var" | "field" | "const" | "card" | "talk")
    }

    fn procedure(&self, decl: &Decl, after_dot: bool, rank: u8) -> Offer {
        let shown = if after_dot { Decl { params: decl.params.iter().skip(1).cloned().collect(), ..decl.clone() } } else { decl.clone() };
        let whose = if decl.game { "of the game" } else { "yours" };
        let asks = !shown.params.is_empty();
        let name = camel(&decl.name, !after_dot);
        // `Rank` as the modder wrote it, `rank` behind a dot
        let label = if !after_dot && snake(&decl.written) == decl.name { decl.written.clone() } else { name };
        Offer {
            signature: shown.signature(),
            note: decl.note.clone(),
            snippet: asks.then(|| format!("{label}($0)")),
            ..Offer::new(label, FUNCTION, format!("{} {}{}, {whose}", decl.kind, decl.written, decl.signature()), rank)
        }
    }

    /// What can stand behind the dot of something.
    fn members(&self, path: &[Part], kind: Option<&str>, out: &mut Vec<Offer>) {
        let words = self.native.words();
        let first = &path[0];
        let head = &first.name;
        let alone = path.len() == 1;
        let is_head = alone && words.is_head(head) && !first.big && kind.is_none_or(|kind| kind == head);
        if is_head {
            if let Some(table) = words.heads.get(native::head_meant(head)) {
                let of = uw_core::lower::singular(table);
                for (_, decl) in self.index.files.values().flat_map(|file| file.decls.iter().map(move |decl| (file, decl))) {
                    if self.is_card(decl) && kind_meant(&decl.kind) == of {
                        out.push(Offer::new(camel(&decl.name, true), VALUE, camel(&decl.kind, false), 1));
                    }
                }
            }
        }
        if alone {
            // `occupation.kingdomHero`: what the kit numbers
            let list = format!("{head}.");
            out.extend(self.atlas.constants.iter().filter_map(|constant| Some(Offer::new(camel(self.atlas.said(&constant.name).strip_prefix(&list)?, false), CONSTANT, constant.value.to_string(), 2))));
        }
        // a quest or a mission of the modder's own is started and ended by its name
        if let Some(does) = path.last().and_then(|card| self.own_words(&card.name)) {
            out.extend(does.iter().map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, if matches!(*word, "active" | "daysLeft" | "won") { FIELD } else { FUNCTION }, *what, 0) }));
        }
        let meant = kind.map(type_meant);
        let of = if is_head { Some(head.as_str()) } else { meant };
        let mut seen: HashSet<&str> = HashSet::new();
        for word in words.all() {
            if of.is_none_or(|of| word.subject == of) && word.has_object() != is_head && word.word != "slot" && seen.insert(&word.word) {
                let given: Vec<String> = word.given().map(|name| camel(name.trim_end_matches("_no").trim_end_matches("_id"), false)).collect();
                let called = matches!(word.role, Does::Run) || !given.is_empty();
                let label = camel(&word.word, false);
                let signature = if given.is_empty() { String::new() } else { format!("({})", given.join("; ")) };
                let detail = if is_head { format!("of the game, `{}`", word.op) } else { format!("of a {}, `{}`", kind_word(&word.subject), word.op) };
                let snippet = (!given.is_empty()).then(|| format!("{label}($0)"));
                out.push(Offer { signature, snippet, ..Offer::new(label, if called { FUNCTION } else { FIELD }, detail, 3) });
            }
        }
        if is_head {
            return;
        }
        for (_, decl) in self.index.own() {
            let fits = |is: &str| meant.is_none_or(|meant| type_meant(is) == meant);
            if decl.kind == "field" && fits(&decl.of) {
                let list = if decl.list { "list of " } else { "" };
                out.push(Offer { note: decl.note.clone(), ..Offer::new(decl.written.clone(), FIELD, format!("{list}{}, yours, kept on the {}", kind_word(&decl.is), kind_word(&decl.of)), 0) });
            }
        }
        let told: HashSet<String> = out.iter().map(|offer| snake(&offer.label)).collect();
        for decl in self.index.files.values().flat_map(|file| &file.decls).filter(|decl| decl.is_procedure() && !told.contains(&decl.name)) {
            let Some(Param { name, is, .. }) = decl.params.first() else { continue };
            let is = if is.is_empty() { native::kind_of_name(&snake(name)).unwrap_or("") } else { is };
            // a procedure of the game's is offered only where it is known to fit
            if meant.map_or(!decl.game, |meant| type_meant(is) == meant) {
                out.push(self.procedure(decl, true, if decl.game { 4 } else { 0 }));
            }
        }
        if meant == Some("troop") {
            out.extend(self.native.abilities().into_iter().map(|name| Offer::new(camel(&name, false), FIELD, "of a Troop", 3)));
        }
        out.extend(words.slot_words(meant).map(|(word, space)| Offer::new(camel(word, false), FIELD, format!("kept on the {}", kind_word(space)), 3)));
    }

    /// Names with a value: variables, things, functions, constants. `wanted`: what the place takes, when that is known.
    fn values(&self, here: &Here, wanted: Option<&str>, out: &mut Vec<Offer>) {
        let fits = |is: &str| wanted.is_some_and(|wanted| !is.is_empty() && type_meant(is) == type_meant(wanted));
        // the modder's own that fit, the game's that fit, the modder's others, the rest
        let near = |is: &str, rank: u8| match rank {
            1 if fits(is) => 0,
            1 if wanted.is_some() => 2,
            _ if fits(is) => 1,
            rank => rank,
        };
        for var in here.known().into_iter().filter(|var| matches!(var.role, Role::Param | Role::Local | Role::Loop)) {
            if var.value.is_some() && self.index.called(&var.name).any(|(_, decl)| decl.kind == "var") {
                continue;
            }
            // not the one that is being written
            if here.before.last().is_some_and(|last| here.code.tokens[var.token].start > last.end + 1 && var.role == Role::Loop && var.value.is_some()) {
                continue;
            }
            let is = self.variable(here, &var.name, 0).unwrap_or_default();
            let said = if is.is_empty() { "variable".to_owned() } else { kind_word(&is) };
            out.push(Offer::new(here.code.said(var.token), VARIABLE, format!("{said}, only here"), near(&is, 1)));
        }
        for (_, decl) in self.index.own() {
            match decl.kind.as_str() {
                "var" => out.push(Offer { note: decl.note.clone(), ..Offer::new(decl.written.clone(), VARIABLE, format!("{}{}, the whole mod's", if decl.list { "list of " } else { "" }, kind_word(&decl.is)), near(&decl.is, 1)) }),
                "const" => out.push(Offer { note: decl.note.clone(), ..Offer::new(decl.written.clone(), CONSTANT, "constant, yours", near("integer", 1)) }),
                _ => {}
            }
        }
        // those that stand inside this one
        for var in here.known().into_iter().filter(|var| var.role == Role::Inner && (wanted.is_none() || var.is == "function")) {
            let asks = here.code.is(var.token + 1, "(");
            let label = here.code.said(var.token);
            out.push(Offer { snippet: asks.then(|| format!("{label}($0)")), ..Offer::new(label, FUNCTION, format!("{}, only here", var.is), 1) });
        }
        let whole = !here.typed.is_empty();
        for decl in self.index.files.values().flat_map(|file| &file.decls).filter(|decl| here.may_be(&decl.name)) {
            // nobody looks for one of the thousands of texts and numbers before the first letter
            if decl.game && decl.kind == "string" && !whole {
                continue;
            }
            let rank = if decl.game { 4 } else { 1 };
            if decl.is_procedure() {
                let is = decl.answer.as_deref().unwrap_or("");
                // where a value is wanted a procedure has none to give
                if wanted.is_none() || decl.kind == "function" {
                    out.push(self.procedure(decl, false, near(is, rank)));
                }
            } else if self.is_card(decl) {
                // the thousands of texts of the game come last
                let rank = match decl.kind.as_str() {
                    "string" => 8,
                    // nobody else is meant as often
                    kind if decl.name == "player" && fits(kind) => 0,
                    kind => near(kind, rank),
                };
                let whose = if decl.game { "" } else { ", yours" };
                out.push(Offer { note: if decl.game { String::new() } else { decl.note.clone() }, ..Offer::new(camel(&decl.name, true), VALUE, format!("{}{whose}", camel(&decl.kind, false)), rank) });
            }
        }
        out.extend(self.native.words().all_heads().map(|head| Offer::new(camel(head, false), VARIABLE, "of the game", 5)));
        out.extend(self.atlas.globals.iter().map(|name| self.atlas.said_global(name)).filter(|name| here.may_be(name)).map(|name| {
            Offer::new(camel(name, false), VARIABLE, "the game's own, kept in the save", if native::kind_of_name(name).is_some_and(&fits) { 2 } else { 5 })
        }));
        out.extend(self.atlas.constants.iter().filter(|constant| whole && here.may_be(self.atlas.said(&constant.name))).map(|constant| Offer::new(camel(self.atlas.said(&constant.name), false), CONSTANT, constant.value.to_string(), 7)));
        out.extend(ASKS.iter().map(|word| Offer::new(*word, KEYWORD, "", 5)));
        out.push(Offer::new("result", VARIABLE, "what was just answered", 5));
    }

    fn kinds(&self, out: &mut Vec<Offer>) {
        for kind in ["integer", "real", "boolean", "text", "Troop", "Town", "Castle", "Village", "Party", "Faction", "Item", "Quest", "Scene", "PartyTemplate", "Agent"] {
            out.push(Offer::new(kind, KEYWORD, "", 1));
        }
        out.push(Offer { snippet: Some("array[1..${1:5}] of ${2:integer}".into()), ..Offer::new("array", SNIPPET, "a list: `array[1..5] of integer`", 2) });
    }

    /// The things of one kind (`town`, `troop`): the modder's first.
    fn things(&self, kind: &str, out: &mut Vec<Offer>) {
        for decl in self.index.files.values().flat_map(|file| &file.decls) {
            let same = decl.kind == kind || kind_meant(&decl.kind) == kind_meant(kind) && kind_meant(kind) == kind || kind == "procedure" && decl.is_procedure();
            if same {
                out.push(Offer::new(camel(&decl.name, true), VALUE, camel(&decl.kind, false), u8::from(decl.game)));
            }
        }
    }

    /// The kinds of card there are.
    fn cards(&self, rank: u8, out: &mut Vec<Offer>) {
        for kind in self.index.cards.keys().filter(|kind| !matches!(kind.as_str(), "extend" | "screen" | "hud" | "menu")) {
            out.push(Offer { snippet: Some(format!("{} ${{1:Name}};\nbegin\n  $0\nend;", camel(kind, false))), ..Offer::new(camel(kind, false), KEYWORD, "a card of the game", rank) });
        }
        for (_, decl) in self.index.own().filter(|(_, decl)| decl.kind == "card") {
            let name = camel(&decl.name, false);
            let says: String = decl.params.iter().enumerate().map(|(n, one)| format!("  {} := ${};\n", one.name, n + 2)).collect();
            out.push(Offer { signature: decl.signature(), note: decl.note.clone(), snippet: Some(format!("{name} ${{1:Name}};\nbegin\n{says}end;")), ..Offer::new(name, KEYWORD, "a card of your own kind", 0) });
        }
    }
}

/// What a value is that stands from one token to another.
pub(super) fn kind_of(world: &World, code: &Code, from: usize, to: usize) -> Option<String> {
    let path = Code::path(&code.tokens[..to], &code.text, to).filter(|_| path_start(&code.tokens[..to], &code.text) == from)?;
    let here = Here { code, item: code.item_at(code.tokens[from].end), at: code.tokens[from].end, before: Vec::new(), in_text: false, typed: String::new() };
    world.is(&here, &path, 0)
}

/// The token a path that ends at the end begins with.
fn path_start(tokens: &[Token], text: &str) -> usize {
    let (mut n, mut depth) = (tokens.len(), 0);
    while n > 0 {
        let token = tokens[n - 1];
        let said = &text[token.start..token.end];
        if token.kind == Kind::Sign {
            match said {
                ")" | "]" => depth += 1,
                "(" | "[" if depth > 0 => depth -= 1,
                "." => {}
                _ if depth > 0 => {}
                _ => break,
            }
        } else if depth == 0 && n < tokens.len() {
            let next = tokens[n];
            let joins = |token: Token| token.kind == Kind::Sign && matches!(&text[token.start..token.end], "." | "(" | "[");
            if token.kind != Kind::Word || !joins(next) {
                break;
            }
        }
        n -= 1;
    }
    n
}

/// What the block the cursor is in holds.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Block {
    /// outside of everything
    Top,
    Card,
    Code,
    /// a list's row on a screen
    Row,
    /// between a procedure's first line and its `begin`
    Head,
}

fn block(code: &Code, item: &Item, before: &[Token]) -> Block {
    let mut open: Vec<Block> = Vec::new();
    let word = |n: usize| before.get(n).filter(|token| token.kind == Kind::Word).map(|token| code.text[token.start..token.end].to_ascii_lowercase()).unwrap_or_default();
    // the first word of the statement a `do` ends
    let (mut first, mut closed) = (String::new(), false);
    let screen = matches!(item.kind.as_str(), "screen" | "hud");
    for n in item.from..before.len() {
        let said = word(n);
        if code.begins(n) && !matches!(said.as_str(), "begin" | "") {
            first.clone_from(&said);
        }
        match said.as_str() {
            "begin" => {
                let next = match open.last() {
                    None if item.is_code() => Block::Code,
                    None => Block::Card,
                    Some(Block::Card) if screen && first == "list" => Block::Row,
                    Some(Block::Card) if screen && pascal::screens::BLOCKS.iter().any(|(word, ..)| *word == first) => Block::Card,
                    _ => Block::Code,
                };
                open.push(next);
            }
            "case" | "repeat" if !open.is_empty() => open.push(Block::Code),
            "end" | "until" => {
                open.pop();
                closed = open.is_empty();
            }
            _ => {}
        }
    }
    match open.last() {
        Some(block) => {
            // `option 'Leave.' do` and the line below it
            let after = before.len().checked_sub(1).map(word).unwrap_or_default();
            if *block == Block::Card && matches!(after.as_str(), "do" | "then" | "else") { Block::Code } else { *block }
        }
        None if closed && !matches!(item.kind.as_str(), "record") => Block::Top,
        None if matches!(item.kind.as_str(), "every" | "on") && before.last().is_some_and(|last| code.text[last.start..last.end].eq_ignore_ascii_case("do")) => Block::Code,
        None => Block::Head,
    }
}

/// Is the place inside a text, and if so between its braces? What stands before it there.
fn in_text(code: &Code, offset: usize) -> Option<Option<usize>> {
    let token = code.tokens.iter().find(|token| token.kind == Kind::Text && token.start < offset && offset <= token.end)?;
    let quote = &code.text[token.start..token.start + 1];
    let closed = token.end - token.start > 1 && code.text[token.start + 1..token.end].ends_with(quote);
    if closed && offset == token.end {
        return None;
    }
    let inside = &code.text[token.start + 1..offset.max(token.start + 1)];
    let open = inside.rfind('{').filter(|open| !inside[*open..].contains(['}', '?']));
    Some(open.map(|open| token.start + 1 + open + 1))
}

/// Everything that can be written at `offset`, the best first, and where the word that is being written begins.
pub(super) fn at(world: &World, code: &Code, offset: usize) -> (usize, Vec<Offer>) {
    let text = &code.text;
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map_or(offset, |(at, _)| at);
    if code.notes.iter().any(|note| note.start < offset && offset <= note.end) || text[start..offset].starts_with(|c: char| c.is_ascii_digit()) {
        return (start, Vec::new());
    }
    let mut out = Vec::new();
    // one `match`: rustc 1.97.0 at opt-level 1 gets `== Some(None)` followed by `.flatten()` wrong (None became a number)
    let braces = match in_text(code, offset) {
        Some(None) => return (start, out),
        Some(from) => from,
        None => None,
    };
    let item = code.item_at(offset);
    let before: Vec<Token> = match braces {
        Some(from) => super::code::tokens(&text[..start], from, 0),
        None => code.tokens.iter().copied().take_while(|token| token.start < start).collect(),
    };
    let typed = text[start..offset].to_ascii_lowercase();
    let here = Here { code, item, at: start, in_text: braces.is_some(), before, typed: typed.replace(['_', '&'], "") };
    offers(world, &here, start, &mut out);
    let mut out: Vec<(u8, Offer)> = out
        .into_iter()
        .filter_map(|offer| {
            let label = offer.label.trim_start_matches('&').to_ascii_lowercase();
            let how = if label.starts_with(&typed) { 0 } else { label.contains(&typed).then_some(1)? };
            Some((how, offer))
        })
        .collect();
    out.sort_by(|(a, one), (b, other)| (a, one.rank, &one.label, one.kind).cmp(&(b, other.rank, &other.label, other.kind)));
    let mut seen = HashSet::new();
    out.retain(|(_, offer)| seen.insert(offer.label.clone()));
    out.truncate(300);
    let mut out: Vec<Offer> = out.into_iter().map(|(_, offer)| offer).collect();
    out.iter_mut().for_each(told);
    (start, out)
}

fn offers(world: &World, here: &Here, start: usize, out: &mut Vec<Offer>) {
    let (code, before) = (here.code, &here.before);
    let text = &code.text;
    let said = |back: usize| before.len().checked_sub(back).map_or("", |n| &text[before[n].start..before[n].end]);
    let low = |back: usize| said(back).to_ascii_lowercase();
    if said(1) == "." && before.last().is_some_and(|dot| dot.end == start) {
        if let Some(path) = Code::path(before, text, before.len() - 1) {
            let kind = world.is(here, &path, 0);
            world.members(&path, kind.as_deref(), out);
        }
        return;
    }
    if here.in_text {
        world.values(here, None, out);
        out.retain(|offer| offer.kind != KEYWORD && !offer.detail.starts_with("procedure"));
        out.iter_mut().filter(|offer| offer.label == "Player").for_each(|offer| offer.rank = 1);
        return;
    }
    let top = |out: &mut Vec<Offer>| {
        out.extend(TOP.iter().map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, *what, 1) }));
        world.cards(2, out);
    };
    // the first word of a line that begins nothing yet
    let new_line = text[..start].is_empty() || text[..start].ends_with('\n');
    let Some(item) = here.item.filter(|item| item.from < before.len()) else { return top(out) };
    let place = block(code, item, before);
    if place == Block::Top || new_line && place != Block::Code {
        top(out);
        if place != Block::Top {
            out.push(Offer { snippet: Some("begin\n  $0\nend;".into()), ..Offer::new("begin", KEYWORD, "", 0) });
        }
        return;
    }
    let nth = before.len() - item.from;
    if item.extend && nth == 1 {
        out.push(Offer::new("procedure", KEYWORD, "", 1));
        out.extend(world.index.cards.keys().map(|kind| Offer::new(camel(kind, false), KEYWORD, "", 1)));
        return;
    }
    if item.extend && nth == 2 {
        return world.things(&item.kind, out);
    }
    if low(1) == "like" && place == Block::Head {
        return world.things(&item.kind, out);
    }
    if low(1) == "with" && item.kind == "talk" {
        return world.things("troop", out);
    }
    if item.kind == "record" && nth == 1 {
        return world.kinds(out);
    }
    if low(1) == "goto" {
        out.extend(item.vars.iter().filter(|var| var.role == Role::Point).map(|var| Offer::new(code.said(var.token), VALUE, "a place in this talk", 0)));
        let talks = world.index.files.values().flat_map(|file| &file.decls).filter(|decl| decl.kind == "talk");
        out.extend(talks.map(|decl| Offer::new(decl.written.clone(), VALUE, "talk", 1)));
        return;
    }
    if (said(1) == ":" || low(1) == "of" && low(2) == "]") && (place == Block::Head || matches!(item.kind.as_str(), "record" | "var")) {
        return world.kinds(out);
    }
    if low(1) == "in" && matches!(low(3).as_str(), "for" | "list") {
        for many in ["towns", "castles", "villages", "centers", "kingdoms", "companions", "factions", "parties", "troops", "items", "agents"] {
            out.push(Offer::new(many, VARIABLE, "one after the other", 0));
        }
        return world.values(here, None, out);
    }
    let begins = matches!(said(1), ";") || matches!(low(1).as_str(), "begin" | "do" | "then" | "else" | "repeat");
    if place == Block::Head {
        if begins || nth <= 1 {
            for word in ["var", "begin"] {
                out.push(Offer::new(word, KEYWORD, "", 0));
            }
        }
        if low(1) == "=" || item.kind == "every" {
            world.values(here, None, out);
            out.extend(["second", "seconds", "minutes", "hour", "hours", "day", "days", "weeks", "when", "do"].map(|word| Offer::new(word, KEYWORD, "", 0)));
        }
        return;
    }
    // which statement this is, and where its `:=` stands
    let from = (item.from..before.len()).rev().find(|n| code.begins(*n) && !matches!(code.word(*n).as_str(), "")).unwrap_or(item.from);
    let from = if begins { before.len() } else { from };
    let gives = (from..before.len()).find(|n| code.is(*n, ":="));
    let is_screen = matches!(item.kind.as_str(), "screen" | "hud");
    if place == Block::Card || place == Block::Row {
        if begins {
            return card(world, item, code, place == Block::Row, out);
        }
        if low(1) == "on" && item.kind != "talk" {
            return events(world, item, "", out);
        }
        if let Some(gives) = gives.filter(|_| !is_screen) {
            return given(world, item, &code.word(gives - 1), here, out);
        }
        if is_screen {
            world.values(here, None, out);
            let list = code.word(from) == "list";
            let more = pascal::screens::LISTS.iter().filter(|(word, ..)| if *word == "under" { place == Block::Row } else { list });
            out.extend(pascal::screens::SAYS.iter().chain(more).map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, *what, 0) }));
            if low(1) == "color" {
                out.extend(pascal::screens::COLORS.map(|(name, _)| Offer::new(name, CONSTANT, "a colour", 0)));
            }
            out.push(Offer::new("do", KEYWORD, "", 0));
            return;
        }
        if item.kind == "talk" && matches!(low(1).as_str(), "when") {
            return world.values(here, None, out);
        }
        world.values(here, None, out);
        out.extend(["when", "do"].map(|word| Offer::new(word, KEYWORD, "", 0)));
        return;
    }
    // code
    let wanted = gives.filter(|gives| *gives + 1 == before.len()).and_then(|gives| {
        let path = Code::path(&code.tokens[..gives], text, gives)?;
        world.is(here, &path, 0)
    });
    let compared = || {
        let n = before.len().checked_sub(1)?;
        matches!(said(1), "=" | "<>").then(|| Code::path(&before[..n], text, n))?.and_then(|path| world.is(here, &path, 0))
    };
    let wanted = wanted.or_else(compared).or_else(|| argument(world, here).and_then(|(decl, _, n)| decl.params.get(n).map(|param| param.is.clone())));
    if begins {
        out.extend(DOES.iter().map(|(word, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, "", 2) }));
        if item.kind == "talk" {
            out.extend(TALKS.iter().map(|(word, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, "of a talk", 1) }));
        }
        if is_screen {
            out.push(Offer::new("close", KEYWORD, "closes the screen", 1));
        }
        world.values(here, None, out);
        return;
    }
    world.values(here, wanted.as_deref().filter(|is| !is.is_empty()), out);
    if matches!(code.word(from).as_str(), "if" | "for" | "while") {
        out.extend(["then", "do", "to", "downto", "where"].map(|word| Offer::new(word, KEYWORD, "", 4)));
    }
    if low(1) == "," {
        out.extend(pascal::screens::COLORS.map(|(name, _)| Offer::new(name, CONSTANT, "a colour", 3)));
    }
}

/// The call the cursor is in: the procedure, whether it stands behind a dot, and which of its values this is.
fn argument<'w>(world: &'w World, here: &Here) -> Option<(&'w Decl, bool, usize)> {
    let (before, text) = (&here.before, &here.code.text);
    let (mut n, mut depth, mut at) = (before.len(), 0, 0);
    while n > 0 {
        n -= 1;
        if before[n].kind != Kind::Sign {
            continue;
        }
        match &text[before[n].start..before[n].end] {
            ")" | "]" => depth += 1,
            "(" if depth == 0 => {
                let path = Code::path(before, text, n)?;
                let decl = world.index.procedure(&path.last()?.name)?.1;
                let dotted = path.len() > 1;
                return Some((decl, dotted, at + usize::from(dotted)));
            }
            "(" | "[" => depth -= 1,
            "," if depth == 0 => at += 1,
            ";" => return None,
            _ => {}
        }
    }
    None
}

/// What a line of a card can begin with.
fn card(world: &World, item: &Item, code: &Code, row: bool, out: &mut Vec<Offer>) {
    let own = |out: &mut Vec<Offer>, words: &[(&str, &str, &str)]| out.extend(words.iter().map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, *what, if matches!(*word, "for" | "if") { 1 } else { 0 }) }));
    let given = |word: &str| (item.from..item.to).any(|n| code.word(n) == word && code.is(n + 1, ":=") || word.strip_prefix("on ").is_some_and(|event| code.word(n) == "on" && code.word(n + 1) == event));
    match item.kind.as_str() {
        "screen" | "hud" => {
            own(out, &pascal::screens::PARTS);
            if !row {
                own(out, &pascal::screens::BLOCKS);
                own(out, &pascal::screens::MORE);
            }
            return;
        }
        "talk" => {
            out.extend(TALKS.iter().map(|(word, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, KEYWORD, "of a talk", 0) }));
            return;
        }
        "menu" => own(out, &[("option", "something to choose", "option '$1' do\n  $0"), ("option for", "one for each", "option for ${1:place} in ${2:towns} '{${1:place}.name\\}' do\n  $0"), ("on open", "when it opens", "on open do\n  $0"), ("text", "what it says", "text := '$0';")]),
        "card" => world.cards(0, out),
        "quest" if !item.name.is_some_and(|name| world.index.called(&code.word(name)).any(|(_, decl)| decl.game)) => {
            out.extend(quests::HOLDS.iter().filter(|(word, ..)| !given(word)).map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, if snippet.contains(":=") { FIELD } else { KEYWORD }, *what, 0) }));
        }
        "mission" => {
            if !item.name.is_some_and(|name| world.index.called(&code.word(name)).any(|(_, decl)| decl.game)) {
                out.extend(missions::HOLDS.iter().filter(|(word, ..)| !given(word)).map(|(word, what, snippet)| Offer { snippet: Some((*snippet).into()), ..Offer::new(*word, if snippet.contains(":=") { FIELD } else { KEYWORD }, *what, 0) }));
            }
            own(out, &[("every", "again and again in the scene", "every ${1:1 seconds} do\n  $0"), ("every frame", "all the time: for keys", "every frame do\n  $0")]);
            events(world, item, "on ", out);
        }
        _ => {}
    }
    if let Some((_, own)) = world.index.own().find(|(_, decl)| decl.kind == "card" && decl.name == item.kind) {
        out.extend(own.params.iter().map(|Param { name, .. }| Offer { snippet: Some(format!("{name} := $0;")), ..Offer::new(name.clone(), FIELD, format!("of a {}", camel(&own.name, false)), 0) }));
    }
    let said: HashSet<String> = (item.from..item.to).filter(|n| code.is(n + 1, ":=")).map(|n| code.word(n)).collect();
    let files = [("model", "a file of `assets`, or a mesh of the game's", ".obj"), ("texture", "a picture of `assets` on it", ".png")];
    for (field, what, end) in files.into_iter().filter(|(field, ..)| pascal::brought::wears(&item.kind, field) && !said.contains(*field)) {
        out.push(Offer { snippet: Some(format!("{field} := '$0{end}';")), ..Offer::new(field, FIELD, what, 1) });
    }
    for (field, times) in world.index.cards.get(&item.kind).into_iter().flatten() {
        if said.contains(field) {
            continue;
        }
        let name = camel(field, false);
        let words = times.words.len();
        let value = if words == 0 && matches!(field.as_str(), "name" | "plural_name" | "description" | "text") { "'$0'" } else { "$0" };
        out.push(Offer { snippet: Some(format!("{name} := {value};")), ..Offer::new(name, FIELD, format!("of a {}, in {} of the game's", camel(&item.kind, false), times.times), 1) });
    }
    if !said.contains("group") && !said.contains("after") && item.kind != "card" {
        if !groups(world, &item.kind).is_empty() {
            out.push(Offer { snippet: Some("group := $0;".into()), ..Offer::new("group", FIELD, "the game's group it belongs to", 2) });
        }
        out.push(Offer { snippet: Some("after := $0;".into()), ..Offer::new("after", FIELD, "the one it stands right behind", 2) });
    }
}

/// What can stand behind `on` in this card.
fn events(world: &World, item: &Item, before: &str, out: &mut Vec<Offer>) {
    let one = |event: String, what: &str| Offer { snippet: Some(format!("{before}{event} do\n  $0")), ..Offer::new(format!("{before}{event}"), KEYWORD, what, 1) };
    match item.kind.as_str() {
        "menu" | "screen" | "hud" => out.push(one("open".into(), "when it opens")),
        "quest" => out.extend(quests::HOLDS.iter().filter_map(|(word, what, _)| Some(one(word.strip_prefix("on ")?.to_owned(), what)))),
        kind => {
            if kind == "mission" {
                let ends = missions::HOLDS.iter().filter_map(|(word, what, _)| Some(one(word.strip_prefix("on ")?.to_owned(), what)));
                out.extend(ends.map(|offer| Offer { rank: 0, ..offer }));
            }
            out.extend(uw_decomp::records::form::moments(world.atlas).map(|name| one(camel(name, false), "when the game says so")));
        }
    }
}

/// The groups of the game a new card of this kind can stand in: `AllQuests`.
fn groups(world: &World, kind: &str) -> Vec<String> {
    let table = world.atlas.tables.keys().find(|table| uw_core::lower::singular(table) == kind_meant(kind));
    table.map(|table| uw_decomp::project::place::groups(world.atlas, table)).unwrap_or_default().into_iter().map(|name| camel(name, true)).collect()
}

/// What a field of a card can be given: what the game's own cards give it, and every thing of that kind.
fn given(world: &World, item: &Item, field: &str, here: &Here, out: &mut Vec<Offer>) {
    if field == "group" {
        out.extend(groups(world, &item.kind).into_iter().map(|name| Offer::new(name, VALUE, "a group of the game's", 0)));
        return;
    }
    if field == "after" {
        return world.things(&item.kind, out);
    }
    let known = world.index.cards.get(&item.kind).and_then(|card| card.get(field));
    let mut kinds: HashSet<&str> = HashSet::new();
    for (word, times) in known.into_iter().flat_map(|said| &said.words) {
        let kind = world.things.kind(word);
        kinds.extend(kind);
        let rank = if *times > 1 { 1 } else { 2 };
        out.push(Offer::new(camel(word, kind.is_some()), if kind.is_some() { VALUE } else { CONSTANT }, kind.map_or("said by the game's cards".to_owned(), |kind| camel(kind, false)), rank));
    }
    for (_, decl) in world.index.own().filter(|(_, decl)| kinds.contains(kind_meant(&decl.kind)) || kinds.contains(kind_said(&decl.kind))) {
        out.push(Offer::new(decl.written.clone(), VALUE, format!("{}, yours", camel(&decl.kind, false)), 0));
    }
    for kind in kinds.iter().filter(|kind| **kind != "string") {
        let mut more = Vec::new();
        world.things(kind, &mut more);
        out.extend(more.into_iter().map(|offer| Offer { rank: 3, ..offer }));
    }
    if known.is_none() {
        world.values(here, None, out);
    }
}
