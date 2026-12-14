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
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Eye, EyeOff, Info, RefreshCw, Search, Table, User } from "lucide-react";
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
import BrfMeshScene, { type BrfSceneMesh } from "../../components/BrfMeshScene";

const TROOP_RENDER_CAP = 400;
const BRF_SEARCH_CAP = 400;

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
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text" }}>{body}</span>
      ) : null}
    </div>
  );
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
        <User size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Karakter Stüdyosu</span>
        {data ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {troops.length} asker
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
                : "Askerleri yeniden oku"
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
        <>
          {/* Search row */}
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 6,
              margin: "8px 12px 0",
              background: "var(--input-bg)",
              border: "1px solid var(--input-border)",
              borderRadius: 4,
              padding: "0 8px",
              height: 27,
            }}
          >
            <Search size={13} color="var(--muted)" />
            <input
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Asker ara (id ya da ad)"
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

          {!data.coreProject && troops.length === 0 ? (
            <div
              style={{
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--warning)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              Bu klasör bir UW projesi değil (kökte <span className="mono">main.uw</span> yok) —
              derlenmiş ya da decompile klasörü görünüyor. Asker kayıtları,{" "}
              <span className="mono">main.uw</span> + <span className="mono">features/</span>{" "}
              yapısındaki UW projesinde listelenir.
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, display: "flex", marginTop: 8 }}>
            {/* Troop list */}
            <div
              style={{
                width: 252,
                flexShrink: 0,
                borderRight: "1px solid var(--border)",
                overflowY: "auto",
                padding: "4px 0",
              }}
            >
              {filteredTroops.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "10px 12px" }}>
                  {troops.length === 0 ? "Projede asker kaydı yok." : "Eşleşen asker yok."}
                </div>
              ) : (
                filteredTroops.slice(0, TROOP_RENDER_CAP).map((t) => {
                  const key = troopKey(t);
                  const isSelected = selected !== null && troopKey(selected) === key;
                  return (
                    <div
                      key={key}
                      role="button"
                      tabIndex={0}
                      title={`${t.file}:${t.line}`}
                      style={{
                        display: "flex",
                        alignItems: "baseline",
                        gap: 6,
                        padding: "4px 10px",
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
                      <span
                        className="mono"
                        style={{
                          fontSize: 12,
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          flex: 1,
                          minWidth: 0,
                        }}
                      >
                        {t.id}
                      </span>
                      <span
                        style={{
                          fontSize: 11.5,
                          color: "var(--muted)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          maxWidth: 110,
                        }}
                      >
                        {displayText(fieldOf(t, "name"))}
                      </span>
                    </div>
                  );
                })
              )}
              {filteredTroops.length > TROOP_RENDER_CAP ? (
                <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "6px 12px" }}>
                  +{filteredTroops.length - TROOP_RENDER_CAP} asker daha — aramayı daraltın.
                </div>
              ) : null}
            </div>

            {/* Detail */}
            <div style={{ flex: 1, minWidth: 0, overflowY: "auto" }}>
              {!selected ? (
                <CenterNote icon="info" title="İnlemek için soldan bir asker seçin." />
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "10px 12px 2px" }}>
                    <span className="mono" style={{ color: "var(--text-strong)", fontSize: 13.5, fontWeight: 600 }}>
                      {selected.id}
                    </span>
                    <span style={{ color: "var(--text)", fontSize: 13 }}>
                      {displayText(fieldOf(selected, "name"))}
                    </span>
                    <span style={{ flex: 1 }} />
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 11 }}>
                      {selected.file}:{selected.line}
                    </span>
                    <button
                      type="button"
                      title="Bildirim satırını editörde aç"
                      style={{ ...btnBase, height: 24, fontSize: 11.5 }}
                      onMouseEnter={(e) => btnHover(e, false, true)}
                      onMouseLeave={(e) => btnHover(e, false, false)}
                      onClick={() => openEditor(resolveProjectFile(selected.file), selected.line)}
                    >
                      Aç
                    </button>
                    <button
                      type="button"
                      title="Bu kaydı Tablo Editöründe düzenle"
                      style={{ ...btnBase, height: 24, fontSize: 11.5 }}
                      onMouseEnter={(e) => btnHover(e, false, true)}
                      onMouseLeave={(e) => btnHover(e, false, false)}
                      onClick={() => openPanel("tables", { title: "Tablo Editörü" })}
                    >
                      <Table size={12} />
                      Düzenle
                    </button>
                  </div>

                  {selected.error ? (
                    <div
                      style={{
                        margin: "6px 12px 0",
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
                      {selected.error}
                    </div>
                  ) : null}

                  {/* Stats */}
                  <div style={{ display: "flex", gap: 14, flexWrap: "wrap", padding: "8px 12px 0" }}>
                    {statChips(selected).map((chip) => (
                      <span key={chip.label} style={{ fontSize: 12 }}>
                        <span style={{ color: "var(--muted)" }}>{chip.label}</span>{" "}
                        <span className="mono" style={{ color: "var(--text-strong)", fontWeight: 500 }}>
                          {chip.value}
                        </span>
                      </span>
                    ))}
                    <span style={{ fontSize: 12 }}>
                      <span style={{ color: "var(--muted)" }}>yüz</span>{" "}
                      <span className="mono" style={{ color: "var(--text)", userSelect: "text" }}>
                        {displayText(fieldOf(selected, "face_code")) || "—"}
                        {displayText(fieldOf(selected, "face_code_2"))
                          ? ` / ${displayText(fieldOf(selected, "face_code_2"))}`
                          : ""}
                      </span>
                    </span>
                  </div>

                  {/* Equipment preview scene */}
                  <div style={{ padding: "12px 12px 0" }}>
                    <div style={{ position: "relative" }}>
                      <BrfMeshScene
                        meshes={sceneMeshes}
                        height={300}
                        onError={(msg) => setSceneError(msg)}
                      />
                      {sceneMeshes.length === 0 ? (
                        <div
                          style={{
                            position: "absolute",
                            inset: 0,
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "center",
                            color: "var(--muted)",
                            fontSize: 12,
                            pointerEvents: "none",
                            textAlign: "center",
                            padding: 12,
                          }}
                        >
                          Ekipmandan “Önizle”ye basın — mesh, açık projedeki BRF dosyalarında aranır.
                        </div>
                      ) : null}
                    </div>
                    {sceneError ? (
                      <div style={{ color: "var(--error)", fontSize: 12, padding: "6px 2px 0", userSelect: "text" }}>
                        Sahne: {sceneError}
                      </div>
                    ) : null}
                    <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "6px 2px 0", lineHeight: 1.5 }}>
                      Statik bindirme: ekipman meshleri aynı uzayda üst üste gösterilir —
                      iskelet pozu ve yüz morph önizlemesi bu sürümde yok (parser işi).
                    </div>
                  </div>

                  {/* Inventory */}
                  <div style={{ padding: "14px 12px 16px" }}>
                    <span style={{ color: "var(--text-strong)", fontSize: 12.5, fontWeight: 500 }}>
                      Ekipman ({refsOf(fieldOf(selected, "inventory")).length})
                    </span>
                    <div style={{ marginTop: 6, display: "flex", flexDirection: "column", gap: 2 }}>
                      {refsOf(fieldOf(selected, "inventory")).map((ref, i) => {
                        const item =
                          itemsById.get(ref) ??
                          itemIdCandidates(ref)
                            .map((c) => itemsById.get(c))
                            .find((v) => v !== undefined);
                        const meshNames = meshNamesOf(item);
                        const stats = item ? itemStatsLine(item) : "";
                        return (
                          <div
                            key={`${ref}-${i}`}
                            style={{
                              display: "flex",
                              alignItems: "center",
                              gap: 8,
                              padding: "4px 6px",
                              borderRadius: 3,
                            }}
                            onMouseEnter={(e) => rowHover(e, true)}
                            onMouseLeave={(e) => rowHover(e, false)}
                          >
                            <span className="mono" style={{ color: "var(--text)", fontSize: 12, minWidth: 0 }}>
                              {item ? item.id : ref}
                            </span>
                            <span
                              style={{
                                color: "var(--muted)",
                                fontSize: 12,
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                                whiteSpace: "nowrap",
                                flex: 1,
                                minWidth: 0,
                              }}
                            >
                              {item ? displayText(fieldOf(item, "name")) : "projede kayıt yok"}
                              {stats ? ` · ${stats}` : ""}
                            </span>
                            {meshNames.slice(0, 3).map((meshName) => {
                              const pkey = `${troopKey(selected)}::${ref}::${meshName}`;
                              const state = previews[pkey];
                              const isOn = state?.status === "found";
                              const disabled = !item || state?.status === "searching";
                              return (
                                <button
                                  key={meshName}
                                  type="button"
                                  disabled={disabled}
                                  title={
                                    !item
                                      ? "Eşya kaydı projede yok"
                                      : isOn
                                        ? `Önizlemeyi kaldır (${meshName})`
                                        : state?.status === "notfound"
                                          ? `Mesh BRF'lerde bulunamadı: ${meshName}`
                                          : state?.status === "error"
                                            ? state.message
                                            : `Mesh'i bul ve önizle: ${meshName}`
                                  }
                                  style={{
                                    ...btnBase,
                                    height: 24,
                                    fontSize: 11.5,
                                    opacity: disabled ? 0.55 : 1,
                                    cursor: disabled ? "default" : "pointer",
                                    color: isOn ? "var(--text-strong)" : "var(--text)",
                                    fontWeight: isOn ? 600 : 500,
                                  }}
                                  onMouseEnter={(e) => btnHover(e, disabled, true)}
                                  onMouseLeave={(e) => btnHover(e, disabled, false)}
                                  onClick={() => void togglePreview(selected, ref, meshName)}
                                >
                                  {isOn ? <EyeOff size={12} /> : <Eye size={12} />}
                                  {state?.status === "searching"
                                    ? "aranıyor"
                                    : state?.status === "notfound"
                                      ? "yok"
                                      : meshName}
                                </button>
                              );
                            })}
                          </div>
                        );
                      })}
                      {refsOf(fieldOf(selected, "inventory")).length === 0 ? (
                        <div style={{ color: "var(--muted)", fontSize: 12, padding: "4px 6px" }}>
                          Bu askerin kaydettiği ekipmanı (inventory) yok ya da okunamadı.
                        </div>
                      ) : null}
                    </div>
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
