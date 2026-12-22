//! Simple record tables, `.txt` -> atlas-shaped JSON values (kit `process_*.py` formats):
//! strings, skills, factions, info_pages, map_icons, quests, music, skins, postfx_params, sounds.
//!
//! Each `parse_<table>` returns the table's records as `(id, atlas value)` pairs in file order;
//! each `ids_<table>` returns just the ordered ids (the lightweight scan the CLI runs first)
//! or the parse error, so a malformed file never masquerades as an empty table.
//!
//! The id of a pair is the atlas-style reference name the kit's id headers define
//! (`str_…`, `skl_…`, `fac_…`, `ip_…`, `qst_…`, `pfx_…`, `snd_…` — the first token of the
//! record where the format writes one). Two formats write the bare id instead, so the prefix
//! is added back: map icons (`player` -> `icon_player`; their `.txt` carries no `icon_`).
//! Music writes no id at all (only the file name), so the id is guessed from the file stem
//! (`track_<stem>`, the value's first element likewise) — wrong exactly where the stem is
//! not the track id. Skins have no prefix anywhere (`man`).
//!
//! Underscores: the writers replace spaces with `_` in display texts, so those fields read
//! back with real spaces — except where the atlas sample proves the underscore was original
//! (skin face-texture hair materials: `hair_blonde` stays). An original `_` turned space is
//! unrecoverable and accepted (a handful of Native records).

use std::collections::BTreeMap;

use serde_json::Value;

use super::TxtMod;

type Records = BTreeMap<String, Vec<(String, Value)>>;

/// One table of this group: its atlas name, its `.txt` file and its parser.
#[allow(clippy::type_complexity)] // table parser signature is shared across the txt table specs
struct Spec {
    table: &'static str,
    file: &'static str,
    parse: fn(&str) -> Result<Vec<(String, Value)>, String>,
}

const SPECS: &[Spec] = &[
    Spec {
        table: "strings",
        file: "strings.txt",
        parse: parse_strings,
    },
    Spec {
        table: "skills",
        file: "skills.txt",
        parse: parse_skills,
    },
    Spec {
        table: "factions",
        file: "factions.txt",
        parse: parse_factions,
    },
    Spec {
        table: "info_pages",
        file: "info_pages.txt",
        parse: parse_info_pages,
    },
    Spec {
        table: "map_icons",
        file: "map_icons.txt",
        parse: parse_map_icons,
    },
    Spec {
        table: "quests",
        file: "quests.txt",
        parse: parse_quests,
    },
    Spec {
        table: "music",
        file: "music.txt",
        parse: parse_music,
    },
    Spec {
        table: "skins",
        file: "skins.txt",
        parse: parse_skins,
    },
    Spec {
        table: "postfx_params",
        file: "postfx.txt",
        parse: parse_postfx_params,
    },
    Spec {
        table: "sounds",
        file: "sounds.txt",
        parse: parse_sounds,
    },
];

/// Parses every table of this group present in `m.folder`; sets their id lists in `m`.
///
/// A missing file is simply absent from the result (not an error); a malformed one is an
/// `Err` naming the table and the record. Files are read as bytes: valid UTF-8 stays UTF-8,
/// anything else decodes byte-by-byte as Latin-1 — the atlas holds such bytes that way
/// (Native `strings.txt` carries raw `0x96`/`0x97` bytes, which the atlas keeps as the
/// control characters U+0096/U+0097).
pub fn parse_all(m: &mut TxtMod) -> Result<Records, String> {
    let mut out: Records = BTreeMap::new();
    for spec in SPECS {
        let path = m.folder.join(spec.file);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {}: {e}", spec.table, path.display())),
        };
        let text = super::write::unwritten(&bytes);
        let records =
            (spec.parse)(&text).map_err(|e| format!("{} ({}): {e}", spec.table, path.display()))?;
        let ids: Vec<String> = records.iter().map(|(id, _)| id.clone()).collect();
        m.set_ids(spec.table, ids);
        out.insert(spec.table.to_owned(), records);
    }
    Ok(out)
}

// ---------- small JSON helpers ----------

fn txt(v: &str) -> Value {
    Value::String(v.to_owned())
}

/// A display text the writer wrote with `_` for spaces, read back with real spaces.
fn us(v: &str) -> Value {
    Value::String(v.replace('_', " "))
}

fn lst(items: Vec<Value>) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("list".into(), Value::Array(items));
    Value::Object(map)
}

fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn intv(v: i64) -> Value {
    Value::from(v)
}

fn floatv(v: f64) -> Value {
    let v = if v == 0.0 { 0.0 } else { v };
    serde_json::Number::from_f64(v)
        .map(Value::Number)
        .unwrap_or_else(|| Value::from(0))
}

/// A float field whose atlas sample is the integer `0` when it is zero (faction coherence,
/// map-icon offsets): zero reads back as the integer, anything else as a float.
fn zero_floatv(v: f64) -> Value {
    if v == 0.0 { Value::from(0) } else { floatv(v) }
}

fn bare_id<'a>(token: &'a str, prefix: &str) -> &'a str {
    token.strip_prefix(prefix).unwrap_or(token)
}

/// Ids of one already-parsed table, or the parse error naming the table/record. A present
/// but malformed file must surface here (W8-31 K2): returning an empty list instead let
/// callers install it as the table's ids and mass-placeholder every operand of that table
/// with no hint that the file itself was the cause.
#[allow(clippy::type_complexity)] // table parser signature is shared across the txt table specs
fn ids_of(
    text: &str,
    parse: fn(&str) -> Result<Vec<(String, Value)>, String>,
) -> Result<Vec<String>, String> {
    parse(text).map(|records| records.into_iter().map(|(id, _)| id).collect())
}

// ---------- token cursor ----------

/// Whitespace tokens of one table file, with the count/header prologue the writers emit
/// (`<name>file version <n>` then the record count; skills and music start at the count).
struct Cursor<'a> {
    toks: Vec<&'a str>,
    pos: usize,
    table: &'static str,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, table: &'static str) -> Self {
        Cursor {
            toks: text.split_whitespace().collect(),
            pos: 0,
            table,
        }
    }

    fn err(&self, rec: &str, msg: String) -> String {
        format!("{}: {rec}: {msg}", self.table)
    }

    /// The record count, skipping a `<name>file version <n>` header when one is present.
    fn file_count(&mut self, expected_version: Option<&str>) -> Result<usize, String> {
        let first = self
            .toks
            .get(self.pos)
            .ok_or_else(|| format!("{}: empty file, expected a record count", self.table))?;
        if let Ok(n) = first.parse::<i64>() {
            self.pos += 1;
            return nonnegative(self.table, "record count", first, n);
        }
        if self.toks.get(self.pos + 1) == Some(&"version") {
            let version = self.toks.get(self.pos + 2).copied().unwrap_or("");
            if let Some(want) = expected_version
                && version != want {
                    return Err(format!(
                        "{}: unsupported file version '{version}', expected '{want}'",
                        self.table
                    ));
                }
            self.pos += 3;
            let rec = "after file header";
            let tok = self.next(rec)?;
            let n: i64 = tok
                .parse()
                .map_err(|_| self.err(rec, format!("expected a record count, found '{tok}'")))?;
            return nonnegative(self.table, rec, tok, n);
        }
        Err(format!(
            "{}: expected a record count or a '<name>file version <n>' header, found '{first}'",
            self.table
        ))
    }

    fn next(&mut self, rec: &str) -> Result<&'a str, String> {
        let tok = self
            .toks
            .get(self.pos)
            .ok_or_else(|| self.err(rec, "unexpected end of file".to_owned()))?;
        self.pos += 1;
        Ok(tok)
    }

    fn tok_int(&mut self, rec: &str) -> Result<i64, String> {
        let tok = self.next(rec)?;
        tok.parse::<i64>()
            .map_err(|_| self.err(rec, format!("expected an integer, found '{tok}'")))
    }

    fn int_value(&mut self, rec: &str) -> Result<Value, String> {
        let tok = self.next(rec)?;
        if let Ok(v) = tok.parse::<i64>() {
            Ok(Value::from(v))
        } else if let Ok(v) = tok.parse::<u64>() {
            Ok(Value::from(v))
        } else {
            Err(self.err(rec, format!("expected an integer, found '{tok}'")))
        }
    }

    fn tok_float(&mut self, rec: &str) -> Result<f64, String> {
        let tok = self.next(rec)?;
        let v: f64 = tok
            .parse()
            .map_err(|_| self.err(rec, format!("expected a number, found '{tok}'")))?;
        if !v.is_finite() {
            return Err(self.err(rec, format!("expected a finite number, found '{tok}'")));
        }
        Ok(v)
    }

    /// A count field (list lengths, matrix sizes): a non-negative integer token.
    fn tok_count(&mut self, rec: &str) -> Result<usize, String> {
        let tok = self.next(rec)?;
        let n: i64 = tok
            .parse()
            .map_err(|_| self.err(rec, format!("expected a count, found '{tok}'")))?;
        nonnegative(self.table, rec, tok, n)
    }

    fn finish(&self, rec: &str) -> Result<(), String> {
        if self.pos != self.toks.len() {
            let tok = self.toks[self.pos];
            return Err(self.err(
                rec,
                format!("unexpected trailing token '{tok}' after the last record"),
            ));
        }
        Ok(())
    }
}

fn nonnegative(table: &str, rec: &str, tok: &str, n: i64) -> Result<usize, String> {
    if n < 0 {
        return Err(format!("{table}: {rec}: negative count '{tok}'"));
    }
    usize::try_from(n).map_err(|_| format!("{table}: {rec}: count '{tok}' is too large"))
}

fn rec_label(i: usize) -> String {
    format!("record {}", i + 1)
}

// ---------- strings ----------

pub fn ids_strings(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_strings)
}

/// `stringsfile version 1`, the count, then one `<str_id> <text>` line per string; the text
/// token has `_` for spaces. The atlas value is the bare id (the `str_` prefix stripped —
/// note the writer lowercased it, so an originally mixed-case id reads back lowercased) and
/// the text with real spaces.
pub fn parse_strings(text: &str) -> Result<Vec<(String, Value)>, String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return Err("strings: empty file, expected a 'stringsfile version 1' header".to_owned());
    }
    let mut at = 0;
    if lines[0].contains("version") {
        // Only the exact v1 header may be skipped: any other line mentioning
        // "version" (a newer format, a mangled header) is not a count line.
        let header: Vec<&str> = lines[0].split_whitespace().collect();
        if header != ["stringsfile", "version", "1"] {
            return Err(format!(
                "strings: expected 'stringsfile version 1' header, found '{}'",
                lines[0].trim()
            ));
        }
        at = 1;
    }
    let count_tok = lines.get(at).copied().unwrap_or("");
    let count: usize = count_tok.trim().parse().map_err(|_| {
        format!(
            "strings: expected a record count, found '{}'",
            count_tok.trim()
        )
    })?;
    let data = &lines[at + 1..];
    if data.len() < count {
        return Err(format!(
            "strings: record {}: unexpected end of file, expected {count} string(s)",
            data.len() + 1
        ));
    }
    if data.len() > count {
        return Err(format!(
            "strings: record {}: unexpected extra line '{}'",
            count + 1,
            data[count].trim()
        ));
    }
    let mut out = Vec::with_capacity((count).min(8192));
    for line in data.iter() {
        let line = line.trim();
        let (idtok, rest) = match line.find(|c: char| c.is_whitespace()) {
            Some(p) => (&line[..p], line[p..].trim()),
            None => (line, ""),
        };
        let bare = bare_id(idtok, "str_");
        out.push((idtok.to_owned(), arr(vec![txt(bare), us(rest)])));
    }
    Ok(out)
}

// ---------- skills ----------

pub fn ids_skills(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_skills)
}

/// `skl_<id> <name> <flags> <max_level> <description>` per record (name and description with
/// `_` for spaces; no file header, the first token is the count).
pub fn parse_skills(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "skills");
    let count = cur.file_count(None)?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let bare = bare_id(idtok, "skl_").to_owned();
        let rec = format!("record {} ({idtok})", i + 1);
        let name = cur.next(&rec)?;
        let flags = cur.tok_int(&rec)?;
        let max_level = cur.tok_int(&rec)?;
        // a mod may leave the description empty
        let empty = cur.toks.get(cur.pos).is_none_or(|next| next.starts_with("skl_"));
        let desc = if empty { "" } else { cur.next(&rec)? };
        out.push((
            idtok.to_owned(),
            arr(vec![
                txt(&bare),
                us(name),
                intv(flags),
                intv(max_level),
                us(desc),
            ]),
        ));
    }
    cur.finish("record after the last skill")?;
    Ok(out)
}

// ---------- factions ----------

pub fn ids_factions(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_factions)
}

/// `factionsfile version 1`, the count, then per faction: `fac_<id> <name> <flags> <color>`,
/// a whole row of the symmetric relations matrix (count floats; the diagonal is the
/// coherence), and `<rank count> <rank>…`. The atlas relations list is rebuilt from the
/// matrix row (every non-zero off-diagonal entry, in faction order) — the writer symmetrised
/// the originals, so a faction's own list gains the reverse entries others declared, and an
/// explicit `0.0` relation vanishes. The color is written in every record (default
/// `0xAAAAAA` when the tuple had none), so it is kept only when it is not that default.
pub fn parse_factions(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "factions");
    let count = cur.file_count(Some("1"))?;
    struct Raw {
        tok: String,
        bare: String,
        name: String,
        flags: i64,
        color: i64,
        row: Vec<f64>,
        ranks: Vec<Value>,
    }
    let mut raws: Vec<Raw> = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let rec = format!("record {} ({idtok})", i + 1);
        let name = cur.next(&rec)?;
        let flags = cur.tok_int(&rec)?;
        let color = cur.tok_int(&rec)?;
        let mut row = Vec::with_capacity((count).min(8192));
        for _ in 0..count {
            row.push(cur.tok_float(&rec)?);
        }
        let nranks = cur.tok_count(&rec)?;
        let mut ranks = Vec::with_capacity((nranks).min(8192));
        for _ in 0..nranks {
            ranks.push(us(cur.next(&rec)?));
        }
        raws.push(Raw {
            tok: idtok.to_owned(),
            bare: bare_id(idtok, "fac_").to_owned(),
            name: name.to_owned(),
            flags,
            color,
            row,
            ranks,
        });
    }
    cur.finish("record after the last faction")?;
    let mut out = Vec::with_capacity((count).min(8192));
    for (i, raw) in raws.iter().enumerate() {
        let mut relations = Vec::new();
        for (j, other) in raws.iter().enumerate() {
            if j != i && raw.row[j] != 0.0 {
                relations.push(arr(vec![txt(&other.bare), floatv(raw.row[j])]));
            }
        }
        let mut value = arr(vec![
            txt(&raw.bare),
            us(&raw.name),
            intv(raw.flags),
            zero_floatv(raw.row[i]),
            lst(relations),
            lst(raw.ranks.clone()),
        ]);
        if raw.color != 0xAAAAAA
            && let Value::Array(items) = &mut value {
                items.push(intv(raw.color));
            }
        out.push((raw.tok.clone(), value));
    }
    Ok(out)
}

// ---------- info pages ----------

pub fn ids_info_pages(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_info_pages)
}

/// `infopagesfile version 1`, the count, then `ip_<id> <name> <text>` per page (name and text
/// with `_` for spaces).
pub fn parse_info_pages(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "info_pages");
    let count = cur.file_count(Some("1"))?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let rec = format!("record {} ({idtok})", i + 1);
        let name = cur.next(&rec)?;
        let body = cur.next(&rec)?;
        out.push((
            idtok.to_owned(),
            arr(vec![txt(bare_id(idtok, "ip_")), us(name), us(body)]),
        ));
    }
    cur.finish("record after the last info page")?;
    Ok(out)
}

// ---------- map icons ----------

pub fn ids_map_icons(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_map_icons)
}

/// `map_icons_file version 1`, the count, then per icon: `<id> <flags> <mesh> <scale>
/// <sound> <offset_x> <offset_y> <offset_z>` and its simple-trigger block (a count, then per
/// trigger an interval and a statement block of `code argc operand*`).
///
/// The atlas tuple omits the offsets when all three are zero (the writer pads short tuples
/// with zeroes) and carries the trigger list as the next element — after the offsets for a
/// long tuple, in their place for a short one. Trigger operands stay the tagged integers
/// the file holds: resolving them needs the folder's variables and id tables, which this
/// parser does not have (the atlas holds the resolved names).
pub fn parse_map_icons(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "map_icons");
    let count = cur.file_count(Some("1"))?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let bare = bare_id(idtok, "icon_").to_owned();
        let rec = format!("record {} ({idtok})", i + 1);
        let flags = cur.tok_int(&rec)?;
        let mesh = cur.next(&rec)?;
        let scale = cur.tok_float(&rec)?;
        let sound = cur.tok_int(&rec)?;
        let off = [
            cur.tok_float(&rec)?,
            cur.tok_float(&rec)?,
            cur.tok_float(&rec)?,
        ];
        let ntriggers = cur.tok_count(&rec)?;
        let mut triggers = Vec::with_capacity((ntriggers).min(8192));
        for _ in 0..ntriggers {
            let interval = cur.tok_float(&rec)?;
            let nops = cur.tok_count(&rec)?;
            let mut ops = Vec::with_capacity((nops).min(8192));
            for _ in 0..nops {
                let code = cur.int_value(&rec)?;
                let argc = cur.tok_count(&rec)?;
                if argc == 0 {
                    ops.push(code);
                } else {
                    let mut op = vec![code];
                    for _ in 0..argc {
                        op.push(cur.int_value(&rec)?);
                    }
                    ops.push(arr(op));
                }
            }
            triggers.push(arr(vec![floatv(interval), lst(ops)]));
        }
        let mut value = vec![
            txt(&bare),
            intv(flags),
            txt(mesh),
            floatv(scale),
            intv(sound),
        ];
        let zero_offsets = off.iter().all(|v| *v == 0.0);
        if !zero_offsets {
            value.extend(off.iter().map(|v| zero_floatv(*v)));
        }
        if ntriggers > 0 {
            value.push(lst(triggers));
        }
        out.push((format!("icon_{bare}"), arr(value)));
    }
    cur.finish("record after the last map icon")?;
    Ok(out)
}

// ---------- quests ----------

pub fn ids_quests(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_quests)
}

/// `questsfile version 1`, the count, then `qst_<id> <name> <flags> <description>` per quest
/// (name and description with `_` for spaces).
pub fn parse_quests(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "quests");
    let count = cur.file_count(Some("1"))?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let rec = format!("record {} ({idtok})", i + 1);
        let name = cur.next(&rec)?;
        let flags = cur.tok_int(&rec)?;
        let desc = cur.next(&rec)?;
        out.push((
            idtok.to_owned(),
            arr(vec![
                txt(bare_id(idtok, "qst_")),
                us(name),
                intv(flags),
                us(desc),
            ]),
        ));
    }
    cur.finish("record after the last quest")?;
    Ok(out)
}

// ---------- music ----------

pub fn ids_music(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_music)
}

/// The count, then `<file> <flags> <flags|continue_flags>` per track — the writer stores the
/// OR of the two flag fields, not the continue flags. The id is not in the file at all: the
/// file stem stands in for it (right exactly where stem == id).
///
/// Continue flags are reconstructed as the OR minus the track flags, with the culture bits
/// restored when the OR carries the whole culture mask (`mtf_culture_all` = 63): both flag
/// fields hold a single culture enum (one culture or all), so a full mask in the OR can only
/// come from a continue of "all cultures" whose own-culture bit the subtraction removed.
pub fn parse_music(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "music");
    let count = cur.file_count(None)?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let file = cur.next(&rec)?;
        let rec = format!("record {} ({file})", i + 1);
        let flags = cur.tok_int(&rec)?;
        let either = cur.tok_int(&rec)?;
        let mut cont = either & !flags;
        if either & 63 == 63 {
            cont |= 63;
        }
        let stem = file.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(file);
        // Two rows can share one audio file with different flags; the original track names
        // are not in the file, but operand indices are distinct — keep the generated ids
        // distinct too (`track_<stem>`, then `track_<stem>_2`, `_3`, ... in file order).
        let id = {
            let base = format!("track_{stem}");
            let mut candidate = base.clone();
            let mut n = 2;
            while out.iter().any(|(existing, _)| existing == &candidate) {
                candidate = format!("{base}_{n}");
                n += 1;
            }
            candidate
        };
        let name = txt(id.strip_prefix("track_").unwrap_or(&id));
        out.push((id, arr(vec![name, txt(file), intv(flags), intv(cont)])));
    }
    cur.finish("record after the last track")?;
    Ok(out)
}

// ---------- skins ----------

pub fn ids_skins(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_skins)
}

/// A count-prefixed list of bare name tokens, as a `{"list": …}` value.
fn string_list(cur: &mut Cursor, rec: &str) -> Result<Value, String> {
    let n = cur.tok_count(rec)?;
    let mut items = Vec::with_capacity((n).min(8192));
    for _ in 0..n {
        items.push(txt(cur.next(rec)?));
    }
    Ok(lst(items))
}

/// `skins_file version 1`, the count, then per skin (see `process_skins.py`): name, flags,
/// body/calf/hand/head meshes, the face keys (`skinkey_<name> <int> <int> <float> <float>
/// <display name>` each, the display name with `_` for spaces), hair and beard mesh lists,
/// hair and beard texture lists, the face textures (`<name> <color> <mat count> <color
/// count> <mats…> <colors…>` each; material names keep their underscores, as the atlas
/// holds them), the voices (`<int> <snd_…>` each), skeleton, scale, the two blood-particle
/// indices, and the face-key constraints (`<float> <int> <pair count> <float> <int>…` each,
/// as a Python list). The constraints element is dropped when the count is zero (the writer
/// pads a short tuple with an empty list).
pub fn parse_skins(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "skins");
    let count = cur.file_count(Some("1"))?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let name = cur.next(&rec)?;
        let rec = format!("record {} ({name})", i + 1);
        let flags = cur.tok_int(&rec)?;
        let body = cur.next(&rec)?;
        let calf = cur.next(&rec)?;
        let hand = cur.next(&rec)?;
        let head = cur.next(&rec)?;

        let nkeys = cur.tok_count(&rec)?;
        let mut face_keys = Vec::with_capacity((nkeys).min(8192));
        for _ in 0..nkeys {
            cur.next(&rec)?; // skinkey_<identifier>, a copy of the display name below
            let a = cur.tok_int(&rec)?;
            let b = cur.tok_int(&rec)?;
            let x = cur.tok_float(&rec)?;
            let y = cur.tok_float(&rec)?;
            let key_name = cur.next(&rec)?;
            face_keys.push(arr(vec![
                intv(a),
                intv(b),
                floatv(x),
                floatv(y),
                us(key_name),
            ]));
        }

        let hair_meshes = string_list(&mut cur, &rec)?;
        let beard_meshes = string_list(&mut cur, &rec)?;
        let hair_textures = string_list(&mut cur, &rec)?;
        let beard_textures = string_list(&mut cur, &rec)?;

        let nfaces = cur.tok_count(&rec)?;
        let mut face_textures = Vec::with_capacity((nfaces).min(8192));
        for _ in 0..nfaces {
            let tex_name = cur.next(&rec)?;
            let color = cur.int_value(&rec)?;
            let nmats = cur.tok_count(&rec)?;
            let ncolors = cur.tok_count(&rec)?;
            let mut mats = Vec::with_capacity((nmats).min(8192));
            for _ in 0..nmats {
                mats.push(txt(cur.next(&rec)?));
            }
            let mut colors = Vec::with_capacity((ncolors).min(8192));
            for _ in 0..ncolors {
                colors.push(cur.int_value(&rec)?);
            }
            face_textures.push(arr(vec![txt(tex_name), color, lst(mats), lst(colors)]));
        }

        let nvoices = cur.tok_count(&rec)?;
        let mut voices = Vec::with_capacity((nvoices).min(8192));
        for _ in 0..nvoices {
            let kind = cur.tok_int(&rec)?;
            let snd = cur.next(&rec)?;
            voices.push(arr(vec![intv(kind), txt(snd)]));
        }

        let skeleton = cur.next(&rec)?;
        let scale = cur.tok_float(&rec)?;
        let blood1 = cur.tok_int(&rec)?;
        let blood2 = cur.tok_int(&rec)?;

        let nconstraints = cur.tok_count(&rec)?;
        let mut constraints = Vec::with_capacity((nconstraints).min(8192));
        for _ in 0..nconstraints {
            let base = cur.tok_float(&rec)?;
            let which = cur.tok_int(&rec)?;
            let npairs = cur.tok_count(&rec)?;
            let mut con = vec![floatv(base), intv(which)];
            for _ in 0..npairs {
                let f = cur.tok_float(&rec)?;
                let k = cur.tok_int(&rec)?;
                con.push(arr(vec![floatv(f), intv(k)]));
            }
            constraints.push(lst(con));
        }

        let mut value = vec![
            txt(name),
            intv(flags),
            txt(body),
            txt(calf),
            txt(hand),
            txt(head),
            lst(face_keys),
            hair_meshes,
            beard_meshes,
            hair_textures,
            beard_textures,
            lst(face_textures),
            lst(voices),
            txt(skeleton),
            floatv(scale),
            intv(blood1),
            intv(blood2),
        ];
        if nconstraints > 0 {
            value.push(lst(constraints));
        }
        out.push((name.to_owned(), arr(value)));
    }
    cur.finish("record after the last skin")?;
    Ok(out)
}

// ---------- postfx params ----------

pub fn ids_postfx_params(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_postfx_params)
}

/// `postfx_paramsfile version 1`, the count, then `pfx_<id> <flags> <tonemap type>` and
/// three groups of four shader parameters per record.
pub fn parse_postfx_params(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "postfx_params");
    let count = cur.file_count(Some("1"))?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let rec = format!("record {} ({idtok})", i + 1);
        let flags = cur.tok_int(&rec)?;
        let tonemap = cur.tok_int(&rec)?;
        let mut value = vec![txt(bare_id(idtok, "pfx_")), intv(flags), intv(tonemap)];
        for _ in 0..3 {
            let mut group = Vec::with_capacity(4);
            for _ in 0..4 {
                group.push(floatv(cur.tok_float(&rec)?));
            }
            value.push(lst(group));
        }
        out.push((idtok.to_owned(), arr(value)));
    }
    cur.finish("record after the last postfx param")?;
    Ok(out)
}

// ---------- sounds ----------

pub fn ids_sounds(text: &str) -> Result<Vec<String>, String> {
    ids_of(text, parse_sounds)
}

/// `soundsfile version 3`: a sample table first (the count, then `<file> <flags>` per
/// sample), then `snd_<id> <flags> <sample count> <sample index> <second>…` per sound. The
/// atlas sample list holds the file names the indices point at (a non-zero second element
/// would be a `[file, second]` pair, as the writer packs tuple samples that way).
pub fn parse_sounds(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "sounds");
    let nsamples = cur.file_count(Some("3"))?;
    let mut samples: Vec<String> = Vec::with_capacity((nsamples).min(8192));
    for i in 0..nsamples {
        let rec = format!("sample {}", i + 1);
        let file = cur.next(&rec)?;
        cur.tok_int(&rec)?; // the sample's own flags; the sound record carries its flags
        samples.push(file.to_owned());
    }
    let count = cur.tok_count("after the sample table")?;
    let mut out = Vec::with_capacity((count).min(8192));
    for i in 0..count {
        let rec = rec_label(i);
        let idtok = cur.next(&rec)?;
        let rec = format!("record {} ({idtok})", i + 1);
        let flags = cur.tok_int(&rec)?;
        let nsamps = cur.tok_count(&rec)?;
        let mut files = Vec::with_capacity((nsamps).min(8192));
        for _ in 0..nsamps {
            let index_tok = cur.next(&rec)?;
            let index: usize = index_tok.parse().map_err(|_| {
                cur.err(
                    &rec,
                    format!("expected a sample index, found '{index_tok}'"),
                )
            })?;
            let file = samples.get(index).ok_or_else(|| {
                cur.err(
                    &rec,
                    format!(
                        "sample index {index} is out of range ({} sample(s))",
                        samples.len()
                    ),
                )
            })?;
            let second = cur.tok_int(&rec)?;
            if second == 0 {
                files.push(txt(file));
            } else {
                files.push(arr(vec![txt(file), intv(second)]));
            }
        }
        out.push((
            idtok.to_owned(),
            arr(vec![txt(bare_id(idtok, "snd_")), intv(flags), lst(files)]),
        ));
    }
    cur.finish("record after the last sound")?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strings_two_records() {
        let text = "stringsfile version 1\n2\nstr_hello Hello_World\nstr_empty _\n";
        let got = parse_strings(text).expect("synthetic strings.txt parses");
        assert_eq!(ids_strings(text).expect("strings ids scan"), vec!["str_hello", "str_empty"]);
        assert_eq!(
            got,
            vec![
                ("str_hello".to_owned(), json!(["hello", "Hello World"])),
                ("str_empty".to_owned(), json!(["empty", " "])),
            ]
        );
    }

    #[test]
    fn skills_two_records() {
        let text = "2\nskl_trade Trade 19 10 Every_level_of_it.\nskl_leadership Leadership 3 10 Lead_the_way.\n";
        let got = parse_skills(text).expect("synthetic skills.txt parses");
        assert_eq!(ids_skills(text).expect("skills ids scan"), vec!["skl_trade", "skl_leadership"]);
        assert_eq!(
            got,
            vec![
                (
                    "skl_trade".to_owned(),
                    json!(["trade", "Trade", 19, 10, "Every level of it."])
                ),
                (
                    "skl_leadership".to_owned(),
                    json!(["leadership", "Leadership", 3, 10, "Lead the way."])
                ),
            ]
        );
    }

    #[test]
    fn a_skill_may_have_no_description() {
        let got = parse_skills("2\nskl_trade trade 0 10 \nskl_leadership leadership 0 10 ").unwrap();
        assert_eq!(got[0].1, json!(["trade", "trade", 0, 10, ""]));
        assert_eq!(got[1].1, json!(["leadership", "leadership", 0, 10, ""]));
    }

    #[test]
    fn factions_two_records() {
        let text = "factionsfile version 1\n2\nfac_a Alpha_Faction 0 11184810 \n 0.900000 0.100000 \n1 Ruler_One fac_b Beta 33280 8947848 \n 0.100000 0.500000 \n0 ";
        let got = parse_factions(text).expect("synthetic factions.txt parses");
        assert_eq!(ids_factions(text).expect("factions ids scan"), vec!["fac_a", "fac_b"]);
        assert_eq!(
            got,
            vec![
                (
                    "fac_a".to_owned(),
                    json!(["a", "Alpha Faction", 0, 0.9, {"list": [["b", 0.1]]}, {"list": ["Ruler One"]}])
                ),
                (
                    "fac_b".to_owned(),
                    json!(["b", "Beta", 33280, 0.5, {"list": [["a", 0.1]]}, {"list": []}, 8947848])
                ),
            ]
        );
    }

    #[test]
    fn info_pages_two_records() {
        let text = "infopagesfile version 1\n2\nip_morale Morale Morale_text_here.\nip_military Military_Campaigns Military_text.\n";
        let got = parse_info_pages(text).expect("synthetic info_pages.txt parses");
        assert_eq!(ids_info_pages(text).expect("info_pages ids scan"), vec!["ip_morale", "ip_military"]);
        assert_eq!(
            got,
            vec![
                (
                    "ip_morale".to_owned(),
                    json!(["morale", "Morale", "Morale text here."])
                ),
                (
                    "ip_military".to_owned(),
                    json!(["military", "Military Campaigns", "Military text."])
                ),
            ]
        );
    }

    #[test]
    fn map_icons_two_records() {
        let text = "map_icons_file version 1\n2\nplayer 0 player 0.150000 17 0.150000 0.173000 0.000000 0\ntown 1 map_town_a 0.350000 0 0 0 0 0\n";
        let got = parse_map_icons(text).expect("synthetic map_icons.txt parses");
        assert_eq!(ids_map_icons(text).expect("map_icons ids scan"), vec!["icon_player", "icon_town"]);
        assert_eq!(
            got,
            vec![
                (
                    "icon_player".to_owned(),
                    json!(["player", 0, "player", 0.15, 17, 0.15, 0.173, 0])
                ),
                (
                    "icon_town".to_owned(),
                    json!(["town", 1, "map_town_a", 0.35, 0])
                ),
            ]
        );
    }

    #[test]
    fn quests_two_records() {
        let text = "questsfile version 1\n2\nqst_deliver_message Deliver_Message 2 First_desc.\nqst_other Other_Quest 0 Second_desc.\n";
        let got = parse_quests(text).expect("synthetic quests.txt parses");
        assert_eq!(ids_quests(text).expect("quests ids scan"), vec!["qst_deliver_message", "qst_other"]);
        assert_eq!(
            got,
            vec![
                (
                    "qst_deliver_message".to_owned(),
                    json!(["deliver_message", "Deliver Message", 2, "First desc."])
                ),
                (
                    "qst_other".to_owned(),
                    json!(["other", "Other Quest", 0, "Second desc."])
                ),
            ]
        );
    }

    #[test]
    fn music_two_records() {
        // The second record's OR carries the full culture mask (63): the restored continue
        // flags gain the culture bit the track flags already held (3131 -> 3135).
        let text = "2\nfirst.ogg 0 0\nsecond.ogg 266244 269375\n";
        let got = parse_music(text).expect("synthetic music.txt parses");
        assert_eq!(ids_music(text).expect("music ids scan"), vec!["track_first", "track_second"]);
        assert_eq!(
            got,
            vec![
                (
                    "track_first".to_owned(),
                    json!(["first", "first.ogg", 0, 0])
                ),
                (
                    "track_second".to_owned(),
                    json!(["second", "second.ogg", 266244, 3135])
                ),
            ]
        );
    }

    #[test]
    fn skins_two_records() {
        let text = "skins_file version 1\n2\n\
man 0 body calf hand head 1 skinkey_chin 20 0 0.700000 -0.600000 Chin_Size \
1 hair_a 0 1 hair_blonde 0 1 face_a 4294967295 1 1 hair_blonde 123 \
1 0 snd_die skel_human 1.000000 2 3 1 1.700000 1 1 1.000000 26\n\
woman 1 wbody wcalf whand whead 0 0 0 0 0 0 0 skel_human 1.000000 0 0 0\n";
        let got = parse_skins(text).expect("synthetic skins.txt parses");
        assert_eq!(ids_skins(text).expect("skins ids scan"), vec!["man", "woman"]);
        assert_eq!(
            got,
            vec![
                (
                    "man".to_owned(),
                    json!(["man", 0, "body", "calf", "hand", "head",
                        {"list": [[20, 0, 0.7, -0.6, "Chin Size"]]},
                        {"list": ["hair_a"]}, {"list": []}, {"list": ["hair_blonde"]}, {"list": []},
                        {"list": [["face_a", 4_294_967_295_i64, {"list": ["hair_blonde"]}, {"list": [123]}]]},
                        {"list": [[0, "snd_die"]]}, "skel_human", 1.0, 2, 3,
                        {"list": [{"list": [1.7, 1, [1.0, 26]]}]}])
                ),
                (
                    "woman".to_owned(),
                    json!(["woman", 1, "wbody", "wcalf", "whand", "whead",
                        {"list": []}, {"list": []}, {"list": []}, {"list": []}, {"list": []},
                        {"list": []}, {"list": []}, "skel_human", 1.0, 0, 0])
                ),
            ]
        );
    }

    #[test]
    fn postfx_two_records() {
        let text = "postfx_paramsfile version 1\n2\n\
pfx_default 0 0 1.000000 2.000000 3.000000 4.000000 5.000000 6.000000 7.000000 8.000000 9.000000 10.000000 11.000000 12.000000\n\
pfx_map 0 3 128.000000 1.040000 1.294100 10.000000 2.372500 2.156900 1.843100 0.486300 1.000000 1.000000 1.050000 1.000000\n";
        let got = parse_postfx_params(text).expect("synthetic postfx.txt parses");
        assert_eq!(ids_postfx_params(text).expect("postfx ids scan"), vec!["pfx_default", "pfx_map"]);
        assert_eq!(
            got,
            vec![
                (
                    "pfx_default".to_owned(),
                    json!(["default", 0, 0,
                        {"list": [1.0, 2.0, 3.0, 4.0]},
                        {"list": [5.0, 6.0, 7.0, 8.0]},
                        {"list": [9.0, 10.0, 11.0, 12.0]}])
                ),
                (
                    "pfx_map".to_owned(),
                    json!(["map", 0, 3,
                        {"list": [128.0, 1.04, 1.2941, 10.0]},
                        {"list": [2.3725, 2.1569, 1.8431, 0.4863]},
                        {"list": [1.0, 1.0, 1.05, 1.0]}])
                ),
            ]
        );
    }

    #[test]
    fn sounds_two_records() {
        let text = "soundsfile version 3\n2\n drum.ogg 769\n other.ogg 100\n2\nsnd_click 769 1 0 0\nsnd_multi 100 2 1 0 0 0\n";
        let got = parse_sounds(text).expect("synthetic sounds.txt parses");
        assert_eq!(ids_sounds(text).expect("sounds ids scan"), vec!["snd_click", "snd_multi"]);
        assert_eq!(
            got,
            vec![
                (
                    "snd_click".to_owned(),
                    json!(["click", 769, {"list": ["drum.ogg"]}])
                ),
                (
                    "snd_multi".to_owned(),
                    json!(["multi", 100, {"list": ["other.ogg", "drum.ogg"]}])
                ),
            ]
        );
    }

    #[test]
    fn malformed_records_name_table_and_record() {
        let err = parse_skills("2\nskl_trade Trade 19\n").expect_err("truncated skills must fail");
        assert!(err.contains("skills"), "error names the table: {err}");
        assert!(
            err.contains("record 1 (skl_trade)"),
            "error names the record: {err}"
        );

        let err = parse_sounds("soundsfile version 3\n1\n a.ogg 1\n1\nsnd_x 1 1 5 0\n")
            .expect_err("out-of-range sample must fail");
        assert!(err.contains("sounds"), "error names the table: {err}");
        assert!(
            err.contains("record 1 (snd_x)"),
            "error names the record: {err}"
        );
    }

    #[test]
    fn unsupported_header_versions_are_errors_not_misparses() {
        // Only sounds declared its expected version; a `version 2` factions file
        // was silently read with the v1 layout.
        let err = parse_factions("factionsfile version 2\n0\n")
            .expect_err("factions v2 must fail");
        assert!(err.contains("unsupported file version '2'"), "{err}");
        let err = parse_strings("stringsfile version 2\n0\n").expect_err("strings v2 must fail");
        assert!(err.contains("stringsfile version 1"), "{err}");
        // The bare-count shape (no header line) still parses.
        assert!(parse_factions("0\n").expect("bare count parses").is_empty());
    }

    #[test]
    fn malformed_ids_scan_is_an_error_not_an_empty_list() {
        // W8-31 K2: a present-but-malformed file must not scan as zero ids — callers
        // install the returned list, and an empty one mass-placeholders every operand
        // of the table with the file's own error swallowed.
        let err = ids_skills("2\nskl_trade Trade 19\n").expect_err("truncated skills scan must fail");
        assert!(err.contains("skills"), "error names the table: {err}");
        assert!(
            err.contains("record 1 (skl_trade)"),
            "error names the record: {err}"
        );
        let err = ids_strings("stringsfile version 2\n0\n").expect_err("strings v2 scan must fail");
        assert!(err.contains("stringsfile version 1"), "{err}");
        let err = ids_sounds("soundsfile version 3\n1\n a.ogg 1\n1\nsnd_x 1 1 5 0\n")
            .expect_err("out-of-range sample scan must fail");
        assert!(err.contains("record 1 (snd_x)"), "{err}");
        // A genuinely empty table still scans to an empty list, not an error.
        assert_eq!(ids_strings("stringsfile version 1\n0\n").expect("empty strings scan"), Vec::<String>::new());
    }
}
