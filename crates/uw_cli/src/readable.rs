//! Native's operation blocks as text you can read and change (`uw_core::native`), for `uw new <mod>` and
//! `uw build`, and the measure of how well that text carries them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};
use uw_core::native::{self, Arg, Native, Op};
use uw_decomp::records::{self, form, Schema};
use uw_decomp::{Block, RawArg, RawOp};

fn to_native(ops: &[RawOp]) -> Vec<Op> {
    let arg = |arg: &RawArg| match arg {
        RawArg::Int(n) => Arg::Int(*n),
        RawArg::Str(s) => Arg::Str(s.clone()),
    };
    ops.iter().map(|op| Op { code: op.code, args: op.args.iter().map(arg).collect() }).collect()
}

fn to_raw(ops: Vec<Op>) -> Vec<RawOp> {
    let arg = |arg| match arg {
        Arg::Int(n) => RawArg::Int(n),
        Arg::Str(s) => RawArg::Str(s),
    };
    ops.into_iter().map(|op| RawOp { code: op.code, args: op.args.into_iter().map(arg).collect() }).collect()
}

/// The writer and reader of this atlas, knowing what every Native script calls its parameters.
pub fn native(atlas: &Atlas) -> Option<Native<'_>> {
    let mut native = Native::new(atlas)?;
    for entry in atlas.tables.get("scripts").map(|table| table.entries.as_slice()).unwrap_or(&[]) {
        let body = entry.value.get(1).and_then(uw_decomp::parse_ops);
        if let (Some(name), Some(ops)) = (&entry.name, body) {
            let params = native::write::params(&native, &to_native(&ops));
            native.set_script(name, params);
        }
    }
    Some(native)
}

/// The block of `entry` at `path` as text; `None` when an operation in it is not the kit's.
pub fn write(native: &Native, entry: &Entry, path: &[usize], ops: &[RawOp], script: Option<&str>) -> Option<String> {
    let base: String = path.iter().map(|step| format!("{step}.")).collect();
    let name = |op: usize, arg: usize| {
        let at = format!("{base}{op}.{arg}");
        entry.names.get(&at).or_else(|| entry.names.get(&format!("{at}.0"))).map(String::as_str)
    };
    native::write::write(native, &to_native(ops), &name, script)
}

/// Block text back as operations.
pub fn read(native: &Native, text: &str, script: Option<&str>) -> Result<Vec<RawOp>, String> {
    native::read::read(native, text, script).map(to_raw).map_err(|e| e.to_string())
}

/// The script a block is the body of.
fn script_of<'e>(block: &Block, entry: &'e Entry) -> Option<&'e str> {
    (block.table == "scripts").then(|| entry.name.as_deref())?
}

/// Where the operation blocks of every record are.
type Paths = BTreeMap<(String, usize), Vec<Vec<usize>>>;

fn block_paths(atlas: &Atlas) -> Paths {
    let mut paths = Paths::new();
    for block in uw_decomp::extract::all(atlas) {
        paths.entry((block.table, block.index)).or_default().push(block.path);
    }
    paths
}

/// Two values of one record: the same game, whatever the code calls its locals.
fn same_record(want: &Json, got: &Json, path: &mut Vec<usize>, blocks: &[Vec<usize>]) -> bool {
    if blocks.iter().any(|block| block == path) {
        let (Some(want), Some(got)) = (uw_decomp::parse_ops(want), uw_decomp::parse_ops(got)) else { return false };
        return native::first_difference(&to_native(&want), &to_native(&got)).is_none();
    }
    let items = |value: &Json| match value {
        Json::Array(items) => Some((false, items.clone())),
        Json::Object(map) => map.get("list").and_then(Json::as_array).map(|items| (true, items.clone())),
        _ => None,
    };
    match (items(want), items(got)) {
        (Some((a, want)), Some((b, got))) => {
            a == b
                && want.len() == got.len()
                && want.iter().zip(&got).enumerate().all(|(n, (want, got))| {
                    path.push(n);
                    let same = same_record(want, got, path, blocks);
                    path.pop();
                    same
                })
        }
        // the kit writes `168` and `168.0` the same
        _ => want == got || want.is_number() && got.is_number() && want.as_f64() == got.as_f64() && want.as_f64().is_some_and(|n| n.abs() < 1e15),
    }
}

/// One record's code for the record printer.
struct Printer<'p, 'a> {
    native: &'p Native<'a>,
    entry: &'p Entry,
    script: Option<&'p str>,
}

impl form::Blocks for Printer<'_, '_> {
    fn text(&mut self, path: &[usize], block: &Json) -> String {
        uw_decomp::parse_ops(block).and_then(|ops| write(self.native, self.entry, path, &ops, self.script)).unwrap_or_default()
    }
    fn reads_as(&mut self, text: &str, block: &Json) -> bool {
        let Some(want) = uw_decomp::parse_ops(block) else { return false };
        read(self.native, text, self.script).is_ok_and(|got| native::first_difference(&to_native(&want), &to_native(&got)).is_none())
    }
}

/// Every Native record as text, by table and index. Each is read back and compared before it is handed out;
/// the error names the ones that did not come back the same.
pub fn export(atlas: &Atlas, schemas: &[Schema]) -> Result<HashMap<(String, usize), String>, String> {
    let project = Project::new(atlas, schemas)?;
    let records: Vec<(&Schema, &Entry)> = project
        .schemas
        .iter()
        .filter_map(|schema| Some((schema, atlas.tables.get(&schema.table)?)))
        .flat_map(|(schema, table)| table.entries.iter().map(move |entry| (schema, entry)))
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (next, project, records) = (&next, &project, &records);
    let parts: Vec<(HashMap<(String, usize), String>, Vec<String>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let (mut texts, mut lost) = (HashMap::new(), Vec::new());
                    loop {
                        let at = next.fetch_add(32, std::sync::atomic::Ordering::Relaxed);
                        let Some(part) = records.get(at..records.len().min(at + 32)).filter(|part| !part.is_empty()) else { break };
                        for (schema, entry) in part {
                            match project.print(schema, entry) {
                                Ok(text) => {
                                    texts.insert((schema.table.clone(), entry.index), text);
                                }
                                Err(message) => lost.push(format!("{} {}: {message}", schema.kind, records::record_id(schema, entry))),
                            }
                        }
                    }
                    (texts, lost)
                })
            })
            .collect();
        workers.into_iter().map(|worker| worker.join().expect("a writer thread panicked")).collect()
    });
    let (mut texts, mut lost) = (HashMap::new(), Vec::new());
    for (part, errors) in parts {
        texts.extend(part);
        lost.extend(errors);
    }
    if lost.is_empty() {
        return Ok(texts);
    }
    let shown: Vec<&str> = lost.iter().take(8).map(String::as_str).collect();
    Err(format!("{} records could not be written exactly; nothing was written:\n  {}", lost.len(), shown.join("\n  ")))
}

/// A project's records, read against Native.
pub struct Project<'a> {
    atlas: &'a Atlas,
    native: Native<'a>,
    /// the kit's schemas, with the types this text shows (`project_ty`)
    schemas: Vec<Schema>,
    paths: Paths,
    /// (table, record id) -> Native's records of that name
    entries: HashMap<(&'a str, String), Vec<&'a Entry>>,
}

impl<'a> Project<'a> {
    fn new(atlas: &'a Atlas, schemas: &[Schema]) -> Result<Project<'a>, String> {
        let native = native(atlas).ok_or("this atlas has no operations")?;
        let mut entries: HashMap<(&str, String), Vec<&Entry>> = HashMap::new();
        for schema in schemas {
            let Some((table, rows)) = atlas.tables.get_key_value(&schema.table) else { continue };
            for entry in &rows.entries {
                entries.entry((table.as_str(), record_key(schema, entry))).or_default().push(entry);
            }
        }
        let mut schemas = schemas.to_vec();
        for field in schemas.iter_mut().flat_map(|schema| &mut schema.fields) {
            if let Some(ty) = &field.project_ty {
                field.ty = ty.clone();
            }
        }
        Ok(Project { atlas, native, schemas, paths: block_paths(atlas), entries })
    }

    /// Reads what the project in `dir` adds (records, script parameters, constants) before any code is read,
    /// so a file may use what another one defines.
    pub fn open(dir: &Path, atlas: &'a Atlas, schemas: &[Schema]) -> Result<Project<'a>, Vec<String>> {
        let mut project = Project::new(atlas, schemas).map_err(|e| vec![e])?;
        let mut files = Vec::new();
        uw_files(dir, &mut files).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        let mut constants = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).map_err(|e| vec![format!("{}: {e}", file.display())])?;
            for (n, line) in text.lines().enumerate() {
                if let Some(rest) = line.strip_prefix("const ") {
                    constants.push((file, n + 1, rest.split("//").next().unwrap_or(rest).to_owned()));
                    continue;
                }
                let Some((kind, rest)) = line.split_once(' ') else { continue };
                let Some(schema) = schemas.iter().find(|schema| schema.kind == kind) else { continue };
                let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                if id.is_empty() {
                    continue;
                }
                if schema.table == "scripts" {
                    let params = rest[id.len()..].trim_start().strip_prefix('(').and_then(|rest| rest.split_once(')'));
                    let params = params.map(|(params, _)| params.split(',').map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect());
                    project.native.set_script(&id, params.unwrap_or_default());
                }
                if !project.entries.contains_key(&(schema.table.as_str(), id.clone()))
                    && let Some(tag) = atlas.tables.get(&schema.table).and_then(|table| table.ref_tag.as_deref())
                    // `party praven` is Native's `p_town_6` under its game name
                    && !atlas.reference_for(&id).is_some_and(|known| known.starts_with(&format!("{tag}_")))
                {
                    project.native.add_record(&format!("{tag}_{id}"));
                }
            }
        }
        for (file, line, text) in constants {
            let added = match text.split_once('=') {
                Some((name, value)) => project.native.add_constant(name.trim(), value.trim()),
                None => Err("write a constant as `const name = 5`".to_owned()),
            };
            if let Err(message) = added {
                errors.push(format!("{}: line {line}: {message}", file.display()));
            }
        }
        if errors.is_empty() { Ok(project) } else { Err(errors) }
    }

    fn blocks_of(&self, table: &str, index: usize) -> &[Vec<usize>] {
        self.paths.get(&(table.to_owned(), index)).map(Vec::as_slice).unwrap_or(&[])
    }

    /// One record's text as `(id, value)`. A record that says what Native's says is Native's, value for value.
    pub fn record(&self, schema: &Schema, text: &str) -> Result<(String, Json), String> {
        let schema = self.schemas.iter().find(|own| own.table == schema.table).unwrap_or(schema);
        let script = (schema.table == "scripts").then(|| {
            let id = text.trim_start().strip_prefix("script").unwrap_or("").trim_start();
            id.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>()
        });
        let mut compile = |text: &str| read(&self.native, text, script.as_deref()).map(|ops| records::ops_to_json(&ops));
        let (id, value) = records::parse_with_blocks(self.atlas, schema, text, &mut compile)?;
        let known = self.entries.get(&(schema.table.as_str(), id.clone()));
        let same = known.into_iter().flatten().find(|entry| {
            same_record(&entry.value, &value, &mut Vec::new(), self.blocks_of(&schema.table, entry.index))
        });
        Ok((id, same.map(|entry| entry.value.clone()).unwrap_or(value)))
    }

    /// One Native record as text that reads back as that record.
    fn print(&self, schema: &Schema, entry: &Entry) -> Result<String, String> {
        let script = (schema.table == "scripts").then_some(entry.name.as_deref()).flatten();
        let mut printer = Printer { native: &self.native, entry, script };
        let text = form::print(self.atlas, schema, entry, self.blocks_of(&schema.table, entry.index), &mut printer);
        match self.record(schema, &text) {
            Ok((_, value)) if value == entry.value => Ok(text),
            Ok((_, value)) => {
                let blocks = self.blocks_of(&schema.table, entry.index);
                Err(records::record_difference(&entry.value, &value, blocks).unwrap_or_else(|| "read back as another record".to_owned()))
            }
            Err(message) => Err(format!("{message}\n{}", text.lines().take(12).collect::<Vec<_>>().join("\n"))),
        }
    }
}

/// What a record is found by: its id, or for a talk line the two states it goes between.
fn record_key(schema: &Schema, entry: &Entry) -> String {
    if schema.table == "dialogs" {
        let at = |n: usize| entry.value.get("list").and_then(|list| list.get(n)).and_then(Json::as_str).unwrap_or("");
        return format!("dlga_{}:{}", at(1), at(4));
    }
    records::record_id(schema, entry)
}

fn uw_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            if !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.')) {
                uw_files(&path, out)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "uw") && path.file_name().is_none_or(|name| name != uw_decomp::names::FILE) {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

/// `uw view --measure [--out <file>]`: writes every Native block, counts what is still said in the kit's
/// own way, and keeps the text for reading.
pub fn measure(atlas: &Atlas, out: Option<&std::path::Path>) -> Result<(), String> {
    let started = std::time::Instant::now();
    let native = native(atlas).ok_or("this atlas has no operations")?;
    let blocks = uw_decomp::extract::all(atlas);
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
    let texts: Vec<Option<String>> = std::thread::scope(|scope| {
        let workers: Vec<_> = blocks
            .chunks(blocks.len().div_ceil(threads).max(1))
            .map(|part| {
                let native = &native;
                scope.spawn(move || {
                    part.iter()
                        .map(|block| {
                            let entry = &atlas.tables[&block.table].entries[block.index];
                            write(native, entry, &block.path, &block.ops, script_of(block, entry))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("a writer thread panicked")).collect()
    });
    let mut tables: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut raw: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    let (mut lines, mut raw_lines, mut unstructured) = (0usize, 0usize, 0usize);
    let mut all = String::new();
    for (block, text) in blocks.iter().zip(&texts) {
        let row = tables.entry(block.table.as_str()).or_default();
        row.1 += 1;
        let Some(text) = text else {
            all.push_str(&format!("// {}: NOT WRITTEN\n\n", block.label));
            continue;
        };
        row.0 += 1;
        all.push_str(&format!("// {}\n{text}\n", block.label));
        unstructured += usize::from(text.contains("try_begin()") || text.contains("try_end()"));
        for line in text.lines() {
            lines += 1;
            let mut kit_way = false;
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.').filter(|w| !w.contains('.')) {
                let called = line.contains(&format!("{word}("));
                if let (true, Some(op)) = (called, atlas.op(word)) {
                    let row = raw.entry(op.name.as_str()).or_insert((0, line.trim().to_owned()));
                    row.0 += 1;
                    kit_way = true;
                }
            }
            raw_lines += usize::from(kit_way);
        }
    }
    let written: usize = tables.values().map(|row| row.0).sum();
    println!("written and proven: {written}/{} blocks ({:.1} s)", blocks.len(), started.elapsed().as_secs_f64());
    for (table, (exact, all)) in tables.iter().filter(|(_, (exact, all))| exact != all) {
        println!("  {table:<20} {exact}/{all}");
    }
    println!("{lines} lines, {raw_lines} still call an operation by the kit's name; {unstructured} blocks without structure");
    let mut raw: Vec<_> = raw.into_iter().collect();
    raw.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (op, (n, example)) in raw.iter().take(60) {
        println!("{n:>5}  {op}   {example}");
    }
    if let Some(path) = out {
        std::fs::write(path, all).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
