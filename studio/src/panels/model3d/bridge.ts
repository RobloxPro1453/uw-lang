// Tauri bridge helpers for the S26 3D viewer commands
// (`parse_brf_mesh_view`, `parse_brf_animation`, `parse_brf_bodies`).
// Falls back to the older `parse_brf_mesh` command when the richer command is
// unavailable (older backend build), so the viewer still opens static meshes.

import { invoke } from "@tauri-apps/api/core";
import { api } from "../../api";
import type {
  BrfAnimationOut,
  BrfBodyOut,
  BrfMeshViewOut,
} from "./viewerMath";

export function parseBrfMeshView(
  path: string,
  meshName: string,
): Promise<BrfMeshViewOut> {
  return invoke("parse_brf_mesh_view", { path, meshName });
}

export function parseBrfAnimation(
  path: string,
  animationName: string,
): Promise<BrfAnimationOut> {
  return invoke("parse_brf_animation", { path, animationName });
}

export function parseBrfBodies(path: string): Promise<BrfBodyOut[]> {
  return invoke("parse_brf_bodies", { path });
}

function isUnknownCommandError(error: unknown): boolean {
  const text =
    typeof error === "string"
      ? error
      : error instanceof Error
        ? error.message
        : String(error);
  return /parse_brf_mesh_view/.test(text) && /not found|unknown|unrecognized/i.test(text);
}

/** Fetch the full viewer payload; if the backend predates the S26 command,
 *  fall back to the legacy base-frame detail with empty overlays. */
export async function parseBrfMeshViewWithFallback(
  path: string,
  meshName: string,
): Promise<{ view: BrfMeshViewOut; legacy: boolean }> {
  try {
    const view = await parseBrfMeshView(path, meshName);
    return { view, legacy: false };
  } catch (e) {
    if (!isUnknownCommandError(e)) throw e;
    const detail = await api.parseBrfMesh(path, meshName);
    const view: BrfMeshViewOut = {
      ...detail,
      posIndices: "",
      extraFrames: [],
      skinGroups: [],
      skeletons: [],
      animations: [],
      material: null,
    };
    return { view, legacy: true };
  }
}

// --- Texture conversion cache (DDS -> PNG data URL via the S24 backend) ----

export type TextureCacheEntry =
  | "loading"
  | { status: "ok"; url: string }
  | { status: "error" };

/** Converted data-URL cache keyed by absolute file path (module lifetime;
 *  bounded by eviction of oldest entries beyond 96 paths). */
const textureCache = new Map<string, TextureCacheEntry>();
const MAX_TEXTURE_CACHE = 96;

export function getTextureCache(path: string): TextureCacheEntry | undefined {
  return textureCache.get(path);
}

export function ensureTextureLoaded(
  path: string,
  onSettled: () => void,
): TextureCacheEntry {
  const existing = textureCache.get(path);
  if (existing && existing !== "loading") return existing;
  if (existing === "loading") return existing;
  textureCache.set(path, "loading");
  void api
    .convertImageToPngDataUrl(path)
    .then((url) => {
      if (textureCache.size > MAX_TEXTURE_CACHE) {
        const first = textureCache.keys().next().value;
        if (first !== undefined && first !== path) textureCache.delete(first);
      }
      textureCache.set(path, { status: "ok", url });
      onSettled();
    })
    .catch(() => {
      textureCache.set(path, { status: "error" });
      onSettled();
    });
  return "loading";
}
