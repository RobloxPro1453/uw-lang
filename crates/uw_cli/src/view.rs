//! `uw view` (ROADMAP D8a): Native read as the core language. Today: the measure of how much of Native's
//! operations the language can already write (`uw_core::view`), per table, with the operations most often
//! left in the kit's form; and one entry's blocks printed line by line. A menu or a dialog state is one
//! whole record (F10): the menu's flags, mesh, text, opening block and every option with its jumps, or
//! every line of the dialog state under its `dialog.<state>[0..N]` header, in a single view.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use uw_atlas::Atlas;
use uw_core::view::Viewer;
use uw_core::{Arg, Op};
use uw_decomp::records::{self, Schema};
use uw_decomp::{RawArg, RawOp};

/// A Native operation from the atlas as the core language's [`Op`] (flags split off, operands typed).
pub fn core_op(atlas: &Atlas, raw: &RawOp) -> Option<Op> {
    let bit = |name: &str| atlas.op(name).map_or(0, |op| op.code);
    let (neg, ton) = (bit("neg"), bit("this_or_next"));
    let op = atlas.op_for_code(raw.code)?;
    Some(Op {
        name: op.name.clone(),
        args: core_args(raw),
        neg: neg != 0 && raw.code & neg != 0,
        this_or_next: ton != 0 && raw.code & ton != 0,
    })
}

/// The kit's register encoding (`header_common.py`: `reg0 = opmask_register = 72057594037927936`,
/// `regN = reg0 + N` for N in 0..64 — the same values `kit-meta/easy/constants.json` carries).
/// An atlas operand in that range is a register reference, never a game number that large.
const REG0_CODE: i64 = 72057594037927936;

fn core_args(raw: &RawOp) -> Vec<Arg> {
    raw.args
        .iter()
        .map(|arg| match arg {
            RawArg::Int(n) if (REG0_CODE..REG0_CODE + 64).contains(n) => Arg::Reg((n - REG0_CODE) as u8),
            RawArg::Int(n) => Arg::Int(*n),
            RawArg::Str(s) if s.starts_with(':') => Arg::Local(s.clone()),
            RawArg::Str(s) if s.starts_with('$') => Arg::Global(s.clone()),
            RawArg::Str(s) if s.starts_with('@') => Arg::Text(s.clone()),
            RawArg::Str(s) => Arg::Name(s.clone()),
        })
        .collect()
}

/// How many operations and blocks of each table the language writes, and which operations it leaves most often.
pub struct Measure {
    /// table → (written_ops, total_ops)
    pub tables: BTreeMap<String, (usize, usize)>,
    /// table → (fully_written_blocks, total_blocks)
    pub blocks: BTreeMap<String, (usize, usize)>,
    /// operation → times left in the kit's form
    pub left: BTreeMap<String, usize>,
}

/// Block-based Native readability measure (ROADMAP F2): renders every block through
/// `Viewer::block_measure` so control-flow (`if`/`else`/`for`/`attempt`/`require`) and
/// conditions count honestly alongside single-line operations.
pub fn measure(atlas: &Atlas, viewer: &Viewer) -> Measure {
    let mut tables: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut blocks: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut left: BTreeMap<String, usize> = BTreeMap::new();
    for block in uw_decomp::extract::all(atlas) {
        let op_count = tables.entry(block.table.clone()).or_default();
        let blk_count = blocks.entry(block.table.clone()).or_default();
        blk_count.1 += 1;
        let mut core_ops = Vec::with_capacity(block.ops.len());
        let mut unknown = 0usize;
        for raw in &block.ops {
            op_count.1 += 1;
            match core_op(atlas, raw) {
                Some(op) => core_ops.push(op),
                None => {
                    unknown += 1;
                    *left.entry(format!("code {}", raw.code)).or_default() += 1;
                }
            }
        }
        let bm = viewer.block_measure(atlas, &core_ops);
        op_count.0 += bm.written;
        if unknown == 0 && bm.fully_written {
            blk_count.0 += 1;
        }
        for name in bm.left {
            *left.entry(name).or_default() += 1;
        }
    }
    Measure { tables, blocks, left }
}

/// One listener's block without the outermost `try_begin … try_end` the lowering wraps it in
/// (the same unwrapping `uw_core/tests/view.rs` uses for its one-line round-trips).
fn unwrap_listener(ops: &[Op]) -> Vec<Op> {
    let mut depth = 0usize;
    let mut out = Vec::new();
    for op in ops {
        match op.name.as_str() {
            "try_begin" | "try_for_range" | "try_for_range_backwards" | "try_for_agents" | "try_for_parties"
            | "try_for_players" => {
                depth += 1;
                if depth == 1 && op.name == "try_begin" {
                    continue;
                }
            }
            "try_end" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    continue;
                }
            }
            _ => {}
        }
        out.push(op.clone());
    }
    out
}

/// Recompiles view text (a written line, or a whole rendered block) inside `on game.start` and returns
/// the operations it lowers to, without the listener's own wrapper.
///
/// Fast path (`skip_std`, measured 2026-12-11): including the std files costs ~400 ms of declare
/// work per lower call in debug builds, which made `--verify` take minutes per block. A std-free
/// attempt that errors falls back to the full lower, so results (and reported errors) are the
/// full-lower ones whenever std participation matters.
fn recompile(atlas: &Atlas, data: &uw_core::lower::CoreData, body: &str) -> Result<Vec<Op>, String> {
    let text = format!("on game.start {{\n{body}\n}}\n");
    let file = uw_core::parse("main", "main.uw", &text)
        .map_err(|errors| errors.into_iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; "))?;
    let attempt = |skip_std: bool| {
        uw_core::lower::lower_with(
            std::slice::from_ref(&file),
            atlas,
            data,
            &uw_core::slots::SlotLock::new(),
            uw_core::lower::LowerOptions { debug: false, skip_std, ..Default::default() },
        )
    };
    let collect = |lowered: uw_core::Lowered| -> Vec<Op> {
        lowered
            .script_appends
            .into_iter()
            .flat_map(|(_, ops)| unwrap_listener(&ops))
            .collect()
    };
    match attempt(true) {
        Ok(lowered) => Ok(collect(lowered)),
        Err(_) => {
            let lowered = attempt(false).map_err(|errors| {
                errors.into_iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
            })?;
            Ok(collect(lowered))
        }
    }
}

/// The F11 measure over a set of blocks: at operation level, every written view line recompiled and
/// compared with its original operation; at block level, every block whose rendered lines are all
/// written recompiled whole and compared with its original operation list.
#[derive(Debug, Default)]
pub struct VerifyReport {
    /// Blocks examined.
    pub blocks: usize,
    /// Operations in those blocks (unknown codes counted too, under `left`).
    pub ops: usize,
    /// Operations the viewer writes as a line (recompiled one by one).
    pub written: usize,
    /// Written operations that compiled back to exactly themselves.
    pub verified: usize,
    /// Written operation name -> times it did NOT come back identical.
    pub mismatched: BTreeMap<String, usize>,
    /// Operation name -> times left in the kit's form (`viewer.line` is `None`; includes unknown codes).
    pub left: BTreeMap<String, usize>,
    /// Blocks whose every rendered line is written.
    pub full_blocks: usize,
    /// Fully written blocks that recompiled to their original operation list.
    pub full_verified: usize,
    /// `.txt` files of a `--txt` folder that could not be parsed (empty when the corpus is the atlas).
    pub skipped_files: Vec<String>,
    /// First line mismatch per operation name: `label: op: view `line` -> reason`.
    pub samples: BTreeMap<String, String>,
    /// First fully-written-block mismatches (bounded): the first differing operation.
    pub block_samples: Vec<String>,
}

impl VerifyReport {
    /// Written operations that did not come back identical.
    pub fn mismatched_total(&self) -> usize {
        self.mismatched.values().sum()
    }

    /// Fully written blocks that did not come back identical.
    pub fn full_mismatched(&self) -> usize {
        self.full_blocks - self.full_verified
    }
}

const MAX_SAMPLES: usize = 10;

fn note_mismatch(
    report: &mut VerifyReport,
    op_name: &str,
    sample: String,
) {
    *report.mismatched.entry(op_name.to_owned()).or_default() += 1;
    // One sample per operation name, so the head of the corpus (the first blocks) cannot
    // crowd out every later operation's reason.
    report.samples.entry(op_name.to_owned()).or_insert(sample);
}

/// Verifies `blocks` (label + raw operations) against the viewer; `limit` caps the block count
/// (the corpus subset a test or a quick manual run asks for; `None` is the whole corpus).
pub fn verify_blocks(
    atlas: &Atlas,
    viewer: &Viewer,
    data: &uw_core::lower::CoreData,
    blocks: &[(String, Vec<RawOp>)],
    limit: Option<usize>,
) -> VerifyReport {
    let mut report = VerifyReport::default();
    let mut line_cache: HashMap<String, Result<Vec<Op>, String>> = HashMap::new();
    let mut block_cache: HashMap<String, Result<Vec<Op>, String>> = HashMap::new();
    for (label, raw_ops) in blocks.iter().take(limit.unwrap_or(usize::MAX)) {
        report.blocks += 1;
        let mut core_ops: Vec<Op> = Vec::new();
        let mut unknown = false;
        for raw in raw_ops {
            report.ops += 1;
            match core_op(atlas, raw) {
                Some(op) => core_ops.push(op),
                None => {
                    unknown = true;
                    *report.left.entry(format!("code {}", raw.code)).or_default() += 1;
                }
            }
        }
        for op in &core_ops {
            let Some(line) = viewer.line(atlas, op) else {
                *report.left.entry(op.name.clone()).or_default() += 1;
                continue;
            };
            report.written += 1;
            let got = line_cache
                .entry(line.clone())
                .or_insert_with(|| recompile(atlas, data, &format!("  {line}")));
            match got {
                Ok(ops) if ops.len() == 1 && ops[0] == *op => report.verified += 1,
                Ok(ops) => {
                    let back: Vec<String> = ops.iter().take(3).map(uw_core::view::raw).collect();
                    note_mismatch(
                        &mut report,
                        &op.name,
                        format!("{label}: {}: view `{line}` -> {} ({} op(s))", op.name, back.join(", "), ops.len()),
                    );
                }
                Err(reason) => note_mismatch(
                    &mut report,
                    &op.name,
                    format!("{label}: {}: view `{line}` -> does not compile: {reason}", op.name),
                ),
            }
        }
        if unknown {
            continue;
        }
        let lines = viewer.block(atlas, &core_ops);
        if !lines.iter().all(|line| line.written) {
            continue;
        }
        report.full_blocks += 1;
        let body = lines
            .iter()
            .map(|line| format!("{}{}", "  ".repeat(line.depth + 1), line.text))
            .collect::<Vec<_>>()
            .join("\n");
        let got = block_cache.entry(body.clone()).or_insert_with(|| recompile(atlas, data, &body));
        match got {
            Ok(ops) if *ops == core_ops => report.full_verified += 1,
            Ok(ops) => {
                if report.block_samples.len() < MAX_SAMPLES {
                    let detail = match ops.iter().zip(core_ops.iter()).position(|(got, want)| got != want) {
                        Some(at) => format!(
                            "{label}: first differs at op {at}: expected {}, got {}",
                            uw_core::view::raw(&core_ops[at]),
                            uw_core::view::raw(&ops[at])
                        ),
                        None => format!(
                            "{label}: block -> {} op(s) back, {} expected (common prefix identical)",
                            ops.len(),
                            core_ops.len()
                        ),
                    };
                    report.block_samples.push(detail);
                }
            }
            Err(reason) => {
                if report.block_samples.len() < MAX_SAMPLES {
                    report.block_samples.push(format!("{label}: block -> does not compile: {reason}"));
                }
            }
        }
    }
    report
}

/// F11 over the atlas blocks: the real Native compile (`extract::all`), the default corpus.
pub fn verify_atlas(
    atlas: &Atlas,
    viewer: &Viewer,
    data: &uw_core::lower::CoreData,
    limit: Option<usize>,
) -> VerifyReport {
    let blocks: Vec<(String, Vec<RawOp>)> = uw_decomp::extract::all(atlas)
        .into_iter()
        .map(|block| (block.label, block.ops))
        .collect();
    verify_blocks(atlas, viewer, data, &blocks, limit)
}

/// Ids as the kit writes them in table files vs as operands reference them (the same mapping
/// `uw decompile` installs; see `decompile.rs::operand_form`).
fn verify_operand_form(table: &str, ids: Vec<String>) -> Vec<String> {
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

/// The operation blocks of a compiled `.txt` mod folder: the same id scans and per-file parsers
/// `uw decompile` runs. A file that does not parse lands in `skipped` (named, never silent);
/// a folder with no parseable operation table at all is an error.
pub fn txt_blocks(folder: &Path) -> Result<(Vec<(String, Vec<RawOp>)>, Vec<String>), String> {
    use uw_decomp::txt::TxtMod;
    let mut m = TxtMod::load(folder)?;
    let mut skipped: Vec<String> = Vec::new();
    // Every fixed-name file is read once, up front (a read failure is named in `skipped`).
    let fixed_files = [
        "strings.txt", "skills.txt", "factions.txt", "quests.txt", "music.txt", "skins.txt", "sounds.txt",
        "map_icons.txt", "troops.txt", "parties.txt", "party_templates.txt", "scenes.txt", "scene_props.txt",
        "meshes.txt", "particle_systems.txt", "actions.txt", "tableau_materials.txt", "scripts.txt", "menus.txt",
        "mission_templates.txt", "presentations.txt", "conversation.txt", "simple_triggers.txt", "triggers.txt",
    ];
    let mut texts: std::collections::HashMap<&str, String> = std::collections::HashMap::new();
    for name in fixed_files {
        match uw_decomp::txt::read_txt(&folder.join(name)) {
            Ok(text) => {
                texts.insert(name, text);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => skipped.push(format!("{name}: {e}")),
        }
    }
    fn text_of<'a>(texts: &'a std::collections::HashMap<&str, String>, name: &str) -> Option<&'a str> {
        texts.get(name).map(String::as_str)
    }
    // Checked scans (records_a): a malformed file names itself instead of emptying the id list.
    let checked: &[(&str, &str, fn(&str) -> Result<Vec<String>, String>)] = &[
        ("strings.txt", "strings", uw_decomp::txt::records_a::ids_strings),
        ("skills.txt", "skills", uw_decomp::txt::records_a::ids_skills),
        ("factions.txt", "factions", uw_decomp::txt::records_a::ids_factions),
        ("quests.txt", "quests", uw_decomp::txt::records_a::ids_quests),
        ("music.txt", "music", uw_decomp::txt::records_a::ids_music),
        ("skins.txt", "skins", uw_decomp::txt::records_a::ids_skins),
        ("sounds.txt", "sounds", uw_decomp::txt::records_a::ids_sounds),
        ("map_icons.txt", "map_icons", uw_decomp::txt::records_a::ids_map_icons),
    ];
    for &(file, table, scan) in checked {
        if let Some(text) = text_of(&texts, file) {
            match scan(&text) {
                Ok(ids) => m.set_ids(table, verify_operand_form(table, ids)),
                Err(e) => skipped.push(format!("{file}: id scan failed: {e}")),
            }
        }
    }
    let scans: &[(&str, &str, fn(&str) -> Vec<String>)] = &[
        ("troops.txt", "troops", uw_decomp::txt::records_b::ids_troops),
        ("parties.txt", "parties", uw_decomp::txt::records_b::ids_parties),
        ("party_templates.txt", "party_templates", uw_decomp::txt::records_b::ids_party_templates),
        ("scenes.txt", "scenes", uw_decomp::txt::records_c::ids_scenes),
        ("scene_props.txt", "scene_props", uw_decomp::txt::records_c::ids_scene_props),
        ("meshes.txt", "meshes", uw_decomp::txt::records_c::ids_meshes),
        ("particle_systems.txt", "particle_systems", uw_decomp::txt::records_c::ids_particle_systems),
        ("actions.txt", "animations", uw_decomp::txt::records_c::ids_animations),
        ("tableau_materials.txt", "tableau_materials", uw_decomp::txt::records_c::ids_tableau_materials),
        ("scripts.txt", "scripts", uw_decomp::txt::scripts::script_ids),
        ("menus.txt", "menus", uw_decomp::txt::menus::menu_ids),
        ("mission_templates.txt", "mission_templates", uw_decomp::txt::triggers::mission_template_ids),
        ("presentations.txt", "presentations", uw_decomp::txt::presentations::presentation_ids),
    ];
    for &(file, table, scan) in scans {
        if let Some(text) = text_of(&texts, file) {
            m.set_ids(table, verify_operand_form(table, scan(&text)));
        }
    }
    // Items live in numbered shards; a missing/unreadable shard withholds the whole lookup.
    {
        let mut item_files: Vec<(u64, std::path::PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(rest) = name.strip_prefix("item_kinds").and_then(|r| r.strip_suffix(".txt")) {
                    if let Ok(n) = rest.parse::<u64>() {
                        item_files.push((n, entry.path()));
                    }
                }
            }
        }
        item_files.sort();
        if !item_files.is_empty() {
            let mut ids = Vec::new();
            let mut complete = true;
            for (_, path) in &item_files {
                match uw_decomp::txt::read_txt(path) {
                    Ok(text) => match uw_decomp::txt::records_b::parse_items(&text) {
                        Ok(recs) => ids.extend(recs.into_iter().map(|(id, _)| id)),
                        Err(e) => {
                            complete = false;
                            skipped.push(format!("{}: {e}", path.display()));
                        }
                    },
                    Err(e) => {
                        complete = false;
                        skipped.push(format!("{}: {e}", path.display()));
                    }
                }
            }
            if complete {
                m.set_ids("items", verify_operand_form("items", ids));
            }
        }
    }
    let parsers: &[(&str, &str, fn(&str, &TxtMod) -> Result<uw_decomp::txt::ParsedOps, String>)] = &[
        ("scripts.txt", "scripts", uw_decomp::txt::scripts::parse_scripts),
        ("menus.txt", "menus", uw_decomp::txt::menus::parse_menus),
        ("conversation.txt", "dialogs", uw_decomp::txt::menus::parse_dialogs),
        ("simple_triggers.txt", "simple_triggers", uw_decomp::txt::triggers::parse_simple_triggers),
        ("triggers.txt", "triggers", uw_decomp::txt::triggers::parse_triggers),
        ("mission_templates.txt", "mission_templates", uw_decomp::txt::triggers::parse_mission_templates),
        ("presentations.txt", "presentations", uw_decomp::txt::presentations::parse_presentations),
    ];
    let mut blocks: Vec<(String, Vec<RawOp>)> = Vec::new();
    for &(file, table, parse) in parsers {
        let Some(text) = text_of(&texts, file) else { continue };
        match parse(&text, &m) {
            Ok(parsed) => {
                let effective = if parsed.table.is_empty() { table.to_string() } else { parsed.table.clone() };
                for mut block in parsed.blocks {
                    if block.table.is_empty() {
                        block.table = effective.clone();
                    }
                    blocks.push((block.label, block.ops));
                }
            }
            Err(e) => skipped.push(format!("{file}: {e}")),
        }
    }
    if blocks.is_empty() {
        return Err(format!(
            "{}: no operation table parsed (looked for scripts.txt, menus.txt, conversation.txt, \
             simple_triggers.txt, triggers.txt, mission_templates.txt, presentations.txt)",
            folder.display()
        ));
    }
    Ok((blocks, skipped))
}

/// F11 over a compiled `.txt` mod folder (`--txt`).
pub fn verify_txt_folder(
    atlas: &Atlas,
    viewer: &Viewer,
    data: &uw_core::lower::CoreData,
    folder: &Path,
    limit: Option<usize>,
) -> Result<VerifyReport, String> {
    let (blocks, skipped) = txt_blocks(folder)?;
    let mut report = verify_blocks(atlas, viewer, data, &blocks, limit);
    report.skipped_files = skipped;
    Ok(report)
}

fn percent(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }
}

/// Formats one block of Native operations through [`Viewer`] with indentation.
pub(crate) fn render_ops(atlas: &Atlas, viewer: &Viewer, raw_ops: &[RawOp], indent: &str) -> String {
    let mut out = String::new();
    let core_ops: Vec<Op> = raw_ops
        .iter()
        .map(|raw| {
            // a code the atlas does not know stays in its place, by its number
            core_op(atlas, raw).unwrap_or_else(|| Op {
                name: format!("unknown_op_{}", raw.code),
                args: core_args(raw),
                neg: false,
                this_or_next: false,
            })
        })
        .collect();
    for line in viewer.block(atlas, &core_ops) {
        let pad = "  ".repeat(line.depth);
        out.push_str(&format!("{indent}{pad}{}\n", line.text));
    }
    out
}

fn value_list(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value.as_array().or_else(|| value.get("list").and_then(serde_json::Value::as_array))
}

/// The menu jumps (`jump_to_menu`) of one block, in order of appearance and without repeats, as
/// `menu.<name>` when the argument names a kit menu, else the argument as written in the kit
/// (a global like `$auto_enter_menu_in_center`, which decides its menu at run time).
fn menu_jumps(atlas: &Atlas, raw_ops: &[RawOp]) -> Vec<String> {
    let mut jumps: Vec<String> = Vec::new();
    for raw in raw_ops {
        if atlas.op_for_code(raw.code).is_none_or(|op| op.name != "jump_to_menu") {
            continue;
        }
        let target = match raw.args.first() {
            Some(RawArg::Str(s)) => match atlas.resolve_ref(s) {
                Some(("menus", entry)) => entry
                    .name
                    .as_deref()
                    .map(|name| format!("menu.{name}"))
                    .unwrap_or_else(|| s.clone()),
                _ => s.clone(),
            },
            Some(RawArg::Int(n)) => n.to_string(),
            None => "?".into(),
        };
        if !jumps.contains(&target) {
            jumps.push(target);
        }
    }
    jumps
}

/// Lists all dialog states in kit order with their line count and `dialog.<state>[0]` key.
pub fn render_dialog_states(atlas: &Atlas) -> Result<String, String> {
    let Some(table) = atlas.tables.get("dialogs") else {
        return Err("the atlas has no `dialogs` table".into());
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &table.entries {
        if let Some(state) = value_list(&entry.value).and_then(|f| f.get(1)).and_then(serde_json::Value::as_str) {
            *counts.entry(state.to_owned()).or_default() += 1;
        }
    }
    let mut out = format!("dialog states ({} state(s), {} total line(s)):\n", counts.len(), table.entries.len());
    for (state, count) in counts {
        out.push_str(&format!("  dialog.{state}[0..{count}]  ({count} line{})\n", if count == 1 { "" } else { "s" }));
    }
    Ok(out)
}

/// Renders one dialog state (`dialog.<state>`) or one specific line (`dialog.<state>[n]`) with
/// its K8 key (`dialog.<state>[n]`) beside every line (0-based in kit order, preparation lines included).
pub fn render_dialog(atlas: &Atlas, viewer: &Viewer, spec: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("dialogs") else {
        return Err("the atlas has no `dialogs` table".into());
    };
    let (state, want_index) = match spec.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        Some((st, idx_str)) => {
            let n = idx_str
                .parse::<usize>()
                .map_err(|_| format!("dialog.{spec}: line index must be a whole number from 0"))?;
            (st, Some(n))
        }
        None => (spec, None),
    };
    let lines: Vec<&Vec<serde_json::Value>> = table
        .entries
        .iter()
        .filter_map(|e| value_list(&e.value))
        .filter(|fields| fields.get(1).and_then(serde_json::Value::as_str) == Some(state))
        .collect();
    if lines.is_empty() {
        return Err(format!("the kit has no dialog state '{state}' (run `uw view dialogs` to list states)"));
    }
    if let Some(n) = want_index {
        if n >= lines.len() {
            return Err(format!(
                "dialog state '{state}' has {} Native line(s): write dialog.{state}[0] .. dialog.{state}[{}]",
                lines.len(),
                lines.len() - 1
            ));
        }
    }
    let mut out = String::new();
    if want_index.is_none() {
        // The whole state as one record (F10): a header naming the state and its `dialog.<state>[0..N]`
        // range, then every line under its own key.
        out.push_str(&format!(
            "dialog.{state} ({} line{}, dialog.{state}[0..{}])\n",
            lines.len(),
            if lines.len() == 1 { "" } else { "s" },
            lines.len()
        ));
    }
    for (n, fields) in lines.iter().enumerate() {
        if want_index.is_some_and(|want| want != n) {
            continue;
        }
        let speaker = fields.first().map(|v| v.to_string()).unwrap_or_else(|| "?".into());
        let text = fields.get(3).and_then(serde_json::Value::as_str).unwrap_or("");
        let next = fields.get(4).and_then(serde_json::Value::as_str).unwrap_or("");
        out.push_str(&format!("dialog.{state}[{n}]  ({speaker}) -> {next}\n"));
        out.push_str(&format!("  text: {text:?}\n"));
        if let Some(cond_raw) = fields.get(2).and_then(uw_decomp::parse_ops) {
            if !cond_raw.is_empty() {
                out.push_str("  when:\n");
                out.push_str(&render_ops(atlas, viewer, &cond_raw, "    "));
            }
        }
        if let Some(body_raw) = fields.get(5).and_then(uw_decomp::parse_ops) {
            if !body_raw.is_empty() {
                out.push_str("  body:\n");
                out.push_str(&render_ops(atlas, viewer, &body_raw, "    "));
                let jumps = menu_jumps(atlas, &body_raw);
                if !jumps.is_empty() {
                    // A consequence may leave the conversation for a menu instead of the next state.
                    out.push_str(&format!("  menu jumps: {}\n", jumps.join(", ")));
                }
            }
        }
    }
    Ok(out)
}

/// The `resolve_atlas_entry_checked` error of a `uw view` target (`cmd` hands the bare name, `camp#x`), with
/// the table prefix the user wrote: a bad `#` part must reach the user, never fall back to the first record.
fn entry_error(kind: &str, err: String) -> String {
    format!("{kind}.{err}")
}

/// Renders one Native menu (`menu.<name>`) as a whole record (F10): flags, text, mesh, the enter block
/// with the menus it jumps to, and every option under its key (`menu.<name>.<option>`) with the menus
/// its consequences jump to. `name` may carry the `#n` of a repeated name; a `#` part that is not a
/// whole number from 1 is an error here, never the first record of that name.
pub fn render_menu(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("menus") else {
        return Err("the atlas has no `menus` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("menu", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no menu '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("menu '{resolved}' has no record data in the atlas"));
    };
    let text = fields.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
    // The whole menu record (module_game_menus.py: id, flags, text, mesh, enter ops, options): the
    // flags and mesh were dropped before F10, so the view showed a record that was not all there.
    let flags = fields.get(1).map_or_else(|| "?".into(), |v| v.to_string());
    let mesh = fields.get(3).map_or_else(|| "?".into(), |v| v.to_string());
    let mut out = format!("menu.{resolved}\n  flags: {flags}\n  text: {text:?}\n  mesh: {mesh}\n");
    if let Some(enter_raw) = fields.get(4).and_then(uw_decomp::parse_ops) {
        if !enter_raw.is_empty() {
            out.push_str("  enter:\n");
            out.push_str(&render_ops(atlas, viewer, &enter_raw, "    "));
            let jumps = menu_jumps(atlas, &enter_raw);
            if !jumps.is_empty() {
                out.push_str(&format!("  jumps: {}\n", jumps.join(", ")));
            }
        }
    }
    if let Some(opts) = fields.get(5).and_then(value_list) {
        for opt in opts {
            let Some(parts) = value_list(opt) else {
                // Nothing of the record is hidden: an option the atlas does not read as a list is
                // shown as it is, instead of vanishing from the whole-record view.
                out.push_str(&format!("  ? unreadable option {opt}\n"));
                continue;
            };
            let opt_id = parts.first().and_then(serde_json::Value::as_str).unwrap_or("?");
            let opt_text = parts.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
            let body_raw = parts.get(3).and_then(uw_decomp::parse_ops);
            let jumps = body_raw.as_deref().map_or_else(Vec::new, |raw| menu_jumps(atlas, raw));
            out.push_str(&format!("  menu.{resolved}.{opt_id}  {opt_text:?}"));
            if !jumps.is_empty() {
                out.push_str(&format!(" -> {}", jumps.join(", ")));
            }
            out.push('\n');
            if let Some(cond_raw) = parts.get(1).and_then(uw_decomp::parse_ops) {
                if !cond_raw.is_empty() {
                    out.push_str("    when:\n");
                    out.push_str(&render_ops(atlas, viewer, &cond_raw, "      "));
                }
            }
            if let Some(body_raw) = body_raw {
                if !body_raw.is_empty() {
                    out.push_str("    body:\n");
                    out.push_str(&render_ops(atlas, viewer, &body_raw, "      "));
                }
            }
        }
    }
    Ok(out)
}

/// Renders one Native script (`script.<name>`); a `#n` part is checked like [`render_menu`]'s.
pub fn render_script(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("scripts") else {
        return Err("the atlas has no `scripts` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("script", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no script '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("script '{resolved}' has no record data in the atlas"));
    };
    let mut out = format!("script.{resolved}\n");
    if let Some(raw) = fields.get(1).and_then(uw_decomp::parse_ops) {
        out.push_str(&render_ops(atlas, viewer, &raw, "  "));
    }
    Ok(out)
}

/// Formats a trigger check-interval (a kit `ti_*` constant name when known, else the number/expr).
fn trigger_head_label(atlas: &Atlas, val: &serde_json::Value) -> String {
    let as_whole = |v: &serde_json::Value| -> Option<i64> {
        v.as_i64().or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && (f - f.trunc()).abs() < 1e-6)
                .map(|f| f as i64)
        })
    };
    if let Some(code) = as_whole(val) {
        if code < 0 {
            if let Some(c) = atlas.constants.iter().find(|c| {
                c.name.starts_with("ti_") && as_whole(&c.value) == Some(code)
            }) {
                return c.name.clone();
            }
        }
        return code.to_string();
    }
    if let Some(f) = val.as_f64() {
        return format!("{f}");
    }
    val.to_string()
}

/// Renders a list of `(check, body)` triggers (presentations, scene_props, items).
fn render_pair_triggers(
    atlas: &Atlas,
    viewer: &Viewer,
    triggers: &[serde_json::Value],
    out: &mut String,
) {
    for (idx, trig) in triggers.iter().enumerate() {
        let Some(parts) = value_list(trig) else { continue };
        let head = parts.first().map(|v| trigger_head_label(atlas, v)).unwrap_or_else(|| format!("#{idx}"));
        out.push_str(&format!("  trigger[{idx}] ({head}):\n"));
        if let Some(body) = parts.get(1).and_then(uw_decomp::parse_ops) {
            if !body.is_empty() {
                out.push_str(&render_ops(atlas, viewer, &body, "    "));
            }
        }
    }
}

/// Renders one Native presentation (`presentation.<name>`): flags, background mesh, and triggers.
pub fn render_presentation(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("presentations") else {
        return Err("the atlas has no `presentations` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("presentation", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no presentation '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("presentation '{resolved}' has no record data in the atlas"));
    };
    let flags = fields.get(1).map_or_else(|| "?".into(), |v| v.to_string());
    let mesh = fields.get(2).map_or_else(|| "?".into(), |v| v.to_string());
    let mut out = format!("presentation.{resolved}\n  flags: {flags}\n  mesh: {mesh}\n");
    if let Some(triggers) = fields.get(3).and_then(value_list) {
        render_pair_triggers(atlas, viewer, triggers, &mut out);
    }
    Ok(out)
}

/// Renders one Native mission template (`mission_template.<name>`): flags, type, spawn count, triggers.
pub fn render_mission_template(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("mission_templates") else {
        return Err("the atlas has no `mission_templates` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("mission_template", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no mission_template '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("mission_template '{resolved}' has no record data in the atlas"));
    };
    let flags = fields.get(1).map_or_else(|| "?".into(), |v| v.to_string());
    let mtype = fields.get(2).map_or_else(|| "?".into(), |v| v.to_string());
    let description = fields.get(3).and_then(serde_json::Value::as_str).unwrap_or("");
    let spawns = fields.get(4).and_then(value_list).map_or(0, Vec::len);
    let mut out = format!(
        "mission_template.{resolved}\n  flags: {flags}\n  mission_type: {mtype}\n  \
         description: {description:?}\n  spawn_records: {spawns}\n"
    );
    if let Some(triggers) = fields.get(5).and_then(value_list) {
        for (idx, trig) in triggers.iter().enumerate() {
            let Some(parts) = value_list(trig) else { continue };
            let check = parts.first().map(|v| trigger_head_label(atlas, v)).unwrap_or_else(|| "?".into());
            let delay = parts.get(1).map(|v| v.to_string()).unwrap_or_else(|| "0".into());
            let rearm = parts.get(2).map(|v| v.to_string()).unwrap_or_else(|| "0".into());
            out.push_str(&format!("  trigger[{idx}] ({check}, delay={delay}, rearm={rearm}):\n"));
            if let Some(cond) = parts.get(3).and_then(uw_decomp::parse_ops) {
                if !cond.is_empty() {
                    out.push_str("    when:\n");
                    out.push_str(&render_ops(atlas, viewer, &cond, "      "));
                }
            }
            if let Some(body) = parts.get(4).and_then(uw_decomp::parse_ops) {
                if !body.is_empty() {
                    out.push_str("    body:\n");
                    out.push_str(&render_ops(atlas, viewer, &body, "      "));
                }
            }
        }
    }
    Ok(out)
}

/// Renders one Native scene prop (`scene_prop.<name>`): flags, mesh, physics mesh, and triggers.
pub fn render_scene_prop(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("scene_props") else {
        return Err("the atlas has no `scene_props` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("scene_prop", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no scene_prop '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("scene_prop '{resolved}' has no record data in the atlas"));
    };
    let flags = fields.get(1).map_or_else(|| "?".into(), |v| v.to_string());
    let mesh = fields.get(2).and_then(serde_json::Value::as_str).unwrap_or("?");
    let phys = fields.get(3).and_then(serde_json::Value::as_str).unwrap_or("?");
    let mut out = format!("scene_prop.{resolved}\n  flags: {flags}\n  mesh: {mesh:?}\n  physics: {phys:?}\n");
    if let Some(triggers) = fields.get(4).and_then(value_list) {
        render_pair_triggers(atlas, viewer, triggers, &mut out);
    }
    Ok(out)
}

/// Loads every record schema (`kit-meta/records/*.toml`) once per process: the embedded kit set,
/// overlaid with the folder found in this or a parent folder when one exists (the same lookup
/// `uw new` uses). Cached because LSP hover asks for one view per Native record.
fn record_schemas() -> Result<&'static [Schema], String> {
    static SCHEMAS: std::sync::OnceLock<Result<Vec<Schema>, String>> = std::sync::OnceLock::new();
    let loaded = SCHEMAS.get_or_init(|| {
        let mut by_table: BTreeMap<String, Schema> = BTreeMap::new();
        for schema in crate::embedded_meta::load_builtin_schemas()? {
            by_table.insert(schema.table.clone(), schema);
        }
        if let Some(dir) = crate::roundtrip::find_schemas() {
            for schema in crate::roundtrip::load_schemas(&dir)? {
                by_table.insert(schema.table.clone(), schema);
            }
        }
        Ok(by_table.into_values().collect())
    });
    loaded.as_deref().map_err(Clone::clone)
}

/// Finds a record schema by its record word (`troop`, `scene_prop`, ...) or table name
/// (`troops`, `animations`, ...). The party aliases (`town`, `castle`, `village`) name the same
/// record kind as `party`, matching the `new`/`override` record grammar.
fn schema_for_kind<'a>(schemas: &'a [Schema], kind: &str) -> Option<&'a Schema> {
    let want = match kind {
        "town" | "castle" | "village" => "party",
        other => other,
    };
    schemas.iter().find(|schema| schema.kind == want || schema.table == want)
}

fn record_schema(kind: &str) -> Result<Option<Schema>, String> {
    Ok(schema_for_kind(record_schemas()?, kind).cloned())
}

/// Resolves one record target (`<kind>.<name>[#n]`) with the same checked `#n` rules the
/// `override` grammar uses: a bad occurrence part is an error, never the first record.
fn resolve_record_entry<'a>(
    atlas: &'a Atlas,
    schema: &Schema,
    name: &str,
) -> Result<(String, &'a uw_atlas::Entry), String> {
    let Some(table) = atlas.tables.get(&schema.table) else {
        return Err(format!("the atlas has no `{}` table", schema.table));
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error(&schema.kind, err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no {} '{name}'", schema.kind));
    };
    Ok((resolved, entry))
}

/// The header line of a record view: `<kind>.<resolved>`, then the table/index, kit source line
/// and how many schema fields the record carries.
fn record_header(
    atlas: &Atlas,
    schema: &Schema,
    resolved: &str,
    entry: &uw_atlas::Entry,
    present: usize,
) -> String {
    let mut meta = vec![format!("{} #{}", schema.table, entry.index)];
    if let Some(table) = atlas.tables.get(&schema.table) {
        let module = table.module.trim_end_matches(".py");
        if !module.is_empty() {
            meta.push(match entry.line {
                Some(line) => format!("{module}.py:{line}"),
                None => format!("{module}.py"),
            });
        }
    }
    meta.push(format!("{present}/{} fields", schema.fields.len()));
    format!("{}.{}  ({})", schema.kind, resolved, meta.join(", "))
}

/// Renders one resolved record entry through its schema: typed values (named flags, decoded
/// packed fields, related record ids), one `field: value` line each, plus the tail the caller
/// adds for operation fields (`triggers`, `operations`). Missing trailing or empty fields stay
/// visible through the header count and the `absent fields:` line; extra values print as
/// `field_<n>` and are never dropped.
fn render_resolved_record(
    atlas: &Atlas,
    schema: &Schema,
    resolved: &str,
    entry: &uw_atlas::Entry,
    skip_fields: &[&str],
    extra: Option<&mut dyn FnMut(&uw_atlas::Entry, &mut String)>,
) -> Result<String, String> {
    let Some(values) = value_list(&entry.value) else {
        return Err(format!("{} '{resolved}' has no record data in the atlas", schema.kind));
    };
    let mut out = format!("{}\n", record_header(atlas, schema, resolved, entry, values.len()));
    let printed = records::print_with_blocks(atlas, schema, entry, &[], &mut |_| {
        unreachable!("no block paths are given, so no block is printed")
    });
    let mut lines = printed.lines();
    let _record_head = lines.next();
    let mut field_lines: Vec<&str> = lines.collect();
    if field_lines.last() == Some(&"}") {
        field_lines.pop();
    }
    for line in field_lines {
        let Some(body) = line.strip_prefix("  ") else {
            // Keep anything unexpected visible rather than dropping record text.
            out.push_str("  ");
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let (field, value) = body.split_once(' ').unwrap_or((body, ""));
        if skip_fields.contains(&field) {
            continue;
        }
        if value.is_empty() {
            out.push_str(&format!("  {field}:\n"));
        } else {
            out.push_str(&format!("  {field}: {value}\n"));
        }
    }
    if values.len() < schema.fields.len() {
        let absent: Vec<&str> =
            schema.fields[values.len()..].iter().map(|field| field.name.as_str()).collect();
        out.push_str(&format!("  absent fields: {}\n", absent.join(", ")));
    }
    if let Some(extra) = extra {
        extra(entry, &mut out);
    }
    Ok(out)
}

/// Renders one Native item (`item.<name>`) through the `items` record schema, with its triggers
/// rendered as core-language blocks (if any).
pub fn render_item(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let schema = record_schema("item")?
        .ok_or_else(|| "no record schema for `item` (kit-meta/records/items.toml)".to_owned())?;
    let (resolved, entry) = resolve_record_entry(atlas, &schema, name)?;
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("item '{resolved}' has no record data in the atlas"));
    };
    let triggers_are_list = fields.get(8).and_then(value_list).is_some();
    let skip: &[&str] = if triggers_are_list { &["triggers"] } else { &[] };
    let mut extra = |entry: &uw_atlas::Entry, out: &mut String| {
        if let Some(triggers) =
            value_list(&entry.value).and_then(|f| f.get(8)).and_then(value_list)
        {
            render_pair_triggers(atlas, viewer, triggers, out);
        }
    };
    render_resolved_record(atlas, &schema, &resolved, entry, skip, Some(&mut extra))
}

/// Renders one Native tableau material (`tableau_material.<name>`) through the
/// `tableau_materials` record schema, with its operation block rendered as a core-language block.
pub fn render_tableau_material(
    atlas: &Atlas,
    viewer: &Viewer,
    name: &str,
) -> Result<String, String> {
    let schema = record_schema("tableau_material")?.ok_or_else(|| {
        "no record schema for `tableau_material` (kit-meta/records/tableau_materials.toml)"
            .to_owned()
    })?;
    let (resolved, entry) = resolve_record_entry(atlas, &schema, name)?;
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("tableau_material '{resolved}' has no record data in the atlas"));
    };
    let ops_are_block = fields.get(9).and_then(uw_decomp::parse_ops).is_some();
    let skip: &[&str] = if ops_are_block { &["operations"] } else { &[] };
    let mut extra = |entry: &uw_atlas::Entry, out: &mut String| {
        if let Some(ops) =
            value_list(&entry.value).and_then(|f| f.get(9)).and_then(uw_decomp::parse_ops)
        {
            out.push_str(&render_ops(atlas, viewer, &ops, "  "));
        }
    };
    render_resolved_record(atlas, &schema, &resolved, entry, skip, Some(&mut extra))
}

/// Renders one Native simple trigger (`simple_trigger.<index>`).
pub fn render_simple_trigger(atlas: &Atlas, viewer: &Viewer, idx_str: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("simple_triggers") else {
        return Err("the atlas has no `simple_triggers` table".into());
    };
    let idx = idx_str
        .parse::<usize>()
        .map_err(|_| format!("simple_trigger.{idx_str}: index must be a whole number from 0"))?;
    let Some(entry) = table.entries.get(idx) else {
        return Err(format!("simple_triggers has {} entries (0..{})", table.entries.len(), table.entries.len()));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("simple_trigger.{idx} has no record data"));
    };
    let interval = fields.first().map(|v| trigger_head_label(atlas, v)).unwrap_or_else(|| "?".into());
    let mut out = format!("simple_trigger.{idx} (interval={interval})\n");
    if let Some(body) = fields.get(1).and_then(uw_decomp::parse_ops) {
        out.push_str(&render_ops(atlas, viewer, &body, "  "));
    }
    Ok(out)
}

/// Renders one Native map trigger (`trigger.<index>`).
pub fn render_trigger(atlas: &Atlas, viewer: &Viewer, idx_str: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("triggers") else {
        return Err("the atlas has no `triggers` table".into());
    };
    let idx = idx_str
        .parse::<usize>()
        .map_err(|_| format!("trigger.{idx_str}: index must be a whole number from 0"))?;
    let Some(entry) = table.entries.get(idx) else {
        return Err(format!("triggers has {} entries (0..{})", table.entries.len(), table.entries.len()));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("trigger.{idx} has no record data"));
    };
    let check = fields.first().map(|v| trigger_head_label(atlas, v)).unwrap_or_else(|| "?".into());
    let delay = fields.get(1).map(|v| v.to_string()).unwrap_or_else(|| "0".into());
    let rearm = fields.get(2).map(|v| v.to_string()).unwrap_or_else(|| "0".into());
    let mut out = format!("trigger.{idx} (check={check}, delay={delay}, rearm={rearm})\n");
    if let Some(cond) = fields.get(3).and_then(uw_decomp::parse_ops) {
        if !cond.is_empty() {
            out.push_str("  when:\n");
            out.push_str(&render_ops(atlas, viewer, &cond, "    "));
        }
    }
    if let Some(body) = fields.get(4).and_then(uw_decomp::parse_ops) {
        if !body.is_empty() {
            out.push_str("  body:\n");
            out.push_str(&render_ops(atlas, viewer, &body, "    "));
        }
    }
    Ok(out)
}

fn unsupported_target(target: &str) -> String {
    format!(
        "uw view: unsupported target '{target}' (try `dialogs`, `dialog.<state>`, `menu.<name>`, \
         `script.<name>`, `presentation.<name>`, `mission_template.<name>`, `scene_prop.<name>`, \
         `item.<name>`, `tableau_material.<name>`, `simple_trigger.<n>`, `trigger.<n>`, or a record \
         block `<kind>.<name>` such as `troop.player`, `faction.kingdom_1`, `party.town_6`, \
         `party_template.hero_party`, `quest.deliver_message`, `scene.random_scene`, `skill.trade`, \
         `sound.click`, `string.no_string`, `map_icon.player`, `mesh.pic_bandits`, `track.bogus`, \
         `particle_system.game_rain`, `postfx_param.default`, `animation.stand`, `info_page.morale`, \
         or `skin.man`)"
    )
}

/// Dispatches any `uw view <target>` path to its full Native record renderer.
pub fn render_target(atlas: &Atlas, viewer: &Viewer, target: &str) -> Result<String, String> {
    if target == "dialogs" {
        render_dialog_states(atlas)
    } else if let Some(spec) = target.strip_prefix("dialog.") {
        render_dialog(atlas, viewer, spec)
    } else if let Some(name) = target.strip_prefix("menu.") {
        render_menu(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("script.") {
        render_script(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("presentation.") {
        render_presentation(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("mission_template.") {
        render_mission_template(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("scene_prop.") {
        render_scene_prop(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("item.") {
        render_item(atlas, viewer, name)
    } else if let Some(name) = target.strip_prefix("tableau_material.") {
        render_tableau_material(atlas, viewer, name)
    } else if let Some(idx) = target.strip_prefix("simple_trigger.") {
        render_simple_trigger(atlas, viewer, idx)
    } else if let Some(idx) = target.strip_prefix("trigger.") {
        render_trigger(atlas, viewer, idx)
    } else if let Some((prefix, name)) = target.split_once('.') {
        let schemas = record_schemas()?;
        let Some(schema) = schema_for_kind(schemas, prefix) else {
            return Err(unsupported_target(target));
        };
        let (resolved, entry) = resolve_record_entry(atlas, schema, name)?;
        render_resolved_record(atlas, schema, &resolved, entry, &[], None)
    } else {
        Err(unsupported_target(target))
    }
}

/// Prints one [`VerifyReport`] (F11): corpus size, written/verified/mismatched at operation level,
/// the fully written blocks at block level, and the most often left/mismatched operations.
fn print_verify_report(source: &str, report: &VerifyReport, top: usize) {
    println!("uw view --verify (F11): written view lines recompiled, operation lists compared");
    println!("source: {source}");
    println!(
        "blocks: {} examined, {} fully written, {} recompiled identical ({:.1}% of fully written)",
        report.blocks,
        report.full_blocks,
        report.full_verified,
        percent(report.full_verified, report.full_blocks)
    );
    println!(
        "operations: {} total, {} written, {} verified identical ({:.1}% of written), {} mismatched",
        report.ops,
        report.written,
        report.verified,
        percent(report.verified, report.written),
        report.mismatched_total()
    );
    fn ranked<'a>(map: &'a BTreeMap<String, usize>) -> Vec<(&'a String, &'a usize)> {
        let mut list: Vec<(&String, &usize)> = map.iter().collect();
        list.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        list
    }
    if !report.mismatched.is_empty() {
        println!("written lines that did not come back identical, by operation:");
        for (name, count) in ranked(&report.mismatched).into_iter().take(top) {
            println!("  {count:>6}  {name}");
        }
    }
    if !report.left.is_empty() {
        println!("most often left in the kit's form:");
        for (name, count) in ranked(&report.left).into_iter().take(top) {
            println!("  {count:>6}  {name}");
        }
    }
    if !report.skipped_files.is_empty() {
        println!("skipped files (could not be parsed):");
        for file in &report.skipped_files {
            println!("  {file}");
        }
    }
    if !report.samples.is_empty() {
        println!("sample mismatches (first per operation):");
        for sample in report.samples.values() {
            println!("  {sample}");
        }
    }
    if !report.block_samples.is_empty() {
        println!("block mismatches (first differing operation):");
        for sample in &report.block_samples {
            println!("  {sample}");
        }
    }
}

/// `uw view [<target>] [--atlas <atlas.json>] [--top N] [--verify [--txt <folder>] [--limit N]]`:
/// - `--verify`: recompile every written view line over the corpus (the atlas blocks, or a compiled
///   `.txt` mod folder with `--txt`) and compare operation lists; exits non-zero on any mismatch
/// - no target: operation coverage measure across all tables
/// - `dialogs`: list dialog states with `dialog.<state>[0..N]` keys
/// - `dialog.<state>` / `dialog.<state>[n]`: show a whole Native dialog state (or one line) with its
///   `dialog.<state>[n]` keys
/// - `menu.<name>`: show one whole Native menu (flags, text, mesh, enter block and jumps, every option)
/// - `script.<name>`: show one Native script
pub fn cmd(args: &[String]) -> Result<(), String> {
    let mut atlas_arg = None;
    let mut top = 20usize;
    let mut verify = false;
    let mut measure_all = false;
    let mut out: Option<std::path::PathBuf> = None;
    let mut txt_folder: Option<std::path::PathBuf> = None;
    let mut limit: Option<usize> = None;
    let mut target: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--atlas" => match it.next() {
                Some(p) => atlas_arg = Some(std::path::PathBuf::from(p)),
                None => return Err("--atlas needs a path".to_owned()),
            },
            "--verify" => verify = true,
            "--measure" => measure_all = true,
            "--out" => match it.next() {
                Some(p) => out = Some(std::path::PathBuf::from(p)),
                None => return Err("--out needs a file".to_owned()),
            },
            "--txt" => match it.next() {
                Some(p) => txt_folder = Some(std::path::PathBuf::from(p)),
                None => return Err("--txt needs a compiled mod folder".to_owned()),
            },
            "--limit" => {
                limit = Some(it.next().and_then(|n| n.parse().ok()).ok_or("--limit needs a number")?)
            }
            "--top" => top = it.next().and_then(|n| n.parse().ok()).ok_or("--top needs a number")?,
            other if other.starts_with('-') => return Err(format!("uw view: unknown argument '{other}'")),
            other => {
                if target.is_some() {
                    return Err(format!("uw view: unexpected argument '{other}' (give one target like `dialog.start` or `menu.camp`)"));
                }
                target = Some(other.to_owned());
            }
        }
    }
    let path = crate::atlas_path(atlas_arg)?;
    let atlas = Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    if measure_all {
        return crate::readable::measure(&atlas, out.as_deref());
    }
    let viewer = Viewer::new();
    // INTEGRATOR WIRE POINT (SAL-B09/F11): `uw view` is already dispatched to this `cmd` in
    // main.rs, so `--verify` needs no new wiring there — at most one USAGE line in main.rs.
    if verify {
        if let Some(target) = target {
            return Err(format!(
                "uw view --verify takes no target ('{target}'); it verifies the whole corpus \
                 (options: `--atlas <p>`, `--txt <folder>`, `--limit N`)"
            ));
        }
        let data = uw_core::lower::CoreData::builtin().map_err(|e| e.to_string())?;
        let (source, report) = match &txt_folder {
            Some(folder) => (
                format!("txt folder {}", folder.display()),
                verify_txt_folder(&atlas, &viewer, &data, folder, limit)?,
            ),
            None => (
                "atlas blocks (Native)".to_owned(),
                verify_atlas(&atlas, &viewer, &data, limit),
            ),
        };
        print_verify_report(&source, &report, top);
        let bad_lines = report.mismatched_total();
        let bad_blocks = report.full_mismatched();
        if bad_lines > 0 || bad_blocks > 0 {
            return Err(format!(
                "uw view --verify: {bad_lines} written line(s) and {bad_blocks} block(s) did not come back identical (see the report above)"
            ));
        }
        return Ok(());
    }
    if txt_folder.is_some() || limit.is_some() {
        return Err("uw view: --txt and --limit go with --verify".to_owned());
    }
    if let Some(target) = target {
        let rendered = render_target(&atlas, &viewer, &target)?;
        print!("{rendered}");
        return Ok(());
    }
    let m = measure(&atlas, &viewer);
    let (mut written, mut total) = (0, 0);
    let (mut full_blocks, mut total_blocks) = (0, 0);
    println!("Native operations the core language writes (F2 block-based, read-only view):");
    for (table, (w, t)) in &m.tables {
        written += w;
        total += t;
        let (fb, tb) = m.blocks.get(table).copied().unwrap_or((0, 0));
        full_blocks += fb;
        total_blocks += tb;
        println!(
            "  {table:<20} {w:>6}/{t:<6} {:>5.1}%   blocks {fb:>4}/{tb:<4} ({:>5.1}%)",
            percent(*w, *t),
            percent(fb, tb)
        );
    }
    println!(
        "  {:<20} {written:>6}/{total:<6} {:>5.1}%   blocks {full_blocks:>4}/{total_blocks:<4} ({:>5.1}%)",
        "all",
        percent(written, total),
        percent(full_blocks, total_blocks)
    );
    let mut left: Vec<(&String, &usize)> = m.left.iter().collect();
    left.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("most often left in the kit's form:");
    for (name, count) in left.into_iter().take(top) {
        println!("  {count:>6}  {name}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The atlas encodes registers as `reg0 + N` (`72057594037927936 + N`); those operands
    /// decode to `Arg::Reg` (so a register destination is a place and a register operand
    /// reads `regN`), while neighbouring integers stay plain numbers.
    #[test]
    fn register_codes_decode_to_registers() {
        let raw = |args: Vec<RawArg>| RawOp { code: 0, args };
        let decoded = core_args(&raw(vec![
            RawArg::Int(REG0_CODE),
            RawArg::Int(REG0_CODE + 3),
            RawArg::Int(REG0_CODE + 63),
            RawArg::Int(REG0_CODE + 64),
            RawArg::Int(REG0_CODE - 1),
            RawArg::Int(5),
            RawArg::Str(":x".into()),
        ]));
        assert_eq!(
            decoded,
            vec![
                Arg::Reg(0),
                Arg::Reg(3),
                Arg::Reg(63),
                Arg::Int(REG0_CODE + 64),
                Arg::Int(REG0_CODE - 1),
                Arg::Int(5),
                Arg::Local(":x".into()),
            ]
        );
    }

    /// Line samples keep the first reason per operation name (counts still increment), so
    /// early blocks cannot crowd out later operations' mismatch reasons.
    #[test]
    fn mismatch_samples_keep_the_first_per_operation() {
        let mut report = VerifyReport::default();
        note_mismatch(&mut report, "assign", "first".into());
        note_mismatch(&mut report, "assign", "second".into());
        note_mismatch(&mut report, "val_add", "other".into());
        assert_eq!(report.mismatched.get("assign"), Some(&2));
        assert_eq!(report.samples.get("assign").map(String::as_str), Some("first"));
        assert_eq!(report.samples.get("val_add").map(String::as_str), Some("other"));
        assert_eq!(report.samples.len(), 2);
    }

    /// Recompiled view text is an in-memory synthetic file: its diagnostics name `main.uw`
    /// directly, never a `features/` folder the project may not have.
    #[test]
    fn recompile_diagnostics_do_not_assume_a_features_folder() {
        let atlas = Atlas::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/atlas_coverage.json"
        ))
        .expect("fixture atlas");
        let data = uw_core::lower::CoreData::builtin().expect("builtin CoreData");
        let err = recompile(&atlas, &data, "  let = =").unwrap_err();
        assert!(err.contains("main.uw:2:"), "{err}");
        assert!(!err.contains("features/"), "{err}");
    }

    #[test]
    fn render_target_supports_presentations_mission_templates_props_and_triggers() {
        let json = r#"{
            "schema": 1,
            "ops": [
                {"name": "assign", "code": 2133, "line": null, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true}
            ],
            "hooks": [],
            "ranges": [],
            "constants": [
                {"name": "ti_on_presentation_load", "value": -60.0, "module": "header_triggers", "line": 1}
            ],
            "globals": ["g_x"],
            "tables": {
                "presentations": {
                    "module": "module_presentations",
                    "var": "presentations",
                    "entries": [
                        {"index": 0, "name": "demo_prsnt", "id": "prsnt_demo_prsnt", "value": ["demo_prsnt", 1, 53, [[-60.0, [[2133, "$g_x", 7]]]]]}
                    ]
                },
                "simple_triggers": {
                    "module": "module_simple_triggers",
                    "var": "simple_triggers",
                    "entries": [
                        {"index": 0, "name": null, "id": null, "value": [24.0, [[2133, "$g_x", 9]]]}
                    ]
                }
            }
        }"#;
        let atlas = Atlas::from_str(json).expect("synthetic atlas");
        let viewer = Viewer::new();
        let prsnt = render_target(&atlas, &viewer, "presentation.demo_prsnt").expect("presentation view");
        assert!(prsnt.contains("presentation.demo_prsnt"), "got:\n{prsnt}");
        assert!(prsnt.contains("ti_on_presentation_load"), "got:\n{prsnt}");
        assert!(prsnt.contains("global.g_x = 7"), "got:\n{prsnt}");

        let trig = render_target(&atlas, &viewer, "simple_trigger.0").expect("simple_trigger view");
        assert!(trig.contains("simple_trigger.0 (interval=24)"), "got:\n{trig}");
        assert!(trig.contains("global.g_x = 9"), "got:\n{trig}");
    }

    fn test_constants() -> serde_json::Value {
        serde_json::json!([
            {"name": "itp_type_one_handed_wpn", "value": 2, "module": "header_items", "line": 14},
            {"name": "itp_primary", "value": 4194304, "module": "header_items", "line": 63},
            {"name": "itp_secondary", "value": 8388608, "module": "header_items", "line": 64},
            {"name": "itp_attach_armature", "value": 3840, "module": "header_items", "line": 42},
            {"name": "itp_attachment_mask", "value": 3840, "module": "header_items", "line": 43},
            {"name": "itcf_thrust_onehanded", "value": 1, "module": "header_items", "line": 279},
            {"name": "itcf_shoot_mask", "value": 1044480, "module": "header_items", "line": 304},
            {"name": "itcf_carry_mask", "value": 34091302912i64, "module": "header_items", "line": 314},
            {"name": "itcf_reload_mask", "value": 1030792151040i64, "module": "header_items", "line": 346},
            {"name": "imodbit_tattered", "value": 2097152, "module": "header_item_modifiers", "line": 67},
            {"name": "imodbit_thick", "value": 33554432, "module": "header_item_modifiers", "line": 71},
            {"name": "tf_male", "value": 0, "module": "header_troops", "line": 10},
            {"name": "ai_bhvr_hold", "value": 0, "module": "header_parties", "line": 52},
            {"name": "sf_base_att_str", "value": 0, "module": "header_skills", "line": 1},
            {"name": "ti_on_item_wielded", "value": -1, "module": "header_triggers", "line": 1}
        ])
    }

    fn sample_atlas() -> Atlas {
        // Sample record values follow the kit layouts (module_troops.py, module_factions.py,
        // module_parties.py, module_party_templates.py, module_items.py, module_quests.py,
        // module_skills.py) and the real Native shapes, so the real schemas decode every part.
        let troop_attributes = 7u64 | (5 << 8) | (4 << 16) | (6 << 24) | (10 << 32);
        let troop_proficiencies = 60u64 | (70 << 10) | (80 << 20);
        let troop_skills = 2u64 | (3 << 4);
        let item_flags = 0x2u64 | 0x400000 | 0x800000;
        let item_stats = (6u64 << 24) | (16u64 << 50) | (2u64 << 58);
        let item_modifiers = 0x200000u64 | 0x2000000;
        use serde_json::json;
        let ops = json!([
            {"name": "assign", "code": 2133, "line": 1, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true}
        ]);
        let constants = test_constants();
        let troops = json!({
            "module": "module_troops", "var": "troops", "id_file": "ID_troops",
            "id_prefix": "trp_", "ref_tag": "trp",
            "entries": [{
                "index": 0, "name": "swadian_recruit", "id": "trp_swadian_recruit",
                "dup": null, "line": 354,
                "value": {"list": [
                    "swadian_recruit", "Swadian Recruit", "Swadian Recruits", 0, 0, 0, 0,
                    {"list": [0]}, troop_attributes, troop_proficiencies, troop_skills,
                    0, 0, "", 0, 0
                ]}
            }]
        });
        let factions = json!({
            "module": "module_factions", "var": "factions", "id_file": "ID_factions",
            "id_prefix": "fac_", "ref_tag": "fac",
            "entries": [{
                "index": 0, "name": "kingdom_1", "id": "fac_kingdom_1",
                "dup": null, "line": 44,
                "value": ["kingdom_1", "Kingdom of Swadia", 0, 0.9,
                          {"list": [["outlaws", -0.05]]}, {"list": []}, 15628100]
            }]
        });
        let map_icons = json!({
            "module": "module_map_icons", "var": "map_icons", "id_file": "ID_map_icons",
            "id_prefix": "icon_", "ref_tag": "icon",
            "entries": [{
                "index": 0, "name": "player", "id": "icon_player",
                "dup": null, "line": 24,
                "value": ["player", 0, "player", 0.15, 0, 0.15, 0.173, 0]
            }]
        });
        let parties = json!({
            "module": "module_parties", "var": "parties", "id_file": "ID_parties",
            "id_prefix": "p_", "ref_tag": "p",
            "entries": [{
                "index": 0, "name": "town_6", "id": "p_town_6",
                "dup": null, "line": 82,
                "value": ["town_6", "Praven", 0, 0, 0, 0, 72, 0, 0,
                          [10, 20], {"list": []}, 155]
            }]
        });
        let party_templates = json!({
            "module": "module_party_templates", "var": "party_templates",
            "id_file": "ID_party_templates", "id_prefix": "pt_", "ref_tag": "pt",
            "entries": [{
                "index": 0, "name": "hero_party", "id": "pt_hero_party",
                "dup": null, "line": 31,
                "value": ["hero_party", "Hero Party", 0, 0, 0, 72, {"list": []}]
            }]
        });
        let items = json!({
            "module": "module_items", "var": "items", "id_file": "ID_items",
            "id_prefix": "itm_", "ref_tag": "itm",
            "entries": [{
                "index": 0, "name": "practice_sword", "id": "itm_practice_sword",
                "dup": null, "line": 74,
                "value": {"list": [
                    "practice_sword", "Practice Sword",
                    {"list": [["practice_sword", 0]]}, item_flags, 1, 3, item_stats,
                    item_modifiers,
                    {"list": [[-1, {"list": [[2133, "$g_x", 7]]}]]},
                    {"list": [0]}
                ]}
            }]
        });
        let quests = json!({
            "module": "module_quests", "var": "quests", "id_file": "ID_quests",
            "id_prefix": "qst_", "ref_tag": "qst",
            "entries": [{
                "index": 0, "name": "deliver_message", "id": "qst_deliver_message",
                "dup": null, "line": 15,
                "value": ["deliver_message", "Deliver Message to {s13}", 0, "Bring the message."]
            }]
        });
        let skills = json!({
            "module": "module_skills", "var": "skills", "id_file": "ID_skills",
            "id_prefix": "skl_", "ref_tag": "skl",
            "entries": [{
                "index": 0, "name": "trade", "id": "skl_trade",
                "dup": null, "line": 42,
                "value": ["trade", "Trade", 0, 10, "Trade goods better."]
            }]
        });
        let json = json!({
            "schema": 1,
            "kit_hash": "view-records",
            "ops": ops,
            "hooks": [],
            "ranges": [],
            "constants": constants,
            "tables": {
                "troops": troops,
                "factions": factions,
                "map_icons": map_icons,
                "parties": parties,
                "party_templates": party_templates,
                "items": items,
                "quests": quests,
                "skills": skills
            }
        });
        Atlas::from_str(&json.to_string()).expect("sample records atlas")
    }

    #[test]
    fn renders_record_tables_with_typed_fields_and_relations() {
        let atlas = sample_atlas();
        let viewer = Viewer::new();

        let troop = render_target(&atlas, &viewer, "troop.swadian_recruit").expect("troop view");
        assert!(
            troop.starts_with("troop.swadian_recruit  (troops #0, module_troops.py:354, 16/16 fields)\n"),
            "got:\n{troop}"
        );
        assert!(troop.contains("  name: \"Swadian Recruit\"\n"), "got:\n{troop}");
        assert!(troop.contains("  troop_flags: [tf_male]\n"), "got:\n{troop}");
        assert!(troop.contains("  scene: {site none, entry 0}\n"), "got:\n{troop}");
        assert!(troop.contains("  faction: fac_kingdom_1\n"), "got:\n{troop}");
        assert!(troop.contains("  inventory: [itm_practice_sword]\n"), "got:\n{troop}");
        assert!(
            troop.contains("  attributes: {strength 7, agility 5, intelligence 4, charisma 6, level 10, rest 0}\n"),
            "got:\n{troop}"
        );
        assert!(
            troop.contains("  weapon_proficiencies: {one_handed 60, two_handed 70, polearm 80,"),
            "got:\n{troop}"
        );
        assert!(troop.contains("  skills: {trade 2, leadership 3, prisoner_management 0,"), "got:\n{troop}");
        assert!(troop.contains("  troop_image: \"\"\n"), "got:\n{troop}");
        assert!(troop.contains("  upgrade_1: none\n"), "got:\n{troop}");
        assert!(!troop.contains("absent fields"), "complete record names no absent field:\n{troop}");

        let faction = render_target(&atlas, &viewer, "faction.kingdom_1").expect("faction view");
        assert!(faction.starts_with("faction.kingdom_1  (factions #0, module_factions.py:44, 7/7 fields)\n"));
        assert!(faction.contains("  name: \"Kingdom of Swadia\"\n"), "got:\n{faction}");
        assert!(faction.contains("  faction_flags: {always_hide_label 0, max_player_rating 0}\n"), "got:\n{faction}");
        assert!(faction.contains("  relations: [(outlaws, -0.05)]\n"), "got:\n{faction}");
        assert!(faction.contains("  ranks: []\n"), "got:\n{faction}");

        let party = render_target(&atlas, &viewer, "party.town_6").expect("party view");
        assert!(party.contains("  party_flags: {icon icon_player, flags [], carry_goods 0, carry_gold 0}\n"), "got:\n{party}");
        assert!(party.contains("  menu: none\n"), "got:\n{party}");
        assert!(party.contains("  party_template: none\n"), "got:\n{party}");
        assert!(party.contains("  faction: fac_kingdom_1\n"), "got:\n{party}");
        assert!(party.contains("  personality: {courage 8, aggressiveness 4, banditness 0}\n"), "got:\n{party}");
        assert!(party.contains("  ai_behavior: [ai_bhvr_hold]\n"), "got:\n{party}");
        assert!(party.contains("  initial_coordinates: (10, 20)\n"), "got:\n{party}");
        assert!(party.contains("  stacks: []\n"), "got:\n{party}");
        // The party aliases of the record grammar name the same record and print the canonical kind.
        for alias in ["town.town_6", "castle.town_6", "village.town_6"] {
            let aliased = render_target(&atlas, &viewer, alias).expect("party alias view");
            assert_eq!(aliased, party, "alias {alias}");
        }

        let pt = render_target(&atlas, &viewer, "party_template.hero_party").expect("party template view");
        assert!(pt.contains("  party_flags: {icon icon_player, flags [], carry_goods 0, carry_gold 0}\n"), "got:\n{pt}");
        assert!(pt.contains("  faction: fac_kingdom_1\n"), "got:\n{pt}");
        assert!(pt.contains("  personality: {courage 8, aggressiveness 4, banditness 0}\n"), "got:\n{pt}");
        assert!(pt.contains("  stacks: []\n"), "got:\n{pt}");

        let item = render_target(&atlas, &viewer, "item.practice_sword").expect("item view");
        assert!(item.starts_with("item.practice_sword  (items #0, module_items.py:74, 10/10 fields)\n"), "got:\n{item}");
        assert!(item.contains("  name: \"Practice Sword\"\n"), "got:\n{item}");
        assert!(item.contains("  meshes: [(practice_sword, 0)]\n"), "got:\n{item}");
        assert!(
            item.contains("  item_flags: [itp_type_one_handed_wpn, itp_primary, itp_secondary]\n"),
            "got:\n{item}"
        );
        assert!(item.contains("  item_capabilities: [itcf_thrust_onehanded]\n"), "got:\n{item}");
        assert!(item.contains("  value: 3\n"), "got:\n{item}");
        assert!(item.contains("  item_stats: {head_armor 0, body_armor 0, leg_armor 0, weight 6,"), "got:\n{item}");
        assert!(item.contains("swing_damage 16, swing_damage_type 2"), "got:\n{item}");
        assert!(item.contains("  modifier_bits: [imodbit_tattered, imodbit_thick]\n"), "got:\n{item}");
        assert!(item.contains("  sold_in: [fac_kingdom_1]\n"), "got:\n{item}");
        assert!(item.contains("  trigger[0] (ti_on_item_wielded):\n    global.g_x = 7\n"), "got:\n{item}");

        let quest = render_target(&atlas, &viewer, "quest.deliver_message").expect("quest view");
        assert!(quest.contains("  quest_name: \"Deliver Message to {s13}\"\n"), "got:\n{quest}");
        assert!(quest.contains("  quest_flags: []\n"), "got:\n{quest}");
        assert!(quest.contains("  description: \"Bring the message.\"\n"), "got:\n{quest}");

        let skill = render_target(&atlas, &viewer, "skill.trade").expect("skill view");
        assert!(skill.contains("  skill_flags: [sf_base_att_str]\n"), "got:\n{skill}");
        assert!(skill.contains("  maximum_level: 10\n"), "got:\n{skill}");
        assert!(skill.contains("  description: \"Trade goods better.\"\n"), "got:\n{skill}");
    }

    #[test]
    fn record_targets_keep_empty_missing_extra_and_duplicate_fields_visible() {
        let json = serde_json::json!({
            "schema": 1,
            "kit_hash": "view-record-edges",
            "ops": [],
            "hooks": [],
            "ranges": [],
            "constants": [],
            "tables": {
                "troops": {
                    "module": "module_troops", "var": "troops", "id_file": "ID_troops",
                    "id_prefix": "trp_", "ref_tag": "trp",
                    "entries": [
                        {"index": 0, "name": "empty_troop", "id": "trp_empty_troop", "dup": null, "line": 10, "value": []},
                        {"index": 1, "name": "partial_troop", "id": "trp_partial_troop", "dup": null, "line": 11,
                         "value": ["partial_troop", "Partial"]},
                        {"index": 2, "name": "twin", "id": "trp_twin", "dup": 1, "line": 12,
                         "value": ["twin", "Twin One"]},
                        {"index": 3, "name": "twin", "id": "trp_twin", "dup": 2, "line": 13,
                         "value": ["twin", "Twin Two"]},
                        {"index": 4, "name": "extra", "id": "trp_extra", "dup": null, "line": 14,
                         "value": ["extra", "Extra", 0, 0, 0, 0, 0, {"list": []}, 0, 0, 0, 0, 0, "", 0, 0, 99]}
                    ]
                },
                "parties": {
                    "module": "module_parties", "var": "parties", "id_file": "ID_parties",
                    "id_prefix": "p_", "ref_tag": "p",
                    "entries": [
                        {"index": 0, "name": "town_6", "id": "p_town_6", "dup": null, "line": 82,
                         "value": ["town_6", "Praven"]}
                    ]
                }
            }
        });
        let atlas = Atlas::from_str(&json.to_string()).expect("edge atlas");
        let viewer = Viewer::new();

        // Empty record: header says 0/16, every schema field is named as absent, nothing panics.
        let empty = render_target(&atlas, &viewer, "troop.empty_troop").expect("empty record view");
        assert!(empty.starts_with("troop.empty_troop  (troops #0, module_troops.py:10, 0/16 fields)\n"), "got:\n{empty}");
        assert!(empty.contains("  absent fields: id, name, plural_name,"), "got:\n{empty}");
        assert!(!empty.contains("  id:"), "got:\n{empty}");

        // Missing trailing fields stay named in `absent fields:`; present fields still show typed/raw values.
        let partial = render_target(&atlas, &viewer, "troop.partial_troop").expect("partial record view");
        assert!(partial.starts_with("troop.partial_troop  (troops #1, module_troops.py:11, 2/16 fields)\n"), "got:\n{partial}");
        assert!(partial.contains("  id: partial_troop\n  name: \"Partial\"\n"), "got:\n{partial}");
        assert!(partial.contains("  absent fields: plural_name, troop_flags,"), "got:\n{partial}");
        assert!(!partial.contains("  plural_name:"), "got:\n{partial}");

        // A value past the schema's fields is shown as field_<n>, never dropped.
        let extra = render_target(&atlas, &viewer, "troop.extra").expect("extra field view");
        assert!(extra.starts_with("troop.extra  (troops #4, module_troops.py:14, 17/16 fields)\n"), "got:\n{extra}");
        assert!(extra.contains("  field_17: 99\n"), "got:\n{extra}");
        assert!(!extra.contains("absent fields"), "got:\n{extra}");

        // A party with only two fields still renders; missing fields are listed, not fabricated.
        let party = render_target(&atlas, &viewer, "party.town_6").expect("short party view");
        assert!(party.contains("  name: \"Praven\"\n"), "got:\n{party}");
        assert!(party.contains("  absent fields: party_flags, menu,"), "got:\n{party}");

        // Duplicate names use the same `#n` rules the `override` grammar uses; a bad `#` part is an
        // error and never falls back to the first record.
        let first = render_target(&atlas, &viewer, "troop.twin").expect("first twin");
        assert!(first.starts_with("troop.twin#1  ("), "got:\n{first}");
        assert!(first.contains("  name: \"Twin One\"\n"), "got:\n{first}");
        let second = render_target(&atlas, &viewer, "troop.twin#2").expect("second twin");
        assert!(second.starts_with("troop.twin#2  ("), "got:\n{second}");
        assert!(second.contains("  name: \"Twin Two\"\n"), "got:\n{second}");
        for bad in ["troop.twin#0", "troop.twin#x", "troop.twin#"] {
            let err = render_target(&atlas, &viewer, bad).unwrap_err();
            assert!(err.contains("a whole number from 1"), "{bad}: {err}");
            assert!(!err.contains("Twin One"), "{bad}: {err}");
        }
        let past = render_target(&atlas, &viewer, "troop.twin#3").unwrap_err();
        assert!(past.contains("the kit has no troop 'twin#3'"), "{past}");

        // Unknown records and unknown target kinds are clear errors.
        let unknown = render_target(&atlas, &viewer, "troop.nobody").unwrap_err();
        assert!(unknown.contains("the kit has no troop 'nobody'"), "{unknown}");
        let unknown_kind = render_target(&atlas, &viewer, "dragon.any").unwrap_err();
        assert!(unknown_kind.contains("unsupported target 'dragon.any'"), "{unknown_kind}");
        let no_dot = render_target(&atlas, &viewer, "troops").unwrap_err();
        assert!(no_dot.contains("unsupported target 'troops'"), "{no_dot}");
    }

    #[test]
    fn renders_real_native_records_of_every_record_table() {
        let atlas_path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/uw-staging/atlas.json"
        ));
        if !atlas_path.exists() {
            eprintln!("skipped: no atlas at {}", atlas_path.display());
            return;
        }
        let atlas = Atlas::from_path(atlas_path).expect("real atlas loads");
        let viewer = Viewer::new();

        let troop = render_target(&atlas, &viewer, "troop.swadian_recruit").expect("real troop");
        assert!(
            troop.starts_with("troop.swadian_recruit  (troops #35, module_troops.py:354, 16/16 fields)\n"),
            "got:\n{troop}"
        );
        assert!(troop.contains("  name: \"Swadian Recruit\"\n"), "got:\n{troop}");
        assert!(troop.contains("  troop_flags: [tf_guarantee_armor]\n"), "got:\n{troop}");
        assert!(troop.contains("  faction: fac_kingdom_1\n"), "got:\n{troop}");
        assert!(troop.contains("  inventory: [itm_scythe, itm_hatchet,"), "got:\n{troop}");
        assert!(troop.contains("  attributes: {strength 7, agility 5, intelligence 4, charisma 4, level 4,"), "got:\n{troop}");
        assert!(troop.contains("  skills: {trade 2, leadership 1, prisoner_management 1,"), "got:\n{troop}");
        assert!(troop.contains("  upgrade_1: trp_swadian_militia\n"), "got:\n{troop}");
        assert!(troop.contains("  upgrade_2: none\n"), "got:\n{troop}");

        let faction = render_target(&atlas, &viewer, "faction.kingdom_1").expect("real faction");
        assert!(faction.contains("  name: \"Kingdom of Swadia\"\n"), "got:\n{faction}");
        assert!(faction.contains("  faction_flags: {always_hide_label 0, max_player_rating 0}\n"), "got:\n{faction}");
        assert!(faction.contains("  relations: [(outlaws, -0.05), (peasant_rebels, -0.1),"), "got:\n{faction}");
        assert!(faction.contains("  faction_color: 15628100\n"), "got:\n{faction}");

        let party = render_target(&atlas, &viewer, "party.town_6").expect("real party");
        assert!(party.contains("  name: \"Praven\"\n"), "got:\n{party}");
        assert!(party.contains("  party_flags: {icon icon_town, flags [pf_is_static, pf_label_large,"), "got:\n{party}");
        assert!(party.contains("  menu: none\n  party_template: none\n  faction: fac_neutral\n"), "got:\n{party}");
        assert!(party.contains("  personality: {courage 0, aggressiveness 0, banditness 0}\n"), "got:\n{party}");
        assert!(party.contains("  ai_behavior: [ai_bhvr_hold]\n  ai_target: none\n"), "got:\n{party}");
        assert!(party.contains("  initial_coordinates: (-96, 26.4)\n  stacks: []\n  direction: 155\n"), "got:\n{party}");

        let pt = render_target(&atlas, &viewer, "party_template.hero_party").expect("real party template");
        assert!(pt.contains("  name: \"Hero Party\"\n"), "got:\n{pt}");
        assert!(pt.contains("  party_flags: {icon icon_gray_knight, flags [],"), "got:\n{pt}");
        assert!(pt.contains("  faction: fac_commoners\n"), "got:\n{pt}");
        assert!(pt.contains("  personality: {courage 7, aggressiveness 0, banditness 0}\n"), "got:\n{pt}");

        let mission = render_target(&atlas, &viewer, "mission_template.town_default").expect("real mission template");
        assert!(mission.contains("  description: \"Default town visit\"\n"), "got:\n{mission}");

        let item = render_target(&atlas, &viewer, "item.practice_sword").expect("real item");
        assert!(
            item.starts_with("item.practice_sword  (items #17, module_items.py:74, 8/10 fields)\n"),
            "got:\n{item}"
        );
        assert!(item.contains("  meshes: [(practice_sword, 0)]\n"), "got:\n{item}");
        assert!(item.contains("  item_flags: [itp_type_one_handed_wpn, itp_wooden_attack,"), "got:\n{item}");
        assert!(item.contains("  item_capabilities: [itcf_thrust_onehanded,"), "got:\n{item}");
        assert!(item.contains("  item_stats: {head_armor 0, body_armor 0, leg_armor 0, weight 6, difficulty 0, hit_points 22528,"), "got:\n{item}");
        assert!(item.contains("  modifier_bits: []\n  absent fields: triggers, sold_in\n"), "got:\n{item}");

        let quest = render_target(&atlas, &viewer, "quest.deliver_message").expect("real quest");
        assert!(quest.contains("  quest_name: \"Deliver Message to {s13}\"\n"), "got:\n{quest}");
        assert!(quest.contains("  quest_flags: [qf_random_quest]\n"), "got:\n{quest}");

        let skill = render_target(&atlas, &viewer, "skill.trade").expect("real skill");
        assert!(skill.contains("  skill_flags: [sf_base_att_cha, sf_effects_party]\n"), "got:\n{skill}");
        assert!(skill.contains("  maximum_level: 10\n"), "got:\n{skill}");

        let scene = render_target(&atlas, &viewer, "scene.random_scene").expect("real scene");
        assert!(scene.contains("  scene_flags: [sf_generate, sf_randomize, sf_auto_entry_points]\n"), "got:\n{scene}");
        assert!(scene.contains("  min_position: (0, 0)\n  max_position: (240, 240)\n"), "got:\n{scene}");

        let sound = render_target(&atlas, &viewer, "sound.click").expect("real sound");
        assert!(sound.contains("  field_1: click\n  field_2: [sf_vol_3, sf_2d]\n  field_3: [\"drum_3.ogg\"]\n"), "got:\n{sound}");
        let string = render_target(&atlas, &viewer, "string.no_string").expect("real string");
        assert!(string.contains("  field_1: no_string\n  field_2: \"NO STRING!\"\n"), "got:\n{string}");
        let icon = render_target(&atlas, &viewer, "map_icon.player").expect("real map icon");
        assert!(icon.contains("  mesh_name: player\n  scale: 0.15\n  sound: snd_footstep_grass\n"), "got:\n{icon}");
        let mesh = render_target(&atlas, &viewer, "mesh.pic_bandits").expect("real mesh");
        assert!(mesh.contains("  resource_name: pic_bandits\n"), "got:\n{mesh}");
        let track = render_target(&atlas, &viewer, "track.bogus").expect("real track");
        assert!(track.contains("  track_file: \"cant_find_this.ogg\"\n"), "got:\n{track}");
        let rain = render_target(&atlas, &viewer, "particle_system.game_rain").expect("real particle system");
        assert!(rain.contains("  particle_system_flags: [psf_always_emit, psf_global_emit_dir, psf_billboard_2d]\n"), "got:\n{rain}");
        let postfx = render_target(&atlas, &viewer, "postfx_param.default").expect("real postfx");
        assert!(postfx.contains("  shader_parameters1: [125.9922, 1.0588, 1.451, 9.1765]\n"), "got:\n{postfx}");
        let animation = render_target(&atlas, &viewer, "animation.stand").expect("real animation");
        assert!(animation.contains("  animation_master_flags: [amf_client_prediction]\n"), "got:\n{animation}");
        let info = render_target(&atlas, &viewer, "info_page.morale").expect("real info page");
        assert!(info.contains("  name: \"Morale\"\n"), "got:\n{info}");
        let skin = render_target(&atlas, &viewer, "skin.man").expect("real skin");
        assert!(skin.contains("  body_mesh: man_body\n  calf_mesh: man_calf_l\n"), "got:\n{skin}");

        // Every one of the 27 kit record tables renders a target from the real atlas.
        let schemas = record_schemas().expect("record schemas");
        assert_eq!(schemas.len(), 27);
        let mut covered = 0usize;
        for schema in schemas {
            let Some(table) = atlas.tables.get(&schema.table) else { continue };
            let Some(entry) = table.entries.first() else { continue };
            let target = match schema.table.as_str() {
                "dialogs" => {
                    let state = value_list(&entry.value)
                        .and_then(|fields| fields.get(1))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("start");
                    format!("dialog.{state}")
                }
                "triggers" => "trigger.0".to_owned(),
                "simple_triggers" => "simple_trigger.0".to_owned(),
                _ => {
                    let label = entry
                        .name
                        .clone()
                        .or_else(|| {
                            value_list(&entry.value)
                                .and_then(|fields| fields.first())
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned)
                        })
                        .unwrap_or_else(|| entry.index.to_string());
                    format!("{}.{label}", schema.kind)
                }
            };
            let rendered = render_target(&atlas, &viewer, &target)
                .unwrap_or_else(|err| panic!("{target} ({}) failed: {err}", schema.table));
            assert!(
                rendered.starts_with(&format!("{}.", schema.kind)),
                "{target} ({}) header:\n{rendered}",
                schema.table
            );
            covered += 1;
        }
        assert_eq!(covered, 27, "all 27 record tables render");
    }
}
