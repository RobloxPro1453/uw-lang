// Studio navigation (TASARIM_SISTEMI §4, "Studio kurgusu"): the left column
// names what a modder works on, in words, grouped by area. One click opens one
// page; there are no tab strips to manage. The file tree is a sub-view of
// "Kod dosyaları", not the home of the app.

import { useEffect, useState, type ReactNode } from "react";
import {
  ArrowLeft,
  ChevronDown,
  ChevronRight,
  FolderTree,
  Home,
  Map as MapIcon,
  MessagesSquare,
  Play,
  Settings,
  SlidersHorizontal,
  Swords,
  Users,
  Wrench,
} from "lucide-react";
import { useStudio } from "../store";
import type { PanelKind } from "../lib/panels";
import Explorer from "../panels/explorer";
import { setDevDetails, useDevDetails } from "../devDetails";

interface NavItem {
  /** Unique key; also what marks the item active. */
  key: string;
  label: string;
  icon: ReactNode;
  kind: PanelKind;
  params?: Record<string, unknown>;
  title?: string;
}

/** One of the seven modder areas (UX_PLANI §3). The first page opens on click;
 *  the other pages of the area show beneath it only while the area is open. */
interface NavArea {
  id: string;
  label: string;
  icon: ReactNode;
  pages: NavItem[];
}

const I = 16;
const t = (tab: string) => ({ tab });

const AREAS: NavArea[] = [
  { id: "home", label: "Ana sayfa", icon: <Home size={I} />, pages: [{ key: "welcome", label: "Ana sayfa", icon: null, kind: "welcome" }] },
  { id: "tools", label: "Araçlar", icon: <Wrench size={I} />, pages: [{ key: "tools", label: "Araçlar", icon: null, kind: "tools" }] },
  {
    id: "armies",
    label: "Ordular",
    icon: <Users size={I} />,
    pages: [
      { key: "tables:troops", label: "Birlikler", icon: null, kind: "tables", params: t("troops") },
      { key: "tables:party_templates", label: "Ordu bileşimleri", icon: null, kind: "tables", params: t("party_templates") },
    ],
  },
  {
    id: "items",
    label: "Eşyalar",
    icon: <Swords size={I} />,
    pages: [
      { key: "tables:items", label: "Eşyalar", icon: null, kind: "tables", params: t("items") },
      { key: "model3d", label: "Modeller", icon: null, kind: "model3d" },
    ],
  },
  {
    id: "world",
    label: "Dünya",
    icon: <MapIcon size={I} />,
    pages: [
      { key: "map", label: "Harita", icon: null, kind: "map" },
      { key: "tables:factions", label: "Krallıklar", icon: null, kind: "tables", params: t("factions") },
      { key: "tables:parties", label: "Şehir, kale, köy", icon: null, kind: "tables", params: t("parties") },
      { key: "sceneprop", label: "Sahneler", icon: null, kind: "sceneprop" },
    ],
  },
  {
    id: "story",
    label: "Hikâye",
    icon: <MessagesSquare size={I} />,
    pages: [
      { key: "dialog", label: "Konuşmalar ve menüler", icon: null, kind: "dialog" },
      { key: "tables:quests", label: "Görevler", icon: null, kind: "tables", params: t("quests") },
    ],
  },
  {
    id: "rules",
    label: "Kurallar",
    icon: <SlidersHorizontal size={I} />,
    pages: [
      { key: "tweak", label: "Oyunun sayıları", icon: null, kind: "tweak" },
      { key: "tables:skills", label: "Beceriler", icon: null, kind: "tables", params: t("skills") },
      { key: "translate", label: "Metinler ve çeviri", icon: null, kind: "translate" },
      { key: "screen", label: "Oyun ekranları", icon: null, kind: "screen" },
    ],
  },
  {
    id: "play",
    label: "Oyna ve paylaş",
    icon: <Play size={I} />,
    pages: [
      { key: "play", label: "Oyunda dene", icon: null, kind: "play" },
      { key: "package", label: "Paylaşıma hazırla", icon: null, kind: "package" },
    ],
  },
];

/** Expert mode only (UX_PLANI §3): code and builder tools. */
const EXPERT: NavItem[] = [
  { key: "character", label: "Karakter stüdyosu", icon: null, kind: "character" },
  { key: "tables:scene_props", label: "Sahne nesneleri", icon: null, kind: "tables", params: t("scene_props") },
  { key: "tables:raw", label: "Tüm tablolar", icon: null, kind: "tables", params: t("raw") },
  { key: "assets", label: "Dosya kitaplığı", icon: null, kind: "assets" },
  { key: "references", label: "Referanslar", icon: null, kind: "references" },
  { key: "audit", label: "Varlık denetimi", icon: null, kind: "audit" },
  { key: "sim", label: "Simülasyon", icon: null, kind: "sim" },
  { key: "watch", label: "Canlı izleme", icon: null, kind: "watch" },
  { key: "atlas", label: "Oyun verisi", icon: null, kind: "atlas" },
  { key: "flow", label: "Akış grafiği", icon: null, kind: "flow" },
  { key: "forge", label: "Kod üretici", icon: null, kind: "forge" },
  { key: "decompile", label: "Mod çözücü", icon: null, kind: "decompile" },
  { key: "coverage", label: "Kapsam", icon: null, kind: "coverage" },
  { key: "team", label: "Ekip", icon: null, kind: "team" },
  { key: "academy", label: "Akademi", icon: null, kind: "academy" },
];

const ALL_ITEMS = [...AREAS.flatMap((a) => a.pages), ...EXPERT];

function areaOf(key: string): string | null {
  return AREAS.find((a) => a.pages.some((p) => p.key === key))?.id ?? null;
}

function keyForPanel(panelId: string, params: Record<string, unknown> | undefined): string {
  const base = panelId.split(":")[0];
  if (base === "tables") return `tables:${typeof params?.tab === "string" ? params.tab : "troops"}`;
  return base;
}

export default function NavSidebar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const { openPanel, dock, workspace } = useStudio();
  const [active, setActive] = useState<string>("welcome");
  const [files, setFiles] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);

  // Follow the dock: whatever page is in front marks its item.
  useEffect(() => {
    if (!dock) return;
    const sync = () => {
      const p = dock.activePanel;
      if (!p) return;
      const base = p.id.split(":")[0];
      if (base === "console" || base === "problems") return;
      document.documentElement.dataset.page = base;
      if (base === "editor") return;
      // One Tables panel serves several items; the item clicked last wins,
      // since the panel's own params can lag behind (updateParameters).
      setActive((prev) => (base === "tables" && prev.startsWith("tables:") ? prev : keyForPanel(p.id, p.params as Record<string, unknown> | undefined)));
    };
    sync();
    const d = dock.onDidActivePanelChange(sync);
    return () => d.dispose();
  }, [dock]);

  const expert = useDevDetails();
  const area = areaOf(active);

  const go = (item: NavItem) => {
    setActive(item.key);
    openPanel(item.kind, { title: item.title ?? item.label, params: item.params });
  };

  const projectName = workspace ? workspace.replace(/\\/g, "/").replace(/\/$/, "").split("/").pop() : null;

  if (files) {
    return (
      <nav className="uw-nav" aria-label="Kod dosyaları">
        <button type="button" className="uw-nav-back" onClick={() => setFiles(false)}>
          <ArrowLeft size={14} /> Kod dosyaları
        </button>
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
          <Explorer onCollapseSidebar={() => setFiles(false)} />
        </div>
      </nav>
    );
  }

  const row = (item: NavItem) => (
    <button
      key={item.key}
      type="button"
      className={`uw-nav-item${active === item.key ? " active" : ""}`}
      aria-current={active === item.key ? "page" : undefined}
      onClick={() => go(item)}
    >
      {item.icon ? <span className="uw-nav-icon">{item.icon}</span> : null}
      <span>{item.label}</span>
    </button>
  );

  return (
    <nav className="uw-nav" aria-label="Studio">
      <div className="uw-nav-project">
        <div className="uw-nav-project-name" title={workspace ?? undefined}>
          {projectName ?? "Proje açılmadı"}
        </div>
      </div>
      <div className="uw-nav-scroll">
        <div className="uw-nav-group">
          {AREAS.map((a) => {
            const open = area === a.id;
            return (
              <div key={a.id} className={`uw-area${open ? " open" : ""}`}>
                <button
                  type="button"
                  className={`uw-nav-item uw-area-head${open ? " active" : ""}`}
                  aria-expanded={a.pages.length > 1 ? open : undefined}
                  onClick={() => go(a.pages[0]!)}
                >
                  <span className="uw-nav-icon">{a.icon}</span>
                  <span>{a.label}</span>
                </button>
                {open && a.pages.length > 1 ? <div className="uw-nav-sub">{a.pages.map(row)}</div> : null}
              </div>
            );
          })}
        </div>
        {expert ? (
          <div className="uw-nav-group">
            <div className="uw-nav-label">Uzman</div>
            <button type="button" className="uw-nav-item" onClick={() => setFiles(true)}>
              <span className="uw-nav-icon">
                <FolderTree size={I} />
              </span>
              <span>Kod dosyaları</span>
            </button>
            <button type="button" className="uw-nav-item uw-nav-more" onClick={() => setMoreOpen((v) => !v)} aria-expanded={moreOpen}>
              <span className="uw-nav-icon">{moreOpen ? <ChevronDown size={I} /> : <ChevronRight size={I} />}</span>
              <span>Araçlar</span>
            </button>
            {moreOpen ? <div className="uw-nav-sub">{EXPERT.map(row)}</div> : null}
          </div>
        ) : null}
      </div>
      <div className="uw-nav-foot">
        <label className="uw-nav-mode" title="Kod, dosya yolları ve teknik araçlar">
          <input type="checkbox" checked={expert} onChange={(e) => setDevDetails(e.target.checked)} />
          <span>Uzman modu</span>
        </label>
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

export { ALL_ITEMS as NAV_ITEMS };
