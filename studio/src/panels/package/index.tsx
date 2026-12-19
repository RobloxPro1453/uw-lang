// Packaging wizard: pre-publish checklist for the open mod folder,
// version editor for module.ini, and zip export — composed with UW Studio UI engine.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, FolderOpen, Info, Package, RefreshCw, X } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { createSingleFileEditCommand } from "../../history";
import { studioFileIO } from "../../historyRuntime";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";

interface Checklist {
  iniPath: string | null;
  iniText: string | null;
  version: string | null;
  hasTxtOutput: boolean;
  folderName: string;
}

function parseVersion(iniText: string): string | null {
  for (const line of iniText.split(/\r?\n/)) {
    const m = line.match(/^\s*version\s*=\s*"?([^"\n]*?)"?\s*$/);
    if (m) return (m[1] ?? "").trim() || null;
  }
  return null;
}

function withVersion(iniText: string, version: string): string {
  const lines = iniText.split(/\r?\n/);
  const quoted = `"${version}"`;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] as string;
    if (/^\s*version\s*=/.test(line)) {
      const indent = line.match(/^\s*/)?.[0] ?? "";
      lines[i] = line.includes('"') ? `${indent}version = ${quoted}` : `${indent}version = ${version}`;
      return lines.join("\n");
    }
  }
  const moduleAt = lines.findIndex((l) => l.trim() === "[module]");
  const insertAt = moduleAt >= 0 ? moduleAt + 1 : lines.length;
  lines.splice(insertAt, 0, `version = ${quoted}`);
  return lines.join("\n");
}

export default function PackagePanel(_props: IDockviewPanelProps) {
  const {
    workspace,
    pushConsole,
    history,
    historyState,
    historyExecute,
    historyUndo,
    historyRedo,
  } = useStudio();
  const [checklist, setChecklist] = useState<Checklist | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [versionDraft, setVersionDraft] = useState("");
  const [dest, setDest] = useState("");
  const [busy, setBusy] = useState<"bump" | "zip" | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const destTouchedRef = useRef(false);
  const runRef = useRef(0);

  const defaultDest = useCallback((ws: string): string => {
    const norm = ws.replace(/[\\/]+$/, "");
    const cut = Math.max(norm.lastIndexOf("/"), norm.lastIndexOf("\\"));
    const base = cut >= 0 ? norm.slice(cut + 1) : norm;
    const parent = cut >= 0 ? norm.slice(0, cut) : "";
    return parent ? `${parent}/${base}.zip` : `${base}.zip`;
  }, []);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    try {
      const listing = await api.listFiles(workspace);
      if (stale()) return;
      const normWs = workspace.replace(/[\\/]+$/, "");
      const folderName = normWs.split(/[\\/]/).filter(Boolean).pop() ?? "module";
      const iniEntry = listing.entries.find(
        (e) => e.kind === "file" && e.name.toLowerCase() === "module.ini" && !e.rel.includes("/"),
      );
      let iniText: string | null = null;
      if (iniEntry) {
        try {
          iniText = await api.readTextFile(iniEntry.path);
        } catch {
          iniText = null;
        }
      }
      if (stale()) return;
      const version = iniText !== null ? parseVersion(iniText) : null;
      const hasTxtOutput = listing.entries.some(
        (e) => e.kind === "file" && e.ext === "txt" && !e.rel.includes("/"),
      );
      setChecklist({
        iniPath: iniEntry ? iniEntry.path : null,
        iniText,
        version,
        hasTxtOutput,
        folderName,
      });
      setVersionDraft(version ?? "");
      if (!destTouchedRef.current) setDest(defaultDest(workspace));
      setError(null);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace, defaultDest]);

  useEffect(() => {
    void load();
  }, [load]);

  // Shared history post-change hook (S28): undo/redo of a package step writes
  // module.ini atomically, so refresh the checklist from disk to show the
  // version that is now actually stored.
  useEffect(() => {
    return history.subscribe((event) => {
      if (event.workshop !== "package") return;
      if (event.type === "error" && event.error) {
        setActionError(event.error.message);
        setMessage(null);
        return;
      }
      if (event.type !== "undo" && event.type !== "redo") return;
      setActionError(null);
      setMessage(
        event.type === "undo"
          ? `Geri alındı: ${event.label ?? "sürüm değişikliği"}`
          : `Yinelendi: ${event.label ?? "sürüm değişikliği"}`,
      );
      void load();
    });
  }, [history, load]);

  const bumpVersion = async () => {
    if (!checklist?.iniPath || checklist.iniText === null || busy) return;
    const next = versionDraft.trim();
    if (!next) {
      setActionError("Sürüm boş olamaz.");
      return;
    }
    setBusy("bump");
    setActionError(null);
    setMessage(null);
    try {
      // Read the current file right before building the reversible step: the
      // step verifies this exact content again before its atomic write, so an
      // external edit made after load is never overwritten.
      const before = await api.readTextFile(checklist.iniPath);
      const updated = withVersion(before, next);
      if (updated === before) {
        setMessage(`Sürüm zaten ${next}: yazılacak değişiklik yok.`);
        return;
      }
      const previousVersion = parseVersion(before) ?? "—";
      const res = await historyExecute(
        createSingleFileEditCommand(studioFileIO, {
          label: `module.ini sürümü: ${previousVersion} → ${next}`,
          workshop: "package",
          path: checklist.iniPath,
          before,
          after: updated,
        }),
      );
      if (!res.ok) {
        setActionError(res.error?.message ?? "Sürüm yazılamadı.");
        return;
      }
      pushConsole(`✔ module.ini sürümü güncellendi: ${next}`);
      setMessage(`Sürüm yazıldı: ${next} (Ctrl+Z ile geri alabilirsiniz)`);
      await load();
    } catch (e: unknown) {
      setActionError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const pickDest = async () => {
    if (!workspace) return;
    const picked = await dialogs.saveFile(
      "Paket zip'i nereye yazılsın?",
      dest || defaultDest(workspace),
    );
    if (picked) {
      destTouchedRef.current = true;
      setDest(picked);
    }
  };

  const makeZip = async () => {
    if (!workspace || busy) return;
    const target = dest.trim();
    if (!target) {
      setActionError("Önce zip hedefini seçin.");
      return;
    }
    setBusy("zip");
    setActionError(null);
    setMessage(null);
    try {
      const written = await api.packageZip(workspace, target);
      pushConsole(`✔ Paket üretildi: ${written}`);
      setMessage(`Paket hazır: ${written}`);
    } catch (e: unknown) {
      setActionError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const checkRow = (state: "ok" | "bad" | "info", label: string, detail: string) => (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 10,
        padding: "9px 14px",
        borderBottom: "1px solid var(--border)",
      }}
    >
      <span
        style={{
          color:
            state === "ok"
              ? "var(--success)"
              : state === "bad"
                ? "var(--error)"
                : "var(--muted)",
          display: "inline-flex",
          flexShrink: 0,
        }}
      >
        {state === "ok" ? <Check size={14} /> : state === "bad" ? <X size={14} /> : <Info size={14} />}
      </span>
      <div style={{ minWidth: 0, flex: 1 }}>
        <div style={{ color: "var(--text-strong)", fontSize: "var(--fs-md)", fontWeight: 500 }}>{label}</div>
        <div className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 1 }}>
          {detail}
        </div>
      </div>
    </div>
  );

  const versionDirty =
    checklist !== null && versionDraft.trim() !== "" && versionDraft.trim() !== (checklist.version ?? "");

  return (
    <div className="uw-panel">
      {/* Single functional toolbar */}
      <div className="uw-toolbar">
        {checklist && (
          <span className="mono uw-toolbar-meta">
            {checklist.folderName}/ {checklist.version ? `· v${checklist.version}` : ""}
          </span>
        )}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!inTauri || !workspace || loading}
          onClick={() => void load()}
        >
          <RefreshCw size={12} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Paketleme masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote icon="info" title="Önce bir klasör açın." />
      ) : loading && !checklist ? (
        <CenterNote icon="info" title="Kontrol listesi hazırlanıyor..." />
      ) : error && !checklist ? (
        <CenterNote icon="error" title="Kontrol listesi okunamadı." body={error} />
      ) : !checklist ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <div className="uw-split">
          {/* Left: flat checklist sidebar */}
          <div className="uw-pane-list" style={{ width: 290 }}>
            <div style={{ padding: "8px 14px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--muted)" }}>
              Yayın Kontrolü
            </div>
            <div className="uw-scroll">
              {checkRow(
                checklist.iniPath ? "ok" : "bad",
                "module.ini",
                checklist.iniPath ? "kökte mevcut" : "eksik (oyun modu tanımaz)",
              )}
              {checkRow(
                checklist.version ? "ok" : checklist.iniPath ? "info" : "bad",
                "Sürüm satırı",
                checklist.version ?? (checklist.iniPath ? "tanımlı değil" : "-"),
              )}
              {checkRow(
                checklist.hasTxtOutput ? "ok" : "info",
                "Derleme çıktısı (.txt)",
                checklist.hasTxtOutput ? "kökte mevcut" : "yok (kaynak paketi)",
              )}
              {checkRow("ok", "Zip kök klasörü", `${checklist.folderName}/`)}
            </div>
          </div>

          {/* Right: flat form sections separated by hairlines (no SaaS cards) */}
          <div className="uw-pane-detail uw-scroll">
            <div style={{ padding: "18px 22px", borderBottom: "1px solid var(--border)", maxWidth: 640 }}>
              <label
                htmlFor="pkg-version"
                style={{ display: "block", fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", marginBottom: 4 }}
              >
                Mod Sürümü
              </label>
              <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", marginBottom: 10 }}>
                <span className="mono">module.ini</span> dosyasındaki sürüm satırını günceller.
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                <input
                  id="pkg-version"
                  className="uw-input mono"
                  value={versionDraft}
                  onChange={(e) => setVersionDraft(e.target.value)}
                  placeholder={checklist.version ?? "1.0.0"}
                  disabled={!checklist.iniPath || busy !== null}
                  style={{ width: 180 }}
                  spellCheck={false}
                />
                <button
                  type="button"
                  className="uw-btn"
                  disabled={!checklist.iniPath || !versionDirty || busy !== null}
                  onClick={() => void bumpVersion()}
                >
                  {busy === "bump" ? "Yazılıyor..." : "Sürümü Yaz"}
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={!historyState.canUndo || historyState.busy || busy !== null}
                  title={
                    historyState.canUndo
                      ? `Geri al: ${historyState.undoLabel ?? ""}`
                      : "Geri alınacak adım yok"
                  }
                  onClick={() => void historyUndo()}
                >
                  Geri Al
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={!historyState.canRedo || historyState.busy || busy !== null}
                  title={
                    historyState.canRedo
                      ? `Yinele: ${historyState.redoLabel ?? ""}`
                      : "Yinelenebilecek adım yok"
                  }
                  onClick={() => void historyRedo()}
                >
                  Yinele
                </button>
              </div>
            </div>

            <div style={{ padding: "18px 22px", maxWidth: 640 }}>
              <label
                htmlFor="pkg-dest"
                style={{ display: "block", fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", marginBottom: 4 }}
              >
                Zip Çıktı Yolu
              </label>
              <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", marginBottom: 10 }}>
                Klasör içeriğini <span className="mono">{checklist.folderName}/</span> altında paketler (<span className="mono">target/</span> ve <span className="mono">.git/</span> hariç).
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                <input
                  id="pkg-dest"
                  className="uw-input mono"
                  value={dest}
                  onChange={(e) => {
                    destTouchedRef.current = true;
                    setDest(e.target.value);
                  }}
                  style={{ flex: "1 1 280px", minWidth: 220 }}
                  spellCheck={false}
                />
                <button
                  type="button"
                  className="uw-btn"
                  disabled={busy !== null}
                  onClick={() => void pickDest()}
                >
                  <FolderOpen size={13} />
                  Seç...
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary"
                  disabled={busy !== null || !dest.trim()}
                  onClick={() => void makeZip()}
                >
                  <Package size={13} />
                  {busy === "zip" ? "Paketleniyor..." : "Zip Üret"}
                </button>
              </div>

              {actionError && (
                <div className="uw-banner uw-banner-error" style={{ marginTop: 12, userSelect: "text" }}>
                  {actionError}
                </div>
              )}
              {message && (
                <div
                  className="uw-banner"
                  style={{
                    marginTop: 12,
                    background: "var(--success-soft)",
                    borderColor: "rgba(63, 185, 80, 0.28)",
                    color: "var(--success)",
                    userSelect: "text",
                  }}
                >
                  {message}
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
