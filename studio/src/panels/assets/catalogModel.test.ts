// Unit tests for the pure S25a catalog-tree model.
// Run with: node --test src/panels/assets/catalogModel.test.ts

import test from "node:test";
import assert from "node:assert/strict";
import type { BrfMaterial, BrfMeshSummary, BrfSummary, FileEntry, TableField, TableRecord } from "../../api";
import { buildAssetGraph } from "./assetGraph.ts";
import { buildCatalogRows, defaultExpandedKeys, toggleExpanded } from "./catalogModel.ts";
import type { DdsInfo, GraphInput, ScannedSummary } from "./types.ts";

const WS = "C:/mod";

function file(rel: string): FileEntry {
  const name = rel.split("/").pop() ?? rel;
  const dot = name.lastIndexOf(".");
  return { path: `${WS}/${rel}`, rel, name, kind: "file", ext: dot >= 0 ? name.slice(dot + 1).toLowerCase() : "" };
}

function mesh(name: string, materialName: string): BrfMeshSummary {
  return {
    name, materialName, flags: 0x20000, vertexCount: 3, positionCount: 3, triangleCount: 1,
    extraFrames: 0, boneGroups: 0, bbox: null, hasTangents: false, warbandFormat: true,
    textureName: null, texturePath: null,
  };
}

function mat(name: string, diffuseA: string): BrfMaterial {
  return {
    name, flags: 0x20, shaderName: "std_mapped", diffuseA, diffuseB: "none", bump: "none",
    environ: "none", specular: "none", specularCoeff: 1, specularColor: [1, 1, 1],
  };
}

function field(name: string, value: unknown): TableField {
  return { name, ty: "raw", written: true, value, text: "" };
}

function rec(kind: string, id: string, filePath: string, line: number, fields: TableField[]): TableRecord {
  return { kind, id, mode: "new", like: null, file: filePath, line, error: null, fields };
}

function makeGraph() {
  const summaries: ScannedSummary[] = [
    {
      rel: "Resource/sword.brf",
      path: `${WS}/Resource/sword.brf`,
      error: null,
      summary: {
        path: `${WS}/Resource/sword.brf`, fileName: "sword.brf", sizeBytes: 100, warband: true, rfver: 1,
        meshes: [mesh("sword_0", "sword_mat"), mesh("old_mesh", "old_mat")],
        materials: [mat("sword_mat", "plate"), mat("old_mat", "missing_tex")],
        textures: [], shaders: ["std_mapped"], skeletons: [], skeletonAnims: [], bodies: [], warnings: [],
      } satisfies BrfSummary,
    },
    {
      rel: "Resource/other.brf",
      path: `${WS}/Resource/other.brf`,
      error: null,
      summary: {
        path: `${WS}/Resource/other.brf`, fileName: "other.brf", sizeBytes: 100, warband: true, rfver: 1,
        meshes: [mesh("sword_0", "sword_mat")], materials: [mat("sword_mat", "none")],
        textures: [], shaders: ["std_mapped"], skeletons: [], skeletonAnims: [], bodies: [], warnings: [],
      } satisfies BrfSummary,
    },
  ];
  const ddsInfos: Record<string, { info: DdsInfo | null; error: string | null }> = {
    "Textures/plate.dds": {
      info: {
        width: 64, height: 64, format: "DXT1 / BC1", fourcc: "DXT1", dx10: false, flags: 0, caps: 0,
        declaredMipCount: 1, mipCount: 1, levels: [], dataBytes: 1, fileBytes: 1, expectedMaxMips: 7,
        warbandCompatible: true, canPreview: true, warnings: [],
      },
      error: null,
    },
  };
  const input: GraphInput = {
    workspace: WS,
    moduleIniPath: `${WS}/module.ini`,
    moduleIniRel: "module.ini",
    moduleIniText: "load_mod_resource = sword\n",
    files: [file("module.ini"), file("Resource/sword.brf"), file("Resource/other.brf"), file("Textures/plate.dds"), file("Textures/plate.png")],
    listingTruncated: false,
    summaries,
    records: {
      tables: {
        items: [
          rec("item", "itm_sword", "items.uw", 4, [field("meshes", [["sword_0", 0]])]),
          rec("item", "itm_bare", "items.uw", 9, [field("price", 10)]),
        ],
      },
      schemas: [], warnings: [], atlasFound: true, truncated: false, coreProject: true,
    },
    ddsInfos,
    complete: true,
  };
  return buildAssetGraph(input);
}

test("catalog builds module, BRF tree, folders and records sections", () => {
  const g = makeGraph();
  const expanded = defaultExpandedKeys();
  expanded.add("node:brf::Resource/sword.brf");
  expanded.add("node:brf::Resource/other.brf");
  expanded.add("grp:brf::Resource/sword.brf:meshes");
  expanded.add("grp:rec:items");
  const rows = buildCatalogRows(g, { search: "", filter: "all", expanded });
  assert.equal(rows[0].icon, "module");
  assert.ok(rows.some((r) => r.key === "sec:brf" && r.expanded));
  assert.ok(rows.some((r) => r.key === "node:brf::Resource/sword.brf" && r.expanded));
  assert.ok(rows.some((r) => r.label === "Mesh'ler" && r.count === 2));
  assert.ok(rows.some((r) => r.kind === "node" && r.label === "sword_0"));
  assert.ok(rows.some((r) => r.key === "sec:tex"));
  assert.ok(rows.some((r) => r.key === "dir:tex:Textures/"));
  assert.ok(rows.some((r) => r.label === "item.itm_sword"), "asset-bearing record listed");
  assert.ok(!rows.some((r) => r.label === "item.itm_bare"), "record without asset refs is not in the catalog");
  // Collapsed BRF hides objects.
  const collapsed = buildCatalogRows(g, { search: "", filter: "all", expanded: defaultExpandedKeys() });
  assert.ok(!collapsed.some((r) => r.kind === "node" && r.label === "sword_0"));
  // Toggle helper.
  const toggled = toggleExpanded(new Set(), "x");
  assert.ok(toggled.has("x"));
  assert.ok(!toggleExpanded(toggled, "x").has("x"));
});

test("catalog filters: used, unused, missing, duplicate, broken auto-expand matches", () => {
  const g = makeGraph();
  const expanded = defaultExpandedKeys();
  const unused = buildCatalogRows(g, { search: "", filter: "unused", expanded });
  assert.ok(unused.some((r) => r.label === "old_mesh"));
  assert.ok(unused.some((r) => r.label === "plate.png"));
  assert.ok(!unused.some((r) => r.label === "item.itm_sword"), "used record hidden by unused filter");
  const missing = buildCatalogRows(g, { search: "", filter: "missing", expanded });
  assert.ok(missing.some((r) => r.label === "old_mat"), "material with missing texture is in missing filter");
  const dup = buildCatalogRows(g, { search: "", filter: "duplicate", expanded });
  assert.ok(dup.some((r) => r.label === "sword_0"));
  assert.ok(dup.some((r) => r.label === "sword_mat"));
  const used = buildCatalogRows(g, { search: "", filter: "used", expanded });
  assert.ok(used.some((r) => r.label === "item.itm_sword"));
  assert.ok(used.some((r) => r.label === "plate.dds"));
  assert.ok(!used.some((r) => r.label === "old_mesh"));
  assert.ok(!used.some((r) => r.label === "sword_0"), "duplicate objects are not in the used filter");
});

test("catalog search matches object names and expands ancestors; BRF name search lists its objects", () => {
  const g = makeGraph();
  const rows = buildCatalogRows(g, { search: "old_mesh", filter: "all", expanded: new Set() });
  assert.ok(rows.some((r) => r.kind === "node" && r.label === "old_mesh"));
  assert.ok(rows.some((r) => r.key === "sec:brf" && r.expanded));
  assert.ok(rows.some((r) => r.key === "node:brf::Resource/sword.brf" && r.expanded));
  assert.ok(!rows.some((r) => r.label === "sword_0"));
  const byFile = buildCatalogRows(g, { search: "sword.brf", filter: "all", expanded: new Set() });
  assert.ok(byFile.some((r) => r.label === "sword.brf" && r.expanded));
  assert.ok(byFile.some((r) => r.label === "sword_0"), "children of matching BRF remain visible");
  // Turkish lowercase search.
  const tr = buildCatalogRows(g, { search: "ÇARPIŞMA", filter: "all", expanded: new Set() });
  assert.equal(tr.length, 1, "only the module anchor when nothing matches");
});
