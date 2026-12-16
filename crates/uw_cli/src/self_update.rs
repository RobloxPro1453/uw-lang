//! Unified UW ecosystem launcher, version reporter, and self-updater.
//!
//! Three install modes are handled cleanly without stepping on each other:
//! 1. **Dev build** (`.../target/debug/` or `.../target/release/`): never overwrites itself
//!    from GitHub so local testing always runs the freshly compiled workspace binary.
//! 2. **Installed PATH binary (Release channel)**: automatically checks GitHub Releases
//!    (`RobloxPro1453/uw-lang/releases/latest`, throttled to once per 15 min, 2s timeout,
//!    offline-safe) on interactive commands (`uw check`, `uw build`, `uw decompile`, ...).
//!    When a newer tag `vX.Y.Z` is published, downloads the release archive/exe, atomically
//!    swaps `uw.exe` (and sibling `uw-studio.exe` if present), and re-runs the command.
//! 3. **Local checkout PATH copy** (when `UW_DEV_SELF_UPDATE=1` or cargo-installed beside an
//!    active checkout without a release marker): can keep itself in sync with local source.
//!
//! `UW_NO_SELF_UPDATE=1` or `UW_NO_AUTO_UPDATE=1` disables background checks completely.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The workspace this binary was built from (if built from a local checkout).
const WORKSPACE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
pub const GITHUB_REPO: &str = "RobloxPro1453/uw-lang";
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/RobloxPro1453/uw-lang/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/RobloxPro1453/uw-lang/releases";
const CHECK_THROTTLE_SECS: u64 = 15 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallChannel {
    /// Compiled inside `target/(debug|release)` during local development.
    DevTarget,
    /// Installed on PATH (e.g. `%LOCALAPPDATA%\UW\bin`) — auto-updates from GitHub Releases.
    Release,
    /// Cargo-installed from a live local checkout (syncs with local repo when newer).
    LocalCheckout,
}

impl InstallChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            InstallChannel::DevTarget => "dev",
            InstallChannel::Release => "release",
            InstallChannel::LocalCheckout => "local-checkout",
        }
    }

    pub fn label_tr(self) -> &'static str {
        match self {
            InstallChannel::DevTarget => "geliştirme (yerel target derlemesi)",
            InstallChannel::Release => "kurulu (GitHub Releases otomatik güncel)",
            InstallChannel::LocalCheckout => "yerel geliştirici kopyası",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub html_url: String,
    pub published_at: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
}

/// Detect which channel `exe` belongs to.
pub fn detect_channel(exe: &Path) -> InstallChannel {
    let norm = exe.to_string_lossy().replace('\\', "/");
    if norm.split('/').any(|part| part == "target") {
        return InstallChannel::DevTarget;
    }
    if std::env::var("UW_UPDATE_SOURCE").ok().as_deref() == Some("github") {
        return InstallChannel::Release;
    }
    let norm_lower = norm.to_ascii_lowercase();
    let in_uw_bin = norm_lower.contains("/uw/bin/")
        || exe.parent().is_some_and(|dir| {
            dir.join("uw-studio.exe").is_file() || dir.join("python27").is_dir()
        });
    if in_uw_bin {
        return InstallChannel::Release;
    }
    let root = PathBuf::from(WORKSPACE);
    if root.join("Cargo.toml").is_file() && root.join("crates").join("uw_cli").is_dir() {
        return InstallChannel::LocalCheckout;
    }
    InstallChannel::Release
}

/// Parse `v0.2.1` or `0.2.1-beta` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// True when `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Returns `Some(exit code)` when the command already ran with a freshly updated `uw`;
/// `None` to continue executing normally with this binary.
pub fn ensure_current(args: &[String]) -> Option<ExitCode> {
    if std::env::var_os("UW_NO_SELF_UPDATE").is_some()
        || std::env::var_os("UW_NO_AUTO_UPDATE").is_some()
    {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let _ = std::fs::remove_file(old_path(&exe));
    let _ = std::fs::remove_file(old_studio_path(&exe));

    // Never interfere with JSON output, LSP stdio, help/version, or explicit update.
    if args.iter().any(|a| a == "--json") {
        return None;
    }
    match args.first().map(String::as_str) {
        None
        | Some("--help" | "-h" | "help" | "--version" | "-V" | "version" | "update" | "lsp") => {
            return None;
        }
        _ => {}
    }

    match detect_channel(&exe) {
        InstallChannel::DevTarget => None,
        InstallChannel::Release => maybe_auto_update_from_github(&exe, args),
        InstallChannel::LocalCheckout => maybe_rebuild_local_checkout(&exe, args),
    }
}

fn maybe_auto_update_from_github(exe: &Path, args: &[String]) -> Option<ExitCode> {
    if !should_check_now() {
        return None;
    }
    let release = match fetch_latest_release(2) {
        Ok(r) => {
            record_check_timestamp(&r.tag);
            r
        }
        Err(_) => {
            record_check_timestamp("");
            return None;
        }
    };
    let current = env!("CARGO_PKG_VERSION");
    if !is_newer_version(current, &release.tag) {
        return None;
    }
    eprintln!(
        "uw: yeni sürüm bulundu ({} → {}), güncelleniyor…",
        current, release.tag
    );
    match download_and_install_release(exe, &release) {
        Ok(()) => {
            eprintln!("uw: {} sürümüne güncellendi; komut çalıştırılıyor…", release.tag);
            let status = Command::new(exe)
                .args(args)
                .env("UW_NO_SELF_UPDATE", "1")
                .status();
            Some(match status {
                Ok(code) => ExitCode::from(code.code().unwrap_or(1).clamp(0, 255) as u8),
                Err(err) => {
                    eprintln!("uw: yeni sürüm başlatılamadı: {err}");
                    ExitCode::FAILURE
                }
            })
        }
        Err(err) => {
            eprintln!("uw: otomatik güncelleme atlandı ({err}); mevcut sürümle devam ediliyor.");
            None
        }
    }
}

fn maybe_rebuild_local_checkout(exe: &Path, args: &[String]) -> Option<ExitCode> {
    let root = PathBuf::from(WORKSPACE);
    if !root.join("Cargo.toml").is_file() || !root.join("crates").join("uw_cli").is_dir() {
        return None;
    }
    let newest = newest_source(&root)?;
    if newest <= built_from(exe) {
        return None;
    }
    if newest <= failed_from(exe) {
        return None;
    }
    eprintln!("uw: yerel derleyici kaynağı daha yeni; güncelleniyor (cargo install)…");
    let staging = root.join("target").join("uw-self-update");
    let status = Command::new("cargo")
        .arg("install")
        .arg("--path")
        .arg(root.join("crates").join("uw_cli"))
        .arg("--root")
        .arg(&staging)
        .args(["--locked", "--quiet", "--force"])
        .status();
    let fresh = staging.join("bin").join(exe.file_name().unwrap_or_default());
    let built = matches!(&status, Ok(code) if code.success()) && fresh.is_file();
    if !built || !swap_in(exe, &fresh) {
        write_failed_stamp(exe, newest);
        eprintln!("uw: yerel güncelleme başarısız; mevcut sürümle devam ediliyor.");
        return None;
    }
    let _ = std::fs::remove_file(failed_stamp_path(exe));
    write_stamp(exe, newest);
    eprintln!("uw: güncellendi; yeni sürümle devam ediliyor…");
    let status = Command::new(exe).args(args).env("UW_NO_SELF_UPDATE", "1").status();
    Some(match status {
        Ok(code) => ExitCode::from(code.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(err) => {
            eprintln!("uw: yeni sürüm başlatılamadı: {err}");
            ExitCode::FAILURE
        }
    })
}

/// `uw update [--check] [--force] [--json]`
pub fn cmd_update(args: &[String]) -> ExitCode {
    let check_only = args.iter().any(|a| a == "--check");
    let force = args.iter().any(|a| a == "--force");
    let json = args.iter().any(|a| a == "--json");
    let current = env!("CARGO_PKG_VERSION");
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => return crate::fail(&format!("ikili dosya yolu okunamadı: {e}")),
    };
    let channel = detect_channel(&exe);

    let release = match fetch_latest_release(8) {
        Ok(r) => {
            record_check_timestamp(&r.tag);
            r
        }
        Err(err) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "current": current,
                        "channel": channel.as_str(),
                        "ok": false,
                        "error": err,
                    })
                );
                return ExitCode::FAILURE;
            }
            eprintln!("Güncelleme denetimi başarısız: {err}");
            eprintln!("Yayın sayfası: {GITHUB_RELEASES_URL}");
            return ExitCode::FAILURE;
        }
    };

    let newer = is_newer_version(current, &release.tag);
    if check_only {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "current": current,
                    "latest": release.tag,
                    "updateAvailable": newer,
                    "url": release.html_url,
                    "publishedAt": release.published_at,
                    "asset": release.asset_name,
                    "channel": channel.as_str(),
                })
            );
        } else if newer {
            println!("Yeni sürüm hazır: v{current} → {}", release.tag);
            println!("Güncellemek için: uw update");
            println!("Notlar: {}", release.html_url);
        } else {
            println!("UW zaten en güncel sürümde (v{current}, GitHub: {}).", release.tag);
        }
        return ExitCode::SUCCESS;
    }

    if channel == InstallChannel::DevTarget && !force {
        let msg = "Geliştirme derlemesi (target/) üzerinde çalışıyorsun; üzerine yazmak için --force ekle veya kurulu PATH sürümünden çalıştır.";
        if json {
            println!("{}", serde_json::json!({"ok": false, "error": msg}));
        } else {
            println!("{msg}");
        }
        return ExitCode::SUCCESS;
    }

    if !newer && !force {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "updated": false,
                    "current": current,
                    "latest": release.tag,
                })
            );
        } else {
            println!("UW zaten en güncel sürümde (v{current}).");
        }
        return ExitCode::SUCCESS;
    }

    if !json {
        println!("İndiriliyor: {} ({})…", release.tag, release.asset_name.as_deref().unwrap_or("paket"));
    }
    match download_and_install_release(&exe, &release) {
        Ok(()) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": true,
                        "updated": true,
                        "from": current,
                        "to": release.tag,
                        "exe": exe.display().to_string(),
                    })
                );
            } else {
                println!("✓ UW {} sürümüne güncellendi ({}).", release.tag, exe.display());
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "error": err}));
            } else {
                eprintln!("✖ Güncelleme kurulamadı: {err}");
            }
            ExitCode::FAILURE
        }
    }
}

/// `uw version [--json]`
pub fn cmd_version(args: &[String]) -> ExitCode {
    let json = args.iter().any(|a| a == "--json");
    let current = env!("CARGO_PKG_VERSION");
    let exe = std::env::current_exe().ok();
    let channel = exe
        .as_deref()
        .map(detect_channel)
        .unwrap_or(InstallChannel::Release);
    let studio = find_studio_exe(exe.as_deref());

    if json {
        println!(
            "{}",
            serde_json::json!({
                "version": current,
                "channel": channel.as_str(),
                "exe": exe.as_ref().map(|p| p.display().to_string()),
                "studio": studio.as_ref().map(|p| p.display().to_string()),
                "repo": format!("https://github.com/{GITHUB_REPO}"),
            })
        );
        return ExitCode::SUCCESS;
    }

    println!("UW CLI      v{current}");
    println!("Kanal       {}", channel.label_tr());
    if let Some(p) = &exe {
        println!("İkili       {}", p.display());
    }
    match &studio {
        Some(p) => println!("UW Studio   {}", p.display()),
        None => println!("UW Studio   bulunamadı (kurulum için: uw update)"),
    }
    println!("Depo        https://github.com/{GITHUB_REPO}");
    ExitCode::SUCCESS
}

/// `uw studio [folder]` — launches the UW Studio desktop GUI right from the terminal.
pub fn cmd_studio(args: &[String]) -> ExitCode {
    let exe = std::env::current_exe().ok();
    let Some(studio) = find_studio_exe(exe.as_deref()) else {
        eprintln!("error: uw-studio.exe bulunamadı.");
        eprintln!("  Geliştirme için: studio/ klasöründe `npx tauri build --no-bundle` çalıştırın");
        eprintln!("  veya en son sürümü kurmak için: `uw update`");
        return ExitCode::FAILURE;
    };
    let mut cmd = Command::new(&studio);
    if let Some(folder) = args.first() {
        let abs = std::fs::canonicalize(folder).unwrap_or_else(|_| PathBuf::from(folder));
        cmd.arg(abs);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match cmd.spawn() {
        Ok(_) => {
            println!("UW Studio başlatılıyor ({})…", studio.display());
            ExitCode::SUCCESS
        }
        Err(err) => crate::fail(&format!("UW Studio başlatılamadı ({}): {err}", studio.display())),
    }
}

/// Locate `uw-studio.exe` sibling first, then dev workspace, then `%LOCALAPPDATA%\UW\bin`.
pub fn find_studio_exe(current_uw: Option<&Path>) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "uw-studio.exe"
    } else {
        "uw-studio"
    };
    if let Some(uw) = current_uw {
        if let Some(dir) = uw.parent() {
            let sibling = dir.join(bin_name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    let root = PathBuf::from(WORKSPACE);
    for rel in [
        "studio/src-tauri/target/release",
        "studio/src-tauri/target/debug",
    ] {
        let cand = root.join(rel).join(bin_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Some(local) = uw_data_dir() {
        let installed = local.join("bin").join(bin_name);
        if installed.is_file() {
            return Some(installed);
        }
    }
    None
}

pub fn uw_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("UW"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local").join("share").join("uw"))
    }
}

fn cache_file_path() -> Option<PathBuf> {
    uw_data_dir().map(|d| d.join("update-check.json"))
}

fn should_check_now() -> bool {
    let Some(path) = cache_file_path() else {
        return true;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return true;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return true;
    };
    let last = val.get("checkedAt").and_then(|v| v.as_u64()).unwrap_or(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    now.saturating_sub(last) >= CHECK_THROTTLE_SECS
}

fn record_check_timestamp(latest_tag: &str) {
    let Some(path) = cache_file_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let body = serde_json::json!({
        "checkedAt": now,
        "latestTag": latest_tag,
    });
    let _ = std::fs::write(&path, body.to_string());
}

fn curl_exe() -> &'static str {
    if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    }
}

pub fn fetch_latest_release(timeout_secs: u64) -> Result<ReleaseInfo, String> {
    let out = Command::new(curl_exe())
        .args([
            "-fsSL",
            "--max-time",
            &timeout_secs.to_string(),
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: uw-cli",
            GITHUB_LATEST_RELEASE_API,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("curl çalıştırılamadı: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("404") {
            return Err("Henüz yayınlanmış bir GitHub sürümü yok".to_owned());
        }
        return Err(format!("GitHub API yanıt vermedi: {}", err.trim()));
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("GitHub yanıtı okunamadı: {e}"))?;
    parse_release_json(&val)
}

pub fn parse_release_json(val: &serde_json::Value) -> Result<ReleaseInfo, String> {
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GitHub yanıtında tag_name yok".to_owned())?
        .to_owned();
    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(GITHUB_RELEASES_URL)
        .to_owned();
    let published_at = val
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let (asset_name, asset_url) = pick_release_asset(val);
    Ok(ReleaseInfo {
        tag,
        html_url,
        published_at,
        asset_name,
        asset_url,
    })
}

/// Prefer the Windows binary `.zip` bundle (`uw-vX.Y.Z-windows-x64.zip`, carrying both
/// `uw.exe` and `uw-studio.exe`), never examples/compiled archives or GUI setup installers.
pub fn pick_release_asset(val: &serde_json::Value) -> (Option<String>, Option<String>) {
    let Some(assets) = val.get("assets").and_then(|v| v.as_array()) else {
        return (None, None);
    };
    let mut best: Option<(u8, String, String)> = None;
    for asset in assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()) else { continue };
        let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) else { continue };
        let lower = name.to_ascii_lowercase();
        if lower.contains("example")
            || lower.contains("compiled")
            || lower.contains("setup")
            || lower.contains("installer")
            || lower.contains("source")
            || lower.ends_with(".vsix")
            || lower.ends_with(".msi")
            || lower.ends_with(".txt")
        {
            continue;
        }
        let rank = if lower.ends_with(".zip") && lower.contains("win") {
            4
        } else if lower.ends_with(".zip") && lower.contains("uw") {
            3
        } else if lower == "uw.exe" {
            2
        } else {
            0
        };
        if rank > 0 && best.as_ref().is_none_or(|(r, _, _)| rank > *r) {
            best = Some((rank, name.to_owned(), url.to_owned()));
        }
    }
    match best {
        Some((_, n, u)) => (Some(n), Some(u)),
        None => (None, None),
    }
}

fn download_and_install_release(exe: &Path, release: &ReleaseInfo) -> Result<(), String> {
    let url = release
        .asset_url
        .as_deref()
        .ok_or_else(|| format!("{} sürümünde indirilebilir Windows paketi yok", release.tag))?;
    let asset_name = release.asset_name.as_deref().unwrap_or("uw-release.bin");
    let stage = std::env::temp_dir().join(format!(
        "uw_update_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("geçici klasör oluşturulamadı: {e}"))?;
    let downloaded = stage.join(asset_name);

    let status = Command::new(curl_exe())
        .args([
            "-fsSL",
            "--max-time",
            "120",
            "-H",
            "User-Agent: uw-cli",
            "-o",
            &downloaded.to_string_lossy(),
            url,
        ])
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("indirme başlatılamadı: {e}"))?;
    if !status.success() || !downloaded.is_file() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err("paket indirilemedi".to_owned());
    }

    let res = if asset_name.to_ascii_lowercase().ends_with(".zip") {
        install_from_zip(exe, &downloaded, &stage)
    } else {
        if swap_in(exe, &downloaded) {
            Ok(())
        } else {
            Err("uw.exe değiştirilemedi".to_owned())
        }
    };
    let _ = std::fs::remove_dir_all(&stage);
    res
}

fn install_from_zip(exe: &Path, zip_path: &Path, stage: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("zip açılamadı: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("geçersiz zip: {e}"))?;
    let mut found_uw: Option<PathBuf> = None;
    let mut found_studio: Option<PathBuf> = None;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("zip girdisi: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let name = Path::new(entry.name())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name == "uw.exe" || name == "uw-studio.exe" {
            let dest = stage.join(&name);
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| format!("zip okuma: {e}"))?;
            std::fs::write(&dest, &buf).map_err(|e| format!("dosya yazma: {e}"))?;
            if name == "uw.exe" {
                found_uw = Some(dest);
            } else {
                found_studio = Some(dest);
            }
        }
    }

    let Some(fresh_uw) = found_uw else {
        return Err("arşiv içinde uw.exe bulunamadı".to_owned());
    };
    if !swap_in(exe, &fresh_uw) {
        return Err("uw.exe güncellenemedi (izin veya kilit hatası)".to_owned());
    }
    if let Some(fresh_studio) = found_studio {
        if let Some(parent) = exe.parent() {
            let studio_target = parent.join("uw-studio.exe");
            let _ = swap_in_named(&studio_target, &fresh_studio, &old_studio_path(exe));
        }
    }
    Ok(())
}

/// Puts `fresh` where `exe` is: the running exe moves aside (Windows allows renaming a running exe, not
/// overwriting it), the new one is copied in, and on any failure the old one goes back. True when the new one is
/// in place.
fn swap_in(exe: &Path, fresh: &Path) -> bool {
    swap_in_named(exe, fresh, &old_path(exe))
}

fn swap_in_named(target: &Path, fresh: &Path, old: &Path) -> bool {
    let _ = std::fs::remove_file(old);
    let existed = target.exists();
    if existed && std::fs::rename(target, old).is_err() {
        return false;
    }
    if std::fs::copy(fresh, target).is_ok() && target.is_file() {
        return true;
    }
    let _ = std::fs::remove_file(target);
    if existed {
        let _ = std::fs::rename(old, target);
    }
    false
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.old.exe")
}

fn old_studio_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw-studio.old.exe")
}

fn stamp_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.source-stamp")
}

fn failed_stamp_path(exe: &Path) -> PathBuf {
    exe.with_file_name("uw.failed-stamp")
}

fn read_stamp(path: &Path) -> SystemTime {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u128>().ok())
        .map(|nanos| UNIX_EPOCH + Duration::from_nanos(nanos.min(u64::MAX as u128) as u64))
        .unwrap_or(UNIX_EPOCH)
}

fn built_from(exe: &Path) -> SystemTime {
    let stamp = read_stamp(&stamp_path(exe));
    let mtime = std::fs::metadata(exe).and_then(|meta| meta.modified()).unwrap_or(UNIX_EPOCH);
    stamp.max(mtime)
}

fn failed_from(exe: &Path) -> SystemTime {
    read_stamp(&failed_stamp_path(exe))
}

fn write_stamp_file(path: &Path, newest: SystemTime) {
    if let Ok(since) = newest.duration_since(UNIX_EPOCH) {
        let _ = std::fs::write(path, since.as_nanos().to_string());
    }
}

fn write_stamp(exe: &Path, newest: SystemTime) {
    write_stamp_file(&stamp_path(exe), newest);
}

fn write_failed_stamp(exe: &Path, newest: SystemTime) {
    write_stamp_file(&failed_stamp_path(exe), newest);
}

/// The newest modification time among the files that go into `uw`: `Cargo.toml`/`Cargo.lock`, every `.rs`, `.uw` (the
/// standard library) and `Cargo.toml` under `crates/`, and everything under `kit-meta/` (compiled in with `include_str!`).
pub fn newest_source(root: &Path) -> Option<SystemTime> {
    let mut newest = None;
    for file in ["Cargo.toml", "Cargo.lock"] {
        bump(&mut newest, &root.join(file));
    }
    walk(&root.join("crates"), &mut newest, &|path| {
        path.extension().is_some_and(|ext| ext == "rs" || ext == "uw") || path.file_name().is_some_and(|name| name == "Cargo.toml")
    });
    walk(&root.join("kit-meta"), &mut newest, &|_| true);
    newest
}

fn walk(dir: &Path, newest: &mut Option<SystemTime>, keep: &dyn Fn(&Path) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target" || name == "tests") {
                continue;
            }
            walk(&path, newest, keep);
        } else if keep(&path) {
            bump(newest, &path);
        }
    }
}

fn bump(newest: &mut Option<SystemTime>, path: &Path) {
    if let Ok(time) = std::fs::metadata(path).and_then(|meta| meta.modified()) {
        if newest.is_none_or(|current| time > current) {
            *newest = Some(time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison_handles_tags() {
        assert_eq!(parse_semver("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("0.3.1-rc1"), Some((0, 3, 1)));
        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.2.0", "v0.3.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn pick_release_asset_prefers_windows_zip_over_bare_exe() {
        let payload = serde_json::json!({
            "tag_name": "v0.3.0",
            "assets": [
                {"name": "uw.exe", "browser_download_url": "https://example/uw.exe"},
                {"name": "uw-windows-x64.zip", "browser_download_url": "https://example/uw-windows-x64.zip"}
            ]
        });
        let (name, url) = pick_release_asset(&payload);
        assert_eq!(name.as_deref(), Some("uw-windows-x64.zip"));
        assert_eq!(url.as_deref(), Some("https://example/uw-windows-x64.zip"));

        let v03_release = serde_json::json!({
            "assets": [
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example/SHA256SUMS.txt"},
                {"name": "uw-lang-vscode.vsix", "browser_download_url": "https://example/uw-lang-vscode.vsix"},
                {"name": "uw-v0.3.1-examples-compiled.zip", "browser_download_url": "https://example/uw-v0.3.1-examples-compiled.zip"},
                {"name": "uw-v0.3.1-setup.exe", "browser_download_url": "https://example/uw-v0.3.1-setup.exe"},
                {"name": "uw-v0.3.1-windows-x64.zip", "browser_download_url": "https://example/uw-v0.3.1-windows-x64.zip"}
            ]
        });
        let (picked_name, picked_url) = pick_release_asset(&v03_release);
        assert_eq!(picked_name.as_deref(), Some("uw-v0.3.1-windows-x64.zip"));
        assert_eq!(picked_url.as_deref(), Some("https://example/uw-v0.3.1-windows-x64.zip"));
    }

    #[test]
    fn detect_channel_recognizes_dev_target_vs_installed_bin() {
        assert_eq!(
            detect_channel(Path::new(r"C:\repo\target\release\uw.exe")),
            InstallChannel::DevTarget
        );
        assert_eq!(
            detect_channel(Path::new(r"C:\Users\u\AppData\Local\UW\bin\uw.exe")),
            InstallChannel::Release
        );
    }

    #[test]
    fn newest_source_sees_rust_and_kit_meta_but_not_docs_or_tests() {
        let root = std::env::temp_dir().join(format!("uw_self_update_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["crates/a/src", "crates/a/tests", "kit-meta/easy"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let old = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let new = UNIX_EPOCH + Duration::from_secs(2_000_000);
        let newer = UNIX_EPOCH + Duration::from_secs(3_000_000);
        let set = |path: &str, time: SystemTime| {
            let path = root.join(path);
            std::fs::write(&path, "x").unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        };
        set("Cargo.toml", old);
        set("crates/a/src/lib.rs", new);
        set("crates/a/README.md", newer);
        set("crates/a/tests/t.rs", newer);
        assert_eq!(newest_source(&root), Some(new));
        set("kit-meta/easy/ops.json", newer);
        assert_eq!(newest_source(&root), Some(newer));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn failed_stamp_skips_same_source_until_source_changes() {
        let dir = std::env::temp_dir().join(format!("uw_self_update_fail_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("uw.exe");
        std::fs::write(&exe, "bin").unwrap();
        let broken = UNIX_EPOCH + Duration::from_secs(2_000_000);
        let fixed = UNIX_EPOCH + Duration::from_secs(3_000_000);
        assert!(broken > failed_from(&exe));
        write_failed_stamp(&exe, broken);
        assert!(broken <= failed_from(&exe), "same source timestamp is skipped");
        assert!(fixed > failed_from(&exe), "a newer source edit triggers a retry");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
