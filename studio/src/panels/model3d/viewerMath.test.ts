// Unit tests for the pure 3D-viewer data/geometry logic (S26).
// Run with: node --test src/panels/model3d/viewerMath.test.ts

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  animationFrameRange,
  buildBodyLines,
  buildCheckerPattern,
  buildNormalLines,
  buildSkinData,
  collectLodLevels,
  computeMorphArrays,
  computeSkeletonPose,
  decodeBaseGeometry,
  decodeI32,
  decodeMaterialFlags,
  describeBrfError,
  expandColors,
  lodVariantsFor,
  materialTransparencyLabel,
  mat4Identity,
  mat4InvertAffine,
  mat4Multiply,
  morphFrameCount,
  morphFrameTime,
  morphFrameWarning,
  parseLodName,
  quatNormalize,
  quatSlerp,
  resolveLodSelection,
  sampleAnimationPose,
  sampleRotationTrack,
  sampleTranslationTrack,
  skinPositions,
  summarizeLodGroups,
  type BrfAnimationOut,
  type BrfMeshDetail,
  type BrfMeshViewOut,
  type BrfSkeletonOut,
} from "./viewerMath.ts";

function f32b64(values: number[]): string {
  const b = Buffer.alloc(values.length * 4);
  values.forEach((v, i) => b.writeFloatLE(v, i * 4));
  return b.toString("base64");
}
function u32b64(values: number[]): string {
  const b = Buffer.alloc(values.length * 4);
  values.forEach((v, i) => b.writeUInt32LE(v >>> 0, i * 4));
  return b.toString("base64");
}
function i32b64(values: number[]): string {
  const b = Buffer.alloc(values.length * 4);
  values.forEach((v, i) => b.writeInt32LE(v, i * 4));
  return b.toString("base64");
}

function triDetail(overrides: Partial<BrfMeshDetail> = {}): BrfMeshDetail {
  return {
    path: "x.brf",
    fileName: "x.brf",
    name: "tri",
    materialName: "mat",
    flags: 0x20000,
    vertexCount: 3,
    triangleCount: 1,
    bbox: { min: [0, 0, 0], max: [1, 1, 0] },
    positions: f32b64([0, 0, 0, 1, 0, 0, 0, 1, 0]),
    normals: f32b64([0, 0, 1, 0, 0, 1, 0, 0, 1]),
    uvs: f32b64([0, 0, 1, 0, 0, 1]),
    indices: u32b64([0, 1, 2]),
    colors: null,
    tangents: null,
    tangentHandedness: null,
    textureName: null,
    texturePath: null,
    warnings: [],
    ...overrides,
  };
}

function triView(overrides: Partial<BrfMeshViewOut> = {}): BrfMeshViewOut {
  return {
    ...triDetail(),
    posIndices: i32b64([0, 1, 2]),
    extraFrames: [],
    skinGroups: [],
    skeletons: [],
    animations: [],
    material: null,
    ...overrides,
  };
}

test("colors expand in file RGBA order and experimental BGRA order", () => {
  const words = new Uint32Array([0x00ff8040]); // bytes 0x40,0x80,0xff,0x00
  const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-6, `${a} != ${b}`);
  const rgba = expandColors(words, "rgba");
  near(rgba[0], 0x40 / 255);
  near(rgba[1], 0x80 / 255);
  near(rgba[2], 0xff / 255);
  assert.equal(rgba[3], 0);
  const bgra = expandColors(words, "bgra");
  near(bgra[0], 0xff / 255);
  near(bgra[1], 0x80 / 255);
  near(bgra[2], 0x40 / 255);
});

test("base geometry decodes buffers and drops out-of-range triangles", () => {
  const geo = decodeBaseGeometry(
    triDetail({
      positions: f32b64([0, 0, 0, 1, 0, 0, 0, 1, 0, 5, 5, 5]),
      normals: f32b64([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]),
      uvs: f32b64([0, 0, 1, 0, 0, 1, 1, 1]),
      indices: u32b64([0, 1, 2, 0, 1, 99]),
      tangents: f32b64([1, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0]),
      colors: u32b64([0xffffffff]),
      vertexCount: 4,
    }),
  );
  assert.equal(geo.vertexCount, 4);
  assert.equal(geo.hasNormals, true);
  assert.equal(geo.uvs?.length, 8);
  assert.deepEqual([...geo.indices], [0, 1, 2]);
  assert.equal(geo.droppedTriangles, 1);
  // 4-component tangents collapse to xyz triples.
  assert.equal(geo.tangents?.length, 12);
  assert.deepEqual([...geo.tangents!.slice(0, 3)], [1, 0, 0]);
  // Colors present only when the length matches every vertex.
  assert.equal(geo.colors, null);

  assert.throws(
    () => decodeBaseGeometry(triDetail({ positions: "", vertexCount: 0 })),
    /konum verisi/,
  );
});

test("morph frames expand positions by pos_idx and normals per vertex", () => {
  const view = triView({
    extraFrames: [
      {
        time: 10,
        positionCount: 3,
        normalCount: 3,
        positions: f32b64([0, 0, 2, 1, 0, 2, 0, 1, 2]),
        normals: f32b64([0, 0, -1, 0, 0, -1, 0, 0, -1]),
      },
    ],
  });
  const base = decodeBaseGeometry(view);
  const f0 = computeMorphArrays(base, view, 0);
  assert.equal(f0.valid, false);
  assert.deepEqual([...f0.positions], [...base.positions]);

  const f1 = computeMorphArrays(base, view, 1);
  assert.equal(f1.valid, true);
  const nearAll = (got: number[], want: number[]) => {
    assert.equal(got.length, want.length);
    got.forEach((g, i) => assert.ok(Math.abs(g - want[i]) < 1e-6, `[${i}] ${g} != ${want[i]}`));
  };
  nearAll([...f1.positions], [0, 0, 2, 1, 0, 2, 0, 1, 2]);
  nearAll([...f1.normals], [0, 0, -1, 0, 0, -1, 0, 0, -1]);

  const outOfRange = computeMorphArrays(base, view, 2);
  assert.equal(outOfRange.valid, false);
  assert.deepEqual([...outOfRange.positions], [...base.positions]);

  assert.equal(morphFrameCount(view), 1);
  assert.equal(morphFrameTime(view, 1), 10);
  assert.equal(morphFrameTime(view, 0), null);
  assert.equal(morphFrameWarning(view, 1), null);
});

test("morph mismatch warns and falls back per missing entry", () => {
  const view = triView({
    extraFrames: [
      {
        time: 0,
        positionCount: 1,
        normalCount: 1,
        positions: f32b64([9, 9, 9]),
        normals: f32b64([1, 0, 0]),
      },
      // (frame is the only extra frame; posIdx 0 maps to the single entry)
    ],
  });
  const base = decodeBaseGeometry(view);
  assert.equal(base.posIndices?.[0], 0);
  // Force mismatching counts on the view so vertex 0 keeps its base entry:
  // with a single stored position only posIdx 0 is present, so use a mesh
  // whose posIdx are 1,2,3 to exercise fallback for every vertex.
  const shifted = triView({
    posIndices: i32b64([1, 2, 3]),
    extraFrames: view.extraFrames,
  });
  const shiftedBase = decodeBaseGeometry(shifted);
  const frame = computeMorphArrays(shiftedBase, shifted, 1);
  assert.deepEqual([...frame.positions], [...shiftedBase.positions]);
  assert.deepEqual([...frame.normals.slice(0, 3)], [1, 0, 0]);
  assert.deepEqual([...frame.normals.slice(3, 9)], [0, 0, 1, 0, 0, 1]);
  void base;
  const warn = morphFrameWarning(view, 1);
  assert.ok(warn && warn.includes("konum sayısı"), String(warn));
  assert.ok(warn && warn.includes("normal sayısı"), String(warn));
});

test("skin data keeps the four strongest influences and counts dropped/unweighted", () => {
  const view = triView({
    vertexCount: 3,
    skinGroups: [
      {
        boneId: 0,
        vertexIndices: i32b64([0, 0, 1]),
        weights: f32b64([0.1, 0.2, 0.5]),
      },
      {
        boneId: 3,
        vertexIndices: i32b64([0, 0, 0]),
        weights: f32b64([0.4, 0.3, 0.6]),
      },
    ],
  });
  const skin = buildSkinData(view);
  assert.equal(skin.vertexCount, 3);
  assert.equal(skin.totalInfluences, 6);
  assert.equal(skin.dropped, 1);
  assert.equal(skin.unweighted, 1); // vertex 2 has no influences
  // Vertex 0 keeps 0.6 (bone 3), 0.4 (bone 3), 0.3 (bone 3), 0.2 (bone 0);
  // the 0.1 influence is the weakest and is dropped.
  assert.deepEqual([...skin.boneIndices.slice(0, 4)], [3, 3, 3, 0]);
  assert.ok(Math.abs(skin.weights[0] - 0.6) < 1e-6);
  assert.ok(Math.abs(skin.weights[1] - 0.4) < 1e-6);
  assert.ok(Math.abs(skin.weights[2] - 0.3) < 1e-6);
  assert.ok(Math.abs(skin.weights[3] - 0.2) < 1e-6);
  // Vertex 1 has only bone 0 @ 0.5.
  assert.equal(skin.boneIndices[4], 0);
  assert.ok(Math.abs(skin.weights[4] - 0.5) < 1e-6);
});

test("CPU skinning applies bone matrices and keeps unweighted vertices", () => {
  const base = new Float32Array([1, 0, 0, 2, 0, 0]);
  const skin = {
    vertexCount: 2,
    boneIndices: new Int32Array([0, -1, -1, -1, -1, -1, -1, -1]),
    weights: new Float32Array([1, 0, 0, 0, 0, 0, 0, 0]),
    totalInfluences: 1,
    dropped: 0,
    unweighted: 1,
  };
  // Bone 0 matrix translates by (0, 0, 5).
  const mats = new Float32Array(16);
  mats[0] = 1;
  mats[5] = 1;
  mats[10] = 1;
  mats[12] = 0;
  mats[13] = 0;
  mats[14] = 5;
  mats[15] = 1;
  const out = skinPositions(base, skin, mats, 1);
  assert.deepEqual([...out], [1, 0, 5, 2, 0, 0]);
});

test("quaternion slerp, track sampling and pose sampling", () => {
  const identity: [number, number, number, number] = [0, 0, 0, 1];
  const z180: [number, number, number, number] = [0, 0, 1, 0];
  const mid = quatSlerp(identity, z180, 0.5);
  assert.ok(Math.abs(mid[2] - Math.SQRT1_2) < 1e-5);
  assert.ok(Math.abs(mid[3] - Math.SQRT1_2) < 1e-5);
  assert.deepEqual(quatNormalize([0, 0, 0, 0]), [0, 0, 0, 1]);

  const keys = [
    { frame: 0, quaternion: identity },
    { frame: 10, quaternion: z180 },
  ];
  assert.deepEqual(sampleRotationTrack([], 5), identity);
  assert.deepEqual(sampleRotationTrack(keys, 0), identity);
  assert.deepEqual(sampleRotationTrack(keys, 10), z180);
  const halfway = sampleRotationTrack(keys, 5);
  assert.ok(Math.abs(halfway[2] - Math.SQRT1_2) < 1e-5);

  const trans = [
    { frame: 0, translation: [0, 0, 0] as [number, number, number] },
    { frame: 4, translation: [4, 8, 2] as [number, number, number] },
  ];
  assert.deepEqual(sampleTranslationTrack(trans, 2), [2, 4, 1]);
  assert.deepEqual(sampleTranslationTrack(trans, -3), [0, 0, 0]);
  assert.deepEqual(sampleTranslationTrack(trans, 99), [4, 8, 2]);

  const anim: BrfAnimationOut = {
    name: "walk",
    boneTracks: [
      keys,
      [{ frame: 5, quaternion: identity }],
      [{ frame: 999, quaternion: identity }], // beyond boneCount: ignored
    ],
    rootTranslation: trans,
  };
  const range = animationFrameRange(anim);
  assert.deepEqual(range, { minFrame: 0, maxFrame: 999, hasKeys: true });
  assert.deepEqual(animationFrameRange({ ...anim, boneTracks: [], rootTranslation: [] }), {
    minFrame: 0,
    maxFrame: 0,
    hasKeys: false,
  });
  const pose = sampleAnimationPose(anim, 5, 2);
  assert.equal(pose.quats.length, 8);
  assert.ok(Math.abs(pose.quats[2] - Math.SQRT1_2) < 1e-5);
  assert.deepEqual([...pose.quats.slice(4, 8)], [0, 0, 0, 1]);
  // Past the last key the track clamps to it.
  assert.deepEqual(pose.rootTranslation, [4, 8, 2]);
});

test("skeleton pose follows hierarchy, rest translations and animation rotations", () => {
  const skel: BrfSkeletonOut = {
    name: "s",
    bones: [
      {
        parent: -1,
        name: "root",
        translation: [1, 0, 0],
        axisX: [1, 0, 0],
        axisY: [0, 1, 0],
        axisZ: [0, 0, 1],
      },
      {
        parent: 0,
        name: "child",
        translation: [0, 0, 1],
        axisX: [1, 0, 0],
        axisY: [0, 1, 0],
        axisZ: [0, 0, 1],
      },
    ],
  };
  const rest = computeSkeletonPose(skel, null, null);
  assert.equal(rest.valid, true);
  assert.equal(rest.skin, null);
  assert.deepEqual([...rest.positions], [1, 0, 0, 1, 0, 1]);

  // Rotate the root 180 degrees about Z: child offset (0,0,1) is on the
  // rotation axis, so it stays on the parent's joint.
  const quats = new Float32Array([0, 0, 1, 0, 0, 0, 0, 1]);
  const rotated = computeSkeletonPose(skel, quats, null);
  assert.equal(rotated.valid, true);
  assert.ok(Math.abs(rotated.positions[0] - 1) < 1e-5);
  assert.ok(Math.abs(rotated.positions[2]) < 1e-5);
  assert.ok(Math.abs(rotated.positions[5] - 1) < 1e-5);
  assert.ok(rotated.skin !== null);
  // Root is rotated by 180°, so the skin matrix maps x -> -x locally.
  assert.ok(Math.abs(rotated.skin![0] - -1) < 1e-5);

  // Root translation trace shifts bone 0 (and therefore the child).
  const moved = computeSkeletonPose(skel, null, [0, 2, 0]);
  assert.deepEqual([...moved.positions], [1, 2, 0, 1, 2, 1]);

  // A cycle is detected and reported invalid without hanging.
  const cyclic: BrfSkeletonOut = {
    name: "c",
    bones: [
      { ...skel.bones[0], parent: 1 },
      { ...skel.bones[1], parent: 0 },
    ],
  };
  const broken = computeSkeletonPose(cyclic, null, null);
  assert.equal(broken.valid, false);
});

test("matrix inverse and multiplication round-trip", () => {
  const a = mat4Identity();
  a[12] = 3;
  a[13] = -2;
  a[14] = 5;
  const inv = mat4InvertAffine(a);
  assert.ok(inv);
  const prod = mat4Multiply(a, inv!);
  assert.ok(Math.abs(prod[0] - 1) < 1e-6);
  assert.ok(Math.abs(prod[5] - 1) < 1e-6);
  assert.ok(Math.abs(prod[12]) < 1e-6);
  assert.ok(Math.abs(prod[13]) < 1e-6);
  assert.equal(mat4InvertAffine(new Float32Array(16)), null);
});

test("normal lines normalize vectors and sample large meshes", () => {
  const positions = new Float32Array([0, 0, 0, 1, 0, 0, 2, 0, 0, 3, 0, 0]);
  const normals = new Float32Array([0, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, -1]);
  const lines = buildNormalLines(positions, normals, 0.5, 2);
  assert.equal(lines.total, 4);
  assert.equal(lines.sampled, 2);
  assert.equal(lines.segmentCount, 2);
  // stride 2: vertices 0 and 2 (vertex 1 zero normal would fall back to +Z).
  assert.deepEqual([...lines.positions], [0, 0, 0, 0, 0, 0.5, 2, 0, 0, 2, 0.5, 0]);
  const empty = buildNormalLines(new Float32Array(0), new Float32Array(0), 1);
  assert.equal(empty.segmentCount, 0);
});

test("collision bodies convert to wireframe segments with a cap", () => {
  const bodies = [
    {
      name: "b",
      partCount: 4,
      polygonCount: 1,
      bbox: null,
      root: {
        kind: "composite" as const,
        children: [
          { kind: "sphere" as const, radius: 1, center: [0, 0, 0] as [number, number, number], flags: 0 },
          {
            kind: "capsule" as const,
            radius: 0.5,
            endA: [0, 0, 0] as [number, number, number],
            endB: [0, 0, 2] as [number, number, number],
            flags: 0,
          },
          {
            kind: "face" as const,
            vertices: [[0, 0, 0], [1, 0, 0], [0, 1, 0]] as [number, number, number][],
            flags: 0,
          },
          {
            kind: "manifold" as const,
            vertices: [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]] as [number, number, number][],
            polygons: [[0, 1, 2, 3]],
          },
        ],
      },
    },
  ];
  const lines = buildBodyLines(bodies);
  // sphere 3*16, capsule 1 + 2*12 + 4, face 3, manifold 4.
  assert.equal(lines.segmentCount, 48 + 29 + 3 + 4);
  assert.equal(lines.truncated, false);
  assert.equal(lines.positions.length, lines.segmentCount * 6);

  const capped = buildBodyLines(bodies, 10);
  assert.equal(capped.truncated, true);
  assert.equal(capped.segmentCount, 10);
});

test("material flags decode transparency, alpha test and signed render order", () => {
  const flags = (1 << 8) | (2 << 12) | 0x20 | 0x8 | 0x10000000 | (0xf << 24);
  const d = decodeMaterialFlags(flags);
  assert.equal(d.transparency, 1);
  assert.equal(d.alphaTest, 2);
  assert.equal(d.specularEnable, true);
  assert.equal(d.noZWrite, true);
  assert.equal(d.invertBumpmap, true);
  assert.equal(d.renderOrder, -1);
  assert.equal(d.noFog, false);
  assert.equal(materialTransparencyLabel(0), "opak");
  assert.equal(materialTransparencyLabel(1), "alfa karışımı");
  assert.equal(materialTransparencyLabel(7), "otomatik");
  assert.equal(decodeMaterialFlags(0x7 << 24).renderOrder, 7);
});

test("LOD helpers group names and map selections to levels", () => {
  assert.deepEqual(parseLodName("sword.lod2"), { base: "sword", level: 2 });
  assert.equal(parseLodName("sword"), null);
  assert.deepEqual(parseLodName("Helmet.LOD0"), { base: "Helmet", level: 0 });
  const names = ["sword.lod0", "sword.lod1", "shield", "sword.lod2"];
  assert.deepEqual(collectLodLevels(names), [0, 1, 2]);
  assert.deepEqual(lodVariantsFor("sword", names), ["sword.lod0", "sword.lod1", "sword.lod2"]);
  assert.deepEqual(lodVariantsFor("shield", names), ["shield"]);

  assert.deepEqual(resolveLodSelection(["sword.lod0"], "auto", names), {
    names: ["sword.lod0"],
    missing: [],
  });
  assert.deepEqual(resolveLodSelection(["sword.lod1"], 0, names), {
    names: ["sword.lod0"],
    missing: [],
  });
  assert.deepEqual(resolveLodSelection(["sword.lod1", "shield"], "all", names), {
    names: ["sword.lod1", "sword.lod0", "sword.lod2", "shield"],
    missing: [],
  });
  assert.deepEqual(resolveLodSelection(["shield", "sword"], 2, names), {
    names: ["shield", "sword.lod2"],
    missing: ["shield"],
  });

  const groups = summarizeLodGroups(
    names.map((n) => ({
      name: n,
      materialName: "",
      flags: 0,
      vertexCount: 0,
      positionCount: 0,
      triangleCount: 0,
      extraFrames: 0,
      boneGroups: 0,
      bbox: null,
      hasTangents: false,
      warbandFormat: false,
      textureName: null,
      texturePath: null,
    })),
  );
  assert.equal(groups.length, 2);
  const sword = groups.find((g) => g.base === "sword")!;
  assert.equal(sword.maxLevel, 2);
  assert.equal(sword.levels.length, 3);
});

test("BRF errors map to clear Turkish messages", () => {
  const unknown = describeBrfError(
    "C:\\x.brf: unknown BRF section tag `physics_material` at offset 12 (sections have no length)",
  );
  assert.ok(unknown.includes("Bilinmeyen bölüm `physics_material`"), unknown);
  assert.ok(unknown.includes("WSE2"), unknown);
  assert.ok(describeBrfError("x: truncated BRF at offset 4").includes("kesilmiş"));
  assert.ok(describeBrfError("x: invalid BRF: bad count").includes("Geçersiz BRF"));
  assert.ok(describeBrfError("x: 5 bytes exceeds the 268435456-byte (256 MB) BRF limit").includes("256 MB"));
  assert.ok(describeBrfError("x: os error 2").includes("bulunamadı"));
  assert.ok(describeBrfError("unknown BRF body type `cone`").includes("Bilinmeyen çarpışma gövdesi türü `cone`"));
  assert.ok(describeBrfError("boom").startsWith("BRF okunamadı: boom"));
});

test("checker pattern and i32 decoder", () => {
  const pat = buildCheckerPattern(16, 4);
  assert.equal(pat.length, 16 * 16 * 4);
  // 4x4 cells on 16px: pixel 0 is cell (0,0), pixel 4 starts cell (1,0).
  assert.notDeepEqual([...pat.slice(0, 4)], [...pat.slice(4 * 4, 4 * 4 + 4)]);
  assert.equal(pat[3], 255);
  assert.deepEqual([...decodeI32(i32b64([-1, 7]))], [-1, 7]);
  assert.equal(decodeI32(null).length, 0);
});
