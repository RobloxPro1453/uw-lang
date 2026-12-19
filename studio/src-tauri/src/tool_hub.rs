//! Tool hub (docs/bilgi/studio_gorunus/ARAC_MERKEZI_PLANI.md): community
//! Warband tools are fetched at run time from their own source onto the
//! owner's machine (`%LOCALAPPDATA%\UW\tools\<id>\<version>`), checked,
//! unpacked and launched. No tool file is ever committed or shipped; the
//! repository holds only `tools/catalog.json` (metadata).
//!
//! Rules: HTTPS only, allow-listed hosts only, SHA-256 checked when the
//! catalog pins one, archive entries may not escape the install folder,
//! nothing runs elevated, launching goes through `validate_launchable_exe`.
//! Sites that refuse automated access (Nexus, TaleWorlds forum) use the manual
//! route: the owner downloads in the browser, Studio picks the zip up from the
//! Downloads folder.

use crate::commands::validate_launchable_exe;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
    pub install_dir: String,
    pub exe_path: Option<String>,
    /// Manual route: a matching zip found in Downloads, ready to install.
    pub pending_download: Option<String>,
}

fn catalog() -> Result<Vec<ToolEntry>, String> {
    serde_json::from_str::<Catalog>(CATALOG)
        .map(|c| c.tools)
        .map_err(|e| format!("araç kataloğu okunamadı: {e}"))
}

fn entry(id: &str) -> Result<ToolEntry, String> {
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

fn install_dir(t: &ToolEntry) -> PathBuf {
    tools_root().join(&t.id).join(t.version.as_deref().unwrap_or("current"))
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
        } else if p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.into_iter().find_map(|d| find_file(&d, name, depth - 1))
}

fn exe_of(t: &ToolEntry) -> Option<PathBuf> {
    find_file(&install_dir(t), t.exe.as_deref()?, 4)
}

fn is_installed(t: &ToolEntry) -> bool {
    match &t.exe {
        Some(_) => exe_of(t).is_some(),
        None => std::fs::read_dir(install_dir(t)).map(|mut r| r.next().is_some()).unwrap_or(false),
    }
}

/// Newest `.zip` in Downloads whose name contains the tool's hint.
fn find_download(t: &ToolEntry) -> Option<PathBuf> {
    let dir = downloads_dir()?;
    let hint = t.download_hint.to_ascii_lowercase();
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_string_lossy().to_ascii_lowercase();
            (name.ends_with(".zip") && name.contains(&hint)).then(|| {
                let m = e.metadata().and_then(|m| m.modified()).ok();
                (m, p)
            })
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("dosya okunamadı: {e}"))?;
    Ok(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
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
        let mut w = std::fs::File::create(&out).map_err(|e| format!("yazılamadı ({}): {e}", out.display()))?;
        std::io::copy(&mut file, &mut w).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn check_and_install(t: &ToolEntry, archive: &Path) -> Result<String, String> {
    let len = std::fs::metadata(archive).map_err(|e| e.to_string())?.len();
    if len > MAX_ARCHIVE_BYTES {
        return Err("arşiv çok büyük".into());
    }
    let hash = sha256_file(archive)?;
    if let Some(want) = &t.sha256 {
        if !want.eq_ignore_ascii_case(&hash) {
            return Err(format!("dosya kataloğdakiyle aynı değil (SHA-256 {hash}); kurulmadı"));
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

fn status_of(t: ToolEntry) -> ToolStatus {
    let installed = is_installed(&t);
    ToolStatus {
        install_dir: install_dir(&t).display().to_string(),
        exe_path: exe_of(&t).map(|p| p.display().to_string()),
        pending_download: (!installed && t.route == "manual")
            .then(|| find_download(&t))
            .flatten()
            .map(|p| p.display().to_string()),
        installed,
        entry: t,
    }
}

#[tauri::command]
pub(crate) async fn tools_list() -> Result<Vec<ToolStatus>, String> {
    tauri::async_runtime::spawn_blocking(|| Ok(catalog()?.into_iter().map(status_of).collect()))
        .await
        .map_err(|e| format!("tool task panicked: {e}"))?
}

/// Direct route: download from the catalog URL with the system `curl.exe`,
/// check, unpack. Returns the archive's SHA-256.
#[tauri::command]
pub(crate) async fn tool_install(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || install_direct(&id))
        .await
        .map_err(|e| format!("tool task panicked: {e}"))?
}

pub(crate) fn install_direct(id: &str) -> Result<String, String> {
    {
        let t = entry(id)?;
        let url = t.url.clone().ok_or("bu araç elle indirilir")?;
        if !url_allowed(&url) {
            return Err("izinli olmayan indirme adresi".into());
        }
        let tmp = tools_root().join(format!("{}.download.zip", t.id));
        std::fs::create_dir_all(tools_root()).map_err(|e| e.to_string())?;
        let mut cmd = Command::new("curl.exe");
        cmd.args(["-L", "--fail", "--silent", "--show-error", "--proto", "=https", "--proto-redir", "=https", "--max-time", "600", "-o"])
            .arg(&tmp)
            .arg(&url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::platform::hide_window(&mut cmd);
        let out = cmd.output().map_err(|e| format!("indirme başlatılamadı: {e}"))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("indirilemedi: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let r = check_and_install(&t, &tmp);
        let _ = std::fs::remove_file(&tmp);
        r
    }
}

/// Manual route: install the zip the owner downloaded (must sit in Downloads).
#[tauri::command]
pub(crate) async fn tool_install_from_download(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t = entry(&id)?;
        let zip = find_download(&t).ok_or("İndirilenler klasöründe bu aracın zip dosyası yok")?;
        check_and_install(&t, &zip)
    })
    .await
    .map_err(|e| format!("tool task panicked: {e}"))?
}

#[tauri::command]
pub(crate) fn tool_launch(id: String) -> Result<(), String> {
    let t = entry(&id)?;
    let exe = exe_of(&t).ok_or("araç kurulu değil")?;
    let path = exe.display().to_string();
    validate_launchable_exe(&path)?;
    let mut cmd = Command::new(&exe);
    cmd.args(&t.args).stdin(Stdio::null());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("açılamadı: {e}"))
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
            w.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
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
}
