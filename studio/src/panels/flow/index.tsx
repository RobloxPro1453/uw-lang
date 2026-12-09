// Flow — menü akışı grafiği (@xyflow/react v12).
// FlowData (uw-flow/1) -> "uwMenu" düğümleri + kenarları. Kenarlar savunmacı
// çözülür: hem [fromIdx, toIdx, ...] tuple'ları hem {from,to}/{source,target}
// nesneleri kabul edilir; indeksler düğüm index alanına (yoksa dizi konumuna)
// eşlenir, paralel kenarlar tekilleştirilir. Yerleşim BFS katmanlarıdır.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  applyNodeChanges,
  Controls,
  Handle,
  Position,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  type Edge,
  type Node,
  type NodeChange,
  type NodeProps,
  type NodeTypes,
} from "@xyflow/react";
import type { IDockviewPanelProps } from "dockview-react";
import { FileCode2, Loader2, Maximize2, Workflow, X } from "lucide-react";
import { api, type FlowData } from "../../api";
import { useStudio } from "../../store";

type FlowNodeData = FlowData["nodes"][number];
type MenuNodeData = { flowNode: FlowNodeData; bare: string };
type MenuFlowNode = Node<MenuNodeData, "uwMenu">;

const bareOf = (id: string) => id.replace(/^(menu_|mnu_)/, "");

function kindColor(kind: string): string {
  const k = kind.toLowerCase();
  if (k.includes("menu")) return "var(--accent)";
  if (k.includes("dialog") || k.includes("speech")) return "var(--syn-control)";
  if (k.includes("script")) return "var(--syn-fn)";
  if (k.includes("trigger")) return "var(--warning)";
  if (k.includes("present")) return "var(--syn-type)";
  if (k.includes("quest")) return "var(--syn-string)";
  return "var(--muted)";
}

/** Kenar ucu referansını (sayı / indeks metni / düğüm id'si / çıplak ad) düğüm id'sine çözer. */
function resolveRef(
  ref: unknown,
  nodes: FlowNodeData[],
  byIndex: Map<number, string>,
  byId: Set<string>,
  byBare: Map<string, string>,
): string | null {
  if (typeof ref === "number") {
    return byIndex.get(ref) ?? nodes[ref]?.id ?? null;
  }
  if (typeof ref === "string" && ref.length > 0) {
    if (byId.has(ref)) return ref;
    if (/^-?\d+$/.test(ref.trim())) {
      const n = Number(ref.trim());
      const hit = byIndex.get(n) ?? nodes[n]?.id;
      if (hit) return hit;
    }
    return byBare.get(bareOf(ref)) ?? null;
  }
  return null;
}

function edgeEnds(raw: unknown): [unknown, unknown] | null {
  if (Array.isArray(raw)) {
    return raw.length >= 2 ? [raw[0], raw[1]] : null;
  }
  if (raw && typeof raw === "object") {
    const r = raw as Record<string, unknown>;
    const from = r.from ?? r.source ?? r.from_index ?? r.fromIndex ?? r.start;
    const to = r.to ?? r.target ?? r.to_index ?? r.toIndex ?? r.end;
    return from !== undefined && to !== undefined ? [from, to] : null;
  }
  return null;
}

function buildGraph(data: FlowData): { nodes: MenuFlowNode[]; edges: Edge[] } {
  // Duplicate node ids would break xyflow (it keys nodes by id); keep the
  // first occurrence and drop later repeats defensively.
  const seenNodeIds = new Set<string>();
  const flowNodes = (Array.isArray(data.nodes) ? data.nodes : []).filter((n) => {
    if (!n || typeof n.id !== "string" || n.id.length === 0) return false;
    if (seenNodeIds.has(n.id)) return false;
    seenNodeIds.add(n.id);
    return true;
  });
  const byIndex = new Map<number, string>();
  const byId = new Set<string>();
  const byBare = new Map<string, string>();
  for (const n of flowNodes) {
    byId.add(n.id);
    if (typeof n.index === "number" && !byIndex.has(n.index)) byIndex.set(n.index, n.id);
    const b = bareOf(n.id);
    if (!byBare.has(b)) byBare.set(b, n.id);
  }

  // Kenarlar: çözümlenmiş (kaynak, hedef) çiftleri, paraleller tekilleştirilir.
  const seen = new Set<string>();
  const pairs: Array<[string, string]> = [];
  const rawEdges = Array.isArray(data.edges) ? data.edges : [];
  for (const raw of rawEdges) {
    const ends = edgeEnds(raw);
    if (!ends) continue;
    const from = resolveRef(ends[0], flowNodes, byIndex, byId, byBare);
    const to = resolveRef(ends[1], flowNodes, byIndex, byId, byBare);
    if (!from || !to) continue;
    const key = `${from}→${to}`;
    if (seen.has(key)) continue;
    seen.add(key);
    pairs.push([from, to]);
  }

  // BFS katmanları: indegree-0 düğümler kök (yoksa ilk düğüm).
  const adjacency = new Map<string, string[]>(flowNodes.map((n) => [n.id, []]));
  const indegree = new Map<string, number>(flowNodes.map((n) => [n.id, 0]));
  for (const [from, to] of pairs) {
    adjacency.get(from)?.push(to);
    indegree.set(to, (indegree.get(to) ?? 0) + 1);
  }
  const depth = new Map<string, number>();
  let roots = flowNodes.filter((n) => (indegree.get(n.id) ?? 0) === 0).map((n) => n.id);
  if (roots.length === 0 && flowNodes.length > 0) roots = [flowNodes[0].id];
  const queue: string[] = [];
  for (const r of roots) {
    if (!depth.has(r)) {
      depth.set(r, 0);
      queue.push(r);
    }
  }
  for (let head = 0; head < queue.length; head++) {
    const cur = queue[head];
    const d = depth.get(cur) ?? 0;
    for (const next of adjacency.get(cur) ?? []) {
      if (!depth.has(next)) {
        depth.set(next, d + 1);
        queue.push(next);
      }
    }
  }
  const maxDepth = depth.size > 0 ? Math.max(...depth.values()) : -1;
  const orphanDepth = maxDepth + 1;
  for (const n of flowNodes) if (!depth.has(n.id)) depth.set(n.id, orphanDepth);

  const perDepth = new Map<number, number>();
  const nodes: MenuFlowNode[] = flowNodes.map((n) => {
    const d = depth.get(n.id) ?? 0;
    const row = perDepth.get(d) ?? 0;
    perDepth.set(d, row + 1);
    return {
      id: n.id,
      type: "uwMenu",
      position: { x: d * 320, y: row * 200 },
      data: { flowNode: n, bare: bareOf(n.id) },
      selected: false,
    };
  });
  const edges: Edge[] = pairs.map(([from, to], i) => ({
    id: `e${i}-${from}->${to}`,
    source: from,
    target: to,
    animated: false,
    style: { stroke: "var(--muted)", strokeWidth: 1.2 },
  }));
  return { nodes, edges };
}

function MenuNodeCard({ data, selected }: NodeProps<MenuFlowNode>) {
  const node = data.flowNode;
  const options = node.options ?? [];
  const shown = options.slice(0, 6);
  const extra = options.length - shown.length;
  const stub = node.stub === true;
  const summary = node.summary_tr?.trim() || node.text?.trim();
  return (
    <div
      title={node.id}
      style={{
        width: 260,
        background: "var(--surface)",
        border: `1px ${stub ? "dashed" : "solid"} ${selected ? "var(--accent)" : "var(--border)"}`,
        borderRadius: 6,
        padding: "10px 12px",
        boxShadow: selected ? "0 0 0 1px var(--accent), 0 4px 16px var(--shadow)" : "0 2px 8px var(--shadow)",
        color: "var(--text)",
        cursor: "pointer",
      }}
    >
      <Handle
        type="target"
        position={Position.Left}
        style={{ background: "var(--accent)", border: "none", width: 8, height: 8 }}
      />
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span
          style={{
            width: 8,
            height: 8,
            borderRadius: "50%",
            background: kindColor(node.kind),
            flexShrink: 0,
          }}
        />
        <span
          style={{
            fontSize: 11,
            fontWeight: 600,
            textTransform: "uppercase",
            letterSpacing: "0.04em",
            color: "var(--muted)",
          }}
        >
          {node.kind}
        </span>
        {stub && (
          <span
            title="Bu düğüm için decompile verisi eksik"
            style={{
              marginLeft: "auto",
              fontSize: 10,
              lineHeight: "14px",
              padding: "0 5px",
              borderRadius: 2,
              border: "1px dashed var(--warning)",
              color: "var(--warning)",
              background: "var(--btn-secondary)",
              flexShrink: 0,
            }}
          >
            eksik
          </span>
        )}
      </div>
      <div
        style={{
          marginTop: 4,
          fontWeight: 600,
          fontSize: 13,
          color: "var(--text-strong)",
          wordBreak: "break-word",
        }}
      >
        {node.id}
      </div>
      <div style={{ marginTop: 6, display: "flex", flexDirection: "column", gap: 3 }}>
        {shown.map((opt, i) => {
          const to = opt.goes_to?.[0]?.to;
          return (
            <div key={`${opt.id}-${i}`} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}>
              <span
                className="mono"
                title={opt.text && opt.text !== opt.id ? `${opt.id} — ${opt.text}` : opt.id}
                style={{
                  flex: 1,
                  minWidth: 0,
                  whiteSpace: "nowrap",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  color: "var(--text)",
                }}
              >
                {opt.text?.trim() ? opt.text : opt.id}
              </span>
              {to && (
                <span className="mono" style={{ flexShrink: 0, fontSize: 11, color: "var(--muted)" }}>
                  → {bareOf(to)}
                </span>
              )}
            </div>
          );
        })}
        {extra > 0 && (
          <div style={{ fontSize: 11, color: "var(--muted)" }}>+{extra} seçenek daha</div>
        )}
        {options.length === 0 && summary && (
          <div
            title={summary}
            style={{
              fontSize: 12,
              color: "var(--muted)",
              display: "-webkit-box",
              WebkitLineClamp: 2,
              WebkitBoxOrient: "vertical",
              overflow: "hidden",
            }}
          >
            {summary}
          </div>
        )}
        {options.length === 0 && !summary && (
          <div style={{ fontSize: 11, color: "var(--faint)" }}>Seçenek yok</div>
        )}
      </div>
      <Handle
        type="source"
        position={Position.Right}
        style={{ background: "var(--accent)", border: "none", width: 8, height: 8 }}
      />
    </div>
  );
}

const nodeTypes: NodeTypes = { uwMenu: MenuNodeCard };

const chipStyle: React.CSSProperties = {
  fontSize: 11,
  lineHeight: "18px",
  padding: "0 6px",
  borderRadius: 2,
  background: "var(--btn-secondary)",
  border: "1px solid var(--border)",
  color: "var(--muted)",
  flexShrink: 0,
};

function FlowInner(props: IDockviewPanelProps) {
  const store = useStudio();
  const rf = useReactFlow();
  const params = (props.params ?? {}) as { demo?: unknown };
  const demo = params.demo === true;

  const [flowData, setFlowData] = useState<FlowData | null>(null);
  const [nodes, setNodes] = useState<MenuFlowNode[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const fitSigRef = useRef<string | null>(null);

  const hasMod = store.mod !== null;
  const workspace = store.workspace;
  const jobRunning = store.jobLabel !== null;

  const graph = useMemo(
    () => (flowData ? buildGraph(flowData) : { nodes: [] as MenuFlowNode[], edges: [] as Edge[] }),
    [flowData],
  );

  useEffect(() => {
    let cancelled = false;
    if (!demo && !hasMod) {
      setFlowData(null);
      setLoading(false);
      setError(null);
      setSelectedId(null);
      return;
    }
    setLoading(true);
    setError(null);
    (demo ? api.flowDemo() : api.flowFromMod())
      .then((data) => {
        if (cancelled) return;
        setFlowData(data);
        setSelectedId(null);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setFlowData(null);
        setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [demo, hasMod, store.mod, reloadKey]);

  // New graph data replaces nodes, but keep the user's dragged positions
  // (and selection flags) for ids that survive the reload, so a refetch of
  // the same mod does not reshuffle a hand-arranged layout.
  useEffect(() => {
    setNodes((prev) => {
      if (prev.length === 0) return graph.nodes;
      const prevById = new Map(prev.map((n) => [n.id, n]));
      return graph.nodes.map((n) => {
        const p = prevById.get(n.id);
        if (!p) return n;
        return { ...n, position: p.position, selected: p.selected };
      });
    });
  }, [graph]);

  // Auto-fit only when the graph identity actually changes (first node +
  // counts), not on every refetch producing a fresh-but-equal object.
  useEffect(() => {
    if (!flowData || graph.nodes.length === 0) return;
    const sig = `${graph.nodes[0]?.id ?? ""}|${graph.nodes.length}|${graph.edges.length}`;
    if (fitSigRef.current === sig) return;
    fitSigRef.current = sig;
    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(() => {
        void rf.fitView({ padding: 0.2 });
      });
    });
    return () => {
      cancelAnimationFrame(raf1);
      if (raf2) cancelAnimationFrame(raf2);
    };
  }, [flowData, graph, rf]);

  // Selection is owned solely by selectNode/selectedId (onNodeClick /
  // onPaneClick). xyflow also emits `select` changes; applying those here
  // would fight selectNode (e.g. shift-click multi-select flipping the
  // single-selection flags back and forth). Drop them; apply the rest
  // (position/dimensions) as usual.
  const onNodesChange = useCallback((changes: NodeChange<MenuFlowNode>[]) => {
    const real = changes.filter((c) => c.type !== "select");
    if (real.length > 0) setNodes((nds) => applyNodeChanges(real, nds));
  }, []);

  const selectNode = useCallback((id: string | null) => {
    setSelectedId(id);
    setNodes((nds) => nds.map((n) => (n.selected === (n.id === id) ? n : { ...n, selected: n.id === id })));
  }, []);

  const resolveTargetNodeId = useCallback(
    (to: string): string | null => {
      if (!flowData) return null;
      const list = flowData.nodes;
      const exact = list.find((n) => n.id === to);
      if (exact) return exact.id;
      const b = bareOf(to);
      return list.find((n) => bareOf(n.id) === b)?.id ?? null;
    },
    [flowData],
  );

  const openTarget = useCallback(
    (to: string) => {
      const nid = resolveTargetNodeId(to);
      if (nid) selectNode(nid);
      store.openDecompileBlock(`menus/${bareOf(to)}/enter`);
    },
    [resolveTargetNodeId, selectNode, store],
  );

  const selectedNode = useMemo(
    () => (selectedId && flowData ? flowData.nodes.find((n) => n.id === selectedId) ?? null : null),
    [flowData, selectedId],
  );

  const fitAll = useCallback(() => {
    void rf.fitView({ padding: 0.2 });
  }, [rf]);

  const emptyNoMod = !demo && !hasMod;

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", background: "var(--bg)", color: "var(--text)" }}>
      <style>{`@keyframes uw-flow-spin{to{transform:rotate(360deg)}} .uw-flow-spinner{animation:uw-flow-spin 1s linear infinite}`}</style>

      {/* Başlık çubuğu */}
      <div
        style={{
          height: 36,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 10px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Workflow size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
        <span style={{ fontWeight: 600, color: "var(--text-strong)", whiteSpace: "nowrap" }}>Flow — menü akışı</span>
        <span style={{ fontSize: 12, color: "var(--muted)", whiteSpace: "nowrap" }}>
          {graph.nodes.length} düğüm · {graph.edges.length} bağlantı
        </span>
        <span style={{ flex: 1 }} />
        <span style={chipStyle}>{demo ? "Demo" : "Mod"}</span>
        <button
          type="button"
          onClick={fitAll}
          disabled={graph.nodes.length === 0}
          title="Görünümü sığdır"
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: 5,
            height: 24,
            padding: "0 8px",
            borderRadius: 2,
            border: "1px solid var(--widget-border)",
            background: "var(--btn-secondary)",
            color: graph.nodes.length === 0 ? "var(--faint)" : "var(--text)",
            fontSize: 12,
            cursor: graph.nodes.length === 0 ? "default" : "pointer",
          }}
        >
          <Maximize2 size={12} />
          Sığdır
        </button>
      </div>

      {emptyNoMod ? (
        <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", padding: 24 }}>
          <div
            style={{
              maxWidth: 400,
              textAlign: "center",
              background: "var(--surface)",
              border: "1px solid var(--border)",
              borderRadius: 6,
              padding: "28px 24px",
              boxShadow: "0 4px 20px var(--shadow)",
            }}
          >
            <Workflow size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
            {workspace ? (
              <>
                <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 6 }}>
                  Bu klasörde decompile çıktısı yok — menü akışı ondan çizilir. Klasör bir UW projesi
                  olabilir.
                </div>
                <div className="mono" title={workspace} style={{ fontSize: 11, color: "var(--faint)", marginBottom: 14, wordBreak: "break-all" }}>
                  {workspace}
                </div>
                <div style={{ display: "flex", flexDirection: "column", gap: 8, alignItems: "stretch" }}>
                  <button
                    type="button"
                    disabled={jobRunning}
                    onClick={() => void store.runDecompile()}
                    title={jobRunning ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"}
                    style={{
                      height: 28,
                      padding: "0 14px",
                      borderRadius: 2,
                      border: "none",
                      background: "var(--accent)",
                      color: "#fff",
                      fontWeight: 600,
                      fontSize: 12,
                      cursor: jobRunning ? "default" : "pointer",
                      opacity: jobRunning ? 0.55 : 1,
                    }}
                  >
                    {jobRunning ? "Çalışıyor…" : "Decompile çalıştır"}
                  </button>
                  <button
                    type="button"
                    onClick={() => void store.openFolderDialog()}
                    title="Derlenmiş bir mod / Native taban klasörü aç"
                    style={{
                      height: 28,
                      padding: "0 14px",
                      borderRadius: 2,
                      border: "1px solid var(--widget-border)",
                      background: "var(--btn-secondary)",
                      color: "var(--text)",
                      fontSize: 12,
                      cursor: "pointer",
                    }}
                  >
                    Mod / Native klasörü aç
                  </button>
                </div>
              </>
            ) : (
              <>
                <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 16 }}>
                  Önce bir mod klasörü açın — menü akışı decompile çıktısından çizilir.
                </div>
                <button
                  type="button"
                  onClick={() => void store.openFolderDialog()}
                  style={{
                    height: 28,
                    padding: "0 14px",
                    borderRadius: 2,
                    border: "none",
                    background: "var(--accent)",
                    color: "#fff",
                    fontWeight: 600,
                    fontSize: 12,
                  }}
                >
                  Mod klasörü aç
                </button>
              </>
            )}
          </div>
        </div>
      ) : (
        <div style={{ flex: 1, position: "relative", minHeight: 0 }}>
          <ReactFlow
            nodes={nodes}
            edges={graph.edges}
            onNodesChange={onNodesChange}
            nodeTypes={nodeTypes}
            minZoom={0.1}
            maxZoom={2}
            colorMode={store.theme}
            proOptions={{ hideAttribution: false }}
            onNodeClick={(_e, node) => selectNode(node.id)}
            onNodeDoubleClick={(_e, node) =>
              store.openDecompileBlock(`menus/${bareOf(node.id)}/enter`)
            }
            onPaneClick={() => selectNode(null)}
          >
            <Controls showInteractive={false} />
          </ReactFlow>

          {loading && graph.nodes.length === 0 && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 8,
                color: "var(--muted)",
                fontSize: 13,
                pointerEvents: "none",
              }}
            >
              <Loader2 className="uw-flow-spinner" size={18} />
              Flow yükleniyor…
            </div>
          )}

          {error && !loading && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                padding: 24,
              }}
            >
              <div style={{ maxWidth: 520, textAlign: "center" }}>
                <div style={{ color: "var(--error)", fontSize: 13, lineHeight: 1.5, marginBottom: 14 }}>{error}</div>
                <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>
                  <button
                    type="button"
                    onClick={() => setReloadKey((k) => k + 1)}
                    style={{
                      height: 28,
                      padding: "0 14px",
                      borderRadius: 2,
                      border: "none",
                      background: "var(--accent)",
                      color: "#fff",
                      fontWeight: 600,
                      fontSize: 12,
                      cursor: "pointer",
                    }}
                  >
                    Tekrar dene
                  </button>
                  {!demo && (
                    <button
                      type="button"
                      onClick={() => void store.openFolderDialog()}
                      style={{
                        height: 28,
                        padding: "0 14px",
                        borderRadius: 2,
                        border: "1px solid var(--widget-border)",
                        background: "var(--btn-secondary)",
                        color: "var(--text)",
                        fontSize: 12,
                        cursor: "pointer",
                      }}
                    >
                      Mod klasörü aç
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}

          {!loading && !error && flowData && graph.nodes.length === 0 && (
            <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", padding: 24 }}>
              <div style={{ maxWidth: 400, textAlign: "center" }}>
                <div style={{ color: "var(--muted)", fontSize: 13, lineHeight: 1.5, marginBottom: demo ? 0 : 14 }}>
                  Bu akışta düğüm yok{demo ? "." : " — decompile çıktısı menüleri içermiyor olabilir."}
                </div>
                {!demo && (
                  <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>
                    <button
                      type="button"
                      disabled={jobRunning}
                      onClick={() => void store.runDecompile()}
                      title={jobRunning ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"}
                      style={{
                        height: 28,
                        padding: "0 14px",
                        borderRadius: 2,
                        border: "none",
                        background: "var(--accent)",
                        color: "#fff",
                        fontWeight: 600,
                        fontSize: 12,
                        cursor: jobRunning ? "default" : "pointer",
                        opacity: jobRunning ? 0.55 : 1,
                      }}
                    >
                      {jobRunning ? "Çalışıyor…" : "Decompile çalıştır"}
                    </button>
                    <button
                      type="button"
                      onClick={() => void store.openFolderDialog()}
                      title="Derlenmiş bir mod / Native taban klasörü aç"
                      style={{
                        height: 28,
                        padding: "0 14px",
                        borderRadius: 2,
                        border: "1px solid var(--widget-border)",
                        background: "var(--btn-secondary)",
                        color: "var(--text)",
                        fontSize: 12,
                        cursor: "pointer",
                      }}
                    >
                      Mod / Native klasörü aç
                    </button>
                  </div>
                )}
              </div>
            </div>
          )}

          {selectedNode && (
            <div
              style={{
                position: "absolute",
                top: 0,
                right: 0,
                bottom: 0,
                width: 280,
                zIndex: 5,
                background: "var(--surface)",
                borderLeft: "1px solid var(--border)",
                boxShadow: "-6px 0 18px var(--shadow)",
                overflowY: "auto",
                padding: 12,
              }}
            >
              <div style={{ display: "flex", alignItems: "flex-start", gap: 8 }}>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="mono" style={{ fontWeight: 600, fontSize: 13, color: "var(--text-strong)", wordBreak: "break-word" }}>
                    {selectedNode.id}
                  </div>
                  <div style={{ marginTop: 2, fontSize: 12, color: "var(--muted)" }}>
                    {selectedNode.kind}
                    {typeof selectedNode.index === "number" ? ` · #${selectedNode.index}` : ""}
                    {selectedNode.stub ? " · eksik" : ""}
                  </div>
                </div>
                <button
                  type="button"
                  title="Kapat"
                  onClick={() => selectNode(null)}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    width: 24,
                    height: 24,
                    borderRadius: 2,
                    border: "none",
                    background: "transparent",
                    color: "var(--muted)",
                    flexShrink: 0,
                  }}
                >
                  <X size={14} />
                </button>
              </div>

              {(selectedNode.summary_tr?.trim() || selectedNode.text?.trim()) && (
                <div style={{ marginTop: 8, fontSize: 12, color: "var(--muted)", lineHeight: 1.5 }}>
                  {selectedNode.summary_tr?.trim() || selectedNode.text}
                </div>
              )}

              <button
                type="button"
                onClick={() => store.openDecompileBlock(`menus/${bareOf(selectedNode.id)}/enter`)}
                title={`menus/${bareOf(selectedNode.id)}/enter`}
                style={{
                  marginTop: 12,
                  width: "100%",
                  padding: "7px 10px",
                  borderRadius: 2,
                  border: "none",
                  background: "var(--accent)",
                  color: "#fff",
                  fontSize: 12,
                  fontWeight: 600,
                  textAlign: "left",
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                }}
              >
                <FileCode2 size={14} style={{ flexShrink: 0 }} />
                <span style={{ minWidth: 0 }}>
                  <span style={{ display: "block" }}>Decompile'de aç</span>
                  <span className="mono" style={{ display: "block", fontSize: 10, fontWeight: 400, color: "rgba(255,255,255,0.8)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                    menus/{bareOf(selectedNode.id)}/enter
                  </span>
                </span>
              </button>

              {(selectedNode.on_enter_goes_to?.length ?? 0) > 0 && (
                <div style={{ marginTop: 14 }}>
                  <div style={{ fontSize: 11, fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em", color: "var(--faint)", marginBottom: 6 }}>
                    Girişte gidiyor
                  </div>
                  <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                    {selectedNode.on_enter_goes_to!.map((g, i) => (
                      <button
                        key={`${g.to}-${i}`}
                        type="button"
                        className="mono"
                        title={g.to}
                        onClick={() => openTarget(g.to)}
                        style={{ padding: "2px 7px", borderRadius: 2, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12 }}
                      >
                        → {bareOf(g.to)}
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <div style={{ marginTop: 14 }}>
                <div style={{ fontSize: 11, fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em", color: "var(--faint)", marginBottom: 6 }}>
                  Seçenekler ({selectedNode.options?.length ?? 0})
                </div>
                {(selectedNode.options?.length ?? 0) === 0 && (
                  <div style={{ fontSize: 12, color: "var(--muted)" }}>Seçenek yok.</div>
                )}
                {(selectedNode.options ?? []).map((opt, oi) => {
                  const consequence = `menus/${bareOf(selectedNode.id)}/option ${opt.id}/consequence`;
                  return (
                    <div
                      key={`${opt.id}-${oi}`}
                      style={{
                        border: "1px solid var(--border)",
                        borderRadius: 4,
                        background: "var(--bg)",
                        padding: 8,
                        marginBottom: 6,
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                        <span className="mono" style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                          {opt.id}
                        </span>
                        {opt.conditional && (
                          <span style={{ marginLeft: "auto", fontSize: 10, padding: "0 5px", lineHeight: "16px", borderRadius: 2, background: "var(--btn-secondary)", color: "var(--muted)", flexShrink: 0 }}>
                            koşullu
                          </span>
                        )}
                      </div>
                      {opt.text?.trim() && opt.text !== opt.id && (
                        <div style={{ marginTop: 3, fontSize: 12, color: "var(--muted)", lineHeight: 1.45 }}>{opt.text}</div>
                      )}
                      <div style={{ marginTop: 6, display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center" }}>
                        {(opt.goes_to?.length ?? 0) > 0 ? (
                          opt.goes_to!.map((g, gi) => (
                            <button
                              key={`${g.to}-${gi}`}
                              type="button"
                              className="mono"
                              title={g.to}
                              onClick={() => openTarget(g.to)}
                              style={{ padding: "2px 7px", borderRadius: 2, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12 }}
                            >
                              → {bareOf(g.to)}
                            </button>
                          ))
                        ) : (
                          <span style={{ fontSize: 11, color: "var(--faint)" }}>Hedef yok</span>
                        )}
                      </div>
                      <button
                        type="button"
                        onClick={() => store.openDecompileBlock(consequence)}
                        title={consequence}
                        style={{
                          marginTop: 8,
                          width: "100%",
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "center",
                          gap: 6,
                          height: 26,
                          borderRadius: 2,
                          border: "1px solid var(--widget-border)",
                          background: "var(--btn-secondary)",
                          color: "var(--text)",
                          fontSize: 12,
                        }}
                      >
                        <FileCode2 size={12} />
                        Decompile'de aç
                      </button>
                    </div>
                  );
                })}
              </div>

              <div style={{ marginTop: 10, fontSize: 11, color: "var(--faint)", lineHeight: 1.5 }}>
                İpucu: düğmeye çift tıklarsanız giriş bloğu Decompile'de açılır.
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default function FlowPanel(props: IDockviewPanelProps) {
  return (
    <ReactFlowProvider>
      <FlowInner {...props} />
    </ReactFlowProvider>
  );
}
