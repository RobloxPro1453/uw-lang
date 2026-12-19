// "Ses" tab of the S25a Asset Atelier (read-only): sound/music files with
// their table-record links. In-app playback, waveform and WAV export are P1
// (Dalga 3): no audio dependency was added in this task (only MIT/Apache
// decoders are allowed; Symphonia MPL-2.0 is not taken).

import { useEffect, useMemo, useState } from "react";
import { ExternalLink, Music, Play, Search } from "lucide-react";
import { Btn, LoadMore, ReadOnlyNote, usePager } from "./uiBits";
import type { AssetGraph, AssetNode } from "./types";

const LIST_PAGE = 80;
const PLAYER_REASON =
  "Tasarımda kapalı: uygulama içi oynatıcı, dalga formu ve WAV dışa aktarma P1 (Dalga 3). Çözücüler yalnız MIT/Apache lisanslı olabilir; Symphonia MPL-2.0 alınmaz.";

export default function TabAudio({
  graph,
  selectedNode,
  onSelectNode,
  onOpenExternal,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  onSelectNode: (id: string) => void;
  onOpenExternal: (path: string) => void;
}) {
  const audioNodes = useMemo(
    () =>
      graph.nodes
        .filter((n) => n.kind === "audioFile")
        .slice()
        .sort((a, b) => a.scope.localeCompare(b.scope)),
    [graph],
  );
  const [search, setSearch] = useState("");
  const [kindFilter, setKindFilter] = useState<"all" | "sound" | "music">("all");
  const filtered = useMemo(() => {
    const q = search.trim().toLocaleLowerCase("tr");
    return audioNodes.filter((n) => {
      if (kindFilter !== "all" && n.extra.audioKind !== kindFilter) return false;
      if (!q) return true;
      return `${n.scope} ${n.name} ${n.detail}`.toLocaleLowerCase("tr").includes(q);
    });
  }, [audioNodes, search, kindFilter]);
  const pager = usePager(filtered, LIST_PAGE, `${search}|${kindFilter}`);

  const [internalId, setInternalId] = useState<string | null>(null);
  useEffect(() => {
    if (selectedNode?.kind === "audioFile") setInternalId(selectedNode.id);
  }, [selectedNode]);
  const active =
    (selectedNode?.kind === "audioFile" ? selectedNode : null) ??
    (internalId ? graph.nodeById.get(internalId) ?? null : null) ??
    filtered[0] ??
    audioNodes[0] ??
    null;

  const records = active
    ? (graph.usedBy.get(active.id) ?? [])
        .filter((e) => e.kind === "record_audio")
        .map((e) => ({ edge: e, rec: graph.nodeById.get(e.from) ?? null }))
    : [];
  const unusedCount = audioNodes.filter((n) => n.status !== "used").length;

  const pick = (n: AssetNode): void => {
    setInternalId(n.id);
    onSelectNode(n.id);
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0 }}>
      <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", padding: "4px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        <Music size={13} style={{ color: "var(--syn-fn)" }} />
        <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Ses &amp; Müzik</span>
        <span>{audioNodes.length} dosya · {audioNodes.length - unusedCount} kayıtlı · {unusedCount} kayıtsız</span>
        <span style={{ flex: 1 }} />
        <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>Oynatıcı P1 · dosya dış uygulamada açılır</span>
      </div>

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* File list */}
        <div style={{ width: 250, flexShrink: 0, borderRight: "1px solid var(--border)", display: "flex", flexDirection: "column", minHeight: 0, background: "var(--surface-subtle)" }}>
          <div style={{ flexShrink: 0, padding: "5px 7px", borderBottom: "1px solid var(--border)", display: "flex", flexDirection: "column", gap: 4 }}>
            <div className="uw-search" style={{ height: 24 }}>
              <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
              <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Ses dosyası ara…" />
            </div>
            <div style={{ display: "flex", gap: 3 }}>
              {(["all", "sound", "music"] as const).map((k) => (
                <button
                  key={k}
                  type="button"
                  className={`uw-pill${kindFilter === k ? " active" : ""}`}
                  aria-pressed={kindFilter === k}
                  onClick={() => setKindFilter(k)}
                  style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 6px" }}
                >
                  {k === "all" ? "Tümü" : k === "sound" ? "Ses" : "Müzik"}
                </button>
              ))}
              <span style={{ flex: 1 }} />
              <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", alignSelf: "center" }}>{filtered.length}/{audioNodes.length}</span>
            </div>
          </div>
          <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "2px 0" }}>
            {filtered.length === 0 ? (
              <div style={{ padding: "10px 8px", fontSize: "var(--fs-sm)", color: "var(--faint)", lineHeight: 1.5 }}>
                {audioNodes.length === 0 ? "Çalışma alanında ses/müzik dosyası yok (Sounds/, Music/ vb.)." : "Filtreye uyan ses dosyası yok."}
              </div>
            ) : (
              <>
                {pager.visible.map((n) => {
                  const isActive = active?.id === n.id;
                  const used = n.status === "used";
                  return (
                    <button
                      key={n.id}
                      type="button"
                      title={`${n.scope}${used ? "" : " — hiçbir kayıt kullanmıyor"}`}
                      onClick={() => pick(n)}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 5,
                        width: "100%",
                        textAlign: "left",
                        padding: "3px 8px",
                        border: "none",
                        borderLeft: isActive ? "2px solid var(--accent)" : "2px solid transparent",
                        background: isActive ? "var(--list-selected)" : "transparent",
                        color: isActive ? "var(--text-strong)" : "var(--text)",
                        cursor: "pointer",
                        fontSize: "var(--fs-sm)",
                      }}
                    >
                      <span title={used ? "Kayıtlı kullanım var" : "Kullanılmıyor"} style={{ width: 6, height: 6, borderRadius: "50%", background: used ? "var(--success)" : "var(--faint)", flexShrink: 0 }} />
                      <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: isActive ? 600 : 400 }}>
                        {n.name}
                      </span>
                      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
                        {(n.extra.ext ?? "").toUpperCase()}
                      </span>
                    </button>
                  );
                })}
                <LoadMore remaining={pager.remaining} onMore={pager.loadMore} />
              </>
            )}
          </div>
        </div>

        {/* Detail + disabled player */}
        <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflow: "auto", padding: "9px 12px 16px" }}>
          {!active ? (
            <div style={{ padding: "16px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.65 }}>
              Ses ya da müzik dosyası seçin. Ses sekmesi P1 (Dalga 3) kapsamındadır; bu görevde yalnız dosya listesi ve kayıt bağları salt okunur gösterilir.
            </div>
          ) : (
            <>
              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
                <Music size={14} style={{ color: "var(--syn-fn)" }} />
                <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>{active.name}</span>
                <span className="uw-badge">{active.extra.audioKind === "music" ? "Müzik" : "Ses"}</span>
                <span className="uw-badge">{(active.extra.ext ?? "").toUpperCase()}</span>
                <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", wordBreak: "break-all" }}>{active.scope}</span>
              </div>

              {/* Disabled player shell */}
              <div style={{ border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "8px 10px", marginBottom: 8 }} title={PLAYER_REASON}>
                <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
                  <Btn disabled title={PLAYER_REASON}><Play size={11} /> Oynat</Btn>
                  <Btn disabled title={PLAYER_REASON}>Duraklat</Btn>
                  <Btn disabled title={PLAYER_REASON}>Döngü</Btn>
                  <span style={{ flex: 1 }} />
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>0:00 / —</span>
                </div>
                <input aria-label="Oynatma konumu" type="range" min={0} max={100} value={0} disabled readOnly title={PLAYER_REASON} style={{ width: "100%", accentColor: "var(--faint)" }} />
                <div style={{ display: "flex", gap: 10, marginTop: 4, fontSize: "var(--fs-xs)", color: "var(--faint)", flexWrap: "wrap" }}>
                  <span>Ses: —</span>
                  <span>Hız: 1.00×</span>
                  <span>Biçim / örnekleme / kanal / süre: P1 meta okuyucu</span>
                </div>
                <div style={{ marginTop: 6, padding: "10px 8px", border: "1px dashed var(--border)", borderRadius: 2, textAlign: "center", fontSize: "var(--fs-sm)", color: "var(--faint)", lineHeight: 1.55 }}>
                  Dalga formu (PCM peak/RMS) P1'de çizilecek — bu görevde ses çözücü bağımlılığı eklenmedi.
                  {active.extra.ext === "snd" && (
                    <div style={{ marginTop: 3, color: "var(--warning)" }}>
                      .snd Warband'a özel biçimdir; henüz çözülemiyor (format doğrulanmadı). Dış uygulamada açılabilir.
                    </div>
                  )}
                </div>
              </div>

              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 6 }}>
                Kayıtlı bağlantılar ({records.length}):
              </div>
              {records.length === 0 ? (
                <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginBottom: 8 }}>
                  Bu dosyayı kullanan sounds/music kaydı yok (proje kayıtlarında yazılı örnek listesi bulunmuyor).
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 3, marginBottom: 8 }}>
                  {records.map(({ edge, rec }) => {
                    const r = rec?.extra.record;
                    return (
                      <button
                        key={edge.id}
                        type="button"
                        title={r ? `${r.file}:${r.line}` : edge.id}
                        onClick={() => rec && onSelectNode(rec.id)}
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          textAlign: "left",
                          padding: "3px 6px",
                          border: "1px solid var(--border)",
                          borderRadius: 2,
                          background: "var(--surface)",
                          color: "var(--text)",
                          cursor: "pointer",
                          fontSize: "var(--fs-sm)",
                        }}
                      >
                        <span className="mono" style={{ color: "var(--text-strong)" }}>{rec?.name ?? edge.from}</span>
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{edge.field}</span>
                        <span style={{ flex: 1 }} />
                        <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                          {r ? `${r.file}:${r.line}` : ""}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}

              <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
                {active.path && (
                  <Btn onClick={() => onOpenExternal(active.path!)} title={active.path}>
                    <ExternalLink size={11} /> Dışarıda aç
                  </Btn>
                )}
                <Btn disabled title={PLAYER_REASON}>WAV dışa aktar</Btn>
                <Btn disabled title={PLAYER_REASON}>Dosyayı değiştir</Btn>
              </div>

              <ReadOnlyNote>
                Uygulama içi oynatma, dalga formu, format/örnekleme bilgisi, WAV dışa aktarma ve dosya değiştirme P1 (Dalga 3) kapsamındadır. Lisans kuralı: yalnız MIT/Apache çözücüler; Symphonia MPL-2.0 olduğu için alınmaz. Bu görevde yeni bağımlılık eklenmedi.
              </ReadOnlyNote>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
