// Client-side helpers for the S17 procedural map generator: defaults and
// option lists that mirror `map_gen_core.rs`, preview buffer decoding into a
// TerrainModel (2D raster + 3D view reuse the S16 renderer), and the soft
// constraint-brush grid (Okyanus / Sığ / Vadi / Dağ) encoded as base64 f32.

import type { MapGenParams, MapGenPreviewOut } from "./mapApi";
import { b64ToBytes, type TerrainModel } from "./mapDocModel";

export const GEN_NOISE_OPTIONS: Array<{ value: string; label: string }> = [
  { value: "simplex", label: "Simplex FBm" },
  { value: "perlin", label: "Perlin FBm" },
  { value: "value", label: "Value FBm" },
  { value: "cellular", label: "Hücresel (Cellular)" },
];

export const GEN_EROSION_OPTIONS: Array<{ value: string; label: string }> = [
  { value: "none", label: "Yok" },
  { value: "thermal", label: "Termal (eğim)" },
  { value: "hydraulic", label: "Hidrolik (damla)" },
  { value: "both", label: "Termal + Hidrolik" },
];

export const GEN_SIZES: number[] = [65, 97, 145];

export const WIND_OPTIONS: Array<{ value: number; label: string }> = [
  { value: 0, label: "Batıdan doğuya (0°)" },
  { value: 90, label: "Kuzeyden güneye (90°)" },
  { value: 180, label: "Doğudan batıya (180°)" },
  { value: 270, label: "Güneyden kuzeye (270°)" },
];

export type ConstraintBrushId = "ocean" | "shallow" | "valley" | "mountain" | "erase";

export const CONSTRAINT_BRUSHES: Array<{
  id: ConstraintBrushId;
  label: string;
  value: number;
  tip: string;
}> = [
  { id: "ocean", label: "Okyanus", value: -1, tip: "Derin okyanus: denizin altına indirir" },
  { id: "shallow", label: "Sığ", value: -0.5, tip: "Sığ su / koy: kıyı çizgisini içeri alır" },
  { id: "valley", label: "Vadi", value: 0.5, tip: "Vadi: karayı deniz seviyesine yaklaştırır" },
  { id: "mountain", label: "Dağ", value: 1, tip: "Dağ: yüksek sırt / zirve ekler" },
  { id: "erase", label: "Sil", value: 0, tip: "Kısıtı siler (nötr)" },
];

export const DEFAULT_GEN_PARAMS: MapGenParams = {
  seed: 12345,
  size: 145,
  minX: -400,
  maxX: 400,
  minY: -400,
  maxY: 400,
  maxHeight: 16,
  seaLevel: 0,
  balance: 0,
  island: 0.45,
  relief: 0.55,
  noiseType: "simplex",
  frequency: 1.6,
  octaves: 5,
  lacunarity: 2,
  gain: 0.5,
  warp: 0,
  mountainFreq: 0.5,
  mountainSharpness: 0.55,
  hillHeight: 0.35,
  jaggedness: 0.4,
  noisyCoastlines: 0.35,
  oceanDepth: 0.45,
  rainfall: 0.55,
  windDir: 270,
  riverThreshold: 0.5,
  erosion: "none",
  erosionStrength: 0.35,
  smoothPasses: 1,
  forest: 0.5,
  temperature: 0,
};

export function genStageLabel(stage: string): string {
  switch (stage) {
    case "noise":
      return "Gürültü katmanı hesaplanıyor";
    case "terrain":
      return "Kısıt, erozyon, iklim ve akarsular";
    case "build":
      return "Harita belgesi derleniyor";
    case "done":
      return "Hazır";
    default:
      return stage;
  }
}

function encodeBytesBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x2000;
  for (let i = 0; i < bytes.length; i += chunk) {
    const part = bytes.subarray(i, Math.min(bytes.length, i + chunk));
    binary += String.fromCharCode.apply(null, Array.from(part));
  }
  return btoa(binary);
}

/** Decodes preview buffers into the same TerrainModel shape used by S16. */
export function decodePreviewModel(preview: MapGenPreviewOut, docId: number): TerrainModel {
  const vBytes = b64ToBytes(preview.vertices);
  const verts = new Float32Array(
    vBytes.buffer,
    vBytes.byteOffset,
    Math.floor(vBytes.byteLength / 4),
  ).slice();
  const iBytes = b64ToBytes(preview.faces);
  const indices = new Uint32Array(
    iBytes.buffer,
    iBytes.byteOffset,
    Math.floor(iBytes.byteLength / 4),
  ).slice();
  const oBytes = b64ToBytes(preview.faceOffsets);
  const offsets = new Uint32Array(
    oBytes.buffer,
    oBytes.byteOffset,
    Math.floor(oBytes.byteLength / 4),
  ).slice();
  return {
    docId,
    verts,
    indices,
    offsets,
    terrain: Uint32Array.from(preview.faceTerrain),
    vertexCount: preview.vertexCount,
    faceCount: preview.faceCount,
    minX: preview.minX,
    maxX: preview.maxX,
    minY: preview.minY,
    maxY: preview.maxY,
  };
}

export function sameModelShape(model: TerrainModel, preview: MapGenPreviewOut): boolean {
  return (
    model.vertexCount === preview.vertexCount &&
    model.faceCount === preview.faceCount &&
    model.indices.length === preview.faceCount * 3
  );
}

/** Refreshes an existing preview model in place (keeps the 3D scene alive). */
export function refreshPreviewModel(model: TerrainModel, preview: MapGenPreviewOut): boolean {
  if (!sameModelShape(model, preview)) return false;
  const vBytes = b64ToBytes(preview.vertices);
  if (vBytes.byteLength !== model.verts.length * 4) return false;
  const v = new Float32Array(vBytes.buffer, vBytes.byteOffset, model.verts.length);
  model.verts.set(v);
  if (preview.faceTerrain.length !== model.terrain.length) return false;
  model.terrain.set(Uint32Array.from(preview.faceTerrain));
  model.minX = preview.minX;
  model.maxX = preview.maxX;
  model.minY = preview.minY;
  model.maxY = preview.maxY;
  return true;
}

// --- Constraint brush grid -------------------------------------------------

export function newConstraintGrid(size: number): Float32Array {
  return new Float32Array(size * size);
}

/** Canonical base64 little-endian f32 grid for the backend request. */
export function encodeConstraintGrid(grid: Float32Array): string {
  const buffer = new ArrayBuffer(grid.length * 4);
  const view = new DataView(buffer);
  for (let i = 0; i < grid.length; i++) view.setFloat32(i * 4, grid[i] ?? 0, true);
  return encodeBytesBase64(new Uint8Array(buffer));
}

export function constraintGridHasPaint(grid: Float32Array): boolean {
  for (let i = 0; i < grid.length; i++) {
    if (Math.abs(grid[i] ?? 0) > 0.02) return true;
  }
  return false;
}

/**
 * Soft radial paint dab: blends each cell in the radius toward `target`
 * (`constraint = constraint + (target - constraint) * strength * falloff`),
 * matching the `innerRadius/outerRadius/rate` idea of the design.
 */
export function paintConstraintDab(
  grid: Float32Array,
  size: number,
  gx: number,
  gy: number,
  radiusCells: number,
  strength: number,
  target: number,
): boolean {
  const r = Math.max(0.75, radiusCells);
  const r2 = r * r;
  const x0 = Math.max(0, Math.floor(gx - r));
  const x1 = Math.min(size - 1, Math.ceil(gx + r));
  const y0 = Math.max(0, Math.floor(gy - r));
  const y1 = Math.min(size - 1, Math.ceil(gy + r));
  let changed = false;
  for (let y = y0; y <= y1; y++) {
    for (let x = x0; x <= x1; x++) {
      const dx = x - gx;
      const dy = y - gy;
      const d2 = dx * dx + dy * dy;
      if (d2 > r2) continue;
      const t = 1 - d2 / r2;
      const fall = t * t;
      const i = y * size + x;
      const cur = grid[i] ?? 0;
      let next = cur + (target - cur) * Math.min(1, Math.max(0, strength * fall));
      if (target === 0 && Math.abs(next) < 0.015) next = 0;
      next = Math.max(-1, Math.min(1, next));
      if (Math.abs(next - cur) > 1e-4) {
        grid[i] = next;
        changed = true;
      }
    }
  }
  return changed;
}

/** Paints along a segment between two grid points (smooth pointer drags). */
export function paintConstraintSegment(
  grid: Float32Array,
  size: number,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  radiusCells: number,
  strength: number,
  target: number,
): boolean {
  const dist = Math.hypot(x1 - x0, y1 - y0);
  const steps = Math.max(1, Math.ceil(dist / Math.max(0.5, radiusCells * 0.35)));
  let changed = false;
  for (let s = 1; s <= steps; s++) {
    const t = s / steps;
    changed =
      paintConstraintDab(grid, size, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, radiusCells, strength, target) ||
      changed;
  }
  return changed;
}
