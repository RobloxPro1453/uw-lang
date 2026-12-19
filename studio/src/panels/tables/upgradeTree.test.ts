import test from "node:test";
import assert from "node:assert/strict";
import { layoutUpgradeTree, roleFromItemTypes, type TreeTroop } from "./upgradeTree";

const t = (id: string, faction: string, upgrades: string[] = []): TreeTroop => ({
  key: id,
  id,
  name: id,
  level: 1,
  faction,
  upgrades,
  role: "infantry",
  isNative: true,
});

test("tree fans out from the recruit; parent sits between its branches", () => {
  const troops = [
    t("recruit", "k1", ["trp_militia", "trp_archer"]),
    t("militia", "k1", ["footman"]),
    t("footman", "k1"),
    t("archer", "k1"),
    t("lord", "k1"), // no upgrades: not part of a tree
  ];
  const layout = layoutUpgradeTree(troops, "k1");
  const byId = new Map(layout.nodes.map((n) => [n.troop.id, n]));
  assert.equal(byId.has("lord"), false);
  assert.equal(byId.get("recruit")?.depth, 0);
  assert.equal(byId.get("footman")?.depth, 2);
  const r = byId.get("recruit")!.row;
  assert.ok(r > byId.get("militia")!.row && r < byId.get("archer")!.row);
  assert.equal(layout.edges.length, 3);
  assert.equal(layout.depth, 3);
});

test("cycles and shared targets are drawn once", () => {
  const troops = [t("a", "k", ["b"]), t("b", "k", ["a", "c"]), t("c", "k"), t("d", "k", ["c"])];
  const layout = layoutUpgradeTree(troops, "k");
  const ids = layout.nodes.map((n) => n.troop.id).sort();
  assert.deepEqual(ids, [...new Set(ids)]);
  // d's shared target c still gets an edge; the a<->b cycle does not loop.
  assert.ok(layout.edges.some((e) => e.from === "d" && e.to === "c"));
  assert.ok(!layout.edges.some((e) => e.from === "b" && e.to === "a"));
});

test("roles come from inventory item types", () => {
  assert.equal(roleFromItemTypes(["itp_type_horse", "itp_type_polearm"]), "cavalry");
  assert.equal(roleFromItemTypes(["itp_type_bow", "itp_type_arrows"]), "archer");
  assert.equal(roleFromItemTypes(["itp_type_one_handed_wpn"]), "infantry");
});
