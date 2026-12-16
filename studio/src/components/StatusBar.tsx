// Quiet 24px Status Bar (supports Kurumsal Koyu, Kurumsal Açık, Warband Klasik).

import { type CSSProperties } from "react";
import { Loader2 } from "lucide-react";
import { severityOf } from "../api";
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
  fontSize: 11.5,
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
  } = useStudio();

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
        fontSize: 11.5,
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
