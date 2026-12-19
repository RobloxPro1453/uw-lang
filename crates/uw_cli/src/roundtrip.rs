//! `uw roundtrip`: every Native operation block -> UW text -> parse + check -> operations, compared
//! with the original. In memory; no kit, no Python.
//! Every record of a table that has a schema (`kit-meta/records/<table>.toml`) is printed and parsed
//! back the same way.
//!
//! The operations measure ([`measure_counted`]) compiles each printed block with the **core**
//! parser + lowering first (`uw_core::parse` + `uw_core::lower::lower`, G4/SAL-B15): raw-mode
//! lines go through the verbatim `ms { … }` hatch, structured text as the body of a probe `fn`.
//! A block the core reader refuses (older structured spellings the core has not been taught yet,
//! quoted operands `ms { … }` cannot take verbatim) falls back to the legacy block compiler
//! ([`compile`]) so the measured counts never drop for a reason outside this measure; the legacy
//! compiler stays the one the record/project dialect uses until that dialect moves (G3/G9).
//! [`compile_core`] succeeding is therefore never taken on faith where it matters: every block is
//! still compared operation-for-operation with the original by [`uw_decomp::roundtrip::run`].

use std::cell::Cell;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

use serde_json::Value as Json;
use uw_decomp::decompile::{decompile, Mode};
use uw_decomp::records::{
    ops_to_json, parse_with_blocks, print_with_blocks, raw_values, record_difference, record_id,
    roundtrip_table_with_blocks, Schema, TableReport,
};
use uw_decomp::roundtrip::{first_difference, run, Outcome, Report};
use uw_decomp::{Block, RawArg, RawOp};
use uw_diag::SourceFile;

/// Where the record schemas live unless `--schemas` says otherwise (this or a parent folder).
const SCHEMA_REL: &str = "kit-meta/records";

/// Decompiles, compiles back and compares every block of `atlas`.
#[cfg(test)]
pub fn measure(atlas: &uw_atlas::Atlas) -> Report {
    measure_counted(atlas).0
}

/// [`measure`] plus how many block attempts the core parser+lowering compiled (the rest the
/// legacy block compiler took). The count is the G4 evidence line: it can only grow as the core
/// learns the remaining structured spellings, and a block counted here still had to come back
/// operation-for-operation identical.
pub fn measure_counted(atlas: &uw_atlas::Atlas) -> (Report, usize) {
    let blocks = uw_decomp::extract::all(atlas);
    let core_ok = Cell::new(0usize);
    let report = run(&blocks, |ops, mode| decompile(atlas, ops, mode), |text| {
        compile_counted(atlas, &core_ok, text)
    });
    (report, core_ok.get())
}

/// The one compile route every measure shares: core parser+lowering first (counted), legacy
/// block compiler as the fallback when the core reader refuses the text.
fn compile_counted(atlas: &uw_atlas::Atlas, core_ok: &Cell<usize>, text: &str) -> Result<Vec<RawOp>, String> {
    match compile_core(atlas, text) {
        Ok(ops) => {
            core_ok.set(core_ok.get() + 1);
            Ok(ops)
        }
        Err(_) => compile(atlas, text),
    }
}

/// One `(label, ops)` pair from a compiled `.txt` folder as a roundtrip [`Block`]: the table is
/// the label's first segment (`scripts/game_start` -> `scripts`), the index the pair's position.
fn txt_block(index: usize, label: String, ops: Vec<RawOp>) -> Block {
    let table = label.split('/').next().filter(|s| !s.is_empty()).unwrap_or("txt").to_owned();
    Block { table, index, path: Vec::new(), label, ops }
}

/// [`measure_counted`] over a compiled mod folder's `.txt` tables instead of the atlas blocks:
/// every operation block is decompiled to UW text, compiled back and compared — the same proof
/// the Native measure gives, pointed at a real mod (the L&D rebuild test). Returns the report,
/// the core-compiled count and the folder files that could not be read (named, never silent).
pub fn measure_txt_counted(
    atlas: &uw_atlas::Atlas,
    folder: &Path,
) -> Result<(Report, usize, Vec<String>), String> {
    let (raw_blocks, skipped) = crate::view::txt_blocks(folder)?;
    let blocks: Vec<Block> = raw_blocks
        .into_iter()
        .enumerate()
        .map(|(i, (label, ops))| txt_block(i, label, ops))
        .collect();
    let core_ok = Cell::new(0usize);
    let report = run(&blocks, |ops, mode| decompile(atlas, ops, mode), |text| {
        compile_counted(atlas, &core_ok, text)
    });
    Ok((report, core_ok.get(), skipped))
}

/// The record values of a compiled `.txt` folder, the same assembly `uw decompile` prints:
/// the three record groups (each parses its files and sets the ids the next groups read), then
/// the operation tables' own record parsers. A group or file that fails to parse is named in
/// the returned list, never silent; a folder with no readable record file is an error.
fn txt_folder_records(
    folder: &Path,
) -> Result<(std::collections::BTreeMap<String, Vec<(String, Json)>>, Vec<String>), String> {
    use uw_decomp::txt::TxtMod;
    let mut m = TxtMod::load(folder)?;
    let mut skipped: Vec<String> = Vec::new();
    let mut records: std::collections::BTreeMap<String, Vec<(String, Json)>> = Default::default();
    let record_groups: &[fn(&mut TxtMod) -> Result<std::collections::BTreeMap<String, Vec<(String, Json)>>, String>] = &[
        uw_decomp::txt::records_a::parse_all,
        uw_decomp::txt::records_b::parse_all,
        uw_decomp::txt::records_c::parse_all,
    ];
    for parse_all in record_groups {
        match parse_all(&mut m) {
            Ok(map) => {
                for (table, table_records) in map {
                    records.entry(table).or_default().extend(table_records);
                }
            }
            Err(e) => skipped.push(e),
        }
    }
    let op_record_parsers: &[(&str, &str, fn(&str, &TxtMod) -> Result<Vec<(String, Json)>, String>)] = &[
        ("scripts.txt", "scripts", uw_decomp::txt::scripts::parse_script_records),
        ("menus.txt", "menus", uw_decomp::txt::menus::parse_menu_records),
        ("conversation.txt", "dialogs", uw_decomp::txt::menus::parse_dialog_records),
        ("simple_triggers.txt", "simple_triggers", uw_decomp::txt::triggers::parse_simple_trigger_records),
        ("triggers.txt", "triggers", uw_decomp::txt::triggers::parse_trigger_records),
        ("mission_templates.txt", "mission_templates", uw_decomp::txt::triggers::parse_mission_template_records),
        ("presentations.txt", "presentations", uw_decomp::txt::presentations::parse_presentation_records),
    ];
    for &(file, table, parse) in op_record_parsers {
        let text = match uw_decomp::txt::read_txt(&folder.join(file)) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                skipped.push(format!("{file}: {e}"));
                continue;
            }
        };
        match parse(&text, &m) {
            Ok(table_records) => records.entry(table.to_owned()).or_default().extend(table_records),
            Err(e) => skipped.push(format!("{file}: {e}")),
        }
    }
    if records.values().all(|v| v.is_empty()) {
        return Err(format!("{}: no record table parsed", folder.display()));
    }
    Ok((records, skipped))
}

/// The record half of [`measure_txt_counted`]: every record of the folder prints through its
/// schema (operation blocks as `ops { … }`, the paths taken from the atlas for ids the atlas
/// knows and found syntactically otherwise — the decompile assembly) and parses back; the
/// parsed value must be the folder's own value. Tables the folder does not carry are absent,
/// never counted as failures; tables without a schema are listed as such.
fn measure_txt_records(
    atlas: &uw_atlas::Atlas,
    folder: &Path,
    schemas: &[Schema],
) -> Result<(Records, Vec<String>), String> {
    let (folder_records, skipped) = txt_folder_records(folder)?;
    let schema_of = |table: &str| schemas.iter().find(|s| s.table == table);
    let atlas_blocks = uw_decomp::extract::all(atlas);
    let extract_paths = block_paths(&atlas_blocks);
    let mut records = Records::default();
    for (table, table_records) in &folder_records {
        let Some(schema) = schema_of(table) else {
            records.tables.insert(table.clone(), None);
            continue;
        };
        let mut report = TableReport {
            fields: schema.fields.len(),
            typed_fields: schema.fields.iter().filter(|f| f.ty != "raw").count(),
            ..TableReport::default()
        };
        let mut texts: Vec<String> = Vec::new();
        for (index, (id, value)) in table_records.iter().enumerate() {
            report.records += 1;
            let entry = uw_atlas::Entry {
                index,
                id: Some(id.clone()),
                name: None,
                dup: None,
                names: Default::default(),
                line: None,
                value: value.clone(),
            };
            let paths = match atlas.entry_by_id(id) {
                Some((found_table, found)) if found_table == table.as_str() => extract_paths
                    .get(&(table.as_str(), found.index))
                    .cloned()
                    .unwrap_or_default(),
                _ => crate::decompile::find_block_paths(atlas, value),
            };
            report.raw_rest += raw_values(atlas, schema, &entry, &paths);
            let text = print_with_blocks(atlas, schema, &entry, &paths, &mut |block| block_text(atlas, block));
            texts.push(text.clone());
            let mut compile_block = |text: &str| compile(atlas, text).map(|ops| ops_to_json(&ops));
            let fail = |report: &mut TableReport, message: String| {
                report.failed += 1;
                if report.first_failures.len() < 5 {
                    report.first_failures.push(message);
                }
            };
            // The printed header carries the bare id (the folder's token with the schema
            // prefix stripped, `str_hello` -> `hello`); the parse must name the same record.
            let label = record_id(schema, &entry);
            match parse_with_blocks(atlas, schema, &text, &mut compile_block) {
                Ok((got_id, got_value)) if got_id == label => match record_difference(value, &got_value, &paths) {
                    None => report.exact += 1,
                    Some(diff) => fail(&mut report, format!("{label}: print/parse changed the record value: {diff}")),
                },
                Ok((got_id, _)) => fail(&mut report, format!("{label}: print/parse read another record id ({got_id})")),
                Err(e) => fail(&mut report, format!("{label}: {e}")),
            }
        }
        if !texts.is_empty() {
            records.texts.insert(table.clone(), texts.join("\n"));
        }
        records.tables.insert(table.clone(), Some(report));
    }
    Ok((records, skipped))
}

/// The core vocabulary, built once: `CoreData::builtin` parses the embedded TOML/JSON tables, and
/// the measure compiles thousands of blocks.
pub(crate) fn core_data() -> Result<&'static uw_core::lower::CoreData, String> {
    static DATA: OnceLock<Result<uw_core::lower::CoreData, String>> = OnceLock::new();
    match DATA.get_or_init(|| uw_core::lower::CoreData::builtin().map_err(|e| e.to_string())) {
        Ok(data) => Ok(data),
        Err(e) => Err(e.clone()),
    }
}

/// One block as the core reads it: structured-looking `text` as the body of a probe `fn`
/// (structured core forms, then the hatch), raw-mode lines inside `ms { … }` after
/// [`ms_normalize`] (the verbatim hatch, so the operations come back as written).
/// `Err` is a one-line reason (first core error) — callers fall back to [`compile`].
pub fn compile_core(atlas: &uw_atlas::Atlas, text: &str) -> Result<Vec<RawOp>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let direct = format!("fn probe() {{\n{text}\n}}\n");
    let ms = ms_normalize(text).map(|t| format!("fn probe() {{\nms {{\n{t}\n}}\n}}\n"));
    let mut order: Vec<String> = Vec::with_capacity(2);
    if looks_structured(text) {
        order.push(direct);
        if let Some(ms) = ms {
            order.push(ms);
        }
    } else if let Some(ms) = ms {
        // Raw lines are the `ms { … }` hatch's verbatim territory; as plain core statements the
        // same lines could lower through expression machinery and come back different
        // operations, so the direct body is not tried for them.
        order.push(ms);
    }
    let mut last_err = String::from("no core wrapping tried");
    for wrapped in &order {
        match core_lower_wrapped(atlas, wrapped) {
            Ok(ops) => {
                // The contract (`compile_core_never_disagrees_with_the_legacy_compiler`): where
                // the legacy compiler takes the same text, the core answer must be the same
                // operations — a differing answer (the probe wrapper reads legacy-dialect
                // literals at core scale) declines here and the caller falls back to legacy,
                // never silently differs. Where legacy refuses, the core answer stands alone
                // (the measure still compares it against the original block itself).
                if let Ok(legacy) = compile(atlas, text) {
                    if legacy != ops {
                        last_err = "core lowering disagrees with the legacy compiler".to_owned();
                        continue;
                    }
                }
                return Ok(ops);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// True when a line of `text` opens a structured statement the direct core body understands
/// (`if`/`for`/`require`/`attempt`/`while`, an `else` arm): such text tries the plain `fn` body
/// before the raw hatch, which would refuse the braces.
fn looks_structured(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        ["if ", "for ", "while ", "require ", "attempt", "} else"].iter().any(|head| line.starts_with(head))
            || line == "else {"
    })
}

/// Parses one wrapped probe `fn` with the core reader, lowers it and hands back the probe
/// script's operations as [`RawOp`]s.
fn core_lower_wrapped(atlas: &uw_atlas::Atlas, wrapped: &str) -> Result<Vec<RawOp>, String> {
    let one_line = |message: String| message.lines().next().unwrap_or_default().to_string();
    let file = uw_core::parse("probe", "probe.uw", wrapped)
        .map_err(|es| es.first().map(|e| one_line(e.to_string())).unwrap_or_default())?;
    let lowered = uw_core::lower::lower(&[file], atlas, core_data()?)
        .map_err(|es| es.first().map(|e| one_line(e.to_string())).unwrap_or_default())?;
    let script = lowered
        .scripts
        .iter()
        .find(|(name, _)| name == "uw_probe_probe")
        .ok_or_else(|| {
            format!(
                "core lowering produced no probe script ({} scripts: {})",
                lowered.scripts.len(),
                lowered.scripts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")
            )
        })?;
    core_to_raw(atlas, &script.1)
}

/// Core operations back to codes and operands, the `uw_decomp::to_raw` twin for `uw_core::Op`:
/// the operation name plus its `neg` / `this_or_next` flag bits, an atlas constant as its integer
/// value, every other name (reference, `:local`, `$global`, `regN`/`sN`/`posN` by name) as the
/// string the atlas holds.
pub(crate) fn core_to_raw(atlas: &uw_atlas::Atlas, ops: &[uw_core::Op]) -> Result<Vec<RawOp>, String> {
    let flag = |name: &str, fallback: u64| atlas.op(name).map(|op| op.code).unwrap_or(fallback);
    let (neg_bit, next_bit) = (flag("neg", 1 << 31), flag("this_or_next", 1 << 30));
    ops.iter()
        .map(|op| {
            let mut code = atlas
                .op(&op.name)
                .map(|found| found.code)
                .ok_or_else(|| format!("unknown operation `{}`", op.name))?;
            if op.neg {
                code |= neg_bit;
            }
            if op.this_or_next {
                code |= next_bit;
            }
            let args = op
                .args
                .iter()
                .map(|arg| match arg {
                    uw_core::Arg::Int(n) => Ok(RawArg::Int(*n)),
                    uw_core::Arg::Local(s) | uw_core::Arg::Global(s) => Ok(RawArg::Str(s.clone())),
                    uw_core::Arg::Reg(n) => Ok(RawArg::Int(
                        atlas
                            .constant(&format!("reg{n}"))
                            .and_then(|c| c.value.as_i64())
                            .unwrap_or(i64::from(*n)),
                    )),
                    uw_core::Arg::Name(n) => Ok(match atlas.constant(n).and_then(|c| c.value.as_i64()) {
                        Some(value) => RawArg::Int(value),
                        None => RawArg::Str(n.clone()),
                    }),
                    uw_core::Arg::Text(s) => Ok(RawArg::Str(s.clone())),
                    // A carried script index is a lowering-only shape (no Native text
                    // form reaches the roundtrip corpora); its name is the honest text.
                    uw_core::Arg::ScriptIndex(s) => Ok(RawArg::Str(s.clone())),
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(RawOp { code, args })
        })
        .collect()
}

/// Raw-mode lines as `ms { … }` takes them verbatim, or `None` when a string literal has no
/// verbatim core spelling (the caller then declines the core path for this text):
///
/// - `"@text"` — the core adds the `@` itself, so the `@` is dropped (`"ready"` → `"@ready"`);
/// - `"$global"` / `":local"` in the bare-variable spelling — written bare, as `ms { … }`
///   classifies them itself;
/// - anything else quoted (a placeholder `"$g#883"`, a digit-first local, a plain text without
///   `@`, an empty text the kit's quick strings cannot hold) has no verbatim form: inside
///   `ms { … }` it would come back as a different text operand, so the core path is declined.
pub(crate) fn ms_normalize(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            out.push(c);
            continue;
        }
        let mut value = String::new();
        let mut closed = false;
        while let Some(escaped) = chars.next() {
            match escaped {
                '"' => {
                    closed = true;
                    break;
                }
                '\\' => match chars.next()? {
                    '"' => value.push('"'),
                    '\\' => value.push('\\'),
                    'n' => value.push('\n'),
                    _ => return None,
                },
                other => value.push(other),
            }
        }
        if !closed {
            return None;
        }
        if let Some(rest) = value.strip_prefix('@') {
            if rest.is_empty() {
                return None;
            }
            out.push_str(&quote_ms(rest));
        } else if is_var_text(&value) {
            out.push_str(&value);
        } else {
            return None;
        }
    }
    Some(out)
}

/// `[A-Za-z_][A-Za-z0-9_]*` behind a `$` or `:` sigil: the spelling both readers take bare.
fn is_var_text(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(['$', ':']) else { return false };
    let mut chars = rest.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `text` as a UW string literal: `\`, `"` and newline escaped (the decompiler's `quote`).
fn quote_ms(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// The record schemas: every `kit-meta/records/*.toml` of `dir`.
pub(crate) fn load_schemas(dir: &Path) -> Result<Vec<Schema>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    let mut schemas = Vec::new();
    for path in paths {
        schemas.push(Schema::from_path(&path)?);
    }
    Ok(schemas)
}

/// The schema folder of this or a parent folder, like the atlas and `kit-meta/aciklama`.
pub(crate) fn find_schemas() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().map(|dir| dir.join(SCHEMA_REL)).find(|path| path.is_dir())
}

/// The schema folder of `dir` or a parent folder, then of the current folder: `uw build <folder>`
/// runs outside the project too (T-092).
pub(crate) fn find_schemas_from(dir: &Path) -> Option<PathBuf> {
    let mut starts = vec![dir.to_path_buf()];
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts
        .iter()
        .flat_map(|start| start.ancestors().map(|dir| dir.join(SCHEMA_REL)).collect::<Vec<_>>())
        .find(|path| path.is_dir())
}

/// Every atlas table's record measure, and the record texts to write.
#[derive(Default)]
struct Records {
    /// Atlas table name -> its measure (`None`: no schema for that table), in table order.
    tables: std::collections::BTreeMap<String, Option<TableReport>>,
    /// Schema table name -> every record's text.
    texts: std::collections::BTreeMap<String, String>,
}

impl Records {
    /// How many records did not come back identical.
    fn failed(&self) -> usize {
        self.tables.values().flatten().map(|report| report.failed).sum()
    }

    /// Plain-text summary: `records N, exact N, failed N` per table with a schema, `no schema` for
    /// the rest, the total, then the first `max_failures` failures.
    fn summary(&self, max_failures: usize) -> String {
        let line = |name: &str, r: &TableReport| {
            format!("{name:<20} {:>6} records, exact {:>6}, failed {:>6}\n", r.records, r.exact, r.failed)
        };
        let mut total = TableReport::default();
        let mut out = String::from("\nrecords\n");
        for (name, report) in &self.tables {
            match report {
                Some(r) => {
                    total.records += r.records;
                    total.exact += r.exact;
                    total.failed += r.failed;
                    out.push_str(&line(name, r));
                    out.push_str(&format!(
                        "{name:<20} typed {}/{} fields, raw-rest {} values\n",
                        r.typed_fields, r.fields, r.raw_rest
                    ));
                }
                None => out.push_str(&format!("{name:<20} no schema\n")),
            }
        }
        out.push_str(&line("TOTAL", &total));
        let failures: Vec<(&str, &str)> = self
            .tables
            .iter()
            .filter_map(|(name, report)| report.as_ref().map(|r| (name.as_str(), r)))
            .flat_map(|(name, report)| report.first_failures.iter().map(move |m| (name, m.as_str())))
            .collect();
        if !failures.is_empty() {
            out.push_str(&format!(
                "\nfirst {} of {} record failures:\n",
                failures.len().min(max_failures),
                failures.len()
            ));
            for (table, message) in failures.into_iter().take(max_failures) {
                out.push_str(&format!("  {table}: {message}\n"));
            }
        }
        out
    }
}

/// The block paths of every record, keyed by `(table, entry index)`.
pub(crate) fn block_paths(blocks: &[Block]) -> std::collections::BTreeMap<(&str, usize), Vec<Vec<usize>>> {
    let mut paths: std::collections::BTreeMap<(&str, usize), Vec<Vec<usize>>> = Default::default();
    for block in blocks {
        paths.entry((block.table.as_str(), block.index)).or_default().push(block.path.clone());
    }
    paths
}

/// One operation block as readable UW text: structured when that compiles back identical, raw
/// otherwise, the same choice [`run`] makes.
pub(crate) fn block_text(atlas: &uw_atlas::Atlas, block: &Json) -> String {
    let ops = uw_decomp::parse_ops(block).unwrap_or_default();
    let structured = decompile(atlas, &ops, Mode::Structured);
    match compile(atlas, &structured) {
        Ok(got) if first_difference(&ops, &got).is_none() => structured,
        _ => decompile(atlas, &ops, Mode::Raw),
    }
}

/// Round-trips every record of `atlas` through `schemas` and collects the texts to write.
/// Operation blocks (`extract::all`) print as `ops { … }`.
fn measure_records(atlas: &uw_atlas::Atlas, schemas: &[Schema]) -> Records {
    let blocks = uw_decomp::extract::all(atlas);
    let paths = block_paths(&blocks);
    let mut records = Records::default();
    for schema in schemas {
        let entries = atlas.tables.get(&schema.table).map(|table| table.entries.as_slice()).unwrap_or(&[]);
        let text = entries
            .iter()
            .map(|entry| {
                let paths = paths.get(&(schema.table.as_str(), entry.index)).map(Vec::as_slice).unwrap_or(&[]);
                print_with_blocks(atlas, schema, entry, paths, &mut |block| block_text(atlas, block))
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !text.is_empty() {
            records.texts.insert(schema.table.clone(), text);
        }
        let mut compile_block = |text: &str| compile(atlas, text).map(|ops| ops_to_json(&ops));
        let report = roundtrip_table_with_blocks(
            atlas,
            schema,
            &blocks,
            &mut |block| block_text(atlas, block),
            &mut compile_block,
        );
        records.tables.insert(schema.table.clone(), Some(report));
    }
    for name in atlas.tables.keys() {
        records.tables.entry(name.clone()).or_insert(None);
    }
    records
}

/// UW block text -> operations, the way a mod's block is checked and lowered.
pub fn compile(atlas: &uw_atlas::Atlas, text: &str) -> Result<Vec<RawOp>, String> {
    compile_with(atlas, text, &[])
}

/// [`compile`] with the `fn`s of `sources` visible: a project's record block may call a word from
/// `lib/*.uw` or its own `fns/*.uw` (T-084). Without sources this is exactly [`compile`].
pub fn compile_with(
    atlas: &uw_atlas::Atlas,
    text: &str,
    sources: &[uw_check::Source],
) -> Result<Vec<RawOp>, String> {
    let file = SourceFile::new("block.uw", text);
    // Keep the first diagnostic's position: a project record needs it to point back into its file
    // (records::parse_with_blocks shifts it to the record, project::load to the file).
    let one_line = |d: &uw_diag::Diagnostic| {
        let (line, column) = file.line_col(d.span.start);
        format!("line {line}:{column}: error[{}]: {}", d.code, d.message)
    };
    let stmts = uw_syntax::parse_block(text).map_err(|d| one_line(&d))?;
    let ops = uw_check::check_block_with(atlas, &file, &stmts, sources)
        .map_err(|ds| ds.first().map(one_line).unwrap_or_default())?;
    uw_decomp::to_raw(atlas, &ops)
}

/// Writes one `<table>.uw` per table (every block under a `// label (outcome)` line) and
/// `failures.txt`, and `raw.txt` (each raw block's structured attempt and why it failed).
fn write_out(report: &Report, dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut per_table: std::collections::BTreeMap<&str, String> = Default::default();
    let mut failures = String::new();
    let mut raw = String::new();
    for r in &report.results {
        let tag = match &r.outcome {
            Outcome::Structured => "structured".to_string(),
            Outcome::Raw { structured_reason, structured_text } => {
                let _ = writeln!(raw, "{}: {structured_reason}\n{}\n", r.label, structured_text.trim_end());
                "raw".to_string()
            }
            Outcome::Failed { reason } => {
                let _ = writeln!(failures, "{}: {reason}\n{}\n", r.label, r.text);
                "FAILED".to_string()
            }
        };
        let out = per_table.entry(&r.table).or_default();
        let _ = writeln!(out, "// {} ({tag})\n{}\n", r.label, r.text.trim_end());
    }
    for (table, text) in per_table {
        std::fs::write(dir.join(format!("{table}.uw")), text)?;
    }
    std::fs::write(dir.join("failures.txt"), failures)?;
    std::fs::write(dir.join("raw.txt"), raw)?;
    std::fs::write(dir.join("summary.txt"), report.summary(usize::MAX))?;
    Ok(())
}

/// Writes every schema table's records, `<table>.uw` each, under `dir`.
fn write_records(records: &Records, dir: &Path) -> std::io::Result<()> {
    if records.texts.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    for (table, text) in &records.texts {
        std::fs::write(dir.join(format!("{table}.uw")), text)?;
    }
    Ok(())
}

/// `--names`: Native's own game names ([`uw_decomp::names::derive`]) so every block prints `praven`
/// instead of `p_town_6`. The round-trip has to survive that: the text must compile back to the same
/// operations. Returns how many names were installed.
fn install_derived_names(atlas: &mut uw_atlas::Atlas) -> usize {
    let names = uw_decomp::names::derive(atlas);
    atlas.set_game_names(&uw_decomp::names::pairs(&names));
    names.len()
}

pub fn cmd(args: &[String]) -> ExitCode {
    let mut atlas_path: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut schemas_dir: Option<PathBuf> = None;
    let mut txt_folder: Option<PathBuf> = None;
    let mut show = 20usize;
    let mut names = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--atlas" => match it.next() {
                Some(p) => atlas_path = Some(PathBuf::from(p)),
                None => return crate::fail("--atlas needs a path"),
            },
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return crate::fail("--out needs a folder"),
            },
            "--schemas" => match it.next() {
                Some(dir) => schemas_dir = Some(PathBuf::from(dir)),
                None => return crate::fail("--schemas needs a folder"),
            },
            // A compiled mod folder instead of the atlas blocks (the L&D rebuild test):
            // operation blocks and records both measured against the folder's own values.
            "--txt" => match it.next() {
                Some(dir) => txt_folder = Some(PathBuf::from(dir)),
                None => return crate::fail("--txt needs a compiled mod folder"),
            },
            "--failures" => match it.next().and_then(|n| n.parse().ok()) {
                Some(n) => show = n,
                None => return crate::fail("--failures needs a number"),
            },
            // P5b: measure with the game names (`praven`), not only the kit references (`p_town_6`).
            "--names" => names = true,
            other => return crate::fail(&format!("unknown argument `{other}`")),
        }
    }
    let Some(path) = atlas_path
        .or_else(|| std::env::var_os("UW_ATLAS").map(PathBuf::from))
        .or_else(crate::find_atlas)
    else {
        return crate::fail(&format!("no atlas found ({} in this or a parent folder)", crate::ATLAS_REL));
    };
    let mut atlas = match uw_atlas::Atlas::from_path(&path) {
        Ok(a) => a,
        Err(e) => return crate::fail(&format!("{}: {e}", path.display())),
    };
    if names {
        install_derived_names(&mut atlas);
    }
    if let Some(folder) = &txt_folder {
        let (report, core_ok, skipped) = match measure_txt_counted(&atlas, folder) {
            Ok(measured) => measured,
            Err(e) => return crate::fail(&e),
        };
        println!("source: compiled txt folder {}", folder.display());
        for file in &skipped {
            println!("skipped: {file}");
        }
        print!("{}", report.summary(show));
        println!("core-compiled {core_ok} block attempts (core parser+lower, legacy fallback)");
        let schemas = match find_schemas_from(folder).or_else(find_schemas) {
            Some(dir) => match load_schemas(&dir) {
                Ok(schemas) => schemas,
                Err(e) => return crate::fail(&e),
            },
            None => Vec::new(),
        };
        let dir = out.unwrap_or_else(|| folder.join("uw-roundtrip"));
        let records_failed = if schemas.is_empty() {
            println!("records: no schema folder found, records not measured");
            0
        } else {
            let (records, record_skipped) = match measure_txt_records(&atlas, folder, &schemas) {
                Ok(measured) => measured,
                Err(e) => return crate::fail(&e),
            };
            for file in &record_skipped {
                println!("records skipped: {file}");
            }
            print!("{}", records.summary(show));
            if let Err(e) = write_records(&records, &dir.join("records")) {
                return crate::fail(&format!("{}: {e}", dir.join("records").display()));
            }
            records.failed()
        };
        if let Err(e) = write_out(&report, &dir) {
            return crate::fail(&format!("{}: {e}", dir.display()));
        }
        println!("\ntext: {}", dir.display());
        return if report.total.failed == 0 && records_failed == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let schemas = match schemas_dir.or_else(find_schemas) {
        Some(dir) => match load_schemas(&dir) {
            Ok(schemas) => schemas,
            Err(e) => return crate::fail(&e),
        },
        // Without a schema folder no table has a schema: the records block lists them all so.
        None => Vec::new(),
    };
    let (report, core_ok) = measure_counted(&atlas);
    let records = measure_records(&atlas, &schemas);
    print!("{}", report.summary(show));
    println!("core-compiled {core_ok} block attempts (core parser+lower, legacy fallback)");
    print!("{}", records.summary(show));
    let dir = out.unwrap_or_else(|| {
        path.parent().and_then(Path::parent).unwrap_or(Path::new(".")).join("uw-native")
    });
    if let Err(e) = write_out(&report, &dir) {
        return crate::fail(&format!("{}: {e}", dir.display()));
    }
    if let Err(e) = write_records(&records, &dir.join("records")) {
        return crate::fail(&format!("{}: {e}", dir.join("records").display()));
    }
    println!("\ntext: {}", dir.display());
    if report.total.failed == 0 && records.failed() == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The golden tests' atlas: `p_town_6` is shown as "Praven", so `--names` derives `praven`.
    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

    #[test]
    fn the_names_option_measures_with_game_names() {
        let mut atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        // Four names: `praven` (Praven), `swadian_crossbowman` for the troop T-092 copies,
        // `king_harlaus` (King Harlaus) for the troop T-102's dialog talks to, and `iron_shield`
        // for T-114's condition-word example. T-119's faction adds `swadia` (Kingdom of Swadia).
        assert_eq!(install_derived_names(&mut atlas), 5);
        assert_eq!(atlas.reference_for("praven"), Some("p_town_6"));
        assert_eq!(atlas.reference_for("king_harlaus"), Some("trp_kingdom_1_lord"));
        assert_eq!(atlas.reference_for("iron_shield"), Some("itm_iron_shield"));
        assert_eq!(atlas.reference_for("swadia"), Some("fac_kingdom_1"));
        // The game name compiles like its kit reference and prints back as the game name.
        let text = "party_relocate_near_party(praven, p_main_party, 3)";
        let ops = compile(&atlas, text).expect("the game name is accepted");
        assert!(decompile(&atlas, &ops, Mode::Structured).contains("praven"));
        // And the whole measure still comes back identical with names installed.
        let report = measure(&atlas);
        assert_eq!(report.total.failed, 0);
    }

    #[test]
    fn txt_block_derives_its_table_from_the_label() {
        let block = txt_block(7, "mission_templates/town_center/trigger 0/condition".into(), Vec::new());
        assert_eq!(block.table, "mission_templates");
        assert_eq!(block.index, 7);
        assert_eq!(block.label, "mission_templates/town_center/trigger 0/condition");
        // A label without a table segment still lands in a named bucket, never empty.
        assert_eq!(txt_block(0, String::new(), Vec::new()).table, "txt");
    }

    #[test]
    fn measure_txt_refuses_a_folder_with_no_operation_table() {
        let atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        let dir = std::env::temp_dir().join(format!("uw-txt-measure-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let err = measure_txt_counted(&atlas, &dir).expect_err("an empty folder has no operation table");
        assert!(err.contains("no operation table parsed"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn measure_txt_records_round_trips_a_synthetic_strings_table() {
        let atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        let dir = std::env::temp_dir().join(format!("uw-txt-records-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        std::fs::write(
            dir.join("strings.txt"),
            "stringsfile version 1\n2\nstr_hello Hello_World\nstr_empty _\n",
        )
        .expect("synthetic strings table");
        let schemas = load_schemas(&find_schemas().expect("the repo schema folder is found"))
            .expect("repo schemas load");
        let (records, skipped) = measure_txt_records(&atlas, &dir, &schemas).expect("the folder measures");
        assert!(skipped.is_empty(), "nothing skipped: {skipped:?}");
        let report = records.tables.get("strings").expect("strings measured").as_ref().expect("strings has a schema");
        assert_eq!((report.records, report.exact, report.failed), (2, 2, 0), "{report:?}");
        assert_eq!(records.failed(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ms_normalize_rewrites_text_and_variable_literals() {
        // The core adds the quick-string `@` itself; a bare-variable spelling is written bare.
        assert_eq!(
            ms_normalize("display_message(\"@hi \\\"you\\\"\\nbye\")\neq(\"$g_x\", \":a\")"),
            Some("display_message(\"hi \\\"you\\\"\\nbye\")\neq($g_x, :a)".to_string())
        );
        // Everything outside string literals is untouched.
        assert_eq!(ms_normalize("neg|eq($g_x, -5)"), Some("neg|eq($g_x, -5)".to_string()));
    }

    #[test]
    fn ms_normalize_declines_what_ms_cannot_take_verbatim() {
        // A placeholder/digit-first local is no reader's variable spelling: quoted, `ms { … }`
        // would read it back as a `@text` operand, so the core path is declined for the block.
        assert_eq!(ms_normalize("eq(\"$g#883\", \":400_x\")"), None);
        // A plain text without `@` and an empty text have no verbatim core form either.
        assert_eq!(ms_normalize("display_message(\"plain words\")"), None);
        assert_eq!(ms_normalize("display_message(\"\")"), None);
        assert_eq!(ms_normalize("display_message(\"@\")"), None);
        // An unterminated literal and an escape the decompiler never writes decline too.
        assert_eq!(ms_normalize("display_message(\"@abc"), None);
        assert_eq!(ms_normalize("display_message(\"@a\\tb\")"), None);
    }

    #[test]
    fn compile_core_takes_raw_text_back_verbatim() {
        let atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        let eq = atlas.op("eq").expect("fixture eq").code;
        let display = atlas.op("display_message").expect("fixture display_message").code;
        let assign = atlas.op("assign").expect("fixture assign").code;
        let text = "neg|eq($g_x, 1)\ndisplay_message(\"@hi\")\nassign($g_x, 2)";
        let ops = compile_core(&atlas, text).expect("the core takes the raw text");
        assert_eq!(
            ops,
            vec![
                RawOp { code: (1 << 31) | eq, args: vec![RawArg::Str("$g_x".into()), RawArg::Int(1)] },
                RawOp { code: display, args: vec![RawArg::Str("@hi".into())] },
                RawOp { code: assign, args: vec![RawArg::Str("$g_x".into()), RawArg::Int(2)] },
            ]
        );
        // And it agrees with the legacy compiler wherever that one takes the same text.
        let plain = "display_message(\"@hi\")\nassign($g_x, 2)";
        assert_eq!(compile_core(&atlas, plain), compile(&atlas, plain));
    }

    /// Whenever the core accepts a structured text it must agree with the legacy compiler
    /// operation for operation; refusing (today: spellings the core has not been taught yet) is
    /// the only other allowed answer — the measure falls back then, never silently differs.
    #[test]
    fn compile_core_never_disagrees_with_the_legacy_compiler() {
        let atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        for text in [
            "change_screen_map()",
            "if $g_x == 1 {\n    change_screen_map()\n}",
            "require party_is_active(p_town_6)",
            // Bare literals in a legacy-dialect condition: the core probe must decline these
            // (it would read the literals at core scale), never return scaled operations.
            "require 1 == 0",
            "attempt {\n    assign($g_x, 1)\n} else attempt {\n    require party_is_active(p_town_6)\n}",
            "for :i in range(0, 3) {\n    change_screen_map()\n}",
        ] {
            if let Ok(ops) = compile_core(&atlas, text) {
                assert_eq!(ops, compile(&atlas, text).expect("the legacy compiler takes it too"), "{text}");
            }
        }
    }

    #[test]
    fn the_core_first_measure_still_round_trips_the_fixture() {
        let atlas = uw_atlas::Atlas::from_path(FIXTURE).expect("the golden atlas fixture loads");
        let (report, _core_ok) = measure_counted(&atlas);
        assert_eq!(report.total.failed, 0, "{}", report.summary(5));
    }
}
