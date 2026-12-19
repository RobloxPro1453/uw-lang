// Quiet 24px Status Bar (supports Kurumsal Koyu, Kurumsal Açık, Warband Klasik).

import { useEffect, useState, type CSSProperties } from "react";
import { ArrowUpCircle, Loader2, Redo2, Undo2 } from "lucide-react";
import { api, inTauri, severityOf } from "../api";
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
    themePref,
    openPanel,
    openFolderDialog,
    historyState,
    historyUndo,
    historyRedo,
  } = useStudio();

  const [availableUpdate, setAvailableUpdate] = useState<string | null>(null);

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

  const modeLabel =
    workspaceMode === "uw"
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
      {/* Left */}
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
          {modeLabel && <span style={{ color: "var(--faint)" }}>· {modeLabel}</span>}
        </button>

        {mod && (
          <span
            style={{
              ...segBtn,
              cursor: "default",
              color: "var(--faint)",
              borderRight: "1px solid var(--border)",
            }}
          >
            {mod.blockCount.toLocaleString("tr-TR")} blok · {mod.recordCount.toLocaleString("tr-TR")} kayıt
          </span>
        )}

        {jobLabel && (
          <span style={{ ...segBtn, cursor: "default", color: "var(--text)" }}>
            <Loader2 size={11} className="uw-spin" />
            <span>{jobLabel}</span>
          </span>
        )}
      </div>

      {/* Right */}
      <div style={{ display: "flex", alignItems: "center", flexShrink: 0 }}>
        <button
          type="button"
          title={
            historyState.canUndo
              ? `Geri al: ${historyState.undoLabel ?? ""} (Ctrl+Z)`
              : "Geri alınacak adım yok"
          }
          aria-label={historyState.canUndo ? `Geri al: ${historyState.undoLabel ?? ""}` : "Geri al"}
          disabled={!historyState.canUndo || historyState.busy}
          onClick={() => void historyUndo()}
          style={{
            ...segBtn,
            borderLeft: "1px solid var(--border)",
            opacity: historyState.canUndo && !historyState.busy ? 1 : 0.45,
            cursor: historyState.canUndo && !historyState.busy ? "pointer" : "default",
          }}
        >
          <Undo2 size={12} />
          <span>Geri Al</span>
        </button>
        <button
          type="button"
          title={
            historyState.canRedo
              ? `Yinele: ${historyState.redoLabel ?? ""} (Ctrl+Y)`
              : "Yinelenebilecek adım yok"
          }
          aria-label={historyState.canRedo ? `Yinele: ${historyState.redoLabel ?? ""}` : "Yinele"}
          disabled={!historyState.canRedo || historyState.busy}
          onClick={() => void historyRedo()}
          style={{
            ...segBtn,
            opacity: historyState.canRedo && !historyState.busy ? 1 : 0.45,
            cursor: historyState.canRedo && !historyState.busy ? "pointer" : "default",
          }}
        >
          <Redo2 size={12} />
          <span>Yinele</span>
        </button>
        {historyState.dirty && (
          <span
            style={{ ...segBtn, cursor: "default", color: "var(--warning)" }}
            title={
              historyState.trimmedCount > 0
                ? `Kaydedilmemiş geçmiş adımı var; daha eski ${historyState.trimmedCount} adım atıldı.`
                : "Kaydedilmemiş geçmiş adımı var"
            }
          >
            ● Değişti
          </span>
        )}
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

        {availableUpdate && (
          <button
            type="button"
            title={`Yeni UW sürümü hazır (${availableUpdate}) — güncellemek için tıklayın`}
            onClick={onOpenSettings}
            style={{
              ...segBtn,
              borderLeft: "1px solid var(--border)",
              color: "var(--accent)",
              fontWeight: 500,
            }}
          >
            <ArrowUpCircle size={12} />
            <span>{availableUpdate} hazır</span>
          </button>
        )}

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
