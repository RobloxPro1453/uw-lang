//! Remaining record tables, `.txt` -> atlas-shaped JSON values: scenes, scene_props, meshes,
//! particle_systems, animations, tableau_materials.
//!
//! Each `parse_<table>` returns the table's records as `(id, atlas value)` pairs in file order;
//! each `ids_<table>` returns just the ordered ids (the lightweight scan the CLI runs first).
//! Values mirror `atlas.json` entry values (source-shaped lists, `{list: ...}` wrappers, bare
//! names); file formats are the kit's `process_*.py` writers, cited per parser.
//!
//! Animations have no `animations.txt` in a compiled folder: `process_animations.py` writes
//! `actions.txt` (`write_actions(..., "actions.txt")`), grouping sequences by action code, so
//! `parse_animations` reads that format (verified against the atlas `animations` table).

use std::collections::BTreeMap;

use serde_json::{Number, Value};

use super::TxtMod;
use super::decode::TAG_TABLES;

type Records = BTreeMap<String, Vec<(String, Value)>>;

/// Parses every table of this group present in `m.folder`; sets their id lists in `m`.
pub fn parse_all(m: &mut TxtMod) -> Result<Records, String> {
    const FILES: [(&str, &str); 6] = [
        ("scenes", "scenes.txt"),
        ("scene_props", "scene_props.txt"),
        ("meshes", "meshes.txt"),
        ("particle_systems", "particle_systems.txt"),
        ("animations", "actions.txt"),
        ("tableau_materials", "tableau_materials.txt"),
    ];
    let mut present: Vec<(&'static str, String)> = Vec::new();
    for (table, file) in FILES {
        let path = m.folder.join(file);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let ids = match table {
                    "scenes" => ids_scenes(&text),
                    "scene_props" => ids_scene_props(&text),
                    "meshes" => ids_meshes(&text),
                    "particle_systems" => ids_particle_systems(&text),
                    "animations" => ids_animations(&text),
                    _ => ids_tableau_materials(&text),
                };
                m.set_ids(table, ids);
                present.push((table, text));
            }
            Err(_) => {
                if path.exists() {
                    return Err(format!("{table}: cannot read {file}"));
                }
            }
        }
    }
    let mut out: Records = BTreeMap::new();
    for (table, text) in &present {
        let records = match *table {
            "scenes" => parse_scenes_with(text, m)?,
            "scene_props" => parse_scene_props_with(text, m)?,
            "meshes" => parse_meshes(text)?,
            "particle_systems" => parse_particle_systems(text)?,
            "animations" => parse_animations(text)?,
            _ => parse_tableau_materials_with(text, m)?,
        };
        out.insert(table.to_string(), records);
    }
    Ok(out)
}

// ---------- shared token cursor ----------

struct Cursor<'a> {
    toks: Vec<&'a str>,
    pos: usize,
    table: &'static str,
    record: String,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, table: &'static str) -> Self {
        Self {
            toks: text.split_whitespace().collect(),
            pos: 0,
            table,
            record: "header".to_owned(),
        }
    }

    fn err(&self, msg: impl std::fmt::Display) -> String {
        format!("{} record {}: {}", self.table, self.record, msg)
    }

    fn next_tok(&mut self) -> Result<&'a str, String> {
        let tok = self
            .toks
            .get(self.pos)
            .copied()
            .ok_or_else(|| self.err("unexpected end of file"))?;
        self.pos += 1;
        Ok(tok)
    }

    fn int(&mut self) -> Result<i64, String> {
        let tok = self.next_tok()?;
        tok.parse::<i64>()
            .map_err(|_| self.err(format!("expected integer, got '{tok}'")))
    }

    fn float(&mut self) -> Result<f64, String> {
        let tok = self.next_tok()?;
        let v: f64 = tok
            .parse()
            .map_err(|_| self.err(format!("expected number, got '{tok}'")))?;
        // `inf`/`NaN`/`1e999` parse as f64 but `num` would store them as JSON
        // null, silently corrupting the record instead of failing.
        if !v.is_finite() {
            return Err(self.err(format!("expected finite number, got '{tok}'")));
        }
        Ok(v)
    }

    fn count(&mut self) -> Result<usize, String> {
        let v = self.int()?;
        if v < 0 {
            return Err(self.err(format!("negative count {v}")));
        }
        Ok(v as usize)
    }

    /// `<name>file version 1` header + record count (`process_scenes.py` style).
    fn header_count(&mut self, name: &str) -> Result<usize, String> {
        for want in [name, "version", "1"] {
            if self.next_tok()? != want {
                return Err(self.err(format!("bad file header, expected '{want}'")));
            }
        }
        self.count()
    }

    fn finish(&self) -> Result<(), String> {
        if self.pos != self.toks.len() {
            return Err(self.err(format!("{} trailing token(s)", self.toks.len() - self.pos)));
        }
        Ok(())
    }
}

fn num(x: f64) -> Value {
    Number::from_f64(x)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

fn strip<'a>(s: &'a str, prefix: &str) -> &'a str {
    s.strip_prefix(prefix).unwrap_or(s)
}

/// `tab_<name>` file token -> (`tableau_<name>` atlas id, `<name>`).
fn tableau_id_name(token: &str) -> (String, String) {
    match token.strip_prefix("tab_") {
        Some(name) => (format!("tableau_{name}"), name.to_owned()),
        None => (token.to_owned(), token.to_owned()),
    }
}

/// One `.txt` operand as an atlas value: plain integers stay, tagged values resolve through `m`
/// (register-tagged integers stay raw, as the atlas holds them).
pub(crate) fn atlas_operand(v: i64, m: &TxtMod) -> Value {
    if v >= (1i64 << 56) {
        let uv = v as u64;
        let (tag, index) = (uv >> 56, uv & ((1u64 << 56) - 1));
        let known =
            tag == 2 || tag == 17 || tag == 22 || TAG_TABLES.iter().any(|(t, _, _)| *t == tag);
        if tag != 1 && known {
            return Value::String(m.resolve(tag, index));
        }
    }
    Value::from(v)
}

/// One statement block (`process_operations.py` `save_statement_block`): a count, then
/// `code argc operand*` statements. Zero-argument statements are the bare opcode integer in the
/// atlas (the source writes them bare), the rest are `[code, operands...]`.
fn read_block(cur: &mut Cursor, m: &TxtMod) -> Result<Vec<Value>, String> {
    let n = cur.count()?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let code = cur.int()?;
        let argc = cur.count()?;
        if argc == 0 {
            out.push(Value::from(code));
            continue;
        }
        let mut stmt = Vec::with_capacity((argc + 1).min(8192));
        stmt.push(Value::from(code));
        for _ in 0..argc {
            let v = cur.int()?;
            stmt.push(atlas_operand(v, m));
        }
        out.push(Value::Array(stmt));
    }
    Ok(out)
}

// ---------- lightweight id scans ----------

struct Tok<'a> {
    toks: Vec<&'a str>,
    pos: usize,
}

impl<'a> Tok<'a> {
    fn next_tok(&mut self) -> Option<&'a str> {
        let tok = self.toks.get(self.pos).copied()?;
        self.pos += 1;
        Some(tok)
    }

    fn int(&mut self) -> Option<i64> {
        self.next_tok()?.parse().ok()
    }

    fn skip_block(&mut self) -> Option<()> {
        // Kit statement shape: `code argc operand*` (same order as `read_block`).
        let n = self.int()?;
        for _ in 0..n {
            self.int()?;
            let argc = self.int()?;
            for _ in 0..argc {
                self.int()?;
            }
        }
        Some(())
    }
}

fn scan_ids(
    text: &str,
    header_tokens: usize,
    mut skip: impl FnMut(&mut Tok) -> Option<String>,
) -> Vec<String> {
    let mut t = Tok {
        toks: text.split_whitespace().collect(),
        pos: 0,
    };
    for _ in 0..header_tokens {
        t.next_tok();
    }
    let Some(n) = t.int() else { return Vec::new() };
    let mut ids = Vec::new();
    for _ in 0..n.max(0) {
        match skip(&mut t) {
            Some(id) => ids.push(id),
            None => break,
        }
    }
    ids
}

pub fn ids_scenes(text: &str) -> Vec<String> {
    scan_ids(text, 3, |t| {
        let id = t.next_tok()?.to_owned();
        for _ in 0..10 {
            t.next_tok()?;
        }
        for _ in 0..2 {
            let n = t.int()?;
            for _ in 0..n.max(0) {
                t.next_tok()?;
            }
        }
        t.next_tok()?;
        Some(id)
    })
}

pub fn ids_scene_props(text: &str) -> Vec<String> {
    scan_ids(text, 3, |t| {
        let id = t.next_tok()?.to_owned();
        for _ in 0..4 {
            t.next_tok()?;
        }
        // flags, hit points (written by `get_spr_hit_points`, not a field), mesh, physics
        let ntrig = t.int()?;
        for _ in 0..ntrig.max(0) {
            t.next_tok()?; // trigger interval
            t.skip_block()?;
        }
        Some(id)
    })
}

pub fn ids_meshes(text: &str) -> Vec<String> {
    scan_ids(text, 0, |t| {
        let id = t.next_tok()?.to_owned();
        for _ in 0..11 {
            t.next_tok()?;
        }
        Some(id)
    })
}

pub fn ids_particle_systems(text: &str) -> Vec<String> {
    scan_ids(text, 3, |t| {
        let id = t.next_tok()?.to_owned();
        for _ in 0..37 {
            t.next_tok()?;
        }
        Some(id)
    })
}

pub fn ids_animations(text: &str) -> Vec<String> {
    // `actions.txt`: per action code, `<code> <flags> <master> <num_sequences>` then fixed
    // 10-token sequences (`process_animations.py` `write_actions`).
    scan_ids(text, 0, |t| {
        let code = t.next_tok()?.to_owned();
        t.int()?;
        t.int()?;
        let nseq = t.int()?;
        // Never form `nseq * 10`: a corrupt count near i64::MAX overflowed (panic
        // in debug builds) before the token check could stop the scan.
        for _ in 0..nseq.max(0) {
            for _ in 0..10 {
                t.next_tok()?;
            }
        }
        Some(format!("anim_{code}"))
    })
}

pub fn ids_tableau_materials(text: &str) -> Vec<String> {
    scan_ids(text, 0, |t| {
        let (id, _) = tableau_id_name(t.next_tok()?);
        for _ in 0..8 {
            t.next_tok()?;
        }
        t.skip_block()?;
        Some(id)
    })
}

// ---------- scenes (`process_scenes.py`) ----------

pub fn parse_scenes(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut m = TxtMod::default();
    m.set_ids("scenes", ids_scenes(text));
    parse_scenes_with(text, &m)
}

fn parse_scenes_with(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    struct Raw {
        id: String,
        flags: i64,
        mesh: String,
        body: String,
        min: [f64; 2],
        max: [f64; 2],
        water: f64,
        terrain: String,
        passages: Vec<i64>,
        chest: Vec<i64>,
        outer: String,
    }
    let mut cur = Cursor::new(text, "scenes");
    let n = cur.header_count("scenesfile")?;
    let mut raw: Vec<Raw> = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let id = cur.next_tok()?.to_owned();
        cur.record = id.clone();
        cur.next_tok()?; // display name (spaces already replaced by the writer; not an atlas field)
        let flags = cur.int()?;
        let mesh = cur.next_tok()?.to_owned();
        let body = cur.next_tok()?.to_owned();
        let min = [cur.float()?, cur.float()?];
        let max = [cur.float()?, cur.float()?];
        let water = cur.float()?;
        let terrain = cur.next_tok()?.to_owned();
        let npass = cur.count()?;
        let mut passages = Vec::with_capacity(npass.min(8192));
        for _ in 0..npass {
            passages.push(cur.int()?);
        }
        let nchest = cur.count()?;
        let mut chest = Vec::with_capacity(nchest.min(8192));
        for _ in 0..nchest {
            chest.push(cur.int()?);
        }
        let outer = cur.next_tok()?.to_owned();
        raw.push(Raw {
            id,
            flags,
            mesh,
            body,
            min,
            max,
            water,
            terrain,
            passages,
            chest,
            outer,
        });
    }
    cur.finish()?;
    let names: Vec<&str> = raw.iter().map(|r| strip(&r.id, "scn_")).collect();
    let mut out = Vec::with_capacity(raw.len());
    for r in &raw {
        let mut passages = Vec::with_capacity(r.passages.len());
        for &idx in &r.passages {
            // `write_passage`: "exit" -> 100000, "" -> 0, otherwise the scene index.
            let name = if idx == 100_000 {
                "exit".to_owned()
            } else if idx == 0 {
                String::new()
            } else {
                match names.get(idx as usize) {
                    Some(name) => (*name).to_owned(),
                    None => {
                        return Err(format!(
                            "scenes record {}: passage scene index {idx} out of range",
                            r.id
                        ));
                    }
                }
            };
            passages.push(Value::String(name));
        }
        let chest: Vec<Value> = r
            .chest
            .iter()
            .map(|&idx| {
                // A negative index must not clamp to troop 0 (`idx.max(0)` did);
                // it takes the same placeholder path as an out-of-range index.
                if idx < 0 {
                    return Value::String(format!("trp#{idx}"));
                }
                match m.id("troops", idx as usize) {
                    Some(tid) => Value::String(strip(tid, "trp_").to_owned()),
                    None => Value::String(format!("trp#{idx}")),
                }
            })
            .collect();
        let mut value = vec![
            Value::String(strip(&r.id, "scn_").to_owned()),
            Value::from(r.flags),
            Value::String(r.mesh.clone()),
            Value::String(r.body.clone()),
            Value::Array(r.min.iter().map(|&x| num(x)).collect()),
            Value::Array(r.max.iter().map(|&x| num(x)).collect()),
            num(r.water),
            Value::String(r.terrain.clone()),
            Value::Object(
                [("list".to_owned(), Value::Array(passages))]
                    .into_iter()
                    .collect(),
            ),
            Value::Object(
                [("list".to_owned(), Value::Array(chest))]
                    .into_iter()
                    .collect(),
            ),
        ];
        if r.outer != "0" {
            value.push(Value::String(r.outer.clone()));
        }
        out.push((r.id.clone(), Value::Array(value)));
    }
    Ok(out)
}

// ---------- scene_props (`process_scene_props.py`) ----------

pub fn parse_scene_props(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut m = TxtMod::default();
    m.set_ids("scene_props", ids_scene_props(text));
    parse_scene_props_with(text, &m)
}

fn parse_scene_props_with(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "scene_props");
    let n = cur.header_count("scene_propsfile")?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let id = cur.next_tok()?.to_owned();
        cur.record = id.clone();
        let flags = cur.int()?;
        cur.int()?; // hit points derived from the flags by the writer; not an atlas field
        let mesh = cur.next_tok()?.to_owned();
        let physics = cur.next_tok()?.to_owned();
        let ntrig = cur.count()?;
        let mut triggers = Vec::with_capacity(ntrig.min(8192));
        for _ in 0..ntrig {
            let interval = cur.float()?;
            let stmts = read_block(&mut cur, m)?;
            triggers.push(Value::Array(vec![
                num(interval),
                Value::Object(
                    [("list".to_owned(), Value::Array(stmts))]
                        .into_iter()
                        .collect(),
                ),
            ]));
        }
        let value = Value::Array(vec![
            Value::String(strip(&id, "spr_").to_owned()),
            Value::from(flags),
            Value::String(mesh),
            Value::String(physics),
            Value::Object(
                [("list".to_owned(), Value::Array(triggers))]
                    .into_iter()
                    .collect(),
            ),
        ]);
        out.push((id, value));
    }
    cur.finish()?;
    Ok(out)
}

// ---------- meshes (`process_meshes.py`) ----------

pub fn parse_meshes(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "meshes");
    let n = cur.count()?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let id = cur.next_tok()?.to_owned();
        cur.record = id.clone();
        let flags = cur.int()?;
        let resource = cur.next_tok()?.to_owned();
        let mut value = vec![
            Value::String(strip(&id, "mesh_").to_owned()),
            Value::from(flags),
            Value::String(resource),
        ];
        for _ in 0..9 {
            value.push(num(cur.float()?));
        }
        out.push((id, Value::Array(value)));
    }
    cur.finish()?;
    Ok(out)
}

// ---------- particle_systems (`process_particle_sys.py`) ----------

pub fn parse_particle_systems(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "particle_systems");
    let n = cur.header_count("particle_systemsfile")?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let id = cur.next_tok()?.to_owned();
        cur.record = id.clone();
        let flags = cur.int()?;
        let mesh = cur.next_tok()?.to_owned();
        let num_particles = cur.int()?;
        let mut value = vec![
            Value::String(strip(&id, "psys_").to_owned()),
            Value::from(flags),
            Value::String(mesh),
            Value::from(num_particles),
        ];
        for _ in 0..5 {
            value.push(num(cur.float()?));
        }
        // Five colour/scale channels, each two key pairs (`save_psys_keys`).
        for _ in 0..5 {
            for _ in 0..2 {
                value.push(Value::Array(vec![num(cur.float()?), num(cur.float()?)]));
            }
        }
        for _ in 0..2 {
            value.push(Value::Array(vec![
                num(cur.float()?),
                num(cur.float()?),
                num(cur.float()?),
            ]));
        }
        // Emit randomness, particle rotation speed, particle rotation damping. The writer
        // writes the last two with `%f` when the source record has them and the literal
        // token `0.0` when it does not (`process_particle_sys.py`), so the token text says
        // whether they exist: pad tokens mean the record ends at emit randomness, and
        // emitting explicit 0.0 fields would rewrite the pads as `%f` zeros.
        value.push(num(cur.float()?));
        let speed_tok = cur.next_tok()?.to_owned();
        let damping_tok = cur.next_tok()?.to_owned();
        if speed_tok != "0.0" || damping_tok != "0.0" {
            let speed: f64 = speed_tok
                .parse()
                .map_err(|_| cur.err(format!("expected number, got '{speed_tok}'")))?;
            let damping: f64 = damping_tok
                .parse()
                .map_err(|_| cur.err(format!("expected number, got '{damping_tok}'")))?;
            if !speed.is_finite() || !damping.is_finite() {
                let bad = if speed.is_finite() { &damping_tok } else { &speed_tok };
                return Err(cur.err(format!("expected finite number, got '{bad}'")));
            }
            value.push(num(speed));
            value.push(num(damping));
        }
        out.push((id, Value::Array(value)));
    }
    cur.finish()?;
    Ok(out)
}

// ---------- animations (`process_animations.py`, compiled to `actions.txt`) ----------

pub fn parse_animations(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "animations");
    let n = cur.count()?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let code = cur.next_tok()?.to_owned();
        cur.record = format!("anim_{code}");
        let flags = cur.int()?;
        let master = cur.int()?;
        let nseq = cur.count()?;
        let mut value = vec![
            Value::String(code.clone()),
            Value::from(flags),
            Value::from(master),
        ];
        for _ in 0..nseq {
            let dur = cur.float()?;
            let anim_name = cur.next_tok()?.to_owned();
            let a = cur.int()?;
            let b = cur.int()?;
            let c = cur.int()?;
            // The writer appends each tail field only when the source sequence has it
            // (`process_animations.py` `write_actions`): a missing `d` writes `0`, missing
            // xyz/blend write the literal tokens `0.0`, present ones write `%d`/`%f`. The
            // token TEXT therefore says which fields the source had — a present-but-zero
            // xyz writes `0.000000`, an absent one `0.0` — so keep exactly the fields whose
            // tokens are not the pads (a nonzero `d` token is present even when xyz/blend
            // are pads). Emitting a zero tail the source did not have would rewrite those
            // pads as `%f` zeros and change the bytes.
            let d_tok = cur.next_tok()?.to_owned();
            let d: i64 = d_tok
                .parse()
                .map_err(|_| cur.err(format!("expected integer, got '{d_tok}'")))?;
            let mut xyz_toks = [String::new(), String::new(), String::new()];
            let mut xyz = [0.0f64; 3];
            for slot in 0..3 {
                xyz_toks[slot] = cur.next_tok()?.to_owned();
                xyz[slot] = xyz_toks[slot]
                    .parse()
                    .map_err(|_| cur.err(format!("expected number, got '{}'", xyz_toks[slot])))?;
                if !xyz[slot].is_finite() {
                    return Err(
                        cur.err(format!("expected finite number, got '{}'", xyz_toks[slot]))
                    );
                }
            }
            let blend_tok = cur.next_tok()?.to_owned();
            let blend: f64 = blend_tok
                .parse()
                .map_err(|_| cur.err(format!("expected number, got '{blend_tok}'")))?;
            if !blend.is_finite() {
                return Err(cur.err(format!("expected finite number, got '{blend_tok}'")));
            }
            let mut seq = vec![
                num(dur),
                Value::String(anim_name),
                Value::from(a),
                Value::from(b),
                Value::from(c),
            ];
            let xyz_present = xyz_toks.iter().any(|t| t != "0.0");
            let blend_present = blend_tok != "0.0";
            if xyz_present || blend_present || d_tok != "0" {
                seq.push(Value::from(d));
                if xyz_present || blend_present {
                    seq.push(Value::Array(xyz.iter().map(|&x| num(x)).collect()));
                    if blend_present {
                        seq.push(num(blend));
                    }
                }
            }
            value.push(Value::Object(
                [("list".to_owned(), Value::Array(seq))]
                    .into_iter()
                    .collect(),
            ));
        }
        let wrapped = Value::Object(
            [("list".to_owned(), Value::Array(value))]
                .into_iter()
                .collect(),
        );
        out.push((format!("anim_{code}"), wrapped));
    }
    cur.finish()?;
    Ok(out)
}

// ---------- tableau_materials (`process_tableau_materials.py`) ----------

pub fn parse_tableau_materials(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut m = TxtMod::default();
    m.set_ids("tableau_materials", ids_tableau_materials(text));
    parse_tableau_materials_with(text, &m)
}

fn parse_tableau_materials_with(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cursor::new(text, "tableau_materials");
    let n = cur.count()?;
    let mut out = Vec::with_capacity(n.min(8192));
    for _ in 0..n {
        let token = cur.next_tok()?.to_owned();
        let (id, name) = tableau_id_name(&token);
        cur.record = id.clone();
        let flags = cur.int()?;
        let sample = cur.next_tok()?.to_owned();
        let mut value = vec![
            Value::String(name),
            Value::from(flags),
            Value::String(sample),
        ];
        for _ in 0..6 {
            value.push(Value::from(cur.int()?));
        }
        let stmts = read_block(&mut cur, m)?;
        value.push(Value::Object(
            [("list".to_owned(), Value::Array(stmts))]
                .into_iter()
                .collect(),
        ));
        out.push((id, Value::Array(value)));
    }
    cur.finish()?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scenes_basic() {
        let text = "scenesfile version 1\n2\n\
            scn_alpha Alpha_Town 0 none none 0.0 0.0 10.0 20.0 -5.0 0xabc 3 100000 0 1 0 0\n\
            scn_beta Beta 256 mesh_x body_y 1.5 2.5 3.5 4.5 -0.5 0 0 1 0 outer_terrain_plain_1\n";
        assert_eq!(ids_scenes(text), ["scn_alpha", "scn_beta"]);
        let got = parse_scenes(text).unwrap();
        assert_eq!(
            got[0].1,
            json!(["alpha", 0, "none", "none", [0.0, 0.0], [10.0, 20.0], -5.0, "0xabc",
                   {"list": ["exit", "", "beta"]}, {"list": []}])
        );
        // Outer terrain token other than "0" becomes field_11; chest troop index without a
        // troops id list stays a placeholder.
        assert_eq!(
            got[1].1,
            json!(["beta", 256, "mesh_x", "body_y", [1.5, 2.5], [3.5, 4.5], -0.5, "0",
                   {"list": []}, {"list": ["trp#0"]}, "outer_terrain_plain_1"])
        );
    }

    #[test]
    fn scene_props_basic() {
        // tag 17 (local variable) operand 0, and a bare try_begin-style statement.
        let text = "scene_propsfile version 1\n1\n\
            spr_lamp 16384 0 light_sphere 0 1 -40.0 2 2147485921 0 2071 2 1224979098644774912 5\n";
        assert_eq!(ids_scene_props(text), ["spr_lamp"]);
        let got = parse_scene_props(text).unwrap();
        assert_eq!(
            got[0].1,
            json!(["lamp", 16384, "light_sphere", "0",
                   {"list": [[-40.0, {"list": [2_147_485_921_i64, [2071, ":l0", 5]]}]]}])
        );
    }

    #[test]
    fn meshes_basic() {
        let text = "1\nmesh_cube 0 cube_res 0.0 1.0 2.0 0.0 0.0 0.0 1.0 1.0 1.0\n";
        assert_eq!(ids_meshes(text), ["mesh_cube"]);
        let got = parse_meshes(text).unwrap();
        assert_eq!(
            got[0].1,
            json!([
                "cube", 0, "cube_res", 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0
            ])
        );
        assert!(parse_meshes("0\n").unwrap().is_empty());
    }

    #[test]
    fn particle_systems_basic() {
        let keys = "1.0 0.5 1.0 0.5\n".repeat(5);
        let text = format!(
            "particle_systemsfile version 1\n1\npsys_puff 3 mesh_puff 7 0.5 0.25 1.0 2.0 3.0 {keys}4.0 5.0 6.0 7.0 8.0 9.0 0.75 0.500000 0.250000\n"
        );
        assert_eq!(ids_particle_systems(&text), ["psys_puff"]);
        let got = parse_particle_systems(&text).unwrap();
        let v = &got[0].1;
        assert_eq!(v[0], json!("puff"));
        assert_eq!(v[3], json!(7));
        assert_eq!(v[9], json!([1.0, 0.5]));
        assert_eq!(v[19], json!([4.0, 5.0, 6.0]));
        assert_eq!(v[21], json!(0.75));
        assert_eq!(v[22], json!(0.5));
        assert_eq!(v[23], json!(0.25));
        assert_eq!(v.as_array().unwrap().len(), 24);
        // Pad tokens (`0.0`, the writer's absent-field spelling): the record ends at 22.
        let padded = text.replace("0.500000 0.250000", "0.0 0.0");
        let got = parse_particle_systems(&padded).unwrap();
        assert_eq!(got[0].1.as_array().unwrap().len(), 22);
    }

    #[test]
    fn animations_actions_basic() {
        let text = "2\n jump 256 2197815298 1\n 1.0 jump 22 46 2 0 0.0 0.0 0.0 0.0\n \
            stand 0 16777216 1\n 3.0 anim_human 50 52 1342177280 0 0.0 0.0 0.0 0.25\n";
        assert_eq!(ids_animations(text), ["anim_jump", "anim_stand"]);
        let got = parse_animations(text).unwrap();
        // All-default tail: the sequence stops at five elements.
        assert_eq!(
            got[0].1,
            json!({"list": ["jump", 256, 2_197_815_298_i64, {"list": [1.0, "jump", 22, 46, 2]}]})
        );
        assert_eq!(
            got[1].1,
            json!({"list": ["stand", 0, 16777216,
                             {"list": [3.0, "anim_human", 50, 52, 1342177280, 0, [0.0, 0.0, 0.0], 0.25]}]})
        );
    }

    #[test]
    fn tableau_materials_basic() {
        // tag 24 operand 0 resolves through this file's own ids (tab_ token, tableau_ id).
        let text = "1\ntab_one 0 sample_mesh 10 20 0 0 5 6 1 1980 1 1729382256910270464\n";
        assert_eq!(ids_tableau_materials(text), ["tableau_one"]);
        let got = parse_tableau_materials(text).unwrap();
        assert_eq!(got[0].0, "tableau_one");
        assert_eq!(
            got[0].1,
            json!(["one", 0, "sample_mesh", 10, 20, 0, 0, 5, 6, {"list": [[1980, "tableau_one"]]}])
        );
    }

    #[test]
    fn animations_id_scan_does_not_overflow_on_huge_sequence_count() {
        // Regression: `nseq.max(0) * 10` overflowed i64 and panicked (debug) on
        // this corrupt header instead of ending the scan at the missing tokens.
        assert!(ids_animations("1\njump 0 0 9223372036854775807\n").is_empty());
    }

    #[test]
    fn scene_chest_negative_index_is_placeholder_not_first_troop() {
        // Regression: `idx.max(0)` clamped -1 to troop 0, so a corrupt chest
        // index silently named the first troop in the record.
        let text = "scenesfile version 1\n1\n\
            scn_alpha Alpha 0 none none 0.0 0.0 10.0 20.0 -5.0 0 0 1 -1 0\n";
        let mut m = TxtMod::default();
        m.set_ids("troops", vec!["trp_first".to_owned()]);
        let got = parse_scenes_with(text, &m).unwrap();
        assert_eq!(got[0].1[9], json!({"list": ["trp#-1"]}));
    }

    #[test]
    fn non_finite_floats_are_errors_not_null_fields() {
        // `inf` parses as f64; `num` alone would store it as JSON null.
        let err = parse_meshes("1\nmesh_x 0 res inf 0 0 0 0 0 0 0 0\n").unwrap_err();
        assert!(err.contains("meshes") && err.contains("mesh_x"), "{err}");
        let err = parse_animations("1\njump 0 0 1\n1.0 jump 22 46 2 0 inf 0.0 0.0 0.0\n")
            .unwrap_err();
        assert!(err.contains("animations"), "{err}");
    }

    #[test]
    fn malformed_inputs_error_with_table_and_record() {
        let err = parse_meshes("1\nmesh_x 0\n").unwrap_err();
        assert!(err.contains("meshes") && err.contains("mesh_x"), "{err}");
        let err = parse_scenes("nonsense\n").unwrap_err();
        assert!(err.contains("scenes"), "{err}");
        let err = parse_tableau_materials("1\ntab_x 0 sample 10 20\n").unwrap_err();
        assert!(err.contains("tableau_materials"), "{err}");
    }
}
