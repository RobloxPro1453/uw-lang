// Transition bridge for the legacy `sceneprop` panel kind: opens Harita
// Atölyesi > Sahneler & Proplar (`map` + {tab:"sahneler"}) and closes itself.
// The old `panels/sceneprop` component stays in the tree until the parity
// smoke passes; it is simply no longer reachable through the registry.

import { useEffect } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { useStudio } from "../../../store";

export default function ScenePropRedirect(props: IDockviewPanelProps) {
  const { openPanel } = useStudio();
  const params = props.params as Record<string, unknown> | undefined;

  useEffect(() => {
    const nextParams: Record<string, unknown> = { tab: "sahneler" };
    if (typeof params?.sceneId === "string") nextParams.sceneId = params.sceneId;
    if (typeof params?.propId === "string") nextParams.propId = params.propId;
    openPanel("map", { title: "Harita Atölyesi", params: nextParams });
    const timer = window.setTimeout(() => {
      try {
        props.api?.close?.();
      } catch {
        /* already closed */
      }
    }, 0);
    return () => window.clearTimeout(timer);
    // Redirect runs once per mounted legacy panel.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div style={{ padding: 20, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
      Sahneler &amp; Proplar, Harita Atölyesi içinde açılıyor…
    </div>
  );
}
