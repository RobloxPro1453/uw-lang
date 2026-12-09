// Left sidebar (280px): "GEZGİN" header + the Explorer file tree.

import Explorer from "../panels/explorer";

export default function SideBar({ hidden = false }: { hidden?: boolean }) {
  return (
    <aside
      aria-hidden={hidden || undefined}
      style={{
        width: 280,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
        // Hidden (not unmounted) so toggling the sidebar or entering photo
        // mode keeps Explorer's expanded folders / search text / scroll.
        display: hidden ? "none" : "flex",
        flexDirection: "column",
        minHeight: 0,
        overflow: "hidden",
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
    </aside>
  );
}
