// Scene / Prop panel: browse the project's `scene_props` and `scenes`
// records with their typed fields, check each prop's mesh against the
// project's BRF files, and jump to the source line. Data comes from
// `table_project_records` (shape A and decompile output; decompile records
// are read-only). Honest scope: prop *placements* live inside the binary
// `.sco` scene files, so this panel inventories those files but cannot
// edit placements; record field editing stays in the Table Editor
// (scene_props / scenes tables) — same validated backend.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Boxes, Check, Info, RefreshCw, Search, X } from "lucide-react";
import {
  api,
  inTauri,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";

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

const BRF_SCAN_CAP = 200;

interface Section {
  table: string;
  title: string;
  records: TableRecord[];
}

function recordKey(table: string, r: TableRecord): string {
  return `${table}::${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

/** Mesh name of a prop/scene record: decoded string value, else kit text. */
function meshNameOf(record: TableRecord): string | null {
  const field = record.fields.find((f) => f.name === "mesh_name");
  if (!field) return null;
  if (typeof field.value === "string" && field.value.trim()) return field.value;
  const text = field.text.trim().replace(/^["']|["']$/g, "");
  return text ? text : null;
}

/** Short display of a decoded field value (strings pass through). */
function valueShort(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "string") return v;
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  try {
    const s = JSON.stringify(v);
    return s.length > 80 ? `${s.slice(0, 77)}…` : s;
  } catch {
    return "";
  }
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
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 440 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text", lineHeight: 1.5 }}>
          {body}
        </span>
      ) : null}
    </div>
  );
}

export default function ScenePropPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor } = useStudio();
  const [propsResult, setPropsResult] = useState<TableProjectRecordsResult | null>(null);
  const [scenesResult, setScenesResult] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [scoFiles, setScoFiles] = useState<string[]>([]);
  // BRF mesh-name set; null = not scanned (unknown), Set = scanned names.
  // `meshScanComplete` is false when the cap or a parse failure skipped a
  // BRF — unmatched names then read "unknown", never a false "missing".
  const [meshSet, setMeshSet] = useState<Set<string> | null>(null);
  const [meshScanComplete, setMeshScanComplete] = useState(false);
  const [brfNote, setBrfNote] = useState<string | null>(null);
  const runRef = useRef(0);
  const meshCacheRef = useRef<Map<string, string[]>>(new Map());

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    setMeshSet(null);
    setMeshScanComplete(false);
    // A BRF at the same path may have changed since the last scan; stale
    // cached mesh names would invert the var/yok verdicts.
    meshCacheRef.current.clear();
    try {
      const [props, scenes, listing] = await Promise.all([
        api.tableProjectRecords(workspace, "scene_props"),
        api.tableProjectRecords(workspace, "scenes"),
        api.listFiles(workspace),
      ]);
      if (stale()) return;
      setPropsResult(props);
      setScenesResult(scenes);
      const scos = listing.entries
        .filter((e) => e.kind === "file" && e.ext === "sco")
        .map((e) => e.path);
      setScoFiles(scos);

      // BRF mesh scan (capped; cache cleared per load — see above).
      const brfPaths = listing.entries
        .filter((e) => e.kind === "file" && e.ext === "brf")
        .map((e) => e.path);
      const found = new Set<string>();
      const toScan = brfPaths.slice(0, BRF_SCAN_CAP);
      let parseFailures = 0;
      for (const path of toScan) {
        if (stale()) return;
        let names = meshCacheRef.current.get(path);
        if (!names) {
          try {
            const summary = await api.parseBrfSummary(path);
            names = summary.meshes.map((m) => m.name);
            meshCacheRef.current.set(path, names);
          } catch {
            parseFailures += 1;
            continue;
          }
        }
        for (const n of names) found.add(n);
      }
      if (stale()) return;
      setMeshSet(found);
      setMeshScanComplete(brfPaths.length <= BRF_SCAN_CAP && parseFailures === 0);
      if (brfPaths.length === 0) setBrfNote("Projede BRF dosyası yok; mesh denetimi yapılamadı.");
      else if (brfPaths.length > BRF_SCAN_CAP)
        setBrfNote(`Mesh denetimi ilk ${BRF_SCAN_CAP} BRF ile sınırlı (${brfPaths.length} BRF var).`);
      else setBrfNote(null);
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
    // Workspace-owned inventory resets with the workspace: the previous
    // folder's records must never stay selectable (openSource would join
    // them onto the new workspace path).
    setPropsResult(null);
    setScenesResult(null);
    setScoFiles([]);
    setMeshSet(null);
    setMeshScanComplete(false);
    setBrfNote(null);
    setError(null);
    setSelectedKey(null);
    setFilter("");
  }, [workspace]);

  const sections: Section[] = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    const keep = (r: TableRecord) =>
      needle === "" ||
      r.id.toLowerCase().includes(needle) ||
      (meshNameOf(r) ?? "").toLowerCase().includes(needle);
    return [
      {
        table: "scene_props",
        title: "Sahne propları",
        records: (propsResult?.tables.scene_props ?? []).filter(keep),
      },
      {
        table: "scenes",
        title: "Sahneler",
        records: (scenesResult?.tables.scenes ?? []).filter(keep),
      },
    ];
  }, [propsResult, scenesResult, filter]);

  const totalProps = propsResult?.tables.scene_props?.length ?? 0;
  const totalScenes = scenesResult?.tables.scenes?.length ?? 0;
  const warnings = useMemo(() => {
    const all = [
      ...(propsResult?.warnings ?? []),
      ...(scenesResult?.warnings ?? []),
    ];
    return [...new Set(all)];
  }, [propsResult, scenesResult]);

  const selected = useMemo(() => {
    if (!selectedKey) return null;
    for (const s of sections) {
      const hit = s.records.find((r) => recordKey(s.table, r) === selectedKey);
      if (hit) return { section: s, record: hit };
    }
    return null;
  }, [sections, selectedKey]);

  const openSource = (r: TableRecord) => {
    if (!workspace || !r.file) return;
    const norm = r.file.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    const full = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
    openEditor(full, r.line > 0 ? r.line : undefined);
  };

  const coreProject = propsResult?.coreProject ?? scenesResult?.coreProject ?? true;
  const loaded = propsResult !== null && scenesResult !== null;

  const meshBadge = (r: TableRecord) => {
    if (r.kind !== "scene_prop") return null;
    const name = meshNameOf(r);
    if (!name) return <span style={{ color: "var(--faint)", fontSize: 11 }}>mesh yok</span>;
    if (meshSet === null)
      return <span style={{ color: "var(--faint)", fontSize: 11 }} title="Mesh denetimi sürüyor">…</span>;
    if (meshSet.has(name)) {
      return (
        <span title="Mesh BRF'lerde bulundu" style={{ color: "var(--success)", display: "inline-flex" }}>
          <Check size={13} />
        </span>
      );
    }
    // Unmatched reads "missing" only on a complete scan; a capped or
    // partially failed scan honestly reads unknown.
    return meshScanComplete ? (
      <span title="Mesh hiçbir BRF'de yok" style={{ color: "var(--error)", display: "inline-flex" }}>
        <X size={13} />
      </span>
    ) : (
      <span title="Mesh denetimi eksik — varlık bilinmiyor" style={{ color: "var(--faint)", display: "inline-flex" }}>
        <X size={13} />
      </span>
    );
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)" }}>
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
        <Boxes size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Sahne / Prop</span>
        {loaded ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {totalProps} prop · {totalScenes} sahne
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Kayıtları yeniden oku"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void load()}
        >
          <RefreshCw size={13} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda bu panel çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Sahne prop ve sahne kayıtları, açık UW projesinin .uw dosyalarından gelir."
        />
      ) : loading && !loaded ? (
        <CenterNote icon="info" title="Kayıtlar okunuyor…" body="Proje .uw dosyaları ayrıştırılıyor, BRF'ler taranıyor." />
      ) : error && !loaded ? (
        <CenterNote icon="error" title="Kayıtlar okunamadı." body={error} />
      ) : (
        <>
          {/* Toolbar */}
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
                display: "flex",
                alignItems: "center",
                gap: 6,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                padding: "0 8px",
                height: 27,
                width: 260,
              }}
            >
              <Search size={13} color="var(--muted)" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Prop/sahne ara (id ya da mesh)"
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
            <span style={{ color: "var(--faint)", fontSize: 11.5 }}>
              {scoFiles.length} .sco sahne dosyası
            </span>
          </div>

          {error && loaded ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              Yenileme başarısız, önceki liste gösteriliyor: {error}
            </div>
          ) : null}
          {!coreProject && loaded ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--muted)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              Decompile çıktısı — kayıtlar <strong>salt görüntüleme</strong>; düzenlemek için UW
              projesini (main.uw + features/) açın.
            </div>
          ) : null}
          <div
            style={{
              flexShrink: 0,
              padding: "4px 12px",
              borderBottom: "1px solid var(--border)",
              color: "var(--faint)",
              fontSize: 11.5,
              lineHeight: 1.5,
            }}
          >
            Prop yerleşimleri binary .sco dosyalarının içinde; bu panel kayıtları gösterir.
            Alan düzenleme için Tablo Editörü (scene_props / scenes tabloları).
            {brfNote ? ` ${brfNote}` : ""}
          </div>
          {warnings.length > 0 ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--muted)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              {warnings.slice(0, 3).join("\n")}
              {warnings.length > 3 ? `\n(+${warnings.length - 3} uyarı daha)` : ""}
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            {/* List */}
            <div
              style={{
                width: 300,
                flexShrink: 0,
                borderRight: "1px solid var(--border)",
                overflowY: "auto",
                padding: "4px 0",
              }}
            >
              {sections.map((section) => (
                <div key={section.table}>
                  <div
                    style={{
                      padding: "8px 12px 4px",
                      color: "var(--faint)",
                      fontSize: 11,
                      fontWeight: 600,
                      letterSpacing: 0.4,
                    }}
                  >
                    {section.title.toUpperCase()} ({section.records.length})
                  </div>
                  {section.records.map((r) => {
                    const key = recordKey(section.table, r);
                    const isSelected = selectedKey === key;
                    const mesh = meshNameOf(r);
                    return (
                      <div
                        key={key}
                        role="button"
                        tabIndex={0}
                        title={`${r.file}:${r.line}`}
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          padding: "4px 12px",
                          cursor: "pointer",
                          background: isSelected ? "var(--list-selected)" : "transparent",
                          color: isSelected ? "var(--text-strong)" : "var(--text)",
                        }}
                        onMouseEnter={(e) => {
                          if (!isSelected) rowHover(e, true);
                        }}
                        onMouseLeave={(e) => rowHover(e, false)}
                        onClick={() => setSelectedKey(key)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setSelectedKey(key);
                          }
                        }}
                      >
                        <span style={{ flex: 1, minWidth: 0 }}>
                          <span className="mono" style={{ fontSize: 12 }}>{r.id}</span>
                          {mesh ? (
                            <span style={{ color: "var(--faint)", fontSize: 11 }}> · {mesh}</span>
                          ) : null}
                        </span>
                        {r.mode === "decompile" ? (
                          <span style={{ color: "var(--faint)", fontSize: 10 }}>decompile</span>
                        ) : r.mode === "override" ? (
                          <span style={{ color: "var(--muted)", fontSize: 10 }}>override</span>
                        ) : null}
                        {meshBadge(r)}
                        {r.error ? (
                          <span title={r.error} style={{ color: "var(--error)", display: "inline-flex" }}>
                            <AlertTriangle size={13} />
                          </span>
                        ) : null}
                      </div>
                    );
                  })}
                  {section.records.length === 0 ? (
                    <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "2px 12px 6px" }}>
                      {totalProps + totalScenes === 0 ? "Bu projede kayıt yok." : "Eşleşen kayıt yok."}
                    </div>
                  ) : null}
                </div>
              ))}
            </div>

            {/* Detail */}
            <div style={{ flex: 1, minWidth: 0, overflowY: "auto", padding: "10px 14px" }}>
              {!selected ? (
                <div style={{ color: "var(--muted)", fontSize: 12.5 }}>
                  Soldan bir prop ya da sahne seçin; alanları ve kaynağı burada görünür.
                </div>
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <span className="mono" style={{ color: "var(--text-strong)", fontSize: 14, fontWeight: 600 }}>
                      {selected.record.id}
                    </span>
                    <span style={{ color: "var(--muted)", fontSize: 12 }}>
                      {selected.record.kind} · {selected.record.mode}
                      {selected.record.like ? ` · like ${selected.record.like}` : ""}
                    </span>
                    <span style={{ flex: 1 }} />
                    <button
                      type="button"
                      title="Kaynağı editörde aç"
                      style={{ ...btnBase, height: 24, fontSize: 11.5 }}
                      onMouseEnter={(e) => btnHover(e, false, true)}
                      onMouseLeave={(e) => btnHover(e, false, false)}
                      onClick={() => openSource(selected.record)}
                    >
                      Kaynağa git
                    </button>
                  </div>
                  <div className="mono" style={{ color: "var(--faint)", fontSize: 11.5, marginTop: 4 }}>
                    {selected.record.file}:{selected.record.line}
                  </div>
                  {selected.record.error ? (
                    <div
                      style={{
                        marginTop: 10,
                        padding: "6px 8px",
                        border: "1px solid var(--border)",
                        borderRadius: 4,
                        background: "var(--chrome)",
                        color: "var(--error)",
                        fontSize: 12,
                        userSelect: "text",
                        whiteSpace: "pre-wrap",
                      }}
                    >
                      {selected.record.error}
                    </div>
                  ) : null}
                  <div style={{ marginTop: 12, display: "flex", flexDirection: "column", gap: 2 }}>
                    {selected.record.fields.map((f) => (
                      <div
                        key={f.name}
                        style={{
                          display: "grid",
                          gridTemplateColumns: "170px 110px 1fr",
                          gap: 10,
                          padding: "4px 8px",
                          borderRadius: 4,
                          background: f.written ? "transparent" : "var(--chrome)",
                        }}
                      >
                        <span className="mono" style={{ color: "var(--text)", fontSize: 12 }}>
                          {f.name}
                          <span title={f.written ? "Projede yazılmış" : "Kalıtımla gelen değer"} style={{ color: f.written ? "var(--accent)" : "var(--faint)", marginLeft: 6, fontSize: 10 }}>
                            {f.written ? "●" : "○"}
                          </span>
                        </span>
                        <span className="mono" style={{ color: "var(--faint)", fontSize: 11 }}>{f.ty}</span>
                        <span className="mono" style={{ color: f.written ? "var(--text)" : "var(--muted)", fontSize: 12, wordBreak: "break-word" }}>
                          {f.text || valueShort(f.value) || "—"}
                        </span>
                      </div>
                    ))}
                  </div>
                </>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
