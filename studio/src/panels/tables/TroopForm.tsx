// Middle column of the Record Workshop (S06): schema-driven Troop form with
// Morgh Troop Editor parity — identity + two upgrade paths + faction, five
// attributes, seven proficiencies, 42 skill cells (24 named + 18 reserved),
// troop flags + 8 guarantees, two face codes and the advanced fields.

import type { CSSProperties, ReactNode } from "react";
import { RotateCcw, Save, SquareArrowOutUpRight, Trash2 } from "lucide-react";
import type { TableField, TableRecord } from "../../api";
import SearchSelect from "../../components/SearchSelect";
import {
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

// Page layout (TASARIM_SISTEMI): sections are plain blocks on the page, not
// boxed cards; one readable column, no per-row borders.
const groupStyle: CSSProperties = {
  padding: "20px 32px 4px",
  maxWidth: 820,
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

function rowStyle(): CSSProperties {
  return {
    display: "grid",
    gridTemplateColumns: "180px minmax(0, 360px) 32px",
    alignItems: "center",
    gap: 12,
    padding: "4px 0",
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
  /** Equipment page (inventory + preview), rendered under the "Ekipman" tab. */
  equipment?: ReactNode;
  /** Links page (who uses this troop, upgrade tree), under "Bağlantılar". */
  links?: ReactNode;
  /** Human faction name for the header summary line. */
  factionLabel?: string;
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
    equipment,
    links,
    factionLabel,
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
      return (
        <span
          title="Bu kayıtta değiştirildi"
          style={{ width: 6, height: 6, borderRadius: 3, background: "var(--accent)", display: "inline-block" }}
        />
      );
    }
    // Inherited values are the normal case: no label at all.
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
        className="uw-btn-ghost uw-icon-btn"
        title="Değişikliği geri al (türetildiği birliğin değerine dön)"
        aria-label="Değişikliği geri al"
        onClick={() => onClearToggle(sf.name, true)}
      >
        <RotateCcw size={12} />
      </button>
    );
  };

  const editLabel = (label: string, tag?: string) => (tag ? `${label}${tag}: ${record.id}` : `${label}: ${record.id}`);

  const renderScalar = (sf: WorkshopSchemaField, label: string, opts?: { help?: string; mono?: boolean }) => {
    // The id is the record's own; never the inherited base value (`like x`).
    const raw = sf.name === "id" ? record.id : display(sf);
    const invalid =
      sf.ty === "number_raw" && raw.trim() !== "" && !/^-?\d+$/.test(raw.trim());
    return (
      <div key={sf.name} style={{ ...rowStyle(), gridTemplateColumns: "180px minmax(0, 360px) 32px" }}>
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

  const displayName = nameSf ? display(nameSf).trim() : "";
  const level = attrsSf && attrsSf.parts.some((p) => p.name === "level") ? display(attrsSf, "level").trim() : "";

  // --- character sheet helpers (TASARIM_SISTEMI §6: one sheet, the
  // everyday fields first, everything else folded under "Daha fazla") ----
  const statTile = (sf: WorkshopSchemaField, partName: string, label: string) => {
    const part = sf.parts.find((p) => p.name === partName);
    if (!part) return null;
    const raw = display(sf, partName);
    const parsed = parsePartInt(raw, part.width);
    return (
      <label key={partName} className="uw-stat-tile" title={`0–${parsed.max ?? 2 ** part.width - 1}`}>
        <input
          value={raw}
          disabled={locked}
          inputMode="numeric"
          aria-label={label}
          className={parsed.ok ? "uw-stat-input" : "uw-stat-input invalid"}
          onChange={(e) => onEdit(`${sf.name}.${partName}`, e.target.value, editLabel(label))}
          spellCheck={false}
        />
        <span>{label}</span>
      </label>
    );
  };
  const profRow = (sf: WorkshopSchemaField, partName: string, label: string) => {
    const part = sf.parts.find((p) => p.name === partName);
    if (!part) return null;
    const raw = display(sf, partName);
    const parsed = parsePartInt(raw, part.width);
    const pct = Math.max(0, Math.min(100, ((Number.isFinite(parsed.value) ? parsed.value : 0) / 500) * 100));
    return (
      <label key={partName} className="uw-prof-row">
        <span className="uw-prof-label">{label}</span>
        <span className="uw-prof-bar"><span style={{ width: `${pct}%` }} /></span>
        <input
          value={raw}
          disabled={locked}
          inputMode="numeric"
          aria-label={label}
          className={parsed.ok ? "uw-prof-input" : "uw-prof-input invalid"}
          onChange={(e) => onEdit(`${sf.name}.${partName}`, e.target.value, editLabel(label))}
          spellCheck={false}
        />
      </label>
    );
  };
  const pickRef = (
    sf: WorkshopSchemaField,
    label: string,
    options: Array<{ value: string; label: string; sublabel?: string }>,
    noneLabel: string,
  ) => {
    const raw = display(sf);
    const all = [{ value: "none", label: noneLabel }, ...options];
    let norm = refValue(raw);
    if (!all.some((o) => o.value === norm)) {
      const bare = norm.replace(/^(trp|itm|fac|pt|p)_/, "");
      if (all.some((o) => o.value === bare)) norm = bare;
    }
    return (
      <div className="uw-sheet-pick">
        <SearchSelect
          value={all.some((o) => o.value === norm) ? norm : ""}
          options={all}
          disabled={locked}
          height={30}
          searchPlaceholder={`${label} ara...`}
          placeholder={noneLabel}
          onChange={(next) => onEdit(sf.name, next === "none" ? "none" : next, editLabel(label))}
        />
      </div>
    );
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, flex: 1, overflow: "hidden" }}>
      <header className="uw-record-header" style={{ paddingBottom: 16 }}>
        <div style={{ display: "flex", alignItems: "flex-start", gap: 12 }}>
          <div style={{ minWidth: 0, flex: 1 }}>
            {nameSf && !locked ? (
              <input
                className="uw-title-input"
                value={display(nameSf)}
                aria-label="Birliğin adı"
                placeholder="Birliğin adı"
                onChange={(e) => onEdit(nameSf.name, e.target.value, editLabel("Ad"))}
                spellCheck={false}
              />
            ) : (
              <h1 className="uw-record-title">{displayName || record.id}</h1>
            )}
            <div className="uw-record-summary">
              <span>{factionLabel || "Fraksiyonsuz"}</span>
              {level ? <span>Seviye {level}</span> : null}
              {draft ? <span>kaydedilmedi</span> : isNative ? <span>oyunun kendi birliği</span> : null}
              {duplicate ? <span style={{ color: "var(--error)" }}>iki dosyada tanımlı: kaydedilemez</span> : null}
            </div>
          </div>
          {draft ? (
            <button type="button" className="uw-btn uw-btn-ghost" onClick={onCancelDraft} title="Kaydedilmemiş taslağı at (Del)">
              <Trash2 size={13} /> Vazgeç
            </button>
          ) : null}
          {isNative ? (
            <button type="button" className="uw-btn uw-btn-primary" onClick={onNativeOverride} title="Bu birliği projende değiştir">
              Düzenle
            </button>
          ) : (
            <button
              type="button"
              className="uw-btn uw-btn-primary"
              disabled={saveDisabled}
              title={
                computed.missingRequired.length > 0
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
      </header>

      <div className="uw-scroll" style={{ flex: 1, overflow: "auto", paddingBottom: 32 }}>
        {saveError ? (
          <div className="uw-banner uw-banner-error" style={{ margin: "12px 32px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
            Kaydedilemedi: {saveError}
          </div>
        ) : null}
        {record.error ? (
          <div className="uw-banner uw-banner-error" style={{ margin: "12px 32px 0", userSelect: "text", whiteSpace: "pre-wrap" }}>
            {record.error}
          </div>
        ) : null}
        {isNative ? (
          <div className="uw-banner uw-banner-info" style={{ margin: "16px 32px 0", maxWidth: 760 }}>
            Oyunun kendi birliği. Değiştirmek için <b>Düzenle</b>'ye bas.
          </div>
        ) : null}
        {warnings.length > 0 ? (
          <div className="uw-banner uw-banner-warn" style={{ margin: "12px 32px 0", display: "flex", flexDirection: "column", gap: 2 }}>
            {warnings.map((w, i) => (
              <span key={i}>{w.text}</span>
            ))}
          </div>
        ) : null}

        <div className="uw-sheet">
          <section className="uw-sheet-section">
            <h2>Kim</h2>
            <div className="uw-sheet-line">
              <span className="uw-sheet-label">Fraksiyonu</span>
              {factionSf ? pickRef(factionSf, "Fraksiyon", factionOptions, "Fraksiyonsuz") : null}
            </div>
            <div className="uw-sheet-line">
              <span className="uw-sheet-label">Terfi eder</span>
              {upgrade1Sf ? pickRef(upgrade1Sf, "Terfi", troopOptions, "Terfi etmez") : null}
              {upgrade2Sf && (refValue(display(upgrade2Sf)) !== "none" || (upgrade1Sf && refValue(display(upgrade1Sf)) !== "none")) ? (
                <>
                  <span className="uw-sheet-or">ya da</span>
                  {pickRef(upgrade2Sf, "İkinci terfi", troopOptions, "—")}
                </>
              ) : null}
            </div>
          </section>

          {attrsSf ? (
            <section className="uw-sheet-section">
              <h2>Güç</h2>
              <div className="uw-stat-row">
                {statTile(attrsSf, "level", "Seviye")}
                {statTile(attrsSf, "strength", "Güç")}
                {statTile(attrsSf, "agility", "Çeviklik")}
                {statTile(attrsSf, "intelligence", "Zekâ")}
                {statTile(attrsSf, "charisma", "Karizma")}
              </div>
            </section>
          ) : null}

          {profSf ? (
            <section className="uw-sheet-section">
              <h2>Silah ustalığı</h2>
              <div className="uw-prof-grid">
                {["one_handed", "two_handed", "polearm", "archery", "crossbow", "throwing", "firearm"].map((n) =>
                  profRow(profSf, n, TROOP_PROFICIENCY_LABELS[n] ?? n),
                )}
              </div>
            </section>
          ) : null}

          {equipment ? (
            <section className="uw-sheet-section">
              <h2>Teçhizat</h2>
              {equipment}
            </section>
          ) : null}

          <details className="uw-more">
            <summary>Daha fazla ayar</summary>
            {pluralSf ? renderScalar(pluralSf, "Çoğul adı") : null}
        {/* 4. Skills */}
        {skillsSf ? (
          <section style={groupStyle}>
            <div style={groupHeader}>
              Beceriler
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
              Bayraklar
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
                    Kadın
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
                    Her zaman kuşanır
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
            Yüz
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

        {idSf ? <div className="uw-dev">{renderScalar(idSf, "Kimlik (id)", { mono: true })}</div> : null}
        {links ? (
          <section style={groupStyle}>
            <div style={groupHeader}>Bağlantılar</div>
            {links}
          </section>
        ) : null}
        {!draft && !isNative ? (
          <div style={{ padding: "12px 0" }}>
            <button type="button" className="uw-btn" title="Bu birliğin kodunu aç" onClick={onOpenCode}>
              <SquareArrowOutUpRight size={13} /> Kodunu aç
            </button>
          </div>
        ) : null}
          </details>
        </div>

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
