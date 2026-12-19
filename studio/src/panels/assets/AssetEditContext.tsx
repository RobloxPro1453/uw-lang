// Editing session provider for the Asset Atelier (S25b).
//
// Holds, per opened BRF, the lossless document returned by `asset_brf_open`
// and the pending draft operations. Draft edits enter the shared S28 history
// stack as in-memory ValueCommands; saves enter it as persisted commands whose
// undo restores the pre-save backup (which itself backs up the saved bytes as
// `pre_restore`, so redo works too). Every write is conflict-checked by the
// backend with a SHA-256 fingerprint and backed up under
// `.uw-studio/backups/varlik/`.

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  api,
  type AssetBackupEntry,
  type AssetBrfDoc,
  type AssetBrfSaveReport,
  type AssetBrfValidateResult,
  type AssetTextureSaveReport,
  type BrfEditOp,
} from "../../api";
import { createValueCommand, type HistoryCommand } from "../../history";
import { useStudio } from "../../store";
import { applyOpsToDoc } from "./editModel";

export interface BrfEditSession {
  path: string;
  doc: AssetBrfDoc;
  ops: BrfEditOp[];
}

export function normKey(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

export function basenameOf(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts.length > 0 ? (parts[parts.length - 1] as string) : path;
}

export function joinWorkspace(workspace: string, relOrAbs: string): string {
  const norm = relOrAbs.replace(/\\/g, "/").trim();
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return `${ws}/${norm.replace(/^\.\//, "").replace(/^\/+/, "")}`;
}

interface AssetEditContextValue {
  workspace: string;
  sessions: Record<string, BrfEditSession>;
  ensureSession(path: string): Promise<BrfEditSession | null>;
  docFor(path: string): AssetBrfDoc | null;
  effectiveDoc(path: string): AssetBrfDoc | null;
  opsFor(path: string): BrfEditOp[];
  dirtyPaths: string[];
  dirtyCount: number;
  pushOps(path: string, ops: BrfEditOp[], label: string): Promise<boolean>;
  saveBrf(path: string): Promise<AssetBrfSaveReport | null>;
  validateBrf(path: string): Promise<AssetBrfValidateResult | null>;
  createBrf(relOrAbs: string, templatePath?: string | null): Promise<AssetBrfSaveReport | null>;
  copyBrf(sourcePath: string, destRelOrAbs: string, overwrite: boolean): Promise<AssetBrfSaveReport | null>;
  backups: AssetBackupEntry[];
  refreshBackups(): Promise<void>;
  restoreBackup(id: string): Promise<boolean>;
  saveTexture(
    path: string,
    pngDataUrl: string,
    format: string,
    expectedSha?: string | null,
  ): Promise<AssetTextureSaveReport | null>;
  busy: boolean;
  error: string | null;
  clearError(): void;
  lastReport: AssetBrfSaveReport | null;
  refreshTick: number;
  bumpRefresh(): void;
}

const Ctx = createContext<AssetEditContextValue | null>(null);

export function useAssetEdit(): AssetEditContextValue {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useAssetEdit must be used inside AssetEditProvider");
  return ctx;
}

export function useMaybeAssetEdit(): AssetEditContextValue | null {
  return useContext(Ctx);
}

export function AssetEditProvider({
  workspace,
  onRefresh,
  onNotice,
  children,
}: {
  workspace: string;
  onRefresh: () => void;
  onNotice?: (msg: string) => void;
  children: ReactNode;
}) {
  const { historyExecute, historyMarkSaved, pushConsole, setDirtyPaths } = useStudio();
  const [sessions, setSessions] = useState<Record<string, BrfEditSession>>({});
  const sessionsRef = useRef<Record<string, BrfEditSession>>({});
  const inflightRef = useRef<Map<string, Promise<BrfEditSession | null>>>(new Map());
  const [backups, setBackups] = useState<AssetBackupEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastReport, setLastReport] = useState<AssetBrfSaveReport | null>(null);
  const [refreshTick, setRefreshTick] = useState(0);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;

  const putSession = useCallback((key: string, next: BrfEditSession) => {
    sessionsRef.current = { ...sessionsRef.current, [key]: next };
    setSessions(sessionsRef.current);
  }, []);

  // Reset state when the workspace changes.
  useEffect(() => {
    sessionsRef.current = {};
    inflightRef.current.clear();
    setSessions({});
    setBackups([]);
    setLastReport(null);
    setError(null);
    setRefreshTick(0);
  }, [workspace]);

  const notice = useCallback((msg: string) => onNotice?.(msg), [onNotice]);

  const ensureSession = useCallback(
    async (path: string): Promise<BrfEditSession | null> => {
      if (!path) return null;
      const key = normKey(path);
      const existing = sessionsRef.current[key];
      if (existing) return existing;
      const pending = inflightRef.current.get(key);
      if (pending) return pending;
      const task = (async () => {
        try {
          const doc = await api.assetBrfOpen(path);
          const prev = sessionsRef.current[key];
          const session: BrfEditSession = { path, doc, ops: prev?.ops ?? [] };
          putSession(key, session);
          return session;
        } catch (e) {
          const msg = e instanceof Error ? e.message : String(e);
          setError(msg);
          return null;
        } finally {
          inflightRef.current.delete(key);
        }
      })();
      inflightRef.current.set(key, task);
      return task;
    },
    [putSession],
  );

  const docFor = useCallback((path: string): AssetBrfDoc | null => {
    const s = sessionsRef.current[normKey(path)];
    return s?.doc ?? null;
  }, []);

  const opsFor = useCallback((path: string): BrfEditOp[] => sessionsRef.current[normKey(path)]?.ops ?? [], []);

  const effectiveDocs = useMemo(() => {
    const out: Record<string, AssetBrfDoc> = {};
    const resolver = (p: string | null | undefined): AssetBrfDoc | undefined => {
      if (!p) return undefined;
      return sessionsRef.current[normKey(p)]?.doc;
    };
    for (const [key, s] of Object.entries(sessions)) {
      out[key] = s.ops.length === 0 ? s.doc : applyOpsToDoc(s.doc, s.ops, resolver);
    }
    return out;
  }, [sessions]);

  const effectiveDoc = useCallback(
    (path: string): AssetBrfDoc | null => effectiveDocs[normKey(path)] ?? null,
    [effectiveDocs],
  );

  const refreshBackups = useCallback(async () => {
    try {
      const list = await api.assetBackupsList(workspaceRef.current, "varlik");
      setBackups(Array.isArray(list) ? list : []);
    } catch (e) {
      // Backup manifest might not exist yet; only surface real errors.
      const msg = e instanceof Error ? e.message : String(e);
      if (!/manifest|bulunamad|not found|os error 2/i.test(msg)) setError(msg);
    }
  }, []);

  useEffect(() => {
    void refreshBackups();
  }, [workspace, refreshBackups]);

  const dirtyPaths = useMemo(
    () => Object.values(sessions).filter((s) => s.ops.length > 0).map((s) => s.path),
    [sessions],
  );
  const dirtyCount = dirtyPaths.length;

  useEffect(() => {
    setDirtyPaths("assets-atelier", dirtyPaths);
    return () => setDirtyPaths("assets-atelier", []);
  }, [dirtyPaths, setDirtyPaths]);

  const bumpRefresh = useCallback(() => setRefreshTick((n) => n + 1), []);

  const pushOps = useCallback(
    async (path: string, ops: BrfEditOp[], label: string): Promise<boolean> => {
      if (ops.length === 0) return false;
      setError(null);
      const session = await ensureSession(path);
      if (!session) return false;
      const key = normKey(path);
      const before = sessionsRef.current[key]?.ops ?? [];
      const after = [...before, ...ops];
      const result = await historyExecute(
        createValueCommand<BrfEditOp[]>({
          label,
          workshop: "varlik",
          before,
          after,
          apply: (next) => {
            const cur = sessionsRef.current[key];
            if (!cur) return;
            putSession(key, { ...cur, ops: next });
            setRefreshTick((n) => n + 1);
          },
          meta: { paths: [path], workshop: "varlik", ops: ops.length },
          weightBytes: Math.max(64, ops.length * 96),
        }),
      );
      if (!result.ok) {
        setError(result.error?.message ?? "Taslak işlemi uygulanamadı.");
        return false;
      }
      return true;
    },
    [ensureSession, historyExecute, putSession],
  );

  const saveBrf = useCallback(
    async (path: string): Promise<AssetBrfSaveReport | null> => {
      const session = await ensureSession(path);
      if (!session) return null;
      const key = normKey(path);
      const cur = sessionsRef.current[key];
      if (!cur || cur.ops.length === 0) {
        notice("Kaydedilecek değişiklik yok.");
        return null;
      }
      const opsToSave = [...cur.ops];
      let expectedSha = cur.doc.fingerprint.sha256;
      let lastBackupId: string | null = null;
      let reportOut: AssetBrfSaveReport | null = null;
      const ws = workspaceRef.current;
      setBusy(true);
      setError(null);
      try {
        const cmd: HistoryCommand = {
          label: `Kaydet: ${basenameOf(path)} (${opsToSave.length} işlem)`,
          workshop: "varlik",
          persists: true,
          weightBytes: Math.max(256, opsToSave.length * 160),
          meta: { paths: [path], workshop: "varlik" },
          async do() {
            const rep = await api.assetBrfSave(ws, path, expectedSha, opsToSave);
            lastBackupId = rep.backupId;
            expectedSha = rep.sha256;
            reportOut = rep;
            const doc = await api.assetBrfOpen(path);
            putSession(key, { path, doc, ops: [] });
            setLastReport(rep);
            setRefreshTick((n) => n + 1);
            pushConsole(
              `Varlık Atölyesi: kaydedildi ${rep.relPath} (${rep.bytesWritten} bayt, ${rep.opsApplied} işlem, yedek ${rep.backupId ?? "-"}, doğrulandı)`,
            );
            onRefresh();
          },
          async undo() {
            if (!lastBackupId) throw new Error("Bu kaydın yedeği bulunamadı; geri alınamadı.");
            const res = await api.assetBackupRestore(ws, lastBackupId, "varlik");
            expectedSha = res.sha256;
            const doc = await api.assetBrfOpen(path);
            putSession(key, { path, doc, ops: opsToSave });
            setRefreshTick((n) => n + 1);
            pushConsole(`Varlık Atölyesi: kayıt geri alındı ${basenameOf(path)} (önceki hâl geri yüklendi, yedek ${res.preRestoreId ?? "-"})`);
            onRefresh();
          },
        };
        const result = await historyExecute(cmd);
        if (!result.ok) {
          const msg = result.error?.message ?? "Kayıt başarısız.";
          setError(msg);
          notice(`Kayıt yapılmadı: ${msg}`);
          return null;
        }
        historyMarkSaved("Varlık Atölyesi kaydı");
        const rep = reportOut as AssetBrfSaveReport | null;
        if (rep) {
          setLastReport(rep);
          setRefreshTick((n) => n + 1);
          notice(
            `Kaydedildi ve doğrulandı: ${rep.relPath} (${rep.bytesWritten} bayt, ${rep.warningCount} uyarı, yedek ${rep.backupId ?? "-"})`,
          );
          void refreshBackups();
        }
        return rep;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        notice(`Kayıt yapılmadı: ${msg}`);
        return null;
      } finally {
        setBusy(false);
      }
    },
    [ensureSession, historyExecute, historyMarkSaved, notice, onRefresh, putSession, pushConsole, refreshBackups],
  );

  const validateBrf = useCallback(async (path: string): Promise<AssetBrfValidateResult | null> => {
    try {
      const res = await api.assetBrfValidate(path);
      pushConsole(
        `Varlık doğrulama ${basenameOf(path)}: ${res.errorCount} hata, ${res.warningCount} uyarı, ${res.infoCount} bilgi; geri okuma ${res.roundTripOk ? "tamam" : `başarısız (${res.roundTripError ?? ""})`}`,
      );
      return res;
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      return null;
    }
  }, [pushConsole]);

  const createBrf = useCallback(
    async (relOrAbs: string, templatePath?: string | null): Promise<AssetBrfSaveReport | null> => {
      const ws = workspaceRef.current;
      const abs = joinWorkspace(ws, relOrAbs);
      if (!/\.brf$/i.test(abs)) {
        setError("Yeni dosya adı .brf ile bitmeli.");
        return null;
      }
      setBusy(true);
      setError(null);
      try {
        const rep = await api.assetBrfCreate(ws, abs, templatePath ?? null);
        pushConsole(`Varlık Atölyesi: yeni BRF ${rep.relPath} (${rep.bytesWritten} bayt, doğrulandı)`);
        notice(`Yeni BRF oluşturuldu: ${rep.relPath}`);
        onRefresh();
        return rep;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        notice(`BRF oluşturulamadı: ${msg}`);
        return null;
      } finally {
        setBusy(false);
      }
    },
    [notice, onRefresh, pushConsole],
  );

  const copyBrf = useCallback(
    async (sourcePath: string, destRelOrAbs: string, overwrite: boolean): Promise<AssetBrfSaveReport | null> => {
      const ws = workspaceRef.current;
      const abs = joinWorkspace(ws, destRelOrAbs);
      setBusy(true);
      setError(null);
      try {
        let expected: string | null = null;
        if (overwrite) {
          try {
            expected = (await api.assetFileFingerprint(abs)).sha256;
          } catch {
            expected = null; // absent target: plain copy
          }
        }
        const rep = await api.assetBrfCopyFile(ws, sourcePath, abs, overwrite && expected !== null, expected);
        pushConsole(`Varlık Atölyesi: BRF kopyalandı ${basenameOf(sourcePath)} → ${rep.relPath} (${rep.bytesWritten} bayt, yedek ${rep.backupId ?? "-"})`);
        notice(`Kopyalandı: ${rep.relPath}${rep.backupId ? ` (yedek ${rep.backupId})` : ""}`);
        void refreshBackups();
        onRefresh();
        return rep;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        notice(`Kopyalanamadı: ${msg}`);
        return null;
      } finally {
        setBusy(false);
      }
    },
    [notice, onRefresh, pushConsole, refreshBackups],
  );

  const restoreBackup = useCallback(
    async (id: string): Promise<boolean> => {
      const ws = workspaceRef.current;
      setBusy(true);
      setError(null);
      try {
        const entry = backups.find((b) => b.id === id);
        const res = await api.assetBackupRestore(ws, id, "varlik");
        pushConsole(`Varlık Atölyesi: yedek geri yüklendi ${res.originalRel} (${res.bytes} bayt, yeni geri dönüş yedeği ${res.preRestoreId ?? "-"})`);
        notice(`Yedekten geri yüklendi: ${res.originalRel}`);
        // Reload any open BRF session for the restored file and clear its draft ops.
        const abs = joinWorkspace(ws, res.originalRel);
        const key = normKey(abs);
        if (sessionsRef.current[key]) {
          try {
            const doc = await api.assetBrfOpen(abs);
            putSession(key, { path: abs, doc, ops: [] });
          } catch {
            /* restored file may be a texture or non-BRF */
          }
        }
        void entry;
        await refreshBackups();
        setRefreshTick((n) => n + 1);
        onRefresh();
        return true;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        notice(`Yedek geri yüklenemedi: ${msg}`);
        return false;
      } finally {
        setBusy(false);
      }
    },
    [backups, notice, onRefresh, putSession, pushConsole, refreshBackups],
  );

  const saveTexture = useCallback(
    async (
      path: string,
      pngDataUrl: string,
      format: string,
      expectedSha?: string | null,
    ): Promise<AssetTextureSaveReport | null> => {
      const ws = workspaceRef.current;
      let expected = expectedSha ?? "";
      if (!expected) {
        try {
          expected = (await api.assetFileFingerprint(path)).sha256;
        } catch {
          expected = "";
        }
      }
      let backupId: string | null = null;
      let reportOut: AssetTextureSaveReport | null = null;
      setBusy(true);
      setError(null);
      try {
        const cmd: HistoryCommand = {
          label: `Doku kaydet: ${basenameOf(path)} (${format})`,
          workshop: "varlik",
          persists: true,
          weightBytes: Math.max(256, pngDataUrl.length),
          meta: { paths: [path], workshop: "varlik" },
          async do() {
            const rep = await api.assetTextureSave(ws, path, pngDataUrl, format, expected || null);
            backupId = rep.backupId;
            expected = rep.sha256;
            reportOut = rep;
            setRefreshTick((n) => n + 1);
            pushConsole(
              `Varlık Atölyesi: doku kaydedildi ${rep.relPath} (${rep.width}×${rep.height}, ${rep.mipCount} mip, ${rep.bytesWritten} bayt, yedek ${rep.backupId ?? "-"}, doğrulandı)`,
            );
            onRefresh();
          },
          async undo() {
            if (!backupId) throw new Error("Bu doku kaydının önceki yedeği yok; geri alınamadı.");
            const res = await api.assetBackupRestore(ws, backupId, "varlik");
            expected = res.sha256;
            setRefreshTick((n) => n + 1);
            pushConsole(`Varlık Atölyesi: doku kaydı geri alındı ${basenameOf(path)} (önceki hâl geri yüklendi)`);
            onRefresh();
          },
        };
        const result = await historyExecute(cmd);
        if (!result.ok) {
          const msg = result.error?.message ?? "Doku kaydı başarısız.";
          setError(msg);
          notice(`Doku kaydedilmedi: ${msg}`);
          return null;
        }
        historyMarkSaved("Doku kaydı");
        const rep = reportOut as AssetTextureSaveReport | null;
        if (rep) {
          setRefreshTick((n) => n + 1);
          notice(`Doku kaydedildi: ${rep.relPath} (${rep.width}×${rep.height}, ${rep.mipCount} mip, yedek ${rep.backupId ?? "-"})`);
          void refreshBackups();
        }
        return rep;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        notice(`Doku kaydedilmedi: ${msg}`);
        return null;
      } finally {
        setBusy(false);
      }
    },
    [historyExecute, historyMarkSaved, notice, onRefresh, pushConsole, refreshBackups],
  );

  const value = useMemo<AssetEditContextValue>(
    () => ({
      workspace,
      sessions,
      ensureSession,
      docFor,
      effectiveDoc,
      opsFor,
      dirtyPaths,
      dirtyCount,
      pushOps,
      saveBrf,
      validateBrf,
      createBrf,
      copyBrf,
      backups,
      refreshBackups,
      restoreBackup,
      saveTexture,
      busy,
      error,
      clearError: () => setError(null),
      lastReport,
      refreshTick,
      bumpRefresh,
    }),
    [
      workspace,
      sessions,
      ensureSession,
      docFor,
      effectiveDoc,
      opsFor,
      dirtyPaths,
      dirtyCount,
      pushOps,
      saveBrf,
      validateBrf,
      createBrf,
      copyBrf,
      backups,
      refreshBackups,
      restoreBackup,
      saveTexture,
      busy,
      error,
      lastReport,
      refreshTick,
      bumpRefresh,
    ],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
