//! `uw setup` and automatic standalone discovery for Python 2.7, TaleWorlds Module System 1.171,
//! `atlas.json`, and Warband's `Modules/` folder.
//!
//! No TaleWorlds files are shipped with UW: on first use (or `uw setup`), UW downloads the official
//! Module System 1.171 ZIP directly from TaleWorlds, verifies its SHA-256 checksum, extracts it into
//! the local UW data directory (`%LOCALAPPDATA%\uw` on Windows), and generates `atlas.json` using the
//! bundled portable Python 2.7 (`-B -E -s`) in a temporary staging copy.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};

/// Official TaleWorlds Module System 1.171 download URL (direct HTTPS, ~1.32 MB).
pub const KIT_URL: &str = "https://download.taleworlds.com/mb_warband_module_system_1171.zip";

/// Verified SHA-256 of TaleWorlds' official `mb_warband_module_system_1171.zip` (1,387,976 bytes).
pub const KIT_ZIP_SHA256: &str = "b8d5095031ed2b9df0a4020097bea06b6137022a52cd24a9d5c6b575444b16e1";

/// Embedded `py/atlas_dump.py` (Python 2.7 only, run with `-B -E -s` inside a temp staging copy).
pub(crate) const ATLAS_DUMP_PY: &str = include_str!("../../../py/atlas_dump.py");

const KIT_DIR_NAME: &str = "Module_system 1.171";

/// What [`game_atlas`] keeps begins with this.
const GAME_ATLAS: &str = "native-of-the-game-";

const USAGE: &str = "usage:
  uw setup [--force] [--kit <folder>] [--python <python27.exe>]
      download the official TaleWorlds Module System 1.171 (if missing), verify its SHA-256,
      and generate atlas.json using the bundled or installed Python 2.7.
      `uw new` and its projects need only the game. With the kit, `uw new` also has the names Native's authors
      gave their local variables; without it they are named after what they hold.";

/// `uw build --json`: first-run setup progress goes to stderr so stdout stays NDJSON.
static PROGRESS_TO_STDERR: AtomicBool = AtomicBool::new(false);

/// Sends setup progress to stderr (set by `uw build --json` before any automatic setup runs).
pub fn progress_to_stderr() {
    PROGRESS_TO_STDERR.store(true, Ordering::Relaxed);
}

fn progress(text: String) {
    if PROGRESS_TO_STDERR.load(Ordering::Relaxed) {
        eprintln!("{text}");
    } else {
        println!("{text}");
    }
}

/// Directory containing the running `uw` executable.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Dev repository root when running inside a git/cargo checkout of universal_warband.
/// Returns `None` for standalone release bundles (where `python27/` sits beside `uw.exe`) or when
/// `UW_HOME` explicitly selects an isolated data directory.
pub fn dev_repo_root() -> Option<PathBuf> {
    if std::env::var_os("UW_HOME").is_some_and(|v| !v.is_empty()) {
        return None;
    }
    if exe_dir().is_some_and(|dir| dir.join("python27").is_dir()) {
        return None;
    }
    let is_repo = |dir: &Path| dir.join("Cargo.toml").is_file() && dir.join("kit-meta").is_dir();
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = cwd.ancestors().find(|d| is_repo(d)) {
            return Some(crate::plain(found.to_path_buf()));
        }
    }
    let built_from = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    is_repo(&built_from).then(|| crate::plain(built_from.canonicalize().unwrap_or(built_from)))
}

/// Persistent data/cache directory for standalone UW (`UW_HOME`, else portable `<exe_dir>`, else `%LOCALAPPDATA%\uw`).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("UW_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(exe) = exe_dir() {
        if exe.join(".uw-portable").is_file() || exe.join(KIT_DIR_NAME).join("build_module.bat").is_file() {
            return exe;
        }
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local).join("uw");
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("uw");
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join(".uw");
    }
    std::env::temp_dir().join("uw")
}

/// Working/staging directory for building `mod_name`: `<UW_HOME>/build/<mod>` when `UW_HOME` is
/// explicitly set, else `<repo>/target/uw-build/<mod>` inside a dev checkout, otherwise
/// `<data_dir>/build/<mod>` so user mod folders stay clean.
pub fn build_work_dir(project_dir: &Path, mod_name: &str) -> PathBuf {
    if let Some(home) = std::env::var_os("UW_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join("build").join(mod_name);
    }
    if let Some(atlas) = crate::build::find_up(project_dir, crate::ATLAS_REL) {
        if let Some(root) = atlas.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
            return root.join("target").join("uw-build").join(mod_name);
        }
    }
    if let Some(repo) = dev_repo_root() {
        return repo.join("target").join("uw-build").join(mod_name);
    }
    data_dir().join("build").join(mod_name)
}

/// Locates Python 2.7: explicit `--python`, `UW_PYTHON`, bundled `<exe_dir>/python27/python.exe`,
/// cached `<data_dir>/python27/python.exe`, or system default `C:\Python27\python.exe`.
pub fn find_python27(explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return path.is_file().then_some(path);
    }
    if let Some(env_py) = std::env::var_os("UW_PYTHON").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env_py);
        if path.is_file() {
            return Some(path);
        }
    }
    find_python27_in(exe_dir().as_deref(), Some(&data_dir()), Path::new(uw_kitrun::DEFAULT_PYTHON27))
}

fn find_python27_in(exe: Option<&Path>, data: Option<&Path>, default: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = exe {
        candidates.push(dir.join("python27").join("python.exe"));
        candidates.push(dir.join("python27").join("python"));
    }
    if let Some(dir) = data {
        candidates.push(dir.join("python27").join("python.exe"));
        candidates.push(dir.join("python27").join("python"));
    }
    candidates.push(default.to_path_buf());
    candidates.into_iter().find(|p| p.is_file())
}

/// Locates an already-installed Module System kit without downloading.
pub fn find_existing_kit(project_dir: &Path, explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path);
    }
    if let Some(env_kit) = std::env::var_os("UW_KIT").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env_kit);
        if path.join("build_module.bat").is_file() {
            return Some(path);
        }
    }
    if let Some(found) = crate::build::find_kit(project_dir) {
        return Some(found);
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = crate::build::find_kit(&cwd) {
            return Some(found);
        }
    }
    if let Some(exe) = exe_dir() {
        let near = exe.join(KIT_DIR_NAME);
        if near.join("build_module.bat").is_file() {
            return Some(near);
        }
    }
    let cached = data_dir().join(KIT_DIR_NAME);
    if cached.join("build_module.bat").is_file() {
        return Some(cached);
    }
    if let Some(repo) = dev_repo_root() {
        if let Some(found) = crate::build::find_kit(&repo) {
            return Some(found);
        }
    }
    None
}

/// Locates an existing `atlas.json` without generating one.
pub fn find_existing_atlas(dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(env_atlas) = std::env::var_os("UW_ATLAS").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env_atlas);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(start) = dir {
        if let Some(found) = crate::build::find_up(start, crate::ATLAS_REL) {
            return Some(found);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = cwd.ancestors().map(|d| d.join(crate::ATLAS_REL)).find(|p| p.is_file()) {
            return Some(found);
        }
    }
    let cached = data_dir().join("atlas.json");
    if cached.is_file() {
        return Some(cached);
    }
    if let Some(repo) = dev_repo_root() {
        let repo_atlas = repo.join(crate::ATLAS_REL);
        if repo_atlas.is_file() {
            return Some(repo_atlas);
        }
    }
    None
}

/// The game's own Native as an atlas, for a machine without the kit: read once, then kept in the data folder until
/// the game or `uw` changes. `None` when the game is not here.
pub fn game_atlas() -> Result<Option<PathBuf>, String> {
    let Some(native) = find_modules().map(|modules| modules.join("Native")) else { return Ok(None) };
    let stamp = |path: &Path| {
        let meta = fs::metadata(path).ok()?;
        Some(format!("{} {} {:?}\n", path.display(), meta.len(), meta.modified().ok()))
    };
    let mut files: Vec<PathBuf> = fs::read_dir(&native)
        .map_err(|e| format!("{}: {e}", native.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "txt"))
        .collect();
    files.sort();
    files.extend(std::env::current_exe());
    let stamps: String = files.iter().filter_map(|path| stamp(path)).collect();
    let folder = data_dir();
    let kept = folder.join(format!("{GAME_ATLAS}{}.json", &uw_kitrun::sha256_bytes(stamps.as_bytes())[..16]));
    if kept.is_file() {
        return Ok(Some(kept));
    }
    let mut atlas = crate::base::opened(&uw_decomp::words::atlas(), &native)?;
    if let Some(kit) = atlas.kit_hash.as_deref().and_then(uw_decomp::words::kit_of) {
        atlas.kit_hash = Some(kit);
        atlas = uw_decomp::words::call_as_the_kit(atlas);
    }
    let text = serde_json::to_string(&atlas).map_err(|e| e.to_string())?;
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let old = fs::read_dir(&folder).into_iter().flatten().flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with(GAME_ATLAS));
    for entry in old {
        let _ = fs::remove_file(entry.path());
    }
    // two may begin at once, and neither may read half of it
    let half = kept.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&half, text).map_err(|e| format!("{}: {e}", half.display()))?;
    fs::rename(&half, &kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    Ok(Some(kept))
}

/// Ensures Module System 1.171 is present (downloading from TaleWorlds on first use if needed).
pub fn ensure_kit(project_dir: &Path, explicit: Option<PathBuf>, force: bool) -> Result<PathBuf, String> {
    if !force {
        if let Some(found) = find_existing_kit(project_dir, explicit) {
            return Ok(found);
        }
    } else if let Some(path) = explicit {
        return Ok(path);
    }
    if std::env::var_os("UW_NO_AUTO_SETUP").is_some() {
        return Err("Module System 1.171 kit not found (UW_NO_AUTO_SETUP is set); pass --kit <folder> or run `uw setup`".into());
    }
    download_and_extract_kit(&data_dir())
}

/// Ensures `atlas.json` exists (downloading the kit and dumping the atlas automatically on first use).
pub fn ensure_atlas(
    project_dir: &Path,
    explicit_atlas: Option<PathBuf>,
    explicit_kit: Option<PathBuf>,
    explicit_python: Option<PathBuf>,
    force: bool,
) -> Result<PathBuf, String> {
    if !force {
        if let Some(path) = explicit_atlas {
            return Ok(path);
        }
        if let Some(found) = find_existing_atlas(Some(project_dir)) {
            return Ok(found);
        }
    } else if let Some(path) = explicit_atlas {
        return Ok(path);
    }
    if std::env::var_os("UW_NO_AUTO_SETUP").is_some() {
        return Err("no atlas.json found (UW_NO_AUTO_SETUP is set); run `uw setup` or pass --atlas <path>".into());
    }
    let kit = ensure_kit(project_dir, explicit_kit, false)?;
    let python = find_python27(explicit_python).ok_or_else(|| {
        "Python 2.7 not found (checked bundled python27/ and C:\\Python27\\python.exe); pass --python <python.exe>".to_owned()
    })?;
    let out_atlas = data_dir().join("atlas.json");
    generate_atlas(&kit, &python, &out_atlas)?;
    Ok(out_atlas)
}

/// Downloads TaleWorlds' official Module System 1.171 ZIP via `curl`, verifies SHA-256, and unpacks it safely.
fn download_and_extract_kit(dest_root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dest_root).map_err(|e| format!("{}: {e}", dest_root.display()))?;
    let target = dest_root.join(KIT_DIR_NAME);
    let stamp = std::process::id();
    let zip_path = dest_root.join(format!("module_system_1171.{stamp}.zip.tmp"));
    let unpack_dir = dest_root.join(format!("module_system_1171.{stamp}.unpack"));
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_dir_all(&unpack_dir);

    progress("setup     downloading official TaleWorlds Module System 1.171 (1.3 MB)...".to_owned());
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let status = Command::new(curl)
        .args(["-fsSL", "--retry", "2", "--max-time", "120", KIT_URL, "-o"])
        .arg(&zip_path)
        .status()
        .map_err(|e| format!("failed to run `{curl}` to download Module System 1.171: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(&zip_path);
        return Err(format!(
            "download of {KIT_URL} failed (exit {:?}); check your internet connection or pass --kit <folder>",
            status.code()
        ));
    }

    let actual_hash = uw_kitrun::sha256_file(&zip_path).map_err(|e| {
        let _ = fs::remove_file(&zip_path);
        e.to_string()
    })?;
    if let Err(err) = verify_sha256(&actual_hash, KIT_ZIP_SHA256) {
        let _ = fs::remove_file(&zip_path);
        return Err(err);
    }

    extract_zip_safe(&zip_path, &unpack_dir).map_err(|e| {
        let _ = fs::remove_file(&zip_path);
        let _ = fs::remove_dir_all(&unpack_dir);
        e
    })?;
    let _ = fs::remove_file(&zip_path);

    let extracted_kit = find_extracted_kit(&unpack_dir).ok_or_else(|| {
        let _ = fs::remove_dir_all(&unpack_dir);
        "downloaded ZIP did not contain a Module_system folder with build_module.bat".to_owned()
    })?;

    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    fs::rename(&extracted_kit, &target).map_err(|e| format!("{} -> {}: {e}", extracted_kit.display(), target.display()))?;
    let _ = fs::remove_dir_all(&unpack_dir);
    progress(format!("setup     Module System 1.171 ready at {}", target.display()));
    Ok(target)
}

fn verify_sha256(actual: &str, expected: &str) -> Result<(), String> {
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(format!(
            "SHA-256 mismatch for downloaded Module System 1.171 ZIP: expected {expected}, got {actual}; refusing to extract"
        ));
    }
    Ok(())
}

/// The most a downloaded zip may hold once it is unpacked.
pub const MOST: u64 = 512 << 20;

/// Copies one entry of a zip and takes what it held off `left`. What the zip says of its own size is not believed: the
/// bytes that come out are counted, and an entry that brings too many is an error and leaves no file behind.
pub fn unpack(entry: &mut impl io::Read, to: &Path, left: &mut u64) -> Result<(), String> {
    let mut dst = fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let copied = io::copy(&mut io::Read::take(&mut *entry, *left + 1), &mut dst).map_err(|e| format!("{}: {e}", to.display()));
    match copied {
        Ok(bytes) if bytes <= *left => {
            *left -= bytes;
            Ok(())
        }
        other => {
            drop(dst);
            let _ = fs::remove_file(to);
            other.and(Err(format!("{}: this zip unpacks to more than {} MB; it is not what it should be", to.display(), MOST >> 20)))
        }
    }
}

/// Extracts `zip_path` into `dest`, refusing any entry that escapes `dest` (zip-slip protection).
pub fn extract_zip_safe(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let mut left = MOST;
    let file = fs::File::open(zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    fs::create_dir_all(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("zip entry {i}: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!("refusing unsafe zip entry path '{}'", entry.name().unwrap_or_default()));
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            unpack(&mut entry, &out, &mut left)?;
        }
    }
    Ok(())
}

fn find_extracted_kit(root: &Path) -> Option<PathBuf> {
    if root.join("build_module.bat").is_file() {
        return Some(root.to_path_buf());
    }
    for entry in fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("build_module.bat").is_file() {
            return Some(path);
        }
    }
    None
}

/// Generates `atlas.json` by running the embedded `py/atlas_dump.py` inside a fresh temporary
/// staging copy of `kit` with Python 2.7 (`-B -E -s`). Never writes inside `kit`.
pub fn generate_atlas(kit: &Path, python: &Path, out_atlas: &Path) -> Result<(), String> {
    if let Some(parent) = out_atlas.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let staging = data_dir().join("atlas-staging");
    let stage = uw_kitrun::StageOptions {
        kit: kit.to_path_buf(),
        staging: staging.clone(),
        no_ids: false,
        overlay: None,
        kept: uw_kitrun::Kept::default(),
    };
    progress("setup     generating Native atlas from Module System 1.171...".to_owned());
    let report = uw_kitrun::build(&stage, python).map_err(|e| {
        let _ = fs::remove_dir_all(&staging);
        e.to_string()
    })?;
    if !report.failed_steps.is_empty() {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!(
            "atlas generation failed: kit build failed in {}",
            report.failed_steps.join(", ")
        ));
    }
    let kit_hash = report.kit_hash;
    let script = staging.join("_uw_atlas_dump.py");
    fs::write(&script, ATLAS_DUMP_PY).map_err(|e| format!("{}: {e}", script.display()))?;
    let tmp_atlas = out_atlas.with_extension("json.tmp");
    let mut cmd = Command::new(python);
    cmd.args(["-B", "-E", "-s"])
        .arg(&script)
        .arg(&tmp_atlas)
        .arg(&kit_hash)
        .current_dir(&staging);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_uppercase().starts_with("PYTHON") {
            cmd.env_remove(&key);
        }
    }
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run Python 2.7 at {}: {e}", python.display()))?;
    let _ = fs::remove_dir_all(&staging);
    if !output.status.success() {
        let _ = fs::remove_file(&tmp_atlas);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("atlas generation failed:\n{stderr}"));
    }
    if out_atlas.exists() {
        let _ = fs::remove_file(out_atlas);
    }
    fs::rename(&tmp_atlas, out_atlas).map_err(|e| format!("{} -> {}: {e}", tmp_atlas.display(), out_atlas.display()))?;
    progress(format!("setup     atlas ready at {}", out_atlas.display()));
    Ok(())
}

/// Discovers Warband's `Modules/` folder: `UW_MODULES`, Steam default libraries, Steam
/// `libraryfolders.vdf`, Windows Registry (Steam / standalone Warband), and GOG defaults.
pub fn find_modules() -> Option<PathBuf> {
    let valid = |p: &Path| p.join("Native").join("module.ini").is_file();
    if let Some(env_mods) = std::env::var_os("UW_MODULES").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env_mods);
        if valid(&path) {
            return Some(path);
        }
    }
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband\Modules"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\MountBlade Warband\Modules"),
        PathBuf::from(r"C:\GOG Games\Mount & Blade Warband\Modules"),
        PathBuf::from(r"C:\Program Files (x86)\Mount&Blade Warband\Modules"),
    ];
    for vdf in [
        Path::new(r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf"),
        Path::new(r"C:\Program Files\Steam\steamapps\libraryfolders.vdf"),
    ] {
        if let Ok(text) = fs::read_to_string(vdf) {
            for lib in parse_steam_library_paths(&text) {
                candidates.push(lib.join("steamapps").join("common").join("MountBlade Warband").join("Modules"));
            }
        }
    }
    #[cfg(windows)]
    {
        if let Some(steam_root) = query_reg_sz(r"HKCU\Software\Valve\Steam", "SteamPath") {
            let root = PathBuf::from(steam_root.replace('/', "\\"));
            candidates.push(root.join("steamapps").join("common").join("MountBlade Warband").join("Modules"));
            let vdf = root.join("steamapps").join("libraryfolders.vdf");
            if let Ok(text) = fs::read_to_string(&vdf) {
                for lib in parse_steam_library_paths(&text) {
                    candidates.push(lib.join("steamapps").join("common").join("MountBlade Warband").join("Modules"));
                }
            }
        }
        for key in [r"HKLM\SOFTWARE\WOW6432Node\Mount&Blade Warband", r"HKLM\SOFTWARE\Mount&Blade Warband"] {
            if let Some(dir) = query_reg_sz(key, "") {
                candidates.push(PathBuf::from(dir).join("Modules"));
            }
        }
    }
    candidates.into_iter().find(|p| valid(p))
}

#[cfg(windows)]
fn query_reg_sz(key: &str, value_name: &str) -> Option<String> {
    let mut cmd = Command::new("reg.exe");
    cmd.args(["query", key]);
    if value_name.is_empty() {
        cmd.arg("/ve");
    } else {
        cmd.args(["/v", value_name]);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some((_, rest)) = line.split_once("REG_SZ") {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(val.to_owned());
            }
        }
    }
    None
}

/// Extracts `"path" "<dir>"` values from Steam's `libraryfolders.vdf`.
pub fn parse_steam_library_paths(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let parts: Vec<&str> = line.split('"').collect();
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
            let raw = parts[3].replace(r"\\", r"\");
            if !raw.is_empty() {
                out.push(PathBuf::from(raw));
            }
        }
    }
    out
}

/// `uw setup [--force] [--kit <folder>] [--python <python27.exe>]`
pub fn cmd(args: &[String]) -> ExitCode {
    let mut force = false;
    let mut kit = None;
    let mut python = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--force" => force = true,
            "--kit" => match it.next() {
                Some(p) => kit = Some(PathBuf::from(p)),
                None => return crate::fail("--kit needs a path"),
            },
            "--python" => match it.next() {
                Some(p) => python = Some(PathBuf::from(p)),
                None => return crate::fail("--python needs a path"),
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => return crate::fail(&format!("unexpected argument '{other}'\n{USAGE}")),
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let kit_dir = match ensure_kit(&cwd, kit, force) {
        Ok(dir) => dir,
        Err(err) => return crate::fail(&err),
    };
    let py = match find_python27(python) {
        Some(py) => py,
        None => {
            return crate::fail(
                "Python 2.7 not found (checked bundled python27/ and C:\\Python27\\python.exe); pass --python <python.exe>",
            )
        }
    };
    let out_atlas = data_dir().join("atlas.json");
    if force || !out_atlas.is_file() {
        if let Err(err) = generate_atlas(&kit_dir, &py, &out_atlas) {
            return crate::fail(&err);
        }
    } else {
        println!("setup     atlas already ready at {}", out_atlas.display());
    }
    println!("setup     Python 2.7: {}", py.display());
    match find_modules() {
        Some(mods) => println!("setup     Warband Modules: {}", mods.display()),
        None => println!("setup     Warband Modules not found automatically (pass --modules <path> or --no-install when building)"),
    }
    println!("done      UW is ready. Try: uw new MyMod");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sha256_mismatch_rejects_archive_before_extraction() {
        assert!(verify_sha256(KIT_ZIP_SHA256, KIT_ZIP_SHA256).is_ok());
        let err = verify_sha256("0000", KIT_ZIP_SHA256).unwrap_err();
        assert!(err.contains("SHA-256 mismatch"), "{err}");
    }

    fn zipped(at: &str, write: impl FnOnce(&mut zip::ZipWriter<fs::File>)) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("uw-{at}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.zip");
        let mut writer = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        write(&mut writer);
        writer.finish().unwrap();
        (dir, path)
    }

    #[test]
    fn a_link_in_a_zip_is_never_made() {
        let (dir, path) = zipped("ziplink", |zip| {
            zip.add_symlink("kit", "../..", zip::write::SimpleFileOptions::default()).unwrap();
            zip.start_file("kit/out.txt", zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"evil").unwrap();
        });
        let out = dir.join("a/b/out");
        let _ = extract_zip_safe(&path, &out);
        assert!(!fs::symlink_metadata(out.join("kit")).is_ok_and(|at| at.file_type().is_symlink()));
        assert!(!dir.join("a/out.txt").exists() && !dir.join("out.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_zip_that_holds_too_much_ends_in_an_error() {
        let dir = std::env::temp_dir().join(format!("uw-zipbig-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut left = 10;
        unpack(&mut &b"123456"[..], &dir.join("one"), &mut left).unwrap();
        let err = unpack(&mut &b"12345"[..], &dir.join("two"), &mut left).unwrap_err();
        assert!(err.contains("more than 512 MB"), "{err}");
        assert!(dir.join("one").exists() && !dir.join("two").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_slip_entry_is_refused() {
        let dir = std::env::temp_dir().join(format!("uw-zipslip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("bad.zip");
        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("../escape.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"evil").unwrap();
            writer.finish().unwrap();
        }
        let out = dir.join("out");
        let err = extract_zip_safe(&zip_path, &out).unwrap_err();
        assert!(err.contains("unsafe zip entry"), "{err}");
        assert!(!dir.join("escape.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_python27_prefers_bundled_next_to_exe() {
        let dir = std::env::temp_dir().join(format!("uw-findpy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let exe = dir.join("bin");
        let data = dir.join("data");
        let bundled = exe.join("python27").join("python.exe");
        let cached = data.join("python27").join("python.exe");
        fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        fs::create_dir_all(cached.parent().unwrap()).unwrap();
        fs::write(&bundled, b"exe").unwrap();
        fs::write(&cached, b"data").unwrap();
        assert_eq!(find_python27_in(Some(&exe), Some(&data), Path::new("C:/nope/python.exe")), Some(bundled));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_steam_libraryfolders_vdf_finds_extra_drives() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "path"      "D:\\SteamLibrary"
    }
}
"#;
        let paths = parse_steam_library_paths(vdf);
        assert_eq!(
            paths,
            vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]
        );
    }
}
