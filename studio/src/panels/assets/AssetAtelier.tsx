// Varlık Atölyesi (S25a read-only shell + S25b writes): unified shell for
// assets + model3d + audit + photo. Eight viewer tabs (Ctrl+1..8), persistent
// left catalog, center tabs and right [Data][View] inspector, driven by one
// module reference graph (AssetGraph) scanned from module.ini, workspace
// files, BRF summaries, DDS headers and .uw project records.
//
// Writes go through AssetEditProvider -> asset_write.rs (TOCTOU fingerprint,
// validation + in-memory round-trip, mandatory backup under
// .uw-studio/backups/varlik/, atomic write + read-back verify). Shared S28
// history handles draft undo/redo and saved-step undo/redo. The independent
// Photo bench shortcut remains available; transfer/mesh/audio write tools stay
// closed with explicit design reasons (P1/P2).

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  FolderOpen,
  RefreshCw,
  Save,
  Search,
  Shapes,
  X,
} from "lucide-react";
import { api, dialogs, inTauri, opener } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import Catalog from "./Catalog";
import Inspector from "./Inspector";
import Tab3D from "./Tab3D";
import TabTexture from "./TabTexture";
import TabMaterial from "./TabMaterial";
import TabSkeleton from "./TabSkeleton";
import TabCollision from "./TabCollision";
import TabAudio from "./TabAudio";
import TabDiagnostics from "./TabDiagnostics";
import TabTransfer from "./TabTransfer";
import {
  createAssetScan,
  relativeToWorkspace,
  type AssetScanHandle,
  type ModuleIniOverride,
  type ScanProgress,
} from "./assetScan";
import { formatBytes, invalidatePreviewCache } from "./imagePreview";
import { defaultExpandedKeys, toggleExpanded } from "./catalogModel";
import { Btn } from "./uiBits";
import { AssetEditProvider, basenameOf, useAssetEdit } from "./AssetEditContext";
import { BackupsDialog, NewBrfDialog, TextPromptDialog } from "./AssetDialogs";
import {
  ASSET_TABS,
  type AssetFilter,
  type AssetGraph,
  type AssetNode,
  type AssetParams,
  type AssetTab,
  type GraphDiagnostic,
  type JumpTarget,
  type RecordRef,
} from "./types";

function tabFromParams(params: unknown): AssetTab | null {
  const t = (params as AssetParams | undefined)?.tab;
  return t && ASSET_TABS.some((x) => x.id === t) ? t : null;
}

function nodeTab(nodeKind: string): AssetTab {
  switch (nodeKind) {
    case "brf":
    case "mesh":
      return "3b";
    case "material":
    case "shader":
      return "materyal";
    case "textureFile":
    case "textureRef":
      return "doku";
    case "skeleton":
    case "animation":
      return "iskelet";
    case "body":
      return "carpisma";
    case "audioFile":
      return "ses";
    default:
      return "tanilama";
  }
}

function relFromGraphPath(graph: AssetGraph, path: string): string {
  const norm = path.replace(/\\/g, "/");
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) {
    return relativeToWorkspace(graph.workspace, norm).replace(/\\/g, "/");
  }
  return norm.replace(/^\.\//, "").replace(/^\/+/, "");
}

function findNodeByJump(graph: AssetGraph, j: JumpTarget): string | null {
  if (j.nodeId && graph.nodeById.has(j.nodeId)) return j.nodeId;
  const rel = j.path ? relFromGraphPath(graph, j.path) : null;
  const relL = rel?.toLowerCase() ?? null;
  if (j.mesh && relL) {
    const m = graph.nodes.find((n) => n.kind === "mesh" && n.scope.toLowerCase() === relL && n.name === j.mesh);
    if (m) return m.id;
  }
  if (j.material && relL) {
    const m = graph.nodes.find((n) => n.kind === "material" && n.scope.toLowerCase() === relL && n.name === j.material);
    if (m) return m.id;
  }
  if (j.texture) {
    const t = [...j.texture.replace(/\\/g, "/")].length > 0 ? j.texture : "";
    const hit =
      graph.nodes.find((n) => n.kind === "textureFile" && n.scope.toLowerCase() === t.replace(/^\.\//, "").replace(/^\/+/, "").toLowerCase()) ??
      graph.nodes.find((n) => n.kind === "textureFile" && relL !== null && n.scope.toLowerCase() === relL) ??
      graph.nodes.find((n) => n.kind === "textureFile" && n.name.toLowerCase() === t.split("/").pop()?.toLowerCase());
    if (hit) return hit.id;
  }
  if (relL) {
    const brfNode = graph.nodes.find((n) => n.kind === "brf" && n.scope.toLowerCase() === relL);
    if (brfNode) return brfNode.id;
    const any = graph.nodes.find((n) => n.scope.toLowerCase() === relL || (n.rel ?? "").toLowerCase() === relL);
    if (any) return any.id;
  }
  if (j.record) {
    const r = j.record;
    const rec = graph.nodes.find(
      (n) =>
        n.kind === "record" &&
        n.extra.record?.id === r.id &&
        n.extra.record?.kind === r.kind &&
        n.scope === r.file &&
        n.extra.record?.line === r.line,
    );
    if (rec) return rec.id;
  }
  return null;
}

function resolveParamsNodeId(graph: AssetGraph, p: AssetParams): string | null {
  if (p.nodeId && graph.nodeById.has(p.nodeId)) return p.nodeId;
  const rel = p.path ? relFromGraphPath(graph, p.path) : p.rel ? p.rel.replace(/\\/g, "/").replace(/^\.\//, "") : null;
  const relL = rel?.toLowerCase() ?? null;
  if (relL && p.mesh) {
    const m = graph.nodes.find((n) => n.kind === "mesh" && n.scope.toLowerCase() === relL && n.name === p.mesh);
    if (m) return m.id;
  }
  if (relL && p.material) {
    const m = graph.nodes.find((n) => n.kind === "material" && n.scope.toLowerCase() === relL && n.name === p.material);
    if (m) return m.id;
  }
  if (p.texture) {
    const tRel = p.texture.replace(/\\/g, "/").replace(/^\.\//, "").replace(/^\/+/, "").toLowerCase();
    const hit =
      graph.nodes.find((n) => n.kind === "textureFile" && n.scope.toLowerCase() === tRel) ??
      graph.nodes.find((n) => n.kind === "textureFile" && relL !== null && n.scope.toLowerCase() === relL && (n.name.toLowerCase() === p.texture!.split("/").pop()?.toLowerCase())) ??
      graph.nodes.find((n) => n.kind === "textureFile" && n.name.toLowerCase() === tRel.split("/").pop());
    if (hit) return hit.id;
  }
  if (relL) {
    const brfNode = graph.nodes.find((n) => n.kind === "brf" && n.scope.toLowerCase() === relL);
    if (brfNode) return brfNode.id;
    const any = graph.nodes.find((n) => n.scope.toLowerCase() === relL || (n.rel ?? "").toLowerCase() === relL);
    if (any) return any.id;
  }
  return null;
}

function ContextStrip({
  graph,
  node,
  onJumpTab,
  onOpenPhoto,
  onOpenExternal,
  onOpenRecord,
  onOpenSource,
}: {
  graph: AssetGraph;
  node: AssetNode;
  onJumpTab: (tab: AssetTab, opts?: Partial<JumpTarget>) => void;
  onOpenPhoto: (path: string) => void;
  onOpenExternal: (path: string) => void;
  onOpenRecord: (ref: RecordRef) => void;
  onOpenSource: (ref: RecordRef) => void;
}) {
  const e = node.extra;
  const small = { height: 20, padding: "0 6px", fontSize: "var(--fs-xs)" };
  let label = "";
  let detail = "";
  let actions: ReactNode = null;
  if (node.kind === "textureFile") {
    const info = e.ddsInfo;
    label = `Doku: ${node.name}`;
    detail = info
      ? `${info.width}×${info.height} ${info.format} · mip ${info.mipCount} · ${formatBytes(info.fileBytes)}`
      : `${(e.ext ?? "").toUpperCase()} · ${node.scope}`;
    actions = (
      <>
        <Btn onClick={() => onJumpTab("doku", { path: node.scope, texture: node.scope, nodeId: node.id })} title="Doku > Düzenle: bağlamlı düzenleyici, kanal/mip/prob ve dışa aktarma Doku sekmesinde" style={small}>
          Doku &gt; Düzenle
        </Btn>
        {node.path && (
          <Btn onClick={() => onOpenPhoto(node.path!)} title="Bağımsız Photo tezgâhını bu dosyayla aç (S02/S23 kararı: ayrı kısayol korunur)" style={small}>
            Photo'da aç
          </Btn>
        )}
        {node.path && (
          <Btn onClick={() => onOpenExternal(node.path!)} title={node.path} style={small}>
            Dışarıda aç
          </Btn>
        )}
      </>
    );
  } else if (node.kind === "material") {
    const mat = e.material;
    label = `Materyal: ${mat?.name ?? node.name}`;
    detail = `shader ${mat?.shaderName || "—"} · ${(e.missingCount ?? 0) > 0 ? `${e.missingCount} eksik başvuru` : "5 yuva denetlendi"}`;
    actions = (
      <Btn onClick={() => onJumpTab("doku", { path: node.scope, material: node.name, nodeId: node.id })} title="Bu malzemenin doku yuvalarını Doku sekmesinde bağlamıyla göster" style={small}>
        Doku yuvaları
      </Btn>
    );
  } else if (node.kind === "mesh") {
    label = `Mesh: ${node.name}`;
    detail = `${e.triangleCount ?? 0} üçgen · malzeme ${e.materialName || "—"} · ${node.scope}`;
    actions = (
      <Btn onClick={() => onJumpTab("3b", { path: node.scope, mesh: node.name, nodeId: node.id })} title="3B sekmesinde bu mesh'i göster" style={small}>
        3B'de göster
      </Btn>
    );
  } else if (node.kind === "brf") {
    label = `BRF: ${node.scope}`;
    detail = `${e.listedInModuleIni ? `module.ini sırası #${e.moduleOrder ?? "?"}` : "module.ini dışı (dosya adı sırası)"} · ${e.rfver === null || e.rfver === undefined ? "rfver yok" : `rfver ${e.rfver}`}`;
    actions = (
      <Btn onClick={() => onJumpTab("3b", { path: node.scope, nodeId: node.id })} title="3B sekmesinde bu BRF'yi aç" style={small}>
        3B'de göster
      </Btn>
    );
  } else if (node.kind === "audioFile") {
    label = `Ses: ${node.name}`;
    detail = `${(e.ext ?? "").toUpperCase()} · ${e.audioKind === "music" ? "müzik" : "ses"} · ${(graph.usedBy.get(node.id) ?? []).length} kayıt bağı`;
    actions = (
      <>
        <Btn disabled title="Uygulama içi oynatıcı P1 (Dalga 3); yalnız MIT/Apache çözücüler" style={small}>
          ▶ Oynat (P1)
        </Btn>
        {node.path && (
          <Btn onClick={() => onOpenExternal(node.path!)} title={node.path} style={small}>
            Dışarıda aç
          </Btn>
        )}
      </>
    );
  } else if (node.kind === "record") {
    const r = e.record;
    label = `Kayıt: ${r?.kind}.${r?.id}`;
    detail = r ? `${r.file}:${r.line} · ${(r.assetFields ?? []).length} varlık alanı · ${r.missingCount ?? 0} eksik` : node.detail;
    actions = r ? (
      <>
        <Btn onClick={() => onOpenRecord(r)} title="Kayıt Atölyesi'nde aç" style={small}>Kayıtta aç</Btn>
        <Btn onClick={() => onOpenSource(r)} title={`Kaynak dosyada ${r.file}:${r.line}`} style={small}>Kaynakta aç</Btn>
      </>
    ) : null;
  } else if (node.kind === "skeleton" || node.kind === "animation") {
    label = `${node.kind === "skeleton" ? "İskelet" : "Animasyon"}: ${node.name}`;
    detail = node.scope;
    actions = (
      <Btn onClick={() => onJumpTab("iskelet", { path: node.scope, nodeId: node.id })} title="İskelet sekmesinde aç" style={small}>
        İskelet sekmesi
      </Btn>
    );
  } else if (node.kind === "body") {
    label = `Çarpışma: ${node.name}`;
    detail = node.scope;
    actions = (
      <Btn onClick={() => onJumpTab("carpisma", { path: node.scope, nodeId: node.id })} title="Çarpışma sekmesinde aç" style={small}>
        Çarpışma sekmesi
      </Btn>
    );
  } else if (node.kind === "shader" || node.kind === "textureRef") {
    label = `${node.kind === "shader" ? "Shader" : "Doku başvurusu"}: ${node.name}`;
    detail = node.scope;
    actions = node.kind === "textureRef" ? (
      <Btn onClick={() => onJumpTab("doku", { path: node.scope, texture: node.name, nodeId: node.id })} title="Doku sekmesinde aç" style={small}>
        Doku sekmesi
      </Btn>
    ) : (
      <Btn onClick={() => onJumpTab("materyal", { path: node.scope })} title="Bu BRF'nin materyallerini göster" style={small}>
        Materyal sekmesi
      </Btn>
    );
  } else {
    label = node.name;
    detail = node.detail;
  }
  return (
    <div
      style={{
        flexShrink: 0,
        minHeight: 26,
        display: "flex",
        alignItems: "center",
        gap: 7,
        flexWrap: "wrap",
        padding: "2px 9px",
        borderTop: "1px solid var(--border)",
        background: "var(--surface)",
        fontSize: "var(--fs-xs)",
        color: "var(--muted)",
      }}
    >
      <span className="mono" style={{ color: "var(--text-strong)", fontWeight: 600, whiteSpace: "nowrap" }}>{label}</span>
      <span title={detail} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 340 }}>{detail}</span>
      <span style={{ flex: 1 }} />
      {actions}
    </div>
  );
}

function brfPathForNode(node: AssetNode | null): string | null {
  if (!node) return null;
  switch (node.kind) {
    case "brf":
    case "mesh":
    case "material":
    case "textureRef":
    case "shader":
    case "skeleton":
    case "animation":
    case "body":
      return node.extra.brfPath ?? node.path ?? null;
    default:
      return null;
  }
}

function AssetAtelierInner(props: IDockviewPanelProps & { refreshNonce: number }) {
  const { refreshNonce } = props;
  const { workspace, openEditor, openPanel, openPhoto, pushConsole } = useStudio();
  const edit = useAssetEdit();
  const [dialog, setDialog] = useState<null | "new-brf" | "backups" | "copy-brf">(null);
  const [nowTick, setNowTick] = useState(0);
  const [validationText, setValidationText] = useState<string | null>(null);

  const [activeTab, setActiveTab] = useState<AssetTab>(() => tabFromParams(props.params) ?? "3b");
  const activeTabRef = useRef<AssetTab>(activeTab);
  activeTabRef.current = activeTab;

  const [graph, setGraph] = useState<AssetGraph | null>(null);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanComplete, setScanComplete] = useState(false);
  const [lastScanAt, setLastScanAt] = useState<Date | null>(null);
  const [iniOverride, setIniOverride] = useState<ModuleIniOverride | null>(null);
  const [scanNonce, setScanNonce] = useState(0);
  const scanHandleRef = useRef<AssetScanHandle | null>(null);
  const scanRunRef = useRef(0);

  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const selectedIdRef = useRef<string | null>(null);
  const navRef = useRef<{ back: string[]; forward: string[] }>({ back: [], forward: [] });
  const [focus, setFocus] = useState<JumpTarget | null>(null);
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<AssetFilter>("all");
  const [expanded, setExpanded] = useState<Set<string>>(() => defaultExpandedKeys());
  const [channelCycleSignal, setChannelCycleSignal] = useState(0);
  const [diagFocus, setDiagFocus] = useState<{ code: string; nonce: number } | null>(null);
  const diagNonceRef = useRef(0);
  const [notice, setNotice] = useState<string | null>(null);
  const noticeTimer = useRef<number | null>(null);
  const [catalogWidth, setCatalogWidth] = useState(262);
  const [inspectorWidth, setInspectorWidth] = useState(348);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const hoverRef = useRef(false);
  const searchRef = useRef<HTMLInputElement | null>(null);

  const showNotice = useCallback((msg: string) => {
    setNotice(msg);
    if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), 5000);
  }, []);
  useEffect(() => {
    return () => {
      if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
    };
  }, []);

  const selectNode = useCallback((id: string, mode: "push" | "silent" = "push") => {
    const cur = selectedIdRef.current;
    if (mode === "push" && cur && cur !== id) {
      navRef.current.back.push(cur);
      if (navRef.current.back.length > 200) navRef.current.back.shift();
      navRef.current.forward = [];
    }
    selectedIdRef.current = id;
    setSelectedNodeId(id);
  }, []);

  const goBack = useCallback(() => {
    const prev = navRef.current.back.pop();
    if (!prev) return;
    const cur = selectedIdRef.current;
    if (cur) navRef.current.forward.push(cur);
    selectedIdRef.current = prev;
    setSelectedNodeId(prev);
  }, []);

  const goForward = useCallback(() => {
    const next = navRef.current.forward.pop();
    if (!next) return;
    const cur = selectedIdRef.current;
    if (cur) navRef.current.back.push(cur);
    selectedIdRef.current = next;
    setSelectedNodeId(next);
  }, []);

  const switchTab = useCallback((tab: AssetTab) => {
    setActiveTab(tab);
    setFocus(null);
  }, []);

  const rescan = useCallback(() => {
    invalidatePreviewCache();
    setScanNonce((n) => n + 1);
  }, []);

  // Writes from dialogs / undo / restore ask the panel for a fresh scan.
  useEffect(() => {
    if (refreshNonce > 0) rescan();
  }, [refreshNonce, rescan]);
  useEffect(() => {
    const t = window.setInterval(() => setNowTick((n) => n + 1), 30000);
    return () => window.clearInterval(t);
  }, []);
  void nowTick;

  // --- Workspace reset ------------------------------------------------------
  useEffect(() => {
    selectedIdRef.current = null;
    setSelectedNodeId(null);
    navRef.current = { back: [], forward: [] };
    setFocus(null);
    setSearch("");
    setFilter("all");
    setExpanded(defaultExpandedKeys());
    setIniOverride(null);
    setGraph(null);
    setScanComplete(false);
    setProgress(null);
    setChannelCycleSignal(0);
    setActiveTab(tabFromParams(props.params) ?? "3b");
    appliedParamsRef.current = null;
    pendingParamsRef.current = { ...((props.params ?? {}) as AssetParams) };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace]);

  // --- Params (openPanel("assets", { params })) -----------------------------
  const appliedParamsRef = useRef<unknown>(null);
  const pendingParamsRef = useRef<AssetParams | null>(null);
  useEffect(() => {
    if (appliedParamsRef.current === props.params) return;
    appliedParamsRef.current = props.params;
    const p = { ...((props.params ?? {}) as AssetParams) };
    pendingParamsRef.current = p;
    const tab = tabFromParams(p);
    if (tab) setActiveTab(tab);
  }, [props.params]);

  // --- Scan lifecycle -------------------------------------------------------
  useEffect(() => {
    if (!inTauri || !workspace) {
      setGraph(null);
      setScanning(false);
      setProgress(null);
      return;
    }
    const run = ++scanRunRef.current;
    scanHandleRef.current?.cancel();
    setScanning(true);
    setScanComplete(false);
    setProgress({ phase: "listing", label: "Tarama başlıyor…", done: 0, total: 0 });
    // Ignore an override picked for a previous workspace.
    const activeOverride =
      iniOverride && relativeToWorkspace(workspace, iniOverride.path) === iniOverride.rel ? iniOverride : null;
    const handle = createAssetScan(workspace, activeOverride, {
      onProgress: (p) => {
        if (scanRunRef.current === run) setProgress(p);
      },
      onPartial: (g, p) => {
        if (scanRunRef.current !== run) return;
        setGraph(g);
        setProgress(p);
      },
    });
    scanHandleRef.current = handle;
    handle.promise
      .then((g) => {
        if (scanRunRef.current !== run) return;
        setGraph(g);
        setScanning(false);
        setScanComplete(g.complete);
        setLastScanAt(new Date());
        if (!g.complete) {
          setProgress({ phase: "cancelled", label: "Tarama tamamlanmadı — sonuçlar kısmi.", done: 0, total: 0 });
        }
        pushConsole(
          `Varlık Atölyesi: tarama ${g.complete ? "tamamlandı" : "kısmi"} — ${g.stats.brfScanned}/${g.stats.brfFiles} BRF, ${g.stats.ddsInspected}/${g.stats.ddsFiles} DDS, ${g.stats.records} kayıt, ${g.stats.errors} hata / ${g.stats.warnings} uyarı / ${g.stats.infos} bilgi (${g.scanNotes[g.scanNotes.length - 1] ?? ""})`,
        );
      })
      .catch((e: unknown) => {
        if (scanRunRef.current !== run) return;
        setScanning(false);
        setScanComplete(false);
        showNotice(`Tarama hatası: ${e instanceof Error ? e.message : String(e)}`);
      });
    return () => {
      handle.cancel();
    };
  }, [workspace, iniOverride, scanNonce, pushConsole, showNotice]);

  // Apply pending params once the matching nodes exist (retries across partial scans).
  useEffect(() => {
    const p = pendingParamsRef.current;
    if (!p || !graph) return;
    const hasTarget = !!(p.nodeId || p.path || p.rel || p.mesh || p.material || p.texture);
    if (!hasTarget) {
      pendingParamsRef.current = null;
      return;
    }
    const target = resolveParamsNodeId(graph, p);
    if (target) {
      pendingParamsRef.current = null;
      selectNode(target, "silent");
      if (p.tab) setActiveTab(p.tab);
      if (p.mesh || p.material || p.texture || p.slot) {
        setFocus({
          tab: p.tab,
          nodeId: target,
          path: p.path,
          mesh: p.mesh,
          material: p.material,
          texture: p.texture,
          slot: p.slot,
        });
      }
    } else if (!scanning && graph.complete) {
      pendingParamsRef.current = null;
    }
  }, [graph, scanning, selectNode]);

  // Drop a selection that vanished from a completed rescan.
  useEffect(() => {
    if (!graph || !graph.complete || !selectedNodeId) return;
    if (!graph.nodeById.has(selectedNodeId)) {
      selectedIdRef.current = null;
      setSelectedNodeId(null);
    }
  }, [graph, selectedNodeId]);

  // Load the lossless edit session for the selected BRF/object (lazy, cached).
  const selectedForSession = graph && selectedNodeId ? graph.nodeById.get(selectedNodeId) ?? null : null;
  const selectedBrfPath = brfPathForNode(selectedForSession);
  const brfPathRef = useRef<string | null>(null);
  brfPathRef.current = selectedBrfPath;
  useEffect(() => {
    if (!selectedBrfPath) return;
    void edit.ensureSession(selectedBrfPath);
  }, [selectedBrfPath, edit]);

  const sessionDirtyCount = edit.opsFor(selectedBrfPath ?? "").length;
  const saveActiveBrf = useCallback(async () => {
    const target = brfPathRef.current;
    if (!target) {
      showNotice("Kaydedilecek BRF seçili değil. Katalogdan bir BRF ya da nesnesini seçin.");
      return;
    }
    if (edit.opsFor(target).length === 0) {
      showNotice(`${basenameOf(target)}: kaydedilecek taslak değişiklik yok.`);
      return;
    }
    const report = await edit.saveBrf(target);
    if (report) {
      setValidationText(null);
      showNotice(
        `Kaydedildi ve doğrulandı: ${report.relPath} (${report.bytesWritten} bayt, ${report.opsApplied} işlem, ${report.warningCount} uyarı, yedek ${report.backupId ?? "-"})`,
      );
      rescan();
    }
  }, [edit, rescan, showNotice]);

  const validateActiveBrf = useCallback(async () => {
    const target = brfPathRef.current;
    if (!target) {
      showNotice("Doğrulamak için bir BRF seçin.");
      return;
    }
    const res = await edit.validateBrf(target);
    if (res) {
      setValidationText(
        `Doğrulama: ${res.errorCount} hata · ${res.warningCount} uyarı · ${res.infoCount} bilgi · geri okuma ${res.roundTripOk ? "tamam" : "BAŞARISIZ"}`,
      );
      if (res.errorCount > 0 || !res.roundTripOk) {
        showNotice(`Doğrulama sorunları: ${res.errorCount} hata${res.roundTripError ? ` — ${res.roundTripError}` : ""}`);
      } else {
        showNotice(`Doğrulama temiz: ${basenameOf(target)} (${res.warningCount} uyarı, geri okuma tamam)`);
      }
    }
  }, [edit, showNotice]);

  // --- User actions ---------------------------------------------------------
  const handleSelectNode = useCallback(
    (id: string) => {
      setFocus(null);
      selectNode(id, "push");
    },
    [selectNode],
  );

  const handleToggle = useCallback((key: string) => {
    setExpanded((prev) => toggleExpanded(prev, key));
  }, []);

  const handleActivate = useCallback(
    (nodeId: string) => {
      if (!graph) return;
      const n = graph.nodeById.get(nodeId);
      if (!n) return;
      setFocus(null);
      selectNode(nodeId, "push");
      setActiveTab(nodeTab(n.kind));
    },
    [graph, selectNode],
  );

  const handleJumpTab = useCallback(
    (tab: AssetTab, opts?: Partial<JumpTarget>) => {
      setActiveTab(tab);
      if (graph && opts) {
        const jump: JumpTarget = { ...opts, tab };
        setFocus(jump);
        const target = findNodeByJump(graph, jump);
        if (target) selectNode(target, "push");
      } else {
        setFocus(null);
      }
    },
    [graph, selectNode],
  );

  const openRecord = useCallback(
    (ref: RecordRef) => {
      openPanel("tables", {
        title: "Kayıt Atölyesi",
        params: { table: ref.table, kind: ref.kind, id: ref.id, file: ref.file, line: ref.line },
      });
      showNotice(
        `${ref.kind}.${ref.id}: Kayıt Atölyesi açıldı. Hedef kaydı parametreyle seçme RecordWorkshop'ta henüz bağlı değil; 'Kaynakta aç' satırı doğrudan götürür.`,
      );
    },
    [openPanel, showNotice],
  );

  const openSource = useCallback(
    (ref: RecordRef) => {
      const ws = graph?.workspace ?? workspace;
      if (!ws) return;
      const norm = ref.file.replace(/\\/g, "/");
      const full = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws.replace(/\\/g, "/").replace(/\/+$/, "")}/${norm.replace(/^\.\//, "")}`;
      openEditor(full, ref.line > 0 ? ref.line : undefined);
    },
    [graph, workspace, openEditor],
  );

  const openExternal = useCallback(
    (path: string) => {
      if (!path) return;
      opener.open(path).catch((e: unknown) => showNotice(`Dışarıda açılamadı: ${e instanceof Error ? e.message : String(e)}`));
    },
    [showNotice],
  );

  const handleJumpDiagnostic = useCallback(
    (d: GraphDiagnostic) => {
      const jump = d.jump;
      if (jump.tab) setActiveTab(jump.tab);
      setFocus({ ...jump });
      const target = graph ? findNodeByJump(graph, jump) : null;
      if (target) {
        selectNode(target, "push");
      } else {
        showNotice(d.message);
      }
    },
    [graph, selectNode, showNotice],
  );

  const handleOpenDiagnostics = useCallback((code?: string) => {
    setActiveTab("tanilama");
    setFocus(null);
    diagNonceRef.current += 1;
    setDiagFocus({ code: code ?? "", nonce: diagNonceRef.current });
  }, []);

  const pickModuleIni = useCallback(async () => {
    if (!workspace) return;
    try {
      const chosen = await dialogs.pickFile("module.ini seç", [{ name: "module.ini", extensions: ["ini"] }]);
      if (!chosen) return;
      const path = chosen;
      setIniOverride({ path, rel: relativeToWorkspace(workspace, path) });
      showNotice(`module.ini seçildi: ${relativeToWorkspace(workspace, path)} — taranıyor…`);
    } catch (e: unknown) {
      showNotice(`module.ini seçilemedi: ${e instanceof Error ? e.message : String(e)}`);
    }
  }, [workspace, showNotice]);

  // --- Keyboard shortcuts (Ctrl+1..8, Ctrl+F, /, F5, Ctrl+S, Ctrl+T, Alt/Ctrl+←→, Esc)
  useEffect(() => {
    const handler = (e: KeyboardEvent): void => {
      const root = rootRef.current;
      if (!root) return;
      const active = document.activeElement as HTMLElement | null;
      const inside = (!!active && root.contains(active)) || hoverRef.current;
      if (!inside) return;
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName ?? "";
      const typing =
        !!target &&
        (tag === "TEXTAREA" ||
          tag === "SELECT" ||
          target.isContentEditable ||
          (tag === "INPUT" && !/^(checkbox|radio|range|button)$/i.test((target as HTMLInputElement).type || "")));
      const mod = e.ctrlKey || e.metaKey;

      if (mod && !e.altKey && !e.shiftKey && /^[1-8]$/.test(e.key)) {
        e.preventDefault();
        const meta = ASSET_TABS[Number(e.key) - 1];
        if (meta) switchTab(meta.id);
        return;
      }
      if (e.key === "F5") {
        e.preventDefault();
        rescan();
        return;
      }
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
        return;
      }
      if (e.key === "/" && !typing && !mod && !e.altKey) {
        e.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void saveActiveBrf();
        return;
      }
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "t" && activeTabRef.current === "doku" && !typing) {
        e.preventDefault();
        setChannelCycleSignal((n) => n + 1);
        return;
      }
      if ((e.altKey || mod) && e.key === "ArrowLeft" && !e.shiftKey) {
        e.preventDefault();
        goBack();
        return;
      }
      if ((e.altKey || mod) && e.key === "ArrowRight" && !e.shiftKey) {
        e.preventDefault();
        goForward();
        return;
      }
      if (e.key === "Escape" && !typing) {
        selectedIdRef.current = null;
        setSelectedNodeId(null);
        setFocus(null);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [switchTab, rescan, showNotice, goBack, goForward, saveActiveBrf]);

  // --- Splitter drag --------------------------------------------------------
  const startDrag = useCallback(
    (which: "cat" | "insp", e: React.MouseEvent) => {
      e.preventDefault();
      const startX = e.clientX;
      const startW = which === "cat" ? catalogWidth : inspectorWidth;
      const onMove = (ev: MouseEvent): void => {
        const dx = ev.clientX - startX;
        if (which === "cat") setCatalogWidth(Math.max(200, Math.min(420, startW + dx)));
        else setInspectorWidth(Math.max(280, Math.min(560, startW - dx)));
      };
      const onUp = (): void => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
      };
      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [catalogWidth, inspectorWidth],
  );

  const selectedNode = graph && selectedNodeId ? graph.nodeById.get(selectedNodeId) ?? null : null;
  const tabBadge = useMemo(() => (graph ? graph.stats.errors + graph.stats.warnings : 0), [graph]);

  const splitterStyle = (which: "cat" | "insp"): CSSProperties => ({
    width: 4,
    flexShrink: 0,
    cursor: "col-resize",
    background: "var(--border)",
    borderLeft: which === "cat" ? "1px solid var(--bg)" : undefined,
    borderRight: which === "insp" ? "1px solid var(--bg)" : undefined,
  });

  // --- Non-Tauri / no workspace states --------------------------------------
  if (!inTauri) {
    return <CenterNote icon="info" title="Varlık Atölyesi masaüstü uygulamasında çalışır." body="Bağımlılık grafiği, doku denetimi ve yedekli BRF/doku kaydı Tauri backend komutlarıyla çalışır." />;
  }
  if (!workspace) {
    return <CenterNote icon="info" title="Önce bir klasör açın." body="Varlık Atölyesi açık mod klasörünün module.ini, BRF, doku ve .uw kayıtlarını tarar; düzenlemeler yalnız çalışma alanı içine yedekli yazılır." />;
  }

  return (
    <div
      ref={rootRef}
      className="uw-panel"
      tabIndex={-1}
      onMouseEnter={() => {
        hoverRef.current = true;
      }}
      onMouseLeave={() => {
        hoverRef.current = false;
      }}
      style={{ height: "100%", minHeight: 0, minWidth: 0, overflow: "hidden", outline: "none" }}
    >
      {/* Row 1: title / module / scan controls */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 6,
          flexWrap: "wrap",
          padding: "3px 9px",
          minHeight: 30,
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
        }}
      >
        <Shapes size={14} style={{ color: "var(--syn-type)", flexShrink: 0 }} />
        <span style={{ fontSize: "var(--fs-md)", fontWeight: 700, color: "var(--text-strong)", whiteSpace: "nowrap" }}>Varlık Atölyesi</span>
        <span
          className="uw-badge"
          title="Düzenleme taslakları bellekte tutulur; Kaydet (Ctrl+S) doğrulama + zorunlu yedek (.uw-studio/backups/varlik/) + atomik yazım + geri okuma ile diske yazar. Kit klasörüne yazılmaz."
          style={{ color: "var(--success)", borderColor: "var(--success)" }}
        >
          Düzenleme açık
        </span>
        <span
          className="mono"
          title={iniOverride ? iniOverride.path : graph?.module?.path ?? `${workspace.replace(/[\\/]+$/, "")}/module.ini`}
          style={{ fontSize: "var(--fs-xs)", color: graph?.module?.found ? "var(--muted)" : "var(--warning)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 260 }}
        >
          {iniOverride
            ? `modül: ${iniOverride.rel}`
            : graph?.module?.found
              ? `modül: ${graph.module.rel}`
              : scanning
                ? "modül: taranıyor…"
                : "modül: module.ini bulunamadı (dosya adı sırası)"}
        </span>
        <Btn onClick={() => void pickModuleIni()} title="Çalışma alanı kökü dışında bir module.ini seç (salt okur)">
          <FolderOpen size={11} /> module.ini seç
        </Btn>
        {iniOverride && (
          <Btn
            onClick={() => {
              setIniOverride(null);
              showNotice("module.ini otomatik (çalışma alanı kökü) kullanılıyor.");
            }}
            title="Seçilen module.ini'yi bırak, çalışma alanı kökündekini kullan"
            style={{ height: 22, padding: "0 5px" }}
          >
            <X size={11} /> otomatik
          </Btn>
        )}
        {scanning ? (
          <>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)", maxWidth: 260, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={progress?.label}>
              <RefreshCw size={11} style={{ flexShrink: 0 }} />
              {progress?.label ?? "Taranıyor…"}
            </span>
            <Btn
              onClick={() => scanHandleRef.current?.cancel()}
              title="Süren taramayı iptal et (kısmi sonuçlar kalır)"
              style={{ height: 22 }}
            >
              İptal
            </Btn>
          </>
        ) : (
          <Btn onClick={rescan} disabled={scanning} title="Yeni'le / yeniden tara (F5 ile aynı)">
            <RefreshCw size={11} /> Yenile
          </Btn>
        )}
        <Btn onClick={() => setDialog("new-brf")} title="Çalışma alanı içinde yeni BRF dosyası oluştur (boş ya da şablon kopyası)">
          Yeni BRF
        </Btn>
        <span className="uw-dev" style={{ display: "contents" }}>
        <Btn onClick={() => setDialog("copy-brf")} disabled={!selectedBrfPath || edit.busy} title="Seçili BRF'yi çalışma alanı içinde başka bir yola kopyala (hedef varsa yedekli + parmak izli)">
          Kopyala
        </Btn>
        <Btn onClick={() => setDialog("backups")} title="Varlık yedeklerini listele / yedekten geri yükle (.uw-studio/backups/varlik/)">
          Yedekler ({edit.backups.length})
        </Btn>
        </span>
        <Btn
          primary
          onClick={() => void saveActiveBrf()}
          disabled={edit.busy || edit.opsFor(selectedBrfPath ?? "").length === 0}
          title={
            selectedBrfPath
              ? edit.opsFor(selectedBrfPath).length > 0
                ? `${basenameOf(selectedBrfPath)}: ${edit.opsFor(selectedBrfPath).length} taslak işlemi yedekli + atomik kaydet (Ctrl+S)`
                : "Seçili BRF'de kaydedilecek taslak değişiklik yok"
              : "Önce bir BRF ya da nesnesini seçin"
          }
        >
          <Save size={11} /> Kaydet{sessionDirtyCount > 0 ? ` (${sessionDirtyCount})` : ""}
        </Btn>
        <span className="uw-dev" style={{ display: "contents" }}>
        <Btn onClick={() => void validateActiveBrf()} disabled={!selectedBrfPath} title="Seçili BRF'yi doğrula: yapısal/semantik denetim + bellekte geri okuma (dosyaya yazmaz)">
          Doğrula
        </Btn>
        <Btn
          onClick={() => {
            switchTab("tanilama");
            rescan();
          }}
          disabled={scanning}
          title="Tanılamayı yeniden tara (F5)"
        >
          Tara F5
        </Btn>
        </span>
        <span style={{ flex: 1, minWidth: 6 }} />
        <span className="uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", whiteSpace: "nowrap" }}>
          {graph
            ? `${graph.stats.brfScanned}/${graph.stats.brfFiles} BRF · ${graph.stats.ddsInspected}/${graph.stats.ddsFiles} DDS · ${graph.stats.records} kayıt`
            : "tarama hazırlanıyor…"}
        </span>
      </div>

      {/* Row 2: tabs + global search */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 4,
          flexWrap: "wrap",
          padding: "3px 9px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <div role="tablist" aria-label="Varlık Atölyesi sekmeleri" style={{ display: "flex", alignItems: "center", gap: 3, flexWrap: "wrap" }}>
          {ASSET_TABS.map((t) => {
            const active = activeTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={active}
                className={`uw-pill${active ? " active" : ""}`}
                title={`${t.title} (${t.shortcut})`}
                onClick={() => switchTab(t.id)}
                style={{ height: 23, fontSize: "var(--fs-sm)", padding: "0 9px", gap: 4, fontWeight: active ? 600 : 500 }}
              >
                {t.label}
                <span className="mono" style={{ fontSize: "var(--fs-xs)", opacity: 0.55 }}>{t.shortcut.replace("Ctrl+", "")}</span>
                {t.id === "tanilama" && tabBadge > 0 && (
                  <span
                    title={`${graph?.stats.errors ?? 0} hata, ${graph?.stats.warnings ?? 0} uyarı`}
                    style={{
                      minWidth: 14,
                      height: 14,
                      display: "inline-grid",
                      placeItems: "center",
                      padding: "0 3px",
                      borderRadius: 7,
                      background: (graph?.stats.errors ?? 0) > 0 ? "var(--error)" : "var(--warning)",
                      color: "#fff",
                      fontSize: "var(--fs-xs)",
                      fontWeight: 700,
                      lineHeight: 1,
                    }}
                  >
                    {tabBadge > 99 ? "99+" : tabBadge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
        <span style={{ flex: 1 }} />
        <div className="uw-search" style={{ width: 224, height: 24, flexShrink: 0 }}>
          <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
          <input
            ref={searchRef}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Ara: nesne / doku / kayıt… (Ctrl+F)"
            aria-label="Katalogda ara"
          />
          {search && (
            <button
              type="button"
              onClick={() => setSearch("")}
              title="Aramayı temizle"
              style={{ border: "none", background: "transparent", color: "var(--muted)", padding: 2, display: "inline-flex", cursor: "pointer" }}
            >
              <X size={11} />
            </button>
          )}
        </div>
      </div>

      {/* Main area */}
      {!graph ? (
        <CenterNote
          icon="info"
          title="Tarama sürüyor…"
          body={progress?.label ?? "module.ini, BRF'ler, dokular ve kayıtlar taranıyor."}
        />
      ) : (
        <div style={{ flex: 1, minHeight: 0, display: "flex", minWidth: 0 }}>
          <div style={{ width: catalogWidth, flexShrink: 0, minHeight: 0, display: "flex", flexDirection: "column" }}>
            <Catalog
              graph={graph}
              selectedNodeId={selectedNodeId}
              search={search}
              filter={filter}
              onFilterChange={setFilter}
              expanded={expanded}
              onToggle={handleToggle}
              onSelect={handleSelectNode}
              onActivate={handleActivate}
            />
          </div>
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Katalog genişliğini ayarla"
            title="Sürükleyerek katalog genişliğini değiştir"
            onMouseDown={(e) => startDrag("cat", e)}
            style={splitterStyle("cat")}
          />
          <div style={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
            {activeTab === "3b" && (
              <Tab3D
                graph={graph}
                selectedNode={selectedNode}
                onSelectNode={handleSelectNode}
                refreshSignal={edit.refreshTick}
                activeBrfPath={selectedBrfPath}
                materialOverrides={
                  selectedBrfPath ? (edit.effectiveDoc(selectedBrfPath)?.materials ?? null) : null
                }
              />
            )}
            {activeTab === "doku" && (
              <TabTexture
                graph={graph}
                selectedNode={selectedNode}
                onSelectNode={handleSelectNode}
                onOpenPhoto={(p) => openPhoto(p)}
                onOpenExternal={openExternal}
                focus={focus}
                cycleChannelSignal={channelCycleSignal}
                refreshSignal={edit.refreshTick}
                onRescan={rescan}
                onNotice={showNotice}
                onReturn3D={() => switchTab("3b")}
              />
            )}
            {activeTab === "materyal" && (
              <TabMaterial
                graph={graph}
                selectedNode={selectedNode}
                onSelectNode={handleSelectNode}
                onJumpTab={handleJumpTab}
                onOpenDiagnostics={handleOpenDiagnostics}
                focus={focus}
                onNotice={showNotice}
                onSaved={rescan}
              />
            )}
            {activeTab === "iskelet" && (
              <TabSkeleton graph={graph} selectedNode={selectedNode} onSelectNode={handleSelectNode} />
            )}
            {activeTab === "carpisma" && (
              <TabCollision graph={graph} selectedNode={selectedNode} onSelectNode={handleSelectNode} />
            )}
            {activeTab === "ses" && (
              <TabAudio graph={graph} selectedNode={selectedNode} onSelectNode={handleSelectNode} onOpenExternal={openExternal} />
            )}
            {activeTab === "tanilama" && (
              <TabDiagnostics
                graph={graph}
                selectedNode={selectedNode}
                scanning={scanning}
                scanComplete={scanComplete}
                onRescan={rescan}
                onJump={handleJumpDiagnostic}
                onOpenRecord={openRecord}
                onOpenSource={openSource}
                externalQuery={diagFocus}
              />
            )}
            {activeTab === "aktar" && <TabTransfer />}
          </div>
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Inspector genişliğini ayarla"
            title="Sürükleyerek inspector genişliğini değiştir"
            onMouseDown={(e) => startDrag("insp", e)}
            style={splitterStyle("insp")}
          />
          <div style={{ width: inspectorWidth, flexShrink: 0, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
            <Inspector
              graph={graph}
              node={selectedNode}
              onSelectNode={handleSelectNode}
              onJumpTab={handleJumpTab}
              onOpenDiagnostics={handleOpenDiagnostics}
              onOpenRecord={openRecord}
              onOpenSource={openSource}
              onOpenPhoto={(p) => openPhoto(p)}
              onOpenExternal={openExternal}
              onSaveActive={() => void saveActiveBrf()}
              onSaved={rescan}
              onNotice={showNotice}
            />
          </div>
        </div>
      )}

      {/* Contextual strip for the selected object */}
      {graph && selectedNode && (
        <ContextStrip
          graph={graph}
          node={selectedNode}
          onJumpTab={handleJumpTab}
          onOpenPhoto={(p) => openPhoto(p)}
          onOpenExternal={openExternal}
          onOpenRecord={openRecord}
          onOpenSource={openSource}
        />
      )}

      {/* Bottom status bar */}
      <div
        className="uw-dev"
        style={{
          flexShrink: 0,
          minHeight: 24,
          display: "flex",
          alignItems: "center",
          gap: 9,
          padding: "2px 9px",
          borderTop: "1px solid var(--border)",
          background: "var(--surface-subtle)",
          fontSize: "var(--fs-xs)",
          color: "var(--muted)",
          overflow: "hidden",
          whiteSpace: "nowrap",
        }}
      >
        <span style={{ color: "var(--success)" }}>Düzenleme açık · yedekli atomik kayıt</span>
        <span title="Son tamamlanan ya da kısmi tarama saati">
          son tarama {lastScanAt ? lastScanAt.toLocaleTimeString("tr-TR", { hour: "2-digit", minute: "2-digit", second: "2-digit" }) : "-"}
        </span>
        {graph && (
          <>
            <span
              title={edit.dirtyPaths.length > 0 ? `Kaydedilmemiş taslak: ${edit.dirtyPaths.map(basenameOf).join(", ")}` : "Kaydedilmemiş taslak yok"}
              style={{ color: edit.dirtyCount > 0 ? "var(--warning)" : "var(--faint)" }}
            >
              kirli {edit.dirtyCount}
            </span>
            <span title="Varlık Atölyesi yedek sayısı (.uw-studio/backups/varlik/manifest.json)" style={{ color: "var(--faint)" }}>
              yedek {edit.backups.length}
            </span>
            {edit.lastReport && (
              <span className="mono" title={edit.lastReport.path} style={{ color: "var(--success)", maxWidth: 220, overflow: "hidden", textOverflow: "ellipsis" }}>
                son kayıt: {basenameOf(edit.lastReport.path)} · {edit.lastReport.bytesWritten} B · yedek {edit.lastReport.backupId ?? "-"}
              </span>
            )}
            {validationText && (
              <span title={validationText} style={{ color: validationText.includes("0 hata") ? "var(--success)" : "var(--warning)" }}>
                {validationText}
              </span>
            )}
            {edit.error && (
              <span role="alert" title={edit.error} style={{ color: "var(--error)", maxWidth: 280, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {edit.error}
              </span>
            )}
            <button
              type="button"
              onClick={() => switchTab("tanilama")}
              title="Tanılama sekmesine git"
              style={{ border: "none", background: "transparent", color: graph.stats.errors > 0 ? "var(--error)" : graph.stats.warnings > 0 ? "var(--warning)" : "var(--muted)", cursor: "pointer", padding: 0, fontSize: "var(--fs-xs)", display: "inline-flex", alignItems: "center", gap: 3 }}
            >
              <AlertTriangle size={11} /> {graph.stats.errors} hata · {graph.stats.warnings} uyarı · {graph.stats.infos} bilgi
            </button>
          </>
        )}
        {notice ? (
          <span title={notice} style={{ color: "var(--text)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1, minWidth: 0 }}>
            {notice}
          </span>
        ) : (
          <span title={graph?.scanNotes[0] ?? ""} style={{ color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1, minWidth: 0 }}>
            {scanning
              ? progress?.label ?? "Taranıyor…"
              : graph?.scanNotes[0] ?? "Ctrl+1..8 sekme · Ctrl+F ara · F5 yenile · Alt+←/→ kullanım zinciri"}
          </span>
        )}
        <button
          type="button"
          onClick={() => void saveActiveBrf()}
          disabled={edit.busy || edit.opsFor(selectedBrfPath ?? "").length === 0}
          title={
            sessionDirtyCount > 0
              ? `${basenameOf(selectedBrfPath ?? "")}: ${sessionDirtyCount} taslak işlemi kaydet (Ctrl+S)`
              : "Kaydedilecek taslak yok (Ctrl+S)"
          }
          style={{ display: "inline-flex", alignItems: "center", gap: 4, flexShrink: 0, border: "none", background: "transparent", padding: 0, cursor: sessionDirtyCount > 0 ? "pointer" : "default", color: sessionDirtyCount > 0 ? "var(--accent)" : "var(--faint)", fontSize: "var(--fs-xs)" }}
        >
          <Save size={11} />
          <span>Kaydet Ctrl+S{sessionDirtyCount > 0 ? ` (${sessionDirtyCount})` : ""}</span>
        </button>
      </div>

      {dialog === "backups" && (
        <BackupsDialog
          workspace={workspace}
          backups={edit.backups}
          onRefresh={edit.refreshBackups}
          onRestore={edit.restoreBackup}
          onClose={() => setDialog(null)}
          busy={edit.busy}
        />
      )}
      {dialog === "new-brf" && (
        <NewBrfDialog
          workspace={workspace}
          graph={graph ?? { workspace, module: null, nodes: [], nodeById: new Map(), edges: [], diagnostics: [], usedBy: new Map(), uses: new Map(), scanNotes: [], complete: false, generationMs: 0, stats: {} as never, brfOrder: [] }}
          onCreate={async (rel, templatePath) => {
            const rep = await edit.createBrf(rel, templatePath);
            return rep !== null;
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "copy-brf" && selectedBrfPath && (
        <TextPromptDialog
          title={`BRF kopyala — ${basenameOf(selectedBrfPath)}`}
          label="Hedef yol (çalışma alanına göreli, .brf)"
          initial={`Resource/${basenameOf(selectedBrfPath).replace(/\.brf$/i, "")}_kopya.brf`}
          confirmLabel="Kopyala"
          hint="Hedef zaten varsa SHA-256 parmak izi denetlenir, mevcut hedef önce yedeklenir ve üzerine atomik yazılır. Hedef yoksa yeni kopya oluşturulur."
          validate={(v) => {
            if (!/\.brf$/i.test(v)) return "Dosya adı .brf ile bitmeli.";
            if (/^([a-zA-Z]:|\/)/.test(v)) return "Çalışma alanına göreli bir yol yazın.";
            if (/Module_system 1\.171/i.test(v) || /(^|\/)\.uw-studio(\/|$)/i.test(v)) return "Bu klasöre yazılamaz.";
            return null;
          }}
          onConfirm={async (dest) => {
            const targetAbs = dest.replace(/\\/g, "/");
            let overwrite = false;
            try {
              await api.assetFileFingerprint(`${workspace.replace(/[\\/]+$/, "")}/${targetAbs}`);
              overwrite = true;
              const ok = await dialogs.confirm(
                `Hedef zaten var: ${targetAbs}\nMevcut hedef önce yedeklenecek, sonra atomik olarak değiştirilecek.\n\nÜzerine yazılsın mı?`,
                "BRF kopyala (üzerine yaz)",
              );
              if (!ok) return;
            } catch {
              overwrite = false;
            }
            const rep = await edit.copyBrf(selectedBrfPath, targetAbs, overwrite);
            if (!rep) throw new Error("Kopyalama başarısız; ayrıntı konsolda.");
            rescan();
          }}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}

export default function AssetAtelierGate(props: IDockviewPanelProps) {
  const { workspace } = useStudio();
  const [refreshNonce, setRefreshNonce] = useState(0);
  if (!inTauri) {
    return <CenterNote icon="info" title="Varlık Atölyesi masaüstü uygulamasında çalışır." body="Varlık Atölyesi ve bağımlılık grafiği Tauri backend komutlarıyla taranır." />;
  }
  if (!workspace) {
    return <CenterNote icon="info" title="Önce bir klasör açın." body="Varlık Atölyesi a��ık mod klasörünün module.ini, BRF, doku ve .uw kayıtlarını taranır." />;
  }
  return (
    <AssetEditProvider workspace={workspace} onRefresh={() => setRefreshNonce((n) => n + 1)}>
      <AssetAtelierInner {...props} refreshNonce={refreshNonce} />
    </AssetEditProvider>
  );
}
