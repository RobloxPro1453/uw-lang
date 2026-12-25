// Compare & Balance Inspector (`uw compare` + `uw balance`).
// Gives the modder two focused inspection views over the active mod:
//   1. Değişiklikler (`uw compare`): what the mod added/changed over Native
//   2. Denge (`uw balance`): troop wages, item values, and N-day economy impact

import { useCallback, useEffect, useMemo, useState } from "react";
import { Copy, GitCompare, Loader2, RefreshCw, Scale, Search } from "lucide-react";
import { api, inTauri } from "../../api";
import { copyToClipboard } from "../../components/ContextMenu";
import { useStudio } from "../../store";

type Tab = "compare" | "balance";

export default function InspectPanel() {
  const { workspace, openFolderDialog } = useStudio();
  const [tab, setTab] = useState<Tab>("compare");
  const [fullDiff, setFullDiff] = useState(false);
  const [balanceDays, setBalanceDays] = useState(30);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [output, setOutput] = useState<string>("");
  const [copied, setCopied] = useState(false);

  const run = useCallback(async () => {
    if (!inTauri || !workspace) return;
    setLoading(true);
    setError(null);
    try {
      const args =
        tab === "compare"
          ? fullDiff
            ? ["compare", workspace, "--full"]
            : ["compare", workspace]
          : ["balance", workspace, "--days", String(Math.max(1, balanceDays))];
      const res = await api.runCliCapture(args, workspace);
      const combined = [res.stdout.trim(), res.stderr.trim()].filter(Boolean).join("\n\n");
      setOutput(combined);
      if (res.exitCode !== 0 && !res.stdout.trim()) {
        setError(res.stderr.trim() || `Komut çıkış kodu: ${res.exitCode}`);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [workspace, tab, fullDiff, balanceDays]);

  useEffect(() => {
    if (workspace && inTauri) {
      void run();
    } else {
      setOutput("");
      setError(null);
    }
  }, [workspace, run]);

  const displayed = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q || !output) return output;
    return output
      .split("\n")
      .filter((line) => line.toLowerCase().includes(q))
      .join("\n");
  }, [output, filter]);

  if (!inTauri) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Scale size={16} /> Fark & Denge
          </h2>
        </div>
        <div className="uw-panel-scroll">
          <p style={{ color: "var(--muted)" }}>Fark ve denge incelemesi masaüstü uygulamasında çalışır.</p>
        </div>
      </div>
    );
  }

  if (!workspace) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Scale size={16} /> Fark & Denge
          </h2>
        </div>
        <div className="uw-panel-scroll" style={{ display: "grid", placeItems: "center" }}>
          <div style={{ textAlign: "center", maxWidth: 420 }}>
            <h3 style={{ margin: "0 0 8px", color: "var(--text-strong)" }}>İncelemek için bir mod aç</h3>
            <p style={{ margin: "0 0 14px", color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
              Modunun Native üzerinde değiştirdiği kayıtları (`uw compare`) ve asker/eşya dengesini (`uw balance`) gör.
            </p>
            <button type="button" className="uw-btn uw-btn-primary" onClick={() => void openFolderDialog()}>
              Mod Klasörü Aç
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="uw-panel-page">
      <div className="uw-panel-toolbar">
        <div className="uw-panel-toolbar-left">
          <div className="uw-seg-tabs" role="tablist" aria-label="İnceleme görünümü">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "compare"}
              className={`uw-seg-tab${tab === "compare" ? " active" : ""}`}
              onClick={() => setTab("compare")}
            >
              <GitCompare size={13} /> Değişiklikler (`uw compare`)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "balance"}
              className={`uw-seg-tab${tab === "balance" ? " active" : ""}`}
              onClick={() => setTab("balance")}
            >
              <Scale size={13} /> Denge (`uw balance`)
            </button>
          </div>

          {tab === "compare" ? (
            <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: "var(--fs-xs)", color: "var(--muted)", cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={fullDiff}
                onChange={(e) => setFullDiff(e.target.checked)}
              />
              Satır satır göster (`--full`)
            </label>
          ) : (
            <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              <span>Gün:</span>
              <input
                type="number"
                className="uw-input"
                min={1}
                max={365}
                value={balanceDays}
                onChange={(e) => setBalanceDays(Math.max(1, Number(e.target.value) || 30))}
                style={{ width: 64, height: 24, padding: "0 6px" }}
              />
            </label>
          )}
        </div>

        <div className="uw-panel-toolbar-right">
          <div style={{ position: "relative", display: "flex", alignItems: "center" }}>
            <Search size={13} style={{ position: "absolute", left: 8, color: "var(--faint)", pointerEvents: "none" }} />
            <input
              className="uw-input"
              aria-label="Çıktıda filtrele"
              placeholder="Satır filtrele…"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              style={{ paddingLeft: 26, height: 26, width: 180 }}
            />
          </div>

          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={!displayed}
            onClick={() => {
              void copyToClipboard(displayed);
              setCopied(true);
              window.setTimeout(() => setCopied(false), 1400);
            }}
          >
            <Copy size={13} /> {copied ? "Kopyalandı" : "Kopyala"}
          </button>

          <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" disabled={loading} onClick={() => void run()}>
            {loading ? <Loader2 size={13} className="uw-spin" /> : <RefreshCw size={13} />}
            <span>{loading ? "Hesaplanıyor…" : "Yenile"}</span>
          </button>
        </div>
      </div>

      <div className="uw-panel-scroll">
        {error ? (
          <div role="alert" className="uw-banner-err" style={{ marginBottom: 12 }}>
            {error}
          </div>
        ) : null}

        {loading && !output ? (
          <div style={{ display: "inline-flex", alignItems: "center", gap: 8, color: "var(--muted)" }}>
            <Loader2 size={15} className="uw-spin" />
            <span>{tab === "compare" ? "Native ile karşılaştırılıyor…" : "Denge ve ekonomi hesaplanıyor…"}</span>
          </div>
        ) : (
          <pre className="uw-code-output">
            {displayed || (filter ? "Filtreyle eşleşen satır yok." : "Rapor çıktısı boş.")}
          </pre>
        )}
      </div>
    </div>
  );
}
