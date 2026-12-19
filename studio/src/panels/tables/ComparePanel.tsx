// S09 two-record comparison view: read-only side-by-side field/bits/list/raw
// diff with filters, overflow-friendly value cells, cross-table note, A->B /
// B->A single-row or all-diff copy into the target's draft (never disk).

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { ArrowLeftRight, Copy, X } from "lucide-react";
import SearchSelect, { type SearchSelectOption } from "../../components/SearchSelect";
import { dialogs } from "../../api";
import {
  compareRecords,
  countCompareDiffs,
  filterCompareRows,
  planCompareApply,
  type CompareDiffLine,
  type CompareDirection,
  type CompareRow,
  type CompareSide,
} from "./compareModel";
import type { BulkChange } from "./bulkModel";

export interface ComparePanelProps {
  activeTable: string;
  sideOptions: SearchSelectOption[];
  resolveSide: (value: string) => CompareSide | null;
  initialA: string | null;
  initialB: string | null;
  loadBaseSide: (table: string, baseRef: string) => Promise<CompareSide | null>;
  onApply: (changes: BulkChange[], label: string) => void;
  onOpenCode: (file: string, line: number) => void;
  onClose: () => void;
  error: string | null;
  saving: boolean;
}

const gridCols =
  "minmax(190px, 1.05fr) minmax(220px, 2fr) minmax(220px, 2fr) minmax(118px, 0.72fr)";

const smallBtn: CSSProperties = {
  height: 26,
  fontSize: "var(--fs-sm)",
  padding: "0 8px",
};

const cellText: CSSProperties = {
  whiteSpace: "pre-wrap",
  overflowWrap: "anywhere",
  wordBreak: "break-word",
  lineHeight: 1.4,
};

function isLongValue(value: string): boolean {
  if (value.length > 180) return true;
  let lines = 1;
  for (let i = 0; i < value.length; i += 1) {
    if (value.charCodeAt(i) === 10) {
      lines += 1;
      if (lines > 4) return true;
    }
  }
  return false;
}

const clampStyle: CSSProperties = {
  ...cellText,
  display: "-webkit-box",
  WebkitLineClamp: 4,
  WebkitBoxOrient: "vertical",
  overflow: "hidden",
};

function ValueCell(props: {
  row: CompareRow;
  side: "a" | "b";
  expanded: boolean;
  onToggle: () => void;
}) {
  const { row, side, expanded, onToggle } = props;
  const value = side === "a" ? row.a : row.b;
  const badge = side === "a" ? row.aBadge : row.bBadge;
  const long = isLongValue(value);
  const diff = !row.equal;
  return (
    <div
      style={{
        padding: "5px 8px",
        minWidth: 0,
        borderLeft: side === "a" ? "1px solid var(--border)" : "1px solid var(--border)",
        background: diff
          ? side === "a"
            ? "rgba(80,140,255,0.07)"
            : "rgba(255,180,0,0.07)"
          : undefined,
      }}
    >
      <div
        className="mono"
        title={value}
        style={{
          fontSize: "var(--fs-sm)",
          color: row.equal ? "var(--muted)" : "var(--text-strong)",
          ...(long && !expanded ? clampStyle : cellText),
        }}
      >
        {value === "" ? <span style={{ color: "var(--faint)" }}>(boş)</span> : value}
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 6, marginTop: 3, flexWrap: "wrap" }}>
        <span
          style={{
            fontSize: "var(--fs-xs)",
            color: badge === "Yazılan" ? "var(--link)" : badge === "Taslak" ? "var(--accent)" : "var(--faint)",
            border: "1px solid var(--border)",
            borderRadius: 8,
            padding: "0 5px",
            lineHeight: "15px",
          }}
        >
          {badge}
        </span>
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
          {value.length} karakter{value.includes("\n") ? ` · ${value.split("\n").length} satır` : ""}
        </span>
        {long ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ height: 18, fontSize: "var(--fs-xs)", padding: "0 5px" }}
            onClick={onToggle}
          >
            {expanded ? "Daralt" : "Tümünü göster"}
          </button>
        ) : null}
      </div>
    </div>
  );
}

export default function ComparePanel(props: ComparePanelProps) {
  const {
    sideOptions,
    resolveSide,
    initialA,
    initialB,
    loadBaseSide,
    onApply,
    onOpenCode,
    onClose,
    error,
    saving,
  } = props;

  const optionsValues = useMemo(() => sideOptions.map((o) => o.value), [sideOptions]);
  const [aValue, setAValue] = useState<string>(() => {
    if (initialA && sideOptions.some((o) => o.value === initialA)) return initialA;
    return sideOptions[0]?.value ?? "";
  });
  const [bValue, setBValue] = useState<string>(() => {
    if (initialB && sideOptions.some((o) => o.value === initialB)) return initialB;
    const other = sideOptions.find((o) => o.value !== initialA);
    return other?.value ?? sideOptions[0]?.value ?? "";
  });
  const [onlyDifferent, setOnlyDifferent] = useState(true);
  const [hideInherited, setHideInherited] = useState(false);
  const [expandParts, setExpandParts] = useState(false);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [expandedLines, setExpandedLines] = useState<Set<string>>(new Set());
  const [useBase, setUseBase] = useState(false);
  const [baseSide, setBaseSide] = useState<CompareSide | null>(null);
  const [baseLoading, setBaseLoading] = useState(false);
  const [baseError, setBaseError] = useState<string | null>(null);

  // Keep selections valid when entries reload / drafts are created / table changes.
  useEffect(() => {
    setAValue((prev) => {
      if (prev && optionsValues.includes(prev)) return prev;
      if (initialA && optionsValues.includes(initialA)) return initialA;
      return optionsValues[0] ?? "";
    });
    setBValue((prev) => {
      if (prev && optionsValues.includes(prev)) return prev;
      if (initialB && optionsValues.includes(initialB)) return initialB;
      return optionsValues.find((v) => v !== (initialA ?? optionsValues[0])) ?? optionsValues[0] ?? "";
    });
  }, [optionsValues, initialA, initialB]);

  useEffect(() => {
    setExpanded(new Set());
    setExpandedLines(new Set());
  }, [aValue, bValue, useBase, baseSide, onlyDifferent, hideInherited, expandParts]);

  const sideA = resolveSide(aValue);
  const normalSideB = resolveSide(bValue);
  const sideB = useBase && baseSide ? baseSide : normalSideB;
  const canUseBase =
    !!sideA && !sideA.isNative && sideA.mode === "new" && !!sideA.like && !useBase;

  const result = useMemo(() => {
    if (!sideA || !sideB) return null;
    return compareRecords(sideA, sideB);
  }, [sideA, sideB]);

  const visibleRows = useMemo(
    () =>
      result
        ? filterCompareRows(result.rows, { onlyDifferent, hideInherited, expandParts })
        : [],
    [result, onlyDifferent, hideInherited, expandParts],
  );

  const diffCount = result ? countCompareDiffs(result.rows) : 0;
  const planAB = result ? planCompareApply(result.rows, { a: sideA!, b: sideB! }, "a-to-b") : null;
  const planBA = result ? planCompareApply(result.rows, { a: sideA!, b: sideB! }, "b-to-a") : null;

  const toggleExpanded = (key: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };
  const toggleLines = (key: string) => {
    setExpandedLines((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const startBaseCompare = async () => {
    if (!sideA?.like) return;
    setBaseLoading(true);
    setBaseError(null);
    try {
      const side = await loadBaseSide(sideA.table, sideA.like);
      if (!side) {
        setBaseError(`Like tabanı yüklenemedi: ${sideA.like}`);
        return;
      }
      setBaseSide(side);
      setUseBase(true);
    } catch (e: unknown) {
      setBaseError(e instanceof Error ? e.message : String(e));
    } finally {
      setBaseLoading(false);
    }
  };

  const applySingle = (row: CompareRow, direction: CompareDirection) => {
    if (!sideA || !sideB || saving) return;
    const plan = planCompareApply([row], { a: sideA, b: sideB }, direction);
    if (plan.blockedReason || plan.changes.length === 0) return;
    const targetLabel = direction === "a-to-b" ? sideB.recordId : sideA.recordId;
    const sourceLabel = direction === "a-to-b" ? sideA.recordId : sideB.recordId;
    onApply(
      plan.changes,
      `Karşılaştırma ${direction === "a-to-b" ? "A→B" : "B→A"}: ${row.label} (${sourceLabel} → ${targetLabel})`,
    );
  };

  const applyAll = async (direction: CompareDirection) => {
    if (!sideA || !sideB || saving) return;
    const plan = planCompareApply(result?.rows ?? [], { a: sideA, b: sideB }, direction);
    if (plan.blockedReason || plan.changes.length === 0) return;
    const sourceLabel = direction === "a-to-b" ? sideA.recordId : sideB.recordId;
    const targetLabel = direction === "a-to-b" ? sideB.recordId : sideA.recordId;
    const ok = await dialogs.confirm(
      `${sourceLabel} kaynağının ${plan.changes.length} alan farkı ${targetLabel} kaydının taslağına yazılacak.\n` +
        "Bu görünüm salt okunurdur; değişiklikler Kaydet'e kadar diske yazılmaz ve tek geri al adımıdır.\nDevam edilsin mi?",
    );
    if (!ok) return;
    onApply(plan.changes, `Farkları kopyala: ${sourceLabel} → ${targetLabel} (${plan.changes.length} alan)`);
  };

  const renderDiffLines = (row: CompareRow) => {
    if (!row.lines || row.kind === "field" || row.equal) return null;
    const changed = row.lines.filter((line) => line.op !== "same");
    if (changed.length === 0) return null;
    const open = expandedLines.has(row.id);
    const shown = open ? changed : changed.slice(0, 60);
    const lineStyle = (line: CompareDiffLine): CSSProperties => ({
      padding: "2px 8px",
      fontFamily: "var(--font-mono, monospace)",
      fontSize: "var(--fs-xs)",
      whiteSpace: "pre-wrap",
      overflowWrap: "anywhere",
      wordBreak: "break-word",
      borderLeft: "1px solid var(--border)",
      color:
        line.op === "add"
          ? "var(--success)"
          : line.op === "remove"
            ? "var(--error)"
            : "var(--warning)",
      background:
        line.op === "add"
          ? "rgba(60,180,110,0.06)"
          : line.op === "remove"
            ? "rgba(220,70,70,0.06)"
            : "rgba(255,180,0,0.06)",
    });
    return (
      <>
        {shown.map((line, idx) => (
          <div
            key={`${row.id}:line:${idx}`}
            style={{
              display: "grid",
              gridTemplateColumns: gridCols,
              borderTop: "1px dashed var(--border)",
              background: "var(--surface-subtle)",
            }}
          >
            <div style={{ padding: "2px 8px", fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
              {line.op === "add" ? "+ eklendi" : line.op === "remove" ? "− çıktı" : "~ değişti"}
              {row.kind === "list" && line.aIndex ? ` · A #${line.aIndex}` : ""}
              {row.kind === "list" && line.bIndex ? ` · B #${line.bIndex}` : ""}
              {row.kind === "raw" && line.aIndex ? ` · satır ${line.aIndex}` : ""}
              {row.kind === "raw" && !line.aIndex && line.bIndex ? ` · satır ${line.bIndex}` : ""}
            </div>
            <div style={lineStyle(line)}>
              {line.op === "remove" ? `− ${line.a}` : line.op === "change" ? `~ ${line.a}` : ""}
            </div>
            <div style={lineStyle(line)}>
              {line.op === "add" ? `+ ${line.b}` : line.op === "change" ? `~ ${line.b}` : ""}
            </div>
            <div style={{ padding: "2px 8px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              {line.op === "add" ? "yalnız B" : line.op === "remove" ? "yalnız A" : "farklı"}
            </div>
          </div>
        ))}
        {changed.length > 60 ? (
          <div style={{ gridColumn: "1 / -1", padding: 4, textAlign: "center" }}>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 7px" }}
              onClick={() => toggleLines(row.id)}
            >
              {open ? "Satırları daralt" : `DEVAMI (${shown.length} / ${changed.length} satır)`}
            </button>
          </div>
        ) : null}
      </>
    );
  };

  const rowTargetTitle = (direction: CompareDirection): string => {
    const plan = direction === "a-to-b" ? planAB : planBA;
    if (!plan) return "";
    if (plan.blockedReason) return plan.blockedReason;
    const target = direction === "a-to-b" ? "B" : "A";
    return `${target} taslağına yaz (diske yazılmaz; Kaydet'e kadar bekler)`;
  };

  return (
    <div
      role="dialog"
      aria-label="İki kaydı karşılaştır"
      style={{
        position: "absolute",
        inset: 0,
        zIndex: 30,
        background: "var(--surface)",
        display: "flex",
        flexDirection: "column",
        minHeight: 0,
      }}
    >
      {/* Header row 1: title, A/B selectors, swap, base, close */}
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
        <strong style={{ fontSize: "var(--fs-md)" }}>Karşılaştır</strong>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>A</span>
        <div style={{ width: 280, maxWidth: "100%" }}>
          <SearchSelect
            value={aValue}
            onChange={(v) => {
              setAValue(v);
              setUseBase(false);
              setBaseSide(null);
              setBaseError(null);
            }}
            height={26}
            options={sideOptions}
            placeholder="A kaydı seç..."
            searchPlaceholder="Kayıt ara (ad / id / tablo)..."
            emptyText="Kayıt yok"
          />
        </div>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={smallBtn}
          disabled={useBase || baseLoading}
          title={useBase ? "Taban karşılaştırmasında A/B yer değiştirilemez; önce tabanı kapatın" : "A ve B'yi yer değiştir"}
          onClick={() => {
            setAValue(bValue);
            setBValue(aValue);
          }}
        >
          <ArrowLeftRight size={12} /> Yer değiştir
        </button>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>B</span>
        <div style={{ width: 280, maxWidth: "100%" }}>
          {useBase && baseSide ? (
            <div
              className="mono"
              style={{
                height: 26,
                display: "flex",
                alignItems: "center",
                padding: "0 8px",
                fontSize: "var(--fs-sm)",
                border: "1px dashed var(--accent)",
                borderRadius: 3,
                color: "var(--accent)",
              }}
              title="A kaydının like tabanı (Native)"
            >
              Taban: {sideA?.like ?? baseSide.recordId}
            </div>
          ) : (
            <SearchSelect
              value={bValue}
              onChange={setBValue}
              height={26}
              options={sideOptions}
              placeholder="B kaydı seç..."
              searchPlaceholder="Kayıt ara (ad / id / tablo)..."
              emptyText="Kayıt yok"
            />
          )}
        </div>
        {canUseBase ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={smallBtn}
            disabled={baseLoading}
            title={`A kaydının like tabanı (${sideA?.like}) Native kaydıyla karşılaştır`}
            onClick={() => void startBaseCompare()}
          >
            {baseLoading ? "Taban yükleniyor..." : "Tabanla karşılaştır (like)"}
          </button>
        ) : null}
        {useBase ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={smallBtn}
            onClick={() => {
              setUseBase(false);
              setBaseSide(null);
              setBaseError(null);
            }}
          >
            Tabanı kapat
          </button>
        ) : null}
        <span style={{ flex: 1 }} />
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onClose} title="Karşılaştırmayı kapat; taslaklar korunur">
          <X size={12} /> Düzenlemeye dön
        </button>
      </div>

      {/* Header row 2: filters and source buttons */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 12,
          padding: "4px 10px",
          borderBottom: "1px solid var(--border)",
          fontSize: "var(--fs-sm)",
          flexWrap: "wrap",
        }}
      >
        <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
          <input type="checkbox" checked={onlyDifferent} onChange={(e) => setOnlyDifferent(e.target.checked)} />
          Yalnız farklı alanlar
        </label>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
          <input type="checkbox" checked={hideInherited} onChange={(e) => setHideInherited(e.target.checked)} />
          Kalıtımı gizle
        </label>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
          <input type="checkbox" checked={expandParts} onChange={(e) => setExpandParts(e.target.checked)} />
          Parçaları aç
        </label>
        <span style={{ width: 1, height: 16, background: "var(--border)" }} />
        {sideA?.sourceFile ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ height: 22, fontSize: "var(--fs-sm)", padding: "0 6px" }}
            title={`${sideA.sourceFile}:${sideA.sourceLine}`}
            onClick={() => onOpenCode(sideA.sourceFile!, sideA.sourceLine ?? 1)}
          >
            A Kodu Aç
          </button>
        ) : null}
        {sideB?.sourceFile ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ height: 22, fontSize: "var(--fs-sm)", padding: "0 6px" }}
            title={`${sideB.sourceFile}:${sideB.sourceLine}`}
            onClick={() => onOpenCode(sideB.sourceFile!, sideB.sourceLine ?? 1)}
          >
            B Kodu Aç
          </button>
        ) : null}
        <span style={{ flex: 1 }} />
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
          Karşılaştırma salt okunurdur; A→B / B→A yalnız hedefin taslağına yazar.
        </span>
      </div>

      {error || baseError ? (
        <div style={{ flexShrink: 0, padding: "5px 10px", color: "var(--error)", fontSize: "var(--fs-sm)", borderBottom: "1px solid var(--border)" }}>
          {baseError ?? error}
        </div>
      ) : null}
      {result && (!result.sameTable || result.comparedFieldCount === 0) ? (
        <div
          style={{
            flexShrink: 0,
            padding: "5px 10px",
            color: result.comparedFieldCount === 0 ? "var(--error)" : "var(--warning)",
            background: "var(--surface-subtle)",
            fontSize: "var(--fs-sm)",
            borderBottom: "1px solid var(--border)",
          }}
        >
          {result.note}
        </div>
      ) : null}

      {!sideA || !sideB || !result ? (
        <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", color: "var(--muted)", fontSize: "var(--fs-md)" }}>
          Karşılaştırmak için A ve B kayıtlarını seçin.
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
          <div style={{ flexShrink: 0, padding: "4px 10px", fontSize: "var(--fs-sm)", color: "var(--muted)", display: "flex", gap: 12, flexWrap: "wrap", borderBottom: "1px solid var(--border)" }}>
            <span>
              A: <strong className="mono">{sideA.recordId}</strong> ({sideA.isNative ? "Native" : sideA.isDraft ? "taslak" : sideA.mode})
            </span>
            <span>↔</span>
            <span>
              B: <strong className="mono">{sideB.recordId}</strong> ({sideB.isNative ? "Native" : sideB.isDraft ? "taslak" : sideB.mode})
            </span>
            <span>·</span>
            <span>
              {result.comparedFieldCount} alan · {diffCount} fark · {visibleRows.length} satır gösteriliyor
            </span>
            {!result.sameTable ? <span style={{ color: "var(--warning)" }}>Farklı tablolar</span> : null}
          </div>
          <div style={{ flex: 1, minHeight: 0, overflow: "auto" }}>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: gridCols,
                fontSize: "var(--fs-xs)",
                fontWeight: 700,
                color: "var(--muted)",
                background: "var(--surface-subtle)",
                borderBottom: "1px solid var(--border)",
                position: "sticky",
                top: 0,
                zIndex: 2,
              }}
            >
              <div style={{ padding: "5px 8px" }}>ALAN</div>
              <div style={{ padding: "5px 8px", borderLeft: "1px solid var(--border)" }}>A · {sideA.recordId}</div>
              <div style={{ padding: "5px 8px", borderLeft: "1px solid var(--border)" }}>B · {sideB.recordId}</div>
              <div style={{ padding: "5px 8px", borderLeft: "1px solid var(--border)" }}>İŞLEM</div>
            </div>
            {visibleRows.length === 0 ? (
              <div style={{ padding: "18px 14px", fontSize: "var(--fs-md)", color: "var(--muted)", textAlign: "center" }}>
                {result.rows.length === 0
                  ? "Karşılaştırılabilir ortak alan yok."
                  : "Gösterilecek fark yok — kayıtlar karşılaştırılan alanlarda aynı."}
              </div>
            ) : (
              visibleRows.map((row) => {
                const keyA = `${row.id}:a`;
                const keyB = `${row.id}:b`;
                const abDisabled = !planAB || !!planAB.blockedReason || planAB.changes.length === 0 || saving;
                const baDisabled = !planBA || !!planBA.blockedReason || planBA.changes.length === 0 || saving;
                return (
                  <div key={row.id} style={{ borderBottom: "1px solid var(--border)" }}>
                    <div style={{ display: "grid", gridTemplateColumns: gridCols }}>
                      <div
                        style={{
                          padding: "5px 8px",
                          fontSize: "var(--fs-sm)",
                          color: row.equal ? "var(--muted)" : "var(--text-strong)",
                          minWidth: 0,
                        }}
                        title={`${row.field}${row.part ? `.${row.part}` : ""}`}
                      >
                        <div style={{ ...cellText, fontWeight: row.equal ? 400 : 600 }}>{row.label}</div>
                        <div style={{ display: "flex", gap: 4, flexWrap: "wrap", marginTop: 2 }}>
                          {row.kind === "bits" ? (
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>parça</span>
                          ) : row.kind === "list" ? (
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>liste</span>
                          ) : row.kind === "raw" ? (
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>ham metin</span>
                          ) : null}
                          {row.orderShift ? (
                            <span
                              style={{
                                fontSize: "var(--fs-xs)",
                                color: "var(--warning)",
                                border: "1px solid var(--warning)",
                                borderRadius: 8,
                                padding: "0 5px",
                                lineHeight: "15px",
                              }}
                            >
                              sıra kayması
                            </span>
                          ) : null}
                          {row.equal ? (
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>aynı</span>
                          ) : (
                            <span style={{ fontSize: "var(--fs-xs)", color: "var(--accent)" }}>farklı</span>
                          )}
                        </div>
                      </div>
                      <ValueCell
                        row={row}
                        side="a"
                        expanded={expanded.has(keyA)}
                        onToggle={() => toggleExpanded(keyA)}
                      />
                      <ValueCell
                        row={row}
                        side="b"
                        expanded={expanded.has(keyB)}
                        onToggle={() => toggleExpanded(keyB)}
                      />
                      <div
                        style={{
                          padding: "5px 8px",
                          borderLeft: "1px solid var(--border)",
                          display: "flex",
                          flexDirection: "column",
                          gap: 4,
                          alignItems: "stretch",
                        }}
                      >
                        {row.equal ? (
                          <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>—</span>
                        ) : (
                          <>
                            <button
                              type="button"
                              className="uw-btn uw-btn-sm"
                              style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 6px", justifyContent: "center" }}
                              disabled={abDisabled}
                              title={rowTargetTitle("a-to-b")}
                              onClick={() => applySingle(row, "a-to-b")}
                            >
                              A→B
                            </button>
                            <button
                              type="button"
                              className="uw-btn uw-btn-sm"
                              style={{ height: 22, fontSize: "var(--fs-xs)", padding: "0 6px", justifyContent: "center" }}
                              disabled={baDisabled}
                              title={rowTargetTitle("b-to-a")}
                              onClick={() => applySingle(row, "b-to-a")}
                            >
                              B→A
                            </button>
                            {((planAB && planAB.blockedReason && planAB.targetIsNative) ||
                              (planBA && planBA.blockedReason && planBA.targetIsNative)) ? (
                              <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.3 }}>
                                Native hedef salt okunur
                              </span>
                            ) : null}
                          </>
                        )}
                      </div>
                    </div>
                    {renderDiffLines(row)}
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {/* Footer: all-diff copy buttons */}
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
          {planAB?.blockedReason && planAB.targetIsNative
            ? "B Native kayıt: A→B kapalı. "
            : ""}
          {planBA?.blockedReason && planBA.targetIsNative
            ? "A Native kayıt: B→A kapalı. "
            : ""}
          Tüm farkları kopyalamak hedefin taslağına tek geri al adımıyla yazılır; dosyaya Kaydet ile gider.
          Farklı tablodaki hedef için kaydı o sekmede açıp Kaydet'i kullanın.
        </span>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={smallBtn}
          disabled={!planAB || !!planAB.blockedReason || planAB.changes.length === 0 || saving}
          title={planAB?.blockedReason ?? "A'nın tüm farklarını B taslağına kopyala (tek geri al adımı)"}
          onClick={() => void applyAll("a-to-b")}
        >
          <Copy size={12} /> A'nın tüm farklarını B'ye kopyala{planAB && planAB.changes.length > 0 ? ` (${planAB.changes.length})` : ""}
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={smallBtn}
          disabled={!planBA || !!planBA.blockedReason || planBA.changes.length === 0 || saving}
          title={planBA?.blockedReason ?? "B'nin tüm farklarını A taslağına kopyala (tek geri al adımı)"}
          onClick={() => void applyAll("b-to-a")}
        >
          <Copy size={12} /> B'nin tüm farklarını A'ya kopyala{planBA && planBA.changes.length > 0 ? ` (${planBA.changes.length})` : ""}
        </button>
        <button type="button" className="uw-btn uw-btn-sm" style={smallBtn} onClick={onClose}>
          Düzenlemeye dön
        </button>
      </div>
    </div>
  );
}
