// Çeviri paneli kabuğu: iki sekme — [Diller] (yeni yerelleştirme atölyesi) ve
// [Kayıt Metinleri] (eski 3 sütunlu akış aynen korunur). Projede languages/ varsa
// Diller sekmesi, yoksa eski kullanıcı alıştığı Kayıt Metinleri ekranı açılır.

import { useEffect, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Languages } from "lucide-react";
import { api, inTauri } from "../../api";
import { useStudio } from "../../store";
import RecordTexts from "./RecordTexts";
import LanguagesTab from "./LanguagesTab";

type Tab = "languages" | "records";

export default function TranslatePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const workspace = store.workspace;
  const root = workspace ?? mod?.folder ?? null;
  const sourceKey = mod ? `mod:${mod.folder}` : workspace ? `uw:${workspace}` : "none";
  const [tab, setTab] = useState<Tab>("records");
  const [checked, setChecked] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setChecked(false);
    if (!inTauri || !root) {
      setTab("records");
      setChecked(true);
      return;
    }
    api
      .listFiles(root)
      .then((res) => {
        if (cancelled) return;
        const entries = Array.isArray(res?.entries) ? res.entries : [];
        const hasLanguages = entries.some(
          (e) =>
            e.kind === "file" &&
            /^languages\/[^/]+\/[^/]+\.csv$/i.test((e.rel || "").replace(/\\/g, "/")),
        );
        setTab(hasLanguages ? "languages" : "records");
        setChecked(true);
      })
      .catch(() => {
        if (cancelled) return;
        setTab("records");
        setChecked(true);
      });
    return () => {
      cancelled = true;
    };
  }, [root, sourceKey]);

  if (!inTauri || !root) {
    return <RecordTexts {...props} />;
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)", color: "var(--text)" }}>
      <div
        role="tablist"
        aria-label="Çeviri sekmeleri"
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 4,
          padding: "4px 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Languages size={14} style={{ color: "var(--muted)", marginRight: 4 }} />
        <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", marginRight: 8 }}>ÇEVİRİ</span>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "languages"}
          className={`uw-pill ${tab === "languages" ? "active" : ""}`}
          style={{ height: 22, fontSize: "var(--fs-sm)" }}
          onClick={() => setTab("languages")}
        >
          Diller
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "records"}
          className={`uw-pill ${tab === "records" ? "active" : ""}`}
          style={{ height: 22, fontSize: "var(--fs-sm)" }}
          onClick={() => setTab("records")}
        >
          Kayıt Metinleri
        </button>
        {!checked && <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginLeft: 6 }}>taranıyor…</span>}
        <span style={{ flex: 1 }} />
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 280 }} title={root}>
          {root}
        </span>
      </div>
      <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
        {tab === "languages" ? (
          <LanguagesTab root={root} onOpenRecords={() => setTab("records")} />
        ) : (
          <RecordTexts {...props} />
        )}
      </div>
    </div>
  );
}
