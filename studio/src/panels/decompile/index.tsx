// Decompile — modcunun çalışma masası: solda tablo blok/kayıt listesi
// (filtreli, 250'şer satır tavanı), ortada önce "Bu ne?" açıklaması + CodeView
// ile blok/kayıt metni (hiçbir şey seçili değilse "Moda genel bakış"),
// sağda "Kim kullanıyor" (xrefs). Seçim store.selectedBlock ve dockview
// params.select ile senkron (Flow'un openDecompileBlock derin bağlantısı).

import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  Database,
  FileCode2,
  FileText,
  FolderOpen,
  Layers,
  LayoutGrid,
  Loader2,
  Search,
  X,
} from "lucide-react";
import { api, type ModBlockRef, type ModRecordRef, type XrefHit } from "../../api";
import { useStudio } from "../../store";
import { CodeView } from "../editor";

type Selection =
  | { type: "block"; label: string; table: string; id: string }
  | { type: "record"; id: string; table: string }
  | null;

interface TableView {
  table: string;
  totalBlocks: number;
  totalRecords: number;
  matchedBlocks: ModBlockRef[];
  matchedRecords: ModRecordRef[];
}

const TABLE_ORDER = [
  "menus",
  "scripts",
  "dialogs",
  "triggers",
  "mission_templates",
  "presentations",
  "quests",
  "quest",
  "items",
  "troops",
  "heroes",
  "characters",
  "factions",
  "towns",
  "parties",
  "party_templates",
  "map_icons",
  "info_pages",
  "quick_strings",
  "variables",
  "tableaus",
  "music",
  "sounds",
];

const ROW_CAP = 250;

/** Dir + parçaları, dir'in kendi ayracını koruyarak birleştirir (play panelindeki joinPath ile aynı desen). */
function joinPath(dir: string, ...parts: string[]): string {
  if (!dir) return parts.join("\\");
  const sep = dir.includes("\\") ? "\\" : "/";
  const base = dir.replace(/[\\/]+$/, "");
  return [base, ...parts].join(sep);
}

/**
 * Decompile manifesti (`<uw>/.decompile/.uw-decompile-manifest.txt`, yeni
 * düzen; eski düzen kökte): son çalıştırmanın ürettiği dosyaların
 * `<uw>` klasörüne göreli yolları, satır başına bir dosya
 * (crates/uw_cli/src/decompile.rs — retire manifesti). Kaynak .txt listesi
 * değildir; o yüzden UI "üretilen dosyalar" diye etiketler.
 */
type ManifestView =
  | { kind: "loading" }
  | { kind: "v2"; path: string; lines: string[] }
  | { kind: "old"; path: string; lines: string[] }
  | { kind: "none" };

function parseManifestLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    // Üretici satırları `<path>\t<hash>` yazar; hash dosya adına karışırsa
    // `.uw` denetimi tutmaz ve liste boş sanılırdı. Eski path-only de geçerli.
    .map((l) => (l.split("\t")[0] ?? "").trim())
    .filter((l) => l.length > 0);
}

function sortTables(names: string[]): string[] {
  const rank = (name: string) => {
    const i = TABLE_ORDER.indexOf(name.toLowerCase());
    return i === -1 ? TABLE_ORDER.length : i;
  };
  return [...names].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

// ---------------------------------------------------------------------------
// Sade Türkçe katmanı: ham tablo/ad yerine modcunun anlayacağı cümleler.
// Bilinmeyen tabloda dürüst genel cümle kullanılır (uydurma yok).
// ---------------------------------------------------------------------------

interface TableInfo {
  title: string;
  short: string;
  oneLiner: string;
  blockIntro: string;
  recordIntro: string;
}

const TABLE_INFO: Record<string, TableInfo> = {
  menus: {
    title: "Menüler",
    short: "menüsü",
    oneLiner: "Oyuncunun tıkladığı ekranlar — oyunun akışı buradan yürür.",
    blockIntro: "Bu bir menü ekranı. Oyuncu bu ekranda seçenekler görür; bir seçeneğe tıklayınca oyun başka ekrana geçebilir ya da bir kural çalıştırabilir.",
    recordIntro: "Bu kayıt, Menüler tablosundaki kayıtlardan biridir.",
  },
  scripts: {
    title: "Betikler (scripts)",
    short: "betiği",
    oneLiner: "Arka planda çalışan hazır oyun kuralları.",
    blockIntro: "Bu bir betik bloğu: hazır bir oyun kuralıdır. Oyuncu onu doğrudan görmez; başka yerlerden çağrıldığında çalışır.",
    recordIntro: "Bu kayıt, Betikler tablosundaki kayıtlardan biridir.",
  },
  dialogs: {
    title: "Konuşmalar (dialogs)",
    short: "konuşması",
    oneLiner: "Karakterlerle diyaloglar — kim ne der, sonra ne olur.",
    blockIntro: "Bu bir konuşma parçasıdır: bir karakterin sözü ve ardından oyunun yapacağı iş buradadır.",
    recordIntro: "Bu kayıt, Konuşmalar tablosundaki kayıtlardan biridir.",
  },
  triggers: {
    title: "Tetikleyiciler",
    short: "tetikleyicisi",
    oneLiner: "Koşul oluşunca kendiliğinden çalışan bloklar.",
    blockIntro: "Bu bir tetikleyicidir: belirli koşullar oluşunca oyun bunu kendiliğinden çalıştırır, kimse çağırmak zorunda değildir.",
    recordIntro: "Bu kayıt, Tetikleyiciler tablosundaki kayıtlardan biridir.",
  },
  mission_templates: {
    title: "Görev şablonları (sahneler)",
    short: "sahne şablonu",
    oneLiner: "Savaş ve sahne kurulumları — harita, askerler, koşullar.",
    blockIntro: "Bu bir sahne/görev şablonudur: bir savaş ya da özel sahne başladığında haritanın ve kuralların nasıl kurulacağı buradadır.",
    recordIntro: "Bu kayıt, Görev şablonları tablosundaki kayıtlardan biridir.",
  },
  presentations: {
    title: "Sunumlar",
    short: "sunumu",
    oneLiner: "Ekranda görünen özel pencereler — düğmeler ve yazılar.",
    blockIntro: "Bu bir sunum ekranıdır: oyuncunun gördüğü özel bir penceredir; üzerindeki yazılar ve düğmeler buradadır.",
    recordIntro: "Bu kayıt, Sunumlar tablosundaki kayıtlardan biridir.",
  },
  quests: {
    title: "Görev tanımları",
    short: "görev tanımı",
    oneLiner: "Görevlerin metin ve koşul kalıpları.",
    blockIntro: "Bu bir görev tanımıdır: bir görevin oyuncuya nasıl görüneceği ve ne zaman başlayacağı buradaki kalıpla tanımlanır.",
    recordIntro: "Bu kayıt, Görev tanımları tablosundaki kayıtlardan biridir.",
  },
  items: {
    title: "Eşyalar",
    short: "eşyası",
    oneLiner: "Silahlar, zırhlar ve eşyalar.",
    blockIntro: "Bu bir kod bloğudur (Eşyalar tablosu).",
    recordIntro: "Bu bir eşya kaydıdır: bir silahın, zırhın ya da eşyanın oyundaki tanımı buradadır.",
  },
  troops: {
    title: "Askerler",
    short: "askeri",
    oneLiner: "Oyundaki asker ve karakter tanımları.",
    blockIntro: "Bu bir kod bloğudur (Askerler tablosu).",
    recordIntro: "Bu bir asker kaydıdır: oyundaki bir karakterin kimliği, krallığı ve özellikleri buradadır.",
  },
  heroes: {
    title: "Kahramanlar",
    short: "kahramanı",
    oneLiner: "Lordlar ve önemli kişiler.",
    blockIntro: "Bu bir kod bloğudur (Kahramanlar tablosu).",
    recordIntro: "Bu bir kahraman kaydıdır: bir lordun ya da önemli kişinin oyundaki tanımı buradadır.",
  },
  characters: {
    title: "Karakterler",
    short: "karakteri",
    oneLiner: "Oyundaki karakter tanımları.",
    blockIntro: "Bu bir kod bloğudur (Karakterler tablosu).",
    recordIntro: "Bu bir karakter kaydıdır: oyundaki bir kişinin tanımı buradadır.",
  },
  factions: {
    title: "Krallıklar",
    short: "krallığı",
    oneLiner: "Krallıklar ve ilişkileri.",
    blockIntro: "Bu bir kod bloğudur (Krallıklar tablosu).",
    recordIntro: "Bu bir krallık kaydıdır: bir krallığın oyundaki tanımı ve ilişkileri buradadır.",
  },
  skills: {
    title: "Yetenekler",
    short: "yeteneği",
    oneLiner: "Karakter yetenekleri.",
    blockIntro: "Bu bir kod bloğudur (Yetenekler tablosu).",
    recordIntro: "Bu bir yetenek kaydıdır: oyundaki bir yeteneğin tanımı buradadır.",
  },
  towns: {
    title: "Şehirler",
    short: "şehri",
    oneLiner: "Şehirler, kaleler ve köyler.",
    blockIntro: "Bu bir kod bloğudur (Şehirler tablosu).",
    recordIntro: "Bu bir merkez (şehir/kale/köy) kaydıdır: oyundaki bir yerleşimin tanımı buradadır.",
  },
  parties: {
    title: "Gruplar (partiler)",
    short: "grubu",
    oneLiner: "Haritada gezen gruplar (kervanlar, ordular…).",
    blockIntro: "Bu bir kod bloğudur (Gruplar tablosu).",
    recordIntro: "Bu bir grup kaydıdır: haritada gezen bir grubun oyundaki tanımı buradadır.",
  },
  party_templates: {
    title: "Grup şablonları",
    short: "grup şablonu",
    oneLiner: "Grupların hazır kalıpları.",
    blockIntro: "Bu bir kod bloğudur (Grup şablonları tablosu).",
    recordIntro: "Bu bir grup şablonu kaydıdır: hazır bir grubun kalıbı buradadır.",
  },
  map_icons: {
    title: "Harita simgeleri",
    short: "harita simgesi",
    oneLiner: "Haritada görünen simgeler.",
    blockIntro: "Bu bir kod bloğudur (Harita simgeleri tablosu).",
    recordIntro: "Bu bir harita simgesi kaydıdır: haritada görünen bir simgenin tanımı buradadır.",
  },
  info_pages: {
    title: "Bilgi sayfaları",
    short: "bilgi sayfası",
    oneLiner: "Oyuncuya gösterilen açıklayıcı sayfalar.",
    blockIntro: "Bu bir bilgi sayfasıdır: oyuncuya açıklayıcı bir metin gösterir.",
    recordIntro: "Bu bir bilgi sayfası kaydıdır: oyuncuya gösterilen açıklayıcı metnin tanımı buradadır.",
  },
  quick_strings: {
    title: "Hızlı metinler",
    short: "hızlı metni",
    oneLiner: "Kısa hazır metinler.",
    blockIntro: "Bu bir kod bloğudur (Hızlı metinler tablosu).",
    recordIntro: "Bu bir hızlı metin kaydıdır: oyunda yer yer kullanılan kısa bir hazır metindir.",
  },
  variables: {
    title: "Değişkenler",
    short: "değişkeni",
    oneLiner: "Modun kendi değişkenleri.",
    blockIntro: "Bu bir kod bloğudur (Değişkenler tablosu).",
    recordIntro: "Bu bir değişken kaydıdır: modun çalışma sırasında bilgi sakladığı yerlerden biridir.",
  },
  tableaus: {
    title: "Özel ekranlar (tableau)",
    short: "özel ekranı",
    oneLiner: "Oyuncunun gördüğü özel ekranlar.",
    blockIntro: "Bu, oyuncunun gördüğü özel bir ekrandır (tableau).",
    recordIntro: "Bu kayıt, Özel ekranlar tablosundaki kayıtlardan biridir.",
  },
  music: {
    title: "Müzik",
    short: "müziği",
    oneLiner: "Oyundaki müzikler.",
    blockIntro: "Bu bir kod bloğudur (Müzik tablosu).",
    recordIntro: "Bu bir müzik kaydıdır: oyundaki bir parçanın tanımı buradadır.",
  },
  sounds: {
    title: "Sesler",
    short: "sesi",
    oneLiner: "Oyundaki sesler.",
    blockIntro: "Bu bir kod bloğudur (Sesler tablosu).",
    recordIntro: "Bu bir ses kaydıdır: oyundaki bir sesin tanımı buradadır.",
  },
};

function infoFor(table: string): TableInfo {
  const key = (table ?? "").toLowerCase();
  const known = TABLE_INFO[key] ?? (key === "quest" ? TABLE_INFO.quests : undefined);
  if (known) return known;
  const title = table.trim() ? humanizeWords(table) : "Bilinmeyen tablo";
  return {
    title,
    short: title.toLocaleLowerCase("tr-TR"),
    oneLiner: "Bu tablodaki bloklar ve kayıtlar.",
    blockIntro: `Bu bir kod bloğudur (${title} tablosundaki bloklardan biri).`,
    recordIntro: `Bu kayıt, ${title} tablosundaki kayıtlardan biridir.`,
  };
}

/** `choose_skill` -> "Choose skill"; `trpPlayer` -> "Trp player". */
function humanizeWords(id: string): string {
  const spaced = id
    .replace(/([a-zçğıöşü\d])([A-ZÇĞİÖŞÜ])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!spaced) return id;
  const first = spaced.charAt(0).toLocaleUpperCase("tr-TR");
  return first + spaced.slice(1);
}

function stepPhrase(seg: string): string {
  const low = seg.toLowerCase();
  if (low === "enter") return "açılış adımı (enter)";
  if (low === "begin") return "başlangıç adımı (begin)";
  if (low === "consequence") return "sonuç adımı (consequence)";
  if (low === "condition") return "koşul adımı (condition)";
  if (low.startsWith("option ")) return `“${humanizeWords(seg.slice(7))}” seçeneği`;
  return humanizeWords(seg);
}

/** `menus/choose_skill/enter` -> "Choose skill menüsü — açılış adımı (enter)". */
function readableBlockPath(label: string, tableHint?: string): string {
  const parts = label.split("/").filter((p) => p.length > 0);
  if (parts.length === 0) return label;
  const info = infoFor(tableHint && tableHint.length > 0 ? tableHint : parts[0]);
  if (parts.length === 1) return `${humanizeWords(parts[0])} ${info.short}`;
  const base = `${humanizeWords(parts[1])} ${info.short}`;
  const rest = parts.slice(2);
  return rest.length > 0 ? `${base} — ${rest.map(stepPhrase).join(" › ")}` : base;
}

function blockIntro(table: string, label: string): string {
  const info = infoFor(table);
  const parts = label.split("/").filter((p) => p.length > 0);
  const last = parts.length > 0 ? parts[parts.length - 1].toLowerCase() : "";
  const key = table.toLowerCase();
  if (key === "menus") {
    if (last === "enter") {
      return "Bu, bir menü ekranının açılışında çalışan parçadır: oyuncu ekranı görür görmez buradaki kurallar işletilir. Oyuncunun tıkladığı seçenekler bu ekranın öbür parçalarındadır — soldan aynı menünün öbür satırlarına bakın.";
    }
    if (last === "consequence" && parts.some((p) => p.toLowerCase().startsWith("option"))) {
      return "Bu, bir menü seçeneğinin sonucudur: oyuncu o seçeneğe tıklayınca oyunun çalıştıracağı kurallar buradadır.";
    }
    if (last === "condition") {
      return "Bu, bir menü seçeneğinin ne zaman görüneceğini belirleyen koşul parçasıdır.";
    }
  }
  return info.blockIntro;
}

function xrefKindTr(kind: string): string {
  const k = (kind ?? "").toLowerCase();
  if (k === "call") return "çağrı";
  if (k === "mention") return "anılma";
  if (k === "reference" || k === "ref") return "başvuru";
  if (k === "use") return "kullanım";
  return kind;
}

const headingStyle: React.CSSProperties = {
  fontSize: 11,
  fontWeight: 600,
  textTransform: "uppercase",
  letterSpacing: "0.04em",
  color: "var(--faint)",
};

export default function DecompilePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const rawSelect = (props.params as { select?: unknown } | undefined)?.select;
  const paramSelect = typeof rawSelect === "string" && rawSelect.length > 0 ? rawSelect : null;

  const [query, setQuery] = useState("");
  // Sol ağaç grupları kontrollü: genel bakış kartından bir gruba atlanınca
  // grup açılır ve listede ona kaydırılır. Kayıtsız (undefined) = açık.
  const [openTables, setOpenTables] = useState<Record<string, boolean>>({});
  const [selection, setSelection] = useState<Selection>(null);
  const [showReport, setShowReport] = useState(false);
  const [content, setContent] = useState<string | null>(null);
  const [contentLoading, setContentLoading] = useState(false);
  const [contentError, setContentError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [contentRetry, setContentRetry] = useState(0);
  const copyTimerRef = useRef<number | undefined>(undefined);
  const [hits, setHits] = useState<XrefHit[]>([]);
  const [hitsLoading, setHitsLoading] = useState(false);
  const [hitsError, setHitsError] = useState<string | null>(null);
  const [manifest, setManifest] = useState<ManifestView>({ kind: "loading" });
  const [manifestRetry, setManifestRetry] = useState(0);

  const tableNames = useMemo(() => (mod ? sortTables(Object.keys(mod.tables)) : []), [mod]);

  const blockByLabel = useMemo(() => {
    const map = new Map<string, { table: string; id: string }>();
    if (!mod) return map;
    for (const table of Object.keys(mod.tables)) {
      for (const b of mod.tables[table].blocks) {
        if (!map.has(b.label)) map.set(b.label, { table, id: b.id });
      }
    }
    return map;
  }, [mod]);

  const applyBlockLabel = useCallback(
    (label: string, fallbackTable?: string, fallbackId?: string) => {
      const found = blockByLabel.get(label);
      const table = found?.table ?? fallbackTable ?? "";
      const id = found?.id ?? fallbackId ?? label;
      if (table) setOpenTables((prev) => (prev[table] === false ? { ...prev, [table]: true } : prev));
      setShowReport(false);
      setSelection((prev) =>
        prev?.type === "block" && prev.label === label ? prev : { type: "block", label, table, id },
      );
      store.setSelectedBlock(label);
    },
    [blockByLabel, store],
  );

  // Selection intent (en son istenen blok etiketi): store.selectedBlock ve
  // dockview params.select İKİ ayrı kaynak; "param ?? store" önceliği bayat
  // dock parametresinin taze store seçimini ezmesine yol açıyordu (liste
  // tıklaması / xref / Flow, params.select'i güncellemeden store'u yazar).
  // Burada yalnız DEĞİŞEN kaynak pending'e yazılır; apply etkisi pending'i
  // blok listesi hazır olduğunda bir kez uygular ve temizler.
  const pendingLabelRef = useRef<string | null>(null);
  const prevSelRef = useRef<{ param: string | null | undefined; store: string | null | undefined }>({
    param: undefined,
    store: undefined,
  });
  useEffect(() => {
    const prev = prevSelRef.current;
    const paramChanged = prev.param !== paramSelect;
    const storeChanged = prev.store !== store.selectedBlock;
    prevSelRef.current = { param: paramSelect, store: store.selectedBlock };
    if (prev.param === undefined && prev.store === undefined) {
      const label = paramSelect ?? store.selectedBlock;
      if (label) pendingLabelRef.current = label;
      return;
    }
    if (paramChanged && paramSelect) pendingLabelRef.current = paramSelect;
    else if (storeChanged && store.selectedBlock) pendingLabelRef.current = store.selectedBlock;
  }, [paramSelect, store.selectedBlock]);

  // Mod değişince seçim sıfırlanır…
  const modFolder = mod?.folder ?? null;
  const uwDir = mod?.uwDir ?? null;
  useEffect(() => {
    setSelection(null);
    setShowReport(false);
    setQuery("");
    setContent(null);
    setContentError(null);
  }, [modFolder]);

  // Manifest (genel bakış kartı): önce yeni düzen
  // (`<uw>/.decompile/.uw-decompile-manifest.txt`), tutmazsa eski düzen
  // kökte (`<uw>/.uw-decompile-manifest.txt`) denenir; ikisi de yoksa
  // "bulunamadı" yedeği gösterilir. Okuma `api.readTextFile` üzerinden
  // (keyfî yol okuyan mevcut backend komutu; yeni komut gerekmez).
  useEffect(() => {
    if (!uwDir) {
      setManifest({ kind: "none" });
      return;
    }
    let cancelled = false;
    setManifest({ kind: "loading" });
    const v2Path = joinPath(uwDir, ".decompile", ".uw-decompile-manifest.txt");
    const oldPath = joinPath(uwDir, ".uw-decompile-manifest.txt");
    void (async () => {
      try {
        const text = await api.readTextFile(v2Path);
        if (!cancelled) setManifest({ kind: "v2", path: v2Path, lines: parseManifestLines(text) });
        return;
      } catch {
        /* yeni düzen yok ya da okunamadı — eski düzene düş */
      }
      try {
        const text = await api.readTextFile(oldPath);
        if (!cancelled) setManifest({ kind: "old", path: oldPath, lines: parseManifestLines(text) });
      } catch {
        if (!cancelled) setManifest({ kind: "none" });
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [uwDir, manifestRetry]);

  // …sonra pending seçim (yalnız özetin bloklarında varsa) bir kez uygulanır.
  // Etiket yeni modda yoksa store'daki bayat seçim temizlenir ki sonraki bir
  // mod yüklemesinde sürprizce geri gelmesin. Mod henüz yokken pending
  // korunur (mod gelince blockByLabel değişip bu etki yeniden koşar).
  useEffect(() => {
    const label = pendingLabelRef.current;
    if (!label || !mod) return;
    pendingLabelRef.current = null;
    if (blockByLabel.has(label)) {
      applyBlockLabel(label);
    } else if (store.selectedBlock === label) {
      store.setSelectedBlock(null);
    }
  }, [blockByLabel, mod, applyBlockLabel, store, paramSelect]);

  const selectBlock = useCallback(
    (label: string, table: string, id: string) => {
      setShowReport(false);
      setSelection((prev) =>
        prev?.type === "block" && prev.label === label ? prev : { type: "block", label, table, id },
      );
      store.setSelectedBlock(label);
    },
    [store],
  );

  // Genel bakışa dönüş: bekleyen blok seçimini de geçersiz kıl (eski
  // store/param seçimi bloğu geri getirmesin).
  const backToOverview = useCallback(() => {
    pendingLabelRef.current = null;
    setShowReport(false);
    setSelection(null);
    store.setSelectedBlock(null);
  }, [store]);

  // Genel bakış kartı: soldaki grup listesine atla (seçim değişmez).
  const jumpToTable = useCallback((table: string) => {
    setQuery("");
    setOpenTables((prev) => ({ ...prev, [table]: true }));
    window.requestAnimationFrame(() => {
      const el = document.getElementById(`uw-dec-group-${table.replace(/[^a-zA-Z0-9_-]/g, "-")}`);
      el?.scrollIntoView({ block: "start", behavior: "smooth" });
    });
  }, []);

  // Rapor açılışı da kayıt seçimi gibi dış blok seçimini geçersiz kılar:
  // aynı blok `openDecompileBlock` ile yeniden istenebilsin diye store'daki
  // seçim temizlenir.
  const openReport = useCallback(() => {
    pendingLabelRef.current = null;
    store.setSelectedBlock(null);
    setShowReport(true);
  }, [store]);

  const selectRecord = useCallback(
    (table: string, id: string) => {
      // Kayıt seçimi, bekleyen blok seçimini geçersiz kılar (mod yenilenince
      // eski blok isteği kaydı ezmesin).
      pendingLabelRef.current = null;
      store.setSelectedBlock(null);
      setShowReport(false);
      setSelection((prev) =>
        prev?.type === "record" && prev.id === id && prev.table === table
          ? prev
          : { type: "record", id, table },
      );
    },
    [store],
  );

  // Orta panel içeriği.
  useEffect(() => {
    if (showReport) {
      setContent(mod?.report ?? null);
      setContentLoading(false);
      setContentError(null);
      return;
    }
    if (!selection) {
      setContent(null);
      setContentLoading(false);
      setContentError(null);
      return;
    }
    let cancelled = false;
    // Eski içerik EKRANDA kalır: setContent(null) CodeView'ı söküp Monaco'yu
    // her blok tıklamasında yeniden kuruyordu. Yeni metin gelince CodeView
    // yerinde setValue yapar; yükleme üstte çip olarak gösterilir. Hata
    // durumunda eski (yanlış) metin yanıltmasın diye içerik temizlenir.
    setContentError(null);
    setContentLoading(true);
    const request = selection.type === "block" ? api.getBlockText(selection.label) : api.getRecordText(selection.id);
    request
      .then((text) => {
        if (!cancelled) setContent(text);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setContent(null);
        setContentError(
          selection.type === "block"
            ? `Blok metni alınamadı (${selection.label}): ${String(e)}`
            : `Kayıt metni alınamadı (${selection.table}/${selection.id}): ${String(e)} — kayıt, decompile çıktısında metin olarak üretilmemiş olabilir.`,
        );
      })
      .finally(() => {
        if (!cancelled) setContentLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selection, showReport, mod, contentRetry]);

  // Sağ panel: xref hedefi.
  const xrefTarget: string | null = showReport
    ? null
    : selection === null
      ? null
      : selection.type === "block"
        ? blockByLabel.get(selection.label)?.id || selection.id || selection.label
        : selection.id;

  useEffect(() => {
    if (!xrefTarget) {
      setHits([]);
      setHitsError(null);
      setHitsLoading(false);
      return;
    }
    let cancelled = false;
    setHits([]);
    setHitsError(null);
    setHitsLoading(true);
    api
      .xrefsFor(xrefTarget)
      .then((res) => {
        if (!cancelled) setHits(Array.isArray(res) ? res : []);
      })
      .catch((e: unknown) => {
        if (!cancelled) setHitsError(String(e));
      })
      .finally(() => {
        if (!cancelled) setHitsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [xrefTarget]);

  // Dev blok/REPORT metinleri Monaco'yu tokenize ederken kilitler: ekrana
  // ilk 1 MB verilir, kırpma çipi gösterilir. Kopyalama da görünen metni
  // kopyalar (panoya MB'larca metin basmak tarayıcıyı kilitlemesin).
  const MAX_DISPLAY_CHARS = 1_000_000;
  const displayContent = useMemo(
    () => (content === null ? null : content.length > MAX_DISPLAY_CHARS ? content.slice(0, MAX_DISPLAY_CHARS) : content),
    [content],
  );
  const contentTruncated = content !== null && content.length > MAX_DISPLAY_CHARS;

  useEffect(
    () => () => {
      if (copyTimerRef.current !== undefined) window.clearTimeout(copyTimerRef.current);
    },
    [],
  );

  const copyContent = useCallback(async () => {
    if (displayContent === null) return;
    try {
      await navigator.clipboard.writeText(displayContent);
      setCopied(true);
      if (copyTimerRef.current !== undefined) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopied(false), 1500);
    } catch (e) {
      store.pushConsole(`Panoya kopyalanamadı: ${String(e)}`);
    }
  }, [displayContent, store]);

  // Filtre tek memo'da: eskiden her render'da tablo başına filter +
  // "sonuç yok" kontrolünde ikinci tam tarama yapılıyordu (11k blokta
  // yazarken kasma).Deferred değer, yazı akışını bloklamadan tabloyu
  // gecikmeli günceller.
  const deferredQuery = useDeferredValue(query);
  const filtered = useMemo(() => {
    const fq = deferredQuery.trim().toLowerCase();
    if (!mod) return { views: [] as TableView[], q: fq, hasAny: true };
    const views: TableView[] = [];
    for (const table of tableNames) {
      const info = mod.tables[table];
      if (!info || (info.blocks.length === 0 && info.records.length === 0)) continue;
      // İnsan adı da arasın: "menü" yazan, Menüler tablosunun tamamını bulsun.
      const inf = infoFor(table);
      const tableMatches = fq.length > 0 && `${table} ${inf.title} ${inf.oneLiner}`.toLowerCase().includes(fq);
      const matchedBlocks = fq
        ? tableMatches
          ? info.blocks
          : info.blocks.filter((b) => b.label.toLowerCase().includes(fq) || b.id.toLowerCase().includes(fq))
        : info.blocks;
      const matchedRecords = fq
        ? tableMatches
          ? info.records
          : info.records.filter((r) => r.id.toLowerCase().includes(fq))
        : info.records;
      if (fq && matchedBlocks.length === 0 && matchedRecords.length === 0) continue;
      views.push({
        table,
        totalBlocks: info.blocks.length,
        totalRecords: info.records.length,
        matchedBlocks,
        matchedRecords,
      });
    }
    return { views, q: fq, hasAny: views.length > 0 };
  }, [mod, tableNames, deferredQuery]);

  // Aynı grup listesinde önceki/sonraki (mod sıralaması).
  const neighbors = useMemo((): { prev: Selection; next: Selection } => {
    if (!mod || !selection || showReport) return { prev: null, next: null };
    if (selection.type === "block") {
      const table = selection.table && mod.tables[selection.table] ? selection.table : (blockByLabel.get(selection.label)?.table ?? "");
      const list = table ? (mod.tables[table]?.blocks ?? []) : [];
      const idx = list.findIndex((b) => b.label === selection.label);
      if (idx === -1) return { prev: null, next: null };
      const toSel = (b: ModBlockRef): Selection => ({ type: "block", label: b.label, table, id: b.id });
      return {
        prev: idx > 0 ? toSel(list[idx - 1]) : null,
        next: idx < list.length - 1 ? toSel(list[idx + 1]) : null,
      };
    }
    const list = mod.tables[selection.table]?.records ?? [];
    const idx = list.findIndex((r) => r.id === selection.id);
    if (idx === -1) return { prev: null, next: null };
    const toSel = (r: ModRecordRef): Selection => ({ type: "record", id: r.id, table: selection.table });
    return {
      prev: idx > 0 ? toSel(list[idx - 1]) : null,
      next: idx < list.length - 1 ? toSel(list[idx + 1]) : null,
    };
  }, [mod, selection, showReport, blockByLabel]);

  if (!mod) {
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 24,
          background: "var(--bg)",
          color: "var(--text)",
        }}
      >
        <div
          style={{
            maxWidth: 400,
            textAlign: "center",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 4,
            padding: "28px 24px",
            boxShadow: "0 4px 20px var(--shadow)",
          }}
        >
          <FileCode2 size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
          {store.workspace && store.workspaceMode === "uw" ? (
            <>
              <div style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
                Bu klasör zaten bir UW projesi
              </div>
              <div style={{ fontSize: 12.5, color: "var(--muted)", lineHeight: 1.6, marginBottom: 16 }}>
                Kendi UW projenizi decompile etmenize gerek yok — tüm kaynak dosyalarınız zaten okunabilir
                <span className="mono"> .uw </span> biçiminde. Bu ekran yalnızca derlenmiş (<span className="mono">.txt</span>) eski Warband
                modlarını incelemek içindir.
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 8, alignItems: "stretch" }}>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary"
                  style={{ height: 34 }}
                  onClick={() => store.openPanel("tables")}
                >
                  Tablo Editörüne Git
                </button>
                <button
                  type="button"
                  className="uw-btn"
                  style={{ height: 32 }}
                  onClick={() => void store.openFolderDialog()}
                >
                  <FolderOpen size={14} />
                  Derlenmiş Başka Bir Mod Aç
                </button>
              </div>
            </>
          ) : store.workspace ? (
            <>
              <div style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
                Bu mod henüz decompile edilmedi
              </div>
              <div style={{ fontSize: 12.5, color: "var(--muted)", lineHeight: 1.6, marginBottom: 14 }}>
                Derlenmiş Warband <span className="mono">.txt</span> dosyalarını okunabilir UW metnine çevirmek için
                aşağıdaki düğmeyi kullanın. Çıktı <span className="mono">uw/</span> klasörüne yazılır.
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 8, alignItems: "stretch" }}>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary"
                  style={{ height: 34 }}
                  disabled={store.jobLabel !== null}
                  onClick={() => void store.runDecompile()}
                  title={store.jobLabel !== null ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"}
                >
                  <Layers size={14} />
                  {store.jobLabel !== null ? "Decompile çalışıyor…" : "Decompile Çalıştır"}
                </button>
                <button
                  type="button"
                  className="uw-btn"
                  style={{ height: 32 }}
                  onClick={() => void store.openFolderDialog()}
                  title="Başka bir mod / Native klasörü aç"
                >
                  <FolderOpen size={14} />
                  Başka Mod Klasörü Aç
                </button>
              </div>
            </>
          ) : (
            <>
              <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
                Henüz bir mod açılmadı
              </div>
              <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.55, marginBottom: 16 }}>
                Önce geliştireceğiniz modun klasörünü açın. Açılan modun blokları ve kayıtları
                burada listelenir; birini seçince üstte sade bir açıklama, altta kodu ve sağda
                “kim kullanıyor” listesi görünür.
              </div>
              <button
                type="button"
                onClick={() => void store.openFolderDialog()}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 6,
                  height: 36,
                  padding: "0 18px",
                  borderRadius: 4,
                  border: "none",
                  background: "var(--accent)",
                  color: "#fff",
                  fontWeight: 600,
                  fontSize: 13,
                }}
              >
                <FolderOpen size={14} />
                Mod klasörü aç
              </button>
            </>
          )}
        </div>
      </div>
    );
  }

  const q = filtered.q;
  const breadcrumb = showReport
    ? "REPORT.txt"
    : selection === null
      ? null
      : selection.type === "block"
        ? selection.label
        : `records/${selection.table}/${selection.id}`;

  // Genel bakış verisi (hook değil; erken dönüş sonrası düz hesap).
  const overviewTables = tableNames
    .map((table) => ({ table, info: infoFor(table), blocks: mod.tables[table]?.blocks.length ?? 0, records: mod.tables[table]?.records.length ?? 0 }))
    .filter((t) => t.blocks + t.records > 0);
  const modName = mod.folder.split(/[\\/]/).filter(Boolean).pop() ?? mod.folder;
  const manifestLines = manifest.kind === "v2" || manifest.kind === "old" ? manifest.lines : [];
  const manifestUwCount = manifestLines.filter((l) => l.toLowerCase().endsWith(".uw")).length;
  const matchedTotal = filtered.views.reduce((n, v) => n + v.matchedBlocks.length + v.matchedRecords.length, 0);
  const selIntro = !selection || showReport
    ? null
    : selection.type === "block"
      ? blockIntro(selection.table, selection.label)
      : infoFor(selection.table).recordIntro;
  const navBtn = (n: Selection): React.CSSProperties => ({
    display: "inline-flex",
    alignItems: "center",
    gap: 3,
    height: 24,
    padding: "0 8px",
    borderRadius: 4,
    border: "1px solid var(--widget-border)",
    background: "var(--btn-secondary)",
    color: "var(--text)",
    fontSize: 12,
    cursor: n ? "pointer" : "default",
    opacity: n ? 1 : 0.55,
    flexShrink: 0,
    maxWidth: 240,
  });

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "row",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
        color: "var(--text)",
        overflow: "hidden",
      }}
    >
      <style>{`
        @keyframes uw-dec-spin{to{transform:rotate(360deg)}}
        .uw-dec-spin{animation:uw-dec-spin 1s linear infinite}
        .uw-dec-summary::-webkit-details-marker{display:none}
        .uw-dec-chev{transition:transform .12s ease;display:inline-flex}
        .uw-dec-details[open] .uw-dec-chev{transform:rotate(90deg)}
        .uw-dec-row:not(.uw-dec-selected):hover{background:var(--surface-hover)}
      `}</style>

      {/* Sol: liste */}
      <div
        style={{
          width: 300,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
          borderRight: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <div
          style={{
            height: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 10px",
            borderBottom: "1px solid var(--border)",
          }}
          title={mod.folder}
        >
          <FileCode2 size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Decompile</span>
          <span className="mono" style={{ fontSize: 11, color: "var(--faint)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
            {mod.blockCount} blok · {mod.recordCount} kayıt
          </span>
          <button
            type="button"
            title="Moda genel bakışa dön"
            onClick={backToOverview}
            style={{
              marginLeft: "auto",
              display: "inline-flex",
              alignItems: "center",
              gap: 4,
              height: 22,
              padding: "0 7px",
              borderRadius: 4,
              border: "1px solid var(--widget-border)",
              background: "var(--btn-secondary)",
              color: "var(--text)",
              fontSize: 11,
              cursor: "pointer",
              flexShrink: 0,
            }}
          >
            <LayoutGrid size={11} />
            Genel bakış
          </button>
        </div>

        <div style={{ flexShrink: 0, padding: "8px 10px 6px" }}>
          <div style={{ fontSize: 11, color: "var(--muted)", marginBottom: 5, lineHeight: 1.45 }}>
            Aradığınızı biliyor musunuz? Adını yazın — <span className="mono">town</span>, <span className="mono">trp_</span> gibi.
          </div>
          <div style={{ position: "relative" }}>
            <Search
              size={14}
              style={{ position: "absolute", left: 8, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }}
            />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key !== "Enter") return;
                const first = filtered.views[0];
                const fb = first?.matchedBlocks[0];
                if (fb) selectBlock(fb.label, first!.table, fb.id);
                else {
                  const fr = first?.matchedRecords[0];
                  if (fr && first) selectRecord(first.table, fr.id);
                }
              }}
              aria-label="Blok veya kayıt ara"
              placeholder="Blok veya kayıt ara… (örn. town)"
              spellCheck={false}
              style={{
                width: "100%",
                height: 28,
                padding: "0 26px 0 28px",
                borderRadius: 4,
                border: "1px solid var(--input-border)",
                background: "var(--input-bg)",
                color: "var(--text)",
                fontSize: 12,
                outline: "none",
              }}
            />
            {query.length > 0 && (
              <button
                type="button"
                title="Filtreyi temizle"
                onClick={() => setQuery("")}
                style={{
                  position: "absolute",
                  right: 4,
                  top: "50%",
                  transform: "translateY(-50%)",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  width: 20,
                  height: 20,
                  borderRadius: 4,
                  border: "none",
                  background: "transparent",
                  color: "var(--muted)",
                }}
              >
                <X size={12} />
              </button>
            )}
          </div>
          {q && (
            <div style={{ fontSize: 11, color: "var(--muted)", marginTop: 5 }}>
              {filtered.hasAny ? `${matchedTotal} eşleşme — açmak için Enter` : "Sonuç yok — başka bir parça deneyin."}
            </div>
          )}
        </div>

        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", paddingBottom: 8 }}>
          {filtered.views.map((view) => {
            const { table, matchedBlocks, matchedRecords } = view;
            const total = view.totalBlocks + view.totalRecords;

            const shownBlocks = matchedBlocks.slice(0, ROW_CAP);
            const shownRecords = matchedRecords.slice(0, ROW_CAP);
            const countText = q
              ? `${matchedBlocks.length + matchedRecords.length}/${total} eşleşme`
              : [
                  view.totalBlocks > 0 ? `${view.totalBlocks} blok` : null,
                  view.totalRecords > 0 ? `${view.totalRecords} kayıt` : null,
                ]
                  .filter(Boolean)
                  .join(" · ");

            const inf = infoFor(table);
            return (
              <details
                key={`${table}:${q ? "q" : ""}`}
                id={`uw-dec-group-${table.replace(/[^a-zA-Z0-9_-]/g, "-")}`}
                open={q ? true : openTables[table] !== false}
                onToggle={(e) => {
                  // React 19: onToggle's currentTarget can be null (the
                  // toggle event is not dispatched through the synthetic
                  // system) — read the native target instead, guarded.
                  const el = e.target as HTMLDetailsElement | null;
                  if (el) setOpenTables((prev) => ({ ...prev, [table]: el.open }));
                }}
                className="uw-dec-details"
                style={{ marginTop: 2 }}
              >
                <summary
                  title={`${inf.oneLiner} (${table})`}
                  className="uw-dec-summary"
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 4,
                    padding: "5px 10px",
                    cursor: "pointer",
                    listStyle: "none",
                    userSelect: "none",
                  }}
                >
                  <span className="uw-dec-chev" style={{ color: "var(--faint)" }}>
                    <ChevronRight size={13} />
                  </span>
                  <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {inf.title}
                  </span>
                  {inf.title !== table && (
                    <span className="mono" style={{ fontSize: 10, color: "var(--faint)", flexShrink: 0 }}>
                      {table}
                    </span>
                  )}
                  <span style={{ marginLeft: "auto", fontSize: 11, color: "var(--muted)", whiteSpace: "nowrap" }}>
                    {countText}
                  </span>
                </summary>

                {matchedBlocks.length > 0 && (
                  <div style={{ padding: "2px 6px 0 24px" }}>
                    <div style={{ ...headingStyle, padding: "2px 4px 3px" }}>Bloklar</div>
                    {shownBlocks.map((b) => {
                      const isSel = !showReport && selection?.type === "block" && selection.label === b.label;
                      return (
                        <button
                          key={b.label}
                          type="button"
                          title={b.label}
                          onClick={() => selectBlock(b.label, table, b.id)}
                          className={`uw-dec-row${isSel ? " uw-dec-selected" : ""}`}
                          style={{
                            width: "100%",
                            display: "flex",
                            alignItems: "center",
                            gap: 6,
                            padding: "4px 6px",
                            borderRadius: 4,
                            border: "none",
                            cursor: "pointer",
                            textAlign: "left",
                            background: isSel ? "var(--accent)" : "transparent",
                            color: isSel ? "#fff" : "var(--text)",
                          }}
                        >
                          <FileCode2 size={12} style={{ flexShrink: 0, color: isSel ? "#fff" : "var(--faint)" }} />
                          <span className="mono" style={{ fontSize: 12, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                            {b.label}
                          </span>
                        </button>
                      );
                    })}
                    {matchedBlocks.length > ROW_CAP && (
                      <div style={{ padding: "3px 6px 4px 24px", fontSize: 11, color: "var(--muted)", fontStyle: "italic" }}>
                        … ve {matchedBlocks.length - ROW_CAP} tane daha (filtreleyin)
                      </div>
                    )}
                  </div>
                )}

                {matchedRecords.length > 0 && (
                  <div style={{ padding: "4px 6px 0 24px" }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 5, padding: "2px 4px 3px" }}>
                      <Database size={11} style={{ color: "var(--faint)" }} />
                      <span style={headingStyle}>Kayıtlar</span>
                    </div>
                    {shownRecords.map((r) => {
                      const isSel =
                        !showReport && selection?.type === "record" && selection.id === r.id && selection.table === table;
                      return (
                        <button
                          key={r.id}
                          type="button"
                          title={r.id}
                          onClick={() => selectRecord(table, r.id)}
                          className={`uw-dec-row${isSel ? " uw-dec-selected" : ""}`}
                          style={{
                            width: "100%",
                            display: "flex",
                            alignItems: "center",
                            gap: 6,
                            padding: "4px 6px",
                            borderRadius: 4,
                            border: "none",
                            cursor: "pointer",
                            textAlign: "left",
                            background: isSel ? "var(--list-selected)" : "transparent",
                            color: isSel ? "var(--text-strong)" : "var(--text)",
                          }}
                        >
                          <Database size={12} style={{ flexShrink: 0, color: isSel ? "var(--text)" : "var(--faint)" }} />
                          <span className="mono" style={{ fontSize: 12, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                            {r.id}
                          </span>
                        </button>
                      );
                    })}
                    {matchedRecords.length > ROW_CAP && (
                      <div style={{ padding: "3px 6px 4px 24px", fontSize: 11, color: "var(--muted)", fontStyle: "italic" }}>
                        … ve {matchedRecords.length - ROW_CAP} tane daha (filtreleyin)
                      </div>
                    )}
                  </div>
                )}
              </details>
            );
          })}

          {q && !filtered.hasAny && (
            <div style={{ padding: "14px 12px", fontSize: 12, color: "var(--muted)", textAlign: "center", lineHeight: 1.55 }}>
              Bu adla blok ya da kayıt bulunamadı.
              <br />
              Adın bir parçasını deneyin (örn. <span className="mono">town</span>) ya da filtreyi temizleyin.
            </div>
          )}
        </div>

        <div style={{ flexShrink: 0, borderTop: "1px solid var(--border)", padding: 8 }}>
          <button
            type="button"
            disabled={mod.report === null}
            onClick={() => (showReport ? setShowReport(false) : openReport())}
            title={mod.report === null ? "REPORT.txt bulunamadı" : "REPORT.txt dosyasını göster/gizle"}
            style={{
              width: "100%",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              gap: 6,
              height: 26,
              borderRadius: 4,
              border: "1px solid var(--widget-border)",
              background: showReport ? "var(--accent)" : "var(--btn-secondary)",
              color: showReport ? "#fff" : mod.report === null ? "var(--faint)" : "var(--text)",
              fontSize: 12,
              cursor: mod.report === null ? "default" : "pointer",
            }}
          >
            <FileText size={13} />
            {showReport ? "Raporu gizle" : "Raporu göster"}
          </button>
        </div>
      </div>

      {/* Orta: içerik */}
      <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", minHeight: 0 }}>
        <div
          style={{
            height: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 10px",
            background: "var(--chrome)",
            borderBottom: "1px solid var(--border)",
          }}
        >
          {breadcrumb ? (
            <span
              className="mono"
              title={breadcrumb}
              style={{
                flex: 1,
                minWidth: 0,
                fontSize: 12,
                color: "var(--text-strong)",
                whiteSpace: "nowrap",
                overflow: "hidden",
                textOverflow: "ellipsis",
              }}
            >
              {breadcrumb}
            </span>
          ) : (
            <span style={{ flex: 1, fontSize: 12, fontWeight: 600, color: "var(--text-strong)" }}>Moda genel bakış</span>
          )}
          {(selection || showReport) && (
            <button
              type="button"
              title="Modun genel bakışına dön"
              onClick={backToOverview}
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 5,
                height: 24,
                padding: "0 8px",
                borderRadius: 4,
                border: "1px solid var(--widget-border)",
                background: "var(--btn-secondary)",
                color: "var(--text)",
                fontSize: 12,
                cursor: "pointer",
                flexShrink: 0,
              }}
            >
              <LayoutGrid size={12} />
              Genel bakış
            </button>
          )}
          {!showReport && selection && (
            <span
              style={{
                fontSize: 11,
                lineHeight: "18px",
                padding: "0 6px",
                borderRadius: 4,
                background: "var(--btn-secondary)",
                border: "1px solid var(--border)",
                color: "var(--muted)",
                flexShrink: 0,
              }}
            >
              {selection.type === "block" ? "blok" : "kayıt"}
            </span>
          )}
          <button
            type="button"
            onClick={() => void copyContent()}
            disabled={content === null}
            title="İçeriği kopyala"
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 5,
              height: 24,
              padding: "0 8px",
              borderRadius: 4,
              border: "1px solid var(--widget-border)",
              background: "var(--btn-secondary)",
              color: content === null ? "var(--faint)" : "var(--text)",
              fontSize: 12,
              cursor: content === null ? "default" : "pointer",
              flexShrink: 0,
            }}
          >
            {copied ? <Check size={12} /> : <Copy size={12} />}
            {copied ? "Kopyalandı" : "Kopyala"}
          </button>
        </div>

        {/* Koddan önce insan açıklaması: bu ne, kim kullanıyor, komşular. */}
        {selection && !showReport && selIntro && (
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              flexWrap: "wrap",
              gap: "10px 28px",
              padding: "10px 14px",
              borderBottom: "1px solid var(--border)",
              background: "var(--surface)",
            }}
          >
            <div style={{ flex: "1 1 280px", minWidth: 0 }}>
              <div style={headingStyle}>Bu ne?</div>
              <div style={{ fontSize: 12.5, color: "var(--text)", lineHeight: 1.55, marginTop: 3 }}>{selIntro}</div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 5, marginTop: 8 }}>
                <button
                  type="button"
                  disabled={!neighbors.prev}
                  title={neighbors.prev ? (neighbors.prev.type === "block" ? neighbors.prev.label : neighbors.prev.id) : "Aynı grubun ilk öğesindesiniz"}
                  onClick={() => {
                    const p = neighbors.prev;
                    if (!p) return;
                    if (p.type === "block") selectBlock(p.label, p.table, p.id);
                    else selectRecord(p.table, p.id);
                  }}
                  style={navBtn(neighbors.prev)}
                >
                  <ChevronLeft size={12} />
                  Önceki{selection.type === "block" ? " blok" : " kayıt"}
                </button>
                <button
                  type="button"
                  disabled={!neighbors.next}
                  title={neighbors.next ? (neighbors.next.type === "block" ? neighbors.next.label : neighbors.next.id) : "Aynı grubun son öğesindesiniz"}
                  onClick={() => {
                    const n = neighbors.next;
                    if (!n) return;
                    if (n.type === "block") selectBlock(n.label, n.table, n.id);
                    else selectRecord(n.table, n.id);
                  }}
                  style={navBtn(neighbors.next)}
                >
                  Sonraki{selection.type === "block" ? " blok" : " kayıt"}
                  <ChevronRight size={12} />
                </button>
              </div>
            </div>
            <div style={{ flex: "1 1 240px", minWidth: 0 }}>
              <div style={headingStyle}>Kim kullanıyor?</div>
              <div style={{ fontSize: 12.5, color: "var(--text)", lineHeight: 1.55, marginTop: 3 }}>
                {hitsLoading
                  ? "Kullanan yerler aranıyor…"
                  : hitsError !== null
                    ? "Başvuru listesi alınamadı — sağdaki paneldeki hataya bakın."
                    : hits.length === 0
                      ? "Başvurusu bulunamadı: bu öğe başka bloklarda anılmıyor görünüyor."
                      : `${hits.length} yerde kullanılıyor. Birkaçı: sağdaki listede tamamı var.`}
              </div>
              {!hitsLoading && hitsError === null && hits.length > 0 && (
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 7 }}>
                  {hits.slice(0, 3).map((hit, i) => (
                    <button
                      key={`intro-${hit.blockLabel}-${hit.opName}-${i}`}
                      type="button"
                      title={`${hit.opName} — ${hit.blockLabel}`}
                      onClick={() => applyBlockLabel(hit.blockLabel, hit.table || undefined)}
                      style={{
                        padding: "3px 8px",
                        borderRadius: 10,
                        border: "1px solid var(--widget-border)",
                        background: "var(--bg)",
                        color: "var(--text)",
                        fontSize: 12,
                        maxWidth: "100%",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                        cursor: "pointer",
                      }}
                    >
                      {readableBlockPath(hit.blockLabel, hit.table)}
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {/* CodeView kökü absolute inset:0 — konumlanmış sarmalayıcı şart. */}
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", position: "relative" }}>
          {content !== null ? (
            <>
              {/* CodeView bir kez kurulur; seçim değişiminde sökülmez,
                  içerik yerinde güncellenir (yükleme çipi üstte). */}
              <CodeView
                content={displayContent ?? content}
                language={showReport ? "plaintext" : undefined}
                readOnly
              />
              {contentLoading && (
                <div
                  style={{
                    position: "absolute",
                    top: 8,
                    right: 10,
                    zIndex: 2,
                    display: "flex",
                    alignItems: "center",
                    gap: 6,
                    padding: "3px 9px",
                    borderRadius: 4,
                    border: "1px solid var(--border)",
                    background: "var(--surface)",
                    color: "var(--muted)",
                    fontSize: 12,
                    pointerEvents: "none",
                  }}
                >
                  <Loader2 className="uw-dec-spin" size={13} />
                  Yükleniyor…
                </div>
              )}
              {contentTruncated && !contentLoading && (
                <div
                  title="Metin çok uzun; yalnızca ilk 1 MB gösteriliyor (kopyalama da bu kısmı alır)"
                  style={{
                    position: "absolute",
                    top: 8,
                    right: 10,
                    zIndex: 2,
                    padding: "3px 9px",
                    borderRadius: 4,
                    border: "1px solid var(--border)",
                    background: "var(--surface)",
                    color: "var(--warning)",
                    fontSize: 12,
                    pointerEvents: "none",
                  }}
                >
                  Kısaltıldı — ilk 1 MB
                </div>
              )}
            </>
          ) : contentLoading ? (
            <div style={{ padding: 16, display: "flex", alignItems: "center", gap: 8, color: "var(--muted)", fontSize: 13 }}>
              <Loader2 className="uw-dec-spin" size={16} />
              Yükleniyor…
            </div>
          ) : contentError !== null ? (
            <div style={{ padding: 16 }}>
              <div style={{ color: "var(--error)", fontSize: 13, lineHeight: 1.5, marginBottom: 12 }}>{contentError}</div>
              <button
                type="button"
                onClick={() => setContentRetry((n) => n + 1)}
                style={{
                  height: 26,
                  padding: "0 12px",
                  borderRadius: 4,
                  border: "none",
                  background: "var(--accent)",
                  color: "#fff",
                  fontWeight: 600,
                  fontSize: 12,
                  cursor: "pointer",
                }}
              >
                Tekrar dene
              </button>
            </div>
          ) : selection || showReport ? (
            <div style={{ padding: 16, fontSize: 13, color: "var(--muted)" }}>İçerik henüz gelmedi.</div>
          ) : (
            <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
              <div style={{ maxWidth: 980, padding: "22px 24px 30px", display: "flex", flexDirection: "column", gap: 16 }}>
                <div>
                  <div className="uw-heading" style={{ fontSize: 18 }}>{modName}</div>
                  <div style={{ fontSize: 12.5, color: "var(--muted)", marginTop: 4, lineHeight: 1.55 }}>
                    Salt-okur decompile görünümü — bir tablo kartına tıklayınca soldaki listede o gruba atlanır.
                  </div>
                </div>

                {/* 4 summary stat tiles */}
                <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))", gap: 10 }}>
                  <div className="uw-stat">
                    <div className="uw-stat-value" style={{ color: "var(--link)" }}>{mod.blockCount.toLocaleString("tr-TR")}</div>
                    <div className="uw-stat-label">Kod Bloğu</div>
                  </div>
                  <div className="uw-stat">
                    <div className="uw-stat-value">{mod.recordCount.toLocaleString("tr-TR")}</div>
                    <div className="uw-stat-label">Tablo Kaydı</div>
                  </div>
                  <div className="uw-stat">
                    <div className="uw-stat-value">{overviewTables.length}</div>
                    <div className="uw-stat-label">Tablo</div>
                  </div>
                  <div className="uw-stat">
                    <div className="uw-stat-value">{mod.variables.length.toLocaleString("tr-TR")}</div>
                    <div className="uw-stat-label">Değişken Adı</div>
                  </div>
                </div>

                <div
                  className="uw-card"
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    alignItems: "center",
                    gap: 10,
                    padding: "12px 14px",
                  }}
                >
                  <div style={{ flex: "1 1 280px", minWidth: 0, fontSize: 12.5, color: "var(--text)", lineHeight: 1.55 }}>
                    {mod.report !== null ? (
                      <span>Decompile raporu (<span className="mono">REPORT.txt</span>) hazır: çevrilemeyen öğe ayrıntıları orada yer alır.</span>
                    ) : (
                      <span style={{ color: "var(--muted)" }}>Bu decompile çıktısında rapor (REPORT.txt) yok.</span>
                    )}
                  </div>
                  {mod.report !== null && (
                    <button
                      type="button"
                      className="uw-btn"
                      onClick={() => openReport()}
                    >
                      <FileText size={13} />
                      Raporu Aç
                    </button>
                  )}
                </div>

                {/* Collapsible manifest card so 4,000+ file names never push table cards off-screen */}
                <details className="uw-card" style={{ padding: "12px 14px" }}>
                  <summary style={{ cursor: "pointer", display: "flex", alignItems: "center", gap: 8, listStyle: "none" }}>
                    <FileText size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
                    <span style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)" }}>
                      Üretilen Dosyalar (Manifest)
                    </span>
                    {(manifest.kind === "v2" || manifest.kind === "old") && manifestLines.length > 0 && (
                      <span className="uw-badge">
                        {manifestLines.length} dosya · {manifestUwCount} .uw
                      </span>
                    )}
                    <span style={{ flex: 1 }} />
                    <span style={{ fontSize: 11.5, color: "var(--faint)" }}>Listeyi aç / kapat</span>
                  </summary>
                  {manifest.kind === "loading" ? (
                    <div style={{ display: "flex", alignItems: "center", gap: 7, color: "var(--muted)", fontSize: 12.5, marginTop: 10 }}>
                      <Loader2 className="uw-dec-spin" size={13} />
                      Manifest okunuyor…
                    </div>
                  ) : manifest.kind === "none" ? (
                    <div style={{ display: "flex", alignItems: "center", gap: 10, marginTop: 10, flexWrap: "wrap" }}>
                      <div style={{ flex: "1 1 280px", fontSize: 12.5, color: "var(--muted)", lineHeight: 1.55 }}>
                        Manifest dosyası bulunamadı. Yeniden decompile çalıştırınca otomatik oluşur.
                      </div>
                      <button type="button" className="uw-btn uw-btn-sm" onClick={() => setManifestRetry((n) => n + 1)}>
                        Tekrar dene
                      </button>
                    </div>
                  ) : (
                    <>
                      {manifestLines.length === 0 ? (
                        <div style={{ fontSize: 12.5, color: "var(--muted)", marginTop: 8 }}>
                          Manifest boş (0 dosya).
                        </div>
                      ) : (
                        <div style={{ marginTop: 10, maxHeight: 240, overflowY: "auto" }}>
                          {manifestLines.slice(0, ROW_CAP).map((line, i) => (
                            <div
                              key={`${line}-${i}`}
                              style={{ display: "flex", alignItems: "center", gap: 7, padding: "2px 0", minWidth: 0 }}
                            >
                              {line.toLowerCase().endsWith(".uw") ? (
                                <FileCode2 size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
                              ) : (
                                <FileText size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
                              )}
                              <span
                                className="mono"
                                title={line}
                                style={{ fontSize: 11.5, color: "var(--text)", wordBreak: "break-all" }}
                              >
                                {line}
                              </span>
                            </div>
                          ))}
                          {manifestLines.length > ROW_CAP && (
                            <div style={{ fontSize: 11, color: "var(--muted)", fontStyle: "italic", marginTop: 6 }}>
                              … ve {manifestLines.length - ROW_CAP} dosya daha (toplam {manifestLines.length})
                            </div>
                          )}
                        </div>
                      )}
                    </>
                  )}
                </details>

                {mod.blockCount + mod.recordCount === 0 ? (
                  <div className="uw-card" style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.6 }}>
                    Bu modda hiç blok ya da kayıt yok — decompile çıktısı boş görünüyor.
                    <div style={{ marginTop: 10 }}>
                      <button
                        type="button"
                        className="uw-btn uw-btn-primary"
                        disabled={store.jobLabel !== null}
                        onClick={() => void store.runDecompile()}
                        title={store.jobLabel !== null ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"}
                      >
                        <Layers size={13} />
                        {store.jobLabel !== null ? "Çalışıyor…" : "Decompile Çalıştır"}
                      </button>
                    </div>
                  </div>
                ) : (
                  <>
                    {/* Ghidra-inspired unified memory/table slot map */}
                    {(() => {
                      const totalItems = Math.max(
                        1,
                        overviewTables.reduce((acc, t) => acc + t.blocks + t.records, 0),
                      );
                      const maxItems = Math.max(
                        1,
                        ...overviewTables.map((t) => t.blocks + t.records),
                      );
                      const slotColor = (t: (typeof overviewTables)[number], i: number) => {
                        if (t.blocks > 0) {
                          const codePalette = ["#3b82f6", "#6366f1", "#8b5cf6", "#0ea5e9", "#06b6d4"];
                          return codePalette[i % codePalette.length];
                        }
                        const dataPalette = ["#10b981", "#f59e0b", "#14b8a6", "#eab308", "#84cc16"];
                        return dataPalette[i % dataPalette.length];
                      };
                      return (
                        <>
                          <div className="uw-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                              <span className="uw-section-title" style={{ margin: 0 }}>
                                Bütünleşik Tablo Haritası ({overviewTables.length} slot)
                              </span>
                              <div style={{ display: "flex", alignItems: "center", gap: 10, fontSize: 11, color: "var(--muted)" }}>
                                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                                  <span style={{ width: 8, height: 8, borderRadius: 2, background: "#3b82f6" }} />
                                  Kod Blokları
                                </span>
                                <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                                  <span style={{ width: 8, height: 8, borderRadius: 2, background: "#10b981" }} />
                                  Veri Tabloları
                                </span>
                              </div>
                            </div>
                            <div
                              style={{
                                display: "flex",
                                height: 22,
                                borderRadius: 6,
                                overflow: "hidden",
                                border: "1px solid var(--border)",
                                background: "var(--input-bg)",
                                gap: 1,
                              }}
                            >
                              {overviewTables.map((t, i) => {
                                const count = t.blocks + t.records;
                                const pct = Math.max(1.2, (count / totalItems) * 100);
                                return (
                                  <button
                                    key={t.table}
                                    type="button"
                                    onClick={() => jumpToTable(t.table)}
                                    title={`${t.info.title} (${t.table}) — ${count.toLocaleString("tr-TR")} öğe`}
                                    style={{
                                      flex: `${pct} 0 0`,
                                      minWidth: 5,
                                      border: "none",
                                      padding: 0,
                                      background: slotColor(t, i),
                                      opacity: 0.85,
                                      cursor: "pointer",
                                    }}
                                  />
                                );
                              })}
                            </div>
                          </div>

                          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(220px, 1fr))", gap: 10 }}>
                            {overviewTables.map((t, i) => {
                              const count = t.blocks + t.records;
                              const barW = Math.max(4, Math.round((count / maxItems) * 100));
                              const color = slotColor(t, i);
                              return (
                                <button
                                  key={t.table}
                                  type="button"
                                  className="uw-card"
                                  title={`${t.info.oneLiner} (${t.table})`}
                                  onClick={() => jumpToTable(t.table)}
                                  style={{
                                    textAlign: "left",
                                    padding: "11px 13px",
                                    color: "var(--text)",
                                    cursor: "pointer",
                                    display: "flex",
                                    flexDirection: "column",
                                    gap: 6,
                                    minWidth: 0,
                                  }}
                                >
                                  <span style={{ display: "flex", alignItems: "center", gap: 7, minWidth: 0 }}>
                                    <span style={{ width: 7, height: 7, borderRadius: 2, background: color, flexShrink: 0 }} />
                                    <span style={{ fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)", flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                      {t.info.title}
                                    </span>
                                    <span className="mono" style={{ fontSize: 11, color: "var(--muted)", flexShrink: 0 }}>
                                      {count.toLocaleString("tr-TR")}
                                    </span>
                                  </span>
                                  <div style={{ height: 4, borderRadius: 999, background: "var(--surface-hover)", overflow: "hidden" }}>
                                    <div style={{ width: `${barW}%`, height: "100%", background: color, borderRadius: 999 }} />
                                  </div>
                                  <span className="mono" style={{ fontSize: 10.5, color: "var(--faint)" }}>
                                    {t.table}
                                    {t.blocks > 0 ? ` · ${t.blocks} blok` : ""}
                                    {t.records > 0 ? ` · ${t.records} kayıt` : ""}
                                  </span>
                                </button>
                              );
                            })}
                          </div>
                        </>
                      );
                    })()}
                  </>
                )}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Sağ: Kim kullanıyor */}
      <div
        style={{
          width: 264,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
          borderLeft: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <div
          style={{
            minHeight: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            padding: "6px 10px",
            borderBottom: "1px solid var(--border)",
            fontWeight: 600,
            color: "var(--text-strong)",
            fontSize: 13,
            lineHeight: 1.4,
          }}
        >
          {xrefTarget
            ? selection && selection.type === "record"
              ? `Bu kaydı kullanan yerler${hitsLoading || hitsError !== null ? "" : ` (${hits.length})`}`
              : `Bu bloğu kullanan yerler${hitsLoading || hitsError !== null ? "" : ` (${hits.length})`}`
            : "Kim kullanıyor"}
        </div>
        {xrefTarget && (
          <div
            className="mono"
            title={xrefTarget}
            style={{
              flexShrink: 0,
              padding: "5px 10px",
              fontSize: 11,
              color: "var(--muted)",
              borderBottom: "1px solid var(--border)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
            }}
          >
            {xrefTarget}
          </div>
        )}
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "6px 0" }}>
          {!xrefTarget ? (
            <div style={{ padding: "10px 12px", fontSize: 12, color: "var(--muted)", lineHeight: 1.55 }}>
              Bir blok veya kayıt seçin — onu kullanan yerler burada listelenir. Buradan bir satıra tıklamak o bloğu ortada açar.
            </div>
          ) : hitsLoading ? (
            <div style={{ padding: "10px 12px", display: "flex", alignItems: "center", gap: 7, color: "var(--muted)", fontSize: 12 }}>
              <Loader2 className="uw-dec-spin" size={14} />
              Aranıyor…
            </div>
          ) : hitsError !== null ? (
            <div style={{ padding: "10px 12px", color: "var(--error)", fontSize: 12, lineHeight: 1.5 }}>{hitsError}</div>
          ) : hits.length === 0 ? (
            <div style={{ padding: "10px 12px", fontSize: 12, color: "var(--muted)", lineHeight: 1.55 }}>
              Başvurusu bulunamadı — bu öğe başka bloklarda anılmıyor görünüyor.
            </div>
          ) : (
            <>
              {hits.slice(0, 250).map((hit, i) => (
              <button
                key={`${hit.blockLabel}-${hit.opName}-${i}`}
                type="button"
                title={`${hit.opName} — ${hit.blockLabel}`}
                onClick={() => applyBlockLabel(hit.blockLabel, hit.table || undefined)}
                className="uw-dec-row"
                style={{
                  width: "100%",
                  display: "flex",
                  flexDirection: "column",
                  gap: 2,
                  padding: "5px 10px",
                  borderRadius: 4,
                  border: "none",
                  background: "transparent",
                  cursor: "pointer",
                  textAlign: "left",
                  color: "var(--text)",
                }}
              >
                <span style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                  <span
                    title={`${infoFor(hit.table).title} — ${xrefKindTr(hit.kind)}`}
                    style={{
                      fontSize: 10,
                      lineHeight: "16px",
                      padding: "0 5px",
                      borderRadius: 4,
                      background: "var(--btn-secondary)",
                      border: "1px solid var(--border)",
                      color: "var(--muted)",
                      flexShrink: 0,
                      fontWeight: 600,
                    }}
                  >
                    {infoFor(hit.table).short} · {xrefKindTr(hit.kind)}
                  </span>
                  <span style={{ fontSize: 12, color: "var(--text)", minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {readableBlockPath(hit.blockLabel, hit.table)}
                  </span>
                </span>
                <span
                  className="mono"
                  title={`${hit.opName} — ${hit.blockLabel}`}
                  style={{
                    fontSize: 11,
                    color: "var(--muted)",
                    paddingLeft: 2,
                    minWidth: 0,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {hit.opName} · {hit.blockLabel}
                </span>
              </button>
              ))}
              {hits.length > 250 && (
                <div style={{ padding: "6px 12px", fontSize: 11, color: "var(--muted)", fontStyle: "italic" }}>
                  … ve {hits.length - 250} başvuru daha (toplam {hits.length})
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
