// Oyun Ayarları (Game Settings) Studio panel — S29b.
//
// §7 layout: search + filter chips, 10-pane category tree, virtualized setting
// rows with typed controls, right inspector with kit evidence and conflicts,
// bottom generated-file diff/source preview, and an honest status bar.
//
// Every write goes through `tweak_*` Tauri commands backed by `uw_tweak`
// (generator + safe writer: atomic rename, `.uw-studio/backups/tweak/`
// manifest, last 20 per file, TOCTOU and external override checks). Draft
// edits and applied writes share the S28 history stack; undo/redo of an
// applied write re-runs the safe writer with the previous state and the
// current disk SHA so external edits are never overwritten.

import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  DatabaseBackup,
  FileDiff,
  FolderInput,
  FolderOutput,
  Hammer,
  Loader2,
  Redo2,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  Undo2,
  X,
} from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { copyToClipboard } from "../../components/ContextMenu";
import { createValueCommand, textByteLength, type HistoryCommand } from "../../history";
import { useStudio } from "../../store";
import BackupsDialog from "./BackupsDialog";
import Inspector from "./Inspector";
import PreviewPane, { type PreviewMode } from "./PreviewPane";
import TweakRow, { type InvalidInput } from "./Row";
import {
  applyProfile,
  buildListItems,
  buildProfile,
  CATEGORIES,
  categoryCounts,
  categoryLabel,
  changedCount,
  changedOnly,
  describeError,
  errorTextFromUnknown,
  filterSettings,
  honestCountsText,
  isDraftDirty,
  isEditable,
  kitText,
  nativeLockText,
  parseProfile,
  resetAll,
  resetCategory,
  resetSetting,
  valuesFromDisk,
  type ApplyOk,
  type BackupEntry,
  type FilterChip,
  type GridValues,
  type ListItem,
  type PreviewResult,
  type RestoreOk,
  type TweakLoadOk,
} from "./model";
import { tweakApi } from "./tweakApi";
import "./tweak.css";

const ROW_HEIGHT = 38;
const HEADER_HEIGHT = 26;

// Plain filters first; kit-audit filters only with developer details on.
const CHIPS: Array<{ id: FilterChip; label: string; dev?: boolean }> = [
  { id: "all", label: "Tümü" },
  { id: "changed", label: "Değişenler" },
  { id: "G", label: "Güvenli (G)", dev: true },
  { id: "R", label: "Riskli (R)", dev: true },
  { id: "D", label: "Değiştirilemez (D)", dev: true },
  { id: "mismatch", label: "Katalog Farkı", dev: true },
  { id: "unverified", label: "Doğrulanmamış", dev: true },
];

function joinPath(root: string, rel: string): string {
  const base = root.replace(/\\/g, "/").replace(/\/+$/, "");
  return `${base}/${rel.replace(/\\/g, "/")}`;
}

export default function TweakPanel(_props: IDockviewPanelProps) {
  const {
    workspace,
    workspaceMode,
    openFolderDialog,
    openEditor,
    pushConsole,
    runBuild,
    runCheck,
    jobLabel,
    checkState,
    diagnostics,
    history,
    historyState,
    historyExecute,
    historyUndo,
    historyRedo,
    historyMarkSaved,
    registerGuard,
  } = useStudio();

  const [load, setLoad] = useState<TweakLoadOk | null>(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [values, setValues] = useState<GridValues>({});
  const [invalidInputs, setInvalidInputs] = useState<Record<string, InvalidInput>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [chip, setChip] = useState<FilterChip>("all");
  const [category, setCategory] = useState<string | null>(null);
  const [preview, setPreview] = useState<PreviewResult | null>(null);
  const [previewBusy, setPreviewBusy] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(true);
  const [previewMode, setPreviewMode] = useState<PreviewMode>("diff");
  const [copiedPreview, setCopiedPreview] = useState(false);
  const [busyAction, setBusyAction] = useState<"apply" | null>(null);
  const [buildBusy, setBuildBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [externalDiskChange, setExternalDiskChange] = useState(false);
  const [lastApply, setLastApply] = useState<ApplyOk | null>(null);
  const [profileOpen, setProfileOpen] = useState(false);
  const [backupsOpen, setBackupsOpen] = useState(false);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(360);

  const valuesRef = useRef<GridValues>({});
  const appliedValuesRef = useRef<GridValues>({});
  const docRef = useRef<{ sha: string | null; exists: boolean; source: string; backups: BackupEntry[] }>({
    sha: null,
    exists: false,
    source: "",
    backups: [],
  });
  const loadSeq = useRef(0);
  const previewSeq = useRef(0);
  const listRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const profileMenuRef = useRef<HTMLDivElement | null>(null);
  const loadedRootRef = useRef<string | null>(null);
  const draftDirtyRef = useRef(false);

  const catalog = load?.catalog ?? null;
  const templates = load?.templates ?? [];

  const applyValues = useCallback((next: GridValues) => {
    valuesRef.current = next;
    setValues(next);
  }, []);

  const confirmAction = useCallback(async (text: string, title = "Oyun Ayarları"): Promise<boolean> => {
    if (inTauri) {
      try {
        return await dialogs.confirm(text, title);
      } catch {
        return false;
      }
    }
    return window.confirm(text);
  }, []);

  // -- load / reload --------------------------------------------------------

  const reloadFromDisk = useCallback(
    async (opts: { quiet?: boolean } = {}) => {
      if (!workspace || !inTauri) return;
      const seq = ++loadSeq.current;
      if (!opts.quiet) setLoading(true);
      try {
        const res = await tweakApi.load(workspace);
        if (seq !== loadSeq.current) return;
        setLoad(res);
        setLoadError(null);
        loadedRootRef.current = res.root;
        docRef.current = {
          sha: res.target.sha256,
          exists: res.target.exists,
          source: res.target.source,
          backups: res.backups,
        };
        const fromDisk = valuesFromDisk(res.catalog, res.target.changed);
        appliedValuesRef.current = fromDisk;
        applyValues(fromDisk);
        setInvalidInputs({});
        setExternalDiskChange(false);
        setSelectedId((prev) => {
          if (prev && res.catalog.settings.some((s) => s.id === prev)) return prev;
          return res.catalog.settings.some((s) => s.id === "PartySize_BaseSize")
            ? "PartySize_BaseSize"
            : res.catalog.settings[0]?.id ?? null;
        });
      } catch (e) {
        if (seq === loadSeq.current) setLoadError(errorTextFromUnknown(e));
      } finally {
        if (seq === loadSeq.current && !opts.quiet) setLoading(false);
      }
    },
    [workspace, applyValues],
  );

  useEffect(() => {
    loadSeq.current++;
    setLoad(null);
    setValues({});
    valuesRef.current = {};
    appliedValuesRef.current = {};
    docRef.current = { sha: null, exists: false, source: "", backups: [] };
    loadedRootRef.current = null;
    setLoadError(null);
    setInvalidInputs({});
    setPreview(null);
    setPreviewBusy(false);
    setPreviewOpen(true);
    setPreviewMode("diff");
    setActionError(null);
    setMessage(null);
    setLastApply(null);
    setExternalDiskChange(false);
    setBackupsOpen(false);
    setProfileOpen(false);
    setQuery("");
    setChip("all");
    setCategory(null);
    setSelectedId(null);
    setLoading(false);
    if (workspace && inTauri) void reloadFromDisk();
    // reloadFromDisk is derived from workspace; workspace change resets here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace]);

  const refreshMeta = useCallback(async () => {
    if (!workspace || !inTauri) return;
    try {
      const res = await tweakApi.load(workspace);
      if (loadedRootRef.current && res.root !== loadedRootRef.current) return;
      setLoad((prev) =>
        prev
          ? {
              ...prev,
              counts: res.counts,
              templates: res.templates,
              kitDir: res.kitDir,
              kitStatus: res.kitStatus,
              nativeLock: res.nativeLock,
              mainImport: res.mainImport,
              externalConflicts: res.externalConflicts,
              backups: res.backups,
              warnings: res.warnings,
            }
          : res,
      );
      if (res.target.sha256 !== docRef.current.sha) setExternalDiskChange(true);
    } catch {
      /* metadata refresh is best effort */
    }
  }, [workspace]);

  // -- preview --------------------------------------------------------------

  const changedMap = useMemo(() => (catalog ? changedOnly(catalog, values) : {}), [catalog, values]);
  const draftChangedCount = Object.keys(changedMap).length;
  const diskChangedCount = load ? Object.keys(load.target.changed).length : 0;
  const draftDirty = catalog && load ? isDraftDirty(catalog, values, load.target.changed) : false;
  draftDirtyRef.current = draftDirty;
  const invalidCount = Object.keys(invalidInputs).length;

  useEffect(() => {
    if (!workspace || !catalog) {
      setPreview(null);
      setPreviewBusy(false);
      return;
    }
    const seq = ++previewSeq.current;
    let cancelled = false;
    setPreviewBusy(true);
    const timer = window.setTimeout(() => {
      tweakApi
        .preview(workspace, changedMap)
        .then((res) => {
          if (cancelled || seq !== previewSeq.current) return;
          setPreview(res);
          setPreviewBusy(false);
        })
        .catch((err) => {
          if (cancelled || seq !== previewSeq.current) return;
          setPreview({ ok: false, error: { kind: "io", message: errorTextFromUnknown(err) } });
          setPreviewBusy(false);
        });
    }, 60);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [workspace, catalog, changedMap]);

  const applyBlockReason = useMemo(() => {
    if (!catalog || !load) return "Proje yükleniyor…";
    if (externalDiskChange) return "Denge dosyası diskte değişti; önce Yeniden yükle.";
    if (invalidCount > 0) return `${invalidCount} geçersiz giriş var; önce düzeltin.`;
    if (previewBusy || !preview) return "Önizleme hazırlanıyor…";
    if (!preview.ok) return describeError(preview.error);
    if (load.nativeLock.state === "invalid") return "native.lock okunamadı; yazma reddedilir.";
    for (const use of preview.templates) {
      const t = load.templates.find((x) => x.name === use.name);
      if (!t) continue;
      if (t.status !== "enabled") return `Şablon devre dışı (${t.name}).`;
      if (t.kitStaleReasons.length > 0) return `Şablon bayat (${t.name}): kit satırı değişti.`;
      if (t.lockStaleReasons.length > 0) return `Şablon bayat (${t.name}): native.lock izi uyuşmuyor.`;
    }
    if (draftChangedCount === 0 && diskChangedCount === 0 && !load.target.readbackError) {
      return "Değişen ayar yok.";
    }
    return null;
  }, [
    catalog,
    load,
    externalDiskChange,
    invalidCount,
    previewBusy,
    preview,
    draftChangedCount,
    diskChangedCount,
  ]);
  const canApply =
    applyBlockReason === null &&
    preview !== null &&
    preview.ok &&
    !busyAction &&
    !loading &&
    !previewBusy &&
    !historyState.busy;

  // -- apply + shared history ----------------------------------------------

  const applyState = useCallback(
    async (targetValues: GridValues) => {
      if (!workspace || !catalog) throw new Error("Proje açık değil.");
      const changed = changedOnly(catalog, targetValues);
      const res = await tweakApi.apply(workspace, changed, docRef.current.sha);
      if (!res.ok) {
        if (
          res.error.kind === "concurrent_modification" ||
          res.error.kind === "external_override" ||
          res.error.kind === "stale_template" ||
          res.error.kind === "native_lock_invalid"
        ) {
          void refreshMeta();
        }
        if (res.error.kind === "concurrent_modification") setExternalDiskChange(true);
        throw new Error(describeError(res.error));
      }
      docRef.current = {
        sha: res.sha256,
        exists: true,
        source: res.source,
        backups: res.backups,
      };
      const next = { ...targetValues };
      appliedValuesRef.current = next;
      applyValues({ ...next });
      setInvalidInputs({});
      setExternalDiskChange(false);
      const changedNow = changedOnly(catalog, next);
      setLoad((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          target: {
            ...prev.target,
            exists: true,
            sha256: res.sha256,
            source: res.source,
            changed: changedNow,
            bytes: res.bytesWritten,
            readbackError: null,
          },
          backups: res.backups,
          mainImport: res.mainImport ?? prev.mainImport,
        };
      });
      setLastApply(res);
      const parts = [`${res.path} yazıldı (${res.bytesWritten} bayt)`];
      if (res.created) parts.push("yeni dosya");
      if (res.importAdded) parts.push("main.uw'ya import ayarlar.denge eklendi");
      else if (res.mainMissing) parts.push("main.uw yok — import satırını elle ekleyin");
      parts.push(
        res.backup ? `önceki hâl yedeklendi: ${res.backup.file}` : "önceki dosya yoktu, yedek gerekmedi",
      );
      setMessage(parts.join(" · "));
      pushConsole(
        `✔ Oyun Ayarları: ${res.path} yazıldı (${res.bytesWritten} bayt)` +
          (res.importAdded ? " · main.uw import eklendi" : "") +
          (res.backup ? ` · yedek ${res.backup.file}` : ""),
      );
      void refreshMeta();
    },
    [workspace, catalog, applyValues, refreshMeta, pushConsole],
  );

  const applyNow = useCallback(async () => {
    if (!workspace || !catalog || !canApply || busyAction) return;
    setActionError(null);
    setMessage(null);
    setBusyAction("apply");
    const beforeSnap = { ...appliedValuesRef.current };
    const afterSnap = { ...valuesRef.current };
    const afterCount = changedCount(catalog, afterSnap);
    const label =
      afterCount > 0 ? `Oyun Ayarları: ${afterCount} ayar uygula` : "Oyun Ayarları: varsayılana dön";
    const weight =
      textByteLength(JSON.stringify(beforeSnap)) + textByteLength(JSON.stringify(afterSnap)) + 64;
    const cmd: HistoryCommand = {
      label,
      workshop: "tweak",
      persists: true,
      weightBytes: weight,
      meta: { paths: [joinPath(workspace, load?.target.rel ?? "ayarlar/denge.uw")], settings: Object.keys(changedOnly(catalog, afterSnap)) },
      async do() {
        await applyState(afterSnap);
      },
      async undo() {
        await applyState(beforeSnap);
      },
    };
    try {
      const result = await historyExecute(cmd);
      if (!result.ok) {
        setActionError(result.error?.message ?? "Uygulanamadı.");
        setMessage(null);
        return;
      }
      historyMarkSaved(label);
    } catch (e) {
      setActionError(errorTextFromUnknown(e));
    } finally {
      setBusyAction(null);
    }
  }, [workspace, catalog, canApply, busyAction, load?.target.rel, historyExecute, historyMarkSaved, applyState]);

  // -- draft edits (S28 in-memory value commands) ---------------------------

  const clearInvalid = useCallback((id: string) => {
    setInvalidInputs((prev) => {
      if (!(id in prev)) return prev;
      const copy = { ...prev };
      delete copy[id];
      return copy;
    });
  }, []);

  const commitValue = useCallback(
    (id: string, next: number) => {
      if (!catalog) return;
      const setting = catalog.settings.find((s) => s.id === id);
      if (!setting || !isEditable(setting) || setting.default === null) return;
      const before = valuesRef.current[id] ?? setting.default;
      if (before === next) {
        clearInvalid(id);
        return;
      }
      const cmd = createValueCommand<number>({
        label: `Ayar: ${setting.title_tr} ${before} → ${next}`,
        workshop: "tweak",
        before,
        after: next,
        apply: (v) => {
          clearInvalid(id);
          const cur = valuesRef.current;
          if (cur[id] === v) return;
          applyValues({ ...cur, [id]: v });
        },
        coalesceKey: `tweak:${id}`,
        meta: { settingId: id },
      });
      void historyExecute(cmd).then((res) => {
        if (!res.ok && res.error) setActionError(res.error.message);
      });
    },
    [catalog, clearInvalid, applyValues, historyExecute],
  );

  const onInvalid = useCallback((id: string, invalid: InvalidInput | null) => {
    setInvalidInputs((prev) => {
      if (invalid === null) {
        if (!(id in prev)) return prev;
        const copy = { ...prev };
        delete copy[id];
        return copy;
      }
      const existing = prev[id];
      if (existing && existing.text === invalid.text && existing.error === invalid.error) return prev;
      return { ...prev, [id]: invalid };
    });
  }, []);

  const pushDraftReplace = useCallback(
    (label: string, next: GridValues, settingId?: string) => {
      if (!catalog) return;
      const before = { ...valuesRef.current };
      if (JSON.stringify(before) === JSON.stringify(next)) return;
      const cmd = createValueCommand<GridValues>({
        label,
        workshop: "tweak",
        before,
        after: next,
        apply: (v) => {
          applyValues(v);
          setInvalidInputs({});
        },
        meta: settingId ? { settingId } : undefined,
      });
      void historyExecute(cmd).then((res) => {
        if (!res.ok && res.error) setActionError(res.error.message);
      });
    },
    [catalog, applyValues, historyExecute],
  );

  const resetSelected = useCallback(() => {
    if (!catalog || !selectedId) return;
    const setting = catalog.settings.find((s) => s.id === selectedId);
    if (!setting || !isEditable(setting) || setting.default === null) return;
    const cur = valuesRef.current;
    if (cur[selectedId] === setting.default) {
      setMessage("Bu ayar zaten varsayılanda.");
      return;
    }
    const next = resetSetting(catalog, cur, selectedId);
    pushDraftReplace(`Ayarı sıfırla: ${setting.title_tr}`, next, selectedId);
  }, [catalog, selectedId, pushDraftReplace]);

  const resetCategoryAction = useCallback(
    (cat: string) => {
      if (!catalog) return;
      const next = resetCategory(catalog, valuesRef.current, cat);
      if (next === valuesRef.current) {
        setMessage("Bu kategoride değişen ayar yok.");
        return;
      }
      pushDraftReplace(`Kategoriyi sıfırla: ${categoryLabel(cat)}`, next);
    },
    [catalog, pushDraftReplace],
  );

  const resetAllAction = useCallback(async () => {
    if (!catalog) return;
    if (draftChangedCount === 0 && diskChangedCount === 0) {
      setMessage("Zaten tüm ayarlar varsayılanda.");
      return;
    }
    const diskText =
      diskChangedCount > 0
        ? `${load?.target.rel ?? "ayarlar/denge.uw"} içindeki ${diskChangedCount} ayar kaldırılacak; dosya boş iskelete dönecek.`
        : `Taslaktaki ${draftChangedCount} değişiklik varsayılana çekilecek (henüz diske yazılmadı).`;
    const ok = await confirmAction(
      `${diskText}\n\nTüm ayarlar varsayılana çekilecek; diske yazmak için ayrıca Uygula'ya basın. Devam edilsin mi?`,
    );
    if (!ok) return;
    pushDraftReplace("Tümü varsayılana dön", resetAll(catalog, valuesRef.current));
    setMessage("Tüm ayarlar varsayılana çekildi; diske yazmak için Uygula'ya basın.");
  }, [catalog, draftChangedCount, diskChangedCount, load?.target.rel, confirmAction, pushDraftReplace]);

  const reloadAction = useCallback(async () => {
    if (draftDirty || invalidCount > 0) {
      const ok = await confirmAction(
        "Uygulanmamış taslak değişiklikler kaybolacak. Denemeler diske yazılmadı. Yeniden yüklensin mi?",
      );
      if (!ok) return;
    }
    setActionError(null);
    setMessage(null);
    await reloadFromDisk();
  }, [draftDirty, invalidCount, confirmAction, reloadFromDisk]);

  // -- profiles -------------------------------------------------------------

  const exportProfile = useCallback(async () => {
    if (!catalog) return;
    setProfileOpen(false);
    if (draftChangedCount === 0) {
      setMessage("Dışa aktarılacak değişiklik yok (tüm ayarlar varsayılanda).");
      return;
    }
    try {
      const path = await dialogs.saveFile("Profili dışa aktar", "oyun-ayarlari-profili.json");
      if (!path) return;
      const text = buildProfile(catalog, valuesRef.current);
      await api.writeTextFile(path, text);
      setActionError(null);
      setMessage(`Profil dışa aktarıldı: ${path} (${draftChangedCount} ayar)`);
    } catch (e) {
      setActionError(`Profil dışa aktarılamadı: ${errorTextFromUnknown(e)}`);
    }
  }, [catalog, draftChangedCount]);

  const importProfile = useCallback(async () => {
    if (!catalog) return;
    setProfileOpen(false);
    try {
      const path = await dialogs.pickFile("Profil içe aktar", [{ name: "JSON profili", extensions: ["json"] }]);
      if (!path) return;
      const text = await api.readTextFile(path);
      const parsed = parseProfile(text, catalog);
      if (!parsed.ok) {
        setActionError(`Profil okunamadı: ${parsed.error}`);
        return;
      }
      if (draftChangedCount > 0) {
        const ok = await confirmAction(
          `Profilde ${parsed.changed} değişen ayar var. Mevcut taslaktaki ${draftChangedCount} değişiklik profille değiştirilecek. Devam edilsin mi?`,
        );
        if (!ok) return;
      }
      const next = applyProfile(catalog, parsed.values);
      pushDraftReplace(`Profili içe aktar (${parsed.changed} ayar)`, next);
      setActionError(null);
      setMessage(
        `Profil yüklendi: ${parsed.changed} değişen ayar taslakta` +
          (parsed.skippedDefaults > 0 ? ` · ${parsed.skippedDefaults} varsayılan atlandı` : "") +
          ". Diske yazmak için Uygula'ya basın.",
      );
    } catch (e) {
      setActionError(`Profil içe aktarılamadı: ${errorTextFromUnknown(e)}`);
    }
  }, [catalog, draftChangedCount, confirmAction, pushDraftReplace]);

  useEffect(() => {
    if (!profileOpen) return;
    const onDown = (ev: MouseEvent) => {
      if (profileMenuRef.current && !profileMenuRef.current.contains(ev.target as Node)) {
        setProfileOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [profileOpen]);

  // -- backups restore ------------------------------------------------------

  const handleRestored = useCallback(
    async (res: RestoreOk) => {
      setBackupsOpen(false);
      setActionError(null);
      await reloadFromDisk();
      pushConsole(`↶ Oyun Ayarları: ${res.original} yedekten geri yüklendi (${res.restoredFrom})`);
      setMessage(
        `Yedekten geri yüklendi: ${res.original} ← ${res.restoredFrom}` +
          (res.preRestore ? ` · önceki hâl yedeklendi: ${res.preRestore.file}` : "") +
          (res.original === load?.target.rel ? " · değişiklikler diskten yeniden yüklendi" : " · main.uw yenilendi"),
      );
    },
    [reloadFromDisk, pushConsole, load?.target.rel],
  );

  // -- build & check bridge -------------------------------------------------

  const buildAndCheck = useCallback(async () => {
    if (!workspace || buildBusy || jobLabel !== null) return;
    setBuildBusy(true);
    setActionError(null);
    try {
      await runCheck();
      await runBuild();
      pushConsole("ℹ Oyun Ayarları: derleme raporu güncellendi; oyunu Oyna panelinden başlatabilirsin.");
      await refreshMeta();
    } catch (e) {
      setActionError(`Derleme/kontrol başlatılamadı: ${errorTextFromUnknown(e)}`);
    } finally {
      setBuildBusy(false);
    }
  }, [workspace, buildBusy, jobLabel, runCheck, runBuild, pushConsole, refreshMeta]);

  // -- history notifications + close guard ----------------------------------

  useEffect(() => {
    return history.subscribe((ev) => {
      if (ev.workshop !== "tweak") return;
      if (ev.type === "error" && ev.error) {
        setActionError(ev.error.message);
        if (/değişti|CONFLICT/i.test(ev.error.message)) {
          setExternalDiskChange(true);
          void refreshMeta();
        }
      } else if (ev.type === "undo" || ev.type === "redo") {
        setActionError(null);
        setInvalidInputs({});
        setMessage(`${ev.type === "undo" ? "Geri alındı" : "Yinelendi"}: ${ev.label ?? "adım"}`);
      }
    });
  }, [history, refreshMeta]);

  useEffect(() => {
    const unregister = registerGuard((reason) => {
      if (reason !== "tab-close" && reason !== "window-close") return true;
      if (!draftDirtyRef.current) return true;
      return confirmAction(
        "Oyun Ayarları panosunda uygulanmamış taslak değişiklikleri var. Kapatılırsa bu taslak kaybolur. Yine de kapansın mı?",
      );
    });
    return unregister;
  }, [registerGuard, confirmAction]);

  // -- list filtering, virtualization, selection ----------------------------

  const filtered = useMemo(
    () => (catalog ? filterSettings(catalog, { query, category, chip }, values) : []),
    [catalog, query, category, chip, values],
  );
  const items = useMemo(
    () => (catalog ? buildListItems(catalog, filtered, category === null, values) : []),
    [catalog, filtered, category, values],
  );
  const layout = useMemo(() => {
    let top = 0;
    const entries = items.map((item, index) => {
      const height = item.kind === "header" ? HEADER_HEIGHT : ROW_HEIGHT;
      const entry = { item, top, height, index };
      top += height;
      return entry;
    });
    return { entries, total: top };
  }, [items]);

  const catCounts = useMemo(() => (catalog ? categoryCounts(catalog, values) : []), [catalog, values]);

  useEffect(() => {
    if (!selectedId) return;
    if (items.some((i) => i.kind === "row" && i.setting.id === selectedId)) return;
    const first = items.find((i): i is Extract<ListItem, { kind: "row" }> => i.kind === "row");
    setSelectedId(first ? first.setting.id : null);
  }, [items, selectedId]);

  useEffect(() => {
    setScrollTop(0);
    if (listRef.current) listRef.current.scrollTop = 0;
  }, [query, chip, category]);

  useEffect(() => {
    const el = listRef.current;
    if (!el) return;
    const update = () => setViewportHeight(el.clientHeight);
    update();
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(update);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, [catalog]);

  const scrollToSetting = useCallback(
    (id: string, focusInput = false) => {
      const entry = layout.entries.find((e) => e.item.kind === "row" && e.item.setting.id === id);
      const el = listRef.current;
      if (entry && el) {
        const top = entry.top;
        const bottom = entry.top + entry.height;
        if (top < el.scrollTop) el.scrollTop = Math.max(0, top - 4);
        else if (bottom > el.scrollTop + el.clientHeight) el.scrollTop = bottom - el.clientHeight + 4;
        setScrollTop(el.scrollTop);
      }
      if (focusInput) {
        window.requestAnimationFrame(() => {
          const input = rootRef.current?.querySelector<HTMLInputElement>(`[data-tweak-row="${id}"] input`);
          input?.focus();
        });
      }
    },
    [layout],
  );

  const selectSetting = useCallback(
    (id: string, scroll = true) => {
      setSelectedId(id);
      if (scroll) scrollToSetting(id);
    },
    [scrollToSetting],
  );

  const visibleEntries = useMemo(
    () =>
      layout.entries.filter(
        (e) => e.top + e.height >= scrollTop - 200 && e.top <= scrollTop + viewportHeight + 200,
      ),
    [layout, scrollTop, viewportHeight],
  );

  const selectedSetting = useMemo(
    () => (catalog && selectedId ? catalog.settings.find((s) => s.id === selectedId) ?? null : null),
    [catalog, selectedId],
  );

  // -- keyboard shortcuts ---------------------------------------------------

  const onRootKeyDown = useCallback(
    (e: ReactKeyboardEvent<HTMLDivElement>) => {
      const mod = e.ctrlKey || e.metaKey;
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase() ?? "";
      const typing = tag === "input" || tag === "textarea" || tag === "select" || target?.isContentEditable === true;
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
        return;
      }
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void applyNow();
        return;
      }
      if (mod && e.shiftKey && !e.altKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        setPreviewOpen(true);
        setPreviewMode("diff");
        return;
      }
      if (mod && e.shiftKey && !e.altKey && e.key.toLowerCase() === "r") {
        e.preventDefault();
        resetSelected();
        return;
      }
      if (e.altKey && !e.ctrlKey && !e.metaKey && /^[0-9]$/.test(e.key)) {
        e.preventDefault();
        const n = Number(e.key);
        if (n === 0) setCategory("unscoped");
        else if (n >= 1 && n <= 9) setCategory(CATEGORIES[n - 1]?.id ?? null);
        return;
      }
      if (e.key === "Escape") {
        if (backupsOpen) {
          setBackupsOpen(false);
          e.preventDefault();
          return;
        }
        if (document.activeElement === searchRef.current) {
          e.preventDefault();
          if (query) setQuery("");
          else searchRef.current?.blur();
        }
        return;
      }
      if (typing || tag === "button" || tag === "summary") return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        const rows = items.filter((i): i is Extract<ListItem, { kind: "row" }> => i.kind === "row");
        if (rows.length === 0) return;
        e.preventDefault();
        const cur = rows.findIndex((i) => i.setting.id === selectedId);
        const nextIdx = cur < 0 ? 0 : e.key === "ArrowDown" ? Math.min(rows.length - 1, cur + 1) : Math.max(0, cur - 1);
        const next = rows[nextIdx];
        if (next) {
          setSelectedId(next.setting.id);
          scrollToSetting(next.setting.id);
        }
        return;
      }
      if (e.key === "Enter" && selectedId) {
        e.preventDefault();
        scrollToSetting(selectedId, true);
      }
    },
    [applyNow, resetSelected, backupsOpen, query, items, selectedId, scrollToSetting],
  );

  // -- inspector actions ----------------------------------------------------

  const openKitSite = useCallback(
    (file: string, line: number) => {
      const base = load?.kitDir;
      if (!base) {
        setActionError("Kit klasörü bulunamadı; kanıt satırı açılamadı.");
        return;
      }
      openEditor(joinPath(base, file), line);
    },
    [load?.kitDir, openEditor],
  );

  const openTargetFile = useCallback(() => {
    if (!workspace || !load?.target.exists) return;
    openEditor(joinPath(workspace, load.target.rel), 1);
  }, [workspace, load?.target.exists, load?.target.rel, openEditor]);

  const copyPreview = useCallback(async () => {
    if (!preview?.ok) return;
    const ok = await copyToClipboard(preview.source);
    if (ok) {
      setCopiedPreview(true);
      window.setTimeout(() => setCopiedPreview(false), 1400);
    }
  }, [preview]);

  const openConflict = useCallback(
    (id: string) => {
      if (!catalog?.settings.some((s) => s.id === id)) return;
      // Clear filters that would hide the target so it is visible in the list.
      if (category !== null && catalog.settings.find((s) => s.id === id)?.category !== category) {
        setCategory(null);
      }
      setChip("all");
      setQuery("");
      setSelectedId(id);
      window.requestAnimationFrame(() => scrollToSetting(id));
    },
    [catalog, category, scrollToSetting],
  );

  // -- render states --------------------------------------------------------

  if (!inTauri) {
    return (
      <div className="tweak-root tweak-center">
        <div className="tweak-center-card">
          <ShieldCheck size={22} />
          <div className="tweak-center-title">Oyun Ayarları masaüstü uygulamasında çalışır</div>
          <div className="tweak-muted">
            Ayar kataloğu ve güvenli yazıcı Tauri penceresinde yerel dosyalarla çalışır; tarayıcı
            önizlemesinde dosya okunmaz/yazılmaz.
          </div>
        </div>
      </div>
    );
  }
  if (!workspace) {
    return (
      <div className="tweak-root tweak-center">
        <div className="tweak-center-card">
          <ShieldCheck size={22} />
          <div className="tweak-center-title">Önce bir mod klasörü açın</div>
          <div className="tweak-muted">
            Oyun Ayarları panosu açık UW projesinin <code>ayarlar/denge.uw</code> dosyasını üretir ve
            yönetir.
          </div>
          <button type="button" className="tweak-btn" onClick={() => void openFolderDialog()}>
            Klasör Aç
          </button>
        </div>
      </div>
    );
  }
  if (workspaceMode && workspaceMode !== "uw") {
    return (
      <div className="tweak-root tweak-center">
        <div className="tweak-center-card">
          <ShieldCheck size={22} />
          <div className="tweak-center-title">Oyun Ayarları bir UW projesi ister</div>
          <div className="tweak-muted">
            Açık klasör <code>main.uw</code> / <code>uw.toml</code> içermiyor. Ayar üretimi yalnız UW
            kaynağına (<code>ayarlar/denge.uw</code>) yazar; derlenmiş .txt dosyalarına dokunulmaz.
          </div>
        </div>
      </div>
    );
  }
  if (loadError) {
    return (
      <div className="tweak-root tweak-center">
        <div className="tweak-center-card">
          <AlertTriangle size={22} color="var(--error)" />
          <div className="tweak-center-title">Oyun Ayarları yüklenemedi</div>
          <div className="tweak-error-text">{loadError}</div>
          <button type="button" className="tweak-btn" onClick={() => void reloadFromDisk()}>
            Yeniden dene
          </button>
        </div>
      </div>
    );
  }
  if (!load || !catalog) {
    return (
      <div className="tweak-root tweak-center">
        <div className="tweak-center-card">
          <Loader2 size={22} className="tweak-spin" />
          <div className="tweak-center-title">Oyun Ayarları yükleniyor…</div>
          <div className="tweak-muted">Katalog, kit izi ve diskteki denge.uw okunuyor.</div>
        </div>
      </div>
    );
  }

  const counts = load.counts;
  const warnings = load.warnings;
  const checkSummary =
    checkState.status === "clean"
      ? "son kontrol: temiz"
      : checkState.status === "failed"
        ? `son kontrol: hata (${checkState.message})`
        : checkState.status === "running"
          ? "kontrol sürüyor…"
          : "son kontrol: yok";
  const errorCount = diagnostics.filter((d) => d.severity === "error").length;
  const changedTotal = catCounts.reduce((n, c) => n + c.changed, 0);
  const isBuilding = buildBusy || jobLabel !== null;

  return (
    <div className="tweak-root" tabIndex={-1} onKeyDown={onRootKeyDown} ref={rootRef}>
      {/* ------------------------------ Toolbar ------------------------------ */}
      <div className="tweak-toolbar">
        <div className="tweak-toolbar-row">
          <div className="tweak-search">
            <Search size={13} aria-hidden="true" />
            <input
              ref={searchRef}
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Ara: başlık, kimlik, açıklama, dosya… (id: · dosya:)"
              aria-label="Ayarlarda ara"
              spellCheck={false}
              autoComplete="off"
            />
            {query && (
              <button
                type="button"
                className="tweak-icon-btn"
                title="Aramayı temizle (Esc)"
                aria-label="Aramayı temizle"
                onClick={() => {
                  setQuery("");
                  searchRef.current?.focus();
                }}
              >
                <X size={12} />
              </button>
            )}
            <kbd className="tweak-kbd">Ctrl+F</kbd>
          </div>
          <div className="tweak-chips" role="group" aria-label="Ayar filtreleri">
            {CHIPS.map((c) => (
              <button
                key={c.id}
                type="button"
                className={`tweak-chip${chip === c.id ? " active" : ""}${c.dev ? " uw-dev" : ""}`}
                aria-pressed={chip === c.id}
                onClick={() => setChip(c.id)}
                title={
                  c.id === "changed"
                    ? "Taslakta varsayılandan farklı ayarlar"
                    : c.id === "mismatch"
                      ? "Katalog değeri ile kit 1.171 farklı (kit esas alındı)"
                      : c.id === "unverified"
                        ? "Doğrulanmamış kayıtlar (R/D -- salt okunur)"
                        : undefined
                }
              >
                {c.id === "changed" ? `Değişenler (${draftChangedCount})` : c.label}
              </button>
            ))}
          </div>
        </div>
        <div className="tweak-toolbar-row tweak-actions">
          <span className="tweak-changed-badge uw-dev" title="Taslakta varsayılandan farklı ayar sayısı">
            Değişenler: <strong>{draftChangedCount}</strong>
          </span>
          <span className="tweak-changed-disk uw-dev" title="Diske yazılmış (denge.uw içindeki) ayar sayısı">
            diskte {diskChangedCount}
          </span>
          <span style={{ flex: 1 }} />
          <div className="tweak-menu-wrap uw-dev" ref={profileMenuRef}>
            <button
              type="button"
              className="tweak-btn"
              aria-haspopup="menu"
              aria-expanded={profileOpen}
              onClick={() => setProfileOpen((v) => !v)}
              title="Profilleri JSON olarak dışa/içe aktar"
            >
              Profiller <ChevronDown size={12} />
            </button>
            {profileOpen && (
              <div className="tweak-menu" role="menu">
                <button type="button" role="menuitem" className="tweak-menu-item" onClick={() => void exportProfile()}>
                  <FolderOutput size={13} /> Profili dışa aktar (JSON)…
                </button>
                <button type="button" role="menuitem" className="tweak-menu-item" onClick={() => void importProfile()}>
                  <FolderInput size={13} /> Profili içe aktar (JSON)…
                </button>
                <div className="tweak-menu-note">
                  Profil yalnız varsayılandan farklı ayarları taşır; içe aktarım taslağa yükler,
                  diske yazmak için Uygula gerekir.
                </div>
              </div>
            )}
          </div>
          <button
            type="button"
            className="tweak-btn uw-dev"
            onClick={() => {
              setPreviewOpen(true);
              setPreviewMode("diff");
            }}
            title="Diskteki dosyayla satır farkını göster (Ctrl+Shift+D)"
          >
            <FileDiff size={13} /> Farkı Gör
          </button>
          <button
            type="button"
            className="tweak-btn uw-dev"
            disabled={!historyState.canUndo || historyState.busy}
            onClick={() => void historyUndo()}
            title={historyState.canUndo ? `Geri al: ${historyState.undoLabel ?? "adım"} (Ctrl+Z)` : "Geri alınacak adım yok"}
          >
            <Undo2 size={13} /> Geri Al
          </button>
          <button
            type="button"
            className="tweak-btn uw-dev"
            disabled={!historyState.canRedo || historyState.busy}
            onClick={() => void historyRedo()}
            title={historyState.canRedo ? `Yinele: ${historyState.redoLabel ?? "adım"} (Ctrl+Y)` : "Yinelenebilecek adım yok"}
          >
            <Redo2 size={13} /> Yinele
          </button>
          <button
            type="button"
            className="tweak-btn uw-dev"
            disabled={loading}
            onClick={() => void reloadAction()}
            title="Diskteki denge.uw ve meta verileri yeniden yükle"
          >
            <RefreshCw size={13} className={loading ? "tweak-spin" : undefined} /> Yenile
          </button>
          <button
            type="button"
            className="tweak-btn primary"
            disabled={!canApply}
            onClick={() => void applyNow()}
            title={
              applyBlockReason ??
              "Taslağı ayarlar/denge.uw dosyasına atomik yaz; önce yedek alınır (Ctrl+S)"
            }
          >
            {busyAction === "apply" ? (
              <Loader2 size={13} className="tweak-spin" />
            ) : (
              <CheckCircle2 size={13} />
            )}
            {busyAction === "apply"
              ? "Uygulanıyor…"
              : draftChangedCount > 0
                ? `Uygula (${draftChangedCount})`
                : diskChangedCount > 0 || load.target.readbackError !== null
                  ? "Varsayılana dönüşü uygula"
                  : "Uygula"}
          </button>
        </div>
      </div>

      {/* ------------------------------ Banners ------------------------------ */}
      {(externalDiskChange || warnings.length > 0 || actionError || message) && (
        <div className="tweak-banners">
          {externalDiskChange && (
            <div className="tweak-banner error" role="alert">
              <AlertTriangle size={13} />
              <span>
                <code>{load.target.rel}</code> diskte okunduktan sonra değişti. Güvenlik için yazma
                durduruldu; önce yeniden yükle.
              </span>
              <button type="button" className="tweak-btn small" onClick={() => void reloadAction()}>
                Yeniden yükle
              </button>
            </div>
          )}
          {actionError && (
            <div className="tweak-banner error" role="alert">
              <AlertTriangle size={13} />
              <span>{actionError}</span>
              <button
                type="button"
                className="tweak-icon-btn"
                aria-label="Hata bildirimini kapat"
                onClick={() => setActionError(null)}
              >
                <X size={12} />
              </button>
            </div>
          )}
          {message && (
            <div className="tweak-banner ok" role="status">
              <CheckCircle2 size={13} />
              <span>{message}</span>
              <button
                type="button"
                className="tweak-icon-btn"
                aria-label="Bildirimi kapat"
                onClick={() => setMessage(null)}
              >
                <X size={12} />
              </button>
            </div>
          )}
          {warnings.length > 0 && (
            <details className="tweak-banner warn" title={warnings.join("\n")}>
              <summary>
                <AlertTriangle size={13} /> {warnings.length} uyarı — {warnings[0]}
                {warnings.length > 1 ? " …" : ""}
              </summary>
              <ul className="tweak-warning-list">
                {warnings.map((w, i) => (
                  <li key={i}>{w}</li>
                ))}
              </ul>
            </details>
          )}
        </div>
      )}

      {/* ------------------------------- Body -------------------------------- */}
      <div className="tweak-body">
        {/* Category tree */}
        <aside className="tweak-sidebar" aria-label="Kategoriler">
          <div className="tweak-sidebar-head">KATEGORİLER</div>
          <div className="tweak-cat-list" role="tree" aria-label="Ayar kategorileri">
            <div className="tweak-cat-row">
              <button
                type="button"
                role="treeitem"
                aria-selected={category === null}
                className={`tweak-cat-btn${category === null ? " active" : ""}`}
                onClick={() => setCategory(null)}
                title="Tüm kategoriler (491 kayıt)"
              >
                <span className="tweak-cat-label">Tüm ayarlar</span>
                <span className="tweak-cat-count">{counts.total}</span>
              </button>
              {changedTotal > 0 && (
                <span className="tweak-cat-changed" title={`${changedTotal} değişen ayar`}>
                  {changedTotal}
                </span>
              )}
            </div>
            {catCounts.map((c, idx) => (
              <div key={c.id} className="tweak-cat-row">
                <button
                  type="button"
                  role="treeitem"
                  aria-selected={category === c.id}
                  className={`tweak-cat-btn${category === c.id ? " active" : ""}`}
                  onClick={() => setCategory(c.id)}
                  title={
                    idx < 9
                      ? `${c.label} — ${c.count} kayıt (Alt+${idx + 1})`
                      : idx === 9
                        ? `${c.label} — ${c.count} kayıt (Alt+0)`
                        : `${c.label} — ${c.count} kayıt`
                  }
                >
                  <span className="tweak-cat-label">{c.label}</span>
                  <span className="tweak-cat-count">{c.count}</span>
                </button>
                {c.changed > 0 && (
                  <>
                    <span className="tweak-cat-changed" title={`${c.changed} değişen ayar`}>
                      {c.changed}
                    </span>
                    <button
                      type="button"
                      className="tweak-cat-reset"
                      title={`${c.label} kategorisindeki değişenleri taslakta sıfırla`}
                      aria-label={`${c.label} kategorisindeki değişenleri sıfırla`}
                      onClick={() => resetCategoryAction(c.id)}
                    >
                      <RotateCcw size={11} />
                    </button>
                  </>
                )}
              </div>
            ))}
          </div>

          <div className="tweak-sidebar-foot uw-dev">
            <div className="tweak-scope" title="Kapsam dürüstlüğü: kit 1.171 doğrulaması ve yazılabilirlik">
              <div>
                <strong>{counts.g}</strong> G doğrulanmış
              </div>
              <div>
                <strong>{counts.r}</strong> R riskli (salt-okur)
              </div>
              <div>
                <strong>{counts.d}</strong> D değiştirilemez
              </div>
              <div className="tweak-muted">
                {counts.unverified} doğrulanmamış kayıt · {counts.verified} kit satırı doğrulanmış
              </div>
              <div className="tweak-scope-write">
                <strong>{counts.writableNow}</strong> şimdi yazılabilir · {counts.enabledTemplates} etkin
                şablon
              </div>
            </div>
            <div className="tweak-sidebar-actions">
              <button
                type="button"
                className="tweak-btn small"
                onClick={() => setBackupsOpen(true)}
                title=".uw-studio/backups/tweak/ yedeklerini listele ve birini geri yükle"
              >
                <DatabaseBackup size={12} /> Yedekler ({load.backups.length})
              </button>
              <button
                type="button"
                className="tweak-btn small"
                onClick={() => void resetAllAction()}
                disabled={draftChangedCount === 0 && diskChangedCount === 0}
                title="Tüm ayarları taslakta varsayılana çek (yazmak için Uygula)"
              >
                Tümünü varsayılana dön
              </button>
            </div>
          </div>
        </aside>

        {/* Setting list */}
        <section className="tweak-list-pane" aria-label="Ayarlar">
          <div className="tweak-list-head">
            <span className="tweak-list-head-title">AYARLAR</span>
            <span className="tweak-muted">
              {filtered.length} kayıt
              {category ? ` · ${categoryLabel(category)}` : ""}
              {query ? ` · “${query}”` : ""}
            </span>
            <span style={{ flex: 1 }} />
            <span className="tweak-muted tweak-list-hint">↑↓ gez · Enter düzenle · Ctrl+S uygula</span>
          </div>
          <div
            className="tweak-list"
            ref={listRef}
            role="listbox"
            tabIndex={0}
            aria-label="Ayar listesi"
            aria-activedescendant={selectedId ? `tweak-opt-${selectedId}` : undefined}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
          >
            {filtered.length === 0 ? (
              <div className="tweak-empty-note">
                Eşleşen ayar yok.{" "}
                <button
                  type="button"
                  className="tweak-link-btn"
                  onClick={() => {
                    setQuery("");
                    setChip("all");
                    setCategory(null);
                  }}
                >
                  Filtreleri temizle
                </button>
              </div>
            ) : (
              <div className="tweak-list-inner" style={{ height: layout.total }}>
                {visibleEntries.map((entry) => {
                  if (entry.item.kind === "header") {
                    const h = entry.item;
                    return (
                      <div
                        key={h.key}
                        className="tweak-list-header"
                        style={{ top: entry.top, height: entry.height }}
                        role="presentation"
                      >
                        <span className="tweak-list-header-label">{h.label}</span>
                        <span className="tweak-list-header-count">
                          {h.count} kayıt{h.changed > 0 ? ` · ${h.changed} değişen` : ""}
                        </span>
                      </div>
                    );
                  }
                  const setting = entry.item.setting;
                  return (
                    <TweakRow
                      key={entry.item.key}
                      setting={setting}
                      selected={selectedId === setting.id}
                      values={values}
                      invalid={invalidInputs[setting.id]}
                      query={query}
                      top={entry.top}
                      height={entry.height}
                      onSelect={selectSetting}
                      onCommit={commitValue}
                      onInvalid={onInvalid}
                    />
                  );
                })}
              </div>
            )}
          </div>
        </section>

        {/* Inspector */}
        <Inspector
          setting={selectedSetting}
          load={load}
          values={values}
          templates={templates}
          onReset={resetSelected}
          onConflict={openConflict}
          onOpenSite={openKitSite}
          onOpenTarget={openTargetFile}
        />
      </div>

      {/* ------------------------------ Preview ------------------------------ */}
      <div className="uw-dev" style={{ display: "contents" }}>
      <PreviewPane
        preview={preview}
        busy={previewBusy}
        diskSource={load.target.source}
        diskExists={load.target.exists}
        targetRel={load.target.rel}
        open={previewOpen}
        mode={previewMode}
        onToggleOpen={() => setPreviewOpen((v) => !v)}
        onModeChange={setPreviewMode}
        onCopy={() => void copyPreview()}
        copied={copiedPreview}
      />
      </div>

      {/* ------------------------------ Status ------------------------------- */}
      <footer className="tweak-footer uw-dev" aria-label="Oyun Ayarları durum çubuğu">
        <div className="tweak-footer-left">
          <span className="tweak-footer-strong" title="Kapsam: kit 1.171 doğrulaması">
            {honestCountsText(counts)}
          </span>
          <span title="Taslakta değişen / diskte yazılı ayar sayısı">
            · {draftChangedCount} değişiklik taslakta · {diskChangedCount} diskte
          </span>
          <span title="Aynı dosyada başka override çakışması">
            · {load.externalConflicts.length} çakışma
          </span>
          <span title="Override yeni slot/global açmaz; kayıt şeması değişmez">
            · kayıt etkisi: sessiz
          </span>
          <span
            className={load.nativeLock.state === "ok" ? "tweak-ok-text" : "tweak-warn-text"}
            title="native.lock şablon parmak izi denetimi"
          >
            · {nativeLockText(load.nativeLock)}
          </span>
          <span
            className={load.kitStatus === "ok" ? "tweak-ok-text" : "tweak-warn-text"}
            title="Module_system 1.171 şablon satırı denetimi"
          >
            · {kitText(load.kitStatus)}
          </span>
          <span title="main.uw import durumu">
            · main.uw: {load.mainImport.exists ? (load.mainImport.imported ? "import var" : "import yok") : "yok"}
          </span>
          {lastApply && (
            <span title="Son uygulama raporu">
              · son yazma: {lastApply.bytesWritten} bayt{lastApply.importAdded ? " + import" : ""}
              {lastApply.backup ? " + yedek" : ""}
            </span>
          )}
        </div>
        <div className="tweak-footer-right">
          <span className="tweak-muted" title="Studio run_check köprüsü">
            {checkSummary} · {diagnostics.length} tanılama ({errorCount} hata)
          </span>
          <button
            type="button"
            className="tweak-btn small"
            disabled={isBuilding}
            onClick={() => void runCheck()}
            title="uw check --json (Sorunlar panosu)"
          >
            Kontrol
          </button>
          <button
            type="button"
            className="tweak-btn small primary"
            disabled={isBuilding || draftDirty || invalidCount > 0}
            onClick={() => void buildAndCheck()}
            title={
              invalidCount > 0
                ? "Önce geçersiz girişleri düzeltin"
                : draftDirty
                  ? "Önce taslağı Uygula ya da Yenile; diske yazılmamış taslakla derlenmez"
                  : "uw check + uw build çalıştırır (Konsol). Derleme otomatik başlamaz; oyunu Oyna panelinden başlat."
            }
          >
            {isBuilding ? <Loader2 size={12} className="tweak-spin" /> : <Hammer size={12} />}
            {isBuilding ? jobLabel ?? "Derleniyor…" : "Derle ve Dene"}
          </button>
        </div>
      </footer>

      {backupsOpen && (
        <BackupsDialog
          root={workspace}
          currentSha={docRef.current.sha}
          currentChanged={load.target.changed}
          backups={load.backups}
          onClose={() => setBackupsOpen(false)}
          onRestored={(res) => void handleRestored(res)}
        />
      )}
    </div>
  );
}
