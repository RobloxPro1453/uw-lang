// 64px labeled navigation rail.
// Every primary tool shows both an icon and a short Turkish label so users
// never have to guess mystery icons; secondary/developer tools live in a
// searchable, categorized "Diğer Araçlar" popover.

import { useEffect, useRef, useState } from "react";
import { Bug, FolderTree, LayoutGrid, Search, Terminal, type LucideIcon } from "lucide-react";
import { severityOf } from "../api";
import { PANEL_CATEGORIES, panelsByRail, type PanelMeta } from "../lib/panels";
import { useStudio, type PanelKind } from "../store";

function ActivityButton({
  title,
  shortLabel,
  icon: Icon,
  active,
  badge,
  badgeDanger,
  expanded,
  onClick,
}: {
  title: string;
  shortLabel: string;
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
        width: 56,
        minHeight: 46,
        margin: "1px 0",
        padding: "5px 2px 4px",
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 3,
        border: "none",
        borderRadius: 6,
        background: active
          ? "var(--list-selected)"
          : hover
            ? "var(--surface-hover)"
            : "transparent",
        color: active ? "var(--text-strong)" : hover ? "var(--text-strong)" : "var(--muted)",
        cursor: "pointer",
        transition: "color 120ms ease, background 120ms ease",
      }}
    >
      {active && (
        <span
          aria-hidden
          style={{
            position: "absolute",
            left: -4,
            top: 9,
            bottom: 9,
            width: 3,
            borderRadius: "0 2px 2px 0",
            background: "var(--accent)",
          }}
        />
      )}
      <Icon size={18} strokeWidth={1.7} />
      <span
        style={{
          fontSize: 10,
          lineHeight: 1.1,
          fontWeight: active ? 600 : 500,
          maxWidth: 52,
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        }}
      >
        {shortLabel}
      </span>
      {badge && (
        <span
          style={{
            position: "absolute",
            top: 3,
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
        width: 34,
        height: 1,
        background: "var(--border)",
        margin: "5px 0",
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
        padding: "7px 9px",
        border: "none",
        borderRadius: 6,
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
      <span
        aria-hidden
        style={{
          width: 28,
          height: 28,
          borderRadius: 6,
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
      aria-label="Etkinlik çubuğu"
      style={{
        position: "relative",
        width: 64,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        padding: "6px 0 6px",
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
          title="Gezgin — proje dosyaları (Ctrl+B)"
          shortLabel="Gezgin"
          icon={FolderTree}
          active={sidebarOpen}
          onClick={onToggleSidebar}
        />

        <RailDivider />

        {PRIMARY_TOP.map((p) => (
          <ActivityButton
            key={p.kind}
            title={p.label}
            shortLabel={p.shortLabel}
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
            shortLabel={p.shortLabel}
            icon={p.icon}
            active={effectiveActive === p.kind}
            onClick={() => open(p.kind, p.title)}
          />
        ))}

        <RailDivider />

        <ActivityButton
          title="Diğer araçlar (Sahne, Çeviri, Watch, Simülasyon, Paketleme…)"
          shortLabel="Tümü"
          icon={LayoutGrid}
          active={launcherOpen || overflowActive}
          expanded={launcherOpen}
          onClick={() => setLauncherOpen((v) => !v)}
        />
      </div>

      <RailDivider />

      <ActivityButton
        title="Sorunlar"
        shortLabel="Sorunlar"
        icon={Bug}
        active={effectiveActive === "problems"}
        badge={problemBadge}
        badgeDanger={errors > 0}
        onClick={() => open("problems", "Sorunlar")}
      />
      <ActivityButton
        title="Konsol"
        shortLabel="Konsol"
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
            left: 68,
            top: 8,
            bottom: 8,
            width: 296,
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
              gap: 6,
              padding: "4px 8px",
              background: "var(--input-bg)",
              border: "1px solid var(--input-border)",
              borderRadius: 5,
            }}
          >
            <Search size={13} style={{ color: "var(--muted)", flexShrink: 0 }} />
            <input
              ref={filterRef}
              value={launcherQuery}
              onChange={(e) => setLauncherQuery(e.target.value)}
              placeholder="Araç ara…"
              aria-label="Diğer araçlarda ara"
              style={{
                flex: 1,
                minWidth: 0,
                border: "none",
                outline: "none",
                background: "transparent",
                color: "var(--text-strong)",
                font: "inherit",
                fontSize: 12,
              }}
            />
          </div>
          {overflowGroups.length === 0 ? (
            <div style={{ padding: "12px 8px", fontSize: 12, color: "var(--muted)", textAlign: "center" }}>
              Eşleşen araç bulunamadı.
            </div>
          ) : (
            overflowGroups.map(({ cat, items }) => (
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
            ))
          )}
        </div>
      )}
    </nav>
  );
}
