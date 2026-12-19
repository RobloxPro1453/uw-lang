// S27 character preview: read-only Tauri bridge helpers and bounded caches.
//
// New backend commands are invoked directly here (registered in
// studio/src-tauri/src/character_preview.rs + lib.rs) so the shared api.ts
// contract stays untouched. Existing S26 mesh/animation commands and the S24
// DDS preview cache are reused through the model3d bridge. Nothing in this
// module writes to disk.

import { invoke } from "@tauri-apps/api/core";
import { api, type TableRecord } from "../../api";
import {
  parseBrfAnimation,
  parseBrfMeshView,
} from "../model3d/bridge";
import type {
  BrfAnimationOut,
  BrfMeshViewOut,
  BrfSkeletonOut,
} from "../model3d/viewerMath";

export interface PreviewAnimationInfo {
  name: string;
  path: string;
  source: string;
  boneTracks: number;
  rotationKeys: number;
  rootKeys: number;
  minFrame: number | null;
  maxFrame: number | null;
}

export interface PreviewSourceInfo {
  kind: string;
  dir: string;
  files: number;
}

export interface CharacterPreviewIndex {
  gameRoot: string | null;
  scannedFiles: number;
  skippedFiles: number;
  failedFiles: string[];
  sources: PreviewSourceInfo[];
  meshes: Record<string, string>;
  skeletons: Record<string, string>;
  animations: PreviewAnimationInfo[];
  warnings: string[];
  durationMs: number;
}

export interface CharacterTables {
  troops: TableRecord[];
  items: TableRecord[];
  skins: TableRecord[];
  warnings: string[];
}

export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

// --- resource index --------------------------------------------------------

const scanCache = new Map<string, Promise<CharacterPreviewIndex>>();

export function scanCharacterResources(
  workspace: string,
  refresh = false,
): Promise<CharacterPreviewIndex> {
  if (refresh) scanCache.delete(workspace);
  const existing = scanCache.get(workspace);
  if (existing) return existing;
  const promise = invoke<CharacterPreviewIndex>("character_preview_scan", {
    root: workspace,
    refresh,
  }).catch((e) => {
    scanCache.delete(workspace);
    throw e;
  });
  scanCache.set(workspace, promise);
  return promise;
}

// --- bounded LRU caches for parsed payloads --------------------------------

class LruCache<V> {
  private readonly map = new Map<string, V>();
  constructor(private readonly max: number) {}
  get(key: string): V | undefined {
    const v = this.map.get(key);
    if (v !== undefined) {
      this.map.delete(key);
      this.map.set(key, v);
    }
    return v;
  }
  has(key: string): boolean {
    return this.map.has(key);
  }
  delete(key: string): void {
    this.map.delete(key);
  }
  set(key: string, value: V): void {
    if (this.map.has(key)) this.map.delete(key);
    this.map.set(key, value);
    while (this.map.size > this.max) {
      const first = this.map.keys().next().value as string | undefined;
      if (first === undefined) break;
      this.map.delete(first);
    }
  }
}

const skeletonCache = new LruCache<Promise<BrfSkeletonOut>>(32);
const meshViewCache = new LruCache<Promise<BrfMeshViewOut>>(96);
const animationCache = new LruCache<Promise<BrfAnimationOut>>(48);

export function loadSkeletonCached(path: string, name: string): Promise<BrfSkeletonOut> {
  const key = `${path}::${name}`;
  const hit = skeletonCache.get(key);
  if (hit) return hit;
  const promise = invoke<BrfSkeletonOut>("character_preview_skeleton", {
    path,
    skeletonName: name,
  }).catch((e) => {
    skeletonCache.delete(key);
    throw e;
  });
  skeletonCache.set(key, promise);
  return promise;
}

export function loadMeshViewCached(path: string, meshName: string): Promise<BrfMeshViewOut> {
  const key = `${path}::${meshName}`;
  const hit = meshViewCache.get(key);
  if (hit) return hit;
  const promise = parseBrfMeshView(path, meshName).catch((e) => {
    meshViewCache.delete(key);
    throw e;
  });
  meshViewCache.set(key, promise);
  return promise;
}

export function loadAnimationCached(path: string, name: string): Promise<BrfAnimationOut> {
  const key = `${path}::${name}`;
  const hit = animationCache.get(key);
  if (hit) return hit;
  const promise = parseBrfAnimation(path, name).catch((e) => {
    animationCache.delete(key);
    throw e;
  });
  animationCache.set(key, promise);
  return promise;
}

// --- table data (project overrides Native atlas) --------------------------

const tablesCache = new Map<string, Promise<CharacterTables>>();

function mergeById(atlas: TableRecord[], project: TableRecord[]): TableRecord[] {
  const byId = new Map<string, TableRecord>();
  for (const r of atlas) if (!byId.has(r.id)) byId.set(r.id, r);
  for (const r of project) byId.set(r.id, r);
  return Array.from(byId.values());
}

export function fetchCharacterTables(workspace: string, refresh = false): Promise<CharacterTables> {
  if (refresh) tablesCache.delete(workspace);
  const existing = tablesCache.get(workspace);
  if (existing) return existing;
  const promise = (async (): Promise<CharacterTables> => {
    const warnings: string[] = [];
    let projectTables: Record<string, TableRecord[]> = {};
    try {
      const result = await api.tableProjectRecords(workspace);
      projectTables = result.tables ?? {};
    } catch (e) {
      warnings.push(`Proje kayıtları okunamadı: ${errorText(e)}`);
    }
    const atlas = async (table: string): Promise<TableRecord[]> => {
      try {
        return await invoke<TableRecord[]>("table_atlas_records", { root: workspace, table });
      } catch (e) {
        warnings.push(`${table} Native taban kayıtları okunamadı: ${errorText(e)}`);
        return [];
      }
    };
    const [atlasTroops, atlasItems, atlasSkins] = await Promise.all([
      atlas("troops"),
      atlas("items"),
      atlas("skins"),
    ]);
    return {
      troops: mergeById(atlasTroops, projectTables.troops ?? []),
      items: mergeById(atlasItems, projectTables.items ?? []),
      skins: mergeById(atlasSkins, projectTables.skins ?? []),
      warnings,
    };
  })().catch((e) => {
    tablesCache.delete(workspace);
    throw e;
  });
  tablesCache.set(workspace, promise);
  return promise;
}

export function invalidateCharacterCaches(): void {
  scanCache.clear();
  tablesCache.clear();
}
