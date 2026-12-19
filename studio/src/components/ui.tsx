// Shared UW Studio Enterprise UI primitives — crisp toolbars, metric strips,
// recessed search fields, technical badges, and structured group frames.

import type { CSSProperties, ReactNode } from "react";
import { Search, X } from "lucide-react";

export function PanelShell({
  children,
  className = "",
  style,
}: {
  children: ReactNode;
  className?: string;
  style?: CSSProperties;
}) {
  return (
    <div className={`uw-panel ${className}`} style={style}>
      {children}
    </div>
  );
}

export function PanelToolbar({
  icon,
  title,
  meta,
  actions,
  children,
}: {
  icon?: ReactNode;
  title?: string;
  meta?: ReactNode;
  actions?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="uw-toolbar">
      {icon && (
        <span style={{ display: "inline-flex", color: "var(--muted)", flexShrink: 0 }}>
          {icon}
        </span>
      )}
      {title && <span className="uw-toolbar-title">{title}</span>}
      {meta && <span className="uw-toolbar-meta">{meta}</span>}
      {children}
      <div style={{ flex: 1 }} />
      {actions && (
        <div style={{ display: "flex", alignItems: "center", gap: 5, flexShrink: 0 }}>
          {actions}
        </div>
      )}
    </div>
  );
}

export function StatStrip({
  items,
}: {
  items: Array<{
    label: string;
    value: ReactNode;
    tone?: "success" | "warning" | "error" | "accent";
  }>;
}) {
  return (
    <div className="uw-stat-strip">
      {items.map((item, idx) => {
        const color =
          item.tone === "success"
            ? "var(--success)"
            : item.tone === "warning"
              ? "var(--warning)"
              : item.tone === "error"
                ? "var(--error)"
                : item.tone === "accent"
                  ? "var(--link)"
                  : "var(--text-strong)";
        return (
          <div key={idx} className="uw-stat-cell">
            <span className="uw-stat-cell-val" style={{ color }}>
              {item.value}
            </span>
            <span className="uw-stat-cell-lbl">{item.label}</span>
          </div>
        );
      })}
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="uw-empty">
      <div className="uw-empty-title">{title}</div>
      {description && <div className="uw-empty-desc">{description}</div>}
      {action && <div style={{ marginTop: 6 }}>{action}</div>}
    </div>
  );
}

export function SearchField({
  value,
  onChange,
  placeholder,
  style,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  style?: CSSProperties;
}) {
  return (
    <div className="uw-search" style={style}>
      <Search size={13} color="var(--muted)" style={{ flexShrink: 0 }} />
      <input
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
      />
      {value && (
        <button
          type="button"
          onClick={() => onChange("")}
          title="Temizle"
          aria-label="Aramayı temizle"
          style={{
            border: "none",
            background: "transparent",
            color: "var(--muted)",
            padding: 2,
            display: "inline-flex",
            borderRadius: 2,
          }}
        >
          <X size={12} />
        </button>
      )}
    </div>
  );
}

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "error";

export function Badge({
  children,
  tone = "neutral",
  title,
}: {
  children: ReactNode;
  tone?: BadgeTone;
  title?: string;
}) {
  const cls = tone === "neutral" ? "uw-badge" : `uw-badge uw-badge-${tone}`;
  return (
    <span className={cls} title={title}>
      {children}
    </span>
  );
}

export function StatTile({
  value,
  label,
  sub,
  tone,
}: {
  value: ReactNode;
  label: string;
  sub?: string;
  tone?: "success" | "warning" | "error" | "accent";
}) {
  const color =
    tone === "success"
      ? "var(--success)"
      : tone === "warning"
        ? "var(--warning)"
        : tone === "error"
          ? "var(--error)"
          : tone === "accent"
            ? "var(--link)"
            : "var(--text-strong)";
  return (
    <div className="uw-stat">
      <div className="uw-stat-value" style={{ color }}>
        {value}
      </div>
      <div className="uw-stat-label">{label}</div>
      {sub && (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 2 }}>{sub}</div>
      )}
    </div>
  );
}
