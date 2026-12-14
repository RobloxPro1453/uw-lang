// 48px icon rail (VS Code activity bar). Top group opens work panels, the
// bottom group holds Problems + Console. Active panel highlighting follows
// dockview when possible and local clicks otherwise.

import { useEffect, useState } from "react";
import {
  Anvil,
  BookOpen,
  Box,
  Boxes,
  Bug,
  ClipboardCheck,
  Eye,
  FlaskConical,
  FolderTree,
  Gauge,
  GraduationCap,
  Image as ImageIcon,
  Languages,
  Layers,
  Package,
  Map as MapIcon,
  MessageSquare,
  Play,
  Search,
  Shapes,
  Table,
  Terminal,
  User,
  Users,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import { severityOf } from "../api";
import { PHOTO_PANEL_HIDDEN, useStudio } from "../store";

function ActivityButton({
  title,
  icon: Icon,
  active,
  badge,
  badgeDanger,
  onClick,
}: {
  title: string;
  icon: LucideIcon;
  active: boolean;
  badge?: string;
  badgeDanger?: boolean;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      aria-pressed={active}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        position: "relative",
        width: 48,
        height: 48,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        background: "transparent",
        color: active || hover ? "var(--text-strong)" : "var(--faint)",
        cursor: "pointer",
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
      <Icon size={22} strokeWidth={1.6} />
      {badge && (
        <span
          style={{
            position: "absolute",
            top: 6,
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

interface DockLike {
  activePanel?: { id: string } | null;
  onDidActivePanelChange?: (
    cb: (panel: { id: string } | null | undefined) => void,
  ) => { dispose(): void } | undefined;
}

export default function ActivityBar({
  sidebarOpen,
  onToggleSidebar,
}: {
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
}) {
  const { dock, openPanel, diagnostics, workMode, openPhoto } = useStudio();
  const [dockActive, setDockActive] = useState<string | null>(null);

  useEffect(() => {
    if (!dock) {
      setDockActive(null);
      return;
    }
    const api = dock as unknown as DockLike;
    const apply = (p: { id: string } | null | undefined) => {
      // No argument / no active panel (last panel closed) must clear the
      // highlight — otherwise the previously active button stays lit.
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

  const open = (
    kind:
      | "flow"
      | "decompile"
      | "forge"
      | "photo"
      | "model3d"
      | "problems"
      | "console"
      | "play"
      | "translate"
      | "atlas"
      | "team"
      | "assets"
      | "coverage"
      | "references"
      | "tables"
      | "character"
      | "dialog"
      | "map"
      | "audit"
      | "watch"
      | "package"
      | "academy"
      | "sceneprop"
      | "sim",
    title: string,
  ) => {
    // Dock not ready yet: the store queues the open and dockview's active
    // panel syncs this highlight once it lands — don't light it falsely now.
    if (dock) setDockActive(kind);
    openPanel(kind, { title });
  };

  const errors = diagnostics.filter((d) => severityOf(d) === "error").length;
  // Badge mirrors the Problems header total (info diagnostics included);
  // StatusBar used to hide info-only results entirely, hence the mismatch.
  const problemBadge = diagnostics.length > 0 ? String(diagnostics.length) : undefined;
  // In photo mode the dock is hidden; the last code panel should not look active.
  const effectiveActive = workMode === "code" ? dockActive : null;

  return (
    <nav
      aria-label="Etkinlik çubuğu"
      style={{
        width: 48,
        flexShrink: 0,
        background: "var(--chrome)",
        borderRight: "1px solid var(--border)",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        padding: "4px 0 6px",
      }}
    >
      {/* Scrollable middle: 20+ program icons overflow a short window
          instead of pushing the pinned bottom group off-screen. */}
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
        title="Gezgin"
        icon={FolderTree}
        active={sidebarOpen}
        onClick={onToggleSidebar}
      />
      <ActivityButton
        title="Flow şeması"
        icon={Workflow}
        active={effectiveActive === "flow"}
        onClick={() => open("flow", "Flow")}
      />
      <ActivityButton
        title="Decompile blokları"
        icon={Layers}
        active={effectiveActive === "decompile"}
        onClick={() => open("decompile", "Decompile")}
      />
      <ActivityButton
        title="Forge — kayıt ızgarası"
        icon={Anvil}
        active={effectiveActive === "forge"}
        onClick={() => open("forge", "Forge")}
      />
      {!PHOTO_PANEL_HIDDEN && (
        <ActivityButton
          title="Fotoğraf tezgâhı (tam ekran)"
          icon={ImageIcon}
          active={workMode === "photo"}
          onClick={() => openPhoto()}
        />
      )}
      <ActivityButton
        title="3B model"
        icon={Box}
        active={effectiveActive === "model3d"}
        onClick={() => open("model3d", "3B Model")}
      />
      <ActivityButton
        title="Oyna — oyunu başlat + log"
        icon={Play}
        active={effectiveActive === "play"}
        onClick={() => open("play", "Oyna")}
      />
      <ActivityButton
        title="Çeviri — strings tablosu"
        icon={Languages}
        active={effectiveActive === "translate"}
        onClick={() => open("translate", "Çeviri")}
      />
      <ActivityButton
        title="Atlas — sözlük"
        icon={BookOpen}
        active={effectiveActive === "atlas"}
        onClick={() => open("atlas", "Atlas")}
      />
      <ActivityButton
        title="Ekip — değişiklikler + notlar"
        icon={Users}
        active={effectiveActive === "team"}
        onClick={() => open("team", "Ekip")}
      />
      <ActivityButton
        title="Varlıklar — BRF/doku/ses"
        icon={Shapes}
        active={effectiveActive === "assets"}
        onClick={() => open("assets", "Varlıklar")}
      />
      <ActivityButton
        title="Kapsam — derleyici kapsama durumu"
        icon={Gauge}
        active={effectiveActive === "coverage"}
        onClick={() => open("coverage", "Kapsam")}
      />
      <ActivityButton
        title="Referanslar — nerede kullanılıyor"
        icon={Search}
        active={effectiveActive === "references"}
        onClick={() => open("references", "Referanslar")}
      />
      <ActivityButton
        title="Tablo Editörü — kayıtları düzenle"
        icon={Table}
        active={effectiveActive === "tables"}
        onClick={() => open("tables", "Tablo Editörü")}
      />
      <ActivityButton
        title="Karakter Stüdyosu — asker + ekipman"
        icon={User}
        active={effectiveActive === "character"}
        onClick={() => open("character", "Karakter Stüdyosu")}
      />
      <ActivityButton
        title="Diyalog Grafı — konuşma/menü akışı"
        icon={MessageSquare}
        active={effectiveActive === "dialog"}
        onClick={() => open("dialog", "Diyalog Grafı")}
      />
      <ActivityButton
        title="Harita Editörü — parti konumları"
        icon={MapIcon}
        active={effectiveActive === "map"}
        onClick={() => open("map", "Harita Editörü")}
      />
      <ActivityButton
        title="Varlık Denetimi — eksik mesh/doku/ses"
        icon={ClipboardCheck}
        active={effectiveActive === "audit"}
        onClick={() => open("audit", "Varlık Denetimi")}
      />
      <ActivityButton
        title="Watch — otomatik kontrol/derleme"
        icon={Eye}
        active={effectiveActive === "watch"}
        onClick={() => open("watch", "Watch")}
      />
      <ActivityButton
        title="Paketleme — yayın zip'i"
        icon={Package}
        active={effectiveActive === "package"}
        onClick={() => open("package", "Paketleme")}
      />
      <ActivityButton
        title="Akademi — öğrenme yolu"
        icon={GraduationCap}
        active={effectiveActive === "academy"}
        onClick={() => open("academy", "Akademi")}
      />
      <ActivityButton
        title="Sahne / Prop — sahne kayıtları ve proplar"
        icon={Boxes}
        active={effectiveActive === "sceneprop"}
        onClick={() => open("sceneprop", "Sahne / Prop")}
      />
      <ActivityButton
        title="Simülasyon — betiği Vm'de koş"
        icon={FlaskConical}
        active={effectiveActive === "sim"}
        onClick={() => open("sim", "Simülasyon")}
      />

      </div>
      <span aria-hidden style={{ width: 24, height: 1, background: "var(--border)", margin: "4px 0" }} />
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
    </nav>
  );
}
