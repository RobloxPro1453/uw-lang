// Read-only image preview loader for the S25a Asset Atelier (Doku gallery,
// inspector thumbnails). Converts DDS/images to PNG data URLs through the
// existing S24 backend command with a small concurrency queue and a bounded
// in-memory cache. No files are written.

import { invoke } from "@tauri-apps/api/core";
import { api } from "../../api";

const MAX_CONCURRENCY = 4;
const MAX_CACHE = 120;

interface QueueJob {
  run: () => Promise<void>;
}

const queue: QueueJob[] = [];
let active = 0;

function pump(): void {
  while (active < MAX_CONCURRENCY && queue.length > 0) {
    const job = queue.shift()!;
    active += 1;
    job
      .run()
      .catch(() => undefined)
      .finally(() => {
        active -= 1;
        pump();
      });
  }
}

function enqueue<T>(task: () => Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    queue.push({
      run: async () => {
        try {
          resolve(await task());
        } catch (e) {
          reject(e);
        }
      },
    });
    pump();
  });
}

const previewCache = new Map<string, Promise<string>>();

function isBrowserOnlyImage(path: string): boolean {
  return /\.(webp|gif|svg)$/i.test(path);
}

/** Load a PNG data URL preview for an image path (DDS mip-aware). */
export function loadImagePreview(path: string, mip = 0): Promise<string> {
  const key = `${path}#${mip}`;
  const cached = previewCache.get(key);
  if (cached) return cached;
  const promise = enqueue(async () => {
    if (isBrowserOnlyImage(path) && mip === 0) {
      // `image` backend features do not cover webp/gif: let the webview decode
      // the raw file data URL instead (read-only).
      try {
        return await api.readImageDataUrl(path);
      } catch {
        return await invoke<string>("convert_image_to_png_data_url", { path });
      }
    }
    try {
      return await invoke<string>("convert_image_to_png_data_url", { path, mip });
    } catch (e) {
      if (mip === 0) {
        try {
          return await api.readImageDataUrl(path);
        } catch {
          /* fall through to the original conversion error */
        }
      }
      throw e;
    }
  });
  previewCache.set(key, promise);
  if (previewCache.size > MAX_CACHE) {
    const first = previewCache.keys().next().value;
    if (first !== undefined) previewCache.delete(first);
  }
  // Failed loads are not cached forever (a file may be fixed on disk).
  promise.catch(() => {
    previewCache.delete(key);
  });
  return promise;
}

/** Drop cached previews after a rescan or an external edit. */
export function invalidatePreviewCache(pathPrefix?: string): void {
  if (!pathPrefix) {
    previewCache.clear();
    return;
  }
  for (const key of [...previewCache.keys()]) {
    if (key.startsWith(pathPrefix)) previewCache.delete(key);
  }
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
