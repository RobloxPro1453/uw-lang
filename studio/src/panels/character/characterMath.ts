// Pure skeleton / animation / rigid-binding math for the S27 character
// preview. No DOM and no runtime three.js: everything below is unit-testable
// under plain Node (`characterMath.test.ts`).
//
// BRF skeleton conventions used here (verified against Native CommonRes data
// during S27 with the lossless model; S26's viewer left this open):
// - A bone's rest local rotation is the 3x3 matrix whose columns are the
//   three stored axis vectors in raw file order: DTO `axisX`, `axisZ`,
//   `axisY` (BrfBoneOut names preserve the file's `axis_x`, `axis_z`,
//   `axis_y` field order).
// - Rest world: parentWorld * T(translation) * R_rest.
// - Animation keys are absolute local orientations (xyzw quaternions) that
//   replace the bone's rest rotation; the root translation track shifts the
//   root bone translation. Untracked bones keep their rest orientation.
// - Rigid gear meshes (helmets, hair, gloves, hands, weapons, shields, bows)
//   are authored in bone-local coordinates. We bake them into rest-model
//   space once (`restWorld * p`) and then bind them with weight 1: the same
//   `world * inverse(restWorld)` skin matrix moves them with their bone.
//
// Quaternion order is still an in-game verification item (CHECKUP): the
// preview is a modelling aid, not engine output.

import type { BrfBoneOut, BrfSkeletonOut } from "../model3d/viewerMath.ts";
import {
  animationFrameRange,
  decodeBaseGeometry,
  mat4FromQuatTranslation,
  mat4Identity,
  mat4InvertAffine,
  mat4Multiply,
  sampleRotationTrack,
  sampleTranslationTrack,
  type AnimationRange,
  type BrfAnimationOut,
  type BrfMeshViewOut,
  type Mat4,
  type MeshGeometryData,
  type SkeletonPose,
  type SkinData,
} from "../model3d/viewerMath.ts";

export type { AnimationRange, BrfAnimationOut, BrfMeshViewOut, Mat4, MeshGeometryData, SkeletonPose, SkinData };
export { animationFrameRange, decodeBaseGeometry };

/** Row-major 3x3 matrix. */
export type Mat3 = [number, number, number, number, number, number, number, number, number];

export const MAT3_IDENTITY: Mat3 = [1, 0, 0, 0, 1, 0, 0, 0, 1];

function finiteOr(v: number, fallback: number): number {
  return Number.isFinite(v) ? v : fallback;
}

/** Rest local rotation from the stored axis vectors (columns = axisX, axisZ,
 * axisY in that order — see the header note). */
export function restRotationOfBone(bone: BrfBoneOut): Mat3 {
  const x = bone.axisX;
  const v2 = bone.axisZ;
  const v3 = bone.axisY;
  return [
    finiteOr(x[0], 1),
    finiteOr(v2[0], 0),
    finiteOr(v3[0], 0),
    finiteOr(x[1], 0),
    finiteOr(v2[1], 1),
    finiteOr(v3[1], 0),
    finiteOr(x[2], 0),
    finiteOr(v2[2], 0),
    finiteOr(v3[2], 1),
  ];
}

export function mat4FromMat3Translation(m: Mat3, t: readonly [number, number, number]): Mat4 {
  const out = new Float32Array(16);
  out[0] = m[0];
  out[1] = m[3];
  out[2] = m[6];
  out[4] = m[1];
  out[5] = m[4];
  out[6] = m[7];
  out[8] = m[2];
  out[9] = m[5];
  out[10] = m[8];
  out[12] = finiteOr(t[0], 0);
  out[13] = finiteOr(t[1], 0);
  out[14] = finiteOr(t[2], 0);
  out[15] = 1;
  return out;
}

/** Quaternion (xyzw) from a row-major 3x3 rotation matrix; identity when the
 * input is degenerate. */
export function quatFromMat3(m: Mat3): [number, number, number, number] {
  const m00 = m[0];
  const m01 = m[1];
  const m02 = m[2];
  const m10 = m[3];
  const m11 = m[4];
  const m12 = m[5];
  const m20 = m[6];
  const m21 = m[7];
  const m22 = m[8];
  const trace = m00 + m11 + m22;
  let x = 0;
  let y = 0;
  let z = 0;
  let w = 1;
  if (trace > 0) {
    const s = Math.sqrt(trace + 1) * 2;
    w = 0.25 * s;
    x = (m21 - m12) / s;
    y = (m02 - m20) / s;
    z = (m10 - m01) / s;
  } else if (m00 > m11 && m00 > m22) {
    const s = Math.sqrt(Math.max(0, 1 + m00 - m11 - m22)) * 2;
    w = (m21 - m12) / s;
    x = 0.25 * s;
    y = (m01 + m10) / s;
    z = (m02 + m20) / s;
  } else if (m11 > m22) {
    const s = Math.sqrt(Math.max(0, 1 + m11 - m00 - m22)) * 2;
    w = (m02 - m20) / s;
    x = (m01 + m10) / s;
    y = 0.25 * s;
    z = (m12 + m21) / s;
  } else {
    const s = Math.sqrt(Math.max(0, 1 + m22 - m00 - m11)) * 2;
    w = (m10 - m01) / s;
    x = (m02 + m20) / s;
    y = (m12 + m21) / s;
    z = 0.25 * s;
  }
  if (![x, y, z, w].every(Number.isFinite)) return [0, 0, 0, 1];
  const len = Math.hypot(x, y, z, w);
  if (!(len > 1e-8)) return [0, 0, 0, 1];
  return [x / len, y / len, z / len, w / len];
}

// --- bone roles ------------------------------------------------------------

const BONE_ALIASES: Record<string, string[]> = {
  "hand.L": ["hand.L", "hand_l", "handL", "hand.left"],
  "hand.R": ["hand.R", "hand_r", "handR", "hand.right"],
  "item.L": ["item.L", "item_l", "itemL", "item.left"],
  "item.R": ["item.R", "item_r", "itemR", "item.right"],
  "calf.L": ["calf.L", "calf_l", "calfL"],
  "calf.R": ["calf.R", "calf_r", "calfR"],
  "foot.L": ["foot.L", "foot_l", "footL"],
  "foot.R": ["foot.R", "foot_r", "footR"],
  "forearm.L": ["forearm.L", "forearm_l", "forearmL"],
  "forearm.R": ["forearm.R", "forearm_r", "forearmR"],
  head: ["head"],
};

const BONE_FALLBACKS: Record<string, string[]> = {
  "item.L": ["hand.L", "forearm.L"],
  "item.R": ["hand.R", "forearm.R"],
  "hand.L": ["forearm.L"],
  "hand.R": ["forearm.R"],
  "calf.L": ["thigh.L", "root"],
  "calf.R": ["thigh.R", "root"],
  "foot.L": ["calf.L", "root"],
  "foot.R": ["calf.R", "root"],
  head: ["root"],
  root: [],
};

export interface BoneResolution {
  index: number;
  /** Bone name actually used from the skeleton. */
  matchedName: string;
  /** Requested role was missing; a fallback bone was used. */
  fallbackFrom: string | null;
}

function rootBoneIndex(skeleton: BrfSkeletonOut): number {
  const idx = skeleton.bones.findIndex((b) => b.parent < 0);
  return idx >= 0 ? idx : skeleton.bones.length > 0 ? 0 : -1;
}

function exactBoneIndex(skeleton: BrfSkeletonOut, role: string): number {
  if (role === "root") return rootBoneIndex(skeleton);
  const aliases = BONE_ALIASES[role] ?? [role];
  const lower = skeleton.bones.map((b) => b.name.toLowerCase());
  for (const want of aliases) {
    const i = lower.indexOf(want.toLowerCase());
    if (i >= 0) return i;
  }
  // Mod skeletons sometimes use another separator (e.g. hand-L / handR).
  const norm = (s: string) => s.toLowerCase().replace(/[-_.\s]/g, "");
  for (const want of aliases) {
    const w = norm(want);
    const i = lower.findIndex((n) => norm(n) === w);
    if (i >= 0) return i;
  }
  return -1;
}

/** Resolve a semantic bone role ("head", "hand.L", "item.R", "calf.L", ...)
 * against the skeleton's real bone names. Missing roles walk a short fallback
 * chain (item.R -> hand.R -> forearm.R -> root) and report that a fallback
 * was used so the UI can warn instead of silently mis-attaching. */
export function resolveBoneIndex(skeleton: BrfSkeletonOut, role: string): BoneResolution | null {
  if (skeleton.bones.length === 0) return null;
  const chain = [role, ...(BONE_FALLBACKS[role] ?? [])];
  for (let c = 0; c < chain.length; c++) {
    const idx = exactBoneIndex(skeleton, chain[c]);
    if (idx >= 0) {
      return {
        index: idx,
        matchedName: skeleton.bones[idx].name,
        fallbackFrom: c === 0 ? null : role,
      };
    }
  }
  return null;
}

// --- rest pose and FK ------------------------------------------------------

export interface SkeletonRest {
  boneCount: number;
  world: Mat4[];
  rotations: Mat3[];
  translations: [number, number, number][];
  valid: boolean;
}

export function computeSkeletonRest(skeleton: BrfSkeletonOut): SkeletonRest {
  const n = skeleton.bones.length;
  const world: Array<Mat4 | null> = new Array(n).fill(null);
  const rotations: Mat3[] = new Array(n);
  const translations: Array<[number, number, number]> = new Array(n);
  const state = new Uint8Array(n);
  let valid = n > 0;
  const identity = mat4Identity();

  const resolve = (i: number, guard: number): Mat4 => {
    if (world[i]) return world[i] as Mat4;
    if (state[i] === 1 || guard > n + 2) {
      valid = false;
      return identity;
    }
    state[i] = 1;
    const b = skeleton.bones[i];
    const rot = restRotationOfBone(b);
    const t: [number, number, number] = [
      finiteOr(b.translation[0], 0),
      finiteOr(b.translation[1], 0),
      finiteOr(b.translation[2], 0),
    ];
    rotations[i] = rot;
    translations[i] = t;
    const p = b.parent;
    let parentWorld = identity;
    if (p >= 0 && p < n && p !== i) {
      parentWorld = resolve(p, guard + 1);
    } else if (p !== -1) {
      valid = false;
    }
    const m = mat4Multiply(parentWorld, mat4FromMat3Translation(rot, t));
    world[i] = m;
    state[i] = 2;
    return m;
  };

  for (let i = 0; i < n; i++) resolve(i, 0);
  return {
    boneCount: n,
    world: world.map((w) => w ?? identity),
    rotations,
    translations,
    valid,
  };
}

function sampleTrackQuat(track: BrfAnimationOut["boneTracks"][number], frame: number): [number, number, number, number] {
  return sampleRotationTrack(track, frame);
}

/** Forward kinematics for one skeleton at `frame` of `anim` (or the rest
 * pose when `anim` is null). The returned pose always carries non-null
 * `skin = world * inverse(restWorld)` matrices, so rigid weight-1 meshes
 * baked in rest-model space follow their bone even in the rest pose. */
export function computeCharacterPose(
  skeleton: BrfSkeletonOut,
  anim: BrfAnimationOut | null,
  frame: number,
  rest?: SkeletonRest,
): SkeletonPose {
  const r = rest ?? computeSkeletonRest(skeleton);
  const n = skeleton.bones.length;
  const world: Array<Mat4 | null> = new Array(n).fill(null);
  const state = new Uint8Array(n);
  let valid = r.valid;
  const identity = mat4Identity();
  const rootOffset: [number, number, number] =
    anim && anim.rootTranslation.length > 0
      ? sampleTranslationTrack(anim.rootTranslation, frame)
      : [0, 0, 0];
  const rootIndex = rootBoneIndex(skeleton);

  const resolve = (i: number, guard: number): Mat4 => {
    if (world[i]) return world[i] as Mat4;
    if (state[i] === 1 || guard > n + 2) {
      valid = false;
      return identity;
    }
    state[i] = 1;
    const b = skeleton.bones[i];
    let q: [number, number, number, number];
    const track = anim?.boneTracks[i];
    if (track && track.length > 0) {
      q = sampleTrackQuat(track, frame);
    } else {
      q = quatFromMat3(r.rotations[i] ?? MAT3_IDENTITY);
    }
    const base = r.translations[i] ?? [0, 0, 0];
    const t: [number, number, number] = [
      base[0] + (i === rootIndex ? rootOffset[0] : 0),
      base[1] + (i === rootIndex ? rootOffset[1] : 0),
      base[2] + (i === rootIndex ? rootOffset[2] : 0),
    ];
    const p = b.parent;
    let parentWorld = identity;
    if (p >= 0 && p < n && p !== i) {
      parentWorld = resolve(p, guard + 1);
    } else if (p !== -1) {
      valid = false;
    }
    const m = mat4Multiply(parentWorld, mat4FromQuatTranslation(q, t));
    world[i] = m;
    state[i] = 2;
    return m;
  };

  for (let i = 0; i < n; i++) resolve(i, 0);

  const positions = new Float32Array(n * 3);
  const worldOut = new Float32Array(n * 16);
  const skin = new Float32Array(n * 16);
  for (let i = 0; i < n; i++) {
    const w = world[i] ?? identity;
    worldOut.set(w, i * 16);
    positions[i * 3] = w[12];
    positions[i * 3 + 1] = w[13];
    positions[i * 3 + 2] = w[14];
    const inv = mat4InvertAffine(r.world[i] ?? identity);
    skin.set(inv ? mat4Multiply(w, inv) : identity, i * 16);
  }
  return { boneCount: n, positions, world: worldOut, skin, valid };
}

// --- combined human + horse skeleton --------------------------------------

export function composeSkeletons(human: BrfSkeletonOut, horse: BrfSkeletonOut | null): BrfSkeletonOut {
  if (!horse) return human;
  const offset = human.bones.length;
  const bones = [
    ...human.bones,
    ...horse.bones.map((b) => ({
      ...b,
      parent: b.parent >= 0 ? b.parent + offset : b.parent,
    })),
  ];
  return { name: `${human.name}+${horse.name}`, bones };
}

export function composePoses(humanPose: SkeletonPose, horsePose: SkeletonPose | null): SkeletonPose {
  if (!horsePose) return humanPose;
  const positions = new Float32Array(humanPose.positions.length + horsePose.positions.length);
  positions.set(humanPose.positions, 0);
  positions.set(horsePose.positions, humanPose.positions.length);
  const world = new Float32Array(humanPose.world.length + horsePose.world.length);
  world.set(humanPose.world, 0);
  world.set(horsePose.world, humanPose.world.length);
  const skin = new Float32Array(humanPose.skin!.length + horsePose.skin!.length);
  skin.set(humanPose.skin!, 0);
  skin.set(horsePose.skin!, humanPose.skin!.length);
  return {
    boneCount: humanPose.boneCount + horsePose.boneCount,
    positions,
    world,
    skin,
    valid: humanPose.valid && horsePose.valid,
  };
}

// --- rigid binding / geometry helpers -------------------------------------

/** Transform a point by a column-major affine mat4. */
export function transformPoint(m: Mat4, x: number, y: number, z: number): [number, number, number] {
  return [
    m[0] * x + m[4] * y + m[8] * z + m[12],
    m[1] * x + m[5] * y + m[9] * z + m[13],
    m[2] * x + m[6] * y + m[10] * z + m[14],
  ];
}

/** Rotate a normal/direction by the upper 3x3 of a column-major affine mat4
 * (inverse transpose is unnecessary for the rigid rest transforms used
 * here; the basis is orthonormal up to small authoring drift). */
export function transformDirection(m: Mat4, x: number, y: number, z: number): [number, number, number] {
  const nx = m[0] * x + m[4] * y + m[8] * z;
  const ny = m[1] * x + m[5] * y + m[9] * z;
  const nz = m[2] * x + m[6] * y + m[10] * z;
  const len = Math.hypot(nx, ny, nz);
  if (!(len > 1e-8) || !Number.isFinite(len)) return [x, y, z];
  return [nx / len, ny / len, nz / len];
}

/** Bake a bone-local rigid mesh into rest-model space (`p' = restWorld * p`). */
export function bakeRigidGeometry(
  geometry: MeshGeometryData,
  restWorld: Mat4,
): { positions: Float32Array; normals: Float32Array } {
  const vc = geometry.vertexCount;
  const positions = new Float32Array(vc * 3);
  const normals = new Float32Array(vc * 3);
  for (let v = 0; v < vc; v++) {
    const p = transformPoint(
      restWorld,
      geometry.positions[v * 3],
      geometry.positions[v * 3 + 1],
      geometry.positions[v * 3 + 2],
    );
    positions[v * 3] = p[0];
    positions[v * 3 + 1] = p[1];
    positions[v * 3 + 2] = p[2];
    const n = transformDirection(
      restWorld,
      geometry.normals[v * 3],
      geometry.normals[v * 3 + 1],
      geometry.normals[v * 3 + 2],
    );
    normals[v * 3] = n[0];
    normals[v * 3 + 1] = n[1];
    normals[v * 3 + 2] = n[2];
  }
  return { positions, normals };
}

/** Mirror a bone-local mesh across its local X plane (fallback when no
 * right-side variant mesh exists). Winding is left unchanged because the
 * scene renders double-sided. */
export function mirrorGeometryX(geometry: MeshGeometryData): { positions: Float32Array; normals: Float32Array } {
  const vc = geometry.vertexCount;
  const positions = new Float32Array(geometry.positions);
  const normals = new Float32Array(geometry.normals);
  for (let v = 0; v < vc; v++) {
    positions[v * 3] = -positions[v * 3];
    normals[v * 3] = -normals[v * 3];
  }
  return { positions, normals };
}

/** Weight-1 skin binding of every vertex to one skeleton bone. */
export function rigidSkinData(vertexCount: number, boneIndex: number): SkinData {
  const boneIndices = new Int32Array(vertexCount * 4).fill(-1);
  const weights = new Float32Array(vertexCount * 4);
  for (let v = 0; v < vertexCount; v++) {
    boneIndices[v * 4] = boneIndex;
    weights[v * 4] = 1;
  }
  return {
    vertexCount,
    boneIndices,
    weights,
    totalInfluences: vertexCount,
    dropped: 0,
    unweighted: 0,
  };
}

/** Shift all valid bone indices by `offset` (horse skeleton appended after
 * the human skeleton in the combined scene pose). */
export function offsetSkinData(skin: SkinData, offset: number): SkinData {
  if (offset === 0) return skin;
  const boneIndices = new Int32Array(skin.boneIndices.length);
  for (let i = 0; i < skin.boneIndices.length; i++) {
    const b = skin.boneIndices[i];
    boneIndices[i] = b >= 0 ? b + offset : b;
  }
  return { ...skin, boneIndices };
}

/** Highest bone index referenced by a skin (or -1 when none). */
export function maxSkinBoneIndex(skin: SkinData): number {
  let max = -1;
  for (let i = 0; i < skin.boneIndices.length; i++) {
    const b = skin.boneIndices[i];
    if (b > max) max = b;
  }
  return max;
}

/** Shift a baked geometry by a constant world/model offset (horse placed
 * beside the rider so both are visible in the shared viewport). */
export function translateGeometry(
  positions: Float32Array,
  normals: Float32Array,
  offset: [number, number, number],
): { positions: Float32Array; normals: Float32Array } {
  const p = new Float32Array(positions);
  for (let i = 0; i + 2 < p.length; i += 3) {
    p[i] += offset[0];
    p[i + 1] += offset[1];
    p[i + 2] += offset[2];
  }
  return { positions: p, normals: new Float32Array(normals) };
}

/** `sampleAnimationPose` equivalent that only samples tracks that exist;
 * mostly useful for tests and for callers that want raw local quats. */
export function sampleLocalQuats(anim: BrfAnimationOut, frame: number, boneCount: number): Array<[number, number, number, number] | null> {
  const out: Array<[number, number, number, number] | null> = new Array(boneCount).fill(null);
  for (let b = 0; b < boneCount; b++) {
    const track = anim.boneTracks[b];
    if (track && track.length > 0) out[b] = sampleRotationTrack(track, frame);
  }
  return out;
}

export const HORSE_VIEWPORT_OFFSET: [number, number, number] = [1.6, 0, 0];
