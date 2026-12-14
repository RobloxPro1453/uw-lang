// Asset Audit panel: does every asset the records reference actually exist
// in the mod folder? Meshes (item/scene-prop `meshes`/`mesh` fields) are
// checked against the meshes inside the workspace BRF files; textures via
// the BRF summaries' unresolved material textures; sounds via the sounds
// table's sample lists against the folder's audio files. A missing mesh or
// texture is how a mod crashes in-game ("Unable to find mesh") — this panel
// says so before launch. Read-only; summaries are cached per panel.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { ClipboardCheck, RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type BrfSummary,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";

const BRF_SCAN_CAP = 200;
const USER_RENDER_CAP = 6;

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

interface UserRef {
  kind: string;
  id: string;
  file: string;
  line: number;
}

interface AuditResult {
  meshTotal: number;
  meshFound: number;
  missingMeshes: Array<{ name: string; users: UserRef[] }>;
  missingTextures: Array<{ name: string; brfs: string[] }>;
  soundTotal: number;
  missingSounds: Array<{ name: string; recordId: string }>;
  brfsScanned: number;
  brfsTotal: number;
  notes: string[];
}

/** First-string elements of a meshes list value (`[[name, scale], …]`). */
function meshNamesOfRecord(record: TableRecord): string[] {
  const names: string[] = [];
  for (const field of record.fields) {
    if (field.name !== "meshes" && field.name !== "mesh") continue;
    const walk = (v: unknown): void => {
      if (Array.isArray(v)) {
        if (v.length > 0 && typeof v[0] === "string") names.push(v[0]);
        else for (const el of v) walk(el);
      } else if (v !== null && typeof v === "object") {
        const list = (v as { list?: unknown }).list;
        if (Array.isArray(list)) walk(list);
      } else if (typeof v === "string") {
        names.push(v);
      }
    };
    walk(field.value);
    if (names.length === 0 && field.text.trim()) {
      for (const token of field.text.replace(/^\[/, "").replace(/\]$/, "").split(",")) {
        const first = token.trim().split(/\s+/)[0]?.replace(/^[[("]+/, "").replace(/[\])"]+$/, "");
        if (first) names.push(first);
      }
    }
  }
  return names;
}

/** Sample file names of a sound record (`field_3` list of texts). */
function soundSamplesOf(record: TableRecord): string[] {
  const field = record.fields.find((f) => f.name === "field_3");
  if (!field) return [];
  const out: string[] = [];
  const walk = (v: unknown): void => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) for (const el of v) walk(el);
    else if (v !== null && typeof v === "object") {
      const list = (v as { list?: unknown }).list;
      if (Array.isArray(list)) walk(list);
    }
  };
  walk(field.value);
  if (out.length === 0 && field.text.trim()) {
    for (const token of field.text.replace(/^\[/, "").replace(/\]$/, "").split(",")) {
      const name = token.trim().replace(/["[\]()]/g, "");
      if (name) out.push(name);
    }
  }
  return out;
}


export default function AuditPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor } = useStudio();
  const [result, setResult] = useState<AuditResult | null>(null);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<string | null>(null);
  const runRef = useRef(0);
  const summariesRef = useRef<Map<string, BrfSummary>>(new Map());

  const run = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const runId = ++runRef.current;
    const stale = () => runRef.current !== runId;
    setRunning(true);
    setError(null);
    try {
      setProgress("Kayıtlar okunuyor…");
      const [records, listing] = await Promise.all([
        api.tableProjectRecords(workspace),
        api.listFiles(workspace),
      ]);
      if (stale()) return;
      const notes: string[] = [];
      if (records.truncated) {
        notes.push("Kayıt taraması üst sınıra ulaştı; denetim kısmi olabilir.");
      }
      if (listing.truncated) {
        notes.push("Dosya listesi üst sınıra ulaştı (4000 öğe); denetim kısmi olabilir.");
      }
      const data: TableProjectRecordsResult = records;

      // Mesh references from every record's meshes/mesh fields.
      const meshUsers = new Map<string, UserRef[]>();
      for (const tableRecords of Object.values(data.tables)) {
        for (const record of tableRecords) {
          for (const name of meshNamesOfRecord(record)) {
            const users = meshUsers.get(name) ?? [];
            users.push({
              kind: record.kind,
              id: record.id,
              file: record.file,
              line: record.line,
            });
            meshUsers.set(name, users);
          }
        }
      }

      // BRF scan (cached summaries; sequential with progress).
      const brfPaths = listing.entries
        .filter((e) => e.kind === "file" && e.ext === "brf")
        .map((e) => e.path);
      const toScan = brfPaths.slice(0, BRF_SCAN_CAP);
      if (brfPaths.length > BRF_SCAN_CAP) {
        notes.push(`BRF taraması ilk ${BRF_SCAN_CAP} dosyayla sınırlı (${brfPaths.length} BRF var).`);
      }
      const foundMeshes = new Set<string>();
      const missingTextureMap = new Map<string, Set<string>>();
      let scanned = 0;
      for (const path of toScan) {
        if (stale()) return;
        let summary = summariesRef.current.get(path);
        if (!summary) {
          try {
            summary = await api.parseBrfSummary(path);
            summariesRef.current.set(path, summary);
          } catch {
            scanned += 1;
            continue;
          }
        }
        scanned += 1;
        setProgress(`BRF taranıyor: ${scanned}/${toScan.length}`);
        for (const mesh of summary.meshes) {
          foundMeshes.add(mesh.name);
          if (mesh.textureName && !mesh.texturePath) {
            const brfs = missingTextureMap.get(mesh.textureName) ?? new Set<string>();
            brfs.add(summary.fileName);
            missingTextureMap.set(mesh.textureName, brfs);
          }
        }
      }
      if (stale()) return;

      const missingMeshes: AuditResult["missingMeshes"] = [];
      let meshFound = 0;
      for (const [name, users] of meshUsers) {
        if (foundMeshes.has(name)) meshFound += 1;
        else missingMeshes.push({ name, users });
      }
      missingMeshes.sort((a, b) => a.name.localeCompare(b.name));

      // Sounds: sample names vs folder basenames (with or without extension).
      const basenames = new Set(
        listing.entries.filter((e) => e.kind === "file").map((e) => e.name.toLowerCase()),
      );
      const soundRecords = data.tables.sounds ?? [];
      const missingSounds: AuditResult["missingSounds"] = [];
      let soundTotal = 0;
      for (const record of soundRecords) {
        for (const sample of soundSamplesOf(record)) {
          soundTotal += 1;
          const base = sample.split(/[\\/]/).pop()?.toLowerCase() ?? sample.toLowerCase();
          const hasExt = /\.[a-z0-9]+$/i.test(base);
          const present =
            basenames.has(base) ||
            (!hasExt &&
              (basenames.has(`${base}.ogg`) ||
                basenames.has(`${base}.wav`) ||
                basenames.has(`${base}.mp3`)));
          if (!present) missingSounds.push({ name: sample, recordId: record.id });
        }
      }

      setResult({
        meshTotal: meshUsers.size,
        meshFound,
        missingMeshes,
        missingTextures: [...missingTextureMap.entries()]
          .map(([name, brfs]) => ({ name, brfs: [...brfs].sort() }))
          .sort((a, b) => a.name.localeCompare(b.name)),
        soundTotal,
        missingSounds,
        brfsScanned: scanned,
        brfsTotal: brfPaths.length,
        notes,
      });
      setProgress(null);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
      setProgress(null);
    } finally {
      if (!stale()) setRunning(false);
    }
  }, [workspace]);

  useEffect(() => {
    void run();
    return () => {
      runRef.current += 1;
    };
  }, [run]);

  const openUser = (u: UserRef) => {
    if (!workspace || !u.file) return;
    const norm = u.file.replace(/\\/g, "/");
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    const full = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/") ? norm : `${ws}/${norm}`;
    openEditor(full, u.line > 0 ? u.line : undefined);
  };

  const missingTotal = result
    ? result.missingMeshes.length + result.missingTextures.length + result.missingSounds.length
    : 0;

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
      {/* Header */}
      <div className="uw-toolbar">
        <ClipboardCheck size={14} color="var(--muted)" />
        <span className="uw-toolbar-title">Varlık Denetimi</span>
        {result && !running ? (
          <span className="mono" style={{ color: missingTotal > 0 ? "var(--warning)" : "var(--success)", fontSize: 11.5 }}>
            {missingTotal > 0 ? `${missingTotal} eksik` : "eksik yok"}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || running}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Varlık referanslarını yeniden denetle"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || running ? 0.55 : 1,
            cursor: !inTauri || !workspace || running ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || running, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || running, false)}
          onClick={() => void run()}
        >
          <RefreshCw size={13} />
          Denetle
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda denetim çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Denetim, açık projenin kayıt referanslarını mod klasöründeki dosyalarla karşılaştırır."
        />
      ) : running && !result ? (
        <CenterNote icon="info" title="Denetim sürüyor…" body={progress ?? "uw kayıtları okunuyor."} />
      ) : error && !result ? (
        <CenterNote icon="error" title="Denetim başarısız oldu." body={error} />
      ) : !result ? (
        <CenterNote icon="info" title="Henüz denetlenmedi." body="Yukarıdaki Denetle düğmesiyle başlatın." />
      ) : (
        <div className="uw-scroll" style={{ padding: "18px 22px 28px" }}>
          <div style={{ maxWidth: 960, margin: "0 auto", display: "flex", flexDirection: "column", gap: 16 }}>
            {running && progress ? (
              <div className="uw-banner uw-banner-info">{progress}…</div>
            ) : null}
            {error ? (
              <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                Yenileme başarısız oldu (önceki sonuç gösteriliyor): {error}
              </div>
            ) : null}

            {/* 4 Stat Summary Cards */}
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: 10 }}>
              <div className="uw-stat">
                <div className="uw-stat-value" style={{ color: result.missingMeshes.length > 0 ? "var(--warning)" : "var(--success)" }}>
                  {result.meshFound}/{result.meshTotal}
                </div>
                <div className="uw-stat-label">Mesh Bulundu</div>
              </div>
              <div className="uw-stat">
                <div className="uw-stat-value" style={{ color: result.missingTextures.length > 0 ? "var(--warning)" : "var(--success)" }}>
                  {result.missingTextures.length}
                </div>
                <div className="uw-stat-label">Eksik Doku</div>
              </div>
              <div className="uw-stat">
                <div className="uw-stat-value" style={{ color: result.missingSounds.length > 0 ? "var(--warning)" : "var(--success)" }}>
                  {result.missingSounds.length}
                </div>
                <div className="uw-stat-label">Eksik Ses ({result.soundTotal} örnek)</div>
              </div>
              <div className="uw-stat">
                <div className="uw-stat-value">{result.brfsScanned}/{result.brfsTotal}</div>
                <div className="uw-stat-label">BRF Tarandı</div>
              </div>
            </div>

            {result.notes.length > 0 && (
              <div className="uw-banner" style={{ flexDirection: "column", alignItems: "flex-start", gap: 3, color: "var(--muted)", fontSize: 12 }}>
                {result.notes.map((note) => (
                  <div key={note}>{note}</div>
                ))}
              </div>
            )}

            {missingTotal === 0 ? (
              <div className="uw-card" style={{ color: "var(--success)", fontSize: 13, display: "flex", alignItems: "center", gap: 10 }}>
                <ClipboardCheck size={18} />
                Eksik varlık bulunamadı — kayıtların başvurduğu mesh, doku ve sesler klasörde mevcut.
              </div>
            ) : null}

            {result.missingMeshes.length > 0 ? (
              <section className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
                <div style={{ padding: "11px 14px", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                  <span className="uw-section-title" style={{ margin: 0 }}>
                    Klasörde Bulunmayan Mesh'ler ({result.missingMeshes.length})
                  </span>
                  <span style={{ fontSize: 11, color: "var(--faint)" }}>Native taban mesh'leri oyun klasöründen yüklenir</span>
                </div>
                <div style={{ padding: "4px 14px 10px" }}>
                  {result.missingMeshes.map((m) => (
                    <div key={m.name} style={{ padding: "7px 0", borderBottom: "1px solid var(--border)" }}>
                      <span className="mono" style={{ color: "var(--warning)", fontSize: 12.5, fontWeight: 500 }}>
                        {m.name}
                      </span>
                      <div style={{ marginTop: 4, display: "flex", flexWrap: "wrap", gap: 5 }}>
                        {m.users.slice(0, USER_RENDER_CAP).map((u, i) => (
                          <button
                            key={`${u.kind}.${u.id}-${i}`}
                            type="button"
                            className="mono uw-btn uw-btn-sm"
                            title={`${u.kind}.${u.id} — ${u.file}${u.line > 0 ? `:${u.line}` : ""}`}
                            onClick={() => openUser(u)}
                          >
                            {u.kind}.{u.id}
                          </button>
                        ))}
                        {m.users.length > USER_RENDER_CAP ? (
                          <span style={{ color: "var(--faint)", fontSize: 11.5, alignSelf: "center" }}>
                            +{m.users.length - USER_RENDER_CAP} kayıt daha
                          </span>
                        ) : null}
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            ) : null}

            {result.missingTextures.length > 0 ? (
              <section className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
                <div style={{ padding: "11px 14px", borderBottom: "1px solid var(--border)" }}>
                  <span className="uw-section-title" style={{ margin: 0 }}>
                    Çözülemeyen Dokular ({result.missingTextures.length})
                  </span>
                </div>
                <div style={{ padding: "4px 14px 10px" }}>
                  {result.missingTextures.map((t) => (
                    <div key={t.name} style={{ padding: "6px 0", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "baseline", gap: 10, flexWrap: "wrap" }}>
                      <span className="mono" style={{ color: "var(--warning)", fontSize: 12.5 }}>{t.name}</span>
                      <span style={{ color: "var(--muted)", fontSize: 11.5 }}>
                        {t.brfs.slice(0, 4).join(", ")}
                        {t.brfs.length > 4 ? ` (+${t.brfs.length - 4})` : ""}
                      </span>
                    </div>
                  ))}
                </div>
              </section>
            ) : null}

            {result.missingSounds.length > 0 ? (
              <section className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
                <div style={{ padding: "11px 14px", borderBottom: "1px solid var(--border)" }}>
                  <span className="uw-section-title" style={{ margin: 0 }}>
                    Eksik Ses Örnekleri ({result.missingSounds.length})
                  </span>
                </div>
                <div style={{ padding: "4px 14px 10px" }}>
                  {result.missingSounds.map((s, i) => (
                    <div key={`${s.name}-${i}`} style={{ padding: "6px 0", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "baseline", gap: 10 }}>
                      <span className="mono" style={{ color: "var(--error)", fontSize: 12.5 }}>{s.name}</span>
                      <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>sound.{s.recordId}</span>
                    </div>
                  ))}
                </div>
              </section>
            ) : null}
          </div>
        </div>
      )}
    </div>
  );
}
