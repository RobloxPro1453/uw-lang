// Character Studio panel: browse the project's troops with their stats and
// equipment, and preview equipment meshes (static BRF overlay — no skinning
// or posing, and no face morphs in this version; those need parser work).
//
// Data comes from `table_project_records` (the Table Editor backend):
// troops/items with atlas-decoded fields. Mesh resolution searches the
// workspace BRF files by mesh name (`parseBrfSummary`, cached per panel);
// rendering goes through the shared `BrfMeshScene` viewport. Editing lives
// in the Table Editor — this panel is preview + inspection.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Eye, EyeOff, RefreshCw, Search, Table, User } from "lucide-react";
import {
  api,
  inTauri,
  type BrfSummary,
  type TableField,
  type TableProjectRecordsResult,
  type TableRecord,
  type TableSchemaField,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import BrfMeshScene, { type BrfSceneMesh } from "../../components/BrfMeshScene";

const TROOP_RENDER_CAP = 400;
const BRF_SEARCH_CAP = 400;

function troopKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.id}`;
}

function fieldOf(record: TableRecord, name: string): TableField | undefined {
  return record.fields.find((f) => f.name === name);
}

function displayText(field: TableField | undefined): string {
  if (!field) return "";
  if (typeof field.value === "string") return field.value;
  if (typeof field.value === "number") return String(field.value);
  return field.text;
}

/** Packed `bits` part values when the decoded number arrived exact, else
 *  parsed from the struct text (same approach as the Table Editor). */
function partValues(field: TableField, schemaField: TableSchemaField): Map<string, string> {
  const out = new Map<string, string>();
  if (typeof field.value === "number" && Number.isSafeInteger(field.value)) {
    const v = BigInt(field.value);
    for (const part of schemaField.parts) {
      const mask = (1n << BigInt(part.width)) - 1n;
      out.set(part.name, ((v >> BigInt(part.shift)) & mask).toString());
    }
    return out;
  }
  return parseStructText(field.text);
}

function splitTopLevel(s: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let inStr = false;
  let esc = false;
  let cur = "";
  for (const ch of s) {
    if (inStr) {
      cur += ch;
      if (esc) esc = false;
      else if (ch === "\\") esc = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (ch === '"') {
      inStr = true;
      cur += ch;
      continue;
    }
    if (ch === "{" || ch === "[" || ch === "(") depth += 1;
    else if (ch === "}" || ch === "]" || ch === ")") depth -= 1;
    if (ch === "," && depth === 0) {
      parts.push(cur);
      cur = "";
      continue;
    }
    cur += ch;
  }
  if (cur.trim()) parts.push(cur);
  return parts;
}

function parseStructText(text: string): Map<string, string> {
  const out = new Map<string, string>();
  const t = text.trim();
  if (!t.startsWith("{") || !t.endsWith("}")) return out;
  for (const item of splitTopLevel(t.slice(1, -1))) {
    const trimmed = item.trim();
    const sp = trimmed.indexOf(" ");
    if (sp > 0) out.set(trimmed.slice(0, sp), trimmed.slice(sp + 1).trim());
  }
  return out;
}

/** String refs of a list-ish field value (atlas `{"list":[…]}` or a plain
 *  array; tuple elements contribute their first string). */
function refsOf(field: TableField | undefined): string[] {
  if (!field) return [];
  const collect = (v: unknown, out: string[]): void => {
    if (typeof v === "string") {
      out.push(v);
    } else if (Array.isArray(v)) {
      for (const item of v) collect(item, out);
    } else if (v !== null && typeof v === "object") {
      const list = (v as { list?: unknown }).list;
      if (Array.isArray(list)) collect(list, out);
    }
  };
  const out: string[] = [];
  collect(field.value, out);
  if (out.length > 0) return out;
  // Written-only fallback: first token of each bracketed group in the text.
  return splitTopLevel(field.text.replace(/^\[/, "").replace(/\]$/, ""))
    .map((part) => {
      const first = splitTopLevel(part)[0] ?? "";
      return first.trim().replace(/^[\s(\[]+/, "").replace(/["\]]+$/, "");
    })
    .filter((s) => s.length > 0);
}

/** Mesh names of an item's `meshes` field (list of `[mesh, scale]` tuples). */
function meshNamesOf(item: TableRecord | undefined): string[] {
  const field = item ? fieldOf(item, "meshes") : undefined;
  if (!field) return [];
  const names: string[] = [];
  const walk = (v: unknown): void => {
    if (Array.isArray(v)) {
      if (v.length > 0 && typeof v[0] === "string") names.push(v[0]);
      else for (const item2 of v) walk(item2);
    } else if (v !== null && typeof v === "object") {
      const list = (v as { list?: unknown }).list;
      if (Array.isArray(list)) walk(list);
    }
  };
  walk(field.value);
  if (names.length > 0) return names;
  for (const part of splitTopLevel(field.text.replace(/^\[/, "").replace(/\]$/, ""))) {
    const first = (splitTopLevel(part)[0] ?? "").trim().replace(/^[\s(\[]+/, "").replace(/["\]]+$/, "");
    if (first) names.push(first);
  }
  return names;
}

/** Atlas inventory refs (`itm_x`, `item.x`) -> project item id (`x`). */
function itemIdCandidates(ref: string): string[] {
  const out = [ref];
  if (ref.startsWith("item.")) out.push(ref.slice("item.".length));
  if (ref.startsWith("itm_")) out.push(ref.slice("itm_".length));
  return out;
}


type PreviewState =
  | { status: "searching" }
  | { status: "found"; path: string; meshName: string }
  | { status: "notfound" }
  | { status: "error"; message: string };

export default function CharacterPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, openPanel, pushConsole } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [previews, setPreviews] = useState<Record<string, PreviewState>>({});
  const [sceneError, setSceneError] = useState<string | null>(null);
  const runRef = useRef(0);
  const searchRunRef = useRef(0);
  const summariesRef = useRef<Map<string, BrfSummary>>(new Map());
  const brfPathsRef = useRef<string[] | null>(null);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    try {
      const result = await api.tableProjectRecords(workspace);
      if (stale()) return;
      setData(result);
      setError(null);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
  }, [load]);

  const troops = useMemo(() => data?.tables.troops ?? [], [data]);
  const itemsById = useMemo(() => {
    const map = new Map<string, TableRecord>();
    for (const item of data?.tables.items ?? []) {
      map.set(item.id, item);
      map.set(`itm_${item.id}`, item);
      map.set(`item.${item.id}`, item);
    }
    return map;
  }, [data]);

  const needle = filter.trim().toLowerCase();
  const filteredTroops = needle
    ? troops.filter(
        (t) =>
          t.id.toLowerCase().includes(needle) ||
          displayText(fieldOf(t, "name")).toLowerCase().includes(needle),
        )
    : troops;
  const selected: TableRecord | null =
    troops.find((t) => troopKey(t) === selectedKey) ?? filteredTroops[0] ?? troops[0] ?? null;

  const troopsSchema = data?.schemas.find((s) => s.table === "troops");
  const itemsSchema = data?.schemas.find((s) => s.table === "items");

  const resolveProjectFile = (file: string): string => {
    const norm = file.trim().replace(/\\/g, "/");
    if (!workspace || norm === "") return norm;
    if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    return norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
  };

  const ensureBrfPaths = async (): Promise<string[]> => {
    if (brfPathsRef.current) return brfPathsRef.current;
    if (!workspace) return [];
    const listing = await api.listFiles(workspace);
    const paths = listing.entries
      .filter((e) => e.kind === "file" && e.ext === "brf")
      .map((e) => e.path)
      .slice(0, BRF_SEARCH_CAP);
    brfPathsRef.current = paths;
    return paths;
  };

  const togglePreview = async (troop: TableRecord, ref: string, meshName: string) => {
    const key = `${troopKey(troop)}::${ref}::${meshName}`;
    const current = previews[key];
    if (current && current.status === "found") {
      setPreviews((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
      return;
    }
    if (current?.status === "searching") return;
    const run = ++searchRunRef.current;
    setPreviews((prev) => ({ ...prev, [key]: { status: "searching" } }));
    try {
      const paths = await ensureBrfPaths();
      for (const path of paths) {
        if (searchRunRef.current !== run) return;
        let summary = summariesRef.current.get(path);
        if (!summary) {
          try {
            summary = await api.parseBrfSummary(path);
            summariesRef.current.set(path, summary);
          } catch {
            continue;
          }
        }
        if (summary.meshes.some((m) => m.name === meshName)) {
          if (searchRunRef.current !== run) return;
          setPreviews((prev) => ({
            ...prev,
            [key]: { status: "found", path, meshName },
          }));
          pushConsole(`✔ Mesh bulundu: ${meshName} (${path})`);
          return;
        }
      }
      if (searchRunRef.current === run) {
        setPreviews((prev) => ({ ...prev, [key]: { status: "notfound" } }));
        pushConsole(`✖ Mesh BRF'lerde bulunamadı: ${meshName}`);
      }
    } catch (e: unknown) {
      if (searchRunRef.current === run) {
        setPreviews((prev) => ({
          ...prev,
          [key]: { status: "error", message: e instanceof Error ? e.message : String(e) },
        }));
      }
    }
  };

  const sceneMeshes: BrfSceneMesh[] = useMemo(() => {
    const out: BrfSceneMesh[] = [];
    for (const [key, state] of Object.entries(previews)) {
      if (state.status === "found") {
        out.push({ key, path: state.path, meshName: state.meshName });
      }
    }
    return out;
  }, [previews]);

  const statChips = (troop: TableRecord): Array<{ label: string; value: string }> => {
    const attributes = fieldOf(troop, "attributes");
    const schemaField = troopsSchema?.fields.find((f) => f.name === "attributes");
    if (!attributes || !schemaField) return [];
    const parts = partValues(attributes, schemaField);
    const order = ["strength", "agility", "intelligence", "charisma", "level"];
    return order
      .filter((name) => parts.has(name))
      .map((name) => ({ label: name, value: parts.get(name) ?? "" }));
  };

  const itemStatsLine = (item: TableRecord): string => {
    const stats = fieldOf(item, "item_stats");
    const schemaField = itemsSchema?.fields.find((f) => f.name === "item_stats");
    if (!stats || !schemaField) return "";
    const parts = partValues(stats, schemaField);
    const shown: string[] = [];
    for (const part of schemaField.parts) {
      const v = parts.get(part.name);
      if (v && v !== "0") shown.push(`${part.name} ${v}`);
    }
    return shown.slice(0, 8).join(" · ");
  };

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
      <div className="uw-toolbar">
        <User size={14} color="var(--muted)" />
        <span className="uw-toolbar-title">Karakter Stüdyosu</span>
        {data ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {troops.length} asker
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Askerleri yeniden oku"
          }
          onClick={() => void load()}
        >
          <RefreshCw size={12} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda Karakter Stüdyosu çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Askerler ve ekipmanları, açık UW projesinin kayıtlarından gelir."
        />
      ) : loading && !data ? (
        <CenterNote icon="info" title="Askerler okunuyor…" body="Proje .uw dosyaları ayrıştırılıyor." />
      ) : error && !data ? (
        <CenterNote icon="error" title="Askerler okunamadı." body={error} />
      ) : !data ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <div className="uw-split">
          {/* Left pane: troop roster */}
          <div className="uw-pane-list" style={{ width: 242 }}>
            <div style={{ padding: "10px 10px 8px", borderBottom: "1px solid var(--border)" }}>
              <div className="uw-search">
                <Search size={13} color="var(--faint)" style={{ flexShrink: 0 }} />
                <input
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  placeholder="Asker ara…"
                />
              </div>
            </div>
            <div className="uw-scroll" style={{ padding: "6px 0" }}>
              {filteredTroops.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "12px 14px" }}>
                  {troops.length === 0 ? "Projede asker kaydı yok." : "Eşleşen asker yok."}
                </div>
              ) : (
                filteredTroops.slice(0, TROOP_RENDER_CAP).map((t) => {
                  const key = troopKey(t);
                  const isSelected = selected !== null && troopKey(selected) === key;
                  const tName = displayText(fieldOf(t, "name")) || t.id;
                  const lvlChip = statChips(t).find((c) => c.label === "level");
                  return (
                    <div
                      key={key}
                      role="button"
                      tabIndex={0}
                      title={`${t.file}:${t.line}`}
                      className={`uw-list-row ${isSelected ? "selected" : ""}`}
                      style={{ flexDirection: "column", alignItems: "stretch", gap: 2 }}
                      onClick={() => setSelectedKey(key)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setSelectedKey(key);
                        }
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                        <span
                          style={{
                            flex: 1,
                            minWidth: 0,
                            fontSize: 12.5,
                            fontWeight: 600,
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {tName}
                        </span>
                        {lvlChip && (
                          <span className="uw-badge" style={{ fontSize: 10.5, height: 18 }}>
                            Sv.{lvlChip.value}
                          </span>
                        )}
                      </div>
                      <span
                        className="mono"
                        style={{
                          fontSize: 11,
                          color: "var(--faint)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {t.id}
                      </span>
                    </div>
                  );
                })
              )}
              {filteredTroops.length > TROOP_RENDER_CAP && (
                <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "6px 14px" }}>
                  +{filteredTroops.length - TROOP_RENDER_CAP} asker daha — aramayı daraltın.
                </div>
              )}
            </div>
          </div>

          {/* Clean minimal troop sheet — 3D stage appears only when a mesh is actually previewed */}
          {!selected ? (
            <CenterNote icon="info" title="İncelemek için soldan bir asker seçin." />
          ) : (
            <div className="uw-pane-detail uw-scroll" style={{ padding: "20px 26px 32px" }}>
              <div style={{ maxWidth: 880, display: "flex", flexDirection: "column", gap: 20 }}>
                {!data.coreProject && troops.length === 0 && (
                  <div className="uw-banner uw-banner-warn">
                    Bu klasör bir UW projesi değil — asker kayıtları main.uw + features/ projesinde listelenir.
                  </div>
                )}
                {selected.error && (
                  <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                    {selected.error}
                  </div>
                )}

                {/* Minimal header row */}
                <div style={{ display: "flex", alignItems: "baseline", gap: 10, paddingBottom: 12, borderBottom: "1px solid var(--border)", flexWrap: "wrap" }}>
                  <h2 className="uw-heading" style={{ margin: 0, fontSize: 18 }}>
                    {displayText(fieldOf(selected, "name")) || selected.id}
                  </h2>
                  <span className="mono" style={{ fontSize: 12, color: "var(--muted)" }}>
                    {selected.id}
                  </span>
                  <span style={{ flex: 1 }} />
                  <span className="mono" style={{ fontSize: 11.5, color: "var(--faint)" }}>
                    {selected.file}:{selected.line}
                  </span>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    onClick={() => openEditor(resolveProjectFile(selected.file), selected.line)}
                  >
                    Kodu Aç
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    onClick={() => openPanel("tables", { title: "Tablo Editörü" })}
                  >
                    <Table size={11} />
                    Tabloda Düzenle
                  </button>
                </div>

                {/* Attributes strip (clean flat numbers, no SaaS progress bar clutter) */}
                {(() => {
                  const chips = statChips(selected);
                  const LABELS: Record<string, string> = {
                    level: "Seviye",
                    strength: "Güç",
                    agility: "Çeviklik",
                    intelligence: "Zekâ",
                    charisma: "Karizma",
                  };
                  const ordered = ["level", "strength", "agility", "intelligence", "charisma"]
                    .map((k) => chips.find((c) => c.label === k))
                    .filter((c): c is { label: string; value: string } => !!c);
                  return (
                    <div
                      style={{
                        display: "grid",
                        gridTemplateColumns: "repeat(auto-fit, minmax(110px, 1fr))",
                        gap: 1,
                        background: "var(--border)",
                        border: "1px solid var(--border)",
                        borderRadius: 6,
                        overflow: "hidden",
                      }}
                    >
                      {ordered.map((c) => (
                        <div
                          key={c.label}
                          style={{
                            padding: "10px 14px",
                            background: "var(--surface)",
                            display: "flex",
                            flexDirection: "column",
                            gap: 2,
                          }}
                        >
                          <span style={{ fontSize: 11.5, color: "var(--muted)" }}>{LABELS[c.label]}</span>
                          <span className="mono" style={{ fontSize: 18, fontWeight: 600, color: "var(--text-strong)" }}>
                            {c.value}
                          </span>
                        </div>
                      ))}
                    </div>
                  );
                })()}

                {/* Optional 3D preview — only rendered when user actually toggled a mesh */}
                {sceneMeshes.length > 0 && (
                  <div style={{ border: "1px solid var(--border)", borderRadius: 6, overflow: "hidden", background: "var(--surface-subtle)" }}>
                    <BrfMeshScene meshes={sceneMeshes} height={320} onError={(msg) => setSceneError(msg)} />
                  </div>
                )}
                {sceneError && (
                  <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                    Sahne: {sceneError}
                  </div>
                )}

                {/* Equipment table (2-column clean list, zero "Native" badge spam) */}
                {(() => {
                  const inv = refsOf(fieldOf(selected, "inventory"));
                  const prettyItem = (id: string) =>
                    id
                      .replace(/^itm_/, "")
                      .split("_")
                      .map((w) => (w ? w[0].toUpperCase() + w.slice(1) : ""))
                      .join(" ");
                  return (
                    <div>
                      <div style={{ fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
                        Ekipman ({inv.length})
                      </div>
                      {inv.length === 0 ? (
                        <div style={{ color: "var(--muted)", fontSize: 12.5 }}>Tanımlı ekipman yok.</div>
                      ) : (
                        <div
                          style={{
                            display: "grid",
                            gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))",
                            borderTop: "1px solid var(--border)",
                          }}
                        >
                          {inv.map((ref, i) => {
                            const item =
                              itemsById.get(ref) ??
                              itemIdCandidates(ref)
                                .map((c) => itemsById.get(c))
                                .find((v) => v !== undefined);
                            const meshNames = meshNamesOf(item);
                            const stats = item ? itemStatsLine(item) : "";
                            const title = item ? displayText(fieldOf(item, "name")) || item.id : prettyItem(ref);
                            return (
                              <div
                                key={`${ref}-${i}`}
                                style={{
                                  display: "flex",
                                  alignItems: "center",
                                  gap: 8,
                                  padding: "7px 10px",
                                  borderBottom: "1px solid var(--border)",
                                }}
                              >
                                <div style={{ flex: 1, minWidth: 0 }}>
                                  <div style={{ fontSize: 12.5, color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                    {title}
                                  </div>
                                  <div className="mono" style={{ fontSize: 11, color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                    {item ? item.id : ref}{stats ? ` · ${stats}` : ""}
                                  </div>
                                </div>
                                {item && meshNames.slice(0, 1).map((meshName) => {
                                  const pkey = `${troopKey(selected)}::${ref}::${meshName}`;
                                  const state = previews[pkey];
                                  const isOn = state?.status === "found";
                                  const disabled = state?.status === "searching";
                                  return (
                                    <button
                                      key={meshName}
                                      type="button"
                                      className={isOn ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
                                      disabled={disabled}
                                      onClick={() => void togglePreview(selected, ref, meshName)}
                                    >
                                      {isOn ? <EyeOff size={11} /> : <Eye size={11} />}
                                      {state?.status === "searching" ? "…" : state?.status === "notfound" ? "Yok" : "3B"}
                                    </button>
                                  );
                                })}
                              </div>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  );
                })()}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
