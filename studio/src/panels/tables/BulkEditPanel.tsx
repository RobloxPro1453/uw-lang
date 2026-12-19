// S09 bulk-edit panel: multi-selection operations with live preview, clip /
// problematic-record resolution and safe draft or save+undo application.
// Every op is planned by the pure `bulkModel` (no disk writes happen here).

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { AlertTriangle, Save, Users, X } from "lucide-react";
import SearchSelect, { type SearchSelectOption } from "../../components/SearchSelect";
import {
  bulkFlagChoices,
  bulkListChoices,
  bulkNumericChoices,
  bulkRefChoices,
  bulkSetChoices,
  copyGroupsFor,
  planBulkEdit,
  resolveBulkPlan,
  type BulkChange,
  type BulkConfig,
  type BulkTarget,
  type BulkNumericMode,
} from "./bulkModel";
import type { WorkshopSchema } from "./workshopModel";
import { type TableMeta } from "./tableForms";
import { flagLabel } from "./fieldLabels";

export type BulkOp = "numeric" | "flags" | "set" | "list" | "replace_ref" | "copy";

export interface BulkEditPreset {
  op: BulkOp;
  fieldKey?: string;
  field?: string;
  action?: "add" | "remove";
  value?: string;
  oldId?: string;
  newId?: string;
  amount?: string;
  groups?: string[];
  scopeAll?: boolean;
}

export interface BulkSourceOption extends SearchSelectOption {
  value: string;
}

export interface BulkEditPanelProps {
  schema: WorkshopSchema;
  meta: TableMeta;
  table: string;
  /** Selected editable entries (project records and unsaved drafts). */
  targets: BulkTarget[];
  /** Every editable entry of the active table (for "tüm kayıtlar" scope). */
  allTargets: BulkTarget[];
  /** All table entries incl. Native atlas records (copy sources). */
  sourceTargets: BulkTarget[];
  sourceOptions: BulkSourceOption[];
  readOnlyNativeCount: number;
  refOptions: (table: string) => SearchSelectOption[];
  isKnownRef: (table: string, token: string) => boolean;
  preset: BulkEditPreset | null;
  presetId: number;
  writeBlockedReason: string | null;
  saving: boolean;
  saveError: string | null;
  onApplyDraft: (changes: BulkChange[], label: string) => void;
  onApplyAndSave: (changes: BulkChange[], label: string) => void;
  onClose: () => void;
  onSelectAll: () => void;
  onClearSelection: () => void;
}

const OP_LABELS: Record<BulkOp, string> = {
  numeric: "Sayısal değiştir",
  flags: "Bayrak aç / kapat",
  set: "Değer ayarla",
  list: "Listeye ekle / çıkar",
  replace_ref: "Referans değiştir",
  copy: "Kopyala (kaynaktan)",
};

const OP_HINTS: Record<BulkOp, string> = {
  numeric:
    "Sayısal alanlara ve paketli (bits) parçalara ekleme, çıkarma, çarpma ya da sabit değer uygular. Bit sınırı dışındaki değerler kırpılarak önizlenir; onay istemeden uygulanmaz.",
  flags:
    "Seçili bayrağı tüm hedef kayıtlarda açar ya da kapatır. Her bayrak için Dokunma / Aç / Kapat seçilir; cinsiyet ve garanti bayrakları dahildir.",
  set:
    "Tek bir sabit değeri tüm hedef kayıtlara yazar. Metin, sayı, referans, liste ve ham alanlarda biçim doğrulanır.",
  list:
    "Liste alanına değer ekler (sona ekler, zaten varsa dokunmaz) ya da değerin tüm tekrarlarını çıkarır; sıra korunur. Envanter 64 yuvayı aşarsa uyarı verir.",
  replace_ref:
    "Eski referansı hedeflerde yeni referansla değiştirir (ref, list:ref ve tuple içindeki tipli referanslar). Ham (raw) alanlara dokunmaz. Yeni hedef bilinen kayıtlarda yoksa kırık referans uyarısı verir.",
  copy:
    "Kaynak kaydın seçili alan gruplarındaki etkin değerleri (kalıtım dahil) hedef kayıtlara yazılan değer olarak kopyalar; fark olmayan alanlar atlanır.",
};

const panelBox: CSSProperties = {
  border: "1px solid var(--border)",
  borderRadius: 4,
  background: "var(--surface)",
  padding: "10px 12px",
};

const inputStyle: CSSProperties = {
  height: 26,
  fontSize: "var(--fs-sm)",
  padding: "0 7px",
  background: "var(--input-bg)",
  color: "var(--text)",
  border: "1px solid var(--input-border)",
  borderRadius: 3,
  minWidth: 0,
};

const smallBtn: CSSProperties = {
  height: 26,
  fontSize: "var(--fs-sm)",
  padding: "0 8px",
};

function formatCell(value: string): string {
  if (value === "") return "(boş)";
  return value;
}

export default function BulkEditPanel(props: BulkEditPanelProps) {
  const {
    schema,
    meta,
    table,
    targets,
    allTargets,
    sourceTargets,
    sourceOptions,
    readOnlyNativeCount,
    refOptions,
    isKnownRef,
    preset,
    presetId,
    writeBlockedReason,
    saving,
    saveError,
    onApplyDraft,
    onApplyAndSave,
    onClose,
    onSelectAll,
    onClearSelection,
  } = props;

  const numericChoices = useMemo(() => bulkNumericChoices(schema, meta), [schema, meta]);
  const flagChoices = useMemo(() => bulkFlagChoices(schema, meta), [schema, meta]);
  const setChoices = useMemo(() => bulkSetChoices(schema, meta), [schema, meta]);
  const listChoices = useMemo(() => bulkListChoices(schema, meta), [schema, meta]);
  const refChoices = useMemo(() => bulkRefChoices(schema, meta), [schema, meta]);
  const copyGroups = useMemo(() => copyGroupsFor(table, schema, meta), [table, schema, meta]);
  const firstFlags = flagChoices[0];

  const [op, setOp] = useState<BulkOp>(preset?.op ?? "numeric");
  const [numericKey, setNumericKey] = useState(preset?.fieldKey ?? numericChoices[0]?.key ?? "");
  const [numericMode, setNumericMode] = useState<BulkNumericMode>("set");
  const [numericAmount, setNumericAmount] = useState(preset?.amount ?? "");
  const [flagsKey, setFlagsKey] = useState(preset?.fieldKey ?? firstFlags?.key ?? "");
  const [flagActions, setFlagActions] = useState<Record<string, "on" | "off">>({});
  const [flagSearch, setFlagSearch] = useState("");
  const [setField, setSetField] = useState(preset?.field ?? setChoices[0]?.key ?? "");
  const [setValue, setSetValue] = useState(preset?.value ?? "");
  const [listField, setListField] = useState(preset?.field ?? listChoices[0]?.key ?? "");
  const [listAction, setListAction] = useState<"add" | "remove">(preset?.action ?? "add");
  const [listValue, setListValue] = useState(preset?.value ?? "");
  const [refKey, setRefKey] = useState(preset?.fieldKey ?? refChoices[0]?.key ?? "");
  const [replaceOld, setReplaceOld] = useState(preset?.oldId ?? "");
  const [replaceNew, setReplaceNew] = useState(preset?.newId ?? "");
  const [copySourceKey, setCopySourceKey] = useState("");
  const [copyGroupsSel, setCopyGroupsSel] = useState<Set<string>>(
    () => new Set(preset?.groups ?? copyGroups.map((g) => g.id)),
  );
  const [scopeAll, setScopeAll] = useState(preset?.scopeAll ?? false);
  const [approveClip, setApproveClip] = useState(false);
  const [skipProblematic, setSkipProblematic] = useState(false);
  const [previewLimit, setPreviewLimit] = useState(200);

  // New preset/session resets the form completely.
  useEffect(() => {
    if (presetId <= 0) return;
    setOp(preset?.op ?? "numeric");
    setNumericKey(preset?.fieldKey ?? bulkNumericChoices(schema, meta)[0]?.key ?? "");
    setNumericMode("set");
    setNumericAmount(preset?.amount ?? "");
    setFlagsKey(preset?.fieldKey ?? bulkFlagChoices(schema, meta)[0]?.key ?? "");
    setFlagActions({});
    setFlagSearch("");
    setSetField(preset?.field ?? bulkSetChoices(schema, meta)[0]?.key ?? "");
    setSetValue(preset?.value ?? "");
    setListField(preset?.field ?? bulkListChoices(schema, meta)[0]?.key ?? "");
    setListAction(preset?.action ?? "add");
    setListValue(preset?.value ?? "");
    setRefKey(preset?.fieldKey ?? bulkRefChoices(schema, meta)[0]?.key ?? "");
    setReplaceOld(preset?.oldId ?? "");
    setReplaceNew(preset?.newId ?? "");
    setCopySourceKey("");
    setCopyGroupsSel(new Set(preset?.groups ?? copyGroupsFor(table, schema, meta).map((g) => g.id)));
    setScopeAll(preset?.scopeAll ?? false);
    setApproveClip(false);
    setSkipProblematic(false);
    setPreviewLimit(200);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [presetId]);

  // Keep chooser keys valid if the table/schema changes underneath.
  useEffect(() => {
    if (!numericChoices.some((c) => c.key === numericKey)) setNumericKey(numericChoices[0]?.key ?? "");
    if (!flagChoices.some((c) => c.key === flagsKey)) {
      setFlagsKey(flagChoices[0]?.key ?? "");
      setFlagActions({});
    }
    if (!setChoices.some((c) => c.key === setField)) setSetField(setChoices[0]?.key ?? "");
    if (!listChoices.some((c) => c.key === listField)) setListField(listChoices[0]?.key ?? "");
    if (!refChoices.some((c) => c.key === refKey)) setRefKey(refChoices[0]?.key ?? "");
  }, [numericChoices, flagChoices, setChoices, listChoices, refChoices, numericKey, flagsKey, setField, listField, refKey]);

  const flagChoice = flagChoices.find((c) => c.key === flagsKey) ?? null;
  const setChoice = setChoices.find((c) => c.key === setField) ?? null;
  const listChoice = listChoices.find((c) => c.key === listField) ?? null;
  const refChoice = refChoices.find((c) => c.key === refKey) ?? null;
  const refTableHint = refChoice?.tables[0] ?? "";

  const config = useMemo<BulkConfig>(() => {
    switch (op) {
      case "numeric":
        return { op: "numeric", fieldKey: numericKey, mode: numericMode, amount: numericAmount };
      case "flags":
        return { op: "flags", fieldKey: flagsKey, actions: flagActions };
      case "set":
        return { op: "set", field: setField, value: setValue };
      case "list":
        return { op: "list", field: listField, action: listAction, value: listValue };
      case "replace_ref":
        return { op: "replace_ref", fieldKey: refKey, oldId: replaceOld, newId: replaceNew };
      case "copy":
        return { op: "copy", sourceKey: copySourceKey, groups: Array.from(copyGroupsSel) };
    }
  }, [
    op,
    numericKey,
    numericMode,
    numericAmount,
    flagsKey,
    flagActions,
    setField,
    setValue,
    listField,
    listAction,
    listValue,
    refKey,
    replaceOld,
    replaceNew,
    copySourceKey,
    copyGroupsSel,
  ]);

  const effectiveTargets = scopeAll ? allTargets : targets;
  const source = sourceTargets.find((t) => t.key === copySourceKey) ?? null;
  const plan = useMemo(
    () => planBulkEdit({ schema, meta, targets: effectiveTargets, source }, config),
    [schema, meta, effectiveTargets, source, config],
  );

  const signature = useMemo(
    () =>
      JSON.stringify([
        config,
        scopeAll,
        effectiveTargets.map((t) => t.key),
      ]),
    [config, scopeAll, effectiveTargets],
  );
  useEffect(() => {
    setApproveClip(false);
    setSkipProblematic(false);
    setPreviewLimit(200);
  }, [signature]);

  const resolved = useMemo(
    () => resolveBulkPlan(plan, { approveClip, skipProblematic }),
    [plan, approveClip, skipProblematic],
  );
  const applyChanges = resolved.changes;
  const rowsToShow = skipProblematic
    ? resolved.changes
    : resolved.changes.length > 0
      ? resolved.changes
      : plan.changes;
  const visibleRows = rowsToShow.slice(0, previewLimit);
  const label = `Toplu düzenleme: ${OP_LABELS[op]} · ${plan.changedRecordCount} kayıt`;
  const canApply =
    !saving &&
    !writeBlockedReason &&
    plan.errors.length === 0 &&
    !resolved.blocked &&
    applyChanges.length > 0;
  const numericChoice = numericChoices.find((c) => c.key === numericKey) ?? null;

  const selectionSummary = useMemo(() => {
    if (targets.length === 0) return "";
    const drafts = targets.filter((t) => t.isDraft).length;
    const parts = [
      `${targets.length - drafts} proje kaydı`,
      ...(drafts > 0 ? [`${drafts} taslak`] : []),
    ];
    const factionSf = schema.fields.find((f) => f.name === "faction");
    if (factionSf) {
      const counts = new Map<string, number>();
      for (const t of targets) {
        const value = t.display(factionSf).trim() || "(boş)";
        counts.set(value, (counts.get(value) ?? 0) + 1);
      }
      const top = Array.from(counts.entries())
        .sort((a, b) => b[1] - a[1])
        .slice(0, 3)
        .map(([value, count]) => `${value} (${count})`)
        .join(", ");
      if (top) parts.push(`Fraksiyon: ${top}`);
    }
    return parts.join(" · ");
  }, [targets, schema]);

  const filteredFlags = useMemo(() => {
    if (!flagChoice) return [];
    const q = flagSearch.trim().toLocaleLowerCase("tr");
    if (!q) return flagChoice.flags;
    return flagChoice.flags.filter(
      (flag) =>
        flag.name.toLocaleLowerCase("tr").includes(q) ||
        flagLabel(meta, flag.name).toLocaleLowerCase("tr").includes(q),
    );
  }, [flagChoice, flagSearch, meta]);

  const setFlagAction = (name: string, value: string) => {
    setFlagActions((prev) => {
      const next = { ...prev };
      if (value === "on" || value === "off") next[name] = value;
      else delete next[name];
      return next;
    });
  };

  const toggleCopyGroup = (id: string) => {
    setCopyGroupsSel((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const refTableOptions = (targetTable: string): SearchSelectOption[] => {
    if (!targetTable) return [];
    return [
      { value: "none", label: "0 · yok", sublabel: "none" },
      ...refOptions(targetTable),
    ];
  };

  const newRefKnown = replaceNew.trim() === "" ? null : !refTableHint ? null : isKnownRef(refTableHint, replaceNew.trim());

  return (
    <div
      style={{
        flex: 1,
        minWidth: 0,
        minHeight: 0,
        display: "flex",
        flexDirection: "column",
        overflow: "hidden",
        background: "var(--surface)",
      }}
    >
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 10px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
          flexWrap: "wrap",
        }}
      >
        <Users size={14} color="var(--accent)" />
        <strong style={{ fontSize: "var(--fs-md)" }}>
          Toplu Düzenleme — {targets.length} kayıt seçili
        </strong>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Tüm düzenlenebilir: {allTargets.length}
          {readOnlyNativeCount > 0 ? ` · ${readOnlyNativeCount} Native salt okunur` : ""}
        </span>
        {selectionSummary ? (
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }} title="Seçili kümenin ortak özeti">
            {selectionSummary}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onSelectAll}>
          Tümünü seç
        </button>
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onClearSelection}>
          Seçimi temizle
        </button>
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onClose} title="Toplu düzenlemeden forma dön">
          <X size={12} /> Düzenlemeye dön
        </button>
      </div>

      <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "8px 10px", display: "flex", flexDirection: "column", gap: 8 }}>
        {writeBlockedReason ? (
          <div style={{ ...panelBox, borderColor: "var(--warning)", color: "var(--warning)", fontSize: "var(--fs-sm)" }}>
            {writeBlockedReason}
          </div>
        ) : null}
        {readOnlyNativeCount > 0 ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.4 }}>
            {readOnlyNativeCount} Native atlas kaydı salt okunurdur; toplu düzenleme yalnız proje kayıtlarına ve taslaklara uygulanır.
            Native kaydı değiştirmek için önce override taslağı oluşturun.
          </div>
        ) : null}

        {/* Operation chooser */}
        <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
          {(Object.keys(OP_LABELS) as BulkOp[]).map((id) => (
            <button
              key={id}
              type="button"
              className={`uw-pill ${op === id ? "active" : ""}`}
              style={{ height: 24, fontSize: "var(--fs-sm)" }}
              onClick={() => setOp(id)}
            >
              {OP_LABELS[id]}
            </button>
          ))}
        </div>

        <div style={{ ...panelBox, display: "flex", flexDirection: "column", gap: 8 }}>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.4 }}>{OP_HINTS[op]}</div>

          {op === "numeric" ? (
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Alan</span>
              <div style={{ width: 330, maxWidth: "100%" }}>
                <SearchSelect
                  value={numericKey}
                  onChange={setNumericKey}
                  height={26}
                  options={numericChoices.map((c) => ({ value: c.key, label: c.label, sublabel: c.source }))}
                  placeholder="Sayısal alan seç..."
                  searchPlaceholder="Alan / parça ara..."
                  emptyText="Sayısal alan yok"
                />
              </div>
              <div style={{ display: "inline-flex", gap: 3 }}>
                {(
                  [
                    ["set", "Ayarla (=)"],
                    ["add", "Ekle (+)"],
                    ["sub", "Çıkar (−)"],
                    ["mul", "Çarp (×)"],
                  ] as Array<[BulkNumericMode, string]>
                ).map(([mode, text]) => (
                  <button
                    key={mode}
                    type="button"
                    className={`uw-pill ${numericMode === mode ? "active" : ""}`}
                    style={{ height: 24, fontSize: "var(--fs-sm)" }}
                    onClick={() => setNumericMode(mode)}
                  >
                    {text}
                  </button>
                ))}
              </div>
              <input
                aria-label="Sayısal miktar"
                value={numericAmount}
                onChange={(ece) => setNumericAmount(ece.target.value)}
                placeholder={numericChoice?.kind === "number_milli" ? "ör. 0.5" : "ör. 25"}
                className="mono"
                style={{ ...inputStyle, width: 120 }}
                spellCheck={false}
              />
              {numericChoice ? (
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  <span className="mono">{numericChoice.source}</span>
                  {numericChoice.kind === "bits"
                    ? ` · 0–${numericChoice.max}`
                    : numericChoice.kind === "number_milli"
                      ? " · ondalıklı (×1000 ham)"
                      : " · tam sayı"}
                </span>
              ) : (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>Bu tabloda sayısal alan yok.</span>
              )}
            </div>
          ) : null}

          {op === "flags" ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Alan</span>
                <div style={{ width: 330, maxWidth: "100%" }}>
                  <SearchSelect
                    value={flagsKey}
                    onChange={(v) => {
                      setFlagsKey(v);
                      setFlagActions({});
                    }}
                    height={26}
                    options={flagChoices.map((c) => ({
                      value: c.key,
                      label: c.label,
                      sublabel: `${c.flags.length} bayrak${c.zero ? ` · sıfır: ${c.zero}` : ""}`,
                    }))}
                    placeholder="Bayrak alanı seç..."
                    searchPlaceholder="Bayrak alanı ara..."
                    emptyText="Bayrak alanı yok"
                  />
                </div>
                {flagChoice && flagChoice.flags.length > 10 ? (
                  <input
                    value={flagSearch}
                    onChange={(e) => setFlagSearch(e.target.value)}
                    placeholder="Bayrak ara..."
                    style={{ ...inputStyle, width: 150 }}
                  />
                ) : null}
                {flagChoice?.zero ? (
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    Sıfır tabanı: <span className="mono">{flagChoice.zero}</span>
                  </span>
                ) : null}
              </div>
              {!flagChoice || flagChoice.flags.length === 0 ? (
                <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                  Bu alan için seçilebilir bayrak sabiti yok (atlas bağlı değil ya da şema bayrağı tanımlamıyor).
                </div>
              ) : (
                <div
                  style={{
                    maxHeight: 210,
                    overflow: "auto",
                    border: "1px solid var(--border)",
                    borderRadius: 3,
                    padding: 6,
                    display: "grid",
                    gridTemplateColumns: "repeat(auto-fill, minmax(235px, 1fr))",
                    gap: "4px 10px",
                  }}
                >
                  {filteredFlags.map((flag) => (
                    <label
                      key={flag.name}
                      title={`${flag.name} = ${flag.value ?? 0}`}
                      style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)" }}
                    >
                      <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {flagLabel(meta, flag.name)}
                      </span>
                      <select
                        aria-label={`${flagLabel(meta, flag.name)} işlemi`}
                        value={flagActions[flag.name] ?? ""}
                        onChange={(e) => setFlagAction(flag.name, e.target.value)}
                        style={{ ...inputStyle, height: 22, fontSize: "var(--fs-xs)", padding: "0 3px", width: 84 }}
                      >
                        <option value="">Dokunma</option>
                        <option value="on">Aç</option>
                        <option value="off">Kapat</option>
                      </select>
                    </label>
                  ))}
                  {filteredFlags.length === 0 ? (
                    <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Eşleşen bayrak yok.</span>
                  ) : null}
                </div>
              )}
            </div>
          ) : null}

          {op === "set" ? (
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Alan</span>
              <div style={{ width: 300, maxWidth: "100%" }}>
                <SearchSelect
                  value={setField}
                  onChange={setSetField}
                  height={26}
                  options={setChoices.map((c) => ({ value: c.key, label: c.label, sublabel: c.ty }))}
                  placeholder="Alan seç..."
                  searchPlaceholder="Alan ara..."
                  emptyText="Ayaralanabilir alan yok"
                />
              </div>
              {setChoice && setChoice.sf.ty.startsWith("ref:") ? (
                <div style={{ width: 300, maxWidth: "100%" }}>
                  <SearchSelect
                    value={setValue}
                    onChange={setSetValue}
                    height={26}
                    options={refTableOptions(setChoice.sf.ty.slice("ref:".length).trim())}
                    allowCustom
                    placeholder="Hedef referans..."
                    searchPlaceholder="Hedef ara ya da yaz..."
                  />
                </div>
              ) : setChoice?.ty === "bool" ? (
                <select value={setValue} onChange={(e) => setSetValue(e.target.value)} style={{ ...inputStyle, width: 120 }}>
                  <option value="true">true</option>
                  <option value="false">false</option>
                </select>
              ) : (
                <input
                  aria-label="Ayar değeri"
                  value={setValue}
                  onChange={(e) => setSetValue(e.target.value)}
                  placeholder={
                    setChoice?.ty === "flags:"
                      ? "[bayrak, ...]"
                      : setChoice?.ty.startsWith("list:")
                        ? "[ ... ]"
                        : "Yeni değer..."
                  }
                  className="mono"
                  style={{ ...inputStyle, width: 240 }}
                  spellCheck={false}
                />
              )}
              {setChoice ? (
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  <span className="mono">{setChoice.sf.name}</span> ({setChoice.ty})
                </span>
              ) : null}
            </div>
          ) : null}

          {op === "list" ? (
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Alan</span>
              <div style={{ width: 280, maxWidth: "100%" }}>
                <SearchSelect
                  value={listField}
                  onChange={setListField}
                  height={26}
                  options={listChoices.map((c) => ({
                    value: c.key,
                    label: c.label,
                    sublabel: c.kind === "ref" ? `ref:${c.refTable ?? "?"}` : "metin listesi",
                  }))}
                  placeholder="Liste alanı seç..."
                  searchPlaceholder="Liste alanı ara..."
                  emptyText="Bu tabloda liste alanı yok"
                />
              </div>
              <div style={{ display: "inline-flex", gap: 3 }}>
                {(
                  [
                    ["add", "Ekle (+)"],
                    ["remove", "Çıkar (−)"],
                  ] as Array<["add" | "remove", string]>
                ).map(([action, text]) => (
                  <button
                    key={action}
                    type="button"
                    className={`uw-pill ${listAction === action ? "active" : ""}`}
                    style={{ height: 24, fontSize: "var(--fs-sm)" }}
                    onClick={() => setListAction(action)}
                  >
                    {text}
                  </button>
                ))}
              </div>
              {listChoice?.kind === "ref" && listChoice.refTable ? (
                <div style={{ width: 300, maxWidth: "100%" }}>
                  <SearchSelect
                    value={listValue}
                    onChange={setListValue}
                    height={26}
                    options={refTableOptions(listChoice.refTable)}
                    allowCustom
                    placeholder="Kayıt kimliği..."
                    searchPlaceholder="Hedef ara ya da yaz..."
                  />
                </div>
              ) : (
                <input
                  aria-label="Liste değeri"
                  value={listValue}
                  onChange={(e) => setListValue(e.target.value)}
                  placeholder="Eklenecek / çıkarılacak değer..."
                  className="mono"
                  style={{ ...inputStyle, width: 240 }}
                  spellCheck={false}
                />
              )}
              {listChoice ? (
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  <span className="mono">{listChoice.field}</span>
                </span>
              ) : (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>Bu tabloda liste alanı yok.</span>
              )}
            </div>
          ) : null}

          {op === "replace_ref" ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Alan</span>
                <div style={{ width: 300, maxWidth: "100%" }}>
                  <SearchSelect
                    value={refKey}
                    onChange={setRefKey}
                    height={26}
                    options={refChoices.map((c) => ({
                      value: c.key,
                      label: c.label,
                      sublabel: `ref:${c.tables.join(", ")}`,
                    }))}
                    placeholder="Referans alanı seç..."
                    searchPlaceholder="Referans alanı ara..."
                    emptyText="Bu tabloda tipli referans alanı yok"
                  />
                </div>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Eski hedef</span>
                <div style={{ width: 240, maxWidth: "100%" }}>
                  <SearchSelect
                    value={replaceOld}
                    onChange={setReplaceOld}
                    height={26}
                    options={refTableOptions(refTableHint)}
                    allowCustom
                    placeholder="Eski referans..."
                    searchPlaceholder="Eski hedef ara ya da yaz..."
                  />
                </div>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>→ Yeni hedef</span>
                <div style={{ width: 240, maxWidth: "100%" }}>
                  <SearchSelect
                    value={replaceNew}
                    onChange={setReplaceNew}
                    height={26}
                    options={refTableOptions(refTableHint)}
                    allowCustom
                    placeholder="Yeni referans..."
                    searchPlaceholder="Yeni hedef ara ya da yaz..."
                  />
                </div>
              </div>
              {refChoice && replaceNew.trim() !== "" ? (
                newRefKnown === false ? (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--error)" }}>
                    Yeni hedef ({replaceNew.trim()}) bilinen kayıtlarda bulunamadı — kırık referans doğurabilir (uygulanabilir).
                  </div>
                ) : newRefKnown === true ? (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--success)" }}>
                    Yeni hedef bilinen kayıtlarda bulundu.
                  </div>
                ) : null
              ) : null}
              {refChoice ? (
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  Kapsam için aşağıdaki "tüm kayıtlara uygula" seçeneğini kullanabilirsiniz; "tüm birliklerde değiştir"
                  eşyası için Eşyalar sekmesindeki sağ raydan açın.
                </div>
              ) : null}
            </div>
          ) : null}

          {op === "copy" ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Kaynak</span>
                <div style={{ width: 340, maxWidth: "100%" }}>
                  <SearchSelect
                    value={copySourceKey}
                    onChange={setCopySourceKey}
                    height={26}
                    options={sourceOptions}
                    placeholder="Kaynak kayıt seç..."
                    searchPlaceholder="Kaynak kayıt ara (ad / id)..."
                    emptyText="Kaynak kayıt yok"
                  />
                </div>
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  Kaynak seçili kümenin içinde ya da dışında olabilir; kendisine kopyalanmaz.
                </span>
              </div>
              <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 6 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", width: 74 }}>Gruplar</span>
                {copyGroups.map((group) => (
                  <label key={group.id} style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)" }}>
                    <input
                      type="checkbox"
                      checked={copyGroupsSel.has(group.id)}
                      onChange={() => toggleCopyGroup(group.id)}
                    />
                    {group.label}
                  </label>
                ))}
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 6px" }}
                  onClick={() => setCopyGroupsSel(new Set(copyGroups.map((g) => g.id)))}
                >
                  Tümü
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 6px" }}
                  onClick={() => setCopyGroupsSel(new Set())}
                >
                  Hiçbiri
                </button>
              </div>
            </div>
          ) : null}

          <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            <input type="checkbox" checked={scopeAll} onChange={(e) => setScopeAll(e.target.checked)} />
            Bu tablodaki tüm düzenlenebilir kayıtlara uygula ({allTargets.length} kayıt)
            <span style={{ color: "var(--faint)" }}>
              — kapalıyken yalnız seçili {targets.length} kayıt hedeflenir
            </span>
          </label>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
            Kilit öngörüsü: Toplu alan değişiklikleri mevcut kayıtlarda sıra/numara üretmez; taslak new
            kayıtlar tablo sonuna eklenir ve <span className="mono">slots.lock [new_{table}]</span> ile
            kilitlenir. Kesin sonuç uw build kayıt etkisi raporunda; oyun içi davranış CHECKUP oyun deneyi ister.
          </div>
        </div>

        {plan.errors.length > 0 ? (
          <div style={{ ...panelBox, borderColor: "var(--error)", color: "var(--error)", fontSize: "var(--fs-sm)", lineHeight: 1.45 }}>
            {plan.errors.map((err, i) => (
              <div key={i}>{err}</div>
            ))}
          </div>
        ) : null}
        {saveError ? (
          <div style={{ ...panelBox, borderColor: "var(--error)", color: "var(--error)", fontSize: "var(--fs-sm)" }}>
            Kaydedilemedi: {saveError}
          </div>
        ) : null}

        {/* Summary */}
        <div style={{ display: "flex", flexWrap: "wrap", gap: 10, fontSize: "var(--fs-sm)", color: "var(--text)" }}>
          <span>
            Hedef: <strong>{plan.targetCount}</strong> kayıt
          </span>
          <span>
            Değişecek: <strong>{plan.changedRecordCount}</strong> kayıt · <strong>{plan.changes.length}</strong> alan
          </span>
          <span style={{ color: "var(--muted)" }}>Zaten aynı: {plan.unchangedCount} kayıt</span>
          {plan.clippedCount > 0 ? (
            <span style={{ color: "var(--warning)" }}>
              <AlertTriangle size={11} /> Sınırda kırpılacak: {plan.clippedCount} kayıt
            </span>
          ) : null}
          {plan.issues.length > 0 ? (
            <span style={{ color: "var(--error)" }}>
              <AlertTriangle size={11} /> Sorunlu kayıt: {plan.issues.length}
            </span>
          ) : null}
        </div>

        {plan.clippedCount > 0 || plan.issues.length > 0 ? (
          <div
            style={{
              ...panelBox,
              borderColor: "var(--warning)",
              display: "flex",
              flexDirection: "column",
              gap: 5,
              fontSize: "var(--fs-sm)",
            }}
          >
            {plan.clippedCount > 0 ? (
              <>
                <div style={{ color: "var(--warning)" }}>
                  Sınırda kırpılacak {plan.clippedCount} kayıt var (bit sınırı dışı). Kırpma sessiz olmaz: onaylayın ya da
                  sorunlu kayıtları atlayın.
                </div>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  <input type="checkbox" checked={approveClip} onChange={(e) => setApproveClip(e.target.checked)} />
                  Sınırda kırpılan değerleri onaylıyorum (kırpılarak uygulanır)
                </label>
              </>
            ) : null}
            {plan.clippedCount > 0 || plan.issues.length > 0 ? (
              <label style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <input
                  type="checkbox"
                  checked={skipProblematic}
                  onChange={(e) => setSkipProblematic(e.target.checked)}
                />
                Sorunlu kayıtları atla{resolved.skippedRecords > 0 ? ` (${resolved.skippedRecords} kayıt atlanıyor)` : ""}
              </label>
            ) : null}
            {plan.issues.length > 0 ? (
              <ul style={{ margin: "2px 0 0", paddingLeft: 16, color: "var(--error)", lineHeight: 1.4 }}>
                {plan.issues.slice(0, 8).map((issue, i) => (
                  <li key={i}>
                    <span className="mono">{issue.recordId}</span>: {issue.text}
                  </li>
                ))}
                {plan.issues.length > 8 ? <li>+{plan.issues.length - 8} sorun daha</li> : null}
              </ul>
            ) : null}
          </div>
        ) : null}
        {resolved.blocked && resolved.reason && plan.errors.length === 0 ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>{resolved.reason}</div>
        ) : null}

        {/* Preview */}
        <div style={{ ...panelBox, display: "flex", flexDirection: "column", gap: 6, padding: 0, overflow: "hidden" }}>
          <div
            style={{
              padding: "5px 9px",
              fontSize: "var(--fs-sm)",
              fontWeight: 700,
              color: "var(--muted)",
              borderBottom: "1px solid var(--border)",
              display: "flex",
              alignItems: "center",
              gap: 6,
            }}
          >
            <span>Önizleme ({rowsToShow.length} satır)</span>
            <span style={{ flex: 1 }} />
            <span style={{ fontWeight: 400, color: "var(--faint)" }}>
              Taslaklara uygulamak diske yazmaz; "Uygula ve Kaydet" doğrulanmış tek işlemle yazar (yedek + Ctrl+Z).
            </span>
          </div>
          {rowsToShow.length === 0 ? (
            <div style={{ padding: "10px 10px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              {plan.errors.length > 0
                ? "Önizleme için geçerli bir işlem seçin."
                : plan.issues.length > 0
                  ? "Uygulanacak değişiklik yok; sorunlu kayıtlar listede."
                  : "Değişiklik yok — hedef kayıtlar zaten istenen değerde (ya da seçim boş)."}
            </div>
          ) : (
            <div style={{ overflow: "auto", maxHeight: 310 }}>
              <div
                style={{
                  display: "grid",
                  gridTemplateColumns: "minmax(110px, 0.8fr) minmax(120px, 0.95fr) minmax(140px, 1.4fr) minmax(140px, 1.4fr) minmax(100px, 0.75fr)",
                  gap: 0,
                  fontSize: "var(--fs-xs)",
                  fontWeight: 700,
                  color: "var(--muted)",
                  background: "var(--surface-subtle)",
                  borderBottom: "1px solid var(--border)",
                  position: "sticky",
                  top: 0,
                  zIndex: 1,
                }}
              >
                {["Kayıt", "Alan", "Önce", "Sonra", "Durum"].map((h) => (
                  <div key={h} style={{ padding: "4px 8px" }}>
                    {h}
                  </div>
                ))}
              </div>
              {visibleRows.map((change, idx) => {
                const clipped = change.status === "clipped";
                return (
                  <div
                    key={`${change.entryKey}:${change.draftKey}:${idx}`}
                    style={{
                      display: "grid",
                      gridTemplateColumns: "minmax(110px, 0.8fr) minmax(120px, 0.95fr) minmax(140px, 1.4fr) minmax(140px, 1.4fr) minmax(100px, 0.75fr)",
                      borderBottom: "1px solid var(--border)",
                      fontSize: "var(--fs-sm)",
                      background: clipped ? "rgba(255,180,0,0.08)" : undefined,
                    }}
                  >
                    <div className="mono" style={{ padding: "4px 8px", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={change.recordId}>
                      {change.recordId}
                    </div>
                    <div style={{ padding: "4px 8px", color: "var(--muted)" }} title={`${change.field}${change.part ? `.${change.part}` : ""}`}>
                      {change.label}
                    </div>
                    <div
                      className="mono"
                      title={change.before}
                      style={{
                        padding: "4px 8px",
                        whiteSpace: "pre-wrap",
                        overflowWrap: "anywhere",
                        wordBreak: "break-word",
                        maxHeight: 54,
                        overflow: "hidden",
                        color: "var(--muted)",
                      }}
                    >
                      {formatCell(change.before)}
                    </div>
                    <div
                      className="mono"
                      title={change.after}
                      style={{
                        padding: "4px 8px",
                        whiteSpace: "pre-wrap",
                        overflowWrap: "anywhere",
                        wordBreak: "break-word",
                        maxHeight: 54,
                        overflow: "hidden",
                        color: clipped ? "var(--warning)" : "var(--success)",
                      }}
                    >
                      {formatCell(change.after)}
                    </div>
                    <div style={{ padding: "4px 8px", fontSize: "var(--fs-xs)", lineHeight: 1.35 }}>
                      <span
                        className={clipped ? "uw-badge uw-badge-accent" : "uw-badge"}
                        style={{ fontSize: "var(--fs-xs)", height: 16, padding: "0 5px", color: clipped ? "var(--warning)" : undefined }}
                      >
                        {clipped ? "sınır! kırpılacak" : "uygulanacak"}
                      </span>
                      {change.note ? (
                        <div style={{ color: clipped ? "var(--warning)" : "var(--faint)", marginTop: 2 }}>{change.note}</div>
                      ) : null}
                    </div>
                  </div>
                );
              })}
              {rowsToShow.length > visibleRows.length ? (
                <div style={{ padding: 6, textAlign: "center" }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    style={{ width: "100%", justifyContent: "center", fontSize: "var(--fs-sm)" }}
                    onClick={() => setPreviewLimit((n) => n + 200)}
                  >
                    DEVAMI ({visibleRows.length} / {rowsToShow.length})
                  </button>
                </div>
              ) : null}
            </div>
          )}
        </div>
      </div>

      {/* Footer actions */}
      <div
        style={{
          flexShrink: 0,
          borderTop: "1px solid var(--border)",
          background: "var(--surface-subtle)",
          padding: "6px 10px",
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
        }}
      >
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flex: 1, minWidth: 180 }}>
          {canApply
            ? `${resolved.changes.length} alan değişikliği ${plan.changedRecordCount} kayda tek adımda uygulanacak.`
            : resolved.blocked && resolved.reason
              ? resolved.reason
              : plan.errors.length > 0
                ? "İşlem ayarlarını düzeltin."
                : "Uygulanacak değişiklik yok."}
        </span>
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onClose}>
          İptal
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={smallBtn}
          disabled={!canApply}
          title="Değişiklikleri taslaklara uygula (diske yazmaz; tek geri al adımı)"
          onClick={() => onApplyDraft(applyChanges, label)}
        >
          Taslağa Uygula ({plan.changedRecordCount})
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm uw-btn-primary"
          style={smallBtn}
          disabled={!canApply}
          title="Doğrulanmış tek işlemle diske yaz (yedek + atomik yazım + Ctrl+Z)"
          onClick={() => onApplyAndSave(applyChanges, label)}
        >
          <Save size={12} /> {saving ? "Kaydediliyor..." : `Uygula ve Kaydet (${plan.changedRecordCount})`}
        </button>
      </div>
    </div>
  );
}
