// Read-only wrapper over the shared 1000×750 ScreenCanvas for the Story Atelier preview
// (S11 `PreviewTab.tsx`). S11 files are not modified by U08; integration point:
//
//   import PreviewCanvas from "../screen/PreviewCanvas";
//   import { previewOverlays } from "../screen/model";
//   const overlays = previewOverlays([{ kind: "mesh", x: 0, y: 0, sizeX: 50, sizeY: 37.5, color: 0x14100d, alpha: 240 }, ...]);
//   <PreviewCanvas overlays={overlays} />
//
// It uses the same calibration table (`uiCalibration.json`) and layout model as the Screen
// panel, so a menu/dialog imitation and a real `screen` preview measure the same rectangles.

import type { CSSProperties } from "react";
import ScreenCanvas from "./ScreenCanvas.tsx";
import type { OverlayInput } from "./model.ts";

export interface PreviewCanvasProps {
  overlays: ReadonlyArray<OverlayInput>;
  showGuides?: boolean;
  background?: string;
  className?: string;
  style?: CSSProperties;
  ariaLabel?: string;
}

export default function PreviewCanvas({
  overlays,
  showGuides = false,
  background,
  className,
  style,
  ariaLabel = "Hikâye Atölyesi ekran önizlemesi",
}: PreviewCanvasProps) {
  return (
    <ScreenCanvas
      overlays={overlays}
      editable={false}
      showGuides={showGuides}
      background={background}
      className={className}
      style={style}
      ariaLabel={ariaLabel}
    />
  );
}
