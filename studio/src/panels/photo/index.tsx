// Photo — UW Studio fotoğraf tezgâhı (Photoshop tarzı düzenleyici).
// Fabric.js v6 canvas'ı üzerinde katmanlı düzenleme: araçlar (seç/fırça/
// şekil/metin/görsel), katman listesi, özellikler (opaklık + görsel
// filtreleri) ve PNG/DDS kaydetme. Kaydetme backend'de `write_image_file`
// ile yapılır (PNG data URL -> PNG ya da BC1 DDS transcode).
//
// ---------------------------------------------------------------------------
// PHOTOCRAFT PARITY CHECKLIST (upstream: github.com/storytold/photocraft,
// MIT OR Apache-2.0; README "Features / Everything in the box", 2026-12 ile).
// Sahibi talebi (2026-12-10): Photocraft eksiksiz, uygulama-içinde-uygulama,
// tasarım dili korunarak. Panel varsayılan olarak PHOTOCRAFT ana ekranını
// açar. Fabric editör buna yapışık "Hızlı düzeltme (yerleşik)" sekmesidir —
// canvas DOM'da saklanır, gizlenir ama silinmez.
// PHOTOCRAFT AKIŞI (sahibi doğruladı: HWND gömme onda çalışmıyor, ayrı
// pencere açılıyor — embed geri alındı, birincil yol artık ayrı pencere):
// "Photocraft'ta aç" api.launchExe ile tespit edilen exe'yi ayrı pencerede
// açar. Panel, açık ana görsel yolunu panel durduğu sürece izler (odak/
// görünürlük + 2.5 sn aralık kontrolü) — dış editörün panelden başlatılıp
// başlatılmadığına bakmaz; Photocraft ayrı pencerede kaydettikçe önizleme
// tazelenir. Backend'de stat/mtime komutu yoktur (api.ts'te metadata çağrısı
// yok); değişim sinyali mevcut convert/read komutlarıyla alınan içerik
// parmak izidir. Hızlı tuval temizse kendiliğinden yeniden yüklenir (DDS
// yükleme bildirimiyle); kirliyken tuval ezilmez, "Yeniden yükle/Kaldır"
// mini-bar'ı çıkar. Hızlı editörün kendi kaydı (aynı ana yola) dış değişim
// sayılmaz. Gömme komutları (photocraft_embed/place/close) Tur17-W3'te kaldırıldı:
// ayrı pencere birincil ve tek yoldur (çağıranı olmayan komutlar yüzeyde tutulmaz).
// ---------------------------------------------------------------------------
// VAR (fabric.js eşdeğeri):
//  [x] Katmanlar: liste, seç, sil, çoğalt, gizle/göster, kilitle, öne/arkaya
//  [x] Fırça (boyut+renk), Dikdörtgen, Elips, Metin (renk+boyut), Görsel katmanı
//  [x] Serbest taşı/scale/rotate tutamaçları (select aracı, fabric kontrolleri)
//  [x] Opaklık; görsel filtreleri: parlaklık/kontrast/doygunluk/bulanıklık/
//      gri tonlama/sepya (Photocraft: 16 adjustment layer — bkz. EKSİK)
//  [x] Arka plan rengi / şeffaf; Undo/Redo (Ctrl+Z/Y); PNG kaydet
//  [x] DDS açma (backend PNG çevirimi) + DDS kaydetme (BC1+mipmap) — UW'ye özgü,
//      üst akışta YOK (bizim farkımız, banner hattı)
//  [x] Dış editörde aç; Photocraft bulunursa Photocraft'ta aç
//      (api.photocraftPath + api.launchExe, bulunamazsa opener.open fallback)
// BU TURDA EKLENDİ (hızlı kazanımlar):
//  [x] Crop-to-selection ("Seçimi kırp": sürükle dikdörtgen -> tuvali kırp)
//  [x] Aktif nesne döndür ±90°, yatay/dikey çevir; tuvalin tamamını 90° döndür
//  [x] Gerçek piksel silgi (destination-out fırça darbesi; alt katmanları siler)
//  [x] Damla (eyedropper): tuvalden piksel -> fırça/dolgu/metin rengi
// EKSİK (üst akışta var, bizde yok — öncelik sırasıyla):
//  [ ] Seçim araçları: marquee/lasso/magic wand/quick+object select/select
//      subject/select&mask (bizde yalnız crop dikdörtgeni var)
//  [ ] 71 aracın kalanı: clone/healing/patch, gradient, paint bucket,
//      dodge/burn/sponge, smudge, pen/curvature, polygon/star/line/custom
//      shape, triangle, slice/frame, hand/zoom, ruler/note/count...
//  [ ] Adjustment layers (16): curves, levels+histogram, vibrance, hue/sat,
//      channel mixer, gradient map, selective color, photo filter, lookup...
//      (bizde yıkıcı görsel filtreleri var, canlı katman değil)
//  [ ] Katman maskeleri, clipping mask, katman grupları, blend mode'lar (27+6)
//  [ ] Layer styles: drop/inner shadow, glow, bevel/emboss, satin, stroke,
//      color/gradient/pattern overlay (bizde hiçbiri yok)
//  [ ] Fırça motoru derinliği: pressure/scatter/texture/dual brush/dynamics
//  [ ] Tipografi: font, weight, leading, tracking, hizalama, paragraf metin
//      (bizde yalnız boyut+renk); tüm şekil/pen vektör araçları + yollar paneli
//  [ ] Filtre galerisi: blur çeşitleri, sharpen, noise, distort, stylize,
//      render (bizde 6 basit filtre); smart object/smart filter
//  [ ] Image/Canvas Size diyaloğu, Fill/Stroke, guides/rulers/grid/snapping
//  [ ] Export As diyaloğu (format/kalite/ölçek/önizleme/boyut tahmini)
//  [ ] Formatlar: PSD/PSB, TIFF, ORA, XCF, KRA, PDN, SVG katman, WebP/JPEG...
//      (bizde: PNG/JPG/WebP/GIF/BMP/TGA okuma + PNG/DDS yazma)
//  [ ] Bit derinliği/renk modeli (16/32-bit, CMYK/Lab, ICC) — bizde 8-bit RGB
//  [ ] History paneli adımları, history brush, actions/command palette
// GÖMME KARARI (verildi): (a) dış süreç başlatma + dönüşte otomatik önizleme
// tazeleme [yapıldı — birincil yol; HWND gömme sahibinde çalışmadı, geri
// alındı], (b) upstream Web/WASM derlemesini panel içi iframe'da koşma
// (MIT/Apache lisanslı, ama bundle boyutu/performans bilinmiyor), (c) fabric
// cephesiyle yetinme. Parite işi yukarıdaki EKSİK listesini fabric'e taşır.

import React, { useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Brush,
  Camera,
  Check,
  Circle,
  Code,
  Copy,
  Crop,
  Eraser,
  ExternalLink,
  Eye,
  EyeOff,
  FlipHorizontal2,
  FlipVertical2,
  FolderOpen,
  History as HistoryIcon,
  Image as ImageIcon,
  ImagePlus,
  Lock,
  LockOpen,
  MousePointer2,
  PenLine,
  Pipette,
  Redo2,
  RotateCcw,
  RotateCw,
  Square,
  Trash2,
  Type,
  Undo2,
  X,
  Zap,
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
import { ask } from "@tauri-apps/plugin-dialog";
import { api, dialogs, inTauri, opener } from "../../api";
import { useStudio, type ExitGuard } from "../../store";

const WEB_EXTS = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp"]);
const DEFAULT_FILL = "#0078d4";
const DEFAULT_TEXT_FILL = "#0078d4";
const MAX_DISPLAY_W = 1100;
const HISTORY_LIMIT = 30;

type Tool = "select" | "brush" | "eraser" | "rect" | "ellipse" | "text" | "crop" | "eyedropper";

interface CropBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Gerçek piksel silgi: PencilBrush darbesini destination-out kompozit ile
 * üretir; darbe, kendinden ÖNCE çizilen her şeyi (temel görsel dahil) canvas
 * üzerinde şeffaf yapar. `globalCompositeOperation` fabric'in state
 * özelliklerindendir, bu yüzden geçmiş (toObject) ve PNG/DDS dışa aktarımında
 * korunur. objectCaching kapatılır: önbellekli nesne destination-out'u
 * yanlış uygulayabilir.
 */
class EraserBrush extends PencilBrush {
  override createPath(pathData: Parameters<PencilBrush["createPath"]>[0]) {
    const path = super.createPath(pathData);
    path.globalCompositeOperation = "destination-out";
    path.objectCaching = false;
    return path;
  }
}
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

/** Aynı dosya mı? Windows yol farklarını (büyük/küçük harf, ayraç) yoksayar. */
function samePath(a: string, b: string): boolean {
  const norm = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
  return norm(a) === norm(b);
}

/** Web'de açılabilenleri doğrudan oku; dds/tga (ve bilinmeyenleri) backend'de PNG'ye çevir. */
async function loadImageDataUrl(path: string): Promise<string> {
  const ext = extOf(path);
  if (WEB_EXTS.has(ext)) return api.readImageDataUrl(path);
  // dds/tga ve diğerleri: backend'de PNG'ye çevirmeyi dene.
  return api.convertImageToPngDataUrl(path);
}

/**
 * Önizleme verisi / içerik parmak izi. Backend'de stat/mtime komutu yoktur;
 * dış editörde düzenlenen dosyanın değişimini algılamanın mevcut komutlarla
 * yolu budur: aynı dönüşümün çıktısı değiştiyse dosya değişmiştir.
 */
async function previewDataUrl(path: string): Promise<string> {
  try {
    return await api.convertImageToPngDataUrl(path);
  } catch {
    return loadImageDataUrl(path);
  }
}

const PHOTO_RECENT_KEY = "uw-photo-recent-images";

/** Son açılan görseller (yalnız bu panelin yerel kaydı; en fazla 8). */
function loadRecentImages(): string[] {
  try {
    const raw = localStorage.getItem(PHOTO_RECENT_KEY);
    if (!raw) return [];
    const arr = JSON.parse(raw) as unknown;
    return Array.isArray(arr)
      ? arr.filter((x): x is string => typeof x === "string" && x.length > 0).slice(0, 8)
      : [];
  } catch {
    return [];
  }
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
  gap: 5,
  height: 26,
  padding: "0 12px",
  fontSize: "var(--fs-md)",
  fontWeight: 600,
  color: "#fff",
  background: "var(--accent)",
  border: "1px solid var(--accent-border)",
  boxShadow: "var(--btn-bevel)",
  borderRadius: 2,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 26,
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

const btnAccentOutline: React.CSSProperties = {
  ...btnSecondary,
  color: "var(--link)",
  background: "transparent",
  border: "1px solid var(--accent)",
  boxShadow: "none",
};

const iconBtn: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 26,
  height: 26,
  padding: 0,
  color: "var(--text)",
  background: "transparent",
  border: "1px solid transparent",
  borderRadius: 2,
  cursor: "pointer",
  flexShrink: 0,
};

const sectionHead: React.CSSProperties = {
  fontSize: "var(--fs-sm)",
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
      <span style={{ fontSize: "var(--fs-md)", color: "var(--muted)", width: 92, flexShrink: 0 }}>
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
        style={{ fontSize: "var(--fs-sm)", color: "var(--text)", minWidth: 40, textAlign: "right" }}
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
        fontSize: "var(--fs-md)",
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
  // Koşulsuz yaz: params temizlenirse (path undefined) eski görsel takılı kalmasın.
  // Ama başka dosya kaydedilmemiş iş varken açılıyorsa önce sorulur; vazgeçilirse
  // store'daki yol mevcut görsele geri alınır, tuval hiç yeniden yüklenmez.
  useEffect(() => {
    if (paramPath !== pathRef.current && !confirmDiscard(true)) {
      if (pathRef.current) store.openPhoto(pathRef.current);
      return;
    }
    setPath(paramPath);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paramPath]);

  useEffect(() => {
    pathRef.current = path;
  }, [path]);

  const pathRef = useRef<string | undefined>(undefined);
  const canvasElRef = useRef<HTMLCanvasElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<Canvas | null>(null);
  const brushRef = useRef<PencilBrush | null>(null);
  const eraserBrushRef = useRef<EraserBrush | null>(null);
  const toolRef = useRef<Tool>("select");
  const prevToolRef = useRef<Tool>("brush");
  const brushSizeRef = useRef(5);
  const brushColorRef = useRef("#000000");
  // Şekil/metin oluşturma tek-seferlik canvas kurulumu içinde çalışır; o anki
  // seçili renk/boyut state kapanımında bayat kalır. Bu ref'ler günceli tutar.
  const shapeFillRef = useRef(DEFAULT_FILL);
  const textColorRef = useRef(DEFAULT_TEXT_FILL);
  const textSizeRef = useRef(32);
  const cropDragRef = useRef<{ startX: number; startY: number } | null>(null);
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
  // DDS dürüstlük bildirimi: yüklemede DXT1 alfa kaybı, kayıtta BC1 1-bit alfa.
  // Tek satır, modal değil; kapatılan anahtar (tür+dosya) aynı açılışta yeniden
  // gösterilmez, başka dosyada yeniden görünür.
  const [ddsNotice, setDdsNotice] = useState<{ kind: "load" | "save"; key: string } | null>(null);
  const ddsNoticeDismissedRef = useRef<string | null>(null);
  const showDdsNotice = (kind: "load" | "save", key: string) => {
    if (ddsNoticeDismissedRef.current !== key) setDdsNotice({ kind, key });
  };
  const dismissDdsNotice = () => {
    if (ddsNotice) ddsNoticeDismissedRef.current = ddsNotice.key;
    setDdsNotice(null);
  };
  const [cropBox, setCropBox] = useState<CropBox | null>(null);
  const [photocraftExe, setPhotocraftExe] = useState<string | null>(null);
  // Photocraft-first ana ekran durumu: sekme, küçük önizleme, son açılanlar,
  // başlatma bildirimi. Canvas gizliyken de DOM'da kalır (aşağıda sekme notu).
  const [photocraftChecked, setPhotocraftChecked] = useState(false);
  const [panelMode, setPanelMode] = useState<"photocraft" | "quick">("photocraft");
  const panelModeRef = useRef<"photocraft" | "quick">("photocraft");
  const [thumbUrl, setThumbUrl] = useState<string | null>(null);
  const [thumbError, setThumbError] = useState<string | null>(null);
  const [recentImages, setRecentImages] = useState<string[]>(() => loadRecentImages());
  const [launchStatus, setLaunchStatus] = useState<string | null>(null);
  const [launchBusy, setLaunchBusy] = useState(false);
  // Ana görselin dış değişim takibi (W9-18): panelde açık ana yol, panel
  // durduğu sürece içerik parmak iziyle izlenir — Photocraft ya da başka bir
  // dış editör ayrı pencerede kaydetse de. Kirliyken yalnız yerel mini-bar;
  // store'un externalChangedPaths'i metin editörlerinindir, buraya girmez.
  const externalFingerprintRef = useRef<string | null>(null);
  const [externalChangedPath, setExternalChangedPath] = useState<string | null>(null);
  // Hızlı editörün kendi kaydı (aynı ana yola) dış değişim sayılmaz: kayıt
  // uçuşundaki hedef yol; parmak izi kayıt sonrası taze içerikle güncellenir.
  const selfSavePathRef = useRef<string | null>(null);
  const [editorReloadNonce, setEditorReloadNonce] = useState(0);
  const loadedHiddenRef = useRef(false);

  // Fırça/şekil/metin renk ref'lerini state ile senkronla (kurulum kapanımı için).
  useEffect(() => {
    brushSizeRef.current = brushSize;
    brushColorRef.current = brushColor;
  }, [brushSize, brushColor]);
  useEffect(() => {
    shapeFillRef.current = shapeFill;
  }, [shapeFill]);
  useEffect(() => {
    textColorRef.current = textColor;
    textSizeRef.current = textSize;
  }, [textColor, textSize]);

  // Photocraft kurulu mu? Backend (lane 6) yolu bildirir; yoksa dış editöre düşülür.
  useEffect(() => {
    if (!inTauri) {
      setPhotocraftChecked(true);
      return undefined;
    }
    let alive = true;
    api
      .photocraftPath()
      .then((p) => {
        if (alive) {
          setPhotocraftExe(p);
          setPhotocraftChecked(true);
        }
      })
      .catch(() => {
        if (alive) {
          setPhotocraftExe(null);
          setPhotocraftChecked(true);
        }
      });
    return () => {
      alive = false;
    };
  }, []);

  // Ana ekran küçük önizlemesi: backend PNG çevirimi (dds/tga dahil), olmazsa mevcut yükleyici.
  useEffect(() => {
    if (!path) {
      setThumbUrl(null);
      setThumbError(null);
      return undefined;
    }
    if (!inTauri) return undefined;
    let alive = true;
    setThumbError(null);
    void (async () => {
      try {
        const url = await previewDataUrl(path);
        if (alive) setThumbUrl(url);
      } catch (e) {
        if (alive) {
          setThumbUrl(null);
          setThumbError(e instanceof Error ? e.message : String(e));
        }
      }
    })();
    return () => {
      alive = false;
    };
  }, [path]);

  // Son açılanlar: her yeni yol listenin başına (tekilleştirilmiş, en fazla 8).
  useEffect(() => {
    if (!path) return;
    setLaunchStatus(null);
    setRecentImages((prev) => {
      const next = [path, ...prev.filter((p) => p !== path)].slice(0, 8);
      try {
        localStorage.setItem(PHOTO_RECENT_KEY, JSON.stringify(next));
      } catch {
        /* yoksay */
      }
      return next;
    });
  }, [path]);

  // Ana görselin dış değişim takibi: pencere odağı + görünürlük + 2.5 sn
  // aralık kontrolü, panelde açık ana yol için (yalnız o yol). Backend'de
  // stat/mtime komutu yoktur; sinyal mevcut convert/read komutlarıyla alınan
  // içerik parmak izidir (previewDataUrl). Değişimde hızlı tuval temizse
  // önizleme + tuval kendiliğinden yeniden yüklenir (DDS yükleme bildirimi
  // de tazelenir); kirliyken tuvale dokunulmaz, mini-bar kullanıcıya sorar
  // (Yeniden yükle/Kaldır). Kendi kaydımız (aynı ana yola) değişim sayılmaz.
  useEffect(() => {
    if (!path || !inTauri) {
      externalFingerprintRef.current = null;
      selfSavePathRef.current = null;
      setExternalChangedPath(null);
      return undefined;
    }
    // Yeni ana yolda ilk kontrol parmak izini kurar; eski dosyanın izi taşınmaz.
    externalFingerprintRef.current = null;
    selfSavePathRef.current = null;
    setExternalChangedPath(null);
    let alive = true;
    let busy = false;
    const check = async () => {
      if (busy || !alive) return;
      busy = true;
      try {
        const data = await previewDataUrl(path);
        if (!alive) return;
        const prev = externalFingerprintRef.current;
        if (prev === null) {
          externalFingerprintRef.current = data;
          return;
        }
        if (data === prev) return;
        externalFingerprintRef.current = data;
        const fileName = splitPath(path).name;
        // Kendi kaydımız: parmak izi zaten güncel; tuvali/katmanları silme,
        // yalnız önizlemeyi tazele ve eski bir mini-bar'ı düşür.
        if (selfSavePathRef.current && samePath(selfSavePathRef.current, path)) {
          selfSavePathRef.current = null;
          setThumbUrl(data);
          setExternalChangedPath(null);
          return;
        }
        // Önizleme diskteki gerçeği gösterir (Photocraft ana ekranı).
        setThumbUrl(data);
        if (isPhotoDirty()) {
          // Kirli tuval sessizce ezilmez: mini-bar kullanıcıya sorar.
          setExternalChangedPath(path);
          store.pushConsole(
            `Dosya dışarıdan değişti: ${fileName} — hızlı düzeltmedeki değişikliklerin korunuyor.`,
          );
          return;
        }
        setExternalChangedPath(null);
        if (extOf(path) === "dds") {
          // Aynı açılışta kapatılmış yükleme bildirimi yeni içerik için tazelenir.
          if (ddsNoticeDismissedRef.current === `load:${path}`) {
            ddsNoticeDismissedRef.current = null;
          }
          showDdsNotice("load", `load:${path}`);
        }
        setEditorReloadNonce((n) => n + 1);
        const msg = `Dışarıda kaydedilen değişiklik önizlemeye yansıdı: ${fileName}`;
        setLaunchStatus(msg);
        store.pushConsole(msg);
      } catch {
        /* dosya o ara kilitli/yarım yazılıyor olabilir; sonraki turda tekrar denenir */
      } finally {
        busy = false;
      }
    };
    void check();
    const id = window.setInterval(() => void check(), 2500);
    const onVisible = () => {
      if (document.visibilityState === "visible") void check();
    };
    const onFocus = () => void check();
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", onFocus);
    return () => {
      alive = false;
      window.clearInterval(id);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", onFocus);
    };
    // isPhotoDirty/showDdsNotice ref-tabanlı çalışır; store bilerek dışarıda:
    // takip yalnız izlenen ana yola bağlıdır.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path]);

  /** Sekme değişimi. Gizliyken yüklenen tuval ilk görünür oluşta doğru boyutta yeniden yüklenir. */
  const switchMode = (m: "photocraft" | "quick") => {
    if (
      m === "quick" &&
      panelModeRef.current !== "quick" &&
      loadedHiddenRef.current &&
      canvasRef.current &&
      historyRef.current.index <= 0
    ) {
      loadedHiddenRef.current = false;
      setEditorReloadNonce((n) => n + 1);
    }
    panelModeRef.current = m;
    setPanelMode(m);
  };

  const setTool = (t: Tool) => {
    if (t !== "eyedropper") prevToolRef.current = t;
    if (t !== "crop") {
      cropDragRef.current = null;
      setCropBox(null);
    }
    toolRef.current = t;
    setToolState(t);
  };

  /** Aracı canvas'a uygula (araç değişimi + geçmiş geri yüklemede ortak). */
  const applyToolToCanvas = (cnv: Canvas, t: Tool) => {
    try {
      const drawing = t === "brush" || t === "eraser";
      cnv.isDrawingMode = drawing;
      cnv.selection = t === "select";
      if (drawing && brushRef.current) {
        brushRef.current.width = brushSizeRef.current;
        brushRef.current.color = brushColorRef.current;
      }
      if (t === "eraser" && eraserBrushRef.current) {
        eraserBrushRef.current.width = brushSizeRef.current;
        cnv.freeDrawingBrush = eraserBrushRef.current;
      } else if (brushRef.current) {
        cnv.freeDrawingBrush = brushRef.current;
      }
      const sel = t === "select";
      cnv.forEachObject((o) => {
        o.selectable = sel;
        o.evented = sel;
      });
      cnv.requestRenderAll();
    } catch {
      /* yoksay */
    }
  };

  /** Damla: tuval pikseli (alt canvas backing store) -> fırça/dolgu/metin rengi. */
  const pickColorAtPoint = (cnv: Canvas, p: { x: number; y: number }) => {
    try {
      const lower = cnv.lowerCanvasEl as HTMLCanvasElement | undefined;
      const ctx = lower?.getContext("2d");
      if (!lower || !ctx) return;
      const ratio = lower.width / Math.max(1, cnv.getWidth());
      const x = Math.min(lower.width - 1, Math.max(0, Math.round(p.x * ratio)));
      const y = Math.min(lower.height - 1, Math.max(0, Math.round(p.y * ratio)));
      const d = ctx.getImageData(x, y, 1, 1).data;
      if (d[3] < 8) {
        store.pushConsole("Damla: o piksel şeffaf — renk alınamadı.");
        return;
      }
      const hex =
        "#" +
        [d[0], d[1], d[2]]
          .map((v) => v.toString(16).padStart(2, "0"))
          .join("");
      setBrushColor(hex);
      setShapeFill(hex);
      setTextColor(hex);
      store.pushConsole(`Renk alındı: ${hex}`);
      const back = prevToolRef.current === "eyedropper" ? "brush" : prevToolRef.current;
      setTool(back);
    } catch (err) {
      store.pushConsole(`Renk alınamadı: ${String(err)}`);
    }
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
      return JSON.stringify(cnv.toObject(["name", "icon", "filters", "globalCompositeOperation"]));
    } catch {
      return null;
    }
  };

  // ---------------------------------------------------------- kaydedilmemiş iş koruması
  // Kalıcı bir "dirty" bayrağı yok; açılışta ve her başarılı kayıtta tuvalin
  // parmak izi saklanır, kirli = canlı parmak izi kayıtlı izden farklı.
  // Parmak izi captureSnapshot'ı (geçmiş anlık görüntüsüyle aynı JSON) kullanır;
  // tuval boyutu + arka plan da eklenir ki kırpma/döndürme/arka plan değişimi de yakalansın.
  // Canlı ölçüm, 300ms gecikmeli geçmiş anlık görüntüsünden önce yapılan işi de görür.
  const savedFingerprintRef = useRef<string | null>(null);
  // Aynı çıkış denemesinde onay tekrarı koruması: koruyucu `photo-exit`
  // için "evet" aldıysa parmak izi + zaman saklanır; aynı denemenin senkron
  // ikinci danışması (örn. TitleBar'ın consult+setWorkMode ikilisi) yeniden
  // sormadan izin verir ve kaydı tüketir. Pencere kapatma bu kaydı ne okur
  // ne yazar — orada her deneme taze sorulur.
  const exitApprovalRef = useRef<{ fingerprint: string; at: number } | null>(null);

  const canvasFingerprint = (): string | null => {
    const cnv = canvasRef.current;
    if (!cnv) return null;
    const snap = captureSnapshot();
    if (!snap) return null;
    try {
      return JSON.stringify([
        cnv.getWidth(),
        cnv.getHeight(),
        String(cnv.backgroundColor ?? ""),
        snap,
      ]);
    } catch {
      return null;
    }
  };

  const isPhotoDirty = (): boolean => {
    const cur = canvasFingerprint();
    // Tuval yoksa ya da parmak izi alınamıyorsa kaybedilecek iş de yok sayılır.
    if (!cur || !savedFingerprintRef.current) return false;
    return cur !== savedFingerprintRef.current;
  };

  // Onaylar dialog eklentisinin ask() işleviyle sorulur — uygulama kabuğunda
  // hazır desen budur (bkz. App.tsx); window.confirm bu kabukta görünmeden
  // false dönebiliyor. Temizse hiç sorulmaz (soru yorgunluğu olmasın),
  // direkt true döner. Sorulamayan onay "hayır" sayılır ve konsola yazılır.
  const confirmDiscard = async (openAnother: boolean): Promise<boolean> => {
    if (!isPhotoDirty()) return true;
    const msg = openAnother
      ? "Kaydedilmemiş değişikliklerin var.\nBaşka bir görsel açarsan bu değişiklikler silinecek. Yine de devam etmek istiyor musun?"
      : "Kaydedilmemiş değişikliklerin var.\nTezgâhtan çıkarsan bu değişiklikler silinecek. Yine de çıkmak istiyor musun?";
    try {
      return await ask(msg, { title: "UW Studio", kind: "warning" });
    } catch (e) {
      store.pushConsole(`Onay sorulamadı: ${String(e)}`);
      return false;
    }
  };

  const returnToCode = () => {
    // Onay tek kaynaktan sorulur: setWorkMode("code") photo-exit
    // koruyucularını danışır (aşağıdaki kayıtlı koruyucu kirliyken
    // confirmDiscard'ı gösterir). Burada ayrıca sormak çift onay olurdu.
    void store.setWorkMode("code");
  };

  const openAnotherPhoto = async (p: string) => {
    if (p === path) return; // aynı dosya: yeniden yükleme yok, iş kaybı yok
    if (!(await confirmDiscard(true))) return;
    setPath(p);
    store.openPhoto(p);
  };

  // Çıkış koruması merkezî koruyucu kaydında: tezgâhtan koda dönüşte
  // (photo-exit) ve pencere kapatmada (window-close) kirliyken tek onay
  // sorulur; diğer sebeplerde (tab-close/panel-open) tezgâh silinmez,
  // sessizce izin verilir. Panel kapanırken kayıt kaldırılır; yoksa kapalı
  // panel yanlışlıkla soru sormaya devam ederdi.
  useEffect(() => {
    const guard: ExitGuard = async (reason) => {
      if (reason !== "photo-exit" && reason !== "window-close") return true;
      if (reason === "window-close") return confirmDiscard(false);
      const cur = canvasFingerprint();
      if (!cur) return confirmDiscard(false);
      const approved = exitApprovalRef.current;
      if (
        approved &&
        approved.fingerprint === cur &&
        Date.now() - approved.at <= 5000
      ) {
        exitApprovalRef.current = null; // tek kullanımlık: aynı çıkışın ikinci danışması
        return true;
      }
      const ok = await confirmDiscard(false);
      exitApprovalRef.current = ok ? { fingerprint: cur, at: Date.now() } : null;
      return ok;
    };
    return store.registerGuard(guard);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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
      applyToolToCanvas(cnv, toolRef.current);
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
    brushSizeRef.current = brushSize;
    brushColorRef.current = brushColor;
    applyToolToCanvas(cnv, tool);
    // eslint-disable-next-line react-hooks/exhaustive-deps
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
      const eraserBrush = new EraserBrush(cnv);
      eraserBrush.width = 5;
      eraserBrush.color = "#000000";
      eraserBrushRef.current = eraserBrush;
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

      // Şekil sürükle-oluştur + metin tıklama + crop/damla
      cnv.on("mouse:down", (opt: unknown) => {
        if (restoringRef.current) return;
        const c = canvasRef.current;
        if (!c) return;
        const e = (opt as { e?: MouseEvent }).e;
        if (!e) return;
        const t = toolRef.current;
        if (t !== "rect" && t !== "ellipse" && t !== "text" && t !== "crop" && t !== "eyedropper") return;
        let p: { x: number; y: number };
        try {
          p = c.getPointer(e);
        } catch {
          return;
        }
        if (t === "eyedropper") {
          pickColorAtPoint(c, p);
          return;
        }
        if (t === "crop") {
          cropDragRef.current = { startX: p.x, startY: p.y };
          setCropBox({ left: p.x, top: p.y, width: 0, height: 0 });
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
                fill: shapeFillRef.current,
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
                fill: shapeFillRef.current,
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
              fontSize: textSizeRef.current,
              fill: textColorRef.current,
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
        const cropDrag = cropDragRef.current;
        if (cropDrag && cnv) {
          const ce = (opt as { e?: MouseEvent }).e;
          if (ce) {
            try {
              const cp = cnv.getPointer(ce);
              setCropBox({
                left: Math.min(cropDrag.startX, cp.x),
                top: Math.min(cropDrag.startY, cp.y),
                width: Math.abs(cp.x - cropDrag.startX),
                height: Math.abs(cp.y - cropDrag.startY),
              });
            } catch {
              /* yoksay */
            }
          }
          return;
        }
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
        if (cropDragRef.current) {
          cropDragRef.current = null;
          setCropBox((prev) => (prev && prev.width >= 4 && prev.height >= 4 ? prev : null));
          return;
        }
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
      eraserBrushRef.current = null;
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
        // Photocraft sekmesindeyken tuval gizliyse boyutlar 0 gelir; ilk
        // "Hızlı düzeltme"ye geçişte switchMode bunu yeniden yükler.
        loadedHiddenRef.current = !containerRef.current || containerRef.current.clientWidth < 10;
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
          scaleY: dispH / natH,
          selectable: toolRef.current === "select",
          evented: toolRef.current === "select",
        });
        setCropBox(null);
        cropDragRef.current = null;
        c.add(img);
        try {
          if (toolRef.current === "select") c.setActiveObject(img);
        } catch {
          /* yoksay */
        }
        c.requestRenderAll();
        resetHistory();
        // Açılış hâli "kaydedildi" sayılır; sonrasındaki her fark kirli demektir.
        savedFingerprintRef.current = canvasFingerprint();
        if (extOf(path) === "dds") showDdsNotice("load", `load:${path}`);
        else setDdsNotice(null);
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
  }, [path, editorReloadNonce]);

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
      // Gizli tuval Photocraft sekmesindeyken kısayollarla değişmesin.
      if (panelModeRef.current !== "quick") return;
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
        await openAnotherPhoto(picked);
      }
    } catch (e) {
      store.pushConsole(`Dosya seçilemedi: ${String(e)}`);
    }
  };

  /** Açılış öncesi içerik parmak izi (mümkünse); takip ilk kontrolde de kurar. */
  const captureFingerprint = async (p: string): Promise<string | null> => {
    try {
      const data = await previewDataUrl(p);
      externalFingerprintRef.current = data;
      return data;
    } catch {
      externalFingerprintRef.current = null;
      return null;
    }
  };

  /** Mini-bar "Yeniden yükle": kirli tuval yalnız açık onayla silinir (metin editörü semantiği). */
  const reloadExternalPhoto = async () => {
    const target = externalChangedPath ?? pathRef.current;
    if (!target || !pathRef.current || !samePath(target, pathRef.current)) return;
    if (isPhotoDirty()) {
      let ok = false;
      try {
        ok = await ask(
          `“${splitPath(target).name}” dosyasında kaydedilmemiş değişiklikler var.\nDiskteki yeni içerik yüklenirse bu değişiklikler silinecek. Yine de yeniden yüklemek istiyor musun?`,
          { title: "UW Studio", kind: "warning" },
        );
      } catch (e) {
        store.pushConsole(`Yeniden yükleme onayı sorulamadı: ${String(e)}`);
        return;
      }
      if (!ok) return;
    }
    setExternalChangedPath(null);
    if (extOf(target) === "dds") {
      if (ddsNoticeDismissedRef.current === `load:${target}`) {
        ddsNoticeDismissedRef.current = null;
      }
      showDdsNotice("load", `load:${target}`);
    }
    setEditorReloadNonce((n) => n + 1);
    const msg = `Dışarıdan değişen dosya yeniden yüklendi: ${splitPath(target).name}`;
    setLaunchStatus(msg);
    store.pushConsole(msg);
  };

  /** Mini-bar "Kaldır": diskteki son içerik yeni başlangıç; tuval olduğu gibi kalır. */
  const dismissExternalPhoto = () => {
    setExternalChangedPath(null);
  };

  /**
   * Photocraft'ı AYRI penceresinde aç (birincil yol). HWND gömme sahibinde
   * çalışmadı (ayrı pencere açılıyordu); bu akış güvenilirdir: exe tespit
   * edilir (yoksa yönetilen kopya indirilir), launchExe ile açılır, dosya
   * takibe alınır ve dışarıda kaydedilen değişiklik önizlemeye yansır.
   * Ön plana getirme komutu yok (backend yalnız başlatır); sahte buton konmaz.
   */
  const openInPhotocraft = async () => {
    if (!inTauri) {
      store.pushConsole("Tarayıcı modunda Photocraft açılamaz — masaüstü uygulamasında deneyin.");
      setLaunchStatus("Tarayıcı modunda Photocraft açılamaz — masaüstü uygulamasında deneyin.");
      return;
    }
    setLaunchBusy(true);
    try {
      let exe = photocraftExe;
      if (!exe) {
        exe = await api.photocraftEnsure();
        setPhotocraftExe(exe);
        setPhotocraftChecked(true);
      }
      if (path) await captureFingerprint(path);
      await api.launchExe(exe, path ? [path] : []);
      if (path) {
        const fileName = splitPath(path).name;
        setLaunchStatus(
          `Photocraft ayrı penceresinde açıldı: ${fileName} — kaydedince önizleme burada kendiliğinden yenilenir`,
        );
        store.pushConsole(`Photocraft'ta açılıyor: ${fileName}`);
      } else {
        setLaunchStatus("Photocraft ayrı penceresinde açıldı.");
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      store.pushConsole(`Photocraft açılamadı: ${msg}`);
      setLaunchStatus(`Photocraft açılamadı: ${msg}`);
    } finally {
      setLaunchBusy(false);
    }
  };

  /** Hızlı editör üst barındaki dış-aç düğmesi: Photocraft varsa onu, yoksa varsayılan editörü açar; ikisinde de dosyayı izler. */
  const openExternal = async () => {
    if (!path) return;
    if (!inTauri) {
      store.pushConsole("Tarayıcı modunda dosya açılamaz — masaüstü uygulamasında deneyin.");
      return;
    }
    if (photocraftExe) {
      await openInPhotocraft();
      return;
    }
    const fileName = splitPath(path).name;
    setLaunchBusy(true);
    try {
      await captureFingerprint(path);
      await opener.open(path);
      setLaunchStatus(
        `Varsayılan editörde açıldı: ${fileName} — kaydedince önizleme burada kendiliğinden yenilenir`,
      );
    } catch (e) {
      store.pushConsole(`Dış editör açılamadı: ${String(e)}`);
      setLaunchStatus(`Açılamadı: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setLaunchBusy(false);
    }
  };

  // HWND gömme kaldırıldı: backend komutu SetParent sonucunu doğrulamadan
  // pid döndürüyordu (sahibinde ayrı pencere açılıyordu). Birincil yol üstteki
  // ayrı-pencere akışıdır; backend'deki embed komutları bu panelden çağrılmaz.

  const externalLabel = photocraftExe ? "Photocraft'ta aç" : "Dış editörde aç";

  // ---------------------------------------------------------- kırp / döndür / çevir

  const cropToSelection = () => {
    const cnv = canvasRef.current;
    if (!cnv || !cropBox || cropBox.width < 4 || cropBox.height < 4) return;
    try {
      const box = {
        left: Math.max(0, Math.round(cropBox.left)),
        top: Math.max(0, Math.round(cropBox.top)),
        width: Math.max(1, Math.round(cropBox.width)),
        height: Math.max(1, Math.round(cropBox.height)),
      };
      const oldW = cnv.getWidth();
      const oldH = cnv.getHeight();
      cnv.discardActiveObject();
      // Nesneleri kaydır + tuvali küçült: canvas sınırları dışa aktarımı da kırpar
      // (clipPath kullanmıyoruz; geçmiş geri yüklemesinde bayat clip kalmaz).
      cnv.forEachObject((o) => {
        o.set({ left: (o.left ?? 0) - box.left, top: (o.top ?? 0) - box.top });
        o.setCoords();
      });
      cnv.setDimensions({ width: box.width, height: box.height });
      const nat = naturalRef.current;
      if (nat && oldW > 0 && oldH > 0) {
        naturalRef.current = {
          w: Math.max(1, Math.round((nat.w * box.width) / oldW)),
          h: Math.max(1, Math.round((nat.h * box.height) / oldH)),
        };
      }
      cnv.requestRenderAll();
      store.pushConsole(`Kırpıldı: ${box.width}×${box.height}`);
    } catch (e) {
      store.pushConsole(`Kırpma uygulanamadı: ${String(e)}`);
    }
    setCropBox(null);
    cropDragRef.current = null;
    setTool("select");
    refreshLayers(cnv);
    syncPropsFromObject(null);
    scheduleSnapshot();
  };

  const rotateActiveBy = (delta: number) => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      o.set("angle", (((o.angle ?? 0) + delta) % 360 + 360) % 360);
      o.setCoords();
      cnv.requestRenderAll();
    } catch (e) {
      store.pushConsole(`Döndürme uygulanamadı: ${String(e)}`);
    }
    syncPropsFromObject(o);
    scheduleSnapshot();
  };

  const flipActive = (axis: "x" | "y") => {
    const cnv = canvasRef.current;
    const o = activeObj ?? cnv?.getActiveObject();
    if (!cnv || !o) return;
    try {
      if (axis === "x") o.set("flipX", !o.flipX);
      else o.set("flipY", !o.flipY);
      o.setCoords();
      cnv.requestRenderAll();
    } catch (e) {
      store.pushConsole(`Çevirme uygulanamadı: ${String(e)}`);
    }
    scheduleSnapshot();
  };

  /** Tuvalin tamamını 90° saat yönünde döndür (nesneler + boyutlar birlikte). */
  const rotateCanvas90 = () => {
    const cnv = canvasRef.current;
    if (!cnv) return;
    try {
      const oldW = cnv.getWidth();
      const oldH = cnv.getHeight();
      if (oldW <= 0 || oldH <= 0) return;
      cnv.discardActiveObject();
      type BBox = { left: number; top: number; width: number; height: number };
      const bbox = (o: FabricObject): BBox =>
        (o as unknown as { getBoundingRect: () => BBox }).getBoundingRect();
      cnv.forEachObject((o) => {
        const b = bbox(o);
        const cx = b.left + b.width / 2;
        const cy = b.top + b.height / 2;
        o.set("angle", (((o.angle ?? 0) + 90) % 360 + 360) % 360);
        o.setCoords();
        const nb = bbox(o);
        const ncx = nb.left + nb.width / 2;
        const ncy = nb.top + nb.height / 2;
        // 90° CW: merkez (cx,cy) -> (oldH - cy, cx)
        o.set({
          left: (o.left ?? 0) + (oldH - cy - ncx),
          top: (o.top ?? 0) + (cx - ncy),
        });
        o.setCoords();
      });
      cnv.setDimensions({ width: oldH, height: oldW });
      const nat = naturalRef.current;
      if (nat) naturalRef.current = { w: nat.h, h: nat.w };
      cnv.requestRenderAll();
      store.pushConsole("Tuval 90° döndürüldü.");
    } catch (e) {
      store.pushConsole(`Tuval döndürülemedi: ${String(e)}`);
    }
    syncPropsFromObject(null);
    refreshLayers(cnv);
    scheduleSnapshot();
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
      if (extOf(picked) === "dds") showDdsNotice("load", `load:${picked}`);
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
    let mainPathWritten = false;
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
      // K3: DDS yazımından ÖNCE de uyar (aynı satır, kind=save, engelleyici değil);
      // aşağıdaki kayıt-sonrası bildirimi onay olarak kalır. chosen bilindiği için
      // anahtar kayıt sonrasıyla aynıdır; kapatma semantiği değişmez.
      if (format === "dds") showDdsNotice("save", `save:${chosen}`);
      // Aynı ana yola kayıt: poll bunu dış değişim sanıp tuvali (katmanlarıyla)
      // düz dosyadan yeniden yüklemesin — parmak izi kayıt sonrası tazelenir.
      const watchedPath = pathRef.current;
      const isMainPath = !!watchedPath && samePath(chosen, watchedPath);
      if (isMainPath) selfSavePathRef.current = chosen;
      await api.writeImageFile(chosen, dataUrl, format);
      mainPathWritten = true;
      // Kayıt yazıldı: o anki tuval temiz sayılır, soru sorulmadan çıkılabilir.
      savedFingerprintRef.current = canvasFingerprint();
      if (isMainPath) {
        const fresh = await captureFingerprint(chosen);
        if (fresh !== null) {
          setThumbUrl(fresh);
          selfSavePathRef.current = null;
        }
        // Taze okuma olmasa bile ref kalır; sonraki poll kendini yutup izi günceller.
        setExternalChangedPath(null);
      }
      if (format === "dds") showDdsNotice("save", `save:${chosen}`);
      else setDdsNotice((prev) => (prev?.kind === "save" ? null : prev));
      store.pushConsole(`Kaydedildi: ${chosen}`);
    } catch (e) {
      // Yazım olmadıysa baskılama da kalmasın; yazıldıysa poll'un yutması sürsün.
      if (!mainPathWritten) selfSavePathRef.current = null;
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
        "globalCompositeOperation",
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

  const tabBtnStyle = (active: boolean): React.CSSProperties => ({
    display: "inline-flex",
    alignItems: "center",
    gap: 6,
    padding: "6px 12px",
    fontSize: "var(--fs-md)",
    fontWeight: active ? 600 : 500,
    color: active ? "var(--text-strong)" : "var(--muted)",
    background: active ? "var(--selection)" : "transparent",
    border: "1px solid transparent",
    borderRadius: 4,
    cursor: "pointer",
    whiteSpace: "nowrap",
  });

  const panelTabs = (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 6,
        flexWrap: "wrap",
        padding: "6px 12px",
        borderBottom: "1px solid var(--border)",
        background: "var(--chrome)",
        flexShrink: 0,
      }}
    >
      <button
        type="button"
        className="uw-photo-tool"
        style={tabBtnStyle(panelMode === "photocraft")}
        title="Asıl fotoğraf editörün — Photocraft tam sürümüyle kendi penceresinde açılır"
        onClick={() => switchMode("photocraft")}
      >
        <Camera size={14} />
        Photocraft
        <span
          className="mono"
          style={{
            fontSize: "var(--fs-xs)",
            color: photocraftExe ? "var(--muted)" : "var(--warning)",
            background: "var(--btn-secondary)",
            border: "1px solid var(--border-strong)",
            borderRadius: 2,
            padding: "1px 6px",
          }}
        >
          {photocraftExe ? "kurulu" : photocraftChecked ? "bulunamadı" : "aranıyor…"}
        </span>
      </button>
      <button
        type="button"
        className="uw-photo-tool"
        style={tabBtnStyle(panelMode === "quick")}
        title="Yerleşik mini editör — hızlı düzeltmeler için"
        onClick={() => switchMode("quick")}
      >
        <Zap size={14} />
        Hızlı düzeltme (yerleşik)
      </button>
      <span style={{ marginLeft: "auto" }} />
      {/* Photocraft sekmesinde dosya seçimi ana ekranda; üst bar sade kalır. */}
      {panelMode === "quick" && (
        <>
          {path && (
            <span
              className="mono"
              title={path}
              style={{
                fontSize: "var(--fs-sm)",
                color: "var(--faint)",
                minWidth: 0,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
                maxWidth: 320,
              }}
            >
              {splitPath(path).name}
            </span>
          )}
          <button
            type="button"
            className="uw-photo-btn-secondary"
            style={btnSecondary}
            title="Başka görsel seç"
            onClick={() => void pick()}
          >
            <FolderOpen size={14} />
            Dosya seç
          </button>
        </>
      )}
      <button
        type="button"
        className="uw-photo-btn-secondary"
        style={btnSecondary}
        title="Kod çalışma alanına dön (Esc)"
        onClick={() => returnToCode()}
      >
        <Code size={14} />
        Koda dön
      </button>
    </div>
  );

  const recentList = recentImages.length > 0 && (
    <div
      style={{
        marginTop: 22,
        width: "100%",
        maxWidth: 640,
        background: "var(--surface)",
        border: "1px solid var(--border)",
        borderRadius: 2,
        padding: "12px 12px 8px",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 6,
          fontSize: "var(--fs-sm)",
          fontWeight: 600,
          textTransform: "uppercase",
          letterSpacing: "0.06em",
          color: "var(--faint)",
          padding: "0 2px 8px",
        }}
      >
        <HistoryIcon size={13} />
        Son açılan görseller
      </div>
      {recentImages.map((p) => {
        const active = p === path;
        const sp = splitPath(p);
        return (
          <button
            key={p}
            type="button"
            className="uw-photo-layer"
            title={p}
            onClick={() => void openAnotherPhoto(p)}
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              width: "100%",
              textAlign: "left",
              padding: "6px 8px",
              border: "none",
              borderRadius: 4,
              cursor: "pointer",
              background: active ? "var(--list-selected)" : "transparent",
              color: active ? "var(--text)" : "var(--muted)",
              fontSize: "var(--fs-md)",
            }}
          >
            <ImageIcon size={14} style={{ flexShrink: 0 }} />
            <span style={{ flexShrink: 0, fontWeight: active ? 600 : 400 }}>{sp.name}</span>
            <span
              className="mono"
              style={{
                minWidth: 0,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
                fontSize: "var(--fs-sm)",
                color: "var(--faint)",
              }}
            >
              {sp.dir}
            </span>
            {active && <Check size={13} style={{ marginLeft: "auto", flexShrink: 0 }} />}
          </button>
        );
      })}
    </div>
  );

  const photocraftStatusLine = !inTauri ? (
    <span>Tarayıcı modunda Photocraft tespiti yapılamaz — masaüstü uygulamasında deneyin.</span>
  ) : !photocraftChecked ? (
    <span>Photocraft aranıyor…</span>
  ) : photocraftExe ? (
    <span>
      <strong style={{ color: "var(--text-strong)" }}>Photocraft bulundu.</strong>{" "}
      <span className="mono" style={{ fontSize: "var(--fs-sm)", overflowWrap: "anywhere" }}>
        {photocraftExe}
      </span>
    </span>
  ) : (
    <span>
      <strong style={{ color: "var(--warning)" }}>Photocraft kurulu değil.</strong> Aşağıdaki
      düğme, GitHub'daki en son sürümü (yaklaşık 202 MB) otomatik indirir, ayrı penceresinde
      açar; sonraki açılışlarda güncel sürüm denetlenir ve gerekirse yenilenir. İstersen kendi
      kurulumunun yolunu{" "}
      <span className="mono" style={{ fontSize: "var(--fs-sm)" }}>PHOTOCRAFT_EXE</span> ortam değişkeniyle de
      tanımlayabilirsin.
    </span>
  );

  const photocraftHome = (
    <div
      style={{
        flex: 1,
        minHeight: 0,
        overflowY: "auto",
        background: "var(--bg)",
        padding: "26px 28px 36px",
      }}
    >
      <div
        style={{
          width: "100%",
          maxWidth: 1180,
          margin: "0 auto",
          display: "flex",
          flexDirection: "column",
          gap: 20,
        }}
      >
        <div style={{ display: "flex", gap: 16, alignItems: "flex-start" }}>
          <div
            className="uw-card"
            style={{ width: 40, height: 40, borderRadius: 2, display: "grid", placeItems: "center", flexShrink: 0 }}
          >
            <Camera size={24} style={{ color: "var(--muted)" }} />
          </div>
          <div style={{ minWidth: 0 }}>
            <div className="uw-heading" style={{ fontSize: 22 }}>
              Photocraft — asıl fotoğraf editörün
            </div>
            <div style={{ marginTop: 4, fontSize: "var(--fs-md)", lineHeight: 1.6, color: "var(--muted)", maxWidth: 720 }}>
              Tam sürümüyle kendi penceresinde açılır; açtığın görsel doğrudan Photocraft'a gider.
              Orada kaydedince bu ekrandaki önizleme kendiliğinden yenilenir.
            </div>
          </div>
        </div>

        {path ? (
          <div style={{ display: "flex", gap: 20, flexWrap: "wrap", alignItems: "flex-start", width: "100%" }}>
            <div
              className="uw-card"
              style={{
                flex: "1 1 440px",
                minHeight: 380,
                display: "grid",
                placeItems: "center",
                padding: 24,
                borderRadius: "var(--radius-panel)",
              }}
            >
              {thumbUrl ? (
                <img
                  src={thumbUrl}
                  alt={splitPath(path).name}
                  style={{
                    maxWidth: "100%",
                    maxHeight: 480,
                    objectFit: "contain",
                    borderRadius: 2,
                    border: "1px solid var(--border-strong)",
                    backgroundColor: "var(--surface)",
                  }}
                />
              ) : thumbError ? (
                <div style={{ display: "flex", alignItems: "center", gap: 8, fontSize: "var(--fs-md)", color: "var(--warning)" }}>
                  <AlertTriangle size={16} style={{ flexShrink: 0 }} />
                  <span style={{ overflowWrap: "anywhere" }}>Önizleme yüklenemedi: {thumbError}</span>
                </div>
              ) : (
                <div style={{ fontSize: "var(--fs-md)", color: "var(--faint)" }}>Önizleme yükleniyor…</div>
              )}
            </div>

            <div style={{ flex: "1 1 320px", maxWidth: 400, minWidth: 0, display: "flex", flexDirection: "column", gap: 12 }}>
              <div className="uw-card" style={{ padding: 16 }}>
                <div
                  style={{
                    fontSize: "var(--fs-lg)",
                    fontWeight: 600,
                    color: "var(--text-strong)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                  title={path}
                >
                  {splitPath(path).name}
                </div>
                <div
                  className="mono"
                  title={path}
                  style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 3, overflowWrap: "anywhere" }}
                >
                  {splitPath(path).dir}
                </div>
                {photocraftExe ? (
                  <button
                    type="button"
                    className="uw-photo-btn-primary"
                    style={{
                      ...btnPrimary,
                      width: "100%",
                      justifyContent: "center",
                      height: 40,
                      padding: 0,
                      fontSize: "var(--fs-lg)",
                      marginTop: 14,
                      opacity: launchBusy ? 0.6 : 1,
                    }}
                    disabled={launchBusy}
                    title="Photocraft ayrı penceresinde açılır; kaydedince önizleme burada yenilenir"
                    onClick={() => void openInPhotocraft()}
                  >
                    <ExternalLink size={16} />
                    {launchBusy ? "Photocraft açılıyor…" : "Photocraft'ta aç"}
                  </button>
                ) : (
                  <button
                    type="button"
                    className="uw-photo-btn-primary"
                    style={{
                      ...btnPrimary,
                      width: "100%",
                      justifyContent: "center",
                      height: 40,
                      padding: 0,
                      fontSize: "var(--fs-lg)",
                      marginTop: 14,
                      opacity: launchBusy ? 0.6 : 1,
                    }}
                    disabled={launchBusy || !inTauri}
                    title="GitHub'dan en son sürüm indirilir ve ayrı penceresinde açılır"
                    onClick={() => void openInPhotocraft()}
                  >
                    <ExternalLink size={16} />
                    {launchBusy ? "İndiriliyor / açılıyor…" : "Photocraft'ı indir ve aç"}
                  </button>
                )}
              </div>

              {launchStatus && (
                <div
                  className="uw-card"
                  style={{
                    display: "flex",
                    alignItems: "flex-start",
                    gap: 7,
                    fontSize: "var(--fs-md)",
                    lineHeight: 1.5,
                    color: "var(--text)",
                    padding: "10px 14px",
                  }}
                  role="status"
                >
                  <Check size={14} style={{ color: "var(--accent)", flexShrink: 0, marginTop: 2 }} />
                  <span style={{ overflowWrap: "anywhere" }}>{launchStatus}</span>
                </div>
              )}

              <div style={{ display: "flex", gap: 8 }}>
                <button
                  type="button"
                  className="uw-photo-btn-secondary"
                  style={{ ...btnSecondary, flex: 1, justifyContent: "center", height: 32 }}
                  title="Yerleşik mini editörde aç"
                  onClick={() => switchMode("quick")}
                >
                  <Zap size={14} />
                  Hızlı düzeltmeyle aç
                </button>
                <button
                  type="button"
                  className="uw-photo-btn-secondary"
                  style={{ ...btnSecondary, flex: 1, justifyContent: "center", height: 32 }}
                  onClick={() => void pick()}
                >
                  <FolderOpen size={14} />
                  Başka dosya seç
                </button>
              </div>

              <div className="uw-card" style={{ padding: "12px 14px", fontSize: "var(--fs-md)", lineHeight: 1.65, color: "var(--muted)" }}>
                {photocraftStatusLine}
              </div>
            </div>
          </div>
        ) : (
          <div style={{ display: "flex", gap: 20, flexWrap: "wrap", alignItems: "flex-start", width: "100%" }}>
            <div
              className="uw-card"
              style={{
                flex: "1 1 440px",
                minHeight: 280,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: 12,
                padding: 28,
                textAlign: "center",
                borderRadius: "var(--radius-panel)",
              }}
            >
              <p style={{ margin: 0, fontSize: "var(--fs-md)", lineHeight: 1.6, color: "var(--muted)", maxWidth: 480 }}>
                Açmak için bir görsel seçin; Photocraft'ta ya da yerleşik hızlı editörde düzenleyin.
              </p>
              <button
                type="button"
                className="uw-photo-btn-primary"
                style={{ ...btnPrimary, height: 38, padding: "0 22px", fontSize: "var(--fs-lg)" }}
                onClick={() => void pick()}
              >
                <FolderOpen size={15} />
                Dosya seç
              </button>
              <button
                type="button"
                className="uw-photo-btn-secondary"
                style={{ ...btnSecondary, height: 32 }}
                title="Photocraft'ı görsel seçmeden aç — içinde kendi dosyanı seçersin"
                onClick={() => void openInPhotocraft()}
              >
                <Camera size={14} />
                Photocraft'ı ayrı pencerede aç
              </button>
            </div>
            <div
              className="uw-card"
              style={{ flex: "1 1 320px", maxWidth: 400, padding: 16, fontSize: "var(--fs-md)", lineHeight: 1.65, color: "var(--muted)" }}
            >
              {photocraftStatusLine}
            </div>
          </div>
        )}

        {recentList}

        <p style={{ margin: 0, maxWidth: 720, fontSize: "var(--fs-md)", lineHeight: 1.65, color: "var(--faint)" }}>
          Photocraft kendi penceresinde çalışır; güncellemeleri GitHub'dan otomatik denetlenir.
          Yerleşik mini editör hızlı düzeltmeler içindir.
        </p>
      </div>
    </div>
  );

  const quickEmpty = (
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
      <Zap size={40} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
      <div style={{ fontSize: "var(--fs-lg)", fontWeight: 600, color: "var(--text-strong)" }}>
        Hızlı düzeltme (yerleşik)
      </div>
      <p
        style={{
          margin: 0,
          maxWidth: 460,
          fontSize: "var(--fs-md)",
          lineHeight: 1.65,
          color: "var(--muted)",
        }}
      >
        JPG/PNG/DDS görseli açın; katmanlar, fırça, şekil ve metin araçlarıyla düzenleyip PNG ya da
        DDS (BC1 + mipmap) olarak kaydedin. Tam düzenleme için Photocraft sekmesi asıl
        editöründür.
      </p>
      <button
        type="button"
        className="uw-photo-btn-primary"
        style={{ ...btnPrimary, padding: "7px 16px", fontSize: "var(--fs-md)" }}
        onClick={() => void pick()}
      >
        <FolderOpen size={14} />
        Dosya seç
      </button>
    </div>
  );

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
    // Dosyasız açılış da Photocraft ana ekranından başlar; hızlı editör sekmesi dosya ister.
    return (
      <div className="uw-panel-fade-in" style={rootStyle}>
        {styleTag}
        {panelTabs}
        {panelMode === "quick" ? quickEmpty : photocraftHome}
      </div>
    );
  }

  const { name, ext } = splitPath(path);

  const tools: Array<{ id: Tool | "image"; label: string; icon: React.ReactNode; action?: () => void }> = [
    { id: "select", label: "Seç", icon: <MousePointer2 size={16} /> },
    { id: "brush", label: "Fırça", icon: <Brush size={16} /> },
    { id: "eraser", label: "Silgi (piksel)", icon: <Eraser size={16} /> },
    { id: "rect", label: "Dikdörtgen", icon: <Square size={16} /> },
    { id: "ellipse", label: "Elips", icon: <Circle size={16} /> },
    { id: "text", label: "Metin", icon: <Type size={16} /> },
    { id: "crop", label: "Kırpma alanı seç", icon: <Crop size={16} /> },
    { id: "eyedropper", label: "Damla (renk al)", icon: <Pipette size={16} /> },
    { id: "image", label: "Görsel ekle", icon: <ImagePlus size={16} />, action: () => void addImageLayer() },
  ];

  const activeKind = activeObj ? kindOf(activeObj) : null;

  const layerIcon = (kind: LayerKind) => {
    if (kind === "image") return <ImageIcon size={14} />;
    if (kind === "text") return <Type size={14} />;
    if (kind === "ellipse") return <Circle size={14} />;
    if (kind === "path") return <PenLine size={14} />;
    return <Square size={14} />;
  };

  const ddsNoticeRow = ddsNotice ? (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 8,
        padding: "6px 12px",
        borderBottom: "1px solid var(--border)",
        background: "var(--chrome)",
        flexShrink: 0,
      }}
    >
      <AlertTriangle size={14} style={{ color: "var(--warning)", flexShrink: 0 }} />
      <span role="status" style={{ fontSize: "var(--fs-md)", color: "var(--muted)", minWidth: 0 }}>
        {ddsNotice.kind === "load"
          ? "DDS alfa kanalı sınırlı okunur (DXT1)"
          : "DDS kaydı BC1: alfa 1-bit"}
      </span>
      <span style={{ marginLeft: "auto" }} />
      <button
        type="button"
        className="uw-photo-tool"
        style={{ ...iconBtn, width: 22, height: 22, color: "var(--muted)" }}
        title="Bildirimi kapat"
        aria-label="DDS bildirimini kapat"
        onClick={dismissDdsNotice}
      >
        <X size={13} />
      </button>
    </div>
  ) : null;

  const externalChangedBar =
    externalChangedPath && path && samePath(externalChangedPath, path) ? (
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 8px",
          background: "color-mix(in srgb, var(--warning) 12%, var(--surface))",
          borderBottom: "1px solid var(--border)",
          borderLeft: "3px solid var(--warning)",
          fontSize: "var(--fs-md)",
          color: "var(--text)",
          flexShrink: 0,
        }}
      >
        <AlertTriangle size={13} color="var(--warning)" style={{ flexShrink: 0 }} />
        <span
          role="status"
          style={{
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            minWidth: 0,
          }}
        >
          Bu dosya dışarıdan değişti — kaydedilmemiş hızlı düzeltme değişikliklerin korunuyor.
        </span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={{ ...btnSecondary, padding: "3px 10px", fontSize: "var(--fs-md)" }}
          title="Diskteki yeni içeriği yükle (kaydedilmemiş değişiklikler silinir)"
          onClick={reloadExternalPhoto}
        >
          Yeniden yükle
        </button>
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={{ ...btnSecondary, padding: "3px 10px", fontSize: "var(--fs-md)" }}
          title="Değişiklik bildirimini kaldır — tuval olduğu gibi kalır"
          onClick={dismissExternalPhoto}
        >
          Kaldır
        </button>
      </div>
    ) : null;

  return (
    <div className="uw-panel-fade-in" style={rootStyle}>
      {styleTag}
      {panelTabs}
      {/* DDS bildirimi sekme içeriğinin üstünde: Photocraft ana ekranında da görünür (W7-28 K2). */}
      {ddsNoticeRow}
      {/* Dış değişim mini-bar'ı: iki sekmede de görünür, engellemez; kirli tuval korunur. */}
      {externalChangedBar}
      {panelMode === "photocraft" && photocraftHome}
      {/* Yerleşik editör DOM'da kalır (canvas/history korunur); Photocraft sekmesinde gizlenir. */}
      <div style={{ display: panelMode === "quick" ? "contents" : "none" }}>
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
              fontSize: "var(--fs-md)",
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
              fontSize: "var(--fs-sm)",
              fontWeight: 600,
              textTransform: "uppercase",
              color: "var(--muted)",
              background: "var(--btn-secondary)",
              border: "1px solid var(--border-strong)",
              borderRadius: 2,
              padding: "1px 6px",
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
          onClick={() => returnToCode()}
        >
          <Code size={14} />
          Koda dön
        </button>
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={btnSecondary}
          title={photocraftExe ? `Photocraft\n${photocraftExe}` : "Photocraft bulunamadı — sistemin varsayılan editörü açılır"}
          onClick={() => void openExternal()}
        >
          <ExternalLink size={14} />
          {externalLabel}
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

      {/* Kırpma satırı */}
      {tool === "crop" && (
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
          <Crop size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
          <span style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            Tuvalde sürükleyerek kırpma alanı seçin.
          </span>
          {cropBox && cropBox.width >= 4 && cropBox.height >= 4 && (
            <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>
              {Math.round(cropBox.width)}×{Math.round(cropBox.height)}
            </span>
          )}
          <span style={{ marginLeft: "auto" }} />
          <button
            type="button"
            className="uw-photo-btn-secondary"
            style={{ ...btnSecondary, opacity: cropBox ? 1 : 0.4 }}
            disabled={!cropBox || cropBox.width < 4 || cropBox.height < 4}
            onClick={() => {
              setCropBox(null);
              cropDragRef.current = null;
            }}
          >
            <X size={14} />
            Seçimi temizle
          </button>
          <button
            type="button"
            className="uw-photo-btn-primary"
            style={{
              ...btnPrimary,
              opacity: cropBox && cropBox.width >= 4 && cropBox.height >= 4 ? 1 : 0.4,
            }}
            disabled={!cropBox || cropBox.width < 4 || cropBox.height < 4}
            onClick={cropToSelection}
          >
            <Crop size={14} />
            Seçimi kırp
          </button>
        </div>
      )}

      {/* Fırça / silgi satırı */}
      {(tool === "brush" || tool === "eraser") && (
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
          <span style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            {tool === "eraser" ? "Silgi boyutu" : "Fırça boyutu"}
          </span>
          <input
            type="range"
            min={1}
            max={40}
            value={brushSize}
            onChange={(e) => setBrushSize(Number(e.target.value))}
            style={{ accentColor: "var(--accent)", width: 160 }}
          />
          <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)", minWidth: 24 }}>
            {brushSize}px
          </span>
          {tool === "brush" && (
            <input
              type="color"
              className="uw-photo-color"
              value={brushColor}
              title="Fırça rengi"
              onChange={(e) => setBrushColor(e.target.value)}
            />
          )}
          <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
            {tool === "eraser"
              ? "Silgi, altındaki pikselleri şeffaf yapar (darbe olarak katman listesine eklenir)."
              : "Serbest çizim için tuvali sürükleyin."}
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
                  else if (t.id !== "image") setTool(t.id);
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
              flexShrink: 0,
              position: "relative",
            }}
          >
            <canvas ref={canvasElRef} />
            {tool === "crop" && cropBox && cropBox.width >= 1 && cropBox.height >= 1 && (
              <div
                aria-hidden
                style={{
                  position: "absolute",
                  left: cropBox.left,
                  top: cropBox.top,
                  width: cropBox.width,
                  height: cropBox.height,
                  border: "1.5px dashed var(--accent)",
                  background: "color-mix(in srgb, var(--accent) 14%, transparent)",
                  boxSizing: "border-box",
                  pointerEvents: "none",
                }}
              />
            )}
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
                fontSize: "var(--fs-md)",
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
                  border: "1px solid var(--border-strong)",
                  borderLeft: "3px solid var(--warning)",
                  borderRadius: 2,
                  padding: "20px 22px",
                  textAlign: "left",
                }}
              >
                <AlertTriangle size={32} strokeWidth={1.4} style={{ color: "var(--warning)" }} />
                <div
                  style={{
                    marginTop: 10,
                    fontSize: "var(--fs-lg)",
                    fontWeight: 600,
                    color: "var(--text-strong)",
                  }}
                >
                  Görsel açılamadı
                </div>
                <div
                  style={{
                    marginTop: 8,
                    fontSize: "var(--fs-md)",
                    lineHeight: 1.65,
                    color: "var(--muted)",
                  }}
                >
                  <span className="mono" style={{ fontSize: "var(--fs-sm)", overflowWrap: "anywhere" }}>
                    {path}
                  </span>
                  <div style={{ marginTop: 8 }}>{loadError}</div>
                </div>
                <div style={{ marginTop: 16, display: "flex", gap: 8, justifyContent: "center" }}>
                  <button
                    type="button"
                    className="uw-photo-btn-primary"
                    style={{ ...btnPrimary, padding: "8px 18px", fontSize: "var(--fs-md)" }}
                    onClick={() => void openExternal()}
                  >
                    <ExternalLink size={14} />
                    {externalLabel}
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
              <div style={{ fontSize: "var(--fs-md)", color: "var(--faint)", padding: "6px 8px" }}>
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
                        fontSize: "var(--fs-md)",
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
                <span style={{ fontSize: "var(--fs-sm)" }}>{b.label}</span>
              </button>
            ))}
          </div>

          <div
            style={{
              display: "flex",
              gap: 4,
              padding: "4px 8px 4px",
              borderTop: "1px solid var(--border)",
            }}
          >
            {[
              { label: "-90°", icon: <RotateCcw size={15} />, fn: () => rotateActiveBy(-90) },
              { label: "+90°", icon: <RotateCw size={15} />, fn: () => rotateActiveBy(90) },
              { label: "Yatay", icon: <FlipHorizontal2 size={15} />, fn: () => flipActive("x") },
              { label: "Dikey", icon: <FlipVertical2 size={15} />, fn: () => flipActive("y") },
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
                title={
                  b.label === "Yatay"
                    ? "Yatay çevir"
                    : b.label === "Dikey"
                      ? "Dikey çevir"
                      : `Seçili katmanı döndür (${b.label})`
                }
                disabled={!activeObj}
                onClick={b.fn}
              >
                {b.icon}
                <span style={{ fontSize: "var(--fs-sm)" }}>{b.label}</span>
              </button>
            ))}
          </div>

          <div style={sectionHead}>Özellikler</div>
          {!activeObj ? (
            <div style={{ fontSize: "var(--fs-md)", color: "var(--faint)", padding: "4px 12px" }}>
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
                      fontSize: "var(--fs-md)",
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
                    <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                      {textColor}
                    </span>
                  </label>
                  <SliderRow label="Yazı boyutu" value={textSize} min={8} max={120} onChange={applyTextSize} />
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: "2px 12px" }}>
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
                    fontSize: "var(--fs-md)",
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
                  <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                    {shapeFill}
                  </span>
                </label>
              )}
            </div>
          )}

          <div style={{ borderTop: "1px solid var(--border)", marginTop: 4 }}>
            <div style={sectionHead}>Tuval</div>
            <div style={{ padding: "2px 12px 6px" }}>
              <button
                type="button"
                className="uw-photo-btn-secondary"
                style={{ ...btnSecondary, width: "100%", justifyContent: "center" }}
                title="Tuvalin tamamını (tüm katmanlarla) 90° saat yönünde döndürür"
                onClick={rotateCanvas90}
              >
                <RotateCw size={14} />
                Tuvali 90° döndür
              </button>
            </div>
          </div>

          <div style={{ borderTop: "1px solid var(--border)", marginTop: 4 }}>
            <div style={sectionHead}>Arka plan</div>
            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                padding: "4px 12px",
                fontSize: "var(--fs-md)",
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
              <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                {bgTransparent ? "şeffaf" : bgColor}
              </span>
            </label>
            <ToggleRow label="Şeffaf arka plan" checked={bgTransparent} onChange={applyBgTransparent} />
          </div>

          <div
            style={{
              marginTop: "auto",
              padding: "10px 12px 14px",
              fontSize: "var(--fs-sm)",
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
    </div>
  );
}
