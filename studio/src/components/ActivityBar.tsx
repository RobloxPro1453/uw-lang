// 44px Enterprise tool rail: edge-to-edge docked vertical navigation strip with
// crisp 2px left active indicator, recessed active tile, structural group dividers,
// and structured catalog popover for secondary engineering tools.

import { useEffect, useRef, useState } from "react";
import { Bug, FolderTree, LayoutGrid, Search, Terminal, X, type LucideIcon } from "lucide-react";
import { severityOf } from "../api";
import { PANEL_CATEGORIES, panelsByRail, type PanelMeta } from "../lib/panels";
import { useStudio, type PanelKind } from "../store";

function ActivityButton({
  title,
  icon: Icon,
  active,
  badge,
  badgeDanger,
  expanded,
  onClick,
}: {
  title: string;
  icon: LucideIcon;
  active: boolean;
  badge?: string;
  badgeDanger?: boolean;
  expanded?: boolean;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      aria-pressed={expanded === undefined ? active : undefined}
      aria-expanded={expanded}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        position: "relative",
        width: 44,
        height: 36,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        borderRadius: 0,
        background: active ? "var(--surface)" : hover ? "var(--surface-hover)" : "transparent",
        color: active ? "var(--text-strong)" : hover ? "var(--text)" : "var(--muted)",
        cursor: "pointer",
      }}
    >
      {active && (
        <span
          aria-hidden
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: 2,
            background: "var(--accent)",
          }}
        />
      )}
      <Icon size={17} strokeWidth={1.65} />
      {badge && (
        <span
          style={{
            position: "absolute",
            top: 4,
            right: 4,
            minWidth: 15,
            height: 14,
            padding: "0 3px",
            borderRadius: 2,
            background: badgeDanger ? "var(--error)" : "var(--accent)",
            color: "#ffffff",
            fontSize: "var(--fs-xs)",
            fontWeight: 700,
            fontVariantNumeric: "tabular-nums",
            display: "grid",
            placeItems: "center",
            lineHeight: 1,
          }}
        >
          {badge}
        </span>
      )}
    </button>
  );
}

function RailDivider() {
  return (
    <div
      aria-hidden
      style={{
        width: 24,
        height: 1,
        background: "var(--border)",
        margin: "4px 0",
        flexShrink: 0,
      }}
    />
  );
}

function LauncherItem({
  panel,
  active,
  onSelect,
}: {
  panel: PanelMeta;
  active: boolean;
  onSelect: () => void;
}) {
  const [hover, setHover] = useState(false);
  const Icon = panel.icon;
  return (
    <button
      type="button"
      role="menuitem"
      onClick={onSelect}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: "100%",
        display: "flex",
        alignItems: "center",
        gap: 9,
        padding: "5px 10px",
        border: "none",
        borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
        borderRadius: 0,
        background: active
          ? "var(--list-selected)"
          : hover
            ? "var(--surface-hover)"
            : "transparent",
        color: active || hover ? "var(--text-strong)" : "var(--text)",
        cursor: "pointer",
        textAlign: "left",
        font: "inherit",
      }}
    >
      <Icon size={14} strokeWidth={1.7} style={{ flexShrink: 0, color: active ? "var(--link)" : "var(--muted)" }} />
      <span style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }}>
        <span
          style={{
            fontSize: "var(--fs-md)",
            fontWeight: active ? 600 : 500,
            color: "var(--text-strong)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {panel.title}
        </span>
        <span
          style={{
            fontSize: "var(--fs-sm)",
            color: "var(--muted)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {panel.hint}
        </span>
      </span>
    </button>
  );
}

interface DockLike {
  activePanel?: { id: string } | null;
  onDidActivePanelChange?: (
    cb: (panel: { id: string } | null | undefined) => void,
  ) => { dispose(): void } | undefined;
}

const PRIMARY_TOP = panelsByRail("primary-top");
const PRIMARY_MID = panelsByRail("primary-mid");
const OVERFLOW_PANELS = panelsByRail("overflow");
const OVERFLOW_KINDS = new Set<string>(OVERFLOW_PANELS.map((p) => p.kind));

export default function ActivityBar({
  sidebarOpen,
  onToggleSidebar,
}: {
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
}) {
  const { dock, openPanel, diagnostics, workMode } = useStudio();
  const [dockActive, setDockActive] = useState<string | null>(null);
  const [launcherOpen, setLauncherOpen] = useState(false);
  const [launcherQuery, setLauncherQuery] = useState("");
  const navRef = useRef<HTMLElement | null>(null);
  const filterRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!dock) {
      setDockActive(null);
      return;
    }
    const api = dock as unknown as DockLike;
    const apply = (p: { id: string } | null | undefined) => {
      setDockActive(p ? (p.id.split(":")[0] ?? null) : null);
    };
    try {
      apply(api.activePanel ?? null);
    } catch {
      /* best-effort */
    }
    let disposable: { dispose(): void } | undefined;
    try {
      disposable = api.onDidActivePanelChange?.(apply);
    } catch {
      disposable = undefined;
    }
    return () => {
      try {
        disposable?.dispose();
      } catch {
        /* best-effort */
      }
    };
  }, [dock]);

  useEffect(() => {
    if (!launcherOpen) {
      setLauncherQuery("");
      return;
    }
    const t = window.setTimeout(() => filterRef.current?.focus(), 0);
    const onDown = (e: MouseEvent) => {
      if (navRef.current && !navRef.current.contains(e.target as Node)) {
        setLauncherOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setLauncherOpen(false);
      }
    };
    document.addEventListener("mousedown", onDown, true);
    document.addEventListener("keydown", onKey, true);
    return () => {
      window.clearTimeout(t);
      document.removeEventListener("mousedown", onDown, true);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [launcherOpen]);

  const open = (kind: PanelKind, title: string) => {
    setLauncherOpen(false);
    // The photo bench opens as a standalone work mode, not as a dock tab.
    if (kind === "photo") {
      openPanel(kind, { title });
      return;
    }
    if (dock) setDockActive(kind);
    openPanel(kind, { title });
  };

  const errors = diagnostics.filter((d) => severityOf(d) === "error").length;
  const problemBadge = diagnostics.length > 0 ? String(diagnostics.length) : undefined;
  const effectiveActive = workMode === "code" ? dockActive : null;
  const overflowActive = effectiveActive !== null && OVERFLOW_KINDS.has(effectiveActive);

  const q = launcherQuery.trim().toLocaleLowerCase("tr-TR");
  const overflowGroups = PANEL_CATEGORIES.map((cat) => ({
    cat,
    items: OVERFLOW_PANELS.filter((p) => {
      if (p.category !== cat.id) return false;
      if (!q) return true;
      return (
        p.title.toLocaleLowerCase("tr-TR").includes(q) ||
        p.hint.toLocaleLowerCase("tr-TR").includes(q) ||
        p.label.toLocaleLowerCase("tr-TR").includes(q)
      );
    }),
  })).filter((g) => g.items.length > 0);

  return (
    <nav
      ref={navRef}
      aria-label="Araç çubuğu"
      style={{
        position: "relative",
        width: 44,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        zIndex: 40,
      }}
    >
      <div
        style={{
          flex: 1,
          minHeight: 0,
          width: "100%",
          overflowY: "auto",
          overflowX: "hidden",
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          paddingTop: 2,
        }}
      >
        <ActivityButton
          title="Gezgin (Ctrl+B)"
          icon={FolderTree}
          active={sidebarOpen}
          onClick={onToggleSidebar}
        />

        <RailDivider />

        {PRIMARY_TOP.map((p) => (
          <ActivityButton
            key={p.kind}
            title={p.label}
            icon={p.icon}
            active={effectiveActive === p.kind}
            onClick={() => open(p.kind, p.title)}
          />
        ))}

        <RailDivider />

        {PRIMARY_MID.map((p) => (
          <ActivityButton
            key={p.kind}
            title={p.label}
            icon={p.icon}
            active={effectiveActive === p.kind}
            onClick={() => open(p.kind, p.title)}
          />
        ))}

        <RailDivider />

        <ActivityButton
          title="Diğer araçlar (Sahne, Çeviri, Watch, Simülasyon, Paketleme…)"
          icon={LayoutGrid}
          active={launcherOpen || overflowActive}
          expanded={launcherOpen}
          onClick={() => setLauncherOpen((v) => !v)}
        />
      </div>

      <div
        style={{
          width: "100%",
          borderTop: "1px solid var(--border)",
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          paddingBottom: 2,
        }}
      >
        <ActivityButton
          title="Sorunlar"
          icon={Bug}
          active={effectiveActive === "problems"}
          badge={problemBadge}
          badgeDanger={errors > 0}
          onClick={() => open("problems", "Sorunlar")}
        />
        <ActivityButton
          title="Konsol"
          icon={Terminal}
          active={effectiveActive === "console"}
          onClick={() => open("console", "Konsol")}
        />
      </div>

      {launcherOpen && (
        <div
          role="menu"
          aria-label="Diğer araçlar"
          style={{
            position: "absolute",
            left: 44,
            top: 0,
            bottom: 0,
            width: 276,
            background: "var(--surface-elevated)",
            borderRight: "1px solid var(--border-strong)",
            borderBottom: "1px solid var(--border-strong)",
            boxShadow: "var(--shadow-menu)",
            display: "flex",
            flexDirection: "column",
            zIndex: 80,
          }}
        >
          <div className="uw-group-header">
            <span>Diğer Araçlar</span>
            <button
              type="button"
              className="uw-btn uw-btn-ghost uw-btn-sm"
              aria-label="Kapat"
              style={{ height: 20, padding: "0 4px" }}
              onClick={() => setLauncherOpen(false)}
            >
              <X size={12} />
            </button>
          </div>
          <div style={{ padding: "6px 8px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)" }}>
            <div className="uw-search">
              <Search size={12} style={{ color: "var(--muted)", flexShrink: 0 }} />
              <input
                ref={filterRef}
                value={launcherQuery}
                onChange={(e) => setLauncherQuery(e.target.value)}
                placeholder="Araç filtrele…"
                aria-label="Diğer araçlarda ara"
              />
            </div>
          </div>
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "4px 0" }}>
            {overflowGroups.length === 0 ? (
              <div style={{ padding: "16px 10px", fontSize: "var(--fs-md)", color: "var(--muted)", textAlign: "center" }}>
                Eşleşen araç bulunamadı.
              </div>
            ) : (
              overflowGroups.map(({ cat, items }, idx) => (
                <div
                  key={cat.id}
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    borderTop: idx > 0 ? "1px solid var(--border)" : "none",
                    paddingTop: idx > 0 ? 4 : 0,
                    marginTop: idx > 0 ? 4 : 0,
                  }}
                >
                  <div
                    style={{
                      fontSize: "var(--fs-xs)",
                      fontWeight: 700,
                      textTransform: "uppercase",
                      letterSpacing: "0.06em",
                      color: "var(--muted)",
                      padding: "4px 10px 3px",
                    }}
                  >
                    {cat.label}
                  </div>
                  {items.map((p) => (
                    <LauncherItem
                      key={p.kind}
                      panel={p}
                      active={effectiveActive === p.kind}
                      onSelect={() => open(p.kind, p.title)}
                    />
                  ))}
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </nav>
  );
}
