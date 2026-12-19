// Clean centered status / empty state — zero vertical side bars, zero nested boxes.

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
  const resolvedLabel = actionLabel ?? (isNoWorkspacePrompt ? "Klasör Aç…" : undefined);
  const resolvedAction = onAction ?? (isNoWorkspacePrompt ? () => void openFolderDialog() : undefined);

  const isError = icon === "error";

  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 32,
        background: "var(--bg)",
      }}
    >
      <div
        style={{
          maxWidth: 420,
          width: "100%",
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          textAlign: "center",
          gap: 6,
        }}
      >
        <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: isError ? "var(--error)" : "var(--text-strong)" }}>
          {title}
        </div>
        {body && (
          <div style={{ fontSize: "var(--fs-md)", lineHeight: 1.55, color: "var(--muted)", whiteSpace: "pre-wrap" }}>
            {body}
          </div>
        )}
        {resolvedLabel && resolvedAction && (
          <div style={{ marginTop: 8 }}>
            <button type="button" className="uw-btn uw-btn-primary" onClick={resolvedAction}>
              {resolvedLabel}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
