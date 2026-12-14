// Packaging wizard: pre-publish checklist for the open mod folder,
// version editor for module.ini, and zip export — composed with UW Studio UI engine.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, FolderOpen, Info, Package, RefreshCw, X } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { Badge, PanelShell, PanelToolbar, StatTile } from "../../components/ui";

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
  const { workspace, pushConsole } = useStudio();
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
      const updated = withVersion(checklist.iniText, next);
      await api.writeTextFile(checklist.iniPath, updated);
      pushConsole(`✔ module.ini sürümü güncellendi: ${next}`);
      setMessage(`Sürüm yazıldı: ${next}`);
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
        padding: "10px 14px",
        borderBottom: "1px solid var(--border)",
      }}
    >
      <span
        style={{
          width: 22,
          height: 22,
          borderRadius: 6,
          display: "grid",
          placeItems: "center",
          flexShrink: 0,
          background:
            state === "ok"
              ? "var(--success-soft)"
              : state === "bad"
                ? "var(--error-soft)"
                : "var(--badge-bg)",
          color:
            state === "ok"
              ? "var(--success)"
              : state === "bad"
                ? "var(--error)"
                : "var(--muted)",
        }}
      >
        {state === "ok" ? <Check size={13} /> : state === "bad" ? <X size={13} /> : <Info size={13} />}
      </span>
      <span style={{ color: "var(--text-strong)", fontSize: 12.5, fontWeight: 500 }}>{label}</span>
      <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5, marginLeft: "auto", textAlign: "right" }}>
        {detail}
      </span>
    </div>
  );

  const versionDirty =
    checklist !== null && versionDraft.trim() !== "" && versionDraft.trim() !== (checklist.version ?? "");

  return (
    <PanelShell>
      <PanelToolbar
        icon={<Package size={14} />}
        title="Paketleme"
        meta={checklist ? <Badge>{checklist.folderName}/</Badge> : undefined}
        actions={
          <button
            type="button"
            className="uw-btn"
            disabled={!inTauri || !workspace || loading}
            onClick={() => void load()}
          >
            <RefreshCw size={12} />
            Yenile
          </button>
        }
      />

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda paketleme çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Paketleme, açık mod klasörünü yayın için hazırlar: module.ini denetimi, sürüm, zip."
        />
      ) : loading && !checklist ? (
        <CenterNote icon="info" title="Denetim listesi hazırlanıyor…" />
      ) : error && !checklist ? (
        <CenterNote icon="error" title="Denetim listesi okunamadı." body={error} />
      ) : !checklist ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <div className="uw-scroll" style={{ padding: "20px 24px 32px" }}>
          <div style={{ maxWidth: 760, margin: "0 auto", display: "flex", flexDirection: "column", gap: 16 }}>
            {/* Top summary tiles */}
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))", gap: 10 }}>
              <StatTile
                value={checklist.iniPath ? "Hazır" : "Eksik"}
                label="module.ini"
                tone={checklist.iniPath ? "success" : "error"}
              />
              <StatTile
                value={checklist.version ?? "—"}
                label="Sürüm"
                tone={checklist.version ? "accent" : undefined}
              />
              <StatTile
                value={checklist.hasTxtOutput ? "Var" : "Kaynak"}
                label="Derleme Çıktısı"
                tone={checklist.hasTxtOutput ? "success" : "warning"}
              />
              <StatTile value={checklist.folderName} label="Zip Kökü" />
            </div>

            {/* Pre-publish checklist card */}
            <div className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
              <div style={{ padding: "12px 14px", borderBottom: "1px solid var(--border)" }}>
                <div className="uw-section-title" style={{ margin: 0 }}>Yayın Kontrol Listesi</div>
              </div>
              {checkRow(
                checklist.iniPath ? "ok" : "bad",
                "module.ini",
                checklist.iniPath ? "kökte mevcut" : "yok — oyun modu tanıyamaz",
              )}
              {checkRow(
                checklist.version ? "ok" : checklist.iniPath ? "info" : "bad",
                "Sürüm satırı",
                checklist.version ?? (checklist.iniPath ? "yok (aşağıdan yazılabilir)" : "—"),
              )}
              {checkRow(
                checklist.hasTxtOutput ? "ok" : "info",
                "Derleme çıktısı (.txt)",
                checklist.hasTxtOutput ? "kökte mevcut" : "yok — kaynak paketi olarak zip üretilebilir",
              )}
              {checkRow("ok", "Zip kök klasörü", `${checklist.folderName}/`)}
            </div>

            {/* Version card */}
            <div className="uw-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              <div className="uw-section-title" style={{ margin: 0 }}>Sürüm Numarası</div>
              <div style={{ fontSize: 12, color: "var(--muted)" }}>
                <span className="mono">module.ini</span> içindeki sürüm satırını günceller.
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                <input
                  className="uw-input mono"
                  value={versionDraft}
                  onChange={(e) => setVersionDraft(e.target.value)}
                  placeholder={checklist.version ?? "örn. 1.2.0"}
                  disabled={!checklist.iniPath || busy !== null}
                  style={{ width: 200 }}
                  spellCheck={false}
                />
                <button
                  type="button"
                  className="uw-btn"
                  disabled={!checklist.iniPath || !versionDirty || busy !== null}
                  onClick={() => void bumpVersion()}
                >
                  {busy === "bump" ? "Yazılıyor…" : "Sürümü Yaz"}
                </button>
              </div>
            </div>

            {/* Zip export card */}
            <div className="uw-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              <div className="uw-section-title" style={{ margin: 0 }}>Zip Paketi Üret</div>
              <div style={{ fontSize: 12, color: "var(--muted)" }}>
                Klasör içeriğini <span className="mono">{checklist.folderName}/</span> köküyle paketler;{" "}
                <span className="mono">target/</span> ve <span className="mono">.git/</span> otomatik atlanır.
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                <input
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
                  Seç…
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary"
                  disabled={busy !== null || !dest.trim()}
                  onClick={() => void makeZip()}
                >
                  <Package size={13} />
                  {busy === "zip" ? "Paketleniyor…" : "Zip Üret"}
                </button>
              </div>
            </div>

            {actionError && (
              <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                {actionError}
              </div>
            )}
            {message && (
              <div
                className="uw-banner"
                style={{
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
      )}
    </PanelShell>
  );
}
