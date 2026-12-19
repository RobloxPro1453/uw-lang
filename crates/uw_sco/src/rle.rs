//! Terrain layer RLE encoder (S19c).
//!
//! The decoder lives in `parse.rs`. The encoder mirrors the observed format:
//! an enabled layer is a sequence of blocks `[empty_run: u32]` optionally
//! followed by `[elem_count: u32] + elem_count cells` while cells remain.
//! Empty cells are the layer's default value (0 for texture/elevation,
//! `COLOR_DEFAULT_HINT` for color — the color default is a documented
//! hypothesis, so color painting stays gated behind CHECKUP #5).
//!
//! Two encoders exist:
//! - `encode_rle` writes canonical segmentation (greedy default/non-default
//!   runs). It is used when a dirty layer is written.
//! - `encode_rle_with_runs` reproduces an original block layout exactly. The
//!   engine's terrain saver stores painted cells from its paint mask, not by
//!   scanning values, so a real layer can contain a default-valued cell inside
//!   a stored run (`scn_great_east_road.sco` path layer: `[48, 67, 0]` in one
//!   3-cell run). Untouched layers are copied as raw bytes anyway; the
//!   layout-aware encoder lets the codec and corpus gate prove
//!   decode -> encode byte identity for every real layer.
//!
//! Terrain bytes are never rewritten unless a layer is dirty; `edit.rs`
//! verifies the candidate invariants by re-parsing before any disk write.

use crate::edit::EditError;
use crate::types::*;

fn is_default_u8(v: u8) -> bool {
    v == 0
}

fn is_default_f32(v: f32) -> bool {
    // Bit-exact zero so a stored -0.0 cell is never silently dropped.
    v.to_bits() == 0
}

fn is_default_u32(v: u32) -> bool {
    v == COLOR_DEFAULT_HINT
}

fn validate_input(
    kind: LayerKind,
    cells: &LayerCells,
    width: u32,
    height: u32,
) -> Result<usize, EditError> {
    let total = width as u64 * height as u64;
    if total == 0 || total > MAX_CELLS {
        return Err(EditError::new(
            "SCO-E-RLE-SIZE",
            format!("zemin boyutu geçersiz: {width} x {height}"),
        ));
    }
    let total = total as usize;
    if cells.len() != total {
        return Err(EditError::new(
            "SCO-E-RLE-SIZE",
            format!(
                "hücre sayısı uyuşmuyor: {} hücre var, {width} x {height} = {total} bekleniyor",
                cells.len()
            ),
        ));
    }
    if cells.kind() != kind {
        return Err(EditError::new(
            "SCO-E-RLE-KIND",
            "katman türü ile hücre türü uyuşmuyor",
        ));
    }
    if kind == LayerKind::OpaqueUnknown {
        return Err(EditError::new(
            "SCO-E-RLE-KIND",
            "bilinmeyen katman türü kodlanamaz",
        ));
    }
    Ok(total)
}

/// Encodes `w * h` cells of a recognized layer into canonical RLE bytes.
pub fn encode_rle(
    kind: LayerKind,
    cells: &LayerCells,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, EditError> {
    let total = validate_input(kind, cells, width, height)?;
    let mut out = Vec::new();
    let mut cursor = 0usize;
    let push_u32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    while cursor < total {
        let start = cursor;
        match cells {
            LayerCells::U8(v) => {
                while cursor < total && is_default_u8(v[cursor]) {
                    cursor += 1;
                }
            }
            LayerCells::F32(v) => {
                while cursor < total && is_default_f32(v[cursor]) {
                    cursor += 1;
                }
            }
            LayerCells::U32(v) => {
                while cursor < total && is_default_u32(v[cursor]) {
                    cursor += 1;
                }
            }
        }
        let empty = cursor - start;
        push_u32(&mut out, empty as u32);
        if cursor == total {
            break;
        }
        let filled_start = cursor;
        match cells {
            LayerCells::U8(v) => {
                while cursor < total && !is_default_u8(v[cursor]) {
                    cursor += 1;
                }
                let count = cursor - filled_start;
                push_u32(&mut out, count as u32);
                out.extend_from_slice(&v[filled_start..cursor]);
            }
            LayerCells::F32(v) => {
                while cursor < total && !is_default_f32(v[cursor]) {
                    cursor += 1;
                }
                let count = cursor - filled_start;
                push_u32(&mut out, count as u32);
                for cell in &v[filled_start..cursor] {
                    out.extend_from_slice(&cell.to_le_bytes());
                }
            }
            LayerCells::U32(v) => {
                while cursor < total && !is_default_u32(v[cursor]) {
                    cursor += 1;
                }
                let count = cursor - filled_start;
                push_u32(&mut out, count as u32);
                for cell in &v[filled_start..cursor] {
                    out.extend_from_slice(&cell.to_le_bytes());
                }
            }
        }
    }
    Ok(out)
}

/// Encodes cells using a captured block layout (`TerrainLayer::rle_runs`).
///
/// The layout is valid when every skipped (empty) span holds only default
/// cells — stored runs may legally contain default cells as well. Returns
/// `SCO-E-RLE-LAYOUT` when the layout no longer matches the cells (for example
/// a former empty cell was painted); callers then fall back to canonical
/// `encode_rle`.
pub fn encode_rle_with_runs(
    kind: LayerKind,
    cells: &LayerCells,
    width: u32,
    height: u32,
    runs: &[RleRun],
) -> Result<Vec<u8>, EditError> {
    let total = validate_input(kind, cells, width, height)?;
    let layout_err = |msg: String| EditError::new("SCO-E-RLE-LAYOUT", msg);
    let is_default = |idx: usize| -> bool {
        match cells {
            LayerCells::U8(v) => is_default_u8(v[idx]),
            LayerCells::F32(v) => is_default_f32(v[idx]),
            LayerCells::U32(v) => is_default_u32(v[idx]),
        }
    };
    let mut out = Vec::new();
    let mut cursor = 0usize;
    let mut run_idx = 0usize;
    let push_u32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    while cursor < total {
        let Some(run) = runs.get(run_idx) else {
            return Err(layout_err(format!(
                "RLE düzeni {total} hücreyi kapsamıyor (imleç {cursor})"
            )));
        };
        run_idx += 1;
        if run.empty as u64 > (total - cursor) as u64 {
            return Err(layout_err(format!(
                "RLE boş koşusu {} kalan {} hücreyi aşıyor",
                run.empty,
                total - cursor
            )));
        }
        let empty_end = cursor + run.empty as usize;
        for idx in cursor..empty_end {
            if !is_default(idx) {
                return Err(layout_err(format!(
                    "hücre #{idx} boş aralıkta artık varsayılan değil"
                )));
            }
        }
        push_u32(&mut out, run.empty);
        cursor = empty_end;
        if cursor == total {
            if run.elems != 0 {
                return Err(layout_err(
                    "son RLE bloğu hücre bittiği hâlde eleman taşıyor".to_string(),
                ));
            }
            break;
        }
        if run.elems == 0 && run.empty == 0 {
            return Err(layout_err(
                "RLE ilerlemiyor (boş=0, eleman=0)".to_string(),
            ));
        }
        if run.elems as u64 > (total - cursor) as u64 {
            return Err(layout_err(format!(
                "RLE eleman sayısı {} kalan {} hücreyi aşıyor",
                run.elems,
                total - cursor
            )));
        }
        push_u32(&mut out, run.elems);
        if run.elems == 0 {
            continue;
        }
        let count = run.elems as usize;
        match cells {
            LayerCells::U8(v) => out.extend_from_slice(&v[cursor..cursor + count]),
            LayerCells::F32(v) => {
                for cell in &v[cursor..cursor + count] {
                    out.extend_from_slice(&cell.to_le_bytes());
                }
            }
            LayerCells::U32(v) => {
                for cell in &v[cursor..cursor + count] {
                    out.extend_from_slice(&cell.to_le_bytes());
                }
            }
        }
        cursor += count;
    }
    if run_idx != runs.len() {
        return Err(layout_err(format!(
            "RLE düzeni fazladan {} blok içeriyor",
            runs.len() - run_idx
        )));
    }
    Ok(out)
}
