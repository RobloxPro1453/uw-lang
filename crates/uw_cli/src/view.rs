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
    let file = uw_core::parse("main", "features/main.uw", &text)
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
        let rendered = if target == "dialogs" {
            render_dialog_states(&atlas)?
        } else if let Some(spec) = target.strip_prefix("dialog.") {
            render_dialog(&atlas, &viewer, spec)?
        } else if let Some(name) = target.strip_prefix("menu.") {
            render_menu(&atlas, &viewer, name)?
        } else if let Some(name) = target.strip_prefix("script.") {
            render_script(&atlas, &viewer, name)?
        } else {
            return Err(format!(
                "uw view: unsupported target '{target}' (try `dialogs`, `dialog.<state>`, `dialog.<state>[n]`, `menu.<name>` or `script.<name>`)"
            ));
        };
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
}
