// Collapsible Explorer Side Panel (Ctrl+B), styled in neutral VS Code chrome.

import Explorer from "../panels/explorer";

export default function NavSidebar({ onCollapse }: { onCollapse: () => void }) {
  return (
    <aside className="uw-sidepanel" aria-label="Dosya Gezgini">
      <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
        <Explorer onCollapseSidebar={onCollapse} />
      </div>
    </aside>
  );
}
