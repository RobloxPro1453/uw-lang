// References panel: VS Code Global Search style — single clean search bar
// (no duplicate title), results grouped by file with highlighted matches.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { FileCode2, Search } from "lucide-react";
import { api, inTauri, type ReferenceHit } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { Badge, PanelShell } from "../../components/ui";

const RENDER_CAP = 500;

function highlightText(line: string, needle: string) {
  const q = needle.trim();
  if (!q) return line;
  const idx = line.toLowerCase().indexOf(q.toLowerCase());
  if (idx < 0) return line;
  return (
    <>
      {line.slice(0, idx)}
      <mark
        style={{
          background: "rgba(59, 130, 246, 0.34)",
          color: "var(--text-strong)",
          borderRadius: 3,
          padding: "0 2px",
        }}
      >
        {line.slice(idx, idx + q.length)}
      </mark>
      {line.slice(idx + q.length)}
    </>
  );
}

export default function ReferencesPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor } = useStudio();
  const [query, setQuery] = useState("");
  const [part, setPart] = useState(false);
  const [hits, setHits] = useState<ReferenceHit[] | null>(null);
  const [truncated, setTruncated] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searchedFor, setSearchedFor] = useState("");
  const runRef = useRef(0);

  useEffect(() => {
    runRef.current += 1;
    setHits(null);
    setTruncated(false);
    setError(null);
    setLoading(false);
    setSearchedFor("");
  }, [workspace]);

  const search = useCallback(async () => {
    const q = query.trim();
    if (!inTauri || !workspace || !q) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    try {
      const res = await api.referencesSearch(workspace, q, part);
      if (stale()) return;
      setHits(res.hits);
      setTruncated(res.truncated);
      setSearchedFor(q);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace, query, part]);

  const onQueryKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void search();
    }
  };

  const openHit = (hit: ReferenceHit) => {
    if (!workspace) return;
    const normWs = workspace.replace(/[\\/]+$/, "");
    const rel = hit.file.replace(/^[\\/]+/, "");
    openEditor(`${normWs}/${rel}`, hit.line);
  };

  const grouped = useMemo(() => {
    if (!hits) return [];
    const map = new Map<string, ReferenceHit[]>();
    for (const h of hits.slice(0, RENDER_CAP)) {
      const list = map.get(h.file);
      if (list) list.push(h);
      else map.set(h.file, [h]);
    }
    return Array.from(map.entries());
  }, [hits]);

  return (
    <PanelShell>
      {/* Single clean VS Code Search bar — no duplicate title */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "10px 16px",
          borderBottom: "1px solid var(--border)",
          background: "var(--bg)",
        }}
      >
        <div className="uw-search" style={{ flex: 1, height: 32 }}>
          <Search size={14} color="var(--faint)" style={{ flexShrink: 0 }} />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onQueryKey}
            placeholder="Proje genelinde ara (örn. swadian_recruit, merchant_active)…"
          />
        </div>
        <button
          type="button"
          className={`uw-pill ${part ? "active" : ""}`}
          aria-pressed={part}
          disabled={loading}
          onClick={() => setPart((v) => !v)}
          title="Kelime içinde parça eşleşmesi"
        >
          Parça eşleşme
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-primary"
          disabled={!inTauri || !workspace || loading || !query.trim()}
          onClick={() => void search()}
        >
          <Search size={12} />
          {loading ? "Aranıyor…" : "Ara"}
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda arama çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Arama, açık projenin .uw kaynaklarında ve languages çevirilerinde yapılır."
        />
      ) : loading && !hits ? (
        <CenterNote icon="info" title="Aranıyor…" body="Proje dosyaları taranıyor." />
      ) : error && !hits ? (
        <CenterNote icon="error" title="Arama başarısız oldu." body={error} />
      ) : !hits ? (
        <CenterNote
          icon="info"
          title="Proje Genelinde Arama"
          body="Bir kayıt adı, fonksiyon veya metin yazıp Enter'a basın. Sonuçlar dosyaya göre gruplanır; satıra tıklayınca editör o satırda açılır."
        />
      ) : hits.length === 0 ? (
        <CenterNote
          icon="info"
          title={`"${searchedFor}" için eşleşme bulunamadı`}
          body="Tam kelime eşleşmesi açıkken yalnız tam adlar bulunur; daha geniş arama için Parça eşleşmeyi açın."
        />
      ) : (
        <div className="uw-scroll" style={{ padding: "14px 18px 28px" }}>
          <div style={{ maxWidth: 960, margin: "0 auto", display: "flex", flexDirection: "column", gap: 12 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <Badge tone="accent">{hits.length} sonuç</Badge>
              <Badge>{grouped.length} dosya</Badge>
              {truncated && <Badge tone="warning">Tarama üst sınırına ulaştı</Badge>}
            </div>

            {error && <div className="uw-banner uw-banner-error">{error}</div>}

            {grouped.map(([file, fileHits]) => (
              <div key={file} className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    padding: "9px 14px",
                    borderBottom: "1px solid var(--border)",
                    background: "var(--surface-subtle)",
                  }}
                >
                  <FileCode2 size={13} color="var(--link)" style={{ flexShrink: 0 }} />
                  <span className="mono" style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", flex: 1 }}>
                    {file}
                  </span>
                  <Badge>{fileHits.length}</Badge>
                </div>
                <div style={{ padding: "4px 0" }}>
                  {fileHits.map((hit, i) => (
                    <div
                      key={`${hit.line}:${i}`}
                      role="button"
                      tabIndex={0}
                      className="uw-list-row"
                      style={{ margin: "1px 6px", padding: "5px 10px" }}
                      onClick={() => openHit(hit)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          openHit(hit);
                        }
                      }}
                    >
                      <span
                        className="mono"
                        style={{
                          fontSize: 11,
                          color: "var(--faint)",
                          minWidth: 36,
                          textAlign: "right",
                          flexShrink: 0,
                        }}
                      >
                        {hit.line}
                      </span>
                      <span
                        className="mono"
                        style={{
                          fontSize: 12,
                          color: "var(--text)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          flex: 1,
                        }}
                      >
                        {highlightText(hit.text, searchedFor)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </PanelShell>
  );
}
