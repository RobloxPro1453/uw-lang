//! SAL-D04 (ROADMAP J4): core-build sounds/music taken from project files —
//! **only referenced files are kept**.
//!
//! Contract (plan §7, ROADMAP J4):
//! - Files under `assets/sounds/` (`.wav`/`.ogg`) and `assets/music/` (`.ogg`)
//!   never become records by themselves: no `new sound.x` / `new track.x` is
//!   invented from a folder listing (the record still comes from the modder's
//!   own `new`/`override` line, lowered as usual).
//! - A file is copied into the built mod (`<out>/Sounds/…`, `<out>/Music/…`)
//!   only when a lowered sounds/music record actually references it by file
//!   name: a `new sound`/`override sound` writing `field_3 [ … ]`, or a
//!   `new track`/`override track` writing `track_file "…"`. Project audio
//!   nobody references is dropped (reported, never copied) — the same rule
//!   the kit applies to unused rows.
//! - A referenced name with no file in the project is **not** an error: it
//!   may be a Native sample/track the record deliberately reuses (Native is
//!   copied whole at install, see `build::install`). Such names are reported
//!   as `missing` so a future lane can decide on a warning; failing the
//!   build on them would break legitimate Native reuse.
//! - Referenced names must stay inside their asset folder: an absolute name
//!   or one with a `..` step is an error naming its record, raised before
//!   anything is copied.
//!
//! Integrator wiring (this lane is collision-free and touches no other file):
//! 1. `main.rs`: add `mod core_build_sounds;`.
//! 2. `core_build::run`, right after the gated lowering succeeds (before
//!    `build_checked_with`, so a bad name fails before the ~30 s kit run):
//!    `crate::core_build_sounds::referenced_audio_files(&lowered)?;`
//!    (map its `String` error like the neighbouring `?`s).
//! 3. Inside the existing `build_checked_with` closure in `run`, alongside
//!    the clones already made for the report (`lowered_for_report`): clone
//!    `lowered` once before the closure, then in the closure body:
//!    `let report = crate::core_build_sounds::copy_referenced_audio(&project, &staging.join("out"), &lowered_for_audio)?;`
//!    and print/`json_event` the report's `copied` count when non-empty
//!    (shape theirs to choose; `copied` holds `Sounds/…`/`Music/…` paths).
//!    `staging` is the closure's second argument; `out` under it is the kit
//!    output folder `build_checked_with` installs from, so copied files ship.
//!
//! Destination folder spelling (`Sounds`, `Music`) and the source-folder
//! case fallback (`assets/Sounds` when `assets/sounds` is absent) mirror
//! SAL-D06 in `build_project.rs`, so both build kinds agree on the layout.
//! Only the extensions ROADMAP J4 names are eligible (sounds: `wav`/`ogg`,
//! music: `ogg`, case-insensitive); a referenced file with another
//! extension is not copied and lands in `missing`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The project audio files the lowered records reference, per table kind,
/// as normalized names (`/` separators, no leading `./`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code)] // integrator wires this module (see module doc)
pub struct AudioRefs {
    /// Sample file names written in sounds records (`field_3` entries).
    pub sounds: BTreeSet<String>,
    /// Track file names written in music records (`track_file`).
    pub music: BTreeSet<String>,
}

/// What [`copy_referenced_audio`] did, for the build's report line. Every
/// list is sorted, so repeated builds report byte-identical text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code)] // integrator wires this module (see module doc)
pub struct AudioCopyReport {
    /// Destination-relative paths actually copied (`Sounds/x.wav`,
    /// `Music/sub/theme.ogg` — the source's subpath is preserved).
    pub copied: Vec<String>,
    /// Project audio present but referenced by no record and therefore not
    /// copied, shown as `assets/sounds/…` / `assets/music/…`.
    pub dropped: Vec<String>,
    /// Referenced names with no eligible file in the project (Native reuse
    /// or a typo — this lane does not fail on them, see module doc), shown
    /// as `Sounds/<name>` / `Music/<name>`.
    pub missing: Vec<String>,
}

/// The file names the lowered sounds/music records reference, extracted
/// from the record bodies they carry (`new` records and `override` record
/// edits alike). A `like`-only record references nothing: only fields the
/// modder actually wrote can name a project file. An invalid name
/// (absolute, or containing a `..` step) is an error naming its record.
#[allow(dead_code)] // integrator wires this module (see module doc)
pub fn referenced_audio_files(lowered: &uw_core::Lowered) -> Result<AudioRefs, String> {
    let mut refs = AudioRefs::default();
    for record in &lowered.new_records {
        collect(&mut refs, &record.table, &record.body, &record.origin)?;
    }
    for edit in &lowered.native_edits {
        let (uw_core::EditAt::Entry { table, .. }, uw_core::EditChange::Record { body, .. }) =
            (&edit.at, &edit.change)
        else {
            continue;
        };
        collect(&mut refs, table, body, &edit.origin)?;
    }
    Ok(refs)
}

/// Adds the file names one record body references to `refs`; bodies of
/// other tables reference no audio files and are ignored.
fn collect(refs: &mut AudioRefs, table: &str, body: &str, origin: &str) -> Result<(), String> {
    let names = match table {
        "sounds" => quoted_in_field(body, "field_3"),
        "music" => quoted_in_field(body, "track_file").into_iter().take(1).collect(),
        _ => return Ok(()),
    };
    let slot = match table {
        "sounds" => &mut refs.sounds,
        _ => &mut refs.music,
    };
    for name in names {
        slot.insert(normalize_ref(&name, origin)?);
    }
    Ok(())
}

/// Normalizes one referenced file name (`\` → `/`, `.` steps dropped) and
/// refuses names that would leave the asset folder they are read from.
fn normalize_ref(name: &str, origin: &str) -> Result<String, String> {
    let name = name.trim().replace('\\', "/");
    let bad = name.is_empty()
        || name.starts_with('/')
        || name.as_bytes().get(1) == Some(&b':')
        || name.split('/').any(|part| part == "..");
    if bad {
        return Err(format!(
            "{origin}: '{name}' cannot name a project sound/music file; use a plain file name \
             (like \"theme.ogg\") or a path inside assets/sounds resp. assets/music"
        ));
    }
    Ok(name
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect::<Vec<_>>()
        .join("/"))
}

/// Every double-quoted string in `text`, honouring `\"` and `\\` escapes;
/// an unterminated string ends the scan (the record layer already rejected
/// malformed text, so this only ever sees well-formed bodies).
fn quoted_strings(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut value = String::new();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some(next) => value.push(next),
                    None => break,
                },
                '"' => break,
                other => value.push(other),
            }
        }
        out.push(value);
        // The inner loop consumed the closing quote (or the text ended).
    }
    out
}

/// The quoted strings a record body writes for one field: for a list field
/// (`field_3 [ … ]`, sample pairs like `["hit.ogg", 0]` included) the
/// strings inside its balanced brackets, for a scalar field
/// (`track_file "…"`) the quoted strings following the field name.
fn quoted_in_field(body: &str, field: &str) -> Vec<String> {
    let Some(start) = body.find(field) else {
        return Vec::new();
    };
    let rest = &body[start + field.len()..];
    // A scalar field (`track_file "…"`) quotes before any bracket opens; a
    // later field's bracket (`track_flags [ … ]`) must not be read as its list.
    let opens_list = match (rest.find('['), rest.find('"')) {
        (Some(open), Some(quote)) => open < quote,
        (Some(_), None) => true,
        _ => false,
    };
    if !opens_list {
        return quoted_strings(rest);
    }
    let open = rest.find('[').expect("opens_list means a bracket comes first");
    // Balanced-bracket scan that ignores brackets inside strings.
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in rest[open..].char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (_, '\\') => escaped = true,
                (_, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return quoted_strings(&rest[open..=open + i]);
                }
            }
            _ => {}
        }
    }
    quoted_strings(&rest[open..])
}

/// Copies the referenced project audio files into `out/Sounds/…` resp.
/// `out/Music/…` (creating a folder only when a file lands in it) and
/// reports what was copied, dropped and missing. Every reference is
/// resolved before the first copy, so a bad name or an ambiguous file
/// name fails with nothing written. An unreadable source fails naming
/// that file rather than shipping a half-copied set silently.
#[allow(dead_code)] // integrator wires this module (see module doc)
pub fn copy_referenced_audio(
    project: &Path,
    out: &Path,
    lowered: &uw_core::Lowered,
) -> Result<AudioCopyReport, String> {
    let refs = referenced_audio_files(lowered)?;
    copy_referenced_audio_refs(project, out, &refs)
}

/// [`copy_referenced_audio`] over already-extracted references, for a
/// caller that validated them earlier in the build.
#[allow(dead_code)] // integrator wires this module (see module doc)
pub fn copy_referenced_audio_refs(
    project: &Path,
    out: &Path,
    refs: &AudioRefs,
) -> Result<AudioCopyReport, String> {
    let mut plan: Vec<(PathBuf, String)> = Vec::new(); // (source, dest-relative shown path)
    let mut report = AudioCopyReport::default();
    for (referenced, folder, dest_folder, exts, shown_missing) in [
        (&refs.sounds, "sounds", "Sounds", &["wav", "ogg"][..], "Sounds"),
        (&refs.music, "music", "Music", &["ogg"][..], "Music"),
    ] {
        let index = scan_folder(project, folder, exts)?;
        let mut used: BTreeSet<&str> = BTreeSet::new();
        for name in referenced {
            match resolve(&index, name, folder)? {
                Some(rel) => {
                    used.insert(rel);
                    report.copied.push(format!("{dest_folder}/{rel}"));
                    plan.push((index[rel].clone(), format!("{dest_folder}/{rel}")));
                }
                None => report.missing.push(format!("{shown_missing}/{name}")),
            }
        }
        for rel in index.keys() {
            if !used.contains(rel.as_str()) {
                report.dropped.push(format!("assets/{folder}/{rel}"));
            }
        }
    }
    report.copied.sort();
    report.dropped.sort();
    report.missing.sort();
    // The plan is fully resolved above; only now does anything get written.
    for (source, rel) in &plan {
        let target = dest_path(out, rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::copy(source, &target).map_err(|e| format!("{}: {e}", source.display()))?;
    }
    Ok(report)
}

/// `out` joined with a shown dest-relative path (`Sounds/sub/x.ogg`),
/// component by component so separators are right on every platform.
fn dest_path(out: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(out.to_path_buf(), |path, part| path.join(part))
}

/// The eligible audio files under `assets/<folder>` (or its capitalized
/// spelling, like SAL-D06's output folders), as rel path (`/`-separated)
/// → source path. A missing folder is an empty index, never an error;
/// symlinked folders are not descended into (same rule as
/// `crate::assets::scan_assets`), so cycles cannot form.
fn scan_folder(
    project: &Path,
    folder: &str,
    exts: &[&str],
) -> Result<BTreeMap<String, PathBuf>, String> {
    let capitalized = {
        let mut name = folder.to_owned();
        if let Some(first) = name.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        name
    };
    let dir = [folder, capitalized.as_str()]
        .iter()
        .map(|name| project.join("assets").join(name))
        .find(|path| path.is_dir());
    let Some(dir) = dir else {
        return Ok(BTreeMap::new());
    };
    let mut index = BTreeMap::new();
    collect_folder(&dir, &dir, exts, &mut index)?;
    Ok(index)
}

fn collect_folder(
    dir: &Path,
    base: &Path,
    exts: &[&str],
    index: &mut BTreeMap<String, PathBuf>,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if metadata.file_type().is_dir() {
            collect_folder(&path, base, exts, index)?;
            continue;
        }
        let eligible = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)));
        if eligible {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .components()
                .filter_map(|component| match component {
                    std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("/");
            index.insert(rel, path);
        }
    }
    Ok(())
}

/// The index rel path one referenced name resolves to: the exact rel path
/// first, then the unique file with that base name (a bare reference to a
/// file in a subfolder), then a unique case-insensitive base-name match
/// (the game's own lookup is case-insensitive on Windows). `None` when no
/// project file matches; an ambiguous base name is an error.
fn resolve<'a>(
    index: &'a BTreeMap<String, PathBuf>,
    name: &str,
    folder: &str,
) -> Result<Option<&'a str>, String> {
    if let Some((rel, _)) = index.get_key_value(name) {
        return Ok(Some(rel.as_str()));
    }
    let base = name.rsplit('/').next().unwrap_or(name);
    let exact: Vec<&str> = index.keys().map(String::as_str).filter(|rel| {
        rel.rsplit('/').next().is_some_and(|file_name| file_name == base)
    }).collect();
    let pool = if exact.is_empty() {
        index
            .keys()
            .map(String::as_str)
            .filter(|rel| {
                rel.rsplit('/').next().is_some_and(|file_name| file_name.eq_ignore_ascii_case(base))
            })
            .collect::<Vec<_>>()
    } else {
        exact
    };
    match pool.as_slice() {
        [] => Ok(None),
        [only] => Ok(Some(only)),
        many => Err(format!(
            "'{name}' is ambiguous in assets/{folder}: it matches {}. Name the file with its \
             subfolder (like \"{}\")",
            many.join(", "),
            many[0]
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_project(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir()
            .join(format!("uw-sounds-test-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write(project: &Path, rel: &str, bytes: &[u8]) {
        let path = project.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
    }

    fn new_record(table: &str, id: &str, body: &str) -> uw_core::NewRecord {
        uw_core::NewRecord {
            kind: if table == "music" { "track".into() } else { "sound".into() },
            table: table.into(),
            id: id.into(),
            like: String::new(),
            body: body.into(),
            origin: "features/x.uw:3".into(),
        }
    }

    fn override_edit(table: &str, body: &str) -> uw_core::NativeEdit {
        uw_core::NativeEdit {
            at: uw_core::EditAt::Entry { table: table.into(), name: "click".into() },
            change: uw_core::EditChange::Record { kind: "sound".into(), body: body.into() },
            origin: "features/x.uw:9".into(),
        }
    }

    fn lowered_with(records: Vec<uw_core::NewRecord>) -> uw_core::Lowered {
        uw_core::Lowered { new_records: records, ..Default::default() }
    }

    #[test]
    fn only_referenced_files_are_copied_unreferenced_are_dropped() {
        let project = temp_project("referenced-only");
        write(&project, "assets/sounds/used.wav", b"wav-bytes");
        write(&project, "assets/sounds/unused.ogg", b"unused-sound");
        write(&project, "assets/sounds/sub/deep.ogg", b"deep-sound");
        write(&project, "assets/music/theme.ogg", b"music-bytes");
        write(&project, "assets/music/unused_theme.ogg", b"unused-music");
        write(&project, "assets/music/notes.txt", b"not audio");
        let out = project.join("out");

        let lowered = lowered_with(vec![
            new_record("sounds", "my_hit", "field_3 [\"used.wav\", \"deep.ogg\"]"),
            new_record("music", "my_theme", "track_file \"theme.ogg\""),
        ]);
        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();

        assert_eq!(report.copied, ["Music/theme.ogg", "Sounds/sub/deep.ogg", "Sounds/used.wav"]);
        assert_eq!(
            report.dropped,
            ["assets/music/unused_theme.ogg", "assets/sounds/unused.ogg"]
        );
        assert!(report.missing.is_empty(), "{report:?}");
        assert_eq!(fs::read(out.join("Sounds/used.wav")).unwrap(), b"wav-bytes");
        assert_eq!(fs::read(out.join("Sounds/sub/deep.ogg")).unwrap(), b"deep-sound");
        assert_eq!(fs::read(out.join("Music/theme.ogg")).unwrap(), b"music-bytes");
        assert!(!out.join("Sounds/unused.ogg").exists());
        assert!(!out.join("Music/unused_theme.ogg").exists());
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn no_references_copies_nothing_and_creates_no_folders() {
        let project = temp_project("no-refs");
        write(&project, "assets/sounds/lonely.wav", b"x");
        write(&project, "assets/music/lonely.ogg", b"y");
        let out = project.join("out");

        // A `like`-only record and no audio files: nothing is referenced.
        let lowered = lowered_with(vec![new_record("sounds", "clone", "")]);
        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();

        assert!(report.copied.is_empty(), "{report:?}");
        assert!(report.missing.is_empty(), "{report:?}");
        assert_eq!(report.dropped, ["assets/music/lonely.ogg", "assets/sounds/lonely.wav"]);
        assert!(!out.join("Sounds").exists());
        assert!(!out.join("Music").exists());
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn override_record_edits_also_reference_files() {
        let project = temp_project("overrides");
        write(&project, "assets/sounds/new_click.ogg", b"click");
        write(&project, "assets/music/new_theme.ogg", b"theme");
        let out = project.join("out");

        let mut lowered = lowered_with(vec![]);
        lowered.native_edits.push(override_edit("sounds", "field_3 [\"new_click.ogg\"]"));
        lowered.native_edits.push(override_edit("music", "track_file \"new_theme.ogg\""));
        // An edit of another table naming an .ogg file references no audio.
        lowered.native_edits.push(override_edit("meshes", "mesh_name \"new_click.ogg\""));

        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();
        assert_eq!(report.copied, ["Music/new_theme.ogg", "Sounds/new_click.ogg"]);
        assert!(report.dropped.is_empty(), "{report:?}");
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn referenced_but_absent_is_missing_not_an_error() {
        // Reusing a Native sample/track by name must keep building (Native
        // ships whole at install); the name is only reported.
        let project = temp_project("native-reuse");
        write(&project, "assets/sounds/mine.wav", b"mine");
        let out = project.join("out");

        let lowered = lowered_with(vec![new_record(
            "sounds",
            "reuse",
            "field_3 [\"drum_3.ogg\", \"mine.wav\"]",
        )]);
        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();

        assert_eq!(report.copied, ["Sounds/mine.wav"]);
        assert_eq!(report.missing, ["Sounds/drum_3.ogg"]);
        assert!(report.dropped.is_empty(), "{report:?}");
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn escaping_the_asset_folder_is_an_error_before_any_copy() {
        let project = temp_project("escape");
        write(&project, "assets/sounds/ok.wav", b"ok");
        write(&project, "evil.ogg", b"evil");
        let out = project.join("out");

        for body in ["field_3 [\"../evil.ogg\"]", "field_3 [\"ok.wav\", \"..\\\\evil.ogg\"]"] {
            let lowered = lowered_with(vec![new_record("sounds", "bad", body)]);
            let err = copy_referenced_audio(&project, &out, &lowered).unwrap_err();
            assert!(err.contains("features/x.uw:3"), "{err}");
            assert!(err.contains("cannot name a project sound/music file"), "{err}");
            assert!(!out.join("Sounds").exists(), "nothing may be copied on error");
        }
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn extraction_reads_sample_pairs_and_ignores_other_fields() {
        let lowered = lowered_with(vec![
            // Sample pairs pack a second element after the file name.
            new_record("sounds", "pairs", "field_3 [[\"a.ogg\", 0], \"b.wav\"]"),
            // A flags-only body names no file; another table's .ogg is not audio.
            new_record("sounds", "flags", "field_2 [sf_2d]"),
            new_record("meshes", "thing", "some_field \"c.ogg\""),
            new_record("music", "t", "track_file \"theme.ogg\" track_flags [mtf_sit_arena]"),
        ]);
        let refs = referenced_audio_files(&lowered).unwrap();
        assert_eq!(refs.sounds.iter().map(String::as_str).collect::<Vec<_>>(), ["a.ogg", "b.wav"]);
        assert_eq!(refs.music.iter().map(String::as_str).collect::<Vec<_>>(), ["theme.ogg"]);
    }

    #[test]
    fn ambiguous_bare_name_and_case_insensitive_match() {
        let project = temp_project("ambiguous");
        write(&project, "assets/sounds/a/Clack.WAV", b"a");
        write(&project, "assets/sounds/b/clack.wav", b"b");
        let out = project.join("out");

        // No exact base-name match and two case-insensitive ones: refuse, copy nothing.
        let lowered = lowered_with(vec![new_record("sounds", "x", "field_3 [\"CLACK.WAV\"]")]);
        let err = copy_referenced_audio(&project, &out, &lowered).unwrap_err();
        assert!(err.contains("ambiguous"), "{err}");
        assert!(!out.join("Sounds").exists());

        // An exact base-name match (in a subfolder) resolves; the
        // case-insensitive lookalike stays unreferenced.
        let lowered = lowered_with(vec![new_record("sounds", "x", "field_3 [\"clack.wav\"]")]);
        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();
        assert_eq!(report.copied, ["Sounds/b/clack.wav"]);
        assert_eq!(report.dropped, ["assets/sounds/a/Clack.WAV"]);

        // The subfolder path resolves exactly, extension case included.
        let lowered = lowered_with(vec![new_record("sounds", "x", "field_3 [\"a/Clack.WAV\"]")]);
        let report = copy_referenced_audio(&project, &project.join("out2"), &lowered).unwrap();
        assert_eq!(report.copied, ["Sounds/a/Clack.WAV"]);
        assert_eq!(report.dropped, ["assets/sounds/b/clack.wav"]);
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn capitalized_source_folders_and_wrong_extension_for_music() {
        let project = temp_project("capitalized");
        write(&project, "assets/Sounds/hit.ogg", b"hit");
        write(&project, "assets/Music/song.wav", b"wav-song");
        write(&project, "assets/music/song.ogg", b"ogg-song");
        let out = project.join("out");

        let lowered = lowered_with(vec![
            new_record("sounds", "hit", "field_3 [\"hit.ogg\"]"),
            // Music takes .ogg only (ROADMAP J4): the .wav is not eligible.
            new_record("music", "song", "track_file \"song.wav\""),
        ]);
        let report = copy_referenced_audio(&project, &out, &lowered).unwrap();

        assert_eq!(report.copied, ["Sounds/hit.ogg"]);
        assert_eq!(report.missing, ["Music/song.wav"]);
        assert_eq!(report.dropped, ["assets/music/song.ogg"]);
        assert!(!out.join("Music").exists());
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn repeated_copies_are_deterministic() {
        let project = temp_project("deterministic");
        write(&project, "assets/sounds/z-last.ogg", b"z");
        write(&project, "assets/sounds/a-first.wav", b"a");
        write(&project, "assets/music/theme.ogg", b"t");
        let lowered = lowered_with(vec![
            new_record("sounds", "s", "field_3 [\"z-last.ogg\", \"a-first.wav\"]"),
            new_record("music", "t", "track_file \"theme.ogg\""),
        ]);

        let first = copy_referenced_audio(&project, &project.join("out1"), &lowered).unwrap();
        let second = copy_referenced_audio(&project, &project.join("out2"), &lowered).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.copied, ["Music/theme.ogg", "Sounds/a-first.wav", "Sounds/z-last.ogg"]);
        let _ = fs::remove_dir_all(&project);
    }
}
