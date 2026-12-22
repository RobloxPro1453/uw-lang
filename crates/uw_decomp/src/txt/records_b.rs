//! Big record tables, `.txt` -> atlas-shaped JSON values: troops, items, parties,
//! party_templates (kit `process_troops.py` v2, `process_items.py`, `process_parties.py`,
//! `process_party_tmps.py` formats).
//!
//! Troops/items values keep the atlas `{"list": [...]}` wrapper; parties/party_templates
//! values are plain arrays. Packed fields are rebuilt as the atlas holds them (attributes,
//! weapon proficiencies, skills, face codes, item stats), including the kit's `bignum`
//! sentinel bit in troop attributes. The writers are lossy in a few places (names had their
//! spaces turned into `_`, `get_abundance` prints 100 for both 0 and 100, optional trailing
//! fields are padded with 0); the heuristics below recover the atlas form where the format
//! still determines it and are noted where they are used.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use super::TxtMod;
use super::ops::read_block;
use crate::records::ops_to_json;

type Records = BTreeMap<String, Vec<(String, Value)>>;

/// Parses every table of this group present in `m.folder`; sets their id lists in `m`.
pub fn parse_all(m: &mut TxtMod) -> Result<Records, String> {
    let mut out: Records = BTreeMap::new();
    fill_trigger_ids(m);

    let troops_path = m.folder.join("troops.txt");
    if troops_path.exists() {
        let text = read_file(&troops_path, "troops")?;
        let recs = parse_troops(&text)?;
        m.set_ids("troops", rec_ids(&recs));
        out.insert("troops".to_owned(), recs);
    }

    // Items are split over item_kinds1.txt, item_kinds2.txt, ... in numeric order; a plain
    // Native folder has only item_kinds1.txt.
    let mut item_files: Vec<(usize, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&m.folder) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(rest) = name.strip_prefix("item_kinds") else {
                continue;
            };
            let Some(num) = rest.strip_suffix(".txt") else {
                continue;
            };
            let n = if num.is_empty() {
                0
            } else {
                match num.parse::<usize>() {
                    Ok(n) => n,
                    Err(_) => continue,
                }
            };
            item_files.push((n, path));
        }
    }
    item_files.sort();
    if !item_files.is_empty() {
        let mut all: Vec<(String, Value)> = Vec::new();
        for (_, path) in &item_files {
            let text = read_file(path, "items")?;
            all.extend(parse_items_with(&text, m)?);
        }
        m.set_ids("items", rec_ids(&all));
        out.insert("items".to_owned(), all);
    }

    let parties_path = m.folder.join("parties.txt");
    if parties_path.exists() {
        let text = read_file(&parties_path, "parties")?;
        let recs = parse_parties(&text)?;
        m.set_ids("parties", rec_ids(&recs));
        out.insert("parties".to_owned(), recs);
    }

    let pt_path = m.folder.join("party_templates.txt");
    if pt_path.exists() {
        let text = read_file(&pt_path, "party_templates")?;
        let recs = parse_party_templates(&text)?;
        m.set_ids("party_templates", rec_ids(&recs));
        out.insert("party_templates".to_owned(), recs);
    }

    Ok(out)
}

pub fn ids_troops(text: &str) -> Vec<String> {
    parse_troops(text)
        .map(|recs| rec_ids(&recs))
        .unwrap_or_default()
}
pub fn parse_troops(text: &str) -> Result<Vec<(String, Value)>, String> {
    parse_troops_inner(text)
}
pub fn ids_items(text: &str) -> Vec<String> {
    parse_items(text)
        .map(|recs| rec_ids(&recs))
        .unwrap_or_default()
}
pub fn parse_items(text: &str) -> Result<Vec<(String, Value)>, String> {
    parse_items_with(text, &TxtMod::default())
}
pub fn ids_parties(text: &str) -> Vec<String> {
    parse_parties(text)
        .map(|recs| rec_ids(&recs))
        .unwrap_or_default()
}
pub fn parse_parties(text: &str) -> Result<Vec<(String, Value)>, String> {
    parse_parties_inner(text)
}
pub fn ids_party_templates(text: &str) -> Vec<String> {
    parse_party_templates(text)
        .map(|recs| rec_ids(&recs))
        .unwrap_or_default()
}
pub fn parse_party_templates(text: &str) -> Result<Vec<(String, Value)>, String> {
    parse_party_templates_inner(text)
}

// -- shared helpers ---------------------------------------------------------

fn rec_ids(recs: &[(String, Value)]) -> Vec<String> {
    recs.iter().map(|(id, _)| id.clone()).collect()
}

fn read_file(path: &std::path::Path, table: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("{table}: cannot read {}: {e}", path.display()))
}

/// Item triggers reference scripts/tableaux by tagged index; resolve them when the files
/// are in the folder and the caller has not already supplied the id lists.
fn fill_trigger_ids(m: &mut TxtMod) {
    if !m.ids.contains_key("scripts")
        && let Ok(text) = std::fs::read_to_string(m.folder.join("scripts.txt")) {
            // Script headers are bare names; operands reference `script_<name>`. Always prefix:
            // a script literally named `script_x` in the header is referenced as
            // `script_script_x`, and this fallback only runs when the caller supplied nothing.
            let ids: Vec<String> = super::scripts::script_ids(&text)
                .into_iter()
                .map(|id| format!("script_{id}"))
                .collect();
            if !ids.is_empty() {
                m.set_ids("scripts", ids);
            }
        }
    if !m.ids.contains_key("tableau_materials")
        && let Ok(text) = std::fs::read_to_string(m.folder.join("tableau_materials.txt")) {
            // Canonical scan: file tokens are `tab_<name>`, operand/atlas form is `tableau_<name>`.
            let ids = super::records_c::ids_tableau_materials(&text);
            if !ids.is_empty() {
                m.set_ids("tableau_materials", ids);
            }
        }
}

fn list_value(items: Vec<Value>) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("list".to_owned(), Value::Array(items));
    Value::Object(map)
}

fn num_i128(v: i128) -> Value {
    if let Ok(small) = i64::try_from(v) {
        Value::from(small)
    } else {
        serde_json::from_str(&v.to_string()).expect("i128 decimal is a JSON number")
    }
}

fn num_u128(v: u128) -> Value {
    if v <= u64::MAX as u128 {
        Value::from(v as u64)
    } else {
        serde_json::from_str(&v.to_string()).expect("u128 decimal is a JSON number")
    }
}

/// Unsigned big integer up to 256 bits (face codes, skills, attributes).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Big([u64; 4]);

impl Big {
    fn zero() -> Self {
        Big([0; 4])
    }
    fn is_zero(&self) -> bool {
        self.0.iter().all(|&x| x == 0)
    }
    fn or_shift_u64(&mut self, v: u64, shift: usize) {
        let limb = shift / 64;
        if limb >= 4 {
            return;
        }
        let off = shift % 64;
        self.0[limb] |= v << off;
        if off != 0 && limb + 1 < 4 {
            self.0[limb + 1] |= v >> (64 - off);
        }
    }
    fn or_shift_u128(&mut self, v: u128, shift: usize) {
        self.or_shift_u64(v as u64, shift);
        self.or_shift_u64((v >> 64) as u64, shift + 64);
    }
    fn set_bit(&mut self, bit: usize) {
        self.or_shift_u64(1, bit);
    }
    fn to_decimal(self) -> String {
        let mut limbs = self.0;
        let mut chunks: Vec<u64> = Vec::new();
        while limbs.iter().any(|&x| x != 0) {
            let mut rem: u128 = 0;
            for i in (0..4).rev() {
                let cur = (rem << 64) | limbs[i] as u128;
                limbs[i] = (cur / 1_000_000_000) as u64;
                rem = cur % 1_000_000_000;
            }
            chunks.push(rem as u64);
        }
        if chunks.is_empty() {
            return "0".to_owned();
        }
        let mut s = chunks[chunks.len() - 1].to_string();
        for c in chunks[..chunks.len() - 1].iter().rev() {
            s.push_str(&format!("{c:09}"));
        }
        s
    }
    fn to_value(self) -> Value {
        if self.0[1..].iter().all(|&x| x == 0) {
            Value::from(self.0[0])
        } else {
            serde_json::from_str(&self.to_decimal()).expect("big integer decimal is a JSON number")
        }
    }
}

struct Cursor<'a> {
    lines: Vec<&'a str>,
    i: usize,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Self {
        Cursor {
            lines: text.lines().collect(),
            i: 0,
        }
    }
    fn skip_blank(&mut self) {
        while self.i < self.lines.len() && self.lines[self.i].trim().is_empty() {
            self.i += 1;
        }
    }
    /// Next non-blank line number (1-based) and content, without consuming it.
    fn peek(&mut self) -> Option<(usize, &'a str)> {
        self.skip_blank();
        self.lines.get(self.i).map(|l| (self.i + 1, *l))
    }
    fn next(&mut self) -> Option<(usize, &'a str)> {
        let p = self.peek()?;
        self.i += 1;
        Some(p)
    }
    /// Consumes the next raw line (may be blank), for the fixed item sub-lines.
    fn next_raw(&mut self) -> Option<(usize, &'a str)> {
        let l = self.lines.get(self.i)?;
        let no = self.i + 1;
        self.i += 1;
        Some((no, l))
    }
    fn skip_header_and_count(&mut self, header: &str, two_ints: bool) -> Option<i128> {
        if let Some((_, line)) = self.peek()
            && line.trim_start().starts_with(header) {
                self.i += 1;
            }
        let (_, line) = self.peek()?;
        let toks: Vec<&str> = line.split_whitespace().collect();
        let is_count = if two_ints {
            (toks.len() == 1 || toks.len() == 2) && toks.iter().all(|t| t.parse::<i128>().is_ok())
        } else {
            toks.len() == 1 && toks[0].parse::<i128>().is_ok()
        };
        if is_count {
            let v: i128 = toks[0].parse().ok()?;
            self.i += 1;
            Some(v)
        } else {
            None
        }
    }
    fn line_no(&self) -> usize {
        self.i + 1
    }
}

fn ctx(table: &str, record: usize, id: Option<&str>, line: usize) -> String {
    match id {
        Some(id) => format!("{table}: record #{record} ({id}) at line {line}"),
        None => format!("{table}: record #{record} at line {line}"),
    }
}

fn tok_i128(tok: &str, c: &str) -> Result<i128, String> {
    tok.parse::<i128>()
        .map_err(|_| format!("{c}: '{tok}' is not an integer"))
}
fn tok_u128(tok: &str, c: &str) -> Result<u128, String> {
    tok.parse::<u128>()
        .map_err(|_| format!("{c}: '{tok}' is not an unsigned integer"))
}
fn tok_f64(tok: &str, c: &str) -> Result<f64, String> {
    let v: f64 = tok
        .parse()
        .map_err(|_| format!("{c}: '{tok}' is not a number"))?;
    // `inf`/`NaN`/`1e999` parse as f64 but corrupt packed fields (`as u128`
    // saturates) or become JSON null instead of failing like other bad tokens.
    if !v.is_finite() {
        return Err(format!("{c}: '{tok}' is not a finite number"));
    }
    Ok(v)
}

/// The kit writer turns spaces into `_`; a token with an uppercase letter was a spaced
/// name (`Novice_Fighter`), a lowercase one keeps its underscores (`find_item_cheat`).
fn smart_name(tok: &str) -> String {
    if tok.chars().any(|ch| ch.is_uppercase()) {
        tok.replace('_', " ")
    } else {
        tok.to_owned()
    }
}

/// Party names keep `_` for castle and `{!}` placeholder names; other parties had spaces.
fn party_name(tok: &str) -> String {
    if tok.ends_with("_Castle") || tok.starts_with("{!}") {
        tok.to_owned()
    } else {
        tok.replace('_', " ")
    }
}

fn without_prefix(id: &str, prefix: &str) -> String {
    id.strip_prefix(prefix).unwrap_or(id).to_owned()
}

fn check_count(table: &str, header: Option<i128>, parsed: usize) -> Result<(), String> {
    if let Some(n) = header {
        // Compare in i128: `n as usize` truncated a corrupt count like 2^64 to 0
        // and let an empty file pass a header that declared records.
        if n < 0 || n != parsed as i128 {
            return Err(format!(
                "{table}: header count {n} but parsed {parsed} record(s)"
            ));
        }
    }
    Ok(())
}

// -- troops -----------------------------------------------------------------

const BIGNUM_BIT: usize = 126; // header_common: bignum = 0x4000...0 (bit 126)

fn parse_troops_inner(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text);
    let count = cur.skip_header_and_count("troopsfile", false);
    let mut out: Vec<(String, Value)> = Vec::new();
    while let Some((lineno, header)) = cur.next() {
        let rec = out.len() + 1;
        let toks: Vec<&str> = header.split_whitespace().collect();
        if toks.len() != 10 {
            return Err(format!(
                "troops: record #{rec} at line {lineno}: expected 10 tokens (id name plural image flags scene reserved faction upgrade1 upgrade2), found {}",
                toks.len()
            ));
        }
        let id = toks[0];
        let c = ctx("troops", rec, Some(id), lineno);
        let flags = tok_i128(toks[4], &c)?;
        let scene = tok_i128(toks[5], &c)?;
        let reserved = tok_i128(toks[6], &c)?;
        let faction = tok_i128(toks[7], &c)?;
        let upgrade1 = tok_i128(toks[8], &c)?;
        let upgrade2 = tok_i128(toks[9], &c)?;
        let image_tok = toks[3];

        // Inventory line: fixed pairs (item index, 0), padded with -1 to 64 entries.
        let (inv_line_no, inv_line) = need_line(&mut cur, "troops", rec, Some(id), "inventory")?;
        let inv_toks: Vec<&str> = inv_line.split_whitespace().collect();
        if !inv_toks.len().is_multiple_of(2) {
            return Err(format!(
                "{}: inventory line {inv_line_no}: odd token count {}",
                ctx("troops", rec, Some(id), lineno),
                inv_toks.len()
            ));
        }
        let mut inventory: Vec<Value> = Vec::new();
        let mut k = 0;
        while k < inv_toks.len() {
            let item = tok_i128(inv_toks[k], &ctx("troops", rec, Some(id), inv_line_no))?;
            let modifier = tok_i128(inv_toks[k + 1], &ctx("troops", rec, Some(id), inv_line_no))?;
            // -1 is the writer's empty-slot pad; any other negative index is corrupt.
            if item < -1 {
                return Err(format!(
                    "{}: inventory line {inv_line_no}: invalid item index {item}",
                    ctx("troops", rec, Some(id), lineno)
                ));
            }
            if item != -1 {
                // the kit always writes 0; other compilers write what `itm_x|imod_y` said
                inventory.push(num_i128(item | modifier));
            }
            k += 2;
        }

        let attrib = numeric_line(&mut cur, "troops", rec, Some(id), "attributes", 5, lineno)?;
        let wp = numeric_line(
            &mut cur,
            "troops",
            rec,
            Some(id),
            "weapon proficiencies",
            7,
            lineno,
        )?;
        let skills = numeric_line(&mut cur, "troops", rec, Some(id), "skills", 6, lineno)?;
        let face = numeric_line(&mut cur, "troops", rec, Some(id), "face codes", 8, lineno)?;

        // Attributes: the writer drops the bignum sentinel bits; str_/agi_/int_/cha_
        // components set bit 126 and level() sets it shifted by 32 (bit 158).
        let (strength, agility, intelligence, charisma, level) =
            (attrib[0], attrib[1], attrib[2], attrib[3], attrib[4]);
        let mut attrib_big = Big::zero();
        attrib_big.or_shift_u128(strength as u128, 0);
        attrib_big.or_shift_u128(agility as u128, 8);
        attrib_big.or_shift_u128(intelligence as u128, 16);
        attrib_big.or_shift_u128(charisma as u128, 24);
        attrib_big.or_shift_u128(level as u128, 32);
        if strength != 0 || agility != 0 || intelligence != 0 || charisma != 0 {
            attrib_big.set_bit(BIGNUM_BIT);
        }
        if level != 0 {
            attrib_big.set_bit(BIGNUM_BIT + 32);
        }

        let mut wp_big = Big::zero();
        for (i, v) in wp.iter().enumerate() {
            wp_big.or_shift_u128(*v as u128, 10 * i);
        }
        let mut skills_big = Big::zero();
        for (i, v) in skills.iter().enumerate() {
            skills_big.or_shift_u128(*v as u128, 32 * i);
        }
        // Face codes: 4 u64 words each, written most-significant first.
        let face_code = |words: &[i128]| -> Big {
            let mut b = Big::zero();
            for (i, w) in words.iter().enumerate() {
                b.or_shift_u128(*w as u128, 64 * (3 - i));
            }
            b
        };
        let face1 = face_code(&face[0..4]);
        let face2 = face_code(&face[4..8]);

        let mut lst: Vec<Value> = vec![
            Value::String(without_prefix(id, "trp_")),
            Value::String(smart_name(toks[1])),
            Value::String(smart_name(toks[2])),
            num_i128(flags),
            num_i128(scene),
            num_i128(reserved),
            num_i128(faction),
            list_value(inventory),
            attrib_big.to_value(),
            wp_big.to_value(),
            skills_big.to_value(),
            face1.to_value(),
        ];
        // The writer pads short tuples with 0 to length 16; the atlas keeps the original
        // length (12 hero, 13 with a second face code, 16 with image/upgrades).
        if upgrade1 != 0 || upgrade2 != 0 || image_tok != "0" {
            lst.push(face2.to_value());
            match image_tok.parse::<i128>() {
                Ok(n) => lst.push(num_i128(n)),
                Err(_) => lst.push(Value::String(image_tok.to_owned())),
            }
            lst.push(num_i128(upgrade1));
            lst.push(num_i128(upgrade2));
        } else if !face2.is_zero() || (face1.is_zero() && flags & 0x10 == 0) {
            lst.push(face2.to_value());
        }
        out.push((id.to_owned(), list_value(lst)));
    }
    check_count("troops", count, out.len())?;
    Ok(out)
}

fn need_line<'a>(
    cur: &mut Cursor<'a>,
    table: &str,
    rec: usize,
    id: Option<&str>,
    what: &str,
) -> Result<(usize, &'a str), String> {
    // Sub-lines are part of the record's fixed 6-line block: take the next raw line so a
    // blank line inside a record is an error, not a silent skip.
    let header_line = cur.line_no();
    cur.next_raw().ok_or_else(|| {
        format!(
            "{}: missing {what} line after line {header_line}",
            ctx(table, rec, id, header_line)
        )
    })
}

fn numeric_line(
    cur: &mut Cursor,
    table: &str,
    rec: usize,
    id: Option<&str>,
    what: &str,
    expect: usize,
    header_line: usize,
) -> Result<Vec<i128>, String> {
    let (lineno, line) = need_line(cur, table, rec, id, what)?;
    let toks: Vec<&str> = line.split_whitespace().collect();
    if toks.len() != expect {
        return Err(format!(
            "{}: {what} line {lineno}: expected {expect} numbers, found {}",
            ctx(table, rec, id, header_line),
            toks.len()
        ));
    }
    let values: Vec<i128> = toks
        .iter()
        .map(|t| tok_i128(t, &ctx(table, rec, id, lineno)))
        .collect::<Result<_, _>>()?;
    // The kit writer masks every one of these fields to unsigned pieces
    // (attrib bytes, wp words, skill dwords, face u64 words), so a negative
    // token is corrupt; `as u128` packing would otherwise spread its sign
    // bits into neighbouring fields without any error.
    if let Some(bad) = values.iter().find(|v| **v < 0) {
        return Err(format!(
            "{}: {what} line {lineno}: negative value {bad}",
            ctx(table, rec, id, header_line)
        ));
    }
    Ok(values)
}

// -- items ------------------------------------------------------------------

/// Whitespace tokens of `line` paired with the run of ASCII spaces preceding each.
/// The kit item writer (`process_items.py`) writes segments with a trailing space
/// plus the next segment's leading space, and `" %s %d "` per mesh: exactly one
/// space sits between a mesh name and its bits token, so any further spaces before
/// the bits token are trailing spaces belonging to the mesh name itself (Native
/// carries `sword_viking_c_scabbard␣`, which arrives as a double space).
/// `split_whitespace` alone collapses that empty field away (1-byte X5 loss).
fn spaced_tokens(line: &str) -> Vec<(&str, usize)> {
    let mut out: Vec<(&str, usize)> = Vec::new();
    let mut rest = line;
    loop {
        let spaces = rest.bytes().take_while(|b| *b == b' ').count();
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            break;
        }
        let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        out.push((&trimmed[..end], spaces));
        rest = &trimmed[end..];
    }
    out
}

fn parse_items_with(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text);
    let count = cur.skip_header_and_count("itemsfile", false);
    let mut out: Vec<(String, Value)> = Vec::new();
    while let Some((lineno, header)) = cur.next() {
        let rec = out.len() + 1;
        let spaced = spaced_tokens(header);
        let toks: Vec<&str> = spaced.iter().map(|(tok, _)| *tok).collect();
        if toks.len() < 4 {
            return Err(format!(
                "{}: expected item header (id name name mesh-count ...), found {} token(s)",
                ctx("items", rec, None, lineno),
                toks.len()
            ));
        }
        let id = toks[0];
        let c = ctx("items", rec, Some(id), lineno);
        let nmesh: usize = toks[3]
            .parse()
            .map_err(|_| format!("{c}: mesh count '{}' is not a number", toks[3]))?;
        // Validate the declared mesh count against the available token pairs BEFORE any
        // offset arithmetic: `4 + 2 * nmesh` itself can overflow on a corrupt header.
        if toks.len() < 4 + 17 || !(toks.len() - 21).is_multiple_of(2) || (toks.len() - 21) / 2 != nmesh {
            return Err(format!(
                "{}: expected header (id name name mesh-count ... {nmesh} mesh pair(s) ... 17 stat fields), found {} token(s)",
                c,
                toks.len()
            ));
        }
        let rest_at = 4 + 2 * nmesh;
        let mut meshes: Vec<Value> = Vec::new();
        for i in 0..nmesh {
            let bits = tok_u128(toks[5 + 2 * i], &c)?;
            // One of the spaces before the bits token is the writer's separator;
            // the rest are trailing spaces of the mesh name (see `spaced_tokens`).
            let trailing = spaced[5 + 2 * i].1.saturating_sub(1);
            let mut mesh = toks[4 + 2 * i].to_owned();
            mesh.push_str(&" ".repeat(trailing));
            meshes.push(Value::Array(vec![
                Value::String(mesh),
                num_u128(bits),
            ]));
        }
        let r = &toks[rest_at..];
        let flags = tok_u128(r[0], &c)?;
        let caps = tok_u128(r[1], &c)?;
        let value = tok_i128(r[2], &c)?;
        let imodbits = tok_u128(r[3], &c)?;
        let weight = tok_f64(r[4], &c)?;
        let abundance_txt = tok_i128(r[5], &c)?;
        let head = tok_u128(r[6], &c)?;
        let body = tok_u128(r[7], &c)?;
        let leg = tok_u128(r[8], &c)?;
        let difficulty = tok_u128(r[9], &c)?;
        let hit_points = tok_u128(r[10], &c)?;
        let speed = tok_u128(r[11], &c)?;
        let shoot_speed = tok_u128(r[12], &c)?;
        let weapon_length = tok_u128(r[13], &c)?;
        let max_ammo = tok_u128(r[14], &c)?;
        let thrust = tok_u128(r[15], &c)?;
        let swing = tok_u128(r[16], &c)?;
        // get_abundance prints 100 for a stored 0 as well as for 100; armor/book item
        // definitions carry abundance(100), weapon-like types normally omit it.
        let abundance: u128 = if abundance_txt == 100 {
            match flags & 0xff {
                11 | 12 | 13 | 14 | 15 | 20 => 100,
                _ => 0,
            }
        } else {
            abundance_txt as u128
        };
        let weight_bits = (weight * 4.0).round() as u128 & 0xff;
        let stats: u128 = head
            | (body << 8)
            | (leg << 16)
            | (weight_bits << 24)
            | (difficulty << 32)
            | (hit_points << 40)
            | (swing << 50)
            | (thrust << 60)
            | (weapon_length << 70)
            | (speed << 80)
            | (shoot_speed << 90)
            | (max_ammo << 100)
            | (abundance << 110);

        // Sold-in faction indices (count line, then one line holding them).
        let (sold_line_no, sold_line) =
            need_line_skip_blank(&mut cur, "items", rec, Some(id), "sold-in count")?;
        let sold_toks: Vec<&str> = sold_line.split_whitespace().collect();
        let sold_count: i128 = sold_toks
            .first()
            .map(|t| tok_i128(t, &ctx("items", rec, Some(id), sold_line_no)))
            .transpose()?
            .ok_or_else(|| {
                format!(
                    "{}: empty sold-in count line",
                    ctx("items", rec, Some(id), sold_line_no)
                )
            })?;
        if sold_count < 0 {
            return Err(format!(
                "{}: negative sold-in count {sold_count}",
                ctx("items", rec, Some(id), sold_line_no)
            ));
        }
        let mut sold_in: Vec<Value> = Vec::new();
        while (sold_in.len() as i128) < sold_count {
            let (fl_no, fl) = need_line(&mut cur, "items", rec, Some(id), "sold-in factions")?;
            for t in fl.split_whitespace() {
                sold_in.push(num_i128(tok_i128(t, &ctx("items", rec, Some(id), fl_no))?));
            }
        }
        if sold_in.len() as i128 != sold_count {
            return Err(format!(
                "{}: sold-in line {sold_line_no} lists {} faction(s), expected {sold_count}",
                c,
                sold_in.len()
            ));
        }

        // Simple triggers: count line, then "<delay> <statement block>" lines.
        let (trig_line_no, trig_line) =
            need_line_skip_blank(&mut cur, "items", rec, Some(id), "trigger count")?;
        let trig_toks: Vec<&str> = trig_line.split_whitespace().collect();
        let trig_count: i128 = trig_toks
            .first()
            .map(|t| tok_i128(t, &ctx("items", rec, Some(id), trig_line_no)))
            .transpose()?
            .ok_or_else(|| {
                format!(
                    "{}: empty trigger count line",
                    ctx("items", rec, Some(id), trig_line_no)
                )
            })?;
        if trig_count < 0 {
            return Err(format!(
                "{}: negative trigger count {trig_count}",
                ctx("items", rec, Some(id), trig_line_no)
            ));
        }
        let mut triggers: Vec<Value> = Vec::new();
        for _ in 0..trig_count {
            let (tl_no, tl) = need_line(&mut cur, "items", rec, Some(id), "trigger")?;
            let tt: Vec<&str> = tl.split_whitespace().collect();
            if tt.is_empty() {
                return Err(format!(
                    "{}: empty trigger line {tl_no}",
                    ctx("items", rec, Some(id), lineno)
                ));
            }
            let delay = tok_f64(tt[0], &ctx("items", rec, Some(id), tl_no))?;
            let mut ints: Vec<i64> = Vec::new();
            for t in &tt[1..] {
                ints.push(t.parse::<i64>().map_err(|_| {
                    format!(
                        "{}: trigger token '{t}' is not an integer",
                        ctx("items", rec, Some(id), tl_no)
                    )
                })?);
            }
            let mut pos = 0usize;
            let ops = read_block(&ints, &mut pos, m).map_err(|e| {
                format!(
                    "{}: trigger at line {tl_no}: {e}",
                    ctx("items", rec, Some(id), lineno)
                )
            })?;
            if pos != ints.len() {
                return Err(format!(
                    "{}: trigger at line {tl_no}: block consumed {pos} of {} tokens",
                    ctx("items", rec, Some(id), lineno),
                    ints.len()
                ));
            }
            triggers.push(Value::Array(vec![Value::from(delay), ops_to_json(&ops)]));
        }

        let mut lst: Vec<Value> = vec![
            Value::String(without_prefix(id, "itm_")),
            Value::String(smart_name(toks[1])),
            list_value(meshes),
            num_u128(flags),
            num_u128(caps),
            num_i128(value),
            num_u128(stats),
            num_u128(imodbits),
        ];
        // The atlas keeps the trigger list only when the tuple has it (items with
        // triggers, and sold-in items always carry an empty trigger list before sold_in).
        if sold_count > 0 {
            lst.push(list_value(triggers));
            lst.push(list_value(sold_in));
        } else if trig_count > 0 {
            lst.push(list_value(triggers));
        }
        out.push((id.to_owned(), list_value(lst)));
    }
    check_count("items", count, out.len())?;
    Ok(out)
}

fn need_line_skip_blank<'a>(
    cur: &mut Cursor<'a>,
    table: &str,
    rec: usize,
    id: Option<&str>,
    what: &str,
) -> Result<(usize, &'a str), String> {
    let header_line = cur.line_no();
    cur.next().ok_or_else(|| {
        format!(
            "{}: missing {what} line after line {header_line}",
            ctx(table, rec, id, header_line)
        )
    })
}

// -- parties ----------------------------------------------------------------

fn parse_parties_inner(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text);
    let count = cur.skip_header_and_count("partiesfile", true);
    let mut out: Vec<(String, Value)> = Vec::new();
    while let Some((lineno, header)) = cur.next() {
        let rec = out.len() + 1;
        let toks: Vec<&str> = header.split_whitespace().collect();
        if toks.len() < 22 {
            return Err(format!(
                "{}: expected party line (1 index index p_id name flags menu template faction personality personality behavior target target x y x y x y 0.0 members ...), found {} token(s)",
                ctx("parties", rec, None, lineno),
                toks.len()
            ));
        }
        let id = toks[3];
        let c = ctx("parties", rec, Some(id), lineno);
        let nmembers = tok_i128(toks[21], &c)?;
        // Compare without narrowing/overflowing: the suffix must be whole groups of 4 whose
        // count equals the declared member count (toks.len() >= 22 was checked above).
        if nmembers < 0 || !(toks.len() - 22).is_multiple_of(4) || ((toks.len() - 22) / 4) as i128 != nmembers {
            return Err(format!(
                "{}: member count {nmembers} does not match {} tokens",
                c,
                toks.len()
            ));
        }
        let int_at = |i: usize, cur_c: &str| tok_i128(toks[i], cur_c);
        let mut stacks: Vec<Value> = Vec::new();
        for s in 0..nmembers as usize {
            let b = 22 + 4 * s;
            let troop = int_at(b, &c)?;
            let count_n = int_at(b + 1, &c)?;
            let _zero = int_at(b + 2, &c)?;
            let mflags = int_at(b + 3, &c)?;
            stacks.push(Value::Array(vec![
                num_i128(troop),
                num_i128(count_n),
                num_i128(mflags),
            ]));
        }
        let x = coord(toks[14], &c)?;
        let y = coord(toks[15], &c)?;

        let (bearing_line_no, bearing_line) =
            need_line(&mut cur, "parties", rec, Some(id), "bearing")?;
        let bearing = tok_f64(
            bearing_line.trim(),
            &ctx("parties", rec, Some(id), bearing_line_no),
        )?;

        let mut lst: Vec<Value> = vec![
            Value::String(without_prefix(id, "p_")),
            Value::String(party_name(toks[4])),
            num_i128(int_at(5, &c)?),
            num_i128(int_at(6, &c)?),
            num_i128(int_at(7, &c)?),
            num_i128(int_at(8, &c)?),
            num_i128(int_at(9, &c)?),
            num_i128(int_at(11, &c)?),
            num_i128(int_at(12, &c)?),
            Value::Array(vec![x, y]),
            list_value(stacks),
        ];
        if let Some(dir) = direction(bearing) {
            lst.push(dir);
        }
        out.push((id.to_owned(), Value::Array(lst)));
    }
    check_count("parties", count, out.len())?;
    Ok(out)
}

fn coord(tok: &str, c: &str) -> Result<Value, String> {
    let f = tok_f64(tok, c)?;
    if f.fract() == 0.0 && f.abs() < 9.0e15 {
        Ok(Value::from(f as i64))
    } else {
        Ok(Value::from(f))
    }
}

/// The writer stores direction (degrees) as radians on its own line, `0.0` when absent.
fn direction(bearing: f64) -> Option<Value> {
    if bearing == 0.0 {
        return None;
    }
    let deg = bearing * 180.0 / std::f64::consts::PI;
    let rounded = deg.round();
    if (deg - rounded).abs() < 0.001 {
        Some(Value::from(rounded as i64))
    } else {
        Some(Value::from((deg * 100.0).round() / 100.0))
    }
}

// -- party templates --------------------------------------------------------

fn parse_party_templates_inner(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text);
    let count = cur.skip_header_and_count("partytemplatesfile", false);
    let mut out: Vec<(String, Value)> = Vec::new();
    while let Some((lineno, line)) = cur.next() {
        let rec = out.len() + 1;
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.len() < 6 {
            return Err(format!(
                "{}: expected party template line (pt_id name flags menu faction personality slots...), found {} token(s)",
                ctx("party_templates", rec, None, lineno),
                toks.len()
            ));
        }
        let id = toks[0];
        let c = ctx("party_templates", rec, Some(id), lineno);
        let mut stacks: Vec<Value> = Vec::new();
        let mut pos = 6usize;
        while pos < toks.len() {
            if toks[pos] == "-1" {
                pos += 1;
                continue;
            }
            if pos + 3 >= toks.len() {
                return Err(format!("{}: truncated stack slot at token {}", c, pos + 1));
            }
            let a = tok_i128(toks[pos], &c)?;
            let b = tok_i128(toks[pos + 1], &c)?;
            let cc = tok_i128(toks[pos + 2], &c)?;
            let d = tok_i128(toks[pos + 3], &c)?;
            if d == 0 {
                stacks.push(Value::Array(vec![num_i128(a), num_i128(b), num_i128(cc)]));
            } else {
                stacks.push(Value::Array(vec![
                    num_i128(a),
                    num_i128(b),
                    num_i128(cc),
                    num_i128(d),
                ]));
            }
            pos += 4;
        }
        let lst = vec![
            Value::String(without_prefix(id, "pt_")),
            Value::String(smart_name(toks[1])),
            num_i128(tok_i128(toks[2], &c)?),
            num_i128(tok_i128(toks[3], &c)?),
            num_i128(tok_i128(toks[4], &c)?),
            num_i128(tok_i128(toks[5], &c)?),
            list_value(stacks),
        ];
        out.push((id.to_owned(), Value::Array(lst)));
    }
    check_count("party_templates", count, out.len())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_troop_parses_to_atlas_shape() {
        let text = "troopsfile version 2\n1 \ntrp_test_troop Test_Troop Test_Troops 0 16 0 0 1 0 0\n 5 0 7 0\n 4 4 4 4 0\n 10 20 30 40 50 60 0\n1 0 0 0 0 0\n 0 0 0 0 0 0 0 0\n";
        let recs = parse_troops(text).expect("synthetic troops.txt parses");
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].0, "trp_test_troop");
        let lst = recs[0]
            .1
            .get("list")
            .and_then(|v| v.as_array())
            .expect("list wrapper");
        assert_eq!(lst.len(), 12);
        assert_eq!(lst[0], Value::String("test_troop".to_owned()));
        assert_eq!(lst[1], Value::String("Test Troop".to_owned()));
        assert_eq!(lst[2], Value::String("Test Troops".to_owned()));
        assert_eq!(lst[3], Value::from(16));
        assert_eq!(lst[6], Value::from(1));
        assert_eq!(lst[7], serde_json::json!({"list": [5, 7]}));
        let attrib: u128 = (1u128 << 126) | 4 | (4 << 8) | (4 << 16) | (4 << 24);
        assert_eq!(lst[8].to_string(), attrib.to_string());
        let wp: u128 = 10 | (20 << 10) | (30 << 20) | (40 << 30) | (50 << 40) | (60 << 50);
        assert_eq!(lst[9].to_string(), wp.to_string());
        assert_eq!(lst[10], Value::from(1));
        assert_eq!(lst[11], Value::from(0));
        assert_eq!(ids_troops(text), vec!["trp_test_troop".to_owned()]);
    }

    #[test]
    fn synthetic_items_parse_to_atlas_shape() {
        let text = concat!(
            "itemsfile version 3\n2\n",
            " itm_test_sword Test_Sword Test_Sword 1 long_sword 0 12345 678 250 0 2.500000 50 0 10 20 1 100 90 80 70 5 20 30\n",
            " 0\n0\n\n",
            " itm_test_shield Test_Shield Test_Shield 1 shield_a 0 7 8 10 0 1.000000 100 5 0 0 0 200 0 0 0 0 0 0\n",
            " 1\n 3\n0\n\n",
        );
        let recs = parse_items(text).expect("synthetic item_kinds1.txt parses");
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].0, "itm_test_sword");
        assert_eq!(recs[1].0, "itm_test_shield");
        let first = recs[0]
            .1
            .get("list")
            .and_then(|v| v.as_array())
            .expect("list wrapper");
        assert_eq!(first.len(), 8);
        assert_eq!(first[0], Value::String("test_sword".to_owned()));
        assert_eq!(first[1], Value::String("Test Sword".to_owned()));
        assert_eq!(first[2], serde_json::json!({"list": [["long_sword", 0]]}));
        assert_eq!(first[3], Value::from(12345));
        assert_eq!(first[5], Value::from(250));
        let stats: u128 = (10 << 8)
            | (20 << 16)
            | (10 << 24)
            | (1 << 32)
            | (100 << 40)
            | (30 << 50)
            | (20 << 60)
            | (70 << 70)
            | (90 << 80)
            | (80 << 90)
            | (5 << 100)
            | (50 << 110);
        assert_eq!(first[6].to_string(), stats.to_string());
        let second = recs[1]
            .1
            .get("list")
            .and_then(|v| v.as_array())
            .expect("list wrapper");
        assert_eq!(second.len(), 10);
        assert_eq!(second[8], serde_json::json!({"list": []}));
        assert_eq!(second[9], serde_json::json!({"list": [3]}));
        assert_eq!(
            ids_items(text),
            vec!["itm_test_sword".to_owned(), "itm_test_shield".to_owned()]
        );
    }

    #[test]
    fn items_mesh_trailing_space_survives_parse() {
        // Kit writer segments (`process_items.py`): `"... %d "`, then per mesh
        // `" %s %d "`, then `" %d ..."` -- structural double spaces sit at segment
        // boundaries, but mesh->bits has exactly one separator space, so a mesh
        // name with a trailing space (Native `sword_viking_c_scabbard␣`) shows
        // up as a double space before its bits token and must keep that space.
        let text = concat!(
            "itemsfile version 3\n1\n",
            " itm_test_sword Test_Sword Test_Sword 2 ",
            " sword_a 0 ",
            " sword_scabbard  3458 ",
            "12345 678 250 0 2.500000 50 0 10 20 1 100 90 80 70 5 20 30\n",
            " 0\n0\n\n",
        );
        let recs = parse_items(text).expect("trailing-space mesh item parses");
        assert_eq!(recs.len(), 1);
        let first = recs[0]
            .1
            .get("list")
            .and_then(|v| v.as_array())
            .expect("list wrapper");
        assert_eq!(
            first[2],
            serde_json::json!({"list": [["sword_a", 0], ["sword_scabbard ", 3458]]})
        );
    }

    #[test]
    fn corrupt_counts_and_fields_error_instead_of_wrapping() {
        // Header count 2^64 truncated to 0 under `as usize` and passed with no records.
        let err = parse_troops("troopsfile version 2\n18446744073709551616\n")
            .expect_err("wrapped header count must fail");
        assert!(err.contains("troops"), "{err}");

        // Negative packed troop field (attributes line): the writer only emits
        // unsigned pieces, so this is corrupt, not a huge packed value.
        let text = "troopsfile version 2\n1 \ntrp_test_troop Test_Troop Test_Troops 0 16 0 0 1 0 0\n 5 0 7 0\n -1 4 4 4 0\n 4 4 4 4 0\n 10 20 30 40 50 60 0\n1 0 0 0 0 0\n 0 0 0 0 0 0 0 0\n";
        let err = parse_troops(text).expect_err("negative attribute must fail");
        assert!(err.contains("negative"), "{err}");

        // Inventory index below the -1 empty-slot pad.
        let text = text.replace(" 5 0 7 0\n", " -5 0 7 0\n").replace("-1 4 4 4 0", "4 4 4 4 0");
        let err = parse_troops(&text).expect_err("invalid inventory index must fail");
        assert!(err.contains("item index"), "{err}");

        // Non-finite item weight: `inf` used to saturate into the packed stats.
        let items = concat!(
            "itemsfile version 3\n1\n",
            " itm_test_sword Test_Sword Test_Sword 1 long_sword 0 12345 678 250 0 inf 50 0 10 20 1 100 90 80 70 5 20 30\n",
            " 0\n0\n\n",
        );
        let err = parse_items(items).expect_err("infinite weight must fail");
        assert!(err.contains("finite"), "{err}");
    }
}
