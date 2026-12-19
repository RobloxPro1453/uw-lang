// Story Atelier - Flow tab (Akiş). One xyflow canvas for the project graph
// (`uw graph --project --json`) and the decompiled mod graph (`flow_from_mod`).
// Carries the old Flow parity set: cluster overview (60+ nodes), open/collapse
// cluster, focus on neighbours (1/2 hops), Turkish-case search, fitView,
// dashed condition edges, dragged-position memory and Decompile jump.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import {
  Controls,
  Handle,
  Position,
  ReactFlow,
  ReactFlowProvider,
  applyNodeChanges,
  useReactFlow,
  type Edge,
  type Node,
  type NodeChange,
  type NodeProps,
  type NodeTypes,
} from "@xyflow/react";
import { Crosshair, FileCode2, Layers, Loader2, Maximize2, Search, Workflow, X } from "lucide-react";
import { api, type FlowGraphDoc, type FlowGraphNode } from "../../api";
import { useStudio } from "../../store";
import {
  clip,
  includesTr,
  nativeStripMenuId,
  stripMno,
  type NativeStateMeta,
  type StoryIndex,
} from "./story";

const LARGE_GRAPH = 60;

const KIND_LABELS: Record<string, string> = {
  dialog: "Diyalog",
  menu: "Menü",
  script: "Betik",
  screen: "Ekran",
  presentation: "Sunum",
  mission_template: "Görev",
  scene: "Sahne",
  stub: "Taslak",
};

export function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind;
}

function kindColor(kind: string): string {
  switch (kind) {
    case "dialog":
      return "var(--accent)";
    case "menu":
      return "var(--success)";
    case "script":
      return "var(--link)";
    default:
      return "var(--border-strong)";
  }
}

function humanizeId(id: string): string {
  const bare = id.replace(/^(dialog:|menu_|mnu_|mno_)/, "").trim();
  if (!bare) return id;
  const spaced = bare.replace(/[_-]+/g, " ").trim();
  return spaced.charAt(0).toLocaleUpperCase("tr-TR") + spaced.slice(1);
}

/** Cluster key: dialogs by state prefix, menus together, other nodes by their
 *  id prefix. Deterministic so clusters stay put between refreshes. */
function clusterKeyOf(node: FlowGraphNode): string {
  const id = node.id;
  if (node.kind === "dialog") {
    const st = id.replace(/^dialog:/, "");
    return `dialog:${st.split("_")[0] || st}`;
  }
  if (node.kind === "menu") {
    if (id.startsWith("menu_")) return "menu:native";
    return "menu:uw";
  }
  const parts = id.split("_");
  return `${node.kind}:${parts.slice(0, 2).join("_") || node.kind}`;
}

function clusterLabel(key: string): string {
  const [kind, rest] = key.split(":");
  if (kind === "dialog") return `Diyalog · ${rest}…`;
  if (kind === "menu" && rest === "native") return "Menüler · Native";
  if (kind === "menu" && rest === "uw") return "Menüler · UW";
  return `${kindLabel(kind ?? "")} · ${humanizeId(rest ?? key)}`;
}

type NodeBadges = {
  native: boolean;
  uw: boolean;
  edited: boolean;
  hidden: boolean;
  conditional: boolean;
};

export type StoryNodeInfo = {
  state?: string;
  menuKey?: string;
  projectMenu?: string;
  nativeMenu?: string;
  badges: NodeBadges;
  source?: string;
  diagnosticCount: number;
};

/** Maps a flow node to the Story Atelier selection/badges using the project index. */
export function storyNodeInfo(
  node: FlowGraphNode,
  index: StoryIndex | null,
  nativeStates: Set<string>,
  nativeMenuNames: Set<string>,
  diagnostics: Array<{ file: string; line: number }>,
): StoryNodeInfo {
  const badges: NodeBadges = { native: false, uw: false, edited: false, hidden: false, conditional: false };
  let state: string | undefined;
  let menuKey: string | undefined;
  let projectMenu: string | undefined;
  let nativeMenu: string | undefined;
  const src = node.source && node.source !== "core" ? node.source : undefined;

  if (node.kind === "dialog") {
    state = node.id.replace(/^dialog:/, "");
    const uwLines = index?.dialogs.filter((l) => l.state === state) ?? [];
    const ovs = index?.overrideDialogs.filter((o) => o.state === state) ?? [];
    badges.native = nativeStates.has(state);
    badges.uw = uwLines.length > 0;
    badges.edited = ovs.length > 0;
    badges.hidden = ovs.some((o) => o.disable);
    badges.conditional = uwLines.some((l) => !!l.when) || (node.lines ?? []).some((l) => l.conditional);
  } else if (node.kind === "menu") {
    if (node.id.startsWith("menu_")) {
      nativeMenu = node.id.slice(6);
      menuKey = `native:${nativeMenu}`;
      badges.native = nativeMenuNames.has(nativeMenu);
      const edited =
        (index?.overrideMenus.some((o) => o.menu === nativeMenu) ?? false) ||
        (index?.overrideMenuOptions.some((o) => o.menu === nativeMenu) ?? false) ||
        (index?.extends.some((e) => e.menu === nativeMenu) ?? false) ||
        (index?.menuEnterHooks.some((h) => h.menu === nativeMenu) ?? false);
      badges.edited = edited;
      badges.hidden = index?.overrideMenus.some((o) => o.menu === nativeMenu && o.disable) ?? false;
    } else {
      const name = node.id.replace(/^mnu_/, "");
      const proj = index?.menus.find(
        (m) => node.id === `mnu_${m.name}` || node.id.endsWith(`_${m.name}`) || m.name === name,
      );
      if (proj) {
        projectMenu = proj.name;
        menuKey = `project:${proj.name}`;
        badges.uw = true;
        badges.edited = Boolean(proj.background_mesh) || proj.options.some((o) => o.when !== null);
      } else {
        projectMenu = name;
        menuKey = `project:${name}`;
        badges.uw = true;
      }
    }
    badges.conditional =
      (node.options ?? []).some((o) => o.conditional) ||
      (index?.overrideMenuOptions.some((o) => o.menu === nativeMenu && o.when !== null) ?? false);
  } else {
    badges.uw = !node.stub;
  }
  const diagnosticCount = src
    ? diagnostics.filter((d) => d.file.replace(/\\/g, "/").endsWith(src.split(":")[0] ?? src)).length
    : 0;
  return { state, menuKey, projectMenu, nativeMenu, badges, source: src, diagnosticCount };
}

type StoryNodeData = {
  title: string;
  sub: string;
  kind: string;
  badges: NodeBadges;
  unreachable: boolean;
  dimmed: boolean;
  matched: boolean;
  stub: boolean;
  nativeOnly: boolean;
};

type StoryFlowNodeT = Node<StoryNodeData, "storyNode">;
type ClusterCardData = {
  clusterKey: string;
  title: string;
  count: number;
  kinds: string[];
  samples: string[];
  dimmed: boolean;
  matched: boolean;
  expandedHint: boolean;
};
type ClusterFlowNodeT = Node<ClusterCardData, "storyCluster">;
type DisplayNode = StoryFlowNodeT | ClusterFlowNodeT;

function StoryNodeCard(props: NodeProps<StoryFlowNodeT>) {
  const d = props.data;
  const b = d.badges;
  return (
    <div
      style={{
        width: 238,
        padding: "7px 10px",
        background: "var(--surface)",
        border: `1px solid ${d.matched ? "var(--accent)" : "var(--border-strong)"}`,
        borderLeft: `3px solid ${kindColor(d.kind)}`,
        borderRadius: 2,
        opacity: d.dimmed ? 0.28 : 1,
        boxShadow: props.selected ? "0 0 0 1px var(--accent)" : undefined,
      }}
    >
      <Handle type="target" position={Position.Left} style={{ opacity: 0 }} />
      <div style={{ display: "flex", alignItems: "baseline", gap: 6 }}>
        <span style={{ fontSize: "var(--fs-xs)", color: kindColor(d.kind), fontWeight: 600, flexShrink: 0 }}>
          {kindLabel(d.kind).toUpperCase()}
        </span>
        <span
          className="mono"
          title={d.title}
          style={{
            fontSize: "var(--fs-sm)",
            color: "var(--text-strong)",
            fontWeight: 500,
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            flex: 1,
          }}
        >
          {d.title}
        </span>
      </div>
      {d.sub ? (
        <div
          title={d.sub}
          style={{
            fontSize: "var(--fs-sm)",
            color: "var(--muted)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            marginTop: 2,
          }}
        >
          {d.sub}
        </div>
      ) : null}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 4 }}>
        {b.native ? <span style={badge("var(--muted)")}>Native</span> : null}
        {b.uw ? <span style={badge("var(--link)")}>UW</span> : null}
        {b.edited ? <span style={badge("var(--warning)")}>Ezildi/Değişti</span> : null}
        {b.hidden ? <span style={badge("var(--error)")}>Gizli</span> : null}
        {b.conditional ? <span style={badge("var(--warning)")}>Koşullu</span> : null}
        {d.unreachable ? <span style={badge("var(--error)")}>Ulaşılamaz</span> : null}
        {d.stub ? <span style={badge("var(--faint)")}>Taslak</span> : null}
        {d.nativeOnly ? <span style={badge("var(--muted)")}>Native diyalog</span> : null}
      </div>
      <Handle type="source" position={Position.Right} style={{ opacity: 0 }} />
    </div>
  );
}

function badge(color: string): CSSProperties {
  return {
    fontSize: "var(--fs-xs)",
    color,
    border: `1px solid ${color}`,
    borderRadius: 2,
    padding: "0 4px",
    lineHeight: "14px",
    whiteSpace: "nowrap",
  };
}

function ClusterCard(props: NodeProps<ClusterFlowNodeT>) {
  const d = props.data;
  return (
    <div
      style={{
        width: 248,
        minHeight: 112,
        padding: "9px 11px",
        background: "var(--surface)",
        border: `1px solid ${d.expandedHint ? "var(--accent)" : "var(--border-strong)"}`,
        borderRadius: 2,
        opacity: d.dimmed ? 0.35 : 1,
        boxShadow: props.selected ? "0 0 0 1px var(--accent)" : undefined,
        cursor: "pointer",
      }}
    >
      <Handle type="target" position={Position.Left} style={{ opacity: 0 }} />
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <Layers size={13} color="var(--accent)" />
        <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>{d.title}</span>
        <span className="uw-pill" style={{ marginLeft: "auto" }}>{d.count}</span>
      </div>
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 3 }}>
        {d.kinds.map(kindLabel).join(" · ")}
      </div>
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 5, lineHeight: 1.45 }}>
        {d.samples.map((s) => clip(s, 34)).join(", ")}
      </div>
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--link)", marginTop: 6 }}>
        {d.expandedHint ? "▸ Kümeyi daralt / karta dön" : "▸ Kümeyi aç"}
      </div>
      <Handle type="source" position={Position.Right} style={{ opacity: 0 }} />
    </div>
  );
}

const nodeTypes = { storyNode: StoryNodeCard, storyCluster: ClusterCard } satisfies NodeTypes;

function layoutLevels(
  doc: FlowGraphDoc,
  visible: Set<string>,
  extraNodes: FlowGraphNode[],
): Map<string, { x: number; y: number }> {
  const nodes = [...doc.nodes, ...extraNodes];
  const adjacency = new Map<string, string[]>();
  for (const e of doc.edges) {
    if (!visible.has(e.from) || !visible.has(e.to)) continue;
    const list = adjacency.get(e.from) ?? [];
    list.push(e.to);
    adjacency.set(e.from, list);
  }
  const level = new Map<string, number>();
  const queue: string[] = [];
  for (const root of doc.roots ?? []) {
    if (visible.has(root.id) && !level.has(root.id)) {
      level.set(root.id, 0);
      queue.push(root.id);
    }
  }
  let maxLevel = 0;
  for (let head = 0; head < queue.length; head += 1) {
    const id = queue[head] as string;
    const lv = level.get(id) ?? 0;
    for (const to of adjacency.get(id) ?? []) {
      if (!level.has(to)) {
        level.set(to, lv + 1);
        maxLevel = Math.max(maxLevel, lv + 1);
        queue.push(to);
      }
    }
  }
  const byLevel = new Map<number, FlowGraphNode[]>();
  const unvisited: FlowGraphNode[] = [];
  for (const node of nodes) {
    if (!visible.has(node.id)) continue;
    const lv = level.get(node.id);
    if (lv === undefined) unvisited.push(node);
    else {
      const list = byLevel.get(lv) ?? [];
      list.push(node);
      byLevel.set(lv, list);
    }
  }
  const positions = new Map<string, { x: number; y: number }>();
  for (const [lv, levelNodes] of byLevel) {
    levelNodes.forEach((node, i) => {
      positions.set(node.id, { x: i * 264, y: lv * 132 });
    });
  }
  const startLevel = level.size > 0 ? maxLevel + 2 : 0;
  const cols = 8;
  unvisited.forEach((node, i) => {
    positions.set(node.id, {
      x: (i % cols) * 264,
      y: (startLevel + Math.floor(i / cols)) * 132,
    });
  });
  return positions;
}

export interface StoryFlowProps {
  doc: FlowGraphDoc | null;
  loading: boolean;
  error: string | null;
  mode: "project" | "decompile";
  index: StoryIndex | null;
  nativeStates: NativeStateMeta[];
  nativeMenuNames: Set<string>;
  onOpenDialog: (state: string) => void;
  onOpenMenu: (menuKey: string) => void;
  onRefresh: () => void;
}

function StoryFlowInner(props: StoryFlowProps) {
  const { doc, loading, error, mode, index, nativeStates, nativeMenuNames, onOpenDialog, onOpenMenu, onRefresh } = props;
  const { openEditor, openDecompileBlock, mod, diagnostics, pushConsole, workspace } = useStudio();
  const rf = useReactFlow();
  const [kindFilter, setKindFilter] = useState<string>("all");
  const [showEdges, setShowEdges] = useState(true);
  const [showNativeDialogs, setShowNativeDialogs] = useState(false);
  const [onlyUnreachable, setOnlyUnreachable] = useState(false);
  const [onlyChanged, setOnlyChanged] = useState(false);
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [focusOn, setFocusOn] = useState(false);
  const [focusDepth, setFocusDepth] = useState<1 | 2>(1);
  const [viewMode, setViewMode] = useState<"clusters" | "all">("all");
  const [openCluster, setOpenCluster] = useState<string | null>(null);
  const [xyNodes, setXyNodes] = useState<DisplayNode[]>([]);
  const [posVersion, setPosVersion] = useState(0);
  const positionsRef = useRef<Map<string, { x: number; y: number }>>(new Map());
  const searchRef = useRef<HTMLInputElement | null>(null);

  const nativeStatesSet = useMemo(() => new Set(nativeStates.map((s) => s.state)), [nativeStates]);

  useEffect(() => {
    setSelectedId(null);
    setKindFilter("all");
    setOpenCluster(null);
    setQuery("");
    positionsRef.current = new Map();
    const large = (doc?.nodes.length ?? 0) > LARGE_GRAPH;
    setViewMode(large ? "clusters" : "all");
    setFocusOn(false);
  }, [doc, mode]);

  const nodeInfo = useCallback(
    (node: FlowGraphNode): StoryNodeInfo =>
      storyNodeInfo(node, index, nativeStatesSet, nativeMenuNames, diagnostics),
    [index, nativeStatesSet, nativeMenuNames, diagnostics],
  );

  // Native dialog states are added as light nodes on demand (never bulk-loaded).
  const extraNodes: FlowGraphNode[] = useMemo(() => {
    if (!showNativeDialogs || mode !== "project") return [];
    const existing = new Set((doc?.nodes ?? []).map((n) => n.id));
    return nativeStates
      .filter((s) => !existing.has(`dialog:${s.state}`))
      .map((s) => ({
        id: `dialog:${s.state}`,
        kind: "dialog",
        index: -1,
        text: "",
        source: "",
        stub: false,
      }));
  }, [showNativeDialogs, mode, doc, nativeStates]);

  const allNodes = useMemo(() => [...(doc?.nodes ?? []), ...extraNodes], [doc, extraNodes]);

  const kindCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const n of allNodes) counts.set(n.kind, (counts.get(n.kind) ?? 0) + 1);
    return counts;
  }, [allNodes]);

  const presentKinds = useMemo(() => [...kindCounts.keys()].sort(), [kindCounts]);

  const unreachableSet = useMemo(() => new Set(doc?.unreachable ?? []), [doc]);

  const visibleIds = useMemo(() => {
    const set = new Set<string>();
    for (const node of allNodes) {
      if (kindFilter !== "all" && node.kind !== kindFilter) continue;
      if (onlyUnreachable && !unreachableSet.has(node.id)) continue;
      const info = nodeInfo(node);
      if (onlyChanged && !(info.badges.edited || info.badges.uw)) continue;
      set.add(node.id);
    }
    return set;
  }, [allNodes, kindFilter, onlyUnreachable, onlyChanged, unreachableSet, nodeInfo]);

  const neighborsOf = useMemo(() => {
    const map = new Map<string, Set<string>>();
    for (const e of doc?.edges ?? []) {
      if (!map.has(e.from)) map.set(e.from, new Set());
      if (!map.has(e.to)) map.set(e.to, new Set());
      map.get(e.from)?.add(e.to);
      map.get(e.to)?.add(e.from);
    }
    return map;
  }, [doc]);

  const focusSet = useMemo(() => {
    if (!focusOn || !selectedId) return null;
    const reached = new Set<string>([selectedId]);
    let frontier = [selectedId];
    for (let d = 0; d < focusDepth; d += 1) {
      const next: string[] = [];
      for (const id of frontier) {
        for (const nb of neighborsOf.get(id) ?? []) {
          if (!reached.has(nb)) {
            reached.add(nb);
            next.push(nb);
          }
        }
      }
      frontier = next;
    }
    return reached;
  }, [focusOn, selectedId, focusDepth, neighborsOf]);

  const needle = query.trim();

  const clusterGroups = useMemo(() => {
    const map = new Map<string, FlowGraphNode[]>();
    for (const node of allNodes) {
      if (!visibleIds.has(node.id)) continue;
      const key = clusterKeyOf(node);
      const list = map.get(key) ?? [];
      list.push(node);
      map.set(key, list);
    }
    return [...map.entries()].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0]));
  }, [allNodes, visibleIds]);

  const buildingNodes = viewMode === "clusters" && openCluster === null && (doc?.nodes.length ?? 0) > LARGE_GRAPH;

  // Rebuild xyflow nodes on doc/filter/selection changes, preserving dragged positions.
  useEffect(() => {
    if (!doc) {
      setXyNodes([]);
      return;
    }
    if (buildingNodes) {
      const cols = 4;
      const nodes: ClusterFlowNodeT[] = clusterGroups.map(([key, members], i) => ({
        id: `cluster:${key}`,
        type: "storyCluster",
        position: positionsRef.current.get(`cluster:${key}`) ?? {
          x: (i % cols) * 286,
          y: Math.floor(i / cols) * 158,
        },
        selected: false,
        data: {
          clusterKey: key,
          title: clusterLabel(key),
          count: members.length,
          kinds: [...new Set(members.map((m) => m.kind))],
          samples: members.slice(0, 4).map((m) => m.id.replace(/^dialog:/, "")),
          dimmed: false,
          matched: !!needle && members.some((m) => includesTr(m.id, needle) || includesTr(m.text ?? "", needle)),
          expandedHint: false,
        },
      }));
      setXyNodes(nodes);
      return;
    }
    const clusterSet = openCluster !== null ? new Set(clusterGroups.find(([k]) => k === openCluster)?.[1].map((n) => n.id) ?? []) : null;
    const ids = clusterSet ? new Set([...visibleIds].filter((id) => clusterSet.has(id))) : visibleIds;
    const layout = layoutLevels(doc, ids, extraNodes);
    const neighbors = selectedId ? (neighborsOf.get(selectedId) ?? new Set<string>()) : null;
    const nodes: StoryFlowNodeT[] = allNodes
      .filter((node) => ids.has(node.id))
      .map((node) => {
        const info = nodeInfo(node);
        const isExtra = !(doc.nodes ?? []).some((n) => n.id === node.id);
        const sub =
          node.kind === "dialog"
            ? `${index?.dialogs.filter((l) => l.state === info.state).length ?? 0} UW · ${nativeStates.find((s) => s.state === info.state)?.line_count ?? 0} Native`
            : node.kind === "menu"
              ? `${node.text ? clip(node.text, 44) : ""}${node.options && node.options.length ? ` · ${node.options.length} seçenek` : ""}`
              : node.text
                ? clip(node.text, 48)
                : isExtra
                  ? "içerik istek üzerine yüklenecek"
                  : "";
        const dimmed =
          (neighbors !== null && node.id !== selectedId && !neighbors.has(node.id)) ||
          (focusSet !== null && !focusSet.has(node.id));
        const matched = !!needle && (includesTr(node.id, needle) || includesTr(node.text ?? "", needle) || includesTr(sub, needle));
        const posKey = node.id;
        return {
          id: node.id,
          type: "storyNode" as const,
          position:
            positionsRef.current.get(posKey) ??
            layout.get(node.id) ?? { x: 0, y: 0 },
          selected: node.id === selectedId,
          data: {
            title: node.id.replace(/^dialog:/, ""),
            sub,
            kind: node.kind,
            badges: info.badges,
            unreachable: unreachableSet.has(node.id),
            dimmed,
            matched,
            stub: !!node.stub,
            nativeOnly: isExtra,
          },
        };
      });
    // Cluster header card stays on top when a cluster is open.
    if (openCluster !== null) {
      const members = clusterGroups.find(([k]) => k === openCluster)?.[1] ?? [];
      nodes.unshift({
        id: `cluster-head:${openCluster}`,
        type: "storyNode" as unknown as "storyNode",
        position: positionsRef.current.get(`cluster-head:${openCluster}`) ?? { x: 0, y: -150 },
        selected: false,
        data: {
          title: clusterLabel(openCluster),
          sub: `${members.length} düğüm — karta dönmek için tıklayın (çift tık)`,
          kind: "stub",
          badges: { native: false, uw: false, edited: false, hidden: false, conditional: false },
          unreachable: false,
          dimmed: false,
          matched: false,
          stub: false,
          nativeOnly: false,
        },
      });
    }
    setXyNodes(nodes);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, visibleIds, selectedId, neighborsOf, unreachableSet, needle, buildingNodes, clusterGroups, openCluster, extraNodes, nodeInfo, focusSet, nativeStates, index, posVersion]);

  const xyEdges: Edge[] = useMemo(() => {
    if (!doc || !showEdges) return [];
    const dense = doc.edges.length > 150;
    if (dense && selectedId === null) return [];
    if (openCluster !== null) return [];
    const out: Edge[] = [];
    doc.edges.forEach((e, i) => {
      if (!visibleIds.has(e.from) || !visibleIds.has(e.to)) return;
      const touches = selectedId === null || e.from === selectedId || e.to === selectedId;
      if (dense && !touches) return;
      const viaCond = !!e.via_condition;
      out.push({
        id: `${e.from}->${e.to}#${i}`,
        source: e.from,
        target: e.to,
        label: touches && (dense || doc.edges.length <= 90) ? e.op : undefined,
        labelStyle: { fill: "var(--muted)", fontSize: "var(--fs-xs)" },
        labelBgStyle: { fill: "var(--bg)", fillOpacity: 0.85 },
        style: {
          stroke: touches ? (selectedId ? "var(--accent)" : "var(--border-strong)") : "var(--border-strong)",
          strokeWidth: touches && selectedId ? 1.7 : 1,
          strokeDasharray: viaCond ? "5 4" : undefined,
          opacity: touches ? 1 : 0.18,
        },
      });
    });
    return out;
  }, [doc, visibleIds, showEdges, selectedId, openCluster]);

  const onNodesChange = useCallback((changes: NodeChange<DisplayNode>[]) => {
    setXyNodes((nds) => applyNodeChanges(changes, nds));
    for (const ch of changes) {
      if (ch.type === "position" && ch.position) {
        positionsRef.current.set(ch.id, ch.position);
      }
    }
  }, []);

  const selectedNode: FlowGraphNode | null = useMemo(() => {
    if (!selectedId) return null;
    if (selectedId.startsWith("cluster-head:")) return null;
    return allNodes.find((n) => n.id === selectedId) ?? null;
  }, [allNodes, selectedId]);

  const selectedInfo = useMemo(
    () => (selectedNode ? nodeInfo(selectedNode) : null),
    [selectedNode, nodeInfo],
  );

  const focusNode = useCallback(
    (id: string) => {
      setSelectedId(id);
      setOpenCluster(null);
      if (viewMode === "clusters") setViewMode("all");
      if (kindFilter !== "all") setKindFilter("all");
      window.setTimeout(() => {
        rf.fitView({ nodes: [{ id }], duration: 320, padding: 0.4 }).catch(() => undefined);
      }, 90);
    },
    [rf, kindFilter, viewMode],
  );

  const runSearch = useCallback(
    (text: string) => {
      const n = text.trim();
      if (!n) return;
      const hit = allNodes.find((node) => visibleIds.has(node.id) && (includesTr(node.id, n) || includesTr(node.text ?? "", n)));
      if (hit) focusNode(hit.id);
      else pushConsole(`Akışta bulunamadı: ${n}`);
    },
    [allNodes, visibleIds, focusNode, pushConsole],
  );

  const onNodeDoubleClick = useCallback(
    (_e: MouseEvent, node: DisplayNode) => {
      if (node.id.startsWith("cluster:")) {
        const key = (node.data as ClusterCardData).clusterKey;
        setOpenCluster(key);
        setViewMode("all");
        window.setTimeout(() => rf.fitView({ duration: 320, padding: 0.25 }).catch(() => undefined), 80);
        return;
      }
      if (node.id.startsWith("cluster-head:")) {
        setOpenCluster(null);
        setViewMode("clusters");
        window.setTimeout(() => rf.fitView({ duration: 320, padding: 0.25 }).catch(() => undefined), 80);
        return;
      }
      const real = allNodes.find((n) => n.id === node.id);
      if (!real) return;
      const info = nodeInfo(real);
      if (mode === "decompile" && mod) {
        openDecompileBlock(real.id);
        return;
      }
      if (info.state) {
        onOpenDialog(info.state);
        return;
      }
      if (info.menuKey) {
        onOpenMenu(info.menuKey);
        return;
      }
      if (info.source) {
        const parsed = /^(.+):(\d+)$/.exec(info.source);
        if (parsed && workspace) {
          const raw = (parsed[1] as string).replace(/\\/g, "/");
          const abs = /^[A-Za-z]:\//.test(raw) || raw.startsWith("/") ? raw : `${workspace.replace(/\\/g, "/").replace(/\/+$/, "")}/${raw}`;
          openEditor(abs.replace(/\//g, "\\"), Number.parseInt(parsed[2] as string, 10));
        } else {
          openEditor(info.source);
        }
      }
    },
    [allNodes, nodeInfo, mode, mod, openDecompileBlock, openEditor, onOpenDialog, onOpenMenu, workspace, rf],
  );

  // Panel-scoped shortcuts (ignored while typing in an input/textarea).
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement | null;
      const typing = !!target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
      if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "f") {
        if (typing) return;
        ev.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (typing) return;
      if (ev.key === "Escape") {
        if (focusOn) setFocusOn(false);
        else if (openCluster) {
          setOpenCluster(null);
          setViewMode("clusters");
        }
        return;
      }
      if ((ev.ctrlKey || ev.metaKey) && ev.key === "0") {
        ev.preventDefault();
        rf.fitView({ duration: 320, padding: 0.2 }).catch(() => undefined);
        return;
      }
      if (!ev.ctrlKey && !ev.metaKey && !ev.altKey && (ev.key === "1" || ev.key === "2")) {
        if (selectedId) {
          ev.preventDefault();
          setFocusOn(true);
          setFocusDepth(ev.key === "1" ? 1 : 2);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [focusOn, openCluster, selectedId, rf]);

  const selectedSource = selectedInfo?.source;
  const selectedDiag = selectedInfo?.diagnosticCount ?? 0;

  if (loading && !doc) {
    return (
      <div style={{ display: "flex", alignItems: "center", gap: 8, padding: 16, color: "var(--muted)" }}>
        <Loader2 size={14} className="spin" /> Akış grafiği yükleniyor…
      </div>
    );
  }
  if (error && !doc) {
    return (
      <div style={{ padding: 16, color: "var(--error)", fontSize: "var(--fs-md)" }}>
        Akış grafiği okunamadı: {error}
        <div style={{ marginTop: 8 }}>
          <button type="button" className="uw-btn" onClick={onRefresh}>Yenile</button>
        </div>
      </div>
    );
  }
  if (!doc) {
    return (
      <div style={{ padding: 16, color: "var(--muted)", fontSize: "var(--fs-md)" }}>
        {mode === "decompile"
          ? "Decompile grafiği için önce bir mod derlemesi yükleyin (Decompile paneli) veya Proje moduna geçin."
          : "Akış grafiği yok. Bir UW projesi açıp Yenile'ye basın."}
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0 }}>
      <div className="uw-toolbar" style={{ flexWrap: "wrap", gap: 6 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 4, flex: "1 1 180px", minWidth: 160 }}>
          <Search size={13} color="var(--muted)" />
          <input
            ref={searchRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") runSearch(query);
              if (e.key === "Escape") setQuery("");
              e.stopPropagation();
            }}
            placeholder="Düğüm ara (Ctrl+F)…"
            aria-label="Akışta düğüm ara"
            style={inputStyle}
          />
          {query ? (
            <button type="button" className="uw-btn-ghost" style={iconBtn} aria-label="Aramayı temizle" onClick={() => setQuery("")}>
              <X size={12} />
            </button>
          ) : null}
        </div>
        <select
          value={kindFilter}
          onChange={(e) => setKindFilter(e.target.value)}
          aria-label="Düğüm türü"
          style={selectStyle}
        >
          <option value="all">Tüm türler ({allNodes.length})</option>
          {presentKinds.map((k) => (
            <option key={k} value={k}>{kindLabel(k)} ({kindCounts.get(k) ?? 0})</option>
          ))}
        </select>
        {mode === "project" ? (
          <label style={checkStyle} title="Native diyalog durumlarını istek üzerine düğüm olarak ekle">
            <input type="checkbox" checked={showNativeDialogs} onChange={(e) => setShowNativeDialogs(e.target.checked)} />
            Native diyaloglar
          </label>
        ) : null}
        <label style={checkStyle}>
          <input type="checkbox" checked={onlyUnreachable} onChange={(e) => setOnlyUnreachable(e.target.checked)} />
          Yalnız ulaşılamayan
        </label>
        <label style={checkStyle}>
          <input type="checkbox" checked={onlyChanged} onChange={(e) => setOnlyChanged(e.target.checked)} />
          Değişenler
        </label>
        <button type="button" className="uw-btn" aria-pressed={viewMode === "clusters"} onClick={() => { setViewMode(viewMode === "clusters" ? "all" : "clusters"); setOpenCluster(null); window.setTimeout(() => rf.fitView({ duration: 300, padding: 0.2 }).catch(() => undefined), 60); }}>
          <Layers size={13} /> {viewMode === "clusters" ? "Genel bakış (kümeler)" : "Tüm düğümler"}
        </button>
        <button type="button" className="uw-btn" aria-pressed={showEdges} onClick={() => setShowEdges((v) => !v)}>
          Kenarlar
        </button>
        <button type="button" className="uw-btn" aria-pressed={focusOn} disabled={!selectedId} title="Seçili düğümün komşularına odaklan (1/2 adım)" onClick={() => setFocusOn((v) => !v)}>
          <Crosshair size={13} /> Odak {focusOn ? `${focusDepth}` : ""}
        </button>
        <span style={{ display: "inline-flex", gap: 2 }}>
          <button type="button" className="uw-btn" aria-pressed={focusOn && focusDepth === 1} disabled={!selectedId} onClick={() => { setFocusOn(true); setFocusDepth(1); }}>1</button>
          <button type="button" className="uw-btn" aria-pressed={focusOn && focusDepth === 2} disabled={!selectedId} onClick={() => { setFocusOn(true); setFocusDepth(2); }}>2</button>
        </span>
        <button type="button" className="uw-btn" onClick={() => rf.fitView({ duration: 320, padding: 0.2 }).catch(() => undefined)} title="Sığdır (Ctrl+0)">
          <Maximize2 size={13} /> Sığdır
        </button>
        {openCluster && viewMode === "all" ? (
          <button type="button" className="uw-btn" onClick={() => { setOpenCluster(null); setViewMode("clusters"); }}>
            <Layers size={13} /> Kümeye dön
          </button>
        ) : null}
        <span style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)", display: "inline-flex", alignItems: "center", gap: 8 }}>
          <span>── sonuç</span>
          <span>┄┄ koşul</span>
          <span>{allNodes.length} düğüm · {doc.edges.length} kenar</span>
        </span>
      </div>
      <div style={{ display: "flex", flex: 1, minHeight: 0 }}>
        <div style={{ flex: 1, minWidth: 0, position: "relative", background: "var(--bg)" }}>
          {buildingNodes ? (
            <div className="uw-scroll" style={{ position: "absolute", inset: 0, padding: 14 }}>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", gap: 12 }}>
                {clusterGroups.map(([key, members]) => (
                  <button
                    key={key}
                    type="button"
                    onClick={() => {
                      setOpenCluster(key);
                      setViewMode("all");
                      window.setTimeout(() => rf.fitView({ duration: 320, padding: 0.25 }).catch(() => undefined), 90);
                    }}
                    style={{
                      textAlign: "left",
                      padding: "10px 12px",
                      background: "var(--surface)",
                      border: `1px solid ${needle && members.some((m) => includesTr(m.id, needle) || includesTr(m.text ?? "", needle)) ? "var(--accent)" : "var(--border-strong)"}`,
                      borderRadius: 2,
                      color: "var(--text)",
                      cursor: "pointer",
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <Layers size={13} color="var(--accent)" />
                      <strong style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)" }}>{clusterLabel(key)}</strong>
                      <span className="uw-pill" style={{ marginLeft: "auto" }}>{members.length}</span>
                    </div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 4 }}>
                      {[...new Set(members.map((m) => m.kind))].map(kindLabel).join(" · ")}
                    </div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 5, lineHeight: 1.45 }}>
                      {members.slice(0, 4).map((m) => clip(m.id.replace(/^dialog:/, ""), 34)).join(", ")}
                    </div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--link)", marginTop: 6 }}>▸ Kümeyi aç</div>
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <ReactFlow
              nodes={xyNodes}
              edges={xyEdges}
              nodeTypes={nodeTypes}
              onNodesChange={onNodesChange}
              onNodeClick={(_e, node) => {
                if (node.id.startsWith("cluster-head:")) return;
                if (node.id.startsWith("cluster:")) return;
                setSelectedId(node.id);
              }}
              onNodeDoubleClick={onNodeDoubleClick}
              onPaneClick={() => { /* keep selection for inspector stability */ }}
              onMoveEnd={() => setPosVersion((v) => v)}
              fitView
              onlyRenderVisibleElements
              proOptions={{ hideAttribution: true }}
              minZoom={0.08}
              maxZoom={2}
              style={{ width: "100%", height: "100%" }}
            >
              <Controls showInteractive={false} style={{ background: "var(--surface)", border: "1px solid var(--border)", boxShadow: "none" }} />
            </ReactFlow>
          )}
          {loading ? (
            <div style={{ position: "absolute", right: 10, top: 8, fontSize: "var(--fs-sm)", color: "var(--muted)", display: "flex", gap: 5, alignItems: "center" }}>
              <Loader2 size={12} className="spin" /> Yenileniyor…
            </div>
          ) : null}
        </div>
        <div
          style={{
            width: 310,
            flexShrink: 0,
            borderLeft: "1px solid var(--border)",
            background: "var(--surface)",
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
          }}
        >
          <div style={{ padding: "8px 10px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)", display: "flex", alignItems: "center", gap: 6 }}>
            <Workflow size={13} color="var(--accent)" /> Seçili düğüm
          </div>
          <div className="uw-scroll" style={{ flex: 1, padding: 10, fontSize: "var(--fs-md)", color: "var(--text)", lineHeight: 1.5 }}>
            {!selectedNode || !selectedInfo ? (
              <div style={{ color: "var(--muted)" }}>Bir düğüme tıklayın. Çift tık: Diyalog/Menü sekmesinde aç (Decompile modunda Decompile bloğu).</div>
            ) : (
              <>
                <div className="mono" style={{ color: "var(--text-strong)", fontSize: "var(--fs-md)", wordBreak: "break-all" }}>{selectedNode.id}</div>
                <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 2 }}>
                  {kindLabel(selectedNode.kind)}{selectedNode.stub ? " · taslak" : ""}
                  {selectedInfo.state ? ` · diyalog durumu` : ""}
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 6 }}>
                  {selectedInfo.badges.native ? <span style={badge("var(--muted)")}>Native</span> : null}
                  {selectedInfo.badges.uw ? <span style={badge("var(--link)")}>UW</span> : null}
                  {selectedInfo.badges.edited ? <span style={badge("var(--warning)")}>Ezildi/Değişti</span> : null}
                  {selectedInfo.badges.hidden ? <span style={badge("var(--error)")}>Gizli</span> : null}
                  {selectedInfo.badges.conditional ? <span style={badge("var(--warning)")}>Koşullu</span> : null}
                  {unreachableSet.has(selectedNode.id) ? <span style={badge("var(--error)")}>Ulaşılamaz</span> : null}
                </div>
                {selectedNode.text?.trim() ? (
                  <div style={{ marginTop: 8, fontSize: "var(--fs-md)", whiteSpace: "pre-wrap", userSelect: "text" }}>{selectedNode.text}</div>
                ) : null}
                {selectedSource ? (
                  <div className="mono" style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    Kaynak: {selectedSource}{selectedDiag ? ` · ${selectedDiag} tanı` : ""}
                  </div>
                ) : null}
                {mode === "decompile" ? (
                  <div style={{ marginTop: 6 }}>
                    <button type="button" className="uw-btn" disabled={!mod} onClick={() => openDecompileBlock(selectedNode.id)}>
                      <FileCode2 size={13} /> Decompile bloğunda aç
                    </button>
                    {!mod ? <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 4 }}>Decompile bloğu için mod yükleyin.</div> : null}
                  </div>
                ) : (
                  <div style={{ display: "flex", flexDirection: "column", gap: 6, marginTop: 8 }}>
                    {selectedInfo.state ? (
                      <button type="button" className="uw-btn" onClick={() => onOpenDialog(selectedInfo.state as string)}>
                        Diyalog sekmesinde aç
                      </button>
                    ) : null}
                    {selectedInfo.menuKey ? (
                      <button type="button" className="uw-btn" onClick={() => onOpenMenu(selectedInfo.menuKey as string)}>
                        Menü sekmesinde aç
                      </button>
                    ) : null}
                    {selectedInfo.source && !/^(module_|friend:|[a-z]+:\d+$)/.test(selectedInfo.source) ? (
                      <button
                        type="button"
                        className="uw-btn"
                        onClick={() => {
                          const parsed = /^(.+):(\d+)$/.exec(selectedInfo.source as string);
                          if (parsed && workspace) {
                            const raw = (parsed[1] as string).replace(/\\/g, "/");
                            const abs = /^[A-Za-z]:\//.test(raw) || raw.startsWith("/") ? raw : `${workspace.replace(/\\/g, "/").replace(/\/+$/, "")}/${raw}`;
                            openEditor(abs.replace(/\//g, "\\"), Number.parseInt(parsed[2] as string, 10));
                          } else {
                            openEditor(selectedInfo.source as string);
                          }
                        }}
                      >
                        <FileCode2 size={13} /> Kaynağa aç
                      </button>
                    ) : null}
                  </div>
                )}
                {(selectedNode.options?.length ?? 0) > 0 ? (
                  <div style={{ marginTop: 10 }}>
                    <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>Seçenekler ({selectedNode.options?.length})</div>
                    {(selectedNode.options ?? []).map((opt) => (
                      <div key={`${opt.index}-${opt.id}`} style={{ paddingTop: 5 }}>
                        <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>#{opt.index} · {stripMno(opt.id)}{opt.conditional ? " · koşullu" : ""}</div>
                        <div style={{ fontSize: "var(--fs-md)" }}>{opt.text || opt.id}</div>
                        {opt.goes_to?.length ? (
                          <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 2 }}>
                            {opt.goes_to.map((g, i) => (
                              <button
                                key={`${g.to}-${i}`}
                                type="button"
                                className="mono"
                                style={{ fontSize: "var(--fs-xs)", padding: "1px 5px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--btn-secondary)", color: "var(--link)", cursor: "pointer" }}
                                onClick={() => focusNode(g.to)}
                              >
                                {g.to}
                              </button>
                            ))}
                          </div>
                        ) : null}
                      </div>
                    ))}
                  </div>
                ) : null}
                {(selectedNode.lines?.length ?? 0) > 0 ? (
                  <div style={{ marginTop: 10 }}>
                    <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>UW satırları ({selectedNode.lines?.length})</div>
                    {(selectedNode.lines ?? []).slice(0, 12).map((l) => (
                      <div key={l.id + l.index} style={{ paddingTop: 4, fontSize: "var(--fs-sm)" }}>
                        <span className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>{l.player ? "OYUNCU" : "NPC"} {l.from} → {l.to}</span>
                        <div>{clip(l.text, 80)}</div>
                      </div>
                    ))}
                  </div>
                ) : null}
                {selectedInfo.nativeMenu ? (
                  <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 8 }}>
                    Native menü adı: <span className="mono">{nativeStripMenuId(selectedNode.id)}</span>
                  </div>
                ) : null}
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

const inputStyle: CSSProperties = {
  flex: 1,
  minWidth: 0,
  height: 24,
  padding: "0 7px",
  border: "1px solid var(--border-strong)",
  borderRadius: 2,
  background: "var(--input-bg, var(--bg))",
  color: "var(--text)",
  fontSize: "var(--fs-md)",
  outline: "none",
};

const selectStyle: CSSProperties = {
  height: 24,
  padding: "0 6px",
  border: "1px solid var(--border-strong)",
  borderRadius: 2,
  background: "var(--surface)",
  color: "var(--text)",
  fontSize: "var(--fs-sm)",
};

const checkStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 4,
  fontSize: "var(--fs-sm)",
  color: "var(--text)",
  whiteSpace: "nowrap",
};

const iconBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 22,
  height: 22,
  border: "none",
  background: "transparent",
  color: "var(--muted)",
  cursor: "pointer",
};

export default function StoryFlow(props: StoryFlowProps) {
  return (
    <ReactFlowProvider>
      <StoryFlowInner {...props} />
    </ReactFlowProvider>
  );
}

// Exposed for the preview/tab helpers; keeps flow_from_mod usage in one place.
export async function loadFlowDoc(
  mode: "project" | "decompile",
  workspace: string | null,
  hasMod: boolean,
): Promise<FlowGraphDoc> {
  if (mode === "project") {
    if (!workspace) throw new Error("Proje klasörü açık değil.");
    return api.graphFlowJson(workspace);
  }
  if (hasMod) return (await api.flowFromMod()) as unknown as FlowGraphDoc;
  return (await api.flowDemo()) as unknown as FlowGraphDoc;
}
