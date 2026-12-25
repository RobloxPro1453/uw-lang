// Ready-made UW Pieces (`uw add`) — plain VS Code table list (zero SaaS cards).

import { useCallback, useEffect, useMemo, useState } from "react";
import { Download, Loader2, RefreshCw, Search } from "lucide-react";
import { api, inTauri, type PieceInfo } from "../../api";
import { EXPLORER_REFRESH_EVENT } from "../../components/TitleBar";
import { useStudio } from "../../store";

export default function PiecesPanel() {
  const { workspace, openFolderDialog, pushConsole } = useStudio();
  const [pieces, setPieces] = useState<PieceInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [customSource, setCustomSource] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!inTauri) return;
    setLoading(true);
    setError(null);
    try {
      const list = await api.listPieces(workspace);
      setPieces(list);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
  }, [load]);

  const installSource = async (source: string, key: string) => {
    if (!workspace) {
      setError("Parça eklemek için önce bir mod klasörü açın.");
      return;
    }
    setBusyId(key);
    setError(null);
    setNotice(null);
    try {
      const out = await api.addPiece(workspace, source);
      if (out.exitCode !== 0) {
        const msg = out.stderr.trim() || out.stdout.trim() || `uw add çıkış kodu: ${out.exitCode}`;
        setError(msg);
        pushConsole(`✖ Parça eklenemedi (${source}): ${msg}`);
      } else {
        const msg = out.stdout.trim() || `“${source}” moda eklendi.`;
        setNotice(msg);
        pushConsole(`✓ Parça eklendi (${source}): ${msg}`);
        window.dispatchEvent(new Event(EXPLORER_REFRESH_EVENT));
        await load();
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      pushConsole(`✖ Parça eklenemedi: ${msg}`);
    } finally {
      setBusyId(null);
    }
  };

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return pieces;
    return pieces.filter((p) => p.id.toLowerCase().includes(q) || p.summary.toLowerCase().includes(q));
  }, [pieces, query]);

  return (
    <div className="uw-panel-page">
      <div className="uw-panel-toolbar">
        <div className="uw-panel-toolbar-left">
          <h2 className="uw-panel-title">Hazır Parçalar (uw add)</h2>
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{pieces.length} parça</span>
        </div>
        <div className="uw-panel-toolbar-right">
          <div style={{ position: "relative", display: "flex", alignItems: "center" }}>
            <Search size={12} style={{ position: "absolute", left: 8, color: "var(--faint)", pointerEvents: "none" }} />
            <input
              className="uw-input"
              aria-label="Parça ara"
              placeholder="Filtrele…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ paddingLeft: 24, height: 24, width: 190 }}
            />
          </div>
          <button type="button" className="uw-btn uw-btn-sm" disabled={loading || !inTauri} onClick={() => void load()}>
            {loading ? <Loader2 size={12} className="uw-spin" /> : <RefreshCw size={12} />}
            <span>Yenile</span>
          </button>
        </div>
      </div>

      <div className="uw-panel-scroll">
        {!inTauri ? (
          <p style={{ color: "var(--muted)" }}>Masaüstü uygulamasında çalışır.</p>
        ) : (
          <>
            {!workspace ? (
              <div className="uw-banner-err" style={{ marginBottom: 12, display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span>Parça eklemek için bir mod klasörü açın.</span>
                <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={() => void openFolderDialog()}>
                  Klasör Aç
                </button>
              </div>
            ) : null}
            {error ? (
              <div role="alert" className="uw-banner-err" style={{ marginBottom: 12 }}>
                {error}
              </div>
            ) : null}
            {notice ? (
              <div className="uw-banner-ok" style={{ marginBottom: 12 }}>
                {notice}
              </div>
            ) : null}

            <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 14, flexWrap: "wrap" }}>
              <input
                className="uw-input"
                style={{ flex: 1, minWidth: 240 }}
                placeholder="Git adresi (https://github.com/...) veya yerel parça klasörü"
                value={customSource}
                onChange={(e) => setCustomSource(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && customSource.trim() && !busyId) {
                    void installSource(customSource.trim(), "__custom__");
                  }
                }}
              />
              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                disabled={!workspace || !customSource.trim() || busyId !== null}
                onClick={() => void installSource(customSource.trim(), "__custom__")}
              >
                {busyId === "__custom__" ? <Loader2 size={12} className="uw-spin" /> : <Download size={12} />}
                <span>Ekle</span>
              </button>
            </div>

            <div className="uw-table-list">
              {filtered.map((piece) => {
                const busy = busyId === piece.id;
                return (
                  <div key={piece.id} className="uw-table-row">
                    <span className="mono" style={{ fontWeight: 600, color: "var(--text-strong)" }}>
                      {piece.id}
                    </span>
                    <span style={{ color: "var(--muted)" }}>
                      {piece.summary || "Yerleşik UW parçası"}
                      {piece.installed ? (
                        <span style={{ marginLeft: 8, color: "var(--success)", fontSize: "var(--fs-xs)" }}>· kurulu</span>
                      ) : null}
                    </span>
                    <button
                      type="button"
                      className={`uw-btn uw-btn-sm${piece.installed ? "" : " uw-btn-primary"}`}
                      disabled={!workspace || busyId !== null}
                      onClick={() => void installSource(piece.id, piece.id)}
                    >
                      {busy ? "Ekleniyor…" : piece.installed ? "Güncelle" : "Moda Ekle"}
                    </button>
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
