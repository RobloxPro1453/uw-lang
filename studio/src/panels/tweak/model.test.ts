// Targeted pure-model tests for the Oyun Ayarları panel (S29b).
// Run with esbuild bundle + `node --test` (no Tauri, no DOM).

import test from "node:test";
import assert from "node:assert/strict";
import catalogJson from "../../../../tweak-catalog/ayarlar-1171.json";
import {
  backupChangeSummary,
  buildListItems,
  buildProfile,
  categoryCounts,
  CATEGORIES,
  changedCount,
  changedOnly,
  defaultValues,
  describeError,
  diffLines,
  diffStats,
  filterSettings,
  formatKitSite,
  highlightSegments,
  honestCountsText,
  isDraftDirty,
  isEditable,
  isWritableNow,
  matchesQuery,
  parseInput,
  parseProfile,
  resetCategory,
  resetSetting,
  sampleCalculation,
  SECTION_LABELS,
  templateBlocker,
  uwFormLabel,
  validateValue,
  valuesFromDisk,
  type Catalog,
  type Setting,
  type TemplateMeta,
  type TweakCounts,
} from "./model";

const catalog = catalogJson as unknown as Catalog;

function setting(id: string): Setting {
  const found = catalog.settings.find((s) => s.id === id);
  assert.ok(found, `catalog must contain ${id}`);
  return found;
}

function templateMap(): TemplateMeta[] {
  return ["game_get_troop_wage", "game_get_party_companion_limit", "party_get_ideal_size"].map((name) => ({
    name,
    file: `${name}.uw`,
    uwForm: name === "party_get_ideal_size" ? "p1_script_body" : "p1_hook_body",
    status: name === "party_get_ideal_size" ? "disabled_pending_e6" : "enabled",
    disabledReason:
      name === "party_get_ideal_size"
        ? "P1 plain-script reg0 pattern is disabled before E6"
        : null,
    kitTarget: `script.${name}`,
    kitSpan: "module_scripts.py:1-2",
    placeholders: [],
    nativeLock: { table: "scripts", id: name, fingerprint: "0".repeat(40) },
    kitStaleReasons: [],
    lockStaleReasons: [],
    body: "",
  }));
}

test("embedded catalog has 491 records with honest counts and unique ids", () => {
  assert.equal(catalog.schema, 1);
  assert.equal(catalog.settings.length, 491);
  const ids = new Set(catalog.settings.map((s) => s.id));
  assert.equal(ids.size, 491);
  const bySafety = { G: 0, R: 0, D: 0 };
  for (const s of catalog.settings) {
    bySafety[s.safety as keyof typeof bySafety]++;
  }
  assert.deepEqual(bySafety, { G: 152, R: 224, D: 115 });
  assert.equal(catalog.settings.filter((s) => s.verified !== "unverified").length, 152);
  assert.equal(catalog.settings.filter((s) => s.verified === "unverified").length, 339);
  assert.equal(catalog.settings.filter((s) => s.verified === "catalog_mismatch").length, 6);
  for (const s of catalog.settings) {
    assert.ok(CATEGORIES.some((c) => c.id === s.category), `known category: ${s.category}`);
    assert.ok(SECTION_LABELS[s.section], `section label exists: ${s.section}`);
  }
  // Every G record is editable and has default+range.
  for (const s of catalog.settings) {
    if (s.safety === "G") {
      assert.equal(isEditable(s), true, s.id);
      assert.ok(s.range, `G range: ${s.id}`);
      assert.equal(validateValue(s, s.default as number), null, s.id);
    } else {
      assert.equal(isEditable(s), false, `${s.safety} must be read-only: ${s.id}`);
    }
  }
});

test("category tree covers 10 panes and sums to the catalog", () => {
  const values = defaultValues(catalog);
  const counts = categoryCounts(catalog, values);
  assert.equal(counts.length, 10);
  assert.equal(counts.reduce((n, c) => n + c.count, 0), 491);
  const economy = counts.find((c) => c.id === "economy");
  assert.equal(economy?.count, 74);
  assert.equal(economy?.label, "Ekonomi");
  const changed = categoryCounts(catalog, { ...values, PartySize_BaseSize: 40 });
  assert.equal(changed.find((c) => c.id === "parties_morale")?.changed, 1);
});

test("parseInput validates strictly without clamping", () => {
  const base = setting("PartySize_BaseSize");
  assert.deepEqual(parseInput(base, "40"), { ok: true, value: 40 });
  assert.deepEqual(parseInput(base, " 0 "), { ok: true, value: 0 });
  assert.equal(parseInput(base, "500").ok, true);
  for (const bad of ["", "  ", "abc", "3.5", "1e2", "501", "-1", "+ 4"]) {
    const res = parseInput(base, bad);
    assert.equal(res.ok, false, `expected invalid: ${JSON.stringify(bad)}`);
    if (!res.ok) assert.ok(res.error.length > 0);
  }
  const r = setting("Arena_Round1RewardDisplayIntro");
  assert.equal(parseInput(r, "1").ok, false);
});

test("range step validation respects min offset", () => {
  const synthetic: Setting = {
    ...setting("PartySize_BaseSize"),
    range: { min: 3, max: 11, step: 4 },
  };
  assert.equal(validateValue(synthetic, 3), null);
  assert.equal(validateValue(synthetic, 7), null);
  assert.equal(validateValue(synthetic, 11), null);
  assert.match(validateValue(synthetic, 5) ?? "", /4 adımlı/);
  assert.match(validateValue(synthetic, 2) ?? "", /Aralık dışı/);
  assert.match(validateValue(synthetic, 7.5) ?? "", /Tam sayı/);
});

test("writable-now and template blockers are honest", () => {
  const templates = templateMap();
  const load = { nativeLock: { state: "ok" }, kitStatus: "ok" };
  assert.equal(isWritableNow(setting("PartySize_BaseSize"), templates), true);
  assert.equal(isWritableNow(setting("TroopWages_BaseWageDivider"), templates), true);
  // Tone: AIPartySize is registered in a disabled_pending_e6 template.
  assert.equal(setting("AIPartySize_BasePartySize").uw_template, "party_get_ideal_size");
  assert.equal(isWritableNow(setting("AIPartySize_BasePartySize"), templates), false);
  assert.match(
    templateBlocker(setting("AIPartySize_BasePartySize"), templates, load) ?? "",
    /E6 oyun deneyi/,
  );
  // A G setting without a template is editable in draft but not writable now.
  assert.equal(isEditable(setting("Arena_Round1Reward")), true);
  assert.equal(isWritableNow(setting("Arena_Round1Reward"), templates), false);
  assert.match(
    templateBlocker(setting("Arena_Round1Reward"), templates, load) ?? "",
    /UW şablonu henüz yok/,
  );
  const stale = templates.map((t) =>
    t.name === "game_get_troop_wage" ? { ...t, lockStaleReasons: ["fingerprint changed"] } : t,
  );
  assert.match(
    templateBlocker(setting("TroopWages_BaseWageDivider"), stale, load) ?? "",
    /native\.lock izi/,
  );
  const invalidLock = { nativeLock: { state: "invalid" }, kitStatus: "ok" };
  assert.match(
    templateBlocker(setting("TroopWages_BaseWageDivider"), templates, invalidLock) ?? "",
    /native\.lock okunamadı/,
  );
  // Count writable settings with only enabled templates.
  const writable = catalog.settings.filter((s) => isWritableNow(s, templates)).map((s) => s.id);
  assert.equal(writable.length, 10);
  assert.ok(writable.includes("PartySize_BaseSize"));
  assert.ok(writable.includes("TroopWages_BaseWageDivider"));
});

test("grid values, changedOnly, dirty check and resets", () => {
  const defaults = defaultValues(catalog);
  assert.equal(Object.keys(defaults).length, 152);
  assert.equal(defaults.PartySize_BaseSize, 30);
  assert.equal(changedCount(catalog, defaults), 0);

  const disk = valuesFromDisk(catalog, { PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 });
  assert.equal(disk.PartySize_BaseSize, 40);
  assert.equal(disk.TroopWages_BaseWageDivider, 20);
  assert.deepEqual(Object.keys(changedOnly(catalog, disk)), [
    "PartySize_BaseSize",
    "TroopWages_BaseWageDivider",
  ]);
  assert.equal(changedCount(catalog, disk), 2);
  assert.equal(isDraftDirty(catalog, disk, { PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 }), false);

  const edited = { ...disk, PartySize_BaseSize: 45 };
  assert.equal(isDraftDirty(catalog, edited, { PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 }), true);
  // Read-only values are ignored even if someone injects them.
  assert.equal(changedCount(catalog, { ...defaults, Arena_Round1RewardDisplayIntro: 9 }), 0);

  const oneReset = resetSetting(catalog, edited, "PartySize_BaseSize");
  assert.equal(oneReset.PartySize_BaseSize, 30);
  assert.equal(oneReset.TroopWages_BaseWageDivider, 20);
  // Resetting a read-only setting is a no-op (same object).
  assert.equal(resetSetting(catalog, edited, "Arena_Round1RewardDisplayIntro"), edited);

  const catReset = resetCategory(catalog, { ...disk, PartySize_BaseSize: 40, PartySize_LeadershipBonus: 9 }, "parties_morale");
  assert.equal(catReset.PartySize_BaseSize, 30);
  assert.equal(catReset.PartySize_LeadershipBonus, 5);
  assert.equal(catReset.TroopWages_BaseWageDivider, 20);
  // No change in category returns the same object.
  assert.equal(resetCategory(catalog, defaults, "battle"), defaults);
});

test("profiles export changed values only and import fail-closed", () => {
  const values = { ...defaultValues(catalog), PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 };
  const text = buildProfile(catalog, values, "2026-12-19T00:00:00.000Z");
  const parsedJson = JSON.parse(text);
  assert.equal(parsedJson.format, "uw-tweak-profile/1");
  assert.equal(parsedJson.catalogSchema, 1);
  assert.deepEqual(parsedJson.values, {
    PartySize_BaseSize: 40,
    TroopWages_BaseWageDivider: 20,
  });
  const parsed = parseProfile(text, catalog);
  assert.equal(parsed.ok, true);
  if (parsed.ok) {
    assert.equal(parsed.changed, 2);
    assert.equal(parsed.skippedDefaults, 0);
    assert.deepEqual(parsed.values, parsedJson.values);
  }
  // Default value in a hand-written profile is accepted but skipped (no override emitted).
  const withDefault = JSON.stringify({
    format: "uw-tweak-profile/1",
    catalogSchema: 1,
    values: { PartySize_BaseSize: 30 },
  });
  const parsedDefault = parseProfile(withDefault, catalog);
  assert.equal(parsedDefault.ok, true);
  if (parsedDefault.ok) {
    assert.equal(parsedDefault.changed, 0);
    assert.equal(parsedDefault.skippedDefaults, 1);
  }
  // Errors are explicit and partial application never happens.
  assert.equal(parseProfile("{not json", catalog).ok, false);
  assert.equal(parseProfile(JSON.stringify({ format: "other/1", values: {} }), catalog).ok, false);
  assert.equal(parseProfile(JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 9, values: {} }), catalog).ok, false);
  assert.equal(parseProfile(JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 1 }), catalog).ok, false);
  const unknown = parseProfile(
    JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 1, values: { Nope: 1 } }),
    catalog,
  );
  assert.equal(unknown.ok, false);
  const readonly = parseProfile(
    JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 1, values: { Arena_Round1RewardDisplayIntro: 1 } }),
    catalog,
  );
  assert.equal(readonly.ok, false);
  const range = parseProfile(
    JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 1, values: { PartySize_BaseSize: 9999 } }),
    catalog,
  );
  assert.equal(range.ok, false);
  const fraction = parseProfile(
    JSON.stringify({ format: "uw-tweak-profile/1", catalogSchema: 1, values: { PartySize_BaseSize: 40.5 } }),
    catalog,
  );
  assert.equal(fraction.ok, false);
});

test("search is Turkish-aware with id: and dosya: prefixes and filters combine", () => {
  const values = defaultValues(catalog);
  assert.ok(matchesQuery(setting("TroopWages_BaseWageDivider"), "ÜCRET", values));
  assert.ok(matchesQuery(setting("TroopWages_BaseWageDivider"), "taban böleni", values));
  assert.ok(matchesQuery(setting("TroopWages_BaseWageDivider"), "id:TroopWages_Base", values));
  assert.ok(matchesQuery(setting("TroopWages_BaseWageDivider"), "dosya:module_scripts.py", values));
  assert.ok(!matchesQuery(setting("PartySize_BaseSize"), "id:TroopWages", values));
  assert.equal(matchesQuery(setting("PartySize_BaseSize"), "", values), true);
  const segs = highlightSegments("Asker ücreti — taban böleni", "ücret");
  assert.ok(segs.some((s) => s.match && s.text === "ücret"));
  const joined = segs.map((s) => s.text).join("");
  assert.equal(joined, "Asker ücreti — taban böleni");

  const all = { query: "", category: null, chip: "all" as const };
  assert.equal(filterSettings(catalog, all, values).length, 491);
  assert.equal(filterSettings(catalog, { ...all, chip: "G" }, values).length, 152);
  assert.equal(filterSettings(catalog, { ...all, chip: "R" }, values).length, 224);
  assert.equal(filterSettings(catalog, { ...all, chip: "D" }, values).length, 115);
  assert.equal(filterSettings(catalog, { ...all, chip: "mismatch" }, values).length, 6);
  assert.equal(filterSettings(catalog, { ...all, chip: "unverified" }, values).length, 339);
  assert.equal(filterSettings(catalog, { ...all, category: "economy" }, values).length, 74);
  const changedValues = { ...values, PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 };
  assert.equal(filterSettings(catalog, { ...all, chip: "changed" }, changedValues).length, 2);
  assert.equal(
    filterSettings(catalog, { query: "ücret", category: "economy", chip: "G" }, values).length > 0,
    true,
  );
  // Filters AND together: changed in battle is empty for these edits.
  assert.equal(filterSettings(catalog, { ...all, category: "battle", chip: "changed" }, changedValues).length, 0);
});

test("buildListItems emits section headers and stable row keys", () => {
  const values = defaultValues(catalog);
  const all = filterSettings(catalog, { query: "", category: null, chip: "all" }, values);
  const itemsAll = buildListItems(catalog, all, true, values);
  const headers = itemsAll.filter((i) => i.kind === "header");
  const rows = itemsAll.filter((i) => i.kind === "row");
  assert.equal(rows.length, 491);
  assert.ok(headers.length > 40);
  assert.equal(new Set(headers.map((h) => h.key)).size, headers.length);
  assert.equal(new Set(rows.map((r) => r.key)).size, 491);
  assert.equal(headers.reduce((n, h) => n + (h.kind === "header" ? h.count : 0), 0), 491);
  // First category is Savaş (battle) and labels carry the pane name.
  assert.ok(headers[0]?.key.includes("battle"));
  assert.match(headers[0]?.label ?? "", /^Savaş › /);

  const economy = filterSettings(catalog, { query: "", category: "economy", chip: "all" }, values);
  const itemsEconomy = buildListItems(catalog, economy, false, values);
  assert.equal(itemsEconomy.filter((i) => i.kind === "row").length, 74);
  assert.ok(itemsEconomy.some((i) => i.kind === "header" && i.label === "Asker ücretleri"));
  // Header changed counter reflects draft changes.
  const changed = buildListItems(
    catalog,
    filterSettings(catalog, { query: "", category: "parties_morale", chip: "all" }, { ...values, PartySize_BaseSize: 40 }),
    false,
    { ...values, PartySize_BaseSize: 40 },
  );
  const partyHeader = changed.find((i) => i.kind === "header" && i.section === "ucPartySize");
  assert.equal(partyHeader?.kind === "header" ? partyHeader.changed : -1, 1);
});

test("diffLines reports added, removed and unchanged lines", () => {
  const oldText = "line a\nline b\nline c\n";
  const newText = "line a\nline B\nline c\nline d\n";
  const diff = diffLines(oldText, newText);
  assert.deepEqual(diff, [
    { type: "same", text: "line a" },
    { type: "del", text: "line b" },
    { type: "add", text: "line B" },
    { type: "same", text: "line c" },
    { type: "add", text: "line d" },
  ]);
  assert.deepEqual(diffStats(diff), { added: 2, removed: 1 });
  assert.deepEqual(diffLines("", "x\n"), [{ type: "add", text: "x" }]);
  assert.deepEqual(diffLines("x\n", ""), [{ type: "del", text: "x" }]);
  assert.deepEqual(diffLines("same\n", "same\n"), [{ type: "same", text: "same" }]);
  assert.deepEqual(diffLines("", ""), []);
});

test("status and error copy stay honest and Turkish", () => {
  const counts: TweakCounts = {
    g: 152,
    r: 224,
    d: 115,
    unverified: 339,
    kitLine: 146,
    catalogMismatch: 6,
    verified: 152,
    total: 491,
    enabledTemplates: 2,
    writableNow: 10,
  };
  const text = honestCountsText(counts);
  assert.match(text, /^152 doğrulanmış \(10 şimdi yazılabilir\)/);
  assert.match(text, /224 riskli/);
  assert.match(text, /115 değiştirilemez/);
  assert.match(text, /339 doğrulanmamış/);
  assert.match(describeError({ kind: "missing_template", message: "x" }), /UW şablonu yok/);
  assert.match(
    describeError({ kind: "template_disabled", message: "x", template: "party_get_ideal_size", reason: "pending E6" }),
    /E6/,
  );
  assert.match(
    describeError({ kind: "external_override", message: "x", file: "a.uw", line: 3, target: "script.x" }),
    /a\.uw:3/,
  );
  assert.match(describeError({ kind: "concurrent_modification", message: "x" }), /değişti/);
  assert.match(describeError({ kind: "out_of_range", message: "x", min: 1, max: 5, step: 1 }), /1…5/);
  assert.match(describeError({ kind: "native_lock_invalid", message: "x" }), /native\.lock/);
  assert.deepEqual(formatKitSite("module_scripts.py:4079"), { file: "module_scripts.py", line: 4079 });
  assert.equal(formatKitSite("nope"), null);
  assert.match(uwFormLabel("p1_hook_body"), /P1a/);
  assert.equal(uwFormLabel("none"), "— (kitte karşılığı yok)");
  assert.match(sampleCalculation(setting("TroopWages_ReductionPerLeadership"), 5), /5% → oran 5\/100/);
  assert.match(sampleCalculation(setting("TroopWages_BaseWageDivider"), 25), /1000 ÷ 25 ≈ 40\.00/);
  assert.match(sampleCalculation(setting("TroopWages_MountedMuliplier"), 5), /100 × 5 = 500/);
  assert.match(sampleCalculation(setting("Resting_StandardCampAttackable"), 1), /1 = açık/);
  assert.match(sampleCalculation(setting("Arena_Round1RewardDisplayIntro"), null), /Varsayılan değer yok/);
});

test("backup summary counts stored settings and differences from disk", () => {
  const same = backupChangeSummary(
    {
      file: "denge_1.uw",
      original: "ayarlar/denge.uw",
      created_at: "2026-12-19T00:00:00Z",
      bytes: 10,
      sha256: "a".repeat(64),
      settingCount: 2,
      assignments: { PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 },
    },
    { PartySize_BaseSize: 40, TroopWages_BaseWageDivider: 20 },
  );
  assert.deepEqual(same, { stored: 2, diff: 0 });
  const different = backupChangeSummary(
    {
      file: "denge_1.uw",
      original: "ayarlar/denge.uw",
      created_at: "2026-12-19T00:00:00Z",
      bytes: 10,
      sha256: "a".repeat(64),
      settingCount: 1,
      assignments: { PartySize_BaseSize: 40 },
    },
    { TroopWages_BaseWageDivider: 20 },
  );
  assert.deepEqual(different, { stored: 1, diff: 2 });
  // main.uw and unreadable backups have no assignment summary.
  const main = backupChangeSummary(
    {
      file: "main_1.uw",
      original: "main.uw",
      created_at: "invalid",
      bytes: 3,
      sha256: "b".repeat(64),
    },
    {},
  );
  assert.deepEqual(main, { stored: null, diff: null });
  const unreadable = backupChangeSummary(
    {
      file: "denge_bad.uw",
      original: "ayarlar/denge.uw",
      created_at: "2026-12-19T00:00:00Z",
      bytes: 3,
      sha256: "c".repeat(64),
      settingCount: null,
      assignments: null,
    },
    {},
  );
  assert.deepEqual(unreadable, { stored: null, diff: null });
});
