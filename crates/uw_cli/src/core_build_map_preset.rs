//! SAL-C20 (ROADMAP I10): the map preset of an `base: empty` project.
//!
//! The kit never writes `map.txt` (it is engine data, not a module output:
//! `docs/bilgi/decompile-x5-rapor.md` lists it as NOT-REBUILT and
//! `docs/bilgi/harita.md` records its shape from Native's file), and an empty
//! base has no Native module folder to inherit one from, so a fresh empty
//! build would ship without any world map at all. This module is the map
//! preset I10 asks for, kept separate from `core_build.rs` so the lanes do
//! not collide (the SAL-C11/C12/C13 pattern): the integrator declares the
//! module, runs it from the `before_install` closure of `core_build::run`
//! (which `build::build_checked_with` calls after the kit build and before
//! the install, with the staging folder — so a map written into
//! `staging/out` is what gets installed, also under `--no-install`), and
//! only for a project whose base is `empty`.
//!
//! Which preset an empty base gets is the R3 experiment's result (ROADMAP
//! I10): if the one-node map opens in the game, `empty` generates it; if it
//! does not, `empty` copies Native's map file (engine data, not code) and
//! the tables stay empty — real map production is J4 and is not pulled
//! forward. R3 had no written result at base `6db0324`, and SAL-C10's prep
//! (`docs/bilgi/sal-c10-empty-base.md`, R3 on its experiment card) still
//! leaves the outcome unanswered, so the default here is the safe arm of
//! that decision ([`MapPreset::resolve`] maps "not experimented yet" to
//! the copy), and flipping it is a one-line change once the owner has
//! played the experiment.
//!
//! Map fields come from the kit only. The shape is the one recorded by
//! reading Native's `map.txt` (`docs/bilgi/harita.md`, [DENEY 2026-11-15,
//! okuma]): a vertex-count line, one `x y z` line per vertex, a face-count
//! line, then one face per line with six numbers — terrain code, a second
//! field whose meaning that reading could not confirm (it is 0 throughout
//! Native; unverified, so nothing here assumes it), the constant `3`, and
//! the three vertex indices. Terrain codes are the kit's own
//! (`Module_system 1.171/header_terrain_types.py:1-13`: 0-5, then 7-13 —
//! there is no code 6, and none is invented here).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The world map's file name inside a module folder (the engine reads it
/// next to the module's `.txt` tables).
pub const MAP_FILE: &str = "map.txt";

/// The terrain codes of the kit (`header_terrain_types.py:1-13`):
/// water 0, mountain 1, steppe 2, plain 3, snow 4, desert 5, bridge 7,
/// river 8, mountain_forest 9, steppe_forest 10, forest 11, snow_forest 12,
/// desert_forest 13. Code 6 does not exist in the kit and is never emitted
/// or accepted.
pub const TERRAIN_CODES: [i64; 13] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13];

/// True when `code` is one of the kit's terrain codes ([`TERRAIN_CODES`]).
pub fn is_terrain_code(code: i64) -> bool {
    TERRAIN_CODES.contains(&code)
}

/// How an empty base gets its world map (ROADMAP I10, the R3 decision).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPreset {
    /// Generate the one-node map: a single vertex and no faces
    /// ([`generated_map_text`]). The true-empty arm, used only once the
    /// R3 game experiment has shown the engine opens it.
    OneNode,
    /// Copy Native's own `map.txt` verbatim (engine data shipped with the
    /// game, not code): the tables stay empty, only the terrain mesh is
    /// Native's. The fallback arm, and the default until R3 says otherwise.
    NativeCopy,
}

/// The preset's name on the command line (`--preset <name>` of the future
/// `uw new --preset native|empty` wiring, and logs).
#[allow(dead_code)] // as_str/parse round-trip pinned by the tests below; resolve() is the production entry
impl MapPreset {
    pub fn as_str(&self) -> &'static str {
        match self {
            MapPreset::OneNode => "one-node",
            MapPreset::NativeCopy => "native",
        }
    }

    /// The preset a name asks for; anything else is refused loudly instead
    /// of silently meaning something else.
    pub fn parse(name: &str) -> Result<MapPreset, String> {
        match name {
            "one-node" => Ok(MapPreset::OneNode),
            "native" => Ok(MapPreset::NativeCopy),
            other => Err(format!("unknown map preset `{other}` (it has one-node, native)")),
        }
    }

    /// The R3 decision (ROADMAP I10): `Some(true)` — the one-node map opens
    /// in the game — generates it; `Some(false)` copies Native's file; and
    /// `None` — the experiment has not been played or written down yet —
    /// also copies, because a copied Native map is known to open and an
    /// unproven generated one is not a default to ship.
    pub fn resolve(one_node_opens: Option<bool>) -> MapPreset {
        match one_node_opens {
            Some(true) => MapPreset::OneNode,
            _ => MapPreset::NativeCopy,
        }
    }
}

/// What a validated map holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapInfo {
    pub vertices: usize,
    pub faces: usize,
}

/// The one-node map (ROADMAP I10's R3 arm): one vertex at the origin and no
/// faces, in the exact line shape Native's file has — vertex count, the
/// vertex lines, face count, the face lines:
///
/// ```text
/// 1
/// 0 0 0
/// 0
/// ```
///
/// Byte-for-byte deterministic: the same text on every build, so two
/// builds of an empty project stay comparable and a diff in `map.txt` is
/// always the modder's own doing.
pub fn generated_map_text() -> String {
    "1\n0 0 0\n0\n".to_owned()
}

/// Reads a map's shape strictly, the way the documented format requires
/// (see the module doc): every count must match the lines that follow it,
/// every vertex is three finite numbers, every face is exactly the six
/// numbers `terrain ? 3 k1 k2 k3` with a kit terrain code and indices
/// inside the vertex range, and nothing may follow the last face. `shown`
/// names the file in errors (`path:line: …`, the style the rest of the
/// CLI uses). The second face field is accepted as any integer: its
/// meaning is unverified in the kit evidence, so it is preserved, never
/// interpreted.
pub fn validate_map_text(text: &str, shown: &str) -> Result<MapInfo, String> {
    let mut lines: Vec<&str> = text.lines().collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let err = |line: usize, message: String| format!("{shown}:{line}: {message}");
    let tokens = |line: usize| -> Vec<&str> { lines[line - 1].split_whitespace().collect() };
    let count = |line: usize, what: &str| -> Result<usize, String> {
        let toks = tokens(line);
        if toks.len() != 1 {
            return Err(err(line, format!("{what} count is one number, got `{}`", lines[line - 1].trim())));
        }
        toks[0]
            .parse::<usize>()
            .map_err(|_| err(line, format!("{what} count must be a whole number, got `{}`", toks[0])))
    };

    if lines.is_empty() {
        return Err(err(1, "the map is empty; it must start with the vertex count".to_owned()));
    }
    let vertices = count(1, "vertex")?;
    if vertices == 0 {
        return Err(err(1, "a map needs at least one vertex (the one-node preset has exactly 1)".to_owned()));
    }
    let face_count_line = vertices + 2;
    if lines.len() < face_count_line {
        return Err(err(
            lines.len() + 1,
            format!("the map ends early: {vertices} vertex line(s) were announced but the face count line is missing"),
        ));
    }
    for i in 0..vertices {
        let line = i + 2;
        let toks = tokens(line);
        if toks.len() != 3 {
            return Err(err(line, format!("a vertex is `x y z` (3 numbers), got `{}`", lines[line - 1].trim())));
        }
        for tok in &toks {
            match tok.parse::<f64>() {
                Ok(value) if value.is_finite() => {}
                _ => return Err(err(line, format!("vertex coordinate `{tok}` is not a finite number"))),
            }
        }
    }
    let faces = count(face_count_line, "face")?;
    let after_faces = face_count_line + faces;
    if lines.len() < after_faces {
        return Err(err(
            lines.len() + 1,
            format!("the map ends early: {faces} face line(s) were announced but only {} are there", lines.len() - face_count_line),
        ));
    }
    if lines.len() > after_faces {
        return Err(err(after_faces + 1, format!("extra line after the last face: `{}`", lines[after_faces].trim())));
    }
    for i in 0..faces {
        let line = face_count_line + 1 + i;
        let raw = lines[line - 1].trim();
        let toks = tokens(line);
        if toks.len() != 6 {
            return Err(err(line, format!("a face is `terrain ? 3 k1 k2 k3` (6 numbers), got `{raw}`")));
        }
        let mut nums = [0i64; 6];
        for (slot, tok) in nums.iter_mut().zip(&toks) {
            *slot = tok
                .parse::<i64>()
                .map_err(|_| err(line, format!("face number `{tok}` is not a whole number")))?;
        }
        let [terrain, _unknown, corners, k1, k2, k3] = nums;
        if !is_terrain_code(terrain) {
            return Err(err(
                line,
                format!("terrain code {terrain} is not one of the kit's (header_terrain_types.py: {})", TERRAIN_CODES.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")),
            ));
        }
        if corners != 3 {
            return Err(err(line, format!("a face line is `terrain ? 3 k1 k2 k3`, but the third number is {corners}")));
        }
        for k in [k1, k2, k3] {
            if k < 0 || k as usize >= vertices {
                return Err(err(line, format!("face vertex {k} is outside the {vertices} vertex line(s)")));
            }
        }
    }
    Ok(MapInfo { vertices, faces })
}

/// Native's map file under a Warband `Modules` folder
/// (`<Modules>/Native/map.txt`, the same join `uw new` uses for Native's
/// `languages/`).
pub fn native_map_path(modules: &Path) -> PathBuf {
    modules.join("Native").join(MAP_FILE)
}

/// Where an applied map came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSource {
    /// The generated one-node map ([`MapPreset::OneNode`]).
    Generated,
    /// Native's `map.txt`, copied byte-for-byte ([`MapPreset::NativeCopy`]).
    NativeCopy,
    /// The project's own root `map.txt` (the modder's map, J4 territory):
    /// it always wins over the preset, and is validated like any other.
    ProjectFile,
    /// The output already held a valid `map.txt`: kept untouched, never
    /// overwritten.
    AlreadyInOutput,
}

/// What applying a preset did, for the caller's log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledMap {
    pub source: MapSource,
    /// The `map.txt` in the output folder.
    pub path: PathBuf,
    pub info: MapInfo,
    /// The file's size in bytes.
    pub bytes: usize,
}

/// Puts the project's world map into `out` (the build's staging output,
/// `staging/out` in the `before_install` closure) and says what it did:
///
/// - an existing valid `out/map.txt` is kept as it is (never overwritten;
///   an invalid one is a loud error, also untouched);
/// - else the project's own root `map.txt`, when it has one, is validated
///   and copied;
/// - else the preset decides: [`MapPreset::OneNode`] writes
///   [`generated_map_text`], [`MapPreset::NativeCopy`] copies
///   `modules/Native/map.txt` byte-for-byte, validating it first — a
///   malformed Native map stops the build with nothing written, never a
///   half map.
///
/// `modules` is the Warband `Modules` folder (the caller's
/// `crate::build::find_modules`); it is only needed by the copy arm.
pub fn apply_map_preset(
    project: &Path,
    out: &Path,
    preset: MapPreset,
    modules: Option<&Path>,
) -> Result<InstalledMap, String> {
    let dest = out.join(MAP_FILE);
    if dest.is_file() {
        let bytes = fs::read(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let shown = dest.display().to_string();
        let text = String::from_utf8_lossy(&bytes);
        let info = validate_map_text(&text, &shown)?;
        return Ok(InstalledMap { source: MapSource::AlreadyInOutput, path: dest, info, bytes: bytes.len() });
    }
    let (bytes, source) = resolve_bytes(project, preset, modules)?;
    let shown = dest.display().to_string();
    let info = validate_map_text(String::from_utf8_lossy(&bytes).as_ref(), &shown)?;
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    write_new_map(&dest, &bytes)?;
    Ok(InstalledMap { source, path: dest, info, bytes: bytes.len() })
}

/// The map bytes a preset (or the project's own file) supplies, before the
/// caller validates and writes them.
fn resolve_bytes(project: &Path, preset: MapPreset, modules: Option<&Path>) -> Result<(Vec<u8>, MapSource), String> {
    let own = project.join(MAP_FILE);
    if own.is_file() {
        let bytes = fs::read(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        validate_map_text(String::from_utf8_lossy(&bytes).as_ref(), &own.display().to_string())?;
        return Ok((bytes, MapSource::ProjectFile));
    }
    match preset {
        MapPreset::OneNode => Ok((generated_map_text().into_bytes(), MapSource::Generated)),
        MapPreset::NativeCopy => {
            let modules = modules.ok_or_else(|| {
                format!(
                    "the empty base's map preset copies Native's {MAP_FILE}, but no Warband Modules folder is known; \
                     pass one (or install the game) — nothing was written"
                )
            })?;
            let from = native_map_path(modules);
            let bytes = fs::read(&from).map_err(|e| {
                format!(
                    "{}: {e} (the empty base's map preset copies this file; nothing was written)",
                    from.display()
                )
            })?;
            validate_map_text(String::from_utf8_lossy(&bytes).as_ref(), &from.display().to_string())?;
            Ok((bytes, MapSource::NativeCopy))
        }
    }
}

/// Writes `bytes` to a `map.txt` that must not exist yet (`create_new`, the
/// same never-overwrite rule `core_build`'s own file writes use): a file
/// made at `path` in the meantime is an error, and a failed write removes
/// what it made, so the output never holds half a map.
fn write_new_map(path: &Path, bytes: &[u8]) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-sal-c20-map-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A one-triangle plain map, the documented face shape.
    const TRIANGLE: &str = "3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 2\n";

    #[test]
    fn the_generated_map_is_the_one_node_map_and_deterministic() {
        assert_eq!(generated_map_text(), "1\n0 0 0\n0\n");
        assert_eq!(generated_map_text(), generated_map_text());
        assert_eq!(
            validate_map_text(&generated_map_text(), "map.txt"),
            Ok(MapInfo { vertices: 1, faces: 0 })
        );
    }

    #[test]
    fn terrain_codes_are_exactly_the_kits() {
        // header_terrain_types.py:1-13, read from the kit: 0-5 then 7-13.
        for code in [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13] {
            assert!(is_terrain_code(code), "{code} is a kit terrain code");
        }
        for code in [-1, 6, 14, 100] {
            assert!(!is_terrain_code(code), "{code} is not a kit terrain code");
        }
    }

    #[test]
    fn a_triangle_face_validates_and_the_unknown_field_is_preserved_not_assumed() {
        assert_eq!(validate_map_text(TRIANGLE, "m.txt"), Ok(MapInfo { vertices: 3, faces: 1 }));
        // The second face field is 0 throughout Native but its meaning is
        // unverified (docs/bilgi/harita.md): any whole number passes, the
        // value is never read as a meaning here.
        let other = TRIANGLE.replace("3 0 3", "3 7 3");
        assert!(validate_map_text(&other, "m.txt").is_ok());
        // CRLF line endings (a copied file may carry them) read the same.
        let crlf = TRIANGLE.replace('\n', "\r\n");
        assert_eq!(validate_map_text(&crlf, "m.txt"), Ok(MapInfo { vertices: 3, faces: 1 }));
    }

    #[test]
    fn malformed_maps_are_refused_by_name() {
        let cases: &[(&str, &str)] = &[
            ("", "the map is empty"),
            ("0\n0\n", "at least one vertex"),
            ("2\n0 0 0\n0\n", "ends early"),
            ("1\n0 0\n0\n", "a vertex is `x y z`"),
            ("1\n0 NaN 0\n0\n", "not a finite number"),
            ("1\n0 0 0\n1\n", "ends early"),
            ("3\n0 0 0\n1 0 0\n0 1 0\n1\n6 0 3 0 1 2\n", "terrain code 6 is not one of the kit's"),
            ("3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 4 0 1 2\n", "the third number is 4"),
            ("3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1 3\n", "outside the 3 vertex line(s)"),
            ("3\n0 0 0\n1 0 0\n0 1 0\n1\n3 0 3 0 1\n", "6 numbers"),
            ("1\n0 0 0\n0\nextra\n", "extra line after the last face"),
            ("x\n0 0 0\n0\n", "vertex count must be a whole number"),
        ];
        for (text, needle) in cases {
            let err = validate_map_text(text, "m.txt").unwrap_err();
            assert!(err.contains(needle), "{text:?}: {err} must contain {needle:?}");
            assert!(err.starts_with("m.txt:"), "{err} names the file");
        }
    }

    #[test]
    fn r3_resolution_defaults_to_the_copy_until_the_experiment_says_otherwise() {
        assert_eq!(MapPreset::resolve(Some(true)), MapPreset::OneNode);
        assert_eq!(MapPreset::resolve(Some(false)), MapPreset::NativeCopy);
        assert_eq!(MapPreset::resolve(None), MapPreset::NativeCopy);
        assert_eq!(MapPreset::parse(MapPreset::OneNode.as_str()), Ok(MapPreset::OneNode));
        assert_eq!(MapPreset::parse(MapPreset::NativeCopy.as_str()), Ok(MapPreset::NativeCopy));
        assert!(MapPreset::parse("empty").unwrap_err().contains("unknown map preset `empty`"));
    }

    #[test]
    fn the_generated_preset_writes_the_map_once_and_then_keeps_it() {
        let root = scratch("generated");
        let project = root.join("proje");
        let out = root.join("out");
        fs::create_dir_all(&project).unwrap();

        let made = apply_map_preset(&project, &out, MapPreset::OneNode, None).unwrap();
        assert_eq!(made.source, MapSource::Generated);
        assert_eq!(made.info, MapInfo { vertices: 1, faces: 0 });
        assert_eq!(fs::read_to_string(&made.path).unwrap(), generated_map_text());

        // A second build finds the map already in its output and keeps it
        // byte-for-byte, whatever preset it is asked for now.
        let again = apply_map_preset(&project, &out, MapPreset::NativeCopy, None).unwrap();
        assert_eq!(again.source, MapSource::AlreadyInOutput);
        assert_eq!(fs::read_to_string(&out.join(MAP_FILE)).unwrap(), generated_map_text());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_copy_preset_copies_natives_bytes_unchanged_after_validating_them() {
        let root = scratch("copy");
        let project = root.join("proje");
        let out = root.join("out");
        let modules = root.join("Modules");
        let native = modules.join("Native");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&native).unwrap();
        let native_text = TRIANGLE.replace('\n', "\r\n");
        fs::write(native.join(MAP_FILE), &native_text).unwrap();

        let made = apply_map_preset(&project, &out, MapPreset::NativeCopy, Some(&modules)).unwrap();
        assert_eq!(made.source, MapSource::NativeCopy);
        assert_eq!(made.info, MapInfo { vertices: 3, faces: 1 });
        assert_eq!(fs::read(native.join(MAP_FILE)).unwrap(), fs::read(&made.path).unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_malformed_or_missing_native_map_stops_the_build_with_nothing_written() {
        let root = scratch("badnative");
        let project = root.join("proje");
        let out = root.join("out");
        let modules = root.join("Modules");
        let native = modules.join("Native");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&native).unwrap();
        fs::write(native.join(MAP_FILE), "3\n0 0 0\n").unwrap();

        let err = apply_map_preset(&project, &out, MapPreset::NativeCopy, Some(&modules)).unwrap_err();
        assert!(err.contains("ends early"), "{err}");
        assert!(!out.join(MAP_FILE).exists(), "nothing was written");

        // No Modules folder known at all: the error names what is missing.
        let err = apply_map_preset(&project, &out, MapPreset::NativeCopy, None).unwrap_err();
        assert!(err.contains("no Warband Modules folder is known"), "{err}");
        // And a Modules folder without Native's map names the expected file.
        let err = apply_map_preset(&project, &out, MapPreset::NativeCopy, Some(&root.join("empty-modules"))).unwrap_err();
        assert!(err.contains("Native"), "{err}");
        assert!(err.contains(MAP_FILE), "{err}");
        assert!(!out.join(MAP_FILE).exists(), "nothing was written");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_existing_output_map_is_never_overwritten_even_by_another_preset() {
        let root = scratch("keep");
        let project = root.join("proje");
        let out = root.join("out");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join(MAP_FILE), TRIANGLE).unwrap();

        let kept = apply_map_preset(&project, &out, MapPreset::OneNode, None).unwrap();
        assert_eq!(kept.source, MapSource::AlreadyInOutput);
        assert_eq!(kept.info, MapInfo { vertices: 3, faces: 1 });
        assert_eq!(fs::read_to_string(out.join(MAP_FILE)).unwrap(), TRIANGLE);

        // An invalid map already in the output is a loud error, untouched.
        fs::write(out.join(MAP_FILE), "garbage\n").unwrap();
        let err = apply_map_preset(&project, &out, MapPreset::OneNode, None).unwrap_err();
        assert!(err.contains("vertex count must be a whole number"), "{err}");
        assert_eq!(fs::read_to_string(out.join(MAP_FILE)).unwrap(), "garbage\n");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_projects_own_map_wins_over_the_preset() {
        let root = scratch("own");
        let project = root.join("proje");
        let out = root.join("out");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(MAP_FILE), TRIANGLE).unwrap();

        let made = apply_map_preset(&project, &out, MapPreset::OneNode, None).unwrap();
        assert_eq!(made.source, MapSource::ProjectFile);
        assert_eq!(fs::read_to_string(&made.path).unwrap(), TRIANGLE);

        // A broken project map is refused by name, with nothing written.
        fs::write(project.join(MAP_FILE), "1\n0 0\n0\n").unwrap();
        let out2 = root.join("out2");
        let err = apply_map_preset(&project, &out2, MapPreset::OneNode, None).unwrap_err();
        assert!(err.contains("a vertex is `x y z`"), "{err}");
        assert!(!out2.join(MAP_FILE).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
