// Shared centered status / empty-state card used across Studio panels.
// Automatically offers a one-click "Mod klasörü aç" action when a panel is
// waiting for a workspace so users are never stranded on a dead empty screen.

import { AlertTriangle, FolderOpen, Info } from "lucide-react";
import { inTauri } from "../api";
import { useStudio } from "../store";

export default function CenterNote({
  icon,
  title,
  body,
  actionLabel,
  onAction,
}: {
  icon: "info" | "error";
  title: string;
  body?: string;
  actionLabel?: string;
  onAction?: () => void;
}) {
  const { workspace, openFolderDialog } = useStudio();
  const isNoWorkspacePrompt =
    !workspace && inTauri && !onAction && /klasör aç/i.test(title);
  const resolvedLabel = actionLabel ?? (isNoWorkspacePrompt ? "Mod klasörü aç" : undefined);
  const resolvedAction = onAction ?? (isNoWorkspacePrompt ? () => void openFolderDialog() : undefined);

  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 32,
        color: "var(--muted)",
      }}
    >
      <div
        className="uw-card"
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 10,
          padding: "24px 28px",
          maxWidth: 440,
          width: "100%",
          textAlign: "center",
        }}
      >
        <div
          style={{
            width: 42,
            height: 42,
            borderRadius: 10,
            display: "grid",
            placeItems: "center",
            background: icon === "error" ? "var(--error-soft)" : "var(--accent-soft)",
            color: icon === "error" ? "var(--error)" : "var(--link)",
          }}
        >
          {icon === "error" ? <AlertTriangle size={20} /> : <Info size={20} />}
        </div>
        <div style={{ fontSize: 14.5, fontWeight: 600, color: "var(--text-strong)" }}>{title}</div>
        {body && (
          <div
            style={{
              fontSize: 12.5,
              lineHeight: 1.55,
              color: "var(--muted)",
              whiteSpace: "pre-wrap",
            }}
          >
            {body}
          </div>
        )}
        {resolvedLabel && resolvedAction && (
          <button
            type="button"
            className="uw-btn uw-btn-primary"
            onClick={resolvedAction}
            style={{ marginTop: 6, height: 32, padding: "0 16px" }}
          >
            {isNoWorkspacePrompt && <FolderOpen size={14} />}
            {resolvedLabel}
          </button>
        )}
      </div>
    </div>
  );
}
