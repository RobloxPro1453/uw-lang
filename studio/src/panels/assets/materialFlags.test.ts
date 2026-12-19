// Unit tests for material / mesh flag decoding (S25a read-only Material tab).
// Run with: node --test src/panels/assets/materialFlags.test.ts

import test from "node:test";
import assert from "node:assert/strict";
import { decodeMaterialFlags, meshFlagSummary } from "./materialFlags.ts";

test("decodeMaterialFlags decodes single bits, transparency, alpha test and signed render order", () => {
  // no_fog (0x1) + specular_enable (0x20) + transparency=1 (0x100) + alpha_test=2 (0x2000)
  const d = decodeMaterialFlags(0x1 | 0x20 | 0x100 | 0x2000);
  assert.equal(d.hex, "0x00002121");
  assert.equal(d.bits.find((b) => b.key === "no_fog")?.on, true);
  assert.equal(d.bits.find((b) => b.key === "specular_enable")?.on, true);
  assert.equal(d.bits.find((b) => b.key === "no_lighting")?.on, false);
  assert.equal(d.transparencyMode, 1);
  assert.match(d.transparencyLabel, /blend alpha/);
  assert.equal(d.alphaTest, 2);
  assert.match(d.alphaTestLabel, /normal/);
  assert.equal(d.renderOrder, 0);
  assert.equal(d.hasRenderOrder, false);
});

test("decodeMaterialFlags keeps hidden bits raw and signs 4-bit render order", () => {
  // hidden bit 7 (0x80) + render_order nibble 0xF => -1 (0xF000000)
  const d = decodeMaterialFlags(0x80 | 0x0f000000);
  assert.deepEqual(d.hiddenBitsOn, [7]);
  assert.equal(d.renderOrder, -1);
  assert.equal(d.hasRenderOrder, true);
  const pos = decodeMaterialFlags(0x03000000);
  assert.equal(pos.renderOrder, 3);
  const auto = decodeMaterialFlags(0x700);
  assert.equal(auto.transparencyMode, 7);
  assert.match(auto.transparencyLabel, /otomatik/);
});

test("meshFlagSummary ignores Warband format/tangent bits in the standard flag base", () => {
  const s = meshFlagSummary(0x00060000);
  assert.equal(s.base, 0);
  assert.equal(s.warbandBit, true);
  assert.equal(s.tangentBit, true);
  assert.equal(s.standardBase, true);
  assert.equal(meshFlagSummary(0x00020005).standardBase, false);
});
