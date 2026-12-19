//! `uw decompile [folder] [--out <dir>] [--atlas <atlas.json>] [--core]`: a compiled `.txt` mod folder -> UW text project.
//! Reads the folder's `module_*.txt` files (no kit Python), writes `<folder>/uw/` with one
//! `<table>.uw` per operation table,
//! `records/<table>.uw` for schema tables, a comment-only
//! `main.uw` entry manifest (the mod-project shape), the GUI-ready `rawops.json` dump at the root, and `REPORT.txt` plus the
//! retire manifest inside a `.decompile/` subfolder (keeps the project root readable; UW Studio
//! and `uw build` read the old root locations as a fallback). With `--core` it also writes the
//! readable core-dialect view of every entry under `core/<table>/<entry>.uw` (the `uw view`
//! rendering — for reading; the verbatim raw text above stays the rebuildable form).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map as JsonMap, Value as Json};
use uw_decomp::decompile::{Mode, decompile};
use uw_decomp::records::print_with_blocks;
use uw_decomp::roundtrip::first_difference;
use uw_decomp::txt::{ParsedOps, TxtBlock, TxtMod};
use uw_decomp::{RawArg, RawOp};

/// Every `.txt` file a compiled Warband module folder is expected to ship (kit `process_*.py`
/// outputs, plus `variables.txt` / `quick_strings.txt` read by [`TxtMod::load`]).
const EXPECTED_FILES: &[&str] = &[
    "variables.txt",
    "quick_strings.txt",
    "strings.txt",
    "skills.txt",
    "factions.txt",
    "info_pages.txt",
    "map_icons.txt",
    "quests.txt",
    "music.txt",
    "skins.txt",
    "postfx.txt",
    "sounds.txt",
    "troops.txt",
    "parties.txt",
    "party_templates.txt",
    "scenes.txt",
    "scene_props.txt",
    "meshes.txt",
    "particle_systems.txt",
    "actions.txt",
    "tableau_materials.txt",
    "scripts.txt",
    "menus.txt",
    "conversation.txt",
    "simple_triggers.txt",
    "triggers.txt",
    "mission_templates.txt",
    "presentations.txt",
];

/// Ids as the kit writes them in table files vs as operands reference them: script headers are
/// bare (`game_start` vs `script_game_start`), menu files say `menu_x` where operands say
/// `mnu_x`, mission templates say `mst_x` where operands say `mt_x`. The decode lists must be
/// in operand form; record printers use the parsers' own record ids (unaffected).
/// Installs one *checked* id scan (`records_a`), or records why it was withheld. On
/// failure the table's ids stay absent — the same withholding an incomplete item-shard
/// set gets below — and the error names the file in the report's errors section, which
/// also makes the run exit `FAILURE`. That is this command's convention for every
/// per-file failure after validation (file reads, op parsers, record parsers, schemas
/// all `errors.push` and continue best-effort); an early hard fail here would instead
/// leave no `REPORT.txt` at all and, after the retire step, a destroyed previous
/// output. Installing an empty list instead (the old scan behaviour) was the silent
/// half: every operand of the malformed table mass-placeholdered with no cause named.
fn install_id_scan(
    m: &mut TxtMod,
    table: &str,
    scanned: Result<Vec<String>, String>,
    file: &str,
    errors: &mut Vec<String>,
) {
    match scanned {
        Ok(ids) => m.set_ids(table, operand_form(table, ids)),
        Err(e) => errors.push(format!("{file}: id scan failed: {e}")),
    }
}

fn operand_form(table: &str, ids: Vec<String>) -> Vec<String> {
    match table {
        "scripts" => ids.into_iter().map(|id| format!("script_{id}")).collect(),
        "menus" => ids
            .into_iter()
            .map(|id| match id.strip_prefix("menu_") {
                Some(rest) => format!("mnu_{rest}"),
                None => id,
            })
            .collect(),
        "mission_templates" => ids
            .into_iter()
            .map(|id| match id.strip_prefix("mst_") {
                Some(rest) => format!("mt_{rest}"),
                None => id,
            })
            .collect(),
        _ => ids,
    }
}

/// Parsed `uw decompile` arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    folder: PathBuf,
    out: Option<PathBuf>,
    atlas: Option<PathBuf>,
    /// `--core`: also write the readable core-dialect view per entry (`core/<table>/<entry>.uw`).
    core: bool,
}

/// `uw decompile [folder] [--out <dir>] [--atlas <atlas.json>]`; the folder defaults to `.`.
fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut folder: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut atlas: Option<PathBuf> = None;
    let mut core = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--core" => core = true,
            "--out" => match it.next() {
                Some(path) => out = Some(PathBuf::from(path)),
                None => return Err("--out needs a directory".to_string()),
            },
            "--atlas" => match it.next() {
                Some(path) => atlas = Some(PathBuf::from(path)),
                None => return Err("--atlas needs a path".to_string()),
            },
            _ if arg.starts_with('-') => return Err(format!("unknown argument `{arg}`")),
            _ if folder.is_some() => return Err(format!("unexpected argument `{arg}`")),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    Ok(Args {
        folder: folder.unwrap_or_else(|| PathBuf::from(".")),
        out,
        atlas,
        core,
    })
}

/// Whether two paths name the same place: canonical when both exist, otherwise a lexical
/// absolute-path comparison (`./mod`, `mod/` and `mod` are the same folder).
fn same_path(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
        return ca == cb;
    }
    normalized_absolute(a) == normalized_absolute(b)
}

/// `path` made absolute against the current folder and lexically normalised (`.` dropped,
/// `..` folded without touching the disk).
fn normalized_absolute(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for component in abs.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// How one block's text came out: structured (`if`/`for`/`=`) when that compiles back to the
/// identical operations, raw-only when only the raw spelling does, failed when neither does
/// (the raw text is still written, like `roundtrip::run`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Structured,
    Raw,
    Failed,
}

/// One operation block as UW text: structured when `roundtrip::compile` brings it back
/// identical to `ops`, raw otherwise (the same choice `roundtrip::block_text` makes, but on
/// raw operations directly).
fn choose_block_text(atlas: &uw_atlas::Atlas, ops: &[RawOp]) -> (String, Choice) {
    let structured = decompile(atlas, ops, Mode::Structured);
    match crate::roundtrip::compile(atlas, &structured) {
        Ok(got) if first_difference(ops, &got).is_none() => (structured, Choice::Structured),
        _ => {
            let raw = decompile(atlas, ops, Mode::Raw);
            match crate::roundtrip::compile(atlas, &raw) {
                Ok(got) if first_difference(ops, &got).is_none() => (raw, Choice::Raw),
                _ => (raw, Choice::Failed),
            }
        }
    }
}

/// The entry a block label belongs to (`scripts/game_start` -> `game_start`,
/// `menus/camp/resume_travelling/condition` -> `camp`,
/// `mission_templates/town_center/trigger 0/condition` -> `town_center`), sanitized
/// for use as a file name. A label without an entry segment (`scripts` alone) has
/// no per-entry file.
fn entry_of_label(label: &str) -> Option<String> {
    let entry = label.split('/').nth(1)?.trim();
    if entry.is_empty() {
        return None;
    }
    let sanitized: String = entry
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    (!sanitized.is_empty()).then_some(sanitized)
}

/// Per-table operation counts for `REPORT.txt` and the stdout summary.
#[derive(Debug, Default)]
struct TableStats {
    blocks: usize,
    ops: usize,
    structured: usize,
    raw: usize,
    failed: usize,
}

/// True when `value` reads as a non-empty operation block: [`uw_decomp::parse_ops`] accepts it
/// and every operation code is one the atlas knows (its flag bits ignored by
/// [`uw_atlas::Atlas::op_for_code`]). The code check keeps plain number lists (flags, skill
/// values) from being mistaken for blocks.
fn is_op_block(atlas: &uw_atlas::Atlas, value: &Json) -> bool {
    match uw_decomp::parse_ops(value) {
        Some(ops) => !ops.is_empty() && ops.iter().all(|op| atlas.op_for_code(op.code).is_some()),
        None => false,
    }
}

/// Walks `value` at `path`, recording the path itself when it is an operation block and
/// otherwise descending into list/tuple elements (`{"list": …}` wrappers are not counted, the
/// same walk `records::print_with_blocks` expects).
fn walk_value(
    atlas: &uw_atlas::Atlas,
    value: &Json,
    path: &mut Vec<usize>,
    out: &mut Vec<Vec<usize>>,
) {
    if is_op_block(atlas, value) {
        out.push(path.clone());
        return;
    }
    if let Some(items) = uw_decomp::items(value) {
        for (index, item) in items.iter().enumerate() {
            path.push(index);
            walk_value(atlas, item, path, out);
            path.pop();
        }
    }
}

/// Every operation-block path inside one record value, for
/// [`print_with_blocks`](uw_decomp::records::print_with_blocks). A scalar record value is
/// field 0, exactly as the record printer treats it.
pub(crate) fn find_block_paths(atlas: &uw_atlas::Atlas, value: &Json) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    match uw_decomp::items(value) {
        Some(items) => {
            for (index, item) in items.iter().enumerate() {
                path.push(index);
                walk_value(atlas, item, &mut path, &mut out);
                path.pop();
            }
        }
        None => {
            path.push(0);
            walk_value(atlas, value, &mut path, &mut out);
        }
    }
    out
}

/// Plans one output file: nothing touches the disk during emission. The whole run's files
/// are collected first, the previous run's output is retired only after every input was read
/// and parsed, the manifest (with content hashes) is written, and only then are the planned
/// files flushed — so a run that dies mid-parse leaves the previous output standing, and a
/// later run can retire exactly the files this tool generated (never user files it did not
/// write, and never a hand edit it cannot prove is its own).
fn plan_text(planned: &mut Vec<(PathBuf, String)>, path: &Path, text: &str) {
    planned.push((path.to_path_buf(), text.to_owned()));
}

/// FNV-1a 64-bit over `bytes`, as 16 hex digits: the manifest's change detector. Stable
/// across runs and toolchains by construction (not a security hash — it only has to notice
/// that a generated file was edited since).
fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The content hash of a file on disk, when it can be read.
fn file_fingerprint(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|bytes| fnv1a_hex(&bytes))
}

/// Reads the previous run's manifest from `out` (the `.decompile/` spot first, then the old
/// root spot): `(relative path, content hash)` per line, the hash `None` for old-format
/// manifests that recorded paths only. Unreadable or absent manifest = empty.
fn read_manifest(out: &Path) -> Vec<(String, Option<String>)> {
    let manifest = out.join(META_DIR).join(MANIFEST);
    let manifest = if manifest.is_file() { manifest } else { out.join(MANIFEST) };
    let Ok(text) = std::fs::read_to_string(&manifest) else { return Vec::new() };
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match line.split_once('\t') {
            Some((rel, hash)) => entries.push((rel.trim().to_owned(), Some(hash.trim().to_owned()))),
            None => entries.push((line.to_owned(), None)),
        }
    }
    entries
}

/// True when `s` is an unresolved operand placeholder (`$g#9`, `trp#9`, `@#4`, `tag26#3`):
/// one whitespace-free token ending in `#<digits>`. Quick-string texts that merely contain a
/// `#` (`@Candidate #1: …`, `@{!}Event #{reg5}…`) are real text, not placeholders.
fn is_placeholder(s: &str) -> bool {
    if s.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(pos) = s.rfind('#') else { return false };
    let (head, tail) = s.split_at(pos);
    !head.is_empty()
        && tail.len() > 1
        && tail[1..].bytes().all(|b| b.is_ascii_digit())
        && head
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '@' | ':' | '.'))
}

/// Placeholder strings nested anywhere in one record value (`$g#9`, `trp#0`, `tab#7`,
/// …): plain string fields (a scene's chest troop) and operands inside embedded
/// statement blocks alike (the `records_c::atlas_operand` outputs).
fn count_placeholder_strings(value: &Json) -> usize {
    match value {
        Json::String(s) => usize::from(is_placeholder(s)),
        Json::Array(items) => items.iter().map(count_placeholder_strings).sum(),
        Json::Object(map) => map.values().map(count_placeholder_strings).sum(),
        _ => 0,
    }
}

/// Placeholder strings in a record value *outside* its operation blocks. Used for the
/// operation tables' own records, whose embedded blocks are second copies of the
/// `TxtBlock`s the op count already covers (`parse_script_records` and friends rebuild
/// the same blocks as JSON) — counting them again would double every such placeholder.
fn count_placeholder_strings_outside_op_blocks(atlas: &uw_atlas::Atlas, value: &Json) -> usize {
    if is_op_block(atlas, value) {
        return 0;
    }
    match value {
        Json::String(s) => usize::from(is_placeholder(s)),
        Json::Array(items) => items
            .iter()
            .map(|item| count_placeholder_strings_outside_op_blocks(atlas, item))
            .sum(),
        Json::Object(map) => map
            .values()
            .map(|item| count_placeholder_strings_outside_op_blocks(atlas, item))
            .sum(),
        _ => 0,
    }
}

/// Placeholder occurrences in record *values* (W8-31 K1) — the half of the output the
/// operation-block count never saw: every non-operation table's records, embedded
/// statement blocks included, counted over the parsed values themselves (so schema-less
/// tables, which only reach `rawops.json`, count too). Operation tables contribute
/// only their non-block fields; their blocks are already in the op-block count.
fn count_record_placeholders(
    atlas: &uw_atlas::Atlas,
    records: &BTreeMap<String, Vec<(String, Json)>>,
    op_tables: &BTreeSet<String>,
) -> usize {
    let mut total = 0;
    for (table, table_records) in records {
        for (_, value) in table_records {
            total += if op_tables.contains(table) {
                count_placeholder_strings_outside_op_blocks(atlas, value)
            } else {
                count_placeholder_strings(value)
            };
        }
    }
    total
}

/// Name of the per-run manifest inside the output folder.
const MANIFEST: &str = ".uw-decompile-manifest.txt";

/// Subfolder holding the run's meta files (`REPORT.txt`, the retire manifest) so the project
/// root shows only `.uw` files and `rawops.json`. Dot folders are skipped by build discovery
/// (`uw_decomp::project::load::collect_uw_files`) and UW Studio reads the old root spots as a
/// fallback, so already-decompiled folders keep opening.
const META_DIR: &str = ".decompile";

/// Plain words for one Warband table, for the generated files' header comments. A table the
/// atlas knows but this map does not gets the generic line, never a guessed mechanic.
fn table_description(table: &str) -> &'static str {
    match table {
        "scripts" => "oyunun script'leri (betikleri)",
        "menus" => "oyun menüleri",
        "dialogs" => "NPC diyalogları",
        "simple_triggers" => "zaman tetikleyicileri",
        "triggers" => "olay tetikleyicileri",
        "mission_templates" => "savaş sahnesi şablonları",
        "presentations" => "ekran arayüzleri",
        "troops" => "askerler ve karakterler",
        "items" => "eşyalar",
        "parties" => "partiler (kafileler ve yerleşimler)",
        "party_templates" => "parti şablonları",
        "factions" => "krallıklar ve gruplar",
        "strings" => "oyun metinleri",
        "skills" => "yetenekler",
        "info_pages" => "bilgi sayfaları",
        "map_icons" => "harita simgeleri",
        "quests" => "görevler",
        "music" => "müzikler",
        "skins" => "tenler ve bedenler",
        "postfx_params" => "görüntü sonrası efekt ayarları",
        "sounds" => "sesler",
        "scenes" => "sahneler",
        "scene_props" => "sahne nesneleri",
        "meshes" => "modeller",
        "particle_systems" => "parçacık efektleri",
        "animations" => "animasyonlar",
        "tableau_materials" => "tablo kaplamaları",
        _ => "oyun tablosu",
    }
}

/// The header comment block every generated `.uw` file starts with: what the file is, where it
/// came from and how much is in it, in plain words. Comment lines only, so every parser skips
/// them. No line may contain a `/` after the `//`: UW Studio splits `// <kelime>` followed by a
/// slash into a section header, and a stray one here would swallow the first real block.
fn file_header(what: &str, source: &str, counts: &str) -> String {
    format!(
        "// {what}\n\
         // Kaynak dosya: {source}\n\
         // {counts}\n\
         // Bu dosya otomatik üretildi; el ile de düzenleyebilirsin.\n\
         \n"
    )
}

/// Retires the files a previous run into `out` generated (per its manifest), so reusing an
/// `--out` folder never leaves a stale table file from another mod behind — without ever
/// destroying a hand edit. A manifest entry whose recorded hash still matches the file on
/// disk is deleted (it is exactly what the tool wrote); an entry whose content changed (or an
/// old-format entry with no hash to prove) is renamed to `<file>.bak` instead of deleted and
/// reported in `backups` (the new run then rewrites the path when it regenerates the file).
/// Only
/// entries that stay inside `out` — lexically and after canonicalisation, so a junction
/// planted in `out` cannot point the retire outside it — are touched; anything else in the
/// folder is the user's.
/// Removes directories under `out` that the retire just emptied (an earlier run's
/// per-entry folders, say): `remove_dir` only succeeds on an empty directory, so a
/// folder holding anything user-owned is never touched.
fn prune_empty_dirs(out: &Path) {
    fn collect(dir: &Path, acc: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect(&path, acc);
                    acc.push(path);
                }
            }
        }
    }
    let mut dirs = Vec::new();
    collect(out, &mut dirs);
    for dir in dirs {
        let _ = std::fs::remove_dir(&dir);
    }
}

fn retire_previous(
    out: &Path,
    previous: &[(String, Option<String>)],
    errors: &mut Vec<String>,
    backups: &mut Vec<String>,
) {
    let Ok(out_canonical) = out.canonicalize() else { return };
    for (rel, recorded_hash) in previous {
        let rel_path = Path::new(rel);
        let escapes = rel_path.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)));
        if escapes {
            continue;
        }
        let target = out.join(rel_path);
        if !target.is_file() {
            continue;
        }
        // A symlink/junction inside `out` must not let the retire delete outside it.
        match target.canonicalize() {
            Ok(canonical) if !canonical.starts_with(&out_canonical) => continue,
            Ok(_) => {}
            Err(_) => continue,
        }
        let untouched = recorded_hash.as_deref() == file_fingerprint(&target).as_deref();
        if untouched {
            // Exactly what the previous run wrote: delete it (the flush rewrites the path
            // when this run generates it again, and an unregenerated stale file stays gone).
            if let Err(e) = std::fs::remove_file(&target) {
                errors.push(format!("{}: {e}", target.display()));
            }
            continue;
        }
        // The file carries an edit (or cannot be proven clean): keep it beside the original
        // name instead of deleting it; the flush then rewrites the path when regenerated.
        let mut backup = target.clone();
        let base_name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
        for attempt in 0..100u32 {
            let name = if attempt == 0 { format!("{base_name}.bak") } else { format!("{base_name}.bak{attempt}") };
            backup.set_file_name(name);
            if !backup.exists() {
                break;
            }
        }
        match std::fs::rename(&target, &backup) {
            Ok(()) => backups.push(backup.display().to_string()),
            Err(e) => errors.push(format!("{}: {e}", target.display())),
        }
    }
}

/// The `rawops.json` document: folder, variables, quick strings, per-table id lists, every
/// operation block as `{code, name, args}` and every record as `{id, value}`.
fn build_rawops(
    atlas: &uw_atlas::Atlas,
    m: &TxtMod,
    blocks: &[TxtBlock],
    parsed_tables: &BTreeSet<String>,
    records: &BTreeMap<String, Vec<(String, Json)>>,
) -> Json {
    let mut grouped: BTreeMap<String, Vec<&TxtBlock>> = BTreeMap::new();
    for table in parsed_tables {
        grouped.entry(table.clone()).or_default();
    }
    for block in blocks {
        grouped.entry(block.table.clone()).or_default().push(block);
    }
    let mut tables = JsonMap::new();
    for (table, table_blocks) in grouped {
        let mut block_arr = Vec::new();
        for block in table_blocks {
            let ops: Vec<Json> = block
                .ops
                .iter()
                .map(|op| {
                    let name = atlas
                        .op_for_code(op.code)
                        .map(|named| named.name.clone())
                        .unwrap_or_else(|| format!("unknown_op_{}", op.code));
                    let args: Vec<Json> = op
                        .args
                        .iter()
                        .map(|arg| match arg {
                            RawArg::Int(n) => Json::from(*n),
                            RawArg::Str(s) => Json::String(s.clone()),
                        })
                        .collect();
                    let mut obj = JsonMap::new();
                    obj.insert("code".to_string(), Json::from(op.code));
                    obj.insert("name".to_string(), Json::String(name));
                    obj.insert("args".to_string(), Json::Array(args));
                    Json::Object(obj)
                })
                .collect();
            let mut obj = JsonMap::new();
            obj.insert("id".to_string(), Json::String(block.id.clone()));
            obj.insert("label".to_string(), Json::String(block.label.clone()));
            obj.insert("ops".to_string(), Json::Array(ops));
            block_arr.push(Json::Object(obj));
        }
        let mut table_obj = JsonMap::new();
        table_obj.insert("blocks".to_string(), Json::Array(block_arr));
        tables.insert(table, Json::Object(table_obj));
    }
    let mut ids = JsonMap::new();
    for (table, table_ids) in &m.ids {
        ids.insert(
            table.clone(),
            Json::Array(
                table_ids
                    .iter()
                    .map(|id| Json::String(id.clone()))
                    .collect(),
            ),
        );
    }
    let mut records_obj = JsonMap::new();
    for (table, table_records) in records {
        let arr: Vec<Json> = table_records
            .iter()
            .map(|(id, value)| {
                let mut obj = JsonMap::new();
                obj.insert("id".to_string(), Json::String(id.clone()));
                obj.insert("value".to_string(), value.clone());
                Json::Object(obj)
            })
            .collect();
        records_obj.insert(table.clone(), Json::Array(arr));
    }
    let mut root = JsonMap::new();
    // Format version: consumers (UW Studio) reject newer majors instead of misreading silently.
    root.insert("format".to_string(), Json::String("uw-rawops/1".to_string()));
    root.insert(
        "folder".to_string(),
        Json::String(m.folder.display().to_string()),
    );
    root.insert(
        "variables".to_string(),
        Json::Array(
            m.variables
                .iter()
                .map(|v| Json::String(v.clone()))
                .collect(),
        ),
    );
    root.insert(
        "quick_strings".to_string(),
        Json::Array(
            m.quick_strings
                .iter()
                .map(|s| Json::String(s.clone()))
                .collect(),
        ),
    );
    root.insert("ids".to_string(), Json::Object(ids));
    root.insert("tables".to_string(), Json::Object(tables));
    root.insert("records".to_string(), Json::Object(records_obj));
    Json::Object(root)
}

pub fn cmd(args: &[String]) -> ExitCode {
    let opts = match parse_args(args) {
        Ok(opts) => opts,
        Err(message) => return crate::fail(&message),
    };
    let folder = opts.folder.clone();
    if !folder.is_dir() {
        return crate::fail(&format!(
            "{}: not a folder (uw decompile reads a compiled mod folder's module_*.txt files)",
            folder.display()
        ));
    }
    let out = opts.out.clone().unwrap_or_else(|| folder.join("uw"));
    if same_path(&out, &folder) {
        return crate::fail(&format!(
            "output folder {} is the mod folder itself; pick another --out (the default is <folder>/uw)",
            out.display()
        ));
    }
    // Decompile printing needs the kit's operation names, so a missing atlas is fatal here
    // (the same lookup `roundtrip::cmd` uses). The output folder is only created (and a
    // previous run's output only retired) after every input has been validated, so a failed
    // run leaves neither a stray empty folder nor a destroyed previous output behind.
    let atlas_path = match crate::atlas_path(opts.atlas.clone()) {
        Ok(path) => path,
        Err(message) => {
            return crate::fail(&format!(
                "uw decompile needs the atlas to print operation names: {message}"
            ));
        }
    };
    let atlas = match uw_atlas::Atlas::from_path(&atlas_path) {
        Ok(atlas) => atlas,
        Err(e) => return crate::fail(&format!("{}: {e}", atlas_path.display())),
    };
    let mut m = match TxtMod::load(&folder) {
        Ok(m) => m,
        Err(e) => return crate::fail(&e),
    };
    let mut errors: Vec<String> = Vec::new();
    // Unreadable name lists surface here instead of silently degrading every operand to a
    // placeholder (the report still counts any placeholders that remain).
    errors.extend(m.read_errors.iter().cloned());

    // Read every input BEFORE the output folder is created or a previous run is retired: a
    // failed run leaves the previous output standing (the comment above the atlas load says
    // so, and now the code does it too).
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    let mut missing: Vec<String> = Vec::new();
    for name in EXPECTED_FILES {
        match uw_decomp::txt::read_txt(&folder.join(name)) {
            Ok(text) => {
                texts.insert(name, text);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => missing.push(name.to_string()),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    // A folder with no module texts at all is not a compiled mod folder: fail instead of
    // writing a valid-looking empty project (item shards count as inputs too).
    let has_item_shards = std::fs::read_dir(&folder).map_or(false, |entries| {
        entries.filter_map(|e| e.ok()).any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("item_kinds")
                .and_then(|r| r.strip_suffix(".txt"))
                .is_some_and(|n| n.parse::<u64>().is_ok())
        })
    });
    if texts.is_empty() && !has_item_shards {
        return crate::fail(&format!(
            "{}: no module_*.txt input files found; nothing to decompile (is this a compiled mod folder?)",
            folder.display()
        ));
    }
    let previous_manifest = read_manifest(&out);
    let mut planned: Vec<(PathBuf, String)> = Vec::new();
    let mut backups: Vec<String> = Vec::new();

    // Id scans first: tagged operands in operation blocks resolve through these lists
    // (`decode::TAG_TABLES` keys), so they must be in place before any block is parsed.
    // The `records_a` scans are checked (W8-31 K2): a present-but-malformed file
    // names itself in the report instead of installing an empty id list. The remaining
    // groups keep their best-effort scans (their record parsers fail loudly below).
    let checked_id_scans: &[(&str, &str, fn(&str) -> Result<Vec<String>, String>)] = &[
        (
            "strings.txt",
            "strings",
            uw_decomp::txt::records_a::ids_strings,
        ),
        (
            "skills.txt",
            "skills",
            uw_decomp::txt::records_a::ids_skills,
        ),
        (
            "factions.txt",
            "factions",
            uw_decomp::txt::records_a::ids_factions,
        ),
        (
            "info_pages.txt",
            "info_pages",
            uw_decomp::txt::records_a::ids_info_pages,
        ),
        (
            "map_icons.txt",
            "map_icons",
            uw_decomp::txt::records_a::ids_map_icons,
        ),
        (
            "quests.txt",
            "quests",
            uw_decomp::txt::records_a::ids_quests,
        ),
        ("music.txt", "music", uw_decomp::txt::records_a::ids_music),
        ("skins.txt", "skins", uw_decomp::txt::records_a::ids_skins),
        (
            "postfx.txt",
            "postfx_params",
            uw_decomp::txt::records_a::ids_postfx_params,
        ),
        (
            "sounds.txt",
            "sounds",
            uw_decomp::txt::records_a::ids_sounds,
        ),
    ];
    for &(file, table, scan) in checked_id_scans {
        if let Some(text) = texts.get(file) {
            install_id_scan(&mut m, table, scan(text), file, &mut errors);
        }
    }
    let id_scans: &[(&str, &str, fn(&str) -> Vec<String>)] = &[
        (
            "troops.txt",
            "troops",
            uw_decomp::txt::records_b::ids_troops,
        ),
        // items live in item_kinds<N>.txt files (discovered below, not one fixed name)
        (
            "parties.txt",
            "parties",
            uw_decomp::txt::records_b::ids_parties,
        ),
        (
            "party_templates.txt",
            "party_templates",
            uw_decomp::txt::records_b::ids_party_templates,
        ),
        (
            "scenes.txt",
            "scenes",
            uw_decomp::txt::records_c::ids_scenes,
        ),
        (
            "scene_props.txt",
            "scene_props",
            uw_decomp::txt::records_c::ids_scene_props,
        ),
        (
            "meshes.txt",
            "meshes",
            uw_decomp::txt::records_c::ids_meshes,
        ),
        (
            "particle_systems.txt",
            "particle_systems",
            uw_decomp::txt::records_c::ids_particle_systems,
        ),
        (
            "actions.txt",
            "animations",
            uw_decomp::txt::records_c::ids_animations,
        ),
        (
            "tableau_materials.txt",
            "tableau_materials",
            uw_decomp::txt::records_c::ids_tableau_materials,
        ),
        (
            "scripts.txt",
            "scripts",
            uw_decomp::txt::scripts::script_ids,
        ),
        ("menus.txt", "menus", uw_decomp::txt::menus::menu_ids),
        (
            "mission_templates.txt",
            "mission_templates",
            uw_decomp::txt::triggers::mission_template_ids,
        ),
        (
            "presentations.txt",
            "presentations",
            uw_decomp::txt::presentations::presentation_ids,
        ),
    ];
    for &(file, table, scan) in id_scans {
        if let Some(text) = texts.get(file) {
            m.set_ids(table, operand_form(table, scan(text)));
        }
    }
    // Items: item_kinds<N>.txt files in numeric order (each has its own header + count).
    #[allow(unused_assignments)]
    let mut item_shards: usize = 0;
    {
        let mut item_files: Vec<(u64, PathBuf)> = Vec::new();
        match std::fs::read_dir(&folder) {
            Err(e) => errors.push(format!("{}: {e}", folder.display())),
            Ok(entries) => {
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(e) => {
                        errors.push(format!("{}: {e}", folder.display()));
                        continue;
                    }
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(rest) = name
                    .strip_prefix("item_kinds")
                    .and_then(|r| r.strip_suffix(".txt"))
                {
                    if let Ok(n) = rest.parse::<u64>() {
                        item_files.push((n, entry.path()));
                    }
                }
            }
            }
        }
        item_files.sort();
        item_shards = item_files.len();
        if !item_files.is_empty() {
            let mut ids = Vec::new();
            let mut complete = true;
            for (_, path) in &item_files {
                match uw_decomp::txt::read_txt(path) {
                    Ok(text) => match uw_decomp::txt::records_b::parse_items(&text) {
                        Ok(recs) => ids.extend(recs.into_iter().map(|(id, _)| id)),
                        Err(e) => {
                            complete = false;
                            errors.push(format!("{}: {e}", path.display()));
                        }
                    },
                    Err(e) => {
                        complete = false;
                        errors.push(format!("{}: {e}", path.display()));
                    }
                }
            }
            // A missing shard would compact every later index onto the wrong item; withhold
            // the whole lookup instead (operands stay placeholders, which the report counts).
            if complete {
                m.set_ids("items", operand_form("items", ids));
            }
        }
    }

    // Operation tables.
    let op_parsers: &[(&str, &str, fn(&str, &TxtMod) -> Result<ParsedOps, String>)] = &[
        (
            "scripts.txt",
            "scripts",
            uw_decomp::txt::scripts::parse_scripts,
        ),
        ("menus.txt", "menus", uw_decomp::txt::menus::parse_menus),
        (
            "conversation.txt",
            "dialogs",
            uw_decomp::txt::menus::parse_dialogs,
        ),
        (
            "simple_triggers.txt",
            "simple_triggers",
            uw_decomp::txt::triggers::parse_simple_triggers,
        ),
        (
            "triggers.txt",
            "triggers",
            uw_decomp::txt::triggers::parse_triggers,
        ),
        (
            "mission_templates.txt",
            "mission_templates",
            uw_decomp::txt::triggers::parse_mission_templates,
        ),
        (
            "presentations.txt",
            "presentations",
            uw_decomp::txt::presentations::parse_presentations,
        ),
    ];
    // Table -> source `.txt` name, for the generated files' header comments. The operation
    // parsers win (their table name is the effective one); the id scans fill in the record
    // tables; items arrive as numbered shards.
    let mut source_of: BTreeMap<String, String> = BTreeMap::new();
    for &(file, table, _) in checked_id_scans {
        source_of.insert(table.to_string(), file.to_string());
    }
    for &(file, table, _) in id_scans {
        source_of.insert(table.to_string(), file.to_string());
    }
    for &(file, table, _) in op_parsers {
        source_of.insert(table.to_string(), file.to_string());
    }
    source_of.insert("items".to_string(), "item_kinds1.txt, item_kinds2.txt, ...".to_string());
    let source_name = |table: &str| -> String {
        source_of
            .get(table)
            .cloned()
            .unwrap_or_else(|| format!("{table}.txt"))
    };

    let mut all_blocks: Vec<TxtBlock> = Vec::new();
    let mut parsed_tables: BTreeSet<String> = BTreeSet::new();
    let mut stats: BTreeMap<String, TableStats> = BTreeMap::new();
    for &(file, table, parse) in op_parsers {
        let Some(text) = texts.get(file) else {
            continue;
        };
        match parse(text, &m) {
            Ok(parsed) => {
                // A parser that leaves its table unnamed adopts the file's table.
                let effective = if parsed.table.is_empty() {
                    table.to_string()
                } else {
                    parsed.table.clone()
                };
                parsed_tables.insert(effective.clone());
                stats.entry(effective.clone()).or_default();
                for mut block in parsed.blocks {
                    if block.table.is_empty() {
                        block.table = effective.clone();
                    }
                    all_blocks.push(block);
                }
            }
            Err(e) => {
                errors.push(format!("{file}: {e}"));
                stats.entry(table.to_string()).or_default();
            }
        }
    }

    // Record tables (atlas-shaped JSON values).
    let mut records: BTreeMap<String, Vec<(String, Json)>> = BTreeMap::new();
    let record_groups: &[(
        &str,
        fn(&mut TxtMod) -> Result<BTreeMap<String, Vec<(String, Json)>>, String>,
    )] = &[
        ("records_a", uw_decomp::txt::records_a::parse_all),
        ("records_b", uw_decomp::txt::records_b::parse_all),
        ("records_c", uw_decomp::txt::records_c::parse_all),
    ];
    for &(name, parse_all) in record_groups {
        match parse_all(&mut m) {
            Ok(map) => {
                for (table, table_records) in map {
                    records.entry(table).or_default().extend(table_records);
                }
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }

    // Operation-table records (X3c): the scalar fields around the blocks, as atlas-shaped
    // values, so `records/<table>.uw` holds full record bodies for these tables too.
    let op_record_parsers: &[(&str, &str, fn(&str, &TxtMod) -> Result<Vec<(String, Json)>, String>)] = &[
        (
            "scripts.txt",
            "scripts",
            uw_decomp::txt::scripts::parse_script_records,
        ),
        ("menus.txt", "menus", uw_decomp::txt::menus::parse_menu_records),
        (
            "conversation.txt",
            "dialogs",
            uw_decomp::txt::menus::parse_dialog_records,
        ),
        (
            "simple_triggers.txt",
            "simple_triggers",
            uw_decomp::txt::triggers::parse_simple_trigger_records,
        ),
        (
            "triggers.txt",
            "triggers",
            uw_decomp::txt::triggers::parse_trigger_records,
        ),
        (
            "mission_templates.txt",
            "mission_templates",
            uw_decomp::txt::triggers::parse_mission_template_records,
        ),
        (
            "presentations.txt",
            "presentations",
            uw_decomp::txt::presentations::parse_presentation_records,
        ),
    ];
    for &(file, table, parse) in op_record_parsers {
        let Some(text) = texts.get(file) else {
            continue;
        };
        match parse(text, &m) {
            Ok(table_records) => {
                records.entry(table.to_string()).or_default().extend(table_records);
            }
            Err(e) => errors.push(format!("{file}: {e}")),
        }
    }

    // Record schemas (`kit-meta/records` of the folder or this folder, as in `roundtrip`).
    let schemas = match crate::roundtrip::find_schemas_from(&folder) {
        Some(dir) => match crate::roundtrip::load_schemas(&dir) {
            Ok(schemas) => schemas,
            Err(e) => {
                errors.push(format!("record schemas {}: {e}", dir.display()));
                Vec::new()
            }
        },
        None => Vec::new(),
    };

    // Operation-block UW text, structured where it round-trips, raw otherwise.
    let flag_mask =
        atlas.op("neg").map_or(0, |op| op.code) | atlas.op("this_or_next").map_or(0, |op| op.code);
    let mut unknown: BTreeMap<u64, usize> = BTreeMap::new();
    let mut placeholders: usize = 0;
    let mut table_texts: BTreeMap<String, String> = BTreeMap::new();
    // `--core`: the same entries rendered in the core dialect (`uw view`'s rendering),
    // split per entry (`uw/core/<table>/<entry>.uw`) for reading. Built only on request
    // (the viewer maps the whole kit vocabulary). The verbatim split per entry was tried
    // and reverted (owner, 2026-12-14): thousands of tiny raw files read worse than the
    // per-table dumps — the readable form belongs to the core view, the proof to the dumps.
    let core_viewer = opts.core.then(uw_core::view::Viewer::new);
    let mut core_entry_texts: BTreeMap<(String, String), String> = BTreeMap::new();
    for table in &parsed_tables {
        table_texts.entry(table.clone()).or_default();
        stats.entry(table.clone()).or_default();
    }
    for block in &all_blocks {
        let (text, choice) = choose_block_text(&atlas, &block.ops);
        let st = stats.entry(block.table.clone()).or_default();
        st.blocks += 1;
        st.ops += block.ops.len();
        match choice {
            Choice::Structured => st.structured += 1,
            Choice::Raw => st.raw += 1,
            Choice::Failed => st.failed += 1,
        }
        let out_text = table_texts.entry(block.table.clone()).or_default();
        let _ = writeln!(out_text, "// {}", block.label);
        if !text.trim().is_empty() {
            out_text.push_str(text.trim_end());
            out_text.push('\n');
        }
        out_text.push('\n');
        if let Some(entry) = entry_of_label(&block.label) {
            if let Some(viewer) = &core_viewer {
                let core_text = crate::view::render_ops(&atlas, viewer, &block.ops, "");
                let core_entry = core_entry_texts.entry((block.table.clone(), entry)).or_default();
                let _ = writeln!(core_entry, "// {}", block.label);
                core_entry.push_str(core_text.trim_end());
                core_entry.push('\n');
                core_entry.push('\n');
            }
        }
        for op in &block.ops {
            let base = op.code & !flag_mask;
            if atlas.op_for_code(base).is_none() {
                *unknown.entry(base).or_insert(0) += 1;
            }
            for arg in &op.args {
                if let RawArg::Str(s) = arg {
                    if is_placeholder(s) {
                        placeholders += 1;
                    }
                }
            }
        }
    }
    for (table, text) in &table_texts {
        let st = stats.get(table);
        let counts = match st {
            Some(st) => format!("{} blok, {} işlem", st.blocks, st.ops),
            None => "boş tablo".to_string(),
        };
        let header = file_header(
            &format!("{} — {}", table, table_description(table)),
            &source_name(table),
            &counts,
        );
        plan_text(&mut planned, &out.join(format!("{table}.uw")), &format!("{header}{text}"));
    }
    for ((table, entry), text) in &core_entry_texts {
        let header = file_header(
            &format!("{} — {} (çekirdek görünüm)", entry, table_description(table)),
            &source_name(table),
            "",
        );
        plan_text(
            &mut planned,
            &out.join("core").join(table).join(format!("{entry}.uw")),
            &format!(
                "{header}// Çekirdek-dil görünümü: okumak için. Birebir geri-derleme \
                 garantisi yoktur (yerel numaraları değişebilir); asıl döküm \
                 üst klasördeki tablo dosyalarındadır.\n{text}"
            ),
        );
    }

    // Record UW text for every table that has a schema; operation blocks inside a record
    // print through the same structured-or-raw choice as the operation tables. Where the
    // record's id is a Native (atlas) entry, its block paths come from the atlas extractors
    // (the same paths `uw new` uses): a purely syntactic search would mistake plain data
    // such as a party's `[1, 1]` initial coordinates or a stack tuple `[37, 3, 6]` for an
    // operation block and print it as `ops { … }`, corrupting the rebuilt tables. Records
    // the atlas does not know (a mod's own entries) keep the syntactic search.
    let extract_paths: BTreeMap<(String, usize), Vec<Vec<usize>>> = {
        let mut map: BTreeMap<(String, usize), Vec<Vec<usize>>> = BTreeMap::new();
        for block in uw_decomp::extract::all(&atlas) {
            map.entry((block.table, block.index)).or_default().push(block.path);
        }
        map
    };
    let mut record_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut records_texts: BTreeMap<String, String> = BTreeMap::new();
    for (table, table_records) in &records {
        record_counts.insert(table.clone(), table_records.len());
        let Some(schema) = schemas.iter().find(|schema| schema.table == *table) else {
            continue;
        };
        if table_records.is_empty() {
            continue;
        }
        let mut parts: Vec<String> = Vec::new();
        for (index, (id, value)) in table_records.iter().enumerate() {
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
                Some((found_table, found)) if found_table == table.as_str() => {
                    extract_paths
                        .get(&(table.clone(), found.index))
                        .cloned()
                        .unwrap_or_default()
                }
                _ => find_block_paths(&atlas, value),
            };
            let text = print_with_blocks(&atlas, schema, &entry, &paths, &mut |block_json| {
                match uw_decomp::parse_ops(block_json) {
                    Some(ops) => choose_block_text(&atlas, &ops).0,
                    None => String::new(),
                }
            });
            parts.push(text);
        }
        records_texts.insert(table.clone(), parts.join("\n"));
    }
    if !records_texts.is_empty() {
        let records_dir = out.join("records");
        for (table, text) in &records_texts {
            let count = record_counts.get(table).copied().unwrap_or(0);
            let header = file_header(
                &format!("{} kayıtları — {}", table, table_description(table)),
                &source_name(table),
                &format!("{count} kayıt"),
            );
            plan_text(&mut planned, &records_dir.join(format!("{table}.uw")), &format!("{header}{text}"));
        }
    }

    // The project entry: a comment-only `main.uw` (the mod-project shape, so a decompiled
    // folder opens like a mod folder), tolerated by build discovery (which reads every root
    // `.uw`) and the record loader by simply finding no code in it. A hand-written
    // `main.uw` already sitting here is left alone: the header is planned only when no
    // `main.uw` is there, or the sitting one is provably the previous run's (its manifest
    // hash still matches, so the retire will take it cleanly). The pre-2026-12-14 name
    // `mod.uw` counts as ours too — the retire removes it when this run does not plan it.
    {
        let main_path = out.join("main.uw");
        let legacy_path = out.join("mod.uw");
        let ours_clean = previous_manifest.iter().any(|(rel, hash)| {
            (rel == "main.uw" && (hash.is_none() || hash.as_deref() == file_fingerprint(&main_path).as_deref()))
                || (rel == "mod.uw" && (hash.is_none() || hash.as_deref() == file_fingerprint(&legacy_path).as_deref()))
        });
        if !main_path.exists() || ours_clean {
            let folder_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "mod".to_string());
            let manifest = format!(
                "// uw-decompile sürüm 2 — bu klasör uw decompile ile üretildi\n\
                 // Mod klasörü: {folder_name}\n\
                 // Kaynak txt dosyası: {}\n\
                 // Dizim: bu kökte <tablo>.uw ham dökümler, records/ kayıtlar, core/ okunabilir görünüm.\n\
                 // Bu dosya otomatik üretildi; el ile de düzenleyebilirsin.\n",
                texts.len() + item_shards
            );
            plan_text(&mut planned, &main_path, &manifest);
        }
    }

    // The GUI-ready dump.
    let dump = build_rawops(&atlas, &m, &all_blocks, &parsed_tables, &records);
    match serde_json::to_string_pretty(&dump) {
        Ok(text) => plan_text(&mut planned, &out.join("rawops.json"), &format!("{text}\n")),
        Err(e) => errors.push(format!("rawops.json: {e}")),
    }

    // Record-value placeholders (W8-31 K1): the op-block count above never saw the
    // strings inside record values. Operation tables are excluded as block sources —
    // their records repeat the same blocks as JSON — but their other fields still count.
    let mut op_tables: BTreeSet<String> = parsed_tables.clone();
    for &(_, table, _) in op_parsers {
        op_tables.insert(table.to_string());
    }
    let record_placeholders = count_record_placeholders(&atlas, &records, &op_tables);
    let total_placeholders = placeholders + record_placeholders;

    // Flush phase: now that every input was read and parsed and all output texts are planned,
    // create the folder, retire the previous run (hand edits become `.bak` files), and write
    // this run's files. Anything that failed above this point left the previous output
    // untouched.
    if let Err(e) = std::fs::create_dir_all(&out) {
        return crate::fail(&format!("{}: {e}", out.display()));
    }
    retire_previous(&out, &previous_manifest, &mut errors, &mut backups);
    for (path, text) in &planned {
        if let Some(parent) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                errors.push(format!("{}: {e}", parent.display()));
                continue;
            }
        }
        if let Err(e) = std::fs::write(path, text) {
            errors.push(format!("{}: {e}", path.display()));
        }
    }
    prune_empty_dirs(&out);

    // The report: what was read, how it printed, and everything that was missing or wrong.
    let mut report = String::new();
    let _ = writeln!(report, "uw decompile report");
    let _ = writeln!(report, "folder: {}", folder.display());
    let _ = writeln!(report, "out: {}", out.display());
    let _ = writeln!(report, "atlas: {}", atlas_path.display());
    let _ = writeln!(report, "\noperation tables:");
    let mut total = TableStats::default();
    for (table, st) in &stats {
        total.blocks += st.blocks;
        total.ops += st.ops;
        total.structured += st.structured;
        total.raw += st.raw;
        total.failed += st.failed;
        let _ = writeln!(
            report,
            "{table:<20} {:>6} blocks {:>7} ops structured {:>6} raw {:>6} failed {:>6}",
            st.blocks, st.ops, st.structured, st.raw, st.failed
        );
    }
    let _ = writeln!(
        report,
        "{:<20} {:>6} blocks {:>7} ops structured {:>6} raw {:>6} failed {:>6}",
        "TOTAL", total.blocks, total.ops, total.structured, total.raw, total.failed
    );
    let _ = writeln!(report, "\nrecords:");
    let mut total_records: usize = 0;
    for (table, count) in &record_counts {
        total_records += count;
        let suffix = if schemas.iter().any(|schema| schema.table == *table) {
            ""
        } else {
            " (no schema; rawops.json only)"
        };
        let _ = writeln!(report, "{table:<20} {:>6} records{suffix}", count);
    }
    let _ = writeln!(report, "{:<20} {:>6} records", "TOTAL", total_records);
    let _ = writeln!(
        report,
        "\nunknown operation codes (neg/this_or_next flags cleared, top 20):"
    );
    if unknown.is_empty() {
        let _ = writeln!(report, "  (none)");
    } else {
        let mut ranked: Vec<(u64, usize)> = unknown.iter().map(|(&code, &n)| (code, n)).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (code, n) in ranked.iter().take(20) {
            let _ = writeln!(report, "  {code} x{n}");
        }
    }
    let _ = writeln!(
        report,
        "\nplaceholder operands (unresolved `#<index>` names): {total_placeholders}"
    );
    let _ = writeln!(
        report,
        "  (operation blocks: {placeholders}, records: {record_placeholders})"
    );
    let _ = writeln!(report, "\nmissing files:");
    if missing.is_empty() {
        let _ = writeln!(report, "  (none)");
    } else {
        for file in &missing {
            let _ = writeln!(report, "  {file}");
        }
    }
    let _ = writeln!(report, "\nerrors:");
    if errors.is_empty() {
        let _ = writeln!(report, "  (none)");
    } else {
        for error in &errors {
            let _ = writeln!(report, "  {error}");
        }
    }
    if !backups.is_empty() {
        let _ = writeln!(report, "\nhand-edited generated files kept as backups (not deleted):");
        for backup in &backups {
            let _ = writeln!(report, "  {backup}");
        }
    }
    // The report and the retire manifest live in `.decompile/` so the project root shows only
    // the `.uw` files and `rawops.json`. The manifest lists this run's files with content
    // hashes (paths relative to `out`, REPORT included) for the next run's retire step; it is
    // written atomically before REPORT.txt itself lands.
    let meta_dir = out.join(META_DIR);
    if let Err(e) = std::fs::create_dir_all(&meta_dir) {
        errors.push(format!("{}: {e}", meta_dir.display()));
    }
    let mut manifest_lines: Vec<String> = planned
        .iter()
        .filter_map(|(path, text)| {
            path.strip_prefix(&out)
                .ok()
                .map(|rel| format!("{}\t{}", rel.to_string_lossy().replace('\\', "/"), fnv1a_hex(text.as_bytes())))
        })
        .collect();
    manifest_lines.push(format!("{META_DIR}/REPORT.txt\t{}", fnv1a_hex(report.as_bytes())));
    if let Err(e) = crate::build::atomic_write(&meta_dir.join(MANIFEST), &format!("{}\n", manifest_lines.join("\n"))) {
        errors.push(format!("{}: {e}", meta_dir.join(MANIFEST).display()));
    }
    if let Err(e) = std::fs::write(meta_dir.join("REPORT.txt"), &report) {
        errors.push(format!("{}: {e}", meta_dir.join("REPORT.txt").display()));
    }

    // Short stdout summary, like `roundtrip`.
    for (table, st) in &stats {
        println!(
            "{table:<20} {:>6} blocks, {:>7} ops, structured {:>6}, raw {:>6}, failed {:>6}",
            st.blocks, st.ops, st.structured, st.raw, st.failed
        );
    }
    let tables_with_records = record_counts.values().filter(|&&n| n > 0).count();
    println!("records: {total_records} in {tables_with_records} tables");
    println!("uw text: {}", out.display());
    println!("rawops: {}", out.join("rawops.json").display());
    println!("report: {}", out.join(META_DIR).join("REPORT.txt").display());

    if total_placeholders > 0 {
        eprintln!("warning: {total_placeholders} operand(s) could not be resolved to a name (counted in REPORT.txt)");
    }
    for backup in &backups {
        eprintln!("warning: hand-edited generated file kept as {backup} (not deleted)");
    }
    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "{} error(s); see {}",
            errors.len(),
            out.join(META_DIR).join("REPORT.txt").display()
        );
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    #[test]
    fn parse_args_defaults() {
        let args = parse_args(&[]).expect("no arguments parses");
        assert_eq!(args.folder, PathBuf::from("."));
        assert_eq!(args.out, None);
        assert_eq!(args.atlas, None);
    }

    #[test]
    fn parse_args_folder_only() {
        let args = parse_args(&words(&["mymod"])).expect("a folder parses");
        assert_eq!(args.folder, PathBuf::from("mymod"));
        assert_eq!(args.out, None);
        assert_eq!(args.atlas, None);
    }

    #[test]
    fn parse_args_out_and_atlas() {
        let args = parse_args(&words(&["--out", "x"])).expect("--out parses");
        assert_eq!(args.folder, PathBuf::from("."));
        assert_eq!(args.out, Some(PathBuf::from("x")));

        let args = parse_args(&words(&["mymod", "--out", "x", "--atlas", "a.json"]))
            .expect("folder with both flags parses");
        assert_eq!(args.folder, PathBuf::from("mymod"));
        assert_eq!(args.out, Some(PathBuf::from("x")));
        assert_eq!(args.atlas, Some(PathBuf::from("a.json")));
    }

    #[test]
    fn parse_args_rejects_unknown_and_missing_values() {
        assert!(
            parse_args(&words(&["--bogus"])).is_err(),
            "an unknown flag is rejected"
        );
        assert!(
            parse_args(&words(&["--out"])).is_err(),
            "--out needs a directory"
        );
        assert!(
            parse_args(&words(&["--atlas"])).is_err(),
            "--atlas needs a path"
        );
        assert!(
            parse_args(&words(&["one", "two"])).is_err(),
            "a second folder is rejected"
        );
    }

    #[test]
    fn placeholder_shape_is_a_single_token_ending_in_hash_digits() {
        for placeholder in ["$g#9", "trp#9", "@#4", "tag26#3", "script#2", ":l#0"] {
            assert!(is_placeholder(placeholder), "{placeholder}");
        }
        // Real quick-string text that merely contains '#'.
        for text in [
            "@Candidate #1: {s1}",
            "@{!}Event #{reg5}, type {reg6}",
            "no hash at all",
            "#",
            "ends#",
            "a#b",
        ] {
            assert!(!is_placeholder(text), "{text}");
        }
    }

    #[test]
    fn checked_id_scan_installs_ids_or_withholds_and_names_the_file() {
        let mut m = TxtMod::default();
        let mut errors: Vec<String> = Vec::new();
        install_id_scan(&mut m, "strings", Ok(vec!["str_a".to_owned()]), "strings.txt", &mut errors);
        assert_eq!(m.id("strings", 0), Some("str_a"));
        assert!(errors.is_empty(), "{errors:?}");

        install_id_scan(
            &mut m,
            "skills",
            Err("skills: record 1 (skl_trade): unexpected end of file".to_owned()),
            "skills.txt",
            &mut errors,
        );
        // Withheld, not installed as an empty list: the table stays unknown, and the
        // report's errors section names the file that caused it.
        assert!(!m.ids.contains_key("skills"), "failed scan must not install ids");
        assert_eq!(
            errors,
            vec!["skills.txt: id scan failed: skills: record 1 (skl_trade): unexpected end of file"]
        );
    }

    #[test]
    fn record_placeholders_count_values_but_not_op_table_block_copies() {
        let atlas_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/atlas_golden.json");
        let atlas = uw_atlas::Atlas::from_path(&atlas_path).expect("golden atlas loads");
        let records: BTreeMap<String, Vec<(String, Json)>> = BTreeMap::from([
            (
                "scenes".to_string(),
                vec![(
                    "scn_beta".to_string(),
                    serde_json::json!(["beta", {"list": ["trp#0"]}, {"list": [[1980, "tab#7"]]}, "mesh_x"]),
                )],
            ),
            (
                "scripts".to_string(),
                vec![(
                    "script_first".to_string(),
                    serde_json::json!(["first", "fac#2", {"list": [[2133, "$g#9"]]}]),
                )],
            ),
        ]);
        let op_tables: BTreeSet<String> = BTreeSet::from(["scripts".to_string()]);
        // Scenes (a record-only table): the chest troop string and the embedded-block
        // operand both count. Scripts (an operation table): only the non-block `fac#2`
        // counts — the `$g#9` inside its block copy is already in the op-block count.
        assert_eq!(count_record_placeholders(&atlas, &records, &op_tables), 3);
        assert_eq!(count_placeholder_strings(&serde_json::json!({"list": ["a#b", "@Candidate #1: x"]})), 0);
    }

    #[test]
    fn entry_of_label_takes_the_second_segment_sanitized() {
        assert_eq!(entry_of_label("scripts/game_start").as_deref(), Some("game_start"));
        assert_eq!(entry_of_label("menus/camp/resume_travelling/condition").as_deref(), Some("camp"));
        assert_eq!(
            entry_of_label("mission_templates/town_center/trigger 0/condition").as_deref(),
            Some("town_center")
        );
        assert_eq!(entry_of_label("triggers/12/condition").as_deref(), Some("12"));
        assert_eq!(entry_of_label("scripts"), None, "no entry segment, no per-entry file");
        assert_eq!(entry_of_label("scripts/"), None);
        assert_eq!(entry_of_label("dialogs/dlga talk:1/x").as_deref(), Some("dlga_talk_1"));
    }

    #[test]
    fn decompile_without_core_writes_no_per_entry_files() {
        // Two one-op scripts in a synthetic compiled folder: only the verbatim
        // per-table dump is written — the raw per-entry split was reverted
        // (thousands of tiny files read worse than the dumps; §core below).
        let base = std::env::temp_dir().join(format!("uw-decompile-per-entry-{}", std::process::id()));
        let folder = base.join("mod");
        let out = base.join("out");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&folder).expect("temp mod folder");
        std::fs::write(folder.join("variables.txt"), "g_only\n").expect("variables");
        let global_9 = (2i64 << 56) | 9;
        std::fs::write(
            folder.join("scripts.txt"),
            &format!(
                "scriptsfile version 1\n2\nfirst_script -1\n 1 2133 2 {global_9} 42\nsecond_script -1\n 1 2133 2 {global_9} 43\n"
            ),
        )
        .expect("scripts");
        let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/atlas_golden.json");
        let args = words(&[
            folder.to_str().expect("folder path is utf8"),
            "--out",
            out.to_str().expect("out path is utf8"),
            "--atlas",
            atlas.to_str().expect("atlas path is utf8"),
        ]);
        let code = cmd(&args);
        assert_eq!(code, ExitCode::SUCCESS);
        let table = std::fs::read_to_string(out.join("scripts.uw")).expect("the table file stays");
        assert!(table.contains("// scripts/first_script"), "{table}");
        assert!(table.contains("// scripts/second_script"), "{table}");
        assert!(
            !out.join("scripts/first_script.uw").exists(),
            "no raw per-entry files without --core"
        );
        let main = std::fs::read_to_string(out.join("main.uw")).expect("the main.uw entry manifest");
        assert!(main.contains("uw decompile"), "{main}");
        assert!(!out.join("mod.uw").exists(), "the entry manifest is main.uw, not mod.uw");
        assert!(!out.join("core/scripts/first_script.uw").exists(), "no core view without --core");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn decompile_core_flag_writes_the_readable_view_beside_the_dump() {
        // --core off by default, on with the flag.
        assert!(!parse_args(&[]).expect("parses").core);
        assert!(parse_args(&words(&["--core"])).expect("parses").core);

        let base = std::env::temp_dir().join(format!("uw-decompile-core-{}", std::process::id()));
        let folder = base.join("mod");
        let out = base.join("out");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&folder).expect("temp mod folder");
        std::fs::write(folder.join("variables.txt"), "g_only\n").expect("variables");
        let global_9 = (2i64 << 56) | 9;
        std::fs::write(
            folder.join("scripts.txt"),
            &format!("scriptsfile version 1\n1\nfirst_script -1\n 1 2133 2 {global_9} 42\n"),
        )
        .expect("scripts");
        let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/atlas_golden.json");
        let args = words(&[
            folder.to_str().expect("folder path is utf8"),
            "--out",
            out.to_str().expect("out path is utf8"),
            "--atlas",
            atlas.to_str().expect("atlas path is utf8"),
            "--core",
        ]);
        assert_eq!(cmd(&args), ExitCode::SUCCESS);
        let core = std::fs::read_to_string(out.join("core/scripts/first_script.uw"))
            .expect("the core-view entry file exists");
        assert!(core.contains("// scripts/first_script"), "{core}");
        assert!(core.contains("Çekirdek-dil görünümü"), "{core}");
        assert!(core.lines().count() > 5, "the view carries the block's operations: {core}");
        // The verbatim dump is untouched by the flag, and no raw per-entry split appears.
        assert!(out.join("scripts.uw").is_file());
        assert!(!out.join("scripts/first_script.uw").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn corrupt_table_files_are_loud_and_record_placeholders_counted() {
        // Synthetic compiled folder (temp dir): a malformed strings.txt and a malformed
        // item shard, one script operand past the variables list, and two record-value
        // placeholders (a scene chest troop with no troops.txt, a tableau block operand
        // past its own one-entry id list).
        let base = std::env::temp_dir().join(format!("uw-decompile-corrupt-k1k2-{}", std::process::id()));
        let folder = base.join("mod");
        let out = base.join("out");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&folder).expect("temp mod folder");
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).expect("write fixture");
        write("variables.txt", "g_only\n");
        let global_9 = (2i64 << 56) | 9;
        write(
            "scripts.txt",
            &format!("scriptsfile version 1\n1\nfirst_script -1\n 1 2133 2 {global_9} 42\n"),
        );
        write("strings.txt", "stringsfile version 1\n2\nstr_only One_Only\n");
        write(
            "scenes.txt",
            "scenesfile version 1\n1\nscn_beta Beta 256 mesh_x body_y 1.5 2.5 3.5 4.5 -0.5 0 0 1 0 outer_terrain_plain_1\n",
        );
        let tableau_7 = (24i64 << 56) | 7;
        write(
            "tableau_materials.txt",
            &format!("1\ntab_one 0 sample_mesh 10 20 0 0 5 6 1 1980 1 {tableau_7}\n"),
        );
        write("item_kinds1.txt", "itemsfile version 1\n1\nitm_broken Broken\n");

        let atlas = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/atlas_golden.json");
        let args = words(&[
            folder.to_str().expect("folder path is utf8"),
            "--out",
            out.to_str().expect("out path is utf8"),
            "--atlas",
            atlas.to_str().expect("atlas path is utf8"),
        ]);
        let code = cmd(&args);
        let report = std::fs::read_to_string(out.join(META_DIR).join("REPORT.txt"))
            .expect("REPORT.txt is written even when tables are malformed");
        let _ = std::fs::remove_dir_all(&base);

        assert_eq!(code, ExitCode::FAILURE, "malformed tables fail the run:\n{report}");
        assert!(
            report.contains("strings.txt: id scan failed:"),
            "the malformed strings file is named with its scan cause:\n{report}"
        );
        assert!(
            report.contains("item_kinds1.txt"),
            "the malformed item shard is named:\n{report}"
        );
        // 1 op-block ($g#9) + 2 record values (trp#0 chest, tab#7 tableau operand);
        // the scripts record's copy of the op block is not counted twice.
        assert!(
            report.contains("placeholder operands (unresolved `#<index>` names): 3"),
            "placeholder total is op-block + record:\n{report}"
        );
        assert!(
            report.contains("(operation blocks: 1, records: 2)"),
            "placeholder breakdown:\n{report}"
        );
    }

    #[test]
    fn file_headers_carry_no_slash_after_the_comment_marks() {
        // UW Studio splits a `// <kelime>` line followed by a slash into a section header
        // (`storage::is_section_label`); a header line doing that would swallow the first
        // real block of the file. The generated headers must therefore contain no slash
        // at all beyond the leading comment marks.
        for table in ["scripts", "menus", "items", "something_new"] {
            let header = file_header(
                &format!("{} kayıtları — {}", table, table_description(table)),
                "item_kinds1.txt, item_kinds2.txt, ...",
                "12 kayıt",
            );
            for line in header.lines() {
                if line.is_empty() {
                    continue;
                }
                let body = line.strip_prefix("//").expect("header lines are comments").trim();
                assert!(!body.contains('/'), "{table}: `{line}` would open a phantom section");
            }
            assert!(header.contains("el ile de düzenleyebilirsin"), "{header}");
        }
    }

    #[test]
    fn retire_previous_reads_the_old_root_manifest_too() {
        // A folder decompiled by an older build keeps its manifest at the root; re-running
        // into it must still retire exactly the files that run generated.
        let dir = std::env::temp_dir().join(format!("uw-decompile-retire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp out folder");
        std::fs::write(dir.join("stale.uw"), "x\n").expect("stale file");
        std::fs::write(dir.join("mine.uw"), "y\n").expect("user file");
        std::fs::write(dir.join(MANIFEST), "stale.uw\n../escape.uw\n").expect("old manifest");

        let mut errors = Vec::new();
        let mut backups = Vec::new();
        retire_previous(&dir, &read_manifest(&dir), &mut errors, &mut backups);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!dir.join("stale.uw").exists(), "the generated file is retired");
        assert!(dir.join("stale.uw.bak").exists(), "an old-format entry cannot be proven clean, so it is kept as a backup");
        assert!(dir.join("mine.uw").exists(), "a user file is never touched");
        assert_eq!(backups.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retire_deletes_clean_files_and_backs_up_hand_edits() {
        // With content hashes in the manifest, the retire can tell its own files from the
        // user's edits: a clean file is deleted, an edited one becomes `<file>.bak` with its
        // content intact.
        let dir = std::env::temp_dir().join(format!("uw-decompile-retire-hash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(META_DIR)).expect("temp out folder");
        std::fs::write(dir.join("clean.uw"), "generated\n").expect("clean file");
        std::fs::write(dir.join("edited.uw"), "my edit\n").expect("edited file");
        std::fs::write(
            dir.join(META_DIR).join(MANIFEST),
            format!(
                "clean.uw\t{}\nedited.uw\t{}\n",
                fnv1a_hex(b"generated\n"),
                fnv1a_hex(b"the generated text\n")
            ),
        )
        .expect("manifest");

        let mut errors = Vec::new();
        let mut backups = Vec::new();
        retire_previous(&dir, &read_manifest(&dir), &mut errors, &mut backups);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!dir.join("clean.uw").exists(), "a clean generated file is retired");
        assert!(dir.join("edited.uw.bak").is_file(), "the hand edit is kept");
        assert_eq!(std::fs::read_to_string(dir.join("edited.uw.bak")).unwrap(), "my edit\n");
        assert_eq!(backups.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_path_ignores_dot_and_trailing_slash() {
        assert!(same_path(Path::new("."), Path::new(".")));
        assert!(same_path(Path::new("./mod"), Path::new("mod")));
        assert!(same_path(Path::new("mod/"), Path::new("mod")));
        assert!(!same_path(Path::new("mod"), Path::new("mod/uw")));
    }
}
