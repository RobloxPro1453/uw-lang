// Photo — UW Studio fotoğraf tezgâhı (Photoshop tarzı düzenleyici).
// Fabric.js v6 canvas'ı üzerinde katmanlı düzenleme: araçlar (seç/fırça/
// şekil/metin/görsel), katman listesi, özellikler (opaklık + görsel
// filtreleri) ve PNG/DDS kaydetme. Kaydetme backend'de `write_image_file`
// ile yapılır (PNG data URL -> PNG ya da BC1 DDS transcode).

import React, { useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Brush,
  Circle,
  Code,
  Copy,
  Eraser,
  ExternalLink,
  Eye,
  EyeOff,
  FolderOpen,
  Image as ImageIcon,
  ImagePlus,
  Lock,
  LockOpen,
  MousePointer2,
  PenLine,
  Redo2,
  Square,
  Trash2,
  Type,
  Undo2,
} from "lucide-react";
import {
  Canvas,
  Circle as FabricCircle,
  FabricImage,
  IText,
  PencilBrush,
  Rect,
  filters,
  type FabricObject,
} from "fabric";
import { api, dialogs, inTauri, opener } from "../api";
import { useStudio } from "../store";

const WEB_EXTS = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp"]);
const DEFAULT_FILL = "#0078d4";
const DEFAULT_TEXT_FILL = "#0078d4";
const MAX_DISPLAY_W = 1100;
const HISTORY_LIMIT = 30;

type Tool = "select" | "brush" | "rect" | "ellipse" | "text";
type LayerKind = "image" | "text" | "rect" | "ellipse" | "path" | "shape";

interface LayerInfo {
  obj: FabricObject;
  name: string;
  kind: LayerKind;
  visible: boolean;
  locked: boolean;
}

interface FilterVals {
  brightness: number; // -100..100
  contrast: number; // -100..100
  saturation: number; // -100..100
  blur: number; // 0..20
}

const EMPTY_FILTERS: FilterVals = { brightness: 0, contrast: 0, saturation: 0, blur: 0 };

// ---------------------------------------------------------------- helpers

function splitPath(path: string): { name: string; dir: string; ext: string } {
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  const name = parts[parts.length - 1] ?? path;
  const dir = parts.length > 1 ? parts.slice(0, -1).join("\\") : "";
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return { name, dir, ext };
}

function extOf(path: string): string {
  return splitPath(path).ext;
}

function withExt(path: string, ext: string): string {
  if (/\.[^./\\]+$/.test(path)) return path.replace(/\.[^./\\]+$/, `.${ext}`);
  return `${path}.${ext}`;
}

function baseNoExt(path: string): string {
  const { name } = splitPath(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** Web'de açılabilenleri doğrudan oku; dds/tga (ve bilinmeyenleri) backend'de PNG'ye çevir. */
async function loadImageDataUrl(path: string): Promise<string> {
  const ext = extOf(path);
  if (WEB_EXTS.has(ext)) return api.readImageDataUrl(path);
  // dds/tga ve diğerleri: backend'de PNG'ye çevirmeyi dene.
  return api.convertImageToPngDataUrl(path);
}

function kindOf(obj: FabricObject): LayerKind {
  if (obj instanceof FabricImage) return "image";
  if (obj instanceof IText) return "text";
  if (obj instanceof Rect) return "rect";
  if (obj instanceof FabricCircle) return "ellipse";
  const t = (obj as unknown as { type?: string }).type ?? "";
  if (t === "path") return "path";
  return "shape";
}

function kindLabel(kind: LayerKind): string {
  switch (kind) {
    case "image":
      return "Görsel";
    case "text":
      return "Metin";
    case "rect":
      return "Dikdörtgen";
    case "ellipse":
      return "Elips";
    case "path":
      return "Fırça darbesi";
    default:
      return "Şekil";
  }
}

/** FabricObject üzerinde `name`/`icon` standart tiplerde olmayabilir; any-cast ile oku/yaz. */
function customName(obj: FabricObject): string | undefined {
  const n = (obj as unknown as { name?: unknown }).name;
  return typeof n === "string" && n.length > 0 ? n : undefined;
}

function setCustomProps(obj: FabricObject, name: string): void {
  (obj as unknown as Record<string, unknown>).name = name;
  (obj as unknown as Record<string, unknown>).icon = kindOf(obj);
}

function readFilterValues(obj: FabricObject): { vals: FilterVals; gray: boolean; sepia: boolean } {
  const img = obj as unknown as { filters?: Array<Record<string, unknown> & { type?: string }> };
  const fs = Array.isArray(img.filters) ? img.filters : [];
  const find = (type: string) => fs.find((f) => f.type === type);
  const num = (f: Record<string, unknown> | undefined, key: string) => {
    const v = f?.[key];
    return typeof v === "number" && Number.isFinite(v) ? v : 0;
  };
  return {
    vals: {
      brightness: Math.round(num(find("Brightness"), "brightness") * 100),
      contrast: Math.round(num(find("Contrast"), "contrast") * 100),
      saturation: Math.round(num(find("Saturate"), "saturation") * 100),
      blur: Math.round(num(find("Blur"), "blur") * 20),
    },
    gray: !!find("Grayscale"),
    sepia: !!find("Sepia2"),
  };
}

function applyFiltersToImage(obj: FabricObject, vals: FilterVals, gray: boolean, sepia: boolean): void {
  const arr: unknown[] = [];
  if (vals.brightness !== 0)
    arr.push(new filters.Brightness({ brightness: vals.brightness / 100 }));
  if (vals.contrast !== 0) arr.push(new filters.Contrast({ contrast: vals.contrast / 100 }));
  if (vals.saturation !== 0)
    arr.push(new filters.Saturation({ saturation: vals.saturation / 100 }));
  if (vals.blur !== 0) arr.push(new filters.Blur({ blur: vals.blur / 20 }));
  if (gray) arr.push(new filters.Grayscale());
  if (sepia) arr.push(new filters.Sepia());
  const img = obj as unknown as {
    filters: unknown;
    applyFilters: () => void;
    dirty: boolean;
  };
  img.filters = arr;
  img.applyFilters();
  img.dirty = true;
}

function colorString(v: unknown, fallback: string): string {
  return typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v) ? v : fallback;
}

// ---------------------------------------------------------------- styles

const btnPrimary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 14px",
  fontSize: 12.5,
  fontWeight: 600,
  color: "#fff",
  background: "var(--accent)",
  border: "1px solid var(--accent)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 12px",
  fontSize: 12.5,
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--widget-border)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const btnAccentOutline: React.CSSProperties = {
  ...btnSecondary,
  color: "var(--accent)",
  background: "transparent",
  border: "1px solid var(--accent)",
};

const iconBtn: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 28,
  height: 28,
  padding: 0,
  color: "var(--text)",
  background: "transparent",
  border: "1px solid transparent",
  borderRadius: 4,
  cursor: "pointer",
  flexShrink: 0,
};

const sectionHead: React.CSSProperties = {
  fontSize: 11,
  fontWeight: 600,
  textTransform: "uppercase",
  letterSpacing: "0.06em",
  color: "var(--faint)",
  padding: "12px 12px 6px",
};

function SliderRow(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  suffix?: string;
  onChange: (v: number) => void;
}) {
  return (
    <label style={{ display: "flex", alignItems: "center", gap: 8, padding: "3px 12px" }}>
      <span style={{ fontSize: 12, color: "var(--muted)", width: 92, flexShrink: 0 }}>
        {props.label}
      </span>
      <input
        type="range"
        min={props.min}
        max={props.max}
        value={props.value}
        onChange={(e) => props.onChange(Number(e.target.value))}
        style={{ accentColor: "var(--accent)", flex: 1, minWidth: 0 }}
      />
      <span
        className="mono"
        style={{ fontSize: 11, color: "var(--text)", minWidth: 40, textAlign: "right" }}
      >
        {props.value}
        {props.suffix ?? ""}
      </span>
    </label>
  );
}

function ToggleRow(props: {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label
      style={{
        display: "flex",
        alignItems: "center",
        gap: 7,
        padding: "4px 12px",
        cursor: "pointer",
        fontSize: 12,
        color: "var(--text)",
      }}
    >
      <input
        type="checkbox"
        checked={props.checked}
        onChange={(e) => props.onChange(e.target.checked)}
        style={{ accentColor: "var(--accent)" }}
      />
      {props.label}
    </label>
  );
}

// ---------------------------------------------------------------- panel

export default function PhotoPanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const paramPath =
    typeof props.params?.path === "string" ? (props.params.path as string) : undefined;

  const [path, setPath] = useState<string | undefined>(paramPath);
  const hasPath = !!path;

  // Panel zaten açıkken dışarıdan yeni path gelirse (setParameters) senkronla.
  useEffect(() => {
    if (paramPath) setPath(paramPath);
  }, [paramPath]);

  const canvasElRef = useRef<HTMLCanvasElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<Canvas | null>(null);
  const brushRef = useRef<PencilBrush | null>(null);
  const toolRef = useRef<Tool>("select");
  const shapeDragRef = useRef<{
    obj: FabricObject;
    startX: number;
    startY: number;
    mode: "rect" | "ellipse";
  } | null>(null);
  const restoringRef = useRef(false);
  const historyRef = useRef<{ stack: string[]; index: number }>({ stack: [], index: -1 });
  const historyTimerRef = useRef<number | null>(null);
  const counterRef = useRef(0);
  const naturalRef = useRef<{ w: number; h: number } | null>(null);
  const actionsRef = useRef<{ undo: () => void; redo: () => void; deleteActive: () => void }>({
    undo: () => undefined,
    redo: () => undefined,
    deleteActive: () => undefined,
  });

  const [tool, setToolState] = useState<Tool>("select");
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [layers, setLayers] = useState<LayerInfo[]>([]);
  const [activeObj, setActiveObj] = useState<FabricObject | null>(null);
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);
  const [brushSize, setBrushSize] = useState(5);
  const [brushColor, setBrushColor] = useState("#000000");
  const [opacityVal, setOpacityVal] = useState(100);
  const [filterVals, setFilterVals] = useState<FilterVals>(EMPTY_FILTERS);
  const [grayOn, setGrayOn] = useState(false);
  const [sepiaOn, setSepiaOn] = useState(false);
  const [textColor, setTextColor] = useState(DEFAULT_TEXT_FILL);
  const [textSize, setTextSize] = useState(32);
  const [shapeFill, setShapeFill] = useState(DEFAULT_FILL);
  const [bgColor, setBgColor] = useState("#ffffff");
  const [bgTransparent, setBgTransparent] = useState(true);
  const [saving, setSaving] = useState<"png" | "dds" | null>(null);

  const setTool = (t: Tool) => {
    toolRef.current = t;
    setToolState(t);
  };

  // ---------------------------------------------------------- katman / özellik senkronu

  const refreshLayers = (cnv: Canvas) => {
    try {
      const objs = cnv.getObjects(); // alt -> üst
      const total = objs.length;
      const infos: LayerInfo[] = [...objs].reverse().map((o, topIdx) => {
        const kind = kindOf(o);
        const name = customName(o) ?? `${kindLabel(kind)} ${total - topIdx}`;
        return {
          obj: o,
          name,
          kind,
          visible: o.visible !== false,
          locked: !!(o.lockMovementX || o.lockMovementY),
        };
      });
      setLayers(infos);
    } catch {
      /* canvas henüz hazır değil */
    }
  };

  const syncPropsFromObject = (o: FabricObject | null) => {
    setActiveObj(o);
    if (!o) {
      setOpacityVal(100);
      setFilterVals(EMPTY_FILTERS);
      setGrayOn(false);
      setSepiaOn(false);
      return;
    }
    setOpacityVal(Math.round((typeof o.opacity === "number" ? o.opacity : 1) * 100));
    const kind = kindOf(o);
    if (kind === "image") {
      const r = readFilterValues(o);
      setFilterVals(r.vals);
      setGrayOn(r.gray);
      setSepiaOn(r.sepia);
    } else if (kind === "text") {
      const t = o as unknown as { fill?: unknown; fontSize?: number };
      setTextColor(colorString(t.fill, DEFAULT_TEXT_FILL));
      setTextSize(Math.round(typeof t.fontSize === "number" ? t.fontSize : 32));
    } else if (kind === "path") {
      const p = o as unknown as { stroke?: unknown };
      setShapeFill(colorString(p.stroke, DEFAULT_FILL));
    } else {
      const s = o as unknown as { fill?: unknown };
      setShapeFill(colorString(s.fill, DEFAULT_FILL));
    }
  };

  const syncActiveFromCanvas = (cnv: Canvas) => {
    try {
      syncPropsFromObject(cnv.getActiveObject() ?? null);
    } catch {
      syncPropsFromObject(null);
    }
  };

  const syncBgFromCanvas = (cnv: Canvas) => {
    try {
      const bg = cnv.backgroundColor as unknown;
      if (typeof bg === "string" && bg.length > 0) {
        setBgTransparent(false);
        if (/^#[0-9a-fA-F]{6}$/.test(bg)) setBgColor(bg);
      } else {
        setBgTransparent(true);
      }
    } catch {
      /* yoksay */
    }
  };

  // ---------------------------------------------------------- geçmiş (undo/redo)

  const setHistoryButtons = () => {
    const h = historyRef.current;
    setCanUndo(h.index > 0);
    setCanRedo(h.index >= 0 && h.index < h.stack.length - 1);
  };

  const captureSnapshot = (): string | null => {
    const cnv = canvasRef.current;
    if (!cnv) return null;
    try {
      return JSON.stringify(cnv.toObject(["name", "icon", "filters"]));
    } catch {
      return null;
    }
  };

  const pushSnapshotNow = () => {
    if (restoringRef.current) return;
    const json = captureSnapshot();
    if (!json) return;
    const h = historyRef.current;
    h.stack = h.stack.slice(0, h.index + 1);
    if (h.stack[h.stack.length - 1] === json) return;
    h.stack.push(json);
    if (h.stack.length > HISTORY_LIMIT) h.stack.shift();
    h.index = h.stack.length - 1;
    setHistoryButtons();
  };

  const scheduleSnapshot = () => {
    if (restoringRef.current) return;
    if (historyTimerRef.current !== null) window.clearTimeout(historyTimerRef.current);
    historyTimerRef.current = window.setTimeout(() => {
      historyTimerRef.current = null;
      pushSnapshotNow();
    }, 300);
  };

  const resetHistory = () => {
    if (historyTimerRef.current !== null) {
      window.clearTimeout(historyTimerRef.current);
      historyTimerRef.current = null;
    }
    historyRef.current = { stack: [], index: -1 };
    pushSnapshotNow();
  };

  const restoreToIndex = async (idx: number) => {
    const cnv = canvasRef.current;
    const h = historyRef.current;
    if (!cnv || idx < 0 || idx >= h.stack.length) return;
    restoringRef.current = true;
    try {
      h.index = idx;
      await cnv.loadFromJSON(h.stack[idx]);
      // loadFromJSON seçimleri/kilitleri varsayılanlara döndürebilir; aracı yeniden uygula.
      try {
        cnv.isDrawingMode = toolRef.current === "brush";
        cnv.selection = toolRef.current === "select";
        if (brushRef.current) cnv.freeDrawingBrush = brushRef.current;
        const sel = toolRef.current === "select";
        cnv.forEachObject((o) => {
          o.selectable = sel;
          o.evented = sel;
        });
      } catch {
        /* yoksay */
      }
      cnv.discardActiveObject();
      cnv.requestRenderAll();
    } catch (e) {
      store.pushConsole(`Geri alma uygulanamadı: ${String(e)}`);
    } finally {
      restoringRef.current = false;
      setHistoryButtons();
      syncPropsFromObject(null);
      refreshLayers(cnv);
      syncBgFromCanvas(cnv);
    }
  };

  const undo = () => {
    const h = historyRef.current;
    if (h.index > 0) void restoreToIndex(h.index - 1);
  };

  const redo = () => {
    const h = historyRef.current;
    if (h.index >= 0 && h.index < h.stack.length - 1) void restoreToIndex(h.index + 1);
  };

  const deleteActiveObject = (obj?: FabricObject) => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      const target = obj ?? cnv.getActiveObject();
      if (!target) {
        store.pushConsole("Silinecek katman seçili değil.");
        return;
      }
      cnv.discardActiveObject();
      cnv.remove(target);
      syncPropsFromObject(null);
      refreshLayers(cnv);
      scheduleSnapshot();
    } catch (e) {
      store.pushConsole(`Katman silinemedi: ${String(e)}`);
    }
  };

  actionsRef.current = { undo, redo, deleteActive: () => deleteActiveObject() };

  // ---------------------------------------------------------- araç uygula

  useEffect(() => {
    toolRef.current = tool;
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      cnv.isDrawingMode = tool === "brush";
      cnv.selection = tool === "select";
      if (brushRef.current) {
        brushRef.current.width = brushSize;
        brushRef.current.color = brushColor;
        cnv.freeDrawingBrush = brushRef.current;
      }
      const sel = tool === "select";
      cnv.forEachObject((o) => {
        o.selectable = sel;
        o.evented = sel;
      });
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
  }, [tool, brushSize, brushColor, hasPath]);

  // ---------------------------------------------------------- canvas kurulumu (tek seferlik)

  useEffect(() => {
    if (!hasPath || !canvasElRef.current || canvasRef.current) return undefined;
    let cnv: Canvas | null = null;
    try {
      cnv = new Canvas(canvasElRef.current, {
        width: MAX_DISPLAY_W,
        height: 700,
        backgroundColor: "",
        selection: true,
        preserveObjectStacking: true,
      });
      const brush = new PencilBrush(cnv);
      brush.width = 5;
      brush.color = "#000000";
      cnv.freeDrawingBrush = brush;
      brushRef.current = brush;
      canvasRef.current = cnv;

      cnv.on("object:added", (opt: unknown) => {
        const o = (opt as { target?: FabricObject }).target;
        if (o && !customName(o)) {
          counterRef.current += 1;
          setCustomProps(o, `${kindLabel(kindOf(o))} ${counterRef.current}`);
        }
        if (o) {
          try {
            (o as unknown as { on: (ev: string, fn: () => void) => void }).on(
              "changed",
              () => scheduleSnapshot(),
            );
          } catch {
            /* yoksay */
          }
        }
        refreshLayers(cnv as Canvas);
        scheduleSnapshot();
      });
      cnv.on("object:modified", () => {
        refreshLayers(cnv as Canvas);
        syncActiveFromCanvas(cnv as Canvas);
        scheduleSnapshot();
      });
      cnv.on("object:removed", () => {
        refreshLayers(cnv as Canvas);
        if (!restoringRef.current) scheduleSnapshot();
      });
      cnv.on("selection:created", (e: unknown) => {
        const sel = (e as { selected?: FabricObject[] }).selected;
        syncPropsFromObject(sel && sel[0] ? sel[0] : null);
      });
      cnv.on("selection:updated", (e: unknown) => {
        const sel = (e as { selected?: FabricObject[] }).selected;
        syncPropsFromObject(sel && sel[0] ? sel[0] : null);
      });
      cnv.on("selection:cleared", () => syncPropsFromObject(null));

      // Şekil sürükle-oluştur + metin tıklama
      cnv.on("mouse:down", (opt: unknown) => {
        if (restoringRef.current) return;
        const c = canvasRef.current;
        if (!c) return;
        const e = (opt as { e?: MouseEvent }).e;
        if (!e) return;
        const t = toolRef.current;
        if (t !== "rect" && t !== "ellipse" && t !== "text") return;
        let p: { x: number; y: number };
        try {
          p = c.getPointer(e);
        } catch {
          return;
        }
        try {
          if (t === "rect" || t === "ellipse") {
            counterRef.current += 1;
            let obj: FabricObject;
            if (t === "rect") {
              obj = new Rect({
                left: p.x,
                top: p.y,
                width: 1,
                height: 1,
                fill: DEFAULT_FILL,
                selectable: false,
                evented: false,
              });
            } else {
              obj = new FabricCircle({
                left: p.x,
                top: p.y,
                radius: 1,
                scaleX: 0.5,
                scaleY: 0.5,
                fill: DEFAULT_FILL,
                selectable: false,
                evented: false,
              });
            }
            setCustomProps(obj, `${kindLabel(t === "rect" ? "rect" : "ellipse")} ${counterRef.current}`);
            shapeDragRef.current = { obj, startX: p.x, startY: p.y, mode: t };
            c.add(obj);
          } else {
            counterRef.current += 1;
            const txt = new IText("Metin", {
              left: p.x,
              top: p.y,
              fontSize: 32,
              fill: DEFAULT_TEXT_FILL,
            });
            setCustomProps(txt, `Metin ${counterRef.current}`);
            c.add(txt);
            try {
              c.setActiveObject(txt);
              txt.enterEditing();
            } catch {
              /* yoksay */
            }
            setTool("select");
          }
        } catch (err) {
          store.pushConsole(`Araç kullanılamadı: ${String(err)}`);
        }
      });
      cnv.on("mouse:move", (opt: unknown) => {
        const drag = shapeDragRef.current;
        if (!drag || !cnv) return;
        const e = (opt as { e?: MouseEvent }).e;
        if (!e) return;
        let p: { x: number; y: number };
        try {
          p = cnv.getPointer(e);
        } catch {
          return;
        }
        const w = Math.abs(p.x - drag.startX);
        const h = Math.abs(p.y - drag.startY);
        const left = Math.min(drag.startX, p.x);
        const top = Math.min(drag.startY, p.y);
        try {
          if (drag.mode === "rect") {
            drag.obj.set({ left, top, width: Math.max(1, w), height: Math.max(1, h) });
          } else {
            drag.obj.set({
              left,
              top,
              scaleX: Math.max(0.5, w / 2),
              scaleY: Math.max(0.5, h / 2),
            });
          }
          (drag.obj as unknown as { dirty: boolean }).dirty = true;
          cnv.requestRenderAll();
        } catch {
          /* yoksay */
        }
      });
      cnv.on("mouse:up", (opt: unknown) => {
        const drag = shapeDragRef.current;
        if (!drag || !cnv) return;
        shapeDragRef.current = null;
        const e = (opt as { e?: MouseEvent }).e;
        try {
          if (e) {
            const p = cnv.getPointer(e);
            const w = Math.abs(p.x - drag.startX);
            const h = Math.abs(p.y - drag.startY);
            if (w < 4 || h < 4) {
              if (drag.mode === "rect") {
                drag.obj.set({ left: drag.startX, top: drag.startY, width: 80, height: 60 });
              } else {
                drag.obj.set({ left: drag.startX, top: drag.startY, scaleX: 40, scaleY: 30 });
              }
            }
          }
          const sel = toolRef.current === "select";
          drag.obj.set({ selectable: sel, evented: sel });
          drag.obj.setCoords();
          cnv.requestRenderAll();
        } catch {
          /* yoksay */
        }
        refreshLayers(cnv);
        scheduleSnapshot();
      });
    } catch (err) {
      store.pushConsole(`Tuval kurulamadı: ${String(err)}`);
      return undefined;
    }
    const created = cnv;
    return () => {
      if (historyTimerRef.current !== null) window.clearTimeout(historyTimerRef.current);
      historyTimerRef.current = null;
      try {
        created?.dispose();
      } catch {
        /* yoksay */
      }
      if (canvasRef.current === created) canvasRef.current = null;
      brushRef.current = null;
    };
    // Kurulum tek seferliktir; yardımcılar ref'ler üzerinden çalışır.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasPath]);

  // ---------------------------------------------------------- görsel yükleme

  useEffect(() => {
    if (!path) return undefined;
    const cnv = canvasRef.current;
    if (!cnv) return undefined;
    let cancelled = false;
    setLoading(true);
    setLoadError(null);
    void (async () => {
      try {
        if (!inTauri) {
          throw new Error("Tarayıcı modunda dosya açılamaz — masaüstü uygulamasında deneyin.");
        }
        const dataUrl = await loadImageDataUrl(path);
        if (cancelled) return;
        const img = await FabricImage.fromURL(dataUrl);
        if (cancelled || !canvasRef.current) return;
        const c = canvasRef.current;
        const natW = Math.max(1, Math.round(img.width ?? 0) || 1000);
        const natH = Math.max(1, Math.round(img.height ?? 0) || 1000);
        const availW = Math.max(320, (containerRef.current?.clientWidth ?? MAX_DISPLAY_W + 48) - 48);
        const availH = Math.max(240, (containerRef.current?.clientHeight ?? 848) - 48);
        const scale = Math.min(availW / natW, availH / natH, MAX_DISPLAY_W / natW, 1);
        const dispW = Math.max(1, Math.round(natW * scale));
        const dispH = Math.max(1, Math.round(natH * scale));

        if (historyTimerRef.current !== null) {
          window.clearTimeout(historyTimerRef.current);
          historyTimerRef.current = null;
        }
        try {
          c.discardActiveObject();
          [...c.getObjects()].forEach((o) => c.remove(o));
        } catch {
          /* yoksay */
        }
        c.setDimensions({ width: dispW, height: dispH });
        c.backgroundColor = "";
        setBgTransparent(true);
        setBgColor("#ffffff");
        naturalRef.current = { w: natW, h: natH };

        const baseName = baseNoExt(path);
        setCustomProps(img, baseName || "Görsel");
        img.set({
          left: 0,
          top: 0,
          scaleX: dispW / natW,
          scaleY: dispW / natW,
          selectable: toolRef.current === "select",
          evented: toolRef.current === "select",
        });
        c.add(img);
        try {
          if (toolRef.current === "select") c.setActiveObject(img);
        } catch {
          /* yoksay */
        }
        c.requestRenderAll();
        resetHistory();
        refreshLayers(c);
        syncPropsFromObject(toolRef.current === "select" ? img : null);
      } catch (e) {
        if (!cancelled) {
          const msg = e instanceof Error ? e.message : String(e);
          setLoadError(msg);
          store.pushConsole(`Görsel açılamadı: ${msg}`);
          setLayers([]);
          syncPropsFromObject(null);
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path]);

  // ---------------------------------------------------------- klavye

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (
        t &&
        (t.tagName === "INPUT" ||
          t.tagName === "TEXTAREA" ||
          t.tagName === "SELECT" ||
          t.isContentEditable)
      ) {
        return;
      }
      if (!canvasRef.current) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) actionsRef.current.redo();
        else actionsRef.current.undo();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        actionsRef.current.redo();
        return;
      }
      if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        actionsRef.current.deleteActive();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // ---------------------------------------------------------- aksiyonlar

  const pick = async () => {
    try {
      const picked = await dialogs.pickFile("Banner/fotoğraf seç", [
        { name: "Resimler", extensions: ["png", "jpg", "jpeg", "dds", "tga", "bmp", "webp", "gif"] },
      ]);
      if (picked) {
        setPath(picked);
        store.openPhoto(picked);
      }
    } catch (e) {
      store.pushConsole(`Dosya seçilemedi: ${String(e)}`);
    }
  };

  const openExternal = async () => {
    if (!path) return;
    if (!inTauri) {
      store.pushConsole("Tarayıcı modunda dosya açılamaz — masaüstü uygulamasında deneyin.");
      return;
    }
    try {
      await opener.open(path);
    } catch (e) {
      store.pushConsole(`Dış editör açılamadı: ${String(e)}`);
    }
  };

  const addImageLayer = async () => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    if (!inTauri) {
      store.pushConsole("Tarayıcı modunda görsel eklenemez — masaüstü uygulamasında deneyin.");
      return;
    }
    try {
      const picked = await dialogs.pickFile("Katman görseli seç", [
        { name: "Resimler", extensions: ["png", "jpg", "jpeg", "dds", "tga", "bmp", "webp", "gif"] },
      ]);
      if (!picked) return;
      const dataUrl = await loadImageDataUrl(picked);
      const img = await FabricImage.fromURL(dataUrl);
      const natW = Math.max(1, Math.round(img.width ?? 0) || 1000);
      const natH = Math.max(1, Math.round(img.height ?? 0) || 1000);
      const targetW = Math.min(natW, cnv.getWidth() * 0.8);
      const s = targetW / natW;
      counterRef.current += 1;
      setCustomProps(img, baseNoExt(picked) || `Görsel ${counterRef.current}`);
      img.set({
        left: Math.max(0, (cnv.getWidth() - natW * s) / 2),
        top: Math.max(0, (cnv.getHeight() - natH * s) / 2),
        scaleX: s,
        scaleY: s,
      });
      cnv.add(img);
      setTool("select");
      try {
        cnv.setActiveObject(img);
      } catch {
        /* yoksay */
      }
      cnv.requestRenderAll();
      refreshLayers(cnv);
      syncPropsFromObject(img);
    } catch (e) {
      store.pushConsole(`Görsel eklenemedi: ${String(e)}`);
    }
  };

  const saveAs = async (format: "png" | "dds") => {
    const cnv = canvasRef.current;
    if (!cnv || !path) return;
    if (!inTauri) {
      store.pushConsole("Tarayıcı modunda kaydedilemez — masaüstü uygulamasında deneyin.");
      return;
    }
    setSaving(format);
    try {
      const nat = naturalRef.current;
      const multiplier = nat && cnv.getWidth() > 0 ? nat.w / cnv.getWidth() : 1;
      // Backend PNG data URL bekler; DDS'i kendisi BC1'e çevirir.
      const dataUrl = cnv.toDataURL({ format: "png", multiplier });
      const defaultPath =
        format === "dds" ? withExt(path, "dds") : withExt(path, "png");
      const chosen = await dialogs.saveFile(
        format === "png" ? "PNG olarak kaydet" : "DDS olarak kaydet",
        defaultPath,
      );
      if (!chosen) return;
      await api.writeImageFile(chosen, dataUrl, format);
      store.pushConsole(`Kaydedildi: ${chosen}`);
    } catch (e) {
      store.pushConsole(`Kaydedilemedi: ${String(e)}`);
    } finally {
      setSaving(null);
    }
  };

  // Katman işlemleri -------------------------------------------------

  const selectLayer = (info: LayerInfo) => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    setTool("select");
    try {
      cnv.setActiveObject(info.obj);
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    syncPropsFromObject(info.obj);
  };

  const toggleVisible = (info: LayerInfo) => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      info.obj.set("visible", info.obj.visible === false ? true : false);
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    refreshLayers(cnv);
    scheduleSnapshot();
  };

  const toggleLock = (info: LayerInfo) => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    const locked = !!(info.obj.lockMovementX || info.obj.lockMovementY);
    try {
      info.obj.set({
        lockMovementX: !locked,
        lockMovementY: !locked,
        lockRotation: !locked,
        lockScalingX: !locked,
        lockScalingY: !locked,
      });
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    refreshLayers(cnv);
    scheduleSnapshot();
  };

  const bringForward = () => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      (o as unknown as { bringForward: () => void }).bringForward();
    } catch {
      try {
        (cnv as unknown as { bringObjectForward: (x: FabricObject) => void }).bringObjectForward(o);
      } catch {
        /* yoksay */
      }
    }
    cnv.requestRenderAll();
    refreshLayers(cnv);
    scheduleSnapshot();
  };

  const sendBackward = () => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      (o as unknown as { sendBackwards: () => void }).sendBackwards();
    } catch {
      try {
        (cnv as unknown as { sendObjectBackwards: (x: FabricObject) => void }).sendObjectBackwards(o);
      } catch {
        /* yoksay */
      }
    }
    cnv.requestRenderAll();
    refreshLayers(cnv);
    scheduleSnapshot();
  };

  const duplicateActive = async () => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      const cloned = await (o as unknown as { clone: (props?: string[]) => Promise<FabricObject> }).clone([
        "name",
        "icon",
        "filters",
      ]);
      counterRef.current += 1;
      const nm = customName(o) ?? kindLabel(kindOf(o));
      setCustomProps(cloned, `${nm} kopyası`);
      cloned.set({
        left: (o.left ?? 0) + 16,
        top: (o.top ?? 0) + 16,
        selectable: true,
        evented: true,
      });
      cnv.add(cloned);
      setTool("select");
      try {
        cnv.setActiveObject(cloned);
      } catch {
        /* yoksay */
      }
      cnv.requestRenderAll();
      refreshLayers(cnv);
      syncPropsFromObject(cloned);
    } catch (e) {
      store.pushConsole(`Katman çoğaltılamadı: ${String(e)}`);
    }
  };

  // Özellik değiştiriciler ------------------------------------------

  const applyOpacity = (v: number) => {
    setOpacityVal(v);
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      o.set("opacity", v / 100);
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  const applyImageFiltersUI = (vals: FilterVals, gray: boolean, sepia: boolean) => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      applyFiltersToImage(o, vals, gray, sepia);
      cnv.requestRenderAll();
    } catch (e) {
      store.pushConsole(`Filtre uygulanamadı: ${String(e)}`);
    }
    scheduleSnapshot();
  };

  const applyTextColor = (v: string) => {
    setTextColor(v);
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      (o as unknown as { set: (k: string, val: unknown) => void }).set("fill", v);
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  const applyTextSize = (v: number) => {
    setTextSize(v);
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      (o as unknown as { set: (k: string, val: unknown) => void }).set("fontSize", v);
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  const applyShapeFill = (v: string) => {
    setShapeFill(v);
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      if (kindOf(o) === "path") {
        (o as unknown as { set: (k: string, val: unknown) => void }).set("stroke", v);
      } else {
        (o as unknown as { set: (k: string, val: unknown) => void }).set("fill", v);
      }
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  const applyBgColor = (v: string) => {
    setBgColor(v);
    setBgTransparent(false);
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      cnv.backgroundColor = v;
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  const applyBgTransparent = (on: boolean) => {
    setBgTransparent(on);
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      cnv.backgroundColor = on ? "" : bgColor;
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
    scheduleSnapshot();
  };

  // ---------------------------------------------------------- görünüm

  const styleTag = (
    <style>{`
      .uw-photo-btn-primary:hover { background: var(--accent-hover); }
      .uw-photo-btn-secondary:hover { background: var(--btn-secondary-hover); }
      .uw-photo-tool:hover { background: var(--btn-secondary-hover); }
      .uw-photo-layer:hover { background: var(--surface-hover); }
      input[type="color"].uw-photo-color {
        width: 28px; height: 22px; padding: 0; border: 1px solid var(--input-border);
        border-radius: 4px; background: var(--input-bg); cursor: pointer; flex-shrink: 0;
      }
    `}</style>
  );

  const rootStyle: React.CSSProperties = {
    display: "flex",
    flexDirection: "column",
    height: "100%",
    background: "var(--bg)",
    color: "var(--text)",
    overflow: "hidden",
  };

  if (!path) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <div
          style={{
            flex: 1,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 12,
            padding: 32,
            textAlign: "center",
          }}
        >
          <ImageIcon size={44} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
          <div style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)" }}>
            Banner/fotoğraf tezgâhı
          </div>
          <p
            style={{
              margin: 0,
              maxWidth: 460,
              fontSize: 12.5,
              lineHeight: 1.65,
              color: "var(--muted)",
            }}
          >
            Görseli açın; katmanlar, fırça, şekil ve metin araçlarıyla düzenleyip PNG ya da DDS
            (BC1 + mipmap) olarak kaydedin.
          </p>
          <button
            type="button"
            className="uw-photo-btn-primary"
            style={{ ...btnPrimary, padding: "7px 16px", fontSize: 13 }}
            onClick={() => void pick()}
          >
            <FolderOpen size={14} />
            Dosya seç
          </button>
          <button
            type="button"
            className="uw-photo-btn-secondary"
            style={btnSecondary}
            title="Kod çalışma alanına dön (Esc)"
            onClick={() => store.setWorkMode("code")}
          >
            <Code size={14} />
            Koda dön
          </button>
        </div>
      </div>
    );
  }

  const { name, ext } = splitPath(path);

  const tools: Array<{ id: Tool | "image" | "erase"; label: string; icon: React.ReactNode; action?: () => void }> = [
    { id: "select", label: "Seç", icon: <MousePointer2 size={16} /> },
    { id: "brush", label: "Fırça", icon: <Brush size={16} /> },
    { id: "rect", label: "Dikdörtgen", icon: <Square size={16} /> },
    { id: "ellipse", label: "Elips", icon: <Circle size={16} /> },
    { id: "text", label: "Metin", icon: <Type size={16} /> },
    { id: "image", label: "Görsel ekle", icon: <ImagePlus size={16} />, action: () => void addImageLayer() },
    { id: "erase", label: "Sil (seçili katman)", icon: <Eraser size={16} />, action: () => deleteActiveObject() },
  ];

  const activeKind = activeObj ? kindOf(activeObj) : null;

  const layerIcon = (kind: LayerKind) => {
    if (kind === "image") return <ImageIcon size={14} />;
    if (kind === "text") return <Type size={14} />;
    if (kind === "ellipse") return <Circle size={14} />;
    if (kind === "path") return <PenLine size={14} />;
    return <Square size={14} />;
  };

  return (
    <div style={rootStyle}>
      {styleTag}

      {/* Üst bar */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--chrome)",
          flexShrink: 0,
        }}
      >
        <div style={{ minWidth: 0, maxWidth: 420 }} title={path}>
          <div
            style={{
              fontSize: 13,
              fontWeight: 600,
              color: "var(--text-strong)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {name}
          </div>
        </div>
        {ext && (
          <span
            className="mono"
            style={{
              fontSize: 11,
              fontWeight: 600,
              textTransform: "uppercase",
              color: "var(--muted)",
              background: "var(--btn-secondary)",
              border: "1px solid var(--widget-border)",
              borderRadius: 999,
              padding: "2px 9px",
            }}
          >
            {ext}
          </span>
        )}

        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={{ ...iconBtn, border: "1px solid var(--widget-border)", opacity: canUndo ? 1 : 0.4 }}
          title="Geri al (Ctrl+Z)"
          disabled={!canUndo}
          onClick={() => undo()}
        >
          <Undo2 size={15} />
        </button>
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={{ ...iconBtn, border: "1px solid var(--widget-border)", opacity: canRedo ? 1 : 0.4 }}
          title="Yinele (Ctrl+Shift+Z)"
          disabled={!canRedo}
          onClick={() => redo()}
        >
          <Redo2 size={15} />
        </button>

        <span style={{ marginLeft: "auto" }} />
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={btnSecondary}
          title="Kod çalışma alanına dön (Esc)"
          onClick={() => store.setWorkMode("code")}
        >
          <Code size={14} />
          Koda dön
        </button>
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={btnSecondary}
          onClick={() => void openExternal()}
        >
          <ExternalLink size={14} />
          Dış editörde aç
        </button>
        <button
          type="button"
          style={{ ...btnAccentOutline, opacity: saving ? 0.6 : 1 }}
          title="DDS: BC1 + mipmap (banner atlaları için)"
          disabled={saving !== null}
          onClick={() => void saveAs("dds")}
        >
          {saving === "dds" ? "Kaydediliyor…" : "DDS olarak kaydet"}
        </button>
        <button
          type="button"
          className="uw-photo-btn-primary"
          style={{ ...btnPrimary, opacity: saving ? 0.6 : 1 }}
          disabled={saving !== null}
          onClick={() => void saveAs("png")}
        >
          {saving === "png" ? "Kaydediliyor…" : "Kaydet (PNG)"}
        </button>
      </div>

      {/* Fırça satırı */}
      {tool === "brush" && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 10,
            padding: "6px 12px",
            borderBottom: "1px solid var(--border)",
            background: "var(--chrome)",
            flexShrink: 0,
          }}
        >
          <span style={{ fontSize: 12, color: "var(--muted)" }}>Fırça boyutu</span>
          <input
            type="range"
            min={1}
            max={40}
            value={brushSize}
            onChange={(e) => setBrushSize(Number(e.target.value))}
            style={{ accentColor: "var(--accent)", width: 160 }}
          />
          <span className="mono" style={{ fontSize: 11, color: "var(--text)", minWidth: 24 }}>
            {brushSize}px
          </span>
          <input
            type="color"
            className="uw-photo-color"
            value={brushColor}
            title="Fırça rengi"
            onChange={(e) => setBrushColor(e.target.value)}
          />
          <span style={{ fontSize: 11.5, color: "var(--faint)" }}>
            Serbest çizim için tuvali sürükleyin.
          </span>
        </div>
      )}

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Sol araç çubuğu */}
        <div
          style={{
            width: 44,
            flexShrink: 0,
            background: "var(--chrome)",
            borderRight: "1px solid var(--border)",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            padding: "6px 0",
            gap: 4,
          }}
        >
          {tools.map((t) => {
            const isActive = t.id === tool;
            return (
              <button
                key={t.id}
                type="button"
                className="uw-photo-tool"
                title={t.label}
                aria-label={t.label}
                onClick={() => {
                  if (t.action) t.action();
                  else if (t.id === "select" || t.id === "brush" || t.id === "rect" || t.id === "ellipse" || t.id === "text") {
                    setTool(t.id);
                  }
                }}
                style={{
                  ...iconBtn,
                  width: 34,
                  height: 34,
                  color: isActive ? "var(--text-strong)" : "var(--muted)",
                  background: isActive ? "var(--selection)" : "transparent",
                }}
              >
                {t.icon}
              </button>
            );
          })}
          <span style={{ flex: 1 }} />
          <button
            type="button"
            className="uw-photo-tool"
            style={{ ...iconBtn, width: 34, height: 34, color: "var(--muted)" }}
            title="Başka dosya aç"
            aria-label="Başka dosya aç"
            onClick={() => void pick()}
          >
            <FolderOpen size={16} />
          </button>
        </div>

        {/* Merkez tuval */}
        <div
          ref={containerRef}
          style={{
            flex: 1,
            minWidth: 0,
            minHeight: 0,
            overflow: "auto",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 20,
            position: "relative",
            backgroundColor: "var(--surface)",
            backgroundImage:
              "conic-gradient(var(--border) 25%, transparent 0 50%, var(--border) 0 75%, transparent 0)",
            backgroundSize: "18px 18px",
          }}
        >
          <div
            style={{
              lineHeight: 0,
              border: "1px solid var(--border-strong)",
              boxShadow: "0 6px 24px var(--shadow)",
              flexShrink: 0,
            }}
          >
            <canvas ref={canvasElRef} />
          </div>

          {loading && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                color: "var(--muted)",
                fontSize: 12.5,
                background: "color-mix(in srgb, var(--bg) 45%, transparent)",
                pointerEvents: "none",
              }}
            >
              Görsel yükleniyor…
            </div>
          )}

          {loadError && !loading && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                padding: 20,
                background: "color-mix(in srgb, var(--bg) 55%, transparent)",
              }}
            >
              <div
                style={{
                  maxWidth: 480,
                  background: "var(--surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 6,
                  padding: "24px 24px 20px",
                  textAlign: "center",
                  boxShadow: "0 6px 24px var(--shadow)",
                }}
              >
                <AlertTriangle size={32} strokeWidth={1.4} style={{ color: "var(--warning)" }} />
                <div
                  style={{
                    marginTop: 10,
                    fontSize: 14,
                    fontWeight: 600,
                    color: "var(--text-strong)",
                  }}
                >
                  Görsel açılamadı
                </div>
                <div
                  style={{
                    marginTop: 8,
                    fontSize: 12.5,
                    lineHeight: 1.65,
                    color: "var(--muted)",
                  }}
                >
                  <span className="mono" style={{ fontSize: 11.5, overflowWrap: "anywhere" }}>
                    {path}
                  </span>
                  <div style={{ marginTop: 8 }}>{loadError}</div>
                </div>
                <div style={{ marginTop: 16, display: "flex", gap: 8, justifyContent: "center" }}>
                  <button
                    type="button"
                    className="uw-photo-btn-primary"
                    style={{ ...btnPrimary, padding: "8px 18px", fontSize: 13 }}
                    onClick={() => void openExternal()}
                  >
                    <ExternalLink size={14} />
                    Dış editörde aç
                  </button>
                  <button
                    type="button"
                    className="uw-photo-btn-secondary"
                    style={btnSecondary}
                    onClick={() => void pick()}
                  >
                    <FolderOpen size={14} />
                    Dosya seç
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Sağ panel */}
        <aside
          style={{
            width: 260,
            flexShrink: 0,
            background: "var(--chrome)",
            borderLeft: "1px solid var(--border)",
            overflowY: "auto",
            display: "flex",
            flexDirection: "column",
          }}
        >
          <div style={sectionHead}>Katmanlar</div>
          <div style={{ display: "flex", flexDirection: "column", gap: 1, padding: "0 6px" }}>
            {layers.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--faint)", padding: "6px 8px" }}>
                Katman yok
              </div>
            ) : (
              layers.map((info, idx) => {
                const selected = activeObj === info.obj;
                return (
                  <div
                    key={`${idx}:${info.name}`}
                    className="uw-photo-layer"
                    onClick={() => selectLayer(info)}
                    title={info.name}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 6,
                      padding: "5px 6px",
                      borderRadius: 4,
                      cursor: "pointer",
                      background: selected ? "var(--list-selected)" : "transparent",
                      color: "var(--muted)",
                    }}
                  >
                    <span style={{ display: "inline-flex", flexShrink: 0 }}>{layerIcon(info.kind)}</span>
                    <span
                      style={{
                        flex: 1,
                        minWidth: 0,
                        fontSize: 12.5,
                        color: info.visible ? "var(--text)" : "var(--faint)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {info.name}
                    </span>
                    <button
                      type="button"
                      style={iconBtn}
                      title={info.visible ? "Katmanı gizle" : "Katmanı göster"}
                      aria-label={info.visible ? "Katmanı gizle" : "Katmanı göster"}
                      onClick={(e) => {
                        e.stopPropagation();
                        toggleVisible(info);
                      }}
                    >
                      {info.visible ? <Eye size={14} /> : <EyeOff size={14} />}
                    </button>
                    <button
                      type="button"
                      style={iconBtn}
                      title={info.locked ? "Kilidi aç" : "Katmanı kilitle"}
                      aria-label={info.locked ? "Kilidi aç" : "Katmanı kilitle"}
                      onClick={(e) => {
                        e.stopPropagation();
                        toggleLock(info);
                      }}
                    >
                      {info.locked ? <Lock size={14} /> : <LockOpen size={14} />}
                    </button>
                  </div>
                );
              })
            )}
          </div>

          <div
            style={{
              display: "flex",
              gap: 4,
              padding: "8px 8px 4px",
              borderTop: "1px solid var(--border)",
              marginTop: 8,
            }}
          >
            {[
              { label: "Öne al", icon: <ArrowUp size={15} />, fn: bringForward },
              { label: "Arkaya al", icon: <ArrowDown size={15} />, fn: sendBackward },
              { label: "Çoğalt", icon: <Copy size={15} />, fn: () => void duplicateActive() },
              { label: "Sil", icon: <Trash2 size={15} />, fn: () => deleteActiveObject() },
            ].map((b) => (
              <button
                key={b.label}
                type="button"
                className="uw-photo-btn-secondary"
                style={{
                  ...btnSecondary,
                  flex: 1,
                  justifyContent: "center",
                  padding: "6px 4px",
                  opacity: activeObj ? 1 : 0.4,
                }}
                title={b.label}
                disabled={!activeObj}
                onClick={b.fn}
              >
                {b.icon}
                <span style={{ fontSize: 11.5 }}>{b.label}</span>
              </button>
            ))}
          </div>

          <div style={sectionHead}>Özellikler</div>
          {!activeObj ? (
            <div style={{ fontSize: 12, color: "var(--faint)", padding: "4px 12px" }}>
              Seçili katman yok — çalışmak için katmana tıklayın.
            </div>
          ) : (
            <div style={{ paddingBottom: 6 }}>
              <SliderRow label="Opaklık" value={opacityVal} min={0} max={100} suffix="%" onChange={applyOpacity} />

              {activeKind === "image" && (
                <>
                  <div style={{ ...sectionHead, paddingTop: 10 }}>Filtreler</div>
                  <SliderRow
                    label="Parlaklık"
                    value={filterVals.brightness}
                    min={-100}
                    max={100}
                    onChange={(v) => {
                      const next = { ...filterVals, brightness: v };
                      setFilterVals(next);
                      applyImageFiltersUI(next, grayOn, sepiaOn);
                    }}
                  />
                  <SliderRow
                    label="Kontrast"
                    value={filterVals.contrast}
                    min={-100}
                    max={100}
                    onChange={(v) => {
                      const next = { ...filterVals, contrast: v };
                      setFilterVals(next);
                      applyImageFiltersUI(next, grayOn, sepiaOn);
                    }}
                  />
                  <SliderRow
                    label="Doygunluk"
                    value={filterVals.saturation}
                    min={-100}
                    max={100}
                    onChange={(v) => {
                      const next = { ...filterVals, saturation: v };
                      setFilterVals(next);
                      applyImageFiltersUI(next, grayOn, sepiaOn);
                    }}
                  />
                  <SliderRow
                    label="Bulanıklık"
                    value={filterVals.blur}
                    min={0}
                    max={20}
                    onChange={(v) => {
                      const next = { ...filterVals, blur: v };
                      setFilterVals(next);
                      applyImageFiltersUI(next, grayOn, sepiaOn);
                    }}
                  />
                  <ToggleRow
                    label="Gri tonlama"
                    checked={grayOn}
                    onChange={(v) => {
                      setGrayOn(v);
                      applyImageFiltersUI(filterVals, v, sepiaOn);
                    }}
                  />
                  <ToggleRow
                    label="Sepya"
                    checked={sepiaOn}
                    onChange={(v) => {
                      setSepiaOn(v);
                      applyImageFiltersUI(filterVals, grayOn, v);
                    }}
                  />
                </>
              )}

              {activeKind === "text" && (
                <>
                  <label
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      padding: "4px 12px",
                      fontSize: 12,
                      color: "var(--muted)",
                    }}
                  >
                    <span style={{ width: 92, flexShrink: 0 }}>Renk</span>
                    <input
                      type="color"
                      className="uw-photo-color"
                      value={textColor}
                      onChange={(e) => applyTextColor(e.target.value)}
                    />
                    <span className="mono" style={{ fontSize: 11, color: "var(--text)" }}>
                      {textColor}
                    </span>
                  </label>
                  <SliderRow label="Yazı boyutu" value={textSize} min={8} max={120} onChange={applyTextSize} />
                  <div style={{ fontSize: 11.5, color: "var(--faint)", padding: "2px 12px" }}>
                    Yazıyı düzenlemek için çift tıklayın.
                  </div>
                </>
              )}

              {(activeKind === "rect" || activeKind === "ellipse" || activeKind === "shape" || activeKind === "path") && (
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    padding: "4px 12px",
                    fontSize: 12,
                    color: "var(--muted)",
                  }}
                >
                  <span style={{ width: 92, flexShrink: 0 }}>
                    {activeKind === "path" ? "Fırça rengi" : "Dolgu rengi"}
                  </span>
                  <input
                    type="color"
                    className="uw-photo-color"
                    value={shapeFill}
                    onChange={(e) => applyShapeFill(e.target.value)}
                  />
                  <span className="mono" style={{ fontSize: 11, color: "var(--text)" }}>
                    {shapeFill}
                  </span>
                </label>
              )}
            </div>
          )}

          <div style={{ borderTop: "1px solid var(--border)", marginTop: 4 }}>
            <div style={sectionHead}>Arka plan</div>
            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                padding: "4px 12px",
                fontSize: 12,
                color: "var(--muted)",
              }}
            >
              <span style={{ width: 92, flexShrink: 0 }}>Renk</span>
              <input
                type="color"
                className="uw-photo-color"
                value={bgColor}
                disabled={bgTransparent}
                style={{ opacity: bgTransparent ? 0.4 : 1 }}
                onChange={(e) => applyBgColor(e.target.value)}
              />
              <span className="mono" style={{ fontSize: 11, color: "var(--text)" }}>
                {bgTransparent ? "şeffaf" : bgColor}
              </span>
            </label>
            <ToggleRow label="Şeffaf arka plan" checked={bgTransparent} onChange={applyBgTransparent} />
          </div>

          <div
            style={{
              marginTop: "auto",
              padding: "10px 12px 14px",
              fontSize: 11.5,
              lineHeight: 1.6,
              color: "var(--faint)",
              borderTop: "1px solid var(--border)",
            }}
          >
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <AlertTriangle size={12} style={{ color: "var(--warning)", flexShrink: 0 }} />
              DDS: BC1 + mipmap (banner atlaları için)
            </span>
          </div>
        </aside>
      </div>
    </div>
  );
}
