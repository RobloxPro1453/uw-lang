// Fixed 48px Activity Rail (leftmost workbench strip).
// Never disappears when opening files or panels, so the modder always has
// one-click access to Home, Files, Pieces, Live Preview, Test & Play,
// Compare & Balance, Community Tools, Problems, and Settings.

import { useEffect, useState } from "react";
import {
  Boxes,
  Bug,
  Eye,
  FolderTree,
  Home,
  Package,
  Play,
  Puzzle,
  Scale,
  Settings,
} from "lucide-react";
import { severityOf } from "../api";
import { panelTitle, type PanelKind } from "../lib/panels";
import { useStudio } from "../store";

const ICON_SIZE = 18;

export default function ActivityRail({
  sidebarOpen,
  onToggleSidebar,
  onOpenSettings,
}: {
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  onOpenSettings: () => void;
}) {
  const { dock, openPanel, diagnostics } = useStudio();
  const [activeKind, setActiveKind] = useState<string>("welcome");

  useEffect(() => {
    if (!dock) return;
    const sync = () => {
      const p = dock.activePanel;
      if (!p) return;
      const base = p.id.split(":")[0];
      if (base === "console" || base === "problems") return;
      document.documentElement.dataset.page = base;
      setActiveKind(base);
    };
    sync();
    const d = dock.onDidActivePanelChange(sync);
    return () => d.dispose();
  }, [dock]);

  const errorCount = diagnostics.filter((d) => severityOf(d) === "error").length;

  const open = (kind: PanelKind) => {
    setActiveKind(kind);
    openPanel(kind, { title: panelTitle(kind) });
  };

  return (
    <aside className="uw-rail" aria-label="Ana gezinme çubuğu">
      <div className="uw-rail-group">
        <button
          type="button"
          className={`uw-rail-btn${activeKind === "welcome" ? " active" : ""}`}
          title="Ana Sayfa"
          aria-label="Ana Sayfa"
          aria-current={activeKind === "welcome" ? "page" : undefined}
          onClick={() => open("welcome")}
        >
          <Home size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className={`uw-rail-btn${sidebarOpen ? " active" : ""}`}
          title={sidebarOpen ? "Dosya Gezginini Gizle (Ctrl+B)" : "Dosya Gezginini Göster (Ctrl+B)"}
          aria-label="Dosya Gezgini"
          aria-pressed={sidebarOpen}
          onClick={onToggleSidebar}
        >
          <FolderTree size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <div className="uw-rail-sep" aria-hidden />

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "pieces" ? " active" : ""}`}
          title="Hazır Parçalar (uw add)"
          aria-label="Hazır Parçalar"
          aria-current={activeKind === "pieces" ? "page" : undefined}
          onClick={() => open("pieces")}
        >
          <Puzzle size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "preview" ? " active" : ""}`}
          title="Ekran & HUD Önizleme (uw preview)"
          aria-label="Ekran ve HUD Önizleme"
          aria-current={activeKind === "preview" ? "page" : undefined}
          onClick={() => open("preview")}
        >
          <Eye size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "play" ? " active" : ""}`}
          title="Test & Oyna (uw run · uw test · uw play)"
          aria-label="Test ve Oyna"
          aria-current={activeKind === "play" ? "page" : undefined}
          onClick={() => open("play")}
        >
          <Play size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "inspect" ? " active" : ""}`}
          title="Fark & Denge (uw compare · uw balance)"
          aria-label="Fark ve Denge"
          aria-current={activeKind === "inspect" ? "page" : undefined}
          onClick={() => open("inspect")}
        >
          <Scale size={ICON_SIZE} strokeWidth={1.7} />
        </button>
      </div>

      <div className="uw-rail-group">
        <button
          type="button"
          className="uw-rail-btn"
          title={errorCount > 0 ? `Sorunlar (${errorCount} hata)` : "Sorunlar"}
          aria-label="Sorunlar"
          onClick={() => openPanel("problems", { title: "Sorunlar" })}
        >
          <Bug size={ICON_SIZE} strokeWidth={1.7} />
          {errorCount > 0 ? <span className="uw-rail-badge">{errorCount > 99 ? "99+" : errorCount}</span> : null}
        </button>

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "tools" ? " active" : ""}`}
          title="Topluluk Araçları (OpenBRF, Thorgrim, Morgh…)"
          aria-label="Topluluk Araçları"
          aria-current={activeKind === "tools" ? "page" : undefined}
          onClick={() => open("tools")}
        >
          <Boxes size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className={`uw-rail-btn${activeKind === "release" ? " active" : ""}`}
          title="Yayınla (.zip + SHA-256 manifest)"
          aria-label="Yayınla"
          aria-current={activeKind === "release" ? "page" : undefined}
          onClick={() => open("release")}
        >
          <Package size={ICON_SIZE} strokeWidth={1.7} />
        </button>

        <button
          type="button"
          className="uw-rail-btn"
          title="Ayarlar ve Tema"
          aria-label="Ayarlar"
          onClick={onOpenSettings}
        >
          <Settings size={ICON_SIZE} strokeWidth={1.7} />
        </button>
      </div>
    </aside>
  );
}
