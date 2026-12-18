// Project-boundary helpers for Explorer moves and the "ayrı proje" badge.
// A folder with its own `main.uw` is a separate UW project: its files belong
// to that project's `slots.lock`, not to the outer project's. Moving a source
// across that boundary is refused with a clear Turkish warning; moving an
// entire separate project folder keeps its own relative lock intact.

import type { FileEntry } from "../../api";

export const SEPARATE_PROJECT_BADGE = "ayrı proje";

function normalizeRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
}

function parentOf(rel: string): string {
  const idx = rel.lastIndexOf("/");
  return idx > 0 ? rel.slice(0, idx) : "";
}

/** True for a file entry named `main.uw` (case-insensitive). */
export function isMainUwEntry(entry: FileEntry): boolean {
  return entry.kind === "file" && entry.name.toLowerCase() === "main.uw";
}

/** True when `dirRel` (relative to the workspace root, "" = root) holds a `main.uw` file. */
export function mainUwAt(entryByRel: Map<string, FileEntry>, dirRel: string): boolean {
  const cleanDir = normalizeRel(dirRel);
  const key = cleanDir ? `${cleanDir}/main.uw` : "main.uw";
  const found = entryByRel.get(key);
  return found !== undefined && found.kind === "file";
}

/** Nearest folder at or above `startDir` that has its own `main.uw`, or null. */
export function nearestProjectRoot(
  entryByRel: Map<string, FileEntry>,
  startDir: string,
): string | null {
  let dir = normalizeRel(startDir);
  for (;;) {
    if (mainUwAt(entryByRel, dir)) return dir;
    if (!dir) return null;
    dir = parentOf(dir);
  }
}

/**
 * Which project an entry belongs to. A folder with its own `main.uw` is a
 * separate project root itself (`isProjectRoot: true`); every other entry
 * belongs to the nearest ancestor folder with `main.uw` (null outside any
 * UW project).
 */
export function projectRootOfEntry(
  entryByRel: Map<string, FileEntry>,
  entry: FileEntry,
): { root: string | null; isProjectRoot: boolean } {
  const rel = normalizeRel(entry.rel);
  if (entry.kind === "dir" && mainUwAt(entryByRel, rel)) {
    return { root: rel, isProjectRoot: true };
  }
  return { root: nearestProjectRoot(entryByRel, parentOf(rel)), isProjectRoot: false };
}

/** True when a folder contains a `main.uw` file anywhere below it. */
export function folderContainsMainUw(
  entryByRel: Map<string, FileEntry>,
  dirRel: string,
): boolean {
  const cleanDir = normalizeRel(dirRel);
  const prefix = cleanDir ? `${cleanDir}/` : "";
  for (const entry of entryByRel.values()) {
    if (isMainUwEntry(entry) && normalizeRel(entry.rel).startsWith(prefix)) return true;
  }
  return false;
}

/**
 * A clear Turkish refusal when moving/renaming `entry` to `nextRel` crosses a
 * project boundary (outer project -> nested separate project, nested project
 * -> outer, or a project file -> outside its project). `null` means allowed.
 */
export function moveBoundaryError(
  entryByRel: Map<string, FileEntry>,
  entry: FileEntry,
  nextRel: string,
): string | null {
  const { root: oldRoot, isProjectRoot } = projectRootOfEntry(entryByRel, entry);
  if (isProjectRoot || oldRoot === null) return null;
  const target = normalizeRel(nextRel);
  const newRoot = nearestProjectRoot(entryByRel, parentOf(target));
  if (newRoot === oldRoot) return null;
  const kind = entry.kind === "dir" ? "Klasör" : "Dosya";
  if (newRoot !== null) {
    const sourcePhrase = oldRoot ? `“${oldRoot}” projesine ait` : "kök projeye ait";
    const targetPhrase = newRoot ? `“${newRoot}” ayrı projesinin` : "kök projenin";
    return `Taşıma proje sınırını geçemez: “${entry.name}” ${sourcePhrase}, hedef ${targetPhrase} içinde. ${kind} taşınmadı.`;
  }
  const ownerPhrase = oldRoot ? `“${oldRoot}” projesinin` : "kök projenin";
  return `Taşıma proje sınırını geçemez: “${entry.name}” ${ownerPhrase} dışına çıkamaz. ${kind} taşınmadı.`;
}

/** Turkish confirmation text before moving/renaming a `main.uw` (or a folder holding one). */
export function mainUwProtectedMoveWarning(
  entryName: string,
  isDir: boolean,
  oldRel: string,
  nextRel: string,
  renaming: boolean,
): string {
  const action = renaming ? "Yeniden adlandırılırsa" : "Taşınırsa";
  const subject = isDir
    ? `“${entryName}” klasörü bir UW projesinin main.uw giriş dosyasını içeriyor.`
    : `“${entryName}” dosyası UW projesinin main.uw giriş dosyasıdır.`;
  return `${subject} ${action} proje derlenemeyebilir. Devam edilsin mi?\n\n(${oldRel} → ${nextRel})`;
}

/** Turkish confirmation text before deleting a `main.uw` (or a folder holding one). */
export function mainUwDeleteWarning(entryName: string, isDir: boolean, relClean: string): string {
  const subject = isDir
    ? `“${entryName}” klasörü bir UW projesinin main.uw giriş dosyasını içeriyor.`
    : `“${entryName}” dosyası UW projesinin main.uw giriş dosyasıdır.`;
  return `${subject} Silinirse proje derlenemez. Yine de Geri Dönüşüm Kutusu'na taşınsın mı?\n\n(${relClean})`;
}
