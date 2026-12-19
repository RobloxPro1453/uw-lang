// S08 generic schema-driven form for all 27 record tables. The field layout
// comes from the embedded kit schema DTO; `tableForms.ts` supplies Turkish
// labels/groups/notes and the few special widgets (typed party-template
// stacks editor, BRF mesh picker, code raw areas). Troops and Items keep
// their richer S06/S07 forms.

import { useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { Plus, RotateCcw, Save, SquareArrowOutUpRight, Trash2, X } from "lucide-react";
import type { TableField, TableRecord } from "../../api";
import SearchSelect, { type SearchSelectOption } from "../../components/SearchSelect";
import type { ItemBrfIndex } from "./itemBrfIndex";
import {
  checkableFlagConstants,
  elementDisplay,
  elementRawFromDisplay,
  enumOptionNames,
  initialDisplay,
  parseFieldType,
  parseFlagNamesFromText,
  parseMilliList,
  parsePartInt,
  parseRefListFromText,
  parseTemplateStacks,
  parseTextList,
  parseTupleElements,
  parseTypedTupleList,
  selectedEnumOption,
  serializeMilliList,
  serializeRefList,
  serializeTemplateStacks,
  serializeTextList,
  serializeTupleElements,
  serializeTypedTupleList,
  setEnumFlagText,
  toggleFlagText,
  flagsElementSource,
  tupleFlagNames,
  validateRecordInputs,
  type ComputedEdits,
  type EditorState,
  type FieldTypeDesc,
  type NewDraft,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";
import { metaFlagLabel, metaLabel, metaPartLabel, orderedGroups, type TableMeta } from "./tableForms";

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

const groupStyle: CSSProperties = {
  border: "1px solid var(--border)",
  borderRadius: 4,
  background: "var(--surface)",
  margin: "8px 12px 0",
  overflow: "hidden",
};

const groupHeader: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 8,
  padding: "6px 10px",
  borderBottom: "1px solid var(--border)",
  background: "var(--surface-subtle)",
  fontSize: "var(--fs-sm)",
  fontWeight: 700,
  letterSpacing: "0.03em",
  textTransform: "uppercase",
  color: "var(--muted)",
};

const rowStyle: CSSProperties = {
  display: "grid",
  gridTemplateColumns: "190px minmax(0, 1fr) 96px",
  alignItems: "start",
  gap: 8,
  padding: "5px 10px",
  borderBottom: "1px solid var(--border)",
};

const hintStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.35 };
const errorStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--error)", lineHeight: 1.35 };
const noteStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--warning)", lineHeight: 1.35 };

function emptyTypeDesc(): FieldTypeDesc {
  return { kind: "unknown", ty: "" };
}

function optionForCurrent(options: SearchSelectOption[], current: string): SearchSelectOption[] {
  const t = current.trim();
  if (!t || options.some((o) => o.value === t)) return options;
  return [...options, { value: t, label: t, sublabel: "mevcut değer" }];
}

function syntheticFlagsField(
  base: WorkshopSchemaField,
  constants: WorkshopSchemaField["flagConstants"],
  zero: string | null,
): WorkshopSchemaField {
  return { ...base, ty: "flags:", flagConstants: constants, enums: [], zero };
}

export interface SchemaFormProps {
  record: TableRecord;
  schema: WorkshopSchema;
  meta: TableMeta;
  editorKey: string;
  draft: NewDraft | null;
  isNative: boolean;
  readOnly: boolean;
  editor: EditorState;
  baseRecord: TableRecord | null;
  cleared: Record<string, true>;
  computed: ComputedEdits;
  warnings: Array<{ field?: string; text: string }>;
  saving: boolean;
  saveError: string | null;
  duplicate: boolean;
  brfIndex: ItemBrfIndex;
  getRefOptions: (table: string) => SearchSelectOption[];
  troopIndexOptions: SearchSelectOption[];
  onEdit: (draftKey: string, value: string, label: string) => void;
  onClearToggle: (fieldName: string, clear: boolean) => void;
  onSave: () => void;
  onOpenCode: () => void;
  onNativeOverride: () => void;
  onCancelDraft: () => void;
}

export default function SchemaForm(props: SchemaFormProps) {
  const {
    record,
    schema,
    meta,
    editorKey,
    draft,
    isNative,
    readOnly,
    editor,
    baseRecord,
    cleared,
    computed,
    warnings,
    saving,
    saveError,
    duplicate,
    brfIndex,
    getRefOptions,
    troopIndexOptions,
    onEdit,
    onClearToggle,
    onSave,
    onOpenCode,
    onNativeOverride,
    onCancelDraft,
  } = props;

  const locked = readOnly || isNative || record.mode === "decompile";
  const values = editor.values[editorKey] ?? {};
  const fieldOf = (name: string): TableField | undefined => record.fields.find((f) => f.name === name);
  const schemaOf = (name: string): WorkshopSchemaField | undefined => schema.fields.find((f) => f.name === name);
  const baseFieldOf = (name: string): TableField | undefined => baseRecord?.fields.find((f) => f.name === name);
  const [rawStacks, setRawStacks] = useState(false);

  const display = (sf: WorkshopSchemaField, partName?: string): string => {
    const field = fieldOf(sf.name);
    if (sf.ty === "bits" && partName) {
      const part = sf.parts.find((p) => p.name === partName);
      let raw = "";
      if (isNative) raw = initialDisplay(field, sf, partName);
      else if (cleared[sf.name]) raw = baseRecord ? initialDisplay(baseFieldOf(sf.name), sf, partName) : "";
      else {
        const init = initialDisplay(field, sf, partName);
        raw = values[`${sf.name}.${partName}`] ?? init;
      }
      if (part?.ty?.startsWith("flags:")) {
        if (raw.trim() === "" || raw.trim() === "0") return "[]";
        if (/^\d+$/.test(raw.trim())) {
          const nums = raw.trim();
          if (nums === "0") return "[]";
        }
      }
      if (part?.ty?.startsWith("ref:")) {
        if (raw.trim() === "" || raw.trim() === "0") return "";
      }
      return raw;
    }
    if (isNative) return initialDisplay(field, sf, partName);
    if (cleared[sf.name]) {
      return baseRecord ? initialDisplay(baseFieldOf(sf.name), sf, partName) : "";
    }
    const draftKey = partName ? `${sf.name}.${partName}` : sf.name;
    const initial = initialDisplay(field, sf, partName);
    return values[draftKey] ?? initial;
  };

  const initialFor = (sf: WorkshopSchemaField, partName?: string): string =>
    initialDisplay(fieldOf(sf.name), sf, partName);

  const fieldDirty = (sf: WorkshopSchemaField): boolean => {
    if (cleared[sf.name]) return true;
    if (sf.ty === "bits") {
      return sf.parts.some((p) => display(sf, p.name) !== initialFor(sf, p.name));
    }
    if (isNative) return false;
    return display(sf) !== initialFor(sf);
  };

  const badgeFor = (sf: WorkshopSchemaField) => {
    if (cleared[sf.name]) {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>Kalıtıma dönecek</span>;
    }
    if (fieldOf(sf.name)?.written) {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--link)" }}>Yazılan</span>;
    }
    if (!isNative && fieldDirty(sf)) {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--link)" }}>Yazılan</span>;
    }
    if (draft && draft.mode === "new") {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Kalıtım{draft.like ? `: ${draft.like}` : ""}</span>;
    }
    if (isNative) return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Native</span>;
    return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{record.mode === "override" ? "Native (değişmemiş)" : "Kalıtım"}</span>;
  };

  const clearButton = (sf: WorkshopSchemaField) => {
    if (isNative || record.mode === "decompile" || draft) return null;
    const canClear = fieldOf(sf.name)?.written === true && (record.mode === "override" || record.like != null);
    if (cleared[sf.name]) {
      return (
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 5px" }}
          title="Kalıtıma döndürmeyi iptal et"
          onClick={() => onClearToggle(sf.name, false)}
        >
          Vazgeç
        </button>
      );
    }
    if (!canClear) return null;
    return (
      <button
        type="button"
        className="uw-btn uw-btn-sm"
        style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 5px" }}
        title="Bu alanı bildirimden kaldır; Kaydet anında kalıtım değerine döner"
        onClick={() => onClearToggle(sf.name, true)}
      >
        <RotateCcw size={10} /> Kalıtıma döndür
      </button>
    );
  };

  const editLabel = (label: string) => `${label}: ${record.id}`;
  const setField = (sf: WorkshopSchemaField, value: string, label?: string) =>
    onEdit(sf.name, value, editLabel(label ?? metaLabel(meta, sf.name)));
  const setPart = (sf: WorkshopSchemaField, partName: string, value: string) =>
    onEdit(`${sf.name}.${partName}`, value, editLabel(`${metaLabel(meta, sf.name)} › ${metaPartLabel(meta, sf.name, partName)}`));

  const errors = useMemo(
    () => validateRecordInputs(schema, schema.table, (sf, part) => display(sf, part)),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [schema, editor, record, isNative, baseRecord, cleared],
  );
  const errorsFor = (fieldName: string) =>
    errors.filter((e) => e.field === fieldName || e.field.startsWith(`${fieldName}.`));

  const meshOptions = useMemo(() => {
    const names = new Set<string>();
    for (const file of brfIndex.files) for (const mesh of file.meshes) names.add(mesh);
    return Array.from(names)
      .sort((a, b) => a.localeCompare(b, "tr"))
      .map((name) => ({ value: name, label: name, sublabel: brfIndex.meshToBrf.get(name)?.split(/[\\/]/).pop() }));
  }, [brfIndex]);

  // --- flags widget -------------------------------------------------------
  const renderFlagChecks = (
    sf: WorkshopSchemaField,
    current: string,
    constants: WorkshopSchemaField["flagConstants"],
    zero: string | null,
    onChange: (next: string) => void,
    compact = false,
  ) => {
    const synth = syntheticFlagsField(sf, constants, zero);
    const names = new Set(parseFlagNamesFromText(current));
    const checkables = constants.filter((c) => c.bit !== null);
    if (constants.length === 0) {
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
          <span style={noteStyle}>Atlas bağlı değil: bayrak sabitleri yok; ham değer yazın.</span>
          <input
            value={current}
            disabled={locked}
            onChange={(e) => onChange(e.target.value)}
            className="mono"
            style={{ ...inputStyle, maxWidth: 320 }}
            spellCheck={false}
          />
        </div>
      );
    }
    return (
      <div style={{ display: "grid", gridTemplateColumns: compact ? "repeat(auto-fill, minmax(150px, 1fr))" : "repeat(auto-fill, minmax(190px, 1fr))", gap: compact ? 3 : 4 }}>
        {checkables.map((c) => (
          <label key={c.name} title={`${c.name} = ${c.value ?? 0}`} style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: compact ? 11 : 12 }}>
            <input
              type="checkbox"
              checked={names.has(c.name)}
              disabled={locked}
              onChange={() => onChange(toggleFlagText(current, c.name, synth))}
            />
            {metaFlagLabel(meta, c.name)}
          </label>
        ))}
        {zero ? (
          <span style={{ ...hintStyle, gridColumn: "1 / -1" }} title={zero}>
            Sıfır tabanı: <span className="mono">{zero}</span>
          </span>
        ) : null}
      </div>
    );
  };

  const renderFlagsField = (sf: WorkshopSchemaField, current: string, onChange: (next: string) => void) => {
    const names = parseFlagNamesFromText(current);
    const hasAtlas = sf.flagConstants.length > 0 || sf.enums.some((_, idx) => enumOptionNames(sf, idx).length > 0);
    if (!hasAtlas) {
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
          <span style={noteStyle}>Atlas bağlı değil: enum/sabit listeleri yok; ham değer yazın.</span>
          <input value={current} disabled={locked} onChange={(e) => onChange(e.target.value)} className="mono" style={{ ...inputStyle, maxWidth: 360 }} spellCheck={false} />
        </div>
      );
    }
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
        {sf.enums.map((group, idx) => {
          const options = enumOptionNames(sf, idx).map((name) => ({
            value: name,
            label: metaFlagLabel(meta, name),
            sublabel: name,
          }));
          const selected = selectedEnumOption(names, sf, idx) ?? "";
          return (
            <div key={`${group.prefix}-${idx}`} style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 130 }}>
                {group.prefix.replace(/_$/, "")}
              </span>
              <div style={{ width: 250, maxWidth: "100%" }}>
                <SearchSelect
                  value={selected}
                  options={options}
                  onChange={(v) => onChange(setEnumFlagText(current, sf, idx, v || null))}
                  height={26}
                  disabled={locked}
                  searchPlaceholder={`${group.prefix} ara...`}
                  placeholder="Seçilmedi"
                  allowCustom
                />
              </div>
              <span className="mono" style={hintStyle}>
                {group.prefix}* (maske {group.maskText})
              </span>
            </div>
          );
        })}
        {checkableFlagConstants(sf).length > 0 ? (
          <div>
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 3 }}>Bayraklar</div>
            {renderFlagChecks(sf, current, checkableFlagConstants(sf), sf.zero, onChange)}
          </div>
        ) : null}
      </div>
    );
  };

  // --- ref select ---------------------------------------------------------
  const renderRefSelect = (table: string, current: string, onChange: (next: string) => void, allowNone: boolean, disabled: boolean) => {
    const rawOptions = getRefOptions(table);
    const options: SearchSelectOption[] = [];
    if (allowNone) options.push({ value: "none", label: "0 · yok", sublabel: "none" });
    options.push(...rawOptions);
    const withCurrent = optionForCurrent(options, current);
    return (
      <SearchSelect
        value={current}
        options={withCurrent}
        onChange={onChange}
        height={26}
        disabled={disabled}
        searchPlaceholder={`${table} ara...`}
        placeholder="Seçin ya da yazın..."
        allowCustom
      />
    );
  };

  // --- generic value widget (used for scalar fields and tuple elements) ----
  const renderDescWidget = (
    desc: FieldTypeDesc,
    sf: WorkshopSchemaField,
    rawToken: string,
    onChange: (nextRaw: string) => void,
    disabled: boolean,
    label: string,
  ): React.ReactNode => {
    switch (desc.kind) {
      case "text":
        return (
          <input
            value={elementDisplay(desc, rawToken)}
            disabled={disabled}
            aria-label={label}
            onChange={(e) => onChange(elementRawFromDisplay(desc, e.target.value))}
            style={inputStyle}
            spellCheck={false}
          />
        );
      case "number_raw":
        return (
          <input
            value={rawToken.trim()}
            disabled={disabled}
            inputMode="numeric"
            aria-label={label}
            onChange={(e) => onChange(e.target.value.trim())}
            className="mono"
            style={{ ...inputStyle, maxWidth: 160 }}
            spellCheck={false}
          />
        );
      case "number_milli":
        return (
          <input
            value={rawToken.trim()}
            disabled={disabled}
            inputMode="decimal"
            aria-label={label}
            title="Ondalıklı değer (kayıt metni ondalık yazar)"
            onChange={(e) => onChange(e.target.value.replace(",", "."))}
            className="mono"
            style={{ ...inputStyle, maxWidth: 160 }}
            spellCheck={false}
          />
        );
      case "bool":
        return (
          <input
            type="checkbox"
            checked={rawToken.trim() === "true"}
            disabled={disabled}
            aria-label={label}
            onChange={(e) => onChange(e.target.checked ? "true" : "false")}
          />
        );
      case "ref": {
        const allowNone = sf.none === 0 || sf.default === 0 || sf.optional;
        return renderRefSelect(desc.table, rawToken.trim(), onChange, allowNone, disabled);
      }
      case "flags": {
        const constants = sf.flagConstants.filter((c) =>
          desc.prefixes.some((p) => c.name === p || (p.endsWith("_") && c.name.startsWith(p))),
        );
        if (constants.length === 0) {
          return (
            <input
              value={rawToken}
              disabled={disabled}
              aria-label={label}
              onChange={(e) => onChange(e.target.value)}
              className="mono"
              style={{ ...inputStyle, maxWidth: 280 }}
              spellCheck={false}
            />
          );
        }
        const names = new Set(tupleFlagNames(rawToken));
        return (
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
            {constants
              .filter((c) => c.bit !== null)
              .map((c) => (
                <label key={c.name} title={`${c.name} = ${c.value ?? 0}`} style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
                  <input
                    type="checkbox"
                    checked={names.has(c.name)}
                    disabled={disabled}
                    onChange={() => {
                      const next = new Set(names);
                      if (next.has(c.name)) next.delete(c.name);
                      else next.add(c.name);
                      onChange(flagsElementSource(Array.from(next)));
                    }}
                  />
                  {metaFlagLabel(meta, c.name)}
                </label>
              ))}
          </div>
        );
      }
      case "list": {
        const inner = desc.inner;
        if (inner.kind === "ref") {
          const ids = parseRefListFromText(rawToken);
          return (
            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 3 }}>
                {ids.length === 0 ? <span style={hintStyle}>Boş liste</span> : null}
                {ids.map((id, i) => (
                  <span key={`${id}-${i}`} className="uw-badge mono" style={{ fontSize: "var(--fs-xs)", gap: 4 }}>
                    {id}
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      style={{ height: 15, padding: "0 2px", border: "none", background: "transparent" }}
                      disabled={disabled}
                      aria-label={`${id} çıkar`}
                      onClick={() => onChange(serializeRefList(ids.filter((_, j) => j !== i)))}
                    >
                      <X size={9} />
                    </button>
                  </span>
                ))}
              </div>
              <div style={{ width: 190 }}>
                <SearchSelect
                  value=""
                  options={getRefOptions(inner.table)}
                  onChange={(v) => {
                    if (v.trim()) onChange(serializeRefList([...ids, v.trim()]));
                  }}
                  height={24}
                  disabled={disabled}
                  placeholder="+ Ekle..."
                  searchPlaceholder={`${inner.table} ara...`}
                />
              </div>
            </div>
          );
        }
        if (inner.kind === "text") {
          return (
            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              {parseTextList(rawToken).map((item, i) => (
                <div key={i} style={{ display: "flex", gap: 4 }}>
                  <input value={item} disabled={disabled} onChange={(e) => {
                    const items = parseTextList(rawToken);
                    items[i] = e.target.value;
                    onChange(serializeTextList(items));
                  }} style={inputStyle} />
                </div>
              ))}
              <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }} className="mono">
                {rawToken || "[]"}
              </div>
            </div>
          );
        }
        if (inner.kind === "number_milli") {
          const items = parseMilliList(rawToken);
          return (
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
              {items.map((item, i) => (
                <input
                  key={i}
                  value={item}
                  disabled={disabled}
                  onChange={(e) => {
                    const next = [...items];
                    next[i] = e.target.value;
                    onChange(serializeMilliList(next));
                  }}
                  className="mono"
                  style={{ ...inputStyle, width: 72, flex: "none" }}
                />
              ))}
            </div>
          );
        }
        return (
          <input value={rawToken} disabled={disabled} onChange={(e) => onChange(e.target.value)} className="mono" style={inputStyle} spellCheck={false} />
        );
      }
      case "tuple": {
        const elems = parseTupleElements(rawToken);
        while (elems.length < desc.elems.length) elems.push("");
        return (
          <div style={{ display: "flex", gap: 5, flexWrap: "wrap", alignItems: "center" }}>
            {desc.elems.map((elem, i) => (
              <div key={i} style={{ minWidth: elem.kind === "number_milli" || elem.kind === "number_raw" ? 78 : 128, flex: "1 1 90px", maxWidth: 220 }}>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginBottom: 1 }}>{i + 1}</div>
                {renderDescWidget(
                  elem,
                  sf,
                  elems[i] ?? "",
                  (next) => {
                    const copy = [...elems];
                    copy[i] = next;
                    onChange(serializeTupleElements(copy));
                  },
                  disabled,
                  `${label} ${i + 1}`,
                )}
              </div>
            ))}
          </div>
        );
      }
      default:
        return (
          <input value={rawToken} disabled={disabled} onChange={(e) => onChange(e.target.value)} className="mono" style={inputStyle} spellCheck={false} />
        );
    }
  };

  // --- list:tuple rows ----------------------------------------------------
  const renderTupleList = (sf: WorkshopSchemaField, desc: Extract<FieldTypeDesc, { kind: "list" }>, current: string) => {
    if (desc.inner.kind !== "tuple") return null;
    const tuple = desc.inner;
    const rows = parseTypedTupleList(current);
    const normalizeRows = (input: string[][]) =>
      input.map((row) =>
        tuple.elems.map((elem, i) => {
          const token = row[i] ?? "";
          return elem.kind === "flags" ? flagsElementSource(tupleFlagNames(token)) : token;
        }),
      );
    const setRows = (next: string[][], label: string) =>
      setField(sf, serializeTypedTupleList(normalizeRows(next)), `${metaLabel(meta, sf.name)} ${label}`);
    const columnLabels: string[] = tuple.elems.map((_, i) => {
      if (sf.name === "spawn_records") return i === 5 ? "Eşyalar" : `Alan ${i + 1}`;
      return `Sütun ${i + 1}`;
    });
    if (sf.name === "stacks") {
      columnLabels[0] = "Birlik";
      columnLabels[1] = "Sayı";
      columnLabels[2] = "Bayraklar (pmf_)";
    }
    if (sf.name === "relations") {
      columnLabels[0] = "Hedef fraksiyon";
      columnLabels[1] = "İlişki değeri";
    }
    if (sf.name === "face_keys") columnLabels.splice(0, 5, "1", "2", "3", "4", "Metin");
    if (sf.name === "voices") columnLabels.splice(0, 2, "Numara", "Metin");
    if (sf.name === "face_textures") columnLabels.splice(0, 4, "Doku", "Sayı", "Metin listesi", "Sayı listesi");
    const addDefaults = () =>
      tuple.elems.map((elem) => {
        if (elem.kind === "number_raw" || elem.kind === "number_milli") return "0";
        if (elem.kind === "text") return '""';
        if (elem.kind === "flags") return flagsElementSource([]);
        if (elem.kind === "list") return "[]";
        if (elem.kind === "ref") {
          const opts = getRefOptions(elem.table).filter((o) => o.value !== "none");
          return opts[0]?.value ?? "none";
        }
        return "0";
      });
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
        {rows.length > 0 ? (
          <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
            {rows.map((row, rIdx) => (
              <div
                key={rIdx}
                style={{
                  border: "1px solid var(--border)",
                  borderRadius: 3,
                  padding: "4px 5px",
                  background: "var(--surface-subtle)",
                  display: "flex",
                  flexDirection: "column",
                  gap: 3,
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                  <span className="mono" style={{ width: 22, fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    #{rIdx + 1}
                  </span>
                  <span style={{ flex: 1 }} />
                  {[
                    ["▲", -1, "yukarı taşı"],
                    ["▼", 1, "aşağı taşı"],
                    ["✕", 0, "satırı sil"],
                  ].map(([glyph, delta, title]) => (
                    <button
                      key={glyph}
                      type="button"
                      className="uw-btn uw-btn-sm"
                      style={{ height: 19, width: 20, padding: 0, justifyContent: "center", fontSize: "var(--fs-xs)" }}
                      disabled={locked || (delta === 0 ? false : rIdx + Number(delta) < 0 || rIdx + Number(delta) >= rows.length)}
                      title={String(title)}
                      aria-label={`${String(title)} (satır ${rIdx + 1})`}
                      onClick={() => {
                        const next = rows.map((r) => [...r]);
                        if (Number(delta) === 0) next.splice(rIdx, 1);
                        else {
                          const to = rIdx + Number(delta);
                          const tmp = next[rIdx]!;
                          next[rIdx] = next[to]!;
                          next[to] = tmp;
                        }
                        setRows(next, String(title));
                      }}
                    >
                      {String(glyph)}
                    </button>
                  ))}
                </div>
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  {tuple.elems.map((elem, cIdx) => {
                    const token = row[cIdx] ?? "";
                    return (
                      <div key={cIdx} style={{ display: "grid", gridTemplateColumns: "98px minmax(0, 1fr)", gap: 5, alignItems: "center" }}>
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{columnLabels[cIdx] ?? `Sütun ${cIdx + 1}`}</span>
                        {renderDescWidget(
                          elem,
                          sf,
                          token,
                          (nextToken) => {
                            const next = rows.map((r) => [...r]);
                            while (next[rIdx]!.length < tuple.elems.length) next[rIdx]!.push("");
                            next[rIdx]![cIdx] = nextToken;
                            setRows(next, `sütun ${cIdx + 1}`);
                          },
                          locked,
                          `${metaLabel(meta, sf.name)} satır ${rIdx + 1} sütun ${cIdx + 1}`,
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        ) : (
          <span style={hintStyle}>Liste boş.</span>
        )}
        <div>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={locked}
            onClick={() => setRows([...rows, addDefaults()], "satır ekle")}
          >
            <Plus size={11} /> Satır Ekle
          </button>
        </div>
      </div>
    );
  };

  // --- plain lists: list:ref, list:text, list:number_milli -----------------
  const renderListField = (sf: WorkshopSchemaField, desc: Extract<FieldTypeDesc, { kind: "list" }>, current: string) => {
    const inner = desc.inner;
    const label = metaLabel(meta, sf.name);
    const rowButtons = (index: number, count: number, onMove: (delta: number) => void, onRemove: () => void) => (
      <span style={{ display: "inline-flex", gap: 2 }}>
        {[
          ["▲", -1, "yukarı taşı"],
          ["▼", 1, "aşağı taşı"],
        ].map(([glyph, delta, title]) => (
          <button
            key={glyph}
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ height: 20, width: 20, padding: 0, justifyContent: "center", fontSize: "var(--fs-xs)" }}
            disabled={locked || index + Number(delta) < 0 || index + Number(delta) >= count}
            title={String(title)}
            aria-label={`${String(title)} (${index + 1})`}
            onClick={() => onMove(Number(delta))}
          >
            {String(glyph)}
          </button>
        ))}
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ height: 20, width: 20, padding: 0, justifyContent: "center" }}
          disabled={locked}
          title="satırı sil"
          aria-label={`satırı sil (${index + 1})`}
          onClick={onRemove}
        >
          <X size={10} />
        </button>
      </span>
    );
    if (inner.kind === "ref") {
      const ids = parseRefListFromText(current);
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          {ids.length === 0 ? <span style={hintStyle}>Liste boş.</span> : null}
          {ids.map((id, i) => (
            <div key={`${id}-${i}`} style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap" }}>
              <span className="uw-badge mono" style={{ fontSize: "var(--fs-xs)" }}>{id}</span>
              {rowButtons(
                i,
                ids.length,
                (delta) => {
                  const next = [...ids];
                  const to = i + delta;
                  const tmp = next[i]!;
                  next[i] = next[to]!;
                  next[to] = tmp;
                  setField(sf, serializeRefList(next), "sırala");
                },
                () => setField(sf, serializeRefList(ids.filter((_, j) => j !== i)), "çıkar"),
              )}
            </div>
          ))}
          <div style={{ width: 220 }}>
            <SearchSelect
              value=""
              options={getRefOptions(inner.table)}
              onChange={(v) => {
                if (v.trim()) setField(sf, serializeRefList([...ids, v.trim()]), "ekle");
              }}
              height={25}
              disabled={locked}
              placeholder="+ Ekle..."
              searchPlaceholder={`${inner.table} ara...`}
            />
          </div>
        </div>
      );
    }
    if (inner.kind === "text") {
      const items = parseTextList(current);
      const write = (next: string[], labelText: string) => setField(sf, serializeTextList(next), labelText);
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
          {items.length === 0 ? <span style={hintStyle}>Liste boş.</span> : null}
          {items.map((item, i) => (
            <div key={i} style={{ display: "flex", alignItems: "center", gap: 4 }}>
              <input
                value={item}
                disabled={locked}
                aria-label={`${label} ${i + 1}`}
                onChange={(e) => {
                  const next = [...items];
                  next[i] = e.target.value;
                  write(next, "düzenle");
                }}
                style={inputStyle}
                spellCheck={false}
              />
              {rowButtons(
                i,
                items.length,
                (delta) => {
                  const next = [...items];
                  const to = i + delta;
                  const tmp = next[i]!;
                  next[i] = next[to]!;
                  next[to] = tmp;
                  write(next, "sırala");
                },
                () => write(items.filter((_, j) => j !== i), "çıkar"),
              )}
            </div>
          ))}
          <div>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={locked}
              onClick={() => write([...items, ""], "satır ekle")}
            >
              <Plus size={11} /> Satır Ekle
            </button>
          </div>
        </div>
      );
    }
    if (inner.kind === "number_milli") {
      const items = parseMilliList(current);
      const write = (next: string[], labelText: string) => setField(sf, serializeMilliList(next), labelText);
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
          {items.length === 0 ? <span style={hintStyle}>Liste boş.</span> : null}
          {items.map((item, i) => (
            <div key={i} style={{ display: "flex", alignItems: "center", gap: 4 }}>
              <input
                value={item}
                disabled={locked}
                inputMode="decimal"
                aria-label={`${label} ${i + 1}`}
                onChange={(e) => {
                  const next = [...items];
                  next[i] = e.target.value.replace(",", ".");
                  write(next, "düzenle");
                }}
                className="mono"
                style={{ ...inputStyle, maxWidth: 120 }}
                spellCheck={false}
              />
              {rowButtons(
                i,
                items.length,
                (delta) => {
                  const next = [...items];
                  const to = i + delta;
                  const tmp = next[i]!;
                  next[i] = next[to]!;
                  next[to] = tmp;
                  write(next, "sırala");
                },
                () => write(items.filter((_, j) => j !== i), "çıkar"),
              )}
            </div>
          ))}
          <div>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={locked}
              onClick={() => write([...items, "0"], "satır ekle")}
            >
              <Plus size={11} /> Satır Ekle
            </button>
          </div>
        </div>
      );
    }
    return renderDescWidget(desc, sf, current, (v) => setField(sf, v), locked, label);
  };

  // --- typed party-template stacks editor ---------------------------------
  const renderTemplateStacks = (sf: WorkshopSchemaField, current: string) => {
    const rows = parseTemplateStacks(current);
    const setRows = (next: typeof rows, label: string) =>
      setField(sf, serializeTemplateStacks(next), `stacks ${label}`);
    const byIndex = new Map<string, SearchSelectOption>();
    for (const opt of troopIndexOptions) {
      byIndex.set(opt.value, opt);
    }
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
          <button
            type="button"
            className={`uw-pill ${!rawStacks ? "active" : ""}`}
            style={{ height: 22, fontSize: "var(--fs-xs)" }}
            onClick={() => setRawStacks(false)}
          >
            Tipli düzenleyici
          </button>
          <button
            type="button"
            className={`uw-pill ${rawStacks ? "active" : ""}`}
            style={{ height: 22, fontSize: "var(--fs-xs)" }}
            onClick={() => setRawStacks(true)}
          >
            Ham metin
          </button>
          <span style={{ ...noteStyle, flex: "1 1 220px" }}>{meta.notes.stacks ?? meta.notes[sf.name]}</span>
        </div>
        {rawStacks ? (
          <textarea
            value={current}
            disabled={locked}
            aria-label={metaLabel(meta, sf.name)}
            onChange={(e) => setField(sf, e.target.value)}
            rows={3}
            className="mono"
            style={{ ...inputStyle, height: "auto", padding: "4px 8px", lineHeight: 1.4 }}
            spellCheck={false}
          />
        ) : (
          <>
            {rows.length === 0 ? <span style={hintStyle}>Yığın yok ([]).</span> : null}
            {rows.map((row, rIdx) => {
              const opts = optionForCurrent(troopIndexOptions, row.troop);
              const mask = Number.parseInt(row.flagsMask || "0", 10) || 0;
              return (
                <div
                  key={rIdx}
                  style={{
                    border: "1px solid var(--border)",
                    borderRadius: 3,
                    padding: "4px 5px",
                    background: "var(--surface-subtle)",
                    display: "flex",
                    flexDirection: "column",
                    gap: 4,
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                    <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                      #{rIdx + 1} → {byIndex.get(row.troop)?.label ?? row.troop}
                    </span>
                    <span style={{ flex: 1 }} />
                    {[
                      ["▲", -1, "yukarı taşı"],
                      ["▼", 1, "aşağı taşı"],
                      ["✕", 0, "satırı sil"],
                    ].map(([glyph, delta, title]) => (
                      <button
                        key={glyph}
                        type="button"
                        className="uw-btn uw-btn-sm"
                        style={{ height: 19, width: 20, padding: 0, justifyContent: "center", fontSize: "var(--fs-xs)" }}
                        disabled={locked || (delta === 0 ? false : rIdx + Number(delta) < 0 || rIdx + Number(delta) >= rows.length)}
                        title={String(title)}
                        aria-label={`${String(title)} (yığın ${rIdx + 1})`}
                        onClick={() => {
                          const next = rows.map((r) => ({ ...r }));
                          if (Number(delta) === 0) next.splice(rIdx, 1);
                          else {
                            const to = rIdx + Number(delta);
                            const tmp = next[rIdx]!;
                            next[rIdx] = next[to]!;
                            next[to] = tmp;
                          }
                          setRows(next, String(title));
                        }}
                      >
                        {String(glyph)}
                      </button>
                    ))}
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "minmax(170px, 1.6fr) 64px 64px minmax(110px, 1fr)", gap: 5, alignItems: "center" }}>
                    <SearchSelect
                      value={row.troop}
                      options={opts}
                      onChange={(v) => {
                        const next = rows.map((r) => ({ ...r }));
                        next[rIdx] = { ...next[rIdx]!, troop: v };
                        setRows(next, "birlik");
                      }}
                      height={25}
                      disabled={locked}
                      allowCustom
                      searchPlaceholder="Birlik ara (ad / indeks)..."
                      placeholder="Birlik indeksi..."
                    />
                    <input
                      value={row.min}
                      disabled={locked}
                      inputMode="numeric"
                      aria-label={`Yığın ${rIdx + 1} en az`}
                      onChange={(e) => {
                        const next = rows.map((r) => ({ ...r }));
                        next[rIdx] = { ...next[rIdx]!, min: e.target.value };
                        setRows(next, "en az");
                      }}
                      className="mono"
                      style={{ ...inputStyle, padding: "0 4px" }}
                    />
                    <input
                      value={row.max}
                      disabled={locked}
                      inputMode="numeric"
                      aria-label={`Yığın ${rIdx + 1} en çok`}
                      onChange={(e) => {
                        const next = rows.map((r) => ({ ...r }));
                        next[rIdx] = { ...next[rIdx]!, max: e.target.value };
                        setRows(next, "en çok");
                      }}
                      className="mono"
                      style={{ ...inputStyle, padding: "0 4px" }}
                    />
                    <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
                      <input
                        type="checkbox"
                        checked={(mask & 1) !== 0}
                        disabled={locked}
                        onChange={(e) => {
                          const next = rows.map((r) => ({ ...r }));
                          const newMask = e.target.checked ? mask | 1 : mask & ~1;
                          next[rIdx] = { ...next[rIdx]!, flagsMask: String(newMask) };
                          setRows(next, "üye bayrağı");
                        }}
                      />
                      Esir (pmf_is_prisoner)
                    </label>
                  </div>
                </div>
              );
            })}
            <div>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                disabled={locked}
                onClick={() => {
                  const first = troopIndexOptions.find((o) => o.value !== "");
                  setRows(
                    [...rows, { troop: first?.value ?? "0", min: "1", max: "1", flagsMask: "0" }],
                    "yığın ekle",
                  );
                }}
              >
                <Plus size={11} /> Yığın Ekle
              </button>
            </div>
          </>
        )}
      </div>
    );
  };

  // --- scalar field row ---------------------------------------------------
  const renderFieldControl = (sf: WorkshopSchemaField, fieldMeta: FieldRowWrap) => {
    const desc = parseFieldType(sf.ty);
    const current = display(sf);
    const disabled = locked || fieldMeta.disabled;
    const widget = meta.widgets[sf.name];
    if (sf.name === "id") {
      return (
        <input
          value={record.id}
          readOnly
          disabled
          className="mono"
          style={{ ...inputStyle, maxWidth: 320, color: "var(--muted)" }}
          title="Kimlik salt okur; yeni kimlik için Çoğalt"
        />
      );
    }
    if (sf.ty === "bits") {
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          {sf.parts.map((part) => {
            const partRaw = display(sf, part.name);
            const partDesc = part.ty ? parseFieldType(part.ty) : emptyTypeDesc();
            const partLabel = metaPartLabel(meta, sf.name, part.name);
            const max = 2 ** part.width - 1;
            return (
              <div key={part.name} style={{ display: "grid", gridTemplateColumns: "150px minmax(0, 1fr)", gap: 6, alignItems: "center" }}>
                <span title={`${sf.name}.${part.name} · ${part.width} bit`} style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                  {partLabel}
                  <span className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}> {part.width}b</span>
                </span>
                {part.ty?.startsWith("flags:") && partDesc.kind === "flags" ? (
                  renderFlagChecks(
                    sf,
                    partRaw,
                    sf.flagConstants.filter((c) =>
                      partDesc.prefixes.some((p) => c.name === p || (p.endsWith("_") && c.name.startsWith(p))),
                    ),
                    null,
                    (v) => setPart(sf, part.name, v),
                    true,
                  )
                ) : partDesc.kind === "ref" ? (
                  renderRefSelect(partDesc.table, partRaw, (v) => setPart(sf, part.name, v), false, disabled)
                ) : (
                  <input
                    value={partRaw}
                    disabled={disabled}
                    inputMode="numeric"
                    aria-label={partLabel}
                    title={`${sf.name}.${part.name} · 0–${max}`}
                    onChange={(e) => setPart(sf, part.name, e.target.value)}
                    className="uw-input mono uw-num"
                    style={{ ...inputStyle, maxWidth: 140, borderColor: partRaw.trim() !== "" && !parsePartInt(partRaw, part.width).ok ? "var(--error)" : undefined }}
                    spellCheck={false}
                  />
                )}
              </div>
            );
          })}
        </div>
      );
    }
    if (widget === "template-stacks") return renderTemplateStacks(sf, current);
    if (sf.ty === "raw") {
      const multiline = widget === "raw-code" || sf.name === "triggers" || sf.name === "operations" || sf.name === "options" || sf.name === "conditions_block" || sf.name === "consequences_block" || sf.name === "operation_block" || sf.name === "animation_sequences" || sf.name === "ranks" || sf.name === "voice_over";
      return multiline ? (
        <textarea
          value={current}
          disabled={disabled}
          aria-label={metaLabel(meta, sf.name)}
          onChange={(e) => setField(sf, e.target.value)}
          rows={2}
          className="mono"
          style={{ ...inputStyle, height: "auto", padding: "4px 8px", lineHeight: 1.4 }}
          spellCheck={false}
        />
      ) : (
        <input value={current} disabled={disabled} onChange={(e) => setField(sf, e.target.value)} className="mono" style={inputStyle} spellCheck={false} />
      );
    }
    if (widget === "mesh") {
      const opts = optionForCurrent(meshOptions, current);
      const known = current.trim() ? brfIndex.meshToBrf.get(current.trim()) ?? null : null;
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
          <SearchSelect
            value={current}
            options={opts}
            onChange={(v) => setField(sf, v)}
            height={26}
            disabled={disabled}
            allowCustom
            searchPlaceholder="BRF mesh ara..."
            placeholder="Mesh adı yazın ya da seçin..."
          />
          {current.trim() ? (
            <span style={{ fontSize: "var(--fs-xs)", color: known ? "var(--success)" : brfIndex.loading ? "var(--faint)" : "var(--warning)" }}>
              {known ? `BRF: ${known.split(/[\\/]/).pop()}` : brfIndex.loading ? "BRF dosyaları taranıyor..." : brfIndex.files.length === 0 ? "Çalışma alanında .brf bulunamadı" : "Taranan BRF'lerde bulunamadı"}
            </span>
          ) : null}
        </div>
      );
    }
    if (widget === "audio") {
      return (
        <input
          value={current}
          disabled={disabled}
          aria-label={metaLabel(meta, sf.name)}
          onChange={(e) => setField(sf, e.target.value)}
          className="mono"
          style={inputStyle}
          spellCheck={false}
        />
      );
    }
    const multiline = widget === "textarea" || (["description", "dialog_text", "text", "field_2", "field_3"].includes(sf.name) && desc.kind === "text");
    if (desc.kind === "text") {
      if (multiline) {
        return (
          <textarea
            value={current}
            disabled={disabled}
            aria-label={metaLabel(meta, sf.name)}
            onChange={(e) => setField(sf, e.target.value)}
            rows={3}
            style={{ ...inputStyle, height: "auto", padding: "4px 8px", lineHeight: 1.45 }}
            spellCheck={false}
          />
        );
      }
      return (
        <input
          value={current}
          disabled={disabled}
          aria-label={metaLabel(meta, sf.name)}
          onChange={(e) => setField(sf, e.target.value)}
          style={inputStyle}
          spellCheck={false}
        />
      );
    }
    if (desc.kind === "number_raw") {
      if (widget === "color") {
        const parsed = normalizeColorNumber(current);
        return (
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
            <input
              value={current}
              disabled={disabled}
              inputMode="numeric"
              aria-label={metaLabel(meta, sf.name)}
              onChange={(e) => setField(sf, e.target.value)}
              className="mono"
              style={{ ...inputStyle, maxWidth: 180 }}
              spellCheck={false}
            />
            {parsed !== null ? (
              <span style={{ width: 16, height: 16, borderRadius: 3, border: "1px solid var(--border)", background: `#${parsed.toString(16).padStart(6, "0")}` }} />
            ) : null}
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
              Biçim doğrulanmadı (0xRRGGBB varsayımı)
            </span>
          </div>
        );
      }
      return (
        <input
          value={current}
          disabled={disabled}
          inputMode="numeric"
          aria-label={metaLabel(meta, sf.name)}
          onChange={(e) => setField(sf, e.target.value)}
          className="mono"
          style={{ ...inputStyle, maxWidth: 220 }}
          spellCheck={false}
        />
      );
    }
    if (desc.kind === "number_milli") {
      const isColor = widget === "color";
      const parsed = normalizeColorNumber(current);
      return (
        <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
          <input
            value={current}
            disabled={disabled}
            inputMode="decimal"
            aria-label={metaLabel(meta, sf.name)}
            title="Ondalıklı değer (kayıt metni ondalık yazar)"
            onChange={(e) => setField(sf, e.target.value.replace(",", "."))}
            className="mono"
            style={{ ...inputStyle, maxWidth: 180 }}
            spellCheck={false}
          />
          {isColor ? (
            <span style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
              {parsed !== null ? (
                <span style={{ width: 16, height: 16, borderRadius: 3, border: "1px solid var(--border)", background: `#${parsed.toString(16).padStart(6, "0")}` }} />
              ) : null}
              Biçim doğrulanmadı (0xRRGGBB varsayımı)
            </span>
          ) : null}
        </div>
      );
    }
    if (desc.kind === "ref") {
      const allowNone = sf.none === 0 || sf.default === 0;
      return renderRefSelect(desc.table, current, (v) => setField(sf, v), allowNone, disabled);
    }
    if (desc.kind === "flags") return renderFlagsField(sf, current, (v) => setField(sf, v));
    if (sf.ty.startsWith("list:tuple:") && desc.kind === "list" && desc.inner.kind === "tuple") {
      return renderTupleList(sf, desc, current);
    }
    if (desc.kind === "list") {
      return renderListField(sf, desc, current);
    }
    if (desc.kind === "tuple" || desc.kind === "bool") {
      return renderDescWidget(desc, sf, current, (v) => setField(sf, v), disabled, metaLabel(meta, sf.name));
    }
    return (
      <input value={current} disabled={disabled} onChange={(e) => setField(sf, e.target.value)} className="mono" style={inputStyle} spellCheck={false} />
    );
  };

  const fieldNames = schema.fields.map((f) => f.name);
  const groups = useMemo(() => orderedGroups(meta, fieldNames), [meta, schema]);

  const warningsByField = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const w of warnings) {
      const key = w.field ?? "";
      const list = map.get(key) ?? [];
      list.push(w.text);
      map.set(key, list);
    }
    return map;
  }, [warnings]);

  const titleName = (() => {
    const lf = schema.fields.find((f) => f.name === meta.listLabelField);
    if (!lf) return "";
    return lf.ty === "bits" ? "" : display(lf);
  })();

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, flex: 1, overflow: "hidden" }}>
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
          padding: "7px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
        }}
      >
        <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 700, color: "var(--text-strong)" }}>
          {record.id}
        </span>
        {titleName ? (
          <span style={{ fontSize: "var(--fs-md)", color: "var(--text)" }}>“{titleName}”</span>
        ) : null}
        <span className="uw-badge" title={record.like ? `like ${record.like}` : record.mode}>
          {draft
            ? draft.mode === "new"
              ? draft.like
                ? `taslak · like ${draft.like}`
                : "taslak · like none"
              : "taslak · override"
            : isNative
              ? "Native"
              : record.mode === "new"
                ? record.like
                  ? `like ${record.like}`
                  : "sıfırdan"
                : record.mode === "decompile"
                  ? "decompile"
                  : "override"}
        </span>
        {!isNative && !draft ? (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {record.file}:{record.line}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        {computed.dirtyParts > 0 ? (
          <span style={{ fontSize: "var(--fs-sm)", color: "var(--accent)" }}>{computed.dirtyParts} kirli alan</span>
        ) : null}
        {!isNative && !draft ? (
          <button type="button" className="uw-btn uw-btn-sm" title="Bildirim satırını editörde aç" onClick={onOpenCode}>
            <SquareArrowOutUpRight size={11} /> Kodu Aç
          </button>
        ) : null}
        {isNative && !readOnly ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            title="Bu Native kaydı ez (override); native.lock parmak izi izler"
            onClick={onNativeOverride}
          >
            <Plus size={11} /> Native'i Ez (override)
          </button>
        ) : null}
        {draft ? (
          <button type="button" className="uw-btn uw-btn-sm" title="Kaydedilmemiş taslağı iptal et (Del)" onClick={onCancelDraft}>
            <Trash2 size={11} /> Taslağı İptal Et
          </button>
        ) : null}
        {!isNative && !readOnly ? (
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={saving || (computed.edits.length === 0 && computed.clears.length === 0 && !draft)}
            title="Seçili kaydın kirli alanlarını .uw dosyasına yaz (Ctrl+S)"
            onClick={onSave}
          >
            <Save size={12} /> Kaydet{computed.dirtyParts > 0 ? ` (${computed.dirtyParts})` : ""}
          </button>
        ) : null}
      </div>

      {readOnly || record.mode === "decompile" ? (
        <div className="uw-banner uw-banner-warn" style={{ margin: "6px 12px 0" }}>
          Salt okur: decompile çıktısı ya da atlas yok. Alanlar görüntülenir, kaydetme kapalı.
        </div>
      ) : null}
      {record.error ? (
        <div className="uw-banner uw-banner-error" style={{ margin: "6px 12px 0", whiteSpace: "pre-wrap", userSelect: "text" }}>
          Kayıt katmanı: {record.error}
        </div>
      ) : null}
      {saveError ? (
        <div className="uw-banner uw-banner-error" style={{ margin: "6px 12px 0", whiteSpace: "pre-wrap", userSelect: "text" }}>
          Kaydedilemedi: {saveError}
        </div>
      ) : null}
      {duplicate ? (
        <div className="uw-banner uw-banner-error" style={{ margin: "6px 12px 0" }}>
          Çift tanım: aynı kimlik birden çok bildirimde geçiyor; kaydetme engellenir.
        </div>
      ) : null}
      {draft && draft.mode === "new" && draft.like === null && computed.missingRequired.length > 0 ? (
        <div className="uw-banner uw-banner-warn" style={{ margin: "6px 12px 0" }}>
          like none: zorunlu alanlar eksik — {computed.missingRequired.map((f) => metaLabel(meta, f)).join(", ")}.
        </div>
      ) : null}
      {errors.length > 0 ? (
        <div className="uw-banner uw-banner-error" style={{ margin: "6px 12px 0", whiteSpace: "pre-wrap" }}>
          {errors.slice(0, 4).map((e) => e.text).join("\n")}
          {errors.length > 4 ? `\n(+${errors.length - 4} doğrulama hatası)` : ""}
        </div>
      ) : null}

      <div className="uw-scroll" style={{ flex: 1, overflow: "auto", minHeight: 0, paddingBottom: 12 }}>
        {groups.map((group) => (
          <section key={group.id} style={groupStyle}>
            <div style={groupHeader}>
              {group.title}
              <span style={{ flex: 1 }} />
              <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", textTransform: "none", letterSpacing: 0, fontWeight: 400 }}>
                {group.fields.length} alan
              </span>
            </div>
            {group.hint ? <div style={{ ...hintStyle, padding: "4px 10px 0" }}>{group.hint}</div> : null}
            {group.fields.map((fieldName) => {
              const sf = schemaOf(fieldName);
              if (!sf) return null;
              const label = metaLabel(meta, sf.name);
              const note = meta.notes[sf.name];
              const hint = meta.hints[sf.name] ?? (sf.source ? `kaynak: ${sf.source}` : "");
              const fieldErrors = errorsFor(sf.name);
              const fieldWarnings = warningsByField.get(sf.name) ?? [];
              const isBits = sf.ty === "bits";
              return (
                <div key={sf.name} style={{ borderBottom: "1px solid var(--border)" }}>
                  <div style={rowStyle}>
                    <label title={`${sf.name}${sf.ty ? ` · ${sf.ty}` : ""}`} style={{ fontSize: "var(--fs-md)", color: "var(--text)", paddingTop: 3 }}>
                      {label}
                      <div className="mono" style={hintStyle}>
                        {sf.name}
                        {sf.parts.length > 0 ? ` · ${sf.parts.length} parça` : ""}
                      </div>
                    </label>
                    <div style={{ display: "flex", flexDirection: "column", gap: 3, minWidth: 0 }}>
                      {renderFieldControl(sf, { disabled: false })}
                      {hint ? <div style={hintStyle}>{hint}</div> : null}
                      {note ? <div style={noteStyle}>Not: {note}</div> : null}
                      {fieldErrors.map((e, i) => (
                        <div key={i} style={errorStyle}>{e.text}</div>
                      ))}
                      {fieldWarnings.map((w, i) => (
                        <div key={`w-${i}`} style={noteStyle}>{w}</div>
                      ))}
                    </div>
                    <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 3, paddingTop: 2 }}>
                      {badgeFor(sf)}
                      {clearButton(sf)}
                      {isBits ? null : null}
                    </div>
                  </div>
                </div>
              );
            })}
          </section>
        ))}
      </div>
    </div>
  );
}

interface FieldRowWrap {
  disabled: boolean;
}

function normalizeColorNumber(raw: string): number | null {
  const t = raw.trim();
  if (!t) return null;
  if (/^0x[0-9a-fA-F]+$/.test(t)) {
    const v = Number.parseInt(t.slice(2), 16);
    return Number.isFinite(v) && v <= 0xffffff ? v : null;
  }
  if (/^\d+$/.test(t)) {
    const v = Number.parseInt(t, 10);
    return Number.isFinite(v) && v <= 0xffffff ? v : null;
  }
  return null;
}

