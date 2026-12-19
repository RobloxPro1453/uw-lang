// Opened scene document: mode toolbar, 3D viewport, inspector tabs
// (Nesneler / Ekle / Özellikler / Teşhis), scene settings modal, Edit Mode
// bridge and (S19b) the editable Objects mode: semantic ops on the backend
// session, undo/redo, validation findings, safe save (conflict/warning
// dialogs), backups/restore/import and dirty guard. Edits are limited to
// `mission_objects`; AI mesh and terrain bytes stay raw and v0 is read-only.

import { useEffect, useMemo, useRef, useState } from "react";
import {
  Archive,
  ArrowLeft,
  Info,
  ListFilter,
  Play,
  Redo2,
  Save,
  Settings,
  ShieldAlert,
  Undo2,
} from "lucide-react";
import {
  api,
  inTauri,
  type SceneAiInfo,
  type SceneApplyResult,
  type SceneFinding,
  type SceneIndexEntry,
  type SceneObjectDto,
  type SceneOpenResult,
  type SceneOpPayload,
  type ScenePreviewResult,
  type SceneStateResult,
  type SceneSummary,
  type TableRecord,
} from "../../../api";
import { useStudio } from "../../../store";
import SceneViewport, {
  type MeshLoadReport,
  type SceneViewportHandle,
  type SceneWeather,
  type ViewportBrushConfig,
  type WeatherPreset,
} from "./SceneViewport";
import SceneEditModeBridge from "./SceneEditModeBridge";
import SceneBackupsDialog from "./SceneBackupsDialog";
import SceneSettingsModal from "./SceneSettingsModal";
import ObjectInspector from "./ObjectInspector";
import AiTools from "./AiTools";
import AddLibrary from "./AddLibrary";
import VirtualList from "./VirtualList";
import { BrushSlider, LayerPills, Terrain2DPreview } from "./TerrainTools";
import {
  applyTerrainStrokePreview,
  type TerrainBrushMode,
} from "./terrainBrush";
import { useSceneMeshContext } from "./sceneMeshResolver";
import { DEMO_SCENE_ID } from "./demo";
import {
  TOOL_LABEL,
  errorCode,
  fmtCoord,
  humanSceneError,
  parseConflictInfo,
  type SceneTool,
} from "./transform";

const TYPE_LABEL: Record<number, string> = {
  0: "Prop",
  1: "Entry",
  2: "Item",
  3: "Unused",
  4: "Bitki",
  5: "Passage",
};

const TYPE_COLOR: Record<number, string> = {
  0: "#c98a4b",
  1: "#4fc3f7",
  2: "#ba68c8",
  3: "#9e9e9e",
  4: "#66bb6a",
  5: "#ffd54f",
};

type SceneMode = "objects" | "texture" | "color" | "elevation" | "ai" | "weather";
type InspectorTab = "objects" | "properties" | "diagnostics" | "add" | "ai";

const MODES: Array<{ id: SceneMode; label: string }> = [
  { id: "objects", label: "Nesneler" },
  { id: "texture", label: "Zemin Dokusu" },
  { id: "color", label: "Zemin Rengi" },
  { id: "elevation", label: "Zemin Yüks." },
  { id: "ai", label: "AI Mesh" },
  { id: "weather", label: "Hava" },
];

const WEATHER_PRESETS: Array<{ id: WeatherPreset; label: string }> = [
  { id: "clear", label: "Açık" },
  { id: "cloudy", label: "Parçalı bulutlu" },
  { id: "rain", label: "Yağmur" },
  { id: "snow", label: "Kar" },
  { id: "fog", label: "Sis" },
  { id: "storm", label: "Fırtına" },
];

function detectLabel(detect: string, version: number | null): string {
  switch (detect) {
    case "v0":
      return "v0 — eski, sihirsiz";
    case "v2":
      return "v2";
    case "v3":
      return "v3";
    case "v4":
      return "v4";
    case "not_sco":
      return "SCO değil";
    case "malformed":
      return "bozuk / kesik";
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

function fmtNum(n: number): string {
  try {
    return n.toLocaleString("tr-TR");
  } catch {
    return String(n);
  }
}

function fmtPos(p: readonly number[]): string {
  return p.map((v) => (Number.isFinite(v) ? v.toFixed(3) : "NaN")).join(", ");
}

function fieldRaw(record: TableRecord | null | undefined, name: string): unknown {
  const f = record?.fields.find((x) => x.name === name);
  if (!f) return undefined;
  if (typeof f.value === "string" || typeof f.value === "number") return f.value;
  return f.text.trim().replace(/^["']|["']$/g, "");
}

function stringField(record: TableRecord | null | undefined, name: string): string | null {
  const v = fieldRaw(record, name);
  if (typeof v === "string" && v.trim()) return v.trim();
  if (typeof v === "number") return String(v);
  return null;
}

function rowBackground(selected: boolean): string {
  return selected ? "rgba(79, 195, 247, 0.14)" : "transparent";
}

interface Props {
  workspace: string | null;
  open: SceneOpenResult;
  preview: ScenePreviewResult;
  record?: TableRecord | null;
  indexEntry?: SceneIndexEntry | null;
  propRecords?: TableRecord[];
  demo?: boolean;
  onBack?: () => void;
  /** Re-open the scene from disk (after restore/import/conflict "İçe Al"). */
  onReload?: () => void | Promise<void>;
  /** Notify the workspace after a successful save (index refresh). */
  onSaved?: () => void;
}

type SaveDialogState =
  | null
  | { kind: "conflict"; diskSha?: string; diskSize?: number }
  | { kind: "warnings"; count: number }
  | { kind: "missing" };

export default function SceneDocument({
  workspace,
  open,
  preview: previewProp,
  record,
  indexEntry,
  propRecords,
  demo,
  onBack,
  onReload,
  onSaved,
}: Props) {
  const { openEditor, openPanel, runBuild, registerGuard, setDirtyPaths } = useStudio();
  const viewportRef = useRef<SceneViewportHandle | null>(null);
  const filterRef = useRef<HTMLInputElement | null>(null);
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("objects");
  // Editable session snapshot (mirrors backend state for writable docs).
  const [objects, setObjects] = useState<SceneObjectDto[]>(open.objects);
  const [findings, setFindings] = useState<SceneFinding[]>(open.findings);
  const [summary, setSummary] = useState<SceneSummary>(open.summary);
  const [aiInfo, setAiInfo] = useState<SceneAiInfo>(open.ai);
  const [aiSelectedVertices, setAiSelectedVertices] = useState<number[]>([]);
  const [preview, setPreview] = useState<ScenePreviewResult>(previewProp);
  const [dirty, setDirty] = useState(false);
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);
  const [undoLabel, setUndoLabel] = useState<string | null>(null);
  const [redoLabel, setRedoLabel] = useState<string | null>(null);
  const [baseSha, setBaseSha] = useState<string | null>(open.sha256 ?? null);
  const [fileSize, setFileSize] = useState<number>(open.size);
  const [tool, setTool] = useState<SceneTool>("select");
  const [busy, setBusy] = useState(false);
  const [opError, setOpError] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<{ text: string; kind: "ok" | "info" | "warn" | "err" } | null>(null);
  const [saveDialog, setSaveDialog] = useState<SaveDialogState>(null);
  const [pendingSave, setPendingSave] = useState({ overwriteDisk: false, allowCreate: false });
  const [backupsOpen, setBackupsOpen] = useState(false);
  const dragBaseRef = useRef<ScenePreviewResult["objects"] | null>(null);
  const dirtyRef = useRef(false);
  useEffect(() => {
    dirtyRef.current = dirty;
  }, [dirty]);
  const editable =
    !demo && inTauri && !!workspace && open.writable && open.capabilities.editObjects && open.capabilities.save;
  const actionsRef = useRef<{
    save: () => void;
    undo: () => void;
    redo: () => void;
    duplicate: () => void;
    deleteSel: () => void;
    setTool: (t: SceneTool) => void;
    resetRotation: () => void;
    resetScale: () => void;
    focusSel: () => void;
    clearSel: () => void;
    reload: () => void;
  }>({
    save: () => undefined,
    undo: () => undefined,
    redo: () => undefined,
    duplicate: () => undefined,
    deleteSel: () => undefined,
    setTool: () => undefined,
    resetRotation: () => undefined,
    resetScale: () => undefined,
    focusSel: () => undefined,
    clearSel: () => undefined,
    reload: () => undefined,
  });
  const [mode, setMode] = useState<SceneMode>("objects");
  const [filter, setFilter] = useState("");
  const [typeFilter, setTypeFilter] = useState<number | "all">("all");
  const [showAi, setShowAi] = useState(true);
  const [showGrid, setShowGrid] = useState(true);
  const [showWater, setShowWater] = useState(true);
  const [weather, setWeather] = useState<SceneWeather>({
    preset: "clear",
    density: 0.15,
    fog: 0.2,
    light: 0.75,
    clouds: 0.25,
    windDir: 45,
    timeOfDay: 0.62,
  });
  const [hideOverlay, setHideOverlay] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [bridgeOpen, setBridgeOpen] = useState(false);
  const [meshReport, setMeshReport] = useState<MeshLoadReport | null>(null);
  // Local copy of the scene record so terrain_code saves refresh the modal.
  const [recordNow, setRecordNow] = useState<TableRecord | null>(record ?? null);
  useEffect(() => {
    setRecordNow(record ?? null);
  }, [record]);
  // S19c terrain brush state (visual/per-mode; preview is local while dragging).
  const [textureLayerSpec, setTextureLayerSpec] = useState<number | null>(null);
  const [textureErase, setTextureErase] = useState(false);
  const [elevationMode, setElevationMode] = useState<"raise" | "lower" | "smooth" | "level">(
    "raise",
  );
  const [elevTarget, setElevTarget] = useState("");
  const [onlyThisLayer, setOnlyThisLayer] = useState(false);
  const [brushRadius, setBrushRadius] = useState(3);
  const [brushWeight, setBrushWeight] = useState(0.5);
  const [brushHardness, setBrushHardness] = useState(0.5);
  const [brushStrength, setBrushStrength] = useState(0.5);
  const brushStrokeRef = useRef<{
    base: ScenePreviewResult;
    mode: TerrainBrushMode;
    layerSpec: number;
  } | null>(null);
  const meshCtx = useSceneMeshContext(demo ? null : workspace, demo ? null : open);

  const sceneId = useMemo(() => {
    if (demo) return DEMO_SCENE_ID;
    if (indexEntry?.sceneId) return indexEntry.sceneId;
    if (record?.id) return record.id;
    const stem = open.fileName.replace(/\.sco$/i, "");
    return stem.replace(/^scn_/i, "");
  }, [demo, indexEntry, record, open.fileName]);

  const interiorMeshName = useMemo(
    () => stringField(record, "mesh_name"),
    [record],
  );
  const waterLevelZ = useMemo(() => {
    const raw = fieldRaw(record, "water_level");
    const n = typeof raw === "number" ? raw : raw !== undefined ? Number(raw) : NaN;
    if (!Number.isFinite(n) || n === 0) return null;
    // scenes.toml stores number_milli; display /1000 (unit vs SCO verified only in game).
    return n / 1000;
  }, [record]);

  // Reset transient state when another scene document opens.
  useEffect(() => {
    setSelectedIndex(null);
    setSelectedIds([]);
    setFilter("");
    setTypeFilter("all");
    setMode("objects");
    setInspectorTab("objects");
    setMeshReport(null);
    setSettingsOpen(false);
    setHideOverlay(false);
    setObjects(open.objects);
    setFindings(open.findings);
    setSummary(open.summary);
    setAiInfo(open.ai);
    setAiSelectedVertices([]);
    setPreview(previewProp);
    setDirty(false);
    setCanUndo(false);
    setCanRedo(false);
    setUndoLabel(null);
    setRedoLabel(null);
    setBaseSha(open.sha256 ?? null);
    setFileSize(open.size);
    setTool("select");
    setOpError(null);
    setStatusMsg(null);
    setSaveDialog(null);
    setPendingSave({ overwriteDisk: false, allowCreate: false });
    setBackupsOpen(false);
    setBusy(false);
    dragBaseRef.current = null;
    brushStrokeRef.current = null;
    setTextureLayerSpec(null);
    setTextureErase(false);
    setElevationMode("raise");
    setElevTarget("");
    setOnlyThisLayer(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open.docId]);

  // Global scene shortcuts (skipped while typing in inputs).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      const mod = e.ctrlKey || e.metaKey;
      const a = actionsRef.current;
      if (mod && key === "s") {
        e.preventDefault();
        a.save();
      } else if (mod && key === "z" && !e.shiftKey) {
        e.preventDefault();
        a.undo();
      } else if ((mod && key === "y") || (mod && e.shiftKey && key === "z")) {
        e.preventDefault();
        a.redo();
      } else if (mod && !e.altKey && key === "d") {
        e.preventDefault();
        a.duplicate();
      } else if (e.key === "Delete") {
        e.preventDefault();
        a.deleteSel();
      } else if (saveDialog !== null || backupsOpen || settingsOpen || bridgeOpen) {
        if (e.key === "Escape") {
          e.preventDefault();
          setSaveDialog(null);
          setBackupsOpen(false);
          setSettingsOpen(false);
          setBridgeOpen(false);
        }
        return;
      } else if (mod && !e.altKey && key === "f") {
        e.preventDefault();
        setHideOverlay(false);
        setInspectorTab("objects");
        window.setTimeout(() => filterRef.current?.focus(), 0);
      } else if (mod && e.altKey && key === "o") {
        e.preventDefault();
        if (!demo) setBridgeOpen(true);
      } else if (key === "h") {
        e.preventDefault();
        setHideOverlay((v) => !v);
      } else if (e.key === "Tab") {
        e.preventDefault();
        setShowGrid((v) => !v);
        setShowAi((v) => !v);
      } else if (e.key === "Escape") {
        if (tool !== "select" && tool !== "add") setTool("select");
        else a.clearSel();
      } else if (key === "g") {
        a.setTool("move-xy");
      } else if (key === "t") {
        a.setTool("move-z");
      } else if (key === "x") {
        a.setTool("rotate-x");
      } else if (key === "y" && !mod) {
        a.setTool("rotate-y");
      } else if (key === "z" && !mod) {
        a.setTool("rotate-z");
      } else if (key === "u") {
        a.setTool("rotate-z");
      } else if (key === "b" && !e.altKey) {
        a.setTool("scale");
      } else if (e.altKey && key === "b") {
        e.preventDefault();
        a.resetScale();
      } else if (key === "r") {
        a.resetRotation();
      } else if (key === "f") {
        a.focusSel();
      } else if (key === " ") {
        e.preventDefault();
        a.setTool("add");
        setInspectorTab("add");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tool, demo, backupsOpen, saveDialog, settingsOpen, bridgeOpen]);

  // Dirty guard: tab/window close asks before discarding unsaved edits.
  useEffect(() => {
    if (!editable || !dirty) return;
    const unregister = registerGuard(() => {
      if (!dirtyRef.current) return true;
      return window.confirm(
        `"${sceneId}" sahnesinde kaydedilmemiş değişiklikler var. Yine de kapatılsın mı? (Kaydedilmeyen değişiklikler kaybolur.)`,
      );
    });
    return unregister;
  }, [editable, dirty, registerGuard, sceneId]);

  useEffect(() => {
    if (!editable) return;
    setDirtyPaths(`scene:${open.docId}`, dirty ? [open.relPath] : []);
    return () => setDirtyPaths(`scene:${open.docId}`, []);
  }, [editable, dirty, open.docId, open.relPath, setDirtyPaths]);

  const findingsSorted = useMemo(() => {
    const rank: Record<string, number> = { error: 0, warning: 1, info: 2 };
    return [...findings].sort(
      (a, b) => (rank[a.severity] ?? 9) - (rank[b.severity] ?? 9),
    );
  }, [findings]);
  const errorCount = findingsSorted.filter((f) => f.severity === "error").length;
  const warnCount = findingsSorted.filter((f) => f.severity === "warning").length;

  const filteredObjects = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return objects.filter((o) => {
      if (typeFilter !== "all" && o.typeRaw !== typeFilter) return false;
      if (!needle) return true;
      const hay = [
        String(o.order + 1),
        o.tag,
        `#${o.id}`,
        String(o.id),
        TYPE_LABEL[o.typeRaw] ?? `tür ${o.typeRaw}`,
        o.typeKey,
        fmtPos(o.pos),
      ]
        .join(" ")
        .toLowerCase();
      return hay.includes(needle);
    });
  }, [objects, filter, typeFilter]);

  const selected: SceneObjectDto | null = useMemo(
    () => (selectedIndex === null ? null : objects.find((o) => o.index === selectedIndex) ?? null),
    [objects, selectedIndex],
  );

  const resolveWorkspacePath = (rel: string): string => {
    if (!workspace) return rel;
    const norm = rel.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    return /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
  };

  const copyText = (label: string, text: string) => {
    void navigator.clipboard?.writeText(text).then(
      () => undefined,
      () => undefined,
    );
    void label;
  };

  const aiSummary = summary.ai;
  const terrainSummary = summary.terrain;
  const isOld = open.detect === "v0";
  const isBroken = open.detect === "malformed" || open.detect === "not_sco";
  const showViewport = !isBroken || objects.length > 0 || preview.ai !== null || preview.terrain !== null;

  const terrainModeNote = useMemo(() => {
    if (!terrainSummary.present) {
      return "Bu sahnede zemin bölümü yok (iç mekân ya da terrain'siz dosya); zemin modları kapalıdır.";
    }
    if (terrainSummary.opaque) {
      return "Tanınmayan katman ya da sınır: zemin bölümü ham/opak kabul edildi; zemin düzenlemesi kapalı.";
    }
    return "";
  }, [terrainSummary]);

  const selectSingle = (uid: number | null) => {
    setSelectedIndex(uid);
    setSelectedIds(uid === null ? [] : [uid]);
  };
  const selectFromViewport = (uid: number | null, additive?: boolean) => {
    if (uid === null) {
      if (!additive) selectSingle(null);
      return;
    }
    if (additive) {
      const exists = selectedIds.includes(uid);
      const next = exists ? selectedIds.filter((x) => x !== uid) : [...selectedIds, uid];
      setSelectedIds(next);
      setSelectedIndex(next.length > 0 ? next[next.length - 1]! : null);
      if (!exists) setInspectorTab("properties");
    } else {
      selectSingle(uid);
      setInspectorTab("properties");
    }
  };

  const applyState = (st: SceneStateResult) => {
    setObjects(st.objects);
    setFindings(st.findings);
    setSummary(st.summary);
    if (st.ai) {
      setAiInfo(st.ai);
      setAiSelectedVertices((prev) => prev.filter((i) => i < st.ai.vertices.length));
    }
    setDirty(st.dirty);
    setCanUndo(st.canUndo);
    setCanRedo(st.canRedo);
    setUndoLabel(st.undoLabel ?? null);
    setRedoLabel(st.redoLabel ?? null);
    setBaseSha(st.baseSha256 ?? null);
    setPreview((prev) => ({
      ...prev,
      objects: st.objects.map((o) => ({
        index: o.index,
        typeRaw: o.typeRaw,
        id: o.id,
        tag: o.tag,
        pos: o.pos,
        matrix: o.matrix,
        scale: o.scale ?? [1, 1, 1],
      })),
    }));
    setSelectedIds((prev) => prev.filter((id) => st.objects.some((o) => o.index === id)));
    setSelectedIndex((prev) =>
      prev !== null && st.objects.some((o) => o.index === prev) ? prev : null,
    );
  };

  const apply = async (op: SceneOpPayload): Promise<SceneApplyResult> => {
    if (!editable) {
      const msg = "Salt okur: düzenleme kapalıdır.";
      setOpError(msg);
      throw new Error(msg);
    }
    setBusy(true);
    setOpError(null);
    try {
      const res = await api.sceneApply(open.docId, op);
      applyState(res.state);
      if (
        op.kind === "terrainStroke" ||
        op.kind === "terrainFill" ||
        op.kind === "aiMoveVertices" ||
        op.kind === "terrainOffset"
      ) {
        try {
          const fresh = await api.scenePreview(open.docId);
          setPreview(fresh);
        } catch {
          /* preview refresh is best-effort; state itself is already applied */
        }
      }
      if (res.added.length > 0) {
        setSelectedIds(res.added);
        setSelectedIndex(res.added[res.added.length - 1] ?? null);
      }
      if (res.redoCleared) {
        setStatusMsg({ kind: "info", text: "Yeni düzenleme: yineleme geçmişi temizlendi." });
      } else {
        setStatusMsg(null);
      }
      return res;
    } catch (e: unknown) {
      const raw = e instanceof Error ? e.message : String(e);
      setOpError(humanSceneError(raw));
      throw e instanceof Error ? e : new Error(raw);
    } finally {
      setBusy(false);
    }
  };

  const undo = async () => {
    if (!editable || !canUndo || busy) return;
    setBusy(true);
    setOpError(null);
    try {
      const st = await api.sceneUndo(open.docId);
      applyState(st);
      try {
        setPreview(await api.scenePreview(open.docId));
      } catch {
        /* keep object-only preview if refresh fails */
      }
      setStatusMsg({ kind: "info", text: `Geri alındı: ${undoLabel ?? ""}` });
    } catch (e: unknown) {
      setOpError(humanSceneError(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };
  const redo = async () => {
    if (!editable || !canRedo || busy) return;
    setBusy(true);
    setOpError(null);
    try {
      const st = await api.sceneRedo(open.docId);
      applyState(st);
      try {
        setPreview(await api.scenePreview(open.docId));
      } catch {
        /* keep object-only preview if refresh fails */
      }
      setStatusMsg({ kind: "info", text: `Yinelendi: ${redoLabel ?? ""}` });
    } catch (e: unknown) {
      setOpError(humanSceneError(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusy(false);
    }
  };

  const doSave = async (opts: { acceptWarnings: boolean; overwriteDisk: boolean; allowCreate: boolean }) => {
    if (!editable || busy) return;
    setBusy(true);
    setOpError(null);
    try {
      const res = await api.sceneSave(open.docId, {
        expectedSha256: baseSha,
        acceptWarnings: opts.acceptWarnings,
        overwriteDisk: opts.overwriteDisk,
        allowCreate: opts.allowCreate,
      });
      applyState(res.state);
      setBaseSha(res.sha256);
      setFileSize(res.bytesWritten);
      setSaveDialog(null);
      setPendingSave({ overwriteDisk: false, allowCreate: false });
      setStatusMsg({
        kind: "ok",
        text: `Kaydedildi · ${res.bytesWritten} bayt · sha ${res.sha256.slice(0, 12)}…${
          res.backupId ? ` · önceki hâl yedeklendi (${res.backupId})` : " · yedek yok (yeni dosya)"
        }`,
      });
      onSaved?.();
    } catch (e: unknown) {
      const raw = e instanceof Error ? e.message : String(e);
      const code = errorCode(raw);
      if (code === "SCENE_CONFLICT") {
        const info = parseConflictInfo(raw);
        setPendingSave((p) => ({ ...p, overwriteDisk: opts.overwriteDisk }));
        setSaveDialog({ kind: "conflict", diskSha: info.diskSha, diskSize: info.diskSize });
      } else if (code === "SCENE_WARNINGS") {
        const cnt = /SCENE_WARNINGS:\s*(\d+)/.exec(raw)?.[1];
        setPendingSave((p) => ({
          ...p,
          overwriteDisk: opts.overwriteDisk,
          allowCreate: opts.allowCreate,
        }));
        setSaveDialog({ kind: "warnings", count: cnt ? Number(cnt) : 1 });
      } else if (code === "SCENE_MISSING") {
        setPendingSave((p) => ({ ...p, overwriteDisk: opts.overwriteDisk }));
        setSaveDialog({ kind: "missing" });
      } else {
        setOpError(humanSceneError(raw));
        setStatusMsg({ kind: "err", text: `Kaydedilemedi: ${humanSceneError(raw)}` });
      }
    } finally {
      setBusy(false);
    }
  };
  const requestSave = () => {
    if (!editable) {
      setOpError("Salt okur: kaydetme kapalıdır.");
      return;
    }
    void doSave({
      acceptWarnings: false,
      overwriteDisk: pendingSave.overwriteDisk,
      allowCreate: pendingSave.allowCreate,
    });
  };

  const deleteSelected = () => {
    if (!editable || selectedIds.length === 0 || busy) return;
    const n = selectedIds.length;
    if (!window.confirm(`${n} nesne silinecek. Silme geri alınabilir. Devam edilsin mi?`)) return;
    void apply({ kind: "deleteObjects", ids: selectedIds })
      .then(() => {
        selectSingle(null);
        setStatusMsg({ kind: "info", text: `${n} nesne silindi (geri al: Ctrl+Z).` });
      })
      .catch(() => undefined);
  };
  const duplicateSelected = () => {
    if (!editable || selectedIds.length === 0 || busy) return;
    void apply({ kind: "duplicateObjects", ids: selectedIds, offset: [0.5, 0.5, 0] }).catch(
      () => undefined,
    );
  };
  const focusSelected = () => {
    if (selectedIndex !== null) viewportRef.current?.focusObject(selectedIndex);
    else viewportRef.current?.frameAll();
  };
  const reloadFromDisk = () => {
    if (onReload) {
      void onReload();
    } else {
      setStatusMsg({
        kind: "warn",
        text: "Belgeyi diskten yeniden yüklemek için kaynak listesinden sahneyi yeniden açın.",
      });
    }
  };
  const addPlacement: [number, number, number] = selected
    ? [selected.pos[0], selected.pos[1], selected.pos[2]]
    : preview.bounds
      ? [
          (preview.bounds.min[0] + preview.bounds.max[0]) / 2,
          (preview.bounds.min[1] + preview.bounds.max[1]) / 2,
          Math.max(0, preview.bounds.min[2]),
        ]
      : [0, 0, 0];

  // ---- S19c terrain brushes / fills / 2D preview --------------------------
  const textureLayerOptions = useMemo(
    () => terrainSummary.layers.filter((l) => l.kind === "u8" && l.enabled !== 0 && l.hasCells),
    [terrainSummary.layers],
  );
  const colorLayerOption = useMemo(
    () =>
      terrainSummary.layers.find((l) => l.kind === "u32" && l.enabled !== 0 && l.hasCells) ?? null,
    [terrainSummary.layers],
  );
  const elevationLayerOption = useMemo(
    () =>
      terrainSummary.layers.find((l) => l.kind === "f32" && l.enabled !== 0 && l.hasCells) ?? null,
    [terrainSummary.layers],
  );
  useEffect(() => {
    if (textureLayerSpec === null || !textureLayerOptions.some((l) => l.specNo === textureLayerSpec)) {
      setTextureLayerSpec(textureLayerOptions[0]?.specNo ?? null);
    }
  }, [textureLayerOptions, textureLayerSpec]);
  const canTextureBrush =
    editable &&
    open.capabilities.editTerrainTexture &&
    terrainSummary.present &&
    !terrainSummary.opaque &&
    textureLayerOptions.length > 0 &&
    textureLayerSpec !== null;
  const canElevationBrush =
    editable &&
    open.capabilities.editTerrainElevation &&
    terrainSummary.present &&
    !terrainSummary.opaque &&
    elevationLayerOption !== null;
  const colorGateReason =
    open.capabilities.editTerrainColorReason ??
    "Renk fırçası kapalı: kanal sırası ve boş hücre yorumu oyunda doğrulanmadı (CHECKUP #5).";
  const elevTargetParsed = useMemo((): { value: number | null; error: string | null } => {
    const raw = elevTarget.trim();
    if (!raw) return { value: null, error: null };
    const n = Number(raw.replace(",", "."));
    if (!Number.isFinite(n)) return { value: null, error: "Sayı değil" };
    if (n < -1000 || n > 1000) return { value: null, error: "Sınır dışı (−1000…+1000 m)" };
    return { value: n, error: null };
  }, [elevTarget]);
  const displayLayerSpec =
    mode === "texture"
      ? textureLayerSpec
      : mode === "elevation"
        ? (elevationLayerOption?.specNo ?? null)
        : mode === "color"
          ? (colorLayerOption?.specNo ?? null)
          : null;
  const terrainLayerFilter = onlyThisLayer
    ? mode === "texture"
      ? textureLayerSpec
      : mode === "elevation"
        ? (elevationLayerOption?.specNo ?? null)
        : mode === "color"
          ? (colorLayerOption?.specNo ?? null)
          : null
    : null;
  const brushConfig: ViewportBrushConfig | null = useMemo(() => {
    if (mode === "texture" && canTextureBrush && textureLayerSpec !== null) {
      return {
        layerSpec: textureLayerSpec,
        mode: textureErase ? "erase" : "paint",
        radius: brushRadius,
        hardness: brushHardness,
      };
    }
    if (
      mode === "elevation" &&
      canElevationBrush &&
      elevationLayerOption &&
      !elevTargetParsed.error
    ) {
      return {
        layerSpec: elevationLayerOption.specNo,
        mode: elevationMode,
        radius: brushRadius,
        hardness: brushHardness,
      };
    }
    return null;
  }, [
    mode,
    canTextureBrush,
    textureLayerSpec,
    textureErase,
    canElevationBrush,
    elevationLayerOption,
    elevationMode,
    elevTargetParsed.error,
    brushRadius,
    brushHardness,
  ]);
  const onBrushStart = (modeOverride: TerrainBrushMode) => {
    if (!brushConfig) return;
    brushStrokeRef.current = {
      base: preview,
      mode: modeOverride,
      layerSpec: brushConfig.layerSpec,
    };
  };
  const onBrushMove = (samples: Array<[number, number]>) => {
    const st = brushStrokeRef.current;
    if (!st) return;
    const next = applyTerrainStrokePreview(st.base, {
      layerSpec: st.layerSpec,
      mode: st.mode,
      samples,
      radius: brushRadius,
      weight: brushWeight,
      hardness: brushHardness,
      strength: brushStrength,
      targetLevel: st.mode === "level" ? elevTargetParsed.value : null,
    });
    setPreview(next);
  };
  const onBrushCancel = () => {
    const st = brushStrokeRef.current;
    brushStrokeRef.current = null;
    if (st) setPreview(st.base);
  };
  const onBrushCommit = (samples: Array<[number, number]>, modeUsed: TerrainBrushMode) => {
    const st = brushStrokeRef.current;
    brushStrokeRef.current = null;
    if (!st) return;
    if (!editable || !brushConfig) {
      setPreview(st.base);
      return;
    }
    const op: SceneOpPayload = {
      kind: "terrainStroke",
      layerSpec: st.layerSpec,
      mode: modeUsed,
      samples,
      radius: brushRadius,
      weight: brushWeight,
      hardness: brushHardness,
      strength: modeUsed === "raise" || modeUsed === "lower" ? brushStrength : null,
      targetLevel: modeUsed === "level" ? elevTargetParsed.value : null,
    };
    void apply(op).catch(() => {
      setPreview(st.base);
    });
  };
  const fillWithConfirm = (op: SceneOpPayload, question: string) => {
    if (!editable || busy) return;
    if (!window.confirm(question)) return;
    void apply(op).catch(() => undefined);
  };
  const snapAllObjects = () => {
    if (!editable || busy || objects.length === 0) return;
    void apply({ kind: "snapToGround", ids: objects.map((o) => o.index), zOffset: 0 }).catch(
      () => undefined,
    );
  };

  actionsRef.current = {
    save: () => requestSave(),
    undo: () => void undo(),
    redo: () => void redo(),
    duplicate: () => duplicateSelected(),
    deleteSel: () => deleteSelected(),
    setTool: (t) => {
      if (!editable) return;
      setTool(t);
      if (t === "add") setInspectorTab("add");
    },
    resetRotation: () => {
      if (editable && selectedIds.length > 0) {
        void apply({ kind: "resetRotation", ids: selectedIds }).catch(() => undefined);
      }
    },
    resetScale: () => {
      if (editable && selectedIds.length > 0 && open.version !== 2) {
        void apply({ kind: "resetScale", ids: selectedIds }).catch(() => undefined);
      }
    },
    focusSel: () => focusSelected(),
    clearSel: () => selectSingle(null),
    reload: () => reloadFromDisk(),
  };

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
      {/* Document header */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 10px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
          flexWrap: "wrap",
        }}
      >
        {onBack && (
          <button type="button" className="uw-btn uw-btn-sm" onClick={onBack}>
            <ArrowLeft size={12} /> Kaynaklar
          </button>
        )}
        <span className="uw-heading" style={{ fontSize: "var(--fs-md)" }}>
          Sahne: <span className="mono">{sceneId}</span>
        </span>
        <span className="uw-badge">{detectLabel(open.detect, open.version)}</span>
        {editable ? (
          <span
            className="uw-badge"
            title={dirty ? "Kaydedilmemiş değişiklik var (Ctrl+S kaydet)" : "Diskteki kopyayla aynı"}
            style={{
              color: dirty ? "var(--warning, #d9a441)" : "var(--ok, #7ec699)",
              borderColor: dirty ? "var(--warning, #d9a441)" : undefined,
            }}
          >
            {dirty ? "Değişti ●" : "Kayıtlı ✓"}
          </span>
        ) : (
          <span className="uw-badge" title="Bu belgede düzenleme yazma kapalıdır">
            Salt okur
          </span>
        )}
        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          {open.relPath}
        </span>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          {fmtBytes(fileSize)}
          {baseSha ? ` · sha ${baseSha.slice(0, 10)}…` : ""}
          {undoLabel ? ` · son: ${undoLabel}` : ""}
        </span>
        <span style={{ flex: 1 }} />
        {record && !demo && (
          <>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              onClick={() =>
                openPanel("tables", {
                  title: "Tablo Editörü",
                  params: {
                    table: "scenes",
                    id: record.id,
                    file: record.file,
                    mode: record.mode,
                    kind: record.kind,
                  },
                })
              }
            >
              Kayıt Atölyesinde Aç
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              onClick={() =>
                openEditor(resolveWorkspacePath(record.file), record.line > 0 ? record.line : undefined)
              }
            >
              Kodu Aç
            </button>
          </>
        )}
        {!demo && inTauri && workspace && (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            onClick={() => setBackupsOpen(true)}
            title="Yedekler, geri yükleme ve .sco içe alma"
          >
            <Archive size={12} /> Yedekler
          </button>
        )}
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!editable || !canUndo || busy}
          onClick={() => void undo()}
          title={undoLabel ? `Geri al: ${undoLabel} (Ctrl+Z)` : "Geri al (Ctrl+Z)"}
        >
          <Undo2 size={12} /> Geri Al
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!editable || !canRedo || busy}
          onClick={() => void redo()}
          title={redoLabel ? `Yinele: ${redoLabel} (Ctrl+Y)` : "Yinele (Ctrl+Y)"}
        >
          <Redo2 size={12} /> Yinele
        </button>
        <button
          type="button"
          className={dirty && editable ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
          disabled={!editable || busy}
          onClick={() => requestSave()}
          title={
            editable
              ? "Kaydet (Ctrl+S): doğrula → yedekle → atomik yaz → diskten doğrula"
              : "Salt okur: kaydetme kapalıdır"
          }
        >
          <Save size={12} /> {busy ? "…" : "Kaydet"}
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={demo || !inTauri || !workspace}
          onClick={() => void runBuild()}
          title="uw build (Ctrl+Shift+B ile aynı iş)"
        >
          Derle
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-primary uw-btn-sm"
          disabled={demo || !inTauri || !workspace}
          onClick={() => setBridgeOpen(true)}
          title="Oyunda Dene (Edit Mode) — Ctrl+Alt+O"
        >
          <Play size={12} /> Oyunda Dene (Edit Mode)
        </button>
      </div>

      {/* Read-only / diagnosis banner (editable documents stay uncluttered) */}
      {(!editable || open.detectReason) && (
        <div
          className="uw-banner"
          style={{
            margin: "6px 10px 0",
            fontSize: "var(--fs-md)",
            display: "flex",
            gap: 8,
            alignItems: "flex-start",
            flexShrink: 0,
          }}
        >
          {isOld || isBroken ? (
            <ShieldAlert size={14} style={{ flexShrink: 0, marginTop: 1 }} />
          ) : (
            <Info size={14} style={{ flexShrink: 0, marginTop: 1 }} />
          )}
          <div style={{ flex: 1 }}>
            <div>{open.reason}</div>
            {open.detectReason && open.detectReason !== open.reason && (
              <div className="mono" style={{ color: "var(--muted)", marginTop: 2 }}>
                {open.detectReason}
              </div>
            )}
            {(isOld || (open.version !== null && open.version < 4)) && !isBroken && !demo && (
              <div style={{ marginTop: 4 }}>
                <strong>Edit Mode'da açıp yeniden kaydet:</strong> Oyunda Dene → launcher'da
                "Allow Edit mode" → sahneye gir → Ctrl+E → değiştir → çıkarken kaydet. Studio bu
                sürümü kendisi yükseltmez; eski dosya korunur.
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ marginLeft: 8 }}
                  onClick={() => setBridgeOpen(true)}
                >
                  <Play size={11} /> Oyunda Dene (Edit Mode)
                </button>
              </div>
            )}
          </div>
        </div>
      )}
      {editable && open.version !== null && open.version < 4 && (
        <div className="uw-banner" style={{ margin: "6px 10px 0", fontSize: "var(--fs-sm)", flexShrink: 0 }}>
          <Info size={13} style={{ flexShrink: 0 }} />
          <span>
            Bu dosya v{open.version} biçiminde: düzenleme <strong>kendi sürümünde</strong> yazılır,
            otomatik v4 yükseltme yapılmaz. AI mesh ve zemin bölümleri ham korunur.
            {open.version === 2 ? " v2'de ölçek alanı yoktur." : ""}
          </span>
        </div>
      )}
      {opError && (
        <div
          className="uw-banner uw-banner-error"
          style={{ margin: "6px 10px 0", fontSize: "var(--fs-sm)", flexShrink: 0, whiteSpace: "pre-wrap" }}
        >
          <ShieldAlert size={13} style={{ flexShrink: 0 }} />
          <span style={{ flex: 1 }}>{opError}</span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => setOpError(null)}>
            Kapat
          </button>
        </div>
      )}
      {statusMsg && (
        <div
          className="uw-banner"
          style={{
            margin: "6px 10px 0",
            fontSize: "var(--fs-sm)",
            flexShrink: 0,
            borderColor:
              statusMsg.kind === "ok"
                ? "var(--ok, #7ec699)"
                : statusMsg.kind === "err"
                  ? "var(--error, #e06c75)"
                  : undefined,
          }}
        >
          <Info size={13} style={{ flexShrink: 0 }} />
          <span style={{ flex: 1 }}>{statusMsg.text}</span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => setStatusMsg(null)}>
            Kapat
          </button>
        </div>
      )}

      {/* Mode toolbar */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 4,
          padding: "6px 10px 4px",
          flexWrap: "wrap",
        }}
      >
        {MODES.map((m) => (
          <button
            key={m.id}
            type="button"
            className={`uw-pill ${mode === m.id || (m.id === "ai" && inspectorTab === "ai") ? "active" : ""}`}
            onClick={() => {
              setMode(m.id);
              setOnlyThisLayer(false);
              if (m.id === "ai") setInspectorTab("ai");
            }}
          >
            {m.label}
          </button>
        ))}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          onClick={() => setSettingsOpen(true)}
        >
          <Settings size={12} /> Sahne Ayarları
        </button>
      </div>

      {/* Contextual read-only mode strip */}
      <div
        style={{
          flexShrink: 0,
          margin: "0 10px 6px",
          padding: "5px 9px",
          borderRadius: 4,
          background: "var(--bg)",
          border: "1px solid var(--border)",
          fontSize: "var(--fs-sm)",
          color: "var(--muted)",
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
        }}
      >
        {mode === "objects" && (editable ? (
          <>
            <span style={{ color: "var(--text)" }}>Araç:</span>
            {(
              [
                "select",
                "move-xy",
                "move-z",
                "rotate-x",
                "rotate-y",
                "rotate-z",
                "scale",
                "add",
              ] as SceneTool[]
            ).map((t) => (
              <button
                key={t}
                type="button"
                className={`uw-pill ${tool === t ? "active" : ""}`}
                style={{ fontSize: "var(--fs-xs)", padding: "2px 7px" }}
                onClick={() => {
                  setTool(t);
                  if (t === "add") setInspectorTab("add");
                }}
                title={TOOL_LABEL[t]}
              >
                {TOOL_LABEL[t]}
              </button>
            ))}
            <span style={{ flex: 1 }} />
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              Sol/sağ tık: seç · Ctrl+sağ tık: çoklu · G/T sürükle: taşı · X/Y/Z sürükle: döndür · B
              sürükle: ölçekle · Space: ekle · Esc: aracı bırak
            </span>
          </>
        ) : (
          <span>
            Nesneler modu salt okur: seçim ve inceleme açık; taşıma/döndürme/ölçekleme/ekleme/silme
            bu belgede kapalıdır. Sol tık veya sağ tık: nesne seç.
          </span>
        ))}
        {mode === "texture" && (terrainModeNote ? (
          <span>{terrainModeNote}</span>
        ) : (
          <>
            <LayerPills
              layers={textureLayerOptions}
              value={textureLayerSpec}
              onChange={setTextureLayerSpec}
              disabled={!canTextureBrush}
              emptyText="Bu sahnede etkin doku katmanı yok."
            />
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input
                type="checkbox"
                checked={textureErase}
                disabled={!canTextureBrush}
                onChange={(e) => setTextureErase(e.target.checked)}
              />
              Silgi
            </label>
            <BrushSlider
              label="Yarıçap"
              value={brushRadius}
              min={0.5}
              max={64}
              step={0.5}
              onChange={setBrushRadius}
              format={(v) => `${v} m`}
              disabled={!canTextureBrush}
              title="Fırça yarıçapı (dünya birimi)"
            />
            <BrushSlider
              label="Ağırlık"
              value={brushWeight}
              min={0}
              max={1}
              step={0.05}
              onChange={setBrushWeight}
              format={(v) => `${Math.round(v * 100)}%`}
              disabled={!canTextureBrush}
            />
            <BrushSlider
              label="Sertlik"
              value={brushHardness}
              min={0}
              max={1}
              step={0.05}
              onChange={setBrushHardness}
              format={(v) => `${Math.round(v * 100)}%`}
              disabled={!canTextureBrush}
            />
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input
                type="checkbox"
                checked={onlyThisLayer}
                onChange={(e) => setOnlyThisLayer(e.target.checked)}
              />
              Yalnız bu katmanı göster
            </label>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!canTextureBrush || busy || textureLayerSpec === null}
              onClick={() =>
                textureLayerSpec !== null &&
                fillWithConfirm(
                  { kind: "terrainFill", layerSpec: textureLayerSpec, mode: "paint", value: 0 },
                  "Seçili doku katmanının tüm hücreleri 255 yapılacak. Devam edilsin mi? (Tek adımda geri alınabilir.)",
                )
              }
              title="Seçili doku katmanını tüm zeminde doldur"
            >
              Tümünü Doldur
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!canTextureBrush || busy || textureLayerSpec === null}
              onClick={() =>
                textureLayerSpec !== null &&
                fillWithConfirm(
                  { kind: "terrainFill", layerSpec: textureLayerSpec, mode: "erase", value: 0 },
                  "Seçili doku katmanının tüm hücreleri temizlenecek (0). Devam edilsin mi? (Tek adımda geri alınabilir.)",
                )
              }
            >
              Temizle
            </button>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", flexBasis: "100%" }}>
              {canTextureBrush
                ? "Sağ tık sürükle: boya · Alt+sağ tık: sil · Esc / Alt+orta: darbeyi iptal et · Ctrl+Z: geri al · Katman ekleme/silme kapalıdır."
                : editable
                  ? "Doku fırçası bu sahnede kapalı (etkin doku katmanı yok ya da salt okur)."
                  : "Salt okur: doku fırçası kapalı; inceleme için katmanlar yukarıda listelenir."}
            </span>
          </>
        ))}
        {mode === "color" && (
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled
              title={colorGateReason}
              aria-disabled="true"
            >
              Renk Fırçası (kapalı)
            </button>
            <span style={{ color: "var(--warning, #d9a441)" }}>{colorGateReason}</span>
            <span>
              {colorLayerOption
                ? `Renk katmanı: spec ${colorLayerOption.specNo} · ${fmtNum(colorLayerOption.cellCount)} hücre ham u32 · önizlemedeki tint varsayımsaldır.`
                : "Bu sahnede renk katmanı yok."}
              {terrainModeNote ? ` ${terrainModeNote}` : ""} Oyun kanıtı: CHECKUP #5 (renk katmanı
              round-trip) tamamlanınca açılır.
            </span>
          </span>
        )}
        {mode === "elevation" && (terrainModeNote ? (
          <span>{terrainModeNote}</span>
        ) : !elevationLayerOption ? (
          <span>
            Bu sahnede yükseklik katmanı (−7793) yok; düz z=0 referansı gösteriliyor. Yükseltme
            fırçası için Edit Mode'da dış mekânda yükseltme oluşturup kaydedin.
          </span>
        ) : (
          <>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>Alt mod:</span>
            {(
              [
                ["raise", "Yükselt"],
                ["lower", "Alçalt"],
                ["smooth", "Yumuşat (Smooth)"],
                ["level", "Seviye (Level)"],
              ] as Array<["raise" | "lower" | "smooth" | "level", string]>
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`uw-pill ${elevationMode === id ? "active" : ""}`}
                style={{ fontSize: "var(--fs-xs)", padding: "2px 7px" }}
                disabled={!canElevationBrush}
                onClick={() => setElevationMode(id)}
              >
                {label}
              </button>
            ))}
            <BrushSlider
              label="Yarıçap"
              value={brushRadius}
              min={0.5}
              max={64}
              step={0.5}
              onChange={setBrushRadius}
              format={(v) => `${v} m`}
              disabled={!canElevationBrush}
            />
            <BrushSlider
              label="Ağırlık"
              value={brushWeight}
              min={0}
              max={1}
              step={0.05}
              onChange={setBrushWeight}
              format={(v) => `${Math.round(v * 100)}%`}
              disabled={!canElevationBrush}
            />
            <BrushSlider
              label="Sertlik"
              value={brushHardness}
              min={0}
              max={1}
              step={0.05}
              onChange={setBrushHardness}
              format={(v) => `${Math.round(v * 100)}%`}
              disabled={!canElevationBrush}
            />
            {(elevationMode === "raise" || elevationMode === "lower") && (
              <BrushSlider
                label="Güç"
                value={brushStrength}
                min={0.05}
                max={10}
                step={0.05}
                onChange={setBrushStrength}
                format={(v) => `${v.toFixed(2)} m`}
                disabled={!canElevationBrush}
                title="Tam etkide yükseklik değişimi (m); güvenli sınır −1000…+1000 m"
              />
            )}
            {elevationMode === "level" && (
              <label
                style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}
                title="Boş bırakılırsa darbenin ilk noktasındaki yükseklik hedef olur"
              >
                Hedef yükseklik (m)
                <input
                  type="number"
                  step={0.1}
                  min={-1000}
                  max={1000}
                  value={elevTarget}
                  disabled={!canElevationBrush}
                  onChange={(e) => setElevTarget(e.target.value)}
                  placeholder="boş = ilk nokta"
                  style={{
                    width: 96,
                    height: 22,
                    fontSize: "var(--fs-sm)",
                    background: "var(--surface)",
                    color: "var(--text)",
                    border: `1px solid ${elevTargetParsed.error ? "var(--error, #e06c75)" : "var(--border)"}`,
                    borderRadius: 4,
                  }}
                />
                {elevTargetParsed.error && (
                  <span style={{ color: "var(--error, #e06c75)", fontSize: "var(--fs-xs)" }}>
                    {elevTargetParsed.error}
                  </span>
                )}
              </label>
            )}
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input
                type="checkbox"
                checked={onlyThisLayer}
                onChange={(e) => setOnlyThisLayer(e.target.checked)}
              />
              Yalnız bu katmanı göster
            </label>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!canElevationBrush || busy || !!elevTargetParsed.error}
              onClick={() =>
                fillWithConfirm(
                  {
                    kind: "terrainFill",
                    layerSpec: elevationLayerOption.specNo,
                    mode: "level",
                    value: elevTargetParsed.value ?? 0,
                  },
                  `Tüm yükseklik ızgarası ${elevTargetParsed.value ?? 0} m seviyesine düzleştirilecek. Devam edilsin mi? (Tek adımda geri alınabilir.)`,
                )
              }
              title="Tüm yüksekliği hedef seviyeye eşitle"
            >
              Tümünü Düzle
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!editable || busy || objects.length === 0}
              onClick={snapAllObjects}
              title="Tüm nesnelerin z konumunu yükseklik katmanına göre ayarlar (AI'ya dokunmaz)"
            >
              Nesneleri Zemine Oturt ({objects.length})
            </button>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", flexBasis: "100%" }}>
              {canElevationBrush
                ? `Yükseklik: ${terrainSummary.width} × ${terrainSummary.height} f32 ızgara · güvenli sınır −1000…+1000 m · Sağ tık sürükle: uygula · Esc / Alt+orta: iptal · Ctrl+Z: geri al`
                : "Salt okur: yükseltme fırçası kapalı; ızgara inceleme amaçlı gösterilir."}
            </span>
          </>
        ))}
        {mode === "ai" && (
          <span>
            {open.detect === "v3"
              ? "v3'te AI mesh bölümü yoktur (gerçek örnekte gözlenmedi)."
              : open.detect === "v0" || open.detect === "v2"
                ? `${open.detect} biçiminde AI mesh yoktur.`
                : aiSummary.present
                  ? `AI mesh: ${fmtNum(aiSummary.vertices)} köşe · ${fmtNum(aiSummary.edges)} kenar · ${fmtNum(
                      aiSummary.faces,
                    )} yüz · kodlama: ${aiSummary.encoding}${
                      aiSummary.empty ? " (boş)" : ""
                    }. Düzenleme S19d'de (köşe taşıma P1, topoloji P2 kapılı).`
                  : "AI mesh bölümü yok."}
          </span>
        )}
        {mode === "weather" && (
          <span style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              Ön ayar
              <select
                value={weather.preset}
                onChange={(e) =>
                  setWeather((w) => ({ ...w, preset: e.target.value as WeatherPreset }))
                }
                style={{
                  background: "var(--surface)",
                  color: "var(--text)",
                  border: "1px solid var(--border)",
                  borderRadius: 4,
                  height: 22,
                  fontSize: "var(--fs-sm)",
                }}
              >
                {WEATHER_PRESETS.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
            </label>
            <BrushSlider
              label="Yağış"
              value={weather.density}
              min={0}
              max={1}
              step={0.05}
              onChange={(v) => setWeather((w) => ({ ...w, density: v }))}
              format={(v) => `${Math.round(v * 100)}%`}
              title="Yağmur/kar yoğunluğu (görsel taklit)"
            />
            <BrushSlider
              label="Sis"
              value={weather.fog}
              min={0}
              max={1}
              step={0.05}
              onChange={(v) => setWeather((w) => ({ ...w, fog: v }))}
              format={(v) => `${Math.round(v * 100)}%`}
            />
            <BrushSlider
              label="Işık"
              value={weather.light}
              min={0}
              max={1}
              step={0.05}
              onChange={(v) => setWeather((w) => ({ ...w, light: v }))}
              format={(v) => `${Math.round(v * 100)}%`}
            />
            <BrushSlider
              label="Bulut"
              value={weather.clouds}
              min={0}
              max={1}
              step={0.05}
              onChange={(v) => setWeather((w) => ({ ...w, clouds: v }))}
              format={(v) => `${Math.round(v * 100)}%`}
            />
            <BrushSlider
              label="Rüzgâr"
              value={weather.windDir}
              min={0}
              max={360}
              step={5}
              onChange={(v) => setWeather((w) => ({ ...w, windDir: v }))}
              format={(v) => `${Math.round(v)}°`}
            />
            <BrushSlider
              label="Gün saati"
              value={weather.timeOfDay}
              min={0}
              max={1}
              step={0.02}
              onChange={(v) => setWeather((w) => ({ ...w, timeOfDay: v }))}
              format={(v) => `${Math.round(v * 24)}:00`}
            />
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              onClick={() =>
                setWeather({
                  preset: "clear",
                  density: 0.15,
                  fog: 0.2,
                  light: 0.75,
                  clouds: 0.25,
                  windDir: 45,
                  timeOfDay: 0.62,
                })
              }
            >
              Sıfırla
            </button>
            <span style={{ color: "var(--warning, #d9a441)" }}>
              Hava .sco'ya yazılmaz; kalıcı olması için mission template koduna yazılmalıdır
              (Edit Weather). Görsel taklittir; geri alma/kirli durumunu etkilemez.
            </span>
          </span>
        )}
      </div>

      {/* Body: viewport + inspector */}
      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        <div style={{ flex: 1, minWidth: 0, minHeight: 0, position: "relative" }}>
          {showViewport ? (
            <SceneViewport
              ref={viewportRef}
              open={open}
              preview={preview}
              selectedIndex={selectedIndex}
              onSelect={(index, additive) => selectFromViewport(index, additive)}
              selectedIds={selectedIds}
              tool={mode === "objects" && editable ? tool : "select"}
              onTransformPreview={
                editable
                  ? (ids, delta) => {
                      if (!dragBaseRef.current) {
                        dragBaseRef.current = preview.objects.map((o) => ({ ...o }));
                      }
                      const base = dragBaseRef.current;
                      setPreview((prev) => ({
                        ...prev,
                        objects: base.map((o) =>
                          ids.includes(o.index)
                            ? {
                                ...o,
                                pos: [
                                  o.pos[0] + delta[0],
                                  o.pos[1] + delta[1],
                                  o.pos[2] + delta[2],
                                ] as [number, number, number],
                              }
                            : o,
                        ),
                      }));
                    }
                  : undefined
              }
              onTransformCommit={
                editable
                  ? (ids, delta) => {
                      dragBaseRef.current = null;
                      void apply({ kind: "setPosition", ids, delta }).catch(() => {
                        setPreview((prev) => ({
                          ...prev,
                          objects: objects.map((o) => ({
                            index: o.index,
                            typeRaw: o.typeRaw,
                            id: o.id,
                            tag: o.tag,
                            pos: o.pos,
                            matrix: o.matrix,
                            scale: o.scale ?? [1, 1, 1],
                          })),
                        }));
                      });
                    }
                  : undefined
              }
              onRotateCommit={
                editable
                  ? (ids, axis, degrees) => {
                      void apply({ kind: "rotate", ids, axis, degrees }).catch(() => undefined);
                    }
                  : undefined
              }
              onScaleCommit={
                editable
                  ? (ids, factor) => {
                      void apply({
                        kind: "scaleBy",
                        ids,
                        factor: [factor, factor, factor],
                      }).catch(() => undefined);
                    }
                  : undefined
              }
              showAi={showAi}
              showGrid={showGrid}
              showWater={showWater}
              weather={weather}
              terrainLayerFilter={terrainLayerFilter}
              brush={brushConfig}
              onBrushStart={onBrushStart}
              onBrushMove={onBrushMove}
              onBrushCommit={onBrushCommit}
              onBrushCancel={onBrushCancel}
              hideOverlay={hideOverlay}
              interiorMeshName={demo ? null : interiorMeshName}
              waterLevelZ={demo ? null : waterLevelZ}
              resolver={demo ? null : meshCtx.resolver}
              onMeshReport={setMeshReport}
              aiSelected={aiSelectedVertices}
            />
          ) : (
            <div
              style={{
                height: "100%",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                color: "var(--muted)",
                fontSize: "var(--fs-md)",
                padding: 24,
                textAlign: "center",
              }}
            >
              Bu dosya 3B önizlenemiyor: {open.detectReason ?? open.reason}
            </div>
          )}
          {showViewport && !hideOverlay && (mode === "texture" || mode === "elevation" || mode === "color") && (
            <div style={{ position: "absolute", right: 8, bottom: 36, zIndex: 3 }}>
              <Terrain2DPreview preview={preview} layerSpec={displayLayerSpec} />
            </div>
          )}
          {hideOverlay && (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ position: "absolute", right: 8, top: 8, zIndex: 4 }}
              onClick={() => setHideOverlay(false)}
            >
              Arayüzü göster (H)
            </button>
          )}
          {showViewport && (
            <div
              style={{
                position: "absolute",
                left: 8,
                bottom: 8,
                zIndex: 3,
                display: "flex",
                gap: 4,
              }}
            >
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ padding: "2px 6px", fontSize: "var(--fs-sm)" }}
                onClick={() => {
                  setShowAi((v) => !v);
                }}
                title="AI mesh katmanı (Tab ile de değişir)"
              >
                AI {showAi ? "açık" : "kapalı"}
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ padding: "2px 6px", fontSize: "var(--fs-sm)" }}
                onClick={() => setShowGrid((v) => !v)}
                title="Izgara / yardımcılar"
              >
                Izgara {showGrid ? "açık" : "kapalı"}
              </button>
              {waterLevelZ !== null && (
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ padding: "2px 6px", fontSize: "var(--fs-sm)" }}
                  onClick={() => setShowWater((v) => !v)}
                >
                  Su {showWater ? "açık" : "kapalı"}
                </button>
              )}
            </div>
          )}
        </div>

        {!hideOverlay && (
          <div
            style={{
              width: 340,
              flexShrink: 0,
              borderLeft: "1px solid var(--border)",
              display: "flex",
              flexDirection: "column",
              minHeight: 0,
              background: "var(--surface)",
            }}
          >
            {/* Inspector tabs */}
            <div
              style={{
                display: "flex",
                gap: 2,
                padding: "5px 6px",
                borderBottom: "1px solid var(--border)",
                flexWrap: "wrap",
              }}
            >
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "objects" ? "active" : ""}`}
                onClick={() => setInspectorTab("objects")}
              >
                Nesneler <span className="uw-num">({fmtNum(objects.length)})</span>
              </button>
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "properties" ? "active" : ""}`}
                onClick={() => setInspectorTab("properties")}
              >
                Özellikler
              </button>
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "diagnostics" ? "active" : ""}`}
                onClick={() => setInspectorTab("diagnostics")}
                title={`${errorCount} hata · ${warnCount} uyarı`}
              >
                Teşhis{" "}
                <span className="uw-num">
                  ({findingsSorted.length}
                  {errorCount > 0 ? ` · ${errorCount} hata` : ""})
                </span>
              </button>
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "add" ? "active" : ""}`}
                onClick={() => setInspectorTab("add")}
                title="Ekleme kütüphanesi: Scene Props / Entry / Item / Plants / Passage"
              >
                Ekle
              </button>
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "ai" ? "active" : ""}`}
                onClick={() => setInspectorTab("ai")}
                title="AI mesh köşe taşıma, teşhis, OBJ, heightmap, prefab"
              >
                AI Araçları
              </button>
            </div>

            {inspectorTab === "ai" && (
              <div className="uw-scroll" style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "8px 10px" }}>
                <AiTools
                  docId={open.docId}
                  editable={editable}
                  ai={aiInfo}
                  preview={preview}
                  capabilities={open.capabilities}
                  version={open.version}
                  detect={open.detect}
                  hasElevation={terrainSummary.hasElevation}
                  terrainWidth={terrainSummary.width}
                  terrainHeight={terrainSummary.height}
                  selectedObjectIds={selectedIds}
                  aiSelected={aiSelectedVertices}
                  setAiSelected={setAiSelectedVertices}
                  apply={apply}
                  onState={applyState}
                  onPreview={async () => {
                    try {
                      setPreview(await api.scenePreview(open.docId));
                    } catch {
                      /* preview refresh is best-effort */
                    }
                  }}
                  onStatus={(text, kind) => setStatusMsg({ text, kind })}
                />
              </div>
            )}

            {inspectorTab === "objects" && (
              <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
                <div style={{ padding: "6px 8px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Prop {fmtNum(summary.typeCounts.prop)} · Entry {fmtNum(summary.typeCounts.entry)} ·
                  Item {fmtNum(summary.typeCounts.item)} · Bitki {fmtNum(summary.typeCounts.plant)} ·
                  Passage {fmtNum(summary.typeCounts.passage)}
                  {summary.typeCounts.unknown + summary.typeCounts.unused > 0
                    ? ` · Diğer ${fmtNum(
                        summary.typeCounts.unknown + summary.typeCounts.unused,
                      )}`
                    : ""}
                  {selectedIds.length > 1 ? ` · Seçili ${selectedIds.length}` : ""}
                </div>
                <div style={{ display: "flex", gap: 4, padding: "0 8px 4px" }}>
                  <div className="uw-search" style={{ flex: 1, height: 24 }}>
                    <ListFilter size={11} color="var(--faint)" />
                    <input
                      ref={filterRef}
                      value={filter}
                      onChange={(e) => setFilter(e.target.value)}
                      placeholder="Ad, tür, id, konum ara… (Ctrl+F)"
                    />
                  </div>
                </div>
                <div
                  style={{
                    display: "flex",
                    gap: 3,
                    padding: "0 8px 6px",
                    flexWrap: "wrap",
                  }}
                >
                  {(["all", 0, 1, 2, 4, 5] as Array<number | "all">).map((t) => (
                    <button
                      key={String(t)}
                      type="button"
                      className={`uw-pill ${typeFilter === t ? "active" : ""}`}
                      style={{ fontSize: "var(--fs-xs)", padding: "2px 6px" }}
                      onClick={() => setTypeFilter(t)}
                    >
                      {t === "all" ? "Tümü" : TYPE_LABEL[t]}
                    </button>
                  ))}
                </div>
                <VirtualList
                  items={filteredObjects}
                  rowHeight={38}
                  keyOf={(o) => String(o.index)}
                  empty={
                    <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                      {objects.length === 0 ? "Bu sahnede nesne yok." : "Eşleşen nesne yok."}
                    </div>
                  }
                  renderRow={(o) => {
                    const isSel = selectedIds.includes(o.index);
                    return (
                      <div
                        role="button"
                        tabIndex={0}
                        className={`uw-list-row ${isSel ? "selected" : ""}`}
                        style={{
                          height: 38,
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          padding: "0 8px",
                          background: rowBackground(isSel),
                          cursor: "pointer",
                        }}
                        onClick={(e) => {
                          if (e.ctrlKey || e.metaKey) {
                            selectFromViewport(o.index, true);
                          } else {
                            selectSingle(o.index);
                            setInspectorTab("properties");
                          }
                        }}
                        onDoubleClick={() => {
                          selectSingle(o.index);
                          viewportRef.current?.focusObject(o.index);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            e.preventDefault();
                            selectSingle(o.index);
                            setInspectorTab("properties");
                          }
                        }}
                        title="Tık: seç · Ctrl+tık: çoklu seç · Çift tık: kamerayı odakla"
                      >
                        <span
                          style={{
                            width: 8,
                            height: 8,
                            borderRadius: 2,
                            background: TYPE_COLOR[o.typeRaw] ?? "#d17a7a",
                            flexShrink: 0,
                          }}
                        />
                        <div style={{ flex: 1, minWidth: 0 }}>
                          <div
                            className="mono"
                            style={{
                              fontSize: "var(--fs-sm)",
                              whiteSpace: "nowrap",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                            }}
                          >
                            {o.tag || `#${o.id}`}
                          </div>
                          <div
                            className="mono"
                            style={{
                              fontSize: "var(--fs-xs)",
                              color: "var(--faint)",
                              whiteSpace: "nowrap",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                            }}
                          >
                            {fmtPos(o.pos)}
                          </div>
                        </div>
                        <span
                          className="uw-badge"
                          style={{ fontSize: "var(--fs-xs)", padding: "1px 4px" }}
                        >
                          {TYPE_LABEL[o.typeRaw] ?? `tür ${o.typeRaw}`}
                        </span>
                        {(o.variation1 !== 0 || (o.variation2 ?? 0) !== 0) && (
                          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                            {o.variation1}/{o.variation2 ?? 0}
                          </span>
                        )}
                        <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                          #{o.order + 1}
                        </span>
                      </div>
                    );
                  }}
                />
              </div>
            )}

            {inspectorTab === "properties" && (
              <ObjectInspector
                objects={objects}
                selectedIds={selectedIds}
                writable={editable}
                version={open.version}
                demo={demo}
                propRecords={propRecords}
                apply={async (op) => {
                  await apply(op);
                }}
                onFocus={(uid) => viewportRef.current?.focusObject(uid)}
                onOpenRecord={(r) =>
                  openEditor(resolveWorkspacePath(r.file), r.line > 0 ? r.line : undefined)
                }
                onDelete={deleteSelected}
                onDuplicate={duplicateSelected}
                onCopyText={copyText}
              />
            )}

            {inspectorTab === "diagnostics" && (
              <div className="uw-scroll" style={{ flex: 1, minHeight: 0, padding: "8px 10px", fontSize: "var(--fs-md)" }}>
                <div style={{ display: "flex", gap: 6, alignItems: "center", marginBottom: 6 }}>
                  <span className="uw-badge">{errorCount} hata</span>
                  <span className="uw-badge">{warnCount} uyarı</span>
                  <span className="uw-badge">{findingsSorted.length - errorCount - warnCount} bilgi</span>
                </div>
                {findingsSorted.length === 0 ? (
                  <div style={{ color: "var(--muted)" }}>Yapısal teşhis bulgusu yok.</div>
                ) : (
                  <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    {findingsSorted.map((f, i) => {
                      const color =
                        f.severity === "error"
                          ? "var(--error, #e06c75)"
                          : f.severity === "warning"
                            ? "var(--warning, #d9a441)"
                            : "var(--muted)";
                      return (
                        <div
                          key={`${f.code}-${i}`}
                          style={{
                            border: "1px solid var(--border)",
                            borderLeft: `3px solid ${color}`,
                            borderRadius: 4,
                            padding: "5px 7px",
                            fontSize: "var(--fs-sm)",
                          }}
                        >
                          <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                            <span className="mono" style={{ color, fontSize: "var(--fs-xs)" }}>
                              {f.severity === "error" ? "HATA" : f.severity === "warning" ? "UYARI" : "BİLGİ"}
                            </span>
                            <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                              {f.code}
                            </span>
                            {f.objectIndex !== undefined && (
                              <button
                                type="button"
                                className="uw-btn uw-btn-sm"
                                style={{ padding: "1px 5px", fontSize: "var(--fs-xs)" }}
                                onClick={() => {
                                  const target = objects.find((o) => o.order === f.objectIndex);
                                  if (target) {
                                    selectSingle(target.index);
                                    viewportRef.current?.focusObject(target.index);
                                  }
                                  setInspectorTab("properties");
                                }}
                              >
                                Nesne #{f.objectIndex + 1}
                              </button>
                            )}
                            {f.layerSpec !== undefined && (
                              <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                                katman spec {f.layerSpec}
                              </span>
                            )}
                          </div>
                          <div style={{ marginTop: 2, userSelect: "text" }}>{f.message}</div>
                        </div>
                      );
                    })}
                  </div>
                )}

                <div
                  style={{
                    marginTop: 10,
                    paddingTop: 8,
                    borderTop: "1px solid var(--border)",
                    fontSize: "var(--fs-sm)",
                    color: "var(--muted)",
                    lineHeight: 1.5,
                  }}
                >
                  <div>
                    Dosya: <span className="mono">{open.relPath}</span> · {fmtBytes(fileSize)} ·{" "}
                    {detectLabel(open.detect, open.version)}
                  </div>
                  <div>
                    Nesne {fmtNum(objects.length)} · Negatif ölçek {fmtNum(summary.negativeScaleCount)} ·
                    Birim dışı ölçek {fmtNum(summary.nonUnitScaleCount)}
                  </div>
                  <div>
                    Zemin:{" "}
                    {terrainSummary.present
                      ? `${terrainSummary.width}×${terrainSummary.height} · ${terrainSummary.layerCount} katman${
                          terrainSummary.opaque ? " · opak" : ""
                        }`
                      : "bölüm yok"}{" "}
                    · AI:{" "}
                    {aiSummary.present
                      ? `${aiSummary.vertices}/${aiSummary.edges}/${aiSummary.faces} (${aiSummary.encoding})`
                      : "bölüm yok"}
                    {summary.tailBytes > 0 ? ` · kuyruk ${summary.tailBytes} bayt` : ""}
                  </div>
                  {meshCtx.loading && <div>BRF mesh çözümleyici taranıyor…</div>}
                  {!meshCtx.loading && (meshCtx.brfCount > 0 || meshCtx.meshCount > 0) && (
                    <div>
                      BRF taraması: {meshCtx.brfCount} dosya · {fmtNum(meshCtx.meshCount)} mesh adı
                      {meshReport
                        ? ` · önizlemede ${meshReport.resolved}/${meshReport.total} çözüldü, ${fmtNum(
                            meshReport.markerObjects,
                          )} nesne işaretçi`
                        : ""}
                    </div>
                  )}
                  {!demo && meshCtx.warnings.length > 0 && (
                    <div style={{ marginTop: 4, color: "var(--warning, #d9a441)" }}>
                      {meshCtx.warnings.slice(0, 8).map((w, i) => (
                        <div key={i}>• {w}</div>
                      ))}
                      {meshCtx.warnings.length > 8 && (
                        <div>• +{meshCtx.warnings.length - 8} not daha…</div>
                      )}
                    </div>
                  )}
                  {preview.previewLimited && (
                    <div style={{ marginTop: 4, color: "var(--warning, #d9a441)" }}>
                      {preview.limitReason ?? "Önizleme verisi sınırlandı."}
                    </div>
                  )}
                  {(isOld || (open.version !== null && open.version < 4)) && (
                    <div style={{ marginTop: 4 }}>
                      {editable && !isOld
                        ? `v${open.version} sürümü korunur; otomatik v4 yükseltme yapılmaz.`
                        : "Eski sürüm: Studio otomatik yükseltmez. Doğru biçim için oyunda Edit Mode'da açıp yeniden kaydedin."}
                    </div>
                  )}
                </div>
              </div>
            )}

            {inspectorTab === "add" && (
              <AddLibrary
                workspace={workspace}
                writable={editable}
                version={open.version}
                demo={demo}
                objects={objects}
                propRecords={propRecords}
                placement={addPlacement}
                apply={async (op) => {
                  await apply(op);
                }}
              />
            )}
          </div>
        )}
      </div>

      {/* Bottom status strip */}
      <div
        style={{
          flexShrink: 0,
          height: 24,
          display: "flex",
          alignItems: "center",
          gap: 10,
          padding: "0 10px",
          borderTop: "1px solid var(--border)",
          background: "var(--surface)",
          fontSize: "var(--fs-sm)",
          color: "var(--muted)",
          whiteSpace: "nowrap",
          overflow: "hidden",
        }}
      >
        <span className="mono">{sceneId}</span>
        <span>
          {detectLabel(open.detect, open.version)} · {fmtBytes(fileSize)}
        </span>
        <span>
          Zemin:{" "}
          {terrainSummary.present
            ? `${terrainSummary.width}×${terrainSummary.height} · ${terrainSummary.layerCount} kat.`
            : "yok"}
        </span>
        <span>
          AI: {aiSummary.present ? `${aiSummary.vertices}/${aiSummary.edges}/${aiSummary.faces}` : "yok"}
        </span>
        <span>
          Seçili:{" "}
          {selectedIds.length > 1
            ? `${selectedIds.length} nesne`
            : selected
              ? `#${selected.order + 1} ${selected.tag || TYPE_LABEL[selected.typeRaw] || ""} (${fmtCoord(selected.pos[0])}, ${fmtCoord(selected.pos[1])}, ${fmtCoord(selected.pos[2])})`
              : "0"}
        </span>
        <span style={{ flex: 1 }} />
        {editable ? (
          <span style={{ color: dirty ? "var(--warning, #d9a441)" : "var(--ok, #7ec699)" }}>
            {dirty ? "● Kaydedilmemiş değişiklik — Ctrl+S" : "✓ Kayıtlı"}
            {tool !== "select" ? ` · araç: ${TOOL_LABEL[tool]}` : ""}
          </span>
        ) : (
          <span style={{ color: "var(--warning, #d9a441)" }}>Salt okur — düzenleme bu belgede kapalı</span>
        )}
        {preview.previewLimited && <span>· önizleme sınırlı</span>}
      </div>

      {/* S19b save dialogs (conflict / warnings / missing file) */}
      {saveDialog && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Kaydet onayı"
          style={{
            position: "fixed",
            inset: 0,
            zIndex: 1200,
            background: "rgba(8,10,14,0.55)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 20,
          }}
        >
          <div
            className="uw-panel"
            style={{
              width: "min(560px, 94vw)",
              background: "var(--surface, #232730)",
              border: "1px solid var(--border, #3a404b)",
              borderRadius: 8,
              padding: 14,
              fontSize: "var(--fs-md)",
              lineHeight: 1.5,
            }}
          >
            {saveDialog.kind === "conflict" && (
              <>
                <div className="uw-heading" style={{ fontSize: "var(--fs-md)", marginBottom: 6 }}>
                  Kaydet: <span className="mono">{open.relPath}</span> — disk değişti
                </div>
                <p style={{ marginTop: 0 }}>
                  Açılışta sha <span className="mono">{baseSha ? baseSha.slice(0, 12) : "?"}…</span>, şimdi diskte{" "}
                  <span className="mono">{saveDialog.diskSha ? saveDialog.diskSha.slice(0, 12) : "?"}…</span>{" "}
                  ({fmtBytes(saveDialog.diskSize ?? 0)}). Dosyayı başka bir düzenleyici ya da Edit Mode
                  değiştirmiş olabilir. Diskteki kopya korunur.
                </p>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => {
                      setSaveDialog(null);
                      setPendingSave({ overwriteDisk: false, allowCreate: false });
                      reloadFromDisk();
                    }}
                  >
                    İçe Al (diskteki kopyayı aç)
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => {
                      setPendingSave((p) => ({ ...p, overwriteDisk: true }));
                      setSaveDialog(null);
                      void doSave({ acceptWarnings: false, overwriteDisk: true, allowCreate: false });
                    }}
                    title="Diskteki hâl önce yedeğe kopyalanır, sonra sizinki yazılır"
                  >
                    Benimkini yedekleyip üzerine yaz
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    onClick={() => setSaveDialog(null)}
                  >
                    İptal (varsayılan)
                  </button>
                </div>
              </>
            )}
            {saveDialog.kind === "warnings" && (
              <>
                <div className="uw-heading" style={{ fontSize: "var(--fs-md)", marginBottom: 6 }}>
                  Doğrulama: {errorCount} hata · {warnCount} uyarı
                </div>
                <p style={{ marginTop: 0 }}>
                  Kaydetmeden önce {saveDialog.count} uyarı bulundu. Uyarılar kaydı engellemez; mevcut
                  dosya yine yedeklenir.
                </p>
                <div className="uw-scroll" style={{ maxHeight: 160, overflowY: "auto", marginBottom: 8, fontSize: "var(--fs-sm)" }}>
                  {findings
                    .filter((f) => f.severity === "warning")
                    .slice(0, 8)
                    .map((f, i) => (
                      <div key={i} style={{ color: "var(--warning, #d9a441)" }}>
                        • <span className="mono">{f.code}</span> {f.message}
                      </div>
                    ))}
                </div>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => {
                      setSaveDialog(null);
                      setInspectorTab("diagnostics");
                    }}
                  >
                    Uyarılara Git
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    onClick={() =>
                      void doSave({
                        acceptWarnings: true,
                        overwriteDisk: pendingSave.overwriteDisk,
                        allowCreate: pendingSave.allowCreate,
                      })
                    }
                  >
                    Yine de Kaydet (yedekli)
                  </button>
                  <button type="button" className="uw-btn uw-btn-sm" onClick={() => setSaveDialog(null)}>
                    Vazgeç
                  </button>
                </div>
              </>
            )}
            {saveDialog.kind === "missing" && (
              <>
                <div className="uw-heading" style={{ fontSize: "var(--fs-md)", marginBottom: 6 }}>
                  Dosya diskte yok
                </div>
                <p style={{ marginTop: 0 }}>
                  <span className="mono">{open.relPath}</span> diskte bulunamadı (silinmiş ya da taşınmış
                  olabilir). Yeniden oluşturulursa eski hâl için yedek alınamaz.
                </p>
                <div style={{ display: "flex", gap: 6 }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    onClick={() => void doSave({ acceptWarnings: false, overwriteDisk: false, allowCreate: true })}
                  >
                    Evet, yedeksiz oluştur
                  </button>
                  <button type="button" className="uw-btn uw-btn-sm" onClick={() => setSaveDialog(null)}>
                    Vazgeç
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}

      {backupsOpen && workspace && inTauri && !demo && (
        <SceneBackupsDialog
          workspace={workspace}
          sceneId={sceneId}
          currentSha={baseSha}
          onClose={() => setBackupsOpen(false)}
          onReload={async () => {
            if (onReload) {
              await onReload();
            } else {
              setStatusMsg({
                kind: "warn",
                text: "Belgeyi diskten yeniden yüklemek için kaynak listesinden sahneyi yeniden açın.",
              });
            }
          }}
        />
      )}

      {/* S19c scene settings modal: terrain_code decoder/encoder + record view */}
      {settingsOpen && (
        <SceneSettingsModal
          workspace={workspace}
          sceneId={sceneId}
          record={recordNow}
          demo={demo}
          onClose={() => setSettingsOpen(false)}
          onRecordUpdated={setRecordNow}
          onOpenTables={(rec) =>
            openPanel("tables", {
              title: "Tablo Editörü",
              params: {
                table: "scenes",
                id: rec.id,
                file: rec.file,
                mode: rec.mode,
                kind: rec.kind,
              },
            })
          }
          onOpenEditor={(rec) =>
            openEditor(resolveWorkspacePath(rec.file), rec.line > 0 ? rec.line : undefined)
          }
        />
      )}

      {bridgeOpen && (
        <SceneEditModeBridge
          sceneId={sceneId}
          sourceRel={indexEntry?.sourceRel ?? open.relPath}
          workspace={workspace}
          detect={open.detect}
          version={open.version}
          demo={demo}
          onClose={() => setBridgeOpen(false)}
          onAdopted={async (msg) => {
            setStatusMsg({ kind: "ok", text: msg });
            setBridgeOpen(false);
            if (onReload) {
              await onReload();
            } else {
              setStatusMsg({
                kind: "warn",
                text: `${msg} — belgeyi diskten yeniden yüklemek için kaynak listesinden sahneyi yeniden açın.`,
              });
            }
          }}
        />
      )}
    </div>
  );
}
