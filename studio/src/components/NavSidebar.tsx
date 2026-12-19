// Studio navigation (ARAC_MERKEZI_PLANI §4): five entries and nothing else.
// Ana sayfa · Araçlar · Kod · Oyunda dene · Ayarlar. "Kod" swaps the column
// for the project's file tree; a file opens in the code editor.

import { useEffect, useState, type ReactNode } from "react";
import { ArrowLeft, FileCode2, Home, Play, Settings, Wrench } from "lucide-react";
import { useStudio } from "../store";
import type { PanelKind } from "../lib/panels";
import Explorer from "../panels/explorer";

const I = 16;

const PAGES: { key: string; label: string; icon: ReactNode; kind: PanelKind | null }[] = [
  { key: "welcome", label: "Ana sayfa", icon: <Home size={I} />, kind: "welcome" },
  { key: "tools", label: "Araçlar", icon: <Wrench size={I} />, kind: "tools" },
  { key: "code", label: "Kod", icon: <FileCode2 size={I} />, kind: null },
  { key: "play", label: "Oyunda dene", icon: <Play size={I} />, kind: "play" },
];

export default function NavSidebar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const { openPanel, dock, workspace } = useStudio();
  const [active, setActive] = useState<string>("welcome");
  const [files, setFiles] = useState(false);

  // Follow the dock: whatever page is in front marks its item.
  useEffect(() => {
    if (!dock) return;
    const sync = () => {
      const p = dock.activePanel;
      if (!p) return;
      const base = p.id.split(":")[0];
      if (base === "console" || base === "problems") return;
      document.documentElement.dataset.page = base;
      setActive(base === "editor" ? "code" : base);
    };
    sync();
    const d = dock.onDidActivePanelChange(sync);
    return () => d.dispose();
  }, [dock]);

  const projectName = workspace ? workspace.replace(/\\/g, "/").replace(/\/$/, "").split("/").pop() : null;

  if (files) {
    return (
      <nav className="uw-nav" aria-label="Kod dosyaları">
        <button type="button" className="uw-nav-back" onClick={() => setFiles(false)}>
          <ArrowLeft size={14} /> Kod
        </button>
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
          <Explorer onCollapseSidebar={() => setFiles(false)} />
        </div>
      </nav>
    );
  }

  return (
    <nav className="uw-nav" aria-label="Studio">
      <div className="uw-nav-project">
        <div className="uw-nav-project-name" title={workspace ?? undefined}>
          {projectName ?? "Proje açılmadı"}
        </div>
      </div>
      <div className="uw-nav-scroll">
        <div className="uw-nav-group">
          {PAGES.map((page) => (
            <button
              key={page.key}
              type="button"
              className={`uw-nav-item${active === page.key ? " active" : ""}`}
              aria-current={active === page.key ? "page" : undefined}
              onClick={() => {
                setActive(page.key);
                if (page.kind) openPanel(page.kind);
                else setFiles(true);
              }}
            >
              <span className="uw-nav-icon">{page.icon}</span>
              <span>{page.label}</span>
            </button>
          ))}
        </div>
      </div>
      <div className="uw-nav-foot">
        <button type="button" className="uw-nav-item" onClick={onOpenSettings}>
          <span className="uw-nav-icon">
            <Settings size={I} />
          </span>
          <span>Ayarlar</span>
        </button>
      </div>
    </nav>
  );
}
