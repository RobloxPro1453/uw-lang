// UI calibration table bridge (U08, STD_UI_TASARIM §7).
//
// The JSON is generated from `crates/uw_core/std/ui.uw` (`ui_dx_*`, `ui_w1_*`, `ui_h1_*`,
// `screen_w`, `screen_h`, `px_aspect`, `text_color`) by `tools/gen_editor_assets.py`; the
// simulator (`uw_sim::ui`) and this canvas read the same constants. No measured number is
// repeated by hand in the screen panel: everything goes through this module.

import rawCalibration from "../../generated/uiCalibration.json" with { type: "json" };

export interface UiCalibration {
  schema: number;
  source: string;
  generator: string;
  screen_w: number;
  screen_h: number;
  px_aspect: number;
  text_color: string;
  dx: Record<string, number>;
  w1: Record<string, number>;
  h1: Record<string, number>;
}

export const CALIBRATION: UiCalibration = rawCalibration as UiCalibration;

/** Canvas size in viewBox pixels: the 1000×750 screen coordinate space (y up from 0). */
export const CANVAS_W = 1000;
export const CANVAS_H = 750;

export function parseHexColour(text: string): number | null {
  const match = /^#([0-9A-Fa-f]{6})$/.exec(text.trim());
  return match ? Number.parseInt(match[1] as string, 16) : null;
}

/** `0xRRGGBB` as `#RRGGBB`. */
export function hexColour(rgb: number): string {
  return `#${(rgb & 0xffffff).toString(16).padStart(6, "0").toUpperCase()}`;
}

/** Calibration key for the engine dx shift of an overlay kind (`progress` shares the slider's). */
export function dxKey(kind: string): string | undefined {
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
    case "game_button":
      return "game_button";
    default:
      return undefined;
  }
}

/** Calibration key for size-1 width (`check_box` is stored as `checkbox` in std/ui.uw). */
export function w1Key(kind: string): string | undefined {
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
      return undefined;
  }
}

/** Calibration key for size-1 height; the same suffixes as w1. */
export function h1Key(kind: string): string | undefined {
  return w1Key(kind);
}

/** Engine left shift for an overlay kind: visible left edge = written x − dx. */
export function dxFor(cal: UiCalibration, kind: string): number {
  const key = dxKey(kind);
  return key ? (cal.dx[key] ?? 0) : 0;
}

/** Size-1 visible width of a kind when the calibration measures it. */
export function w1For(cal: UiCalibration, kind: string): number | undefined {
  const key = w1Key(kind);
  return key ? cal.w1[key] : undefined;
}

/** Size-1 visible height of a kind when the calibration measures it. */
export function h1For(cal: UiCalibration, kind: string): number | undefined {
  const key = h1Key(kind);
  return key ? cal.h1[key] : undefined;
}

/** True when the kind draws a text string (its effective text colour is meaningful). */
export function drawsText(kind: string): boolean {
  return [
    "text",
    "button",
    "game_button",
    "in_game_button",
    "text_box",
    "combo_button",
    "combo_label",
    "simple_text_box",
    "number_box",
    "listbox",
  ].includes(kind);
}

/** Bare text drawn directly over lower layers (`text`, `button` — O1/O2). */
export function isBareText(kind: string): boolean {
  return kind === "text" || kind === "button";
}

/** False for kinds whose written `size` is ignored or harmful (O3, O10, O15). */
export function honorsSize(kind: string): boolean {
  return !["game_button", "in_game_button", "number_box", "listbox"].includes(kind);
}

/** False for kinds whose written `color` is ignored (O10, O15). */
export function honorsColor(kind: string): boolean {
  return kind !== "number_box" && kind !== "listbox";
}

/** False for kinds whose written `alpha` is ignored (O10, O15). */
export function honorsAlpha(kind: string): boolean {
  return kind !== "number_box" && kind !== "listbox";
}

/** Pure WCAG relative luminance of `0xRRGGBB`: 0 black, 1 white. */
export function relativeLuminance(rgb: number): number {
  const channel = (shift: number): number => {
    const s = ((rgb >> shift) & 0xff) / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0);
}

export const DARK_BACKGROUND_LUMINANCE = 0.25;

/** True when a colour counts as a dark background (luminance below 0.25). */
export function isDarkColour(rgb: number): boolean {
  return relativeLuminance(rgb) < DARK_BACKGROUND_LUMINANCE;
}
