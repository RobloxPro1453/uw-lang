// Harita Atölyesi shell: top tabs [Arazi & Yerleşim] and [Sahneler & Proplar]
// (S19a). The legacy map panel stays mounted but suspended while the scene tab
// is active, so its unsaved party/zone drafts are never lost; the scene
// workspace mounts lazily and read-only. Params `{ tab: "sahneler", sceneId?,
// propId? }` select the second surface (also used by the `sceneprop` redirect).

import { useEffect, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import LegacyMapPanel from "../index";
import SceneWorkspace from "./SceneWorkspace";

type AtelierTab = "arazi" | "sahneler";

function tabFromParams(params: Record<string, unknown> | undefined): AtelierTab {
  return params?.tab === "sahneler" ? "sahneler" : "arazi";
}

export default function MapAtelier(props: IDockviewPanelProps) {
  const paramTab = tabFromParams(props.params);
  const [tab, setTab] = useState<AtelierTab>(paramTab);
  const [sceneMounted, setSceneMounted] = useState(paramTab === "sahneler");

  useEffect(() => {
    const next = tabFromParams(props.params);
    if (next === "sahneler") setSceneMounted(true);
    setTab(next);
  }, [props.params?.tab]);

  useEffect(() => {
    if (tab === "sahneler") setSceneMounted(true);
  }, [tab]);

  return (
    <div
      className="uw-panel"
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        minWidth: 0,
      }}
    >
      <div
        style={{
          flexShrink: 0,
          height: 30,
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "0 8px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, marginRight: 4 }}>Harita Atölyesi</span>
        <button
          type="button"
          className={`uw-pill ${tab === "arazi" ? "active" : ""}`}
          onClick={() => setTab("arazi")}
          title="Arazi ve yerleşim (mevcut Harita Editörü)"
        >
          Arazi &amp; Yerleşim
        </button>
        <button
          type="button"
          className={`uw-pill ${tab === "sahneler" ? "active" : ""}`}
          onClick={() => setTab("sahneler")}
          title="Sahneler, proplar ve .sco dosyaları (Sahne Atölyesi)"
        >
          Sahneler &amp; Proplar
        </button>
        <span style={{ flex: 1 }} />
        {tab === "sahneler" && (
          <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            Sahne Atölyesi · Nesneler düzenlenebilir (yedekli, atomik) · AI/zemin ham
          </span>
        )}
      </div>
      <div style={{ flex: 1, minHeight: 0, position: "relative", display: "flex", flexDirection: "column" }}>
        <div
          style={{
            flex: 1,
            minHeight: 0,
            display: tab === "arazi" ? "flex" : "none",
            flexDirection: "column",
          }}
        >
          <LegacyMapPanel {...props} {...({ suspended: tab === "sahneler" } as Record<string, unknown>)} />
        </div>
        {sceneMounted && (
          <div
            style={{
              flex: 1,
              minHeight: 0,
              display: tab === "sahneler" ? "flex" : "none",
              flexDirection: "column",
            }}
          >
            <SceneWorkspace params={props.params} />
          </div>
        )}
      </div>
    </div>
  );
}
