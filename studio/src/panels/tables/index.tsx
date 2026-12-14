// Table Editor panel: schema-typed grid over the open UW project's record
// declarations (`new … like …` / record `override …`). Reads come from
// `table_project_records` (atlas-decoded effective values + written flags);
// saves splice edited values back through `table_save_record_fields`, which
// re-validates with the record layer before writing. Unsaved drafts are
// guarded (dirty paths + an exit guard asking before discard).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Info, RefreshCw, Save, Search, Table } from "lucide-react";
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
import { useStudio } from "../../store";

const RECORD_RENDER_CAP = 400;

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

const inputStyle: CSSProperties = {
  flex: 1,
  minWidth: 0,
  height: 26,
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 4,
  padding: "0 8px",
  color: "var(--text)",
  fontSize: 12.5,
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

function quoteKitText(s: string): string {
  const esc = s
    .replace(/\\/g, "\\\\")
    .replace(/"/g, '\\"')
    .replace(/\n/g, "\\n")
    .replace(/\t/g, "\\t");
  return `"${esc}"`;
}

function unquoteKitText(text: string): string {
  const t = text.trim();
  if (t.length < 2 || !t.startsWith('"') || !t.endsWith('"')) return t;
  // Single-pass decode: chained replaces would misread "\\n" (escaped
  // backslash + n) as backslash + newline.
  const inner = t.slice(1, -1);
  let out = "";
  for (let i = 0; i < inner.length; i += 1) {
    const c = inner[i];
    if (c === "\\" && i + 1 < inner.length) {
      const next = inner[i + 1] as string;
      out += next === "n" ? "\n" : next === "t" ? "\t" : next;
      i += 1;
    } else {
      out += c;
    }
  }
  return out;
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

type Drafts = Record<string, Record<string, string>>;

export default function TablesPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, pushConsole, registerGuard, setDirtyPaths } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedTable, setSelectedTable] = useState("");
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const runRef = useRef(0);
  const draftsRef = useRef(drafts);
  draftsRef.current = drafts;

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
    (record: TableRecord, draftKey: string): string => {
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
        const packSchema = schemaOf(selectedTable)?.fields.find((f) => f.name === packName);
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
        ([draftKey, text]) => text !== initialFor(record, draftKey),
      );
    },
    [drafts, initialFor, records],
  );

  const dirtyKeys = useMemo(
    () => Object.keys(drafts).filter((k) => dirtyEntriesFor(k).length > 0),
    [drafts, dirtyEntriesFor],
  );
  const dirtyCount = dirtyKeys.reduce((n, k) => n + dirtyEntriesFor(k).length, 0);

  // Dirty reporting + exit guard (ask before discarding drafts).
  useEffect(() => {
    const paths = dirtyKeys
      .map((k) => records.find((r) => recordKey(r) === k)?.file)
      .filter((f): f is string => !!f)
      .map((f) => resolveProjectFile(f, workspace));
    setDirtyPaths("tables", paths);
    return () => setDirtyPaths("tables", []);
  }, [dirtyKeys, records, setDirtyPaths, workspace]);

  useEffect(() => {
    const unregister = registerGuard(async () => {
      const hasDrafts = Object.values(draftsRef.current).some((m) =>
        Object.values(m).length > 0,
      );
      if (!hasDrafts) return true;
      return dialogs.confirm(
        "Kaydedilmemiş tablo düzenlemeleri var.\nAtılırlarsa bu değişiklikler silinecek. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard]);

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
    return (
      <div key={field.name} style={{ padding: "4px 12px" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span
            className="mono"
            style={{ color: "var(--text)", fontSize: 12, width: 170, flexShrink: 0 }}
          >
            {field.name}
          </span>
          <span
            style={{
              fontSize: 10.5,
              color: field.written ? "var(--accent)" : "var(--faint)",
              width: 52,
              flexShrink: 0,
            }}
          >
            {field.written ? "yazılan" : "kalıtım"}
          </span>
          {isBits ? (
            <span style={{ flex: 1, color: "var(--faint)", fontSize: 11.5, userSelect: "text" }}>
              {field.text || "—"}
            </span>
          ) : (
            renderScalarEditor(record, field)
          )}
          <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5, flexShrink: 0 }}>
            {field.ty}
          </span>
        </div>
        {isBits && parts
          ? schemaField.parts.map((part) => {
              const draftKey = `${field.name}.${part.name}`;
              return (
                <div
                  key={part.name}
                  style={{ display: "flex", alignItems: "center", gap: 8, padding: "3px 0 0 24px" }}
                >
                  <span
                    className="mono"
                    style={{ color: "var(--muted)", fontSize: 11.5, width: 156, flexShrink: 0 }}
                  >
                    {part.name}
                  </span>
                  <input
                    value={draftValue(record, draftKey)}
                    disabled={record.mode === "decompile"}
                    onChange={(e) => setDraft(record, draftKey, e.target.value)}
                    className="mono"
                    style={{ ...inputStyle, maxWidth: 160 }}
                    spellCheck={false}
                  />
                  <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5 }}>
                    {part.ty ?? "sayı"}
                  </span>
                </div>
              );
            })
          : null}
      </div>
    );
  };

  const totalRecords = data
    ? Object.values(data.tables).reduce((n, rows) => n + rows.length, 0)
    : 0;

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
        <Table size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Tablo Editörü</span>
        {data ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {totalRecords} kayıt
            {dirtyCount > 0 ? ` · ${dirtyCount} düzenleme` : ""}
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
                : "Proje kayıtlarını yeniden oku"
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
        <button
          type="button"
          disabled={!inTauri || !selected || selectedDirtyCount === 0 || saving}
          title={
            !selected
              ? "Önce bir kayıt seçin"
              : selectedDirtyCount === 0
                ? "Seçili kayıtta değişiklik yok"
                : "Değişiklikleri dosyaya yaz (doğrulamalı)"
          }
          style={{
            ...btnBase,
            opacity: !selected || selectedDirtyCount === 0 || saving ? 0.55 : 1,
            cursor: !selected || selectedDirtyCount === 0 || saving ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !selected || selectedDirtyCount === 0 || saving, true)}
          onMouseLeave={(e) => btnHover(e, !selected || selectedDirtyCount === 0 || saving, false)}
          onClick={() => void saveSelected()}
        >
          <Save size={13} />
          Kaydet{selectedDirtyCount > 0 ? ` (${selectedDirtyCount})` : ""}
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda tablo düzenleme çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Tablo Editörü, açık UW projesinin kayıt bildirimlerini (new / override) tipli alanlarla düzenler."
        />
      ) : loading && !data ? (
        <CenterNote icon="info" title="Kayıtlar okunuyor…" body="Proje .uw dosyaları ayrıştırılıyor." />
      ) : error && !data ? (
        <CenterNote icon="error" title="Kayıtlar okunamadı." body={error} />
      ) : !data ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <>
          {/* Toolbar: table picker + search */}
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
            <select
              value={selectedTable}
              onChange={(e) => {
                setSelectedTable(e.target.value);
                setSelectedKey(null);
                setSaveError(null);
              }}
              style={{
                height: 27,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                color: "var(--text)",
                fontSize: 12.5,
                fontFamily: "inherit",
                padding: "0 6px",
                maxWidth: 280,
              }}
            >
              {data.schemas.map((s) => (
                <option key={s.table} value={s.table}>
                  {s.table} ({data.tables[s.table]?.length ?? 0})
                </option>
              ))}
            </select>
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
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Kayıt ara (id)"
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
            <span
              style={{
                fontSize: 11.5,
                color: data.atlasFound ? "var(--success)" : "var(--warning)",
                whiteSpace: "nowrap",
              }}
              title={
                data.atlasFound
                  ? "Atlas bağlı: kalıtım değerleri ve yazma doğrulaması çalışıyor"
                  : "Atlas yok: kalıtım değerleri boş, yazma reddedilir (uw setup çalıştırın)"
              }
            >
              {data.atlasFound ? "● atlas bağlı" : "● atlas yok"}
            </span>
          </div>

          {!data.coreProject && totalRecords === 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--warning)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              Bu klasör bir UW projesi değil (kökte <span className="mono">main.uw</span> yok) —
              derlenmiş ya da decompile klasörü görünüyor. Kayıt düzenleme,{" "}
              <span className="mono">main.uw</span> + <span className="mono">features/</span>{" "}
              yapısındaki UW projesinde çalışır.
            </div>
          ) : null}
          {!data.coreProject && totalRecords > 0 ? (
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
              Decompile çıktısı okunuyor — kayıtlar <strong>salt görüntüleme</strong>; düzenlemek
              için UW projesini (main.uw + features/) açın.
            </div>
          ) : null}

          {data.warnings.length > 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--warning)",
                fontSize: 11.5,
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
          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            <div
              style={{
                width: 252,
                flexShrink: 0,
                borderRight: "1px solid var(--border)",
                overflowY: "auto",
                padding: "4px 0",
              }}
            >
              {filtered.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "10px 12px" }}>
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
                      style={{
                        display: "flex",
                        alignItems: "center",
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
                          fontSize: 12,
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
                        <span title="Kaydedilmemiş düzenleme var" style={{ color: "var(--accent)", fontSize: 10 }}>
                          ●
                        </span>
                      ) : null}
                      {r.error ? (
                        <span title={r.error} style={{ display: "inline-flex" }}>
                          <AlertTriangle size={12} color="var(--error)" />
                        </span>
                      ) : null}
                      <span
                        style={{
                          fontSize: 10.5,
                          color: r.mode === "new" ? "var(--accent)" : "var(--faint)",
                          flexShrink: 0,
                        }}
                      >
                        {r.mode === "new" ? "yeni" : r.mode === "decompile" ? "decompile" : "override"}
                      </span>
                    </div>
                  );
                })
              )}
              {filtered.length > RECORD_RENDER_CAP ? (
                <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "6px 12px" }}>
                  +{filtered.length - RECORD_RENDER_CAP} kayıt daha — aramayı daraltın.
                </div>
              ) : null}
            </div>

            <div style={{ flex: 1, minWidth: 0, overflowY: "auto" }}>
              {!selected ? (
                <CenterNote icon="info" title="Düzenlemek için soldan bir kayıt seçin." />
              ) : (
                <>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      padding: "10px 12px 6px",
                    }}
                  >
                    <span
                      className="mono"
                      style={{ color: "var(--text-strong)", fontSize: 13.5, fontWeight: 600 }}
                    >
                      {selected.kind}.{selected.id}
                    </span>
                    <span style={{ color: "var(--muted)", fontSize: 12 }}>
                      {selected.mode === "new"
                        ? selected.like
                          ? `like ${selected.like}`
                          : "sıfırdan"
                        : selected.mode === "decompile"
                          ? "decompile çıktısı"
                          : "override"}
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
                      onClick={() =>
                        openEditor(
                          resolveProjectFile(selected.file, workspace),
                          selected.line,
                        )
                      }
                    >
                      Aç
                    </button>
                  </div>

                  {selected.error ? (
                    <div
                      style={{
                        margin: "2px 12px 6px",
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
                  {saveError ? (
                    <div
                      style={{
                        margin: "2px 12px 6px",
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
                      Kaydedilemedi: {saveError}
                    </div>
                  ) : null}
                  {!data.atlasFound ? (
                    <div
                      style={{
                        margin: "2px 12px 6px",
                        padding: "6px 8px",
                        color: "var(--warning)",
                        fontSize: 12,
                      }}
                    >
                      Atlas yok — yalnızca yazılan alanlar görünür; kaydetme doğrulaması
                      atlas olmadan çalışmaz.
                    </div>
                  ) : null}

                  <div style={{ padding: "2px 0 14px" }}>
                    {selected.fields.map((f) => renderField(selected, f))}
                  </div>
                  <div style={{ padding: "0 12px 14px", color: "var(--faint)", fontSize: 11.5, lineHeight: 1.5 }}>
                    “yazılan” alanlar bu projede bildirimin içinde; “kalıtım” alanları like
                    tabanından gelir (düzenlerseniz bildirime yazılır). Kaydet, dosyayı
                    doğrulamadan geçirerek yazar.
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
