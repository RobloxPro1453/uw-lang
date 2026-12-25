// Quiet 24px VS Code-style Status Bar.
// Neutral monochrome chrome; shows open workspace, Pascal/UW mode, piece count,
// running job, diagnostics, console, update notice, and theme name.

import { useEffect, useState, type CSSProperties } from "react";
import { ArrowUpCircle, Eye, Loader2, X } from "lucide-react";
import { api, inTauri, severityOf, type ProjectMeta, type ToolSessionInfo } from "../api";
import { baseName } from "../lib/paths";
import { useStudio } from "../store";

const segBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 24,
  padding: "0 9px",
  border: "none",
  borderRadius: 0,
  background: "transparent",
  color: "var(--muted)",
  fontSize: "var(--fs-sm)",
  fontVariantNumeric: "tabular-nums",
  whiteSpace: "nowrap",
  cursor: "pointer",
};

export default function StatusBar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const {
    workspace,
    workspaceMode,
    mod,
    diagnostics,
    checkState,
    jobLabel,
    activeJob,
    cancelActiveJob,
    watchEnabled,
    setWatchEnabled,
    themePref,
    openPanel,
    openFolderDialog,
  } = useStudio();

  const [availableUpdate, setAvailableUpdate] = useState<string | null>(null);
  const [meta, setMeta] = useState<ProjectMeta | null>(null);
  const [toolSession, setToolSession] = useState<ToolSessionInfo | null>(null);

  useEffect(() => {
    if (!inTauri) return;
    let live = true;
    const pull = () => {
      void api
        .toolSessionsList()
        .then((list) => {
          if (!live) return;
          const interesting =
            list.find((s) => s.status === "running") ??
            list.find((s) => s.changedFiles.length > 0) ??
            null;
          setToolSession(interesting);
        })
        .catch(() => undefined);
    };
    pull();
    let unlisten: (() => void) | undefined;
    api
      .onToolEvent(() => pull())
      .then((u) => {
        if (!live) u();
        else unlisten = u;
      })
      .catch(() => undefined);
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!inTauri || !workspace) {
      setMeta(null);
      return;
    }
    let live = true;
    void api
      .detectProjectMeta(workspace)
      .then((m) => {
        if (live) setMeta(m);
      })
      .catch(() => {
        if (live) setMeta(null);
      });
    return () => {
      live = false;
    };
  }, [workspace]);

  useEffect(() => {
    if (!inTauri) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      api
        .checkEcosystemUpdate()
        .then((res) => {
          if (!cancelled && res.updateAvailable && res.latest) {
            setAvailableUpdate(res.latest);
          }
        })
        .catch(() => {
          /* silent on offline */
        });
    }, 2500);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, []);

  const errors = diagnostics.filter((d) => severityOf(d) === "error").length;
  const warnings = diagnostics.filter((d) => severityOf(d) === "warning").length;

  const modeLabel = meta?.isPascalV4
    ? "Pascal"
    : workspaceMode === "uw"
      ? "UW"
      : workspaceMode === "decompile"
        ? "Decompile"
        : workspaceMode === "compiled"
          ? "Derlenmiş"
          : null;

  const themeLabel =
    themePref === "system"
      ? "Sistem"
      : themePref === "warband"
        ? "UWLang"
        : themePref === "light"
          ? "Açık"
          : "Koyu";

  return (
    <footer
      className="uw-statusbar"
      style={{
        height: 24,
        flexShrink: 0,
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        background: "var(--chrome)",
        borderTop: "1px solid var(--border)",
        color: "var(--muted)",
        fontSize: "var(--fs-sm)",
        overflow: "hidden",
      }}
    >
      <div style={{ display: "flex", alignItems: "center", minWidth: 0 }}>
        <button
          type="button"
          title={workspace ? `${workspace} — klasör değiştirmek için tıklayın` : "Mod klasörü aç"}
          onClick={() => void openFolderDialog()}
          style={{
            ...segBtn,
            color: workspace ? "var(--text)" : "var(--muted)",
            borderRight: "1px solid var(--border)",
            minWidth: 0,
          }}
        >
          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
            {workspace ? baseName(workspace) : "Klasör açık değil"}
          </span>
          {modeLabel ? <span style={{ color: "var(--faint)" }}>· {modeLabel}</span> : null}
        </button>

        {meta && meta.pieceCount > 0 ? (
          <button
            type="button"
            title="Kurulu parçalar"
            onClick={() => openPanel("pieces", { title: "Parçalar" })}
            style={{ ...segBtn, borderRight: "1px solid var(--border)" }}
          >
            {meta.pieceCount} parça
          </button>
        ) : null}

        {mod ? (
          <span style={{ ...segBtn, cursor: "default", color: "var(--faint)", borderRight: "1px solid var(--border)" }}>
            {mod.blockCount.toLocaleString("tr-TR")} blok · {mod.recordCount.toLocaleString("tr-TR")} kayıt
          </span>
        ) : null}

        {toolSession ? (
          <button
            type="button"
            title={toolSession.note}
            onClick={() => openPanel("tools", { title: "Harici Araçlar" })}
            style={{
              ...segBtn,
              borderLeft: "1px solid var(--border)",
              color: toolSession.changedFiles.length > 0 ? "var(--text)" : "var(--muted)",
            }}
          >
            <span>
              {toolSession.toolName} {toolSession.status === "running" ? "açık" : "kapandı"}
              {toolSession.changedFiles.length > 0 ? ` · ${toolSession.changedFiles.length} dosya değişti` : ""}
            </span>
          </button>
        ) : null}

        {activeJob || jobLabel ? (
          <span style={{ ...segBtn, cursor: "default", color: "var(--text)", gap: 6 }}>
            <Loader2 size={11} className="uw-spin" />
            <span>
              {activeJob ? activeJob.label : jobLabel}
              {activeJob?.stage ? ` · ${activeJob.stage}` : ""}
            </span>
            {activeJob ? (
              <button
                type="button"
                title="Çalışan işi iptal et"
                aria-label="İşi iptal et"
                onClick={() => void cancelActiveJob()}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  justifyContent: "center",
                  width: 16,
                  height: 16,
                  padding: 0,
                  border: "none",
                  borderRadius: 2,
                  background: "transparent",
                  color: "var(--muted)",
                  cursor: "pointer",
                }}
              >
                <X size={11} />
              </button>
            ) : null}
          </span>
        ) : null}
      </div>

      <div style={{ display: "flex", alignItems: "center", flexShrink: 0 }}>
        {workspace ? (
          <button
            type="button"
            title={
              watchEnabled
                ? "Watch açık: kayıt sonrası arka planda otomatik kontrol çalışır (kapatmak için tıklayın)"
                : "Watch kapalı: kayıt sonrası otomatik kontrolü açmak için tıklayın"
            }
            onClick={() => setWatchEnabled(!watchEnabled)}
            style={{
              ...segBtn,
              borderLeft: "1px solid var(--border)",
              color: watchEnabled ? "var(--text)" : "var(--muted)",
            }}
          >
            <Eye size={11} />
            <span>Watch: {watchEnabled ? "Açık" : "Kapalı"}</span>
          </button>
        ) : null}

        <button
          type="button"
          title="Sorunlar panelini aç"
          onClick={() => openPanel("problems", { title: "Sorunlar" })}
          style={{
            ...segBtn,
            borderLeft: "1px solid var(--border)",
            color: errors > 0 ? "var(--error)" : warnings > 0 ? "var(--warning)" : "var(--muted)",
          }}
        >
          {errors > 0 || warnings > 0 ? (
            <span>
              Sorunlar ({errors > 0 ? `${errors} hata` : ""}
              {errors > 0 && warnings > 0 ? ", " : ""}
              {warnings > 0 ? `${warnings} uyarı` : ""})
            </span>
          ) : checkState.status === "running" ? (
            <span>Kontrol ediliyor…</span>
          ) : checkState.status === "clean" ? (
            <span>Sorun yok</span>
          ) : (
            <span>Sorunlar</span>
          )}
        </button>

        <button
          type="button"
          title="Konsol çıktısını aç"
          onClick={() => openPanel("console", { title: "Konsol" })}
          style={{ ...segBtn, borderLeft: "1px solid var(--border)" }}
        >
          Konsol
        </button>

        {availableUpdate ? (
          <button
            type="button"
            title={`Yeni UW sürümü hazır (${availableUpdate}) — güncellemek için tıklayın`}
            onClick={onOpenSettings}
            style={{ ...segBtn, borderLeft: "1px solid var(--border)", color: "var(--accent)", fontWeight: 500 }}
          >
            <ArrowUpCircle size={12} />
            <span>{availableUpdate} hazır</span>
          </button>
        ) : null}

        <button
          type="button"
          title="Tema ve görünüm ayarlarını aç"
          onClick={onOpenSettings}
          style={{ ...segBtn, borderLeft: "1px solid var(--border)" }}
        >
          {themeLabel}
        </button>
      </div>
    </footer>
  );
}
