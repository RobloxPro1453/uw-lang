// Pure unit tests for S27 character pose / rigid-binding math (characterMath.ts).
// Run with: node --test src/panels/character/characterMath.test.ts

import { test } from "node:test";
import assert from "node:assert/strict";
import type { BrfBoneOut, BrfSkeletonOut } from "../model3d/viewerMath.ts";
import { mat4Identity } from "../model3d/viewerMath.ts";
import {
  bakeRigidGeometry,
  composePoses,
  composeSkeletons,
  computeCharacterPose,
  computeSkeletonRest,
  HORSE_VIEWPORT_OFFSET,
  MAT3_IDENTITY,
  mat4FromMat3Translation,
  maxSkinBoneIndex,
  mirrorGeometryX,
  offsetSkinData,
  quatFromMat3,
  resolveBoneIndex,
  restRotationOfBone,
  rigidSkinData,
  sampleLocalQuats,
  transformDirection,
  transformPoint,
  translateGeometry,
  type BrfAnimationOut,
  type MeshGeometryData,
} from "./characterMath.ts";

// Identity rest axes: the DTO columns are [axisX, axisZ, axisY].
function bone(
  name: string,
  parent: number,
  t: [number, number, number] = [0, 0, 0],
  axes?: { x: [number, number, number]; z: [number, number, number]; y: [number, number, number] },
): BrfBoneOut {
  const a = axes ?? { x: [1, 0, 0], z: [0, 1, 0], y: [0, 0, 1] };
  return { parent, name, translation: t, axisX: a.x, axisY: a.y, axisZ: a.z };
}

function close(actual: number[], expected: number[], eps = 1e-4): void {
  assert.equal(actual.length, expected.length, `length ${actual.length} != ${expected.length}`);
  for (let i = 0; i < actual.length; i++) {
    assert.ok(
      Math.abs(actual[i]! - expected[i]!) < eps,
      `component ${i}: ${actual[i]} != ${expected[i]} (actual ${JSON.stringify(actual)})`,
    );
  }
}

function pointOf(m: Float32Array): number[] {
  return [m[12], m[13], m[14]];
}

// --- rest rotations --------------------------------------------------------

test("rest rotation uses DTO columns [axisX, axisZ, axisY] (Native skel_human root)", () => {
  // Native CommonRes/skeletons.brf `skel_human` abdomen raw axes:
  // v1=(-1,0,0), v2=(0,0,1), v3=(0,1,0). DTO: axisX=v1, axisZ=v2, axisY=v3.
  const root = bone("abdomen", -1, [0, -0.005, 0.91], {
    x: [-1, 0, 0],
    z: [0, 0, 1],
    y: [0, 1, 0],
  });
  const m = restRotationOfBone(root);
  assert.equal(m.length, 9);
  // 180° rotation about (0, 1/sqrt2, 1/sqrt2): quaternion (0, .707, .707, 0).
  const q = quatFromMat3(m);
  close([q[0], q[1], q[2], Math.abs(q[3])], [0, Math.SQRT1_2, Math.SQRT1_2, 0], 1e-3);
  assert.equal(quatFromMat3(MAT3_IDENTITY).join(","), "0,0,0,1");
  assert.equal(quatFromMat3(MAT3_IDENTITY)[3], 1);
});

test("rest pose composes parent rotations and translations", () => {
  // 90° Z rotation: columns col0=(0,1,0), col1=(-1,0,0), col2=(0,0,1).
  const skel: BrfSkeletonOut = {
    name: "skel_test",
    bones: [
      bone("root", -1, [0, 0, 1], { x: [0, 1, 0], z: [-1, 0, 0], y: [0, 0, 1] }),
      bone("child", 0, [1, 0, 0]),
    ],
  };
  const rest = computeSkeletonRest(skel);
  assert.equal(rest.valid, true);
  close(pointOf(rest.world[0]!), [0, 0, 1]);
  // parent R * (1,0,0) = (0,1,0) plus parent position (0,0,1)
  close(pointOf(rest.world[1]!), [0, 1, 1]);
});

// --- pose / skinning -------------------------------------------------------

test("rest pose skin matrices are identity (rigid baked parts stay put)", () => {
  const skel: BrfSkeletonOut = {
    name: "skel_two",
    bones: [bone("root", -1, [0, 0, 1]), bone("child", 0, [1, 0, 0])],
  };
  const pose = computeCharacterPose(skel, null, 0);
  assert.equal(pose.boneCount, 2);
  assert.equal(pose.valid, true);
  assert.ok(pose.skin);
  for (let b = 0; b < 2; b++) {
    const shifted = transformPoint(new Float32Array(pose.skin!.subarray(b * 16, b * 16 + 16)), 0.3, -0.7, 1.2);
    close(shifted, [0.3, -0.7, 1.2]);
  }
  close([pose.world[16 + 12]!, pose.world[16 + 13]!, pose.world[16 + 14]!], [1, 0, 1]);
});

test("animation tracks replace rest rotation, slerp at fractional frames and root translation shifts the root", () => {
  const skel: BrfSkeletonOut = {
    name: "skel_two",
    bones: [bone("root", -1), bone("child", 0, [1, 0, 0])],
  };
  const anim: BrfAnimationOut = {
    name: "anim_turn",
    boneTracks: [
      [
        { frame: 0, quaternion: [0, 0, 0, 1] },
        { frame: 10, quaternion: [0, 0, 1, 0] }, // 180° about Z at frame 10
      ],
      [],
    ],
    rootTranslation: [
      { frame: 0, translation: [0, 0, 0] },
      { frame: 10, translation: [0, 0, 1] },
    ],
  };
  const at5 = computeCharacterPose(skel, anim, 5);
  // frame 5 = 90° Z: child offset (1,0,0) -> (0,1,0); root translation z=0.5
  close([at5.positions[0]!, at5.positions[1]!, at5.positions[2]!], [0, 0, 0.5]);
  close([at5.positions[3]!, at5.positions[4]!, at5.positions[5]!], [0, 1, 0.5]);
  // skin[root] rotates (1,0,0) to (0,1,0)
  close(transformDirection(at5.skin!.subarray(0, 16) as Float32Array, 1, 0, 0), [0, 1, 0]);
  // untracked child keeps rest identity; skin[child] moves its rest position (1,0,0) to (0,1,0.5)
  const childSkin = at5.skin!.subarray(16, 32) as Float32Array;
  close(transformPoint(childSkin, 1, 0, 0), [0, 1, 0.5]);

  const at10 = computeCharacterPose(skel, anim, 10);
  close([at10.positions[3]!, at10.positions[4]!, at10.positions[5]!], [-1, 0, 1]);

  const local = sampleLocalQuats(anim, 5, 2);
  assert.equal(local[0]?.length, 4);
  assert.equal(local[1], null);
  assert.ok(Math.abs(local[0]![2]! - Math.SQRT1_2) < 1e-4);
});

test("bone with rest rotation keeps that rotation when the animation has no track for it", () => {
  // Root rotated 90° Z at rest; child at (1,0,0). Animation only tracks child.
  const skel: BrfSkeletonOut = {
    name: "skel_rest",
    bones: [
      bone("root", -1, [0, 0, 0], { x: [0, 1, 0], z: [-1, 0, 0], y: [0, 0, 1] }),
      bone("child", 0, [1, 0, 0]),
    ],
  };
  const rest = computeSkeletonRest(skel);
  close(pointOf(rest.world[1]!), [0, 1, 0]);
  const anim: BrfAnimationOut = {
    name: "anim_child_only",
    boneTracks: [[], [{ frame: 0, quaternion: [0, 0, 0, 1] }]],
    rootTranslation: [],
  };
  const pose = computeCharacterPose(skel, anim, 0);
  // Root keeps its 90° rest rotation, so the child rests at (0,1,0).
  close([pose.positions[3]!, pose.positions[4]!, pose.positions[5]!], [0, 1, 0]);
  close(transformPoint(pose.skin!.subarray(16, 32) as Float32Array, 0, 1, 0), [0, 1, 0]);
});

test("rigid weight-1 local mesh follows its bone through bake + skin", () => {
  const skel: BrfSkeletonOut = {
    name: "skel_two",
    bones: [bone("root", -1), bone("child", 0, [1, 0, 0])],
  };
  const anim: BrfAnimationOut = {
    name: "anim_turn",
    boneTracks: [[{ frame: 0, quaternion: [0, 0, Math.SQRT1_2, Math.SQRT1_2] }], []],
    rootTranslation: [{ frame: 0, translation: [0, 0, 0.5] }],
  };
  const rest = computeSkeletonRest(skel);
  const geo: MeshGeometryData = {
    vertexCount: 1,
    positions: new Float32Array([0, 0, 0.5]),
    normals: new Float32Array([1, 0, 0]),
    hasNormals: true,
    uvs: null,
    indices: new Uint32Array([0, 0, 0]),
    droppedTriangles: 0,
    colors: null,
    colorWords: null,
    tangents: null,
    posIndices: null,
  };
  const baked = bakeRigidGeometry(geo, rest.world[1]!);
  // rest child world = T(1,0,0); baked model-space vertex = (1,0,0.5)
  close(Array.from(baked.positions), [1, 0, 0.5]);
  const pose = computeCharacterPose(skel, anim, 0, rest);
  const childSkin = pose.skin!.subarray(16, 32) as Float32Array;
  // Skinned result = pose.world[child] * local = Rz90*(0,0,0.5) + rootPos(0,0,0.5) + Rz90*(1,0,0) = (0,1,1.0)
  close(transformPoint(childSkin, baked.positions[0]!, baked.positions[1]!, baked.positions[2]!), [0, 1, 1.0]);
  const worldChild = pose.world.subarray(16, 32) as Float32Array;
  close(transformPoint(worldChild, 0, 0, 0.5), [0, 1, 1.0]);
});

// --- helpers ---------------------------------------------------------------

test("bone role resolution matches real names and reports fallbacks", () => {
  const skel: BrfSkeletonOut = {
    name: "skel_custom",
    bones: [bone("root", -1), bone("hand.R", 0), bone("head", 0), bone("item.L", 0)],
  };
  const exact = resolveBoneIndex(skel, "item.L");
  assert.deepEqual(exact, { index: 3, matchedName: "item.L", fallbackFrom: null });
  const fallback = resolveBoneIndex(skel, "item.R");
  assert.deepEqual(fallback, { index: 1, matchedName: "hand.R", fallbackFrom: "item.R" });
  const head = resolveBoneIndex(skel, "head");
  assert.equal(head?.index, 2);
  assert.equal(resolveBoneIndex(skel, "bilinmeyen"), null);
  assert.equal(resolveBoneIndex({ name: "empty", bones: [] }, "head"), null);
  // root role returns the first parentless bone
  assert.deepEqual(resolveBoneIndex(skel, "root"), { index: 0, matchedName: "root", fallbackFrom: null });
});

test("combined human + horse skeleton offsets horse parents and poses concat", () => {
  const human: BrfSkeletonOut = { name: "skel_human", bones: [bone("root", -1), bone("head", 0)] };
  const horse: BrfSkeletonOut = { name: "skel_horse", bones: [bone("abdomen", -1), bone("neck", 0)] };
  const composed = composeSkeletons(human, horse);
  assert.equal(composed.bones.length, 4);
  assert.equal(composed.bones[2]!.parent, -1);
  assert.equal(composed.bones[3]!.parent, 2);
  assert.equal(composeSkeletons(human, null), human);
  const hp = computeCharacterPose(human, null, 0);
  const sp = computeCharacterPose(horse, null, 0);
  const cp = composePoses(hp, sp);
  assert.equal(cp.boneCount, 4);
  assert.equal(cp.positions.length, 12);
  assert.equal(cp.skin?.length, 64);
  assert.equal(cp.valid, true);
  assert.equal(composePoses(hp, null), hp);
});

test("skin helpers: rigid binding, offset for horse, max index", () => {
  const skin = rigidSkinData(2, 3);
  assert.equal(skin.vertexCount, 2);
  assert.equal(skin.totalInfluences, 2);
  assert.equal(skin.boneIndices[0], 3);
  assert.equal(skin.boneIndices[4], 3);
  assert.equal(skin.weights[0], 1);
  assert.equal(skin.boneIndices[1], -1);
  assert.equal(maxSkinBoneIndex(skin), 3);
  const shifted = offsetSkinData(skin, 20);
  assert.equal(shifted.boneIndices[0], 23);
  assert.equal(shifted.boneIndices[1], -1);
  assert.equal(maxSkinBoneIndex(shifted), 23);
  assert.equal(maxSkinBoneIndex(rigidSkinData(1, -1)), -1);
  assert.equal(offsetSkinData(skin, 0), skin);
});

test("mirror, translate and bake geometry helpers", () => {
  const geo: MeshGeometryData = {
    vertexCount: 2,
    positions: new Float32Array([1, 2, 3, -4, 5, 6]),
    normals: new Float32Array([1, 0, 0, 0, 1, 0]),
    hasNormals: true,
    uvs: null,
    indices: new Uint32Array([0, 1, 0]),
    droppedTriangles: 0,
    colors: null,
    colorWords: null,
    tangents: null,
    posIndices: null,
  };
  const mirrored = mirrorGeometryX(geo);
  close(Array.from(mirrored.positions), [-1, 2, 3, 4, 5, 6]);
  close(Array.from(mirrored.normals), [-1, 0, 0, 0, 1, 0]);
  const moved = translateGeometry(geo.positions, geo.normals, HORSE_VIEWPORT_OFFSET);
  close(Array.from(moved.positions).slice(0, 3), [1 + HORSE_VIEWPORT_OFFSET[0], 2, 3]);
  assert.deepEqual(Array.from(moved.normals), Array.from(geo.normals));

  // 90° Z rigid transform: (1,2,3) -> (-2,1,3) + (0.5,-0.5,1) = (-1.5,0.5,4);
  // normal (1,0,0) -> (0,1,0).
  const z90: [number, number, number, number, number, number, number, number, number] = [
    0, -1, 0, 1, 0, 0, 0, 0, 1,
  ];
  const mat = mat4FromMat3Translation(z90, [0.5, -0.5, 1]);
  const baked = bakeRigidGeometry(geo, mat);
  close(Array.from(baked.positions).slice(0, 3), [-1.5, 0.5, 4]);
  close(Array.from(baked.normals).slice(0, 3), [0, 1, 0]);
  close(transformPoint(mat, 0, 0, 0), [0.5, -0.5, 1]);
  close(transformDirection(mat, 1, 0, 0), [0, 1, 0]);
  // identity mat4 sanity
  const id = mat4Identity();
  close(transformPoint(id, 7, 8, 9), [7, 8, 9]);
});
