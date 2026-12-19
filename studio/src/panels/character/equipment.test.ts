// Pure unit tests for the S27 character equipment plan (equipment.ts).
// Run with: node --test src/panels/character/equipment.test.ts

import { test } from "node:test";
import assert from "node:assert/strict";
import type { TableField, TableRecord } from "../../api.ts";
import {
  attachBoneForItem,
  buildCharacterPlan,
  defaultItemMesh,
  deriveRightVariantName,
  flagNamesOf,
  itemTypeOfRecord,
  MENU_PAGE_SIZE,
  pageSlice,
  parseRefList,
  parseTupleRows,
  readSkinParts,
  resolveEquipmentSlots,
  skinRecordFor,
  stringListOf,
  troopInventoryIds,
  troopIsFemale,
  type BindingSpec,
  type CharacterPlanInput,
  type MeshRequest,
} from "./equipment.ts";

// --- record builders -------------------------------------------------------

function field(name: string, value: unknown, text = ""): TableField {
  return { name, ty: "raw", written: true, value, text };
}

function item(
  id: string,
  type: string,
  meshes: Array<[string, string | number]> = [["mesh_" + id, 0]],
  extraFlags: string[] = [],
  name = id,
): TableRecord {
  return {
    kind: "item",
    id,
    mode: "new",
    like: null,
    file: "/x/items.uw",
    line: 1,
    error: null,
    fields: [
      field("id", id, `"${id}"`),
      field("name", name, `"${name}"`),
      field("meshes", { list: meshes }, JSON.stringify(meshes)),
      field("item_flags", [`itp_type_${type}`, ...extraFlags], `[itp_type_${type}]`),
    ],
  };
}

function troop(id: string, flags: string[]): TableRecord {
  return {
    kind: "troop",
    id,
    mode: "new",
    like: null,
    file: "/x/troops.uw",
    line: 1,
    error: null,
    fields: [
      field("id", id, `"${id}"`),
      field("name", id.replace("trp_", ""), `"${id.replace("trp_", "")}"`),
      field("troop_flags", flags, `[${flags.join(", ")}]`),
    ],
  };
}

function skin(id: string, over: Record<string, unknown> = {}): TableRecord {
  return {
    kind: "skin",
    id,
    mode: "new",
    like: null,
    file: "/x/skins.uw",
    line: 1,
    error: null,
    fields: [
      field("id", id),
      field("body_mesh", over.body_mesh ?? `${id}_body`),
      field("calf_mesh", over.calf_mesh ?? `${id}_calf_l`),
      field("hand_mesh", over.hand_mesh ?? `${id}_handL`),
      field("head_mesh", over.head_mesh ?? `${id}_head`),
      field("hair_meshes", over.hair_meshes ?? { list: [`${id}_hair_a`, `${id}_hair_b`] }),
      field("beard_meshes", over.beard_meshes ?? { list: [] }),
      field("skeleton_name", over.skeleton_name ?? "skel_human"),
      field("scale", over.scale ?? 1000, "1000"),
    ],
  };
}

function mapOf(...records: TableRecord[]): Map<string, TableRecord> {
  return new Map(records.map((r) => [r.id, r]));
}

function reqByKey(requests: MeshRequest[], key: string): MeshRequest {
  const r = requests.find((x) => x.key === key);
  assert.ok(r, `request ${key} missing (have: ${requests.map((x) => x.key).join(", ")})`);
  return r;
}

function binding(request: MeshRequest): BindingSpec {
  return request.binding;
}

// --- parsing ---------------------------------------------------------------

test("flags and item types parse from names, text and numeric fallback", () => {
  const a = item("itm_a", "one_handed_wpn", [["sword", 0]], ["itp_force_attach_left_hand"]);
  assert.equal(itemTypeOfRecord(a), "itp_type_one_handed_wpn");
  assert.ok(flagNamesOf(a.fields[3]).includes("itp_force_attach_left_hand"));

  const numeric: TableRecord = {
    ...a,
    fields: [field("item_flags", 0x0d, "13")],
  };
  assert.equal(itemTypeOfRecord(numeric), "itp_type_body_armor");

  const textOnly: TableRecord = {
    ...a,
    fields: [field("item_flags", null, "[itp_type_shield, itp_wooden_parry]")],
  };
  assert.equal(itemTypeOfRecord(textOnly), "itp_type_shield");
  assert.deepEqual(flagNamesOf(textOnly.fields[0]).sort(), ["itp_type_shield", "itp_wooden_parry"]);
});

test("mesh rows, refs, string lists and skin parts read from DTO or kit text", () => {
  const sword = item("itm_sword", "one_handed_wpn", [
    ["long_sword", 0],
    ["scab_longsw_a", "ixmesh_carry"],
  ]);
  assert.equal(defaultItemMesh(sword), "long_sword");
  assert.deepEqual(parseTupleRows(sword.fields[2]), [
    { name: "long_sword", value: "0" },
    { name: "scab_longsw_a", value: "ixmesh_carry" },
  ]);
  const textRows = [
    { name: "meshes", ty: "list:tuple:text,number_raw", written: true, value: null, text: '[("a", 0), ("b", 3)]' },
  ];
  assert.deepEqual(parseTupleRows(textRows[0] as TableField), [
    { name: "a", value: "0" },
    { name: "b", value: "3" },
  ]);
  assert.equal(defaultItemMesh({ ...sword, fields: [field("meshes", { list: [] })] }), null);

  assert.deepEqual(
    parseRefList({ name: "inventory", ty: "list:ref", written: true, value: { list: ["itm_a", "itm_b"] }, text: "" }),
    ["itm_a", "itm_b"],
  );
  assert.deepEqual(
    parseRefList({ name: "inventory", ty: "list:ref", written: true, value: null, text: "[itm_a, itm_b]" }),
    ["itm_a", "itm_b"],
  );

  assert.deepEqual(
    stringListOf({ name: "hair_meshes", ty: "list:text", written: true, value: null, text: '["h1", "h2"]' }),
    ["h1", "h2"],
  );
  const parts = readSkinParts(
    skin("man", {
      hair_meshes: { list: ["man_hair_s"] },
      beard_meshes: { list: ["beard_e"] },
      scale: 1000,
    }),
  );
  assert.equal(parts.bodyMesh, "man_body");
  assert.equal(parts.calfMesh, "man_calf_l");
  assert.equal(parts.handMesh, "man_handL");
  assert.equal(parts.headMesh, "man_head");
  assert.deepEqual(parts.hairMeshes, ["man_hair_s"]);
  assert.equal(parts.skeletonName, "skel_human");
  assert.equal(parts.scale, 1);

  const tr = troop("trp_woman", ["tf_female"]);
  assert.equal(troopIsFemale(tr), true);
  assert.equal(troopIsFemale(troop("trp_man", ["tf_male"])), false);
  assert.deepEqual(troopInventoryIds({ ...tr, fields: [field("inventory", null, "[itm_a, itm_b]")] }), ["itm_a", "itm_b"]);
});

test("skin selection follows tf_female and falls back to the first record", () => {
  const man = skin("man");
  const woman = skin("woman", { body_mesh: "woman_body", skeleton_name: "skel_human" });
  assert.equal(skinRecordFor([man, woman], false)?.id, "man");
  assert.equal(skinRecordFor([man, woman], true)?.id, "woman");
  assert.equal(skinRecordFor([man], true)?.id, "man");
  assert.equal(skinRecordFor([], true), null);
});

// --- equipment slot resolution --------------------------------------------

test("footman-like pool: armor slots take first match, weapons include shield + melee", () => {
  const items = mapOf(
    item("itm_spear", "polearm"),
    item("itm_pick", "one_handed_wpn"),
    item("itm_sword_a", "one_handed_wpn"),
    item("itm_sword_b", "one_handed_wpn"),
    item("itm_shield_heater_b", "shield"),
    item("itm_mail", "body_armor"),
    item("itm_ankle_boots", "foot_armor"),
    item("itm_mail_coif", "head_armor"),
    item("itm_norman_helmet", "head_armor"),
  );
  const inventory = [
    "itm_spear",
    "itm_pick",
    "itm_sword_a",
    "itm_sword_b",
    "itm_shield_heater_b",
    "itm_mail",
    "itm_ankle_boots",
    "itm_mail_coif",
    "itm_norman_helmet",
  ];
  const res = resolveEquipmentSlots({ inventoryIds: inventory, itemsById: items });
  const by = new Map(res.slots.map((s) => [s.slot, s]));
  assert.equal(by.get("body")?.selectedIndex, 5);
  assert.equal(by.get("foot")?.selectedIndex, 6);
  assert.equal(by.get("head")?.selectedIndex, 7);
  assert.equal(by.get("gloves")?.selectedIndex, null);
  assert.equal(by.get("horse")?.selectedIndex, null);
  assert.deepEqual(by.get("head")?.candidates, [7, 8]);
  // shield (4) + melee 0,1,2 fill the four weapon slots in inventory order.
  assert.deepEqual(
    ["item0", "item1", "item2", "item3"].map((s) => by.get(s as never)?.selectedIndex),
    [0, 1, 2, 4],
  );
  assert.equal(by.get("item3")?.selectedItemType, "itp_type_shield");
  assert.equal(res.unresolved.length, 0);
});

test("ranged pool keeps shield, ranged weapon, ammo and one melee", () => {
  const items = mapOf(
    item("itm_bolts", "bolts"),
    item("itm_club", "one_handed_wpn"),
    item("itm_voulge", "polearm"),
    item("itm_crossbow", "crossbow"),
    item("itm_light_crossbow", "crossbow"),
    item("itm_shield", "shield"),
    item("itm_armor", "body_armor"),
  );
  const inventory = [
    "itm_bolts",
    "itm_club",
    "itm_voulge",
    "itm_crossbow",
    "itm_light_crossbow",
    "itm_shield",
    "itm_armor",
  ];
  const res = resolveEquipmentSlots({ inventoryIds: inventory, itemsById: items });
  const weaponSel = ["item0", "item1", "item2", "item3"].map(
    (s) => res.slots.find((x) => x.slot === s)?.selectedIndex,
  );
  // ammo 0, melee 1, ranged 3, shield 5.
  assert.deepEqual(weaponSel, [0, 1, 3, 5]);
});

test("overrides, disabled inventory indices and missing item records", () => {
  const items = mapOf(
    item("itm_a", "one_handed_wpn"),
    item("itm_b", "one_handed_wpn"),
    item("itm_shield", "shield"),
    item("itm_helm", "head_armor"),
  );
  const inventory = ["itm_a", "itm_missing", "itm_helm", "itm_b", "itm_shield"];
  const res = resolveEquipmentSlots({
    inventoryIds: inventory,
    itemsById: items,
    disabledIndices: new Set([3]),
    overrides: { item0: 4, head: null, body: 99 },
  });
  const by = new Map(res.slots.map((s) => [s.slot, s]));
  assert.equal(by.get("item0")?.selectedIndex, 4);
  assert.equal(by.get("item0")?.overridden, true);
  assert.equal(by.get("head")?.selectedIndex, null);
  assert.equal(by.get("head")?.overridden, true);
  // body has no candidates, invalid override ignored, remains empty.
  assert.equal(by.get("body")?.selectedIndex, null);
  // disabled itm_b never becomes a weapon
  assert.ok(!["item0", "item1", "item2", "item3"].some((s) => by.get(s as never)?.selectedIndex === 3));
  assert.equal(res.unresolved.length, 1);
  assert.match(res.unresolved[0]!.message, /itm_missing/);
  assert.match(res.unresolved[0]!.message, /bulunamadı/);
});

// --- full plan -------------------------------------------------------------

const MAN = skin("man", {
  body_mesh: "man_body",
  calf_mesh: "man_calf_l",
  hand_mesh: "m_handL",
  head_mesh: "male_head",
  hair_meshes: { list: ["man_hair_s", "man_hair_m"] },
  beard_meshes: { list: ["beard_e"] },
  skeleton_name: "skel_human",
});
const WOMAN = skin("woman", {
  body_mesh: "woman_body",
  calf_mesh: "woman_calf_l",
  hand_mesh: "f_handL",
  head_mesh: "female_head",
  hair_meshes: { list: ["woman_hair_p"] },
  skeleton_name: "skel_human",
});

const AVAILABLE = new Set([
  "man_body",
  "man_calf_l",
  "man_calf_r",
  "m_handL",
  "m_handR",
  "male_head",
  "man_hair_s",
  "man_hair_m",
  "beard_e",
  "woman_body",
  "woman_calf_l",
  "woman_calf_r",
  "f_handL",
  "f_handR",
  "female_head",
  "woman_hair_p",
  "helmet",
  "mail_armor",
  "boots",
  "leather_gloves_L",
  "leather_gloves_R",
  "long_sword",
  "shield_round_a",
  "short_bow",
  "hunting_crossbow",
  "courser",
  "strange_gloves",
]);

function basePlan(over: Partial<CharacterPlanInput> = {}) {
  return buildCharacterPlan({
    record: troop("trp_recruit", ["tf_male"]),
    inventoryIds: [],
    itemsById: new Map(),
    skins: [MAN, WOMAN],
    availableMeshes: AVAILABLE,
    ...over,
  });
}

test("unarmored man: skinned body, local limbs, head and hair from skins record", () => {
  const plan = basePlan();
  assert.deepEqual(plan.errors, []);
  assert.equal(plan.skinId, "man");
  assert.equal(plan.skeletonName, "skel_human");
  assert.deepEqual(binding(reqByKey(plan.requests, "skin:body")), {
    kind: "skinned-or-static",
    skeleton: "human",
  });
  assert.equal(reqByKey(plan.requests, "skin:calf:L").meshName, "man_calf_l");
  assert.deepEqual(binding(reqByKey(plan.requests, "skin:calf:L")), {
    kind: "skinned-or-local",
    skeleton: "human",
    bone: "calf.L",
  });
  // Right variant exists in the index: it is used instead of mirroring.
  assert.equal(reqByKey(plan.requests, "skin:calf:R").meshName, "man_calf_r");
  assert.equal(reqByKey(plan.requests, "skin:hand:L").meshName, "m_handL");
  assert.equal(reqByKey(plan.requests, "skin:hand:R").meshName, "m_handR");
  assert.deepEqual(binding(reqByKey(plan.requests, "skin:hand:R")), {
    kind: "skinned-or-local",
    skeleton: "human",
    bone: "hand.R",
  });
  assert.equal(reqByKey(plan.requests, "skin:head").meshName, "male_head");
  assert.equal(reqByKey(plan.requests, "skin:hair").meshName, "man_hair_s");
  assert.equal(plan.requests.some((r) => r.key === "skin:beard"), false);
  assert.equal(plan.slots.filter((s) => s.selectedIndex !== null).length, 0);
});

test("missing right variant falls back to a mirrored binding", () => {
  const plan = basePlan({ availableMeshes: new Set(AVAILABLE) });
  const avail = new Set(plan.requests.map((r) => r.meshName));
  avail.delete("man_calf_r");
  const plan2 = buildCharacterPlan({
    record: troop("trp_recruit", []),
    inventoryIds: [],
    itemsById: new Map(),
    skins: [MAN],
    availableMeshes: avail,
  });
  const right = reqByKey(plan2.requests, "skin:calf:R");
  assert.equal(right.meshName, "man_calf_l");
  assert.deepEqual(binding(right), {
    kind: "mirror",
    skeleton: "human",
    bone: "calf.R",
    fromKey: "skin:calf:L",
  });
});

test("armor hides covered skin layers and binds gear to the right bones", () => {
  const items = mapOf(
    item("itm_mail", "body_armor", [["mail_armor", 0]]),
    item("itm_boots", "foot_armor", [["boots", 0]]),
    item("itm_gloves", "hand_armor", [["leather_gloves_L", 0]]),
    item("itm_helmet", "head_armor", [["helmet", 0]]),
    item("itm_sword", "one_handed_wpn", [["long_sword", 0]]),
    item("itm_shield", "shield", [["shield_round_a", 0]]),
    item("itm_bow", "bow", [["short_bow", 0]]),
    item("itm_xbow", "crossbow", [["hunting_crossbow", 0]]),
    item("itm_horse", "horse", [["courser", 0]]),
  );
  const plan = buildCharacterPlan({
    record: troop("trp_knight", []),
    inventoryIds: [
      "itm_sword",
      "itm_shield",
      "itm_bow",
      "itm_xbow",
      "itm_mail",
      "itm_boots",
      "itm_gloves",
      "itm_helmet",
      "itm_horse",
    ],
    itemsById: items,
    skins: [MAN],
    availableMeshes: AVAILABLE,
  });
  assert.deepEqual(plan.errors, []);
  assert.equal(plan.requests.some((r) => r.key === "skin:body"), false);
  assert.equal(plan.requests.some((r) => r.key === "skin:calf:L"), false);
  assert.equal(plan.requests.some((r) => r.key === "skin:hand:L"), false);
  assert.equal(plan.requests.some((r) => r.key === "skin:hair"), false);
  assert.ok(plan.hiddenLayers.some((h) => h.includes("ten gövdesi")));
  assert.ok(plan.hiddenLayers.some((h) => h.includes("bacakları")));
  assert.ok(plan.hiddenLayers.some((h) => h.includes("saçı")));

  assert.equal(reqByKey(plan.requests, "equip:head").meshName, "helmet");
  assert.deepEqual(binding(reqByKey(plan.requests, "equip:head")), {
    kind: "skinned-or-local",
    skeleton: "human",
    bone: "head",
  });
  assert.deepEqual(binding(reqByKey(plan.requests, "equip:body")), {
    kind: "skinned-or-static",
    skeleton: "human",
  });
  assert.equal(reqByKey(plan.requests, "equip:gloves:L").meshName, "leather_gloves_L");
  assert.equal(reqByKey(plan.requests, "equip:gloves:R").meshName, "leather_gloves_R");
  assert.deepEqual(binding(reqByKey(plan.requests, "equip:horse")), {
    kind: "skinned-or-static",
    skeleton: "horse",
  });

  // Weapons: four slots chosen from sword/shield/bow/crossbow in inventory
  // order; shield + bow attach to the left-hand bone, melee/crossbow right.
  const weaponReqs = ["equip:item0", "equip:item1", "equip:item2", "equip:item3"].map((k) =>
    reqByKey(plan.requests, k),
  );
  assert.deepEqual(
    weaponReqs.map((r) => r.itemId),
    ["itm_sword", "itm_shield", "itm_bow", "itm_xbow"],
  );
  assert.equal(binding(weaponReqs[0]!).kind === "local" && (binding(weaponReqs[0]!) as { bone: string }).bone, "item.R");
  assert.equal(binding(weaponReqs[1]!).kind === "local" && (binding(weaponReqs[1]!) as { bone: string }).bone, "item.L");
  assert.equal(binding(weaponReqs[2]!).kind === "local" && (binding(weaponReqs[2]!) as { bone: string }).bone, "item.L");
  assert.equal(binding(weaponReqs[3]!).kind === "local" && (binding(weaponReqs[3]!) as { bone: string }).bone, "item.R");
});

test("item flags control hair, base layers and hand attachment", () => {
  const items = mapOf(
    item("itm_cap", "head_armor", [["helmet", 0]], ["itp_doesnt_cover_hair"]),
    item("itm_armor", "body_armor", [["mail_armor", 0]], ["itp_force_show_body"]),
    item("itm_gloves", "hand_armor", [["strange_gloves", 0]], [
      "itp_force_show_left_hand",
      "itp_force_show_right_hand",
    ]),
    item("itm_axe", "one_handed_wpn", [["long_sword", 0]], ["itp_force_attach_left_hand"]),
  );
  const plan = buildCharacterPlan({
    record: troop("trp_x", []),
    inventoryIds: ["itm_cap", "itm_armor", "itm_gloves", "itm_axe"],
    itemsById: items,
    skins: [MAN],
    availableMeshes: AVAILABLE,
  });
  assert.ok(plan.requests.some((r) => r.key === "skin:hair"));
  assert.ok(plan.requests.some((r) => r.key === "skin:body"));
  assert.ok(plan.requests.some((r) => r.key === "skin:hand:L"));
  const axe = reqByKey(plan.requests, "equip:item0");
  assert.equal(binding(axe).kind, "local");
  assert.equal((binding(axe) as { bone: string }).bone, "item.L");
  // strange_gloves has no right variant -> mirrored fallback bound to hand.R
  const gr = reqByKey(plan.requests, "equip:gloves:R");
  assert.equal(binding(gr).kind, "mirror");
  assert.equal(gr.meshName, "strange_gloves");
  assert.equal(attachBoneForItem(items.get("itm_axe")!, "itp_type_one_handed_wpn").bone, "item.L");
});

test("female troop uses the woman skin; missing skins is a clear error", () => {
  const femalePlan = basePlan({ record: troop("trp_peasant_woman", ["tf_female"]) });
  assert.equal(femalePlan.female, true);
  assert.equal(femalePlan.skinId, "woman");
  assert.equal(reqByKey(femalePlan.requests, "skin:body").meshName, "woman_body");
  assert.equal(reqByKey(femalePlan.requests, "skin:head").meshName, "female_head");
  assert.equal(reqByKey(femalePlan.requests, "skin:hair").meshName, "woman_hair_p");

  const none = basePlan({ skins: [] });
  assert.equal(none.requests.length, 0);
  assert.ok(none.errors.some((e) => e.includes("Cilt (skins) kaydı bulunamadı")));
});

test("empty mesh list, hair/beard selection and overrides flow into the plan", () => {
  const items = mapOf(
    item("itm_broken", "head_armor", []),
    item("itm_helm2", "head_armor", [["helmet", 0]]),
  );
  const plan = buildCharacterPlan({
    record: troop("trp_y", []),
    inventoryIds: ["itm_broken", "itm_helm2"],
    itemsById: items,
    skins: [MAN],
    availableMeshes: AVAILABLE,
    hairIndex: 1,
    beardIndex: 0,
    overrides: { head: 0 },
  });
  // broken item has no mesh -> clear warning, no equip:head request
  assert.ok(plan.warnings.some((w) => w.includes("mesh listesi boş")));
  assert.equal(plan.requests.some((r) => r.key === "equip:head"), false);
  assert.equal(reqByKey(plan.requests, "skin:hair").meshName, "man_hair_m");
  assert.equal(reqByKey(plan.requests, "skin:beard").meshName, "beard_e");
  assert.equal(binding(reqByKey(plan.requests, "skin:beard")).kind, "skinned-or-local");

  const hidden = buildCharacterPlan({
    record: troop("trp_y", []),
    inventoryIds: ["itm_broken", "itm_helm2"],
    itemsById: items,
    skins: [MAN],
    availableMeshes: AVAILABLE,
    overrides: { head: 1 },
  });
  assert.equal(reqByKey(hidden.requests, "equip:head").itemId, "itm_helm2");
  assert.equal(hidden.requests.some((r) => r.key === "skin:hair"), false);
});

test("right variant naming and pagination helper", () => {
  assert.equal(deriveRightVariantName("m_handL"), "m_handR");
  assert.equal(deriveRightVariantName("f_handL"), "f_handR");
  assert.equal(deriveRightVariantName("man_calf_l"), "man_calf_r");
  assert.equal(deriveRightVariantName("leather_gloves_L"), "leather_gloves_R");
  assert.equal(deriveRightVariantName("shield_round_a"), null);

  const items = Array.from({ length: 40 }, (_, i) => i);
  assert.equal(MENU_PAGE_SIZE, 16);
  const p0 = pageSlice(items, 0);
  assert.equal(p0.items.length, 16);
  assert.equal(p0.pageCount, 3);
  assert.equal(p0.items[0], 0);
  const p2 = pageSlice(items, 2);
  assert.deepEqual(p2.items, [32, 33, 34, 35, 36, 37, 38, 39]);
  assert.equal(p2.start, 32);
  // out-of-range pages clamp
  assert.equal(pageSlice(items, 99).page, 2);
  assert.equal(pageSlice(items, -5).page, 0);
  assert.equal(pageSlice([], 3).pageCount, 1);
});
