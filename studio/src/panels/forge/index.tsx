// Forge (Demirhane) — kayıt/tablo gezgini (salt-okur v1).
// Üç bölgeli düzen: solda tablo listesi (insani ad + sade açıklama + adet),
// ortada kayıt listesi (id + insan özeti, arama ile), sağda büyük detay
// alanı (tam yükseklik, ham JSON değil okunaklı alanlar; ham veri en altta
// katlanır bir "Ham veriyi göster" bölümünde). Veriler decompile çıktısından
// (listRecords) ya da UW projesinden (.uw kaynakları) beslenir.

import React, { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Anvil, Copy, Eye, Loader2, Search, X } from "lucide-react";
import { api, inTauri, type RecordRow, type TableField, type TableRecord } from "../../api";
import { escapeUwLiteral } from "../../lib/kitText";
import { useStudio } from "../../store";

const ROW_CAP = 250;

/* ------------------------------------------------------------------ */
/* Tablo sözlüğü: kit tablo adı -> insani ad + tek satır sade açıklama */

interface TableInfo {
  title: string;
  desc: string;
}

const TABLE_INFO: Record<string, TableInfo> = {
  troops: { title: "Askerler", desc: "Oyundaki tüm birimler — askerler, lordlar, köylüler" },
  items: { title: "Eşyalar", desc: "Silahlar, zırhlar, yiyecekler ve görev eşyaları" },
  skills: { title: "Yetenekler", desc: "Karakter becerileri — demircilik, atletizm gibi" },
  factions: { title: "Krallıklar ve Gruplar", desc: "Swadia, Nords gibi krallıklar ve diğer gruplar" },
  menus: { title: "Menüler", desc: "Kasabada, kampta tıkladığınız seçenek listeleri" },
  dialogs: { title: "Diyaloglar", desc: "Kişilerle konuşmalardaki soru ve cevaplar" },
  scripts: { title: "Betikler", desc: "Oyunun arka planda çalıştırdığı hazır işlemler" },
  triggers: { title: "Tetikleyiciler", desc: "Bir olay olunca kendiliğinden çalışan kurallar" },
  mission_templates: { title: "Görev Şablonları", desc: "Savaş sahnelerinin kurulumu — meydan savaşı, kuşatma gibi" },
  presentations: { title: "Sunumlar", desc: "Ekranda açılan özel pencereler ve düğmeler" },
  quests: { title: "Görevler", desc: "Oyun görevlerinin tanımları" },
  quest: { title: "Görevler", desc: "Oyun görevlerinin tanımları" },
  heroes: { title: "Kahramanlar", desc: "İsmi olan özel kişiler — lordlar gibi" },
  characters: { title: "Karakterler", desc: "Oyundaki tüm kişiler — lordlar, tüccarlar, köylüler" },
  towns: { title: "Şehirler ve Köyler", desc: "Haritadaki yerleşim yerleri" },
  parties: { title: "Gezgin Gruplar", desc: "Haritada dolaşan asker grupları" },
  party_templates: { title: "Grup Şablonları", desc: "Yeni grupların hangi askerlerle başlayacağı" },
  map_icons: { title: "Harita Simgeleri", desc: "Haritada görünen işaretler" },
  info_pages: { title: "Bilgi Sayfaları", desc: "Oyundaki yardım ve bilgi pencereleri" },
  quick_strings: { title: "Hazır Metinler", desc: "Oyunun sık kullandığı kısa metin parçaları" },
  strings: { title: "Metinler", desc: "Çevrilebilir oyun metinleri" },
  variables: { title: "Değişkenler", desc: "Oyunun geçici olarak aklında tuttuğu değerler" },
  tableaus: { title: "Tableau Düzenleri", desc: "Ekrana çizilen özel görsel düzenler" },
  music: { title: "Müzikler", desc: "Oyunda çalan müzik parçaları" },
  sounds: { title: "Sesler", desc: "Oyundaki ses efektleri" },
  scenes: { title: "Sahneler", desc: "Harita bölgeleri ve iç mekânlar" },
  items_mod: { title: "Eşyalar", desc: "Silahlar, zırhlar, yiyecekler ve görev eşyaları" },
};

const TABLE_ORDER = [
  "menus", "scripts", "dialogs", "triggers", "mission_templates", "presentations",
  "quests", "quest", "items", "troops", "heroes", "characters", "factions",
  "towns", "parties", "party_templates", "map_icons", "info_pages",
  "quick_strings", "strings", "variables", "tableaus", "music", "sounds", "scenes",
];

function sortTableNames(names: string[]): string[] {
  const rank = (name: string) => {
    const i = TABLE_ORDER.indexOf(name.toLowerCase());
    return i === -1 ? TABLE_ORDER.length : i;
  };
  return [...names].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

/** camelCase / snake_case anahtarı boşluklu, ilk harfi büyük etikete çevirir. */
function humanizeKey(key: string): string {
  const spaced = key
    .replace(/([a-zçğıöşü0-9])([A-ZÇĞİÖŞÜ])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!spaced) return key;
  return spaced.charAt(0).toLocaleUpperCase("tr-TR") + spaced.slice(1);
}

function tableInfo(rawName: string): TableInfo {
  const known = TABLE_INFO[rawName.toLowerCase()];
  if (known) return known;
  return {
    title: humanizeKey(rawName),
    desc: "Bu tablodaki kayıtlar",
  };
}

/* ------------------------------------------------------------------ */
/* Değer yardımcıları                                                  */

function prettyJson(v: unknown): string {
  try {
    return JSON.stringify(v, null, 2) ?? String(v);
  } catch {
    return String(v);
  }
}

function collapseWs(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

function truncate(s: string, max: number): string {
  const t = collapseWs(s);
  return t.length > max ? `${t.slice(0, max).trimEnd()}…` : t;
}

/** Değerdeki metin yapraklarını sırayla toplar (arama + özet için, kırpılmış). */
function collectStrings(value: unknown, out: string[], limit: number): void {
  if (out.length >= limit) return;
  if (typeof value === "string") {
    if (value.trim()) out.push(value);
    return;
  }
  if (Array.isArray(value)) {
    for (const el of value) {
      collectStrings(el, out, limit);
      if (out.length >= limit) return;
    }
    return;
  }
  if (value !== null && typeof value === "object") {
    for (const el of Object.values(value as Record<string, unknown>)) {
      collectStrings(el, out, limit);
      if (out.length >= limit) return;
    }
  }
}

function collectNumbers(value: unknown, out: number[], limit: number): void {
  if (out.length >= limit) return;
  if (typeof value === "number" && Number.isFinite(value)) {
    out.push(value);
    return;
  }
  if (Array.isArray(value)) {
    for (const el of value) {
      collectNumbers(el, out, limit);
      if (out.length >= limit) return;
    }
  } else if (value !== null && typeof value === "object") {
    for (const el of Object.values(value as Record<string, unknown>)) {
      collectNumbers(el, out, limit);
      if (out.length >= limit) return;
    }
  }
}

const NAME_KEYS = ["name", "text", "label", "title", "caption", "display_name", "displayname", "string", "str"];

/** Bir kayda insan özeti üretir: başlık (isim benzeri ilk metin ya da id) +
 *  ayırıcı detay (diğer kısa metinler / sayılar). Ham token dökümü yapmaz. */
function summarizeRecord(row: RecordRow): { headline: string; detail: string } {
  const v = row.value;
  if (typeof v === "string") {
    return { headline: row.id, detail: truncate(v, 110) };
  }
  if (v === null || v === undefined) {
    return { headline: row.id, detail: "İçeriği boş görünüyor" };
  }

  // Obje ise önce isim benzeri anahtarlara bak; UW satır dizisi (["name", "Kervan Kâtibi", ...]) ise çiftlerden çek.
  let namedString: string | null = null;
  if (v !== null && typeof v === "object" && !Array.isArray(v)) {
    const obj = v as Record<string, unknown>;
    for (const key of Object.keys(obj)) {
      if (NAME_KEYS.includes(key.toLowerCase()) && typeof obj[key] === "string") {
        const s = (obj[key] as string).trim();
        if (s && s !== row.id) {
          namedString = s;
          break;
        }
      }
    }
  } else if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) {
      const item = v[i];
      if (
        item &&
        typeof item === "object" &&
        !Array.isArray(item) &&
        typeof (item as { name?: unknown }).name === "string" &&
        NAME_KEYS.includes(((item as { name: string }).name).toLowerCase()) &&
        typeof (item as { value?: unknown }).value === "string"
      ) {
        const s = ((item as { value: string }).value).trim();
        if (s && s !== row.id) {
          namedString = s;
          break;
        }
      }
      if (
        typeof item === "string" &&
        NAME_KEYS.includes(item.toLowerCase()) &&
        typeof v[i + 1] === "string"
      ) {
        const s = (v[i + 1] as string).trim().replace(/^"|"$/g, "");
        if (s && s !== row.id && !NAME_KEYS.includes(s.toLowerCase())) {
          namedString = s;
          break;
        }
      }
    }
  }

  const FIELD_KEY_SKIP = new Set(["name", "plural_name", "id", "text", "title", "label", "description"]);
  const strings: string[] = [];
  collectStrings(v, strings, 8);
  const usable = strings.filter((s) => {
    const t = s.trim();
    return t !== row.id && !FIELD_KEY_SKIP.has(t.toLowerCase());
  });

  let headline = row.id;
  if (namedString) headline = collapseWs(namedString);
  else if (usable.length > 0) {
    // Kısa ve harf içeren ilk metni başlık yap; uzun cümleleri başlık yapma.
    const first = usable.find((s) => {
      const t = collapseWs(s);
      return t.length >= 2 && t.length <= 90 && /\p{L}/u.test(t);
    });
    if (first) headline = collapseWs(first);
  }

  const rest: string[] = [];
  for (const s of usable) {
    const t = collapseWs(s);
    if (t === headline || !t) continue;
    rest.push(truncate(t, 60));
    if (rest.length >= 2) break;
  }
  if (rest.length === 0) {
    const nums: number[] = [];
    collectNumbers(v, nums, 3);
    if (nums.length > 0) rest.push(nums.join(" · "));
  }
  if (rest.length === 0 && usable.length > 0 && headline === row.id) {
    rest.push(truncate(usable[0], 80));
  }

  return { headline, detail: rest.join(" · ") };
}

/** Arama metni: id + insan metinleri (sayılar dahil, kırpılmış). */
function rowSearchText(row: RecordRow): string {
  const parts = [row.id.toLowerCase()];
  const strings: string[] = [];
  collectStrings(row.value, strings, 12);
  // İnsan metni Türkçe küçük harfle (I→ı): "IŞIK" araması da bulsun.
  // Kimlikler ASCII küçük harfte kalır (teknik adlar öyle aranır).
  for (const s of strings) parts.push(collapseWs(s).slice(0, 300).toLocaleLowerCase("tr-TR"));
  const nums: number[] = [];
  collectNumbers(row.value, nums, 12);
  if (nums.length) parts.push(nums.join(" "));
  const { headline, detail } = summarizeRecord(row);
  parts.push(headline.toLocaleLowerCase("tr-TR"), detail.toLocaleLowerCase("tr-TR"));
  return parts.join("\n");
}

/** Bir .uw metin alanından düzenlenebilir taslak çıkarır (ham token dizisinden). */
interface EditableTextField {
  field: string;
  /** Kırpılmamış, kaçışları çözülmüş metin. */
  text: string;
  /** Dize token'ının değer dizisindeki konumu (yerel yenileme için). */
  tokenIndex: number;
}

function unescapeUwLiteral(inner: string): string {
  return inner.replace(/\\(.)/g, (_m, c: string) => (c === "n" ? "\n" : c === "t" ? "\t" : c));
}


function editableTextFields(value: unknown): EditableTextField[] {
  if (!Array.isArray(value)) return [];
  const out: EditableTextField[] = [];
  for (let i = 0; i + 1 < value.length; i++) {
    const tok: unknown = value[i];
    const next: unknown = value[i + 1];
    if (typeof tok !== "string" || typeof next !== "string") continue;
    const field = tok.trim();
    if (!/^[A-Za-z_][A-Za-z0-9_-]*$/.test(field)) continue;
    // Çekirdek yazım `name = "..."`: arada `=` tokenı da kabul edilir
    // (backend literal bulucu da iki biçimi destekler).
    const afterEq = typeof next === "string" && next.trim() === "=" ? value[i + 2] : next;
    const litIndex = typeof next === "string" && next.trim() === "=" ? i + 2 : i + 1;
    if (typeof afterEq !== "string") continue;
    const lit = afterEq.trim();
    if (lit.length >= 2 && lit.startsWith('"') && lit.endsWith('"')) {
      out.push({ field, text: unescapeUwLiteral(lit.slice(1, -1)), tokenIndex: litIndex });
    }
  }
  return out;
}

function describeValueKind(v: unknown): string {
  if (v === null || v === undefined) return "Boş kayıt";
  if (typeof v === "string") return "Metin kaydı";
  if (typeof v === "number") return "Sayı kaydı";
  if (typeof v === "boolean") return "Evet / hayır kaydı";
  if (Array.isArray(v)) return `${v.length} öğeli liste`;
  if (typeof v === "object") return `${Object.keys(v as Record<string, unknown>).length} alanlı kayıt`;
  return "Kayıt";
}

/** Clipboard with a fallback: navigator.clipboard is absent/denied in some
 *  WebView contexts, so retry via a temporary textarea + execCommand. */
async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
    throw new Error("clipboard API yok");
  } catch {
    /* fall through to the textarea fallback */
  }
  let ta: HTMLTextAreaElement | null = null;
  try {
    ta = document.createElement("textarea");
    ta.value = text;
    ta.readOnly = true;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    ta?.remove();
  }
}

/* ------------------------------------------------------------------ */
/* Stil sabitleri                                                      */

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "5px 12px",
  fontSize: 12,
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--widget-border)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const inputStyle: React.CSSProperties = {
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 4,
  color: "var(--text)",
  outline: "none",
  padding: "5px 8px",
  fontSize: 12.5,
};

const NATIVE_HINT =
  "İpucu: Native tabloları için oyunun Native/ModuleSystem klasörünü (kökte .txt dosyaları olan) açın; kayıtlar decompile çıktısıyla görünür. UW projesi açarsanız kayıtlar .uw kaynaklarından okunur.";

/* ------------------------------------------------------------------ */
/* Detay görünümü: değeri genel gezinerek okunaklı gösterir            */

const ARRAY_RENDER_CAP = 200;

/** Tipli kaydı ham satır kimliğine eşler (atlas `trp_player` ↔ proje `player`).
 *  Tam kimlik önce aranır: çıplak eşleşme tek geçişte yapılırsa `guard`,
 *  `royal_guard` seçiliyken önce gelen çıplakla eşleşip yanlış kaydı verir. */
function findTypedRecord(records: TableRecord[], rowId: string): TableRecord | undefined {
  const exact = records.find((r) => r.id === rowId);
  if (exact) return exact;
  const bare = rowId.replace(/^[a-z]+_/, "");
  return (
    records.find((r) => r.id === bare) ??
    records.find((r) => rowId.endsWith(`_${r.id}`))
  );
}

/** Tipli alan değeri: metin cümle kutusu, sayı mono, bits struct metni. */
function TypedFieldValue({ field }: { field: TableField }) {
  const v = field.value;
  if (field.ty === "bits" && field.text.trim()) {
    return (
      <span className="mono" style={{ fontSize: 12.5, color: "var(--text)", overflowWrap: "anywhere" }}>
        {field.text}
      </span>
    );
  }
  if (typeof v === "string") {
    const isSentence = v.length > 80 || (v.length > 40 && v.includes(" "));
    if (isSentence) {
      return (
        <div
          style={{
            fontSize: 13,
            lineHeight: 1.65,
            color: "var(--text)",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 4,
            padding: "10px 12px",
            whiteSpace: "pre-wrap",
            overflowWrap: "anywhere",
          }}
        >
          {v}
        </div>
      );
    }
    return (
      <span style={{ fontSize: 12.5, color: "var(--text)", overflowWrap: "anywhere" }}>
        {v === "" ? <span style={{ color: "var(--faint)" }}>(boş metin)</span> : v}
      </span>
    );
  }
  if (typeof v === "number") {
    return (
      <span className="mono" style={{ fontSize: 12.5, color: "var(--text)" }}>
        {String(v)}
      </span>
    );
  }
  if (typeof v === "boolean") {
    return <span style={{ fontSize: 12.5, color: "var(--text)" }}>{v ? "Evet" : "Hayır"}</span>;
  }
  if (v !== null && v !== undefined && typeof v === "object") {
    return <ValueView value={v} depth={1} />;
  }
  return (
    <span style={{ fontSize: 12.5, color: "var(--text)", overflowWrap: "anywhere" }}>
      {field.text.trim() ? field.text : <span style={{ color: "var(--faint)" }}>— (boş)</span>}
    </span>
  );
}

function ValueView({ value, depth }: { value: unknown; depth: number }) {
  if (value === null || value === undefined) {
    return <span style={{ color: "var(--faint)", fontSize: 12.5 }}>— (boş)</span>;
  }
  if (typeof value === "boolean") {
    return (
      <span style={{ fontSize: 12.5, color: "var(--text)" }}>
        {value ? "Evet" : "Hayır"}{" "}
        <span className="mono" style={{ fontSize: 11, color: "var(--faint)" }}>
          ({value ? "true" : "false"})
        </span>
      </span>
    );
  }
  if (typeof value === "number" || typeof value === "bigint") {
    return (
      <span className="mono" style={{ fontSize: 12.5, color: "var(--text)" }}>
        {String(value)}
      </span>
    );
  }
  if (typeof value === "string") {
    const text = value;
    const isSentence = text.length > 80 || (text.length > 40 && text.includes(" "));
    if (isSentence) {
      return (
        <div
          style={{
            fontSize: 13,
            lineHeight: 1.65,
            color: "var(--text)",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 4,
            padding: "10px 12px",
            whiteSpace: "pre-wrap",
            overflowWrap: "anywhere",
          }}
        >
          {text}
        </div>
      );
    }
    return (
      <span style={{ fontSize: 12.5, color: "var(--text)", overflowWrap: "anywhere" }}>
        {text === "" ? <span style={{ color: "var(--faint)" }}>(boş metin)</span> : text}
      </span>
    );
  }
  if (Array.isArray(value)) {
    if (value.length === 0) {
      return <span style={{ color: "var(--faint)", fontSize: 12.5 }}>Boş liste</span>;
    }
    const shown = value.slice(0, ARRAY_RENDER_CAP);
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        {shown.map((el, i) => (
          <div key={i} style={{ display: "flex", gap: 10, alignItems: "flex-start" }}>
            <span
              className="mono"
              style={{
                flexShrink: 0,
                width: 34,
                textAlign: "right",
                fontSize: 11.5,
                color: "var(--faint)",
                paddingTop: 2,
              }}
            >
              {i + 1}.
            </span>
            <div style={{ flex: 1, minWidth: 0 }}>
              {typeof el === "object" && el !== null ? (
                <div
                  style={{
                    borderLeft: "2px solid var(--border)",
                    paddingLeft: 12,
                    marginLeft: -2,
                  }}
                >
                  <ValueView value={el} depth={depth + 1} />
                </div>
              ) : (
                <ValueView value={el} depth={depth + 1} />
              )}
            </div>
          </div>
        ))}
        {value.length > ARRAY_RENDER_CAP && (
          <div style={{ fontSize: 11.5, color: "var(--faint)", paddingLeft: 44 }}>
            … ve {value.length - ARRAY_RENDER_CAP} öğe daha (aşağıdaki ham veride tamamı var)
          </div>
        )}
      </div>
    );
  }
  if (typeof value === "object") {
    const entries = Object.entries(value as Record<string, unknown>);
    if (entries.length === 0) {
      return <span style={{ color: "var(--faint)", fontSize: 12.5 }}>Alan yok</span>;
    }
    return (
      <div>
        {entries.map(([key, val]) => (
          <div
            key={key}
            style={{
              display: "flex",
              gap: 14,
              alignItems: "flex-start",
              padding: "7px 0",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <div style={{ flex: "0 0 190px", minWidth: 0 }}>
              <div style={{ fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)" }}>
                {humanizeKey(key)}
              </div>
              <div
                className="mono"
                title={key}
                style={{
                  fontSize: 10.5,
                  color: "var(--faint)",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {key}
              </div>
            </div>
            <div style={{ flex: 1, minWidth: 0, paddingTop: 1 }}>
              <ValueView value={val} depth={depth + 1} />
            </div>
          </div>
        ))}
      </div>
    );
  }
  return <span style={{ fontSize: 12.5, color: "var(--text)" }}>{String(value)}</span>;
}

/* ------------------------------------------------------------------ */
/* Boş durum ekranı (proje yok / kayıt yok)                            */

function ForgeEmptyState(props: {
  title: string;
  message: string;
  path?: string | null;
  showDecompile: boolean;
  showRetry: boolean;
  /** Varsayılan true; tarayıcı modunda klasör seçimi çalışmadığından gizlenir. */
  showOpenFolder?: boolean;
  onOpenFolder: () => void;
  onDecompile: () => void;
  onRetry: () => void;
}) {
  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 12,
        padding: 32,
        textAlign: "center",
      }}
    >
      <Anvil size={44} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
      <div style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)" }}>
        {props.title}
      </div>
      <p
        style={{
          margin: 0,
          maxWidth: 460,
          fontSize: 12.5,
          lineHeight: 1.6,
          color: "var(--muted)",
          overflowWrap: "anywhere",
        }}
      >
        {props.message}
      </p>
      {props.path && (
        <div
          className="mono"
          title={props.path}
          style={{
            color: "var(--faint)",
            fontSize: 11,
            maxWidth: 560,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {props.path}
        </div>
      )}
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "center" }}>
        {props.showDecompile && (
          <button
            type="button"
            className="uw-forge-btn-primary"
            onClick={props.onDecompile}
            style={{
              ...btnSecondary,
              background: "var(--accent)",
              border: "1px solid var(--accent)",
              color: "#fff",
              padding: "7px 16px",
              fontSize: 13,
            }}
          >
            Decompile et
          </button>
        )}
        {props.showOpenFolder !== false && (
        <button
          type="button"
          className="uw-forge-btn-secondary"
          onClick={props.onOpenFolder}
          style={props.showDecompile ? btnSecondary : {
            ...btnSecondary,
            background: "var(--accent)",
            border: "1px solid var(--accent)",
            color: "#fff",
            padding: "7px 16px",
            fontSize: 13,
          }}
        >
          Mod klasörü aç
        </button>
        )}
        {props.showRetry && (
          <button
            type="button"
            className="uw-forge-btn-secondary"
            style={btnSecondary}
            onClick={props.onRetry}
          >
            Yeniden dene
          </button>
        )}
      </div>
      <p style={{ margin: 0, maxWidth: 460, fontSize: 11.5, lineHeight: 1.55, color: "var(--faint)" }}>
        {NATIVE_HINT}
      </p>
    </div>
  );
}

/* ------------------------------------------------------------------ */
/* Ana panel                                                           */

export default function ForgePanel(_props: IDockviewPanelProps) {
  const store = useStudio();
  const [table, setTable] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const deferredSearch = useDeferredValue(search);
  const [rows, setRows] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  // UW-project fallback (store.mod yokken): .uw kaynaklarından kayıtlar.
  const [projData, setProjData] = useState<Record<string, RecordRow[]> | null>(null);
  const [projLoading, setProjLoading] = useState(false);
  const [projError, setProjError] = useState<string | null>(null);
  const [projWarnings, setProjWarnings] = useState<string[]>([]);
  const [projTruncated, setProjTruncated] = useState(false);
  const [typedNonce, setTypedNonce] = useState(0);
  // Tipli kayıtlar (Tablo Editörü backend'i): seçili tablonun şema-alanlı
  // hâli; detayda ham konum dökümü yerine alan adlarıyla gösterilir.
  const [typedRecords, setTypedRecords] = useState<TableRecord[]>([]);
  const typedSeqRef = useRef(0);
  const [hasTxt, setHasTxt] = useState<boolean | null>(null);
  const [hasUw, setHasUw] = useState<boolean | null>(null);
  // Düzenleme taslakları: `${field}:${tokenIndex}` -> yazılmakta olan metin.
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [saveBusyKey, setSaveBusyKey] = useState<string | null>(null);
  const [saveMsg, setSaveMsg] = useState<Record<string, string>>({});
  const [saveErr, setSaveErr] = useState<Record<string, string>>({});
  const recordsSeqRef = useRef(0);
  const projSeqRef = useRef(0);
  const rowRefs = useRef(new Map<string, HTMLButtonElement | null>());

  const workspace = store.workspace;
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const busyRef = useRef(false);
  const sourceKey = store.mod ? `mod:${store.mod.folder}` : workspace ? `uw:${workspace}` : "none";
  const isUwSource = !store.mod && workspace !== null;

  const tablesWithRecords = useMemo<Array<[string, number]>>(() => {
    let list: Array<[string, number]>;
    if (store.mod) {
      list = Object.entries(store.mod.tables)
        .filter(([, t]) => t && t.records.length > 0)
        .map(([name, t]) => [name, t.records.length] as [string, number]);
    } else if (projData) {
      list = Object.entries(projData)
        .filter(([, rs]) => rs.length > 0)
        .map(([name, rs]) => [name, rs.length] as [string, number]);
    } else {
      return [];
    }
    const order = new Map(sortTableNames(list.map(([n]) => n)).map((n, i) => [n, i]));
    return list.sort((a, b) => (order.get(a[0]) ?? 999) - (order.get(b[0]) ?? 999));
  }, [store.mod, projData]);

  const defaultTable = useMemo<string | null>(() => {
    const names = tablesWithRecords.map(([n]) => n);
    if (names.includes("troops")) return "troops";
    if (names.includes("items")) return "items";
    return names[0] ?? null;
  }, [tablesWithRecords]);

  const effectiveTable =
    table !== null && tablesWithRecords.some(([n]) => n === table)
      ? table
      : defaultTable;

  useEffect(() => {
    setSelectedId(null);
  }, [effectiveTable, sourceKey]);

  // Seçili tablonun tipli kayıtlarını al (başarısızsa detay ham görünüme düşer).
  useEffect(() => {
    if (!workspace || !effectiveTable || !inTauri) {
      setTypedRecords([]);
      return;
    }
    const seq = ++typedSeqRef.current;
    setTypedRecords([]);
    api
      .tableProjectRecords(workspace, effectiveTable)
      .then((result) => {
        if (typedSeqRef.current !== seq) return;
        setTypedRecords(result.tables[effectiveTable] ?? []);
      })
      .catch(() => {
        if (typedSeqRef.current === seq) setTypedRecords([]);
      });
  }, [workspace, effectiveTable, sourceKey, typedNonce]);

  // Kayıt değişince yarım taslaklar ve kaydetme notları sıfırlanır.
  useEffect(() => {
    setDrafts({});
    setSaveBusyKey(null);
    setSaveMsg({});
    setSaveErr({});
  }, [selectedId]);

  // Workspace kökünde .txt / .uw var mı? (boş-durum düğmeleri için tek yoklama)
  useEffect(() => {
    if (!workspace || !inTauri) {
      setHasTxt(false);
      setHasUw(false);
      return;
    }
    let cancelled = false;
    setHasTxt(null);
    setHasUw(null);
    api
      .listFiles(workspace)
      .then((list) => {
        if (cancelled) return;
        const arr = Array.isArray(list?.entries) ? list.entries : [];
        const extOf = (name: string, ext: string) =>
          (ext || name.split(".").pop() || "").toLowerCase().replace(/^\./, "");
        const isTopLevel = (rel: string, _name: string) =>
          !rel.replace(/\\/g, "/").replace(/\/$/, "").includes("/");
        setHasTxt(
          arr.some(
            (e) =>
              e.kind === "file" &&
              extOf(e.name, e.ext) === "txt" &&
              isTopLevel(e.rel || e.name, e.name),
          ),
        );
        setHasUw(arr.some((e) => e.kind === "file" && extOf(e.name, e.ext) === "uw"));
      })
      .catch(() => {
        if (!cancelled) {
          setHasTxt(false);
          setHasUw(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [workspace]);

  // UW projesi yolu: decompile çıktısı yoksa kayıtları .uw kaynaklarından al.
  useEffect(() => {
    if (store.mod || !workspace) {
      setProjData(null);
      setProjLoading(false);
      setProjError(null);
      setProjWarnings([]);
      return;
    }
    if (!inTauri) {
      setProjData(null);
      setProjLoading(false);
      setProjError("Tarayıcı modunda kayıtlar yüklenemez — masaüstü sürümünde açın.");
      setProjWarnings([]);
      return;
    }
    let cancelled = false;
    const seq = ++projSeqRef.current;
    setProjLoading(true);
    setProjError(null);
    setProjData(null);
    api
      .projectRecords(workspace)
      .then((data) => {
        if (cancelled || seq !== projSeqRef.current) return;
        const norm: Record<string, RecordRow[]> = {};
        const tables = data?.tables;
        if (tables !== null && typeof tables === "object" && !Array.isArray(tables)) {
          for (const [name, list] of Object.entries(tables)) {
            if (Array.isArray(list)) {
              norm[name] = list.filter(
                (r): r is RecordRow =>
                  r !== null && typeof r === "object" && typeof r.id === "string",
              );
            }
          }
        }
        setProjData(norm);
        // Tarama eksikse (atlanan dosyalar/sınırlar) sessizce yutma: başlıkta göster.
        setProjWarnings(Array.isArray(data?.warnings) ? data.warnings : []);
        setProjTruncated(data?.truncated === true);
      })
      .catch((e: unknown) => {
        if (cancelled || seq !== projSeqRef.current) return;
        setProjData(null);
        setProjError(String(e));
      })
      .finally(() => {
        if (!cancelled && seq === projSeqRef.current) setProjLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [store.mod, workspace, reloadKey]);

  // Decompile kaynağı: seçili tablo için listRecords (yarış korumalı).
  useEffect(() => {
    if (!store.mod) return;
    if (!effectiveTable) {
      setRows([]);
      setLoading(false);
      setError(null);
      return;
    }
    if (!inTauri) {
      setRows([]);
      setError(
        "Tarayıcı modunda kayıtlar yüklenemez — uygulamayı masaüstü sürümünde açın.",
      );
      setLoading(false);
      return;
    }
    let cancelled = false;
    const seq = ++recordsSeqRef.current;
    setLoading(true);
    setError(null);
    setRows([]);
    setSelectedId(null);
    api
      .listRecords(effectiveTable, store.mod?.folder)
      .then((r) => {
        if (!cancelled && seq === recordsSeqRef.current) setRows(Array.isArray(r) ? r : []);
      })
      .catch((e: unknown) => {
        if (!cancelled && seq === recordsSeqRef.current) {
          setRows([]);
          setError(`Kayıtlar yüklenemedi: ${String(e)}`);
        }
      })
      .finally(() => {
        if (!cancelled && seq === recordsSeqRef.current) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [store.mod, effectiveTable, reloadKey]);

  // UW kaynağı: satırlar tablodan yerel türetilir (istek yarışı yok).
  useEffect(() => {
    if (store.mod) return;
    setRows(effectiveTable && projData ? (projData[effectiveTable] ?? []) : []);
  }, [store.mod, effectiveTable, projData]);

  const searchIndex = useMemo(
    () => rows.map((row) => ({ row, hay: rowSearchText(row) })),
    [rows],
  );

  const filtered = useMemo(() => {
    const qTr = deferredSearch.trim().toLocaleLowerCase("tr-TR");
    const qAscii = deferredSearch.trim().toLowerCase();
    if (!qTr) return rows;
    const out: RecordRow[] = [];
    for (const it of searchIndex) {
      if (it.hay.includes(qTr) || it.row.id.toLowerCase().includes(qAscii)) out.push(it.row);
    }
    return out;
  }, [rows, searchIndex, deferredSearch]);

  const visible = filtered.slice(0, ROW_CAP);

  // Seçim yoksa ilk görünür kaydı otomatik seç (detay hemen dolu gelsin).
  useEffect(() => {
    if (selectedId === null && visible.length > 0) {
      setSelectedId(visible[0].id);
    }
  }, [selectedId, visible]);

  // Seçili satırı görünür alana kaydır.
  useEffect(() => {
    if (!selectedId) return;
    const el = rowRefs.current.get(selectedId);
    if (el) {
      try {
        el.scrollIntoView({ block: "nearest" });
      } catch {
        /* yok say */
      }
    }
  }, [selectedId]);

  const rowsById = useMemo(() => {
    const m = new Map<string, RecordRow>();
    for (const r of rows) {
      if (!m.has(r.id)) m.set(r.id, r);
    }
    return m;
  }, [rows]);

  const selected = selectedId !== null ? (rowsById.get(selectedId) ?? null) : null;
  const selectedSummary = selected ? summarizeRecord(selected) : null;
  const typedRecord: TableRecord | null = selected
    ? (findTypedRecord(typedRecords, selected.id) ?? null)
    : null;

  const selectedEditable = useMemo(
    () => (isUwSource && selected ? editableTextFields(selected.value) : []),
    [isUwSource, selected],
  );
  const editableFieldCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const ef of selectedEditable) counts.set(ef.field, (counts.get(ef.field) ?? 0) + 1);
    return counts;
  }, [selectedEditable]);

  const saveEditableField = async (ef: EditableTextField) => {
    if (!selected || !workspace || !effectiveTable || !isUwSource) return;
    // Aynı dosyaya eşzamanlı kayıtlar backend'in oku-değiştir-yaz'ında
    // birbirini ezer (son yazan kazanır, ilkinin düzenlemesi kaybolur):
    // tek uçuş izni.
    if (saveBusyKey !== null || busyRef.current) return;
    busyRef.current = true;
    const wsAtStart = workspace;
    const key = `${ef.field}:${ef.tokenIndex}`;
    const draft = drafts[key] ?? ef.text;
    setSaveBusyKey(key);
    setSaveErr((m) => {
      const next = { ...m };
      delete next[key];
      return next;
    });
    setSaveMsg((m) => {
      const next = { ...m };
      delete next[key];
      return next;
    });
    try {
      const path = await api.saveRecordText(workspace, effectiveTable, selected.id, ef.field, draft);
      // Tamamlanma yalnız başlatan projeye uygulanır: başka klasöre geçildiyse
      // onun durumu (projData/taslaklar/tipli görünüm) eski kayıtla ezilemez.
      if (workspaceRef.current !== wsAtStart) return;
      // Önizleme kaydedilen değerle yerel olarak yenilenir (seçim korunur).
      setProjData((prev) => {
        if (!prev) return prev;
        const tableRows = prev[effectiveTable];
        if (!tableRows) return prev;
        const rowIdx = tableRows.findIndex((r) => r.id === selected.id);
        if (rowIdx < 0) return prev;
        const row = tableRows[rowIdx];
        if (!Array.isArray(row.value) || row.value[ef.tokenIndex - 1] !== ef.field) return prev;
        const nextValue = [...row.value];
        nextValue[ef.tokenIndex] = escapeUwLiteral(draft);
        const nextRows = [...tableRows];
        nextRows[rowIdx] = { ...row, value: nextValue };
        return { ...prev, [effectiveTable]: nextRows };
      });
      // Taslak temizliği yalnız hâlâ kayıt anındaki taslaksa yapılır:
      // uçuş sırasında seçime dönülüp aynı alan anahtarına yeni taslak
      // yazıldıysa onu silme (anahtar yalnız alan+token; kayıt kimliği yok).
      setDrafts((d) => {
        if (d[key] !== draft) return d;
        const next = { ...d };
        delete next[key];
        return next;
      });
      setSaveMsg((m) => ({ ...m, [key]: `Kaydedildi: ${path}` }));
      setTypedNonce((n) => n + 1); // tipli detay eski değeri göstermesin
      store.pushConsole(`Kaydedildi: ${selected.id} · ${ef.field} alanı (${path})`);
    } catch (e) {
      setSaveErr((m) => ({ ...m, [key]: String(e) }));
    } finally {
      busyRef.current = false;
      setSaveBusyKey(null);
    }
  };

  const copySelected = async () => {
    if (!selected) return;
    const id = selected.id;
    const ok = await copyTextToClipboard(id);
    if (ok) {
      store.pushConsole("Panoya kopyalandı: " + id);
    } else {
      store.pushConsole(
        `Panoya kopyalanamadı: ${id} — kimliği detay başlığından elle seçip kopyalayın.`,
      );
    }
  };

  const moveSelection = (delta: number) => {
    if (visible.length === 0) return;
    const idx = visible.findIndex((r) => r.id === selectedId);
    const nextIdx =
      idx === -1
        ? delta > 0
          ? 0
          : visible.length - 1
        : Math.min(visible.length - 1, Math.max(0, idx + delta));
    setSelectedId(visible[nextIdx].id);
  };

  const onListKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      moveSelection(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveSelection(-1);
    } else if (e.key === "Home") {
      e.preventDefault();
      if (visible.length > 0) setSelectedId(visible[0].id);
    } else if (e.key === "End") {
      e.preventDefault();
      if (visible.length > 0) setSelectedId(visible[visible.length - 1].id);
    }
  };

  const displayLoading = store.mod ? loading : projLoading;
  const displayError = store.mod ? error : projError;

  const rootStyle: React.CSSProperties = {
    display: "flex",
    flexDirection: "column",
    height: "100%",
    background: "var(--bg)",
    color: "var(--text)",
    overflow: "hidden",
  };

  const styleTag = (
    <style>{`
      .uw-forge-table-item:hover { background: var(--surface-hover); }
      .uw-forge-table-item[data-selected="true"] { background: var(--list-selected); }
      .uw-forge-record-row:hover { background: var(--surface-hover); }
      .uw-forge-record-row[data-selected="true"] { background: var(--list-selected); }
      .uw-forge-btn-secondary:hover { background: var(--btn-secondary-hover); }
      .uw-forge-btn-primary:hover { background: var(--accent-hover); }
      .uw-forge-list:focus { outline: none; }
      @keyframes uw-forge-spin { to { transform: rotate(360deg); } }
      .uw-forge-spin { animation: uw-forge-spin 0.9s linear infinite; }
    `}</style>
  );

  const emptyStateProps = {
    path: store.mod?.folder ?? workspace,
    showDecompile: hasTxt === true && workspace !== null,
    onOpenFolder: () => void store.openFolderDialog(),
    onDecompile: () => void store.runDecompile(),
    onRetry: () => setReloadKey((k) => k + 1),
  };

  if (!inTauri) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Demirhane"
          message="Kayıtlar masaüstü sürümünde çalışır — tarayıcı önizlemesinde kayıtlar yüklenemez."
          showRetry={false}
          {...emptyStateProps}
          showDecompile={false}
          showOpenFolder={false}
        />
      </div>
    );
  }

  if (!store.mod && !workspace) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Demirhane"
          message="Önce bir proje/mod klasörü açın. UW projesi (.uw) açarsanız kayıtlar doğrudan kaynaklardan okunur; .txt modunda Decompile et düğmesi decompile çıktısını hazırlar."
          showRetry={false}
          {...emptyStateProps}
        />
      </div>
    );
  }

  if (isUwSource && projLoading && projData === null) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            gap: 10,
            color: "var(--muted)",
            fontSize: 12.5,
          }}
        >
          <Loader2 size={16} className="uw-forge-spin" />
          UW proje kayıtları (.uw kaynakları) okunuyor…
        </div>
      </div>
    );
  }

  if (tablesWithRecords.length === 0) {
    const message = store.mod
      ? "Bu modda kayıt içeren tablo bulunamadı. Klasörde .txt dosyaları varsa Decompile et ile decompile çıktısını yenileyebilirsiniz."
      : projError
        ? `UW proje kayıtları (.uw kaynakları) okunamadı: ${projError}`
        : hasUw
          ? "Bu UW projesinde kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. Kayıtlar, .uw kaynaklarındaki tablo kayıtlarından okunur: soldaki gezgin bölümünden .uw dosyanızı açıp kaydınızı yazdıktan sonra Yeniden dene ile liste güncellenir. Klasörde .txt varsa Decompile et düğmesi de kullanılabilir."
          : "Bu klasörde UW kaydı bulunamadı. .uw projesi açtıysanız kayıtlar burada görünür; .txt modundaysanız Decompile et düğmesiyle başlayın. Kayıtlar .uw kaynaklarındaki tablo kayıtlarından okunur — soldaki gezgin bölümünden .uw dosyanızı açıp kaydı yazabilirsiniz.";
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Demirhane"
          message={
            projWarnings.length > 0
              ? `${message}\n\nTarama uyarıları:\n${projWarnings.join("\n")}`
              : message
          }
          showRetry={isUwSource}
          {...emptyStateProps}
        />
      </div>
    );
  }

  const currentInfo = effectiveTable ? tableInfo(effectiveTable) : null;
  const totalRecords = tablesWithRecords.reduce((sum, [, n]) => sum + n, 0);

  return (
    <div style={rootStyle}>
      {styleTag}

      {(projWarnings.length > 0 || projTruncated) && (
        <div
          role="status"
          style={{
            flexShrink: 0,
            padding: "6px 12px",
            borderBottom: "1px solid var(--border)",
            background: "var(--warning-bg, transparent)",
            color: "var(--warning)",
            fontSize: 12,
            lineHeight: 1.5,
          }}
        >
          Tarama eksik olabilir
          {projWarnings.length > 0 ? ` — ${projWarnings.join(" • ")}` : ""}
          {projTruncated && !projWarnings.some((w) => w.includes("kısalt") || w.includes("sınır"))
            ? " — liste kısaltıldı (dosya/boyut sınırı)"
            : ""}
        </div>
      )}

      <div style={{ display: "flex", flex: 1, minHeight: 0, overflow: "hidden" }}>
        {/* ── SOL: tablo listesi ─────────────────────────────── */}
        <aside
          aria-label="Tablolar"
          style={{
            flex: "0 1 252px",
            minWidth: 196,
            display: "flex",
            flexDirection: "column",
            borderRight: "1px solid var(--border)",
            background: "var(--chrome)",
            overflow: "hidden",
          }}
        >
          <div style={{ padding: "10px 12px 8px", flexShrink: 0 }}>
            <div
              style={{
                fontSize: 11,
                fontWeight: 600,
                textTransform: "uppercase",
                letterSpacing: "0.04em",
                color: "var(--faint)",
              }}
            >
              Tablolar
            </div>
            <div style={{ fontSize: 11.5, color: "var(--muted)", marginTop: 3 }}>
              {tablesWithRecords.length} tablo · {totalRecords} kayıt
            </div>
            <div style={{ fontSize: 11, color: "var(--faint)", marginTop: 2 }}>
              {isUwSource ? "Kaynak: UW projesi (.uw)" : "Kaynak: decompile çıktısı"}
            </div>
          </div>
          <div style={{ flex: 1, overflowY: "auto", minHeight: 0, paddingBottom: 8 }}>
            {tablesWithRecords.map(([name, n]) => {
              const info = tableInfo(name);
              const isSel = name === effectiveTable;
              return (
                <button
                  key={name}
                  type="button"
                  className="uw-forge-table-item"
                  data-selected={isSel ? "true" : "false"}
                  onClick={() => {
                    setTable(name);
                    setSelectedId(null);
                  }}
                  title={`${info.title} — ${name}`}
                  style={{
                    display: "block",
                    width: "100%",
                    textAlign: "left",
                    background: "transparent",
                    border: "none",
                    borderBottom: "1px solid var(--border)",
                    padding: "9px 12px",
                    cursor: "pointer",
                    color: "var(--text)",
                  }}
                >
                  <span
                    style={{
                      display: "flex",
                      alignItems: "baseline",
                      gap: 8,
                    }}
                  >
                    <span
                      style={{
                        fontSize: 13,
                        fontWeight: 600,
                        color: "var(--text-strong)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {info.title}
                    </span>
                    <span
                      className="mono"
                      style={{
                        marginLeft: "auto",
                        flexShrink: 0,
                        fontSize: 11,
                        color: "var(--muted)",
                      }}
                    >
                      {n}
                    </span>
                  </span>
                  <span
                    style={{
                      display: "block",
                      fontSize: 11.5,
                      lineHeight: 1.45,
                      color: "var(--muted)",
                      marginTop: 2,
                    }}
                  >
                    {info.desc}
                  </span>
                  <span
                    className="mono"
                    style={{
                      display: "block",
                      fontSize: 10.5,
                      color: "var(--faint)",
                      marginTop: 2,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {name}
                  </span>
                </button>
              );
            })}
          </div>
        </aside>

        {/* ── ORTA: kayıt listesi ─────────────────────────────── */}
        <section
          aria-label="Kayıtlar"
          style={{
            flex: "0 1 316px",
            minWidth: 220,
            display: "flex",
            flexDirection: "column",
            borderRight: "1px solid var(--border)",
            background: "var(--bg)",
            overflow: "hidden",
          }}
        >
          <div style={{ padding: "10px 12px 8px", flexShrink: 0 }}>
            <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>
              {currentInfo?.title ?? "Kayıtlar"}
              {effectiveTable && (
                <span
                  className="mono"
                  style={{ fontSize: 11, fontWeight: 400, color: "var(--faint)", marginLeft: 8 }}
                >
                  {effectiveTable}
                </span>
              )}
            </div>
            {currentInfo && (
              <div style={{ fontSize: 11.5, color: "var(--muted)", marginTop: 2, lineHeight: 1.45 }}>
                {currentInfo.desc}
              </div>
            )}
            <div style={{ position: "relative", marginTop: 8 }}>
              <Search
                size={13}
                style={{
                  position: "absolute",
                  left: 8,
                  top: "50%",
                  transform: "translateY(-50%)",
                  color: "var(--faint)",
                  pointerEvents: "none",
                }}
              />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Kayıt ara — isim veya kimlik yazın"
                aria-label="Kayıt ara"
                style={{ ...inputStyle, paddingLeft: 27, paddingRight: search ? 28 : 8, width: "100%", boxSizing: "border-box" }}
              />
              {search && (
                <button
                  type="button"
                  onClick={() => setSearch("")}
                  aria-label="Aramayı temizle"
                  title="Aramayı temizle"
                  style={{
                    position: "absolute",
                    right: 4,
                    top: "50%",
                    transform: "translateY(-50%)",
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    width: 20,
                    height: 20,
                    padding: 0,
                    border: "none",
                    borderRadius: 4,
                    background: "transparent",
                    color: "var(--muted)",
                    cursor: "pointer",
                  }}
                >
                  <X size={13} />
                </button>
              )}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--muted)", marginTop: 6 }}>
              {displayLoading
                ? "Kayıtlar yükleniyor…"
                : `${filtered.length} kayıt gösteriliyor`}
              {filtered.length > ROW_CAP && !displayLoading && (
                <span style={{ color: "var(--faint)" }}>
                  {" "}· ilk {ROW_CAP} kayıt listeleniyor, bulmak için yukarıdan arayın
                </span>
              )}
            </div>
          </div>

          <div
            className="uw-forge-list"
            tabIndex={0}
            aria-label="Kayıt listesi — yukarı ve aşağı ok tuşlarıyla gezebilirsiniz"
            title="Yukarı / aşağı ok tuşlarıyla kayıtlar arasında gezebilirsiniz"
            onKeyDown={onListKeyDown}
            style={{ flex: 1, overflowY: "auto", minHeight: 0 }}
          >
            {displayLoading ? (
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 10,
                  padding: "28px 16px",
                  color: "var(--muted)",
                  fontSize: 12.5,
                }}
              >
                <Loader2 size={16} className="uw-forge-spin" />
                Kayıtlar yükleniyor…
              </div>
            ) : displayError ? (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "flex-start",
                  gap: 10,
                  padding: "24px 16px",
                }}
              >
                <div style={{ display: "flex", gap: 8, alignItems: "flex-start" }}>
                  <AlertTriangle size={20} style={{ color: "var(--error)", flexShrink: 0, marginTop: 1 }} />
                  <div
                    style={{
                      color: "var(--muted)",
                      fontSize: 12.5,
                      lineHeight: 1.6,
                      overflowWrap: "anywhere",
                    }}
                  >
                    {displayError}
                  </div>
                </div>
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="uw-forge-btn-secondary"
                    style={btnSecondary}
                    onClick={() => setReloadKey((k) => k + 1)}
                  >
                    Yeniden dene
                  </button>
                  <button
                    type="button"
                    className="uw-forge-btn-secondary"
                    style={btnSecondary}
                    onClick={() => void store.openFolderDialog()}
                  >
                    Mod klasörü aç
                  </button>
                </div>
              </div>
            ) : visible.length === 0 ? (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "flex-start",
                  gap: 10,
                  padding: "28px 16px",
                  color: "var(--muted)",
                  fontSize: 12.5,
                  lineHeight: 1.6,
                }}
              >
                <div>
                  {search.trim()
                    ? `“${search.trim()}” ile eşleşen kayıt yok. Yazımı kontrol edin ya da aramayı temizleyip tüm kayıtlara dönün.`
                    : "Bu tabloda kayıt bulunamadı. Kayıtlar decompile çıktısından okunur — kaynak yenilendiyse Yeniden dene ile liste güncellenir."}
                </div>
                {search.trim() ? (
                  <button
                    type="button"
                    className="uw-forge-btn-secondary"
                    style={btnSecondary}
                    onClick={() => setSearch("")}
                  >
                    Aramayı temizle
                  </button>
                ) : (
                  <button
                    type="button"
                    className="uw-forge-btn-secondary"
                    style={btnSecondary}
                    onClick={() => setReloadKey((k) => k + 1)}
                  >
                    Yeniden dene
                  </button>
                )}
              </div>
            ) : (
              visible.map((row) => {
                const summary = summarizeRecord(row);
                const isSel = row.id === selectedId;
                const showIdLine = summary.headline !== row.id;
                return (
                  <button
                    key={row.id}
                    ref={(el) => {
                      rowRefs.current.set(row.id, el);
                    }}
                    type="button"
                    className="uw-forge-record-row"
                    data-selected={isSel ? "true" : "false"}
                    onClick={() => setSelectedId(row.id)}
                    title={row.id}
                    style={{
                      display: "block",
                      width: "100%",
                      textAlign: "left",
                      background: "transparent",
                      border: "none",
                      borderBottom: "1px solid var(--border)",
                      padding: "8px 12px",
                      cursor: "pointer",
                      color: "var(--text)",
                    }}
                  >
                    <span
                      style={{
                        display: "block",
                        fontSize: 13,
                        fontWeight: 600,
                        color: "var(--text-strong)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {summary.headline}
                    </span>
                    {showIdLine && (
                      <span
                        className="mono"
                        style={{
                          display: "block",
                          fontSize: 10.5,
                          color: "var(--faint)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                          marginTop: 1,
                        }}
                      >
                        {row.id}
                      </span>
                    )}
                    {summary.detail && (
                      <span
                        style={{
                          display: "block",
                          fontSize: 11.5,
                          color: "var(--muted)",
                          marginTop: 2,
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {summary.detail}
                      </span>
                    )}
                  </button>
                );
              })
            )}
          </div>
        </section>

        {/* ── SAĞ: büyük detay alanı ──────────────────────────── */}
        <main
          aria-label="Kayıt detayı"
          style={{
            flex: "1 1 45%",
            minWidth: 280,
            display: "flex",
            flexDirection: "column",
            background: "var(--surface)",
            overflow: "hidden",
          }}
        >
          {selected ? (
            <>
              <div
                style={{
                  padding: "12px 16px 10px",
                  borderBottom: "1px solid var(--border)",
                  flexShrink: 0,
                }}
              >
                <div style={{ display: "flex", alignItems: "flex-start", gap: 10 }}>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div
                      className="mono"
                      title={selected.id}
                      style={{
                        fontSize: 17,
                        fontWeight: 600,
                        color: "var(--text-strong)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {selectedSummary && selectedSummary.headline !== selected.id
                        ? selectedSummary.headline
                        : selected.id}
                    </div>
                    {selectedSummary && selectedSummary.headline !== selected.id && (
                      <div
                        className="mono"
                        title={selected.id}
                        style={{
                          fontSize: 12,
                          color: "var(--muted)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                          marginTop: 2,
                        }}
                      >
                        {selected.id}
                      </div>
                    )}
                    <div style={{ fontSize: 11.5, color: "var(--muted)", marginTop: 3 }}>
                      {currentInfo ? `${currentInfo.title} · ` : ""}
                      <span className="mono">{effectiveTable ?? ""}</span>
                      {" · "}
                      {describeValueKind(selected.value)}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="uw-forge-btn-secondary"
                    aria-label="Panoya kopyala"
                    style={{ ...btnSecondary, width: 24, height: 24, padding: 0, justifyContent: "center", border: "none", background: "transparent", flexShrink: 0 }}
                    onClick={() => void copySelected()}
                    title="Kaydın kimliğini (id) panoya kopyalar"
                  >
                    <Copy size={14} />
                  </button>
                </div>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 7,
                    flexWrap: "wrap",
                    marginTop: 9,
                    fontSize: 11.5,
                    lineHeight: 1.5,
                    color: "var(--muted)",
                  }}
                >
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 5,
                      fontWeight: 500,
                      color: "var(--muted)",
                      whiteSpace: "nowrap",
                    }}
                  >
                    <Eye size={12} />
                    {isUwSource ? "Düzenlenebilir" : "Salt görüntüleme"}
                  </span>
                  <span>
                    {isUwSource
                      ? "Metin alanları aşağıdan düzenlenip .uw kaynağına kaydedilebilir."
                      : "Decompile kaynağı salt görüntülemedir; düzenleme UW projesi (.uw) açıldığında yapılır."}
                  </span>
                </div>
              </div>

              <div style={{ flex: 1, overflowY: "auto", minHeight: 0, padding: "12px 16px 16px" }}>
                {isUwSource && (
                  <div style={{ marginBottom: 18 }}>
                    <div
                      style={{
                        fontSize: 11,
                        fontWeight: 600,
                        textTransform: "uppercase",
                        letterSpacing: "0.04em",
                        color: "var(--faint)",
                        marginBottom: 8,
                      }}
                    >
                      Metin alanları (düzenlenebilir)
                    </div>
                    {selectedEditable.length === 0 ? (
                      <div style={{ fontSize: 12.5, color: "var(--muted)" }}>
                        Bu kayıtta düzenlenebilir metin alanı yok.
                      </div>
                    ) : (
                      selectedEditable.map((ef) => {
                        const key = `${ef.field}:${ef.tokenIndex}`;
                        const draft = drafts[key] ?? ef.text;
                        const duplicated = (editableFieldCounts.get(ef.field) ?? 0) > 1;
                        const dirty = draft !== ef.text;
                        const disabled = duplicated || saveBusyKey !== null || !dirty;
                        return (
                          <div
                            key={key}
                            style={{
                              marginBottom: 14,
                            }}
                          >
                            <div
                              className="mono"
                              style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", marginBottom: 6 }}
                            >
                              {ef.field}
                            </div>
                            <textarea
                              value={draft}
                              disabled={duplicated}
                              onChange={(e) =>
                                setDrafts((d) => ({ ...d, [key]: e.target.value }))
                              }
                              rows={draft.length > 160 ? 5 : draft.length > 70 || draft.includes("\n") ? 3 : 2}
                              aria-label={`${ef.field} alanı`}
                              spellCheck={false}
                              style={{
                                ...inputStyle,
                                width: "100%",
                                resize: "vertical",
                                fontSize: 13,
                                lineHeight: 1.5,
                              }}
                            />
                            {duplicated && (
                              <div style={{ fontSize: 11.5, color: "var(--warning)", marginTop: 6 }}>
                                Bu alan bu kayıtta birden çok kez geçiyor — yanlışını değiştirme riskiyle yazma kapatıldı.
                              </div>
                            )}
                            <div
                              style={{
                                display: "flex",
                                alignItems: "center",
                                gap: 8,
                                justifyContent: "flex-end",
                                marginTop: 8,
                              }}
                            >
                              <button
                                type="button"
                                className="uw-forge-btn-secondary"
                                aria-label={saveBusyKey === key ? "Kaydediliyor" : "Kaydet"}
                                title={saveBusyKey === key ? "Kaydediliyor…" : "Kaydet"}
                                disabled={disabled}
                                onClick={() => void saveEditableField(ef)}
                                style={{
                                  ...btnSecondary,
                                  width: 26,
                                  height: 26,
                                  padding: 0,
                                  justifyContent: "center",
                                  ...(disabled
                                    ? { opacity: 0.55, cursor: "default" }
                                    : { background: "var(--accent)", borderColor: "var(--accent)", color: "#fff" }),
                                }}
                              >
                                {saveBusyKey === key ? "…" : "✓"}
                              </button>
                            </div>
                            {saveMsg[key] && (
                              <div style={{ fontSize: 12, color: "var(--success)", marginTop: 6, overflowWrap: "anywhere" }}>
                                {saveMsg[key]}
                              </div>
                            )}
                            {saveErr[key] && (
                              <div style={{ fontSize: 12, color: "var(--error)", marginTop: 6, overflowWrap: "anywhere" }}>
                                Kaydedilemedi: {saveErr[key]}
                              </div>
                            )}
                          </div>
                        );
                      })
                    )}
                  </div>
                )}
                {typedRecord ? (
                  <div>
                    {typedRecord.fields.map((f) => (
                      <div
                        key={f.name}
                        style={{
                          display: "flex",
                          gap: 14,
                          alignItems: "flex-start",
                          padding: "7px 0",
                          borderBottom: "1px solid var(--border)",
                        }}
                      >
                        <div style={{ flex: "0 0 190px", minWidth: 0 }}>
                          <div style={{ fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)" }}>
                            {humanizeKey(f.name)}
                          </div>
                          <div
                            className="mono"
                            title={`${f.name} · ${f.ty}${f.written ? " · yazılan" : " · kalıtım"}`}
                            style={{
                              fontSize: 10.5,
                              color: f.written ? "var(--accent)" : "var(--faint)",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {f.name} · {f.ty}
                          </div>
                        </div>
                        <div style={{ flex: 1, minWidth: 0 }}>
                          <TypedFieldValue field={f} />
                        </div>
                      </div>
                    ))}
                  </div>
                ) : (
                  <ValueView value={selected.value} depth={0} />
                )}

                <details style={{ marginTop: 18 }}>
                  <summary
                    style={{
                      cursor: "pointer",
                      fontSize: 12,
                      fontWeight: 600,
                      color: "var(--muted)",
                      padding: "6px 0",
                    }}
                  >
                    Ham veriyi göster
                    <span style={{ fontWeight: 400, color: "var(--faint)", marginLeft: 6 }}>
                      (teknik görünüm)
                    </span>
                  </summary>
                  <pre
                    className="mono"
                    style={{
                      margin: "6px 0 0",
                      padding: "10px 12px",
                      fontSize: 12,
                      lineHeight: 1.55,
                      color: "var(--text)",
                      background: "var(--bg)",
                      border: "1px solid var(--border)",
                      borderRadius: 4,
                      overflowX: "auto",
                    }}
                  >
                    {prettyJson(selected.value)}
                  </pre>
                </details>
              </div>
            </>
          ) : (
            <div
              style={{
                flex: 1,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: 10,
                padding: 32,
                textAlign: "center",
              }}
            >
              <Anvil size={40} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
              <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>
                {displayLoading ? "Kayıtlar yükleniyor…" : "Bir kayıt seçin"}
              </div>
              <p
                style={{
                  margin: 0,
                  maxWidth: 420,
                  fontSize: 12.5,
                  lineHeight: 1.6,
                  color: "var(--muted)",
                }}
              >
                {displayLoading
                  ? "Birazdan kayıtlar ortadaki listede görünecek; bir kayda tıklayınca içeriği burada büyük ve okunaklı açılacak."
                  : displayError
                    ? "Soldaki listede bir sorun çıktı. Ortadaki Yeniden dene düğmesiyle tekrar deneyebilirsiniz."
                    : "Ortadaki listeden bir kayda tıklayın — içeriği burada büyük ve okunaklı açılacak. Yukarı / aşağı ok tuşlarıyla da gezebilirsiniz."}
              </p>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
