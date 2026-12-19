// Targeted tests for Studio layout storage/migration (S02b, Dockview 8.x).
// Pure Node tests: bundle with esbuild and run with `node --test`.

import test from "node:test";
import assert from "node:assert/strict";
import {
  LAYOUT_SCHEMA_VERSION,
  LAYOUT_STORAGE_KEY,
  buildLayoutV4,
  loadLayoutFromStorage,
  normalizeLayout,
  parseLayoutV4,
  parseLegacyLayout,
  serializeLayoutV4,
  writeLayoutToStorage,
  type LayoutStorage,
  type LayoutV4WriteOptions,
} from "./layout";

class MemoryStorage implements LayoutStorage {
  data = new Map<string, string>();
  failSet = false;
  getItem(key: string): string | null {
    return this.data.has(key) ? this.data.get(key)! : null;
  }
  setItem(key: string, value: string): void {
    if (this.failSet) throw new Error("quota exceeded");
    this.data.set(key, value);
  }
}

// Layout serialized by the real dockview-core 4.13.1 (the version installed
// before the 8.x upgrade) from a 3-group / 7-panel Studio workspace.
const FIXTURE_V3 = {
  grid: {
    root: {
      type: "branch",
      data: [
        {
          type: "branch",
          data: [
            {
              type: "leaf",
              data: {
                views: ["welcome", "editor:a.uw", "editor:b.uw", "tables"],
                activeView: "tables",
                id: "1",
              },
              size: 100,
            },
            {
              type: "leaf",
              data: {
                views: ["console", "problems"],
                activeView: "problems",
                id: "3",
              },
              size: 100,
            },
          ],
          size: 100,
        },
        {
          type: "leaf",
          data: {
            views: ["assets"],
            activeView: "assets",
            id: "2",
          },
          size: 100,
        },
      ],
      size: 0,
    },
    width: 0,
    height: 0,
    orientation: "HORIZONTAL",
  },
  panels: {
    welcome: {
      id: "welcome",
      contentComponent: "welcome",
      title: "Başlangıç",
    },
    "editor:a.uw": {
      id: "editor:a.uw",
      contentComponent: "editor",
      params: { path: "C:/proj/a.uw", line: 12 },
      title: "a.uw",
    },
    "editor:b.uw": {
      id: "editor:b.uw",
      contentComponent: "editor",
      params: { path: "C:/proj/b.uw" },
      title: "b.uw",
    },
    tables: {
      id: "tables",
      contentComponent: "tables",
      params: { table: "troops" },
      title: "Tablolar",
    },
    assets: {
      id: "assets",
      contentComponent: "assets",
      title: "Varlıklar",
    },
    console: {
      id: "console",
      contentComponent: "console",
      title: "Konsol",
    },
    problems: {
      id: "problems",
      contentComponent: "problems",
      title: "Sorunlar",
    },
  },
  activeGroup: "3",
};

const ALLOWED = new Set<string>([
  "welcome",
  "editor",
  "tables",
  "assets",
  "console",
  "problems",
  "sim",
  "translate",
  "map",
  "dialog",
  "flow",
]);

const NORMALIZE_OPTIONS = { allowedComponents: ALLOWED, blockedComponents: new Set(["photo"]) };

function cloneFixture(): any {
  return JSON.parse(JSON.stringify(FIXTURE_V3));
}

function loadWith(entries: Record<string, string>, options = NORMALIZE_OPTIONS) {
  const storage = new MemoryStorage();
  for (const [key, value] of Object.entries(entries)) storage.setItem(key, value);
  return { storage, result: loadLayoutFromStorage(storage, options) };
}

test("legacy uw-dock-layout-v3 fixture migrates losslessly to v4/Dockview-8", () => {
  const { storage, result } = loadWith({
    "uw-dock-layout-v3": JSON.stringify(FIXTURE_V3),
  });
  assert.equal(result.source, "uw-dock-layout-v3");
  assert.equal(result.migrated, true);
  assert.equal(result.repaired, false);
  assert.equal(result.errors.length, 0);
  assert.deepEqual(result.layout, FIXTURE_V3);
  assert.match(result.notice ?? "", /Yerleşim yeni biçime taşındı/);

  // Field-by-field: kinds, params, tab order, group sizes and active group.
  const layout = result.layout!;
  assert.equal(layout.panels["editor:a.uw"].contentComponent, "editor");
  assert.deepEqual(layout.panels["editor:a.uw"].params, { path: "C:/proj/a.uw", line: 12 });
  assert.deepEqual(layout.panels.tables.params, { table: "troops" });
  const left = layout.grid.root.data as any[];
  assert.equal(left[0].type, "branch");
  assert.equal(left[0].data[0].size, 100);
  assert.deepEqual(left[0].data[0].data.views, ["welcome", "editor:a.uw", "editor:b.uw", "tables"]);
  assert.equal(left[0].data[0].data.activeView, "tables");
  assert.deepEqual(left[0].data[1].data.views, ["console", "problems"]);
  assert.equal(left[1].data.views[0], "assets");
  assert.equal(layout.activeGroup, "3");

  // Legacy key stays untouched as recovery copy until the first v4 save.
  assert.equal(storage.getItem("uw-dock-layout-v3"), JSON.stringify(FIXTURE_V3));

  // First v4 save wraps the same center layout without changing fields.
  const saved = writeLayoutToStorage(storage, layout, { updatedAt: "2026-12-19T12:00:00.000Z" });
  assert.equal(saved.ok, true);
  const record = JSON.parse(storage.getItem(LAYOUT_STORAGE_KEY)!);
  assert.equal(record.schemaVersion, LAYOUT_SCHEMA_VERSION);
  assert.equal(record.engine, "dockview-8");
  assert.equal(record.activeProfile, "default");
  assert.equal(record.profiles.default.updatedAt, "2026-12-19T12:00:00.000Z");
  assert.deepEqual(record.profiles.default.center, FIXTURE_V3);
  assert.equal(storage.getItem("uw-dock-layout-v3"), JSON.stringify(FIXTURE_V3));

  const reload = loadLayoutFromStorage(storage, NORMALIZE_OPTIONS);
  assert.equal(reload.source, LAYOUT_STORAGE_KEY);
  assert.equal(reload.migrated, false);
  assert.equal(reload.repaired, false);
  assert.equal(reload.notice, undefined);
  assert.deepEqual(reload.layout, FIXTURE_V3);
});

test("v4 center with old Dockview 4.x layout normalizes to the new schema", () => {
  const v4 = serializeLayoutV4(FIXTURE_V3, { updatedAt: "2026-12-19T12:00:00.000Z" });
  const parsed = parseLayoutV4(v4, NORMALIZE_OPTIONS);
  assert.equal(parsed.ok, true);
  if (!parsed.ok) return;
  assert.equal(parsed.repaired, false);
  assert.deepEqual(parsed.layout, FIXTURE_V3);
  const layout = parsed.layout!;
  assert.equal(layout.grid.orientation, "HORIZONTAL");
  assert.deepEqual(Object.keys(layout.panels), [
    "welcome",
    "editor:a.uw",
    "editor:b.uw",
    "tables",
    "assets",
    "console",
    "problems",
  ]);
  assert.equal((layout.panels.welcome as any).params, undefined);
  assert.equal(layout.panels.assets.title, "Varlıklar");
});

test("normalizeLayout also accepts legacy component field and keeps it as contentComponent", () => {
  const raw = cloneFixture();
  delete raw.panels.welcome.contentComponent;
  raw.panels.welcome.component = "welcome";
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.layout!.panels.welcome.contentComponent, "welcome");
  assert.equal((result.layout!.panels.welcome as any).component, undefined);
  assert.equal(result.repaired, false);
});

test("corrupt and structurally invalid legacy JSON fail safely", () => {
  const broken = loadWith({ "uw-dock-layout-v3": "{not valid json" });
  assert.equal(broken.result.layout, null);
  assert.equal(broken.result.source, "none");
  assert.equal(broken.result.repaired, true);
  assert.equal(broken.result.errors[0].code, "invalid-json");
  assert.equal(broken.result.errors[0].source, "uw-dock-layout-v3");
  assert.match(broken.result.notice ?? "", /Yerleşim onarıldı/);

  const missingGrid = loadWith({ "uw-dock-layout-v3": JSON.stringify({ panels: {} }) });
  assert.equal(missingGrid.result.layout, null);
  assert.equal(missingGrid.result.errors[0].code, "invalid-structure");

  const leafRoot = cloneFixture();
  leafRoot.grid.root = { type: "leaf", data: { id: "1", views: ["welcome"] } };
  const badRoot = loadWith({ "uw-dock-layout-v3": JSON.stringify(leafRoot) });
  assert.equal(badRoot.result.layout, null);
  assert.equal(badRoot.result.errors[0].code, "invalid-structure");
  assert.equal(badRoot.result.errors[0].path, "grid.root");

  const arrayPanels = cloneFixture();
  arrayPanels.panels = [];
  const badPanels = loadWith({ "uw-dock-layout-v3": JSON.stringify(arrayPanels) });
  assert.equal(badPanels.result.layout, null);
  assert.equal(badPanels.result.errors[0].code, "invalid-structure");
  assert.equal(badPanels.result.errors[0].path, "panels");
});

test("v4 version and structure errors are explicit", () => {
  const cases: Array<[unknown, string]> = [
    [{ profiles: {} }, "missing-version"],
    [{ schemaVersion: 3, profiles: {} }, "unsupported-version"],
    [{ schemaVersion: 5, profiles: {} }, "unsupported-version"],
    [{ schemaVersion: 4, engine: "dockview-7", profiles: {} }, "unsupported-version"],
    [{ schemaVersion: 4, activeProfile: "default", profiles: [] }, "invalid-structure"],
    [{ schemaVersion: 4, activeProfile: "default", profiles: {} }, "invalid-structure"],
    [{ schemaVersion: 4, activeProfile: "default", profiles: { default: {} } }, "invalid-structure"],
  ];
  for (const [record, code] of cases) {
    const result = parseLayoutV4(JSON.stringify(record), NORMALIZE_OPTIONS);
    assert.equal(result.ok, false);
    if (!result.ok) assert.equal(result.error.code, code);
  }
  const invalidJson = parseLayoutV4("{", NORMALIZE_OPTIONS);
  assert.equal(invalidJson.ok, false);
  if (!invalidJson.ok) assert.equal(invalidJson.error.code, "invalid-json");

  const legacyEngine = parseLayoutV4(
    JSON.stringify({
      schemaVersion: 4,
      engine: "dockview-4",
      activeProfile: "default",
      profiles: { default: { center: FIXTURE_V3 } },
    }),
    NORMALIZE_OPTIONS,
  );
  assert.equal(legacyEngine.ok, true);
  if (legacyEngine.ok) assert.deepEqual(legacyEngine.layout, FIXTURE_V3);
});

test("invalid v4 falls back to legacy v3/v2 and reports both sources", () => {
  const v4Bad = JSON.stringify({ schemaVersion: 3, activeProfile: "default", profiles: {} });
  const fallbackV3 = loadWith({
    [LAYOUT_STORAGE_KEY]: v4Bad,
    "uw-dock-layout-v3": JSON.stringify(FIXTURE_V3),
  });
  assert.equal(fallbackV3.result.source, "uw-dock-layout-v3");
  assert.equal(fallbackV3.result.migrated, true);
  assert.equal(fallbackV3.result.repaired, true);
  assert.deepEqual(fallbackV3.result.layout, FIXTURE_V3);
  assert.equal(fallbackV3.result.errors.length, 1);
  assert.equal(fallbackV3.result.errors[0].source, LAYOUT_STORAGE_KEY);
  assert.equal(fallbackV3.result.errors[0].code, "unsupported-version");
  assert.match(fallbackV3.result.notice ?? "", /Bozuk yerleşim kaydı atlandı/);

  const fallbackV2 = loadWith({
    [LAYOUT_STORAGE_KEY]: "{corrupt",
    "uw-dock-layout-v3": "not json either",
    "uw-dock-layout-v2": JSON.stringify(FIXTURE_V3),
  });
  assert.equal(fallbackV2.result.source, "uw-dock-layout-v2");
  assert.deepEqual(fallbackV2.result.layout, FIXTURE_V3);
  assert.deepEqual(
    fallbackV2.result.errors.map((e) => [e.source, e.code]),
    [
      [LAYOUT_STORAGE_KEY, "invalid-json"],
      ["uw-dock-layout-v3", "invalid-json"],
    ],
  );

  const allBad = loadWith({ [LAYOUT_STORAGE_KEY]: "null" });
  assert.equal(allBad.result.layout, null);
  assert.equal(allBad.result.source, "none");
  assert.equal(allBad.result.repaired, true);
  assert.equal(allBad.result.errors[0].code, "invalid-structure");
  assert.match(allBad.result.notice ?? "", /varsayılan düzene dönüldü/);
});

test("unknown panel types and legacy photo dock tab are dropped without losing other panels", () => {
  const raw = cloneFixture();
  raw.grid.root.data[0].data[0].data.views = [
    "welcome",
    "editor:a.uw",
    "future",
    "editor:b.uw",
    "tables",
  ];
  raw.grid.root.data[0].data[0].data.activeView = "future";
  raw.grid.root.data[1].data.views = ["assets", "photo"];
  raw.panels.future = {
    id: "future",
    contentComponent: "future-widget",
    title: "Gelecek",
    params: { x: 1 },
  };
  raw.panels.photo = {
    id: "photo",
    contentComponent: "photo",
    title: "Fotoğraf",
  };
  const before = JSON.stringify(raw);
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(JSON.stringify(raw), before, "normalizeLayout must not mutate its input");
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.repaired, true);
  assert.deepEqual(
    result.repair.droppedPanels.map((p) => [p.id, p.component, p.reason]),
    [
      ["future", "future-widget", "unknown-component"],
      ["photo", "photo", "blocked-component"],
    ],
  );
  const layout = result.layout! as any;
  assert.deepEqual(layout.grid.root.data[0].data[0].data.views, [
    "welcome",
    "editor:a.uw",
    "editor:b.uw",
    "tables",
  ]);
  assert.equal(layout.grid.root.data[0].data[0].data.activeView, "tables");
  assert.deepEqual(layout.grid.root.data[1].data.views, ["assets"]);
  assert.equal(layout.panels.future, undefined);
  assert.equal(layout.panels.photo, undefined);
  assert.deepEqual(layout.panels.tables.params, { table: "troops" });
  assert.equal(layout.grid.root.data[1].size, 100);
  assert.equal(layout.activeGroup, "3");

  const viaStorage = loadWith({ "uw-dock-layout-v3": JSON.stringify(raw) });
  assert.equal(viaStorage.result.repaired, true);
  assert.match(viaStorage.result.notice ?? "", /2 panel kaldırıldı/);
  assert.match(viaStorage.result.notice ?? "", /future/);
});

test("missing panel state, duplicate views and empty groups are repaired", () => {
  const raw = cloneFixture();
  raw.grid.root.data[0].data[0].data.views = [
    "welcome",
    "welcome",
    "ghost",
    "editor:a.uw",
    "editor:b.uw",
    "tables",
  ];
  raw.grid.root.data[0].data[1].data.views = ["missing-only"];
  raw.grid.root.data[0].data[1].data.activeView = "missing-only";
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.repaired, true);
  assert.deepEqual(result.repair.droppedPanels, [
    { id: "ghost", component: "", reason: "missing-state" },
    { id: "missing-only", component: "", reason: "missing-state" },
  ]);
  const layout = result.layout! as any;
  assert.deepEqual(layout.grid.root.data[0].data[0].data.views, [
    "welcome",
    "editor:a.uw",
    "editor:b.uw",
    "tables",
  ]);
  const leftBranch = layout.grid.root.data[0] as any;
  assert.equal(leftBranch.data.length, 1, "bottom group with only missing panels is dropped");
  const right = layout.grid.root.data[1] as any;
  assert.equal(right.data.views[0], "assets");
  assert.equal(right.data.views.includes("missing-only"), false);
  assert.ok(layout.panels.welcome);
  assert.equal(layout.panels.ghost, undefined);
  assert.ok(result.repair.adjustments.some((a) => /duplicate view welcome/.test(a)));
  assert.ok(result.repair.adjustments.some((a) => /group 3 dropped/.test(a)));
});

test("duplicate placement across groups keeps the first group only", () => {
  const raw = cloneFixture();
  raw.grid.root.data[1].data.views = ["welcome", "assets"];
  raw.grid.root.data[1].data.activeView = "assets";
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.repaired, true);
  const migrated = result.layout! as any;
  assert.deepEqual(migrated.grid.root.data[1].data.views, ["assets"]);
  assert.deepEqual(migrated.grid.root.data[0].data[0].data.views, [
    "welcome",
    "editor:a.uw",
    "editor:b.uw",
    "tables",
  ]);
  assert.ok(result.repair.adjustments.some((a) => /duplicate placement of welcome/.test(a)));
});

test("missing optional fields are repaired instead of crashing the restore", () => {
  const raw = cloneFixture();
  delete raw.grid.width;
  delete raw.grid.height;
  delete raw.grid.orientation;
  delete raw.grid.root.data[0].data[0].size;
  delete raw.activeGroup;
  raw.panels.tables.params = "not-an-object";
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.repaired, true);
  const layout = result.layout! as any;
  assert.equal(layout.grid.width, 0);
  assert.equal(layout.grid.height, 0);
  assert.equal(layout.grid.orientation, "HORIZONTAL");
  assert.equal((layout.grid.root.data[0].data[0] as any).size, 100);
  assert.equal(layout.activeGroup, undefined);
  assert.equal(layout.panels.tables.params, undefined);
  assert.equal(layout.panels.tables.contentComponent, "tables");
  assert.equal(layout.panels.tables.title, "Tablolar");
  assert.ok(result.repair.adjustments.length >= 5);
});

test("layout with no usable panels returns null so the shell opens the default welcome", () => {
  const raw = cloneFixture();
  for (const state of Object.values(raw.panels) as any[]) {
    state.contentComponent = "unknown-widget";
  }
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.equal(result.layout, null);
  assert.equal(result.repaired, true);
  assert.equal(result.repair.droppedPanels.length, 7);
});

test("legacy floating/popout groups keep their panels and are pruned consistently", () => {
  const raw = cloneFixture();
  raw.panels.sim = { id: "sim", contentComponent: "sim", title: "Simülasyon", params: { fn: "main" } };
  raw.panels.translate = { id: "translate", contentComponent: "translate", title: "Çeviri" };
  raw.panels.ghost = { id: "ghost", contentComponent: "ghost-widget", title: "Hayalet" };
  raw.floatingGroups = [
    {
      data: { id: "float-home", views: ["sim", "ghost"], activeView: "sim" },
      position: { left: 10, top: 20, width: 320, height: 240 },
    },
  ];
  raw.popoutGroups = [
    {
      data: { id: "popout-1", views: ["translate"], activeView: "translate" },
      url: "/popout.html",
      gridReferenceGroup: "2",
      position: null,
    },
  ];
  raw.edgeGroups = { left: { views: [] } };
  const result = normalizeLayout(raw, NORMALIZE_OPTIONS);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  const layout = result.layout!;
  assert.deepEqual(layout.floatingGroups, [
    {
      data: { id: "float-home", views: ["sim"], activeView: "sim" },
      position: { left: 10, top: 20, width: 320, height: 240 },
    },
  ]);
  assert.deepEqual(layout.popoutGroups, [
    {
      data: { id: "popout-1", views: ["translate"], activeView: "translate" },
      url: "/popout.html",
      gridReferenceGroup: "2",
      position: null,
    },
  ]);
  assert.deepEqual(layout.panels.sim.params, { fn: "main" });
  assert.ok(layout.panels.translate);
  assert.equal(layout.panels["ghost"], undefined);
  assert.equal((layout as any).edgeGroups, undefined);
  assert.equal(result.repair.droppedPanels[0].id, "ghost");
  assert.ok(result.repair.adjustments.some((a) => /edgeGroups/.test(a)));
});

test("storage write failures are reported and do not corrupt existing records", () => {
  const storage = new MemoryStorage();
  const first = writeLayoutToStorage(storage, FIXTURE_V3, { updatedAt: "2026-12-19T12:00:00.000Z" });
  assert.equal(first.ok, true);
  const previous = storage.getItem(LAYOUT_STORAGE_KEY);
  storage.failSet = true;
  const failed = writeLayoutToStorage(storage, FIXTURE_V3, { updatedAt: "2026-12-19T12:01:00.000Z" });
  assert.equal(failed.ok, false);
  assert.match(failed.error ?? "", /quota exceeded/);
  assert.equal(storage.getItem(LAYOUT_STORAGE_KEY), previous);
});

test("buildLayoutV4/serializeLayoutV4 keep workspace and profile options", () => {
  const options: LayoutV4WriteOptions = {
    workspaceKey: "C:/mods/demo",
    activeProfile: "data",
    updatedAt: "2026-12-19T12:00:00.000Z",
  };
  const record = buildLayoutV4(FIXTURE_V3, options);
  assert.equal(record.workspaceKey, "C:/mods/demo");
  assert.equal(record.activeProfile, "data");
  assert.deepEqual(record.profiles.data, {
    center: FIXTURE_V3,
    updatedAt: "2026-12-19T12:00:00.000Z",
  });
  const parsed = JSON.parse(serializeLayoutV4(FIXTURE_V3, options));
  assert.deepEqual(parsed, record);
});

test("parseLegacyLayout handles invalid JSON and valid fixture", () => {
  const bad = parseLegacyLayout("[1,2,3]", NORMALIZE_OPTIONS);
  assert.equal(bad.ok, false);
  if (!bad.ok) assert.equal(bad.error.code, "invalid-structure");
  const good = parseLegacyLayout(JSON.stringify(FIXTURE_V3), NORMALIZE_OPTIONS);
  assert.equal(good.ok, true);
  if (good.ok) assert.deepEqual(good.layout, FIXTURE_V3);
});
