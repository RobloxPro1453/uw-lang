// S27 character preview: dresses a troop from its inventory pool with the
// skins record's body parts, real BRF skin weights and skeleton animation.
//
// Read-only: every toggle (inventory slot on/off, equipment candidate, hair
// / beard, animation frame) only changes this preview; no file is written.
// Reusable in two places:
// - CharacterStudio (standalone panel, full controls)
// - Record Workshop right rail (compact card) once rendered there with the
//   same props (record / inventoryIds / itemsById); it reads the workspace
//   from the Studio store and loads skins itself when `skins` is omitted.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  SkipBack,
  SkipForward,
  Target,
} from "lucide-react";
import type { TableRecord } from "../../api";
import { inTauri } from "../../api";
import { useStudio } from "../../store";
import Viewport3D, { type ViewportMeshEntry } from "../model3d/Viewport3D";
import type {
  SceneOptions,
  SceneTextureStates,
  TextureSlotState,
} from "../model3d/scene3d";
import {
  buildSkinData,
  type BrfMeshViewOut,
  type BrfSkeletonOut,
  type MeshGeometryData,
  type SkinData,
} from "../model3d/viewerMath";
import { ensureTextureLoaded, getTextureCache } from "../model3d/bridge";
import {
  bakeRigidGeometry,
  composePoses,
  composeSkeletons,
  computeCharacterPose,
  computeSkeletonRest,
  decodeBaseGeometry,
  HORSE_VIEWPORT_OFFSET,
  maxSkinBoneIndex,
  mirrorGeometryX,
  offsetSkinData,
  resolveBoneIndex,
  rigidSkinData,
  translateGeometry,
  type SkeletonRest,
} from "./characterMath";
import {
  errorText,
  fetchCharacterTables,
  loadMeshViewCached,
  loadSkeletonCached,
  scanCharacterResources,
  type CharacterPreviewIndex,
  type PreviewAnimationInfo,
} from "./characterData";
import {
  buildCharacterPlan,
  itemNameOf,
  itemTypeLabel,
  itemTypeOfRecord,
  MENU_PAGE_SIZE,
  pageSlice,
  readSkinParts,
  type CharacterPlan,
  type EquipSlotId,
} from "./equipment";
import PagedList from "./PagedList";
import { animationKeyOf, useAnimationTrack, type AnimationTrack } from "./useAnimationTrack";

export interface CharacterPreviewProps {
  record: TableRecord | null;
  inventoryIds: string[];
  itemsById: Map<string, TableRecord>;
  /** Preloaded skins records (project overrides + Native atlas). When omitted
   * the component loads them through the existing read-only table commands. */
  skins?: TableRecord[] | null;
  /** Compact spacing for the Record Workshop right rail. */
  compact?: boolean;
  /** Increment from a host panel to force a source rescan and table reload. */
  refreshSignal?: number;
  /** Only the 3D view: no header, slot list, controls or inventory. */
  viewportOnly?: boolean;
  /** Receives a portrait (PNG data URL) each time the view settles. */
  onPortrait?: (dataUrl: string) => void;
}

interface MeshCacheEntry {
  status: "loading" | "ready" | "error";
  view?: BrfMeshViewOut;
  error?: string;
}

interface PreparedResult {
  entries: ViewportMeshEntry[];
  warnings: string[];
  pending: number;
}

const sectionTitle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  fontWeight: 700,
  letterSpacing: "0.04em",
  textTransform: "uppercase",
  color: "var(--muted)",
  margin: "2px 0 6px",
};

const cardStyle: CSSProperties = {
  border: "1px solid var(--border)",
  borderRadius: 4,
  background: "var(--surface-subtle)",
  padding: "6px 8px",
  display: "flex",
  flexDirection: "column",
  gap: 2,
  minWidth: 0,
};

const smallBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 4,
  height: 24,
  padding: "0 8px",
  fontSize: "var(--fs-sm)",
  borderRadius: 3,
  border: "1px solid var(--border)",
  background: "var(--surface)",
  color: "var(--text)",
  cursor: "pointer",
  flexShrink: 0,
};

const linkBtn: CSSProperties = {
  ...smallBtn,
  border: "none",
  background: "transparent",
  color: "var(--link)",
  padding: "0 4px",
  height: 22,
};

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

function joinWarnings(...lists: Array<string[] | undefined | null>): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const list of lists) {
    if (!list) continue;
    for (const w of list) {
      if (w && !seen.has(w)) {
        seen.add(w);
        out.push(w);
      }
    }
  }
  return out;
}

// --- animation track panel -------------------------------------------------

interface TrackPanelProps {
  title: string;
  animations: PreviewAnimationInfo[];
  track: AnimationTrack;
  menuId: string;
  openMenu: string | null;
  setOpenMenu: (id: string | null) => void;
  emptyText: string;
  restLabel: string;
}

function TrackPanel({
  title,
  animations,
  track,
  menuId,
  openMenu,
  setOpenMenu,
  emptyText,
  restLabel,
}: TrackPanelProps) {
  const open = openMenu === menuId;
  const range = track.range;
  const span = range ? range.maxFrame - range.minFrame : 0;
  const canPlay = !!track.data && !!range && range.hasKeys && span > 0;
  const selectedName = track.selectedInfo?.name ?? restLabel;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 4, minWidth: 0 }}>
      <div style={sectionTitle}>{title}</div>
      {animations.length === 0 ? (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{emptyText}</div>
      ) : (
        <>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center" }}>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ height: 24, fontSize: "var(--fs-sm)" }}
              aria-expanded={open}
              onClick={() => setOpenMenu(open ? null : menuId)}
            >
              {selectedName}
            </button>
            {track.selectedKey ? (
              <button type="button" style={linkBtn} onClick={() => track.selectRest()} title="Dinlenme pozuna dön">
                <RotateCcw size={11} /> {restLabel}
              </button>
            ) : null}
            {track.loading ? <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>yükleniyor…</span> : null}
          </div>
          {open ? (
            <div onClick={(e) => e.stopPropagation()}>
              <PagedList
                items={animations}
                getKey={animationKeyOf}
                selectedKey={track.selectedKey}
                ariaLabel={`${title} animasyon listesi`}
                emptyText="Animasyon yok."
                onSelect={(a) => {
                  track.select(animationKeyOf(a));
                  setOpenMenu(null);
                }}
                render={(a) => (
                  <>
                    <span className="mono" style={{ color: "var(--text-strong)" }}>
                      {a.name}
                    </span>
                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                      {a.boneTracks} iz
                      {a.minFrame !== null && a.maxFrame !== null ? ` · kare ${a.minFrame}–${a.maxFrame}` : ""} · {a.source}
                    </span>
                  </>
                )}
              />
            </div>
          ) : null}
        </>
      )}
      {track.error ? (
        <div role="alert" style={{ fontSize: "var(--fs-sm)", color: "var(--error)" }}>
          Animasyon yüklenemedi: {track.error}
        </div>
      ) : null}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center" }}>
        <button
          type="button"
          style={{ ...smallBtn, opacity: canPlay ? 1 : 0.45 }}
          disabled={!canPlay}
          onClick={() => track.setPlaying(!track.playing)}
          aria-label={track.playing ? "Animasyonu duraklat" : "Animasyonu oynat"}
          title={track.playing ? "Duraklat" : "Oynat"}
        >
          {track.playing ? <Pause size={12} /> : <Play size={12} />}
          {track.playing ? "Duraklat" : "Oynat"}
        </button>
        <button
          type="button"
          style={{ ...smallBtn, opacity: canPlay ? 1 : 0.45 }}
          disabled={!canPlay}
          onClick={() => track.step(-1)}
          aria-label="Önceki kare"
          title="Önceki kare (−1)"
        >
          <SkipBack size={12} />
        </button>
        <button
          type="button"
          style={{ ...smallBtn, opacity: canPlay ? 1 : 0.45 }}
          disabled={!canPlay}
          onClick={() => track.step(1)}
          aria-label="Sonraki kare"
          title="Sonraki kare (+1)"
        >
          <SkipForward size={12} />
        </button>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
          <input type="checkbox" checked={track.loop} onChange={(e) => track.setLoop(e.target.checked)} />
          Döngü
        </label>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
          Hız
          <select
            value={String(track.speed)}
            onChange={(e) => track.setSpeed(Number(e.target.value))}
            style={{
              height: 22,
              fontSize: "var(--fs-sm)",
              background: "var(--surface)",
              color: "var(--text)",
              border: "1px solid var(--border)",
              borderRadius: 3,
            }}
            aria-label="Oynatma hızı"
          >
            <option value="0.25">0.25×</option>
            <option value="0.5">0.5×</option>
            <option value="1">1×</option>
            <option value="2">2×</option>
          </select>
        </label>
      </div>
      {range && range.hasKeys ? (
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <input
            type="range"
            min={range.minFrame}
            max={range.maxFrame}
            step={1}
            value={Math.round(track.frame)}
            onChange={(e) => {
              track.setPlaying(false);
              track.setFrame(Number(e.target.value));
            }}
            style={{ flex: 1, minWidth: 80 }}
            aria-label={`${title} kare konumu (sabit poz)`}
          />
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", whiteSpace: "nowrap" }}>
            kare {track.frame.toFixed(1)} / {range.minFrame}–{range.maxFrame}
          </span>
        </div>
      ) : null}
    </div>
  );
}

// --- main component --------------------------------------------------------

export default function CharacterPreview(props: CharacterPreviewProps) {
  const { record, inventoryIds, itemsById, compact = false, refreshSignal = 0 } = props;
  const skinsProp = props.skins ?? null;
  const { workspace } = useStudio();

  // --- resource scan -------------------------------------------------------
  const [scan, setScan] = useState<{
    status: "idle" | "loading" | "ready" | "error";
    index?: CharacterPreviewIndex;
    error?: string;
  }>({ status: "idle" });
  const scanRunRef = useRef(0);
  const runScan = useCallback(
    (refresh: boolean) => {
      if (!inTauri || !workspace) {
        setScan({ status: "idle" });
        return;
      }
      const run = ++scanRunRef.current;
      setScan((s) => ({ status: "loading", index: s.index }));
      scanCharacterResources(workspace, refresh)
        .then((index) => {
          if (run !== scanRunRef.current) return;
          setScan({ status: "ready", index });
        })
        .catch((e: unknown) => {
          if (run !== scanRunRef.current) return;
          setScan((s) => ({ status: "error", index: s.index, error: errorText(e) }));
        });
    },
    [workspace],
  );
  useEffect(() => {
    runScan(false);
  }, [runScan]);
  const seenRefreshRef = useRef(refreshSignal);
  useEffect(() => {
    if (refreshSignal === seenRefreshRef.current) return;
    seenRefreshRef.current = refreshSignal;
    runScan(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshSignal, runScan]);

  const index = scan.index ?? null;
  const indexLoading = scan.status === "loading" && !index;
  const indexReady = !!index;

  const meshLower = useMemo(() => {
    const m = new Map<string, string>();
    if (index) {
      for (const [name, path] of Object.entries(index.meshes)) {
        const lower = name.toLowerCase();
        if (!m.has(lower)) m.set(lower, path);
      }
    }
    return m;
  }, [index]);
  const skelLower = useMemo(() => {
    const m = new Map<string, string>();
    if (index) {
      for (const [name, path] of Object.entries(index.skeletons)) {
        const lower = name.toLowerCase();
        if (!m.has(lower)) m.set(lower, path);
      }
    }
    return m;
  }, [index]);
  const meshPath = useCallback(
    (name: string): string | null => {
      if (!index) return null;
      return index.meshes[name] ?? meshLower.get(name.toLowerCase()) ?? null;
    },
    [index, meshLower],
  );
  const skelPath = useCallback(
    (name: string): string | null => {
      if (!index) return null;
      return index.skeletons[name] ?? skelLower.get(name.toLowerCase()) ?? null;
    },
    [index, skelLower],
  );
  const availableMeshes = useMemo(
    () => (index ? new Set(Object.keys(index.meshes)) : null),
    [index],
  );

  // --- skins (optional internal load) --------------------------------------
  const [autoSkins, setAutoSkins] = useState<TableRecord[]>([]);
  const [skinsLoading, setSkinsLoading] = useState(false);
  const [skinsError, setSkinsError] = useState<string | null>(null);
  const [dataNonce, setDataNonce] = useState(0);
  useEffect(() => {
    if (skinsProp !== null) {
      setSkinsLoading(false);
      setSkinsError(null);
      return;
    }
    if (!inTauri || !workspace) {
      setAutoSkins([]);
      setSkinsLoading(false);
      return;
    }
    let cancelled = false;
    setSkinsLoading(true);
    setSkinsError(null);
    fetchCharacterTables(workspace, dataNonce > 0)
      .then((tables) => {
        if (cancelled) return;
        setAutoSkins(tables.skins);
        setSkinsLoading(false);
        if (tables.skins.length === 0) {
          setSkinsError("Proje veya Native atlasında 'skins' kaydı bulunamadı.");
        }
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setSkinsLoading(false);
        setSkinsError(`Cilt kayıtları yüklenemedi: ${errorText(e)}`);
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, skinsProp, dataNonce]);
  const skins = skinsProp ?? autoSkins;

  // --- plan state ----------------------------------------------------------
  const [overrides, setOverrides] = useState<Record<string, number | null | undefined>>({});
  const [disabled, setDisabled] = useState<Set<number>>(() => new Set());
  const [hairIndex, setHairIndex] = useState(0);
  const [beardIndex, setBeardIndex] = useState<number | null>(null);
  const [showBaseParts, setShowBaseParts] = useState(false);
  const [wireframe, setWireframe] = useState(false);
  const [showSkeleton, setShowSkeleton] = useState(false);
  const [flipUvV, setFlipUvV] = useState(false);
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [invPage, setInvPage] = useState(0);
  const [focusSignal, setFocusSignal] = useState(0);
  const invSig = inventoryIds.join("|");
  useEffect(() => {
    setOverrides({});
    setDisabled(new Set());
    setHairIndex(0);
    setBeardIndex(null);
    setOpenMenu(null);
    setInvPage(0);
    setShowBaseParts(false);
  }, [record?.id, invSig, workspace]);

  const plan = useMemo<CharacterPlan>(
    () =>
      buildCharacterPlan({
        record,
        inventoryIds,
        itemsById,
        skins,
        availableMeshes,
        disabledIndices: disabled,
        overrides,
        hairIndex,
        beardIndex,
        showBaseParts,
      }),
    [record, inventoryIds, itemsById, skins, availableMeshes, disabled, overrides, hairIndex, beardIndex, showBaseParts],
  );
  const activeSkinParts = useMemo(() => {
    if (!plan.skinId) return null;
    const rec = skins.find((s) => s.id === plan.skinId);
    return rec ? readSkinParts(rec) : null;
  }, [skins, plan.skinId]);

  // --- skeletons -----------------------------------------------------------
  const horseNeeded = useMemo(
    () => plan.requests.some((r) => r.binding.skeleton === "horse"),
    [plan.requests],
  );
  const [humanSkeleton, setHumanSkeleton] = useState<BrfSkeletonOut | null>(null);
  const [horseSkeleton, setHorseSkeleton] = useState<BrfSkeletonOut | null>(null);
  const [humanLoadError, setHumanLoadError] = useState<string | null>(null);
  const [horseLoadError, setHorseLoadError] = useState<string | null>(null);
  const [humanLoading, setHumanLoading] = useState(false);
  const [horseLoading, setHorseLoading] = useState(false);
  const scannedCount = index?.scannedFiles ?? 0;

  useEffect(() => {
    let cancelled = false;
    setHumanLoadError(null);
    if (!index || indexLoading) return;
    if (!plan.skeletonName) {
      setHumanSkeleton(null);
      return;
    }
    const path = skelPath(plan.skeletonName);
    if (!path) {
      setHumanSkeleton(null);
      setHumanLoadError(
        `İskelet '${plan.skeletonName}' taranan ${scannedCount} BRF dosyasında bulunamadı (çalışma alanı + oyun CommonRes).`,
      );
      return;
    }
    setHumanLoading(true);
    loadSkeletonCached(path, plan.skeletonName)
      .then((skel) => {
        if (cancelled) return;
        setHumanSkeleton(skel);
        setHumanLoadError(null);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setHumanSkeleton(null);
        setHumanLoadError(`İskelet '${plan.skeletonName}' yüklenemedi: ${errorText(e)}`);
      })
      .finally(() => {
        if (!cancelled) setHumanLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [index, indexLoading, plan.skeletonName, skelPath, scannedCount]);

  useEffect(() => {
    let cancelled = false;
    setHorseLoadError(null);
    if (!index || indexLoading) return;
    if (!horseNeeded) {
      setHorseSkeleton(null);
      setHorseLoading(false);
      return;
    }
    const humanName = (plan.skeletonName ?? "").toLowerCase();
    const candidates = Object.keys(index.skeletons)
      .filter((n) => n.toLowerCase() !== humanName)
      .sort((a, b) => {
        const score = (n: string) => (/horse|mount|at_/i.test(n) ? 0 : 1);
        return score(a) - score(b) || a.localeCompare(b);
      });
    if (candidates.length === 0) {
      setHorseSkeleton(null);
      setHorseLoadError(
        `At meshi için iskelet bulunamadı: taranan ${scannedCount} BRF'de insan iskeleti dışında iskelet yok.`,
      );
      return;
    }
    setHorseLoading(true);
    void (async () => {
      let lastError = "";
      for (const name of candidates) {
        const path = skelPath(name);
        if (!path) continue;
        try {
          const skel = await loadSkeletonCached(path, name);
          if (cancelled) return;
          setHorseSkeleton(skel);
          setHorseLoadError(null);
          setHorseLoading(false);
          return;
        } catch (e: unknown) {
          lastError = `${name}: ${errorText(e)}`;
        }
      }
      if (cancelled) return;
      setHorseSkeleton(null);
      setHorseLoading(false);
      setHorseLoadError(`At iskeleti yüklenemedi: ${lastError || "uygun iskelet yok"}`);
    })();
    return () => {
      cancelled = true;
    };
  }, [index, indexLoading, horseNeeded, plan.skeletonName, skelPath, scannedCount]);

  // --- mesh loading (deduped, bounded caches in characterData) -------------
  const [meshState, setMeshState] = useState<Record<string, MeshCacheEntry>>({});
  const meshStateRef = useRef(meshState);
  meshStateRef.current = meshState;
  const inflightRef = useRef<Set<string>>(new Set());
  const needed = useMemo(() => {
    const out = new Map<string, { key: string; path: string; meshName: string }>();
    if (!index) return [];
    for (const req of plan.requests) {
      const path = meshPath(req.meshName);
      if (!path) continue;
      const key = `${path}::${req.meshName}`;
      if (!out.has(key)) out.set(key, { key, path, meshName: req.meshName });
    }
    return Array.from(out.values());
  }, [plan.requests, index, meshPath]);
  const neededSig = needed.map((n) => n.key).join("|");
  const neededRef = useRef(needed);
  neededRef.current = needed;
  // Switching workspace never mixes skeletons or loaded meshes from another project.
  useEffect(() => {
    inflightRef.current.clear();
    setMeshState({});
    setHumanSkeleton(null);
    setHorseSkeleton(null);
    setHumanLoadError(null);
    setHorseLoadError(null);
    setHumanLoading(false);
    setHorseLoading(false);
  }, [workspace]);
  useEffect(() => {
    if (!neededSig) return;
    for (const n of neededRef.current) {
      if (meshStateRef.current[n.key]) continue;
      if (inflightRef.current.has(n.key)) continue;
      inflightRef.current.add(n.key);
      setMeshState((prev) => (prev[n.key] ? prev : { ...prev, [n.key]: { status: "loading" } }));
      loadMeshViewCached(n.path, n.meshName)
        .then((view) => {
          inflightRef.current.delete(n.key);
          setMeshState((prev) => ({ ...prev, [n.key]: { status: "ready", view } }));
        })
        .catch((e: unknown) => {
          inflightRef.current.delete(n.key);
          setMeshState((prev) => ({ ...prev, [n.key]: { status: "error", error: errorText(e) } }));
        });
    }
  }, [neededSig]);

  // --- textures (DDS -> PNG via existing S24 cache) ------------------------
  const [texTick, setTexTick] = useState(0);
  const texturePathsKey = useMemo(() => {
    const set = new Set<string>();
    for (const n of needed) {
      const st = meshState[n.key];
      if (st?.status !== "ready" || !st.view) continue;
      const m = st.view.material;
      const paths = [m ? m.diffuseAPath : st.view.texturePath, m?.bumpPath, m?.specularPath];
      for (const p of paths) if (p) set.add(p);
    }
    return [...set].sort().join("|");
  }, [needed, meshState]);
  useEffect(() => {
    if (!texturePathsKey) return;
    for (const p of texturePathsKey.split("|")) {
      if (p && !getTextureCache(p)) ensureTextureLoaded(p, () => setTexTick((t) => t + 1));
    }
  }, [texturePathsKey]);

  // --- prepare skinned/baked entries ---------------------------------------
  const prepared = useMemo<PreparedResult>(() => {
    const warnings: string[] = [];
    let pending = 0;
    const entries: ViewportMeshEntry[] = [];
    if (!indexReady || !index) {
      return { entries, warnings, pending: 0 };
    }
    if (!humanSkeleton) {
      // Skeleton error / loading is reported separately; count as pending only
      // while the skeleton request is still in flight.
      return { entries, warnings, pending: humanLoading ? 1 : 0 };
    }
    const humanRest = computeSkeletonRest(humanSkeleton);
    const horseRest = horseSkeleton ? computeSkeletonRest(horseSkeleton) : null;
    const humanOffset = humanSkeleton.bones.length;

    for (const req of plan.requests) {
      const path = meshPath(req.meshName);
      if (!path) {
        warnings.push(`${req.label}: '${req.meshName}' mesh'i taranan BRF'lerde bulunamadı.`);
        continue;
      }
      const lookupKey = `${path}::${req.meshName}`;
      const st = meshState[lookupKey];
      if (!st || st.status === "loading") {
        pending += 1;
        continue;
      }
      if (st.status === "error" || !st.view) {
        warnings.push(`${req.label} (${req.meshName}): yüklenemedi — ${st.error ?? "bilinmeyen hata"}`);
        continue;
      }
      const view = st.view;
      const skelKind = req.binding.skeleton;
      const targetSkel = skelKind === "horse" ? horseSkeleton : humanSkeleton;
      const targetRest: SkeletonRest | null =
        skelKind === "horse" ? (horseSkeleton ? (horseRest ?? computeSkeletonRest(horseSkeleton)) : null) : humanRest;
      if (!targetSkel || !targetRest) {
        if (skelKind === "horse" && horseLoading && !horseSkeleton) {
          pending += 1;
          continue;
        }
        warnings.push(
          skelKind === "horse"
            ? `${req.label}: at iskeleti hazır değil; '${req.meshName}' çizilemedi.`
            : `${req.label}: iskelet hazır değil; '${req.meshName}' çizilemedi.`,
        );
        continue;
      }
      const boneGlobalOffset = skelKind === "horse" ? humanOffset : 0;
      let geometry: MeshGeometryData;
      try {
        geometry = decodeBaseGeometry(view);
      } catch (e: unknown) {
        warnings.push(`${req.label} (${req.meshName}): mesh verisi çözülemedi — ${errorText(e)}`);
        continue;
      }
      const groups = view.skinGroups ?? [];
      let skin: SkinData | null = null;
      let positions = geometry.positions;
      let normals = geometry.normals;
      let hasNormals = geometry.hasNormals;
      let usedSkinGroups = false;
      if (groups.length > 0) {
        const built = buildSkinData(view);
        if (built.totalInfluences > 0) {
          const maxBone = maxSkinBoneIndex(built);
          if (maxBone >= targetSkel.bones.length) {
            warnings.push(
              `${req.label} (${req.meshName}): deri kemiği #${maxBone} '${targetSkel.name}' iskeletinde yok (${targetSkel.bones.length} kemik); taşan etkiler yok sayılır.`,
            );
          }
          skin = offsetSkinData(built, boneGlobalOffset);
          usedSkinGroups = true;
        } else {
          warnings.push(`${req.label} (${req.meshName}): deri grupları boş; kök kemiğe sabit bağlandı.`);
        }
      }
      if (!usedSkinGroups && skin === null) {
        const binding = req.binding;
        if (binding.kind === "local" || binding.kind === "skinned-or-local" || binding.kind === "mirror") {
          const role = binding.bone;
          let geomForBake = geometry;
          if (binding.kind === "mirror") {
            const mirrored = mirrorGeometryX(geometry);
            geomForBake = { ...geometry, positions: mirrored.positions, normals: mirrored.normals };
          }
          const res = resolveBoneIndex(targetSkel, role);
          if (!res) {
            warnings.push(
              `${req.label} (${req.meshName}): '${role}' kemiği '${targetSkel.name}' iskeletinde bulunamadı; mesh atlandı.`,
            );
            continue;
          }
          if (res.fallbackFrom) {
            warnings.push(
              `${req.label}: '${res.fallbackFrom}' kemiği '${targetSkel.name}' iskeletinde yok; '${res.matchedName}' kemiğine bağlandı.`,
            );
          }
          const baked = bakeRigidGeometry(geomForBake, targetRest.world[res.index]);
          positions = baked.positions;
          normals = baked.normals;
          hasNormals = true;
          skin = rigidSkinData(geometry.vertexCount, res.index + boneGlobalOffset);
        } else {
          // skinned-or-static without usable skin groups: keep it moving
          // with the root so the mesh stays on the character.
          const rootRes = resolveBoneIndex(targetSkel, "root");
          if (!rootRes) {
            warnings.push(`${req.label} (${req.meshName}): kök kemik bulunamadı; mesh atlandı.`);
            continue;
          }
          warnings.push(
            `${req.label} (${req.meshName}): kemik grubu yok; kök kemiğe sabit bağlandı.`,
          );
          skin = rigidSkinData(geometry.vertexCount, rootRes.index + boneGlobalOffset);
        }
      }
      if (!skin) continue;
      if (skelKind === "horse") {
        const moved = translateGeometry(positions, normals, HORSE_VIEWPORT_OFFSET);
        positions = moved.positions;
        normals = moved.normals;
      }
      const finalGeometry: MeshGeometryData = { ...geometry, positions, normals, hasNormals };
      const mat = view.material;
      const textures: SceneTextureStates = {
        diffuseA: slotStateFromCache(
          mat ? mat.diffuseAPath : view.texturePath,
          mat ? mat.diffuseA : view.textureName,
        ),
        bump: slotStateFromCache(mat?.bumpPath ?? null, mat?.bump ?? null),
        specular: slotStateFromCache(mat?.specularPath ?? null, mat?.specular ?? null),
      };
      const sceneView: BrfMeshViewOut =
        groups.length > 0
          ? view
          : { ...view, skinGroups: [{ boneId: 0, vertexIndices: "", weights: "" }] };
      const entryKey = `${req.key}|${req.meshName}|${path}`;
      entries.push({
        key: entryKey,
        label: `${req.label}: ${req.meshName}`,
        view: sceneView,
        geometry: finalGeometry,
        skin,
        textures,
      });
    }
    return { entries, warnings, pending };
  }, [
    indexReady,
    index,
    plan.requests,
    humanSkeleton,
    horseSkeleton,
    humanLoading,
    meshPath,
    meshState,
    texTick,
    horseLoading,
  ]);

  // --- animation tracks ----------------------------------------------------
  // Container animations (e.g. the Native `anim_human` resource referenced by
  // frame ranges from module_animations.py) span tens of thousands of frames
  // and are not single playable clips; keep them out of the picker instead of
  // playing a meaningless 0..100000 range.
  const containerAnims = useMemo(() => {
    if (!index) return [];
    return index.animations.filter(
      (a) => a.minFrame !== null && a.maxFrame !== null && a.maxFrame - a.minFrame > 5000,
    );
  }, [index]);
  const selectableAnims = useMemo(() => {
    if (!index) return [];
    return index.animations.filter(
      (a) => !(a.minFrame !== null && a.maxFrame !== null && a.maxFrame - a.minFrame > 5000),
    );
  }, [index]);
  const humanAnims = useMemo(() => {
    if (!humanSkeleton) return [];
    const n = humanSkeleton.bones.length;
    return selectableAnims.filter((a) => a.boneTracks === n);
  }, [selectableAnims, humanSkeleton]);
  const horseAnims = useMemo(() => {
    if (!horseSkeleton) return [];
    const n = horseSkeleton.bones.length;
    return selectableAnims.filter((a) => a.boneTracks === n);
  }, [selectableAnims, horseSkeleton]);
  const defaultHumanKey = useMemo(() => {
    const withSpan = humanAnims.filter((a) => (a.maxFrame ?? 0) > (a.minFrame ?? 0));
    const stand = withSpan.find((a) => a.name.toLowerCase().startsWith("stand")) ?? null;
    return stand ? animationKeyOf(stand) : null;
  }, [humanAnims]);
  const humanTrack = useAnimationTrack(humanAnims, defaultHumanKey);
  const horseTrack = useAnimationTrack(horseAnims, null);

  const humanAnimData =
    humanTrack.selectedInfo && humanTrack.data && humanTrack.data.name === humanTrack.selectedInfo.name
      ? humanTrack.data
      : null;
  const horseAnimData =
    horseTrack.selectedInfo && horseTrack.data && horseTrack.data.name === horseTrack.selectedInfo.name
      ? horseTrack.data
      : null;

  const humanPose = useMemo(() => {
    if (!humanSkeleton) return null;
    return computeCharacterPose(humanSkeleton, humanAnimData, humanTrack.frame);
  }, [humanSkeleton, humanAnimData, humanTrack.frame]);
  const horsePose = useMemo(() => {
    if (!horseSkeleton || !horseNeeded) return null;
    return computeCharacterPose(horseSkeleton, horseAnimData, horseTrack.frame);
  }, [horseSkeleton, horseNeeded, horseAnimData, horseTrack.frame]);
  const scenePose = useMemo(
    () => (humanPose ? composePoses(humanPose, horsePose) : null),
    [humanPose, horsePose],
  );
  const sceneSkeleton = useMemo(
    () => (humanSkeleton ? composeSkeletons(humanSkeleton, horseNeeded ? horseSkeleton : null) : null),
    [humanSkeleton, horseNeeded, horseSkeleton],
  );

  const sceneOptions = useMemo<SceneOptions>(
    () => ({
      wireframe,
      showNormals: false,
      showSkeleton,
      showBodies: false,
      showGrid: true,
      flipUvV,
      paintMode: "texture",
      colorOrder: "rgba",
      morphFrame: 0,
    }),
    [wireframe, showSkeleton, flipUvV],
  );

  const viewportEntries = prepared.pending > 0 ? [] : prepared.entries;

  // --- error / warning text ------------------------------------------------
  const blockingErrors = useMemo(() => {
    const out: string[] = [];
    if (!skinsLoading) {
      for (const e of plan.errors) out.push(e);
      if (skinsError) out.push(skinsError);
    }
    if (humanLoadError) out.push(humanLoadError);
    if (horseLoadError) out.push(horseLoadError);
    if (scan.status === "error" && scan.error) out.push(`Kaynak taraması başarısız: ${scan.error}`);
    return joinWarnings(out);
  }, [skinsLoading, plan.errors, skinsError, humanLoadError, horseLoadError, scan.status, scan.error]);
  const allWarnings = useMemo(
    () => joinWarnings(index?.warnings, plan.warnings, prepared.warnings),
    [index?.warnings, plan.warnings, prepared.warnings],
  );

  // --- UI actions ----------------------------------------------------------
  const refreshSources = () => {
    runScan(true);
    if (skinsProp === null) setDataNonce((n) => n + 1);
  };
  const setSlotOverride = (slot: EquipSlotId, index: number | null) => {
    setOverrides((prev) => ({ ...prev, [slot]: index }));
    setOpenMenu(null);
  };
  const resetSlotOverride = (slot: EquipSlotId) => {
    setOverrides((prev) => {
      const next = { ...prev };
      delete next[slot];
      return next;
    });
  };
  const toggleDisabled = (idx: number) => {
    setDisabled((prev) => {
      const next = new Set(prev);
      if (next.has(idx)) next.delete(idx);
      else next.add(idx);
      return next;
    });
  };

  if (!inTauri) {
    return (
      <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Karakter önizlemesi masaüstü uygulamasında çalışır.
      </div>
    );
  }
  if (!workspace) {
    return (
      <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Karakter önizlemesi için önce bir çalışma alanı açın.
      </div>
    );
  }

  const viewportHeight = compact ? 260 : 420;
  const invSlice = pageSlice(inventoryIds, invPage, MENU_PAGE_SIZE);
  const anyMenuOpen = openMenu !== null;
  const viewportNote =
    prepared.pending > 0 || humanLoading || horseLoading
      ? "Modeller yükleniyor…"
      : indexLoading
        ? "Kaynaklar taranıyor…"
        : null;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 8,
        padding: compact ? 0 : "8px 12px 12px",
        minHeight: 0,
        minWidth: 0,
        fontSize: "var(--fs-md)",
      }}
    >
      {/* Header / scan status */}
      <div className={props.viewportOnly ? "uw-dev" : undefined} style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 6 }}>
        <span style={{ fontWeight: 700, color: "var(--text-strong)", fontSize: "var(--fs-md)" }}>
          {record ? `${itemNameOf(record)}` : "Birlik seçilmedi"}
        </span>
        {record ? <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{record.id}</span> : null}
        {plan.skinId ? (
          <span className="uw-badge" title="skins kaydı">
            cilt: {plan.skinId}
          </span>
        ) : null}
        {plan.skeletonName ? (
          <span className="uw-badge mono" title="skins.skeleton_name">
            {plan.skeletonName}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          style={smallBtn}
          onClick={refreshSources}
          title="Çalışma alanı ve oyun BRF kaynaklarını yeniden tara"
        >
          <RefreshCw size={12} /> Kaynakları Yenile
        </button>
      </div>
      <div className={props.viewportOnly ? "uw-dev" : undefined} style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.45 }}>
        {indexLoading
          ? "BRF kaynakları taranıyor…"
          : index
            ? `Kaynaklar: ${index.scannedFiles} BRF (${index.sources
                .map((s) => `${s.kind === "workspace" ? "çalışma alanı" : s.kind === "native" ? "Native Resource" : "CommonRes"}: ${s.files}`)
                .join(", ")}) · ${Object.keys(index.meshes).length} mesh · ${Object.keys(index.skeletons).length} iskelet · ${index.animations.length} animasyon · ${index.durationMs} ms${
                index.gameRoot ? ` · oyun: ${index.gameRoot}` : " · oyun klasörü bulunamadı"
              }`
            : "Kaynak taraması bekleniyor."}
      </div>

      {/* Blocking errors */}
      {blockingErrors.length > 0 ? (
        <div
          role="alert"
          className={props.viewportOnly ? "uw-dev" : undefined}
          style={{
            border: "1px solid var(--error)",
            borderRadius: 4,
            padding: "6px 8px",
            color: "var(--error)",
            fontSize: "var(--fs-sm)",
            lineHeight: 1.45,
            display: "flex",
            flexDirection: "column",
            gap: 3,
          }}
        >
          {blockingErrors.map((e) => (
            <div key={e} style={{ display: "flex", gap: 6 }}>
              <AlertTriangle size={13} style={{ flexShrink: 0, marginTop: 1 }} />
              <span>{e}</span>
            </div>
          ))}
        </div>
      ) : null}

      {/* 3D viewport */}
      <div
        style={{
          position: "relative",
          height: viewportHeight,
          minHeight: viewportHeight,
          border: "1px solid var(--border)",
          borderRadius: 4,
          overflow: "hidden",
          background: "var(--bg)",
        }}
      >
        <Viewport3D
          entries={viewportEntries}
          options={sceneOptions}
          skeleton={sceneSkeleton}
          pose={scenePose}
          bodies={null}
          focusSignal={focusSignal}
          onSettled={
            props.onPortrait
              ? (snap) => {
                  const url = snap();
                  if (url) props.onPortrait?.(url);
                }
              : undefined
          }
        />
        {viewportNote ? (
          <div
            style={{
              position: "absolute",
              left: 10,
              bottom: 10,
              fontSize: "var(--fs-sm)",
              padding: "3px 8px",
              borderRadius: 3,
              border: "1px solid var(--border-strong)",
              background: "var(--surface)",
              color: "var(--text)",
              pointerEvents: "none",
            }}
          >
            {viewportNote}
          </div>
        ) : null}
        {!viewportNote && viewportEntries.length === 0 && blockingErrors.length === 0 ? (
          <div
            style={{
              position: "absolute",
              left: "50%",
              top: "50%",
              transform: "translate(-50%, -50%)",
              maxWidth: "80%",
              textAlign: "center",
              fontSize: "var(--fs-md)",
              lineHeight: 1.5,
              padding: "6px 10px",
              borderRadius: 3,
              background: "var(--surface)",
              border: "1px solid var(--border)",
              color: "var(--muted)",
              pointerEvents: "none",
            }}
          >
            {!record
              ? "Önizleme için soldan bir birlik seçin."
              : "Gösterilecek mesh yok. Envanterde eşya yoksa veya skins kaydı eksikse aşağıdaki uyarılara bakın."}
          </div>
        ) : null}
        {viewportEntries.length > 0 ? (
          <div
            style={{
              position: "absolute",
              right: 8,
              top: 8,
              display: "flex",
              gap: 4,
            }}
          >
            <button
              type="button"
              style={{ ...smallBtn, height: 22, background: "var(--surface)" }}
              onClick={() => setFocusSignal((n) => n + 1)}
              title="Kamerayı tüm görünen mesh'lere odakla"
            >
              <Target size={12} /> Odakla
            </button>
          </div>
        ) : null}
      </div>

      {props.viewportOnly ? null : (<>
      {/* Warnings + hidden layers */}
      {allWarnings.length > 0 || plan.hiddenLayers.length > 0 ? (
        <div
          style={{
            border: "1px solid var(--border)",
            borderRadius: 4,
            padding: "6px 8px",
            fontSize: "var(--fs-sm)",
            lineHeight: 1.45,
            display: "flex",
            flexDirection: "column",
            gap: 3,
            maxHeight: 150,
            overflow: "auto",
          }}
        >
          {allWarnings.length > 0 ? (
            <div style={{ color: "var(--warning, #d9a441)" }}>
              {allWarnings.map((w) => (
                <div key={w}>• {w}</div>
              ))}
            </div>
          ) : null}
          {plan.hiddenLayers.length > 0 ? (
            <div style={{ color: "var(--muted)" }}>
              {plan.hiddenLayers.map((h) => (
                <div key={h}>ℹ {h}</div>
              ))}
            </div>
          ) : null}
        </div>
      ) : null}

      {/* Equipment slots */}
      <div>
        <div style={sectionTitle}>Ekipman yuvaları — envanterden otomatik seçim (değiştirmek için tıklayın)</div>
        <div
          style={{
            display: "grid",
            gridTemplateColumns: compact ? "repeat(auto-fit, minmax(150px, 1fr))" : "repeat(auto-fit, minmax(190px, 1fr))",
            gap: 6,
          }}
        >
          {plan.slots.map((slot) => {
            const menuId = `slot:${slot.slot}`;
            const open = openMenu === menuId;
            const auto = slot.autoIndex !== null ? itemsById.get(inventoryIds[slot.autoIndex] ?? "") : undefined;
            return (
              <div key={slot.slot} style={cardStyle}>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", textTransform: "uppercase", letterSpacing: "0.03em" }}>
                  {slot.label}
                </div>
                <div
                  className="mono"
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: slot.selectedItemId ? "var(--text-strong)" : "var(--faint)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                  title={slot.selectedItemId ?? ""}
                >
                  {slot.selectedItemId ? slot.selectedName || slot.selectedItemId : "Boş"}
                </div>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", minHeight: 14 }}>
                  {slot.selectedItemId
                    ? `${slot.selectedTypeLabel} · ${slot.selectedItemId}${slot.selectedIndex !== null ? ` (#${slot.selectedIndex + 1})` : ""}`
                    : "—"}
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center", marginTop: 2 }}>
                  <button
                    type="button"
                    style={{ ...smallBtn, height: 21, fontSize: "var(--fs-xs)", opacity: slot.candidates.length === 0 ? 0.45 : 1 }}
                    disabled={slot.candidates.length === 0}
                    aria-expanded={open}
                    onClick={() => setOpenMenu(open ? null : menuId)}
                  >
                    Değiştir
                  </button>
                  {slot.overridden ? (
                    <button
                      type="button"
                      style={{ ...linkBtn, height: 21, fontSize: "var(--fs-xs)" }}
                      onClick={() => {
                        resetSlotOverride(slot.slot);
                        setOpenMenu(null);
                      }}
                      title={auto ? `Otomatik seçim: ${itemNameOf(auto)}` : "Otomatik seçime dön"}
                    >
                      <RotateCcw size={10} /> Otomatik
                    </button>
                  ) : null}
                </div>
                {open ? (
                  <div style={{ marginTop: 4, display: "flex", flexDirection: "column", gap: 4 }}>
                    <PagedList
                      items={slot.candidates}
                      getKey={(idx) => String(idx)}
                      selectedKey={slot.selectedIndex !== null ? String(slot.selectedIndex) : null}
                      ariaLabel={`${slot.label} aday eşyaları`}
                      emptyText="Bu yuvaya uygun eşya yok."
                      onSelect={(idx) => setSlotOverride(slot.slot, idx)}
                      render={(idx) => {
                        const id = inventoryIds[idx] ?? "";
                        const item = itemsById.get(id);
                        const type = item ? itemTypeLabel(itemTypeOfRecord(item)) : "eşya kaydı yok";
                        return (
                          <>
                            <span className="mono" style={{ color: "var(--text-strong)" }}>
                              #{idx + 1} {item ? itemNameOf(item) : id}
                            </span>
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                              {id} · {type}
                            </span>
                          </>
                        );
                      }}
                    />
                    <button
                      type="button"
                      style={{ ...linkBtn, alignSelf: "flex-start" }}
                      onClick={() => setSlotOverride(slot.slot, null)}
                    >
                      Bu yuvayı boş bırak
                    </button>
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>

      {/* Animation + view controls */}
      <div
        style={{
          display: "grid",
          gridTemplateColumns: compact ? "1fr" : "repeat(auto-fit, minmax(280px, 1fr))",
          gap: 10,
          alignItems: "start",
        }}
      >
        <div style={{ ...cardStyle, gap: 6 }}>
          <TrackPanel
            title={
              humanSkeleton
                ? `Animasyon — insan iskeleti (${humanSkeleton.bones.length} kemik)`
                : "Animasyon — insan iskeleti"
            }
            animations={humanAnims}
            track={humanTrack}
            menuId="anim:human"
            openMenu={openMenu}
            setOpenMenu={setOpenMenu}
            emptyText={
              index && index.animations.length > 0 && humanSkeleton
                ? `Bu iskelet için uygun animasyon bulunamadı (${index.animations.length} animasyonun kemik izi sayısı ${humanSkeleton.bones.length} değil).`
                : "Bu iskelet için animasyon bulunamadı; dinlenme pozu (T-pozu) gösterilir."
            }
            restLabel="Dinlenme pozu"
          />
          {containerAnims.length > 0 ? (
            <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.45 }}>
              {containerAnims.length} kapsayıcı animasyon (çok geniş kare aralığı:{" "}
              {containerAnims
                .slice(0, 3)
                .map((a) => a.name)
                .join(", ")}
              {containerAnims.length > 3 ? "…" : ""}) listeden çıkarıldı; tek parça animasyonları seçin.
            </div>
          ) : null}
          {horseNeeded ? (
            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 6 }}>
              <TrackPanel
                title={
                  horseSkeleton
                    ? `Animasyon — at iskeleti (${horseSkeleton.bones.length} kemik)`
                    : "Animasyon — at iskeleti"
                }
                animations={horseAnims}
                track={horseTrack}
                menuId="anim:horse"
                openMenu={openMenu}
                setOpenMenu={setOpenMenu}
                emptyText="At iskeleti için uygun animasyon bulunamadı; at dinlenme pozunda gösterilir."
                restLabel="At dinlenme pozu"
              />
              <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 4 }}>
                At, binicinin yanında ayrı iskeletle gösterilir; eyer/oturuş yerleşimi uygulanmaz.
              </div>
            </div>
          ) : null}
        </div>

        <div style={{ ...cardStyle, gap: 6 }}>
          <div style={sectionTitle}>Görünüm</div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "4px 12px", alignItems: "center", fontSize: "var(--fs-xs)" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input type="checkbox" checked={showBaseParts} onChange={(e) => setShowBaseParts(e.target.checked)} />
              Zırh altındaki ten parçalarını da göster
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input type="checkbox" checked={wireframe} onChange={(e) => setWireframe(e.target.checked)} />
              Tel kafes
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input type="checkbox" checked={showSkeleton} onChange={(e) => setShowSkeleton(e.target.checked)} />
              Kemikleri göster
            </label>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
              <input type="checkbox" checked={flipUvV} onChange={(e) => setFlipUvV(e.target.checked)} />
              UV çevir (deneysel)
            </label>
          </div>
          {activeSkinParts && activeSkinParts.hairMeshes.length > 1 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Saç:</span>
                <button
                  type="button"
                  style={{ ...smallBtn, height: 22, fontSize: "var(--fs-xs)" }}
                  aria-expanded={openMenu === "hair"}
                  onClick={() => setOpenMenu(openMenu === "hair" ? null : "hair")}
                >
                  {activeSkinParts.hairMeshes[Math.min(hairIndex, activeSkinParts.hairMeshes.length - 1)]}
                </button>
              </div>
              {openMenu === "hair" ? (
                <PagedList
                  items={activeSkinParts.hairMeshes.map((name, i) => ({ name, i }))}
                  getKey={(h) => String(h.i)}
                  selectedKey={String(Math.min(hairIndex, activeSkinParts.hairMeshes.length - 1))}
                  ariaLabel="Saç mesh listesi"
                  onSelect={(h) => {
                    setHairIndex(h.i);
                    setOpenMenu(null);
                  }}
                  render={(h) => <span className="mono">{h.name}</span>}
                />
              ) : null}
            </div>
          ) : null}
          {activeSkinParts && activeSkinParts.beardMeshes.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Sakal:</span>
                <button
                  type="button"
                  style={{ ...smallBtn, height: 22, fontSize: "var(--fs-xs)" }}
                  aria-expanded={openMenu === "beard"}
                  onClick={() => setOpenMenu(openMenu === "beard" ? null : "beard")}
                >
                  {beardIndex === null ? "Yok" : activeSkinParts.beardMeshes[beardIndex] ?? "Yok"}
                </button>
              </div>
              {openMenu === "beard" ? (
                <PagedList
                  items={[null, ...activeSkinParts.beardMeshes.map((_, i) => i)] as Array<number | null>}
                  getKey={(b) => (b === null ? "none" : String(b))}
                  selectedKey={beardIndex === null ? "none" : String(beardIndex)}
                  ariaLabel="Sakal mesh listesi"
                  onSelect={(b) => {
                    setBeardIndex(b);
                    setOpenMenu(null);
                  }}
                  render={(b) => (
                    <span className="mono">{b === null ? "Yok (sakal gösterme)" : activeSkinParts.beardMeshes[b]}</span>
                  )}
                />
              ) : null}
            </div>
          ) : null}
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.45 }}>
            Görünüm kipleri ve doku dönüşümü S26 3B görüntüleyicisini kullanır; DDS dokular mevcut S24 dönüştürücüsüyle
            yüklenir. Eksik doku damalı desenle gösterilir.
          </div>
        </div>
      </div>

      {/* Inventory (preview-only toggles) */}
      <div style={{ ...cardStyle, gap: 4 }}>
        <div style={{ ...sectionTitle, display: "flex", alignItems: "center", gap: 6, margin: 0 }}>
          <span>
            Envanter ({inventoryIds.length}/64) — yalnız önizleme seçimi
          </span>
          <span style={{ flex: 1 }} />
          <span style={{ fontWeight: 400, textTransform: "none", letterSpacing: 0, color: "var(--faint)" }}>
            {invSlice.page + 1}/{invSlice.pageCount} sayfa
          </span>
          <button
            type="button"
            style={{ ...smallBtn, height: 20, padding: "0 5px" }}
            disabled={invSlice.page === 0}
            aria-label="Önceki envanter sayfası"
            onClick={() => setInvPage(invSlice.page - 1)}
          >
            <ChevronLeft size={12} />
          </button>
          <button
            type="button"
            style={{ ...smallBtn, height: 20, padding: "0 5px" }}
            disabled={invSlice.page >= invSlice.pageCount - 1}
            aria-label="Sonraki envanter sayfası"
            onClick={() => setInvPage(invSlice.page + 1)}
          >
            <ChevronRight size={12} />
          </button>
        </div>
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
          İşaretleri kaldırınca eşya yalnız bu önizlemede yok sayılır; kayıt dosyasına hiçbir şey yazılmaz.
        </div>
        {inventoryIds.length === 0 ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", padding: "4px 0" }}>Envanter boş.</div>
        ) : (
          <div
            style={{
              display: "grid",
              gridTemplateColumns: compact ? "1fr" : "repeat(auto-fit, minmax(250px, 1fr))",
              gap: "2px 8px",
            }}
          >
            {invSlice.items.map((id, offset) => {
              const idx = invSlice.start + offset;
              const item = itemsById.get(id);
              const type = item ? itemTypeOfRecord(item) : "";
              const on = !disabled.has(idx);
              return (
                <label
                  key={`${id}:${idx}`}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 6,
                    padding: "2px 4px",
                    borderRadius: 3,
                    opacity: on ? 1 : 0.5,
                    cursor: "pointer",
                    minWidth: 0,
                  }}
                  title={item ? `${id} — ${type ? itemTypeLabel(type) : "tür yok"}` : `${id} — eşya kaydı bulunamadı`}
                >
                  <input type="checkbox" checked={on} onChange={() => toggleDisabled(idx)} />
                  <span className="uw-num" style={{ width: 20, textAlign: "right", fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
                    {idx + 1}
                  </span>
                  <span
                    className="mono"
                    style={{
                      fontSize: "var(--fs-sm)",
                      color: item ? "var(--text)" : "var(--error)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      flexShrink: 1,
                    }}
                  >
                    {item ? itemNameOf(item) : id}
                  </span>
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {item ? (type ? itemTypeLabel(type) : "tür yok / giyilemez") : "eşya kaydı yok"}
                  </span>
                </label>
              );
            })}
          </div>
        )}
        {plan.unresolved.length > 0 ? (
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--error)" }}>
            {plan.unresolved.map((u) => (
              <div key={`${u.index}:${u.itemId}`}>{u.message}</div>
            ))}
          </div>
        ) : null}
      </div>

      {anyMenuOpen ? (
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
          Açık menüler en fazla {MENU_PAGE_SIZE} seçenek gösterir; aynı ada tıklayarak kapatabilirsiniz.
        </div>
      ) : null}
      </>)}
    </div>
  );
}


