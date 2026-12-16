// Map Editor 2.0 (Calradia): real Warband `map.txt` topographic terrain,
// project parties (`initial_coordinates` in world units — pan/zoom/drag/save),
// clean Native settlements layer (filtering `{!}` / `pf_disabled` engine dummies),
// and interactive spatial layers (polygon zones, circles, patrol routes) persisted
// in `.uw-studio/map_zones.json` and exported as pure UW modules (`import std.geo`).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  Box,
  Check,
  Circle,
  Code2,
  Copy,
  FileCode2,
  MapPinPlus,
  MousePointer2,
  Pentagon,
  RefreshCw,
  Route,
  Save,
  Search,
  Trash2,
  X,
} from "lucide-react";
import {
  api,
  dialogs,
  inTauri,
  type MapTerrainResult,
  type MapZone,
  type MapZoneKind,
  type NativeParty,
  type TableField,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { copyToClipboard } from "../../components/ContextMenu";
import MapTerrain3D from "./MapTerrain3D";

type ToolMode = "select" | "polygon" | "circle" | "route" | "place";
type InspectorTab = "parties" | "zones";
type ViewMode = "2d" | "3d";

const ZONE_COLORS = [
  "#ef4444",
  "#f59e0b",
  "#22c55e",
  "#3b82f6",
  "#a855f7",
  "#14b8a6",
];

function partyKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

function kindColor(kind: string): string {
  switch (kind) {
    case "town":
      return "var(--accent)";
    case "castle":
      return "var(--success)";
    case "village":
      return "var(--link)";
    default:
      return "var(--muted)";
  }
}

/** World coordinates of a party from its `initial_coordinates` field.
 *  `read_record_value` returns world units directly (`[-95, 25]`), never thousandths. */
function coordsOf(field: TableField | undefined): [number, number] | null {
  if (!field) return null;
  const v = field.value;
  const fromArray = (arr: unknown[]): [number, number] | null => {
    const nums = arr.filter((x): x is number => typeof x === "number" && Number.isFinite(x));
    return nums.length >= 2 ? [nums[0], nums[1]] : null;
  };
  if (Array.isArray(v)) {
    const got = fromArray(v);
    if (got) return got;
  }
  if (v !== null && typeof v === "object") {
    const list = (v as { list?: unknown }).list;
    if (Array.isArray(list)) {
      const got = fromArray(list);
      if (got) return got;
    }
  }
  const nums = field.text.match(/-?\d+(?:\.\d+)?/g);
  if (nums && nums.length >= 2) {
    const x = Number.parseFloat(nums[0] as string);
    const y = Number.parseFloat(nums[1] as string);
    if (Number.isFinite(x) && Number.isFinite(y)) return [x, y];
  }
  return null;
}

/** Integer thousandths -> display decimal ("-95000" -> "-95"). */
function fmtMilli(milli: number): string {
  const sign = milli < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(milli));
  const whole = Math.trunc(abs / 1000);
  const frac = String(abs % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${sign}${whole}.${frac}` : `${sign}${whole}`;
}

function displayName(record: TableRecord): string {
  const name = record.fields.find((f) => f.name === "name");
  if (name && typeof name.value === "string" && name.value.trim()) return name.value;
  return record.id;
}

function round2(n: number): number {
  return Math.round(n * 100) / 100;
}

function isValidUwIdent(id: string): boolean {
  return /^[a-z][a-z0-9_]{0,63}$/.test(id);
}

function nextUniqueZoneId(kind: MapZoneKind, existing: MapZone[]): string {
  const base = kind === "polygon" ? "bolge" : kind === "circle" ? "alan" : "rota";
  const taken = new Set(existing.map((z) => z.id));
  let i = 1;
  while (taken.has(`${base}_${i}`)) i += 1;
  return `${base}_${i}`;
}

function pointInPolygon(x: number, y: number, pts: Array<[number, number]>): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    const [xi, yi] = pts[i]!;
    const [xj, yj] = pts[j]!;
    if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) {
      inside = !inside;
    }
  }
  return inside;
}

function distToSegmentSq(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number,
): number {
  const abx = bx - ax;
  const aby = by - ay;
  const lenSq = abx * abx + aby * aby;
  if (lenSq <= 1e-9) return (px - ax) ** 2 + (py - ay) ** 2;
  const t = Math.max(0, Math.min(1, ((px - ax) * abx + (py - ay) * aby) / lenSq));
  const cx = ax + abx * t;
  const cy = ay + aby * t;
  return (px - cx) ** 2 + (py - cy) ** 2;
}

function zoneCenter(z: MapZone): [number, number] | null {
  if (z.points.length === 0) return null;
  if (z.kind === "circle") return z.points[0]!;
  let sx = 0;
  let sy = 0;
  for (const [x, y] of z.points) {
    sx += x;
    sy += y;
  }
  return [sx / z.points.length, sy / z.points.length];
}

function polygonArea(pts: Array<[number, number]>): number {
  if (pts.length < 3) return 0;
  let acc = 0;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    acc += pts[j]![0] * pts[i]![1] - pts[i]![0] * pts[j]![1];
  }
  return Math.abs(acc) / 2;
}

function routeLength(pts: Array<[number, number]>, looping: boolean): number {
  if (pts.length < 2) return 0;
  let total = 0;
  for (let i = 0; i < pts.length - 1; i++) {
    total += Math.hypot(pts[i + 1]![0] - pts[i]![0], pts[i + 1]![1] - pts[i]![1]);
  }
  if (looping && pts.length >= 3) {
    total += Math.hypot(pts[0]![0] - pts[pts.length - 1]![0], pts[0]![1] - pts[pts.length - 1]![1]);
  }
  return total;
}

function usageSnippetFor(z: MapZone): string {
  if (z.kind === "route") {
    return [
      "import lib.map_zones",
      "",
      `let i = map_zones.${z.id}_nearest(p.x, p.y)`,
      `let next_i = map_zones.${z.id}_next(i)`,
      `let (tx, ty) = map_zones.${z.id}_point(next_i)`,
    ].join("\n");
  }
  return [
    "import lib.map_zones",
    "",
    "let p = party.main_party.position",
    `if map_zones.in_${z.id}(p.x, p.y) {`,
    "    // Bölge içi özel kuralın (spawn, devriye, pusu...)",
    "}",
  ].join("\n");
}

function resolveProjectFile(file: string, workspace: string | null): string {
  if (!workspace) return file;
  const norm = file.replace(/\\/g, "/");
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return file;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return `${ws}/${norm}`;
}

interface View {
  cx: number;
  cy: number;
  scale: number; // px per world unit
}

type Drafts = Record<string, [number, number]>;

export default function MapPanel(props: IDockviewPanelProps) {
  const { workspace, theme, pushConsole, registerGuard, openEditor } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [view, setView] = useState<View>({ cx: 0, cy: 0, scale: 1.6 });
  const [baseParties, setBaseParties] = useState<NativeParty[]>([]);
  const [showBase, setShowBase] = useState(true);
  const [showSystem, setShowSystem] = useState(false);
  const [showTerrain, setShowTerrain] = useState(true);
  const [showZones, setShowZones] = useState(true);
  const [showGrid, setShowGrid] = useState(false);
  const [terrain, setTerrain] = useState<MapTerrainResult | null>(null);
  const [terrainImg, setTerrainImg] = useState<HTMLImageElement | null>(null);
  const [baseSelectedId, setBaseSelectedId] = useState<string | null>(null);
  const [size, setSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [cursorWorld, setCursorWorld] = useState<[number, number] | null>(null);

  // Map Editor 2.0 spatial zones/routes state
  const [tool, setTool] = useState<ToolMode>("select");
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("parties");
  const [zones, setZones] = useState<MapZone[]>([]);
  const [savedZonesJson, setSavedZonesJson] = useState<string>("[]");
  const [selectedZoneId, setSelectedZoneId] = useState<string | null>(null);
  const [drawingPts, setDrawingPts] = useState<Array<[number, number]>>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>("2d");
  const [pendingPlace, setPendingPlace] = useState<[number, number] | null>(null);
  const [newPartyId, setNewPartyId] = useState("");
  const [newPartyName, setNewPartyName] = useState("");
  const [newPartyTpl, setNewPartyTpl] = useState<"town_1" | "castle_1" | "village_1">("town_1");
  const [authoringBusy, setAuthoringBusy] = useState(false);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const runRef = useRef(0);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const fittedRef = useRef(false);
  const dragRef = useRef<
    | { pointerId: number; kind: "pan"; startX: number; startY: number; baseCx: number; baseCy: number }
    | { pointerId: number; kind: "node"; key: string; offX: number; offY: number }
    | { pointerId: number; kind: "zone-vertex"; zoneId: string; index: number }
    | { pointerId: number; kind: "circle-radius"; zoneId: string }
    | null
  >(null);

  const visibleBaseParties = useMemo(
    () => (showSystem ? baseParties : baseParties.filter((b) => !b.system)),
    [baseParties, showSystem],
  );
  const hiddenSystemCount = useMemo(
    () => baseParties.filter((b) => b.system).length,
    [baseParties],
  );

  const zonesDirty = useMemo(() => JSON.stringify(zones) !== savedZonesJson, [zones, savedZonesJson]);

  const load = useCallback(async (opts?: { includeZones?: boolean }): Promise<boolean> => {
    const includeZones = opts?.includeZones ?? true;
    if (!inTauri || !workspace) return false;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    let ok = false;
    try {
      const result = await api.tableProjectRecords(workspace, "parties");
      if (stale()) return false;
      setData(result);
      setError(null);
      ok = true;
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
    try {
      const base = await api.nativeParties(workspace);
      if (!stale()) setBaseParties(base.parties);
    } catch {
      if (!stale()) setBaseParties([]);
    }
    if (includeZones) {
      try {
        const zdoc = await api.mapZonesLoad(workspace);
        if (!stale()) {
          setZones(zdoc.zones ?? []);
          setSavedZonesJson(JSON.stringify(zdoc.zones ?? []));
        }
      } catch (e: unknown) {
        if (!stale()) {
          setSaveError(`Harita bölgeleri okunamadı: ${e instanceof Error ? e.message : String(e)}`);
        }
      }
    }
    return ok;
  }, [workspace]);

  const handleManualRefresh = useCallback(async () => {
    if (loading || saving || exporting) return;
    if (zonesDirty) {
      const ok = await dialogs.confirm(
        "Kaydedilmemiş harita bölge/rota değişiklikleri var.\nYenilenirse bu değişiklikler diskteki hâline dönecek. Yine de yenilemek istiyor musun?",
      );
      if (!ok) return;
    }
    await load({ includeZones: true });
  }, [loading, saving, exporting, zonesDirty, load]);

  useEffect(() => {
    void load();
  }, [load]);

  // Load real Warband map.txt terrain raster (workspace map.txt or Native fallback).
  useEffect(() => {
    if (!inTauri) return;
    let alive = true;
    api
      .readMapTerrain(workspace, theme === "dark")
      .then((res) => {
        if (!alive) return;
        setTerrain(res);
        if (!res) {
          setTerrainImg(null);
          return;
        }
        const img = new Image();
        img.onload = () => {
          if (alive) setTerrainImg(img);
        };
        img.src = res.dataUrl;
      })
      .catch(() => {
        if (alive) {
          setTerrain(null);
          setTerrainImg(null);
        }
      });
    return () => {
      alive = false;
    };
  }, [workspace, theme]);

  useEffect(() => {
    setDrafts({});
    setSelectedKey(null);
    setBaseSelectedId(null);
    setZones([]);
    setSavedZonesJson("[]");
    setSelectedZoneId(null);
    setDrawingPts([]);
    setTool("select");
    setSaveError(null);
    fittedRef.current = false;
  }, [workspace]);

  const parties = useMemo(() => data?.tables.parties ?? [], [data]);
  const placed = useMemo(
    () =>
      parties
        .map((p) => ({ party: p, coords: coordsOf(p.fields.find((f) => f.name === "initial_coordinates")) }))
        .filter((x): x is { party: TableRecord; coords: [number, number] } => x.coords !== null),
    [parties],
  );
  const unplaced = useMemo(
    () => parties.filter((p) => !placed.some((x) => x.party === p)),
    [parties, placed],
  );

  const effectiveCoords = useCallback(
    (party: TableRecord): [number, number] | null => {
      const key = partyKey(party);
      const draft = drafts[key];
      if (draft) return draft;
      return coordsOf(party.fields.find((f) => f.name === "initial_coordinates"));
    },
    [drafts],
  );

  const selected: TableRecord | null =
    parties.find((p) => partyKey(p) === selectedKey) ?? null;
  const selectedZone: MapZone | null =
    zones.find((z) => z.id === selectedZoneId) ?? null;

  const isDecompileProject = useMemo(
    () => parties.some((r) => r.mode === "decompile"),
    [parties],
  );

  // Live spatial analytics: which Native settlements & Project parties sit inside the selected zone?
  const zoneAnalytics = useMemo(() => {
    if (!selectedZone) return null;
    if (selectedZone.kind === "route") {
      return {
        kind: "route" as const,
        length: routeLength(selectedZone.points, selectedZone.looping),
        segments: Math.max(0, selectedZone.points.length - 1 + (selectedZone.looping && selectedZone.points.length >= 3 ? 1 : 0)),
        inside: [] as Array<{ id: string; name: string; x: number; y: number; source: "native" | "project" }>,
        area: 0,
      };
    }
    const contains = (px: number, py: number): boolean => {
      if (selectedZone.kind === "circle" && selectedZone.points.length >= 1) {
        const [cx, cy] = selectedZone.points[0]!;
        return Math.hypot(px - cx, py - cy) <= selectedZone.radius;
      }
      if (selectedZone.kind === "polygon" && selectedZone.points.length >= 3) {
        return pointInPolygon(px, py, selectedZone.points);
      }
      return false;
    };
    const inside: Array<{ id: string; name: string; x: number; y: number; source: "native" | "project" }> = [];
    for (const { party, coords } of placed) {
      const c = drafts[partyKey(party)] ?? coords;
      if (contains(c[0], c[1])) {
        inside.push({ id: party.id, name: displayName(party), x: c[0], y: c[1], source: "project" });
      }
    }
    for (const bp of visibleBaseParties) {
      if (contains(bp.x, bp.y)) {
        inside.push({ id: bp.id, name: bp.name, x: bp.x, y: bp.y, source: "native" });
      }
    }
    const area =
      selectedZone.kind === "circle"
        ? Math.PI * selectedZone.radius * selectedZone.radius
        : polygonArea(selectedZone.points);
    return {
      kind: selectedZone.kind,
      length: 0,
      segments: 0,
      inside,
      area,
    };
  }, [selectedZone, placed, drafts, visibleBaseParties]);

  const project3DPins = useMemo(
    () =>
      placed.map(({ party, coords }) => {
        const c = drafts[partyKey(party)] ?? coords;
        return { id: party.id, label: displayName(party), x: c[0], y: c[1], kind: party.kind };
      }),
    [placed, drafts],
  );

  const dirtyParties = useMemo(
    () =>
      parties.filter((p) => {
        const draft = drafts[partyKey(p)];
        if (!draft) return false;
        const orig = coordsOf(p.fields.find((f) => f.name === "initial_coordinates"));
        return !orig || Math.abs(orig[0] - draft[0]) > 0.0005 || Math.abs(orig[1] - draft[1]) > 0.0005;
      }),
    [parties, drafts],
  );

  const totalDirtyCount = dirtyParties.length + (zonesDirty ? 1 : 0);

  // Scoped exit guard: only prompts when closing this Map tab or closing the whole window.
  const dirtyTotalRef = useRef(totalDirtyCount);
  dirtyTotalRef.current = totalDirtyCount;
  const panelId = props.api.id;
  useEffect(() => {
    const unregister = registerGuard(async (reason, targetPanelId) => {
      if (dirtyTotalRef.current === 0) return true;
      if (reason === "tab-close" && targetPanelId !== panelId) return true;
      if (reason === "photo-exit" || reason === "panel-open") return true;
      return dialogs.confirm(
        "Haritada kaydedilmemiş konum veya bölge değişiklikleri var.\nDevam edilirse bu değişiklikler silinecek. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard, panelId]);

  const commitDrawing = useCallback(() => {
    if (tool === "polygon" && drawingPts.length >= 3) {
      const id = nextUniqueZoneId("polygon", zones);
      const next: MapZone = {
        id,
        label: id,
        kind: "polygon",
        color: ZONE_COLORS[zones.length % ZONE_COLORS.length]!,
        points: drawingPts.map(([x, y]) => [round2(x), round2(y)]),
        radius: 0,
        looping: false,
        notes: "",
      };
      setZones((prev) => [...prev, next]);
      setSelectedZoneId(id);
      setSelectedKey(null);
      setBaseSelectedId(null);
      setInspectorTab("zones");
      setDrawingPts([]);
      setTool("select");
      setShowZones(true);
    } else if (tool === "route" && drawingPts.length >= 2) {
      const id = nextUniqueZoneId("route", zones);
      const next: MapZone = {
        id,
        label: id,
        kind: "route",
        color: ZONE_COLORS[zones.length % ZONE_COLORS.length]!,
        points: drawingPts.map(([x, y]) => [round2(x), round2(y)]),
        radius: 0,
        looping: true,
        notes: "",
      };
      setZones((prev) => [...prev, next]);
      setSelectedZoneId(id);
      setSelectedKey(null);
      setBaseSelectedId(null);
      setInspectorTab("zones");
      setDrawingPts([]);
      setTool("select");
      setShowZones(true);
    }
  }, [tool, drawingPts, zones]);

  // Keyboard shortcuts for active drawing (Enter = finish, Esc = cancel, Backspace = undo vertex)
  useEffect(() => {
    if (tool === "select") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setDrawingPts([]);
        setTool("select");
      } else if (e.key === "Enter") {
        e.preventDefault();
        commitDrawing();
      } else if (e.key === "Backspace" && drawingPts.length > 0) {
        e.preventDefault();
        setDrawingPts((pts) => pts.slice(0, -1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tool, drawingPts.length, commitDrawing]);

  const fitAll = useCallback(() => {
    if (size.w === 0) return;
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    const eat = (x: number, y: number) => {
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    };
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (c) eat(c[0], c[1]);
    }
    if ((!Number.isFinite(minX) || placed.length < 3) && showBase && visibleBaseParties.length > 0) {
      for (const b of visibleBaseParties) eat(b.x, b.y);
    } else if (!Number.isFinite(minX) && terrain) {
      eat(terrain.minX, terrain.minY);
      eat(terrain.maxX, terrain.maxY);
    }
    if (!Number.isFinite(minX)) return;
    const spanX = Math.max(10, maxX - minX);
    const spanY = Math.max(10, maxY - minY);
    const scale = Math.min(size.w / (spanX * 1.12), size.h / (spanY * 1.12));
    setView({
      cx: (minX + maxX) / 2,
      cy: (minY + maxY) / 2,
      scale: Math.max(0.1, Math.min(40, scale)),
    });
  }, [placed, effectiveCoords, visibleBaseParties, showBase, terrain, size]);

  useEffect(() => {
    if (fittedRef.current || size.w === 0) return;
    if (placed.length === 0 && visibleBaseParties.length === 0 && !terrain) return;
    fittedRef.current = true;
    fitAll();
  }, [placed, visibleBaseParties, terrain, size, fitAll]);

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      const w = el.clientWidth;
      const h = el.clientHeight;
      setSize((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [data]);

  const toScreen = useCallback(
    (x: number, y: number): [number, number] => [
      (x - view.cx) * view.scale + size.w / 2,
      size.h / 2 - (y - view.cy) * view.scale,
    ],
    [view, size],
  );
  const toWorld = useCallback(
    (sx: number, sy: number): [number, number] => [
      (sx - size.w / 2) / view.scale + view.cx,
      view.cy - (sy - size.h / 2) / view.scale,
    ],
    [view, size],
  );

  // --- canvas rendering -------------------------------------------------------
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || size.w === 0) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(size.w * dpr) || canvas.height !== Math.round(size.h * dpr)) {
      canvas.width = Math.round(size.w * dpr);
      canvas.height = Math.round(size.h * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cs = getComputedStyle(document.documentElement);
    const bg = cs.getPropertyValue("--bg").trim() || "#1e1e1e";
    const border = cs.getPropertyValue("--border").trim() || "#333";
    const muted = cs.getPropertyValue("--muted").trim() || "#888";
    const textStrong = cs.getPropertyValue("--text-strong").trim() || "#eee";
    const accent = cs.getPropertyValue("--accent").trim() || "#4db3ff";

    const oceanBg = theme === "dark" ? "#0d1520" : theme === "warband" ? "#b4bda9" : "#9ab6d0";
    ctx.fillStyle = showTerrain && terrainImg ? oceanBg : bg;
    ctx.fillRect(0, 0, size.w, size.h);

    if (showTerrain && terrain && terrainImg) {
      const [tx0, ty0] = toScreen(terrain.minX, terrain.maxY);
      const [tx1, ty1] = toScreen(terrain.maxX, terrain.minY);
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(terrainImg, tx0, ty0, tx1 - tx0, ty1 - ty0);
    }

    if (showGrid || !terrainImg || !showTerrain) {
      const [wx0, wy1] = toWorld(0, 0);
      const [wx1, wy0] = toWorld(size.w, size.h);
      const rawStep = 120 / Math.max(view.scale, 1e-6);
      const magnitude = 10 ** Math.floor(Math.log10(rawStep));
      const ratio = rawStep / magnitude;
      const step = magnitude * (ratio >= 5 ? 5 : ratio >= 2 ? 2 : 1);
      for (let gx = Math.ceil(wx0 / step) * step; gx <= wx1; gx += step) {
        const [sx] = toScreen(gx, 0);
        ctx.strokeStyle = border;
        ctx.globalAlpha = gx === 0 ? 0.45 : 0.22;
        ctx.beginPath();
        ctx.moveTo(sx, 0);
        ctx.lineTo(sx, size.h);
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
      for (let gy = Math.ceil(wy0 / step) * step; gy <= wy1; gy += step) {
        const [, sy] = toScreen(0, gy);
        ctx.strokeStyle = border;
        ctx.globalAlpha = gy === 0 ? 0.45 : 0.22;
        ctx.beginPath();
        ctx.moveTo(0, sy);
        ctx.lineTo(size.w, sy);
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
    }

    const needle = filter.trim().toLowerCase();

    // --- Spatial zones & patrol routes layer (under pins so pins remain easy to click) ---
    if (showZones) {
      for (const z of zones) {
        const isSel = z.id === selectedZoneId;
        const matchZone =
          needle !== "" &&
          (z.id.toLowerCase().includes(needle) || z.label.toLowerCase().includes(needle));
        const alphaBase = needle !== "" && !matchZone && !isSel ? 0.16 : 1;

        ctx.save();
        if (z.kind === "polygon" && z.points.length >= 3) {
          ctx.beginPath();
          z.points.forEach(([x, y], idx) => {
            const [sx, sy] = toScreen(x, y);
            if (idx === 0) ctx.moveTo(sx, sy);
            else ctx.lineTo(sx, sy);
          });
          ctx.closePath();
          ctx.fillStyle = z.color;
          ctx.globalAlpha = (isSel ? 0.28 : 0.17) * alphaBase;
          ctx.fill();
          ctx.strokeStyle = z.color;
          ctx.globalAlpha = (isSel ? 0.98 : 0.78) * alphaBase;
          ctx.lineWidth = isSel ? 2.2 : 1.5;
          ctx.stroke();
          if (isSel) {
            ctx.globalAlpha = 1;
            for (const [x, y] of z.points) {
              const [sx, sy] = toScreen(x, y);
              ctx.beginPath();
              ctx.arc(sx, sy, 4.5, 0, Math.PI * 2);
              ctx.fillStyle = "#ffffff";
              ctx.fill();
              ctx.strokeStyle = z.color;
              ctx.lineWidth = 2;
              ctx.stroke();
            }
          }
        } else if (z.kind === "circle" && z.points.length >= 1) {
          const [cx, cy] = z.points[0]!;
          const [sx, sy] = toScreen(cx, cy);
          const sr = Math.max(3, z.radius * view.scale);
          ctx.beginPath();
          ctx.arc(sx, sy, sr, 0, Math.PI * 2);
          ctx.fillStyle = z.color;
          ctx.globalAlpha = (isSel ? 0.26 : 0.15) * alphaBase;
          ctx.fill();
          ctx.strokeStyle = z.color;
          ctx.globalAlpha = (isSel ? 0.98 : 0.78) * alphaBase;
          ctx.lineWidth = isSel ? 2.2 : 1.5;
          ctx.stroke();
          if (isSel) {
            // Center & right-edge resize handle
            ctx.globalAlpha = 1;
            ctx.beginPath();
            ctx.arc(sx, sy, 4, 0, Math.PI * 2);
            ctx.fillStyle = z.color;
            ctx.fill();
            ctx.beginPath();
            ctx.arc(sx + sr, sy, 5, 0, Math.PI * 2);
            ctx.fillStyle = "#ffffff";
            ctx.fill();
            ctx.strokeStyle = z.color;
            ctx.lineWidth = 2;
            ctx.stroke();
          }
        } else if (z.kind === "route" && z.points.length >= 2) {
          ctx.beginPath();
          z.points.forEach(([x, y], idx) => {
            const [sx, sy] = toScreen(x, y);
            if (idx === 0) ctx.moveTo(sx, sy);
            else ctx.lineTo(sx, sy);
          });
          if (z.looping) ctx.closePath();
          ctx.strokeStyle = z.color;
          ctx.globalAlpha = (isSel ? 0.98 : 0.82) * alphaBase;
          ctx.lineWidth = isSel ? 2.6 : 2;
          ctx.setLineDash(z.looping ? [7, 4] : []);
          ctx.stroke();
          ctx.setLineDash([]);

          // Directional midpoint chevrons + waypoint nodes
          const segCount = z.looping ? z.points.length : z.points.length - 1;
          for (let i = 0; i < segCount; i++) {
            const a = z.points[i]!;
            const b = z.points[(i + 1) % z.points.length]!;
            const [ax, ay] = toScreen(a[0], a[1]);
            const [bx, by] = toScreen(b[0], b[1]);
            const dx = bx - ax;
            const dy = by - ay;
            if (Math.hypot(dx, dy) > 26) {
              const mx = (ax + bx) / 2;
              const my = (ay + by) / 2;
              const ang = Math.atan2(dy, dx);
              ctx.beginPath();
              ctx.moveTo(mx + Math.cos(ang) * 5, my + Math.sin(ang) * 5);
              ctx.lineTo(mx + Math.cos(ang + 2.5) * 5, my + Math.sin(ang + 2.5) * 5);
              ctx.lineTo(mx + Math.cos(ang - 2.5) * 5, my + Math.sin(ang - 2.5) * 5);
              ctx.closePath();
              ctx.fillStyle = z.color;
              ctx.fill();
            }
          }
          z.points.forEach(([x, y], idx) => {
            const [sx, sy] = toScreen(x, y);
            ctx.beginPath();
            ctx.arc(sx, sy, isSel ? 6.5 : 5, 0, Math.PI * 2);
            ctx.fillStyle = isSel ? "#ffffff" : z.color;
            ctx.fill();
            ctx.strokeStyle = z.color;
            ctx.lineWidth = 1.6;
            ctx.stroke();
            ctx.fillStyle = isSel ? "#111" : "#fff";
            ctx.font = "700 9px Inter, system-ui, sans-serif";
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            ctx.fillText(String(idx + 1), sx, sy + 0.5);
          });
        }

        // Zone label at centroid
        const center = zoneCenter(z);
        if (center) {
          const [lx, ly] = toScreen(center[0], center[1]);
          ctx.globalAlpha = 0.95 * alphaBase;
          ctx.shadowColor = theme === "dark" ? "rgba(0,0,0,0.9)" : "rgba(255,255,255,0.9)";
          ctx.shadowBlur = 4;
          ctx.fillStyle = isSel ? "#ffffff" : z.color;
          ctx.font = "600 11px Inter, system-ui, sans-serif";
          ctx.textAlign = "center";
          ctx.textBaseline = "alphabetic";
          ctx.fillText(z.label || z.id, lx, ly - (z.kind === "route" ? 10 : 0));
        }
        ctx.restore();
      }
    }

    // --- Active in-progress drawing preview ---
    if (tool !== "select" && drawingPts.length > 0) {
      ctx.save();
      const previewColor = ZONE_COLORS[zones.length % ZONE_COLORS.length]!;
      ctx.strokeStyle = previewColor;
      ctx.fillStyle = previewColor;
      ctx.lineWidth = 2;
      if (tool === "circle") {
        const [cx, cy] = drawingPts[0]!;
        const [sx, sy] = toScreen(cx, cy);
        const rWorld = cursorWorld
          ? Math.max(1, Math.hypot(cursorWorld[0] - cx, cursorWorld[1] - cy))
          : 10;
        const sr = rWorld * view.scale;
        ctx.beginPath();
        ctx.arc(sx, sy, sr, 0, Math.PI * 2);
        ctx.globalAlpha = 0.2;
        ctx.fill();
        ctx.globalAlpha = 0.95;
        ctx.setLineDash([6, 4]);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.beginPath();
        ctx.arc(sx, sy, 4, 0, Math.PI * 2);
        ctx.fill();
      } else {
        ctx.beginPath();
        drawingPts.forEach(([x, y], i) => {
          const [sx, sy] = toScreen(x, y);
          if (i === 0) ctx.moveTo(sx, sy);
          else ctx.lineTo(sx, sy);
        });
        if (cursorWorld) {
          const [mx, my] = toScreen(cursorWorld[0], cursorWorld[1]);
          ctx.lineTo(mx, my);
        }
        if (tool === "polygon" && drawingPts.length >= 2) {
          const [sx0, sy0] = toScreen(drawingPts[0]![0], drawingPts[0]![1]);
          ctx.lineTo(sx0, sy0);
          ctx.globalAlpha = 0.16;
          ctx.fill();
        }
        ctx.globalAlpha = 0.95;
        ctx.setLineDash([5, 4]);
        ctx.stroke();
        ctx.setLineDash([]);
        drawingPts.forEach(([x, y], idx) => {
          const [sx, sy] = toScreen(x, y);
          ctx.beginPath();
          ctx.arc(sx, sy, idx === 0 && tool === "polygon" ? 6 : 4, 0, Math.PI * 2);
          ctx.fillStyle = "#ffffff";
          ctx.fill();
          ctx.strokeStyle = previewColor;
          ctx.stroke();
        });
      }
      ctx.restore();
    }

    const palette: Record<string, string> = {
      town: accent,
      castle: cs.getPropertyValue("--success").trim(),
      village: cs.getPropertyValue("--link").trim(),
    };
    const dirtyKeySet = new Set(dirtyParties.map((p) => partyKey(p)));

    // Native base layer: clean settlements (hidden `{!}` / `pf_disabled` dummies filtered out).
    if (showBase) {
      const projectIds = new Set(parties.map((p) => p.id));
      for (const b of visibleBaseParties) {
        if (projectIds.has(b.id)) continue;
        const [sx, sy] = toScreen(b.x, b.y);
        if (sx < -60 || sx > size.w + 60 || sy < -40 || sy > size.h + 40) continue;
        const isTown = b.id.startsWith("town_");
        const isCastle = b.id.startsWith("castle_");
        const isVillage = b.id.startsWith("village_");
        const isBaseSelected = baseSelectedId === b.id;
        const matches =
          needle !== "" &&
          (b.id.toLowerCase().includes(needle) || b.name.toLowerCase().includes(needle));
        const dimmed = needle !== "" && !matches && !isBaseSelected;
        ctx.globalAlpha = dimmed ? 0.14 : isTown ? 0.92 : isCastle ? 0.7 : isVillage ? 0.45 : 0.35;
        ctx.beginPath();
        const r = isBaseSelected ? 6 : isTown ? 4.5 : isCastle ? 3.2 : 2.3;
        ctx.arc(sx, sy, r, 0, Math.PI * 2);
        ctx.fillStyle = isTown ? "#eab308" : isCastle ? "#94a3b8" : isVillage ? "#64748b" : muted;
        ctx.fill();
        ctx.globalAlpha = 1;
        if (isBaseSelected) {
          ctx.beginPath();
          ctx.arc(sx, sy, 10, 0, Math.PI * 2);
          ctx.strokeStyle = accent;
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }
        const showLabel =
          isBaseSelected ||
          matches ||
          (isTown && !dimmed && view.scale >= 1.6) ||
          (isCastle && !dimmed && view.scale >= 5.5) ||
          (!isTown && !isCastle && !dimmed && view.scale >= 11);
        if (showLabel) {
          ctx.save();
          ctx.shadowColor = theme === "dark" ? "rgba(0,0,0,0.9)" : "rgba(255,255,255,0.85)";
          ctx.shadowBlur = 3;
          ctx.fillStyle = isBaseSelected
            ? textStrong
            : isTown
              ? theme === "dark"
                ? "#f4f4f8"
                : "#111827"
              : muted;
          ctx.font = isTown
            ? "600 11px Inter, system-ui, sans-serif"
            : "10.5px Inter, system-ui, sans-serif";
          ctx.textAlign = "center";
          ctx.fillText(b.name, sx, sy + (isTown ? 15 : 13));
          ctx.restore();
        }
      }
    }

    // Project parties layer
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (!c) continue;
      const [sx, sy] = toScreen(c[0], c[1]);
      if (sx < -40 || sx > size.w + 40 || sy < -40 || sy > size.h + 40) continue;
      const isSelected = selected !== null && partyKey(selected) === partyKey(party);
      const dimmed =
        needle !== "" &&
        !party.id.toLowerCase().includes(needle) &&
        !displayName(party).toLowerCase().includes(needle);
      const isDirty = dirtyKeySet.has(partyKey(party));
      ctx.globalAlpha = dimmed ? 0.25 : 1;
      ctx.beginPath();
      ctx.arc(sx, sy, isSelected ? 7.5 : 5.5, 0, Math.PI * 2);
      ctx.fillStyle = palette[party.kind] || accent;
      ctx.fill();
      ctx.strokeStyle = isSelected ? "#ffffff" : "rgba(0,0,0,0.65)";
      ctx.lineWidth = isSelected ? 2.2 : 1.3;
      ctx.stroke();
      if (isDirty) {
        ctx.beginPath();
        ctx.arc(sx + 6, sy - 6, 3, 0, Math.PI * 2);
        ctx.fillStyle = "#f59e0b";
        ctx.fill();
      }
      ctx.save();
      ctx.shadowColor = theme === "dark" ? "rgba(0,0,0,0.9)" : "rgba(255,255,255,0.9)";
      ctx.shadowBlur = 3;
      ctx.fillStyle = textStrong;
      ctx.font = "600 11.5px Inter, system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(displayName(party), sx, sy + 18);
      ctx.restore();
      ctx.globalAlpha = 1;
    }
  }, [
    size,
    view,
    theme,
    placed,
    effectiveCoords,
    selected,
    filter,
    dirtyParties,
    toScreen,
    toWorld,
    visibleBaseParties,
    showBase,
    showTerrain,
    showZones,
    showGrid,
    terrain,
    terrainImg,
    baseSelectedId,
    parties,
    zones,
    selectedZoneId,
    tool,
    drawingPts,
    cursorWorld,
  ]);

  // --- pointer interaction ----------------------------------------------------
  const canvasPos = (e: ReactPointerEvent<HTMLCanvasElement>): [number, number] => {
    const r = e.currentTarget.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const hitParty = (sx: number, sy: number): TableRecord | null => {
    let best: TableRecord | null = null;
    let bestDist = 14 * 14;
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (!c) continue;
      const [px, py] = toScreen(c[0], c[1]);
      const d = (px - sx) ** 2 + (py - sy) ** 2;
      if (d < bestDist) {
        bestDist = d;
        best = party;
      }
    }
    return best;
  };

  const hitBaseParty = (sx: number, sy: number): NativeParty | null => {
    if (!showBase) return null;
    const projectIds = new Set(parties.map((p) => p.id));
    let best: NativeParty | null = null;
    let bestDist = 11 * 11;
    for (const b of visibleBaseParties) {
      if (projectIds.has(b.id)) continue;
      const [px, py] = toScreen(b.x, b.y);
      const d = (px - sx) ** 2 + (py - sy) ** 2;
      if (d < bestDist) {
        bestDist = d;
        best = b;
      }
    }
    return best;
  };

  const hitZone = (sx: number, sy: number): MapZone | null => {
    if (!showZones) return null;
    const [wx, wy] = toWorld(sx, sy);
    // Check routes first (thin lines), then circles, then polygons (topmost last wins)
    for (let i = zones.length - 1; i >= 0; i--) {
      const z = zones[i]!;
      if (z.kind === "route" && z.points.length >= 2) {
        const segCount = z.looping ? z.points.length : z.points.length - 1;
        for (let s = 0; s < segCount; s++) {
          const [ax, ay] = toScreen(z.points[s]![0], z.points[s]![1]);
          const [bx, by] = toScreen(
            z.points[(s + 1) % z.points.length]![0],
            z.points[(s + 1) % z.points.length]![1],
          );
          if (distToSegmentSq(sx, sy, ax, ay, bx, by) <= 10 * 10) return z;
        }
      } else if (z.kind === "circle" && z.points.length >= 1) {
        const [cx, cy] = z.points[0]!;
        if (Math.hypot(wx - cx, wy - cy) <= z.radius) return z;
      } else if (z.kind === "polygon" && z.points.length >= 3) {
        if (pointInPolygon(wx, wy, z.points)) return z;
      }
    }
    return null;
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const [sx, sy] = canvasPos(e);
    const [wx, wy] = toWorld(sx, sy);

    // Middle button or Alt+left always pans, even while drawing!
    if (e.button === 1 || (e.button === 0 && e.altKey)) {
      e.currentTarget.setPointerCapture(e.pointerId);
      dragRef.current = {
        pointerId: e.pointerId,
        kind: "pan",
        startX: sx,
        startY: sy,
        baseCx: view.cx,
        baseCy: view.cy,
      };
      return;
    }

    if (e.button !== 0) return;

    // Drawing modes
    if (tool === "place") {
      setPendingPlace([round2(wx), round2(wy)]);
      setNewPartyId(`yerlesim_${placed.length + 1}`);
      setNewPartyName("");
      setTool("select");
      return;
    }
    if (tool === "polygon") {
      if (drawingPts.length >= 3) {
        const [sx0, sy0] = toScreen(drawingPts[0]![0], drawingPts[0]![1]);
        if (Math.hypot(sx - sx0, sy - sy0) <= 12) {
          commitDrawing();
          return;
        }
      }
      setDrawingPts((pts) => [...pts, [round2(wx), round2(wy)]]);
      return;
    }
    if (tool === "route") {
      setDrawingPts((pts) => [...pts, [round2(wx), round2(wy)]]);
      return;
    }
    if (tool === "circle") {
      if (drawingPts.length === 0) {
        setDrawingPts([[round2(wx), round2(wy)]]);
      } else {
        const [cx, cy] = drawingPts[0]!;
        const r = Math.max(1, round2(Math.hypot(wx - cx, wy - cy)));
        const id = nextUniqueZoneId("circle", zones);
        const next: MapZone = {
          id,
          label: id,
          kind: "circle",
          color: ZONE_COLORS[zones.length % ZONE_COLORS.length]!,
          points: [[cx, cy]],
          radius: r,
          looping: false,
          notes: "",
        };
        setZones((prev) => [...prev, next]);
        setSelectedZoneId(id);
        setSelectedKey(null);
        setBaseSelectedId(null);
        setInspectorTab("zones");
        setDrawingPts([]);
        setTool("select");
        setShowZones(true);
      }
      return;
    }

    // Select mode: first check active selected zone vertex / circle-radius handle
    if (showZones && selectedZone) {
      if (selectedZone.kind === "circle" && selectedZone.points.length >= 1) {
        const [cx, cy] = selectedZone.points[0]!;
        const [csx, csy] = toScreen(cx, cy);
        const sr = selectedZone.radius * view.scale;
        if (Math.hypot(sx - (csx + sr), sy - csy) <= 11) {
          e.currentTarget.setPointerCapture(e.pointerId);
          dragRef.current = { pointerId: e.pointerId, kind: "circle-radius", zoneId: selectedZone.id };
          return;
        }
      }
      for (let i = 0; i < selectedZone.points.length; i++) {
        const [vx, vy] = toScreen(selectedZone.points[i]![0], selectedZone.points[i]![1]);
        if (Math.hypot(sx - vx, sy - vy) <= 10) {
          e.currentTarget.setPointerCapture(e.pointerId);
          dragRef.current = {
            pointerId: e.pointerId,
            kind: "zone-vertex",
            zoneId: selectedZone.id,
            index: i,
          };
          return;
        }
      }
    }

    // Next check project parties
    const hit = hitParty(sx, sy);
    if (hit) {
      const key = partyKey(hit);
      setBaseSelectedId(null);
      setSelectedZoneId(null);
      setSelectedKey(key);
      setInspectorTab("parties");
      if (hit.mode !== "decompile") {
        const c = effectiveCoords(hit);
        if (c) {
          e.currentTarget.setPointerCapture(e.pointerId);
          dragRef.current = {
            pointerId: e.pointerId,
            kind: "node",
            key,
            offX: c[0] - wx,
            offY: c[1] - wy,
          };
        }
      }
      return;
    }

    // Next check Native settlements
    const baseHit = hitBaseParty(sx, sy);
    if (baseHit) {
      setSelectedKey(null);
      setSelectedZoneId(null);
      setBaseSelectedId(baseHit.id);
      setInspectorTab("parties");
      return;
    }

    // Next check zones/routes body click
    const zHit = hitZone(sx, sy);
    if (zHit) {
      setSelectedKey(null);
      setBaseSelectedId(null);
      setSelectedZoneId(zHit.id);
      setInspectorTab("zones");
      return;
    }

    // Empty canvas -> pan
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      pointerId: e.pointerId,
      kind: "pan",
      startX: sx,
      startY: sy,
      baseCx: view.cx,
      baseCy: view.cy,
    };
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const [sx, sy] = canvasPos(e);
    const [wx, wy] = toWorld(sx, sy);
    setCursorWorld([round2(wx), round2(wy)]);

    const drag = dragRef.current;
    if (!drag || drag.pointerId !== e.pointerId) return;
    if (drag.kind === "pan") {
      setView((v) => ({
        ...v,
        cx: drag.baseCx - (sx - drag.startX) / v.scale,
        cy: drag.baseCy + (sy - drag.startY) / v.scale,
      }));
    } else if (drag.kind === "node") {
      const x = round2(wx + drag.offX);
      const y = round2(wy + drag.offY);
      setDrafts((prev) => ({ ...prev, [drag.key]: [x, y] }));
    } else if (drag.kind === "zone-vertex") {
      const nx = round2(wx);
      const ny = round2(wy);
      setZones((prev) =>
        prev.map((z) => {
          if (z.id !== drag.zoneId) return z;
          const pts = z.points.map((p, idx) => (idx === drag.index ? ([nx, ny] as [number, number]) : p));
          return { ...z, points: pts };
        }),
      );
    } else if (drag.kind === "circle-radius") {
      setZones((prev) =>
        prev.map((z) => {
          if (z.id !== drag.zoneId || z.points.length === 0) return z;
          const [cx, cy] = z.points[0]!;
          return { ...z, radius: Math.max(0.5, round2(Math.hypot(wx - cx, wy - cy))) };
        }),
      );
    }
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (dragRef.current?.pointerId === e.pointerId) dragRef.current = null;
  };

  const onWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    const [sx, sy] = canvasPos(e as unknown as ReactPointerEvent<HTMLCanvasElement>);
    const [wxBefore, wyBefore] = toWorld(sx, sy);
    setView((v) => {
      const scale = Math.min(40, Math.max(0.05, v.scale * Math.exp(-e.deltaY * 0.0012)));
      const cx = wxBefore - (sx - size.w / 2) / scale;
      const cy = wyBefore + (sy - size.h / 2) / scale;
      return { cx, cy, scale };
    });
  };

  // --- save & export (serialized so Save and Export never race on map_zones.json) ---
  const saveAll = async () => {
    if (!workspace || saving || exporting || totalDirtyCount === 0) return;
    const wsAtStart = workspace;
    const zonesSnapshot = zones;
    const shouldSaveZones = zonesDirty;
    setSaving(true);
    setSaveError(null);
    const failures: string[] = [];
    const submitted = new Map<string, [number, number]>();
    let savedParties = 0;

    for (const party of dirtyParties) {
      if (party.mode === "decompile") {
        failures.push(`${party.id}: decompile çıktısı düzenlenemez`);
        continue;
      }
      const draft = drafts[partyKey(party)];
      if (!draft) continue;
      try {
        await api.tableSaveRecordFields(wsAtStart, party.file, party.mode, party.kind, party.id, [
          {
            name: "initial_coordinates",
            text: `(${fmtMilli(Math.round(draft[0] * 1000))}, ${fmtMilli(Math.round(draft[1] * 1000))})`,
          },
        ]);
        submitted.set(partyKey(party), draft);
        savedParties += 1;
      } catch (e: unknown) {
        failures.push(`${party.id}: ${e instanceof Error ? e.message : String(e)}`);
      }
    }

    let savedZonesOk = false;
    if (shouldSaveZones && workspaceRef.current === wsAtStart) {
      try {
        const res = await api.mapZonesSave(wsAtStart, { version: 1, zones: zonesSnapshot });
        if (workspaceRef.current === wsAtStart) {
          setSavedZonesJson(JSON.stringify(res.zones));
          savedZonesOk = true;
        }
      } catch (e: unknown) {
        failures.push(`Bölgeler: ${e instanceof Error ? e.message : String(e)}`);
      }
    }

    setSaving(false);
    if (savedParties > 0) pushConsole(`✔ Harita: ${savedParties} parti konumu kaydedildi`);
    if (savedZonesOk) pushConsole(`✔ Harita: ${zonesSnapshot.length} bölge/rota kaydedildi (.uw-studio/map_zones.json)`);
    if (failures.length > 0 && workspaceRef.current === wsAtStart) setSaveError(failures.join("\n"));

    // Reload ONLY parties after a party write so rejected or concurrent zone edits stay intact.
    if (savedParties > 0 && workspaceRef.current === wsAtStart) {
      const ok = await load({ includeZones: false });
      if (ok && workspaceRef.current === wsAtStart) {
        setDrafts((prev) => {
          const next = { ...prev };
          for (const [key, sent] of submitted) {
            const cur = next[key];
            if (cur && Math.abs(cur[0] - sent[0]) < 0.0005 && Math.abs(cur[1] - sent[1]) < 0.0005) {
              delete next[key];
            }
          }
          return next;
        });
      }
    }
  };

  const exportUwZones = async (openAfter: boolean) => {
    if (!workspace || exporting || saving) return;
    const wsAtStart = workspace;
    const zonesSnapshot = zones;
    setExporting(true);
    setSaveError(null);
    try {
      const res = await api.mapZonesExportUw(wsAtStart, "lib/map_zones.uw", {
        version: 1,
        zones: zonesSnapshot,
      });
      if (workspaceRef.current !== wsAtStart) return;
      setSavedZonesJson(JSON.stringify(zonesSnapshot));
      pushConsole(`✔ Harita UW kodu üretildi: lib/map_zones.uw (${res.zoneCount} katman, ${res.lines} satır)`);
      if (openAfter) {
        openEditor(res.path, 1);
      }
    } catch (e: unknown) {
      if (workspaceRef.current !== wsAtStart) return;
      const msg = e instanceof Error ? e.message : String(e);
      setSaveError(msg);
      pushConsole(`✖ Harita UW kodu üretilemedi: ${msg}`);
    } finally {
      setExporting(false);
    }
  };

  const updateSelectedZone = (patch: Partial<MapZone>) => {
    if (!selectedZoneId) return;
    setZones((prev) =>
      prev.map((z) => {
        if (z.id !== selectedZoneId) return z;
        const next = { ...z, ...patch };
        return next;
      }),
    );
    if (patch.id && patch.id !== selectedZoneId) {
      setSelectedZoneId(patch.id);
    }
  };

  const deleteSelectedZone = () => {
    if (!selectedZoneId) return;
    setZones((prev) => prev.filter((z) => z.id !== selectedZoneId));
    setSelectedZoneId(null);
  };

  const handleOverrideNativeParty = async (np: NativeParty) => {
    if (!workspace || authoringBusy) return;
    setAuthoringBusy(true);
    setSaveError(null);
    try {
      const res = await api.mapUpsertPartyUw(
        workspace,
        "override",
        np.id,
        null,
        null,
        round2(np.x),
        round2(np.y),
      );
      pushConsole(`Harita: ${res.path}:${res.line} -> override party.${res.id} eklendi`);
      await load({ includeZones: false });
      setBaseSelectedId(null);
    } catch (e) {
      setSaveError(String(e));
    } finally {
      setAuthoringBusy(false);
    }
  };

  const handleCreatePlacedParty = async () => {
    if (!workspace || !pendingPlace || authoringBusy) return;
    const cleanedId = newPartyId.trim().toLowerCase().replace(/[^a-z0-9_]/g, "");
    if (!isValidUwIdent(cleanedId)) {
      setSaveError("Geçersiz kimlik: yalnız küçük harf (a-z), rakam ve '_' kullanın.");
      return;
    }
    setAuthoringBusy(true);
    setSaveError(null);
    try {
      const res = await api.mapUpsertPartyUw(
        workspace,
        "new",
        cleanedId,
        newPartyName.trim() || cleanedId,
        newPartyTpl,
        pendingPlace[0],
        pendingPlace[1],
      );
      pushConsole(`Harita: ${res.path}:${res.line} -> new party.${res.id} like ${newPartyTpl} oluşturuldu`);
      setPendingPlace(null);
      await load({ includeZones: false });
      setInspectorTab("parties");
    } catch (e) {
      setSaveError(String(e));
    } finally {
      setAuthoringBusy(false);
    }
  };

  const selectedCoords = selected ? effectiveCoords(selected) : null;
  const baseSelectedParty: NativeParty | null =
    visibleBaseParties.find((b) => b.id === baseSelectedId) ?? null;
  const needle = filter.trim().toLowerCase();
  const listedParties = needle
    ? parties.filter(
        (p) =>
          p.id.toLowerCase().includes(needle) ||
          displayName(p).toLowerCase().includes(needle),
      )
    : parties;
  const listedZones = needle
    ? zones.filter(
        (z) =>
          z.id.toLowerCase().includes(needle) ||
          z.label.toLowerCase().includes(needle),
      )
    : zones;

  const hudBar: CSSProperties = {
    background:
      theme === "dark"
        ? "rgba(20, 20, 26, 0.92)"
        : theme === "warband"
          ? "rgba(239, 231, 213, 0.95)"
          : "rgba(248, 249, 251, 0.94)",
    border: "1px solid var(--border-strong)",
    borderRadius: "var(--radius-control)",
  };

  return (
    <div className="uw-panel">
      {!inTauri ? (
        <CenterNote icon="info" title="Harita editörü masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Parti konumları ve harita bölgeleri açık projeden okunur."
        />
      ) : loading && !data ? (
        <CenterNote icon="info" title="Harita verileri okunuyor..." />
      ) : error && !data ? (
        <CenterNote icon="error" title="Partiler okunamadı." body={error} />
      ) : !data ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <div className="uw-split">
          {/* Full-bleed strategic map canvas (2D Canvas or Three.js 3D Calradia Terrain) */}
          <div ref={wrapRef} style={{ flex: 1, minWidth: 0, position: "relative", overflow: "hidden" }}>
            <canvas
              ref={canvasRef}
              style={{
                width: size.w || "100%",
                height: size.h || "100%",
                display: viewMode === "2d" ? "block" : "none",
                touchAction: "none",
                cursor: tool === "select" ? "default" : "crosshair",
              }}
              onPointerDown={onPointerDown}
              onPointerMove={onPointerMove}
              onPointerUp={onPointerUp}
              onPointerCancel={onPointerUp}
              onDoubleClick={() => {
                if (tool === "polygon" || tool === "route") commitDrawing();
              }}
              onWheel={onWheel}
            />

            {viewMode === "3d" && (
              <MapTerrain3D
                workspace={workspace}
                dark={theme === "dark"}
                nativeParties={visibleBaseParties}
                projectPins={project3DPins}
                zones={zones}
                showBase={showBase}
                showZones={showZones}
                hudStyle={hudBar}
                onSelectNativeParty={(id) => {
                  setSelectedKey(null);
                  setBaseSelectedId(id);
                  setInspectorTab("parties");
                }}
                onSelectProjectParty={(id) => {
                  const found = placed.find((item) => item.party.id === id);
                  if (found) {
                    setBaseSelectedId(null);
                    setSelectedKey(partyKey(found.party));
                    setInspectorTab("parties");
                  }
                }}
              />
            )}

            {/* Top-left floating tools + search + layer HUD */}
            <div
              style={{
                ...hudBar,
                position: "absolute",
                top: 10,
                left: 10,
                display: "flex",
                alignItems: "center",
                flexWrap: "wrap",
                gap: 5,
                padding: "4px 6px",
                maxWidth: "calc(100% - 290px)",
              }}
            >
              <div className="uw-search" style={{ width: 170, height: 24 }}>
                <Search size={12} color="var(--faint)" style={{ flexShrink: 0 }} />
                <input
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  placeholder="Şehir, parti, bölge..."
                />
              </div>

              <span style={{ width: 1, height: 16, background: "var(--border)" }} />

              <button
                type="button"
                className={`uw-pill ${viewMode === "3d" ? "active" : ""}`}
                aria-pressed={viewMode === "3d"}
                onClick={() => setViewMode((m) => (m === "2d" ? "3d" : "2d"))}
                title="Gerçek Warband map.txt 3B arazi görünümünü aç/kapat"
                style={{ height: 24, fontSize: 11.5, display: "inline-flex", alignItems: "center", gap: 4 }}
              >
                <Box size={12} />
                {viewMode === "3d" ? "3B Arazi" : "3B"}
              </button>

              <span style={{ width: 1, height: 16, background: "var(--border)" }} />

              {viewMode === "2d" &&
                (
                  [
                    { id: "select", label: "Seç", Icon: MousePointer2, tip: "Seç ve sürükle (Alt+sürükle = kaydır)" },
                    { id: "polygon", label: "Poligon", Icon: Pentagon, tip: "Çokgen bölge çiz (çift tık / Enter bitirir)" },
                    { id: "circle", label: "Daire", Icon: Circle, tip: "Merkez + yarıçap tıkla" },
                    { id: "route", label: "Rota", Icon: Route, tip: "Devriye / kervan durakları çiz" },
                    ...(!isDecompileProject
                      ? [{ id: "place" as const, label: "+ Yerleşim", Icon: MapPinPlus, tip: "Haritaya tıklayarak yeni şehir/kale/köy ekle (features/map_parties.uw)" }]
                      : []),
                  ] as const
                ).map(({ id, label, Icon, tip }) => (
                  <button
                    key={id}
                    type="button"
                    className={`uw-pill ${tool === id ? "active" : ""}`}
                    aria-pressed={tool === id}
                    title={tip}
                    onClick={() => {
                      setTool(id);
                      setDrawingPts([]);
                      setPendingPlace(null);
                      if (id !== "select" && id !== "place") setInspectorTab("zones");
                    }}
                    style={{ height: 24, fontSize: 11.5, display: "inline-flex", alignItems: "center", gap: 4 }}
                  >
                    <Icon size={12} />
                    {label}
                  </button>
                ))}

              <span style={{ width: 1, height: 16, background: "var(--border)" }} />

              <button type="button" className="uw-btn uw-btn-sm" onClick={fitAll} title="Kalradya'yı ekrana sığdır">
                Sığdır
              </button>
              <button
                type="button"
                className={`uw-pill ${showTerrain ? "active" : ""}`}
                aria-pressed={showTerrain}
                disabled={!terrainImg}
                onClick={() => setShowTerrain((v) => !v)}
                title={terrain ? `Arazi: ${terrain.sourcePath} (${terrain.faces.toLocaleString("tr-TR")} üçgen)` : "map.txt bulunamadı"}
                style={{ height: 24, fontSize: 11.5 }}
              >
                Arazi
              </button>
              <button
                type="button"
                className={`uw-pill ${showBase ? "active" : ""}`}
                aria-pressed={showBase}
                disabled={visibleBaseParties.length === 0}
                onClick={() => setShowBase((v) => !v)}
                style={{ height: 24, fontSize: 11.5 }}
              >
                Yerleşimler ({visibleBaseParties.length})
              </button>
              <button
                type="button"
                className={`uw-pill ${showZones ? "active" : ""}`}
                aria-pressed={showZones}
                onClick={() => setShowZones((v) => !v)}
                style={{ height: 24, fontSize: 11.5 }}
              >
                Bölgeler ({zones.length})
              </button>
              <button
                type="button"
                className={`uw-pill ${showGrid ? "active" : ""}`}
                aria-pressed={showGrid}
                onClick={() => setShowGrid((v) => !v)}
                style={{ height: 24, fontSize: 11.5 }}
              >
                Izgara
              </button>
              {hiddenSystemCount > 0 && (
                <button
                  type="button"
                  className={`uw-pill ${showSystem ? "active" : ""}`}
                  aria-pressed={showSystem}
                  onClick={() => setShowSystem((v) => !v)}
                  title="Gizli {!} / pf_disabled Native motor kuklalarını göster"
                  style={{ height: 24, fontSize: 11 }}
                >
                  Sistem ({hiddenSystemCount})
                </button>
              )}
            </div>

            {/* Active drawing / placement status banner */}
            {viewMode === "2d" && tool !== "select" && (
              <div
                style={{
                  ...hudBar,
                  position: "absolute",
                  top: 52,
                  left: 10,
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  padding: "5px 10px",
                  fontSize: 11.5,
                  color: "var(--text)",
                }}
              >
                <span>
                  {tool === "place"
                    ? "Yeni yerleşim eklemek için haritada bir noktaya tıkla"
                    : tool === "polygon"
                      ? `Poligon çiziliyor (${drawingPts.length} köşe) — tıkla, bitirmek için çift tık / Enter`
                      : tool === "route"
                        ? `Rota çiziliyor (${drawingPts.length} durak) — tıkla, bitirmek için çift tık / Enter`
                        : drawingPts.length === 0
                          ? "Daire merkezi için haritaya tıkla"
                          : "Yarıçapı belirlemek için ikinci kez tıkla"}
                </span>
                {((tool === "polygon" && drawingPts.length >= 3) ||
                  (tool === "route" && drawingPts.length >= 2)) && (
                  <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={commitDrawing}>
                    <Check size={12} /> Bitir
                  </button>
                )}
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  onClick={() => {
                    setDrawingPts([]);
                    setTool("select");
                  }}
                >
                  <X size={12} /> İptal
                </button>
              </div>
            )}

            {/* Inline New Settlement Placement Popover */}
            {viewMode === "2d" && pendingPlace && (
              <div
                style={{
                  ...hudBar,
                  position: "absolute",
                  top: 54,
                  left: 10,
                  display: "flex",
                  alignItems: "center",
                  flexWrap: "wrap",
                  gap: 6,
                  padding: "7px 10px",
                  fontSize: 11.5,
                  zIndex: 6,
                }}
              >
                <span className="mono" style={{ color: "var(--muted)", fontSize: 11 }}>
                  ({pendingPlace[0].toFixed(1)}, {pendingPlace[1].toFixed(1)})
                </span>
                <input
                  value={newPartyId}
                  onChange={(e) => setNewPartyId(e.target.value)}
                  placeholder="kimlik (ör. kuzey_hisari)"
                  className="uw-input mono"
                  style={{ width: 138, height: 24, fontSize: 11.5 }}
                />
                <input
                  value={newPartyName}
                  onChange={(e) => setNewPartyName(e.target.value)}
                  placeholder="Görünen ad"
                  className="uw-input"
                  style={{ width: 138, height: 24, fontSize: 11.5 }}
                />
                <select
                  value={newPartyTpl}
                  onChange={(e) => setNewPartyTpl(e.target.value as "town_1" | "castle_1" | "village_1")}
                  className="uw-input"
                  style={{ height: 24, fontSize: 11.5 }}
                >
                  <option value="town_1">Şehir (town_1)</option>
                  <option value="castle_1">Kale (castle_1)</option>
                  <option value="village_1">Köy (village_1)</option>
                </select>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary uw-btn-sm"
                  disabled={authoringBusy}
                  onClick={() => void handleCreatePlacedParty()}
                >
                  <Check size={12} /> Oluştur
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  onClick={() => setPendingPlace(null)}
                >
                  <X size={12} />
                </button>
              </div>
            )}

            {/* Top-right floating save/export/refresh HUD */}
            <div
              style={{
                ...hudBar,
                position: "absolute",
                top: 10,
                right: 10,
                display: "flex",
                alignItems: "center",
                gap: 5,
                padding: "4px 6px",
              }}
            >
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                disabled={loading || saving || exporting}
                onClick={() => void handleManualRefresh()}
                title="Konumları ve bölgeleri yeniden oku"
              >
                <RefreshCw size={12} />
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                disabled={exporting || saving || zones.length === 0}
                onClick={() => void exportUwZones(true)}
                title="Çizili bölge ve rotaları saf UW kodu olarak lib/map_zones.uw dosyasına yaz"
              >
                <FileCode2 size={12} />
                UW Üret
              </button>
              <button
                type="button"
                className={totalDirtyCount > 0 ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
                disabled={saving || exporting || totalDirtyCount === 0}
                onClick={() => void saveAll()}
              >
                <Save size={12} />
                Kaydet{totalDirtyCount > 0 ? ` (${totalDirtyCount})` : ""}
              </button>
            </div>

            {/* Bottom-left zoom + legend HUD (2D mode only; 3D has its own elevation HUD) */}
            {viewMode === "2d" && (
              <div
                style={{
                  ...hudBar,
                  position: "absolute",
                  bottom: 10,
                  left: 10,
                  display: "flex",
                  alignItems: "center",
                  gap: 10,
                  padding: "4px 9px",
                  fontSize: 11,
                  color: "var(--muted)",
                }}
              >
                <div style={{ display: "flex", gap: 4 }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    style={{ width: 22, padding: 0 }}
                    onClick={() => setView((v) => ({ ...v, scale: Math.min(40, v.scale * 1.35) }))}
                    title="Yakınlaştır"
                  >
                    +
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    style={{ width: 22, padding: 0 }}
                    onClick={() => setView((v) => ({ ...v, scale: Math.max(0.4, v.scale / 1.35) }))}
                    title="Uzaklaştır"
                  >
                    -
                  </button>
                </div>
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                  <span style={{ width: 7, height: 7, borderRadius: "50%", background: "#eab308" }} />
                  Şehir
                </span>
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                  <span style={{ width: 7, height: 7, borderRadius: "50%", background: "#94a3b8" }} />
                  Kale
                </span>
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                  <span style={{ width: 6, height: 6, borderRadius: "50%", background: "#64748b" }} />
                  Köy
                </span>
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                  <span style={{ width: 7, height: 7, borderRadius: "50%", background: "var(--accent)" }} />
                  Proje
                </span>
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                  <span style={{ width: 8, height: 8, borderRadius: 2, border: "1.5px solid #ef4444", background: "rgba(239,68,68,0.2)" }} />
                  Bölge
                </span>
              </div>
            )}

            {/* Bottom-right live world coordinate pill (2D) */}
            {viewMode === "2d" && cursorWorld && (
              <div
                className="mono"
                style={{
                  ...hudBar,
                  position: "absolute",
                  bottom: 10,
                  right: 10,
                  padding: "4px 9px",
                  fontSize: 11,
                  color: "var(--muted)",
                }}
              >
                X {cursorWorld[0].toFixed(1)} · Y {cursorWorld[1].toFixed(1)}
              </div>
            )}

            {(error || saveError) && (
              <div
                className="uw-banner uw-banner-error"
                style={{ position: "absolute", top: 56, right: 12, maxWidth: 420, zIndex: 5 }}
              >
                {saveError || error}
              </div>
            )}
          </div>

          {/* Right Inspector: Parties | Zones & Routes */}
          <div className="uw-pane-inspector" style={{ width: 286 }}>
            <div
              style={{
                padding: "8px 10px",
                borderBottom: "1px solid var(--border)",
                display: "flex",
                gap: 6,
              }}
            >
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "parties" ? "active" : ""}`}
                style={{ flex: 1, justifyContent: "center", height: 26, fontSize: 12 }}
                onClick={() => setInspectorTab("parties")}
              >
                Partiler ({listedParties.length})
              </button>
              <button
                type="button"
                className={`uw-pill ${inspectorTab === "zones" ? "active" : ""}`}
                style={{ flex: 1, justifyContent: "center", height: 26, fontSize: 12 }}
                onClick={() => setInspectorTab("zones")}
              >
                Bölgeler ({listedZones.length})
              </button>
            </div>

            {inspectorTab === "parties" ? (
              <>
                <div className="uw-scroll" style={{ padding: "6px 0", flex: 1 }}>
                  {listedParties.map((p) => {
                    const key = partyKey(p);
                    const isSelected = selected !== null && partyKey(selected) === key;
                    const c = effectiveCoords(p);
                    const dirty = dirtyParties.some((d) => partyKey(d) === key);
                    return (
                      <div
                        key={key}
                        role="button"
                        tabIndex={0}
                        title={`${p.file}:${p.line}`}
                        className={`uw-list-row ${isSelected ? "selected" : ""}`}
                        onClick={() => {
                          setBaseSelectedId(null);
                          setSelectedZoneId(null);
                          setSelectedKey(key);
                          if (c) setView((v) => ({ ...v, cx: c[0], cy: c[1] }));
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setBaseSelectedId(null);
                            setSelectedZoneId(null);
                            setSelectedKey(key);
                          }
                        }}
                      >
                        <span
                          aria-hidden
                          style={{
                            width: 8,
                            height: 8,
                            borderRadius: "50%",
                            background: kindColor(p.kind),
                            flexShrink: 0,
                          }}
                        />
                        <span
                          style={{
                            fontSize: 12.5,
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            flex: 1,
                            minWidth: 0,
                          }}
                        >
                          {displayName(p)}
                        </span>
                        {dirty && <span style={{ color: "var(--accent)", fontSize: 10 }}>●</span>}
                        <span className="mono uw-num" style={{ color: "var(--faint)", fontSize: 10.5, flexShrink: 0 }}>
                          {c ? `${c[0].toFixed(0)}, ${c[1].toFixed(0)}` : "-"}
                        </span>
                      </div>
                    );
                  })}
                  {listedParties.length === 0 && (
                    <div style={{ color: "var(--muted)", fontSize: 12, padding: "12px 14px" }}>
                      {parties.length === 0 ? "Bu projede parti kaydı yok." : "Eşleşen parti yok."}
                    </div>
                  )}
                  {unplaced.length > 0 && needle === "" && (
                    <div style={{ color: "var(--faint)", fontSize: 11, padding: "6px 14px", lineHeight: 1.5 }}>
                      {unplaced.length} parti konumsuz.
                    </div>
                  )}
                </div>

                {/* Selected party / Native settlement detail card */}
                {(selected && selectedCoords) || baseSelectedParty ? (
                  <div style={{ padding: 12, borderTop: "1px solid var(--border)", background: "var(--surface)" }}>
                    {baseSelectedParty ? (
                      <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                          <span className="uw-heading" style={{ fontSize: 13 }}>{baseSelectedParty.name}</span>
                          <span className="uw-badge">{baseSelectedParty.system ? "Sistem" : "Native"}</span>
                        </div>
                        <div className="mono" style={{ fontSize: 11.5, color: "var(--muted)" }}>
                          party.{baseSelectedParty.id} · ({baseSelectedParty.x.toFixed(1)}, {baseSelectedParty.y.toFixed(1)})
                        </div>
                        <div style={{ display: "flex", gap: 6 }}>
                          <button
                            type="button"
                            className="uw-btn uw-btn-sm"
                            style={{ flex: 1, justifyContent: "center" }}
                            onClick={() =>
                              void copyToClipboard(
                                `(${baseSelectedParty.x.toFixed(1)}, ${baseSelectedParty.y.toFixed(1)})`,
                              )
                            }
                          >
                            <Copy size={12} /> Koordinat
                          </button>
                          {!isDecompileProject && !baseSelectedParty.system && (
                            <button
                              type="button"
                              className="uw-btn uw-btn-primary uw-btn-sm"
                              style={{ flex: 1, justifyContent: "center" }}
                              disabled={authoringBusy}
                              title="features/map_overrides.uw içine override party.<id> ekler; artık sürükleyip taşıyabilirsiniz"
                              onClick={() => void handleOverrideNativeParty(baseSelectedParty)}
                            >
                              <MapPinPlus size={12} /> Projede Ez
                            </button>
                          )}
                        </div>
                      </div>
                    ) : selected && selectedCoords ? (
                      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                          <span className="uw-heading" style={{ fontSize: 13 }}>{displayName(selected)}</span>
                          <span className="mono" style={{ fontSize: 10.5, color: "var(--faint)" }}>{selected.id}</span>
                        </div>
                        {selected.mode === "decompile" ? (
                          <div className="mono" style={{ fontSize: 11.5, color: "var(--muted)" }}>
                            ({selectedCoords[0].toFixed(1)}, {selectedCoords[1].toFixed(1)})
                          </div>
                        ) : (
                          <form
                            key={`${partyKey(selected)}:${Math.round(selectedCoords[0] * 100)},${Math.round(selectedCoords[1] * 100)}`}
                            style={{ display: "grid", gridTemplateColumns: "1fr 1fr auto", gap: 6, alignItems: "center" }}
                            onSubmit={(e) => {
                              e.preventDefault();
                              const fd = new FormData(e.currentTarget);
                              const x = Number.parseFloat(String(fd.get("x") ?? ""));
                              const y = Number.parseFloat(String(fd.get("y") ?? ""));
                              if (Number.isFinite(x) && Number.isFinite(y)) {
                                setDrafts((prev) => ({ ...prev, [partyKey(selected)]: [x, y] }));
                              }
                            }}
                          >
                            <input name="x" aria-label="X" defaultValue={selectedCoords[0].toFixed(1)} className="uw-input mono" style={{ height: 26, fontSize: 12 }} />
                            <input name="y" aria-label="Y" defaultValue={selectedCoords[1].toFixed(1)} className="uw-input mono" style={{ height: 26, fontSize: 12 }} />
                            <button type="submit" className="uw-btn uw-btn-sm">Taşı</button>
                          </form>
                        )}
                        <button
                          type="button"
                          className="uw-btn uw-btn-sm"
                          onClick={() => openEditor(resolveProjectFile(selected.file, workspace), selected.line)}
                        >
                          <Code2 size={12} /> Koda Git ({selected.file}:{selected.line})
                        </button>
                      </div>
                    ) : null}
                  </div>
                ) : null}
              </>
            ) : (
              <>
                <div className="uw-scroll" style={{ padding: "6px 0", flex: 1 }}>
                  {listedZones.map((z) => {
                    const isSel = z.id === selectedZoneId;
                    return (
                      <div
                        key={z.id}
                        role="button"
                        tabIndex={0}
                        className={`uw-list-row ${isSel ? "selected" : ""}`}
                        onClick={() => {
                          setSelectedKey(null);
                          setBaseSelectedId(null);
                          setSelectedZoneId(z.id);
                          const c = zoneCenter(z);
                          if (c) setView((v) => ({ ...v, cx: c[0], cy: c[1] }));
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setSelectedZoneId(z.id);
                          }
                        }}
                      >
                        <span
                          aria-hidden
                          style={{
                            width: 9,
                            height: 9,
                            borderRadius: z.kind === "circle" ? "50%" : 2,
                            background: z.color,
                            flexShrink: 0,
                          }}
                        />
                        <span
                          style={{
                            fontSize: 12.5,
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            flex: 1,
                            minWidth: 0,
                          }}
                        >
                          {z.label || z.id}
                        </span>
                        <span className="uw-badge" style={{ fontSize: 10 }}>
                          {z.kind === "polygon"
                            ? `${z.points.length} köşe`
                            : z.kind === "circle"
                              ? `r=${z.radius}`
                              : `${z.points.length} durak`}
                        </span>
                      </div>
                    );
                  })}
                  {listedZones.length === 0 && (
                    <div style={{ color: "var(--muted)", fontSize: 12, padding: "14px", lineHeight: 1.55 }}>
                      Henüz bölge veya rota çizilmedi. Üstten <strong>Poligon</strong>,{" "}
                      <strong>Daire</strong> veya <strong>Rota</strong> seçip haritada çiz; tek tıkla{" "}
                      <code className="mono">lib/map_zones.uw</code> üret.
                    </div>
                  )}
                </div>

                {/* Selected Zone / Route Inspector + Pure UW Code Bridge */}
                {selectedZone && (
                  <div
                    style={{
                      padding: 12,
                      borderTop: "1px solid var(--border)",
                      background: "var(--surface)",
                      display: "flex",
                      flexDirection: "column",
                      gap: 8,
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                      <span className="uw-section-title" style={{ margin: 0 }}>
                        {selectedZone.kind === "polygon"
                          ? "Poligon Bölge"
                          : selectedZone.kind === "circle"
                            ? "Daire Bölge"
                            : "Devriye Rotası"}
                      </span>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        title="Bu katmanı sil"
                        onClick={deleteSelectedZone}
                        style={{ color: "var(--danger)" }}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>

                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                      <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                        UW Kimliği
                        <input
                          value={selectedZone.id}
                          onChange={(e) => {
                            const cleaned = e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, "");
                            if (cleaned && !zones.some((z) => z.id === cleaned && z.id !== selectedZone.id)) {
                              updateSelectedZone({ id: cleaned });
                            }
                          }}
                          className="uw-input mono"
                          style={{
                            height: 25,
                            fontSize: 11.5,
                            borderColor: isValidUwIdent(selectedZone.id) ? undefined : "var(--danger)",
                          }}
                        />
                      </label>
                      <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                        Etiket
                        <input
                          value={selectedZone.label}
                          onChange={(e) => updateSelectedZone({ label: e.target.value })}
                          className="uw-input"
                          style={{ height: 25, fontSize: 11.5 }}
                        />
                      </label>
                    </div>

                    <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                      <div style={{ display: "flex", gap: 5 }}>
                        {ZONE_COLORS.map((c) => (
                          <button
                            key={c}
                            type="button"
                            aria-label={`Renk ${c}`}
                            onClick={() => updateSelectedZone({ color: c })}
                            style={{
                              width: 16,
                              height: 16,
                              borderRadius: 3,
                              background: c,
                              border: selectedZone.color === c ? "2px solid var(--text-strong)" : "1px solid rgba(0,0,0,0.3)",
                              padding: 0,
                            }}
                          />
                        ))}
                      </div>
                      {selectedZone.kind === "circle" && (
                        <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: 11, color: "var(--muted)" }}>
                          r=
                          <input
                            type="number"
                            min={0.5}
                            step={0.5}
                            value={selectedZone.radius}
                            onChange={(e) => {
                              const r = Number.parseFloat(e.target.value);
                              if (Number.isFinite(r) && r > 0) updateSelectedZone({ radius: round2(r) });
                            }}
                            className="uw-input mono"
                            style={{ width: 62, height: 24, fontSize: 11.5 }}
                          />
                        </label>
                      )}
                      {selectedZone.kind === "route" && (
                        <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 11.5, color: "var(--text)" }}>
                          <input
                            type="checkbox"
                            checked={selectedZone.looping}
                            onChange={(e) => updateSelectedZone({ looping: e.target.checked })}
                          />
                          Döngüsel
                        </label>
                      )}
                    </div>

                    {zoneAnalytics && (
                      <div
                        style={{
                          padding: "6px 8px",
                          background: "var(--bg)",
                          border: "1px solid var(--border)",
                          borderRadius: "var(--radius-control)",
                          fontSize: 11,
                          display: "flex",
                          flexDirection: "column",
                          gap: 5,
                        }}
                      >
                        {zoneAnalytics.kind === "route" ? (
                          <div style={{ display: "flex", justifyContent: "space-between", color: "var(--muted)" }}>
                            <span>Toplam uzunluk ({zoneAnalytics.segments} segment)</span>
                            <span className="mono" style={{ color: "var(--text)" }}>
                              {zoneAnalytics.length.toFixed(1)} birim
                            </span>
                          </div>
                        ) : (
                          <>
                            <div style={{ display: "flex", justifyContent: "space-between", color: "var(--muted)" }}>
                              <span>Alan · İçindeki yerleşimler</span>
                              <span className="mono" style={{ color: "var(--text)" }}>
                                {zoneAnalytics.area.toFixed(0)} br² · {zoneAnalytics.inside.length}
                              </span>
                            </div>
                            {zoneAnalytics.inside.length > 0 && (
                              <div style={{ display: "flex", flexWrap: "wrap", gap: 4, maxHeight: 58, overflowY: "auto" }}>
                                {zoneAnalytics.inside.slice(0, 14).map((item) => (
                                  <button
                                    key={`${item.source}:${item.id}`}
                                    type="button"
                                    className="uw-badge"
                                    style={{
                                      cursor: "pointer",
                                      fontSize: 10,
                                      border: "1px solid var(--border-strong)",
                                    }}
                                    title={`${item.name} (${item.x.toFixed(1)}, ${item.y.toFixed(1)})`}
                                    onClick={() => setView((v) => ({ ...v, cx: item.x, cy: item.y }))}
                                  >
                                    {item.name}
                                  </button>
                                ))}
                                {zoneAnalytics.inside.length > 14 && (
                                  <span style={{ color: "var(--faint)", fontSize: 10 }}>
                                    +{zoneAnalytics.inside.length - 14}
                                  </span>
                                )}
                              </div>
                            )}
                          </>
                        )}
                      </div>
                    )}

                    <pre
                      className="mono"
                      style={{
                        margin: 0,
                        padding: "7px 8px",
                        fontSize: 10.5,
                        lineHeight: 1.45,
                        background: "var(--bg)",
                        border: "1px solid var(--border)",
                        borderRadius: "var(--radius-control)",
                        overflowX: "auto",
                        color: "var(--text)",
                      }}
                    >
                      {usageSnippetFor(selectedZone)}
                    </pre>

                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        style={{ flex: 1, justifyContent: "center" }}
                        onClick={() => {
                          void copyToClipboard(usageSnippetFor(selectedZone));
                          setCopiedId(selectedZone.id);
                          window.setTimeout(() => setCopiedId((cur) => (cur === selectedZone.id ? null : cur)), 1400);
                        }}
                      >
                        <Copy size={12} />
                        {copiedId === selectedZone.id ? "Kopyalandı" : "Örneği Kopyala"}
                      </button>
                      <button
                        type="button"
                        className="uw-btn uw-btn-primary uw-btn-sm"
                        style={{ flex: 1, justifyContent: "center" }}
                        disabled={exporting || saving}
                        onClick={() => void exportUwZones(true)}
                      >
                        <FileCode2 size={12} />
                        lib/map_zones.uw Yaz
                      </button>
                    </div>
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
