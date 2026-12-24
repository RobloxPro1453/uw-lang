//! `uw coverage [--all] [--json]`: how much of the Module System UW can write today, proven by a
//! compiled golden test.
//!
//! The inventory comes from the atlas and `kit-meta/hooks.toml`: every record table × {new, like,
//! override, disable, hook}, every hook kind (a constant named `ti_*`, `ti_once`/`ti_never`
//! excepted), every engine-called `game_*` script of `hooks.toml` (49 today; without that file the
//! atlas's own hook list is used) and every operation name. A cell is silver only when a golden
//! test's `input.uw` has a `// covers: <cell>` line, the test is not an `error_` one and its
//! expected output shows the proof: the table's module file carrying a patch call (`_uw.`) for
//! a table cell, the op/hook name (whole word) for the others. The core goldens of `crates/uw_core/tests/golden` count too:
//! named cells (ops, `ti_*` hooks, `game_*` hooks) by whole word, and table `new`/`like`/
//! `override` cells only when their `expected.ops` prints the record section for that table
//! (`== new … like …` / `== native_edit … record …`; see [`core_table_proof`]). A tag without
//! that proof is listed
//! and does not count. A filled cell also listed in `docs/coverage-gold.txt` is gold (the in-game
//! proofs).
//!
//! `can write: N of M` counts the snippets of `crates/uw_cli/tests/can_write/*.uw` whose state is `ok`; the test
//! `can_write` proves that each state is so.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use uw_atlas::Atlas;
use uw_core::lower::{CoreData, Property};

const USAGE: &str = "usage:
  uw coverage [--all] [--json] [--strict] [--atlas <atlas.json>] [--golden <dir>] [--core-golden <dir>]
      [--hooks <hooks.toml>] [--gold <cells.txt>]
      how much of the Module System UW can write today, proven by a golden test: every record
      table x {new, like, override, disable, hook}, every ti_* hook kind, every game_* engine
      hook of kit-meta/hooks.toml and every operation name;
      --json: the same as one object (tables/hooks/game_hooks/ops {filled,total,percent,gold},
      overall, can_write {ok,total}, gold_cells, empty, tags_without_proof);
      --all: list the empty hook, game hook and op cells too (the empty table cells are always
      listed);
      --strict: exit nonzero when any covers tag has no proof (for CI gates);
      --golden: the golden test folder (default: crates/uw_cli/tests/golden);
      --core-golden: the core golden folder whose expected.ops proves named cells (ops, ti_*
      hooks, game_* hooks) and table new/like/override cells via its printed record sections
      (default: crates/uw_core/tests/golden when present);
      --hooks: the game_* inventory file (default: kit-meta/hooks.toml when present, else the
      atlas hook list);
      --gold: the cells proved in game, one per line (default: docs/coverage-gold.txt)";

/// The record table actions: one grid cell each.
const ACTIONS: [&str; 5] = ["new", "like", "override", "disable", "hook"];

/// `ti_*` constants that are not hook kinds: timing values of a trigger.
const NOT_HOOKS: [&str; 2] = ["ti_once", "ti_never"];

/// How many probes are lowered together: a refused one costs the batch again in halves.
const PROBES_AT_ONCE: usize = 128;

/// Where the golden tests and the in-game proofs live, from the UW folder.
const GOLDEN_REL: &str = "crates/uw_cli/tests/golden";
const CORE_GOLDEN_REL: &str = "crates/uw_core/tests/golden";
const CAN_WRITE_REL: &str = "crates/uw_cli/tests/can_write";
const HOOKS_REL: &str = "kit-meta/hooks.toml";
const GOLD_REL: &str = "docs/coverage-gold.txt";

/// What a `// covers:` tag has to show in the expected output to count.
enum Cell {
    /// `<table>.<action>`: the expected output holds the table's module file (`module_parties.py`).
    Table { file: String },
    /// `hook.<ti_name>` / `game_hook.<game_name>` / `op.<name>`: the expected output mentions the name.
    Named { name: String },
}

/// One sub-grid: how many of its cells a golden test proves, and which are still empty.
struct Grid {
    filled: usize,
    total: usize,
    /// Filled cells that are also in the gold file.
    gold: usize,
    /// The cells no test proves, in grid order.
    empty: Vec<String>,
}

impl Grid {
    fn percent(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            100.0 * self.filled as f64 / self.total as f64
        }
    }
}

/// A `// covers:` tag its own test does not prove.
struct Unproven {
    test: String,
    cell: String,
    reason: String,
}

/// How far the core language reaches into the kit: the words it can name and the ones that lower.
struct CoreWords {
    /// Kit properties a probe can be written for (not [`CoreWords::skipped`]).
    words: usize,
    /// Distinct Native operation names in the steps of [`CoreData::builtin`].
    reachable: usize,
    /// The atlas operation count.
    total: usize,
    /// Probeable words whose probe lowered without error.
    lowered: usize,
    /// Kit properties with an `{object}` subject no probe can write (no aspect, record witness
    /// or typed parameter stands for that subject).
    skipped: usize,
    /// Every probeable word that did not lower, with its error message.
    failed: Vec<(String, String)>,
}

impl CoreWords {
    fn percent(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            100.0 * self.reachable as f64 / self.total as f64
        }
    }
}

/// The whole measure: four sub-grids, the weighted number and what did not count.
struct Coverage {
    tables: Grid,
    hooks: Grid,
    game_hooks: Grid,
    ops: Grid,
    /// The kit words of the core language.
    core: CoreWords,
    /// How many snippets of `can_write/*.uw` can be written, of how many; `None` where the table is not.
    can_write: Option<(usize, usize)>,
    /// `0.5 × tables + 0.3 × hooks + 0.2 × ops`, in percent.
    overall: f64,
    /// Filled cells that are also in the gold file, in grid order.
    gold_cells: Vec<String>,
    unproven: Vec<Unproven>,
    /// List the empty hook and op cells too.
    all: bool,
    atlas: PathBuf,
    golden: PathBuf,
    /// The core golden folder that was read, when one was present.
    core_golden: Option<PathBuf>,
    /// The `game_*` inventory file that was read, when one was used.
    hooks_file: Option<PathBuf>,
    gold: PathBuf,
}

/// Every cell of the inventory, in grid order: tables, then hooks, then game hooks, then ops.
struct Inventory {
    tables: Vec<(String, Cell)>,
    hooks: Vec<(String, Cell)>,
    game_hooks: Vec<(String, Cell)>,
    ops: Vec<(String, Cell)>,
}

/// One golden test: its `// covers:` cells and its expected output, file by file.
struct Test {
    name: String,
    /// `error_*` golden: it proves no cell.
    error: bool,
    /// A core golden (`crates/uw_core/tests/golden`): only named cells can count from it.
    core: bool,
    cells: Vec<String>,
    expected: Vec<(String, String)>,
}

pub fn cmd(args: &[String]) -> ExitCode {
    let mut all = false;
    let mut json = false;
    let mut strict = false;
    let mut atlas = None;
    let mut golden = None;
    let mut core_golden = None;
    let mut hooks = None;
    let mut gold = None;
    let mut seen_value_flags: Vec<&str> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let flag = arg.as_str();
        // A repeated value flag used to silently overwrite the first path.
        if matches!(flag, "--atlas" | "--golden" | "--core-golden" | "--hooks" | "--gold") {
            if seen_value_flags.contains(&flag) {
                return crate::fail(&format!("{flag} was given twice\n{USAGE}"));
            }
            seen_value_flags.push(flag);
        }
        let mut path = |flag: &str| it.next().map(PathBuf::from).ok_or(format!("{flag} needs a path"));
        let result = match arg.as_str() {
            "--all" => {
                all = true;
                Ok(())
            }
            "--json" => {
                json = true;
                Ok(())
            }
            "--strict" => {
                strict = true;
                Ok(())
            }
            "--atlas" => path("--atlas").map(|path| atlas = Some(path)),
            "--golden" => path("--golden").map(|path| golden = Some(path)),
            "--core-golden" => path("--core-golden").map(|path| core_golden = Some(path)),
            "--hooks" => path("--hooks").map(|path| hooks = Some(path)),
            "--gold" => path("--gold").map(|path| gold = Some(path)),
            _ => Err(format!("unexpected argument '{arg}'\n{USAGE}")),
        };
        if let Err(message) = result {
            return crate::fail(&message);
        }
    }
    let home = crate::uw_home().unwrap_or_else(|| PathBuf::from("."));
    let golden = golden.unwrap_or_else(|| home.join(GOLDEN_REL));
    let gold = gold.unwrap_or_else(|| home.join(GOLD_REL));
    // The core goldens only ship with the repo: a missing default folder counts nothing, an
    // explicitly named one must exist (read_core_tests says so).
    let core_golden = match core_golden {
        Some(path) => Some(path),
        None => {
            let path = home.join(CORE_GOLDEN_REL);
            path.is_dir().then_some(path)
        }
    };
    let path = match crate::atlas_path(atlas) {
        Ok(path) => path,
        Err(message) => return crate::fail(&message),
    };
    let atlas = match Atlas::from_path(&path) {
        Ok(atlas) => atlas,
        Err(err) => return crate::fail(&format!("{}: {err}", path.display())),
    };
    // The game_* inventory: hooks.toml when there is one, else the atlas's own hook list.
    let (game_hooks, hooks_file) = match hooks {
        Some(path) => match read_game_hooks(&path) {
            Ok(names) => (names, Some(path)),
            Err(message) => return crate::fail(&message),
        },
        None => {
            let path = home.join(HOOKS_REL);
            if path.is_file() {
                match read_game_hooks(&path) {
                    Ok(names) => (names, Some(path)),
                    Err(message) => return crate::fail(&message),
                }
            } else {
                (atlas.hooks.clone(), None)
            }
        }
    };
    let mut report = match measure(&atlas, &path, &golden, &gold, core_golden.as_deref(), &game_hooks, hooks_file.as_deref(), all) {
        Ok(report) => report,
        Err(message) => return crate::fail(&message),
    };
    report.can_write = match can_write(&home.join(CAN_WRITE_REL)) {
        Ok(counted) => counted,
        Err(message) => return crate::fail(&message),
    };
    if json {
        println!("{}", report.json());
    } else {
        print!("{}", report.text());
    }
    if strict && !report.unproven.is_empty() {
        eprintln!("coverage: {} tag(s) without proof (--strict)", report.unproven.len());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Measures every cell of `atlas` against the golden tests in `golden`, the core goldens of
/// `core_golden` (named cells, plus table cells their record sections prove) and the gold list
/// in `gold`. `game_hook_names` is the `game_*`
/// inventory (from `hooks.toml`, or the atlas list when there is no such file).
#[allow(clippy::too_many_arguments)]
fn measure(
    atlas: &Atlas,
    source: &Path,
    golden: &Path,
    gold: &Path,
    core_golden: Option<&Path>,
    game_hook_names: &[String],
    hooks_file: Option<&Path>,
    all: bool,
) -> Result<Coverage, String> {
    let inventory = inventory(atlas, game_hook_names);
    let golds = read_gold(gold)?;
    let mut tests = read_tests(golden)?;
    if let Some(dir) = core_golden {
        tests.extend(read_core_tests(dir)?);
    }
    let mut lookup: Vec<(&str, &Cell)> = Vec::new();
    for grid in [&inventory.tables, &inventory.hooks, &inventory.game_hooks, &inventory.ops] {
        lookup.extend(grid.iter().map(|(name, cell)| (name.as_str(), cell)));
    }
    let mut filled: BTreeSet<&str> = BTreeSet::new();
    let mut unproven = Vec::new();
    // A gold entry that names no inventory cell (a typo, or a cell of another atlas) can never
    // count; list it like a tag without proof instead of letting it vanish silently.
    let gold_name = gold
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| gold.display().to_string());
    for cell in &golds {
        if !lookup.iter().any(|(name, _)| *name == cell.as_str()) {
            unproven.push(Unproven {
                test: gold_name.clone(),
                cell: cell.clone(),
                reason: "not a cell of the atlas inventory (from the gold file; check the spelling)".to_owned(),
            });
        }
    }
    for test in &tests {
        for tag in &test.cells {
            let Some((name, cell)) = lookup.iter().find(|(name, _)| *name == tag.as_str()) else {
                unproven.push(Unproven {
                    test: test.name.clone(),
                    cell: tag.clone(),
                    reason: "not a cell of the atlas inventory".to_owned(),
                });
                continue;
            };
            // A core golden's expected.ops holds no module file, so a table cell can only be
            // proven by the record sections the dump prints (`== new <kind> <table> … like …`
            // for new/like, `== native_edit <table> … record …` for override); the uw_cli
            // goldens prove table cells with their expected/module_*.py file instead.
            if test.core && matches!(cell, Cell::Table { .. }) {
                match core_table_proof(test, tag) {
                    Ok(()) => {
                        filled.insert(*name);
                    }
                    Err(reason) => unproven.push(Unproven { test: test.name.clone(), cell: tag.clone(), reason }),
                }
                continue;
            }
            match cell.proof(test) {
                Ok(()) => {
                    filled.insert(*name);
                }
                Err(reason) => unproven.push(Unproven { test: test.name.clone(), cell: tag.clone(), reason }),
            }
        }
    }
    let grid = |cells: &[(String, Cell)]| Grid {
        filled: cells.iter().filter(|(name, _)| filled.contains(name.as_str())).count(),
        total: cells.len(),
        gold: cells.iter().filter(|(name, _)| filled.contains(name.as_str()) && golds.contains(name)).count(),
        empty: cells
            .iter()
            .filter(|(name, _)| !filled.contains(name.as_str()))
            .map(|(name, _)| name.clone())
            .collect(),
    };
    let tables = grid(&inventory.tables);
    let hooks = grid(&inventory.hooks);
    let game_hooks = grid(&inventory.game_hooks);
    let ops = grid(&inventory.ops);
    let core = core_words(atlas)?;
    // The hooks weight covers both hook kinds together (ti_* and game_*).
    let hooks_total = hooks.total + game_hooks.total;
    let hooks_percent = if hooks_total == 0 {
        hooks.percent()
    } else {
        100.0 * (hooks.filled + game_hooks.filled) as f64 / hooks_total as f64
    };
    let overall = 0.5 * tables.percent() + 0.3 * hooks_percent + 0.2 * ops.percent();
    let gold_cells: Vec<String> = inventory
        .tables
        .iter()
        .chain(&inventory.hooks)
        .chain(&inventory.game_hooks)
        .chain(&inventory.ops)
        .filter(|(name, _)| filled.contains(name.as_str()) && golds.contains(name))
        .map(|(name, _)| name.clone())
        .collect();
    Ok(Coverage {
        tables,
        hooks,
        game_hooks,
        ops,
        core,
        can_write: None,
        overall,
        gold_cells,
        unproven,
        all,
        atlas: source.to_path_buf(),
        golden: golden.to_path_buf(),
        core_golden: core_golden.map(Path::to_path_buf),
        hooks_file: hooks_file.map(Path::to_path_buf),
        gold: gold.to_path_buf(),
    })
}

/// Counts the snippets of the table `tests/can_write.rs` holds to be true: those that are `ok`, and all of them.
/// It ships with the repo only, so a missing folder counts nothing.
fn can_write(folder: &Path) -> Result<Option<(usize, usize)>, String> {
    if !folder.is_dir() {
        return Ok(None);
    }
    let told = |path: &Path, err: std::io::Error| format!("{}: {err}", path.display());
    let (mut can, mut of) = (0, 0);
    for entry in std::fs::read_dir(folder).map_err(|err| told(folder, err))? {
        let path = entry.map_err(|err| told(folder, err))?.path();
        if path.extension().is_some_and(|ext| ext == "uw") {
            let text = std::fs::read_to_string(&path).map_err(|err| told(&path, err))?;
            for state in text.lines().filter_map(|line| line.strip_prefix("//# state:")) {
                can += usize::from(state.trim() == "ok");
                of += 1;
            }
        }
    }
    Ok(Some((can, of)))
}

/// Measures the core language's kit words against `atlas`: the Native names it can use, and how many
/// of its probeable words lower.
fn core_words(atlas: &Atlas) -> Result<CoreWords, String> {
    let data = CoreData::builtin().map_err(|err| err.to_string())?;
    let reachable: BTreeSet<&str> = data
        .properties
        .iter()
        .flat_map(|prop| prop.get.iter().chain(&prop.set).chain(&prop.cond).chain(&prop.run))
        .map(|step| step.op.as_str())
        .collect();
    let mut skipped = 0;
    let mut probes = Vec::new();
    for prop in data.properties.iter().filter(|prop| prop.kit) {
        match probe(prop, atlas) {
            Some(text) => probes.push((prop.path.as_str(), text)),
            None => skipped += 1,
        }
    }
    let texts: Vec<&str> = probes.iter().map(|(_, text)| text.as_str()).collect();
    let refused = refused_probes(&texts, atlas, &data);
    let words = probes.len();
    let lowered = words - refused.len();
    let failed = refused.into_iter().map(|(n, message)| (probes[n].0.to_owned(), message)).collect();
    Ok(CoreWords { words, reachable: reachable.len(), total: atlas.ops.len(), lowered, skipped, failed })
}

/// The probes that do not lower, by their place in `probes`, with what the compiler says of each.
/// One lowering costs nearly the same for one file as for many, so they go in together. The files a
/// refused batch names are lowered alone; where it names few of them its halves are tried, since one
/// mistake may hide another. So a word is refused only for its own probe.
fn refused_probes(probes: &[&str], atlas: &Atlas, data: &CoreData) -> BTreeMap<usize, String> {
    let mut refused = BTreeMap::new();
    let mut alone: Vec<usize> = Vec::new();
    let mut files: BTreeMap<usize, uw_core::ast::File> = BTreeMap::new();
    for (n, text) in probes.iter().enumerate() {
        let name = format!("uw_probe_{n}");
        match uw_core::parse(&name, &format!("{name}.uw"), &text.replace("uw_probe", &name)) {
            Ok(file) => drop(files.insert(n, file)),
            Err(_) => alone.push(n),
        }
    }
    let mut todo: Vec<Vec<usize>> = files.keys().copied().collect::<Vec<_>>().chunks(PROBES_AT_ONCE).map(<[usize]>::to_vec).collect();
    while let Some(batch) = todo.pop() {
        let together: Vec<uw_core::ast::File> = batch.iter().map(|n| files[n].clone()).collect();
        let Err(errors) = uw_core::lower::lower(&together, atlas, data) else { continue };
        let at_fault: BTreeSet<&str> = errors.iter().map(|error| error.file.trim_end_matches(".uw")).collect();
        let (named, rest): (Vec<usize>, Vec<usize>) = batch.iter().partition(|n| at_fault.contains(format!("uw_probe_{n}").as_str()));
        if batch.len() == 1 {
            alone.extend(batch);
        } else if named.len() * 8 >= batch.len() {
            alone.extend(named);
            todo.extend((!rest.is_empty()).then_some(rest));
        } else {
            todo.extend(batch.chunks(batch.len().div_ceil(2)).map(<[usize]>::to_vec));
        }
    }
    for n in alone {
        if let Err(message) = lower_probe(probes[n], atlas, data) {
            refused.insert(n, message);
        }
    }
    refused
}

/// Subjects a probe can name as a typed function parameter (`fn uw_probe(v: prop) { … }`) when
/// neither an aspect nor a record stands for the subject: a placed scene prop, an overlay and a
/// team number have no record to witness them, and the `player` namespace only resolves through
/// its aspects, never bare. These are the parameter shapes the kit probes themselves use
/// (`fn f(p: prop, t: team, o: ui)` and `pl: player` in `kit_readers`).
const FN_PARAM_SUBJECTS: [&str; 4] = ["prop", "ui", "team", "player"];

/// A written instance of `kind` taken from the atlas itself: the first named entry of the kind's
/// table (`troop` → `troops` → `troop.player`), the same derivation `foreign_getters` probes
/// with. `None` when the atlas holds no such table or named entry.
fn record_witness(atlas: &Atlas, kind: &str) -> Option<String> {
    let plural = match kind.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{kind}s"),
    };
    let table = atlas.tables.get(&plural)?;
    let name = table.entries.iter().find_map(|entry| entry.name.clone())?;
    Some(format!("{kind}.{name}"))
}

/// The probe program of one kit word, or `None` when its `{object}` subject has no written form
/// a probe can use. The subject is written, in order: through the player aspect (`agent` →
/// `player.agent`), as an atlas record witness (`party.main_party`), or as a typed probe
/// parameter (`v: prop`, see [`FN_PARAM_SUBJECTS`]). A word with no `{object}` is written by
/// its own path, whatever its subject.
fn probe(prop: &Property, atlas: &Atlas) -> Option<String> {
    let object = prop
        .get
        .iter()
        .chain(&prop.set)
        .chain(&prop.cond)
        .chain(&prop.run)
        .flat_map(|step| step.args.iter())
        .any(|arg| arg == "{object}");
    let head = prop.path.split('(').next().unwrap_or(&prop.path);
    let (base, param_subject) = if object {
        let (subject, name) = head.split_once('.')?;
        if subject == "agent" {
            (format!("player.agent.{name}"), None)
        } else if let Some(witness) = record_witness(atlas, subject) {
            (format!("{witness}.{name}"), None)
        } else if FN_PARAM_SUBJECTS.contains(&subject) {
            (format!("v.{name}"), Some(subject.to_owned()))
        } else {
            return None;
        }
    } else {
        (head.to_owned(), None)
    };
    let expr = match prop.path.split_once('(').and_then(|(_, inner)| inner.strip_suffix(')')) {
        Some(inner) => {
            let args: Vec<&str> = inner
                .split(',')
                .map(|part| part.trim().trim_start_matches('{').trim_end_matches('}'))
                .filter(|name| !name.is_empty())
                .map(|name| {
                    match uw_core::lower::kit::param_unit(name) {
                        "text" => "\"uw\"",
                        "position" => "(1, 1)",
                        _ => "1",
                    }
                })
                .collect();
            format!("{base}({})", args.join(", "))
        }
        None => base,
    };
    // A callable position getter gives a place, not a number: read it through a temporary
    // (`let q = v.order_position(0)` then `q.x` — a chained call result does not parse).
    let callable = prop.path.contains('(');
    let get_lines = |target: &str| -> String {
        if prop.vector && callable {
            format!("let q = {expr}\n  {target} = q.x\n")
        } else {
            format!("{target} = {expr}\n")
        }
    };
    let set_value = if prop.vector || prop.unit.as_deref() == Some("position") { "(1, 1)" } else { "1" };
    match param_subject {
        // `every`/`when` blocks are top-level only, so a parameter probe is plain statements
        // in a `fn` (a local scratch for the read, an `if` for the condition).
        Some(subject) => {
            let mut text = format!("fn uw_probe(v: {subject}) {{\n  let r = 0\n");
            if !prop.get.is_empty() {
                text.push_str(&format!("  {}", get_lines("r")));
            }
            if !prop.set.is_empty() {
                let _ = writeln!(text, "  {expr} = {set_value}");
            }
            if !prop.cond.is_empty() {
                let _ = writeln!(text, "  if {expr} {{\n    r = 1\n  }}");
            }
            if !prop.run.is_empty() {
                let _ = writeln!(text, "  {expr}");
            }
            text.push_str("}\n");
            Some(text)
        }
        None => {
            let mut text = String::new();
            if !prop.get.is_empty() {
                text.push_str("var agent.uw_probe = 0\n");
                let _ = writeln!(text, "every frame {{\n  {}\n}}", get_lines("player.agent.uw_probe").trim_end());
            }
            if !prop.set.is_empty() {
                let _ = writeln!(text, "every frame {{\n  {expr} = {set_value}\n}}");
            }
            if !prop.cond.is_empty() {
                let _ = writeln!(text, "when {expr} {{\n  every frame {{\n  }}\n}}");
            }
            if !prop.run.is_empty() {
                let _ = writeln!(text, "every frame {{\n  {expr}\n}}");
            }
            Some(text)
        }
    }
}

/// Parses and lowers one probe program; `Err` is the first line the compiler refuses.
fn lower_probe(text: &str, atlas: &Atlas, data: &CoreData) -> Result<(), String> {
    let file = uw_core::parse("uw_probe", "uw_probe.uw", text)
        .map_err(|errors| errors.into_iter().map(|err| err.to_string()).collect::<Vec<_>>().join("; "))?;
    uw_core::lower::lower(&[file], atlas, data).map(|_| ()).map_err(|errors| {
        errors.into_iter().map(|err| err.to_string()).collect::<Vec<_>>().join("; ")
    })
}

impl Cell {
    /// Proves the cell from `test`'s expected output, or says what is missing.
    fn proof(&self, test: &Test) -> Result<(), String> {
        if test.error {
            return Err("an error_ test proves no cell".to_owned());
        }
        match self {
            Cell::Table { file } => {
                // The module file merely being present proves nothing (an untouched copy
                // would count): the proof is a patch call in it.
                if test.expected.iter().any(|(name, text)| name == file && text.contains("_uw.")) {
                    Ok(())
                } else {
                    Err(format!("its expected output has no patch call for {file}"))
                }
            }
            Cell::Named { name } => {
                if test.expected.iter().any(|(_, text)| mentions(text, name)) {
                    Ok(())
                } else {
                    Err(format!("its expected output never mentions {name}"))
                }
            }
        }
    }
}

/// Proves a table cell from a core golden's `expected.ops`:
/// - `new` / `like`: `== new <kind> <table> <id> like none|<source>`
/// - `override`: `== native_edit <table> …` (record, op-block, conditional, text), or `== override scripts <name>`
/// - `disable`: `== override scripts <name>` followed by `(emptied)`, or `== native_edit <table> … ops replace …`
///   followed by `eq 1, 0` or `(none)`
/// - `hook`: `== scene_prop …` (`scene_props`), `== item …` (`items`), `== map_icon …` (`map_icons`),
///   `== simple_trigger … (event …)` (`simple_triggers`), `== mission_trigger … (event …)` (`mission_templates`),
///   `== presentation … ti_on_presentation_*` (`presentations`).
fn core_table_proof(test: &Test, tag: &str) -> Result<(), String> {
    if test.error {
        return Err("an error_ test proves no cell".to_owned());
    }
    let Some((table, action)) = tag.rsplit_once('.') else {
        return Err(format!("{tag} is not a <table>.<action> cell"));
    };
    let all_lines: Vec<&str> = test
        .expected
        .iter()
        .flat_map(|(_, text)| text.lines())
        .collect();
    let native_edit_matches_table = |target: Option<&str>| -> bool {
        let Some(tok) = target else { return false };
        tok == table || tok.strip_prefix(table).is_some_and(|rest| rest.starts_with('#'))
    };
    let found = all_lines.iter().enumerate().any(|(idx, line)| {
        let mut words = line.split_whitespace();
        match action {
            "new" | "like" => {
                // == new <kind> <table> <id> like <source> (<origin>)
                words.next() == Some("==")
                    && words.next() == Some("new")
                    && words.next().is_some()
                    && words.next() == Some(table)
                    && words.next().is_some()
                    && words.next() == Some("like")
                    && words.next().is_some_and(|source| (source == "none") == (action == "new"))
            }
            "override" => {
                if words.next() != Some("==") {
                    return false;
                }
                match words.next() {
                    Some("native_edit") => {
                        if !native_edit_matches_table(words.next()) {
                            return false;
                        }
                        // Record, text, conditional, or non-disable ops edit proves override.
                        let next_line = all_lines.get(idx + 1).map(|l| l.trim()).unwrap_or("");
                        let is_disable_only = line.contains(" ops replace ")
                            && (next_line == "eq 1, 0" || next_line == "(none)");
                        !is_disable_only
                    }
                    Some("override") => {
                        table == "scripts"
                            && words.next() == Some("scripts")
                            && words.next().is_some()
                    }
                    _ => false,
                }
            }
            "disable" => {
                if words.next() != Some("==") {
                    return false;
                }
                let next_line = all_lines.get(idx + 1).map(|l| l.trim()).unwrap_or("");
                match words.next() {
                    Some("override") => {
                        table == "scripts"
                            && words.next() == Some("scripts")
                            && words.next().is_some()
                            && (next_line == "(emptied)" || next_line == "(none)")
                    }
                    Some("native_edit") => {
                        native_edit_matches_table(words.next())
                            && line.contains(" ops replace ")
                            && (next_line == "eq 1, 0" || next_line == "(none)")
                    }
                    _ => false,
                }
            }
            "hook" => {
                if words.next() != Some("==") {
                    return false;
                }
                match table {
                    "scene_props" => words.next() == Some("scene_prop") && words.next().is_some(),
                    "items" => words.next() == Some("item") && words.next().is_some(),
                    "map_icons" => words.next() == Some("map_icon") && words.next().is_some(),
                    "simple_triggers" => {
                        words.next() == Some("simple_trigger") && line.contains("(event ")
                    }
                    "mission_templates" => {
                        words.next() == Some("mission_trigger") && line.contains("(event ")
                    }
                    "presentations" => {
                        words.next() == Some("presentation") && line.contains("ti_on_presentation_")
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    });
    if found {
        Ok(())
    } else {
        Err(format!(
            "a core golden proves a table cell only with its dump section (`== new … {table} …`, \
             `== native_edit {table} …`, `== override scripts …`, or hook section); its expected.ops \
             has no such section for {tag}"
        ))
    }
}

/// The cells of the inventory: every table × [`ACTIONS`], every `ti_*` hook kind, every
/// `game_*` engine hook of `game_hook_names` and every op name.
fn inventory(atlas: &Atlas, game_hook_names: &[String]) -> Inventory {
    let mut tables = Vec::with_capacity(atlas.tables.len() * ACTIONS.len());
    for (name, table) in &atlas.tables {
        for action in ACTIONS {
            let file = format!("{}.py", table.module);
            tables.push((format!("{name}.{action}"), Cell::Table { file }));
        }
    }
    let mut hooks: Vec<(String, Cell)> = atlas
        .constants
        .iter()
        .filter(|constant| constant.name.starts_with("ti_") && !NOT_HOOKS.contains(&constant.name.as_str()))
        .map(|constant| {
            let name = constant.name.clone();
            (format!("hook.{name}"), Cell::Named { name })
        })
        .collect();
    hooks.sort_by(|a, b| a.0.cmp(&b.0));
    hooks.dedup_by(|a, b| a.0 == b.0);
    let mut game_hooks: Vec<(String, Cell)> = game_hook_names
        .iter()
        .map(|name| (format!("game_hook.{name}"), Cell::Named { name: name.clone() }))
        .collect();
    game_hooks.sort_by(|a, b| a.0.cmp(&b.0));
    game_hooks.dedup_by(|a, b| a.0 == b.0);
    let mut ops: Vec<(String, Cell)> = atlas
        .ops
        .iter()
        .map(|op| (format!("op.{}", op.name), Cell::Named { name: op.name.clone() }))
        .collect();
    ops.sort_by(|a, b| a.0.cmp(&b.0));
    ops.dedup_by(|a, b| a.0 == b.0);
    Inventory { tables, hooks, game_hooks, ops }
}

/// The `game_*` names of a `hooks.toml`: its top-level `[game_*]` tables, sorted, without repeats.
/// Only the table headers are read; the channels and comments of the file are not coverage's
/// business.
fn parse_game_hooks(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix('[').and_then(|rest| rest.strip_suffix(']')))
        .map(str::trim)
        .filter(|name| name.starts_with("game_"))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The `game_*` inventory of `path`, or why it has none.
fn read_game_hooks(path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let names = parse_game_hooks(&text);
    if names.is_empty() {
        return Err(format!("{}: no [game_*] entries", path.display()));
    }
    Ok(names)
}

impl Coverage {
    /// The cells the output lists as empty: the table grid alone, or all four grids with `--all`.
    fn empty(&self) -> Vec<&str> {
        let mut empty: Vec<&str> = self.tables.empty.iter().map(String::as_str).collect();
        if self.all {
            empty.extend(self.hooks.empty.iter().map(String::as_str));
            empty.extend(self.game_hooks.empty.iter().map(String::as_str));
            empty.extend(self.ops.empty.iter().map(String::as_str));
        }
        empty
    }

    /// Plain output: the four grids, the weighted number, the tags without proof, the empty cells.
    fn text(&self) -> String {
        let mut out = String::from("coverage (silver: a golden test proves the cell; gold: proved in game too)\n");
        for (label, grid) in
            [("tables", &self.tables), ("hooks", &self.hooks), ("game", &self.game_hooks), ("ops", &self.ops)]
        {
            let _ = writeln!(
                out,
                "  {label:<7} {:>4}/{:<4} {:>5.1}%   gold {}",
                grid.filled,
                grid.total,
                grid.percent(),
                grid.gold
            );
        }
        let _ = writeln!(out, "  overall (0.5 tables, 0.3 hooks incl. game hooks, 0.2 ops): {:.1}%", self.overall);
        if !self.unproven.is_empty() {
            let _ = writeln!(out, "tag without proof: {}", self.unproven.len());
            for item in &self.unproven {
                let _ = writeln!(out, "  {}: {} ({})", item.test, item.cell, item.reason);
            }
        }
        let empty = self.empty();
        let label = if self.all { "empty cells" } else { "empty table cells" };
        let _ = writeln!(out, "{label}: {}", empty.len());
        for cell in empty {
            let _ = writeln!(out, "  {cell}");
        }
        let _ = writeln!(
            out,
            "core language: kit words {}, ops reachable {}/{} ({:.1}%), lowered {}/{}, skipped {}",
            self.core.words,
            self.core.reachable,
            self.core.total,
            self.core.percent(),
            self.core.lowered,
            self.core.words,
            self.core.skipped
        );
        if let Some((can, of)) = self.can_write {
            let _ = writeln!(out, "can write: {can} of {of}");
        }
        if self.all {
            for (word, error) in &self.core.failed {
                // One line per failed word: a multi-line error's continuation lines would
                // otherwise read as further failed words to any line-based consumer.
                let _ = writeln!(out, "  {word}: {}", error.replace('\n', " · "));
            }
        }
        out
    }

    /// [`Coverage::text`] as one JSON object.
    fn json(&self) -> String {
        let grid = |grid: &Grid| {
            serde_json::json!({
                "filled": grid.filled,
                "total": grid.total,
                "percent": round1(grid.percent()),
                "gold": grid.gold,
            })
        };
        let unproven: Vec<serde_json::Value> = self
            .unproven
            .iter()
            .map(|item| serde_json::json!({"test": item.test, "cell": item.cell, "reason": item.reason}))
            .collect();
        serde_json::json!({
            "atlas": self.atlas.display().to_string(),
            "golden": self.golden.display().to_string(),
            "core_golden": self.core_golden.as_ref().map(|path| path.display().to_string()),
            "hooks_file": self.hooks_file.as_ref().map(|path| path.display().to_string()),
            "gold_file": self.gold.display().to_string(),
            "tables": grid(&self.tables),
            "hooks": grid(&self.hooks),
            "game_hooks": grid(&self.game_hooks),
            "ops": grid(&self.ops),
            "overall": round1(self.overall),
            "core": {
                "words": self.core.words,
                "reachable": self.core.reachable,
                "total": self.core.total,
                "percent": round1(self.core.percent()),
                "lowered": self.core.lowered,
                "skipped": self.core.skipped,
            },
            "can_write": self.can_write.map(|(can, of)| serde_json::json!({"ok": can, "total": of})),
            "gold_cells": self.gold_cells,
            "empty": self.empty(),
            "tags_without_proof": unproven,
        })
        .to_string()
    }
}

/// One decimal place: the percentages the output prints (and the JSON holds).
fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// `name` in `text` as a whole word: several op names (`eq`, `ge`, `lt`) would otherwise match
/// inside a longer word and a tag would count without its proof.
fn mentions(text: &str, name: &str) -> bool {
    let hay = text.as_bytes();
    let needle = name.as_bytes();
    if needle.is_empty() || hay.len() < needle.len() {
        return false;
    }
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    (0..=hay.len() - needle.len()).any(|start| {
        &hay[start..start + needle.len()] == needle
            && (start == 0 || !word(hay[start - 1]))
            && (start + needle.len() == hay.len() || !word(hay[start + needle.len()]))
    })
}

/// The cells a golden `input.uw` claims, from its `// covers: <cell>` lines.
fn covers(text: &str) -> Vec<String> {
    let mut cells = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("//") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix("covers:") else {
            continue;
        };
        cells.extend(
            rest.split(|c: char| c.is_whitespace() || c == ',')
                .filter(|cell| !cell.is_empty())
                .map(str::to_owned),
        );
    }
    cells
}

/// Every golden test folder under `golden`, sorted by name.
fn read_tests(golden: &Path) -> Result<Vec<Test>, String> {
    let entries = std::fs::read_dir(golden).map_err(|err| format!("{}: {err}", golden.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    let mut tests = Vec::new();
    for dir in dirs {
        let input = dir.join("input.uw");
        if !input.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&input).map_err(|err| format!("{}: {err}", input.display()))?;
        let name = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        tests.push(Test {
            error: name.starts_with("error_"),
            core: false,
            cells: covers(&text),
            expected: read_expected(&dir.join("expected"))?,
            name,
        });
    }
    Ok(tests)
}

/// Every core golden case under `core_golden`: its `// covers:` tags and its `expected.ops` (the
/// one proof file a core case has; there is no `expected/` folder and no module file, so table
/// cells count only through the record sections the dump prints — see [`core_table_proof`]).
/// Names carry a `core:` prefix so an unproven tag says which tree it came from.
fn read_core_tests(core_golden: &Path) -> Result<Vec<Test>, String> {
    let entries =
        std::fs::read_dir(core_golden).map_err(|err| format!("{}: {err}", core_golden.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    let mut tests = Vec::new();
    for dir in dirs {
        let input = dir.join("input.uw");
        if !input.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&input).map_err(|err| format!("{}: {err}", input.display()))?;
        let folder = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let ops_path = dir.join("expected.ops");
        let expected = if ops_path.is_file() {
            let ops = std::fs::read_to_string(&ops_path).map_err(|err| format!("{}: {err}", ops_path.display()))?;
            vec![("expected.ops".to_owned(), ops)]
        } else {
            Vec::new()
        };
        tests.push(Test {
            error: folder.starts_with("error_"),
            core: true,
            cells: covers(&text),
            expected,
            name: format!("core:{folder}"),
        });
    }
    Ok(tests)
}

/// The files of a test's `expected/` folder, sorted: file name and text.
fn read_expected(dir: &Path) -> Result<Vec<(String, String)>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    let mut expected = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        expected.push((name, text));
    }
    Ok(expected)
}

/// The cells proved in game: one per line, `#` lines and blanks skipped. No file means
/// no gold cell (a fresh checkout keeps the silver number).
fn read_gold(path: &Path) -> Result<BTreeSet<String>, String> {
    if !path.is_file() {
        return Ok(BTreeSet::new());
    }
    let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_core::lower::Step;

    /// A kit word with the given steps; the tests write the ops and templates by hand.
    fn word(path: &str, get: &[(&str, &[&str])], set: &[(&str, &[&str])], cond: &[(&str, &[&str])]) -> Property {
        let steps = |raw: &[(&str, &[&str])]| -> Vec<Step> {
            raw.iter()
                .map(|(op, args)| Step { op: (*op).to_owned(), args: args.iter().map(|arg| (*arg).to_owned()).collect() })
                .collect()
        };
        Property {
            path: path.to_owned(),
            unit: None,
            set_unit: None,
            get: steps(get),
            set: steps(set),
            cond: steps(cond),
            run: Vec::new(),
            aliases: Default::default(),
            vector: false,
            kit: true,
        }
    }

    /// The small coverage fixture atlas (its `parties` table holds `main_party`).
    fn atlas() -> Atlas {
        Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_coverage.json")).expect("fixture atlas")
    }

    #[test]
    fn the_probe_of_a_getter_a_setter_and_a_condition() {
        let atlas = atlas();
        let getter = word("agent.hit_points", &[("store_agent_hit_points", &["{dest}", "{object}"])], &[], &[]);
        assert_eq!(
            probe(&getter, &atlas).expect("an agent getter is probeable"),
            "var agent.uw_probe = 0\nevery frame {\n  player.agent.uw_probe = player.agent.hit_points\n}\n"
        );

        let setter = word("agent.speed_modifier", &[], &[("agent_set_speed_modifier", &["{object}", "{value}"])], &[]);
        assert_eq!(
            probe(&setter, &atlas).expect("an agent setter is probeable"),
            "every frame {\n  player.agent.speed_modifier = 1\n}\n"
        );

        let condition = word("agent.is_alive", &[], &[], &[("agent_is_alive", &["{object}"])]);
        assert_eq!(
            probe(&condition, &atlas).expect("an agent condition is probeable"),
            "when player.agent.is_alive {\n  every frame {\n  }\n}\n"
        );

        // No `{object}`: the path stands for itself, whatever its subject.
        let global = word("mission.timer_c_msec", &[("store_mission_timer_c_msec", &["{dest}"])], &[], &[]);
        assert_eq!(
            probe(&global, &atlas).expect("a subjectless getter is probeable"),
            "var agent.uw_probe = 0\nevery frame {\n  player.agent.uw_probe = mission.timer_c_msec\n}\n"
        );

        // Another subject with an `{object}` is written through its atlas record witness: the
        // fixture's first party is `main_party`, so the probe reads `party.main_party.gold`.
        let party = word("party.gold", &[("store_party_gold", &["{dest}", "{object}"])], &[], &[]);
        assert_eq!(
            probe(&party, &atlas).expect("a party getter is probeable through its record"),
            "var agent.uw_probe = 0\nevery frame {\n  player.agent.uw_probe = party.main_party.gold\n}\n"
        );

        // `player` bare resolves only through its aspects, so a player word is a typed
        // probe parameter too, as plain statements (no `every` inside a `fn`).
        let player = word("player.value_of_original_items", &[("player_get_value_of_original_items", &["{dest}", "{object}"])], &[], &[]);
        assert_eq!(
            probe(&player, &atlas).expect("a player getter is probeable as a parameter"),
            "fn uw_probe(v: player) {\n  let r = 0\n  r = v.value_of_original_items\n}\n"
        );

        // A subject with no record table (`prop`, `team`) is likewise a typed probe parameter.
        let prop_getter = word("prop.team", &[("scene_prop_get_team", &["{dest}", "{object}"])], &[], &[]);
        assert_eq!(
            probe(&prop_getter, &atlas).expect("a prop getter is probeable as a parameter"),
            "fn uw_probe(v: prop) {\n  let r = 0\n  r = v.team\n}\n"
        );

        // A subject with no written form at all (`anim` has no `anims` table to witness it)
        // still cannot be probed.
        let other = word("anim.x", &[("some_anim_get_x", &["{dest}", "{object}"])], &[], &[]);
        assert_eq!(probe(&other, &atlas), None);
    }

    #[test]
    fn a_refused_probe_takes_no_other_with_it() {
        let atlas = atlas();
        let data = CoreData::builtin().expect("builtin CoreData");
        let good = "fn uw_probe() {\n  let r = 0\n}\n";
        let probes = [good, good, "var = = 1\n", good, "fn uw_probe() {\n  let r = no_such_word\n}\n"];
        let refused = refused_probes(&probes, &atlas, &data);
        assert_eq!(refused.keys().copied().collect::<Vec<_>>(), [2, 4], "{refused:?}");
        assert!(refused[&4].contains("no_such_word"), "{refused:?}");
        assert!(refused_probes(&[], &atlas, &data).is_empty());
    }

    #[test]
    fn what_can_be_written_is_counted_from_the_states() {
        let dir = std::env::temp_dir().join(format!("uw-can-write-count-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(can_write(&dir), Ok(None));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.uw"), "//# one\n//# state: ok\n//# two\n//# state: missing 5\n").unwrap();
        std::fs::write(dir.join("b.uw"), "//# three\n//# state: ok\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "//# state: ok\n").unwrap();
        let counted = can_write(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(counted, Ok(Some((2, 3))));
    }

    /// Probe programs are in-memory synthetic files: their diagnostics name `uw_probe.uw`
    /// directly, never a `features/` folder the project may not have.
    #[test]
    fn probe_diagnostics_do_not_assume_a_features_folder() {
        let atlas = atlas();
        let data = CoreData::builtin().expect("builtin CoreData");
        let err = lower_probe("var = = 1\n", &atlas, &data).unwrap_err();
        assert!(err.contains("uw_probe.uw:1:"), "{err}");
        assert!(!err.contains("features/"), "{err}");
    }

    #[test]
    fn a_record_witness_is_the_first_named_entry_of_the_kinds_table() {
        let atlas = atlas();
        assert_eq!(record_witness(&atlas, "party").as_deref(), Some("party.main_party"));
        assert_eq!(record_witness(&atlas, "troop"), None, "the fixture holds no troops table");
    }

    #[test]
    fn a_short_op_name_only_counts_as_a_whole_word() {
        assert!(mentions("(eq, \"$x\", 1)", "eq"));
        assert!(!mentions("(sequence, \"$x\")", "eq"));
        assert!(mentions("(troop_add_gold, trp_player, 10)", "troop_add_gold"));
        assert!(!mentions("(troop_add_gold, trp_player, 10)", "add"));
    }

    #[test]
    fn covers_reads_the_tag_lines_only() {
        let text = "mod x\n// covers: menus.new, op.assign\n// covers: hook.ti_once\n// not a tag\n";
        assert_eq!(covers(text), ["menus.new", "op.assign", "hook.ti_once"]);
    }

    #[test]
    fn game_hooks_come_from_the_top_level_tables_of_hooks_toml() {
        let text = "# comment\n[game_start]\nchannels = []\n[other]\nx = 1\n\
                    [game_get_troop_wage]\ncomment = [\"script_game_get_troop_wage\"]\n\
                    [game_start]\n";
        assert_eq!(parse_game_hooks(text), ["game_get_troop_wage", "game_start"]);
        assert!(parse_game_hooks("// no tables here\n").is_empty());
    }
}
