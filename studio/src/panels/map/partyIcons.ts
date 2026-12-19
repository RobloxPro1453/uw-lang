// Map pin icon presentation derived from the resolved `map_icon` id.
// P0 renders a family + colour + glyph + tooltip label so changing an icon has
// an immediate visible effect on both the 2D canvas and the 3D terrain pins.

export type IconFamily = "town" | "castle" | "village" | "camp" | "custom" | "unknown";
export type IconGlyph = "diamond" | "square" | "triangle" | "tent" | "star" | "dot";

export interface IconInfo {
  raw: string;
  id: string;
  family: IconFamily;
  familyLabel: string;
  label: string;
  color: string;
  glyph: IconGlyph;
}

export const ICON_FAMILY_COLORS: Record<IconFamily, string> = {
  town: "#eab308",
  castle: "#94a3b8",
  village: "#60a5fa",
  camp: "#f97316",
  custom: "#c084fc",
  unknown: "#38bdf8",
};

export const ICON_FAMILY_LABELS: Record<IconFamily, string> = {
  town: "Şehir",
  castle: "Kale",
  village: "Köy",
  camp: "Kamp",
  custom: "Özel",
  unknown: "Varsayılan",
};

const FAMILY_ICONS: Record<IconFamily, string[]> = {
  town: ["town", "town_steppe", "town_snow", "town_desert"],
  castle: ["castle_a", "castle_b", "castle_snow_a"],
  village: ["village_a", "village_snow_a"],
  camp: ["camp"],
  custom: [],
  unknown: [],
};

function baseId(raw: string): string {
  let t = raw.trim();
  if (t.startsWith("map_icon.")) t = t.slice("map_icon.".length);
  else if (t.startsWith("icon_")) t = t.slice("icon_".length);
  return t.replace(/^map_icon/, "").replace(/^icon_/, "");
}

export function familyOfIconId(id: string): IconFamily {
  const lower = id.toLowerCase();
  if (!lower) return "unknown";
  if (lower.startsWith("town")) return "town";
  if (lower.startsWith("castle")) return "castle";
  if (lower.startsWith("village")) return "village";
  if (lower.startsWith("camp")) return "camp";
  return "custom";
}

function suffixLabel(id: string): string {
  if (id.includes("steppe")) return "Bozkır";
  if (id.includes("snow")) return "Kar";
  if (id.includes("desert")) return "Çöl";
  if (id.endsWith("_a")) return "A";
  if (id.endsWith("_b")) return "B";
  return "";
}

export function iconInfo(raw: string | null | undefined, fallbackKind?: string): IconInfo {
  const cleaned = (raw ?? "").trim();
  const id = baseId(cleaned);
  let family = familyOfIconId(id);
  if (family === "unknown" && fallbackKind) {
    const lowerKind = fallbackKind.toLowerCase();
    if (lowerKind.startsWith("town")) family = "town";
    else if (lowerKind.startsWith("castle")) family = "castle";
    else if (lowerKind.startsWith("village")) family = "village";
  }
  const familyLabel = ICON_FAMILY_LABELS[family];
  const suffix = suffixLabel(id);
  const label = !id
    ? family === "unknown"
      ? "Varsayılan iğne"
      : `${familyLabel} (devralınan)`
    : family === "custom" || !suffix
      ? `${familyLabel} (${id.replace(/_/g, " ")})`
      : `${familyLabel} (${suffix})`;
  const glyph: IconGlyph =
    family === "town"
      ? "diamond"
      : family === "castle"
        ? "square"
        : family === "village"
          ? "triangle"
          : family === "camp"
            ? "tent"
            : family === "custom"
              ? "star"
              : "dot";
  return {
    raw: cleaned,
    id,
    family,
    familyLabel,
    label,
    color: ICON_FAMILY_COLORS[family],
    glyph,
  };
}

export interface IconCatalogEntry {
  value: string;
  id: string;
  label: string;
  family: IconFamily;
}

export const ICON_CATALOG: IconCatalogEntry[] = [
  { value: "map_icon.town", id: "town", label: "Şehir (Klasik)", family: "town" },
  { value: "map_icon.town_steppe", id: "town_steppe", label: "Şehir (Bozkır)", family: "town" },
  { value: "map_icon.town_snow", id: "town_snow", label: "Şehir (Kar)", family: "town" },
  { value: "map_icon.town_desert", id: "town_desert", label: "Şehir (Çöl)", family: "town" },
  { value: "map_icon.castle_a", id: "castle_a", label: "Kale A (Taş)", family: "castle" },
  { value: "map_icon.castle_b", id: "castle_b", label: "Kale B", family: "castle" },
  { value: "map_icon.castle_snow_a", id: "castle_snow_a", label: "Kale (Kar)", family: "castle" },
  { value: "map_icon.village_a", id: "village_a", label: "Köy A", family: "village" },
  { value: "map_icon.village_snow_a", id: "village_snow_a", label: "Köy (Kar)", family: "village" },
  { value: "map_icon.camp", id: "camp", label: "Kamp", family: "camp" },
];

/**
 * Cycles the icon inside the same family (`+1` forward, `-1` backward).
 * Unknown/inherited icons pick the first icon of the fallback family; custom
 * icons stay put because the project catalog owns their order.
 */
export function cycleIconSameFamily(
  currentIcon: string,
  direction: 1 | -1,
  fallbackKind?: string,
): string {
  const info = iconInfo(currentIcon, fallbackKind);
  if (info.family === "custom") return currentIcon;
  const ids = FAMILY_ICONS[info.family];
  if (!ids || ids.length === 0) return currentIcon;
  const currentId = info.id;
  const idx = ids.indexOf(currentId);
  if (idx < 0) return `map_icon.${direction > 0 ? ids[0] : ids[ids.length - 1]}`;
  const next = (idx + direction + ids.length) % ids.length;
  return `map_icon.${ids[next]}`;
}
