// Small paged option list used by the S27 character preview menus. A menu
// never shows more than 16 options at once (pageSlice default); further
// options are reached through "Önceki" / "Devamı".

import { useEffect, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { MENU_PAGE_SIZE, pageSlice } from "./equipment";

const navBtn: CSSProperties = {
  height: 22,
  padding: "0 8px",
  fontSize: "var(--fs-sm)",
  borderRadius: 3,
  border: "1px solid var(--border)",
  background: "var(--surface)",
  color: "var(--text)",
  cursor: "pointer",
};

const rowStyle: CSSProperties = {
  display: "flex",
  flexDirection: "column",
  alignItems: "flex-start",
  gap: 1,
  width: "100%",
  textAlign: "left",
  padding: "4px 8px",
  border: "none",
  borderBottom: "1px solid var(--border)",
  background: "transparent",
  color: "var(--text)",
  cursor: "pointer",
  fontSize: "var(--fs-sm)",
  lineHeight: 1.35,
};

export interface PagedListProps<T> {
  items: T[];
  getKey: (item: T) => string;
  render: (item: T) => ReactNode;
  onSelect: (item: T) => void;
  selectedKey?: string | null;
  emptyText?: string;
  ariaLabel?: string;
  pageSize?: number;
}

export default function PagedList<T>({
  items,
  getKey,
  render,
  onSelect,
  selectedKey,
  emptyText = "Seçenek yok.",
  ariaLabel,
  pageSize = MENU_PAGE_SIZE,
}: PagedListProps<T>) {
  const [page, setPage] = useState(0);
  useEffect(() => {
    setPage(0);
  }, [items]);
  const slice = pageSlice(items, page, pageSize);
  if (slice.total === 0) {
    return <div style={{ padding: "6px 8px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{emptyText}</div>;
  }
  return (
    <div role="listbox" aria-label={ariaLabel} style={{ display: "flex", flexDirection: "column", gap: 4 }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 6,
          fontSize: "var(--fs-xs)",
          color: "var(--muted)",
          padding: "0 2px",
        }}
      >
        <span>
          {slice.page + 1}/{slice.pageCount} sayfa · {slice.start + 1}-{slice.start + slice.items.length} / {slice.total}
        </span>
        <span style={{ display: "flex", gap: 4 }}>
          <button
            type="button"
            style={{ ...navBtn, opacity: slice.page === 0 ? 0.45 : 1 }}
            disabled={slice.page === 0}
            onClick={() => setPage(slice.page - 1)}
          >
            ‹ Önceki
          </button>
          <button
            type="button"
            style={{ ...navBtn, opacity: slice.page >= slice.pageCount - 1 ? 0.45 : 1 }}
            disabled={slice.page >= slice.pageCount - 1}
            onClick={() => setPage(slice.page + 1)}
          >
            Devamı ›
          </button>
        </span>
      </div>
      <div
        style={{
          border: "1px solid var(--border)",
          borderRadius: 3,
          overflow: "hidden",
          background: "var(--surface-subtle)",
        }}
      >
        {slice.items.map((item) => {
          const key = getKey(item);
          const selected = selectedKey !== undefined && selectedKey !== null && key === selectedKey;
          return (
            <button
              key={key}
              type="button"
              role="option"
              aria-selected={selected}
              onClick={() => onSelect(item)}
              style={{
                ...rowStyle,
                background: selected ? "var(--row-selected, rgba(80,140,255,0.14))" : "transparent",
                borderBottomColor: "var(--border)",
              }}
              onMouseEnter={(e) => {
                if (!selected) e.currentTarget.style.background = "var(--surface-hover, rgba(255,255,255,0.04))";
              }}
              onMouseLeave={(e) => {
                if (!selected) e.currentTarget.style.background = "transparent";
              }}
            >
              {render(item)}
            </button>
          );
        })}
      </div>
    </div>
  );
}
