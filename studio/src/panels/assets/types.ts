// Shared types for the S25a read-only Asset Atelier (Varlık Atölyesi).
// Pure data shapes only — no Tauri, DOM or React imports — so the graph engine
// and its tests run under plain Node type stripping.

import type {
  BrfBbox,
  BrfMaterial,
  BrfSummary,
  FileEntry,
  TableProjectRecordsResult,
} from "../../api";
import type { DdsInfo } from "./DdsInspector";

export type { BrfBbox, BrfMaterial, BrfSummary, DdsInfo, FileEntry, TableProjectRecordsResult };

/** The 8 viewer tabs (Ctrl+1..8); "Gezgin" is the persistent left catalog. */
export type AssetTab =
  | "3b"
  | "doku"
  | "materyal"
  | "iskelet"
  | "carpisma"
  | "ses"
  | "tanilama"
  | "aktar";

export interface AssetTabMeta {
  id: AssetTab;
  label: string;
  shortcut: string;
  title: string;
}

export const ASSET_TABS: readonly AssetTabMeta[] = [
  { id: "3b", label: "3B", shortcut: "Ctrl+1", title: "3B görüntüleme" },
  { id: "doku", label: "Doku", shortcut: "Ctrl+2", title: "Doku galerisi ve DDS inceleme" },
  { id: "materyal", label: "Materyal", shortcut: "Ctrl+3", title: "Materyal ve gölgelendirici" },
  { id: "iskelet", label: "İskelet", shortcut: "Ctrl+4", title: "İskelet ve animasyonlar" },
  { id: "carpisma", label: "Çarpışma", shortcut: "Ctrl+5", title: "Çarpışma gövdeleri" },
  { id: "ses", label: "Ses", shortcut: "Ctrl+6", title: "Ses ve müzik" },
  { id: "tanilama", label: "Tanılama", shortcut: "Ctrl+7", title: "Tanılama / modül doğrulama" },
  { id: "aktar", label: "Aktar", shortcut: "Ctrl+8", title: "İçe / dışa aktarma matrisi" },
];

export type SlotName = "diffuseA" | "diffuseB" | "bump" | "environ" | "specular";

export interface MaterialSlotMeta {
  id: SlotName;
  label: string;
  field: "diffuseA" | "diffuseB" | "bump" | "environ" | "specular";
}

export const MATERIAL_SLOTS: readonly MaterialSlotMeta[] = [
  { id: "diffuseA", label: "diffuseA", field: "diffuseA" },
  { id: "diffuseB", label: "diffuseB", field: "diffuseB" },
  { id: "bump", label: "bump", field: "bump" },
  { id: "environ", label: "environ", field: "environ" },
  { id: "specular", label: "specular", field: "specular" },
];

export type NodeKind =
  | "module"
  | "brf"
  | "mesh"
  | "material"
  | "textureRef"
  | "textureFile"
  | "shader"
  | "skeleton"
  | "animation"
  | "body"
  | "record"
  | "audioFile";

export type UsageStatus = "used" | "unused" | "missing" | "duplicate" | "broken";

export type AssetFilter = "all" | "used" | "unused" | "missing" | "duplicate" | "broken";

export const STATUS_LABELS: Record<UsageStatus, string> = {
  used: "Kullanılıyor",
  unused: "Kullanılmıyor",
  missing: "Eksik",
  duplicate: "Çift",
  broken: "Bozuk",
};

export const KIND_LABELS: Record<NodeKind, string> = {
  module: "Modül",
  brf: "BRF dosyası",
  mesh: "Mesh",
  material: "Materyal",
  textureRef: "Doku başvurusu",
  textureFile: "Doku dosyası",
  shader: "Shader",
  skeleton: "İskelet",
  animation: "Animasyon",
  body: "Çarpışma gövdesi",
  record: "Kayıt",
  audioFile: "Ses dosyası",
};

export interface ModuleIniEntry {
  key: string;
  value: string;
  /** 1-based line number in module.ini. */
  line: number;
  raw: string;
}

export interface ModuleIniSummary {
  path: string;
  /** Workspace-relative path when inside the workspace, else absolute path. */
  rel: string;
  found: boolean;
  /** Every parsed key line in file order (unknown keys preserved). */
  entries: ModuleIniEntry[];
  loadResources: ModuleIniEntry[];
  loadModResources: ModuleIniEntry[];
  /** Last value of non-list keys (lowercased key). */
  flags: Record<string, string>;
  lineCount: number;
  error?: string;
}

/** One material texture slot resolution result. */
export interface SlotResolution {
  slot: SlotName;
  rawValue: string;
  /** False for empty string / "none" (an unused slot). */
  filled: boolean;
  resolvedRel: string | null;
  resolvedPath: string | null;
  /** Ordered candidate probes, e.g. "Textures/x.dds (bulundu)". */
  tried: string[];
}

export interface TextureSlotUser {
  brfRel: string;
  materialName: string;
  materialNodeId: string;
  slot: SlotName | "textureRef";
  rawValue: string;
}

export interface RecordRef {
  table: string;
  kind: string;
  id: string;
  file: string;
  line: number;
  mode?: string;
  like?: string | null;
}

export interface GraphRecordExtra extends RecordRef {
  duplicateCount?: number;
  assetFields?: string[];
  missingCount?: number;
}

export interface AssetNodeExtra {
  // module
  moduleInfo?: ModuleIniSummary;
  // brf
  rfver?: number | null;
  warband?: boolean;
  sizeBytes?: number;
  listedInModuleIni?: boolean;
  moduleOrder?: number | null;
  listedKind?: "mod" | "common" | null;
  counts?: Record<string, number>;
  // object nodes
  brfRel?: string;
  brfPath?: string | null;
  index?: number;
  duplicateCount?: number;
  effectiveId?: string | null;
  // mesh
  materialName?: string;
  flags?: number;
  vertexCount?: number;
  positionCount?: number;
  triangleCount?: number;
  extraFrames?: number;
  boneGroups?: number;
  bbox?: BrfBbox | null;
  hasTangents?: boolean;
  warbandFormat?: boolean;
  textureName?: string | null;
  // material
  material?: BrfMaterial;
  slots?: SlotResolution[];
  missingCount?: number;
  unknownShader?: boolean;
  // texture file / audio file
  ext?: string;
  ddsInfo?: DdsInfo | null;
  ddsError?: string | null;
  referencedBy?: TextureSlotUser[];
  audioKind?: "sound" | "music";
  // record
  record?: GraphRecordExtra;
  // free-form notes shown in the inspector
  notes?: string[];
}

export interface AssetNode {
  id: string;
  kind: NodeKind;
  name: string;
  /** Scope = workspace-relative BRF/file path (or "" for module/record). */
  scope: string;
  /** Absolute path when known. */
  path: string | null;
  /** Workspace-relative path when known. */
  rel: string | null;
  status: UsageStatus;
  /** Short one-line subtitle (Turkish). */
  detail: string;
  extra: AssetNodeExtra;
}

export type EdgeKind =
  | "mesh_material"
  | "mesh_skeleton"
  | "material_shader"
  | "material_texture"
  | "texture_ref_file"
  | "record_mesh"
  | "record_body"
  | "record_audio";

export interface AssetEdge {
  id: string;
  from: string;
  to: string;
  kind: EdgeKind;
  /** Field or slot that produced the edge (e.g. "diffuseA", "meshes"). */
  field: string;
  resolved: boolean;
  tried?: string[];
  note?: string;
}

export type GraphSeverity = "error" | "warning" | "info";

export interface JumpTarget {
  tab?: AssetTab;
  nodeId?: string;
  path?: string;
  mesh?: string;
  material?: string;
  texture?: string;
  slot?: SlotName;
  record?: RecordRef;
}

export interface GraphDiagnostic {
  id: string;
  code: string;
  severity: GraphSeverity;
  /** Plain Turkish user-facing message. */
  message: string;
  nodeId?: string;
  file?: string;
  line?: number;
  jump: JumpTarget;
  tried?: string[];
}

export interface GraphStats {
  totalNodes: number;
  byKind: Record<string, number>;
  byStatus: Record<string, number>;
  brfFiles: number;
  brfScanned: number;
  brfFailed: number;
  records: number;
  recordTables: number;
  ddsFiles: number;
  ddsInspected: number;
  ddsFailed: number;
  meshCount: number;
  materialCount: number;
  shaderCount: number;
  textureRefCount: number;
  skeletonCount: number;
  animationCount: number;
  bodyCount: number;
  audioFiles: number;
  textureFiles: number;
  errors: number;
  warnings: number;
  infos: number;
  unusedObjects: number;
  unusedDds: number;
  duplicateObjects: number;
  duplicateRecords: number;
  duplicateTextureFiles: number;
  missingRefs: number;
  edges: number;
  resolvedEdges: number;
}

export interface AssetGraph {
  workspace: string;
  module: ModuleIniSummary | null;
  nodes: AssetNode[];
  nodeById: Map<string, AssetNode>;
  edges: AssetEdge[];
  diagnostics: GraphDiagnostic[];
  /** Incoming resolved edges per node id. */
  usedBy: Map<string, AssetEdge[]>;
  /** Outgoing resolved edges per node id. */
  uses: Map<string, AssetEdge[]>;
  scanNotes: string[];
  complete: boolean;
  generationMs: number;
  stats: GraphStats;
  /** BRF rel paths in module.ini / load order. */
  brfOrder: string[];
}

export interface ScannedSummary {
  rel: string;
  path: string;
  summary: BrfSummary | null;
  error: string | null;
}

export interface DdsScanEntry {
  info: DdsInfo | null;
  error: string | null;
}

export interface GraphInput {
  workspace: string;
  moduleIniPath: string | null;
  moduleIniRel: string | null;
  moduleIniText: string | null;
  moduleIniError?: string | null;
  files: FileEntry[];
  listingTruncated: boolean;
  summaries: ScannedSummary[];
  records: TableProjectRecordsResult | null;
  recordsError?: string | null;
  /** Keyed by normalized workspace-relative path (original case). */
  ddsInfos: Record<string, DdsScanEntry>;
  extraNotes?: string[];
  complete: boolean;
}

/** Params accepted through `openPanel("assets", { params })`. */
export interface AssetParams {
  tab?: AssetTab;
  path?: string;
  rel?: string;
  mesh?: string;
  material?: string;
  texture?: string;
  slot?: SlotName;
  nodeId?: string;
  edit?: boolean;
  diagCode?: string;
}
