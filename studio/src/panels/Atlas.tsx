// Atlas panel: searchable browser over `uw words --json` output (ops, slots,
// constants / game names / keywords). Defensive parsing: whole-string JSON
// (array, or object with an array inside) first, then NDJSON lines, then a
// raw-text fallback that stays searchable line by line.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { BookOpen, Copy, Loader2, RefreshCw, Search } from "lucide-react";
import { api, inTauri } from "../api";
import { useStudio } from "../store";

const MONO = "'Cascadia Code', Consolas, monospace";
const ROW_CAP = 400;

interface AtlasEntry {
  name: string;
  detail: string;
  kind: string;
  raw: unknown;
  rawText: string;
}

const refreshBtnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 22,
  padding: "0 8px",
  borderRadius: 2,
  border: "1px solid transparent",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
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
function normalizeOne(v: unknown): AtlasEntry | null {
  if (typeof v === "string") {
    const name = v.trim();
    return name === "" ? null : { name, detail: "", kind: "", raw: v, rawText: v };
  }
  if (typeof v === "number" || typeof v === "boolean") {
    return { name: String(v), detail: "", kind: "", raw: v, rawText: String(v) };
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
  return { name, detail, kind, raw: v, rawText: safeJson(v) };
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

function normalizeList(list: unknown[]): AtlasEntry[] {
  const out: AtlasEntry[] = [];
  for (const item of list) {
    const e = normalizeOne(item);
    if (e) out.push(e);
  }
  return out;
}

interface ParsedStdout {
  entries: AtlasEntry[];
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
          entries: [{ name: parsed.trim(), detail: "", kind: "", raw: parsed, rawText: parsed }],
          rawMode: false,
        };
      }
    }
  } catch {
    /* not whole-string JSON — fall through to NDJSON */
  }

  // 2) NDJSON: parse each non-empty line (`uw words --json` emits one
  //    {"label","kind","detail"} object per line).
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

function lowerTr(s: string): string {
  return s.toLocaleLowerCase("tr-TR");
}

export default function AtlasPanel(_props: IDockviewPanelProps) {
  const { pushConsole } = useStudio();
  const [loading, setLoading] = useState<boolean>(inTauri);
  const [entries, setEntries] = useState<AtlasEntry[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(null);
  const [query, setQuery] = useState<string>("");
  const [error, setError] = useState<{ code: number; text: string } | null>(null);
  const [rawText, setRawText] = useState<string | null>(null);
  const requestRef = useRef<number>(0);

  const load = useCallback(async () => {
    if (!inTauri) return;
    const req = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const res = { code: 0, stdout: await api.atlasWords(), stderr: "" };
      if (requestRef.current !== req) return;
      if (res.code !== 0) {
        setError({
          code: res.code,
          text: (res.stderr || res.stdout || "").trim(),
        });
        setEntries([]);
        setRawText(null);
        setSelectedIdx(null);
        pushConsole(`Atlas yüklenemedi: uw words --json çıkış ${res.code}`);
        return;
      }
      const parsed = parseStdout(res.stdout ?? "");
      if (parsed.rawMode) {
        setRawText(res.stdout);
        setEntries([]);
        setSelectedIdx(null);
      } else {
        setRawText(null);
        setEntries(parsed.entries);
        setSelectedIdx(parsed.entries.length > 0 ? 0 : null);
        pushConsole(`Atlas yüklendi: ${parsed.entries.length} kayıt`);
      }
    } catch (e) {
      if (requestRef.current !== req) return;
      setError({ code: -1, text: String(e) });
      setEntries([]);
      setRawText(null);
      setSelectedIdx(null);
    } finally {
      if (requestRef.current === req) setLoading(false);
    }
  }, [pushConsole]);

  useEffect(() => {
    if (inTauri) void load();
  }, [load]);

  const q = lowerTr(query.trim());

  const filtered = useMemo(() => {
    const all = entries.map((e, i) => ({ e, i }));
    if (q === "") return all;
    return all.filter(
      ({ e }) =>
        lowerTr(e.name).includes(q) ||
        lowerTr(e.detail).includes(q) ||
        lowerTr(e.kind).includes(q) ||
        lowerTr(e.rawText).includes(q),
    );
  }, [entries, q]);

  const visible = filtered.slice(0, ROW_CAP);
  const hiddenCount = filtered.length - visible.length;
  const selected: AtlasEntry | null =
    selectedIdx !== null && selectedIdx >= 0 && selectedIdx < entries.length
      ? (entries[selectedIdx] ?? null)
      : null;

  const rawLines = useMemo(() => {
    if (rawText === null) return [] as string[];
    const lines = rawText.split(/\r?\n/);
    if (q === "") return lines;
    return lines.filter((l) => lowerTr(l).includes(q));
  }, [rawText, q]);

  const chipText =
    rawText !== null
      ? `${rawLines.length}`
      : q !== ""
        ? `${filtered.length}/${entries.length}`
        : `${entries.length}`;

  const handleCopyName = async () => {
    if (!selected) return;
    try {
      await navigator.clipboard.writeText(selected.name);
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
                : q !== ""
                  ? `Gösterilen / toplam kayıt`
                  : "Kayıt sayısı"
            }
            style={{
              fontFamily: MONO,
              fontSize: 11,
              color: "var(--muted)",
              background: "var(--surface)",
              border: "1px solid var(--border)",
              borderRadius: 2,
              padding: "0 6px",
              lineHeight: "18px",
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
            title="Yenile (uw words --json)"
            style={{
              ...refreshBtnBase,
              opacity: refreshDisabled ? 0.55 : 1,
              cursor: refreshDisabled ? "default" : "pointer",
            }}
            onMouseEnter={(e) => btnHover(e, refreshDisabled, true)}
            onMouseLeave={(e) => btnHover(e, refreshDisabled, false)}
            onClick={() => void load()}
          >
            {loading ? (
              <Loader2
                size={13}
                style={{ animation: "uw-atlas-spin 1s linear infinite", flexShrink: 0 }}
              />
            ) : (
              <RefreshCw size={13} />
            )}
            Yenile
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
                {error.code >= 0 ? `${error.code} çıkış koduyla bitti.` : "başlatılamadı."} Yeniden
                denemek için yukarıdaki “Yenile” düğmesini kullanın.
              </div>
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
                {rawLines.join("\n")}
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
              “{query.trim()}” aramanıza uygun kayıt yok.
            </span>
          </div>
        ) : (
          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            {/* List */}
            <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflowY: "auto" }}>
              {visible.map(({ e, i }) => {
                const isSelected = i === selectedIdx;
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
                    <div
                      style={{
                        fontFamily: MONO,
                        fontSize: 12.5,
                        fontWeight: 600,
                        color: "var(--text-strong)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                      }}
                    >
                      {e.name}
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
                  … {hiddenCount} kayıt daha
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
                {selected.kind ? (
                  <div style={{ marginTop: 6 }}>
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
                  </div>
                ) : null}
                <button
                  type="button"
                  title="Adı panoya kopyala"
                  style={{ ...refreshBtnBase, marginTop: 10 }}
                  onMouseEnter={(ev) => btnHover(ev, false, true)}
                  onMouseLeave={(ev) => btnHover(ev, false, false)}
                  onClick={() => void handleCopyName()}
                >
                  <Copy size={13} />
                  Adı kopyala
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
