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
        width: hidden ? 0 : 280,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: hidden ? "none" : "1px solid var(--border)",
        minHeight: 0,
        overflow: "hidden",
        transition: "width 180ms ease",
      }}
    >
      <div
        style={{
          width: 280,
          height: "100%",
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
        }}
      >
        <div
          style={{
            padding: "10px 12px 6px",
            fontSize: 11,
            fontWeight: 600,
            letterSpacing: "0.08em",
            color: "var(--muted)",
            textTransform: "uppercase",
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
