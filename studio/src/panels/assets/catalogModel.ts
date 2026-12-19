// Pure catalog-tree model for the S25a Asset Atelier left pane.
// Builds flattened, virtual-list-ready rows from the AssetGraph tree:
//   module.ini -> BRF files -> object type groups -> objects
//   texture/audio folders -> files
//   records -> tables -> asset-bearing records
// Search + status filters auto-expand only matching branches.

import { KIND_LABELS, type AssetFilter, type AssetGraph, type AssetNode, type NodeKind, type UsageStatus } from "./types.ts";

export type CatalogIcon =
  | "module"
  | "brf"
  | "mesh"
  | "material"
  | "texture"
  | "textureFile"
  | "shader"
  | "skeleton"
  | "animation"
  | "body"
  | "record"
  | "audio"
  | "folder"
  | "group";

export interface CatalogRow {
  key: string;
  depth: number;
  kind: "group" | "node";
  label: string;
  sub?: string;
  icon: CatalogIcon;
  nodeId?: string;
  status?: UsageStatus;
  missing?: boolean;
  expandable: boolean;
  expanded: boolean;
  count?: number;
  badge?: string;
}

export interface CatalogOptions {
  search: string;
  filter: AssetFilter;
  expanded: ReadonlySet<string>;
}

interface Branch {
  key: string;
  label: string;
  sub?: string;
  icon: CatalogIcon;
  nodeId?: string;
  status?: UsageStatus;
  missing?: boolean;
  badge?: string;
  children: Branch[];
  /** Explicit count override (groups show total, not just loaded). */
  count?: number;
}

const OBJECT_GROUP_ORDER: { kind: NodeKind; key: string; label: string; icon: CatalogIcon }[] = [
  { kind: "mesh", key: "meshes", label: "Mesh'ler", icon: "mesh" },
  { kind: "material", key: "materials", label: "Materyaller", icon: "material" },
  { kind: "textureRef", key: "textures", label: "Dokular (BRF bölümü)", icon: "texture" },
  { kind: "shader", key: "shaders", label: "Shader'lar", icon: "shader" },
  { kind: "skeleton", key: "skeletons", label: "İskeletler", icon: "skeleton" },
  { kind: "animation", key: "animations", label: "Animasyonlar", icon: "animation" },
  { kind: "body", key: "bodies", label: "Çarpışmalar", icon: "body" },
];

function iconForKind(kind: NodeKind): CatalogIcon {
  switch (kind) {
    case "module":
      return "module";
    case "brf":
      return "brf";
    case "mesh":
      return "mesh";
    case "material":
      return "material";
    case "textureRef":
      return "texture";
    case "textureFile":
      return "textureFile";
    case "shader":
      return "shader";
    case "skeleton":
      return "skeleton";
    case "animation":
      return "animation";
    case "body":
      return "body";
    case "record":
      return "record";
    case "audioFile":
      return "audio";
  }
}

function haystack(n: AssetNode): string {
  const rec = n.extra.record;
  return [
    n.name,
    n.detail,
    n.scope,
    KIND_LABELS[n.kind],
    rec ? `${rec.table} ${rec.kind} ${rec.id} ${rec.file}` : "",
  ]
    .join(" ")
    .toLocaleLowerCase("tr");
}

function nodeMatches(n: AssetNode, tokens: string[], filter: AssetFilter): boolean {
  if (filter !== "all") {
    if (filter === "missing") {
      if (!((n.extra.missingCount ?? 0) > 0 || n.status === "missing")) return false;
    } else if (n.status !== filter) {
      return false;
    }
  }
  if (tokens.length > 0) {
    const h = haystack(n);
    for (const t of tokens) if (!h.includes(t)) return false;
  }
  return true;
}

function searchTokens(search: string): string[] {
  return search
    .trim()
    .toLocaleLowerCase("tr")
    .split(/\s+/)
    .filter(Boolean);
}

function leafBranch(n: AssetNode, keyPrefix = ""): Branch {
  return {
    key: `${keyPrefix}node:${n.id}`,
    label: n.name,
    sub: n.detail,
    icon: iconForKind(n.kind),
    nodeId: n.id,
    status: n.status,
    missing: (n.extra.missingCount ?? 0) > 0 || n.status === "missing",
    badge:
      n.kind === "brf" && n.extra.listedInModuleIni === false
        ? "module.ini dışı"
        : n.kind === "brf" && n.extra.listedInModuleIni === true
          ? "sıralı"
          : undefined,
    children: [],
  };
}

function anyBranchMatches(b: Branch, tokens: string[], filter: AssetFilter, graph: AssetGraph): boolean {
  if (b.nodeId) {
    const n = graph.nodeById.get(b.nodeId);
    if (n && nodeMatches(n, tokens, filter)) return true;
  }
  return b.children.some((c) => anyBranchMatches(c, tokens, filter, graph));
}

function filterBranches(
  branches: Branch[],
  tokens: string[],
  filter: AssetFilter,
  graph: AssetGraph,
): Branch[] {
  const active = tokens.length > 0 || filter !== "all";
  if (!active) return branches;
  // A BRF node that matches the search text itself shows its children that
  // pass the status filter (so searching a file name lists its objects).
  const out: Branch[] = [];
  for (const b of branches) {
    if (b.children.length > 0) {
      if (b.nodeId) {
        const n = graph.nodeById.get(b.nodeId);
        const selfMatch =
          !!n && tokens.length > 0 && tokens.every((t) => haystack(n).includes(t));
        const children = filterBranches(b.children, tokens, filter, graph);
        if (selfMatch) {
          // Node name matched: keep children that pass the status filter only.
          const statusOnly = b.children.filter((c) => anyBranchMatches(c, [], filter, graph));
          out.push({ ...b, children: statusOnly });
        } else if (children.length > 0) {
          out.push({ ...b, children });
        }
      } else {
        const children = filterBranches(b.children, tokens, filter, graph);
        if (children.length > 0) out.push({ ...b, children });
      }
      continue;
    }
    if (anyBranchMatches(b, tokens, filter, graph)) out.push(b);
  }
  return out;
}

export function buildCatalogRows(graph: AssetGraph, opts: CatalogOptions): CatalogRow[] {
  const tokens = searchTokens(opts.search);
  const filter = opts.filter;
  const active = tokens.length > 0 || filter !== "all";
  const autoExpand = active;
  const isOpen = (key: string, hasChildren: boolean): boolean =>
    hasChildren && (autoExpand || opts.expanded.has(key));

  const rows: CatalogRow[] = [];
  const pushBranch = (b: Branch, depth: number, forceOpen = false): void => {
    const hasChildren = b.children.length > 0;
    const open = hasChildren && (forceOpen || isOpen(b.key, hasChildren));
    rows.push({
      key: b.key,
      depth,
      kind: b.nodeId ? "node" : "group",
      label: b.label,
      sub: b.sub,
      icon: b.icon,
      nodeId: b.nodeId,
      status: b.status,
      missing: b.missing,
      expandable: hasChildren,
      expanded: open,
      count: b.count ?? (hasChildren ? b.children.length : undefined),
      badge: b.badge,
    });
    if (open) for (const c of b.children) pushBranch(c, depth + 1);
  };

  // Module row is always the first anchor (never hidden by filters).
  const moduleNode = graph.nodes.find((n) => n.kind === "module");
  if (moduleNode) {
    rows.push({
      key: `node:${moduleNode.id}`,
      depth: 0,
      kind: "node",
      label: moduleNode.name,
      sub: moduleNode.detail,
      icon: "module",
      nodeId: moduleNode.id,
      status: moduleNode.status,
      missing: moduleNode.status === "missing",
      expandable: false,
      expanded: false,
    });
  }

  // --- BRF section ----------------------------------------------------------
  const brfNodes = graph.nodes.filter((n) => n.kind === "brf");
  const order = new Map(graph.brfOrder.map((rel, i) => [rel, i]));
  brfNodes.sort((a, b) => (order.get(a.scope) ?? 1e9) - (order.get(b.scope) ?? 1e9) || a.scope.localeCompare(b.scope));
  const objectsByScope = new Map<string, AssetNode[]>();
  for (const n of graph.nodes) {
    if (!["mesh", "material", "textureRef", "shader", "skeleton", "animation", "body"].includes(n.kind)) continue;
    const list = objectsByScope.get(n.scope) ?? [];
    list.push(n);
    objectsByScope.set(n.scope, list);
  }
  const brfBranches: Branch[] = brfNodes.map((brf) => {
    const objs = objectsByScope.get(brf.scope) ?? [];
    const groups: Branch[] = [];
    for (const meta of OBJECT_GROUP_ORDER) {
      const list = objs.filter((o) => o.kind === meta.kind);
      if (list.length === 0) continue;
      groups.push({
        key: `grp:${brf.id}:${meta.key}`,
        label: meta.label,
        icon: meta.icon,
        children: list.map((o) => leafBranch(o)),
      });
    }
    return {
      ...leafBranch(brf),
      key: `node:${brf.id}`,
      children: groups,
    };
  });
  const brfSection: Branch = {
    key: "sec:brf",
    label: "BRF Dosyaları",
    icon: "folder",
    children: filterBranches(brfBranches, tokens, filter, graph),
  };
  if (brfSection.children.length > 0 || !active) {
    pushBranch(brfSection, 0);
  }

  // --- Texture / image files section ---------------------------------------
  const texNodes = graph.nodes.filter((n) => n.kind === "textureFile");
  const texByFolder = new Map<string, AssetNode[]>();
  for (const n of texNodes) {
    const folder = n.scope.includes("/") ? `${n.scope.split("/")[0]}/` : "(kök)";
    const list = texByFolder.get(folder) ?? [];
    list.push(n);
    texByFolder.set(folder, list);
  }
  const texFolderBranches: Branch[] = [...texByFolder.keys()].sort().map((folder) => ({
    key: `dir:tex:${folder}`,
    label: folder,
    icon: "folder",
    children: (texByFolder.get(folder) ?? [])
      .slice()
      .sort((a, b) => a.scope.localeCompare(b.scope))
      .map((n) => leafBranch(n)),
  }));
  const texSection: Branch = {
    key: "sec:tex",
    label: "Dokular & Görseller",
    icon: "folder",
    children: filterBranches(texFolderBranches, tokens, filter, graph),
  };
  if (texSection.children.length > 0 || (!active && texNodes.length > 0)) pushBranch(texSection, 0);

  // --- Audio files section --------------------------------------------------
  const audioNodes = graph.nodes.filter((n) => n.kind === "audioFile");
  const audioByFolder = new Map<string, AssetNode[]>();
  for (const n of audioNodes) {
    const folder = n.scope.includes("/") ? `${n.scope.split("/")[0]}/` : "(kök)";
    const list = audioByFolder.get(folder) ?? [];
    list.push(n);
    audioByFolder.set(folder, list);
  }
  const audioFolderBranches: Branch[] = [...audioByFolder.keys()].sort().map((folder) => ({
    key: `dir:audio:${folder}`,
    label: folder,
    icon: "folder",
    children: (audioByFolder.get(folder) ?? [])
      .slice()
      .sort((a, b) => a.scope.localeCompare(b.scope))
      .map((n) => leafBranch(n)),
  }));
  const audioSection: Branch = {
    key: "sec:audio",
    label: "Ses & Müzik",
    icon: "folder",
    children: filterBranches(audioFolderBranches, tokens, filter, graph),
  };
  if (audioSection.children.length > 0 || (!active && audioNodes.length > 0)) pushBranch(audioSection, 0);

  // --- Records section (asset-bearing or duplicate records) -----------------
  const recordNodes = graph.nodes.filter((n) => {
    if (n.kind !== "record") return false;
    const r = n.extra.record;
    return !!r && ((r.assetFields ?? []).length > 0 || (r.duplicateCount ?? 0) > 1 || (r.missingCount ?? 0) > 0);
  });
  const recByTable = new Map<string, AssetNode[]>();
  for (const n of recordNodes) {
    const table = n.extra.record?.table ?? "kayıtlar";
    const list = recByTable.get(table) ?? [];
    list.push(n);
    recByTable.set(table, list);
  }
  const recTableBranches: Branch[] = [...recByTable.keys()].sort().map((table) => ({
    key: `grp:rec:${table}`,
    label: table,
    icon: "record",
    children: (recByTable.get(table) ?? [])
      .slice()
      .sort((a, b) => a.name.localeCompare(b.name) || a.scope.localeCompare(b.scope))
      .map((n) => leafBranch(n)),
  }));
  const recSection: Branch = {
    key: "sec:records",
    label: "Kayıtlar",
    icon: "record",
    children: filterBranches(recTableBranches, tokens, filter, graph),
  };
  if (recSection.children.length > 0 || (!active && recordNodes.length > 0)) pushBranch(recSection, 0);

  return rows;
}

/** Expand/collapse helper for the component's expanded-set state. */
export function toggleExpanded(prev: ReadonlySet<string>, key: string): Set<string> {
  const next = new Set(prev);
  if (next.has(key)) next.delete(key);
  else next.add(key);
  return next;
}

/** Initial expanded sections (BRF list visible, children collapsed). */
export function defaultExpandedKeys(): Set<string> {
  return new Set(["sec:brf", "sec:tex", "sec:audio", "sec:records"]);
}
