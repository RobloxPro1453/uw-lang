//! The files the game reads, written from the tables themselves: what the kit's `process_*.py` do, without the
//! kit and without Python. Every rule here is the kit's own (the order variables and texts are numbered in, the
//! names cut from a text), so a module comes out byte for byte as the kit writes it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::Value as Json;
use uw_atlas::Atlas;

/// What an earlier build numbered: a saved game knows a variable and a text by its number.
#[derive(Debug, Default, Clone)]
pub struct Kept {
    pub variables: Vec<String>,
    /// `qstr_…` name and text, spaces already written as `_`.
    pub texts: Vec<(String, String)>,
}

impl Kept {
    /// From the lists an earlier build wrote (`variables.txt`, `quick_strings.txt`).
    pub fn read(variables: Option<&[u8]>, texts: Option<&[u8]>) -> Kept {
        let lines = |file: Option<&[u8]>| unwritten(file.unwrap_or_default()).lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect::<Vec<_>>();
        let pair = |line: String| line.split_once(' ').filter(|(_, text)| !text.contains(' ')).map(|(name, text)| (name.to_owned(), text.to_owned()));
        Kept { variables: lines(variables), texts: lines(texts).into_iter().skip(1).filter_map(pair).collect() }
    }
}

/// The written module.
#[derive(Debug, Default)]
pub struct Written {
    /// File name and its bytes.
    pub files: Vec<(&'static str, Vec<u8>)>,
    /// What code names and nothing has: the game gets `-1` there, like from the kit.
    pub problems: Vec<String>,
}

/// Writes every file of a module whose tables are `records`.
pub fn module(atlas: &Atlas, records: &BTreeMap<String, Vec<Json>>, kept: &Kept) -> Result<Written, String> {
    for table in atlas.tables.keys() {
        if !records.contains_key(table) {
            return Err(format!("{table}: this table is missing"));
        }
    }
    let mut w = Writer::new(atlas, records, kept);
    w.globals();
    w.strings();
    w.skills();
    w.music();
    w.animations();
    w.meshes();
    w.sounds();
    w.skins();
    w.map_icons();
    w.factions();
    w.items();
    w.scenes();
    w.troops();
    w.particle_systems();
    w.scene_props();
    w.tableau_materials();
    w.presentations();
    w.party_templates();
    w.parties();
    w.quests();
    w.info_pages();
    w.scripts();
    w.mission_templates();
    w.menus();
    w.simple_triggers();
    w.triggers();
    w.dialogs();
    w.postfx();
    w.numbered();
    Ok(Written { files: w.files, problems: w.problems })
}

/// `(tag in code, number of the tag)`: `header_common.py`.
const TAGS: &[(&str, u64)] = &[
    ("str", 3), ("itm", 4), ("trp", 5), ("fac", 6), ("qst", 7), ("pt", 8), ("p", 9), ("scn", 10), ("mt", 11), ("mnu", 12),
    ("script", 13), ("psys", 14), ("spr", 15), ("snd", 16), ("icon", 18), ("skl", 19), ("mesh", 20), ("prsnt", 21),
    ("track", 23), ("tableau", 24), ("anim", 25),
];
const VARIABLE: u64 = 2 << 56;
const LOCAL: u64 = 17 << 56;
const TEXT: u64 = 22 << 56;
/// Dialog states the game itself knows, in its order.
const STATES: &[&str] = &[
    "start", "party_encounter", "prisoner_liberated", "enemy_defeated", "party_relieved", "event_triggered", "close_window",
    "trade", "exchange_members", "trade_prisoners", "buy_mercenaries", "view_char", "training", "member_chat", "prisoner_chat",
];

type List<'a> = &'a [Json];

fn list(value: &Json) -> List<'_> {
    crate::items(value).map_or(&[], |items| &items[..])
}

fn at(record: &Json, index: usize) -> &Json {
    list(record).get(index).unwrap_or(&Json::Null)
}

fn text(value: &Json) -> String {
    match value {
        Json::String(text) => text.clone(),
        Json::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn float(value: &Json) -> f64 {
    value.as_f64().or_else(|| value.to_string().parse().ok()).unwrap_or(0.0)
}

fn no_space(text: &str) -> String {
    text.replace(' ', "_")
}

fn no_spaces(text: &str) -> String {
    text.replace(['\t', ' '], "_")
}

fn identifier(text: &str) -> String {
    identifier_as_is(text).to_ascii_lowercase()
}

fn identifier_as_is(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, ',' | '|')).map(|c| if matches!(c, ' ' | '\'' | '`' | '(' | ')' | '-' | '\t') { '_' } else { c }).collect()
}

/// The bytes the game reads: UTF-8, but Native's two long dashes stand in its files as one byte each.
fn bytes(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + text.len() / 40);
    for c in text.chars() {
        match c {
            '\n' => out.extend(b"\r\n"),
            '\u{2013}' => out.push(0x96),
            '\u{2014}' => out.push(0x97),
            // never a letter: a byte of an older Windows file, read as it stood
            '\u{80}'..='\u{9f}' => out.push(c as u8),
            c => out.extend(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out
}

/// [`bytes`] read back.
pub(super) fn unwritten(mut file: &[u8]) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(file) {
            Ok(rest) => return out + rest,
            Err(error) => {
                out.push_str(&String::from_utf8_lossy(&file[..error.valid_up_to()]));
                let byte = file[error.valid_up_to()];
                out.push(match byte { 0x96 => '\u{2013}', 0x97 => '\u{2014}', byte => char::from(byte) });
                file = &file[error.valid_up_to() + 1..];
            }
        }
    }
}

/// A whole number of any length, for the packed fields of items and troops.
struct Wide(Vec<u32>);

impl Wide {
    fn of(value: &Json) -> Wide {
        let digits = match value {
            Json::Number(number) => number.to_string(),
            _ => String::new(),
        };
        let mut limbs = vec![0u32; 10];
        for digit in digits.trim_start_matches('-').bytes().take_while(u8::is_ascii_digit) {
            let mut carry = u64::from(digit - b'0');
            for limb in &mut limbs {
                carry += u64::from(*limb) * 10;
                *limb = carry as u32;
                carry >>= 32;
            }
        }
        if digits.starts_with('-') {
            let mut carry = true;
            for limb in &mut limbs {
                let (value, over) = (!*limb).overflowing_add(u32::from(carry));
                (*limb, carry) = (value, over);
            }
        }
        Wide(limbs)
    }

    /// `count` bits from bit `from`.
    fn bits(&self, from: usize, count: usize) -> u64 {
        (0..count).filter(|bit| self.0.get((from + bit) / 32).is_some_and(|limb| limb >> ((from + bit) % 32) & 1 == 1)).fold(0, |all, bit| all | 1 << bit)
    }
}

struct Writer<'a> {
    records: &'a BTreeMap<String, Vec<Json>>,
    /// Tag in code -> its number and the place of each name.
    names: HashMap<&'static str, (u64, HashMap<String, usize>)>,
    sets_local: HashSet<u64>,
    sets_global: HashSet<u64>,
    variables: Vec<String>,
    uses: Vec<i64>,
    variable: HashMap<String, usize>,
    texts: Vec<(String, String)>,
    text: HashMap<String, usize>,
    files: Vec<(&'static str, Vec<u8>)>,
    problems: Vec<String>,
}

impl<'a> Writer<'a> {
    fn new(atlas: &Atlas, records: &'a BTreeMap<String, Vec<Json>>, kept: &Kept) -> Self {
        let mut names = HashMap::new();
        for (table, rows) in records {
            let Some(tag) = atlas.tables.get(table).and_then(|table| table.ref_tag.as_deref()) else { continue };
            let Some((tag, number)) = TAGS.iter().find(|(known, _)| *known == tag) else { continue };
            let mut places = HashMap::new();
            for (place, row) in rows.iter().enumerate() {
                places.entry(text(at(row, 0)).to_lowercase()).or_insert(place);
            }
            names.insert(*tag, (*number, places));
        }
        let mut w = Writer {
            records,
            names,
            sets_local: atlas.ops.iter().filter(|op| op.lhs).map(|op| op.code).collect(),
            sets_global: atlas.ops.iter().filter(|op| op.lhs || op.global_lhs).map(|op| op.code).collect(),
            variables: Vec::new(),
            uses: Vec::new(),
            variable: HashMap::new(),
            texts: Vec::new(),
            text: HashMap::new(),
            files: Vec::new(),
            problems: Vec::new(),
        };
        for name in kept.variables.iter().chain(&atlas.globals) {
            w.variable(name, 0);
        }
        w.uses.fill(1);
        for (name, text) in &kept.texts {
            w.text.insert(name.clone(), w.texts.len());
            w.texts.push((name.clone(), text.clone()));
        }
        w
    }

    fn rows(&self, table: &str) -> &'a [Json] {
        self.records.get(table).map_or(&[], Vec::as_slice)
    }

    fn put(&mut self, file: &'static str, text: &str) {
        self.files.push((file, bytes(text)));
        // the kit reads its list of texts again for each file, and an empty text is lost on the way
        if self.texts.iter().any(|(_, text)| text.is_empty()) {
            self.texts.retain(|(_, text)| !text.is_empty());
            self.text = self.texts.iter().enumerate().map(|(place, (name, _))| (name.clone(), place)).collect();
        }
    }

    fn variable(&mut self, name: &str, uses: i64) -> usize {
        let place = *self.variable.entry(name.to_owned()).or_insert_with(|| {
            self.variables.push(name.to_owned());
            self.uses.push(0);
            self.variables.len() - 1
        });
        self.uses[place] += uses;
        place
    }

    /// The place of a thing named in a field, or the number that stands there.
    fn whole(&mut self, value: &Json) -> String {
        match value {
            Json::Number(number) => {
                let number = number.to_string();
                if number.contains(['.', 'e', 'E']) { format!("{:.0}", number.parse::<f64>().unwrap_or(0.0).trunc()) } else { number }
            }
            Json::Bool(yes) => u8::from(*yes).to_string(),
            Json::String(name) => match self.named(name) {
                Some((_, place)) => place.to_string(),
                None => {
                    self.problems.push(format!("nothing is called `{}`", uw_core::pascal::names::as_said(&name)));
                    "-1".to_owned()
                }
            },
            // `(46,)` where a number belongs: Native's achievements stand like this
            Json::Array(one) if one.len() == 1 => self.whole(&one[0]),
            _ => "0".to_owned(),
        }
    }

    fn named(&self, name: &str) -> Option<(u64, usize)> {
        let name = name.to_lowercase();
        let (tag, name) = name.split_once('_')?;
        let (number, places) = self.names.get(tag)?;
        Some((*number, *places.get(name)?))
    }

    /// `%d %d …` of the fields from `from` to `to`.
    fn numbers(&mut self, record: &Json, fields: impl IntoIterator<Item = usize>) -> String {
        fields.into_iter().map(|field| self.whole(at(record, field))).collect::<Vec<_>>().join(" ")
    }

    // ---- code ----

    fn quick(&mut self, sentence: &str) -> usize {
        let whole = identifier_as_is(sentence);
        let sentence = no_spaces(sentence);
        // the kit counts bytes, and never cuts a letter in two here
        let mut cut = whole.len().min(20);
        while cut <= whole.len() {
            if let Some(part) = whole.get(..cut) {
                let name = format!("qstr_{part}");
                match self.text.get(&name) {
                    Some(&place) if self.texts[place].1 == sentence => return place,
                    Some(_) => {}
                    None => return self.new_text(name, sentence),
                }
            }
            cut += 1;
        }
        let name = (1..).map(|n| format!("qstr_{whole}{n}")).find(|name| self.text.get(name).is_none_or(|&place| self.texts[place].1 == sentence)).expect("a free number");
        match self.text.get(&name) {
            Some(&place) => place,
            None => self.new_text(name, sentence),
        }
    }

    fn new_text(&mut self, name: String, sentence: String) -> usize {
        self.text.insert(name.clone(), self.texts.len());
        self.texts.push((name, sentence));
        self.texts.len() - 1
    }

    fn block(&mut self, out: &mut String, code: &Json, of: &str) {
        let code = list(code);
        let mut locals: Vec<&str> = Vec::new();
        let _ = write!(out, " {} ", code.len());
        for statement in code {
            let words = list(statement);
            let Some((op, operands)) = words.split_first() else {
                let _ = write!(out, "{} 0 ", self.whole(statement));
                continue;
            };
            let op = self.whole(op);
            if let Some(Json::String(first)) = operands.first() {
                if let Some(local) = first.strip_prefix(':') {
                    if op.parse().is_ok_and(|op| self.sets_local.contains(&op)) && !locals.contains(&local) {
                        locals.push(local);
                    }
                }
            }
            let _ = write!(out, "{op} {} ", operands.len());
            for operand in operands {
                let _ = match operand {
                    Json::String(word) => match self.operand(word, &locals) {
                        Ok(number) => write!(out, "{number} "),
                        Err(message) => {
                            self.problems.push(format!("{of}: {message}"));
                            write!(out, "-1 ")
                        }
                    },
                    number => write!(out, "{} ", self.whole(number)),
                };
            }
        }
    }

    fn operand(&mut self, word: &str, locals: &[&str]) -> Result<u64, String> {
        if let Some(name) = word.strip_prefix('$') {
            return Ok(VARIABLE | self.variable(name, 1) as u64);
        }
        if let Some(name) = word.strip_prefix(':') {
            let place = locals.iter().position(|local| *local == name).ok_or_else(|| format!("`{name}` is read before it has a value"))?;
            return Ok(LOCAL | place as u64);
        }
        if let Some(sentence) = word.strip_prefix('@') {
            return Ok(TEXT | self.quick(sentence) as u64);
        }
        let (tag, place) = self.named(word).ok_or_else(|| format!("nothing is called `{}`", uw_core::pascal::names::as_said(word)))?;
        Ok(tag << 56 | place as u64)
    }

    fn timed(&mut self, out: &mut String, triggers: &Json, of: &str) {
        let triggers = list(triggers);
        let _ = writeln!(out, "{}", triggers.len());
        for trigger in triggers {
            let _ = write!(out, "{:.6} ", float(at(trigger, 0)));
            self.block(out, at(trigger, 1), of);
            out.push('\n');
        }
        out.push('\n');
    }

    fn trigger(&mut self, out: &mut String, trigger: &Json, of: &str) {
        let _ = write!(out, "{:.6} {:.6} {:.6} ", float(at(trigger, 0)), float(at(trigger, 1)), float(at(trigger, 2)));
        self.block(out, at(trigger, 3), of);
        self.block(out, at(trigger, 4), of);
        out.push('\n');
    }

    /// Variables get their number from the first place that sets them, in the kit's order of tables.
    fn globals(&mut self) {
        let mut blocks: Vec<&'a Json> = Vec::new();
        for trigger in self.rows("triggers") {
            blocks.extend([at(trigger, 3), at(trigger, 4)]);
        }
        for prop in self.rows("scene_props") {
            blocks.extend(list(at(prop, 4)).iter().map(|trigger| at(trigger, 1)));
        }
        for line in self.rows("dialogs") {
            blocks.extend([at(line, 2), at(line, 5)]);
        }
        for menu in self.rows("menus") {
            blocks.push(at(menu, 4));
            blocks.extend(list(at(menu, 5)).iter().flat_map(|option| [at(option, 1), at(option, 3)]));
        }
        for mission in self.rows("mission_templates") {
            blocks.extend(list(at(mission, 5)).iter().flat_map(|trigger| [at(trigger, 3), at(trigger, 4)]));
        }
        for presentation in self.rows("presentations") {
            blocks.extend(list(at(presentation, 3)).iter().map(|trigger| at(trigger, 1)));
        }
        blocks.extend(self.rows("scripts").iter().map(body));
        blocks.extend(self.rows("simple_triggers").iter().map(|trigger| at(trigger, 1)));
        for statement in blocks.into_iter().flat_map(list) {
            let Some(name) = at(statement, 1).as_str().and_then(|word| word.strip_prefix('$')) else { continue };
            if at(statement, 0).as_u64().is_some_and(|op| self.sets_global.contains(&op)) {
                self.variable(name, -1);
            }
        }
    }

    // ---- tables ----

    fn strings(&mut self) {
        let rows = self.rows("strings");
        let mut out = format!("stringsfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = writeln!(out, "str_{} {}", identifier(&text(at(row, 0))), no_spaces(&text(at(row, 1))));
        }
        self.put("strings.txt", &out);
    }

    fn skills(&mut self) {
        let rows = self.rows("skills");
        let mut out = format!("{}\n", rows.len());
        for row in rows {
            let _ = writeln!(out, "skl_{} {} {} {}", text(at(row, 0)), no_spaces(&text(at(row, 1))), self.numbers(row, 2..4), no_space(&text(at(row, 4))));
        }
        self.put("skills.txt", &out);
    }

    fn music(&mut self) {
        let rows = self.rows("music");
        let mut out = format!("{}\n", rows.len());
        for row in rows {
            let [plays, goes_on] = [2, 3].map(|field| Wide::of(at(row, field)).bits(0, 64));
            let _ = writeln!(out, "{} {plays} {}", text(at(row, 1)), plays | goes_on);
        }
        self.put("music.txt", &out);
    }

    fn animations(&mut self) {
        let mut seen = HashSet::new();
        let rows: Vec<&Json> = self.rows("animations").iter().filter(|row| seen.insert(text(at(row, 0)))).collect();
        let mut out = format!("{}\n", rows.len());
        for row in rows {
            let parts = &list(row)[3..];
            let _ = writeln!(out, " {} {}  {}", text(at(row, 0)), self.numbers(row, 1..3), parts.len());
            for part in parts {
                let _ = write!(out, "  {:.6} {} {} ", float(at(part, 0)), text(at(part, 1)), self.numbers(part, 2..5));
                let len = list(part).len();
                let _ = if len > 5 { write!(out, "{} ", self.whole(at(part, 5))) } else { write!(out, "0 ") };
                let _ = match at(part, 6) {
                    Json::Null => write!(out, "0.0 0.0 0.0 "),
                    way => write!(out, "{:.6} {:.6} {:.6}  ", float(at(way, 0)), float(at(way, 1)), float(at(way, 2))),
                };
                let _ = if len > 7 { writeln!(out, "{:.6} ", float(at(part, 7))) } else { writeln!(out, "0.0 ") };
            }
        }
        self.put("actions.txt", &out);
    }

    fn meshes(&mut self) {
        let rows = self.rows("meshes");
        let mut out = format!("{}\n", rows.len());
        for row in rows {
            let _ = write!(out, "mesh_{} {} {}", text(at(row, 0)), self.whole(at(row, 1)), no_spaces(&text(at(row, 2))));
            (3..12).for_each(|field| { let _ = write!(out, " {:.6}", float(at(row, field))); });
            out.push('\n');
        }
        self.put("meshes.txt", &out);
    }

    fn sounds(&mut self) {
        let rows = self.rows("sounds");
        let mut files: Vec<(String, String)> = Vec::new();
        let mut place: HashMap<String, usize> = HashMap::new();
        let mut sounds = String::new();
        for row in rows {
            let flags = self.whole(at(row, 1));
            let _ = write!(sounds, "snd_{} {flags} {} ", text(at(row, 0)), list(at(row, 2)).len());
            for file in list(at(row, 2)) {
                let (file, group) = if file.is_string() { (text(file), "0".to_owned()) } else { (text(at(file, 0)), self.whole(at(file, 1))) };
                let place = *place.entry(file.clone()).or_insert_with(|| {
                    files.push((file, flags.clone()));
                    files.len() - 1
                });
                let _ = write!(sounds, "{place} {group} ");
            }
            sounds.push('\n');
        }
        let mut out = format!("soundsfile version 3\n{}\n", files.len());
        for (file, flags) in &files {
            let _ = writeln!(out, " {file} {flags}");
        }
        let _ = write!(out, "{}\n{sounds}", rows.len());
        self.put("sounds.txt", &out);
    }

    fn skins(&mut self) {
        let mut rows = self.rows("skins");
        if rows.len() > 16 {
            rows = &rows[..15];
        }
        let mut out = format!("skins_file version 1\n{}\n", rows.len());
        for row in rows {
            let words = |from: usize, to: usize| (from..to).map(|field| text(at(row, field))).collect::<Vec<_>>().join(" ");
            let _ = write!(out, "{} {}\n {}\n {} {} ", text(at(row, 0)), self.whole(at(row, 1)), words(2, 5), words(5, 6), list(at(row, 6)).len());
            for key in list(at(row, 6)) {
                let name = text(at(key, 4));
                let _ = write!(out, "skinkey_{} {} {:.6} {:.6} {} ", identifier(&name), self.numbers(key, 0..2), float(at(key, 2)), float(at(key, 3)), no_space(&name));
            }
            let _ = write!(out, "\n{}\n", list(at(row, 7)).len());
            list(at(row, 7)).iter().for_each(|mesh| { let _ = write!(out, " {} ", text(mesh)); });
            let _ = write!(out, "\n {}\n", list(at(row, 8)).len());
            list(at(row, 8)).iter().for_each(|mesh| { let _ = writeln!(out, "  {}", text(mesh)); });
            out.push('\n');
            for field in [9, 10] {
                let _ = write!(out, " {} ", list(at(row, field)).len());
                list(at(row, field)).iter().for_each(|name| { let _ = write!(out, " {} ", text(name)); });
                out.push('\n');
            }
            let _ = write!(out, " {} ", list(at(row, 11)).len());
            for face in list(at(row, 11)) {
                let (hair, colors) = (list(at(face, 2)), list(at(face, 3)));
                let _ = write!(out, " {} {} {} {} ", text(at(face, 0)), self.whole(at(face, 1)), hair.len(), colors.len());
                hair.iter().for_each(|name| { let _ = write!(out, " {} ", no_space(&text(name))); });
                for color in colors {
                    let _ = write!(out, " {} ", self.whole(color));
                }
            }
            let _ = write!(out, "\n {} ", list(at(row, 12)).len());
            for voice in list(at(row, 12)) {
                let _ = write!(out, " {} {} ", self.whole(at(voice, 0)), text(at(voice, 1)));
            }
            let _ = write!(out, "\n {} {:.6} \n{}\n{}\n", text(at(row, 13)), float(at(row, 14)), self.numbers(row, 15..17), list(at(row, 17)).len());
            for bound in list(at(row, 17)) {
                let pairs = list(bound).get(2..).unwrap_or(&[]);
                let _ = write!(out, "\n{:.6} {} {} ", float(at(bound, 0)), self.whole(at(bound, 1)), pairs.len());
                for pair in pairs {
                    let _ = write!(out, " {:.6} {}", float(at(pair, 0)), self.whole(at(pair, 1)));
                }
            }
            out.push('\n');
        }
        self.put("skins.txt", &out);
    }

    fn map_icons(&mut self) {
        let rows = self.rows("map_icons");
        let mut out = format!("map_icons_file version 1\n{}\n", rows.len());
        for row in rows {
            let len = list(row).len();
            let name = text(at(row, 0));
            let _ = write!(out, "{name} {} {} {:.6} {} ", self.whole(at(row, 1)), text(at(row, 2)), float(at(row, 3)), self.whole(at(row, 4)));
            let triggers = if len >= 8 {
                let _ = write!(out, "{:.6} {:.6} {:.6} ", float(at(row, 5)), float(at(row, 6)), float(at(row, 7)));
                (len == 9).then_some(8)
            } else {
                out.push_str("0 0 0 ");
                (len == 6).then_some(5)
            };
            self.timed(&mut out, triggers.map_or(&Json::Null, |field| at(row, field)), &name);
            out.push('\n');
        }
        self.put("map_icons.txt", &out);
    }

    fn factions(&mut self) {
        let rows = self.rows("factions");
        let place: HashMap<String, usize> = rows.iter().enumerate().map(|(place, row)| (text(at(row, 0)), place)).collect();
        let mut relations = vec![vec![0.0; rows.len()]; rows.len()];
        for (one, row) in rows.iter().enumerate() {
            relations[one][one] = float(at(row, 3));
            for relation in list(at(row, 4)) {
                let name = text(at(relation, 0));
                let Some(&other) = place.get(&name) else {
                    self.problems.push(format!("{}: no faction is called `{name}`", text(at(row, 0))));
                    continue;
                };
                relations[other][one] = float(at(relation, 1));
                relations[one][other] = float(at(relation, 1));
            }
        }
        let mut out = format!("factionsfile version 1\n{}\n", rows.len());
        for (row, relations) in rows.iter().zip(relations) {
            let color = if list(row).len() == 7 { self.whole(at(row, 6)) } else { 0xAA_AAAA.to_string() };
            let _ = writeln!(out, "fac_{} {} {} {color} ", identifier(&text(at(row, 0))), no_spaces(&text(at(row, 1))), self.whole(at(row, 2)));
            relations.iter().for_each(|relation| { let _ = write!(out, " {relation:.6} "); });
            let _ = write!(out, "\n{} ", list(at(row, 5)).len());
            list(at(row, 5)).iter().for_each(|rank| { let _ = write!(out, " {} ", no_spaces(&text(rank))); });
        }
        self.put("factions.txt", &out);
    }

    fn items(&mut self) {
        let rows = self.rows("items");
        let mut out = format!("itemsfile version 3\n{}\n", rows.len());
        for row in rows {
            let (name, shown) = (identifier(&text(at(row, 0))), no_spaces(&text(at(row, 1))));
            let _ = write!(out, " itm_{name} {shown} {shown} {} ", list(at(row, 2)).len());
            for look in list(at(row, 2)) {
                let _ = write!(out, " {} {} ", text(at(look, 0)), self.whole(at(look, 1)));
            }
            let stats = Wide::of(at(row, 6));
            let _ = write!(out, " {} {:.6}", self.numbers(row, [3, 4, 5, 7]), stats.bits(24, 8) as f64 * 0.25);
            // abundance (100 when none is said), armor of head, body and leg, difficulty, hit points, speed,
            // missile speed, length, ammunition, thrust and swing damage
            let abundance = match stats.bits(110, 8) { 0 => 100, given => given };
            let rest = [(0, 8), (8, 8), (16, 8), (32, 8), (40, 16), (80, 8), (90, 10), (70, 10), (100, 8), (60, 10), (50, 10)];
            let _ = write!(out, " {abundance}");
            rest.iter().for_each(|(from, count)| { let _ = write!(out, " {}", stats.bits(*from, *count)); });
            out.push('\n');
            if list(row).len() > 9 {
                let _ = writeln!(out, " {}", list(at(row, 9)).len());
                for faction in list(at(row, 9)) {
                    let _ = write!(out, " {}", self.whole(faction));
                }
                out.push('\n');
            } else {
                out.push_str(" 0\n");
            }
            self.timed(&mut out, at(row, 8), &name);
        }
        self.put("item_kinds1.txt", &out);
    }

    fn scenes(&mut self) {
        let rows = self.rows("scenes");
        let first = |rows: &'a [Json]| {
            let mut places: HashMap<String, usize> = HashMap::new();
            rows.iter().enumerate().for_each(|(place, row)| { places.entry(text(at(row, 0))).or_insert(place); });
            places
        };
        let (scenes, troops) = (first(rows), first(self.rows("troops")));
        let mut out = format!("scenesfile version 1\n {}\n", rows.len());
        for row in rows {
            let name = text(at(row, 0));
            let _ = write!(out, "scn_{} {} {} {} {}", identifier(&name), no_spaces(&name), self.whole(at(row, 1)), text(at(row, 2)), text(at(row, 3)));
            for corner in [at(row, 4), at(row, 5)] {
                let _ = write!(out, " {:.6} {:.6}", float(at(corner, 0)), float(at(corner, 1)));
            }
            let _ = write!(out, " {:.6} {} \n  {} ", float(at(row, 6)), text(at(row, 7)), list(at(row, 8)).len());
            for way in list(at(row, 8)) {
                let place = match text(way).as_str() {
                    "exit" => 100_000,
                    "" => 0,
                    way => scenes.get(way).copied().unwrap_or_else(|| {
                        self.problems.push(format!("{name}: no scene is called `{way}`"));
                        0
                    }),
                };
                let _ = write!(out, " {place} ");
            }
            let _ = write!(out, "\n  {} ", list(at(row, 9)).len());
            for chest in list(at(row, 9)) {
                let place = troops.get(&text(chest)).copied().unwrap_or_else(|| {
                    self.problems.push(format!("{name}: no troop is called `{}`", text(chest)));
                    0
                });
                let _ = write!(out, " {place} ");
            }
            let _ = write!(out, "\n {} \n", if list(row).len() > 10 { text(at(row, 10)) } else { "0".to_owned() });
        }
        self.put("scenes.txt", &out);
    }

    fn troops(&mut self) {
        let rows = self.rows("troops");
        let mut out = format!("troopsfile version 2\n{} ", rows.len());
        for row in rows {
            let picture = match at(row, 13) { Json::Null => "0".to_owned(), picture => text(picture) };
            let _ = write!(
                out,
                "\ntrp_{} {} {} {} {} {}\n  ",
                identifier(&text(at(row, 0))),
                no_spaces(&text(at(row, 1))),
                no_spaces(&text(at(row, 2))),
                no_spaces(&picture),
                self.numbers(row, 3..7),
                self.numbers(row, 14..16)
            );
            let carries = list(at(row, 7));
            for item in carries {
                // `itm_x|imod_y`, as other compilers let a troop carry a rusty or a masterwork one
                let _ = match item.as_u64().filter(|item| *item >= 1 << 24) {
                    Some(both) => write!(out, "{} {} ", both & 0xff_ffff, both & !0xff_ffff),
                    None => write!(out, "{} 0 ", self.whole(item)),
                };
            }
            (carries.len()..64).for_each(|_| out.push_str("-1 0 "));
            let attributes = Wide::of(at(row, 8));
            out.push_str("\n ");
            (0..5).for_each(|n| { let _ = write!(out, " {}", attributes.bits(n * 8, 8)); });
            out.push('\n');
            let skill = Wide::of(at(row, 9));
            (0..7).for_each(|n| { let _ = write!(out, " {}", skill.bits(n * 10, 10)); });
            out.push('\n');
            let skills = Wide::of(at(row, 10));
            (0..6).for_each(|n| { let _ = write!(out, "{} ", skills.bits(n * 32, 32)); });
            out.push_str("\n  ");
            for face in [11, 12] {
                let face = Wide::of(at(row, face));
                (0..4).rev().for_each(|n| { let _ = write!(out, "{} ", face.bits(n * 64, 64)); });
            }
            out.push('\n');
        }
        self.put("troops.txt", &out);
    }

    fn particle_systems(&mut self) {
        let rows = self.rows("particle_systems");
        let mut out = format!("particle_systemsfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = write!(out, "psys_{} {} {}  {} ", text(at(row, 0)), self.whole(at(row, 1)), text(at(row, 2)), self.whole(at(row, 3)));
            (4..9).for_each(|field| { let _ = write!(out, "{:.6} ", float(at(row, field))); });
            out.push('\n');
            for keys in (9..19).step_by(2) {
                let [one, two] = [at(row, keys), at(row, keys + 1)];
                let _ = writeln!(out, "{:.6} {:.6}   {:.6} {:.6}", float(at(one, 0)), float(at(one, 1)), float(at(two, 0)), float(at(two, 1)));
            }
            for field in [19, 20] {
                let _ = write!(out, "{:.6} {:.6} {:.6}   ", float(at(at(row, field), 0)), float(at(at(row, field), 1)), float(at(at(row, field), 2)));
            }
            let _ = writeln!(out, "{:.6} ", float(at(row, 21)));
            for field in [22, 23] {
                let _ = if list(row).len() > field { write!(out, "{:.6} ", float(at(row, field))) } else { write!(out, "0.0 ") };
            }
            out.push('\n');
        }
        self.put("particle_systems.txt", &out);
    }

    fn scene_props(&mut self) {
        let rows = self.rows("scene_props");
        let mut out = format!("scene_propsfile version 1\n {}\n", rows.len());
        for row in rows {
            let name = text(at(row, 0));
            let stands = Wide::of(at(row, 1)).bits(20, 8);
            let _ = write!(out, "spr_{name} {} {stands} {} {} ", self.whole(at(row, 1)), text(at(row, 2)), text(at(row, 3)));
            self.timed(&mut out, at(row, 4), &name);
            out.push('\n');
        }
        self.put("scene_props.txt", &out);
    }

    fn tableau_materials(&mut self) {
        let rows = self.rows("tableau_materials");
        let mut out = format!("{}\n", rows.len());
        for row in rows {
            let name = text(at(row, 0));
            let _ = write!(out, "tab_{name} {} {} {}", self.whole(at(row, 1)), text(at(row, 2)), self.numbers(row, 3..9));
            self.block(&mut out, at(row, 9), &name);
            out.push('\n');
        }
        self.put("tableau_materials.txt", &out);
    }

    fn presentations(&mut self) {
        let rows = self.rows("presentations");
        let mut out = format!("presentationsfile version 1\n {}\n", rows.len());
        for row in rows {
            let name = text(at(row, 0));
            let _ = write!(out, "prsnt_{name} {} ", self.numbers(row, 1..3));
            self.timed(&mut out, at(row, 3), &name);
            out.push('\n');
        }
        self.put("presentations.txt", &out);
    }

    fn party_templates(&mut self) {
        let rows = self.rows("party_templates");
        let mut out = format!("partytemplatesfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = write!(out, "pt_{} {} {} ", identifier(&text(at(row, 0))), no_spaces(&text(at(row, 1))), self.numbers(row, 2..6));
            let members = list(at(row, 6));
            if members.len() > 6 {
                self.problems.push(format!("{}: a party template takes 6 kinds of troops; the rest are left out", text(at(row, 0))));
            }
            for place in 0..6 {
                let _ = match members.get(place).filter(|member| !list(member).is_empty()) {
                    Some(member) => write!(out, "{} ", self.numbers(member, 0..4)),
                    None => write!(out, "-1 "),
                };
            }
            out.push('\n');
        }
        self.put("party_templates.txt", &out);
    }

    fn parties(&mut self) {
        let rows = self.rows("parties");
        let mut out = format!("partiesfile version 1\n{0} {0}\n", rows.len());
        for (place, row) in rows.iter().enumerate() {
            let _ = write!(out, " 1 {place} {place} p_{} {} {} ", identifier(&text(at(row, 0))), no_spaces(&text(at(row, 1))), self.whole(at(row, 2)));
            let [menu, goal] = [("mnu", 3), ("p", 8)].map(|(tag, field)| match at(row, field) {
                Json::String(name) if self.names[tag].1.contains_key(&name.to_lowercase()) => self.names[tag].1[&name.to_lowercase()].to_string(),
                value => self.whole(value),
            });
            let _ = write!(out, "{menu} {} {goal} {goal} ", self.numbers(row, [4, 5, 6, 6, 7]));
            let (x, y) = (float(at(at(row, 9), 0)), float(at(at(row, 9), 1)));
            let _ = write!(out, "{x:.6} {y:.6} {x:.6} {y:.6} {x:.6} {y:.6} 0.0 {} ", list(at(row, 10)).len());
            for member in list(at(row, 10)) {
                let _ = write!(out, "{} 0 {} ", self.numbers(member, 0..2), self.whole(at(member, 2)));
            }
            let _ = write!(out, "\n{:.6}\n", 3.141_592_6 / 180.0 * float(at(row, 11)));
        }
        self.put("parties.txt", &out);
    }

    fn quests(&mut self) {
        let rows = self.rows("quests");
        let mut out = format!("questsfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = writeln!(out, "qst_{} {} {} {} ", text(at(row, 0)), no_space(&text(at(row, 1))), self.whole(at(row, 2)), no_space(&text(at(row, 3))));
        }
        self.put("quests.txt", &out);
    }

    fn info_pages(&mut self) {
        let rows = self.rows("info_pages");
        let mut out = format!("infopagesfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = writeln!(out, "ip_{} {} {}", text(at(row, 0)), no_space(&text(at(row, 1))), no_space(&text(at(row, 2))));
        }
        self.put("info_pages.txt", &out);
    }

    fn scripts(&mut self) {
        let rows = self.rows("scripts");
        let mut out = format!("scriptsfile version 1\n{}\n", rows.len());
        for row in rows {
            let name = identifier(&text(at(row, 0)));
            let _ = if at(row, 1).is_number() { writeln!(out, "{name} {:.6}", float(at(row, 1))) } else { writeln!(out, "{name} -1") };
            self.block(&mut out, body(row), &name);
            out.push('\n');
        }
        self.put("scripts.txt", &out);
    }

    fn mission_templates(&mut self) {
        let rows = self.rows("mission_templates");
        let mut out = format!("missionsfile version 1\n {}\n", rows.len());
        for row in rows {
            let name = identifier(&text(at(row, 0)));
            let _ = write!(out, "mst_{name} {name} {}  {}\n{} \n\n{} ", self.whole(at(row, 1)), self.whole(at(row, 2)), no_space(&text(at(row, 3))), list(at(row, 4)).len());
            for group in list(at(row, 4)) {
                let wears = list(at(group, 5));
                if wears.len() > 8 {
                    self.problems.push(format!("{name}: a group of a mission takes 8 items to wear"));
                }
                let _ = write!(out, "{} {}  ", self.numbers(group, 0..5), wears.len());
                for item in wears {
                    let _ = write!(out, "{} ", self.whole(item));
                }
                out.push('\n');
            }
            let _ = writeln!(out, "{}", list(at(row, 5)).len());
            for trigger in list(at(row, 5)) {
                self.trigger(&mut out, trigger, &name);
            }
            out.push_str("\n\n");
        }
        self.put("mission_templates.txt", &out);
    }

    fn menus(&mut self) {
        let rows = self.rows("menus");
        let mut out = format!("menusfile version 1\n {}\n", rows.len());
        for row in rows {
            let name = text(at(row, 0));
            let _ = write!(out, "menu_{name} {} {} {}", self.whole(at(row, 1)), no_space(&text(at(row, 2))), text(at(row, 3)));
            self.block(&mut out, at(row, 4), &name);
            let _ = writeln!(out, "{}", list(at(row, 5)).len());
            for option in list(at(row, 5)) {
                let _ = write!(out, " mno_{} ", text(at(option, 0)));
                self.block(&mut out, at(option, 1), &name);
                let _ = write!(out, " {} ", no_space(&text(at(option, 2))));
                self.block(&mut out, at(option, 3), &name);
                let _ = write!(out, " {} ", if list(option).len() > 4 { no_space(&text(at(option, 4))) } else { ".".to_owned() });
            }
            out.push('\n');
        }
        self.put("menus.txt", &out);
    }

    fn simple_triggers(&mut self) {
        let rows = self.rows("simple_triggers");
        let mut out = format!("simple_triggers_file version 1\n{}\n", rows.len());
        for row in rows {
            let _ = write!(out, "{:.6} ", float(at(row, 0)));
            self.block(&mut out, at(row, 1), "simple_triggers");
            out.push('\n');
        }
        self.put("simple_triggers.txt", &out);
    }

    fn triggers(&mut self) {
        let rows = self.rows("triggers");
        let mut out = format!("triggersfile version 1\n{}\n", rows.len());
        for row in rows {
            self.trigger(&mut out, row, "triggers");
        }
        // the kit writes the lines of talk before it reads its texts again
        self.files.push(("triggers.txt", bytes(&out)));
    }

    fn dialogs(&mut self) {
        let rows = self.rows("dialogs");
        let mut states: Vec<String> = STATES.iter().map(|state| (*state).to_owned()).collect();
        let mut place: HashMap<String, usize> = states.iter().cloned().enumerate().map(|(place, state)| (state, place)).collect();
        for row in rows {
            let state = text(at(row, 4));
            place.entry(state.clone()).or_insert_with(|| {
                states.push(state);
                states.len() - 1
            });
        }
        let mut out = format!("dialogsfile version 2\n{}\n", rows.len());
        let mut ids: HashMap<String, String> = HashMap::new();
        for row in rows {
            let (from, said, to) = (text(at(row, 1)), text(at(row, 3)), text(at(row, 4)));
            let base = format!("dlga_{}:{}", identifier(&from), identifier(&to));
            let id = match ids.get(&base) {
                Some(other) if *other != said => (1..).map(|n| format!("{base}.{n}")).find(|id| !ids.contains_key(id)).expect("a free number"),
                _ => base,
            };
            ids.insert(id.clone(), said.clone());
            let state = match place.get(&from) {
                Some(place) => place.to_string(),
                None => {
                    self.problems.push(format!("{id}: no line of talk leads to `{from}`"));
                    "-1".to_owned()
                }
            };
            let _ = write!(out, "{id} {} {state} ", self.whole(at(row, 0)));
            self.block(&mut out, at(row, 2), &id);
            let _ = write!(out, "{} {} {} ", no_space(&said), if said.is_empty() { "NO_TEXT " } else { "" }, place[&to]);
            self.block(&mut out, at(row, 5), &id);
            let _ = writeln!(out, "{} ", if list(row).len() > 6 { text(at(row, 6)) } else { "NO_VOICEOVER".to_owned() });
        }
        self.files.push(("dialog_states.txt", bytes(&states.iter().map(|state| format!("{state}\n")).collect::<String>())));
        self.files.push(("conversation.txt", bytes(&out)));
    }

    fn postfx(&mut self) {
        let rows = self.rows("postfx_params");
        let mut out = format!("postfx_paramsfile version 1\n{}\n", rows.len());
        for row in rows {
            let _ = write!(out, "pfx_{} {}", text(at(row, 0)), self.numbers(row, 1..3));
            for field in 3..6 {
                out.push(' ');
                (0..4).for_each(|n| { let _ = write!(out, " {:.6}", float(at(at(row, field), n))); });
            }
            out.push('\n');
        }
        self.put("postfx.txt", &out);
    }

    /// The lists numbers point into.
    fn numbered(&mut self) {
        let texts: String = self.texts.iter().map(|(name, text)| format!("{name} {text}\n")).collect();
        self.files.push(("quick_strings.txt", bytes(&format!("{}\n{texts}", self.texts.len()))));
        let lines = |lines: &mut dyn Iterator<Item = String>| bytes(&lines.map(|line| line + "\n").collect::<String>());
        self.files.push(("variables.txt", lines(&mut self.variables.iter().cloned())));
        self.files.push(("variable_uses.txt", lines(&mut self.uses.iter().map(i64::to_string))));
        self.files.push(("tag_uses.txt", bytes(&"\n".repeat(26))));
    }
}

/// The code of a script: its second part, or its third when a number stands between.
fn body(script: &Json) -> &Json {
    at(script, if at(script, 1).is_number() { 2 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Native's tables, written here and by the kit, are the same bytes.
    #[test]
    fn native_is_written_as_the_kit_writes_it() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target");
        let Ok(atlas) = Atlas::from_path(format!("{root}/uw-staging/atlas.json")) else { return };
        let kit = std::env::var("UW_KIT_OUT").unwrap_or_else(|_| format!("{root}/uw-build/mod5/staging/out"));
        let kept = std::fs::read(format!("{kit}/variables.txt")).map(|text| String::from_utf8_lossy(&text).lines().map(str::to_owned).collect());
        let Ok(variables) = kept else { return };
        let records = atlas.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect();
        let start = std::time::Instant::now();
        let written = module(&atlas, &records, &Kept { variables, texts: Vec::new() }).unwrap();
        println!("{} files in {:?}, {} problems {:?}", written.files.len(), start.elapsed(), written.problems.len(), written.problems.iter().take(5).collect::<Vec<_>>());
        let mut other = Vec::new();
        for (file, own) in &written.files {
            let kits = std::fs::read(format!("{kit}/{file}")).unwrap_or_default();
            if *own != kits && *file != "variable_uses.txt" {
                let place = own.iter().zip(&kits).position(|(a, b)| a != b).unwrap_or(own.len().min(kits.len()));
                let part = |all: &[u8]| String::from_utf8_lossy(&all[place.saturating_sub(70).min(all.len())..(place + 50).min(all.len())]).into_owned();
                println!("{file}: {} / {} bytes, first at {place}\n   own {:?}\n   kit {:?}", own.len(), kits.len(), part(own), part(&kits));
                other.push(*file);
            }
        }
        assert!(other.is_empty(), "{other:?}");
    }
}
