// Diller (CSV) sekmesi — Warband languages/<dil>/*.csv yerelleştirme atölyesi.
// Kanonik metin CSV + .uw name_<kod>; meta `.uw-studio/ceviri/`; yedekler
// `.uw-studio/backups/ceviri/` altında. Tüm yazımlar atomik Tauri yazıcısından geçer.

import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle, BookOpen, Check, Copy, Download, History, Languages, ListChecks, Loader2, Lock,
  Plus, RefreshCw, Search, ShieldCheck, Upload, Wand2,
} from "lucide-react";
import { api, dialogs } from "../../api";
import { useStudio } from "../../store";
import { hasActionableWarning, placeholders } from "./checks";
import { applyGlossaryText, termsMatching } from "./glossary";
import { AddLanguageDialog, BatchDialog, ExportDialog, GlossaryDialog, ImportDialog } from "./Modals";
import type { Glossary, HistoryEntry, LangScan, TmEntry, TrState, Unit } from "./types";
import {
  applyBaseline, buildContext, extractSources, listProjectFiles, loadGlossary, loadState,
  readHistory, readTm, saveState, saveUnit, saveUnitNote, scanLanguage, setUnitsState, tmSearchLocal,
  toggleUnitDisabled,
} from "./workspace";

type Filter = "all" | "missing" | "outdated" | "review" | "disabled" | "warned";
type ModalKind = null | "addLang" | "glossary" | "import" | "export" | "batch";

const MODULE_ORDER = [
  "dialogs", "factions", "game_menus", "game_strings", "info_pages", "item_kinds", "item_modifiers",
  "parties", "party_templates", "quests", "quick_strings", "skills", "skins", "troops",
  "ui", "uimain", "hints",
];

const NAME_TABLE: Record<string, { table: string; prefix: string }> = {
  "troops.csv": { table: "troops", prefix: "trp_" },
  "item_kinds.csv": { table: "items", prefix: "itm_" },
  "parties.csv": { table: "parties", prefix: "p_" },
  "factions.csv": { table: "factions", prefix: "fac_" },
  "quests.csv": { table: "quests", prefix: "qst_" },
  "skills.csv": { table: "skills", prefix: "skl_" },
  "info_pages.csv": { table: "info_pages", prefix: "ip_" },
  "party_templates.csv": { table: "party_templates", prefix: "pt_" },
  "item_modifiers.csv": { table: "item_modifiers", prefix: "imod_" },
};

const btnSm: React.CSSProperties = { height: 24, fontSize: "var(--fs-sm)", padding: "0 8px" };

function stateLabel(unit: Unit): string {
  if (unit.outdated) return "eskimiş";
  switch (unit.state) {
    case "untranslated": return "eksik";
    case "reviewed": return "onaylı";
    case "disabled": return "devre dışı";
    case "n/a": return "—";
    default: return "çevrildi";
  }
}

function stateColor(unit: Unit): string {
  if (unit.outdated) return "var(--warning)";
  switch (unit.state) {
    case "untranslated": return "var(--error)";
    case "reviewed": return "var(--success)";
    case "disabled": return "var(--faint)";
    case "n/a": return "var(--faint)";
    default: return "var(--accent)";
  }
}

function shortPreview(text: string | null | undefined, max = 110): string {
  const clean = (text ?? "").replace(/\s+/g, " ").trim();
  return clean.length > max ? `${clean.slice(0, max)}…` : clean;
}

export default function LanguagesTab(props: { root: string; onOpenRecords: () => void }) {
  const { root } = props;
  const store = useStudio();

  const [langs, setLangs] = useState<string[]>([]);
  const [sourceLang, setSourceLang] = useState("en");
  const [targetLang, setTargetLang] = useState("");
  const [glossary, setGlossary] = useState<Glossary>({ version: 1, terms: [] });
  const [state, setState] = useState<TrState>({ version: 1, sourceLanguage: "en", languages: {} });
  const [scan, setScan] = useState<LangScan | null>(null);
  const [tmEntries, setTmEntries] = useState<TmEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);

  const [selectedFile, setSelectedFile] = useState<string>("all");
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [visibleCount, setVisibleCount] = useState(150);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [actionMsg, setActionMsg] = useState<string | null>(null);
  const [modal, setModal] = useState<ModalKind>(null);
  const [showFindings, setShowFindings] = useState(false);
  const [findingsLimit, setFindingsLimit] = useState(120);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [noteDraft, setNoteDraft] = useState("");
  const [showEscapes, setShowEscapes] = useState(false);

  const seqRef = useRef(0);
  const targetRef = useRef(targetLang);
  targetRef.current = targetLang;

  // ---- Load project (files, meta, source catalog, scan) -------------------
  useEffect(() => {
    let cancelled = false;
    const seq = ++seqRef.current;
    (async () => {
      setLoading(true);
      setError(null);
      try {
        const pf = await listProjectFiles(root);
        if (cancelled || seq !== seqRef.current) return;
        const ls = Object.keys(pf.languages).filter((l) => (pf.languages[l] ?? []).length > 0).sort();
        setLangs(ls);
        const g = await loadGlossary(root);
        const st = await loadState(root);
        const src = st.sourceLanguage || "en";
        const nextTarget = targetRef.current && ls.includes(targetRef.current)
          ? targetRef.current
          : (ls.find((l) => l !== src) ?? ls[0] ?? "");
        const cat = await extractSources(root, src);
        if (cancelled || seq !== seqRef.current) return;
        setSourceLang(src);
        setGlossary(g);
        setState(st);
        if (nextTarget !== targetRef.current) setTargetLang(nextTarget);
        if (nextTarget) {
          const sc = await scanLanguage(root, nextTarget, src, g, st, cat);
          if (cancelled || seq !== seqRef.current) return;
          setScan(sc);
          const tm = await readTm(root);
          if (!cancelled && seq === seqRef.current) setTmEntries(tm);
        } else {
          setScan(null);
          setTmEntries([]);
        }
      } catch (e) {
        if (!cancelled) {
          setError(String(e));
          setScan(null);
        }
      } finally {
        if (!cancelled && seq === seqRef.current) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [root, reloadNonce, targetLang]);

  useEffect(() => {
    setSelectedFile("all");
    setSelectedKey(null);
    setFilter("all");
    setQuery("");
    setDrafts({});
    setHistory([]);
    setNoteDraft("");
    setActionError(null);
    setActionMsg(null);
  }, [root, targetLang]);

  useEffect(() => {
    setVisibleCount(150);
  }, [selectedFile, filter, deferredQuery, targetLang]);

  const reload = useCallback(() => setReloadNonce((n) => n + 1), []);

  const allUnits = useMemo<Unit[]>(() => {
    if (!scan) return [];
    const out: Unit[] = [];
    for (const f of Object.values(scan.files)) out.push(...f.units);
    return out;
  }, [scan]);

  const fileNames = useMemo(() => {
    if (!scan) return [];
    const present = Object.keys(scan.files);
    return present.slice().sort((a, b) => {
      const sa = a.replace(/\.csv$/i, "");
      const sb = b.replace(/\.csv$/i, "");
      const ia = MODULE_ORDER.indexOf(sa);
      const ib = MODULE_ORDER.indexOf(sb);
      if (ia >= 0 && ib >= 0) return ia - ib;
      if (ia >= 0) return -1;
      if (ib >= 0) return 1;
      return a.localeCompare(b);
    });
  }, [scan]);

  const filteredUnits = useMemo(() => {
    const q = deferredQuery.trim().toLocaleLowerCase("tr");
    return allUnits.filter((u) => {
      if (selectedFile !== "all" && u.file !== selectedFile) return false;
      if (filter === "missing" && u.state !== "untranslated") return false;
      if (filter === "outdated" && !u.outdated) return false;
      if (filter === "review" && u.state !== "translated") return false;
      if (filter === "disabled" && u.state !== "disabled") return false;
      if (filter === "warned" && !hasActionableWarning(u)) return false;
      if (q) {
        const hay = `${u.key}\n${u.source ?? ""}\n${u.target ?? ""}`.toLocaleLowerCase("tr");
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [allUnits, selectedFile, filter, deferredQuery]);

  const selectedUnit = useMemo<Unit | null>(() => {
    if (!selectedKey) return null;
    return allUnits.find((u) => `${u.file}:${u.key}` === selectedKey) ?? null;
  }, [allUnits, selectedKey]);

  const selectedId = selectedUnit ? `${selectedUnit.file}:${selectedUnit.key}` : null;
  const draft = selectedUnit ? (drafts[selectedId as string] ?? selectedUnit.target ?? "") : "";
  const selectedDirty = selectedUnit ? draft !== (selectedUnit.target ?? "") : false;
  const selectedFileScan = selectedUnit && scan ? scan.files[selectedUnit.file] : null;
  const readOnly = selectedFileScan ? !selectedFileScan.utf8Valid : false;
  const nameManaged = selectedUnit !== null && (selectedUnit.origin === "name_line" || selectedUnit.origin === "both");

  // ---- Per-unit context, TM, history --------------------------------------
  const context = useMemo(() => {
    if (!selectedUnit || !scan) return null;
    return buildContext(selectedUnit, scan, glossary);
  }, [selectedUnit, scan, glossary]);

  const unitFindings = useMemo(() => {
    if (!selectedUnit || !scan) return [];
    return scan.findings.filter((f) => f.file === selectedUnit.file && (f.key === selectedUnit.key || f.key === null));
  }, [selectedUnit, scan]);

  const tmSuggestions = useMemo(() => {
    if (!selectedUnit) return [];
    const q = selectedUnit.source ?? draft;
    if (!q.trim()) return [];
    return tmSearchLocal(tmEntries, q, targetLang, 0.45, 3);
  }, [selectedUnit, draft, tmEntries, targetLang]);

  const glossaryMatches = useMemo(() => {
    if (!selectedUnit?.source) return [];
    return termsMatching(selectedUnit.source, glossary, targetLang);
  }, [selectedUnit, glossary, targetLang]);

  const livePlaceholders = useMemo(() => {
    if (!selectedUnit) return null;
    const src = selectedUnit.source ?? "";
    if (!src || !draft) return null;
    const a = placeholders(src);
    const b = placeholders(draft);
    const match = a.ok && b.ok && JSON.stringify(a.tokens) === JSON.stringify(b.tokens);
    return { a, b, match };
  }, [selectedUnit, draft]);

  const selFile = selectedUnit?.file ?? "";
  const selKey = selectedUnit?.key ?? "";
  useEffect(() => {
    if (!selectedUnit) {
      setHistory([]);
      setNoteDraft("");
      return;
    }
    let cancelled = false;
    readHistory(root, 12).then((list) => {
      if (cancelled) return;
      const suffix = `${selFile}:${selKey}`;
      setHistory(list.filter((h) => h.unit.endsWith(suffix)).slice(0, 5));
    }).catch(() => {
      if (!cancelled) setHistory([]);
    });
    setNoteDraft(selectedUnit.note ?? "");
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [root, selFile, selKey, reloadNonce, actionMsg, targetLang]);

  // ---- Action wrapper -------------------------------------------------------
  const withBusy = useCallback(async (label: string, fn: () => Promise<void>) => {
    if (busyAction) return;
    setBusyAction(label);
    setActionError(null);
    setActionMsg(null);
    try {
      await fn();
    } catch (e) {
      setActionError(String(e));
    } finally {
      setBusyAction(null);
    }
  }, [busyAction]);

  const clearDraft = (id: string) => {
    setDrafts((d) => {
      if (!(id in d)) return d;
      const next = { ...d };
      delete next[id];
      return next;
    });
  };

  const saveSelected = useCallback(async (thenNextMissing: boolean) => {
    if (!selectedUnit || !scan || !selectedId) return;
    if (selectedUnit.state === "disabled") throw new Error("Devre dışı satır düzenlenemez; önce etkinleştirin.");
    if (readOnly) throw new Error("Dosya geçerli UTF-8 değil — salt okunur.");
    const unit = selectedUnit;
    if (nameManaged) {
      const info = NAME_TABLE[unit.file];
      if (!info) throw new Error("Bu dosya .uw kayıt adıyla yönetilmiyor.");
      const recordId = unit.key.startsWith(info.prefix) ? unit.key.slice(info.prefix.length) : unit.key;
      const savedPath = await api.saveRecordText(root, info.table, recordId, `name_${targetLang}`, draft);
      clearDraft(selectedId);
      setActionMsg(`Kayıt adı kaydedildi: ${unit.key} (${savedPath})`);
      store.pushConsole(`Çeviri: kayıt adı kaydedildi ${unit.key} (${savedPath})`);
      reload();
      return;
    }
    const fscan = scan.files[unit.file];
    if (!fscan) throw new Error("Dosya taraması bulunamadı.");
    const expectedOld = unit.target === null ? null : unit.target;
    const res = await saveUnit(root, targetLang, unit.file, unit.key, draft, fscan.rawText, expectedOld, unit.source);
    clearDraft(selectedId);
    setActionMsg(
      `Kaydedildi: ${res.outcome === "added" ? "yeni satır eklendi" : "satır güncellendi"} · ${unit.file}:${unit.key}${res.backup ? " · yedek alındı" : ""}`,
    );
    store.pushConsole(`Çeviri kaydedildi: ${unit.file}:${unit.key}`);
    if (thenNextMissing) {
      const idx = allUnits.findIndex((u) => u.file === unit.file && u.key === unit.key);
      for (let i = 1; i <= allUnits.length; i++) {
        const cand = allUnits[(idx + i) % allUnits.length];
        if (cand.state === "untranslated") {
          setSelectedKey(`${cand.file}:${cand.key}`);
          setSelectedFile((prev) => (prev === "all" ? prev : cand.file));
          break;
        }
      }
    }
    reload();
  }, [selectedUnit, scan, selectedId, readOnly, nameManaged, draft, root, targetLang, allUnits, reload, store]);

  const approveSelected = (stateName: "reviewed" | "translated") => withBusy("state", async () => {
    if (!selectedUnit) return;
    const n = await setUnitsState(root, targetLang, [{ file: selectedUnit.file, key: selectedUnit.key }], stateName, scan);
    setActionMsg(`${n} birim ${stateName === "reviewed" ? "onaylandı" : "çevrildi olarak işaretlendi"}.`);
    reload();
  });

  const toggleSelectedDisabled = (disable: boolean) => withBusy("toggle", async () => {
    if (!selectedUnit) return;
    const res = await toggleUnitDisabled(root, targetLang, selectedUnit.file, selectedUnit.key, disable);
    if (!res.changed) throw new Error("Satır bulunamadı ya da zaten istenen durumda.");
    setActionMsg(disable ? "Satır devre dışı bırakıldı (başına ; eklendi)." : "Satır etkinleştirildi.");
    clearDraft(selectedId as string);
    reload();
  });

  const applyGlossaryToDraft = () => {
    if (!selectedUnit) return;
    const base = draft.trim() ? draft : (selectedUnit.source ?? "");
    setDrafts((d) => ({ ...d, [selectedId as string]: applyGlossaryText(base, glossary, targetLang) }));
  };

  const saveNote = () => withBusy("note", async () => {
    if (!selectedUnit) return;
    await saveUnitNote(root, targetLang, selectedUnit.file, selectedUnit.key, noteDraft);
    setActionMsg("Not kaydedildi.");
    reload();
  });

  const runBaseline = () => withBusy("baseline", async () => {
    if (!scan) return;
    const yes = await dialogs.confirm(
      `Kaynağı temel al: ${targetLang} dilindeki tüm dosyalar için güncel kaynak özetleri kaydedilsin mi?\n\nCSV metinlerine dokunulmaz; ardından kaynak değişimi "eskimiş" olarak görünür.`,
      "Kaynağı temel al",
    );
    if (!yes) return;
    const n = await applyBaseline(root, targetLang, scan, null);
    setActionMsg(`${n} birim için kaynak özeti (baseline) kaydedildi.`);
    reload();
  });

  const changeSourceLang = (lang: string) => withBusy("source", async () => {
    const st = await loadState(root);
    st.sourceLanguage = lang;
    await saveState(root, st);
    setTargetLang((prev) => (prev === lang ? (langs.find((l) => l !== lang) ?? prev) : prev));
    reload();
  });

  const runBuild = () => withBusy("build", async () => {
    store.pushConsole(`▶ Çeviri: uw build-project ${root}`);
    const code = await api.runJob(["build-project", root], root);
    setActionMsg(code === 0 ? "Derleme tamamlandı (çıkış 0)." : `Derleme çıkış kodu ${code}; Konsol'a bakın.`);
  });

  const openFindings = () => {
    setShowFindings(true);
    setFindingsLimit(120);
  };

  // ---- Render helpers -------------------------------------------------------
  const counts = scan?.counts;
  const totalFindings = scan?.findings.length ?? 0;
  const warningsCount = counts?.warnings ?? 0;
  const visibleUnits = filteredUnits.slice(0, visibleCount);

  if (loading && !scan && !error) {
    return (
      <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", gap: 8, color: "var(--muted)", background: "var(--bg)", fontSize: "var(--fs-md)" }}>
        <Loader2 size={16} className="uw-tr-spin" />
        Çeviri atölyesi taranıyor…
      </div>
    );
  }

  if (error) {
    return (
      <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", padding: 24, background: "var(--bg)", color: "var(--text)" }}>
        <div style={{ maxWidth: 520, background: "var(--surface)", border: "1px solid var(--border-strong)", borderRadius: 2, padding: 18 }}>
          <div style={{ color: "var(--error)", fontWeight: 600, marginBottom: 8 }}>Çeviri atölyesi yüklenemedi</div>
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", lineHeight: 1.5, overflowWrap: "anywhere" }}>{error}</div>
          <div style={{ display: "flex", gap: 8, marginTop: 12 }}>
            <button type="button" className="uw-btn uw-btn-sm" onClick={reload}>Yeniden dene</button>
            <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" onClick={props.onOpenRecords}>Kayıt Metinleri</button>
          </div>
        </div>
      </div>
    );
  }

  if (langs.length === 0 || !targetLang) {
    return (
      <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", padding: 24, background: "var(--bg)", color: "var(--text)" }}>
        <div style={{ maxWidth: 520, background: "var(--surface)", border: "1px solid var(--border-strong)", borderRadius: 2, padding: 20, textAlign: "left" }}>
          <Languages size={30} style={{ color: "var(--faint)", marginBottom: 10 }} />
          <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>Bu projede henüz dil klasörü yok</div>
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", lineHeight: 1.55, marginBottom: 12 }}>
            <span className="mono">languages/&lt;dil&gt;/*.csv</span> klasörü oluşturarak çeviriye başlayın. Dil eklemeden de
            Kayıt Metinleri sekmesindeki eski görünümü kullanabilirsiniz.
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={() => setModal("addLang")}>
              <Plus size={13} /> Dil ekle…
            </button>
            <button type="button" className="uw-btn uw-btn-sm" onClick={props.onOpenRecords}>Kayıt Metinleri</button>
          </div>
          {modal === "addLang" && (
            <AddLanguageDialog
              root={root}
              langs={langs}
              sourceLang={sourceLang}
              onClose={() => setModal(null)}
              onAdded={(code) => {
                setModal(null);
                setTargetLang(code);
                reload();
              }}
            />
          )}
        </div>
      </div>
    );
  }

  if (!scan || fileNames.length === 0) {
    return (
      <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", padding: 24, background: "var(--bg)", color: "var(--text)" }}>
        <div style={{ maxWidth: 520, background: "var(--surface)", border: "1px solid var(--border-strong)", borderRadius: 2, padding: 18 }}>
          <div style={{ fontSize: "var(--fs-md)", fontWeight: 600, marginBottom: 8 }}>languages/{targetLang} içinde CSV dosyası yok</div>
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", marginBottom: 12 }}>
            Boş bir dil klasörü ekleyebilir ya da başka bir dili kopyalayıp metinlerini boşaltabilirsiniz.
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={() => setModal("addLang")}><Plus size={13} /> Dil ekle…</button>
            <button type="button" className="uw-btn uw-btn-sm" onClick={reload}><RefreshCw size={13} /> Yenile</button>
          </div>
          {modal === "addLang" && (
            <AddLanguageDialog
              root={root}
              langs={langs}
              sourceLang={sourceLang}
              onClose={() => setModal(null)}
              onAdded={(code) => {
                setModal(null);
                setTargetLang(code);
                reload();
              }}
            />
          )}
        </div>
      </div>
    );
  }

  const sourceChoices = Array.from(new Set([sourceLang, ...langs])).sort();
  const modalFiles = fileNames;

  const filterButton = (value: Filter, label: string, count?: number) => (
    <button
      key={value}
      type="button"
      className={`uw-pill ${filter === value ? "active" : ""}`}
      style={{ height: 22, fontSize: "var(--fs-sm)" }}
      onClick={() => setFilter(value)}
    >
      {label}{count !== undefined ? ` ${count.toLocaleString("tr-TR")}` : ""}
    </button>
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)", color: "var(--text)", overflow: "hidden" }}>
      <style>{`
        @keyframes uw-tr-spin{to{transform:rotate(360deg)}}
        .uw-tr-spin{animation:uw-tr-spin 1s linear infinite}
        .uw-tr-row:not(.uw-tr-selected):hover{background:var(--surface-hover)}
        .uw-tr-tablebtn:not(.uw-tr-tablesel):hover{background:var(--surface-hover)}
      `}</style>

      {/* Toolbar: languages + summary */}
      <div style={{ flexShrink: 0, borderBottom: "1px solid var(--border)", background: "var(--chrome)", padding: "6px 10px", display: "flex", flexDirection: "column", gap: 6 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
          <Languages size={15} style={{ color: "var(--muted)" }} />
          <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-md)" }}>
            Kaynak
            <select
              value={sourceLang}
              onChange={(e) => void changeSourceLang(e.target.value)}
              style={{ height: 23, fontSize: "var(--fs-sm)", background: "var(--input-bg)", color: "var(--text)", border: "1px solid var(--input-border)", borderRadius: 2 }}
            >
              {sourceChoices.map((l) => <option key={l} value={l}>{l}</option>)}
            </select>
          </label>
          <span style={{ color: "var(--faint)" }}>→</span>
          <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-md)" }}>
            Hedef
            <select
              value={targetLang}
              onChange={(e) => setTargetLang(e.target.value)}
              style={{ height: 23, fontSize: "var(--fs-sm)", background: "var(--input-bg)", color: "var(--text)", border: "1px solid var(--input-border)", borderRadius: 2 }}
            >
              {langs.map((l) => <option key={l} value={l}>{l}</option>)}
            </select>
          </label>
          <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => setModal("addLang")} title="Yeni dil klasörü ekle">
            <Plus size={12} /> Dil ekle
          </button>
          <span style={{ width: 1, height: 18, background: "var(--border)" }} />
          {counts && (
            <span style={{ fontSize: "var(--fs-md)", color: "var(--muted)", display: "inline-flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
              <strong style={{ color: "var(--success)", fontSize: "var(--fs-md)" }}>%{counts.percent.toLocaleString("tr-TR")} çevrildi</strong>
              <span>{counts.total.toLocaleString("tr-TR")} anahtar</span>
              <span style={{ color: counts.missing > 0 ? "var(--error)" : "var(--muted)" }}>{counts.missing.toLocaleString("tr-TR")} eksik</span>
              <span style={{ color: counts.outdated > 0 ? "var(--warning)" : "var(--muted)" }}>{counts.outdated.toLocaleString("tr-TR")} eskimiş</span>
              <button type="button" onClick={openFindings} style={{ border: "none", background: "transparent", color: warningsCount > 0 ? "var(--warning)" : "var(--muted)", fontSize: "var(--fs-md)", cursor: "pointer", padding: 0 }}>
                {warningsCount.toLocaleString("tr-TR")} uyarılı birim · {totalFindings.toLocaleString("tr-TR")} denetim sonucu
              </button>
            </span>
          )}
          <span style={{ flex: 1 }} />
          {loading && <Loader2 size={13} className="uw-tr-spin" style={{ color: "var(--muted)" }} />}
          <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={reload} title="Dış değişiklikleri yeniden tara">
            <RefreshCw size={12} /> Yenile
          </button>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
          {filterButton("all", "Tümü")}
          {filterButton("missing", "Eksik", counts?.missing)}
          {filterButton("outdated", "Eskimiş", counts?.outdated)}
          {filterButton("review", "İnceleme bekliyor")}
          {filterButton("disabled", "Devre dışı", counts?.disabled)}
          {filterButton("warned", "Uyarılı", warningsCount)}
          <div style={{ position: "relative", marginLeft: 4 }}>
            <Search size={13} style={{ position: "absolute", left: 7, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }} />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Anahtar, kaynak veya hedef ara…"
              aria-label="Çeviri ara"
              spellCheck={false}
              style={{
                width: 210, height: 24, padding: "0 8px 0 24px", borderRadius: 2, border: "1px solid var(--input-border)",
                background: "var(--input-bg)", color: "var(--text)", fontSize: "var(--fs-md)", outline: "none",
              }}
            />
          </div>
          <span style={{ flex: 1 }} />
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => setModal("import")} title="Toplu içe aktar (ön izlemeli)">
            <Upload size={12} /> İçe Al…
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => setModal("export")} title="Toplu dışa aktar">
            <Download size={12} /> Dışa Aktar…
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => void runBaseline()} title="Kaynak özetlerini dondur (CSV değişmez)">
            <ShieldCheck size={12} /> Kaynağı temel al
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => setModal("batch")} title="Toplu işlemler">
            Toplu ▾
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => setModal("glossary")} title="Terim sözlüğü">
            <BookOpen size={12} /> Sözlük
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => void withBusy("check", async () => { openFindings(); reload(); setActionMsg("Denetimler yenilendi."); })} title="Denetimleri yenile">
            <ListChecks size={12} /> Denetle
          </button>
          <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => void runBuild()} title="uw build-project çalıştır">
            Derle
          </button>
        </div>

        {scan.baselineAt && (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
            Son baseline: {scan.baselineAt}. Kaynakla doğrulanamayan birimler “eskimiş” değil, “kaynakla doğrulanamadı” sayılır.
          </div>
        )}
        {(actionError || actionMsg) && (
          <div role="status" style={{ fontSize: "var(--fs-md)", color: actionError ? "var(--error)" : "var(--success)", display: "flex", gap: 8, alignItems: "center" }}>
            <span style={{ flex: 1, overflowWrap: "anywhere" }}>{actionError ?? actionMsg}</span>
            <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => { setActionError(null); setActionMsg(null); }}>✕</button>
          </div>
        )}
      </div>

      {/* Three columns: files / units / context+editor */}
      <div style={{ flex: 1, minHeight: 0, display: "flex", overflow: "hidden" }}>
        {/* Left: files */}
        <div style={{ width: 210, flexShrink: 0, display: "flex", flexDirection: "column", minHeight: 0, borderRight: "1px solid var(--border)" }}>
          <div style={{ padding: "8px 10px 6px", fontSize: "var(--fs-sm)", fontWeight: 600, letterSpacing: "0.06em", textTransform: "uppercase", color: "var(--muted)" }}>
            Dosyalar
          </div>
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
            <button
              type="button"
              onClick={() => setSelectedFile("all")}
              className={`uw-tr-tablebtn${selectedFile === "all" ? " uw-tr-tablesel" : ""}`}
              style={{
                display: "flex", alignItems: "center", gap: 6, width: "100%", height: 27, padding: "0 10px", border: "none",
                borderLeft: selectedFile === "all" ? "2px solid var(--accent)" : "2px solid transparent",
                background: selectedFile === "all" ? "var(--list-selected)" : "transparent",
                color: selectedFile === "all" ? "var(--text-strong)" : "var(--text)", fontSize: "var(--fs-md)", textAlign: "left", cursor: "pointer",
              }}
            >
              <span style={{ flex: 1, fontWeight: selectedFile === "all" ? 600 : 400 }}>Tümü</span>
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", fontVariantNumeric: "tabular-nums" }}>{counts?.total.toLocaleString("tr-TR")}</span>
            </button>
            {fileNames.map((file) => {
              const fs = scan.files[file];
              const isSel = selectedFile === file;
              const moduleFile = MODULE_ORDER.includes(file.replace(/\.csv$/i, ""));
              return (
                <div key={file} style={{ borderTop: "1px solid transparent" }}>
                  <button
                    type="button"
                    onClick={() => { setSelectedFile(file); setSelectedKey(null); }}
                    className={`uw-tr-tablebtn${isSel ? " uw-tr-tablesel" : ""}`}
                    title={`${file} · ${fs.counts.total} anahtar · %${fs.counts.percent}${fs.utf8Valid ? "" : " · UTF-8 değil (salt okunur)"}`}
                    style={{
                      display: "flex", flexDirection: "column", gap: 3, width: "100%", padding: "5px 10px 5px 9px", border: "none",
                      borderLeft: isSel ? "2px solid var(--accent)" : "2px solid transparent",
                      background: isSel ? "var(--list-selected)" : "transparent",
                      color: isSel ? "var(--text-strong)" : (moduleFile ? "var(--text)" : "var(--muted)"),
                      fontSize: "var(--fs-md)", textAlign: "left", cursor: "pointer",
                    }}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: 5, width: "100%" }}>
                      {!fs.utf8Valid && <Lock size={11} style={{ color: "var(--warning)", flexShrink: 0 }} />}
                      <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: isSel ? 600 : 400 }}>
                        {file.replace(/\.csv$/i, "")}
                      </span>
                      <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", fontVariantNumeric: "tabular-nums" }}>{fs.counts.total.toLocaleString("tr-TR")}</span>
                    </span>
                    <span style={{ display: "flex", alignItems: "center", gap: 5, width: "100%" }}>
                      <span style={{ flex: 1, height: 3, background: "var(--border)", borderRadius: 2, overflow: "hidden" }}>
                        <span style={{ display: "block", height: "100%", width: `${Math.min(100, fs.counts.percent)}%`, background: fs.utf8Valid ? "var(--accent)" : "var(--warning)" }} />
                      </span>
                      <span style={{ fontSize: "var(--fs-xs)", color: fs.counts.missing > 0 ? "var(--error)" : "var(--faint)" }}>{fs.counts.missing > 0 ? `${fs.counts.missing} eksik` : `%${Math.round(fs.counts.percent)}`}</span>
                      {fs.counts.outdated > 0 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>{fs.counts.outdated} eski</span>}
                    </span>
                  </button>
                </div>
              );
            })}
          </div>
          <div style={{ flexShrink: 0, padding: "6px 10px", borderTop: "1px solid var(--border)", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            <span className="mono">languages/{targetLang}/</span>
          </div>
        </div>

        {/* Middle: units */}
        <div style={{ flex: "0 0 340px", minWidth: 260, display: "flex", flexDirection: "column", minHeight: 0, borderRight: "1px solid var(--border)" }}>
          <div style={{ flexShrink: 0, padding: "8px 10px 6px", display: "flex", alignItems: "center", gap: 6 }}>
            <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, letterSpacing: "0.06em", textTransform: "uppercase", color: "var(--muted)", flex: 1 }}>
              {selectedFile === "all" ? "Tüm dosyalar" : selectedFile}
            </span>
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              {filteredUnits.length.toLocaleString("tr-TR")} birim
            </span>
          </div>
          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", borderTop: "1px solid var(--border)" }}>
            {filteredUnits.length === 0 ? (
              <div style={{ padding: 16, fontSize: "var(--fs-md)", color: "var(--muted)", lineHeight: 1.55 }}>
                Bu süzgeçte birim yok.{" "}
                <button type="button" onClick={() => { setFilter("all"); setQuery(""); }} style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: 0, fontSize: "var(--fs-md)" }}>
                  Tümünü göster
                </button>
              </div>
            ) : (
              <>
                {visibleUnits.map((u) => {
                  const id = `${u.file}:${u.key}`;
                  const isSel = selectedKey === id;
                  const hasDraft = Object.prototype.hasOwnProperty.call(drafts, id);
                  return (
                    <button
                      key={id}
                      type="button"
                      onClick={() => { setSelectedKey(id); setActionError(null); setActionMsg(null); }}
                      className={`uw-tr-row${isSel ? " uw-tr-selected" : ""}`}
                      style={{
                        display: "block", width: "100%", textAlign: "left", padding: "6px 10px", border: "none",
                        borderBottom: "1px solid var(--border)", background: isSel ? "var(--list-selected)" : "transparent",
                        color: "var(--text)", cursor: "pointer",
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                        <span style={{ width: 7, height: 7, borderRadius: "50%", background: stateColor(u), flexShrink: 0 }} title={stateLabel(u)} />
                        <span className="mono" title={u.key} style={{ flex: 1, minWidth: 0, fontSize: "var(--fs-sm)", color: isSel ? "var(--text-strong)" : "var(--muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                          {u.key}
                        </span>
                        {hasDraft && <span title="Kaydedilmemiş taslak" style={{ color: "var(--warning)", fontSize: "var(--fs-md)" }}>•</span>}
                        {u.origin !== "csv" && u.origin !== "none" && (
                          <span title=".uw name_<kod> satırı yönetiyor" style={{ fontSize: "var(--fs-xs)", color: "var(--accent)", border: "1px solid var(--accent-border)", borderRadius: 2, padding: "0 3px" }}>.uw</span>
                        )}
                      </div>
                      <div style={{ marginTop: 2, fontSize: "var(--fs-sm)", color: "var(--text)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                        {shortPreview(u.source, 90) || "—"}
                      </div>
                      <div style={{ fontSize: "var(--fs-sm)", color: u.target ? "var(--muted)" : "var(--faint)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", fontStyle: u.target ? "normal" : "italic" }}>
                        {shortPreview(u.target, 90) || "(boş)"}
                      </div>
                      {hasActionableWarning(u) && (
                        <div style={{ marginTop: 2, display: "flex", gap: 4, flexWrap: "wrap" }}>
                          {u.warnings.filter((w) => w !== "TR003" && w !== "TR013" && w !== "TR014").map((w) => (
                            <span key={w} className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>{w}</span>
                          ))}
                        </div>
                      )}
                    </button>
                  );
                })}
                {filteredUnits.length > visibleCount && (
                  <div style={{ padding: 8, textAlign: "center" }}>
                    <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => setVisibleCount((n) => n + 300)}>
                      Daha fazla göster ({(filteredUnits.length - visibleCount).toLocaleString("tr-TR")} kaldı)
                    </button>
                  </div>
                )}
              </>
            )}
          </div>
        </div>

        {/* Right: context + editor */}
        <div style={{ flex: "1 1 480px", minWidth: 360, display: "flex", flexDirection: "column", minHeight: 0, overflow: "hidden" }}>
          {!selectedUnit ? (
            <div style={{ flex: 1, display: "grid", placeItems: "center", padding: 24, color: "var(--faint)", fontSize: "var(--fs-md)", textAlign: "center" }}>
              Ortadan bir satır seçin; kaynak, bağlam ve hedef düzenleyici burada açılır.
            </div>
          ) : (
            <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "10px 14px 18px" }}>
              {/* Unit header */}
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", marginBottom: 8 }}>
                <span style={{ width: 8, height: 8, borderRadius: "50%", background: stateColor(selectedUnit) }} />
                <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: stateColor(selectedUnit) }}>{stateLabel(selectedUnit)}</span>
                <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{selectedUnit.file}</span>
                <span style={{ color: "var(--faint)" }}>·</span>
                <span className="mono" title={selectedUnit.key} style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)", overflowWrap: "anywhere", flex: 1, minWidth: 120 }}>
                  {selectedUnit.key}
                </span>
                {selectedUnit.line !== null && <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>satır {selectedUnit.line}</span>}
              </div>

              {readOnly && (
                <div style={{ marginBottom: 8, padding: "6px 8px", border: "1px solid var(--warning)", borderRadius: 2, color: "var(--warning)", fontSize: "var(--fs-md)" }}>
                  <Lock size={12} style={{ verticalAlign: "-2px", marginRight: 4 }} />
                  UTF-8 değil — salt okunur; dosya dönüştürülmeden düzenlenemez.
                </div>
              )}

              {/* Context card */}
              {context && (
                <div style={{ marginBottom: 10, padding: "8px 10px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.55 }}>
                  {context.dialog ? (
                    <div>
                      <span style={{ color: "var(--muted)" }}>KONUŞAN / DURUM: </span>
                      <span className="mono">giriş {context.dialog.entry} → çıkış {context.dialog.exit}{context.dialog.suffix ? `.${context.dialog.suffix}` : ""}</span>
                    </div>
                  ) : (
                    <div><span style={{ color: "var(--muted)" }}>KAYIT / DOSYA: </span><span className="mono">{selectedUnit.file}{selectedUnit.key}</span></div>
                  )}
                  {context.previous && (
                    <div style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      Önceki: <span className="mono">{context.previous.key}</span> — {shortPreview(context.previous.source ?? context.previous.target, 70) || "—"}
                    </div>
                  )}
                  {context.next && (
                    <div style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      Sonraki: <span className="mono">{context.next.key}</span> — {shortPreview(context.next.source ?? context.next.target, 70) || "—"}
                    </div>
                  )}
                  {context.siblings.length > 0 && (
                    <div>
                      Kardeş anahtarlar:{" "}
                      {context.siblings.map((s) => (
                        <button key={s} type="button" onClick={() => setSelectedKey(`${selectedUnit.file}:${s}`)} style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: "0 4px", fontSize: "var(--fs-sm)" }} className="mono">
                          {s}
                        </button>
                      ))}
                    </div>
                  )}
                  {selectedUnit.sourceFile && (
                    <div>
                      Kaynak:{" "}
                      <span className="mono">
                        {selectedUnit.sourceFile.startsWith("records:")
                          ? `.uw kaydı (${selectedUnit.sourceFile.slice("records:".length)})`
                          : `${selectedUnit.sourceFile}${selectedUnit.sourceLine ? `:${selectedUnit.sourceLine}` : ""}`}
                      </span>
                    </div>
                  )}
                </div>
              )}

              {/* Source */}
              <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)", marginBottom: 4, textTransform: "uppercase", letterSpacing: "0.04em" }}>
                Kaynak ({sourceLang.toLocaleUpperCase("tr")})
              </div>
              <div style={{ fontSize: "var(--fs-md)", lineHeight: 1.55, color: "var(--text-strong)", background: "var(--input-bg)", border: "1px solid var(--input-border)", borderRadius: 2, padding: "8px 10px", whiteSpace: "pre-wrap", overflowWrap: "anywhere", marginBottom: 10, userSelect: "text", minHeight: 34 }}>
                {selectedUnit.source ?? "(kaynak bulunamadı — yalnız anahtar modu)"}
              </div>

              {/* Target editor */}
              <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 4 }}>
                <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)", textTransform: "uppercase", letterSpacing: "0.04em", flex: 1 }}>
                  Hedef ({targetLang.toLocaleUpperCase("tr")})
                </span>
                <label style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", display: "inline-flex", gap: 4, alignItems: "center" }}>
                  <input type="checkbox" checked={showEscapes} onChange={(e) => setShowEscapes(e.target.checked)} />
                  Kaçışları görünür yap
                </label>
              </div>
              {nameManaged ? (
                <div style={{ marginBottom: 8, padding: "6px 8px", border: "1px solid var(--accent-border)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Bu ad <span className="mono">.uw</span> kaydındaki <span className="mono">name_{targetLang}</span> satırından gelir; build’de CSV satırını ezer.{" "}
                  {selectedUnit.origin === "both" && <span style={{ color: "var(--warning)" }}>CSV’de farklı metin var (TR015).</span>}
                </div>
              ) : (
                selectedUnit.state === "disabled" && (
                  <div style={{ marginBottom: 8, padding: "6px 8px", border: "1px solid var(--border)", borderRadius: 2, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                    Satır <span className="mono">;</span> ile devre dışı. Düzenlemek için önce <strong>Etkinleştir</strong>.
                  </div>
                )
              )}
              {showEscapes && draft ? (
                <pre className="mono" style={{ margin: "0 0 6px", padding: "6px 8px", background: "var(--input-bg)", border: "1px solid var(--border)", borderRadius: 2, fontSize: "var(--fs-sm)", whiteSpace: "pre-wrap", color: "var(--muted)" }}>
                  {draft.replace(/\r/g, "\\r").replace(/\n/g, "\\n").replace(/\t/g, "\\t").replace(/"/g, '\\"')}
                </pre>
              ) : null}
              <textarea
                value={draft}
                onChange={(e) => setDrafts((d) => ({ ...d, [selectedId as string]: e.target.value }))}
                onKeyDown={(e) => {
                  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
                    e.preventDefault();
                    if (selectedDirty && !readOnly && selectedUnit.state !== "disabled") void withBusy("save", async () => { await saveSelected(false); });
                  } else if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                    e.preventDefault();
                    if (!readOnly && selectedUnit.state !== "disabled") void withBusy("save-next", async () => { await saveSelected(true); });
                  }
                }}
                rows={draft.length > 180 ? 7 : draft.length > 70 ? 4 : 2}
                readOnly={readOnly || selectedUnit.state === "disabled"}
                placeholder={selectedUnit.state === "disabled" ? "Devre dışı satır" : "Çeviriyi buraya yazın…"}
                aria-label={`${selectedUnit.key} hedef metni`}
                spellCheck={false}
                className="uw-input"
                style={{ width: "100%", height: "auto", padding: "8px 10px", lineHeight: 1.5, resize: "vertical", fontSize: "var(--fs-md)", opacity: readOnly || selectedUnit.state === "disabled" ? 0.7 : 1 }}
              />
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", marginTop: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                <span>{draft.length.toLocaleString("tr-TR")} karakter</span>
                {selectedDirty && <span style={{ color: "var(--warning)" }}>• kaydedilmemiş taslak</span>}
                {nameManaged && <span style={{ color: "var(--accent)" }}>.uw kayıt adı — kaydet .uw dosyasını yazar</span>}
              </div>

              {/* Live placeholder + glossary check */}
              <div style={{ marginTop: 8, display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)" }}>
                {livePlaceholders && (
                  <div style={{ color: livePlaceholders.match ? "var(--success)" : "var(--error)" }}>
                    Yer tutucular: {livePlaceholders.match ? "eşleşiyor ✓" : "farklı ⚠"}
                    <span className="mono" style={{ color: "var(--faint)", marginLeft: 6 }}>
                      kaynak [{livePlaceholders.a.tokens.join(", ")}] · hedef [{livePlaceholders.b.tokens.join(", ")}]
                    </span>
                  </div>
                )}
                {glossaryMatches.length > 0 && (
                  <div style={{ color: "var(--muted)" }}>
                    Sözlük: {glossaryMatches.map((t) => `${t.source} → ${t.do_not_translate ? "(çevrilmez)" : t.translation || "?"}`).join(" · ")}
                  </div>
                )}
                {unitFindings.length > 0 && (
                  <div style={{ display: "flex", flexDirection: "column", gap: 2, marginTop: 2 }}>
                    {unitFindings.map((f, i) => (
                      <div key={`${f.code}-${i}`} style={{ color: f.severity === "error" ? "var(--error)" : f.severity === "warning" ? "var(--warning)" : "var(--muted)" }}>
                        <span className="mono">{f.code}</span> {f.message}{f.help ? ` — ${f.help}` : ""}
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Action buttons */}
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 10, alignItems: "center" }}>
                <button
                  type="button"
                  className={selectedDirty ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
                  style={btnSm}
                  disabled={!!busyAction || readOnly || selectedUnit.state === "disabled" || (!selectedDirty && selectedUnit.target !== null)}
                  onClick={() => void withBusy("save", async () => { await saveSelected(false); })}
                  title="Kaydet (Ctrl+S)"
                >
                  {busyAction === "save" ? "Kaydediliyor…" : nameManaged ? "Kayıt adını kaydet" : selectedUnit.target === null ? "Satırı ekle" : "Kaydet"}
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={btnSm}
                  disabled={!!busyAction || readOnly || selectedUnit.state === "disabled"}
                  onClick={() => void withBusy("save-next", async () => { await saveSelected(true); })}
                  title="Kaydet ve sonraki eksik satıra geç (Ctrl+Enter)"
                >
                  Kaydet + sonraki eksik
                </button>
                <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction || selectedUnit.state === "disabled" || selectedUnit.state === "untranslated"} onClick={() => void approveSelected("reviewed")} title="Onayla (reviewed)">
                  <Check size={12} /> Onayla
                </button>
                {selectedUnit.state === "reviewed" && (
                  <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => void approveSelected("translated")}>
                    İncelemeyi kaldır
                  </button>
                )}
                {selectedUnit.state === "disabled" ? (
                  <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction || readOnly} onClick={() => void toggleSelectedDisabled(false)}>
                    Etkinleştir
                  </button>
                ) : (
                  <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction || readOnly || selectedUnit.state === "untranslated"} onClick={() => void toggleSelectedDisabled(true)} title="Satırın başına ; ekle (kayıt silinmez)">
                    Devre dışı bırak
                  </button>
                )}
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 6 }}>
                <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} disabled={readOnly || selectedUnit.state === "disabled"} onClick={() => setDrafts((d) => ({ ...d, [selectedId as string]: selectedUnit.source ?? "" }))} title="Kaynak metni taslağa kopyala (TR004 uyarısıyla)">
                  <Copy size={12} /> Kaynağı kopyala
                </button>
                <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} disabled={readOnly || selectedUnit.state === "disabled" || glossaryMatches.length === 0} onClick={applyGlossaryToDraft} title="Sözlükteki terimleri taslağa uygula">
                  <Wand2 size={12} /> Sözlükten uygula
                </button>
              </div>

              {/* TM suggestions */}
              {tmSuggestions.length > 0 && (
                <div style={{ marginTop: 12 }}>
                  <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)", textTransform: "uppercase", letterSpacing: "0.04em", marginBottom: 4 }}>
                    Çeviri belleği (TM)
                  </div>
                  {tmSuggestions.map((s, i) => (
                    <div key={`${s.origin}-${i}`} style={{ padding: "6px 8px", border: "1px solid var(--border)", borderRadius: 2, marginBottom: 4, background: "var(--surface)", fontSize: "var(--fs-md)" }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        <span style={{ color: "var(--accent)", fontWeight: 600 }}>%{Math.round(s.score * 100)}</span>
                        <span style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>{s.context}</span>
                        <span style={{ flex: 1 }} />
                        <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => setDrafts((d) => ({ ...d, [selectedId as string]: s.target }))}>
                          Uygula
                        </button>
                      </div>
                      <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>{shortPreview(s.source, 100)}</div>
                      <div>{shortPreview(s.target, 140)}</div>
                    </div>
                  ))}
                </div>
              )}

              {/* Note + history */}
              <div style={{ marginTop: 12, borderTop: "1px solid var(--border)", paddingTop: 8 }}>
                <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)", textTransform: "uppercase", letterSpacing: "0.04em", marginBottom: 4 }}>
                  <History size={11} style={{ verticalAlign: "-1px", marginRight: 4 }} /> Not ve geçmiş
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <input
                    value={noteDraft}
                    onChange={(e) => setNoteDraft(e.target.value)}
                    placeholder="Bu birim için not…"
                    spellCheck={false}
                    style={{ flex: 1, height: 26, padding: "0 8px", borderRadius: 2, border: "1px solid var(--input-border)", background: "var(--input-bg)", color: "var(--text)", fontSize: "var(--fs-md)" }}
                  />
                  <button type="button" className="uw-btn uw-btn-sm" style={btnSm} disabled={!!busyAction} onClick={() => void saveNote()}>
                    Notu kaydet
                  </button>
                </div>
                <div style={{ marginTop: 6, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  {history.length === 0 ? (
                    <span>Bu birim için henüz geçmiş kaydı yok.</span>
                  ) : (
                    history.map((h, i) => (
                      <div key={i} style={{ display: "flex", gap: 6 }}>
                        <span className="mono" style={{ color: "var(--faint)" }}>{h.at.replace("T", " ").replace("Z", "")}</span>
                        <span style={{ color: "var(--accent)" }}>{h.op}</span>
                        <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{h.from || h.to || "(not)"}</span>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Findings panel */}
      {showFindings && (
        <div style={{ flexShrink: 0, height: 165, borderTop: "1px solid var(--border-strong)", background: "var(--surface)", display: "flex", flexDirection: "column", minHeight: 0 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "5px 10px", borderBottom: "1px solid var(--border)", background: "var(--chrome)", fontSize: "var(--fs-md)" }}>
            <AlertTriangle size={13} style={{ color: "var(--warning)" }} />
            <strong>Çeviri denetim sonuçları</strong>
            <span style={{ color: "var(--muted)" }}>{scan.findings.length.toLocaleString("tr-TR")} sonuç</span>
            <span style={{ flex: 1 }} />
            <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => setShowFindings(false)}>Gizle</button>
          </div>
          <div style={{ flex: 1, overflowY: "auto" }}>
            {scan.findings.slice(0, findingsLimit).map((f, i) => (
              <button
                key={`${f.code}-${f.file}-${f.line}-${i}`}
                type="button"
                onClick={() => {
                  setFilter("all");
                  setSelectedFile(f.file);
                  if (f.key) setSelectedKey(`${f.file}:${f.key}`);
                  setSelectedKey(f.key ? `${f.file}:${f.key}` : null);
                }}
                style={{
                  display: "flex", alignItems: "center", gap: 8, width: "100%", padding: "3px 10px", border: "none", borderBottom: "1px solid var(--border)",
                  background: "transparent", color: "var(--text)", fontSize: "var(--fs-md)", textAlign: "left", cursor: "pointer",
                }}
              >
                <span style={{ width: 70, color: f.severity === "error" ? "var(--error)" : f.severity === "warning" ? "var(--warning)" : "var(--muted)", fontSize: "var(--fs-xs)", textTransform: "uppercase" }}>{f.severity}</span>
                <span className="mono" style={{ width: 52, color: "var(--warning)" }}>{f.code}</span>
                <span className="mono" style={{ width: 150, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", color: "var(--muted)" }}>{f.file}:{f.line}</span>
                <span className="mono" style={{ width: 160, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", color: "var(--faint)" }}>{f.key ?? ""}</span>
                <span style={{ flex: 1, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{f.message}</span>
              </button>
            ))}
            {scan.findings.length > findingsLimit && (
              <div style={{ padding: 6, textAlign: "center" }}>
                <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" style={btnSm} onClick={() => setFindingsLimit((n) => n + 200)}>
                  Daha fazla göster ({scan.findings.length - findingsLimit})
                </button>
              </div>
            )}
          </div>
        </div>
      )}

      {/* Modals */}
      {modal === "addLang" && (
        <AddLanguageDialog
          root={root}
          langs={langs}
          sourceLang={sourceLang}
          onClose={() => setModal(null)}
          onAdded={(code) => {
            setModal(null);
            setTargetLang(code);
            reload();
          }}
        />
      )}
      {modal === "glossary" && (
        <GlossaryDialog
          root={root}
          lang={targetLang}
          glossary={glossary}
          scan={scan}
          onClose={() => setModal(null)}
          onSaved={(g) => {
            setGlossary(g);
            reload();
          }}
        />
      )}
      {modal === "import" && (
        <ImportDialog
          root={root}
          lang={targetLang}
          sourceLang={sourceLang}
          files={modalFiles}
          initialFile={selectedFile === "all" ? null : selectedFile}
          onClose={() => setModal(null)}
          onDone={reload}
        />
      )}
      {modal === "export" && (
        <ExportDialog
          root={root}
          lang={targetLang}
          units={allUnits}
          filteredUnits={filteredUnits}
          state={state}
          onClose={() => setModal(null)}
        />
      )}
      {modal === "batch" && (
        <BatchDialog
          root={root}
          lang={targetLang}
          sourceLang={sourceLang}
          scan={scan}
          filteredUnits={filteredUnits}
          onClose={() => setModal(null)}
          onDone={reload}
        />
      )}
    </div>
  );
}
