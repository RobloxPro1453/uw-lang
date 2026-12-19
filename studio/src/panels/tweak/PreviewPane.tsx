import { useMemo } from "react";
import { ChevronDown, ChevronUp, Copy, FileDiff, FileText } from "lucide-react";
import { describeError, diffLines, diffStats, type PreviewResult } from "./model";

export type PreviewMode = "diff" | "source";

export interface PreviewPaneProps {
  preview: PreviewResult | null;
  busy: boolean;
  diskSource: string;
  diskExists: boolean;
  targetRel: string;
  open: boolean;
  mode: PreviewMode;
  onToggleOpen(): void;
  onModeChange(mode: PreviewMode): void;
  onCopy(): void;
  copied: boolean;
}

export default function PreviewPane({
  preview,
  busy,
  diskSource,
  diskExists,
  targetRel,
  open,
  mode,
  onToggleOpen,
  onModeChange,
  onCopy,
  copied,
}: PreviewPaneProps) {
  const ok = preview?.ok === true;
  const source = ok ? preview.source : "";
  const diff = useMemo(() => diffLines(diskSource, source), [diskSource, source]);
  const stats = useMemo(() => diffStats(diff), [diff]);
  const sourceLines = useMemo(() => (source === "" ? [] : source.replace(/\r\n/g, "\n").split("\n")), [source]);
  if (sourceLines.length > 0 && sourceLines[sourceLines.length - 1] === "") sourceLines.pop();

  return (
    <section className={`tweak-preview${open ? " open" : ""}`} aria-label="Üretilecek dosya önizlemesi">
      <div className="tweak-preview-head">
        <button
          type="button"
          className="tweak-preview-toggle"
          onClick={onToggleOpen}
          aria-expanded={open}
          title={open ? "Önizlemeyi daralt" : "Önizlemeyi aç"}
        >
          {open ? <ChevronDown size={13} /> : <ChevronUp size={13} />}
          <span className="tweak-preview-title">
            ÖNİZLEME <code>({targetRel})</code>
          </span>
        </button>
        <span className="tweak-preview-stats" aria-label="Fark özeti">
          <span className="diff-add">+{stats.added}</span> <span className="diff-del">−{stats.removed}</span>
        </span>
        {busy && <span className="tweak-preview-busy">hazırlanıyor…</span>}
        {!diskExists && <span className="tweak-pill">diskte yok — yeni oluşturulacak</span>}
        <div className="tweak-preview-tabs" role="tablist" aria-label="Önizleme görünümü">
          <button
            type="button"
            role="tab"
            aria-selected={mode === "diff"}
            className={`tweak-tab${mode === "diff" ? " active" : ""}`}
            onClick={() => onModeChange("diff")}
            title="Diskteki dosyayla satır farkı"
          >
            <FileDiff size={12} /> Fark
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "source"}
            className={`tweak-tab${mode === "source" ? " active" : ""}`}
            onClick={() => onModeChange("source")}
            title="Üretilecek .uw kaynağının tamamı"
          >
            <FileText size={12} /> Kaynak
          </button>
        </div>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="tweak-btn small"
          disabled={!ok}
          title="Üretilecek kaynağı panoya kopyala"
          onClick={onCopy}
        >
          <Copy size={12} /> {copied ? "Kopyalandı" : "Kopyala"}
        </button>
      </div>
      {open && (
        <div className="tweak-preview-body" tabIndex={0}>
          {preview === null ? (
            <div className="tweak-preview-note">Önizleme hazırlanıyor…</div>
          ) : !preview.ok ? (
            <div className="tweak-callout warn" role="alert">
              <strong>Taslak üretilemiyor:</strong> {describeError(preview.error)}
            </div>
          ) : mode === "diff" ? (
            diff.length === 0 ? (
              <div className="tweak-preview-note">
                {diskExists
                  ? "Değişiklik yok — diskteki dosyayla aynı."
                  : "Değişen ayar yok; yalnız boş iskelet dosya oluşturulacak."}
              </div>
            ) : (
              <pre className="tweak-diff" aria-label="Fark önizlemesi">
                {diff.map((line, i) => (
                  <div key={i} className={`tweak-diff-line diff-${line.type}`}>
                    <span className="tweak-diff-sign" aria-hidden="true">
                      {line.type === "add" ? "+" : line.type === "del" ? "−" : " "}
                    </span>
                    <span className="tweak-diff-text">{line.text}</span>
                  </div>
                ))}
              </pre>
            )
          ) : (
            <pre className="tweak-source" aria-label="Üretilecek UW kaynağı">
              {sourceLines.length === 0 ? (
                <div className="tweak-preview-note">Boş kaynak.</div>
              ) : (
                sourceLines.map((line, i) => (
                  <div key={i} className="tweak-source-line">
                    <span className="tweak-line-no" aria-hidden="true">
                      {i + 1}
                    </span>
                    <span className="tweak-source-text">{line}</span>
                  </div>
                ))
              )}
            </pre>
          )}
        </div>
      )}
    </section>
  );
}
