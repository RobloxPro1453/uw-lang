// Unit tests for the pure S25a asset-graph engine.
// Run with: node --test src/panels/assets/assetGraph.test.ts

import test from "node:test";
import assert from "node:assert/strict";
import type {
  BrfMaterial,
  BrfMeshSummary,
  BrfSummary,
  FileEntry,
  TableField,
  TableProjectRecordsResult,
  TableRecord,
} from "../../api";
import { buildAssetGraph, extractAssetRefs, parseModuleIni } from "./assetGraph.ts";
import type { DdsInfo, DdsScanEntry, GraphInput, ScannedSummary } from "./types.ts";

const WS = "C:/mod";

function file(rel: string, ext?: string): FileEntry {
  const name = rel.split("/").pop() ?? rel;
  const dot = name.lastIndexOf(".");
  return {
    path: `${WS}/${rel}`,
    rel,
    name,
    kind: "file",
    ext: ext ?? (dot >= 0 ? name.slice(dot + 1).toLowerCase() : ""),
  };
}

function mesh(name: string, materialName: string, extra?: Partial<BrfMeshSummary>): BrfMeshSummary {
  return {
    name,
    materialName,
    flags: 0x20000,
    vertexCount: 3,
    positionCount: 3,
    triangleCount: 1,
    extraFrames: 0,
    boneGroups: 0,
    bbox: { min: [0, 0, 0], max: [1, 1, 1] },
    hasTangents: false,
    warbandFormat: true,
    textureName: null,
    texturePath: null,
    ...extra,
  };
}

function mat(name: string, over?: Partial<BrfMaterial>): BrfMaterial {
  return {
    name,
    flags: 0x20,
    shaderName: "std_mapped",
    diffuseA: "none",
    diffuseB: "none",
    bump: "none",
    environ: "none",
    specular: "none",
    specularCoeff: 1,
    specularColor: [1, 1, 1],
    ...over,
  };
}

function summary(
  rel: string,
  s: Partial<BrfSummary> & { meshes?: BrfMeshSummary[]; materials?: BrfMaterial[] },
): ScannedSummary {
  const name = rel.split("/").pop() ?? rel;
  const out: BrfSummary = {
    path: `${WS}/${rel}`,
    fileName: name,
    sizeBytes: 1000,
    warband: true,
    rfver: 1,
    meshes: [],
    materials: [],
    textures: [],
    shaders: [],
    skeletons: [],
    skeletonAnims: [],
    bodies: [],
    warnings: [],
    ...s,
  };
  return { rel, path: out.path, summary: out, error: null };
}

function ddsInfo(over?: Partial<DdsInfo>): DdsInfo {
  return {
    width: 64,
    height: 64,
    format: "DXT1 / BC1",
    fourcc: "DXT1",
    dx10: false,
    flags: 0,
    caps: 0,
    declaredMipCount: 1,
    mipCount: 1,
    levels: [],
    dataBytes: 2048,
    fileBytes: 2176,
    expectedMaxMips: 7,
    warbandCompatible: true,
    canPreview: true,
    warnings: [],
    ...over,
  };
}

function field(name: string, value: unknown, extra?: Partial<TableField>): TableField {
  return { name, ty: "raw", written: true, value, text: "", ...extra };
}

function record(kind: string, id: string, filePath: string, line: number, fields: TableField[], over?: Partial<TableRecord>): TableRecord {
  return { kind, id, mode: "new", like: null, file: filePath, line, error: null, fields, ...over };
}

function records(tables: Record<string, TableRecord[]>): TableProjectRecordsResult {
  return { tables, schemas: [], warnings: [], atlasFound: true, truncated: false, coreProject: true };
}

function baseInput(over?: Partial<GraphInput>): GraphInput {
  return {
    workspace: WS,
    moduleIniPath: `${WS}/module.ini`,
    moduleIniRel: "module.ini",
    moduleIniText: "module_name = Test\nscan_module_textures = 1 # inline comment\nload_mod_resource = sword\nload_mod_resource = unused\nunknown_key = kept\n",
    files: [
      file("module.ini"),
      file("Resource/first.brf"),
      file("Resource/second.brf"),
      file("Textures/plate.dds"),
      file("Textures/shared.dds"),
      file("CommonRes/shared.dds"),
      file("Textures/unused.dds"),
      file("Textures/broken.dds"),
      file("Sounds/hit.wav"),
      file("Music/theme.ogg"),
    ],
    listingTruncated: false,
    summaries: [],
    records: null,
    ddsInfos: {},
    complete: true,
    ...over,
  };
}

test("parseModuleIni keeps unknown keys, strips inline comments and reads load resources", () => {
  const mod = parseModuleIni(
    "\uFEFFmodule_name = Test # name\r\nload_resource = core_ui\r\nload_mod_resource = first\r\nbad line\r\nnum = 0.7#plus\r\n",
    `${WS}/module.ini`,
    "module.ini",
  );
  assert.equal(mod.found, true);
  assert.equal(mod.flags["module_name"], "Test");
  assert.equal(mod.flags["num"], "0.7");
  assert.equal(mod.loadResources.length, 1);
  assert.equal(mod.loadResources[0].value, "core_ui");
  assert.equal(mod.loadResources[0].line, 2);
  assert.equal(mod.loadModResources[0].value, "first");
  assert.equal(mod.loadModResources[0].line, 3);
  assert.ok(mod.entries.some((e) => e.key === "bad line" && e.line === 4), "unknown bare token preserved");
  assert.equal(mod.entries.length, 5);
});

test("extractAssetRefs reads written asset fields and ignores inherited (written=false) values", () => {
  const item = record("item", "itm_sword", "items.uw", 10, [
    field("meshes", [["sword_0", 0], ["scabbard", 0]], { written: false }), // inherited Native base
    field("name", "Sword", { written: false }),
  ]);
  assert.deepEqual(extractAssetRefs(item).meshes, []);
  const item2 = record("item", "itm_sword2", "items.uw", 11, [
    field("meshes", [["sword_0", 0], ["scabbard", 0]]),
  ]);
  assert.deepEqual(extractAssetRefs(item2).meshes, ["sword_0", "scabbard"]);
  assert.deepEqual(extractAssetRefs(item2).assetFields, ["meshes"]);

  const prop = record("scene_prop", "spr_tree", "features/props.uw", 3, [field("mesh_name", "tree_a", { written: true })]);
  assert.deepEqual(extractAssetRefs(prop).meshes, ["tree_a"]);

  const scene = record("scene", "scn_yard", "features/yard.uw", 1, [field("mesh_name", "yard"), field("body_name", "bo_yard"), field("body_name", "0")]);
  const sceneRefs = extractAssetRefs(scene);
  assert.deepEqual(sceneRefs.meshes, ["yard"]);
  assert.deepEqual(sceneRefs.bodies, ["bo_yard"]);

  const sound = record("sound", "snd_hit", "features/sounds.uw", 1, [field("field_3", ["hit.wav", "hit2.wav"], { written: true })]);
  assert.deepEqual(extractAssetRefs(sound).sounds, ["hit.wav", "hit2.wav"]);

  const track = record("track", "track_theme", "features/music.uw", 1, [field("track_file", "theme.ogg")]);
  assert.deepEqual(extractAssetRefs(track).tracks, ["theme.ogg"]);

  // Text fallback (no typed decoded value available).
  const fallback = record("item", "itm_txt", "items.uw", 20, [
    field("meshes", null, { text: "[(\"quoted_mesh\", 0), (plain_mesh, 0)]" }),
  ]);
  assert.deepEqual(extractAssetRefs(fallback).meshes, ["quoted_mesh", "plain_mesh"]);
});

test("graph links record -> mesh -> material -> texture/shader and computes Used-by", () => {
  const summaries: ScannedSummary[] = [
    summary("Resource/sword.brf", {
      meshes: [mesh("sword_0", "sword_mat", { boneGroups: 2 })],
      materials: [mat("sword_mat", { diffuseA: "plate", bump: "none" })],
      textures: ["plate"],
      shaders: ["std_mapped"],
      skeletons: ["skel_h"],
      skeletonAnims: ["walk"],
      bodies: ["bo_sword"],
    }),
  ];
  const rec = records({
    items: [record("item", "itm_sword", "items.uw", 41, [field("meshes", [["sword_0", 0]])])],
    scenes: [record("scene", "scn_yard", "features/yard.uw", 5, [field("mesh_name", "sword_0"), field("body_name", "bo_sword")])],
  });
  const input = baseInput({
    files: [file("module.ini"), file("Resource/sword.brf"), file("Textures/plate.dds")],
    summaries,
    records: rec,
    ddsInfos: { "Textures/plate.dds": { info: ddsInfo(), error: null } },
  });
  const g = buildAssetGraph(input);
  const meshNode = g.nodes.find((n) => n.kind === "mesh")!;
  const matNode = g.nodes.find((n) => n.kind === "material")!;
  const texNode = g.nodes.find((n) => n.kind === "textureFile")!;
  const shaderNode = g.nodes.find((n) => n.kind === "shader")!;
  const skelNode = g.nodes.find((n) => n.kind === "skeleton")!;
  const bodyNode = g.nodes.find((n) => n.kind === "body")!;
  const animNode = g.nodes.find((n) => n.kind === "animation")!;
  const recNode = g.nodes.find((n) => n.kind === "record" && n.name === "item.itm_sword")!;
  assert.equal(meshNode.status, "used");
  assert.equal(matNode.status, "used");
  assert.equal(texNode.status, "used");
  assert.equal(shaderNode.status, "used");
  assert.equal(skelNode.status, "used", "skinned mesh links to the first skeleton");
  assert.equal(bodyNode.status, "used", "scene body_name links to body");
  assert.equal(animNode.status, "unused");
  assert.equal(recNode.status, "used");
  // Used-by
  assert.ok((g.usedBy.get(meshNode.id) ?? []).some((e) => e.from === recNode.id));
  assert.ok((g.usedBy.get(matNode.id) ?? []).some((e) => e.from === meshNode.id));
  assert.ok((g.usedBy.get(texNode.id) ?? []).some((e) => e.from === matNode.id && e.field === "diffuseA"));
  // No missing-texture diagnostic for empty "none" slots.
  assert.equal(g.diagnostics.filter((d) => d.code === "brf.missing_texture_file").length, 0);
  // Unused animation info diagnostic exists.
  assert.ok(g.diagnostics.some((d) => d.code === "graph.unused_object" && d.nodeId === animNode.id));
  assert.equal(g.brfOrder[0], "Resource/sword.brf");
  assert.equal(g.complete, true);
  // Duplicate records are reported separately.
  assert.equal(g.stats.records, 2);
});

test("graph reports missing mesh/texture/body/sound, unknown shader, unused and duplicate findings", () => {
  const summaries: ScannedSummary[] = [
    summary("Resource/first.brf", {
      meshes: [mesh("kept", "m_missing_tex"), mesh("old_mesh", "m_old")],
      materials: [
        mat("m_missing_tex", { diffuseA: "gone_tex", shaderName: "ghost_shader" }),
        mat("m_old", { diffuseA: "none", shaderName: "std_mapped" }),
      ],
      textures: [],
      shaders: ["std_mapped"],
    }),
    summary("Resource/second.brf", {
      meshes: [mesh("kept", "m_old")], // duplicate mesh name
      materials: [mat("m_old", { diffuseA: "none" })],
      shaders: ["std_mapped"],
    }),
  ];
  const rec = records({
    items: [
      record("item", "itm_missing", "items.uw", 3, [field("meshes", [["no_mesh", 0]])]),
      record("item", "itm_dup", "items.uw", 4, [field("name", "A", { written: true })]),
      record("item", "itm_dup", "other.uw", 9, [field("name", "B", { written: true })]),
    ],
    scenes: [record("scene", "scn_bad", "scenes.uw", 2, [field("body_name", "no_body")])],
    sounds: [record("sound", "snd_bad", "sounds.uw", 2, [field("field_3", ["missing.wav"])])],
  });
  const input = baseInput({
    files: [
      file("module.ini"),
      file("Resource/first.brf"),
      file("Resource/second.brf"),
      file("Textures/unused.dds"),
      file("Textures/shared.dds"),
      file("CommonRes/shared.dds"),
      file("Textures/broken.dds"),
    ],
    summaries,
    records: rec,
    ddsInfos: {
      "Textures/unused.dds": { info: ddsInfo({ warnings: [{ code: "dx10_header", detail: "DX10" }], dx10: true, warbandCompatible: false }), error: null },
      "Textures/shared.dds": { info: ddsInfo(), error: null },
      "CommonRes/shared.dds": { info: ddsInfo(), error: null },
      "Textures/broken.dds": { info: null, error: "not a valid DDS file" } satisfies DdsScanEntry,
    },
  });
  // module.ini in this test lists sword/unused which do not exist here -> unknown resource warnings.
  const g = buildAssetGraph(input);
  const codes = new Set(g.diagnostics.map((d) => d.code));
  assert.ok(codes.has("record.missing_mesh"));
  assert.ok(codes.has("record.missing_body"));
  assert.ok(codes.has("record.missing_sound"));
  assert.ok(codes.has("brf.missing_texture_file"), "gone_tex is missing");
  assert.ok(codes.has("brf.unknown_shader"), "ghost_shader is unknown");
  assert.ok(codes.has("graph.duplicate_object"), "kept mesh/m_old are duplicated");
  assert.ok(codes.has("graph.duplicate_record"), "itm_dup declared twice");
  assert.ok(codes.has("graph.duplicate_texture_file"), "shared.dds in two folders");
  assert.ok(codes.has("graph.unused_dds"), "unused.dds not referenced");
  assert.ok(codes.has("dds.compat"), "dx10 warning becomes dds.compat");
  assert.ok(codes.has("dds.broken"), "broken DDS reports error");
  assert.ok(codes.has("module.unknown_resource"), "module.ini lists missing BRF");
  const missingTex = g.diagnostics.find((d) => d.code === "brf.missing_texture_file")!;
  assert.ok((missingTex.tried ?? []).some((t) => t.includes("gone_tex.dds")));
  assert.ok((missingTex.tried ?? []).some((t) => t.endsWith("(yok)")));
  // Broken DDS node status + duplicate object status.
  assert.equal(g.nodeById.get("textureFile::Textures/broken.dds")?.status, "broken");
  assert.equal(g.nodeById.get("textureFile::Textures/unused.dds")?.status, "unused");
  const keptNodes = g.nodes.filter((n) => n.kind === "mesh" && n.name === "kept");
  assert.equal(keptNodes.length, 2);
  assert.ok(keptNodes.every((n) => n.status === "duplicate"));
  assert.ok(keptNodes.every((n) => n.extra.duplicateCount === 2 && n.extra.effectiveId === keptNodes[0].id));
  // Missing item record has missingCount 1.
  const missingRec = g.nodes.find((n) => n.name === "item.itm_missing")!;
  assert.equal(missingRec.extra.record?.missingCount, 1);
});

test("module.ini order warns when a BRF uses a sibling material loaded later", () => {
  const ini =
    "load_mod_resource = first\nload_mod_resource = second\nload_resource = missing_common\n";
  const summaries: ScannedSummary[] = [
    summary("Resource/second.brf", {
      meshes: [],
      materials: [mat("late_mat", { diffuseA: "none" })],
    }),
    summary("Resource/first.brf", {
      meshes: [mesh("early", "late_mat")],
      materials: [mat("late_mat", { diffuseA: "none" })],
      warnings: [
        "mesh 'early' material 'late_mat' is not in this file; resolved from sibling file 'second.brf'",
      ],
    }),
  ];
  // first.brf must not be treated as owning a local late_mat when the sibling note says otherwise.
  const g = buildAssetGraph(
    baseInput({
      moduleIniText: ini,
      summaries,
      records: records({ items: [record("item", "itm_early", "items.uw", 1, [field("meshes", [["early", 0]])])] }),
      files: [file("module.ini"), file("Resource/first.brf"), file("Resource/second.brf")],
    }),
  );
  assert.deepEqual(g.brfOrder, ["Resource/first.brf", "Resource/second.brf"]);
  const order = g.diagnostics.find((d) => d.code === "module.order");
  assert.ok(order, "module.order warning expected");
  assert.match(order!.message, /second\.brf/);
  assert.ok(g.diagnostics.some((d) => d.code === "brf.sibling_material"));
  // Cross-file material edge resolves to second.brf's material node.
  const matNode = g.nodes.find((n) => n.kind === "material" && n.name === "late_mat")!;
  assert.equal(matNode.scope, "Resource/second.brf");
  const firstMesh = g.nodes.find((n) => n.kind === "mesh" && n.name === "early")!;
  assert.ok(g.uses.get(firstMesh.id)?.some((e) => e.to === matNode.id));
  // load_resource common entry that is not in the workspace only yields a note (not an error).
  assert.ok(!g.diagnostics.some((d) => d.code === "module.unknown_resource" && d.message.includes("missing_common")));
});

test("partial scan marks graph incomplete and skips unused report without records", () => {
  const input = baseInput({
    complete: false,
    moduleIniText: null,
    summaries: [summary("Resource/sword.brf", { meshes: [mesh("m", "mat1")], materials: [mat("mat1")] })],
    files: [file("Resource/sword.brf")],
    records: null,
  });
  const g = buildAssetGraph(input);
  assert.equal(g.complete, false);
  assert.equal(g.module?.found, false);
  assert.equal(g.stats.unusedObjects, 0);
  assert.equal(g.stats.unusedDds, 0);
  assert.ok(g.scanNotes.some((n) => n.includes("module.ini bulunamadı")));
});
