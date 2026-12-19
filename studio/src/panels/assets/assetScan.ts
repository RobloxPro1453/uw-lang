// S25a — read-only Tauri scan orchestrator for the Asset Atelier.
//
// Uses only existing backend commands (list_files, read_text_file,
// table_project_records, parse_brf_summary, convert_image_to_png_data_url
// with info=true). No BRF_SCAN_CAP: every BRF and every DDS in the workspace
// is scanned with bounded concurrency, live progress, cancellation and
// incremental partial graphs. Nothing is written to disk.

import { api, type FileEntry, type TableProjectRecordsResult } from "../../api";
import { buildAssetGraph, isExcludedRel, normRel } from "./assetGraph.ts";
import type { AssetGraph, DdsInfo, DdsScanEntry, GraphInput, ScannedSummary } from "./types.ts";

export type ScanPhase = "listing" | "module" | "records" | "brf" | "dds" | "done" | "cancelled" | "error";

export interface ScanProgress {
  phase: ScanPhase;
  label: string;
  done: number;
  total: number;
}

export interface ScanCallbacks {
  onProgress?: (p: ScanProgress) => void;
  /** Incremental (partial) graph while scanning; complete=false. */
  onPartial?: (graph: AssetGraph, progress: ScanProgress) => void;
}

export interface ModuleIniOverride {
  path: string;
  rel: string;
}

export interface AssetScanHandle {
  cancel(): void;
  promise: Promise<AssetGraph>;
}

const BRF_CONCURRENCY = 4;
const DDS_CONCURRENCY = 6;
const PARTIAL_MIN_MS = 220;

function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** Bounded-concurrency worker pool; preserves result order via index slots. */
async function runPool<T, R>(
  items: T[],
  limit: number,
  worker: (item: T, index: number) => Promise<R>,
  isCancelled: () => boolean,
  onEach: (done: number, result: R, index: number) => void,
): Promise<(R | undefined)[]> {
  const results: (R | undefined)[] = new Array(items.length);
  let next = 0;
  let done = 0;
  const lanes = Math.max(1, Math.min(limit, items.length));
  const runLane = async (): Promise<void> => {
    for (;;) {
      if (isCancelled()) return;
      const idx = next++;
      if (idx >= items.length) return;
      let result: R;
      try {
        result = await worker(items[idx], idx);
      } catch (e) {
        result = { __workerError: errorText(e) } as unknown as R;
      }
      if (isCancelled()) return;
      results[idx] = result;
      done += 1;
      onEach(done, result, idx);
    }
  };
  await Promise.all(Array.from({ length: lanes }, () => runLane()));
  return results;
}

export function relativeToWorkspace(workspace: string, absPath: string): string {
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  const p = absPath.replace(/\\/g, "/");
  if (p.toLowerCase().startsWith(`${ws}/`)) return p.slice(ws.length + 1);
  return p;
}

export function createAssetScan(
  workspace: string,
  moduleIniOverride: ModuleIniOverride | null,
  callbacks: ScanCallbacks = {},
): AssetScanHandle {
  let cancelled = false;
  const emit = (p: ScanProgress): void => {
    if (!cancelled || p.phase === "cancelled" || p.phase === "done" || p.phase === "error") {
      callbacks.onProgress?.(p);
    }
  };

  const promise = (async (): Promise<AssetGraph> => {
    const startedAt = Date.now();
    const notes: string[] = [];
    let files: FileEntry[] = [];
    let listingTruncated = false;
    let moduleIniPath: string | null = null;
    let moduleIniRel: string | null = null;
    let moduleIniText: string | null = null;
    let moduleIniError: string | null = null;
    const summaries: ScannedSummary[] = [];
    let records: TableProjectRecordsResult | null = null;
    let recordsError: string | null = null;
    const ddsInfos: Record<string, DdsScanEntry> = {};
    // Records join the graph only after every BRF was parsed, so a partial
    // scan never raises false "record.missing_mesh" findings for BRFs that
    // were not scanned yet.
    let brfsAllDone = false;

    const snapshotInput = (isComplete: boolean): GraphInput => ({
      workspace,
      moduleIniPath,
      moduleIniRel,
      moduleIniText,
      moduleIniError,
      files,
      listingTruncated,
      summaries: summaries.filter((s) => s !== undefined),
      records: brfsAllDone ? records : null,
      recordsError: brfsAllDone ? recordsError : null,
      ddsInfos: { ...ddsInfos },
      extraNotes: [...notes],
      complete: isComplete,
    });

    let lastPartial = 0;
    const emitPartial = (phase: ScanPhase, label: string, done: number, total: number, force = false): void => {
      if (!callbacks.onPartial || cancelled) return;
      const now = Date.now();
      if (!force && now - lastPartial < PARTIAL_MIN_MS) return;
      lastPartial = now;
      try {
        const g = buildAssetGraph(snapshotInput(false));
        callbacks.onPartial(g, { phase, label, done, total });
      } catch {
        /* partial graph failure must never break the scan */
      }
    };

    try {
      emit({ phase: "listing", label: "Dosya listesi ve kayıtlar okunuyor…", done: 0, total: 0 });
      const listPromise = api.listFiles(workspace);
      const recordsPromise: Promise<{ ok: true; value: TableProjectRecordsResult } | { ok: false; error: string }> =
        api
          .tableProjectRecords(workspace)
          .then((value) => ({ ok: true as const, value }))
          .catch((e: unknown) => ({ ok: false as const, error: errorText(e) }));

      let listing: Awaited<typeof listPromise>;
      try {
        listing = await listPromise;
      } catch (e) {
        emit({ phase: "error", label: `Dosya listesi okunamadı: ${errorText(e)}`, done: 0, total: 0 });
        throw e;
      }
      if (cancelled) throw new CancelledError();
      files = listing.entries;
      listingTruncated = listing.truncated;

      // module.ini: chosen override or workspace root.
      if (moduleIniOverride) {
        moduleIniPath = moduleIniOverride.path;
        moduleIniRel = moduleIniOverride.rel;
      } else {
        const rootEntry = listing.entries.find(
          (e) => e.kind === "file" && !normRel(e.rel || e.name).includes("/") && normRel(e.rel || e.name).toLowerCase() === "module.ini",
        );
        moduleIniPath = rootEntry?.path ?? `${workspace.replace(/[\\/]+$/, "")}/module.ini`;
        moduleIniRel = rootEntry ? normRel(rootEntry.rel) : "module.ini";
      }
      emit({ phase: "module", label: "module.ini okunuyor…", done: 0, total: 1 });
      try {
        moduleIniText = await api.readTextFile(moduleIniPath);
        moduleIniError = null;
      } catch (e) {
        moduleIniText = null;
        const err = errorText(e);
        const notFound = /(os error 2|cannot find|no such file|does not exist|not found)/i.test(err);
        moduleIniError = notFound ? null : err;
        if (notFound) notes.push("module.ini bulunamadı; BRF dosyaları dosya adı sırasıyla listelendi.");
        else notes.push(`module.ini okunamadı: ${err}`);
      }
      if (cancelled) throw new CancelledError();

      emit({ phase: "records", label: "Proje kayıtları bekleniyor…", done: 0, total: 1 });
      const recRes = await recordsPromise;
      if (cancelled) throw new CancelledError();
      if (recRes.ok) {
        records = recRes.value;
        recordsError = null;
      } else {
        records = null;
        recordsError = recRes.error;
        notes.push(`Kayıtlar okunamadı: ${recRes.error}`);
      }

      // --- BRF summaries (no cap; bounded concurrency; progressive) ---------
      const brfEntries = files
        .map((e) => ({ ...e, relNorm: normRel(e.rel || e.name), extNorm: (e.ext || "").replace(/^\./, "").toLowerCase() }))
        .filter((e) => e.kind === "file" && e.extNorm === "brf" && !isExcludedRel(e.relNorm))
        .sort((a, b) => a.relNorm.localeCompare(b.relNorm));

      emit({ phase: "brf", label: `BRF taranıyor: 0/${brfEntries.length}`, done: 0, total: brfEntries.length });
      emitPartial("brf", "BRF taraması hazırlanıyor…", 0, brfEntries.length, true);
      let brfDone = 0;
      await runPool(
        brfEntries,
        BRF_CONCURRENCY,
        async (entry) => {
          try {
            const summary = await api.parseBrfSummary(entry.path);
            return { rel: entry.relNorm, path: entry.path, summary, error: null } satisfies ScannedSummary;
          } catch (e) {
            return { rel: entry.relNorm, path: entry.path, summary: null, error: errorText(e) } satisfies ScannedSummary;
          }
        },
        () => cancelled,
        (_done, result) => {
          brfDone += 1;
          summaries.push(result);
          emit({ phase: "brf", label: `BRF taranıyor: ${brfDone}/${brfEntries.length} — ${result.rel}`, done: brfDone, total: brfEntries.length });
          emitPartial("brf", `BRF taranıyor: ${brfDone}/${brfEntries.length}`, brfDone, brfEntries.length);
        },
      );
      if (cancelled) throw new CancelledError();
      brfsAllDone = true;
      // Deterministic summary list once the BRF phase settled.
      summaries.sort((a, b) => a.rel.localeCompare(b.rel));
      emitPartial("brf", "BRF taraması tamam; DDS başlıkları okunuyor…", brfEntries.length, brfEntries.length, true);

      // --- DDS header inspections (module-wide texture audit) ----------------
      const ddsEntries = files
        .map((e) => ({ ...e, relNorm: normRel(e.rel || e.name), extNorm: (e.ext || "").replace(/^\./, "").toLowerCase() }))
        .filter((e) => e.kind === "file" && e.extNorm === "dds" && !isExcludedRel(e.relNorm))
        .sort((a, b) => a.relNorm.localeCompare(b.relNorm));
      emit({ phase: "dds", label: `DDS başlığı okunuyor: 0/${ddsEntries.length}`, done: 0, total: ddsEntries.length });
      let ddsDone = 0;
      await runPool(
        ddsEntries,
        DDS_CONCURRENCY,
        async (entry) => {
          try {
            const info: DdsInfo = await api.ddsInfo(entry.path);
            return { rel: entry.relNorm, entry: { info, error: null } satisfies DdsScanEntry };
          } catch (e) {
            return { rel: entry.relNorm, entry: { info: null, error: errorText(e) } satisfies DdsScanEntry };
          }
        },
        () => cancelled,
        (_done, result) => {
          ddsDone += 1;
          ddsInfos[result.rel] = result.entry;
          emit({ phase: "dds", label: `DDS başlığı okunuyor: ${ddsDone}/${ddsEntries.length}`, done: ddsDone, total: ddsEntries.length });
          emitPartial("dds", `DDS başlığı okunuyor: ${ddsDone}/${ddsEntries.length}`, ddsDone, ddsEntries.length);
        },
      );
      if (cancelled) throw new CancelledError();

      notes.push(`Tarama süresi: ${Date.now() - startedAt} ms`);
      const finalGraph = buildAssetGraph(snapshotInput(true));
      emit({ phase: "done", label: "Tarama tamamlandı.", done: 1, total: 1 });
      return finalGraph;
    } catch (e) {
      if (e instanceof CancelledError || cancelled) {
        notes.push("Tarama iptal edildi; sonuçlar kısmi.");
        const partial = buildAssetGraph(snapshotInput(false));
        emit({ phase: "cancelled", label: "Tarama iptal edildi — sonuçlar kısmi.", done: 0, total: 0 });
        return partial;
      }
      const msg = errorText(e);
      notes.push(`Tarama hatası: ${msg}`);
      const partial = buildAssetGraph(snapshotInput(false));
      emit({ phase: "error", label: `Tarama hatası: ${msg}`, done: 0, total: 0 });
      // Re-throw is avoided: UI shows the graph notes + error banner.
      return partial;
    }
  })();

  return {
    cancel() {
      cancelled = true;
    },
    promise,
  };
}

class CancelledError extends Error {
  constructor() {
    super("scan cancelled");
  }
}
