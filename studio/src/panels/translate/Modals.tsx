// Modals for the translation workshop: add language, glossary, import, export, batch.

import { useMemo, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { api, dialogs } from "../../api";
import { applyGlossaryText, newTerm, termsMatching } from "./glossary";
import type { Glossary, GlossaryTerm, ImportEntry, ImportPlan, LangScan, TrState, Unit } from "./types";
import {
  BACKUP_DIR, addLanguageFolder, applyImportPlain, bulkSetDisabled, defaultExportDir, exportData,
  planImport, readImportSource, saveGlossary, setUnitsState, type ReadImportResult,
} from "./workspace";

const overlay: CSSProperties = {
  position: "fixed",
  inset: 0,
  background: "rgba(0,0,0,0.45)",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  zIndex: 1000,
  padding: 20,
};

const box: CSSProperties = {
  width: "min(760px, 96vw)",
  maxHeight: "88vh",
  display: "flex",
  flexDirection: "column",
  background: "var(--surface)",
  color: "var(--text)",
  border: "1px solid var(--border-strong)",
  borderRadius: 2,
  boxShadow: "0 12px 40px rgba(0,0,0,0.45)",
};

const headerStyle: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 8,
  padding: "10px 14px",
  borderBottom: "1px solid var(--border)",
  background: "var(--chrome)",
  fontWeight: 600,
  fontSize: "var(--fs-md)",
  color: "var(--text-strong)",
};

const bodyStyle: CSSProperties = { padding: 14, overflowY: "auto", fontSize: "var(--fs-md)", lineHeight: 1.5 };
const footerStyle: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 8,
  justifyContent: "flex-end",
  padding: "10px 14px",
  borderTop: "1px solid var(--border)",
};

const inputStyle: CSSProperties = {
  height: 26,
  padding: "0 8px",
  borderRadius: 2,
  border: "1px solid var(--input-border)",
  background: "var(--input-bg)",
  color: "var(--text)",
  fontSize: "var(--fs-md)",
};

function Modal(props: { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; width?: number }) {
  return (
    <div style={overlay} role="dialog" aria-modal="true" aria-label={props.title} onClick={props.onClose}>
      <div style={{ ...box, width: props.width ? `min(${props.width}px, 96vw)` : box.width }} onClick={(e) => e.stopPropagation()}>
        <div style={headerStyle}>
          <span style={{ flex: 1 }}>{props.title}</span>
          <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" onClick={props.onClose} aria-label="Kapat">✕</button>
        </div>
        <div style={bodyStyle}>{props.children}</div>
        {props.footer && <div style={footerStyle}>{props.footer}</div>}
      </div>
    </div>
  );
}

function ErrorLine({ text }: { text: string | null }) {
  if (!text) return null;
  return <div style={{ color: "var(--error)", fontSize: "var(--fs-md)", marginTop: 8, whiteSpace: "pre-wrap" }}>{text}</div>;
}

function OkLine({ text }: { text: string | null }) {
  if (!text) return null;
  return <div style={{ color: "var(--success)", fontSize: "var(--fs-md)", marginTop: 8, whiteSpace: "pre-wrap" }}>{text}</div>;
}

// ---------------------------------------------------------------------------
// Add language
// ---------------------------------------------------------------------------

export function AddLanguageDialog(props: {
  root: string;
  langs: string[];
  sourceLang: string;
  onClose: () => void;
  onAdded: (code: string) => void;
}) {
  const [code, setCode] = useState("");
  const [mode, setMode] = useState<"empty" | "copy">("empty");
  const [fromLang, setFromLang] = useState(props.langs.find((l) => l !== props.sourceLang) ?? props.langs[0] ?? props.sourceLang);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    const c = code.trim();
    if (!c) {
      setError("Dil kodu yazın (ör. tr, de, pt_BR).");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await addLanguageFolder(props.root, c, mode, fromLang);
      props.onAdded(c);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      title="Dil ekle"
      onClose={props.onClose}
      footer={
        <>
          <button type="button" className="uw-btn uw-btn-sm" onClick={props.onClose}>İptal</button>
          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" disabled={busy} onClick={() => void submit()}>
            {busy ? "Oluşturuluyor…" : "Oluştur"}
          </button>
        </>
      }
    >
      <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <label style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span style={{ width: 150 }}>Dil kodu</span>
          <input style={{ ...inputStyle, width: 160 }} value={code} onChange={(e) => setCode(e.target.value)} placeholder="tr" spellCheck={false} />
        </label>
        <div style={{ color: "var(--muted)" }}>
          Klasör: <span className="mono">languages/{code.trim() || "<kod>"}/</span> — mevcut klasörün üstüne asla yazılmaz.
        </div>
        <label style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <input type="radio" checked={mode === "empty"} onChange={() => setMode("empty")} />
          <span>Boş iskelet — 14 modül CSV'si (BOM, değerler boş)</span>
        </label>
        <label style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <input type="radio" checked={mode === "copy"} onChange={() => setMode("copy")} />
          <span>Mevcut dilden kopyala, metinleri boşalt</span>
          <select style={inputStyle} value={fromLang} disabled={mode !== "copy"} onChange={(e) => setFromLang(e.target.value)}>
            {props.langs.map((l) => <option key={l} value={l}>{l}</option>)}
          </select>
        </label>
        <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)" }}>
          Anahtar sırası, yorumlar ve devre dışı satırlar kopyalanır; hedef metinler boş bırakılır. Native şablonundan kopyalama P1 adayıdır.
        </div>
        <ErrorLine text={error} />
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Glossary
// ---------------------------------------------------------------------------

export function GlossaryDialog(props: {
  root: string;
  lang: string;
  glossary: Glossary;
  scan: LangScan | null;
  onClose: () => void;
  onSaved: (glossary: Glossary) => void;
}) {
  const [glossary, setGlossary] = useState<Glossary>(() => ({
    version: props.glossary.version,
    terms: props.glossary.terms.map((t) => ({ ...t, forbidden: [...t.forbidden] })),
  }));
  const [selected, setSelected] = useState<number>(() => Math.max(0, props.glossary.terms.findIndex((t) => t.language === props.lang)));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const [showAll, setShowAll] = useState(false);

  const terms = glossary.terms;
  const term = terms[selected] ?? null;
  const consistency = useMemo(() => {
    if (!props.scan) return { warnings: 0, units: 0 };
    const list = props.scan.findings.filter((f) => f.code === "TR005");
    return { warnings: list.length, units: new Set(list.map((f) => `${f.file}:${f.key}`)).size };
  }, [props.scan]);

  const patchTerm = (patch: Partial<GlossaryTerm>) => {
    if (!term) return;
    setGlossary((g) => {
      const next = { ...g, terms: g.terms.map((t, i) => (i === selected ? { ...t, ...patch } : t)) };
      return next;
    });
  };

  const add = () => {
    const t = newTerm(props.lang);
    setGlossary((g) => ({ ...g, terms: [...g.terms, t] }));
    setSelected(terms.length);
  };

  const removeTerm = () => {
    if (!term) return;
    setGlossary((g) => ({ ...g, terms: g.terms.filter((_, i) => i !== selected) }));
    setSelected((i) => Math.max(0, i - 1));
  };

  const save = async () => {
    setBusy(true);
    setError(null);
    setOk(null);
    try {
      await saveGlossary(props.root, glossary);
      props.onSaved(glossary);
      setOk("Sözlük kaydedildi (.uw-studio/ceviri/glossary.toml).");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const visibleTerms = terms
    .map((t, i) => ({ t, i }))
    .filter(({ t }) => showAll || t.language === props.lang || !t.language);

  return (
    <Modal
      title={`Sözlük — dil: ${props.lang}`}
      width={860}
      onClose={props.onClose}
      footer={
        <>
          <span style={{ flex: 1, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            Tutarlılık: {consistency.warnings} uyarı, {consistency.units} birim (TR005)
          </span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={props.onClose}>Kapat</button>
          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" disabled={busy} onClick={() => void save()}>
            {busy ? "Kaydediliyor…" : "Kaydet"}
          </button>
        </>
      }
    >
      <div style={{ display: "flex", gap: 12, minHeight: 320 }}>
        <div style={{ width: 320, flexShrink: 0, display: "flex", flexDirection: "column", gap: 6 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <button type="button" className="uw-btn uw-btn-sm" onClick={add}>+ Terim</button>
            <label style={{ fontSize: "var(--fs-sm)", display: "inline-flex", alignItems: "center", gap: 4 }}>
              <input type="checkbox" checked={showAll} onChange={(e) => setShowAll(e.target.checked)} /> Tüm diller
            </label>
          </div>
          <div style={{ overflowY: "auto", border: "1px solid var(--border)", borderRadius: 2, flex: 1 }}>
            {visibleTerms.length === 0 && <div style={{ padding: 10, color: "var(--muted)" }}>Henüz terim yok. “+ Terim” ile ekleyin.</div>}
            {visibleTerms.map(({ t, i }) => (
              <button
                key={`${t.id}-${i}`}
                type="button"
                onClick={() => setSelected(i)}
                className={`uw-tr-row${selected === i ? " uw-tr-selected" : ""}`}
                style={{
                  display: "block", width: "100%", textAlign: "left", padding: "6px 8px", border: "none",
                  borderBottom: "1px solid var(--border)", background: selected === i ? "var(--list-selected)" : "transparent",
                  color: "var(--text)", cursor: "pointer",
                }}
              >
                <div style={{ fontSize: "var(--fs-md)", fontWeight: 600 }}>{t.source || "(kaynak)"} → {t.do_not_translate ? "(çevrilmez)" : (t.translation || "(çeviri)")}</div>
                <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>{t.language || "?"} · {t.match === "substring" ? "parça" : "sözcük"}{t.case_sensitive ? " · duyarlı" : ""}</div>
              </button>
            ))}
          </div>
        </div>
        <div style={{ flex: 1, minWidth: 0 }}>
          {!term ? (
            <div style={{ color: "var(--muted)", padding: 10 }}>Düzenlemek için soldan terim seçin.</div>
          ) : (
            <div style={{ display: "grid", gridTemplateColumns: "130px 1fr", gap: 8, alignItems: "center" }}>
              <span>Dil</span>
              <input style={inputStyle} value={term.language} onChange={(e) => patchTerm({ language: e.target.value.trim() })} />
              <span>Kaynak terim</span>
              <input style={inputStyle} value={term.source} onChange={(e) => patchTerm({ source: e.target.value })} />
              <span>Çeviri</span>
              <input style={inputStyle} value={term.translation} onChange={(e) => patchTerm({ translation: e.target.value })} />
              <span>Yasak biçimler</span>
              <input
                style={inputStyle}
                value={term.forbidden.join(", ")}
                placeholder="virgülle ayırın"
                onChange={(e) => patchTerm({ forbidden: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
              />
              <span>Eşleşme</span>
              <select style={inputStyle} value={term.match} onChange={(e) => patchTerm({ match: e.target.value === "substring" ? "substring" : "word" })}>
                <option value="word">sözcük</option>
                <option value="substring">parça</option>
              </select>
              <span>Seçenekler</span>
              <div style={{ display: "flex", gap: 12, flexWrap: "wrap" }}>
                <label style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
                  <input type="checkbox" checked={term.case_sensitive} onChange={(e) => patchTerm({ case_sensitive: e.target.checked })} /> Harf duyarlı
                </label>
                <label style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
                  <input type="checkbox" checked={term.do_not_translate} onChange={(e) => patchTerm({ do_not_translate: e.target.checked })} /> Çevrilmez
                </label>
              </div>
              <span>Not</span>
              <input style={inputStyle} value={term.note} onChange={(e) => patchTerm({ note: e.target.value })} />
              <span />
              <div>
                <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" onClick={removeTerm}>Terimi sil</button>
              </div>
            </div>
          )}
          <ErrorLine text={error} />
          <OkLine text={ok} />
        </div>
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

function actionLabel(action: string): string {
  switch (action) {
    case "new": return "Yeni";
    case "updated": return "Güncellenecek";
    case "same": return "Aynı";
    case "skipped-conflict": return "Atlanacak (dolu hedef)";
    case "skipped-disabled": return "Atlanacak (devre dışı)";
    case "skipped-empty": return "Atlanacak (boş kaynak)";
    default: return action;
  }
}

export function ImportDialog(props: {
  root: string;
  lang: string;
  sourceLang: string;
  files: string[];
  initialFile?: string | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const [sourcePath, setSourcePath] = useState("");
  const [format, setFormat] = useState("auto");
  const [defaultFile, setDefaultFile] = useState(props.initialFile ?? props.files[0] ?? "");
  const [mode, setMode] = useState<"merge" | "update" | "overwrite">("merge");
  const [delimiter, setDelimiter] = useState<"," | "\t">(",");
  const [clearEmpty, setClearEmpty] = useState(false);
  const [read, setRead] = useState<ReadImportResult | null>(null);
  const [plan, setPlan] = useState<ImportPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  const reset = () => {
    setRead(null);
    setPlan(null);
    setError(null);
    setOk(null);
  };

  const pickFolder = async () => {
    const p = await dialogs.pickFolder("Warband dil CSV klasörü seç (languages/<dil> ya da <dil> klasörü)");
    if (p) {
      setSourcePath(p);
      setFormat("warband-csv");
      reset();
    }
  };
  const pickFile = async () => {
    const p = await dialogs.pickFile("Çeviri dosyası seç", [{ name: "Çeviri", extensions: ["csv", "json", "tsv"] }]);
    if (p) {
      setSourcePath(p);
      setFormat("auto");
      reset();
    }
  };

  const preview = async () => {
    if (!sourcePath) {
      setError("Önce kaynak dosya ya da klasör seçin.");
      return;
    }
    setBusy(true);
    setError(null);
    setOk(null);
    try {
      const r = await readImportSource(sourcePath, props.lang, format, defaultFile || null, delimiter);
      const p = await planImport(props.root, props.lang, r.entries, mode, clearEmpty, props.sourceLang, r.format, r.warnings, r.corrupt);
      setRead(r);
      setPlan(p);
    } catch (e) {
      setError(String(e));
      setPlan(null);
    } finally {
      setBusy(false);
    }
  };

  const apply = async () => {
    if (!plan || !read) return;
    setBusy(true);
    setError(null);
    try {
      const res = await applyImportPlain(props.root, props.lang, plan, read.entries);
      setOk(`Uygulandı: ${res.written} dosya yazıldı. Yedek: ${res.backup ?? "yok"}`);
      setPlan(null);
      props.onDone();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const c = plan?.counts;
  return (
    <Modal
      title={`İçe Aktar — hedef dil: ${props.lang}`}
      width={820}
      onClose={props.onClose}
      footer={
        <>
          <span style={{ flex: 1, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            Ön izleme hiçbir şey yazmaz; uygulamada yedek `.uw-studio/backups/ceviri/` altına alınır.
          </span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={props.onClose}>Kapat</button>
          <button type="button" className="uw-btn uw-btn-sm" disabled={busy || !sourcePath} onClick={() => void preview()}>
            {busy && !plan ? "Okunuyor…" : "Ön izle"}
          </button>
          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" disabled={busy || !plan} onClick={() => void apply()}>
            {busy && plan ? "Uygulanıyor…" : "Uygula"}
          </button>
        </>
      }
    >
      <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => void pickFolder()}>Klasör seç…</button>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => void pickFile()}>Dosya seç…</button>
          <span className="mono" style={{ flex: 1, minWidth: 180, fontSize: "var(--fs-sm)", color: "var(--muted)", overflowWrap: "anywhere" }}>
            {sourcePath || "Kaynak seçilmedi"}
          </span>
        </div>
        <div style={{ display: "flex", gap: 12, flexWrap: "wrap", alignItems: "center" }}>
          <label>Biçim{" "}
            <select style={inputStyle} value={format} onChange={(e) => { setFormat(e.target.value); reset(); }}>
              <option value="auto">Otomatik</option>
              <option value="warband-csv">Warband CSV</option>
              <option value="bilingual-csv">İki dilli CSV/TSV</option>
              <option value="json">UW çeviri JSON (uw-tr/1)</option>
            </select>
          </label>
          <label>Hedef dosya{" "}
            <select style={inputStyle} value={defaultFile} onChange={(e) => { setDefaultFile(e.target.value); reset(); }}>
              <option value="">(kaynak adı / bağlam)</option>
              {props.files.map((f) => <option key={f} value={f}>{f}</option>)}
            </select>
          </label>
          <label>Ayırıcı{" "}
            <select style={inputStyle} value={delimiter} onChange={(e) => { setDelimiter(e.target.value === "\t" ? "\t" : ","); reset(); }}>
              <option value=",">virgül</option>
              <option value={"\t"}>sekme</option>
            </select>
          </label>
        </div>
        <fieldset style={{ border: "1px solid var(--border)", borderRadius: 2, padding: 8 }}>
          <legend style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>Mod</legend>
          <div style={{ display: "flex", gap: 14, flexWrap: "wrap" }}>
            <label><input type="radio" checked={mode === "merge"} onChange={() => { setMode("merge"); setPlan(null); }} /> Birleştir — yalnız boş/eksikleri doldur</label>
            <label><input type="radio" checked={mode === "update"} onChange={() => { setMode("update"); setPlan(null); }} /> Güncelle — dolu hedefi de değiştir</label>
            <label><input type="radio" checked={mode === "overwrite"} onChange={() => { setMode("overwrite"); setPlan(null); }} /> Üstüne yaz</label>
          </div>
          <label style={{ display: "inline-flex", gap: 5, alignItems: "center", marginTop: 6 }}>
            <input type="checkbox" checked={clearEmpty} onChange={(e) => { setClearEmpty(e.target.checked); setPlan(null); }} />
            Üstüne yazmada boş kaynak hedefi de boşaltsın
          </label>
        </fieldset>
        {plan && c && (
          <div style={{ border: "1px solid var(--border)", borderRadius: 2, padding: 10 }}>
            <div style={{ display: "flex", gap: 14, flexWrap: "wrap", fontWeight: 600 }}>
              <span>Yeni: {c.new}</span>
              <span>Güncellenecek: {c.updated}</span>
              <span>Aynı: {c.same}</span>
              <span>Atlanacak: {c.skipped}</span>
              <span>Çakışma: {c.conflicts}</span>
              <span>Bozuk satır: {c.corrupt}</span>
              <span>Yorum/devre dışı korunan: {c.commentsPreserved}</span>
            </div>
            {plan.warnings.length > 0 && (
              <div style={{ color: "var(--warning)", fontSize: "var(--fs-sm)", marginTop: 6 }}>{plan.warnings.join(" • ")}</div>
            )}
            <div style={{ maxHeight: 220, overflowY: "auto", marginTop: 8, borderTop: "1px solid var(--border)" }}>
              {plan.preview.length === 0 && <div style={{ padding: 8, color: "var(--muted)" }}>Değişiklik yok.</div>}
              {plan.preview.slice(0, 300).map((p, i) => (
                <div key={`${p.file}:${p.key}:${i}`} style={{ padding: "4px 2px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)" }}>
                  <span style={{ color: "var(--warning)", marginRight: 6 }}>{actionLabel(p.action)}</span>
                  <span className="mono">{p.file}:{p.key}</span>
                  <div style={{ color: "var(--muted)" }}>
                    {p.old !== null ? `eski: ${p.old.slice(0, 70)}` : "eski: (yok)"} → {p.new !== null ? `yeni: ${p.new.slice(0, 70)}` : "yeni: (boş)"}
                  </div>
                </div>
              ))}
              {plan.preview.length > 300 && <div style={{ padding: 6, color: "var(--faint)" }}>… {plan.preview.length - 300} satır daha</div>}
            </div>
          </div>
        )}
        <ErrorLine text={error} />
        <OkLine text={ok} />
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

export function ExportDialog(props: {
  root: string;
  lang: string;
  units: Unit[];
  filteredUnits: Unit[];
  state: TrState;
  onClose: () => void;
}) {
  const [target, setTarget] = useState(() => defaultExportDir(props.root));
  const [format, setFormat] = useState<"warband-csv" | "bilingual-csv" | "json">("bilingual-csv");
  const [scope, setScope] = useState<"all" | "filtered">("all");
  const [filter, setFilter] = useState<"all" | "missing" | "outdated" | "warned">("all");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);

  const chosen = useMemo(() => {
    const base = scope === "filtered" ? props.filteredUnits : props.units;
    return base.filter((u) => {
      if (filter === "missing") return u.state === "untranslated";
      if (filter === "outdated") return u.outdated;
      if (filter === "warned") return u.warnings.length > 0;
      return true;
    });
  }, [props.units, props.filteredUnits, scope, filter]);

  const run = async () => {
    if (!target.trim()) {
      setError("Hedef klasör yazın.");
      return;
    }
    setBusy(true);
    setError(null);
    setOk(null);
    try {
      const res = await exportData(props.root, target.trim(), props.lang, format, chosen, props.state);
      setOk(`${res.units} birim dışa aktarıldı:\n${res.files.join("\n")}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      title={`Dışa Aktar — dil: ${props.lang}`}
      width={680}
      onClose={props.onClose}
      footer={
        <>
          <button type="button" className="uw-btn uw-btn-sm" onClick={props.onClose}>Kapat</button>
          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" disabled={busy} onClick={() => void run()}>
            {busy ? "Yazılıyor…" : "Dışa Aktar"}
          </button>
        </>
      }
    >
      <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <label style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <span style={{ width: 90 }}>Hedef klasör</span>
          <input style={{ ...inputStyle, flex: 1 }} value={target} onChange={(e) => setTarget(e.target.value)} spellCheck={false} />
        </label>
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Varsayılan hedef proje içindeki <span className="mono">.uw-studio/ceviri/disa_aktarim/</span> klasörüdür; projenin <span className="mono">languages/</span> klasörüne yazmak reddedilir.
        </div>
        <fieldset style={{ border: "1px solid var(--border)", borderRadius: 2, padding: 8 }}>
          <legend style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>Biçim</legend>
          <div style={{ display: "flex", gap: 14, flexWrap: "wrap" }}>
            <label><input type="radio" checked={format === "warband-csv"} onChange={() => setFormat("warband-csv")} /> Warband CSV klasörü</label>
            <label><input type="radio" checked={format === "bilingual-csv"} onChange={() => setFormat("bilingual-csv")} /> İki dilli CSV</label>
            <label><input type="radio" checked={format === "json"} onChange={() => setFormat("json")} /> JSON (uw-tr/1)</label>
          </div>
        </fieldset>
        <div style={{ display: "flex", gap: 14, flexWrap: "wrap", alignItems: "center" }}>
          <label>Kapsam{" "}
            <select style={inputStyle} value={scope} onChange={(e) => setScope(e.target.value === "filtered" ? "filtered" : "all")}>
              <option value="all">Tüm birimler ({props.units.length})</option>
              <option value="filtered">Süzgeçteki birimler ({props.filteredUnits.length})</option>
            </select>
          </label>
          <label>Süzgeç{" "}
            <select style={inputStyle} value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)}>
              <option value="all">Tümü</option>
              <option value="missing">Yalnız eksikler</option>
              <option value="outdated">Yalnız eskimişler</option>
              <option value="warned">Yalnız uyarılılar</option>
            </select>
          </label>
          <span style={{ color: "var(--muted)" }}>Seçilen: {chosen.length} birim</span>
        </div>
        <ErrorLine text={error} />
        <OkLine text={ok} />
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Batch actions (preview/confirm + backup; state/disable/enable/copy source)
// ---------------------------------------------------------------------------

export function BatchDialog(props: {
  root: string;
  lang: string;
  sourceLang: string;
  scan: LangScan | null;
  filteredUnits: Unit[];
  onClose: () => void;
  onDone: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ok, setOk] = useState<string | null>(null);
  const units = props.filteredUnits;
  const eligible = units.filter((u) => u.state !== "disabled" && u.state !== "n/a");
  const active = units.filter((u) => u.state !== "disabled");
  const disabled = units.filter((u) => u.state === "disabled");
  const missingWithSource = units.filter((u) => u.state === "untranslated" && u.source && u.source !== "");

  const run = async (label: string, fn: () => Promise<string>) => {
    const yes = await dialogs.confirm(`${label}?\n\nSüzgeçteki ${units.length} birimden işlem görecekler yedeklenir; işlem öncesi onay.`, "Toplu işlem");
    if (!yes) return;
    setBusy(true);
    setError(null);
    setOk(null);
    try {
      const msg = await fn();
      setOk(msg);
      props.onDone();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const approve = () => run(`Denetle ve onayla: ${eligible.length} birim "onaylı" yapılsın mı`, async () => {
    const n = await setUnitsState(props.root, props.lang, eligible.map((u) => ({ file: u.file, key: u.key })), "reviewed", props.scan);
    return `${n} birim onaylandı.`;
  });
  const unapprove = () => run(`İncelemeyi kaldır: ${eligible.length} birim "çevrildi" olsun mu`, async () => {
    const n = await setUnitsState(props.root, props.lang, eligible.map((u) => ({ file: u.file, key: u.key })), "translated", props.scan);
    return `${n} birimin incelemesi kaldırıldı.`;
  });
  const disable = () => run(`Devre dışı bırak: ${active.length} etkin satırın başına ; eklensin mi`, async () => {
    const n = await bulkSetDisabled(props.root, props.lang, active.map((u) => ({ file: u.file, key: u.key })), true);
    return `${n} satır devre dışı bırakıldı (yorum/satır biçimi korunur).`;
  });
  const enable = () => run(`Etkinleştir: ${disabled.length} devre dışı satır açılsın mı`, async () => {
    const n = await bulkSetDisabled(props.root, props.lang, disabled.map((u) => ({ file: u.file, key: u.key })), false);
    return `${n} satır etkinleştirildi.`;
  });
  const copySource = () => run(`Kaynağı kopyala: ${missingWithSource.length} eksik birime kaynak metin yazılsın mı (TR004 uyarısıyla)`, async () => {
    const entries: ImportEntry[] = missingWithSource.map((u) => ({ file: u.file, key: u.key, target: u.source ?? "" }));
    const plan = await planImport(props.root, props.lang, entries, "update", true, props.sourceLang, "json", [], 0);
    const res = await applyImportPlain(props.root, props.lang, plan, entries);
    return `${plan.counts.new + plan.counts.updated} birime kaynak kopyalandı; yedek: ${res.backup ?? BACKUP_DIR}`;
  });

  return (
    <Modal
      title="Toplu işlemler (süzgeçteki birimler)"
      width={620}
      onClose={props.onClose}
      footer={<button type="button" className="uw-btn uw-btn-sm" onClick={props.onClose}>Kapat</button>}
    >
      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
        <div style={{ color: "var(--muted)" }}>
          Süzgeçte {units.length} birim var. Her işlem öncesi CSV dosyaları yedeklenir; ön izleme yerine onay kutusu gösterilir.
        </div>
        <button type="button" className="uw-btn uw-btn-sm" disabled={busy || eligible.length === 0} onClick={() => void approve()}>
          Onayla — {eligible.length} birim “onaylı” (reviewed)
        </button>
        <button type="button" className="uw-btn uw-btn-sm" disabled={busy || eligible.length === 0} onClick={() => void unapprove()}>
          İncelemeyi kaldır — {eligible.length} birim “çevrildi”
        </button>
        <button type="button" className="uw-btn uw-btn-sm" disabled={busy || active.length === 0} onClick={() => void disable()}>
          Devre dışı bırak — {active.length} etkin satıra ; ekle
        </button>
        <button type="button" className="uw-btn uw-btn-sm" disabled={busy || disabled.length === 0} onClick={() => void enable()}>
          Etkinleştir — {disabled.length} devre dışı satırın ; işaretini kaldır
        </button>
        <button type="button" className="uw-btn uw-btn-sm" disabled={busy || missingWithSource.length === 0} onClick={() => void copySource()}>
          Kaynağı kopyala — {missingWithSource.length} eksik birime kaynak metni yaz (taslak değil, kayıtlı)
        </button>
        <ErrorLine text={error} />
        <OkLine text={ok} />
      </div>
    </Modal>
  );
}

// Apply glossary helper re-exported for the unit editor (same logic as Rust).
export { applyGlossaryText, termsMatching };
export { api };
