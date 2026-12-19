// Lazy, bounded BRF mesh resolver for the read-only Scene Atelier viewport.
// Scans workspace `.brf` summaries once per workspace, maps scene_prop / item
// table indices (best effort from atlas order + project records) and loads at
// most MAX_SCENE_MESHES unique base-frame meshes through the existing
// `parse_brf_mesh` command. Any failure falls back to a marker; nothing here
// writes files.

import { useEffect, useState } from "react";
import {
  api,
  inTauri,
  type BrfMeshDetail,
  type SceneOpenResult,
  type TableRecord,
} from "../../../api";

export const MAX_SCENE_BRFS = 64;
export const MAX_SCENE_MESHES = 256;
export const MAX_SCENE_TEXTURES = 128;

export interface SceneMeshResolver {
  /** Best-effort mesh name for a scene object (prop/item); null => marker. */
  meshNameFor(typeRaw: number, id: number, tag: string): string | null;
  /** Loads one base-frame mesh; null on unresolved/limit/error. */
  resolve(meshName: string): Promise<BrfMeshDetail | null>;
  /** S19d texture expansion: decodes a resolved DDS/PNG path to a PNG data URL. */
  texture?(path: string): Promise<string | null>;
}

export interface SceneMeshContextState {
  resolver: SceneMeshResolver | null;
  loading: boolean;
  brfCount: number;
  meshCount: number;
  warnings: string[];
}

function meshField(record: TableRecord): string | null {
  const field =
    record.fields.find((f) => f.name === "mesh_name") ??
    record.fields.find((f) => f.name === "mesh");
  if (!field) return null;
  if (typeof field.value === "string" && field.value.trim()) return field.value.trim();
  const text = field.text.trim().replace(/^["']|["']$/g, "");
  return text || null;
}

function detailMesh(detail: string | null | undefined): string | null {
  if (!detail) return null;
  const m = /mesh(?:_name)?\s*[:=]\s*"?([A-Za-z0-9_]+)/i.exec(detail);
  return m ? m[1]! : null;
}

function tagLookup(map: Map<string, string>, tag: string): string | null {
  if (!tag) return null;
  return map.get(tag) ?? map.get(tag.toLowerCase()) ?? null;
}

export function useSceneMeshContext(
  workspace: string | null,
  open: SceneOpenResult | null,
): SceneMeshContextState {
  const [state, setState] = useState<SceneMeshContextState>({
    resolver: null,
    loading: false,
    brfCount: 0,
    meshCount: 0,
    warnings: [],
  });
  const docKey = open?.docId ?? "";

  useEffect(() => {
    if (!inTauri || !workspace || !docKey || !open) {
      setState({ resolver: null, loading: false, brfCount: 0, meshCount: 0, warnings: [] });
      return;
    }
    let cancelled = false;
    setState({ resolver: null, loading: true, brfCount: 0, meshCount: 0, warnings: [] });
    const warnings: string[] = [];

    const build = async (): Promise<void> => {
      // 1. Workspace BRF files (bounded; truncated listing is reported).
      let brfFiles: string[] = [];
      try {
        const listing = await api.listFiles(workspace);
        if (listing.truncated) {
          warnings.push(
            "Dosya listesi kısaltıldı (100.000 giriş / derinlik 16 sınırı): bazı BRF dosyaları taranmamış olabilir.",
          );
        }
        brfFiles = listing.entries
          .filter((e) => e.kind === "file" && e.ext === "brf")
          .map((e) => e.path)
          .sort();
      } catch (e) {
        warnings.push(`BRF dosyaları listelenemedi: ${e instanceof Error ? e.message : String(e)}`);
      }
      if (brfFiles.length > MAX_SCENE_BRFS) {
        warnings.push(
          `${brfFiles.length} BRF dosyasından yalnız ilk ${MAX_SCENE_BRFS} tanesi önizleme için tarandı.`,
        );
        brfFiles = brfFiles.slice(0, MAX_SCENE_BRFS);
      }

      const meshToBrf = new Map<string, string>();
      let conflictCount = 0;
      for (let i = 0; i < brfFiles.length; i += 6) {
        if (cancelled) return;
        const chunk = brfFiles.slice(i, i + 6);
        await Promise.all(
          chunk.map(async (path) => {
            try {
              const summary = await api.parseBrfSummary(path);
              for (const mesh of summary.meshes) {
                if (!meshToBrf.has(mesh.name)) meshToBrf.set(mesh.name, path);
                else if (meshToBrf.get(mesh.name) !== path) conflictCount += 1;
              }
            } catch (e) {
              warnings.push(
                `${path.split(/[\\/]/).pop() ?? path}: ${e instanceof Error ? e.message : String(e)}`,
              );
            }
          }),
        );
      }
      if (conflictCount > 0) {
        warnings.push(
          `${conflictCount} mesh adı birden fazla BRF dosyasında geçiyor; ilk bulunan kullanıldı.`,
        );
      }

      // 2. Catalog: numeric table index -> mesh_name (best effort).
      const propByIndex = new Map<number, string>();
      const propByTag = new Map<string, string>();
      const itemByIndex = new Map<number, string>();
      const itemByTag = new Map<string, string>();

      const loadTable = async (
        table: "scene_props" | "items",
        byIndex: Map<number, string>,
        byTag: Map<string, string>,
      ): Promise<void> => {
        try {
          const byRecordId = new Map<string, string>();
          const props = await api.tableProjectRecords(workspace, table);
          for (const record of props.tables[table] ?? []) {
            const mesh = meshField(record);
            if (!mesh) continue;
            byRecordId.set(record.id, mesh);
            byTag.set(record.id, mesh);
            byTag.set(record.id.toLowerCase(), mesh);
          }
          try {
            const entries = await api.atlasTableEntries(table, workspace);
            entries.forEach((entry, index) => {
              const mesh = byRecordId.get(entry.id) ?? detailMesh(entry.detail);
              if (mesh) byIndex.set(index, mesh);
            });
          } catch (e) {
            warnings.push(
              `${table} atlas sırası okunamadı (proje kayıtları kullanılıyor): ${
                e instanceof Error ? e.message : String(e)
              }`,
            );
          }
        } catch (e) {
          warnings.push(
            `${table} kayıtları okunamadı: ${e instanceof Error ? e.message : String(e)}`,
          );
        }
      };
      await Promise.all([
        loadTable("scene_props", propByIndex, propByTag),
        loadTable("items", itemByIndex, itemByTag),
      ]);
      if (cancelled) return;

      const cache = new Map<string, Promise<BrfMeshDetail | null>>();
      const textureCache = new Map<string, Promise<string | null>>();
      let limitWarned = false;
      let textureLimitWarned = false;
      const resolver: SceneMeshResolver = {
        texture(path) {
          if (!path) return Promise.resolve(null);
          const existing = textureCache.get(path);
          if (existing) return existing;
          if (textureCache.size >= MAX_SCENE_TEXTURES) {
            if (!textureLimitWarned) {
              textureLimitWarned = true;
              warnings.push(
                `Önizlemede en fazla ${MAX_SCENE_TEXTURES} benzersiz doku yüklenir; kalan meshler düz renkle çizilir.`,
              );
            }
            return Promise.resolve(null);
          }
          const promise = api
            .convertImageToPngDataUrl(path)
            .then((dataUrl) => dataUrl)
            .catch((e: unknown) => {
              warnings.push(
                `${path.split(/[\\/]/).pop() ?? path}: doku yüklenemedi (${
                  e instanceof Error ? e.message : String(e)
                })`,
              );
              return null;
            });
          textureCache.set(path, promise);
          return promise;
        },
        meshNameFor(typeRaw, id, tag) {
          if (typeRaw === 0) {
            return propByIndex.get(id) ?? tagLookup(propByTag, tag);
          }
          if (typeRaw === 2) {
            return itemByIndex.get(id) ?? tagLookup(itemByTag, tag);
          }
          return null;
        },
        resolve(meshName) {
          if (!meshName || !meshToBrf.has(meshName)) return Promise.resolve(null);
          const existing = cache.get(meshName);
          if (existing) return existing;
          if (cache.size >= MAX_SCENE_MESHES) {
            if (!limitWarned) {
              limitWarned = true;
              warnings.push(
                `Önizlemede en fazla ${MAX_SCENE_MESHES} benzersiz BRF mesh yüklenir; kalan nesneler işaretçiyle gösterilir.`,
              );
            }
            return Promise.resolve(null);
          }
          const brfPath = meshToBrf.get(meshName)!;
          const promise = api
            .parseBrfMesh(brfPath, meshName)
            .then((detail) => detail)
            .catch((e: unknown) => {
              warnings.push(
                `${meshName}: ${e instanceof Error ? e.message : String(e)}`,
              );
              return null;
            });
          cache.set(meshName, promise);
          return promise;
        },
      };
      setState({
        resolver,
        loading: false,
        brfCount: brfFiles.length,
        meshCount: meshToBrf.size,
        warnings: [...warnings],
      });
    };

    void build().catch((e: unknown) => {
      if (cancelled) return;
      setState({
        resolver: null,
        loading: false,
        brfCount: 0,
        meshCount: 0,
        warnings: [...warnings, `Mesh çözümleyici kurulamadı: ${e instanceof Error ? e.message : String(e)}`],
      });
    });
    return () => {
      cancelled = true;
    };
    // `open` identity changes with each opened document; docKey covers it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace, docKey]);

  return state;
}
