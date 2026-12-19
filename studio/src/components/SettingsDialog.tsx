// Settings modal dialog with two tabs:
// 1. Genel — Theme picker (Koyu · Açık · UWLang · Sistem) and the unified UW
//    ecosystem/update panel (CLI/Studio versions, PATH sync, GitHub releases).
// 2. Kısayollar — the keybinding editor moved here from the command palette:
//    search commands, capture a new chord, append alternatives, remove, reset,
//    conflict validation and JSON persistence status.

import { setDevDetails, useDevDetails } from "../devDetails";
import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { Check, Download, RefreshCw, Search, Terminal, X } from "lucide-react";
import { api, inTauri, type EcosystemStatus, type EcosystemUpdateInfo } from "../api";
import { useStudio, type ThemePreference } from "../store";
import pkg from "../../package.json";
import BrandLogo from "./BrandLogo";
import {
  COMMANDS,
  chordFromEvent,
  defaultKeysFor,
  isValidChord,
  setChordCaptureActive,
  useKeybindings,
} from "../keybindings";
import {
  CONTINUATION_LABEL,
  MAX_MENU_OPTIONS,
  OPEN_SETTINGS_EVENT,
  filterCommandsForSettings,
  type OpenSettingsDetail,
  type SettingsTab,
} from "../lib/commands";

interface ThemeOption {
  id: ThemePreference;
  name: string;
  desc: string;
  swatches: [string, string, string, string];
}

const THEME_OPTIONS: readonly ThemeOption[] = [
  {
    id: "dark",
    name: "Koyu",
    desc: "Nötr grafit koyu görünüm.",
    swatches: ["#161616", "#1e1e1e", "#3d6b99", "#ebebeb"],
  },
  {
    id: "light",
    name: "Açık",
    desc: "Yüksek kontrastlı aydınlık görünüm.",
    swatches: ["#e8e8e8", "#fafafa", "#244c73", "#171717"],
  },
  {
    id: "warband",
    name: "UWLang",
    desc: "Dövme demir, parşömen dokusu ve pirinç.",
    swatches: ["#211912", "#ece0c6", "#7f2219", "#9c7f4d"],
  },
  {
    id: "system",
    name: "Sistem",
    desc: "Windows koyu/açık temasını izler.",
    swatches: ["#181818", "#f3f3f3", "#3d6b99", "#8c8c8c"],
  },
];

const SETTINGS_TABS: readonly { id: SettingsTab; label: string }[] = [
  { id: "general", label: "Genel" },
  { id: "shortcuts", label: "Kısayollar" },
];

const ellipsis: CSSProperties = {
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  minWidth: 0,
};

export default function SettingsDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const { theme, themePref, setTheme, pushConsole } = useStudio();
  const keybindings = useKeybindings();
  const keybindingsRef = useRef(keybindings);
  keybindingsRef.current = keybindings;

  const [internalOpen, setInternalOpen] = useState(false);
  const [activeTab, setActiveTab] = useState<SettingsTab>("general");
  const devDetails = useDevDetails();
  const [eco, setEco] = useState<EcosystemStatus | null>(null);
  const [ecoBusy, setEcoBusy] = useState(false);
  const [ecoMsg, setEcoMsg] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<EcosystemUpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [applyingUpdate, setApplyingUpdate] = useState(false);

  const [query, setQuery] = useState("");
  const [visibleCount, setVisibleCount] = useState(MAX_MENU_OPTIONS);
  const [capture, setCapture] = useState<{ id: string; op: "replace" | "append" } | null>(null);
  const [captureError, setCaptureError] = useState<string | null>(null);
  const [resetConfirm, setResetConfirm] = useState(false);

  const isOpen = open || internalOpen;
  const prevOpenRef = useRef(open);

  // Explicit App prop opens the General tab; event opens can request a tab.
  useEffect(() => {
    if (open && !prevOpenRef.current) {
      setInternalOpen(false);
      setActiveTab("general");
    }
    prevOpenRef.current = open;
  }, [open]);

  useEffect(() => {
    const onOpenSettings = (e: Event) => {
      const detail = (e as CustomEvent<OpenSettingsDetail>).detail;
      setInternalOpen(true);
      setActiveTab(detail?.tab === "shortcuts" ? "shortcuts" : "general");
    };
    window.addEventListener(OPEN_SETTINGS_EVENT, onOpenSettings);
    return () => window.removeEventListener(OPEN_SETTINGS_EVENT, onOpenSettings);
  }, []);

  useEffect(() => {
    if (isOpen) return;
    setQuery("");
    setCapture(null);
    setCaptureError(null);
    setResetConfirm(false);
    setVisibleCount(MAX_MENU_OPTIONS);
  }, [isOpen]);

  useEffect(() => {
    setQuery("");
    setCapture(null);
    setCaptureError(null);
    setResetConfirm(false);
    setVisibleCount(MAX_MENU_OPTIONS);
  }, [activeTab]);

  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (capture) {
        e.preventDefault();
        e.stopPropagation();
        setCapture(null);
        setCaptureError(null);
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      setInternalOpen(false);
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [isOpen, capture, onClose]);

  useEffect(() => {
    if (!isOpen || !inTauri) return;
    let cancelled = false;
    setEcoMsg(null);
    api
      .ecosystemStatus()
      .then((res) => {
        if (!cancelled) setEco(res);
      })
      .catch(() => {
        /* best effort */
      });
    api
      .checkEcosystemUpdate()
      .then((res) => {
        if (!cancelled) setUpdateInfo(res);
      })
      .catch(() => {
        /* silent when offline */
      });
    return () => {
      cancelled = true;
    };
  }, [isOpen]);

  // Mute shell chord dispatch while a chord is being recorded.
  useEffect(() => {
    setChordCaptureActive(isOpen && activeTab === "shortcuts" && capture !== null);
    return () => setChordCaptureActive(false);
  }, [isOpen, activeTab, capture]);

  // Keybinding capture: the next valid chord is recorded, Esc cancels.
  useEffect(() => {
    if (!isOpen || activeTab !== "shortcuts" || !capture) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat || e.isComposing) return;
      if (e.key === "Escape") {
        setCapture(null);
        setCaptureError(null);
        return;
      }
      const chord = chordFromEvent(e);
      if (!chord) return;
      if (!isValidChord(chord)) {
        setCaptureError("En az bir değiştirici tuş (Ctrl, Alt veya Shift) gerekli. İptal için Esc.");
        return;
      }
      const controller = keybindingsRef.current;
      const res =
        capture.op === "replace"
          ? controller.setCommandChords(capture.id, [chord])
          : controller.addChord(capture.id, chord);
      if (!res.ok) {
        setCaptureError(res.error ?? "Kısayol atanamadı.");
        return;
      }
      setCapture(null);
      setCaptureError(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [isOpen, activeTab, capture]);

  const commandRows = useMemo(
    () => filterCommandsForSettings(COMMANDS, keybindings.bindings, query),
    [keybindings.bindings, query],
  );

  const groupedRows = useMemo(() => {
    const visible = commandRows.slice(0, visibleCount);
    const map = new Map<string, { heading: string; order: number; rows: typeof visible }>();
    for (const row of visible) {
      const command = row.command;
      let group = map.get(command.group);
      if (!group) {
        group = { heading: command.group, order: command.groupOrder, rows: [] };
        map.set(command.group, group);
      }
      group.rows.push(row);
    }
    return [...map.values()].sort((a, b) => a.order - b.order);
  }, [commandRows, visibleCount]);

  const handleInstallPath = async () => {
    if (!inTauri || ecoBusy) return;
    setEcoBusy(true);
    setEcoMsg(null);
    try {
      const msg = await api.installEcosystemToPath();
      setEcoMsg(msg);
      pushConsole(`✓ ${msg}`);
      const refreshed = await api.ecosystemStatus();
      setEco(refreshed);
    } catch (e) {
      const err = `PATH eşitleme hatası: ${String(e)}`;
      setEcoMsg(err);
      pushConsole(`✖ ${err}`);
    } finally {
      setEcoBusy(false);
    }
  };

  const handleCheckUpdate = async () => {
    if (!inTauri || checkingUpdate) return;
    setCheckingUpdate(true);
    setUpdateInfo(null);
    try {
      const res = await api.checkEcosystemUpdate();
      setUpdateInfo(res);
    } catch (e) {
      setUpdateInfo({
        current: eco?.studioVersion ?? pkg.version,
        latest: null,
        updateAvailable: false,
        url: "https://github.com/RobloxPro1453/uw-lang/releases",
        error: String(e),
      });
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleApplyUpdate = async () => {
    if (!inTauri || applyingUpdate) return;
    setApplyingUpdate(true);
    setEcoMsg(null);
    try {
      const msg = await api.applyEcosystemUpdate();
      setEcoMsg(msg);
      pushConsole(`✓ ${msg}`);
    } catch (e) {
      const err = `Güncelleme hatası: ${String(e)}`;
      setEcoMsg(err);
      pushConsole(`✖ ${err}`);
    } finally {
      setApplyingUpdate(false);
    }
  };

  const startCapture = (id: string, op: "replace" | "append") => {
    setCapture({ id, op });
    setCaptureError(null);
    setResetConfirm(false);
  };

  const storageLabel = keybindings.storagePath
    ? `JSON: ${keybindings.storagePath}`
    : keybindings.storageKind === "resolving"
      ? "JSON yolu hazırlanıyor…"
      : "JSON: yerel depolama (masaüstünde keybindings.json)";
  const status = keybindings.status;
  const statusColor =
    status.kind === "error" ? "var(--error)" : status.kind === "saved" ? "var(--success)" : "var(--muted)";
  const statusText =
    status.kind === "idle"
      ? null
      : status.kind === "saving"
        ? "Kaydediliyor…"
        : status.message;
  const captureTitle = capture ? COMMANDS.find((c) => c.id === capture.id)?.title ?? capture.id : null;
  const closeDialog = () => {
    setInternalOpen(false);
    onClose();
  };

  if (!isOpen) return null;

  const dialogWidth = activeTab === "shortcuts" ? "min(760px, calc(100vw - 32px))" : "min(560px, calc(100vw - 32px))";

  return (
    <div
      className="uw-dialog-overlay"
      onDoubleClick={(e) => e.stopPropagation()}
      onMouseDown={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget) closeDialog();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Ayarlar"
        className="uw-dialog"
        style={{ width: dialogWidth }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="uw-dialog-header">
          <span>{activeTab === "shortcuts" ? "Ayarlar · Kısayollar" : "Ayarlar"}</span>
          <button
            type="button"
            className="uw-btn uw-btn-ghost uw-btn-sm"
            aria-label="Kapat"
            onClick={closeDialog}
          >
            <X size={13} />
          </button>
        </div>

        <div
          role="tablist"
          aria-label="Ayar bölümleri"
          style={{
            display: "flex",
            alignItems: "center",
            gap: 2,
            padding: "0 10px",
            background: "var(--toolbar-bg)",
            borderBottom: "1px solid var(--border)",
          }}
        >
          {SETTINGS_TABS.map((tab) => {
            const selected = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={selected}
                onClick={() => {
                  if (!selected) setActiveTab(tab.id);
                }}
                style={{
                  border: "none",
                  borderBottom: selected ? "2px solid var(--accent)" : "2px solid transparent",
                  background: selected ? "var(--surface-hover)" : "transparent",
                  color: selected ? "var(--text-strong)" : "var(--muted)",
                  fontSize: "var(--fs-md)",
                  fontWeight: selected ? 600 : 400,
                  padding: "6px 10px 4px",
                  cursor: selected ? "default" : "pointer",
                  borderRadius: 0,
                }}
              >
                {tab.label}
              </button>
            );
          })}
        </div>

        <div className="uw-dialog-body" style={{ gap: activeTab === "general" ? 16 : 10 }}>
          {activeTab === "general" ? (
            <>
              <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: "var(--fs-md)", color: "var(--text)", order: 99 }}>
                <input
                  type="checkbox"
                  checked={devDetails}
                  onChange={(e) => setDevDetails(e.target.checked)}
                />
                Geliştirici ayrıntılarını göster
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>(kit satırları, kilit tahmini, ham kaynak)</span>
              </label>
              {/* Section 1: Theme */}
              <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  <BrandLogo theme={theme} size={28} />
                  <div>
                    <div className="uw-display-title" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>
                      Tema
                    </div>
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                      Tüm panellere, kod editörüne ve haritaya anında uygulanır.
                    </div>
                  </div>
                </div>

                <div
                  style={{
                    display: "grid",
                    gridTemplateColumns: "1fr 1fr",
                    gap: 8,
                  }}
                >
                  {THEME_OPTIONS.map((opt) => {
                    const selected = themePref === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        aria-pressed={selected}
                        onClick={() => setTheme(opt.id)}
                        style={{
                          display: "flex",
                          flexDirection: "column",
                          gap: 5,
                          padding: "9px 11px",
                          textAlign: "left",
                          background: selected ? "var(--list-selected)" : "var(--surface)",
                          border: selected
                            ? "1px solid var(--list-selected-border)"
                            : "1px solid var(--border)",
                          borderRadius: 3,
                          cursor: "pointer",
                          color: "var(--text)",
                        }}
                      >
                        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <span
                            style={{
                              fontSize: "var(--fs-md)",
                              fontWeight: 600,
                              color: "var(--text-strong)",
                              display: "inline-flex",
                              alignItems: "center",
                              gap: 5,
                            }}
                          >
                            {opt.name}
                            {selected && <Check size={12} style={{ color: "var(--accent)" }} />}
                          </span>
                          <div style={{ display: "flex", gap: 2 }}>
                            {opt.swatches.map((hex, i) => (
                              <span
                                key={i}
                                aria-hidden
                                style={{
                                  width: 11,
                                  height: 11,
                                  borderRadius: 2,
                                  background: hex,
                                  border: "1px solid rgba(128,128,128,0.35)",
                                }}
                              />
                            ))}
                          </div>
                        </div>
                        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.4 }}>
                          {opt.desc}
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Section 2: Unified UW Ecosystem (CLI + Studio + PATH + GitHub Updates) */}
              <div
                style={{
                  borderTop: "1px solid var(--border)",
                  paddingTop: 14,
                  display: "flex",
                  flexDirection: "column",
                  gap: 10,
                }}
              >
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                  <div>
                    <div className="uw-display-title" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>
                      UW Ekosistemi & Güncelleme
                    </div>
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                      Tek çatı altında <span className="mono">uw</span> CLI, <span className="mono">uw studio</span> ve otomatik GitHub sürüm denetimi.
                    </div>
                  </div>
                  {eco && (
                    <span
                      className="mono"
                      style={{
                        fontSize: "var(--fs-xs)",
                        padding: "2px 6px",
                        borderRadius: 2,
                        border: "1px solid var(--border)",
                        background: "var(--surface)",
                        color: "var(--muted)",
                        flexShrink: 0,
                      }}
                    >
                      {eco.channel === "dev" ? "Geliştirme" : "Kurulu"} · v{eco.studioVersion}
                    </span>
                  )}
                </div>

                {inTauri ? (
                  <>
                    <div
                      className="uw-card"
                      style={{
                        display: "grid",
                        gridTemplateColumns: "92px 1fr",
                        rowGap: 5,
                        columnGap: 10,
                        fontSize: "var(--fs-sm)",
                      }}
                    >
                      <span style={{ color: "var(--muted)" }}>UW CLI</span>
                      <span className="mono" style={{ color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={eco?.uwPath ?? undefined}>
                        {eco ? (eco.uwVersion ?? "bulunamadı") : "kontrol ediliyor…"}
                        {eco?.uwPath ? `  (${eco.uwPath})` : ""}
                      </span>
                      <span style={{ color: "var(--muted)" }}>PATH Durumu</span>
                      <span style={{ color: eco?.inPath ? "var(--success)" : "var(--muted)" }}>
                        {eco?.inPath
                          ? `Hazır (${eco.installBinDir})`
                          : `Eşitlenmedi — aşağıdan tek tıkla kurulabilir`}
                      </span>
                    </div>

                    <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
                      <button
                        type="button"
                        className="uw-btn"
                        disabled={ecoBusy}
                        onClick={() => void handleInstallPath()}
                        title="uw.exe ve uw-studio.exe dosyalarını tek klasöre eşitleyip kullanıcı PATH'ine ekler"
                      >
                        <Terminal size={13} />
                        {ecoBusy ? "Eşitleniyor…" : "PATH'e Kur / Eşitle (uw + uw studio)"}
                      </button>
                      <button
                        type="button"
                        className="uw-btn"
                        disabled={checkingUpdate}
                        onClick={() => void handleCheckUpdate()}
                      >
                        {checkingUpdate ? (
                          <RefreshCw size={13} className="uw-spin" />
                        ) : (
                          <Download size={13} />
                        )}
                        {checkingUpdate ? "Denetleniyor…" : "GitHub Sürümünü Denetle"}
                      </button>
                    </div>

                    {ecoMsg && (
                      <div style={{ fontSize: "var(--fs-sm)", color: "var(--text)", lineHeight: 1.45 }}>
                        {ecoMsg}
                      </div>
                    )}

                    {updateInfo && (
                      <div
                        className="uw-card"
                        style={{
                          fontSize: "var(--fs-sm)",
                          lineHeight: 1.5,
                          color: updateInfo.error
                            ? "var(--muted)"
                            : updateInfo.updateAvailable
                              ? "var(--text-strong)"
                              : "var(--success)",
                        }}
                      >
                        {updateInfo.error ? (
                          <span>{updateInfo.error}</span>
                        ) : updateInfo.updateAvailable ? (
                          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10, flexWrap: "wrap" }}>
                            <span>
                              Yeni sürüm hazır: <strong>{updateInfo.latest}</strong> (mevcut v{updateInfo.current}).
                            </span>
                            <button
                              type="button"
                              className="uw-btn uw-btn-primary"
                              disabled={applyingUpdate}
                              onClick={() => void handleApplyUpdate()}
                              style={{ height: 24, padding: "0 10px", fontSize: "var(--fs-sm)" }}
                            >
                              {applyingUpdate ? (
                                <RefreshCw size={12} className="uw-spin" />
                              ) : (
                                <Download size={12} />
                              )}
                              {applyingUpdate ? "Güncelleniyor…" : "Şimdi Güncelle"}
                            </button>
                          </div>
                        ) : (
                          <span>
                            En güncel sürüm kullanılıyor (v{updateInfo.current}
                            {updateInfo.latest ? `, GitHub: ${updateInfo.latest}` : ""}).
                          </span>
                        )}
                      </div>
                    )}
                  </>
                ) : (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                    PATH kurulumu ve GitHub sürüm denetimi masaüstü uygulamasında etkindir.
                  </div>
                )}
              </div>
            </>
          ) : (
            <>
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.45 }}>
                Komutların klavye kısayollarını değiştirin. Değişiklikler{" "}
                <span className="mono">keybindings.json</span> dosyasına kaydedilir; çakışan atamalar reddedilir.
              </div>
              <div className="uw-search">
                <Search size={12} style={{ color: "var(--muted)", flexShrink: 0 }} />
                <input
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setVisibleCount(MAX_MENU_OPTIONS);
                  }}
                  placeholder="Komut ara… (ad, kimlik, grup veya kısayol)"
                  aria-label="Kısayol komutu ara"
                />
              </div>
              {(capture || captureError) && (
                <div
                  role="status"
                  style={{
                    padding: "6px 10px",
                    border: "1px solid var(--border)",
                    borderRadius: 3,
                    background: captureError ? "var(--error-soft)" : "var(--accent-soft)",
                    fontSize: "var(--fs-sm)",
                    color: captureError ? "var(--error)" : "var(--text-strong)",
                    lineHeight: 1.45,
                  }}
                >
                  {captureError ??
                    `“${captureTitle ?? ""}” için ${capture?.op === "replace" ? "yeni kısayol" : "alternatif kısayol"} bekleniyor — tuşa basın, iptal için Esc.`}
                </div>
              )}
              <div
                role="list"
                aria-label="Komutlar ve kısayollar"
                style={{
                  maxHeight: "min(380px, 46vh)",
                  overflowY: "auto",
                  border: "1px solid var(--border)",
                  borderRadius: 3,
                  background: "var(--surface)",
                }}
              >
                {commandRows.length === 0 ? (
                  <div style={{ padding: "18px 12px", color: "var(--muted)", textAlign: "center", fontSize: "var(--fs-md)" }}>
                    Eşleşen komut yok.
                  </div>
                ) : (
                  groupedRows.map((group, groupIndex) => (
                    <div key={group.heading}>
                      <div
                        style={{
                          padding: "7px 10px 3px",
                          fontSize: "var(--fs-xs)",
                          fontWeight: 600,
                          textTransform: "uppercase",
                          letterSpacing: "0.05em",
                          color: "var(--faint)",
                          borderTop: groupIndex > 0 ? "1px solid var(--border)" : "none",
                        }}
                      >
                        {group.heading}
                      </div>
                      {group.rows.map(({ command, keys }) => {
                        const isCapturing = capture?.id === command.id;
                        const defaults = defaultKeysFor(command.id);
                        const modified = keys.join(",") !== defaults.join(",");
                        return (
                          <div
                            key={command.id}
                            role="listitem"
                            style={{
                              display: "flex",
                              alignItems: "center",
                              justifyContent: "space-between",
                              gap: 10,
                              padding: "5px 10px",
                              fontSize: "var(--fs-md)",
                              background: isCapturing ? "var(--surface-hover)" : "transparent",
                            }}
                          >
                            <div style={{ ...ellipsis, flex: 1, display: "flex", flexDirection: "column", gap: 1 }}>
                              <span style={{ ...ellipsis, color: "var(--text-strong)" }}>{command.title}</span>
                              <span style={{ ...ellipsis, color: "var(--faint)", fontSize: "var(--fs-xs)" }}>{command.id}</span>
                            </div>
                            <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end" }}>
                              {isCapturing ? (
                                <span style={{ fontSize: "var(--fs-sm)", color: "var(--accent)", fontWeight: 600 }}>Tuşa basın…</span>
                              ) : keys.length === 0 ? (
                                <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", fontStyle: "italic" }}>atanmadı</span>
                              ) : (
                                keys.map((chord) => (
                                  <span key={chord} style={{ display: "inline-flex", alignItems: "center", gap: 1 }}>
                                    <kbd>{chord}</kbd>
                                    <button
                                      type="button"
                                      title={`${chord} kısayolunu kaldır`}
                                      aria-label={`${command.title}: ${chord} kısayolunu kaldır`}
                                      onClick={() => keybindings.removeChord(command.id, chord)}
                                      style={{
                                        border: "none",
                                        background: "transparent",
                                        color: "var(--muted)",
                                        cursor: "pointer",
                                        padding: "0 2px",
                                        fontSize: "var(--fs-md)",
                                        lineHeight: 1,
                                      }}
                                    >
                                      ×
                                    </button>
                                  </span>
                                ))
                              )}
                              <button
                                type="button"
                                className="uw-btn uw-btn-sm"
                                title="Bu komutun kısayolunu yeni basacağınız tuşla değiştir"
                                aria-label={`${command.title}: kısayolu değiştir`}
                                onClick={() => startCapture(command.id, "replace")}
                                style={{ height: 20, padding: "0 6px", fontSize: "var(--fs-xs)" }}
                              >
                                Değiştir
                              </button>
                              <button
                                type="button"
                                className="uw-btn uw-btn-ghost uw-btn-sm"
                                title="Alternatif kısayol ekle"
                                aria-label={`${command.title}: alternatif kısayol ekle`}
                                onClick={() => startCapture(command.id, "append")}
                                style={{ height: 20, padding: "0 5px", fontSize: "var(--fs-sm)" }}
                              >
                                +
                              </button>
                              {modified && (
                                <button
                                  type="button"
                                  className="uw-btn uw-btn-ghost uw-btn-sm"
                                  title="Bu komutu varsayılan kısayoluna döndür"
                                  aria-label={`${command.title}: varsayılan kısayola sıfırla`}
                                  onClick={() => {
                                    setCapture(null);
                                    setCaptureError(null);
                                    keybindings.resetCommand(command.id);
                                  }}
                                  style={{ height: 20, padding: "0 5px", fontSize: "var(--fs-xs)" }}
                                >
                                  Sıfırla
                                </button>
                              )}
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  ))
                )}
              </div>
              {commandRows.length > visibleCount && (
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  onClick={() => setVisibleCount((n) => n + MAX_MENU_OPTIONS)}
                  style={{ alignSelf: "flex-start" }}
                >
                  {CONTINUATION_LABEL} ({commandRows.length - visibleCount} komut)
                </button>
              )}
              <div
                style={{
                  border: "1px solid var(--border)",
                  borderRadius: 3,
                  background: "var(--toolbar-bg)",
                  padding: "6px 10px",
                  display: "flex",
                  flexDirection: "column",
                  gap: 4,
                  fontSize: "var(--fs-xs)",
                  color: "var(--muted)",
                }}
              >
                {statusText && (
                  <div role="status" style={{ color: statusColor, lineHeight: 1.4, wordBreak: "break-word" }}>
                    {statusText}
                  </div>
                )}
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                  <span style={{ ...ellipsis, flex: 1 }} title={keybindings.storagePath ?? undefined}>
                    {storageLabel}
                  </span>
                  <button
                    type="button"
                    className="uw-btn uw-btn-ghost uw-btn-sm"
                    title="Bütün kısayolları varsayılanlara döndür"
                    onClick={() => {
                      if (!resetConfirm) {
                        setResetConfirm(true);
                        return;
                      }
                      setResetConfirm(false);
                      setCapture(null);
                      setCaptureError(null);
                      keybindings.resetAll();
                    }}
                    style={{ height: 20, padding: "0 6px", fontSize: "var(--fs-xs)", flexShrink: 0, color: resetConfirm ? "var(--error)" : undefined }}
                  >
                    {resetConfirm ? "Emin misiniz? Tümünü Sıfırla" : "Tümünü Sıfırla"}
                  </button>
                </div>
              </div>
            </>
          )}
        </div>

        <div className="uw-dialog-footer">
          <button type="button" className="uw-btn uw-btn-primary" onClick={closeDialog}>
            Tamam
          </button>
        </div>
      </div>
    </div>
  );
}
