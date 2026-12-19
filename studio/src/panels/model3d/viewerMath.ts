// Pure data/geometry helpers for the OpenBRF-parity 3D viewer (Model3d).
// No DOM and no runtime three.js import: everything here is unit-testable
// under plain Node (see viewerMath.test.ts) and consumed by the scene
// controller / panel. Comments are English; UI strings returned here are
// plain Turkish for the panel.
//
// Quaternion component order and vertex color channel order in BRF files are
// still unverified in-game (S22 note); we keep the raw stored order and treat
// the animation/color-order previews as experimental rather than silently
// reinterpreting the bytes.

import type {
  BrfBbox,
  BrfMaterial,
  BrfMeshDetail,
  BrfMeshSummary,
} from "../../api";
export type { BrfBbox, BrfMaterial, BrfMeshDetail, BrfMeshSummary };

// --- DTOs returned by the S26 Rust bridge commands -------------------------

export interface BrfExtraFrameOut {
  time: number;
  positionCount: number;
  normalCount: number;
  positions: string;
  normals: string;
}

export interface BrfSkinGroupOut {
  boneId: number;
  vertexIndices: string;
  weights: string;
}

export interface BrfBoneOut {
  parent: number;
  name: string;
  translation: [number, number, number];
  axisX: [number, number, number];
  axisY: [number, number, number];
  axisZ: [number, number, number];
}

export interface BrfSkeletonOut {
  name: string;
  bones: BrfBoneOut[];
}

export interface BrfAnimationInfoOut {
  name: string;
  boneTracks: number;
  rotationKeys: number;
  rootKeys: number;
  minFrame: number | null;
  maxFrame: number | null;
}

export interface BrfMaterialSlotOut extends BrfMaterial {
  diffuseAPath: string | null;
  diffuseBPath: string | null;
  bumpPath: string | null;
  environPath: string | null;
  specularPath: string | null;
}

export interface BrfMeshViewOut extends BrfMeshDetail {
  posIndices: string;
  extraFrames: BrfExtraFrameOut[];
  skinGroups: BrfSkinGroupOut[];
  skeletons: BrfSkeletonOut[];
  animations: BrfAnimationInfoOut[];
  material: BrfMaterialSlotOut | null;
}

export interface BrfRotKeyOut {
  frame: number;
  quaternion: [number, number, number, number];
}

export interface BrfTransKeyOut {
  frame: number;
  translation: [number, number, number];
}

export interface BrfAnimationOut {
  name: string;
  boneTracks: BrfRotKeyOut[][];
  rootTranslation: BrfTransKeyOut[];
}

export type BrfBodyPartOut =
  | { kind: "composite"; children: BrfBodyPartOut[] }
  | {
      kind: "sphere";
      radius: number;
      center: [number, number, number];
      flags: number;
    }
  | {
      kind: "capsule";
      radius: number;
      endA: [number, number, number];
      endB: [number, number, number];
      flags: number;
    }
  | {
      kind: "face";
      vertices: [number, number, number][];
      flags: number;
    }
  | {
      kind: "manifold";
      vertices: [number, number, number][];
      polygons: number[][];
    };

export interface BrfBodyOut {
  name: string;
  root: BrfBodyPartOut;
  partCount: number;
  polygonCount: number;
  bbox: BrfBbox | null;
}

// --- base64 little-endian decoders (atob works in browser and Node) --------

export function decodeBytes(b64: string | null | undefined): Uint8Array {
  if (!b64) return new Uint8Array(0);
  const bin = atob(b64.trim());
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

export function decodeF32(b64: string | null | undefined): Float32Array {
  const bytes = decodeBytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const out = new Float32Array(count);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  for (let i = 0; i < count; i++) out[i] = view.getFloat32(i * 4, true);
  return out;
}

export function decodeU32(b64: string | null | undefined): Uint32Array {
  const bytes = decodeBytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const out = new Uint32Array(count);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  for (let i = 0; i < count; i++) out[i] = view.getUint32(i * 4, true);
  return out;
}

export function decodeI32(b64: string | null | undefined): Int32Array {
  const bytes = decodeBytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const out = new Int32Array(count);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  for (let i = 0; i < count; i++) out[i] = view.getInt32(i * 4, true);
  return out;
}

// --- Base geometry ---------------------------------------------------------

export type ColorOrder = "rgba" | "bgra";

export interface MeshGeometryData {
  vertexCount: number;
  positions: Float32Array;
  normals: Float32Array;
  hasNormals: boolean;
  uvs: Float32Array | null;
  indices: Uint32Array;
  /** Number of triangles dropped because an index was out of range. */
  droppedTriangles: number;
  colors: Float32Array | null;
  colorWords: Uint32Array | null;
  tangents: Float32Array | null;
  posIndices: Int32Array | null;
}

/** Decode the base frame buffers once; geometry stays reusable across
 *  view-option toggles (wireframe/normals/material modes). */
export function decodeBaseGeometry(
  view: BrfMeshDetail | BrfMeshViewOut,
): MeshGeometryData {
  const positions = decodeF32(view.positions);
  if (positions.length === 0 || positions.length % 3 !== 0) {
    throw new Error("Mesh konum verisi boş/bozuk (positions).");
  }
  const vertexCount = positions.length / 3;

  const rawNormals = decodeF32(view.normals);
  const hasNormals = rawNormals.length === positions.length;
  const normals = hasNormals ? rawNormals : new Float32Array(positions.length);

  const rawUvs = decodeF32(view.uvs);
  const uvs =
    rawUvs.length >= vertexCount * 2
      ? rawUvs.slice(0, vertexCount * 2)
      : null;

  const rawIndices = decodeU32(view.indices);
  const kept: number[] = [];
  let droppedTriangles = 0;
  for (let i = 0; i + 2 < rawIndices.length; i += 3) {
    const a = rawIndices[i];
    const b = rawIndices[i + 1];
    const c = rawIndices[i + 2];
    if (a < vertexCount && b < vertexCount && c < vertexCount) {
      kept.push(a, b, c);
    } else {
      droppedTriangles += 1;
    }
  }
  if (rawIndices.length % 3 !== 0) droppedTriangles += 1;
  const indices = Uint32Array.from(kept);

  const colorWords = decodeU32(view.colors);
  const colors =
    colorWords.length === vertexCount
      ? expandColors(colorWords, "rgba")
      : null;

  const rawTangents = decodeF32(view.tangents);
  let tangents: Float32Array | null = null;
  if (rawTangents.length === vertexCount * 3) {
    tangents = rawTangents;
  } else if (rawTangents.length === vertexCount * 4) {
    tangents = new Float32Array(vertexCount * 3);
    for (let i = 0; i < vertexCount; i++) {
      tangents[i * 3] = rawTangents[i * 4];
      tangents[i * 3 + 1] = rawTangents[i * 4 + 1];
      tangents[i * 3 + 2] = rawTangents[i * 4 + 2];
    }
  }
  const posIndicesRaw = decodeI32(
    "posIndices" in view ? view.posIndices : null,
  );
  const posIndices =
    posIndicesRaw.length === vertexCount ? posIndicesRaw : null;

  return {
    vertexCount,
    positions,
    normals,
    hasNormals,
    uvs,
    indices,
    droppedTriangles,
    colors,
    colorWords: colorWords.length === vertexCount ? colorWords : null,
    tangents,
    posIndices,
  };
}

/** Expand raw per-vertex color words to RGBA floats. File order is R,G,B,A;
 *  `bgra` is the experimental OpenBRF/D3DCOLOR interpretation. */
export function expandColors(
  words: Uint32Array,
  order: ColorOrder,
): Float32Array {
  const out = new Float32Array(words.length * 4);
  for (let i = 0; i < words.length; i++) {
    const c = words[i];
    const b0 = c & 0xff;
    const b1 = (c >>> 8) & 0xff;
    const b2 = (c >>> 16) & 0xff;
    const b3 = (c >>> 24) & 0xff;
    if (order === "bgra") {
      out[i * 4] = b2 / 255;
      out[i * 4 + 1] = b1 / 255;
      out[i * 4 + 2] = b0 / 255;
    } else {
      out[i * 4] = b0 / 255;
      out[i * 4 + 1] = b1 / 255;
      out[i * 4 + 2] = b2 / 255;
    }
    out[i * 4 + 3] = b3 / 255;
  }
  return out;
}

// --- Morph / extra vertex frames -------------------------------------------

export function morphFrameCount(view: BrfMeshViewOut | BrfMeshDetail): number {
  const frames = (view as BrfMeshViewOut).extraFrames;
  return Array.isArray(frames) ? frames.length : 0;
}

/** Timing label of one morph timeline slot: 0 = base frame, n = extra[n-1]. */
export function morphFrameTime(
  view: BrfMeshViewOut | BrfMeshDetail,
  frameIndex: number,
): number | null {
  const frames = (view as BrfMeshViewOut).extraFrames;
  if (!Array.isArray(frames) || frameIndex <= 0 || frameIndex > frames.length) {
    return null;
  }
  return frames[frameIndex - 1].time;
}

/** Data-only warning when an extra frame's counts differ from the base mesh
 *  (real files always match; the viewer still shows valid entries). */
export function morphFrameWarning(
  view: BrfMeshViewOut,
  frameIndex: number,
): string | null {
  if (frameIndex <= 0 || frameIndex > view.extraFrames.length) return null;
  const f = view.extraFrames[frameIndex - 1];
  const posIdx = decodeI32(view.posIndices);
  let basePosCount = 0;
  for (let i = 0; i < posIdx.length; i++) {
    if (posIdx[i] + 1 > basePosCount) basePosCount = posIdx[i] + 1;
  }
  const parts: string[] = [];
  if (basePosCount > 0 && f.positionCount !== basePosCount) {
    parts.push(
      `Ek kare ${frameIndex}: konum sayısı ${f.positionCount}, taban ${basePosCount} ile uyuşmuyor; eksik konumlar tabandan alındı.`,
    );
  }
  if (f.normalCount !== view.vertexCount) {
    parts.push(
      `Ek kare ${frameIndex}: normal sayısı ${f.normalCount}, köşe sayısı ${view.vertexCount} ile uyuşmuyor; eksik normaller tabandan alındı.`,
    );
  }
  return parts.length > 0 ? parts.join(" ") : null;
}

export interface MorphArrays {
  frameIndex: number;
  positions: Float32Array;
  normals: Float32Array;
  valid: boolean;
}

/** Compute per-vertex positions/normals for a morph frame slot. Frame 0 (or
 *  an unavailable slot) returns copies of the base arrays. Out-of-range
 *  position/normal entries fall back to the base value instead of throwing. */
export function computeMorphArrays(
  base: MeshGeometryData,
  view: BrfMeshViewOut,
  frameIndex: number,
): MorphArrays {
  const copyBase = (): MorphArrays => ({
    frameIndex: 0,
    positions: new Float32Array(base.positions),
    normals: new Float32Array(base.normals),
    valid: false,
  });
  if (frameIndex <= 0 || frameIndex > view.extraFrames.length) return copyBase();
  const frame = view.extraFrames[frameIndex - 1];
  const fpos = decodeF32(frame.positions);
  const fnrm = decodeF32(frame.normals);
  if (fpos.length === 0) return copyBase();
  const positions = new Float32Array(base.positions.length);
  const normals = new Float32Array(base.normals.length);
  const posIdx = base.posIndices;
  const vc = base.vertexCount;
  for (let v = 0; v < vc; v++) {
    const pi = posIdx ? posIdx[v] : v;
    if (pi >= 0 && pi * 3 + 2 < fpos.length) {
      positions[v * 3] = fpos[pi * 3];
      positions[v * 3 + 1] = fpos[pi * 3 + 1];
      positions[v * 3 + 2] = fpos[pi * 3 + 2];
    } else {
      positions[v * 3] = base.positions[v * 3];
      positions[v * 3 + 1] = base.positions[v * 3 + 1];
      positions[v * 3 + 2] = base.positions[v * 3 + 2];
    }
    if (v * 3 + 2 < fnrm.length) {
      normals[v * 3] = fnrm[v * 3];
      normals[v * 3 + 1] = fnrm[v * 3 + 1];
      normals[v * 3 + 2] = fnrm[v * 3 + 2];
    } else {
      normals[v * 3] = base.normals[v * 3];
      normals[v * 3 + 1] = base.normals[v * 3 + 1];
      normals[v * 3 + 2] = base.normals[v * 3 + 2];
    }
  }
  return { frameIndex, positions, normals, valid: true };
}

// --- Skinning --------------------------------------------------------------

export interface SkinData {
  vertexCount: number;
  /** Four bone indices per vertex (unused slots are -1). */
  boneIndices: Int32Array;
  /** Four weights per vertex (unused slots are 0). */
  weights: Float32Array;
  /** Influences counted before trimming to the strongest four. */
  totalInfluences: number;
  dropped: number;
  unweighted: number;
}

/** Build per-vertex top-4 influences from the sparse per-bone groups. */
export function buildSkinData(view: BrfMeshViewOut): SkinData {
  const vc = view.vertexCount;
  const lists: { bone: number; weight: number }[][] = Array.from(
    { length: vc },
    () => [],
  );
  let totalInfluences = 0;
  for (const g of view.skinGroups ?? []) {
    const idx = decodeI32(g.vertexIndices);
    const w = decodeF32(g.weights);
    const n = Math.min(idx.length, w.length);
    for (let i = 0; i < n; i++) {
      const vi = idx[i];
      totalInfluences += 1;
      if (vi >= 0 && vi < vc) {
        lists[vi].push({ bone: g.boneId, weight: w[i] });
      }
    }
  }
  const boneIndices = new Int32Array(vc * 4).fill(-1);
  const weights = new Float32Array(vc * 4);
  let dropped = 0;
  let unweighted = 0;
  for (let v = 0; v < vc; v++) {
    const list = lists[v];
    if (list.length === 0) {
      unweighted += 1;
      continue;
    }
    list.sort((a, b) => Math.abs(b.weight) - Math.abs(a.weight));
    if (list.length > 4) dropped += list.length - 4;
    for (let k = 0; k < 4 && k < list.length; k++) {
      boneIndices[v * 4 + k] = list[k].bone;
      weights[v * 4 + k] = Number.isFinite(list[k].weight)
        ? list[k].weight
        : 0;
    }
  }
  return {
    vertexCount: vc,
    boneIndices,
    weights,
    totalInfluences,
    dropped,
    unweighted,
  };
}

// --- Quaternion / animation sampling ---------------------------------------

type Quat = [number, number, number, number];
const IDENTITY_QUAT: Quat = [0, 0, 0, 1];

function isFiniteQuat(q: readonly number[]): boolean {
  return (
    q.length >= 4 &&
    Number.isFinite(q[0]) &&
    Number.isFinite(q[1]) &&
    Number.isFinite(q[2]) &&
    Number.isFinite(q[3])
  );
}

export function quatNormalize(q: readonly number[]): Quat {
  if (!isFiniteQuat(q)) return [...IDENTITY_QUAT];
  const len = Math.hypot(q[0], q[1], q[2], q[3]);
  if (!(len > 1e-8)) return [...IDENTITY_QUAT];
  return [q[0] / len, q[1] / len, q[2] / len, q[3] / len];
}

export function quatSlerp(a: Quat, b: Quat, t: number): Quat {
  let [ax, ay, az, aw] = a;
  let [bx, by, bz, bw] = b;
  let dot = ax * bx + ay * by + az * bz + aw * bw;
  if (dot < 0) {
    bx = -bx;
    by = -by;
    bz = -bz;
    bw = -bw;
    dot = -dot;
  }
  if (dot > 0.9995) {
    return quatNormalize([
      ax + (bx - ax) * t,
      ay + (by - ay) * t,
      az + (bz - az) * t,
      aw + (bw - aw) * t,
    ]);
  }
  const clamped = Math.min(1, Math.max(-1, dot));
  const theta0 = Math.acos(clamped);
  const theta = theta0 * t;
  const sin0 = Math.sin(theta0);
  const s0 = Math.sin(theta0 - theta) / sin0;
  const s1 = Math.sin(theta) / sin0;
  return quatNormalize([
    ax * s0 + bx * s1,
    ay * s0 + by * s1,
    az * s0 + bz * s1,
    aw * s0 + bw * s1,
  ]);
}

/** Sample a sparse rotation track at an (integer or fractional) frame. */
export function sampleRotationTrack(
  keys: BrfRotKeyOut[],
  frame: number,
): Quat {
  if (keys.length === 0) return [...IDENTITY_QUAT];
  if (keys.length === 1 || frame <= keys[0].frame) {
    return quatNormalize(keys[0].quaternion);
  }
  const last = keys[keys.length - 1];
  if (frame >= last.frame) return quatNormalize(last.quaternion);
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (frame >= a.frame && frame <= b.frame) {
      if (b.frame === a.frame) return quatNormalize(b.quaternion);
      const t = (frame - a.frame) / (b.frame - a.frame);
      return quatSlerp(
        quatNormalize(a.quaternion),
        quatNormalize(b.quaternion),
        t,
      );
    }
  }
  return [...IDENTITY_QUAT];
}

export function sampleTranslationTrack(
  keys: BrfTransKeyOut[],
  frame: number,
): [number, number, number] {
  if (keys.length === 0) return [0, 0, 0];
  if (keys.length === 1 || frame <= keys[0].frame) {
    const t = keys[0].translation;
    return [t[0], t[1], t[2]];
  }
  const last = keys[keys.length - 1];
  if (frame >= last.frame) {
    const t = last.translation;
    return [t[0], t[1], t[2]];
  }
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (frame >= a.frame && frame <= b.frame) {
      const span = b.frame - a.frame;
      const t = span === 0 ? 0 : (frame - a.frame) / span;
      return [
        a.translation[0] + (b.translation[0] - a.translation[0]) * t,
        a.translation[1] + (b.translation[1] - a.translation[1]) * t,
        a.translation[2] + (b.translation[2] - a.translation[2]) * t,
      ];
    }
  }
  return [0, 0, 0];
}

export interface AnimationRange {
  minFrame: number;
  maxFrame: number;
  hasKeys: boolean;
}

export function animationFrameRange(
  anim: BrfAnimationOut | BrfAnimationInfoOut,
): AnimationRange {
  if ("minFrame" in anim) {
    const has =
      anim.minFrame !== null &&
      anim.maxFrame !== null &&
      anim.maxFrame >= anim.minFrame;
    return {
      minFrame: anim.minFrame ?? 0,
      maxFrame: anim.maxFrame ?? 0,
      hasKeys: has,
    };
  }
  let min = Infinity;
  let max = -Infinity;
  for (const track of anim.boneTracks) {
    for (const k of track) {
      if (Number.isFinite(k.frame)) {
        if (k.frame < min) min = k.frame;
        if (k.frame > max) max = k.frame;
      }
    }
  }
  for (const k of anim.rootTranslation) {
    if (Number.isFinite(k.frame)) {
      if (k.frame < min) min = k.frame;
      if (k.frame > max) max = k.frame;
    }
  }
  if (!Number.isFinite(min) || !Number.isFinite(max) || max < min) {
    return { minFrame: 0, maxFrame: 0, hasKeys: false };
  }
  return { minFrame: min, maxFrame: max, hasKeys: true };
}

export interface SampledPose {
  /** Per-bone local rotation (xyzw), identity for untracked bones. */
  quats: Float32Array;
  rootTranslation: [number, number, number];
}

/** Sample all bone tracks of an animation at `frame` for `boneCount` bones. */
export function sampleAnimationPose(
  anim: BrfAnimationOut,
  frame: number,
  boneCount: number,
): SampledPose {
  const quats = new Float32Array(boneCount * 4);
  for (let i = 0; i < boneCount; i++) {
    quats[i * 4 + 3] = 1;
  }
  const tracks = Math.min(boneCount, anim.boneTracks.length);
  for (let b = 0; b < tracks; b++) {
    const q = sampleRotationTrack(anim.boneTracks[b], frame);
    quats[b * 4] = q[0];
    quats[b * 4 + 1] = q[1];
    quats[b * 4 + 2] = q[2];
    quats[b * 4 + 3] = q[3];
  }
  return {
    quats,
    rootTranslation: sampleTranslationTrack(anim.rootTranslation, frame),
  };
}

// --- 4x4 column-major matrices ---------------------------------------------

export type Mat4 = Float32Array;

export function mat4Identity(): Mat4 {
  const m = new Float32Array(16);
  m[0] = 1;
  m[5] = 1;
  m[10] = 1;
  m[15] = 1;
  return m;
}

export function mat4Multiply(a: Mat4, b: Mat4): Mat4 {
  const o = new Float32Array(16);
  for (let col = 0; col < 4; col++) {
    for (let row = 0; row < 4; row++) {
      o[col * 4 + row] =
        a[0 * 4 + row] * b[col * 4 + 0] +
        a[1 * 4 + row] * b[col * 4 + 1] +
        a[2 * 4 + row] * b[col * 4 + 2] +
        a[3 * 4 + row] * b[col * 4 + 3];
    }
  }
  return o;
}

/** Local transform = T(translation) * R(quaternion). */
export function mat4FromQuatTranslation(
  q: Quat,
  t: readonly [number, number, number],
): Mat4 {
  const [x, y, z, w] = q;
  const x2 = x + x;
  const y2 = y + y;
  const z2 = z + z;
  const xx = x * x2;
  const xy = x * y2;
  const xz = x * z2;
  const yy = y * y2;
  const yz = y * z2;
  const zz = z * z2;
  const wx = w * x2;
  const wy = w * y2;
  const wz = w * z2;
  const m = new Float32Array(16);
  m[0] = 1 - (yy + zz);
  m[1] = xy + wz;
  m[2] = xz - wy;
  m[4] = xy - wz;
  m[5] = 1 - (xx + zz);
  m[6] = yz + wx;
  m[8] = xz + wy;
  m[9] = yz - wx;
  m[10] = 1 - (xx + yy);
  m[12] = t[0];
  m[13] = t[1];
  m[14] = t[2];
  m[15] = 1;
  return m;
}

/** Invert an affine column-major matrix (last row 0,0,0,1). Returns null
 *  when the 3x3 part is singular. */
export function mat4InvertAffine(m: Mat4): Mat4 | null {
  const a00 = m[0];
  const a01 = m[1];
  const a02 = m[2];
  const a10 = m[4];
  const a11 = m[5];
  const a12 = m[6];
  const a20 = m[8];
  const a21 = m[9];
  const a22 = m[10];
  const det =
    a00 * (a11 * a22 - a12 * a21) -
    a01 * (a10 * a22 - a12 * a20) +
    a02 * (a10 * a21 - a11 * a20);
  if (!Number.isFinite(det) || Math.abs(det) < 1e-12) return null;
  const invDet = 1 / det;
  const o = new Float32Array(16);
  o[0] = (a11 * a22 - a12 * a21) * invDet;
  o[1] = (a02 * a21 - a01 * a22) * invDet;
  o[2] = (a01 * a12 - a02 * a11) * invDet;
  o[4] = (a12 * a20 - a10 * a22) * invDet;
  o[5] = (a00 * a22 - a02 * a20) * invDet;
  o[6] = (a02 * a10 - a00 * a12) * invDet;
  o[8] = (a10 * a21 - a11 * a20) * invDet;
  o[9] = (a01 * a20 - a00 * a21) * invDet;
  o[10] = (a00 * a11 - a01 * a10) * invDet;
  const tx = m[12];
  const ty = m[13];
  const tz = m[14];
  o[12] = -(o[0] * tx + o[4] * ty + o[8] * tz);
  o[13] = -(o[1] * tx + o[5] * ty + o[9] * tz);
  o[14] = -(o[2] * tx + o[6] * ty + o[10] * tz);
  o[15] = 1;
  return o;
}

// --- Skeleton pose ---------------------------------------------------------

export interface SkeletonPose {
  boneCount: number;
  /** World joint positions (one xyz per bone) in BRF space. */
  positions: Float32Array;
  /** World matrices, 16 floats per bone. */
  world: Float32Array;
  /** `world * inverse(restWorld)` per bone when animated; null at rest. */
  skin: Float32Array | null;
  valid: boolean;
}

/** Compute world joint transforms for a skeleton, optionally posed by local
 *  quaternions + a root translation. Invalid parents/cycles are treated as
 *  roots; rest inverse matrices are always computed for skinning. */
export function computeSkeletonPose(
  skel: BrfSkeletonOut,
  localQuats: Float32Array | null,
  rootTranslation: [number, number, number] | null,
): SkeletonPose {
  const n = skel.bones.length;
  const world: Mat4[] = new Array(n);
  const rest: Mat4[] = new Array(n);
  const state = new Uint8Array(n); // 0 unvisited, 1 visiting, 2 done
  let valid = n > 0;
  const identity = mat4Identity();

  const resolve = (i: number): Mat4 => {
    if (state[i] === 2) return world[i];
    if (state[i] === 1) {
      // Cycle: break it by treating the repeated bone as this parent's root.
      valid = false;
      return identity;
    }
    state[i] = 1;
    const b = skel.bones[i];
    const translation: [number, number, number] = [
      finite(b.translation[0]),
      finite(b.translation[1]),
      finite(b.translation[2]),
    ];
    let q: Quat = [...IDENTITY_QUAT];
    if (localQuats && localQuats.length >= (i + 1) * 4) {
      q = quatNormalize([
        localQuats[i * 4],
        localQuats[i * 4 + 1],
        localQuats[i * 4 + 2],
        localQuats[i * 4 + 3],
      ]);
    }
    if (i === 0 && rootTranslation) {
      translation[0] += finite(rootTranslation[0]);
      translation[1] += finite(rootTranslation[1]);
      translation[2] += finite(rootTranslation[2]);
    }
    const p = b.parent;
    let parentWorld = identity;
    if (p >= 0 && p < n && p !== i) {
      parentWorld = resolve(p);
    } else if (p !== -1) {
      valid = false;
    }
    world[i] = mat4Multiply(
      parentWorld,
      mat4FromQuatTranslation(q, translation),
    );
    // Rest world uses identity rotation + rest translation.
    const restParent =
      p >= 0 && p < n && p !== i ? (rest[p] ?? identity) : identity;
    rest[i] = mat4Multiply(
      restParent,
      mat4FromQuatTranslation(IDENTITY_QUAT, [
        finite(b.translation[0]),
        finite(b.translation[1]),
        finite(b.translation[2]),
      ]),
    );
    state[i] = 2;
    return world[i];
  };

  for (let i = 0; i < n; i++) resolve(i);

  const pos = new Float32Array(n * 3);
  const worldOut = new Float32Array(n * 16);
  const skin = new Float32Array(n * 16);
  const animated = localQuats !== null || rootTranslation !== null;
  for (let i = 0; i < n; i++) {
    const w = world[i] ?? identity;
    const r = rest[i] ?? identity;
    worldOut.set(w, i * 16);
    pos[i * 3] = w[12];
    pos[i * 3 + 1] = w[13];
    pos[i * 3 + 2] = w[14];
    const rInv = mat4InvertAffine(r);
    const s =
      rInv && animated ? mat4Multiply(w, rInv) : mat4Identity();
    skin.set(s, i * 16);
  }
  return {
    boneCount: n,
    positions: pos,
    world: worldOut,
    skin: animated ? skin : null,
    valid,
  };
}

function finite(v: number): number {
  return Number.isFinite(v) ? v : 0;
}

/** CPU skin a base position array using per-bone skin matrices. Vertices
 *  without usable influences or a finite result keep their base position. */
export function skinPositions(
  base: Float32Array,
  skin: SkinData,
  skinMatrices: Float32Array,
  boneCount: number,
): Float32Array {
  const vc = Math.floor(base.length / 3);
  const out = new Float32Array(vc * 3);
  for (let v = 0; v < vc; v++) {
    const px = base[v * 3];
    const py = base[v * 3 + 1];
    const pz = base[v * 3 + 2];
    let rx = 0;
    let ry = 0;
    let rz = 0;
    let total = 0;
    for (let k = 0; k < 4; k++) {
      const b = skin.boneIndices[v * 4 + k];
      const w = skin.weights[v * 4 + k];
      if (b < 0 || b >= boneCount || w === 0) continue;
      const m = b * 16;
      const x =
        skinMatrices[m] * px +
        skinMatrices[m + 4] * py +
        skinMatrices[m + 8] * pz +
        skinMatrices[m + 12];
      const y =
        skinMatrices[m + 1] * px +
        skinMatrices[m + 5] * py +
        skinMatrices[m + 9] * pz +
        skinMatrices[m + 13];
      const z =
        skinMatrices[m + 2] * px +
        skinMatrices[m + 6] * py +
        skinMatrices[m + 10] * pz +
        skinMatrices[m + 14];
      rx += x * w;
      ry += y * w;
      rz += z * w;
      total += w;
    }
    if (Math.abs(total) > 1e-6) {
      const ax = rx / total;
      const ay = ry / total;
      const az = rz / total;
      if (Number.isFinite(ax) && Number.isFinite(ay) && Number.isFinite(az)) {
        out[v * 3] = ax;
        out[v * 3 + 1] = ay;
        out[v * 3 + 2] = az;
        continue;
      }
    }
    out[v * 3] = px;
    out[v * 3 + 1] = py;
    out[v * 3 + 2] = pz;
  }
  return out;
}

// --- Overlay geometry builders ---------------------------------------------

export interface NormalLines {
  positions: Float32Array;
  segmentCount: number;
  sampled: number;
  total: number;
}

/** Build normal-vector line segments; large meshes are sampled evenly so a
 *  multi-million-triangle mesh cannot freeze the renderer. */
export function buildNormalLines(
  positions: Float32Array,
  normals: Float32Array,
  scale: number,
  maxSegments = 20000,
): NormalLines {
  const vc = Math.floor(Math.min(positions.length, normals.length) / 3);
  if (vc === 0 || !(scale > 0)) {
    return { positions: new Float32Array(0), segmentCount: 0, sampled: 0, total: vc };
  }
  const stride = Math.max(1, Math.ceil(vc / Math.max(1, maxSegments)));
  const sampled = Math.ceil(vc / stride);
  const out = new Float32Array(sampled * 6);
  let o = 0;
  for (let v = 0; v < vc; v += stride) {
    const px = positions[v * 3];
    const py = positions[v * 3 + 1];
    const pz = positions[v * 3 + 2];
    let nx = normals[v * 3];
    let ny = normals[v * 3 + 1];
    let nz = normals[v * 3 + 2];
    const len = Math.hypot(nx, ny, nz);
    if (!(len > 1e-8) || !Number.isFinite(len)) {
      nx = 0;
      ny = 0;
      nz = 1;
    } else {
      nx /= len;
      ny /= len;
      nz /= len;
    }
    out[o++] = px;
    out[o++] = py;
    out[o++] = pz;
    out[o++] = px + nx * scale;
    out[o++] = py + ny * scale;
    out[o++] = pz + nz * scale;
  }
  return { positions: out, segmentCount: sampled, sampled, total: vc };
}

export interface BodyLines {
  positions: Float32Array;
  segmentCount: number;
  truncated: boolean;
}

function sub(a: [number, number, number], b: [number, number, number]): [number, number, number] {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}
function cross(a: [number, number, number], b: [number, number, number]): [number, number, number] {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}
function norm(a: [number, number, number]): [number, number, number] {
  const l = Math.hypot(a[0], a[1], a[2]);
  if (!(l > 1e-8)) return [1, 0, 0];
  return [a[0] / l, a[1] / l, a[2] / l];
}

/** Convert collision bodies into wireframe line segments for the X-ray
 *  overlay (sphere circles, capsule cylinder + rings, face/manifold loops). */
export function buildBodyLines(
  bodies: BrfBodyOut[],
  maxSegments = 200000,
): BodyLines {
  const out: number[] = [];
  let segments = 0;
  let truncated = false;
  const pushSeg = (
    a: [number, number, number],
    b: [number, number, number],
  ): void => {
    if (segments >= maxSegments) {
      truncated = true;
      return;
    }
    out.push(a[0], a[1], a[2], b[0], b[1], b[2]);
    segments += 1;
  };
  const pushCircle = (
    center: [number, number, number],
    u: [number, number, number],
    v: [number, number, number],
    radius: number,
    steps = 16,
  ): void => {
    if (!(radius > 0) || !Number.isFinite(radius)) return;
    let prev: [number, number, number] | null = null;
    for (let i = 0; i <= steps; i++) {
      const a = (i / steps) * Math.PI * 2;
      const c: [number, number, number] = [
        center[0] + (u[0] * Math.cos(a) + v[0] * Math.sin(a)) * radius,
        center[1] + (u[1] * Math.cos(a) + v[1] * Math.sin(a)) * radius,
        center[2] + (u[2] * Math.cos(a) + v[2] * Math.sin(a)) * radius,
      ];
      if (prev) pushSeg(prev, c);
      prev = c;
    }
  };
  const visit = (part: BrfBodyPartOut): void => {
    if (!part || typeof part !== "object") return;
    switch (part.kind) {
      case "composite":
        for (const child of part.children ?? []) visit(child);
        break;
      case "sphere": {
        const c = part.center;
        const r = part.radius;
        if (!c.every(Number.isFinite) || !Number.isFinite(r)) break;
        pushCircle(c, [1, 0, 0], [0, 1, 0], r);
        pushCircle(c, [1, 0, 0], [0, 0, 1], r);
        pushCircle(c, [0, 1, 0], [0, 0, 1], r);
        break;
      }
      case "capsule": {
        const a = part.endA;
        const b = part.endB;
        const r = part.radius;
        if (!a.every(Number.isFinite) || !b.every(Number.isFinite) || !Number.isFinite(r)) break;
        pushSeg(a, b);
        const axis = norm(sub(b, a));
        const helper: [number, number, number] =
          Math.abs(axis[0]) < 0.9 ? [1, 0, 0] : [0, 1, 0];
        const u = norm(cross(axis, helper));
        const v = norm(cross(axis, u));
        pushCircle(a, u, v, r, 12);
        pushCircle(b, u, v, r, 12);
        for (let k = 0; k < 4; k++) {
          const ang = (k / 4) * Math.PI * 2;
          const off: [number, number, number] = [
            (u[0] * Math.cos(ang) + v[0] * Math.sin(ang)) * r,
            (u[1] * Math.cos(ang) + v[1] * Math.sin(ang)) * r,
            (u[2] * Math.cos(ang) + v[2] * Math.sin(ang)) * r,
          ];
          pushSeg(
            [a[0] + off[0], a[1] + off[1], a[2] + off[2]],
            [b[0] + off[0], b[1] + off[1], b[2] + off[2]],
          );
        }
        break;
      }
      case "face": {
        const vs = part.vertices ?? [];
        for (let i = 0; i < vs.length; i++) {
          const p = vs[i];
          const q = vs[(i + 1) % vs.length];
          if (p && q && p.every(Number.isFinite) && q.every(Number.isFinite)) {
            pushSeg(p, q);
          }
        }
        break;
      }
      case "manifold": {
        const vs = part.vertices ?? [];
        for (const poly of part.polygons ?? []) {
          if (!poly || poly.length < 2) continue;
          for (let i = 0; i < poly.length; i++) {
            const a = vs[poly[i]];
            const b = vs[poly[(i + 1) % poly.length]];
            if (a && b && a.every(Number.isFinite) && b.every(Number.isFinite)) {
              pushSeg(a, b);
            }
          }
          if (truncated) break;
        }
        break;
      }
      default:
        break;
    }
  };
  for (const body of bodies) {
    if (truncated) break;
    visit(body.root);
  }
  return {
    positions: Float32Array.from(out),
    segmentCount: segments,
    truncated,
  };
}

// --- Material flags --------------------------------------------------------

export interface DecodedMaterialFlags {
  noFog: boolean;
  noLighting: boolean;
  dontBlockLight: boolean;
  noZWrite: boolean;
  noDepthTest: boolean;
  specularEnable: boolean;
  uniformLighting: boolean;
  autoNormalizeNormals: boolean;
  renderFirst: boolean;
  originAtCamera: boolean;
  combineMeshes: boolean;
  warbandCombineLowPolyMeshes: boolean;
  invertBumpmap: boolean;
  transparency: number;
  alphaTest: number;
  renderOrder: number;
  otherBits: number;
}

const MATERIAL_FLAGS_KNOWN_MASK = 0x1f0f3fff;

/** Mirror of S22 `brf_model::decode_material_flags` on the frontend. */
export function decodeMaterialFlags(flags: number): DecodedMaterialFlags {
  const f = flags >>> 0;
  const rawOrder = (f >>> 24) & 0x0f;
  return {
    noFog: (f & 0x0001) !== 0,
    noLighting: (f & 0x0002) !== 0,
    dontBlockLight: (f & 0x0004) !== 0,
    noZWrite: (f & 0x0008) !== 0,
    noDepthTest: (f & 0x0010) !== 0,
    specularEnable: (f & 0x0020) !== 0,
    uniformLighting: (f & 0x0040) !== 0,
    autoNormalizeNormals: (f & 0x0800) !== 0,
    renderFirst: (f & 0x0001_0000) !== 0,
    originAtCamera: (f & 0x0002_0000) !== 0,
    combineMeshes: (f & 0x0004_0000) !== 0,
    warbandCombineLowPolyMeshes: (f & 0x0008_0000) !== 0,
    invertBumpmap: (f & 0x1000_0000) !== 0,
    transparency: (f >>> 8) & 0x7,
    alphaTest: (f >>> 12) & 0x3,
    renderOrder: rawOrder > 7 ? rawOrder - 16 : rawOrder,
    otherBits: (f & ~MATERIAL_FLAGS_KNOWN_MASK) >>> 0,
  };
}

export function materialTransparencyLabel(mode: number): string {
  switch (mode) {
    case 0:
      return "opak";
    case 1:
      return "alfa karışımı";
    case 2:
      return "eklemeli alfa";
    case 3:
      return "çarpma";
    case 4:
      return "eklemeli (alfasız)";
    case 7:
      return "otomatik";
    default:
      return `bilinmeyen (${mode})`;
  }
}

// --- LOD grouping ----------------------------------------------------------

export interface LodInfo {
  base: string;
  level: number;
}

export function parseLodName(name: string): LodInfo | null {
  const m = /^(.*)\.lod(\d+)$/i.exec(name);
  if (!m) return null;
  return { base: m[1], level: Number(m[2]) };
}

export function collectLodLevels(names: string[]): number[] {
  const levels = new Set<number>();
  for (const n of names) {
    const info = parseLodName(n);
    if (info) levels.add(info.level);
  }
  return [...levels].sort((a, b) => a - b);
}

/** Sibling LOD names for the same base mesh (including `name` itself). */
export function lodVariantsFor(name: string, allNames: string[]): string[] {
  const base = parseLodName(name)?.base ?? name;
  const lowerBase = base.toLowerCase();
  const out: string[] = [];
  for (const n of allNames) {
    const info = parseLodName(n);
    const nBase = info ? info.base.toLowerCase() : n.toLowerCase();
    if (nBase === lowerBase) out.push(n);
  }
  return out;
}

export interface LodSelectionResult {
  names: string[];
  missing: string[];
}

/** Map the selected mesh names through the LOD selector. `auto` keeps the
 *  selection as-is (the viewport combines every selected mesh); `all`
 *  expands each selected base to every `.lodN` variant (base first, then
 *  ascending level); a numeric level swaps each mesh for `<base>.lodN` when
 *  that variant exists. */
export function resolveLodSelection(
  selected: string[],
  mode: "auto" | "all" | number,
  allNames: string[],
): LodSelectionResult {
  if (mode === "auto" || selected.length === 0) {
    return { names: [...selected], missing: [] };
  }
  if (mode === "all") {
    const out: string[] = [];
    const seen = new Set<string>();
    for (const sel of selected) {
      const base = parseLodName(sel)?.base ?? sel;
      const variants = lodVariantsFor(base, allNames);
      const list = variants.length > 0 ? variants : [sel];
      const sorted = [...list].sort((a, b) => {
        const la = parseLodName(a);
        const lb = parseLodName(b);
        const ka = la ? la.level : -1;
        const kb = lb ? lb.level : -1;
        if (ka !== kb) return ka - kb;
        return a.localeCompare(b);
      });
      // Selected mesh first, then its other variants.
      if (sorted.includes(sel)) {
        sorted.splice(sorted.indexOf(sel), 1);
        sorted.unshift(sel);
      }
      for (const n of sorted) {
        const key = n.toLowerCase();
        if (!seen.has(key)) {
          seen.add(key);
          out.push(n);
        }
      }
    }
    return { names: out, missing: [] };
  }
  const byLower = new Map<string, string>();
  for (const n of allNames) {
    const key = n.toLowerCase();
    if (!byLower.has(key)) byLower.set(key, n);
  }
  const names: string[] = [];
  const missing: string[] = [];
  const suffix = `.lod${mode}`.toLowerCase();
  for (const sel of selected) {
    const base = parseLodName(sel)?.base ?? sel;
    const found = byLower.get((base + suffix).toLowerCase());
    if (found) {
      names.push(found);
    } else {
      names.push(sel);
      missing.push(base);
    }
  }
  return { names, missing };
}

/** Group mesh summaries by LOD base for the list badges. */
export interface LodGroupSummary {
  base: string;
  levels: { name: string; level: number | null }[];
  maxLevel: number;
}

export function summarizeLodGroups(meshes: BrfMeshSummary[]): LodGroupSummary[] {
  const map = new Map<string, LodGroupSummary>();
  for (const m of meshes) {
    const info = parseLodName(m.name);
    const base = info ? info.base : m.name;
    const key = base.toLowerCase();
    let g = map.get(key);
    if (!g) {
      g = { base, levels: [], maxLevel: 0 };
      map.set(key, g);
    }
    g.levels.push({ name: m.name, level: info ? info.level : null });
    if (info && info.level > g.maxLevel) g.maxLevel = info.level;
  }
  return [...map.values()];
}

// --- Error / diagnostics mapping -------------------------------------------

/** Turn backend/parser errors into a plain Turkish message while keeping the
 *  technical detail appended (so unknown sections are named explicitly). */
export function describeBrfError(error: unknown): string {
  const raw =
    typeof error === "string"
      ? error
      : error instanceof Error
        ? error.message
        : String(error);
  const text = raw.trim();
  const unknownSection = /unknown BRF section tag `([^`]*)`/i.exec(text);
  if (unknownSection) {
    return `Bilinmeyen bölüm \`${unknownSection[1]}\`: bu bölüm atlanamaz (bölümlerin uzunluk alanı yok). Dosya bozuk ya da bu sürümde desteklenmeyen bir özellik (ör. WSE2) içeriyor. Ayrıntı: ${text}`;
  }
  const unknownBody = /unknown BRF body type `([^`]*)`/i.exec(text);
  if (unknownBody) {
    return `Bilinmeyen çarpışma gövdesi türü \`${unknownBody[1]}\`: dosya bozuk ya da desteklenmeyen bir sürüm. Ayrıntı: ${text}`;
  }
  if (/exceeds the .*BRF limit/i.test(text)) {
    return `Dosya çok büyük: 256 MB BRF sınırı aşıldı. Ayrıntı: ${text}`;
  }
  if (/truncated BRF/i.test(text)) {
    return `Dosya kesilmiş (eksik veri): BRF beklenenden kısa. Ayrıntı: ${text}`;
  }
  if (/unsupported legacy or corrupt skeleton bone record/i.test(text)) {
    return `İskelet kemiği kaydı bozuk ya da çok eski (desteklenmeyen) biçimde. Ayrıntı: ${text}`;
  }
  if (/Command\s+\S+\s+not found/i.test(text)) {
    return `Bu backend sürümünde ilgili 3B komutu yok (eski backend). Ayrıntı: ${text}`;
  }
  if (/invalid BRF/i.test(text)) {
    return `Geçersiz BRF: ${text.replace(/^.*?invalid BRF:\s*/i, "")} (Ayrıntı: ${text})`;
  }
  if (
    /no such file|os error 2|cannot find the file|bulunamadı|sistem belirtilen/i.test(
      text,
    )
  ) {
    return `Dosya bulunamadı ya da okunamadı: ${text}`;
  }
  return `BRF okunamadı: ${text}`;
}

/** Checkerboard RGBA data (missing-texture fallback; no external image). */
export function buildCheckerPattern(
  size = 128,
  cells = 8,
): Uint8Array {
  const out = new Uint8Array(size * size * 4);
  const cell = Math.max(1, Math.floor(size / cells));
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const checker = (Math.floor(x / cell) + Math.floor(y / cell)) % 2 === 0;
      const i = (y * size + x) * 4;
      if (checker) {
        out[i] = 188;
        out[i + 1] = 158;
        out[i + 2] = 110;
      } else {
        out[i] = 70;
        out[i + 1] = 66;
        out[i + 2] = 74;
      }
      out[i + 3] = 255;
    }
  }
  return out;
}
