// Single panel registry for UW Studio v2.
// Every workspace panel (Home, Code, Live Screen Preview, Pieces, Test & Play,
// Compare & Balance, Community Tools, Problems, Console) lives here.

import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import {
  Boxes,
  Bug,
  Eye,
  FileCode2,
  Home,
  Package,
  Play,
  Puzzle,
  Scale,
  Terminal,
  type LucideIcon,
} from "lucide-react";

export type PanelKind =
  | "welcome"
  | "editor"
  | "preview"
  | "pieces"
  | "play"
  | "inspect"
  | "tools"
  | "release"
  | "problems"
  | "console";

export type PanelCategory = "general" | "tools" | "run" | "diagnostics";

export interface PanelCategoryMeta {
  id: PanelCategory;
  label: string;
}

export const PANEL_CATEGORIES: readonly PanelCategoryMeta[] = [
  { id: "general", label: "Genel" },
  { id: "tools", label: "Modlama ve Kod" },
  { id: "run", label: "Önizle, Test ve Oyna" },
  { id: "diagnostics", label: "Çıktı" },
];

export type RailPlacement = "primary" | "bottom";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type PanelComponent = LazyExoticComponent<ComponentType<any>>;

export interface PanelMeta {
  kind: PanelKind;
  /** Window/tab title and default openPanel title. */
  title: string;
  shortLabel: string;
  /** Tooltip / menu label. */
  label: string;
  /** Short hint shown in the command palette. */
  hint: string;
  icon: LucideIcon;
  category: PanelCategory;
  rail: RailPlacement | null;
  component: PanelComponent;
  /** Center anchor priority for store.openPanel (lower = more stable). */
  centerRank?: number;
}

export const PANEL_REGISTRY: readonly PanelMeta[] = [
  {
    kind: "welcome",
    title: "Ana Sayfa",
    shortLabel: "Ana Sayfa",
    label: "Ana Sayfa: proje aç, yeni Pascal modu başlat",
    hint: "proje aç, yeni mod",
    icon: Home,
    category: "general",
    rail: "primary",
    centerRank: 0,
    component: lazy(() => import("../panels/welcome")),
  },
  {
    kind: "editor",
    title: "Kod",
    shortLabel: "Kod",
    label: "Kod: Pascal (.uw) dosyalarını düzenle",
    hint: "UW kodu düzenle",
    icon: FileCode2,
    category: "tools",
    rail: null,
    centerRank: 1,
    component: lazy(() => import("../panels/editor")),
  },
  {
    kind: "pieces",
    title: "Parçalar",
    shortLabel: "Parçalar",
    label: "Parçalar: hazır UW parçalarını (uw add) ekle",
    hint: "bank, ledger, inn, caravan…",
    icon: Puzzle,
    category: "tools",
    rail: "primary",
    centerRank: 2,
    component: lazy(() => import("../panels/pieces")),
  },
  {
    kind: "preview",
    title: "Ekran Önizleme",
    shortLabel: "Önizleme",
    label: "Ekran Önizleme: 1000×750 ekran ve HUD denetimi (uw preview)",
    hint: "canlı SVG ekran önizleme",
    icon: Eye,
    category: "run",
    rail: "primary",
    centerRank: 3,
    component: lazy(() => import("../panels/preview")),
  },
  {
    kind: "play",
    title: "Test & Oyna",
    shortLabel: "Oyna",
    label: "Test & Oyna: Warband başlat, robotla test et, simülasyon oyna",
    hint: "uw run, uw test, uw play",
    icon: Play,
    category: "run",
    rail: "primary",
    centerRank: 4,
    component: lazy(() => import("../panels/play")),
  },
  {
    kind: "inspect",
    title: "Fark & Denge",
    shortLabel: "İncele",
    label: "Fark & Denge: Native farkları (uw compare) ve ekonomi dengesi (uw balance)",
    hint: "uw compare, uw balance",
    icon: Scale,
    category: "tools",
    rail: "primary",
    centerRank: 5,
    component: lazy(() => import("../panels/inspect")),
  },
  {
    kind: "tools",
    title: "Topluluk Araçları",
    shortLabel: "Araçlar",
    label: "Topluluk Araçları: OpenBRF, Thorgrim, Morgh, Cartographer",
    hint: "dış araçları indir, kur, aç",
    icon: Boxes,
    category: "tools",
    rail: "primary",
    centerRank: 6,
    component: lazy(() => import("../panels/tools")),
  },
  {
    kind: "release",
    title: "Yayınla",
    shortLabel: "Yayınla",
    label: "Yayınla: ön kontrol ve deterministik .zip mod paketi",
    hint: "modu paketle ve paylaş",
    icon: Package,
    category: "run",
    rail: "primary",
    centerRank: 7,
    component: lazy(() => import("../panels/release")),
  },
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

/** Dockview component loaders keyed by panel kind. */
export const PANEL_COMPONENTS = Object.fromEntries(
  PANEL_REGISTRY.map((panel) => [panel.kind, panel.component]),
) as Record<PanelKind, PanelComponent>;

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
export const CENTER_PANEL_ORDER: readonly PanelKind[] = PANEL_REGISTRY.filter((p) => p.centerRank !== undefined)
  .slice()
  .sort((a, b) => (a.centerRank ?? 0) - (b.centerRank ?? 0))
  .map((p) => p.kind);
