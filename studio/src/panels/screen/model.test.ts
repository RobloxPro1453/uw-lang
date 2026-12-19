import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import {
  CALIBRATION,
  hexColour,
  dxFor,
  h1For,
  honorsAlpha,
  honorsColor,
  honorsSize,
  isDarkColour,
  parseHexColour,
  relativeLuminance,
  w1For,
} from "./calibration.ts";
import {
  GEOMETRY_EPSILON,
  clampPage,
  layoutOverlays,
  layoutScreen,
  pageCount,
  pageSlice,
  previewOverlays,
  rectHeight,
  rectWidth,
  visibleRect,
  type OverlayInput,
} from "./model.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

function close(actual: number, expected: number, eps = 1e-9): void {
  assert.ok(Math.abs(actual - expected) <= eps, `expected ${expected}, got ${actual}`);
}

function ov(partial: Partial<OverlayInput> & { kind: string }): OverlayInput {
  return {
    layer: 1,
    text: "",
    position: { x: 0, y: 0 },
    size: { x: 0, y: 0 },
    color: 0,
    colorSet: false,
    alpha: 0,
    alphaSet: false,
    flags: 0,
    container: -1,
    display: true,
    ...partial,
  } as OverlayInput;
}

test("generated calibration json matches the simulator copy byte for byte", () => {
  const studio = resolve(HERE, "../../generated/uiCalibration.json");
  const sim = resolve(HERE, "../../../../crates/uw_sim/data/ui_calibration.json");
  assert.deepEqual(readFileSync(studio), readFileSync(sim));
});

test("calibration exposes the measured std/ui.uw constants", () => {
  assert.equal(CALIBRATION.schema, 1);
  assert.equal(CALIBRATION.source, "crates/uw_core/std/ui.uw");
  close(CALIBRATION.screen_w, 1);
  close(CALIBRATION.screen_h, 0.75);
  close(CALIBRATION.px_aspect, 0.75);
  assert.equal(CALIBRATION.text_color, "#FFFFFF");
  close(dxFor(CALIBRATION, "slider"), 0.125);
  close(dxFor(CALIBRATION, "progress"), 0.125);
  close(dxFor(CALIBRATION, "text_box"), 0.144);
  close(dxFor(CALIBRATION, "combo_button"), 0.109);
  close(dxFor(CALIBRATION, "combo_label"), 0.164);
  close(dxFor(CALIBRATION, "game_button"), 0.074);
  for (const kind of ["text", "button", "mesh", "number_box", "listbox", "check_box", "in_game_button"]) {
    assert.equal(dxFor(CALIBRATION, kind), 0, kind);
  }
  close(w1For(CALIBRATION, "slider") ?? -1, 0.262);
  close(w1For(CALIBRATION, "text_box") ?? -1, 0.285);
  close(w1For(CALIBRATION, "combo_button") ?? -1, 0.25);
  close(w1For(CALIBRATION, "combo_label") ?? -1, 0.316);
  close(w1For(CALIBRATION, "check_box") ?? -1, 0.018);
  close(w1For(CALIBRATION, "listbox") ?? -1, 0.226);
  close(h1For(CALIBRATION, "check_box") ?? -1, 0.025);
  close(h1For(CALIBRATION, "listbox") ?? -1, 0.087);
});

test("helper guards mirror UI_KALIBRASYON rules", () => {
  assert.equal(honorsSize("game_button"), false);
  assert.equal(honorsSize("in_game_button"), false);
  assert.equal(honorsSize("number_box"), false);
  assert.equal(honorsSize("listbox"), false);
  assert.equal(honorsSize("text_box"), true);
  assert.equal(honorsColor("number_box"), false);
  assert.equal(honorsAlpha("listbox"), false);
  assert.equal(honorsColor("text"), true);
  assert.equal(honorsAlpha("mesh"), true);
  assert.equal(hexColour(0x14100c), "#14100C");
  assert.equal(parseHexColour("#e8d9a0"), 0xe8d9a0);
  assert.equal(parseHexColour("nope"), null);
  assert.ok(isDarkColour(0x14100c));
  assert.ok(!isDarkColour(0xffffff));
  close(relativeLuminance(0x000000), 0);
  close(relativeLuminance(0xffffff), 1);
});

test("dx compensation shifts the visible left edge for shifted kinds only", () => {
  close(visibleRect(CALIBRATION, ov({ kind: "text", text: "A", position: { x: 0.2, y: 0.3 } })).left, 0.2);
  close(visibleRect(CALIBRATION, ov({ kind: "slider", position: { x: 0.3, y: 0.4 } })).left, 0.175);
  close(visibleRect(CALIBRATION, ov({ kind: "progress", position: { x: 0.3, y: 0.4 } })).left, 0.175);
  close(visibleRect(CALIBRATION, ov({ kind: "text_box", position: { x: 0.5, y: 0.4 } })).left, 0.356);
  close(visibleRect(CALIBRATION, ov({ kind: "combo_button", position: { x: 0.3, y: 0.4 } })).left, 0.191);
  close(visibleRect(CALIBRATION, ov({ kind: "combo_label", position: { x: 0.3, y: 0.4 } })).left, 0.136);
  close(visibleRect(CALIBRATION, ov({ kind: "game_button", text: "Start", position: { x: 0.3, y: 0.4 } })).left, 0.226);
  close(visibleRect(CALIBRATION, ov({ kind: "text_box", position: { x: 0.5, y: 0.4 } })).bottom, 0.4);
});

test("w1/h1 sized kinds scale by the written size", () => {
  const slider = visibleRect(CALIBRATION, ov({ kind: "slider", size: { x: 2, y: 3 } }));
  close(rectWidth(slider), 0.524);
  close(rectHeight(slider), 0.045);
  const textBox = visibleRect(CALIBRATION, ov({ kind: "text_box", size: { x: 2, y: 1 } }));
  close(rectWidth(textBox), 0.57);
  close(rectHeight(textBox), 0.03);
  const combo = visibleRect(CALIBRATION, ov({ kind: "combo_button", size: { x: 1, y: 2 } }));
  close(rectWidth(combo), 0.25);
  close(rectHeight(combo), 0.05);
  const check = visibleRect(CALIBRATION, ov({ kind: "check_box", size: { x: 5, y: 5 } }));
  close(rectWidth(check), 0.09);
  close(rectHeight(check), 0.125);
  const mesh = visibleRect(CALIBRATION, ov({ kind: "mesh", size: { x: 10, y: 20 } }));
  close(rectWidth(mesh), 0.2);
  close(rectHeight(mesh), 0.4);
  const portrait = visibleRect(CALIBRATION, ov({ kind: "mesh_with_tableau_material", size: { x: 0.35, y: 0.35 } }));
  close(rectWidth(portrait), 0.155 * 0.35);
  close(rectHeight(portrait), 0.28 * 0.35);
});

test("game_button, number_box and listbox ignore written size", () => {
  const game = layoutOverlays(CALIBRATION, [
    ov({ kind: "game_button", text: "Oyna", size: { x: 3, y: 3 } }),
  ]).overlays[0]!;
  assert.equal(game.sizeHonored, false);
  assert.deepEqual(game.scale, [1, 1]);
  close(rectWidth(game.rect), 4 * 0.008);
  close(rectHeight(game.rect), 0.018);

  const numberBox = layoutOverlays(CALIBRATION, [
    ov({ kind: "number_box", size: { x: 10, y: 10 }, colorSet: true, color: 0xffffff, alphaSet: true, alpha: 255 }),
  ]).overlays[0]!;
  assert.equal(numberBox.sizeHonored, false);
  assert.equal(numberBox.colorHonored, false);
  assert.equal(numberBox.alphaHonored, false);
  assert.deepEqual(numberBox.scale, [1, 1]);
  close(rectWidth(numberBox.rect), 0.05);
  close(rectHeight(numberBox.rect), 0.025);
  assert.equal(numberBox.textColor, 0x000000, "colour is ineffective: engine default");

  const listbox = layoutOverlays(CALIBRATION, [
    ov({ kind: "listbox", size: { x: 4, y: 4 }, colorSet: true, color: 0xffffff, alphaSet: true, alpha: 10 }),
  ]).overlays[0]!;
  assert.equal(listbox.sizeHonored, false);
  assert.equal(listbox.colorHonored, false);
  assert.equal(listbox.alphaHonored, false);
  close(rectWidth(listbox.rect), 0.226);
  close(rectHeight(listbox.rect), 0.087);
  assert.equal(listbox.textColor, 0x000000);
  assert.equal(listbox.background, null, "only one overlay: its own fill is beneath it");
});

test("text natural geometry, line breaks and the scrollable empty container", () => {
  const plain = visibleRect(CALIBRATION, ov({ kind: "text", text: "Hello" }));
  close(rectWidth(plain), 5 * 0.008);
  close(rectHeight(plain), 0.018);
  const scaled = visibleRect(CALIBRATION, ov({ kind: "text", text: "Hello", size: { x: 2, y: 2 } }));
  close(rectWidth(scaled), 0.08);
  close(rectHeight(scaled), 0.036);
  const multi = visibleRect(CALIBRATION, ov({ kind: "text", text: "ab^cde\nf" }));
  close(rectWidth(multi), 3 * 0.008);
  close(rectHeight(multi), 3 * 0.018);
  const empty = layoutOverlays(CALIBRATION, [ov({ kind: "text", text: "" })]).overlays[0]!;
  assert.equal(empty.visible, false);
  close(rectWidth(empty.rect), 0);
  const scroll = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", text: "", flags: 0x400, size: { x: 0.25, y: 0.1 } }),
  ]).overlays[0]!;
  assert.equal(scroll.visible, true);
  close(rectWidth(scroll.rect), 0.25);
  close(rectHeight(scroll.rect), 0.1);
});

test("colour defaults: unset bare text is engine black, light text is explicit, meshes default white", () => {
  const unset = layoutOverlays(CALIBRATION, [ov({ kind: "text", text: "x" })]).overlays[0]!;
  assert.equal(unset.textColor, 0x000000);
  const explicitBlack = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", text: "x", colorSet: true, color: 0 }),
  ]).overlays[0]!;
  assert.equal(explicitBlack.textColor, 0x000000);
  const light = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", text: "x", colorSet: true, color: 0xffffff }),
  ]).overlays[0]!;
  assert.equal(light.textColor, 0xffffff);
  const button = layoutOverlays(CALIBRATION, [ov({ kind: "button", text: "x" })]).overlays[0]!;
  assert.equal(button.textColor, 0x000000);
  assert.equal(button.bareText, true);
  // Mesh default white opaque as a background beneath a text label.
  const layout = layoutOverlays(CALIBRATION, [
    ov({ kind: "mesh", layer: 1, size: { x: 50, y: 37.5 }, position: { x: 0, y: 0 } }),
    ov({ kind: "text", layer: 2, text: "x", colorSet: true, color: 0x000000, position: { x: 0.1, y: 0.1 } }),
  ]);
  assert.equal(layout.overlays[1]!.background, 0xffffff);
  assert.equal(layout.overlays[1]!.onDarkBackground, false);
  assert.equal(layout.blackOnDark.length, 0);
});

test("dark background classification and compositing match U07", () => {
  const panel = (color: number, alpha: number, alphaSet = true) =>
    ov({ kind: "mesh", layer: 1, position: { x: 0, y: 0 }, size: { x: 50, y: 37.5 }, color, colorSet: true, alpha, alphaSet });
  const label = (layer: number) =>
    ov({ kind: "text", layer, text: "Siyah", position: { x: 0.1, y: 0.1 } });

  // Opaque dark panel + default black bare text -> black on dark.
  let layout = layoutOverlays(CALIBRATION, [panel(0x14100c, 240), label(2)]);
  assert.equal(layout.overlays[1]!.background, 0x14100c);
  assert.equal(layout.blackOnDark.length, 1);
  assert.equal(layout.blackOnDark[0]!.id, 2);
  assert.equal(layout.blackOnDark[0]!.background, 0x14100c);

  // Light text over the same panel is fine.
  layout = layoutOverlays(CALIBRATION, [panel(0x14100c, 240), ov({ ...label(2), colorSet: true, color: 0xffffff })]);
  assert.equal(layout.blackOnDark.length, 0);

  // Light panel: black text reads fine.
  layout = layoutOverlays(CALIBRATION, [panel(0xf2efe6, 255), label(2)]);
  assert.equal(layout.overlays[1]!.onDarkBackground, false);
  assert.equal(layout.blackOnDark.length, 0);

  // Translucent dark tint below half opacity over the unknown scene: undetermined.
  layout = layoutOverlays(CALIBRATION, [panel(0x14100c, 20), label(2)]);
  assert.equal(layout.overlays[1]!.background, null);
  assert.equal(layout.blackOnDark.length, 0);

  // 220/255 dark panel dominates the unknown scene (>= half opacity).
  layout = layoutOverlays(CALIBRATION, [panel(0x14100c, 220), label(2)]);
  assert.equal(layout.overlays[1]!.background, 0x14100c);
  assert.equal(layout.blackOnDark.length, 1);

  // Explicit alpha 0 mesh is transparent: no background.
  layout = layoutOverlays(CALIBRATION, [panel(0x000000, 0), label(2)]);
  assert.equal(layout.overlays[1]!.background, null);
  assert.equal(layout.blackOnDark.length, 0);

  // White fill semi-transparent over opaque black blends to #808080 (luminance 0.216 < 0.25).
  layout = layoutOverlays(CALIBRATION, [
    panel(0x000000, 255),
    ov({ kind: "mesh", layer: 2, position: { x: 0, y: 0 }, size: { x: 50, y: 37.5 }, color: 0xffffff, colorSet: true, alpha: 128, alphaSet: true }),
    label(3),
  ]);
  assert.equal(layout.overlays[2]!.background, 0x808080);
  assert.equal(layout.blackOnDark.length, 1);

  // White fill over black at 200/255 is light (#C8C8C8): black text reads fine.
  layout = layoutOverlays(CALIBRATION, [
    panel(0x000000, 255),
    ov({ kind: "mesh", layer: 2, position: { x: 0, y: 0 }, size: { x: 50, y: 37.5 }, color: 0xffffff, colorSet: true, alpha: 200, alphaSet: true }),
    label(3),
  ]);
  assert.equal(layout.overlays[2]!.background, 0xc8c8c8);
  assert.equal(layout.blackOnDark.length, 0);

  // A list box is a solid black box regardless of written colour/alpha (natural 0.226×0.087 box).
  layout = layoutOverlays(CALIBRATION, [
    ov({ kind: "listbox", layer: 1, position: { x: 0, y: 0 }, size: { x: 0.5, y: 0.4 }, colorSet: true, color: 0xffffff, alphaSet: true, alpha: 1 }),
    ov({ kind: "text", layer: 2, text: "Siyah", position: { x: 0.05, y: 0.05 } }),
  ]);
  assert.equal(layout.overlays[1]!.background, 0x000000);
  assert.equal(layout.blackOnDark.length, 1);

  // Empty text, hidden overlays and non-bare kinds do not count as black-on-dark text.
  layout = layoutOverlays(CALIBRATION, [
    panel(0x000000, 255),
    ov({ kind: "text", layer: 2, text: "", position: { x: 0.1, y: 0.1 } }),
    ov({ kind: "text", layer: 3, text: "Gizli", display: false, position: { x: 0.1, y: 0.1 } }),
    ov({ kind: "text_box", layer: 4, text: "Kutu", position: { x: 0.1, y: 0.1 } }),
    ov({ kind: "button", layer: 5, text: "Düğme", position: { x: 0.1, y: 0.1 } }),
  ]);
  assert.deepEqual(
    layout.blackOnDark.map((b) => b.id),
    [5],
    "only the visible bare-text button counts",
  );
});

test("containers offset children and cycles do not recurse forever", () => {
  const layout = layoutOverlays(CALIBRATION, [
    ov({ kind: "mesh", layer: 1, position: { x: 0.1, y: 0.1 }, size: { x: 10, y: 10 } }),
    ov({ kind: "text", layer: 2, text: "İç", position: { x: 0.05, y: 0.05 }, container: 1 }),
    ov({ kind: "text", layer: 3, text: "Yetim", position: { x: 0.2, y: 0.2 }, container: 99 }),
    ov({ kind: "text", layer: 4, text: "Kendi", position: { x: 0.3, y: 0.3 }, container: 4 }),
  ]);
  close(layout.overlays[1]!.rect.left, 0.15);
  close(layout.overlays[1]!.rect.bottom, 0.15);
  close(layout.overlays[2]!.rect.left, 0.2);
  close(layout.overlays[3]!.rect.left, 0.3);

  const cyclic = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", layer: 1, text: "A", position: { x: 0.1, y: 0.1 }, container: 2 }),
    ov({ kind: "text", layer: 2, text: "B", position: { x: 0.2, y: 0.2 }, container: 1 }),
  ]);
  assert.ok(Number.isFinite(cyclic.overlays[0]!.rect.left));
  assert.ok(Number.isFinite(cyclic.overlays[1]!.rect.left));
});

test("overlap rules: mesh and strict containment are ignored, duplicates and partial overlaps count", () => {
  const text = (layer: number, x: number, y: number, content = "ABCD") =>
    ov({ kind: "text", layer, text: content, position: { x, y }, colorSet: true, color: 0xffffff });

  // Duplicate labels at the same spot are reported.
  let layout = layoutOverlays(CALIBRATION, [text(1, 0.1, 0.1), text(2, 0.1, 0.1)]);
  assert.equal(layout.overlaps.length, 1);
  assert.equal(layout.overlaps[0]!.below, 1);
  assert.equal(layout.overlaps[0]!.above, 2);

  // Partial intersection is reported with the shared rectangle.
  layout = layoutOverlays(CALIBRATION, [text(1, 0.1, 0.1), text(2, 0.12, 0.1)]);
  assert.equal(layout.overlaps.length, 1);
  close(layout.overlaps[0]!.intersection.left, 0.12);
  close(layout.overlaps[0]!.intersection.right, 0.132);

  // Touching edges are not an overlap.
  layout = layoutOverlays(CALIBRATION, [text(1, 0.1, 0.1), text(2, 0.132, 0.1)]);
  assert.equal(layout.overlaps.length, 0);

  // Strict containment (same width, taller multi-line label) is normal layering.
  layout = layoutOverlays(CALIBRATION, [text(1, 0.1, 0.1, "A"), text(2, 0.1, 0.1, "A^B^C")]);
  assert.equal(layout.overlaps.length, 0);

  // Mesh panels never count as overlaps.
  layout = layoutOverlays(CALIBRATION, [
    ov({ kind: "mesh", layer: 1, position: { x: 0.1, y: 0.1 }, size: { x: 10, y: 10 } }),
    text(2, 0.1, 0.1),
  ]);
  assert.equal(layout.overlaps.length, 0);

  // Hidden overlays are ignored.
  layout = layoutOverlays(CALIBRATION, [text(1, 0.1, 0.1), { ...text(2, 0.1, 0.1), display: false }]);
  assert.equal(layout.overlaps.length, 0);
});

test("offscreen reports every crossed side in fixed order", () => {
  const cases: Array<[OverlayInput, string[]]> = [
    [ov({ kind: "text", text: "Hello", position: { x: 0.99, y: 0.1 }, colorSet: true, color: 0xffffff }), ["right"]],
    [ov({ kind: "text", text: "Hello", position: { x: -0.01, y: 0.1 }, colorSet: true, color: 0xffffff }), ["left"]],
    [ov({ kind: "text", text: "Hello", position: { x: 0.1, y: 0.74 }, colorSet: true, color: 0xffffff }), ["top"]],
    [ov({ kind: "text", text: "Hello", position: { x: 0.1, y: -0.01 }, colorSet: true, color: 0xffffff }), ["bottom"]],
    [ov({ kind: "slider", position: { x: 0.01, y: 0.01 } }), ["left"]],
  ];
  for (const [overlay, sides] of cases) {
    const layout = layoutOverlays(CALIBRATION, [overlay]);
    assert.equal(layout.offscreen.length, 1);
    assert.deepEqual(layout.offscreen[0]!.sides, sides);
    assert.equal(layout.offscreen[0]!.id, overlay.layer);
  }
  const inside = layoutOverlays(CALIBRATION, [
    ov({ kind: "slider", position: { x: 0.125, y: 0.0 } }),
  ]);
  assert.equal(inside.offscreen.length, 0, "exactly on the edge is inside");
  const hidden = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", text: "Hello", position: { x: 0.99, y: 0.1 }, display: false }),
  ]);
  assert.equal(hidden.offscreen.length, 0);
});

test("pagination helper keeps lists at most 16 per page", () => {
  assert.equal(pageCount(0), 1);
  assert.equal(pageCount(16), 1);
  assert.equal(pageCount(17), 2);
  assert.equal(clampPage(5, 10), 0);
  assert.equal(clampPage(-2, 40), 0);
  assert.equal(clampPage(9, 40), 2);
  const items = Array.from({ length: 35 }, (_, i) => i);
  assert.equal(pageSlice(items, 0).length, 16);
  assert.equal(pageSlice(items, 1).length, 16);
  assert.deepEqual(pageSlice(items, 2), [32, 33, 34]);
});

test("story preview bridge builds raw layers for the shared canvas", () => {
  const overlays = previewOverlays([
    { kind: "mesh", x: 0, y: 0, sizeX: 50, sizeY: 37.5, color: 0x14100d, alpha: 240 },
    { kind: "text", x: 0.1, y: 0.6, text: "Konuşma", color: 0xe8d9a0 },
    { kind: "button", x: 0.1, y: 0.1, text: "Devam et", color: 0xffffff },
    { kind: "button", x: 0.1, y: 0.1, text: "Seçenek (aynı yer)", color: 0xffffff, display: false },
  ]);
  assert.deepEqual(overlays.map((o) => o.layer), [1, 2, 3, 4]);
  assert.equal(overlays[0]!.colorSet, true);
  assert.equal(overlays[0]!.alphaSet, true);
  assert.equal(overlays[1]!.edit, null);
  assert.equal(overlays[1]!.editBlocked, "preview");
  const layout = layoutScreen(overlays);
  assert.equal(layout.overlays[0]!.kind, "mesh");
  close(rectWidth(layout.overlays[0]!.rect), 1);
  close(rectHeight(layout.overlays[0]!.rect), 0.75);
  assert.equal(layout.overlays[1]!.textColor, 0xe8d9a0);
  // Default preview text (no colour given) is the engine black, flagged on the dark preview panel.
  const black = layoutScreen(previewOverlays([
    { kind: "mesh", x: 0, y: 0, sizeX: 50, sizeY: 37.5, color: 0x14100d, alpha: 240 },
    { kind: "text", x: 0.1, y: 0.6, text: "Varsayılan" },
  ]));
  assert.equal(black.blackOnDark.length, 1);
});

test("overlay sort order is ascending layer; empty layout has no issues", () => {
  const layout = layoutOverlays(CALIBRATION, [
    ov({ kind: "text", layer: 5, text: "Üst", position: { x: 0.1, y: 0.5 }, colorSet: true, color: 0xffffff }),
    ov({ kind: "text", layer: 2, text: "Alt", position: { x: 0.1, y: 0.1 }, colorSet: true, color: 0xffffff }),
  ]);
  assert.deepEqual(layout.overlays.map((o) => o.id), [2, 5]);
  const empty = layoutOverlays(CALIBRATION, []);
  assert.equal(empty.overlays.length, 0);
  assert.equal(empty.offscreen.length + empty.overlaps.length + empty.blackOnDark.length, 0);
  assert.ok(GEOMETRY_EPSILON > 0);
});
