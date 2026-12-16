// Settings modal dialog:
// 1. Clean 2x2 Theme Picker: Koyu · Açık · UWLang · Sistem (follows OS preference)
// 2. Unified UW Ecosystem & Auto-Update panel: CLI/Studio versions, channel,
//    one-click PATH install/sync (`uw` + `uw studio`), and GitHub Release check.

import { useEffect, useState } from "react";
import { Check, Download, RefreshCw, Terminal, X } from "lucide-react";
import { api, inTauri, type EcosystemStatus, type EcosystemUpdateInfo } from "../api";
import { useStudio, type ThemePreference } from "../store";
import pkg from "../../package.json";
import BrandLogo from "./BrandLogo";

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

export default function SettingsDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const { theme, themePref, setTheme, pushConsole } = useStudio();
  const [eco, setEco] = useState<EcosystemStatus | null>(null);
  const [ecoBusy, setEcoBusy] = useState(false);
  const [ecoMsg, setEcoMsg] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<EcosystemUpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [applyingUpdate, setApplyingUpdate] = useState(false);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, onClose]);

  useEffect(() => {
    if (!open || !inTauri) return;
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
  }, [open]);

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

  if (!open) return null;

  return (
    <div
      className="uw-dialog-overlay"
      onDoubleClick={(e) => e.stopPropagation()}
      onMouseDown={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Ayarlar"
        className="uw-dialog"
        style={{ width: "min(560px, calc(100vw - 32px))" }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="uw-dialog-header">
          <span>Ayarlar</span>
          <button
            type="button"
            className="uw-btn uw-btn-ghost uw-btn-sm"
            aria-label="Kapat"
            onClick={onClose}
          >
            <X size={13} />
          </button>
        </div>

        <div className="uw-dialog-body" style={{ gap: 16 }}>
          {/* Section 1: Theme */}
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <BrandLogo theme={theme} size={28} />
              <div>
                <div className="uw-display-title" style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)" }}>
                  Tema
                </div>
                <div style={{ fontSize: 11.5, color: "var(--muted)" }}>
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
                          fontSize: 12.5,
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
                    <div style={{ fontSize: 11, color: "var(--muted)", lineHeight: 1.4 }}>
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
                <div className="uw-display-title" style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)" }}>
                  UW Ekosistemi & Güncelleme
                </div>
                <div style={{ fontSize: 11.5, color: "var(--muted)" }}>
                  Tek çatı altında <span className="mono">uw</span> CLI, <span className="mono">uw studio</span> ve otomatik GitHub sürüm denetimi.
                </div>
              </div>
              {eco && (
                <span
                  className="mono"
                  style={{
                    fontSize: 10.5,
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
                    fontSize: 11.5,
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
                  <div style={{ fontSize: 11.5, color: "var(--text)", lineHeight: 1.45 }}>
                    {ecoMsg}
                  </div>
                )}

                {updateInfo && (
                  <div
                    className="uw-card"
                    style={{
                      fontSize: 11.5,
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
                          style={{ height: 24, padding: "0 10px", fontSize: 11.5 }}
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
              <div style={{ fontSize: 11.5, color: "var(--muted)" }}>
                PATH kurulumu ve GitHub sürüm denetimi masaüstü uygulamasında etkindir.
              </div>
            )}
          </div>
        </div>

        <div className="uw-dialog-footer">
          <button type="button" className="uw-btn uw-btn-primary" onClick={onClose}>
            Tamam
          </button>
        </div>
      </div>
    </div>
  );
}
