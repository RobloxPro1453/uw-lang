// "Sahneler & Proplar" workspace (S19a, read-only): record <-> `.sco`
// mapping, virtualized scene/prop/`.sco` lists, explicit `truncated`
// warnings, record summaries with context-carrying actions, and the opened
// scene document. In HTTP/browser mode a synthetic read-only demo is shown.

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  RefreshCw,
  Play,
  Table as TableIcon,
  FileCode2,
  Box,
  Info,
} from "lucide-react";
import {
  api,
  inTauri,
  type SceneIndexEntry,
  type SceneIndexResult,
  type SceneOpenResult,
  type ScenePreviewResult,
  type SceneScoEntry,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../../api";
import { useStudio } from "../../../store";
import VirtualList from "./VirtualList";
import SceneDocument from "./SceneDocument";
import SceneEditModeBridge from "./SceneEditModeBridge";
import { sceneDemoOpen, sceneDemoPreview } from "./demo";

type TabMode = "scenes" | "props" | "sco";

interface OpenedScene {
  open: SceneOpenResult;
  preview: ScenePreviewResult;
  entry?: SceneIndexEntry | null;
  record?: TableRecord | null;
  demo?: boolean;
}

interface Props {
  params?: Record<string, unknown>;
}

function recordKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

function meshNameOf(record: TableRecord): string | null {
  const field = record.fields.find((f) => f.name === "mesh_name");
  if (!field) return null;
  if (typeof field.value === "string" && field.value.trim()) return field.value.trim();
  const text = field.text.trim().replace(/^["']|["']$/g, "");
  return text || null;
}

function valueShort(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "string") return v;
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  try {
    const s = JSON.stringify(v);
    return s.length > 120 ? `${s.slice(0, 117)}...` : s;
  } catch {
    return "";
  }
}

function statusLabel(status: string): { text: string; color: string } {
  switch (status) {
    case "ok":
      return { text: "dosya var", color: "var(--ok, #7ec699)" };
    case "missing_file":
      return { text: "kayıt var, dosya yok", color: "var(--error, #e06c75)" };
    case "override_missing":
      return { text: "override — proje dosyası yok", color: "var(--warning, #d9a441)" };
    default:
      return { text: status, color: "var(--muted)" };
  }
}

function detectBadge(detect: string, version: number | null): string {
  switch (detect) {
    case "v0":
      return "v0 (eski)";
    case "v2":
      return "v2";
    case "v3":
      return "v3";
    case "v4":
      return "v4";
    case "not_sco":
      return "SCO değil";
    case "malformed":
      return "bozuk";
    case "unreadable":
      return "okunamadı";
    default:
      return version !== null ? `v${version}` : detect;
  }
}

function fmtBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0 B";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

function deriveSceneIdFromFile(fileName: string): string {
  const stem = fileName.replace(/\.sco$/i, "").replace(/^scn_/i, "");
  return /^[a-z0-9_]+$/.test(stem) ? stem : "";
}

export default function SceneWorkspace({ params }: Props) {
  const { workspace, openEditor, openPanel } = useStudio();
  const demo = !inTauri;
  const [tab, setTab] = useState<TabMode>("scenes");
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [indexResult, setIndexResult] = useState<SceneIndexResult | null>(null);
  const [scenesResult, setScenesResult] = useState<TableProjectRecordsResult | null>(null);
  const [propsResult, setPropsResult] = useState<TableProjectRecordsResult | null>(null);
  const [selectedSceneId, setSelectedSceneId] = useState<string | null>(null);
  const [selectedPropKey, setSelectedPropKey] = useState<string | null>(null);
  const [selectedScoRel, setSelectedScoRel] = useState<string | null>(null);
  const [opened, setOpened] = useState<OpenedScene | null>(null);
  const openedRef = useRef<OpenedScene | null>(null);
  openedRef.current = opened;
  const [openLoading, setOpenLoading] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);
  const [bridge, setBridge] = useState<{
    sceneId: string;
    sourceRel?: string | null;
    detect?: string | null;
    version?: number | null;
  } | null>(null);
  const runRef = useRef(0);
  const openReqRef = useRef(0);
  const paramHandledRef = useRef<string | null>(null);

  const demoOpened = useMemo<OpenedScene | null>(() => {
    if (!demo) return null;
    return { open: sceneDemoOpen(), preview: sceneDemoPreview(), demo: true };
  }, [demo]);

  const closeCurrentDoc = useCallback(() => {
    const cur = openedRef.current;
    if (cur && !cur.demo && inTauri) {
      void api.sceneClose(cur.open.docId).catch(() => undefined);
    }
  }, []);

  // Close the cached backend document when the workspace surface unmounts.
  useEffect(() => {
    return () => {
      closeCurrentDoc();
    };
  }, [closeCurrentDoc]);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    try {
      const [idx, scenes, props] = await Promise.all([
        api.sceneIndex(workspace),
        api.tableProjectRecords(workspace, "scenes"),
        api.tableProjectRecords(workspace, "scene_props"),
      ]);
      if (stale()) return;
      setIndexResult(idx);
      setScenesResult(scenes);
      setPropsResult(props);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    if (demo) return;
    setIndexResult(null);
    setScenesResult(null);
    setPropsResult(null);
    setSelectedSceneId(null);
    setSelectedPropKey(null);
    setSelectedScoRel(null);
    setFilter("");
    setError(null);
    setOpenError(null);
    closeCurrentDoc();
    setOpened(null);
    paramHandledRef.current = null;
    void load();
    return () => {
      runRef.current += 1;
      openReqRef.current += 1;
    };
  }, [workspace, demo, load, closeCurrentDoc]);

  const sceneRecords = useMemo(() => scenesResult?.tables.scenes ?? [], [scenesResult]);
  const propRecords = useMemo(() => propsResult?.tables.scene_props ?? [], [propsResult]);
  const indexScenes = useMemo(() => indexResult?.scenes ?? [], [indexResult]);
  const recordById = useMemo(() => {
    const m = new Map<string, TableRecord>();
    for (const r of sceneRecords) m.set(r.id, r);
    return m;
  }, [sceneRecords]);

  const matchedIndexEntry = useCallback(
    (sceneId: string): SceneIndexEntry | null =>
      indexScenes.find((s) => s.sceneId === sceneId) ?? null,
    [indexScenes],
  );

  const resolveWorkspacePath = (rel: string): string => {
    if (!workspace) return rel;
    const norm = rel.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    return /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
  };

  const openScene = useCallback(
    async (target: {
      entry?: SceneIndexEntry | null;
      sco?: SceneScoEntry | null;
      sceneId?: string | null;
      relPath?: string | null;
    }) => {
      if (!inTauri || !workspace) return;
      const run = ++openReqRef.current;
      const stale = () => openReqRef.current !== run;
      closeCurrentDoc();
      setOpened(null);
      setOpenError(null);
      setOpenLoading(true);
      let openedDocId: string | null = null;
      try {
        let dto: SceneOpenResult;
        if (target.entry) {
          if (!target.entry.hasSource) {
            throw new Error(
              `${target.entry.sourceRel} bulunamadı (kayıt var, dosya yok — derleme hata verir; İçe Al/oluşturma sonraki dilimde).`,
            );
          }
          dto = await api.sceneOpen(workspace, { sceneId: target.entry.sceneId });
        } else if (target.sco) {
          dto = await api.sceneOpen(workspace, { relPath: target.sco.relPath });
        } else if (target.sceneId) {
          dto = await api.sceneOpen(workspace, { sceneId: target.sceneId });
        } else if (target.relPath) {
          dto = await api.sceneOpen(workspace, { relPath: target.relPath });
        } else {
          throw new Error("Açılacak sahne belirtilmedi.");
        }
        openedDocId = dto.docId;
        if (stale()) {
          void api.sceneClose(dto.docId).catch(() => undefined);
          return;
        }
        const preview = await api.scenePreview(dto.docId);
        if (stale()) {
          void api.sceneClose(dto.docId).catch(() => undefined);
          return;
        }
        const sceneId = target.entry?.sceneId ?? target.sceneId ?? deriveSceneIdFromFile(dto.fileName);
        setOpened({
          open: dto,
          preview,
          entry: target.entry ?? matchedIndexEntry(sceneId),
          record: recordById.get(sceneId) ?? null,
        });
      } catch (e: unknown) {
        if (openedDocId) void api.sceneClose(openedDocId).catch(() => undefined);
        if (!stale()) {
          const msg = e instanceof Error ? e.message : String(e);
          setOpenError(
            msg.startsWith("SCENE_FILE_MISSING:")
              ? `Dosya bulunamadı: ${msg.replace(/^SCENE_FILE_MISSING:\s*/, "")}`
              : msg,
          );
        }
      } finally {
        if (!stale()) setOpenLoading(false);
      }
    },
    [workspace, closeCurrentDoc, matchedIndexEntry, recordById],
  );

  const closeOpened = useCallback(() => {
    openReqRef.current += 1;
    closeCurrentDoc();
    setOpened(null);
    setOpenError(null);
    setOpenLoading(false);
  }, [closeCurrentDoc]);

  const reloadOpened = useCallback(async () => {
    const cur = openedRef.current;
    if (!cur || cur.demo) return;
    if (cur.entry) {
      await openScene({ entry: cur.entry, sceneId: cur.entry.sceneId });
    } else {
      await openScene({ relPath: cur.open.relPath });
    }
    void load();
  }, [openScene, load]);

  // Honour `map` panel params { sceneId? } once per value (deep link / transition).
  useEffect(() => {
    if (demo || !indexResult) return;
    const sceneParam = params?.sceneId;
    if (typeof sceneParam !== "string" || !sceneParam) return;
    if (paramHandledRef.current === `scene:${sceneParam}`) return;
    paramHandledRef.current = `scene:${sceneParam}`;
    const entry = indexResult.scenes.find((s) => s.sceneId === sceneParam);
    setTab("scenes");
    setSelectedSceneId(sceneParam);
    if (entry && entry.hasSource) {
      void openScene({ entry, sceneId: sceneParam });
    }
  }, [params?.sceneId, indexResult, demo, openScene]);

  useEffect(() => {
    if (demo || !indexResult || !propsResult) return;
    const propParam = params?.propId;
    if (typeof propParam !== "string" || !propParam) return;
    if (paramHandledRef.current === `prop:${propParam}`) return;
    paramHandledRef.current = `prop:${propParam}`;
    const rec = propRecords.find((r) => r.id === propParam);
    setTab("props");
    if (rec) setSelectedPropKey(recordKey(rec));
  }, [params?.propId, indexResult, propsResult, propRecords, demo]);

  // Auto-select first visible row per tab when nothing is selected.
  useEffect(() => {
    if (tab === "scenes" && !selectedSceneId && indexScenes.length > 0) {
      setSelectedSceneId(indexScenes[0]!.sceneId);
    }
  }, [tab, selectedSceneId, indexScenes]);
  useEffect(() => {
    if (tab === "props" && !selectedPropKey && propRecords.length > 0) {
      setSelectedPropKey(recordKey(propRecords[0]!));
    }
  }, [tab, selectedPropKey, propRecords]);

  const allScos = useMemo(() => {
    if (!indexResult) return [] as SceneScoEntry[];
    const fromScenes: SceneScoEntry[] = [];
    for (const s of indexResult.scenes) {
      if (s.sco) fromScenes.push(s.sco);
    }
    return [...fromScenes, ...indexResult.orphanScos].sort((a, b) =>
      a.relPath.localeCompare(b.relPath),
    );
  }, [indexResult]);

  const needle = filter.trim().toLowerCase();
  const filteredScenes = useMemo(
    () =>
      indexScenes.filter((s) => {
        if (!needle) return true;
        const rec = recordById.get(s.sceneId);
        const hay = [
          s.sceneId,
          s.sourceRel,
          s.status,
          s.meshName ?? "",
          s.terrainCode ?? "",
          rec?.file ?? s.recordFile,
          ...(rec?.fields.map((f) => `${f.name} ${valueShort(f.value)}`) ?? []),
        ]
          .join(" ")
          .toLowerCase();
        return hay.includes(needle);
      }),
    [indexScenes, needle, recordById],
  );
  const filteredProps = useMemo(
    () =>
      propRecords.filter((r) => {
        if (!needle) return true;
        const hay = [
          r.id,
          r.file,
          meshNameOf(r) ?? "",
          ...r.fields.map((f) => `${f.name} ${valueShort(f.value)}`),
        ]
          .join(" ")
          .toLowerCase();
        return hay.includes(needle);
      }),
    [propRecords, needle],
  );
  const filteredScos = useMemo(
    () =>
      allScos.filter((s) => {
        if (!needle) return true;
        return [
          s.relPath,
          s.fileName,
          s.detect,
          s.ownerSceneId ?? "",
          s.orphan ? "sahipsiz orphan" : "kayıtlı",
        ]
          .join(" ")
          .toLowerCase()
          .includes(needle);
      }),
    [allScos, needle],
  );

  const selectedScene = selectedSceneId ? matchedIndexEntry(selectedSceneId) : null;
  const selectedSceneRecord = selectedScene
    ? recordById.get(selectedScene.sceneId) ?? null
    : selectedSceneId
      ? recordById.get(selectedSceneId) ?? null
      : null;
  const selectedProp = selectedPropKey
    ? propRecords.find((r) => recordKey(r) === selectedPropKey) ?? null
    : null;
  const selectedSco = selectedScoRel
    ? allScos.find((s) => s.relPath === selectedScoRel) ?? null
    : null;

  const truncated =
    (indexResult?.truncated ?? false) ||
    (scenesResult?.truncated ?? false) ||
    (propsResult?.truncated ?? false);
  const loaded = indexResult !== null && scenesResult !== null && propsResult !== null;

  if (demo) {
    return (
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          height: "100%",
          minHeight: 0,
          minWidth: 0,
        }}
      >
        <div className="uw-banner" style={{ margin: "6px 10px", fontSize: "var(--fs-md)", flexShrink: 0 }}>
          <Info size={13} /> Salt okur demo — masaüstü uygulamasında proje dosyaları açılır.
          Aşağıdaki sahne sentetik örnek veridir; hiçbir dosyaya yazılmaz.
        </div>
        <div style={{ flex: 1, minHeight: 0 }}>
          {demoOpened && (
            <SceneDocument
              workspace={null}
              open={demoOpened.open}
              preview={demoOpened.preview}
              demo
              record={null}
              indexEntry={null}
            />
          )}
        </div>
      </div>
    );
  }

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        minWidth: 0,
      }}
    >
      {/* Toolbar */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "5px 8px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
          flexWrap: "wrap",
        }}
      >
        <button
          type="button"
          className={`uw-pill ${tab === "scenes" ? "active" : ""}`}
          onClick={() => setTab("scenes")}
        >
          Sahneler <span className="uw-num">({sceneRecords.length})</span>
        </button>
        <button
          type="button"
          className={`uw-pill ${tab === "props" ? "active" : ""}`}
          onClick={() => setTab("props")}
        >
          Proplar <span className="uw-num">({propRecords.length})</span>
        </button>
        <button
          type="button"
          className={`uw-pill ${tab === "sco" ? "active" : ""}`}
          onClick={() => setTab("sco")}
        >
          .sco Dosyaları <span className="uw-num">({allScos.length})</span>
        </button>
        <div className="uw-search" style={{ width: 230, height: 24 }}>
          <input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder={
              tab === "sco"
                ? ".sco adı, yol, sürüm ara…"
                : tab === "props"
                  ? "Prop id veya mesh ara…"
                  : "Sahne id, mesh, alan ara…"
            }
          />
        </div>
        <span style={{ flex: 1 }} />
        {indexResult && (
          <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
            {indexResult.scannedScoFiles} .sco tarandı
          </span>
        )}
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!workspace || loading}
          onClick={() => void load()}
        >
          <RefreshCw size={12} /> Yenile
        </button>
      </div>

      {truncated && (
        <div
          className="uw-banner"
          style={{
            margin: "6px 8px 0",
            fontSize: "var(--fs-sm)",
            flexShrink: 0,
            borderColor: "var(--warning, #d9a441)",
            display: "flex",
            gap: 6,
            alignItems: "flex-start",
          }}
        >
          <AlertTriangle size={13} style={{ flexShrink: 0, marginTop: 1 }} />
          <span>
            <strong>Liste kısaltıldı:</strong> tarama sınırına ulaşıldı
            {indexResult ? ` (${indexResult.scanLimit} .sco / derinlik 16)` : ""}; tüm dosya ve
            kayıtlar listelenmemiş olabilir. Aramayı daraltın ya da klasörü bölerek açın.
          </span>
        </div>
      )}
      {indexResult && indexResult.scanErrors.length > 0 && (
        <div
          className="uw-banner"
          style={{ margin: "6px 8px 0", fontSize: "var(--fs-sm)", flexShrink: 0 }}
        >
          <AlertTriangle size={13} />
          <span>
            {indexResult.scanErrors.length} klasör/dosya okunamadı (ilk:{" "}
            <span className="mono">{indexResult.scanErrors[0]}</span>).
          </span>
        </div>
      )}

      {!workspace ? (
        <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
          Önce bir klasör açın.
        </div>
      ) : loading && !loaded ? (
        <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
          Sahne kayıtları ve .sco dosyaları taranıyor…
        </div>
      ) : error && !loaded ? (
        <div className="uw-banner uw-banner-error" style={{ margin: 12, fontSize: "var(--fs-md)" }}>
          Sahne listesi okunamadı: {error}
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
          {/* Left source list */}
          <div
            style={{
              width: opened ? 230 : 290,
              flexShrink: 0,
              borderRight: "1px solid var(--border)",
              display: "flex",
              flexDirection: "column",
              minHeight: 0,
              background: "var(--surface)",
            }}
          >
            {tab === "scenes" && (
              <VirtualList
                items={filteredScenes}
                rowHeight={56}
                keyOf={(s) => s.sceneId}
                empty={
                  <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                    {sceneRecords.length === 0
                      ? "Projede sahne kaydı yok. Kayıt Atölyesi'nde `new scene` oluşturun."
                      : "Eşleşen sahne kaydı yok."}
                  </div>
                }
                renderRow={(s) => {
                  const sel = selectedSceneId === s.sceneId && !opened;
                  const st = statusLabel(s.status);
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      className={`uw-list-row ${sel ? "selected" : ""}`}
                      style={{
                        height: 56,
                        padding: "4px 8px",
                        cursor: "pointer",
                        background: sel ? "rgba(79,195,247,0.14)" : "transparent",
                        display: "flex",
                        flexDirection: "column",
                        justifyContent: "center",
                        gap: 1,
                      }}
                      onClick={() => {
                        setSelectedSceneId(s.sceneId);
                        closeOpened();
                      }}
                      onDoubleClick={() => {
                        setSelectedSceneId(s.sceneId);
                        if (s.hasSource) void openScene({ entry: s, sceneId: s.sceneId });
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          setSelectedSceneId(s.sceneId);
                          closeOpened();
                        }
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                        <span
                          className="mono"
                          style={{
                            fontSize: "var(--fs-md)",
                            flex: 1,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {s.sceneId}
                        </span>
                        <span className="uw-badge" style={{ fontSize: "var(--fs-xs)", padding: "1px 4px" }}>
                          {s.recordMode}
                        </span>
                      </div>
                      <div style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)" }}>
                        <span style={{ color: st.color }}>{st.text}</span>
                        {s.sco && (
                          <span className="mono" style={{ color: "var(--faint)" }}>
                            {detectBadge(s.sco.detect, s.sco.version)} · {s.sco.objectCount} nesne
                          </span>
                        )}
                      </div>
                      {s.sco && s.sco.terrainLayers > 0 && (
                        <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                          AI {s.sco.aiVertices}/{s.sco.aiEdges}/{s.sco.aiFaces} · {s.sco.terrainLayers} kat.
                        </div>
                      )}
                    </div>
                  );
                }}
              />
            )}
            {tab === "props" && (
              <VirtualList
                items={filteredProps}
                rowHeight={42}
                keyOf={(r) => recordKey(r)}
                empty={
                  <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                    {propRecords.length === 0 ? "Projede scene_prop kaydı yok." : "Eşleşen prop yok."}
                  </div>
                }
                renderRow={(r) => {
                  const key = recordKey(r);
                  const sel = selectedPropKey === key && !opened;
                  const mesh = meshNameOf(r);
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      className={`uw-list-row ${sel ? "selected" : ""}`}
                      style={{
                        height: 42,
                        padding: "4px 8px",
                        cursor: "pointer",
                        background: sel ? "rgba(79,195,247,0.14)" : "transparent",
                      }}
                      onClick={() => {
                        setSelectedPropKey(key);
                        closeOpened();
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          setSelectedPropKey(key);
                          closeOpened();
                        }
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                        <span
                          className="mono"
                          style={{
                            fontSize: "var(--fs-md)",
                            flex: 1,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {r.id}
                        </span>
                        <span className="uw-badge" style={{ fontSize: "var(--fs-xs)", padding: "1px 4px" }}>
                          {r.mode}
                        </span>
                      </div>
                      <div
                        className="mono"
                        style={{
                          fontSize: "var(--fs-xs)",
                          color: "var(--faint)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {mesh ?? r.file}
                      </div>
                    </div>
                  );
                }}
              />
            )}
            {tab === "sco" && (
              <VirtualList
                items={filteredScos}
                rowHeight={48}
                keyOf={(s) => s.relPath}
                empty={
                  <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                    {allScos.length === 0 ? ".sco dosyası bulunamadı." : "Eşleşen .sco yok."}
                  </div>
                }
                renderRow={(s) => {
                  const sel = selectedScoRel === s.relPath && !opened;
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      className={`uw-list-row ${sel ? "selected" : ""}`}
                      style={{
                        height: 48,
                        padding: "4px 8px",
                        cursor: "pointer",
                        background: sel ? "rgba(79,195,247,0.14)" : "transparent",
                      }}
                      onClick={() => {
                        setSelectedScoRel(s.relPath);
                        closeOpened();
                      }}
                      onDoubleClick={() => void openScene({ sco: s })}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          setSelectedScoRel(s.relPath);
                          closeOpened();
                        }
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                        <span
                          className="mono"
                          style={{
                            fontSize: "var(--fs-sm)",
                            flex: 1,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {s.fileName}
                        </span>
                        <span
                          className="uw-badge"
                          style={{
                            fontSize: "var(--fs-xs)",
                            padding: "1px 4px",
                            color: s.orphan ? "var(--warning, #d9a441)" : undefined,
                          }}
                        >
                          {s.orphan ? "sahipsiz" : detectBadge(s.detect, s.version)}
                        </span>
                      </div>
                      <div
                        className="mono"
                        style={{
                          fontSize: "var(--fs-xs)",
                          color: "var(--faint)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {s.orphan ? `${detectBadge(s.detect, s.version)} · ` : ""}
                        {s.objectCount} nesne · {fmtBytes(s.size)}
                      </div>
                    </div>
                  );
                }}
              />
            )}
          </div>

          {/* Center / detail */}
          <div style={{ flex: 1, minWidth: 0, minHeight: 0, position: "relative" }}>
            {openLoading ? (
              <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                Sahne açılıyor ve önizleme hazırlanıyor…
                <div style={{ marginTop: 8 }}>
                  <button type="button" className="uw-btn uw-btn-sm" onClick={closeOpened}>
                    Vazgeç
                  </button>
                </div>
              </div>
            ) : opened ? (
              <SceneDocument
                workspace={workspace}
                open={opened.open}
                preview={opened.preview}
                record={opened.record ?? null}
                indexEntry={opened.entry ?? null}
                propRecords={propRecords}
                onBack={closeOpened}
                onReload={reloadOpened}
                onSaved={() => void load()}
              />
            ) : openError ? (
              <div style={{ padding: 16 }}>
                <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-md)", whiteSpace: "pre-wrap" }}>
                  Sahne açılamadı: {openError}
                </div>
                <div style={{ marginTop: 10 }}>
                  <button type="button" className="uw-btn uw-btn-sm" onClick={() => setOpenError(null)}>
                    Kapat
                  </button>
                </div>
              </div>
            ) : tab === "scenes" ? (
              <SceneSummary
                entry={selectedScene}
                record={selectedSceneRecord}
                onOpen={() => selectedScene && void openScene({ entry: selectedScene, sceneId: selectedScene.sceneId })}
                onBridge={() =>
                  selectedScene &&
                  setBridge({
                    sceneId: selectedScene.sceneId,
                    sourceRel: selectedScene.sourceRel,
                    detect: selectedScene.sco?.detect ?? null,
                    version: selectedScene.sco?.version ?? null,
                  })
                }
                onTable={() => {
                  if (!selectedSceneRecord) return;
                  openPanel("tables", {
                    title: "Tablo Editörü",
                    params: {
                      table: "scenes",
                      id: selectedSceneRecord.id,
                      file: selectedSceneRecord.file,
                      mode: selectedSceneRecord.mode,
                      kind: selectedSceneRecord.kind,
                    },
                  });
                }}
                onSource={() => {
                  if (!selectedSceneRecord) return;
                  openEditor(
                    resolveWorkspacePath(selectedSceneRecord.file),
                    selectedSceneRecord.line > 0 ? selectedSceneRecord.line : undefined,
                  );
                }}
                onOpenSettingsDoc={() => {
                  // Scene settings modal lives inside an open document; open first.
                  if (selectedScene?.hasSource) {
                    void openScene({ entry: selectedScene, sceneId: selectedScene.sceneId });
                  }
                }}
              />
            ) : tab === "props" ? (
              <RecordSummary
                record={selectedProp}
                tableLabel="scene_props"
                onTable={() => {
                  if (!selectedProp) return;
                  openPanel("tables", {
                    title: "Tablo Editörü",
                    params: {
                      table: "scene_props",
                      id: selectedProp.id,
                      file: selectedProp.file,
                      mode: selectedProp.mode,
                      kind: selectedProp.kind,
                    },
                  });
                }}
                onSource={() => {
                  if (!selectedProp) return;
                  openEditor(
                    resolveWorkspacePath(selectedProp.file),
                    selectedProp.line > 0 ? selectedProp.line : undefined,
                  );
                }}
                hint="Sahne yerleşimleri `.sco` dosyalarındadır; prop'un sahnedeki kullanımı sayısal tablo id'siyle bulunur. .sco sekmesinden bir sahne açıp 3B inceleyebilirsiniz."
              />
            ) : (
              <ScoSummary
                sco={selectedSco}
                ownerRecord={
                  selectedSco?.ownerSceneId ? recordById.get(selectedSco.ownerSceneId) ?? null : null
                }
                onOpen={() => selectedSco && void openScene({ sco: selectedSco })}
                onBridge={() => {
                  if (!selectedSco) return;
                  const sid = selectedSco.ownerSceneId ?? deriveSceneIdFromFile(selectedSco.fileName);
                  if (!sid) return;
                  setBridge({
                    sceneId: sid,
                    sourceRel: selectedSco.relPath,
                    detect: selectedSco.detect,
                    version: selectedSco.version,
                  });
                }}
                onTable={() => {
                  const rec = selectedSco?.ownerSceneId
                    ? recordById.get(selectedSco.ownerSceneId) ?? null
                    : null;
                  if (!rec) return;
                  openPanel("tables", {
                    title: "Tablo Editörü",
                    params: {
                      table: "scenes",
                      id: rec.id,
                      file: rec.file,
                      mode: rec.mode,
                      kind: rec.kind,
                    },
                  });
                }}
                onSource={() => {
                  const rec = selectedSco?.ownerSceneId
                    ? recordById.get(selectedSco.ownerSceneId) ?? null
                    : null;
                  if (!rec) return;
                  openEditor(
                    resolveWorkspacePath(rec.file),
                    rec.line > 0 ? rec.line : undefined,
                  );
                }}
                canBridge={
                  !!selectedSco &&
                  !!(selectedSco.ownerSceneId ?? deriveSceneIdFromFile(selectedSco.fileName))
                }
              />
            )}
          </div>
        </div>
      )}

      {bridge && (
        <SceneEditModeBridge
          sceneId={bridge.sceneId}
          sourceRel={bridge.sourceRel}
          workspace={workspace}
          detect={bridge.detect}
          version={bridge.version}
          onClose={() => setBridge(null)}
          onAdopted={async () => {
            await load();
          }}
        />
      )}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Summary panes (record side)
// ---------------------------------------------------------------------------

function FieldsTable({ record }: { record: TableRecord }) {
  return (
    <table className="uw-table" style={{ fontSize: "var(--fs-md)" }}>
      <thead>
        <tr>
          <th style={{ width: 210 }}>Alan</th>
          <th style={{ width: 130 }}>Tip</th>
          <th>Değer</th>
        </tr>
      </thead>
      <tbody>
        {record.fields.map((f) => (
          <tr key={f.name}>
            <td className="mono" style={{ color: f.written ? "var(--text-strong)" : "var(--muted)" }}>
              {f.name}
            </td>
            <td className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
              {f.ty}
            </td>
            <td
              className="mono"
              style={{
                color: f.written ? "var(--text-strong)" : "var(--muted)",
                wordBreak: "break-word",
                userSelect: "text",
              }}
            >
              {f.text || valueShort(f.value) || "-"}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function SummaryShell({
  children,
  actions,
}: {
  children: ReactNode;
  actions: ReactNode;
}) {
  return (
    <div
      className="uw-pane-detail"
      style={{ height: "100%", minHeight: 0, display: "flex", flexDirection: "column" }}
    >
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          flexWrap: "wrap",
        }}
      >
        {actions}
      </div>
      <div className="uw-scroll" style={{ flex: 1, minHeight: 0 }}>
        {children}
      </div>
    </div>
  );
}

function SceneSummary({
  entry,
  record,
  onOpen,
  onBridge,
  onTable,
  onSource,
}: {
  entry: SceneIndexEntry | null;
  record: TableRecord | null;
  onOpen: () => void;
  onBridge: () => void;
  onTable: () => void;
  onSource: () => void;
  onOpenSettingsDoc?: () => void;
}) {
  if (!entry && !record) {
    return (
      <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Soldan bir sahne kaydı seçin.
      </div>
    );
  }
  const id = entry?.sceneId ?? record?.id ?? "";
  const st = statusLabel(entry?.status ?? "");
  const sco = entry?.sco ?? null;
  return (
    <SummaryShell
      actions={
        <>
          <span className="uw-heading" style={{ fontSize: "var(--fs-md)" }}>
            <span className="mono">{id}</span>
          </span>
          {record && <span className="uw-badge">{record.mode}</span>}
          {record?.like && <span className="uw-badge">like {record.like}</span>}
          <span style={{ flex: 1 }} />
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={!entry?.hasSource}
            onClick={onOpen}
            title={
              !entry?.hasSource
                ? "Kayıt var, dosya yok — önce İçe Al ya da Edit Mode'da oluştur (sonraki dilim)"
                : "Sahneyi 3B önizlemede aç (salt okur)"
            }
          >
            <Box size={12} /> Sahneyi 3B Aç
          </button>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onBridge}>
            <Play size={12} /> Oyunda Dene (Edit Mode)
          </button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={!record} onClick={onTable}>
            <TableIcon size={12} /> Tabloda Düzenle
          </button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={!record} onClick={onSource}>
            <FileCode2 size={12} /> Kodu Aç
          </button>
        </>
      }
    >
      <div style={{ padding: "10px 14px", display: "flex", flexDirection: "column", gap: 10 }}>
        {record && (
          <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
            {record.file}:{record.line}
            {record.error ? " · kayıt doğrulama hatası var" : ""}
          </div>
        )}
        {record?.error && (
          <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-md)", whiteSpace: "pre-wrap" }}>
            {record.error}
          </div>
        )}

        <div
          style={{
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "8px 10px",
            fontSize: "var(--fs-md)",
            display: "flex",
            flexDirection: "column",
            gap: 4,
          }}
        >
          <div style={{ fontWeight: 600 }}>Kayıt ↔ .sco eşlemesi</div>
          <div style={{ display: "grid", gridTemplateColumns: "150px 1fr", gap: "3px 10px" }}>
            <span style={{ color: "var(--muted)" }}>Beklenen kaynak</span>
            <span className="mono">{entry?.sourceRel ?? `assets/scenes/${id}.sco`}</span>
            <span style={{ color: "var(--muted)" }}>Durum</span>
            <span style={{ color: st.color }}>{st.text}</span>
            {entry?.status === "missing_file" && (
              <>
                <span style={{ color: "var(--muted)" }}>Ne yapmalı</span>
                <span>
                  Kayıt var, dosya yok: derleme hata verir. Bu dilim salt okur; gerçek `.sco`
                  dosyasını Edit Mode'dan üretip <span className="mono">assets/scenes/{id}.sco</span>{" "}
                  yoluna koyun (İçe Al sonraki dilimde).
                </span>
              </>
            )}
            {entry?.status === "override_missing" && (
              <>
                <span style={{ color: "var(--muted)" }}>Not</span>
                <span>
                  `override scene` kaydı yalnız kayıt alanlarını değiştirir; projede{" "}
                  <span className="mono">assets/scenes/{id}.sco</span> yoksa derleyici kopyalama
                  yapmaz. Dosya eklenene kadar 3B önizleme kapalıdır.
                </span>
              </>
            )}
            {sco && (
              <>
                <span style={{ color: "var(--muted)" }}>.sco özeti</span>
                <span className="mono">
                  {detectBadge(sco.detect, sco.version)} · {fmtBytes(sco.size)} · {sco.objectCount}{" "}
                  nesne
                  {sco.error ? ` · ${sco.error}` : ""}
                </span>
                <span style={{ color: "var(--muted)" }}>AI / zemin</span>
                <span className="mono">
                  AI {sco.aiVertices}/{sco.aiEdges}/{sco.aiFaces} · zemin{" "}
                  {sco.terrainLayers > 0
                    ? `${sco.terrainWidth ?? "?"}×${sco.terrainHeight ?? "?"} · ${sco.terrainLayers} katman`
                    : "yok"}
                </span>
                {sco.sha256 && (
                  <>
                    <span style={{ color: "var(--muted)" }}>SHA-256</span>
                    <span className="mono" style={{ wordBreak: "break-all" }}>
                      {sco.sha256}
                    </span>
                  </>
                )}
              </>
            )}
          </div>
        </div>

        {record ? (
          <div>
            <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, marginBottom: 4 }}>
              Kayıt alanları (salt okur)
            </div>
            <FieldsTable record={record} />
          </div>
        ) : (
          <div className="uw-banner" style={{ fontSize: "var(--fs-md)" }}>
            Bu `.sco` sahipsiz ya da eşleşen kayıt okunamadı. Sahipsiz dosyalar derlemede kopyalanmaz
            ve <span className="mono">unused</span> uyarısı alır.
          </div>
        )}
      </div>
    </SummaryShell>
  );
}

function RecordSummary({
  record,
  tableLabel,
  onTable,
  onSource,
  hint,
}: {
  record: TableRecord | null;
  tableLabel: string;
  onTable: () => void;
  onSource: () => void;
  hint: string;
}) {
  if (!record) {
    return (
      <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Soldan bir kayıt seçin.
      </div>
    );
  }
  const mesh = meshNameOf(record);
  return (
    <SummaryShell
      actions={
        <>
          <span className="uw-heading" style={{ fontSize: "var(--fs-md)", fontFamily: "monospace" }}>
            {record.id}
          </span>
          <span className="uw-badge">{record.mode}</span>
          {record.like && <span className="uw-badge">like {record.like}</span>}
          <span className="uw-badge" style={{ opacity: 0.75 }}>
            {tableLabel}
          </span>
          <span style={{ flex: 1 }} />
          <button type="button" className="uw-btn uw-btn-sm" onClick={onTable}>
            <TableIcon size={12} /> Tabloda Düzenle
          </button>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onSource}>
            <FileCode2 size={12} /> Kodu Aç
          </button>
        </>
      }
    >
      <div style={{ padding: "10px 14px", display: "flex", flexDirection: "column", gap: 10 }}>
        <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          {record.file}:{record.line}
          {mesh ? ` · mesh: ${mesh}` : ""}
        </div>
        {record.error && (
          <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-md)", whiteSpace: "pre-wrap" }}>
            {record.error}
          </div>
        )}
        <div
          style={{
            fontSize: "var(--fs-sm)",
            color: "var(--muted)",
            border: "1px solid var(--border)",
            borderRadius: 5,
            padding: "6px 9px",
          }}
        >
          {hint}
        </div>
        <FieldsTable record={record} />
      </div>
    </SummaryShell>
  );
}

function ScoSummary({
  sco,
  ownerRecord,
  onOpen,
  onBridge,
  onTable,
  onSource,
  canBridge,
}: {
  sco: SceneScoEntry | null;
  ownerRecord: TableRecord | null;
  onOpen: () => void;
  onBridge: () => void;
  onTable: () => void;
  onSource: () => void;
  canBridge: boolean;
}) {
  if (!sco) {
    return (
      <div style={{ padding: 24, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Soldan bir `.sco` dosyası seçin.
      </div>
    );
  }
  return (
    <SummaryShell
      actions={
        <>
          <span className="uw-heading mono" style={{ fontSize: "var(--fs-md)" }}>
            {sco.fileName}
          </span>
          <span className="uw-badge">{detectBadge(sco.detect, sco.version)}</span>
          <span className="uw-badge" style={{ color: sco.orphan ? "var(--warning, #d9a441)" : undefined }}>
            {sco.orphan ? "sahipsiz" : "kayıtlı sahne"}
          </span>
          <span style={{ flex: 1 }} />
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={sco.detect === "unreadable"}
            onClick={onOpen}
          >
            <Box size={12} /> İncele / 3B Aç
          </button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={!canBridge} onClick={onBridge}>
            <Play size={12} /> Oyunda Dene (Edit Mode)
          </button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={!ownerRecord} onClick={onTable}>
            <TableIcon size={12} /> Tabloda Düzenle
          </button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={!ownerRecord} onClick={onSource}>
            <FileCode2 size={12} /> Kodu Aç
          </button>
        </>
      }
    >
      <div style={{ padding: "10px 14px", display: "flex", flexDirection: "column", gap: 10 }}>
        <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          {sco.relPath} · {fmtBytes(sco.size)}
          {sco.ownerSceneId ? ` · kayıt: ${sco.ownerSceneId}` : " · sahipsiz (unused)"}
        </div>
        {sco.error && (
          <div
            className="uw-banner"
            style={{
              fontSize: "var(--fs-md)",
              borderColor: sco.detect === "not_sco" || sco.detect === "malformed" ? "var(--warning, #d9a441)" : undefined,
            }}
          >
            {sco.error}
          </div>
        )}
        <div
          style={{
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "8px 10px",
            display: "grid",
            gridTemplateColumns: "150px 1fr",
            gap: "4px 10px",
            fontSize: "var(--fs-md)",
          }}
        >
          <span style={{ color: "var(--muted)" }}>Biçim</span>
          <span>{detectBadge(sco.detect, sco.version)}</span>
          <span style={{ color: "var(--muted)" }}>Nesne sayısı</span>
          <span>{sco.objectCount}</span>
          <span style={{ color: "var(--muted)" }}>AI mesh</span>
          <span>
            {sco.aiVertices}/{sco.aiEdges}/{sco.aiFaces} köşe/kenar/yüz
          </span>
          <span style={{ color: "var(--muted)" }}>Zemin</span>
          <span>
            {sco.terrainLayers > 0
              ? `${sco.terrainWidth ?? "?"}×${sco.terrainHeight ?? "?"} · ${sco.terrainLayers} katman`
              : "bölüm yok"}
          </span>
          {sco.sha256 && (
            <>
              <span style={{ color: "var(--muted)" }}>SHA-256</span>
              <span className="mono" style={{ wordBreak: "break-all", fontSize: "var(--fs-sm)" }}>
                {sco.sha256}
              </span>
            </>
          )}
        </div>
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
          Salt okur inceleme: 3B önizleme, nesne listesi, özellik ve teşhis sekmeleri bu dilimde
          açıktır. Düzenleme/yazma S19b güvenli yazıcı dilimiyle gelir; eski (v0/v2/v3) dosyalar
          için oyunda Edit Mode'da açıp yeniden kaydetme yönlendirmesi belge içinde verilir.
        </div>
        {ownerRecord ? (
          <div>
            <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, marginBottom: 4 }}>
              Eşleşen sahne kaydı: <span className="mono">{ownerRecord.id}</span>
            </div>
            <FieldsTable record={ownerRecord} />
          </div>
        ) : (
          <div className="uw-banner" style={{ fontSize: "var(--fs-md)" }}>
            Bu dosya için <span className="mono">new scene</span> kaydı yok. Derleyici yalnız
            kayıtlı sahnelerin dosyalarını kopyalar; sahipsiz dosyalar <span className="mono">unused</span>{" "}
            uyarısı verir. Kaydı Kayıt Atölyesi'nde oluşturup id'yi dosya adıyla eşleyin.
          </div>
        )}
      </div>
    </SummaryShell>
  );
}


