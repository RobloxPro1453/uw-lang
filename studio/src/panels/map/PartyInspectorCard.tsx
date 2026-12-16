// Comprehensive 4-Tab Location & Structure Inspector for UW Studio Map Editor:
// 1. Genel: identity (`name`), live Atlas/project `faction`, world `(X, Y)` coordinates.
// 2. İkon: live Atlas/project `map_icon` SearchSelect + custom `new map_icon.*` creator (BRF meshes + scale).
// 3. Menü: live Atlas/project `menu` SearchSelect + visual Custom Menu Builder (presets like Zendar / Labyrinth,
//    background `mesh.pic_*` picker, `text_color`, options, and automatic `on game.event_party_encounter` hook).
// 4. İç Mekân: custom `new scene.*` creator for streets, taverns, halls, ruins, and labyrinths.
// Everything generates 100% pure, Atlas-validated UW code (zero compiler gameplay keywords).

import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Code2,
  Compass,
  DoorOpen,
  Image as ImageIcon,
  Layers,
  MapPin,
  Plus,
  Save,
  ScrollText,
  Sparkles,
  Trash2,
} from "lucide-react";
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

const SCENE_PRESETS: Array<{
  id: string;
  label: string;
  like: string;
  flags: string[];
  mission: string;
}> = [
  { id: "street", label: "Şehir Sokağı", like: "town_1_center", flags: ["sf_generate"], mission: "town_center" },
  { id: "village", label: "Köy Meydanı", like: "village_1", flags: ["sf_generate"], mission: "village_center" },
  { id: "castle", label: "Kale Avlusu", like: "castle_1_exterior", flags: ["sf_generate"], mission: "visit_town_castle" },
  { id: "tavern", label: "Han / Salon", like: "town_1_tavern", flags: ["sf_indoors", "sf_no_horses"], mission: "town_center" },
  { id: "labyrinth", label: "Labirent / Zindan", like: "salt_mine", flags: ["sf_indoors", "sf_no_horses"], mission: "lead_charge" },
];

const TERRAIN_PRESETS: SearchSelectOption[] = [
  { value: "", label: "Şablondan miras al (önerilen)" },
  {
    value: "0x00000001300389800003a4ea000058340000637a0000399b",
    label: "Düz Ova / Kasaba Çevresi",
    sublabel: "plain",
  },
  {
    value: "0x000000012000050000054954000046280000584e000073a7",
    label: "Sık Ormanlık Alan",
    sublabel: "forest",
  },
  {
    value: "0x000000024000050000046118000032d10000782c00002976",
    label: "Karlı Kuzey Yaylası",
    sublabel: "snow",
  },
  {
    value: "0x0000000350000500000525490000192b00005f0e00004361",
    label: "Çöl / Kanyon",
    sublabel: "desert",
  },
];

const SCENE_FLAG_OPTIONS: Array<{ id: string; label: string }> = [
  { id: "sf_indoors", label: "Kapalı Mekân" },
  { id: "sf_generate", label: "Arazi Üret" },
  { id: "sf_no_horses", label: "At Yasak" },
  { id: "sf_force_skybox", label: "Gökyüzü" },
  { id: "sf_muddy_water", label: "Çamurlu Su" },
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
  onOpenCode: () => void;
  onOpenFile?: (relPath: string, line?: number) => void;
  onLog: (msg: string) => void;
}

export default function PartyInspectorCard({
  workspace,
  record,
  coords,
  onUpdateCoordsDraft,
  onSaved,
  onOpenCode,
  onOpenFile,
  onLog,
}: PartyInspectorCardProps) {
  const isReadOnly = record.mode === "decompile";
  const initialName = unquoteKitText(readPartyField(record, "name")) || record.id;
  const initialFaction = extractRefValue(readPartyField(record, "faction"), "fac_", "faction");
  const initialIcon = readPartyIcon(record);
  const initialMenu = extractRefValue(readPartyField(record, "menu"), "mnu_", "menu");

  const [section, setSection] = useState<InspectorSection>("general");

  // Party field state
  const [nameVal, setNameVal] = useState(initialName);
  const [factionVal, setFactionVal] = useState(initialFaction);
  const [iconVal, setIconVal] = useState(initialIcon);
  const [menuVal, setMenuVal] = useState(initialMenu);
  const [xStr, setXStr] = useState(coords ? coords[0].toFixed(2) : "");
  const [yStr, setYStr] = useState(coords ? coords[1].toFixed(2) : "");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedToast, setSavedToast] = useState<string | null>(null);

  // Live Atlas + Project dropdown catalogs
  const [atlasFactions, setAtlasFactions] = useState<AtlasTableEntry[]>([]);
  const [atlasIcons, setAtlasIcons] = useState<AtlasTableEntry[]>([]);
  const [atlasMenus, setAtlasMenus] = useState<AtlasTableEntry[]>([]);
  const [atlasScenes, setAtlasScenes] = useState<AtlasTableEntry[]>([]);
  const [atlasMeshes, setAtlasMeshes] = useState<AtlasTableEntry[]>([]);
  const [brfMeshes, setBrfMeshes] = useState<AtlasTableEntry[]>([]);
  const [catalogTick, setCatalogTick] = useState(0);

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
      api.atlasTableEntries("brf_meshes", workspace).catch(() => []),
    ]).then(([facs, icons, menus, scenes, meshes, brf]) => {
      if (!alive) return;
      setAtlasFactions(facs);
      setAtlasIcons(icons);
      setAtlasMenus(menus);
      setAtlasScenes(scenes);
      setAtlasMeshes(meshes);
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

  const hasChanges =
    nameVal.trim() !== initialName.trim() ||
    factionVal !== initialFaction ||
    iconVal !== initialIcon ||
    menuVal !== initialMenu ||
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
      await api.tableSaveRecordFields(
        workspace,
        record.file,
        writeMode,
        record.kind,
        record.id,
        fields,
      );
      if (!overrideFields) {
        const nx = Number.parseFloat(xStr);
        const ny = Number.parseFloat(yStr);
        if (Number.isFinite(nx) && Number.isFinite(ny)) onUpdateCoordsDraft(nx, ny);
      }
      notifyExplorerRefresh({ expandDir: "features" });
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
      });
      const iconRef = `map_icon.${res.id}`;
      setIconVal(iconRef);
      setCatalogTick((t) => t + 1);
      notifyExplorerRefresh({ expandDir: "features" });
      await savePartyFields([{ name: "icon", text: iconRef }]);
      setShowIconBuilder(false);
      onLog(`✔ Özel harita ikonu oluşturuldu ve bağlandı: ${iconRef} → ${res.path}:${res.line}`);
      showSuccess(`${iconRef} oluşturuldu`);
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
      setCatalogTick((t) => t + 1);
      notifyExplorerRefresh({ expandDir: "features" });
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

  const applyMenuTemplate = (preset: "zendar" | "labyrinth" | "guild" | "empty") => {
    const sceneTarget = lastCreatedScene || `${sanitizeIdent(record.id) || "loc"}_street`;
    const hasSceneTarget =
      lastCreatedScene !== null || atlasScenes.some((s) => s.id === sceneTarget);
    const safeScene = hasSceneTarget ? sceneTarget : "town_1_center";
    if (preset === "zendar") {
      setNewMenuText(`${nameVal || initialName} özgür kentinin hareketli meydanına ulaştın.`);
      setNewMenuMesh("mesh.pic_camp");
      setNewMenuOptions([
        { id: "walk_streets", label: "Sokaklarda dolaş", action: "scene", targetScene: safeScene, missionTemplate: "town_center" },
        { id: "visit_tavern", label: "Hana gir", action: "scene", targetScene: "town_1_tavern", missionTemplate: "town_center" },
        { id: "leave", label: "Şehirden ayrıl", action: "return" },
      ]);
    } else if (preset === "labyrinth") {
      setNewMenuText(`${nameVal || initialName} girişindeki kadim taş kemerlerin önünde duruyorsun.`);
      setNewMenuMesh("mesh.pic_camp");
      setNewMenuOptions([
        { id: "enter_labyrinth", label: "Labirente gir ve keşfet", action: "scene", targetScene: hasSceneTarget ? safeScene : "salt_mine", missionTemplate: "lead_charge" },
        { id: "leave", label: "Geri çekil", action: "return" },
      ]);
    } else if (preset === "guild") {
      setNewMenuText(`${nameVal || initialName} karargâhına giriş yaptın.`);
      setNewMenuMesh("mesh.pic_arms_swadian");
      setNewMenuOptions([
        { id: "enter_hall", label: "Ana salona gir", action: "scene", targetScene: hasSceneTarget ? safeScene : "castle_1_interior", missionTemplate: "visit_town_castle" },
        { id: "leave", label: "Ayrıl", action: "return" },
      ]);
    } else {
      setNewMenuText(`${nameVal || initialName} noktasına ulaştın.`);
      setNewMenuOptions([{ id: "leave", label: "Ayrıl", action: "return" }]);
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
      notifyExplorerRefresh({ expandDir: "features" });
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
    { id: "scene", label: "İç Mekân", Icon: DoorOpen },
  ];

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      {/* Clean Header */}
      <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
          <span
            className="uw-heading"
            style={{ fontSize: 13.5, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
            title={initialName}
          >
            {initialName}
          </span>
          <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
            <span className="uw-badge" style={{ fontSize: 10 }}>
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
          </div>
        </div>
        <div className="mono" style={{ fontSize: 10.5, color: "var(--muted)" }}>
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
                  border: "none",
                  borderRadius: 2,
                  background: active ? "var(--surface-elevated)" : "transparent",
                  color: active ? "var(--text-strong)" : "var(--muted)",
                  fontSize: 11,
                  fontWeight: active ? 600 : 500,
                  display: "inline-flex",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 4,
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
        <div className="uw-banner uw-banner-error" style={{ fontSize: 11, padding: "6px 8px" }}>
          {error}
        </div>
      )}
      {savedToast && (
        <div
          className="uw-banner"
          style={{
            fontSize: 11,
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
          <div style={{ fontSize: 11.5, color: "var(--muted)", lineHeight: 1.5 }}>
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
          <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 11, color: "var(--muted)" }}>
            Görünen Ad
            <input
              value={nameVal}
              onChange={(e) => setNameVal(e.target.value)}
              className="uw-input"
              style={{ height: 27, fontSize: 12 }}
              placeholder="Ör. Zendar, Kuzey Labirenti…"
            />
          </label>

          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: 11, color: "var(--muted)" }}>Krallık / Grup</span>
            <SearchSelect
              value={factionVal}
              options={factionOptions}
              onChange={setFactionVal}
              placeholder="Krallık seçin…"
              searchPlaceholder="Krallık veya grup ara…"
            />
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
            <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 11, color: "var(--muted)" }}>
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
                style={{ height: 27, fontSize: 11.5 }}
              />
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 11, color: "var(--muted)" }}>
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
                style={{ height: 27, fontSize: 11.5 }}
              />
            </label>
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
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span style={{ fontSize: 11, color: "var(--muted)" }}>Haritada Görünen 3B İkon</span>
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
                <span style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-strong)" }}>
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

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                İkon Kimliği
                <input
                  value={newIconId}
                  onChange={(e) => setNewIconId(e.target.value)}
                  className="uw-input mono"
                  style={{ height: 26, fontSize: 11.5 }}
                  placeholder="orn: labirent_kapisi"
                />
              </label>

              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <span style={{ fontSize: 11, color: "var(--muted)" }}>3B Model (BRF Mesh Adı)</span>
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
                <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                  Ölçek (scale)
                  <input
                    type="number"
                    step="0.05"
                    min="0.05"
                    max="10"
                    value={newIconScale}
                    onChange={(e) => setNewIconScale(e.target.value)}
                    className="uw-input mono"
                    style={{ height: 26, fontSize: 11.5 }}
                  />
                </label>
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  <span style={{ fontSize: 11, color: "var(--muted)" }}>Miras Şablon</span>
                  <SearchSelect
                    value={newIconLike}
                    options={[
                      { value: "town", label: "town" },
                      { value: "castle_a", label: "castle_a" },
                      { value: "village_a", label: "village_a" },
                      { value: "camp", label: "camp" },
                    ]}
                    onChange={setNewIconLike}
                    searchable={false}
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
            <span style={{ fontSize: 11, color: "var(--muted)" }}>Yerleşim Giriş Menüsü</span>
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
              <Plus size={12} /> Özel Giriş Menüsü Oluştur (Zendar / Labirent…)
            </button>
          ) : (
            <div
              className="uw-card"
              style={{ display: "flex", flexDirection: "column", gap: 8, padding: 10 }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-strong)" }}>
                  Özel Menü Oluşturucu
                </span>
                <button
                  type="button"
                  className="uw-btn uw-btn-ghost uw-btn-sm"
                  onClick={() => setShowMenuBuilder(false)}
                >
                  Kapat
                </button>
              </div>

              {/* 1-Click Menu Templates */}
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4 }}>
                {(
                  [
                    { id: "zendar", label: "Zendar / Şehir" },
                    { id: "labyrinth", label: "Labirent / Harabe" },
                    { id: "guild", label: "Lonca / Salon" },
                    { id: "empty", label: "Boş Menü" },
                  ] as const
                ).map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className="uw-btn uw-btn-sm"
                    style={{ justifyContent: "center", fontSize: 10.5 }}
                    onClick={() => applyMenuTemplate(t.id)}
                  >
                    {t.label}
                  </button>
                ))}
              </div>

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                Menü Kimliği
                <input
                  value={newMenuId}
                  onChange={(e) => setNewMenuId(e.target.value)}
                  className="uw-input mono"
                  style={{ height: 26, fontSize: 11.5 }}
                />
              </label>

              <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
                Karşılama Metni
                <textarea
                  value={newMenuText}
                  onChange={(e) => setNewMenuText(e.target.value)}
                  rows={2}
                  className="uw-input"
                  style={{ height: "auto", padding: "5px 7px", fontSize: 11.5, resize: "vertical" }}
                />
              </label>

              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <span style={{ fontSize: 11, color: "var(--muted)" }}>Arka Plan Resmi (mesh_name)</span>
                <SearchSelect
                  value={newMenuMesh}
                  options={bgMeshOptions}
                  onChange={setNewMenuMesh}
                  icon={<ImageIcon size={12} />}
                  searchPlaceholder="Arka plan resmi ara (pic_*)…"
                />
              </div>

              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 11, color: "var(--muted)" }}>
                  Metin Rengi
                  <input
                    type="color"
                    value={newMenuColor}
                    onChange={(e) => setNewMenuColor(e.target.value)}
                    style={{ width: 22, height: 22, padding: 0, border: "1px solid var(--border-strong)", background: "transparent", cursor: "pointer" }}
                  />
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: 11, color: "var(--muted)", cursor: "pointer" }}>
                  <input
                    type="checkbox"
                    checked={newMenuScalePic}
                    onChange={(e) => setNewMenuScalePic(e.target.checked)}
                  />
                  Resmi sığdır
                </label>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: 11, color: "var(--muted)", cursor: "pointer" }}>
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
                  <span style={{ fontSize: 11, fontWeight: 600, color: "var(--muted)" }}>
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
                        style={{ height: 24, fontSize: 11.5, flex: 1, minWidth: 0 }}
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
                          options={MISSION_TEMPLATE_PRESETS}
                          height={24}
                          searchable={false}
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
                  </div>
                ))}
              </div>

              <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 11, color: "var(--text)", cursor: "pointer" }}>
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
              <span style={{ fontSize: 10.5, fontWeight: 600, color: "var(--muted)", textTransform: "uppercase" }}>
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
                    <span className="mono" style={{ fontSize: 11, flex: 1 }}>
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
            <span style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-strong)" }}>
              Yeni Sokak / İç Mekân Sahnesi
            </span>

            {/* Quick Scene Presets */}
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
              {SCENE_PRESETS.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={newSceneLike === p.like ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
                  style={{ fontSize: 10.5, height: 22 }}
                  onClick={() => {
                    setNewSceneLike(p.like);
                    setNewSceneFlags(p.flags);
                    setNewSceneId(`${sanitizeIdent(record.id) || "loc"}_${p.id}`);
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>

            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
              Sahne Kimliği
              <input
                value={newSceneId}
                onChange={(e) => setNewSceneId(e.target.value)}
                className="uw-input mono"
                style={{ height: 26, fontSize: 11.5 }}
                placeholder="orn: zendar_sokak, kadim_labirent"
              />
            </label>

            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <span style={{ fontSize: 11, color: "var(--muted)" }}>Temel Alınacak Sahne (like)</span>
              <SearchSelect
                value={newSceneLike}
                options={sceneOptions}
                onChange={setNewSceneLike}
                searchPlaceholder="Native sahne ara (town_1_center, tavern…)…"
              />
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <span style={{ fontSize: 11, color: "var(--muted)" }}>Sahne Özellikleri</span>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                {SCENE_FLAG_OPTIONS.map((f) => {
                  const active = newSceneFlags.includes(f.id);
                  return (
                    <button
                      key={f.id}
                      type="button"
                      className={active ? "uw-pill active" : "uw-pill"}
                      style={{ height: 22, fontSize: 10.5, border: "1px solid var(--border)" }}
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

            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <span style={{ fontSize: 11, color: "var(--muted)" }}>Arazi Tohumu (isteğe bağlı)</span>
              <SearchSelect
                value={newSceneTerrain}
                options={TERRAIN_PRESETS}
                onChange={setNewSceneTerrain}
                allowCustom
                searchPlaceholder="Hazır biyom seç veya 0x… kodu yaz"
              />
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <span style={{ fontSize: 11, color: "var(--muted)" }}>Özel İç Mekân Mesh'i (isteğe bağlı)</span>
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
              {builderBusy ? "Oluşturuluyor…" : "Sahneyi Oluştur (features/map_scenes.uw)"}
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
