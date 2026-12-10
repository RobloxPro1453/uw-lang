//! E14 step 1 (ROADMAP E14, night audit R7): the migration gate. The same project, built through
//! the legacy front end (`uw_syntax` + `uw_check`, the route `build::check_sources` drives) and
//! through the core front end (`uw_core::parse` + `lower_locked`, the route
//! `core_build::lower_project` drives), must give its appended records the same numbers — a saved
//! game stores a record by its place in its table, so a project migrated from the old front end to
//! the new one must not renumber anything (E1/10 (c)5; R9).
//!
//! Harness substitution (documented, because the exact production entry points cannot be driven
//! from an integration test): `uw_cli` is a binary-only crate (no library target), so
//! `build::check_sources` and `core_build::lower_project` are not importable here. This test drives
//! the exact public functions those call, over the same fixture atlas the golden harness uses
//! (`tests/fixtures/atlas_golden.json`, schemas from `kit-meta/records`):
//! - legacy: `uw_syntax::parse` + `uw_check::check_with_schemas` (what `check_sources` does after
//!   parsing; lib files omitted — the project uses no lib word);
//! - core: `uw_core::parse` + `uw_core::lower::lower_locked` with an empty `SlotLock` (what
//!   `lower_project` does after reading the project and pruning by imports; the project below is
//!   `main.uw` importing its one feature, so nothing is pruned), plus the fresh-project branch of
//!   `core_build::assign_modules` (`module_part`: `main.uw` → `main`, `features/guards.uw` →
//!   `guards`), which `lower_locked` alone does not do.
//!
//! What is compared, genuinely:
//! - `[new_troops]` / `[new_items]` numbers. The core side's numbers are read from the
//!   `slots.lock` text the lowering returns (`Lowered::slot_lock`). The legacy side writes no
//!   `slots.lock` at all (neither `build::check_sources` nor `build_checked` touches one; the
//!   legacy path only emits `NewRecord` patches), so its numbers are the implicit ones: the order
//!   its `add_entry` appends land in each table, per table, starting at 0 (`uw_emit` groups patches
//!   by module keeping patch order). Comparing the two is the migration question: does the core
//!   lock number the explicit records exactly where the legacy append order put them?
//! - `[modules]` placements (file → engine-name part). The legacy side has none (the concept does
//!   not exist there); the core side carries the assignments above. Gate definition (integrator,
//!   2026-12-11): the gate is the `[new_*]` number equality; `[modules]` is pinned as core-only
//!   presence, not equality, since the legacy side has no slots.lock to compare against.
//!
//! Both lock texts are printed in the assertion messages, so a red run shows the exact contents
//! of both sides.

use std::collections::BTreeMap;
use std::path::Path;

use uw_core::lower::{lower_locked, CoreData};
use uw_core::slots::SlotLock;
use uw_diag::SourceFile;

const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");
const SCHEMAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/records");

/// The project in legacy spelling: two troops and an item copied `like` a Native record, the item
/// between the troops so a per-table counter (not a global one) is what is being compared.
const LEGACY_INPUT: &str = "mod migrate_gate\n\n\
troop river_guard like swadian_crossbowman {\n    name \"River Guard\"\n    plural_name \"River Guards\"\n}\n\n\
item my_sword like iron_shield {\n    name \"My Sword\"\n}\n\n\
troop second_guard like swadian_crossbowman {\n    name \"Second Guard\"\n}\n";

/// The same project in core spelling (`main.uw` + `features/guards.uw`).
const CORE_MAIN: &str = "import guards\n";
const CORE_GUARDS: &str = "new troop river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n  plural_name = \"River Guards\"\n}\n\n\
new item my_sword like iron_shield {\n  name = \"My Sword\"\n}\n\n\
new troop second_guard like swadian_crossbowman {\n  name = \"Second Guard\"\n}\n";

/// The record schemas (`kit-meta/records`), as the golden harness loads them.
fn schemas() -> Vec<uw_decomp::records::Schema> {
    ["troops.toml", "parties.toml", "factions.toml", "items.toml", "skills.toml"]
        .iter()
        .map(|name| {
            uw_decomp::records::Schema::from_path(Path::new(SCHEMAS).join(name))
                .unwrap_or_else(|e| panic!("the {name} schema loads: {e}"))
        })
        .collect()
}

/// Legacy route: parse + check, then number the `NewRecord` patches per table in patch order —
/// the places the emitted `add_entry` appends give them in the built module (the legacy path
/// writes no `slots.lock`, so this implicit numbering is all it ever had).
fn legacy_numbers() -> BTreeMap<(String, String), i64> {
    let mut atlas = uw_atlas::Atlas::from_path(ATLAS).expect("the golden atlas fixture loads");
    // The game names `check_sources` installs when the mod has no `names.uw` (golden harness).
    atlas.set_game_names(&uw_decomp::names::pairs(&uw_decomp::names::derive(&atlas)));
    let file = SourceFile::new("input.uw", LEGACY_INPUT.to_owned());
    let tree = uw_syntax::parse(&file.text).unwrap_or_else(|d| panic!("legacy parse: {}", d.render(&file)));
    let sources = vec![uw_check::Source { file: file.clone(), tree }];
    let checked = uw_check::check_with_schemas(&atlas, &sources, "migrate_gate", &schemas())
        .map_err(|errors| errors.iter().map(|e| e.diag.render(&file)).collect::<Vec<_>>().join("\n"))
        .expect("the legacy project checks");
    let mut numbers: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut next: BTreeMap<String, i64> = BTreeMap::new();
    for patch in &checked.patches {
        if matches!(patch.action, uw_check::Action::NewRecord { .. }) {
            let slot = next.entry(patch.var.clone()).or_default();
            numbers.insert((patch.var.clone(), patch.entry.clone()), *slot);
            *slot += 1;
        }
    }
    numbers
}

/// Core route: parse `main.uw` + `features/guards.uw`, assign the fresh-project module parts the
/// way `core_build::assign_modules` does, lower locked against an empty lock, and read the
/// `[new_<table>]` numbers out of the `slots.lock` the lowering returns.
fn core_lock() -> SlotLock {
    let atlas = uw_atlas::Atlas::from_path(ATLAS).expect("the golden atlas fixture loads");
    let mut lock = SlotLock::new();
    // `assign_modules` on a project that was never built: every file keeps the part of its place
    // (`module_part`), recorded in the lock before lowering.
    let mut files = Vec::new();
    for (feature, path, part, text) in [
        ("main", "main.uw", "main", CORE_MAIN),
        ("guards", "features/guards.uw", "guards", CORE_GUARDS),
    ] {
        lock.set_module(path, part);
        let mut file = uw_core::parse(feature, path, text)
            .unwrap_or_else(|errs| panic!("core parse of {path}: {errs:?}"));
        file.module = part.to_owned();
        files.push(file);
    }
    let data = CoreData::builtin().expect("the committed core data is valid");
    let lowered = lower_locked(&files, &atlas, &data, &lock)
        .unwrap_or_else(|errs| panic!("core lowering: {errs:?}"));
    lowered.slot_lock
}

/// The `[new_<table>]` numbers of a lock, as `(table, id) -> number`.
fn lock_numbers(lock: &SlotLock) -> BTreeMap<(String, String), i64> {
    lock.fields()
        .filter_map(|(kind, name, slot)| kind.strip_prefix("new_").map(|table| ((table.to_owned(), name.to_owned()), slot)))
        .collect()
}

/// A readable rendering of a number map (the legacy side has no lock file to print).
fn render_numbers(label: &str, numbers: &BTreeMap<(String, String), i64>) -> String {
    let mut out = format!("{label}\n");
    let mut table = "";
    for ((t, id), slot) in numbers {
        if *t != table {
            table = t;
            out.push_str(&format!("[new_{table}]\n"));
        }
        out.push_str(&format!("{id} = {slot}\n"));
    }
    out
}

#[test]
fn migrate_gate_same_project_same_numbers() {
    let legacy = legacy_numbers();
    let lock = core_lock();
    let core_numbers = lock_numbers(&lock);
    let core_text = lock.to_text();

    // Non-vacuity: both sides must actually have numbered the project's three records.
    assert_eq!(legacy.len(), 3, "legacy side numbered {} records: {legacy:?}", legacy.len());
    assert_eq!(core_numbers.len(), 3, "core side numbered {} records:\n{core_text}", core_numbers.len());

    let legacy_text = render_numbers(
        "legacy side: no slots.lock is written; implicit per-table append numbers:",
        &legacy,
    );
    assert_eq!(
        legacy, core_numbers,
        "E14 gate: [new_troops]/[new_items] numbers differ between the front ends\n{legacy_text}\ncore side slots.lock:\n{core_text}"
    );

    // [modules] is core-only by design (integrator decision, 2026-12-11): the legacy front end
    // writes no slots.lock at all and has no module-placement concept, so byte equality of the
    // whole lock text can never hold. The E14 gate is therefore the [new_*] number equality
    // asserted above; here we only pin that the core side records both project files' parts.
    let core_modules: BTreeMap<String, String> =
        lock.modules().map(|(path, part)| (path.to_owned(), part.to_owned())).collect();
    assert_eq!(
        core_modules.get("main.uw").map(String::as_str),
        Some("main"),
        "core [modules] must place main.uw\ncore side slots.lock:\n{core_text}"
    );
    assert_eq!(
        core_modules.get("features/guards.uw").map(String::as_str),
        Some("guards"),
        "core [modules] must place features/guards.uw\ncore side slots.lock:\n{core_text}"
    );
}
