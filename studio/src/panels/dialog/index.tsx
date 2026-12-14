// Dialog Graph panel: the open project's `uw graph --project` flow
// (`uw-flow/1`) as an interactive graph — menus, dialog states (when the
// project writes core `dialog` declarations), scripts, screens. Layout is
// BFS levels from the doc roots; unreachable nodes sit on their own level.
// Clicking a node shows its text, options, and jump targets in the side
// pane. Write side: a dialog node that resolves to a project `dialogs`
// record gets an editable `dialogue_text` (validated save through
// `table_save_record_fields`); Native-base nodes stay view-only.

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
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Info, MessageSquare, RefreshCw, Search } from "lucide-react";
import { api, inTauri, type FlowGraphDoc, type FlowGraphLine, type FlowGraphNode } from "../../api";
import { useStudio } from "../../store";

const KIND_LABELS: Record<string, string> = {
  dialog: "Diyalog",
  menu: "Menü",
  script: "Betik",
  screen: "Ekran",
  presentation: "Sunum",
  mission_template: "Görev",
  scene: "Sahne",
};

const KIND_ORDER = ["dialog", "menu", "script", "screen", "presentation", "mission_template", "scene"];

function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind;
}

function unquoteKitText(text: string): string {
  const t = text.trim();
  if (t.length < 2 || !t.startsWith('"') || !t.endsWith('"')) return t;
  // Single-pass decode: chained replaces would misread "\\n" (escaped
  // backslash + n) as backslash + newline.
  const inner = t.slice(1, -1);
  let out = "";
  for (let i = 0; i < inner.length; i += 1) {
    const c = inner[i];
    if (c === "\\" && i + 1 < inner.length) {
      const next = inner[i + 1] as string;
      out += next === "n" ? "\n" : next === "t" ? "\t" : next;
      i += 1;
    } else {
      out += c;
    }
  }
  return out;
}

/** First quoted literal of a source line, unquoted (escape-aware). */
function literalOfLine(sourceLine: string): string | null {
  const open = sourceLine.indexOf('"');
  if (open < 0) return null;
  let i = open + 1;
  while (i < sourceLine.length) {
    const c = sourceLine[i];
    if (c === "\\") i += 2;
    else if (c === '"') return unquoteKitText(sourceLine.slice(open, i + 1));
    else i += 1;
  }
  return null;
}

/** Graph line origin (`file:line`) -> parts, or null when not a file origin. */
function parseOrigin(origin: string | undefined): { file: string; line: number } | null {
  if (!origin) return null;
  const m = /^(.+):(\d+)$/.exec(origin.trim());
  if (!m) return null;
  return { file: m[1] as string, line: Number.parseInt(m[2] as string, 10) };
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

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

type GraphNodeData = {
  title: string;
  sub: string;
  kind: string;
  unreachable: boolean;
  dimmed: boolean;
};

type GraphNodeT = Node<GraphNodeData, "uwGraph">;

function GraphNode(props: NodeProps<GraphNodeT>) {
  const d = props.data;
  return (
    <div
      style={{
        width: 232,
        padding: "7px 10px",
        background: "var(--surface)",
        border: "1px solid var(--border)",
        borderLeft: `3px solid ${kindColor(d.kind)}`,
        borderRadius: 4,
        opacity: d.dimmed ? 0.35 : 1,
        boxShadow: props.selected ? "0 0 0 1px var(--accent)" : undefined,
      }}
    >
      <Handle type="target" position={Position.Left} style={{ opacity: 0 }} />
      <div style={{ display: "flex", alignItems: "baseline", gap: 6 }}>
        <span style={{ fontSize: 9.5, color: kindColor(d.kind), fontWeight: 600, flexShrink: 0 }}>
          {kindLabel(d.kind).toUpperCase()}
        </span>
        <span
          className="mono"
          title={d.title}
          style={{
            fontSize: 11.5,
            color: "var(--text-strong)",
            fontWeight: 500,
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {d.title}
        </span>
        {d.unreachable ? (
          <span style={{ fontSize: 9.5, color: "var(--warning)", flexShrink: 0 }}>erişilemez</span>
        ) : null}
      </div>
      {d.sub ? (
        <div
          title={d.sub}
          style={{
            fontSize: 11,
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
      <Handle type="source" position={Position.Right} style={{ opacity: 0 }} />
    </div>
  );
}

const nodeTypes = { uwGraph: GraphNode } satisfies NodeTypes;

/** BFS levels from the doc roots over directed edges; unvisited nodes get
 *  one extra level at the bottom. Within a level, doc order is kept. */
function layoutLevels(doc: FlowGraphDoc, visible: Set<string>): Map<string, { x: number; y: number }> {
  const adjacency = new Map<string, string[]>();
  for (const e of doc.edges) {
    if (!visible.has(e.from) || !visible.has(e.to)) continue;
    const list = adjacency.get(e.from) ?? [];
    list.push(e.to);
    adjacency.set(e.from, list);
  }
  const level = new Map<string, number>();
  const queue: string[] = [];
  for (const root of doc.roots) {
    if (visible.has(root.id) && !level.has(root.id)) {
      level.set(root.id, 0);
      queue.push(root.id);
    }
  }
  let maxLevel = 0;
  for (let head = 0; head < queue.length; head++) {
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
  for (const node of doc.nodes) {
    if (!visible.has(node.id)) continue;
    const lv = level.get(node.id);
    if (lv === undefined) {
      unvisited.push(node);
      continue;
    }
    const list = byLevel.get(lv) ?? [];
    list.push(node);
    byLevel.set(lv, list);
  }
  const positions = new Map<string, { x: number; y: number }>();
  for (const [lv, nodes] of byLevel) {
    nodes.forEach((node, i) => {
      positions.set(node.id, { x: i * 258, y: lv * 116 });
    });
  }
  // Unreachable nodes get a wrapped grid block below the reachable levels
  // (one giant row would fitView into an unreadable strip).
  const startLevel = level.size > 0 ? maxLevel + 2 : 0;
  const cols = 8;
  unvisited.forEach((node, i) => {
    positions.set(node.id, {
      x: (i % cols) * 258,
      y: (startLevel + Math.floor(i / cols)) * 116,
    });
  });
  return positions;
}

function CenterNote({ icon, title, body }: { icon: "info" | "error"; title: string; body?: string }) {
  const Icon = icon === "error" ? AlertTriangle : Info;
  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        padding: 16,
        textAlign: "center",
      }}
    >
      <Icon size={20} color={icon === "error" ? "var(--error)" : "var(--muted)"} />
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 440 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text", lineHeight: 1.5 }}>
          {body}
        </span>
      ) : null}
    </div>
  );
}

function DialogInner(_props: IDockviewPanelProps) {
  const { workspace, pushConsole } = useStudio();
  const rf = useReactFlow();
  const [doc, setDoc] = useState<FlowGraphDoc | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [kindFilter, setKindFilter] = useState<string>("all");
  const [showEdges, setShowEdges] = useState(true);
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [xyNodes, setXyNodes] = useState<GraphNodeT[]>([]);
  // Write side: editing one talk/reply line's source text (graph dialog
  // nodes are states; their lines carry file:line origins). One editor at
  // a time, keyed by line id + origin.
  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [lineDraft, setLineDraft] = useState("");
  const [lineInitial, setLineInitial] = useState("");
  const [lineSaving, setLineSaving] = useState(false);
  const [linePrefilling, setLinePrefilling] = useState(false);
  const [lineError, setLineError] = useState<string | null>(null);
  const runRef = useRef(0);
  // Editor-session token: prefill reads and save completions from an
  // obsolete editor (switched line/workspace, cancelled) must not touch
  // the active panel state. Bumped on every editor lifecycle change.
  const editSeqRef = useRef(0);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;

  // Workspace-owned state resets with the workspace — including pending
  // loads (runRef bump covers the workspace-becomes-null case, where
  // `load` early-returns and could never invalidate itself).
  useEffect(() => {
    runRef.current += 1;
    editSeqRef.current += 1;
    setDoc(null);
    setSelectedId(null);
    setEditingKey(null);
    setLineDraft("");
    setLineInitial("");
    setLineSaving(false);
    setLinePrefilling(false);
    setLineError(null);
    setError(null);
    setLoading(false);
  }, [workspace]);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    try {
      const result = await api.graphFlowJson(workspace);
      if (stale()) return;
      if (!result || result.format !== "uw-flow/1" || !Array.isArray(result.nodes)) {
        throw new Error("Graf belgesi tanınmadı (uw-flow/1 bekleniyor).");
      }
      setDoc(result);
      setError(null);
      setSelectedId(null);
      setEditingKey(null);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
  }, [load]);

  const kindCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const node of doc?.nodes ?? []) {
      counts.set(node.kind, (counts.get(node.kind) ?? 0) + 1);
    }
    return counts;
  }, [doc]);

  const presentKinds = useMemo(() => {
    const kinds = [...kindCounts.keys()];
    const ordered = KIND_ORDER.filter((k) => kinds.includes(k));
    const rest = kinds.filter((k) => !KIND_ORDER.includes(k)).sort();
    return [...ordered, ...rest];
  }, [kindCounts]);

  const visibleIds = useMemo(() => {
    const set = new Set<string>();
    for (const node of doc?.nodes ?? []) {
      if (kindFilter === "all" || node.kind === kindFilter) set.add(node.id);
    }
    return set;
  }, [doc, kindFilter]);

  const unreachableSet = useMemo(() => new Set(doc?.unreachable ?? []), [doc]);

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

  // Rebuild xyflow nodes on doc/filter/selection changes, preserving any
  // user-dragged positions by id.
  useEffect(() => {
    if (!doc) {
      setXyNodes([]);
      return;
    }
    const positions = layoutLevels(doc, visibleIds);
    const previous = new Map(xyNodes.map((n) => [n.id, n.position]));
    const neighbors = selectedId ? (neighborsOf.get(selectedId) ?? new Set<string>()) : null;
    const nodes: GraphNodeT[] = doc.nodes
      .filter((node) => visibleIds.has(node.id))
      .map((node) => {
        const dimmed =
          neighbors !== null && node.id !== selectedId && !neighbors.has(node.id);
        return {
          id: node.id,
          type: "uwGraph",
          position: previous.get(node.id) ?? positions.get(node.id) ?? { x: 0, y: 0 },
          selected: node.id === selectedId,
          data: {
            title: node.id,
            sub: (node.text ?? node.options?.[0]?.text ?? "").trim(),
            kind: node.kind,
            unreachable: unreachableSet.has(node.id),
            dimmed,
          },
        };
      });
    setXyNodes(nodes);
    // xyNodes intentionally read for positions only; selection/doc/filter drive rebuilds.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, visibleIds, selectedId, neighborsOf, unreachableSet]);

  const xyEdges: Edge[] = useMemo(() => {
    if (!doc || !showEdges) return [];
    const out: Edge[] = [];
    doc.edges.forEach((e, i) => {
      if (!visibleIds.has(e.from) || !visibleIds.has(e.to)) return;
      const touches = selectedId === null || e.from === selectedId || e.to === selectedId;
      out.push({
        id: `${e.from}->${e.to}#${i}`,
        source: e.from,
        target: e.to,
        style: touches
          ? { stroke: selectedId ? "var(--accent)" : "var(--border-strong)", strokeWidth: selectedId ? 1.6 : 1 }
          : { stroke: "var(--border-strong)", opacity: 0.25 },
      });
    });
    return out;
  }, [doc, visibleIds, showEdges, selectedId]);

  const onNodesChange = useCallback((changes: NodeChange<GraphNodeT>[]) => {
    setXyNodes((nds) => applyNodeChanges(changes, nds));
  }, []);

  const selectedNode: FlowGraphNode | null =
    doc?.nodes.find((n) => n.id === selectedId) ?? null;
  const rootWhy = selectedNode
    ? doc?.roots.find((r) => r.id === selectedNode.id)?.why
    : undefined;

  // --- talk/reply line write side -----------------------------------------
  const absOf = (file: string): string => {
    if (!workspace) return file;
    const norm = file.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    return /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
  };

  const startEditLine = async (line: FlowGraphLine) => {
    const origin = parseOrigin(line.origin);
    if (!origin || !workspace || lineSaving) return;
    const seq = ++editSeqRef.current;
    const stale = () => editSeqRef.current !== seq;
    const key = `${line.id}@${line.origin}`;
    setEditingKey(key);
    setLineError(null);
    setLineInitial(line.text ?? "");
    setLineDraft(line.text ?? "");
    setLinePrefilling(true);
    try {
      const content = await api.readTextFile(absOf(origin.file));
      if (stale()) return;
      const sourceLine = content.split("\n")[origin.line - 1] ?? "";
      const literal = literalOfLine(sourceLine);
      if (literal !== null) {
        setLineDraft(literal);
        setLineInitial(literal);
      }
    } catch {
      // Prefill falls back to the graph text; saving still validates the line.
    } finally {
      if (!stale()) setLinePrefilling(false);
    }
  };

  const saveEditLine = async (line: FlowGraphLine) => {
    const origin = parseOrigin(line.origin);
    if (!origin || !workspace || lineSaving || linePrefilling) return;
    const seq = editSeqRef.current;
    const stale = () => editSeqRef.current !== seq || workspaceRef.current !== workspace;
    setLineSaving(true);
    setLineError(null);
    try {
      // The write itself is workspace-scoped in the backend and completes
      // even if the user switched away mid-save; only panel effects are
      // guarded (a stale `load()` here would clobber the new workspace).
      await api.talkLineSave(workspace, origin.file, origin.line, lineDraft, line.from, line.to, line.player);
      if (stale()) return;
      pushConsole(`✔ Konuşma satırı kaydedildi: ${origin.file}:${origin.line}`);
      setEditingKey(null);
      await load();
    } catch (e: unknown) {
      if (stale()) return;
      const message = e instanceof Error ? e.message : String(e);
      setLineError(message);
      pushConsole(`✖ Konuşma satırı kaydedilemedi: ${message}`);
    } finally {
      if (!stale()) setLineSaving(false);
    }
  };

  const cancelEditLine = () => {
    editSeqRef.current += 1;
    setEditingKey(null);
    setLinePrefilling(false);
    setLineError(null);
  };

  const focusNode = (id: string) => {
    setSelectedId(id);
    if (!visibleIds.has(id)) setKindFilter("all");
    // Filtre yeni değiştiyse düğümün girebilmesi için kısa bir nefes ver;
    // rAF tek karede fitView boşuna gidiyordu (doğrulanmamış bulgu sınıfı).
    window.setTimeout(() => {
      rf.fitView({ nodes: [{ id }], duration: 350, padding: 0.35 }).catch(() => undefined);
    }, 80);
  };

  const runSearch = () => {
    if (!doc) return;
    const needle = query.trim().toLowerCase();
    if (!needle) return;
    const hit = doc.nodes.find(
      (n) =>
        visibleIds.has(n.id) &&
        (n.id.toLowerCase().includes(needle) || (n.text ?? "").toLowerCase().includes(needle)),
    );
    if (hit) {
      focusNode(hit.id);
    } else {
      pushConsole(`Grafta bulunamadı: ${query.trim()}`);
    }
  };

  const dialogCount = kindCounts.get("dialog") ?? 0;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      {/* Header */}
      <div
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
        }}
      >
        <MessageSquare size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Diyalog Grafı</span>
        {doc ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {doc.nodes.length} düğüm · {doc.edges.length} kenar
            {dialogCount > 0 ? ` · ${dialogCount} diyalog` : ""}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Projeden grafı yeniden çiz (uw graph --project)"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void load()}
        >
          <RefreshCw size={13} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda diyalog grafı çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Graf, açık UW projesinden uw graph --project ile çizilir (menüler, diyalog durumları, betikler)."
        />
      ) : loading && !doc ? (
        <CenterNote icon="info" title="Graf çiziliyor…" body="uw graph projeyi indirip akışı çıkarıyor; büyük projede sürebilir." />
      ) : error && !doc ? (
        <CenterNote icon="error" title="Graf çizilemedi." body={error} />
      ) : !doc ? (
        <CenterNote icon="info" title="Henüz çizilmedi." />
      ) : (
        <>
          {error ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              Yenileme başarısız, önceki graf gösteriliyor: {error}
            </div>
          ) : null}
          {/* Toolbar: search + kind filter + edges toggle */}
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "8px 12px",
              borderBottom: "1px solid var(--border)",
              flexWrap: "wrap",
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                padding: "0 8px",
                height: 27,
                width: 240,
              }}
            >
              <Search size={13} color="var(--muted)" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") runSearch();
                }}
                placeholder="Düğüm ara (id ya da metin)"
                style={{
                  flex: 1,
                  minWidth: 0,
                  background: "transparent",
                  border: "none",
                  outline: "none",
                  color: "var(--text)",
                  fontSize: 12.5,
                  fontFamily: "inherit",
                }}
              />
            </div>
            {[
              { key: "all", label: `Tümü (${doc.nodes.length})` },
              ...presentKinds.map((k) => ({
                key: k,
                label: `${kindLabel(k)} (${kindCounts.get(k) ?? 0})`,
              })),
            ].map((chip) => {
              const active = kindFilter === chip.key;
              return (
                <button
                  key={chip.key}
                  type="button"
                  aria-pressed={active}
                  style={{
                    ...btnBase,
                    height: 24,
                    fontSize: 11.5,
                    color: active ? "var(--text-strong)" : "var(--text)",
                    fontWeight: active ? 600 : 500,
                  }}
                  onMouseEnter={(e) => btnHover(e, false, true)}
                  onMouseLeave={(e) => btnHover(e, false, false)}
                  onClick={() => setKindFilter(chip.key)}
                >
                  {chip.label}
                </button>
              );
            })}
            <span style={{ flex: 1 }} />
            <button
              type="button"
              aria-pressed={showEdges}
              title="Kenarları göster/gizle (yoğun grafikte okunaklılık için)"
              style={{
                ...btnBase,
                height: 24,
                fontSize: 11.5,
                color: showEdges ? "var(--text-strong)" : "var(--text)",
                fontWeight: showEdges ? 600 : 500,
              }}
              onMouseEnter={(e) => btnHover(e, false, true)}
              onMouseLeave={(e) => btnHover(e, false, false)}
              onClick={() => setShowEdges((v) => !v)}
            >
              Kenarlar
            </button>
          </div>

          {dialogCount === 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--muted)",
                fontSize: 11.5,
                lineHeight: 1.5,
              }}
            >
              Bu projede çekirdek <span className="mono">dialog</span> düğümü yok — graf menü/betik
              akışını gösteriyor. Diyalog durumları, projede <span className="mono">dialog</span>{" "}
              bildirimi olduğunda düğüm olarak oluşur. Bu görünüm salt okumadır; düzenleme dosya /
              Tablo Editörü üzerindendir.
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            <div style={{ flex: 1, minWidth: 0, position: "relative" }}>
              <ReactFlow
                nodes={xyNodes}
                edges={xyEdges}
                onNodesChange={onNodesChange}
                onlyRenderVisibleElements
                onNodeClick={(_e, node) => setSelectedId(node.id)}
                onPaneClick={() => setSelectedId(null)}
                nodeTypes={nodeTypes}
                fitView
                proOptions={{ hideAttribution: true }}
                style={{ background: "var(--bg)" }}
              >
                <Controls showInteractive={false} />
              </ReactFlow>
            </div>

            {/* Detail pane */}
            <div
              style={{
                width: 300,
                flexShrink: 0,
                borderLeft: "1px solid var(--border)",
                overflowY: "auto",
                padding: "10px 12px",
              }}
            >
              {!selectedNode ? (
                <div style={{ color: "var(--muted)", fontSize: 12, lineHeight: 1.55 }}>
                  Bir düğüme tıklayın: metni, seçenekleri ve atlama hedefleri burada görünür.
                  Hedef adına tıklamak grafı oraya taşır.
                </div>
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
                    <span
                      style={{
                        fontSize: 10,
                        fontWeight: 600,
                        color: kindColor(selectedNode.kind),
                      }}
                    >
                      {kindLabel(selectedNode.kind).toUpperCase()}
                    </span>
                    <span
                      className="mono"
                      style={{
                        color: "var(--text-strong)",
                        fontSize: 12.5,
                        fontWeight: 600,
                        wordBreak: "break-word",
                      }}
                    >
                      {selectedNode.id}
                    </span>
                  </div>
                  {unreachableSet.has(selectedNode.id) ? (
                    <div style={{ color: "var(--warning)", fontSize: 12, marginTop: 4 }}>
                      Bu düğüme köklerden ulaşılamıyor.
                    </div>
                  ) : null}
                  {rootWhy ? (
                    <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 4 }}>{rootWhy}</div>
                  ) : null}
                  {selectedNode.source ? (
                    <div className="mono" style={{ color: "var(--faint)", fontSize: 11, marginTop: 4 }}>
                      {selectedNode.source}
                    </div>
                  ) : null}
                  {selectedNode.stub ? (
                    <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 4 }}>
                      Taslak düğüm (hedef yalnızca adı var).
                    </div>
                  ) : null}
                  {selectedNode.kind === "dialog" && (selectedNode.lines?.length ?? 0) > 0 ? (
                    <div style={{ marginTop: 12 }}>
                      <div style={{ color: "var(--text-strong)", fontSize: 12, fontWeight: 500 }}>
                        Konuşma satırları
                      </div>
                      {(selectedNode.lines ?? []).map((line) => {
                        const origin = parseOrigin(line.origin);
                        const key = `${line.id}@${line.origin ?? ""}`;
                        const editing = editingKey === key;
                        const canEdit = origin !== null && doc?.core === true;
                        return (
                          <div key={key} style={{ padding: "6px 0 0" }}>
                            <div style={{ display: "flex", gap: 6, alignItems: "baseline" }}>
                              <span
                                style={{
                                  color: line.player ? "var(--success)" : "var(--accent)",
                                  fontSize: 10.5,
                                  fontWeight: 600,
                                }}
                              >
                                {line.player ? "OYUNCU" : "NPC"}
                              </span>
                              <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5 }}>
                                -&gt; {line.to}
                              </span>
                              {line.conditional ? (
                                <span style={{ color: "var(--warning)", fontSize: 10.5 }}>koşullu</span>
                              ) : null}
                              <span style={{ flex: 1 }} />
                              {canEdit && !editing ? (
                                <button
                                  type="button"
                                  disabled={lineSaving}
                                  title="Bu satırın kaynağını düzenle"
                                  style={{
                                    ...btnBase,
                                    height: 22,
                                    fontSize: 11,
                                    padding: "0 7px",
                                    opacity: lineSaving ? 0.55 : 1,
                                    cursor: lineSaving ? "default" : "pointer",
                                  }}
                                  onMouseEnter={(e) => btnHover(e, lineSaving, true)}
                                  onMouseLeave={(e) => btnHover(e, lineSaving, false)}
                                  onClick={() => void startEditLine(line)}
                                >
                                  Düzenle
                                </button>
                              ) : null}
                            </div>
                            {editing ? (
                              <div style={{ marginTop: 4 }}>
                                <textarea
                                  value={lineDraft}
                                  onChange={(e) => setLineDraft(e.target.value)}
                                  disabled={lineSaving || linePrefilling}
                                  rows={3}
                                  spellCheck={false}
                                  style={{
                                    width: "100%",
                                    boxSizing: "border-box",
                                    background: "var(--input-bg)",
                                    border: "1px solid var(--input-border)",
                                    borderRadius: 4,
                                    color: "var(--text)",
                                    fontSize: 12.5,
                                    fontFamily: "inherit",
                                    lineHeight: 1.5,
                                    padding: "6px 8px",
                                    resize: "vertical",
                                  }}
                                />
                                <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 6 }}>
                                  <button
                                    type="button"
                                    disabled={!workspace || lineSaving || linePrefilling || lineDraft === lineInitial}
                                    title={lineDraft === lineInitial ? "Değişiklik yok" : "Satır metnini kaynağa yaz (doğrulamalı)"}
                                    style={{
                                      ...btnBase,
                                      height: 24,
                                      fontSize: 11.5,
                                      opacity: !workspace || lineSaving || linePrefilling || lineDraft === lineInitial ? 0.55 : 1,
                                      cursor: !workspace || lineSaving || linePrefilling || lineDraft === lineInitial ? "default" : "pointer",
                                    }}
                                    onMouseEnter={(e) => btnHover(e, !workspace || lineSaving || linePrefilling || lineDraft === lineInitial, true)}
                                    onMouseLeave={(e) => btnHover(e, !workspace || lineSaving || linePrefilling || lineDraft === lineInitial, false)}
                                    onClick={() => void saveEditLine(line)}
                                  >
                                    {lineSaving ? "Kaydediliyor…" : "Kaydet"}
                                  </button>
                                  <button
                                    type="button"
                                    disabled={lineSaving}
                                    style={{ ...btnBase, height: 24, fontSize: 11.5, opacity: lineSaving ? 0.55 : 1 }}
                                    onMouseEnter={(e) => btnHover(e, lineSaving, true)}
                                    onMouseLeave={(e) => btnHover(e, lineSaving, false)}
                                    onClick={cancelEditLine}
                                  >
                                    Vazgeç
                                  </button>
                                </div>
                                {lineError ? (
                                  <div style={{ color: "var(--error)", fontSize: 12, marginTop: 6, userSelect: "text", whiteSpace: "pre-wrap" }}>
                                    {lineError}
                                  </div>
                                ) : null}
                              </div>
                            ) : (
                              <div style={{ color: "var(--text)", fontSize: 12.5, lineHeight: 1.45, userSelect: "text", whiteSpace: "pre-wrap" }}>
                                {line.text}
                              </div>
                            )}
                            {line.origin ? (
                              <div className="mono" style={{ color: "var(--faint)", fontSize: 10.5, marginTop: 2 }}>
                                {line.origin}
                              </div>
                            ) : null}
                          </div>
                        );
                      })}
                    </div>
                  ) : null}
                  {selectedNode.text?.trim() ? (
                    <div
                      style={{
                        color: "var(--text)",
                        fontSize: 12.5,
                        lineHeight: 1.55,
                        marginTop: 8,
                        userSelect: "text",
                        whiteSpace: "pre-wrap",
                      }}
                    >
                      {selectedNode.text}
                    </div>
                  ) : null}
                  {selectedNode.detail_tr?.trim() ? (
                    <div
                      style={{
                        color: "var(--muted)",
                        fontSize: 12,
                        lineHeight: 1.55,
                        marginTop: 8,
                        userSelect: "text",
                      }}
                    >
                      {selectedNode.detail_tr}
                    </div>
                  ) : null}

                  {(selectedNode.options?.length ?? 0) > 0 ? (
                    <div style={{ marginTop: 12 }}>
                      <div style={{ color: "var(--text-strong)", fontSize: 12, fontWeight: 500 }}>
                        Seçenekler
                      </div>
                      {(selectedNode.options ?? []).map((opt) => (
                        <div key={`${opt.index}-${opt.id}`} style={{ padding: "6px 0 0" }}>
                          <div style={{ display: "flex", gap: 6, alignItems: "baseline" }}>
                            <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5 }}>
                              #{opt.index}
                            </span>
                            {opt.conditional ? (
                              <span style={{ color: "var(--warning)", fontSize: 10.5 }}>koşullu</span>
                            ) : null}
                          </div>
                          <div style={{ color: "var(--text)", fontSize: 12.5, lineHeight: 1.45 }}>
                            {opt.text || opt.id}
                          </div>
                          {opt.goes_to.length > 0 ? (
                            <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 3 }}>
                              {opt.goes_to.map((g, i) => (
                                <button
                                  key={`${g.to}-${i}`}
                                  type="button"
                                  className="mono"
                                  title={`${g.op} → ${g.to}`}
                                  style={{
                                    ...btnBase,
                                    height: 22,
                                    fontSize: 11,
                                    padding: "0 7px",
                                    color: "var(--link)",
                                  }}
                                  onMouseEnter={(e) => btnHover(e, false, true)}
                                  onMouseLeave={(e) => btnHover(e, false, false)}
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

                  {(selectedNode.on_enter_goes_to?.length ?? 0) > 0 ? (
                    <div style={{ marginTop: 12 }}>
                      <div style={{ color: "var(--text-strong)", fontSize: 12, fontWeight: 500 }}>
                        Açılışta atlar
                      </div>
                      <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 4 }}>
                        {(selectedNode.on_enter_goes_to ?? []).map((g, i) => (
                          <button
                            key={`${g.to}-${i}`}
                            type="button"
                            className="mono"
                            title={`${g.op} → ${g.to}`}
                            style={{
                              ...btnBase,
                              height: 22,
                              fontSize: 11,
                              padding: "0 7px",
                              color: "var(--link)",
                            }}
                            onMouseEnter={(e) => btnHover(e, false, true)}
                            onMouseLeave={(e) => btnHover(e, false, false)}
                            onClick={() => focusNode(g.to)}
                          >
                            {g.to}
                          </button>
                        ))}
                      </div>
                    </div>
                  ) : null}
                </>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}

export default function DialogPanel(props: IDockviewPanelProps) {
  return (
    <ReactFlowProvider>
      <DialogInner {...props} />
    </ReactFlowProvider>
  );
}
