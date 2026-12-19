// S25a — read-only module asset graph engine (pure TypeScript, no Tauri/DOM).
//
// Builds one dependency graph from module.ini + workspace files + BRF
// summaries + .uw project records + DDS header inspections:
//   record -> mesh -> material -> shader / 5 texture slots -> texture file
//   record -> body / audio, mesh -> skeleton
// and derives unused / missing / duplicate findings from it.
//
// Everything here is deterministic and unit-tested with plain Node
// (`node --test src/panels/assets/assetGraph.test.ts`). The Tauri scan
// orchestrator (assetScan.ts) only feeds this engine and never writes files.

import type {
  BrfMaterial,
  FileEntry,
  TableField,
  TableRecord,
} from "../../api";
import {
  KIND_LABELS,
  MATERIAL_SLOTS,
  type AssetEdge,
  type AssetGraph,
  type AssetNode,
  type AssetTab,
  type DdsScanEntry,
  type EdgeKind,
  type GraphDiagnostic,
  type GraphInput,
  type GraphRecordExtra,
  type GraphSeverity,
  type GraphStats,
  type JumpTarget,
  type ModuleIniEntry,
  type ModuleIniSummary,
  type NodeKind,
  type RecordRef,
  type ScannedSummary,
  type SlotResolution,
  type TextureSlotUser,
  type UsageStatus,
} from "./types.ts";

// --- Path helpers -----------------------------------------------------------

export function normRel(p: string): string {
  return p
    .replace(/\\/g, "/")
    .replace(/^\.\//, "")
    .replace(/\/+/g, "/")
    .replace(/^\/+/, "")
    .replace(/\/+$/, "");
}

/** Hidden/tool folders never participate in the asset scan. */
export function isExcludedRel(rel: string): boolean {
  const l = normRel(rel).toLowerCase();
  if (l === ".uw-studio" || l.startsWith(".uw-studio/")) return true;
  for (const d of [".git/", "node_modules/", "target/"]) {
    if (l.startsWith(d)) return true;
  }
  return false;
}

export function dirnameRel(rel: string): string {
  const n = normRel(rel);
  const i = n.lastIndexOf("/");
  return i >= 0 ? n.slice(0, i) : "";
}

export function basenameRel(rel: string): string {
  const n = normRel(rel);
  const i = n.lastIndexOf("/");
  return i >= 0 ? n.slice(i + 1) : n;
}

function extOfName(name: string): string {
  const i = name.lastIndexOf(".");
  return i >= 0 ? name.slice(i + 1).toLowerCase() : "";
}

function stripExt(name: string): string {
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(0, i) : name;
}

function normJoin(parts: string[]): string {
  const out: string[] = [];
  for (const part of parts) {
    for (const seg of normRel(part).split("/")) {
      if (!seg || seg === ".") continue;
      if (seg === "..") {
        if (out.length > 0) out.pop();
        continue;
      }
      out.push(seg);
    }
  }
  return out.join("/");
}

export function resolveAbsPath(workspace: string, file: string): string {
  const norm = file.replace(/\\/g, "/");
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
}

const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);
const AUDIO_EXTS = new Set(["ogg", "wav", "mp3", "snd"]);

// --- module.ini parser (tolerant, comment-aware, unknown keys kept) ---------

function unquote(v: string): string {
  const t = v.trim();
  if (t.length >= 2 && ((t.startsWith('"') && t.endsWith('"')) || (t.startsWith("'") && t.endsWith("'")))) {
    return t.slice(1, -1);
  }
  return t;
}

export function parseModuleIni(
  text: string,
  path: string,
  rel: string,
  found = true,
  error?: string,
): ModuleIniSummary {
  const entries: ModuleIniEntry[] = [];
  const loadResources: ModuleIniEntry[] = [];
  const loadModResources: ModuleIniEntry[] = [];
  const flags: Record<string, string> = {};
  const lines = text.replace(/^\uFEFF/, "").split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    let line = lines[i];
    // `#` starts a comment, including after a value (`0.7#plus` in real mods).
    const hash = line.indexOf("#");
    if (hash >= 0) line = line.slice(0, hash);
    const trimmed = line.trim();
    if (!trimmed) continue;
    const eq = trimmed.indexOf("=");
    if (eq < 0) {
      // Section header or bare token: keep as an unknown entry, never error.
      entries.push({ key: trimmed.toLowerCase(), value: "", line: i + 1, raw: lines[i] });
      continue;
    }
    const key = trimmed.slice(0, eq).trim().toLowerCase();
    const value = trimmed.slice(eq + 1).trim();
    const entry: ModuleIniEntry = { key, value, line: i + 1, raw: lines[i] };
    entries.push(entry);
    if (key === "load_resource") loadResources.push(entry);
    else if (key === "load_mod_resource") loadModResources.push(entry);
    else flags[key] = value;
  }
  return {
    path,
    rel,
    found,
    entries,
    loadResources,
    loadModResources,
    flags,
    lineCount: lines.length,
    error,
  };
}

export function emptyModuleIni(path: string, rel: string, error?: string): ModuleIniSummary {
  return {
    path,
    rel,
    found: false,
    entries: [],
    loadResources: [],
    loadModResources: [],
    flags: {},
    lineCount: 0,
    error,
  };
}

// --- Record asset reference extraction --------------------------------------

function cleanToken(s: string): string {
  return s.trim().replace(/^[\[("']+/, "").replace(/[\])"']+$/, "").trim();
}

function validAssetName(s: string): boolean {
  const t = cleanToken(s);
  return t !== "" && t.toLowerCase() !== "none" && t !== "0";
}

function collectValueNames(v: unknown, out: string[]): void {
  if (typeof v === "string") {
    const t = cleanToken(v);
    if (t) out.push(t);
    return;
  }
  if (Array.isArray(v)) {
    if (
      v.length === 2 &&
      typeof v[0] === "string" &&
      (typeof v[1] === "number" ||
        (typeof v[1] === "string" && /^-?\d+$/.test(v[1].trim())))
    ) {
      // Kit tuple form `(mesh_name, bits)` — keep the first element only.
      const t = cleanToken(v[0]);
      if (t) out.push(t);
      return;
    }
    for (const el of v) collectValueNames(el, out);
    return;
  }
  if (v && typeof v === "object") {
    const o = v as Record<string, unknown>;
    if (Array.isArray(o.list)) {
      collectValueNames(o.list, out);
      return;
    }
    if (typeof o.name === "string") collectValueNames(o.name, out);
  }
}

function textListTokens(text: string): string[] {
  const t = text.trim().replace(/^\[/, "").replace(/\]$/, "");
  if (!t) return [];
  const out: string[] = [];
  for (const chunk of t.split(",")) {
    let c = chunk.trim().replace(/^[\[("']+/, "");
    c = c.split(/\s+/)[0] ?? "";
    c = cleanToken(c);
    if (!c || /^-?\d+(\.\d+)?$/.test(c)) continue;
    out.push(c);
  }
  return out;
}

function fieldNames(field: TableField, mode: "list" | "single"): string[] {
  const out: string[] = [];
  if (mode === "list") {
    collectValueNames(field.value, out);
  } else if (typeof field.value === "string") {
    const t = cleanToken(field.value);
    if (t) out.push(t);
  } else if (field.value !== null && typeof field.value === "object") {
    collectValueNames(field.value, out);
  }
  if (out.length === 0 && field.text.trim()) {
    if (mode === "list") {
      out.push(...textListTokens(field.text));
    } else {
      const t = cleanToken(field.text.trim().replace(/^\[/, "").replace(/\]$/, ""));
      if (t) out.push(t);
    }
  }
  return out;
}

export interface RecordAssetRefs {
  meshes: string[];
  bodies: string[];
  sounds: string[];
  tracks: string[];
  /** Names of the written fields that produced asset references. */
  assetFields: string[];
}

/**
 * Asset references declared directly by one project record. Only fields the
 * project itself writes (`written !== false`) are used: inherited atlas/Native
 * values live in the base module's resources, not in this workspace, so
 * checking them here would raise false "missing" findings.
 */
export function extractAssetRefs(record: TableRecord): RecordAssetRefs {
  const res: RecordAssetRefs = { meshes: [], bodies: [], sounds: [], tracks: [], assetFields: [] };
  const kind = (record.kind || "").toLowerCase();
  const pushUnique = (arr: string[], names: string[], fieldName: string): void => {
    let added = false;
    for (const raw of names) {
      if (!validAssetName(raw)) continue;
      const n = cleanToken(raw);
      if (!arr.includes(n)) arr.push(n);
      added = true;
    }
    if (added && !res.assetFields.includes(fieldName)) res.assetFields.push(fieldName);
  };
  for (const field of record.fields ?? []) {
    if (field.written === false) continue;
    const n = field.name;
    if (n === "meshes" || n === "mesh") {
      pushUnique(res.meshes, fieldNames(field, "list"), n);
    } else if (n === "mesh_name") {
      pushUnique(res.meshes, fieldNames(field, "single"), n);
    } else if (kind === "scene" && n === "body_name") {
      pushUnique(res.bodies, fieldNames(field, "single"), n);
    } else if (kind === "sound" && n === "field_3") {
      pushUnique(res.sounds, fieldNames(field, "list"), n);
    } else if (n === "track_file") {
      pushUnique(res.tracks, fieldNames(field, "single"), n);
    }
  }
  return res;
}

// --- Small helpers ----------------------------------------------------------

function jumpTabForKind(kind: NodeKind): AssetTab {
  switch (kind) {
    case "mesh":
    case "brf":
      return "3b";
    case "material":
    case "shader":
      return "materyal";
    case "textureFile":
    case "textureRef":
      return "doku";
    case "skeleton":
    case "animation":
      return "iskelet";
    case "body":
      return "carpisma";
    case "audioFile":
      return "ses";
    case "record":
      return "tanilama";
    default:
      return "tanilama";
  }
}

const OBJECT_KINDS: readonly NodeKind[] = [
  "mesh",
  "material",
  "textureRef",
  "shader",
  "skeleton",
  "animation",
  "body",
];

interface NormalizedFile extends FileEntry {
  rel: string;
  ext: string;
}

function normalizeFile(e: FileEntry): NormalizedFile {
  const rel = normRel(e.rel || e.name);
  const ext = (e.ext || extOfName(e.name)).replace(/^\./, "").toLowerCase();
  return { ...e, rel, ext };
}

function translateBrfWarning(raw: string): string {
  if (/has flags/i.test(raw)) return `Standart dışı mesh bayrağı (ham korunur): ${raw}`;
  if (/rfver/i.test(raw)) return `rfver değeri beklenenden farklı (ham korunur): ${raw}`;
  if (/missing end|end\b/i.test(raw)) return `BRF 'end' bölümü eksik ya da bozuk: ${raw}`;
  if (/unknown.*section|section tag/i.test(raw)) return `Bilinmeyen BRF bölümü: ${raw}`;
  return `BRF uyarısı: ${raw}`;
}

const DDS_WARNING_TEXT: Record<string, { severity: GraphSeverity; text: string }> = {
  dx10_header: { severity: "info", text: "DX10 uzantılı başlık: Warband klasik DX9 başlığı bekler." },
  non_power_of_two: { severity: "info", text: "Boyut 2'nin kuvveti değil (NPOT)." },
  single_mip_level: { severity: "info", text: "Mip zinciri yok (tek seviye); uzakta titreme olabilir." },
  partial_mip_chain: { severity: "info", text: "Mip zinciri tam değil." },
  trailing_data: { severity: "info", text: "Son mip seviyesinden sonra fazla bayt var (yok sayılır)." },
  mip_count_mismatch: { severity: "warning", text: "Başlıktaki mip sayısı veriyle uyuşmuyor." },
  not_2d_texture: { severity: "warning", text: "Küp haritası, dizi ya da hacim dokusu; 2B doku değil." },
  non_classic_format: { severity: "warning", text: "Biçim klasik Warband DX9 kümesinin dışında." },
  unsupported_format: { severity: "warning", text: "Bu DDS başlığı/biçimi çözülemiyor." },
};

function rankForFolder(rel: string): number {
  const l = rel.toLowerCase();
  if (l.startsWith("textures/")) return 0;
  if (l.startsWith("commonres/")) return 1;
  if (l.startsWith("resource/")) return 2;
  return 3;
}

// --- Graph builder ----------------------------------------------------------

export function buildAssetGraph(input: GraphInput): AssetGraph {
  const t0 = Date.now();
  const workspace = input.workspace;
  const notes: string[] = [...(input.extraNotes ?? [])];
  const files = input.files
    .map(normalizeFile)
    .filter((f) => f.kind === "file" && !isExcludedRel(f.rel));
  const dirs = input.files.map(normalizeFile).filter((f) => f.kind === "dir");

  const nodes: AssetNode[] = [];
  const nodeById = new Map<string, AssetNode>();
  const edges: AssetEdge[] = [];
  const edgeKey = new Set<string>();
  const diagnostics: GraphDiagnostic[] = [];
  const scopeNodes = new Map<string, AssetNode[]>();

  const addNode = (node: AssetNode): AssetNode => {
    nodes.push(node);
    nodeById.set(node.id, node);
    if (node.scope) {
      const list = scopeNodes.get(node.scope) ?? [];
      list.push(node);
      scopeNodes.set(node.scope, list);
    }
    return node;
  };
  const addEdge = (
    from: string,
    to: string,
    kind: EdgeKind,
    field: string,
    resolved: boolean,
    extra?: { tried?: string[]; note?: string },
  ): AssetEdge => {
    const key = `${from}|${to}|${kind}|${field}`;
    if (edgeKey.has(key)) {
      const existing = edges.find((e) => e.id === key)!;
      return existing;
    }
    const edge: AssetEdge = {
      id: key,
      from,
      to,
      kind,
      field,
      resolved,
      ...(extra?.tried ? { tried: extra.tried } : {}),
      ...(extra?.note ? { note: extra.note } : {}),
    };
    edges.push(edge);
    edgeKey.add(key);
    return edge;
  };
  const addDiag = (d: Omit<GraphDiagnostic, "id">): GraphDiagnostic => {
    const diag: GraphDiagnostic = { id: `d${diagnostics.length}`, ...d };
    diagnostics.push(diag);
    return diag;
  };

  // --- File lookup tables ---------------------------------------------------
  const fileByLowerRel = new Map<string, NormalizedFile>();
  const filesByLowerBase = new Map<string, NormalizedFile[]>();
  for (const f of files) {
    fileByLowerRel.set(f.rel.toLowerCase(), f);
    const base = basenameRel(f.rel).toLowerCase();
    const list = filesByLowerBase.get(base) ?? [];
    list.push(f);
    filesByLowerBase.set(base, list);
  }
  for (const list of filesByLowerBase.values()) list.sort((a, b) => a.rel.localeCompare(b.rel));
  const dirsByLowerRel = new Map<string, NormalizedFile>();
  for (const d of dirs) dirsByLowerRel.set(d.rel.toLowerCase(), d);

  // --- Module ini -----------------------------------------------------------
  const module: ModuleIniSummary | null = input.moduleIniText !== null
    ? parseModuleIni(
        input.moduleIniText,
        input.moduleIniPath ?? "",
        input.moduleIniRel ?? "module.ini",
        true,
        input.moduleIniError ?? undefined,
      )
    : input.moduleIniPath
      ? emptyModuleIni(input.moduleIniPath, input.moduleIniRel ?? "module.ini", input.moduleIniError ?? undefined)
      : null;

  if (module && !module.found) {
    notes.push("module.ini bulunamadı; BRF dosyaları dosya adı sırasıyla listelendi.");
  } else if (!module) {
    notes.push("module.ini seçilmedi/okunamadı; BRF dosyaları dosya adı sırasıyla listelendi.");
  }

  const moduleId = "module::module";
  addNode({
    id: moduleId,
    kind: "module",
    name: module?.found ? basenameRel(module.rel) || "module.ini" : "module.ini (yok)",
    scope: module?.rel ?? "",
    path: module?.path ?? null,
    rel: module?.rel ?? null,
    status: module?.found ? "used" : "missing",
    detail: module
      ? module.found
        ? `module.ini · ${module.loadModResources.length} mod kaynağı · ${module.loadResources.length} ortak kaynak`
        : "module.ini bulunamadı — BRF'ler dosya adı sırasıyla"
      : "module.ini seçilmedi",
    extra: { moduleInfo: module ?? undefined },
  });

  const caseInsensitive =
    module?.flags["use_case_insensitive_mesh_searches"] === "1";
  const nameKey = (name: string): string => (caseInsensitive ? name.toLowerCase() : name);
  const objKey = (kind: NodeKind, name: string): string => `${kind}|${nameKey(name)}`;

  // --- BRF ordering (module.ini load order first, then file name) -----------
  const summaryByRel = new Map<string, ScannedSummary>();
  for (const s of input.summaries) {
    const rel = normRel(s.rel);
    summaryByRel.set(rel, { ...s, rel });
  }
  const claimed = new Set<string>();
  const listedInfo = new Map<string, { order: number; kind: "mod" | "common"; line: number }>();
  const unknownModEntries: ModuleIniEntry[] = [];
  let orderCounter = 5;
  if (module) {
    const combined = [
      ...module.loadModResources.map((e) => ({ e, kind: "mod" as const })),
      ...module.loadResources.map((e) => ({ e, kind: "common" as const })),
    ].sort((a, b) => a.e.line - b.e.line);
    for (const { e, kind } of combined) {
      const value = unquote(e.value);
      const stem = stripExt(basenameRel(normRel(value))).toLowerCase();
      if (!stem) continue;
      const candidates = [...summaryByRel.keys()]
        .filter((rel) => !claimed.has(rel) && stripExt(basenameRel(rel)).toLowerCase() === stem)
        .sort((a, b) => {
          const wantA = (kind === "mod" && a.toLowerCase().startsWith("resource/")) ||
            (kind === "common" && a.toLowerCase().startsWith("commonres/")) ? 0 : 1;
          const wantB = (kind === "mod" && b.toLowerCase().startsWith("resource/")) ||
            (kind === "common" && b.toLowerCase().startsWith("commonres/")) ? 0 : 1;
          return wantA - wantB || a.localeCompare(b);
        });
      const picked = candidates[0];
      if (picked) {
        claimed.add(picked);
        orderCounter += 5;
        listedInfo.set(picked, { order: orderCounter, kind, line: e.line });
      } else if (kind === "mod") {
        unknownModEntries.push(e);
      }
    }
  }
  const brfRels = [...summaryByRel.keys()].sort((a, b) => {
    const la = listedInfo.get(a);
    const lb = listedInfo.get(b);
    if (la && lb) return la.order - lb.order;
    if (la) return -1;
    if (lb) return 1;
    return a.localeCompare(b);
  });

  // --- Texture resolution ---------------------------------------------------
  const imageFiles = files.filter((f) => IMAGE_EXTS.has(f.ext));
  const audioFiles = files.filter((f) => AUDIO_EXTS.has(f.ext));

  interface TextureHit {
    rel: string;
    path: string;
    tried: string[];
  }

  const resolveTexture = (rawName: string, brfRel: string): TextureHit | null => {
    const name = rawName.trim();
    if (!name) return null;
    const fileName = /\.(dds|png|jpe?g|tga|bmp|webp|gif)$/i.test(name) ? name : `${name}.dds`;
    const base = basenameRel(fileName);
    const dir = dirnameRel(brfRel);
    const cands: { rel: string; label: string }[] = [];
    const rawCands: { label: string; rel: string }[] = [];
    if (dir) {
      rawCands.push({ label: `${dir}/../Textures/${base}`, rel: normJoin([dir, "..", "Textures", base]) });
      rawCands.push({ label: `${dir}/Textures/${base}`, rel: normJoin([dir, "Textures", base]) });
      rawCands.push({ label: `${dir}/${base}`, rel: normJoin([dir, base]) });
    }
    rawCands.push({ label: `Textures/${base}`, rel: normJoin(["Textures", base]) });
    rawCands.push({ label: `CommonRes/${base}`, rel: normJoin(["CommonRes", base]) });
    rawCands.push({ label: `Resource/${base}`, rel: normJoin(["Resource", base]) });
    if (!dir) rawCands.push({ label: base, rel: base });
    const seenRel = new Set<string>();
    for (const c of rawCands) {
      const key = c.rel.toLowerCase();
      if (seenRel.has(key)) continue;
      seenRel.add(key);
      cands.push(c);
    }
    const tried: string[] = [];
    for (const c of cands) {
      const hit = fileByLowerRel.get(c.rel.toLowerCase());
      if (hit) {
        tried.push(`${c.label} (bulundu)`);
        return { rel: hit.rel, path: hit.path, tried };
      }
      tried.push(`${c.label} (yok)`);
    }
    // Last resort: unique/known file with the same basename anywhere.
    const byBase = filesByLowerBase.get(base.toLowerCase()) ?? [];
    if (byBase.length > 0) {
      tried.push(`dosya adı taraması: ${byBase[0].rel} (bulundu)`);
      return { rel: byBase[0].rel, path: byBase[0].path, tried };
    }
    tried.push(`dosya adı taraması: ${base} (yok)`);
    return null;
  };

  // --- BRF nodes and object nodes -------------------------------------------
  const effectiveByKey = new Map<string, AssetNode>();
  const effectiveByScope = new Map<string, AssetNode>(); // `${kind}|${rel}|${nameKey}`
  const objectNodes: AssetNode[] = [];
  const brfCrossResolved = new Map<string, Map<string, string>>(); // rel -> material -> sibling source file

  const addObject = (
    kind: NodeKind,
    rel: string,
    name: string,
    index: number,
    detail: string,
    extra: AssetNode["extra"],
  ): AssetNode => {
    const id = `${kind}::${rel}::${index}::${name}`;
    const file = fileByLowerRel.get(rel.toLowerCase());
    const node = addNode({
      id,
      kind,
      name,
      scope: rel,
      path: extra.brfPath ?? file?.path ?? null,
      rel,
      status: "unused",
      detail,
      extra: { brfRel: rel, index, ...extra },
    });
    objectNodes.push(node);
    const scKey = `${kind}|${rel}|${nameKey(name)}`;
    if (!effectiveByScope.has(scKey)) effectiveByScope.set(scKey, node);
    return node;
  };

  for (const rel of brfRels) {
    const sc = summaryByRel.get(rel)!;
    const listed = listedInfo.get(rel) ?? null;
    const summary = sc.summary;
    const file = fileByLowerRel.get(rel.toLowerCase());
    const absPath = sc.path || file?.path || null;
    const brfId = `brf::${rel}`;
    if (!summary) {
      addNode({
        id: brfId,
        kind: "brf",
        name: basenameRel(rel),
        scope: rel,
        path: absPath,
        rel,
        status: "broken",
        detail: "BRF okunamadı",
        extra: {
          listedInModuleIni: !!listed,
          moduleOrder: listed?.order ?? null,
          listedKind: listed?.kind ?? null,
        },
      });
      addDiag({
        code: "brf.section",
        severity: "error",
        message: `BRF ayrıştırılamadı (${rel}): ${sc.error ?? "bilinmeyen hata"}`,
        nodeId: brfId,
        file: rel,
        jump: { tab: "3b", path: rel, nodeId: brfId },
      });
      continue;
    }

    // Sibling-material notes in summary warnings (appended sibling materials
    // are not local objects of this file).
    const crossResolved = new Map<string, string>();
    const parserWarnings: string[] = [];
    for (const w of summary.warnings) {
      const mCross = /^mesh '([^']*)' material '([^']*)' is not in this file; resolved from sibling file '([^']*)'/.exec(w);
      if (mCross) {
        crossResolved.set(mCross[2], mCross[3]);
        continue;
      }
      if (/^mesh '([^']*)' references material '([^']*)' which is not in this file/.test(w)) {
        // Recomputed from the same condition below with a Turkish message.
        continue;
      }
      if (/^sibling \.brf scan stopped after/.test(w)) {
        continue;
      }
      if (/^mesh '([^']*)' has no material name/.test(w)) {
        continue;
      }
      parserWarnings.push(w);
    }
    brfCrossResolved.set(rel, crossResolved);
    if (crossResolved.size > 0) {
      const firstMesh = summary.meshes.find((m) => crossResolved.has(m.materialName));
      for (const [matName, source] of crossResolved) {
        const meshName = summary.meshes.find((m) => m.materialName === matName)?.name ?? firstMesh?.name ?? "";
        addDiag({
          code: "brf.sibling_material",
          severity: "info",
          message: `${rel}: '${meshName}' mesh'i '${matName}' malzemesini kardeş '${source}' dosyasından çözüyor`,
          file: rel,
          jump: { tab: "materyal", path: rel, material: matName },
        });
      }
    }
    if (summary.warnings.some((w) => /^sibling \.brf scan stopped after/.test(w))) {
      addDiag({
        code: "brf.sibling_cap",
        severity: "warning",
        message: `${rel}: kardeş BRF malzeme taraması 64 dosya sınırında durdu; bazı malzemeler çözülememiş olabilir`,
        file: rel,
        nodeId: brfId,
        jump: { tab: "3b", path: rel, nodeId: brfId },
      });
    }
    for (const w of parserWarnings) {
      addDiag({
        code: "brf.flag_anomaly",
        severity: "warning",
        message: `${rel}: ${translateBrfWarning(w)}`,
        file: rel,
        nodeId: brfId,
        jump: { tab: "3b", path: rel, nodeId: brfId },
      });
    }
    if (summary.rfver !== 1) {
      addDiag({
        code: "brf.flag_anomaly",
        severity: "info",
        message:
          summary.rfver === null
            ? `${rel}: rfver bölümü yok (1.011 düzeni olabilir; ham korunur)`
            : `${rel}: rfver = ${summary.rfver}, beklenen 1 (ham korunur)`,
        file: rel,
        nodeId: brfId,
        jump: { tab: "3b", path: rel, nodeId: brfId },
      });
    }

    const localMaterials = summary.materials.filter((m) => !crossResolved.has(m.name));
    addNode({
      id: brfId,
      kind: "brf",
      name: basenameRel(rel),
      scope: rel,
      path: absPath,
      rel,
      status: "unused",
      detail: `rfver ${summary.rfver ?? "yok"} · ${summary.meshes.length} mesh · ${localMaterials.length} materyal · ${summary.shaders.length} shader`,
      extra: {
        rfver: summary.rfver,
        warband: summary.warband,
        sizeBytes: summary.sizeBytes,
        listedInModuleIni: !!listed,
        moduleOrder: listed?.order ?? null,
        listedKind: listed?.kind ?? null,
        counts: {
          meshes: summary.meshes.length,
          materials: localMaterials.length,
          textures: summary.textures.length,
          shaders: summary.shaders.length,
          skeletons: summary.skeletons.length,
          animations: summary.skeletonAnims.length,
          bodies: summary.bodies.length,
        },
      },
    });

    summary.meshes.forEach((mesh, i) => {
      addObject(
        "mesh",
        rel,
        mesh.name,
        i,
        `${mesh.materialName || "malzeme yok"} · ${mesh.triangleCount} üçgen · ${mesh.vertexCount} köşe`,
        {
          brfPath: absPath,
          materialName: mesh.materialName,
          flags: mesh.flags,
          vertexCount: mesh.vertexCount,
          positionCount: mesh.positionCount,
          triangleCount: mesh.triangleCount,
          extraFrames: mesh.extraFrames,
          boneGroups: mesh.boneGroups,
          bbox: mesh.bbox,
          hasTangents: mesh.hasTangents,
          warbandFormat: mesh.warbandFormat,
          textureName: mesh.textureName,
          notes: [],
        },
      );
    });
    localMaterials.forEach((mat, i) => {
      addObject(
        "material",
        rel,
        mat.name,
        i,
        `shader: ${mat.shaderName || "—"} · bayrak 0x${(mat.flags >>> 0).toString(16).toUpperCase().padStart(8, "0")}`,
        {
          brfPath: absPath,
          flags: mat.flags,
          materialName: mat.name,
          material: {
            name: mat.name,
            flags: mat.flags,
            shaderName: mat.shaderName,
            diffuseA: mat.diffuseA,
            diffuseB: mat.diffuseB,
            bump: mat.bump,
            environ: mat.environ,
            specular: mat.specular,
            specularCoeff: mat.specularCoeff,
            specularColor: [mat.specularColor[0], mat.specularColor[1], mat.specularColor[2]],
          },
          missingCount: 0,
          notes: [],
        },
      );
    });
    summary.textures.forEach((name, i) => {
      addObject("textureRef", rel, name, i, "BRF doku bölümü başvurusu", { brfPath: absPath });
    });
    summary.shaders.forEach((name, i) => {
      addObject("shader", rel, name, i, "gölgelendirici", { brfPath: absPath });
    });
    summary.skeletons.forEach((name, i) => {
      addObject("skeleton", rel, name, i, "iskelet", { brfPath: absPath });
    });
    summary.skeletonAnims.forEach((name, i) => {
      addObject("animation", rel, name, i, "animasyon", { brfPath: absPath });
    });
    summary.bodies.forEach((name, i) => {
      addObject("body", rel, name, i, "çarpışma gövdesi", { brfPath: absPath });
    });
  }

  // --- Duplicate objects ----------------------------------------------------
  const dupGroups = new Map<string, AssetNode[]>();
  for (const n of objectNodes) {
    const key = objKey(n.kind, n.name);
    const list = dupGroups.get(key) ?? [];
    list.push(n);
    dupGroups.set(key, list);
    if (!effectiveByKey.has(key)) effectiveByKey.set(key, n);
  }
  for (const group of dupGroups.values()) {
    if (group.length < 2) continue;
    const first = group[0];
    for (const n of group) {
      n.status = "duplicate";
      n.extra.duplicateCount = group.length;
      n.extra.effectiveId = first.id;
    }
    const places = group.map((n) => `${n.scope}#${n.extra.index ?? 0}`).join(", ");
    addDiag({
      code: "graph.duplicate_object",
      severity: "warning",
      message: `Çift ${KIND_LABELS[first.kind].toLocaleLowerCase("tr")} '${first.name}': ${places} — etkin tanım ilk yüklenen: ${first.scope}`,
      nodeId: first.id,
      file: first.scope,
      jump: {
        tab: jumpTabForKind(first.kind),
        nodeId: first.id,
        path: first.scope,
        mesh: first.kind === "mesh" ? first.name : undefined,
        material: first.kind === "material" ? first.name : undefined,
        texture: first.kind === "textureRef" ? first.name : undefined,
      },
    });
  }

  // --- Texture file nodes (image files in the workspace) --------------------
  const ddsInfoByLower = new Map<string, DdsScanEntry>();
  for (const [k, v] of Object.entries(input.ddsInfos)) {
    ddsInfoByLower.set(normRel(k).toLowerCase(), v);
  }
  const textureNodeByLowerRel = new Map<string, AssetNode>();
  const basenameGroups = new Map<string, NormalizedFile[]>();
  for (const f of imageFiles) {
    const base = basenameRel(f.rel).toLowerCase();
    const list = basenameGroups.get(base) ?? [];
    list.push(f);
    basenameGroups.set(base, list);
  }
  const duplicateTextureBasenames = new Set<string>();
  for (const [base, group] of basenameGroups) {
    if (group.length > 1) duplicateTextureBasenames.add(base);
  }
  for (const f of imageFiles) {
    const isDds = f.ext === "dds";
    const ddsEntry = isDds ? ddsInfoByLower.get(f.rel.toLowerCase()) : undefined;
    const node = addNode({
      id: `textureFile::${f.rel}`,
      kind: "textureFile",
      name: basenameRel(f.rel),
      scope: f.rel,
      path: f.path,
      rel: f.rel,
      status: "unused",
      detail: `${f.ext.toUpperCase()} · ${dirnameRel(f.rel) || "kök"}`,
      extra: {
        ext: f.ext,
        ddsInfo: ddsEntry?.info ?? null,
        ddsError: ddsEntry?.error ?? null,
        referencedBy: [],
        notes: [],
      },
    });
    textureNodeByLowerRel.set(f.rel.toLowerCase(), node);
  }
  // Duplicate texture file basenames (shadowing candidates).
  for (const group of basenameGroups.values()) {
    if (group.length < 2) continue;
    const ranked = [...group].sort((a, b) => rankForFolder(a.rel) - rankForFolder(b.rel) || a.rel.localeCompare(b.rel));
    const first = ranked[0];
    addDiag({
      code: "graph.duplicate_texture_file",
      severity: "warning",
      message: `Aynı adlı doku birden çok yerde: ${ranked.map((f) => f.rel).join(", ")} — bilinen sırada ilk: ${first.rel} (oyunun arama sırası doğrulanmadı; biri diğerini gölgeleyebilir)`,
      nodeId: `textureFile::${first.rel}`,
      file: first.rel,
      jump: { tab: "doku", path: first.rel, texture: first.rel, nodeId: `textureFile::${first.rel}` },
    });
  }

  // --- DDS header diagnostics -----------------------------------------------
  let ddsInspected = 0;
  let ddsFailed = 0;
  for (const f of imageFiles) {
    if (f.ext !== "dds") continue;
    const entry = ddsInfoByLower.get(f.rel.toLowerCase());
    const nodeId = `textureFile::${f.rel}`;
    if (!entry) {
      continue;
    }
    if (entry.error || !entry.info) {
      ddsFailed += 1;
      const node = nodeById.get(nodeId);
      if (node) {
        node.extra.ddsError = entry.error ?? "DDS başlığı okunamadı";
        node.status = "broken";
      }
      addDiag({
        code: "dds.broken",
        severity: "error",
        message: `DDS okunamadı (${f.rel}): ${entry.error ?? "bozuk ya da 0 baytlık dosya"}`,
        nodeId,
        file: f.rel,
        jump: { tab: "doku", path: f.rel, texture: f.rel, nodeId },
      });
      continue;
    }
    ddsInspected += 1;
    const info = entry.info;
    for (const w of info.warnings) {
      const meta = DDS_WARNING_TEXT[w.code] ?? { severity: "info" as GraphSeverity, text: "DDS uyarısı." };
      addDiag({
        code: "dds.compat",
        severity: meta.severity,
        message: `DDS '${basenameRel(f.rel)}' (${f.rel}): ${meta.text}${w.detail ? ` (${w.detail})` : ""}`,
        nodeId,
        file: f.rel,
        jump: { tab: "doku", path: f.rel, texture: f.rel, nodeId },
      });
    }
    if (!info.warbandCompatible && info.warnings.length === 0) {
      addDiag({
        code: "dds.compat",
        severity: "info",
        message: `DDS '${basenameRel(f.rel)}' (${f.rel}): klasik DX9 biçimi değil (${info.format}); Warband uyumu doğrulanamadı`,
        nodeId,
        file: f.rel,
        jump: { tab: "doku", path: f.rel, texture: f.rel, nodeId },
      });
    }
  }

  // --- Object edges: materials -> shader/textures, mesh -> material/skeleton
  for (const node of objectNodes) {
    if (node.kind === "material") {
      const rel = node.scope;
      const mat = node.extra.material as BrfMaterial | undefined;
      if (!mat) continue;
      const resolutions: SlotResolution[] = [];
      let missing = 0;
      for (const slotMeta of MATERIAL_SLOTS) {
        const raw = String((mat[slotMeta.field] ?? "") as string);
        const trimmed = raw.trim();
        const filled = trimmed !== "" && trimmed.toLowerCase() !== "none";
        if (!filled) {
          resolutions.push({ slot: slotMeta.id, rawValue: raw, filled: false, resolvedRel: null, resolvedPath: null, tried: [] });
          if (raw === "") {
            const isSpecular = slotMeta.id === "specular";
            addDiag({
              code: "brf.flag_anomaly",
              severity: isSpecular ? "warning" : "info",
              message: isSpecular
                ? `${rel}: '${mat.name}' malzemesinin specular yuvası boş dize (OpenBRF kayıt kaydırır; boş yuva 'none' olmalı, ham korunur)`
                : `${rel}: '${mat.name}' malzemesinin ${slotMeta.id} yuvası boş dize ('none' beklenir; ham korunur)`,
              nodeId: node.id,
              file: rel,
              jump: { tab: "materyal", path: rel, material: mat.name, nodeId: node.id },
            });
          }
          continue;
        }
        const hit = resolveTexture(trimmed, rel);
        if (hit) {
          resolutions.push({
            slot: slotMeta.id,
            rawValue: raw,
            filled: true,
            resolvedRel: hit.rel,
            resolvedPath: hit.path,
            tried: hit.tried,
          });
          const texNode = textureNodeByLowerRel.get(hit.rel.toLowerCase());
          if (texNode) {
            addEdge(node.id, texNode.id, "material_texture", slotMeta.id, true, { note: hit.tried.filter((t) => t.endsWith("(bulundu)")).join("; ") });
            const users: TextureSlotUser[] = texNode.extra.referencedBy ?? [];
            const user: TextureSlotUser = {
              brfRel: rel,
              materialName: mat.name,
              materialNodeId: node.id,
              slot: slotMeta.id,
              rawValue: raw,
            };
            if (!users.some((u) => u.materialNodeId === user.materialNodeId && u.slot === user.slot && u.rawValue === user.rawValue)) users.push(user);
            texNode.extra.referencedBy = users;
          }
          // Link the matching BRF texture-section entry, when present.
          const refNode = effectiveByScope.get(`textureRef|${rel}|${nameKey(trimmed)}`);
          if (refNode) {
            addEdge(node.id, refNode.id, "material_texture", slotMeta.id, true, { note: "doku bölümü eşleşmesi" });
          }
        } else {
          missing += 1;
          // resolveTexture returns tried inline only on hit; recompute for missing.
          const tried = collectTextureTried(trimmed, rel, fileByLowerRel);
          resolutions.push({ slot: slotMeta.id, rawValue: raw, filled: true, resolvedRel: null, resolvedPath: null, tried });
          addDiag({
            code: "brf.missing_texture_file",
            severity: "error",
            message: `Malzeme '${mat.name}' ${slotMeta.id} yuvası '${trimmed}' dosyasını bulamadı (${rel}) — ${tried.length} aday denendi`,
            nodeId: node.id,
            file: rel,
            tried,
            jump: { tab: "doku", path: rel, material: mat.name, slot: slotMeta.id, nodeId: node.id },
          });
        }
      }
      node.extra.slots = resolutions;
      node.extra.missingCount = missing;

      // Shader edge + unknown shader warning.
      const shaderName = (mat.shaderName ?? "").trim();
      if (!shaderName) {
        addDiag({
          code: "brf.flag_anomaly",
          severity: "warning",
          message: `${rel}: '${mat.name}' malzemesinin shader adı boş (ham korunur)`,
          nodeId: node.id,
          file: rel,
          jump: { tab: "materyal", path: rel, material: mat.name, nodeId: node.id },
        });
      } else {
        const target =
          effectiveByScope.get(`shader|${rel}|${nameKey(shaderName)}`) ??
          effectiveByKey.get(objKey("shader", shaderName));
        if (target) {
          addEdge(
            node.id,
            target.id,
            "material_shader",
            "shader",
            true,
            target.scope !== rel ? { note: `başka BRF: ${target.scope}` } : undefined,
          );
        } else {
          node.extra.unknownShader = true;
          missing += 1;
          node.extra.missingCount = missing;
          addDiag({
            code: "brf.unknown_shader",
            severity: "warning",
            message: `Malzeme '${mat.name}' tanımsız gölgelendirici '${shaderName}' kullanıyor (${rel})`,
            nodeId: node.id,
            file: rel,
            jump: { tab: "materyal", path: rel, material: mat.name, nodeId: node.id },
          });
        }
      }
    }
  }

  // Mesh -> material / skeleton edges and missing-material findings.
  const firstSkeletonByScope = new Map<string, AssetNode>();
  for (const n of objectNodes) {
    if (n.kind === "skeleton" && !firstSkeletonByScope.has(n.scope)) firstSkeletonByScope.set(n.scope, n);
  }
  const crossResolvedOf = (rel: string): Map<string, string> => brfCrossResolved.get(rel) ?? new Map();

  for (const node of objectNodes) {
    if (node.kind !== "mesh") continue;
    const rel = node.scope;
    const matName = (node.extra.materialName ?? "").trim();
    if (!matName) {
      addDiag({
        code: "brf.missing_material",
        severity: "error",
        message: `Mesh '${node.name}' malzeme adı taşımıyor (${rel})`,
        nodeId: node.id,
        file: rel,
        jump: { tab: "3b", path: rel, mesh: node.name, nodeId: node.id },
      });
    } else {
      const local = effectiveByScope.get(`material|${rel}|${nameKey(matName)}`);
      const global = local ?? effectiveByKey.get(objKey("material", matName));
      if (global) {
        addEdge(
          node.id,
          global.id,
          "mesh_material",
          "material",
          true,
          global.scope !== rel ? { note: `kardeş/başka BRF: ${global.scope}` } : undefined,
        );
      } else {
        const sibling = crossResolvedOf(rel).get(matName);
        if (sibling) {
          node.extra.notes = [...(node.extra.notes ?? []), `Malzeme '${matName}' tarama dışındaki kardeş '${sibling}' dosyasından çözüldü`];
        } else {
          addDiag({
            code: "brf.missing_material",
            severity: "error",
            message: `Mesh '${node.name}' malzemesi '${matName}' aynı ya da kardeş BRF'de bulunamadı (${rel})`,
            nodeId: node.id,
            file: rel,
            jump: { tab: "3b", path: rel, mesh: node.name, nodeId: node.id },
          });
        }
      }
    }
    if ((node.extra.boneGroups ?? 0) > 0) {
      const skel = firstSkeletonByScope.get(rel);
      if (skel) {
        addEdge(node.id, skel.id, "mesh_skeleton", "boneGroups", true, {
          note: "deri grupları var; aynı BRF'deki ilk iskelete bağlandı",
        });
      }
    }
  }

  // Texture-section references -> texture file.
  for (const node of objectNodes) {
    if (node.kind !== "textureRef") continue;
    const rel = node.scope;
    const hit = resolveTexture(node.name, rel);
    if (hit) {
      const texNode = textureNodeByLowerRel.get(hit.rel.toLowerCase());
      if (texNode) {
        addEdge(node.id, texNode.id, "texture_ref_file", "texture", true);
        const users: TextureSlotUser[] = texNode.extra.referencedBy ?? [];
        const user: TextureSlotUser = {
          brfRel: rel,
          materialName: "",
          materialNodeId: node.id,
          slot: "textureRef",
          rawValue: node.name,
        };
        if (!users.some((u) => u.materialNodeId === node.id && u.slot === "textureRef" && u.rawValue === node.name)) users.push(user);
        texNode.extra.referencedBy = users;
      }
    } else {
      const tried = collectTextureTried(node.name, rel, fileByLowerRel);
      addDiag({
        code: "brf.missing_texture_file",
        severity: "warning",
        message: `BRF '${rel}' doku bölümündeki '${node.name}' dosyasını bulamadı — ${tried.length} aday denendi`,
        nodeId: node.id,
        file: rel,
        tried,
        jump: { tab: "doku", path: rel, texture: node.name },
      });
    }
  }

  // --- Audio file nodes -----------------------------------------------------
  const audioByKey = new Map<string, NormalizedFile>();
  const sortedAudio = [...audioFiles].sort((a, b) => a.rel.localeCompare(b.rel));
  for (const f of sortedAudio) {
    const base = basenameRel(f.rel).toLowerCase();
    if (!audioByKey.has(base)) audioByKey.set(base, f);
    const stem = stripExt(base);
    if (!audioByKey.has(stem)) audioByKey.set(stem, f);
  }
  const audioNodeByRel = new Map<string, AssetNode>();
  for (const f of sortedAudio) {
    const lowerDir = dirnameRel(f.rel).toLowerCase();
    const audioKind: "sound" | "music" = lowerDir.includes("music") ? "music" : "sound";
    const node = addNode({
      id: `audioFile::${f.rel}`,
      kind: "audioFile",
      name: basenameRel(f.rel),
      scope: f.rel,
      path: f.path,
      rel: f.rel,
      status: "unused",
      detail: `${f.ext.toUpperCase()} · ${dirnameRel(f.rel) || "kök"}`,
      extra: { ext: f.ext, audioKind },
    });
    audioNodeByRel.set(f.rel.toLowerCase(), node);
  }
  const resolveAudio = (rawName: string): NormalizedFile | null => {
    const name = rawName.trim().replace(/\\/g, "/");
    const base = basenameRel(name).toLowerCase();
    if (!base) return null;
    return audioByKey.get(base) ?? audioByKey.get(stripExt(base)) ?? null;
  };

  // --- Records (shared record <-> asset directory) --------------------------
  const workspaceRelOffsets = new Map<string, string>(); // abs lower -> rel
  const absToRel = (file: string): string => {
    const norm = file.replace(/\\/g, "/");
    if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) {
      const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
      if (norm.toLowerCase().startsWith(`${ws}/`)) return norm.slice(ws.length + 1);
      return norm;
    }
    return normRel(norm);
  };

  interface FlatRecord {
    table: string;
    record: TableRecord;
    recordKey: string;
    ref: RecordRef;
    nodeId: string;
  }
  const flatRecords: FlatRecord[] = [];
  let totalRecords = 0;
  const hasRecordsSource = !!input.records;
  if (input.records) {
    const tables = input.records.tables ?? {};
    for (const [table, recs] of Object.entries(tables)) {
      if (!Array.isArray(recs)) continue;
      recs.forEach((record, index) => {
        totalRecords += 1;
        const rec = record as TableRecord;
        const fileRel = absToRel(rec.file ?? "");
        const ref: RecordRef = {
          table,
          kind: rec.kind ?? "",
          id: rec.id ?? "",
          file: fileRel,
          line: rec.line ?? 0,
          mode: rec.mode,
          like: rec.like ?? null,
        };
        const recordKey = `${(rec.kind ?? "").toLowerCase()}|${rec.id ?? ""}`;
        const nodeId = `record::${table}::${rec.kind}::${rec.id}::${fileRel}::${rec.line}::${index}`;
        flatRecords.push({ table, record: rec, recordKey, ref, nodeId });
        void workspaceRelOffsets;
      });
    }
  }
  if (input.recordsError) {
    notes.push(`Kayıtlar okunamadı: ${input.recordsError}`);
  }
  if (input.records?.truncated) {
    notes.push("Kayıt taraması sınırına ulaştı (table_project_records); kayıt↔varlık bağlantıları kısmi olabilir.");
  }
  if (input.records && input.records.warnings?.length) {
    for (const w of input.records.warnings.slice(0, 6)) notes.push(`Kayıt uyarısı: ${w}`);
  }

  // Duplicate record declarations (same kind + id more than once).
  const recordDupGroups = new Map<string, FlatRecord[]>();
  for (const fr of flatRecords) {
    if (!fr.recordKey || fr.recordKey.endsWith("|")) continue;
    const list = recordDupGroups.get(fr.recordKey) ?? [];
    list.push(fr);
    recordDupGroups.set(fr.recordKey, list);
  }
  const duplicateRecordNodeIds = new Set<string>();
  for (const [, group] of recordDupGroups) {
    if (group.length < 2) continue;
    for (const g of group) duplicateRecordNodeIds.add(g.nodeId);
    const first = group[0];
    const places = group.map((g) => `${g.ref.file}:${g.ref.line}`).join(", ");
    addDiag({
      code: "graph.duplicate_record",
      severity: "warning",
      message: `Aynı kimlikli kayıt birden çok kez tanımlanmış: ${first.ref.kind}.${first.ref.id} (${places})`,
      nodeId: first.nodeId,
      file: first.ref.file,
      line: first.ref.line,
      jump: { tab: "tanilama", nodeId: first.nodeId, record: first.ref },
    });
  }

  for (const fr of flatRecords) {
    const { table, record, ref, nodeId } = fr;
    const refs = extractAssetRefs(record);
    const recExtra: GraphRecordExtra = {
      ...ref,
      duplicateCount: duplicateRecordNodeIds.has(nodeId) ? (recordDupGroups.get(fr.recordKey)?.length ?? 2) : undefined,
      assetFields: refs.assetFields,
      missingCount: 0,
    };
    const node = addNode({
      id: nodeId,
      kind: "record",
      name: `${ref.kind || table}.${ref.id}`,
      scope: ref.file,
      path: resolveAbsPath(workspace, ref.file),
      rel: ref.file,
      status: duplicateRecordNodeIds.has(nodeId) ? "duplicate" : "used",
      detail: `${ref.kind || table}.${ref.id} · ${ref.file}:${ref.line}${ref.mode === "override" ? " · override" : ""}`,
      extra: { record: recExtra },
    });
    void table;

    const markMissing = (): void => {
      recExtra.missingCount = (recExtra.missingCount ?? 0) + 1;
    };

    for (const meshName of refs.meshes) {
      const target = effectiveByKey.get(objKey("mesh", meshName));
      if (target) {
        addEdge(node.id, target.id, "record_mesh", "meshes", true);
      } else {
        markMissing();
        addDiag({
          code: "record.missing_mesh",
          severity: "error",
          message: `${ref.kind}.${ref.id} kaydı '${meshName}' mesh'ini istiyor; hiçbir BRF'de yok (${ref.file}:${ref.line})`,
          nodeId,
          file: ref.file,
          line: ref.line,
          jump: { tab: "3b", record: ref, mesh: meshName, nodeId },
        });
      }
    }
    for (const bodyName of refs.bodies) {
      const target = effectiveByKey.get(objKey("body", bodyName));
      if (target) {
        addEdge(node.id, target.id, "record_body", "body_name", true);
      } else {
        markMissing();
        addDiag({
          code: "record.missing_body",
          severity: "warning",
          message: `${ref.kind}.${ref.id} kaydı '${bodyName}' çarpışma gövdesini istiyor; hiçbir BRF'de yok (${ref.file}:${ref.line})`,
          nodeId,
          file: ref.file,
          line: ref.line,
          jump: { tab: "carpisma", record: ref, nodeId },
        });
      }
    }
    for (const sample of [...refs.sounds, ...refs.tracks]) {
      const hit = resolveAudio(sample);
      if (hit) {
        const audioNode = audioNodeByRel.get(hit.rel.toLowerCase());
        if (audioNode) {
          addEdge(node.id, audioNode.id, "record_audio", refs.tracks.includes(sample) ? "track_file" : "field_3", true);
          audioNode.status = "used";
        }
      } else {
        markMissing();
        addDiag({
          code: "record.missing_sound",
          severity: "error",
          message: `${ref.kind}.${ref.id} kaydı '${sample}' ses/müzik dosyasını istiyor; çalışma alanında bulunamadı (${ref.file}:${ref.line})`,
          nodeId,
          file: ref.file,
          line: ref.line,
          jump: { tab: "ses", record: ref, nodeId },
        });
      }
    }
  }

  // --- Reachability from all records ----------------------------------------
  const usesMap = new Map<string, AssetEdge[]>();
  const usedByMap = new Map<string, AssetEdge[]>();
  for (const edge of edges) {
    if (!edge.resolved) continue;
    if (!nodeById.has(edge.from) || !nodeById.has(edge.to)) continue;
    const u = usesMap.get(edge.from) ?? [];
    u.push(edge);
    usesMap.set(edge.from, u);
    const b = usedByMap.get(edge.to) ?? [];
    b.push(edge);
    usedByMap.set(edge.to, b);
  }
  const reachable = new Set<string>();
  const queue: string[] = [];
  for (const fr of flatRecords) {
    reachable.add(fr.nodeId);
    queue.push(fr.nodeId);
  }
  for (let qh = 0; qh < queue.length; qh++) {
    const id = queue[qh];
    for (const edge of usesMap.get(id) ?? []) {
      if (reachable.has(edge.to)) continue;
      reachable.add(edge.to);
      queue.push(edge.to);
    }
  }
  const reachedBrfScopes = new Set<string>();
  for (const id of reachable) {
    const n = nodeById.get(id);
    if (!n) continue;
    if (OBJECT_KINDS.includes(n.kind) && summaryByRel.has(n.scope)) reachedBrfScopes.add(n.scope);
  }

  const recordsAvailable = hasRecordsSource && totalRecords > 0;

  // --- Status finalisation + unused findings --------------------------------
  for (const node of nodes) {
    switch (node.kind) {
      case "module":
        node.status = module?.found ? "used" : "missing";
        break;
      case "brf": {
        if (node.status === "broken") break;
        node.status = reachedBrfScopes.has(node.scope) ? "used" : "unused";
        if (recordsAvailable && !reachedBrfScopes.has(node.scope)) {
          addDiag({
            code: "graph.unused_brf",
            severity: "info",
            message: `BRF hiçbir kayıt/malzeme tarafından kullanılmıyor: ${node.scope}`,
            nodeId: node.id,
            file: node.scope,
            jump: { tab: "3b", path: node.scope, nodeId: node.id },
          });
        }
        break;
      }
      case "mesh":
      case "material":
      case "shader":
      case "textureRef":
      case "skeleton":
      case "animation":
      case "body": {
        const kept = node.status; // "duplicate" preserved
        const isReach = reachable.has(node.id);
        node.status = kept === "duplicate" ? "duplicate" : isReach ? "used" : "unused";
        if (recordsAvailable && !isReach) {
          addDiag({
            code: "graph.unused_object",
            severity: "info",
            message: `Kullanılmayan ${KIND_LABELS[node.kind].toLocaleLowerCase("tr")} '${node.name}' (${node.scope}) — hiçbir kayıt ya da kullanılan nesne başvurmuyor`,
            nodeId: node.id,
            file: node.scope,
            jump: {
              tab: jumpTabForKind(node.kind),
              nodeId: node.id,
              path: node.scope,
              mesh: node.kind === "mesh" ? node.name : undefined,
              material: node.kind === "material" ? node.name : undefined,
            },
          });
        }
        break;
      }
      case "textureFile": {
        const base = node.name.toLowerCase();
        if (node.extra.ddsError) {
          node.status = "broken";
        } else if (duplicateTextureBasenames.has(base)) {
          node.status = "duplicate";
        } else if ((node.extra.referencedBy ?? []).length > 0) {
          node.status = "used";
        } else {
          node.status = "unused";
        }
        const refs = node.extra.referencedBy ?? [];
        node.extra.missingCount = node.extra.ddsError ? 1 : 0;
        if (node.extra.ext === "dds" && refs.length === 0) {
          addDiag({
            code: "graph.unused_dds",
            severity: "info",
            message: `Hiçbir malzeme yuvasında ya da doku bölümünde kullanılmayan DDS: ${node.scope} — UI/script/menu dosyaları da kullanabilir; otomatik silme yok`,
            nodeId: node.id,
            file: node.scope,
            jump: { tab: "doku", path: node.scope, texture: node.scope, nodeId: node.id },
          });
        }
        break;
      }
      case "audioFile":
        node.status = usesMap.has(node.id) || usedByMap.has(node.id) ? "used" : "unused";
        break;
      case "record":
        if (node.status !== "duplicate") node.status = "used";
        break;
    }
  }

  // --- module.ini order / unknown mod resources ------------------------------
  if (module) {
    for (const e of unknownModEntries) {
      addDiag({
        code: "module.unknown_resource",
        severity: "warning",
        message: `module.ini satır ${e.line}: load_mod_resource '${unquote(e.value)}' için modülde .brf bulunamadı`,
        file: module.rel,
        line: e.line,
        nodeId: moduleId,
        jump: { tab: "tanilama", path: module.rel, nodeId: moduleId },
      });
    }
    // "uses material, which appears later in module.ini" (behavior reference:
    // OpenBRF order warning; exact engine rule not verified in-game).
    for (const entry of module.loadModResources) {
      const stem = stripExt(basenameRel(normRel(unquote(entry.value)))).toLowerCase();
      const rel = [...listedInfo.entries()].find(([r, info]) => info.kind === "mod" && stripExt(basenameRel(r)).toLowerCase() === stem)?.[0];
      if (!rel) continue;
      const myInfo = listedInfo.get(rel)!;
      const summary = summaryByRel.get(rel)?.summary;
      if (!summary) continue;
      const cross = brfCrossResolved.get(rel) ?? new Map<string, string>();
      if (cross.size === 0) continue;
      for (const [matName, sourceFile] of cross) {
        const sibRel = brfRels.find((r) => basenameRel(r).toLowerCase() === sourceFile.toLowerCase());
        if (!sibRel) continue;
        const sibInfo = listedInfo.get(sibRel);
        if (!sibInfo || sibInfo.kind !== "mod") continue;
        if (sibInfo.order > myInfo.order) {
          const meshName = summary.meshes.find((m) => m.materialName === matName)?.name ?? "";
          addDiag({
            code: "module.order",
            severity: "warning",
            message: `${rel} (satır ${myInfo.line}) '${meshName}' mesh'i için '${matName}' malzemesini '${sibRel}' dosyasından alıyor; kaynak module.ini satır ${sibInfo.line}'de daha sonra yükleniyor (motor kuralı oyun deneyiyle doğrulanmalı)`,
            file: module.rel,
            line: myInfo.line,
            jump: { tab: "3b", path: rel, mesh: meshName },
          });
        }
      }
    }
    // Listed-but-unscanned info (only meaningful on complete scans).
    if (input.complete) {
      const unlisted = brfRels.filter((r) => !listedInfo.has(r));
      if (unlisted.length > 0) {
        notes.push(
          module.loadModResources.length > 0 || module.loadResources.length > 0
            ? `module.ini'de listeli olmayan ${unlisted.length} BRF dosya adı sırasıyla eklendi (ör. ${unlisted.slice(0, 3).join(", ")}${unlisted.length > 3 ? "…" : ""}).`
            : `${unlisted.length} BRF dosyası var; module.ini'de load_mod_resource/load_resource satırı yok, dosyalar ad sırasıyla listelendi.`,
        );
      }
      if (module.loadResources.length > 0) {
        notes.push(`module.ini: ${module.loadResources.length} load_resource ortak kaynak satırı (oyun kökü CommonRes; yalnız çalışma alanındaki eşleşenler sıralamaya katıldı).`);
      }
    }
  }
  if (input.listingTruncated) {
    notes.push("Dosya listesi sınırına ulaşıldı (list_files: 100.000 kayıt / 16 derinlik); tarama kısmi olabilir.");
  }
  if (input.records && !input.complete) {
    // no-op: partial scans are flagged through graph.complete
  }
  if (input.complete && input.records && !recordsAvailable) {
    notes.push("Proje kaydı bulunamadı; kullanılmayan varlık raporu kayıt olmadan anlamlı değil (kullanım durumları bilgi amaçlı gösterilir).");
  }
  if (input.complete && !input.records) {
    notes.push("Kayıtlar okunamadı/boş; kullanılmayan varlık raporu üretilmedi.");
  }
  notes.push("Doku çözümleme sırası: bilinen yollar (BRF yanı, ../Textures, Textures, CommonRes, Resource, dosya adı taraması) — oyunun kesin arama sırası doğrulanmadı.");

  // --- Stats ----------------------------------------------------------------
  const byKind: Record<string, number> = {};
  const byStatus: Record<string, number> = {};
  for (const n of nodes) {
    byKind[n.kind] = (byKind[n.kind] ?? 0) + 1;
    byStatus[n.status] = (byStatus[n.status] ?? 0) + 1;
  }
  let errors = 0;
  let warnings = 0;
  let infos = 0;
  for (const d of diagnostics) {
    if (d.severity === "error") errors += 1;
    else if (d.severity === "warning") warnings += 1;
    else infos += 1;
  }
  const stats: GraphStats = {
    totalNodes: nodes.length,
    byKind,
    byStatus,
    brfFiles: brfRels.length,
    brfScanned: brfRels.filter((r) => summaryByRel.get(r)?.summary).length,
    brfFailed: brfRels.filter((r) => !summaryByRel.get(r)?.summary).length,
    records: totalRecords,
    recordTables: input.records ? Object.keys(input.records.tables ?? {}).length : 0,
    ddsFiles: imageFiles.filter((f) => f.ext === "dds").length,
    ddsInspected,
    ddsFailed,
    meshCount: byKind["mesh"] ?? 0,
    materialCount: byKind["material"] ?? 0,
    shaderCount: byKind["shader"] ?? 0,
    textureRefCount: byKind["textureRef"] ?? 0,
    skeletonCount: byKind["skeleton"] ?? 0,
    animationCount: byKind["animation"] ?? 0,
    bodyCount: byKind["body"] ?? 0,
    audioFiles: byKind["audioFile"] ?? 0,
    textureFiles: byKind["textureFile"] ?? 0,
    errors,
    warnings,
    infos,
    unusedObjects: diagnostics.filter((d) => d.code === "graph.unused_object").length,
    unusedDds: diagnostics.filter((d) => d.code === "graph.unused_dds").length,
    duplicateObjects: diagnostics.filter((d) => d.code === "graph.duplicate_object").length,
    duplicateRecords: diagnostics.filter((d) => d.code === "graph.duplicate_record").length,
    duplicateTextureFiles: diagnostics.filter((d) => d.code === "graph.duplicate_texture_file").length,
    missingRefs: diagnostics.filter((d) => d.code.startsWith("record.missing_") || d.code === "brf.missing_texture_file" || d.code === "brf.missing_material").length,
    edges: edges.length,
    resolvedEdges: edges.filter((e) => e.resolved).length,
  };

  return {
    workspace,
    module,
    nodes,
    nodeById,
    edges,
    diagnostics,
    usedBy: usedByMap,
    uses: usesMap,
    scanNotes: notes,
    complete: input.complete,
    generationMs: Date.now() - t0,
    stats,
    brfOrder: brfRels,
  };
}

/** Candidate probes for a texture name that did not resolve (mirrors resolveTexture). */
function collectTextureTried(
  rawName: string,
  brfRel: string,
  fileByLowerRel: Map<string, NormalizedFile>,
): string[] {
  const name = rawName.trim();
  const fileName = /\.(dds|png|jpe?g|tga|bmp|webp|gif)$/i.test(name) ? name : `${name}.dds`;
  const base = basenameRel(fileName);
  const dir = dirnameRel(brfRel);
  const rawCands: { label: string; rel: string }[] = [];
  if (dir) {
    rawCands.push({ label: `${dir}/../Textures/${base}`, rel: normJoin([dir, "..", "Textures", base]) });
    rawCands.push({ label: `${dir}/Textures/${base}`, rel: normJoin([dir, "Textures", base]) });
    rawCands.push({ label: `${dir}/${base}`, rel: normJoin([dir, base]) });
  }
  rawCands.push({ label: `Textures/${base}`, rel: normJoin(["Textures", base]) });
  rawCands.push({ label: `CommonRes/${base}`, rel: normJoin(["CommonRes", base]) });
  rawCands.push({ label: `Resource/${base}`, rel: normJoin(["Resource", base]) });
  if (!dir) rawCands.push({ label: base, rel: base });
  const tried: string[] = [];
  const seen = new Set<string>();
  for (const c of rawCands) {
    const key = c.rel.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    tried.push(`${c.label} (${fileByLowerRel.has(key) ? "bulundu" : "yok"})`);
  }
  tried.push(`dosya adı taraması: ${base} (yok)`);
  return tried;
}

/** Short Turkish label for the three-state UI badge. */
export function statusLabel(status: UsageStatus): string {
  switch (status) {
    case "used":
      return "Kullanılıyor";
    case "unused":
      return "Kullanılmıyor";
    case "missing":
      return "Eksik";
    case "duplicate":
      return "Çift";
    case "broken":
      return "Bozuk";
  }
}

/** Lookup helper shared by tabs: node by id. */
export function graphNode(graph: AssetGraph, id: string | null | undefined): AssetNode | null {
  if (!id) return null;
  return graph.nodeById.get(id) ?? null;
}

export function diagnosticsForNode(graph: AssetGraph, nodeId: string): GraphDiagnostic[] {
  return graph.diagnostics.filter((d) => d.nodeId === nodeId);
}

export type { DdsScanEntry, JumpTarget, RecordRef };
