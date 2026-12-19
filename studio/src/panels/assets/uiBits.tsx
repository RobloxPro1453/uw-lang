// Small shared presentational helpers for the S25a Asset Atelier UI.

import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import type { GraphSeverity, UsageStatus } from "./types";

export const READ_ONLY_REASON =
  "Tasarımda kapalı: bu işlem P1/P2 dalgasında (yazma kapsamı dışında)";

export const COLORS = {
  used: "var(--success)",
  unused: "var(--faint)",
  missing: "var(--warning)",
  duplicate: "var(--syn-control)",
  broken: "var(--error)",
} as const;

export function statusColor(status: UsageStatus): string {
  return COLORS[status] ?? "var(--faint)";
}

export function severityColor(sev: GraphSeverity): string {
  return sev === "error" ? "var(--error)" : sev === "warning" ? "var(--warning)" : "var(--link)";
}

export function severityLabel(sev: GraphSeverity): string {
  return sev === "error" ? "HATA" : sev === "warning" ? "UYARI" : "BİLGİ";
}

export function Btn({
  children,
  onClick,
  disabled = false,
  active = false,
  primary = false,
  title,
  style,
}: {
  children: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  active?: boolean;
  primary?: boolean;
  title?: string;
  style?: CSSProperties;
}) {
  return (
    <button
      type="button"
      className={`uw-btn uw-btn-sm${primary ? " uw-btn-primary" : ""}`}
      aria-pressed={active || undefined}
      disabled={disabled}
      title={title}
      onClick={onClick}
      style={{
        ...(active
          ? { background: "var(--list-selected)", borderColor: "var(--accent)", color: "var(--text-strong)" }
          : {}),
        ...style,
      }}
    >
      {children}
    </button>
  );
}

export function Pill({
  children,
  active = false,
  onClick,
  title,
  style,
}: {
  children: ReactNode;
  active?: boolean;
  onClick?: () => void;
  title?: string;
  style?: CSSProperties;
}) {
  return (
    <button
      type="button"
      className={`uw-pill${active ? " active" : ""}`}
      aria-pressed={active}
      title={title}
      onClick={onClick}
      style={{ height: 22, fontSize: "var(--fs-sm)", padding: "0 7px", ...style }}
    >
      {children}
    </button>
  );
}

export function StatusBadge({ status, title }: { status: UsageStatus; title?: string }) {
  const cls =
    status === "used"
      ? "uw-badge uw-badge-success"
      : status === "unused"
        ? "uw-badge"
        : status === "missing"
          ? "uw-badge uw-badge-warning"
          : status === "broken"
            ? "uw-badge uw-badge-error"
            : "uw-badge uw-badge-accent";
  const label =
    status === "used"
      ? "Kullanılıyor"
      : status === "unused"
        ? "Kullanılmıyor"
        : status === "missing"
          ? "Eksik"
          : status === "broken"
            ? "Bozuk"
            : "Çift";
  return (
    <span className={cls} title={title} style={{ whiteSpace: "nowrap" }}>
      {label}
    </span>
  );
}

export function SeverityBadge({ severity }: { severity: GraphSeverity }) {
  const cls =
    severity === "error"
      ? "uw-badge uw-badge-error"
      : severity === "warning"
        ? "uw-badge uw-badge-warning"
        : "uw-badge uw-badge-accent";
  return (
    <span className={cls} style={{ minWidth: 44, justifyContent: "center", whiteSpace: "nowrap" }}>
      {severityLabel(severity)}
    </span>
  );
}

export function SectionTitle({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 6,
        margin: "10px 0 4px",
        fontSize: "var(--fs-xs)",
        fontWeight: 700,
        letterSpacing: 0.6,
        textTransform: "uppercase",
        color: "var(--muted)",
      }}
    >
      <span style={{ flex: 1 }}>{children}</span>
      {right}
    </div>
  );
}

export function KvRow({
  label,
  value,
  mono = true,
  title,
  wrap = false,
}: {
  label: string;
  value: ReactNode;
  mono?: boolean;
  title?: string;
  wrap?: boolean;
}) {
  return (
    <div style={{ display: "flex", gap: 8, fontSize: "var(--fs-sm)", lineHeight: 1.55, padding: "1px 0", alignItems: "baseline" }}>
      <span style={{ color: "var(--muted)", flexShrink: 0, minWidth: 92 }}>{label}</span>
      <span
        className={mono ? "mono" : undefined}
        title={title}
        style={{
          color: "var(--text)",
          flex: 1,
          minWidth: 0,
          wordBreak: wrap ? "break-word" : "normal",
          whiteSpace: wrap ? "pre-wrap" : "nowrap",
          overflow: "hidden",
          textOverflow: wrap ? undefined : "ellipsis",
        }}
      >
        {value}
      </span>
    </div>
  );
}

export function ReadOnlyNote({ children }: { children?: ReactNode }) {
  return (
    <div
      title={READ_ONLY_REASON}
      style={{
        marginTop: 8,
        padding: "5px 8px",
        border: "1px solid var(--border)",
        borderRadius: 2,
        background: "var(--surface-subtle)",
        color: "var(--muted)",
        fontSize: "var(--fs-sm)",
        lineHeight: 1.5,
      }}
    >
      {children ?? "Bu işlem tasarımda kapalı (P1/P2); yazma yalnız BRF/Materyal/Doku sekmelerindeki kayıtlı yollarla yapılır."}
    </div>
  );
}

export const inputStyle: CSSProperties = {
  height: 24,
  fontSize: "var(--fs-sm)",
  padding: "0 6px",
  background: "var(--input-bg)",
  color: "var(--text)",
  border: "1px solid var(--input-border)",
  borderRadius: 2,
  outline: "none",
  minWidth: 0,
};

export const disabledInputStyle: CSSProperties = {
  ...inputStyle,
  opacity: 0.72,
  cursor: "not-allowed",
};

/** Page-size + "Devamı" state for long UI lists (never dump unbounded rows). */
export function usePager<T>(
  items: T[],
  pageSize: number,
  resetKey: string,
): { visible: T[]; hasMore: boolean; remaining: number; loadMore: () => void; showAll: () => void } {
  const [count, setCount] = useState(pageSize);
  useEffect(() => {
    setCount(pageSize);
  }, [resetKey, pageSize]);
  const visible = items.slice(0, count);
  const remaining = Math.max(0, items.length - visible.length);
  return {
    visible,
    hasMore: remaining > 0,
    remaining,
    loadMore: () => setCount((c) => c + pageSize),
    showAll: () => setCount(items.length),
  };
}

export function LoadMore({
  remaining,
  onMore,
  label = "Devamı",
}: {
  remaining: number;
  onMore: () => void;
  label?: string;
}) {
  if (remaining <= 0) return null;
  return (
    <button
      type="button"
      className="uw-btn uw-btn-sm uw-btn-ghost"
      onClick={onMore}
      style={{ width: "100%", height: 24, fontSize: "var(--fs-sm)", color: "var(--link)" }}
    >
      {label} ({remaining} kayıt daha)
    </button>
  );
}
