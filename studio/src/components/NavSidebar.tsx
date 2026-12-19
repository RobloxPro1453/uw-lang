// Studio navigation (TASARIM_SISTEMI §4, "Studio kurgusu"): the left column
// names what a modder works on, in words, grouped by area. One click opens one
// page; there are no tab strips to manage. The file tree is a sub-view of
// "Kod dosyaları", not the home of the app.

import { useEffect, useState, type ReactNode } from "react";
import {
  ArrowLeft,
  BookOpen,
  Box,
  ChevronDown,
  ChevronRight,
  Flag,
  FolderTree,
  Home,
  Image,
  Languages,
  LayoutTemplate,
  Map as MapIcon,
  MessagesSquare,
  Play,
  ScrollText,
  Settings,
  Shield,
  SlidersHorizontal,
  Swords,
  Tent,
  Trees,
  Users,
} from "lucide-react";
import { useStudio } from "../store";
import type { PanelKind } from "../lib/panels";
import Explorer from "../panels/explorer";

interface NavItem {
  /** Unique key; also what marks the item active. */
  key: string;
  label: string;
  icon: ReactNode;
  kind: PanelKind;
  params?: Record<string, unknown>;
  title?: string;
}

interface NavGroup {
  label?: string;
  items: NavItem[];
}

const I = 15;

const GROUPS: NavGroup[] = [
  {
    items: [{ key: "welcome", label: "Genel bakış", icon: <Home size={I} />, kind: "welcome", title: "Başlangıç" }],
  },
  {
    label: "İçerik",
    items: [
      { key: "tables:troops", label: "Birlikler", icon: <Users size={I} />, kind: "tables", params: { tab: "troops" } },
      { key: "tables:items", label: "Eşyalar", icon: <Swords size={I} />, kind: "tables", params: { tab: "items" } },
      { key: "tables:factions", label: "Fraksiyonlar", icon: <Flag size={I} />, kind: "tables", params: { tab: "factions" } },
      { key: "tables:parties", label: "Partiler", icon: <Tent size={I} />, kind: "tables", params: { tab: "parties" } },
      { key: "tables:party_templates", label: "Parti şablonları", icon: <Shield size={I} />, kind: "tables", params: { tab: "party_templates" } },
      { key: "character", label: "Karakter görünümü", icon: <Image size={I} />, kind: "character" },
    ],
  },
  {
    label: "Dünya",
    items: [
      { key: "map", label: "Harita", icon: <MapIcon size={I} />, kind: "map" },
      { key: "sceneprop", label: "Sahneler", icon: <Trees size={I} />, kind: "sceneprop" },
    ],
  },
  {
    label: "Hikâye",
    items: [
      { key: "dialog", label: "Diyalog ve menüler", icon: <MessagesSquare size={I} />, kind: "dialog" },
      { key: "tables:quests", label: "Görevler", icon: <ScrollText size={I} />, kind: "tables", params: { tab: "quests" } },
    ],
  },
  {
    label: "Oyun",
    items: [
      { key: "screen", label: "Ekranlar", icon: <LayoutTemplate size={I} />, kind: "screen" },
      { key: "tweak", label: "Oyun ayarları", icon: <SlidersHorizontal size={I} />, kind: "tweak" },
      { key: "translate", label: "Çeviri", icon: <Languages size={I} />, kind: "translate" },
    ],
  },
  {
    label: "Varlıklar",
    items: [
      { key: "model3d", label: "Modeller", icon: <Box size={I} />, kind: "model3d" },
      { key: "assets", label: "Dosya kitaplığı", icon: <BookOpen size={I} />, kind: "assets" },
    ],
  },
];

const MORE: NavItem[] = [
  { key: "tables:skills", label: "Beceriler", icon: null, kind: "tables", params: { tab: "skills" } },
  { key: "tables:scene_props", label: "Sahne nesneleri", icon: null, kind: "tables", params: { tab: "scene_props" } },
  { key: "tables:raw", label: "Tüm tablolar", icon: null, kind: "tables", params: { tab: "raw" } },
  { key: "references", label: "Referanslar", icon: null, kind: "references" },
  { key: "audit", label: "Varlık denetimi", icon: null, kind: "audit" },
  { key: "sim", label: "Simülasyon", icon: null, kind: "sim" },
  { key: "watch", label: "Canlı izleme", icon: null, kind: "watch" },
  { key: "package", label: "Paketleme", icon: null, kind: "package" },
  { key: "atlas", label: "Oyun verisi", icon: null, kind: "atlas" },
  { key: "flow", label: "Akış grafiği", icon: null, kind: "flow" },
  { key: "forge", label: "Kod üretici", icon: null, kind: "forge" },
  { key: "decompile", label: "Mod çözücü", icon: null, kind: "decompile" },
  { key: "coverage", label: "Kapsam", icon: null, kind: "coverage" },
  { key: "team", label: "Ekip", icon: null, kind: "team" },
  { key: "academy", label: "Akademi", icon: null, kind: "academy" },
];

const ALL_ITEMS = [...GROUPS.flatMap((g) => g.items), ...MORE];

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
        <button
          type="button"
          className="uw-btn uw-btn-primary uw-nav-play"
          disabled={!workspace}
          onClick={() => go({ key: "play", label: "Oyunda dene", icon: null, kind: "play", title: "Oyna" })}
        >
          <Play size={13} /> Oyunda dene
        </button>
      </div>
      <div className="uw-nav-scroll">
        {GROUPS.map((g, i) => (
          <div key={i} className="uw-nav-group">
            {g.label ? <div className="uw-nav-label">{g.label}</div> : null}
            {g.items.map(row)}
          </div>
        ))}
        <div className="uw-nav-group">
          <div className="uw-nav-label">Kod</div>
          <button type="button" className="uw-nav-item" onClick={() => setFiles(true)}>
            <span className="uw-nav-icon">
              <FolderTree size={I} />
            </span>
            <span>Kod dosyaları</span>
          </button>
        </div>
        <div className="uw-nav-group">
          <button type="button" className="uw-nav-item uw-nav-more" onClick={() => setMoreOpen((v) => !v)} aria-expanded={moreOpen}>
            <span className="uw-nav-icon">{moreOpen ? <ChevronDown size={I} /> : <ChevronRight size={I} />}</span>
            <span>Diğer araçlar</span>
          </button>
          {moreOpen ? <div className="uw-nav-sub">{MORE.map(row)}</div> : null}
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

export { ALL_ITEMS as NAV_ITEMS };
