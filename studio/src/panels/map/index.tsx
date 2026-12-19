// Map Editor 2.0 (Calradia): real Warband `map.txt` topographic terrain,
// project parties (`initial_coordinates` in world units — pan/zoom/drag/save),
// clean Native settlements layer (filtering `{!}` / `pf_disabled` engine dummies),
// and interactive spatial layers (polygon zones, circles, patrol routes) persisted
// in `.uw-studio/map_zones.json` and exported as pure UW modules (`import std.geo`).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  ArchiveRestore,
  Box,
  Brush,
  Check,
  Circle,
  Copy,
  EyeOff,
  FileCode2,
  Magnet,
  MapPinPlus,
  Maximize2,
  Minus,
  Mountain,
  MousePointer2,
  PaintBucket,
  Pentagon,
  Plus,
  Redo2,
  RefreshCw,
  Route,
  Save,
  Search,
  Sparkles,
  Undo2,
  Waves,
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
  type TableSaveFieldInput,
} from "../../api";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";
import { quoteKitText, unquoteKitText } from "../../lib/kitText";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import SearchSelect from "../../components/SearchSelect";
import MapTerrain3D, { type Map3DProjectPin } from "./MapTerrain3D";
import MapLayersPanel, { type RightPanelTab, type NativeOverrideEdits } from "./MapLayersPanel";
import MapBackupsDialog from "./MapBackupsDialog";
import MapGenerateDialog from "./MapGenerateDialog";
import MapMinimap, { type MinimapSize } from "./MapMinimap";
import MapSaveDialog from "./MapSaveDialog";
import MapTerrainBar, {
  type BrushMode,
  type LevelCapKind,
  type TerrainTool,
  type WaterScope,
} from "./MapTerrainBar";
import {
  mapApi,
  type BrushRequest,
  type DocSaveOut,
  type MapDocSnapshot,
  type MapHistoryOut,
  type PartyFieldEdit,
} from "./mapApi";
import {
  MapHistory,
  cloneSnapshot,
  normalizeDegrees,
  sameSnapshot,
  snapValue,
  type DraftMap,
  type MapEditSnapshot,
  type PartyDraft,
} from "./mapHistory";
import { cycleIconSameFamily, iconInfo } from "./partyIcons";
import {
  b64ToBytes,
  decodeSnapshot,
  isForestRaw,
  isWaterRaw,
  QUICK_PALETTE,
  renderTerrainRaster,
  terrainName,
  type TerrainModel,
} from "./mapDocModel";

type ToolMode = "select" | "polygon" | "circle" | "route" | "place" | "height" | "paint" | "fill" | "smooth";
type ViewMode = "2d" | "3d";
const TERRAIN_TOOL_SET = new Set<ToolMode>(["height", "paint", "fill", "smooth"]);
const MINIMAP_ORDER: MinimapSize[] = ["small", "large", "full", "closed"];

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
  if (name && typeof name.text === "string") {
    const unq = unquoteKitText(name.text);
    if (unq.trim()) return unq;
  }
  return record.id;
}

function readRecordDirection(record: TableRecord): number | null {
  const f = record.fields.find((x) => x.name === "direction");
  if (!f) return null;
  if (typeof f.value === "number" && Number.isFinite(f.value)) return f.value;
  if (f.value && typeof f.value === "object" && !Array.isArray(f.value)) {
    const v = (f.value as Record<string, unknown>).value;
    if (typeof v === "number" && Number.isFinite(v)) return v;
  }
  const m = (f.text ?? "").match(/-?\d+(?:\.\d+)?/);
  if (m && m[0]) {
    const n = Number.parseFloat(m[0]);
    if (Number.isFinite(n)) return n;
  }
  return null;
}

function readRecordIcon(record: TableRecord): string {
  const pf = record.fields.find((x) => x.name === "party_flags");
  if (!pf) return "";
  const extract = (raw: string): string => {
    const t = raw.trim();
    if (!t || t === "0" || t === "none") return "";
    if (t.startsWith("map_icon.")) return t;
    if (t.startsWith("icon_")) return `map_icon.${t.slice("icon_".length)}`;
    return t.startsWith("map_icon") ? t : t;
  };
  if (pf.value && typeof pf.value === "object" && !Array.isArray(pf.value)) {
    const icon = (pf.value as Record<string, unknown>).icon;
    if (typeof icon === "string") return extract(icon);
  }
  const m = pf.text.match(/\bicon\s*=?\s*([A-Za-z0-9_.]+)/);
  if (m && m[1]) return extract(m[1]);
  return "";
}

function readRecordRefText(record: TableRecord, fieldName: string): string {
  const f = record.fields.find((x) => x.name === fieldName);
  if (!f) return "";
  if (typeof f.value === "string") return f.value;
  const m = (f.text ?? "").match(/[A-Za-z_][A-Za-z0-9_.]*/);
  return m && m[0] ? m[0] : "";
}

function fmtDegreesText(n: number): string {
  const rounded = Math.round(n * 1000) / 1000;
  return Number.isInteger(rounded) ? String(rounded) : String(rounded);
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

function relToImportModule(rel: string): string | null {
  const norm = rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  const noExt = norm.endsWith(".uw") ? norm.slice(0, -3) : norm;
  if (noExt.startsWith("features/")) {
    const rest = noExt.slice("features/".length).replace(/\//g, ".");
    return rest || null;
  }
  return noExt.replace(/\//g, ".") || null;
}

const MAP_MODULE_FILES = [
  "map_icons.uw",
  "map_scenes.uw",
  "map_parties.uw",
  "map_overrides.uw",
  "map_locations.uw",
  "map_zones.uw",
];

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

const SNAP_STEP = 0.25;

export default function MapPanel(props: IDockviewPanelProps & { suspended?: boolean }) {
  // Hidden-behind-tab state: the Atelier shell keeps this panel mounted so
  // unsaved party/zone drafts survive, but its window shortcuts must sleep.
  const suspendedRef = useRef(Boolean(props.suspended));
  suspendedRef.current = Boolean(props.suspended);
  const { workspace, theme, pushConsole, registerGuard, openEditor } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<DraftMap>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [showBackups, setShowBackups] = useState(false);
  const [showGenerate, setShowGenerate] = useState(false);
  const [syncingImports, setSyncingImports] = useState(false);
  const [pendingImports, setPendingImports] = useState<string[]>([]);
  const [snapEnabled, setSnapEnabled] = useState(true);
  const [settlementsHidden, setSettlementsHidden] = useState(false);
  const [renamingKey, setRenamingKey] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [, setHistTick] = useState(0);
  const [zonesLoadError, setZonesLoadError] = useState<string | null>(null);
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
  const [zonesSha, setZonesSha] = useState<string | null>(null);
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

  // --- S16 terrain document session state ----------------------------------
  const [doc, setDoc] = useState<MapDocSnapshot | null>(null);
  const [docModel, setDocModel] = useState<TerrainModel | null>(null);
  const [terrainTick, setTerrainTick] = useState(0);
  const [docError, setDocError] = useState<string | null>(null);
  const [docNotice, setDocNotice] = useState<string | null>(null);
  const [docBusy, setDocBusy] = useState(false);
  const [brushMode, setBrushMode] = useState<BrushMode>("raise");
  const [brushRadius, setBrushRadius] = useState(24);
  const [brushStrength, setBrushStrength] = useState(0.35);
  const [levelCapKind, setLevelCapKind] = useState<LevelCapKind>("none");
  const [levelCapValue, setLevelCapValue] = useState(0);
  const [waterScope, setWaterScope] = useState<WaterScope>("land");
  const [staticWater, setStaticWater] = useState(true);
  const [paintTerrain, setPaintTerrain] = useState(3);
  const [fillCount, setFillCount] = useState<number | null>(null);
  const [liveRasterUrl, setLiveRasterUrl] = useState<string | null>(null);
  const [showWireframe, setShowWireframe] = useState(false);
  const [minimapSize, setMinimapSize] = useState<MinimapSize>("small");
  const [minimapTextured, setMinimapTextured] = useState(true);
  const [saveDialogOpen, setSaveDialogOpen] = useState(false);
  const [borrowedBusy, setBorrowedBusy] = useState(false);
  const [, setDocReadyTick] = useState(0);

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
  const draftsRef = useRef<DraftMap>({});
  draftsRef.current = drafts;
  const zonesRef = useRef<MapZone[]>([]);
  zonesRef.current = zones;
  const historyRef = useRef(new MapHistory());
  const startSnapRef = useRef<MapEditSnapshot | null>(null);
  const move3DStartRef = useRef<MapEditSnapshot | null>(null);
  const ground3DRef = useRef<[number, number] | null>(null);
  const renameInputRef = useRef<HTMLInputElement | null>(null);
  const renameCancelRef = useRef(false);
  const dragRef = useRef<
    | { pointerId: number; kind: "pan"; startX: number; startY: number; baseCx: number; baseCy: number }
    | { pointerId: number; kind: "node"; key: string; offX: number; offY: number }
    | { pointerId: number; kind: "rotate"; key: string }
    | { pointerId: number; kind: "zone-vertex"; zoneId: string; index: number }
    | { pointerId: number; kind: "circle-radius"; zoneId: string }
    | { pointerId: number; kind: "brush"; flattenTarget: number | null }
    | null
  >(null);
  const docRef = useRef<MapDocSnapshot | null>(null);
  docRef.current = doc;
  const docModelRef = useRef<TerrainModel | null>(null);
  docModelRef.current = docModel;
  const undoOrderRef = useRef<Array<"terrain" | "frontend">>([]);
  const redoOrderRef = useRef<Array<"terrain" | "frontend">>([]);
  const undoBusyRef = useRef(false);
  const strokeActiveRef = useRef(false);
  const strokeToolRef = useRef<string>("raise");
  const strokeFlattenTargetRef = useRef<number | null>(null);
  const brushQueueRef = useRef<{ x: number; y: number; shift: boolean } | null>(null);
  const brushBusyRef = useRef(false);
  const brushPointerRef = useRef<{ pointerId: number; moved: boolean } | null>(null);
  const rasterTimerRef = useRef<number | null>(null);
  const docToastTimerRef = useRef<number | null>(null);

  const showDocNotice = useCallback((msg: string | null) => {
    setDocNotice(msg);
    if (docToastTimerRef.current) window.clearTimeout(docToastTimerRef.current);
    if (msg) {
      docToastTimerRef.current = window.setTimeout(() => setDocNotice(null), 4500);
    }
  }, []);

  const applyHistoryOut = useCallback((h: MapHistoryOut) => {
    setDoc((prev) =>
      prev
        ? {
            ...prev,
            revision: h.revision,
            savedRevision: h.savedRevision,
            dirty: h.dirty,
            canUndo: h.canUndo,
            canRedo: h.canRedo,
            undoLabel: h.undoLabel,
            redoLabel: h.redoLabel,
            historySteps: h.historySteps,
            historyBytes: h.historyBytes,
          }
        : prev,
    );
  }, []);

  const refreshDocStats = useCallback((model: TerrainModel) => {
    setDoc((prev) => {
      if (!prev) return prev;
      let forest = 0;
      let water = 0;
      let nonKit = 0;
      const counts: Record<string, number> = {};
      for (let f = 0; f < model.faceCount; f++) {
        const raw = model.terrain[f]!;
        counts[String(raw)] = (counts[String(raw)] ?? 0) + 1;
        if (isForestRaw(raw)) forest++;
        if (isWaterRaw(raw)) water++;
        if (![0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13].includes(raw & 0x0f)) nonKit++;
      }
      let minZ = Infinity;
      let maxZ = -Infinity;
      for (let i = 2; i < model.verts.length; i += 3) {
        const z = model.verts[i]!;
        if (z < minZ) minZ = z;
        if (z > maxZ) maxZ = z;
      }
      if (!Number.isFinite(minZ)) {
        minZ = 0;
        maxZ = 0;
      }
      return {
        ...prev,
        stats: {
          ...prev.stats,
          forestFaces: forest,
          waterVertices: water,
          nonKitFaces: nonKit,
          terrainCounts: counts,
          minZ,
          maxZ,
        },
      };
    });
  }, []);

  // Throttled live raster refresh for the 2D canvas + minimap (trailing edge keeps
  // updating during a long brush drag without re-rasterizing on every pointer move).
  useEffect(() => {
    if (!docModel) return;
    if (rasterTimerRef.current !== null) return;
    rasterTimerRef.current = window.setTimeout(() => {
      rasterTimerRef.current = null;
      const model = docModelRef.current;
      if (!model) return;
      const url = renderTerrainRaster(model, theme === "dark");
      if (url) setLiveRasterUrl(url);
    }, terrainTick <= 1 ? 0 : 110);
  }, [docModel, terrainTick, theme]);
  useEffect(
    () => () => {
      if (rasterTimerRef.current !== null) window.clearTimeout(rasterTimerRef.current);
    },
    [],
  );

  useEffect(() => {
    if (!liveRasterUrl) return;
    let alive = true;
    const img = new Image();
    img.onload = () => {
      if (!alive) return;
      setTerrainImg(img);
    };
    img.src = liveRasterUrl;
    return () => {
      alive = false;
    };
  }, [liveRasterUrl]);

  // Keep the raster bounds/source in sync with the opened terrain document.
  useEffect(() => {
    if (!doc) return;
    setTerrain((prev) => ({
      dataUrl: prev?.dataUrl ?? liveRasterUrl ?? "",
      minX: doc.minX,
      maxX: doc.maxX,
      minY: doc.minY,
      maxY: doc.maxY,
      width: prev?.width ?? 1024,
      height: prev?.height ?? 512,
      vertices: doc.vertexCount,
      faces: doc.faceCount,
      sourcePath: doc.sourcePath,
    }));
  }, [doc, liveRasterUrl]);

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
  const showBaseEff = showBase && !settlementsHidden;
  const showProjectEff = showProjectParties && !settlementsHidden;
  const toggleZoneVisible = useCallback((id: string) => {
    setHiddenZoneIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const setDraftsBoth = useCallback((updater: (prev: DraftMap) => DraftMap) => {
    const next = updater(draftsRef.current);
    draftsRef.current = next;
    setDrafts(next);
  }, []);
  const setZonesBoth = useCallback((updater: (prev: MapZone[]) => MapZone[]) => {
    const next = updater(zonesRef.current);
    zonesRef.current = next;
    setZones(next);
  }, []);
  const currentSnapshot = useCallback(
    (): MapEditSnapshot => ({ drafts: draftsRef.current, zones: zonesRef.current }),
    [],
  );
  const applySnapshot = useCallback((snap: MapEditSnapshot) => {
    const cloned = cloneSnapshot(snap);
    draftsRef.current = cloned.drafts;
    zonesRef.current = cloned.zones;
    setDrafts(cloned.drafts);
    setZones(cloned.zones);
    setHistTick((t) => t + 1);
  }, []);
  function noteFrontendEdit() {
    undoOrderRef.current.push("frontend");
    redoOrderRef.current = [];
    const d = docRef.current;
    const ws = workspaceRef.current;
    if (d && ws && inTauri) {
      void mapApi.docClearRedo(ws, d.docId).catch(() => {});
    }
  }
  function noteTerrainEdit() {
    undoOrderRef.current.push("terrain");
    redoOrderRef.current = [];
    historyRef.current.clearRedoOnly();
    setHistTick((t) => t + 1);
  }
  const pushHistory = useCallback(
    (before: MapEditSnapshot, after: MapEditSnapshot, label: string, kind: string, mergeKey?: string) => {
      if (sameSnapshot(before, after)) return;
      historyRef.current.push(before, after, label, kind, mergeKey);
      noteFrontendEdit();
      setHistTick((t) => t + 1);
    },
    [],
  );
  const commitEdit = useCallback(
    (
      label: string,
      kind: string,
      mergeKey: string | undefined,
      mutate: (snap: MapEditSnapshot) => MapEditSnapshot,
    ) => {
      const before = cloneSnapshot(currentSnapshot());
      const after = mutate(cloneSnapshot(before));
      if (sameSnapshot(before, after)) return;
      draftsRef.current = after.drafts;
      zonesRef.current = after.zones;
      setDrafts(after.drafts);
      setZones(after.zones);
      historyRef.current.push(before, after, label, kind, mergeKey);
      noteFrontendEdit();
      setHistTick((t) => t + 1);
    },
    [currentSnapshot],
  );
  const finishInteraction = useCallback(
    (label: string, kind: string) => {
      const start = startSnapRef.current;
      startSnapRef.current = null;
      if (!start) return;
      pushHistory(start, currentSnapshot(), label, kind);
    },
    [pushHistory, currentSnapshot],
  );
  const zonesLoadErrorRef = useRef<string | null>(null);
  zonesLoadErrorRef.current = zonesLoadError;

  const zonesDirty = useMemo(() => JSON.stringify(zones) !== savedZonesJson, [zones, savedZonesJson]);

  const refreshPendingImports = useCallback(async (ws: string) => {
    if (!inTauri) return;
    try {
      const files = await api.listFiles(ws);
      const mainPath = `${ws.replace(/\\/g, "/").replace(/\/+$/, "")}/main.uw`;
      let mainText = "";
      try {
        mainText = await api.readTextFile(mainPath);
      } catch {
        if (workspaceRef.current === ws) setPendingImports([]);
        return;
      }
      if (/^\s*mod\s+/m.test(mainText)) {
        if (workspaceRef.current === ws) setPendingImports([]);
        return;
      }
      const pending: string[] = [];
      for (const fileName of MAP_MODULE_FILES) {
        const rel = resolveGeneratedUwRel(files.entries, fileName);
        const exists = files.entries.some(
          (e) => e.kind === "file" && e.rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "") === rel,
        );
        if (!exists) continue;
        const modRef = relToImportModule(rel);
        if (!modRef) continue;
        const re = new RegExp(`^\\s*import\\s+${modRef.replace(/\./g, "\\.")}(\\s|$)`, "m");
        if (!re.test(mainText)) pending.push(modRef);
      }
      if (workspaceRef.current === ws) setPendingImports(pending);
    } catch {
      /* preview is best-effort; the Sync button still reports real errors */
    }
  }, []);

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
      // `main.uw` is never edited automatically on panel open; the explicit
      // "Importları Eşitle" action handles imports and reports errors visibly.
      const result = await api.tableProjectRecords(workspace, "parties");
      if (stale()) return false;
      setData(result);
      setError(null);
      ok = true;
      void refreshPendingImports(workspace);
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
        const out = await mapApi.loadZones(workspace);
        if (!stale()) {
          const zs = out.zones ?? [];
          zonesRef.current = zs;
          setZones(zs);
          setSavedZonesJson(JSON.stringify(zs));
          setZonesSha(out.sha256 ?? null);
          setZonesLoadError(null);
        }
      } catch (e: unknown) {
        if (!stale()) {
          // Corrupt / unsupported map_zones.json: keep the file untouched and lock zone saving.
          zonesRef.current = [];
          setZones([]);
          setSavedZonesJson("[]");
          setZonesSha(null);
          setZonesLoadError(e instanceof Error ? e.message : String(e));
        }
      }
    }
    return ok;
  }, [workspace, refreshPendingImports]);

  // --- S16 terrain document session handlers --------------------------------
  const applySnapshotInPlace = useCallback(
    (snap: MapDocSnapshot) => {
      const cur = docModelRef.current;
      if (cur && cur.docId === snap.docId && cur.vertexCount === snap.vertexCount && cur.faceCount === snap.faceCount) {
        const vb = b64ToBytes(snap.vertices);
        const v = new Float32Array(vb.buffer, vb.byteOffset, Math.floor(vb.byteLength / 4));
        cur.verts.set(v);
        cur.terrain.set(Uint32Array.from(snap.faceTerrain));
        docModelRef.current = cur;
        setDoc(snap);
        refreshDocStats(cur);
        setTerrainTick((t) => t + 1);
      } else {
        const model = decodeSnapshot(snap);
        docModelRef.current = model;
        setDoc(snap);
        setDocModel(model);
        refreshDocStats(model);
        setTerrainTick((t) => t + 1);
      }
    },
    [refreshDocStats],
  );

  const loadDocSnapshot = useCallback(
    (snap: MapDocSnapshot) => {
      const model = decodeSnapshot(snap);
      docModelRef.current = model;
      setDoc(snap);
      setDocModel(model);
      refreshDocStats(model);
      setTerrainTick((t) => t + 1);
      setDocReadyTick((t) => t + 1);
    },
    [refreshDocStats],
  );

  // Open the lossless terrain document session whenever the workspace changes.
  useEffect(() => {
    if (!inTauri || !workspace) {
      setDoc(null);
      setDocModel(null);
      docModelRef.current = null;
      setDocError(null);
      return;
    }
    let alive = true;
    setDocError(null);
    setDocBusy(true);
    setLiveRasterUrl(null);
    setSaveDialogOpen(false);
    setFillCount(null);
    mapApi
      .docOpen(workspace)
      .then((snap) => {
        if (!alive) return;
        undoOrderRef.current = [];
        redoOrderRef.current = [];
        historyRef.current.clear();
        setHistTick((t) => t + 1);
        loadDocSnapshot(snap);
      })
      .catch((e: unknown) => {
        if (!alive) return;
        setDoc(null);
        setDocModel(null);
        docModelRef.current = null;
        setDocError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => {
        if (alive) setDocBusy(false);
      });
    return () => {
      alive = false;
    };
  }, [workspace, loadDocSnapshot]);

  const ensureEditableTerrain = useCallback((): boolean => {
    if (!inTauri) return false;
    const d = docRef.current;
    if (!d || !docModelRef.current) {
      showDocNotice(
        docError ?? "Arazi oturumu hazır değil (map.txt bulunamadı ya da map_doc_* komutları lib.rs'e kayıtlı değil).",
      );
      return false;
    }
    if (d.sourceKind === "borrowed") {
      showDocNotice("Native'den ödünç map.txt salt okunurdur; önce 'Projeme Kopyala' düğmesini kullanın.");
      return false;
    }
    return true;
  }, [docError, showDocNotice]);

  const makeBrushReq = useCallback(
    (tool: string, x: number, y: number, flatTarget: number | null, shift: boolean): BrushRequest => {
      let eff = tool;
      if (eff === "height") {
        eff = brushMode;
        if (shift) {
          if (eff === "raise") eff = "lower";
          else if (eff === "lower") eff = "raise";
        }
      }
      return {
        tool: eff,
        x,
        y,
        radius: brushRadius,
        strength: brushStrength,
        flattenTarget: flatTarget,
        levelCap: levelCapKind === "none" ? null : { kind: levelCapKind, value: levelCapValue },
        waterScope,
        staticWater,
        label: null,
      };
    },
    [brushMode, brushRadius, brushStrength, levelCapKind, levelCapValue, waterScope, staticWater],
  );

  const effectiveBrushTool = useCallback(
    (tool: TerrainTool, shift: boolean): string => {
      if (tool === "smooth") return "smooth";
      let eff: string = brushMode;
      if (shift) {
        if (eff === "raise") eff = "lower";
        else if (eff === "lower") eff = "raise";
      }
      return eff;
    },
    [brushMode],
  );

  const applyBrushStepOut = useCallback((out: { changed: number[]; zs: string }) => {
    const model = docModelRef.current;
    if (!model || out.changed.length === 0 || !out.zs) return;
    const raw = b64ToBytes(out.zs);
    const view = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
    for (let i = 0; i < out.changed.length; i++) {
      const vi = out.changed[i]!;
      if (vi * 3 + 2 < model.verts.length && i * 4 + 4 <= raw.byteLength) {
        model.verts[vi * 3 + 2] = view.getFloat32(i * 4, true);
      }
    }
    setTerrainTick((t) => t + 1);
  }, []);

  const fillThrottleRef = useRef(0);
  const pumpBrushQueue = useCallback(async () => {
    if (brushBusyRef.current) return;
    const next = brushQueueRef.current;
    const d = docRef.current;
    const ws = workspaceRef.current;
    if (!next || !d || !ws || !strokeActiveRef.current) return;
    brushQueueRef.current = null;
    brushBusyRef.current = true;
    try {
      const req = makeBrushReq(strokeToolRef.current, next.x, next.y, strokeFlattenTargetRef.current, false);
      const out = await mapApi.brushStep(ws, d.docId, req);
      if (out.locked) {
        showDocNotice("Statik su kilitli (F3): su köşeleri korunuyor.");
      } else if (out.changed.length > 0) {
        applyBrushStepOut(out);
      }
      applyHistoryOut(out.history);
    } catch (e: unknown) {
      showDocNotice(e instanceof Error ? e.message : String(e));
    } finally {
      brushBusyRef.current = false;
      if (brushQueueRef.current && strokeActiveRef.current) void pumpBrushQueue();
    }
  }, [makeBrushReq, applyBrushStepOut, applyHistoryOut, showDocNotice]);

  const startTerrainBrush = useCallback(
    async (tool: TerrainTool, x: number, y: number, shift: boolean) => {
      if (!ensureEditableTerrain() || strokeActiveRef.current) return;
      const d = docRef.current!;
      const ws = workspaceRef.current!;
      const effTool = effectiveBrushTool(tool, shift);
      try {
        const req = makeBrushReq(tool, x, y, null, shift);
        const begin = await mapApi.brushBegin(ws, d.docId, req);
        applyHistoryOut(begin.history);
        if (begin.locked) {
          showDocNotice("Statik su kilitli (F3): 'Yalnız su' kapsamı için önce statik suyu kapatın.");
          return;
        }
        strokeFlattenTargetRef.current = begin.flattenTarget ?? null;
        strokeToolRef.current = effTool;
        strokeActiveRef.current = true;
        const step = await mapApi.brushStep(ws, d.docId, makeBrushReq(effTool, x, y, strokeFlattenTargetRef.current, false));
        if (step.locked) {
          showDocNotice("Statik su kilitli (F3).");
          return;
        }
        if (step.changed.length > 0) applyBrushStepOut(step);
        applyHistoryOut(step.history);
        if (brushQueueRef.current) void pumpBrushQueue();
      } catch (e: unknown) {
        strokeActiveRef.current = false;
        showDocNotice(e instanceof Error ? e.message : String(e));
      }
    },
    [ensureEditableTerrain, effectiveBrushTool, makeBrushReq, applyHistoryOut, applyBrushStepOut, showDocNotice, pumpBrushQueue],
  );

  const moveTerrainBrush = useCallback(
    (x: number, y: number) => {
      if (!strokeActiveRef.current) return;
      brushQueueRef.current = { x, y, shift: false };
      void pumpBrushQueue();
    },
    [pumpBrushQueue],
  );

  const endTerrainBrush = useCallback(async () => {
    if (!strokeActiveRef.current) return;
    strokeActiveRef.current = false;
    brushQueueRef.current = null;
    const d = docRef.current;
    const ws = workspaceRef.current;
    if (!d || !ws) return;
    try {
      const hist = await mapApi.brushEnd(ws, d.docId);
      applyHistoryOut(hist);
      if (hist.revision !== d.revision) {
        noteTerrainEdit();
        pushConsole(`Arazi: ${hist.undoLabel ?? "fırça"}`);
      }
    } catch (e: unknown) {
      showDocNotice(e instanceof Error ? e.message : String(e));
    }
  }, [applyHistoryOut, pushConsole, showDocNotice]);

  const refreshModelStatsAndTick = useCallback(
    (model: TerrainModel) => {
      refreshDocStats(model);
      setTerrainTick((t) => t + 1);
    },
    [refreshDocStats],
  );

  const doPaintAt = useCallback(
    async (x: number, y: number, shift: boolean) => {
      if (!ensureEditableTerrain()) return;
      const d = docRef.current!;
      const ws = workspaceRef.current!;
      try {
        const out = await mapApi.paint(ws, d.docId, {
          x,
          y,
          radius: brushRadius,
          terrain: paintTerrain,
          single: shift,
          waterScope,
          staticWater,
          label: "Doku boya",
        });
        if (out.locked) {
          showDocNotice("Statik su kilitli (F3): su yüzleri korunuyor.");
          return;
        }
        if (out.changedFaces.length > 0) {
          const model = docModelRef.current!;
          for (const fi of out.changedFaces) {
            if (fi < model.faceCount) model.terrain[fi] = out.terrainRaw;
          }
          refreshModelStatsAndTick(model);
          applyHistoryOut(out.history);
          noteTerrainEdit();
          pushConsole(`Doku boyandı: ${out.changedFaces.length} yüz → ${terrainName(out.terrainRaw)}`);
        }
      } catch (e: unknown) {
        showDocNotice(e instanceof Error ? e.message : String(e));
      }
    },
    [
      ensureEditableTerrain,
      brushRadius,
      paintTerrain,
      waterScope,
      staticWater,
      showDocNotice,
      refreshModelStatsAndTick,
      applyHistoryOut,
      pushConsole,
    ],
  );

  const previewFillAt = useCallback(
    async (x: number, y: number) => {
      if (!ensureEditableTerrain()) return;
      const now = performance.now();
      if (now - fillThrottleRef.current < 120) return;
      fillThrottleRef.current = now;
      const d = docRef.current;
      const ws = workspaceRef.current;
      if (!d || !ws) return;
      try {
        const out = await mapApi.fill(ws, d.docId, {
          x,
          y,
          terrain: paintTerrain,
          dryRun: true,
          waterScope,
          staticWater,
        });
        setFillCount(out.locked ? 0 : out.count);
      } catch {
        setFillCount(null);
      }
    },
    [ensureEditableTerrain, paintTerrain, waterScope, staticWater],
  );

  const doFillAt = useCallback(
    async (x: number, y: number) => {
      if (!ensureEditableTerrain()) return;
      const d = docRef.current!;
      const ws = workspaceRef.current!;
      try {
        const dry = await mapApi.fill(ws, d.docId, {
          x,
          y,
          terrain: paintTerrain,
          dryRun: true,
          waterScope,
          staticWater,
        });
        if (dry.locked) {
          showDocNotice("Statik su kilitli (F3): su yüzleri doldurulmaz.");
          return;
        }
        if (dry.count === 0) return;
        if (dry.count > 5000) {
          const ok = await dialogs.confirm(
            `Bu doldurma ${dry.count.toLocaleString("tr-TR")} yüzü değiştirecek (5.000'den büyük).\nDevam edilsin mi?`,
          );
          if (!ok) return;
        }
        const out = await mapApi.fill(ws, d.docId, {
          x,
          y,
          terrain: paintTerrain,
          dryRun: false,
          waterScope,
          staticWater,
          label: "Doldur",
        });
        if (out.locked) {
          showDocNotice("Statik su kilitli (F3).");
          return;
        }
        if (out.changedFaces.length > 0) {
          const model = docModelRef.current!;
          for (const fi of out.changedFaces) {
            if (fi < model.faceCount) model.terrain[fi] = out.terrainRaw;
          }
          refreshModelStatsAndTick(model);
          applyHistoryOut(out.history);
          noteTerrainEdit();
          pushConsole(`Dolduruldu: ${out.count.toLocaleString("tr-TR")} yüz → ${terrainName(out.terrainRaw)}`);
          setFillCount(null);
        }
      } catch (e: unknown) {
        showDocNotice(e instanceof Error ? e.message : String(e));
      }
    },
    [
      ensureEditableTerrain,
      paintTerrain,
      waterScope,
      staticWater,
      showDocNotice,
      refreshModelStatsAndTick,
      applyHistoryOut,
      pushConsole,
    ],
  );

  const handleCopyBorrowed = useCallback(async () => {
    const d = docRef.current;
    const ws = workspaceRef.current;
    if (!d || !ws || !inTauri || borrowedBusy) return;
    setBorrowedBusy(true);
    try {
      const snap = await mapApi.copyBorrowed(ws, d.docId);
      undoOrderRef.current = [];
      redoOrderRef.current = [];
      historyRef.current.clear();
      setHistTick((t) => t + 1);
      setLiveRasterUrl(null);
      loadDocSnapshot(snap);
      setDocError(null);
      pushConsole("map.txt projeye bayt bayt kopyalandı; artık düzenlenebilir.");
      notifyPathRefresh("map.txt");
    } catch (e: unknown) {
      showDocNotice(e instanceof Error ? e.message : String(e));
    } finally {
      setBorrowedBusy(false);
    }
  }, [borrowedBusy, loadDocSnapshot, pushConsole, showDocNotice]);

  const handleReloadDoc = useCallback(
    async (ask = true) => {
      const d = docRef.current;
      const ws = workspaceRef.current;
      if (!d || !ws || !inTauri || docBusy) return;
      if (ask && d.dirty) {
        const ok = await dialogs.confirm(
          "map.txt üzerinde kaydedilmemiş arazi değişiklikleri var.\nYeniden yüklenirse bu değişiklikler kaybolacak ve geçmiş temizlenecek. Devam edilsin mi?",
        );
        if (!ok) return;
      }
      setDocBusy(true);
      try {
        const snap = await mapApi.docReload(ws, d.docId);
        undoOrderRef.current = [];
        redoOrderRef.current = [];
        historyRef.current.clear();
        setHistTick((t) => t + 1);
        setLiveRasterUrl(null);
        loadDocSnapshot(snap);
        setSaveDialogOpen(false);
        pushConsole("map.txt diskten yeniden yüklendi; arazi geçmişi temizlendi.");
      } catch (e: unknown) {
        showDocNotice(e instanceof Error ? e.message : String(e));
      } finally {
        setDocBusy(false);
      }
    },
    [docBusy, loadDocSnapshot, pushConsole, showDocNotice],
  );

  const handleManualRefresh = useCallback(async () => {
    if (loading || saving || exporting) return;
    if (zonesDirty || Object.keys(draftsRef.current).length > 0) {
      const ok = await dialogs.confirm(
        "Kaydedilmemiş harita değişiklikleri var (parti taslakları ve/veya bölgeler).\nYenilenirse bu değişiklikler diskteki hâline dönecek ve geri al geçmişi temizlenecek. Yine de yenilemek istiyor musun?",
      );
      if (!ok) return;
    }
    draftsRef.current = {};
    zonesRef.current = [];
    historyRef.current.clear();
    setHistTick((t) => t + 1);
    setDrafts({});
    setZones([]);
    setSavedZonesJson("[]");
    setSelectedKey(null);
    setSelectedZoneId(null);
    setBaseSelectedId(null);
    setZonesLoadError(null);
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
        // The live terrain session owns the raster/bounds while it is open.
        if (docModelRef.current) return;
        setTerrain(res);
        if (!res) {
          setTerrainImg(null);
          return;
        }
        const img = new Image();
        img.onload = () => {
          if (alive && !docModelRef.current) setTerrainImg(img);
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
    draftsRef.current = {};
    zonesRef.current = [];
    historyRef.current.clear();
    setHistTick((t) => t + 1);
    setDrafts({});
    setSelectedKey(null);
    setBaseSelectedId(null);
    setZones([]);
    setSavedZonesJson("[]");
    setZonesSha(null);
    setZonesLoadError(null);
    setSelectedZoneId(null);
    setDrawingPts([]);
    setTool("select");
    setSaveError(null);
    setSettlementsHidden(false);
    setShowBackups(false);
    fittedRef.current = false;
    undoOrderRef.current = [];
    redoOrderRef.current = [];
    strokeActiveRef.current = false;
    brushQueueRef.current = null;
    setDoc(null);
    setDocModel(null);
    docModelRef.current = null;
    setLiveRasterUrl(null);
    setFillCount(null);
    setSaveDialogOpen(false);
    setDocError(null);
    setMinimapSize("small");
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
      const base = coordsOf(party.fields.find((f) => f.name === "initial_coordinates"));
      if (draft && typeof draft.x === "number" && typeof draft.y === "number") return [draft.x, draft.y];
      return base;
    },
    [drafts],
  );

  const effectiveDirection = useCallback(
    (party: TableRecord): number => {
      const draft = drafts[partyKey(party)];
      if (draft?.direction !== undefined) return normalizeDegrees(draft.direction);
      return normalizeDegrees(readRecordDirection(party) ?? 0);
    },
    [drafts],
  );

  const effectiveIcon = useCallback(
    (party: TableRecord): string => {
      const draft = drafts[partyKey(party)];
      if (draft?.icon !== undefined) return draft.icon;
      return readRecordIcon(party);
    },
    [drafts],
  );

  const effectiveName = useCallback(
    (party: TableRecord): string => {
      const draft = drafts[partyKey(party)];
      if (draft?.name !== undefined && draft.name.trim()) return draft.name;
      return displayName(party);
    },
    [drafts],
  );

  const isPartyDirty = useCallback(
    (party: TableRecord): boolean => {
      const draft = drafts[partyKey(party)];
      if (!draft) return false;
      const baseCoords = coordsOf(party.fields.find((f) => f.name === "initial_coordinates"));
      if (typeof draft.x === "number" && typeof draft.y === "number") {
        if (!baseCoords || Math.abs(baseCoords[0] - draft.x) > 0.0005 || Math.abs(baseCoords[1] - draft.y) > 0.0005) {
          return true;
        }
      }
      if (draft.direction !== undefined) {
        const baseDir = normalizeDegrees(readRecordDirection(party) ?? 0);
        const a = normalizeDegrees(draft.direction);
        const diff = Math.abs(a - baseDir);
        if (Math.min(diff, 360 - diff) > 0.0005) return true;
      }
      if (draft.name !== undefined && draft.name.trim() !== displayName(party).trim()) return true;
      if (draft.icon !== undefined && draft.icon !== readRecordIcon(party)) return true;
      if (draft.faction !== undefined && draft.faction !== readRecordRefText(party, "faction")) return true;
      if (draft.menu !== undefined && draft.menu !== readRecordRefText(party, "menu")) return true;
      return false;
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
      const c = effectiveCoords(party) ?? coords;
      if (contains(c[0], c[1])) {
        inside.push({ id: party.id, name: effectiveName(party), x: c[0], y: c[1], source: "project" });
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
  }, [selectedZone, placed, drafts, visibleBaseParties, effectiveCoords, effectiveName]);

  const project3DPins: Map3DProjectPin[] = useMemo(
    () =>
      placed.map(({ party, coords }) => {
        const c = effectiveCoords(party) ?? coords;
        const rawIcon = effectiveIcon(party);
        const info = iconInfo(rawIcon, party.like || party.kind);
        const key = partyKey(party);
        return {
          id: party.id,
          label: effectiveName(party),
          x: c[0],
          y: c[1],
          kind: party.kind,
          direction: effectiveDirection(party),
          icon: rawIcon,
          iconLabel: info.label,
          color: info.color,
          glyph: info.glyph,
          dirty: isPartyDirty(party),
          selected: selectedKey === key,
          editable: party.mode !== "decompile",
        };
      }),
    [placed, effectiveCoords, effectiveIcon, effectiveName, effectiveDirection, drafts, selectedKey, isPartyDirty],
  );

  const dirtyParties = useMemo(
    () => parties.filter((p) => isPartyDirty(p)),
    [parties, isPartyDirty],
  );

  const minimapParties = useMemo(
    () => [
      ...visibleBaseParties.map((b) => ({
        x: b.x,
        y: b.y,
        color: b.id.startsWith("town_") ? "#eab308" : b.id.startsWith("castle_") ? "#94a3b8" : "#64748b",
      })),
      ...project3DPins.map((p) => ({ x: p.x, y: p.y, color: p.color ?? "#38bdf8" })),
    ],
    [visibleBaseParties, project3DPins],
  );

  const totalDirtyCount = dirtyParties.length + (zonesDirty ? 1 : 0) + (doc?.dirty ? 1 : 0);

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
        "Haritada kaydedilmemiş arazi, konum veya bölge değişiklikleri var.\nDevam edilirse bu değişiklikler silinecek. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard, panelId]);

  const commitDrawing = useCallback(() => {
    if (zonesLoadErrorRef.current) return;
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
      commitEdit(`Bölge ekle: ${id}`, "zone", undefined, (snap) => {
        snap.zones = [...snap.zones, next];
        return snap;
      });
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
      commitEdit(`Rota ekle: ${id}`, "zone", undefined, (snap) => {
        snap.zones = [...snap.zones, next];
        return snap;
      });
      setSelectedZoneId(id);
      setSelectedKey(null);
      setBaseSelectedId(null);
      setRightTab("inspector");
      setDrawingPts([]);
      setTool("select");
      setShowZones(true);
    }
  }, [tool, drawingPts, zones, commitEdit]);

  const undoEdit = useCallback(() => {
    if (undoBusyRef.current || strokeActiveRef.current) return;
    const kind = undoOrderRef.current.pop();
    if (!kind) return;
    if (kind === "terrain") {
      const d = docRef.current;
      const ws = workspaceRef.current;
      if (!d || !ws || !inTauri) {
        undoOrderRef.current.push(kind);
        return;
      }
      undoBusyRef.current = true;
      void mapApi
        .docUndo(ws, d.docId)
        .then((snap) => {
          redoOrderRef.current.push("terrain");
          applySnapshotInPlace(snap);
          setHistTick((t) => t + 1);
          pushConsole(`↶ Geri alındı: ${d.undoLabel ?? "Arazi"}`);
        })
        .catch((e: unknown) => {
          undoOrderRef.current.push(kind);
          showDocNotice(e instanceof Error ? e.message : String(e));
        })
        .finally(() => {
          undoBusyRef.current = false;
        });
      return;
    }
    const entry = historyRef.current.undo();
    if (!entry) return;
    redoOrderRef.current.push("frontend");
    applySnapshot(entry.before);
    pushConsole(`↶ Geri alındı: ${entry.label}`);
  }, [applySnapshot, applySnapshotInPlace, pushConsole, showDocNotice]);

  const redoEdit = useCallback(() => {
    if (undoBusyRef.current || strokeActiveRef.current) return;
    const kind = redoOrderRef.current.pop();
    if (!kind) return;
    if (kind === "terrain") {
      const d = docRef.current;
      const ws = workspaceRef.current;
      if (!d || !ws || !inTauri) {
        redoOrderRef.current.push(kind);
        return;
      }
      undoBusyRef.current = true;
      void mapApi
        .docRedo(ws, d.docId)
        .then((snap) => {
          undoOrderRef.current.push("terrain");
          applySnapshotInPlace(snap);
          setHistTick((t) => t + 1);
          pushConsole(`↷ Yinelendi: ${d.redoLabel ?? "Arazi"}`);
        })
        .catch((e: unknown) => {
          redoOrderRef.current.push(kind);
          showDocNotice(e instanceof Error ? e.message : String(e));
        })
        .finally(() => {
          undoBusyRef.current = false;
        });
      return;
    }
    const entry = historyRef.current.redo();
    if (!entry) return;
    undoOrderRef.current.push("frontend");
    applySnapshot(entry.after);
    pushConsole(`↷ Yinelendi: ${entry.label}`);
  }, [applySnapshot, applySnapshotInPlace, pushConsole, showDocNotice]);

  const startRenameParty = useCallback(
    (party: TableRecord) => {
      if (party.mode === "decompile") return;
      renameCancelRef.current = false;
      setRenamingKey(partyKey(party));
      setRenameValue(effectiveName(party));
      window.setTimeout(() => {
        renameInputRef.current?.focus();
        renameInputRef.current?.select();
      }, 20);
    },
    [effectiveName],
  );

  const commitRenameParty = useCallback(
    (cancel = false) => {
      const key = renamingKey;
      if (!key) return;
      if (cancel) {
        setRenamingKey(null);
        return;
      }
      const party = parties.find((p) => partyKey(p) === key);
      if (!party) {
        setRenamingKey(null);
        return;
      }
      const trimmed = renameValue.trim();
      if (!trimmed) {
        setSaveError("Parti adı boş veya yalnız boşluk olamaz.");
        return;
      }
      setSaveError(null);
      setRenamingKey(null);
      if (trimmed === effectiveName(party)) return;
      commitEdit(`Ad: ${trimmed}`, "rename", undefined, (snap) => {
        snap.drafts[key] = { ...(snap.drafts[key] ?? {}), name: trimmed };
        return snap;
      });
    },
    [renamingKey, renameValue, parties, effectiveName, commitEdit],
  );

  const rotatePartyStep = useCallback(
    (party: TableRecord, delta: number) => {
      if (party.mode === "decompile") return;
      const key = partyKey(party);
      const next = normalizeDegrees(effectiveDirection(party) + delta);
      commitEdit(`Döndür: ${effectiveName(party)}`, "rotate", undefined, (snap) => {
        snap.drafts[key] = { ...(snap.drafts[key] ?? {}), direction: next };
        return snap;
      });
    },
    [effectiveDirection, effectiveName, commitEdit],
  );

  const setPartyDirectionDraft = useCallback(
    (party: TableRecord, deg: number) => {
      if (!Number.isFinite(deg) || party.mode === "decompile") return;
      const key = partyKey(party);
      const next = normalizeDegrees(deg);
      commitEdit(`Yön: ${effectiveName(party)}`, "rotate", `dir:${key}`, (snap) => {
        snap.drafts[key] = { ...(snap.drafts[key] ?? {}), direction: next };
        return snap;
      });
    },
    [effectiveName, commitEdit],
  );

  const cyclePartyIcon = useCallback(
    (party: TableRecord, dir: 1 | -1) => {
      if (party.mode === "decompile") return;
      const key = partyKey(party);
      const cur = effectiveIcon(party);
      const next = cycleIconSameFamily(cur, dir, party.like || party.kind || "town");
      if (next === cur) return;
      commitEdit(`İkon: ${effectiveName(party)}`, "icon", undefined, (snap) => {
        snap.drafts[key] = { ...(snap.drafts[key] ?? {}), icon: next };
        return snap;
      });
    },
    [effectiveIcon, effectiveName, commitEdit],
  );

  const snapStepFor = useCallback(
    (v: number): number => round2(snapEnabled ? snapValue(v, SNAP_STEP) : v),
    [snapEnabled],
  );
  const clampToTerrain = useCallback(
    (x: number, y: number): [number, number] => {
      let nx = x;
      let ny = y;
      if (terrain) {
        nx = Math.min(terrain.maxX, Math.max(terrain.minX, nx));
        ny = Math.min(terrain.maxY, Math.max(terrain.minY, ny));
      }
      return [nx, ny];
    },
    [terrain],
  );

  const moveSelectedToGround = useCallback(() => {
    if (!selected || selected.mode === "decompile") return;
    const key = partyKey(selected);
    const ground =
      (viewMode === "3d" ? ground3DRef.current : cursorWorld) ??
      ground3DRef.current ??
      cursorWorld;
    if (!ground) {
      pushConsole("İmleç zeminde bir noktada değil; G için haritanın üzerine gelin.");
      return;
    }
    const [cx, cy] = clampToTerrain(snapStepFor(ground[0]), snapStepFor(ground[1]));
    commitEdit(`Taşı: ${effectiveName(selected)}`, "move", undefined, (snap) => {
      snap.drafts[key] = { ...(snap.drafts[key] ?? {}), x: cx, y: cy };
      return snap;
    });
    pushConsole(`✔ ${effectiveName(selected)} → (${cx}, ${cy}) taslağına taşındı (Kaydet ile yazılır)`);
  }, [selected, viewMode, cursorWorld, clampToTerrain, snapStepFor, commitEdit, effectiveName, pushConsole]);

  // Keyboard shortcuts: drawing controls + tools (V/P/C/R/N) + party tools ([ ] + - G Enter) + Y hide + undo/redo.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (suspendedRef.current) return;
      const target = e.target as HTMLElement | null;
      const inInput =
        target != null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);
      if (e.key === "Escape") {
        if (renamingKey) {
          commitRenameParty(true);
          return;
        }
        setDrawingPts([]);
        setPendingPlace(null);
        setTool("select");
        return;
      }
      if (!inInput && (e.ctrlKey || e.metaKey) && !e.altKey) {
        const k = e.key.toLowerCase();
        if (k === "z") {
          e.preventDefault();
          if (e.shiftKey) redoEdit();
          else undoEdit();
          return;
        }
        if (k === "y") {
          e.preventDefault();
          redoEdit();
          return;
        }
      }
      if (inInput || e.ctrlKey || e.metaKey || e.altKey) return;
      const k = e.key.toLowerCase();
      if (e.key === "F5") {
        e.preventDefault();
        if (docRef.current) setSaveDialogOpen(true);
        return;
      }
      if (e.key === "F6") {
        e.preventDefault();
        void handleReloadDoc(true);
        return;
      }
      if (e.key === "F3") {
        e.preventDefault();
        setStaticWater((v) => !v);
        return;
      }
      if (k === "w") {
        e.preventDefault();
        setShowWireframe((v) => !v);
        return;
      }
      if (e.code === "Space") {
        e.preventDefault();
        setMinimapSize((s) => MINIMAP_ORDER[(MINIMAP_ORDER.indexOf(s) + 1) % MINIMAP_ORDER.length]!);
        return;
      }
      if ((tool === "paint" || tool === "fill") && e.key >= "1" && e.key <= "9") {
        const q = QUICK_PALETTE[Number.parseInt(e.key, 10) - 1];
        if (q) {
          e.preventDefault();
          setPaintTerrain(q.code);
          return;
        }
      }
      if (TERRAIN_TOOL_SET.has(tool) && (e.key === "+" || e.key === "=" || e.key === "-" || e.key === "_")) {
        e.preventDefault();
        const down = e.key === "-" || e.key === "_";
        if (e.shiftKey) {
          setBrushStrength((v) => Math.max(0.02, Math.min(1, Math.round((v + (down ? -0.05 : 0.05)) * 100) / 100)));
        } else {
          setBrushRadius((v) => Math.max(1, Math.min(120, Math.round(down ? v / 1.2 : v * 1.2))));
        }
        return;
      }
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
      if (k === "y") {
        e.preventDefault();
        setSettlementsHidden((v) => !v);
        return;
      }
      if (selected && selected.mode !== "decompile") {
        if (e.key === "[" || e.key === "{") {
          e.preventDefault();
          rotatePartyStep(selected, e.shiftKey ? -1 : -15);
          return;
        }
        if (e.key === "]" || e.key === "}") {
          e.preventDefault();
          rotatePartyStep(selected, e.shiftKey ? 1 : 15);
          return;
        }
        if (tool === "select" && (e.key === "+" || e.key === "=")) {
          e.preventDefault();
          cyclePartyIcon(selected, 1);
          return;
        }
        if (tool === "select" && (e.key === "-" || e.key === "_")) {
          e.preventDefault();
          cyclePartyIcon(selected, -1);
          return;
        }
        if (k === "g" && !e.shiftKey) {
          e.preventDefault();
          moveSelectedToGround();
          return;
        }
        if (e.key === "Enter" && tool === "select") {
          e.preventDefault();
          startRenameParty(selected);
          return;
        }
      } else if (baseSelectedId && (e.key === "[" || e.key === "]" || k === "g" || e.key === "Enter")) {
        pushConsole("Native yerleşim salt okunurdur; önce 'Projede Ez ve Düzenle' kullanın.");
        return;
      }
      if (k === "h" || k === "t" || k === "f" || k === "s") {
        e.preventDefault();
        setTool(k === "h" ? "height" : k === "t" ? "paint" : k === "f" ? "fill" : "smooth");
        setDrawingPts([]);
        setPendingPlace(null);
        setFillCount(null);
        return;
      }
      if (viewMode !== "2d") return;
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
  }, [
    tool,
    drawingPts.length,
    commitDrawing,
    viewMode,
    isDecompileProject,
    renamingKey,
    commitRenameParty,
    undoEdit,
    redoEdit,
    selected,
    baseSelectedId,
    rotatePartyStep,
    cyclePartyIcon,
    moveSelectedToGround,
    startRenameParty,
    pushConsole,
    handleReloadDoc,
  ]);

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
    if ((!Number.isFinite(minX) || placed.length < 3) && showBaseEff && visibleBaseParties.length > 0) {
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
  }, [placed, effectiveCoords, visibleBaseParties, showBaseEff, terrain, size]);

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

    const dirtyKeySet = new Set(dirtyParties.map((p) => partyKey(p)));

    // Native base layer: clean settlements (hidden `{!}` / `pf_disabled` dummies filtered out).
    if (showBaseEff) {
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

    // Project parties layer (family glyph + colour + direction arrow + rotation handle)
    const drawPinGlyph = (
      glyph: "diamond" | "square" | "triangle" | "tent" | "star" | "dot",
      sx: number,
      sy: number,
      r: number,
      color: string,
      isSelected: boolean,
    ) => {
      ctx.save();
      ctx.translate(sx, sy);
      ctx.fillStyle = color;
      ctx.strokeStyle = isSelected ? "#ffffff" : "rgba(0,0,0,0.7)";
      ctx.lineWidth = isSelected ? 2.2 : 1.4;
      ctx.beginPath();
      switch (glyph) {
        case "square":
          ctx.rect(-r * 0.85, -r * 0.85, r * 1.7, r * 1.7);
          break;
        case "triangle":
          ctx.moveTo(0, -r * 1.08);
          ctx.lineTo(r, r * 0.82);
          ctx.lineTo(-r, r * 0.82);
          ctx.closePath();
          break;
        case "tent":
          ctx.moveTo(0, -r * 1.12);
          ctx.lineTo(r * 1.08, r * 0.88);
          ctx.lineTo(0, r * 0.42);
          ctx.lineTo(-r * 1.08, r * 0.88);
          ctx.closePath();
          break;
        case "star":
          for (let i = 0; i < 10; i++) {
            const ang = -Math.PI / 2 + (i * Math.PI) / 5;
            const rad = i % 2 === 0 ? r * 1.18 : r * 0.52;
            const px = Math.cos(ang) * rad;
            const py = Math.sin(ang) * rad;
            if (i === 0) ctx.moveTo(px, py);
            else ctx.lineTo(px, py);
          }
          ctx.closePath();
          break;
        case "diamond":
          ctx.moveTo(0, -r * 1.05);
          ctx.lineTo(r * 0.9, 0);
          ctx.lineTo(0, r * 1.05);
          ctx.lineTo(-r * 0.9, 0);
          ctx.closePath();
          break;
        case "dot":
        default:
          ctx.arc(0, 0, r * 0.78, 0, Math.PI * 2);
          break;
      }
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    };

    if (showProjectEff) for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (!c) continue;
      const [sx, sy] = toScreen(c[0], c[1]);
      if (sx < -40 || sx > size.w + 40 || sy < -40 || sy > size.h + 40) continue;
      const pKey = partyKey(party);
      const isSelected = selected !== null && partyKey(selected) === pKey;
      const pName = effectiveName(party);
      const pIcon = effectiveIcon(party);
      const pInfo = iconInfo(pIcon, party.like || party.kind);
      const pDir = effectiveDirection(party);
      const rad = (pDir * Math.PI) / 180;
      const dimmed =
        needle !== "" &&
        !party.id.toLowerCase().includes(needle) &&
        !pName.toLowerCase().includes(needle);
      const isDirty = dirtyKeySet.has(pKey);
      ctx.globalAlpha = dimmed ? 0.25 : 1;

      // Direction arrow / rotation handle.
      const arrowLen = isSelected ? 34 : 15;
      const ax = sx + Math.sin(rad) * arrowLen;
      const ay = sy - Math.cos(rad) * arrowLen;
      ctx.save();
      ctx.strokeStyle = isSelected ? accent : pInfo.color;
      ctx.fillStyle = isSelected ? accent : pInfo.color;
      ctx.lineWidth = isSelected ? 2 : 1.4;
      ctx.globalAlpha = (dimmed ? 0.25 : isSelected ? 0.95 : 0.75);
      ctx.beginPath();
      ctx.moveTo(sx + Math.sin(rad) * 7, sy - Math.cos(rad) * 7);
      ctx.lineTo(ax, ay);
      ctx.stroke();
      // Arrowhead at the pin end of the direction line.
      const headDist = isSelected ? 20 : 11;
      const hx = sx + Math.sin(rad) * headDist;
      const hy = sy - Math.cos(rad) * headDist;
      ctx.beginPath();
      ctx.moveTo(hx + Math.sin(rad) * 4, hy - Math.cos(rad) * 4);
      ctx.lineTo(hx - Math.cos(rad) * 3.2 - Math.sin(rad) * 2, hy - Math.sin(rad) * 3.2 + Math.cos(rad) * 2);
      ctx.lineTo(hx + Math.cos(rad) * 3.2 - Math.sin(rad) * 2, hy + Math.sin(rad) * 3.2 + Math.cos(rad) * 2);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
      if (isSelected && party.mode !== "decompile") {
        ctx.save();
        ctx.globalAlpha = 1;
        ctx.beginPath();
        ctx.arc(ax, ay, 5.5, 0, Math.PI * 2);
        ctx.fillStyle = "#ffffff";
        ctx.fill();
        ctx.strokeStyle = accent;
        ctx.lineWidth = 2;
        ctx.stroke();
        ctx.restore();
      }

      // Icon-family glyph.
      drawPinGlyph(pInfo.glyph, sx, sy, isSelected ? 9 : 6.5, pInfo.color, isSelected);
      if (isDirty) {
        ctx.beginPath();
        ctx.arc(sx + 8, sy - 8, 3.2, 0, Math.PI * 2);
        ctx.fillStyle = "#f59e0b";
        ctx.fill();
        ctx.strokeStyle = "rgba(0,0,0,0.55)";
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      ctx.save();
      ctx.shadowColor = theme === "dark" ? "rgba(0,0,0,0.9)" : "rgba(255,255,255,0.9)";
      ctx.shadowBlur = 3;
      ctx.fillStyle = textStrong;
      ctx.font = "600 11.5px Inter, system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(renamingKey === pKey ? "" : pName, sx, sy + 19);
      ctx.restore();
      ctx.globalAlpha = 1;
    }

    // --- S16: 2D wireframe overlay (same W toggle as 3D), viewport-culled ---
    if (showWireframe && docModel && showTerrain) {
      const v = docModel.verts;
      ctx.save();
      ctx.strokeStyle = theme === "dark" ? "rgba(255,255,255,0.20)" : "rgba(10,20,30,0.28)";
      ctx.lineWidth = Math.max(0.35, Math.min(1.1, view.scale * 0.08));
      ctx.beginPath();
      const pad = 40;
      for (let f = 0; f < docModel.faceCount; f++) {
        const start = docModel.offsets[f]!;
        const end = docModel.offsets[f + 1]!;
        const n = end - start;
        if (n < 3) continue;
        let minX = Infinity;
        let maxX = -Infinity;
        let minY = Infinity;
        let maxY = -Infinity;
        for (let i = start; i < end; i++) {
          const vi = docModel.indices[i]! * 3;
          const x = v[vi]!;
          const y = v[vi + 1]!;
          if (x < minX) minX = x;
          if (x > maxX) maxX = x;
          if (y < minY) minY = y;
          if (y > maxY) maxY = y;
        }
        const [bx0, by0] = toScreen(minX, maxY);
        const [bx1, by1] = toScreen(maxX, minY);
        if (bx1 < -pad || bx0 > size.w + pad || by1 < -pad || by0 > size.h + pad) continue;
        for (let k = 0; k < n; k++) {
          const a = docModel.indices[start + k]! * 3;
          const b = docModel.indices[start + ((k + 1) % n)]! * 3;
          const [ax, ay] = toScreen(v[a]!, v[a + 1]!);
          const [cx2, cy2] = toScreen(v[b]!, v[b + 1]!);
          ctx.moveTo(ax, ay);
          ctx.lineTo(cx2, cy2);
        }
      }
      ctx.stroke();
      ctx.restore();
    }

    // --- S16: terrain brush ring at cursor (2D) ---
    if (TERRAIN_TOOL_SET.has(tool) && cursorWorld) {
      const [csx, csy] = toScreen(cursorWorld[0], cursorWorld[1]);
      const rpx = Math.max(2, brushRadius * view.scale);
      ctx.save();
      ctx.beginPath();
      ctx.arc(csx, csy, tool === "fill" ? Math.min(rpx, 10) : rpx, 0, Math.PI * 2);
      ctx.strokeStyle = tool === "paint" || tool === "fill" ? "#f59e0b" : "#38bdf8";
      ctx.lineWidth = 1.6;
      ctx.setLineDash([5, 3]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.globalAlpha = 0.09;
      ctx.fillStyle = ctx.strokeStyle;
      ctx.fill();
      ctx.restore();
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
    showBaseEff,
    showProjectEff,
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
    effectiveName,
    effectiveIcon,
    effectiveDirection,
    renamingKey,
    showWireframe,
    docModel,
    terrainTick,
    brushRadius,
  ]);

  // --- pointer interaction ----------------------------------------------------
  const canvasPos = (e: ReactPointerEvent<HTMLCanvasElement>): [number, number] => {
    const r = e.currentTarget.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const hitParty = (sx: number, sy: number): TableRecord | null => {
    if (!showProjectEff) return null;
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
    if (!showBaseEff) return null;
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

    // S16 terrain tools: height/smooth brush drag, paint click/brush drag, fill click.
    if (TERRAIN_TOOL_SET.has(tool)) {
      if (!ensureEditableTerrain()) return;
      if (tool === "paint") {
        void doPaintAt(wx, wy, e.shiftKey);
        return;
      }
      if (tool === "fill") {
        void doFillAt(wx, wy);
        return;
      }
      e.currentTarget.setPointerCapture(e.pointerId);
      dragRef.current = { pointerId: e.pointerId, kind: "brush", flattenTarget: null };
      brushPointerRef.current = { pointerId: e.pointerId, moved: false };
      void startTerrainBrush(tool as TerrainTool, wx, wy, e.shiftKey);
      return;
    }

    if (zonesLoadErrorRef.current && (tool === "polygon" || tool === "route" || tool === "circle")) {
      pushConsole("Harita bölgeleri dosyası bozuk; önce 'Bozuğu yedekle ve sıfırdan başla' seçeneğini kullanın.");
      return;
    }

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
        commitEdit(`Daire ekle: ${id}`, "zone", undefined, (snap) => {
          snap.zones = [...snap.zones, next];
          return snap;
        });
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
    if (showZones && selectedZone && !zonesLoadErrorRef.current) {
      if (selectedZone.kind === "circle" && selectedZone.points.length >= 1) {
        const [cx, cy] = selectedZone.points[0]!;
        const [csx, csy] = toScreen(cx, cy);
        const sr = selectedZone.radius * view.scale;
        if (Math.hypot(sx - (csx + sr), sy - csy) <= 11) {
          e.currentTarget.setPointerCapture(e.pointerId);
          startSnapRef.current = cloneSnapshot(currentSnapshot());
          dragRef.current = { pointerId: e.pointerId, kind: "circle-radius", zoneId: selectedZone.id };
          return;
        }
      }
      for (let i = 0; i < selectedZone.points.length; i++) {
        const [vx, vy] = toScreen(selectedZone.points[i]![0], selectedZone.points[i]![1]);
        if (Math.hypot(sx - vx, sy - vy) <= 10) {
          e.currentTarget.setPointerCapture(e.pointerId);
          startSnapRef.current = cloneSnapshot(currentSnapshot());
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

    // Rotation handle of the selected project party (2D).
    if (selected && selected.mode !== "decompile") {
      const sc = effectiveCoords(selected);
      if (sc) {
        const [psx, psy] = toScreen(sc[0], sc[1]);
        const rad = (effectiveDirection(selected) * Math.PI) / 180;
        const hx = psx + Math.sin(rad) * 34;
        const hy = psy - Math.cos(rad) * 34;
        if (Math.hypot(sx - hx, sy - hy) <= 11) {
          e.currentTarget.setPointerCapture(e.pointerId);
          startSnapRef.current = cloneSnapshot(currentSnapshot());
          dragRef.current = {
            pointerId: e.pointerId,
            kind: "rotate",
            key: partyKey(selected),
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
          startSnapRef.current = cloneSnapshot(currentSnapshot());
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
    if (drag?.kind === "brush") {
      if (brushPointerRef.current) brushPointerRef.current.moved = true;
      if (tool === "height" || tool === "smooth") moveTerrainBrush(wx, wy);
      return;
    }
    if (!drag && TERRAIN_TOOL_SET.has(tool)) {
      if (tool === "fill") void previewFillAt(wx, wy);
      return;
    }
    if (!drag || drag.pointerId !== e.pointerId) return;
    if (drag.kind === "pan") {
      setView((v) => ({
        ...v,
        cx: drag.baseCx - (sx - drag.startX) / v.scale,
        cy: drag.baseCy + (sy - drag.startY) / v.scale,
      }));
    } else if (drag.kind === "node") {
      const [cx, cy] = clampToTerrain(snapStepFor(wx + drag.offX), snapStepFor(wy + drag.offY));
      setDraftsBoth((prev) => ({
        ...prev,
        [drag.key]: { ...(prev[drag.key] ?? {}), x: cx, y: cy },
      }));
    } else if (drag.kind === "rotate") {
      const party = parties.find((p) => partyKey(p) === drag.key);
      const c = party ? effectiveCoords(party) : null;
      if (c) {
        const dx = wx - c[0];
        const dy = wy - c[1];
        if (Math.hypot(dx, dy) > 0.001) {
          const deg = normalizeDegrees((Math.atan2(dx, dy) * 180) / Math.PI);
          const snapped = snapEnabled ? Math.round(deg) : Math.round(deg * 10) / 10;
          const nextDeg = normalizeDegrees(snapped);
          setDraftsBoth((prev) => ({
            ...prev,
            [drag.key]: { ...(prev[drag.key] ?? {}), direction: nextDeg },
          }));
        }
      }
    } else if (drag.kind === "zone-vertex") {
      const nx = round2(wx);
      const ny = round2(wy);
      setZonesBoth((prev) =>
        prev.map((z) => {
          if (z.id !== drag.zoneId) return z;
          const pts = z.points.map((p, idx) => (idx === drag.index ? ([nx, ny] as [number, number]) : p));
          return { ...z, points: pts };
        }),
      );
    } else if (drag.kind === "circle-radius") {
      setZonesBoth((prev) =>
        prev.map((z) => {
          if (z.id !== drag.zoneId || z.points.length === 0) return z;
          const [cx, cy] = z.points[0]!;
          return { ...z, radius: Math.max(0.5, round2(Math.hypot(wx - cx, wy - cy))) };
        }),
      );
    }
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== e.pointerId) return;
    dragRef.current = null;
    if (drag.kind === "brush") {
      brushPointerRef.current = null;
      void endTerrainBrush();
      return;
    }
    if (drag.kind === "node" || drag.kind === "rotate") {
      const party = parties.find((p) => partyKey(p) === drag.key);
      const label = party ? effectiveName(party) : drag.key;
      if (drag.kind === "node") finishInteraction(`Taşı: ${label}`, "move");
      else finishInteraction(`Döndür: ${label}`, "rotate");
    } else if (drag.kind === "zone-vertex") {
      finishInteraction("Bölge köşesi taşı", "zone");
    } else if (drag.kind === "circle-radius") {
      finishInteraction("Daire yarıçapı", "zone");
    } else {
      startSnapRef.current = null;
    }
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
    if (!workspace || saving || exporting) return;
    if (totalDirtyCount === 0 && !zonesLoadError) return;
    const wsAtStart = workspace;
    const zonesSnapshot = zonesRef.current;
    const shouldSaveZones = zonesDirty && !zonesLoadErrorRef.current;
    const draftsSnapshot = draftsRef.current;
    const dirtyNow = parties.filter((p) => isPartyDirty(p));
    setSaving(true);
    setSaveError(null);
    const failures: string[] = [];
    const submitted = new Map<string, PartyDraft>();
    let savedParties = 0;
    let savedFieldCount = 0;
    let firstSavedPath = "";

    for (const party of dirtyNow) {
      if (party.mode === "decompile") {
        failures.push(`${party.id}: decompile çıktısı düzenlenemez`);
        continue;
      }
      if (party.mode !== "new" && party.mode !== "override") {
        failures.push(`${party.id}: bilinmeyen kayıt kipi (${party.mode})`);
        continue;
      }
      const key = partyKey(party);
      const draft = draftsSnapshot[key];
      if (!draft) continue;
      const fields: PartyFieldEdit[] = [];
      const baseCoords = coordsOf(party.fields.find((f) => f.name === "initial_coordinates"));
      if (
        typeof draft.x === "number" &&
        typeof draft.y === "number" &&
        (!baseCoords ||
          Math.abs(baseCoords[0] - draft.x) > 0.0005 ||
          Math.abs(baseCoords[1] - draft.y) > 0.0005)
      ) {
        fields.push({
          name: "initial_coordinates",
          text: `(${fmtMilli(Math.round(draft.x * 1000))}, ${fmtMilli(Math.round(draft.y * 1000))})`,
        });
      }
      if (draft.direction !== undefined) {
        const baseDir = normalizeDegrees(readRecordDirection(party) ?? 0);
        const nextDir = normalizeDegrees(draft.direction);
        const diff = Math.abs(nextDir - baseDir);
        if (Math.min(diff, 360 - diff) > 0.0005) {
          fields.push({ name: "direction", text: fmtDegreesText(nextDir) });
        }
      }
      if (draft.name !== undefined && draft.name.trim() !== displayName(party).trim()) {
        fields.push({ name: "name", text: quoteKitText(draft.name.trim()) });
      }
      if (draft.icon !== undefined && draft.icon !== readRecordIcon(party)) {
        fields.push({ name: "icon", text: draft.icon });
      }
      if (draft.faction !== undefined && draft.faction !== readRecordRefText(party, "faction")) {
        fields.push({ name: "faction", text: draft.faction });
      }
      if (draft.menu !== undefined && draft.menu !== readRecordRefText(party, "menu")) {
        fields.push({ name: "menu", text: draft.menu });
      }
      if (fields.length === 0) continue;
      try {
        await mapApi.updatePartyFields(wsAtStart, party.file, party.mode, party.id, fields);
        submitted.set(key, { ...draft });
        savedParties += 1;
        savedFieldCount += fields.length;
        if (!firstSavedPath) firstSavedPath = party.file;
      } catch (e: unknown) {
        failures.push(`${party.id}: ${e instanceof Error ? e.message : String(e)}`);
      }
    }

    let savedZonesOk = false;
    if (shouldSaveZones && workspaceRef.current === wsAtStart) {
      try {
        const res = await mapApi.saveZones(
          wsAtStart,
          { version: 1, zones: zonesSnapshot },
          zonesSha,
          false,
        );
        if (workspaceRef.current === wsAtStart) {
          setSavedZonesJson(JSON.stringify(res.zones));
          savedZonesOk = true;
          try {
            const meta = await mapApi.loadZones(wsAtStart);
            if (workspaceRef.current === wsAtStart) setZonesSha(meta.sha256 ?? null);
          } catch {
            /* next save without expected hash is still backed up + validated */
          }
        }
      } catch (e: unknown) {
        failures.push(`Bölgeler: ${e instanceof Error ? e.message : String(e)}`);
      }
    } else if (zonesDirty && zonesLoadErrorRef.current) {
      failures.push(
        "Bölgeler: map_zones.json bozuk/desteklenmeyen sürümde; önce 'Bozuğu yedekle ve sıfırdan başla' seçeneğini kullanın.",
      );
    }

    setSaving(false);
    if (savedParties > 0) {
      pushConsole(
        `✔ Harita: ${savedParties} parti kaydedildi (${savedFieldCount} alan · yedekli atomik yazım)`,
      );
      notifyPathRefresh(firstSavedPath);
    }
    if (savedZonesOk) pushConsole(`✔ Harita: ${zonesSnapshot.length} bölge/rota kaydedildi (.uw-studio/map_zones.json)`);
    if (failures.length > 0 && workspaceRef.current === wsAtStart) setSaveError(failures.join("\n"));

    // Reload ONLY parties after a party write so rejected or concurrent zone edits stay intact.
    if (savedParties > 0 && workspaceRef.current === wsAtStart) {
      const ok = await load({ includeZones: false });
      if (ok && workspaceRef.current === wsAtStart) {
        // Line numbers can shift when earlier edits inserted lines in the same file:
        // remap surviving drafts (and selection) to the refreshed record keys.
        let refreshedParties: TableRecord[] = [];
        try {
          const refreshed = await api.tableProjectRecords(wsAtStart, "parties");
          refreshedParties = refreshed.tables.parties ?? [];
        } catch {
          refreshedParties = parties;
        }
        const rebuildKey = (oldKey: string): string => {
          const [file, , kind, id, mode] = oldKey.split("::");
          if (!file || !kind || !id || !mode) return oldKey;
          const match = refreshedParties.find(
            (p) => p.file === file && p.kind === kind && p.id === id && p.mode === mode,
          );
          return match ? partyKey(match) : oldKey;
        };
        const next: DraftMap = {};
        for (const [oldKey, draft] of Object.entries(draftsRef.current)) {
          const sent = submitted.get(oldKey);
          if (sent && JSON.stringify(sent) === JSON.stringify(draft)) continue;
          next[rebuildKey(oldKey)] = draft;
        }
        draftsRef.current = next;
        setDrafts(next);
        if (selectedKey) {
          const mapped = rebuildKey(selectedKey);
          if (mapped !== selectedKey) setSelectedKey(mapped);
        }
        void refreshPendingImports(wsAtStart);
      }
    }
  };

  const resetCorruptZones = async () => {
    if (!workspace || saving) return;
    const ok = await dialogs.confirm(
      "Bozuk .uw-studio/map_zones.json dosyası önce .uw-studio/backups/map/ klasörüne yedeklenecek, ardından boş bölge listesiyle değiştirilecek.\n\nDevam edilsin mi?",
    );
    if (!ok) return;
    setSaving(true);
    setSaveError(null);
    try {
      await mapApi.saveZones(workspace, { version: 1, zones: [] }, null, true);
      const out = await mapApi.loadZones(workspace);
      if (workspaceRef.current !== workspace) return;
      const zs = out.zones ?? [];
      zonesRef.current = zs;
      setZones(zs);
      setSavedZonesJson(JSON.stringify(zs));
      setZonesSha(out.sha256 ?? null);
      setZonesLoadError(null);
      historyRef.current.clear();
      setHistTick((t) => t + 1);
      pushConsole("✔ Bozuk bölge dosyası yedeklendi (.uw-studio/backups/map) ve sıfırdan başlandı.");
      notifyPathRefresh(".uw-studio/map_zones.json");
    } catch (e: unknown) {
      setSaveError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const syncMainImports = async () => {
    if (!workspace || syncingImports) return;
    setSyncingImports(true);
    setSaveError(null);
    try {
      const added = await api.mapSyncMainImports(workspace);
      if (workspaceRef.current !== workspace) return;
      if (added.length > 0) {
        pushConsole(`✔ main.uw eşitlendi: ${added.map((m) => `import ${m}`).join(", ")} (yedekli atomik yazım)`);
        notifyPathRefresh("main.uw");
      } else {
        pushConsole("✔ Importları Eşitle: main.uw zaten güncel (eklenecek import yok).");
      }
      await refreshPendingImports(workspace);
    } catch (e: unknown) {
      if (workspaceRef.current !== workspace) return;
      const msg = e instanceof Error ? e.message : String(e);
      setSaveError(`Importları Eşitleme: ${msg}`);
      pushConsole(`✖ Importlar eşitlenemedi: ${msg}`);
    } finally {
      setSyncingImports(false);
    }
  };

  const handlePartySavedReload = async () => {
    if (!workspace) return;
    const oldSelected = selectedKey;
    await load({ includeZones: false });
    if (workspaceRef.current !== workspace) return;
    if (oldSelected) {
      const [file, , kind, id, mode] = oldSelected.split("::");
      try {
        const refreshed = await api.tableProjectRecords(workspace, "parties");
        const list = refreshed.tables.parties ?? [];
        const findMatch = (key: string): TableRecord | undefined => {
          const [f, , k, pid, m] = key.split("::");
          if (!f || !k || !pid || !m) return undefined;
          return list.find((p) => p.file === f && p.kind === k && p.id === pid && p.mode === m);
        };
        const match = file && kind && id && mode ? findMatch(oldSelected) : undefined;
        if (match) setSelectedKey(partyKey(match));
        const next: DraftMap = {};
        for (const [k, d] of Object.entries(draftsRef.current)) {
          const m2 = findMatch(k);
          next[m2 ? partyKey(m2) : k] = d;
        }
        draftsRef.current = next;
        setDrafts(next);
      } catch {
        /* keep current keys if refresh fails */
      }
    }
    void refreshPendingImports(workspace);
  };

  const saveSelectedPartyFields = async (party: TableRecord, fields: TableSaveFieldInput[]): Promise<void> => {
    if (!workspace) throw new Error("Çalışma alanı yok.");
    if (party.mode !== "new" && party.mode !== "override") {
      throw new Error(`${party.id}: bu kayıt kipi düzenlenemez (${party.mode}).`);
    }
    await mapApi.updatePartyFields(
      workspace,
      party.file,
      party.mode,
      party.id,
      fields.map((f) => ({ name: f.name, text: f.text })),
    );
    notifyPathRefresh(party.file);
    pushConsole(
      `✔ Harita: party.${party.id} güncellendi (${fields.map((f) => f.name).join(", ")} · yedekli atomik yazım)`,
    );
    void refreshPendingImports(workspace);
  };

  const exportUwZones = async (openAfter: boolean) => {
    if (!workspace || exporting || saving) return;
    if (zonesLoadErrorRef.current) {
      setSaveError("Bölge dosyası bozuk/desteklenmeyen sürümde; önce yedekleyip sıfırdan başlayın.");
      return;
    }
    const wsAtStart = workspace;
    const zonesSnapshot = zonesRef.current;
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
      try {
        const meta = await mapApi.loadZones(wsAtStart);
        if (workspaceRef.current === wsAtStart) setZonesSha(meta.sha256 ?? null);
      } catch {
        /* keep current sha; next save is still backed up + validated */
      }
      void refreshPendingImports(wsAtStart);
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
    if (!selectedZoneId || zonesLoadErrorRef.current) return;
    const targetId = selectedZoneId;
    commitEdit("Bölge düzenle", "zone", `zone:${targetId}`, (snap) => {
      snap.zones = snap.zones.map((z) => (z.id === targetId ? { ...z, ...patch } : z));
      return snap;
    });
    if (patch.id && patch.id !== targetId) {
      setSelectedZoneId(patch.id);
    }
  };

  const deleteZoneById = (id: string) => {
    if (zonesLoadErrorRef.current) return;
    commitEdit("Bölge sil", "zone", undefined, (snap) => {
      snap.zones = snap.zones.filter((z) => z.id !== id);
      return snap;
    });
    setHiddenZoneIds((prev) => {
      if (!prev.has(id)) return prev;
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
    if (selectedZoneId === id) setSelectedZoneId(null);
  };

  const handleOverrideNativeParty = async (np: NativeParty, edits?: NativeOverrideEdits) => {
    if (!workspace || authoringBusy) return;
    const nx = edits?.x !== undefined ? round2(edits.x) : round2(np.x);
    const ny = edits?.y !== undefined ? round2(edits.y) : round2(np.y);
    const changedLines: string[] = [];
    if (edits?.name) changedLines.push(`name = "${edits.name}"`);
    if (edits?.direction !== undefined) changedLines.push(`direction = ${fmtDegreesText(normalizeDegrees(edits.direction))}`);
    if (edits?.icon) changedLines.push(`party_flags = { icon = ${edits.icon} }`);
    if (edits?.faction) changedLines.push(`faction = ${edits.faction}`);
    if (edits?.menu) changedLines.push(`menu = ${edits.menu}`);
    if (edits?.x !== undefined || edits?.y !== undefined) {
      changedLines.push(`initial_coordinates = (${nx}, ${ny})`);
    }
    if (changedLines.length === 0 && !edits) changedLines.push(`initial_coordinates = (${nx}, ${ny})`);
    const ok = await dialogs.confirm(
      `“${np.name}” (party.${np.id}) Native kaydı projede ezilecek.\n\nYazılacak alanlar (override party.${np.id}):\n• ${changedLines.join("\n• ")}\n\nDosya: map_overrides.uw · mevcut hâl .uw-studio/backups/map klasörüne yedeklenir, atomik yazılır.\n\nDevam edilsin mi?`,
    );
    if (!ok) return;
    setAuthoringBusy(true);
    setSaveError(null);
    try {
      const res = await mapApi.upsertParty(
        workspace,
        "override",
        np.id,
        edits?.name ?? null,
        null,
        nx,
        ny,
        {
          direction: edits?.direction ?? null,
          icon: edits?.icon ?? null,
          faction: edits?.faction ?? null,
          menu: edits?.menu ?? null,
          expectedSha256: undefined,
        },
      );
      pushConsole(
        `✔ Harita: ${res.path}:${res.line} -> override party.${res.id} yazıldı (${changedLines.length} alan · yedekli atomik)`,
      );
      notifyPathRefresh(res.path);
      const refreshed = await api.tableProjectRecords(workspace, "parties");
      if (workspaceRef.current === workspace) {
        setData(refreshed);
        const created = (refreshed.tables.parties ?? []).find((p) => p.id === res.id && p.mode === "override");
        if (created) setSelectedKey(partyKey(created));
        setBaseSelectedId(null);
        setRightTab("inspector");
      }
      void refreshPendingImports(workspace);
    } catch (e) {
      setSaveError(String(e));
      pushConsole(`✖ Ezme hatası (${np.id}): ${String(e)}`);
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
      const res = await mapApi.upsertParty(
        workspace,
        "new",
        cleanedId,
        newPartyName.trim() || cleanedId,
        newPartyTpl,
        pendingPlace[0],
        pendingPlace[1],
      );
      pushConsole(
        `✔ Harita: ${res.path}:${res.line} -> new party.${res.id}${newPartyTpl && newPartyTpl !== "none" ? ` like ${newPartyTpl}` : ""} oluşturuldu ('Importları Eşitle' ile main.uw'ye bağlanır)`,
      );
      setPartyFilePath(res.path);
      notifyPathRefresh(res.path);
      void refreshPendingImports(workspace);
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
    if (party.mode !== "new" && party.mode !== "override") return;
    const ok = await dialogs.confirm(
      `“${effectiveName(party)}” (party.${party.id}) kaydını ${party.file} dosyasından silmek istiyor musun?\n\nMevcut dosya .uw-studio/backups/map klasörüne yedeklenir; yalnız bu bildirimin satırları kaldırılır.`,
    );
    if (!ok) return;
    setAuthoringBusy(true);
    setSaveError(null);
    try {
      await mapApi.deleteParty(workspace, party.file, party.mode, party.id);
      pushConsole(`✔ Harita: party.${party.id} silindi (${party.file} · önceki hâl yedeklendi)`);
      notifyPathRefresh(party.file);
      if (selectedKey === partyKey(party)) setSelectedKey(null);
      const next = { ...draftsRef.current };
      delete next[partyKey(party)];
      draftsRef.current = next;
      setDrafts(next);
      historyRef.current.clear();
      setHistTick((t) => t + 1);
      await load({ includeZones: false });
      void refreshPendingImports(workspace);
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
          effectiveName(p).toLowerCase().includes(needle),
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
  const lastUndoKind = undoOrderRef.current[undoOrderRef.current.length - 1];
  const lastRedoKind = redoOrderRef.current[redoOrderRef.current.length - 1];
  const undoLabel =
    lastUndoKind === "terrain"
      ? (doc?.undoLabel ?? "Arazi")
      : lastUndoKind === "frontend"
        ? historyRef.current.peekUndoLabel()
        : null;
  const redoLabel =
    lastRedoKind === "terrain"
      ? (doc?.redoLabel ?? "Arazi")
      : lastRedoKind === "frontend"
        ? historyRef.current.peekRedoLabel()
        : null;

  const handleSaveDialogSaved = (out: DocSaveOut) => {
    setDoc((prev) =>
      prev
        ? {
            ...prev,
            sha256: out.sha256,
            bytes: out.bytes,
            revision: out.history.revision,
            savedRevision: out.history.savedRevision,
            dirty: out.history.dirty,
            canUndo: out.history.canUndo,
            canRedo: out.history.canRedo,
            undoLabel: out.history.undoLabel,
            redoLabel: out.history.redoLabel,
            historySteps: out.history.historySteps,
            historyBytes: out.history.historyBytes,
          }
        : prev,
    );
    setSaveDialogOpen(false);
    notifyPathRefresh("map.txt");
    if (dirtyParties.length > 0 || zonesDirty) void saveAll();
  };

  const openMapSaveDialog = () => {
    if (!ensureEditableTerrain()) return;
    if (docBusy || saving || exporting) return;
    setSaveDialogOpen(true);
  };

  // S17: a generated draft enters the S16 session as one undoable dirty step
  // (backend `map_gen_commit`); reflect it in the live model and unified undo order.
  const handleGenerateApplied = (
    snap: MapDocSnapshot,
    info: { recipeSaved: boolean; recipeWarning: string | null },
  ) => {
    if (docRef.current && docRef.current.docId === snap.docId) {
      applySnapshotInPlace(snap);
    } else {
      loadDocSnapshot(snap);
    }
    undoOrderRef.current.push("terrain");
    redoOrderRef.current = [];
    historyRef.current.clearRedoOnly();
    setHistTick((t) => t + 1);
    setShowGenerate(false);
    fittedRef.current = false;
    setFillCount(null);
    setDocError(null);
    const recipeNote = info.recipeWarning
      ? ` Tarif uyarısı: ${info.recipeWarning}`
      : info.recipeSaved
        ? " Üretim tarifi .uw-studio/map_recipe.json dosyasına yazıldı."
        : "";
    showDocNotice(
      `Prosedürel harita taslağı oturuma alındı — kaydetmek için Kaydet/F5, geri almak için Ctrl+Z.${recipeNote}`,
    );
  };
  const renameParty = renamingKey ? parties.find((p) => partyKey(p) === renamingKey) ?? null : null;
  const renameCoords = renameParty ? effectiveCoords(renameParty) : null;
  const renameScreenPos: [number, number] | null =
    renameCoords && viewMode === "2d" && size.w > 0 ? toScreen(renameCoords[0], renameCoords[1]) : null;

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
    { id: "height", label: "Yükseklik", shortcut: "H", Icon: Mountain, tip: "Yükseklik fırçası: yükselt / Shift ile alçalt / Düzle (H · 2B+3B)" },
    { id: "paint", label: "Doku Boya", shortcut: "T", Icon: Brush, tip: "Arazi dokusu boya (T · Shift+tık: tek yüz rötuş · 1–9 hızlı tür)" },
    { id: "fill", label: "Doku Doldur", shortcut: "F", Icon: PaintBucket, tip: "Bitişik aynı türdeki yüzleri doldur (F · kenar komşuluğu)" },
    { id: "smooth", label: "Yumuşat", shortcut: "S", Icon: Waves, tip: "Civar yükseklikleri ortalamaya yaklaştır (S · 2B+3B)" },
    ...(!isDecompileProject
      ? [{ id: "place" as const, label: "Yerleşim", shortcut: "N", Icon: MapPinPlus, tip: "Yeni şehir / kale / köy ekle (N)" }]
      : []),
    { id: "polygon", label: "Poligon", shortcut: "P", Icon: Pentagon, tip: "Çokgen bölge çiz (P · çift tık / Enter bitirir)" },
    { id: "circle", label: "Daire", shortcut: "C", Icon: Circle, tip: "Daire bölge çiz (C · merkez + yarıçap)" },
    { id: "route", label: "Rota", shortcut: "R", Icon: Route, tip: "Devriye / kervan rotası çiz (R)" },
  ];

  const activateTool = (nextTool: ToolMode) => {
    if (!TERRAIN_TOOL_SET.has(nextTool)) setViewMode("2d");
    setTool(nextTool);
    setDrawingPts([]);
    setPendingPlace(null);
    if (nextTool !== "fill") setFillCount(null);
  };

  const terrainBarTool: TerrainTool | null =
    tool === "height" || tool === "paint" || tool === "fill" || tool === "smooth" ? tool : null;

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
            {viewMode === "2d" && tool !== "select" && !TERRAIN_TOOL_SET.has(tool) ? (
              <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0, fontSize: "var(--fs-sm)", color: "var(--text)" }}>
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
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                  whiteSpace: "nowrap",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                }}
              >
                Kalradya · {parties.length} proje · {zones.length} bölge · {visibleBaseParties.length} Native
                {doc ? ` · ${doc.vertexCount.toLocaleString("tr-TR")} köşe · ${doc.faceCount.toLocaleString("tr-TR")} yüz` : ""}
              </span>
            )}

            <span style={{ flex: 1 }} />

            {totalDirtyCount > 0 && (
              <span
                className="uw-pill active"
                style={{ height: 22, fontSize: "var(--fs-xs)", display: "inline-flex", alignItems: "center", gap: 4, flexShrink: 0 }}
                title="Kaydedilmemiş değişiklikler var"
              >
                ● Değişti ({totalDirtyCount})
              </span>
            )}
            {settlementsHidden && (
              <span
                className="uw-pill active"
                style={{ height: 22, fontSize: "var(--fs-xs)", display: "inline-flex", alignItems: "center", gap: 4, flexShrink: 0 }}
                title="Yerleşim iğneleri ve etiketleri gizli (Y ile geri al)"
              >
                <EyeOff size={11} /> Yerleşimler gizli (Y)
              </span>
            )}

            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!undoLabel}
              onClick={() => undoEdit()}
              title={undoLabel ? `Geri Al: ${undoLabel} (Ctrl+Z)` : "Geri alınacak adım yok"}
              aria-label="Geri Al"
              style={{ padding: "0 5px", flexShrink: 0 }}
            >
              <Undo2 size={12} />
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!redoLabel}
              onClick={() => redoEdit()}
              title={redoLabel ? `Yinele: ${redoLabel} (Ctrl+Shift+Z / Ctrl+Y)` : "Yinelenecek adım yok"}
              aria-label="Yinele"
              style={{ padding: "0 5px", flexShrink: 0 }}
            >
              <Redo2 size={12} />
            </button>

            <button
              type="button"
              className={pendingImports.length > 0 ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
              disabled={syncingImports || saving || exporting}
              onClick={() => void syncMainImports()}
              title={
                pendingImports.length > 0
                  ? `main.uw'ye eklenecek importlar: ${pendingImports.map((m) => `import ${m}`).join(", ")}`
                  : "main.uw içindeki harita importlarını eşitle (açık eylem; panel açılışında dosyaya dokunulmaz)"
              }
              style={{ flexShrink: 0 }}
            >
              <RefreshCw size={12} />
              {syncingImports ? "Eşitleniyor…" : `Importları Eşitle${pendingImports.length > 0 ? ` (${pendingImports.length})` : ""}`}
            </button>

            <button
              type="button"
              className={`uw-pill ${snapEnabled ? "active" : ""}`}
              aria-pressed={snapEnabled}
              onClick={() => setSnapEnabled((v) => !v)}
              title="Izgaraya yakala (0,25 dünya birimi) aç/kapa"
              style={{ height: 22, fontSize: "var(--fs-xs)", display: "inline-flex", alignItems: "center", gap: 4, flexShrink: 0 }}
            >
              <Magnet size={11} /> Yakala {SNAP_STEP.toString().replace(".", ",")}
            </button>

            <button
              type="button"
              className={`uw-pill ${showWireframe ? "active" : ""}`}
              aria-pressed={showWireframe}
              onClick={() => setShowWireframe((v) => !v)}
              title="Tel kafes aç/kapa — 2B üçgen ağı ve 3B wireframe aynı anahtar (W)"
              style={{ height: 22, fontSize: "var(--fs-xs)", flexShrink: 0 }}
            >
              Tel kafes (W)
            </button>
            <button
              type="button"
              className={`uw-pill ${staticWater ? "active" : ""}`}
              aria-pressed={staticWater}
              onClick={() => setStaticWater((v) => !v)}
              title="Statik su (F3): açıkken su köşeleri ve su yüzleri fırça/doldurmadan korunur"
              style={{ height: 22, fontSize: "var(--fs-xs)", flexShrink: 0 }}
            >
              Statik su (F3)
            </button>
            <button
              type="button"
              className={`uw-pill ${settlementsHidden ? "active" : ""}`}
              aria-pressed={settlementsHidden}
              onClick={() => setSettlementsHidden((v) => !v)}
              title="Tüm yerleşim iğnelerini ve etiketlerini gizle/göster (Y)"
              style={{ height: 22, fontSize: "var(--fs-xs)", flexShrink: 0 }}
            >
              Yerleşim (Y)
            </button>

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
                  fontSize: "var(--fs-sm)",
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
                  fontSize: "var(--fs-sm)",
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
              disabled={docBusy || saving || exporting || !inTauri}
              onClick={() => setShowGenerate(true)}
              title="Yeni Harita / Prosedürel Üret: tohum, gürültü, erozyon, iklim ve biyom parametreleriyle 2B/3B önizleme; taslağı arazi oturumuna uygula (diske yazmaz)"
            >
              <Sparkles size={12} />
              Prosedürel Üret
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={exporting || saving || zones.length === 0 || zonesLoadError !== null}
              onClick={() => void exportUwZones(true)}
              title={
                zonesLoadError
                  ? "Bölge dosyası bozuk; önce yedekleyip sıfırdan başlayın"
                  : `Çizili bölge ve rotaları saf UW kodu olarak ${zoneFilePath} dosyasına yaz`
              }
            >
              <FileCode2 size={12} />
              UW Üret
            </button>
            <button
              type="button"
              className={totalDirtyCount > 0 ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
              disabled={saving || exporting || totalDirtyCount === 0 || docBusy}
              onClick={() => {
                if (doc?.dirty) openMapSaveDialog();
                else void saveAll();
              }}
              title="Kaydet: map.txt için doğrulama/özet diyaloğu, yedek ve atomik yazım (Ctrl+S · F5 yalnız map.txt)"
            >
              <Save size={12} />
              Kaydet{totalDirtyCount > 0 ? ` (${totalDirtyCount})` : ""}
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={docBusy || !doc || doc.sourceKind === "borrowed"}
              onClick={() => openMapSaveDialog()}
              title="Yalnız map.txt kaydet (F5): özet + yedek + atomik yazım"
              aria-label="map.txt kaydet"
              style={{ padding: "0 5px" }}
            >
              F5
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={docBusy || !doc}
              onClick={() => void handleReloadDoc(true)}
              title="map.txt diskten yeniden yükle (F6); kaydedilmemiş arazi varsa onay ister"
              aria-label="map.txt yeniden yükle"
              style={{ padding: "0 5px" }}
            >
              F6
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

          {/* S16: borrowed (Native) map banner, live document error/notice strip */}
          {doc && doc.sourceKind === "borrowed" && (
            <div
              style={{
                flexShrink: 0,
                display: "flex",
                alignItems: "center",
                gap: 8,
                padding: "4px 10px",
                fontSize: "var(--fs-sm)",
                background: "rgba(245, 158, 11, 0.16)",
                borderBottom: "1px solid rgba(245, 158, 11, 0.55)",
                color: "var(--text)",
              }}
              role="status"
            >
              <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                Oyunun kendi haritası. Değiştirmek için “Projeme Kopyala”ya basın.<span className="mono uw-dev"> {doc.sourcePath}</span>
              </span>
              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                disabled={borrowedBusy}
                onClick={() => void handleCopyBorrowed()}
                title="Ödünç map.txt dosyasını bayt bayt proje köküne kopyalar (mevcut proje map.txt'sini asla ezmez)"
              >
                <Copy size={12} /> {borrowedBusy ? "Kopyalanıyor…" : "Projeme Kopyala"}
              </button>
            </div>
          )}
          {docError && (
            <div
              className="uw-banner"
              style={{
                flexShrink: 0,
                borderRadius: 0,
                borderLeft: "none",
                borderRight: "none",
                fontSize: "var(--fs-sm)",
                padding: "3px 10px",
                color: "var(--muted)",
              }}
              role="status"
              title="map_doc_* komutları studio/src-tauri/src/lib.rs generate_handler listesine kaydedilmeli"
            >
              Arazi oturumu açılamadı: {docError}
            </div>
          )}
          {docNotice && (
            <div
              className="uw-banner uw-banner-error"
              style={{ flexShrink: 0, borderRadius: 0, borderLeft: "none", borderRight: "none", fontSize: "var(--fs-sm)", padding: "3px 10px" }}
              role="alert"
            >
              {docNotice}
            </div>
          )}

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
                const active = tool === id;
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
                          fontSize: "var(--fs-xs)",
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

              <div style={{ width: 22, height: 1, background: "var(--border)", margin: "4px 0" }} />
              <button
                type="button"
                title="Yedekler — .uw-studio/backups/map (geri yükle)"
                aria-label="Yedekler"
                onClick={() => setShowBackups(true)}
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
                <ArchiveRestore size={15} strokeWidth={1.8} />
              </button>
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
                onDoubleClick={(e) => {
                  if (tool === "polygon" || tool === "route") {
                    commitDrawing();
                    return;
                  }
                  if (tool === "select" && viewMode === "2d") {
                    const rect = e.currentTarget.getBoundingClientRect();
                    const hit = hitParty(e.clientX - rect.left, e.clientY - rect.top);
                    if (hit && hit.mode !== "decompile") {
                      setBaseSelectedId(null);
                      setSelectedZoneId(null);
                      setSelectedKey(partyKey(hit));
                      setRightTab("inspector");
                      startRenameParty(hit);
                    }
                  }
                }}
                onWheel={onWheel}
              />

              {viewMode === "3d" && (
                <MapTerrain3D
                  workspace={workspace}
                  dark={theme === "dark"}
                  nativeParties={visibleBaseParties}
                  projectPins={showProjectEff ? project3DPins : []}
                  zones={visibleZones}
                  showBase={showBaseEff}
                  showZones={showZones}
                  hudStyle={hudBar}
                  liveTerrain={docModel ? { model: docModel, tick: terrainTick } : null}
                  wireframe={showWireframe}
                  onWireframeChange={setShowWireframe}
                  tool={tool}
                  brushRadius={brushRadius}
                  onBrushDown={(x, y, opts) => {
                    if (tool === "paint") void doPaintAt(x, y, opts.shift);
                    else if (tool === "fill") void doFillAt(x, y);
                    else if (tool === "height" || tool === "smooth") void startTerrainBrush(tool, x, y, opts.shift);
                  }}
                  onBrushMove={(x, y) => {
                    if (tool === "height" || tool === "smooth") moveTerrainBrush(x, y);
                  }}
                  onBrushUp={() => {
                    if (tool === "height" || tool === "smooth") void endTerrainBrush();
                  }}
                  onHoverGround={(x, y) => {
                    if (tool === "fill") void previewFillAt(x, y);
                  }}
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
                  onMoveProjectParty={(id, wx, wy) => {
                    const found = placed.find((item) => item.party.id === id);
                    if (!found || found.party.mode === "decompile") return;
                    if (!move3DStartRef.current) {
                      move3DStartRef.current = cloneSnapshot(currentSnapshot());
                    }
                    const [cx, cy] = clampToTerrain(snapStepFor(wx), snapStepFor(wy));
                    const key = partyKey(found.party);
                    setDraftsBoth((prev) => ({
                      ...prev,
                      [key]: { ...(prev[key] ?? {}), x: cx, y: cy },
                    }));
                  }}
                  onMoveEnd={(id) => {
                    const start = move3DStartRef.current;
                    move3DStartRef.current = null;
                    if (!start) return;
                    const found = placed.find((item) => item.party.id === id);
                    const label = found ? effectiveName(found.party) : id;
                    pushHistory(start, currentSnapshot(), `Taşı: ${label}`, "move");
                  }}
                  onGroundHover={(x, y) => {
                    ground3DRef.current = [round2(x), round2(y)];
                  }}
                />
              )}

              {/* Inline quick rename (Enter / double-click on a party label) */}
              {renameParty && (
                <div
                  style={
                    renameScreenPos
                      ? {
                          position: "absolute",
                          left: Math.max(8, Math.min(Math.max(8, size.w - 176), renameScreenPos[0] - 78)),
                          top: Math.max(8, Math.min(Math.max(8, size.h - 36), renameScreenPos[1] + 22)),
                          zIndex: 10,
                        }
                      : {
                          position: "absolute",
                          top: 12,
                          left: "50%",
                          transform: "translateX(-50%)",
                          zIndex: 10,
                        }
                  }
                >
                  <input
                    ref={renameInputRef}
                    value={renameValue}
                    onChange={(e) => setRenameValue(e.target.value)}
                    onKeyDown={(e) => {
                      e.stopPropagation();
                      if (e.key === "Enter") {
                        e.preventDefault();
                        renameCancelRef.current = true;
                        commitRenameParty(false);
                      } else if (e.key === "Escape") {
                        e.preventDefault();
                        renameCancelRef.current = true;
                        commitRenameParty(true);
                      }
                    }}
                    onBlur={() => {
                      if (renameCancelRef.current) return;
                      renameCancelRef.current = true;
                      commitRenameParty(false);
                    }}
                    className="uw-input"
                    aria-label="Parti adı"
                    title="Enter: onayla · Esc: iptal (değişiklik Kaydet ile dosyaya yazılır)"
                    style={{
                      width: 168,
                      height: 26,
                      fontSize: "var(--fs-md)",
                      fontWeight: 600,
                      boxShadow: "var(--shadow-menu)",
                    }}
                  />
                </div>
              )}

              {/* Corrupt / unsupported map_zones.json lock banner with explicit backup+reset */}
              {zonesLoadError && (
                <div
                  className="uw-banner uw-banner-error"
                  style={{
                    position: "absolute",
                    top: 10,
                    left: 10,
                    maxWidth: 540,
                    zIndex: 7,
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    flexWrap: "wrap",
                  }}
                >
                  <span style={{ flex: 1, minWidth: 220, fontSize: "var(--fs-sm)" }}>
                    Harita bölgeleri dosyası bozuk veya desteklenmeyen sürümde; bölge kaydı kilitlendi.{" "}
                    {zonesLoadError}
                  </span>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={saving}
                    onClick={() => void resetCorruptZones()}
                  >
                    Bozuğu yedekle ve sıfırdan başla
                  </button>
                </div>
              )}

              {showBackups && workspace && (
                <MapBackupsDialog
                  workspace={workspace}
                  onClose={() => setShowBackups(false)}
                  onRestored={async (rel) => {
                    draftsRef.current = {};
                    zonesRef.current = [];
                    historyRef.current.clear();
                    setHistTick((t) => t + 1);
                    setDrafts({});
                    setZones([]);
                    setSavedZonesJson("[]");
                    setZonesLoadError(null);
                    fittedRef.current = false;
                    await load({ includeZones: true });
                    notifyPathRefresh(rel);
                  }}
                  onLog={pushConsole}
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
                    fontSize: "var(--fs-sm)",
                    boxShadow: "var(--shadow-menu)",
                    zIndex: 6,
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                    <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>
                      Yeni Yerleşim
                    </span>
                    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <span className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-xs)" }}>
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
                    <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-xs)", color: "var(--muted)", minWidth: 0 }}>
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
                        style={{ width: "100%", height: 26, fontSize: "var(--fs-sm)" }}
                      />
                    </label>
                    <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-xs)", color: "var(--muted)", minWidth: 0 }}>
                      UW Kimliği
                      <input
                        value={newPartyId}
                        onChange={(e) => {
                          setNewPartyIdTouched(true);
                          setNewPartyId(e.target.value);
                        }}
                        placeholder="kuzey_hisari"
                        className="uw-input mono"
                        style={{ width: "100%", height: 26, fontSize: "var(--fs-sm)" }}
                      />
                    </label>
                  </div>

                  <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>Miras (like) veya Sıfırdan</span>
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
                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                      {partyFilePath} · main.uw importu için “Importları Eşitle”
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

              {/* S16: terrain brush bar + floating minimap + save summary dialog */}
              {terrainBarTool && doc && (
                <MapTerrainBar
                  tool={terrainBarTool}
                  brushMode={brushMode}
                  setBrushMode={setBrushMode}
                  radius={brushRadius}
                  setRadius={setBrushRadius}
                  strength={brushStrength}
                  setStrength={setBrushStrength}
                  levelCapKind={levelCapKind}
                  setLevelCapKind={setLevelCapKind}
                  levelCapValue={levelCapValue}
                  setLevelCapValue={setLevelCapValue}
                  waterScope={waterScope}
                  setWaterScope={setWaterScope}
                  staticWater={staticWater}
                  setStaticWater={setStaticWater}
                  paintTerrain={paintTerrain}
                  setPaintTerrain={setPaintTerrain}
                  forestFaces={doc.stats.forestFaces}
                  totalFaces={doc.faceCount}
                  fillCount={fillCount}
                  notice={docNotice}
                  hudStyle={hudBar}
                />
              )}

              {docModel && (
                <MapMinimap
                  model={docModel}
                  tick={terrainTick}
                  rasterUrl={liveRasterUrl}
                  size={minimapSize}
                  textured={minimapTextured}
                  dark={theme === "dark"}
                  view={view}
                  viewport={{ w: size.w, h: size.h }}
                  parties={minimapParties}
                  zones={visibleZones}
                  onFocus={(x, y) => setView((v) => ({ ...v, cx: x, cy: y }))}
                  onCycleSize={() =>
                    setMinimapSize((s) => MINIMAP_ORDER[(MINIMAP_ORDER.indexOf(s) + 1) % MINIMAP_ORDER.length]!)
                  }
                  onToggleTextured={() => setMinimapTextured((v) => !v)}
                  hudStyle={hudBar}
                />
              )}

              {showGenerate && workspace && (
                <MapGenerateDialog
                  workspace={workspace}
                  docId={doc?.docId ?? 0}
                  hasExistingProjectMap={Boolean(doc && doc.sourceKind === "project" && doc.sha256)}
                  existingBounds={doc ? { minX: doc.minX, maxX: doc.maxX, minY: doc.minY, maxY: doc.maxY } : null}
                  dark={theme === "dark"}
                  onClose={() => setShowGenerate(false)}
                  onApplied={(snap, info) => handleGenerateApplied(snap, info)}
                  onLog={pushConsole}
                />
              )}

              {saveDialogOpen && workspace && doc && (
                <MapSaveDialog
                  workspace={workspace}
                  docId={doc.docId}
                  onClose={() => setSaveDialogOpen(false)}
                  onSaved={handleSaveDialogSaved}
                  onReloadRequested={async () => {
                    setSaveDialogOpen(false);
                    await handleReloadDoc(false);
                  }}
                  onLog={pushConsole}
                />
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
                    fontSize: "var(--fs-sm)",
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
                    fontSize: "var(--fs-sm)",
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
                if (!Number.isFinite(x) || !Number.isFinite(y) || p.mode === "decompile") return;
                const key = partyKey(p);
                commitEdit(`Konum: ${effectiveName(p)}`, "move", `coords:${key}`, (snap) => {
                  snap.drafts[key] = { ...(snap.drafts[key] ?? {}), x: round2(x), y: round2(y) };
                  return snap;
                });
              }}
              onPartySaved={handlePartySavedReload}
              onDeleteParty={handleDeleteParty}
              onOpenPartyCode={(p) => openEditor(resolveProjectFile(p.file, workspace), p.line)}
              onOpenFile={(rel, line) => openEditor(resolveProjectFile(rel, workspace), line)}
              onOverrideNativeParty={handleOverrideNativeParty}
              effectiveName={effectiveName}
              effectiveDirection={effectiveDirection}
              effectiveIcon={effectiveIcon}
              onUpdatePartyDirectionDraft={(p, deg) => setPartyDirectionDraft(p, deg)}
              onRotatePartyStep={(p, delta) => rotatePartyStep(p, delta)}
              onSavePartyFields={saveSelectedPartyFields}
              onExportZones={() => exportUwZones(true)}
              onLog={pushConsole}
              authoringBusy={authoringBusy}
              exporting={exporting}
              saving={saving}
            />
          </div>

          {/* S16 status strip: live target path, counts, surface/z info, history budget */}
          <div
            className="uw-dev"
            style={{
              height: 22,
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 12,
              padding: "0 10px",
              background: "var(--surface)",
              borderTop: "1px solid var(--border)",
              fontSize: "var(--fs-xs)",
              color: "var(--muted)",
              whiteSpace: "nowrap",
              overflow: "hidden",
            }}
          >
            {doc ? (
              <>
                <span title={doc.sourceKind === "borrowed" ? doc.sourcePath : doc.targetPath}>
                  {doc.sourceKind === "borrowed" ? "Ödünç (salt okunur): " : "Hedef: "}
                  <span className="mono" style={{ color: doc.sourceKind === "borrowed" ? "#f59e0b" : "var(--text)" }}>
                    {doc.sourceKind === "borrowed" ? doc.sourcePath : "proje/map.txt"}
                  </span>
                </span>
                <span className="mono">
                  {doc.vertexCount.toLocaleString("tr-TR")} köşe · {doc.faceCount.toLocaleString("tr-TR")} yüz · z{" "}
                  {doc.stats.minZ.toFixed(1)}…{doc.stats.maxZ.toFixed(1)}
                </span>
                <span className="mono" title="Orman ailesi yüz sayısı (9–13); 4990 eşiği bilgi amaçlıdır">
                  Orman {doc.stats.forestFaces.toLocaleString("tr-TR")} (%
                  {doc.faceCount > 0 ? ((doc.stats.forestFaces / doc.faceCount) * 100).toFixed(1) : "0.0"})
                </span>
                {doc.stats.nonKitFaces > 0 && (
                  <span className="mono" title="Dokunulmayan ham değerler korunur; UW derleyicisi doğrulamaz">
                    Kit dışı {doc.stats.nonKitFaces}
                  </span>
                )}
                <span className="mono" title="Geri al yığını: en fazla 128 adım / 128 MB (S16 arazi + S15 parti/bölge)">
                  Geçmiş {doc.historySteps}/{128} · {(doc.historyBytes / 1024).toFixed(0)} KB
                </span>
                {doc.dirty && <span style={{ color: "#f59e0b" }}>● map.txt değişti</span>}
              </>
            ) : (
              <span>{docBusy ? "Arazi oturumu açılıyor…" : "Arazi oturumu yok (salt görüntüleme)"}</span>
            )}
            <span style={{ flex: 1 }} />
            {cursorWorld && TERRAIN_TOOL_SET.has(tool) && (
              <span className="mono">
                X {cursorWorld[0].toFixed(2)} · Y {cursorWorld[1].toFixed(2)} ·{" "}
                {tool === "paint" || tool === "fill"
                  ? `Hedef: ${terrainName(paintTerrain)}`
                  : `Fırça ${brushRadius.toFixed(0)} · ${brushStrength.toFixed(2)}`}
                {staticWater ? " · Statik su açık" : " · Statik su kapalı"} ·{" "}
                {waterScope === "land" ? "Yalnız kara" : waterScope === "water" ? "Yalnız su" : "İkisi"}
              </span>
            )}
            <span title="Kısayollar: V/H/T/F/S araçlar · W tel kafes · F3 statik su · Y yerleşim · Space mini harita · F5 kaydet · F6 yeniden yükle · Ctrl+Z/Y geri al/yinele">
              H/T/F/S · W · F3 · Y · Space · F5/F6
            </span>
          </div>
        </>
      )}
    </div>
  );
}
