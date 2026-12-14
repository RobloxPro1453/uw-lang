// Left sidebar (280px): "GEZGİN" header + the Explorer file tree.
// Collapsing animates the width (content keeps its 280px layout width
// inside an overflow-hidden shell, so the tree never squishes mid-slide).
// Hidden (not unmounted) so toggling or entering photo mode keeps
// Explorer's expanded folders / search text / scroll.

import Explorer from "../panels/explorer";

export default function SideBar({ hidden = false }: { hidden?: boolean }) {
  return (
    <aside
      aria-hidden={hidden || undefined}
      inert={hidden}
      style={{
        width: hidden ? 0 : 272,
        flexShrink: 0,
        margin: hidden ? 0 : "4px 0 4px 2px",
        background: "var(--surface-subtle)",
        border: hidden ? "none" : "1px solid var(--border)",
        borderRadius: hidden ? 0 : 8,
        boxShadow: hidden ? "none" : "var(--shadow-pane)",
        minHeight: 0,
        overflow: "hidden",
        transition: "width 180ms ease, margin 180ms ease",
      }}
    >
      <div
        style={{
          width: 270,
          height: "100%",
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
        }}
      >
        <div
          style={{
            height: 36,
            padding: "0 14px",
            display: "flex",
            alignItems: "center",
            fontSize: 11,
            fontWeight: 600,
            letterSpacing: "0.07em",
            color: "var(--muted)",
            textTransform: "uppercase",
            borderBottom: "1px solid var(--border)",
            flexShrink: 0,
          }}
        >
          Gezgin
        </div>
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
          <Explorer />
        </div>
      </div>
    </aside>
  );
}
