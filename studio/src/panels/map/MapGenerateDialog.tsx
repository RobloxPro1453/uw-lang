// "Yeni Harita / Prosedürel Üret" wizard (S17): seed/size/bounds and the full
// noise, mountain, erosion, climate, river and biome parameter set; live 2D/3D
// preview (single-flight coalesced, cancellable via map_gen_cancel); a soft
// constraint brush (Okyanus / Sığ / Vadi / Dağ) painted on the 2D preview;
// "Uygula: Taslağı Aç" applies the generated document into the S16 session as
// one undoable dirty draft. Nothing is written to map.txt here: saving uses
// the S16 summary dialog (backup + TOCTOU + atomic write + verify).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent } from "react";
import { Check, Dices, Eraser, Mountain, Play, RotateCcw, Square, Triangle, X } from "lucide-react";
import MapTerrain3D from "./MapTerrain3D";
import {
  mapApi,
  type MapDocSnapshot,
  type MapGenParams,
  type MapGenPreviewOut,
} from "./mapApi";
import {
  b64ToBytes,
  renderTerrainRaster,
  TERRAIN_LIST,
  terrainName,
  type TerrainModel,
} from "./mapDocModel";
import {
  CONSTRAINT_BRUSHES,
  DEFAULT_GEN_PARAMS,
  GEN_EROSION_OPTIONS,
  GEN_NOISE_OPTIONS,
  GEN_SIZES,
  WIND_OPTIONS,
  constraintGridHasPaint,
  decodePreviewModel,
  encodeConstraintGrid,
  genStageLabel,
  newConstraintGrid,
  paintConstraintDab,
  paintConstraintSegment,
  refreshPreviewModel,
  type ConstraintBrushId,
} from "./mapGenModel";

interface Props {
  workspace: string;
  docId: number;
  hasExistingProjectMap: boolean;
  existingBounds: { minX: number; maxX: number; minY: number; maxY: number } | null;
  dark: boolean;
  onClose: () => void;
  onApplied: (snap: MapDocSnapshot, info: { recipeSaved: boolean; recipeWarning: string | null }) => void;
  onLog: (msg: string) => void;
}

type Phase = "idle" | "computing" | "ready" | "error" | "cancelled";
type PreviewMode = "2d" | "3d";

interface ModelState {
  model: TerrainModel;
  tick: number;
}

function fmtNum(v: number, digits = 2): string {
  return Number.isFinite(v) ? v.toFixed(digits) : "—";
}

function initialParams(bounds: Props["existingBounds"]): MapGenParams {
  const base = { ...DEFAULT_GEN_PARAMS };
  if (bounds) {
    base.minX = bounds.minX;
    base.maxX = bounds.maxX;
    base.minY = bounds.minY;
    base.maxY = bounds.maxY;
  }
  return base;
}

function SliderRow({
  label,
  value,
  min,
  max,
  step,
  onChange,
  format,
  title,
  disabled,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
  format?: (v: number) => string;
  title?: string;
  disabled?: boolean;
}) {
  return (
    <label
      title={title ?? label}
      style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)", minWidth: 0 }}
    >
      <span style={{ display: "flex", justifyContent: "space-between", gap: 4 }}>
        <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{label}</span>
        <span className="mono" style={{ color: "var(--text)", fontSize: "var(--fs-xs)" }}>
          {format ? format(value) : String(value)}
        </span>
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number.parseFloat(e.target.value))}
        style={{ width: "100%", minWidth: 0, accentColor: "var(--accent)" }}
      />
    </label>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div
      style={{
        border: "1px solid var(--border)",
        borderRadius: 6,
        padding: "6px 8px 8px",
        display: "flex",
        flexDirection: "column",
        gap: 6,
        background: "color-mix(in srgb, var(--surface) 92%, var(--bg) 8%)",
      }}
    >
      <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.3, color: "var(--text-strong)", textTransform: "uppercase" }}>
        {title}
      </span>
      {children}
    </div>
  );
}

export default function MapGenerateDialog({
  workspace,
  docId,
  hasExistingProjectMap,
  existingBounds,
  dark,
  onClose,
  onApplied,
  onLog,
}: Props) {
  const [params, setParams] = useState<MapGenParams>(() => initialParams(existingBounds));
  const paramsRef = useRef<MapGenParams>(params);
  const [sizeMode, setSizeMode] = useState<string>(() => {
    const sz = initialParams(existingBounds).size;
    return GEN_SIZES.includes(sz) ? String(sz) : "custom";
  });
  const [customSize, setCustomSize] = useState<number>(() => initialParams(existingBounds).size);
  const [sizeError, setSizeError] = useState<string | null>(null);

  const [phase, setPhase] = useState<Phase>("idle");
  const [progress, setProgress] = useState<{ stage: string; value: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<MapGenPreviewOut | null>(null);
  const previewRef = useRef<MapGenPreviewOut | null>(null);
  const [previewModel, setPreviewModel] = useState<ModelState | null>(null);
  const previewModelRef = useRef<TerrainModel | null>(null);
  const previewDocIdRef = useRef(1000);
  const previewTickRef = useRef(0);
  const previewedPayloadRef = useRef<{ params: MapGenParams; constraints: string | null } | null>(null);
  const [previewStale, setPreviewStale] = useState(false);
  const [previewMode, setPreviewMode] = useState<PreviewMode>("2d");
  const [previewWireframe, setPreviewWireframe] = useState(false);
  const [rasterUrl, setRasterUrl] = useState<string | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [imgTick, setImgTick] = useState(0);

  const constraintGridRef = useRef<Float32Array>(newConstraintGrid(params.size));
  const constraintDirtyRef = useRef(false);
  const [constraintDirty, setConstraintDirty] = useState(false);
  const [constraintTick, setConstraintTick] = useState(0);
  const [brushId, setBrushId] = useState<ConstraintBrushId>("ocean");
  const [brushRadiusCells, setBrushRadiusCells] = useState(4);
  const [brushStrength, setBrushStrength] = useState(0.5);
  const paintRef = useRef<{ pointerId: number; lastGx: number; lastGy: number } | null>(null);
  const [hover, setHover] = useState<{ px: number; py: number; gx: number; gy: number } | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [canvasSize, setCanvasSize] = useState<{ w: number; h: number }>({ w: 640, h: 480 });

  const [overwriteConfirmed, setOverwriteConfirmed] = useState(false);
  const [applying, setApplying] = useState(false);
  const [applyError, setApplyError] = useState<string | null>(null);
  const [recipeNotice, setRecipeNotice] = useState<string | null>(null);
  const [loadingRecipe, setLoadingRecipe] = useState(true);

  const reqSeqRef = useRef(0);
  const inFlightRef = useRef<{ id: string } | null>(null);
  const pendingRef = useRef<{ params: MapGenParams; constraints: string | null } | null>(null);
  const cancelledIdsRef = useRef<Set<string>>(new Set());
  const autoTimerRef = useRef<number | null>(null);
  const aliveRef = useRef(true);

  const constraintLocked = constraintDirty;
  const hasPreview = preview !== null && previewModel !== null;

  const runRequest = useCallback(
    async (p: MapGenParams, constraints: string | null) => {
      if (!workspace) return;
      // Single-flight coalescing: while a request runs only the latest payload
      // is kept and sent when the in-flight one finishes (mapgen4 worker idea).
      if (inFlightRef.current) {
        pendingRef.current = { params: p, constraints };
        return;
      }
      const id = `mapgen-${++reqSeqRef.current}-${Date.now()}`;
      inFlightRef.current = { id };
      setPhase("computing");
      setError(null);
      setProgress({ stage: "noise", value: 0.02 });
      try {
        const out = await mapApi.genPreview(workspace, { params: p, constraints, requestId: id });
        if (!aliveRef.current) return;
        if (cancelledIdsRef.current.has(id)) return;
        previewRef.current = out;
        previewedPayloadRef.current = { params: p, constraints };
        setPreview(out);
        let model = previewModelRef.current;
        if (!model || !refreshPreviewModel(model, out)) {
          // New grid shape: fresh model + new scene id so the 3D geometry rebuilds.
          model = decodePreviewModel(out, previewDocIdRef.current + 1);
          previewDocIdRef.current = model.docId;
          previewModelRef.current = model;
        }
        const tick = ++previewTickRef.current;
        setPreviewModel({ model, tick });
        // If newer parameters were queued while this request ran, keep the
        // Apply button disabled until that follow-up preview lands.
        setPreviewStale(pendingRef.current !== null);
        setPhase("ready");
        setProgress({ stage: "done", value: 1 });
      } catch (e: unknown) {
        if (!aliveRef.current) return;
        if (cancelledIdsRef.current.has(id)) return;
        setError(e instanceof Error ? e.message : String(e));
        setPhase("error");
      } finally {
        cancelledIdsRef.current.delete(id);
        if (inFlightRef.current?.id === id) inFlightRef.current = null;
        const next = pendingRef.current;
        pendingRef.current = null;
        if (next && aliveRef.current) {
          const fn = runRequestRef.current;
          if (fn) fn(next.params, next.constraints);
        }
      }
    },
    [workspace],
  );
  const runRequestRef = useRef<((p: MapGenParams, c: string | null) => void) | null>(null);
  runRequestRef.current = (p, c) => {
    void runRequest(p, c);
  };

  const queuePreview = useCallback(
    (delay: number) => {
      if (autoTimerRef.current !== null) window.clearTimeout(autoTimerRef.current);
      autoTimerRef.current = window.setTimeout(() => {
        autoTimerRef.current = null;
        if (!aliveRef.current) return;
        const p = paramsRef.current;
        const c = constraintDirtyRef.current ? encodeConstraintGrid(constraintGridRef.current) : null;
        const fn = runRequestRef.current;
        if (fn) fn(p, c);
      }, delay);
    },
    [],
  );

  // Reset preview model ref when the dialog mounts.
  useEffect(() => {
    aliveRef.current = true;
    previewModelRef.current = null;
    previewDocIdRef.current = 1000;
    previewTickRef.current = 0;
    // Start from a clean grid for the initial size.
    constraintGridRef.current = newConstraintGrid(paramsRef.current.size);
    return () => {
      aliveRef.current = false;
    };
  }, []);

  // Load last saved recipe (optional) then trigger the first preview.
  useEffect(() => {
    let alive = true;
    setLoadingRecipe(true);
    const boot = async () => {
      try {
        const loaded = await mapApi.genRecipeLoad(workspace);
        if (!alive) return;
        if (loaded && loaded.recipe && loaded.recipe.params) {
          const rp = loaded.recipe;
          const merged: MapGenParams = {
            ...DEFAULT_GEN_PARAMS,
            ...rp.params,
            seed: rp.seed ?? rp.params.seed,
            size: rp.params.size ?? rp.size,
          };
          if (rp.bounds) {
            merged.minX = rp.bounds.minX;
            merged.maxX = rp.bounds.maxX;
            merged.minY = rp.bounds.minY;
            merged.maxY = rp.bounds.maxY;
          }
          paramsRef.current = merged;
          setParams(merged);
          setSizeMode(GEN_SIZES.includes(merged.size) ? String(merged.size) : "custom");
          setCustomSize(merged.size);
          const grid = newConstraintGrid(merged.size);
          if (loaded.constraints) {
            try {
              const bytes = b64ToBytes(loaded.constraints);
              if (bytes.byteLength === merged.size * merged.size * 4) {
                const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
                for (let i = 0; i < grid.length; i++) grid[i] = view.getFloat32(i * 4, true);
                if (constraintGridHasPaint(grid)) {
                  constraintDirtyRef.current = true;
                  setConstraintDirty(true);
                }
              }
            } catch {
              /* ignore malformed optional constraint layer */
            }
          }
          constraintGridRef.current = grid;
          setRecipeNotice("Son tarif yüklendi (.uw-studio/map_recipe.json)");
        }
      } catch {
        /* recipe load is optional: unregistered command or no/corrupt recipe */
      }
      if (!alive) return;
      setLoadingRecipe(false);
      // Initial preview with the current refs (one timer per boot token).
      if (autoTimerRef.current !== null) window.clearTimeout(autoTimerRef.current);
      autoTimerRef.current = window.setTimeout(() => {
        autoTimerRef.current = null;
        if (!aliveRef.current) return;
        const fn = runRequestRef.current;
        if (fn) fn(paramsRef.current, constraintDirtyRef.current ? encodeConstraintGrid(constraintGridRef.current) : null);
      }, 30);
    };
    void boot();
    return () => {
      alive = false;
    };
  }, [workspace]);

  // Listen for backend progress events for the in-flight request.
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let alive = true;
    void import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{ requestId?: string | null; stage: string; progress: number }>("map_gen_progress", (ev) => {
          const cur = inFlightRef.current;
          if (!cur) return;
          if ((ev.payload.requestId ?? null) !== cur.id) return;
          setProgress({ stage: ev.payload.stage, value: ev.payload.progress });
        }),
      )
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => {
        /* progress events unavailable: indeterminate state still shows */
      });
    return () => {
      alive = false;
      if (unlisten) unlisten();
    };
  }, []);

  // Cancel in-flight work and timers on unmount.
  useEffect(
    () => () => {
      if (autoTimerRef.current !== null) window.clearTimeout(autoTimerRef.current);
      const cur = inFlightRef.current;
      if (cur) {
        cancelledIdsRef.current.add(cur.id);
        void mapApi.genCancel(cur.id).catch(() => {});
      }
      pendingRef.current = null;
    },
    [],
  );

  // Escape closes the wizard unless a draft is being applied.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !applying) {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [applying, onClose]);

  // Rasterize the live preview model for the 2D canvas.
  useEffect(() => {
    if (!previewModel) return;
    const url = renderTerrainRaster(previewModel.model, dark);
    if (url) setRasterUrl(url);
  }, [previewModel, dark]);

  useEffect(() => {
    if (!rasterUrl) {
      imgRef.current = null;
      return;
    }
    let alive = true;
    const img = new Image();
    img.onload = () => {
      if (!alive) return;
      imgRef.current = img;
      setImgTick((t) => t + 1);
    };
    img.src = rasterUrl;
    return () => {
      alive = false;
    };
  }, [rasterUrl]);

  // Keep the 2D host measured.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const measure = () => {
      const w = Math.max(120, Math.round(host.clientWidth));
      const h = Math.max(120, Math.round(host.clientHeight));
      setCanvasSize((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    };
    measure();
    let ro: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined") {
      ro = new ResizeObserver(measure);
      ro.observe(host);
    }
    window.addEventListener("resize", measure);
    return () => {
      if (ro) ro.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, []);

  // 2D canvas draw: raster + constraint overlay + brush cursor ring.
  useEffect(() => {
    if (previewMode !== "2d") return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const model = previewModel?.model ?? null;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = canvasSize.w;
    const h = canvasSize.h;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? "#0d1520" : "#9ab6d0";
    ctx.fillRect(0, 0, w, h);
    if (!model) return;
    const spanX = Math.max(1e-3, model.maxX - model.minX);
    const spanY = Math.max(1e-3, model.maxY - model.minY);
    const fit = Math.min(w / spanX, (h - 0) / spanY);
    const drawW = spanX * fit;
    const drawH = spanY * fit;
    const offX = (w - drawW) / 2;
    const offY = (h - drawH) / 2;
    const img = imgRef.current;
    if (img && img.complete) {
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(img, offX, offY, drawW, drawH);
    } else {
      ctx.fillStyle = dark ? "rgb(24,36,48)" : "rgb(96,124,148)";
      ctx.fillRect(offX, offY, drawW, drawH);
      ctx.fillStyle = "var(--muted)";
      ctx.font = "12px sans-serif";
      ctx.fillText("Önizleme görüntüsü hazırlanıyor…", offX + 12, offY + drawH / 2);
    }
    // Constraint overlay
    const grid = constraintGridRef.current;
    const size = params.size;
    if (grid && grid.length === size * size && constraintDirty) {
      const cellW = drawW / Math.max(1, size - 1);
      const cellH = drawH / Math.max(1, size - 1);
      for (let iy = 0; iy < size; iy++) {
        for (let ix = 0; ix < size; ix++) {
          const c = grid[iy * size + ix] ?? 0;
          const mag = Math.abs(c);
          if (mag <= 0.04) continue;
          const alpha = Math.min(0.62, mag * 0.62);
          ctx.fillStyle = c < 0 ? `rgba(56,132,255,${alpha})` : `rgba(250,204,21,${alpha})`;
          const px = offX + ix * cellW - cellW / 2;
          const py = offY + iy * cellH - cellH / 2;
          ctx.fillRect(px, py, Math.max(1, cellW), Math.max(1, cellH));
        }
      }
    }
    // Brush cursor ring
    if (hover) {
      const cellPx = Math.max(1, drawW / Math.max(1, size - 1));
      const radiusPx = Math.max(2, brushRadiusCells * cellPx);
      ctx.beginPath();
      ctx.arc(hover.px, hover.py, radiusPx, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(255,255,255,0.92)";
      ctx.lineWidth = 1.6;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(hover.px, hover.py, radiusPx, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(0,0,0,0.55)";
      ctx.lineWidth = 0.7;
      ctx.stroke();
    }
  }, [previewMode, previewModel, imgTick, canvasSize, constraintTick, constraintDirty, brushRadiusCells, hover, dark, params.size]);

  const modelBounds = preview
    ? { minX: preview.minX, maxX: preview.maxX, minY: preview.minY, maxY: preview.maxY }
    : { minX: params.minX, maxX: params.maxX, minY: params.minY, maxY: params.maxY };

  const eventToCanvas = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const canvas = e.currentTarget;
    const rect = canvas.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    return { px, py, w: rect.width, h: rect.height };
  };

  const canvasToGrid = (px: number, py: number, w: number, h: number) => {
    const spanX = Math.max(1e-3, modelBounds.maxX - modelBounds.minX);
    const spanY = Math.max(1e-3, modelBounds.maxY - modelBounds.minY);
    const fit = Math.min(w / spanX, h / spanY);
    const drawW = spanX * fit;
    const drawH = spanY * fit;
    const offX = (w - drawW) / 2;
    const offY = (h - drawH) / 2;
    const size = params.size;
    const wx = (px - offX) / fit;
    const wy = drawH / fit - (py - offY) / fit;
    return {
      gx: (wx / spanX) * (size - 1),
      gy: (wy / spanY) * (size - 1),
      inside: px >= offX && px <= offX + drawW && py >= offY && py <= offY + drawH,
    };
  };

  const markConstraintChanged = () => {
    const hasPaint = constraintGridHasPaint(constraintGridRef.current);
    if (!hasPaint) {
      // Everything was erased: unlock seed/size and send a neutral (None) layer.
      constraintDirtyRef.current = false;
      setConstraintDirty(false);
    } else if (!constraintDirtyRef.current) {
      constraintDirtyRef.current = true;
      setConstraintDirty(true);
    }
    setConstraintTick((t) => t + 1);
    setPreviewStale(true);
    queuePreview(260);
  };

  const brushValue = CONSTRAINT_BRUSHES.find((b) => b.id === brushId)?.value ?? -1;

  const onCanvasPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (previewMode !== "2d" || !preview || applying) return;
    const { px, py, w, h } = eventToCanvas(e);
    const g = canvasToGrid(px, py, w, h);
    if (!g.inside) return;
    const size = params.size;
    if (!constraintGridRef.current || constraintGridRef.current.length !== size * size) {
      constraintGridRef.current = newConstraintGrid(size);
    }
    const changed = paintConstraintDab(
      constraintGridRef.current,
      size,
      g.gx,
      g.gy,
      brushRadiusCells,
      brushStrength,
      brushValue,
    );
    paintRef.current = { pointerId: e.pointerId, lastGx: g.gx, lastGy: g.gy };
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
    if (changed) markConstraintChanged();
  };

  const onCanvasPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (previewMode !== "2d") return;
    const { px, py, w, h } = eventToCanvas(e);
    const g = canvasToGrid(px, py, w, h);
    setHover(g.inside ? { px, py, gx: g.gx, gy: g.gy } : null);
    const paint = paintRef.current;
    if (!paint || paint.pointerId !== e.pointerId) return;
    const size = params.size;
    const changed = paintConstraintSegment(
      constraintGridRef.current,
      size,
      paint.lastGx,
      paint.lastGy,
      g.gx,
      g.gy,
      brushRadiusCells,
      brushStrength,
      brushValue,
    );
    paint.lastGx = g.gx;
    paint.lastGy = g.gy;
    if (changed) markConstraintChanged();
  };

  const endPaint = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (paintRef.current && paintRef.current.pointerId === e.pointerId) {
      paintRef.current = null;
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch {
        /* ignore */
      }
    }
  };

  const clearConstraints = () => {
    const grid = newConstraintGrid(paramsRef.current.size);
    constraintGridRef.current = grid;
    constraintDirtyRef.current = false;
    setConstraintDirty(false);
    setConstraintTick((t) => t + 1);
    setPreviewStale(true);
    queuePreview(120);
  };

  const updateParam = <K extends keyof MapGenParams>(key: K, value: MapGenParams[K]) => {
    setParams((prev) => {
      const next = { ...prev, [key]: value };
      paramsRef.current = next;
      return next;
    });
    setPreviewStale(true);
    queuePreview(320);
  };

  const resetDefaults = () => {
    if (constraintLocked) {
      // Keep the grid (seed/size locked after painting); reset only parameters.
      const keep = paramsRef.current;
      const next: MapGenParams = {
        ...DEFAULT_GEN_PARAMS,
        seed: keep.seed,
        size: keep.size,
        minX: keep.minX,
        maxX: keep.maxX,
        minY: keep.minY,
        maxY: keep.maxY,
      };
      paramsRef.current = next;
      setParams(next);
    } else {
      const next = initialParams(existingBounds);
      paramsRef.current = next;
      setParams(next);
      setSizeMode(GEN_SIZES.includes(next.size) ? String(next.size) : "custom");
      setCustomSize(next.size);
      constraintGridRef.current = newConstraintGrid(next.size);
    }
    setPreviewStale(true);
    queuePreview(80);
  };

  const applySize = (nextSize: number) => {
    if (!Number.isInteger(nextSize) || nextSize < 17 || nextSize > 257) {
      setSizeError("Boyut 17–257 arasında tam sayı olmalı.");
      return;
    }
    setSizeError(null);
    if (nextSize === paramsRef.current.size) return;
    if (constraintLocked) return;
    constraintGridRef.current = newConstraintGrid(nextSize);
    constraintDirtyRef.current = false;
    setConstraintDirty(false);
    setConstraintTick((t) => t + 1);
    setParams((prev) => {
      const next = { ...prev, size: nextSize };
      paramsRef.current = next;
      return next;
    });
    setPreviewStale(true);
    queuePreview(200);
  };

  const onSizeSelect = (value: string) => {
    setSizeMode(value);
    if (value === "custom") {
      applySize(customSize);
    } else {
      const parsed = Number.parseInt(value, 10);
      if (Number.isFinite(parsed)) {
        setCustomSize(parsed);
        applySize(parsed);
      }
    }
  };

  const cancelCurrent = () => {
    if (autoTimerRef.current !== null) {
      window.clearTimeout(autoTimerRef.current);
      autoTimerRef.current = null;
    }
    pendingRef.current = null;
    const cur = inFlightRef.current;
    if (cur) {
      cancelledIdsRef.current.add(cur.id);
      void mapApi.genCancel(cur.id).catch(() => {});
      inFlightRef.current = null;
    }
    setProgress(null);
    setPhase("cancelled");
  };

  const applyDraft = async () => {
    const payload = previewedPayloadRef.current;
    if (!payload || applying || phase !== "ready" || previewStale) return;
    if (hasExistingProjectMap && !overwriteConfirmed) return;
    setApplying(true);
    setApplyError(null);
    try {
      const out = await mapApi.genCommit(workspace, docId, {
        params: payload.params,
        constraints: payload.constraints,
        requestId: null,
      });
      onLog(
        `Prosedürel taslak oturuma alındı (${out.snapshot.vertexCount} köşe, ${out.snapshot.faceCount} yüz; kayıt için Kaydet/F5)`,
      );
      onApplied(out.snapshot, { recipeSaved: out.recipeSaved, recipeWarning: out.recipeWarning ?? null });
    } catch (e: unknown) {
      setApplyError(e instanceof Error ? e.message : String(e));
    } finally {
      setApplying(false);
    }
  };

  const terrainChips = useMemo(() => {
    if (!preview) return [];
    const counts = preview.stats.terrainCounts;
    return TERRAIN_LIST.filter((t) => (counts[String(t.code)] ?? 0) > 0).map((t) => ({
      ...t,
      count: counts[String(t.code)] ?? 0,
    }));
  }, [preview]);

  const totalFaces = preview?.faceCount ?? 0;
  const waterPct = preview && totalFaces > 0 ? (preview.stats.waterFaces / totalFaces) * 100 : 0;

  const hudStyle: CSSProperties = {
    background: dark ? "rgba(20, 20, 26, 0.92)" : "rgba(248, 249, 251, 0.94)",
    border: "1px solid var(--border-strong)",
    borderRadius: "var(--radius-control)",
  };

  const smallBtn: CSSProperties = { height: 24, fontSize: "var(--fs-sm)", padding: "0 7px" };

  return (
    <div
      role="dialog"
      aria-label="Yeni Harita / Prosedürel Üret"
      style={{
        position: "absolute",
        inset: 0,
        background: "rgba(0,0,0,0.45)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 32,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !applying) onClose();
      }}
      onKeyDown={(e) => e.stopPropagation()}
      onKeyUp={(e) => e.stopPropagation()}
    >
      <div
        className="uw-surface"
        style={{
          width: "min(1240px, calc(100% - 24px))",
          height: "min(860px, calc(100% - 24px))",
          background: "var(--surface)",
          border: "1px solid var(--border-strong)",
          borderRadius: 8,
          padding: "10px 12px",
          display: "flex",
          flexDirection: "column",
          gap: 8,
          fontSize: "var(--fs-md)",
          color: "var(--text)",
          boxShadow: "var(--shadow-menu)",
          overflow: "hidden",
        }}
      >
        {/* Header */}
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexShrink: 0 }}>
          <Mountain size={15} />
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Yeni Harita / Prosedürel Üret</span>
          <span className="uw-pill" style={{ height: 18, fontSize: "var(--fs-xs)" }}>
            üretici sürümü {preview?.generatorVersion ?? 1}
          </span>
          {recipeNotice && (
            <span className="uw-pill" style={{ height: 18, fontSize: "var(--fs-xs)" }} title=".uw-studio/map_recipe.json">
              {recipeNotice}
            </span>
          )}
          <span style={{ flex: 1 }} />
          {loadingRecipe && <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>Son tarif okunuyor…</span>}
          <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" onClick={onClose} disabled={applying} aria-label="Kapat" style={{ padding: "0 5px" }}>
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div style={{ flex: 1, minHeight: 0, display: "flex", gap: 10, overflow: "hidden" }}>
          {/* Parameters panel */}
          <div
            style={{
              width: 390,
              flexShrink: 0,
              overflowY: "auto",
              display: "flex",
              flexDirection: "column",
              gap: 8,
              paddingRight: 4,
            }}
          >
            <Section title="Tohum, Boyut ve Dünya Sınırları">
              <div style={{ display: "grid", gridTemplateColumns: "1fr auto auto", gap: 6, alignItems: "end" }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Tohum {constraintLocked && <span style={{ color: "var(--faint)" }}>(kilitli)</span>}
                  <input
                    type="number"
                    className="uw-input mono"
                    style={{ height: 26, fontSize: "var(--fs-sm)" }}
                    value={params.seed}
                    disabled={constraintLocked}
                    title="Aynı tohum + aynı parametreler her zaman aynı haritayı verir"
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      if (Number.isFinite(v) && v >= 0) updateParam("seed", Math.floor(Math.abs(v)));
                    }}
                  />
                </label>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ ...smallBtn, height: 26 }}
                  disabled={constraintLocked}
                  title="Rastgele tohum seç (yalnız tohum değerini değiştirir; üretim deterministiktir)"
                  onClick={() => updateParam("seed", Math.floor(Math.random() * 0xFFFFFFFF))}
                >
                  <Dices size={13} />
                </button>
                <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Boyut
                  <select
                    className="uw-input"
                    style={{ height: 26, fontSize: "var(--fs-sm)", width: 104 }}
                    value={sizeMode}
                    disabled={constraintLocked}
                    onChange={(e) => onSizeSelect(e.target.value)}
                  >
                    {GEN_SIZES.map((s) => (
                      <option key={s} value={String(s)}>
                        {s}×{s}
                      </option>
                    ))}
                    <option value="custom">Özel…</option>
                  </select>
                </label>
              </div>
              {sizeMode === "custom" && (
                <div style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Özel boyut (17–257):
                  <input
                    type="number"
                    min={17}
                    max={257}
                    className="uw-input mono"
                    style={{ height: 24, fontSize: "var(--fs-sm)", width: 76 }}
                    value={customSize}
                    disabled={constraintLocked}
                    onChange={(e) => {
                      const v = Number.parseInt(e.target.value, 10);
                      setCustomSize(Number.isFinite(v) ? v : 33);
                    }}
                  />
                  <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} disabled={constraintLocked} onClick={() => applySize(customSize)}>
                    Uygula
                  </button>
                </div>
              )}
              {sizeError && <span style={{ fontSize: "var(--fs-xs)", color: "#f87171" }}>{sizeError}</span>}
              {constraintLocked && (
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Kısıt boyandı: tohum ve boyut kilitli. Değiştirmek için önce “Kısıtları Temizle”.
                </span>
              )}
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr 1fr", gap: 4 }}>
                {(
                  [
                    ["minX", "X min"],
                    ["maxX", "X max"],
                    ["minY", "Y min"],
                    ["maxY", "Y max"],
                  ] as Array<[keyof MapGenParams, string]>
                ).map(([key, label]) => (
                  <label key={String(key)} style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    {label}
                    <input
                      type="number"
                      className="uw-input mono"
                      style={{ height: 24, fontSize: "var(--fs-xs)", padding: "0 4px" }}
                      value={params[key] as number}
                      onChange={(e) => {
                        const v = e.target.valueAsNumber;
                        if (Number.isFinite(v)) updateParam(key, v as never);
                      }}
                    />
                  </label>
                ))}
              </div>
              {existingBounds && (
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ ...smallBtn, alignSelf: "flex-start" }}
                  onClick={() => {
                    updateParam("minX", existingBounds.minX);
                    updateParam("maxX", existingBounds.maxX);
                    updateParam("minY", existingBounds.minY);
                    updateParam("maxY", existingBounds.maxY);
                  }}
                >
                  Yüklü haritanın sınırlarını al
                </button>
              )}
            </Section>

            <Section title="Ada, Deniz ve Kabartı">
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "4px 10px" }}>
                <SliderRow label="Ada/deniz kısıtı" value={params.island} min={0} max={1} step={0.01} onChange={(v) => updateParam("island", v)} format={(v) => fmtNum(v)} title="Ada/deniz maskesi gücü: yüksek = belirgin ada kıtaları, düşük = geniş kara" />
                <SliderRow label="Deniz seviyesi" value={params.seaLevel} min={-1} max={1} step={0.01} onChange={(v) => updateParam("seaLevel", v)} format={(v) => fmtNum(v)} title="Deniz eşiği kayması (0 varsayılan kıyı)" />
                <SliderRow label="Denge (kara/su)" value={params.balance} min={-1} max={1} step={0.01} onChange={(v) => updateParam("balance", v)} format={(v) => fmtNum(v)} title="Pozitif kara artırır, negatif su artırır" />
                <SliderRow label="Kabartı" value={params.relief} min={0} max={1} step={0.01} onChange={(v) => updateParam("relief", v)} format={(v) => fmtNum(v)} title="Dağ ve tepe yüksekliği" />
                <SliderRow label="Okyanus derinliği" value={params.oceanDepth} min={0} max={1} step={0.01} onChange={(v) => updateParam("oceanDepth", v)} format={(v) => fmtNum(v)} title="Alçak alanları derinleştirir; kıyı eğimini şekillendirir" />
                <SliderRow label="Kıyı düzensizliği" value={params.noisyCoastlines} min={0} max={1} step={0.01} onChange={(v) => updateParam("noisyCoastlines", v)} format={(v) => fmtNum(v)} title="Kıyı çizgisini gürültüyle kıvrımlı yapar" />
              </div>
            </Section>

            <Section title="Dağlar ve Tepeler">
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "4px 10px" }}>
                <SliderRow label="Dağ sıklığı" value={params.mountainFreq} min={0} max={1} step={0.01} onChange={(v) => updateParam("mountainFreq", v)} format={(v) => fmtNum(v)} title="Zirve sayısı: yüksek = daha çok, daha küçük dağ kütlesi" />
                <SliderRow label="Sırt keskinliği" value={params.mountainSharpness} min={0} max={1} step={0.01} onChange={(v) => updateParam("mountainSharpness", v)} format={(v) => fmtNum(v)} title="Zirveleri sivri/keskin yapar" />
                <SliderRow label="Tepe yüksekliği" value={params.hillHeight} min={0} max={1} step={0.01} onChange={(v) => updateParam("hillHeight", v)} format={(v) => fmtNum(v)} />
                <SliderRow label="Pürüz (jaggedness)" value={params.jaggedness} min={0} max={1} step={0.01} onChange={(v) => updateParam("jaggedness", v)} format={(v) => fmtNum(v)} title="Sırt gürültüsünün engebeliği" />
                <SliderRow label="Zirve yüksekliği (z)" value={params.maxHeight} min={4} max={40} step={0.5} onChange={(v) => updateParam("maxHeight", v)} format={(v) => `${fmtNum(v, 1)}`} title="En yüksek karanın z değeri (Native ölçeği ≈ 16)" />
                <SliderRow label="Yumuşatma geçişi" value={params.smoothPasses} min={0} max={8} step={1} onChange={(v) => updateParam("smoothPasses", Math.round(v))} format={(v) => `${Math.round(v)}×`} title="3×3 yumuşatma geçişleri (0 = kapalı)" />
              </div>
            </Section>

            <Section title="Yükselti Gürültüsü">
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "4px 10px" }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Gürültü türü
                  <select
                    className="uw-input"
                    style={{ height: 24, fontSize: "var(--fs-sm)" }}
                    value={params.noiseType}
                    onChange={(e) => updateParam("noiseType", e.target.value)}
                  >
                    {GEN_NOISE_OPTIONS.map((o) => (
                      <option key={o.value} value={o.value}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                </label>
                <SliderRow label="Frekans" value={params.frequency} min={0.3} max={6} step={0.05} onChange={(v) => updateParam("frequency", v)} format={(v) => fmtNum(v)} />
                <SliderRow label="Oktav" value={params.octaves} min={1} max={8} step={1} onChange={(v) => updateParam("octaves", Math.round(v))} format={(v) => String(Math.round(v))} />
                <SliderRow label="Lacunarity" value={params.lacunarity} min={1.2} max={3.5} step={0.05} onChange={(v) => updateParam("lacunarity", v)} format={(v) => fmtNum(v)} />
                <SliderRow label="Gain" value={params.gain} min={0.2} max={0.8} step={0.01} onChange={(v) => updateParam("gain", v)} format={(v) => fmtNum(v)} />
                <SliderRow label="Domain warp" value={params.warp} min={0} max={1} step={0.01} onChange={(v) => updateParam("warp", v)} format={(v) => fmtNum(v)} title="Koordinat bükmesi: kıvrımlı kıyı ve sırtlar" />
              </div>
            </Section>

            <Section title="İklim, Akarsular ve Biyomlar">
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "4px 10px" }}>
                <SliderRow label="Nem / yağış" value={params.rainfall} min={0} max={1} step={0.01} onChange={(v) => updateParam("rainfall", v)} format={(v) => fmtNum(v)} />
                <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Rüzgâr yönü
                  <select
                    className="uw-input"
                    style={{ height: 24, fontSize: "var(--fs-sm)" }}
                    value={params.windDir}
                    onChange={(e) => updateParam("windDir", Number.parseFloat(e.target.value))}
                  >
                    {WIND_OPTIONS.map((o) => (
                      <option key={o.value} value={o.value}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                </label>
                <SliderRow label="Nehir eşiği" value={params.riverThreshold} min={0} max={1} step={0.01} onChange={(v) => updateParam("riverThreshold", v)} format={(v) => fmtNum(v)} title="Düşük = daha çok nehir, yüksek = daha az ve büyük nehir" />
                <SliderRow label="Orman örtüsü" value={params.forest} min={0} max={1} step={0.01} onChange={(v) => updateParam("forest", v)} format={(v) => fmtNum(v)} />
                <SliderRow label="Sıcaklık kayması" value={params.temperature} min={-1} max={1} step={0.01} onChange={(v) => updateParam("temperature", v)} format={(v) => fmtNum(v)} title="Pozitif haritayı ısıtır (kar azalır), negatif soğutur" />
              </div>
            </Section>

            <Section title="Erozyon">
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "4px 10px" }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  Erozyon kipi
                  <select
                    className="uw-input"
                    style={{ height: 24, fontSize: "var(--fs-sm)" }}
                    value={params.erosion}
                    onChange={(e) => updateParam("erosion", e.target.value)}
                  >
                    {GEN_EROSION_OPTIONS.map((o) => (
                      <option key={o.value} value={o.value}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                </label>
                <SliderRow
                  label="Erozyon gücü"
                  value={params.erosionStrength}
                  min={0}
                  max={1}
                  step={0.01}
                  disabled={params.erosion === "none"}
                  onChange={(v) => updateParam("erosionStrength", v)}
                  format={(v) => fmtNum(v)}
                />
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={resetDefaults} title="Parametreleri varsayılanlara döndür">
                  <RotateCcw size={11} /> Varsayılanlar
                </button>
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", alignSelf: "center" }}>
                  Aynı tohum + parametreler + kısıt = bayt bayt aynı harita
                </span>
              </div>
            </Section>
          </div>

          {/* Preview column */}
          <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", gap: 6 }}>
            {/* Preview toolbar */}
            <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0, flexWrap: "wrap" }}>
              <div style={{ display: "inline-flex", gap: 2 }}>
                <button
                  type="button"
                  className={`uw-btn uw-btn-sm ${previewMode === "2d" ? "uw-btn-primary" : ""}`}
                  style={smallBtn}
                  onClick={() => setPreviewMode("2d")}
                >
                  <Square size={11} /> 2B Önizleme
                </button>
                <button
                  type="button"
                  className={`uw-btn uw-btn-sm ${previewMode === "3d" ? "uw-btn-primary" : ""}`}
                  style={smallBtn}
                  onClick={() => setPreviewMode("3d")}
                >
                  <Triangle size={11} /> 3B Önizleme
                </button>
              </div>
              <span style={{ width: 1, height: 18, background: "var(--border)" }} />
              {CONSTRAINT_BRUSHES.map((b) => (
                <button
                  key={b.id}
                  type="button"
                  className={`uw-pill ${brushId === b.id ? "active" : ""}`}
                  style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 7px", opacity: previewMode === "3d" ? 0.55 : 1 }}
                  title={b.tip}
                  onClick={() => {
                    setBrushId(b.id);
                    if (previewMode === "3d") setPreviewMode("2d");
                  }}
                >
                  {b.label}
                </button>
              ))}
              <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                Fırça
                <input
                  type="range"
                  min={1}
                  max={14}
                  step={1}
                  value={brushRadiusCells}
                  onChange={(e) => setBrushRadiusCells(Number.parseInt(e.target.value, 10))}
                  style={{ width: 60, accentColor: "var(--accent)" }}
                />
                <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--text)" }}>{brushRadiusCells}</span>
              </label>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                Güç
                <input
                  type="range"
                  min={0.15}
                  max={1}
                  step={0.05}
                  value={brushStrength}
                  onChange={(e) => setBrushStrength(Number.parseFloat(e.target.value))}
                  style={{ width: 54, accentColor: "var(--accent)" }}
                />
              </label>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={smallBtn}
                disabled={!constraintDirty}
                onClick={clearConstraints}
                title="Tüm kısıt boyamasını siler (nötr grid) ve tohum/boyut kilidini açar"
              >
                <Eraser size={11} /> Kısıtları Temizle
              </button>
              <span style={{ flex: 1 }} />
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={smallBtn}
                disabled={phase === "computing" || applying}
                onClick={() => queuePreview(0)}
                title="Önizlemeyi şimdi hesapla (parametre değişiklikleri ayrıca kendiliğinden birleştirilir)"
              >
                <Play size={11} /> Önizlemeyi Üret
              </button>
            </div>

            {/* Preview host */}
            <div
              ref={hostRef}
              style={{
                flex: 1,
                minHeight: 220,
                position: "relative",
                overflow: "hidden",
                border: "1px solid var(--border)",
                borderRadius: 6,
                background: dark ? "#0d1520" : "#9ab6d0",
              }}
            >
              {previewMode === "2d" ? (
                <canvas
                  ref={canvasRef}
                  style={{
                    width: "100%",
                    height: "100%",
                    display: "block",
                    touchAction: "none",
                    cursor: hasPreview ? "crosshair" : "default",
                  }}
                  onPointerDown={onCanvasPointerDown}
                  onPointerMove={onCanvasPointerMove}
                  onPointerUp={endPaint}
                  onPointerCancel={endPaint}
                  onPointerLeave={(e) => {
                    setHover(null);
                    endPaint(e);
                  }}
                />
              ) : previewModel ? (
                <MapTerrain3D
                  workspace={null}
                  dark={dark}
                  nativeParties={[]}
                  projectPins={[]}
                  zones={[]}
                  showBase={false}
                  showZones={false}
                  hudStyle={hudStyle}
                  liveTerrain={previewModel}
                  wireframe={previewWireframe}
                  onWireframeChange={setPreviewWireframe}
                />
              ) : (
                <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                  3B önizleme için önce bir taslak üretin.
                </div>
              )}

              {previewMode === "2d" && !hasPreview && phase !== "computing" && (
                <div
                  style={{
                    ...hudStyle,
                    position: "absolute",
                    top: "50%",
                    left: "50%",
                    transform: "translate(-50%, -50%)",
                    padding: "10px 14px",
                    fontSize: "var(--fs-md)",
                    color: "var(--text)",
                    textAlign: "center",
                    maxWidth: 360,
                  }}
                >
                  {phase === "idle" ? "Önizleme hazırlanıyor…" : phase === "error" ? "Önizleme üretilemedi; hata yukarıda." : "Parametreleri değiştirip “Önizlemeyi Üret” düğmesine basın."}
                </div>
              )}

              {/* Constraint legend / hint */}
              {previewMode === "2d" && hasPreview && (
                <div
                  style={{
                    ...hudStyle,
                    position: "absolute",
                    left: 8,
                    bottom: 8,
                    padding: "4px 8px",
                    fontSize: "var(--fs-xs)",
                    color: "var(--muted)",
                    display: "flex",
                    gap: 8,
                    alignItems: "center",
                    pointerEvents: "none",
                  }}
                >
                  <span>Kısıt fırçası:</span>
                  <span><span style={{ color: "#60a5fa" }}>■</span> Su (Okyanus/Sığ)</span>
                  <span><span style={{ color: "#facc15" }}>■</span> Kara (Vadi/Dağ)</span>
                  {constraintDirty && preview && (
                    <span>· {preview.stats.constraintCells} hücre boyalı</span>
                  )}
                </div>
              )}

              {previewMode === "3d" && (
                <div
                  style={{
                    ...hudStyle,
                    position: "absolute",
                    top: 8,
                    left: 8,
                    padding: "4px 8px",
                    fontSize: "var(--fs-xs)",
                    color: "var(--muted)",
                    pointerEvents: "none",
                  }}
                >
                  Kısıt fırçası 2B önizlemede kullanılır; 3B görünümü sürükleyerek döndürün.
                </div>
              )}

              {/* Computing overlay */}
              {phase === "computing" && (
                <div
                  style={{
                    position: "absolute",
                    inset: 0,
                    background: "rgba(0,0,0,0.34)",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    zIndex: 4,
                  }}
                >
                  <div
                    style={{
                      ...hudStyle,
                      width: 320,
                      padding: "12px 14px",
                      display: "flex",
                      flexDirection: "column",
                      gap: 8,
                      fontSize: "var(--fs-md)",
                      color: "var(--text)",
                    }}
                    role="status"
                  >
                    <span style={{ fontWeight: 600 }}>Harita üretiliyor…</span>
                    <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                      {genStageLabel(progress?.stage ?? "noise")}
                    </span>
                    <div style={{ height: 6, borderRadius: 3, background: "var(--border)", overflow: "hidden" }}>
                      <div
                        style={{
                          height: "100%",
                          width: `${Math.round(Math.max(0.04, Math.min(1, progress?.value ?? 0.04)) * 100)}%`,
                          background: "var(--accent)",
                          transition: "width 120ms linear",
                        }}
                      />
                    </div>
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                        %{Math.round((progress?.value ?? 0.04) * 100)}
                      </span>
                      <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={cancelCurrent}>
                        İptal
                      </button>
                    </div>
                  </div>
                </div>
              )}

              {phase === "cancelled" && (
                <div
                  style={{
                    ...hudStyle,
                    position: "absolute",
                    top: 10,
                    left: "50%",
                    transform: "translateX(-50%)",
                    padding: "5px 10px",
                    fontSize: "var(--fs-sm)",
                    color: "var(--text)",
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    zIndex: 3,
                  }}
                  role="status"
                >
                  Üretim iptal edildi.
                  <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={() => queuePreview(0)}>
                    Yeniden Üret
                  </button>
                </div>
              )}
            </div>

            {/* Error + stats */}
            {(error || applyError) && (
              <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)", whiteSpace: "pre-wrap", flexShrink: 0 }} role="alert">
                {error && (
                  <div>
                    <strong>Önizleme hatası:</strong> {error}
                    <div style={{ marginTop: 4 }}>
                      <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={() => queuePreview(0)}>
                        Yeniden Dene
                      </button>
                    </div>
                  </div>
                )}
                {applyError && (
                  <div>
                    <strong>Uygulanamadı:</strong> {applyError}
                  </div>
                )}
              </div>
            )}

            {preview && (
              <div style={{ flexShrink: 0, display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)" }}>
                <div style={{ display: "flex", flexWrap: "wrap", gap: "4px 10px", alignItems: "center", color: "var(--muted)" }}>
                  <span>
                    <strong style={{ color: "var(--text)" }}>{preview.size}×{preview.size}</strong> · {preview.vertexCount.toLocaleString("tr-TR")} köşe · {preview.faceCount.toLocaleString("tr-TR")} yüz
                  </span>
                  <span>Su %{waterPct.toFixed(1)}</span>
                  <span>Nehir {preview.stats.riverFaces.toLocaleString("tr-TR")}</span>
                  <span>Göl {preview.stats.lakeFaces.toLocaleString("tr-TR")}</span>
                  <span>Orman {preview.stats.forestFaces.toLocaleString("tr-TR")}</span>
                  <span>Zirve {preview.stats.peakCount}</span>
                  <span className="mono">z {fmtNum(preview.minZ)}…{fmtNum(preview.maxZ)}</span>
                  <span className="mono">{preview.totalMs} ms</span>
                  <span className="uw-pill" style={{ height: 18, fontSize: "var(--fs-xs)" }} title={`Gürültü anahtarı ${preview.noiseKey.slice(0, 12)}… · türetilmiş ${preview.previewKey.slice(0, 12)}…`}>
                    {preview.noiseCacheHit ? "gürültü önbelleği: isabet" : "gürültü önbelleği: yeniden"}
                  </span>
                  <span className="mono" style={{ fontSize: "var(--fs-xs)" }} title={`Aday map.txt SHA-256: ${preview.candidateSha256}\nYükseklik parmak izi: ${preview.heightsFingerprint}`}>
                    {preview.candidateBytes.toLocaleString("tr-TR")} bayt · SHA {preview.candidateSha256.slice(0, 10)}…
                  </span>
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                  {terrainChips.map((t) => (
                    <span key={t.code} className="uw-pill" style={{ height: 20, fontSize: "var(--fs-xs)" }} title={terrainName(t.code)}>
                      <span style={{ width: 7, height: 7, borderRadius: 2, background: `rgb(${t.light[0]},${t.light[1]},${t.light[2]})`, display: "inline-block", marginRight: 4 }} />
                      {t.name} {t.count.toLocaleString("tr-TR")}
                    </span>
                  ))}
                </div>
                {preview.warnings.length > 0 && (
                  <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                    {preview.warnings.map((w, i) => (
                      <span key={i} style={{ fontSize: "var(--fs-xs)", color: "#f59e0b" }}>• {w}</span>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>

        {/* Footer */}
        <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 10, borderTop: "1px solid var(--border)", paddingTop: 8, flexWrap: "wrap" }}>
          <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 260, flex: 1 }}>
            {hasExistingProjectMap ? (
              <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                <input
                  type="checkbox"
                  checked={overwriteConfirmed}
                  onChange={(e) => setOverwriteConfirmed(e.target.checked)}
                  disabled={applying}
                />
                Mevcut map.txt'nin üzerine üret (onay + kayıtta otomatik yedek; dosya şimdi değişmez)
              </label>
            ) : (
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Proje map.txt'si yok: uygulama taslağı açar, kayıt yeni <span className="mono">map.txt</span> oluşturur.
              </span>
            )}
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              {docId > 0
                ? "Uygula: taslak mevcut arazi oturumuna tek geri alınabilir adım olarak girer; Kaydet/F5 özeti, yedeği ve atomik yazımı yürütür."
                : "Uygula: yeni bir arazi oturumu açar (kirli taslak); diske yazmak için Kaydet/F5 diyaloğunu onaylayın."}
            </span>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              Tarif, Uygula anında <span className="mono">.uw-studio/map_recipe.json</span> dosyasına atomik yazılır; kısıt katmanı ayrı dosyada tutulur. <span className="mono">Module_system 1.171/</span> klasörüne asla yazılmaz.
            </span>
          </div>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onClose} disabled={applying}>
            Kapat
          </button>
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={
              applying ||
              phase !== "ready" ||
              previewStale ||
              !preview ||
              (hasExistingProjectMap && !overwriteConfirmed)
            }
            title={
              hasExistingProjectMap && !overwriteConfirmed
                ? "Önce mevcut haritanın üzerine üretme onayını işaretleyin"
                : previewStale
                  ? "Önizleme güncel değil; hesaplama bitince etkinleşir"
                  : "Üretilen taslağı arazi oturumuna kirli belge olarak açar (diske yazmaz)"
            }
            onClick={() => void applyDraft()}
          >
            <Check size={12} /> {applying ? "Uygulanıyor…" : "Uygula: Taslağı Aç (düzenlenebilir)"}
          </button>
        </div>
      </div>
    </div>
  );
}
