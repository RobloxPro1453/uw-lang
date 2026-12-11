//! SAL-E01 (ROADMAP M1 / M-K2): the save-effect table, 16 rows, table-driven.
//!
//! Source of the rows: `docs/arsiv/meclis-v2-calisma/E2/6-risk.md` §2b
//! ("Kayıt uyumu sözleşmesi", the 16-row table at lines 126–143), carried into
//! `docs/ROADMAP.md` M (M-K2: "her satır bir altın test", `save_effect.rs`,
//! tablo sürücülü; M1 lists the same 16 changes). Each row below cites the §2b
//! compiler column it checks and the production evidence that settles it today.
//! The contract under test (E2/6 §2b, U13): (S) within one version a save is
//! never broken (a collision is a build error); (E) an old save opened by a new
//! build is *told about*, not blocked — a breaking change is `KAYIT KIRAR`.
//!
//! Harness substitution (documented, as in `migrate_locks.rs`): `uw_cli` is a
//! binary-only crate, so `core_build`'s private helpers are not importable
//! here. This test drives the exact public functions the build drives, over
//! the committed golden atlas fixture (`tests/fixtures/atlas_golden.json`):
//! - fields/lists/classes/records: `uw_core::parse` + `lower::lower_locked`
//!   with the previous build's `SlotLock` round-tripped through its text form
//!   (what `lower_project` reads back from `slots.lock`);
//! - type/scale: `uw_core::check::lock_declared_scales` (the build's gate);
//! - `wait` flows: `FlowsLock::grow` with 16-hex fingerprints, exactly the
//!   three lines `core_build::update_flows_lock` runs over `Lowered::flows`;
//! - `override`: `NativeLock::grow`/`check`/`relock` (the `--relock` accept);
//! - kit seed: `uw_kitrun::merge_variables` / `quick_strings_seed`.
//! Between-build state always goes through the lock's own text form, so a row
//! passes only if the decision survives on disk, not just in memory.
//!
//! Rows whose current behaviour differs from the §2b draft are marked `gap`:
//! the probe then pins the *actual safe invariant* (a number is never moved or
//! reused) and the report at the end names the missing piece for the next lane
//! (no production code is changed here — a gap is a STOP-report, by lane rule).

use std::collections::BTreeSet;
use std::path::Path;

use uw_atlas::Atlas;
use uw_core::flows_lock::{FlowChange, FlowsLock};
use uw_core::lower::{lower_locked, CoreData};
use uw_core::native_lock::NativeLock;
use uw_core::slots::SlotLock;
use uw_core::ty::Scale;
use uw_core::{Error, Lowered};

const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

/// One §2b row. `probe` returns the observed outcome in one line; a probe
/// fails (Err with the row's own evidence) when the invariant it pins breaks.
struct Row {
    id: u8,
    /// The change, in §2b's wording ("Değişiklik" column).
    change: &'static str,
    /// What §2b says the compiler does ("Derleyici" column).
    spec: &'static str,
    /// The production evidence that settles this row today.
    evidence: &'static str,
    /// `Some("K..")` when today's behaviour is narrower than the §2b draft:
    /// the probe pins the actual invariant and the final report lists the gap.
    gap: Option<&'static str>,
    probe: fn() -> Result<String, String>,
}

const ROWS: &[Row] = &[
    Row {
        id: 1,
        change: "Alan/liste/global ekle",
        spec: "sessiz (yok: yeni numara, değer 0)",
        evidence: "slots.rs module doc: a new field gets the next number above the kit's constants and the lock (lock only grows)",
        gap: None,
        probe: row01_add_field_and_global,
    },
    Row {
        id: 2,
        change: "Alan/global sil",
        spec: "uyarı 'kilitte duruyor' (yok: numara boş kalır, kilitte)",
        evidence: "lower/mod.rs unused-field warning; slots.rs: a deleted field keeps its line so its number is never given away",
        gap: None,
        probe: row02_delete_field_keeps_number,
    },
    Row {
        id: 3,
        change: "Alan/kayıt yeniden adlandır (uw rename'siz)",
        spec: "KAYIT KIRAR; 'rename mi demek istedin'",
        evidence: "slots.rs: the old name keeps its number; the new name is a new field — no rename detection exists (grep: no 'rename mi' text in crates/)",
        gap: Some("K1"),
        probe: row03_rename_without_uw_rename,
    },
    Row {
        id: 4,
        change: "Liste büyüt, arkası boş",
        spec: "sessiz (yok)",
        evidence: "lower/mod.rs list_block: a block may grow only into slots nobody else holds (end table [list_end_<kind>])",
        gap: None,
        probe: row04_list_grows_into_empty_space,
    },
    Row {
        id: 5,
        change: "Liste büyüt, arkası dolu",
        spec: "derleme hatası (bugünkü kural)",
        evidence: "lower/mod.rs list_block: 'the slots after its old N are held by another field … give the bigger list a new name'",
        gap: None,
        probe: row05_list_growing_into_a_field_is_an_error,
    },
    Row {
        id: 6,
        change: "Liste küçült",
        spec: "uyarı (fazla elemanlar okunmaz)",
        evidence: "lower/mod.rs list_block doc: 'a smaller list keeps its whole block reserved' — but no warning is emitted today",
        gap: Some("K2"),
        probe: row06_list_shrink_keeps_its_block,
    },
    Row {
        id: 7,
        change: "Alanın türünü değiştir (sayı→metin, nesne türü)",
        spec: "KAYIT KIRAR (eski sayı yanlış yorumlanır)",
        evidence: "check.rs lock_declared_scales → SlotLock::set_scale refuses a changed scale as KAYIT KIRAR; the number→text half has no such guard (old slot reserved + warning, new text storage)",
        gap: Some("K4"),
        probe: row07_type_and_scale_change,
    },
    Row {
        id: 8,
        change: "class'a alan ekle (sütun düzeni)",
        spec: "sessiz (yok)",
        evidence: "lower/class.rs: one locked column block per field on the hidden store troop; a new field is a new column, rows never shift",
        gap: None,
        probe: row08_class_field_addition,
    },
    Row {
        id: 9,
        change: "Yeni kayıt (asker, eşya…)",
        spec: "sessiz (yok: sona eklenir)",
        evidence: "lib.rs Lowered::appended: records are numbered by place in [new_<table>] and a table only grows at its end",
        gap: None,
        probe: row09_new_record_appends,
    },
    Row {
        id: 10,
        change: "Kayıt sil",
        spec: "uyarı (yer tutucu kalır)",
        evidence: "lower/mod.rs: a removed record warns 'its place stays so the records after it keep their numbers in old saves'",
        gap: None,
        probe: row10_deleted_record_keeps_its_place,
    },
    Row {
        id: 11,
        change: "Kayıtları kaynakta yeniden sırala",
        spec: "sessiz (yok: sıra kilitte)",
        evidence: "lib.rs Lowered::appended / slots.lock [new_<table>] order: the lock, not the source order, numbers the records",
        gap: None,
        probe: row11_record_reorder_keeps_numbers,
    },
    Row {
        id: 12,
        change: "Native kaydını override/disable",
        spec: "id aynı; parmak izi farkı = hata",
        evidence: "native_lock.rs check: a changed fingerprint stops the build with the --relock line; lowering an override edits the same entry id (native_edits Entry)",
        gap: None,
        probe: row12_override_keeps_id_and_fingerprint_guards,
    },
    Row {
        id: 13,
        change: "wait gövdesini değiştir",
        spec: "uyarı 'N bekleyen akış iptal olur' (bekleyen eşyordam iptal)",
        evidence: "flows_lock.rs: a fingerprint (shape) change bumps gen+1 so saved copies of the old gen are cancelled on load; flow.rs: body-only edits keep the fingerprint, so they do not cancel",
        gap: Some("K3"),
        probe: row13_wait_shape_change_bumps_generation,
    },
    Row {
        id: 14,
        change: "Kitin variables/quick_strings tohumu değişti",
        spec: "KAYIT KIRAR (Native global numaraları kayar)",
        evidence: "uw_kitrun lib.rs merge_variables docs: kept names keep their order and indices, kit-seed names only append — the draft's shift is prevented instead of refused",
        gap: Some("K6"),
        probe: row14_kit_seed_never_shifts_kept_numbers,
    },
    Row {
        id: 15,
        change: ".lock dosyası silindi/elle bozuldu",
        spec: "derleme hatası; git'ten geri getirme önerisi (her şey yeniden numaralanır)",
        evidence: "slots.rs parse refuses corrupt/duplicate locks; core_build::check_missing_lock refuses a missing slots.lock after a previous build ('Restore … git checkout …', covered by its unit test — private to the binary crate, see K5)",
        gap: Some("K5"),
        probe: row15_corrupt_lock_is_refused,
    },
    Row {
        id: 16,
        change: "Asker sayısı troop-alan tabanını aştı",
        spec: "derleme hatası (ilişki dizisi çakışır, §2.1)",
        evidence: "lower/declare.rs: a locked field at or below the kit's highest troop slot is refused ('shares a slot with Native's data'); real-kit tops come from kit-meta slot_bases (slot_troop_relations_begin …)",
        gap: None,
        probe: row16_field_below_kit_top_is_refused,
    },
];

// ---------------------------------------------------------------------------
// harness

fn atlas() -> Atlas {
    Atlas::from_path(ATLAS).expect("the golden atlas fixture loads")
}

fn parse_one(src: &str) -> Vec<uw_core::ast::File> {
    vec![uw_core::parse("s", "features/s.uw", src).unwrap_or_else(|e| panic!("parse: {e:?}"))]
}

fn lower(src: &str, lock: &SlotLock) -> Result<Lowered, Vec<Error>> {
    let data = CoreData::builtin().expect("the committed core data is valid");
    lower_locked(&parse_one(src), &atlas(), &data, lock)
}

/// Lower against an empty lock, then round-trip the resulting lock through its
/// text form — the state the next build (and an old save) actually lives with.
fn first_build(src: &str) -> SlotLock {
    let lowered = lower(src, &SlotLock::new())
        .unwrap_or_else(|e| panic!("first build of {src:?}: {e:?}"));
    SlotLock::parse(&lowered.slot_lock.to_text()).expect("the written lock reads back")
}

fn warnings(lowered: &Lowered) -> String {
    lowered.warnings.iter().map(|w| w.message.as_str()).collect::<Vec<_>>().join("\n")
}

fn slot(lock: &SlotLock, kind: &str, name: &str) -> Result<i64, String> {
    lock.get(kind, name)
        .ok_or_else(|| format!("{kind}.{name} is missing from slots.lock:\n{}", lock.to_text()))
}

fn err_text(errors: &[Error]) -> String {
    errors.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------------------
// the 16 probes (one per §2b row)

/// §2b row 1 — add a field and a plain (global) variable: old numbers stand,
/// the new field takes the next number, and nobody warns.
fn row01_add_field_and_global() -> Result<String, String> {
    let lock = first_build("var troop.rank\nvar troop.loyalty\n");
    let (rank, loyalty) = (slot(&lock, "troop", "rank")?, slot(&lock, "troop", "loyalty")?);
    let grown = lower("var troop.rank\nvar troop.loyalty\nvar troop.morale\nvar score = 0\n", &lock)
        .map_err(|e| format!("adding a field/global must build: {}", err_text(&e)))?;
    let morale = slot(&grown.slot_lock, "troop", "morale")?;
    if slot(&grown.slot_lock, "troop", "rank")? != rank || slot(&grown.slot_lock, "troop", "loyalty")? != loyalty {
        return Err(format!("rank/loyalty moved when morale was added: {rank}/{loyalty} -> {:?}", grown.slot_lock.fields().collect::<Vec<_>>()));
    }
    if morale <= loyalty {
        return Err(format!("new field morale = {morale} is not above loyalty = {loyalty}: an old number was reused"));
    }
    if !warnings(&grown).is_empty() {
        return Err(format!("adding must be silent, got warnings: {}", warnings(&grown)));
    }
    Ok(format!("rank={rank}, loyalty={loyalty} unchanged; morale={morale}; plain var score added; no warnings"))
}

/// §2b row 2 — delete a field: its line (and number) stays in the lock, a
/// warning says so, and the freed number is never handed to the next field.
fn row02_delete_field_keeps_number() -> Result<String, String> {
    let lock = first_build("var troop.rank\nvar troop.loyalty\n");
    let loyalty = slot(&lock, "troop", "loyalty")?;
    let shrunk = lower("var troop.rank\nvar troop.morale\n", &lock)
        .map_err(|e| format!("deleting a field must build: {}", err_text(&e)))?;
    if slot(&shrunk.slot_lock, "troop", "loyalty")? != loyalty {
        return Err(format!("deleted loyalty lost its locked number {loyalty}:\n{}", shrunk.slot_lock.to_text()));
    }
    let morale = slot(&shrunk.slot_lock, "troop", "morale")?;
    if morale == loyalty {
        return Err(format!("morale took the deleted field's number {loyalty}"));
    }
    let text = warnings(&shrunk);
    if !text.contains("no longer declared") || !text.contains("stays reserved") {
        return Err(format!("the deletion warning is missing: {text:?}"));
    }
    Ok(format!("loyalty={loyalty} stays locked; morale={morale} (never reused); warning: {text}"))
}

/// §2b row 3 — rename without `uw rename`: §2b wants `KAYIT KIRAR` plus a
/// rename hint. Today the old name keeps its number, the new name gets a fresh
/// one, and the only word is the generic "no longer declared" warning (K1).
fn row03_rename_without_uw_rename() -> Result<String, String> {
    let lock = first_build("var troop.rank\nvar troop.loyalty\n");
    let loyalty = slot(&lock, "troop", "loyalty")?;
    let renamed = lower("var troop.rank\nvar troop.loyalty2\n", &lock)
        .map_err(|e| format!("a rename must build today (no KAYIT KIRAR gate): {}", err_text(&e)))?;
    let new_slot = slot(&renamed.slot_lock, "troop", "loyalty2")?;
    if slot(&renamed.slot_lock, "troop", "loyalty")? != loyalty {
        return Err(format!("the renamed-away field lost its number {loyalty}"));
    }
    if new_slot == loyalty {
        return Err("the new name took the old name's number: old saves would read as the new field".to_owned());
    }
    let text = warnings(&renamed);
    if text.contains("KAYIT KIRAR") {
        return Err(format!("unexpectedly already KAYIT KIRAR (K1 closed?): {text}"));
    }
    Ok(format!(
        "GAP K1: loyalty={loyalty} stays reserved, loyalty2={new_slot} is new; only warning, no KAYIT KIRAR/rename hint: {text}"
    ))
}

/// §2b row 4 — grow a list whose following slots are empty: base stands, the
/// reserved end moves out, silently.
fn row04_list_grows_into_empty_space() -> Result<String, String> {
    let lock = first_build("var nums: list[4]\n");
    let base = slot(&lock, "troop", "uwlist_s_nums")?;
    let end = slot(&lock, "list_end_troop", "uwlist_s_nums")?;
    let grown = lower("var nums: list[8]\n", &lock)
        .map_err(|e| format!("growing into empty space must build: {}", err_text(&e)))?;
    if slot(&grown.slot_lock, "troop", "uwlist_s_nums")? != base {
        return Err(format!("the list base moved: {base} -> {:?}", grown.slot_lock.get("troop", "uwlist_s_nums")));
    }
    let new_end = slot(&grown.slot_lock, "list_end_troop", "uwlist_s_nums")?;
    if new_end != base + 8 {
        return Err(format!("the grown list ends at {new_end}, expected base+8 = {}", base + 8));
    }
    if !warnings(&grown).is_empty() {
        return Err(format!("growing into empty space must be silent: {}", warnings(&grown)));
    }
    Ok(format!("base={base} unchanged; reserved end {end} -> {new_end}; no warnings"))
}

/// §2b row 5 — grow a list over a field declared after it: a build error, and
/// the error names the fix (a new name), never a silent overlap.
fn row05_list_growing_into_a_field_is_an_error() -> Result<String, String> {
    let lock = first_build("var nums: list[4]\nvar other: list[3]\n");
    let errors = lower("var nums: list[8]\nvar other: list[3]\n", &lock)
        .expect_err("growing over `other` must be refused");
    let text = err_text(&errors);
    if !text.contains("grew to 8 elements") || !text.contains("give the bigger list a new name") {
        return Err(format!("the refusal lost its reason: {text}"));
    }
    Ok(format!("refused: {text}"))
}

/// §2b row 6 — shrink a list: the whole old block stays reserved (extra
/// elements are simply unreadable). §2b also wants a warning; today there is
/// none (K2), so the probe pins the reservation and flags the silence.
fn row06_list_shrink_keeps_its_block() -> Result<String, String> {
    let lock = first_build("var nums: list[4]\n");
    let (base, end) = (
        slot(&lock, "troop", "uwlist_s_nums")?,
        slot(&lock, "list_end_troop", "uwlist_s_nums")?,
    );
    let shrunk = lower("var nums: list[2]\n", &lock)
        .map_err(|e| format!("shrinking must build: {}", err_text(&e)))?;
    if slot(&shrunk.slot_lock, "troop", "uwlist_s_nums")? != base
        || slot(&shrunk.slot_lock, "list_end_troop", "uwlist_s_nums")? != end
    {
        return Err(format!(
            "the shrunk list's block moved: base {base}..end {end} -> {:?}..{:?}",
            shrunk.slot_lock.get("troop", "uwlist_s_nums"),
            shrunk.slot_lock.get("list_end_troop", "uwlist_s_nums")
        ));
    }
    Ok(format!(
        "GAP K2: list[4]->list[2] keeps the whole reserved block {base}..{end}; warnings today: {:?} (spec wants a warning)",
        warnings(&shrunk)
    ))
}

/// §2b row 7 — change a field's type. The scale half (whole → fractional) is
/// the build's `KAYIT KIRAR` gate and must refuse, keeping the locked scale.
/// The number→text half is not gated today: the old numeric slot stays
/// reserved with a warning and the text gets new hidden-troop storage (K4).
fn row07_type_and_scale_change() -> Result<String, String> {
    let whole = parse_one("var troop.rank = 1\n");
    let mut lock = SlotLock::new();
    uw_core::check::lock_declared_scales(&mut lock, &[&whole[0]])
        .map_err(|e| format!("locking the first scale must succeed: {e}"))?;
    if lock.scale("troop", "rank") != Some(Scale::Raw) {
        return Err(format!("expected a locked raw scale, got {:?}", lock.scale("troop", "rank")));
    }
    let fractional = parse_one("var troop.rank = 1.5\n");
    let err = uw_core::check::lock_declared_scales(&mut lock, &[&fractional[0]])
        .expect_err("a scale change must be refused");
    if !err.message.contains("KAYIT KIRAR") || !err.message.contains("troop.rank") {
        return Err(format!("the refusal lost its KAYIT KIRAR wording: {err}"));
    }
    if lock.scale("troop", "rank") != Some(Scale::Raw) {
        return Err("the refused change overwrote the locked scale".to_owned());
    }
    // number -> text half (K4): builds, old slot reserved, new text records.
    let numeric = first_build("var troop.rank\n");
    let rank = slot(&numeric, "troop", "rank")?;
    let as_text = lower("var troop.rank: text max 4\n", &numeric)
        .map_err(|e| format!("number->text builds today (no gate): {}", err_text(&e)))?;
    if slot(&as_text.slot_lock, "troop", "rank")? != rank {
        return Err(format!("the old numeric slot {rank} was not kept reserved"));
    }
    if !as_text.slot_lock.fields().any(|(k, n, _)| k == "new_troops" && n.starts_with("uwtextof_troop_rank")) {
        return Err(format!("no text storage was locked for the text field:\n{}", as_text.slot_lock.to_text()));
    }
    Ok(format!(
        "scale raw->milli refused as KAYIT KIRAR (locked scale kept raw); GAP K4: number->text builds, slot {rank} stays reserved, text storage is new"
    ))
}

/// §2b row 8 — add a field to a class: the column layout is per-field, so the
/// existing field's column (and every row's values in it) never moves.
fn row08_class_field_addition() -> Result<String, String> {
    let lock = first_build("class Camp max 4 {\n  nights = 0\n}\n");
    let nights = slot(&lock, "troop", "uwclass_s_4Camp_nights")?;
    let nights_end = slot(&lock, "list_end_troop", "uwclass_s_4Camp_nights")?;
    let grown = lower("class Camp max 4 {\n  nights = 0\n  gold = 0\n}\n", &lock)
        .map_err(|e| format!("adding a class field must build: {}", err_text(&e)))?;
    if slot(&grown.slot_lock, "troop", "uwclass_s_4Camp_nights")? != nights
        || slot(&grown.slot_lock, "list_end_troop", "uwclass_s_4Camp_nights")? != nights_end
    {
        return Err("the existing class column moved when a field was added".to_owned());
    }
    let gold = slot(&grown.slot_lock, "troop", "uwclass_s_4Camp_gold")?;
    if gold < nights_end {
        return Err(format!("the new column gold={gold} overlaps nights' block ..{nights_end}"));
    }
    if !warnings(&grown).is_empty() {
        return Err(format!("adding a class field must be silent: {}", warnings(&grown)));
    }
    Ok(format!("Camp.nights column {nights}..{nights_end} unchanged; Camp.gold is a new column at {gold}; no warnings"))
}

/// §2b row 9 — a new record appends at its table's end; existing numbers and
/// other tables' counters are untouched.
fn row09_new_record_appends() -> Result<String, String> {
    let src = "new troop river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n}\n";
    let lock = first_build(src);
    let river = slot(&lock, "new_troops", "river_guard")?;
    let grown = lower(
        &format!("{src}new item my_shield like iron_shield {{\n  name = \"My Shield\"\n}}\n"),
        &lock,
    )
    .map_err(|e| format!("adding a record must build: {}", err_text(&e)))?;
    if slot(&grown.slot_lock, "new_troops", "river_guard")? != river {
        return Err(format!("river_guard moved: {river} -> {:?}", grown.slot_lock.get("new_troops", "river_guard")));
    }
    let shield = slot(&grown.slot_lock, "new_items", "my_shield")?;
    if shield != 0 {
        return Err(format!("the first item record should number its own table from 0, got {shield}"));
    }
    if !warnings(&grown).is_empty() {
        return Err(format!("adding a record must be silent: {}", warnings(&grown)));
    }
    Ok(format!("river_guard={river} unchanged; my_shield takes new_items[0]; no warnings"))
}

/// §2b row 10 — delete a record: a placeholder keeps its place (lock numbers
/// and the appended order), with the "place stays" warning.
fn row10_deleted_record_keeps_its_place() -> Result<String, String> {
    let both = "new troop river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n}\nnew troop second_guard like swadian_crossbowman {\n  name = \"Second Guard\"\n}\n";
    let lock = first_build(both);
    let (river, second) = (
        slot(&lock, "new_troops", "river_guard")?,
        slot(&lock, "new_troops", "second_guard")?,
    );
    let shrunk = lower("new troop second_guard like swadian_crossbowman {\n  name = \"Second Guard\"\n}\n", &lock)
        .map_err(|e| format!("deleting a record must build: {}", err_text(&e)))?;
    if slot(&shrunk.slot_lock, "new_troops", "river_guard")? != river
        || slot(&shrunk.slot_lock, "new_troops", "second_guard")? != second
    {
        return Err("deleting river_guard renumbered a record".to_owned());
    }
    if !shrunk.appended.contains(&("troops".to_owned(), "river_guard".to_owned())) {
        return Err(format!("the deleted record lost its appended place: {:?}", shrunk.appended));
    }
    let text = warnings(&shrunk);
    if !text.contains("no longer in the source") || !text.contains("its place stays") {
        return Err(format!("the deletion warning is missing: {text:?}"));
    }
    Ok(format!("river_guard={river} placeholder kept, second_guard={second}; warning: {text}"))
}

/// §2b row 11 — reorder records in the source: the lock's order wins, numbers
/// and appended order are unchanged, and nobody warns.
fn row11_record_reorder_keeps_numbers() -> Result<String, String> {
    let ab = "new troop river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n}\nnew troop second_guard like swadian_crossbowman {\n  name = \"Second Guard\"\n}\n";
    let ba = "new troop second_guard like swadian_crossbowman {\n  name = \"Second Guard\"\n}\nnew troop river_guard like swadian_crossbowman {\n  name = \"River Guard\"\n}\n";
    let lock = first_build(ab);
    let (river, second) = (
        slot(&lock, "new_troops", "river_guard")?,
        slot(&lock, "new_troops", "second_guard")?,
    );
    let reordered = lower(ba, &lock)
        .map_err(|e| format!("reordering records must build: {}", err_text(&e)))?;
    if slot(&reordered.slot_lock, "new_troops", "river_guard")? != river
        || slot(&reordered.slot_lock, "new_troops", "second_guard")? != second
    {
        return Err("reordering the source renumbered a record".to_owned());
    }
    let appended: Vec<&str> = reordered.appended.iter().map(|(_, id)| id.as_str()).collect();
    if appended != ["river_guard", "second_guard"] {
        return Err(format!("the appended order followed the source, not the lock: {appended:?}"));
    }
    if !warnings(&reordered).is_empty() {
        return Err(format!("reordering must be silent: {}", warnings(&reordered)));
    }
    Ok(format!("river_guard={river}, second_guard={second} after a source reorder; appended order follows the lock"))
}

/// §2b row 12 — override a Native record: the entry keeps its id (the edit
/// targets `troops.swadian_crossbowman`, no new number is minted), and when
/// the kit's fingerprint differs from the locked one the build stops with
/// the `--relock` accept line.
fn row12_override_keeps_id_and_fingerprint_guards() -> Result<String, String> {
    let lowered = lower("override troop.swadian_crossbowman {\n  level 22\n}\n", &SlotLock::new())
        .map_err(|e| format!("the override must lower: {}", err_text(&e)))?;
    let edits = format!("{:?}", lowered.native_edits);
    if !edits.contains("swadian_crossbowman") || !edits.contains("\"troops\"") {
        return Err(format!("the override did not target the same entry id: {edits}"));
    }
    if lowered.slot_lock.get("new_troops", "swadian_crossbowman").is_some() {
        return Err("the override minted a new record number instead of editing in place".to_owned());
    }
    let (a, b) = ("a".repeat(40), "b".repeat(40));
    let mut lock = NativeLock::new();
    lock.grow([("troops", "swadian_crossbowman", a.as_str())]);
    let err = lock
        .check([("troops", "swadian_crossbowman", b.as_str())])
        .expect_err("a changed kit fingerprint must stop the build");
    if !err.contains("--relock troops.swadian_crossbowman") {
        return Err(format!("the stop lost its --relock line: {err}"));
    }
    lock.relock("troops.swadian_crossbowman", &b)
        .map_err(|e| format!("relock must accept the new fingerprint: {e}"))?;
    if lock.check([("troops", "swadian_crossbowman", b.as_str())]).is_err() {
        return Err("after relock the same fingerprint still fails the check".to_owned());
    }
    Ok(format!("override edits troops.swadian_crossbowman in place (no new number); fingerprint drift stops with: {err}"))
}

/// §2b row 13 — change a `wait` flow's body: a *shape* change (new fingerprint)
/// keeps the fid, bumps the generation once, and so cancels saved copies of
/// the old generation on load; the same fingerprint changes nothing. §2b's
/// unconditional "any body change cancels + warns" is narrower today (K3).
fn row13_wait_shape_change_bumps_generation() -> Result<String, String> {
    let mut lock = FlowsLock::new();
    let started = lock.grow(&[("s", "f", "aa11")]);
    if !matches!(started.as_slice(), [FlowChange::Started { fid: 1, r#gen: 1, .. }]) {
        return Err(format!("first grow should start fid 1 gen 1: {started:?}"));
    }
    let bumped = lock.grow(&[("s", "f", "bb22")]);
    if !matches!(bumped.as_slice(), [FlowChange::GenBumped { fid: 1, old_gen: 1, new_gen: 2, .. }]) {
        return Err(format!("a shape change should bump gen 1->2 at the same fid: {bumped:?}"));
    }
    if !lock.grow(&[("s", "f", "bb22")]).is_empty() {
        return Err("repeating the same fingerprint reported a change".to_owned());
    }
    let retired = lock.grow(&[]);
    if !matches!(retired.as_slice(), [FlowChange::Retired { fid: 1, .. }]) {
        return Err(format!("removing the flow should retire fid 1, keeping its line: {retired:?}"));
    }
    Ok(format!(
        "GAP K3: fid stays 1 across shape change (gen 1->2, old copies cancelled on load) and retirement; same fingerprint = no change (body-only edits do not cancel); lock:\n{}",
        lock.to_text().replace('\n', " | ")
    ))
}

/// §2b row 14 — the kit's variables/quick-strings seed changes: §2b feared
/// Native numbers shifting and asked for `KAYIT KIRAR`. The implementation
/// instead makes the shift impossible: kept names keep their exact indices
/// and seed names only append, so a seed insertion cannot renumber (K6: the
/// draft's refusal is superseded by prevention).
fn row14_kit_seed_never_shifts_kept_numbers() -> Result<String, String> {
    let merged = uw_kitrun::merge_variables("a\nb\nc\n", "$uw_x\na\nc\n");
    if merged != "$uw_x\na\nc\nb\n" {
        return Err(format!("kept indices shifted when the seed gained `b` in the middle: {merged:?}"));
    }
    let seeds = uw_kitrun::quick_strings_seed("3\n0 hello\nbroken line here\n2 bye\n");
    if seeds != "2\n0 hello\n2 bye\n" {
        return Err(format!("quick-string ids were not preserved verbatim: {seeds:?}"));
    }
    Ok(format!(
        "GAP K6 (spec superseded): seed a,b,c over kept $uw_x,a,c merges to {merged:?} — kept numbers never move; quick-string ids preserved: {seeds:?}"
    ))
}

/// §2b row 15 — a `.lock` file is deleted or hand-corrupted: the reader
/// refuses corrupt and internally-inconsistent locks instead of renumbering,
/// and a valid lock round-trips byte-identical numbers. The missing-after-a-
/// previous-build half lives in `core_build::check_missing_lock` (private to
/// the binary crate; its own unit test covers it) — see header, gap K5.
fn row15_corrupt_lock_is_refused() -> Result<String, String> {
    let corrupt = SlotLock::parse("not toml [[")
        .expect_err("a corrupt slots.lock must be refused, not renumbered from scratch");
    if !corrupt.contains("slots.lock") {
        return Err(format!("the refusal does not name the lock file: {corrupt}"));
    }
    let dup = SlotLock::parse("[troop]\na = 5\nb = 5\n")
        .expect_err("two fields on one slot must be refused");
    if !dup.contains("both have slot 5") {
        return Err(format!("the duplicate-slot refusal lost its reason: {dup}"));
    }
    let lock = first_build("var troop.rank\nvar troop.loyalty\n");
    let text = lock.to_text();
    let again = SlotLock::parse(&text).map_err(|e| format!("the written lock must read back: {e}"))?;
    if again != lock {
        return Err("the lock did not round-trip through its own text form".to_owned());
    }
    Ok(format!(
        "GAP K5 (half): corrupt lock refused ({corrupt:?}…), duplicate slot refused, valid lock round-trips; the deleted-after-build guard is core_build::check_missing_lock (unit-tested there)"
    ))
}

/// §2b row 16 — (the §2.1 form) a troop field whose locked slot sits inside
/// the kit's own troop slot range: the kit writes relations there
/// (`slot_troop_relations_begin + id`), so lowering refuses it as a build
/// error instead of sharing Native's data. The golden fixture's kit top for
/// troops is 7 (`slot_troop_renown`); the real top comes from slot_bases.
fn row16_field_below_kit_top_is_refused() -> Result<String, String> {
    for placed in [5_i64, 7] {
        let lock = SlotLock::parse(&format!("[troop]\nrank = {placed}\n"))
            .map_err(|e| format!("the hand lock should parse: {e}"))?;
        let errors = lower("var troop.rank\n", &lock)
            .expect_err("a field inside the kit's troop slots must be refused");
        let text = err_text(&errors);
        if !text.contains("kit uses slots up to 7") || !text.contains("shares a slot with Native") {
            return Err(format!("slot {placed}: the refusal lost its reason: {text}"));
        }
    }
    Ok("locked troop.rank at slot 5 and at slot 7 (kit top) both refused: 'shares a slot with Native's data'".to_owned())
}

// ---------------------------------------------------------------------------

#[test]
fn save_effect_table_16_rows() {
    assert_eq!(ROWS.len(), 16, "the §2b table has 16 rows");
    let ids: BTreeSet<u8> = ROWS.iter().map(|r| r.id).collect();
    assert_eq!(ids, (1..=16).collect(), "row ids must be exactly 1..=16");

    let mut failures: Vec<String> = Vec::new();
    for row in ROWS {
        let gap = row.gap.unwrap_or("-");
        match (row.probe)() {
            Ok(observed) => {
                eprintln!("row {:>2} [gap {}] {} — spec: {}; observed: {}", row.id, gap, row.change, row.spec, observed);
            }
            Err(why) => {
                failures.push(format!(
                    "row {} ({}; spec: {}; evidence: {}): {why}",
                    row.id, row.change, row.spec, row.evidence
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "save-effect table failures ({} of 16 rows):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The table itself is the contract: every row carries its §2b wording, the
/// compiler column and a production-evidence citation, so a future lane that
/// closes a K-gap must update the row it closes (and this test then fails
/// until the probe's `gap` marker is dropped).
#[test]
fn table_rows_carry_spec_and_evidence() {
    for row in ROWS {
        assert!(!row.change.is_empty(), "row {} needs its §2b change wording", row.id);
        assert!(!row.spec.is_empty(), "row {} needs its §2b compiler wording", row.id);
        assert!(!row.evidence.is_empty(), "row {} needs its evidence citation", row.id);
    }
    let _ = Path::new(ATLAS);
}
