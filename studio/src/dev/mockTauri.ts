// Development-only stand-in for the Tauri backend, so Studio can be opened in a plain browser
// and every panel looked at (screenshots, design work). Loaded only when VITE_UW_MOCK=1
// (`npm run dev:mock`); `main.tsx` imports it behind that flag, so a normal build leaves it out.
// It serves a real example project read-only: nothing is ever written to disk.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

const ROOT = "C:/uw-demo/company";

// Every .uw / .toml / .lock / .csv of the company example, as text, keyed by project-relative path.
const raw = import.meta.glob("../../../examples/company/**/*.{uw,toml,lock,csv,md}", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

const files = new Map<string, string>();
for (const [key, text] of Object.entries(raw)) {
  const rel = key.split("/examples/company/")[1];
  if (rel) files.set(rel, text);
}

/** Commands seen with no stand-in, so the gaps can be filled one by one. */
const unhandled = new Map<string, number>();
(window as unknown as { __uwMockUnhandled: Map<string, number> }).__uwMockUnhandled = unhandled;

function rel(path: unknown): string {
  return String(path ?? "")
    .replace(/\\/g, "/")
    .replace(ROOT + "/", "")
    .replace(/^\/+/, "");
}

interface Entry {
  path: string;
  rel: string;
  name: string;
  kind: "file" | "dir";
  ext: string;
}

function listing(): Entry[] {
  const out = new Map<string, Entry>();
  for (const r of files.keys()) {
    const parts = r.split("/");
    for (let i = 1; i < parts.length; i++) {
      const dir = parts.slice(0, i).join("/");
      out.set(dir, { path: `${ROOT}/${dir}`, rel: `${dir}/`, name: parts[i - 1]!, kind: "dir", ext: "" });
    }
    const name = parts[parts.length - 1]!;
    const dot = name.lastIndexOf(".");
    out.set(r, { path: `${ROOT}/${r}`, rel: r, name, kind: "file", ext: dot >= 0 ? name.slice(dot + 1) : "" });
  }
  return [...out.values()].sort((a, b) => a.rel.localeCompare(b.rel));
}

type Args = Record<string, unknown>;

// Real backend answers dumped by the ignored `dump_mock_fixtures` test (table_records.rs).
const fixtures = import.meta.glob("../../.mock-fixtures/*.json", { import: "default" }) as Record<
  string,
  () => Promise<unknown>
>;

async function fixture(name: string): Promise<unknown> {
  const load = fixtures[`../../.mock-fixtures/${name}.json`];
  if (!load) throw new Error(`mock: fixture yok (${name}); dump_mock_fixtures testini koşun`);
  return load();
}

const MOCK_PREVIEW_HTML = `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><style>
  body { margin: 0; background: #0f1116; color: #eef0f4; font-family: Inter, system-ui, sans-serif; display: grid; place-items: center; height: 100vh; }
  svg { width: min(94vw, 880px); height: auto; border: 1px solid #323846; border-radius: 6px; box-shadow: 0 12px 32px rgba(0,0,0,.55); }
</style></head>
<body>
  <svg viewBox="0 0 1000 750" xmlns="http://www.w3.org/2000/svg">
    <rect width="1000" height="750" fill="#181512"/>
    <rect x="60" y="55" width="880" height="640" rx="8" fill="#231d17" stroke="#c89b4b" stroke-width="2"/>
    <text x="95" y="108" fill="#f3eadc" font-size="28" font-weight="600">CalradiaLedger — Ticaret ve Kervan Defteri</text>
    <rect x="95" y="128" width="160" height="34" rx="4" fill="#c89b4b"/>
    <text x="175" y="150" fill="#14100a" font-size="15" font-weight="600" text-anchor="middle">Pazarlar</text>
    <rect x="268" y="128" width="160" height="34" rx="4" fill="#31271e" stroke="#4f4030"/>
    <text x="348" y="150" fill="#d6c8b2" font-size="15" text-anchor="middle">Kervanlar</text>
    <rect x="441" y="128" width="160" height="34" rx="4" fill="#31271e" stroke="#4f4030"/>
    <text x="521" y="150" fill="#d6c8b2" font-size="15" text-anchor="middle">Kâr Özeti</text>
    <rect x="95" y="182" width="810" height="430" rx="4" fill="#1b1611" stroke="#3c3024"/>
    <text x="120" y="218" fill="#c89b4b" font-size="16" font-weight="600">Şehir</text>
    <text x="370" y="218" fill="#c89b4b" font-size="16" font-weight="600">En Ucuz Mal</text>
    <text x="640" y="218" fill="#c89b4b" font-size="16" font-weight="600">Tahmini Kâr</text>
    <line x1="115" y1="232" x2="885" y2="232" stroke="#3c3024"/>
    <text x="120" y="268" fill="#efe6d8" font-size="17">Praven</text>
    <text x="370" y="268" fill="#c2c8d4" font-size="17">Bira · 42 dinar</text>
    <text x="640" y="268" fill="#45a36a" font-size="17">+118 dinar (Suno)</text>
    <text x="120" y="314" fill="#efe6d8" font-size="17">Rivacheg</text>
    <text x="370" y="314" fill="#c2c8d4" font-size="17">Ham İpek · 165 dinar</text>
    <text x="640" y="314" fill="#45a36a" font-size="17">+390 dinar (Jelkala)</text>
    <text x="120" y="360" fill="#efe6d8" font-size="17">Tulga</text>
    <text x="370" y="360" fill="#c2c8d4" font-size="17">Baharat · 240 dinar</text>
    <text x="640" y="360" fill="#45a36a" font-size="17">+410 dinar (Praven)</text>
    <rect x="95" y="632" width="220" height="18" rx="3" fill="#2c241c"/>
    <rect x="95" y="632" width="164" height="18" rx="3" fill="#45a36a"/>
    <text x="330" y="646" fill="#9e8f79" font-size="14">Kervan Güveni: %74 (WhitePlane bar)</text>
    <rect x="785" y="626" width="120" height="34" rx="4" fill="#31271e" stroke="#c89b4b"/>
    <text x="845" y="648" fill="#f3eadc" font-size="15" text-anchor="middle">Kapat</text>
  </svg>
</body></html>`;

const MOCK_PIECES = [
  { id: "bank", summary: "Şehir bankalarında altın yatırma, çekme ve haftalık faiz", installed: true },
  { id: "ledger", summary: "3 sekmeli Kalradya ticaret ve kervan defteri ekranı", installed: true },
  { id: "caravan", summary: "Kendi tüccar kervanlarını kurma ve rota takibi", installed: false },
  { id: "inn", summary: "Şehir hanında dinlenme, söylenti ve yerel işler", installed: false },
  { id: "ferry", summary: "Kıyı şehirleri arasında deniz yolculuğu", installed: false },
  { id: "courier", summary: "Süreli mektup ve kurye görev zinciri", installed: false },
  { id: "trainer", summary: "Kamp menüsünde birlik eğitim talimi", installed: false },
  { id: "investor", summary: "Dükkân ve lonca ortaklığı ekranı", installed: false },
];

const handlers: Record<string, (a: Args) => unknown> = {
  list_files: () => ({ entries: listing(), truncated: false }),
  initial_folder: () => ROOT,
  lsp_start: () => null,
  game_art_status: () => ({ available: false, reason: "tarayıcı önizlemesi" }),
  detect_project_meta: () => ({
    isPascalV4: true,
    hasLock: true,
    hasPieces: true,
    pieceCount: 2,
    entryFile: "main.uw",
    warbandPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband\\mb_warband.exe",
  }),
  list_changed_files: () => Array.from(files.keys()).slice(0, 8),
  format_uw_text: (a) => String(a.content ?? ""),
  fix_project_imports: () => ({
    exitCode: 0,
    stdout: "0 eksik import (mock)",
    stderr: "",
  }),
  rename_record: (a) => ({
    exitCode: 0,
    stdout: `rename ${String(a.record ?? "")} -> ${String(a.newName ?? "")} (mock)`,
    stderr: "",
  }),
  find_in_project: (a) => {
    const q = String(a.query ?? "").trim().toLowerCase();
    if (!q) return { hits: [], truncated: false, searchedFiles: files.size };
    const hits: Array<{ file: string; relPath: string; line: number; column: number; text: string }> = [];
    for (const [relPath, text] of files.entries()) {
      const lines = text.split(/\r?\n/);
      for (let i = 0; i < lines.length; i++) {
        const idx = lines[i]!.toLowerCase().indexOf(q);
        if (idx >= 0) {
          hits.push({
            file: `${ROOT}/${relPath}`,
            relPath,
            line: i + 1,
            column: idx + 1,
            text: lines[i]!.trim().slice(0, 180),
          });
          if (hits.length >= 100) break;
        }
      }
      if (hits.length >= 100) break;
    }
    return { hits, truncated: false, searchedFiles: files.size };
  },
  list_pieces: () => MOCK_PIECES,
  add_piece: (a) => ({
    exitCode: 0,
    stdout: `Added piece '${String(a.source ?? "piece")}' into pieces/${String(a.source ?? "piece")}`,
    stderr: "",
  }),
  create_pascal_mod: (a) => `${String(a.parentDir ?? "C:/uw-demo")}/${String(a.name ?? "yeni-mod")}`,
  run_preview: () => ({
    exitCode: 0,
    htmlPath: `${ROOT}/target/uw-preview/index.html`,
    html: MOCK_PREVIEW_HTML,
    screens: ["CalradiaLedger", "TryBreathBar"],
    issues: [],
    stdout: "CalradiaLedger (3 pages): ok\nTryBreathBar: ok\nwrote target/uw-preview/index.html",
    stderr: "",
  }),
  run_cli_capture: (a) => {
    const sub = Array.isArray(a.args) ? String(a.args[0] ?? "") : "";
    if (sub === "balance") {
      return {
        exitCode: 0,
        stdout: "Balance report (30 days)\n- Troops: 2 custom troops within expected wage band\n- Items: 1 item (guild_ledger) +12% above median value\n- 30-day purse delta: +1,420 denars (Native baseline: +980 denars)",
        stderr: "",
      };
    }
    return {
      exitCode: 0,
      stdout: "Compare vs Native\n+ 2 screens: CalradiaLedger, TryBreathBar\n+ 2 pieces: bank, ledger\n~ 1 menu modified: town\n0 broken references",
      stderr: "",
    };
  },
  run_play_script: (a) => {
    const cmds = Array.isArray(a.commands) ? a.commands.map(String) : ["look"];
    return {
      exitCode: 0,
      stdout: `UW Play — ${ROOT}\nDay 1 · 1,250 denars · Near Praven\nCommands: ${cmds.join(" -> ")}\n\n[Menu: Praven]\n  1. Visit the marketplace\n  2. Open Calradia Trade Ledger\n  3. Speak with the Bank Clerk\n  4. Rest at the inn`,
      stderr: "",
    };
  },
  tools_list: () => [
    {
      id: "openbrf",
      name: "OpenBRF Redux",
      job: "Model, doku ve animasyon",
      author: "Marco Tarini, Swyter",
      license: "GPL-2.0",
      page: "https://github.com/Swyter/openbrf-redux/releases",
      route: "direct",
      url: "https://github.com/Swyter/openbrf-redux/releases",
      version: "2024.03.24",
      sha256: null,
      exe: "openBrf.exe",
      args: [],
      download_hint: "openbrf",
      tested_1174: "yes",
      installed: true,
      custom_attached: false,
      install_dir: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\openbrf\\2024.03.24",
      exe_path: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\openbrf\\2024.03.24\\openBrf.exe",
      pending_download: null,
      pending_download_kind: null,
      context_hint: "Resource/ içinde 2 .brf (items.brf ile açılır)",
    },
    {
      id: "morgh",
      name: "Morgh's Editor",
      job: "Birlik, eşya, krallık, parti",
      author: "Morgh",
      license: "belirtilmemiş",
      page: "https://www.nexusmods.com/mountandblade/mods/1798",
      route: "manual",
      url: null,
      version: null,
      sha256: null,
      exe: "MorghsMBWBEditor.exe",
      args: [],
      download_hint: "morgh",
      tested_1174: "unknown",
      installed: false,
      custom_attached: false,
      install_dir: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\morgh\\current",
      exe_path: null,
      pending_download: null,
      pending_download_kind: null,
      context_hint: "UW kaynak projesi (derlenmiş .txt için önce uw build)",
    },
    {
      id: "thorgrim",
      name: "Thorgrim's Map Editor",
      job: "Dünya haritası",
      author: "Thorgrim",
      license: "belirtilmemiş",
      page: "https://forums.taleworlds.com/index.php/topic,5646.0.html",
      route: "manual",
      url: null,
      version: "0.9.0",
      sha256: null,
      exe: "MapEditor.exe",
      args: [],
      download_hint: "map",
      tested_1174: "unknown",
      installed: true,
      custom_attached: true,
      install_dir: "C:\\Tools\\ThorgrimMapEditor",
      exe_path: "C:\\Tools\\ThorgrimMapEditor\\MapEditor.exe",
      pending_download: null,
      pending_download_kind: null,
      context_hint: "settings.cfg otomatik bağlanır · map.txt / parties.txt izlenir",
    },
    {
      id: "cartographer",
      name: "Cartographer",
      job: "Dünya haritası",
      author: "Swyter",
      license: "belirtilmemiş",
      page: "https://github.com/Swyter/cartographer",
      route: "direct",
      url: "https://github.com/Swyter/cartographer/archive/refs/heads/revamp.zip",
      version: "revamp",
      sha256: null,
      exe: "luajit.exe",
      args: ["cartographer.lua"],
      download_hint: "cartographer",
      tested_1174: "unknown",
      installed: false,
      custom_attached: false,
      install_dir: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\cartographer\\revamp",
      exe_path: null,
      pending_download: null,
      pending_download_kind: null,
      context_hint: "cartographer.ini çalışma kopyasına bağlanır",
    },
    {
      id: "wreck",
      name: "W.R.E.C.K.",
      job: "Module System derleyicisi (Python modları için)",
      author: "Lav",
      license: "belirtilmemiş",
      page: "https://www.nexusmods.com/mbwarband/mods/5981",
      route: "manual",
      url: null,
      version: "1.0.0",
      sha256: null,
      exe: null,
      args: [],
      download_hint: "wreck",
      tested_1174: "unknown",
      installed: false,
      custom_attached: false,
      install_dir: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\wreck\\1.0.0",
      exe_path: null,
      pending_download: null,
      pending_download_kind: null,
      context_hint: null,
    },
    {
      id: "wse2",
      name: "WSE2",
      job: "Motor genişletici",
      author: "cmpxchg8b, K700",
      license: "belirtilmemiş",
      page: "https://forums.taleworlds.com/index.php/topic,384882.0.html",
      route: "manual",
      url: null,
      version: null,
      sha256: null,
      exe: "mb_warband_wse2.exe",
      args: [],
      download_hint: "wse2",
      tested_1174: "unknown",
      installed: false,
      custom_attached: false,
      install_dir: "C:\\Users\\demo\\AppData\\Local\\UW\\tools\\wse2\\current",
      exe_path: null,
      pending_download: null,
      pending_download_kind: null,
      context_hint: "Orijinal Warband dosyaları için tek tık Yedek Al / Geri Al",
    },
  ],
  tool_attach_exe: (a) => String(a.exePath ?? ""),
  tool_install_archive: () => "mock-sha256",
  tool_uninstall: () => null,
  tool_launch: (a) => `${String(a.id ?? "Araç")} başlatıldı (mock)`,
  tool_launch_session: (a) => ({
    sessionId: `tool-${String(a.id ?? "openbrf")}-1`,
    toolId: String(a.id ?? "openbrf"),
    toolName: String(a.id ?? "OpenBRF Redux"),
    workspace: ROOT,
    stagingDir: `${ROOT}/.uw-studio/tool-staging/${String(a.id ?? "openbrf")}`,
    baselineDir: `${ROOT}/.uw-studio/tool-staging/${String(a.id ?? "openbrf")}-baseline`,
    watchDir: `${ROOT}/.uw-studio/tool-staging/${String(a.id ?? "openbrf")}`,
    pid: 4242,
    status: "running",
    changedFiles: [],
    startedAtMs: Date.now(),
    exitedAtMs: null,
    configBackupPath: null,
    note: `${String(a.id ?? "Araç")} çalışma kopyasıyla başlatıldı (mock)`,
  }),
  tool_sessions_list: () => [],
  tool_session_dismiss: () => true,
  edit_mode_status: () => ({
    warbandFound: true,
    gameRoot: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband",
    rglConfigPath: "C:\\Users\\demo\\Documents\\Mount&Blade Warband\\rgl_config.txt",
    sceneObjCount: 3,
  }),
  launch_edit_mode: () => ({
    sessionId: "tool-edit_mode-1",
    toolId: "edit_mode",
    toolName: "Warband Edit Mode",
    workspace: ROOT,
    stagingDir: `${ROOT}/SceneObj`,
    baselineDir: "",
    watchDir: `${ROOT}/SceneObj`,
    pid: 5150,
    status: "running",
    changedFiles: [],
    startedAtMs: Date.now(),
    exitedAtMs: null,
    configBackupPath: null,
    note: "Warband Edit Mode başlatıldı (mock)",
  }),
  wse2_backup_status: () => ({
    hasBackup: false,
    gameRoot: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband",
    backupDir: null,
    fileCount: 0,
    createdAtMs: null,
  }),
  wse2_backup_game: () => ({
    gameRoot: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\MountBlade Warband",
    backupDir: "C:\\Users\\demo\\AppData\\Local\\UW\\backups\\wse2\\latest",
    fileCount: 4,
  }),
  wse2_restore_game: () => "4 orijinal Warband dosyası geri yüklendi (mock).",
  diff_tool_changes: () => ({
    sessionId: "tool-morgh-1",
    toolId: "morgh",
    workspace: ROOT,
    stagingDir: `${ROOT}/.uw-studio/tool-staging/morgh`,
    records: [],
    assets: [],
    brfReport: null,
    warnings: [],
  }),
  apply_tool_changes: () => ({
    backupDir: `${ROOT}/.uw-studio/backups/tool-sync/mock`,
    writtenFiles: [],
    appliedRecords: 0,
    appliedAssets: 0,
    addedBrfEntries: [],
    verifiedWithCheck: true,
    note: "Değişiklikler uygulandı (mock).",
  }),
  sync_brf_assets: () => ({
    brfFiles: ["items.brf", "custom_pack.brf"],
    missingModuleIniEntries: ["custom_pack"],
    missingTextures: [],
    moduleIniExists: true,
    appliedEntries: [],
  }),
  analyze_rgl_log: () => ({
    sourcePath: "uw log (mock)",
    entries: [],
    rawTail: "",
    errorCount: 0,
  }),
  export_diagnostic_bundle: (a) => ({
    zipPath: String(a.outZip ?? "uw-hata-raporu.zip"),
    errorCount: 0,
    snippetCount: 1,
    bytesWritten: 2048,
  }),
  release_preflight: () => ({
    ready: true,
    modName: "company",
    checks: [
      { id: "entry", label: "Proje yapısı (uw.toml / main.uw)", status: "pass", detail: "UW proje dosyaları bulundu." },
      { id: "uw_check", label: "Derleyici denetimi (uw check)", status: "pass", detail: "0 hata, 0 uyarı." },
      { id: "brf_assets", label: "BRF ve doku bütünlüğü", status: "pass", detail: "2 .brf dosyası eksiksiz bağlı." },
    ],
    includedFileCount: files.size,
    totalBytes: 42_000,
  }),
  export_release_zip: (a) => ({
    zipPath: String(a.outZip ?? "company-0.1.0.zip"),
    manifestPath: `${String(a.outZip ?? "company-0.1.0")}.uw-pack.json`,
    fileCount: files.size,
    totalBytes: 42_000,
    zipSha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  }),
  start_job: (a) => ({
    id: "job-mock-1",
    label: String(a.label ?? "Derle"),
    args: Array.isArray(a.args) ? a.args.map(String) : [],
    cwd: a.cwd ? String(a.cwd) : ROOT,
    status: "succeeded",
    stage: "Tamamlandı",
    exitCode: 0,
    startedAtMs: Date.now(),
    finishedAtMs: Date.now(),
  }),
  cancel_job: () => true,
  list_jobs: () => [],
  clear_finished_jobs: () => null,
  table_project_records: () => fixture("table_project_records"),
  table_atlas_records: (a) => fixture(`table_atlas_records.${String(a.table)}`),
  table_base_record: async (a) => {
    const all = (await fixture(`table_atlas_records.${String(a.table)}`)) as { id: string }[];
    const id = String(a.id).replace(/^[a-z]+_/, "");
    const hit = all.find((r) => r.id === a.id || r.id === id);
    if (!hit) throw new Error(`mock: ${String(a.table)}.${String(a.id)} yok`);
    return hit;
  },
  character_preview_scan: () => {
    throw new Error("mock: 3B önizleme tarayıcı modunda yok");
  },
  run_check: () => [],
  check_ecosystem_update: () => null,
  load_mod: (a) => ({
    folder: String(a.folder ?? ROOT),
    uwDir: `${ROOT}/uw`,
    tables: {},
    variables: [],
    report: null,
    blockCount: 0,
    recordCount: 0,
  }),
  "plugin:path|resolve_directory": () => "C:/uw-demo/config",
  "plugin:path|join": (a) => ((a.paths as string[]) ?? []).join("/"),
  read_text_file: (a) => {
    const text = files.get(rel(a.path));
    if (text === undefined) throw new Error(`mock: dosya yok: ${String(a.path)}`);
    return text;
  },
  write_text_file: () => null,
  path_exists: (a) => files.has(rel(a.path)) || listing().some((e) => e.path === String(a.path)),
  workspace_root: () => ROOT,
  last_workspace: () => ROOT,
};

let installed = false;

export function installTauriMock(): void {
  if (installed) return;
  installed = true;
  try {
    window.localStorage.setItem("uw-last-workspace", ROOT);
  } catch {
    /* ignore */
  }
  mockWindows("main");
  mockIPC(
    (cmd, payload) => {
      const args = (payload ?? {}) as Args;
      const handler = handlers[cmd];
      if (handler) return handler(args);
      // A dumped backend answer named after the command (`dump_mock_fixtures`).
      if (fixtures[`../../.mock-fixtures/${cmd}.json`]) return fixture(cmd);
      if (cmd.startsWith("plugin:event|")) return 0;
      if (cmd === "plugin:dialog|open") return ROOT;
      if (cmd.startsWith("plugin:dialog|")) return null;
      if (cmd.startsWith("plugin:window|") || cmd.startsWith("plugin:webview|")) return null;
      unhandled.set(cmd, (unhandled.get(cmd) ?? 0) + 1);
      return null;
    },
    { shouldMockEvents: true },
  );
}
