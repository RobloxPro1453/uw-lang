//! What a modder wrote that can run, block by block: options, lines of talk, the parts of a quest, a mission and a
//! screen, timers and procedures. Each has the line it stands in, and whether a robot got there.
//!
//! The tables know where a record begins, not where each block inside it does. So the blocks inside a mission, a
//! screen or a quest are counted in the modder's own text ([`Texts`]) and matched with those of the record by their
//! order; when the two do not count the same, only the record's own line is said.

use super::robot::{Mine, Names, Walk};
use super::*;

/// `ti_*` (header_triggers.py) that `fight.rs` has a moment for.
const MOMENTS: [i64; 10] = [-19, -20, -21, -22, -23, -25, -26, -27, -28, -8];
/// `ti_on_party_encounter`, the only one of the map there is here.
const ENCOUNTER: i64 = -6;

/// Kinds of blocks in the order they are told: the heading, and what it means.
pub(super) const KINDS: [(&str, &str); 8] = [
    ("options", ""),
    ("lines of talk", ""),
    ("menus", ""),
    ("quests", "each begins, is finished, fails, and has its own timers"),
    ("missions", "each `on` and `every` in a fight or a scene"),
    ("screens", "each opens, and each thing on it that can be clicked or changed"),
    ("timers", "each `every` and `on` of the map"),
    ("procedures", "and functions"),
];

pub(super) struct Block {
    /// A place in [`KINDS`].
    pub(super) kind: usize,
    /// What it is, for one whose line is not known.
    pub(super) name: String,
    /// `inn.uw: line 40`
    pub(super) place: Option<String>,
    pub(super) reached: bool,
    /// What more is known of why it was not reached, or of how it was; empty when nothing is.
    pub(super) why: &'static str,
}

/// A block inside a mission, a screen or a quest, as it is written.
#[derive(Debug, Clone, PartialEq)]
struct Inner {
    /// `on`, `every`, or the word of a part of a screen
    word: String,
    /// `start` of `on start do`
    of: String,
    line: usize,
}

/// A mission, a screen or a quest of a text.
#[derive(Debug)]
struct Whole {
    kind: String,
    name: String,
    extends: bool,
    file: String,
    /// `on` and `every` that stand in it directly
    times: Vec<Inner>,
    /// What can be clicked or changed, in the order the made screen asks for it.
    parts: Vec<Inner>,
}

/// The words of a text and their lines, without its comments; a text between quotes is one `'`.
fn words(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if c.is_whitespace() {
                continue;
            }
            let mut word = c.to_string();
            if c == '/' && chars.peek() == Some(&'/') {
                break;
            } else if c == '\'' || c == '"' {
                while let Some(inside) = chars.next() {
                    if inside == '\\' {
                        chars.next();
                    } else if inside == c {
                        if chars.peek() != Some(&c) {
                            break;
                        }
                        chars.next();
                    }
                }
                "'".clone_into(&mut word);
            } else if c.is_alphanumeric() || c == '_' || c == '&' {
                while let Some(more) = chars.next_if(|c| c.is_alphanumeric() || *c == '_') {
                    word.push(more);
                }
            } else if c == ':' {
                word.extend(chars.next_if_eq(&'='));
            }
            out.push((word, n + 1));
        }
    }
    out
}

struct Reader {
    words: Vec<(String, usize)>,
    n: usize,
}

impl Reader {
    fn at(&self, n: usize) -> &str {
        self.words.get(n).map_or("", |(word, _)| word)
    }

    fn is(&self, n: usize, word: &str) -> bool {
        self.at(n).eq_ignore_ascii_case(word)
    }

    /// Behind the `begin … end` or the single statement that begins here.
    fn skip(&mut self) {
        let mut depth = 0;
        while self.n < self.words.len() {
            if self.is(self.n, "begin") || self.is(self.n, "case") || self.is(self.n, "repeat") {
                depth += 1;
            } else if self.is(self.n, "end") || self.is(self.n, "until") {
                if depth == 0 {
                    return;
                }
                depth -= 1;
            } else if depth == 0 && self.is(self.n, ";") && !self.is(self.n + 1, "else") {
                self.n += 1;
                return;
            }
            self.n += 1;
        }
    }

    /// Behind the next `do` of this statement; `false` when it has none.
    fn does(&mut self) -> bool {
        while self.n < self.words.len() && !self.is(self.n, ";") && !self.is(self.n, "end") {
            self.n += 1;
            if self.is(self.n - 1, "do") {
                return true;
            }
        }
        false
    }

    /// What stands between the `begin` in front of this place and its `end`. `parts` and `lists`: what is in a list is
    /// asked for after the rest, and what is on a page after what is on none.
    fn inside(&mut self, whole: &mut Whole, parts: &mut Vec<Inner>, lists: &mut Vec<Inner>, pages: &mut Vec<Inner>) {
        let screen = whole.kind == "screen" || whole.kind == "hud";
        while self.n < self.words.len() && !self.is(self.n, "end") {
            let word = self.at(self.n).to_ascii_lowercase();
            let inner = Inner { word: word.clone(), of: self.at(self.n + 1).to_owned(), line: self.words[self.n].1 };
            let field = self.is(self.n + 1, ":=");
            match word.as_str() {
                _ if field => self.skip(),
                "on" | "every" => {
                    whole.times.push(inner);
                    if self.does() {
                        if self.is(self.n, "var") {
                            while self.n < self.words.len() && !self.is(self.n, "begin") {
                                self.n += 1;
                            }
                        }
                        self.skip();
                    }
                }
                "row" | "column" | "panel" if screen => {
                    self.open();
                    self.inside(whole, parts, lists, pages);
                    self.n += 1;
                }
                "page" if screen => {
                    // its tab
                    parts.push(inner);
                    self.open();
                    let (mut plain, mut listed) = (Vec::new(), Vec::new());
                    self.inside(whole, &mut plain, &mut listed, &mut Vec::new());
                    pages.append(&mut plain);
                    pages.append(&mut listed);
                    self.n += 1;
                }
                "list" if screen => {
                    if self.does() {
                        if self.is(self.n, "begin") {
                            self.n += 1;
                            self.inside(whole, lists, &mut Vec::new(), &mut Vec::new());
                            self.n += 1;
                        } else {
                            // a row of one part
                            self.part(inner_at(self), lists);
                        }
                    }
                }
                _ if screen => self.part(inner, parts),
                _ => self.skip(),
            }
        }
    }

    /// Behind the `begin` of a block.
    fn open(&mut self) {
        while self.n < self.words.len() && !self.is(self.n, "begin") {
            self.n += 1;
        }
        self.n += 1;
    }

    fn part(&mut self, inner: Inner, into: &mut Vec<Inner>) {
        let holds = matches!(inner.word.as_str(), "slider" | "number" | "choice" | "checkbox" | "edit");
        let does = self.does();
        if holds || (does && !matches!(inner.word.as_str(), ";" | "")) {
            into.push(inner);
        }
        if does || !self.is(self.n, "end") {
            self.skip();
        }
    }
}

fn inner_at(reader: &Reader) -> Inner {
    Inner { word: reader.at(reader.n).to_ascii_lowercase(), of: reader.at(reader.n + 1).to_owned(), line: reader.words.get(reader.n).map_or(0, |(_, line)| *line) }
}

/// Every mission, screen and quest of a text.
fn wholes(file: &str, text: &str) -> Vec<Whole> {
    let kinds = ["mission", "screen", "hud", "quest"];
    if !text.lines().any(|line| line.split_whitespace().take(2).any(|word| kinds.iter().any(|kind| word.eq_ignore_ascii_case(kind)))) {
        return Vec::new();
    }
    // these begin at the edge of the text, as the compiler wants them
    let edge: BTreeSet<usize> = text.lines().enumerate().filter(|(_, line)| line.starts_with(|c: char| c.is_ascii_alphabetic())).map(|(n, _)| n + 1).collect();
    let mut reader = Reader { words: words(text), n: 0 };
    let mut out = Vec::new();
    while reader.n < reader.words.len() {
        let line = reader.words[reader.n].1;
        let first = reader.n == 0 || reader.words[reader.n - 1].1 != line;
        let extends = reader.is(reader.n, "extend");
        let at = reader.n + usize::from(extends);
        let kind = reader.at(at).to_ascii_lowercase();
        if !(first && edge.contains(&line) && kinds.contains(&kind.as_str())) {
            reader.n += 1;
            continue;
        }
        let name = uw_core::pascal::snake(reader.at(at + 1));
        reader.n = at + 1;
        reader.open();
        let mut whole = Whole { kind, name, extends, file: file.to_owned(), times: Vec::new(), parts: Vec::new() };
        let (mut parts, mut lists, mut pages) = (Vec::new(), Vec::new(), Vec::new());
        reader.inside(&mut whole, &mut parts, &mut lists, &mut pages);
        whole.parts = parts.into_iter().chain(lists).chain(pages).collect();
        out.push(whole);
    }
    out
}

/// The modder's text, read again for the lines of the blocks.
pub(super) struct Texts {
    wholes: Vec<Whole>,
}

impl Texts {
    pub(super) fn of(dir: &Path) -> Texts {
        fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if entry.file_name() != "target" {
                        walk(&path, found);
                    }
                } else if path.extension().is_some_and(|ending| ending == "uw") {
                    found.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(dir, &mut files);
        files.sort();
        let read = |file: &PathBuf| {
            let said = file.display().to_string();
            Some(wholes(said.trim_start_matches(".\\").trim_start_matches("./"), &std::fs::read_to_string(file).ok()?))
        };
        Texts { wholes: files.iter().filter_map(read).flatten().collect() }
    }

    fn named<'t>(&'t self, kinds: &'t [&str], name: &'t str) -> impl Iterator<Item = &'t Whole> {
        self.wholes.iter().filter(move |whole| kinds.contains(&whole.kind.as_str()) && whole.name == name)
    }

    /// The `on win do` and `on lose do` of a living mission, with their places.
    fn ends(&self, name: &str) -> Vec<(&'static str, String)> {
        let of = |inner: &Inner| ["win", "lose"].into_iter().find(|event| inner.word == "on" && inner.of.eq_ignore_ascii_case(event));
        self.named(&["mission"], name).flat_map(|whole| whole.times.iter().filter_map(move |inner| Some((of(inner)?, format!("{}: line {}", whole.file, inner.line))))).collect()
    }

    /// The lines of the triggers the modder wrote in a living mission, of its `all`: the card's own stand first, then
    /// what every such mission has, then what `extend` adds.
    fn living_mission(&self, name: &str, all: usize) -> BTreeMap<usize, String> {
        let lines = |extends: bool| -> Vec<String> {
            let wholes = self.named(&["mission"], name).filter(|whole| whole.extends == extends);
            let is_end = |inner: &Inner| inner.word == "on" && ["win", "lose"].iter().any(|event| inner.of.eq_ignore_ascii_case(event));
            wholes.flat_map(|whole| whole.times.iter().filter(|inner| extends || !is_end(inner)).map(|inner| format!("{}: line {}", whole.file, inner.line))).collect()
        };
        let (first, added) = (lines(false), lines(true));
        let from = all.saturating_sub(added.len());
        first.into_iter().enumerate().chain(added.into_iter().enumerate().map(|(n, line)| (from + n, line))).collect()
    }

    /// The lines of the `all` triggers of a mission, or of only the `own` ones: whichever the text counts as many of.
    fn mission(&self, name: &str, all: &[usize], own: &[usize]) -> BTreeMap<usize, String> {
        let lines = |extends: Option<bool>| -> Vec<String> {
            let mut wholes: Vec<&Whole> = self.named(&["mission"], name).filter(|whole| extends.is_none_or(|extends| whole.extends == extends)).collect();
            wholes.sort_by_key(|whole| whole.extends);
            wholes.iter().flat_map(|whole| whole.times.iter().map(|inner| format!("{}: line {}", whole.file, inner.line))).collect()
        };
        let (every, added) = (lines(None), lines(Some(true)));
        let of = |places: &[usize], lines: Vec<String>| places.iter().copied().zip(lines).collect();
        if every.len() == all.len() {
            of(all, every)
        } else if added.len() == own.len() {
            of(own, added)
        } else {
            BTreeMap::new()
        }
    }
}

fn triggers(record: &Json, at: usize) -> Vec<&Json> {
    items(record).and_then(|fields| fields.get(at)).and_then(items).into_iter().flatten().collect()
}

/// Those of `list` that `known` has not, by their places.
fn new_ones(list: &[&Json], known: &[&Json]) -> Vec<usize> {
    let mut known: Vec<String> = known.iter().map(|one| one.to_string()).collect();
    let is_new = |one: &&Json| match known.iter().position(|old| *old == one.to_string()) {
        Some(at) => {
            known.remove(at);
            false
        }
        None => true,
    };
    let fresh: Vec<bool> = list.iter().map(is_new).collect();
    (0..list.len()).filter(|at| fresh[*at]).collect()
}

fn name_of(record: &Json) -> String {
    text(items(record).and_then(|fields| fields.first()))
}

/// The record of the game that `record` is a changed one of.
fn old<'a>(atlas: &'a Atlas, table: &str, record: &Json) -> Option<&'a Json> {
    let name = name_of(record);
    atlas.tables.get(table)?.entries.iter().map(|entry| &entry.value).find(|entry| name_of(entry) == name)
}

/// The own triggers of each own mission, by the name it runs under: `mt_ring_fight` -> 0, 1.
pub(super) fn own_triggers(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, mine: &Mine) -> BTreeMap<String, Vec<usize>> {
    let list = records.get("mission_templates").into_iter().flatten();
    list.filter_map(|record| {
        let name = format!("mt_{}", identifier(&name_of(record)));
        let own = mine.records.contains(&name).then(|| new_ones(&triggers(record, 5), &old(atlas, "mission_templates", record).map(|old| triggers(old, 5)).unwrap_or_default()))?;
        Some((name, own))
    })
    .collect()
}

/// The names the own timers of the map run under, and what they say.
pub(super) fn own_timers<'r>(records: &'r BTreeMap<String, Vec<Json>>, mine: &Mine) -> Vec<(String, &'static str, &'r Json)> {
    let mut out = Vec::new();
    for table in ["simple_triggers", "triggers"] {
        for (at, record) in records.get(table).into_iter().flatten().enumerate() {
            if mine.records.contains(&record.to_string()) {
                let name = if table == "triggers" { format!("trigger {at}") } else { format!("simple trigger {at} (every {} h)", float(items(record).and_then(|fields| fields.first()))) };
                out.push((name, table, record));
            }
        }
    }
    out
}

/// Whether a quest is one of the modder's that lives, with its own procedures (`uw_core::pascal::quests`).
pub(super) fn lives(records: &BTreeSet<String>, quest: &str) -> bool {
    records.contains(&format!("script_{quest}_quest_begun"))
}

/// Whether a mission is one of the modder's that lives (`uw_core::pascal::missions`).
fn mission_lives(records: &BTreeSet<String>, mission: &str) -> bool {
    records.contains(&format!("mt_{mission}")) && records.contains(&format!("script_{mission}_mission_start"))
}

/// All there is, and what of it `with` reached.
pub(super) fn blocks(names: &Names, mine: &Mine, texts: &Texts, with: &Walk) -> Vec<Block> {
    let (atlas, records) = (names.atlas, &names.tables.records);
    let mut out: Vec<Block> = Vec::new();
    let mut put = |kind: usize, name: String, place: Option<String>, reached: bool, why: &'static str| out.push(Block { kind, name, place, reached, why });
    for option in &mine.options {
        put(0, names.call(option), names.place(option), with.picked.contains(option), "");
    }
    for line in &mine.lines {
        let words = line.splitn(3, '|').nth(2).unwrap_or_default();
        put(1, format!("\"{}\"", words.chars().take(60).collect::<String>()), names.places.get(&format!("dialogs {line}")).map(|said| (*said).to_owned()), with.said.contains(line), "");
    }
    let theirs = |table: &str| -> BTreeSet<String> { atlas.tables.get(table).into_iter().flat_map(|table| &table.entries).map(|entry| identifier(&name_of(&entry.value))).collect() };
    let native_menus = theirs("menus");
    for menu in mine.records.iter().filter_map(|record| record.strip_prefix("mnu_")).filter(|menu| !native_menus.contains(*menu)) {
        let full = format!("mnu_{menu}");
        let forced = with.doors.contains(&full);
        put(2, format!("menu {}", uw_core::pascal::camel(menu, true)), names.place(&full), with.did.contains(&full), if forced { "the robot opened it by its name to look at it" } else { "" });
    }

    let quests: Vec<&str> = mine.records.iter().filter_map(|record| record.strip_prefix("qst_")).collect();
    let native_quests = theirs("quests");
    for quest in quests.iter().copied().filter(|quest| !native_quests.contains(*quest)) {
        let place = names.places.get(&format!("quests {quest}")).map(|said| (*said).to_owned());
        let title = uw_core::pascal::camel(quest, true);
        let whole = texts.named(&["quest"], quest).next();
        let on = |event: &str| whole.and_then(|whole| whole.times.iter().find(|inner| inner.word == "on" && inner.of.eq_ignore_ascii_case(event)).map(|inner| format!("{}: line {}", whole.file, inner.line)));
        let began = with.did.contains(&format!("quest {quest} begins"));
        let first = if began { "" } else { "it never began" };
        put(3, format!("{title} begins"), on("start").or(place.clone()), began && !with.forced.contains(quest), if began { "the robot began it by its name to look at it" } else { "" });
        put(3, format!("{title} is finished"), on("finish").or(place.clone()), with.did.contains(&format!("quest {quest} is finished")), first);
        // one without days fails only when the mod says so
        if !lives(&mine.records, quest) || on("fail").is_some() || with.dated.contains(quest) {
            put(3, format!("{title} fails"), on("fail").or(place), with.did.contains(&format!("quest {quest} fails")), first);
        }
    }

    for (mission, own) in own_triggers(atlas, records, mine) {
        let id = mission.trim_start_matches("mt_");
        let Some(record) = records.get("mission_templates").into_iter().flatten().find(|record| identifier(&name_of(record)) == id) else { continue };
        let all = triggers(record, 5);
        let began = with.did.contains(&mission);
        let living = mission_lives(&mine.records, id);
        let lines = if living { texts.living_mission(id, all.len()) } else { texts.mission(id, &(0..all.len()).collect::<Vec<_>>(), &own) };
        for (event, place) in texts.ends(id).into_iter().filter(|_| living) {
            let why = if began { "" } else { "this scene or fight was never entered" };
            put(4, format!("{}, on {event}", uw_core::pascal::camel(id, true)), Some(place), with.ran.contains(&format!("script_{id}_mission_on_{event}")), why);
        }
        // Tab and the end of a living one are not the modder's
        for at in own.into_iter().filter(|at| !living || lines.contains_key(at)) {
            let check = float(items(all[at]).and_then(|fields| fields.first()));
            let known = check >= 0.0 || MOMENTS.contains(&(check as i64));
            let why = if !known { "the simulator has no such moment" } else if began { "" } else { "this scene or fight was never entered" };
            put(4, format!("{}, block {}", uw_core::pascal::camel(id, true), at + 1), lines.get(&at).cloned().or_else(|| names.place(&mission)), with.did.contains(&format!("{mission} trigger {at}")), why);
        }
    }

    for screen in mine.records.iter().filter_map(|record| record.strip_prefix("prsnt_")) {
        let full = format!("prsnt_{screen}");
        let title = uw_core::pascal::camel(screen, true);
        let place = names.places.get(&format!("presentations {screen}")).map(|said| (*said).to_owned());
        let (shown, forced) = (with.did.contains(&full), with.doors.contains(&full));
        put(5, format!("{title} opens"), place.clone(), shown && !forced, if forced { "the robot opened it by its name to look at it" } else { "" });
        let whole = texts.named(&["screen", "hud"], screen).next();
        for (what, inner) in [("click", whole.map(|whole| &whole.parts)), ("time", None)] {
            let marks: Vec<&String> = with.marks.iter().filter(|mark| mark.strip_prefix(&full).is_some_and(|rest| rest.starts_with(&format!(" {what} ")))).collect();
            let every: Option<Vec<Inner>> = if what == "time" { whole.map(|whole| whole.times.iter().filter(|inner| inner.word == "every").cloned().collect()) } else { inner.cloned() };
            let lines = every.filter(|inner| inner.len() == marks.len());
            for (at, mark) in marks.iter().enumerate() {
                let line = lines.as_ref().zip(whole).map(|(lines, whole)| format!("{}: line {}", whole.file, lines[at].line));
                put(5, format!("{title}, {} {}", if what == "click" { "part" } else { "timer" }, at + 1), line.or_else(|| place.clone()), with.did.contains(*mark), if shown { "" } else { "its screen never opened" });
            }
        }
    }

    for (name, table, record) in own_timers(records, mine) {
        let place = names.places.get(&format!("{table} {record}")).map(|said| (*said).to_owned());
        // the days of a quest are counted by a timer the modder did not write
        let quest = quests.iter().find(|quest| place.is_some() && names.places.get(&format!("quests {quest}")).map(|said| (*said).to_owned()) == place);
        if quest.is_some() {
            continue;
        }
        let check = float(items(record).and_then(|fields| fields.first()));
        let known = check >= 0.0 || check as i64 == ENCOUNTER;
        put(6, names.call(&name), place, with.did.contains(&name), if known { "" } else { "the simulator has no such moment" });
    }

    // what a living quest adds to the game's own three is not the modder's
    let living = quests.iter().any(|quest| lives(&mine.records, quest));
    let mission = |script: &str| script.match_indices("_mission_").any(|(at, _)| mission_lives(&mine.records, &script[..at]));
    let made = |script: &str| mission(script) || quests.iter().any(|quest| script.strip_prefix(quest).is_some_and(|rest| rest.starts_with("_quest_"))) || (living && matches!(script, "start_quest" | "end_quest" | "fail_quest"));
    for script in mine.records.iter().filter_map(|record| record.strip_prefix("script_")).filter(|script| !made(script)) {
        let full = format!("script_{script}");
        put(7, names.call(&full), names.place(&full), with.ran.contains(&full), "");
    }
    out
}

/// Own records with triggers of their own that nothing here ever runs: `2 items`.
pub(super) fn never_played(names: &Names, mine: &Mine) -> Vec<String> {
    let mut out = Vec::new();
    for (table, prefix, at, said) in [("items", "itm_", 8, "items"), ("scene_props", "spr_", 4, "scene props"), ("map_icons", "icon_", 6, "map icons")] {
        let list = names.tables.records.get(table).into_iter().flatten().filter(|record| mine.records.contains(&format!("{prefix}{}", identifier(&name_of(record)))));
        let own = list.filter(|record| !new_ones(&triggers(record, at), &old(names.atlas, table, record).map(|old| triggers(old, at)).unwrap_or_default()).is_empty()).count();
        if own > 0 {
            out.push(format!("what {own} of your {said} do by themselves"));
        }
    }
    out
}

/// The line of the modder's text at `inn.uw: line 40`.
pub(super) fn line_at(place: &str) -> Option<String> {
    let (file, line) = place.rsplit_once(": line ")?;
    let line: usize = line.trim().parse().ok()?;
    let text = std::fs::read_to_string(file).ok()?;
    let said = text.lines().nth(line.checked_sub(1)?)?.trim().to_owned();
    let short: String = said.chars().take(90).collect();
    Some(if short.len() < said.len() { format!("{short}…") } else { short })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_of_a_text_are_found_with_their_lines() {
        let text = "mission Yard;\nbegin\n  flags := [arenaFight];\n  // every now and then\n  every frame when key.f.clicked do\n  begin\n    if a = 1 then\n      message('on it''s way; end');\n  end;\n\n  on Hit(a, b) do\n    inc(x);\n\n  every 2 seconds do\n  var\n    n: integer;\n  begin\n    n := 1;\n  end;\nend;\n\nprocedure On;\nbegin\nend;\n\nextend mission LeadCharge;\nbegin\n  on tabPressed do\n    case x of\n      1: y;\n    end;\nend;\n";
        let found = wholes("yard.uw", text);
        let times = |at: usize| found[at].times.iter().map(|inner| (inner.word.as_str(), inner.of.as_str(), inner.line)).collect::<Vec<_>>();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(times(0), [("every", "frame", 5), ("on", "Hit", 11), ("every", "2", 14)]);
        assert_eq!((found[1].name.as_str(), found[1].extends, times(1)), ("lead_charge", true, vec![("on", "tabPressed", 28)]));
    }

    #[test]
    fn the_parts_of_a_screen_come_in_the_order_the_made_one_asks_for_them() {
        let text = "screen Book;\nbegin\n  on open do\n    Count;\n  list town in towns do\n  begin\n    label '{town.name}';\n    link 'Buy' at 40 do\n    begin\n      number := 3;\n    end;\n  end;\n  button 'Done' do\n    close;\n  button 'Nothing';\n  page 'One'\n  begin\n    list a in b do\n      link 'x' do\n        close;\n    column width 300\n    begin\n      slider much from 0 to 10;\n    end;\n  end;\n  page 'Two'\n  begin\n    label 'Words';\n    edit note;\n  end;\n  checkbox loud 'Loud' when much > 2;\nend;\n";
        let found = wholes("book.uw", text);
        let parts: Vec<(&str, usize)> = found[0].parts.iter().map(|inner| (inner.word.as_str(), inner.line)).collect();
        assert_eq!(parts, [("button", 13), ("page", 16), ("page", 26), ("checkbox", 31), ("link", 8), ("slider", 23), ("link", 19), ("edit", 29)]);
    }

    #[test]
    fn what_the_game_had_before_is_not_the_modders() {
        let (a, b, c) = (serde_json::json!([1, 2]), serde_json::json!([3]), serde_json::json!([1, 2]));
        assert_eq!(new_ones(&[&a, &b, &c], &[&a]), [1, 2]);
        assert_eq!(new_ones(&[&a, &b], &[&b, &a]), Vec::<usize>::new());
    }
}
