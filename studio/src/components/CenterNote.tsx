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
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 10,
        padding: 32,
        textAlign: "center",
        color: "var(--muted)",
      }}
    >
      <div
        style={{
          width: 40,
          height: 40,
          borderRadius: 10,
          display: "grid",
          placeItems: "center",
          background: "var(--surface)",
          border: "1px solid var(--border)",
          color: icon === "error" ? "var(--error)" : "var(--link)",
        }}
      >
        {icon === "error" ? <AlertTriangle size={20} /> : <Info size={20} />}
      </div>
      <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>{title}</div>
      {body && (
        <div
          style={{
            fontSize: 12.5,
            lineHeight: 1.55,
            color: "var(--muted)",
            maxWidth: 440,
            whiteSpace: "pre-wrap",
          }}
        >
          {body}
        </div>
      )}
      {resolvedLabel && resolvedAction && (
        <button
          type="button"
          onClick={resolvedAction}
          style={{
            marginTop: 4,
            display: "inline-flex",
            alignItems: "center",
            gap: 6,
            height: 30,
            padding: "0 14px",
            borderRadius: 5,
            border: "none",
            background: "var(--accent)",
            color: "#fff",
            font: "inherit",
            fontSize: 12.5,
            fontWeight: 600,
            cursor: "pointer",
          }}
        >
          {isNoWorkspacePrompt && <FolderOpen size={14} />}
          {resolvedLabel}
        </button>
      )}
    </div>
  );
}
