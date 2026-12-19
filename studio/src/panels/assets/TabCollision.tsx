// "Çarpışma" tab of the S25a Asset Atelier (read-only): collision bodies of
// the selected BRF from the existing S26 `parse_brf_bodies` bridge command.

import { useEffect, useMemo, useState, type ReactNode } from "react";
import { RefreshCw, Shield } from "lucide-react";
import { parseBrfBodies } from "../model3d/bridge";
import { describeBrfError, type BrfBodyOut, type BrfBodyPartOut } from "../model3d/viewerMath";
import { Btn, LoadMore, ReadOnlyNote, inputStyle, usePager } from "./uiBits";
import type { AssetGraph, AssetNode, NodeKind } from "./types";

const OBJECT_KINDS: readonly NodeKind[] = ["mesh", "material", "textureRef", "shader", "skeleton", "animation", "body"];

function brfRelFromNode(node: AssetNode | null): string | null {
  if (!node) return null;
  if (node.kind === "brf") return node.scope;
  if (OBJECT_KINDS.includes(node.kind)) return node.scope;
  return null;
}

function fmtVec(v: readonly number[]): string {
  return `(${v.map((x) => (Number.isFinite(x) ? x.toFixed(3) : String(x))).join(", ")})`;
}

function PartNode({ part, depth, index }: { part: BrfBodyPartOut; depth: number; index: string }): ReactNode {
  const pad = { paddingLeft: depth * 14 };
  switch (part.kind) {
    case "composite":
      return (
        <div>
          <div className="mono" style={{ ...pad, fontSize: "var(--fs-sm)", color: "var(--text-strong)", paddingTop: 1, paddingBottom: 1 }}>
            composite · {part.children.length} çocuk
          </div>
          {part.children.map((c, i) => (
            <PartNode key={`${index}.${i}`} part={c} depth={depth + 1} index={`${index}.${i}`} />
          ))}
        </div>
      );
    case "sphere":
      return (
        <div className="mono" style={{ ...pad, fontSize: "var(--fs-sm)", color: "var(--text)", paddingTop: 1, paddingBottom: 1 }}>
          sphere · r={part.radius.toFixed(3)} · merkez {fmtVec(part.center)} · bayrak 0x{part.flags.toString(16).toUpperCase()}
        </div>
      );
    case "capsule":
      return (
        <div className="mono" style={{ ...pad, fontSize: "var(--fs-sm)", color: "var(--text)", paddingTop: 1, paddingBottom: 1 }}>
          capsule · r={part.radius.toFixed(3)} · uç A {fmtVec(part.endA)} · uç B {fmtVec(part.endB)} · bayrak 0x{part.flags.toString(16).toUpperCase()}
        </div>
      );
    case "face":
      return (
        <div className="mono" style={{ ...pad, fontSize: "var(--fs-sm)", color: "var(--text)", paddingTop: 1, paddingBottom: 1 }}>
          face · {part.vertices.length} köşe · bayrak 0x{part.flags.toString(16).toUpperCase()} · {part.vertices.map((v) => fmtVec(v)).join(" ")}
        </div>
      );
    case "manifold":
      return (
        <div className="mono" style={{ ...pad, fontSize: "var(--fs-sm)", color: "var(--text)", paddingTop: 1, paddingBottom: 1 }}>
          manifold · {part.vertices.length} köşe · {part.polygons.length} poligon (ori -1/+1 ham)
        </div>
      );
  }
}

export default function TabCollision({
  graph,
  selectedNode,
  onSelectNode,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  onSelectNode: (id: string) => void;
}) {
  const derivedRel = brfRelFromNode(selectedNode);
  const [brfRel, setBrfRel] = useState<string | null>(() => derivedRel ?? graph.brfOrder[0] ?? null);
  useEffect(() => {
    if (derivedRel && graph.brfOrder.includes(derivedRel)) setBrfRel(derivedRel);
  }, [derivedRel, graph]);
  useEffect(() => {
    if (brfRel && !graph.brfOrder.includes(brfRel)) setBrfRel(derivedRel ?? graph.brfOrder[0] ?? null);
  }, [graph, brfRel, derivedRel]);

  const bodyNodes = useMemo(
    () => graph.nodes.filter((n) => n.kind === "body" && n.scope === brfRel).sort((a, b) => (a.extra.index ?? 0) - (b.extra.index ?? 0)),
    [graph, brfRel],
  );
  const brfNode = brfRel ? graph.nodeById.get(`brf::${brfRel}`) ?? null : null;
  const absPath = brfNode?.path ?? bodyNodes[0]?.path ?? null;

  const [state, setState] = useState<
    | { status: "idle" }
    | { status: "loading"; path: string }
    | { status: "ready"; path: string; bodies: BrfBodyOut[] }
    | { status: "error"; path: string; error: string }
  >({ status: "idle" });

  useEffect(() => {
    if (!absPath) {
      setState({ status: "idle" });
      return;
    }
    let cancelled = false;
    setState({ status: "loading", path: absPath });
    parseBrfBodies(absPath)
      .then((bodies) => {
        if (!cancelled) setState({ status: "ready", path: absPath, bodies });
      })
      .catch((e: unknown) => {
        if (!cancelled) setState({ status: "error", path: absPath, error: describeBrfError(e) });
      });
    return () => {
      cancelled = true;
    };
  }, [absPath]);

  const bodies = state.status === "ready" && state.path === absPath ? state.bodies : [];
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const selectedNodeCtx = selectedNode?.kind === "body" && selectedNode.scope === brfRel ? selectedNode : null;
  const effectiveName =
    selectedNodeCtx?.name ??
    (selectedName && bodies.some((b) => b.name === selectedName) ? selectedName : bodies[0]?.name ?? bodyNodes[0]?.name ?? null);
  const selectedBody = bodies.find((b) => b.name === effectiveName) ?? null;
  const pager = usePager(bodyNodes, 60, `${brfRel}|${bodyNodes.length}`);

  const pickBrf = (rel: string): void => {
    setBrfRel(rel);
    const id = `brf::${rel}`;
    if (graph.nodeById.has(id)) onSelectNode(id);
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0 }}>
      <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", padding: "5px 9px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)" }}>
        <Shield size={14} style={{ color: "var(--syn-number)" }} />
        <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>Çarpışma Gövdeleri</span>
        <select aria-label="BRF dosyası" value={brfRel ?? ""} onChange={(e) => pickBrf(e.target.value)} style={{ ...inputStyle, width: "auto", maxWidth: 320 }} title="İncelenecek BRF">
          {graph.brfOrder.map((rel) => (
            <option key={rel} value={rel}>{rel}</option>
          ))}
        </select>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{bodyNodes.length} gövde adı</span>
        <span style={{ flex: 1 }} />
        {state.status === "loading" && (
          <span style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            <RefreshCw size={11} /> Çarpışma verisi yükleniyor…
          </span>
        )}
        <Btn disabled title="Tasarımda kapalı: çarpışma gövdesi düzenleme P1 (primitif ekle/düzenle/sil ayrı dalga)">+ Yeni parça</Btn>
        <Btn disabled title="Tasarımda kapalı: çarpışma gövdesi düzenleme P1 (primitif ekle/düzenle/sil ayrı dalga)">Düzenle</Btn>
        <Btn disabled title="Tasarımda kapalı: mesh'ten body üretme P1 (ayrı dalga)">Mesh'ten body üret</Btn>
      </div>

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Body list */}
        <div style={{ width: 230, flexShrink: 0, borderRight: "1px solid var(--border)", overflow: "auto", padding: "4px 0", background: "var(--surface-subtle)" }}>
          {bodyNodes.length === 0 ? (
            <div style={{ padding: "10px 8px", fontSize: "var(--fs-sm)", color: "var(--faint)", lineHeight: 1.5 }}>Bu BRF'de çarpışma gövdesi yok.</div>
          ) : (
            <>
              {pager.visible.map((b) => {
                const active = effectiveName === b.name;
                const loaded = bodies.find((x) => x.name === b.name);
                return (
                  <button
                    key={b.id}
                    type="button"
                    title={b.detail}
                    onClick={() => {
                      setSelectedName(b.name);
                      onSelectNode(b.id);
                    }}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 5,
                      width: "100%",
                      textAlign: "left",
                      padding: "3px 8px",
                      border: "none",
                      borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
                      background: active ? "var(--list-selected)" : "transparent",
                      color: active ? "var(--text-strong)" : "var(--text)",
                      cursor: "pointer",
                      fontSize: "var(--fs-sm)",
                    }}
                  >
                    <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: active ? 600 : 400 }}>
                      {b.name}
                    </span>
                    {loaded && (
                      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
                        {loaded.partCount}p · {loaded.polygonCount}△
                      </span>
                    )}
                  </button>
                );
              })}
              <LoadMore remaining={pager.remaining} onMore={pager.loadMore} />
            </>
          )}
        </div>

        {/* Body detail */}
        <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflow: "auto", padding: "9px 12px 16px" }}>
          {state.status === "error" && state.path === absPath && (
            <div role="alert" style={{ marginBottom: 8, padding: "6px 8px", border: "1px solid var(--error)", borderRadius: 2, background: "var(--error-soft)", color: "var(--error)", fontSize: "var(--fs-sm)", lineHeight: 1.5 }}>
              Çarpışma gövdeleri okunamadı: {state.error}
            </div>
          )}
          {bodyNodes.length > 0 && !selectedBody && state.status !== "loading" && state.status !== "error" && (
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.6 }}>
              {bodies.length === 0
                ? "Gövde adları özette var; ayrıntı bu backend yedeğinde dönmedi."
                : `${effectiveName ?? ""} ayrıntısı yükleniyor…`}
            </div>
          )}
          {selectedBody ? (
            <>
              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
                <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>{selectedBody.name}</span>
                <span className="uw-badge">{selectedBody.partCount} parça</span>
                <span className="uw-badge">{selectedBody.polygonCount} poligon</span>
                {selectedBody.bbox && (
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    bbox min {fmtVec(selectedBody.bbox.min)} · max {fmtVec(selectedBody.bbox.max)}
                  </span>
                )}
              </div>
              <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "6px 8px", maxHeight: 440, overflow: "auto" }}>
                <PartNode part={selectedBody.root} depth={0} index="0" />
              </div>
              <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.55 }}>
                Parça bayrakları ham u32 olarak gösterilir (üst baytlar hitbox iskelet adını taşıyabilir; sıfırlanmaz). Manifold poligon yönü <span className="mono">ori</span> -1/+1 ham korunur. X-ray görüntüleme 3B sekmesindeki "Çarpışma X-ray" düğmesiyle açılır (S26).
              </div>
            </>
          ) : bodyNodes.length === 0 ? (
            <div style={{ padding: "14px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.65 }}>
              Bu BRF'de çarpışma gövdesi kaydı yok. Gövdeler BRF <span className="mono">body</span> bölümünden okunur; düzenleme ve mesh'ten gövde üretme P1 (tasarımda kapalı, ayrı dalga) kapsamındadır.
            </div>
          ) : null}

          <ReadOnlyNote>
            Çarpışma gövdeleri listelenir. Primitif ekle/düzenle/sil, mesh'ten body üretme, auto-quadrangulation, transform/merge ve OBJ içe-dışa P1–P2 (tasarımda kapalı, ayrı dalga) kapsamındadır.
          </ReadOnlyNote>
        </div>
      </div>
    </div>
  );
}
