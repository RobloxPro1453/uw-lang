// Scene / Prop panel: browse `scene_props`, `scenes`, and `.sco` files.
// Flat IDE inspector with section tabs, search, clean property table, and source jump.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { EmptyState, SearchField } from "../../components/ui";

type TabMode = "scene_props" | "scenes" | "sco";

function recordKey(table: string, r: TableRecord): string {
  return `${table}::${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

function meshNameOf(record: TableRecord): string | null {
  const field = record.fields.find((f) => f.name === "mesh_name");
  if (!field) return null;
  if (typeof field.value === "string" && field.value.trim()) return field.value;
  const text = field.text.trim().replace(/^["']|["']$/g, "");
  return text ? text : null;
}

function valueShort(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "string") return v;
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  try {
    const s = JSON.stringify(v);
    return s.length > 100 ? `${s.slice(0, 97)}...` : s;
  } catch {
    return "";
  }
}

export default function ScenePropPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, openPanel } = useStudio();
  const [propsResult, setPropsResult] = useState<TableProjectRecordsResult | null>(null);
  const [scenesResult, setScenesResult] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [tab, setTab] = useState<TabMode>("scene_props");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [scoFiles, setScoFiles] = useState<string[]>([]);
  const runRef = useRef(0);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    try {
      const [props, scenes, listing] = await Promise.all([
        api.tableProjectRecords(workspace, "scene_props"),
        api.tableProjectRecords(workspace, "scenes"),
        api.listFiles(workspace),
      ]);
      if (stale()) return;
      setPropsResult(props);
      setScenesResult(scenes);
      setScoFiles(
        listing.entries
          .filter((e) => e.kind === "file" && e.ext === "sco")
          .map((e) => e.path)
          .sort(),
      );
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
    return () => {
      runRef.current += 1;
    };
  }, [load]);

  useEffect(() => {
    setPropsResult(null);
    setScenesResult(null);
    setScoFiles([]);
    setError(null);
    setSelectedKey(null);
    setFilter("");
  }, [workspace]);

  const propRecords = useMemo(() => propsResult?.tables.scene_props ?? [], [propsResult]);
  const sceneRecords = useMemo(() => scenesResult?.tables.scenes ?? [], [scenesResult]);

  const filteredRecords = useMemo(() => {
    const src = tab === "scene_props" ? propRecords : sceneRecords;
    const needle = filter.trim().toLowerCase();
    if (!needle) return src;
    return src.filter(
      (r) =>
        r.id.toLowerCase().includes(needle) ||
        (meshNameOf(r) ?? "").toLowerCase().includes(needle),
    );
  }, [tab, propRecords, sceneRecords, filter]);

  const filteredScos = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    if (!needle) return scoFiles;
    return scoFiles.filter((p) => p.toLowerCase().includes(needle));
  }, [scoFiles, filter]);

  const selected = useMemo(() => {
    if (!selectedKey || tab === "sco") return null;
    const src = tab === "scene_props" ? propRecords : sceneRecords;
    return src.find((r) => recordKey(tab, r) === selectedKey) ?? null;
  }, [selectedKey, tab, propRecords, sceneRecords]);

  // Auto-select first visible item when tab changes and nothing selected
  useEffect(() => {
    if (tab !== "sco" && filteredRecords.length > 0 && !selected) {
      setSelectedKey(recordKey(tab, filteredRecords[0]!));
    }
  }, [tab, filteredRecords, selected]);

  const openSource = (r: TableRecord) => {
    if (!workspace || !r.file) return;
    const norm = r.file.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    const full = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
    openEditor(full, r.line > 0 ? r.line : undefined);
  };

  const loaded = propsResult !== null && scenesResult !== null;

  return (
    <div className="uw-panel">
      {/* Single functional toolbar (no duplicate panel title) */}
      <div className="uw-toolbar">
        <div style={{ display: "flex", gap: 4 }}>
          <button
            type="button"
            className={`uw-pill ${tab === "scene_props" ? "active" : ""}`}
            onClick={() => {
              setTab("scene_props");
              setSelectedKey(null);
            }}
          >
            Proplar <span className="uw-num">({propRecords.length})</span>
          </button>
          <button
            type="button"
            className={`uw-pill ${tab === "scenes" ? "active" : ""}`}
            onClick={() => {
              setTab("scenes");
              setSelectedKey(null);
            }}
          >
            Sahneler <span className="uw-num">({sceneRecords.length})</span>
          </button>
          <button
            type="button"
            className={`uw-pill ${tab === "sco" ? "active" : ""}`}
            onClick={() => {
              setTab("sco");
              setSelectedKey(null);
            }}
          >
            .sco <span className="uw-num">({scoFiles.length})</span>
          </button>
        </div>

        <SearchField
          value={filter}
          onChange={setFilter}
          placeholder={tab === "sco" ? ".sco dosya adı ara..." : "ID veya mesh ara..."}
          style={{ width: 240, height: 26 }}
        />

        <div style={{ flex: 1 }} />

        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!inTauri || !workspace || loading}
          onClick={() => void load()}
        >
          <RefreshCw size={12} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Sahne / Prop paneli masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote icon="info" title="Önce bir klasör açın." />
      ) : loading && !loaded ? (
        <CenterNote icon="info" title="Kayıtlar okunuyor..." />
      ) : error && !loaded ? (
        <CenterNote icon="error" title="Kayıtlar okunamadı." body={error} />
      ) : tab === "sco" ? (
        <div className="uw-scroll">
          {filteredScos.length === 0 ? (
            <EmptyState
              title=".sco dosyası bulunamadı"
              description="Sahne yerleşimleri Warband'ın ikili .sco dosyalarında saklanır."
            />
          ) : (
            <table className="uw-table">
              <thead>
                <tr>
                  <th>Dosya</th>
                  <th>Yol</th>
                </tr>
              </thead>
              <tbody>
                {filteredScos.map((p) => {
                  const norm = p.replace(/\\/g, "/");
                  const name = norm.split("/").pop() ?? norm;
                  const rel = workspace
                    ? norm.replace(workspace.replace(/\\/g, "/").replace(/\/+$/, "") + "/", "")
                    : norm;
                  return (
                    <tr key={p}>
                      <td className="mono" style={{ color: "var(--text-strong)" }}>
                        {name}
                      </td>
                      <td className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
                        {rel}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      ) : (
        <div className="uw-split">
          {/* Left list */}
          <div className="uw-pane-list" style={{ width: 280 }}>
            <div className="uw-scroll" style={{ padding: "4px 0" }}>
              {filteredRecords.length === 0 ? (
                <div style={{ padding: "12px 14px", fontSize: "var(--fs-md)", color: "var(--muted)" }}>
                  Eşleşen kayıt yok.
                </div>
              ) : (
                filteredRecords.slice(0, 500).map((r) => {
                  const key = recordKey(tab, r);
                  const isSelected = selectedKey === key;
                  const mesh = meshNameOf(r);
                  return (
                    <div
                      key={key}
                      role="button"
                      tabIndex={0}
                      className={`uw-list-row ${isSelected ? "selected" : ""}`}
                      onClick={() => setSelectedKey(key)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setSelectedKey(key);
                        }
                      }}
                    >
                      <div style={{ flex: 1, minWidth: 0 }}>
                        <div
                          className="mono"
                          style={{
                            fontSize: "var(--fs-md)",
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                          }}
                        >
                          {r.id}
                        </div>
                        {mesh && (
                          <div
                            className="mono"
                            style={{
                              fontSize: "var(--fs-sm)",
                              color: "var(--faint)",
                              whiteSpace: "nowrap",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                            }}
                          >
                            {mesh}
                          </div>
                        )}
                      </div>
                      {r.error && (
                        <span title={r.error} style={{ color: "var(--error)", display: "inline-flex" }}>
                          <AlertTriangle size={12} />
                        </span>
                      )}
                    </div>
                  );
                })
              )}
              {filteredRecords.length > 500 && (
                <div style={{ padding: "6px 12px", fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                  +{filteredRecords.length - 500} kayıt daha (aramayı daraltın)
                </div>
              )}
            </div>
          </div>

          {/* Right detail: clean header + full-width flat property table */}
          <div className="uw-pane-detail">
            {!selected ? (
              <EmptyState title="Soldan bir kayıt seçin" />
            ) : (
              <>
                <div
                  style={{
                    flexShrink: 0,
                    display: "flex",
                    alignItems: "center",
                    gap: 10,
                    padding: "10px 16px",
                    borderBottom: "1px solid var(--border)",
                  }}
                >
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <span className="mono uw-heading" style={{ fontSize: "var(--fs-lg)" }}>
                        {selected.id}
                      </span>
                      <span className="uw-badge">{selected.mode}</span>
                      {selected.like && <span className="uw-badge">like {selected.like}</span>}
                    </div>
                    <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 2 }}>
                      {selected.file}:{selected.line}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => openPanel("tables", { title: "Tablo Editörü" })}
                  >
                    Tabloda Düzenle
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => openSource(selected)}
                  >
                    Kodu Aç
                  </button>
                </div>

                {selected.error && (
                  <div
                    className="uw-banner uw-banner-error"
                    style={{ margin: "10px 16px 0", userSelect: "text", whiteSpace: "pre-wrap" }}
                  >
                    {selected.error}
                  </div>
                )}

                <div className="uw-scroll">
                  <table className="uw-table">
                    <thead>
                      <tr>
                        <th style={{ width: 210 }}>Alan</th>
                        <th style={{ width: 130 }}>Tip</th>
                        <th>Değer</th>
                      </tr>
                    </thead>
                    <tbody>
                      {selected.fields.map((f) => (
                        <tr key={f.name}>
                          <td className="mono" style={{ color: f.written ? "var(--text-strong)" : "var(--muted)" }}>
                            {f.name}
                          </td>
                          <td className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
                            {f.ty}
                          </td>
                          <td
                            className="mono"
                            style={{
                              color: f.written ? "var(--text-strong)" : "var(--muted)",
                              wordBreak: "break-word",
                              userSelect: "text",
                            }}
                          >
                            {f.text || valueShort(f.value) || "-"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
