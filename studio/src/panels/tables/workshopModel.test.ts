// Pure model tests for the S06 Record Workshop (run with esbuild + node --test).
import test from "node:test";
import assert from "node:assert/strict";
import type { TableField, TableRecord } from "../../api";
import {
  EMPTY_EDITOR_STATE,
  ITEM_STAT_LABELS,
  TUPLE_ZERO_FLAG_CONSTANT,
  addToListText,
  addTupleRowText,
  bitsStructText,
  checkableFlagConstants,
  cloneEditorState,
  computeEdits,
  draftRecord,
  duplicateKeys,
  elementDisplay,
  elementRawFromDisplay,
  enumOptionNames,
  extractRefValues,
  flagsElementSource,
  fmtDecimal,
  fmtMilli,
  initialDisplay,
  itemSummary,
  itemTypeChips,
  itemTypeLabel,
  itemTypeOf,
  itemTypeOfNames,
  itemWarnings,
  itemWeightKg,
  kitTextForNonBits,
  listItemCount,
  moveInListText,
  moveTupleRowText,
  normalizeDecimalInput,
  normalizeTupleListText,
  parseFieldType,
  parseFlagNamesFromText,
  parseMilliList,
  parsePartInt,
  parseRefListFromText,
  parseTemplateStacks,
  parseTextList,
  parseTupleElements,
  parseTupleRows,
  parseTupleRowsFromText,
  parseTypedTupleList,
  partValues,
  prominentItemStats,
  refInKnown,
  refTablesInType,
  refsEqual,
  refVariants,
  removeFromListText,
  removeTupleRowText,
  schemaRecordWarnings,
  selectedEnumOption,
  serializeFlags,
  serializeMilliList,
  serializeRefList,
  serializeTemplateStacks,
  serializeTextList,
  serializeTupleElements,
  serializeTupleRows,
  serializeTypedTupleList,
  setEnumFlagText,
  toggleFlagText,
  troopWarnings,
  tupleFlagNames,
  updateTupleRowText,
  upgradeCycle,
  validateItemInputs,
  validateRecordInputs,
  type EditorState,
  type NewDraft,
  type TupleRow,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";
import { SCHEMA_FIELD_CONTRACT, getTableMeta, orderedGroups } from "./tableForms";

const flagConstants = [
  { name: "tf_male", value: 0, bit: null },
  { name: "tf_female", value: 1, bit: 0 },
  { name: "tf_undead", value: 2, bit: 1 },
  { name: "tf_hero", value: 16, bit: 4 },
  { name: "tf_guarantee_armor", value: 2097152, bit: 21 },
  { name: "tf_guarantee_horse", value: 16777216, bit: 24 },
];

const field = (name: string, ty: string, extra: Partial<WorkshopSchemaField> = {}): WorkshopSchemaField => ({
  name,
  ty,
  optional: false,
  required: false,
  source: "test",
  default: null,
  none: null,
  zero: null,
  enums: [],
  flagConstants: [],
  parts: [],
  ...extra,
});

const attributesField = field("attributes", "bits", {
  required: true,
  parts: [
    { name: "strength", ty: null, shift: 0, width: 8 },
    { name: "agility", ty: null, shift: 8, width: 8 },
    { name: "level", ty: null, shift: 32, width: 8 },
  ],
});

const skillsField = field("skills", "bits", {
  parts: [
    { name: "trade", ty: null, shift: 0, width: 4 },
    { name: "reserved_1", ty: null, shift: 4, width: 4 },
  ],
});

const flagsField = field("troop_flags", "flags:tf_male,tf_female,tf_undead,tf_hero,tf_guarantee_", {
  zero: "tf_male",
  default: 0,
  flagConstants,
});

const inventoryField = field("inventory", "list:ref:items", { default: [] });
const nameField = field("name", "text", { required: true });
const pluralField = field("plural_name", "text", { optional: true });
const factionField = field("faction", "ref:factions", { required: true });
const upgradeField = field("upgrade_1", "ref:troops", { optional: true, default: 0, none: 0 });
const faceField = field("face_code", "number_raw", { optional: true });
const idField = field("id", "raw", { required: true });

const schema: WorkshopSchema = {
  table: "troops",
  kind: "troop",
  idPrefix: "trp_",
  list: true,
  fields: [idField, nameField, pluralField, flagsField, inventoryField, attributesField, skillsField, factionField, upgradeField, faceField],
};

const tf = (name: string, ty: string, value: unknown, text: string, written = true): TableField => ({
  name,
  ty,
  written,
  value,
  text,
});

function baseRecord(): TableRecord {
  return {
    kind: "troop",
    id: "guard_one",
    mode: "new",
    like: "swadian_recruit",
    file: "features/demo.uw",
    line: 3,
    error: null,
    fields: [
      tf("id", "raw", "guard_one", "guard_one"),
      tf("name", "text", "Guard One", '"Guard One"'),
      tf("plural_name", "text", "Guard Ones", '"Guard Ones"'),
      tf("troop_flags", "flags:tf_", ["tf_male"], "[tf_male]", false),
      tf("inventory", "list:ref:items", ["itm_sword", "itm_shield"], "[itm_sword, itm_shield]", false),
      tf("attributes", "bits", null, "{strength 10, agility 10, level 5}", false),
      tf("skills", "bits", null, "{trade 2, reserved_1 0}", false),
      tf("faction", "ref:factions", "fac_kingdom_1", "fac_kingdom_1", false),
      tf("upgrade_1", "ref:troops", "none", "none", false),
      tf("face_code", "number_raw", 4, "4", false),
    ],
  };
}

test("initialDisplay decodes text, flags, lists, refs, numbers and bits", () => {
  const rec = baseRecord();
  const f = (name: string) => rec.fields.find((x) => x.name === name);
  assert.equal(initialDisplay(f("name"), nameField), "Guard One");
  assert.equal(initialDisplay(f("troop_flags"), flagsField), "[tf_male]");
  assert.equal(initialDisplay(f("inventory"), inventoryField), "[itm_sword, itm_shield]");
  assert.equal(initialDisplay(f("faction"), factionField), "fac_kingdom_1");
  assert.equal(initialDisplay(f("upgrade_1"), upgradeField), "none");
  assert.equal(initialDisplay(f("face_code"), faceField), "4");
  assert.equal(initialDisplay(f("attributes"), attributesField, "strength"), "10");
  assert.equal(initialDisplay(f("attributes"), attributesField, "level"), "5");
  assert.equal(fmtMilli(1250), "1.25");
  // Backend record/atlas values for number_milli are record-text decimals.
  assert.equal(initialDisplay(tf("weight", "number_milli", 1.5, "1.5"), field("weight", "number_milli")), "1.5");
  assert.equal(initialDisplay(tf("coherence", "number_milli", 0.9, "0.9"), field("coherence", "number_milli")), "0.9");
});

test("S08 number_milli helpers keep record-text decimals and reject partial input", () => {
  assert.equal(fmtDecimal(52.5), "52.5");
  assert.equal(fmtDecimal(-0.05), "-0.05");
  assert.equal(normalizeDecimalInput("0,25"), "0.25");
  assert.equal(normalizeDecimalInput(" +0.5 "), "0.5");
  assert.equal(normalizeDecimalInput("0."), null);
  assert.equal(normalizeDecimalInput("abc"), null);
  const sf = field("coherence", "number_milli", { required: true });
  assert.equal(kitTextForNonBits(sf, "0.5"), "0.5");
  assert.equal(kitTextForNonBits(sf, "0,25"), "0.25");
  assert.ok(parseTextList('["a", "b c"]').length === 2);
  assert.equal(serializeTextList(["a", 'b "c"']), '["a", "b \\"c\\""]');
  assert.deepEqual(parseMilliList("[0.5, -0.25]"), ["0.5", "-0.25"]);
  assert.equal(serializeMilliList(["0,5", "1"]), "[0.5, 1]");
});

test("partValues handles decoded struct object, packed number and struct text", () => {
  const asObj = tf("attributes", "bits", { strength: 11, agility: 7, level: 20 }, "");
  const parts = partValues(asObj, attributesField);
  assert.equal(parts.get("strength"), "11");
  assert.equal(parts.get("agility"), "7");
  assert.equal(parts.get("level"), "20");
  const packed = tf("skills", "bits", Number(0x21n), "");
  assert.equal(partValues(packed, skillsField).get("trade"), "1");
  assert.equal(partValues(packed, skillsField).get("reserved_1"), "2");
  const txt = tf("attributes", "bits", null, "{strength 10, agility 12}");
  const parsed = partValues(txt, attributesField);
  assert.equal(parsed.get("strength"), "10");
  assert.equal(parsed.get("agility"), "12");
  assert.equal(parsed.get("level"), "0");
  assert.equal(bitsStructText(attributesField, (p) => ({ strength: "11", agility: "7", level: "20" }[p] ?? "0")), "{strength 11, agility 7, level 20}");
});

test("flag helpers: zero constant, radio female, round trip and unknown flags", () => {
  assert.deepEqual(parseFlagNamesFromText("[tf_male]"), ["tf_male"]);
  assert.deepEqual(parseFlagNamesFromText("[tf_female, tf_hero]"), ["tf_female", "tf_hero"]);
  assert.equal(serializeFlags([], flagsField), "[tf_male]");
  assert.equal(serializeFlags(["tf_hero", "tf_female"], flagsField), "[tf_female, tf_hero]");
  const on = toggleFlagText("[tf_male]", "tf_hero", flagsField);
  assert.equal(on, "[tf_hero]");
  const off = toggleFlagText(on, "tf_hero", flagsField);
  assert.equal(off, "[tf_male]");
  const female = toggleFlagText("[tf_male]", "tf_female", flagsField, true);
  assert.equal(female, "[tf_female]");
  const male = toggleFlagText(female, "tf_female", flagsField, true);
  assert.equal(male, "[tf_male]");
  // Unknown/rest bits stay in the textual list when toggling.
  const withRest = parseFlagNamesFromText("[tf_hero, {rest 4}]");
  assert.ok(withRest.includes("{rest 4}"));
  const toggledRest = toggleFlagText("[tf_hero, {rest 4}]", "tf_female", flagsField);
  assert.ok(toggledRest.includes("{rest 4}"), toggledRest);
  assert.ok(toggledRest.includes("tf_female"), toggledRest);
});

test("list helpers: parse, serialize, add, move, remove", () => {
  assert.deepEqual(parseRefListFromText("[itm_sword, itm_shield]"), ["itm_sword", "itm_shield"]);
  assert.equal(serializeRefList(["itm_sword", "itm_shield"]), "[itm_sword, itm_shield]");
  assert.equal(addToListText("[itm_sword]", "itm_axe"), "[itm_sword, itm_axe]");
  assert.equal(addToListText("[itm_sword]", "itm_sword"), "[itm_sword]");
  assert.equal(moveInListText("[a, b, c]", 2, -1), "[a, c, b]");
  assert.equal(moveInListText("[a, b, c]", 0, -1), "[a, b, c]");
  assert.equal(removeFromListText("[a, b, c]", 1), "[a, c]");
  assert.equal(removeFromListText("[a]", 0), "[]");
});

test("computeEdits: unchanged record has no edits; scalar + packed parts + clear", () => {
  const rec = baseRecord();
  const key = "k";
  let state: EditorState = cloneEditorState(EMPTY_EDITOR_STATE);
  const none = computeEdits(rec, schema, key, state, null);
  assert.equal(none.edits.length, 0);
  assert.equal(none.clears.length, 0);
  assert.equal(none.dirtyParts, 0);

  state = cloneEditorState(EMPTY_EDITOR_STATE);
  state.values[key] = {
    name: 'Guard "Two"',
    "attributes.strength": "14",
    "attributes.level": "9",
    "skills.trade": "5",
    "troop_flags": "[tf_female, tf_hero, tf_guarantee_armor]",
  };
  const out = computeEdits(rec, schema, key, state, null);
  const byName = new Map(out.edits.map((e) => [e.name, e.text]));
  assert.equal(byName.get("name"), '"Guard \\"Two\\""');
  assert.equal(byName.get("attributes"), "{strength 14, agility 10, level 9}");
  assert.equal(byName.get("skills"), "{trade 5, reserved_1 0}");
  assert.equal(byName.get("troop_flags"), "[tf_female, tf_hero, tf_guarantee_armor]");
  assert.equal(out.dirtyParts, 1 + 2 + 1 + 1);

  state.cleared[key] = { plural_name: true, attributes: true };
  const cleared = computeEdits(rec, schema, key, state, null);
  assert.deepEqual(cleared.clears.sort(), ["attributes", "plural_name"]);
  assert.ok(!cleared.edits.some((e) => e.name === "attributes"));
});

test("computeEdits: new draft writes differences from like base; duplicate seed forces writes", () => {
  const rec = baseRecord();
  const key = "draft1";
  const draft: NewDraft = {
    key,
    id: "guard_one",
    kind: "troop",
    table: "troops",
    mode: "new",
    like: "swadian_recruit",
    file: "features/demo.uw",
    baseFields: rec.fields,
    seed: {},
  };
  const view = draftRecord(draft, schema);
  let state = cloneEditorState(EMPTY_EDITOR_STATE);
  assert.equal(computeEdits(view, schema, key, state, draft).edits.length, 0);
  state.values[key] = { "attributes.level": "8", name: "Guard Two" };
  const edits = computeEdits(view, schema, key, state, draft).edits;
  const byName = new Map(edits.map((e) => [e.name, e.text]));
  assert.equal(byName.get("name"), '"Guard Two"');
  assert.equal(byName.get("attributes"), "{strength 10, agility 10, level 8}");

  // Duplicate / override draft: seeded fields are written even when equal to the base.
  const seededDraft: NewDraft = { ...draft, seed: { name: true, attributes: true } };
  state = cloneEditorState(EMPTY_EDITOR_STATE);
  state.values[key] = {
    name: "Guard One",
    "attributes.strength": "10",
    "attributes.agility": "10",
    "attributes.level": "5",
  };
  const seeded = computeEdits(view, schema, key, state, seededDraft).edits;
  const seededNames = seeded.map((e) => e.name).sort();
  assert.deepEqual(seededNames, ["attributes", "name"]);
});

test("computeEdits: like none reports missing required fields", () => {
  const draft: NewDraft = {
    key: "d2",
    id: "fresh_guard",
    kind: "troop",
    table: "troops",
    mode: "new",
    like: null,
    file: "main.uw",
    baseFields: [],
    seed: {},
  };
  const view = draftRecord(draft, schema);
  const state = cloneEditorState(EMPTY_EDITOR_STATE);
  const out = computeEdits(view, schema, "d2", state, draft);
  assert.ok(out.missingRequired.includes("name"));
  assert.ok(out.missingRequired.includes("faction"));
  assert.ok(!out.missingRequired.includes("attributes"), "packed attributes default to zero parts");
  // Filling required fields removes them from the missing list and writes them.
  state.values.d2 = { name: "Fresh", faction: "fac_kingdom_1", face_code: "1" };
  const filled = computeEdits(view, schema, "d2", state, draft);
  assert.ok(!filled.missingRequired.includes("name"));
  const names = filled.edits.map((e) => e.name);
  assert.ok(names.includes("name"));
  assert.ok(names.includes("faction"));
  assert.ok(names.includes("face_code"));
});

test("parsePartInt enforces widths; item types/chips and upgrades work", () => {
  assert.deepEqual(parsePartInt("15", 4), { ok: true, value: 15, max: 15 });
  assert.equal(parsePartInt("16", 4).ok, false);
  assert.equal(parsePartInt("-1", 4).ok, false);
  assert.equal(parsePartInt("abc", 4).ok, false);
  assert.equal(parsePartInt("1023", 10).ok, true);

  const sword = baseRecord();
  sword.id = "itm_iron_sword";
  sword.mode = "native" as unknown as TableRecord["mode"];
  sword.fields = [
    tf("item_flags", "flags:itp_", ["itp_type_one_handed_weapon", "itp_merchandise"], "[itp_type_one_handed_weapon, itp_merchandise]"),
    tf("value", "number_raw", 120, "120"),
    tf("item_stats", "bits", null, "{swing_damage 24, weight 15}"),
  ];
  assert.equal(itemTypeOf(sword), "itp_type_one_handed_weapon");
  assert.ok(itemSummary(sword).includes("Tek El Silah"));
  assert.ok(itemSummary(sword).includes("Değer 120"));
  assert.deepEqual(itemTypeChips([sword]).map((c) => c.label), ["Tek El Silah"]);

  const upgrades = new Map<string, string[]>([
    ["a", ["b"]],
    ["b", ["c"]],
    ["c", ["a"]],
    ["d", ["none"]],
  ]);
  assert.deepEqual(upgradeCycle("a", upgrades), ["a", "b", "c", "a"]);
  assert.equal(upgradeCycle("d", upgrades), null);
});

test("troopWarnings: guarantee/inventory, 64 slots, attribute hints and broken refs", () => {
  const armor = {
    ...baseRecord(),
    id: "itm_leather",
    fields: [tf("item_flags", "flags:itp_", ["itp_type_body_armor"], "[itp_type_body_armor]")],
  };
  const items = new Map<string, TableRecord>([[armor.id, armor]]);
  const base = {
    recordId: "guard_one",
    flagsText: "[tf_guarantee_armor, tf_guarantee_horse]",
    inventoryIds: ["itm_leather", "itm_missing"],
    attributes: { strength: "10", agility: "9", level: "5" },
    upgrades: new Map<string, string[]>([["guard_one", ["guard_one"]]]),
    itemsById: items,
    knownTroops: new Set(["guard_one"]),
    knownFactions: new Set(["fac_kingdom_1"]),
    factionId: "fac_missing",
    itemTypeLabel: (t: string) => t,
    flagNames: [],
  };
  const warnings = troopWarnings(base).map((w) => w.text).join("\n");
  assert.ok(warnings.includes("tanınmayan eşya: itm_missing"));
  assert.ok(warnings.includes("At garantisi"));
  assert.ok(!warnings.includes("Zırh garantisi"), "armor guarantee satisfied by body armor");
  assert.ok(!warnings.includes("3'ün katı"), "no fake multiple-of-3 attribute rule");
  assert.ok(warnings.includes("döngüye"));
  assert.ok(warnings.includes("Fraksiyon bulunamadı"));
  const many = troopWarnings({
    ...base,
    flagsText: "[tf_male]",
    inventoryIds: Array.from({ length: 65 }, () => "itm_leather"),
    attributes: { strength: "12" },
    upgrades: new Map(),
    factionId: "fac_kingdom_1",
  }).map((w) => w.text);
  assert.ok(many.some((t) => t.includes("64 yuvayı aşıyor")));
  assert.ok(many.some((t) => t.includes("Tek El") === false));
});

test("duplicateKeys flags repeated definitions across files", () => {
  const a = { ...baseRecord(), file: "a.uw", line: 1 };
  const b = { ...baseRecord(), file: "b.uw", line: 7 };
  const dup = duplicateKeys([a, b]);
  assert.equal(dup.size, 2);
  const native = { ...baseRecord(), mode: "native" as unknown as TableRecord["mode"], file: "atlas" };
  assert.equal(duplicateKeys([a, native]).size, 0);
});

// --- S07 item form model tests ------------------------------------------------

const itemFlagConstants = [
  { name: "itp_type_horse", value: 1, bit: 0 },
  { name: "itp_type_one_handed_wpn", value: 2, bit: 1 },
  { name: "itp_force_attach_left_hand", value: 256, bit: 8 },
  { name: "itp_unique", value: 4096, bit: 12 },
  { name: "itp_primary", value: 4194304, bit: 22 },
  { name: "itp_merchandise", value: 65536, bit: 16 },
];

const itemFlagsField = field("item_flags", "flags:itp_", {
  required: true,
  enums: [
    {
      mask: 255,
      maskText: "255",
      prefix: "itp_type_",
      options: [
        { name: "itp_type_horse", value: 1, bit: 0 },
        { name: "itp_type_one_handed_wpn", value: 2, bit: 1 },
        { name: "itp_type_two_handed_wpn", value: 3, bit: null },
      ],
    },
    {
      mask: 3840,
      maskText: "itp_attachment_mask",
      prefix: "itp_attach_armature",
      options: [
        { name: "itp_force_attach_left_hand", value: 256, bit: 8 },
        { name: "itp_attach_armature", value: 3840, bit: null },
      ],
    },
  ],
  flagConstants: itemFlagConstants,
});

const itemCapsField = field("item_capabilities", "flags:itcf_", {
  required: true,
  enums: [
    {
      mask: 1044480,
      maskText: "itcf_shoot_mask",
      prefix: "itcf_shoot_",
      options: [
        { name: "itcf_shoot_bow", value: 4096, bit: 12 },
        { name: "itcf_shoot_crossbow", value: 16384, bit: 14 },
      ],
    },
    {
      mask: 34091302912,
      maskText: "itcf_carry_mask",
      prefix: "itcf_carry_",
      options: [{ name: "itcf_carry_bow_back", value: 5905580032, bit: null }],
    },
  ],
  flagConstants: [
    { name: "itcf_thrust_onehanded", value: 1, bit: 0 },
    { name: "itcf_shoot_bow", value: 4096, bit: 12 },
    { name: "itcf_shoot_crossbow", value: 16384, bit: 14 },
    { name: "itcf_carry_bow_back", value: 5905580032, bit: null },
    { name: "itcf_force_64_bits", value: -9223372036854775808, bit: 63 },
  ],
});

const itemStatsField = field("item_stats", "bits", {
  required: true,
  parts: [
    { name: "head_armor", ty: null, shift: 0, width: 8 },
    { name: "body_armor", ty: null, shift: 8, width: 8 },
    { name: "weight", ty: null, shift: 24, width: 8 },
    { name: "swing_damage", ty: null, shift: 50, width: 8 },
    { name: "swing_damage_type", ty: null, shift: 58, width: 2 },
    { name: "thrust_damage_type", ty: null, shift: 68, width: 2 },
    { name: "abundance", ty: null, shift: 110, width: 8 },
  ],
});

const meshesField = field("meshes", "list:tuple:text,number_raw", { default: [] });
const itemSchema: WorkshopSchema = {
  table: "items",
  kind: "item",
  idPrefix: "itm_",
  list: true,
  fields: [
    field("id", "raw", { required: true }),
    field("name", "text", { required: true }),
    meshesField,
    itemFlagsField,
    itemCapsField,
    field("value", "number_raw", { required: true }),
    itemStatsField,
    field("modifier_bits", "flags:imodbit_", { default: 0 }),
    field("triggers", "raw", { optional: true }),
    field("sold_in", "list:ref:factions", { optional: true, default: [] }),
  ],
};

function baseItemRecord(): TableRecord {
  return {
    kind: "item",
    id: "test_sword",
    mode: "new",
    like: "practice_sword",
    file: "features/items.uw",
    line: 5,
    error: null,
    fields: [
      tf("id", "raw", "test_sword", "test_sword"),
      tf("name", "text", "Test Sword", '"Test Sword"', false),
      tf("meshes", "list:tuple:text,number_raw", { list: [["practice_sword", 0], ["practice_sword_lod", 1]] }, '[("practice_sword", 0), ("practice_sword_lod", 1)]', false),
      tf("item_flags", "flags:itp_", { list: ["itp_type_one_handed_wpn", "itp_primary"] }, "[itp_type_one_handed_wpn, itp_primary]", false),
      tf("item_capabilities", "flags:itcf_", { list: ["itcf_thrust_onehanded"] }, "[itcf_thrust_onehanded]", false),
      tf("value", "number_raw", 120, "120", false),
      tf("item_stats", "bits", null, "{head_armor 0, body_armor 0, weight 6, swing_damage 28, swing_damage_type 0, thrust_damage_type 1, abundance 100}", false),
      tf("modifier_bits", "flags:imodbit_", { list: [] }, "[]", false),
      tf("triggers", "raw", "", "", false),
      tf("sold_in", "list:ref:factions", { list: ["fac_kingdom_1"] }, "[fac_kingdom_1]", false),
    ],
  };
}

test("item fields decode from DTO list shapes and kit text", () => {
  const rec = baseItemRecord();
  const f = (name: string) => rec.fields.find((x) => x.name === name);
  assert.equal(initialDisplay(f("item_flags"), itemFlagsField), "[itp_type_one_handed_wpn, itp_primary]");
  assert.equal(initialDisplay(f("item_capabilities"), itemCapsField), "[itcf_thrust_onehanded]");
  assert.equal(initialDisplay(f("modifier_bits"), field("modifier_bits", "flags:imodbit_", { default: 0 })), "[]");
  assert.equal(initialDisplay(f("meshes"), meshesField), '[("practice_sword", 0), ("practice_sword_lod", 1)]');
  assert.equal(initialDisplay(f("item_stats"), itemStatsField, "weight"), "6");
  assert.equal(initialDisplay(f("sold_in"), field("sold_in", "list:ref:factions")), "[fac_kingdom_1]");
  // Decoded flags arrive as {list:[...]}; rest structs stay visible.
  const wrapped = tf("item_flags", "flags:itp_", { list: ["itp_type_one_handed_wpn", { rest: 32 }] }, "");
  assert.deepEqual(parseFlagNamesFromText(serializeFlags(parseFlagNamesFromText(initialDisplay(wrapped, itemFlagsField)), itemFlagsField)).includes("{rest 32}"), true);
  // Text fallback still works when no decoded value is present.
  const textOnly = tf("item_flags", "flags:itp_", null, "[itp_type_one_handed_wpn, itp_merchandise]");
  assert.equal(initialDisplay(textOnly, itemFlagsField), "[itp_type_one_handed_wpn, itp_merchandise]");
});

test("item enum selectors replace only their masked group and keep other bits", () => {
  const names = parseFlagNamesFromText("[itp_type_one_handed_wpn, itp_primary, itp_merchandise]");
  assert.equal(selectedEnumOption(names, itemFlagsField, 0), "itp_type_one_handed_wpn");
  assert.equal(selectedEnumOption(names, itemFlagsField, 1), null);
  assert.deepEqual(enumOptionNames(itemFlagsField, 0), ["itp_type_horse", "itp_type_one_handed_wpn", "itp_type_two_handed_wpn"]);
  const twoHanded = setEnumFlagText("[itp_type_one_handed_wpn, itp_primary, itp_merchandise]", itemFlagsField, 0, "itp_type_two_handed_wpn");
  assert.ok(twoHanded.includes("itp_type_two_handed_wpn"));
  assert.ok(!twoHanded.includes("itp_type_one_handed_wpn"));
  assert.ok(twoHanded.includes("itp_primary") && twoHanded.includes("itp_merchandise"));
  const attach = setEnumFlagText(twoHanded, itemFlagsField, 1, "itp_force_attach_left_hand");
  assert.ok(attach.includes("itp_force_attach_left_hand"));
  const switched = setEnumFlagText(attach, itemFlagsField, 1, "itp_attach_armature");
  assert.ok(!switched.includes("itp_force_attach_left_hand"));
  assert.ok(switched.includes("itp_attach_armature"));
  const cleared = setEnumFlagText(switched, itemFlagsField, 1, null);
  assert.ok(!cleared.includes("itp_attach_armature"));
  assert.ok(cleared.includes("itp_primary"));
  // Capability group select also clears enum-managed bits only.
  const caps = setEnumFlagText("[itcf_thrust_onehanded, itcf_shoot_bow, itcf_force_64_bits]", itemCapsField, 0, "itcf_shoot_crossbow");
  assert.ok(caps.includes("itcf_shoot_crossbow"));
  assert.ok(!caps.includes("itcf_shoot_bow"));
  assert.ok(caps.includes("itcf_thrust_onehanded") && caps.includes("itcf_force_64_bits"));
  // Checkboxes exclude constants owned by enum selectors.
  const checkables = checkableFlagConstants(itemFlagsField).map((c) => c.name);
  assert.ok(checkables.includes("itp_primary"));
  assert.ok(!checkables.includes("itp_type_one_handed_wpn"));
  assert.ok(!checkables.includes("itp_force_attach_left_hand"));
  const capCheckables = checkableFlagConstants(itemCapsField).map((c) => c.name);
  assert.ok(capCheckables.includes("itcf_thrust_onehanded"));
  assert.ok(!capCheckables.includes("itcf_shoot_bow"));
});

test("tuple rows roundtrip: mesh add/update/move/remove and blank rows survive", () => {
  const text = serializeTupleRows([{ name: "iron_sword_01", value: "0" }, { name: "iron_sword_lod", value: "1" }]);
  assert.equal(text, '[("iron_sword_01", 0), ("iron_sword_lod", 1)]');
  assert.deepEqual(parseTupleRowsFromText(text), [{ name: "iron_sword_01", value: "0" }, { name: "iron_sword_lod", value: "1" }]);
  const decoded = tf("meshes", "list:tuple:text,number_raw", { list: [["spear", 0], ["lod", "2"]] }, "");
  assert.deepEqual(parseTupleRows(decoded), [{ name: "spear", value: "0" }, { name: "lod", value: "2" }]);
  let current = addTupleRowText(text, "extra", "3");
  assert.equal(current, '[("iron_sword_01", 0), ("iron_sword_lod", 1), ("extra", 3)]');
  current = updateTupleRowText(current, 0, { name: "iron_sword_main", value: "2" });
  assert.ok(current.includes('("iron_sword_main", 2)'));
  current = moveTupleRowText(current, 2, -1);
  assert.ok(current.indexOf("extra") < current.indexOf("iron_sword_lod"));
  current = removeTupleRowText(current, 0);
  assert.ok(!current.includes("iron_sword_main"));
  // A blank row stays visible while the user types its name.
  const blank = addTupleRowText("[]", "", "0");
  assert.equal(blank, '[("", 0)]');
  assert.deepEqual(parseTupleRowsFromText(blank), [{ name: "", value: "0" }]);
  assert.deepEqual(parseTupleRowsFromText(""), []);
});

test("computeEdits item: edits every field group, clears written optional fields, like none required", () => {
  const rec = baseItemRecord();
  const key = "item1";
  let state = cloneEditorState(EMPTY_EDITOR_STATE);
  const unchanged = computeEdits(rec, itemSchema, key, state, null);
  assert.equal(unchanged.edits.length, 0);
  assert.equal(unchanged.clears.length, 0);

  state = cloneEditorState(EMPTY_EDITOR_STATE);
  state.values[key] = {
    name: "Iron Sword",
    meshes: '[("iron_sword_01", 0), ("iron_sword_lod", 1)]',
    item_flags: "[itp_type_two_handed_wpn, itp_primary, itp_merchandise]",
    item_capabilities: "[itcf_thrust_onehanded, itcf_shoot_crossbow]",
    value: "350",
    "item_stats.weight": "8",
    "item_stats.swing_damage": "34",
    modifier_bits: "[imodbit_rusty]",
    triggers: "{ start_tick }",
    sold_in: "[fac_kingdom_1, fac_kingdom_2]",
  };
  const out = computeEdits(rec, itemSchema, key, state, null);
  const byName = new Map(out.edits.map((e) => [e.name, e.text]));
  assert.equal(byName.get("name"), '"Iron Sword"');
  assert.equal(byName.get("meshes"), '[("iron_sword_01", 0), ("iron_sword_lod", 1)]');
  assert.ok(byName.get("item_flags")?.includes("itp_type_two_handed_wpn"));
  assert.ok(byName.get("item_flags")?.includes("itp_merchandise"));
  assert.ok(byName.get("item_capabilities")?.includes("itcf_shoot_crossbow"));
  assert.equal(byName.get("value"), "350");
  assert.ok(byName.get("item_stats")?.includes("weight 8"));
  assert.ok(byName.get("item_stats")?.includes("swing_damage 34"));
  assert.ok(byName.get("item_stats")?.includes("thrust_damage_type 1"));
  assert.equal(byName.get("modifier_bits"), "[imodbit_rusty]");
  assert.equal(byName.get("triggers"), "{ start_tick }");
  assert.equal(byName.get("sold_in"), "[fac_kingdom_1, fac_kingdom_2]");
  assert.equal(out.dirtyParts, 10);

  state.cleared[key] = { triggers: true, sold_in: true, modifier_bits: true };
  const cleared = computeEdits(rec, itemSchema, key, state, null);
  assert.deepEqual(cleared.clears.sort(), ["modifier_bits", "sold_in", "triggers"]);
  assert.ok(!cleared.edits.some((e) => e.name === "sold_in" || e.name === "triggers" || e.name === "modifier_bits"));

  // New draft from like base writes differences; like none lists missing required scalar fields.
  const draft: NewDraft = {
    key: "d",
    id: "fresh_item",
    kind: "item",
    table: "items",
    mode: "new",
    like: "practice_sword",
    file: "features/items.uw",
    baseFields: rec.fields,
    seed: {},
  };
  const view = draftRecord(draft, itemSchema);
  let dstate = cloneEditorState(EMPTY_EDITOR_STATE);
  assert.equal(computeEdits(view, itemSchema, "d", dstate, draft).edits.length, 0);
  dstate.values.d = { "item_stats.weight": "10", meshes: '[("fresh", 0)]', value: "450" };
  const dedits = computeEdits(view, itemSchema, "d", dstate, draft);
  const dmap = new Map(dedits.edits.map((e) => [e.name, e.text]));
  assert.equal(dmap.get("meshes"), '[("fresh", 0)]');
  assert.equal(dmap.get("value"), "450");
  assert.ok(dmap.get("item_stats")?.includes("weight 10"));

  const noneDraft: NewDraft = { ...draft, key: "n", id: "scratch_item", like: null, baseFields: [] };
  const noneView = draftRecord(noneDraft, itemSchema);
  let nstate = cloneEditorState(EMPTY_EDITOR_STATE);
  const missing = computeEdits(noneView, itemSchema, "n", nstate, noneDraft);
  assert.ok(missing.missingRequired.includes("name"));
  assert.ok(missing.missingRequired.includes("value"));
  assert.ok(!missing.missingRequired.includes("item_stats"));
  nstate.values.n = { name: "Scratch", value: "5" };
  const filled = computeEdits(noneView, itemSchema, "n", nstate, noneDraft);
  assert.ok(!filled.missingRequired.includes("name"));
  assert.ok(filled.edits.some((e) => e.name === "name" && e.text === '"Scratch"'));
  assert.ok(filled.edits.some((e) => e.name === "item_stats" && e.text.includes("{head_armor 0")));
});

test("item validation, hints, type labels, prominent stats and weight", () => {
  assert.equal(itemTypeOfNames("[itp_type_one_handed_wpn, itp_primary]"), "itp_type_one_handed_wpn");
  assert.equal(itemTypeLabel("itp_type_one_handed_wpn"), "Tek El Silah");
  assert.equal(itemTypeLabel("itp_type_two_handed_wpn"), "İki El Silah");
  assert.equal(itemTypeLabel(""), "Tür seçilmedi");
  const rec = baseItemRecord();
  rec.fields[3] = tf("item_flags", "flags:itp_", { list: ["itp_type_one_handed_wpn", "itp_primary"] }, "[itp_type_one_handed_wpn, itp_primary]");
  assert.equal(itemTypeOf(rec), "itp_type_one_handed_wpn");
  assert.ok(itemSummary(rec).includes("Tek El Silah"));
  assert.ok(itemSummary(rec).includes("Ağırlık 6"));

  const stats = ["head_armor", "weight", "body_armor", "swing_damage"];
  const armor = prominentItemStats("itp_type_body_armor", stats);
  assert.ok(armor.prominent.includes("body_armor"));
  assert.ok(armor.prominent.includes("weight"));
  assert.ok(armor.others.includes("swing_damage"));
  assert.deepEqual(prominentItemStats("", stats), { prominent: stats, others: [] });
  assert.equal(ITEM_STAT_LABELS.thrust_damage_type, "Dürtme Hasar Türü");
  assert.equal(itemWeightKg("6"), (1.5).toLocaleString("tr-TR", { maximumFractionDigits: 2 }));
  assert.equal(itemWeightKg("x"), null);

  const errors = validateItemInputs({
    value: "abc",
    stats: [
      { name: "weight", raw: "300", width: 8 },
      { name: "swing_damage_type", raw: "2", width: 2 },
      { name: "head_armor", raw: "", width: 8 },
    ],
    meshes: [
      { name: "", value: "0" },
      { name: "ok", value: "x" },
    ] as TupleRow[],
  });
  assert.ok(errors.some((e) => e.includes("Değer")));
  assert.ok(errors.some((e) => e.includes("Ağırlık") && e.includes("0–255")));
  assert.ok(!errors.some((e) => e.includes("Kesme Hasar Türü")));
  assert.ok(errors.some((e) => e.includes("satır 1") && e.includes("mesh adı")));
  assert.ok(errors.some((e) => e.includes("satır 2") && e.includes("değer")));
  assert.deepEqual(
    validateItemInputs({ value: "0", stats: [{ name: "weight", raw: "6", width: 8 }], meshes: [{ name: "mesh", value: "0" }] }),
    [],
  );

  const known = new Set(["fac_kingdom_1"]);
  const warns = itemWarnings({
    flagsText: "[itp_type_one_handed_wpn, itp_unique]",
    soldIn: ["fac_kingdom_1", "fac_missing"],
    meshes: [],
    knownFactions: known,
  }).map((w) => w.text).join("\n");
  assert.ok(warns.includes("itp_merchandise kapalı"));
  assert.ok(warns.includes("bulunamadı: fac_missing"));
  assert.ok(warns.includes("Mesh listesi boş"));
  assert.ok(!warns.includes("Tür seçilmedi"));
  const emptyType = itemWarnings({
    flagsText: "[]",
    soldIn: [],
    meshes: [{ name: "mesh", value: "0" }],
    knownFactions: known,
  }).map((w) => w.text);
  assert.ok(emptyType.some((t) => t.includes("Tür seçilmedi")));
  assert.ok(!emptyType.some((t) => t.includes("Mesh listesi boş")));
});

// --- S08: generic schema-driven forms, typed stacks and 27-table metadata --

test("S08 generic type parsing recognises list/tuple/ref/flags and nested refs", () => {
  const stacks = parseFieldType("list:tuple:ref:troops,number_raw,flags:pmf_");
  assert.equal(stacks.kind, "list");
  if (stacks.kind === "list") {
    assert.equal(stacks.inner.kind, "tuple");
    if (stacks.inner.kind === "tuple") {
      assert.equal(stacks.inner.elems[0]?.kind, "ref");
      if (stacks.inner.elems[0]?.kind === "ref") assert.equal(stacks.inner.elems[0].table, "troops");
      assert.equal(stacks.inner.elems[2]?.kind, "flags");
    }
  }
  assert.deepEqual(refTablesInType("list:tuple:ref:troops,number_raw,flags:pmf_"), ["troops"]);
  assert.deepEqual(refTablesInType("list:tuple:number_raw,list:ref:items"), ["items"]);
  assert.equal(parseFieldType("tuple:number_milli,number_milli").kind, "tuple");
  assert.equal(parseFieldType("flags:sf_base_att_,sf_effects_party").kind, "flags");
  assert.equal(parseFieldType("raw").kind, "raw");
});

test("S08 typed tuple/list helpers roundtrip every schema shape", () => {
  const partyStacks = '[("outlaws", -0.05)]';
  const rows = parseTypedTupleList('[(trp_player, 1, [pmf_is_prisoner]), ("a,b", 2, [])]');
  assert.deepEqual(rows, [["trp_player", "1", "[pmf_is_prisoner]"], ['"a,b"', "2", "[]"]]);
  assert.equal(serializeTypedTupleList(rows), '[(trp_player, 1, [pmf_is_prisoner]), ("a,b", 2, [])]');
  assert.equal(normalizeTupleListText("[]"), "[]");
  assert.equal(normalizeTupleListText(""), "[]");
  assert.equal(listItemCount("list:tuple:text,number_milli", partyStacks), 1);
  assert.equal(listItemCount("list:ref:items", "[itm_a, itm_b]"), 2);
  assert.equal(listItemCount("list:text", '["a", "b"]'), 2);
  assert.equal(listItemCount("list:number_milli", "[0.5, 0.25]"), 2);
  assert.deepEqual(parseTupleElements("(17, 52.5)"), ["17", "52.5"]);
  assert.equal(serializeTupleElements(["17", "52.5"]), "(17, 52.5)");
  assert.equal(
    normalizeTupleListText('[(trp_player, 1, []), (trp_swadian_recruit, 2, [pmf_is_prisoner])]'),
    '[(trp_player, 1, []), (trp_swadian_recruit, 2, [pmf_is_prisoner])]',
  );
  assert.equal(elementDisplay(parseFieldType("text"), '"hi"'), "hi");
  assert.equal(elementRawFromDisplay(parseFieldType("text"), 'a"b'), '"a\\"b"');
  assert.equal(elementRawFromDisplay(parseFieldType("number_milli"), "0.25"), "0.25");
  assert.equal(serializeTupleElements(["a", "b"]), "(a, b)");
  assert.equal(serializeTextList(["x"]), '["x"]');
  assert.equal(parseTextList(serializeTextList(["a", "b"])).join("|"), "a|b");
  assert.equal(serializeMilliList(["0.5", "-0.25"]), "[0.5, -0.25]");
  assert.deepEqual(parseMilliList("[0.5, -0.25]"), ["0.5", "-0.25"]);
});

test("S08 party-template stacks typed editor parses and serializes numeric tuples", () => {
  const parsed = parseTemplateStacks("[(25, 10, 20), (35, 4, 8, 1)]");
  assert.deepEqual(parsed, [
    { troop: "25", min: "10", max: "20", flagsMask: "0" },
    { troop: "35", min: "4", max: "8", flagsMask: "1" },
  ]);
  assert.equal(serializeTemplateStacks(parsed), "[(25, 10, 20), (35, 4, 8, 1)]");
  const withNames = parseTemplateStacks("[(trp_looter, 4, 8, [pmf_is_prisoner])]");
  assert.equal(withNames[0]?.flagsMask, "1");
  assert.equal(serializeTemplateStacks([{ troop: "25", min: "1", max: "2", flagsMask: "0" }]), "[(25, 1, 2)]");
});

test("S08 bits parts read typed flags/ref names from the printed struct text", () => {
  const partyFlags = field("party_flags", "bits", {
    parts: [
      { name: "icon", ty: "ref:map_icons", shift: 0, width: 8 },
      { name: "flags", ty: "flags:pf_", shift: 8, width: 19 },
      { name: "carry_goods", ty: null, shift: 48, width: 8 },
    ],
  });
  const rec = tf(
    "party_flags",
    "bits",
    1099511628032,
    "{icon icon_town, flags [pf_show_faction], carry_goods 0, carry_gold 0}",
    false,
  );
  assert.equal(initialDisplay(rec, partyFlags, "icon"), "icon_town");
  assert.equal(initialDisplay(rec, partyFlags, "flags"), "[pf_show_faction]");
  assert.equal(initialDisplay(rec, partyFlags, "carry_goods"), "0");
  const empty = tf("party_flags", "bits", null, "", false);
  assert.equal(initialDisplay(empty, partyFlags, "icon"), "");
  assert.equal(initialDisplay(empty, partyFlags, "flags"), "[]");
  assert.equal(initialDisplay(empty, partyFlags, "carry_goods"), "0");
});

test("S08 tuple flags element uses a source-valid zero constant and single ident", () => {
  assert.equal(TUPLE_ZERO_FLAG_CONSTANT, "pf_label_small");
  assert.deepEqual(tupleFlagNames("[]"), []);
  assert.deepEqual(tupleFlagNames("pf_label_small"), []);
  assert.deepEqual(tupleFlagNames("[pmf_is_prisoner]"), ["pmf_is_prisoner"]);
  assert.deepEqual(tupleFlagNames("pmf_is_prisoner"), ["pmf_is_prisoner"]);
  assert.equal(flagsElementSource([]), "pf_label_small");
  assert.equal(flagsElementSource(["pmf_is_prisoner"]), "pmf_is_prisoner");
});

test("S08 metadata covers all 27 tables and every schema field exactly once", () => {
  const tables = Object.keys(SCHEMA_FIELD_CONTRACT);
  assert.equal(tables.length, 27);
  const special = ["party_templates", "parties", "factions", "skills", "scene_props", "quests"];
  for (const [table, fields] of Object.entries(SCHEMA_FIELD_CONTRACT)) {
    const meta = getTableMeta(table);
    assert.ok(meta.recordLabel.length > 0, `${table} recordLabel`);
    assert.ok(meta.listLabel.length > 0, `${table} listLabel`);
    const groups = orderedGroups(meta, fields);
    const placed = groups.flatMap((g) => g.fields);
    assert.deepEqual([...placed].sort(), [...fields].sort(), `${table} fields grouped once`);
    if (special.includes(table)) {
      for (const f of fields) assert.ok(meta.labels[f], `${table}.${f} Turkish label`);
      assert.ok(groups.length >= 3, `${table} grouped form`);
    }
  }
  assert.equal(getTableMeta("party_templates").widgets.stacks, "template-stacks");
  assert.ok(getTableMeta("factions").notes.faction_color?.includes("doğrulanmadı"));
  assert.ok(getTableMeta("party_templates").notes.stacks?.includes("raw"));
});

test("S08 validation enforces tuples, decimals, typed stacks and party-template stacks", () => {
  const partiesSchema: WorkshopSchema = {
    table: "parties",
    kind: "party",
    idPrefix: "p_",
    list: false,
    fields: [
      field("id", "raw"),
      field("name", "text", { required: true }),
      field("initial_coordinates", "tuple:number_milli,number_milli", { required: true }),
      field("stacks", "list:tuple:ref:troops,number_raw,flags:pmf_", { default: [] }),
    ],
  };
  const vals: Record<string, string> = {
    name: "Test",
    initial_coordinates: "(17, 52.5)",
    stacks: "[(trp_player, 1, pf_label_small)]",
  };
  const get = (sf: WorkshopSchemaField) => vals[sf.name] ?? "";
  assert.deepEqual(validateRecordInputs(partiesSchema, "parties", get), []);
  vals.initial_coordinates = "(17, abc)";
  let errs = validateRecordInputs(partiesSchema, "parties", get);
  assert.ok(errs.some((e) => e.text.includes("ondalıklı")), errs.map((e) => e.text).join("\n"));
  vals.initial_coordinates = "(17, 52.5)";
  vals.stacks = "[(trp_player, 1)]";
  errs = validateRecordInputs(partiesSchema, "parties", get);
  assert.ok(errs.some((e) => e.text.includes("3 değer")), errs.map((e) => e.text).join("\n"));
  vals.stacks = "[(trp_player, x, pmf_is_prisoner)]";
  errs = validateRecordInputs(partiesSchema, "parties", get);
  assert.ok(errs.some((e) => e.text.includes("tam sayı olmalı")), errs.map((e) => e.text).join("\n"));
  vals.stacks = "[(trp_player, 1, pf_label_small)]";
  vals.name = "";
  errs = validateRecordInputs(partiesSchema, "parties", get);
  assert.ok(errs.some((e) => e.field === "name" && e.text.includes("zorunlu")));

  const ptSchema: WorkshopSchema = {
    table: "party_templates",
    kind: "party_template",
    idPrefix: "pt_",
    list: false,
    fields: [field("id", "raw"), field("name", "text", { required: true }), field("stacks", "raw", { required: true })],
  };
  const ptVals: Record<string, string> = { name: "Host", stacks: "[(25, 10, 20), (35, 4, 8, 1)]" };
  assert.deepEqual(validateRecordInputs(ptSchema, "party_templates", (sf) => ptVals[sf.name] ?? ""), []);
  ptVals.stacks = "[(25, 10)]";
  errs = validateRecordInputs(ptSchema, "party_templates", (sf) => ptVals[sf.name] ?? "");
  assert.ok(errs.some((e) => e.text.includes("3 ya da 4 değer")), errs.map((e) => e.text).join("\n"));
});

test("S08 computeEdits writes number_milli decimals, typed tuple lists and clears", () => {
  const factionSchema: WorkshopSchema = {
    table: "factions",
    kind: "faction",
    idPrefix: "fac_",
    list: false,
    fields: [
      field("id", "raw"),
      field("name", "text", { required: true }),
      field("faction_flags", "bits", {
        parts: [
          { name: "always_hide_label", ty: null, shift: 0, width: 1 },
          { name: "max_player_rating", ty: null, shift: 8, width: 8 },
        ],
      }),
      field("coherence", "number_milli", { required: true }),
      field("relations", "list:tuple:text,number_milli", { default: [] }),
      field("ranks", "raw", { required: true }),
      field("faction_color", "number_raw", { optional: true }),
    ],
  };
  const rec: TableRecord = {
    kind: "faction",
    id: "fac_test",
    mode: "new",
    like: "kingdom_1",
    file: "features/f.uw",
    line: 2,
    error: null,
    fields: [
      tf("id", "raw", "fac_test", "fac_test"),
      tf("name", "text", "Test", '"Test"', false),
      tf("faction_flags", "bits", null, "{always_hide_label 0, max_player_rating 0}", false),
      tf("coherence", "number_milli", 0.9, "0.9", false),
      tf("relations", "list:tuple:text,number_milli", [["outlaws", -0.05]], '[("outlaws", -0.05)]', false),
      tf("ranks", "raw", [], "[]", false),
      tf("faction_color", "number_raw", 0, "0", false),
    ],
  };
  const key = "f1";
  let state = cloneEditorState(EMPTY_EDITOR_STATE);
  state.values[key] = {
    "faction_flags.always_hide_label": "1",
    coherence: "0.5",
    relations: '[("kingdom_2", -0.25), ("kingdom_3", 0.5)]',
  };
  const out = computeEdits(rec, factionSchema, key, state, null);
  const byName = new Map(out.edits.map((e) => [e.name, e.text]));
  assert.equal(byName.get("faction_flags"), "{always_hide_label 1, max_player_rating 0}");
  assert.equal(byName.get("coherence"), "0.5");
  assert.equal(byName.get("relations"), '[("kingdom_2", -0.25), ("kingdom_3", 0.5)]');
  assert.equal(out.dirtyParts, 3);
  state = cloneEditorState(EMPTY_EDITOR_STATE);
  state.cleared[key] = { ranks: true };
  const cleared = computeEdits(rec, factionSchema, key, state, null);
  assert.deepEqual(cleared.clears, ["ranks"]);
  const draft: NewDraft = {
    key: "d",
    id: "s08_fac",
    kind: "faction",
    table: "factions",
    mode: "new",
    like: null,
    file: "main.uw",
    baseFields: [],
    seed: {},
  };
  const view = draftRecord(draft, factionSchema);
  const missing = computeEdits(view, factionSchema, "d", cloneEditorState(EMPTY_EDITOR_STATE), draft);
  assert.ok(missing.missingRequired.includes("name"));
  assert.ok(missing.missingRequired.includes("coherence"));
  assert.ok(missing.missingRequired.includes("ranks"));
});

test("S08 warnings cover broken refs, stacks rules, mesh, skills and configurable shape changes", () => {
  const ptSchema: WorkshopSchema = {
    table: "party_templates",
    kind: "party_template",
    idPrefix: "pt_",
    list: false,
    fields: [
      field("id", "raw"),
      field("name", "text"),
      field("faction", "ref:factions"),
      field("stacks", "raw"),
    ],
  };
  const vals: Record<string, string> = {
    faction: "fac_missing",
    stacks:
      "[(25, 10, 20), (35, 4, 8, 1), (99, 5, 2), (35, 1, 1, 4), (35, 1, 1), (35, 1, 1), (35, 1, 1)]",
  };
  const displays = (sf: WorkshopSchemaField) => vals[sf.name] ?? "";
  const warns = schemaRecordWarnings({
    table: "party_templates",
    schema: ptSchema,
    meta: getTableMeta("party_templates"),
    recordId: "pt_test",
    draftLike: null,
    isOverride: false,
    display: displays,
    known: (table) => (table === "factions" ? new Set(["fac_kingdom_1"]) : new Set(["trp_swadian_recruit"])),
    idPrefixOf: (table) => (table === "factions" ? "fac_" : "trp_"),
    knownTroopIndexes: new Set([25, 35]),
  });
  const text = warns.map((w) => w.text).join("\n");
  assert.ok(text.includes("en fazla 6"), text);
  assert.ok(text.includes("birlik indeksi"), text);
  assert.ok(text.includes("en az"), text);
  assert.ok(text.includes("bilinmeyen üye bayrak"), text);
  assert.ok(text.includes("hedef bulunamadı"), text);

  // Reference helpers tolerate fac_/trp_ prefixes and dotted paths.
  assert.deepEqual(refVariants("fac_kingdom_1", "fac_").sort(), ["fac_kingdom_1", "kingdom_1"]);
  assert.ok(refInKnown("fac_kingdom_1", new Set(["kingdom_1"]), "fac_"));
  assert.ok(refsEqual("trp_player", "player", "trp_"));
  assert.ok(refsEqual("faction.kingdom_1", "fac_kingdom_1", "fac_"));
  assert.deepEqual(extractRefValues(parseFieldType("list:ref:factions"), "[fac_kingdom_1, fac_kingdom_2]"), [
    { table: "factions", token: "fac_kingdom_1" },
    { table: "factions", token: "fac_kingdom_2" },
  ]);
  assert.deepEqual(extractRefValues(parseFieldType("list:tuple:ref:troops,number_raw,flags:pmf_"), "[(trp_player, 1, pmf_is_prisoner)]"), [
    { table: "troops", token: "trp_player" },
  ]);

  const sceneSchema: WorkshopSchema = {
    table: "scene_props",
    kind: "scene_prop",
    idPrefix: "spr_",
    list: false,
    fields: [field("id", "raw"), field("mesh_name", "text")],
  };
  const sceneWarns = schemaRecordWarnings({
    table: "scene_props",
    schema: sceneSchema,
    meta: getTableMeta("scene_props"),
    recordId: "spr_x",
    draftLike: null,
    isOverride: false,
    display: (sf) => (sf.name === "mesh_name" ? "missing_mesh" : "spr_x"),
    known: () => new Set(),
    meshKnown: () => false,
  });
  assert.ok(sceneWarns.some((w) => w.text.includes("BRF'de bulunamadı")));

  const skillSchema: WorkshopSchema = {
    table: "skills",
    kind: "skill",
    idPrefix: "skl_",
    list: false,
    fields: [field("id", "raw"), field("name", "text"), field("maximum_level", "number_raw"), field("description", "text")],
  };
  const skillWarns = schemaRecordWarnings({
    table: "skills",
    schema: skillSchema,
    meta: getTableMeta("skills"),
    recordId: "skl_x",
    draftLike: null,
    isOverride: false,
    display: (sf) => (sf.name === "maximum_level" ? "0" : ""),
    known: () => new Set(),
  });
  const skillText = skillWarns.map((w) => w.text).join("\n");
  assert.ok(skillText.includes("Azami seviye 0"));
  assert.ok(skillText.includes("Ad boş"));
  assert.ok(skillText.includes("Açıklama boş"));
});

test("wide integers (face codes) keep every digit", () => {
  const text = "6724590433320233934322779735076119692987884466761552101376";
  const field = { name: "face_code", ty: "number_raw", written: false, value: Number(text), text };
  assert.equal(initialDisplay(field, undefined), text);
});
