// Pure edit-draft model for the S25b Asset Atelier writes.
// No React/Tauri/DOM imports so Node tests can exercise it directly.
//
// The backend (`asset_brf_save`) is the authority; this module mirrors its
// operation semantics only to preview pending draft ops immediately (material
// form, Used-by, 3D texture slots) and to build minimal op batches from forms.

import type {
  AssetBrfDoc,
  AssetMaterialDetail,
  AssetShaderDetail,
  AssetTextureRefDetail,
  AssetMeshInfo,
  AssetNamedDetail,
  BrfEditOp,
  BrfObjectKind,
  ImageOutputFormat,
} from "../../api";

export type SlotName = "diffuseA" | "diffuseB" | "bump" | "environ" | "specular";

export const SLOT_NAMES: readonly SlotName[] = ["diffuseA", "diffuseB", "bump", "environ", "specular"];

export const OBJECT_KINDS: readonly BrfObjectKind[] = [
  "mesh",
  "material",
  "texture",
  "shader",
  "skeleton",
  "animation",
  "body",
];

export function isBrfObjectKind(kind: string): kind is BrfObjectKind {
  return (OBJECT_KINDS as readonly string[]).includes(kind);
}

function cloneMaterial(m: AssetMaterialDetail): AssetMaterialDetail {
  return { ...m, specularColor: [...m.specularColor] as [number, number, number] };
}

function cloneDoc(doc: AssetBrfDoc): AssetBrfDoc {
  return {
    ...doc,
    materials: doc.materials.map(cloneMaterial),
    shaders: doc.shaders.map((s) => ({ ...s, alternates: [...s.alternates], options: s.options.map((o) => ({ ...o })) })),
    textures: doc.textures.map((t) => ({ ...t })),
    meshes: doc.meshes.map((m) => ({ ...m })),
    skeletons: doc.skeletons.map((e) => ({ ...e })),
    animations: doc.animations.map((e) => ({ ...e })),
    bodies: doc.bodies.map((e) => ({ ...e })),
    issues: [...doc.issues],
  };
}

function blankMaterial(name: string, shader: string, diffuseA = "none"): AssetMaterialDetail {
  const s = (v: string) => (v.trim() === "" ? "none" : v);
  return {
    name,
    flags: 0,
    shaderName: shader,
    diffuseA: s(diffuseA),
    diffuseB: "none",
    bump: "none",
    environ: "none",
    specular: "none",
    specularCoeff: 0,
    specularColor: [0, 0, 0],
    unknownFlags: 0,
  };
}

function blankShader(name: string): AssetShaderDetail {
  return {
    name,
    flags: 0,
    requirements: 0,
    technique: name,
    alternates: [],
    options: [{ map: 0, colorOp: 2, alphaOp: 1, flags: 0 }],
    unknownFlags: 0,
    undefined: false,
  };
}

export type SourceResolver = (path: string | null | undefined) => AssetBrfDoc | undefined;

function findObject<T extends { name: string }>(list: T[], name: string): T | undefined {
  return list.find((e) => e.name === name);
}

/**
 * Applies a sequence of edit operations to a copy of `base` for live preview.
 * Unknown or impossible preview ops are skipped silently; the backend still
 * validates the real batch on save.
 */
export function applyOpsToDoc(
  base: AssetBrfDoc,
  ops: readonly BrfEditOp[],
  resolveSource?: SourceResolver,
): AssetBrfDoc {
  const doc = cloneDoc(base);
  const renameRefs = (kind: BrfObjectKind, oldName: string, newName: string): void => {
    if (kind === "material") {
      for (const mesh of doc.meshes) if (mesh.materialName === oldName) mesh.materialName = newName;
    } else if (kind === "texture") {
      for (const mat of doc.materials) {
        if (mat.diffuseA === oldName) mat.diffuseA = newName;
        if (mat.diffuseB === oldName) mat.diffuseB = newName;
        if (mat.bump === oldName) mat.bump = newName;
        if (mat.environ === oldName) mat.environ = newName;
        if (mat.specular === oldName) mat.specular = newName;
      }
    } else if (kind === "shader") {
      for (const mat of doc.materials) if (mat.shaderName === oldName) mat.shaderName = newName;
    }
  };
  const addFromSource = (kind: BrfObjectKind, name: string, src: AssetBrfDoc, srcName: string): void => {
    if (kind === "material") {
      const e = findObject(src.materials, srcName);
      if (e && !findObject(doc.materials, name)) doc.materials.push({ ...cloneMaterial(e), name });
    } else if (kind === "shader") {
      const e = findObject(src.shaders, srcName);
      if (e && !findObject(doc.shaders, name)) doc.shaders.push({ ...e, name, alternates: [...e.alternates], options: e.options.map((o) => ({ ...o })) });
    } else if (kind === "texture") {
      const e = findObject(src.textures, srcName);
      if (e && !findObject(doc.textures, name)) doc.textures.push({ ...e, name });
    } else if (kind === "mesh") {
      const e = findObject(src.meshes, srcName);
      if (e && !findObject(doc.meshes, name)) doc.meshes.push({ ...e, name });
    } else if (kind === "skeleton") {
      const e = findObject(src.skeletons, srcName);
      if (e && !findObject(doc.skeletons, name)) doc.skeletons.push({ ...e, name });
    } else if (kind === "animation") {
      const e = findObject(src.animations, srcName);
      if (e && !findObject(doc.animations, name)) doc.animations.push({ ...e, name });
    } else if (kind === "body") {
      const e = findObject(src.bodies, srcName);
      if (e && !findObject(doc.bodies, name)) doc.bodies.push({ ...e, name });
    }
  };

  for (const op of ops) {
    switch (op.op) {
      case "renameObject": {
        const list: Array<{ name: string }> | null =
          op.kind === "material"
            ? doc.materials
            : op.kind === "mesh"
              ? doc.meshes
              : op.kind === "texture"
                ? doc.textures
                : op.kind === "shader"
                  ? doc.shaders
                  : op.kind === "skeleton"
                    ? doc.skeletons
                    : op.kind === "animation"
                      ? doc.animations
                      : doc.bodies;
        const e = list ? (findObject(list, op.oldName) as { name: string } | undefined) : undefined;
        if (e) {
          e.name = op.newName;
          renameRefs(op.kind, op.oldName, op.newName);
        }
        break;
      }
      case "setFlags": {
        const e =
          op.kind === "material"
            ? findObject(doc.materials, op.name)
            : op.kind === "mesh"
              ? findObject(doc.meshes, op.name)
              : op.kind === "texture"
                ? findObject(doc.textures, op.name)
                : op.kind === "shader"
                  ? findObject(doc.shaders, op.name)
                  : undefined;
        if (e) e.flags = op.flags >>> 0;
        break;
      }
      case "setMaterial": {
        const mat = findObject(doc.materials, op.name);
        if (!mat) break;
        if (op.flags !== undefined && op.flags !== null) mat.flags = op.flags >>> 0;
        if (op.shader !== undefined && op.shader !== null) mat.shaderName = op.shader;
        if (op.slot && op.value !== undefined && op.value !== null) mat[op.slot] = op.value.trim() === "" ? "none" : op.value;
        if (op.coeff !== undefined && op.coeff !== null) mat.specularCoeff = op.coeff;
        if (op.specularRgb) mat.specularColor = [...op.specularRgb] as [number, number, number];
        if (op.newName && op.newName !== mat.name) {
          const oldName = mat.name;
          mat.name = op.newName;
          renameRefs("material", oldName, op.newName);
        }
        break;
      }
      case "deleteObject": {
        if (op.kind === "material") doc.materials = doc.materials.filter((e) => e.name !== op.name);
        else if (op.kind === "mesh") doc.meshes = doc.meshes.filter((e) => e.name !== op.name);
        else if (op.kind === "texture") doc.textures = doc.textures.filter((e) => e.name !== op.name);
        else if (op.kind === "shader") doc.shaders = doc.shaders.filter((e) => e.name !== op.name);
        else if (op.kind === "skeleton") doc.skeletons = doc.skeletons.filter((e) => e.name !== op.name);
        else if (op.kind === "animation") doc.animations = doc.animations.filter((e) => e.name !== op.name);
        else doc.bodies = doc.bodies.filter((e) => e.name !== op.name);
        break;
      }
      case "duplicateObject": {
        addFromSource(op.kind, op.newName, doc, op.source);
        break;
      }
      case "addObject": {
        if (op.fromPath && op.fromName) {
          const src = resolveSource?.(op.fromPath);
          if (src) addFromSource(op.kind, op.name, src, op.fromName);
          break;
        }
        if (op.kind === "material") {
          if (!findObject(doc.materials, op.name)) {
            const mat = blankMaterial(op.name, op.shader ?? "", op.diffuseA ?? "none");
            mat.flags = (op.flags ?? 0) >>> 0;
            if (op.diffuseB) mat.diffuseB = op.diffuseB.trim() === "" ? "none" : op.diffuseB;
            if (op.bump) mat.bump = op.bump.trim() === "" ? "none" : op.bump;
            if (op.environ) mat.environ = op.environ.trim() === "" ? "none" : op.environ;
            if (op.specular) mat.specular = op.specular.trim() === "" ? "none" : op.specular;
            if (op.coeff !== undefined && op.coeff !== null) mat.specularCoeff = op.coeff;
            if (op.specularRgb) mat.specularColor = [...op.specularRgb] as [number, number, number];
            doc.materials.push(mat);
          }
        } else if (op.kind === "shader") {
          if (!findObject(doc.shaders, op.name)) doc.shaders.push({ ...blankShader(op.name), flags: (op.flags ?? 0) >>> 0 });
        } else if (op.kind === "texture") {
          if (!findObject(doc.textures, op.name)) doc.textures.push({ name: op.name, flags: (op.flags ?? 0) >>> 0 });
        } else if (op.kind === "mesh") {
          if (!findObject(doc.meshes, op.name)) {
            doc.meshes.push({
              name: op.name,
              flags: (op.flags ?? 0) >>> 0,
              materialName: op.shader ?? op.diffuseA ?? "",
              vertexCount: 0,
              triangleCount: 0,
              boneGroups: 0,
              extraFrames: 0,
            });
          }
        }
        break;
      }
    }
  }
  return doc;
}

export interface MaterialDraftForm {
  name: string;
  shaderName: string;
  /** Raw flags as hex (`0x1F`) or decimal text. */
  flagsText: string;
  slots: Record<SlotName, string>;
  coeffText: string;
  rgbText: [string, string, string];
}

export function materialFormFromDoc(mat: AssetMaterialDetail): MaterialDraftForm {
  return {
    name: mat.name,
    shaderName: mat.shaderName,
    flagsText: `0x${(mat.flags >>> 0).toString(16).toUpperCase()}`,
    slots: {
      diffuseA: mat.diffuseA || "none",
      diffuseB: mat.diffuseB || "none",
      bump: mat.bump || "none",
      environ: mat.environ || "none",
      specular: mat.specular || "none",
    },
    coeffText: String(mat.specularCoeff),
    rgbText: [0, 1, 2].map((i) => String(Number(mat.specularColor[i]?.toFixed(6) ?? 0))) as [string, string, string],
  };
}

export function parseFlagsText(text: string): number | null {
  const t = text.trim().toLowerCase();
  if (!t) return null;
  const parsed = /^0x[0-9a-f]+$/.test(t)
    ? Number.parseInt(t.slice(2), 16)
    : /^[0-9]+$/.test(t)
      ? Number.parseInt(t, 10)
      : Number.NaN;
  if (!Number.isFinite(parsed) || parsed < 0 || parsed > 0xffffffff) return null;
  return parsed >>> 0;
}

export function toggleFlagBit(flags: number, bit: number, on: boolean): number {
  const mask = (1 << bit) >>> 0;
  return on ? (flags | mask) >>> 0 : (flags & ~mask) >>> 0;
}

export interface MaterialOpsResult {
  ops: BrfEditOp[];
  errors: string[];
}

/** Builds one `setMaterial` batch for the changed fields of a material form. */
export function buildMaterialOps(original: AssetMaterialDetail, draft: MaterialDraftForm): MaterialOpsResult {
  const ops: BrfEditOp[] = [];
  const errors: string[] = [];
  const op: Extract<BrfEditOp, { op: "setMaterial" }> = { op: "setMaterial", name: original.name };
  let changed = false;

  const newName = draft.name.trim();
  if (!newName) errors.push("Materyal adı boş olamaz.");
  else if (newName !== original.name) {
    op.newName = newName;
    changed = true;
  }
  const shader = draft.shaderName.trim();
  if (!shader) errors.push("Shader adı boş olamaz.");
  else if (shader !== original.shaderName) {
    op.shader = shader;
    changed = true;
  }
  const flags = parseFlagsText(draft.flagsText);
  if (flags === null) errors.push("Bayrak değeri geçersiz (0x1F veya ondalık sayı yazın).");
  else if (flags !== (original.flags >>> 0)) {
    op.flags = flags;
    changed = true;
  }
  const coeff = Number(draft.coeffText.trim());
  if (!Number.isFinite(coeff) || coeff < 0) errors.push("Specular coeff sonlu ve negatif olmayan bir sayı olmalı.");
  const rgb = draft.rgbText.map((t) => Number(t.trim()));
  rgb.forEach((v, i) => {
    if (!Number.isFinite(v) || v < 0) errors.push(`Specular RGB bileşeni ${i + 1} geçersiz.`);
  });

  const coeffChanged = Number.isFinite(coeff) && coeff >= 0 && coeff !== original.specularCoeff;
  const rgbChanged = rgb.some((v, i) => Number.isFinite(v) && v >= 0 && v !== original.specularColor[i]);
  if (coeffChanged) {
    op.coeff = coeff;
    changed = true;
  }
  if (rgbChanged) {
    op.specularRgb = rgb.map((v, i) => (Number.isFinite(v) && v >= 0 ? v : original.specularColor[i])) as [number, number, number];
    changed = true;
  }
  void SLOT_NAMES;
  // Slots are emitted as separate ops because setMaterial carries one slot.
  const slotOps: BrfEditOp[] = [];
  for (const slot of SLOT_NAMES) {
    const raw = (draft.slots[slot] ?? "").trim();
    const value = raw === "" ? "none" : raw;
    const orig = original[slot] || "none";
    if (value !== orig) {
      slotOps.push({ op: "setMaterial", name: original.name, slot, value });
    }
  }
  if (changed) ops.push(op);
  ops.push(...slotOps);
  if (errors.length > 0) return { ops: [], errors };
  return { ops, errors: [] };
}

export interface NewMaterialInput {
  name: string;
  shader: string;
  flagsText: string;
  diffuseA: string;
  templatePath?: string | null;
  templateName?: string | null;
}

export function buildAddMaterialOp(input: NewMaterialInput): { op: BrfEditOp | null; error: string | null } {
  const name = input.name.trim();
  if (!name) return { op: null, error: "Yeni materyal adı boş olamaz." };
  if (input.templatePath && input.templateName) {
    return {
      op: { op: "addObject", kind: "material", name, fromPath: input.templatePath, fromName: input.templateName },
      error: null,
    };
  }
  const shader = input.shader.trim();
  if (!shader) return { op: null, error: "Yeni materyal için shader seçin (mevcut bir shader adı)." };
  const flags = parseFlagsText(input.flagsText || "0x0");
  if (flags === null) return { op: null, error: "Bayrak değeri geçersiz." };
  const da = input.diffuseA.trim();
  return {
    op: {
      op: "addObject",
      kind: "material",
      name,
      shader,
      flags,
      diffuseA: da === "" ? "none" : da,
    },
    error: null,
  };
}

/** Allowed contextual texture save formats + honest lossy labels. */
export interface TextureFormatOption {
  id: ImageOutputFormat;
  label: string;
  note: string;
}

export const TEXTURE_FORMATS: readonly TextureFormatOption[] = [
  { id: "dds:dxt1", label: "DXT1 / BC1 + mip", note: "1-bit alfa; renk kayıplı, en küçük dosya." },
  { id: "dds:dxt3", label: "DXT3 / BC2 + mip", note: "4-bit keskin alfa; renk kayıplı." },
  { id: "dds:dxt5", label: "DXT5 / BC3 + mip", note: "Yumuşak alfa; renk kayıplı." },
  { id: "dds:bc5", label: "BC5 / ATI2 + mip", note: "İki kanal (normal haritası); RGB tek kanala sıkışır." },
  { id: "dds:rgba8", label: "RGBA8 (sıkıştırılmamış) + mip", note: "Kayıpsız renk/alfa; dosya çok büyük." },
];

export function textureFormatWithMips(base: ImageOutputFormat, mips: boolean): ImageOutputFormat {
  if (mips) return base;
  return `${base}:nomip` as ImageOutputFormat;
}

/** Formats a SHA-256 for short UI display. */
export function shortSha(sha: string | null | undefined): string {
  if (!sha) return "-";
  return sha.length > 12 ? `${sha.slice(0, 12)}…` : sha;
}

export function kindCount(doc: AssetBrfDoc, kind: BrfObjectKind): number {
  switch (kind) {
    case "mesh":
      return doc.meshes.length;
    case "material":
      return doc.materials.length;
    case "texture":
      return doc.textures.length;
    case "shader":
      return doc.shaders.length;
    case "skeleton":
      return doc.skeletons.length;
    case "animation":
      return doc.animations.length;
    case "body":
      return doc.bodies.length;
  }
}

export function textureRefList(doc: AssetBrfDoc): AssetTextureRefDetail[] {
  return doc.textures;
}
export function meshList(doc: AssetBrfDoc): AssetMeshInfo[] {
  return doc.meshes;
}
export function namedList(doc: AssetBrfDoc, kind: "skeleton" | "animation" | "body"): AssetNamedDetail[] {
  return kind === "skeleton" ? doc.skeletons : kind === "animation" ? doc.animations : doc.bodies;
}
