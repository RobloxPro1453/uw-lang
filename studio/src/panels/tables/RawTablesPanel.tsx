// Table Editor panel: schema-typed grid over the open UW project's record
// declarations (`new … like …` / record `override …`). Reads come from
// `table_project_records` (atlas-decoded effective values + written flags);
// saves splice edited values back through `table_save_record_fields`, which
// re-validates with the record layer before writing. Unsaved drafts are
// guarded (dirty paths + an exit guard asking before discard).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, RefreshCw, Save, Search } from "lucide-react";
import {
  api,
  dialogs,
  inTauri,
  type TableField,
  type TableInfo,
  type TableProjectRecordsResult,
  type TableRecord,
  type TableSaveFieldInput,
  type TableSchemaField,
} from "../../api";
import { quoteKitText, unquoteKitText } from "../../lib/kitText";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import SearchSelect from "../../components/SearchSelect";

const RECORD_RENDER_CAP = 400;

const inputStyle: CSSProperties = {
  flex: 1,
  minWidth: 0,
  height: 26,
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 2,
  boxShadow: "var(--input-inset)",
  padding: "0 8px",
  color: "var(--text-strong)",
  fontSize: "var(--fs-md)",
  fontFamily: "inherit",
  outline: "none",
};

function recordKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

/** Anchor a project-relative file at the workspace (same normalization the
 *  Problems/References panels apply). */
function resolveProjectFile(file: string, workspace: string | null): string {
  const norm = file.trim().replace(/\\/g, "/");
  if (norm === "" || !workspace) return norm;
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
}


/** Engine thousandths -> display decimal ("1500" -> "1.5"). */
function fmtMilli(value: number): string {
  const sign = value < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(value));
  const whole = Math.trunc(abs / 1000);
  const frac = String(abs % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${sign}${whole}.${frac}` : `${sign}${whole}`;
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

/** Packed-part values of a `bits` field: from the decoded number when it
 *  arrived exact (<= 2^53), else from the struct text, else empty. */
function partValues(field: TableField, schemaField: TableSchemaField): Map<string, string> {
  const out = new Map<string, string>();
  if (typeof field.value === "number" && Number.isSafeInteger(field.value)) {
    const v = BigInt(field.value);
    for (const part of schemaField.parts) {
      const mask = (1n << BigInt(part.width)) - 1n;
      const extracted = (v >> BigInt(part.shift)) & mask;
      out.set(part.name, extracted.toString());
    }
    return out;
  }
  return parseStructText(field.text);
}


type Drafts = Record<string, Record<string, string>>;

export default function TablesPanel(props: IDockviewPanelProps) {
  const { workspace, openEditor, pushConsole, registerGuard } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedTable, setSelectedTable] = useState("");
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [onlyWritten, setOnlyWritten] = useState(false);
  const runRef = useRef(0);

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

  // Klasör değişince eski projenin taslakları/seçimi yenisiyle karışmasın:
  // kayıt öncesi iki projenin verisi aynı anda ekranda durur.
  useEffect(() => {
    setDrafts({});
    setSelectedKey(null);
  }, [workspace]);

  // Keep the table/record selection valid across reloads.
  useEffect(() => {
    if (!data) return;
    const tablesWithRecords = Object.keys(data.tables).filter(
      (t) => (data.tables[t]?.length ?? 0) > 0,
    );
    const tableExists = data.schemas.some((s) => s.table === selectedTable);
    if (!tableExists) {
      setSelectedTable(tablesWithRecords[0] ?? data.schemas[0]?.table ?? "");
      setSelectedKey(null);
      return;
    }
    const records = data.tables[selectedTable] ?? [];
    if (selectedKey && !records.some((r) => recordKey(r) === selectedKey)) {
      setSelectedKey(null);
    }
  }, [data, selectedTable, selectedKey]);

  const schemaOf = useCallback(
    (table: string): TableInfo | undefined => data?.schemas.find((s) => s.table === table),
    [data],
  );

  const records = useMemo(
    () => (data && selectedTable ? (data.tables[selectedTable] ?? []) : []),
    [data, selectedTable],
  );
  const needle = filter.trim().toLowerCase();
  const filtered = needle
    ? records.filter((r) => `${r.kind}.${r.id}`.toLowerCase().includes(needle))
    : records;
  const selected: TableRecord | null =
    records.find((r) => recordKey(r) === selectedKey) ?? filtered[0] ?? records[0] ?? null;
  const selectedSchema = selected ? schemaOf(selectedTable) : undefined;

  // --- drafts -------------------------------------------------------------
  const initialFor = useCallback(
    (record: TableRecord, draftKey: string, tableName: string = selectedTable): string => {
      const field = record.fields.find((f) => f.name === draftKey);
      if (field) {
        if (field.ty === "text") {
          return typeof field.value === "string" ? field.value : unquoteKitText(field.text);
        }
        if (field.ty === "number_milli") {
          return typeof field.value === "number" ? fmtMilli(field.value) : field.text;
        }
        if (field.ty === "bool") {
          return field.value === true || field.value === 1 || field.text === "true"
            ? "true"
            : "false";
        }
        if (typeof field.value === "number") return String(field.value);
        if (typeof field.value === "string" && field.ty === "number_raw") return field.value;
        return field.text;
      }
      // bits part: "<pack>.<part>"
      const dot = draftKey.indexOf(".");
      if (dot > 0) {
        const packName = draftKey.slice(0, dot);
        const partName = draftKey.slice(dot + 1);
        const pack = record.fields.find((f) => f.name === packName);
        const packSchema = schemaOf(tableName)?.fields.find((f) => f.name === packName);
        if (pack && packSchema) {
          return partValues(pack, packSchema).get(partName) ?? "";
        }
      }
      return "";
    },
    [schemaOf, selectedTable],
  );

  const dirtyEntriesFor = useCallback(
    (key: string): Array<[string, string]> => {
      const record = records.find((r) => recordKey(r) === key);
      const recordDrafts = drafts[key];
      if (!record || !recordDrafts) return [];
      return Object.entries(recordDrafts).filter(
        ([draftKey, text]) => text !== initialFor(record, draftKey, selectedTable),
      );
    },
    [drafts, initialFor, records, selectedTable],
  );

  const dirtyKeys = useMemo(
    () => Object.keys(drafts).filter((k) => dirtyEntriesFor(k).length > 0),
    [drafts, dirtyEntriesFor],
  );
  const dirtyCount = dirtyKeys.reduce((n, k) => n + dirtyEntriesFor(k).length, 0);

  // Closure guard inspects unsaved drafts across ALL loaded tables, not just the
  // currently visible tab (editing table A then switching to table B stays protected).
  const allTablesDirtyCount = useMemo(() => {
    if (!data) return 0;
    let total = 0;
    for (const [tableName, tableRecords] of Object.entries(data.tables)) {
      for (const record of tableRecords) {
        const recordDrafts = drafts[recordKey(record)];
        if (!recordDrafts) continue;
        for (const [draftKey, text] of Object.entries(recordDrafts)) {
          if (text !== initialFor(record, draftKey, tableName)) total += 1;
        }
      }
    }
    return total;
  }, [data, drafts, initialFor]);

  const dirtyCountRef = useRef(allTablesDirtyCount);
  dirtyCountRef.current = allTablesDirtyCount;
  const panelId = props.api.id;

  // Exit guard scoped to closing this tab or closing the whole window.
  useEffect(() => {
    const unregister = registerGuard(async (reason, targetPanelId) => {
      if (dirtyCountRef.current === 0) return true;
      if (reason === "tab-close" && targetPanelId !== panelId) return true;
      if (reason === "photo-exit" || reason === "panel-open") return true;
      return dialogs.confirm(
        "Kaydedilmemiş tablo düzenlemeleri var.\nAtılırlarsa bu değişiklikler silinecek. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard, panelId]);

  const setDraft = (record: TableRecord, draftKey: string, text: string) => {
    const key = recordKey(record);
    setDrafts((prev) => ({
      ...prev,
      [key]: { ...(prev[key] ?? {}), [draftKey]: text },
    }));
    setSaveError(null);
  };

  const draftValue = (record: TableRecord, draftKey: string): string =>
    drafts[recordKey(record)]?.[draftKey] ?? initialFor(record, draftKey);

  // --- save ---------------------------------------------------------------
  const saveTextFor = (record: TableRecord, draftKey: string, raw: string): TableSaveFieldInput => {
    if (draftKey.includes(".")) {
      // bits part: backend names the packed parent from the schema
      return { name: draftKey.slice(draftKey.indexOf(".") + 1), text: raw.trim() };
    }
    const field = record.fields.find((f) => f.name === draftKey);
    if (field?.ty === "text") return { name: draftKey, text: quoteKitText(raw) };
    if (field?.ty === "number_milli") {
      const parsed = Number.parseFloat(raw);
      return {
        name: draftKey,
        text: Number.isFinite(parsed) ? String(Math.round(parsed * 1000)) : raw.trim(),
      };
    }
    return { name: draftKey, text: raw.trim() };
  };

  const saveSelected = async () => {
    if (!selected || !workspace || saving) return;
    if (selected.mode === "decompile") return; // salt-görüntüleme modu
    const key = recordKey(selected);
    const entries = dirtyEntriesFor(key);
    if (entries.length === 0) return;
    setSaving(true);
    setSaveError(null);
    try {
      const fields = entries.map(([draftKey, text]) => saveTextFor(selected, draftKey, text));
      await api.tableSaveRecordFields(
        workspace,
        selected.file,
        selected.mode,
        selected.kind,
        selected.id,
        fields,
      );
      setDrafts((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
      pushConsole(`✔ Tablo kaydı kaydedildi: ${selected.kind}.${selected.id} (${selected.file})`);
      notifyExplorerRefresh();
      await load();
    } catch (e: unknown) {
      const message = e instanceof Error ? e.message : String(e);
      setSaveError(message);
      pushConsole(`✖ Tablo kaydı kaydedilemedi: ${message}`);
    } finally {
      setSaving(false);
    }
  };

  const selectedDirtyCount = selected ? dirtyEntriesFor(recordKey(selected)).length : 0;

  // --- field rows ---------------------------------------------------------
  const renderScalarEditor = (record: TableRecord, field: TableField) => {
    const draftKey = field.name;
    const value = draftValue(record, draftKey);
    if (field.ty === "bool") {
      return (
        <input
          type="checkbox"
          checked={value === "true"}
          disabled={record.mode === "decompile"}
          onChange={(e) => setDraft(record, draftKey, e.target.checked ? "true" : "false")}
          style={{ accentColor: "var(--accent)", width: 14, height: 14, flexShrink: 0 }}
        />
      );
    }
    return (
      <input
        value={value}
        disabled={record.mode === "decompile"}
        onChange={(e) => setDraft(record, draftKey, e.target.value)}
        className={field.ty === "text" ? undefined : "mono"}
        style={{
          ...inputStyle,
          fontFamily: field.ty === "text" ? "inherit" : undefined,
          maxWidth: field.ty.startsWith("list:") || field.ty.startsWith("tuple:") ? 420 : undefined,
        }}
        spellCheck={false}
      />
    );
  };

  const renderField = (record: TableRecord, field: TableField) => {
    const schemaField = selectedSchema?.fields.find((f) => f.name === field.name);
    const isBits = field.ty === "bits" && schemaField && schemaField.parts.length > 0;
    const parts = isBits ? partValues(field, schemaField) : null;

    if (isBits && parts) {
      return (
        <div
          key={field.name}
          style={{
            borderBottom: "1px solid var(--border)",
            padding: "12px 16px",
            display: "flex",
            flexDirection: "column",
            gap: 8,
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>
              {field.name}
            </span>
            <span style={{ fontSize: "var(--fs-sm)", color: field.written ? "var(--link)" : "var(--faint)" }}>
              {field.written ? "yazılan" : "kalıtım"}
            </span>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }} className="uw-num">
              {schemaField.parts.length} alan
            </span>
            <span style={{ flex: 1 }} />
            <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              bits
            </span>
          </div>
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(auto-fill, minmax(154px, 1fr))",
              gap: 6,
            }}
          >
            {schemaField.parts.map((part) => {
              const draftKey = `${field.name}.${part.name}`;
              return (
                <div
                  key={part.name}
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: 3,
                  }}
                >
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 4 }}>
                    <span
                      className="mono"
                      title={part.name}
                      style={{
                        color: "var(--muted)",
                        fontSize: "var(--fs-sm)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {part.name}
                    </span>
                    <span className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-xs)", flexShrink: 0 }}>
                      {part.ty ?? "sayı"}
                    </span>
                  </div>
                  <input
                    value={draftValue(record, draftKey)}
                    disabled={record.mode === "decompile"}
                    onChange={(e) => setDraft(record, draftKey, e.target.value)}
                    className="uw-input mono"
                    style={{ height: 26, fontSize: "var(--fs-md)", padding: "0 7px", width: "100%" }}
                    spellCheck={false}
                  />
                </div>
              );
            })}
          </div>
        </div>
      );
    }

    return (
      <div
        key={field.name}
        style={{
          display: "grid",
          gridTemplateColumns: "180px 58px minmax(0, 1fr) 88px",
          alignItems: "center",
          gap: 10,
          padding: "6px 16px",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <span
          className="mono"
          title={field.name}
          style={{
            color: field.written ? "var(--text-strong)" : "var(--text)",
            fontSize: "var(--fs-md)",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {field.name}
        </span>
        <span
          style={{
            fontSize: "var(--fs-sm)",
            color: field.written ? "var(--link)" : "var(--faint)",
          }}
        >
          {field.written ? "yazılan" : "kalıtım"}
        </span>
        <div style={{ display: "flex", alignItems: "center", minWidth: 0 }}>
          {renderScalarEditor(record, field)}
        </div>
        <span
          className="mono"
          title={field.ty}
          style={{
            color: "var(--faint)",
            fontSize: "var(--fs-xs)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            textAlign: "right",
          }}
        >
          {field.ty.startsWith("flags:") ? "flags" : field.ty}
        </span>
      </div>
    );
  };

  const totalRecords = data
    ? Object.values(data.tables).reduce((n, rows) => n + rows.length, 0)
    : 0;

  return (
    <div className="uw-panel">
      {/* Single unified toolbar: only shown when an interactive workspace is loaded */}
      {inTauri && workspace && (
      <div className="uw-toolbar">
        {data && (
          <div style={{ width: 200 }}>
            <SearchSelect
              value={selectedTable}
              onChange={(val) => {
                setSelectedTable(val);
                setSelectedKey(null);
                setSaveError(null);
              }}
              height={26}
              searchPlaceholder="Tablo ara (parties, troops, items…)"
              options={data.schemas.map((s) => ({
                value: s.table,
                label: s.table,
                sublabel: `${data.tables[s.table]?.length ?? 0}`,
              }))}
            />
          </div>
        )}
        {data && (
          <div className="uw-search" style={{ width: 220, height: 26 }}>
            <Search size={12} color="var(--faint)" style={{ flexShrink: 0 }} />
            <input
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Kayıt ara (id)..."
            />
          </div>
        )}
        {data && (
          <span className="uw-toolbar-meta">
            {totalRecords} kayıt{dirtyCount > 0 ? ` · ${dirtyCount} değişiklik` : ""}
          </span>
        )}
        {data && (
          <span
            style={{
              fontSize: "var(--fs-sm)",
              color: data.atlasFound ? "var(--success)" : "var(--warning)",
              whiteSpace: "nowrap",
            }}
            title={
              data.atlasFound
                ? "Atlas bağlı: kalıtım değerleri ve yazma doğrulaması etkin"
                : "Atlas yok: kalıtım değerleri boş"
            }
          >
            {data.atlasFound ? "Atlas bağlı" : "Atlas yok"}
          </span>
        )}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={loading}
          onClick={() => void load()}
        >
          <RefreshCw size={12} />
          Yenile
        </button>
        <button
          type="button"
          className={selectedDirtyCount > 0 ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
          disabled={!selected || selectedDirtyCount === 0 || saving}
          onClick={() => void saveSelected()}
        >
          <Save size={12} />
          Kaydet{selectedDirtyCount > 0 ? ` (${selectedDirtyCount})` : ""}
        </button>
      </div>
      )}

      {!inTauri ? (
        <CenterNote icon="info" title="Tablo düzenleme masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Açık UW projesinin kayıt bildirimleri burada düzenlenir."
        />
      ) : loading && !data ? (
        <CenterNote icon="info" title="Kayıtlar okunuyor..." />
      ) : error && !data ? (
        <CenterNote icon="error" title="Kayıtlar okunamadı." body={error} />
      ) : !data ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <>
          {!data.coreProject && totalRecords === 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--surface-subtle)",
                color: "var(--warning)",
                fontSize: "var(--fs-md)",
              }}
            >
              Bu klasör UW projesi değil (kökte <span className="mono">main.uw</span> yok).
            </div>
          ) : null}
          {!data.coreProject && totalRecords > 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--surface-subtle)",
                color: "var(--muted)",
                fontSize: "var(--fs-md)",
              }}
            >
              Decompile çıktısı (salt okunur). Düzenlemek için UW projesi açın.
            </div>
          ) : null}

          {data.warnings.length > 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--surface-subtle)",
                color: "var(--warning)",
                fontSize: "var(--fs-sm)",
                userSelect: "text",
                lineHeight: 1.45,
              }}
            >
              {data.warnings.slice(0, 3).join("\n")}
              {data.warnings.length > 3 ? `\n(+${data.warnings.length - 3} uyarı daha)` : ""}
              {data.truncated ? "\nTarama üst sınıra ulaştı; liste kısaltıldı." : ""}
            </div>
          ) : null}

          {/* Body: record list + detail */}
          <div className="uw-split">
            <div className="uw-pane-list" style={{ width: 256 }}>
              <div className="uw-scroll" style={{ padding: "6px 0" }}>
              {filtered.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", padding: "12px 14px" }}>
                  {records.length === 0
                    ? "Bu tabloda proje kaydı yok."
                    : "Eşleşen kayıt yok."}
                </div>
              ) : (
                filtered.slice(0, RECORD_RENDER_CAP).map((r) => {
                  const key = recordKey(r);
                  const isSelected = selected !== null && recordKey(selected) === key;
                  const dirty = dirtyEntriesFor(key).length > 0;
                  return (
                    <div
                      key={key}
                      role="button"
                      tabIndex={0}
                      title={`${r.file}:${r.line}`}
                      className={`uw-list-row ${isSelected ? "selected" : ""}`}
                      onClick={() => {
                        setSelectedKey(key);
                        setSaveError(null);
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setSelectedKey(key);
                          setSaveError(null);
                        }
                      }}
                    >
                      <span
                        className="mono"
                        style={{
                          fontSize: "var(--fs-md)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          flex: 1,
                          minWidth: 0,
                        }}
                      >
                        {r.id}
                      </span>
                      {dirty ? (
                        <span title="Kaydedilmemiş düzenleme var" style={{ color: "var(--accent)", fontSize: "var(--fs-xs)" }}>
                          ●
                        </span>
                      ) : null}
                      {r.error ? (
                        <span title={r.error} style={{ display: "inline-flex" }}>
                          <AlertTriangle size={12} color="var(--error)" />
                        </span>
                      ) : null}
                      <span
                        className={r.mode === "new" ? "uw-badge uw-badge-accent" : "uw-badge"}
                        style={{ fontSize: "var(--fs-xs)", height: 18, padding: "0 6px" }}
                      >
                        {r.mode === "new" ? "yeni" : r.mode === "decompile" ? "decompile" : "override"}
                      </span>
                    </div>
                  );
                })
              )}
              {filtered.length > RECORD_RENDER_CAP ? (
                <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", padding: "6px 14px" }}>
                  +{filtered.length - RECORD_RENDER_CAP} kayıt daha (aramayı daraltın)
                </div>
              ) : null}
              </div>
            </div>

            <div className="uw-pane-detail">
              {!selected ? (
                <CenterNote icon="info" title="Düzenlemek için soldan bir kayıt seçin." />
              ) : (
                <>
                  {/* Flat sticky record header (no card box) */}
                  <div
                    style={{
                      flexShrink: 0,
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      flexWrap: "wrap",
                      padding: "8px 16px",
                      borderBottom: "1px solid var(--border)",
                      background: "var(--surface-subtle)",
                    }}
                  >
                    <span className="mono uw-heading" style={{ fontSize: "var(--fs-lg)" }}>
                      {selected.kind}.{selected.id}
                    </span>
                    <span className="uw-badge">
                      {selected.mode === "new"
                        ? selected.like
                          ? `like ${selected.like}`
                          : "sıfırdan"
                        : selected.mode === "decompile"
                          ? "decompile"
                          : "override"}
                    </span>
                    <div style={{ flex: 1 }} />
                    <div style={{ display: "flex", gap: 4 }}>
                      <button
                        type="button"
                        className={`uw-pill ${!onlyWritten ? "active" : ""}`}
                        style={{ height: 24, fontSize: "var(--fs-sm)" }}
                        onClick={() => setOnlyWritten(false)}
                      >
                        Tümü ({selected.fields.length})
                      </button>
                      <button
                        type="button"
                        className={`uw-pill ${onlyWritten ? "active" : ""}`}
                        style={{ height: 24, fontSize: "var(--fs-sm)" }}
                        onClick={() => setOnlyWritten(true)}
                      >
                        Yazılanlar ({selected.fields.filter((f) => f.written).length})
                      </button>
                    </div>
                    <span className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
                      {selected.file}:{selected.line}
                    </span>
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      title="Bildirim satırını editörde aç"
                      onClick={() =>
                        openEditor(
                          resolveProjectFile(selected.file, workspace),
                          selected.line,
                        )
                      }
                    >
                      Kodu Aç
                    </button>
                  </div>

                  <div className="uw-scroll">
                    {selected.error ? (
                      <div className="uw-banner uw-banner-error" style={{ margin: "10px 16px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
                        {selected.error}
                      </div>
                    ) : null}
                    {saveError ? (
                      <div className="uw-banner uw-banner-error" style={{ margin: "10px 16px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
                        Kaydedilemedi: {saveError}
                      </div>
                    ) : null}
                    {!data.atlasFound ? (
                      <div className="uw-banner uw-banner-warn" style={{ margin: "10px 16px 0" }}>
                        Atlas yok: yalnızca yazılan alanlar görünür.
                      </div>
                    ) : null}

                    {(() => {
                      const visibleFields = onlyWritten
                        ? selected.fields.filter((f) => f.written)
                        : selected.fields;
                      const scalarFields = visibleFields.filter((f) => {
                        const sf = selectedSchema?.fields.find((s) => s.name === f.name);
                        return !(f.ty === "bits" && sf && sf.parts.length > 0);
                      });
                      const groupFields = visibleFields.filter((f) => {
                        const sf = selectedSchema?.fields.find((s) => s.name === f.name);
                        return f.ty === "bits" && sf && sf.parts.length > 0;
                      });
                      return (
                        <>
                          {scalarFields.map((f) => renderField(selected, f))}
                          {groupFields.map((f) => renderField(selected, f))}
                        </>
                      );
                    })()}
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
