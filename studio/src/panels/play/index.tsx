// Play paneli ("Oyna"): oyunu detached başlatır, rgl_log'u canlı izler.
//
// - Exe yolu localStorage'da saklanır ("uw-play-exe"); boşsa başlatma düğmesi pasif.
// - Modül adı varsayılanı çalışma klasörünün (store.workspace) son parçasıdır;
//   kullanıcı elle düzenlerse artık otomatik dolmaz (aynı kural argüman ve log
//   yolu için de geçerli: `-mod <modül>` ve exe'nin yanındaki rgl_log.txt).
// - Log: api.readLogTail(logPath, 300) — canlı modda 2 saniyede bir yoklanır,
//   satırlar mono 12px, otomatik kaydırılır. error/assert/failed kırmızı,
//   warning/script sarı vurgulanır; yoksa normal metin rengi.

import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { FolderOpen, Play, Radio, RefreshCw, Terminal } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { useStudio } from "../../store";

const EXE_KEY = "uw-play-exe";
const DEFAULT_EXE_PLACEHOLDER =
  "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband\\mb_warband.exe";
const LOG_MISSING = "log bulunamadı — oyun bir kez açılınca oluşur";
const LOG_LINES = 300;
const POLL_MS = 2000;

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

const labelStyle: CSSProperties = {
  display: "block",
  fontSize: 12,
  fontWeight: 500,
  color: "var(--muted)",
  marginBottom: 4,
};

const inputStyle: CSSProperties = {
  flex: 1,
  minWidth: 0,
  height: 26,
  padding: "0 8px",
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 2,
  color: "var(--text)",
  fontSize: 13,
};

const secondaryBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 26,
  padding: "0 10px",
  borderRadius: 2,
  border: "1px solid var(--widget-border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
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
  if (lower.includes("warning") || lower.includes("script")) {
    return {
      ...base,
      color: "var(--warning)",
      background: "color-mix(in srgb, var(--warning) 10%, transparent)",
    };
  }
  return base;
}

export default function PlayPanel(_props: IDockviewPanelProps) {
  const { workspace, pushConsole } = useStudio();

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

  const [live, setLive] = useState(false);
  const [logLines, setLogLines] = useState<string[]>([]);
  const [logError, setLogError] = useState<string | null>(null);
  const [lastUpdated, setLastUpdated] = useState<string | null>(null);

  const logBodyRef = useRef<HTMLDivElement | null>(null);
  const fetchSeqRef = useRef(0);
  const logPathRef = useRef(logPath);
  const mountedRef = useRef(false);
  const stickToBottomRef = useRef(true);
  const storageWarnedRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      fetchSeqRef.current++;
    };
  }, []);

  useEffect(() => {
    logPathRef.current = logPath;
  }, [logPath]);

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
      setLogError(null);
      setLastUpdated(new Date().toLocaleTimeString("tr-TR"));
    } catch (e) {
      if (seq !== fetchSeqRef.current || logPathRef.current.trim() !== target) return;
      const detail = String(e).trim();
      setLogError(detail ? `${LOG_MISSING} (${detail})` : LOG_MISSING);
    }
  }, []);

  // Canlı izleme: açılır açılmaz bir kez, sonra 2 saniyede bir. Temizlik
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

  // Yalnız alta yakınken otomatik kaydır; yukarı kaydırıp okuyanı çekme.
  useEffect(() => {
    const el = logBodyRef.current;
    if (el && stickToBottomRef.current) el.scrollTop = el.scrollHeight;
  }, [logLines]);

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
    try {
      await api.launchExe(exe, argsArray);
      const ok = `Oyun başlatıldı: ${exe}${argsArray.length ? ` ${argsArray.map(quoteArg).join(" ")}` : ""}`;
      setLaunchOk(ok);
      pushConsole(`▶ ${ok}`);
      // Log zaten açık pencereye akar; canlı izlemeyi kendiliğinden aç.
      setLive(true);
    } catch (e) {
      const msg = `Oyun başlatılamadı: ${String(e)}`;
      setLaunchError(msg);
      pushConsole(`✖ ${msg}`);
    } finally {
      if (mountedRef.current) setLaunching(false);
    }
  };

  const launchDisabled = exePath.trim().length === 0 || launching;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
        color: "var(--text)",
      }}
    >
      <style>{`
        .uw-play-input:focus { border-color: var(--accent); outline: none; }
        .uw-play-btn:hover:not(:disabled) { background: var(--btn-secondary-hover); }
        .uw-play-launch:hover:not(:disabled) { background: var(--accent-hover); }
        .uw-play-launch:disabled { opacity: 0.45; cursor: not-allowed; }
        .uw-play-live[data-on="true"] { background: var(--accent); border-color: var(--accent); color: #fff; }
        .uw-play-live[data-on="true"]:hover { background: var(--accent-hover); }
      `}</style>

      {/* Üst bölüm: başlık + başlatma alanları */}
      <div style={{ flexShrink: 0, padding: "16px 16px 12px" }}>
        <h1
          style={{
            margin: 0,
            fontSize: 20,
            fontWeight: 600,
            color: "var(--text-strong)",
          }}
        >
          Oyna
        </h1>
        <p style={{ margin: "4px 0 0", fontSize: 12.5, color: "var(--muted)" }}>
          Oyunu başlat, rgl_log'u buradan izle
        </p>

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
                style={secondaryBtnStyle}
                onClick={() => void pickExe()}
              >
                <FolderOpen size={13} />
                Seç…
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
              width: "100%",
              height: 38,
              padding: "0 18px",
              borderRadius: 2,
              border: "1px solid var(--accent)",
              background: "var(--accent)",
              color: "#fff",
              fontSize: 13.5,
              fontWeight: 600,
            }}
          >
            <Play size={16} />
            {launching ? "Başlatılıyor…" : "Oyunu başlat"}
          </button>

          {launchError ? (
            <div style={{ color: "var(--error)", fontSize: 12, wordBreak: "break-word" }}>
              {launchError}
            </div>
          ) : launchOk ? (
            <div style={{ color: "var(--success)", fontSize: 12, wordBreak: "break-word" }}>
              {launchOk}
            </div>
          ) : null}
        </div>
      </div>

      {/* Log bölümü başlığı + denetimler */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 16px",
          background: "var(--chrome)",
          borderTop: "1px solid var(--border)",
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
          className="uw-play-btn uw-play-live"
          data-on={live ? "true" : "false"}
          aria-pressed={live}
          title={live ? "Canlı izlemeyi durdur" : "Logu her 2 saniyede bir yenile"}
          style={secondaryBtnStyle}
          onClick={() => setLive((v) => !v)}
        >
          <Radio size={13} />
          {live ? "Canlı izlemeyi durdur" : "Canlı izle"}
        </button>
        <button
          type="button"
          className="uw-play-btn"
          title="Logu şimdi yenile"
          style={secondaryBtnStyle}
          onClick={() => void fetchLog()}
        >
          <RefreshCw size={13} />
          Yenile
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
          style={secondaryBtnStyle}
          onClick={() => void pickLog()}
        >
          <FolderOpen size={13} />
          Seç…
        </button>
      </div>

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
        {logLines.length === 0 ? (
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
            {logLines.map((line, i) => (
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
          padding: "8px 16px",
          borderTop: "1px solid var(--border)",
          color: "var(--faint)",
          fontSize: 11.5,
        }}
      >
        İpucu: oyun içi Edit Mode (Ctrl+E) sahne düzenlemek içindir.
      </div>
    </div>
  );
}
