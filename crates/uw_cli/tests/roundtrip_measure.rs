//! Recompilation meaning measure (G5): Native blocks from compiled `.txt` files are decompiled
//! to UW text (structured attempt, raw fallback) and compiled back; the recompiled operations are
//! compared with the decoded originals and every block lands in exactly one diff class:
//!
//! - `exact-structured`: the structured text recompiled to the identical operations;
//! - `exact-raw-only`: only the raw text did (grouped by why the structured attempt failed);
//! - `failed-compile`: neither text compiled (parse/check/lower error, grouped by message);
//! - `failed-code`: the first differing operation has a different code;
//! - `failed-args`: same code, different operands;
//! - `failed-length`: one operation list is a prefix of the other.
//!
//! The rendered table also carries the accepted texts' Native-shaped line classes
//! (`Report::shape_breakdown`), so readability and meaning are measured on separate axes.
//! The synthetic tests always run; the real-sample test runs only when the staging atlas and a
//! sample compiled folder are present (`UW_MEASURE_TXT`, else the repo's sample mod folder).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use uw_atlas::Atlas;
use uw_decomp::decompile::{decompile, Mode};
use uw_decomp::roundtrip::{first_difference, reason_group, Outcome, Report, Result1};
use uw_decomp::txt::TxtMod;
use uw_decomp::{to_raw, RawArg, RawOp};
use uw_diag::SourceFile;

/// One block's diff class, in report order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    ExactStructured,
    ExactRawOnly,
    FailedCompile,
    FailedCode,
    FailedArgs,
    FailedLength,
}

impl Class {
    fn key(self) -> &'static str {
        match self {
            Class::ExactStructured => "exact-structured",
            Class::ExactRawOnly => "exact-raw-only",
            Class::FailedCompile => "failed/compile",
            Class::FailedCode => "failed/code",
            Class::FailedArgs => "failed/args",
            Class::FailedLength => "failed/length",
        }
    }

    const ALL: [Class; 6] = [
        Class::ExactStructured,
        Class::ExactRawOnly,
        Class::FailedCompile,
        Class::FailedCode,
        Class::FailedArgs,
        Class::FailedLength,
    ];
}

/// How `got` first differs from `want`; `None` when identical.
fn diff_class(want: &[RawOp], got: &[RawOp]) -> Option<Class> {
    for (a, b) in want.iter().zip(got) {
        if a != b {
            return Some(if a.code == b.code { Class::FailedArgs } else { Class::FailedCode });
        }
    }
    (want.len() != got.len()).then_some(Class::FailedLength)
}

/// One measured block.
#[derive(Debug)]
struct Measured {
    label: String,
    table: String,
    class: Class,
    /// Short group key: `reason_group` of the failing attempt (empty for exact-structured).
    group: String,
    /// The text that was accepted (structured, else raw), for the shape breakdown.
    text: String,
    /// Why the structured attempt did not come back identical (raw/failed only).
    structured_reason: String,
}

/// UW block text -> operations, the way `uw roundtrip::compile` reads a saved block back.
fn compile_block(atlas: &Atlas, text: &str) -> Result<Vec<RawOp>, String> {
    let file = SourceFile::new("block.uw", text);
    let one_line = |d: &uw_diag::Diagnostic| {
        let (line, column) = file.line_col(d.span.start);
        format!("line {line}:{column}: error[{}]: {}", d.code, d.message)
    };
    let stmts = uw_syntax::parse_block(text).map_err(|d| one_line(&d))?;
    let ops =
        uw_check::check_block(atlas, &file, &stmts).map_err(|ds| ds.first().map(one_line).unwrap_or_default())?;
    to_raw(atlas, &ops)
}

/// One decompile+recompile attempt against the original operations.
enum Attempt {
    Exact(String),
    /// Compiled, but to different operations: the recompiled list.
    Diff(String, Vec<RawOp>),
    /// Did not compile: the error.
    Err(String, String),
}

/// Decompiles `ops` (structured, then raw) and classifies the recompilation against `ops`.
fn measure_one(atlas: &Atlas, label: &str, table: &str, ops: &[RawOp]) -> Measured {
    let attempt = |mode: Mode| {
        let text = decompile(atlas, ops, mode);
        match compile_block(atlas, &text) {
            Ok(got) if got == ops => Attempt::Exact(text),
            Ok(got) => Attempt::Diff(text, got),
            Err(e) => Attempt::Err(text, e),
        }
    };
    let base = |class: Class, group: String, text: String, structured_reason: String| Measured {
        label: label.into(),
        table: table.into(),
        class,
        group,
        text,
        structured_reason,
    };
    match attempt(Mode::Structured) {
        Attempt::Exact(text) => base(Class::ExactStructured, String::new(), text, String::new()),
        structured => {
            let structured_reason = match &structured {
                Attempt::Err(_, e) => e.clone(),
                Attempt::Diff(_, got) => first_difference(ops, got).unwrap_or_default(),
                Attempt::Exact(_) => String::new(),
            };
            match attempt(Mode::Raw) {
                Attempt::Exact(text) => base(
                    Class::ExactRawOnly,
                    reason_group(&structured_reason),
                    text,
                    structured_reason,
                ),
                Attempt::Err(text, reason) => base(
                    Class::FailedCompile,
                    reason_group(&reason),
                    text,
                    structured_reason,
                ),
                Attempt::Diff(text, got) => {
                    let class = diff_class(ops, &got).unwrap_or(Class::FailedLength);
                    let reason = first_difference(ops, &got).unwrap_or_default();
                    base(class, reason_group(&reason), text, structured_reason)
                }
            }
        }
    }
}

/// The diff-class table: counts per class, per-class reason groups (with example labels),
/// and the accepted texts' Native-shaped line breakdown.
fn render_table(rows: &[Measured]) -> String {
    let mut out = String::from("diff-class table\n");
    let mut total = 0usize;
    for class in Class::ALL {
        let n = rows.iter().filter(|r| r.class == class).count();
        if n > 0 {
            out.push_str(&format!("  {:<18} {:>6}\n", class.key(), n));
        }
        total += n;
    }
    assert_eq!(total, rows.len(), "every measured block lands in exactly one class");
    out.push_str(&format!("  {:<18} {:>6}\n", "TOTAL", total));

    let mut groups: BTreeMap<(Class, &str), Vec<&str>> = BTreeMap::new();
    for r in rows {
        if !r.group.is_empty() {
            groups.entry((r.class, r.group.as_str())).or_default().push(r.label.as_str());
        }
    }
    for ((class, group), labels) in &groups {
        let shown: Vec<&str> = labels.iter().take(3).copied().collect();
        out.push_str(&format!("  {:<18} {:>6}  {}  e.g. {}\n", class.key(), labels.len(), group, shown.join(", ")));
    }

    // Reuse the round-trip report's shape axis on the accepted texts.
    let report = Report {
        results: rows
            .iter()
            .map(|r| Result1 {
                label: r.label.clone(),
                table: r.table.clone(),
                outcome: match r.class {
                    Class::ExactStructured => Outcome::Structured,
                    Class::ExactRawOnly => Outcome::Raw {
                        structured_reason: r.structured_reason.clone(),
                        structured_text: String::new(),
                    },
                    _ => Outcome::Failed { reason: r.group.clone() },
                },
                text: r.text.clone(),
            })
            .collect(),
        ..Report::default()
    };
    let (lines, native_shaped) = report.line_counts();
    out.push_str(&format!("lines {lines}, still Native-shaped {native_shaped}\n"));
    for (name, n) in report.shape_breakdown() {
        out.push_str(&format!("  {n:>6}  {name}\n"));
    }
    out
}

fn counts(rows: &[Measured]) -> BTreeMap<Class, usize> {
    let mut out: BTreeMap<Class, usize> = BTreeMap::new();
    for r in rows {
        *out.entry(r.class).or_default() += 1;
    }
    out
}

// --- synthetic fixture: a small atlas plus a compiled scripts.txt folder -------------------

const ATLAS: &str = r#"{
  "schema": 1, "kit_hash": "measure",
  "ops": [
    {"name":"neg","code":2147483648,"line":440,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"this_or_next","code":1073741824,"line":441,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"try_end","code":3,"line":16,"signature":"(try_end),","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"try_begin","code":4,"line":17,"signature":"(try_begin),","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"else_try","code":5,"line":18,"signature":"(else_try),","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"try_for_range","code":6,"line":19,"signature":"(try_for_range,<destination>,<lower_bound>,<upper_bound>),","lhs":true,"can_fail":false,"global_lhs":false},
    {"name":"call_script","code":1,"line":1,"signature":"(call_script,<value>),","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"eq","code":31,"line":31,"signature":"(eq,<value>,<value>),","lhs":false,"can_fail":true,"global_lhs":false},
    {"name":"change_screen_map","code":2052,"line":1093,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
    {"name":"assign","code":2133,"line":40,"signature":"","lhs":true,"can_fail":false,"global_lhs":false}
  ],
  "hooks": [], "ranges": [], "constants": [], "tables": {}
}"#;

fn op(code: u64, args: Vec<RawArg>) -> RawOp {
    RawOp { code, args }
}

fn text(s: &str) -> RawArg {
    RawArg::Str(s.to_owned())
}

fn tagged(tag: i64, index: i64) -> i64 {
    (tag << 56) | index
}

/// A compiled `scripts.txt` folder in a temp scratch dir: four scripts covering a plain
/// assignment, a call + locals, a try/else arm, and a counted loop. Returns the scratch
/// folder, the fixture atlas, and the parsed blocks as (label, ops).
fn synthetic_blocks(name: &str) -> (PathBuf, Atlas, Vec<(String, Vec<RawOp>)>) {
    let dir = std::env::temp_dir().join(format!("uw-roundtrip-measure-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::write(dir.join("variables.txt"), "g_unused\ng_x\n").expect("variables");
    std::fs::write(dir.join("quick_strings.txt"), "1\nqstr_hello Hello_there\n").expect("quick strings");
    let gv = tagged(2, 1); // $g_x
    let l0 = tagged(17, 0);
    let l1 = tagged(17, 1);
    let s0 = tagged(13, 0); // script_first_script
    let scripts = format!(
        "scriptsfile version 1\n4\n\
         first_script -1\n 1 2133 2 {gv} 42\n\
         second_script -1\n 3 1 1 {s0} 2133 2 {l0} {gv} 2133 2 {gv} 42\n\
         third_script -1\n 6 4 0 31 2 {gv} 1 2052 0 5 0 2133 2 {l1} 7 3 0\n\
         loop_script -1\n 3 6 3 {l0} 0 3 2133 2 {l0} 1 3 0\n"
    );
    std::fs::write(dir.join("scripts.txt"), &scripts).expect("scripts");
    let atlas = Atlas::from_str(ATLAS).expect("fixture atlas");
    let mut m = TxtMod::load(&dir).expect("synthetic folder loads");
    m.set_ids(
        "scripts",
        uw_decomp::txt::scripts::script_ids(&scripts)
            .into_iter()
            .map(|id| format!("script_{id}"))
            .collect(),
    );
    let parsed = uw_decomp::txt::scripts::parse_scripts(&scripts, &m).expect("synthetic scripts parse");
    let blocks = parsed.blocks.into_iter().map(|b| (b.label, b.ops)).collect();
    (dir, atlas, blocks)
}

#[test]
fn synthetic_txt_blocks_recompile_to_identical_operations() {
    let (dir, atlas, blocks) = synthetic_blocks("blocks");
    assert_eq!(blocks.len(), 4, "four synthetic scripts");
    let measured: Vec<Measured> =
        blocks.iter().map(|(label, ops)| measure_one(&atlas, label, "scripts", ops)).collect();
    let table = render_table(&measured);
    eprintln!("{table}");
    assert_eq!(counts(&measured), BTreeMap::from([(Class::ExactStructured, 4)]), "{table}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn diff_classes_name_code_args_and_length() {
    let want = vec![op(31, vec![text("$g_x"), RawArg::Int(1)])];
    assert_eq!(diff_class(&want, &want), None);
    let by_code = vec![op(30, vec![text("$g_x"), RawArg::Int(1)])];
    assert_eq!(diff_class(&want, &by_code), Some(Class::FailedCode));
    assert_eq!(reason_group(&first_difference(&want, &by_code).unwrap()), "diff want 31 got 30");
    let by_args = vec![op(31, vec![text("$g_x"), RawArg::Int(2)])];
    assert_eq!(diff_class(&want, &by_args), Some(Class::FailedArgs));
    assert_eq!(reason_group(&first_difference(&want, &by_args).unwrap()), "args of 31");
    assert_eq!(diff_class(&want, &[]), Some(Class::FailedLength));
    assert_eq!(reason_group(&first_difference(&want, &[]).unwrap()), "length");
}

#[test]
fn blocks_the_printer_cannot_carry_land_in_the_failure_classes() {
    let atlas = Atlas::from_str(ATLAS).expect("fixture atlas");

    // An operation the atlas does not know prints as a comment: both spellings recompile
    // to nothing, so the block differs from the original by its length alone.
    let unknown = measure_one(&atlas, "scripts/unknown", "scripts", &[op(999999, vec![])]);
    assert_eq!(unknown.class, Class::FailedLength, "{unknown:?}");
    assert_eq!(unknown.group, "length");

    // A `try_for_range` with only a destination and one bound: since SAL-B13/B14 the structured
    // writer no longer prints a `for … in range(…)` head for an opener without exactly two
    // bounds — it is not the kit's range head, so the writer keeps the op line
    // `try_for_range(:l0, 3)` itself (writers.rs: "a range opener without exactly two bounds is
    // not the kit's range"), and that structured text recompiles identical. Measured: class
    // ExactStructured, text exactly that line. (The raw spelling is otherwise permissive — even
    // an arity-short `assign` recompiles — so a both-spellings compile failure is not reachable
    // from printer output; `failed/compile` stays a defensive class for folders whose decoded
    // text the checker rejects outright.)
    let short = measure_one(
        &atlas,
        "scripts/short_range",
        "scripts",
        &[op(6, vec![text(":l0"), RawArg::Int(3)]), op(3, vec![])],
    );
    assert_eq!(short.class, Class::ExactStructured, "{short:?}");
    assert_eq!(short.text, "try_for_range(:l0, 3)\ntry_end()", "{short:?}");
    assert!(short.group.is_empty(), "{short:?}");

    let table = render_table(&[unknown, short]);
    assert!(table.contains("failed/length"), "{table}");
    assert!(table.contains("exact-structured"), "{table}");
}

// --- real samples: compiled folders on this machine -----------------------------------------

const REAL_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");
const SAMPLE_REL: &str = "../../ornek-modlar/Diplado";

/// Ids as operands reference them (the `uw decompile` operand forms).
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

/// Loads a compiled folder's operation blocks the way `uw decompile` does: id scans first
/// (so tagged operands resolve to names), then the operation parsers. Tables whose file is
/// absent are skipped.
fn sample_blocks(folder: &Path) -> Vec<(String, Vec<RawOp>)> {
    let mut m = TxtMod::load(folder).expect("sample folder loads");
    let read = |name: &str| uw_decomp::txt::read_txt(&folder.join(name)).ok();

    let checked: &[(&str, &str, fn(&str) -> Result<Vec<String>, String>)] = &[
        ("strings.txt", "strings", uw_decomp::txt::records_a::ids_strings),
        ("skills.txt", "skills", uw_decomp::txt::records_a::ids_skills),
        ("factions.txt", "factions", uw_decomp::txt::records_a::ids_factions),
        ("info_pages.txt", "info_pages", uw_decomp::txt::records_a::ids_info_pages),
        ("map_icons.txt", "map_icons", uw_decomp::txt::records_a::ids_map_icons),
        ("quests.txt", "quests", uw_decomp::txt::records_a::ids_quests),
        ("music.txt", "music", uw_decomp::txt::records_a::ids_music),
        ("skins.txt", "skins", uw_decomp::txt::records_a::ids_skins),
        ("postfx.txt", "postfx_params", uw_decomp::txt::records_a::ids_postfx_params),
        ("sounds.txt", "sounds", uw_decomp::txt::records_a::ids_sounds),
    ];
    for &(file, table, scan) in checked {
        if let Some(text) = read(file) {
            if let Ok(ids) = scan(&text) {
                m.set_ids(table, operand_form(table, ids));
            }
        }
    }
    let unchecked: &[(&str, &str, fn(&str) -> Vec<String>)] = &[
        ("troops.txt", "troops", uw_decomp::txt::records_b::ids_troops),
        ("parties.txt", "parties", uw_decomp::txt::records_b::ids_parties),
        (
            "party_templates.txt",
            "party_templates",
            uw_decomp::txt::records_b::ids_party_templates,
        ),
        ("scenes.txt", "scenes", uw_decomp::txt::records_c::ids_scenes),
        ("scene_props.txt", "scene_props", uw_decomp::txt::records_c::ids_scene_props),
        ("meshes.txt", "meshes", uw_decomp::txt::records_c::ids_meshes),
        (
            "particle_systems.txt",
            "particle_systems",
            uw_decomp::txt::records_c::ids_particle_systems,
        ),
        ("actions.txt", "animations", uw_decomp::txt::records_c::ids_animations),
        (
            "tableau_materials.txt",
            "tableau_materials",
            uw_decomp::txt::records_c::ids_tableau_materials,
        ),
        ("scripts.txt", "scripts", uw_decomp::txt::scripts::script_ids),
        ("menus.txt", "menus", uw_decomp::txt::menus::menu_ids),
        (
            "mission_templates.txt",
            "mission_templates",
            uw_decomp::txt::triggers::mission_template_ids,
        ),
        ("presentations.txt", "presentations", uw_decomp::txt::presentations::presentation_ids),
    ];
    for &(file, table, scan) in unchecked {
        if let Some(text) = read(file) {
            m.set_ids(table, operand_form(table, scan(&text)));
        }
    }
    // Items ship as item_kinds<N>.txt shards; install them only when every shard parses.
    if let Ok(entries) = std::fs::read_dir(folder) {
        let mut shards: Vec<(u64, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let n = name.strip_prefix("item_kinds")?.strip_suffix(".txt")?.parse().ok()?;
                Some((n, e.path()))
            })
            .collect();
        shards.sort();
        let mut ids = Vec::new();
        let mut complete = !shards.is_empty();
        for (_, path) in &shards {
            match uw_decomp::txt::read_txt(path).ok().and_then(|t| uw_decomp::txt::records_b::parse_items(&t).ok()) {
                Some(recs) => ids.extend(recs.into_iter().map(|(id, _)| id)),
                None => complete = false,
            }
        }
        if complete {
            m.set_ids("items", ids);
        }
    }

    use uw_decomp::txt::ParsedOps;
    let parsers: &[(&str, fn(&str, &TxtMod) -> Result<ParsedOps, String>)] = &[
        ("scripts.txt", uw_decomp::txt::scripts::parse_scripts),
        ("menus.txt", uw_decomp::txt::menus::parse_menus),
        ("conversation.txt", uw_decomp::txt::menus::parse_dialogs),
        ("simple_triggers.txt", uw_decomp::txt::triggers::parse_simple_triggers),
        ("triggers.txt", uw_decomp::txt::triggers::parse_triggers),
        ("mission_templates.txt", uw_decomp::txt::triggers::parse_mission_templates),
        ("presentations.txt", uw_decomp::txt::presentations::parse_presentations),
    ];
    let mut out = Vec::new();
    for &(file, parse) in parsers {
        if let Some(text) = read(file) {
            match parse(&text, &m) {
                Ok(parsed) => {
                    for block in parsed.blocks {
                        out.push((block.label, block.ops));
                    }
                }
                Err(e) => eprintln!("measure: {file}: parse failed: {e}"),
            }
        }
    }
    out
}

#[test]
#[ignore = "heavy: full sample-corpus roundtrip measure; run with -- --ignored"]
fn real_sample_txts_measure_into_the_diff_classes() {
    if !Path::new(REAL_ATLAS).exists() {
        eprintln!("skipped: no atlas at {REAL_ATLAS}");
        return;
    }
    let folders: Vec<PathBuf> = match std::env::var_os("UW_MEASURE_TXT") {
        Some(f) => vec![PathBuf::from(f)],
        None => vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SAMPLE_REL)],
    };
    let folder = folders.iter().find(|f| f.join("scripts.txt").exists());
    let Some(folder) = folder else {
        eprintln!("skipped: no sample scripts.txt in {folders:?} (set UW_MEASURE_TXT)");
        return;
    };
    let atlas = Atlas::from_path(REAL_ATLAS).expect("real atlas loads");
    let blocks = sample_blocks(folder);
    assert!(!blocks.is_empty(), "sample folder {} yielded no operation blocks", folder.display());

    let measured: Vec<Measured> =
        blocks.iter().map(|(label, ops)| measure_one(&atlas, label, "sample", ops)).collect();
    let table = render_table(&measured);
    eprintln!("sample {}: {} blocks\n{table}", folder.display(), measured.len());

    // The partition is the contract; the class counts themselves are the measurement
    // (printed above), not an expectation a foreign mod folder must meet.
    let by_class = counts(&measured);
    assert_eq!(by_class.values().sum::<usize>(), measured.len(), "{table}");
    assert!(
        by_class.get(&Class::ExactStructured).copied().unwrap_or(0) > 0,
        "at least one sample block recompiles structured-exact:\n{table}"
    );
}

