// 22px bottom status bar: workspace/mod summary + running job on the left,
// diagnostics summary (opens Problems), theme and brand on the right.

import { useState, type CSSProperties } from "react";
import { AlertTriangle, Check, FolderOpen, Info, Loader2, XCircle } from "lucide-react";
import { severityOf } from "../api";
import { baseName } from "../lib/paths";
import { useStudio } from "../store";

const segment: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 5,
  whiteSpace: "nowrap",
};

export default function StatusBar() {
  const { workspace, mod, diagnostics, checkState, jobLabel, theme, setTheme, openPanel, openFolderDialog } = useStudio();
  const [hover, setHover] = useState(false);

  // Şiddet normalizasyonu tek kaynaktan (`api.severityOf`): Problems paneli,
  // ActivityBar rozeti ve burası aynı sayıları söyler.
  const errors = diagnostics.filter((d) => severityOf(d) === "error").length;
  const warnings = diagnostics.filter((d) => severityOf(d) === "warning").length;
  const infos = diagnostics.length - errors - warnings;
  const hasProblems = diagnostics.length > 0;
  // "Sorun yok" yalnız son kontrol gerçekten temiz bittiyse söylenir:
  // idle (hiç koşulmadı) ve running durumlarında boş liste temiz demek
  // değildir; failed durumu hata olarak gösterilir.
  const showCheckButton = hasProblems || workspace !== null;

  return (
    <footer
      style={{
        height: 22,
        flexShrink: 0,
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        padding: "0 8px",
        background: "var(--chrome)",
        borderTop: "1px solid var(--border)",
        color: "var(--muted)",
        fontSize: 12,
        overflow: "hidden",
      }}
    >
      <style>{`@keyframes uw-spin{to{transform:rotate(360deg)}}.uw-spin{animation:uw-spin 1s linear infinite}`}</style>

      {/* left */}
      <div style={{ display: "flex", alignItems: "center", gap: 14, minWidth: 0 }}>
        <button
          type="button"
          title={workspace ? `${workspace} — klasör değiştirmek için tıklayın` : "Mod klasörü aç"}
          onClick={() => void openFolderDialog()}
          style={{
            ...segment,
            border: "none",
            background: "transparent",
            padding: "0 4px",
            height: 22,
            borderRadius: 3,
            color: workspace ? "var(--text)" : "var(--faint)",
            fontSize: 12,
            cursor: "pointer",
            minWidth: 0,
          }}
        >
          <FolderOpen size={13} style={{ flexShrink: 0 }} />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
            {workspace ? baseName(workspace) : "Klasör açılmadı"}
          </span>
        </button>
        {mod && (
          <span style={segment}>
            {mod.blockCount} blok • {mod.recordCount} kayıt
          </span>
        )}
        {jobLabel && (
          <span style={{ ...segment, color: "var(--link)" }}>
            <Loader2 size={12} className="uw-spin" style={{ flexShrink: 0 }} />
            {jobLabel}
          </span>
        )}
      </div>

      {/* right */}
      <div style={{ display: "flex", alignItems: "center", gap: 14, flexShrink: 0 }}>
        {showCheckButton && (
          <button
            type="button"
            title="Sorunlar panelini aç"
            onClick={() => openPanel("problems", { title: "Sorunlar" })}
            onMouseEnter={() => setHover(true)}
            onMouseLeave={() => setHover(false)}
            style={{
              ...segment,
              padding: "0 4px",
              height: 22,
              border: "none",
              borderRadius: 3,
              background: hover ? "var(--surface-hover)" : "transparent",
              color: "var(--muted)",
              fontSize: 12,
              cursor: "pointer",
            }}
          >
            {hasProblems ? (
              <>
                {errors > 0 && (
                  <>
                    <XCircle size={13} style={{ color: "var(--error)", flexShrink: 0 }} />
                    <span>{errors}</span>
                  </>
                )}
                {warnings > 0 && (
                  <>
                    <AlertTriangle size={13} style={{ color: "var(--warning)", flexShrink: 0 }} />
                    <span>{warnings}</span>
                  </>
                )}
                {infos > 0 && (
                  <>
                    <Info size={13} style={{ color: "var(--link)", flexShrink: 0 }} />
                    <span>{infos}</span>
                  </>
                )}
              </>
            ) : checkState.status === "running" ? (
              <>
                <Loader2 size={13} className="uw-spin" style={{ flexShrink: 0 }} />
                <span>kontrol ediliyor…</span>
              </>
            ) : checkState.status === "failed" ? (
              <>
                <XCircle size={13} style={{ color: "var(--error)", flexShrink: 0 }} />
                <span>kontrol çalışmadı</span>
              </>
            ) : checkState.status === "clean" ? (
              <>
                <Check size={13} style={{ flexShrink: 0 }} />
                <span>sorun yok</span>
              </>
            ) : (
              <>
                <Info size={13} style={{ flexShrink: 0 }} />
                <span>kontrol edilmedi</span>
              </>
            )}
          </button>
        )}
        <button
          type="button"
          title="Temayı değiştir"
          onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
          style={{
            ...segment,
            border: "none",
            background: "transparent",
            padding: "0 4px",
            height: 22,
            color: "var(--muted)",
            fontSize: 12,
            cursor: "pointer",
          }}
        >
          {theme === "dark" ? "Koyu tema" : "Açık tema"}
        </button>
        <span style={{ ...segment, fontWeight: 700, fontSize: 11, letterSpacing: "0.04em" }}>UW</span>
      </div>
    </footer>
  );
}
