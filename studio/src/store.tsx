// Central app state (React context). Panels talk to the shell only through
// this store and the dockview handle — never panel-to-panel directly.

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { DockviewApi } from "dockview-react";
import { api, dialogs, inTauri, type Diagnostic, type ModSummary } from "./api";
import {
  BOTTOM_PANEL_KINDS,
  CENTER_PANEL_ORDER,
  panelTitle,
  type PanelKind,
} from "./lib/panels";
import {
  HistoryManager,
  type ExecuteOptions,
  type HistoryCommand,
  type HistoryResult,
  type HistorySnapshot,
} from "./history";

// PanelKind and the panel registry live in lib/panels.ts; re-exported here so
// existing imports from "../store" keep working.
export type { PanelKind } from "./lib/panels";

export interface OpenPanelOpts {
  id?: string;
  title?: string;
  params?: Record<string, unknown>;
}

export type WorkMode = "code" | "photo";
export type StudioTheme = "dark" | "light" | "warband";
export type ThemePreference = StudioTheme | "system";

/** Semantic kind of the currently opened workspace folder:
 *  - "uw": editable UW mod project (`uw.toml` or `main.uw`)
 *  - "decompile": read-only decompiled mod inspection folder (`rawops.json` / `.decompile` / loaded mod)
 *  - "compiled": compiled Warband module (`module.ini` + `.txt`, not yet decompiled)
 *  - "plain": general folder */
export type WorkspaceMode = "uw" | "decompile" | "compiled" | "plain" | null;

/** Nedenle çıkış koruyucusu soruluyor: fotoğraf tezgâhından koda dönüş,
 *  uygulama penceresi kapatma, sekme kapatma ya da kod paneli açma. */
export type ExitReason = "photo-exit" | "window-close" | "tab-close" | "panel-open";

/** Çıkışı engelleyebilen genel koruyucu: `false` dönerse çıkış yapılmaz.
 *  Onay diyalogları asenkron (`ask()`) olduğu için `Promise<boolean>` de
 *  dönebilir; `consultGuards`/`setWorkMode` sırayla bekler.
 *  Aynı çıkış denemesinde bir koruyucu birden çok kez sorulabilir (örn.
 *  çağıran önce `consultGuards` sonra `setWorkMode` çağırırsa); bu yüzden
 *  koruyucular aynı deneme içinde aynı cevabı vermeli, onay penceresi
 *  gösteren koruyucular (fotoğraf koruyucusu gibi) aynı iş için ikinci kez
 *  sormamalıdır. */
export type ExitGuard = (reason: ExitReason, targetPanelId?: string) => boolean | Promise<boolean>;

/** Outcome of the last `uw check` run. The Problems panel must never read
 *  "temiz" for idle/running/failed, so this is tracked separately from the
 *  diagnostics list (which is cleared while a check runs). "clean" means
 *  the last check finished; the panel only calls an empty result clean and
 *  lists any findings instead. */
export type CheckState =
  | { status: "idle" }
  | { status: "running" }
  | { status: "clean" }
  | { status: "failed"; message: string };

/** Dosyanın o an diskte bulunamadığını gösteren parmak izi (silinme de bir
 *  dış değişikliktir). `fingerprintText` bunu asla üretmez: çıktısı her
 *  zaman `<uzunluk>:<h1>:<h2>` biçimindedir. */
export const MISSING_FILE_FINGERPRINT = "<missing>";

/** Metnin içerik parmak izi: uzunluk + iki bağımsız 32-bit hash (FNV-1a ve
 *  djb2-xor). Backend'de stat/mtime komutu olmadığı için fotoğraf
 *  panelindeki gibi içerik karşılaştırılır; burada tam metin yerine
 *  sabit boyutlu iz saklanır. Saf işlev — ileride test altyapısı eklenirse
 *  doğrudan birim testine uygundur (şu an vitest yoktur). */
export function fingerprintText(content: string): string {
  let h1 = 0x811c9dc5;
  let h2 = 5381;
  for (let i = 0; i < content.length; i++) {
    const c = content.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 0x01000193);
    h2 = Math.imul(h2, 33) ^ c;
  }
  return `${content.length}:${(h1 >>> 0).toString(16)}:${(h2 >>> 0).toString(16)}`;
}

/** `read_text_file` hatasını sınıflar: dosya yoksa dış değişiklik sayılır;
 *  kilit / yarıda yazılan dosya gibi geçici hatalarda yoklama sessizce
 *  atlanır ve sonraki turda tekrar denenir (fotoğraf paneli deseni). */
export function classifyReadFailure(message: string): "missing" | "other" {
  return /(?:os error 2\b|no such file|cannot find|does not exist|\bnot found\b)/i.test(message)
    ? "missing"
    : "other";
}

/** Yoklama sonucundan dışarıdan değişen yolları hesaplar (saf işlev).
 *  `baselines`: yol başına sahip parmak izleri; herhangi bir sahibin izi
 *  güncel izden farklıysa yol değişmiş sayılır. `currents`: yol başına
 *  güncel iz; `null` = dosya bulunamadı. Tablosunda olmayan yol atlanır. */
export function changedPathsFromPoll(
  baselines: ReadonlyMap<string, readonly string[]>,
  currents: ReadonlyMap<string, string | null>,
): string[] {
  const changed: string[] = [];
  for (const [path, current] of currents) {
    const owners = baselines.get(path);
    if (!owners || owners.length === 0) continue;
    const cur = current ?? MISSING_FILE_FINGERPRINT;
    if (owners.some((fp) => fp !== cur)) changed.push(path);
  }
  return changed;
}

export function normalizePath(p: string): string {
  return p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

export const RECENT_FOLDERS_KEY = "uw-explorer-recent-folders";
/** "Son açılanlar" üst sınırı: en yeni en üstte, tekilleştirilmiş yollar. */
export const RECENT_FOLDERS_MAX = 5;

/** localStorage'daki son açılan klasörler (bozuk kayıt → boş liste). */
export function loadRecentFolders(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_FOLDERS_KEY);
    if (!raw) return [];
    const arr = JSON.parse(raw) as unknown;
    if (!Array.isArray(arr)) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const x of arr) {
      if (typeof x !== "string") continue;
      const p = x.trim();
      if (p === "") continue;
      const key = normalizePath(p);
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(p);
      if (out.length >= RECENT_FOLDERS_MAX) break;
    }
    return out;
  } catch {
    return [];
  }
}

/** Yolu başa alır (aynı klasörün yazım biçimi farkları tekilleştirilir),
 *  kaydeder ve güncel listeyi döner. Yazma başarısızsa liste yine de
 *  bu oturum için geçerli döner. */
export function rememberRecentFolder(path: string): string[] {
  const trimmed = path.trim();
  if (trimmed === "") return loadRecentFolders();
  const key = normalizePath(trimmed);
  const next = [trimmed, ...loadRecentFolders().filter((p) => normalizePath(p) !== key)].slice(
    0,
    RECENT_FOLDERS_MAX,
  );
  try {
    localStorage.setItem(RECENT_FOLDERS_KEY, JSON.stringify(next));
  } catch {
    /* kota/disk reddi: liste bu oturumda bellekten sürer */
  }
  return next;
}

/** Yolu son açılanlar listesinden çıkarır (Welcome/Explorer kaldır düğmeleri). */
export function forgetRecentFolder(path: string): string[] {
  const key = normalizePath(path);
  const next = loadRecentFolders().filter((p) => normalizePath(p) !== key);
  try {
    localStorage.setItem(RECENT_FOLDERS_KEY, JSON.stringify(next));
  } catch {
    /* kota/disk reddi: liste bu oturumda bellekten sürer */
  }
  return next;
}

export interface StudioStore {
  /** Top-level mode: code workspace (dockview) vs photo bench (fullscreen-ish). */
  workMode: WorkMode;
  /** Resolves after any photo-exit guards have answered; callers that do
   *  not need the outcome fire-and-forget with `void`. */
  setWorkMode(m: WorkMode): Promise<void>;
  /** Kaydedilmemiş değişikliği olan dosyaların yolları (editör panelleri
   *  `setDirtyPaths` ile bildirir; bu liste pencere/sekme kapatma
   *  onaylarında kullanılır). */
  dirtyPaths: string[];
  /** Sahibin (panel örneği gibi) kirli yollarını toplu bildirir; boş liste
   *  sahibin kaydını kaldırır. Panel kapanışında boş listeyle çağrılmalı. */
  setDirtyPaths(owner: string, paths: string[]): void;
  /** Shared undo/redo command stack for the open workspace (S28). Every
   *  workshop pushes the same HistoryCommand objects; the manager is replaced
   *  and disposed when the workspace folder changes. */
  history: HistoryManager;
  /** Reactive snapshot of the shared history (palette, status bar, dirty). */
  historyState: HistorySnapshot;
  /** Executes a step through the shared stack; failures are logged to the
   *  console and returned as `{ ok: false, error }`. */
  historyExecute(command: HistoryCommand, options?: ExecuteOptions): Promise<HistoryResult>;
  /** Undoes the last shared step and logs the outcome. */
  historyUndo(): Promise<HistoryResult>;
  /** Redoes the next shared step and logs the outcome. */
  historyRedo(): Promise<HistoryResult>;
  /** Marks the current stack position as saved (draft panels call this
   *  after a successful save of their in-memory commands). */
  historyMarkSaved(label?: string): void;
  /** Genel çıkış koruyucusu kaydeder; dönen işlev kaydı kaldırır. */
  registerGuard(guard: ExitGuard): () => void;
  /** Kayıtlı koruyucuları sırayla sorar. Hepsi izin verirse `true`.
   *  Koruyucu hata fırlatırsa (ya da reddederse) çıkış engellenmez
   *  yalnızca açık `false` cevabında engellenir
   *  (kullanıcı sonsuza dek kilitlenmesin). */
  consultGuards(reason: ExitReason, targetPanelId?: string): Promise<boolean>;
  /** Dışarıdan değiştiği saptanan açık editör dosyalarının yolları. Panel
   *  bu listeye giren yol için sessizce üzerine yazmak yerine engellemeden
   *  bildirim gösterir ("dosya dışarıdan değişti — yeniden yükle / kaldır").
   *  Veri kaybı koruması: bildirim kaldırılmadan/yok sayılmadan kayıt
   *  üzerine yazılmamalıdır (panel tarafı K maddesidir, bkz. store içi
   *  dış-değişiklik bölümü). */
  externalChangedPaths: string[];
  /** Yükleme/kayıt anındaki disk içeriğini sahip+ yol bazında başlangıç
   *  izi olarak kaydeder ve o yolun dış-değişiklik bayrağını kaldırır.
   *  Panel başarılı yüklemede ve başarılı kayıtta (kaydedilen içerikle)
   *  çağırmalıdır; panel kapanışında `unregisterFileBaselines` ile birlikte. */
  registerFileBaseline(owner: string, path: string, content: string): void;
  /** Sahibin tüm başlangıç izlerini kaldırır; artık izlenmeyen yolların
   *  dış-değişiklik bayrakları da düşer. Panel kapanışında çağrılmalıdır. */
  unregisterFileBaselines(owner: string): void;
  /** Bildirimi kaldırır ("kaldır"): son görülen disk izi yeni başlangıç
   *  yapılır; sonraki kayıt kullanıcının bilinçli seçimidir, sessiz
   *  üzerine yazma değildir. Disk yeniden değişirse bayrak geri gelir. */
  dismissExternalChange(path: string): void;
  /** Diski yeniden okur, tüm sahiplerin başlangıç izini tazeler, bayrağı
   *  kaldırır ve taze içeriği döndürür (panel modele döker). Okuma
   *  başarısızsa `null` döner, bayrak kalır. Kirli modelin atılıp
   *  atılmayacağına panel karar verir (kirli kaydı paneldedir). */
  reloadExternalFile(path: string): Promise<string | null>;
  /** Tek yoklama turunu hemen çalıştırır (panel kayıt öncesi sormak için
   *  çağırabilir). Tarayıcı modunda ve eşzamanlı çağrıda no-op'tur. */
  checkExternalChanges(): Promise<void>;
  /** Last photo opened in the bench (kept across mode switches). */
  photoPath: string | null;
  /** Enter the photo bench (optionally on a file). Code layout stays untouched. */
  openPhoto(path?: string): void;
  workspace: string | null;
  workspaceMode: WorkspaceMode;
  mod: ModSummary | null;
  diagnostics: Diagnostic[];
  checkState: CheckState;
  consoleLines: string[];
  jobLabel: string | null;
  activeJob: { id: string; label: string; stage: string | null } | null;
  cancelActiveJob(): Promise<void>;
  watchEnabled: boolean;
  setWatchEnabled(v: boolean): void;
  theme: StudioTheme;
  themePref: ThemePreference;
  selectedBlock: string | null;
  dock: DockviewApi | null;
  setDock(api: DockviewApi | null): void;
  setWorkspace(path: string | null): void;
  setMod(mod: ModSummary | null): void;
  setDiagnostics(d: Diagnostic[]): void;
  pushConsole(line: string): void;
  clearConsole(): void;
  setJobLabel(label: string | null): void;
  setTheme(t: ThemePreference): void;
  setSelectedBlock(label: string | null): void;
  openPanel(kind: PanelKind, opts?: OpenPanelOpts): void;
  openEditor(path: string, line?: number): void;
  openDecompileBlock(label: string): void;
  /** Pick a folder, set it as workspace, and (when it is a compiled mod)
   *  load its decompile output into the Decompile + Flow panels. */
  openFolderDialog(): Promise<void>;
  openFolder(path: string): Promise<void>;
  runCheck(): Promise<void>;
  runBuild(): Promise<void>;
  runDecompile(): Promise<void>;
}

const Ctx = createContext<StudioStore | null>(null);

/** Bottom-dock panels (Konsol/Sorunlar) come from the panel registry. Every
 *  other kind is a center panel: dockview's plain addPanel lands in the
 *  *active* group, so when the bottom group has focus a new editor used to
 *  open inside the slim bottom strip instead of the center. openPanel
 *  therefore always names a reference panel in the target area ("within" =
 *  a tab in that panel's group). */
const BOTTOM_KINDS = BOTTOM_PANEL_KINDS;
const BOTTOM_HEIGHT_KEY = "uw-bottom-panel-height";
const LAST_WORKSPACE_KEY = "uw-last-workspace";

export function readSavedBottomHeight(): number {
  try {
    const raw = Number(window.localStorage.getItem(BOTTOM_HEIGHT_KEY));
    if (Number.isFinite(raw) && raw >= 96 && raw <= 680) return Math.round(raw);
  } catch {
    /* ignore */
  }
  return 200;
}

export function saveBottomHeight(height: number): void {
  if (!Number.isFinite(height) || height < 96) return;
  const clamped = Math.max(96, Math.min(680, Math.round(height)));
  try {
    window.localStorage.setItem(BOTTOM_HEIGHT_KEY, String(clamped));
  } catch {
    /* ignore */
  }
}

export function readLastWorkspace(): string | null {
  try {
    const raw = window.localStorage.getItem(LAST_WORKSPACE_KEY);
    return raw && raw.trim() ? raw.trim() : null;
  } catch {
    return null;
  }
}

function basePanelId(id: string): string {
  return id.split(":")[0] ?? id;
}

export function useStudio(): StudioStore {
  const s = useContext(Ctx);
  if (!s) throw new Error("useStudio outside StoreProvider");
  return s;
}

export function StoreProvider({ children }: { children: React.ReactNode }) {
  const [workMode, setWorkModeState] = useState<WorkMode>("code");
  // workMode'un ref kopyası: kararlı (deps'siz) geri çağrıların güncel modu
  // okuması için. Tek yazarı aşağıdaki korumalı setWorkMode.
  const workModeRef = useRef<WorkMode>("code");
  // Kirli yol kaydı: sahip başına yollar + dışa açık birleşim listesi.
  const [dirtyPaths, setDirtyPathsState] = useState<string[]>([]);
  const dirtyByOwnerRef = useRef(new Map<string, string[]>());
  const guardsRef = useRef(new Set<ExitGuard>());
  // Dış-değişiklik kaydı: sahip başına yol → yükleme/kayıt anı parmak izi,
  // yol başına son görülen disk izi (kaldır eylemi için) ve dışa açık
  // birleşim listesi. Parmak izi kaynağı `readTextFile` içeriğidir: backend'de
  // stat/mtime komutu ve FileEntry'de boyut/zaman alanı yoktur (fotoğraf
  // paneli de aynı yüzden içerik karşılaştırır). Yoklama okumaları dosyanın
  // tamamını okur; backend sınırı 32 MB'tır. Kayıt sonrası yarış:
  // panel kayıttan hemen sonra registerFileBaseline çağırmazsa yoklayıcı
  // kısa süreli yanlış bayrak kaldırabilir — bu yüzden yoklama turu,
  // sırasında başlangıç izi değişmişse sonucunu çöpe atar (aşağıya bakın).
  const [externalChangedPaths, setExternalChangedPathsState] = useState<string[]>([]);
  const baselinesByOwnerRef = useRef(new Map<string, Map<string, string>>());
  const lastSeenDiskRef = useRef(new Map<string, string>());
  const baselineGenRef = useRef(0);
  const pollInFlightRef = useRef(false);
  const [photoPath, setPhotoPath] = useState<string | null>(null);
  const [workspace, setWorkspace] = useState<string | null>(null);
  const [workspaceMode, setWorkspaceMode] = useState<WorkspaceMode>(null);
  const [mod, setMod] = useState<ModSummary | null>(null);
  const [diagnostics, setDiagnostics] = useState<Diagnostic[]>([]);
  const [checkState, setCheckState] = useState<CheckState>({ status: "idle" });
  const [consoleLines, setConsoleLines] = useState<string[]>([]);
  const [jobLabel, setJobLabel] = useState<string | null>(null);
  const [activeJob, setActiveJob] = useState<{ id: string; label: string; stage: string | null } | null>(null);
  const [watchEnabled, setWatchEnabledState] = useState<boolean>(() => {
    try {
      return localStorage.getItem("uw-watch-enabled") === "1";
    } catch {
      return false;
    }
  });
  const setWatchEnabled = useCallback((v: boolean) => {
    setWatchEnabledState(v);
    try {
      localStorage.setItem("uw-watch-enabled", v ? "1" : "0");
    } catch {
      /* ignore */
    }
  }, []);
  const [themePref, setThemePrefState] = useState<ThemePreference>(() => {
    try {
      const v = localStorage.getItem("uw-theme");
      if (v === "light" || v === "warband" || v === "dark" || v === "system") return v;
      return "dark";
    } catch {
      return "dark";
    }
  });
  const [systemDark, setSystemDark] = useState<boolean>(() => {
    if (typeof window === "undefined" || !window.matchMedia) return true;
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  });
  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    setSystemDark(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  const theme: StudioTheme = themePref === "system" ? (systemDark ? "dark" : "light") : themePref;
  const setTheme = useCallback((t: ThemePreference) => {
    setThemePrefState(t);
    try {
      localStorage.setItem("uw-theme", t);
    } catch {
      /* gizlilik modu/disk: tema bu oturumda bellekten sürer */
    }
  }, []);
  const [selectedBlock, setSelectedBlock] = useState<string | null>(null);
  const [dock, setDock] = useState<DockviewApi | null>(null);
  const jobRef = useRef(false);
  // Sequence tokens: only the latest openFolder / runCheck may write its
  // result. Without these, a slow load for folder A (or an older check)
  // finishing after folder B was opened would overwrite B's mod/diagnostics.
  const folderSeqRef = useRef(0);
  const latestFolderRef = useRef("");
  const checkSeqRef = useRef(0);
  // Panel opens requested before the dock is ready (early clicks) are queued
  // and replayed once setDock lands, instead of silently vanishing.
  const pendingPanelsRef = useRef<Array<{ kind: PanelKind; opts?: OpenPanelOpts }>>([]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const setDirtyPaths = useCallback((owner: string, paths: string[]) => {
    const byOwner = dirtyByOwnerRef.current;
    if (paths.length === 0) byOwner.delete(owner);
    else byOwner.set(owner, [...new Set(paths)]);
    const union = [...new Set([...byOwner.values()].flat())];
    setDirtyPathsState((prev) =>
      prev.length === union.length && prev.every((p, i) => p === union[i]) ? prev : union,
    );
  }, []);

  const registerGuard = useCallback((guard: ExitGuard) => {
    guardsRef.current.add(guard);
    return () => {
      guardsRef.current.delete(guard);
    };
  }, []);

  const consultGuards = useCallback(async (reason: ExitReason, targetPanelId?: string): Promise<boolean> => {
    for (const g of guardsRef.current) {
      let ok = true;
      try {
        ok = await g(reason, targetPanelId);
      } catch {
        ok = true; // koruyucu hatası çıkışı sonsuza dek kilitlemesin
      }
      if (!ok) return false;
    }
    return true;
  }, []);

  const syncExternalChanged = useCallback((next: string[]) => {
    setExternalChangedPathsState((prev) =>
      prev.length === next.length && prev.every((p, i) => p === next[i]) ? prev : next,
    );
  }, []);

  const flattenBaselines = useCallback((): Map<string, string[]> => {
    const flat = new Map<string, string[]>();
    for (const byPath of baselinesByOwnerRef.current.values()) {
      for (const [path, fp] of byPath) {
        const list = flat.get(path);
        if (list) list.push(fp);
        else flat.set(path, [fp]);
      }
    }
    return flat;
  }, []);

  const registerFileBaseline = useCallback(
    (owner: string, path: string, content: string) => {
      const fp = fingerprintText(content);
      let byPath = baselinesByOwnerRef.current.get(owner);
      if (!byPath) {
        byPath = new Map();
        baselinesByOwnerRef.current.set(owner, byPath);
      }
      byPath.set(path, fp);
      lastSeenDiskRef.current.set(path, fp);
      baselineGenRef.current++;
      setExternalChangedPathsState((prev) =>
        prev.includes(path) ? prev.filter((p) => p !== path) : prev,
      );
    },
    [],
  );

  const unregisterFileBaselines = useCallback(
    (owner: string) => {
      if (!baselinesByOwnerRef.current.delete(owner)) return;
      baselineGenRef.current++;
      const watched = new Set<string>();
      for (const byPath of baselinesByOwnerRef.current.values()) {
        for (const path of byPath.keys()) watched.add(path);
      }
      setExternalChangedPathsState((prev) => {
        const next = prev.filter((p) => watched.has(p));
        return next.length === prev.length ? prev : next;
      });
    },
    [],
  );

  const dismissExternalChange = useCallback(
    (path: string) => {
      // Son görülen disk izi yeni başlangıç olur; bilinmiyorsa (tur
      // tamamlanmadan kaldırıldıysa) yalnız bayrak düşer ve sonraki tur
      // dürüstçe yeniden bayraklar.
      const seen = lastSeenDiskRef.current.get(path);
      if (seen !== undefined) {
        for (const byPath of baselinesByOwnerRef.current.values()) {
          if (byPath.has(path)) byPath.set(path, seen);
        }
        baselineGenRef.current++;
      }
      setExternalChangedPathsState((prev) =>
        prev.includes(path) ? prev.filter((p) => p !== path) : prev,
      );
    },
    [],
  );

  const checkExternalChanges = useCallback(async () => {
    if (!inTauri || pollInFlightRef.current) return;
    const snapshot = flattenBaselines();
    if (snapshot.size === 0) {
      syncExternalChanged([]);
      return;
    }
    pollInFlightRef.current = true;
    const gen = baselineGenRef.current;
    try {
      const currents = new Map<string, string | null>();
      for (const path of snapshot.keys()) {
        try {
          const text = await api.readTextFile(path);
          currents.set(path, fingerprintText(text));
        } catch (e) {
          // Dosya yoksa dış değişikliktir; kilit/yarım yazım gibi geçici
          // hatalarda bu tur atlanır, sonraki tur tekrar denenir.
          if (classifyReadFailure(String(e)) === "missing") currents.set(path, null);
        }
      }
      // Yoklama sürerken panel kayıt/yükleme/kaldırma yaptıysa bu turun
      // anlık görüntüsü bayattır: sonuç çöpe atılır, sonraki tur taze başlar.
      if (baselineGenRef.current !== gen) return;
      for (const [path, fp] of currents) {
        lastSeenDiskRef.current.set(path, fp ?? MISSING_FILE_FINGERPRINT);
      }
      syncExternalChanged(changedPathsFromPoll(flattenBaselines(), currents));
    } finally {
      pollInFlightRef.current = false;
    }
  }, [flattenBaselines, syncExternalChanged]);

  // İzlenen dosya varken yoklama: Aralık + odak/görünürlük (fotoğraf paneli
  // deseni; metin dosyaları bütün okunduğu için aralık daha seyrektir).
  // Hiç başlangıç izi yokken turlar boşuna disk okumaz.
  useEffect(() => {
    if (!inTauri) return;
    const tick = () => {
      if (document.visibilityState === "hidden") return;
      if (baselinesByOwnerRef.current.size === 0) return;
      void checkExternalChanges();
    };
    const id = window.setInterval(tick, 5000);
    const onVisible = () => {
      if (document.visibilityState === "visible") tick();
    };
    const onFocus = () => tick();
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(id);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", onFocus);
    };
  }, [checkExternalChanges]);

  // Korumalı mod geçişi: fotoğraf tezgâhından koda dönerken kayıtlı
  // koruyucular (photo-exit) sorulur; biri reddederse mod değişmez.
  // Fotoğraf paneli onayını bu koruyucu üzerinden gösterir ve kendi
  // "koda dön" düğmeleri de yalnız setWorkMode çağırır — çift onay
  // olmaması için çağıranlar ayrıca consultGuards sormaz.
  const setWorkMode = useCallback(async (m: WorkMode) => {
    const from = workModeRef.current;
    if (from === "photo" && m === "code") {
      for (const g of guardsRef.current) {
        let ok = true;
        try {
          ok = await g("photo-exit");
        } catch {
          ok = true;
        }
        if (!ok) return;
      }
      // A newer transition may have won while an async guard was asking.
      if (workModeRef.current !== "photo") return;
    }
    workModeRef.current = m;
    setWorkModeState(m);
  }, []);

  const pushConsole = useCallback((line: string) => {
    setConsoleLines((prev) => {
      const next = [...prev, line];
      return next.length > 4000 ? next.slice(next.length - 4000) : next;
    });
  }, []);
  const clearConsole = useCallback(() => setConsoleLines([]), []);

  // Shared undo/redo stack (S28): one manager per opened workspace. Switching
  // folders creates a fresh manager and disposes the old one so commands
  // captured for the old folder can never write into it after the switch.
  const historyKey = workspace ?? "";
  const history = useMemo(
    () => new HistoryManager({ workspaceKey: historyKey }),
    [historyKey],
  );
  const [historyState, setHistoryState] = useState<HistorySnapshot>(() => history.getState());
  const prevHistoryRef = useRef<HistoryManager | null>(null);
  useEffect(() => {
    const prev = prevHistoryRef.current;
    if (prev && prev !== history) prev.dispose();
    prevHistoryRef.current = history;
    setHistoryState(history.getState());
    return history.subscribe((event) => setHistoryState(event.state));
  }, [history]);
  const liveHistoryState =
    historyState.workspaceKey === historyKey ? historyState : history.getState();
  const historyExecute = useCallback(
    async (command: HistoryCommand, options?: ExecuteOptions): Promise<HistoryResult> => {
      const result = await history.execute(command, options);
      if (!result.ok && result.error) pushConsole(`✖ ${result.error.message}`);
      return result;
    },
    [history, pushConsole],
  );
  const historyUndo = useCallback(async (): Promise<HistoryResult> => {
    const result = await history.undo();
    if (result.ok && result.performed) {
      pushConsole(`↶ Geri alındı: ${result.label ?? "adım"}`);
    } else if (!result.ok) {
      pushConsole(`✖ Geri alınamadı: ${result.error?.message ?? "bilinmeyen hata"}`);
    }
    return result;
  }, [history, pushConsole]);
  const historyRedo = useCallback(async (): Promise<HistoryResult> => {
    const result = await history.redo();
    if (result.ok && result.performed) {
      pushConsole(`↷ Yinelendi: ${result.label ?? "adım"}`);
    } else if (!result.ok) {
      pushConsole(`✖ Yinelenemedi: ${result.error?.message ?? "bilinmeyen hata"}`);
    }
    return result;
  }, [history, pushConsole]);
  const historyMarkSaved = useCallback(
    (label?: string) => {
      history.markSaved(label);
    },
    [history],
  );

  const reloadExternalFile = useCallback(
    async (path: string): Promise<string | null> => {
      if (!inTauri) return null;
      let text: string;
      try {
        text = await api.readTextFile(path);
      } catch (e) {
        if (classifyReadFailure(String(e)) === "missing") {
          lastSeenDiskRef.current.set(path, MISSING_FILE_FINGERPRINT);
        }
        pushConsole(`Dosya dışarıdan yeniden yüklenemedi: ${String(e)}`);
        return null;
      }
      const fp = fingerprintText(text);
      for (const byPath of baselinesByOwnerRef.current.values()) {
        if (byPath.has(path)) byPath.set(path, fp);
      }
      lastSeenDiskRef.current.set(path, fp);
      baselineGenRef.current++;
      setExternalChangedPathsState((prev) =>
        prev.includes(path) ? prev.filter((p) => p !== path) : prev,
      );
      return text;
    },
    [pushConsole],
  );

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let unlistenJob: (() => void) | undefined;
    // StrictMode: cleanup can run before onLog's promise resolves. Without
    // the flag the late listener would leak and double every log line.
    let cancelled = false;
    api
      .onLog(pushConsole)
      .then((u) => {
        if (cancelled) u();
        else unlisten = u;
      })
      .catch((e) => {
        if (!cancelled) pushConsole(`✖ İş çıktısı dinleyicisi kurulamadı (komut çıktıları görünmeyebilir): ${String(e)}`);
      });
    api
      .onJobEvent((ev) => {
        if (ev.kind === "started") {
          setActiveJob({ id: ev.jobId, label: ev.label, stage: ev.stage });
        } else if (ev.kind === "stage") {
          setActiveJob((prev) =>
            prev && prev.id === ev.jobId
              ? { ...prev, stage: ev.stage ?? prev.stage }
              : { id: ev.jobId, label: ev.label, stage: ev.stage },
          );
        } else if (ev.kind === "finished" || ev.kind === "cancelled") {
          setActiveJob((prev) => (prev && prev.id === ev.jobId ? null : prev));
        }
      })
      .then((u) => {
        if (cancelled) u();
        else unlistenJob = u;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
      unlistenJob?.();
    };
  }, [pushConsole]);

  const cancelActiveJob = useCallback(async () => {
    if (!inTauri || !activeJob) return;
    try {
      const ok = await api.cancelJob(activeJob.id);
      if (ok) pushConsole(`■ İş iptal istendi: ${activeJob.label}`);
    } catch (e) {
      pushConsole(`✖ İş iptal edilemedi: ${String(e)}`);
    }
  }, [activeJob, pushConsole]);

  const openPhoto = useCallback(
    (path?: string) => {
      if (path) setPhotoPath(path);
      void setWorkMode("photo");
    },
    [setWorkMode],
  );

  // Actual dock operation; requires a live dock handle (see the queuing
  // wrapper below, which is what callers use).
  const openPanelInDock = useCallback(
    (kind: PanelKind, opts?: OpenPanelOpts) => {
      if (!dock) return;
      const id = opts?.id ?? kind;
      const applyParams = (panel: NonNullable<ReturnType<DockviewApi["getPanel"]>>) => {
        if (!opts?.params) return;
        try {
          panel.api.updateParameters(opts.params);
        } catch {
          /* dockview <4 setParameters best-effort */
        }
      };
      let existing: ReturnType<DockviewApi["getPanel"]>;
      try {
        existing = dock.getPanel(id);
      } catch {
        existing = undefined; // stale dock handle (unmounted DockviewReact)
        return;
      }
      if (existing) {
        existing.focus();
        applyParams(existing);
        return;
      }

      // Target the right dock area explicitly — a plain addPanel would open
      // a tab in whichever group is active (the bottom strip when Konsol /
      // Sorunlar has focus). "within" a center reference panel puts the new
      // tab in the center group; "right" would instead split off a new
      // column on every open, so it is deliberately not used here.
      const isBottom = BOTTOM_KINDS.has(kind);
      let panels: NonNullable<ReturnType<DockviewApi["getPanel"]>>[] = [];
      try {
        panels = (dock.panels ?? []).filter(Boolean);
      } catch {
        panels = [];
      }
      const bottomGroupIds = new Set<string>();
      for (const p of panels) {
        if (BOTTOM_KINDS.has(basePanelId(p.id))) {
          const gid = p.api?.group?.id;
          if (gid) bottomGroupIds.add(gid);
        }
      }
      const inBottomGroup = (p: (typeof panels)[number]) => {
        if (BOTTOM_KINDS.has(basePanelId(p.id))) return true;
        const gid = p.api?.group?.id;
        return gid != null && bottomGroupIds.has(gid);
      };
      const centerRef =
        CENTER_PANEL_ORDER.map((pref) => panels.find((p) => basePanelId(p.id) === pref && !inBottomGroup(p))).find(Boolean) ??
        panels.find((p) => !inBottomGroup(p));
      const bottomRef = panels.find((p) => BOTTOM_KINDS.has(basePanelId(p.id)));

      const position = isBottom
        ? bottomRef
          ? { direction: "within" as const, referencePanel: bottomRef }
          : centerRef
            ? { direction: "below" as const, referencePanel: centerRef }
            : undefined
        : centerRef
          ? { direction: "within" as const, referencePanel: centerRef }
          : undefined;

      const openingNewBottomSplit = isBottom && !bottomRef && !!centerRef;
      const savedBottomH = openingNewBottomSplit ? readSavedBottomHeight() : undefined;
      try {
        const added = dock.addPanel({
          id,
          component: kind,
          title: opts?.title ?? panelTitle(kind),
          params: opts?.params ?? {},
          ...(position ? { position } : {}),
          ...(savedBottomH ? { initialHeight: savedBottomH } : {}),
        });
        if (savedBottomH && added?.group?.api?.setSize) {
          requestAnimationFrame(() => {
            try {
              added.group.api.setSize({ height: savedBottomH });
            } catch {
              /* best effort */
            }
          });
        }
      } catch {
        // Reference went stale between lookup and add (double-mount / rapid
        // open+close): focus the panel if it now exists, else plain add.
        const raced = (() => {
          try {
            return dock.getPanel(id);
          } catch {
            return undefined;
          }
        })();
        if (raced) {
          raced.focus();
          applyParams(raced);
          return;
        }
        try {
          dock.addPanel({
            id,
            component: kind,
            title: opts?.title ?? panelTitle(kind),
            params: opts?.params ?? {},
          });
        } catch {
          /* dock gone — a later openPanel call can retry */
        }
      }
    },
    [dock],
  );

  const openPanel = useCallback(
    (kind: PanelKind, opts?: OpenPanelOpts) => {
      // Fotoğraf tezgâhındayken kod paneli açmak tezgâhtan çıkıştır:
      // setWorkMode photo-exit koruyucularını tek kez sorar. Reddedilirse
      // mod photo kalır; panel açılmaz ve tezgâhta kalınır (kaydedilmemiş
      // fotoğraf işi silinmez). Ayrıca consultGuards sormak çift onay olurdu.
      // Koruyucular asenkron onay sorabildiği için çıkış beklemelidir; bu
      // yüzeyi senkron tutmak için akış burada fire-and-forget async koşar.
      void (async () => {
        await setWorkMode("code");
        if (workModeRef.current === "photo") return;
        if (!dock) {
          // Dock not mounted yet: queue the open so the click is not lost;
          // the drain effect below replays it once setDock arrives.
          pendingPanelsRef.current.push({ kind, opts });
          return;
        }
        openPanelInDock(kind, opts);
      })();
    },
    [dock, openPanelInDock, setWorkMode],
  );

  useEffect(() => {
    if (!dock) return;
    const queued = pendingPanelsRef.current;
    if (queued.length === 0) return;
    pendingPanelsRef.current = [];
    for (const q of queued) openPanelInDock(q.kind, q.opts);
  }, [dock, openPanelInDock]);

  const openEditor = useCallback(
    (path: string, line?: number) => {
      openPanel("editor", {
        id: `editor:${path}`,
        title: path.split(/[\\/]/).pop() ?? path,
        params: { path, line },
      });
    },
    [openPanel],
  );

  const openDecompileBlock = useCallback(
    (label: string) => {
      // Store first so the panel (already open or just opened) picks it up.
      setSelectedBlock(label);
    },
    [openPanel],
  );

  const runJobWrapped = useCallback(
    async (label: string, args: string[], cwd?: string): Promise<boolean> => {
      if (!inTauri) {
        pushConsole(`(${label}) Tarayıcı modunda komutlar çalışmaz — masaüstü uygulamasında açın.`);
        return false;
      }
      if (jobRef.current) {
        pushConsole("Zaten bir iş çalışıyor; bitmesini bekleyin.");
        return false;
      }
      jobRef.current = true;
      setJobLabel(label);
      pushConsole(`▶ ${label}: uw ${args.join(" ")}`);
      try {
        const code = await api.runJob(args, cwd);
        pushConsole(code === 0 ? `✔ ${label} bitti` : `✖ ${label} bitti (çıkış ${code})`);
        return code === 0;
      } catch (e) {
        pushConsole(`✖ ${label} başlatılamadı: ${String(e)}`);
        return false;
      } finally {
        jobRef.current = false;
        setJobLabel(null);
      }
    },
    [pushConsole],
  );

  const openFolder = useCallback(
    async (path: string) => {
      const seq = ++folderSeqRef.current;
      latestFolderRef.current = path;
      setWorkspace(path);
      // Yetkili "son açılanlar" kaydı burada: panel kapalıyken açılan ve
      // hemen yerini yenisine bırakan klasör de buraya yazılır (panelin
      // workspace useEffect'ine bağımlı değil). Kurallar paneldekiyle
      // aynı tek kaynaktan (`rememberRecentFolder`): normalize + dedup,
      // en yeni başta, en çok 5, bozuk kayıt → boş liste.
      rememberRecentFolder(path);
      try {
        window.localStorage.setItem(LAST_WORKSPACE_KEY, path);
      } catch {
        /* ignore */
      }
      setMod(null);
      setWorkspaceMode(null);
      setDiagnostics([]);
      setCheckState({ status: "idle" });
      setSelectedBlock(null);
      if (!inTauri) {
        pushConsole("Klasör açıldı; decompile çıktısı yalnızca masaüstü uygulamasında yüklenir — masaüstü uygulamasında açın.");
        return;
      }
      // Classify the folder by its root files so the entire Studio knows whether
      // this is an editable UW project, a read-only decompile, or a compiled mod.
      let detectedMode: WorkspaceMode = "plain";
      try {
        const listed = await api.listFiles(path);
        if (folderSeqRef.current !== seq) return;
        const rootNames = new Set<string>();
        for (const e of listed.entries) {
          const clean = e.rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
          const parts = clean.split("/");
          if (parts.length === 1 && parts[0]) rootNames.add(parts[0].toLowerCase());
        }
        if (rootNames.has("uw.toml") || rootNames.has("main.uw")) {
          detectedMode = "uw";
        } else if (rootNames.has("rawops.json") || rootNames.has(".decompile")) {
          detectedMode = "decompile";
        } else if (rootNames.has("module.ini") && (rootNames.has("scripts.txt") || rootNames.has("troops.txt"))) {
          detectedMode = "compiled";
        }
      } catch {
        detectedMode = "plain";
      }
      if (folderSeqRef.current !== seq) return;
      setWorkspaceMode(detectedMode);
      try {
        const summary = await api.loadMod(path);
        if (folderSeqRef.current !== seq) {
          const winner = latestFolderRef.current;
          if (winner && winner !== path) {
            void api.loadMod(winner).catch(() => undefined);
          }
          return;
        }
        if (summary.blockCount === 0 && summary.recordCount === 0) {
          pushConsole(detectedMode === "uw" ? `Proje açıldı: ${path}` : `Klasör açıldı: ${path}`);
          return;
        }
        setMod(summary);
        if (detectedMode !== "uw") {
          setWorkspaceMode("decompile");
        }
        pushConsole(
          `Decompile çıktısı yüklendi: ${summary.blockCount} blok, ${summary.recordCount} kayıt`,
        );
      } catch (e) {
        if (folderSeqRef.current !== seq) return;
        const message = e instanceof Error ? e.message : String(e);
        const permissionDenied =
          /access is denied|permission denied|os error 5\b|os error 13\b/i.test(message);
        const isMissingOutput =
          !permissionDenied &&
          /rawops\.json/.test(message) &&
          (/no such file|cannot find|os error 2\b/i.test(message) ||
            /run `uw decompile/i.test(message));
        if (isMissingOutput) {
          pushConsole(detectedMode === "uw" ? `Proje açıldı: ${path}` : `Klasör açıldı: ${path}`);
        } else {
          pushConsole(`✖ Decompile çıktısı yüklenemedi: ${message}`);
          openPanel("console", { title: "Konsol" });
        }
      }
    },
    [openPanel, pushConsole],
  );

  const openFolderDialog = useCallback(async () => {
    if (!inTauri) {
      pushConsole("Klasör seçimi masaüstü uygulamasında çalışır — masaüstü uygulamasında açın.");
      return;
    }
    const picked = await dialogs.pickFolder();
    if (picked) await openFolder(picked);
  }, [openFolder, pushConsole]);

  const runCheck = useCallback(async () => {
    if (!workspace) {
      const message = "Önce bir klasör açın (kontrol için proje kökü gerekir).";
      setCheckState({ status: "failed", message });
      pushConsole(message);
      return;
    }
    openPanel("problems", { title: "Sorunlar" });
    if (!inTauri) {
      const message = "Kontrol tarayıcı modunda çalışmaz — masaüstü uygulamasında açın.";
      setCheckState({ status: "failed", message });
      pushConsole(message);
      return;
    }
    const seq = ++checkSeqRef.current;
    const folderSeq = folderSeqRef.current;
    const root = workspace;
    // Mark running before clearing, so the empty list that follows can
    // never be misread as a clean result.
    setCheckState({ status: "running" });
    setDiagnostics([]);
    try {
      const diags = await api.runCheck(root);
      // Discard if a newer check started, or the user switched folder while
      // this check was running — its diagnostics belong to the old root.
      if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
      setDiagnostics(diags);
      // Finished: the panel lists any findings and only calls an empty
      // result "temiz".
      setCheckState({ status: "clean" });
      pushConsole(`Kontrol bitti: ${diags.length} sorun`);
    } catch (e) {
      if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
      const message = String(e);
      setCheckState({ status: "failed", message });
      pushConsole(`Kontrol başlatılamadı: ${message}`);
    }
  }, [workspace, openPanel, pushConsole]);

  // Watch mode: when enabled, run a quiet background `uw check` (900ms debounce)
  // whenever a `.uw` file is saved, updating diagnostics & status bar without stealing focus.
  useEffect(() => {
    if (!inTauri || !watchEnabled || !workspace) return;
    let timer: number | null = null;
    const onSaved = () => {
      if (timer !== null) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const seq = ++checkSeqRef.current;
        const folderSeq = folderSeqRef.current;
        const root = workspace;
        setCheckState({ status: "running" });
        void api
          .runCheck(root)
          .then((diags) => {
            if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
            setDiagnostics(diags);
            setCheckState({ status: "clean" });
          })
          .catch((e) => {
            if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
            setCheckState({ status: "failed", message: String(e) });
          });
      }, 900);
    };
    window.addEventListener("uw-file-saved", onSaved);
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      window.removeEventListener("uw-file-saved", onSaved);
    };
  }, [watchEnabled, workspace]);

  const runBuild = useCallback(async () => {
    if (!workspace) {
      pushConsole("Önce bir klasör açın.");
      return;
    }
    openPanel("console", { title: "Konsol" });
    await runJobWrapped("Derle", ["build", workspace], workspace);
  }, [workspace, openPanel, runJobWrapped, pushConsole]);

  const runDecompile = useCallback(async () => {
    if (!workspace) {
      pushConsole("Önce bir klasör açın.");
      return;
    }
    openPanel("console");
    const root = workspace;
    const folderSeq = folderSeqRef.current;
    const ok = await runJobWrapped("Decompile", ["decompile", root], root);
    // Only reload on a successful run, and only if the user has not opened
    // another folder meanwhile — otherwise (earlier behaviour) a rejected /
    // failed job still "reloaded" stale output, and a mid-job folder
    // switch got reverted to the folder the job started on.
    if (ok && inTauri && folderSeqRef.current === folderSeq) await openFolder(root);
  }, [workspace, openPanel, runJobWrapped, pushConsole, openFolder]);

  const value = useMemo<StudioStore>(
    () => ({
      workMode,
      setWorkMode,
      dirtyPaths,
      setDirtyPaths,
      history,
      historyState: liveHistoryState,
      historyExecute,
      historyUndo,
      historyRedo,
      historyMarkSaved,
      registerGuard,
      consultGuards,
      externalChangedPaths,
      registerFileBaseline,
      unregisterFileBaselines,
      dismissExternalChange,
      reloadExternalFile,
      checkExternalChanges,
      photoPath,
      openPhoto,
      workspace,
      workspaceMode,
      mod,
      diagnostics,
      checkState,
      consoleLines,
      jobLabel,
      activeJob,
      cancelActiveJob,
      watchEnabled,
      setWatchEnabled,
      theme,
      themePref,
      selectedBlock,
      dock,
      setDock,
      setWorkspace,
      setMod,
      setDiagnostics,
      pushConsole,
      clearConsole,
      setJobLabel,
      setTheme,
      setSelectedBlock,
      openPanel,
      openEditor,
      openDecompileBlock,
      openFolderDialog,
      openFolder,
      runCheck,
      runBuild,
      runDecompile,
    }),
    [
      workMode,
      dirtyPaths,
      setDirtyPaths,
      history,
      liveHistoryState,
      historyExecute,
      historyUndo,
      historyRedo,
      historyMarkSaved,
      registerGuard,
      consultGuards,
      externalChangedPaths,
      registerFileBaseline,
      unregisterFileBaselines,
      dismissExternalChange,
      reloadExternalFile,
      checkExternalChanges,
      photoPath,
      openPhoto,
      workspace,
      workspaceMode,
      mod,
      diagnostics,
      checkState,
      consoleLines,
      jobLabel,
      activeJob,
      cancelActiveJob,
      watchEnabled,
      setWatchEnabled,
      theme,
      themePref,
      selectedBlock,
      dock,
      pushConsole,
      clearConsole,
      openPanel,
      openEditor,
      openDecompileBlock,
      openFolderDialog,
      openFolder,
      runCheck,
      runBuild,
      runDecompile,
    ],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
