// 22px bottom status bar: workspace/mod summary + running job on the left,
// diagnostics summary (opens Problems), theme and brand on the right.

import { useState, type CSSProperties } from "react";
import { AlertTriangle, Check, FolderOpen, Info, Loader2, XCircle } from "lucide-react";
import { useStudio } from "../store";

function baseName(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

const segment: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 5,
  whiteSpace: "nowrap",
};

export default function StatusBar() {
  const { workspace, mod, diagnostics, jobLabel, theme, openPanel } = useStudio();
  const [hover, setHover] = useState(false);

  // `severity` is a plain string from the backend; guard against a missing
  // value so one odd diagnostic cannot crash the (boundary-less) shell.
  const sev = (d: (typeof diagnostics)[number]) => (d.severity ?? "").trim().toLowerCase();
  const errors = diagnostics.filter((d) => sev(d) === "error").length;
  const warnings = diagnostics.filter((d) => sev(d) === "warning").length;
  const infos = diagnostics.length - errors - warnings;
  const hasProblems = diagnostics.length > 0;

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
        <span style={{ ...segment, color: workspace ? "var(--text)" : "var(--faint)", minWidth: 0 }}>
          <FolderOpen size={13} style={{ flexShrink: 0 }} />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
            {workspace ? baseName(workspace) : "Klasör açılmadı"}
          </span>
        </span>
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
        {(hasProblems || (workspace && diagnostics.length === 0)) && (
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
            ) : (
              <>
                <Check size={13} style={{ flexShrink: 0 }} />
                <span>sorun yok</span>
              </>
            )}
          </button>
        )}
        <span style={segment}>{theme === "dark" ? "Koyu tema" : "Açık tema"}</span>
        <span style={{ ...segment, fontWeight: 700, fontSize: 11, letterSpacing: "0.04em" }}>UW</span>
      </div>
    </footer>
  );
}
