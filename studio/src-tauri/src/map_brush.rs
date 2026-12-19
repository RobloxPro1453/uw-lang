//! Terrain brush, paint and flood-fill algorithms over a strict `map.txt`
//! document (S16). Pure computations: the document/session layer applies the
//! returned changes token-by-token so undo can restore the original bytes.

use std::collections::{HashMap, VecDeque};

use serde::Deserialize;

use super::map_io::{is_kit_terrain_code, MapTextDoc};

/// Water family used by the legacy viewer (`map_terrain.rs`): water, bridge,
/// river and the non-kit deep-water code.
pub(crate) const WATER_TERRAIN_CODES: [u32; 4] = [0, 7, 8, 15];
/// World units of height change per full-strength unit dab (calibrated for the
/// calibration-free step described in the design; not an engine claim).
pub(crate) const HEIGHT_STEP: f32 = 1.5;
const GRID_CELL: f32 = 8.0;

pub(crate) fn is_water_code(code: u32) -> bool {
    let base = code & 0x0F;
    WATER_TERRAIN_CODES.contains(&base)
}

pub(crate) fn is_forest_code(code: u32) -> bool {
    matches!(code & 0x0F, 9 | 10 | 11 | 12 | 13)
}

/// Precomputed XY grid, vertex adjacency, water mask and edge->face map.
/// XY coordinates never change, so this is built once per opened document.
pub(crate) struct MapTopology {
    grid: HashMap<(i32, i32), Vec<u32>>,
    pub(crate) adjacency: Vec<Vec<u32>>,
    pub(crate) water_vertex: Vec<bool>,
    pub(crate) edge_faces: HashMap<(u32, u32), Vec<u32>>,
    pub(crate) overfull_edges: usize,
}

fn cell_of(v: f32) -> i32 {
    (v / GRID_CELL).floor() as i32
}

impl MapTopology {
    pub(crate) fn build(doc: &MapTextDoc) -> Self {
        let verts = doc.vertices();
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, v) in verts.iter().enumerate() {
            let key = (cell_of(v[0] as f32), cell_of(v[1] as f32));
            grid.entry(key).or_default().push(i as u32);
        }
        let mut adjacency: Vec<Vec<u32>> = vec![Vec::new(); verts.len()];
        let mut water_vertex = vec![false; verts.len()];
        let mut edge_faces: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (fi, face) in doc.faces().iter().enumerate() {
            let n = face.indices.len();
            for i in 0..n {
                let a = face.indices[i];
                let b = face.indices[(i + 1) % n];
                let key = if a <= b { (a, b) } else { (b, a) };
                edge_faces.entry(key).or_default().push(fi as u32);
            }
            for i in 0..n {
                for j in (i + 1)..n {
                    let a = face.indices[i] as usize;
                    let b = face.indices[j] as usize;
                    if a != b {
                        adjacency[a].push(b as u32);
                        adjacency[b].push(a as u32);
                    }
                }
            }
            if is_water_code(face.terrain_raw) {
                for &idx in &face.indices {
                    if let Some(slot) = water_vertex.get_mut(idx as usize) {
                        *slot = true;
                    }
                }
            }
        }
        for list in adjacency.iter_mut() {
            list.sort_unstable();
            list.dedup();
        }
        let overfull_edges = edge_faces.values().filter(|faces| faces.len() > 2).count();
        Self {
            grid,
            adjacency,
            water_vertex,
            edge_faces,
            overfull_edges,
        }
    }

    /// Vertex indices whose XY lies within `radius` of `(x, y)`.
    pub(crate) fn vertices_in_radius(&self, verts: &[[f64; 3]], x: f32, y: f32, radius: f32) -> Vec<u32> {
        let r2 = radius * radius;
        let (cx0, cx1) = (cell_of(x - radius), cell_of(x + radius));
        let (cy0, cy1) = (cell_of(y - radius), cell_of(y + radius));
        let mut out = Vec::new();
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                if let Some(bucket) = self.grid.get(&(cx, cy)) {
                    for &i in bucket {
                        let v = &verts[i as usize];
                        let dx = v[0] as f32 - x;
                        let dy = v[1] as f32 - y;
                        if dx * dx + dy * dy < r2 {
                            out.push(i);
                        }
                    }
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LevelCapReq {
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) value: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrushRequest {
    pub(crate) tool: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) radius: f32,
    pub(crate) strength: f32,
    #[serde(default)]
    pub(crate) flatten_target: Option<f32>,
    #[serde(default)]
    pub(crate) level_cap: Option<LevelCapReq>,
    #[serde(default)]
    pub(crate) water_scope: Option<String>,
    #[serde(default)]
    pub(crate) static_water: Option<bool>,
    #[serde(default)]
    pub(crate) label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintRequest {
    #[serde(default)]
    pub(crate) x: Option<f32>,
    #[serde(default)]
    pub(crate) y: Option<f32>,
    #[serde(default)]
    pub(crate) radius: Option<f32>,
    pub(crate) terrain: u32,
    #[serde(default)]
    pub(crate) single: Option<bool>,
    #[serde(default)]
    pub(crate) water_scope: Option<String>,
    #[serde(default)]
    pub(crate) static_water: Option<bool>,
    #[serde(default)]
    pub(crate) label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FillRequest {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) terrain: u32,
    #[serde(default)]
    pub(crate) dry_run: bool,
    #[serde(default)]
    pub(crate) water_scope: Option<String>,
    #[serde(default)]
    pub(crate) static_water: Option<bool>,
    #[serde(default)]
    pub(crate) label: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct BrushComputation {
    pub(crate) changes: Vec<(u32, f32)>,
    pub(crate) locked: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FaceComputation {
    pub(crate) changes: Vec<(u32, u32)>,
    pub(crate) locked: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FillComputation {
    pub(crate) affected: Vec<u32>,
    pub(crate) changes: Vec<(u32, u32)>,
    pub(crate) locked: bool,
}

pub(crate) fn scope_locked(scope: &str, static_water: bool) -> bool {
    static_water && scope == "water"
}

fn vertex_allowed(water: bool, scope: &str, static_water: bool) -> bool {
    if static_water && water {
        return false;
    }
    match scope {
        "water" => water,
        "both" => true,
        _ => !water,
    }
}

fn face_allowed(water: bool, scope: &str, static_water: bool) -> bool {
    if static_water && water {
        return false;
    }
    match scope {
        "water" => water,
        "both" => true,
        _ => !water,
    }
}

fn apply_cap(z: f32, cap: Option<&LevelCapReq>) -> f32 {
    let Some(cap) = cap else { return z };
    let value = cap.value.unwrap_or(0.0);
    if !value.is_finite() {
        return z;
    }
    match cap.kind.as_str() {
        "upper" => z.min(value),
        "lower" => z.max(value),
        "fixed" => value,
        _ => z,
    }
}

/// Point-in-polygon using a fan from vertex 0 (faces on the map are convex
/// triangles or near-planar polygons; a fan is the same convention the viewer
/// rasterizer uses).
fn barycentric_in_triangle(px: f32, py: f32, a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<[f32; 3]> {
    let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if den.abs() < 1e-9 {
        return None;
    }
    let w0 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) / den;
    let w1 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) / den;
    let w2 = 1.0 - w0 - w1;
    const EPS: f32 = -1e-4;
    if w0 >= EPS && w1 >= EPS && w2 >= EPS {
        Some([w0, w1, w2])
    } else {
        None
    }
}

/// Finds a face whose XY projection contains `(x, y)` and returns its index
/// plus an interpolated surface height.
pub(crate) fn face_at_xy(doc: &MapTextDoc, x: f32, y: f32) -> Option<(u32, f32)> {
    let verts = doc.vertices();
    let mut best: Option<(u32, f32, f32)> = None; // (face, z, centroid distance)
    for (fi, face) in doc.faces().iter().enumerate() {
        if face.indices.len() < 3 {
            continue;
        }
        let mut cx = 0f32;
        let mut cy = 0f32;
        for &idx in &face.indices {
            cx += verts[idx as usize][0] as f32;
            cy += verts[idx as usize][1] as f32;
        }
        let inv = 1.0 / face.indices.len() as f32;
        cx *= inv;
        cy *= inv;
        let dist = (cx - x).powi(2) + (cy - y).powi(2);
        if let Some((_, _, best_dist)) = best {
            if dist >= best_dist {
                continue;
            }
        }
        for k in 1..(face.indices.len() - 1) {
            let va = verts[face.indices[0] as usize];
            let vb = verts[face.indices[k] as usize];
            let vc = verts[face.indices[k + 1] as usize];
            let a = [va[0] as f32, va[1] as f32];
            let b = [vb[0] as f32, vb[1] as f32];
            let c = [vc[0] as f32, vc[1] as f32];
            if let Some(w) = barycentric_in_triangle(x, y, a, b, c) {
                let z = w[0] * va[2] as f32 + w[1] * vb[2] as f32 + w[2] * vc[2] as f32;
                best = Some((fi as u32, z, dist));
                break;
            }
        }
    }
    best.map(|(fi, z, _)| (fi, z))
}

/// Surface height at `(x, y)`; falls back to the nearest vertex when the point
/// lies outside every face (e.g. a hole in a custom map).
pub(crate) fn sample_surface_z(doc: &MapTextDoc, x: f32, y: f32) -> Option<f32> {
    if let Some((_, z)) = face_at_xy(doc, x, y) {
        return Some(z);
    }
    let mut best: Option<(f32, f32)> = None;
    for v in doc.vertices() {
        let d = (v[0] as f32 - x).powi(2) + (v[1] as f32 - y).powi(2);
        if best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, v[2] as f32));
        }
    }
    best.map(|(_, z)| z)
}

/// Applies one height/smooth/flatten dab to the current document state.
/// Returns the new z for every vertex whose value actually changed.
pub(crate) fn compute_brush(
    doc: &MapTextDoc,
    topo: &MapTopology,
    req: &BrushRequest,
) -> Result<BrushComputation, String> {
    if !req.x.is_finite() || !req.y.is_finite() {
        return Err("brush center must be finite".to_owned());
    }
    if !req.radius.is_finite() || !req.strength.is_finite() {
        return Err("brush radius and strength must be finite".to_owned());
    }
    let tool = req.tool.as_str();
    if !matches!(tool, "raise" | "lower" | "flatten" | "smooth") {
        return Err(format!("unknown brush tool '{tool}'"));
    }
    let radius = req.radius.clamp(0.5, 250.0);
    let strength = req.strength.clamp(0.01, 1.0);
    let scope = req.water_scope.as_deref().unwrap_or("land");
    let static_water = req.static_water.unwrap_or(true);
    if scope_locked(scope, static_water) {
        return Ok(BrushComputation {
            changes: Vec::new(),
            locked: true,
        });
    }
    let flatten_target = match tool {
        "flatten" => {
            let t = req
                .flatten_target
                .or_else(|| sample_surface_z(doc, req.x, req.y))
                .ok_or_else(|| "flatten target height could not be sampled".to_owned())?;
            if !t.is_finite() {
                return Err("flatten target height must be finite".to_owned());
            }
            Some(t)
        }
        _ => None,
    };
    let verts = doc.vertices();
    let candidates = topo.vertices_in_radius(verts, req.x, req.y, radius);
    let mut changes = Vec::new();
    for idx in candidates {
        let i = idx as usize;
        let water = topo.water_vertex[i];
        if !vertex_allowed(water, scope, static_water) {
            continue;
        }
        let v = verts[i];
        let x = v[0] as f32;
        let y = v[1] as f32;
        let z = v[2] as f32;
        let d2 = ((x - req.x).powi(2) + (y - req.y).powi(2)) / (radius * radius);
        if d2 >= 1.0 {
            continue;
        }
        let w = (1.0 - d2).powi(2);
        let factor = strength * w;
        let mut nz = match tool {
            "raise" => z + factor * HEIGHT_STEP,
            "lower" => z - factor * HEIGHT_STEP,
            "flatten" => {
                let t = flatten_target.unwrap_or(z);
                z + (t - z) * factor
            }
            "smooth" => {
                let nbrs = &topo.adjacency[i];
                if nbrs.is_empty() {
                    continue;
                }
                let mut sum = 0.0f32;
                for &n in nbrs {
                    sum += verts[n as usize][2] as f32;
                }
                let avg = sum / nbrs.len() as f32;
                z + (avg - z) * factor
            }
            _ => unreachable!(),
        };
        nz = apply_cap(nz, req.level_cap.as_ref());
        if !nz.is_finite() {
            continue;
        }
        nz = nz.clamp(-1.0e6, 1.0e6);
        if (nz - z).abs() < 1.0e-7 {
            continue;
        }
        changes.push((idx, nz));
    }
    Ok(BrushComputation {
        changes,
        locked: false,
    })
}

fn face_centroid(doc: &MapTextDoc, face_idx: usize) -> Option<(f32, f32)> {
    let verts = doc.vertices();
    let face = doc.faces().get(face_idx)?;
    if face.indices.is_empty() {
        return None;
    }
    let mut cx = 0f64;
    let mut cy = 0f64;
    for &idx in &face.indices {
        cx += verts[idx as usize][0];
        cy += verts[idx as usize][1];
    }
    let inv = 1.0 / face.indices.len() as f64;
    Some(((cx * inv) as f32, (cy * inv) as f32))
}

pub(crate) fn compute_paint(
    doc: &MapTextDoc,
    _topo: &MapTopology,
    req: &PaintRequest,
) -> Result<FaceComputation, String> {
    if !is_kit_terrain_code(req.terrain) {
        return Err(format!(
            "terrain code {} is not a kit terrain code; WSE2 variants and code 15 cannot be painted",
            req.terrain
        ));
    }
    let scope = req.water_scope.as_deref().unwrap_or("land");
    let static_water = req.static_water.unwrap_or(true);
    if scope_locked(scope, static_water) {
        return Ok(FaceComputation {
            changes: Vec::new(),
            locked: true,
        });
    }
    let single = req.single.unwrap_or(false);
    let mut targets: Vec<u32> = Vec::new();
    if single {
        let (Some(x), Some(y)) = (req.x, req.y) else {
            return Err("paint center is required".to_owned());
        };
        if !x.is_finite() || !y.is_finite() {
            return Err("paint center must be finite".to_owned());
        }
        if let Some((fi, _)) = face_at_xy(doc, x, y) {
            targets.push(fi);
        }
    } else {
        let (Some(x), Some(y)) = (req.x, req.y) else {
            return Err("paint center is required".to_owned());
        };
        if !x.is_finite() || !y.is_finite() {
            return Err("paint center must be finite".to_owned());
        }
        let radius = req.radius.unwrap_or(24.0).clamp(0.05, 250.0);
        let r2 = radius * radius;
        for fi in 0..doc.faces().len() {
            if let Some((cx, cy)) = face_centroid(doc, fi) {
                if (cx - x).powi(2) + (cy - y).powi(2) <= r2 {
                    targets.push(fi as u32);
                }
            }
        }
    }
    let mut changes = Vec::new();
    for fi in targets {
        let face = &doc.faces()[fi as usize];
        let water = is_water_code(face.terrain_raw);
        if !face_allowed(water, scope, static_water) {
            continue;
        }
        if face.terrain_raw == req.terrain {
            continue;
        }
        changes.push((fi, req.terrain));
    }
    Ok(FaceComputation {
        changes,
        locked: false,
    })
}

pub(crate) fn compute_fill(
    doc: &MapTextDoc,
    topo: &MapTopology,
    req: &FillRequest,
) -> Result<FillComputation, String> {
    if !is_kit_terrain_code(req.terrain) {
        return Err(format!(
            "terrain code {} is not a kit terrain code; WSE2 variants and code 15 cannot be painted",
            req.terrain
        ));
    }
    if !req.x.is_finite() || !req.y.is_finite() {
        return Err("fill center must be finite".to_owned());
    }
    let scope = req.water_scope.as_deref().unwrap_or("land");
    let static_water = req.static_water.unwrap_or(true);
    if scope_locked(scope, static_water) {
        return Ok(FillComputation {
            affected: Vec::new(),
            changes: Vec::new(),
            locked: true,
        });
    }
    let Some((seed, _)) = face_at_xy(doc, req.x, req.y) else {
        return Ok(FillComputation {
            affected: Vec::new(),
            changes: Vec::new(),
            locked: false,
        });
    };
    let seed_face = &doc.faces()[seed as usize];
    let seed_water = is_water_code(seed_face.terrain_raw);
    if static_water && seed_water {
        return Ok(FillComputation {
            affected: Vec::new(),
            changes: Vec::new(),
            locked: true,
        });
    }
    if !face_allowed(seed_water, scope, static_water) {
        return Ok(FillComputation {
            affected: Vec::new(),
            changes: Vec::new(),
            locked: false,
        });
    }
    let base_kind = seed_face.terrain_raw & 0x0F;
    let mut visited = vec![false; doc.faces().len()];
    let mut queue = VecDeque::new();
    let mut affected = Vec::new();
    visited[seed as usize] = true;
    queue.push_back(seed);
    while let Some(fi) = queue.pop_front() {
        affected.push(fi);
        let face = &doc.faces()[fi as usize];
        let n = face.indices.len();
        for i in 0..n {
            let a = face.indices[i];
            let b = face.indices[(i + 1) % n];
            let key = if a <= b { (a, b) } else { (b, a) };
            if let Some(neighbors) = topo.edge_faces.get(&key) {
                for &nb in neighbors {
                    let ni = nb as usize;
                    if !visited[ni] && (doc.faces()[ni].terrain_raw & 0x0F) == base_kind {
                        visited[ni] = true;
                        queue.push_back(nb);
                    }
                }
            }
        }
    }
    let mut changes = Vec::new();
    if !req.dry_run {
        for &fi in &affected {
            if doc.faces()[fi as usize].terrain_raw != req.terrain {
                changes.push((fi, req.terrain));
            }
        }
    }
    Ok(FillComputation {
        affected,
        changes,
        locked: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_doc() -> MapTextDoc {
        // 3x3 vertex grid (spacing 3): 4 cells x 2 triangles = 8 faces.
        // x in [-3, 3], y in [-3, 3]; first 4 cells are land (3), next 4 are forest (11).
        let mut text = String::from("9\n");
        for gy in 0..3 {
            for gx in 0..3 {
                let x = (gx as f32 - 1.0) * 3.0;
                let y = (gy as f32 - 1.0) * 3.0;
                text.push_str(&format!("{x} {y} 0\n"));
            }
        }
        text.push_str("8\n");
        // Cells indexed by gy*2+gx; left two columns (gx=0) plain, right (gx=1) forest.
        let mut idx = 0;
        for gy in 0..2 {
            for gx in 0..2 {
                let a = gy * 3 + gx;
                let b = a + 1;
                let c = a + 3;
                let d = c + 1;
                let terrain = if gx == 0 { 3 } else { 11 };
                text.push_str(&format!("{terrain} 0 3 {a} {b} {d}\n"));
                text.push_str(&format!("{terrain} 0 3 {a} {d} {c}\n"));
                idx += 2;
            }
        }
        let _ = idx;
        MapTextDoc::parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn raise_lower_respect_falloff_and_level_cap() {
        let doc = grid_doc();
        let topo = MapTopology::build(&doc);
        let req = BrushRequest {
            tool: "raise".into(),
            x: 0.0,
            y: 0.0,
            radius: 4.5,
            strength: 1.0,
            flatten_target: None,
            level_cap: None,
            water_scope: Some("land".into()),
            static_water: Some(true),
            label: None,
        };
        let out = compute_brush(&doc, &topo, &req).unwrap();
        assert!(!out.locked);
        // Center vertex (0,0) gets full step; neighbours inside radius get less; corners at 4.24 are inside too.
        assert!(!out.changes.is_empty());
        let center = out.changes.iter().find(|(i, _)| *i == 4).unwrap().1;
        assert!((center - HEIGHT_STEP).abs() < 1e-5, "center={center}");
        let cap_req = BrushRequest {
            tool: "raise".into(),
            level_cap: Some(LevelCapReq { kind: "upper".into(), value: Some(0.5) }),
            ..req.clone()
        };
        let capped = compute_brush(&doc, &topo, &cap_req).unwrap();
        assert!(capped.changes.iter().all(|(_, z)| *z <= 0.5 + 1e-6));

        let lower = compute_brush(&doc, &topo, &BrushRequest { tool: "lower".into(), ..req.clone() }).unwrap();
        let center_l = lower.changes.iter().find(|(i, _)| *i == 4).unwrap().1;
        assert!((center_l + HEIGHT_STEP).abs() < 1e-5, "center={center_l}");
    }

    #[test]
    fn flatten_moves_toward_target_and_smooth_averages_neighbors() {
        let mut doc = grid_doc();
        doc.set_vertex_z(4, 8.0).unwrap();
        let topo = MapTopology::build(&doc);
        let flat = compute_brush(
            &doc,
            &topo,
            &BrushRequest {
                tool: "flatten".into(),
                x: 0.0,
                y: 0.0,
                radius: 1.0,
                strength: 1.0,
                flatten_target: Some(2.0),
                level_cap: None,
                water_scope: Some("both".into()),
                static_water: Some(false),
                label: None,
            },
        )
        .unwrap();
        let z = flat.changes.iter().find(|(i, _)| *i == 4).unwrap().1;
        assert!((z - 2.0).abs() < 1e-5, "flattened z={z}");

        let smooth = compute_brush(
            &doc,
            &topo,
            &BrushRequest {
                tool: "smooth".into(),
                x: 0.0,
                y: 0.0,
                radius: 1.0,
                strength: 1.0,
                flatten_target: None,
                level_cap: None,
                water_scope: Some("both".into()),
                static_water: Some(false),
                label: None,
            },
        )
        .unwrap();
        let sz = smooth.changes.iter().find(|(i, _)| *i == 4).unwrap().1;
        // All neighbours are 0 -> average 0 -> z becomes 0.
        assert!(sz.abs() < 1e-5, "smoothed z={sz}");
    }

    #[test]
    fn static_water_protects_water_vertices_and_locks_water_scope() {
        // One water triangle (code 0) and one land triangle.
        let text = "4\n0 0 0\n2 0 0\n0 2 0\n2 2 0\n2\n0 0 3 0 1 2\n3 0 3 1 3 2\n";
        let mut doc = MapTextDoc::parse(text.as_bytes()).unwrap();
        let topo = MapTopology::build(&doc);
        assert!(topo.water_vertex[0] && topo.water_vertex[1] && topo.water_vertex[2]);
        assert!(!topo.water_vertex[3]);
        // Vertex 1 (2,0) is shared by water and land faces -> water vertex, skipped with static water.
        let req = BrushRequest {
            tool: "raise".into(),
            x: 2.0,
            y: 0.0,
            radius: 4.0,
            strength: 1.0,
            flatten_target: None,
            level_cap: None,
            water_scope: Some("land".into()),
            static_water: Some(true),
            label: None,
        };
        let out = compute_brush(&doc, &topo, &req).unwrap();
        assert!(out.changes.iter().all(|(i, _)| *i == 3), "only land vertex changes: {:?}", out.changes);
        // Locked: water scope + static water.
        let locked = compute_brush(
            &doc,
            &topo,
            &BrushRequest { water_scope: Some("water".into()), ..req.clone() },
        )
        .unwrap();
        assert!(locked.locked && locked.changes.is_empty());
        // With static water off, water vertices are editable with water scope.
        let unlocked = compute_brush(
            &doc,
            &topo,
            &BrushRequest {
                water_scope: Some("water".into()),
                static_water: Some(false),
                ..req.clone()
            },
        )
        .unwrap();
        assert!(!unlocked.locked);
        assert!(unlocked.changes.iter().all(|(i, _)| *i != 3));
        let _ = doc.set_vertex_z(0, 1.0);
    }

    #[test]
    fn paint_brush_single_face_and_kit_code_only() {
        let doc = grid_doc();
        let topo = MapTopology::build(&doc);
        // Brush covers the centre around (-3, -3)? Faces near (-1.5,-1.5) are land.
        let out = compute_paint(
            &doc,
            &topo,
            &PaintRequest {
                x: Some(-1.5),
                y: Some(-1.5),
                radius: Some(5.0),
                terrain: 11,
                single: None,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: None,
            },
        )
        .unwrap();
        assert!(!out.changes.is_empty());
        assert!(out.changes.iter().all(|(_, t)| *t == 11));
        // Single-face retouch affects exactly one face.
        let single = compute_paint(
            &doc,
            &topo,
            &PaintRequest {
                x: Some(-1.5),
                y: Some(-1.5),
                radius: None,
                terrain: 4,
                single: Some(true),
                water_scope: Some("both".into()),
                static_water: Some(false),
                label: None,
            },
        )
        .unwrap();
        assert_eq!(single.changes.len(), 1);
        // Non-kit codes are refused.
        for bad in [6u32, 15, 267, 99] {
            let err = compute_paint(
                &doc,
                &topo,
                &PaintRequest {
                    x: Some(0.0),
                    y: Some(0.0),
                    radius: Some(1.0),
                    terrain: bad,
                    single: None,
                    water_scope: None,
                    static_water: None,
                    label: None,
                },
            )
            .unwrap_err();
            assert!(err.contains("kit terrain code"), "{err}");
        }
    }

    #[test]
    fn fill_uses_edge_adjacency_and_dry_run_reports_count() {
        let doc = grid_doc();
        let topo = MapTopology::build(&doc);
        let dry = compute_fill(
            &doc,
            &topo,
            &FillRequest {
                x: -1.5,
                y: -1.5,
                terrain: 4,
                dry_run: true,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: None,
            },
        )
        .unwrap();
        // Left two cells (4 triangles) share the base type 3 and are edge-connected.
        assert_eq!(dry.affected.len(), 4);
        assert!(dry.changes.is_empty(), "dry run must not produce changes");
        let real = compute_fill(
            &doc,
            &topo,
            &FillRequest {
                x: -1.5,
                y: -1.5,
                terrain: 4,
                dry_run: false,
                water_scope: Some("land".into()),
                static_water: Some(true),
                label: None,
            },
        )
        .unwrap();
        assert_eq!(real.changes.len(), 4);
        assert!(real.changes.iter().all(|(fi, t)| {
            let raw = doc.faces()[*fi as usize].terrain_raw;
            (raw & 0x0F) == 3 && *t == 4
        }));
    }

    #[test]
    fn face_at_xy_and_surface_sample_interpolate_height() {
        let mut doc = grid_doc();
        doc.set_vertex_z(0, 3.0).unwrap();
        doc.set_vertex_z(1, 6.0).unwrap();
        doc.set_vertex_z(3, 9.0).unwrap();
        doc.set_vertex_z(4, 12.0).unwrap();
        let topo = MapTopology::build(&doc);
        assert!(topo.edge_faces.values().all(|v| v.len() <= 2));
        assert_eq!(topo.overfull_edges, 0);
        // Point inside the left-bottom cell maps to one of its two faces.
        let (fi, z) = face_at_xy(&doc, -2.0, -2.0).expect("inside a face");
        assert!(fi < 8 && z.is_finite());
        let z = sample_surface_z(&doc, -2.5, -2.5).unwrap();
        assert!(z > 0.0 && z.is_finite(), "z={z}");
        // Outside all faces falls back to nearest vertex height.
        let out = sample_surface_z(&doc, 100.0, 100.0).unwrap();
        assert!(out.is_finite());
    }
}
