// Left sidebar (280px): "GEZGİN" header + the Explorer file tree.

import Explorer from "../panels/Explorer";

export default function SideBar() {
  return (
    <aside
      style={{
        width: 280,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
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
    </aside>
  );
}
