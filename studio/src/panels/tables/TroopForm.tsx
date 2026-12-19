// Middle column of the Record Workshop (S06): schema-driven Troop form with
// Morgh Troop Editor parity — identity + two upgrade paths + faction, five
// attributes, seven proficiencies, 42 skill cells (24 named + 18 reserved),
// troop flags + 8 guarantees, two face codes and the advanced fields.

import type { CSSProperties } from "react";
import { RotateCcw, Save, SquareArrowOutUpRight, Trash2 } from "lucide-react";
import type { TableField, TableRecord } from "../../api";
import SearchSelect from "../../components/SearchSelect";
import {
  TROOP_ATTRIBUTE_LABELS,
  TROOP_FLAG_LABELS,
  TROOP_GUARANTEE_LABELS,
  TROOP_PROFICIENCY_LABELS,
  TROOP_SKILL_LABELS,
  initialDisplay,
  parseFlagNamesFromText,
  parsePartInt,
  serializeFlags,
  toggleFlagText,
  type ComputedEdits,
  type EditorState,
  type NewDraft,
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

const hintStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--faint)" };
const errorHintStyle: CSSProperties = { fontSize: "var(--fs-xs)", color: "var(--error)" };

function rowStyle(): CSSProperties {
  return {
    display: "grid",
    gridTemplateColumns: "170px minmax(0, 1fr) 82px",
    alignItems: "center",
    gap: 8,
    padding: "5px 10px",
    borderBottom: "1px solid var(--border)",
  };
}

export interface TroopFormProps {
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
  troopOptions: Array<{ value: string; label: string; sublabel?: string }>;
  saving: boolean;
  saveError: string | null;
  duplicate: boolean;
  onEdit: (draftKey: string, value: string, label: string) => void;
  onClearToggle: (fieldName: string, clear: boolean) => void;
  onSave: () => void;
  onOpenCode: () => void;
  onNativeOverride: () => void;
  onCancelDraft: () => void;
}

export default function TroopForm(props: TroopFormProps) {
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
    troopOptions,
    saving,
    saveError,
    duplicate,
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

  const isWrittenBadge = (sf: WorkshopSchemaField): "written" | "inherited" | "clearing" => {
    if (cleared[sf.name]) return "clearing";
    const field = fieldOf(sf.name);
    if (field?.written) return "written";
    if (!isNative && fieldDirty(sf)) return "written";
    return "inherited";
  };

  const badgeFor = (sf: WorkshopSchemaField) => {
    const state = isWrittenBadge(sf);
    if (state === "clearing") {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>Kalıtıma dönecek</span>;
    }
    if (state === "written") {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--link)" }}>Yazılan</span>;
    }
    if (draft && draft.mode === "new") {
      return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Kalıtım{draft.like ? `: ${draft.like}` : ""}</span>;
    }
    if (isNative) return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Native</span>;
    return <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Kalıtım</span>;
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
        className="uw-btn uw-btn-sm"
        style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 5px" }}
        title="Bu alanı bildirimden kaldır; Kaydet anında kalıtım değerine döner"
        onClick={() => onClearToggle(sf.name, true)}
      >
        <RotateCcw size={10} /> Kalıtıma döndür
      </button>
    );
  };

  const editLabel = (label: string, tag?: string) => (tag ? `${label}${tag}: ${record.id}` : `${label}: ${record.id}`);

  const renderNumberPart = (
    sf: WorkshopSchemaField,
    partName: string,
    label: string,
    width: number,
    opts?: { bar?: boolean; maxHint?: number; min?: number; step?: number },
  ) => {
    const raw = display(sf, partName);
    const parsed = parsePartInt(raw, width);
    const max = parsed.max ?? 2 ** width - 1;
    const min = opts?.min ?? 0;
    const invalid = !parsed.ok || parsed.value < min;
    const step = opts?.step ?? 1;
    const set = (next: string) => onEdit(`${sf.name}.${partName}`, next, editLabel(label));
    const nudge = (delta: number) => {
      const cur = Number.isFinite(parsed.value) ? parsed.value : min;
      const next = Math.max(min, Math.min(max, cur + delta * step));
      set(String(next));
    };
    return (
      <div key={`${sf.name}.${partName}`} style={{ display: "flex", alignItems: "center", gap: 6, padding: "4px 10px" }}>
        <span title={`${sf.name}.${partName}`} style={{ width: 142, fontSize: "var(--fs-md)", color: "var(--text)", flexShrink: 0 }}>
          {label}
        </span>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ width: 22, height: 24, padding: 0, justifyContent: "center" }}
          disabled={locked || Number.isFinite(parsed.value) && parsed.value <= min}
          aria-label={`${label} azalt`}
          onClick={() => nudge(-1)}
        >
          −
        </button>
        <input
          value={raw}
          disabled={locked}
          inputMode="numeric"
          aria-label={label}
          title={`Şema: ${sf.name}.${partName} · aralık ${min}–${max}`}
          onChange={(e) => set(e.target.value)}
          className="uw-input mono uw-num"
          style={{
            width: 64,
            height: 24,
            fontSize: "var(--fs-md)",
            padding: "0 6px",
            textAlign: "right",
            borderColor: invalid ? "var(--error)" : undefined,
          }}
          spellCheck={false}
        />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ width: 22, height: 24, padding: 0, justifyContent: "center" }}
          disabled={locked || parsed.value >= max}
          aria-label={`${label} artır`}
          onClick={() => nudge(1)}
        >
          +
        </button>
        {opts?.bar ? (
          <div
            title={`${raw} / ${max}${opts.maxHint ? ` (tipik 0–${opts.maxHint})` : ""}`}
            style={{ flex: 1, height: 6, borderRadius: 3, background: "var(--border)", overflow: "hidden", minWidth: 30 }}
          >
            <div
              style={{
                width: `${Math.max(0, Math.min(100, ((Number.isFinite(parsed.value) ? parsed.value : 0) / max) * 100))}%`,
                height: "100%",
                background: "var(--accent)",
              }}
            />
          </div>
        ) : null}
        <span style={invalid ? errorHintStyle : hintStyle}>
          {invalid ? `0–${max} aralığında tam sayı` : `0–${max}`}
        </span>
      </div>
    );
  };

  const renderScalar = (sf: WorkshopSchemaField, label: string, opts?: { help?: string; mono?: boolean }) => {
    // The id is the record's own; never the inherited base value (`like x`).
    const raw = sf.name === "id" ? record.id : display(sf);
    const invalid =
      sf.ty === "number_raw" && raw.trim() !== "" && !/^-?\d+$/.test(raw.trim());
    return (
      <div key={sf.name} style={{ ...rowStyle(), gridTemplateColumns: "170px minmax(0, 1fr) 110px" }}>
        <label
          htmlFor={`field-${record.id}-${sf.name}`}
          title={`${sf.name}${sf.source ? ` · ${sf.source}` : ""}`}
          style={{ fontSize: "var(--fs-md)", color: "var(--text)", display: "flex", flexDirection: "column" }}
        >
          <span>{label}</span>
          {opts?.help ? <span style={hintStyle}>{opts.help}</span> : null}
          {sf.source ? <span className="mono uw-dev" style={hintStyle}>{sf.source}</span> : null}
        </label>
        <input
          id={`field-${record.id}-${sf.name}`}
          value={raw}
          disabled={locked || sf.name === "id"}
          readOnly={sf.name === "id"}
          onChange={(e) => onEdit(sf.name, e.target.value, editLabel(label))}
          className={opts?.mono || sf.ty !== "text" ? "mono" : undefined}
          style={{
            ...inputStyle,
            fontFamily: opts?.mono || sf.ty !== "text" ? "monospace" : "inherit",
            borderColor: invalid ? "var(--error)" : undefined,
            color: sf.name === "id" ? "var(--muted)" : undefined,
          }}
          spellCheck={false}
        />
        <div style={{ display: "flex", alignItems: "center", justifyContent: "flex-end", gap: 4 }}>
          {badgeFor(sf)}
          {clearButton(sf)}
        </div>
      </div>
    );
  };

  // --- group field lookup ---------------------------------------------------
  const nameSf = schemaOf("name");
  const pluralSf = schemaOf("plural_name");
  const idSf = schemaOf("id");
  const upgrade1Sf = schemaOf("upgrade_1");
  const upgrade2Sf = schemaOf("upgrade_2");
  const factionSf = schemaOf("faction");
  const attrsSf = schemaOf("attributes");
  const profSf = schemaOf("weapon_proficiencies");
  const skillsSf = schemaOf("skills");
  const flagsSf = schemaOf("troop_flags");
  const face1Sf = schemaOf("face_code");
  const face2Sf = schemaOf("face_code_2");
  const sceneSf = schemaOf("scene");
  const reservedSf = schemaOf("reserved");
  const imageSf = schemaOf("troop_image");

  const refValue = (raw: string): string => {
    const t = raw.trim();
    if (t === "" || t === "none" || t === "0") return "none";
    return t.replace(/^.*\./, "");
  };

  const refSelect = (
    sf: WorkshopSchemaField,
    label: string,
    options: Array<{ value: string; label: string; sublabel?: string }>,
    allowNone: boolean,
  ) => {
    const raw = display(sf);
    const allOptions = allowNone
      ? [{ value: "none", label: "0 · yok", sublabel: "none" }, ...options]
      : options;
    // Options carry bare record ids (swadian_militia) while fields hold the kit
    // name (trp_swadian_militia): match either form.
    let norm = refValue(raw);
    if (!allOptions.some((o) => o.value === norm)) {
      const bare = norm.replace(/^(trp|itm|fac|pt|p)_/, "");
      if (allOptions.some((o) => o.value === bare)) norm = bare;
    }
    const exists = allOptions.some((o) => o.value === norm);
    const value = exists ? norm : "";
    return (
      <div key={sf.name} style={{ ...rowStyle(), gridTemplateColumns: "170px minmax(0, 1fr) 110px" }}>
        <label
          title={`${sf.name}${sf.source ? ` · ${sf.source}` : ""}`}
          style={{ fontSize: "var(--fs-md)", color: "var(--text)", display: "flex", flexDirection: "column" }}
        >
          <span>{label}</span>
          {sf.source ? <span className="mono uw-dev" style={hintStyle}>{sf.source}</span> : null}
        </label>
        <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
          <SearchSelect
            value={value}
            options={allOptions}
            disabled={locked}
            height={26}
            searchPlaceholder={`${label} ara...`}
            placeholder={value === "" ? "Seçin..." : undefined}
            onChange={(next) => onEdit(sf.name, next === "none" ? "none" : next, editLabel(label))}
          />
          {!exists && norm !== "" ? (
            <span style={hintStyle}>
              Bulunamadı: <span className="mono">{raw}</span> (değer korunuyor)
            </span>
          ) : null}
        </div>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "flex-end", gap: 4 }}>
          {badgeFor(sf)}
          {clearButton(sf)}
        </div>
      </div>
    );
  };

  // --- flags ---------------------------------------------------------------
  const flagNames = flagsSf ? parseFlagNamesFromText(display(flagsSf)) : [];
  const flagSet = new Set(flagNames);
  const hasFlagConstants = (flagsSf?.flagConstants.length ?? 0) > 0;
  const setFlags = (names: string[], label: string) => {
    if (!flagsSf) return;
    onEdit("troop_flags", serializeFlags(names, flagsSf), editLabel(label));
  };
  const toggleFlag = (flagName: string, label: string) => {
    if (!flagsSf) return;
    onEdit("troop_flags", toggleFlagText(display(flagsSf), flagName, flagsSf), editLabel(label));
  };
  const setFemale = (female: boolean) => {
    if (!flagsSf) return;
    if (female) {
      onEdit("troop_flags", toggleFlagText(display(flagsSf), "tf_female", flagsSf, true), editLabel("Cinsiyet"));
    } else {
      const names = parseFlagNamesFromText(display(flagsSf)).filter((n) => n !== "tf_female");
      setFlags(names, "Cinsiyet");
    }
  };
  const guaranteeNames = new Set(TROOP_GUARANTEE_LABELS.map(([n]) => n));
  const nonGuaranteeFlags = (flagsSf?.flagConstants ?? []).filter(
    (c) => c.bit !== null && c.name !== "tf_female" && c.name !== "tf_male" && !guaranteeNames.has(c.name),
  );

  const sourceLabel = draft
    ? "kaydedilmemiş taslak (henüz diskte yok)"
    : isNative
      ? "Native atlas kaydı (salt okunur)"
      : `${record.file}:${record.line}`;

  const modeBadge = draft
    ? "taslak"
    : isNative
      ? "native"
      : record.mode === "new"
        ? record.like
          ? `like ${record.like}`
          : "sıfırdan"
        : record.mode === "override"
          ? "override"
          : record.mode;

  const dirtyCount = computed.edits.length + computed.clears.length;
  const isUntouchedNewDraft = draft !== null && draft.mode === "new" && dirtyCount === 0;
  const isUntouchedOverrideDraft = draft !== null && draft.mode === "override" && dirtyCount === 0;
  const saveDisabled =
    record.mode === "decompile" ||
    saving ||
    duplicate ||
    computed.missingRequired.length > 0 ||
    (!isUntouchedNewDraft && dirtyCount === 0) ||
    isUntouchedOverrideDraft;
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

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, flex: 1, overflow: "hidden" }}>
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
        }}
      >
        <span className="mono uw-heading" style={{ fontSize: "var(--fs-lg)" }}>
          {record.kind}.{record.id}
        </span>
        <span className="uw-badge">{modeBadge}</span>
        {duplicate ? (
          <span className="uw-badge" style={{ color: "var(--error)", borderColor: "var(--error)" }} title="Aynı kimlik birden çok dosyada tanımlı; kaydetme engellendi">
            çift tanım
          </span>
        ) : null}
        {nameSf ? (
          <span style={{ fontSize: "var(--fs-md)", color: "var(--muted)", fontStyle: "italic" }}>
            “{display(nameSf) || "—"}”
          </span>
        ) : null}
        <span className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
          {sourceLabel}
        </span>
        <div style={{ flex: 1 }} />
        {isNative ? (
          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={onNativeOverride}>
            Native'yi ez (override taslağı)
          </button>
        ) : null}
        {draft ? (
          <button type="button" className="uw-btn uw-btn-sm" onClick={onCancelDraft} title="Kaydedilmemiş taslağı iptal et (Del)">
            <Trash2 size={12} /> Taslağı İptal Et
          </button>
        ) : null}
        {!draft && !isNative ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            title="Kaynak bildirimi editörde aç"
            onClick={onOpenCode}
          >
            <SquareArrowOutUpRight size={12} /> Kodu Aç
          </button>
        ) : null}
        {!isNative ? (
          <button
            type="button"
            className={dirtyCount > 0 || isUntouchedNewDraft ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
            disabled={saveDisabled}
            title={
              computed.missingRequired.length > 0
                ? `Zorunlu alanlar eksik: ${computed.missingRequired.join(", ")}`
                : isUntouchedOverrideDraft
                  ? "Override taslağı boş kaydedilemez; en az bir alanı değiştirin"
                  : "Seçili kaydı kaydet (Ctrl+S)"
            }
            onClick={onSave}
          >
            <Save size={12} /> Kaydet{dirtyCount > 0 ? ` (${dirtyCount})` : ""}
          </button>
        ) : null}
      </div>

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
        {computed.missingRequired.length > 0 ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "10px 12px 0" }}>
            <span className="mono">like none</span> için zorunlu alanlar yazılmalı:{" "}
            {computed.missingRequired.map((f) => schemaOf(f) ? f : f).join(", ")}
          </div>
        ) : null}
        {isNative ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "10px 12px 0" }}>
            Bu bir Native atlas kaydıdır (salt okunur). Düzenlemek için başlıktaki “Native'yi ez (override taslağı)”
            düğmesiyle bir override taslağı oluşturun; Kaydet'e bastığınızda <span className="mono">override troop.{record.id}</span> yazılır.
          </div>
        ) : null}
        {record.mode === "decompile" ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "10px 12px 0" }}>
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
        {unknownFields.length > 0 ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "10px 12px 0" }}>
            Şemada olmayan yazılı alanlar (form düzenlemez): <span className="mono">{unknownFields.map((f) => f.name).join(", ")}</span>
          </div>
        ) : null}

        {/* 1. Identity & promotion */}
        <section style={groupStyle}>
          <div style={groupHeader}>
            Kimlik & Terfi
            <span style={{ flex: 1 }} />
            <span style={{ fontWeight: 400, textTransform: "none", letterSpacing: 0 }}>id salt okunur</span>
          </div>
          {idSf ? renderScalar(idSf, "Kimlik (id)", { mono: true }) : null}
          {nameSf ? renderScalar(nameSf, "Tekil Ad") : null}
          {pluralSf ? renderScalar(pluralSf, "Çoğul Ad") : null}
          {upgrade1Sf ? refSelect(upgrade1Sf, "Terfi 1", troopOptions, true) : null}
          {upgrade2Sf ? refSelect(upgrade2Sf, "Terfi 2", troopOptions, true) : null}
          {factionSf ? refSelect(factionSf, "Fraksiyon", factionOptions, true) : null}
        </section>

        {/* 2. Attributes */}
        {attrsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Öznitelikler (8 bit, 0–255)
              <span style={{ flex: 1 }} />
              {badgeFor(attrsSf)}
              {clearButton(attrsSf)}
            </div>
            {["strength", "agility", "intelligence", "charisma", "level"].map((partName) => {
              const part = attrsSf.parts.find((p) => p.name === partName);
              if (!part) return null;
              return renderNumberPart(
                attrsSf,
                partName,
                TROOP_ATTRIBUTE_LABELS[partName] ?? partName,
                part.width,
                { step: 1, min: 0 },
              );
            })}
            <div style={{ padding: "4px 10px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              Aralık: 0–255.
            </div>
          </section>
        ) : null}

        {/* 3. Weapon proficiencies */}
        {profSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Silah Yetkinlikleri (10 bit, 0–1023)
              <span style={{ flex: 1 }} />
              {badgeFor(profSf)}
              {clearButton(profSf)}
            </div>
            {["one_handed", "two_handed", "polearm", "archery", "crossbow", "throwing", "firearm"].map((partName) => {
              const part = profSf.parts.find((p) => p.name === partName);
              if (!part) return null;
              return renderNumberPart(
                profSf,
                partName,
                TROOP_PROFICIENCY_LABELS[partName] ?? partName,
                part.width,
                { bar: true, maxHint: 1000, step: 1 },
              );
            })}
            <div style={{ padding: "4px 10px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              Tipik oyun aralığı 0–1000; üst sınır şemadan 1023 (10 bit).
            </div>
          </section>
        ) : null}

        {/* 4. Skills */}
        {skillsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Beceriler ({skillsSf.parts.length} yuva · 4 bit, 0–15)
              <span style={{ flex: 1 }} />
              {badgeFor(skillsSf)}
              {clearButton(skillsSf)}
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(132px, 1fr))", gap: 4, padding: 8 }}>
              {skillsSf.parts
                .filter((p) => TROOP_SKILL_LABELS[p.name] !== undefined)
                .map((part) => {
                  const raw = display(skillsSf, part.name);
                  const parsed = parsePartInt(raw, part.width);
                  const label = TROOP_SKILL_LABELS[part.name] ?? part.name;
                  return (
                    <label
                      key={part.name}
                      title={`${skillsSf.name}.${part.name} · 0–15`}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 4,
                        border: "1px solid var(--border)",
                        borderRadius: 3,
                        padding: "2px 4px 2px 6px",
                        fontSize: "var(--fs-sm)",
                        background: "var(--surface-subtle)",
                      }}
                    >
                      <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {label}
                      </span>
                      <input
                        value={raw}
                        disabled={locked}
                        inputMode="numeric"
                        aria-label={label}
                        onChange={(e) => onEdit(`${skillsSf.name}.${part.name}`, e.target.value, editLabel(label))}
                        className="uw-input mono uw-num"
                        style={{
                          width: 34,
                          height: 22,
                          fontSize: "var(--fs-sm)",
                          padding: "0 3px",
                          textAlign: "right",
                          borderColor: parsed.ok ? undefined : "var(--error)",
                        }}
                        spellCheck={false}
                      />
                    </label>
                  );
                })}
            </div>
            <details style={{ borderTop: "1px solid var(--border)", padding: "4px 10px" }}>
              <summary style={{ cursor: "pointer", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Ayrılmış yuvalar ({skillsSf.parts.filter((p) => TROOP_SKILL_LABELS[p.name] === undefined).length})
              </summary>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(132px, 1fr))", gap: 4, paddingTop: 6 }}>
                {skillsSf.parts
                  .filter((p) => TROOP_SKILL_LABELS[p.name] === undefined)
                  .map((part) => {
                    const raw = display(skillsSf, part.name);
                    const parsed = parsePartInt(raw, part.width);
                    return (
                      <label
                        key={part.name}
                        title={`${skillsSf.name}.${part.name} · 0–15`}
                        style={{ display: "flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}
                      >
                        <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis" }}>
                          {part.name}
                        </span>
                        <input
                          value={raw}
                          disabled={locked}
                          inputMode="numeric"
                          aria-label={part.name}
                          onChange={(e) => onEdit(`${skillsSf.name}.${part.name}`, e.target.value, editLabel(part.name))}
                          className="uw-input mono uw-num"
                          style={{
                            width: 34,
                            height: 22,
                            fontSize: "var(--fs-sm)",
                            padding: "0 3px",
                            textAlign: "right",
                            borderColor: parsed.ok ? undefined : "var(--error)",
                          }}
                        />
                      </label>
                    );
                  })}
              </div>
            </details>
          </section>
        ) : null}

        {/* 5. Flags & guarantees */}
        {flagsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Bayraklar & Garanti
              <span style={{ flex: 1 }} />
              {badgeFor(flagsSf)}
              {clearButton(flagsSf)}
            </div>
            {hasFlagConstants ? (
              <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: 8 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 14, fontSize: "var(--fs-md)" }}>
                  <span style={{ width: 70, color: "var(--muted)" }}>Cinsiyet:</span>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <input
                      type="radio"
                      name={`gender-${record.id}`}
                      checked={!flagSet.has("tf_female")}
                      disabled={locked}
                      onChange={() => setFemale(false)}
                    />
                    Erkek (varsayılan)
                  </label>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                    <input
                      type="radio"
                      name={`gender-${record.id}`}
                      checked={flagSet.has("tf_female")}
                      disabled={locked}
                      onChange={() => setFemale(true)}
                    />
                    Kadın <span className="mono" style={hintStyle}>tf_female</span>
                  </label>
                </div>
                <div>
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 4 }}>Bayraklar</div>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(185px, 1fr))", gap: 4 }}>
                    {nonGuaranteeFlags.map((c) => (
                      <label
                        key={c.name}
                        title={`${c.name} = ${c.value ?? 0}`}
                        style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-md)" }}
                      >
                        <input
                          type="checkbox"
                          checked={flagSet.has(c.name)}
                          disabled={locked}
                          onChange={() => toggleFlag(c.name, TROOP_FLAG_LABELS[c.name] ?? c.name)}
                        />
                        {TROOP_FLAG_LABELS[c.name] ?? c.name}
                      </label>
                    ))}
                  </div>
                </div>
                <div>
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 4 }}>
                    Garantiler ({TROOP_GUARANTEE_LABELS.length} kit bayrağı)
                  </div>
                  <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(145px, 1fr))", gap: 4 }}>
                    {TROOP_GUARANTEE_LABELS.map(([flag, label]) => (
                      <label
                        key={flag}
                        title={flag}
                        style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-md)" }}
                      >
                        <input
                          type="checkbox"
                          checked={flagSet.has(flag)}
                          disabled={locked}
                          onChange={() => toggleFlag(flag, label)}
                        />
                        {label}
                      </label>
                    ))}
                  </div>
                </div>
              </div>
            ) : (
              <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                Atlas bağlı değil: bayrak sabitleri gösterilemiyor. Ham değer:{" "}
                <input
                  value={display(flagsSf)}
                  disabled={locked}
                  onChange={(e) => onEdit("troop_flags", e.target.value, editLabel("Bayraklar"))}
                  className="mono"
                  style={{ ...inputStyle, maxWidth: 280 }}
                />
              </div>
            )}
          </section>
        ) : null}

        {/* 6. Face & advanced */}
        <section style={groupStyle}>
          <div style={groupHeader}>
            Yüz & Gelişmiş
            <span style={{ flex: 1 }} />
            {face1Sf ? badgeFor(face1Sf) : null}
          </div>
          {face1Sf ? renderScalar(face1Sf, "Yüz 1", { help: "oyun içi Ctrl+E ile üretilir", mono: true }) : null}
          {face2Sf ? renderScalar(face2Sf, "Yüz 2 (isteğe bağlı)", { help: "oyun içi Ctrl+E ile üretilir", mono: true }) : null}
          <details style={{ padding: "4px 10px" }}>
            <summary style={{ cursor: "pointer", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Gelişmiş: sahne (site/entry), ayrılmış, birlik görseli
            </summary>
            <div style={{ paddingTop: 6 }}>
              {sceneSf
                ? sceneSf.parts.map((part) => {
                    const raw = display(sceneSf, part.name);
                    const parsed = parsePartInt(raw, part.width);
                    const label = part.name === "site" ? "Sahne (site)" : part.name === "entry" ? "Giriş noktası (entry)" : part.name;
                    return (
                      <div key={part.name} style={rowStyle()}>
                        <label title={`${sceneSf.name}.${part.name}`} style={{ fontSize: "var(--fs-md)" }}>
                          {label}
                          <div className="mono" style={hintStyle}>
                            {sceneSf.name}.{part.name} · {part.ty ?? "sayı"} · 0–{2 ** part.width - 1}
                          </div>
                        </label>
                        <input
                          value={raw}
                          disabled={locked}
                          inputMode="numeric"
                          aria-label={label}
                          onChange={(e) => onEdit(`${sceneSf.name}.${part.name}`, e.target.value, editLabel(label))}
                          className="uw-input mono uw-num"
                          style={{ ...inputStyle, maxWidth: 160, borderColor: parsed.ok ? undefined : "var(--error)" }}
                        />
                        <span>{badgeFor(sceneSf)}</span>
                      </div>
                    );
                  })
                : null}
              {reservedSf ? renderScalar(reservedSf, "Ayrılmış (kit)", { mono: true }) : null}
              {imageSf ? renderScalar(imageSf, "Birlik görseli (isteğe bağlı)", { mono: true }) : null}
            </div>
          </details>
        </section>

        {/* Warnings by field */}
        {warningsByField.size > 0 ? (
          <section style={{ ...groupStyle, padding: "6px 10px", fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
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
    </div>
  );
}
