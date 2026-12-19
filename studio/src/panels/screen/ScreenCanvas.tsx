// Shared 1000×750 screen canvas (U08).
//
// Draws raw overlay records with the calibrated layout model (`model.ts`) on the 1000×750
// screen space (y up from the bottom, x 0..1 across). The Screen panel uses it with drag
// placement; the Story Atelier preview can use the same component read-only (`onMove` absent)
// by passing raw overlay records built with `previewOverlays`.

import {
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import {
  CALIBRATION,
  CANVAS_H,
  CANVAS_W,
  hexColour,
  type UiCalibration,
} from "./calibration.ts";
import { moveSourceCoordinates, roundCoord } from "./edit.ts";
import {
  layoutOverlays,
  kindLabel,
  rectWidth,
  rectHeight,
  type EditablePosition,
  type OverlayInput,
  type OverlayLayout,
  type ScreenLayout,
} from "./model.ts";

export interface ScreenCanvasProps {
  overlays: ReadonlyArray<OverlayInput>;
  calibration?: UiCalibration;
  selectedId?: number | null;
  onSelect?: (id: number | null) => void;
  /** Called when an editable overlay is dropped or nudged with the new source literals. */
  onMove?: (overlay: OverlayInput, edit: EditablePosition, newX: number, newY: number) => void;
  editable?: boolean;
  showGuides?: boolean;
  background?: string;
  className?: string;
  style?: CSSProperties;
  ariaLabel?: string;
}

interface DragState {
  id: number;
  dx: number;
  dy: number;
}

interface DragRef {
  overlay: OverlayInput;
  edit: EditablePosition;
  startClientX: number;
  startClientY: number;
  pointerId: number;
}

const FRAME_TEXT_KINDS = new Set(["game_button", "in_game_button"]);

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function effectiveOpacity(layout: OverlayLayout): number {
  const overlay = layout.source;
  if (!layout.alphaHonored) return 1;
  if (overlay.alphaSet || overlay.alpha !== 0) {
    return clamp01(overlay.alpha / 255);
  }
  return 1;
}

function fillColour(layout: OverlayLayout): string {
  const overlay = layout.source;
  if (overlay.colorSet || overlay.color !== 0) return hexColour(overlay.color);
  return "#FFFFFF";
}

function clipLine(line: string, max: number): string {
  const chars = Array.from(line);
  if (chars.length <= max) return line;
  return `${chars.slice(0, Math.max(0, max - 1)).join("")}…`;
}

/** Lays out an overlay list against the 1000×750 canvas; exported for Story preview parity. */
export function useScreenLayout(
  overlays: ReadonlyArray<OverlayInput>,
  calibration: UiCalibration = CALIBRATION,
): ScreenLayout {
  return useMemo(() => layoutOverlays(calibration, overlays), [calibration, overlays]);
}

export default function ScreenCanvas(props: ScreenCanvasProps) {
  const {
    overlays,
    calibration = CALIBRATION,
    selectedId = null,
    onSelect,
    onMove,
    editable = true,
    showGuides = true,
    background = "#14171d",
    className,
    style,
    ariaLabel = "1000×750 ekran tuvali",
  } = props;
  const cal = calibration;
  const layout = useScreenLayout(overlays, cal);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const dragRef = useRef<DragRef | null>(null);
  const [drag, setDrag] = useState<DragState | null>(null);

  const toSvgX = (x: number): number => (x / cal.screen_w) * CANVAS_W;
  const toSvgY = (y: number): number => ((cal.screen_h - y) / cal.screen_h) * CANVAS_H;
  const widthPx = (w: number): number => (w / cal.screen_w) * CANVAS_W;
  const heightPx = (h: number): number => (h / cal.screen_h) * CANVAS_H;
  const clientDeltaToScreen = (clientDx: number, clientDy: number): { dx: number; dy: number } => {
    const svg = svgRef.current;
    const box = svg?.getBoundingClientRect();
    if (!box || box.width <= 0 || box.height <= 0) return { dx: 0, dy: 0 };
    return {
      dx: (clientDx / box.width) * cal.screen_w,
      dy: -(clientDy / box.height) * cal.screen_h,
    };
  };

  const canDrag = (overlay: OverlayInput): boolean =>
    editable && !!onMove && !!overlay.edit;

  const startDrag = (event: ReactPointerEvent<SVGGElement>, overlay: OverlayInput): void => {
    event.stopPropagation();
    onSelect?.(overlay.layer);
    const wrapper = event.currentTarget.ownerSVGElement?.parentElement as HTMLElement | null;
    wrapper?.focus?.({ preventScroll: true });
    if (!canDrag(overlay)) return;
    if (event.button !== 0) return;
    event.preventDefault();
    const edit = overlay.edit as EditablePosition;
    svgRef.current?.setPointerCapture?.(event.pointerId);
    dragRef.current = {
      overlay,
      edit,
      startClientX: event.clientX,
      startClientY: event.clientY,
      pointerId: event.pointerId,
    };
    setDrag({ id: overlay.layer, dx: 0, dy: 0 });
  };

  const onPointerMove = (event: ReactPointerEvent<SVGSVGElement>): void => {
    const current = dragRef.current;
    if (!current) return;
    const { dx, dy } = clientDeltaToScreen(
      event.clientX - current.startClientX,
      event.clientY - current.startClientY,
    );
    setDrag({ id: current.overlay.layer, dx, dy });
  };

  const finishDrag = (event: ReactPointerEvent<SVGSVGElement>, cancel: boolean): void => {
    const current = dragRef.current;
    if (!current) return;
    if (svgRef.current?.hasPointerCapture?.(current.pointerId)) {
      svgRef.current.releasePointerCapture(current.pointerId);
    }
    dragRef.current = null;
    setDrag(null);
    if (cancel) return;
    const { dx, dy } = clientDeltaToScreen(
      event.clientX - current.startClientX,
      event.clientY - current.startClientY,
    );
    if (Math.abs(dx) < 0.0005 && Math.abs(dy) < 0.0005) return;
    const next = moveSourceCoordinates(
      cal,
      current.edit,
      current.overlay.kind,
      dx,
      dy,
    );
    onMove?.(current.overlay, current.edit, next.x, next.y);
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>): void => {
    if (!onMove || selectedId === null) return;
    const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];
    if (!keys.includes(event.key)) return;
    const overlay = overlays.find((o) => o.layer === selectedId);
    if (!overlay || !overlay.edit) return;
    const step = event.shiftKey ? 0.01 : 0.001;
    let dx = 0;
    let dy = 0;
    if (event.key === "ArrowLeft") dx = -step;
    if (event.key === "ArrowRight") dx = step;
    if (event.key === "ArrowUp") dy = step;
    if (event.key === "ArrowDown") dy = -step;
    event.preventDefault();
    const next = moveSourceCoordinates(cal, overlay.edit, overlay.kind, dx, dy);
    if (roundCoord(next.x) === roundCoord(overlay.edit.oldX) && roundCoord(next.y) === roundCoord(overlay.edit.oldY)) {
      return;
    }
    onMove(overlay, overlay.edit, next.x, next.y);
  };

  const offscreenIds = new Set(layout.offscreen.map((o) => o.id));
  const blackIds = new Set(layout.blackOnDark.map((o) => o.id));
  const overlapRects = layout.overlaps.map((o) => o.intersection);

  const guides: ReactNode[] = [];
  if (showGuides) {
    for (let i = 1; i < 10; i++) {
      const x = (i / 10) * CANVAS_W;
      guides.push(
        <line
          key={`vx-${i}`}
          x1={x}
          y1={0}
          x2={x}
          y2={CANVAS_H}
          stroke="rgba(255,255,255,0.055)"
          strokeWidth={1}
          vectorEffect="non-scaling-stroke"
          pointerEvents="none"
        />,
      );
    }
    for (let i = 1; i < 8; i++) {
      const y = (i / 8) * CANVAS_H;
      guides.push(
        <line
          key={`hy-${i}`}
          x1={0}
          y1={y}
          x2={CANVAS_W}
          y2={y}
          stroke="rgba(255,255,255,0.055)"
          strokeWidth={1}
          vectorEffect="non-scaling-stroke"
          pointerEvents="none"
        />,
      );
    }
    const marginX = (0.02 / cal.screen_w) * CANVAS_W;
    const marginY = (0.02 / cal.screen_h) * CANVAS_H;
    guides.push(
      <rect
        key="margin"
        x={marginX}
        y={marginY}
        width={CANVAS_W - marginX * 2}
        height={CANVAS_H - marginY * 2}
        fill="none"
        stroke="rgba(255,255,255,0.16)"
        strokeDasharray="6 5"
        strokeWidth={1}
        vectorEffect="non-scaling-stroke"
        pointerEvents="none"
      />,
    );
  }

  const renderOverlay = (item: OverlayLayout): ReactNode => {
    if (!item.visible) return null;
    const ov = item.source;
    const opacity = effectiveOpacity(item);
    const dragOffset = drag && drag.id === item.id ? drag : null;
    const dxPx = dragOffset ? (dragOffset.dx / cal.screen_w) * CANVAS_W : 0;
    const dyPx = dragOffset ? -(dragOffset.dy / cal.screen_h) * CANVAS_H : 0;
    const x = toSvgX(item.rect.left) + dxPx;
    const y = toSvgY(item.rect.top) + dyPx;
    const w = Math.max(0, widthPx(rectWidth(item.rect)));
    const h = Math.max(0, heightPx(rectHeight(item.rect)));
    const cx = x + w / 2;
    const cy = y + h / 2;
    const draggable = canDrag(ov);
    const textColor = item.textColor !== null ? hexColour(item.textColor) : "#FFFFFF";
    const hitW = Math.max(w, 10);
    const hitH = Math.max(h, 10);
    const hitX = x - (hitW - w) / 2;
    const hitY = y - (hitH - h) / 2;

    let body: ReactNode = null;
    switch (item.kind) {
      case "mesh": {
        body = (
          <rect
            x={x}
            y={y}
            width={w}
            height={h}
            fill={fillColour(item)}
            fillOpacity={opacity}
            stroke="rgba(255,255,255,0.12)"
            strokeWidth={1}
            vectorEffect="non-scaling-stroke"
          />
        );
        break;
      }
      case "listbox": {
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} fill="#000000" stroke="rgba(255,255,255,0.35)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            {[0.22, 0.44, 0.66].map((f) => (
              <rect key={f} x={x + 4} y={y + h * f} width={Math.max(0, w - 8)} height={2} fill="rgba(255,255,255,0.14)" pointerEvents="none" />
            ))}
          </g>
        );
        break;
      }
      case "text":
      case "button":
      case "game_button":
      case "in_game_button": {
        const frame = FRAME_TEXT_KINDS.has(item.kind);
        const scale = item.scale;
        const fontSize = Math.max(6, 18 * (frame ? 1 : scale[1]));
        const lines = (ov.text.length > 0 ? ov.text : "").split(/[\^\n]/);
        const showScrollable = item.kind === "text" && ov.text.length === 0 && (ov.flags ?? 0) !== 0 && w > 0 && h > 0;
        body = (
          <g>
            {frame ? (
              <rect
                x={x}
                y={y}
                width={Math.max(w, fontSize * 2)}
                height={Math.max(h, fontSize * 1.3)}
                rx={3}
                fill="rgba(255,255,255,0.08)"
                stroke="rgba(255,255,255,0.42)"
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
            ) : null}
            {showScrollable ? (
              <g>
                <rect x={x} y={y} width={w} height={h} fill="rgba(255,255,255,0.04)" stroke="rgba(255,255,255,0.35)" strokeDasharray="4 3" strokeWidth={1} vectorEffect="non-scaling-stroke" />
                <text x={x + 4} y={y + 12} fontSize={10} fill="rgba(255,255,255,0.55)" pointerEvents="none">
                  kaydırılabilir alan
                </text>
              </g>
            ) : null}
            {ov.text.length > 0
              ? lines.map((line, index) => (
                  <text
                    key={index}
                    x={x + (frame ? 6 : 0)}
                    y={y + (frame ? (Math.max(h, fontSize * 1.3) + fontSize * 0.72) / 2 : fontSize * 0.82 + index * fontSize * 1.18)}
                    fontSize={fontSize}
                    fill={frame ? textColor : textColor}
                    fillOpacity={opacity}
                    fontFamily="Inter, 'Segoe UI', sans-serif"
                    style={{ userSelect: "none" }}
                    pointerEvents="none"
                  >
                    {frame ? clipLine(line, 40) : line}
                  </text>
                ))
              : null}
          </g>
        );
        break;
      }
      case "check_box": {
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} rx={2} fill="rgba(255,255,255,0.08)" stroke="rgba(255,255,255,0.55)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
          </g>
        );
        break;
      }
      case "slider":
      case "progress": {
        const knobR = Math.max(2, Math.min(6, h / 2));
        body = (
          <g>
            <rect x={x} y={y + h * 0.25} width={w} height={Math.max(2, h * 0.5)} rx={Math.max(1, h * 0.25)} fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.35)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            {item.kind === "progress" ? (
              <rect x={x} y={y + h * 0.25} width={w * 0.6} height={Math.max(2, h * 0.5)} rx={Math.max(1, h * 0.25)} fill="rgba(199,90,85,0.85)" />
            ) : (
              <circle cx={x + w * 0.35} cy={y + h / 2} r={knobR} fill="#F2F2F2" fillOpacity={opacity} stroke="rgba(0,0,0,0.5)" strokeWidth={1} />
            )}
          </g>
        );
        break;
      }
      case "text_box":
      case "simple_text_box":
      case "number_box": {
        const border = item.kind === "simple_text_box" ? "rgba(255,255,255,0.3)" : "rgba(255,255,255,0.55)";
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} rx={2} fill="rgba(0,0,0,0.38)" stroke={border} strokeDasharray={item.kind === "simple_text_box" ? "4 3" : undefined} strokeWidth={1} vectorEffect="non-scaling-stroke" />
            {ov.text.length > 0 || item.kind === "number_box" ? (
              <text x={x + 4} y={y + Math.min(h - 4, 15)} fontSize={Math.min(13, Math.max(8, h * 0.55))} fill={textColor} fontFamily="Inter, 'Segoe UI', sans-serif" pointerEvents="none">
                {clipLine(ov.text.length > 0 ? ov.text : "0", 24)}
              </text>
            ) : null}
          </g>
        );
        break;
      }
      case "combo_button":
      case "combo_label": {
        if (item.kind === "combo_label") {
          const lines = (ov.text || "").split(/[\^\n]/);
          const fontSize = Math.max(6, 18 * item.scale[1]);
          body = (
            <g>
              <text x={x} y={y + fontSize * 0.82} fontSize={fontSize} fill={textColor} fillOpacity={opacity} fontFamily="Inter, 'Segoe UI', sans-serif" pointerEvents="none">
                {lines[0] ?? ""}
              </text>
              <text x={x + w - 18} y={y + fontSize * 0.82} fontSize={fontSize} fill={textColor} pointerEvents="none">
                ▾
              </text>
            </g>
          );
        } else {
          body = (
            <g>
              <rect x={x} y={y} width={w} height={h} rx={2} fill="rgba(28,32,40,0.88)" stroke="rgba(255,255,255,0.45)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
              <text x={x + 5} y={y + Math.min(h - 3, 15)} fontSize={Math.min(13, Math.max(8, h * 0.55))} fill={textColor} fillOpacity={opacity} fontFamily="Inter, 'Segoe UI', sans-serif" pointerEvents="none">
                {clipLine(ov.text || "", 24)}
              </text>
              <text x={x + w - 14} y={y + Math.min(h - 3, 15)} fontSize={11} fill={textColor} pointerEvents="none">
                ▾
              </text>
            </g>
          );
        }
        break;
      }
      case "image_button":
      case "mesh_with_item_id": {
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} fill="rgba(255,255,255,0.05)" stroke="rgba(255,255,255,0.35)" strokeDasharray="4 3" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <text x={cx} y={cy + 3} fontSize={Math.min(10, Math.max(7, h * 0.3))} textAnchor="middle" fill="rgba(255,255,255,0.55)" pointerEvents="none">
              {item.kind === "image_button" ? "resim" : "eşya"}
            </text>
          </g>
        );
        break;
      }
      case "mesh_with_tableau_material":
      case "image_button_with_tableau_material": {
        const headR = Math.min(w, h) * 0.16;
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} fill="rgba(255,255,255,0.05)" stroke={item.kind === "image_button_with_tableau_material" ? "rgba(255,255,255,0.5)" : "rgba(255,255,255,0.25)"} strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <circle cx={cx} cy={y + h * 0.38} r={headR} fill="rgba(255,255,255,0.16)" pointerEvents="none" />
            <ellipse cx={cx} cy={y + h * 0.82} rx={Math.min(w * 0.32, h * 0.3)} ry={h * 0.24} fill="rgba(255,255,255,0.12)" pointerEvents="none" />
          </g>
        );
        break;
      }
      default: {
        body = (
          <g>
            <rect x={x} y={y} width={w} height={h} fill="rgba(255,255,255,0.05)" stroke="rgba(255,180,90,0.7)" strokeDasharray="5 3" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <text x={x + 3} y={y + 12} fontSize={10} fill="rgba(255,220,170,0.85)" pointerEvents="none">
              {item.kind}
            </text>
          </g>
        );
      }
    }

    const offscreen = offscreenIds.has(item.id);
    const blackOnDark = blackIds.has(item.id);
    const warning = offscreen || blackOnDark;
    const tooltip = `${kindLabel(item.kind)} #${item.id}${ov.text ? ` — “${ov.text}”` : ""}${
      ov.edit ? `\n${ov.edit.file}:${ov.edit.line} — ${ov.edit.statement}` : "\nKaynak konum satırı bulunamadı"
    }`;

    return (
      <g
        key={item.id}
        data-overlay-id={item.id}
        onPointerDown={(event) => startDrag(event, ov)}
        style={{ cursor: draggable ? (drag?.id === item.id ? "grabbing" : "grab") : "pointer" }}
      >
        <title>{tooltip}</title>
        {body}
        {ov.text.length === 0 && (item.kind === "text" || item.kind === "button") ? (
          <rect x={hitX} y={hitY} width={hitW} height={hitH} fill="transparent" />
        ) : null}
        {offscreen ? (
          <rect x={x} y={y} width={w} height={h} fill="none" stroke="#e0564f" strokeWidth={1.6} strokeDasharray="5 3" vectorEffect="non-scaling-stroke" pointerEvents="none" />
        ) : null}
        {blackOnDark ? (
          <rect x={x} y={y} width={w} height={h} fill="none" stroke="#e0a33f" strokeWidth={1.4} strokeDasharray="2 3" vectorEffect="non-scaling-stroke" pointerEvents="none" />
        ) : null}
        {warning ? (
          <g transform={`translate(${x + 2}, ${y + 2})`} pointerEvents="none">
            <circle cx={6} cy={6} r={7} fill="#c75a55" />
            <text x={6} y={9.5} fontSize={10} fontWeight={700} textAnchor="middle" fill="#fff">
              !
            </text>
          </g>
        ) : null}
      </g>
    );
  };

  const selectedLayout = selectedId !== null ? layout.overlays.find((o) => o.id === selectedId) : undefined;
  let selectionNode: ReactNode = null;
  if (selectedLayout && !rectIsEmptyLayout(selectedLayout)) {
    const dragOffset = drag && drag.id === selectedLayout.id ? drag : null;
    const dxPx = dragOffset ? (dragOffset.dx / cal.screen_w) * CANVAS_W : 0;
    const dyPx = dragOffset ? -(dragOffset.dy / cal.screen_h) * CANVAS_H : 0;
    const x = toSvgX(selectedLayout.rect.left) + dxPx;
    const y = toSvgY(selectedLayout.rect.top) + dyPx;
    const w = Math.max(2, widthPx(rectWidth(selectedLayout.rect)));
    const h = Math.max(2, heightPx(rectHeight(selectedLayout.rect)));
    const draggable = canDrag(selectedLayout.source);
    selectionNode = (
      <g pointerEvents="none">
        <rect
          x={x}
          y={y}
          width={w}
          height={h}
          fill="none"
          stroke="#5aa0e6"
          strokeWidth={2}
          strokeDasharray={draggable ? undefined : "5 3"}
          vectorEffect="non-scaling-stroke"
        />
        {draggable
          ? [
              [x, y],
              [x + w, y],
              [x, y + h],
              [x + w, y + h],
            ].map(([hx, hy], index) => (
              <rect
                key={index}
                x={(hx as number) - 3.5}
                y={(hy as number) - 3.5}
                width={7}
                height={7}
                fill="#5aa0e6"
                stroke="#0e1116"
                strokeWidth={1}
              />
            ))
          : null}
      </g>
    );
  }

  return (
    <div
      className={`scr-canvas-focus ${className ?? ""}`}
      style={{ width: "100%", ...style }}
      tabIndex={0}
      onKeyDown={onKeyDown}
      aria-label={ariaLabel}
      data-testid="screen-canvas"
    >
      <svg
        ref={svgRef}
        viewBox={`0 0 ${CANVAS_W} ${CANVAS_H}`}
        width="100%"
        height="100%"
        role="img"
        aria-label={ariaLabel}
        style={{
          display: "block",
          width: "100%",
          aspectRatio: `${CANVAS_W} / ${CANVAS_H}`,
          background,
          borderRadius: 3,
          border: "1px solid var(--border-strong, #404040)",
          touchAction: "none",
          userSelect: "none",
        }}
        onPointerMove={onPointerMove}
        onPointerUp={(event) => finishDrag(event, false)}
        onPointerCancel={(event) => finishDrag(event, true)}
        onPointerDown={(event) => {
          if (event.target === event.currentTarget) onSelect?.(null);
        }}
      >
        <rect x={0} y={0} width={CANVAS_W} height={CANVAS_H} fill="transparent" onPointerDown={() => onSelect?.(null)} />
        {guides}
        {layout.overlays.map(renderOverlay)}
        {showGuides
          ? overlapRects.map((r, index) => (
              <rect
                key={`ov-${index}`}
                x={toSvgX(r.left)}
                y={toSvgY(r.top)}
                width={widthPx(rectWidth(r))}
                height={heightPx(rectHeight(r))}
                fill="rgba(224,163,63,0.22)"
                stroke="rgba(224,163,63,0.7)"
                strokeWidth={1}
                strokeDasharray="3 3"
                vectorEffect="non-scaling-stroke"
                pointerEvents="none"
              />
            ))
          : null}
        {selectionNode}
      </svg>
    </div>
  );
}

function rectIsEmptyLayout(layout: OverlayLayout): boolean {
  return rectWidth(layout.rect) <= 0 || rectHeight(layout.rect) <= 0;
}
