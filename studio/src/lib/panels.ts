// Single panel registry for UW Studio: one source of truth for dock component
// loaders, titles, ActivityBar rail placement, categories, and dock placement.
// App.tsx builds its dockview component map from here, store.tsx reads bottom
// kinds / center anchor order / default titles from here, and ActivityBar is
// rendered from here.

import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import {
  Anvil,
  BookOpen,
  Box,
  Boxes,
  Bug,
  ClipboardCheck,
  Eye,
  FileCode2,
  FlaskConical,
  Gauge,
  GraduationCap,
  Home,
  Image as ImageIcon,
  Languages,
  Layers,
  Map as MapIcon,
  MessageSquare,
  Package,
  Play,
  Search,
  Shapes,
  SlidersHorizontal,
  Table,
  Terminal,
  User,
  Users,
  Workflow,
  type LucideIcon,
} from "lucide-react";

export type PanelKind =
  | "welcome"
  | "editor"
  | "flow"
  | "decompile"
  | "console"
  | "problems"
  | "forge"
  | "photo"
  | "model3d"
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
  | "tools"
  | "sim"
  | "tweak"
  | "screen";

/** Photo bench (Photocraft bridge + fabric quick edit + DDS save) is enabled.
 *  The flag is kept for `panels/model3d` which reads it to show its
 *  "open in photo bench" action. */
export const PHOTO_PANEL_HIDDEN = false;

export type PanelCategory = "general" | "modding" | "assets" | "run" | "tools" | "diagnostics";

export interface PanelCategoryMeta {
  id: PanelCategory;
  label: string;
}

export const PANEL_CATEGORIES: readonly PanelCategoryMeta[] = [
  { id: "general", label: "Genel" },
  { id: "modding", label: "Modlama ve Veri" },
  { id: "assets", label: "Varlıklar ve 3B" },
  { id: "run", label: "Çalıştır ve Yayınla" },
  { id: "tools", label: "Kod ve Gelişmiş" },
  { id: "diagnostics", label: "Çıktı" },
];

export type RailPlacement = "primary-top" | "primary-mid" | "overflow" | "bottom";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type PanelComponent = LazyExoticComponent<ComponentType<any>>;

export interface PanelMeta {
  kind: PanelKind;
  /** Window/tab title and default openPanel title. */
  title: string;
  /** Compact 1-word label displayed under the icon on the left rail. */
  shortLabel: string;
  /** Tooltip / menu label. */
  label: string;
  /** Short 2–4 word hint shown in the launcher popover and command palette. */
  hint: string;
  icon: LucideIcon;
  category: PanelCategory;
  /** ActivityBar placement; null = not listed on the rail (welcome, editor). */
  rail: RailPlacement | null;
  /** Dockview component loader (lazy; one per panel module). */
  component: PanelComponent;
  /**
   * Center reference-anchor priority used by store.openPanel: lower opens a
   * new tab next to an earlier, more stable center panel. Omitted = never
   * used as a center anchor (photo bench, bottom panels).
   */
  centerRank?: number;
}

export const PANEL_REGISTRY: readonly PanelMeta[] = [
  {
    kind: "welcome",
    title: "Başlangıç",
    shortLabel: "Başlangıç",
    label: "Başlangıç: son projeler ve yeni proje",
    hint: "son projeler ve yeni proje",
    icon: Home,
    category: "general",
    rail: null,
    centerRank: 0,
    component: lazy(() => import("../panels/welcome")),
  },
  {
    kind: "editor",
    title: "Editör",
    shortLabel: "Editör",
    label: "Editör: kod düzenleyici",
    hint: "UW kodu düzenle",
    icon: FileCode2,
    category: "tools",
    rail: null,
    centerRank: 1,
    component: lazy(() => import("../panels/editor")),
  },

  // --- Modlama ve Veri (daily core tools) ---
  {
    kind: "tables",
    title: "Tablo Editörü",
    shortLabel: "Tablo",
    label: "Tablo Editörü: kayıtları düzenle",
    hint: "asker, eşya, parti kayıtları",
    icon: Table,
    category: "modding",
    rail: "primary-top",
    centerRank: 13,
    component: lazy(() => import("../panels/tables")),
  },
  {
    kind: "character",
    title: "Karakter Stüdyosu",
    shortLabel: "Karakter",
    label: "Karakter Stüdyosu: asker + ekipman",
    hint: "asker istatistik ve ekipmanı",
    icon: User,
    category: "modding",
    rail: "primary-top",
    centerRank: 14,
    component: lazy(() => import("../panels/character")),
  },
  {
    kind: "dialog",
    title: "Diyalog Grafı",
    shortLabel: "Diyalog",
    label: "Diyalog Grafı: konuşma ve menü akışı",
    hint: "konuşma ve menü akışı",
    icon: MessageSquare,
    category: "modding",
    rail: "primary-top",
    centerRank: 15,
    component: lazy(() => import("../panels/dialog")),
  },
  {
    kind: "map",
    title: "Harita Atölyesi",
    shortLabel: "Harita",
    label: "Harita Atölyesi: arazi, yerleşim, sahneler ve proplar",
    hint: "arazi, sahneler ve .sco",
    icon: MapIcon,
    category: "modding",
    rail: "primary-top",
    centerRank: 16,
    component: lazy(() => import("../panels/map/scene/MapAtelier")),
  },
  {
    kind: "tools",
    title: "Araçlar",
    shortLabel: "Araçlar",
    label: "Araçlar: topluluk araçlarını indir, kur, aç",
    hint: "OpenBRF, Thorgrim, Morgh, Cartographer…",
    icon: Boxes,
    category: "modding",
    rail: "overflow",
    centerRank: 20,
    component: lazy(() => import("../panels/tools")),
  },
  {
    kind: "sceneprop",
    title: "Sahneler & Proplar",
    shortLabel: "Sahne",
    label: "Sahne / Prop: Harita Atölyesi > Sahneler & Proplar (geçiş)",
    hint: "sahne kayıtları ve .sco (Harita Atölyesi'nde açılır)",
    icon: Boxes,
    category: "modding",
    rail: "overflow",
    centerRank: 21,
    component: lazy(() => import("../panels/map/scene/ScenePropRedirect")),
  },
  {
    kind: "tweak",
    title: "Oyun Ayarları",
    shortLabel: "Denge",
    label: "Oyun Ayarları: denge ayarları",
    hint: "152 G ayar · R salt-okur",
    icon: SlidersHorizontal,
    category: "modding",
    rail: "primary-top",
    centerRank: 23,
    component: lazy(() => import("../panels/tweak")),
  },
  {
    kind: "screen",
    title: "Ekran Önizleme",
    shortLabel: "Ekran",
    label: "Ekran Önizleme: 1000×750 tuval ve yerleştirme",
    hint: "screen önizle ve taşı",
    icon: Eye,
    category: "modding",
    rail: "primary-top",
    centerRank: 24,
    component: lazy(() => import("../panels/screen")),
  },
  {
    kind: "translate",
    title: "Çeviri",
    shortLabel: "Çeviri",
    label: "Çeviri: strings tablosu",
    hint: "strings ve dil CSV dosyaları",
    icon: Languages,
    category: "modding",
    rail: "overflow",
    centerRank: 6,
    component: lazy(() => import("../panels/translate")),
  },

  // --- Varlıklar ve 3B ---
  {
    kind: "model3d",
    title: "3B Model",
    shortLabel: "3B",
    label: "3B Model: BRF ağ önizleme",
    hint: "BRF 3B ağ önizleme",
    icon: Box,
    category: "assets",
    rail: "primary-mid",
    centerRank: 10,
    component: lazy(() => import("../panels/model3d")),
  },
  {
    kind: "assets",
    title: "Varlıklar",
    shortLabel: "Varlık",
    label: "Varlıklar: BRF / doku / ses",
    hint: "BRF, doku ve ses tarayıcı",
    icon: Shapes,
    category: "assets",
    rail: "primary-mid",
    centerRank: 9,
    component: lazy(() => import("../panels/assets")),
  },
  {
    kind: "audit",
    title: "Varlık Denetimi",
    shortLabel: "Denetim",
    label: "Varlık Denetimi: eksik mesh / doku / ses",
    hint: "eksik mesh, doku, ses tara",
    icon: ClipboardCheck,
    category: "assets",
    rail: "overflow",
    centerRank: 17,
    component: lazy(() => import("../panels/audit")),
  },
  {
    kind: "photo",
    title: "Fotoğraf",
    shortLabel: "Foto",
    label: "Fotoğraf tezgâhı (tam ekran)",
    hint: "doku düzenleyici",
    icon: ImageIcon,
    category: "assets",
    rail: "overflow",
    component: lazy(() => import("../panels/photo")),
  },

  // --- Çalıştır ve Yayınla ---
  {
    kind: "play",
    title: "Oyna",
    shortLabel: "Oyna",
    label: "Oyna: oyunu başlat + log",
    hint: "Warband başlat ve rgl_log izle",
    icon: Play,
    category: "run",
    rail: "primary-mid",
    centerRank: 5,
    component: lazy(() => import("../panels/play")),
  },
  {
    kind: "watch",
    title: "Watch",
    shortLabel: "Watch",
    label: "Watch: otomatik kontrol / derleme",
    hint: "kayıt sonrası otomatik kontrol",
    icon: Eye,
    category: "run",
    rail: "overflow",
    centerRank: 18,
    component: lazy(() => import("../panels/watch")),
  },
  {
    kind: "sim",
    title: "Simülasyon",
    shortLabel: "Sim",
    label: "Simülasyon: betiği VM'de koş",
    hint: "betiği sanal makinede dene",
    icon: FlaskConical,
    category: "run",
    rail: "overflow",
    centerRank: 22,
    component: lazy(() => import("../panels/sim")),
  },
  {
    kind: "package",
    title: "Paketleme",
    shortLabel: "Paket",
    label: "Paketleme: yayın zip'i oluştur",
    hint: "modu yayın için paketle",
    icon: Package,
    category: "run",
    rail: "overflow",
    centerRank: 19,
    component: lazy(() => import("../panels/package")),
  },

  // --- Kod ve Gelişmiş ---
  {
    kind: "references",
    title: "Referanslar",
    shortLabel: "Ara",
    label: "Referanslar: nerede kullanılıyor",
    hint: "projede metin / sembol ara",
    icon: Search,
    category: "tools",
    rail: "primary-mid",
    centerRank: 12,
    component: lazy(() => import("../panels/references")),
  },
  {
    kind: "atlas",
    title: "Atlas",
    shortLabel: "Atlas",
    label: "Atlas: UW sözlük ve işlemler",
    hint: "UW dil sözlüğü",
    icon: BookOpen,
    category: "tools",
    rail: "overflow",
    centerRank: 7,
    component: lazy(() => import("../panels/atlas")),
  },
  {
    kind: "flow",
    title: "Flow",
    shortLabel: "Flow",
    label: "Flow şeması: mod akış grafı",
    hint: "mod akış grafı",
    icon: Workflow,
    category: "tools",
    rail: "overflow",
    centerRank: 3,
    component: lazy(() => import("../panels/flow")),
  },
  {
    kind: "forge",
    title: "Forge",
    shortLabel: "Forge",
    label: "Forge: kayıt ızgarası",
    hint: "decompile kayıt ızgarası",
    icon: Anvil,
    category: "tools",
    rail: "overflow",
    centerRank: 4,
    component: lazy(() => import("../panels/forge")),
  },
  {
    kind: "decompile",
    title: "Decompile",
    shortLabel: "Decomp",
    label: "Decompile blokları",
    hint: "geri derlenmiş kod blokları",
    icon: Layers,
    category: "tools",
    rail: "overflow",
    centerRank: 2,
    component: lazy(() => import("../panels/decompile")),
  },
  {
    kind: "team",
    title: "Ekip",
    shortLabel: "Ekip",
    label: "Ekip: değişiklikler ve notlar",
    hint: "git değişiklikleri ve notlar",
    icon: Users,
    category: "tools",
    rail: "overflow",
    centerRank: 8,
    component: lazy(() => import("../panels/team")),
  },
  {
    kind: "academy",
    title: "Akademi",
    shortLabel: "Akademi",
    label: "Akademi: UW öğrenme yolu",
    hint: "adım adım UW dersleri",
    icon: GraduationCap,
    category: "tools",
    rail: "overflow",
    centerRank: 20,
    component: lazy(() => import("../panels/academy")),
  },
  {
    kind: "coverage",
    title: "Kapsam",
    shortLabel: "Kapsam",
    label: "Kapsam: derleyici kapsama durumu",
    hint: "geliştirici kapsam ölçümü",
    icon: Gauge,
    category: "tools",
    rail: "overflow",
    centerRank: 11,
    component: lazy(() => import("../panels/coverage")),
  },

  // --- Çıktı (bottom pinned) ---
  {
    kind: "problems",
    title: "Sorunlar",
    shortLabel: "Sorunlar",
    label: "Sorunlar",
    hint: "derleyici uyarı ve hataları",
    icon: Bug,
    category: "diagnostics",
    rail: "bottom",
    component: lazy(() => import("../panels/problems")),
  },
  {
    kind: "console",
    title: "Konsol",
    shortLabel: "Konsol",
    label: "Konsol",
    hint: "çalışma günlüğü",
    icon: Terminal,
    category: "diagnostics",
    rail: "bottom",
    component: lazy(() => import("../panels/console")),
  },
];

/** All dock panels, in registry order. */
export const VISIBLE_PANELS: readonly PanelMeta[] = PANEL_REGISTRY;

/** Dockview component loaders keyed by panel kind. */
export const PANEL_COMPONENTS = Object.fromEntries(
  PANEL_REGISTRY.map((panel) => [panel.kind, panel.component]),
) as Record<PanelKind, PanelComponent>;

export function panelsByRail(placement: RailPlacement): PanelMeta[] {
  return PANEL_REGISTRY.filter((p) => p.rail === placement);
}

export function panelsByCategory(category: PanelCategory): PanelMeta[] {
  return PANEL_REGISTRY.filter((p) => p.category === category);
}

export function panelByKind(kind: PanelKind): PanelMeta | undefined {
  return PANEL_REGISTRY.find((p) => p.kind === kind);
}

/** Default window/tab title for a panel kind. */
export function panelTitle(kind: PanelKind): string {
  return panelByKind(kind)?.title ?? kind;
}

/** Bottom-dock kinds (Konsol / Sorunlar), derived from rail placement. */
export const BOTTOM_PANEL_KINDS: ReadonlySet<string> = new Set(
  PANEL_REGISTRY.filter((p) => p.rail === "bottom").map((p) => p.kind),
);

/** Center reference anchors, most stable first (by centerRank). */
export const CENTER_PANEL_ORDER: readonly PanelKind[] = PANEL_REGISTRY.filter(
  (p) => p.centerRank !== undefined,
)
  .slice()
  .sort((a, b) => (a.centerRank ?? 0) - (b.centerRank ?? 0))
  .map((p) => p.kind);
