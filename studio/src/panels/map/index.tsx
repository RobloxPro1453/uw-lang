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
  FileCode2,
  MapPinPlus,
  Maximize2,
  Minus,
  MousePointer2,
  Pentagon,
  Plus,
  RefreshCw,
  Route,
  Save,
  Search,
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
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import SearchSelect from "../../components/SearchSelect";
import MapTerrain3D from "./MapTerrain3D";
import MapLayersPanel, { type RightPanelTab } from "./MapLayersPanel";

type ToolMode = "select" | "polygon" | "circle" | "route" | "place";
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

/** Mirrors the backend generated-file rule: reuse a same-named file anywhere
 *  in the project; else `features/` if that folder exists; else project root. */
function resolveGeneratedUwRel(
  entries: Array<{ rel: string; kind: "file" | "dir" }>,
  fileName: string,
): string {
  const clean = (rel: string) => rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  const existing = entries
    .filter((e) => e.kind === "file" && clean(e.rel).split("/").pop() === fileName)
    .map((e) => clean(e.rel))
    .sort((a, b) => a.split("/").length - b.split("/").length || (a < b ? -1 : a > b ? 1 : 0));
  if (existing.length > 0) return existing[0]!;
  const hasFeatures = entries.some((e) => e.kind === "dir" && clean(e.rel) === "features");
  return hasFeatures ? `features/${fileName}` : fileName;
}

function parentRelDir(rel: string): string {
  const clean = rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  const idx = clean.lastIndexOf("/");
  return idx > 0 ? clean.slice(0, idx) : "";
}

function notifyPathRefresh(rel: string): void {
  const dir = parentRelDir(rel);
  notifyExplorerRefresh(dir ? { expandDir: dir } : {});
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

function slugifyPartyId(raw: string): string {
  const trMap: Record<string, string> = {
    ç: "c",
    Ç: "c",
    ğ: "g",
    Ğ: "g",
    ı: "i",
    İ: "i",
    ö: "o",
    Ö: "o",
    ş: "s",
    Ş: "s",
    ü: "u",
    Ü: "u",
  };
  const replaced = Array.from(raw, (ch) => trMap[ch] ?? ch).join("");
  const s = replaced
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 48);
  if (!s) return "";
  return /^[a-z]/.test(s) ? s : `p_${s}`;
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
  const [showNativeTowns, setShowNativeTowns] = useState(true);
  const [showNativeCastles, setShowNativeCastles] = useState(true);
  const [showNativeVillages, setShowNativeVillages] = useState(true);
  const [showProjectParties, setShowProjectParties] = useState(true);
  const [showSystem, setShowSystem] = useState(false);
  const [showTerrain, setShowTerrain] = useState(true);
  const [showZones, setShowZones] = useState(true);
  const [hiddenZoneIds, setHiddenZoneIds] = useState<Set<string>>(() => new Set());
  const [showGrid, setShowGrid] = useState(false);
  const [terrain, setTerrain] = useState<MapTerrainResult | null>(null);
  const [terrainImg, setTerrainImg] = useState<HTMLImageElement | null>(null);
  const [baseSelectedId, setBaseSelectedId] = useState<string | null>(null);
  const [size, setSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [cursorWorld, setCursorWorld] = useState<[number, number] | null>(null);

  // Map Editor 2.0 spatial zones/routes state
  const [tool, setTool] = useState<ToolMode>("select");
  const [rightTab, setRightTab] = useState<RightPanelTab>("layers");
  const [zones, setZones] = useState<MapZone[]>([]);
  const [savedZonesJson, setSavedZonesJson] = useState<string>("[]");
  const [selectedZoneId, setSelectedZoneId] = useState<string | null>(null);
  const [drawingPts, setDrawingPts] = useState<Array<[number, number]>>([]);
  const [viewMode, setViewMode] = useState<ViewMode>("2d");
  const [pendingPlace, setPendingPlace] = useState<[number, number] | null>(null);
  const [newPartyId, setNewPartyId] = useState("");
  const [newPartyIdTouched, setNewPartyIdTouched] = useState(false);
  const [newPartyName, setNewPartyName] = useState("");
  const [newPartyTpl, setNewPartyTpl] = useState<string>("town_1");
  const [authoringBusy, setAuthoringBusy] = useState(false);
  const [partyFilePath, setPartyFilePath] = useState("features/map_parties.uw");
  const [zoneFilePath, setZoneFilePath] = useState("map_zones.uw");
  const placeNameInputRef = useRef<HTMLInputElement | null>(null);

  const isBrowserPreview =
    import.meta.env.DEV &&
    !inTauri &&
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("preview") === "map";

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
    () =>
      baseParties.filter((b) => {
        if (b.system) return showSystem;
        if (b.id.startsWith("town_")) return showNativeTowns;
        if (b.id.startsWith("castle_")) return showNativeCastles;
        if (b.id.startsWith("village_")) return showNativeVillages;
        return true;
      }),
    [baseParties, showSystem, showNativeTowns, showNativeCastles, showNativeVillages],
  );
  const nativeCounts = useMemo(() => {
    let towns = 0;
    let castles = 0;
    let villages = 0;
    let system = 0;
    for (const b of baseParties) {
      if (b.system) system += 1;
      else if (b.id.startsWith("town_")) towns += 1;
      else if (b.id.startsWith("castle_")) castles += 1;
      else if (b.id.startsWith("village_")) villages += 1;
    }
    return { towns, castles, villages, system };
  }, [baseParties]);
  const visibleZones = useMemo(
    () => zones.filter((z) => !hiddenZoneIds.has(z.id)),
    [zones, hiddenZoneIds],
  );
  const toggleZoneVisible = useCallback((id: string) => {
    setHiddenZoneIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const zonesDirty = useMemo(() => JSON.stringify(zones) !== savedZonesJson, [zones, savedZonesJson]);

  const load = useCallback(async (opts?: { includeZones?: boolean }): Promise<boolean> => {
    const includeZones = opts?.includeZones ?? true;
    if (isBrowserPreview) {
      const demoRecord: TableRecord = {
        kind: "party",
        id: "kuzey_hisari",
        mode: "new",
        like: "town_1",
        file: "features/map_parties.uw",
        line: 3,
        error: null,
        fields: [
          { name: "name", ty: "text", written: true, value: "Kuzey Hisarı", text: '"Kuzey Hisarı"' },
          { name: "faction", ty: "ref:factions", written: true, value: "fac_kingdom_4", text: "faction.kingdom_4" },
          { name: "initial_coordinates", ty: "tuple:number_milli,number_milli", written: true, value: [-48, 38], text: "(-48, 38)" },
        ],
      };
      setData({
        tables: { parties: [demoRecord] },
        schemas: [],
        warnings: [],
        atlasFound: true,
        truncated: false,
        coreProject: true,
      });
      setBaseParties([
        { id: "town_6", name: "Praven", kind: "town", x: -96, y: 26.4, system: false },
        { id: "town_4", name: "Suno", kind: "town", x: -70, y: 15, system: false },
        { id: "town_16", name: "Dhirim", kind: "town", x: -5, y: 0, system: false },
        { id: "town_1", name: "Sargoth", kind: "town", x: -17, y: 66, system: false },
        { id: "town_2", name: "Tihr", kind: "town", x: -53, y: 78, system: false },
        { id: "town_8", name: "Reyvadin", kind: "town", x: 35, y: 40, system: false },
        { id: "castle_1", name: "Culmarr Kalesi", kind: "castle", x: -101, y: -38, system: false },
        { id: "village_1", name: "Yaragar", kind: "village", x: -80, y: 20, system: false },
      ]);
      if (includeZones) {
        const demoZones: MapZone[] = [
          {
            id: "suno_haydut_bolgesi",
            label: "Suno Haydut Bölgesi",
            kind: "polygon",
            color: "#ef4444",
            points: [[-85, 22], [-60, 28], [-58, 6], [-84, 8]],
            radius: 0,
            looping: false,
            notes: "Örnek poligon katmanı",
          },
        ];
        setZones(demoZones);
        setSavedZonesJson(JSON.stringify(demoZones));
      }
      setSelectedKey(partyKey(demoRecord));
      return true;
    }
    if (!inTauri || !workspace) return false;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    let ok = false;
    try {
      // Auto-heal missing `import map_*` lines in main.uw so generated map files always compile.
      api
        .mapSyncMainImports(workspace)
        .then((added) => {
          if (!stale() && added.length > 0) {
            pushConsole(`✔ main.uw eşitlendi: ${added.map((m) => `import ${m}`).join(", ")}`);
          }
        })
        .catch(() => {});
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

  useEffect(() => {
    if (!inTauri || !workspace) return;
    let alive = true;
    api
      .listFiles(workspace)
      .then((res) => {
        if (!alive) return;
        setPartyFilePath(resolveGeneratedUwRel(res.entries, "map_parties.uw"));
        setZoneFilePath(resolveGeneratedUwRel(res.entries, "map_zones.uw"));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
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
      setRightTab("inspector");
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
      setRightTab("inspector");
      setDrawingPts([]);
      setTool("select");
      setShowZones(true);
    }
  }, [tool, drawingPts, zones]);

  // Keyboard shortcuts: drawing controls (Enter/Esc/Backspace) + Photoshop-style single-key tools (V/P/C/R/N/F).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target != null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);
      if (e.key === "Escape") {
        setDrawingPts([]);
        setPendingPlace(null);
        setTool("select");
        return;
      }
      if (inInput || e.ctrlKey || e.metaKey || e.altKey) return;
      if (tool !== "select") {
        if (e.key === "Enter") {
          e.preventDefault();
          commitDrawing();
          return;
        }
        if (e.key === "Backspace" && drawingPts.length > 0) {
          e.preventDefault();
          setDrawingPts((pts) => pts.slice(0, -1));
          return;
        }
      }
      if (viewMode !== "2d") return;
      const k = e.key.toLowerCase();
      if (k === "v") {
        setTool("select");
        setDrawingPts([]);
        setPendingPlace(null);
      } else if (k === "p") {
        setTool("polygon");
        setDrawingPts([]);
        setPendingPlace(null);
      } else if (k === "c") {
        setTool("circle");
        setDrawingPts([]);
        setPendingPlace(null);
      } else if (k === "r") {
        setTool("route");
        setDrawingPts([]);
        setPendingPlace(null);
      } else if (k === "n" && !isDecompileProject) {
        setTool("place");
        setDrawingPts([]);
        setPendingPlace(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tool, drawingPts.length, commitDrawing, viewMode, isDecompileProject]);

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
      for (const z of visibleZones) {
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

    // Pending new-settlement target marker on canvas
    if (pendingPlace) {
      const [px, py] = toScreen(pendingPlace[0], pendingPlace[1]);
      ctx.save();
      ctx.beginPath();
      ctx.arc(px, py, 11, 0, Math.PI * 2);
      ctx.strokeStyle = accent;
      ctx.lineWidth = 1.8;
      ctx.setLineDash([4, 3]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.arc(px, py, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = accent;
      ctx.fill();
      ctx.strokeStyle = "#ffffff";
      ctx.lineWidth = 1.5;
      ctx.stroke();
      ctx.restore();
    }

    // Project parties layer
    if (showProjectParties) for (const { party } of placed) {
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
    showProjectParties,
    showTerrain,
    showZones,
    showGrid,
    terrain,
    terrainImg,
    baseSelectedId,
    parties,
    visibleZones,
    selectedZoneId,
    tool,
    drawingPts,
    pendingPlace,
    cursorWorld,
  ]);

  // --- pointer interaction ----------------------------------------------------
  const canvasPos = (e: ReactPointerEvent<HTMLCanvasElement>): [number, number] => {
    const r = e.currentTarget.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const hitParty = (sx: number, sy: number): TableRecord | null => {
    if (!showProjectParties) return null;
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
    for (let i = visibleZones.length - 1; i >= 0; i--) {
      const z = visibleZones[i]!;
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
      setNewPartyIdTouched(false);
      setNewPartyName("");
      setTool("select");
      window.setTimeout(() => placeNameInputRef.current?.focus(), 20);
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
        setRightTab("inspector");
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
      setRightTab("inspector");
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
      setRightTab("inspector");
      return;
    }

    // Next check zones/routes body click
    const zHit = hitZone(sx, sy);
    if (zHit) {
      setSelectedKey(null);
      setBaseSelectedId(null);
      setSelectedZoneId(zHit.id);
      setRightTab("inspector");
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
    let firstSavedPath = "";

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
        if (!firstSavedPath) firstSavedPath = party.file;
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
    if (savedParties > 0) {
      pushConsole(`✔ Harita: ${savedParties} parti konumu kaydedildi`);
      notifyPathRefresh(firstSavedPath);
    }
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
      const res = await api.mapZonesExportUw(wsAtStart, null, {
        version: 1,
        zones: zonesSnapshot,
      });
      if (workspaceRef.current !== wsAtStart) return;
      setSavedZonesJson(JSON.stringify(zonesSnapshot));
      const absNorm = res.path.replace(/\\/g, "/");
      const wsNorm = `${wsAtStart.replace(/\\/g, "/").replace(/\/+$/, "")}/`;
      const relPath = absNorm.startsWith(wsNorm) ? absNorm.slice(wsNorm.length) : res.path;
      setZoneFilePath(relPath);
      notifyPathRefresh(relPath);
      pushConsole(`✔ Harita UW kodu üretildi: ${relPath} (${res.zoneCount} katman, ${res.lines} satır)`);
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

  const deleteZoneById = (id: string) => {
    setZones((prev) => prev.filter((z) => z.id !== id));
    setHiddenZoneIds((prev) => {
      if (!prev.has(id)) return prev;
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
    if (selectedZoneId === id) setSelectedZoneId(null);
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
      pushConsole(`✔ Harita: ${res.path}:${res.line} -> override party.${res.id} eklendi`);
      notifyPathRefresh(res.path);
      await load({ includeZones: false });
      setBaseSelectedId(null);
      setRightTab("inspector");
    } catch (e) {
      setSaveError(String(e));
    } finally {
      setAuthoringBusy(false);
    }
  };

  const handleCreatePlacedParty = async () => {
    if (!workspace || !pendingPlace || authoringBusy) return;
    const rawId = newPartyId.trim() || slugifyPartyId(newPartyName);
    const cleanedId = rawId.toLowerCase().replace(/[^a-z0-9_]/g, "");
    if (!isValidUwIdent(cleanedId)) {
      setSaveError("Geçersiz kimlik: küçük harf ile başlamalı ve yalnız a-z, 0-9, '_' içermelidir.");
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
      pushConsole(
        `✔ Harita: ${res.path}:${res.line} -> new party.${res.id}${newPartyTpl && newPartyTpl !== "none" ? ` like ${newPartyTpl}` : ""} oluşturuldu (main.uw bağlı)`,
      );
      setPartyFilePath(res.path);
      notifyPathRefresh(res.path);
      setPendingPlace(null);
      const refreshed = await api.tableProjectRecords(workspace, "parties");
      if (workspaceRef.current === workspace) {
        setData(refreshed);
        const created = (refreshed.tables.parties ?? []).find((p) => p.id === res.id);
        if (created) {
          setSelectedKey(partyKey(created));
          setBaseSelectedId(null);
          setSelectedZoneId(null);
          setRightTab("inspector");
        }
      }
      setShowProjectParties(true);
    } catch (e) {
      setSaveError(String(e));
    } finally {
      setAuthoringBusy(false);
    }
  };

  const handleDeleteParty = async (party: TableRecord) => {
    if (!workspace || authoringBusy || party.mode === "decompile") return;
    const ok = await dialogs.confirm(
      `“${displayName(party)}” (party.${party.id}) kaydını ${party.file} dosyasından silmek istiyor musun?`,
    );
    if (!ok) return;
    setAuthoringBusy(true);
    setSaveError(null);
    try {
      await api.mapDeletePartyUw(workspace, party.file, party.mode, party.id);
      pushConsole(`✔ Harita: party.${party.id} silindi (${party.file})`);
      notifyPathRefresh(party.file);
      if (selectedKey === partyKey(party)) setSelectedKey(null);
      setDrafts((prev) => {
        const next = { ...prev };
        delete next[partyKey(party)];
        return next;
      });
      await load({ includeZones: false });
    } catch (e) {
      setSaveError(String(e));
      pushConsole(`✖ Silme hatası (${party.id}): ${String(e)}`);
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

  const dirtyPartyKeys = useMemo(
    () => new Set(dirtyParties.map((p) => partyKey(p))),
    [dirtyParties],
  );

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

  const toolItems: Array<{
    id: ToolMode;
    label: string;
    shortcut: string;
    Icon: typeof MousePointer2;
    tip: string;
  }> = [
    { id: "select", label: "Seç", shortcut: "V", Icon: MousePointer2, tip: "Seç ve sürükle (V · Alt+sürükle = haritayı kaydır)" },
    ...(!isDecompileProject
      ? [{ id: "place" as const, label: "Yerleşim", shortcut: "N", Icon: MapPinPlus, tip: "Yeni şehir / kale / köy ekle (N)" }]
      : []),
    { id: "polygon", label: "Poligon", shortcut: "P", Icon: Pentagon, tip: "Çokgen bölge çiz (P · çift tık / Enter bitirir)" },
    { id: "circle", label: "Daire", shortcut: "C", Icon: Circle, tip: "Daire bölge çiz (C · merkez + yarıçap)" },
    { id: "route", label: "Rota", shortcut: "R", Icon: Route, tip: "Devriye / kervan rotası çiz (R)" },
  ];

  const activateTool = (nextTool: ToolMode) => {
    setViewMode("2d");
    setTool(nextTool);
    setDrawingPts([]);
    setPendingPlace(null);
  };

  return (
    <div className="uw-panel" style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0 }}>
      {!inTauri && !isBrowserPreview ? (
        <CenterNote
          icon="info"
          title="Harita editörü masaüstü uygulamasında çalışır."
          body="Kalradia 2B/3B arazi, yerleşim ekleme ve bölge/rota katmanları masaüstü uygulamasında etkindir."
        />
      ) : !workspace && !isBrowserPreview ? (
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
        <>
          {/* Flush Corporate Top Bar (replaces the old overcrowded floating strip) */}
          <div
            style={{
              height: 36,
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "0 10px",
              background: "var(--surface)",
              borderBottom: "1px solid var(--border)",
              minWidth: 0,
            }}
          >
            <div className="uw-search" style={{ width: 200, height: 24 }}>
              <Search size={12} color="var(--faint)" style={{ flexShrink: 0 }} />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Şehir, parti, bölge ara..."
              />
              {filter && (
                <button
                  type="button"
                  onClick={() => setFilter("")}
                  title="Aramayı temizle"
                  style={{
                    border: "none",
                    background: "transparent",
                    color: "var(--faint)",
                    padding: 0,
                    cursor: "pointer",
                    display: "inline-flex",
                  }}
                >
                  <X size={11} />
                </button>
              )}
            </div>

            {/* Active drawing status OR subtle map summary */}
            {viewMode === "2d" && tool !== "select" ? (
              <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0, fontSize: 11.5, color: "var(--text)" }}>
                <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                  {tool === "place"
                    ? "Yeni yerleşim için haritada bir noktaya tıklayın"
                    : tool === "polygon"
                      ? `Poligon (${drawingPts.length} köşe) — çift tık veya Enter bitirir`
                      : tool === "route"
                        ? `Rota (${drawingPts.length} durak) — çift tık veya Enter bitirir`
                        : drawingPts.length === 0
                          ? "Daire merkezi için haritaya tıklayın"
                          : "Yarıçap için ikinci noktaya tıklayın"}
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
            ) : (
              <span
                style={{
                  fontSize: 11.5,
                  color: "var(--muted)",
                  whiteSpace: "nowrap",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                }}
              >
                Kalradya · {parties.length} proje · {zones.length} bölge · {visibleBaseParties.length} Native
              </span>
            )}

            <span style={{ flex: 1 }} />

            {/* Segmented 2B / 3B switch */}
            <div
              style={{
                display: "inline-flex",
                border: "1px solid var(--border-strong)",
                borderRadius: "var(--radius-control)",
                overflow: "hidden",
                background: "var(--bg)",
              }}
            >
              <button
                type="button"
                onClick={() => setViewMode("2d")}
                style={{
                  height: 22,
                  padding: "0 8px",
                  border: "none",
                  background: viewMode === "2d" ? "var(--accent)" : "transparent",
                  color: viewMode === "2d" ? "#fff" : "var(--muted)",
                  fontSize: 11,
                  fontWeight: 600,
                  cursor: "pointer",
                }}
              >
                2B
              </button>
              <button
                type="button"
                onClick={() => setViewMode("3d")}
                title="Gerçek Warband map.txt 3B arazi görünümü"
                style={{
                  height: 22,
                  padding: "0 8px",
                  border: "none",
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 4,
                  background: viewMode === "3d" ? "var(--accent)" : "transparent",
                  color: viewMode === "3d" ? "#fff" : "var(--muted)",
                  fontSize: 11,
                  fontWeight: 600,
                  cursor: "pointer",
                }}
              >
                <Box size={11} /> 3B
              </button>
            </div>

            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={exporting || saving || zones.length === 0}
              onClick={() => void exportUwZones(true)}
              title={`Çizili bölge ve rotaları saf UW kodu olarak ${zoneFilePath} dosyasına yaz`}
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
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={loading || saving || exporting}
              onClick={() => void handleManualRefresh()}
              title="Konumları ve bölgeleri diskten yeniden oku"
            >
              <RefreshCw size={12} />
            </button>
          </div>

          {/* Main 3-Column Photoshop-Style Workspace: Left Tool Rail | Canvas | Right Layers/Inspector */}
          <div style={{ flex: 1, minHeight: 0, display: "flex", minWidth: 0 }}>
            {/* Slim Left Vertical Tool Rail (40px) */}
            <div
              style={{
                width: 40,
                flexShrink: 0,
                background: "var(--surface)",
                borderRight: "1px solid var(--border)",
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                padding: "6px 0",
                gap: 4,
                userSelect: "none",
              }}
            >
              {toolItems.map(({ id, Icon, tip, shortcut }, idx) => {
                const active = viewMode === "2d" && tool === id;
                return (
                  <div key={id} style={{ display: "flex", flexDirection: "column", alignItems: "center", width: "100%" }}>
                    {idx === 2 && (
                      <div style={{ width: 22, height: 1, background: "var(--border)", margin: "4px 0 6px" }} />
                    )}
                    <button
                      type="button"
                      title={tip}
                      aria-label={tip}
                      aria-pressed={active}
                      onClick={() => activateTool(id)}
                      style={{
                        width: 28,
                        height: 28,
                        padding: 0,
                        borderRadius: 4,
                        border: active ? "1px solid var(--accent)" : "1px solid transparent",
                        background: active ? "color-mix(in srgb, var(--accent) 18%, transparent)" : "transparent",
                        color: active ? "var(--accent)" : "var(--muted)",
                        display: "inline-flex",
                        alignItems: "center",
                        justifyContent: "center",
                        cursor: "pointer",
                        position: "relative",
                      }}
                    >
                      <Icon size={15} strokeWidth={1.8} />
                      <span
                        style={{
                          position: "absolute",
                          right: 2,
                          bottom: 1,
                          fontSize: 8,
                          fontWeight: 700,
                          opacity: 0.65,
                          lineHeight: 1,
                        }}
                      >
                        {shortcut}
                      </span>
                    </button>
                  </div>
                );
              })}

              <div style={{ width: 22, height: 1, background: "var(--border)", margin: "4px 0" }} />

              {viewMode === "2d" && (
                <>
                  <button
                    type="button"
                    title="Haritayı ekrana sığdır"
                    aria-label="Haritayı ekrana sığdır"
                    onClick={fitAll}
                    style={{
                      width: 28,
                      height: 28,
                      padding: 0,
                      borderRadius: 4,
                      border: "1px solid transparent",
                      background: "transparent",
                      color: "var(--muted)",
                      display: "inline-flex",
                      alignItems: "center",
                      justifyContent: "center",
                      cursor: "pointer",
                    }}
                  >
                    <Maximize2 size={14} />
                  </button>
                  <button
                    type="button"
                    title="Yakınlaştır"
                    aria-label="Yakınlaştır"
                    onClick={() => setView((v) => ({ ...v, scale: Math.min(40, v.scale * 1.35) }))}
                    style={{
                      width: 28,
                      height: 26,
                      padding: 0,
                      borderRadius: 4,
                      border: "1px solid transparent",
                      background: "transparent",
                      color: "var(--muted)",
                      display: "inline-flex",
                      alignItems: "center",
                      justifyContent: "center",
                      cursor: "pointer",
                    }}
                  >
                    <Plus size={14} />
                  </button>
                  <button
                    type="button"
                    title="Uzaklaştır"
                    aria-label="Uzaklaştır"
                    onClick={() => setView((v) => ({ ...v, scale: Math.max(0.4, v.scale / 1.35) }))}
                    style={{
                      width: 28,
                      height: 26,
                      padding: 0,
                      borderRadius: 4,
                      border: "1px solid transparent",
                      background: "transparent",
                      color: "var(--muted)",
                      display: "inline-flex",
                      alignItems: "center",
                      justifyContent: "center",
                      cursor: "pointer",
                    }}
                  >
                    <Minus size={14} />
                  </button>
                </>
              )}
            </div>

            {/* Clean Center Map Viewport (2D Canvas or 3D Three.js Terrain) */}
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
                  projectPins={showProjectParties ? project3DPins : []}
                  zones={visibleZones}
                  showBase={showBase}
                  showZones={showZones}
                  hudStyle={hudBar}
                  onSelectNativeParty={(id) => {
                    setSelectedKey(null);
                    setSelectedZoneId(null);
                    setBaseSelectedId(id);
                    setRightTab("inspector");
                  }}
                  onSelectProjectParty={(id) => {
                    const found = placed.find((item) => item.party.id === id);
                    if (found) {
                      setBaseSelectedId(null);
                      setSelectedZoneId(null);
                      setSelectedKey(partyKey(found.party));
                      setRightTab("inspector");
                    }
                  }}
                />
              )}

              {/* Clean Vertical New Settlement Placement Card */}
              {viewMode === "2d" && pendingPlace && (
                <div
                  onKeyDown={(e) => {
                    if (e.key === "Escape") {
                      e.stopPropagation();
                      setPendingPlace(null);
                    } else if (e.key === "Enter" && !authoringBusy) {
                      e.preventDefault();
                      void handleCreatePlacedParty();
                    }
                  }}
                  style={{
                    ...hudBar,
                    position: "absolute",
                    top: 10,
                    right: 10,
                    width: 316,
                    boxSizing: "border-box",
                    display: "flex",
                    flexDirection: "column",
                    gap: 8,
                    padding: "10px 12px",
                    fontSize: 11.5,
                    boxShadow: "var(--shadow-menu)",
                    zIndex: 6,
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                    <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)" }}>
                      Yeni Yerleşim
                    </span>
                    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <span className="mono" style={{ color: "var(--muted)", fontSize: 10.5 }}>
                        ({pendingPlace[0].toFixed(1)}, {pendingPlace[1].toFixed(1)})
                      </span>
                      <button
                        type="button"
                        className="uw-btn uw-btn-ghost uw-btn-sm"
                        style={{ padding: "0 4px" }}
                        title="İptal (Esc)"
                        onClick={() => setPendingPlace(null)}
                      >
                        <X size={12} />
                      </button>
                    </div>
                  </div>

                  <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: 6 }}>
                    <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 10.5, color: "var(--muted)", minWidth: 0 }}>
                      Görünen Ad
                      <input
                        ref={placeNameInputRef}
                        value={newPartyName}
                        onChange={(e) => {
                          const v = e.target.value;
                          setNewPartyName(v);
                          if (!newPartyIdTouched) {
                            const slug = slugifyPartyId(v);
                            if (slug) setNewPartyId(slug);
                          }
                        }}
                        placeholder="ör. Kuzey Hisarı"
                        className="uw-input"
                        style={{ width: "100%", height: 26, fontSize: 11.5 }}
                      />
                    </label>
                    <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 10.5, color: "var(--muted)", minWidth: 0 }}>
                      UW Kimliği
                      <input
                        value={newPartyId}
                        onChange={(e) => {
                          setNewPartyIdTouched(true);
                          setNewPartyId(e.target.value);
                        }}
                        placeholder="kuzey_hisari"
                        className="uw-input mono"
                        style={{ width: "100%", height: 26, fontSize: 11.5 }}
                      />
                    </label>
                  </div>

                  <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                    <span style={{ fontSize: 10.5, color: "var(--muted)" }}>Miras (like) veya Sıfırdan</span>
                    <SearchSelect
                      value={newPartyTpl}
                      onChange={setNewPartyTpl}
                      height={26}
                      searchPlaceholder="Miras alınacak parti (like)…"
                      options={[
                        { value: "none", label: "Sıfırdan (bağımsız parti)", sublabel: "none", group: "Temel" },
                        ...baseParties
                          .filter((b) => !b.system)
                          .map((b) => ({
                            value: b.id,
                            label: b.name || b.id,
                            sublabel: b.id,
                            group: b.id.startsWith("town_")
                              ? "Şehirler"
                              : b.id.startsWith("castle_")
                                ? "Kaleler"
                                : b.id.startsWith("village_")
                                  ? "Köyler"
                                  : "Diğer Native Partiler",
                          })),
                      ]}
                    />
                  </div>

                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6, marginTop: 2 }}>
                    <span style={{ fontSize: 10.5, color: "var(--faint)" }}>
                      {partyFilePath} · main.uw otomatik bağlanır
                    </span>
                    <button
                      type="button"
                      className="uw-btn uw-btn-primary uw-btn-sm"
                      disabled={authoringBusy || (!inTauri && isBrowserPreview)}
                      onClick={() => void handleCreatePlacedParty()}
                    >
                      <Check size={12} /> {authoringBusy ? "Yazılıyor…" : "Oluştur"}
                    </button>
                  </div>
                </div>
              )}

              {/* Subtle bottom-left legend pill (2D) */}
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

              {/* Subtle bottom-right live world coordinate pill (2D) */}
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
                  style={{ position: "absolute", top: 10, right: 10, maxWidth: 400, zIndex: 5 }}
                >
                  {saveError || error}
                </div>
              )}
            </div>

            {/* Right Photoshop-Style Dock: Katmanlar (Layers) & Özellikler (Inspector) */}
            <MapLayersPanel
              workspace={workspace ?? "preview"}
              rightTab={rightTab}
              setRightTab={setRightTab}
              isDecompileProject={isDecompileProject}
              showZones={showZones}
              setShowZones={setShowZones}
              hiddenZoneIds={hiddenZoneIds}
              toggleZoneVisible={toggleZoneVisible}
              showProjectParties={showProjectParties}
              setShowProjectParties={setShowProjectParties}
              showBase={showBase}
              setShowBase={setShowBase}
              showNativeTowns={showNativeTowns}
              setShowNativeTowns={setShowNativeTowns}
              showNativeCastles={showNativeCastles}
              setShowNativeCastles={setShowNativeCastles}
              showNativeVillages={showNativeVillages}
              setShowNativeVillages={setShowNativeVillages}
              showSystem={showSystem}
              setShowSystem={setShowSystem}
              showTerrain={showTerrain}
              setShowTerrain={setShowTerrain}
              showGrid={showGrid}
              setShowGrid={setShowGrid}
              terrain={terrain}
              hasTerrainImg={Boolean(terrainImg)}
              nativeCounts={nativeCounts}
              listedParties={listedParties}
              totalPartiesCount={parties.length}
              unplacedCount={unplaced.length}
              dirtyPartyKeys={dirtyPartyKeys}
              listedZones={listedZones}
              allZones={zones}
              effectiveCoords={effectiveCoords}
              partyKey={partyKey}
              selectedParty={selected}
              selectedPartyCoords={selectedCoords}
              baseSelectedParty={baseSelectedParty}
              selectedZone={selectedZone}
              zoneAnalytics={zoneAnalytics}
              onSelectParty={(p) => {
                const key = partyKey(p);
                setBaseSelectedId(null);
                setSelectedZoneId(null);
                setSelectedKey(key);
                const c = effectiveCoords(p);
                if (c) setView((v) => ({ ...v, cx: c[0], cy: c[1] }));
              }}
              onSelectZone={(z) => {
                setSelectedKey(null);
                setBaseSelectedId(null);
                setSelectedZoneId(z.id);
                const c = zoneCenter(z);
                if (c) setView((v) => ({ ...v, cx: c[0], cy: c[1] }));
              }}
              onDeleteZoneById={deleteZoneById}
              onUpdateSelectedZone={updateSelectedZone}
              onStartDrawTool={(t) => activateTool(t)}
              onFocusWorld={(x, y) => setView((v) => ({ ...v, cx: x, cy: y }))}
              onUpdatePartyCoordsDraft={(p, x, y) => {
                setDrafts((prev) => ({ ...prev, [partyKey(p)]: [x, y] }));
              }}
              onPartySaved={async () => {
                await load({ includeZones: false });
              }}
              onDeleteParty={handleDeleteParty}
              onOpenPartyCode={(p) => openEditor(resolveProjectFile(p.file, workspace), p.line)}
              onOpenFile={(rel, line) => openEditor(resolveProjectFile(rel, workspace), line)}
              onOverrideNativeParty={handleOverrideNativeParty}
              onExportZones={() => exportUwZones(true)}
              onLog={pushConsole}
              authoringBusy={authoringBusy}
              exporting={exporting}
              saving={saving}
            />
          </div>
        </>
      )}
    </div>
  );
}
