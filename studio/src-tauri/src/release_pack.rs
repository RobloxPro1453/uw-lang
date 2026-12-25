//! Deterministic Warband mod release packaging & preflight checker (Faz 5).
//!
//! Produces a clean, reproducible `<ModName>/...` `.zip` archive plus a
//! `uw-pack.json` SHA-256 manifest while strictly excluding tooling dirs
//! (`.git`, `target`, `node_modules`, `.uw-studio`, `.evrim`, `__pycache__`),
//! symlinks, and any `Module_system 1.171` kit files.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::commands::run_check_inner;
use crate::platform::{
    ensure_write_allowed, path_is_in_kit, sha256_hex_of_file, write_file_atomically,
};
use crate::tool_sync::sync_brf_assets_inner;

const EXCLUDE_DIRS: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    ".uw-studio",
    ".evrim",
    "target",
    "node_modules",
    "__pycache__",
    "Module_system 1.171",
];

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleaseCheckItem {
    pub(crate) id: String,
    pub(crate) label: String,
    /// `"pass"` | `"warn"` | `"fail"`
    pub(crate) status: String,
    pub(crate) detail: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleasePreflight {
    pub(crate) ready: bool,
    pub(crate) mod_name: String,
    pub(crate) checks: Vec<ReleaseCheckItem>,
    pub(crate) included_file_count: usize,
    pub(crate) total_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleasePackManifest {
    pub(crate) format: String,
    pub(crate) mod_name: String,
    pub(crate) version: String,
    pub(crate) studio_version: String,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) files: BTreeMap<String, String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleasePackResult {
    pub(crate) zip_path: String,
    pub(crate) manifest_path: String,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) zip_sha256: String,
}

fn collect_packageable_files(root: &Path) -> Result<Vec<(String, PathBuf, u64)>, String> {
    let mut out = Vec::new();
    fn walk(
        root: &Path,
        dir: &Path,
        depth: usize,
        out: &mut Vec<(String, PathBuf, u64)>,
    ) -> Result<(), String> {
        if depth > 12 {
            return Ok(());
        }
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("klasör okunamadı ({}): {e}", dir.display()))?
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        for p in entries {
            let meta = std::fs::symlink_metadata(&p)
                .map_err(|e| format!("dosya bilgisi alınamadı ({}): {e}", p.display()))?;
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path_is_in_kit(&p.to_string_lossy()) {
                continue;
            }
            if meta.is_dir() {
                if name.starts_with('.') || EXCLUDE_DIRS.iter().any(|x| x.eq_ignore_ascii_case(&name))
                {
                    continue;
                }
                walk(root, &p, depth + 1, out)?;
            } else if meta.is_file() {
                if name.starts_with('.') || name.ends_with(".tmp") || name.ends_with(".uw-bak") {
                    continue;
                }
                let rel = p
                    .strip_prefix(root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, p, meta.len()));
            }
        }
        Ok(())
    }
    walk(root, root, 0, &mut out)?;
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

pub(crate) fn release_preflight_inner(
    workspace: &Path,
    run_compiler_check: bool,
) -> Result<ReleasePreflight, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    let mod_name = workspace
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "uw-mod".into());

    let mut checks = Vec::new();
    let has_entry = workspace.join("uw.toml").is_file() || workspace.join("main.uw").is_file();
    checks.push(ReleaseCheckItem {
        id: "entry".into(),
        label: "Proje yapısı (uw.toml / main.uw)".into(),
        status: if has_entry { "pass" } else { "warn" }.into(),
        detail: if has_entry {
            "UW proje dosyaları bulundu.".into()
        } else {
            "uw.toml veya main.uw yok (derlenmiş klasör olarak paketlenebilir).".into()
        },
    });

    let has_module_ini = workspace.join("module.ini").is_file();
    checks.push(ReleaseCheckItem {
        id: "module_ini".into(),
        label: "module.ini dosyası".into(),
        status: if has_module_ini { "pass" } else { "warn" }.into(),
        detail: if has_module_ini {
            "module.ini mevcut.".into()
        } else {
            "module.ini kök klasörde yok (oyun kurulumu için önce Derle çalıştırılabilir).".into()
        },
    });

    if run_compiler_check && has_entry {
        match run_check_inner(workspace.display().to_string()) {
            Ok(diags) => {
                let errs = diags
                    .iter()
                    .filter(|d| d.severity.eq_ignore_ascii_case("error"))
                    .count();
                let warns = diags.len().saturating_sub(errs);
                checks.push(ReleaseCheckItem {
                    id: "uw_check".into(),
                    label: "Derleyici denetimi (uw check)".into(),
                    status: if errs > 0 {
                        "fail"
                    } else if warns > 0 {
                        "warn"
                    } else {
                        "pass"
                    }
                    .into(),
                    detail: if errs == 0 && warns == 0 {
                        "0 hata, 0 uyarı.".into()
                    } else {
                        format!("{errs} hata, {warns} uyarı.")
                    },
                });
            }
            Err(e) => {
                checks.push(ReleaseCheckItem {
                    id: "uw_check".into(),
                    label: "Derleyici denetimi (uw check)".into(),
                    status: "warn".into(),
                    detail: format!("uw check çalıştırılamadı: {e}"),
                });
            }
        }
    }

    if let Ok(brf) = sync_brf_assets_inner(workspace, false) {
        if !brf.brf_files.is_empty() {
            let missing_ini = brf.missing_module_ini_entries.len();
            let missing_tex = brf.missing_textures.len();
            checks.push(ReleaseCheckItem {
                id: "brf_assets".into(),
                label: "BRF ve doku bütünlüğü".into(),
                status: if missing_ini > 0 || missing_tex > 0 {
                    "warn"
                } else {
                    "pass"
                }
                .into(),
                detail: if missing_ini == 0 && missing_tex == 0 {
                    format!("{} .brf dosyası eksiksiz bağlı.", brf.brf_files.len())
                } else {
                    format!(
                        "{missing_ini} eksik module.ini girişi, {missing_tex} eksik .dds doku referansı."
                    )
                },
            });
        }
    }

    let files = collect_packageable_files(workspace)?;
    let total_bytes: u64 = files.iter().map(|(_, _, sz)| *sz).sum();
    let ready = !checks.iter().any(|c| c.status == "fail") && !files.is_empty();

    Ok(ReleasePreflight {
        ready,
        mod_name,
        checks,
        included_file_count: files.len(),
        total_bytes,
    })
}

pub(crate) fn export_release_zip_inner(
    workspace: &Path,
    out_zip: &Path,
    mod_version: &str,
) -> Result<ReleasePackResult, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    ensure_write_allowed(&out_zip.to_string_lossy())?;

    let mod_name = workspace
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "uw-mod".into());

    let files = collect_packageable_files(workspace)?;
    if files.is_empty() {
        return Err("Paketlenecek dosya bulunamadı.".into());
    }

    let mut manifest_files: BTreeMap<String, String> = BTreeMap::new();
    let mut total_bytes: u64 = 0;

    for (rel, abs, sz) in &files {
        let sha = sha256_hex_of_file(abs)?;
        manifest_files.insert(rel.clone(), sha);
        total_bytes = total_bytes.saturating_add(*sz);
    }

    let manifest = ReleasePackManifest {
        format: "uw-pack/1".into(),
        mod_name: mod_name.clone(),
        version: mod_version.trim().to_string(),
        studio_version: env!("CARGO_PKG_VERSION").into(),
        file_count: files.len(),
        total_bytes,
        files: manifest_files,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;

    // Fixed DOS timestamp (2025-01-01 00:00:00) ensures byte-for-byte deterministic ZIPs.
    let fixed_time = zip::DateTime::from_date_and_time(2025, 1, 1, 0, 0, 0)
        .unwrap_or_default();
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(fixed_time);

    if let Some(parent) = out_zip.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("hedef klasör oluşturulamadı: {e}"))?;
        }
    }

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        for (rel, abs, _) in &files {
            let entry_name = format!("{mod_name}/{rel}");
            zip.start_file(&entry_name, opts)
                .map_err(|e| format!("zip girişi açılamadı ({entry_name}): {e}"))?;
            let bytes = std::fs::read(abs)
                .map_err(|e| format!("dosya okunamadı ({}): {e}", abs.display()))?;
            zip.write_all(&bytes)
                .map_err(|e| format!("zip yazma hatası ({entry_name}): {e}"))?;
        }
        let manifest_entry = format!("{mod_name}/uw-pack.json");
        zip.start_file(&manifest_entry, opts)
            .map_err(|e| format!("manifest girişi açılamadı: {e}"))?;
        zip.write_all(manifest_json.as_bytes())
            .map_err(|e| format!("manifest yazılamadı: {e}"))?;
        zip.finish().map_err(|e| format!("zip kapatılamadı: {e}"))?;
    }

    let zip_bytes = buf.into_inner();
    write_file_atomically(out_zip, &zip_bytes)?;
    let zip_sha256 = sha256_hex_of_file(out_zip)?;

    let manifest_path = out_zip.with_file_name(format!(
        "{}.uw-pack.json",
        out_zip
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| mod_name.clone())
    ));
    write_file_atomically(&manifest_path, manifest_json.as_bytes())?;

    Ok(ReleasePackResult {
        zip_path: out_zip.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        file_count: files.len(),
        total_bytes,
        zip_sha256,
    })
}

#[tauri::command]
pub(crate) async fn release_preflight(workspace: String) -> Result<ReleasePreflight, String> {
    tauri::async_runtime::spawn_blocking(move || {
        release_preflight_inner(Path::new(&workspace), true)
    })
    .await
    .map_err(|e| format!("preflight task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn export_release_zip(
    workspace: String,
    out_zip: String,
    mod_version: Option<String>,
) -> Result<ReleasePackResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_release_zip_inner(
            Path::new(&workspace),
            Path::new(&out_zip),
            mod_version.as_deref().unwrap_or("0.1.0"),
        )
    })
    .await
    .map_err(|e| format!("release pack task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_and_deterministic_release_zip_exclude_hidden_and_kit() {
        let dir = std::env::temp_dir().join(format!("uw_release_pack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ws = dir.join("MerchantMod");
        std::fs::create_dir_all(ws.join("features")).unwrap();
        std::fs::create_dir_all(ws.join(".uw-studio").join("backups")).unwrap();
        std::fs::create_dir_all(ws.join("Module_system 1.171")).unwrap();
        std::fs::write(ws.join("uw.toml"), "name = \"MerchantMod\"\n").unwrap();
        std::fs::write(ws.join("main.uw"), "// main\n").unwrap();
        std::fs::write(ws.join("module.ini"), "module_name = MerchantMod\n").unwrap();
        std::fs::write(ws.join("features").join("trade.uw"), "// trade\n").unwrap();
        std::fs::write(ws.join(".uw-studio").join("backups").join("old.bak"), "secret").unwrap();
        std::fs::write(ws.join("Module_system 1.171").join("module_troops.py"), "kit").unwrap();

        let pre = release_preflight_inner(&ws, false).expect("preflight");
        assert!(pre.ready);
        assert_eq!(pre.mod_name, "MerchantMod");
        assert_eq!(pre.included_file_count, 4);

        let zip1 = dir.join("out1.zip");
        let zip2 = dir.join("out2.zip");
        let r1 = export_release_zip_inner(&ws, &zip1, "1.0.0").expect("pack1");
        let r2 = export_release_zip_inner(&ws, &zip2, "1.0.0").expect("pack2");
        assert_eq!(r1.zip_sha256, r2.zip_sha256, "release zip must be deterministic");
        assert!(Path::new(&r1.manifest_path).is_file());

        let archive = zip::ZipArchive::new(std::fs::File::open(&zip1).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.name_for_index(i).unwrap().to_string())
            .collect();
        assert!(names.contains(&"MerchantMod/main.uw".to_string()));
        assert!(names.contains(&"MerchantMod/uw-pack.json".to_string()));
        assert!(!names.iter().any(|n| n.contains(".uw-studio")));
        assert!(!names.iter().any(|n| n.contains("Module_system")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
