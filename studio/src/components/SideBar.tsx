// Resizable, collapsible VS Code-style Explorer sidebar with interactive drag sash.
// Collapsing shrinks to a slim 30px left rail so the sidebar NEVER disappears and can
// always be re-expanded with one click (or Ctrl+B / top-right icon).

import { useCallback, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import { PanelLeftOpen } from "lucide-react";
import Explorer from "../panels/explorer";
import { PANEL_REGISTRY } from "../lib/panels";
import { sidebarViews } from "../lib/commands";
import { chordsOf, formatChords, useKeybindings } from "../keybindings";

export const SIDEBAR_MIN_WIDTH = 180;
export const SIDEBAR_MAX_WIDTH = 520;
export const SIDEBAR_DEFAULT_WIDTH = 260;
const COLLAPSE_DRAG_THRESHOLD = 110;

// Primary sidebar view metadata comes from the registry-backed helper; the
// explorer is the shell-owned "files" view until it gets its own registry kind.
const FILES_VIEW =
  sidebarViews(PANEL_REGISTRY).find((view) => view.id === "files") ??
  ({ id: "files", label: "Dosyalar", title: "Dosya Gezgini" } as const);

interface SideBarProps {
  hidden?: boolean;
  /** Completely omit rail in non-code modes (e.g., standalone photo mode). */
  disableRail?: boolean;
  width: number;
  onResize: (nextWidth: number) => void;
  onCollapse: () => void;
  onExpand: () => void;
}

export default function SideBar({
  hidden = false,
  disableRail = false,
  width,
  onResize,
  onCollapse,
  onExpand,
}: SideBarProps) {
  const keybindings = useKeybindings();
  const [dragging, setDragging] = useState(false);
  const startXRef = useRef(0);
  const startWRef = useRef(width);
  const toggleKeys = formatChords(chordsOf(keybindings.bindings, "view.toggleSidebar"));
  const shortcutHint = toggleKeys ? ` (${toggleKeys})` : "";
  const expandTitle = `${FILES_VIEW.label} görünümünü genişlet${shortcutHint}`;

  const onSashMouseDown = useCallback(
    (e: ReactMouseEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      startXRef.current = e.clientX;
      startWRef.current = width;
      setDragging(true);
      document.body.style.cursor = "col-resize";
      document.body.style.userSelect = "none";

      const onMove = (ev: MouseEvent) => {
        const raw = startWRef.current + (ev.clientX - startXRef.current);
        if (raw < COLLAPSE_DRAG_THRESHOLD) {
          onCollapse();
          return;
        }
        const clamped = Math.max(SIDEBAR_MIN_WIDTH, Math.min(SIDEBAR_MAX_WIDTH, raw));
        onResize(clamped);
      };

      const onUp = () => {
        setDragging(false);
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
        window.dispatchEvent(new Event("resize"));
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [width, onResize, onCollapse],
  );

  if (disableRail) return null;

  if (hidden) {
    return (
      <div
        className="uw-shell-pane uw-sidebar-rail"
        style={{
          width: 30,
          marginRight: 5,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          paddingTop: 6,
          gap: 10,
          userSelect: "none",
        }}
      >
        <button
          type="button"
          onClick={onExpand}
          title={expandTitle}
          aria-label={expandTitle}
          style={{
            width: 22,
            height: 22,
            padding: 0,
            border: "none",
            borderRadius: 3,
            background: "transparent",
            color: "var(--muted)",
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            cursor: "pointer",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--surface-hover)";
            e.currentTarget.style.color = "var(--text-strong)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
            e.currentTarget.style.color = "var(--muted)";
          }}
        >
          <PanelLeftOpen size={14} strokeWidth={1.7} />
        </button>
        <button
          type="button"
          onClick={onExpand}
          title={expandTitle}
          aria-label={`${FILES_VIEW.title} panelini genişlet`}
          style={{
            border: "none",
            background: "transparent",
            color: "var(--faint)",
            fontSize: "var(--fs-xs)",
            fontWeight: 600,
            letterSpacing: "0.08em",
            writingMode: "vertical-rl",
            transform: "rotate(180deg)",
            cursor: "pointer",
            padding: "6px 2px",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.color = "var(--text-strong)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.color = "var(--faint)";
          }}
        >
          {FILES_VIEW.label.toLocaleUpperCase("tr-TR")}
        </button>
      </div>
    );
  }

  return (
    <>
      <aside
        className="uw-shell-pane uw-sidebar-pane"
        style={{
          width,
          minWidth: SIDEBAR_MIN_WIDTH,
          maxWidth: SIDEBAR_MAX_WIDTH,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
          overflow: "hidden",
        }}
      >
        <Explorer onCollapseSidebar={onCollapse} />
      </aside>
      {/* Interactive VS Code-style gutter + resize sash between Sidebar and Main Workspace */}
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Kenar çubuğu genişliğini ayarla"
        title="Sürükleyerek genişliği ayarla (çift tıkla: varsayılan)"
        className={`uw-resize-sash${dragging ? " dragging" : ""}`}
        onMouseDown={onSashMouseDown}
        onDoubleClick={() => {
          onResize(SIDEBAR_DEFAULT_WIDTH);
          window.setTimeout(() => window.dispatchEvent(new Event("resize")), 30);
        }}
      >
        <span className="uw-resize-sash-grip" aria-hidden />
      </div>
    </>
  );
}
