// Atlas panel: searchable browser over `uw words --json` output (ops, slots,
// constants / game names / keywords). Defensive parsing: whole-string JSON
// (array, or object with an array inside) first, then NDJSON lines, then a
// raw-text fallback that stays searchable line by line.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { BookOpen, Code2, Copy, Loader2, RefreshCw, Search, ShieldOff, Wand2 } from "lucide-react";
import { api, inTauri, type AtlasEntry as AtlasWordEntry, type NativeViewResult } from "../../api";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";
import { useStudio } from "../../store";
import { copyToClipboard, useContextMenu } from "../../components/ContextMenu";

const MONO = "'Cascadia Code', Consolas, monospace";
const ROW_CAP = 400;
const RAW_LINE_CAP = 800;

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

const TABLE_TO_SINGULAR: Record<string, string> = {
  scripts: "script",
  menus: "menu",
  dialogs: "dialog",
  presentations: "presentation",
  mission_templates: "mission_template",
  scene_props: "scene_prop",
  items: "item",
  troops: "troop",
  parties: "party",
  factions: "faction",
  scenes: "scene",
  tableau_materials: "tableau_material",
  simple_triggers: "simple_trigger",
  triggers: "trigger",
};

const VIEWABLE_TABLES = new Set([
  "scripts",
  "menus",
  "presentations",
  "mission_templates",
  "scene_props",
  "items",
  "tableau_materials",
  "dialogs",
]);

const OVERRIDABLE_TABLES = new Set([
  "scripts",
  "menus",
  "presentations",
  "mission_templates",
  "scene_props",
  "items",
  "troops",
  "parties",
  "factions",
  "scenes",
]);

export default function AtlasPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, pushConsole } = useStudio();
  const { openContextMenu } = useContextMenu();
  const [loading, setLoading] = useState<boolean>(inTauri);
  const [entries, setEntries] = useState<AtlasPanelEntry[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [query, setQuery] = useState<string>("");
  const [nativeView, setNativeView] = useState<NativeViewResult | null>(null);
  const [nativeViewLoading, setNativeViewLoading] = useState(false);
  const [nativeViewErr, setNativeViewErr] = useState<string | null>(null);
  const [overrideBusy, setOverrideBusy] = useState(false);
  const [overrideFilePath, setOverrideFilePath] = useState("features/overrides.uw");
  const nativeViewReqRef = useRef(0);

  useEffect(() => {
    if (!inTauri || !workspace) return;
    let alive = true;
    api
      .listFiles(workspace)
      .then((res) => {
        if (alive) setOverrideFilePath(resolveGeneratedUwRel(res.entries, "overrides.uw"));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [workspace]);

  useEffect(() => {
    nativeViewReqRef.current += 1;
    setNativeView(null);
    setNativeViewErr(null);
    setNativeViewLoading(false);
  }, [selectedIdx]);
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
        {/* Single unified toolbar: search + count + refresh */}
        <div className="uw-toolbar">
          {inTauri ? (
            <div className="uw-search" style={{ width: 260, height: 26 }}>
              <Search size={12} color="var(--faint)" style={{ flexShrink: 0 }} />
              <input
                type="text"
                value={query}
                aria-label="Atlas'ta ara"
                placeholder="İşlem, sabit veya kelime ara..."
                spellCheck={false}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") setQuery("");
                }}
              />
            </div>
          ) : null}
          <span className="uw-toolbar-meta mono">{chipText}</span>
          <span style={{ flex: 1 }} />
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={refreshDisabled}
            aria-label="Yenile"
            title="Yenile (uw words --json)"
            onClick={() => void load()}
          >
            {loading ? (
              <Loader2
                size={12}
                style={{ animation: "uw-atlas-spin 1s linear infinite", flexShrink: 0 }}
              />
            ) : (
              <RefreshCw size={12} />
            )}
            Yenile
          </button>
        </div>

        {/* Facet filters */}
        {inTauri &&
        rawText === null &&
        (kindFacets.some((f) => f.kind !== "") || tableFacets.length > 0) ? (
          <div className="uw-subbar">
            {kindFacets.some((f) => f.kind !== "") ? (
              <>
                <button
                  type="button"
                  aria-pressed={activeKindFilter === null}
                  className={`uw-pill ${activeKindFilter === null ? "active" : ""}`}
                  style={{ height: 22, fontSize: "var(--fs-sm)" }}
                  onClick={() => setKindFilter(null)}
                >
                  Tümü <span className="mono uw-num">{entries.length}</span>
                </button>
                {kindFacets.map((f) => {
                  const active = activeKindFilter === f.kind;
                  return (
                    <button
                      key={f.kind === "" ? "__none__" : f.kind}
                      type="button"
                      aria-pressed={active}
                      className={`uw-pill ${active ? "active" : ""}`}
                      style={{ height: 22, fontSize: "var(--fs-sm)" }}
                      onClick={() => setKindFilter(active ? null : f.kind)}
                    >
                      {f.label} <span className="mono uw-num">{f.count}</span>
                    </button>
                  );
                })}
              </>
            ) : null}
            {tableFacets.length > 0 ? (
              <>
                <span style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", marginLeft: 4 }}>Tablo:</span>
                {tableFacets.map((f) => {
                  const active = activeTableFilter === f.table;
                  return (
                    <button
                      key={f.table}
                      type="button"
                      aria-pressed={active}
                      className={`uw-pill ${active ? "active" : ""}`}
                      style={{ height: 22, fontSize: "var(--fs-sm)" }}
                      onClick={() => setTableFilter(active ? null : f.table)}
                    >
                      <span className="mono">{f.table}</span>{" "}
                      <span className="mono uw-num">{f.count}</span>
                    </button>
                  );
                })}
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
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
              Atlas masaüstü uygulamasında çalışır.
            </span>
          </div>
        ) : error ? (
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: 12, userSelect: "text" }}>
            <div
              style={{
                border: "1px solid var(--border-strong)",
                background: "var(--surface)",
                padding: "10px 12px",
                borderRadius: 4,
              }}
            >
              <div style={{ color: "var(--error)", fontSize: "var(--fs-md)", fontWeight: 600 }}>
                Atlas yüklenemedi
              </div>
              <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", marginTop: 4 }}>
                <span style={{ fontFamily: MONO }}>uw words --json</span>{" "}
                {error.code >= 0 ? `${error.code} çıkış koduyla bitti.` : "başarısız oldu."} Yeniden
                denemek için yukarıdaki “Yenile” düğmesini kullanın.
              </div>
              {/atlas/i.test(error.text) ? (
                <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", marginTop: 4 }}>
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
                    fontSize: "var(--fs-sm)",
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
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)" }}>Atlas yükleniyor…</span>
          </div>
        ) : rawText !== null ? (
          <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
            <div
              style={{
                flexShrink: 0,
                padding: "2px 12px 6px",
                color: "var(--muted)",
                fontSize: "var(--fs-md)",
              }}
            >
              Çıktı JSON olarak ayrıştırılamadı; ham metin gösteriliyor (arama burada da çalışır).
            </div>
            {rawLines.length === 0 ? (
              <div style={{ padding: 12, color: "var(--muted)", fontSize: "var(--fs-md)" }}>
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
                  fontSize: "var(--fs-sm)",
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Kayıt bulunamadı
            </span>
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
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
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)" }}>
              {qTrim !== ""
                ? `“${qTrim}” aramanıza${activeFilterText !== "" ? ` + ${activeFilterText}` : ""} uygun kayıt yok.`
                : activeFilterText !== ""
                  ? `${activeFilterText} filtresine uygun kayıt yok.`
                  : "Aramanıza uygun kayıt yok."}
            </span>
          </div>
        ) : (
          <div className="uw-split">
            {/* List */}
            <div className="uw-pane-detail" style={{ overflowY: "auto" }}>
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
                      padding: "9px 14px",
                      borderBottom: "1px solid var(--border)",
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
                    onContextMenu={(ev) => {
                      setSelectedIdx(i);
                      openContextMenu(ev, [
                        {
                          label: `Adı Kopyala (${e.name})`,
                          icon: <Copy size={13} />,
                          onSelect: async () => {
                            await copyToClipboard(e.name);
                          },
                        },
                        {
                          label: "Açıklamayı Kopyala",
                          disabled: !e.detail,
                          onSelect: async () => {
                            if (e.detail) await copyToClipboard(e.detail);
                          },
                        },
                        { separator: true },
                        {
                          label: "Ham JSON Kopyala",
                          onSelect: async () => {
                            await copyToClipboard(e.rawText);
                          },
                        },
                      ]);
                    }}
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
                          fontSize: "var(--fs-md)",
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
                            fontSize: "var(--fs-xs)",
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
                          fontSize: "var(--fs-md)",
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
                    fontSize: "var(--fs-md)",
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
                className="uw-pane-inspector"
                style={{
                  width: 320,
                  overflowY: "auto",
                  padding: "14px 16px 18px",
                }}
              >
                <div
                  style={{
                    fontFamily: MONO,
                    fontSize: "var(--fs-lg)",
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
                          fontSize: "var(--fs-sm)",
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
                          fontSize: "var(--fs-sm)",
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
                <div style={{ marginTop: 10, display: "flex", flexWrap: "wrap", gap: 6 }}>
                  <button
                    type="button"
                    aria-label="Adı kopyala"
                    title="Adı panoya kopyala"
                    className="uw-btn uw-btn-sm"
                    onClick={() => void handleCopyName()}
                  >
                    <Copy size={12} />
                    Adı Kopyala
                  </button>
                  {inTauri && selected.table && VIEWABLE_TABLES.has(selected.table) ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={nativeViewLoading}
                      onClick={() => {
                        const singular = TABLE_TO_SINGULAR[selected.table!] ?? selected.table!;
                        const target = `${singular}.${selected.name}`;
                        const reqId = ++nativeViewReqRef.current;
                        setNativeViewLoading(true);
                        setNativeViewErr(null);
                        setNativeView(null);
                        api
                          .viewNativeRecord(target, workspace)
                          .then((res) => {
                            if (nativeViewReqRef.current === reqId) setNativeView(res);
                          })
                          .catch((e) => {
                            if (nativeViewReqRef.current === reqId) setNativeViewErr(String(e));
                          })
                          .finally(() => {
                            if (nativeViewReqRef.current === reqId) setNativeViewLoading(false);
                          });
                      }}
                    >
                      {nativeViewLoading ? <Loader2 size={12} className="spin" /> : <Code2 size={12} />}
                      Native Kodu (uw view)
                    </button>
                  ) : null}
                  {inTauri && workspace && selected.table && OVERRIDABLE_TABLES.has(selected.table) ? (
                    <>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm uw-btn-primary"
                        disabled={overrideBusy}
                        title={`${overrideFilePath} içinde override taslağı oluştur ve aç`}
                        onClick={async () => {
                          const singular = TABLE_TO_SINGULAR[selected.table!] ?? selected.table!;
                          const target = `${singular}.${selected.name}`;
                          setOverrideBusy(true);
                          try {
                            const res = await api.scaffoldNativeOverride(workspace, target, "wrap");
                            pushConsole(
                              res.alreadyExisted
                                ? `ℹ ${res.target} zaten ${res.path}:${res.line} konumunda eziliyor.`
                                : `✓ ${res.target} ezme taslağı oluşturuldu: ${res.path}:${res.line}`,
                            );
                            setOverrideFilePath(res.path);
                            const fullPath = `${workspace.replace(/[\\/]+$/, "")}/${res.path}`;
                            notifyPathRefresh(res.path);
                            openEditor(fullPath, res.line);
                          } catch (e) {
                            pushConsole(`✖ Override oluşturulamadı: ${String(e)}`);
                          } finally {
                            setOverrideBusy(false);
                          }
                        }}
                      >
                        <Wand2 size={12} />
                        Projede Ez (override)
                      </button>
                      {(selected.table === "scripts" || selected.table === "menus") ? (
                        <button
                          type="button"
                          className="uw-btn uw-btn-sm"
                          disabled={overrideBusy}
                          title="Bu Native kaydı when false ile kapat"
                          onClick={async () => {
                            const singular = TABLE_TO_SINGULAR[selected.table!] ?? selected.table!;
                            const target = `${singular}.${selected.name}`;
                            setOverrideBusy(true);
                            try {
                              const res = await api.scaffoldNativeOverride(workspace, target, "disable");
                              pushConsole(
                                res.alreadyExisted
                                  ? `ℹ ${res.target} zaten ${res.path}:${res.line} konumunda.`
                                  : `✓ ${res.target} kapatma kuralı eklendi: ${res.path}:${res.line}`,
                              );
                              setOverrideFilePath(res.path);
                              const fullPath = `${workspace.replace(/[\\/]+$/, "")}/${res.path}`;
                              notifyPathRefresh(res.path);
                              openEditor(fullPath, res.line);
                            } catch (e) {
                              pushConsole(`✖ Kapatma kuralı eklenemedi: ${String(e)}`);
                            } finally {
                              setOverrideBusy(false);
                            }
                          }}
                        >
                          <ShieldOff size={12} />
                          Kapat (when false)
                        </button>
                      ) : null}
                    </>
                  ) : null}
                </div>

                {nativeViewErr ? (
                  <div className="uw-banner uw-banner-error" style={{ marginTop: 10 }}>
                    {nativeViewErr}
                  </div>
                ) : null}

                {nativeView && selected.table && nativeView.target.endsWith(`.${selected.name}`) ? (
                  <div className="uw-card" style={{ marginTop: 12 }}>
                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        gap: 8,
                        marginBottom: 8,
                      }}
                    >
                      <span className="uw-section-title" style={{ margin: 0 }}>
                        Native Kodu · {nativeView.target}
                        {nativeView.totalOps > 0
                          ? ` (%${Math.round((nativeView.writtenOps * 100) / nativeView.totalOps)} UW · ${nativeView.writtenOps}/${nativeView.totalOps} op)`
                          : ""}
                      </span>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        onClick={() => void copyText(nativeView.code).then(() => pushConsole(`Kopyalandı: ${nativeView.target}`))}
                      >
                        <Copy size={11} />
                        Kopyala
                      </button>
                    </div>
                    <pre
                      className="uw-code-block"
                      style={{
                        margin: 0,
                        maxHeight: 340,
                        overflow: "auto",
                        fontSize: "var(--fs-sm)",
                        lineHeight: 1.5,
                        whiteSpace: "pre",
                        userSelect: "text",
                      }}
                    >
                      {nativeView.code}
                    </pre>
                  </div>
                ) : null}

                <div className="uw-card" style={{ marginTop: 14 }}>
                  <div className="uw-section-title">Açıklama</div>
                  <div
                    style={{
                      fontSize: "var(--fs-md)",
                      lineHeight: 1.6,
                      color: "var(--text)",
                      whiteSpace: "pre-wrap",
                      wordBreak: "break-word",
                      userSelect: "text",
                    }}
                  >
                    {selected.detail || "—"}
                  </div>
                </div>

                <details className="uw-card" style={{ marginTop: 10, padding: "10px 12px" }}>
                  <summary
                    style={{
                      cursor: "pointer",
                      fontSize: "var(--fs-sm)",
                      fontWeight: 600,
                      textTransform: "uppercase",
                      letterSpacing: "0.06em",
                      color: "var(--faint)",
                    }}
                  >
                    Ham JSON (Geliştirici)
                  </summary>
                  <pre
                    className="uw-code-block"
                    style={{
                      margin: "10px 0 0",
                      fontSize: "var(--fs-sm)",
                      whiteSpace: "pre-wrap",
                      wordBreak: "break-word",
                    }}
                  >
                    {safeJson(selected.raw, true)}
                  </pre>
                </details>
              </div>
            ) : null}
          </div>
        )}
      </div>
    </>
  );
}
