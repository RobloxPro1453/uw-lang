// Model3d — BRF 3D viewer (S26 OpenBRF-parity pass).
// Left: mesh list (multi-select, search, LOD filter) · Center: three.js
// viewport (combined multi-mesh or side-by-side compare panes) with
// wireframe / normals / skeleton / animation / morph frames / collision
// X-ray / material modes + timelines · Right: inspector (data, material
// slots, flags, derived skin info, warnings).
// Backend: parseBrfSummary + parse_brf_mesh_view / parse_brf_animation /
// parse_brf_bodies (studio/src-tauri/src/brf.rs; legacy parse_brf_mesh
// fallback in bridge.ts). Read-only: BRF writing is not part of this panel.

import React, { useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Box, ExternalLink, FolderOpen } from "lucide-react";
import {
  api,
  dialogs,
  inTauri,
  opener,
  type BrfMaterial,
  type BrfMeshSummary,
  type BrfSummary,
  type FileEntry,
} from "../../api";
import { PHOTO_PANEL_HIDDEN, useStudio } from "../../store";
import SearchSelect from "../../components/SearchSelect";
import Viewport3D, { type ViewportMeshEntry } from "./Viewport3D";
import {
  DEFAULT_SCENE_OPTIONS,
  type PaintMode,
  type SceneOptions,
  type SceneTextureStates,
  type TextureSlotState,
} from "./scene3d";
import {
  animationFrameRange,
  buildSkinData,
  collectLodLevels,
  computeSkeletonPose,
  decodeBaseGeometry,
  decodeMaterialFlags,
  describeBrfError,
  materialTransparencyLabel,
  morphFrameCount,
  morphFrameTime,
  morphFrameWarning,
  parseLodName,
  resolveLodSelection,
  sampleAnimationPose,
  type BrfAnimationInfoOut,
  type BrfAnimationOut,
  type BrfBodyOut,
  type BrfMeshViewOut,
  type BrfSkeletonOut,
  type MeshGeometryData,
  type SkinData,
} from "./viewerMath";
import {
  ensureTextureLoaded,
  getTextureCache,
  parseBrfAnimation,
  parseBrfBodies,
  parseBrfMeshViewWithFallback,
} from "./bridge";

// --- Backend wrappers ------------------------------------------------------

const fetchBrfSummary = (path: string): Promise<BrfSummary> =>
  api.parseBrfSummary(path);

// --- Small helpers ---------------------------------------------------------

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 25,
  padding: "0 10px",
  fontSize: "var(--fs-md)",
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--border-strong)",
  boxShadow: "var(--btn-bevel)",
  borderRadius: 2,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

function toolBtn(active: boolean, disabled = false): React.CSSProperties {
  return {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    height: 24,
    padding: "0 8px",
    fontSize: "var(--fs-sm)",
    fontWeight: active ? 600 : 500,
    color: "var(--text)",
    background: active ? "var(--list-selected)" : "var(--btn-secondary)",
    border: active
      ? "1px solid var(--accent)"
      : "1px solid var(--border-strong)",
    borderRadius: 2,
    cursor: disabled ? "default" : "pointer",
    opacity: disabled ? 0.45 : 1,
    whiteSpace: "nowrap",
  };
}

const selectStyle: React.CSSProperties = {
  height: 24,
  fontSize: "var(--fs-sm)",
  padding: "0 4px",
  width: "auto",
  minWidth: 0,
};

const toolLabelStyle: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 4,
  fontSize: "var(--fs-sm)",
  color: "var(--muted)",
  whiteSpace: "nowrap",
};

const timelineRow: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 6,
  padding: "4px 10px",
  borderBottom: "1px solid var(--border)",
  background: "var(--surface)",
  flexWrap: "wrap",
  flexShrink: 0,
};

function splitPath(path: string): { name: string; dir: string; ext: string } {
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  const name = parts[parts.length - 1] ?? path;
  const sep = path.includes("\\") ? "\\" : "/";
  const dir = parts.length > 1 ? parts.slice(0, -1).join(sep) : "";
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return { name, dir, ext };
}

const IMAGE_EXTS = new Set([
  "dds",
  "png",
  "jpg",
  "jpeg",
  "tga",
  "bmp",
  "webp",
  "gif",
]);

const fmt = (n: number): string => (Number.isFinite(n) ? n.toFixed(2) : "-");

/** Texture/skeleton entries are `string[]` in the contract; tolerate objects. */
function entryName(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "name" in e) {
    return String((e as { name: unknown }).name);
  }
  return String(e);
}

type ViewSlot =
  | { status: "loading" }
  | { status: "ready"; view: BrfMeshViewOut }
  | { status: "error"; error: string };

type LodMode = "auto" | "all" | number;

const EMPTY_ANIMATIONS: BrfAnimationInfoOut[] = [];
const EMPTY_SKELETONS: BrfSkeletonOut[] = [];

// Derived geometry/skin cache per fetched view object (WeakMap -> GC with view).
const derivedViewCache = new WeakMap<
  BrfMeshViewOut,
  { geometry: MeshGeometryData; skin: SkinData } | { error: string }
>();

function deriveView(
  view: BrfMeshViewOut,
): { geometry: MeshGeometryData; skin: SkinData } | { error: string } {
  const cached = derivedViewCache.get(view);
  if (cached) return cached;
  try {
    const geometry = decodeBaseGeometry(view);
    const skin = buildSkinData(view);
    const out = { geometry, skin };
    derivedViewCache.set(view, out);
    return out;
  } catch (e) {
    const out = { error: e instanceof Error ? e.message : String(e) };
    derivedViewCache.set(view, out);
    return out;
  }
}

function slotStateFromCache(
  path: string | null,
  expected: string | null | undefined,
): TextureSlotState {
  const exp = expected?.trim();
  const hasExpected = !!exp && exp.toLowerCase() !== "none";
  if (!path) return hasExpected ? { state: "missing" } : { state: "none" };
  const c = getTextureCache(path);
  if (!c || c === "loading") return { state: "loading" };
  if (c.status === "ok") return { state: "ok", url: c.url };
  return { state: "error" };
}

function slotSummaryText(
  name: string | null | undefined,
  path: string | null,
): string {
  const n = name?.trim();
  if (!n || n.toLowerCase() === "none") return "tanımsız";
  if (!path) return `${n} · dosya yok`;
  const c = getTextureCache(path);
  if (!c || c === "loading") return `${n} · yükleniyor`;
  if (c.status === "error") return `${n} · dönüştürülemedi`;
  return `${n} · hazır`;
}

// --- Card pieces -----------------------------------------------------------

function Row(props: { label: string; value: string }) {
  return (
    <div
      style={{
        display: "flex",
        gap: 8,
        fontSize: "var(--fs-sm)",
        lineHeight: 1.55,
        padding: "1px 0",
      }}
    >
      <span style={{ color: "var(--muted)", flexShrink: 0, minWidth: 84 }}>
        {props.label}
      </span>
      <span
        className="mono"
        style={{
          color: "var(--text)",
          flex: 1,
          minWidth: 0,
          whiteSpace: "nowrap",
          overflow: "hidden",
          textOverflow: "ellipsis",
        }}
        title={props.value}
      >
        {props.value}
      </span>
    </div>
  );
}

function SectionTitle(props: { children: React.ReactNode }) {
  return (
    <div
      style={{
        fontSize: "var(--fs-sm)",
        fontWeight: 600,
        textTransform: "uppercase",
        letterSpacing: 0.6,
        color: "var(--muted)",
        margin: "14px 0 6px",
      }}
    >
      {props.children}
    </div>
  );
}

function TextureIssueBadge(props: { text: string }) {
  return (
    <div
      role="alert"
      style={{
        display: "flex",
        gap: 8,
        alignItems: "flex-start",
        color: "var(--text)",
        fontSize: "var(--fs-md)",
        lineHeight: 1.55,
      }}
    >
      <AlertTriangle
        size={14}
        style={{ color: "var(--warning)", flexShrink: 0, marginTop: 1 }}
      />
      <span style={{ overflowWrap: "anywhere" }}>{props.text}</span>
    </div>
  );
}

/** Per-entry diffuse problem text (used in compare pane headers). */
function entryDiffuseIssue(entry: ViewportMeshEntry): string | null {
  const mat = entry.view.material;
  const name = mat ? mat.diffuseA : entry.view.textureName;
  if (!name || !name.trim() || name.trim().toLowerCase() === "none") {
    return null;
  }
  const state = entry.textures.diffuseA.state;
  if (state === "missing") return `doku bulunamadı: ${name}`;
  if (state === "error") return `doku dönüştürülemedi: ${name}`;
  return null;
}

const PAINT_MODES: { value: PaintMode; label: string }[] = [
  { value: "texture", label: "Doku (diffuseA)" },
  { value: "solid", label: "Düz renk" },
  { value: "vertexColor", label: "Köşe rengi" },
  { value: "skinning", label: "Rigging renkleri" },
  { value: "bump", label: "Bump (normal)" },
  { value: "specular", label: "Specular" },
];

// --- Panel -----------------------------------------------------------------

export default function Model3dPanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const paramPath =
    typeof props.params?.path === "string"
      ? (props.params.path as string)
      : undefined;

  const [path, setPath] = useState<string | undefined>(paramPath);
  useEffect(() => {
    setPath(paramPath);
  }, [paramPath]);

  const info = path ? splitPath(path) : null;
  const isBrf = info?.ext === "brf";
  const isImage = !!info && IMAGE_EXTS.has(info.ext);
  const scenePath = isBrf && inTauri && path ? path : undefined;

  // --- File / summary state -------------------------------------------------
  const [summary, setSummary] = useState<BrfSummary | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [summaryLoading, setSummaryLoading] = useState(false);
  const [brfFiles, setBrfFiles] = useState<FileEntry[]>([]);
  const [meshSearch, setMeshSearch] = useState("");
  const [hideLod, setHideLod] = useState(true);
  const [showInspector, setShowInspector] = useState(false);

  // --- Selection / LOD ------------------------------------------------------
  const [selection, setSelection] = useState<string[]>([]);
  const [lodMode, setLodMode] = useState<LodMode>("auto");
  const [compareOn, setCompareOn] = useState(false);

  // --- View options / timeline state ---------------------------------------
  const [options, setOptions] = useState<SceneOptions>({
    ...DEFAULT_SCENE_OPTIONS,
  });
  const [animName, setAnimName] = useState<string | null>(null);
  const [animData, setAnimData] = useState<BrfAnimationOut | null>(null);
  const [animError, setAnimError] = useState<string | null>(null);
  const [animLoading, setAnimLoading] = useState(false);
  const [animPlaying, setAnimPlaying] = useState(false);
  const [animFrame, setAnimFrame] = useState(0);
  const animFrameRef = useRef(0);
  const [speed, setSpeed] = useState(1);
  const [animLoop, setAnimLoop] = useState(true);
  const [morphFrame, setMorphFrame] = useState(0);
  const [morphPlaying, setMorphPlaying] = useState(false);
  const [focusSignal, setFocusSignal] = useState(0);
  const [texTick, setTexTick] = useState(0);
  const [legacyBackend, setLegacyBackend] = useState(false);
  const panelRootRef = useRef<HTMLDivElement | null>(null);

  // --- Full-view cache (per open file) -------------------------------------
  const [views, setViews] = useState<Record<string, ViewSlot>>({});
  const viewsRef = useRef<Record<string, ViewSlot>>(views);
  viewsRef.current = views;
  const inFlightRef = useRef<Set<string>>(new Set());
  const animCacheRef = useRef<Map<string, BrfAnimationOut>>(new Map());
  const currentScenePathRef = useRef<string | undefined>(scenePath);
  currentScenePathRef.current = scenePath;

  // --- Bodies X-ray state ---------------------------------------------------
  const [bodies, setBodies] = useState<{ path: string; data: BrfBodyOut[] } | null>(null);
  const [bodiesError, setBodiesError] = useState<{ path: string; message: string } | null>(null);
  const [bodiesLoading, setBodiesLoading] = useState(false);

  const workspace = store.workspace;

  // Workspace BRF list (same scan as the Assets panel).
  useEffect(() => {
    if (!workspace || !inTauri) {
      setBrfFiles([]);
      return;
    }
    let cancelled = false;
    api
      .listFiles(workspace)
      .then((list) => {
        if (cancelled) return;
        setBrfFiles(
          list.entries.filter(
            (e) =>
              e.kind === "file" &&
              e.ext.replace(/^\./, "").toLowerCase() === "brf",
          ),
        );
      })
      .catch(() => {
        if (cancelled) return;
        setBrfFiles([]);
      });
    return () => {
      cancelled = true;
    };
  }, [workspace]);

  // New file: clear every per-file state (old selections/details are stale).
  useEffect(() => {
    setSummary(null);
    setSummaryError(null);
    setSelection([]);
    setViews({});
    inFlightRef.current.clear();
    setLegacyBackend(false);
    setCompareOn(false);
    setLodMode("auto");
    setAnimName(null);
    setAnimData(null);
    setAnimError(null);
    setAnimLoading(false);
    setAnimPlaying(false);
    setAnimFrame(0);
    animFrameRef.current = 0;
    setMorphFrame(0);
    setMorphPlaying(false);
    setBodies(null);
    setBodiesError(null);
    setBodiesLoading(false);
  }, [scenePath]);

  // Summary fetch.
  useEffect(() => {
    if (!scenePath) return;
    let cancelled = false;
    setSummaryLoading(true);
    fetchBrfSummary(scenePath)
      .then((s) => {
        if (cancelled) return;
        setSummary(s);
        setSummaryError(null);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setSummary(null);
        setSummaryError(String(e));
      })
      .finally(() => {
        if (!cancelled) setSummaryLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [scenePath]);

  const meshNames = useMemo(
    () => (summary?.meshes ?? []).map((m) => m.name),
    [summary],
  );

  const visibleMeshes = useMemo(() => {
    const q = meshSearch.trim().toLowerCase();
    return (summary?.meshes ?? []).filter((m) => {
      if (hideLod && /\.lod\d+$/i.test(m.name)) return false;
      return !q || m.name.toLowerCase().includes(q);
    });
  }, [summary, hideLod, meshSearch]);

  // Last selected name is the primary; fall back to the first mesh of the file.
  const effectiveSelection = useMemo(() => {
    const valid = selection.filter((n) => meshNames.includes(n));
    if (valid.length > 0) return valid;
    return meshNames.length > 0 ? [meshNames[0]] : [];
  }, [selection, meshNames]);

  const primaryName =
    effectiveSelection.length > 0
      ? effectiveSelection[effectiveSelection.length - 1]
      : null;

  const lodLevels = useMemo(() => collectLodLevels(meshNames), [meshNames]);
  useEffect(() => {
    if (typeof lodMode === "number" && !lodLevels.includes(lodMode)) {
      setLodMode("auto");
    }
  }, [lodLevels, lodMode]);

  const lodResult = useMemo(
    () => resolveLodSelection(effectiveSelection, lodMode, meshNames),
    [effectiveSelection, lodMode, meshNames],
  );
  const sceneNames = lodResult.names;
  const sceneNamesKey = sceneNames.join("\n");
  const displayPrimaryName =
    sceneNames.length > 0 ? sceneNames[sceneNames.length - 1] : primaryName;

  // Fetch full view payloads for every displayed mesh (cached per open file).
  useEffect(() => {
    if (!scenePath) return;
    const pathAtStart = scenePath;
    for (const name of sceneNames) {
      const key = `${pathAtStart}::${name}`;
      if (viewsRef.current[key] || inFlightRef.current.has(key)) continue;
      inFlightRef.current.add(key);
      setViews((prev) => ({
        ...prev,
        [key]: prev[key] ?? { status: "loading" },
      }));
      parseBrfMeshViewWithFallback(pathAtStart, name)
        .then(({ view, legacy }) => {
          if (currentScenePathRef.current !== pathAtStart) return;
          if (legacy) setLegacyBackend(true);
          setViews((prev) => ({ ...prev, [key]: { status: "ready", view } }));
        })
        .catch((e: unknown) => {
          if (currentScenePathRef.current !== pathAtStart) return;
          setViews((prev) => ({
            ...prev,
            [key]: { status: "error", error: describeBrfError(e) },
          }));
        })
        .finally(() => {
          inFlightRef.current.delete(key);
        });
    }
    // sceneNamesKey encodes the names; viewsRef avoids refetch loops.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scenePath, sceneNamesKey]);

  // Lazy texture conversion (DDS -> PNG via S24 backend), once per path.
  const texturePathsKey = useMemo(() => {
    if (!scenePath) return "";
    const set = new Set<string>();
    for (const name of sceneNames) {
      const slot = views[`${scenePath}::${name}`];
      if (slot?.status !== "ready") continue;
      const m = slot.view.material;
      const paths = [
        m ? m.diffuseAPath : slot.view.texturePath,
        m?.bumpPath,
        m?.specularPath,
      ];
      for (const p of paths) if (p) set.add(p);
    }
    return [...set].sort().join("|");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scenePath, sceneNamesKey, views]);

  useEffect(() => {
    if (!texturePathsKey) return;
    for (const p of texturePathsKey.split("|")) {
      if (p && !getTextureCache(p)) {
        ensureTextureLoaded(p, () => setTexTick((t) => t + 1));
      }
    }
  }, [texturePathsKey]);

  // Build viewport entries for the ready views.
  const built = useMemo(() => {
    const list: ViewportMeshEntry[] = [];
    const errors: string[] = [];
    if (!scenePath) return { entries: list, errors };
    for (const name of sceneNames) {
      const key = `${scenePath}::${name}`;
      const slot = views[key];
      if (!slot) continue;
      if (slot.status === "error") {
        errors.push(`${name}: ${slot.error}`);
        continue;
      }
      if (slot.status !== "ready") continue;
      const derived = deriveView(slot.view);
      if ("error" in derived) {
        errors.push(`${name}: ${derived.error}`);
        continue;
      }
      const view = slot.view;
      const mat = view.material;
      const textures: SceneTextureStates = {
        diffuseA: slotStateFromCache(
          mat ? mat.diffuseAPath : view.texturePath,
          mat ? mat.diffuseA : view.textureName,
        ),
        bump: slotStateFromCache(mat?.bumpPath ?? null, mat?.bump ?? null),
        specular: slotStateFromCache(
          mat?.specularPath ?? null,
          mat?.specular ?? null,
        ),
      };
      list.push({
        key,
        label: name,
        view,
        geometry: derived.geometry,
        skin: derived.skin,
        textures,
      });
    }
    return { entries: list, errors };
    // texTick refreshes texture slot states once conversions settle.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scenePath, sceneNamesKey, views, texTick]);

  const entries = built.entries;

  const compareActive = compareOn && entries.length >= 2;
  const paneBundles = useMemo(
    () =>
      entries.slice(0, 8).map((entry) => ({
        key: entry.key,
        entry,
        list: [entry] as ViewportMeshEntry[],
      })),
    [entries],
  );

  // Primary mesh summary + full view (what is actually displayed).
  const selectedMesh = useMemo<BrfMeshSummary | null>(() => {
    if (!summary || !displayPrimaryName) return null;
    return summary.meshes.find((m) => m.name === displayPrimaryName) ?? null;
  }, [summary, displayPrimaryName]);

  const primaryKey =
    scenePath && displayPrimaryName ? `${scenePath}::${displayPrimaryName}` : null;
  const primarySlot = primaryKey ? views[primaryKey] : undefined;
  const primaryView =
    primarySlot?.status === "ready" ? primarySlot.view : null;
  const primaryError =
    primarySlot?.status === "error" ? primarySlot.error : null;
  const primaryLoading = !primarySlot || primarySlot.status === "loading";

  // Any ready view of this file supplies shared document data (skeletons,
  // animation list) so the timeline appears while the primary mesh loads.
  const docView = useMemo<BrfMeshViewOut | null>(() => {
    if (!scenePath) return null;
    if (primaryView) return primaryView;
    for (const name of sceneNames) {
      const slot = views[`${scenePath}::${name}`];
      if (slot?.status === "ready") return slot.view;
    }
    return null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scenePath, primaryView, sceneNamesKey, views]);

  const skeleton = useMemo<BrfSkeletonOut | null>(
    () => (docView?.skeletons ?? EMPTY_SKELETONS)[0] ?? null,
    [docView],
  );
  const animInfos = docView?.animations ?? EMPTY_ANIMATIONS;

  // Reset a stale animation selection when the file changes.
  useEffect(() => {
    if (!animName) return;
    if (!animInfos.some((a) => a.name === animName)) {
      setAnimName(null);
      setAnimPlaying(false);
    }
  }, [animName, animInfos]);

  // Fetch the selected animation's raw keys (cached per file+name).
  useEffect(() => {
    if (!scenePath || !animName) {
      setAnimData(null);
      setAnimError(null);
      setAnimLoading(false);
      return;
    }
    const key = `${scenePath}::${animName}`;
    const cached = animCacheRef.current.get(key);
    if (cached) {
      setAnimData(cached);
      setAnimError(null);
      setAnimLoading(false);
      const min = animationFrameRange(cached).minFrame;
      setAnimFrame(min);
      animFrameRef.current = min;
      return;
    }
    let cancelled = false;
    setAnimData(null);
    setAnimError(null);
    setAnimLoading(true);
    parseBrfAnimation(scenePath, animName)
      .then((data) => {
        if (cancelled) return;
        animCacheRef.current.set(key, data);
        if (animCacheRef.current.size > 12) {
          const first = animCacheRef.current.keys().next().value;
          if (first !== undefined && first !== key) {
            animCacheRef.current.delete(first);
          }
        }
        setAnimData(data);
        const min = animationFrameRange(data).minFrame;
        setAnimFrame(min);
        animFrameRef.current = min;
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setAnimData(null);
        setAnimError(describeBrfError(e));
      })
      .finally(() => {
        if (!cancelled) setAnimLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [scenePath, animName]);

  useEffect(() => {
    animFrameRef.current = animFrame;
  }, [animFrame]);

  const selectedAnimInfo = useMemo(
    () => animInfos.find((a) => a.name === animName) ?? null,
    [animInfos, animName],
  );
  const animRange = useMemo(() => {
    if (animData && animData.name === animName) {
      return animationFrameRange(animData);
    }
    return selectedAnimInfo ? animationFrameRange(selectedAnimInfo) : null;
  }, [animData, animName, selectedAnimInfo]);

  const canPlayAnim = !!(
    animName &&
    animData &&
    skeleton &&
    animRange?.hasKeys &&
    animRange.maxFrame > animRange.minFrame
  );

  // Animation playback loop (requestAnimationFrame, frame units ~30 fps).
  useEffect(() => {
    if (!animPlaying || !animData || !skeleton) return;
    const range = animationFrameRange(animData);
    if (!range.hasKeys || range.maxFrame <= range.minFrame) {
      setAnimPlaying(false);
      return;
    }
    const span = Math.max(1e-6, range.maxFrame - range.minFrame);
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.1, Math.max(0, (now - last) / 1000));
      last = now;
      let next = animFrameRef.current + dt * 30 * speed;
      if (next >= range.maxFrame) {
        if (animLoop) {
          next = range.minFrame + ((next - range.minFrame) % span);
        } else {
          next = range.maxFrame;
          setAnimPlaying(false);
        }
      }
      animFrameRef.current = next;
      setAnimFrame(next);
      if (next < range.maxFrame || animLoop) {
        raf = requestAnimationFrame(tick);
      }
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [animPlaying, animData, skeleton, speed, animLoop]);

  // Morph timeline reset/clamp when the primary mesh changes.
  const primaryMorphCount = useMemo(
    () => (primaryView ? morphFrameCount(primaryView) : 0),
    [primaryView],
  );
  useEffect(() => {
    setMorphFrame(0);
    setMorphPlaying(false);
  }, [primaryKey]);
  useEffect(() => {
    if (morphFrame > primaryMorphCount) setMorphFrame(primaryMorphCount);
    if (primaryMorphCount === 0) setMorphPlaying(false);
  }, [morphFrame, primaryMorphCount]);

  // Morph playback steps through base + extra frames sequentially.
  useEffect(() => {
    if (!morphPlaying || primaryMorphCount <= 0) return;
    const stepMs = 110 / Math.max(0.1, speed);
    const id = window.setInterval(() => {
      setMorphFrame((f) => (f + 1) % (primaryMorphCount + 1));
    }, stepMs);
    return () => window.clearInterval(id);
  }, [morphPlaying, primaryMorphCount, speed]);

  const morphWarning =
    primaryView && morphFrame > 0
      ? morphFrameWarning(primaryView, morphFrame)
      : null;

  // Skeleton pose (rest or sampled animation frame).
  const pose = useMemo(() => {
    if (!skeleton) return null;
    if (animData && animName && animData.name === animName) {
      const sampled = sampleAnimationPose(
        animData,
        animFrame,
        skeleton.bones.length,
      );
      return computeSkeletonPose(
        skeleton,
        sampled.quats,
        sampled.rootTranslation,
      );
    }
    return computeSkeletonPose(skeleton, null, null);
  }, [skeleton, animData, animName, animFrame]);

  // Scene options sent to every viewport (morph frame lives in options).
  const sceneOptions = useMemo<SceneOptions>(
    () => ({ ...options, morphFrame }),
    [options, morphFrame],
  );

  // Collision bodies: load lazily on first X-ray enable for this file.
  const bodiesForScene =
    bodies && scenePath && bodies.path === scenePath ? bodies.data : null;
  const bodiesForSceneError =
    bodiesError && scenePath && bodiesError.path === scenePath
      ? bodiesError.message
      : null;
  useEffect(() => {
    if (!scenePath || !options.showBodies) return;
    if (bodiesForScene !== null || bodiesForSceneError || bodiesLoading) return;
    let cancelled = false;
    setBodiesLoading(true);
    parseBrfBodies(scenePath)
      .then((data) => {
        if (cancelled) return;
        setBodies({ path: scenePath, data });
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setBodiesError({ path: scenePath, message: describeBrfError(e) });
      })
      .finally(() => {
        if (!cancelled) setBodiesLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scenePath, options.showBodies, bodiesForScene, bodiesForSceneError, bodiesLoading]);

  // --- Texture / material derived info for the primary mesh ---------------
  const selectedMaterialSummary = useMemo<BrfMaterial | null>(() => {
    if (!summary) return null;
    const matName =
      selectedMesh?.materialName ?? primaryView?.materialName ?? "";
    if (!matName) return null;
    return summary.materials.find((m) => m.name === matName) ?? null;
  }, [summary, selectedMesh, primaryView]);
  const materialInfo: BrfMaterial | null =
    primaryView?.material ?? selectedMaterialSummary;

  // texTick keeps this fresh when a conversion settles.
  const primaryDiffuseName = primaryView
    ? primaryView.material
      ? primaryView.material.diffuseA
      : primaryView.textureName
    : (selectedMesh?.textureName ?? null);
  const primaryDiffusePath = primaryView
    ? primaryView.material
      ? primaryView.material.diffuseAPath
      : primaryView.texturePath
    : (selectedMesh?.texturePath ?? null);

  const textureIssueText = useMemo<string | null>(() => {
    const name = primaryDiffuseName?.trim();
    if (!name || name.toLowerCase() === "none") return null;
    if (!primaryDiffusePath) {
      return `doku bulunamadı: ${name} (../Textures, Textures ve .brf klasöründe arandı) — damalı desen gösteriliyor.`;
    }
    const c = getTextureCache(primaryDiffusePath);
    if (c === "loading" || !c) return null;
    if (c.status === "error") {
      return `doku dönüştürülemedi (${name}) — damalı desen gösteriliyor.`;
    }
    return null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [primaryDiffuseName, primaryDiffusePath, texTick]);

  const activeSlotIssue = useMemo<string | null>(() => {
    if (!primaryView || options.paintMode !== "bump" && options.paintMode !== "specular") {
      return null;
    }
    const mat = primaryView.material;
    if (!mat) return null;
    const slotName = options.paintMode === "bump" ? mat.bump : mat.specular;
    const slotPath = options.paintMode === "bump" ? mat.bumpPath : mat.specularPath;
    const st = slotStateFromCache(slotPath, slotName);
    if (st.state === "missing") {
      return `${options.paintMode === "bump" ? "bump" : "specular"} dokusu bulunamadı: ${slotName} — damalı desen gösteriliyor.`;
    }
    if (st.state === "error") {
      return `${options.paintMode === "bump" ? "bump" : "specular"} dokusu dönüştürülemedi: ${slotName} — damalı desen gösteriliyor.`;
    }
    return null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [primaryView, options.paintMode, texTick]);

  const allWarnings = useMemo<string[]>(() => {
    const list: string[] = [
      ...(summary?.warnings ?? []),
      ...(primaryView?.warnings ?? []),
    ];
    const flagOf = primaryView?.flags ?? selectedMesh?.flags;
    const flagBase =
      flagOf === undefined ? undefined : flagOf & ~0x30000;
    if (flagBase !== undefined && flagBase !== 0 && flagBase !== 1) {
      list.push(
        `Seçili mesh bayrağı standart dışı (taban ${flagBase}) — bu panel salt görüntüler (BRF yazma yok); bayrağı düzeltirken BRF bayrak kuralını denetleyin.`,
      );
    }
    if (primaryError) list.push(`3B ayrıntısı okunamadı: ${primaryError}`);
    if (morphWarning) list.push(morphWarning);
    return [...new Set(list)];
  }, [summary, primaryView, selectedMesh, primaryError, morphWarning]);

  const derivedSkin = useMemo(() => {
    if (!primaryView) return null;
    if ("error" in deriveView(primaryView)) return null;
    return buildSkinData(primaryView);
  }, [primaryView]);

  const decodedMatFlags = useMemo(
    () => decodeMaterialFlags(primaryView?.material?.flags ?? 0),
    [primaryView],
  );

  // --- Handlers -------------------------------------------------------------

  const setOpt = <K extends keyof SceneOptions>(
    key: K,
    value: SceneOptions[K],
  ) => {
    setOptions((prev) => ({ ...prev, [key]: value }));
  };
  const toggleOpt = (
    key: "wireframe" | "showNormals" | "showSkeleton" | "showBodies" | "showGrid" | "flipUvV",
  ) => {
    setOptions((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const selectMesh = (name: string) => {
    setSelection([name]);
  };
  const toggleMulti = (name: string) => {
    setSelection((prev) => {
      const valid = prev.filter((n) => meshNames.includes(n));
      if (valid.includes(name)) {
        const next = valid.filter((n) => n !== name);
        return next.length > 0 ? next : valid;
      }
      return [...valid, name];
    });
  };

  const selectAnimation = (name: string | null) => {
    setAnimName(name);
    setAnimPlaying(false);
    if (name && skeleton) {
      setOptions((prev) => ({ ...prev, showSkeleton: true }));
    }
  };

  const stepAnim = (delta: number) => {
    if (!animData || !animName) return;
    const range = animationFrameRange(animData);
    if (!range.hasKeys) return;
    setAnimPlaying(false);
    setAnimFrame((f) => {
      const next = Math.min(
        range.maxFrame,
        Math.max(range.minFrame, Math.round(f) + delta),
      );
      animFrameRef.current = next;
      return next;
    });
  };

  const stepMorph = (delta: number) => {
    if (primaryMorphCount <= 0) return;
    setMorphPlaying(false);
    setMorphFrame((f) =>
      Math.min(primaryMorphCount, Math.max(0, f + delta)),
    );
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const target = e.target as HTMLElement | null;
    const tag = target?.tagName?.toLowerCase() ?? "";
    const typing =
      tag === "input" ||
      tag === "textarea" ||
      tag === "select" ||
      !!target?.isContentEditable;
    if (typing || e.ctrlKey || e.metaKey || e.altKey) return;
    if (tag === "button" && (e.key === " " || e.key === "Enter")) return;
    const key = e.key;
    const lower = key.toLowerCase();
    const handled = () => e.preventDefault();
    if (lower === "w") {
      toggleOpt("wireframe");
      handled();
    } else if (lower === "n") {
      toggleOpt("showNormals");
      handled();
    } else if (lower === "k") {
      toggleOpt("showSkeleton");
      handled();
    } else if (lower === "x") {
      toggleOpt("showBodies");
      handled();
    } else if (lower === "g") {
      toggleOpt("showGrid");
      handled();
    } else if (lower === "u") {
      toggleOpt("flipUvV");
      handled();
    } else if (lower === "l") {
      setHideLod((v) => !v);
      handled();
    } else if (lower === "f") {
      setFocusSignal((n) => n + 1);
      handled();
    } else if (lower === "c") {
      if (effectiveSelection.length >= 2) setCompareOn(!compareActive);
      handled();
    } else if (key === " ") {
      if (animName && animData && skeleton && canPlayAnim) {
        setAnimPlaying((v) => !v);
      } else if (primaryMorphCount > 0) {
        setMorphPlaying((v) => !v);
      }
      handled();
    } else if (lower === "p") {
      if (canPlayAnim) setAnimPlaying((v) => !v);
      handled();
    } else if (lower === ",") {
      if (animName && animData && skeleton) stepAnim(-1);
      else stepMorph(-1);
      handled();
    } else if (lower === ".") {
      if (animName && animData && skeleton) stepAnim(1);
      else stepMorph(1);
      handled();
    } else if (lower === "1") {
      setOpt("paintMode", "texture");
      handled();
    } else if (lower === "2") {
      setOpt("paintMode", "solid");
      handled();
    } else if (lower === "3") {
      setOpt("wireframe", true);
      handled();
    } else if (lower === "4") {
      toggleOpt("showNormals");
      handled();
    }
  };

  // --- Open / external (kept behaviour) ------------------------------------

  const pick = async () => {
    try {
      const picked = await dialogs.pickFile("BRF modeli seç", [
        { name: "BRF Modelleri", extensions: ["brf"] },
      ]);
      if (picked) setPath(picked);
    } catch (e) {
      store.pushConsole(`Dosya seçilemedi: ${String(e)}`);
    }
  };

  const openExternal = async () => {
    if (!path) return;
    if (!inTauri) {
      store.pushConsole("Dosya masaüstü uygulamasında açılır.");
      return;
    }
    try {
      await opener.open(path);
    } catch (e) {
      store.pushConsole(
        splitPath(path).ext === "brf"
          ? `BRF açılamadı — OpenBRF dosya ilişkilendirmesi yoksa Blender ile açın: ${String(e)}`
          : `Dış editör açılamadı: ${String(e)}`,
      );
    }
  };

  // --- Header ---------------------------------------------------------------

  const header =
    path || brfFiles.length > 0 ? (
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
          flexShrink: 0,
        }}
      >
        <Box size={15} style={{ color: "var(--muted)", flexShrink: 0 }} />
        {brfFiles.length > 0 ? (
          <div style={{ width: 270, maxWidth: 320 }}>
            <SearchSelect
              value={path && brfFiles.some((b) => b.path === path) ? path : ""}
              onChange={(val) => {
                if (val) setPath(val);
              }}
              height={26}
              placeholder={
                path
                  ? info
                    ? info.name
                    : path
                  : `BRF dosyası seçin (${brfFiles.length})…`
              }
              searchPlaceholder="BRF paketi ara…"
              options={brfFiles.map((e) => ({
                value: e.path,
                label: e.name,
                sublabel: e.rel && e.rel !== e.name ? e.rel : undefined,
              }))}
            />
          </div>
        ) : (
          <span
            style={{
              fontSize: "var(--fs-md)",
              fontWeight: 600,
              color: "var(--text-strong)",
            }}
          >
            {info ? info.name : "BRF İnceleyici"}
          </span>
        )}
        <span style={{ flex: 1 }} />
        {isBrf && summary && (
          <>
            <button
              type="button"
              className={`uw-pill ${hideLod ? "active" : ""}`}
              onClick={() => setHideLod((v) => !v)}
              aria-pressed={hideLod}
              title="LOD kopyalarını (.lod1, .lod2...) listede gizle veya göster (L)"
              style={{ height: 24, fontSize: "var(--fs-sm)" }}
            >
              LOD gizle
            </button>
            <button
              type="button"
              className={`uw-pill ${showInspector ? "active" : ""}`}
              onClick={() => setShowInspector((v) => !v)}
              aria-pressed={showInspector}
              title="Sağ bilgi panelini aç / kapat"
              style={{ height: 24, fontSize: "var(--fs-sm)" }}
            >
              Bilgi
            </button>
          </>
        )}
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          title="Başka BRF dosyası aç"
          onClick={() => void pick()}
        >
          <FolderOpen size={13} />
          Aç
        </button>
        {path && (
          <button
            type="button"
            className="uw-btn uw-btn-ghost uw-btn-sm"
            title="Dışarıda aç (OpenBRF / Blender)"
            onClick={() => void openExternal()}
          >
            <ExternalLink size={13} />
          </button>
        )}
      </div>
    ) : null;

  const placeholder = (body: React.ReactNode) => (
    <div
      style={{
        flex: 1,
        overflow: "auto",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
    >
      <div
        style={{
          maxWidth: 520,
          width: "100%",
          padding: "26px 24px 22px",
          textAlign: "center",
        }}
      >
        <Box size={48} strokeWidth={1.1} style={{ color: "var(--faint)" }} />
        {body}
      </div>
    </div>
  );

  // --- Body -----------------------------------------------------------------

  let body: React.ReactNode;

  if (!path) {
    body = (
      <div
        className="uw-scroll"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 32,
        }}
      >
        <div
          style={{
            maxWidth: 560,
            width: "100%",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            gap: 14,
          }}
        >
          <Box
            size={32}
            strokeWidth={1.3}
            style={{ color: "var(--muted)" }}
          />
          <div className="uw-heading" style={{ fontSize: "var(--fs-lg)" }}>
            BRF Model İnceleyici
          </div>
          <div
            style={{
              fontSize: "var(--fs-md)",
              color: "var(--muted)",
              textAlign: "center",
              lineHeight: 1.55,
            }}
          >
            {brfFiles.length > 0
              ? `Projede ${brfFiles.length} BRF paketi bulundu — aşağıdan seçin veya diskten açın.`
              : "Mesh, malzeme, iskelet/animasyon ve DDS doku önizlemesi için modunuzun Resource/ veya Warband CommonRes/ klasöründen bir .brf dosyası seçin."}
          </div>
          <button
            type="button"
            className="uw-btn uw-btn-primary"
            onClick={() => void pick()}
          >
            <FolderOpen size={13} />
            Diskten Dosya Seç
          </button>
          {brfFiles.length > 0 && (
            <div
              style={{
                width: "100%",
                marginTop: 8,
                display: "grid",
                gridTemplateColumns: "repeat(auto-fill, minmax(220px, 1fr))",
                gap: 6,
                maxHeight: 280,
                overflowY: "auto",
              }}
            >
              {brfFiles.map((e) => (
                <button
                  key={e.path}
                  type="button"
                  onClick={() => setPath(e.path)}
                  title={e.rel || e.name}
                  className="uw-btn"
                  style={{
                    justifyContent: "flex-start",
                    height: 30,
                    padding: "0 10px",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  <Box
                    size={12}
                    color="var(--muted)"
                    style={{ flexShrink: 0 }}
                  />
                  <span
                    className="mono"
                    style={{
                      fontSize: "var(--fs-sm)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                    }}
                  >
                    {e.name}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    );
  } else if (!isBrf) {
    body = placeholder(
      <>
        <p
          style={{
            fontSize: "var(--fs-md)",
            lineHeight: 1.65,
            color: "var(--muted)",
            margin: "12px 0 0",
          }}
        >
          Bu görüntüleyici bu dilimde yalnızca{" "}
          <span className="mono">.brf</span> dosyalarını açar (
          {info?.ext || "uzantısız"} seçildi).
        </p>
        {!PHOTO_PANEL_HIDDEN && isImage && (
          <div
            style={{
              marginTop: 14,
              display: "flex",
              justifyContent: "center",
            }}
          >
            <button
              type="button"
              className="uw-model3d-btn-secondary"
              style={btnSecondary}
              onClick={() => store.openPhoto(path)}
            >
              <Box size={14} />
              Fotoğraf tezgâhında aç
            </button>
          </div>
        )}
        <p
          style={{
            fontSize: "var(--fs-md)",
            lineHeight: 1.65,
            color: "var(--faint)",
            margin: "14px 0 0",
          }}
        >
          OpenBRF yüklüyse dosya ilişkilendirmesiyle açılır; yoksa Blender'a
          sürükleyin (OBJ aktarımı OpenBRF'den) — ya da üstten bir BRF seçin.
        </p>
      </>,
    );
  } else if (!inTauri) {
    body = placeholder(
      <p
        style={{
          fontSize: "var(--fs-md)",
          lineHeight: 1.65,
          color: "var(--muted)",
          margin: "12px 0 0",
        }}
      >
        Tarayıcı modunda BRF çözümlenemez — masaüstü uygulamasında deneyin.
        (Dosya seçimi ve dışarıda açma da masaüstünde çalışır.)
      </p>,
    );
  } else {
    const canCompare = effectiveSelection.length >= 2;
    const lodOfSelected = displayPrimaryName
      ? parseLodName(displayPrimaryName)
      : null;
    const primaryMat = primaryView?.material ?? null;
    const bbox = primaryView?.bbox ?? selectedMesh?.bbox ?? null;
    const fileWarnings = allWarnings.filter((w) => !w.includes("not the standard"));
    const flagWarnings = allWarnings.filter((w) => w.includes("not the standard"));

    body = (
      <div
        ref={(el) => {
          panelRootRef.current = el;
        }}
        tabIndex={-1}
        onKeyDown={handleKeyDown}
        onPointerDownCapture={(e) => {
          const t = e.target as HTMLElement | null;
          const tag = t?.tagName ?? "";
          if (
            !["INPUT", "TEXTAREA", "SELECT", "BUTTON", "OPTION"].includes(
              tag,
            ) &&
            !t?.isContentEditable
          ) {
            panelRootRef.current?.focus({ preventScroll: true });
          }
        }}
        style={{
          flex: 1,
          display: "flex",
          minHeight: 0,
          outline: "none",
        }}
      >
        {/* Left: mesh list with multi-select checkboxes */}
        <aside
          className="uw-pane-list"
          style={{ width: 224, flexShrink: 0, overflow: "hidden" }}
        >
          <div
            style={{
              padding: "6px 8px",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <input
              className="uw-input"
              value={meshSearch}
              onChange={(e) => setMeshSearch(e.target.value)}
              placeholder={`Mesh ara${summary ? ` (${summary.meshes.length})` : ""}…`}
              aria-label="Mesh ara"
              style={{ width: "100%", height: 24, fontSize: "var(--fs-sm)" }}
            />
            <div
              style={{
                marginTop: 4,
                fontSize: "var(--fs-xs)",
                color: "var(--muted)",
                display: "flex",
                justifyContent: "space-between",
              }}
            >
              <span>Ctrl+tık: çoklu seçim</span>
              <span>{effectiveSelection.length} seçili</span>
            </div>
          </div>
          <div className="uw-scroll" style={{ padding: "2px 0" }}>
            {summaryLoading && (
              <div
                style={{
                  fontSize: "var(--fs-md)",
                  color: "var(--muted)",
                  padding: "8px 10px",
                }}
              >
                Yükleniyor…
              </div>
            )}
            {summaryError && (
              <div
                role="alert"
                style={{
                  fontSize: "var(--fs-md)",
                  lineHeight: 1.5,
                  color: "var(--error)",
                  padding: "8px 10px",
                  overflowWrap: "anywhere",
                }}
              >
                Özet okunamadı: {describeBrfError(summaryError)}
              </div>
            )}
            {summary && summary.meshes.length === 0 && !summaryError && (
              <div
                style={{
                  fontSize: "var(--fs-md)",
                  color: "var(--muted)",
                  padding: "8px 10px",
                }}
              >
                Bu dosyada mesh yok.
              </div>
            )}
            {summary &&
              summary.meshes.length > 0 &&
              visibleMeshes.length === 0 &&
              !summaryError && (
                <div
                  style={{
                    fontSize: "var(--fs-md)",
                    color: "var(--muted)",
                    padding: "8px 10px",
                    lineHeight: 1.5,
                  }}
                >
                  Aramaya uyan mesh yok.
                  {hideLod ? " LOD kopyaları gizli." : ""}
                </div>
              )}
            <div style={{ display: "flex", flexDirection: "column" }}>
              {visibleMeshes.map((m) => {
                const active = primaryName === m.name;
                const inMulti = effectiveSelection.includes(m.name);
                const textureMissing =
                  !!m.textureName?.trim() && !m.texturePath;
                const lodInfo = parseLodName(m.name);
                return (
                  <div
                    key={m.name}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      borderLeft: active
                        ? "2px solid var(--accent)"
                        : "2px solid transparent",
                      background: active ? "var(--list-selected)" : "transparent",
                      minWidth: 0,
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={inMulti}
                      onChange={() => toggleMulti(m.name)}
                      aria-label={`Çoklu seçimde tut: ${m.name}`}
                      title="Çoklu seçimde tut (birleşik görünüm / yan yana karşılaştırma)"
                      style={{
                        margin: "0 2px 0 6px",
                        cursor: "pointer",
                        flexShrink: 0,
                      }}
                    />
                    <button
                      type="button"
                      onClick={(e) => {
                        if (e.ctrlKey || e.metaKey || e.shiftKey) {
                          toggleMulti(m.name);
                        } else {
                          selectMesh(m.name);
                        }
                      }}
                      aria-pressed={active}
                      title={`${m.name} · ${m.triangleCount} üçgen · ${m.vertexCount} köşe`}
                      style={{
                        flex: 1,
                        minWidth: 0,
                        height: 25,
                        display: "flex",
                        alignItems: "center",
                        gap: 5,
                        textAlign: "left",
                        padding: "0 6px 0 3px",
                        borderRadius: 0,
                        border: "none",
                        background: "transparent",
                        color: active ? "var(--text-strong)" : "var(--text)",
                        fontSize: "var(--fs-md)",
                        fontWeight: active ? 600 : 400,
                        cursor: "pointer",
                      }}
                    >
                      <span
                        style={{
                          flex: 1,
                          minWidth: 0,
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {m.name}
                      </span>
                      {lodInfo && (
                        <span
                          title={`LOD seviyesi ${lodInfo.level}`}
                          style={{
                            fontSize: "var(--fs-xs)",
                            color: "var(--muted)",
                            border: "1px solid var(--border)",
                            borderRadius: 2,
                            padding: "0 3px",
                            flexShrink: 0,
                          }}
                        >
                          L{lodInfo.level}
                        </span>
                      )}
                      {textureMissing && (
                        <span
                          title={`Doku bulunamadı: ${m.textureName}`}
                          style={{
                            width: 5,
                            height: 5,
                            borderRadius: "50%",
                            background: "var(--warning)",
                            flexShrink: 0,
                          }}
                        />
                      )}
                    </button>
                  </div>
                );
              })}
            </div>
          </div>
        </aside>

        {/* Center: toolbar + timelines + viewport(s) */}
        <main
          style={{
            flex: 1,
            minWidth: 0,
            display: "flex",
            flexDirection: "column",
            background: "var(--bg)",
          }}
        >
          <div
            role="toolbar"
            aria-label="3B görüntüleme araçları"
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              padding: "5px 10px",
              borderBottom: "1px solid var(--border)",
              background: "var(--surface)",
              flexWrap: "wrap",
              flexShrink: 0,
            }}
          >
            <button
              type="button"
              style={toolBtn(options.wireframe)}
              aria-pressed={options.wireframe}
              title="Tel kafes kipi (W)"
              onClick={() => toggleOpt("wireframe")}
            >
              Tel kafes
            </button>
            <button
              type="button"
              style={toolBtn(options.showNormals)}
              aria-pressed={options.showNormals}
              title="Normal vektörlerini çiz (N) — büyük modelde seyreltilir"
              onClick={() => toggleOpt("showNormals")}
            >
              Normaller
            </button>
            <button
              type="button"
              style={toolBtn(options.showSkeleton)}
              aria-pressed={options.showSkeleton}
              title="İskelet kemik çizgileri (K) — kemikler dinlenme ya da animasyon pozunda"
              onClick={() => toggleOpt("showSkeleton")}
            >
              İskelet
            </button>
            <button
              type="button"
              style={toolBtn(options.showBodies)}
              aria-pressed={options.showBodies}
              title="Çarpışma gövdelerini X-ray çizgileriyle göster (X): küre, kapsül, yüz, manifold"
              onClick={() => toggleOpt("showBodies")}
            >
              Çarpışma X-ray
            </button>
            <button
              type="button"
              style={toolBtn(options.showGrid)}
              aria-pressed={options.showGrid}
              title="Zemin ızgarasını göster/gizle (G)"
              onClick={() => toggleOpt("showGrid")}
            >
              Izgara
            </button>
            <button
              type="button"
              style={toolBtn(options.flipUvV)}
              aria-pressed={options.flipUvV}
              title="Dikey UV yönünü ters çevir (U) — standart dışı aktarımlar için"
              onClick={() => toggleOpt("flipUvV")}
            >
              UV çevir
            </button>
            <span
              style={{
                width: 1,
                height: 18,
                background: "var(--border)",
                margin: "0 2px",
              }}
            />
            <button
              type="button"
              style={toolBtn(compareActive, !canCompare)}
              aria-pressed={compareActive}
              disabled={!canCompare}
              title={
                canCompare
                  ? "Seçili modelleri yan yana ayrı görünümlerde karşılaştır (C)"
                  : "Yan yana karşılaştırma için en az 2 mesh seçin (Ctrl+tık veya onay kutusu)"
              }
              onClick={() => setCompareOn(!compareActive)}
              aria-label="Yan yana karşılaştır"
            >
              Karşılaştır{compareActive ? " ✓" : ""}
            </button>
            <button
              type="button"
              style={toolBtn(false)}
              title="Kamerayı seçili modellere odakla (F)"
              onClick={() => setFocusSignal((n) => n + 1)}
            >
              Odağa al
            </button>
            <label style={toolLabelStyle}>
              Görünüm
              <select
                aria-label="Görünüm kipi"
                className="uw-input"
                style={selectStyle}
                value={options.paintMode}
                onChange={(e) => setOpt("paintMode", e.target.value as PaintMode)}
              >
                {PAINT_MODES.map((m) => (
                  <option key={m.value} value={m.value}>
                    {m.label}
                  </option>
                ))}
              </select>
            </label>
            {options.paintMode === "vertexColor" && (
              <label style={toolLabelStyle}>
                Renk sırası
                <select
                  aria-label="Köşe rengi kanal sırası"
                  className="uw-input"
                  style={selectStyle}
                  value={options.colorOrder}
                  onChange={(e) =>
                    setOpt(
                      "colorOrder",
                      e.target.value === "bgra" ? "bgra" : "rgba",
                    )
                  }
                >
                  <option value="rgba">Dosya sırası (RGBA)</option>
                  <option value="bgra">BGRA (deneysel)</option>
                </select>
              </label>
            )}
            {lodLevels.length > 0 && (
              <label style={toolLabelStyle}>
                LOD
                <select
                  aria-label="LOD seviyesi"
                  className="uw-input"
                  style={selectStyle}
                  value={
                    lodMode === "auto"
                      ? "auto"
                      : lodMode === "all"
                        ? "all"
                        : String(lodMode)
                  }
                  onChange={(e) => {
                    const v = e.target.value;
                    if (v === "auto" || v === "all") {
                      setLodMode(v);
                      setCompareOn(false);
                    } else {
                      setLodMode(Number(v));
                    }
                  }}
                >
                  <option value="auto">Otomatik (seçilen)</option>
                  <option value="all">Tümü (lod0..{lodLevels[lodLevels.length - 1]})</option>
                  {lodLevels.map((l) => (
                    <option key={l} value={String(l)}>
                      lod{l}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {lodResult.missing.length > 0 && (
              <span
                role="status"
                style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}
              >
                LOD kopyası yok: {lodResult.missing.join(", ")}
              </span>
            )}
          </div>

          {/* Animation timeline */}
          {animInfos.length > 0 && (
            <div
              role="group"
              aria-label="Animasyon zaman çizelgesi"
              style={timelineRow}
            >
              <span
                style={{
                  fontSize: "var(--fs-sm)",
                  fontWeight: 600,
                  color: "var(--muted)",
                }}
              >
                Animasyon
              </span>
              <select
                aria-label="Animasyon seç"
                className="uw-input"
                style={{ ...selectStyle, maxWidth: 220 }}
                value={animName ?? ""}
                onChange={(e) => selectAnimation(e.target.value || null)}
              >
                <option value="">— seçilmedi —</option>
                {animInfos.map((a) => (
                  <option key={a.name} value={a.name}>
                    {a.name} ({a.boneTracks} iz, {a.rotationKeys} anahtar)
                  </option>
                ))}
              </select>
              <button
                type="button"
                style={toolBtn(animPlaying, !canPlayAnim)}
                disabled={!canPlayAnim}
                aria-label={animPlaying ? "Animasyonu duraklat" : "Animasyonu oynat"}
                title="Oynat / duraklat (P veya Boşluk)"
                onClick={() => setAnimPlaying((v) => !v)}
              >
                {animPlaying ? "⏸ Duraklat" : "▶ Oynat"}
              </button>
              <button
                type="button"
                style={toolBtn(false, !canPlayAnim)}
                disabled={!canPlayAnim}
                aria-label="Önceki animasyon karesi"
                title="Önceki kare (,)"
                onClick={() => stepAnim(-1)}
              >
                ◀
              </button>
              <button
                type="button"
                style={toolBtn(false, !canPlayAnim)}
                disabled={!canPlayAnim}
                aria-label="Sonraki animasyon karesi"
                title="Sonraki kare (.)"
                onClick={() => stepAnim(1)}
              >
                ▶
              </button>
              <input
                type="range"
                aria-label="Animasyon karesi"
                min={animRange?.minFrame ?? 0}
                max={Math.max(
                  animRange?.maxFrame ?? 0,
                  (animRange?.minFrame ?? 0) + 1,
                )}
                step={1}
                value={Math.round(animFrame)}
                disabled={!animData || !animRange?.hasKeys}
                onChange={(e) => {
                  setAnimPlaying(false);
                  const v = Number(e.target.value);
                  animFrameRef.current = v;
                  setAnimFrame(v);
                }}
                style={{ flex: 1, minWidth: 90 }}
              />
              <span
                className="mono"
                style={{
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                  minWidth: 82,
                  textAlign: "right",
                }}
              >
                kare {Math.round(animFrame)} / {animRange?.maxFrame ?? 0}
              </span>
              <label style={toolLabelStyle}>
                Hız
                <select
                  aria-label="Oynatma hızı"
                  className="uw-input"
                  style={selectStyle}
                  value={String(speed)}
                  onChange={(e) => setSpeed(Number(e.target.value))}
                >
                  {[0.25, 0.5, 1, 2].map((s) => (
                    <option key={s} value={String(s)}>
                      {s}x
                    </option>
                  ))}
                </select>
              </label>
              <label style={{ ...toolLabelStyle, cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={animLoop}
                  onChange={(e) => setAnimLoop(e.target.checked)}
                />
                döngü
              </label>
              {animLoading && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Animasyon yükleniyor…
                </span>
              )}
              {animName && (
                <span
                  style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}
                  title="Dosyadaki quaternion bileşen sırası (xyzw) olduğu gibi yorumlanır; kemik eksen sırası ve ağırlık normalleştirmesi oyun deneyiyle doğrulanmalıdır."
                >
                  önizleme deneysel
                </span>
              )}
              {animError && (
                <span
                  role="alert"
                  style={{ fontSize: "var(--fs-sm)", color: "var(--error)" }}
                >
                  {animError}
                </span>
              )}
              {!skeleton && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                  Bu dosyada iskelet yok; oynatma için iskelet gerekli (başka
                  .brf dosyasında olabilir).
                </span>
              )}
              {animName && canPlayAnim && primaryView && primaryView.skinGroups.length === 0 && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Seçili mesh derili değil: iskelet oynar, mesh sabit kalır.
                </span>
              )}
              {!canPlayAnim && animName && !animLoading && !animError && skeleton && animRange && !animRange.hasKeys && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                  Bu animasyonda anahtar kare yok.
                </span>
              )}
            </div>
          )}

          {/* Morph / extra vertex-frame timeline */}
          {primaryMorphCount > 0 && (
            <div
              role="group"
              aria-label="Ek kare zaman çizelgesi"
              style={timelineRow}
            >
              <span
                style={{
                  fontSize: "var(--fs-sm)",
                  fontWeight: 600,
                  color: "var(--muted)",
                }}
              >
                Ek kare (vertex anim)
              </span>
              <button
                type="button"
                style={toolBtn(morphPlaying)}
                aria-pressed={morphPlaying}
                aria-label={morphPlaying ? "Ek kareleri duraklat" : "Ek kareleri oynat"}
                title="Ek kareleri oynat / duraklat (Boşluk)"
                onClick={() => setMorphPlaying((v) => !v)}
              >
                {morphPlaying ? "⏸ Duraklat" : "▶ Oynat"}
              </button>
              <button
                type="button"
                style={toolBtn(false)}
                aria-label="Önceki ek kare"
                title="Önceki kare (,)"
                onClick={() => stepMorph(-1)}
              >
                ◀
              </button>
              <button
                type="button"
                style={toolBtn(false)}
                aria-label="Sonraki ek kare"
                title="Sonraki kare (.)"
                onClick={() => stepMorph(1)}
              >
                ▶
              </button>
              <input
                type="range"
                aria-label="Ek kare"
                min={0}
                max={primaryMorphCount}
                step={1}
                value={Math.min(morphFrame, primaryMorphCount)}
                onChange={(e) => {
                  setMorphPlaying(false);
                  setMorphFrame(Number(e.target.value));
                }}
                style={{ flex: 1, minWidth: 90 }}
              />
              <span
                className="mono"
                style={{
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                  minWidth: 140,
                  textAlign: "right",
                }}
              >
                {morphFrame === 0
                  ? `taban kare · ${primaryMorphCount} ek kare`
                  : `kare ${morphFrame}/${primaryMorphCount} · t=${(primaryView ? morphFrameTime(primaryView, morphFrame) : null) ?? "?"}`}
              </span>
            </div>
          )}

          {morphWarning && (
            <div
              role="status"
              style={{
                padding: "3px 10px",
                fontSize: "var(--fs-sm)",
                color: "var(--warning)",
                borderBottom: "1px solid var(--border)",
                background: "var(--surface)",
                flexShrink: 0,
              }}
            >
              {morphWarning}
            </div>
          )}

          {/* Viewport area */}
          <div style={{ flex: 1, minHeight: 0, position: "relative" }}>
            {compareActive ? (
              <div
                style={{
                  position: "absolute",
                  inset: 0,
                  display: "grid",
                  gridTemplateColumns:
                    paneBundles.length <= 3
                      ? `repeat(${Math.max(1, paneBundles.length)}, minmax(0, 1fr))`
                      : "repeat(2, minmax(0, 1fr))",
                  gridAutoRows:
                    paneBundles.length <= 3 ? "minmax(0, 1fr)" : "minmax(180px, 1fr)",
                  overflow: "auto",
                }}
              >
                {paneBundles.map((bundle) => {
                  const issue = entryDiffuseIssue(bundle.entry);
                  return (
                    <div
                      key={bundle.key}
                      style={{
                        position: "relative",
                        minWidth: 0,
                        minHeight: 0,
                        display: "flex",
                        flexDirection: "column",
                        border: "1px solid var(--border)",
                      }}
                    >
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          padding: "3px 8px",
                          fontSize: "var(--fs-sm)",
                          background: "var(--surface)",
                          borderBottom: "1px solid var(--border)",
                          flexShrink: 0,
                          minWidth: 0,
                        }}
                      >
                        <span
                          className="mono"
                          style={{
                            fontWeight: 600,
                            color: "var(--text-strong)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                            flex: 1,
                            minWidth: 0,
                          }}
                          title={bundle.entry.label}
                        >
                          {bundle.entry.label}
                        </span>
                        <span
                          className="mono"
                          style={{ color: "var(--muted)", flexShrink: 0 }}
                        >
                          {bundle.entry.view.triangleCount} üçgen
                        </span>
                        {issue && (
                          <span title={issue} aria-label={issue}>
                            <AlertTriangle
                              size={12}
                              style={{ color: "var(--warning)" }}
                            />
                          </span>
                        )}
                      </div>
                      <div style={{ flex: 1, minHeight: 0, position: "relative" }}>
                        <Viewport3D
                          entries={bundle.list}
                          options={sceneOptions}
                          skeleton={skeleton}
                          pose={pose}
                          bodies={bodiesForScene}
                          focusSignal={focusSignal}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            ) : (
              <Viewport3D
                entries={entries}
                options={sceneOptions}
                skeleton={skeleton}
                pose={pose}
                bodies={bodiesForScene}
                focusSignal={focusSignal}
              />
            )}

            {/* Loading chip */}
            {!summaryError &&
              (summaryLoading ||
                (primaryLoading && !!scenePath && !primaryError && !summary)) && (
                <div
                  style={{
                    position: "absolute",
                    top: 10,
                    left: 10,
                    fontSize: "var(--fs-md)",
                    color: "var(--text)",
                    background: "var(--surface)",
                    border: "1px solid var(--border-strong)",
                    borderRadius: 2,
                    padding: "4px 10px",
                    pointerEvents: "none",
                  }}
                >
                  {summaryLoading ? "Yükleniyor…" : "Model yükleniyor…"}
                </div>
              )}
            {summary && !summaryLoading && summary.meshes.length === 0 && (
              <div
                role="status"
                style={{
                  position: "absolute",
                  left: "50%",
                  top: "44%",
                  transform: "translate(-50%, -50%)",
                  maxWidth: "80%",
                  textAlign: "center",
                  fontSize: "var(--fs-md)",
                  lineHeight: 1.6,
                  color: "var(--muted)",
                  background: "var(--surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 2,
                  padding: "10px 14px",
                }}
              >
                Bu dosyada gösterilecek mesh yok.
                {summary.materials.length > 0 ||
                summary.skeletons.length > 0 ||
                summary.skeletonAnims.length > 0
                  ? ` (malzeme ${summary.materials.length}, iskelet ${summary.skeletons.length}, animasyon ${summary.skeletonAnims.length})`
                  : ""}
              </div>
            )}

            {/* Summary / whole-file failure (corrupt file, unknown section...) */}
            {summaryError && (
              <div
                role="alert"
                style={{
                  position: "absolute",
                  left: "50%",
                  top: "42%",
                  transform: "translate(-50%, -50%)",
                  maxWidth: "82%",
                  fontSize: "var(--fs-md)",
                  lineHeight: 1.65,
                  color: "var(--error)",
                  background: "var(--surface)",
                  border: "1px solid var(--error)",
                  borderRadius: 2,
                  padding: "10px 14px",
                  overflowWrap: "anywhere",
                }}
              >
                Dosya açılamadı: {describeBrfError(summaryError)}
              </div>
            )}
            {compareActive && entries.length > 8 && (
              <div
                role="status"
                style={{
                  position: "absolute",
                  top: 8,
                  left: "50%",
                  transform: "translateX(-50%)",
                  fontSize: "var(--fs-sm)",
                  color: "var(--text)",
                  background: "var(--surface)",
                  border: "1px solid var(--border-strong)",
                  borderRadius: 2,
                  padding: "3px 10px",
                  pointerEvents: "none",
                }}
              >
                İlk 8 model yan yana gösteriliyor ({entries.length} seçili).
              </div>
            )}

            {/* Errors: per-entry view failures (safe, explicit messages) */}
            {(built.errors.length > 0 || primaryError) && (
              <div
                role="alert"
                style={{
                  position: "absolute",
                  left: "50%",
                  top: 14,
                  transform: "translateX(-50%)",
                  maxWidth: "82%",
                  fontSize: "var(--fs-md)",
                  lineHeight: 1.6,
                  color: "var(--error)",
                  background: "var(--surface)",
                  border: "1px solid var(--error)",
                  borderRadius: 2,
                  padding: "6px 12px",
                  overflowWrap: "anywhere",
                  zIndex: 2,
                }}
              >
                {(built.errors.length > 0
                  ? built.errors
                  : ["3B verisi okunamadı: " + (primaryError ?? "")]
                ).map((msg, i) => (
                  <div key={i}>3B verisi çözümlenemedi: {msg}</div>
                ))}
              </div>
            )}

            {/* Bodies X-ray status / errors */}
            {options.showBodies && bodiesLoading && (
              <div
                style={{
                  position: "absolute",
                  bottom: 10,
                  right: 10,
                  fontSize: "var(--fs-sm)",
                  color: "var(--text)",
                  background: "var(--surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 2,
                  padding: "3px 8px",
                  pointerEvents: "none",
                }}
              >
                Çarpışma gövdeleri yükleniyor…
              </div>
            )}
            {options.showBodies && bodiesForSceneError && (
              <div
                role="alert"
                style={{
                  position: "absolute",
                  bottom: 36,
                  left: 10,
                  maxWidth: "60%",
                  fontSize: "var(--fs-sm)",
                  color: "var(--error)",
                  background: "var(--surface)",
                  border: "1px solid var(--error)",
                  borderRadius: 2,
                  padding: "4px 8px",
                  overflowWrap: "anywhere",
                }}
              >
                Çarpışma verisi okunamadı: {bodiesForSceneError}
              </div>
            )}
            {options.showBodies &&
              bodiesForScene &&
              bodiesForScene.length === 0 && (
                <div
                  role="status"
                  style={{
                    position: "absolute",
                    bottom: 10,
                    right: 10,
                    fontSize: "var(--fs-sm)",
                    color: "var(--warning)",
                    background: "var(--surface)",
                    border: "1px solid var(--border)",
                    borderRadius: 2,
                    padding: "3px 8px",
                  }}
                >
                  Bu dosyada çarpışma gövdesi (body) yok.
                </div>
              )}

            {/* Texture issue badge (primary / active slot) */}
            {(textureIssueText || activeSlotIssue) && (
              <div
                style={{
                  position: "absolute",
                  top: 10,
                  right: 10,
                  maxWidth: "52%",
                  pointerEvents: "none",
                  background: "var(--surface)",
                  border: "1px solid var(--border-strong)",
                  borderRadius: 2,
                  padding: "5px 8px",
                  zIndex: 1,
                }}
              >
                <TextureIssueBadge
                  text={activeSlotIssue ?? (textureIssueText as string)}
                />
              </div>
            )}

            {/* Bottom-left status chip (single view) */}
            {!compareActive && displayPrimaryName && (
              <div
                style={{
                  position: "absolute",
                  left: 10,
                  bottom: 10,
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  padding: "3px 8px",
                  background: "var(--surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 2,
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                  maxWidth: "calc(100% - 20px)",
                  flexWrap: "wrap",
                }}
              >
                <span
                  style={{
                    color: "var(--text-strong)",
                    fontWeight: 500,
                  }}
                >
                  {displayPrimaryName}
                </span>
                {entries.length > 1 && (
                  <span>· {entries.length} mesh birleşik</span>
                )}
                <span className="mono">
                  {selectedMesh?.triangleCount ?? primaryView?.triangleCount ?? 0}{" "}
                  üçgen
                </span>
                {primaryDiffuseName && (
                  <span className="mono">· {primaryDiffuseName}</span>
                )}
              </div>
            )}
          </div>
        </main>

        {/* Right: inspector */}
        <aside
          className="uw-pane-inspector"
          aria-label="Model bilgi paneli"
          style={{
            display: showInspector ? "block" : "none",
            width: 272,
            flexShrink: 0,
            borderLeft: "1px solid var(--border)",
            overflow: "auto",
            padding: "10px 12px",
          }}
        >
          {selectedMesh || primaryView ? (
            <>
              <SectionTitle>Model</SectionTitle>
              <Row label="Ad" value={displayPrimaryName ?? "—"} />
              <Row
                label="Üçgen"
                value={String(
                  primaryView?.triangleCount ?? selectedMesh?.triangleCount ?? 0,
                )}
              />
              <Row
                label="Köşe"
                value={String(
                  primaryView?.vertexCount ?? selectedMesh?.vertexCount ?? 0,
                )}
              />
              <Row
                label="Ek kare"
                value={String(
                  primaryView
                    ? primaryView.extraFrames.length
                    : (selectedMesh?.extraFrames ?? 0),
                )}
              />
              <Row
                label="Kemik grubu"
                value={String(
                  primaryView
                    ? primaryView.skinGroups.length
                    : (selectedMesh?.boneGroups ?? 0),
                )}
              />
              <Row
                label="İskelet"
                value={
                  skeleton
                    ? `${skeleton.name} · ${skeleton.bones.length} kemik`
                    : primaryView
                      ? "Bu dosyada yok"
                      : selectedMesh && selectedMesh.boneGroups > 0
                        ? "Var (ayrıntı bekleniyor)"
                        : "Yok"
                }
              />
              <Row
                label="Animasyon"
                value={primaryView ? String(primaryView.animations.length) : "—"}
              />
              <Row
                label="LOD"
                value={
                  lodOfSelected
                    ? `lod${lodOfSelected.level} (${lodOfSelected.base})`
                    : "—"
                }
              />
              <Row
                label="Bayrak"
                value={
                  primaryView
                    ? `${primaryView.flags} (0x${primaryView.flags.toString(16)})`
                    : selectedMesh
                      ? `${selectedMesh.flags} (0x${selectedMesh.flags.toString(16)})`
                      : "—"
                }
              />
              <Row label="Min" value={bbox?.min?.map(fmt).join(", ") ?? "—"} />
              <Row label="Max" value={bbox?.max?.map(fmt).join(", ") ?? "—"} />
              {derivedSkin && (
                <Row
                  label="Deri"
                  value={`${derivedSkin.totalInfluences} etki · ${derivedSkin.unweighted} etkisiz${derivedSkin.dropped > 0 ? ` · ${derivedSkin.dropped} kırpıldı` : ""}`}
                />
              )}

              <SectionTitle>Doku / Malzeme</SectionTitle>
              <Row label="Malzeme" value={materialInfo?.name || selectedMesh?.materialName || "—"} />
              <Row label="Shader" value={materialInfo?.shaderName || "—"} />
              <Row
                label="Diffuse A"
                value={slotSummaryText(
                  primaryMat
                    ? primaryMat.diffuseA
                    : primaryDiffuseName,
                  primaryDiffusePath,
                )}
              />
              <Row label="Diffuse B" value={materialInfo?.diffuseB || "—"} />
              <Row
                label="Bump"
                value={
                  primaryMat
                    ? slotSummaryText(primaryMat.bump, primaryMat.bumpPath)
                    : materialInfo?.bump || "—"
                }
              />
              <Row label="Environ" value={materialInfo?.environ || "—"} />
              <Row
                label="Specular"
                value={
                  primaryMat
                    ? slotSummaryText(primaryMat.specular, primaryMat.specularPath)
                    : materialInfo?.specular || "—"
                }
              />
              {materialInfo && (
                <>
                  <Row
                    label="Spec coeff"
                    value={String(materialInfo.specularCoeff)}
                  />
                  <Row
                    label="Spec RGB"
                    value={materialInfo.specularColor.map(fmt).join(", ")}
                  />
                </>
              )}
              {primaryDiffusePath && (
                <Row
                  label="Dosya"
                  value={
                    primaryDiffusePath.split(/[\\/]/).pop() ??
                    primaryDiffusePath
                  }
                />
              )}
              {textureIssueText && (
                <div style={{ marginTop: 8 }}>
                  <TextureIssueBadge text={textureIssueText} />
                </div>
              )}
              {primaryView?.material && (
                <details style={{ marginTop: 8 }}>
                  <summary
                    style={{
                      cursor: "pointer",
                      fontSize: "var(--fs-sm)",
                      color: "var(--muted)",
                      userSelect: "none",
                    }}
                  >
                    Malzeme bayrakları (0x
                    {primaryView.material.flags.toString(16)})
                  </summary>
                  <div style={{ marginTop: 6 }}>
                    <Row
                      label="Saydamlık"
                      value={materialTransparencyLabel(decodedMatFlags.transparency)}
                    />
                    <Row
                      label="Alfa testi"
                      value={
                        decodedMatFlags.alphaTest === 0
                          ? "yok"
                          : decodedMatFlags.alphaTest === 1
                            ? "geniş"
                            : decodedMatFlags.alphaTest === 2
                              ? "normal"
                              : "sıkı"
                      }
                    />
                    <Row
                      label="Render sırası"
                      value={String(decodedMatFlags.renderOrder)}
                    />
                    <Row
                      label="Specular"
                      value={decodedMatFlags.specularEnable ? "açık" : "kapalı"}
                    />
                    <Row
                      label="No-Z-write"
                      value={decodedMatFlags.noZWrite ? "var" : "yok"}
                    />
                    <Row
                      label="No-depth-test"
                      value={decodedMatFlags.noDepthTest ? "var" : "yok"}
                    />
                    <Row
                      label="Auto-normal"
                      value={decodedMatFlags.autoNormalizeNormals ? "var" : "yok"}
                    />
                    <Row
                      label="Invert bump"
                      value={decodedMatFlags.invertBumpmap ? "var" : "yok"}
                    />
                  </div>
                </details>
              )}
            </>
          ) : (
            <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>
              {summaryLoading ? "Yükleniyor…" : "Mesh seçilmedi."}
            </div>
          )}

          {allWarnings.length > 0 && (
            <details style={{ marginTop: 12 }}>
              <summary
                style={{
                  cursor: "pointer",
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                }}
              >
                Uyarılar ({allWarnings.length})
              </summary>
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: 5,
                  marginTop: 6,
                }}
              >
                {fileWarnings.slice(0, 20).map((w) => (
                  <div
                    key={w}
                    style={{
                      fontSize: "var(--fs-sm)",
                      lineHeight: 1.45,
                      color: "var(--muted)",
                      overflowWrap: "anywhere",
                    }}
                  >
                    {w}
                  </div>
                ))}
                {fileWarnings.length > 20 && (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                    +{fileWarnings.length - 20} uyarı daha
                  </div>
                )}
                {flagWarnings.length > 0 && (
                  <div
                    style={{
                      fontSize: "var(--fs-sm)",
                      color: "var(--warning)",
                      lineHeight: 1.45,
                    }}
                  >
                    {flagWarnings.join(" · ")}
                  </div>
                )}
              </div>
            </details>
          )}

          {bodiesForScene && (
            <>
              <SectionTitle>Çarpışma (X-ray)</SectionTitle>
              <Row label="Gövde" value={String(bodiesForScene.length)} />
              <Row
                label="Parça"
                value={String(
                  bodiesForScene.reduce((a, b) => a + b.partCount, 0),
                )}
              />
              <Row
                label="Poligon"
                value={String(
                  bodiesForScene.reduce((a, b) => a + b.polygonCount, 0),
                )}
              />
              {bodiesForScene.length > 0 && (
                <div
                  className="mono"
                  title={bodiesForScene.map((b) => b.name).join(", ")}
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: "var(--faint)",
                    marginTop: 4,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {bodiesForScene.map((b) => b.name).join(", ")}
                </div>
              )}
            </>
          )}

          {summary && (
            <>
              <SectionTitle>Dosya özeti</SectionTitle>
              <Row label="Mesh" value={String(summary.meshes.length)} />
              <Row label="Malzeme" value={String(summary.materials.length)} />
              <Row label="Doku" value={String(summary.textures.length)} />
              <Row label="İskelet" value={String(summary.skeletons.length)} />
              <Row label="Animasyon" value={String(summary.skeletonAnims.length)} />
              <Row label="Gövde" value={String(summary.bodies.length)} />
              {summary.textures.length > 0 && (
                <div
                  className="mono"
                  title={summary.textures.map(entryName).join(", ")}
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: "var(--faint)",
                    marginTop: 4,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {summary.textures.map(entryName).join(", ")}
                </div>
              )}
              {summary.skeletons.length > 0 && (
                <div
                  className="mono"
                  title={summary.skeletons.map(entryName).join(", ")}
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: "var(--faint)",
                    marginTop: 2,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {summary.skeletons.map(entryName).join(", ")}
                </div>
              )}
              {legacyBackend && (
                <div
                  style={{
                    marginTop: 8,
                    fontSize: "var(--fs-sm)",
                    color: "var(--warning)",
                    lineHeight: 1.45,
                  }}
                >
                  Bu backend sürümü zengin 3B verisini (ek kare, iskelet,
                  animasyon, çarpışma) sunmuyor; yalnız taban kare gösteriliyor.
                </div>
              )}
              {primaryView && primaryView.skeletons.length > 1 && (
                <div
                  style={{
                    marginTop: 6,
                    fontSize: "var(--fs-sm)",
                    color: "var(--muted)",
                    lineHeight: 1.45,
                  }}
                >
                  Dosyada {primaryView.skeletons.length} iskelet var; ilki
                  kullanılıyor: {primaryView.skeletons[0].name}.
                </div>
              )}
              {primaryView &&
                primaryView.skinGroups.length > 0 &&
                !skeleton && (
                  <div
                    style={{
                      marginTop: 6,
                      fontSize: "var(--fs-sm)",
                      color: "var(--warning)",
                      lineHeight: 1.45,
                    }}
                  >
                    Kemik grupları var ama bu dosyada iskelet yok (iskelet başka
                    bir .brf dosyasında olabilir).
                  </div>
                )}
            </>
          )}
        </aside>
      </div>
    );
  }

  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        background: "var(--bg)",
        color: "var(--text)",
      }}
    >
      <style>{`
        .uw-model3d-btn-primary:hover { background: var(--accent-hover); }
        .uw-model3d-btn-secondary:hover { background: var(--btn-secondary-hover); }
        .uw-model3d-btn-primary:disabled { opacity: 0.45; cursor: default; }
        .uw-model3d-btn-primary:disabled:hover { background: var(--accent); }
      `}</style>
      {header}
      {body}
    </div>
  );
}
