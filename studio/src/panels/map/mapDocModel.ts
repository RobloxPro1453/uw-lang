// Client-side terrain model helpers for the S16 Map Atelier terrain session:
// base64 snapshot decoding, biome palette (mirrors `map_terrain.rs`), live 2D
// hillshade raster generation and Three.js interpolation buffers.

import type { MapDocSnapshot } from "./mapApi";

export type Rgb = [number, number, number];

export interface TerrainModel {
  docId: number;
  verts: Float32Array; // x, y, z per vertex
  indices: Uint32Array;
  offsets: Uint32Array;
  terrain: Uint32Array;
  vertexCount: number;
  faceCount: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

export function b64ToBytes(b64: string): Uint8Array {
  if (!b64) return new Uint8Array(0);
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function decodeSnapshot(snap: MapDocSnapshot): TerrainModel {
  const vBytes = b64ToBytes(snap.vertices);
  const verts = new Float32Array(vBytes.buffer, vBytes.byteOffset, Math.floor(vBytes.byteLength / 4)).slice();
  const iBytes = b64ToBytes(snap.faces);
  const indices = new Uint32Array(iBytes.buffer, iBytes.byteOffset, Math.floor(iBytes.byteLength / 4)).slice();
  const oBytes = b64ToBytes(snap.faceOffsets);
  const offsets = new Uint32Array(oBytes.buffer, oBytes.byteOffset, Math.floor(oBytes.byteLength / 4)).slice();
  const terrain = Uint32Array.from(snap.faceTerrain);
  return {
    docId: snap.docId,
    verts,
    indices,
    offsets,
    terrain,
    vertexCount: snap.vertexCount,
    faceCount: snap.faceCount,
    minX: snap.minX,
    maxX: snap.maxX,
    minY: snap.minY,
    maxY: snap.maxY,
  };
}

export interface TerrainKindInfo {
  code: number;
  name: string;
  dark: Rgb;
  light: Rgb;
}

/** The 13 kit terrain codes (`core_build_map_preset.rs`); 6 never exists, 15 is non-kit. */
export const TERRAIN_LIST: TerrainKindInfo[] = [
  { code: 0, name: "Su", dark: [18, 29, 42], light: [176, 200, 222] },
  { code: 1, name: "Dağ", dark: [64, 64, 70], light: [172, 168, 162] },
  { code: 2, name: "Bozkır", dark: [56, 53, 38], light: [216, 208, 168] },
  { code: 3, name: "Ova", dark: [42, 54, 40], light: [204, 216, 184] },
  { code: 4, name: "Kar", dark: [70, 77, 86], light: [232, 237, 242] },
  { code: 5, name: "Çöl", dark: [74, 62, 43], light: [230, 212, 174] },
  { code: 7, name: "Köprü", dark: [102, 86, 68], light: [148, 126, 102] },
  { code: 8, name: "Nehir", dark: [26, 52, 76], light: [124, 168, 204] },
  { code: 9, name: "Dağ Ormanı", dark: [46, 51, 49], light: [150, 160, 148] },
  { code: 10, name: "Bozkır Ormanı", dark: [44, 45, 33], light: [190, 192, 150] },
  { code: 11, name: "Orman", dark: [31, 44, 33], light: [174, 194, 156] },
  { code: 12, name: "Kar Ormanı", dark: [53, 61, 70], light: [206, 216, 224] },
  { code: 13, name: "Çöl Ormanı", dark: [60, 52, 37], light: [210, 194, 156] },
];

export const TERRAIN_BY_CODE: Record<number, TerrainKindInfo> = Object.fromEntries(
  TERRAIN_LIST.map((t) => [t.code, t]),
);

export const FOREST_CODES = new Set([9, 10, 11, 12, 13]);
export const WATER_CODES = new Set([0, 7, 8, 15]);

/** Quick palette 1–9 order from the S14 design (§4.5). */
export const QUICK_PALETTE: Array<{ key: string; code: number; name: string }> = [
  { key: "1", code: 0, name: "Su" },
  { key: "2", code: 1, name: "Dağ" },
  { key: "3", code: 3, name: "Ova" },
  { key: "4", code: 4, name: "Kar" },
  { key: "5", code: 5, name: "Çöl" },
  { key: "6", code: 8, name: "Nehir" },
  { key: "7", code: 11, name: "Orman" },
  { key: "8", code: 10, name: "Bozkır Ormanı" },
  { key: "9", code: 12, name: "Kar Ormanı" },
];

export function terrainBase(raw: number): number {
  return raw & 0x0f;
}

export function isWaterRaw(raw: number): boolean {
  return WATER_CODES.has(raw & 0x0f);
}

export function isForestRaw(raw: number): boolean {
  return FOREST_CODES.has(raw & 0x0f);
}

export function terrainColor(raw: number, dark: boolean): Rgb {
  const info = TERRAIN_BY_CODE[raw & 0x0f];
  if (!info) return dark ? [42, 48, 44] : [200, 206, 192];
  return dark ? info.dark : info.light;
}

export function terrainName(raw: number): string {
  const base = raw & 0x0f;
  const info = TERRAIN_BY_CODE[base];
  if (!info) return `Bilinmeyen (${raw})`;
  const variant = (raw >> 8) & 0xff;
  return variant > 0 ? `${info.name} · varyant ${variant}` : `${info.name} (${base})`;
}

function faceShade(model: TerrainModel, start: number, end: number, _dark: boolean): number {
  if (end - start < 3) return 1;
  const ia = model.indices[start]! * 3;
  const ib = model.indices[start + 1]! * 3;
  const ic = model.indices[start + 2]! * 3;
  const v = model.verts;
  const ux = v[ib]! - v[ia]!;
  const uy = v[ib + 1]! - v[ia + 1]!;
  const uz = (v[ib + 2]! - v[ia + 2]!) * 1.45;
  const wx = v[ic]! - v[ia]!;
  const wy = v[ic + 1]! - v[ia + 1]!;
  const wz = (v[ic + 2]! - v[ia + 2]!) * 1.45;
  let nx = uy * wz - uz * wy;
  let ny = uz * wx - ux * wz;
  let nz = ux * wy - uy * wx;
  if (nz < 0) {
    nx = -nx;
    ny = -ny;
    nz = -nz;
  }
  const len = Math.max(1e-5, Math.hypot(nx, ny, nz));
  const dot = Math.max(0, Math.min(1, (nx * -0.55 + ny * 0.55 + nz * 0.63) / len));
  const avgZ = Math.max(0, Math.min(16, (v[ia + 2]! + v[ib + 2]! + v[ic + 2]!) / 3));
  const elevBoost = 1 + (avgZ / 16) * 0.22;
  return (0.68 + dot * 0.52) * elevBoost;
}

/** Renders the live terrain model to a data URL (hillshaded biome colors). */
export function renderTerrainRaster(model: TerrainModel, dark: boolean): string | null {
  if (typeof document === "undefined") return null;
  const worldW = Math.max(1, model.maxX - model.minX);
  const worldH = Math.max(1, model.maxY - model.minY);
  const imgW = 1024;
  const imgH = Math.max(256, Math.min(1024, Math.round((worldH / worldW) * imgW)));
  const canvas = document.createElement("canvas");
  canvas.width = imgW;
  canvas.height = imgH;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.fillStyle = dark ? "rgb(13,21,32)" : "rgb(154,182,208)";
  ctx.fillRect(0, 0, imgW, imgH);
  const sx = (imgW - 1) / worldW;
  const sy = (imgH - 1) / worldH;
  const v = model.verts;
  const colorCache = new Map<string, string>();
  for (let f = 0; f < model.faceCount; f++) {
    const start = model.offsets[f]!;
    const end = model.offsets[f + 1]!;
    if (end - start < 3) continue;
    const raw = model.terrain[f]!;
    const base = raw & 0x0f;
    const water = WATER_CODES.has(base);
    const shade = water ? 1 : faceShade(model, start, end, dark);
    const rgb = terrainColor(raw, dark);
    const r = Math.max(0, Math.min(255, Math.round(rgb[0] * shade)));
    const g = Math.max(0, Math.min(255, Math.round(rgb[1] * shade)));
    const b = Math.max(0, Math.min(255, Math.round(rgb[2] * shade)));
    const key = `${r},${g},${b}`;
    let col = colorCache.get(key);
    if (!col) {
      col = `rgb(${key})`;
      colorCache.set(key, col);
    }
    ctx.fillStyle = col;
    ctx.beginPath();
    for (let i = start; i < end; i++) {
      const vi = model.indices[i]! * 3;
      const px = (v[vi]! - model.minX) * sx;
      const py = (model.maxY - v[vi + 1]!) * sy;
      if (i === start) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();
  }
  return canvas.toDataURL("image/png");
}

export interface LiveThreeTerrain {
  positions: Float32Array;
  colors: Float32Array;
  heightGrid: Float32Array;
  gridSize: number;
  faceCount: number;
  vertexCount: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  minZ: number;
  maxZ: number;
}

/** Builds non-indexed Three.js buffers (worldX, z, -worldY) + a 64×64 height grid. */
export function buildThreeTerrain(model: TerrainModel, dark: boolean): LiveThreeTerrain {
  let triCount = 0;
  for (let f = 0; f < model.faceCount; f++) {
    const n = model.offsets[f + 1]! - model.offsets[f]!;
    if (n >= 3) triCount += n - 2;
  }
  const positions = new Float32Array(triCount * 9);
  const colors = new Float32Array(triCount * 9);
  const v = model.verts;
  let out = 0;
  let minZ = Infinity;
  let maxZ = -Infinity;
  for (let i = 0; i < model.verts.length; i += 3) {
    const z = v[i + 2]!;
    if (z < minZ) minZ = z;
    if (z > maxZ) maxZ = z;
  }
  if (!Number.isFinite(minZ)) {
    minZ = 0;
    maxZ = 0;
  }
  const writeTri = (a: number, b: number, c: number, color: Rgb, shade: number) => {
    const ids = [a * 3, b * 3, c * 3];
    const r = Math.max(0, Math.min(1, (color[0] / 255) * shade));
    const g = Math.max(0, Math.min(1, (color[1] / 255) * shade));
    const bl = Math.max(0, Math.min(1, (color[2] / 255) * shade));
    for (let k = 0; k < 3; k++) {
      const vi = ids[k]!;
      positions[out * 3] = v[vi]!;
      positions[out * 3 + 1] = v[vi + 2]!;
      positions[out * 3 + 2] = -v[vi + 1]!;
      colors[out * 3] = r;
      colors[out * 3 + 1] = g;
      colors[out * 3 + 2] = bl;
      out++;
    }
  };
  for (let f = 0; f < model.faceCount; f++) {
    const start = model.offsets[f]!;
    const end = model.offsets[f + 1]!;
    if (end - start < 3) continue;
    const raw = model.terrain[f]!;
    const water = WATER_CODES.has(raw & 0x0f);
    const shade = water ? 1 : faceShade(model, start, end, dark);
    const rgb = terrainColor(raw, dark);
    const i0 = model.indices[start]!;
    for (let k = 1; k < end - start - 1; k++) {
      writeTri(i0, model.indices[start + k]!, model.indices[start + k + 1]!, rgb, shade);
    }
  }
  // 64×64 height grid via bilinear vertex splat for pin/zone draping.
  const g = 64;
  const heightGrid = new Float32Array(g * g);
  const weight = new Float32Array(g * g);
  const worldW = Math.max(1e-3, model.maxX - model.minX);
  const worldH = Math.max(1e-3, model.maxY - model.minY);
  for (let i = 0; i < model.verts.length; i += 3) {
    const fx = ((v[i]! - model.minX) / worldW) * (g - 1);
    const fy = ((v[i + 1]! - model.minY) / worldH) * (g - 1);
    const x0 = Math.max(0, Math.min(g - 1, Math.floor(fx)));
    const y0 = Math.max(0, Math.min(g - 1, Math.floor(fy)));
    const x1 = Math.min(g - 1, x0 + 1);
    const y1 = Math.min(g - 1, y0 + 1);
    const tx = Math.max(0, Math.min(1, fx - x0));
    const ty = Math.max(0, Math.min(1, fy - y0));
    const z = v[i + 2]!;
    const splat = (xi: number, yi: number, w: number) => {
      const idx = yi * g + xi;
      heightGrid[idx] = heightGrid[idx]! + z * w;
      weight[idx] = weight[idx]! + w;
    };
    splat(x0, y0, (1 - tx) * (1 - ty));
    splat(x1, y0, tx * (1 - ty));
    splat(x0, y1, (1 - tx) * ty);
    splat(x1, y1, tx * ty);
  }
  for (let i = 0; i < g * g; i++) {
    heightGrid[i] = weight[i]! > 1e-6 ? heightGrid[i]! / weight[i]! : 0;
  }
  return {
    positions,
    colors,
    heightGrid,
    gridSize: g,
    faceCount: triCount,
    vertexCount: model.vertexCount,
    minX: model.minX,
    maxX: model.maxX,
    minY: model.minY,
    maxY: model.maxY,
    minZ,
    maxZ,
  };
}

/** Updates only vertex z (positions y in Three.js order) and colors from a live model. */
export function refreshThreeTerrain(
  target: LiveThreeTerrain,
  model: TerrainModel,
  dark: boolean,
): void {
  const v = model.verts;
  let minZ = Infinity;
  let maxZ = -Infinity;
  for (let i = 0; i < model.verts.length; i += 3) {
    const z = v[i + 2]!;
    if (z < minZ) minZ = z;
    if (z > maxZ) maxZ = z;
  }
  if (!Number.isFinite(minZ)) {
    minZ = 0;
    maxZ = 0;
  }
  target.minZ = minZ;
  target.maxZ = maxZ;
  const pos = target.positions;
  const col = target.colors;
  let out = 0;
  for (let f = 0; f < model.faceCount; f++) {
    const start = model.offsets[f]!;
    const end = model.offsets[f + 1]!;
    if (end - start < 3) continue;
    const raw = model.terrain[f]!;
    const shade = WATER_CODES.has(raw & 0x0f) ? 1 : faceShade(model, start, end, dark);
    const rgb = terrainColor(raw, dark);
    const r = Math.max(0, Math.min(1, (rgb[0] / 255) * shade));
    const g = Math.max(0, Math.min(1, (rgb[1] / 255) * shade));
    const bl = Math.max(0, Math.min(1, (rgb[2] / 255) * shade));
    const i0 = model.indices[start]!;
    for (let k = 1; k < end - start - 1; k++) {
      const ia = i0 * 3;
      const ib = model.indices[start + k]! * 3;
      const ic = model.indices[start + k + 1]! * 3;
      pos[out * 3] = v[ia]!;
      pos[out * 3 + 1] = v[ia + 2]!;
      pos[out * 3 + 2] = -v[ia + 1]!;
      col[out * 3] = r;
      col[out * 3 + 1] = g;
      col[out * 3 + 2] = bl;
      out++;
      pos[out * 3] = v[ib]!;
      pos[out * 3 + 1] = v[ib + 2]!;
      pos[out * 3 + 2] = -v[ib + 1]!;
      col[out * 3] = r;
      col[out * 3 + 1] = g;
      col[out * 3 + 2] = bl;
      out++;
      pos[out * 3] = v[ic]!;
      pos[out * 3 + 1] = v[ic + 2]!;
      pos[out * 3 + 2] = -v[ic + 1]!;
      col[out * 3] = r;
      col[out * 3 + 1] = g;
      col[out * 3 + 2] = bl;
      out++;
    }
  }
  // Refresh height grid.
  const g = target.gridSize;
  const grid = target.heightGrid;
  grid.fill(0);
  const weight = new Float32Array(g * g);
  const worldW = Math.max(1e-3, model.maxX - model.minX);
  const worldH = Math.max(1e-3, model.maxY - model.minY);
  for (let i = 0; i < model.verts.length; i += 3) {
    const fx = ((v[i]! - model.minX) / worldW) * (g - 1);
    const fy = ((v[i + 1]! - model.minY) / worldH) * (g - 1);
    const x0 = Math.max(0, Math.min(g - 1, Math.floor(fx)));
    const y0 = Math.max(0, Math.min(g - 1, Math.floor(fy)));
    const x1 = Math.min(g - 1, x0 + 1);
    const y1 = Math.min(g - 1, y0 + 1);
    const tx = Math.max(0, Math.min(1, fx - x0));
    const ty = Math.max(0, Math.min(1, fy - y0));
    const z = v[i + 2]!;
    const splat = (xi: number, yi: number, w: number) => {
      const idx = yi * g + xi;
      grid[idx] = grid[idx]! + z * w;
      weight[idx] = weight[idx]! + w;
    };
    splat(x0, y0, (1 - tx) * (1 - ty));
    splat(x1, y0, tx * (1 - ty));
    splat(x0, y1, (1 - tx) * ty);
    splat(x1, y1, tx * ty);
  }
  for (let i = 0; i < g * g; i++) {
    grid[i] = weight[i]! > 1e-6 ? grid[i]! / weight[i]! : 0;
  }
}
