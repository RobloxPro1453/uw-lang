// Atlas panel: searchable browser over `uw words --json` output (ops, slots,
// constants / game names / keywords). Defensive parsing: whole-string JSON
// (array, or object with an array inside) first, then NDJSON lines, then a
// raw-text fallback that stays searchable line by line.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { BookOpen, Copy, Loader2, RefreshCw, Search } from "lucide-react";
import { api, inTauri, type AtlasEntry as AtlasWordEntry } from "../../api";
import { useStudio } from "../../store";

const MONO = "'Cascadia Code', Consolas, monospace";
const ROW_CAP = 400;
const RAW_LINE_CAP = 800;

interface AtlasPanelEntry {
  name: string;
  detail: string;
  kind: string;
  /**
   * Structured atlas table facet (wire: `AtlasEntry.table` in api.ts): the
   * raw atlas table of a game-name entry (e.g. "parties"), or null when the
   * payload carries no table (word/field/keyword, older `uw` binaries).
   * The table chips are hidden entirely when every entry has null here.
   */
  table: NonNullable<AtlasWordEntry["table"]> | null;
  raw: unknown;
  rawText: string;
}

// `uw words --json` emits one {"label","kind","detail","table"} object per
// line with kind in {name, word, field, keyword} (crates/uw_cli/src/words.rs).
// `table` is the structured table facet: the raw atlas table of a game-name
// entry ("parties", ...), null for word/field/keyword. Older binaries omit
// it, which the panel treats exactly like null (table chips stay hidden).
// The readable kind in the detail text ("oyun adı: … (party)") is display
// text only and is never parsed for the facet.
const KIND_ORDER: Record<string, number> = { name: 0, word: 1, field: 2, keyword: 3 };
const KIND_LABELS: Record<string, string> = {
  name: "Oyun adı",
  word: "Kelime (fn)",
  field: "Nesne alanı",
  keyword: "Anahtar kelime",
  "": "Türsüz",
};

function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind;
}

function kindSortKey(kind: string): [number, string] {
  if (kind === "") return [100, ""];
  return [KIND_ORDER[kind] ?? 50, kind];
}

const refreshBtnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

function truncate(s: string, max: number): string {
  return s.length > max ? `${s.slice(0, max - 1)}…` : s;
}

function safeJson(v: unknown, pretty = false): string {
  try {
    return JSON.stringify(v, null, pretty ? 2 : undefined) ?? String(v);
  } catch {
    return String(v);
  }
}

function asRecord(v: unknown): Record<string, unknown> | null {
  return typeof v === "object" && v !== null && !Array.isArray(v)
    ? (v as Record<string, unknown>)
    : null;
}

/** First non-empty string (or number, stringified) among `keys`. */
function pickText(rec: Record<string, unknown>, keys: string[]): string | undefined {
  for (const k of keys) {
    const val = rec[k];
    if (typeof val === "string" && val.trim() !== "") return val;
    if (typeof val === "number") return String(val);
  }
  return undefined;
}

/** Normalize one raw value to an entry; null when it carries no usable name. */
function normalizeOne(v: unknown): AtlasPanelEntry | null {
  if (typeof v === "string") {
    const name = v.trim();
    return name === "" ? null : { name, detail: "", kind: "", table: null, raw: v, rawText: v };
  }
  if (typeof v === "number" || typeof v === "boolean") {
    return { name: String(v), detail: "", kind: "", table: null, raw: v, rawText: String(v) };
  }
  const rec = asRecord(v);
  if (!rec) return null;

  const name = pickName(rec);
  if (name === undefined) return null;
  // `detail` is the real `uw words --json` field; the rest covers generic
  // dictionary shapes, with a truncated JSON dump as the last resort.
  const detail =
    pickText(rec, ["description", "detail", "help", "summary", "note", "long"]) ??
    truncate(safeJson(v), 240);
  const kind = pickText(rec, ["kind", "type", "subject"]) ?? "";
  // Structured table facet: only a non-empty string `table` counts; null,
  // absent (older `uw`) and any other shape degrade to "no table".
  const rawTable = rec["table"];
  const table = typeof rawTable === "string" && rawTable.trim() !== "" ? rawTable.trim() : null;
  return { name, detail, kind, table, raw: v, rawText: safeJson(v) };
}

function pickName(rec: Record<string, unknown>): string | undefined {
  // `label`/`detail`/`kind` are the real `uw words --json` fields; the rest
  // covers generic dictionary shapes ({name|id|op|path|key|title: …}).
  const direct = pickText(rec, ["name", "label", "id", "op", "path", "key", "title"]);
  if (direct !== undefined) return direct;
  for (const val of Object.values(rec)) {
    if (typeof val === "string" && val.trim() !== "") return val;
  }
  return undefined;
}

function normalizeList(list: unknown[]): AtlasPanelEntry[] {
  const out: AtlasPanelEntry[] = [];
  for (const item of list) {
    const e = normalizeOne(item);
    if (e) out.push(e);
  }
  return out;
}

interface ParsedStdout {
  entries: AtlasPanelEntry[];
  /** True when nothing parsed but stdout was non-empty (caller shows raw). */
  rawMode: boolean;
}

function parseStdout(stdout: string): ParsedStdout {
  const text = stdout.trim();
  if (text === "") return { entries: [], rawMode: false };

  // 1) Whole-string JSON: array, object-with-array, or a single object.
  try {
    const parsed = JSON.parse(text) as unknown;
    if (Array.isArray(parsed)) {
      const entries = normalizeList(parsed);
      if (entries.length > 0) return { entries, rawMode: false };
    } else {
      const rec = asRecord(parsed);
      if (rec) {
        const firstArray = Object.values(rec).find((val) => Array.isArray(val));
        if (Array.isArray(firstArray)) {
          const entries = normalizeList(firstArray);
          if (entries.length > 0) return { entries, rawMode: false };
        }
        const single = normalizeOne(parsed);
        if (single) return { entries: [single], rawMode: false };
      } else if (typeof parsed === "string" && parsed.trim() !== "") {
        return {
          entries: [
            { name: parsed.trim(), detail: "", kind: "", table: null, raw: parsed, rawText: parsed },
          ],
          rawMode: false,
        };
      }
    }
  } catch {
    /* not whole-string JSON — fall through to NDJSON */
  }

  // 2) NDJSON: parse each non-empty line (`uw words --json` emits one
  //    {"label","kind","detail","table"} object per line).
  const collected: unknown[] = [];
  for (const line of text.split(/\r?\n/)) {
    const t = line.trim();
    if (t === "") continue;
    try {
      const p = JSON.parse(t) as unknown;
      if (Array.isArray(p)) collected.push(...p);
      else collected.push(p);
    } catch {
      /* non-JSON line: ignored here; raw fallback covers pure-text output */
    }
  }
  const entries = normalizeList(collected);
  if (entries.length > 0) return { entries, rawMode: false };

  // 3) Nothing parsed: caller renders the raw stdout (still searchable).
  return { entries: [], rawMode: true };
}

/** Case-fold variants: plain Unicode lower plus Turkish lower. Turkish-only
 *  folding breaks ASCII engine names ("FIXED" -> "fıxed", so an ASCII query
 *  "fixed" misses), and plain-only folding breaks Turkish queries
 *  ("İŞLEM" -> "işlem" with a dotted i + combining mark). Matching succeeds
 *  when any haystack variant contains any query variant. */
function foldVariants(s: string): string[] {
  const plain = s.toLowerCase();
  const tr = s.toLocaleLowerCase("tr-TR");
  return plain === tr ? [plain] : [plain, tr];
}

function foldsMatch(haystackVariants: string[], queryVariants: string[]): boolean {
  return haystackVariants.some((h) => queryVariants.some((q) => h.includes(q)));
}

/** Clipboard write with textarea fallback (same rationale as Console). */
async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch {
      /* fall through to the textarea path */
    }
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.top = "0";
  ta.style.left = "0";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  const prevFocus = document.activeElement as HTMLElement | null;
  let ok = false;
  try {
    ta.select();
    ta.setSelectionRange(0, text.length);
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  } finally {
    ta.remove();
    prevFocus?.focus?.();
  }
  if (!ok) throw new Error("pano kullanılamıyor");
}

export default function AtlasPanel(_props: IDockviewPanelProps) {
  const { pushConsole } = useStudio();
  const [loading, setLoading] = useState<boolean>(inTauri);
  const [entries, setEntries] = useState<AtlasPanelEntry[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [query, setQuery] = useState<string>("");
  // null = all kinds; "" is a real selection (entries without a kind).
  const [kindFilter, setKindFilter] = useState<string | null>(null);
  // null = all tables; a table name selects only entries with that table.
  const [tableFilter, setTableFilter] = useState<string | null>(null);
  const [error, setError] = useState<{ code: number; text: string } | null>(null);
  const [rawText, setRawText] = useState<string | null>(null);
  const requestRef = useRef<number>(0);

  const load = useCallback(async () => {
    if (!inTauri) return;
    const req = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      // Backend resolves a directory that actually has the atlas and
      // rejects with its message (nonzero exit / atlas missing / binary
      // not found) — surface that text instead of swallowing it.
      const stdout = await api.atlasWords();
      if (requestRef.current !== req) return;
      const parsed = parseStdout(stdout ?? "");
      if (parsed.rawMode) {
        setRawText(stdout);
        setEntries([]);
        setSelectedIdx(null);
        setKindFilter(null);
        setTableFilter(null);
      } else {
        setRawText(null);
        setEntries(parsed.entries);
        setSelectedIdx(parsed.entries.length > 0 ? 0 : null);
        setKindFilter(null);
        setTableFilter(null);
        pushConsole(`Atlas yüklendi: ${parsed.entries.length} kayıt`);
      }
    } catch (e) {
      if (requestRef.current !== req) return;
      const text = String(e);
      setError({ code: -1, text });
      setEntries([]);
      setRawText(null);
      setSelectedIdx(null);
      setKindFilter(null);
      setTableFilter(null);
      pushConsole(`Atlas yüklenemedi: ${truncate(text, 300)}`);
    } finally {
      if (requestRef.current === req) setLoading(false);
    }
  }, [pushConsole]);

  useEffect(() => {
    if (inTauri) void load();
  }, [load]);

  const qTrim = query.trim();
  const qVars = useMemo(() => foldVariants(qTrim), [qTrim]);

  // Pre-fold each entry's searchable fields once per load, not per keystroke.
  const foldedEntries = useMemo(
    () =>
      entries.map((e, i) => ({
        e,
        i,
        hay: [
          ...foldVariants(e.name),
          ...foldVariants(e.detail),
          ...foldVariants(e.kind),
          ...(e.table !== null ? foldVariants(e.table) : []),
          ...foldVariants(e.rawText),
        ],
      })),
    [entries],
  );

  // Distinct kinds actually present in the loaded entries, with counts.
  // No chips are rendered when every entry lacks a kind (opaque strings).
  const kindFacets = useMemo(() => {
    const counts = new Map<string, number>();
    for (const e of entries) counts.set(e.kind, (counts.get(e.kind) ?? 0) + 1);
    return [...counts.entries()]
      .map(([kind, count]) => ({ kind, count, label: kindLabel(kind) }))
      .sort((a, b) => {
        const [oa, ka] = kindSortKey(a.kind);
        const [ob, kb] = kindSortKey(b.kind);
        return oa !== ob ? oa - ob : ka.localeCompare(kb);
      });
  }, [entries]);

  // A filter whose kind vanished after reload falls back to "all".
  const activeKindFilter =
    kindFilter !== null && kindFacets.some((f) => f.kind === kindFilter) ? kindFilter : null;

  // Distinct raw atlas tables actually present (entries with a table), with
  // counts over the loaded set — same counting basis as the kind facets.
  // Empty when the payload carries no table (older `uw`, non-name entries
  // only): the table chip row is then not rendered at all.
  const tableFacets = useMemo(() => {
    const counts = new Map<string, number>();
    for (const e of entries) {
      if (e.table !== null) counts.set(e.table, (counts.get(e.table) ?? 0) + 1);
    }
    return [...counts.entries()]
      .map(([table, count]) => ({ table, count }))
      .sort((a, b) => a.table.localeCompare(b.table));
  }, [entries]);

  // A table filter whose table vanished after reload falls back to "all".
  const activeTableFilter =
    tableFilter !== null && tableFacets.some((f) => f.table === tableFilter) ? tableFilter : null;

  const filtered = useMemo(() => {
    return foldedEntries.filter(({ e, hay }) => {
      if (activeKindFilter !== null && e.kind !== activeKindFilter) return false;
      if (activeTableFilter !== null && e.table !== activeTableFilter) return false;
      if (qTrim === "") return true;
      return foldsMatch(hay, qVars);
    });
  }, [foldedEntries, qTrim, qVars, activeKindFilter, activeTableFilter]);

  const visible = filtered.slice(0, ROW_CAP);
  const hiddenCount = filtered.length - visible.length;
  // The detail pane follows the filter: a selection filtered out of the
  // list must not keep showing a record the user can no longer see.
  const effectiveSelectedIdx =
    selectedIdx !== null &&
    selectedIdx >= 0 &&
    selectedIdx < entries.length &&
    filtered.some(({ i }) => i === selectedIdx)
      ? selectedIdx
      : (filtered[0]?.i ?? null);
  const selected: AtlasPanelEntry | null =
    effectiveSelectedIdx !== null ? (entries[effectiveSelectedIdx] ?? null) : null;

  const rawLines = useMemo(() => {
    if (rawText === null) return [] as string[];
    const lines = rawText.split(/\r?\n/);
    if (qTrim === "") return lines;
    return lines.filter((l) => foldsMatch(foldVariants(l), qVars));
  }, [rawText, qTrim, qVars]);

  const filterActive = qTrim !== "" || activeKindFilter !== null || activeTableFilter !== null;
  // Human-readable active facet set for the empty-result message ("" = none).
  const activeFilterText = [
    activeKindFilter !== null ? kindLabel(activeKindFilter) : null,
    activeTableFilter !== null ? `${activeTableFilter} tablosu` : null,
  ]
    .filter((s) => s !== null)
    .join(" + ");
  const chipText =
    rawText !== null
      ? `${rawLines.length}`
      : filterActive
        ? `${filtered.length}/${entries.length}`
        : `${entries.length}`;

  const handleCopyName = async () => {
    if (!selected) return;
    try {
      await copyText(selected.name);
      pushConsole(`Atlas: "${selected.name}" kopyalandı`);
    } catch (err) {
      pushConsole(`Atlas adı kopyalanamadı: ${String(err)}`);
    }
  };

  const refreshDisabled = loading || !inTauri;

  return (
    <>
      <style>{`@keyframes uw-atlas-spin { to { transform: rotate(360deg); } }`}</style>
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          height: "100%",
          minHeight: 0,
          background: "var(--bg)",
        }}
      >
        {/* Header */}
        <div
          style={{
            height: 28,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 8px",
            background: "var(--chrome)",
            borderBottom: "1px solid var(--border)",
            fontSize: 12,
          }}
        >
          <BookOpen size={14} color="var(--muted)" style={{ flexShrink: 0 }} />
          <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Atlas</span>
          <span
            title={
              rawText !== null
                ? "Ham çıktı satırı"
                : filterActive
                  ? `Gösterilen / toplam kayıt`
                  : "Kayıt sayısı"
            }
            style={{
              fontFamily: MONO,
              fontSize: 11,
              color: "var(--muted)",
              whiteSpace: "nowrap",
              flexShrink: 0,
            }}
          >
            {chipText}
          </span>
          <span style={{ flex: 1 }} />
          <button
            type="button"
            disabled={refreshDisabled}
            aria-label="Yenile"
            title="Yenile (uw words --json)"
            style={{
              ...refreshBtnBase,
              width: 24,
              height: 24,
              padding: 0,
              justifyContent: "center",
              border: "none",
              background: "transparent",
              opacity: refreshDisabled ? 0.55 : 1,
              cursor: refreshDisabled ? "default" : "pointer",
            }}
            onMouseEnter={(e) => {
              if (!refreshDisabled) e.currentTarget.style.background = "var(--surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "transparent";
            }}
            onClick={() => void load()}
          >
            {loading ? (
              <Loader2
                size={14}
                style={{ animation: "uw-atlas-spin 1s linear infinite", flexShrink: 0 }}
              />
            ) : (
              <RefreshCw size={14} />
            )}
          </button>
        </div>

        {/* Search */}
        {inTauri ? (
          <div
            style={{
              flexShrink: 0,
              padding: "8px 8px 6px",
              background: "var(--bg)",
            }}
          >
            <div style={{ position: "relative" }}>
              <Search
                size={13}
                color="var(--muted)"
                style={{
                  position: "absolute",
                  left: 8,
                  top: "50%",
                  transform: "translateY(-50%)",
                  pointerEvents: "none",
                }}
              />
              <input
                type="text"
                value={query}
                aria-label="Atlas'ta ara"
                placeholder="Atlas'ta ara: işlem, sabit, kelime adı…"
                spellCheck={false}
                style={{
                  width: "100%",
                  height: 26,
                  padding: "0 8px 0 28px",
                  background: "var(--input-bg)",
                  border: "1px solid var(--input-border)",
                  borderRadius: 2,
                  color: "var(--text)",
                  fontSize: 12.5,
                  outline: "none",
                }}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") setQuery("");
                }}
              />
            </div>
            {rawText === null &&
            (kindFacets.some((f) => f.kind !== "") || tableFacets.length > 0) ? (
              <>
                {kindFacets.some((f) => f.kind !== "") ? (
              <div
                style={{
                  display: "flex",
                  flexWrap: "wrap",
                  gap: 5,
                  marginTop: 6,
                }}
              >
                <button
                  type="button"
                  aria-pressed={activeKindFilter === null}
                  title="Tümü"
                  onClick={() => setKindFilter(null)}
                  style={{
                    height: 20,
                    padding: "0 7px",
                    borderRadius: 4,
                    border:
                      activeKindFilter === null
                        ? "1px solid var(--accent)"
                        : "1px solid var(--border)",
                    background:
                      activeKindFilter === null ? "var(--list-selected)" : "var(--surface)",
                    color:
                      activeKindFilter === null ? "var(--text-strong)" : "var(--muted)",
                    fontSize: 11,
                    fontWeight: activeKindFilter === null ? 600 : 400,
                    cursor: "pointer",
                    whiteSpace: "nowrap",
                    flexShrink: 0,
                  }}
                >
                  Tümü{" "}
                  <span style={{ fontFamily: MONO, fontSize: 10 }}>{entries.length}</span>
                </button>
                {kindFacets.map((f) => {
                  const active = activeKindFilter === f.kind;
                  return (
                    <button
                      key={f.kind === "" ? "__none__" : f.kind}
                      type="button"
                      aria-pressed={active}
                      title={`${f.label}${f.kind !== "" && f.kind !== f.label ? ` (${f.kind})` : ""}: ${f.count} kayıt`}
                      onClick={() => setKindFilter(active ? null : f.kind)}
                      style={{
                        height: 20,
                        padding: "0 7px",
                        borderRadius: 4,
                        border: active
                          ? "1px solid var(--accent)"
                          : "1px solid var(--border)",
                        background: active ? "var(--list-selected)" : "var(--surface)",
                        color: active ? "var(--text-strong)" : "var(--muted)",
                        fontSize: 11,
                        fontWeight: active ? 600 : 400,
                        cursor: "pointer",
                        whiteSpace: "nowrap",
                        flexShrink: 0,
                      }}
                    >
                      {f.label}{" "}
                      <span style={{ fontFamily: MONO, fontSize: 10 }}>{f.count}</span>
                    </button>
                  );
                })}
              </div>
                ) : null}
                {tableFacets.length > 0 ? (
                  <div
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      gap: 5,
                      marginTop: 6,
                    }}
                  >
                    <span style={{ color: "var(--muted)", fontSize: 11, flexShrink: 0 }}>
                      Tablo:
                    </span>
                    {tableFacets.map((f) => {
                      const active = activeTableFilter === f.table;
                      return (
                        <button
                          key={f.table}
                          type="button"
                          aria-pressed={active}
                          title={`Tablo ${f.table}: ${f.count} kayıt`}
                          onClick={() => setTableFilter(active ? null : f.table)}
                          style={{
                            height: 20,
                            padding: "0 7px",
                            borderRadius: 4,
                            border: active
                              ? "1px solid var(--accent)"
                              : "1px solid var(--border)",
                            background: active ? "var(--list-selected)" : "var(--surface)",
                            color: active ? "var(--text-strong)" : "var(--muted)",
                            fontSize: 11,
                            fontWeight: active ? 600 : 400,
                            cursor: "pointer",
                            whiteSpace: "nowrap",
                            flexShrink: 0,
                          }}
                        >
                          <span style={{ fontFamily: MONO }}>{f.table}</span>{" "}
                          <span style={{ fontFamily: MONO, fontSize: 10 }}>{f.count}</span>
                        </button>
                      );
                    })}
                  </div>
                ) : null}
              </>
            ) : null}
          </div>
        ) : null}

        {/* Body */}
        {!inTauri ? (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              padding: 16,
              textAlign: "center",
            }}
          >
            <BookOpen size={20} color="var(--muted)" />
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              Tarayıcı modunda Atlas çalışmaz — masaüstü uygulamasında açın.
            </span>
          </div>
        ) : error ? (
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: 12, userSelect: "text" }}>
            <div
              style={{
                borderLeft: "3px solid var(--error)",
                background: "var(--surface)",
                padding: "8px 10px",
                borderRadius: 2,
              }}
            >
              <div style={{ color: "var(--error)", fontSize: 12.5, fontWeight: 600 }}>
                Atlas yüklenemedi
              </div>
              <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 4 }}>
                <span style={{ fontFamily: MONO }}>uw words --json</span>{" "}
                {error.code >= 0 ? `${error.code} çıkış koduyla bitti.` : "başarısız oldu."} Yeniden
                denemek için yukarıdaki “Yenile” düğmesini kullanın.
              </div>
              {/atlas/i.test(error.text) ? (
                <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 4 }}>
                  Atlas dosyası bulunamadı ya da okunamadı (
                  <span style={{ fontFamily: MONO }}>target/uw-staging/atlas.json</span>). UW
                  derleyicisinin atlası üreten adımını çalıştırıp “Yenile”ye basın.
                </div>
              ) : null}
              {error.text ? (
                <pre
                  style={{
                    margin: "8px 0 0",
                    fontFamily: MONO,
                    fontSize: 11.5,
                    lineHeight: 1.55,
                    color: "var(--text)",
                    whiteSpace: "pre-wrap",
                    wordBreak: "break-word",
                  }}
                >
                  {error.text}
                </pre>
              ) : null}
            </div>
          </div>
        ) : loading && entries.length === 0 && rawText === null ? (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              padding: 16,
            }}
          >
            <Loader2
              size={20}
              color="var(--accent)"
              style={{ animation: "uw-atlas-spin 1s linear infinite" }}
            />
            <span style={{ color: "var(--muted)", fontSize: 12 }}>Atlas yükleniyor…</span>
          </div>
        ) : rawText !== null ? (
          <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
            <div
              style={{
                flexShrink: 0,
                padding: "2px 12px 6px",
                color: "var(--muted)",
                fontSize: 12,
              }}
            >
              Çıktı JSON olarak ayrıştırılamadı; ham metin gösteriliyor (arama burada da çalışır).
            </div>
            {rawLines.length === 0 ? (
              <div style={{ padding: 12, color: "var(--muted)", fontSize: 12 }}>
                Aramanıza uygun satır yok.
              </div>
            ) : (
              <pre
                style={{
                  flex: 1,
                  minHeight: 0,
                  overflowY: "auto",
                  margin: 0,
                  padding: "0 12px 12px",
                  fontFamily: MONO,
                  fontSize: 11.5,
                  lineHeight: 1.55,
                  color: "var(--text)",
                  whiteSpace: "pre-wrap",
                  wordBreak: "break-word",
                  userSelect: "text",
                }}
              >
                {rawLines.slice(0, RAW_LINE_CAP).join("\n")}
                {rawLines.length > RAW_LINE_CAP
                  ? `\n… (${rawLines.length - RAW_LINE_CAP} satır daha gizleniyor; aramayı daraltın)`
                  : ""}
              </pre>
            )}
          </div>
        ) : entries.length === 0 ? (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              padding: 16,
              textAlign: "center",
            }}
          >
            <BookOpen size={20} color="var(--muted)" />
            <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>
              Kayıt bulunamadı
            </span>
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              <span style={{ fontFamily: MONO }}>uw words --json</span> boş çıktı verdi. “Yenile” ile
              tekrar deneyin.
            </span>
          </div>
        ) : filtered.length === 0 ? (
          <div
            style={{
              flex: 1,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              padding: 16,
            }}
          >
            <span style={{ color: "var(--muted)", fontSize: 12 }}>
              {qTrim !== ""
                ? `“${qTrim}” aramanıza${activeFilterText !== "" ? ` + ${activeFilterText}` : ""} uygun kayıt yok.`
                : activeFilterText !== ""
                  ? `${activeFilterText} filtresine uygun kayıt yok.`
                  : "Aramanıza uygun kayıt yok."}
            </span>
          </div>
        ) : (
          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            {/* List */}
            <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflowY: "auto" }}>
              {visible.map(({ e, i }) => {
                const isSelected = i === effectiveSelectedIdx;
                const rowBg = isSelected ? "var(--list-selected)" : "transparent";
                return (
                  <div
                    key={`${i}:${e.name}`}
                    role="button"
                    tabIndex={0}
                    title={`${e.name}${e.detail ? `\n${e.detail}` : ""}`}
                    aria-selected={isSelected}
                    style={{
                      padding: "7px 10px",
                      borderBottom: "1px solid var(--border)",
                      borderLeft: isSelected ? "3px solid var(--accent)" : "3px solid transparent",
                      background: rowBg,
                      cursor: "pointer",
                      minWidth: 0,
                    }}
                    onMouseEnter={(ev) => {
                      if (!isSelected) ev.currentTarget.style.background = "var(--surface-hover)";
                    }}
                    onMouseLeave={(ev) => {
                      ev.currentTarget.style.background = rowBg;
                    }}
                    onClick={() => setSelectedIdx(i)}
                    onKeyDown={(ev: KeyboardEvent<HTMLDivElement>) => {
                      if (ev.key === "Enter" || ev.key === " ") {
                        ev.preventDefault();
                        setSelectedIdx(i);
                      }
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "baseline", gap: 6, minWidth: 0 }}>
                      <div
                        style={{
                          fontFamily: MONO,
                          fontSize: 12.5,
                          fontWeight: 600,
                          color: "var(--text-strong)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          flex: "1 1 auto",
                          minWidth: 0,
                        }}
                      >
                        {e.name}
                      </div>
                      {e.kind ? (
                        <span
                          style={{
                            fontFamily: MONO,
                            fontSize: 10,
                            color: "var(--muted)",
                            whiteSpace: "nowrap",
                            flexShrink: 0,
                          }}
                        >
                          {kindLabel(e.kind)}
                        </span>
                      ) : null}
                    </div>
                    {e.detail ? (
                      <div
                        title={e.detail}
                        style={{
                          color: "var(--muted)",
                          fontSize: 12,
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          marginTop: 1,
                        }}
                      >
                        {e.detail}
                      </div>
                    ) : null}
                  </div>
                );
              })}
              {hiddenCount > 0 ? (
                <div
                  style={{
                    padding: "8px 10px",
                    color: "var(--muted)",
                    fontSize: 12,
                    textAlign: "center",
                  }}
                >
                  … ilk {ROW_CAP} kayıt gösteriliyor; kalan {hiddenCount} kayda ulaşmak için
                  aramayı daraltın.
                </div>
              ) : null}
            </div>

            {/* Detail pane */}
            {selected ? (
              <div
                style={{
                  width: 300,
                  flexShrink: 0,
                  borderLeft: "1px solid var(--border)",
                  background: "var(--bg)",
                  minHeight: 0,
                  overflowY: "auto",
                  padding: "12px 12px 16px",
                }}
              >
                <div
                  style={{
                    fontFamily: MONO,
                    fontSize: 15,
                    fontWeight: 600,
                    color: "var(--text-strong)",
                    wordBreak: "break-word",
                    userSelect: "text",
                  }}
                >
                  {selected.name}
                </div>
                {selected.kind || selected.table !== null ? (
                  <div style={{ marginTop: 6, display: "flex", flexWrap: "wrap", gap: 5 }}>
                    {selected.kind ? (
                      <span
                        style={{
                          fontFamily: MONO,
                          fontSize: 11,
                          color: "var(--muted)",
                          background: "var(--surface)",
                          border: "1px solid var(--border)",
                          borderRadius: 2,
                          padding: "1px 6px",
                        }}
                      >
                        {selected.kind}
                      </span>
                    ) : null}
                    {selected.table !== null ? (
                      <span
                        title="Atlas tablosu"
                        style={{
                          fontFamily: MONO,
                          fontSize: 11,
                          color: "var(--muted)",
                          background: "var(--surface)",
                          border: "1px solid var(--border)",
                          borderRadius: 2,
                          padding: "1px 6px",
                        }}
                      >
                        {selected.table}
                      </span>
                    ) : null}
                  </div>
                ) : null}
                <button
                  type="button"
                  aria-label="Adı kopyala"
                  title="Adı panoya kopyala"
                  style={{
                    ...refreshBtnBase,
                    width: 24,
                    height: 24,
                    padding: 0,
                    justifyContent: "center",
                    border: "none",
                    background: "transparent",
                    marginTop: 10,
                  }}
                  onMouseEnter={(ev) => {
                    ev.currentTarget.style.background = "var(--surface-hover)";
                  }}
                  onMouseLeave={(ev) => {
                    ev.currentTarget.style.background = "transparent";
                  }}
                  onClick={() => void handleCopyName()}
                >
                  <Copy size={14} />
                </button>

                <div
                  style={{
                    marginTop: 16,
                    fontSize: 11,
                    textTransform: "uppercase",
                    letterSpacing: "0.04em",
                    color: "var(--faint)",
                  }}
                >
                  Açıklama
                </div>
                <div
                  style={{
                    marginTop: 6,
                    fontSize: 12.5,
                    lineHeight: 1.55,
                    color: "var(--text)",
                    whiteSpace: "pre-wrap",
                    wordBreak: "break-word",
                    userSelect: "text",
                  }}
                >
                  {selected.detail || "—"}
                </div>

                <div
                  style={{
                    marginTop: 16,
                    fontSize: 11,
                    textTransform: "uppercase",
                    letterSpacing: "0.04em",
                    color: "var(--faint)",
                  }}
                >
                  Ham JSON
                </div>
                <pre
                  style={{
                    margin: "6px 0 0",
                    padding: "8px 10px",
                    background: "var(--surface)",
                    border: "1px solid var(--border)",
                    borderRadius: 4,
                    fontFamily: MONO,
                    fontSize: 11.5,
                    lineHeight: 1.55,
                    color: "var(--text)",
                    whiteSpace: "pre-wrap",
                    wordBreak: "break-word",
                    userSelect: "text",
                  }}
                >
                  {safeJson(selected.raw, true)}
                </pre>
              </div>
            ) : null}
          </div>
        )}
      </div>
    </>
  );
}
