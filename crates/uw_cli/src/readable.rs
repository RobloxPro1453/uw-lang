//! Native's operation blocks as text you can read and change (`uw_core::native`), for `uw new <mod>` and
//! `uw build`, and the measure of how well that text carries them.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};
use uw_core::native::tidy::{mentioned, replace as mentions, Exact, Known, Reg, Registers};
use uw_core::native::write::Together;
use uw_core::native::{self, Arg, Native, Op};
use uw_decomp::records::{self, form, Schema};
use uw_decomp::{Block, RawArg, RawOp};

pub(crate) fn to_native(ops: &[RawOp]) -> Vec<Op> {
    let arg = |arg: &RawArg| match arg {
        RawArg::Int(n) => Arg::Int(*n),
        RawArg::Str(s) => Arg::Str(s.clone()),
    };
    ops.iter().map(|op| Op { code: op.code, args: op.args.iter().map(arg).collect() }).collect()
}

/// A block as the atlas has it.
pub(crate) fn from_json(block: &Json) -> Option<Vec<Op>> {
    let arg = |arg: &Json| arg.as_i64().map(Arg::Int).or_else(|| arg.as_str().map(|text| Arg::Str(text.to_owned())));
    let op = |op: &Json| match op.as_array() {
        Some(parts) => Some(Op { code: parts.first()?.as_u64()?, args: parts[1..].iter().map(arg).collect::<Option<_>>()? }),
        None => Some(Op { code: op.as_u64()?, args: Vec::new() }),
    };
    block.get("list")?.as_array()?.iter().map(op).collect()
}

pub(crate) fn to_raw(ops: Vec<Op>) -> Vec<RawOp> {
    let arg = |arg| match arg {
        Arg::Int(n) => RawArg::Int(n),
        Arg::Str(s) => RawArg::Str(s),
    };
    ops.into_iter().map(|op| RawOp { code: op.code, args: op.args.into_iter().map(arg).collect() }).collect()
}

/// All the game's code: where each block is, and its operations (which `Block::ops` no longer has).
fn code_of(atlas: &Atlas) -> Vec<(Block, Vec<Op>)> {
    let arg = |arg| match arg {
        RawArg::Int(n) => Arg::Int(n),
        RawArg::Str(s) => Arg::Str(s),
    };
    let own = |ops: Vec<RawOp>| ops.into_iter().map(|op| Op { code: op.code, args: op.args.into_iter().map(arg).collect() }).collect();
    uw_decomp::extract::all(atlas).into_iter().map(|mut block| { let ops = own(std::mem::take(&mut block.ops)); (block, ops) }).collect()
}

/// The writer and reader of this atlas, knowing what every Native script calls its parameters.
pub fn native(atlas: &Atlas) -> Option<Native<'_>> {
    native_with(atlas, &code_of(atlas))
}

fn native_with<'a>(atlas: &'a Atlas, blocks: &[(Block, Vec<Op>)]) -> Option<Native<'a>> {
    let mut native = Native::new(atlas)?;
    native.set_flags(blocks.iter().map(|(_, ops)| ops.as_slice()));
    let scripts = blocks.iter().filter_map(|(block, ops)| Some((script_of(block, &atlas.tables[&block.table].entries[block.index])?.to_owned(), ops.clone())));
    native.set_stops(&scripts.collect::<Vec<_>>());
    for entry in atlas.tables.get("scripts").map(|table| table.entries.as_slice()).unwrap_or(&[]) {
        let body = entry.value.get(1).and_then(uw_decomp::parse_ops);
        if let (Some(name), Some(ops)) = (&entry.name, body) {
            let params = native::write::params(&native, &to_native(&ops));
            native.set_script(name, params);
        }
    }
    Some(native)
}

/// Gives the atlas UW's own names ([`native::speak`]).
pub fn speak(atlas: &mut Atlas) {
    let blocks: Vec<Vec<Op>> = code_of(atlas).into_iter().map(|(_, ops)| ops).collect();
    native::speak(atlas, &blocks);
}

/// The block of `entry` at `path` as text; `None` when an operation in it is not the kit's.
pub fn write(native: &Native, entry: &Entry, path: &[usize], ops: &[RawOp], script: Option<&str>) -> Option<String> {
    write_together(native, entry, path, &to_native(ops), script, &Together::default()).map(|(text, _)| text)
}

/// One statement of the kit's as text, whatever stands around it; `names` are the kit's words for its parts.
pub fn statement(native: &Native, value: &Json, names: &dyn Fn(usize) -> Option<String>) -> Option<String> {
    let ops = to_native(&uw_decomp::parse_ops(&serde_json::json!([value]))?);
    let names: Vec<Option<String>> = (0..ops.first()?.args.len() + 1).map(names).collect();
    native::write::write_together(native, &ops, &|_, arg| names.get(arg)?.as_deref(), None, &Together::default()).map(|(text, _)| text)
}

fn write_together(native: &Native, entry: &Entry, path: &[usize], ops: &[Op], script: Option<&str>, together: &Together) -> Option<(String, Exact)> {
    let base: String = path.iter().map(|step| format!("{step}.")).collect();
    let name = |op: usize, arg: usize| {
        let at = format!("{base}{op}.{arg}");
        entry.names.get(&at).or_else(|| entry.names.get(&format!("{at}.0"))).map(String::as_str)
    };
    native::write::write_together(native, ops, &name, script, together)
}

/// Block text back as operations.
fn read(native: &Native, text: &str, script: Option<&str>, exact: &Exact) -> Result<Vec<RawOp>, native::Error> {
    native::read::read_exact(native, text, script, exact).map(to_raw)
}

/// What the texts of a value fill in, its blocks left out.
fn shown(value: &Json, path: &mut Vec<usize>, blocks: &[Vec<usize>], out: &mut HashSet<Reg>) {
    if blocks.iter().any(|block| block == path) {
        return;
    }
    if let Json::String(text) = value {
        out.extend(mentioned(text));
    }
    let items = value.as_array().or_else(|| value.get("list").and_then(Json::as_array));
    for (n, item) in items.into_iter().flatten().enumerate() {
        path.push(n);
        shown(item, path, blocks, out);
        path.pop();
    }
}

fn at_path<'v>(value: &'v Json, path: &[usize]) -> Option<&'v Json> {
    path.iter().try_fold(value, |value, step| value.get(*step).or_else(|| value.get("list")?.get(*step)))
}

/// Where a menu's own block stands in its record.
const MENU_OPENS: [usize; 1] = [4];

/// The names of a menu's own text and its options' texts as the registers they stand for.
fn fill_menu(value: &mut Json, names: &HashMap<String, Reg>) {
    let fill = |value: Option<&mut Json>| {
        if let Some(Json::String(text)) = value {
            for (name, reg) in names {
                for end in ["}", "?"] {
                    *text = text.replace(&format!("{{{name}{end}"), &format!("{{{}{end}", native::tidy::written(*reg)));
                }
            }
        }
    };
    let Some(parts) = value.as_array_mut() else { return };
    fill(parts.get_mut(2));
    let options = parts.get_mut(5).and_then(|options| if options.is_array() { Some(options) } else { options.get_mut("list") }).and_then(Json::as_array_mut);
    for option in options.into_iter().flatten().filter_map(Json::as_array_mut) {
        fill(option.get_mut(2));
        fill(option.get_mut(4));
    }
}

/// The code of a menu's `on open { … }`, and the record without it.
fn opening(text: &str) -> Option<(&str, String)> {
    let head = text.lines().find(|line| line.trim_start().starts_with("on open"))?;
    let at = head.as_ptr() as usize - text.as_ptr() as usize;
    let from = at + text[at..].find('{')? + 1;
    let (mut depth, mut quoted, mut before) = (1usize, false, ' ');
    for (n, c) in text[from..].char_indices() {
        match c {
            '"' if before != '\\' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => depth -= 1,
            _ => {}
        }
        before = c;
        if depth == 0 {
            return Some((&text[from..from + n], format!("{}{}", &text[..at], &text[from + n..])));
        }
    }
    None
}

/// The script a block is the body of.
fn script_of<'e>(block: &Block, entry: &'e Entry) -> Option<&'e str> {
    (block.table == "scripts").then(|| entry.name.as_deref())?
}

/// Where the operation blocks of every record are.
type Paths = BTreeMap<(String, usize), Vec<Vec<usize>>>;

fn block_paths(blocks: &[(Block, Vec<Op>)]) -> Paths {
    let mut paths = Paths::new();
    for (block, _) in blocks {
        paths.entry((block.table.clone(), block.index)).or_default().push(block.path.clone());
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

/// What [`Reads`] is kept as.
const READS: &str = "reads.json";

/// Which registers the game's blocks and texts count on.
#[derive(serde::Serialize, serde::Deserialize)]
struct Reads {
    #[serde(serialize_with = "within", deserialize_with = "shared")]
    registers: std::sync::Arc<Registers>,
    /// what the talk lines of a state read: their conditions and what they say
    states: HashMap<String, HashSet<Reg>>,
}

fn within<S: serde::Serializer>(registers: &std::sync::Arc<Registers>, to: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&**registers, to)
}

fn shared<'de, D: serde::Deserializer<'de>>(from: D) -> Result<std::sync::Arc<Registers>, D::Error> {
    serde::Deserialize::deserialize(from).map(std::sync::Arc::new)
}

/// One record's code for the record printer.
struct Printer<'p, 'a> {
    native: &'p Native<'a>,
    entry: &'p Entry,
    table: &'p str,
    blocks: &'p [Vec<usize>],
    script: Option<&'p str>,
    /// `None`: every operation on a line of its own
    reads: Option<&'p Reads>,
    /// Native's operations for the lines that hold several
    exact: Exact,
    /// what a menu tells its options, by register
    shared: HashMap<Reg, String>,
}

impl Printer<'_, '_> {
    /// Names what a menu works out when it opens and its options read.
    fn share(&mut self) {
        let (Some(reads), "menus") = (self.reads, self.table) else { return };
        let Some(ops) = at_path(&self.entry.value, &MENU_OPENS).and_then(uw_decomp::parse_ops).map(|ops| to_native(&ops)) else { return };
        let locals: HashSet<String> = self
            .blocks
            .iter()
            .filter_map(|path| at_path(&self.entry.value, path).and_then(uw_decomp::parse_ops))
            .flat_map(|ops| to_native(&ops))
            .flat_map(|op| op.args)
            .filter_map(|arg| if let Arg::Str(text) = arg { text.strip_prefix(':').map(str::to_owned) } else { None })
            .flat_map(|name| [name.trim_end_matches("_no").trim_end_matches("_id").to_owned(), name])
            .collect();
        let outside = self.outside(reads, &MENU_OPENS, None);
        let base: String = MENU_OPENS.iter().map(|step| format!("{step}.")).collect();
        let names = |op: usize, arg: usize| self.entry.names.get(&format!("{base}{op}.{arg}")).map(String::as_str);
        self.shared = native::shape::kept_names(self.native, &ops, &names, &reads.registers, &outside, &locals);
        self.exact.names.extend(self.shared.iter().map(|(reg, name)| (name.clone(), *reg)));
        self.exact.kept.extend(self.shared.values().cloned());
    }

    /// What is read after the block at `path`, outside of it. `said` comes with the block itself.
    fn outside(&self, reads: &Reads, path: &[usize], said: Option<&str>) -> HashSet<Reg> {
        let mut out = HashSet::new();
        if let Some(script) = self.script {
            return reads.registers.after(script);
        }
        if self.table == "dialogs" && path == [5] {
            let to = at_path(&self.entry.value, &[4]).and_then(Json::as_str).unwrap_or("");
            return reads.states.get(to).cloned().unwrap_or_default();
        }
        for block in self.blocks.iter().filter(|block| *block != path) {
            if let Some(ops) = at_path(&self.entry.value, block).and_then(uw_decomp::parse_ops) {
                let ops = to_native(&ops);
                out.extend(reads.registers.reads_first(self.native, &ops));
            }
        }
        if self.table != "dialogs" || said.is_none() {
            let mut blocks = self.blocks.to_vec();
            if said.is_some() {
                // the menu's own text
                blocks.push(vec![2]);
            }
            shown(&self.entry.value, &mut Vec::new(), &blocks, &mut out);
        }
        out
    }

    fn written(&mut self, path: &[usize], ops: &[Op], said: Option<&str>) -> Option<String> {
        let mut together = Together::default();
        if let Some(reads) = self.reads {
            together.registers = Some(&reads.registers);
            together.outside = self.outside(reads, path, said);
            together.names = self.exact.names.clone();
            together.shared = self.shared.clone();
        }
        let (text, exact) = write_together(self.native, self.entry, path, ops, self.script, &together)?;
        self.exact.join(exact);
        Some(text)
    }

    /// The operation that stands for a text shown after a block.
    fn say(&self, text: &str) -> Option<Op> {
        Some(Op { code: self.native.atlas().op("display_message")?.code, args: vec![Arg::Str(format!("@{text}"))] })
    }
}

impl form::Blocks for Printer<'_, '_> {
    fn text(&mut self, path: &[usize], block: &Json, said: Option<&str>) -> (String, Option<String>) {
        let Some(ops) = uw_decomp::parse_ops(block) else { return (String::new(), None) };
        let ops = to_native(&ops);
        if let Some(said) = said.filter(|said| self.reads.is_some() && !ops.is_empty() && !mentioned(said).is_empty())
            && let Some(say) = self.say(said)
        {
            let all: Vec<Op> = ops.iter().cloned().chain([say]).collect();
            let text = self.written(path, &all, Some(said)).unwrap_or_default();
            let (code, last) = text.trim_end().rsplit_once('\n').unwrap_or(("", text.trim_end()));
            let literal = last.strip_prefix("message(").and_then(|rest| rest.strip_suffix(')'));
            if let Some(shown) = literal.and_then(native::syntax::unquote) {
                let code = if code.is_empty() { String::new() } else { format!("{code}\n") };
                return (code, Some(shown));
            }
        }
        (self.written(path, &ops, None).unwrap_or_default(), None)
    }
    fn bare(&self, text: &str) -> String {
        native::syntax::bare(text)
    }
    fn reads_as(&mut self, text: &str, block: &Json, said: Option<(&str, &str)>) -> bool {
        let Some(want) = uw_decomp::parse_ops(block) else { return false };
        let (mut want, mut text) = (to_native(&want), text.to_owned());
        if let Some((said, shown)) = said {
            want.extend(self.say(said));
            text = format!("{text}\n{}", form::said_line(shown));
        }
        let reads = |text: &str, exact: &Exact| read(self.native, text, self.script, exact).map(|got| to_native(&got)).ok();
        let same = |a: &[Op], b: Option<Vec<Op>>| b.is_some_and(|b| native::first_difference(a, &b).is_none());
        if same(&want, reads(&text, &self.exact)) {
            return true;
        }
        // its lines stand in another order than Native's: then it must say what the text it was made of says
        let lines = self.exact.lines_only();
        let Some(written) = self.exact.text_of(&want) else { return false };
        let as_written = reads(written, &lines).is_some_and(|ops| same(&ops, reads(&text, &lines)));
        if as_written {
            self.exact.set_block(&text, &want);
        }
        as_written
    }
}

const NOT_EXACT: &str = "// This text does not say all of it. Left as it is, it stays the mod's own; changed, it is only what stands here.";

/// Every Native record as text, by table and index. Each is read back and compared before it is handed out;
/// the error names the ones that did not come back the same.
///
/// With `spare`, for another mod than Native, those are handed out too, under a line that says so: a record nobody
/// changes is the mod's own whatever its text says. Their names are returned beside the texts.
pub fn export(atlas: &Atlas, schemas: &[Schema], spare: bool) -> Result<(HashMap<(String, usize), String>, Vec<String>), String> {
    export_some(atlas, schemas, spare, &|_, _| true)
}

/// [`export`] of the records `wanted` says yes to, by table and index.
pub fn export_some(atlas: &Atlas, schemas: &[Schema], spare: bool, wanted: &dyn Fn(&str, usize) -> bool) -> Result<(HashMap<(String, usize), String>, Vec<String>), String> {
    let project = Project::new(atlas, schemas)?;
    let records: Vec<(&Schema, &Entry)> = project
        .schemas
        .iter()
        .filter_map(|schema| Some((schema, atlas.tables.get(&schema.table)?)))
        .flat_map(|(schema, table)| table.entries.iter().map(move |entry| (schema, entry)))
        .filter(|(schema, entry)| wanted(&schema.table, entry.index))
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 8));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (next, project, records) = (&next, &project, &records);
    let parts: Vec<(HashMap<(String, usize), String>, Vec<((&Schema, &Entry), String)>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let (mut texts, mut lost) = (HashMap::new(), Vec::new());
                    loop {
                        let at = next.fetch_add(32, std::sync::atomic::Ordering::Relaxed);
                        let Some(part) = records.get(at..records.len().min(at + 32)).filter(|part| !part.is_empty()) else { break };
                        for (schema, entry) in part {
                            match project.print(schema, entry, true) {
                                Ok(text) => {
                                    texts.insert((schema.table.clone(), entry.index), text);
                                }
                                Err(message) => lost.push(((*schema, *entry), message)),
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
    // two lines of talk that differ only in their registers would read the same: those say their registers
    let mut read_alike: HashMap<(&str, String), Vec<(&Schema, &Entry)>> = HashMap::new();
    for (schema, entry) in records {
        if let Some(text) = texts.get(&(schema.table.clone(), entry.index)) {
            read_alike.entry((&schema.table, sum(text))).or_default().push((schema, entry));
        }
    }
    for group in read_alike.into_values().filter(|group| group.iter().any(|(_, entry)| entry.value != group[0].1.value)) {
        for (schema, entry) in group {
            match project.print(schema, entry, false) {
                Ok(text) => drop(texts.insert((schema.table.clone(), entry.index), text)),
                Err(message) => lost.push(((schema, entry), message)),
            }
        }
    }
    if spare {
        for ((schema, entry), _) in &lost {
            let (text, _) = project.print_with(schema, entry, false);
            texts.insert((schema.table.clone(), entry.index), format!("{NOT_EXACT}\n{text}"));
        }
    }
    let lost: Vec<String> =
        lost.into_iter().map(|((schema, entry), message)| format!("{} {}: {message}", schema.kind, records::record_id(schema, entry))).collect();
    if lost.is_empty() || spare {
        return Ok((texts, lost));
    }
    let shown: Vec<&str> = lost.iter().take(60).map(String::as_str).collect();
    Err(format!("{} records could not be written exactly; nothing was written:\n  {}", lost.len(), shown.join("\n  ")))
}

/// Where a project keeps the sums of Native's own records, so an untouched one need not be read again.
const SUMS: &str = ".uw/native.sums";

/// The sum of a record's text; its comments and empty lines do not count.
fn sum(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("//")).collect();
    crate::tr::sha256_hex(lines.join("\n").as_bytes())[..16].to_owned()
}

/// [`sum`] of a text that came through Pascal: how its lines are broken and spaced does not count either.
fn loose_sum(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut gap = false;
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '"';
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if c == '/' && chars.peek() == Some(&'/') {
            while chars.peek().is_some_and(|c| *c != '\n') {
                chars.next();
            }
            continue;
        }
        if matches!(c, ')' | ']' | '}') && out.ends_with(',') {
            out.pop();
        }
        if gap && word(c) && out.ends_with(word) {
            out.push(' ');
        }
        gap = false;
        out.push(c);
        if c == '"' {
            while let Some(c) = chars.next() {
                out.push(c);
                match c {
                    '\\' => out.extend(chars.next()),
                    '"' => break,
                    _ => {}
                }
            }
        }
    }
    crate::tr::sha256_hex(out.as_bytes())[..16].to_owned()
}

/// The sums of every record [`export`] wrote, a table a line, in Native's order. Each text was proven to be
/// its record before it was handed out, so a text with that sum is that record.
pub fn sums(atlas: &Atlas, texts: &HashMap<(String, usize), String>) -> String {
    let mut out = String::from("# Written by `uw new`: which records are still Native's, word for word. Deleting this only makes `uw build` slower.\n");
    for (table, rows) in &atlas.tables {
        let row: Vec<String> =
            rows.entries.iter().map(|entry| texts.get(&(table.clone(), entry.index)).map_or("-".to_owned(), |text| loose_sum(text))).collect();
        out.push_str(&format!("{table} {}\n", row.join(" ")));
    }
    out
}

pub fn write_sums(dir: &Path, text: &str) -> Result<(), String> {
    let path = dir.join(SUMS);
    let folder = path.parent().expect("the file is in a folder");
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// What a project adds to the game, see [`Project::added`].
pub type Added = (uw_core::native::Added, Vec<String>);

/// A project's records, read against Native.
pub struct Project<'a> {
    atlas: &'a Atlas,
    native: Native<'a>,
    /// the game without what the project adds and without what a modder is told, as `uw new` wrote it: its own code
    /// says things nobody should write
    bare: std::sync::OnceLock<Native<'a>>,
    /// the kit's schemas, with the types this text shows (`project_ty`)
    schemas: Vec<Schema>,
    /// the game's code
    blocks: Vec<(Block, Vec<Op>)>,
    paths: Paths,
    /// (table, record id) -> Native's records of that name
    entries: HashMap<(&'a str, String), Vec<&'a Entry>>,
    locals: std::sync::OnceLock<HashSet<String>>,
    /// (table, sum of the text) -> Native's record
    sums: HashMap<(&'a str, String), &'a Entry>,
    /// the sums are [`loose_sum`]s
    loose: bool,
    /// scripts whose parameters the project gave other names: a call may say them
    new_params: Vec<String>,
    fields: Vec<uw_decomp::fields::Kept>,
    reads: std::sync::OnceLock<Reads>,
    /// the code that is not Native's: its text -> the script it is of, and its operations
    changed: std::sync::Mutex<HashMap<String, (Option<String>, Vec<Op>)>>,
    /// which cards were made like which
    extended: uw_decomp::project::extend::Extended,
    /// what the engine punishes in the record read last, by its lines: `line 4: …`
    warned: std::sync::Mutex<Vec<String>>,
    /// the game's own operations that lack a value
    slips: std::sync::OnceLock<HashSet<Op>>,
    /// text of a block -> the registers its texts may not have
    avoid: std::sync::Mutex<HashMap<String, HashSet<Reg>>>,
    /// where to keep what the game's code reads, for the next time
    kept: Option<crate::kept::Place>,
}

impl<'a> Project<'a> {
    fn new(atlas: &'a Atlas, schemas: &[Schema]) -> Result<Project<'a>, String> {
        let blocks = code_of(atlas);
        let native = native_with(atlas, &blocks).ok_or("this atlas has no operations")?;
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
        Ok(Project { atlas, native, bare: Default::default(), schemas, paths: block_paths(&blocks), blocks, kept: None, entries, locals: Default::default(), sums: HashMap::new(), loose: false, new_params: Vec::new(), fields: Vec::new(), reads: Default::default(), changed: Default::default(), warned: Default::default(), slips: Default::default(), avoid: Default::default(), extended: Default::default() })
    }

    /// Reads what the project in `dir` adds (records, script parameters, constants) before any code is read,
    /// so a file may use what another one defines.
    pub fn open(dir: &Path, atlas: &'a Atlas, schemas: &[Schema]) -> Result<Project<'a>, Vec<String>> {
        let mut files = Vec::new();
        uw_files(dir, &mut files).map_err(|e| vec![e])?;
        let sources = uw_decomp::project::source::Sources::open(dir, &files, Some(atlas));
        uw_atlas::pace::mark("the project's files are plain text");
        let (project, errors) = Project::of(dir, atlas, schemas, &files, &sources).map_err(|e| vec![e])?;
        if errors.is_empty() { Ok(project) } else { Err(errors) }
    }

    /// The same from files that were read already, and what is wrong in them: an editor goes on with what can be read.
    pub fn of(dir: &Path, atlas: &'a Atlas, schemas: &[Schema], files: &[std::path::PathBuf], sources: &uw_decomp::project::source::Sources) -> Result<(Project<'a>, Vec<String>), String> {
        let mut project = Project::new(atlas, schemas)?;
        uw_atlas::pace::mark("Native's code is known");
        project.loose = uw_decomp::project::source::is_pascal(dir);
        for line in std::fs::read_to_string(dir.join(SUMS)).unwrap_or_default().lines() {
            let mut words = line.split(' ');
            let Some((table, rows)) = words.next().and_then(|table| atlas.tables.get_key_value(table)) else { continue };
            project.sums.extend(words.zip(&rows.entries).map(|(sum, entry)| ((table.as_str(), sum.to_owned()), entry)));
        }
        let mut errors = Vec::new();
        let mut constants = Vec::new();
        errors.extend(sources.also.iter().cloned());
        project.extended = sources.extended.clone();
        errors.extend(crate::extras::problems(dir, &sources.extras).into_iter().chain(crate::bring::problems(dir, &sources.extras, atlas).0).map(|error| project.extended.placed(error)));
        for file in files {
            let text = match sources.text(file) {
                Ok(text) => text,
                // the other files have theirs to say too
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            constants.extend(project.adds(schemas, text).into_iter().map(|(line, text)| (file, line, text)));
        }
        for (file, line, text) in constants {
            let twice = text.split('=').next().is_some_and(|name| sources.front.names.is_twice(name.trim()));
            if let Err(message) = project.add_constant(&text)
                && !twice
            {
                errors.push(format!("{}: line {line}: {message}", file.display()));
            }
        }
        project.native.be_strict(project.blocks.iter().map(|(_, ops)| ops.as_slice()));
        uw_atlas::pace::mark("what the project adds is known");
        // whatever else is wrong, a field that was told is known: the mistake shows once
        match crate::fields::give(dir, &mut project.native, sources, files) {
            Ok(fields) => project.fields = fields,
            Err(more) => errors.extend(more),
        }
        Ok((project, errors))
    }

    /// What a file in the plain text adds: its records and what its scripts take. The constants, each with its line, come
    /// when all files are known.
    pub fn adds(&mut self, schemas: &[Schema], text: &str) -> Vec<(usize, String)> {
        let atlas = self.atlas;
        let mut constants = Vec::new();
        for (n, line) in text.lines().enumerate() {
            if let Some(rest) = line.strip_prefix("const ") {
                constants.push((n + 1, rest.split("//").next().unwrap_or(rest).to_owned()));
                continue;
            }
            let Some((kind, rest)) = line.split_once(' ') else { continue };
            let kind = uw_decomp::project::kind_meant(kind);
            let Some(schema) = schemas.iter().find(|schema| schema.kind == kind) else { continue };
            let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if id.is_empty() {
                continue;
            }
            if schema.table == "scripts" {
                let params = rest[id.len()..].trim_start().strip_prefix('(').and_then(|rest| rest.split_once(')'));
                let params = params.map(|(params, _)| params.split(',').map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
                // a script that fetches them late, or in another order, says them here and is still Native's own
                let whole = || {
                    let lines: Vec<&str> = text.lines().skip(n).collect();
                    let end = lines.iter().position(|line| *line == "}").map_or(lines.len(), |end| end + 1);
                    let whole = format!("{} {}", schema.kind, &lines[..end].join("\n")[line.len() - rest.len()..]);
                    let sum = if self.loose { loose_sum(&whole) } else { sum(&whole) };
                    self.sums.contains_key(&(schema.table.as_str(), sum))
                };
                if self.native.script_params(&id).is_some_and(|known| *known != params) && !whole() {
                    self.new_params.push(format!("{id}("));
                }
                self.native.set_script(&id, params);
                let first = text.lines().skip(n + 1).map(str::trim).find(|line| !line.is_empty());
                let told = first.and_then(|line| line.strip_prefix("var ")).unwrap_or_default().split(',');
                let told: Vec<(String, String)> = told.filter_map(|one| one.split_once('=')).map(|(name, kind)| (name.trim().to_owned(), kind.trim().to_owned())).collect();
                self.native.set_script_kinds(&id, &told);
                let body = || text.lines().skip(n + 1).take_while(|line| *line != "}").map(str::trim);
                let given = body().skip_while(|line| line.starts_with("var ")).map_while(native::read::Given::of).collect();
                self.native.set_given(&id, given, body().any(|line| line.starts_with("return ") || line.starts_with("reg0 = ")));
            }
            if !self.entries.contains_key(&(schema.table.as_str(), id.clone()))
                && let Some(tag) = atlas.tables.get(&schema.table).and_then(|table| table.ref_tag.as_deref())
                // `party praven` is Native's `p_town_6` under its game name
                && !atlas.reference_for(&id).is_some_and(|known| known.starts_with(&format!("{tag}_")))
            {
                self.native.add_record(&format!("{tag}_{id}"));
            }
        }
        constants
    }

    /// `name = 5` of a constant.
    pub fn add_constant(&mut self, text: &str) -> Result<(), String> {
        match text.split_once('=') {
            Some((name, value)) => self.native.add_constant(name.trim(), value.trim()),
            None => Err("write a constant as `const name = 5`".to_owned()),
        }
    }

    /// What the project adds, to go back to: an editor's files say something else with each key.
    pub fn added(&self) -> Added {
        (self.native.added(), self.new_params.clone())
    }

    pub fn set_added(&mut self, (native, new_params): Added) {
        self.native.set_added(native);
        self.new_params = new_params;
    }

    /// Where to keep, from one time to the next, what is the same as long as the game is.
    pub fn keep_in(&mut self, place: Option<crate::kept::Place>) {
        self.kept = place;
    }

    /// Where the modder's own fields are kept, for `fields.lock`.
    pub fn fields(&self) -> &[uw_decomp::fields::Kept] {
        &self.fields
    }

    /// The mod's own variables, for `uw play`.
    pub fn vars(&self) -> Vec<(String, i64, bool)> {
        let one = self.native.own_lists().filter(|field| field.bounds.is_none());
        one.map(|field| (uw_core::pascal::names::as_said(&field.name).into(), field.slot, matches!(field.is, native::read::Is::Thing(_)))).collect()
    }

    fn blocks_of(&self, table: &str, index: usize) -> &[Vec<usize>] {
        self.paths.get(&(table.to_owned(), index)).map(Vec::as_slice).unwrap_or(&[])
    }

    /// `camp.uw: line 40: …`, on the line the modder wrote it.
    pub fn placed(&self, error: String) -> String {
        self.extended.placed(error)
    }

    pub fn native(&self) -> &Native<'a> {
        &self.native
    }

    /// For what an editor's open file adds before it is saved.
    pub fn native_mut(&mut self) -> &mut Native<'a> {
        &mut self.native
    }

    /// What is wrong with a record's text, for an editor: [`Project::record`] without its value.
    pub fn check(&self, schema: &Schema, text: &str) -> Result<(), String> {
        let schema = self.schemas.iter().find(|own| own.table == schema.table).unwrap_or(schema);
        if self.untouched(schema, text).is_some() {
            return Ok(());
        }
        self.record(schema, text).map(|_| ())
    }

    /// What the engine punishes in the record that was read last (`uw_core::native::traps`): `line 4: …`. Only what
    /// is the modder's own; Native's records and lines never say anything.
    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut *self.warned.lock().expect("no reader panicked"))
    }

    /// After every record was read: did a script get the register its caller still keeps a text in? Then the
    /// caller's texts go elsewhere when the records are read once more.
    pub fn texts_clash(&self) -> bool {
        let changed: Vec<(String, (Option<String>, Vec<Op>))> = std::mem::take(&mut *self.changed.lock().expect("no reader panicked")).into_iter().collect();
        // two blocks have to keep something for one to take the other's
        if changed.iter().filter(|(_, (_, ops))| native::tidy::keeps_registers(&self.native, ops)).count() < 2 {
            return false;
        }
        let scripts: HashSet<&str> = changed.iter().filter_map(|(_, (script, _))| script.as_deref()).collect();
        let mut blocks: Vec<Known> = changed
            .iter()
            .enumerate()
            .map(|(record, (_, (script, ops)))| Known { script: script.clone(), ops: ops.clone(), shown: HashSet::new(), record })
            .collect();
        // a changed script may be called through Native's own
        blocks.extend(self.blocks.iter().enumerate().filter_map(|(n, (block, ops))| {
            let entry = &self.atlas.tables[&block.table].entries[block.index];
            let script = script_of(block, entry).filter(|script| !scripts.contains(script))?;
            Some(Known { script: Some(script.to_owned()), ops: ops.clone(), shown: HashSet::new(), record: changed.len() + n })
        }));
        let registers = Registers::new(&self.native, &blocks);
        let mut avoid = self.avoid.lock().expect("no reader panicked");
        let found = native::tidy::clashes(&self.native, &blocks, &registers, &|n| n < changed.len());
        found.into_iter().fold(false, |more, (n, taken)| {
            let known = avoid.entry(changed[n].0.clone()).or_default();
            let had = known.len();
            known.extend(taken);
            more || known.len() > had
        })
    }

    /// Native's record, when the text is still that record's.
    fn untouched(&self, schema: &Schema, text: &str) -> Option<&'a Entry> {
        let sum = if self.loose { loose_sum(text) } else { sum(text) };
        let entry = self.sums.get(&(schema.table.as_str(), sum)).copied()?;
        (!self.new_params.iter().any(|call| text.contains(call.as_str()))).then_some(entry)
    }

    /// One record's text as `(id, value)`. A record that says what Native's says is Native's, value for value.
    pub fn record(&self, schema: &Schema, text: &str) -> Result<(String, Json), String> {
        self.take_warnings();
        let schema = self.schemas.iter().find(|own| own.table == schema.table).unwrap_or(schema);
        if let Some(entry) = self.untouched(schema, text) {
            return Ok((record_key(schema, entry), entry.value.clone()));
        }
        let known = self.known(schema, text);
        if known.is_empty() {
            return self.compile(schema, text, &Exact::default());
        }
        let is = |value: &Json, entry: &Entry| same_record(&entry.value, value, &mut Vec::new(), self.blocks_of(&schema.table, entry.index));
        // the lines that still stand as Native's keep Native's own operations
        let mut all = Exact::default();
        for entry in known {
            let (text_of, exact) = self.print_with(schema, entry, true);
            // read as Native's text breaks its lines: that is what `exact` knows
            if loose_sum(&text_of) == loose_sum(text) && self.compile(schema, &text_of, &exact).is_ok_and(|(_, value)| is(&value, entry)) {
                return Ok((record_key(schema, entry), entry.value.clone()));
            }
            all.join(exact);
        }
        let judged = Cell::new(false);
        let (id, value) = match self.compile_told(schema, text, &all, &judged) {
            Ok(got) => got,
            Err(message) if judged.get() => return Err(message),
            // the record as `uw new` wrote it before may say the registers
            Err(message) => self.compile(schema, text, &Exact::default()).map_err(|_| message)?,
        };
        Ok(match known.iter().find(|entry| is(&value, entry)) {
            Some(entry) => {
                self.take_warnings();
                (id, entry.value.clone())
            }
            None => (id, value),
        })
    }

    /// Native's records the text's first line names.
    fn known<'s>(&'s self, schema: &Schema, text: &str) -> &'s [&'a Entry] {
        let head = text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with("//")).unwrap_or("");
        let head = head.strip_prefix(&schema.kind).unwrap_or(head).trim_start();
        let word = |text: &str| text.trim_start().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
        let key = match head.split_once("->") {
            Some((from, to)) if schema.table == "dialogs" => format!("dlga_{}:{}", from.trim(), word(to)),
            _ => records::parsed_id(Some(self.atlas), schema, &word(head)),
        };
        let Some((table, _)) = self.atlas.tables.get_key_value(&schema.table) else { return &[] };
        let known = |key: String| self.entries.get(&(table.as_str(), key)).map(Vec::as_slice);
        // `presentation MyBattle like Battle`: it leans on the same things around it
        let first = || known(records::parsed_id(Some(self.atlas), schema, self.extended.first_like(&schema.kind, &word(head))?));
        known(key).or_else(first).unwrap_or(&[])
    }

    /// Is it a slip of the game's own code? Looked up only when a line lacks a value, which is rare.
    pub(crate) fn is_own_slip(&self, op: &Op) -> bool {
        let blocks = || uw_decomp::extract::all(self.atlas).into_iter().flat_map(|block| to_native(&block.ops));
        self.slips.get_or_init(|| uw_core::native::traps::own_slips(&self.native, blocks())).contains(&uw_core::native::traps::nameless(op))
    }

    fn compile(&self, schema: &Schema, text: &str, exact: &Exact) -> Result<(String, Json), String> {
        self.compile_told(schema, text, exact, &Cell::new(false))
    }

    /// `judged`: becomes true when it is refused for what a line gives the game ([`native::Error::judged`]).
    fn compile_told(&self, schema: &Schema, text: &str, exact: &Exact, judged: &Cell<bool>) -> Result<(String, Json), String> {
        let told = |error: native::Error| {
            judged.set(error.judged);
            error.to_string()
        };
        let mut own = None;
        let mut starts = None;
        if schema.table == "menus"
            && let Some((first, rest)) = opening(text)
        {
            let kept = native::read::kept(&self.native, first, &rest, &exact.names);
            if !kept.is_empty() {
                starts = Some((first, native::read::starts(&self.native, first, &kept)));
                own.insert(exact.clone()).names.extend(kept);
            }
        }
        let exact = own.as_ref().unwrap_or(exact);
        let script = (schema.table == "scripts").then(|| {
            let id = text.trim_start().strip_prefix("script").unwrap_or("").trim_start();
            id.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>()
        });
        // a menu's text and its options' are all on the screen at once: each keeps its values in places of its own
        let mut on_screen: HashSet<Reg> = HashSet::new();
        let is_menu = schema.table == "menus";
        let mut blocks: Vec<(String, Vec<Op>)> = Vec::new();
        let mut compile = |text: &str| {
            let avoid = self.avoid.lock().expect("no reader panicked").get(text).cloned();
            let shows = is_menu && text.contains("\nmessage(");
            let apart = (shows && !on_screen.is_empty()).then(|| on_screen.iter().copied().chain(avoid.iter().flatten().copied()).collect());
            let apart = apart.and_then(|taken| read(&self.native, text, script.as_deref(), &exact.avoiding(taken)).ok());
            let ops = match avoid {
                _ if apart.is_some() => apart.unwrap_or_default(),
                Some(avoid) => read(&self.native, text, script.as_deref(), &exact.avoiding(avoid))
                    .map_err(|e| if e.judged { told(e) } else { format!("{e} (a script called here keeps texts of its own)") })?,
                None => read(&self.native, text, script.as_deref(), exact).map_err(told)?,
            };
            if shows && let Some(RawOp { args, .. }) = ops.last() {
                on_screen.extend(args.iter().filter_map(|arg| if let RawArg::Str(text) = arg { Some(mentioned(text)) } else { None }).flatten());
            }
            let opens = starts.as_ref().filter(|(first, _)| text.strip_prefix(first).is_some_and(|rest| rest.is_empty() || rest.starts_with("\nmessage(")));
            let ops: Vec<RawOp> = opens.map(|(_, ops)| to_raw(ops.clone())).into_iter().flatten().chain(ops).collect();
            self.changed.lock().expect("no reader panicked").insert(text.to_owned(), (script.clone(), to_native(&ops)));
            blocks.push((text.to_owned(), to_native(&ops)));
            let slips = native::read::suspects(&self.native, text, script.as_deref(), exact);
            match slips.into_iter().find(|(name, _)| !self.native_locals().contains(name)) {
                Some((_, slip)) => Err(slip.to_string()),
                None => Ok(records::ops_to_json(&ops)),
            }
        };
        let ((id, mut value), unsaid) = records::parse_unfinished(self.atlas, schema, text, &mut compile)?;
        let warned = crate::traps::look(self, schema, text, script.as_deref(), exact, &value, &blocks)?;
        *self.warned.lock().expect("no reader panicked") = warned;
        if schema.table == "menus" {
            fill_menu(&mut value, &exact.names);
        }
        settle(&self.native, &mut value).map_err(|(inside, message)| {
            let line = text.lines().position(|line| line.contains(&format!("{{{inside}"))).map_or(1, |line| line + 1);
            format!("line {line}: {message}")
        })?;
        let mut own = Vec::new();
        form::own_refs(&value, &mut own);
        for (table, name) in own {
            let Some(rows) = self.atlas.tables.get(table) else { continue };
            if self.native.is_own(&format!("{}_{name}", rows.ref_tag.as_deref().unwrap_or(""))) {
                continue;
            }
            let known = |word: &str| self.atlas.reference_for(word).is_some_and(|known| known == name);
            let word = |line: &str| line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| word == name || known(word));
            let line = text.lines().position(word).map_or(1, |line| line + 1);
            // a thing there is, of another kind
            if let (Some((of, _)), Some(called)) = (self.atlas.resolve_ref(name), self.atlas.game_name(name)) {
                return Err(format!("line {line}: `{called}` is {}, and here belongs {}", uw_decomp::merge::a_kind(of), uw_decomp::merge::a_kind(table)));
            }
            let names = rows.entries.iter().filter_map(|entry| self.atlas.game_name(entry.id.as_deref()?).or(entry.name.as_deref()));
            let near: Vec<String> = uw_atlas::near::near(name, names).iter().map(|name| format!("`{name}`")).collect();
            let near = if near.is_empty() { String::new() } else { format!("; there is {}", near.join(", ")) };
            return Err(format!("line {line}: nothing in {table} is called `{name}`{near}"));
        }
        unsaid.map_or(Ok((id, value)), Err)
    }

    fn reads(&self) -> &Reads {
        self.reads.get_or_init(|| {
            uw_atlas::pace::mark("until a record of the game's was changed");
            if let Some(reads) = self.kept.as_ref().and_then(|place| place.last(READS)) {
                uw_atlas::pace::mark("what the game's code reads is as it was");
                return reads;
            }
            let mut texts: HashMap<&str, HashSet<Reg>> = HashMap::new();
            let lines = self.atlas.tables.get("dialogs").map(|table| table.entries.as_slice()).unwrap_or(&[]);
            let word = |entry: &'a Entry, n: usize| at_path(&entry.value, &[n]).and_then(Json::as_str).unwrap_or("");
            for entry in lines {
                texts.entry(word(entry, 1)).or_default().extend(mentioned(word(entry, 3)));
            }
            let mut records: HashMap<(&str, usize), usize> = HashMap::new();
            let known: Vec<Known> = self
                .blocks
                .iter()
                .map(|(block, ops)| {
                    let next = records.len();
                    let record = *records.entry((block.table.as_str(), block.index)).or_insert(next);
                    let entry = &self.atlas.tables[&block.table].entries[block.index];
                    let mut out = HashSet::new();
                    shown(&entry.value, &mut Vec::new(), self.blocks_of(&block.table, block.index), &mut out);
                    if block.table == "dialogs" {
                        out.extend(texts.get(word(entry, 4)).into_iter().flatten());
                    }
                    Known { script: script_of(block, entry).map(str::to_owned), ops: ops.clone(), shown: out, record }
                })
                .collect();
            uw_atlas::pace::mark("the game's code is at hand");
            let registers = Registers::new(&self.native, &known);
            uw_atlas::pace::mark("what the game's code reads is known");
            let mut states: HashMap<String, HashSet<Reg>> = HashMap::new();
            for entry in lines {
                let cond = at_path(&entry.value, &[2]).and_then(uw_decomp::parse_ops).unwrap_or_default();
                let mut ops = to_native(&cond);
                if let Some(op) = self.atlas.op("display_message") {
                    ops.push(Op { code: op.code, args: vec![Arg::Str(format!("@{}", word(entry, 3)))] });
                }
                states.entry(word(entry, 1).to_owned()).or_default().extend(registers.reads_first(&self.native, &ops));
            }
            let reads = Reads { registers: std::sync::Arc::new(registers), states };
            if let Some(place) = &self.kept {
                place.keep(READS, &reads);
            }
            reads
        })
    }

    /// Every name Native's own code has for a local. Some of them it sets and never reads, which is no slip.
    fn native_locals(&self) -> &HashSet<String> {
        self.locals.get_or_init(|| {
            let mut out = HashSet::new();
            for (_, ops) in &self.blocks {
                for arg in ops.iter().flat_map(|op| &op.args) {
                    if let Arg::Str(text) = arg
                        && let Some(name) = text.strip_prefix(':')
                    {
                        for short in [name.strip_suffix("_no"), name.strip_suffix("_id")].into_iter().flatten() {
                            out.insert(short.to_owned());
                        }
                        out.insert(format!("this_{name}"));
                        out.insert(name.to_owned());
                    }
                }
            }
            out
        })
    }

    fn bare(&self) -> &Native<'a> {
        if !self.native.is_strict() {
            return &self.native;
        }
        self.bare.get_or_init(|| native_with(self.atlas, &self.blocks).expect("the project has the game's operations"))
    }

    fn print_with(&self, schema: &Schema, entry: &Entry, together: bool) -> (String, Exact) {
        let script = (schema.table == "scripts").then_some(entry.name.as_deref()).flatten();
        let blocks = self.blocks_of(&schema.table, entry.index);
        let reads = together.then(|| self.reads());
        let mut printer = Printer { native: self.bare(), entry, table: &schema.table, blocks, script, reads, exact: Exact::default(), shared: HashMap::new() };
        printer.share();
        let shared = printer.shared.clone();
        let text = form::print(self.atlas, schema, entry, blocks, &mut printer);
        // the texts of a menu and its options say the names too
        let text = if shared.is_empty() { text } else { mentions(&text, |reg| shared.get(&reg).cloned()) };
        printer.exact.own = std::sync::Arc::new(text.lines().map(|line| line.trim().to_owned()).collect());
        printer.exact.registers = reads.map(|reads| reads.registers.clone());
        (text, printer.exact)
    }

    /// One Native record as text that reads back as that record.
    fn print(&self, schema: &Schema, entry: &Entry, together: bool) -> Result<String, String> {
        let (text, exact) = self.print_with(schema, entry, together);
        let blocks = self.blocks_of(&schema.table, entry.index);
        match self.compile(schema, &text, &exact) {
            Ok((id, value)) if id == record_key(schema, entry) && same_record(&entry.value, &value, &mut Vec::new(), blocks) => Ok(text),
            // what stands on one line with Native's operations may still not stand together
            _ if together => self.print(schema, entry, false),
            Ok((_, value)) => {
                Err(records::record_difference(&entry.value, &value, blocks).unwrap_or_else(|| "read back as another record".to_owned()))
            }
            Err(message) => Err(format!("{message}\n{}", text.lines().take(12).collect::<Vec<_>>().join("\n"))),
        }
    }
}

/// Every text of a record that no code runs before, with its constants as numbers ([`native::read::settle_text`]).
/// The ones that code shows have their values already.
fn settle(native: &Native, value: &mut Json) -> Result<(), (String, String)> {
    match value {
        Json::String(text) if text.contains('{') => {
            let new = native::read::settle_text(native, text)?;
            *text = new;
            Ok(())
        }
        Json::Array(items) => items.iter_mut().try_for_each(|item| settle(native, item)),
        Json::Object(map) => map.values_mut().try_for_each(|item| settle(native, item)),
        _ => Ok(()),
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

pub fn uw_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        // the listing knows already what is a folder; only a link has to be followed
        if entry.file_type().map_or_else(|_| path.is_dir(), |is| is.is_dir() || is.is_symlink() && path.is_dir()) {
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
