// Scene Atelier S19d: AI mesh vertex editing (P1, vertex coordinates only),
// gated AI topology (CHECKUP #11), AI diagnostics, OBJ, heightmap PNG+JSON
// and prefab export/import. All writes go through the backend session
// (single history step, raw edge/face bytes preserved).

import { useMemo, useState } from "react";
import {
  api,
  type SceneAiInfo,
  type SceneAiObjImportResult,
  type SceneCapabilities,
  type SceneHeightmapExportResult,
  type SceneHeightmapImportResult,
  type SceneOpPayload,
  type ScenePreviewResult,
  type SceneStateResult,
} from "../../../api";
import { decodeF32 } from "../../../lib/brfThree";

const BTN = "uw-btn uw-btn-sm";
const TINY: React.CSSProperties = { padding: "1px 6px", fontSize: "var(--fs-xs)" };
const INPUT: React.CSSProperties = {
  background: "var(--surface)",
  color: "var(--text)",
  border: "1px solid var(--border)",
  borderRadius: 4,
  height: 22,
  fontSize: "var(--fs-sm)",
  padding: "0 5px",
};
const PANEL: React.CSSProperties = {
  border: "1px solid var(--border)",
  borderRadius: 6,
  padding: 8,
  display: "flex",
  flexDirection: "column",
  gap: 6,
  fontSize: "var(--fs-sm)",
};
const VERTEX_PAGE = 16;
const AXES = ["X", "Y", "Z"] as const;
const TOPOLOGY_OPS: Array<{ op: string; label: string; note: string }> = [
  { op: "createFace", label: "Create Face", note: "seçili köşelerden yüz" },
  { op: "createAiMesh", label: "Create AI Mesh", note: "yalnız dış mekân (Edit Mode kuralı)" },
  { op: "weld", label: "Weld", note: "yakın köşeleri birleştir" },
  { op: "connect", label: "Connect", note: "iki köşe/kenar arası kenar" },
  { op: "fill", label: "Fill", note: "sınır döngüsü" },
  { op: "subdivide", label: "Subdivide", note: "yüz/kenar bölme" },
  { op: "remove", label: "Remove", note: "öğe silme" },
  { op: "delete", label: "Delete", note: "öğe silme" },
];

function parseTriplet(x: string, y: string, z: string): [number, number, number] | null {
  const n = [Number(x.replace(",", ".")), Number(y.replace(",", ".")), Number(z.replace(",", "."))];
  if (n.some((v) => !Number.isFinite(v))) return null;
  return [n[0]!, n[1]!, n[2]!];
}

function downloadText(name: string, text: string, mime = "text/plain") {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

function downloadB64(name: string, b64: string, mime: string) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) bytes[i] = bin.charCodeAt(i);
  const blob = new Blob([bytes], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

function errText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

interface Props {
  docId: string;
  editable: boolean;
  ai: SceneAiInfo;
  preview: ScenePreviewResult;
  capabilities: SceneCapabilities;
  version: number | null;
  detect: string;
  hasElevation: boolean;
  terrainWidth: number;
  terrainHeight: number;
  selectedObjectIds: number[];
  aiSelected: number[];
  setAiSelected: (ids: number[]) => void;
  apply: (op: SceneOpPayload) => Promise<{ added: number[] }>;
  onState: (state: SceneStateResult) => void;
  onPreview: () => Promise<void>;
  onStatus: (text: string, kind: "ok" | "info" | "warn" | "err") => void;
}

export default function AiTools({
  docId,
  editable,
  ai,
  preview,
  capabilities,
  version,
  detect,
  hasElevation,
  terrainWidth,
  terrainHeight,
  selectedObjectIds,
  aiSelected,
  setAiSelected,
  apply,
  onState,
  onPreview,
  onStatus,
}: Props) {
  const [page, setPage] = useState(0);
  const [dx, setDx] = useState("0");
  const [dy, setDy] = useState("0");
  const [dz, setDz] = useState("0");
  const [absX, setAbsX] = useState("0");
  const [absY, setAbsY] = useState("0");
  const [absZ, setAbsZ] = useState("0");
  const [objText, setObjText] = useState("");
  const [objResult, setObjResult] = useState<string | null>(null);
  const [objDest, setObjDest] = useState("");
  const [exportedObj, setExportedObj] = useState<string | null>(null);
  const [hmPngB64, setHmPngB64] = useState<string | null>(null);
  const [hmPngName, setHmPngName] = useState("");
  const [hmMeta, setHmMeta] = useState("");
  const [hmResult, setHmResult] = useState<string | null>(null);
  const [hmExport, setHmExport] = useState<SceneHeightmapExportResult | null>(null);
  const [hmDest, setHmDest] = useState("");
  const [prefabName, setPrefabName] = useState("prefab");
  const [prefabText, setPrefabText] = useState("");
  const [prefabOut, setPrefabOut] = useState<string | null>(null);
  const [prefabDest, setPrefabDest] = useState("");
  const [prefabAt, setPrefabAt] = useState<[string, string, string]>(["0", "0", "0"]);
  const [busy, setBusy] = useState(false);

  const pageCount = Math.max(1, Math.ceil(ai.vertices.length / VERTEX_PAGE));
  const safePage = Math.min(page, pageCount - 1);
  const pageRows = useMemo(
    () =>
      ai.vertices
        .map((v, i) => ({ i, v }))
        .slice(safePage * VERTEX_PAGE, safePage * VERTEX_PAGE + VERTEX_PAGE),
    [ai.vertices, safePage],
  );
  const selSet = useMemo(() => new Set(aiSelected), [aiSelected]);
  const diag = ai.diagnostics;
  const topologyReason =
    capabilities.editAiTopologyReason ??
    ai.topologyGateReason ??
    "AI topolojisi kapalı (CHECKUP #11).";
  const canMove = editable && capabilities.editAiVertices && !ai.empty;

  // S19d 2D top-down (X/Y) wire preview from the live session preview buffers.
  const wire2d = useMemo(() => {
    const pa = preview.ai;
    if (!pa || !pa.verticesB64) return null;
    const flat = decodeF32(pa.verticesB64);
    const count = Math.floor(flat.length / 3);
    if (count === 0) return null;
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (let i = 0; i < count; i += 1) {
      const x = flat[i * 3]!;
      const y = flat[i * 3 + 1]!;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
    const span = Math.max(maxX - minX, maxY - minY, 1e-3);
    const W = 228;
    const H = 132;
    const pad = 8;
    const tx = (x: number) => pad + ((x - minX) / span) * (W - pad * 2);
    const ty = (y: number) => H - pad - ((y - minY) / span) * (H - pad * 2);
    const edges: Array<[number, number]> = [];
    for (const [a, b] of pa.edges) {
      if (a < count && b < count) edges.push([a, b]);
    }
    const faces: number[][] = pa.faces.filter((f) => f.length >= 3 && f.every((i) => i < count));
    const pts: Array<[number, number]> = [];
    for (let i = 0; i < count; i += 1) pts.push([tx(flat[i * 3]!), ty(flat[i * 3 + 1]!)]);
    return { W, H, edges, faces, pts, count };
  }, [preview.ai]);

  const toggleVertex = (idx: number) => {
    if (selSet.has(idx)) setAiSelected(aiSelected.filter((x) => x !== idx));
    else setAiSelected([...aiSelected, idx]);
  };

  const runGuarded = async (fn: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    try {
      await fn();
    } catch (e: unknown) {
      onStatus(errText(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const moveDelta = () =>
    runGuarded(async () => {
      const d = parseTriplet(dx, dy, dz);
      if (!d) {
        onStatus("ΔX/ΔY/ΔZ sayısal olmalı.", "err");
        return;
      }
      if (aiSelected.length === 0) {
        onStatus("Önce en az bir AI köşesi seçin.", "warn");
        return;
      }
      const res = await apply({ kind: "aiMoveVertices", ids: aiSelected, delta: d });
      onStatus(`AI köşeleri taşındı (${aiSelected.length} seçili köşe).`, "ok");
      void res;
    });

  const setAbsolute = () =>
    runGuarded(async () => {
      const p = parseTriplet(absX, absY, absZ);
      if (!p) {
        onStatus("X/Y/Z sayısal olmalı.", "err");
        return;
      }
      if (aiSelected.length === 0) {
        onStatus("Önce en az bir AI köşesi seçin.", "warn");
        return;
      }
      const positions = aiSelected.map(() => [p[0], p[1], p[2]] as [number, number, number]);
      await apply({ kind: "aiMoveVertices", ids: aiSelected, positions });
      onStatus(`AI köşe konumu atandı (${aiSelected.length} köşe).`, "ok");
    });

  const doObjExport = (writePath: boolean) =>
    runGuarded(async () => {
      const res = await api.sceneAiObjExport(docId, writePath ? objDest.trim() || null : null);
      setExportedObj(res.text);
      setObjResult(
        writePath && res.wrotePath
          ? `OBJ diske yazıldı: ${res.wrotePath} (${res.bytes} bayt)`
          : `OBJ hazır: ${res.bytes} bayt, ${res.text.split("\n").filter((l) => l.startsWith("f ")).length} yüz.`,
      );
    });

  const doObjImport = (applyNow: boolean) =>
    runGuarded(async () => {
      if (!objText.trim()) {
        onStatus("Önce OBJ metni yapıştırın ya da dosya seçin.", "warn");
        return;
      }
      const res: SceneAiObjImportResult = await api.sceneAiObjImport(docId, {
        objText,
        apply: applyNow,
      });
      setObjResult(res.message);
      if (res.applied) {
        if (res.changed > 0) {
          const st = await api.sceneValidate(docId);
          onState(st);
        }
        await onPreview();
        onStatus(res.message, "ok");
      } else {
        onStatus(res.message, res.topologyMatches ? "info" : "warn");
      }
    });

  const doHmExport = (writePath: boolean) =>
    runGuarded(async () => {
      const res = await api.sceneHeightmapExport(docId, writePath ? hmDest.trim() || null : null);
      setHmExport(res);
      setHmResult(
        res.wrotePath
          ? `Heightmap yazıldı: ${res.wrotePath} + ${res.wroteMetaPath ?? "JSON"} (${res.width}×${res.height}, ${res.minHeight.toFixed(3)}…${res.maxHeight.toFixed(3)} m)`
          : `Heightmap hazır: ${res.width}×${res.height}, ${res.minHeight.toFixed(3)}…${res.maxHeight.toFixed(3)} m, ${res.pngBytes} bayt PNG.`,
      );
    });

  const doHmImport = (applyNow: boolean) =>
    runGuarded(async () => {
      if (!hmPngB64) {
        onStatus("Önce bir PNG heightmap dosyası seçin.", "warn");
        return;
      }
      if (!hmMeta.trim()) {
        onStatus("Yan JSON üst verisini yapıştırın ya da seçin.", "warn");
        return;
      }
      if (applyNow) {
        const ok = window.confirm(
          `Heightmap içe aktarma yükseklik katmanının tamamını (${terrainWidth}×${terrainHeight}) değiştirecek. Devam edilsin mi? (Geri alınabilir, kaydetmeden önce yedek alınır.)`,
        );
        if (!ok) return;
      }
      const res: SceneHeightmapImportResult = await api.sceneHeightmapImport(docId, {
        pngB64: hmPngB64,
        metaJson: hmMeta,
        apply: applyNow,
        confirm: applyNow,
      });
      setHmResult(res.message);
      if (res.applied) {
        if (res.changed > 0) {
          const st = await api.sceneValidate(docId);
          onState(st);
        }
        await onPreview();
        onStatus(res.message, "ok");
      } else {
        onStatus(res.message, "info");
      }
    });

  const doPrefabExport = (writePath: boolean) =>
    runGuarded(async () => {
      if (selectedObjectIds.length === 0) {
        onStatus("Prefab için önce Nesneler modunda nesne seçin.", "warn");
        return;
      }
      const res = await api.scenePrefabExport(docId, {
        ids: selectedObjectIds,
        name: prefabName.trim() || "prefab",
        destPath: writePath ? prefabDest.trim() || null : null,
      });
      setPrefabText(res.text);
      setPrefabOut(
        writePath && res.wrotePath
          ? `Prefab diske yazıldı: ${res.wrotePath} (${selectedObjectIds.length} nesne)`
          : `Prefab hazır: ${selectedObjectIds.length} nesne, ${res.bytes} bayt.`,
      );
      if (!writePath) downloadText(`${prefabName.trim() || "prefab"}.uwprefab.json`, res.text, "application/json");
    });

  const doPrefabApply = () =>
    runGuarded(async () => {
      if (!prefabText.trim()) {
        onStatus("Önce prefab JSON metni yapıştırın ya da dosya seçin.", "warn");
        return;
      }
      const at = parseTriplet(prefabAt[0], prefabAt[1], prefabAt[2]);
      if (!at) {
        onStatus("Yerleştirme konumu sayısal olmalı.", "err");
        return;
      }
      const res = await api.scenePrefabApply(docId, { prefabJson: prefabText, at });
      onState(res.state);
      await onPreview();
      onStatus(`Prefab yerleştirildi (${res.added.length} nesne).`, "ok");
      setPrefabOut(`Prefab yerleştirildi: ${res.added.length} yeni nesne.`);
    });

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 8, fontSize: "var(--fs-sm)" }}>
      {(!ai.present || detect === "v3" || detect === "v2" || detect === "v0") && (
        <div style={{ color: "var(--muted)" }}>
          {detect === "v3"
            ? "v3'te AI mesh bölümü yoktur (gerçek örnekte gözlenmedi)."
            : detect === "v0" || detect === "v2"
              ? `${detect} biçiminde AI mesh yoktur.`
              : "AI mesh bölümü yok."}
        </div>
      )}

      {ai.present && (
        <>
          <div style={{ ...PANEL }}>
            <strong>AI mesh özeti</strong>
            <div>
              {ai.empty
                ? "AI mesh boş (0 köşe, 0 kenar, 0 yüz)"
                : `${ai.vertices.length} köşe · kodlama: ${ai.encoding}`}
              {version !== null ? ` · v${version}` : ""}
            </div>
            {diag && (
              <div style={{ display: "grid", gridTemplateColumns: "max-content 1fr", gap: "2px 8px" }}>
                <span>Bağlı bileşen</span><span>{diag.components}</span>
                <span>Sınır kenarı</span><span>{diag.boundaryEdges}</span>
                <span>Non-manifold kenar</span><span>{diag.nonManifoldEdges}</span>
                <span>face_count = -1</span><span>{diag.faceCountMinusOne}</span>
                <span>has_more = 1</span><span>{diag.hasMoreFaces}</span>
                <span>Sıfır alanlı yüz</span><span>{diag.zeroAreaFaces}</span>
                <span>Tekrarlı köşe</span><span>{diag.duplicateVertices}</span>
                <span>Üçgen/dörtgen dışı yüz</span><span>{diag.nonTriQuadFaces}</span>
                <span>Aralık dışı referans</span><span>{diag.outOfRangeRefs}</span>
                <span>Zemin altı köşe</span><span>{diag.belowGroundVertices}</span>
              </div>
            )}
            {diag && (!diag.topologyDataEligible || diag.nonfiniteVertices > 0) && (
              <div style={{ color: "var(--warn, #d98b00)" }}>
                Veri biçimi kanonik kodlayıcı ön koşullarını karşılamıyor; AI topolojisi bu dosyada kapalı kalır.
              </div>
            )}
            {ai.empty && (
              <div style={{ color: "var(--muted)" }}>
                Boş AI mesh tipiktir (iç mekân). Create AI Mesh yalnız dış mekânda ve oyun kanıtından sonra açılır.
              </div>
            )}
          </div>

          {!ai.empty && (
            <div style={{ ...PANEL }}>
              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                <strong>Köşeler</strong>
                <span style={{ color: "var(--muted)" }}>
                  Seçili: {aiSelected.length} · sayfa {safePage + 1}/{pageCount}
                </span>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  disabled={safePage <= 0}
                  onClick={() => setPage(safePage - 1)}
                >
                  Önceki
                </button>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  disabled={safePage >= pageCount - 1}
                  onClick={() => setPage(safePage + 1)}
                >
                  Sonraki / DEVAMI
                </button>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  onClick={() => setAiSelected([])}
                  disabled={aiSelected.length === 0}
                >
                  Seçimi Temizle
                </button>
              </div>
              {wire2d && (
                <svg
                  width={wire2d.W}
                  height={wire2d.H}
                  viewBox={`0 0 ${wire2d.W} ${wire2d.H}`}
                  style={{ border: "1px solid var(--border)", borderRadius: 4, alignSelf: "flex-start", background: "var(--bg, #111)" }}
                  role="img"
                  aria-label="AI mesh 2B kuş bakışı önizleme"
                >
                  {wire2d.faces.map((f, fi) => (
                    <polygon
                      key={`f${fi}`}
                      points={f.map((i) => wire2d.pts[i]!.join(",")).join(" ")}
                      fill="rgba(76,175,80,0.22)"
                      stroke="none"
                    />
                  ))}
                  {wire2d.edges.map(([a, b], ei) => (
                    <line
                      key={`e${ei}`}
                      x1={wire2d.pts[a]![0]}
                      y1={wire2d.pts[a]![1]}
                      x2={wire2d.pts[b]![0]}
                      y2={wire2d.pts[b]![1]}
                      stroke="var(--muted, #aaa)"
                      strokeWidth={0.8}
                    />
                  ))}
                  {wire2d.pts.map((p, i) => (
                    <circle
                      key={`v${i}`}
                      cx={p[0]}
                      cy={p[1]}
                      r={selSet.has(i) ? 3.4 : 1.8}
                      fill={selSet.has(i) ? "#ffb300" : "#42a5f5"}
                      style={{ cursor: aiSelected ? "pointer" : "default" }}
                      onClick={() => {
                        if (!editable) return;
                        toggleVertex(i);
                      }}
                    >
                      <title>#{i}</title>
                    </circle>
                  ))}
                </svg>
              )}
              <div style={{ maxHeight: 190, overflowY: "auto", border: "1px solid var(--border)", borderRadius: 4 }}>
                {pageRows.map(({ i, v }) => (
                  <label
                    key={i}
                    style={{
                      display: "flex",
                      gap: 6,
                      padding: "2px 5px",
                      background: selSet.has(i) ? "rgba(255,179,0,0.16)" : undefined,
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={selSet.has(i)}
                      onChange={() => toggleVertex(i)}
                      onKeyDown={(e) => e.stopPropagation()}
                    />
                    <span style={{ fontFamily: "monospace", minWidth: 38 }}>#{i}</span>
                    <span style={{ fontFamily: "monospace" }}>
                      {v[0].toFixed(3)}, {v[1].toFixed(3)}, {v[2].toFixed(3)}
                    </span>
                  </label>
                ))}
              </div>
              <div style={{ color: "var(--muted)" }}>
                {ai.vertices.length} köşeden {safePage * VERTEX_PAGE + 1}–
                {Math.min(ai.vertices.length, (safePage + 1) * VERTEX_PAGE)} arası gösteriliyor
                {safePage < pageCount - 1 ? " (DEVAMI var)" : ""}.
              </div>
              <div style={{ display: "flex", gap: 4, alignItems: "center", flexWrap: "wrap" }}>
                <strong>Taşı (Δ)</strong>
                {AXES.map((axis, k) => (
                  <label key={axis} style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
                    Δ{axis}
                    <input
                      type="text"
                      inputMode="decimal"
                      value={[dx, dy, dz][k]!}
                      onChange={(e) => {
                        const next = [dx, dy, dz];
                        next[k] = e.target.value;
                        setDx(next[0]!);
                        setDy(next[1]!);
                        setDz(next[2]!);
                      }}
                      onKeyDown={(e) => e.stopPropagation()}
                      style={{ ...INPUT, width: 58 }}
                    />
                  </label>
                ))}
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  disabled={!canMove || busy || aiSelected.length === 0}
                  title={
                    canMove
                      ? "Seçili köşeleri yalnız konum olarak taşır; kenar/yüz baytları ham kalır"
                      : "AI köşe taşıma kapalı (salt okur ya da AI mesh yok)"
                  }
                  onClick={() => void moveDelta()}
                >
                  Taşı
                </button>
              </div>
              <div style={{ display: "flex", gap: 4, alignItems: "center", flexWrap: "wrap" }}>
                <strong>Konum (mutlak)</strong>
                {AXES.map((axis, k) => (
                  <label key={axis} style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
                    {axis}
                    <input
                      type="text"
                      inputMode="decimal"
                      value={[absX, absY, absZ][k]!}
                      onChange={(e) => {
                        const next = [absX, absY, absZ];
                        next[k] = e.target.value;
                        setAbsX(next[0]!);
                        setAbsY(next[1]!);
                        setAbsZ(next[2]!);
                      }}
                      onKeyDown={(e) => e.stopPropagation()}
                      style={{ ...INPUT, width: 58 }}
                    />
                  </label>
                ))}
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  disabled={!canMove || busy || aiSelected.length === 0}
                  onClick={() => void setAbsolute()}
                >
                  Ata
                </button>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  disabled={!canMove || busy || aiSelected.length === 0}
                  onClick={() => {
                    const first = ai.vertices[aiSelected[0]!];
                    if (!first) return;
                    setAbsX(String(first[0]));
                    setAbsY(String(first[1]));
                    setAbsZ(String(first[2]));
                  }}
                >
                  Seçiliden Doldur
                </button>
              </div>
              {editable && !capabilities.editAiVertices && (
                <div style={{ color: "var(--muted)" }}>
                  Köşe taşıma bu dosyada kapalı (salt okur ya da boş AI mesh).
                </div>
              )}
            </div>
          )}

          <div style={{ ...PANEL }}>
            <strong>Topoloji (kapalı)</strong>
            <div style={{ color: "var(--muted)" }}>{topologyReason}</div>
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
              {TOPOLOGY_OPS.map((t) => (
                <button
                  key={t.op}
                  type="button"
                  className={BTN}
                  style={{ ...TINY, opacity: 0.5, cursor: "not-allowed" }}
                  disabled
                  title={`${t.label}: ${t.note}. ${topologyReason}`}
                  onClick={() => undefined}
                >
                  {t.label}
                </button>
              ))}
            </div>
            <div style={{ color: "var(--muted)" }}>
              Create AI Mesh yalnız dış mekân sahnelerinde çalışır (Edit Mode kuralı); kanonik kenar/yüz kodlayıcısı
              oyunda yürüyüşle doğrulanmadan (CHECKUP #11) hiçbir topoloji işlemi yazılmaz.
            </div>
          </div>

          <div style={{ ...PANEL }}>
            <strong>OBJ (AI mesh)</strong>
            <div style={{ color: "var(--muted)" }}>
              OBJ yalnız köşe ve yüz köşe döngüsünü taşır; kenar face_count/komşuluk ve has_more ek alanı dışa
              aktarılmaz, .sco içinde ham kalır. İçe aktarma yalnız topoloji birebir aynıysa köşe konumlarını değiştirir.
            </div>
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
              <button type="button" className={BTN} style={TINY} disabled={busy} onClick={() => void doObjExport(false)}>
                OBJ Dışa Aktar
              </button>
              <input
                type="text"
                placeholder="İsteğe bağlı hedef yol (…/ai.obj)"
                value={objDest}
                onChange={(e) => setObjDest(e.target.value)}
                onKeyDown={(e) => e.stopPropagation()}
                style={{ ...INPUT, flex: 1, minWidth: 160 }}
              />
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !objDest.trim()}
                onClick={() => void doObjExport(true)}
              >
                Diske Aktar
              </button>
            </div>
            {exportedObj !== null && (
              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <textarea
                  readOnly
                  value={exportedObj}
                  style={{ ...INPUT, height: 70, fontFamily: "monospace", padding: 4 }}
                />
                <div>
                  <button
                    type="button"
                    className={BTN}
                    style={TINY}
                    onClick={() => downloadText("ai_mesh.obj", exportedObj, "text/plain")}
                  >
                    Tarayıcıdan İndir
                  </button>
                </div>
              </div>
            )}
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
              <input
                type="file"
                accept=".obj,text/plain"
                style={{ fontSize: "var(--fs-xs)" }}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (!f) return;
                  void f.text().then((t) => setObjText(t));
                }}
              />
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !objText}
                onClick={() => void doObjImport(false)}
              >
                Önizle
              </button>
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !editable || !objText}
                title="Topoloji aynıysa yalnız köşe konumlarını içe alır (tek geri alınabilir adım)"
                onClick={() => void doObjImport(true)}
              >
                İçe Al (yalnız köşe)
              </button>
            </div>
            <textarea
              value={objText}
              onChange={(e) => setObjText(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
              placeholder="OBJ metnini buraya yapıştırın (v / f satırları)"
              style={{ ...INPUT, height: 60, fontFamily: "monospace", padding: 4 }}
            />
            {objResult && <div style={{ color: "var(--muted)" }}>{objResult}</div>}
          </div>
        </>
      )}

      <div style={{ ...PANEL }}>
        <strong>Heightmap (16-bit gri PNG + JSON)</strong>
        {!hasElevation && (
          <div style={{ color: "var(--muted)" }}>
            Bu sahnede yükseklik katmanı yok (ground_elevation); heightmap içe/dışa aktarma kapalı.
          </div>
        )}
        {hasElevation && (
          <>
            <div style={{ color: "var(--muted)" }}>
              Izgara: {terrainWidth}×{terrainHeight}. PNG satır 0 = üst (kuzey); JSON minHeight/maxHeight ile
              kayıpsız ölçek (16-bit kuantizasyon). İçe aktarma tüm yükseklik katmanını değiştirir ve açık onay ister.
            </div>
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
              <button type="button" className={BTN} style={TINY} disabled={busy} onClick={() => void doHmExport(false)}>
                Heightmap Dışa Aktar
              </button>
              <input
                type="text"
                placeholder="İsteğe bağlı hedef yol (…/heightmap.png)"
                value={hmDest}
                onChange={(e) => setHmDest(e.target.value)}
                onKeyDown={(e) => e.stopPropagation()}
                style={{ ...INPUT, flex: 1, minWidth: 160 }}
              />
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !hmDest.trim()}
                onClick={() => void doHmExport(true)}
              >
                Diske Aktar (PNG+JSON)
              </button>
            </div>
            {hmExport && (
              <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  onClick={() => downloadB64("heightmap.png", hmExport.pngB64, "image/png")}
                >
                  PNG İndir
                </button>
                <button
                  type="button"
                  className={BTN}
                  style={TINY}
                  onClick={() => downloadText("heightmap.json", hmExport.metaJson, "application/json")}
                >
                  JSON İndir
                </button>
              </div>
            )}
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
              <label style={{ fontSize: "var(--fs-xs)" }}>
                PNG:{" "}
                <input
                  type="file"
                  accept="image/png,.png"
                  style={{ fontSize: "var(--fs-xs)" }}
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    if (!f) return;
                    setHmPngName(f.name);
                    const reader = new FileReader();
                    reader.onload = () => {
                      const s = typeof reader.result === "string" ? reader.result : "";
                      const idx = s.indexOf("base64,");
                      setHmPngB64(idx >= 0 ? s.slice(idx + 7) : null);
                    };
                    reader.readAsDataURL(f);
                  }}
                />
              </label>
              <label style={{ fontSize: "var(--fs-xs)" }}>
                JSON:{" "}
                <input
                  type="file"
                  accept="application/json,.json"
                  style={{ fontSize: "var(--fs-xs)" }}
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    if (!f) return;
                    void f.text().then((t) => setHmMeta(t));
                  }}
                />
              </label>
            </div>
            <textarea
              value={hmMeta}
              onChange={(e) => setHmMeta(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
              placeholder="heightmap.json içeriği (minHeight, maxHeight, width, height)"
              style={{ ...INPUT, height: 54, fontFamily: "monospace", padding: 4 }}
            />
            <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !hmPngB64 || !hmMeta.trim()}
                onClick={() => void doHmImport(false)}
              >
                Önizle
              </button>
              <button
                type="button"
                className={BTN}
                style={TINY}
                disabled={busy || !editable || !hmPngB64 || !hmMeta.trim()}
                onClick={() => void doHmImport(true)}
              >
                Uygula (onaylı)
              </button>
              {hmPngName && <span style={{ color: "var(--muted)" }}>PNG: {hmPngName}</span>}
            </div>
            {hmResult && <div style={{ color: "var(--muted)" }}>{hmResult}</div>}
          </>
        )}
      </div>

      <div style={{ ...PANEL }}>
        <strong>Prefab (seçili nesneler)</strong>
        <div style={{ color: "var(--muted)" }}>
          Nesneler modunda seçilen {selectedObjectIds.length} nesne göreli konum/dönüş/ölçek/etiketle portable JSON
          olur (opaque unk yazılmaz; hedef sahnenin kendi unk değeri uygulanır). Yerleştirme tek geri alınabilir adımdır.
        </div>
        <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
          <input
            type="text"
            value={prefabName}
            onChange={(e) => setPrefabName(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            title="Prefab adı"
            style={{ ...INPUT, width: 110 }}
          />
          <button
            type="button"
            className={BTN}
            style={TINY}
            disabled={busy || selectedObjectIds.length === 0}
            onClick={() => void doPrefabExport(false)}
          >
            Prefab Dışa Aktar
          </button>
          <input
            type="text"
            placeholder="İsteğe bağlı hedef yol (…/prefab.json)"
            value={prefabDest}
            onChange={(e) => setPrefabDest(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            style={{ ...INPUT, flex: 1, minWidth: 150 }}
          />
          <button
            type="button"
            className={BTN}
            style={TINY}
            disabled={busy || selectedObjectIds.length === 0 || !prefabDest.trim()}
            onClick={() => void doPrefabExport(true)}
          >
            Diske Aktar
          </button>
        </div>
        <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
          <strong>Yerleştir (X/Y/Z)</strong>
          {AXES.map((axis, k) => (
            <label key={axis} style={{ display: "inline-flex", alignItems: "center", gap: 3 }}>
              {axis}
              <input
                type="text"
                inputMode="decimal"
                value={prefabAt[k]!}
                onChange={(e) => {
                  const next: [string, string, string] = [prefabAt[0], prefabAt[1], prefabAt[2]];
                  next[k] = e.target.value;
                  setPrefabAt(next);
                }}
                onKeyDown={(e) => e.stopPropagation()}
                style={{ ...INPUT, width: 56 }}
              />
            </label>
          ))}
          <input
            type="file"
            accept="application/json,.json"
            style={{ fontSize: "var(--fs-xs)" }}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (!f) return;
              void f.text().then((t) => setPrefabText(t));
            }}
          />
          <button
            type="button"
            className={BTN}
            style={TINY}
            disabled={busy || !editable || !prefabText.trim()}
            onClick={() => void doPrefabApply()}
          >
            Prefab Yerleştir
          </button>
        </div>
        <textarea
          value={prefabText}
          onChange={(e) => setPrefabText(e.target.value)}
          onKeyDown={(e) => e.stopPropagation()}
          placeholder="uw-prefab/1 JSON (dışa aktarılan ya da yapıştırılan)"
          style={{ ...INPUT, height: 70, fontFamily: "monospace", padding: 4 }}
        />
        {prefabOut && <div style={{ color: "var(--muted)" }}>{prefabOut}</div>}
      </div>

      {editable && (
        <div style={{ ...PANEL }}>
          <strong>Toplu arazi kaydırma (tüm yükseklik katmanı)</strong>
          <div style={{ color: "var(--muted)" }}>
            Tüm yükseklik hücrelerini güvenli sınır (−1000…+1000 m) içinde eşit kaydırır; tek geri alınabilir adım.
          </div>
          <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
            Δ yükseklik (m)
            <input
              type="text"
              inputMode="decimal"
              value={dz}
              onChange={(e) => setDz(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
              style={{ ...INPUT, width: 64 }}
            />
            <button
              type="button"
              className={BTN}
              style={TINY}
              disabled={busy || !capabilities.editTerrainElevation}
              onClick={() =>
                void runGuarded(async () => {
                  const amount = Number(dz.replace(",", "."));
                  if (!Number.isFinite(amount) || amount === 0) {
                    onStatus("Arazi kaydırması için sıfır olmayan sayısal değer girin.", "warn");
                    return;
                  }
                  await apply({ kind: "terrainOffset", amount });
                  onStatus(`Arazi ${amount > 0 ? "+" : ""}${amount} m kaydırıldı.`, "ok");
                })
              }
            >
              Tüm Araziyi Kaydır
            </button>
          </label>
        </div>
      )}
    </div>
  );
}
