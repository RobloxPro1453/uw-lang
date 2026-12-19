// Middle column of the Record Workshop (S07): schema-driven Item form with
// Morgh Item Editor parity — identity, type/attachment enum selectors, flag,
// capability and modifier bitsets, value + 15 packed item stats, mesh list
// with BRF picker, raw triggers and sold-in faction refs. All controls read
// the schema DTO (labels, enum options, constants); the record layer still
// validates every save.

import { useMemo, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import {
  ChevronDown,
  ChevronUp,
  Eye,
  Plus,
  RotateCcw,
  Save,
  Search,
  SquareArrowOutUpRight,
  Trash2,
  X,
} from "lucide-react";
import type { TableField, TableRecord } from "../../api";
import SearchSelect from "../../components/SearchSelect";
import type { ItemBrfIndex } from "./itemBrfIndex";
import {
  ITEM_CAPABILITY_GROUP_LABELS,
  ITEM_DAMAGE_TYPE_LABELS,
  addToListText,
  checkableFlagConstants,
  enumOptionNames,
  initialDisplay,
  itemCapabilityLabel,
  itemFlagLabel,
  itemModifierLabel,
  itemStatLabel,
  itemTypeLabel,
  itemTypeOfNames,
  itemWeightKg,
  parseFlagNamesFromText,
  parsePartInt,
  parseRefListFromText,
  parseTupleRows,
  parseTupleRowsFromText,
  prominentItemStats,
  removeFromListText,
  selectedEnumOption,
  serializeTupleRows,
  setEnumFlagText,
  toggleFlagText,
  validateItemInputs,
  type ComputedEdits,
  type EditorState,
  type NewDraft,
  type TupleRow,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";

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

// Page layout (TASARIM_SISTEMI): plain sections in one readable column.
const groupStyle: CSSProperties = {
  padding: "20px 32px 4px",
  maxWidth: 860,
};

const groupHeader: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 8,
  padding: "0 0 10px",
  fontSize: "var(--fs-lg)",
  fontWeight: 600,
  color: "var(--text-strong)",
};

const hintStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--faint)" };
const errorHintStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--error)" };

const rowStyle: CSSProperties = {
  display: "grid",
  gridTemplateColumns: "180px minmax(0, 380px) 32px",
  alignItems: "center",
  gap: 12,
  padding: "4px 0",
};

const smallIconBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 22,
  height: 22,
  padding: 0,
  borderRadius: 3,
  border: "1px solid var(--border)",
  background: "var(--surface)",
  color: "var(--text)",
  cursor: "pointer",
  flexShrink: 0,
};

function trLower(s: string): string {
  return s.toLocaleLowerCase("tr");
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export interface ItemFormProps {
  record: TableRecord;
  schema: WorkshopSchema;
  editorKey: string;
  draft: NewDraft | null;
  isNative: boolean;
  readOnly: boolean;
  editor: EditorState;
  baseRecord: TableRecord | null;
  cleared: Record<string, true>;
  computed: ComputedEdits;
  warnings: Array<{ field?: string; text: string }>;
  factionOptions: Array<{ value: string; label: string; sublabel?: string }>;
  brfIndex: ItemBrfIndex;
  previewMeshIndex: number | null;
  onPreviewMeshIndex: (index: number | null) => void;
  saving: boolean;
  saveError: string | null;
  duplicate: boolean;
  onEdit: (draftKey: string, value: string, label: string) => void;
  onClearToggle: (fieldName: string, clear: boolean) => void;
  onSave: () => void;
  onOpenCode: () => void;
  onNativeOverride: () => void;
  onCancelDraft: () => void;
  /** Usage and 3D preview, under the "Kullanım" tab. */
  links?: ReactNode;
}

export default function ItemForm(props: ItemFormProps) {
  const {
    record,
    schema,
    editorKey,
    draft,
    isNative,
    readOnly,
    editor,
    baseRecord,
    cleared,
    computed,
    warnings,
    factionOptions,
    brfIndex,
    previewMeshIndex,
    onPreviewMeshIndex,
    saving,
    saveError,
    duplicate,
    onEdit,
    onClearToggle,
    onSave,
    onOpenCode,
    onNativeOverride,
    onCancelDraft,
    links,
  } = props;
  const [page, setPage] = useState<"fields" | "links">("fields");

  const locked = readOnly || isNative || record.mode === "decompile";
  const values = editor.values[editorKey] ?? {};
  const fieldOf = (name: string): TableField | undefined => record.fields.find((f) => f.name === name);
  const schemaOf = (name: string): WorkshopSchemaField | undefined =>
    schema.fields.find((f) => f.name === name);
  const baseFieldOf = (name: string): TableField | undefined =>
    baseRecord?.fields.find((f) => f.name === name);

  const display = (sf: WorkshopSchemaField, partName?: string): string => {
    const field = fieldOf(sf.name);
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

  const writtenBadgeState = (sf: WorkshopSchemaField): "written" | "inherited" | "clearing" => {
    if (cleared[sf.name]) return "clearing";
    const field = fieldOf(sf.name);
    if (field?.written) return "written";
    if (!isNative && fieldDirty(sf)) return "written";
    return "inherited";
  };

  const badgeFor = (sf: WorkshopSchemaField) => {
    const state = writtenBadgeState(sf);
    if (state === "clearing") {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>Kalıtıma dönecek</span>;
    }
    if (state === "written") {
      return (
        <span
          title="Bu kayıtta değiştirildi"
          style={{ width: 6, height: 6, borderRadius: 3, background: "var(--accent)", display: "inline-block" }}
        />
      );
    }
    return null;
  };

  const clearButton = (sf: WorkshopSchemaField) => {
    const field = fieldOf(sf.name);
    if (isNative || record.mode === "decompile") return null;
    const canClear = draft ? false : field?.written === true && (record.mode === "override" || record.like != null);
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
        className="uw-icon-btn"
        title="Değişikliği geri al (türetildiği değere dön)"
        aria-label="Değişikliği geri al"
        onClick={() => onClearToggle(sf.name, true)}
      >
        <RotateCcw size={12} />
      </button>
    );
  };

  const editLabel = (label: string, tag?: string) =>
    tag ? `${label}${tag}: ${record.id}` : `${label}: ${record.id}`;

  const renderCheckedGrid = (
    constants: ReturnType<typeof checkableFlagConstants>,
    labelOf: (name: string) => string,
    onToggle: (name: string, label: string) => void,
    currentNames: Set<string>,
    maxHeight?: number,
  ) => (
    <div
      style={{
        display: "grid",
        gridTemplateColumns: "repeat(auto-fill, minmax(205px, 1fr))",
        gap: 4,
        padding: 8,
        maxHeight,
        overflow: maxHeight ? "auto" : undefined,
      }}
    >
      {constants.map((c) => (
        <label
          key={c.name}
          title={`${c.name}${c.value !== null ? ` = ${c.value}` : ""}`}
          style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-md)", minWidth: 0 }}
        >
          <input
            type="checkbox"
            checked={currentNames.has(c.name)}
            disabled={locked}
            onChange={() => onToggle(c.name, labelOf(c.name))}
          />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{labelOf(c.name)}</span>
        </label>
      ))}
    </div>
  );

  // --- group field lookup ---------------------------------------------------
  const idSf = schemaOf("id");
  const nameSf = schemaOf("name");
  const valueSf = schemaOf("value");
  const flagsSf = schemaOf("item_flags");
  const capsSf = schemaOf("item_capabilities");
  const modSf = schemaOf("modifier_bits");
  const statsSf = schemaOf("item_stats");
  const meshesSf = schemaOf("meshes");
  const triggersSf = schemaOf("triggers");
  const soldSf = schemaOf("sold_in");

  const flagsText = flagsSf ? display(flagsSf) : "";
  const flagNames = parseFlagNamesFromText(flagsText);
  const flagSet = new Set(flagNames);
  const hasFlagModel = Boolean(flagsSf && (flagsSf.flagConstants.length > 0 || flagsSf.enums.some((e) => (e.options?.length ?? 0) > 0)));

  const typeEnumIndex = flagsSf
    ? Math.max(0, flagsSf.enums.findIndex((e) => e.prefix.endsWith("type_") || e.prefix.includes("type_")))
    : -1;
  const attachEnumIndex = flagsSf
    ? Math.max(-1, flagsSf.enums.findIndex((e, i) => i !== typeEnumIndex && /attach/i.test(`${e.prefix} ${e.maskText}`)))
    : -1;
  const selectedTypeName = flagsSf ? selectedEnumOption(flagNames, flagsSf, typeEnumIndex) ?? "" : "";
  const typeName = selectedTypeName || (flagsSf ? itemTypeOfNames(flagsText) : "");
  const selectedAttachName = flagsSf && attachEnumIndex >= 0 ? selectedEnumOption(flagNames, flagsSf, attachEnumIndex) : null;

  const setFlagsText = (next: string, label: string) => {
    if (!flagsSf) return;
    onEdit("item_flags", next, editLabel(label));
  };

  const meshText = meshesSf ? display(meshesSf) : "[]";
  const meshRows = useMemo(() => parseTupleRowsFromText(meshText), [meshText]);
  const setMeshRows = (next: TupleRow[]) => {
    onEdit("meshes", serializeTupleRows(next), editLabel("Mesh listesi"));
  };

  const statInputs = useMemo(
    () =>
      statsSf
        ? statsSf.parts.map((p) => ({
            name: p.name,
            raw: display(statsSf, p.name),
            width: p.width,
          }))
        : [],
    // display is recreated each render; the primitives below capture its inputs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [statsSf, record, editor, editorKey, cleared, isNative, baseRecord],
  );
  const statPartNames = statsSf ? statsSf.parts.map((p) => p.name) : [];
  const statSplit = prominentItemStats(typeName, statPartNames);
  const valueRaw = valueSf ? display(valueSf) : "";
  const blockingIssues = useMemo(() => {
    const problems: string[] = [];
    if (valueSf) problems.push(...validateItemInputs({ value: valueRaw, stats: statInputs, meshes: meshRows }));
    return problems;
  }, [valueSf, valueRaw, statInputs, meshRows]);

  // Mesh picker state
  const [pickerOpen, setPickerOpen] = useState(false);
  const [selectedBrf, setSelectedBrf] = useState("");
  const [meshSearch, setMeshSearch] = useState("");
  const [manualMesh, setManualMesh] = useState("");
  const effectiveBrfPath =
    selectedBrf && brfIndex.files.some((f) => f.path === selectedBrf)
      ? selectedBrf
      : brfIndex.files[0]?.path ?? "";
  const selectedBrfFile = brfIndex.files.find((f) => f.path === effectiveBrfPath);
  const pickerMeshes = useMemo(() => {
    const needle = trLower(meshSearch.trim());
    const all = selectedBrfFile?.meshes ?? [];
    const matched = needle ? all.filter((m) => trLower(m).includes(needle)) : all;
    return { matched, capped: matched.slice(0, 200), total: matched.length };
  }, [selectedBrfFile, meshSearch]);

  const addMeshRow = (name: string, value = "0") => {
    const trimmed = name.trim();
    if (!trimmed) return;
    const next = [...meshRows, { name: trimmed, value }];
    setMeshRows(next);
    onPreviewMeshIndex(next.length - 1);
  };

  const moveMeshRow = (idx: number, delta: number) => {
    const target = idx + delta;
    if (target < 0 || target >= meshRows.length) return;
    const next = meshRows.map((r) => ({ ...r }));
    const tmp = next[idx] as TupleRow;
    next[idx] = next[target] as TupleRow;
    next[target] = tmp;
    setMeshRows(next);
    if (previewMeshIndex === idx) onPreviewMeshIndex(target);
    else if (previewMeshIndex === target) onPreviewMeshIndex(idx);
  };

  const removeMeshRow = (idx: number) => {
    const next = meshRows.filter((_, i) => i !== idx);
    setMeshRows(next);
    if (previewMeshIndex !== null) {
      if (previewMeshIndex === idx) onPreviewMeshIndex(next.length > 0 ? Math.min(idx, next.length - 1) : null);
      else if (previewMeshIndex > idx) onPreviewMeshIndex(previewMeshIndex - 1);
    }
  };

  // Sold-in factions
  const soldIds = soldSf ? parseRefListFromText(display(soldSf)) : [];
  const factionLabelById = new Map(factionOptions.map((o) => [o.value, o.sublabel ?? o.label]));
  const canAddFaction = Boolean(soldSf) && !locked;

  // Upstream record layer keeps a like/override base's nested container lengths
  // (`same_shape`); surface that limitation before the user hits Kaydet.
  const hasLikeBase = draft
    ? draft.mode === "new" && draft.like !== null
    : !isNative && ((record.mode === "new" && record.like != null) || record.mode === "override");
  const limitWarnings: string[] = [];
  if (hasLikeBase) {
    const baseFields = draft ? draft.baseFields : baseRecord?.fields ?? [];
    if (meshesSf) {
      const baseMeshField = baseFields.find((f) => f.name === "meshes");
      if (baseMeshField) {
        const baseCount = parseTupleRows(baseMeshField).length;
        if (baseCount !== meshRows.length) {
          limitWarnings.push(
            `Kayıt katmanı like/override tabanının liste uzunluğunu korur (same_shape): mesh ekleme/silme bu kayıtta reddedilir (taban ${baseCount}, şimdi ${meshRows.length}). Sıfırdan (like none) yeni eşya taslağında serbesttir.`,
          );
        }
      }
    }
    if (soldSf) {
      const baseSoldField = baseFields.find((f) => f.name === "sold_in");
      const baseSoldCount = baseSoldField ? parseRefListFromText(initialDisplay(baseSoldField, soldSf)).length : 0;
      if (baseSoldCount !== soldIds.length) {
        limitWarnings.push(
          `Kayıt katmanı like/override tabanının sold_in liste uzunluğunu değiştirmeyi reddeder (taban ${baseSoldCount}, şimdi ${soldIds.length}); sıfırdan (like none) taslakta serbesttir.`,
        );
      }
    }
    if (triggersSf) {
      const baseTrigField = baseFields.find((f) => f.name === "triggers");
      const baseTrig = baseTrigField ? initialDisplay(baseTrigField, triggersSf).trim() : "";
      if (baseTrig === "" && display(triggersSf).trim() !== "") {
        limitWarnings.push(
          "Taban kaydında triggers alanı yok: kayıt katmanı bu alanı eklemeyi reddedebilir; sıfırdan (like none) taslakta yazılabilir.",
        );
      }
    }
  }

  // Source / mode header

  const dirtyCount = computed.edits.length + computed.clears.length;
  const isUntouchedNewDraft = draft !== null && draft.mode === "new" && dirtyCount === 0;
  const isUntouchedOverrideDraft = draft !== null && draft.mode === "override" && dirtyCount === 0;
  const saveDisabled =
    record.mode === "decompile" ||
    saving ||
    duplicate ||
    computed.missingRequired.length > 0 ||
    (!isUntouchedNewDraft && dirtyCount === 0) ||
    isUntouchedOverrideDraft ||
    blockingIssues.length > 0;
  const warningsByField = new Map<string, string[]>();
  for (const w of warnings) {
    if (!w.field) continue;
    const list = warningsByField.get(w.field) ?? [];
    list.push(w.text);
    warningsByField.set(w.field, list);
  }
  const unknownFields = record.fields.filter(
    (f) => f.written && !schema.fields.some((sf) => sf.name === f.name),
  );

  const renderStatPart = (partName: string) => {
    if (!statsSf) return null;
    const part = statsSf.parts.find((p) => p.name === partName);
    if (!part) return null;
    const raw = display(statsSf, partName);
    const label = itemStatLabel(partName);
    const max = 2 ** part.width - 1;
    const isDamageType = partName.endsWith("_damage_type");
    if (isDamageType) {
      const known = Object.keys(ITEM_DAMAGE_TYPE_LABELS);
      const options = known.includes(raw.trim()) ? known : [...known, raw.trim()];
      return (
        <div
          key={partName}
          style={{ display: "flex", alignItems: "center", gap: 6, padding: "4px 10px", minWidth: 0 }}
        >
          <span title={`${statsSf.name}.${partName} · ${statsSf.source}`} style={{ width: 150, fontSize: "var(--fs-md)", color: "var(--text)", flexShrink: 0 }}>
            {label}
          </span>
          <select
            value={raw.trim()}
            disabled={locked}
            aria-label={label}
            title={`${statsSf.name}.${partName} · 0–${max}`}
            onChange={(e) => onEdit(`${statsSf.name}.${partName}`, e.target.value, editLabel(label))}
            style={{
              height: 24,
              minWidth: 0,
              flex: 1,
              maxWidth: 160,
              background: "var(--input-bg)",
              color: "var(--text-strong)",
              border: "1px solid var(--input-border)",
              borderRadius: 2,
              fontSize: "var(--fs-md)",
            }}
          >
            {options.map((value) => (
              <option key={value} value={value}>
                {ITEM_DAMAGE_TYPE_LABELS[value] ?? `${value} · tanımsız (ham)`}
              </option>
            ))}
          </select>
          <span style={hintStyle}>0–{max}</span>
        </div>
      );
    }
    const parsed = parsePartInt(raw, part.width);
    const invalid = raw.trim() !== "" && !parsed.ok;
    const kg = partName === "weight" ? itemWeightKg(raw) : null;
    return (
      <div
        key={partName}
        style={{ display: "flex", alignItems: "center", gap: 6, padding: "4px 10px", minWidth: 0 }}
      >
        <span title={`${statsSf.name}.${partName} · ${statsSf.source}`} style={{ width: 150, fontSize: "var(--fs-md)", color: "var(--text)", flexShrink: 0 }}>
          {label}
        </span>
        <input
          value={raw}
          disabled={locked}
          inputMode="numeric"
          aria-label={label}
          title={`${statsSf.name}.${partName} · 0–${max}`}
          onChange={(e) => onEdit(`${statsSf.name}.${partName}`, e.target.value, editLabel(label))}
          className="uw-input mono uw-num"
          style={{
            width: 66,
            height: 24,
            fontSize: "var(--fs-md)",
            padding: "0 6px",
            textAlign: "right",
            borderColor: invalid ? "var(--error)" : undefined,
          }}
          spellCheck={false}
        />
        <span style={invalid ? errorHintStyle : hintStyle}>
          {invalid ? `0–${max} tam sayı` : partName === "weight" && kg ? `${kg} kg · 0–${max}` : `0–${max}`}
        </span>
      </div>
    );
  };

  const itemSummary = [
    record.id,
    typeName ? itemTypeLabel(typeName) : "",
    draft ? "kaydedilmedi" : isNative ? "oyunun kendi eşyası" : record.like ? `${record.like} eşyasından türetildi` : "",
  ].filter(Boolean);

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, flex: 1, overflow: "hidden" }}>
      <header className="uw-record-header">
        <div style={{ display: "flex", alignItems: "flex-start", gap: 12 }}>
          <div style={{ minWidth: 0, flex: 1 }}>
            {nameSf && !locked ? (
              <input
                className="uw-title-input"
                value={display(nameSf)}
                aria-label="Eşyanın adı"
                placeholder="Eşyanın adı"
                onChange={(e) => onEdit("name", e.target.value, editLabel("Ad"))}
                spellCheck={false}
              />
            ) : (
              <h1 className="uw-record-title">{(nameSf ? display(nameSf).trim() : "") || record.id}</h1>
            )}
            <div className="uw-record-summary">
              {itemSummary.map((part, i) => (
                <span key={i} className={i === 0 ? "mono" : undefined}>{part}</span>
              ))}
              {duplicate ? <span style={{ color: "var(--error)" }}>iki dosyada tanımlı: kaydedilemez</span> : null}
            </div>
          </div>
          {!draft && !isNative ? (
            <button type="button" className="uw-btn uw-btn-ghost" title="Bu eşyanın kodunu aç" onClick={onOpenCode}>
              <SquareArrowOutUpRight size={13} /> Kod
            </button>
          ) : null}
          {draft ? (
            <button type="button" className="uw-btn uw-btn-ghost" onClick={onCancelDraft} title="Kaydedilmemiş taslağı at (Del)">
              <Trash2 size={13} /> Vazgeç
            </button>
          ) : null}
          {isNative ? (
            <button type="button" className="uw-btn uw-btn-primary" onClick={onNativeOverride} title="Bu eşyayı projende değiştir">
              Düzenle
            </button>
          ) : (
            <button
              type="button"
              className="uw-btn uw-btn-primary"
              disabled={saveDisabled}
              title={
                blockingIssues.length > 0
                  ? `Kaydetmeden önce düzeltin: ${blockingIssues[0]}`
                  : computed.missingRequired.length > 0
                    ? `Zorunlu alanlar eksik: ${computed.missingRequired.join(", ")}`
                    : isUntouchedOverrideDraft
                      ? "Önce en az bir alanı değiştirin"
                      : "Kaydet (Ctrl+S)"
              }
              onClick={onSave}
            >
              <Save size={13} /> Kaydet
            </button>
          )}
        </div>
        <nav className="uw-page-tabs" role="tablist" aria-label="Eşya bölümleri">
          <button type="button" role="tab" aria-selected={page === "fields"} className={page === "fields" ? "active" : ""} onClick={() => setPage("fields")}>
            Özellikler
          </button>
          <button type="button" role="tab" aria-selected={page === "links"} className={page === "links" ? "active" : ""} onClick={() => setPage("links")}>
            Görünüm ve kullanım
          </button>
        </nav>
      </header>

      {page === "links" ? (
        <div className="uw-scroll" style={{ flex: 1, overflow: "auto", padding: "8px 20px 18px", maxWidth: 900 }}>
          {links}
        </div>
      ) : (
      <div className="uw-scroll" style={{ flex: 1, overflow: "auto", paddingBottom: 18 }}>
        {saveError ? (
          <div className="uw-banner uw-banner-error" style={{ margin: "10px 12px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
            Kaydedilemedi: {saveError}
          </div>
        ) : null}
        {record.error ? (
          <div className="uw-banner uw-banner-error" style={{ margin: "10px 12px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
            {record.error}
          </div>
        ) : null}
        {blockingIssues.length > 0 ? (
          <div className="uw-banner uw-banner-error" style={{ margin: "10px 12px 0", display: "flex", flexDirection: "column", gap: 2 }}>
            {blockingIssues.map((msg, i) => (
              <span key={i}>⚠ {msg}</span>
            ))}
          </div>
        ) : null}
        {computed.missingRequired.length > 0 ? (
          <div className="uw-banner uw-banner-info" style={{ margin: "16px 32px 0", maxWidth: 800 }}>
            <span className="mono">like none</span> için zorunlu alanlar yazılmalı:{" "}
            {computed.missingRequired.join(", ")}
          </div>
        ) : null}
        {isNative ? (
          <div className="uw-banner uw-banner-info" style={{ margin: "16px 32px 0", maxWidth: 800 }}>
            Oyunun kendi eşyası. Değiştirmek için <b>Düzenle</b>'ye basın; değişiklikler projenize yazılır.
          </div>
        ) : null}
        {record.mode === "decompile" ? (
          <div className="uw-banner uw-banner-info" style={{ margin: "16px 32px 0", maxWidth: 800 }}>
            Decompile çıktısı (salt okunur). Düzenlemek için <span className="mono">main.uw</span> olan bir UW projesi açın.
          </div>
        ) : null}
        {warnings.length > 0 ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "10px 12px 0", display: "flex", flexDirection: "column", gap: 2 }}>
            {warnings.map((w, i) => (
              <span key={i}>⚠ {w.text}</span>
            ))}
          </div>
        ) : null}
        {limitWarnings.length > 0 ? (
          <div className="uw-banner uw-banner-warn uw-dev" style={{ margin: "10px 12px 0", display: "flex", flexDirection: "column", gap: 2 }}>
            {limitWarnings.map((msg, i) => (
              <span key={i}>⚠ {msg}</span>
            ))}
          </div>
        ) : null}
        {unknownFields.length > 0 ? (
          <div className="uw-banner uw-banner-info" style={{ margin: "16px 32px 0", maxWidth: 800 }}>
            Şemada olmayan yazılı alanlar (form düzenlemez): <span className="mono">{unknownFields.map((f) => f.name).join(", ")}</span>
          </div>
        ) : null}

        <div className="uw-sheet">
          <section className="uw-sheet-section">
            <h2>Değer ve güç</h2>
            <div className="uw-stat-row" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(104px, 1fr))", maxWidth: 760 }}>
              {valueSf ? (
                <label className="uw-stat-tile">
                  <input
                    value={valueRaw}
                    disabled={locked}
                    inputMode="numeric"
                    aria-label="Fiyat"
                    className={valueRaw.trim() === "" || /^\d+$/.test(valueRaw.trim()) ? "uw-stat-input" : "uw-stat-input invalid"}
                    onChange={(e) => onEdit("value", e.target.value, editLabel("Değer"))}
                    spellCheck={false}
                  />
                  <span>Fiyat</span>
                </label>
              ) : null}
              {statsSf
                ? statSplit.prominent
                    .filter((n) => !n.endsWith("_damage_type"))
                    .map((n) => {
                      const raw = display(statsSf, n);
                      const label = itemStatLabel(n);
                      return (
                        <label key={n} className="uw-stat-tile">
                          <input
                            value={raw}
                            disabled={locked}
                            inputMode="numeric"
                            aria-label={label}
                            className="uw-stat-input"
                            onChange={(e) => onEdit(`${statsSf.name}.${n}`, e.target.value, editLabel(label))}
                            spellCheck={false}
                          />
                          <span>{label}</span>
                        </label>
                      );
                    })
                : null}
            </div>
          </section>
          <details className="uw-more">
            <summary>Daha fazla ayar</summary>
        {/* 1. Identity */}
        <section style={groupStyle}>
          <div style={groupHeader}>
            Kimlik
            <span style={{ flex: 1 }} />
            
          </div>
          {idSf ? (
            <div style={rowStyle}>
              <label htmlFor={`field-${record.id}-id`} title="id · record id değiştirilemez" style={{ fontSize: "var(--fs-md)", color: "var(--text)", display: "flex", flexDirection: "column" }}>
                <span>Kimlik (id)</span>
                {idSf.source ? <span className="mono uw-dev" style={hintStyle}>{idSf.source}</span> : null}
              </label>
              <input
                id={`field-${record.id}-id`}
                value={display(idSf)}
                disabled={locked || true}
                readOnly
                className="mono"
                style={{ ...inputStyle, fontFamily: "monospace", color: "var(--muted)" }}
              />
              <div style={{ display: "flex", alignItems: "center", justifyContent: "flex-end", gap: 4 }}>{badgeFor(idSf)}</div>
            </div>
          ) : null}
          {nameSf ? (
            <div style={{ ...rowStyle, borderBottom: "none" }}>
              <label htmlFor={`field-${record.id}-name`} title={`name · ${nameSf.source}`} style={{ fontSize: "var(--fs-md)", color: "var(--text)", display: "flex", flexDirection: "column" }}>
                <span>Ad</span>
                <span style={hintStyle}>Çoğul ad kit şemasında yok</span>
                {nameSf.source ? <span className="mono uw-dev" style={hintStyle}>{nameSf.source}</span> : null}
              </label>
              <input
                id={`field-${record.id}-name`}
                value={display(nameSf)}
                disabled={locked}
                onChange={(e) => onEdit("name", e.target.value, editLabel("Ad"))}
                style={inputStyle}
                spellCheck={false}
              />
              <div style={{ display: "flex", alignItems: "center", justifyContent: "flex-end", gap: 4 }}>
                {badgeFor(nameSf)}
                {clearButton(nameSf)}
              </div>
            </div>
          ) : null}
        </section>

        {/* 2. Type, flags, capabilities, modifiers */}
        {flagsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Tür, Bayraklar & Yetenekler
              <span style={{ flex: 1 }} />
              {badgeFor(flagsSf)}
              {clearButton(flagsSf)}
            </div>
            {!hasFlagModel ? (
              <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                Atlas bağlı değil: bayrak sabitleri gösterilemiyor. Ham <span className="mono">item_flags</span> değeri:
                <input
                  value={flagsText}
                  disabled={locked}
                  onChange={(e) => setFlagsText(e.target.value, "Tür ve bayraklar")}
                  className="mono"
                  style={{ ...inputStyle, maxWidth: 360, marginLeft: 6 }}
                />
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, padding: "8px 10px" }}>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 10, alignItems: "flex-end" }}>
                  <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-md)", minWidth: 240, flex: "1 1 240px" }}>
                    <span title="item_flags düşük baytı (maske 255, itp_type_*)">Tür</span>
                    <SearchSelect
                      value={selectedTypeName}
                      options={[
                        { value: "", label: "0 · tür seçilmedi", sublabel: "itp_type_* = 0" },
                        ...enumOptionNames(flagsSf, typeEnumIndex).map((n) => ({
                          value: n,
                          label: itemTypeLabel(n),
                          sublabel: n,
                        })),
                      ]}
                      disabled={locked}
                      height={26}
                      searchPlaceholder="Tür ara…"
                      onChange={(next) => setFlagsText(setEnumFlagText(flagsText, flagsSf, typeEnumIndex, next || null), "Tür")}
                    />
                    {!selectedTypeName ? (
                      <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
                        Tür seçilmedi (0): oyun eşyayı tanımayabilir; kayıt katmanı yine doğrular.
                      </span>
                    ) : (
                      <span className="mono" style={hintStyle}>{selectedTypeName}</span>
                    )}
                  </label>
                  {attachEnumIndex >= 0 ? (
                    <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-md)", minWidth: 220, flex: "1 1 220px" }}>
                      <span title="itp_attachment_mask (0xF00): takma/bağlama noktası">Bağlantı eki</span>
                      <SearchSelect
                        value={selectedAttachName ?? ""}
                        options={[
                          { value: "", label: "0 · yok", sublabel: "0" },
                          ...enumOptionNames(flagsSf, attachEnumIndex).map((n) => ({
                            value: n,
                            label: itemFlagLabel(n),
                            sublabel: n,
                          })),
                        ]}
                        disabled={locked}
                        height={26}
                        searchPlaceholder="Bağlantı eki ara…"
                        onChange={(next) =>
                          setFlagsText(setEnumFlagText(flagsText, flagsSf, attachEnumIndex, next || null), "Bağlantı eki")
                        }
                      />
                      {selectedAttachName ? <span className="mono" style={hintStyle}>{selectedAttachName}</span> : null}
                    </label>
                  ) : null}
                </div>

                <div>
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 2 }}>
                    Bayraklar
                  </div>
                  <div style={{ border: "1px solid var(--border)", borderRadius: 3 }}>
                    {renderCheckedGrid(
                      checkableFlagConstants(flagsSf),
                      itemFlagLabel,
                      (flagName, label) => setFlagsText(toggleFlagText(flagsText, flagName, flagsSf), label),
                      flagSet,
                      190,
                    )}
                  </div>
                </div>
              </div>
            )}
          </section>
        ) : null}

        {capsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Yetenekler (item_capabilities)
              <span style={{ flex: 1 }} />
              {badgeFor(capsSf)}
              {clearButton(capsSf)}
            </div>
            {capsSf.flagConstants.length === 0 && capsSf.enums.every((e) => (e.options?.length ?? 0) === 0) ? (
              <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                Atlas bağlı değil: yetenek sabitleri gösterilemiyor. Ham <span className="mono">item_capabilities</span> değeri:
                <input
                  value={display(capsSf)}
                  disabled={locked}
                  onChange={(e) => onEdit("item_capabilities", e.target.value, editLabel("Yetenekler"))}
                  className="mono"
                  style={{ ...inputStyle, maxWidth: 360, marginLeft: 6 }}
                />
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, padding: "8px 10px" }}>
                <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))", gap: 8 }}>
                  {capsSf.enums.map((group, idx) => {
                    const names = enumOptionNames(capsSf, idx);
                    if (names.length === 0) return null;
                    const current = selectedEnumOption(flagNames, capsSf, idx) ?? "";
                    const groupLabel = ITEM_CAPABILITY_GROUP_LABELS[group.prefix] ?? `Grup ${idx + 1}`;
                    return (
                      <label key={`${group.prefix}:${idx}`} style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-md)", minWidth: 0 }}>
                        <span title={`${group.prefix} (maske ${group.maskText})`}>{groupLabel}</span>
                        <SearchSelect
                          value={current}
                          options={[
                            { value: "", label: "0 · yok", sublabel: group.prefix },
                            ...names.map((n) => ({
                              value: n,
                              label: itemCapabilityLabel(n),
                              sublabel: n,
                            })),
                          ]}
                          disabled={locked}
                          height={25}
                          searchPlaceholder={`${groupLabel} ara…`}
                          onChange={(next) =>
                            onEdit(
                              "item_capabilities",
                              setEnumFlagText(display(capsSf), capsSf, idx, next || null),
                              editLabel(groupLabel),
                            )
                          }
                        />
                        {current ? <span className="mono" style={{ ...hintStyle, overflowWrap: "anywhere" }}>{current}</span> : null}
                      </label>
                    );
                  })}
                </div>
                <div>
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 2 }}>
                    Tek bit yetenekler <span className="mono" style={hintStyle}>(itcf_*)</span>
                  </div>
                  <div style={{ border: "1px solid var(--border)", borderRadius: 3 }}>
                    {renderCheckedGrid(
                      checkableFlagConstants(capsSf),
                      itemCapabilityLabel,
                      (flagName, label) =>
                        onEdit(
                          "item_capabilities",
                          toggleFlagText(display(capsSf), flagName, capsSf),
                          editLabel(label),
                        ),
                      new Set(parseFlagNamesFromText(display(capsSf))),
                      200,
                    )}
                  </div>
                </div>
              </div>
            )}
          </section>
        ) : null}

        {modSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Modifikatörler (modifier_bits)
              <span style={{ flex: 1 }} />
              {badgeFor(modSf)}
              {clearButton(modSf)}
            </div>
            {modSf.flagConstants.length === 0 ? (
              <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                Atlas bağlı değil: modifikatör sabitleri gösterilemiyor. Ham değer:
                <input
                  value={display(modSf)}
                  disabled={locked}
                  onChange={(e) => onEdit("modifier_bits", e.target.value, editLabel("Modifikatörler"))}
                  className="mono"
                  style={{ ...inputStyle, maxWidth: 360, marginLeft: 6 }}
                />
              </div>
            ) : (
              <>
                {renderCheckedGrid(
                  checkableFlagConstants(modSf),
                  itemModifierLabel,
                  (flagName, label) =>
                    onEdit("modifier_bits", toggleFlagText(display(modSf), flagName, modSf), editLabel(label)),
                  new Set(parseFlagNamesFromText(display(modSf))),
                  170,
                )}
                <div style={{ padding: "4px 10px 6px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  Bu eşyaya uygulanabilecek eşya modifikatörleri; boş liste (<span className="mono">[]</span>) = yok.
                </div>
              </>
            )}
          </section>
        ) : null}

        {/* 3. Value & item stats */}
        <section style={groupStyle}>
          <div style={groupHeader}>
            Değer & İstatistikler
            <span style={{ flex: 1 }} />
            {valueSf ? badgeFor(valueSf) : null}
            {valueSf ? clearButton(valueSf) : null}
          </div>
          {valueSf ? (
            <div style={{ ...rowStyle, gridTemplateColumns: "180px minmax(0, 380px) 32px", borderBottom: "1px solid var(--border)" }}>
              <label htmlFor={`field-${record.id}-value`} title={`value · ${valueSf.source}`} style={{ fontSize: "var(--fs-md)", color: "var(--text)", display: "flex", flexDirection: "column" }}>
                <span>Değer</span>
                <span style={hintStyle}>Tam sayı (oyun para birimi)</span>
                {valueSf.source ? <span className="mono uw-dev" style={hintStyle}>{valueSf.source}</span> : null}
              </label>
              <input
                id={`field-${record.id}-value`}
                value={valueRaw}
                disabled={locked}
                inputMode="numeric"
                onChange={(e) => onEdit("value", e.target.value, editLabel("Değer"))}
                className="mono uw-num"
                style={{
                  ...inputStyle,
                  fontFamily: "monospace",
                  borderColor: valueRaw.trim() !== "" && !/^\d+$/.test(valueRaw.trim()) ? "var(--error)" : undefined,
                }}
                spellCheck={false}
              />
              <div style={{ display: "flex", alignItems: "center", justifyContent: "flex-end", gap: 4 }}>{badgeFor(valueSf)}</div>
            </div>
          ) : null}
          {statsSf ? (
            <div>
              <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "6px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)" }}>
                <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text)" }}>
                  {statsSf.name} ({statsSf.parts.length} parça)
                </span>
                <span style={{ flex: 1 }} />
                {badgeFor(statsSf)}
                {clearButton(statsSf)}
              </div>
              <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", padding: "4px 10px 0" }}>
                {typeName
                  ? `Öne çıkanlar (kit örneklerine dayalı öneri): ${itemTypeLabel(typeName)} türü; diğer parçalar katlanmış ama düzenlenebilir.`
                  : "Tür seçilmeden tüm 15 istatistik parçası açık gösterilir."}
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(270px, 1fr))", gap: 0, padding: "4px 0" }}>
                {statSplit.prominent.map((name) => renderStatPart(name))}
              </div>
              {statSplit.others.length > 0 ? (
                <details style={{ borderTop: "1px solid var(--border)", padding: "4px 10px 8px" }}>
                  <summary style={{ cursor: "pointer", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                    Diğer alanlar ({statSplit.others.length}) — gizlenmez
                  </summary>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(270px, 1fr))", gap: 0, paddingTop: 4 }}>
                    {statSplit.others.map((name) => renderStatPart(name))}
                  </div>
                </details>
              ) : null}
              <div style={{ padding: "4px 10px 8px", fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
                Bit alanları şemadan (items.toml): ağırlık ham değeri × 0.25 = oyun kg değeri (header_items.py get_weight).
                Hasar türleri: 0 kesme (cut), 1 delme (pierce), 2 ezme (blunt).
              </div>
            </div>
          ) : null}
        </section>

        {/* 4. Mesh list */}
        {meshesSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Mesh Listesi ({meshRows.length})
              <span style={{ flex: 1 }} />
              {badgeFor(meshesSf)}
              {clearButton(meshesSf)}
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6, padding: "8px 10px" }}>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
                <button
                  type="button"
                  className={pickerOpen ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
                  disabled={locked}
                  title="Çalışma alanı BRF dosyalarındaki mesh'lerden seçerek listeye ekle"
                  onClick={() => setPickerOpen((v) => !v)}
                >
                  <Search size={12} /> Mesh Seç (BRF)…
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={locked}
                  title="Boş mesh satırı ekle; adını ve değerini elle yaz"
                  onClick={() => {
                    const next = [...meshRows, { name: "", value: "0" }];
                    setMeshRows(next);
                  }}
                >
                  <Plus size={12} /> Boş Satır
                </button>
                {brfIndex.loading ? <span style={hintStyle}>BRF dosyaları taranıyor…</span> : null}
                {!brfIndex.loading && brfIndex.files.length > 0 ? (
                  <span style={hintStyle}>{brfIndex.files.length} BRF dosyası tarandı</span>
                ) : null}
              </div>

              {pickerOpen ? (
                <div
                  style={{
                    border: "1px solid var(--border)",
                    borderRadius: 4,
                    background: "var(--surface-subtle)",
                    padding: 8,
                    display: "flex",
                    flexDirection: "column",
                    gap: 6,
                  }}
                >
                  {brfIndex.files.length > 0 ? (
                    <>
                      <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                        <div style={{ width: 240 }}>
                          <SearchSelect
                            value={effectiveBrfPath}
                            options={brfIndex.files.map((f) => ({
                              value: f.path,
                              label: baseName(f.path),
                              sublabel: `${f.label} · ${f.meshes.length} mesh`,
                            }))}
                            onChange={setSelectedBrf}
                            height={26}
                            searchPlaceholder="BRF dosyası ara…"
                          />
                        </div>
                        <div className="uw-search" style={{ height: 26, flex: 1, minWidth: 160 }}>
                          <Search size={12} color="var(--faint)" />
                          <input
                            value={meshSearch}
                            onChange={(e) => setMeshSearch(e.target.value)}
                            placeholder="Mesh ara…"
                            aria-label="Mesh ara"
                          />
                        </div>
                      </div>
                      <div style={{ maxHeight: 180, overflow: "auto", border: "1px solid var(--border)", borderRadius: 3, background: "var(--surface)" }}>
                        {pickerMeshes.total === 0 ? (
                          <div style={{ padding: 8, fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                            {selectedBrfFile
                              ? selectedBrfFile.meshes.length === 0
                                ? "Bu BRF'de mesh bulunamadı (okunamadı ya da boş)."
                                : "Eşleşen mesh yok."
                              : "BRF seçilmedi."}
                          </div>
                        ) : (
                          pickerMeshes.capped.map((meshName) => (
                            <div key={meshName} style={{ display: "flex", alignItems: "center", gap: 6, padding: "2px 6px", borderBottom: "1px solid var(--border)" }}>
                              <span className="mono" style={{ flex: 1, minWidth: 0, fontSize: "var(--fs-sm)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                {meshName}
                              </span>
                              <button
                                type="button"
                                className="uw-btn uw-btn-sm"
                                style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 6px" }}
                                title="Bu mesh'i eşyanın mesh listesine ekle"
                                onClick={() => {
                                  addMeshRow(meshName, "0");
                                  setPickerOpen(false);
                                }}
                              >
                                Ekle
                              </button>
                            </div>
                          ))
                        )}
                      </div>
                      {pickerMeshes.total > pickerMeshes.capped.length ? (
                        <span style={hintStyle}>
                          {pickerMeshes.total} eşleşmeden ilk {pickerMeshes.capped.length} tanesi gösteriliyor; aramayı daraltın.
                        </span>
                      ) : null}
                    </>
                  ) : (
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                      {brfIndex.loading
                        ? "BRF dosyaları taranıyor…"
                        : "Çalışma alanında .brf dosyası bulunamadı. Aşağıdan mesh adını elle yazabilirsiniz."}
                    </div>
                  )}
                  {brfIndex.warnings.length > 0 ? (
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)", lineHeight: 1.35 }}>
                      {brfIndex.warnings.slice(0, 3).map((w, i) => (
                        <div key={i}>⚠ {w}</div>
                      ))}
                    </div>
                  ) : null}
                  <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                    <input
                      value={manualMesh}
                      onChange={(e) => setManualMesh(e.target.value)}
                      placeholder="Elle mesh adı yaz…"
                      aria-label="Elle mesh adı"
                      className="mono"
                      style={{ ...inputStyle, maxWidth: 260, fontFamily: "monospace" }}
                      spellCheck={false}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && manualMesh.trim()) {
                          e.preventDefault();
                          addMeshRow(manualMesh);
                          setManualMesh("");
                          setPickerOpen(false);
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={!manualMesh.trim() || locked}
                      onClick={() => {
                        addMeshRow(manualMesh);
                        setManualMesh("");
                        setPickerOpen(false);
                      }}
                    >
                      <Plus size={12} /> Elle Ekle
                    </button>
                    <button type="button" className="uw-btn uw-btn-sm" onClick={() => setPickerOpen(false)}>
                      <X size={12} /> Kapat
                    </button>
                  </div>
                </div>
              ) : null}

              <div style={{ border: "1px solid var(--border)", borderRadius: 3 }}>
                {meshRows.length === 0 ? (
                  <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                    Mesh yok. İlk satır varsayılan (normal) görünümdür.
                  </div>
                ) : (
                  meshRows.map((row, idx) => {
                    const invalidValue = !/^\d+$/.test(row.value.trim());
                    return (
                      <div
                        key={idx}
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 5,
                          padding: "4px 6px",
                          borderBottom: idx === meshRows.length - 1 ? "none" : "1px solid var(--border)",
                          background: previewMeshIndex === idx ? "var(--row-selected, rgba(80,140,255,0.12))" : "transparent",
                        }}
                      >
                        <span className="uw-num" style={{ width: 20, textAlign: "right", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                          {idx + 1}
                        </span>
                        <input
                          value={row.name}
                          disabled={locked}
                          aria-label={`Mesh ${idx + 1} adı`}
                          placeholder="mesh adı"
                          className="mono"
                          style={{ ...inputStyle, fontFamily: "monospace", borderColor: row.name.trim() === "" ? "var(--error)" : undefined }}
                          spellCheck={false}
                          onChange={(e) => {
                            const next = meshRows.map((r, i) => (i === idx ? { ...r, name: e.target.value } : r));
                            setMeshRows(next);
                          }}
                        />
                        <input
                          value={row.value}
                          disabled={locked}
                          inputMode="numeric"
                          aria-label={`Mesh ${idx + 1} değeri`}
                          title="Değer: mesh'in eşleştiği eşya modifikatör bitleri (ilk satır varsayılan)"
                          className="mono uw-num"
                          style={{
                            width: 58,
                            height: 26,
                            background: "var(--input-bg)",
                            border: "1px solid var(--input-border)",
                            borderRadius: 2,
                            padding: "0 5px",
                            color: "var(--text-strong)",
                            fontSize: "var(--fs-md)",
                            textAlign: "right",
                            borderColor: invalidValue ? "var(--error)" : undefined,
                          }}
                          spellCheck={false}
                          onChange={(e) => {
                            const next = meshRows.map((r, i) => (i === idx ? { ...r, value: e.target.value } : r));
                            setMeshRows(next);
                          }}
                        />
                        <button
                          type="button"
                          aria-label="mesh satırını yukarı taşı"
                          title="Yukarı taşı"
                          style={{ ...smallIconBtn, opacity: idx === 0 ? 0.45 : 1 }}
                          disabled={locked || idx === 0}
                          onClick={() => moveMeshRow(idx, -1)}
                        >
                          <ChevronUp size={12} />
                        </button>
                        <button
                          type="button"
                          aria-label="mesh satırını aşağı taşı"
                          title="Aşağı taşı"
                          style={{ ...smallIconBtn, opacity: idx === meshRows.length - 1 ? 0.45 : 1 }}
                          disabled={locked || idx === meshRows.length - 1}
                          onClick={() => moveMeshRow(idx, 1)}
                        >
                          <ChevronDown size={12} />
                        </button>
                        <button
                          type="button"
                          aria-label="mesh satırını 3B önizle"
                          title="Bu mesh'i sağdaki 3B önizlemede göster"
                          style={{ ...smallIconBtn, color: previewMeshIndex === idx ? "var(--accent)" : undefined }}
                          disabled={row.name.trim() === ""}
                          onClick={() => onPreviewMeshIndex(idx)}
                        >
                          <Eye size={12} />
                        </button>
                        <button
                          type="button"
                          aria-label="mesh satırını sil"
                          title="Mesh satırını listeden çıkar (kayıt dosyada Kaydet ile güncellenir)"
                          style={smallIconBtn}
                          disabled={locked}
                          onClick={() => removeMeshRow(idx)}
                        >
                          <Trash2 size={12} />
                        </button>
                      </div>
                    );
                  })
                )}
              </div>
              <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
                Satır = (mesh adı, sayısal değer). İlk satır varsayılan görünümdür; sayısal değer mesh'in hangi eşya
                modifikatörleriyle eşleştiğini belirtir (module_items.py:12-16). Kayıtlı kayıt silinmez; satırı
                kaldırmak yalnız kaydetmeyle dosyaya yazılır.
              </div>
            </div>
          </section>
        ) : null}

        {/* 5. Triggers (raw) */}
        {triggersSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Trigger'lar (ham)
              <span style={{ flex: 1 }} />
              {badgeFor(triggersSf)}
              {clearButton(triggersSf)}
            </div>
            <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: 5 }}>
              <textarea
                value={display(triggersSf)}
                disabled={locked}
                onChange={(e) => onEdit("triggers", e.target.value, editLabel("Trigger'lar"))}
                placeholder="(boş) — tetik yok"
                rows={3}
                className="mono"
                spellCheck={false}
                style={{
                  width: "100%",
                  resize: "vertical",
                  background: "var(--input-bg)",
                  border: "1px solid var(--input-border)",
                  borderRadius: 2,
                  padding: "5px 8px",
                  color: "var(--text-strong)",
                  fontFamily: "monospace",
                  fontSize: "var(--fs-md)",
                  outline: "none",
                }}
              />
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <span style={{ ...hintStyle, flex: 1 }}>
                  Ham alan (raw, isteğe bağlı): çoklu tetik kit sözdizimiyle yazılır; kayıt katmanı doğrular.
                </span>
                {!draft && !isNative ? (
                  <button type="button" className="uw-btn uw-btn-sm" style={{ height: 22, fontSize: "var(--fs-sm)", padding: "0 6px" }} onClick={onOpenCode}>
                    <SquareArrowOutUpRight size={11} /> Kodu Aç
                  </button>
                ) : null}
              </div>
            </div>
          </section>
        ) : null}

        {/* 6. Sold-in factions */}
        {soldSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Satıldığı Fraksiyonlar (sold_in)
              <span style={{ flex: 1 }} />
              {badgeFor(soldSf)}
              {clearButton(soldSf)}
            </div>
            <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 5, alignItems: "center" }}>
                {soldIds.length === 0 ? (
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Fraksiyon seçilmedi.</span>
                ) : (
                  soldIds.map((id) => {
                    const known = factionLabelById.has(id);
                    return (
                      <span
                        key={id}
                        className="uw-badge"
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: 4,
                          fontSize: "var(--fs-sm)",
                          height: 22,
                          color: known ? "var(--text)" : "var(--error)",
                          borderColor: known ? "var(--border)" : "var(--error)",
                        }}
                        title={known ? `${id} · ${factionLabelById.get(id)}` : `Bulunamadı: ${id}`}
                      >
                        <span className="mono">{factionLabelById.get(id) ?? id}</span>
                        {!known ? <span>· bulunamadı</span> : null}
                        <button
                          type="button"
                          aria-label={`${id} fraksiyonunu çıkar`}
                          title="Bu fraksiyonu sold_in listesinden çıkar"
                          disabled={locked}
                          style={{
                            display: "inline-flex",
                            alignItems: "center",
                            border: "none",
                            background: "transparent",
                            color: "var(--muted)",
                            cursor: locked ? "default" : "pointer",
                            padding: 0,
                          }}
                          onClick={() => onEdit("sold_in", removeFromListText(display(soldSf), soldIds.indexOf(id)), editLabel("Satıldığı fraksiyonlar"))}
                        >
                          <X size={11} />
                        </button>
                      </span>
                    );
                  })
                )}
              </div>
              <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                <div style={{ width: 260 }}>
                  <SearchSelect
                    value=""
                    options={factionOptions
                      .filter((o) => !soldIds.includes(o.value))
                      .map((o) => ({ value: o.value, label: o.label, sublabel: o.sublabel }))}
                    disabled={!canAddFaction}
                    height={26}
                    searchPlaceholder="Fraksiyon ara…"
                    placeholder="+ Fraksiyon Ekle"
                    onChange={(next) => {
                      if (!next) return;
                      onEdit("sold_in", addToListText(display(soldSf), next), editLabel(`fraksiyon ekle: ${next}`));
                    }}
                  />
                </div>
                {factionOptions.length === 0 ? (
                  <span style={{ ...hintStyle, color: "var(--warning)" }}>Atlas/projede fraksiyon bulunamadı.</span>
                ) : null}
              </div>
              <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
                Eşyanın dükkânlarda görüneceği fraksiyonlar (<span className="mono">list:ref:factions</span>; isteğe bağlı).
                Kırık fraksiyon referansı kaydetme sırasında kayıt katmanınca reddedilebilir.
              </div>
            </div>
          </section>
        ) : null}

          </details>
        </div>
        {warningsByField.size > 0 ? (
          <section className="uw-dev" style={{ ...groupStyle, padding: "6px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
            {Array.from(warningsByField.entries()).map(([field, list]) => (
              <div key={field} style={{ marginBottom: 3 }}>
                <span className="mono" style={{ color: "var(--muted)" }}>
                  {field}:
                </span>{" "}
                {list.join(" ")}
              </div>
            ))}
          </section>
        ) : null}
      </div>
      )}
    </div>
  );
}


