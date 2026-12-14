// 48px icon rail (VS Code activity bar).
// Primary rail holds the core daily modder tools grouped by workflow; secondary
// and developer panels live in the "Diğer araçlar" categorized launcher popover
// so the rail stays scannable without scrolling through 20+ mystery icons.

import { useEffect, useRef, useState } from "react";
import { Bug, FolderTree, LayoutGrid, Terminal, type LucideIcon } from "lucide-react";
import { severityOf } from "../api";
import {
  PANEL_CATEGORIES,
  panelsByRail,
  type PanelMeta,
} from "../lib/panels";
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
        width: 48,
        height: 44,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        background: active || hover ? "var(--surface-hover)" : "transparent",
        color: active || hover ? "var(--text-strong)" : "var(--faint)",
        cursor: "pointer",
        transition: "color 120ms ease, background 120ms ease",
      }}
    >
      {active && (
        <span
          aria-hidden
          style={{
            position: "absolute",
            left: 0,
            top: 8,
            bottom: 8,
            width: 2,
            borderRadius: 1,
            background: "var(--accent)",
          }}
        />
      )}
      <Icon size={20} strokeWidth={1.65} />
      {badge && (
        <span
          style={{
            position: "absolute",
            top: 5,
            right: 5,
            minWidth: 14,
            height: 14,
            padding: "0 4px",
            borderRadius: 7,
            background: badgeDanger ? "var(--error)" : "var(--warning)",
            color: badgeDanger ? "#fff" : "#1c1c1c",
            fontSize: 9,
            fontWeight: 700,
            display: "grid",
            placeItems: "center",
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
    <span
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
        gap: 10,
        padding: "7px 10px",
        border: "none",
        borderRadius: 5,
        background: active
          ? "var(--surface-hover)"
          : hover
            ? "var(--surface-hover)"
            : "transparent",
        color: active || hover ? "var(--text-strong)" : "var(--text)",
        cursor: "pointer",
        textAlign: "left",
        font: "inherit",
      }}
    >
      <span
        aria-hidden
        style={{
          width: 26,
          height: 26,
          borderRadius: 5,
          display: "grid",
          placeItems: "center",
          flexShrink: 0,
          background: active ? "var(--accent)" : "var(--bg)",
          color: active ? "#fff" : "var(--muted)",
          border: active ? "none" : "1px solid var(--border)",
        }}
      >
        <Icon size={15} strokeWidth={1.7} />
      </span>
      <span style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }}>
        <span
          style={{
            fontSize: 12.5,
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
            fontSize: 11,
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
  const { dock, openPanel, diagnostics, workMode, openPhoto } = useStudio();
  const [dockActive, setDockActive] = useState<string | null>(null);
  const [launcherOpen, setLauncherOpen] = useState(false);
  const navRef = useRef<HTMLElement | null>(null);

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
    if (!launcherOpen) return;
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
      document.removeEventListener("mousedown", onDown, true);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [launcherOpen]);

  const open = (kind: PanelKind, title: string) => {
    setLauncherOpen(false);
    if (kind === "photo") {
      openPhoto();
      return;
    }
    if (dock) setDockActive(kind);
    openPanel(kind, { title });
  };

  const errors = diagnostics.filter((d) => severityOf(d) === "error").length;
  const problemBadge = diagnostics.length > 0 ? String(diagnostics.length) : undefined;
  const effectiveActive = workMode === "code" ? dockActive : null;
  const overflowActive = effectiveActive !== null && OVERFLOW_KINDS.has(effectiveActive);

  const overflowGroups = PANEL_CATEGORIES.map((cat) => ({
    cat,
    items: OVERFLOW_PANELS.filter((p) => p.category === cat.id),
  })).filter((g) => g.items.length > 0);

  return (
    <nav
      ref={navRef}
      aria-label="Etkinlik çubuğu"
      style={{
        position: "relative",
        width: 48,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        padding: "4px 0 6px",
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
        }}
      >
        <ActivityButton
          title="Gezgin — proje dosyaları"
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

      <RailDivider />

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

      {launcherOpen && (
        <div
          role="menu"
          aria-label="Diğer araçlar"
          style={{
            position: "absolute",
            left: 52,
            top: 8,
            bottom: 8,
            width: 280,
            maxHeight: "calc(100vh - 96px)",
            overflowY: "auto",
            background: "var(--surface)",
            border: "1px solid var(--border-strong)",
            borderRadius: 8,
            boxShadow: "0 14px 38px rgba(0, 0, 0, 0.45)",
            padding: 10,
            display: "flex",
            flexDirection: "column",
            gap: 10,
            zIndex: 80,
          }}
        >
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              padding: "2px 6px 4px",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)" }}>
              Diğer Araçlar
            </span>
            <span style={{ fontSize: 10.5, color: "var(--faint)" }}>Ctrl+K</span>
          </div>
          {overflowGroups.map(({ cat, items }) => (
            <div key={cat.id} style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              <div
                style={{
                  fontSize: 10.5,
                  fontWeight: 600,
                  textTransform: "uppercase",
                  letterSpacing: "0.04em",
                  color: "var(--faint)",
                  padding: "2px 8px 3px",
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
          ))}
        </div>
      )}
    </nav>
  );
}
