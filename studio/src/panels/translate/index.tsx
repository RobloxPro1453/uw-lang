// Çeviri — kayıt metinleri, 3 adımlı sade akışla :
// 1) soldan tablo seç, 2) ortada kaydı bul, 3) sağda metinleri gör/kopyala.
// Satırlarda ham token listesi yerine insan metni önizlemesi gösterilir;
// ham veri yalnız katlanmış "Ham veriyi göster" bölümünde. UW kaynağında
// (.uw dosyaları) Kaydet değişikliği kaynağına yazar; decompile kaynağı salt
// görüntülemedir.

import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, Copy, Languages, Loader2, Search, X } from "lucide-react";
import { api, inTauri, type RecordRow } from "../../api";
import { useStudio } from "../../store";

const ROW_CAP = 300;

// ---------------------------------------------------------------------------
// İnsan metni çıkarımı. Kayıt değeri genelde token dizisidir
// (örn. ["name", "\"Aslan Yürek\"", "level", "25"] ya da menü/diyalog
// tokenları: ["option", "look_like_town", "\"Test: ...\"", "party.x.icon", "="]).
// Çevrilecek metin = tırnaklı dizeler + cümle gibi (boşluklu) dizeler +
// bilinen ad alanlarındaki tek sözcükler. Tanımlayıcı/yol/sembol tokenlar elenir.
// ---------------------------------------------------------------------------

interface HumanField {
  text: string;
  label: string;
  /** Ham alan adı (token'ın özgün hâli, örn. "name"); yazma çapası. Yoksa yazılamaz. */
  field: string | null;
}

const NAME_KEYS = new Set([
  "name", "title", "label", "text", "message", "value", "string",
  "description", "desc", "tooltip", "dialog", "dialogue",
]);

function hintToLabel(hint: string | null): string | null {
  if (!hint) return null;
  if (hint === "name" || hint === "title" || hint === "label") return "Ad";
  if (hint === "description" || hint === "desc" || hint === "tooltip") return "Açıklama";
  if (hint === "text" || hint === "message" || hint === "value" || hint === "string" || hint === "dialog" || hint === "dialogue") return "Metin";
  return null;
}

function cleanToken(raw: string): { text: string; quoted: boolean } {
  const t = raw.trim();
  if (t.length >= 2 && t.startsWith('"') && t.endsWith('"')) {
    const inner = t.slice(1, -1).replace(/\\(.)/g, (_m, c: string) => {
      if (c === "n") return "\n";
      if (c === "t") return "\t";
      return c;
    });
    return { text: inner.trim(), quoted: true };
  }
  return { text: t, quoted: false };
}

/** Tek sözcüklü ama tanımlayıcı gibi duran token (snake_case, yol, noktalı yol, sembol). */
function looksLikeIdentifier(text: string): boolean {
  return /[_./\\=()]/.test(text) || /^[A-Z][A-Z0-9_]*$/.test(text);
}

/** Yeni metni .uw dizesi olarak tırnakla (backend'deki write_str ile aynı kaçışlar). */
function escapeUwLiteral(text: string): string {
  const normalized = text.replace(/\r\n|\r/g, "\n");
  return `"${normalized.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n")}"`;
}

/**
 * Kayıt değerinde `<field>` alanının ilk dizecik token'ını yeni metinle
 * değiştirir (yerel önizleme yenilemesi için). Eşleşme yoksa değeri aynen döner.
 */
function replaceFieldToken(value: unknown, field: string, origText: string, newText: string): unknown {
  if (Array.isArray(value)) {
    for (let i = 0; i + 1 < value.length; i++) {
      const tok = value[i];
      const next = value[i + 1];
      if (
        typeof tok === "string" &&
        tok.trim() === field &&
        typeof next === "string" &&
        cleanToken(next).text === origText
      ) {
        const copy = [...value];
        copy[i + 1] = escapeUwLiteral(newText);
        return copy;
      }
    }
    return value;
  }
  if (value !== null && typeof value === "object") {
    const obj = value as Record<string, unknown>;
    const cur = obj[field];
    if (typeof cur === "string" && cleanToken(cur).text === origText) {
      return { ...obj, [field]: escapeUwLiteral(newText) };
    }
  }
  return value;
}

interface Candidate {
  text: string;
  hint: string | null;
  field: string | null;
}

function extractHumanFields(value: unknown): HumanField[] {
  const found: Candidate[] = [];
  let budget = 300;

  const consider = (raw: string, hint: string | null, field: string | null, force = false) => {
    if (found.length >= 100) return;
    const { text, quoted } = cleanToken(raw);
    if (text.length === 0) return;
    if (!/\p{L}/u.test(text)) return;
    if (/\s/.test(text)) {
      found.push({ text, hint, field });
      return;
    }
    // Tırnaklı metin kimlik denetiminden ÖNCE kabul edilir: "Continue...",
    // "EXIT", "OK" gibi değerler nokta/büyük-harf yüzünden eleniyordu.
    // Kısa metin de tırnaklıysa (ya da anlamlı alan adıyla geliyorsa) yaşar.
    if (quoted || (hint !== null && NAME_KEYS.has(hint))) {
      found.push({ text, hint, field });
      return;
    }
    if (force) {
      found.push({ text, hint, field });
      return;
    }
    if (text.length <= 3) return;
    if (looksLikeIdentifier(text)) return;
  };

  const walk = (v: unknown, hint: string | null, depth: number, isRootString: boolean) => {
    if (budget-- <= 0 || found.length >= 100 || depth > 6) return;
    if (typeof v === "string") {
      consider(v, hint, null, isRootString);
      return;
    }
    if (Array.isArray(v)) {
      let pending: string | null = null;
      for (const el of v) {
        if (budget-- <= 0 || found.length >= 100) return;
        if (typeof el === "string" && /^[A-Za-z_][A-Za-z0-9_-]*$/.test(el.trim())) {
          // Alan adı / anahtar sözcük (name, option, level…) sonraki metne etiket olur.
          pending = el.trim();
          continue;
        }
        const h = pending;
        pending = null;
        if (typeof el === "string") consider(el, h?.toLowerCase() ?? null, h);
        else walk(el, h?.toLowerCase() ?? null, depth + 1, false);
      }
      return;
    }
    if (v !== null && typeof v === "object") {
      for (const [k, val] of Object.entries(v as Record<string, unknown>)) {
        if (budget-- <= 0 || found.length >= 100) return;
        const key = k.toLowerCase();
        if (typeof val === "string") consider(val, key, k);
        else walk(val, key, depth + 1, false);
      }
    }
  };

  walk(value, null, 0, typeof value === "string");

  // Aynı metin tekrarı (diyalogda iki kez geçen satır vb.) tek alan olarak gösterilir.
  const seen = new Set<string>();
  const fields: HumanField[] = [];
  let metinNo = 0;
  for (const c of found) {
    if (seen.has(c.text)) continue;
    seen.add(c.text);
    const idx = fields.length;
    const hintLabel = hintToLabel(c.hint);
    let label: string;
    if (hintLabel === "Ad" || hintLabel === "Açıklama") {
      label = hintLabel;
    } else if (idx === 0 && c.text.length <= 60) {
      label = "Ad";
    } else if (c.text.length > 80) {
      label = "Açıklama / Metin";
    } else {
      metinNo += 1;
      label = `Metin ${metinNo}`;
    }
    fields.push({ text: c.text, label, field: c.field });
  }
  return fields;
}

function previewOf(fields: HumanField[]): string {
  if (fields.length === 0) return "";
  const joined = fields.slice(0, 2).map((f) => f.text.replace(/\s+/g, " ")).join(" · ");
  return fields.length > 2 ? `${joined} …` : joined;
}

function isEmptyRecord(value: unknown): boolean {
  return extractHumanFields(value).length === 0;
}

function prettyValue(value: unknown): string {
  try {
    return JSON.stringify(value, null, 2) ?? "";
  } catch {
    return String(value);
  }
}

function StatusChip({ empty }: { empty: boolean }) {
  return (
    <span
      style={{
        fontSize: 11,
        fontWeight: 500,
        color: empty ? "var(--warning)" : "var(--faint)",
        whiteSpace: "nowrap",
        flexShrink: 0,
      }}
    >
      {empty ? "boş" : "metin var"}
    </span>
  );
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

const NATIVE_HINT =
  "İpucu: Native tabloları için oyunun Native/ModuleSystem klasörünü (kökte .txt dosyaları olan) açın; strings decompile çıktısıyla görünür. UW projesi açarsanız strings doğrudan .uw kaynaklarından okunur.";

const copyBtnStyle: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 28,
  padding: "0 11px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  flexShrink: 0,
};

/** Sürüklenebilir sütun ayırıcı (7px şerit; varsayılan imleçle). */
function ColSplitter(props: {
  which: "w1" | "w3";
  w1: number;
  w3: number;
  onDrag: (w1: number, w3: number) => void;
}) {
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      title="Sürükle: sütun genişliği"
      onPointerDown={(e) => {
        e.preventDefault();
        const startX = e.clientX;
        const baseW1 = props.w1;
        const baseW3 = props.w3;
        const which = props.which;
        const move = (ev: PointerEvent) => {
          const dx = ev.clientX - startX;
          props.onDrag(
            which === "w1" ? baseW1 + dx : baseW1,
            // Sağ ayırıcı: sağa sürüklemek sağ sütunu DARALTIR.
            which === "w3" ? baseW3 - dx : baseW3,
          );
        };
        const up = () => {
          window.removeEventListener("pointermove", move);
          window.removeEventListener("pointerup", up);
          document.body.style.cursor = "";
          document.body.style.userSelect = "";
        };
        document.body.style.cursor = "col-resize";
        document.body.style.userSelect = "none";
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
      }}
      style={{ width: 7, flexShrink: 0, cursor: "col-resize", touchAction: "none" }}
    />
  );
}

function SectionTitle({ text }: { text: string }) {
  return (
    <div
      style={{
        fontSize: 11,
        fontWeight: 600,
        letterSpacing: "0.06em",
        textTransform: "uppercase",
        color: "var(--muted)",
        padding: "8px 10px 6px",
        flexShrink: 0,
      }}
    >
      {text}
    </div>
  );
}

function TranslateEmptyState(props: {
  title: string;
  message: string;
  path?: string | null;
  showDecompile: boolean;
  showRetry: boolean;
  /** Varsayılan true; tarayıcı modunda klasör seçimi çalışmadığından gizlenir (Forge deseni, W7-41). */
  showOpenFolder?: boolean;
  onOpenFolder: () => void;
  onDecompile: () => void;
  onRetry: () => void;
}) {
  const primaryStyle: React.CSSProperties = {
    display: "inline-flex",
    alignItems: "center",
    gap: 6,
    height: 34,
    padding: "0 16px",
    borderRadius: 4,
    border: "1px solid var(--accent)",
    background: "var(--accent)",
    color: "#fff",
    fontWeight: 600,
    fontSize: 13,
  };
  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
        background: "var(--bg)",
        color: "var(--text)",
      }}
    >
      <div
        style={{
          maxWidth: 460,
          textAlign: "center",
          background: "var(--surface)",
          border: "1px solid var(--border)",
          borderRadius: 6,
          padding: "28px 24px",
          boxShadow: "0 4px 20px var(--shadow)",
        }}
      >
        <Languages size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
        <div style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
          {props.title}
        </div>
        <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 10, overflowWrap: "anywhere" }}>
          {props.message}
        </div>
        {props.path && (
          <div
            className="mono"
            title={props.path}
            style={{
              fontSize: 11,
              color: "var(--faint)",
              marginBottom: 12,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {props.path}
          </div>
        )}
        <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap", marginBottom: 12 }}>
          {props.showDecompile && (
            <button type="button" onClick={props.onDecompile} style={primaryStyle}>
              Decompile et
            </button>
          )}
          {props.showOpenFolder !== false && (
            <button
              type="button"
              onClick={props.onOpenFolder}
              style={props.showDecompile ? copyBtnStyle : primaryStyle}
            >
              Mod klasörü aç
            </button>
          )}
          {props.showRetry && (
            <button type="button" onClick={props.onRetry} style={copyBtnStyle}>
              Yeniden dene
            </button>
          )}
        </div>
        <div style={{ fontSize: 11.5, color: "var(--faint)", lineHeight: 1.55 }}>{NATIVE_HINT}</div>
      </div>
    </div>
  );
}

export default function TranslatePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const rawParamTable = (props.params as { table?: unknown } | undefined)?.table;
  const paramTable = typeof rawParamTable === "string" && rawParamTable.length > 0 ? rawParamTable : null;

  const workspace = store.workspace;
  const sourceKey = mod ? `mod:${mod.folder}` : workspace ? `uw:${workspace}` : "none";
  const isUwSource = !mod && workspace !== null;

  const [selectedTable, setSelectedTable] = useState<string | null>(null);
  const [records, setRecords] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [copiedKind, setCopiedKind] = useState<"id" | "text" | null>(null);
  const [copiedField, setCopiedField] = useState<number | null>(null);
  // Düzenleme taslakları: alan indeksi -> yazılmakta olan metin.
  const [drafts, setDrafts] = useState<Record<number, string>>({});
  const [saveBusy, setSaveBusy] = useState<number | null>(null);
  const [saveMsg, setSaveMsg] = useState<Record<number, string>>({});
  const [saveErr, setSaveErr] = useState<Record<number, string>>({});
  const [showIntro, setShowIntro] = useState(false);
  // Sütun genişlikleri (sürüklenebilir, localStorage'da hatırlanır).
  const [colWidths, setColWidths] = useState<{ w1: number; w3: number }>(() => {
    try {
      const raw = window.localStorage.getItem("uw-translate-cols-v1");
      if (raw) {
        const parsed = JSON.parse(raw) as { w1?: unknown; w3?: unknown };
        const w1 = typeof parsed.w1 === "number" && Number.isFinite(parsed.w1) ? parsed.w1 : 205;
        const w3 = typeof parsed.w3 === "number" && Number.isFinite(parsed.w3) ? parsed.w3 : 470;
        return {
          w1: Math.min(420, Math.max(150, w1)),
          w3: Math.min(640, Math.max(270, w3)),
        };
      }
    } catch {
      /* bozuk kayıt yok sayılır */
    }
    return { w1: 205, w3: 470 };
  });
  useEffect(() => {
    try {
      window.localStorage.setItem("uw-translate-cols-v1", JSON.stringify(colWidths));
    } catch {
      /* kota reddi: genişlikler bu oturumda bellekten sürer */
    }
  }, [colWidths]);
  const copiedTimer = useRef<number | undefined>(undefined);
  const recordsSeqRef = useRef(0);
  const projSeqRef = useRef(0);
  const sourceKeyRef = useRef(sourceKey);
  sourceKeyRef.current = sourceKey;
  const saveBusyRef = useRef<string | null>(null);
  // UW-project fallback (mod yokken): .uw kaynaklarından kayıtlar.
  const [projData, setProjData] = useState<Record<string, RecordRow[]> | null>(null);
  const [projLoading, setProjLoading] = useState(false);
  const [projError, setProjError] = useState<string | null>(null);
  const [projWarnings, setProjWarnings] = useState<string[]>([]);
  const [hasTxt, setHasTxt] = useState<boolean | null>(null);
  const [hasUw, setHasUw] = useState<boolean | null>(null);
  // Kökte değil alt klasörde .txt var mı? Yalnız dürüst kopya için; düğme ölçütü değil (aşağıdaki nota bakın).
  const [hasNestedTxt, setHasNestedTxt] = useState(false);

  useEffect(() => {
    return () => window.clearTimeout(copiedTimer.current);
  }, []);

  // Kaynak (mod/uw klasörü) değişince seçim/arama sıfırlanır.
  useEffect(() => {
    setSelectedTable(null);
    setQuery("");
    setSelectedKey(null);
    setCopiedKind(null);
    setCopiedField(null);
    setDrafts({});
    setSaveBusy(null);
    setSaveMsg({});
    setSaveErr({});
  }, [sourceKey]);

  // Kayıt değişince yarım taslaklar ve kaydetme notları sıfırlanır.
  useEffect(() => {
    setDrafts({});
    setSaveBusy(null);
    setSaveMsg({});
    setSaveErr({});
  }, [selectedKey]);

  const tableEntries = useMemo<Array<[string, number]>>(() => {
    if (mod) {
      return Object.entries(mod.tables)
        .filter(([, t]) => t && t.records.length > 0)
        .map(([name, t]) => [name, t.records.length] as [string, number]);
    }
    if (projData) {
      return Object.entries(projData)
        .filter(([, rs]) => rs.length > 0)
        .map(([name, rs]) => [name, rs.length] as [string, number]);
    }
    return [];
  }, [mod, projData]);

  const tableNames = useMemo(() => tableEntries.map(([n]) => n), [tableEntries]);

  const effectiveTable: string | null =
    selectedTable !== null && tableNames.includes(selectedTable)
      ? selectedTable
      : paramTable !== null && tableNames.includes(paramTable)
        ? paramTable
        : tableNames.includes("strings")
          ? "strings"
          : (tableNames[0] ?? null);

  // UW kaynağında her tablonun boş-metin sayısı kayıtlar zaten elde olduğundan
  // hesaplanabilir (sol ray noktası için). Mod kaynağında yalnız seçili tablo
  // bilinir; diğerleri bilinmiyor işaretlenir, uydurulmaz.
  const uwTableEmpty = useMemo(() => {
    const m = new Map<string, number>();
    if (mod || !projData) return m;
    for (const [name, rows] of Object.entries(projData)) {
      let empty = 0;
      for (const r of rows) {
        if (isEmptyRecord(r.value)) empty += 1;
      }
      m.set(name, empty);
    }
    return m;
  }, [mod, projData]);

  // Workspace kökünde .txt / .uw var mı? (boş-durum düğmeleri için tek yoklama)
  // W7-29 K3 kararı: hasTxt bilerek yalnız kökteki .txt'yi sayar. Kanıt: `runDecompile`,
  // `uw decompile <workspace>` çağırır; backend (uw_cli decompile.rs: EXPECTED_FILES +
  // TxtMod::load) yalnız kökteki strings.txt/variables.txt/... ve kökteki
  // item_kinds<N>.txt dosyalarını okur, alt klasörleri taramaz. Alt klasördeki .txt'ye
  // düğme göstermek köke çalışan boş bir decompile demek olurdu. Bu yüzden düğme ölçütü
  // değişmez; hasNestedTxt yalnız dürüst kopyada ("alt klasörü kök olarak açın") kullanılır.
  // Spec (backend ileride): decompile alt klasörlerdeki bilinen tablo .txt'lerini de
  // bulacak şekilde genişlerse, hasTxt `rel` üzerinden herhangi derinlikteki .txt'yi
  // sayacak biçimde genişletilmeli ve bu not güncellenmelidir.
  useEffect(() => {
    if (!workspace || !inTauri) {
      setHasTxt(false);
      setHasUw(false);
      setHasNestedTxt(false);
      return;
    }
    let cancelled = false;
    setHasTxt(null);
    setHasUw(null);
    setHasNestedTxt(false);
    api
      .listFiles(workspace)
      .then((list) => {
        if (cancelled) return;
        const arr = Array.isArray(list?.entries) ? list.entries : [];
        const extOf = (name: string, ext: string) =>
          (ext || name.split(".").pop() || "").toLowerCase().replace(/^\./, "");
        const isTxtFile = (e: (typeof arr)[number]) =>
          e.kind === "file" && extOf(e.name, e.ext) === "txt";
        const isTopLevel = (rel: string) =>
          !rel.replace(/\\/g, "/").replace(/\/$/, "").includes("/");
        setHasTxt(arr.some((e) => isTxtFile(e) && isTopLevel(e.rel || e.name)));
        setHasNestedTxt(arr.some((e) => isTxtFile(e) && !isTopLevel(e.rel || e.name)));
        setHasUw(arr.some((e) => e.kind === "file" && extOf(e.name, e.ext) === "uw"));
      })
      .catch(() => {
        if (!cancelled) {
          setHasTxt(false);
          setHasUw(false);
          setHasNestedTxt(false);
        }
      });
    return () => {
      cancelled = true;
    };
    // reloadNonce dahil: boş-durumdaki "Yeniden dene" hasTxt/hasUw yoklamasını da tazeler.
  }, [workspace, reloadNonce]);

  // UW projesi yolu: decompile çıktısı yoksa kayıtları .uw kaynaklarından al.
  useEffect(() => {
    if (mod || !workspace) {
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
  }, [mod, workspace, reloadNonce]);

  // Decompile kaynağı: tablo değişince kayıtları yeniden çek; geç yanıtlar iptal edilir.
  useEffect(() => {
    if (!mod) return;
    if (!inTauri || !effectiveTable) {
      setRecords([]);
      setLoading(false);
      setLoadError(null);
      setSelectedKey(null);
      return;
    }
    let cancelled = false;
    const seq = ++recordsSeqRef.current;
    setLoading(true);
    setLoadError(null);
    setRecords([]);
    setSelectedKey(null);
    api
      .listRecords(effectiveTable, mod?.folder)
      .then((rows) => {
        if (!cancelled && seq === recordsSeqRef.current)
          setRecords(Array.isArray(rows) ? rows : []);
      })
      .catch((e: unknown) => {
        if (!cancelled && seq === recordsSeqRef.current) setLoadError(String(e));
      })
      .finally(() => {
        if (!cancelled && seq === recordsSeqRef.current) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [mod, effectiveTable, reloadNonce]);

  // UW kaynağı: satırlar tablodan yerel türetilir. Seçim korunur:
  // kayıt sonrası projData değişimi seçimi düşürmesin (taslaklar da öylece yaşar);
  // seçim yalnız kayıt artık yoksa düşer.
  useEffect(() => {
    if (mod) return;
    const nextRows = effectiveTable && projData ? (projData[effectiveTable] ?? []) : [];
    setRecords(nextRows);
    setLoadError(null);
    setSelectedKey((prev) =>
      prev && nextRows.some((r, i) => `${i}:${r.id}` === prev) ? prev : null,
    );
  }, [mod, effectiveTable, projData]);

  // İnsan metinleri/arama indeksi kayıt yüklenince bir kez hesaplanır.
  const indexed = useMemo(() => {
    return records.map((row, idx) => {
      const fields = extractHumanFields(row.value);
      return {
        row,
        idx,
        key: `${idx}:${row.id}`,
        fields,
        preview: previewOf(fields),
        empty: fields.length === 0,
        hay: `${row.id.toLowerCase()}\n${fields.map((f) => f.text).join("\n").slice(0, 2000).toLowerCase()}`,
      };
    });
  }, [records]);

  type IndexedRow = (typeof indexed)[number];

  const indexedByKey = useMemo(() => {
    const m = new Map<string, IndexedRow>();
    for (const e of indexed) m.set(e.key, e);
    return m;
  }, [indexed]);

  const selectedEntry = selectedKey !== null ? (indexedByKey.get(selectedKey) ?? null) : null;
  const selectedRow = selectedEntry?.row ?? null;
  const selectedFields = selectedEntry?.fields ?? [];
  const selectedAllText = selectedFields.map((f) => f.text).join("\n\n");

  const stats = useMemo(() => {
    let empty = 0;
    for (const e of indexed) {
      if (e.empty) empty += 1;
    }
    return { total: indexed.length, empty };
  }, [indexed]);

  const filteredIndexed = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    if (!q) return indexed;
    return indexed.filter((e) => e.hay.includes(q));
  }, [indexed, deferredQuery]);

  const filtered = filteredIndexed;
  const visibleIndexed = filteredIndexed.slice(0, ROW_CAP);
  const displayLoading = mod ? loading : projLoading;

  const scheduleCopiedReset = useCallback(() => {
    window.clearTimeout(copiedTimer.current);
    copiedTimer.current = window.setTimeout(() => {
      setCopiedKind(null);
      setCopiedField(null);
    }, 1500);
  }, []);

  const copyToClipboard = useCallback(
    async (kind: "id" | "text", text: string, id: string) => {
      const ok = await copyTextToClipboard(text);
      if (ok) {
        setCopiedKind(kind);
        setCopiedField(null);
        store.pushConsole(`Panoya kopyalandı: ${id}`);
        scheduleCopiedReset();
      } else {
        store.pushConsole(
          `Panoya kopyalanamadı: ${id} — metni detaydan elle seçip kopyalayın.`,
        );
      }
    },
    [store, scheduleCopiedReset],
  );

  const copyField = useCallback(
    async (fieldIdx: number, text: string, id: string) => {
      const ok = await copyTextToClipboard(text);
      if (ok) {
        setCopiedField(fieldIdx);
        setCopiedKind(null);
        store.pushConsole(`Panoya kopyalandı: ${id}`);
        scheduleCopiedReset();
      } else {
        store.pushConsole(
          `Panoya kopyalanamadı: ${id} — metni detaydan elle seçip kopyalayın.`,
        );
      }
    },
    [store, scheduleCopiedReset],
  );

  const saveField = useCallback(
    async (idx: number) => {
      const entry = selectedEntry;
      const f = entry?.fields[idx];
      if (!entry || !f || f.field === null || !workspace || !effectiveTable || !isUwSource) return;
      // Aynı anda tek kayıt: arka arkaya iki save_record_text çağrısı aynı
      // dosyayı oku-değiştir-yaz yarışına sokar (son yazan kazanır).
      if (saveBusyRef.current !== null) return;
      const sourceAtStart = sourceKey;
      const busyId = `${sourceKey}:${entry.key}:${idx}`;
      saveBusyRef.current = busyId;
      const draft = drafts[idx] ?? f.text;
      setSaveBusy(idx);
      setSaveErr((m) => {
        const next = { ...m };
        delete next[idx];
        return next;
      });
      setSaveMsg((m) => {
        const next = { ...m };
        delete next[idx];
        return next;
      });
      try {
        const path = await api.saveRecordText(workspace, effectiveTable, entry.row.id, f.field, draft);
        // Tamamlanma yalnız başlatan kaynağa uygulanır: bu arada başka
        // projeye geçildiyse onun verisi/taslakları eski kayıtla ezilemez.
        const stillMine = sourceKeyRef.current === sourceAtStart;
        if (!stillMine) {
          store.pushConsole(`Kaydedildi (önceki proje): ${entry.row.id} · ${f.field} alanı (${path})`);
          return;
        }
        // Ön izleme, kaydedilen değerle yerel olarak yenilenir (seçim korunur).
        setProjData((prev) => {
          if (!prev) return prev;
          const rows = prev[effectiveTable];
          if (!rows) return prev;
          const rowAt = rows[entry.idx];
          if (!rowAt || rowAt.id !== entry.row.id) return prev;
          const updated = replaceFieldToken(rowAt.value, f.field as string, f.text, draft);
          if (updated === rowAt.value) return prev;
          const nextRows = [...rows];
          nextRows[entry.idx] = { ...rowAt, value: updated };
          return { ...prev, [effectiveTable]: nextRows };
        });
        // Taslak temizliği yalnız hâlâ kayıt anındaki taslaksa yapılır:
        // uçuş sırasında seçim değişip aynı alan indeksine yeni taslak
        // yazıldıysa onu silme.
        setDrafts((d) => {
          if (d[idx] !== draft) return d;
          const next = { ...d };
          delete next[idx];
          return next;
        });
        setSaveMsg((m) => ({ ...m, [idx]: `Kaydedildi: ${path}` }));
        store.pushConsole(`Kaydedildi: ${entry.row.id} · ${f.field} alanı (${path})`);
      } catch (e) {
        if (sourceKeyRef.current === sourceAtStart) {
          setSaveErr((m) => ({ ...m, [idx]: String(e) }));
        }
      } finally {
        if (saveBusyRef.current === busyId) {
          saveBusyRef.current = null;
          setSaveBusy(null);
        }
      }
    },
    [selectedEntry, drafts, workspace, effectiveTable, isUwSource, store, sourceKey],
  );

  const changeTable = useCallback((table: string) => {
    setSelectedTable(table);
    setQuery("");
    setSelectedKey(null);
    setCopiedKind(null);
    setCopiedField(null);
  }, []);

  const emptyStateProps = {
    path: mod?.folder ?? workspace,
    showDecompile: hasTxt === true && workspace !== null,
    onOpenFolder: () => void store.openFolderDialog(),
    onDecompile: () => void store.runDecompile(),
    onRetry: () => setReloadNonce((n) => n + 1),
  };

  if (!inTauri) {
    return (
      <TranslateEmptyState
        title="Tarayıcı modu"
        message="Çeviri tablosu masaüstü uygulamasında açılır — kayıtlar tarayıcı modunda yüklenemez ve klasör seçimi de tarayıcıda çalışmaz; bu yüzden 'Mod klasörü aç' düğmesi burada gösterilmez."
        showRetry={false}
        {...emptyStateProps}
        showDecompile={false}
        showOpenFolder={false}
      />
    );
  }

  if (!mod && !workspace) {
    return (
      <TranslateEmptyState
        title="Çeviri"
        message="Önce bir proje/mod klasörü açın. UW projesi (.uw) açarsanız strings doğrudan kaynaklardan okunur; .txt modunda, kökte .txt dosyaları varsa Decompile et düğmesi decompile çıktısını hazırlar."
        showRetry={false}
        {...emptyStateProps}
      />
    );
  }

  if (isUwSource && projLoading && projData === null) {
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          gap: 8,
          padding: 24,
          background: "var(--bg)",
          color: "var(--muted)",
          fontSize: 13,
        }}
      >
        <style>{`@keyframes uw-tr-spin{to{transform:rotate(360deg)}}.uw-tr-spin{animation:uw-tr-spin 1s linear infinite}`}</style>
        <Loader2 className="uw-tr-spin" size={16} />
        UW proje kayıtları (.uw kaynakları) okunuyor…
      </div>
    );
  }

  if (tableEntries.length === 0) {
    const message = mod
      ? hasTxt === true
        ? "Açık modda kayıt içeren tablo görünmüyor. Kökte .txt dosyaları var; Decompile et ile decompile çıktısını yenileyebilirsiniz."
        : hasNestedTxt
          ? "Açık modda kayıt içeren tablo görünmüyor. .txt dosyaları yalnızca alt klasörlerde var; kökte .txt olmadığı için Decompile et düğmesi gösterilmez (uw decompile yalnızca kökteki module_*.txt dosyalarını okur). .txt'lerin bulunduğu alt klasörü mod klasörü olarak açarsanız düğme görünür."
          : "Açık modda kayıt içeren tablo görünmüyor. Kayıtları olan başka bir klasör açmayı deneyin."
      : projError
        ? `UW proje kayıtları (.uw kaynakları) okunamadı: ${projError}`
        : hasUw
          ? hasTxt === true
            ? "Bu UW projesinde strings/kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. Kökte .txt de var; Decompile et düğmesiyle decompile çıktısını hazırlayabilirsiniz."
            : hasNestedTxt
              ? "Bu UW projesinde strings/kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. .txt dosyaları yalnızca alt klasörlerde var; kökte .txt olmadığı için Decompile et düğmesi gösterilmez (uw decompile yalnızca kökteki module_*.txt dosyalarını okur). Gerekirse .txt'lerin bulunduğu alt klasörü açın ya da kaydınızı .uw dosyalarına ekleyin; Yeniden dene ile tekrar okuyabilirsiniz."
              : "Bu UW projesinde strings/kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. Kaydınız .uw dosyalarına eklendikçe burada görünür; Yeniden dene ile tekrar okuyabilirsiniz."
          : hasTxt === true
            ? "Bu klasörde UW kaydı bulunamadı. Kökte .txt modundaysanız Decompile et düğmesiyle başlayın; UW projesi açarsanız strings doğrudan .uw kaynaklarından okunur."
            : hasNestedTxt
              ? "Bu klasörde UW kaydı bulunamadı. .txt dosyaları yalnızca alt klasörlerde var; kökte .txt olmadığı için Decompile et düğmesi gösterilmez (uw decompile yalnızca kökteki module_*.txt dosyalarını okur). .txt'lerin bulunduğu alt klasörü açarsanız düğme görünür; ya da Yeniden dene ile tekrar okuyabilirsiniz."
              : "Bu klasörde UW kaydı bulunamadı. .uw projesi açtıysanız strings burada görünür; kaydı olan bir klasör açın ya da Yeniden dene ile tekrar okuyun.";
    return (
      <TranslateEmptyState
        title="Çeviri"
        message={
          projWarnings.length > 0
            ? `${message}\n\nTarama uyarıları:\n${projWarnings.join("\n")}`
            : message
        }
        showRetry={isUwSource}
        {...emptyStateProps}
      />
    );
  }

  const sourceFolder = mod?.folder ?? workspace ?? "";
  const moduleName =
    sourceFolder.replace(/[\\/]+$/, "").split(/[\\/]/).filter(Boolean).pop() ?? "Projem";
  const sourceSentence = isUwSource
    ? "Kaynak: UW projesi (.uw dosyaları) — düzenlenebilir"
    : "Kaynak: açılan mod klasörü (decompile çıktısı) — salt okunur";
  const sourceHelp = isUwSource
    ? "Metinler, açık olan UW projesinin .uw dosyalarından okunur. Kaydet düğmesi değişikliği doğrudan .uw kaynağına yazar."
    : "Metinler, açılan mod klasöründeki decompile çıktısından okunur. Bu kaynak salt görüntülemedir; düzenleme UW projesi (.uw) açıldığında yapılır.";

  /** Sol ray noktası: bilinen boş-metin durumu renkli, bilinmeyen soluk. */
  const tableDot = (name: string): { color: string; title: string } => {
    const known = uwTableEmpty.get(name);
    if (known !== undefined) {
      return known > 0
        ? { color: "var(--warning)", title: `Boş metin var: ${known.toLocaleString("tr-TR")} kayıt` }
        : { color: "var(--success)", title: "Tüm kayıtlarda metin var" };
    }
    if (mod && name === effectiveTable && !displayLoading && records.length > 0) {
      return stats.empty > 0
        ? { color: "var(--warning)", title: `Boş metin var: ${stats.empty.toLocaleString("tr-TR")} kayıt` }
        : { color: "var(--success)", title: "Tüm kayıtlarda metin var" };
    }
    return { color: "var(--faint)", title: "Boş-metin durumu bu tablo seçilince görünür" };
  };

  const textareaRows = (text: string) => (text.length > 160 ? 5 : text.length > 70 || text.includes("\n") ? 3 : 2);

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
        color: "var(--text)",
        overflow: "hidden",
      }}
    >
      <style>{`
        @keyframes uw-tr-spin{to{transform:rotate(360deg)}}
        .uw-tr-spin{animation:uw-tr-spin 1s linear infinite}
        .uw-tr-row:not(.uw-tr-selected):hover{background:var(--surface-hover)}
        .uw-tr-tablebtn:not(.uw-tr-tablesel):hover{background:var(--surface-hover)}
      `}</style>

      {projWarnings.length > 0 && (
        <div
          role="status"
          style={{
            flexShrink: 0,
            padding: "6px 12px",
            borderBottom: "1px solid var(--border)",
            color: "var(--warning)",
            fontSize: 12,
            lineHeight: 1.5,
          }}
        >
          Tarama eksik olabilir — {projWarnings.join(" • ")}
        </div>
      )}

      {/* Breadcrumb + kaynak açıklaması */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 8,
          padding: "7px 10px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Languages size={15} style={{ color: "var(--muted)", flexShrink: 0 }} />
        <nav
          aria-label="Konum"
          style={{
            display: "flex",
            alignItems: "center",
            gap: 6,
            fontSize: 13,
            minWidth: 0,
            flexWrap: "wrap",
          }}
        >
          <span
            title={sourceFolder || undefined}
            style={{
              fontWeight: 600,
              color: "var(--text-strong)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              maxWidth: 220,
            }}
          >
            {moduleName}
          </span>
          <span style={{ color: "var(--faint)" }}>›</span>
          <span style={{ color: "var(--text)" }}>{effectiveTable ?? "Tablo seçilmedi"}</span>
          <span style={{ color: "var(--faint)" }}>›</span>
          <span
            className="mono"
            title={selectedRow?.id ?? undefined}
            style={{
              color: selectedRow ? "var(--text)" : "var(--faint)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              maxWidth: 260,
            }}
          >
            {selectedRow ? selectedRow.id : "Kayıt seçilmedi"}
          </span>
        </nav>
        <span style={{ flex: 1 }} />
        <span style={{ fontSize: 12, color: "var(--muted)", whiteSpace: "nowrap" }}>{sourceSentence}</span>
        <button
          type="button"
          aria-label="Kaynak hakkında bilgi"
          title={sourceHelp}
          onClick={() => setShowIntro((v) => !v)}
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            width: 18,
            height: 18,
            borderRadius: "50%",
            border: "1px solid var(--border-strong)",
            background: "var(--btn-secondary)",
            color: "var(--muted)",
            fontSize: 11,
            fontWeight: 700,
            flexShrink: 0,
            padding: 0,
          }}
        >
          ?
        </button>
      </div>

      {/* 3 adımlı giriş kartı (kapatılabilir; hatırlanmaz) */}
      {showIntro && (
        <div
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "flex-start",
            gap: 10,
            margin: "10px 10px 0",
            padding: "9px 12px",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 6,
          }}
        >
          <div style={{ flex: 1, minWidth: 0, fontSize: 12.5, lineHeight: 1.55, color: "var(--text)" }}>
            <strong style={{ color: "var(--text-strong)" }}>Çeviri nasıl yapılır?</strong>{" "}
            <strong style={{ color: "var(--accent)" }}>1.</strong> Soldan tablo seç.{" "}
            <strong style={{ color: "var(--accent)" }}>2.</strong> Ortada kaydı bul.{" "}
            <strong style={{ color: "var(--accent)" }}>3.</strong> Sağda metni gör/kopyala.
          </div>
          <button
            type="button"
            aria-label="Giriş kartını gizle"
            title="Gizle"
            onClick={() => setShowIntro(false)}
            style={{
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
              width: 22,
              height: 22,
              borderRadius: 2,
              border: "none",
              background: "transparent",
              color: "var(--muted)",
              flexShrink: 0,
              padding: 0,
            }}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {/* Üç sütun: tablo listesi / kayıt listesi / detay */}
      <div
        style={{
          flex: 1,
          minHeight: 0,
          display: "flex",
          overflowX: "auto",
        }}
      >
        {/* 1 · Tablo seç */}
        <div
          style={{
            width: colWidths.w1,
            flexShrink: 0,
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
            borderRight: "1px solid var(--border)",
          }}
        >
          <SectionTitle text="Tablo" />
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "0 6px 8px" }}>
            {tableEntries.map(([name, count]) => {
              const dot = tableDot(name);
              const isSel = name === effectiveTable;
              return (
                <button
                  key={name}
                  type="button"
                  onClick={() => changeTable(name)}
                  aria-pressed={isSel}
                  className={`uw-tr-tablebtn${isSel ? " uw-tr-tablesel" : ""}`}
                  title={`${name} — ${count.toLocaleString("tr-TR")} kayıt`}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 7,
                    width: "100%",
                    padding: "5px 8px",
                    borderRadius: 4,
                    border: "none",
                    background: isSel ? "var(--list-selected)" : "transparent",
                    color: isSel ? "var(--text-strong)" : "var(--text)",
                    fontSize: 12.5,
                    textAlign: "left",
                    cursor: "pointer",
                  }}
                >
                  <span
                    title={dot.title}
                    style={{
                      width: 8,
                      height: 8,
                      borderRadius: "50%",
                      background: dot.color,
                      flexShrink: 0,
                    }}
                  />
                  <span
                    style={{
                      flex: 1,
                      minWidth: 0,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      fontWeight: isSel ? 600 : 400,
                    }}
                  >
                    {name}
                  </span>
                  <span style={{ color: "var(--muted)", fontVariantNumeric: "tabular-nums", flexShrink: 0 }}>
                    {count.toLocaleString("tr-TR")}
                  </span>
                </button>
              );
            })}
          </div>
          <div style={{ flexShrink: 0, padding: "6px 10px", fontSize: 11, color: "var(--faint)", lineHeight: 1.45, borderTop: "1px solid var(--border)" }}>
            <span style={{ color: "var(--warning)" }}>●</span> boş metin var ·{" "}
            <span style={{ color: "var(--success)" }}>●</span> hepsinde metin var
          </div>
        </div>

        <ColSplitter
          which="w1"
          w1={colWidths.w1}
          w3={colWidths.w3}
          onDrag={(w1, w3) =>
            setColWidths({
              w1: Math.min(420, Math.max(150, w1)),
              w3: Math.min(640, Math.max(270, w3)),
            })
          }
        />

        {/* 2 · Kaydı bul */}
        <div
          style={{
            flex: "1 1 300px",
            minWidth: 230,
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
          }}
        >
          <div style={{ flexShrink: 0 }}>
            <SectionTitle text="Kayıt" />
            <div style={{ padding: "0 10px 6px" }}>
              <div style={{ position: "relative" }}>
                <Search
                  size={14}
                  style={{ position: "absolute", left: 8, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }}
                />
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Kimlik (id) veya metin ara…"
                  aria-label="Kimlik veya metin ara"
                  spellCheck={false}
                  style={{
                    width: "100%",
                    height: 28,
                    padding: "0 10px 0 28px",
                    borderRadius: 2,
                    border: "1px solid var(--input-border)",
                    background: "var(--input-bg)",
                    color: "var(--text)",
                    fontSize: 12,
                    outline: "none",
                  }}
                />
              </div>
            </div>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                flexWrap: "wrap",
                padding: "0 10px 8px",
                fontSize: 12,
                color: "var(--muted)",
              }}
            >
              <span>
                Toplam kayıt{" "}
                <strong style={{ color: "var(--text-strong)" }}>
                  {displayLoading ? "…" : stats.total.toLocaleString("tr-TR")}
                </strong>
                {" · "}Boş metin{" "}
                <strong style={{ color: stats.empty > 0 ? "var(--warning)" : "var(--text-strong)" }}>
                  {displayLoading ? "…" : stats.empty.toLocaleString("tr-TR")}
                </strong>
              </span>
            </div>
          </div>

          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", borderTop: "1px solid var(--border)" }}>
            {displayLoading && records.length === 0 ? (
              <div style={{ padding: 16, display: "flex", alignItems: "center", gap: 8, color: "var(--muted)", fontSize: 13 }}>
                <Loader2 className="uw-tr-spin" size={16} />
                Kayıtlar yükleniyor…
              </div>
            ) : loadError !== null ? (
              <div style={{ padding: 16 }}>
                <div style={{ color: "var(--error)", fontSize: 13, lineHeight: 1.5, marginBottom: 10 }}>
                  Kayıtlar yüklenemedi: {loadError}
                </div>
                <button type="button" onClick={() => setReloadNonce((n) => n + 1)} style={copyBtnStyle}>
                  Tekrar dene
                </button>
              </div>
            ) : records.length === 0 ? (
              <div style={{ padding: 16, fontSize: 13, color: "var(--muted)", lineHeight: 1.55 }}>
                Bu tabloda gösterilecek kayıt yok. Soldan başka bir tablo seçmeyi deneyin.
              </div>
            ) : filtered.length === 0 ? (
              <div style={{ padding: 16, fontSize: 13, color: "var(--muted)", lineHeight: 1.55 }}>
                Aramanızla eşleşen kayıt bulunamadı. Farklı bir kelime deneyin ya da aramayı temizleyin.{" "}
                <button
                  type="button"
                  onClick={() => setQuery("")}
                  style={{
                    border: "none",
                    background: "transparent",
                    color: "var(--link)",
                    fontSize: 13,
                    padding: 0,
                    cursor: "pointer",
                  }}
                >
                  Aramayı temizle
                </button>
              </div>
            ) : (
              <>
                {visibleIndexed.map((entry) => {
                  const row = entry.row;
                  const isSel = selectedKey === entry.key;
                  return (
                    <button
                      key={entry.key}
                      type="button"
                      onClick={() => {
                        setSelectedKey(entry.key);
                        setCopiedKind(null);
                        setCopiedField(null);
                      }}
                      aria-pressed={isSel}
                      className={`uw-tr-row${isSel ? " uw-tr-selected" : ""}`}
                      style={{
                        display: "block",
                        width: "100%",
                        textAlign: "left",
                        padding: "7px 10px",
                        border: "none",
                        borderBottom: "1px solid var(--border)",
                        background: isSel ? "var(--list-selected)" : "transparent",
                        color: "var(--text)",
                        cursor: "pointer",
                      }}
                    >
                      <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        <span
                          className="mono"
                          title={row.id}
                          style={{
                            fontSize: 11.5,
                            color: "var(--link)",
                            minWidth: 0,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                            flex: 1,
                          }}
                        >
                          {row.id}
                        </span>
                      </span>
                      <span
                        title={entry.fields.map((f) => f.text).join("\n") || undefined}
                        style={{
                          display: "block",
                          marginTop: 3,
                          fontSize: 12.5,
                          lineHeight: 1.4,
                          color: entry.empty ? "var(--faint)" : "var(--text)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                        }}
                      >
                        {entry.preview || "Bu kayıtta çevrilecek metin yok"}
                      </span>
                    </button>
                  );
                })}
                {filtered.length > ROW_CAP && (
                  <div style={{ padding: "7px 10px", fontSize: 12, color: "var(--muted)", fontStyle: "italic" }}>
                    İlk {ROW_CAP.toLocaleString("tr-TR")} kayıt gösteriliyor — listedeki {(filtered.length - ROW_CAP).toLocaleString("tr-TR")} kayıt için aramayı daraltın.
                  </div>
                )}
              </>
            )}
          </div>
        </div>

        <ColSplitter
          which="w3"
          w1={colWidths.w1}
          w3={colWidths.w3}
          onDrag={(w1, w3) =>
            setColWidths({
              w1: Math.min(420, Math.max(150, w1)),
              w3: Math.min(640, Math.max(270, w3)),
            })
          }
        />

        {/* 3 · Metni gör */}
        <div
          style={{
            flex: `0 1 ${colWidths.w3}px`,
            minWidth: 270,
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
            borderLeft: "1px solid var(--border)",
            background: "var(--surface)",
          }}
        >
          <SectionTitle text="Metin" />
          {!selectedRow ? (
            <div
              style={{
                flex: 1,
                display: "grid",
                placeItems: "center",
                padding: 24,
                fontSize: 12,
                color: "var(--faint)",
                textAlign: "center",
              }}
            >
              Kayıt seçilmedi
            </div>
          ) : (
            <>
              <div
                style={{
                  flexShrink: 0,
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  flexWrap: "wrap",
                  padding: "2px 10px 8px",
                  borderBottom: "1px solid var(--border)",
                }}
              >
                <span
                  className="mono"
                  title={selectedRow.id}
                  style={{
                    fontSize: 14,
                    fontWeight: 600,
                    color: "var(--text-strong)",
                    overflowWrap: "anywhere",
                    minWidth: 0,
                    flex: "1 1 140px",
                  }}
                >
                  {selectedRow.id}
                </span>
                <StatusChip empty={selectedEntry?.empty ?? true} />
                <button
                  type="button"
                  aria-label="Kimliği kopyala"
                  title="Kimliği kopyala"
                  onClick={() => void copyToClipboard("id", selectedRow.id, selectedRow.id)}
                  onMouseEnter={(e) => {
                    e.currentTarget.style.background = "var(--surface-hover)";
                  }}
                  onMouseLeave={(e) => {
                    e.currentTarget.style.background = "transparent";
                  }}
                  style={{
                    ...copyBtnStyle,
                    width: 24,
                    height: 24,
                    padding: 0,
                    justifyContent: "center",
                    border: "none",
                    background: "transparent",
                  }}
                >
                  {copiedKind === "id" ? <Check size={14} /> : <Copy size={14} />}
                </button>
                <button
                  type="button"
                  aria-label="Metni kopyala"
                  title={
                    selectedAllText.length === 0
                      ? "Kopyalanacak çevrilecek metin yok — bu kayıt boş"
                      : "Tüm metinleri kopyala"
                  }
                  disabled={selectedAllText.length === 0}
                  onClick={() => void copyToClipboard("text", selectedAllText, selectedRow.id)}
                  onMouseEnter={(e) => {
                    if (selectedAllText.length > 0) e.currentTarget.style.background = "var(--surface-hover)";
                  }}
                  onMouseLeave={(e) => {
                    e.currentTarget.style.background = "transparent";
                  }}
                  style={{
                    ...copyBtnStyle,
                    width: 24,
                    height: 24,
                    padding: 0,
                    justifyContent: "center",
                    border: "none",
                    background: "transparent",
                    color: selectedAllText.length === 0 ? "var(--faint)" : "var(--text)",
                    cursor: selectedAllText.length === 0 ? "default" : "pointer",
                  }}
                >
                  {copiedKind === "text" ? <Check size={14} /> : <Copy size={14} />}
                </button>
              </div>

              <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "10px 12px 12px" }}>
                <div
                  style={{
                    fontSize: 12,
                    lineHeight: 1.5,
                    color: isUwSource ? "var(--success)" : "var(--warning)",
                    background: "var(--btn-secondary)",
                    border: "1px solid var(--border)",
                    borderRadius: 6,
                    padding: "7px 10px",
                    marginBottom: 12,
                  }}
                >
                  {isUwSource
                    ? "Kaydet, değişikliği .uw kaynağına yazar. Aynı kayıt/alan birden çok yerde geçerse güvenli olması için yazma reddedilir."
                    : "Salt görüntüleme — decompile kaynağına yazılamaz. Düzenleme için UW projesi (.uw) açın."}
                </div>

                {selectedFields.length === 0 ? (
                  <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.55, marginBottom: 12 }}>
                    Bu kayıtta çevrilecek metin bulamadık. Kaydın ham hâlini aşağıdan görebilirsiniz.
                  </div>
                ) : (
                  selectedFields.map((field, i) => (
                    <div
                      key={`${selectedRow.id}:${i}`}
                      style={{
                        border: "1px solid var(--border)",
                        borderRadius: 6,
                        padding: "9px 10px",
                        marginBottom: 10,
                        background: "var(--bg)",
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 6 }}>
                        <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", flex: 1 }}>
                          {field.label}
                        </span>
                        <button
                          type="button"
                          aria-label="Bu metni kopyala"
                          title="Bu metni kopyala"
                          onClick={() => void copyField(i, field.text, selectedRow.id)}
                          onMouseEnter={(e) => {
                            e.currentTarget.style.background = "var(--surface-hover)";
                          }}
                          onMouseLeave={(e) => {
                            e.currentTarget.style.background = "transparent";
                          }}
                          style={{
                            ...copyBtnStyle,
                            width: 22,
                            height: 22,
                            padding: 0,
                            justifyContent: "center",
                            border: "none",
                            background: "transparent",
                          }}
                        >
                          {copiedField === i ? <Check size={13} /> : <Copy size={13} />}
                        </button>
                      </div>
                      <div style={{ fontSize: 11, color: "var(--faint)", marginBottom: 3 }}>Orijinal metin</div>
                      <div
                        style={{
                          fontSize: 13,
                          lineHeight: 1.55,
                          color: "var(--text)",
                          background: "var(--input-bg)",
                          border: "1px solid var(--input-border)",
                          borderRadius: 2,
                          padding: "7px 9px",
                          whiteSpace: "pre-wrap",
                          overflowWrap: "anywhere",
                          userSelect: "text",
                          marginBottom: 9,
                        }}
                      >
                        {field.text}
                      </div>
                      <label
                        htmlFor={`uw-tr-translation-${i}`}
                        style={{ display: "block", fontSize: 11, color: "var(--faint)", marginBottom: 3 }}
                      >
                        {isUwSource && field.field !== null
                          ? `Çeviriniz / düzenlemeniz (${field.field})`
                          : "Çeviriniz (bu kaynaktan yazılamıyor)"}
                      </label>
                      <textarea
                        id={`uw-tr-translation-${i}`}
                        readOnly={!(isUwSource && workspace !== null && field.field !== null)}
                        value={
                          isUwSource && field.field !== null ? (drafts[i] ?? field.text) : ""
                        }
                        onChange={(e) =>
                          setDrafts((d) => ({ ...d, [i]: e.target.value }))
                        }
                        rows={textareaRows(drafts[i] ?? field.text)}
                        placeholder={
                          isUwSource && field.field !== null
                            ? "Düzeltilmiş metni buraya yazın…"
                            : "Bu kaynakta salt görüntüleme."
                        }
                        aria-label={`${field.label} çevirisi`}
                        spellCheck={false}
                        style={{
                          width: "100%",
                          padding: "7px 9px",
                          borderRadius: 2,
                          border: "1px solid var(--input-border)",
                          background: "var(--input-bg)",
                          color: "var(--text)",
                          fontSize: 13,
                          lineHeight: 1.5,
                          resize: "vertical",
                          outline: "none",
                          userSelect: "text",
                        }}
                      />
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 8,
                          justifyContent: "flex-end",
                          marginTop: 8,
                          flexWrap: "wrap",
                        }}
                      >
                        {field.field === null && isUwSource && (
                          <span style={{ fontSize: 11, color: "var(--faint)", flex: 1 }}>
                            Bu metnin alan adı tanınmadı — güvenle yazılamaz.
                          </span>
                        )}
                        <button
                          type="button"
                          disabled={
                            !(isUwSource && workspace !== null && field.field !== null) ||
                            saveBusy === i ||
                            drafts[i] === undefined ||
                            drafts[i] === field.text
                          }
                          title={
                            !isUwSource
                              ? "Salt görüntüleme kaynağı — kaydetmek için UW projesi (.uw) açın"
                              : field.field === null
                                ? "Alan adı tanınmadı — güvenle yazılamaz"
                                : saveBusy === i
                                  ? "Kaydediliyor…"
                                  : drafts[i] === undefined || drafts[i] === field.text
                                    ? "Önce metni değiştirin; Kaydet etkinleşir"
                                    : "Değişikliği .uw kaynağına kaydet"
                          }
                          onClick={() => void saveField(i)}
                          style={{
                            ...copyBtnStyle,
                            height: 26,
                            background:
                              !(isUwSource && workspace !== null && field.field !== null) ||
                              saveBusy === i ||
                              drafts[i] === undefined ||
                              drafts[i] === field.text
                                ? undefined
                                : "var(--accent)",
                            borderColor:
                              !(isUwSource && workspace !== null && field.field !== null) ||
                              saveBusy === i ||
                              drafts[i] === undefined ||
                              drafts[i] === field.text
                                ? undefined
                                : "var(--accent)",
                            color:
                              !(isUwSource && workspace !== null && field.field !== null) ||
                              saveBusy === i ||
                              drafts[i] === undefined ||
                              drafts[i] === field.text
                                ? "var(--faint)"
                                : "#fff",
                            cursor:
                              !(isUwSource && workspace !== null && field.field !== null) ||
                              saveBusy === i ||
                              drafts[i] === undefined ||
                              drafts[i] === field.text
                                ? "default"
                                : "pointer",
                          }}
                        >
                          {saveBusy === i ? "Kaydediliyor…" : "Kaydet"}
                        </button>
                      </div>
                      {saveMsg[i] && (
                        <div style={{ fontSize: 12, color: "var(--success)", marginTop: 6, overflowWrap: "anywhere" }}>
                          {saveMsg[i]}
                        </div>
                      )}
                      {saveErr[i] && (
                        <div style={{ fontSize: 12, color: "var(--error)", marginTop: 6, overflowWrap: "anywhere" }}>
                          Kaydedilemedi: {saveErr[i]}
                        </div>
                      )}
                    </div>
                  ))
                )}

                <details>
                  <summary
                    style={{
                      cursor: "pointer",
                      fontSize: 12.5,
                      color: "var(--muted)",
                      padding: "2px 0",
                      userSelect: "none",
                    }}
                  >
                    Ham veriyi göster
                  </summary>
                  <pre
                    className="mono"
                    style={{
                      margin: "8px 0 0",
                      maxHeight: 320,
                      overflow: "auto",
                      padding: "8px 10px",
                      background: "var(--input-bg)",
                      border: "1px solid var(--border)",
                      borderRadius: 2,
                      fontSize: 12,
                      lineHeight: 1.5,
                      color: "var(--text)",
                      whiteSpace: "pre",
                      userSelect: "text",
                    }}
                  >
                    {prettyValue(selectedRow.value)}
                  </pre>
                </details>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
