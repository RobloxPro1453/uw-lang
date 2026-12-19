// Map Atelier local API wrappers. Every call targets an existing registered
// Studio command (`map_*`); the wrappers only forward the extended optional
// fields added for party editing, backups and zone TOCTOU protection, plus the
// S16 terrain document session commands (`map_doc_*`).

import { invoke } from "@tauri-apps/api/core";
import type {
  MapPartyWriteResult,
  MapZone,
  MapZonesDoc,
} from "../../api";

export interface MapZonesLoadResult {
  version: number;
  zones: MapZone[];
  exists: boolean;
  sha256?: string;
}

export interface PartyFieldEdit {
  name: string;
  text: string;
}

export interface PartyWriteExtra {
  direction?: number | null;
  icon?: string | null;
  faction?: string | null;
  menu?: string | null;
  file?: string;
  recordMode?: "new" | "override";
  fields?: PartyFieldEdit[];
  expectedSha256?: string;
}

export interface BackupEntry {
  id: string;
  originalRel: string;
  kind: string;
  createdAt: string;
  sha256: string;
  bytes: number;
  reason: string;
  vertices?: number;
  faces?: number;
}

export interface RestoreOut {
  originalRel: string;
  bytes: number;
  sha256: string;
  preRestoreId?: string;
}

// --- S16 terrain document session -----------------------------------------

export interface MapHistoryOut {
  revision: number;
  savedRevision: number;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  undoLabel: string | null;
  redoLabel: string | null;
  historySteps: number;
  historyBytes: number;
}

export interface MapDocStats {
  vertices: number;
  faces: number;
  minZ: number;
  maxZ: number;
  forestFaces: number;
  nonKitFaces: number;
  nonTriangleFaces: number;
  waterVertices: number;
  overfullEdges: number;
  terrainCounts: Record<string, number>;
}

export interface MapDocSnapshot extends MapHistoryOut {
  docId: number;
  root: string;
  sourceKind: "project" | "borrowed" | string;
  sourcePath: string;
  targetPath: string;
  borrowedPath?: string | null;
  sha256: string;
  bytes: number;
  hasBom: boolean;
  vertices: string;
  faces: string;
  faceOffsets: string;
  faceTerrain: number[];
  vertexCount: number;
  faceCount: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  minZ: number;
  maxZ: number;
  stats: MapDocStats;
  warnings: string[];
}

export interface LevelCap {
  kind: "none" | "upper" | "lower" | "fixed" | string;
  value?: number | null;
}

export interface BrushRequest {
  tool: "raise" | "lower" | "flatten" | "smooth" | string;
  x: number;
  y: number;
  radius: number;
  strength: number;
  flattenTarget?: number | null;
  levelCap?: LevelCap | null;
  waterScope?: "land" | "water" | "both" | string;
  staticWater?: boolean;
  label?: string | null;
}

export interface BrushBeginOut {
  locked: boolean;
  flattenTarget?: number | null;
  history: MapHistoryOut;
}

export interface BrushStepOut {
  changed: number[];
  zs: string;
  locked: boolean;
  history: MapHistoryOut;
}

export interface PaintRequest {
  x?: number | null;
  y?: number | null;
  radius?: number | null;
  terrain: number;
  single?: boolean;
  waterScope?: string;
  staticWater?: boolean;
  label?: string | null;
}

export interface PaintOut {
  changedFaces: number[];
  terrainRaw: number;
  locked: boolean;
  history: MapHistoryOut;
}

export interface FillRequest {
  x: number;
  y: number;
  terrain: number;
  dryRun?: boolean;
  waterScope?: string;
  staticWater?: boolean;
  label?: string | null;
}

export interface FillOut {
  count: number;
  dryRun: boolean;
  affected: number[];
  changedFaces: number[];
  terrainRaw: number;
  locked: boolean;
  history: MapHistoryOut;
}

export interface TerrainTransition {
  from: number;
  to: number;
  count: number;
}

export interface MapDiffSummary {
  changedVertices: number;
  changedFaces: number;
  terrainTransitions: TerrainTransition[];
  forestBefore: number;
  forestAfter: number;
  minZBefore: number;
  maxZBefore: number;
  minZAfter: number;
  maxZAfter: number;
  nonKitFaces: number;
  nonTriangleFaces: number;
  zeroAreaFaces: number;
  overfullEdges: number;
}

export interface MapPreflightOut {
  canSave: boolean;
  planToken: string;
  targetPath: string;
  sourceKind: string;
  sourcePath: string;
  sha256Current?: string | null;
  candidateSha256: string;
  candidateBytes: number;
  expectedSha256?: string | null;
  backupRequired: boolean;
  summary: MapDiffSummary;
  warnings: string[];
  errors: string[];
}

export interface MapSaveOut {
  path: string;
  sha256: string;
  bytes: number;
  backupId?: string | null;
  backupPath?: string | null;
  vertices: number;
  faces: number;
}

export interface DocSaveOut {
  saved: MapSaveOut;
  history: MapHistoryOut;
  sha256: string;
  bytes: number;
}

// --- S17 procedural map generator -----------------------------------------

export interface MapGenParams {
  seed: number;
  size: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  maxHeight: number;
  seaLevel: number;
  balance: number;
  island: number;
  relief: number;
  noiseType: string;
  frequency: number;
  octaves: number;
  lacunarity: number;
  gain: number;
  warp: number;
  mountainFreq: number;
  mountainSharpness: number;
  hillHeight: number;
  jaggedness: number;
  noisyCoastlines: number;
  oceanDepth: number;
  rainfall: number;
  windDir: number;
  riverThreshold: number;
  erosion: string;
  erosionStrength: number;
  smoothPasses: number;
  forest: number;
  temperature: number;
}

export interface MapGenRequest {
  params: MapGenParams;
  constraints?: string | null;
  requestId?: string | null;
}

export interface MapGenStats {
  waterFaces: number;
  lakeFaces: number;
  riverFaces: number;
  forestFaces: number;
  terrainCounts: Record<string, number>;
  minZ: number;
  maxZ: number;
  peakCount: number;
  mountainVertices: number;
  constraintCells: number;
}

export interface MapGenPreviewOut {
  generatorVersion: number;
  schemaVersion: number;
  requestId?: string | null;
  noiseKey: string;
  previewKey: string;
  noiseCacheHit: boolean;
  size: number;
  vertexCount: number;
  faceCount: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  minZ: number;
  maxZ: number;
  vertices: string;
  faces: string;
  faceOffsets: string;
  faceTerrain: number[];
  candidateSha256: string;
  candidateBytes: number;
  heightsFingerprint: string;
  stats: MapGenStats;
  noiseMs: number;
  derivedMs: number;
  totalMs: number;
  warnings: string[];
}

export interface MapGenCommitOut {
  snapshot: MapDocSnapshot;
  recipeSaved: boolean;
  recipePath?: string | null;
  recipeWarning?: string | null;
  previewKey: string;
  noiseCacheHit: boolean;
  candidateSha256: string;
  candidateBytes: number;
  totalMs: number;
}

export interface MapGenRecipe {
  version: number;
  generatorVersion: number;
  seed: number;
  size: number;
  bounds: { minX: number; maxX: number; minY: number; maxY: number };
  params: MapGenParams;
  constraintsRef?: string | null;
}

export interface MapGenRecipeLoaded {
  recipe: MapGenRecipe;
  constraints?: string | null;
}

export const mapApi = {
  loadZones(root: string): Promise<MapZonesLoadResult> {
    return invoke("map_zones_load", { root });
  },
  saveZones(
    root: string,
    doc: MapZonesDoc,
    expectedSha256?: string | null,
    resetCorrupt?: boolean,
  ): Promise<MapZonesDoc> {
    return invoke("map_zones_save", {
      root,
      doc,
      expectedSha256: expectedSha256 ?? null,
      resetCorrupt: resetCorrupt ?? false,
    });
  },
  upsertParty(
    root: string,
    mode: "new" | "override" | "update",
    id: string,
    name: string | null,
    likeId: string | null,
    x: number,
    y: number,
    extra?: PartyWriteExtra,
  ): Promise<MapPartyWriteResult> {
    return invoke("map_upsert_party_uw", {
      root,
      mode,
      id,
      name,
      likeId,
      x,
      y,
      extra: extra ?? null,
    });
  },
  updatePartyFields(
    root: string,
    file: string,
    recordMode: "new" | "override",
    id: string,
    fields: PartyFieldEdit[],
  ): Promise<MapPartyWriteResult> {
    return invoke("map_upsert_party_uw", {
      root,
      mode: "update",
      id,
      name: null,
      likeId: null,
      x: 0,
      y: 0,
      extra: { file, recordMode, fields },
    });
  },
  deleteParty(
    root: string,
    file: string,
    mode: "new" | "override",
    id: string,
    expectedSha256?: string | null,
  ): Promise<string> {
    return invoke("map_delete_party_uw", {
      root,
      file,
      mode,
      id,
      expectedSha256: expectedSha256 ?? null,
    });
  },
  listBackups(root: string): Promise<BackupEntry[]> {
    return invoke("map_backups_list", { root });
  },
  restoreBackup(root: string, id: string): Promise<RestoreOut> {
    return invoke("map_backups_restore", { root, id });
  },

  // --- terrain document session (S16) -------------------------------------
  docOpen(root: string): Promise<MapDocSnapshot> {
    return invoke("map_doc_open", { root });
  },
  docClose(root: string, docId: number): Promise<void> {
    return invoke("map_doc_close", { root, docId });
  },
  brushBegin(root: string, docId: number, req: BrushRequest): Promise<BrushBeginOut> {
    return invoke("map_doc_brush_begin", { root, docId, req });
  },
  brushStep(root: string, docId: number, req: BrushRequest): Promise<BrushStepOut> {
    return invoke("map_doc_brush_step", { root, docId, req });
  },
  brushEnd(root: string, docId: number): Promise<MapHistoryOut> {
    return invoke("map_doc_brush_end", { root, docId });
  },
  paint(root: string, docId: number, req: PaintRequest): Promise<PaintOut> {
    return invoke("map_doc_paint", { root, docId, req });
  },
  fill(root: string, docId: number, req: FillRequest): Promise<FillOut> {
    return invoke("map_doc_fill", { root, docId, req });
  },
  docUndo(root: string, docId: number): Promise<MapDocSnapshot> {
    return invoke("map_doc_undo", { root, docId });
  },
  docRedo(root: string, docId: number): Promise<MapDocSnapshot> {
    return invoke("map_doc_redo", { root, docId });
  },
  docClearRedo(root: string, docId: number): Promise<MapHistoryOut> {
    return invoke("map_doc_clear_redo", { root, docId });
  },
  preflight(root: string, docId: number): Promise<MapPreflightOut> {
    return invoke("map_doc_preflight", { root, docId });
  },
  saveMap(root: string, docId: number, planToken: string): Promise<DocSaveOut> {
    return invoke("map_doc_save", { root, docId, planToken });
  },
  docReload(root: string, docId: number): Promise<MapDocSnapshot> {
    return invoke("map_doc_reload", { root, docId });
  },
  copyBorrowed(root: string, docId: number): Promise<MapDocSnapshot> {
    return invoke("map_doc_copy_borrowed", { root, docId });
  },

  // --- procedural map generator (S17) -------------------------------------
  genPreview(root: string, req: MapGenRequest): Promise<MapGenPreviewOut> {
    return invoke("map_gen_preview", { root, req });
  },
  genCommit(root: string, docId: number, req: MapGenRequest): Promise<MapGenCommitOut> {
    return invoke("map_gen_commit", { root, docId, req });
  },
  genCancel(requestId: string): Promise<boolean> {
    return invoke("map_gen_cancel", { requestId });
  },
  genRecipeLoad(root: string): Promise<MapGenRecipeLoaded | null> {
    return invoke("map_gen_recipe_load", { root });
  },
};
