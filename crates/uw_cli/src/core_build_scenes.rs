//! SAL-D05 (ROADMAP J5, J-K3a): the scene-file copy and the `new scene` binding of a core build.
//!
//! A `new scene <id> like <native scene> { … }` record (lowered by `uw_core` into
//! [`uw_core::NewRecord`] with table `scenes`) is only half a scene: the engine also reads the
//! scene's layout from a `.sco` file in the module's `SceneObj/` folder, named after the scene's
//! kit reference (`scn_<id>.sco` — the naming every `SceneObj/*.sco` file of a shipped mod
//! follows). This module is that other half, kept separate from `core_build.rs` so the lanes do
//! not collide (the SAL-C20 pattern): the integrator declares the module, calls
//! [`apply_scenes`] from the `before_install` closure of `core_build::run` (which
//! `build::build_checked_with` runs after the kit build and before the install, with the staging
//! folder — so a scene copied into `staging/out/SceneObj/` is what gets installed, also under
//! `--no-install`), and prints [`SceneCopyReport`] (one line for the copies, one warning per
//! unused file). Nothing here is wired yet; `core_build::run` does not call it at base `6db0324`.
//!
//! The binding (ROADMAP J-K3a: "`assets/scenes/x.sco` + `new scene.x { terrain_code = … }`"):
//!
//! - the modder's scene file lives at `assets/scenes/<id>.sco`, the id spelled exactly as in the
//!   `new scene <id>` record (J1's asset identity: the file name is the name, lowercase
//!   `a-z0-9_`);
//! - every `new scene` record must have that file: a missing one stops the copy with an error
//!   naming the scene, its record's origin (`features/x.uw:<line>`) and the expected path, and
//!   nothing is copied — a scene without its layout file would fail only in the game, which is
//!   exactly the silent half-shipping this binding exists to prevent. (Whether a scene whose
//!   flags generate its terrain (`sf_generate`, the `random_scene` family of
//!   `module_scenes.py`) still needs a `.sco` is unverified game evidence — K-item in the lane
//!   report; until the J-3 game test answers it, there is no exemption and no dummy file is
//!   invented here.)
//! - a `.sco` file under `assets/scenes/` that no `new scene` record names is never copied
//!   (J4's rule: only referenced assets ship) and is reported in
//!   [`SceneCopyReport::unused`] by name, never silently dropped;
//! - copying is byte-for-byte and never overwrites: a destination that already holds the same
//!   bytes is left untouched and reported unchanged; a destination holding different bytes is a
//!   loud error before anything is written. All sources are validated and read before the first
//!   write, so a failure mid-plan leaves the output folder as it was.
//!
//! The compiler only copies the file (J-K2): it never parses a `.sco`, never writes one, and
//! never reads scene files out of the kit or a Native folder — the source is always the
//! project's own `assets/scenes/`. The record side (`new scene … like …` through
//! `kit-meta/records/scenes.toml` into `module_scenes.scenes`) is the record layer's existing
//! work; this module's golden case (`crates/uw_core/tests/golden/scene_new_j5/`) pins the
//! lowering half.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The project folder a modder keeps ready-made scene files in (`assets/scenes/<id>.sco`,
/// ROADMAP J-K3a), relative to the project root with `/` separators.
pub const SCENES_SRC_DIR: &str = "assets/scenes";

/// The module folder the engine reads scene layouts from, relative to the build output
/// (`<out>/SceneObj/scn_<id>.sco`).
pub const SCENE_OUT_DIR: &str = "SceneObj";

/// The kit table a `new scene` record goes to (`kit-meta/records/scenes.toml`: table `scenes`,
/// kind `scene`, id prefix `scn_`).
pub const SCENE_TABLE: &str = "scenes";

/// The engine file name of scene `id`'s layout: the kit reference plus `.sco`
/// (`j5_yard` → `scn_j5_yard.sco`), the name the scene record's number is looked up by.
pub fn scene_file_name(id: &str) -> String {
    format!("scn_{id}.sco")
}

/// The project-relative source path of scene `id`'s file, `/`-separated
/// (`assets/scenes/j5_yard.sco`), as error messages and reports name it.
pub fn scene_source_rel(id: &str) -> String {
    format!("{SCENES_SRC_DIR}/{id}.sco")
}

/// The output-relative destination of scene `id`'s file (`SceneObj/scn_j5_yard.sco`).
pub fn scene_dest_rel(id: &str) -> String {
    format!("{SCENE_OUT_DIR}/{}", scene_file_name(id))
}

/// Whether `id` may name a scene file stem: a nonempty lowercase `a-z0-9_` name that does not
/// already carry the `scn_` prefix (the prefix is the compiler's to add, never the modder's to
/// write — the same rule the record layer applies to a prefixed record id). `origin` names the
/// record in the error (`features/x.uw:3`), empty when there is none.
pub fn validate_scene_id(id: &str, origin: &str) -> Result<(), String> {
    let place = if origin.is_empty() {
        String::new()
    } else {
        format!("{origin}: ")
    };
    if id.is_empty() {
        return Err(format!("{place}a scene id is empty; `new scene <id>` needs a name like `new scene j5_yard like camp_scene`"));
    }
    if let Some(rest) = id.strip_prefix("scn_") {
        return Err(format!(
            "{place}scene id '{id}' already starts with `scn_`; write it without the prefix (`new scene {rest} like …`): \
             the compiler adds `scn_` itself, so this scene's file would be `scn_scn_{rest}.sco`"
        ));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!(
            "{place}scene id '{id}' may only use lowercase letters, digits and _ \
             (it is also the scene file's name: {SCENES_SRC_DIR}/{id}.sco)"
        ));
    }
    Ok(())
}

/// The scene ids of a build's new records, in source order: every record of the `scenes` table
/// (`new scene <id> like …`), each checked by [`validate_scene_id`]. A repeated id is an error
/// here too (the lowering already refuses a second `new scene <id>`, but the copy must never
/// guess which of two files one scene means). Records of other tables are ignored.
pub fn scene_ids(records: &[uw_core::NewRecord]) -> Result<Vec<String>, String> {
    let mut ids: Vec<String> = Vec::new();
    for record in records.iter().filter(|r| r.table == SCENE_TABLE) {
        validate_scene_id(&record.id, &record.origin)?;
        if ids.contains(&record.id) {
            return Err(format!(
                "{}: scene '{}' is made twice; one id means one scene file ({})",
                record.origin,
                record.id,
                scene_source_rel(&record.id)
            ));
        }
        ids.push(record.id.clone());
    }
    Ok(ids)
}

/// One scene file the copy placed (or found already placed, see
/// [`SceneCopyReport::unchanged`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneCopy {
    /// The scene id as written (`j5_yard`).
    pub scene_id: String,
    /// The project file it was copied from (`<project>/assets/scenes/j5_yard.sco`).
    pub from: PathBuf,
    /// The output file it was copied to (`<out>/SceneObj/scn_j5_yard.sco`).
    pub to: PathBuf,
    /// The file's size in bytes.
    pub bytes: usize,
}

/// What [`copy_scene_files`] did, for the build's report lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SceneCopyReport {
    /// Scene files copied into the output, in record order.
    pub copied: Vec<SceneCopy>,
    /// Scene ids whose destination already held the same bytes (left untouched).
    pub unchanged: Vec<String>,
    /// `assets/scenes/*.sco` file names no `new scene` record names: not copied, sorted.
    /// Reported so the modder sees the file is not shipped (J4: only referenced assets ship).
    pub unused: Vec<String>,
}

/// Copies the scene files of `ids` from `<project>/assets/scenes/` into
/// `<out>/SceneObj/scn_<id>.sco`:
///
/// - every id must have its source file (see the module doc for the binding); the first missing
///   one names the scene and the expected path and stops the copy with nothing written;
/// - a destination already holding the same bytes is kept and reported in
///   [`SceneCopyReport::unchanged`]; one holding different bytes is an error, also before any
///   write (all sources are read and all destinations checked first, then written with
///   `create_new`, so a failure leaves no half-copied set and never overwrites);
/// - unreferenced `.sco` files in the scenes folder are collected into
///   [`SceneCopyReport::unused`] and not copied. A missing scenes folder is an empty listing,
///   not an error — the binding error above is what a `new scene` without its file gets.
///
/// `ids` come from [`scene_ids`]; they are validated again here, so a direct caller cannot
/// smuggle a path (`../x`) past the binding.
pub fn copy_scene_files(
    project: &Path,
    out: &Path,
    ids: &[String],
) -> Result<SceneCopyReport, String> {
    for id in ids {
        validate_scene_id(id, "")?;
    }
    let src_dir = project.join(SCENES_SRC_DIR);
    // Plan first: read every source and check every destination before writing anything, so a
    // missing file or a conflicting destination leaves the output exactly as it was.
    struct Plan {
        id: String,
        from: PathBuf,
        to: PathBuf,
        bytes: Vec<u8>,
        unchanged: bool,
    }
    let mut plans: Vec<Plan> = Vec::new();
    for id in ids {
        let from = src_dir.join(format!("{id}.sco"));
        let bytes = fs::read(&from).map_err(|_| {
            format!(
                "scene '{id}' has no scene file: expected {0} (put the ready-made scene there, \
                 or remove the `new scene {id}` record); nothing was copied",
                scene_source_rel(id)
            )
        })?;
        let to = out.join(SCENE_OUT_DIR).join(scene_file_name(id));
        let unchanged = match fs::read(&to) {
            Ok(existing) if existing == bytes => true,
            Ok(_) => {
                return Err(format!(
                    "{} already holds a different {} for scene '{id}'; refusing to overwrite it \
                     (the copy source is {})",
                    scene_dest_rel(id),
                    "scene file",
                    scene_source_rel(id)
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(format!("{}: {e}", to.display())),
        };
        plans.push(Plan {
            id: id.clone(),
            from,
            to,
            bytes,
            unchanged,
        });
    }
    let mut report = SceneCopyReport::default();
    for plan in plans {
        if plan.unchanged {
            report.unchanged.push(plan.id);
            continue;
        }
        if let Some(parent) = plan.to.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        write_new_scene(&plan.to, &plan.bytes)?;
        report.copied.push(SceneCopy {
            scene_id: plan.id,
            from: plan.from,
            to: plan.to,
            bytes: plan.bytes.len(),
        });
    }
    report.unused = unused_scene_files(&src_dir, ids);
    Ok(report)
}

/// The `.sco` file names directly under `src_dir` that no scene id names, sorted. A missing
/// folder lists nothing; subfolders are not descended into (a scene file is one file in the
/// scenes folder, ROADMAP J-K3a) and files of other extensions are not this binding's business.
fn unused_scene_files(src_dir: &Path, ids: &[String]) -> Vec<String> {
    let wanted: BTreeSet<&str> = ids.iter().map(|id| id.as_str()).collect();
    let Ok(entries) = fs::read_dir(src_dir) else {
        return Vec::new();
    };
    let mut unused: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".sco")?;
            (!wanted.contains(stem)).then_some(name)
        })
        .collect();
    unused.sort();
    unused
}

/// Writes `bytes` to a `sco` that must not exist yet (`create_new`, the same never-overwrite
/// rule the map preset uses): a file made at `path` in the meantime is an error, and a failed
/// write removes what it made, so the output never holds half a scene.
fn write_new_scene(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

/// The integrator's one call: bind every `new scene` record of `lowered` to its file in
/// `<project>/assets/scenes/` and copy it into `<out>/SceneObj/` (see [`copy_scene_files`]).
pub fn apply_scenes(
    project: &Path,
    out: &Path,
    lowered: &uw_core::Lowered,
) -> Result<SceneCopyReport, String> {
    let ids = scene_ids(&lowered.new_records)?;
    copy_scene_files(project, out, &ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn scratch(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "uw-sal-d05-scenes-{name}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A new record as the lowering makes it (`new scene <id> like camp_scene { … }` at
    /// `features/yard.uw:3`); the copy reads only kind/table/id/origin.
    fn record(id: &str) -> uw_core::NewRecord {
        uw_core::NewRecord {
            kind: "scene".to_owned(),
            table: SCENE_TABLE.to_owned(),
            id: id.to_owned(),
            like: "camp_scene".to_owned(),
            body: "\n  terrain_code \"0x1234\"\n".to_owned(),
            origin: "features/yard.uw:3".to_owned(),
        }
    }

    fn other_record() -> uw_core::NewRecord {
        uw_core::NewRecord {
            kind: "troop".to_owned(),
            table: "troops".to_owned(),
            id: "river_guard".to_owned(),
            like: "swadian_recruit".to_owned(),
            body: String::new(),
            origin: "features/guard.uw:1".to_owned(),
        }
    }

    /// Own test data only (the lane rule): a fake scene file's bytes, written by the test into
    /// its own temp project — never a kit or Native file, never parsed (the copy is bytes).
    const FAKE_SCO: &[u8] = b"uw-sal-d05 fake scene file (test data, not a real sco)\n";

    fn write_scene(project: &Path, id: &str, bytes: &[u8]) {
        let dir = project.join(SCENES_SRC_DIR);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{id}.sco")), bytes).unwrap();
    }

    #[test]
    fn file_names_follow_the_binding() {
        assert_eq!(scene_file_name("j5_yard"), "scn_j5_yard.sco");
        assert_eq!(scene_source_rel("j5_yard"), "assets/scenes/j5_yard.sco");
        assert_eq!(scene_dest_rel("j5_yard"), "SceneObj/scn_j5_yard.sco");
    }

    #[test]
    fn scene_ids_take_only_scene_records_in_order_and_refuse_doubles_and_prefixes() {
        let records = vec![other_record(), record("j5_yard"), record("j5_cave")];
        assert_eq!(scene_ids(&records).unwrap(), ["j5_yard", "j5_cave"]);
        assert_eq!(scene_ids(&[other_record()]).unwrap(), Vec::<String>::new());

        let doubled = vec![record("j5_yard"), record("j5_yard")];
        let err = scene_ids(&doubled).unwrap_err();
        assert!(err.contains("scene 'j5_yard' is made twice"), "{err}");
        assert!(
            err.contains("features/yard.uw:3"),
            "{err} names the second record's origin"
        );

        let prefixed = vec![record("scn_j5_yard")];
        let err = scene_ids(&prefixed).unwrap_err();
        assert!(err.contains("already starts with `scn_`"), "{err}");
        assert!(
            err.contains("new scene j5_yard"),
            "{err} shows the unprefixed spelling"
        );
        assert!(err.contains("scn_scn_j5_yard.sco"), "{err}");

        for bad in ["", "J5_Yard", "j5-yard", "../j5_yard", "j5.yard", "j5 yard"] {
            assert!(
                validate_scene_id(bad, "features/yard.uw:3").is_err(),
                "{bad:?} must be refused"
            );
        }
        assert!(validate_scene_id("j5_yard2", "").is_ok());
    }

    #[test]
    fn copy_places_the_bound_file_byte_for_byte_and_reports_the_orphan() {
        let root = scratch("copy");
        let project = root.join("proje");
        let out = root.join("out");
        write_scene(&project, "j5_yard", FAKE_SCO);
        write_scene(
            &project,
            "orphan_scene",
            b"not referenced by any new scene\n",
        );
        // A non-sco file in the folder is not this binding's business and is not reported.
        fs::write(project.join(SCENES_SRC_DIR).join("notes.txt"), b"hi\n").unwrap();

        let report = apply_scenes(&project, &out, &lowered_with(&[record("j5_yard")])).unwrap();
        assert_eq!(report.copied.len(), 1);
        let copy = &report.copied[0];
        assert_eq!(copy.scene_id, "j5_yard");
        assert_eq!(copy.bytes, FAKE_SCO.len());
        assert_eq!(copy.from, project.join(SCENES_SRC_DIR).join("j5_yard.sco"));
        assert_eq!(copy.to, out.join(SCENE_OUT_DIR).join("scn_j5_yard.sco"));
        assert_eq!(fs::read(&copy.to).unwrap(), FAKE_SCO);
        assert!(report.unchanged.is_empty(), "{report:?}");
        assert_eq!(report.unused, ["orphan_scene.sco"]);
        assert!(
            !out.join(SCENE_OUT_DIR)
                .join("scn_orphan_scene.sco")
                .exists(),
            "unreferenced files never ship"
        );
        let _ = fs::remove_dir_all(&root);
    }

    fn lowered_with(records: &[uw_core::NewRecord]) -> uw_core::Lowered {
        uw_core::Lowered {
            new_records: records.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn a_missing_scene_file_stops_the_copy_with_nothing_written() {
        let root = scratch("missing");
        let project = root.join("proje");
        let out = root.join("out");
        fs::create_dir_all(&project).unwrap();
        // j5_yard's file exists, j5_cave's does not: the plan reads both before writing either.
        write_scene(&project, "j5_yard", FAKE_SCO);

        let lowered = lowered_with(&[record("j5_yard"), record("j5_cave")]);
        let err = apply_scenes(&project, &out, &lowered).unwrap_err();
        assert!(err.contains("scene 'j5_cave' has no scene file"), "{err}");
        assert!(
            err.contains("assets/scenes/j5_cave.sco"),
            "{err} names the expected path"
        );
        assert!(err.contains("nothing was copied"), "{err}");
        assert!(
            !out.join(SCENE_OUT_DIR).join("scn_j5_yard.sco").exists(),
            "no half-copied set"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_second_run_finds_the_same_bytes_and_copies_nothing() {
        let root = scratch("again");
        let project = root.join("proje");
        let out = root.join("out");
        write_scene(&project, "j5_yard", FAKE_SCO);
        let lowered = lowered_with(&[record("j5_yard")]);

        let first = apply_scenes(&project, &out, &lowered).unwrap();
        assert_eq!(first.copied.len(), 1);
        let dest = out.join(SCENE_OUT_DIR).join("scn_j5_yard.sco");
        let before = fs::metadata(&dest).unwrap().modified().unwrap();

        let second = apply_scenes(&project, &out, &lowered).unwrap();
        assert!(second.copied.is_empty(), "{second:?}");
        assert_eq!(second.unchanged, ["j5_yard"]);
        assert_eq!(fs::read(&dest).unwrap(), FAKE_SCO);
        assert_eq!(
            fs::metadata(&dest).unwrap().modified().unwrap(),
            before,
            "unchanged means untouched"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_different_destination_is_refused_before_any_write() {
        let root = scratch("conflict");
        let project = root.join("proje");
        let out = root.join("out");
        write_scene(&project, "j5_yard", FAKE_SCO);
        write_scene(&project, "j5_cave", b"uw-sal-d05 fake cave scene\n");
        let dest_dir = out.join(SCENE_OUT_DIR);
        fs::create_dir_all(&dest_dir).unwrap();
        fs::write(dest_dir.join("scn_j5_cave.sco"), b"someone else's bytes\n").unwrap();

        let lowered = lowered_with(&[record("j5_yard"), record("j5_cave")]);
        let err = apply_scenes(&project, &out, &lowered).unwrap_err();
        assert!(
            err.contains("SceneObj/scn_j5_cave.sco"),
            "{err} names the destination"
        );
        assert!(err.contains("refusing to overwrite"), "{err}");
        assert_eq!(
            fs::read(dest_dir.join("scn_j5_cave.sco")).unwrap(),
            b"someone else's bytes\n"
        );
        assert!(
            !dest_dir.join("scn_j5_yard.sco").exists(),
            "the conflict stops the whole copy before writing"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn no_new_scene_is_an_empty_report_and_touches_nothing() {
        let root = scratch("none");
        let project = root.join("proje");
        let out = root.join("out");
        fs::create_dir_all(&project).unwrap();

        let report = apply_scenes(&project, &out, &lowered_with(&[other_record()])).unwrap();
        assert_eq!(report, SceneCopyReport::default());
        assert!(
            !out.exists(),
            "no scene, no SceneObj folder (the output folders are J6's job)"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_new_scene_record_copies_through_the_record_layer() {
        // The binding's other half, proven here so the integrator's wiring has one gate to
        // trust: the lowered `new scene` record, rendered exactly as `core_build::to_patches`
        // renders it (`<kind> <id> like <like> {<body>}`), checks through `uw_check` against the
        // scenes schema and lands as one NewRecord patch on module_scenes.scenes. The atlas is
        // module test data (one camp scene, its kit record value as the schema expects it).
        let atlas = uw_atlas::Atlas::from_str(
            r#"{
              "schema": 1, "kit_hash": "t", "ops": [], "hooks": [], "ranges": [], "constants": [],
              "tables": {
                "scenes": {
                  "module": "module_scenes", "var": "scenes", "id_file": "ID_scenes",
                  "id_prefix": "scn_", "ref_tag": "scn",
                  "entries": [{
                    "index": 0, "name": "camp_scene", "id": "scn_camp_scene", "dup": null, "line": null,
                    "value": ["camp_scene", 0, "none", "none", [0, 0], [240, 240], -0.5, "0x3000", [], []]
                  }]
                }
              }
            }"#,
        )
        .unwrap();
        let schemas = crate::embedded_meta::load_builtin_schemas().unwrap();
        let record = record("j5_yard");
        let text = format!(
            "{} {} like {} {{{}}}\n",
            record.kind, record.id, record.like, record.body
        );
        let file = uw_diag::SourceFile::new(record.origin.clone(), text.clone());
        let tree = uw_syntax::parse(&text).unwrap();
        let sources = [uw_check::Source { file, tree }];
        let checked = uw_check::check_with_schemas(&atlas, &sources, "scene_new_j5", &schemas)
            .unwrap_or_else(|errors| {
                panic!(
                    "{:?}",
                    errors
                        .iter()
                        .map(|e| e.diag.render(&sources[0].file))
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(checked.patches.len(), 1, "{:?}", checked.patches);
        let patch = &checked.patches[0];
        assert_eq!(patch.module, "module_scenes", "{patch:?}");
        assert_eq!(patch.var, "scenes", "{patch:?}");
        assert_eq!(patch.entry, "j5_yard", "{patch:?}");
        let uw_check::Action::NewRecord { value } = &patch.action else {
            panic!("expected a NewRecord patch, got {:?}", patch.action)
        };
        // The copied camp scene with this scene's terrain code: same layout, own id field.
        assert!(
            value.contains("\"0x1234\""),
            "{value} carries the written terrain_code"
        );
        assert!(value.contains("240"), "{value} keeps the copied bounds");
    }
}
