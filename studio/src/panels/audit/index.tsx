// Asset Audit panel: does every asset the records reference actually exist
// in the mod folder? Meshes (item/scene-prop `meshes`/`mesh` fields) are
// checked against the meshes inside the workspace BRF files; textures via
// the BRF summaries' unresolved material textures; sounds via the sounds
// table's sample lists against the folder's audio files. A missing mesh or
// texture is how a mod crashes in-game ("Unable to find mesh") — this panel
// says so before launch. Read-only; summaries are cached per panel.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type BrfSummary,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { EmptyState, StatStrip } from "../../components/ui";

const USER_RENDER_CAP = 6;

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
  const { workspace, openEditor, openPanel } = useStudio();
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
        notes.push("Dosya listesi üst sınıra ulaştı (100.000 öğe / 16 derinlik); denetim kısmi olabilir.");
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

      // BRF scan (all workspace BRFs — the old 200-file cap was removed in S25a;
      // the full module graph + cancelable scan lives in the Asset Atelier).
      const brfPaths = listing.entries
        .filter((e) => e.kind === "file" && e.ext === "brf")
        .map((e) => e.path);
      const toScan = brfPaths;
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

  const [kindFilter, setKindFilter] = useState<"all" | "mesh" | "texture" | "sound">("all");

  return (
    <div className="uw-panel">
      {/* Single functional toolbar */}
      <div className="uw-toolbar">
        {result && (
          <div style={{ display: "flex", gap: 4 }}>
            {(
              [
                ["all", `Tümü (${missingTotal})`],
                ["mesh", `Mesh (${result.missingMeshes.length})`],
                ["texture", `Doku (${result.missingTextures.length})`],
                ["sound", `Ses (${result.missingSounds.length})`],
              ] as const
            ).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                className={`uw-pill ${kindFilter === k ? "active" : ""}`}
                style={{ height: 24, fontSize: "var(--fs-sm)" }}
                onClick={() => setKindFilter(k)}
              >
                {lbl}
              </button>
            ))}
          </div>
        )}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          onClick={() => openPanel("assets", { title: "Varlık Atölyesi", params: { tab: "tanilama" } })}
          title="Modül referans grafiği ve tam tanılama Varlık Atölyesi > Tanılama sekmesinde"
        >
          Varlık Atölyesi'nde aç
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-primary uw-btn-sm"
          disabled={!inTauri || !workspace || running}
          onClick={() => void run()}
        >
          <RefreshCw size={12} />
          {running ? "Taranıyor..." : "Denetle"}
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Varlık denetimi masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote icon="info" title="Önce bir klasör açın." />
      ) : running && !result ? (
        <CenterNote icon="info" title="Denetim sürüyor..." body={progress ?? undefined} />
      ) : error && !result ? (
        <CenterNote icon="error" title="Denetim başarısız oldu." body={error} />
      ) : !result ? (
        <EmptyState
          title="Henüz denetlenmedi"
          description="Kayıtların başvurduğu mesh, doku ve sesleri mod klasörüyle karşılaştırır."
          action={
            <button type="button" className="uw-btn uw-btn-primary" onClick={() => void run()}>
              Denetimi Başlat
            </button>
          }
        />
      ) : (
        <>
          <StatStrip
            items={[
              {
                label: "Mesh bulundu",
                value: `${result.meshFound}/${result.meshTotal}`,
                tone: result.missingMeshes.length > 0 ? "warning" : "success",
              },
              {
                label: "Eksik doku",
                value: result.missingTextures.length,
                tone: result.missingTextures.length > 0 ? "warning" : "success",
              },
              {
                label: "Eksik ses",
                value: `${result.missingSounds.length}/${result.soundTotal}`,
                tone: result.missingSounds.length > 0 ? "error" : "success",
              },
              {
                label: "BRF tarandı",
                value: `${result.brfsScanned}/${result.brfsTotal}`,
              },
            ]}
          />

          {error && (
            <div className="uw-banner uw-banner-error" style={{ margin: "8px 12px 0", userSelect: "text" }}>
              {error}
            </div>
          )}

          {result.notes.length > 0 && (
            <div
              style={{
                padding: "6px 14px",
                borderBottom: "1px solid var(--border)",
                color: "var(--muted)",
                fontSize: "var(--fs-sm)",
              }}
            >
              {result.notes.join(" · ")}
            </div>
          )}

          <div className="uw-scroll">
            {missingTotal === 0 ? (
              <EmptyState
                title="Eksik varlık bulunamadı"
                description="Kayıtların başvurduğu tüm mesh, doku ve ses dosyaları klasörde mevcut."
              />
            ) : (
              <table className="uw-table">
                <thead>
                  <tr>
                    <th style={{ width: 90 }}>Tür</th>
                    <th style={{ width: 260 }}>Varlık Adı</th>
                    <th>Kullanıldığı Yerler</th>
                  </tr>
                </thead>
                <tbody>
                  {(kindFilter === "all" || kindFilter === "mesh") &&
                    result.missingMeshes.map((m) => (
                      <tr key={`mesh:${m.name}`}>
                        <td>
                          <span className="uw-badge uw-badge-warning">mesh</span>
                        </td>
                        <td className="mono" style={{ color: "var(--text-strong)" }}>
                          {m.name}
                        </td>
                        <td>
                          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                            {m.users.slice(0, USER_RENDER_CAP).map((u, i) => (
                              <button
                                key={`${u.kind}.${u.id}-${i}`}
                                type="button"
                                className="mono uw-btn uw-btn-sm"
                                title={`${u.file}${u.line > 0 ? `:${u.line}` : ""}`}
                                onClick={() => openUser(u)}
                              >
                                {u.kind}.{u.id}
                              </button>
                            ))}
                            {m.users.length > USER_RENDER_CAP && (
                              <span style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", alignSelf: "center" }}>
                                +{m.users.length - USER_RENDER_CAP}
                              </span>
                            )}
                          </div>
                        </td>
                      </tr>
                    ))}
                  {(kindFilter === "all" || kindFilter === "texture") &&
                    result.missingTextures.map((t) => (
                      <tr key={`tex:${t.name}`}>
                        <td>
                          <span className="uw-badge uw-badge-warning">doku</span>
                        </td>
                        <td className="mono" style={{ color: "var(--text-strong)" }}>
                          {t.name}
                        </td>
                        <td className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
                          {t.brfs.slice(0, 5).join(", ")}
                          {t.brfs.length > 5 ? ` (+${t.brfs.length - 5})` : ""}
                        </td>
                      </tr>
                    ))}
                  {(kindFilter === "all" || kindFilter === "sound") &&
                    result.missingSounds.map((s, i) => (
                      <tr key={`snd:${s.name}-${i}`}>
                        <td>
                          <span className="uw-badge uw-badge-error">ses</span>
                        </td>
                        <td className="mono" style={{ color: "var(--error)" }}>
                          {s.name}
                        </td>
                        <td className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
                          sound.{s.recordId}
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}
    </div>
  );
}
