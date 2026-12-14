// Central registry of UW Studio panels: single source of truth for ActivityBar,
// TitleBar ("Görünüm" menu), CommandPalette, and Welcome launcher cards.
// Keeps the left icon rail focused on daily modder tools while making every
// secondary/developer panel discoverable with its name and description.

import {
  Anvil,
  BookOpen,
  Box,
  Boxes,
  Bug,
  ClipboardCheck,
  Eye,
  FlaskConical,
  Gauge,
  GraduationCap,
  Image as ImageIcon,
  Languages,
  Layers,
  Map as MapIcon,
  MessageSquare,
  Package,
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
import { PHOTO_PANEL_HIDDEN, type PanelKind } from "../store";

export type PanelCategory = "modding" | "assets" | "run" | "tools" | "diagnostics";

export interface PanelCategoryMeta {
  id: PanelCategory;
  label: string;
}

export const PANEL_CATEGORIES: readonly PanelCategoryMeta[] = [
  { id: "modding", label: "Modlama ve Veri" },
  { id: "assets", label: "Varlıklar ve 3B" },
  { id: "run", label: "Çalıştır ve Yayınla" },
  { id: "tools", label: "Kod ve Gelişmiş" },
  { id: "diagnostics", label: "Çıktı" },
];

export type RailPlacement = "primary-top" | "primary-mid" | "overflow" | "bottom";

export interface PanelMeta {
  kind: PanelKind;
  title: string;
  /** Compact 1-word label displayed under the icon on the left rail. */
  shortLabel: string;
  /** Tooltip / menu label. */
  label: string;
  /** Short 2–4 word hint shown in the launcher popover and command palette. */
  hint: string;
  icon: LucideIcon;
  category: PanelCategory;
  rail: RailPlacement;
  hidden?: boolean;
}

const ALL_PANELS: readonly PanelMeta[] = [
  // --- Modlama ve Veri (daily core tools) ---
  {
    kind: "tables",
    title: "Tablo Editörü",
    shortLabel: "Tablo",
    label: "Tablo Editörü — kayıtları düzenle",
    hint: "asker, eşya, parti kayıtları",
    icon: Table,
    category: "modding",
    rail: "primary-top",
  },
  {
    kind: "character",
    title: "Karakter Stüdyosu",
    shortLabel: "Karakter",
    label: "Karakter Stüdyosu — asker + ekipman",
    hint: "asker istatistik ve ekipmanı",
    icon: User,
    category: "modding",
    rail: "primary-top",
  },
  {
    kind: "dialog",
    title: "Diyalog Grafı",
    shortLabel: "Diyalog",
    label: "Diyalog Grafı — konuşma ve menü akışı",
    hint: "konuşma ve menü akışı",
    icon: MessageSquare,
    category: "modding",
    rail: "primary-top",
  },
  {
    kind: "map",
    title: "Harita Editörü",
    shortLabel: "Harita",
    label: "Harita Editörü — Calradia parti konumları",
    hint: "parti konumlarını düzenle",
    icon: MapIcon,
    category: "modding",
    rail: "primary-top",
  },
  {
    kind: "sceneprop",
    title: "Sahne / Prop",
    shortLabel: "Sahne",
    label: "Sahne / Prop — sahne kayıtları ve proplar",
    hint: "sahne kayıtları ve .sco",
    icon: Boxes,
    category: "modding",
    rail: "overflow",
  },
  {
    kind: "translate",
    title: "Çeviri",
    shortLabel: "Çeviri",
    label: "Çeviri — strings tablosu",
    hint: "strings ve dil CSV dosyaları",
    icon: Languages,
    category: "modding",
    rail: "overflow",
  },

  // --- Varlıklar ve 3B ---
  {
    kind: "model3d",
    title: "3B Model",
    shortLabel: "3B",
    label: "3B Model — BRF ağ önizleme",
    hint: "BRF 3B ağ önizleme",
    icon: Box,
    category: "assets",
    rail: "primary-mid",
  },
  {
    kind: "assets",
    title: "Varlıklar",
    shortLabel: "Varlık",
    label: "Varlıklar — BRF / doku / ses",
    hint: "BRF, doku ve ses tarayıcı",
    icon: Shapes,
    category: "assets",
    rail: "primary-mid",
  },
  {
    kind: "audit",
    title: "Varlık Denetimi",
    shortLabel: "Denetim",
    label: "Varlık Denetimi — eksik mesh / doku / ses",
    hint: "eksik mesh, doku, ses tara",
    icon: ClipboardCheck,
    category: "assets",
    rail: "overflow",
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
    hidden: PHOTO_PANEL_HIDDEN,
  },

  // --- Çalıştır ve Yayınla ---
  {
    kind: "play",
    title: "Oyna",
    shortLabel: "Oyna",
    label: "Oyna — oyunu başlat + log",
    hint: "Warband başlat ve rgl_log izle",
    icon: Play,
    category: "run",
    rail: "primary-mid",
  },
  {
    kind: "watch",
    title: "Watch",
    shortLabel: "Watch",
    label: "Watch — otomatik kontrol / derleme",
    hint: "kayıt sonrası otomatik kontrol",
    icon: Eye,
    category: "run",
    rail: "overflow",
  },
  {
    kind: "sim",
    title: "Simülasyon",
    shortLabel: "Sim",
    label: "Simülasyon — betiği VM'de koş",
    hint: "betiği sanal makinede dene",
    icon: FlaskConical,
    category: "run",
    rail: "overflow",
  },
  {
    kind: "package",
    title: "Paketleme",
    shortLabel: "Paket",
    label: "Paketleme — yayın zip'i oluştur",
    hint: "modu yayın için paketle",
    icon: Package,
    category: "run",
    rail: "overflow",
  },

  // --- Kod ve Gelişmiş ---
  {
    kind: "references",
    title: "Referanslar",
    shortLabel: "Ara",
    label: "Referanslar — nerede kullanılıyor",
    hint: "projede metin / sembol ara",
    icon: Search,
    category: "tools",
    rail: "primary-mid",
  },
  {
    kind: "atlas",
    title: "Atlas",
    shortLabel: "Atlas",
    label: "Atlas — UW sözlük ve işlemler",
    hint: "UW dil sözlüğü",
    icon: BookOpen,
    category: "tools",
    rail: "overflow",
  },
  {
    kind: "flow",
    title: "Flow",
    shortLabel: "Flow",
    label: "Flow şeması — mod akış grafı",
    hint: "mod akış grafı",
    icon: Workflow,
    category: "tools",
    rail: "overflow",
  },
  {
    kind: "forge",
    title: "Forge",
    shortLabel: "Forge",
    label: "Forge — kayıt ızgarası",
    hint: "decompile kayıt ızgarası",
    icon: Anvil,
    category: "tools",
    rail: "overflow",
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
  },
  {
    kind: "team",
    title: "Ekip",
    shortLabel: "Ekip",
    label: "Ekip — değişiklikler ve notlar",
    hint: "git değişiklikleri ve notlar",
    icon: Users,
    category: "tools",
    rail: "overflow",
  },
  {
    kind: "academy",
    title: "Akademi",
    shortLabel: "Akademi",
    label: "Akademi — UW öğrenme yolu",
    hint: "adım adım UW dersleri",
    icon: GraduationCap,
    category: "tools",
    rail: "overflow",
  },
  {
    kind: "coverage",
    title: "Kapsam",
    shortLabel: "Kapsam",
    label: "Kapsam — derleyici kapsama durumu",
    hint: "geliştirici kapsam ölçümü",
    icon: Gauge,
    category: "tools",
    rail: "overflow",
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
  },
];

export const VISIBLE_PANELS: readonly PanelMeta[] = ALL_PANELS.filter((p) => !p.hidden);

export function panelsByRail(placement: RailPlacement): PanelMeta[] {
  return VISIBLE_PANELS.filter((p) => p.rail === placement);
}

export function panelsByCategory(category: PanelCategory): PanelMeta[] {
  return VISIBLE_PANELS.filter((p) => p.category === category);
}

export function panelByKind(kind: PanelKind): PanelMeta | undefined {
  return VISIBLE_PANELS.find((p) => p.kind === kind);
}
