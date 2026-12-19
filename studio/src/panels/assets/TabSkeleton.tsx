// "İskelet" tab of the S25a Asset Atelier (read-only): skeletons (bone tree)
// and animation summaries of the selected BRF. Bone/animation data comes from
// the existing S26 bridge command (`parse_brf_mesh_view` via the first mesh);
// playback lives in the 3B tab (S26), editing is S25b / P1.

import { useEffect, useMemo, useState } from "react";
import { Bone, RefreshCw } from "lucide-react";
import { parseBrfMeshViewWithFallback } from "../model3d/bridge";
import { describeBrfError, type BrfSkeletonOut } from "../model3d/viewerMath";
import { Btn, LoadMore, ReadOnlyNote, inputStyle, usePager } from "./uiBits";
import type { AssetGraph, AssetNode, NodeKind } from "./types";

const OBJECT_KINDS: readonly NodeKind[] = ["mesh", "material", "textureRef", "shader", "skeleton", "animation", "body"];

function brfRelFromNode(node: AssetNode | null): string | null {
  if (!node) return null;
  if (node.kind === "brf") return node.scope;
  if (OBJECT_KINDS.includes(node.kind)) return node.scope;
  return null;
}

function BoneTree({ skeleton }: { skeleton: BrfSkeletonOut }) {
  const rows = useMemo(() => {
    const out: { index: number; depth: number; name: string; parent: number; translation: [number, number, number] }[] = [];
    const bones = skeleton.bones;
    const visited = new Set<number>();
    const walk = (parent: number, depth: number): void => {
      for (let i = 0; i < bones.length; i++) {
        if (bones[i].parent !== parent || visited.has(i)) continue;
        visited.add(i);
        out.push({ index: i, depth, name: bones[i].name, parent: bones[i].parent, translation: bones[i].translation });
        walk(i, depth + 1);
      }
    };
    walk(-1, 0);
    // Orphans / cycles (should not happen in valid skeletons, but never hide bones).
    for (let i = 0; i < bones.length; i++) {
      if (!visited.has(i)) out.push({ index: i, depth: 0, name: bones[i].name, parent: bones[i].parent, translation: bones[i].translation });
    }
    return out;
  }, [skeleton]);
  if (rows.length === 0) return <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>İskelette kemik yok.</div>;
  return (
    <div style={{ fontFamily: "var(--font-mono, monospace)", fontSize: "var(--fs-sm)" }}>
      {rows.map((r) => (
        <div key={r.index} style={{ display: "flex", alignItems: "center", gap: 5, padding: "1px 0", whiteSpace: "nowrap" }}>
          <span style={{ paddingLeft: r.depth * 14, color: "var(--faint)" }}>
            {r.depth > 0 ? "└ " : ""}
            <span style={{ color: "var(--syn-var)" }}>{r.name}</span>
          </span>
          <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>
            #{r.index} · ebeveyn {r.parent}
          </span>
          <span style={{ color: "var(--muted)", fontSize: "var(--fs-xs)" }}>
            t=({r.translation.map((v) => v.toFixed(2)).join(", ")})
          </span>
        </div>
      ))}
    </div>
  );
}

export default function TabSkeleton({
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

  const [detail, setDetail] = useState<
    | { status: "idle" }
    | { status: "loading"; key: string }
    | { status: "ready"; key: string; skeletons: BrfSkeletonOut[]; animations: import("../model3d/viewerMath").BrfAnimationInfoOut[] }
    | { status: "error"; key: string; error: string }
  >({ status: "idle" });

  const meshes = useMemo(
    () =>
      graph.nodes
        .filter((n) => n.kind === "mesh" && n.scope === brfRel)
        .slice()
        .sort((a, b) => (a.extra.index ?? 0) - (b.extra.index ?? 0)),
    [graph, brfRel],
  );
  const skelNodes = useMemo(
    () => graph.nodes.filter((n) => n.kind === "skeleton" && n.scope === brfRel).sort((a, b) => (a.extra.index ?? 0) - (b.extra.index ?? 0)),
    [graph, brfRel],
  );
  const animNodes = useMemo(
    () => graph.nodes.filter((n) => n.kind === "animation" && n.scope === brfRel).sort((a, b) => (a.extra.index ?? 0) - (b.extra.index ?? 0)),
    [graph, brfRel],
  );

  const firstMesh = meshes[0] ?? null;
  const firstPath = firstMesh?.path ?? null;
  const firstKey = firstMesh && firstPath ? `${firstPath}::${firstMesh.name}` : null;

  useEffect(() => {
    if (!firstPath || !firstMesh || !firstKey) {
      setDetail({ status: "idle" });
      return;
    }
    let cancelled = false;
    setDetail({ status: "loading", key: firstKey });
    parseBrfMeshViewWithFallback(firstPath, firstMesh.name)
      .then(({ view }) => {
        if (cancelled) return;
        setDetail({ status: "ready", key: firstKey, skeletons: view.skeletons ?? [], animations: view.animations ?? [] });
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setDetail({ status: "error", key: firstKey, error: describeBrfError(e) });
      });
    return () => {
      cancelled = true;
    };
  }, [firstPath, firstMesh, firstKey]);

  const ready = detail.status === "ready" && detail.key === firstKey ? detail : null;
  const skeleton = ready?.skeletons[0] ?? null;
  const animInfos = ready?.animations ?? [];
  const animPager = usePager(animInfos, 50, `${brfRel}|${animInfos.length}`);

  const pickBrf = (rel: string): void => {
    setBrfRel(rel);
    const id = `brf::${rel}`;
    if (graph.nodeById.has(id)) onSelectNode(id);
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0 }}>
      <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", padding: "5px 9px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)" }}>
        <Bone size={14} style={{ color: "var(--syn-var)" }} />
        <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>İskelet &amp; Animasyonlar</span>
        <select aria-label="BRF dosyası" value={brfRel ?? ""} onChange={(e) => pickBrf(e.target.value)} style={{ ...inputStyle, width: "auto", maxWidth: 320 }} title="İncelenecek BRF">
          {graph.brfOrder.map((rel) => (
            <option key={rel} value={rel}>{rel}</option>
          ))}
        </select>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          {skelNodes.length} iskelet · {animNodes.length} animasyon
        </span>
        <span style={{ flex: 1 }} />
        {detail.status === "loading" && (
          <span style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            <RefreshCw size={11} /> Kemik/animasyon verisi yükleniyor…
          </span>
        )}
        <Btn disabled title="Tasarımda kapalı: iskelet/animasyon düzenleme P1 (rigging araçları ayrı dalga)">Kemiği düzenle</Btn>
        <Btn disabled title="Tasarımda kapalı: rigging transfer P1/P2 (ayrı dalga)">Rigging aktar</Btn>
      </div>

      <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "9px 12px 16px" }}>
        {!brfRel ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Önce bir BRF seçin.</div>
        ) : (
          <>
            {detail.status === "error" && detail.key === firstKey && (
              <div role="alert" style={{ marginBottom: 8, padding: "6px 8px", border: "1px solid var(--error)", borderRadius: 2, background: "var(--error-soft)", color: "var(--error)", fontSize: "var(--fs-sm)", lineHeight: 1.5 }}>
                Kemik/animasyon ayrıntısı okunamadı: {detail.error}
              </div>
            )}
            {!firstMesh && (
              <div style={{ marginBottom: 8, fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.55 }}>
                Bu BRF'de mesh yok; yalnız iskelet/animasyon adları listelenebiliyor.
              </div>
            )}

            <div style={{ display: "grid", gridTemplateColumns: "minmax(220px, 1fr) minmax(240px, 1.25fr)", gap: 12 }}>
              {/* Skeleton */}
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)", marginBottom: 4 }}>
                  İskelet
                </div>
                {skelNodes.length === 0 && !skeleton ? (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: "6px 0", lineHeight: 1.55 }}>
                    Bu BRF'de iskelet kaydı yok.
                  </div>
                ) : ready && ready.skeletons.length === 0 ? (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: "6px 0", lineHeight: 1.55 }}>
                    Özet {(skelNodes.map((n) => n.name).join(", ") || "—")} diyor; ayrıntıda iskelet verisi yok (eski backend yedeği olabilir).
                  </div>
                ) : skeleton ? (
                  <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "6px 8px" }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 4 }}>
                      <span className="mono" style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>{skeleton.name}</span>
                      <span className="uw-badge">{skeleton.bones.length} kemik</span>
                      {ready && ready.skeletons.length > 1 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>+{ready.skeletons.length - 1} iskelet daha (ilk gösteriliyor)</span>}
                    </div>
                    <div style={{ maxHeight: 420, overflow: "auto" }}>
                      <BoneTree skeleton={skeleton} />
                    </div>
                  </div>
                ) : (
                  <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "6px 8px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.6 }}>
                    {skelNodes.map((n) => (
                      <div key={n.id}>
                        <button type="button" className="mono" onClick={() => onSelectNode(n.id)} style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: 0 }}>
                          {n.name}
                        </button>
                        <span style={{ color: "var(--faint)" }}> · {n.detail}</span>
                      </div>
                    ))}
                    <div style={{ marginTop: 4, color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
                      {firstMesh ? "Kemik ağacı yükleniyor ya da bu backend iskelet ayrıntısı döndürmedi." : "Kemik ağacı için BRF'de bir mesh gerekiyor."}
                    </div>
                  </div>
                )}
              </div>

              {/* Animations */}
              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 4 }}>
                  <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)" }}>
                    Animasyonlar
                  </span>
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    {animInfos.length > 0 ? `${animInfos.length} iz` : `${animNodes.length} ad`}
                  </span>
                </div>
                {animInfos.length > 0 ? (
                  <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", overflow: "hidden" }}>
                    <table className="uw-table" style={{ fontSize: "var(--fs-sm)" }}>
                      <thead>
                        <tr>
                          <th>Ad</th>
                          <th className="num">Kemik izi</th>
                          <th className="num">Dönüş anahtarı</th>
                          <th className="num">Kök anahtarı</th>
                          <th className="num">Kare aralığı</th>
                        </tr>
                      </thead>
                      <tbody>
                        {animPager.visible.map((a) => (
                          <tr key={a.name}>
                            <td className="mono" style={{ color: "var(--text-strong)" }}>{a.name}</td>
                            <td className="num">{a.boneTracks}</td>
                            <td className="num">{a.rotationKeys}</td>
                            <td className="num">{a.rootKeys}</td>
                            <td className="num mono">
                              {a.minFrame !== null && a.maxFrame !== null ? `${a.minFrame}..${a.maxFrame}` : "—"}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : animNodes.length > 0 ? (
                  <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "6px 8px", display: "flex", flexWrap: "wrap", gap: 4 }}>
                    {animNodes.slice(0, 80).map((n) => (
                      <button
                        key={n.id}
                        type="button"
                        className="mono"
                        title="Animasyonu seç"
                        onClick={() => onSelectNode(n.id)}
                        style={{ fontSize: "var(--fs-xs)", padding: "1px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface-subtle)", color: "var(--link)", cursor: "pointer" }}
                      >
                        {n.name}
                      </button>
                    ))}
                    {animNodes.length > 80 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", alignSelf: "center" }}>+{animNodes.length - 80} ad daha</span>}
                  </div>
                ) : (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: "6px 0" }}>Bu BRF'de animasyon yok.</div>
                )}
                {animInfos.length > 50 && <LoadMore remaining={animPager.remaining} onMore={animPager.loadMore} />}
                <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.55 }}>
                  {ready && ready.animations.length === 0 && animNodes.length > 0
                    ? "Ayrıntıda animasyon izi yok (eski backend yedeği ya da yalnız ad kaydı). "
                    : ""}
                  Oynatma ve kare zaman çizelgesi 3B sekmesinde (S26); kemik düzenleme, yeniden bağlama (reskeletonize), ağırlık denetimi ve rigging aktarımı P1–P2 (tasarımda kapalı, ayrı dalga) kapsamındadır.
                </div>
              </div>
            </div>

            <ReadOnlyNote>
              İskelet ve animasyon verisi salt okunur gösterilir. Quaternion bileşen sırası ve kemik eksen yorumu ham saklanır; oyun deneyiyle doğrulanmalıdır (S22 notu).
            </ReadOnlyNote>
          </>
        )}
      </div>
    </div>
  );
}
