// Visual Settlement Property Editor for Map Editor Inspector:
// Lets modders visually edit `name`, `faction`, `icon`, `menu`, and `initial_coordinates`
// of any project `new party.*` / `override party.*` record without memorizing Warband IDs,
// saving directly back into `.uw` via Atlas-validated `tableSaveRecordFields`.

import { useEffect, useState } from "react";
import { ChevronDown, ChevronRight, Code2, HelpCircle, Save } from "lucide-react";
import { api, type TableRecord, type TableSaveFieldInput } from "../../api";
import { quoteKitText, unquoteKitText } from "../../lib/kitText";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";

const FACTION_PRESETS: Array<{ value: string; label: string }> = [
  { value: "", label: "— Miras alınan (değiştirme) —" },
  { value: "faction.kingdom_1", label: "Svadya Krallığı (kingdom_1)" },
  { value: "faction.kingdom_2", label: "Vaegir Krallığı (kingdom_2)" },
  { value: "faction.kingdom_3", label: "Kergit Hanlığı (kingdom_3)" },
  { value: "faction.kingdom_4", label: "Nord Krallığı (kingdom_4)" },
  { value: "faction.kingdom_5", label: "Rodok Krallığı (kingdom_5)" },
  { value: "faction.kingdom_6", label: "Sarranid Sultanlığı (kingdom_6)" },
  { value: "faction.commoners", label: "Halk / Köylüler (commoners)" },
  { value: "faction.outlaws", label: "Haydutlar (outlaws)" },
  { value: "faction.merchants", label: "Tüccarlar (merchants)" },
  { value: "faction.neutral", label: "Tarafsız (neutral)" },
  { value: "faction.player_faction", label: "Oyuncu Krallığı (player_faction)" },
];

const ICON_PRESETS: Array<{ value: string; label: string }> = [
  { value: "", label: "— Miras alınan (değiştirme) —" },
  { value: "map_icon.town", label: "Şehir — Klasik (town)" },
  { value: "map_icon.town_steppe", label: "Şehir — Bozkır (town_steppe)" },
  { value: "map_icon.town_snow", label: "Şehir — Kar (town_snow)" },
  { value: "map_icon.town_desert", label: "Şehir — Çöl (town_desert)" },
  { value: "map_icon.castle_a", label: "Kale A — Taş (castle_a)" },
  { value: "map_icon.castle_b", label: "Kale B (castle_b)" },
  { value: "map_icon.castle_c", label: "Kale C (castle_c)" },
  { value: "map_icon.castle_d", label: "Kale D (castle_d)" },
  { value: "map_icon.castle_snow_a", label: "Kale — Kar (castle_snow_a)" },
  { value: "map_icon.village_a", label: "Köy A — Klasik (village_a)" },
  { value: "map_icon.village_b", label: "Köy B (village_b)" },
  { value: "map_icon.village_c", label: "Köy C (village_c)" },
  { value: "map_icon.village_snow_a", label: "Köy — Kar (village_snow_a)" },
  { value: "map_icon.village_burnt_a", label: "Köy — Yanmış (village_burnt_a)" },
  { value: "map_icon.camp", label: "Kamp (camp)" },
];

const MENU_PRESETS: Array<{ value: string; label: string }> = [
  { value: "", label: "— Miras alınan (değiştirme) —" },
  { value: "menu.town", label: "Şehir Menüsü (menu.town)" },
  { value: "menu.castle", label: "Kale Menüsü (menu.castle)" },
  { value: "menu.village", label: "Köy Menüsü (menu.village)" },
  { value: "menu.camp", label: "Kamp Menüsü (menu.camp)" },
  { value: "none", label: "Menü Yok (none)" },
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

export interface PartyInspectorCardProps {
  workspace: string;
  record: TableRecord;
  coords: [number, number] | null;
  onUpdateCoordsDraft: (x: number, y: number) => void;
  onSaved: () => Promise<void>;
  onOpenCode: () => void;
  onLog: (msg: string) => void;
}

export default function PartyInspectorCard({
  workspace,
  record,
  coords,
  onUpdateCoordsDraft,
  onSaved,
  onOpenCode,
  onLog,
}: PartyInspectorCardProps) {
  const isReadOnly = record.mode === "decompile";
  const initialName = unquoteKitText(readPartyField(record, "name")) || record.id;
  const initialFaction = extractRefValue(readPartyField(record, "faction"), "fac_", "faction");
  const initialIcon = readPartyIcon(record);
  const initialMenu = extractRefValue(readPartyField(record, "menu"), "mnu_", "menu");

  const [nameVal, setNameVal] = useState(initialName);
  const [factionVal, setFactionVal] = useState(initialFaction);
  const [iconVal, setIconVal] = useState(initialIcon);
  const [menuVal, setMenuVal] = useState(initialMenu);
  const [xStr, setXStr] = useState(coords ? coords[0].toFixed(2) : "");
  const [yStr, setYStr] = useState(coords ? coords[1].toFixed(2) : "");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedToast, setSavedToast] = useState(false);
  const [guideOpen, setGuideOpen] = useState(false);

  const recordIdentity = `${record.file}::${record.line}::${record.id}::${record.mode}`;
  useEffect(() => {
    setNameVal(unquoteKitText(readPartyField(record, "name")) || record.id);
    setFactionVal(extractRefValue(readPartyField(record, "faction"), "fac_", "faction"));
    setIconVal(readPartyIcon(record));
    setMenuVal(extractRefValue(readPartyField(record, "menu"), "mnu_", "menu"));
    setError(null);
    setSavedToast(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recordIdentity]);

  useEffect(() => {
    if (coords) {
      setXStr(coords[0].toFixed(2));
      setYStr(coords[1].toFixed(2));
    }
  }, [coords?.[0], coords?.[1]]);

  const hasChanges =
    nameVal.trim() !== initialName.trim() ||
    factionVal !== initialFaction ||
    iconVal !== initialIcon ||
    menuVal !== initialMenu ||
    (coords !== null &&
      (Math.abs(Number.parseFloat(xStr) - coords[0]) > 0.005 ||
        Math.abs(Number.parseFloat(yStr) - coords[1]) > 0.005));

  const handleSave = async () => {
    if (record.mode === "decompile" || saving) return;
    const writeMode = record.mode;
    const fields: TableSaveFieldInput[] = [];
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
    if (fields.length === 0) return;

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
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        onUpdateCoordsDraft(nx, ny);
      }
      notifyExplorerRefresh({ expandDir: "features" });
      onLog(`✔ Yerleşim güncellendi: party.${record.id} (${fields.map((f) => f.name).join(", ")})`);
      setSavedToast(true);
      window.setTimeout(() => setSavedToast(false), 1800);
      await onSaved();
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Yerleşim kaydedilemedi (${record.id}): ${msg}`);
    } finally {
      setSaving(false);
    }
  };

  const factionOptions =
    factionVal && !FACTION_PRESETS.some((p) => p.value === factionVal)
      ? [...FACTION_PRESETS, { value: factionVal, label: factionVal }]
      : FACTION_PRESETS;
  const iconOptions =
    iconVal && !ICON_PRESETS.some((p) => p.value === iconVal)
      ? [...ICON_PRESETS, { value: iconVal, label: iconVal }]
      : ICON_PRESETS;
  const menuOptions =
    menuVal && !MENU_PRESETS.some((p) => p.value === menuVal)
      ? [...MENU_PRESETS, { value: menuVal, label: menuVal }]
      : MENU_PRESETS;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      <div>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
          <span className="uw-heading" style={{ fontSize: 13.5 }}>{initialName}</span>
          <span className="uw-badge" style={{ fontSize: 10 }}>
            {record.mode === "override" ? "Ezme" : record.mode === "decompile" ? "Decompile" : "Yeni"}
          </span>
        </div>
        <div className="mono" style={{ fontSize: 11, color: "var(--muted)", marginTop: 2 }}>
          party.{record.id} · {record.file}:{record.line}
        </div>
      </div>

      {isReadOnly ? (
        <div style={{ fontSize: 11.5, color: "var(--muted)", lineHeight: 1.5 }}>
          Bu kayıt decompile çıktısından okundu (salt-okunur).
          {coords ? ` Konum: (${coords[0].toFixed(1)}, ${coords[1].toFixed(1)})` : ""}
        </div>
      ) : (
        <>
          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
            Görünen Ad (name)
            <input
              value={nameVal}
              onChange={(e) => setNameVal(e.target.value)}
              className="uw-input"
              style={{ height: 26, fontSize: 12 }}
              placeholder="Ör. Kuzey Hisarı"
            />
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
            Krallık / Grup (faction)
            <select
              value={factionVal}
              onChange={(e) => setFactionVal(e.target.value)}
              className="uw-input"
              style={{ height: 26, fontSize: 11.5 }}
            >
              {factionOptions.map((opt) => (
                <option key={opt.value || "_inherit"} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
            Harita İkonu (icon)
            <select
              value={iconVal}
              onChange={(e) => setIconVal(e.target.value)}
              className="uw-input"
              style={{ height: 26, fontSize: 11.5 }}
            >
              {iconOptions.map((opt) => (
                <option key={opt.value || "_inherit"} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
            Giriş Menüsü (menu)
            <select
              value={menuVal}
              onChange={(e) => setMenuVal(e.target.value)}
              className="uw-input"
              style={{ height: 26, fontSize: 11.5 }}
            >
              {menuOptions.map((opt) => (
                <option key={opt.value || "_inherit"} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </label>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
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
                style={{ height: 26, fontSize: 11.5 }}
              />
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: 11, color: "var(--muted)" }}>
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
                style={{ height: 26, fontSize: 11.5 }}
              />
            </label>
          </div>
          <div style={{ fontSize: 10.5, color: "var(--faint)", marginTop: -4 }}>
            İpucu: Haritada bu noktayı doğrudan fareyle sürükleyip taşıyabilirsiniz.
          </div>

          {error && (
            <div className="uw-banner uw-banner-error" style={{ fontSize: 11, padding: "6px 8px" }}>
              {error}
            </div>
          )}

          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className={hasChanges ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
              style={{ flex: 1, justifyContent: "center" }}
              disabled={saving || !hasChanges}
              onClick={() => void handleSave()}
            >
              <Save size={12} />
              {saving ? "Kaydediliyor…" : savedToast ? "Kaydedildi ✓" : "Özellikleri Kaydet"}
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              onClick={onOpenCode}
              title={`${record.file}:${record.line} dosyasında aç`}
            >
              <Code2 size={12} /> Koda Git
            </button>
          </div>
        </>
      )}

      {isReadOnly && (
        <button type="button" className="uw-btn uw-btn-sm" onClick={onOpenCode}>
          <Code2 size={12} /> Koda Git ({record.file}:{record.line})
        </button>
      )}

      {/* Collapsible quick guide so modders know every available UW party field & workflow */}
      <div
        style={{
          borderTop: "1px solid var(--border)",
          paddingTop: 8,
          marginTop: 2,
        }}
      >
        <button
          type="button"
          onClick={() => setGuideOpen((v) => !v)}
          style={{
            display: "flex",
            alignItems: "center",
            gap: 5,
            width: "100%",
            background: "transparent",
            border: "none",
            padding: 0,
            color: "var(--muted)",
            fontSize: 11,
            fontWeight: 600,
            cursor: "pointer",
            textAlign: "left",
          }}
        >
          {guideOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
          <HelpCircle size={12} />
          Bu yerleşim kodda nasıl genişletilir?
        </button>
        {guideOpen && (
          <div
            style={{
              marginTop: 6,
              padding: "7px 8px",
              borderRadius: "var(--radius-control)",
              background: "var(--bg)",
              border: "1px solid var(--border)",
              fontSize: 11,
              color: "var(--muted)",
              lineHeight: 1.5,
              display: "flex",
              flexDirection: "column",
              gap: 6,
            }}
          >
            <div>
              <code className="mono">{record.file}</code> otomatik olarak derlemeye dâhil edilir.
              Şehir/kale/köyün diğer tüm alanları (garnizon, sahne, tüccar) seçtiğiniz şablondan (
              <code className="mono">like town_1</code> vb.) miras alınır.
            </div>
            <div>
              Kodda üstüne ekleyebileceğiniz başlıca alanlar:{" "}
              <code className="mono">faction</code>, <code className="mono">icon</code>,{" "}
              <code className="mono">menu</code>, <code className="mono">flags</code>,{" "}
              <code className="mono">ai_behavior</code>, <code className="mono">courage</code>,{" "}
              <code className="mono">troops</code>.
            </div>
            <div>
              Kod editöründe blok içinde <kbd>Ctrl+Space</kbd> ile tüm alanları görebilir,
              fareyi alanların üzerine getirince açıklamalarını okuyabilirsiniz.
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
