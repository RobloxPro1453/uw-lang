// Shared cross-platform path helpers for UW Studio frontend panels.

export function baseName(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

export function joinUnder(root: string, rel: string): string {
  const cleanRoot = root.replace(/[\\/]+$/, "");
  const cleanRel = rel.replace(/^[\\/]+/, "");
  return `${cleanRoot}/${cleanRel}`;
}

export function normalizePath(p: string): string {
  return p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

/** Resolves a possibly workspace-relative path against `workspace`. */
export function resolveWorkspacePath(workspace: string | null, file: string): string {
  if (/^[a-zA-Z]:[\\/]/.test(file) || file.startsWith("/") || file.startsWith("\\\\")) {
    return file;
  }
  return workspace ? joinUnder(workspace, file) : file;
}
