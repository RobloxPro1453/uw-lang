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

const handlers: Record<string, (a: Args) => unknown> = {
  list_files: () => ({ entries: listing(), truncated: false }),
  initial_folder: () => null,
  lsp_start: () => null,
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
