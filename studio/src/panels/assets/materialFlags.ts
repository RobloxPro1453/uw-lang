// Pure material-flag decoding for the S25a read-only Material tab and
// Inspector. Bit meanings follow BRF_BICIMI.md §5 (material section); the
// raw u32 is always preserved and never normalised by this module.

export interface MaterialFlagBit {
  bit: number;
  key: string;
  label: string;
}

/** Single-bit flags 0..6, 11, 16..19, 28. Fields with multi-bit ranges are decoded separately. */
export const MATERIAL_FLAG_BITS: readonly MaterialFlagBit[] = [
  { bit: 0, key: "no_fog", label: "no_fog" },
  { bit: 1, key: "no_lighting", label: "no_lighting" },
  { bit: 2, key: "dont_block_light", label: "dont_block_light" },
  { bit: 3, key: "no_z_write", label: "no_z_write" },
  { bit: 4, key: "no_depth_test", label: "no_depth_test" },
  { bit: 5, key: "specular_enable", label: "specular_enable" },
  { bit: 6, key: "uniform_lighting", label: "uniform_lighting" },
  { bit: 11, key: "auto_normalize_normals", label: "auto_normalize_normals" },
  { bit: 16, key: "render_first", label: "render_first" },
  { bit: 17, key: "origin_at_camera", label: "origin_at_camera" },
  { bit: 18, key: "combine_meshes", label: "combine_meshes" },
  { bit: 19, key: "warband_combine_low_poly_meshes", label: "warband_combine_low_poly_meshes" },
  { bit: 28, key: "invert_bumpmap", label: "invert_bumpmap" },
];

/** Hidden/reserved bit positions documented in BRF_BICIMI.md §5; kept raw. */
const HIDDEN_BITS: readonly number[] = [7, 14, 15, 20, 21, 22, 23, 29, 30, 31];

const TRANSPARENCY_LABELS: Record<number, string> = {
  0: "0 · opaque",
  1: "1 · blend alpha",
  2: "2 · additive alpha",
  3: "3 · multiply",
  4: "4 · additive (alfa yok)",
  5: "5 · tanımsız",
  6: "6 · tanımsız",
  7: "7 · otomatik (mat.a < 1 ise blend)",
};

const ALPHA_TEST_LABELS: Record<number, string> = {
  0: "0 · yok",
  1: "1 · large margin (< 8/256)",
  2: "2 · normal (< 136/256)",
  3: "3 · tight (< 251/256)",
};

export interface DecodedMaterialFlags {
  hex: string;
  bits: { bit: number; key: string; label: string; on: boolean }[];
  transparencyMode: number;
  transparencyLabel: string;
  alphaTest: number;
  alphaTestLabel: string;
  renderOrder: number;
  hiddenBitsOn: number[];
  /** True when the signed render order is non-zero. */
  hasRenderOrder: boolean;
}

export function decodeMaterialFlags(flags: number): DecodedMaterialFlags {
  const u = flags >>> 0;
  const bits = MATERIAL_FLAG_BITS.map((b) => ({ ...b, on: (u & (1 << b.bit)) !== 0 }));
  const transparencyMode = (u >>> 8) & 0x7;
  const alphaTest = (u >>> 12) & 0x3;
  const rawOrder = (u >>> 24) & 0xf;
  const renderOrder = rawOrder > 7 ? rawOrder - 16 : rawOrder;
  const hiddenBitsOn = HIDDEN_BITS.filter((bit) => (u & (1 << bit)) !== 0);
  return {
    hex: `0x${u.toString(16).toUpperCase().padStart(8, "0")}`,
    bits,
    transparencyMode,
    transparencyLabel: TRANSPARENCY_LABELS[transparencyMode] ?? `${transparencyMode} · tanımsız`,
    alphaTest,
    alphaTestLabel: ALPHA_TEST_LABELS[alphaTest] ?? `${alphaTest}`,
    renderOrder,
    hiddenBitsOn,
    hasRenderOrder: renderOrder !== 0,
  };
}

/** Mesh format bits (BRF_BICIMI: Warband format bit 0x20000, tangent bit 0x40000; base 0/1). */
export function meshFlagSummary(flags: number): { hex: string; base: number; warbandBit: boolean; tangentBit: boolean; standardBase: boolean } {
  const u = flags >>> 0;
  const base = u & ~(0x20000 | 0x40000);
  return {
    hex: `0x${u.toString(16).toUpperCase().padStart(8, "0")}`,
    base,
    warbandBit: (u & 0x20000) !== 0,
    tangentBit: (u & 0x40000) !== 0,
    standardBase: base === 0 || base === 1,
  };
}
