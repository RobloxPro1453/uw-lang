// Packaging wizard: pre-publish checklist for the open mod folder
// (module.ini present, version line, build output, folder name), a version
// bump that rewrites the `version =` line in module.ini, and a zip export
// (entries under the folder name — the layout the game's Modules folder
// expects) through the `package_zip` backend command.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Check, Info, Package, X } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { useStudio } from "../../store";

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

function btnPrimaryHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--accent-hover)" : "var(--accent)";
}

const inputStyle: CSSProperties = {
  height: 28,
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 4,
  padding: "0 10px",
  color: "var(--text)",
  fontSize: 13,
  fontFamily: "inherit",
  outline: "none",
};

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

/** Rewrites (or inserts) the `version =` line, preserving quoting style. */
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

function CenterNote({ icon, title, body }: { icon: "info" | "error"; title: string; body?: string }) {
  const Icon = icon === "error" ? AlertTriangle : Info;
  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        padding: 16,
        textAlign: "center",
      }}
    >
      <Icon size={20} color={icon === "error" ? "var(--error)" : "var(--muted)"} />
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 440 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text", lineHeight: 1.5 }}>
          {body}
        </span>
      ) : null}
    </div>
  );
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
        gap: 8,
        padding: "7px 10px",
        borderBottom: "1px solid var(--border)",
      }}
    >
      {state === "ok" ? (
        <Check size={15} style={{ color: "var(--success)", flexShrink: 0 }} />
      ) : state === "bad" ? (
        <X size={15} style={{ color: "var(--error)", flexShrink: 0 }} />
      ) : (
        <Info size={15} style={{ color: "var(--muted)", flexShrink: 0 }} />
      )}
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>{label}</span>
      <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5, marginLeft: "auto", textAlign: "right" }}>
        {detail}
      </span>
    </div>
  );

  const versionDirty =
    checklist !== null && versionDraft.trim() !== "" && versionDraft.trim() !== (checklist.version ?? "");

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      <div
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
        }}
      >
        <Package size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Paketleme</span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Denetim listesini yenile"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void load()}
        >
          Yenile
        </button>
      </div>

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
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "14px 16px 20px", maxWidth: 680 }}>
          <div
            style={{
              border: "1px solid var(--border)",
              borderRadius: 6,
              background: "var(--surface)",
              overflow: "hidden",
            }}
          >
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
              checklist.hasTxtOutput
                ? "kökte mevcut"
                : "yok — zip yine de üretilebilir (kaynak paketi)",
            )}
            {checkRow("ok", "Zip kök klasörü", checklist.folderName)}
          </div>

          <h3 style={{ margin: "20px 0 8px", fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)" }}>
            Sürüm
          </h3>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <input
              value={versionDraft}
              onChange={(e) => setVersionDraft(e.target.value)}
              placeholder={checklist.version ?? "örn. 1.2.0"}
              disabled={!checklist.iniPath || busy !== null}
              className="mono"
              style={{ ...inputStyle, width: 180 }}
              spellCheck={false}
            />
            <button
              type="button"
              disabled={!checklist.iniPath || !versionDirty || busy !== null}
              title={
                !checklist.iniPath
                  ? "module.ini yok"
                  : !versionDirty
                    ? "Sürüm mevcut değerle aynı"
                    : "module.ini'ye yeni sürümü yaz"
              }
              style={{
                ...btnBase,
                opacity: !checklist.iniPath || !versionDirty || busy !== null ? 0.55 : 1,
                cursor: !checklist.iniPath || !versionDirty || busy !== null ? "default" : "pointer",
              }}
              onMouseEnter={(e) => btnHover(e, !checklist.iniPath || !versionDirty || busy !== null, true)}
              onMouseLeave={(e) => btnHover(e, !checklist.iniPath || !versionDirty || busy !== null, false)}
              onClick={() => void bumpVersion()}
            >
              {busy === "bump" ? "Yazılıyor…" : "Sürümü yaz"}
            </button>
          </div>

          <h3 style={{ margin: "20px 0 8px", fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)" }}>
            Zip paketi
          </h3>
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <input
              value={dest}
              onChange={(e) => {
                destTouchedRef.current = true;
                setDest(e.target.value);
              }}
              className="mono"
              style={{ ...inputStyle, flex: "1 1 280px", minWidth: 220 }}
              spellCheck={false}
            />
            <button
              type="button"
              disabled={busy !== null}
              style={{ ...btnBase, opacity: busy !== null ? 0.55 : 1, cursor: busy !== null ? "default" : "pointer" }}
              onMouseEnter={(e) => btnHover(e, busy !== null, true)}
              onMouseLeave={(e) => btnHover(e, busy !== null, false)}
              onClick={() => void pickDest()}
            >
              Seç…
            </button>
            <button
              type="button"
              disabled={busy !== null || !dest.trim()}
              title="Klasörü zip'e paketle (girdi klasör adıyla)"
              style={{
                ...btnBase,
                background: "var(--accent)",
                border: "1px solid var(--accent)",
                color: "#fff",
                fontWeight: 600,
                opacity: busy !== null || !dest.trim() ? 0.55 : 1,
                cursor: busy !== null || !dest.trim() ? "default" : "pointer",
              }}
              onMouseEnter={(e) => btnPrimaryHover(e, busy !== null || !dest.trim(), true)}
              onMouseLeave={(e) => btnPrimaryHover(e, busy !== null || !dest.trim(), false)}
              onClick={() => void makeZip()}
            >
              <Package size={13} />
              {busy === "zip" ? "Paketleniyor…" : "Zip üret"}
            </button>
          </div>
          <div style={{ color: "var(--faint)", fontSize: 11.5, marginTop: 8, lineHeight: 1.55 }}>
            Zip, klasörün içeriğini <span className="mono">{checklist.folderName}/</span> köküyle
            paketler; target/.git gibi araç klasörleri atlanır.
          </div>

          {actionError ? (
            <div
              style={{
                marginTop: 14,
                padding: "8px 10px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              {actionError}
            </div>
          ) : null}
          {message ? (
            <div style={{ marginTop: 14, color: "var(--success)", fontSize: 12.5, userSelect: "text" }}>
              {message}
            </div>
          ) : null}
        </div>
      )}
    </div>
  );
}
