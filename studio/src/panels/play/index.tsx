// Play paneli ("Oyna"): oyunu detached başlatır, rgl_log'u canlı izler.
//
// - Exe yolu localStorage'da saklanır ("uw-play-exe"); boşsa başlatma düğmesi pasif.
// - Modül adı varsayılanı çalışma klasörünün (store.workspace) son parçasıdır;
//   kullanıcı elle düzenlerse artık otomatik dolmaz (aynı kural argüman ve log
//   yolu için de geçerli: `-mod <modül>` ve exe'nin yanındaki rgl_log.txt).
// - Büyük düğmeden önce bir kontrol listesi görünür (exe / Modules/<mod> /
//   module.ini). Modül kurulu değil ama açık klasör bir UW projesi ise
//   "Derleyip kur" adım adım anlatır ve `uw build`'i (store.runBuild) çalıştırır;
//   build çıktıyı oyunun Modules klasörü altına kendi kurar.
// - Listenin en üstündeki "Kontrol:" satırı son `uw check` sonucunun özetidir
//   (store.diagnostics + checkState; yalnız okunur). Bu preflight build/check
//   çalıştırmaz — build yalnız açık "Derleyip kur" düğmesiyle çalışır — o yüzden
//   özet başlatmayı ne engeller ne de kendiliğinden yeni kontrol başlatır;
//   satıra tıklamak Sorunlar panelini açar.
// - Log: api.readLogTail(logPath, 300) — 1,5 saniyede bir yoklanır, yalnız son
//   çalıştırmanın satırları gösterilir (açılış işareti: "Starting new log file."),
//   satırlar mono 12px, otomatik kaydırılır. error/assert/failed kırmızı,
//   warning/script sarı vurgulanır; yoksa normal metin rengi. Başlık çubuğunda
//   "Otomatik kaydır" anahtarı alta yapışmayı açıp kapatır; "Günlüğü kopyala"
//   yalnız güncel çalıştırmanın satırlarını panoya alır.

import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, ArrowDownToLine, Check, Copy, FolderOpen, Hammer, Play, Radio, RefreshCw, Terminal } from "lucide-react";
import { api, dialogs, inTauri, severityOf } from "../../api";
import { useStudio } from "../../store";

const EXE_KEY = "uw-play-exe";
const DEFAULT_EXE_PLACEHOLDER =
  "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband\\mb_warband.exe";
const LOG_MISSING = "log bulunamadı — oyun bir kez açılınca oluşur";
const LOG_LINES = 300;
const POLL_MS = 1500;

const monoFont = "'Cascadia Code', Consolas, monospace";

function loadStoredExe(): string {
  try {
    return window.localStorage?.getItem(EXE_KEY) ?? "";
  } catch {
    // Erişim bile fırlatabilir (gizlilik/WebView kısıtı) — sessizce boş say.
    return "";
  }
}

/** false dönerse yol kalıcılaşamadı; çağıran kullanıcıya bir kez söyler. */
function storeExePath(value: string): boolean {
  try {
    const ls = window.localStorage;
    if (!ls) return false;
    ls.setItem(EXE_KEY, value);
    return true;
  } catch {
    return false;
  }
}

/**
 * Tırnak-duyarlı argüman ayırıcı: `"iki kelime"` / `'tek kelime'` tek argüman
 * kalır; çift tırnak içinde `\"` ve `\\` kaçar, tırnaksız `\` (Windows yolu)
 * aynen korunur. Kapanmamış tırnak hata döner (sessizce yanlış başlatma yok).
 */
function splitArgs(input: string): { args: string[]; error: string | null } {
  const args: string[] = [];
  let cur = "";
  let hasToken = false;
  let quote: '"' | "'" | null = null;
  for (let i = 0; i < input.length; i++) {
    const ch = input[i];
    if (quote === '"') {
      if (ch === "\\" && (input[i + 1] === '"' || input[i + 1] === "\\")) {
        cur += input[i + 1];
        i++;
      } else if (ch === '"') {
        quote = null;
      } else {
        cur += ch;
      }
      continue;
    }
    if (quote === "'") {
      if (ch === "'") quote = null;
      else cur += ch;
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
      hasToken = true;
    } else if (ch === "\\" && input[i + 1] === '"') {
      cur += '"';
      hasToken = true;
      i++;
    } else if (/\s/.test(ch)) {
      if (hasToken) {
        args.push(cur);
        cur = "";
        hasToken = false;
      }
    } else {
      cur += ch;
      hasToken = true;
    }
  }
  if (quote !== null) {
    return { args: [], error: "Kapatılmamış tırnak var — argümanları kontrol edin." };
  }
  if (hasToken) args.push(cur);
  return { args, error: null };
}

/** Gösterim için argümanı gerekirse tırnakla (boşluk/tırnak/backslash-sonu). */
function quoteArg(arg: string): string {
  if (arg.length > 0 && !/[\s"]/.test(arg) && !arg.endsWith("\\")) return arg;
  const escaped = arg.replace(/"/g, '\\"').replace(/\\($)/, "\\\\$1");
  return `"${escaped}"`;
}

/** Yolun son parçası (örn. "C:\…\Modum" -> "Modum"). */
function baseName(path: string | null | undefined): string {
  if (!path) return "";
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  return parts[parts.length - 1] ?? "";
}

/** Exe'nin yanındaki rgl_log.txt (aynı ayracı korur); exe boşsa boş döner. */
function siblingLogPath(exe: string): string {
  const trimmed = exe.trim();
  if (!trimmed) return "";
  const idx = Math.max(trimmed.lastIndexOf("\\"), trimmed.lastIndexOf("/"));
  if (idx < 0) return "rgl_log.txt";
  return `${trimmed.slice(0, idx)}${trimmed[idx]}rgl_log.txt`;
}

/** Yolun geçtiği klasör (son ayraca kadarki kısım); klasör yoksa "". */
function dirNameOf(path: string): string {
  const trimmed = path.trim();
  const idx = Math.max(trimmed.lastIndexOf("\\"), trimmed.lastIndexOf("/"));
  return idx < 0 ? "" : trimmed.slice(0, idx);
}

/** Dir + parçaları, dir'in kendi ayracını koruyarak birleştirir. */
function joinPath(dir: string, ...parts: string[]): string {
  if (!dir) return parts.join("\\");
  const sep = dir.includes("\\") ? "\\" : "/";
  const base = dir.replace(/[\\/]+$/, "");
  return [base, ...parts].join(sep);
}

/**
 * Son çalıştırmanın ilk satırı: oyunun gerçek açılış işareti
 * "Starting new log file." (1.174 günlüğünde ilk satır) ya da eski
 * "Opening log file" biçimi. İşaret kuyruktan düşmüşse sürüm satırı
 * ("Version: 1.174") yedek sayılır; hiçbiri yoksa kuyruğun tamamı günceldir.
 */
function currentRunStart(lines: string[]): number {
  let start = -1;
  let versionStart = -1;
  for (let i = 0; i < lines.length; i++) {
    const lower = lines[i].toLowerCase();
    if (lower.includes("starting new log file") || lower.includes("opening log file")) {
      start = i;
    } else if (/^\s*version\s*:/.test(lower)) {
      versionStart = i;
    }
  }
  if (start >= 0) return start;
  return versionStart >= 0 ? versionStart : 0;
}

interface LogDiagnosis {
  title: string;
  body: string;
  evidence: string;
}

/**
 * Bilinen ölümcül desenler için sade Türkçe açıklama; desen tutmazsa null
 * (bilinmeyene kutu uydurulmuyor). Öncelik: açılamayan dosya, modül hatası,
 * eksik dosya.
 */
function diagnoseLog(lines: string[]): LogDiagnosis | null {
  const find = (pred: (lower: string) => boolean): string | null => {
    for (const line of lines) {
      if (pred(line.toLowerCase())) return line.trim();
    }
    return null;
  };
  const evidence = (line: string) =>
    line.length > 180 ? `${line.slice(0, 180)}…` : line;

  const unopenable = find(
    (l) =>
      l.includes("unable to open") ||
      l.includes("cannot open") ||
      l.includes("can't open") ||
      l.includes("failed to open"),
  );
  if (unopenable) {
    return {
      title: "Bir oyun dosyası açılamadı",
      body: "Oyunun beklediği bir dosya bulunamadı ya da okunamadı. Önce yukarıdaki kontrol listesinde modül klasörü ve module.ini'nin ✓ olduğunu kontrol edin; eksikse projeyi yeniden derleyip kurun.",
      evidence: evidence(unopenable),
    };
  }
  const moduleProblem = find(
    (l) =>
      l.includes("module") &&
      (l.includes("not found") ||
        l.includes("failed") ||
        l.includes("cannot") ||
        l.includes("can't") ||
        l.includes("no such")),
  );
  if (moduleProblem) {
    return {
      title: "Seçilen modül bulunamadı ya da yüklenemedi",
      body: "Modül adı kutusundaki adın, oyunun Modules klasöründeki klasör adıyla bire bir aynı olduğunu kontrol edin (örn. Native). Ad doğruysa modül klasöründe module.ini'nin bulunduğunu kontrol edin.",
      evidence: evidence(moduleProblem),
    };
  }
  const missing = find(
    (l) =>
      l.includes("file not found") ||
      l.includes("missing file") ||
      (l.includes("not found") &&
        (l.includes(".txt") || l.includes(".ini") || l.includes(".csv") || l.includes(".xml"))),
  );
  if (missing) {
    return {
      title: "Bir oyun dosyası eksik görünüyor",
      body: "Eksik dosya genelde yarım kalmış bir kurulumdan olur. Projeyi yeniden derleyip kurmayı deneyin; sorun sürerse aşağıdaki günlük satırına bakın.",
      evidence: evidence(missing),
    };
  }
  return null;
}

/** Clipboard write with a fallback for WebViews where the async Clipboard
 *  API rejects (permission/focus): select a temporary textarea and copy via
 *  execCommand. Throws only when both paths fail. (Konsol/Atlas deseni.) */
async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch {
      /* fall through to the textarea path */
    }
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.top = "0";
  ta.style.left = "0";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  const prevFocus = document.activeElement as HTMLElement | null;
  let ok = false;
  try {
    ta.select();
    ta.setSelectionRange(0, text.length);
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  } finally {
    ta.remove();
    prevFocus?.focus?.();
  }
  if (!ok) throw new Error("pano kullanılamıyor");
}

const labelStyle: CSSProperties = {
  display: "block",
  fontSize: 12,
  fontWeight: 500,
  color: "var(--muted)",
  marginBottom: 4,
};

const inputStyle: CSSProperties = {
  width: "100%",
  flex: 1,
  minWidth: 0,
  height: 30,
  padding: "0 10px",
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 6,
  color: "var(--text)",
  fontSize: 13,
};

const secondaryBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 26,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function lineStyle(line: string): CSSProperties {
  const lower = line.toLowerCase();
  const base: CSSProperties = {
    fontFamily: monoFont,
    fontSize: 12,
    lineHeight: 1.55,
    color: "var(--text)",
    whiteSpace: "pre-wrap",
    wordBreak: "break-word",
    padding: "0 2px",
  };
  if (lower.includes("rgl_post_warning_line") || lower.includes("warning")) {
    return {
      ...base,
      color: "var(--warning)",
      background: "color-mix(in srgb, var(--warning) 10%, transparent)",
    };
  }
  if (
    lower.includes("error") ||
    lower.includes("assert") ||
    lower.includes("failed")
  ) {
    return {
      ...base,
      color: "var(--error)",
      background: "color-mix(in srgb, var(--error) 12%, transparent)",
    };
  }
  if (lower.includes("script")) {
    return {
      ...base,
      color: "var(--warning)",
      background: "color-mix(in srgb, var(--warning) 10%, transparent)",
    };
  }
  return base;
}

export default function PlayPanel(_props: IDockviewPanelProps) {
  const { workspace, pushConsole, runBuild, diagnostics, checkState, openPanel } = useStudio();

  const [exePath, setExePath] = useState<string>(() => loadStoredExe());
  const [moduleName, setModuleName] = useState<string>(() => baseName(workspace));
  const [extraArgs, setExtraArgs] = useState<string>(() => {
    const base = baseName(workspace);
    return base ? `-mod ${quoteArg(base)}` : "";
  });
  const [logPath, setLogPath] = useState<string>(() => siblingLogPath(exePath));
  const [storageError, setStorageError] = useState(false);

  // "Elle dokunuldu" bayrakları: kullanıcı düzenlediyse otomatik doldurma durur.
  const [moduleTouched, setModuleTouched] = useState(false);
  const [argsTouched, setArgsTouched] = useState(false);
  const [logTouched, setLogTouched] = useState(false);

  const [launching, setLaunching] = useState(false);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [launchOk, setLaunchOk] = useState<string | null>(null);

  // Panel açıkken günlük kendiliğinden yenilenir (1,5 sn); istenirse durdurulur.
  const [live, setLive] = useState(inTauri);
  const [logLines, setLogLines] = useState<string[]>([]);
  const [onlyErrors, setOnlyErrors] = useState(false);
  const [logError, setLogError] = useState<string | null>(null);
  const [lastUpdated, setLastUpdated] = useState<string | null>(null);
  const [showPreviousRuns, setShowPreviousRuns] = useState(false);
  // Otomatik kaydırma anahtarı: kapalıyken yeni satır ekranı hiç oynatmaz;
  // açıkken yalnız alta yakınken yapışılır (yukarı kaydırıp okuyan çekilmez).
  const [autoScroll, setAutoScroll] = useState(true);
  const [copiedLog, setCopiedLog] = useState(false);
  const [logStale, setLogStale] = useState(false);
  // Bu oturumda oyun başlatılmadı ama günlükte eski koşunun kayıtları var:
  // "Son güncelleme" yoklama saati değil, günlüğün son değişim anıdır.
  const [logFromPreviousRun, setLogFromPreviousRun] = useState(false);
  const prevLogTextRef = useRef("");
  const [building, setBuilding] = useState(false);
  const [preflightTick, setPreflightTick] = useState(0);
  const [preflight, setPreflight] = useState<{
    exe: boolean | null;
    moduleDir: boolean | null;
    moduleIni: boolean | null;
    uwProject: boolean;
    checking: boolean;
  }>({ exe: null, moduleDir: null, moduleIni: null, uwProject: false, checking: false });

  const logBodyRef = useRef<HTMLDivElement | null>(null);
  const fetchSeqRef = useRef(0);
  const logPathRef = useRef(logPath);
  const mountedRef = useRef(false);
  const stickToBottomRef = useRef(true);
  const storageWarnedRef = useRef(false);
  const logLinesRef = useRef<string[]>([]);
  const launchedAtRef = useRef(0);
  const launchSnapshotRef = useRef("");
  const copiedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      fetchSeqRef.current++;
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
    };
  }, []);

  useEffect(() => {
    logPathRef.current = logPath;
    launchedAtRef.current = 0;
    launchSnapshotRef.current = "";
    setLogStale(false);
  }, [logPath]);

  useEffect(() => {
    logLinesRef.current = logLines;
  }, [logLines]);

  // Exe yolunu kalıcılaştır; yazılamazsa bir kez uyar (sessiz kayıp yok).
  useEffect(() => {
    const ok = storeExePath(exePath);
    setStorageError(!ok);
    if (!ok && exePath && !storageWarnedRef.current) {
      storageWarnedRef.current = true;
      pushConsole(
        "Oyun exe yolu kaydedilemedi (localStorage kullanılamıyor) — uygulama kapanınca yol kaybolabilir.",
      );
    }
  }, [exePath, pushConsole]);

  // Çalışma klasörü değişince modül adı (elle düzenlenmediyse) onu izler.
  useEffect(() => {
    if (moduleTouched) return;
    const base = baseName(workspace);
    if (base) setModuleName(base);
  }, [workspace, moduleTouched]);

  // Argüman da modülü izler: varsayılan `-mod <modül>` (boşluklu ad tırnaklı).
  useEffect(() => {
    if (argsTouched) return;
    const name = moduleName.trim();
    setExtraArgs(name ? `-mod ${quoteArg(name)}` : "");
  }, [moduleName, argsTouched]);

  // Log yolu exe'nin yanındadır (elle düzenlenmediyse).
  useEffect(() => {
    if (logTouched) return;
    setLogPath(siblingLogPath(exePath));
  }, [exePath, logTouched]);

  // Kontrol listesi: exe var mı, Modules/<mod> ve module.ini var mı, açık klasör
  // bir UW projesi mi (.uw dosyası içeriyor mu). Exe varlığı dosya açma
  // denemesiyle yoklanır (readLogTail 1 satır): oyun klasörünü api.listFiles ile
  // taramak Modules altındaki binlerce dosyayı döndürür.
  useEffect(() => {
    if (!inTauri) {
      setPreflight({ exe: null, moduleDir: null, moduleIni: null, uwProject: false, checking: false });
      return;
    }
    let cancelled = false;
    const run = async () => {
      if (!cancelled) setPreflight((p) => ({ ...p, checking: true }));
      const exeT = exePath.trim();
      let exeOk: boolean | null = null;
      let dirOk: boolean | null = null;
      let iniOk: boolean | null = null;
      let uwProject = false;
      if (!exeT) {
        exeOk = false;
      } else {
        try {
          await api.readLogTail(exeT, 1);
          exeOk = true;
        } catch {
          exeOk = false;
        }
      }
      const mod = moduleName.trim();
      const gameDir = dirNameOf(exeT);
      if (!mod) {
        dirOk = false;
        iniOk = false;
      } else if (!gameDir) {
        dirOk = null;
        iniOk = null;
      } else {
        const moduleDirPath = joinPath(gameDir, "Modules", mod);
        try {
          await api.readTextFile(joinPath(moduleDirPath, "module.ini"));
          iniOk = true;
          dirOk = true;
        } catch {
          iniOk = false;
          try {
            await api.listFiles(moduleDirPath);
            dirOk = true;
          } catch {
            dirOk = false;
          }
        }
      }
      if (workspace) {
        try {
          const entries = (await api.listFiles(workspace)).entries;
          uwProject = entries.some(
            (e) => e.kind === "file" && e.name.toLowerCase().endsWith(".uw"),
          );
        } catch {
          uwProject = false;
        }
      }
      if (!cancelled) {
        setPreflight({ exe: exeOk, moduleDir: dirOk, moduleIni: iniOk, uwProject, checking: false });
      }
    };
    const id = window.setTimeout(() => {
      void run();
    }, 350);
    return () => {
      cancelled = true;
      window.clearTimeout(id);
    };
  }, [exePath, moduleName, workspace, preflightTick]);

  // Kararlı fetchLog: güncel yolu ref'ten okur; her çağrı bir sıra numarası
  // alır, yalnız en yeni yanıt uygulanır (yol değişirken geç yanıt ezmez).
  const fetchLog = useCallback(async () => {
    const target = logPathRef.current.trim();
    if (!target) {
      setLogError(LOG_MISSING);
      return;
    }
    if (!inTauri) {
      setLogError("Tarayıcı modunda log okunamaz — masaüstü uygulamasında açın.");
      return;
    }
    const seq = ++fetchSeqRef.current;
    try {
      const text = await api.readLogTail(target, LOG_LINES);
      if (seq !== fetchSeqRef.current || logPathRef.current.trim() !== target) return;
      const normalized = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
      const lines =
        normalized.length === 0 ? [] : normalized.replace(/\n$/, "").split("\n");
      setLogLines(lines);
      logLinesRef.current = lines;
      const joinedNow = lines.join("\n");
      if (joinedNow !== prevLogTextRef.current) {
        prevLogTextRef.current = joinedNow;
        setLastUpdated(new Date().toLocaleTimeString("tr-TR"));
      }
      if (launchedAtRef.current === 0) {
        setLogFromPreviousRun(lines.length > 0);
      }
      // Başlatma sonrası günlük hiç değişmediyse eski kayıt gösteriliyor demektir.
      if (launchedAtRef.current > 0) {
        if (lines.join("\n") !== launchSnapshotRef.current) {
          launchedAtRef.current = 0;
          setLogStale(false);
        } else if (Date.now() - launchedAtRef.current > 3000) {
          setLogStale(true);
        }
      }
      setLogError(null);
    } catch (e) {
      if (seq !== fetchSeqRef.current || logPathRef.current.trim() !== target) return;
      const detail = String(e).trim();
      setLogError(detail ? `${LOG_MISSING} (${detail})` : LOG_MISSING);
    }
  }, []);

  // Canlı izleme: açılır açılmaz bir kez, sonra 1,5 saniyede bir. Temizlik
  // hem aralığı durdurur hem bekleyen yanıtı geçersiz kılar (sızıntı yok);
  // yol/live değişiminde de aynı temizlik yeni aralıktan önce çalışır.
  useEffect(() => {
    if (!live) return;
    void fetchLog();
    const id = window.setInterval(() => {
      void fetchLog();
    }, POLL_MS);
    return () => {
      window.clearInterval(id);
      fetchSeqRef.current++;
    };
  }, [live, logPath, fetchLog]);

  // Anahtar açılırken alta yapış + hemen dibe in; kapanırken yapışmayı bırak
  // (kullanıcı yukarıda okurken yeni satırlar ekranı oynatmasın).
  useEffect(() => {
    if (autoScroll) {
      stickToBottomRef.current = true;
      const el = logBodyRef.current;
      if (el) el.scrollTop = el.scrollHeight;
    } else {
      stickToBottomRef.current = false;
    }
  }, [autoScroll]);

  // Yalnız alta yakınken otomatik kaydır; yukarı kaydırıp okuyanı çekme.
  useEffect(() => {
    const el = logBodyRef.current;
    if (el && autoScroll && stickToBottomRef.current) el.scrollTop = el.scrollHeight;
  }, [logLines, showPreviousRuns, autoScroll]);

  const pickExe = async () => {
    if (!inTauri) {
      pushConsole("Tarayıcı modunda dosya seçilemez — masaüstü uygulamasında deneyin.");
      return;
    }
    try {
      const picked = await dialogs.pickFile("Oyun exe seç", [
        { name: "Çalıştırılabilir", extensions: ["exe"] },
      ]);
      if (!mountedRef.current) return;
      if (picked) {
        setExePath(picked);
        setLaunchError(null);
        setLaunchOk(null);
      }
    } catch (e) {
      pushConsole(`Exe seçilemedi: ${String(e)}`);
    }
  };

  const pickLog = async () => {
    if (!inTauri) {
      pushConsole("Tarayıcı modunda dosya seçilemez — masaüstü uygulamasında deneyin.");
      return;
    }
    try {
      const picked = await dialogs.pickFile("rgl_log seç", [
        { name: "Günlük dosyaları", extensions: ["txt", "log"] },
      ]);
      if (!mountedRef.current) return;
      if (picked) {
        setLogPath(picked);
        setLogTouched(true);
      }
    } catch (e) {
      pushConsole(`Log dosyası seçilemedi: ${String(e)}`);
    }
  };

  const launch = async () => {
    const exe = exePath.trim();
    if (!exe || launching) return;
    const { args: argsArray, error: argsError } = splitArgs(extraArgs);
    if (argsError) {
      setLaunchError(argsError);
      setLaunchOk(null);
      pushConsole(`✖ ${argsError}`);
      return;
    }
    if (!inTauri) {
      const msg = "Tarayıcı modunda oyun başlatılamaz — masaüstü uygulamasında deneyin.";
      setLaunchError(msg);
      setLaunchOk(null);
      pushConsole(msg);
      return;
    }
    setLaunching(true);
    setLaunchError(null);
    setLaunchOk(null);
    // Başlatma öncesi günlük anlık görüntüsü: sonrasında değişmezse kullanıcıya
    // "eski kayıt" uyarısı gösterilir (yeni çalıştırma başlamamış demektir).
    launchSnapshotRef.current = logLinesRef.current.join("\n");
    launchedAtRef.current = Date.now();
    setLogFromPreviousRun(false);
    setLogStale(false);
    setShowPreviousRuns(false);
    try {
      // Oyun göreli veri yollarını (Modules vb.) exe klasöründen bekler: cwd şart.
      const cwd = dirNameOf(exe);
      await api.launchExe(exe, argsArray, cwd || undefined);
      const time = new Date().toLocaleTimeString("tr-TR", { hour12: false });
      setLaunchOk(`Başlatıldı — oyun çalışıyor olmalı (saat ${time})`);
      pushConsole(
        `▶ Başlatıldı: ${exe}${argsArray.length ? ` ${argsArray.map(quoteArg).join(" ")}` : ""} (saat ${time})`,
      );
      // Log zaten açık pencereye akar; canlı izlemeyi kendiliğinden aç.
      setLive(true);
      window.setTimeout(() => {
        if (mountedRef.current) void fetchLog();
      }, 1200);
    } catch (e) {
      launchedAtRef.current = 0;
      const msg = `Oyun başlatılamadı: ${String(e)}`;
      setLaunchError(msg);
      pushConsole(`✖ ${msg}`);
    } finally {
      if (mountedRef.current) setLaunching(false);
    }
  };

  const buildAndRecheck = async () => {
    if (building || !inTauri) return;
    setBuilding(true);
    try {
      await runBuild();
      pushConsole(
        "Derleme istendi — bitince kontrol listesini yeniliyorum; hata varsa Konsol panelindeki çıktıyı kontrol edin.",
      );
      setPreflightTick((t) => t + 1);
    } finally {
      if (mountedRef.current) setBuilding(false);
    }
  };

  const runStart = currentRunStart(logLines);
  const currentRunLines = logLines.slice(runStart);
  const rawVisibleLines = showPreviousRuns ? logLines : currentRunLines;
  const visibleLines = onlyErrors
    ? rawVisibleLines.filter((l) => {
        const low = l.toLowerCase();
        return (low.includes("error") || low.includes("assert") || low.includes("failed")) && !low.includes("rgl_post_warning_line");
      })
    : rawVisibleLines;

  // Yalnız güncel çalıştırmanın satırları kopyalanır (önceki çalıştırmalar
  // açıkken bile); pano yoksa kullanıcıya Konsol üzerinden söylenir.
  const copyCurrentLog = async () => {
    if (currentRunLines.length === 0) return;
    try {
      await copyText(currentRunLines.join("\n"));
      setCopiedLog(true);
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
      copiedTimerRef.current = window.setTimeout(() => setCopiedLog(false), 1600);
    } catch (e) {
      pushConsole(`Güncel çalıştırmanın günlüğü kopyalanamadı: ${String(e)}`);
    }
  };
  const diagnosis = diagnoseLog(visibleLines);
  const lastMeaningfulLine =
    [...visibleLines].reverse().find((l) => l.trim().length > 0) ?? "";
  const endedWithClosing = /closing log file/i.test(lastMeaningfulLine);
  const modTrimmed = moduleName.trim();

  const preflightRows: { ok: boolean | null; label: string; hint: string }[] = [
    {
      ok: preflight.exe,
      label: `Oyun dosyası: ${preflight.exe ? "bulundu" : preflight.exe === false ? "eksik" : "…"}`,
      hint:
        preflight.exe === true
          ? "Oyun dosyası yerinde görünüyor."
          : preflight.exe === false
            ? exePath.trim()
              ? "Bu yolda exe bulunamadı — yolu kontrol edin; oyun bu yolla başlatılamaz."
              : "Önce yukarıya oyun exe yolunu yazın veya Seç… ile seçin."
            : "Kontrol ediliyor…",
    },
    {
      ok: preflight.moduleDir,
      label: `Modül klasörü (Modules/${modTrimmed || "<mod>"}): ${preflight.moduleDir ? "var" : preflight.moduleDir === false ? "yok" : "…"}`,
      hint:
        preflight.moduleDir === true
          ? "Modül klasörü oyunun Modules klasöründe hazır görünüyor."
          : preflight.moduleDir === false
            ? modTrimmed
              ? "Modül klasörü yoksa oyun bu modla açılamaz — projeyi derleyip oyunun Modules klasörünün altına kurmanız gerekir."
              : "Önce Modül adı kutusuna Modules altındaki klasörün adını yazın."
            : "Kontrol ediliyor…",
    },
    {
      ok: preflight.moduleIni,
      label: `module.ini: ${preflight.moduleIni ? "var" : preflight.moduleIni === false ? "yok" : "…"}`,
      hint:
        preflight.moduleIni === true
          ? "module.ini yerinde görünüyor."
          : preflight.moduleIni === false
            ? "module.ini yoksa oyun modülü tanıyamaz — derlenmiş mod klasöründe module.ini bulunmalıdır."
            : "Kontrol ediliyor…",
    },
  ];

  // Son `uw check` özeti (yalnız okunur; bkz. dosya başındaki karar notu).
  // Sayımlar tek kaynaktan (`api.severityOf`) gelir; Problems paneliyle
  // çelişemez.
  // running/failed durumunda sayı gösterilmez: o sırada diagnostics boştur ve
  // boş liste "temiz" sanılırdı. failed mesajı ipucunda aynen gösterilir.
  const checkerErrors = diagnostics.filter((d) => severityOf(d) === "error").length;
  const checkerWarnings = diagnostics.filter((d) => severityOf(d) === "warning").length;
  const checkerInfos = diagnostics.length - checkerErrors - checkerWarnings;

  let checkerGlyph = "…";
  let checkerColor: string = "var(--faint)";
  let checkerLabel: string;
  let checkerHint: string;
  let checkerTitle = "Sorunlar panelini aç";
  if (checkState.status === "running") {
    checkerLabel = "Kontrol: kontrol ediliyor…";
    checkerHint = "Son kontrol sürüyor; bitince sayılar burada güncellenir.";
  } else if (checkState.status === "failed") {
    checkerGlyph = "✗";
    checkerColor = "var(--error)";
    checkerLabel = "Kontrol: son kontrol yapılamadı";
    checkerHint = checkState.message;
    checkerTitle = `${checkState.message} — Sorunlar panelini aç`;
  } else if (diagnostics.length > 0) {
    checkerLabel =
      `Kontrol: ${checkerErrors} hata, ${checkerWarnings} uyarı (son kontrol)` +
      (checkerInfos > 0 ? `, ${checkerInfos} bilgi` : "");
    if (checkerErrors > 0) {
      checkerGlyph = "✗";
      checkerColor = "var(--error)";
      checkerHint = "Oyun yine de başlatılabilir; önce sorunlara bakmanız önerilir.";
    } else if (checkerWarnings > 0) {
      checkerGlyph = "!";
      checkerColor = "var(--warning)";
      checkerHint = "Oyun başlatılabilir; ayrıntı Sorunlar panelinde.";
    } else {
      checkerGlyph = "✓";
      checkerColor = "var(--success)";
      checkerHint = "Hata ya da uyarı yok; ayrıntı Sorunlar panelinde.";
    }
  } else if (checkState.status === "clean") {
    checkerGlyph = "✓";
    checkerColor = "var(--success)";
    checkerLabel = "Kontrol: 0 hata, 0 uyarı (son kontrol)";
    checkerHint = "Son kontrolde sorun bulunmadı.";
  } else {
    checkerLabel = "Kontrol: henüz kontrol edilmedi";
    checkerHint = "Oyun başlatma kendiliğinden kontrol çalıştırmaz — Sorunlar panelinden “Kontrol et”e basın.";
  }

  const launchDisabled = exePath.trim().length === 0 || launching;

  return (
    <div className="uw-split" style={{ height: "100%", background: "var(--bg)", color: "var(--text)" }}>
      <style>{`
        .uw-play-input:focus { border-color: var(--accent); outline: none; }
        .uw-play-btn:hover:not(:disabled) { background: var(--btn-secondary-hover); }
        .uw-play-launch:hover:not(:disabled) { background: var(--accent-hover); }
        .uw-play-launch:disabled { opacity: 0.45; cursor: not-allowed; }
        .uw-play-live[data-on="true"] { background: var(--accent); border-color: var(--accent); color: #fff; }
        .uw-play-live[data-on="true"]:hover { background: var(--accent-hover); }
      `}</style>

      {/* Sol sütun: Modern Oyun Başlatıcı (Launcher) */}
      <div className="uw-pane-list uw-scroll" style={{ width: 410, padding: "16px 18px 24px" }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
          <div>
            <h1 className="uw-heading" style={{ margin: 0, fontSize: 16 }}>
              Warband Başlatıcı
            </h1>
            <p style={{ margin: "3px 0 0", fontSize: 12, color: "var(--muted)" }}>
              Modu başlat, sağdaki canlı rgl_log terminalinden izle
            </p>
          </div>
          <span className="uw-badge uw-badge-accent">v1.174</span>
        </div>

        {!inTauri && (
          <div
            style={{
              marginTop: 10,
              display: "flex",
              alignItems: "center",
              gap: 6,
              padding: "4px 10px",
              borderRadius: 2,
              background: "var(--surface)",
              border: "1px solid var(--border-strong)",
              color: "var(--warning)",
              fontSize: 12,
              width: "fit-content",
            }}
          >
            <Terminal size={13} style={{ flexShrink: 0 }} />
            Tarayıcı önizlemesi — başlatma ve log okuma masaüstü uygulamasında çalışır
          </div>
        )}

        <div style={{ marginTop: 14, display: "flex", flexDirection: "column", gap: 10 }}>
          <div>
            <label htmlFor="uw-play-exe" style={labelStyle}>
              Oyun exe
            </label>
            <div style={{ display: "flex", gap: 8 }}>
              <input
                id="uw-play-exe"
                className="mono uw-play-input"
                style={{ ...inputStyle, fontFamily: monoFont, fontSize: 12 }}
                type="text"
                value={exePath}
                placeholder={DEFAULT_EXE_PLACEHOLDER}
                spellCheck={false}
                onChange={(e) => {
                  setExePath(e.target.value);
                  setLaunchError(null);
                  setLaunchOk(null);
                }}
              />
              <button
                type="button"
                className="uw-play-btn"
                aria-label="Seç…"
                title="Oyun exe seç…"
                style={{ ...secondaryBtnStyle, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
                onMouseEnter={(e) => {
                  e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                }}
                onClick={() => void pickExe()}
              >
                <FolderOpen size={14} />
              </button>
            </div>
            {storageError && (
              <div style={{ marginTop: 4, fontSize: 11.5, color: "var(--warning)" }}>
                Exe yolu bu oturumda saklanamıyor (localStorage) — uygulama kapanınca yol kaybolur.
              </div>
            )}
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
            <div>
              <label htmlFor="uw-play-module" style={labelStyle}>
                Modül adı
              </label>
              <input
                id="uw-play-module"
                className="uw-play-input"
                style={inputStyle}
                type="text"
                value={moduleName}
                placeholder="Modül klasör adı"
                spellCheck={false}
                onChange={(e) => {
                  setModuleName(e.target.value);
                  setModuleTouched(true);
                }}
              />
            </div>
            <div>
              <label htmlFor="uw-play-args" style={labelStyle}>
                Ek argümanlar
              </label>
              <input
                id="uw-play-args"
                className="mono uw-play-input"
                style={{ ...inputStyle, fontFamily: monoFont, fontSize: 12 }}
                type="text"
                value={extraArgs}
                placeholder="-mod <modül>"
                spellCheck={false}
                onChange={(e) => {
                  setExtraArgs(e.target.value);
                  setArgsTouched(true);
                }}
              />
            </div>
          </div>

          {/* Başlatmadan önce kontrol listesi */}
          <div
            style={{
              padding: "2px 0",
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 6 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)" }}>
                Başlatmadan önce kontrol
              </span>
              <button
                type="button"
                className="uw-play-btn"
                aria-label="Yeniden kontrol et"
                title="Kontrol listesini yenile"
                disabled={preflight.checking || !inTauri}
                onClick={() => setPreflightTick((t) => t + 1)}
                onMouseEnter={(e) => {
                  if (!preflight.checking && inTauri) e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                }}
                style={{ ...secondaryBtnStyle, marginLeft: "auto", width: 24, height: 24, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
              >
                <RefreshCw size={13} />
              </button>
            </div>
            {/* Son kontrol özeti: tıklanınca Sorunlar paneli açılır (salt okunur). */}
            <button
              type="button"
              className="uw-play-btn"
              title={checkerTitle}
              onClick={() => openPanel("problems", { title: "Sorunlar" })}
              style={{
                display: "flex",
                alignItems: "flex-start",
                gap: 7,
                width: "100%",
                textAlign: "left",
                background: "transparent",
                border: "none",
                borderBottom: "1px solid var(--border)",
                padding: "2px 2px 7px",
                marginBottom: 6,
                cursor: "pointer",
                fontFamily: "inherit",
              }}
            >
              <span
                aria-hidden="true"
                style={{ color: checkerColor, fontWeight: 700, flexShrink: 0, fontSize: 12.5 }}
              >
                {checkerGlyph}
              </span>
              <span style={{ minWidth: 0 }}>
                <span
                  style={{
                    display: "block",
                    fontSize: 12.5,
                    fontWeight: 600,
                    color: checkerColor === "var(--faint)" ? "var(--text)" : checkerColor,
                  }}
                >
                  {checkerLabel}
                </span>
                <span style={{ display: "block", fontSize: 11.5, color: "var(--muted)" }}>
                  {checkerHint}
                </span>
              </span>
            </button>
            {preflightRows.map((row) => (
              <div key={row.label} style={{ padding: "2px 0" }}>
                <div style={{ display: "flex", alignItems: "center", gap: 7, fontSize: 12.5 }}>
                  <span
                    aria-hidden="true"
                    style={{
                      color:
                        row.ok === true
                          ? "var(--success)"
                          : row.ok === false
                            ? "var(--error)"
                            : "var(--faint)",
                      fontWeight: 700,
                      flexShrink: 0,
                    }}
                  >
                    {row.ok === true ? "✓" : row.ok === false ? "✗" : "…"}
                  </span>
                  <span style={{ color: row.ok === false ? "var(--error)" : "var(--text)" }}>
                    {row.label}
                  </span>
                </div>
                <div style={{ marginLeft: 21, fontSize: 11.5, color: "var(--muted)" }}>
                  {row.hint}
                </div>
              </div>
            ))}
          </div>

          {/* Modül kurulu değil ama açık klasör bir UW projesi: gerçek derleme yolu */}
          {preflight.moduleDir === false && preflight.uwProject && workspace && (
            <div
              style={{
                border: "1px solid var(--border-strong)",
                borderLeft: "3px solid var(--warning)",
                borderRadius: 2,
                background: "var(--surface)",
                padding: "9px 11px",
                fontSize: 12,
              }}
            >
              <div style={{ fontWeight: 600, color: "var(--text-strong)", marginBottom: 4 }}>
                Hazır mod kurulu değil — ama açık klasör bir UW projesi
              </div>
              <div style={{ color: "var(--muted)", lineHeight: 1.5 }}>
                1. “Derleyip kur”a basın: proje derlenir (uw build) ve çıktı, oyunun
                Modules klasörünün altına{" "}
                <span className="mono">
                  Modules/{baseName(workspace) || "<mod>"}
                </span>{" "}
                olarak kurulur (klasör adı açık projeninkidir; aşağıdaki özel modül adı
                kurulum yolunu değiştirmez); çıktıyı Konsol panelinde izleyin.
                <br />
                2. Modül adı, kurulan klasör adıyla aynı olmalı (genelde açık klasörün
                adıdır).
                {modTrimmed && baseName(workspace) && modTrimmed !== baseName(workspace) ? (
                  <span style={{ color: "var(--warning)" }}>
                    <br />
                    Not: girdiğiniz özel modül adı ({modTrimmed}), kurulan klasör adından
                    ({baseName(workspace)}) farklı — başlatma denetimi bu adı arar, kurulum
                    klasör adını kullanır.
                  </span>
                ) : null}
                <br />
                3. Yukarıdaki listede modül klasörü ve module.ini ✓ olunca “Oyunu
                başlat”a basın.
              </div>
              <button
                type="button"
                className="uw-play-btn"
                disabled={building || !inTauri}
                onClick={() => void buildAndRecheck()}
                style={{ ...secondaryBtnStyle, marginTop: 8 }}
              >
                <Hammer size={13} />
                {building ? "Derleniyor…" : "Derleyip kur"}
              </button>
            </div>
          )}

          <button
            type="button"
            className="uw-play-launch"
            disabled={launchDisabled}
            title={exePath.trim() ? undefined : "Önce oyun exe yolunu girin veya seçin"}
            onClick={() => void launch()}
            style={{
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              alignSelf: "flex-end",
              height: 32,
              padding: "0 16px",
              borderRadius: 4,
              border: "1px solid var(--accent)",
              background: "var(--accent)",
              color: "#fff",
              fontSize: 13,
              fontWeight: 600,
            }}
          >
            <Play size={16} />
            {launching ? "Başlatılıyor…" : "Oyunu başlat"}
          </button>

          {launchError ? (
            <div
              role="alert"
              style={{
                color: "var(--error)",
                fontSize: 12,
                wordBreak: "break-word",
                border: "1px solid var(--border-strong)",
                borderLeft: "3px solid var(--error)",
                borderRadius: 2,
                background: "var(--surface)",
                padding: "8px 10px",
              }}
            >
              {launchError}
            </div>
          ) : launchOk ? (
            <div
              style={{
                color: "var(--success)",
                fontSize: 12,
                wordBreak: "break-word",
                border: "1px solid var(--border-strong)",
                borderLeft: "3px solid var(--success)",
                borderRadius: 2,
                background: "var(--surface)",
                padding: "8px 10px",
              }}
            >
              {launchOk}
            </div>
          ) : null}
        </div>
      </div>

      {/* Sağ sütun: Tam boy canlı rgl_log terminali */}
      <div className="uw-pane-detail">
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          flexWrap: "wrap",
          rowGap: 6,
          gap: 8,
          padding: "8px 16px",
          background: "var(--surface-subtle)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Terminal size={14} color="var(--muted)" style={{ flexShrink: 0 }} />
        <span style={{ color: "var(--text-strong)", fontWeight: 500, fontSize: 12.5 }}>
          rgl_log
        </span>
        {live && (
          <span
            title="Canlı izleniyor"
            style={{
              width: 7,
              height: 7,
              borderRadius: "50%",
              background: "var(--success)",
              flexShrink: 0,
            }}
          />
        )}
        <span
          style={{
            marginLeft: "auto",
            fontSize: 11.5,
            color: logError ? "var(--warning)" : "var(--faint)",
            minWidth: 0,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
          title={logError ?? (lastUpdated ? `Son güncelleme: ${lastUpdated}` : undefined)}
        >
          {logError ?? (lastUpdated ? `Son güncelleme: ${lastUpdated}` : "")}
        </span>
        <button
          type="button"
          className={`uw-pill ${onlyErrors ? "active" : ""}`}
          aria-pressed={onlyErrors}
          onClick={() => setOnlyErrors((v) => !v)}
          title="Yalnız gerçek hata satırlarını göster (rgl_post_warning spam'ini gizle)"
          style={{ height: 24, fontSize: 11.5 }}
        >
          Sadece hatalar
        </button>
        <button
          type="button"
          className="uw-play-btn uw-play-live"
          data-on={live ? "true" : "false"}
          aria-pressed={live}
          aria-label={live ? "Canlı izlemeyi durdur" : "Canlı izle"}
          title={live ? "Canlı izlemeyi durdur" : "Logu her 1,5 saniyede bir yenile"}
          style={{ ...secondaryBtnStyle, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: live ? "var(--list-selected)" : "transparent", color: live ? "var(--text-strong)" : "var(--muted)" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = live ? "var(--list-selected)" : "transparent";
          }}
          onClick={() => setLive((v) => !v)}
        >
          <Radio size={14} />
        </button>
        <button
          type="button"
          className="uw-play-btn"
          aria-label="Yenile"
          title="Logu şimdi yenile"
          style={{ ...secondaryBtnStyle, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
          }}
          onClick={() => void fetchLog()}
        >
          <RefreshCw size={14} />
        </button>
        <button
          type="button"
          className={`uw-pill ${onlyErrors ? "active" : ""}`}
          aria-pressed={onlyErrors}
          onClick={() => setOnlyErrors((v) => !v)}
          title="Yalnız gerçek hata satırlarını göster (rgl_post_warning spam'ini gizle)"
          style={{ height: 24, fontSize: 11.5 }}
        >
          Sadece hatalar
        </button>
        <button
          type="button"
          className="uw-play-btn uw-play-live"
          data-on={autoScroll ? "true" : "false"}
          aria-pressed={autoScroll}
          aria-label="Otomatik kaydır"
          title={
            autoScroll
              ? "Otomatik kaydırmayı kapat — yeni satırlar ekranı oynatmasın"
              : "Otomatik kaydırmayı aç — alta yapış ve yeni satırlarla aşağı kaydır"
          }
          style={{ ...secondaryBtnStyle, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: autoScroll ? "var(--list-selected)" : "transparent", color: autoScroll ? "var(--text-strong)" : "var(--muted)" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = autoScroll ? "var(--list-selected)" : "transparent";
          }}
          onClick={() => setAutoScroll((v) => !v)}
        >
          <ArrowDownToLine size={14} />
        </button>
        <button
          type="button"
          className="uw-play-btn"
          aria-label="Günlüğü kopyala"
          disabled={currentRunLines.length === 0}
          title="Yalnız güncel çalıştırmanın satırlarını kopyala"
          style={{
            ...secondaryBtnStyle,
            width: 26,
            height: 26,
            padding: 0,
            justifyContent: "center",
            border: "none",
            background: "transparent",
            opacity: currentRunLines.length === 0 ? 0.55 : 1,
            cursor: currentRunLines.length === 0 ? "default" : "pointer",
          }}
          onMouseEnter={(e) => {
            if (currentRunLines.length > 0) e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
          }}
          onClick={() => void copyCurrentLog()}
        >
          {copiedLog ? <Check size={14} /> : <Copy size={14} />}
        </button>
      </div>

      {/* Log yolu */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 16px",
        }}
      >
        <label htmlFor="uw-play-logpath" style={{ ...labelStyle, marginBottom: 0, flexShrink: 0 }}>
          Log yolu
        </label>
        <input
          id="uw-play-logpath"
          className="mono uw-play-input"
          style={{ ...inputStyle, fontFamily: monoFont, fontSize: 12 }}
          type="text"
          value={logPath}
          placeholder="rgl_log.txt yolu (boşken exe'nin yanındaki varsayılır)"
          spellCheck={false}
          onChange={(e) => {
            setLogPath(e.target.value);
            setLogTouched(true);
          }}
        />
        <button
          type="button"
          className="uw-play-btn"
          aria-label="Seç…"
          title="Log yolu seç…"
          style={{ ...secondaryBtnStyle, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
          }}
          onClick={() => void pickLog()}
        >
          <FolderOpen size={14} />
        </button>
      </div>

      {/* Önceki çalıştırmalar anahtarı */}
      {runStart > 0 && (
        <div
          style={{
            flexShrink: 0,
            padding: "6px 16px 0",
          }}
        >
          <button
            type="button"
            className="uw-play-btn"
            aria-pressed={showPreviousRuns}
            onClick={() => setShowPreviousRuns((v) => !v)}
            style={{ ...secondaryBtnStyle, height: 24 }}
          >
            {showPreviousRuns
              ? "Önceki çalıştırmaları gizle"
              : `Önceki çalıştırmaları da göster (${runStart} satır gizleniyor)`}
          </button>
        </div>
      )}

      {/* Önceki koşunun günlüğü (bu oturumda başlatılmadı) */}
      {logFromPreviousRun && !logStale ? (
        <div
          style={{
            flexShrink: 0,
            margin: "8px 16px 0",
            border: "1px solid var(--border)",
            borderLeft: "3px solid var(--muted)",
            borderRadius: 2,
            background: "var(--surface)",
            padding: "9px 11px",
            fontSize: 12,
            color: "var(--muted)",
            lineHeight: 1.5,
          }}
        >
          Bu günlük son oyun koşusundan (bu oturumda oyun başlatılmadı) — eski kayıtlar
          yanlış yönlendirebilir. Yeni koşu başlatınca bu yazı kaybolur.
        </div>
      ) : null}

      {/* İnsan dilinde hata açıklaması / bayat günlük uyarısı */}
      {diagnosis ? (
        <div
          role="alert"
          style={{
            flexShrink: 0,
            margin: "8px 16px 0",
            border: "1px solid var(--border-strong)",
            borderLeft: "3px solid var(--error)",
            borderRadius: 2,
            background: "var(--surface)",
            padding: "9px 11px",
            fontSize: 12,
          }}
        >
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              fontWeight: 600,
              color: "var(--error)",
              marginBottom: 4,
            }}
          >
            <AlertTriangle size={13} style={{ flexShrink: 0 }} />
            {diagnosis.title}
          </div>
          <div style={{ color: "var(--text)", lineHeight: 1.5 }}>{diagnosis.body}</div>
          <div
            className="mono"
            title={diagnosis.evidence}
            style={{
              marginTop: 5,
              fontFamily: monoFont,
              fontSize: 11.5,
              color: "var(--muted)",
              wordBreak: "break-word",
            }}
          >
            {diagnosis.evidence}
          </div>
        </div>
      ) : logStale ? (
        <div
          role="alert"
          style={{
            flexShrink: 0,
            margin: "8px 16px 0",
            border: "1px solid var(--border-strong)",
            borderLeft: "3px solid var(--warning)",
            borderRadius: 2,
            background: "var(--surface)",
            padding: "9px 11px",
            fontSize: 12,
          }}
        >
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              fontWeight: 600,
              color: "var(--warning)",
              marginBottom: 4,
            }}
          >
            <AlertTriangle size={13} style={{ flexShrink: 0 }} />
            Oyun başlatıldı ama günlük henüz değişmedi
          </div>
          <div style={{ color: "var(--text)", lineHeight: 1.5 }}>
            Aşağıdaki kayıt, başlatmadan önceki çalıştırmanın kaydı görünüyor. Biraz
            bekleyin; yine değişmezse oyun penceresinin açılıp açılmadığını ve exe
            yolunun doğru olduğunu kontrol edin. Steam sürümünde oyun, Steam
            istemcisi çalışmıyorsa sessizce hemen kapanabilir — Steam'in açık
            olduğunu da kontrol edin. Yeni kayıt başlayınca bu yazı kaybolur.
          </div>
        </div>
      ) : endedWithClosing && visibleLines.length > 0 ? (
        <div
          style={{
            flexShrink: 0,
            padding: "7px 16px 0",
            fontSize: 11.5,
            color: "var(--muted)",
            lineHeight: 1.5,
          }}
        >
          Günlük bir kapanışla bitiyor — oyun şu an çalışmıyor demektir (ya kapandı ya
          da bu kayıt önceki çalıştırmaya ait). Yeni bir başlatma sonrası burada yeni
          kayıt görünmelidir.
        </div>
      ) : null}

      {/* Log gövdesi */}
      <div
        ref={logBodyRef}
        onScroll={(e) => {
          const el = e.currentTarget;
          stickToBottomRef.current =
            el.scrollHeight - el.scrollTop - el.clientHeight < 80;
        }}
        style={{
          flex: 1,
          minHeight: 0,
          overflowY: "auto",
          overflowX: "hidden",
          padding: "6px 12px 12px",
          userSelect: "text",
        }}
      >
        {visibleLines.length === 0 ? (
          <div style={{ color: logError ? "var(--warning)" : "var(--muted)", fontSize: 12, paddingTop: 8 }}>
            {logError ??
              "Henüz log okunmadı — Yenile'ye basın veya canlı izlemeyi açın."}
          </div>
        ) : (
          <>
            {logError && (
              <div style={{ color: "var(--warning)", fontSize: 12, padding: "2px 0 6px" }}>
                {logError}
              </div>
            )}
            {visibleLines.map((line, i) => (
              <div key={i} style={lineStyle(line)}>
                {line || " "}
              </div>
            ))}
          </>
        )}
      </div>

      <div
        style={{
          flexShrink: 0,
          padding: "7px 16px",
          borderTop: "1px solid var(--border)",
          color: "var(--faint)",
          fontSize: 11.5,
        }}
      >
        İpucu: oyun içi Edit Mode (Ctrl+E) sahne düzenlemek içindir.
      </div>
      </div>
    </div>
  );
}
