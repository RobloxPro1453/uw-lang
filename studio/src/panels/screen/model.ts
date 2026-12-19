// Screen layout model (U08, port of `crates/uw_sim/src/ui.rs` from U07, same calibration table).
//
// One pure module used by both the Screen panel and the Story Atelier preview canvas: it turns
// raw overlay records (kind, written position/size/color/alpha, text, flags, container, display)
// into visible rectangles in screen units (`x` 0..screen_w across, `y` 0..screen_h up from the
// bottom) and reports the three layout defects: offscreen spills, overlapping content parts and
// black bare text over a dark background. The constants marked "estimate" mirror U07's estimates;
// measured values come from `uiCalibration.json` (`crates/uw_core/std/ui.uw`).

import {
  CALIBRATION,
  dxFor,
  drawsText,
  honorsAlpha,
  honorsColor,
  honorsSize,
  isBareText,
  isDarkColour,
  type UiCalibration,
} from "./calibration.ts";

export const GEOMETRY_EPSILON = 1e-6;
const MICROS_PER_SCREEN_UNIT = 1_000_000;

/** Estimated text cell width per character at size 1 in screen units (U07 estimate). */
export const TEXT_CHAR_WIDTH = 0.008;
/** Estimated single text line height at size 1 (U07 estimate). */
export const TEXT_LINE_HEIGHT = 0.018;

const SLIDER_HEIGHT = 0.015; // O9/O17 ~15 units at size 1
const TEXT_BOX_HEIGHT = 0.03; // O11 ~30 units at size 1
const COMBO_BUTTON_HEIGHT = 0.025; // estimate
const COMBO_LABEL_HEIGHT = 0.02; // estimate
const SIMPLE_TEXT_BOX_WIDTH = 0.285; // estimate
const SIMPLE_TEXT_BOX_HEIGHT = TEXT_BOX_HEIGHT;
const NUMBER_BOX_WIDTH = 0.05; // O10 ~50 units at size 1
const NUMBER_BOX_HEIGHT = 0.025; // O10 ~25 units at size 1
const MESH_UNIT = 0.02; // 1/50 screen unit per size unit (white_plane)
const ITEM_MESH_WIDTH = 0.08; // estimate
const ITEM_MESH_HEIGHT = 0.08; // estimate
const TABLEAU_WIDTH = 0.155; // O7
const TABLEAU_HEIGHT = 0.28; // O7
const IMAGE_BUTTON_WIDTH = MESH_UNIT; // estimate
const IMAGE_BUTTON_HEIGHT = MESH_UNIT; // estimate
const DOMINANT_OPACITY = 0.5;

/** Source position statement found by the backend (`screen_project_screens`). */
export interface EditablePosition {
  file: string;
  line: number;
  target: string;
  sourceKind: "position" | "call" | string;
  oldX: number;
  oldY: number;
  statement: string;
  function?: string | null;
  inBranch?: boolean;
  overlayKind?: string;
  overlayText?: string;
}

/** Raw overlay state as returned by the backend or built by a preview caller. */
export interface OverlayInput {
  id?: number;
  layer: number;
  kind: string;
  text: string;
  /** Written position (before dx compensation), screen units. */
  position: { x: number; y: number };
  /** Written size, screen units (0, 0) when no size was written. */
  size: { x: number; y: number };
  color: number;
  colorSet: boolean;
  alpha: number;
  alphaSet: boolean;
  flags?: number;
  container?: number;
  display: boolean;
  dx?: number;
  edit?: EditablePosition | null;
  editBlocked?: string | null;
}

export interface UiRect {
  left: number;
  bottom: number;
  right: number;
  top: number;
}

export function rect(left: number, bottom: number, right: number, top: number): UiRect {
  return { left, bottom, right, top };
}

export function rectWidth(r: UiRect): number {
  return Math.max(0, r.right - r.left);
}

export function rectHeight(r: UiRect): number {
  return Math.max(0, r.top - r.bottom);
}

export function rectArea(r: UiRect): number {
  return rectWidth(r) * rectHeight(r);
}

export function rectIsEmpty(r: UiRect): boolean {
  return rectWidth(r) <= GEOMETRY_EPSILON || rectHeight(r) <= GEOMETRY_EPSILON;
}

export function rectIntersection(a: UiRect, b: UiRect): UiRect | null {
  const left = Math.max(a.left, b.left);
  const bottom = Math.max(a.bottom, b.bottom);
  const right = Math.min(a.right, b.right);
  const top = Math.min(a.top, b.top);
  if (right - left > GEOMETRY_EPSILON && top - bottom > GEOMETRY_EPSILON) {
    return { left, bottom, right, top };
  }
  return null;
}

export function rectIntersects(a: UiRect, b: UiRect): boolean {
  return rectIntersection(a, b) !== null;
}

export function rectContainsRect(outer: UiRect, inner: UiRect): boolean {
  return (
    outer.left <= inner.left + GEOMETRY_EPSILON &&
    outer.bottom <= inner.bottom + GEOMETRY_EPSILON &&
    outer.right >= inner.right - GEOMETRY_EPSILON &&
    outer.top >= inner.top - GEOMETRY_EPSILON
  );
}

export function rectStrictlyContains(outer: UiRect, inner: UiRect): boolean {
  return rectContainsRect(outer, inner) && rectArea(outer) > rectArea(inner) + GEOMETRY_EPSILON;
}

export function rectContainsPoint(r: UiRect, x: number, y: number): boolean {
  return (
    x >= r.left - GEOMETRY_EPSILON &&
    x <= r.right + GEOMETRY_EPSILON &&
    y >= r.bottom - GEOMETRY_EPSILON &&
    y <= r.top + GEOMETRY_EPSILON
  );
}

export interface OverlayLayout {
  id: number;
  layer: number;
  kind: string;
  text: string;
  rect: UiRect;
  visible: boolean;
  scale: [number, number];
  sizeHonored: boolean;
  colorHonored: boolean;
  alphaHonored: boolean;
  textColor: number | null;
  bareText: boolean;
  background: number | null;
  onDarkBackground: boolean;
  /** Written position and dx (for editing / tooltips). */
  writtenX: number;
  writtenY: number;
  dx: number;
  source: OverlayInput;
}

export type Side = "left" | "right" | "bottom" | "top";

export interface Offscreen {
  id: number;
  layer: number;
  kind: string;
  text: string;
  rect: UiRect;
  sides: Side[];
}

export interface Overlap {
  below: number;
  above: number;
  belowKind: string;
  aboveKind: string;
  belowText: string;
  aboveText: string;
  intersection: UiRect;
}

export interface BlackOnDark {
  id: number;
  layer: number;
  kind: string;
  text: string;
  rect: UiRect;
  textColor: number;
  background: number;
}

export interface ScreenLayout {
  overlays: OverlayLayout[];
  offscreen: Offscreen[];
  overlaps: Overlap[];
  blackOnDark: BlackOnDark[];
}

export function visibleCount(layout: ScreenLayout): number {
  return layout.overlays.filter((o) => o.visible).length;
}

export function hasIssues(layout: ScreenLayout): boolean {
  return layout.offscreen.length > 0 || layout.overlaps.length > 0 || layout.blackOnDark.length > 0;
}

export function overlayById(layout: ScreenLayout, id: number): OverlayLayout | undefined {
  return layout.overlays.find((o) => o.id === id);
}

function micros(value: number): number {
  return Math.round(value * MICROS_PER_SCREEN_UNIT);
}

function rgb24(color: number): number {
  return (color >>> 0) & 0xffffff;
}

function textNatural(text: string): [number, number] {
  if (text.length === 0) return [0, 0];
  let lines = 0;
  let widest = 0;
  for (const line of text.split(/[\^\n]/)) {
    lines += 1;
    const chars = Array.from(line).length;
    if (chars > widest) widest = chars;
  }
  return [widest * TEXT_CHAR_WIDTH, lines * TEXT_LINE_HEIGHT];
}

interface Geometry {
  left: number;
  bottom: number;
  width: number;
  height: number;
  scale: [number, number];
  sizeHonored: boolean;
  colorHonored: boolean;
  alphaHonored: boolean;
}

function geometryAt(cal: UiCalibration, overlay: OverlayInput, left: number, bottom: number): Geometry {
  const sizeXum = micros(overlay.size.x);
  const sizeYum = micros(overlay.size.y);
  const sizeSet = sizeXum !== 0 || sizeYum !== 0;
  const rawScale: [number, number] = sizeSet
    ? [Math.max(0, sizeXum / MICROS_PER_SCREEN_UNIT), Math.max(0, sizeYum / MICROS_PER_SCREEN_UNIT)]
    : [1, 1];
  const kind = overlay.kind;
  const natural = (sx: number, sy: number): [number, number] => {
    const [tw, th] = textNatural(overlay.text);
    return [tw * sx, th * sy];
  };
  const calibrated = (
    sx: number,
    sy: number,
    fallbackW: number,
    fallbackH: number,
  ): [number, number] => {
    const w = cal.w1[w1KeyOf(kind)] ?? fallbackW;
    const h = cal.h1[h1KeyOf(kind)] ?? fallbackH;
    return [w * sx, h * sy];
  };
  let width: number;
  let height: number;
  let scale: [number, number];
  switch (kind) {
    case "text": {
      const flags = overlay.flags ?? 0;
      if (overlay.text.length === 0 && sizeSet && flags !== 0) {
        // `ui.scrollable_at`: an empty scrollable text container carries its area in `size`.
        width = rawScale[0];
        height = rawScale[1];
        scale = rawScale;
      } else {
        [width, height] = natural(rawScale[0], rawScale[1]);
        scale = rawScale;
      }
      break;
    }
    case "button": {
      [width, height] = natural(rawScale[0], rawScale[1]);
      scale = rawScale;
      break;
    }
    case "game_button":
    case "in_game_button": {
      // O3: written size breaks the drawing; natural size, scale (1, 1).
      [width, height] = natural(1, 1);
      scale = [1, 1];
      break;
    }
    case "text_box": {
      [width, height] = calibrated(rawScale[0], rawScale[1], 0.285, TEXT_BOX_HEIGHT);
      scale = rawScale;
      break;
    }
    case "combo_button": {
      [width, height] = calibrated(rawScale[0], rawScale[1], 0.25, COMBO_BUTTON_HEIGHT);
      scale = rawScale;
      break;
    }
    case "combo_label": {
      [width, height] = calibrated(rawScale[0], rawScale[1], 0.316, COMBO_LABEL_HEIGHT);
      scale = rawScale;
      break;
    }
    case "check_box": {
      [width, height] = calibrated(rawScale[0], rawScale[1], 0.018, 0.025);
      scale = rawScale;
      break;
    }
    case "listbox": {
      // O15: size/color/alpha are ineffective; always the natural size-1 box.
      [width, height] = calibrated(1, 1, 0.226, 0.087);
      scale = [1, 1];
      break;
    }
    case "number_box": {
      // O10: size/color/alpha are ineffective; always the natural box.
      width = NUMBER_BOX_WIDTH;
      height = NUMBER_BOX_HEIGHT;
      scale = [1, 1];
      break;
    }
    case "slider":
    case "progress": {
      [width, height] = calibrated(rawScale[0], rawScale[1], 0.262, SLIDER_HEIGHT);
      scale = rawScale;
      break;
    }
    case "simple_text_box": {
      width = SIMPLE_TEXT_BOX_WIDTH * rawScale[0];
      height = SIMPLE_TEXT_BOX_HEIGHT * rawScale[1];
      scale = rawScale;
      break;
    }
    case "mesh": {
      width = MESH_UNIT * rawScale[0];
      height = MESH_UNIT * rawScale[1];
      scale = rawScale;
      break;
    }
    case "mesh_with_item_id": {
      width = ITEM_MESH_WIDTH * rawScale[0];
      height = ITEM_MESH_HEIGHT * rawScale[1];
      scale = rawScale;
      break;
    }
    case "image_button": {
      width = IMAGE_BUTTON_WIDTH * rawScale[0];
      height = IMAGE_BUTTON_HEIGHT * rawScale[1];
      scale = rawScale;
      break;
    }
    case "mesh_with_tableau_material":
    case "image_button_with_tableau_material": {
      width = TABLEAU_WIDTH * rawScale[0];
      height = TABLEAU_HEIGHT * rawScale[1];
      scale = rawScale;
      break;
    }
    default: {
      width = 0;
      height = 0;
      scale = rawScale;
    }
  }
  return {
    left,
    bottom,
    width,
    height,
    scale,
    sizeHonored: honorsSize(kind),
    colorHonored: honorsColor(kind),
    alphaHonored: honorsAlpha(kind),
  };
}

// Local calibration-key lookups for geometry (kept here so the switch above reads like ui.rs).
function w1KeyOf(kind: string): string {
  switch (kind) {
    case "slider":
    case "progress":
      return "slider";
    case "text_box":
      return "text_box";
    case "combo_button":
      return "combo_button";
    case "combo_label":
      return "combo_label";
    case "check_box":
      return "checkbox";
    case "listbox":
      return "listbox";
    default:
      return "";
  }
}

function h1KeyOf(kind: string): string {
  return w1KeyOf(kind);
}

/** Visible rectangle of one overlay without container offset (dx included). */
export function visibleRect(cal: UiCalibration, overlay: OverlayInput): UiRect {
  const left = micros(overlay.position.x) / MICROS_PER_SCREEN_UNIT - dxFor(cal, overlay.kind);
  const bottom = micros(overlay.position.y) / MICROS_PER_SCREEN_UNIT;
  const g = geometryAt(cal, overlay, left, bottom);
  return rect(g.left, g.bottom, g.left + g.width, g.bottom + g.height);
}

function resolveOrigin(
  cal: UiCalibration,
  overlays: OverlayInput[],
  byLayer: Map<number, number>,
  index: number,
  memo: Map<number, [number, number]>,
  visiting: number[],
): [number, number] {
  const overlay = overlays[index] as OverlayInput;
  const found = memo.get(overlay.layer);
  if (found) return found;
  const dx = dxFor(cal, overlay.kind);
  const baseLeft = micros(overlay.position.x) / MICROS_PER_SCREEN_UNIT - dx;
  const baseBottom = micros(overlay.position.y) / MICROS_PER_SCREEN_UNIT;
  let origin: [number, number] = [baseLeft, baseBottom];
  const container = overlay.container ?? -1;
  if (
    container > 0 &&
    container !== overlay.layer &&
    !visiting.includes(overlay.layer) &&
    !visiting.includes(container)
  ) {
    const parentIndex = byLayer.get(container);
    if (parentIndex !== undefined) {
      visiting.push(overlay.layer);
      const parent = resolveOrigin(cal, overlays, byLayer, parentIndex, memo, visiting);
      visiting.pop();
      origin = [parent[0] + baseLeft, parent[1] + baseBottom];
    }
  }
  memo.set(overlay.layer, origin);
  return origin;
}

function components(rgb: number): [number, number, number] {
  return [
    ((rgb >> 16) & 0xff) / 255,
    ((rgb >> 8) & 0xff) / 255,
    (rgb & 0xff) / 255,
  ];
}

function pack(rgb: [number, number, number]): number {
  const byte = (v: number): number => Math.round(Math.min(1, Math.max(0, v)) * 255);
  return (byte(rgb[0]) << 16) | (byte(rgb[1]) << 8) | byte(rgb[2]);
}

function blend(dst: [number, number, number], src: [number, number, number], opacity: number): [number, number, number] {
  const op = Math.min(1, Math.max(0, opacity));
  return [
    dst[0] * (1 - op) + src[0] * op,
    dst[1] * (1 - op) + src[1] * op,
    dst[2] * (1 - op) + src[2] * op,
  ];
}

function solidFill(overlay: OverlayInput): [number, number] | null {
  if (overlay.kind === "mesh") {
    const colour = overlay.colorSet || overlay.color !== 0 ? rgb24(overlay.color) : 0xffffff;
    const opacity =
      overlay.alphaSet || overlay.alpha !== 0
        ? Math.min(1, Math.max(0, overlay.alpha / 255))
        : 1;
    return [colour, opacity];
  }
  if (overlay.kind === "listbox") return [0x000000, 1];
  return null;
}

function backgroundAt(
  overlays: OverlayInput[],
  rects: UiRect[],
  shown: boolean[],
  index: number,
  x: number,
  y: number,
): number | null {
  let background: [number, number, number] | null = null;
  for (let lower = 0; lower < index; lower++) {
    if (!shown[lower] || rectIsEmpty(rects[lower] as UiRect)) continue;
    if (!rectContainsPoint(rects[lower] as UiRect, x, y)) continue;
    const fill = solidFill(overlays[lower] as OverlayInput);
    if (!fill) continue;
    const [colour, opacity] = fill;
    if (opacity <= 0) continue;
    const src = components(colour);
    if (background) {
      background = blend(background, src, opacity);
    } else {
      background = opacity >= DOMINANT_OPACITY - GEOMETRY_EPSILON ? src : null;
      if (background === null) continue;
    }
  }
  return background ? pack(background) : null;
}

/** Lays out one screen's overlays and returns visible rectangles plus layout findings. */
export function layoutOverlays(
  cal: UiCalibration,
  input: ReadonlyArray<OverlayInput>,
): ScreenLayout {
  const list = input
    .map((overlay, index) => ({ overlay, index }))
    .sort((a, b) => a.overlay.layer - b.overlay.layer || a.index - b.index)
    .map((item) => item.overlay);
  const byLayer = new Map<number, number>();
  list.forEach((overlay, index) => {
    if (!byLayer.has(overlay.layer)) byLayer.set(overlay.layer, index);
  });
  const memo = new Map<number, [number, number]>();
  const origins = list.map((_, index) => resolveOrigin(cal, list, byLayer, index, memo, []));
  const geometries: Geometry[] = [];
  const rects: UiRect[] = [];
  const shown: boolean[] = [];
  list.forEach((overlay, index) => {
    const origin = origins[index] as [number, number];
    const g = geometryAt(cal, overlay, origin[0], origin[1]);
    const r = rect(g.left, g.bottom, g.left + g.width, g.bottom + g.height);
    geometries.push(g);
    rects.push(r);
    shown.push(overlay.display && !rectIsEmpty(r));
  });

  const overlays: OverlayLayout[] = list.map((overlay, index) => {
    const r = rects[index] as UiRect;
    const g = geometries[index] as Geometry;
    let background: number | null = null;
    if (!rectIsEmpty(r)) {
      const cx = (r.left + r.right) / 2;
      const cy = (r.bottom + r.top) / 2;
      background = backgroundAt(list, rects, shown, index, cx, cy);
    }
    let textColor: number | null = null;
    if (drawsText(overlay.kind)) {
      if (!honorsColor(overlay.kind)) {
        textColor = 0x000000; // O10/O15: colour ineffective, engine default
      } else if (overlay.colorSet || overlay.color !== 0) {
        textColor = rgb24(overlay.color);
      } else {
        textColor = 0x000000; // unset colour is the engine default black (O1)
      }
    }
    return {
      id: overlay.layer,
      layer: overlay.layer,
      kind: overlay.kind,
      text: overlay.text,
      rect: r,
      visible: shown[index] as boolean,
      scale: g.scale,
      sizeHonored: g.sizeHonored,
      colorHonored: g.colorHonored,
      alphaHonored: g.alphaHonored,
      textColor,
      bareText: isBareText(overlay.kind),
      background,
      onDarkBackground: background !== null ? isDarkColour(background) : false,
      writtenX: micros(overlay.position.x) / MICROS_PER_SCREEN_UNIT,
      writtenY: micros(overlay.position.y) / MICROS_PER_SCREEN_UNIT,
      dx: dxFor(cal, overlay.kind),
      source: overlay,
    };
  });

  const offscreen: Offscreen[] = [];
  for (const layout of overlays) {
    if (!layout.visible) continue;
    const r = layout.rect;
    const sides: Side[] = [];
    if (r.left < -GEOMETRY_EPSILON) sides.push("left");
    if (r.right > cal.screen_w + GEOMETRY_EPSILON) sides.push("right");
    if (r.bottom < -GEOMETRY_EPSILON) sides.push("bottom");
    if (r.top > cal.screen_h + GEOMETRY_EPSILON) sides.push("top");
    if (sides.length > 0) {
      offscreen.push({
        id: layout.id,
        layer: layout.layer,
        kind: layout.kind,
        text: layout.text,
        rect: r,
        sides,
      });
    }
  }

  const overlaps: Overlap[] = [];
  for (let i = 0; i < overlays.length; i++) {
    const a = overlays[i] as OverlayLayout;
    if (!a.visible || a.kind === "mesh") continue;
    for (let j = i + 1; j < overlays.length; j++) {
      const b = overlays[j] as OverlayLayout;
      if (!b.visible || b.kind === "mesh") continue;
      if (rectStrictlyContains(a.rect, b.rect) || rectStrictlyContains(b.rect, a.rect)) continue;
      const intersection = rectIntersection(a.rect, b.rect);
      if (intersection) {
        overlaps.push({
          below: a.id,
          above: b.id,
          belowKind: a.kind,
          aboveKind: b.kind,
          belowText: a.text,
          aboveText: b.text,
          intersection,
        });
      }
    }
  }

  const blackOnDark: BlackOnDark[] = [];
  for (const layout of overlays) {
    if (
      !layout.visible ||
      !layout.bareText ||
      layout.text.length === 0 ||
      layout.textColor !== 0x000000 ||
      !layout.onDarkBackground
    ) {
      continue;
    }
    if (layout.background === null) continue;
    blackOnDark.push({
      id: layout.id,
      layer: layout.layer,
      kind: layout.kind,
      text: layout.text,
      rect: layout.rect,
      textColor: 0x000000,
      background: layout.background,
    });
  }

  return { overlays, offscreen, overlaps, blackOnDark };
}

/** Lays out overlays against the default generated calibration. */
export function layoutScreen(input: ReadonlyArray<OverlayInput>): ScreenLayout {
  return layoutOverlays(CALIBRATION, input);
}

// ---------------------------------------------------------------------------
// Story Atelier preview bridge: build raw overlay records for the shared canvas without
// touching S11 files. `PreviewTab` can map its dialog/menu items to these records.
// ---------------------------------------------------------------------------

export interface PreviewOverlaySpec {
  kind: string;
  x: number;
  y: number;
  text?: string;
  sizeX?: number;
  sizeY?: number;
  color?: number;
  alpha?: number;
  layer?: number;
  display?: boolean;
}

/** Builds a raw overlay list (in list order as paint layers) for the shared preview canvas. */
export function previewOverlays(specs: ReadonlyArray<PreviewOverlaySpec>): OverlayInput[] {
  return specs.map((spec, index) => {
    const layer = spec.layer ?? index + 1;
    const hasColor = spec.color !== undefined;
    const hasAlpha = spec.alpha !== undefined;
    return {
      id: layer,
      layer,
      kind: spec.kind,
      text: spec.text ?? "",
      position: { x: spec.x, y: spec.y },
      size: { x: spec.sizeX ?? 0, y: spec.sizeY ?? 0 },
      color: spec.color ?? 0,
      colorSet: hasColor,
      alpha: spec.alpha ?? 255,
      alphaSet: hasAlpha,
      flags: 0,
      container: -1,
      display: spec.display ?? true,
      edit: null,
      editBlocked: "preview",
    };
  });
}

// ---------------------------------------------------------------------------
// Display helpers shared by the panel and the canvas
// ---------------------------------------------------------------------------

export const KIND_LABELS: Record<string, string> = {
  text: "Yazı",
  button: "Düğme (düz yazı)",
  game_button: "Oyun düğmesi",
  in_game_button: "Oyun içi düğme",
  mesh: "Mesh / panel",
  mesh_with_item_id: "Eşya resmi",
  mesh_with_tableau_material: "Portre (tableau)",
  image_button: "Resimli düğme",
  image_button_with_tableau_material: "Resimli portre düğmesi",
  check_box: "Onay kutusu",
  slider: "Kaydırıcı",
  progress: "İlerleme çubuğu",
  text_box: "Metin kutusu",
  simple_text_box: "Basit metin kutusu",
  number_box: "Sayı kutusu",
  listbox: "Liste kutusu",
  combo_button: "Açılır kutu",
  combo_label: "Açılır etiket",
};

export function kindLabel(kind: string): string {
  return KIND_LABELS[kind] ?? kind;
}

export const PAGE_SIZE = 16;

export function pageCount(total: number, pageSize: number = PAGE_SIZE): number {
  return Math.max(1, Math.ceil(total / pageSize));
}

export function clampPage(page: number, total: number, pageSize: number = PAGE_SIZE): number {
  return Math.min(Math.max(0, page), pageCount(total, pageSize) - 1);
}

export function pageSlice<T>(items: ReadonlyArray<T>, page: number, pageSize: number = PAGE_SIZE): T[] {
  const p = clampPage(page, items.length, pageSize);
  return items.slice(p * pageSize, (p + 1) * pageSize);
}
