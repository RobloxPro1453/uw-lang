//! External Warband Tool Hub (OpenBRF, Thorgrim, Morgh, Cartographer, W.R.E.C.K., WSE2).
//!
//! Supports:
//! - Managed download & SHA-256 verification into `%LOCALAPPDATA%\UW\tools\<id>\<version>`
//! - Manual download pickup from Downloads (`.zip`, `.7z`, `.rar`, `.exe`)
//! - Attaching an already-installed external `.exe` (`custom_paths.json`) or installing
//!   a user-picked `.zip` / `.exe` archive
//! - Context-aware launch passing open mod assets (e.g. first `.brf` in `Resource/` to OpenBRF)
//! - Clean uninstall / detach (never deletes a user-owned external `.exe`)

use crate::commands::validate_launchable_exe;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CATALOG: &str = include_str!("../tools/catalog.json");
const ALLOWED_PREFIXES: &[&str] = &["https://github.com/", "https://objects.githubusercontent.com/"];
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Deserialize, Serialize, Clone)]
pub(crate) struct ToolEntry {
    pub id: String,
    pub name: String,
    pub job: String,
    pub author: String,
    pub license: String,
    pub page: String,
    /// `direct` (Studio downloads) or `manual` (owner downloads in the browser).
    pub route: String,
    pub url: Option<String>,
    pub version: Option<String>,
    pub sha256: Option<String>,
    pub exe: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    pub download_hint: String,
    pub tested_1174: String,
}

#[derive(Deserialize)]
struct Catalog {
    tools: Vec<ToolEntry>,
}

#[derive(Serialize)]
pub(crate) struct ToolStatus {
    #[serde(flatten)]
    pub entry: ToolEntry,
    pub installed: bool,
    pub custom_attached: bool,
    pub install_dir: String,
    pub exe_path: Option<String>,
    /// Manual route: a matching archive or exe found in Downloads, ready to install.
    pub pending_download: Option<String>,
    /// File kind of `pending_download` (`"zip"`, `"exe"`, `"archive"`).
    pub pending_download_kind: Option<String>,
    /// What open-mod context this tool can operate on (e.g. BRF count, map.txt, compiled .txt).
    pub context_hint: Option<String>,
}

fn catalog() -> Result<Vec<ToolEntry>, String> {
    serde_json::from_str::<Catalog>(CATALOG)
        .map(|c| c.tools)
        .map_err(|e| format!("araç kataloğu okunamadı: {e}"))
}

pub(crate) fn entry(id: &str) -> Result<ToolEntry, String> {
    catalog()?
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| format!("katalogda yok: {id}"))
}

fn tools_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|v| PathBuf::from(v).join("UW").join("tools"))
        .unwrap_or_else(|| std::env::temp_dir().join("UW").join("tools"))
}

fn custom_paths_file_in(root: &Path) -> PathBuf {
    root.join("custom_paths.json")
}

fn load_custom_paths_in(root: &Path) -> BTreeMap<String, String> {
    let Ok(raw) = std::fs::read_to_string(custom_paths_file_in(root)) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_custom_paths_in(root: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| format!("araç klasörü açılamadı: {e}"))?;
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    crate::platform::write_file_atomically(&custom_paths_file_in(root), json.as_bytes())
}

pub(crate) fn install_dir(t: &ToolEntry) -> PathBuf {
    tools_root()
        .join(&t.id)
        .join(t.version.as_deref().unwrap_or("current"))
}

fn downloads_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads"))
}

/// Case-insensitive search for `name` up to a few folders deep.
fn find_file(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if p
            .file_name()
            .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
        {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.into_iter().find_map(|d| find_file(&d, name, depth - 1))
}

fn custom_exe_of(t: &ToolEntry, root: &Path) -> Option<PathBuf> {
    let map = load_custom_paths_in(root);
    let path = PathBuf::from(map.get(&t.id)?);
    path.is_file().then_some(path)
}

fn managed_exe_of(t: &ToolEntry) -> Option<PathBuf> {
    find_file(&install_dir(t), t.exe.as_deref()?, 4)
}

pub(crate) fn exe_of(t: &ToolEntry) -> Option<(PathBuf, bool)> {
    if let Some(p) = custom_exe_of(t, &tools_root()) {
        return Some((p, true));
    }
    managed_exe_of(t).map(|p| (p, false))
}

fn is_installed(t: &ToolEntry) -> bool {
    if custom_exe_of(t, &tools_root()).is_some() {
        return true;
    }
    match &t.exe {
        Some(_) => managed_exe_of(t).is_some(),
        None => std::fs::read_dir(install_dir(t))
            .map(|mut r| r.next().is_some())
            .unwrap_or(false),
    }
}

pub(crate) fn normalize_match_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub(crate) fn download_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "zip" => Some("zip"),
        "exe" => Some("exe"),
        "7z" | "rar" => Some("archive"),
        _ => None,
    }
}

/// Newest matching `.zip`, `.7z`, `.rar`, or `.exe` in Downloads.
fn find_download(t: &ToolEntry) -> Option<PathBuf> {
    let dir = downloads_dir()?;
    let hint = normalize_match_key(&t.download_hint);
    let id_key = normalize_match_key(&t.id);
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let _kind = download_kind(&p)?;
            let name = p.file_name()?.to_string_lossy();
            let key = normalize_match_key(&name);
            let matches = (!hint.is_empty() && key.contains(&hint))
                || (!id_key.is_empty() && key.contains(&id_key));
            matches.then(|| {
                let m = e.metadata().and_then(|m| m.modified()).ok();
                (m, p)
            })
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

/// Find `.brf` files in `<workspace>/Resource` (sorted, deterministic).
pub(crate) fn find_workspace_brfs(workspace: &Path) -> Vec<PathBuf> {
    let res = workspace.join("Resource");
    let Ok(rd) = std::fs::read_dir(&res) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("brf"))
        })
        .collect();
    out.sort();
    out
}

fn context_hint_for(t: &ToolEntry, workspace: Option<&Path>) -> Option<String> {
    let ws = workspace?;
    if !ws.is_dir() {
        return None;
    }
    match t.id.as_str() {
        "openbrf" => {
            let brfs = find_workspace_brfs(ws);
            if brfs.is_empty() {
                Some("Modda Resource/*.brf yok (boş açılır)".into())
            } else {
                let first = brfs[0]
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Some(format!("Resource/ içinde {} .brf ({first} ile açılır)", brfs.len()))
            }
        }
        "thorgrim" | "cartographer" => {
            if ws.join("map.txt").is_file() {
                Some("Modda map.txt bulundu".into())
            } else {
                Some("Mod klasöründe map.txt yok".into())
            }
        }
        "morgh" => {
            if ws.join("troops.txt").is_file() || ws.join("item_kinds1.txt").is_file() {
                Some("Derlenmiş .txt mod dosyaları hazır".into())
            } else {
                Some("UW kaynak projesi (derlenmiş .txt için önce uw build)".into())
            }
        }
        "wse2" => {
            if ws.join("module.ini").is_file() {
                Some("module.ini hazır".into())
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("dosya okunamadı: {e}"))?;
    Ok(Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub(crate) fn url_allowed(url: &str) -> bool {
    ALLOWED_PREFIXES.iter().any(|p| url.starts_with(p)) && !url.contains("..") && !url.contains('@')
}

/// Unpack `zip` into `dest`; entries that would land outside `dest` are refused.
pub(crate) fn extract_zip(zip_path: &Path, dest: &Path) -> Result<usize, String> {
    let f = std::fs::File::open(zip_path).map_err(|e| format!("arşiv açılamadı: {e}"))?;
    let mut ar = zip::ZipArchive::new(f).map_err(|e| format!("zip değil ya da bozuk: {e}"))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("klasör açılamadı: {e}"))?;
    let mut n = 0;
    for i in 0..ar.len() {
        let mut file = ar.by_index(i).map_err(|e| format!("arşiv okunamadı: {e}"))?;
        let Some(rel) = file.enclosed_name() else {
            return Err(format!("güvensiz arşiv girdisi: {}", file.name()));
        };
        let out = dest.join(rel);
        if file.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut w =
            std::fs::File::create(&out).map_err(|e| format!("yazılamadı ({}): {e}", out.display()))?;
        std::io::copy(&mut file, &mut w).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn check_and_install_zip(t: &ToolEntry, archive: &Path) -> Result<String, String> {
    let len = std::fs::metadata(archive).map_err(|e| e.to_string())?.len();
    if len > MAX_ARCHIVE_BYTES {
        return Err("arşiv çok büyük".into());
    }
    let hash = sha256_file(archive)?;
    if let Some(want) = &t.sha256 {
        if !want.eq_ignore_ascii_case(&hash) {
            return Err(format!(
                "dosya katalogdakiyle aynı değil (SHA-256 {hash}); kurulmadı"
            ));
        }
    }
    let dest = install_dir(t);
    let staging = dest.with_extension("partial");
    let _ = std::fs::remove_dir_all(&staging);
    extract_zip(archive, &staging)?;
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&staging, &dest).map_err(|e| format!("kurulum tamamlanamadı: {e}"))?;
    Ok(hash)
}

fn install_local_file(t: &ToolEntry, file: &Path) -> Result<String, String> {
    match download_kind(file) {
        Some("zip") => check_and_install_zip(t, file),
        Some("exe") => {
            let dest = install_dir(t);
            std::fs::create_dir_all(&dest)
                .map_err(|e| format!("Kurulum klasörü açılamadı ({}): {e}", dest.display()))?;
            let file_name = t
                .exe
                .clone()
                .or_else(|| file.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| format!("{}.exe", t.id));
            let out_path = dest.join(file_name);
            let hash = sha256_file(file)?;
            std::fs::copy(file, &out_path)
                .map_err(|e| format!("Dosya kopyalanamadı ({}): {e}", out_path.display()))?;
            Ok(hash)
        }
        Some("archive") => Err(format!(
            "Seçilen dosya ({}) .7z/.rar biçiminde; Studio yalnız .zip dosyalarını otomatik açar. 7-Zip/WinRAR ile şu klasöre çıkarıp Yenile'ye basın: {}",
            file.display(),
            install_dir(t).display()
        )),
        _ => Err(format!("Desteklenmeyen dosya biçimi: {}", file.display())),
    }
}

fn status_of(t: ToolEntry, workspace: Option<&Path>) -> ToolStatus {
    let found = exe_of(&t);
    let custom_attached = found.as_ref().is_some_and(|(_, is_custom)| *is_custom);
    let installed = is_installed(&t);
    let pending = (!installed && t.route == "manual")
        .then(|| find_download(&t))
        .flatten();
    let pending_download_kind = pending
        .as_deref()
        .and_then(download_kind)
        .map(str::to_owned);
    let install_dir_str = if let Some((ref p, true)) = found {
        p.parent().unwrap_or(p).display().to_string()
    } else {
        install_dir(&t).display().to_string()
    };
    ToolStatus {
        install_dir: install_dir_str,
        exe_path: found.map(|(p, _)| p.display().to_string()),
        pending_download: pending.map(|p| p.display().to_string()),
        pending_download_kind,
        context_hint: context_hint_for(&t, workspace),
        installed,
        custom_attached,
        entry: t,
    }
}

#[tauri::command]
pub(crate) async fn tools_list(workspace: Option<String>) -> Result<Vec<ToolStatus>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ws = workspace
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(Path::new);
        Ok(catalog()?.into_iter().map(|t| status_of(t, ws)).collect())
    })
    .await
    .map_err(|e| format!("tool task panicked: {e}"))?
}

/// Direct route: download from the catalog URL with system `curl.exe`, check, unpack.
#[tauri::command]
pub(crate) async fn tool_install(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || install_direct(&id))
        .await
        .map_err(|e| format!("tool task panicked: {e}"))?
}

pub(crate) fn install_direct(id: &str) -> Result<String, String> {
    let t = entry(id)?;
    let url = t.url.clone().ok_or("bu araç elle indirilir")?;
    if !url_allowed(&url) {
        return Err("izinli olmayan indirme adresi".into());
    }
    let tmp = tools_root().join(format!("{}.download.zip", t.id));
    std::fs::create_dir_all(tools_root()).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-L",
        "--fail",
        "--silent",
        "--show-error",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "600",
        "-o",
    ])
    .arg(&tmp)
    .arg(&url)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    crate::platform::hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("indirme başlatılamadı: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "indirilemedi: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let r = check_and_install_zip(&t, &tmp);
    let _ = std::fs::remove_file(&tmp);
    r
}

/// Manual route: install the archive or exe the owner downloaded into Downloads.
#[tauri::command]
pub(crate) async fn tool_install_from_download(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t = entry(&id)?;
        let dl = find_download(&t).ok_or_else(|| {
            format!(
                "İndirilenler klasöründe '{}' ile eşleşen .zip, .7z, .rar veya .exe dosyası bulunamadı.",
                t.download_hint
            )
        })?;
        install_local_file(&t, &dl)
    })
    .await
    .map_err(|e| format!("tool task panicked: {e}"))?
}

/// Install a user-picked local `.zip` or `.exe` file into the managed tool directory.
#[tauri::command]
pub(crate) async fn tool_install_archive(id: String, archive_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t = entry(&id)?;
        let p = Path::new(&archive_path);
        if !p.is_file() {
            return Err(format!("Dosya bulunamadı: {archive_path}"));
        }
        install_local_file(&t, p)
    })
    .await
    .map_err(|e| format!("tool task panicked: {e}"))?
}

pub(crate) fn attach_exe_in(root: &Path, id: &str, exe_path: &str) -> Result<String, String> {
    let _ = entry(id)?;
    validate_launchable_exe(exe_path)?;
    let mut map = load_custom_paths_in(root);
    map.insert(id.to_owned(), exe_path.to_owned());
    save_custom_paths_in(root, &map)?;
    Ok(exe_path.to_owned())
}

/// Attach an already-installed external `.exe` on the owner's machine (never copies or modifies it).
#[tauri::command]
pub(crate) fn tool_attach_exe(id: String, exe_path: String) -> Result<String, String> {
    attach_exe_in(&tools_root(), &id, &exe_path)
}

pub(crate) fn uninstall_in(root: &Path, id: &str) -> Result<(), String> {
    let _ = entry(id)?;
    let mut map = load_custom_paths_in(root);
    if map.remove(id).is_some() {
        save_custom_paths_in(root, &map)?;
    }
    let managed = root.join(id);
    if managed.is_dir() {
        std::fs::remove_dir_all(&managed)
            .map_err(|e| format!("Araç klasörü silinemedi ({}): {e}", managed.display()))?;
    }
    Ok(())
}

/// Remove a managed tool install or detach a custom-attached `.exe` (never deletes user-owned external files).
#[tauri::command]
pub(crate) fn tool_uninstall(id: String) -> Result<(), String> {
    uninstall_in(&tools_root(), &id)
}

#[tauri::command]
pub(crate) fn tool_launch(id: String, workspace: Option<String>) -> Result<String, String> {
    let t = entry(&id)?;
    let (exe, _) = exe_of(&t).ok_or_else(|| {
        let expected = t.exe.as_deref().unwrap_or("çalıştırılabilir dosya");
        format!(
            "{} bulunamadı (beklenen: {} içinde {}). Aracı kurun ya da mevcut .exe dosyasını bağlayın.",
            t.name,
            install_dir(&t).display(),
            expected
        )
    })?;
    let path = exe.display().to_string();
    validate_launchable_exe(&path)?;

    let ws = workspace
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(Path::new)
        .filter(|p| p.is_dir());

    let mut cmd = Command::new(&exe);
    cmd.args(&t.args).stdin(Stdio::null());

    // Context-aware launch: OpenBRF opens the open mod's first .brf directly when present.
    let mut launch_note = format!("{} başlatıldı", t.name);
    if t.id == "openbrf" {
        if let Some(mod_dir) = ws {
            let brfs = find_workspace_brfs(mod_dir);
            if let Some(first_brf) = brfs.first() {
                cmd.arg(first_brf);
                launch_note = format!("{} başlatıldı: {}", t.name, first_brf.display());
            }
            let res_dir = mod_dir.join("Resource");
            if res_dir.is_dir() {
                cmd.current_dir(&res_dir);
            } else if let Some(dir) = exe.parent() {
                cmd.current_dir(dir);
            }
        } else if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
    } else if let Some(dir) = exe.parent() {
        // Morgh / Thorgrim / Cartographer / WSE2 read sibling config/lua/dll files from their exe dir.
        cmd.current_dir(dir);
    }

    cmd.spawn()
        .map(|_| launch_note)
        .map_err(|e| format!("{} başlatılamadı ({path}): {e}", t.name))
}

#[cfg(test)]
mod real_download {
    /// Manual check (network): `cargo test real_openbrf -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_openbrf() {
        let hash = super::install_direct("openbrf").expect("install");
        let t = super::entry("openbrf").unwrap();
        println!("sha256={hash} exe={:?}", super::exe_of(&t));
        assert!(super::is_installed(&t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn catalog_parses_and_direct_urls_are_allowed() {
        let tools = catalog().expect("catalog");
        assert!(tools.len() >= 4);
        for t in &tools {
            if t.route == "direct" {
                assert!(url_allowed(t.url.as_deref().unwrap()), "{}", t.id);
            } else {
                assert!(t.url.is_none(), "{} manual must not carry a url", t.id);
            }
        }
    }

    #[test]
    fn urls_outside_allow_list_are_refused() {
        assert!(!url_allowed("http://github.com/x.zip"));
        assert!(!url_allowed("https://evil.example/x.zip"));
        assert!(!url_allowed("https://github.com@evil.example/x.zip"));
        assert!(!url_allowed("https://github.com/../x.zip"));
    }

    #[test]
    fn zip_slip_is_refused_and_normal_zip_extracts() {
        let dir = std::env::temp_dir().join(format!("uw_tool_zip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: &str, entry: &str| {
            let p = dir.join(name);
            let mut w = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            w.start_file(entry, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"x").unwrap();
            w.finish().unwrap();
            p
        };
        let good = make("good.zip", "tool/app.exe");
        assert_eq!(extract_zip(&good, &dir.join("out")).unwrap(), 1);
        assert!(dir.join("out/tool/app.exe").is_file());
        let bad = make("bad.zip", "../escape.txt");
        assert!(extract_zip(&bad, &dir.join("out2")).is_err());
        assert!(!dir.join("escape.txt").exists());
        assert_eq!(sha256_file(&dir.join("out/tool/app.exe")).unwrap().len(), 64);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_attach_and_uninstall_preserve_external_exe() {
        let dir = std::env::temp_dir().join(format!("uw_tool_attach_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("tools");
        let external_exe = dir.join("external").join("openBrf.exe");
        std::fs::create_dir_all(external_exe.parent().unwrap()).unwrap();
        std::fs::write(&external_exe, b"MZ").unwrap();

        let exe_s = external_exe.to_string_lossy().into_owned();
        attach_exe_in(&root, "openbrf", &exe_s).expect("attach");
        let t = entry("openbrf").unwrap();
        assert_eq!(custom_exe_of(&t, &root).as_deref(), Some(external_exe.as_path()));

        uninstall_in(&root, "openbrf").expect("detach");
        assert!(custom_exe_of(&t, &root).is_none());
        assert!(external_exe.is_file(), "external exe must never be deleted on detach");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_workspace_brfs_and_download_kind() {
        let dir = std::env::temp_dir().join(format!("uw_tool_brf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Resource")).unwrap();
        std::fs::write(dir.join("Resource").join("b.brf"), b"x").unwrap();
        std::fs::write(dir.join("Resource").join("a.BRF"), b"x").unwrap();
        std::fs::write(dir.join("Resource").join("readme.txt"), b"x").unwrap();
        let brfs = find_workspace_brfs(&dir);
        assert_eq!(brfs.len(), 2);
        assert!(brfs[0].file_name().unwrap().to_string_lossy().eq_ignore_ascii_case("a.brf"));
        assert_eq!(download_kind(Path::new("Morghs_1_50.zip")), Some("zip"));
        assert_eq!(download_kind(Path::new("OpenBRF.7z")), Some("archive"));
        assert_eq!(download_kind(Path::new("MapEditor.exe")), Some("exe"));
        assert_eq!(normalize_match_key("Morgh's-Editor_1.5"), "morghseditor15");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
