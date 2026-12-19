// Pure model + command tests for S09 (Record Workshop bulk edit, compare,
// delete/revert override, backup-aware save/undo command) — esbuild + node --test.
import test from "node:test";
import assert from "node:assert/strict";
import type { TableField, TableRecord } from "../../api";
import {
  EMPTY_EDITOR_STATE,
  cloneEditorState,
  computeEdits,
  initialDisplay,
  type EditorState,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";
import {
  applyBulkChangesToState,
  bulkFlagChoices,
  bulkListChoices,
  bulkNumericChoices,
  bulkRefChoices,
  copyGroupsFor,
  planBulkEdit,
  replaceRefInText,
  resolveBulkPlan,
  type BulkChange,
  type BulkTarget,
} from "./bulkModel";
import {
  buildCompareSide,
  compareRecords,
  countCompareDiffs,
  diffSequences,
  filterCompareRows,
  planCompareApply,
  valuesEqual,
  type CompareSideInput,
} from "./compareModel";
import {
  buildDeleteNewOp,
  buildRevertOverrideOp,
  canDeleteNewRecord,
  canRevertOverride,
  deleteConfirmMessage,
  revertConfirmMessage,
  type LifecycleEntry,
} from "./recordLifecycle";
import { SaveRecordsWorkshopCommand, type WorkshopApplyFn } from "./workshopCommands";
import type { WorkshopChange } from "./workshopApi";
import { getTableMeta } from "./tableForms";
import { recordKey } from "./workshopModel";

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

const flagConstants = [
  { name: "tf_male", value: 0, bit: null },
  { name: "tf_female", value: 1, bit: 0 },
  { name: "tf_undead", value: 2, bit: 1 },
  { name: "tf_hero", value: 16, bit: 4 },
  { name: "tf_guarantee_armor", value: 2097152, bit: 21 },
];

const attributesField = field("attributes", "bits", {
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
const proficienciesField = field("weapon_proficiencies", "bits", {
  parts: [
    { name: "one_handed", ty: null, shift: 0, width: 10 },
    { name: "two_handed", ty: null, shift: 10, width: 10 },
  ],
});

const troopSchema: WorkshopSchema = {
  table: "troops",
  kind: "troop",
  idPrefix: "trp_",
  list: true,
  fields: [
    field("id", "raw", { required: true }),
    field("name", "text", { required: true }),
    field("plural_name", "text", { optional: true }),
    field("troop_flags", "flags:tf_male,tf_female,tf_undead,tf_hero,tf_guarantee_", {
      zero: "tf_male",
      flagConstants,
    }),
    field("faction", "ref:factions", { required: true }),
    field("inventory", "list:ref:items", { default: [] }),
    attributesField,
    proficienciesField,
    skillsField,
    field("face_code", "number_raw", { optional: true }),
    field("face_code_2", "number_raw", { optional: true }),
    field("upgrade_1", "ref:troops", { optional: true }),
  ],
};

const tf = (name: string, ty: string, value: unknown, text: string, written = true): TableField => ({
  name,
  ty,
  written,
  value,
  text,
});

interface TroopOpts {
  name?: string;
  flags?: string;
  faction?: string;
  inventory?: string;
  strength?: string;
  agility?: string;
  level?: string;
  trade?: string;
  oneHanded?: string;
  face?: string;
  written?: Record<string, boolean>;
}

function makeTroop(id: string, opts: TroopOpts = {}, mode: "new" | "override" = "new"): TableRecord {
  const w = (name: string, fallback = true) => opts.written?.[name] ?? fallback;
  const name = opts.name ?? `Ad ${id}`;
  const inventory = opts.inventory ?? "[itm_sword]";
  const flags = opts.flags ?? "[tf_male]";
  const attrs = `{strength ${opts.strength ?? "10"}, agility ${opts.agility ?? "10"}, level ${opts.level ?? "5"}}`;
  const skills = `{trade ${opts.trade ?? "2"}, reserved_1 0}`;
  const profs = `{one_handed ${opts.oneHanded ?? "40"}, two_handed 10}`;
  return {
    kind: "troop",
    id,
    mode,
    like: mode === "new" ? "swadian_recruit" : null,
    file: "features/demo.uw",
    line: 10,
    error: null,
    fields: [
      tf("id", "raw", id, id),
      tf("name", "text", name, JSON.stringify(name), w("name")),
      tf("plural_name", "text", `${name}s`, JSON.stringify(`${name}s`), false),
      tf("troop_flags", "flags:tf_", null, flags, w("troop_flags", false)),
      tf("faction", "ref:factions", opts.faction ?? "fac_a", opts.faction ?? "fac_a", w("faction", false)),
      tf("inventory", "list:ref:items", null, inventory, w("inventory", false)),
      tf("attributes", "bits", null, attrs, w("attributes", false)),
      tf("weapon_proficiencies", "bits", null, profs, false),
      tf("skills", "bits", null, skills, w("skills", false)),
      tf("face_code", "number_raw", Number(opts.face ?? "4"), opts.face ?? "4", w("face_code", false)),
      tf("face_code_2", "number_raw", 0, "0", false),
      tf("upgrade_1", "ref:troops", "none", "none", false),
    ],
  };
}

function targetFor(rec: TableRecord, state: EditorState = EMPTY_EDITOR_STATE): BulkTarget {
  const key = recordKey(rec);
  return {
    key,
    id: rec.id,
    isDraft: false,
    display: (sf, part) => {
      const f = rec.fields.find((x) => x.name === sf.name);
      if (state.cleared[key]?.[sf.name]) return "";
      const dk = part ? `${sf.name}.${part}` : sf.name;
      return state.values[key]?.[dk] ?? initialDisplay(f, sf, part);
    },
  };
}

// --- bulk numeric -----------------------------------------------------------

test("S09 bulk numeric: set/add/sub/mul, milli decimals and explicit clip resolution", () => {
  const meta = getTableMeta("troops");
  const t1 = makeTroop("trp_a", { level: "5", strength: "10", trade: "2", face: "4" });
  const t2 = makeTroop("trp_b", { level: "20", strength: "250", trade: "12", face: "9" });
  const t3 = makeTroop("trp_c", { level: "5", strength: "10", trade: "7", face: "4" });
  const ctx = { schema: troopSchema, meta, targets: [targetFor(t1), targetFor(t2), targetFor(t3)] };

  const choices = bulkNumericChoices(troopSchema, meta);
  assert.ok(choices.some((c) => c.key === "attributes.level" && c.max === 255));
  assert.ok(choices.some((c) => c.key === "weapon_proficiencies.one_handed" && c.max === 1023));
  assert.ok(choices.some((c) => c.key === "skills.trade" && c.max === 15));
  assert.ok(choices.some((c) => c.key === "face_code" && c.kind === "number_raw"));
  assert.ok(!choices.some((c) => c.key === "troop_flags"));

  const levelAdd = planBulkEdit(ctx, { op: "numeric", fieldKey: "attributes.level", mode: "add", amount: "3" });
  assert.equal(levelAdd.errors.length, 0);
  assert.equal(levelAdd.changes.length, 3);
  assert.deepEqual(levelAdd.changes.map((c) => [c.recordId, c.before, c.after]), [
    ["trp_a", "5", "8"],
    ["trp_b", "20", "23"],
    ["trp_c", "5", "8"],
  ]);
  assert.equal(levelAdd.changes[0]!.draftKey, "attributes.level");
  assert.equal(levelAdd.changes[0]!.packField, "attributes");

  const levelMul = planBulkEdit(ctx, { op: "numeric", fieldKey: "attributes.level", mode: "mul", amount: "2" });
  assert.equal(levelMul.changes.find((c) => c.recordId === "trp_b")?.after, "40");

  const faceSub = planBulkEdit(ctx, { op: "numeric", fieldKey: "face_code", mode: "sub", amount: "2" });
  assert.equal(faceSub.changes.find((c) => c.recordId === "trp_a")?.after, "2");
  assert.equal(faceSub.changes.length, 3); // 9-2=7 and 4-2=2 twice

  // 4-bit skill clips at 15 and is reported, not silently accepted.
  const clipped = planBulkEdit(ctx, { op: "numeric", fieldKey: "skills.trade", mode: "add", amount: "5" });
  assert.equal(clipped.changes.length, 3);
  const clipRow = clipped.changes.find((c) => c.recordId === "trp_b")!;
  assert.equal(clipRow.status, "clipped");
  assert.equal(clipRow.after, "15");
  assert.match(clipRow.note ?? "", /sınır!/);
  assert.match(clipRow.note ?? "", /15/);
  assert.equal(clipped.clippedCount, 1);
  const blocked = resolveBulkPlan(clipped, { approveClip: false, skipProblematic: false });
  assert.equal(blocked.blocked, true);
  assert.equal(blocked.changes.length, 0);
  const approved = resolveBulkPlan(clipped, { approveClip: true, skipProblematic: false });
  assert.equal(approved.blocked, false);
  assert.equal(approved.changes.length, 3);
  const skipped = resolveBulkPlan(clipped, { approveClip: false, skipProblematic: true });
  assert.equal(skipped.blocked, false);
  assert.deepEqual(skipped.changes.map((c) => c.recordId).sort(), ["trp_a", "trp_c"]);
  assert.equal(skipped.skippedRecords, 1);

  // Set mode and invalid amount.
  const set = planBulkEdit(ctx, { op: "numeric", fieldKey: "face_code", mode: "set", amount: "12" });
  assert.ok(set.changes.every((c) => c.after === "12"));
  const badAmount = planBulkEdit(ctx, { op: "numeric", fieldKey: "face_code", mode: "add", amount: "1.5" });
  assert.ok(badAmount.errors.length > 0);
  assert.equal(resolveBulkPlan(badAmount, { approveClip: true, skipProblematic: true }).blocked, true);

  // number_milli arithmetic stays decimal (record-text) form.
  const milliSchema: WorkshopSchema = {
    table: "factions",
    kind: "faction",
    idPrefix: "fac_",
    list: false,
    fields: [field("id", "raw"), field("coherence", "number_milli"), field("name", "text")],
  };
  const fac: TableRecord = {
    kind: "faction",
    id: "fac_x",
    mode: "new",
    like: "fac_kingdom_1",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [tf("id", "raw", "fac_x", "fac_x"), tf("coherence", "number_milli", 0.9, "0.9"), tf("name", "text", "X", '"X"')],
  };
  const mCtx = { schema: milliSchema, meta: getTableMeta("factions"), targets: [targetFor(fac)] };
  const added = planBulkEdit(mCtx, { op: "numeric", fieldKey: "coherence", mode: "add", amount: "0,25" });
  assert.equal(added.errors.length, 0, added.errors.join("; "));
  assert.equal(added.changes[0]!.before, "0.9");
  assert.equal(added.changes[0]!.after, "1.15");
  const multiplied = planBulkEdit(mCtx, { op: "numeric", fieldKey: "coherence", mode: "mul", amount: "1.5" });
  assert.equal(multiplied.changes[0]!.after, "1.35");
});

// --- flags / set / list / replace reference ---------------------------------

test("S09 bulk flags, set value, list add/remove and replace reference", () => {
  const meta = getTableMeta("troops");
  const t1 = makeTroop("trp_a", { flags: "[tf_male]" });
  const t2 = makeTroop("trp_b", { flags: "[tf_female, tf_hero]" });
  const t3 = makeTroop("trp_c", { flags: "[tf_hero]" });
  const ctx = { schema: troopSchema, meta, targets: [targetFor(t1), targetFor(t2), targetFor(t3)] };

  const flagChoices = bulkFlagChoices(troopSchema, meta);
  assert.equal(flagChoices.length, 1);
  assert.equal(flagChoices[0]!.field, "troop_flags");
  assert.ok(flagChoices[0]!.flags.some((f) => f.name === "tf_hero"));

  const flags = planBulkEdit(ctx, {
    op: "flags",
    fieldKey: "troop_flags",
    actions: { tf_hero: "on", tf_female: "off" },
  });
  assert.equal(flags.errors.length, 0);
  assert.deepEqual(flags.changes.map((c) => [c.recordId, c.before, c.after]), [
    ["trp_a", "[tf_male]", "[tf_hero]"],
    ["trp_b", "[tf_female, tf_hero]", "[tf_hero]"],
  ]);
  const offLast = planBulkEdit(
    { schema: troopSchema, meta, targets: [targetFor(t2)] },
    { op: "flags", fieldKey: "troop_flags", actions: { tf_female: "off", tf_hero: "off" } },
  );
  assert.equal(offLast.changes[0]!.after, "[tf_male]", "empty flags fall back to the zero constant");
  const unknownFlag = planBulkEdit(ctx, { op: "flags", fieldKey: "troop_flags", actions: { tf_bogus: "on" } });
  assert.ok(unknownFlag.errors.length > 0);
  const noActions = planBulkEdit(ctx, { op: "flags", fieldKey: "troop_flags", actions: {} });
  assert.ok(noActions.errors.length > 0);

  const set = planBulkEdit(ctx, { op: "set", field: "name", value: "Yeni Ad" });
  assert.equal(set.changes.length, 3);
  assert.equal(set.changes[0]!.after, "Yeni Ad");
  const setSame = planBulkEdit(
    { schema: troopSchema, meta, targets: [targetFor(t1)] },
    { op: "set", field: "name", value: "Ad trp_a" },
  );
  assert.equal(setSame.changes.length, 0);
  const setInvalid = planBulkEdit(ctx, { op: "set", field: "name", value: "" });
  assert.ok(setInvalid.errors.length > 0, "required text rejects empty");
  const setFaction = planBulkEdit(ctx, { op: "set", field: "faction", value: "fac_b" });
  assert.equal(setFaction.changes.length, 3, "all three default to fac_a");

  const listChoices = bulkListChoices(troopSchema, meta);
  assert.deepEqual(listChoices.map((c) => [c.field, c.kind, c.refTable]), [["inventory", "ref", "items"]]);
  const l1 = makeTroop("trp_l1", { inventory: "[itm_sword]" });
  const l2 = makeTroop("trp_l2", { inventory: "[itm_sword, itm_bow]" });
  const l3 = makeTroop("trp_l3", { inventory: "[itm_sword, itm_shield, itm_sword]" });
  const lctx = { schema: troopSchema, meta, targets: [targetFor(l1), targetFor(l2), targetFor(l3)] };
  const addBow = planBulkEdit(lctx, { op: "list", field: "inventory", action: "add", value: "itm_bow" });
  assert.deepEqual(addBow.changes.map((c) => [c.recordId, c.after]), [
    ["trp_l1", "[itm_sword, itm_bow]"],
    ["trp_l3", "[itm_sword, itm_shield, itm_sword, itm_bow]"],
  ]);
  const removeSword = planBulkEdit(lctx, { op: "list", field: "inventory", action: "remove", value: "itm_sword" });
  assert.deepEqual(removeSword.changes.map((c) => [c.recordId, c.after]), [
    ["trp_l1", "[]"],
    ["trp_l2", "[itm_bow]"],
    ["trp_l3", "[itm_shield]"],
  ]);
  const bigInv = "[" + Array.from({ length: 64 }, (_, i) => "itm_" + i).join(", ") + "]";
  const l64 = makeTroop("trp_64", { inventory: bigInv });
  const add65 = planBulkEdit(
    { schema: troopSchema, meta, targets: [targetFor(l64)] },
    { op: "list", field: "inventory", action: "add", value: "itm_extra" },
  );
  assert.match(add65.changes[0]!.note ?? "", /64/);

  // list:text schema.
  const scenesSchema: WorkshopSchema = {
    table: "scenes",
    kind: "scene",
    idPrefix: "scn_",
    list: false,
    fields: [field("id", "raw"), field("passages", "list:text")],
  };
  const scn: TableRecord = {
    kind: "scene",
    id: "scn_x",
    mode: "new",
    like: "random_scene",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [tf("id", "raw", "scn_x", "scn_x"), tf("passages", "list:text", null, '["a", "b c"]', false)],
  };
  const sctx = { schema: scenesSchema, meta: getTableMeta("scenes"), targets: [targetFor(scn)] };
  const addText = planBulkEdit(sctx, { op: "list", field: "passages", action: "add", value: "yeni geçiş" });
  assert.equal(addText.changes[0]!.after, '["a", "b c", "yeni geçiş"]');
  const removeText = planBulkEdit(sctx, { op: "list", field: "passages", action: "remove", value: "b c" });
  assert.equal(removeText.changes[0]!.after, '["a"]');
  const emptyListVal = planBulkEdit(sctx, { op: "list", field: "passages", action: "add", value: "   " });
  assert.ok(emptyListVal.errors.length > 0);

  // replace reference: scalar ref, list:ref (all occurrences), tuple/list:tuple.
  const refChoices = bulkRefChoices(troopSchema, meta);
  assert.ok(refChoices.some((c) => c.field === "faction"));
  assert.ok(refChoices.some((c) => c.field === "inventory"));
  assert.ok(refChoices.some((c) => c.field === "upgrade_1"));
  const r1 = makeTroop("trp_r1", { faction: "fac_old", inventory: "[itm_old, itm_keep, itm_old]" });
  const r2 = makeTroop("trp_r2", { faction: "fac_keep", inventory: "[itm_keep]" });
  const rctx = { schema: troopSchema, meta, targets: [targetFor(r1), targetFor(r2)] };
  const replaceInv = planBulkEdit(rctx, {
    op: "replace_ref",
    fieldKey: "inventory",
    oldId: "itm_old",
    newId: "itm_new",
  });
  assert.equal(replaceInv.changes.length, 1);
  assert.equal(replaceInv.changes[0]!.after, "[itm_new, itm_keep, itm_new]");
  const replaceFac = planBulkEdit(rctx, {
    op: "replace_ref",
    fieldKey: "faction",
    oldId: "fac_old",
    newId: "fac_new",
  });
  assert.equal(replaceFac.changes.length, 1);
  assert.equal(replaceFac.changes[0]!.after, "fac_new");
  const sameError = planBulkEdit(rctx, {
    op: "replace_ref",
    fieldKey: "faction",
    oldId: "fac_old",
    newId: "fac_old",
  });
  assert.ok(sameError.errors.length > 0);
  const emptyNew = planBulkEdit(rctx, { op: "replace_ref", fieldKey: "faction", oldId: "fac_old", newId: " " });
  assert.ok(emptyNew.errors.length > 0);
  // tuple + list:tuple replace helper.
  assert.equal(
    replaceRefInText(
      { kind: "tuple", elems: [{ kind: "ref", table: "troops", ty: "ref:troops" }, { kind: "number_raw", ty: "number_raw" }], ty: "tuple:ref:troops,number_raw" },
      "(trp_old, 3)",
      "trp_old",
      "trp_new",
    ),
    "(trp_new, 3)",
  );
  assert.equal(
    replaceRefInText(
      {
        kind: "list",
        inner: {
          kind: "tuple",
          elems: [
            { kind: "ref", table: "troops", ty: "ref:troops" },
            { kind: "number_raw", ty: "number_raw" },
          ],
          ty: "tuple:ref:troops,number_raw",
        },
        ty: "list:tuple:ref:troops,number_raw",
      },
      "[(trp_old, 3), (trp_keep, 1)]",
      "trp_old",
      "trp_new",
    ),
    "[(trp_new, 3), (trp_keep, 1)]",
  );
});

// --- copy from source + draft state application -----------------------------

test("S09 bulk copy from source groups and draft state application", () => {
  const meta = getTableMeta("troops");
  const source = makeTroop("trp_src", {
    name: "Kaynak",
    faction: "fac_b",
    inventory: "[itm_bow, itm_arrows]",
    flags: "[tf_hero, tf_female]",
    strength: "24",
    agility: "12",
    level: "26",
    trade: "5",
    face: "7",
  });
  const t1 = makeTroop("trp_t1", { flags: "[tf_male]", faction: "fac_a", strength: "10", agility: "12", level: "5", trade: "2" });
  const t2 = makeTroop("trp_t2", {
    name: "Kaynak",
    faction: "fac_b",
    inventory: "[itm_bow, itm_arrows]",
    flags: "[tf_hero, tf_female]",
    strength: "24",
    agility: "12",
    level: "26",
    trade: "5",
    face: "7",
  });
  const srcTarget = targetFor(source);
  const ctx = {
    schema: troopSchema,
    meta,
    targets: [targetFor(t1), targetFor(t2), srcTarget],
    source: srcTarget,
  };
  const groups = copyGroupsFor("troops", troopSchema, meta);
  assert.deepEqual(groups.map((g) => g.id), ["faction", "attributes", "proficiencies", "skills", "inventory", "flags", "face"]);
  const plan = planBulkEdit(ctx, {
    op: "copy",
    sourceKey: srcTarget.key,
    groups: ["faction", "attributes", "skills", "inventory", "flags", "face"],
  });
  assert.equal(plan.errors.length, 0);
  assert.ok(plan.changes.every((c) => c.entryKey === srcTarget.key ? false : true));
  // t2 identical to source in selected groups -> no changes; source itself skipped.
  assert.ok(plan.changes.every((c) => c.recordId === "trp_t1"), plan.changes.map((c) => c.recordId).join(","));
  const byKey = new Map(plan.changes.map((c) => [c.draftKey, c]));
  assert.equal(byKey.get("faction")?.after, "fac_b");
  assert.equal(byKey.get("inventory")?.after, "[itm_bow, itm_arrows]");
  assert.equal(byKey.get("troop_flags")?.after, "[tf_female, tf_hero]");
  assert.equal(byKey.get("face_code")?.after, "7");
  assert.equal(byKey.get("attributes.strength")?.after, "24");
  assert.equal(byKey.get("attributes.level")?.after, "26");
  assert.ok(!byKey.has("attributes.agility"), "equal attribute part is not copied");
  assert.equal(byKey.get("skills.trade")?.after, "5");
  assert.ok(!byKey.has("name"), "name group not selected");
  assert.equal(byKey.get("attributes.strength")?.label, "Öznitelikler › Güç");

  const missingSource = planBulkEdit({ ...ctx, source: null }, { op: "copy", sourceKey: srcTarget.key, groups: ["faction"] });
  assert.ok(missingSource.errors.length > 0);
  const noGroups = planBulkEdit(ctx, { op: "copy", sourceKey: srcTarget.key, groups: [] });
  assert.ok(noGroups.errors.length > 0);

  // Apply changes to a cloned draft state; pending clear on the pack is lifted.
  const state = cloneEditorState(EMPTY_EDITOR_STATE);
  const t1Key = recordKey(t1);
  state.cleared[t1Key] = { attributes: true, plural_name: true };
  const beforeSnapshot = cloneEditorState(state);
  const next = applyBulkChangesToState(state, plan.changes);
  assert.deepEqual(state, beforeSnapshot, "input state is not mutated");
  assert.deepEqual(next.cleared[t1Key], { plural_name: true });
  assert.equal(state.values[t1Key], undefined);
  const edits = computeEdits(t1, troopSchema, t1Key, next, null);
  const editMap = new Map(edits.edits.map((e) => [e.name, e.text]));
  assert.equal(editMap.get("faction"), "fac_b");
  assert.equal(editMap.get("inventory"), "[itm_bow, itm_arrows]");
  assert.equal(editMap.get("troop_flags"), "[tf_female, tf_hero]");
  assert.equal(editMap.get("face_code"), "7");
  assert.match(editMap.get("attributes") ?? "", /strength 24/);
  assert.match(editMap.get("attributes") ?? "", /level 26/);
  assert.match(editMap.get("skills") ?? "", /trade 5/);
  assert.ok(edits.clears.includes("plural_name"), "unrelated pending clear stays");
  const names = edits.edits.map((e) => e.name);
  assert.ok(!names.includes("name"), "name untouched");
});

// --- compare model -----------------------------------------------------------

test("S09 compare: field/bits/list/raw diffs, filters, cross-table and apply plan", () => {
  const meta = getTableMeta("troops");
  const aRec = makeTroop(
    "trp_a",
    {
      name: "Swadian Knight",
      flags: "[tf_hero]",
      faction: "fac_swadia",
      inventory: "[itm_sword, itm_shield, itm_boots]",
      strength: "24",
      agility: "12",
      level: "26",
      trade: "4",
      face: "4",
    },
    "new",
  );
  // Mark written flags for badge checks: name, attributes...
  aRec.fields = aRec.fields.map((f) => (f.name === "name" ? { ...f, written: true } : f));
  const bRec = makeTroop(
    "trp_b",
    {
      name: "Vaegir Knight",
      flags: "[tf_hero]",
      faction: "fac_swadia",
      inventory: "[itm_sword, itm_axe]",
      strength: "24",
      agility: "12",
      level: "24",
      trade: "5",
      face: "4",
    },
    "new",
  );
  bRec.fields = bRec.fields.map((f) => (f.name === "name" ? { ...f, written: false } : f));
  const sideInput = (rec: TableRecord, isNative = false, isDraft = false): CompareSideInput => ({
    entryKey: recordKey(rec),
    table: "troops",
    schema: troopSchema,
    meta,
    record: rec,
    isNative,
    isDraft,
    display: (sf, part) => {
      const f = rec.fields.find((x) => x.name === sf.name);
      return initialDisplay(f, sf, part);
    },
    fieldWritten: (sf) => rec.fields.find((f) => f.name === sf.name)?.written === true,
    fieldDirty: isDraft ? () => true : undefined,
  });
  const a = buildCompareSide(sideInput(aRec));
  const b = buildCompareSide(sideInput(bRec));
  const result = compareRecords(a, b);
  assert.equal(result.sameTable, true);
  assert.equal(result.comparedFieldCount, troopSchema.fields.length - 1);
  assert.equal(result.rows.some((r) => r.field === "id"), false);
  const row = (id: string) => result.rows.find((r) => r.id === id);
  assert.equal(row("name")?.equal, false);
  assert.equal(row("name")?.label, "Tekil Ad");
  assert.equal(row("name")?.aBadge, "Yazılan");
  assert.equal(row("name")?.bBadge, "Kalıtım: swadian_recruit");
  assert.equal(row("faction")?.equal, true);
  assert.equal(row("faction")?.aTouched, false);
  assert.equal(row("attributes.level")?.equal, false);
  assert.equal(row("attributes.level")?.label, "Öznitelikler › Seviye");
  assert.equal(row("attributes.strength")?.equal, true);
  assert.equal(row("attributes.strength")?.kind, "bits");
  assert.equal(row("skills.trade")?.equal, false);
  assert.equal(row("skills.trade")?.label, "Beceriler › Ticaret");
  const inv = row("inventory")!;
  assert.equal(inv.kind, "list");
  assert.equal(inv.equal, false);
  assert.ok(inv.lines?.some((l) => l.op === "change" && l.a === "itm_shield" && l.b === "itm_axe"));
  assert.ok(inv.lines?.some((l) => l.op === "remove" && l.a === "itm_boots"));
  assert.equal(countCompareDiffs(result.rows) >= 5, true);

  // Filters: only differences hides equal rows; expandParts controls equal bits parts.
  const base = filterCompareRows(result.rows, { onlyDifferent: true, hideInherited: false, expandParts: false });
  assert.ok(base.every((r) => !r.equal));
  const expanded = filterCompareRows(result.rows, { onlyDifferent: false, hideInherited: false, expandParts: false });
  assert.ok(!expanded.some((r) => r.id === "attributes.strength" && r.equal), "equal bits part stays folded");
  const expandedParts = filterCompareRows(result.rows, { onlyDifferent: false, hideInherited: false, expandParts: true });
  assert.ok(expandedParts.some((r) => r.id === "attributes.strength" && r.equal));
  const onlyYazilan = filterCompareRows(result.rows, { onlyDifferent: false, hideInherited: true, expandParts: true });
  assert.ok(onlyYazilan.every((r) => r.aTouched || r.bTouched));
  assert.ok(!onlyYazilan.some((r) => r.id === "faction"), "both inherited hidden");

  // Draft side carries the Taslak badge.
  const draft = buildCompareSide(sideInput(bRec, false, true));
  assert.equal(compareRecords(a, draft).rows.find((r) => r.id === "name")?.bBadge, "Taslak");

  // Apply plan A->B: differing rows become target draft changes.
  const planAB = planCompareApply(result.rows, { a, b }, "a-to-b");
  assert.equal(planAB.targetEntryKey, b.entryKey);
  assert.equal(planAB.blockedReason, null);
  const planMap = new Map(planAB.changes.map((c) => [c.draftKey, c]));
  assert.equal(planMap.get("name")?.after, "Swadian Knight");
  assert.equal(planMap.get("attributes.level")?.after, "26");
  assert.equal(planMap.get("attributes.level")?.field, "attributes");
  assert.equal(planMap.get("attributes.level")?.part, "level");
  assert.equal(planMap.get("skills.trade")?.after, "4");
  assert.equal(planMap.get("inventory")?.after, "[itm_sword, itm_shield, itm_boots]");
  assert.equal(planMap.has("faction"), false, "equal fields are not planned");
  // Single-row apply only touches that row.
  const oneRow = result.rows.find((r) => r.id === "skills.trade")!;
  const planOne = planCompareApply([oneRow], { a, b }, "b-to-a");
  assert.equal(planOne.changes.length, 1);
  assert.equal(planOne.changes[0]!.entryKey, a.entryKey);
  assert.equal(planOne.changes[0]!.after, "5");
  // Native target is read-only.
  const nativeSide = buildCompareSide(sideInput(bRec, true, false));
  const nativePlan = planCompareApply(result.rows, { a, b: nativeSide }, "a-to-b");
  assert.equal(nativePlan.targetReadOnly, true);
  assert.match(nativePlan.blockedReason ?? "", /Native/);

  // Order shift detection + LCS diff lines.
  const shift = diffSequences(["a", "b", "c"], ["b", "c", "a"]);
  assert.ok(shift.some((l) => l.op === "remove"));
  assert.ok(shift.some((l) => l.op === "add"));
  assert.equal(diffSequences(["x", "y"], ["z", "y"])[0]?.op, "change");

  // Raw field line diff via a tiny schema/table.
  const rawSchema: WorkshopSchema = {
    table: "quests",
    kind: "quest",
    idPrefix: "qst_",
    list: false,
    fields: [field("id", "raw"), field("description", "raw", { optional: true }), field("quest_name", "text")],
  };
  const rawRec = (id: string, text: string): TableRecord => ({
    kind: "quest",
    id,
    mode: "new",
    like: "qst_x",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [tf("id", "raw", id, id), tf("description", "raw", text, text), tf("quest_name", "text", id, `"${id}"`)],
  });
  const qA = rawRec("qst_a", "satir 1\nsatir 2\nsatir 3");
  const qB = rawRec("qst_b", "satir 1\nsatir X\nsatir 3\nsatir 4");
  const qMeta = getTableMeta("quests");
  const qSide = (rec: TableRecord): CompareSideInput => ({
    entryKey: recordKey(rec),
    table: "quests",
    schema: rawSchema,
    meta: qMeta,
    record: rec,
    isNative: false,
    isDraft: false,
    display: (sf, part) => initialDisplay(rec.fields.find((f) => f.name === sf.name), sf, part),
  });
  const qCompare = compareRecords(buildCompareSide(qSide(qA)), buildCompareSide(qSide(qB)));
  const rawRow = qCompare.rows.find((r) => r.field === "description")!;
  assert.equal(rawRow.kind, "raw");
  assert.ok(rawRow.lines?.some((l) => l.op === "change" && l.a === "satir 2" && l.b === "satir X"));
  assert.ok(rawRow.lines?.some((l) => l.op === "add" && l.b === "satir 4"));

  // Cross-table: only common name + type fields; explicit note when none.
  const otherSchema: WorkshopSchema = {
    table: "skills",
    kind: "skill",
    idPrefix: "skl_",
    list: false,
    fields: [field("id", "raw"), field("name", "text"), field("description", "text"), field("extra", "number_raw")],
  };
  const otherRec: TableRecord = {
    kind: "skill",
    id: "skl_x",
    mode: "new",
    like: "skl_x",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [
      tf("id", "raw", "skl_x", "skl_x"),
      tf("name", "text", "Swadian Knight", '"Swadian Knight"'),
      tf("description", "text", "desc", '"desc"'),
      tf("extra", "number_raw", 5, "5"),
    ],
  };
  const otherSide = buildCompareSide({
    entryKey: recordKey(otherRec),
    table: "skills",
    schema: otherSchema,
    meta: getTableMeta("skills"),
    record: otherRec,
    isNative: false,
    isDraft: false,
    display: (sf, part) => initialDisplay(otherRec.fields.find((f) => f.name === sf.name), sf, part),
  });
  const cross = compareRecords(a, otherSide);
  assert.equal(cross.sameTable, false);
  assert.equal(cross.comparedFieldCount, 1, "only common name:text");
  assert.deepEqual(cross.rows.map((r) => r.field), ["name"]);
  assert.match(cross.note, /Farklı tablolar/);
  assert.equal(cross.rows[0]!.equal, true);
  const noneSchema: WorkshopSchema = {
    table: "strings",
    kind: "string",
    idPrefix: "",
    list: false,
    fields: [field("id", "raw"), field("field_1", "text")],
  };
  const noneRec: TableRecord = {
    kind: "string",
    id: "str_x",
    mode: "new",
    like: "s0",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [tf("id", "raw", "str_x", "str_x"), tf("field_1", "text", "x", '"x"')],
  };
  const noneSide = buildCompareSide({
    entryKey: recordKey(noneRec),
    table: "strings",
    schema: noneSchema,
    meta: getTableMeta("strings"),
    record: noneRec,
    isNative: false,
    isDraft: false,
    display: (sf, part) => initialDisplay(noneRec.fields.find((f) => f.name === sf.name), sf, part),
  });
  const noCommon = compareRecords(a, noneSide);
  assert.equal(noCommon.rows.length, 0);
  assert.match(noCommon.note, /ortak ad \+ tür taşıyan alan yok/);

  // valuesEqual helpers.
  assert.equal(valuesEqual(field("x", "number_milli"), "0.50", "0.5"), true);
  assert.equal(valuesEqual(field("x", "list:ref:items"), "[a, b]", "[a, b]"), true);
  assert.equal(valuesEqual(field("x", "list:ref:items"), "[a, b]", "[b, a]"), false);
  assert.equal(valuesEqual(field("x", "flags:tf_"), "[tf_hero, tf_male]", "[tf_male, tf_hero]"), true);
  // Long values are preserved whole by the diff model (UI handles overflow).
  const longText = "x".repeat(4000);
  const longEqual = valuesEqual(field("d", "text"), longText, longText);
  assert.equal(longEqual, true);
  // list:tuple diff tokens
  const tupleSchema: WorkshopSchema = {
    table: "mission_templates",
    kind: "mission_template",
    idPrefix: "mst_",
    list: false,
    fields: [
      field("id", "raw"),
      field("spawn_records", "list:tuple:ref:troops,number_raw", { optional: true }),
      field("name", "text"),
    ],
  };
  const tupleRec = (id: string, text: string): TableRecord => ({
    kind: "mission_template",
    id,
    mode: "new",
    like: "mst_x",
    file: "features/demo.uw",
    line: 1,
    error: null,
    fields: [
      tf("id", "raw", id, id),
      tf("spawn_records", "list:tuple:ref:troops,number_raw", [], text),
      tf("name", "text", id, `"${id}"`),
    ],
  });
  const tm = tupleRec("mst_a", "[(trp_a, 1), (trp_b, 2)]");
  const tn = tupleRec("mst_b", "[(trp_a, 1), (trp_c, 3)]");
  const tSide = (rec: TableRecord): CompareSideInput => ({
    entryKey: recordKey(rec),
    table: "mission_templates",
    schema: tupleSchema,
    meta: getTableMeta("mission_templates"),
    record: rec,
    isNative: false,
    isDraft: false,
    display: (sf, part) => initialDisplay(rec.fields.find((f) => f.name === sf.name), sf, part),
  });
  const tCompare = compareRecords(buildCompareSide(tSide(tm)), buildCompareSide(tSide(tn)));
  const spawnRow = tCompare.rows.find((r) => r.field === "spawn_records")!;
  assert.equal(spawnRow.equal, false);
  assert.ok(spawnRow.lines?.some((l) => l.op === "change"));
});

// --- lifecycle: delete new / revert override --------------------------------

test("S09 lifecycle eligibility, ops and confirmation texts", () => {
  const ctx = { coreProject: true, atlasFound: true };
  const newRec = makeTroop("trp_new", {}, "new");
  const overRec = makeTroop("swadian_knight", {}, "override");
  const entry = (record: TableRecord, extra: Partial<LifecycleEntry> = {}): LifecycleEntry => ({
    key: recordKey(record),
    record,
    isNative: false,
    draft: null,
    ...extra,
  });
  assert.equal(canDeleteNewRecord(entry(newRec), ctx).ok, true);
  assert.match(canDeleteNewRecord(entry(overRec), ctx).reason, /silinmez/);
  assert.match(canDeleteNewRecord(entry(overRec), ctx).reason, /geri alınabilir/);
  const nativeOver = entry(overRec, { isNative: true });
  assert.equal(canDeleteNewRecord(nativeOver, ctx).ok, false);
  assert.match(canDeleteNewRecord(nativeOver, ctx).reason, /Native kayıt silinmez/);
  assert.equal(canDeleteNewRecord(entry(newRec, { draft: { key: "d" } }), ctx).ok, false);
  const decompile = makeTroop("trp_d", {}, "new");
  decompile.mode = "decompile" as unknown as TableRecord["mode"];
  assert.equal(canDeleteNewRecord(entry(decompile), ctx).ok, false);
  assert.equal(canDeleteNewRecord(entry(newRec), { coreProject: false, atlasFound: true }).ok, false);
  assert.match(canDeleteNewRecord(entry(newRec), { coreProject: true, atlasFound: false }).reason, /Atlas yok/);
  assert.equal(canDeleteNewRecord(null, ctx).ok, false);

  assert.equal(canRevertOverride(entry(overRec), ctx).ok, true);
  assert.equal(canRevertOverride(entry(newRec), ctx).ok, false);
  assert.match(canRevertOverride(entry(overRec, { isNative: true }), ctx).reason, /Native/);
  assert.equal(canRevertOverride(entry(overRec, { draft: {} }), ctx).ok, false);
  assert.equal(canRevertOverride(entry(overRec), { coreProject: true, atlasFound: false }).ok, false);

  const delOp = buildDeleteNewOp(newRec, "hash0");
  assert.deepEqual(delOp, {
    op: "delete",
    file: "features/demo.uw",
    expectedHash: "hash0",
    mode: "new",
    kind: "troop",
    id: "trp_new",
  });
  const revOp = buildRevertOverrideOp(overRec, "hash0");
  assert.deepEqual(revOp, {
    op: "revert_override",
    file: "features/demo.uw",
    expectedHash: "hash0",
    mode: "override",
    kind: "troop",
    id: "swadian_knight",
  });
  assert.match(deleteConfirmMessage(newRec), /Ctrl\+Z/);
  assert.match(deleteConfirmMessage(newRec), /yedek/i);
  assert.match(deleteConfirmMessage(newRec), /features\/demo\.uw/);
  assert.match(revertConfirmMessage(overRec), /Native/);
  assert.match(revertConfirmMessage(overRec), /Ctrl\+Z/);
});

// --- save/undo/redo command with delete + revert ops ------------------------

test("S09 SaveRecordsWorkshopCommand: delete/revert do, undo restores, redo re-applies, warnings and errors", async () => {
  const calls: Array<{ root: string; ops: WorkshopChange[]; reason: string }> = [];
  let afterCount = 0;
  const warnings: string[] = [];
  const apply: WorkshopApplyFn = async (root, ops, reason) => {
    calls.push({ root, ops, reason });
    return {
      files: [
        {
          file: "features/demo.uw",
          changed: true,
          afterHash: `hash${calls.length}`,
          beforeExists: true,
          beforeContent: "onceki icerik",
          backup: `.uw-studio/backups/kayit/b${calls.length}.bak`,
        },
      ],
      warnings: calls.length === 1 ? ["deneme uyarisi"] : [],
    };
  };
  const deleteOp = buildDeleteNewOp(makeTroop("trp_new"), "hash0");
  const cmd = new SaveRecordsWorkshopCommand({
    label: "Kaydı sil: troop.trp_new",
    root: "/proje",
    ops: [deleteOp],
    reason: "Kaydı sil",
    apply,
    onAfter: () => {
      afterCount += 1;
    },
    onWarnings: (w) => warnings.push(...w),
  });
  assert.equal(cmd.workshop, "kayit");
  assert.equal(cmd.persists, true);
  await cmd.do();
  assert.equal(calls.length, 1);
  assert.equal(calls[0]!.ops[0]!.op, "delete");
  assert.equal(calls[0]!.ops[0]!.mode, "new");
  assert.equal(calls[0]!.reason, "Kaydı sil");
  assert.equal(afterCount, 1);
  assert.deepEqual(warnings, ["deneme uyarisi"]);
  assert.equal(cmd.getLastResult()?.files[0]!.afterHash, "hash1");

  await cmd.undo();
  assert.equal(calls.length, 2);
  assert.equal(calls[1]!.reason, "Kaydı geri al");
  assert.deepEqual(calls[1]!.ops, [
    { op: "restore", file: "features/demo.uw", expectedHash: "hash1", content: "onceki icerik" },
  ]);
  assert.equal(afterCount, 2);

  // Redo calls do() again with the original delete op.
  await cmd.do();
  assert.equal(calls.length, 3);
  assert.equal(calls[2]!.ops[0]!.op, "delete");
  assert.equal(calls[2]!.ops[0]!.expectedHash, "hash0");
  assert.equal(afterCount, 3);

  // Override revert travels the same path.
  const revertCalls: WorkshopChange[][] = [];
  const revCmd = new SaveRecordsWorkshopCommand({
    label: "Override'ı geri al: troop.swadian_knight",
    root: "/proje",
    ops: [buildRevertOverrideOp(makeTroop("swadian_knight", {}, "override"), "h9")],
    reason: "Override'ı geri al",
    apply: async (_root, ops) => {
      revertCalls.push(ops);
      return {
        files: [{ file: "features/demo.uw", changed: true, afterHash: "h10", beforeExists: true, beforeContent: "c0", backup: "b.bak" }],
        warnings: [],
      };
    },
    onAfter: () => {},
  });
  await revCmd.do();
  await revCmd.undo();
  assert.equal(revertCalls[0]![0]!.op, "revert_override");
  assert.equal(revertCalls[0]![0]!.mode, "override");
  assert.equal(revertCalls[1]![0]!.op, "restore");
  assert.equal(revertCalls[1]![0]!.expectedHash, "h10");

  // Backend refusal propagates and leaves the undo plan empty (no restore on undo).
  let failCalls = 0;
  const failing = new SaveRecordsWorkshopCommand({
    label: "Kaydı sil",
    root: "/proje",
    ops: [deleteOp],
    reason: "Kaydı sil",
    apply: async () => {
      failCalls += 1;
      throw new Error("TOCTOU: dosya değişti");
    },
    onAfter: () => {},
  });
  await assert.rejects(() => failing.do(), /TOCTOU/);
  assert.equal(failing.getLastResult(), null);
  await failing.undo();
  assert.equal(failCalls, 1, "failed do never schedules a restore");
  // No-op save undo: empty plan calls onAfter without applying.
  let noopAfter = 0;
  const noopApply: WorkshopApplyFn = async (_root, ops) => {
    void ops;
    return { files: [{ file: "f.uw", changed: false, afterHash: null, beforeExists: true, beforeContent: null, backup: null }], warnings: [] };
  };
  const noop = new SaveRecordsWorkshopCommand({
    label: "Kaydet",
    root: "/proje",
    ops: [{ op: "edit", file: "f.uw", mode: "new", kind: "troop", id: "x", fields: [{ name: "name", text: '"X"' }] }],
    reason: "Kaydet",
    apply: noopApply,
    onAfter: () => {
      noopAfter += 1;
    },
  });
  await noop.do();
  await noop.undo();
  assert.equal(noopAfter, 2);
});

// Type-only guard that BulkChange export stays structurally compatible.
const _sampleChange: BulkChange = {
  entryKey: "k",
  recordId: "id",
  field: "f",
  draftKey: "f",
  packField: "f",
  before: "1",
  after: "2",
  label: "F",
  status: "ok",
};
void _sampleChange;
