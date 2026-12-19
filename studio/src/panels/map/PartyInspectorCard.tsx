// Comprehensive 4-Tab Location & Structure Inspector for UW Studio Map Editor:
// 1. Genel: identity (`name`), live Atlas/project `faction`, world `(X, Y)` coordinates.
// 2. İkon: live Atlas/project `map_icon` SearchSelect + custom `new map_icon.*` creator (BRF meshes + scale + auto `on game.start` bind).
// 3. Menü: live Atlas/project `menu` SearchSelect + visual Custom Menu Builder (live Atlas `mesh.pic_*`
//    background via `on enter { game.background_mesh = ... }`, `text_color`, options, and `on game.event_party_encounter` hook).
// 4. İç Mekân: custom `new scene.*` creator with live Atlas scenes, `scene_flags`, `terrain_code`, and BRF mesh.
// Everything generates 100% pure, Atlas-validated UW code (zero compiler gameplay keywords).

import { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  Code2,
  Compass,
  DoorOpen,
  Image as ImageIcon,
  Layers,
  MapPin,
  Plus,
  RotateCcw,
  RotateCw,
  Save,
  ScrollText,
  Sparkles,
  Trash2,
} from "lucide-react";
import { iconInfo } from "./partyIcons";
import { normalizeDegrees } from "./mapHistory";
import {
  api,
  inTauri,
  type AtlasTableEntry,
  type MenuOptionSpec,
  type TableRecord,
  type TableSaveFieldInput,
} from "../../api";
import SearchSelect, { type SearchSelectOption } from "../../components/SearchSelect";
import { quoteKitText, unquoteKitText } from "../../lib/kitText";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";

type InspectorSection = "general" | "icon" | "menu" | "scene";

const FACTION_FALLBACK: SearchSelectOption[] = [
  { value: "", label: "Miras alınan (değiştirme)", group: "Varsayılan" },
  { value: "faction.kingdom_1", label: "Svadya Krallığı", sublabel: "kingdom_1", group: "Kalradya" },
  { value: "faction.kingdom_2", label: "Vaegir Krallığı", sublabel: "kingdom_2", group: "Kalradya" },
  { value: "faction.kingdom_3", label: "Kergit Hanlığı", sublabel: "kingdom_3", group: "Kalradya" },
  { value: "faction.kingdom_4", label: "Nord Krallığı", sublabel: "kingdom_4", group: "Kalradya" },
  { value: "faction.kingdom_5", label: "Rodok Krallığı", sublabel: "kingdom_5", group: "Kalradya" },
  { value: "faction.kingdom_6", label: "Sarranid Sultanlığı", sublabel: "kingdom_6", group: "Kalradya" },
  { value: "faction.commoners", label: "Halk / Tarafsız", sublabel: "commoners", group: "Gruplar" },
  { value: "faction.outlaws", label: "Haydutlar", sublabel: "outlaws", group: "Gruplar" },
  { value: "faction.merchants", label: "Tüccarlar", sublabel: "merchants", group: "Gruplar" },
  { value: "faction.neutral", label: "Tarafsız", sublabel: "neutral", group: "Gruplar" },
  { value: "faction.player_faction", label: "Oyuncu Krallığı", sublabel: "player_faction", group: "Gruplar" },
];

const ICON_FALLBACK: SearchSelectOption[] = [
  { value: "", label: "Miras alınan (değiştirme)", group: "Varsayılan" },
  { value: "map_icon.town", label: "Şehir (Klasik)", sublabel: "town", group: "Yerleşim" },
  { value: "map_icon.town_steppe", label: "Şehir (Bozkır)", sublabel: "town_steppe", group: "Yerleşim" },
  { value: "map_icon.town_snow", label: "Şehir (Kar)", sublabel: "town_snow", group: "Yerleşim" },
  { value: "map_icon.town_desert", label: "Şehir (Çöl)", sublabel: "town_desert", group: "Yerleşim" },
  { value: "map_icon.castle_a", label: "Kale A (Taş)", sublabel: "castle_a", group: "Yerleşim" },
  { value: "map_icon.castle_b", label: "Kale B", sublabel: "castle_b", group: "Yerleşim" },
  { value: "map_icon.castle_snow_a", label: "Kale (Kar)", sublabel: "castle_snow_a", group: "Yerleşim" },
  { value: "map_icon.village_a", label: "Köy A", sublabel: "village_a", group: "Yerleşim" },
  { value: "map_icon.village_snow_a", label: "Köy (Kar)", sublabel: "village_snow_a", group: "Yerleşim" },
  { value: "map_icon.camp", label: "Kamp", sublabel: "camp", group: "Özel Yapı" },
];

const MENU_FALLBACK: SearchSelectOption[] = [
  { value: "", label: "Miras alınan (değiştirme)", group: "Varsayılan" },
  { value: "menu.town", label: "Şehir Menüsü", sublabel: "menu.town", group: "Native" },
  { value: "menu.castle", label: "Kale Menüsü", sublabel: "menu.castle", group: "Native" },
  { value: "menu.village", label: "Köy Menüsü", sublabel: "menu.village", group: "Native" },
  { value: "menu.camp", label: "Kamp Menüsü", sublabel: "menu.camp", group: "Native" },
  { value: "none", label: "Menü Yok", sublabel: "none", group: "Varsayılan" },
];

const SCENE_FLAG_OPTIONS: Array<{ id: string; label: string }> = [
  { id: "sf_indoors", label: "Kapalı Mekân (sf_indoors)" },
  { id: "sf_generate", label: "Arazi Üret (sf_generate)" },
  { id: "sf_no_horses", label: "At Yasak (sf_no_horses)" },
  { id: "sf_force_skybox", label: "Gökyüzü (sf_force_skybox)" },
  { id: "sf_muddy_water", label: "Çamurlu Su (sf_muddy_water)" },
];

const MISSION_TEMPLATE_PRESETS: SearchSelectOption[] = [
  { value: "town_center", label: "Şehir Yürüyüşü", sublabel: "town_center", group: "Gezi" },
  { value: "visit_town_castle", label: "Kale / Salon Ziyareti", sublabel: "visit_town_castle", group: "Gezi" },
  { value: "village_center", label: "Köy Gezisi", sublabel: "village_center", group: "Gezi" },
  { value: "lead_charge", label: "Savaş / Çatışma", sublabel: "lead_charge", group: "Aksiyon" },
  { value: "alley_fight", label: "Sokak / Pusu Çatışması", sublabel: "alley_fight", group: "Aksiyon" },
  { value: "conversation_encounter", label: "Konuşma Sahnesi", sublabel: "conversation_encounter", group: "Diyalog" },
];

function extractRefValue(raw: string | undefined, prefix: string, refPrefix: string): string {
  if (!raw) return "";
  const t = raw.trim();
  if (!t || t === "0" || t === "none") return t === "none" ? "none" : "";
  if (t.startsWith(`${refPrefix}.`)) return t;
  if (t.startsWith(prefix)) return `${refPrefix}.${t.slice(prefix.length)}`;
  return `${refPrefix}.${t}`;
}

function readPartyField(record: TableRecord, fieldName: string): string {
  const f = record.fields.find((x) => x.name === fieldName);
  if (!f) return "";
  if (typeof f.value === "string") return f.value;
  return f.text ?? "";
}

function readPartyIcon(record: TableRecord): string {
  const pf = record.fields.find((x) => x.name === "party_flags");
  if (!pf) return "";
  if (pf.value && typeof pf.value === "object" && !Array.isArray(pf.value)) {
    const icon = (pf.value as Record<string, unknown>).icon;
    if (typeof icon === "string") return extractRefValue(icon, "icon_", "map_icon");
  }
  const m = pf.text.match(/\bicon\s*=?\s*([A-Za-z0-9_.]+)/);
  if (m && m[1]) return extractRefValue(m[1], "icon_", "map_icon");
  return "";
}

function readPartyDirection(record: TableRecord): number | null {
  const f = record.fields.find((x) => x.name === "direction");
  if (!f) return null;
  if (typeof f.value === "number" && Number.isFinite(f.value)) return f.value;
  if (f.value && typeof f.value === "object" && !Array.isArray(f.value)) {
    const v = (f.value as Record<string, unknown>).value;
    if (typeof v === "number" && Number.isFinite(v)) return v;
  }
  const m = (f.text ?? "").match(/-?\d+(?:\.\d+)?/);
  if (m && m[0]) {
    const n = Number.parseFloat(m[0]);
    if (Number.isFinite(n)) return n;
  }
  return null;
}

function fmtGrade(n: number): string {
  const r = Math.round(n * 1000) / 1000;
  return Number.isInteger(r) ? String(r) : String(r);
}

function fmtMilli(milli: number): string {
  const sign = milli < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(milli));
  const whole = Math.trunc(abs / 1000);
  const frac = String(abs % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${sign}${whole}.${frac}` : `${sign}${whole}`;
}

function sanitizeIdent(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/ğ/g, "g")
    .replace(/ü/g, "u")
    .replace(/ş/g, "s")
    .replace(/ı/g, "i")
    .replace(/ö/g, "o")
    .replace(/ç/g, "c")
    .replace(/[^a-z0-9_]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .replace(/^[0-9]+/, "");
}

/** Mirrors the backend generated-file rule: reuse a same-named file anywhere
 *  in the project; else `features/` if that folder exists; else project root. */
function resolveGeneratedUwRel(
  entries: Array<{ rel: string; kind: "file" | "dir" }>,
  fileName: string,
): string {
  const clean = (rel: string) => rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  const existing = entries
    .filter((e) => e.kind === "file" && clean(e.rel).split("/").pop() === fileName)
    .map((e) => clean(e.rel))
    .sort((a, b) => a.split("/").length - b.split("/").length || (a < b ? -1 : a > b ? 1 : 0));
  if (existing.length > 0) return existing[0]!;
  const hasFeatures = entries.some((e) => e.kind === "dir" && clean(e.rel) === "features");
  return hasFeatures ? `features/${fileName}` : fileName;
}

function notifyPathRefresh(rel: string): void {
  const clean = rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  const idx = clean.lastIndexOf("/");
  const dir = idx > 0 ? clean.slice(0, idx) : "";
  notifyExplorerRefresh(dir ? { expandDir: dir } : {});
}

function buildOptionsFromAtlas(
  entries: AtlasTableEntry[],
  refPrefix: string,
  includeInherit: boolean,
  fallback: SearchSelectOption[],
): SearchSelectOption[] {
  if (entries.length === 0) return fallback;
  const out: SearchSelectOption[] = [];
  if (includeInherit) {
    out.push({ value: "", label: "Miras alınan (değiştirme)", group: "Varsayılan" });
  }
  for (const e of entries) {
    const val = refPrefix ? `${refPrefix}.${e.id}` : e.id;
    out.push({
      value: val,
      label: e.label,
      sublabel: e.id,
      group: e.source === "project" ? "Proje Kayıtları" : e.source === "brf" ? "Proje BRF" : "Native Atlas",
    });
  }
  return out;
}

export interface PartyInspectorCardProps {
  workspace: string;
  record: TableRecord;
  coords: [number, number] | null;
  onUpdateCoordsDraft: (x: number, y: number) => void;
  onSaved: () => Promise<void>;
  onDelete?: () => Promise<void>;
  onOpenCode: () => void;
  onOpenFile?: (relPath: string, line?: number) => void;
  onLog: (msg: string) => void;
  /** Effective direction in degrees (draft-aware) shown in the numeric field. */
  effectiveDirection?: number;
  /** Effective icon id (draft-aware, updated by +/- cycling). */
  effectiveIcon?: string;
  onUpdateDirectionDraft?: (deg: number) => void;
  onRotateStep?: (delta: number) => void;
  /** Safe backend field save (backup + canonical validation + TOCTOU + atomic). */
  onSaveFields?: (fields: TableSaveFieldInput[]) => Promise<void>;
}

export default function PartyInspectorCard({
  workspace,
  record,
  coords,
  onUpdateCoordsDraft,
  onSaved,
  onDelete,
  onOpenCode,
  onOpenFile,
  onLog,
  effectiveDirection,
  effectiveIcon,
  onUpdateDirectionDraft,
  onRotateStep,
  onSaveFields,
}: PartyInspectorCardProps) {
  const isReadOnly = record.mode === "decompile";
  const initialName = unquoteKitText(readPartyField(record, "name")) || record.id;
  const initialFaction = extractRefValue(readPartyField(record, "faction"), "fac_", "faction");
  const initialIcon = readPartyIcon(record);
  const initialMenu = extractRefValue(readPartyField(record, "menu"), "mnu_", "menu");
  const initialDirection = readPartyDirection(record);

  const [section, setSection] = useState<InspectorSection>("general");

  // Party field state
  const [nameVal, setNameVal] = useState(initialName);
  const [factionVal, setFactionVal] = useState(initialFaction);
  const [iconVal, setIconVal] = useState(initialIcon);
  const [menuVal, setMenuVal] = useState(initialMenu);
  const [xStr, setXStr] = useState(coords ? coords[0].toFixed(2) : "");
  const [yStr, setYStr] = useState(coords ? coords[1].toFixed(2) : "");
  const [dirStr, setDirStr] = useState(String(Math.round((effectiveDirection ?? initialDirection ?? 0) * 1000) / 1000));
  const dirInputRef = useRef<HTMLInputElement | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedToast, setSavedToast] = useState<string | null>(null);

  // Live Atlas + Project dropdown catalogs
  const [atlasFactions, setAtlasFactions] = useState<AtlasTableEntry[]>([]);
  const [atlasIcons, setAtlasIcons] = useState<AtlasTableEntry[]>([]);
  const [atlasMenus, setAtlasMenus] = useState<AtlasTableEntry[]>([]);
  const [atlasScenes, setAtlasScenes] = useState<AtlasTableEntry[]>([]);
  const [atlasMeshes, setAtlasMeshes] = useState<AtlasTableEntry[]>([]);
  const [atlasMissions, setAtlasMissions] = useState<AtlasTableEntry[]>([]);
  const [brfMeshes, setBrfMeshes] = useState<AtlasTableEntry[]>([]);
  const [catalogTick, setCatalogTick] = useState(0);
  const [sceneFilePath, setSceneFilePath] = useState("features/map_scenes.uw");

  // Custom Map Icon builder state
  const [showIconBuilder, setShowIconBuilder] = useState(false);
  const [newIconId, setNewIconId] = useState(`${sanitizeIdent(record.id) || "custom"}_icon`);
  const [newIconMesh, setNewIconMesh] = useState("map_town_a");
  const [newIconScale, setNewIconScale] = useState("0.35");
  const [newIconLike, setNewIconLike] = useState("town");

  // Custom Scene builder state
  const [newSceneId, setNewSceneId] = useState(`${sanitizeIdent(record.id) || "loc"}_street`);
  const [newSceneLike, setNewSceneLike] = useState("town_1_center");
  const [newSceneFlags, setNewSceneFlags] = useState<string[]>(["sf_generate"]);
  const [newSceneMesh, setNewSceneMesh] = useState("");
  const [newSceneTerrain, setNewSceneTerrain] = useState("");
  const [lastCreatedScene, setLastCreatedScene] = useState<string | null>(null);

  // Custom Menu builder state
  const [showMenuBuilder, setShowMenuBuilder] = useState(false);
  const [newMenuId, setNewMenuId] = useState(`${sanitizeIdent(record.id) || "loc"}_menu`);
  const [newMenuText, setNewMenuText] = useState(`${initialName} kapılarına ulaştın.`);
  const [newMenuMesh, setNewMenuMesh] = useState("mesh.pic_camp");
  const [newMenuColor, setNewMenuColor] = useState("#000000");
  const [newMenuScalePic, setNewMenuScalePic] = useState(true);
  const [newMenuHotkeys, setNewMenuHotkeys] = useState(true);
  const [newMenuBindParty, setNewMenuBindParty] = useState(true);
  const [newMenuOptions, setNewMenuOptions] = useState<MenuOptionSpec[]>([
    {
      id: "enter_streets",
      label: "Sokaklarda dolaş",
      action: "scene",
      targetScene: "town_1_center",
      missionTemplate: "town_center",
    },
    {
      id: "leave",
      label: "Ayrıl",
      action: "return",
    },
  ]);

  const [builderBusy, setBuilderBusy] = useState(false);

  const recordIdentity = `${record.file}::${record.line}::${record.id}::${record.mode}`;
  useEffect(() => {
    const clean = sanitizeIdent(record.id) || "loc";
    const freshName = unquoteKitText(readPartyField(record, "name")) || record.id;
    setNameVal(freshName);
    setFactionVal(extractRefValue(readPartyField(record, "faction"), "fac_", "faction"));
    setIconVal(readPartyIcon(record));
    setMenuVal(extractRefValue(readPartyField(record, "menu"), "mnu_", "menu"));
    setDirStr(String(Math.round((readPartyDirection(record) ?? 0) * 1000) / 1000));
    setNewIconId(`${clean}_icon`);
    setNewSceneId(`${clean}_street`);
    setNewMenuId(`${clean}_menu`);
    setNewMenuText(`${freshName} kapılarına ulaştın.`);
    setError(null);
    setSavedToast(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recordIdentity]);

  useEffect(() => {
    if (coords) {
      setXStr(coords[0].toFixed(2));
      setYStr(coords[1].toFixed(2));
    }
  }, [coords?.[0], coords?.[1]]);

  useEffect(() => {
    if (effectiveIcon === undefined) return;
    setIconVal(effectiveIcon);
  }, [effectiveIcon]);

  useEffect(() => {
    if (effectiveDirection === undefined) return;
    if (document.activeElement === dirInputRef.current) return;
    const rounded = Math.round(effectiveDirection * 1000) / 1000;
    setDirStr((prev) => {
      const prevNum = Number.parseFloat(prev);
      return Number.isFinite(prevNum) && Math.abs(prevNum - rounded) < 0.0005 ? prev : String(rounded);
    });
  }, [effectiveDirection]);

  useEffect(() => {
    if (!inTauri || !workspace) return;
    let alive = true;
    api
      .listFiles(workspace)
      .then((res) => {
        if (alive) setSceneFilePath(resolveGeneratedUwRel(res.entries, "map_scenes.uw"));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [workspace, catalogTick]);

  // Load live Atlas + Project catalogs once per workspace (or after scaffolding a new asset).
  useEffect(() => {
    if (!inTauri || !workspace) return;
    let alive = true;
    Promise.all([
      api.atlasTableEntries("factions", workspace).catch(() => []),
      api.atlasTableEntries("map_icons", workspace).catch(() => []),
      api.atlasTableEntries("menus", workspace).catch(() => []),
      api.atlasTableEntries("scenes", workspace).catch(() => []),
      api.atlasTableEntries("meshes", workspace).catch(() => []),
      api.atlasTableEntries("mission_templates", workspace).catch(() => []),
      api.atlasTableEntries("brf_meshes", workspace).catch(() => []),
    ]).then(([facs, icons, menus, scenes, meshes, missions, brf]) => {
      if (!alive) return;
      setAtlasFactions(facs);
      setAtlasIcons(icons);
      setAtlasMenus(menus);
      setAtlasScenes(scenes);
      setAtlasMeshes(meshes);
      setAtlasMissions(missions);
      setBrfMeshes(brf);
    });
    return () => {
      alive = false;
    };
  }, [workspace, catalogTick]);

  const factionOptions = useMemo(
    () => buildOptionsFromAtlas(atlasFactions, "faction", true, FACTION_FALLBACK),
    [atlasFactions],
  );
  const iconOptions = useMemo(
    () => buildOptionsFromAtlas(atlasIcons, "map_icon", true, ICON_FALLBACK),
    [atlasIcons],
  );
  const menuOptions = useMemo(() => {
    const base = buildOptionsFromAtlas(atlasMenus, "menu", true, MENU_FALLBACK);
    if (!base.some((o) => o.value === "none")) {
      base.splice(1, 0, { value: "none", label: "Menü Yok", sublabel: "none", group: "Varsayılan" });
    }
    return base;
  }, [atlasMenus]);
  const sceneOptions = useMemo(
    () => buildOptionsFromAtlas(atlasScenes, "", false, [{ value: "town_1_center", label: "town_1_center", group: "Native" }]),
    [atlasScenes],
  );
  const missionOptions = useMemo(
    () => buildOptionsFromAtlas(atlasMissions, "", false, MISSION_TEMPLATE_PRESETS),
    [atlasMissions],
  );
  const bgMeshOptions = useMemo(() => {
    const picMeshes = atlasMeshes.filter(
      (m) =>
        m.source === "project" ||
        m.id.startsWith("pic_") ||
        m.id.startsWith("load_") ||
        m.id.startsWith("bg_"),
    );
    const list = picMeshes.length > 0 ? picMeshes : atlasMeshes;
    const opts = buildOptionsFromAtlas(list, "mesh", false, [
      { value: "mesh.pic_camp", label: "Kamp (pic_camp)", sublabel: "pic_camp", group: "Native" },
      { value: "mesh.pic_arms_swadian", label: "Svadya Arması", sublabel: "pic_arms_swadian", group: "Native" },
      { value: "mesh.load_window", label: "Pencere (load_window)", sublabel: "load_window", group: "Native" },
    ]);
    return [{ value: "none", label: "Arka Plan Resmi Yok", sublabel: "none", group: "Varsayılan" }, ...opts];
  }, [atlasMeshes]);
  const brfMeshOptions = useMemo(
    () =>
      buildOptionsFromAtlas(brfMeshes, "", false, [
        { value: "map_town_a", label: "map_town_a", group: "Native" },
        { value: "map_castle_a", label: "map_castle_a", group: "Native" },
        { value: "map_village_a", label: "map_village_a", group: "Native" },
        { value: "camp_tent", label: "camp_tent", group: "Native" },
      ]),
    [brfMeshes],
  );

  const projectScenes = useMemo(
    () => atlasScenes.filter((s) => s.source === "project"),
    [atlasScenes],
  );

  const showSuccess = (msg: string) => {
    setSavedToast(msg);
    window.setTimeout(() => setSavedToast(null), 2400);
  };

  const parsedDir = Number.parseFloat(dirStr);
  const baseDir = initialDirection ?? 0;
  const dirChanged =
    Number.isFinite(parsedDir) &&
    !(initialDirection === null && parsedDir === 0) &&
    Math.abs(parsedDir - baseDir) > 0.0005;
  const hasChanges =
    nameVal.trim() !== initialName.trim() ||
    factionVal !== initialFaction ||
    iconVal !== initialIcon ||
    menuVal !== initialMenu ||
    dirChanged ||
    (coords !== null &&
      (Math.abs(Number.parseFloat(xStr) - coords[0]) > 0.005 ||
        Math.abs(Number.parseFloat(yStr) - coords[1]) > 0.005));

  const savePartyFields = async (overrideFields?: TableSaveFieldInput[]) => {
    if (record.mode === "decompile" || saving) return false;
    const writeMode = record.mode;
    const fields: TableSaveFieldInput[] = overrideFields ?? [];
    if (!overrideFields) {
      if (nameVal.trim() && nameVal.trim() !== initialName.trim()) {
        fields.push({ name: "name", text: quoteKitText(nameVal.trim()) });
      }
      if (factionVal && factionVal !== initialFaction) {
        fields.push({ name: "faction", text: factionVal });
      }
      if (iconVal && iconVal !== initialIcon) {
        fields.push({ name: "icon", text: iconVal });
      }
      if (menuVal && menuVal !== initialMenu) {
        fields.push({ name: "menu", text: menuVal });
      }
      if (dirChanged) {
        fields.push({ name: "direction", text: fmtGrade(normalizeDegrees(parsedDir)) });
      }
      const nx = Number.parseFloat(xStr);
      const ny = Number.parseFloat(yStr);
      if (
        Number.isFinite(nx) &&
        Number.isFinite(ny) &&
        (!coords || Math.abs(nx - coords[0]) > 0.005 || Math.abs(ny - coords[1]) > 0.005)
      ) {
        fields.push({
          name: "initial_coordinates",
          text: `(${fmtMilli(Math.round(nx * 1000))}, ${fmtMilli(Math.round(ny * 1000))})`,
        });
      }
    }
    if (fields.length === 0) return true;

    setSaving(true);
    setError(null);
    try {
      if (onSaveFields) {
        await onSaveFields(fields);
      } else {
        await api.tableSaveRecordFields(
          workspace,
          record.file,
          writeMode,
          record.kind,
          record.id,
          fields,
        );
      }
      if (!overrideFields) {
        const nx = Number.parseFloat(xStr);
        const ny = Number.parseFloat(yStr);
        if (Number.isFinite(nx) && Number.isFinite(ny)) onUpdateCoordsDraft(nx, ny);
        if (dirChanged) onUpdateDirectionDraft?.(normalizeDegrees(parsedDir));
      }
      notifyPathRefresh(record.file);
      onLog(`✔ Mekân güncellendi: party.${record.id} (${fields.map((f) => f.name).join(", ")})`);
      showSuccess("Kaydedildi");
      await onSaved();
      return true;
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Kayıt hatası (${record.id}): ${msg}`);
      return false;
    } finally {
      setSaving(false);
    }
  };

  const handleCreateCustomIcon = async () => {
    if (builderBusy || record.mode === "decompile") return;
    const id = sanitizeIdent(newIconId);
    if (!id) {
      setError("Geçerli bir ikon kimliği girin (örn. labirent_ikon).");
      return;
    }
    const scale = Number.parseFloat(newIconScale);
    if (!Number.isFinite(scale) || scale <= 0.01 || scale > 20) {
      setError("Ölçek 0.01 ile 20.0 arasında bir sayı olmalıdır.");
      return;
    }
    setBuilderBusy(true);
    setError(null);
    try {
      const res = await api.mapScaffoldLocationAsset(workspace, {
        kind: "map_icon",
        id,
        like_id: newIconLike || "town",
        mesh_name: newIconMesh.trim() || "map_town_a",
        scale,
        party_id: record.id,
      });
      const iconRef = `map_icon.${res.id}`;
      setIconVal(iconRef);
      setCatalogTick((t) => t + 1);
      notifyPathRefresh(res.path);
      setShowIconBuilder(false);
      onLog(`✔ Özel harita ikonu oluşturuldu ve bağlandı (on game.start): ${iconRef} → ${res.path}:${res.line}`);
      showSuccess(`${iconRef} oluşturuldu ve bağlandı`);
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Harita ikonu oluşturulamadı: ${msg}`);
    } finally {
      setBuilderBusy(false);
    }
  };

  const handleCreateCustomScene = async () => {
    if (builderBusy || record.mode === "decompile") return;
    const id = sanitizeIdent(newSceneId);
    if (!id) {
      setError("Geçerli bir sahne kimliği girin (örn. zendar_sokak).");
      return;
    }
    setBuilderBusy(true);
    setError(null);
    try {
      const res = await api.mapScaffoldLocationAsset(workspace, {
        kind: "scene",
        id,
        like_id: newSceneLike || "town_1_center",
        scene_flags: newSceneFlags,
        mesh_name: newSceneMesh.trim() || null,
        terrain_code: newSceneTerrain.trim() || null,
      });
      setLastCreatedScene(res.id);
      setSceneFilePath(res.path);
      setCatalogTick((t) => t + 1);
      notifyPathRefresh(res.path);
      onLog(`✔ Özel sahne oluşturuldu: scene.${res.id} → ${res.path}:${res.line}`);
      showSuccess(`scene.${res.id} oluşturuldu`);
      // Auto-wire first scene option in Menu Builder so modder can link it in 1 click!
      setNewMenuOptions((prev) =>
        prev.map((o, idx) => (idx === 0 && o.action === "scene" ? { ...o, targetScene: res.id } : o)),
      );
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Sahne oluşturulamadı: ${msg}`);
    } finally {
      setBuilderBusy(false);
    }
  };

  const handleCreateCustomMenu = async () => {
    if (builderBusy || record.mode === "decompile") return;
    const id = sanitizeIdent(newMenuId);
    if (!id) {
      setError("Geçerli bir menü kimliği girin (örn. zendar_menu).");
      return;
    }
    if (!newMenuText.trim()) {
      setError("Menü karşılama metni boş olamaz.");
      return;
    }
    const flags: string[] = [];
    if (newMenuHotkeys) flags.push("mnf.enable_hot_keys");
    if (newMenuScalePic) flags.push("mnf.scale_picture");

    setBuilderBusy(true);
    setError(null);
    try {
      const res = await api.mapScaffoldLocationAsset(workspace, {
        kind: "menu",
        id,
        text: newMenuText.trim(),
        mesh_name: newMenuMesh && newMenuMesh !== "none" ? newMenuMesh : null,
        text_color: newMenuColor || null,
        menu_flags: flags,
        party_id: newMenuBindParty ? record.id : null,
        options: newMenuOptions,
      });
      setCatalogTick((t) => t + 1);
      notifyPathRefresh(res.path);
      setShowMenuBuilder(false);
      onLog(`✔ Özel giriş menüsü oluşturuldu: menu ${res.id} → ${res.path}:${res.line}`);
      showSuccess(`menu ${res.id} oluşturuldu`);
      onOpenFile?.(res.path, res.line);
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Özel menü oluşturulamadı: ${msg}`);
    } finally {
      setBuilderBusy(false);
    }
  };

  const TABS: Array<{ id: InspectorSection; label: string; Icon: typeof MapPin }> = [
    { id: "general", label: "Genel", Icon: MapPin },
    { id: "icon", label: "İkon", Icon: Compass },
    { id: "menu", label: "Menü", Icon: ScrollText },
    { id: "scene", label: "Sahne", Icon: DoorOpen },
  ];

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      {/* Clean Header */}
      <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
          <span
            className="uw-heading"
            style={{ fontSize: "var(--fs-lg)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
            title={initialName}
          >
            {initialName}
          </span>
          <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
            <span className="uw-badge" style={{ fontSize: "var(--fs-xs)" }}>
              {record.mode === "override" ? "Ezme" : record.mode === "decompile" ? "Decompile" : "Proje"}
            </span>
            <button
              type="button"
              className="uw-btn uw-btn-sm uw-btn-ghost"
              style={{ padding: "0 5px" }}
              onClick={onOpenCode}
              title={`${record.file}:${record.line} dosyasını aç`}
            >
              <Code2 size={12} />
            </button>
            {!isReadOnly && onDelete && (
              <button
                type="button"
                className="uw-btn uw-btn-sm uw-btn-ghost"
                style={{ padding: "0 5px", color: "var(--error)" }}
                onClick={() => void onDelete()}
                title={`party.${record.id} kaydını sil`}
              >
                <Trash2 size={12} />
              </button>
            )}
          </div>
        </div>
        <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          party.{record.id}
          {record.like ? ` · like ${record.like}` : ""}
        </div>
      </div>

      {/* 4-Section Segmented Strip */}
      {!isReadOnly && (
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "repeat(4, 1fr)",
            background: "var(--input-bg)",
            border: "1px solid var(--border)",
            borderRadius: "var(--radius-control)",
            padding: 2,
            gap: 2,
          }}
        >
          {TABS.map(({ id, label, Icon }) => {
            const active = section === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => {
                  setSection(id);
                  setError(null);
                }}
                style={{
                  height: 24,
                  padding: "0 4px",
                  minWidth: 0,
                  border: "none",
                  borderRadius: 2,
                  background: active ? "var(--surface-elevated)" : "transparent",
                  color: active ? "var(--text-strong)" : "var(--muted)",
                  fontSize: "var(--fs-xs)",
                  fontWeight: active ? 600 : 500,
                  whiteSpace: "nowrap",
                  display: "inline-flex",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 3,
                  cursor: "pointer",
                  boxShadow: active ? "0 1px 2px rgba(0,0,0,0.22)" : "none",
                }}
              >
                <Icon size={11} />
                <span>{label}</span>
              </button>
            );
          })}
        </div>
      )}

      {error && (
        <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)", padding: "6px 8px" }}>
          {error}
        </div>
      )}
      {savedToast && (
        <div
          className="uw-banner"
          style={{
            fontSize: "var(--fs-sm)",
            padding: "5px 8px",
            borderLeftColor: "var(--success)",
            color: "var(--success)",
          }}
        >
          <Check size={12} /> {savedToast}
        </div>
      )}

      {isReadOnly ? (
        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
            Decompile kaydı (salt-okunur).
            {coords ? ` Konum: (${coords[0].toFixed(1)}, ${coords[1].toFixed(1)})` : ""}
          </div>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onOpenCode}>
            <Code2 size={12} /> Koda Git ({record.file}:{record.line})
          </button>
        </div>
      ) : section === "general" ? (
        /* ── TAB 1: GENEL ── */
        <div style={{ display: "flex", flexDirection: "column", gap: 9 }}>
          <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            Görünen Ad
            <input
              value={nameVal}
              onChange={(e) => setNameVal(e.target.value)}
              className="uw-input"
              style={{ height: 27, fontSize: "var(--fs-md)" }}
              placeholder="Görünen ad"
            />
          </label>

          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Krallık / Grup</span>
            <SearchSelect
              value={factionVal}
              options={factionOptions}
              onChange={setFactionVal}
              placeholder="Krallık seçin…"
              searchPlaceholder="Krallık veya grup ara…"
            />
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: 6 }}>
            <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
              Konum X
              <input
                value={xStr}
                onChange={(e) => {
                  setXStr(e.target.value);
                  const nx = Number.parseFloat(e.target.value);
                  const ny = Number.parseFloat(yStr);
                  if (Number.isFinite(nx) && Number.isFinite(ny)) onUpdateCoordsDraft(nx, ny);
                }}
                className="uw-input mono"
                style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
              />
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
              Konum Y
              <input
                value={yStr}
                onChange={(e) => {
                  setYStr(e.target.value);
                  const nx = Number.parseFloat(xStr);
                  const ny = Number.parseFloat(e.target.value);
                  if (Number.isFinite(nx) && Number.isFinite(ny)) onUpdateCoordsDraft(nx, ny);
                }}
                className="uw-input mono"
                style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
              />
            </label>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Yön (derece, 0–360° · 0° = kuzey, saat yönü)
            </span>
            <div style={{ display: "flex", gap: 5, alignItems: "center" }}>
              <input
                ref={dirInputRef}
                type="number"
                min={0}
                max={360}
                step={1}
                value={dirStr}
                onChange={(e) => {
                  const v = e.target.value;
                  setDirStr(v);
                  const n = Number.parseFloat(v);
                  if (Number.isFinite(n)) onUpdateDirectionDraft?.(normalizeDegrees(n));
                }}
                onBlur={() => {
                  const n = Number.parseFloat(dirStr);
                  const norm = Number.isFinite(n) ? normalizeDegrees(n) : 0;
                  setDirStr(String(norm));
                  onUpdateDirectionDraft?.(norm);
                }}
                className="uw-input mono"
                style={{ width: 74, height: 27, fontSize: "var(--fs-sm)" }}
                title="Parti yönü (derece). [ ve ] tuşları 15° (Shift ile 1°) döndürür."
              />
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ height: 27, padding: "0 6px" }}
                title="15° sola döndür ([)"
                onClick={() => {
                  if (onRotateStep) {
                    onRotateStep(-15);
                  } else {
                    const n = normalizeDegrees((Number.parseFloat(dirStr) || 0) - 15);
                    setDirStr(String(n));
                    onUpdateDirectionDraft?.(n);
                  }
                }}
              >
                <RotateCcw size={12} /> 15°
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ height: 27, padding: "0 6px" }}
                title="15° sağa döndür (])"
                onClick={() => {
                  if (onRotateStep) {
                    onRotateStep(15);
                  } else {
                    const n = normalizeDegrees((Number.parseFloat(dirStr) || 0) + 15);
                    setDirStr(String(n));
                    onUpdateDirectionDraft?.(n);
                  }
                }}
              >
                <RotateCw size={12} /> 15°
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ height: 27, padding: "0 6px" }}
                title="Yönü 0° yap (değişiklik Kaydet ile yazılır)"
                onClick={() => {
                  setDirStr("0");
                  onUpdateDirectionDraft?.(0);
                }}
              >
                Sıfırla
              </button>
            </div>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              {initialDirection === null
                ? "Dosyada yön alanı yok (kit varsayılanı). Değiştirirseniz `direction` alanı eklenir."
                : "Değer .uw dosyasına derece olarak yazılır; kit radyana çevirir."}
            </span>
          </div>

          <div style={{ display: "flex", gap: 6, marginTop: 2 }}>
            <button
              type="button"
              className={hasChanges ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
              style={{ flex: 1, justifyContent: "center", height: 27 }}
              disabled={saving || !hasChanges}
              onClick={() => void savePartyFields()}
            >
              <Save size={12} />
              {saving ? "Kaydediliyor…" : "Değişiklikleri Kaydet"}
            </button>
          </div>
        </div>
      ) : section === "icon" ? (
        /* ── TAB 2: HARİTA İKONU + ÖZEL İKON OLUŞTURUCU ── */
        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          {(() => {
            const preview = iconInfo(iconVal || initialIcon, record.like || record.kind);
            return (
              <div
                className="uw-card"
                style={{ display: "flex", alignItems: "center", gap: 9, padding: "8px 9px" }}
              >
                <span
                  aria-hidden
                  style={{
                    width: 22,
                    height: 22,
                    flexShrink: 0,
                    background: preview.color,
                    border: "1.5px solid rgba(0,0,0,0.45)",
                    borderRadius:
                      preview.glyph === "square"
                        ? 3
                        : preview.glyph === "triangle" || preview.glyph === "diamond"
                          ? 4
                          : preview.glyph === "dot"
                            ? "50%"
                            : 5,
                    transform:
                      preview.glyph === "diamond" || preview.glyph === "square" ? "rotate(45deg)" : undefined,
                    clipPath:
                      preview.glyph === "triangle"
                        ? "polygon(50% 0%, 100% 100%, 0% 100%)"
                        : preview.glyph === "tent"
                          ? "polygon(50% 0%, 100% 100%, 0% 100%)"
                          : preview.glyph === "star"
                            ? "polygon(50% 0%, 61% 35%, 98% 35%, 68% 57%, 79% 91%, 50% 70%, 21% 91%, 32% 57%, 2% 35%, 39% 35%)"
                            : undefined,
                  }}
                />
                <div style={{ display: "flex", flexDirection: "column", gap: 1, minWidth: 0 }}>
                  <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>
                    {preview.label}
                  </span>
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    {preview.id ? `map_icon.${preview.id}` : "devralınan ikon"} · aile: {preview.familyLabel}
                  </span>
                </div>
              </div>
            );
          })()}
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Haritada Görünen 3B İkon</span>
            <SearchSelect
              value={iconVal}
              options={iconOptions}
              onChange={setIconVal}
              placeholder="İkon seçin…"
              searchPlaceholder="Şehir, kale, kamp, özel ikon ara…"
              footerAction={{
                label: "Yeni Özel Harita İkonu Oluştur…",
                onClick: () => setShowIconBuilder(true),
              }}
            />
          </div>

          {iconVal !== initialIcon && (
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-sm"
              style={{ justifyContent: "center", height: 27 }}
              disabled={saving}
              onClick={() => void savePartyFields([{ name: "icon", text: iconVal }])}
            >
              <Save size={12} /> İkonu Kaydet
            </button>
          )}

          {!showIconBuilder ? (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ justifyContent: "center", height: 27 }}
              onClick={() => setShowIconBuilder(true)}
            >
              <Plus size={12} /> Yeni Özel İkon Tanımla (BRF Mesh)
            </button>
          ) : (
            <div
              className="uw-card"
              style={{ display: "flex", flexDirection: "column", gap: 8, padding: 10 }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>
                  Yeni Harita İkonu (new map_icon)
                </span>
                <button
                  type="button"
                  className="uw-btn uw-btn-ghost uw-btn-sm"
                  onClick={() => setShowIconBuilder(false)}
                >
                  Kapat
                </button>
              </div>

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                İkon Kimliği
                <input
                  value={newIconId}
                  onChange={(e) => setNewIconId(e.target.value)}
                  className="uw-input mono"
                  style={{ height: 26, fontSize: "var(--fs-sm)" }}
                  placeholder="ozel_ikon"
                />
              </label>

              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>3B Model (BRF Mesh Adı)</span>
                <SearchSelect
                  value={newIconMesh}
                  options={brfMeshOptions}
                  onChange={setNewIconMesh}
                  allowCustom
                  placeholder="Mesh seç veya yaz…"
                  searchPlaceholder="Proje BRF veya Native mesh ara…"
                />
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Ölçek (scale)
                  <input
                    type="number"
                    step="0.05"
                    min="0.05"
                    max="10"
                    value={newIconScale}
                    onChange={(e) => setNewIconScale(e.target.value)}
                    className="uw-input mono"
                    style={{ height: 26, fontSize: "var(--fs-sm)" }}
                  />
                </label>
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Miras (like)</span>
                  <SearchSelect
                    value={newIconLike}
                    options={iconOptions
                      .filter((o) => o.value.startsWith("map_icon."))
                      .map((o) => ({ ...o, value: o.value.slice("map_icon.".length) }))}
                    onChange={setNewIconLike}
                    searchPlaceholder="Temel ikon ara…"
                    height={26}
                  />
                </div>
              </div>

              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                style={{ justifyContent: "center", height: 27 }}
                disabled={builderBusy}
                onClick={() => void handleCreateCustomIcon()}
              >
                <Sparkles size={12} />
                {builderBusy ? "Oluşturuluyor…" : "İkonu Oluştur ve Bağla"}
              </button>
            </div>
          )}
        </div>
      ) : section === "menu" ? (
        /* ── TAB 3: GİRİŞ MENÜSÜ + ÖZEL MENÜ OLUŞTURUCU ── */
        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Yerleşim Giriş Menüsü</span>
            <SearchSelect
              value={menuVal}
              options={menuOptions}
              onChange={setMenuVal}
              placeholder="Menü seçin…"
              searchPlaceholder="Native veya özel proje menüsü ara…"
              footerAction={{
                label: "Yeni Özel Menü Tasarla…",
                onClick: () => setShowMenuBuilder(true),
              }}
            />
          </div>

          {menuVal !== initialMenu && (
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-sm"
              style={{ justifyContent: "center", height: 27 }}
              disabled={saving}
              onClick={() => void savePartyFields([{ name: "menu", text: menuVal }])}
            >
              <Save size={12} /> Menüyü Kaydet
            </button>
          )}

          {!showMenuBuilder ? (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ justifyContent: "center", height: 27 }}
              onClick={() => setShowMenuBuilder(true)}
            >
              <Plus size={12} /> Yeni Özel Menü Oluştur
            </button>
          ) : (
            <div
              className="uw-card"
              style={{ display: "flex", flexDirection: "column", gap: 8, padding: 10 }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>
                  Yeni Menü (menu)
                </span>
                <button
                  type="button"
                  className="uw-btn uw-btn-ghost uw-btn-sm"
                  onClick={() => setShowMenuBuilder(false)}
                >
                  Kapat
                </button>
              </div>

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Menü Kimliği
                <input
                  value={newMenuId}
                  onChange={(e) => setNewMenuId(e.target.value)}
                  className="uw-input mono"
                  style={{ height: 26, fontSize: "var(--fs-sm)" }}
                />
              </label>

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Karşılama Metni
                <textarea
                  value={newMenuText}
                  onChange={(e) => setNewMenuText(e.target.value)}
                  rows={2}
                  className="uw-input"
                  style={{ height: "auto", padding: "5px 7px", fontSize: "var(--fs-sm)", resize: "vertical" }}
                />
              </label>

              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Arka Plan Resmi (on enter · set_background_mesh)</span>
                <SearchSelect
                  value={newMenuMesh}
                  options={bgMeshOptions}
                  onChange={setNewMenuMesh}
                  icon={<ImageIcon size={12} />}
                  searchPlaceholder="Arka plan resmi ara (pic_*)…"
                />
              </div>

              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Metin Rengi
                  <input
                    type="color"
                    value={newMenuColor}
                    onChange={(e) => setNewMenuColor(e.target.value)}
                    style={{ width: 22, height: 22, padding: 0, border: "1px solid var(--border-strong)", background: "transparent", cursor: "pointer" }}
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", cursor: "pointer" }}>
                  <input
                    type="checkbox"
                    checked={newMenuScalePic}
                    onChange={(e) => setNewMenuScalePic(e.target.checked)}
                  />
                  Resmi sığdır
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", cursor: "pointer" }}>
                  <input
                    type="checkbox"
                    checked={newMenuHotkeys}
                    onChange={(e) => setNewMenuHotkeys(e.target.checked)}
                  />
                  Kısayol
                </label>
              </div>

              {/* Options List */}
              <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                  <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)" }}>
                    Seçenekler ({newMenuOptions.length})
                  </span>
                  <button
                    type="button"
                    className="uw-btn uw-btn-ghost uw-btn-sm"
                    onClick={() =>
                      setNewMenuOptions((prev) => [
                        ...prev,
                        {
                          id: `secenek_${prev.length + 1}`,
                          label: "Yeni seçenek",
                          action: "return",
                        },
                      ])
                    }
                  >
                    <Plus size={11} /> Ekle
                  </button>
                </div>

                {newMenuOptions.map((opt, idx) => (
                  <div
                    key={idx}
                    style={{
                      padding: 6,
                      borderRadius: 3,
                      border: "1px solid var(--border)",
                      background: "var(--bg)",
                      display: "flex",
                      flexDirection: "column",
                      gap: 5,
                    }}
                  >
                    <div style={{ display: "flex", gap: 4, alignItems: "center" }}>
                      <input
                        value={opt.label}
                        onChange={(e) => {
                          const v = e.target.value;
                          setNewMenuOptions((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, label: v } : x)),
                          );
                        }}
                        className="uw-input"
                        style={{ height: 24, fontSize: "var(--fs-sm)", flex: 1, minWidth: 0 }}
                        placeholder="Seçenek metni"
                      />
                      <button
                        type="button"
                        title="Seçeneği sil"
                        className="uw-btn uw-btn-ghost uw-btn-sm"
                        style={{ padding: "0 4px", color: "var(--muted)" }}
                        onClick={() =>
                          setNewMenuOptions((prev) => prev.filter((_, i) => i !== idx))
                        }
                      >
                        <Trash2 size={11} />
                      </button>
                    </div>
                    <SearchSelect
                      value={opt.action}
                      searchable={false}
                      height={24}
                      options={[
                        { value: "scene", label: "Sahneye Gir (Sokak / İç Mekân)" },
                        { value: "menu", label: "Başka Menüye Geç" },
                        { value: "return", label: "Haritaya Dön / Ayrıl" },
                        { value: "custom", label: "Özel UW Kodu" },
                      ]}
                      onChange={(val) =>
                        setNewMenuOptions((prev) =>
                          prev.map((x, i) =>
                            i === idx
                              ? {
                                  ...x,
                                  action: val as MenuOptionSpec["action"],
                                  targetScene: x.targetScene || lastCreatedScene || "town_1_center",
                                  missionTemplate: x.missionTemplate || "town_center",
                                }
                              : x,
                          ),
                        )
                      }
                    />
                    {opt.action === "scene" && (
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4 }}>
                        <SearchSelect
                          value={opt.targetScene || "town_1_center"}
                          options={sceneOptions}
                          height={24}
                          placeholder="Sahne…"
                          searchPlaceholder="Sahne ara…"
                          onChange={(val) =>
                            setNewMenuOptions((prev) =>
                              prev.map((x, i) => (i === idx ? { ...x, targetScene: val } : x)),
                            )
                          }
                        />
                        <SearchSelect
                          value={opt.missionTemplate || "town_center"}
                          options={missionOptions}
                          height={24}
                          placeholder="Görev şablonu…"
                          searchPlaceholder="mission_template ara…"
                          onChange={(val) =>
                            setNewMenuOptions((prev) =>
                              prev.map((x, i) => (i === idx ? { ...x, missionTemplate: val } : x)),
                            )
                          }
                        />
                      </div>
                    )}
                    {opt.action === "menu" && (
                      <SearchSelect
                        value={opt.targetMenu || "menu.town"}
                        options={menuOptions.filter((m) => m.value && m.value !== "none")}
                        height={24}
                        placeholder="Hedef menü…"
                        searchPlaceholder="Menü ara…"
                        onChange={(val) =>
                          setNewMenuOptions((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, targetMenu: val } : x)),
                          )
                        }
                      />
                    )}
                    {opt.action === "custom" && (
                      <textarea
                        value={opt.customCode ?? ""}
                        onChange={(e) => {
                          const v = e.target.value;
                          setNewMenuOptions((prev) =>
                            prev.map((x, i) => (i === idx ? { ...x, customCode: v } : x)),
                          );
                        }}
                        rows={2}
                        className="uw-input mono"
                        style={{ height: "auto", padding: "4px 6px", fontSize: "var(--fs-sm)", resize: "vertical" }}
                        placeholder="// Özel UW ifadeleri…"
                      />
                    )}
                  </div>
                ))}
              </div>

              <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)", color: "var(--text)", cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={newMenuBindParty}
                  onChange={(e) => setNewMenuBindParty(e.target.checked)}
                />
                Haritada <strong>{record.id}</strong> tıklanınca bu menüyü aç
              </label>

              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                style={{ justifyContent: "center", height: 27 }}
                disabled={builderBusy}
                onClick={() => void handleCreateCustomMenu()}
              >
                <Sparkles size={12} />
                {builderBusy ? "Üretiliyor…" : "Özel Menüyü Oluştur"}
              </button>
            </div>
          )}
        </div>
      ) : (
        /* ── TAB 4: İÇ MEKÂN / SOKAK / LABİRENT SAHNE OLUŞTURUCU ── */
        <div style={{ display: "flex", flexDirection: "column", gap: 9 }}>
          {projectScenes.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <span style={{ fontSize: "var(--fs-xs)", fontWeight: 600, color: "var(--muted)", textTransform: "uppercase" }}>
                Proje Sahneleri ({projectScenes.length})
              </span>
              <div
                style={{
                  border: "1px solid var(--border)",
                  borderRadius: 3,
                  background: "var(--bg)",
                  maxHeight: 90,
                  overflowY: "auto",
                }}
              >
                {projectScenes.map((s) => (
                  <div
                    key={s.id}
                    className="uw-ps-layer-row"
                    onClick={() => {
                      const [file, ln] = (s.detail ?? "").split(":");
                      if (file) onOpenFile?.(file, ln ? Number(ln) : 1);
                    }}
                  >
                    <Layers size={11} color="var(--muted)" />
                    <span className="mono" style={{ fontSize: "var(--fs-sm)", flex: 1 }}>
                      scene.{s.id}
                    </span>
                    <Code2 size={11} color="var(--faint)" />
                  </div>
                ))}
              </div>
            </div>
          )}

          <div
            className="uw-card"
            style={{ display: "flex", flexDirection: "column", gap: 8, padding: 10 }}
          >
            <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>
              Yeni Sahne (new scene)
            </span>

            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Sahne Kimliği
              <input
                value={newSceneId}
                onChange={(e) => setNewSceneId(e.target.value)}
                className="uw-input mono"
                style={{ height: 26, fontSize: "var(--fs-sm)" }}
                placeholder="ozel_sahne"
              />
            </label>

            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Miras Alınacak Sahne (like)</span>
              <SearchSelect
                value={newSceneLike}
                options={sceneOptions}
                onChange={setNewSceneLike}
                searchPlaceholder="Atlas veya proje sahnesi ara…"
              />
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Sahne Bayrakları (scene_flags)</span>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                {SCENE_FLAG_OPTIONS.map((f) => {
                  const active = newSceneFlags.includes(f.id);
                  return (
                    <button
                      key={f.id}
                      type="button"
                      className={active ? "uw-pill active" : "uw-pill"}
                      style={{ height: 22, fontSize: "var(--fs-xs)", border: "1px solid var(--border)" }}
                      onClick={() =>
                        setNewSceneFlags((prev) =>
                          prev.includes(f.id) ? prev.filter((x) => x !== f.id) : [...prev, f.id],
                        )
                      }
                    >
                      {f.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Arazi Kodu — terrain_code (isteğe bağlı)
              <input
                value={newSceneTerrain}
                onChange={(e) => setNewSceneTerrain(e.target.value)}
                className="uw-input mono"
                style={{ height: 26, fontSize: "var(--fs-sm)" }}
                placeholder="0x… (boş = şablondan miras)"
              />
            </label>

            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Özel İç Mekân Mesh'i (isteğe bağlı)</span>
              <SearchSelect
                value={newSceneMesh}
                options={[{ value: "", label: "Şablondan miras al" }, ...brfMeshOptions]}
                onChange={setNewSceneMesh}
                allowCustom
                searchPlaceholder="Proje BRF mesh seç veya yaz…"
              />
            </div>

            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-sm"
              style={{ justifyContent: "center", height: 27 }}
              disabled={builderBusy}
              onClick={() => void handleCreateCustomScene()}
            >
              <Sparkles size={12} />
              {builderBusy ? "Oluşturuluyor…" : `Sahneyi Oluştur (${sceneFilePath})`}
            </button>

            {lastCreatedScene && (
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ justifyContent: "center" }}
                onClick={() => {
                  setShowMenuBuilder(true);
                  setSection("menu");
                }}
              >
                <ScrollText size={12} /> “{lastCreatedScene}” sahnesini menüye bağla →
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
