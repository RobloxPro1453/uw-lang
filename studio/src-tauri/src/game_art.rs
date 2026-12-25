//! Real game artwork for the Studio UI, read at run time from the owner's own
//! Warband install. Nothing is copied into the repository or the release: the
//! pictures are decoded in memory and shown only while Studio runs.
//!
//! Legal gate: art is served only when the install looks like a genuine Steam
//! copy (the folder sits in `steamapps/common`, `steam_api.dll` is present and
//! Steam's `appmanifest_48700.acf` exists in the library). Any other install
//! (cracked, loose copy, no game) gets no art, and the UI falls back to plain
//! colour. Studio never draws or generates substitute art.

use crate::image_dds::decode_dds_bytes;
use image::{imageops::FilterType, DynamicImage, ImageFormat};
use serde::Serialize;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_ART_BYTES: u64 = 24 * 1024 * 1024;

#[derive(Serialize, Clone)]
pub(crate) struct GameArtStatus {
    pub available: bool,
    /// `steam`, `not_steam` or `no_game`.
    pub reason: String,
}

/// The install counts as a Steam copy only when all three Steam markers exist.
pub(crate) fn is_steam_install(root: &Path) -> bool {
    let lower = root.to_string_lossy().to_ascii_lowercase().replace('/', "\\");
    if !lower.contains("\\steamapps\\common\\") {
        return false;
    }
    if !root.join("steam_api.dll").is_file() {
        return false;
    }
    // <library>/steamapps/common/<game> -> <library>/steamapps/appmanifest_48700.acf
    root.parent()
        .and_then(Path::parent)
        .map(|steamapps| steamapps.join("appmanifest_48700.acf").is_file())
        .unwrap_or(false)
}

fn steam_root(workspace: &str) -> Result<PathBuf, GameArtStatus> {
    let Some(root) = detect_game_root(Path::new(workspace)) else {
        return Err(GameArtStatus { available: false, reason: "no_game".into() });
    };
    if !is_steam_install(&root) {
        return Err(GameArtStatus { available: false, reason: "not_steam".into() });
    }
    Ok(root)
}

/// Only plain texture names (`pic_town1`), never a path.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn cache() -> &'static Mutex<HashMap<String, String>> {
    static C: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn game_art_impl(root: &Path, name: &str, max: u32) -> Result<String, String> {
    if !valid_name(name) {
        return Err("geçersiz görsel adı".into());
    }
    let key = format!("{}|{name}|{max}", root.display());
    if let Some(hit) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return Ok(hit);
    }
    let path = root.join("Textures").join(format!("{name}.dds"));
    let meta = std::fs::metadata(&path).map_err(|_| format!("oyunda yok: {name}"))?;
    if meta.len() > MAX_ART_BYTES {
        return Err("görsel çok büyük".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("okunamadı: {e}"))?;
    let mut img = DynamicImage::ImageRgba8(decode_dds_bytes(&bytes, 0)?);
    let max = max.clamp(64, 2048);
    if img.width() > max || img.height() > max {
        img = img.resize(max, max, FilterType::Triangle);
    }
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img.to_rgb8())
        .write_to(&mut out, ImageFormat::Jpeg)
        .map_err(|e| format!("görsel kodlanamadı: {e}"))?;
    let url = format!("data:image/jpeg;base64,{}", crate::platform::base64_encode(out.get_ref()));
    if let Ok(mut c) = cache().lock() {
        c.insert(key, url.clone());
    }
    Ok(url)
}

#[tauri::command]
pub(crate) async fn game_art_status(workspace: String) -> Result<GameArtStatus, String> {
    tauri::async_runtime::spawn_blocking(move || match steam_root(&workspace) {
        Ok(_) => GameArtStatus { available: true, reason: "steam".into() },
        Err(s) => s,
    })
    .await
    .map_err(|e| format!("game art task panicked: {e}"))
}

/// One game picture as a JPEG data URL, longest side at most `max` pixels.
#[tauri::command]
pub(crate) async fn game_art(workspace: String, name: String, max: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = steam_root(&workspace).map_err(|s| s.reason)?;
        game_art_impl(&root, &name, max.unwrap_or(1024))
    })
    .await
    .map_err(|e| format!("game art task panicked: {e}"))?
}

fn steam_library_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        let Ok(text) = std::fs::read_to_string(vdf) else {
            continue;
        };
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                let parts: Vec<&str> = rest.split('"').collect();
                if parts.len() >= 2 {
                    let lib = parts[1].replace("\\\\", "\\");
                    roots.push(
                        PathBuf::from(lib)
                            .join("steamapps")
                            .join("common")
                            .join("MountBlade Warband"),
                    );
                }
            }
        }
    }
    roots
}

/// Locate the Warband install: nearest ancestor that contains `CommonRes` (the
/// workspace is often `Modules/<mod>`), then `UW_WARBAND_DIR` / `UW_GAME_DIR`,
/// then the standard Steam/GOG locations. Only returned when `CommonRes`
/// actually exists.
pub(crate) fn detect_game_root(workspace: &Path) -> Option<PathBuf> {
    let mut cur: Option<&Path> = Some(workspace);
    while let Some(dir) = cur {
        if dir.join("CommonRes").is_dir() {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for var in ["UW_WARBAND_DIR", "UW_GAME_DIR"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.trim();
            if !v.is_empty() {
                candidates.push(PathBuf::from(v));
            }
        }
    }
    candidates.extend([
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"D:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"E:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"F:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files (x86)\Mount&Blade Warband"),
        PathBuf::from(r"C:\Program Files\Mount&Blade Warband"),
        PathBuf::from(r"C:\GOG Games\Mount & Blade Warband"),
    ]);
    candidates.extend(steam_library_roots());
    candidates.into_iter().find(|c| c.join("CommonRes").is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain_texture_ids() {
        assert!(valid_name("pic_town1"));
        assert!(!valid_name("../secret"));
        assert!(!valid_name("C:\\x"));
        assert!(!valid_name("Pic"));
        assert!(!valid_name(""));
    }

    #[test]
    fn steam_gate_needs_all_markers() {
        let tmp = std::env::temp_dir().join(format!("uw_art_{}", std::process::id()));
        let game = tmp.join("steamapps").join("common").join("MountBlade Warband");
        std::fs::create_dir_all(&game).unwrap();
        assert!(!is_steam_install(&game), "no dll, no manifest");
        std::fs::write(game.join("steam_api.dll"), b"x").unwrap();
        assert!(!is_steam_install(&game), "no manifest");
        std::fs::write(tmp.join("steamapps").join("appmanifest_48700.acf"), b"x").unwrap();
        assert!(is_steam_install(&game));
        let loose = tmp.join("Games").join("Warband");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::write(loose.join("steam_api.dll"), b"x").unwrap();
        assert!(!is_steam_install(&loose), "outside steamapps");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod real_install {
    /// Manual check on a machine with the game: writes three real pictures to
    /// `UW_ART_OUT` (never into the repo). `cargo test real_art -- --ignored`.
    #[test]
    #[ignore]
    fn real_art() {
        let root = std::path::PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband");
        assert!(super::is_steam_install(&root), "not a Steam copy");
        let out = std::path::PathBuf::from(std::env::var("UW_ART_OUT").expect("UW_ART_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        for name in ["main_menu_nord", "pic_mb_warrior_1", "pic_town1"] {
            let url = super::game_art_impl(&root, name, 512).expect(name);
            let bytes = crate::image_dds::png_bytes_from_data_url(&url).expect("b64");
            std::fs::write(out.join(format!("{name}.jpg")), bytes).unwrap();
        }
    }
}
