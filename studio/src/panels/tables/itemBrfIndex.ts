// Workspace BRF mesh index for the S07 item form (mesh picker + 3D preview).
// Read-only: lists workspace `.brf` files once while the Items tab is open,
// parses each summary (bounded) and maps mesh name -> BRF path. Scanning is
// separate from the record engine and never writes files.

import { useEffect, useRef, useState } from "react";
import { api, inTauri } from "../../api";

export const MAX_ITEM_BRFS = 64;

export interface ItemBrfFile {
  path: string;
  /** Project-relative display label. */
  label: string;
  meshes: string[];
}

export interface ItemBrfIndex {
  loading: boolean;
  files: ItemBrfFile[];
  /** First BRF file that contains each mesh name. */
  meshToBrf: Map<string, string>;
  warnings: string[];
}

export function emptyItemBrfIndex(): ItemBrfIndex {
  return { loading: false, files: [], meshToBrf: new Map(), warnings: [] };
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function useItemBrfIndex(workspace: string | null, enabled: boolean): ItemBrfIndex {
  const [state, setState] = useState<ItemBrfIndex>(emptyItemBrfIndex);
  const loadedRef = useRef<string | null>(null);

  useEffect(() => {
    if (!inTauri || !workspace) {
      loadedRef.current = null;
      setState(emptyItemBrfIndex());
      return;
    }
    if (!enabled) return;
    if (loadedRef.current === workspace) return;
    loadedRef.current = workspace;
    let cancelled = false;
    setState({ ...emptyItemBrfIndex(), loading: true });
    void (async () => {
      const warnings: string[] = [];
      let files: ItemBrfFile[] = [];
      const meshToBrf = new Map<string, string>();
      try {
        const listing = await api.listFiles(workspace);
        if (listing.truncated) {
          warnings.push(
            "Dosya listesi kısaltıldı (100.000 giriş / derinlik 16 sınırı): bazı BRF dosyaları taranmamış olabilir.",
          );
        }
        const brfEntries = listing.entries
          .filter((e) => e.kind === "file" && e.ext.replace(/^\./, "").toLowerCase() === "brf")
          .sort((a, b) => a.rel.localeCompare(b.rel, "tr"));
        if (brfEntries.length > MAX_ITEM_BRFS) {
          warnings.push(
            `${brfEntries.length} BRF dosyasından yalnız ilk ${MAX_ITEM_BRFS} tanesi mesh seçici/önizleme için tarandı.`,
          );
        }
        const bounded = brfEntries.slice(0, MAX_ITEM_BRFS);
        const labels = new Map<string, string>();
        files = bounded.map((entry) => {
          labels.set(entry.path, entry.rel);
          return { path: entry.path, label: entry.rel, meshes: [] };
        });
        let conflicts = 0;
        const fileByPath = new Map(files.map((f) => [f.path, f]));
        for (let i = 0; i < bounded.length; i += 4) {
          if (cancelled) return;
          const chunk = bounded.slice(i, i + 4);
          await Promise.all(
            chunk.map(async (entry) => {
              try {
                const summary = await api.parseBrfSummary(entry.path);
                const target = fileByPath.get(entry.path);
                if (!target) return;
                target.meshes = summary.meshes.map((m) => m.name);
                for (const mesh of summary.meshes) {
                  const existing = meshToBrf.get(mesh.name);
                  if (!existing) meshToBrf.set(mesh.name, entry.path);
                  else if (existing !== entry.path) conflicts += 1;
                }
              } catch (e: unknown) {
                warnings.push(
                  `${baseName(entry.path)}: ${e instanceof Error ? e.message : String(e)}`,
                );
              }
            }),
          );
        }
        if (conflicts > 0) {
          warnings.push(
            `${conflicts} mesh adı birden fazla BRF dosyasında geçiyor; önizlemede ilk bulunan kullanıldı.`,
          );
        }
        files = files.map((f) => ({ ...f, label: labels.get(f.path) ?? f.label }));
      } catch (e: unknown) {
        warnings.push(
          `BRF dosyaları listelenemedi: ${e instanceof Error ? e.message : String(e)}`,
        );
      }
      if (cancelled) return;
      setState({ loading: false, files, meshToBrf, warnings });
    })();
    return () => {
      cancelled = true;
      if (loadedRef.current === workspace) loadedRef.current = null;
    };
  }, [workspace, enabled]);

  return state;
}
