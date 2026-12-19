// Left catalog pane of the S25a Asset Atelier: filter chips + virtualized
// tree (module.ini order -> BRF files -> object types, folders, records).

import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import {
  Activity,
  AlertTriangle,
  Bone,
  Box,
  ChevronDown,
  ChevronRight,
  FileText,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Music,
  Package,
  Palette,
  Shield,
  Sparkles,
  Shapes,
} from "lucide-react";
import { buildCatalogRows, type CatalogIcon, type CatalogRow } from "./catalogModel";
import { statusColor } from "./uiBits";
import type { AssetFilter, AssetGraph } from "./types";

const ROW_H = 24;

const CHIP_FILTERS: { id: AssetFilter; label: string }[] = [
  { id: "all", label: "Tümü" },
  { id: "used", label: "Kullanılıyor" },
  { id: "unused", label: "Kullanılmıyor" },
  { id: "missing", label: "Eksik" },
  { id: "duplicate", label: "Çift" },
  { id: "broken", label: "Bozuk" },
];

function IconFor({ icon }: { icon: CatalogIcon }) {
  const common = { size: 13, strokeWidth: 1.7, style: { flexShrink: 0 } as CSSProperties };
  switch (icon) {
    case "module":
      return <Package {...common} style={{ ...common.style, color: "var(--syn-type)" }} />;
    case "brf":
      return <Box {...common} style={{ ...common.style, color: "var(--syn-type)" }} />;
    case "mesh":
      return <Box {...common} style={{ ...common.style, color: "var(--syn-type)" }} />;
    case "material":
      return <Palette {...common} style={{ ...common.style, color: "var(--syn-fn)" }} />;
    case "texture":
      return <ImageIcon {...common} style={{ ...common.style, color: "var(--syn-string)" }} />;
    case "textureFile":
      return <ImageIcon {...common} style={{ ...common.style, color: "var(--syn-string)" }} />;
    case "shader":
      return <Sparkles {...common} style={{ ...common.style, color: "var(--syn-control)" }} />;
    case "skeleton":
      return <Bone {...common} style={{ ...common.style, color: "var(--syn-var)" }} />;
    case "animation":
      return <Activity {...common} style={{ ...common.style, color: "var(--syn-var)" }} />;
    case "body":
      return <Shield {...common} style={{ ...common.style, color: "var(--syn-number)" }} />;
    case "record":
      return <FileText {...common} style={{ ...common.style, color: "var(--syn-keyword)" }} />;
    case "audio":
      return <Music {...common} style={{ ...common.style, color: "var(--syn-fn)" }} />;
    case "folder":
      return <Folder {...common} style={{ ...common.style, color: "var(--muted)" }} />;
    default:
      return <Shapes {...common} style={{ ...common.style, color: "var(--muted)" }} />;
  }
}

export default function Catalog({
  graph,
  selectedNodeId,
  search,
  filter,
  onFilterChange,
  expanded,
  onToggle,
  onSelect,
  onActivate,
}: {
  graph: AssetGraph;
  selectedNodeId: string | null;
  search: string;
  filter: AssetFilter;
  onFilterChange: (f: AssetFilter) => void;
  expanded: ReadonlySet<string>;
  onToggle: (key: string) => void;
  onSelect: (nodeId: string) => void;
  onActivate: (nodeId: string) => void;
}) {
  const rows = useMemo(
    () => buildCatalogRows(graph, { search, filter, expanded }),
    [graph, search, filter, expanded],
  );

  const counts = useMemo(() => {
    const c: Record<AssetFilter, number> = {
      all: graph.nodes.length,
      used: 0,
      unused: 0,
      missing: 0,
      duplicate: 0,
      broken: 0,
    };
    for (const n of graph.nodes) {
      if (n.status === "used") c.used += 1;
      else if (n.status === "unused") c.unused += 1;
      else if (n.status === "broken") c.broken += 1;
      else if (n.status === "duplicate") c.duplicate += 1;
      else if (n.status === "missing") c.missing += 1;
      if ((n.extra.missingCount ?? 0) > 0 && n.status !== "missing") {
        c.missing += 1;
      }
    }
    return c;
  }, [graph]);

  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(480);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const measure = () => setHeight(el.clientHeight || 480);
    measure();
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(measure);
      ro.observe(el);
      return () => ro.disconnect();
    }
    return undefined;
  }, [graph]);

  // Reset scroll on filter/search change so matches are visible immediately.
  useEffect(() => {
    setScrollTop(0);
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, [search, filter]);

  const total = rows.length;
  const start = Math.max(0, Math.floor(scrollTop / ROW_H) - 6);
  const end = Math.min(total, Math.ceil((Math.max(height, ROW_H) + scrollTop) / ROW_H) + 6);
  const slice = rows.slice(start, end);

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--surface-subtle)",
      }}
    >
      <div
        style={{
          flexShrink: 0,
          padding: "6px 8px 5px",
          borderBottom: "1px solid var(--border)",
          display: "flex",
          flexDirection: "column",
          gap: 5,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
          <Shapes size={13} style={{ color: "var(--muted)", flexShrink: 0 }} />
          <span style={{ fontSize: "var(--fs-sm)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)" }}>
            Katalog
          </span>
          <span style={{ flex: 1 }} />
          <span className="mono" title="Katalogdaki düğüm sayısı" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {graph.stats.totalNodes} düğüm
          </span>
        </div>
        <div style={{ display: "flex", flexWrap: "wrap", gap: 3 }}>
          {CHIP_FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              className={`uw-pill${filter === f.id ? " active" : ""}`}
              aria-pressed={filter === f.id}
              title={`${f.label} filtresi`}
              onClick={() => onFilterChange(f.id)}
              style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 6px", gap: 3 }}
            >
              {f.label}
              <span className="mono" style={{ opacity: 0.7 }}>
                {counts[f.id]}
              </span>
            </button>
          ))}
        </div>
      </div>

      <div
        ref={scrollRef}
        role="tree"
        aria-label="Varlık kataloğu"
        onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
        style={{ flex: 1, minHeight: 0, overflow: "auto", position: "relative" }}
      >
        {total === 0 ? (
          <div style={{ padding: "12px 10px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.6 }}>
            {graph.nodes.length <= 1
              ? "Henüz taranmış varlık yok. Tarama sürüyorsa birkaç saniye bekleyin ya da Yenile'ye basın."
              : "Bu arama ve filtreye uyan varlık yok."}
          </div>
        ) : (
          <div style={{ height: total * ROW_H, position: "relative" }}>
            {slice.map((row, i) => (
              <CatalogRowView
                key={row.key}
                row={row}
                top={(start + i) * ROW_H}
                selected={!!row.nodeId && row.nodeId === selectedNodeId}
                onToggle={onToggle}
                onSelect={onSelect}
                onActivate={onActivate}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function CatalogRowView({
  row,
  top,
  selected,
  onToggle,
  onSelect,
  onActivate,
}: {
  row: CatalogRow;
  top: number;
  selected: boolean;
  onToggle: (key: string) => void;
  onSelect: (nodeId: string) => void;
  onActivate: (nodeId: string) => void;
}) {
  const [hover, setHover] = useState(false);
  const isNode = row.kind === "node" && !!row.nodeId;
  return (
    <div
      role="treeitem"
      aria-selected={isNode ? selected : undefined}
      aria-expanded={row.expandable ? row.expanded : undefined}
      tabIndex={0}
      title={row.sub ? `${row.label} — ${row.sub}` : row.label}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onClick={() => {
        if (isNode && row.nodeId) onSelect(row.nodeId);
        else if (row.expandable) onToggle(row.key);
      }}
      onDoubleClick={() => {
        if (isNode && row.nodeId) onActivate(row.nodeId);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          if (isNode && row.nodeId) onSelect(row.nodeId);
          else if (row.expandable) onToggle(row.key);
        } else if (e.key === "ArrowRight" && row.expandable && !row.expanded) {
          e.preventDefault();
          onToggle(row.key);
        } else if (e.key === "ArrowLeft" && row.expandable && row.expanded) {
          e.preventDefault();
          onToggle(row.key);
        }
      }}
      style={{
        position: "absolute",
        top,
        left: 0,
        right: 0,
        height: ROW_H,
        display: "flex",
        alignItems: "center",
        gap: 4,
        paddingLeft: 4 + row.depth * 11,
        paddingRight: 6,
        cursor: "pointer",
        outline: "none",
        fontSize: "var(--fs-sm)",
        background: selected
          ? "var(--list-selected)"
          : hover
            ? "var(--surface-hover)"
            : "transparent",
        boxShadow: selected ? "inset 2px 0 0 var(--accent)" : undefined,
        color: selected ? "var(--text-strong)" : row.kind === "group" ? "var(--muted)" : "var(--text)",
        fontWeight: row.kind === "group" ? 600 : selected ? 600 : 400,
      }}
    >
      {row.expandable ? (
        <button
          type="button"
          aria-label={row.expanded ? "Daralt" : "Genişlet"}
          tabIndex={-1}
          onClick={(e) => {
            e.stopPropagation();
            onToggle(row.key);
          }}
          style={{
            display: "grid",
            placeItems: "center",
            width: 14,
            height: 18,
            padding: 0,
            border: "none",
            background: "transparent",
            color: "var(--muted)",
            cursor: "pointer",
            flexShrink: 0,
          }}
        >
          {row.expanded ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
        </button>
      ) : (
        <span style={{ width: 14, flexShrink: 0 }} />
      )}
      {row.icon === "folder" && row.expanded ? (
        <FolderOpen size={13} strokeWidth={1.7} style={{ color: "var(--muted)", flexShrink: 0 }} />
      ) : (
        <IconFor icon={row.icon} />
      )}
      <span
        className={row.kind === "node" && row.icon !== "folder" ? "mono" : undefined}
        style={{
          flex: 1,
          minWidth: 0,
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
          fontSize: row.kind === "group" ? 10.5 : 11.5,
          letterSpacing: row.kind === "group" ? 0.2 : undefined,
        }}
      >
        {row.label}
      </span>
      {row.badge ? (
        <span
          style={{
            fontSize: "var(--fs-xs)",
            color: "var(--faint)",
            border: "1px solid var(--border)",
            borderRadius: 2,
            padding: "0 3px",
            flexShrink: 0,
            whiteSpace: "nowrap",
          }}
        >
          {row.badge}
        </span>
      ) : null}
      {row.missing && row.status !== "missing" ? (
        <AlertTriangle size={11} style={{ color: "var(--warning)", flexShrink: 0 }} />
      ) : null}
      {row.kind === "group" || row.expandable ? (
        row.count !== undefined ? (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
            {row.count}
          </span>
        ) : null
      ) : row.status ? (
        <span
          title={row.status}
          style={{
            width: 6,
            height: 6,
            borderRadius: "50%",
            background: statusColor(row.status),
            flexShrink: 0,
          }}
        />
      ) : null}
    </div>
  );
}
