// Synthetic, read-only demo scene for HTTP / browser development (inTauri =
// false) and as a safe fixture for the pure `SceneViewport`. It is NOT a
// project file, never written anywhere, and every write action stays disabled.

import type {
  SceneOpenResult,
  ScenePreviewResult,
  SceneScoEntry,
} from "../../../api";

function encodeTypedBytes(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

function encodeF32(values: number[]): string {
  const buf = new ArrayBuffer(values.length * 4);
  const view = new DataView(buf);
  values.forEach((v, i) => view.setFloat32(i * 4, v, true));
  return encodeTypedBytes(new Uint8Array(buf));
}

function encodeU32(values: number[]): string {
  const buf = new ArrayBuffer(values.length * 4);
  const view = new DataView(buf);
  values.forEach((v, i) => view.setUint32(i * 4, v >>> 0, true));
  return encodeTypedBytes(new Uint8Array(buf));
}

const DEMO_W = 33;
const DEMO_H = 33;

function buildDemoTerrain(): ScenePreviewResult["terrain"] {
  const w = DEMO_W;
  const h = DEMO_H;
  const elevation: number[] = [];
  const turf = new Uint8Array(w * h);
  const color: number[] = [];
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const nx = (x - (w - 1) / 2) / (w / 2);
      const ny = (y - (h - 1) / 2) / (h / 2);
      const d = Math.sqrt(nx * nx + ny * ny);
      let z =
        2.6 * Math.exp(-((nx + 0.25) * (nx + 0.25) * 5 + (ny - 0.1) * (ny - 0.1) * 4)) +
        1.8 * Math.exp(-((nx - 0.35) * (nx - 0.35) * 6 + (ny + 0.3) * (ny + 0.3) * 5)) -
        0.6;
      if (d > 0.92) z = Math.min(z, 0.05);
      if (d < 0.32) z = 0.18;
      elevation.push(Math.max(0, Math.min(4, z)));
      const weight = d < 0.42 ? 40 : d < 0.7 ? 120 : 210;
      turf[y * w + x] = weight;
      const tint = d < 0.42 ? 0xffffff : d < 0.7 ? 0xfff4e2 : 0xe9f0e2;
      color.push(tint);
    }
  }
  return {
    width: w,
    height: h,
    layers: [
      {
        specNo: 2,
        name: "turf",
        enabled: 1,
        kind: "u8",
        cellsB64: encodeTypedBytes(turf),
      },
      {
        specNo: -7793,
        name: "ground_elevation",
        enabled: 1,
        kind: "f32",
        cellsB64: encodeF32(elevation),
      },
      {
        specNo: -12565,
        name: "ground_leveling",
        enabled: 1,
        kind: "u32",
        cellsB64: encodeU32(color),
      },
    ],
  };
}

export const DEMO_SCENE_ID = "demo_saha";

export function sceneDemoOpen(): SceneOpenResult {
  const objects = sceneDemoPreview().objects;
  const terrain = buildDemoTerrain();
  return {
    docId: "demo",
    writable: false,
    reason: "Salt okur demo — masaüstü uygulamasında proje dosyaları açılır.",
    detect: "v4",
    detectReason: null,
    version: 4,
    relPath: "assets/scenes/demo_saha.sco",
    fileName: "demo_saha.sco",
    size: 0,
    sha256: null,
    summary: {
      objectCount: objects.length,
      typeCounts: {
        prop: 2,
        entry: 2,
        item: 1,
        unused: 0,
        plant: 2,
        passage: 1,
        unknown: 0,
      },
      negativeScaleCount: 0,
      nonUnitScaleCount: 1,
      ai: {
        present: true,
        vertices: 4,
        edges: 4,
        faces: 1,
        encoding: "computed",
        faceCountMinusOne: 0,
        hasMoreFaces: 0,
        empty: false,
      },
      terrain: {
        present: true,
        width: terrain?.width ?? 0,
        height: terrain?.height ?? 0,
        layerCount: terrain?.layers.length ?? 0,
        opaque: false,
        layers: (terrain?.layers ?? []).map((l) => ({
          specNo: l.specNo,
          name: l.name,
          enabled: l.enabled,
          kind: l.kind,
          cellCount: DEMO_W * DEMO_H,
          rleBlocks: 1,
          hasCells: true,
        })),
        hasElevation: true,
        hasColor: true,
        textureLayers: 1,
      },
      tailBytes: 0,
    },
    objects: objects.map((o) => ({
      index: o.index,
      order: o.index,
      typeRaw: o.typeRaw,
      typeKey:
        o.typeRaw === 0
          ? "prop"
          : o.typeRaw === 1
            ? "entry"
            : o.typeRaw === 2
              ? "item"
              : o.typeRaw === 4
                ? "plant"
                : o.typeRaw === 5
                  ? "passage"
                  : "unknown",
      id: o.id,
      unkHex: "0x0930F6C4",
      matrix: o.matrix,
      pos: o.pos,
      tag: o.tag,
      tagHex: "",
      variation1: o.index === 2 || o.index === 3 || o.index === 7 ? o.index - 1 : 0,
      variation2: 0,
      scale: o.scale,
      negativeScale: false,
      scaleZero: false,
      hasTag: o.tag.length > 0,
    })),
    findings: [
      {
        code: "SCO-I-DEMO",
        severity: "info",
        message:
          "Sentetik salt-okur demo sahnesi: gerçek proje verisi değildir, hiçbir yere yazılmaz.",
      },
      {
        code: "SCO-W-COLOR-UNVERIFIED",
        severity: "info",
        message:
          "Renk katmanı (ground_spec_no=-12565) hücreleri ham u32; kanal sırası doğrulanmadı (varsayımsal tint).",
        layerSpec: -12565,
      },
      {
        code: "SCO-I-COLOR-HINT",
        severity: "info",
        message: "Önizleme ışık, gölge ve doku karışımı taklittir; nihai kontrol oyundadır.",
      },
    ],
    capabilities: {
      editObjects: false,
      editAiVertices: false,
      editAiTopology: false,
      editTerrainTexture: false,
      editTerrainColor: false,
      editTerrainElevation: false,
      save: false,
      editTerrainColorReason: "Renk fırçası kapalı (CHECKUP #5).",
      editAiTopologyReason:
        "AI topolojisi kapalı: kanonik kenar/yüz kodlayıcısı oyunda doğrulanmadı (CHECKUP #11).",
    },
    ai: {
      present: true,
      empty: false,
      encoding: "computed",
      vertices: [
        [-2, -2, 0.4],
        [2, -2, 0.4],
        [2, 2, 0.4],
        [-2, 2, 0.4],
      ],
      diagnostics: {
        vertices: 4,
        edges: 4,
        faces: 1,
        encoding: "computed",
        boundaryEdges: 4,
        nonManifoldEdges: 0,
        faceCountMinusOne: 0,
        hasMoreFaces: 0,
        nonTriQuadFaces: 0,
        zeroAreaFaces: 0,
        duplicateVertices: 0,
        components: 1,
        nonfiniteVertices: 0,
        outOfRangeRefs: 0,
        belowGroundVertices: 0,
        topologyDataEligible: true,
        topologyGateReason:
          "AI topolojisi kapalı: kanonik kenar/yüz kodlayıcısı oyunda doğrulanmadı (CHECKUP #11).",
      },
      topologyGateReason:
        "AI topolojisi kapalı: kanonik kenar/yüz kodlayıcısı oyunda doğrulanmadı (CHECKUP #11).",
    },
  };
}

export function sceneDemoPreview(): ScenePreviewResult {
  const id = [1, 0, 0, 0, 1, 0, 0, 0, 1];
  const objects: ScenePreviewResult["objects"] = [
    {
      index: 0,
      typeRaw: 0,
      id: 17,
      tag: "spr_camp_tent_a",
      pos: [-6, 4, 1.2],
      matrix: id,
      scale: [1, 1, 1],
    },
    {
      index: 1,
      typeRaw: 0,
      id: 18,
      tag: "spr_watchtower_a",
      pos: [7, 5, 2.0],
      matrix: id,
      scale: [1.2, 1.2, 1.2],
    },
    {
      index: 2,
      typeRaw: 1,
      id: 0,
      tag: "",
      pos: [-2, -3, 0.25],
      matrix: id,
      scale: [1, 1, 1],
    },
    {
      index: 3,
      typeRaw: 1,
      id: 0,
      tag: "",
      pos: [5, -4, 0.25],
      matrix: id,
      scale: [1, 1, 1],
    },
    {
      index: 4,
      typeRaw: 2,
      id: 2,
      tag: "itm_sword_medieval_a",
      pos: [2.5, 1.5, 0.45],
      matrix: id,
      scale: [1, 1, 1],
    },
    {
      index: 5,
      typeRaw: 4,
      id: 5,
      tag: "flr_birch_a",
      pos: [-3, -1.5, 0.3],
      matrix: id,
      scale: [1, 1, 1],
    },
    {
      index: 6,
      typeRaw: 4,
      id: 5,
      tag: "flr_birch_a",
      pos: [-4.2, -2.4, 0.3],
      matrix: id,
      scale: [1.3, 1.3, 1.3],
    },
    {
      index: 7,
      typeRaw: 5,
      id: 0,
      tag: "",
      pos: [12, 0.5, 0.2],
      matrix: id,
      scale: [1, 1, 1],
    },
  ];
  const verts = [-2, -2, 0.4, 2, -2, 0.4, 2, 2, 0.4, -2, 2, 0.4];
  return {
    docId: "demo",
    version: 4,
    objects,
    ai: {
      verticesB64: encodeF32(verts),
      edges: [
        [0, 1],
        [1, 2],
        [2, 3],
        [3, 0],
      ],
      faces: [[0, 1, 2, 3]],
    },
    terrain: buildDemoTerrain(),
    bounds: { min: [-6, -4, 0], max: [12, 5, 2] },
    previewLimited: false,
    limitReason: null,
  };
}

export const DEMO_SCO_ENTRY: SceneScoEntry = {
  relPath: "assets/scenes/demo_saha.sco",
  fileName: "demo_saha.sco",
  size: 0,
  detect: "v4",
  version: 4,
  sha256: null,
  objectCount: 8,
  aiVertices: 4,
  aiEdges: 4,
  aiFaces: 1,
  terrainLayers: 3,
  terrainWidth: DEMO_W,
  terrainHeight: DEMO_H,
  ownerSceneId: DEMO_SCENE_ID,
  orphan: false,
  error: null,
};
