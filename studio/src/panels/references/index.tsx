// References panel ("nerede kullanılıyor"): `uw find` over the open project —
// every quoted record text (and languages/*.csv row) containing the needle,
// grouped as file:line rows; clicking a row opens the file at that line.
// Scope is honest: find searches project texts, not code usages.

import { useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Info, Search } from "lucide-react";
import { api, inTauri, type FindHit } from "../../api";
import { useStudio } from "../../store";

const RENDER_CAP = 300;

const btnBase: CSSProperties = {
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

function rowHover(e: MouseEvent<HTMLDivElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--surface-hover)" : "transparent";
}

/** Anchor a root-relative hit file at the workspace (same normalization the
 *  Problems panel applies to diagnostic paths: folds `\`, `.` and `..`). */
function resolveHitFile(file: string, workspace: string | null): string {
  const norm = file.trim().replace(/\\/g, "/");
  if (norm === "" || !workspace) return norm;
  const isAbsolute = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/");
  if (isAbsolute) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  const joined = norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
  const out: string[] = [];
  for (const seg of joined.split("/")) {
    if (seg === "" || seg === ".") {
      if (out.length === 0 && seg === "") out.push(seg);
      continue;
    }
    if (seg === "..") {
      const last = out[out.length - 1];
      if (out.length > 0 && last !== "" && !/^[a-zA-Z]:$/.test(last)) out.pop();
      continue;
    }
    out.push(seg);
  }
  return out.join("/");
}

function CenterNote({ icon, title, body }: { icon: "info" | "error"; title: string; body?: string }) {
  const Icon = icon === "error" ? AlertTriangle : Info;
  return (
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
      <Icon size={20} color={icon === "error" ? "var(--error)" : "var(--muted)"} />
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 420 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 420, userSelect: "text" }}>{body}</span>
      ) : null}
    </div>
  );
}

export default function ReferencesPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor } = useStudio();
  const [query, setQuery] = useState("");
  const [part, setPart] = useState(false);
  const [hits, setHits] = useState<FindHit[] | null>(null);
  const [searchedFor, setSearchedFor] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const runRef = useRef(0);

  const needle = query.trim();
  const canSearch = inTauri && !!workspace && needle.length > 0 && !loading;

  const search = async () => {
    if (!canSearch || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    try {
      const text = await api.findJson(needle, workspace, part);
      if (stale()) return;
      const parsed: FindHit[] = [];
      for (const line of text.split(/\r?\n/)) {
        const trimmed = line.trim();
        if (!trimmed) continue;
        parsed.push(JSON.parse(trimmed) as FindHit);
      }
      setHits(parsed);
      setSearchedFor(needle);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  };

  const onQueryKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") void search();
  };

  const openHit = (hit: FindHit) => {
    const file = resolveHitFile(hit.file, workspace);
    if (file === "") return;
    openEditor(file, hit.line >= 1 ? hit.line : undefined);
  };

  const shown = hits ? hits.slice(0, RENDER_CAP) : [];

  return (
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
        <Search size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Referanslar</span>
        {hits ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {hits.length} sonuç
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda arama çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Açık projede ara"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void search()}
        >
          <Search size={13} />
          Ara
        </button>
      </div>

      {/* Query row */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <div
          style={{
            flex: 1,
            minWidth: 0,
            display: "flex",
            alignItems: "center",
            gap: 6,
            background: "var(--input-bg)",
            border: "1px solid var(--input-border)",
            borderRadius: 4,
            padding: "0 8px",
            height: 27,
          }}
        >
          <Search size={13} color="var(--muted)" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onQueryKey}
            placeholder="Kayıt ya da kelime ara (örn. swadian_recruit)"
            style={{
              flex: 1,
              minWidth: 0,
              background: "transparent",
              border: "none",
              outline: "none",
              color: "var(--text)",
              fontSize: 12.5,
              fontFamily: "inherit",
            }}
          />
        </div>
        <button
          type="button"
          aria-pressed={part}
          disabled={loading}
          title="Kelimenin içinde de ara (kapalıyken tam kelime eşleşir)"
          style={{
            ...btnBase,
            color: part ? "var(--text-strong)" : "var(--text)",
            fontWeight: part ? 600 : 500,
            opacity: loading ? 0.55 : 1,
            cursor: loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, loading, true)}
          onMouseLeave={(e) => btnHover(e, loading, false)}
          onClick={() => setPart((v) => !v)}
        >
          Parça eşleşme
        </button>
      </div>

      {/* Body */}
      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda arama çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Arama, açık projenin .uw kayıt metinlerinde ve languages çevirilerinde yapılır."
        />
      ) : loading && !hits ? (
        <CenterNote icon="info" title="Aranıyor…" body="uw find çalışıyor." />
      ) : error && !hits ? (
        <CenterNote icon="error" title="Arama başarısız oldu." body={error} />
      ) : !hits ? (
        <CenterNote
          icon="info"
          title="Nerede kullanılıyor, burada görünür."
          body="Bir kayıt adını ya da kelimeyi yazın; bulunan kayıt metinlerine tıklayınca dosya o satırda açılır. Arama kod kullanımlarını değil, kayıt metinlerini ve çevirileri tarar."
        />
      ) : hits.length === 0 ? (
        <CenterNote
          icon="info"
          title={`"${searchedFor}" hiçbir kayıt metninde geçmiyor.`}
          body="Tam kelime eşleşmesi açıkken böyledir; Parça eşleşmeyi deneyin."
        />
      ) : (
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "4px" }}>
          {error ? (
            <div
              style={{
                padding: "6px 8px",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
              }}
            >
              Son arama başarısız oldu (aşağıdakiler önceki aramaya ait): {error}
            </div>
          ) : null}
          {shown.map((hit, i) => (
            <div
              key={`${hit.file}:${hit.line}:${i}`}
              role="button"
              tabIndex={0}
              title="Dosyayı bu satırda aç"
              style={{
                padding: "5px 8px",
                borderRadius: 3,
                cursor: "pointer",
                userSelect: "text",
              }}
              onMouseEnter={(e) => rowHover(e, true)}
              onMouseLeave={(e) => rowHover(e, false)}
              onClick={() => openHit(hit)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  openHit(hit);
                }
              }}
            >
              <div style={{ display: "flex", alignItems: "baseline", gap: 8, minWidth: 0 }}>
                <span
                  className="mono"
                  style={{
                    color: "var(--text)",
                    fontSize: 12,
                    fontWeight: 500,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {hit.record}
                </span>
                <span style={{ color: "var(--faint)", fontSize: 11.5 }}>{hit.field}</span>
                <span style={{ flex: 1 }} />
                <span className="mono" style={{ color: "var(--muted)", fontSize: 11, whiteSpace: "nowrap" }}>
                  {hit.file}:{hit.line}
                </span>
              </div>
              <div
                style={{
                  color: "var(--muted)",
                  fontSize: 12,
                  marginTop: 1,
                  whiteSpace: "nowrap",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                }}
              >
                {hit.text}
              </div>
            </div>
          ))}
          {hits.length > RENDER_CAP ? (
            <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "6px 8px" }}>
              +{hits.length - RENDER_CAP} sonuç daha — aramayı daraltın.
            </div>
          ) : null}
        </div>
      )}
    </div>
  );
}
