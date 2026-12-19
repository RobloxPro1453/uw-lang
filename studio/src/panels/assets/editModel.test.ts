import test from "node:test";
import assert from "node:assert/strict";
import {
  applyOpsToDoc,
  buildAddMaterialOp,
  buildMaterialOps,
  isBrfObjectKind,
  materialFormFromDoc,
  parseFlagsText,
  textureFormatWithMips,
  toggleFlagBit,
} from "./editModel.ts";
import type { AssetBrfDoc, AssetMaterialDetail, BrfEditOp } from "../../api";

function baseDoc(): AssetBrfDoc {
  const mat: AssetMaterialDetail = {
    name: "body_mat",
    flags: 0x20,
    shaderName: "std_mapped",
    diffuseA: "body.dds",
    diffuseB: "none",
    bump: "bump.dds",
    environ: "none",
    specular: "spec.dds",
    specularCoeff: 8,
    specularColor: [0.8, 0.8, 0.8],
    unknownFlags: 0,
  };
  return {
    path: "C:/mod/Resource/a.brf",
    sizeBytes: 10,
    fingerprint: { size: 10, mtimeMs: 1, sha256: "a".repeat(64) },
    warband: true,
    rfver: 1,
    materials: [mat],
    shaders: [
      {
        name: "std_mapped",
        flags: 0,
        requirements: 0,
        technique: "std_mapped",
        alternates: [],
        options: [{ map: 0, colorOp: 2, alphaOp: 1, flags: 0 }],
        unknownFlags: 0,
        undefined: false,
      },
    ],
    textures: [{ name: "body.dds", flags: 0 }],
    meshes: [
      {
        name: "body_mesh",
        flags: 0x20000,
        materialName: "body_mat",
        vertexCount: 3,
        triangleCount: 1,
        boneGroups: 0,
        extraFrames: 0,
      },
    ],
    skeletons: [],
    animations: [],
    bodies: [],
    issues: [],
  };
}

test("parseFlagsText accepts hex/decimal and rejects junk", () => {
  assert.equal(parseFlagsText("0x20"), 0x20);
  assert.equal(parseFlagsText("0XFF"), 0xff);
  assert.equal(parseFlagsText("32"), 32);
  assert.equal(parseFlagsText(""), null);
  assert.equal(parseFlagsText("abc"), null);
  assert.equal(parseFlagsText("-1"), null);
  assert.equal(parseFlagsText("0x1FFFFFFFF"), null);
});

test("toggleFlagBit preserves unknown bits", () => {
  assert.equal(toggleFlagBit(0x80000001, 0, false), 0x80000000);
  assert.equal(toggleFlagBit(0x80000020, 0, true), 0x80000021);
  assert.equal(toggleFlagBit(0x80000021, 5, false), 0x80000001);
  assert.equal(toggleFlagBit(0, 1, true), 2);
});

test("isBrfObjectKind guards supported kinds", () => {
  assert.equal(isBrfObjectKind("material"), true);
  assert.equal(isBrfObjectKind("textureFile"), false);
});

test("buildMaterialOps emits minimal ops for changed fields only", () => {
  const doc = baseDoc();
  const orig = doc.materials[0];
  const form = materialFormFromDoc(orig);
  // No changes -> no ops.
  assert.deepEqual(buildMaterialOps(orig, form), { ops: [], errors: [] });

  form.name = "body_mat_v2";
  form.slots.bump = "normal.dds";
  form.slots.specular = "";
  form.coeffText = "12.5";
  form.rgbText = ["1", "0.5", "0.25"];
  form.flagsText = "0x21";
  const { ops, errors } = buildMaterialOps(orig, form);
  assert.deepEqual(errors, []);
  assert.equal(ops.length, 3);
  const first = ops[0] as Extract<BrfEditOp, { op: "setMaterial" }>;
  assert.equal(first.op, "setMaterial");
  assert.equal(first.name, "body_mat");
  assert.equal(first.newName, "body_mat_v2");
  assert.equal(first.flags, 0x21);
  assert.equal(first.coeff, 12.5);
  assert.deepEqual(first.specularRgb, [1, 0.5, 0.25]);
  assert.deepEqual(ops.slice(1), [
    { op: "setMaterial", name: "body_mat", slot: "bump", value: "normal.dds" },
    { op: "setMaterial", name: "body_mat", slot: "specular", value: "none" },
  ]);

  form.coeffText = "abc";
  const bad = buildMaterialOps(orig, form);
  assert.equal(bad.ops.length, 0);
  assert.ok(bad.errors.some((e) => e.includes("coeff")));
});

test("applyOpsToDoc previews rename, material, flags, duplicate/delete/add", () => {
  const doc = baseDoc();
  const ops: BrfEditOp[] = [
    { op: "setMaterial", name: "body_mat", newName: "mat2", slot: "diffuseA", value: "new.dds", flags: 0x21 },
    { op: "renameObject", kind: "texture", oldName: "body.dds", newName: "body_old.dds" },
    { op: "setFlags", kind: "mesh", name: "body_mesh", flags: 0x30000 },
    { op: "duplicateObject", kind: "material", source: "mat2", newName: "mat_copy" },
    { op: "addObject", kind: "shader", name: "custom_shader" },
    { op: "deleteObject", kind: "shader", name: "std_mapped" },
  ];
  const eff = applyOpsToDoc(doc, ops);
  assert.equal(eff.materials.length, 2);
  assert.equal(eff.materials[0].name, "mat2");
  assert.equal(eff.materials[0].diffuseA, "new.dds");
  assert.equal(eff.materials[0].flags, 0x21);
  assert.equal(eff.meshes[0].materialName, "mat2", "mesh material reference updated");
  assert.equal(eff.meshes[0].flags, 0x30000);
  assert.equal(eff.materials[1].name, "mat_copy");
  assert.equal(eff.materials[1].diffuseA, "new.dds");
  assert.equal(eff.shaders.length, 1);
  assert.equal(eff.shaders[0].name, "custom_shader");
  // The original document is untouched.
  assert.equal(doc.materials.length, 1);
  assert.equal(doc.materials[0].name, "body_mat");
  assert.equal(doc.meshes[0].materialName, "body_mat");
});

test("texture rename updates all five material slots in the preview", () => {
  const doc = baseDoc();
  const eff = applyOpsToDoc(doc, [{ op: "renameObject", kind: "texture", oldName: "body.dds", newName: "renamed.dds" }]);
  assert.equal(eff.materials[0].diffuseA, "renamed.dds");
  // Bump/specular were other files and stay unchanged.
  assert.equal(eff.materials[0].bump, "bump.dds");
});

test("new material builder uses template copy or shader fields", () => {
  const tpl = buildAddMaterialOp({
    name: "override_mat",
    shader: "",
    flagsText: "0x0",
    diffuseA: "",
    templatePath: "C:/Native/materials.brf",
    templateName: "native_mat",
  });
  assert.deepEqual(tpl, {
    op: {
      op: "addObject",
      kind: "material",
      name: "override_mat",
      fromPath: "C:/Native/materials.brf",
      fromName: "native_mat",
    },
    error: null,
  });
  const blank = buildAddMaterialOp({
    name: "new_mat",
    shader: "std_mapped",
    flagsText: "0x20",
    diffuseA: "",
  });
  assert.equal(blank.error, null);
  assert.deepEqual(blank.op, {
    op: "addObject",
    kind: "material",
    name: "new_mat",
    shader: "std_mapped",
    flags: 0x20,
    diffuseA: "none",
  });
  assert.ok(buildAddMaterialOp({ name: "", shader: "x", flagsText: "0", diffuseA: "" }).error);
  assert.ok(buildAddMaterialOp({ name: "m", shader: "", flagsText: "0", diffuseA: "" }).error);
});

test("texture format option builds nomip variants", () => {
  assert.equal(textureFormatWithMips("dds:dxt5", true), "dds:dxt5");
  assert.equal(textureFormatWithMips("dds:dxt5", false), "dds:dxt5:nomip");
});
