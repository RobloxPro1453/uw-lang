//! Warband `map.txt` parser and topographic rasterizer for the Map Editor.
//!
//! Reads the open mod's `map.txt` if present, otherwise falls back to the local
//! Mount & Blade: Warband `Modules/Native/map.txt` installation. Rasterizes all
//! terrain triangles into a hillshaded biome PNG with coastline contours so the
//! frontend Canvas can pan/zoom at 60 FPS with millimeter-exact world bounds.

use base64::Engine as _;
use image::{ImageEncoder, RgbaImage};
use std::path::{Path, PathBuf};

use crate::dto::{MapTerrainMeshOut, MapTerrainOut};

/// Locate a Warband `map.txt`, preferring the active workspace (for custom
/// campaign maps like Light&Darkness or total conversions) before falling
/// back to a local Native installation.
pub(crate) fn find_map_txt(root: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = root {
        let candidates = [
            dir.join("map.txt"),
            dir.join("build").join("map.txt"),
            dir.join("Modules").join("Native").join("map.txt"),
        ];
        for c in candidates {
            if c.is_file() {
                return Some(c);
            }
        }
        // If workspace sits inside a Warband Modules/<ModName> tree, check sibling Native.
        if let Some(parent) = dir.parent() {
            let sibling_native = parent.join("Native").join("map.txt");
            if sibling_native.is_file() {
                return Some(sibling_native);
            }
        }
    }

    // Standard Windows Steam / GOG / standalone Warband paths.
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"D:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"E:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"F:\SteamLibrary\steamapps\common\MountBlade Warband"),
        PathBuf::from(r"C:\Program Files (x86)\Mount&Blade Warband"),
        PathBuf::from(r"C:\Program Files\Mount&Blade Warband"),
        PathBuf::from(r"C:\GOG Games\Mount & Blade Warband"),
    ];

    // Also inspect Steam libraryfolders.vdf for custom Steam library drives.
    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        if let Ok(text) = std::fs::read_to_string(vdf) {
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
    }

    for install in roots {
        let p = install.join("Modules").join("Native").join("map.txt");
        if p.is_file() {
            return Some(p);
        }
    }

    None
}

fn is_water(t: u8) -> bool {
    matches!(t, 0 | 7 | 8 | 15)
}

fn is_sea(t: u8) -> bool {
    matches!(t, 0 | 15)
}

/// Restrained cartographic biome colors for dark and light Studio themes.
fn biome_rgb(terrain: u8, dark: bool) -> [f32; 3] {
    if dark {
        match terrain {
            0 => [18.0, 29.0, 42.0],   // rt_water (coastal sea)
            15 => [13.0, 21.0, 32.0],  // rt_deep_water
            8 => [26.0, 52.0, 76.0],   // rt_river
            7 => [102.0, 86.0, 68.0],  // rt_bridge
            3 => [42.0, 54.0, 40.0],   // rt_plain
            11 => [31.0, 44.0, 33.0],  // rt_forest
            2 => [56.0, 53.0, 38.0],   // rt_steppe
            10 => [44.0, 45.0, 33.0],  // rt_steppe_forest
            4 => [70.0, 77.0, 86.0],   // rt_snow
            12 => [53.0, 61.0, 70.0],  // rt_snow_forest
            5 => [74.0, 62.0, 43.0],   // rt_desert
            13 => [60.0, 52.0, 37.0],  // rt_desert_forest
            1 => [64.0, 64.0, 70.0],   // rt_mountain
            9 => [46.0, 51.0, 49.0],   // rt_mountain_forest
            _ => [42.0, 48.0, 44.0],
        }
    } else {
        match terrain {
            0 => [176.0, 200.0, 222.0],
            15 => [154.0, 182.0, 208.0],
            8 => [124.0, 168.0, 204.0],
            7 => [148.0, 126.0, 102.0],
            3 => [204.0, 216.0, 184.0],
            11 => [174.0, 194.0, 156.0],
            2 => [216.0, 208.0, 168.0],
            10 => [190.0, 192.0, 150.0],
            4 => [232.0, 237.0, 242.0],
            12 => [206.0, 216.0, 224.0],
            5 => [230.0, 212.0, 174.0],
            13 => [210.0, 194.0, 156.0],
            1 => [172.0, 168.0, 162.0],
            9 => [150.0, 160.0, 148.0],
            _ => [200.0, 206.0, 192.0],
        }
    }
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

pub(crate) fn render_map_txt(path: &Path, dark: bool) -> Result<MapTerrainOut, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Harita dosyası okunamadı ({}): {e}", path.display()))?;
    let mut lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());

    let vertex_count: usize = lines
        .next()
        .ok_or_else(|| "map.txt boş".to_string())?
        .parse()
        .map_err(|_| "map.txt vertex sayısı okunamadı".to_string())?;
    if vertex_count == 0 || vertex_count > 500_000 {
        return Err(format!("Geçersiz map.txt vertex sayısı: {vertex_count}"));
    }

    let mut verts: Vec<[f32; 3]> = Vec::with_capacity(vertex_count);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for _ in 0..vertex_count {
        let line = lines
            .next()
            .ok_or_else(|| "map.txt vertex listesi eksik".to_string())?;
        let mut it = line.split_whitespace();
        let x: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let y: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let z: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        if x < min_x {
            min_x = x;
        }
        if x > max_x {
            max_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if y > max_y {
            max_y = y;
        }
        verts.push([x, y, z]);
    }

    let face_count: usize = lines
        .next()
        .ok_or_else(|| "map.txt yüz sayısı eksik".to_string())?
        .parse()
        .map_err(|_| "map.txt yüz sayısı okunamadı".to_string())?;
    if face_count == 0 || face_count > 1_000_000 {
        return Err(format!("Geçersiz map.txt yüz sayısı: {face_count}"));
    }

    let world_w = (max_x - min_x).max(1.0);
    let world_h = (max_y - min_y).max(1.0);
    let img_w: u32 = 1400;
    let img_h: u32 = ((world_h / world_w) * img_w as f32).round().clamp(400.0, 1400.0) as u32;
    let w_f = (img_w - 1) as f32;
    let h_f = (img_h - 1) as f32;

    let mut img = RgbaImage::from_pixel(
        img_w,
        img_h,
        if dark {
            image::Rgba([13, 21, 32, 255])
        } else {
            image::Rgba([154, 182, 208, 255])
        },
    );
    // Keep per-pixel terrain ID for crisp coastline detection after rasterization.
    let mut terrain_buf: Vec<u8> = vec![15; (img_w * img_h) as usize];

    // Normalized northwest directional light for topographic hillshading.
    let lx = -0.55f32;
    let ly = 0.55f32;
    let lz = 0.63f32;

    let mut parsed_faces = 0usize;
    for _ in 0..face_count {
        let Some(line) = lines.next() else {
            break;
        };
        let mut it = line.split_whitespace();
        let t_raw: u32 = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let terrain = (t_raw & 0x0F) as u8;
        let _unused = it.next();
        let n_verts: usize = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if n_verts < 3 {
            continue;
        }
        let i0: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        let i1: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        let i2: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        parsed_faces += 1;

        let v0 = verts[i0];
        let v1 = verts[i1];
        let v2 = verts[i2];

        // Compute triangle hillshade from 3D surface normal (with gentle elevation tint).
        let shade = if is_water(terrain) {
            1.0f32
        } else {
            let ux = v1[0] - v0[0];
            let uy = v1[1] - v0[1];
            let uz = (v1[2] - v0[2]) * 1.45;
            let vx = v2[0] - v0[0];
            let vy = v2[1] - v0[1];
            let vz = (v2[2] - v0[2]) * 1.45;
            let mut nx = uy * vz - uz * vy;
            let mut ny = uz * vx - ux * vz;
            let mut nz = ux * vy - uy * vx;
            if nz < 0.0 {
                nx = -nx;
                ny = -ny;
                nz = -nz;
            }
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
            let dot = ((nx * lx + ny * ly + nz * lz) / len).clamp(0.0, 1.0);
            let avg_z = ((v0[2] + v1[2] + v2[2]) / 3.0).clamp(0.0, 16.0);
            let elev_boost = 1.0 + (avg_z / 16.0) * 0.22;
            (0.68 + dot * 0.52) * elev_boost
        };

        let base = biome_rgb(terrain, dark);
        let r = (base[0] * shade).clamp(0.0, 255.0) as u8;
        let g = (base[1] * shade).clamp(0.0, 255.0) as u8;
        let b = (base[2] * shade).clamp(0.0, 255.0) as u8;
        let px_col = image::Rgba([r, g, b, 255]);

        let sx0 = ((v0[0] - min_x) / world_w) * w_f;
        let sy0 = ((max_y - v0[1]) / world_h) * h_f;
        let sx1 = ((v1[0] - min_x) / world_w) * w_f;
        let sy1 = ((max_y - v1[1]) / world_h) * h_f;
        let sx2 = ((v2[0] - min_x) / world_w) * w_f;
        let sy2 = ((max_y - v2[1]) / world_h) * h_f;

        let min_px = sx0.min(sx1).min(sx2).floor().max(0.0) as u32;
        let max_px = sx0.max(sx1).max(sx2).ceil().min(w_f) as u32;
        let min_py = sy0.min(sy1).min(sy2).floor().max(0.0) as u32;
        let max_py = sy0.max(sy1).max(sy2).ceil().min(h_f) as u32;

        let area = edge_fn(sx0, sy0, sx1, sy1, sx2, sy2);
        if area.abs() < 1e-4 {
            continue;
        }
        let sign = if area > 0.0 { 1.0 } else { -1.0 };

        for py in min_py..=max_py {
            let cy = py as f32 + 0.5;
            for px in min_px..=max_px {
                let cx = px as f32 + 0.5;
                let w0 = edge_fn(sx1, sy1, sx2, sy2, cx, cy) * sign;
                if w0 < -0.001 {
                    continue;
                }
                let w1 = edge_fn(sx2, sy2, sx0, sy0, cx, cy) * sign;
                if w1 < -0.001 {
                    continue;
                }
                let w2 = edge_fn(sx0, sy0, sx1, sy1, cx, cy) * sign;
                if w2 < -0.001 {
                    continue;
                }
                img.put_pixel(px, py, px_col);
                terrain_buf[(py * img_w + px) as usize] = terrain;
            }
        }
    }

    // Crisp 1px coastline highlight where land meets sea.
    let coast = if dark {
        image::Rgba([62, 94, 122, 255])
    } else {
        image::Rgba([92, 126, 154, 255])
    };
    for y in 1..(img_h - 1) {
        for x in 1..(img_w - 1) {
            let idx = (y * img_w + x) as usize;
            let t = terrain_buf[idx];
            if !is_sea(t) {
                let touches_sea = is_sea(terrain_buf[idx - 1])
                    || is_sea(terrain_buf[idx + 1])
                    || is_sea(terrain_buf[idx - img_w as usize])
                    || is_sea(terrain_buf[idx + img_w as usize]);
                if touches_sea {
                    img.put_pixel(x, y, coast);
                }
            }
        }
    }

    let mut png_bytes: Vec<u8> = Vec::with_capacity(256 * 1024);
    image::codecs::png::PngEncoder::new(&mut png_bytes)
        .write_image(&img, img_w, img_h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("Harita PNG üretilemedi: {e}"))?;

    let data_url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png_bytes)
    );

    Ok(MapTerrainOut {
        data_url,
        min_x: min_x as f64,
        max_x: max_x as f64,
        min_y: min_y as f64,
        max_y: max_y as f64,
        width: img_w,
        height: img_h,
        vertices: vertex_count,
        faces: parsed_faces,
        source_path: path.display().to_string(),
    })
}

/// Builds a Three.js-ready 3D terrain mesh directly from Warband's `map.txt`:
/// flat-shaded biome-colored triangles with directional mountain hillshading +
/// a `64x64` elevation heightfield for draping 3D settlement pins and spatial zones.
pub(crate) fn render_map_txt_mesh(path: &Path, dark: bool) -> Result<MapTerrainMeshOut, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Harita dosyası okunamadı ({}): {e}", path.display()))?;
    let mut lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());

    let vertex_count: usize = lines
        .next()
        .ok_or_else(|| "map.txt boş".to_string())?
        .parse()
        .map_err(|_| "map.txt vertex sayısı okunamadı".to_string())?;
    if vertex_count == 0 || vertex_count > 500_000 {
        return Err(format!("Geçersiz map.txt vertex sayısı: {vertex_count}"));
    }

    let mut verts: Vec<[f32; 3]> = Vec::with_capacity(vertex_count);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;

    for _ in 0..vertex_count {
        let line = lines
            .next()
            .ok_or_else(|| "map.txt vertex listesi eksik".to_string())?;
        let mut it = line.split_whitespace();
        let x: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let y: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let z: f32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        if x < min_x { min_x = x; }
        if x > max_x { max_x = x; }
        if y < min_y { min_y = y; }
        if y > max_y { max_y = y; }
        if z < min_z { min_z = z; }
        if z > max_z { max_z = z; }
        verts.push([x, y, z]);
    }

    let face_count: usize = lines
        .next()
        .ok_or_else(|| "map.txt yüz sayısı eksik".to_string())?
        .parse()
        .map_err(|_| "map.txt yüz sayısı okunamadı".to_string())?;
    if face_count == 0 || face_count > 1_000_000 {
        return Err(format!("Geçersiz map.txt yüz sayısı: {face_count}"));
    }

    const GRID: usize = 64;
    let mut grid_sum = vec![0.0f32; GRID * GRID];
    let mut grid_cnt = vec![0u32; GRID * GRID];
    let world_w = (max_x - min_x).max(1.0);
    let world_h = (max_y - min_y).max(1.0);
    for v in &verts {
        let gx = (((v[0] - min_x) / world_w) * (GRID - 1) as f32)
            .round()
            .clamp(0.0, (GRID - 1) as f32) as usize;
        let gy = (((v[1] - min_y) / world_h) * (GRID - 1) as f32)
            .round()
            .clamp(0.0, (GRID - 1) as f32) as usize;
        let idx = gy * GRID + gx;
        grid_sum[idx] += v[2];
        grid_cnt[idx] += 1;
    }
    let height_grid: Vec<f32> = grid_sum
        .into_iter()
        .zip(grid_cnt)
        .map(|(s, c)| if c > 0 { s / (c as f32) } else { 0.0 })
        .collect();

    let lx = -0.55f32;
    let ly = 0.55f32;
    let lz = 0.63f32;

    let mut pos_bytes: Vec<u8> = Vec::with_capacity(face_count.min(100_000) * 3 * 12);
    let mut col_bytes: Vec<u8> = Vec::with_capacity(face_count.min(100_000) * 3 * 3);
    let mut parsed_faces = 0usize;

    for _ in 0..face_count {
        let Some(line) = lines.next() else {
            break;
        };
        let mut it = line.split_whitespace();
        let t_raw: u32 = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let terrain = (t_raw & 0x0F) as u8;
        let _unused = it.next();
        let n_verts: usize = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if n_verts < 3 {
            continue;
        }
        let i0: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        let i1: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        let i2: usize = match it.next().and_then(|s| s.parse().ok()) {
            Some(v) if v < verts.len() => v,
            _ => continue,
        };
        parsed_faces += 1;

        let v0 = verts[i0];
        let v1 = verts[i1];
        let v2 = verts[i2];

        let shade = if is_water(terrain) {
            1.0f32
        } else {
            let ux = v1[0] - v0[0];
            let uy = v1[1] - v0[1];
            let uz = (v1[2] - v0[2]) * 1.45;
            let vx = v2[0] - v0[0];
            let vy = v2[1] - v0[1];
            let vz = (v2[2] - v0[2]) * 1.45;
            let mut nx = uy * vz - uz * vy;
            let mut ny = uz * vx - ux * vz;
            let mut nz = ux * vy - uy * vx;
            if nz < 0.0 {
                nx = -nx;
                ny = -ny;
                nz = -nz;
            }
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
            let dot = ((nx * lx + ny * ly + nz * lz) / len).clamp(0.0, 1.0);
            let avg_z = ((v0[2] + v1[2] + v2[2]) / 3.0).clamp(0.0, 16.0);
            let elev_boost = 1.0 + (avg_z / 16.0) * 0.25;
            (0.68 + dot * 0.55) * elev_boost
        };

        let base = biome_rgb(terrain, dark);
        let r = (base[0] * shade).clamp(0.0, 255.0) as u8;
        let g = (base[1] * shade).clamp(0.0, 255.0) as u8;
        let b = (base[2] * shade).clamp(0.0, 255.0) as u8;

        // Water vertices sit cleanly at z = 0; land uses real elevation.
        for v in [v0, v1, v2] {
            let z = if is_water(terrain) { 0.0 } else { v[2] };
            pos_bytes.extend_from_slice(&v[0].to_le_bytes());
            pos_bytes.extend_from_slice(&v[1].to_le_bytes());
            pos_bytes.extend_from_slice(&z.to_le_bytes());
            col_bytes.push(r);
            col_bytes.push(g);
            col_bytes.push(b);
        }
    }

    Ok(MapTerrainMeshOut {
        positions: base64::engine::general_purpose::STANDARD.encode(&pos_bytes),
        colors: base64::engine::general_purpose::STANDARD.encode(&col_bytes),
        face_count: parsed_faces,
        vertex_count,
        min_x: min_x as f64,
        max_x: max_x as f64,
        min_y: min_y as f64,
        max_y: max_y as f64,
        min_z: min_z as f64,
        max_z: max_z as f64,
        grid_size: GRID,
        height_grid,
        source_path: path.display().to_string(),
    })
}

#[tauri::command]
pub(crate) async fn read_map_terrain_mesh(
    root: Option<String>,
    dark: bool,
) -> Result<Option<MapTerrainMeshOut>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root_path = root.as_deref().map(Path::new);
        let Some(map_path) = find_map_txt(root_path) else {
            return Ok(None);
        };
        render_map_txt_mesh(&map_path, dark).map(Some)
    })
    .await
    .map_err(|e| format!("3B harita görev hatası: {e}"))?
}

#[tauri::command]
pub(crate) async fn read_map_terrain(
    root: Option<String>,
    dark: bool,
) -> Result<Option<MapTerrainOut>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root_path = root.as_deref().map(Path::new);
        let Some(map_path) = find_map_txt(root_path) else {
            return Ok(None);
        };
        render_map_txt(&map_path, dark).map(Some)
    })
    .await
    .map_err(|e| format!("Harita görev hatası: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_synthetic_map_txt_to_png() {
        let tmp = std::env::temp_dir().join("uw_test_map_terrain.txt");
        let content = "\
4
-100.0 -80.0 0.0
100.0 -80.0 0.0
100.0 80.0 4.0
-100.0 80.0 2.0
2
0 0 3 0 1 2
3 0 3 0 2 3
";
        std::fs::write(&tmp, content).expect("write synthetic map.txt");
        let out = render_map_txt(&tmp, true).expect("render map.txt");
        let _ = std::fs::remove_file(&tmp);
        assert!(out.data_url.starts_with("data:image/png;base64,"));
        assert_eq!(out.vertices, 4);
        assert_eq!(out.faces, 2);
        assert!((out.min_x - (-100.0)).abs() < 1e-3);
        assert!((out.max_x - 100.0).abs() < 1e-3);
        assert!((out.min_y - (-80.0)).abs() < 1e-3);
        assert!((out.max_y - 80.0).abs() < 1e-3);
    }

    #[test]
    fn renders_synthetic_map_txt_to_3d_mesh_and_heightgrid() {
        let tmp = std::env::temp_dir().join("uw_test_map_terrain_3d.txt");
        let content = "\
4
-100.0 -80.0 0.0
100.0 -80.0 0.0
100.0 80.0 6.0
-100.0 80.0 3.0
2
0 0 3 0 1 2
3 0 3 0 2 3
";
        std::fs::write(&tmp, content).expect("write synthetic map.txt");
        let mesh = render_map_txt_mesh(&tmp, true).expect("render 3d mesh");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(mesh.face_count, 2);
        assert_eq!(mesh.vertex_count, 4);
        assert_eq!(mesh.grid_size, 64);
        assert_eq!(mesh.height_grid.len(), 64 * 64);
        let pos_raw = base64::engine::general_purpose::STANDARD
            .decode(&mesh.positions)
            .expect("decode positions");
        let col_raw = base64::engine::general_purpose::STANDARD
            .decode(&mesh.colors)
            .expect("decode colors");
        // 2 faces * 3 vertices * 3 f32 (12 bytes) = 72 bytes
        assert_eq!(pos_raw.len(), 2 * 3 * 12);
        // 2 faces * 3 vertices * 3 u8 = 18 bytes
        assert_eq!(col_raw.len(), 2 * 3 * 3);
        assert!((mesh.max_z - 6.0).abs() < 1e-3);
    }
}
