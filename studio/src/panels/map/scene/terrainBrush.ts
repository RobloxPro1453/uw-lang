// Client-side mirror of the S19c terrain brush formulas (`crates/uw_sco/src/terrain.rs`)
// used ONLY for live drag preview while the user holds the brush. On stroke
// release the backend applies the authoritative op with the same samples and
// the fresh preview replaces this local estimate.

import type { ScenePreviewResult, ScenePreviewTerrainLayer } from "../../../api";
import { b64Bytes, decodeF32 } from "../../../lib/brfThree";

export type TerrainBrushMode = "raise" | "lower" | "smooth" | "level" | "paint" | "erase" | "color";
export type TerrainFillMode = "paint" | "erase" | "level" | "color";

export const ELEV_MIN = -1000;
export const ELEV_MAX = 1000;
export const MAX_BRUSH_RADIUS = 4096;
export const MAX_BRUSH_STRENGTH = 1000;
const MAX_STROKE_STAMPS = 200000;

export interface TerrainStrokePreviewArgs {
  layerSpec: number;
  mode: TerrainBrushMode;
  samples: Array<[number, number]>;
  radius: number;
  weight: number;
  hardness: number;
  strength: number;
  targetLevel: number | null;
}

export function terrainFalloff(dist: number, radius: number, hardness: number): number {
  const h = Math.min(1, Math.max(0, hardness));
  const inner = radius * h;
  if (dist <= inner) return 1;
  if (dist >= radius || radius <= inner) return 0;
  const t = Math.min(1, Math.max(0, (radius - dist) / (radius - inner)));
  return t * t * (3 - 2 * t);
}

function expandSamples(samples: Array<[number, number]>, radius: number): Array<[number, number]> | null {
  if (samples.length === 0) return null;
  for (const p of samples) {
    if (!Number.isFinite(p[0]) || !Number.isFinite(p[1])) return null;
  }
  const step = Math.max(radius * 0.25, 0.5);
  const out: Array<[number, number]> = [samples[0]];
  for (let i = 1; i < samples.length; i += 1) {
    const a = samples[i - 1]!;
    const b = samples[i]!;
    const dist = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (!Number.isFinite(dist)) return null;
    if (dist <= 1e-6) continue;
    const n = Math.max(1, Math.ceil(dist / step));
    if (out.length + n > MAX_STROKE_STAMPS) return null;
    for (let k = 1; k <= n; k += 1) {
      const t = k / n;
      out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
  }
  return out;
}

function bytesToB64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    const slice = bytes.subarray(i, Math.min(bytes.length, i + chunk));
    binary += String.fromCharCode(...slice);
  }
  return btoa(binary);
}

function f32ToB64(values: Float32Array): string {
  const bytes = new Uint8Array(values.length * 4);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < values.length; i += 1) view.setFloat32(i * 4, values[i]!, true);
  return bytesToB64(bytes);
}

function u32ToB64(values: Uint32Array): string {
  const bytes = new Uint8Array(values.length * 4);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < values.length; i += 1) view.setUint32(i * 4, values[i]! >>> 0, true);
  return bytesToB64(bytes);
}

function applyStampU8(
  cells: Uint8Array,
  w: number,
  h: number,
  p: [number, number],
  radius: number,
  effectBase: number,
  hardness: number,
  target: number,
): void {
  const x0 = Math.max(0, Math.floor(p[0] - radius));
  const x1 = Math.min(w - 1, Math.ceil(p[0] + radius));
  const y0 = Math.max(0, Math.floor(p[1] - radius));
  const y1 = Math.min(h - 1, Math.ceil(p[1] + radius));
  for (let row = y0; row <= y1; row += 1) {
    for (let col = x0; col <= x1; col += 1) {
      const dist = Math.hypot(col - p[0], row - p[1]);
      if (dist > radius) continue;
      const effect = effectBase * terrainFalloff(dist, radius, hardness);
      if (effect <= 0) continue;
      const idx = row * w + col;
      const old = cells[idx]!;
      const next = Math.min(255, Math.max(0, Math.round(old + (target - old) * effect)));
      cells[idx] = next;
    }
  }
}

function applyStampF32(
  cells: Float32Array,
  w: number,
  h: number,
  p: [number, number],
  radius: number,
  effectBase: number,
  hardness: number,
  mode: TerrainBrushMode,
  strength: number,
  targetLevel: number | null,
): void {
  const x0 = Math.max(0, Math.floor(p[0] - radius));
  const x1 = Math.min(w - 1, Math.ceil(p[0] + radius));
  const y0 = Math.max(0, Math.floor(p[1] - radius));
  const y1 = Math.min(h - 1, Math.ceil(p[1] + radius));
  const needSnapshot = mode === "smooth" || mode === "level";
  const snapshot = needSnapshot ? cells.slice() : null;
  for (let row = y0; row <= y1; row += 1) {
    for (let col = x0; col <= x1; col += 1) {
      const dist = Math.hypot(col - p[0], row - p[1]);
      if (dist > radius) continue;
      const effect = effectBase * terrainFalloff(dist, radius, hardness);
      if (effect <= 0) continue;
      const idx = row * w + col;
      const old = snapshot ? snapshot[idx]! : cells[idx]!;
      if (!Number.isFinite(old)) continue;
      let next: number;
      if (mode === "raise") {
        next = Math.min(ELEV_MAX, Math.max(ELEV_MIN, old + strength * effect));
      } else if (mode === "lower") {
        next = Math.min(ELEV_MAX, Math.max(ELEV_MIN, old - strength * effect));
      } else if (mode === "smooth") {
        let sum = 0;
        let count = 0;
        for (let dr = -1; dr <= 1; dr += 1) {
          for (let dc = -1; dc <= 1; dc += 1) {
            if (dr === 0 && dc === 0) continue;
            const nr = row + dr;
            const nc = col + dc;
            if (nr < 0 || nc < 0 || nr >= h || nc >= w) continue;
            const nv = snapshot![nr * w + nc]!;
            if (Number.isFinite(nv)) {
              sum += nv;
              count += 1;
            }
          }
        }
        next = count === 0 ? old : old + (sum / count - old) * effect;
      } else {
        const target = targetLevel;
        if (target === null || !Number.isFinite(target)) continue;
        next = old + (target - old) * effect;
      }
      if (!Number.isFinite(next)) continue;
      cells[idx] = next;
    }
  }
}

function encodeLayerCells(layer: ScenePreviewTerrainLayer, cells: Uint8Array | Float32Array | Uint32Array): string {
  if (layer.kind === "u8") return bytesToB64(cells as Uint8Array);
  if (layer.kind === "f32") return f32ToB64(cells as Float32Array);
  return u32ToB64(cells as Uint32Array);
}

/**
 * Returns a new preview with one terrain layer changed by a brush stroke.
 * Never mutates `preview`; returns the same reference when nothing applies.
 */
export function applyTerrainStrokePreview(
  preview: ScenePreviewResult,
  args: TerrainStrokePreviewArgs,
): ScenePreviewResult {
  const t = preview.terrain;
  if (!t || args.mode === "color") return preview;
  if (!Number.isFinite(args.radius) || args.radius <= 0 || args.radius > MAX_BRUSH_RADIUS) return preview;
  if (!Number.isFinite(args.weight) || args.weight < 0 || args.weight > 1) return preview;
  if (!Number.isFinite(args.hardness) || args.hardness < 0 || args.hardness > 1) return preview;
  const idx = t.layers.findIndex((l) => l.specNo === args.layerSpec && l.enabled !== 0 && !!l.cellsB64);
  if (idx < 0) return preview;
  const layer = t.layers[idx]!;
  const w = t.width;
  const h = t.height;
  const total = w * h;
  const stamps = expandSamples(args.samples, args.radius);
  if (!stamps) return preview;
  const isTexture = args.mode === "paint" || args.mode === "erase";
  let cells: Uint8Array | Float32Array | Uint32Array;
  if (isTexture) {
    if (layer.kind !== "u8") return preview;
    const src = b64Bytes(layer.cellsB64!);
    if (src.length < total) return preview;
    cells = new Uint8Array(src.subarray(0, total));
    const target = args.mode === "paint" ? 255 : 0;
    for (const p of stamps) {
      applyStampU8(cells, w, h, p, args.radius, args.weight, args.hardness, target);
    }
  } else {
    if (layer.kind !== "f32") return preview;
    const src = decodeF32(layer.cellsB64!);
    if (src.length < total) return preview;
    cells = new Float32Array(src.subarray(0, total));
    let targetLevel = args.targetLevel;
    if (args.mode === "level" && (targetLevel === null || !Number.isFinite(targetLevel))) {
      const first = args.samples[0]!;
      const col = Math.min(w - 1, Math.max(0, Math.round(first[0])));
      const row = Math.min(h - 1, Math.max(0, Math.round(first[1])));
      targetLevel = cells[row * w + col]!;
    }
    for (const p of stamps) {
      applyStampF32(
        cells,
        w,
        h,
        p,
        args.radius,
        args.weight,
        args.hardness,
        args.mode,
        args.strength,
        targetLevel,
      );
    }
  }
  const newLayer: ScenePreviewTerrainLayer = {
    ...layer,
    cellsB64: encodeLayerCells(layer, cells),
  };
  return {
    ...preview,
    terrain: {
      ...t,
      layers: t.layers.map((l, i) => (i === idx ? newLayer : l)),
    },
  };
}
