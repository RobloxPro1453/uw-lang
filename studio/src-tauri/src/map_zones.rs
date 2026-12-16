//! Map Editor 2.0 spatial layers (polygons, circles, patrol routes) persisted
//! in `<workspace>/.uw-studio/map_zones.json` and exported as deterministic,
//! pure-UW modules (`import std.geo`) with zero compiler special-casing.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

const ZONES_REL_PATH: &str = ".uw-studio/map_zones.json";
const MAX_ZONES: usize = 256;
const MAX_POINTS_PER_ZONE: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapZone {
    pub(crate) id: String,
    pub(crate) label: String,
    /// `"polygon"` | `"circle"` | `"route"`
    pub(crate) kind: String,
    pub(crate) color: String,
    /// World coordinates `[x, y]`: vertices for polygon/route, single center `[cx, cy]` for circle.
    pub(crate) points: Vec<[f64; 2]>,
    #[serde(default)]
    pub(crate) radius: f64,
    #[serde(default)]
    pub(crate) looping: bool,
    #[serde(default)]
    pub(crate) notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapZonesDoc {
    #[serde(default = "default_version")]
    pub(crate) version: u32,
    #[serde(default)]
    pub(crate) zones: Vec<MapZone>,
}

fn default_version() -> u32 {
    1
}

impl Default for MapZonesDoc {
    fn default() -> Self {
        Self {
            version: 1,
            zones: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapZonesExportOut {
    pub(crate) path: String,
    pub(crate) zone_count: usize,
    pub(crate) lines: usize,
    pub(crate) code: String,
}

pub(crate) fn is_valid_uw_ident(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

fn validate_doc(doc: &MapZonesDoc) -> Result<(), String> {
    if doc.zones.len() > MAX_ZONES {
        return Err(format!("En fazla {MAX_ZONES} harita bölgesi kaydedilebilir."));
    }
    let mut seen = BTreeSet::new();
    for z in &doc.zones {
        if !is_valid_uw_ident(&z.id) {
            return Err(format!(
                "Geçersiz bölge kimliği '{}': küçük ASCII harf ile başlamalı ve yalnız a-z, 0-9, _ içermelidir.",
                z.id
            ));
        }
        if !seen.insert(z.id.as_str()) {
            return Err(format!("Tekrarlanan bölge kimliği: '{}'.", z.id));
        }
        if z.points.len() > MAX_POINTS_PER_ZONE {
            return Err(format!(
                "'{}' en fazla {MAX_POINTS_PER_ZONE} nokta içerebilir.",
                z.id
            ));
        }
        for [x, y] in &z.points {
            if !x.is_finite() || !y.is_finite() {
                return Err(format!("'{}' geçersiz (NaN/Sonsuz) koordinat içeriyor.", z.id));
            }
        }
        match z.kind.as_str() {
            "polygon" => {
                if z.points.len() < 3 {
                    return Err(format!(
                        "Poligon '{}' en az 3 köşe noktası gerektirir.",
                        z.id
                    ));
                }
            }
            "circle" => {
                if z.points.is_empty() || !z.radius.is_finite() || z.radius <= 0.0 {
                    return Err(format!(
                        "Daire '{}' merkez koordinatı ve 0'dan büyük yarıçap gerektirir.",
                        z.id
                    ));
                }
            }
            "route" => {
                if z.points.len() < 2 {
                    return Err(format!("Rota '{}' en az 2 durak noktası gerektirir.", z.id));
                }
            }
            other => {
                return Err(format!("Bilinmeyen harita katmanı türü: '{other}'."));
            }
        }
    }
    Ok(())
}

fn resolve_safe_rel(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Çalışma alanı klasörü bulunamadı: {}", root.display()));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err("Göreli yol bekleniyor, mutlak yol verilemez.".to_owned());
    }
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(format!("Güvensiz dosya yolu: {rel}")),
        }
    }
    Ok(root.join(p))
}

fn write_atomic_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Klasör oluşturulamadı ({}): {e}", parent.display()))?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&tmp, data).map_err(|e| format!("Geçici dosya yazılamadı: {e}"))?;
    if let Err(e) = fs::rename(&tmp, path) {
        // Windows: rename fails if destination already exists on older FS layers — remove fallback safely.
        if path.exists() {
            let _ = fs::remove_file(path);
            if let Err(e2) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("Dosya taşınamadı ({}): {e2}", path.display()));
            }
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Dosya taşınamadı ({}): {e}", path.display()));
        }
    }
    Ok(())
}

/// Formats a world coordinate rounded to 2 decimal places (`-95`, `-95.5`, `26.25`)
/// cleanly for UW numeric literals.
fn fmt_coord(v: f64) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    let clean = if rounded.abs() < 0.005 { 0.0 } else { rounded };
    let s = format!("{clean:.2}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

/// Loads `.uw-studio/map_zones.json` for `root` (returns an empty v1 document when absent).
pub(crate) fn load_map_zones_inner(root: &Path) -> Result<MapZonesDoc, String> {
    let path = resolve_safe_rel(root, ZONES_REL_PATH)?;
    if !path.is_file() {
        return Ok(MapZonesDoc::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Harita bölgeleri okunamadı ({}): {e}", path.display()))?;
    let doc: MapZonesDoc = serde_json::from_str(&raw)
        .map_err(|e| format!("Harita bölgeleri JSON bozuk ({}): {e}", path.display()))?;
    Ok(doc)
}

/// Validates and atomically writes `.uw-studio/map_zones.json`.
pub(crate) fn save_map_zones_inner(root: &Path, doc: &MapZonesDoc) -> Result<MapZonesDoc, String> {
    validate_doc(doc)?;
    let path = resolve_safe_rel(root, ZONES_REL_PATH)?;
    let normalized = MapZonesDoc {
        version: 1,
        zones: doc.zones.clone(),
    };
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("JSON serileştirme hatası: {e}"))?;
    write_atomic_bytes(&path, format!("{json}\n").as_bytes())?;
    Ok(normalized)
}

/// Generates a deterministic, pure-UW module (`import std.geo`) for all zones and routes.
/// Zero gameplay keywords are emitted; modders compose their own spawn/patrol/event rules on top.
pub(crate) fn generate_uw_zones(doc: &MapZonesDoc) -> Result<String, String> {
    validate_doc(doc)?;
    let mut out = String::new();
    out.push_str("// GENERATED by UW Studio Map Editor 2.0 — pure UW spatial data (import std.geo).\n");
    out.push_str("// Modders compose gameplay logic freely (spawns, patrols, ambushes, triggers)\n");
    out.push_str("// without adding any gameplay keywords to the compiler.\n");

    if doc.zones.is_empty() {
        out.push_str("\n// No zones or routes defined yet.\n");
        return Ok(out);
    }

    out.push_str("\nimport std.geo\n");

    for z in &doc.zones {
        let id = &z.id;
        let upper = id.to_ascii_uppercase();
        out.push('\n');
        let label_clean = z.label.replace(['\r', '\n'], " ");
        let notes_clean = z.notes.replace(['\r', '\n'], " ");
        out.push_str(&format!("// --- {label_clean} ({}) ---\n", z.kind));
        if !notes_clean.trim().is_empty() {
            out.push_str(&format!("// {}\n", notes_clean.trim()));
        }

        match z.kind.as_str() {
            "polygon" => {
                let n = z.points.len();
                let cx = z.points.iter().map(|p| p[0]).sum::<f64>() / (n as f64);
                let cy = z.points.iter().map(|p| p[1]).sum::<f64>() / (n as f64);
                out.push_str(&format!("const {upper}_POINTS = {n}\n"));
                out.push_str(&format!("var _{id}_ready = 0\n"));
                out.push_str(&format!("var _{id}_xs: list[{n}]\n"));
                out.push_str(&format!("var _{id}_ys: list[{n}]\n\n"));
                out.push_str(&format!("fn _ensure_{id}() {{\n"));
                out.push_str(&format!("    if _{id}_ready == 0 {{\n"));
                for (i, [x, y]) in z.points.iter().enumerate() {
                    out.push_str(&format!("        _{id}_xs[{i}] = {}\n", fmt_coord(*x)));
                    out.push_str(&format!("        _{id}_ys[{i}] = {}\n", fmt_coord(*y)));
                }
                out.push_str(&format!("        _{id}_ready = 1\n"));
                out.push_str("    }\n}\n\n");
                out.push_str(&format!(
                    "fn in_{id}(x: number, y: number) -> bool {{\n    _ensure_{id}()\n    return geo.point_in_poly(x, y, _{id}_xs, _{id}_ys, {n})\n}}\n\n"
                ));
                out.push_str(&format!(
                    "fn {id}_center() -> (number, number) {{\n    return ({}, {})\n}}\n",
                    fmt_coord(cx),
                    fmt_coord(cy)
                ));
            }
            "circle" => {
                let [cx, cy] = z.points[0];
                let r = z.radius;
                out.push_str(&format!("const {upper}_X = {}\n", fmt_coord(cx)));
                out.push_str(&format!("const {upper}_Y = {}\n", fmt_coord(cy)));
                out.push_str(&format!("const {upper}_RADIUS = {}\n\n", fmt_coord(r)));
                out.push_str(&format!(
                    "fn in_{id}(x: number, y: number) -> bool {{\n    return geo.in_circle(x, y, {}, {}, {})\n}}\n\n",
                    fmt_coord(cx),
                    fmt_coord(cy),
                    fmt_coord(r)
                ));
                out.push_str(&format!(
                    "fn {id}_center() -> (number, number) {{\n    return ({}, {})\n}}\n",
                    fmt_coord(cx),
                    fmt_coord(cy)
                ));
            }
            "route" => {
                let n = z.points.len();
                let loop_lit = if z.looping { "true" } else { "false" };
                out.push_str(&format!("const {upper}_COUNT = {n}\n"));
                out.push_str(&format!("var _{id}_ready = 0\n"));
                out.push_str(&format!("var _{id}_xs: list[{n}]\n"));
                out.push_str(&format!("var _{id}_ys: list[{n}]\n\n"));
                out.push_str(&format!("fn _ensure_{id}() {{\n"));
                out.push_str(&format!("    if _{id}_ready == 0 {{\n"));
                for (i, [x, y]) in z.points.iter().enumerate() {
                    out.push_str(&format!("        _{id}_xs[{i}] = {}\n", fmt_coord(*x)));
                    out.push_str(&format!("        _{id}_ys[{i}] = {}\n", fmt_coord(*y)));
                }
                out.push_str(&format!("        _{id}_ready = 1\n"));
                out.push_str("    }\n}\n\n");
                out.push_str(&format!(
                    "fn {id}_point(idx: number) -> (number, number) {{\n    _ensure_{id}()\n    let k = idx\n    if k < 0 {{ k = 0 }}\n    if k >= {n} {{ k = {} }}\n    return (_{id}_xs[k], _{id}_ys[k])\n}}\n\n",
                    n - 1
                ));
                out.push_str(&format!(
                    "fn {id}_nearest(x: number, y: number) -> number {{\n    _ensure_{id}()\n    return geo.nearest_waypoint(x, y, _{id}_xs, _{id}_ys, {n})\n}}\n\n"
                ));
                out.push_str(&format!(
                    "fn {id}_next(idx: number) -> number {{\n    return geo.next_waypoint(idx, {n}, {loop_lit})\n}}\n"
                ));
            }
            _ => unreachable!("validated above"),
        }
    }

    Ok(out)
}

/// Validates `doc`, generates the pure UW module, and writes it atomically to `rel_path`
/// inside `root` (defaults to `lib/map_zones.uw` when empty).
pub(crate) fn export_map_zones_uw_inner(
    root: &Path,
    rel_path: Option<&str>,
    doc: &MapZonesDoc,
) -> Result<MapZonesExportOut, String> {
    let rel = rel_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("lib/map_zones.uw");
    if !rel.ends_with(".uw") {
        return Err("Dışa aktarılan dosya `.uw` uzantılı olmalıdır.".to_owned());
    }
    let path = resolve_safe_rel(root, rel)?;
    let code = generate_uw_zones(doc)?;
    // Also persist the JSON blueprint so the editor remembers editable geometry.
    save_map_zones_inner(root, doc)?;
    write_atomic_bytes(&path, code.as_bytes())?;
    Ok(MapZonesExportOut {
        path: path.to_string_lossy().into_owned(),
        zone_count: doc.zones.len(),
        lines: code.lines().count(),
        code,
    })
}

#[tauri::command]
pub(crate) async fn map_zones_load(root: String) -> Result<MapZonesDoc, String> {
    tauri::async_runtime::spawn_blocking(move || load_map_zones_inner(Path::new(&root)))
        .await
        .map_err(|e| format!("Harita bölgeleri görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn map_zones_save(root: String, doc: MapZonesDoc) -> Result<MapZonesDoc, String> {
    tauri::async_runtime::spawn_blocking(move || save_map_zones_inner(Path::new(&root), &doc))
        .await
        .map_err(|e| format!("Harita bölgeleri kayıt görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn map_zones_export_uw(
    root: String,
    rel_path: Option<String>,
    doc: MapZonesDoc,
) -> Result<MapZonesExportOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_map_zones_uw_inner(Path::new(&root), rel_path.as_deref(), &doc)
    })
    .await
    .map_err(|e| format!("Harita bölgeleri dışa aktarım görevi başarısız: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_doc() -> MapZonesDoc {
        MapZonesDoc {
            version: 1,
            zones: vec![
                MapZone {
                    id: "haydut_bolgesi".to_owned(),
                    label: "Suno Haydut Bölgesi".to_owned(),
                    kind: "polygon".to_owned(),
                    color: "#ef4444".to_owned(),
                    points: vec![[-85.0, 22.5], [-68.0, 26.0], [-72.0, 10.0], [-88.0, 12.0]],
                    radius: 0.0,
                    looping: false,
                    notes: "Suno doğusu".to_owned(),
                },
                MapZone {
                    id: "praven_guvenli".to_owned(),
                    label: "Praven Güvenli Çember".to_owned(),
                    kind: "circle".to_owned(),
                    color: "#22c55e".to_owned(),
                    points: vec![[-96.0, 26.4]],
                    radius: 12.5,
                    looping: false,
                    notes: String::new(),
                },
                MapZone {
                    id: "kuzey_devriye".to_owned(),
                    label: "Kuzey Devriye Rotası".to_owned(),
                    kind: "route".to_owned(),
                    color: "#3b82f6".to_owned(),
                    points: vec![[-10.0, 65.0], [15.0, 68.0], [28.0, 52.0]],
                    radius: 0.0,
                    looping: true,
                    notes: "Sargoth - Wercheg - Rivacheg".to_owned(),
                },
            ],
        }
    }

    #[test]
    fn roundtrip_save_load_and_export_parses_with_uw_core() {
        let root = std::env::temp_dir().join(format!("uw-map-zones-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let doc = sample_doc();
        let saved = save_map_zones_inner(&root, &doc).expect("save zones");
        assert_eq!(saved, doc);
        let loaded = load_map_zones_inner(&root).expect("load zones");
        assert_eq!(loaded, doc);

        let exported = export_map_zones_uw_inner(&root, None, &doc).expect("export uw");
        assert_eq!(exported.zone_count, 3);
        assert!(exported.code.contains("import std.geo"));
        assert!(exported.code.contains("fn in_haydut_bolgesi(x: number, y: number) -> bool"));
        assert!(exported.code.contains("fn in_praven_guvenli(x: number, y: number) -> bool"));
        assert!(exported.code.contains("fn kuzey_devriye_point(idx: number) -> (number, number)"));
        assert!(exported.code.contains("fn kuzey_devriye_next(idx: number) -> number"));

        // Crucial compiler contract: the generated `.uw` module must parse cleanly with uw_core!
        let parsed = uw_core::parse("map_zones", "lib/map_zones.uw", &exported.code)
            .unwrap_or_else(|errs| panic!("exported map_zones.uw failed uw_core::parse: {errs:?}"));
        assert!(!parsed.items.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_invalid_ident_and_path_traversal() {
        let root = std::env::temp_dir().join(format!("uw-map-zones-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let bad_id = MapZonesDoc {
            version: 1,
            zones: vec![MapZone {
                id: "Haydut Bölgesi".to_owned(),
                label: "bad".to_owned(),
                kind: "circle".to_owned(),
                color: "#fff".to_owned(),
                points: vec![[0.0, 0.0]],
                radius: 5.0,
                looping: false,
                notes: String::new(),
            }],
        };
        assert!(save_map_zones_inner(&root, &bad_id).is_err());
        assert!(export_map_zones_uw_inner(&root, Some("../escape.uw"), &sample_doc()).is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
