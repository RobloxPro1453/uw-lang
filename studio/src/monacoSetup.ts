// Monaco bootstrap for UW Studio: worker wiring, the `uw` language
// (Monarch tokenizer with authentic UW v1 keywords), themes mirroring
// index.css tokens, and live UW IntelliSense (Completion, Hover, Document
// Symbols `Ctrl+Shift+O`, and `F12`/`Ctrl+Click` Go-to-Definition).

import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import { api, inTauri, type WorkspaceSymbol } from "./api";

export const UW_LANG = "uw";

let ensured = false;

const KEYWORDS = [
  "fn",
  "inline",
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "var",
  "let",
  "const",
  "class",
  "event",
  "emit",
  "on",
  "when",
  "every",
  "wait",
  "until",
  "start",
  "after",
  "before",
  "attempt",
  "require",
  "import",
  "as",
  "new",
  "like",
  "override",
  "extend",
  "menu",
  "screen",
  "option",
  "talk",
  "reply",
  "max",
  "self",
  "of",
  "in",
  "and",
  "or",
  "not",
  "ms",
  "native",
  "migrate",
  "to",
  "true",
  "false",
  "none",
  "count",
  "any",
  "all",
  "sum",
  "min",
];

const BUILTIN_TYPES = ["number", "bool", "text", "pos", "list", "flow"];

const CONTROL_KEYWORDS = [
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "when",
  "on",
  "every",
  "wait",
  "until",
  "start",
  "emit",
  "attempt",
  "require",
  "and",
  "or",
  "not",
  "in",
];

const STD_MODULES: Array<{ label: string; detail: string }> = [
  { label: "std.math", detail: "Standart kütüphane — min, max, clamp, abs, floor, ceil, round, lerp, wrap" },
  { label: "std.list", detail: "Standart kütüphane — sum, max, min, sort_asc/desc, shuffle, apply, count_where, sum_by" },
  { label: "std.text", detail: "Standart kütüphane — join, fallback" },
  { label: "std.time", detail: "Standart kütüphane — now_hours, Timer, cooldown, deadline_hours/days, progress" },
  { label: "std.ui", detail: "Standart kütüphane — panel, bar, text_at, top_left/center/right, keep_alive" },
  { label: "std.geo", detail: "Standart kütüphane — dist_sq, in_circle, in_rect, point_in_poly, nearest_waypoint" },
  { label: "std.rand", detail: "Standart kütüphane — range, roll, chance, weighted, lcg_next, lcg_in_range" },
  { label: "std.curve", detail: "Standart kütüphane — remap, remap_clamped, smoothstep, ease_in/out/in_out, approach" },
  { label: "std.settings", detail: "Standart kütüphane — ModOption, make_toggle, make_slider (kalıcı mod ayarları)" },
  { label: "std.debug", detail: "Standart kütüphane — counter_inc/get/reset, assert_eq, assert_true, summary" },
];

// ---------------------------------------------------------------------------
// Live UW IntelliSense cache (shared across all mounted EditorPanel instances)
// ---------------------------------------------------------------------------

interface AtlasCandidate {
  label: string;
  kind: string;
  detail: string;
  reference?: string;
  table?: string;
}

let activeWorkspaceRoot: string | null = null;
let atlasCandidatesPromise: Promise<AtlasCandidate[]> | null = null;
let atlasCandidatesCache: AtlasCandidate[] = [];
let workspaceSymbolsCache: WorkspaceSymbol[] = [];
let workspaceSymbolsRoot: string | null = null;
let workspaceSymbolsPromise: Promise<WorkspaceSymbol[]> | null = null;
const hoverCache = new Map<string, string | null>();
const MAX_HOVER_CACHE = 200;

export function setUwIntelligenceWorkspace(root: string | null): void {
  const norm = root ? root.replace(/\\/g, "/").replace(/\/+$/, "") : null;
  if (norm === activeWorkspaceRoot) return;
  activeWorkspaceRoot = norm;
  workspaceSymbolsCache = [];
  workspaceSymbolsRoot = null;
  workspaceSymbolsPromise = null;
  hoverCache.clear();
  if (norm && inTauri) {
    void loadWorkspaceSymbols(norm);
  }
}

export function invalidateUwSymbols(): void {
  workspaceSymbolsRoot = null;
  workspaceSymbolsPromise = null;
  if (activeWorkspaceRoot && inTauri) {
    void loadWorkspaceSymbols(activeWorkspaceRoot);
  }
}

function loadAtlasCandidates(): Promise<AtlasCandidate[]> {
  if (atlasCandidatesCache.length > 0) return Promise.resolve(atlasCandidatesCache);
  if (atlasCandidatesPromise) return atlasCandidatesPromise;
  if (!inTauri) return Promise.resolve([]);
  atlasCandidatesPromise = api
    .atlasWords()
    .then((raw) => {
      const parsed: AtlasCandidate[] = [];
      for (const line of raw.split(/\r?\n/)) {
        if (!line.trim()) continue;
        try {
          const obj = JSON.parse(line) as Partial<AtlasCandidate>;
          if (typeof obj.label === "string" && obj.label.length > 0) {
            parsed.push({
              label: obj.label,
              kind: typeof obj.kind === "string" ? obj.kind : "word",
              detail: typeof obj.detail === "string" ? obj.detail : "",
              reference: typeof obj.reference === "string" ? obj.reference : undefined,
              table: typeof obj.table === "string" ? obj.table : undefined,
            });
          }
        } catch {
          /* skip malformed NDJSON line */
        }
      }
      atlasCandidatesCache = parsed;
      return parsed;
    })
    .catch(() => {
      atlasCandidatesPromise = null;
      return [];
    });
  return atlasCandidatesPromise;
}

function loadWorkspaceSymbols(root: string): Promise<WorkspaceSymbol[]> {
  if (workspaceSymbolsRoot === root && workspaceSymbolsCache.length > 0) {
    return Promise.resolve(workspaceSymbolsCache);
  }
  if (workspaceSymbolsRoot === root && workspaceSymbolsPromise) {
    return workspaceSymbolsPromise;
  }
  if (!inTauri) return Promise.resolve([]);
  workspaceSymbolsRoot = root;
  workspaceSymbolsPromise = api
    .workspaceSymbols(root)
    .then((syms) => {
      if (workspaceSymbolsRoot === root) {
        workspaceSymbolsCache = syms;
      }
      return syms;
    })
    .catch(() => {
      if (workspaceSymbolsRoot === root) {
        workspaceSymbolsPromise = null;
      }
      return [];
    });
  return workspaceSymbolsPromise;
}

function dottedWordAt(
  model: monaco.editor.ITextModel,
  position: monaco.Position,
): { word: string; startCol: number; endCol: number } | null {
  const lineText = model.getLineContent(position.lineNumber);
  const idx = Math.min(Math.max(0, position.column - 1), lineText.length);
  const isWord = (c: string) => /[A-Za-z0-9_.$]/.test(c);
  let start = idx;
  while (start > 0 && isWord(lineText[start - 1]!)) start -= 1;
  let end = idx;
  while (end < lineText.length && isWord(lineText[end]!)) end += 1;
  while (start < end && lineText[start] === ".") start += 1;
  while (end > start && lineText[end - 1] === ".") end -= 1;
  if (start >= end) return null;
  return {
    word: lineText.slice(start, end),
    startCol: start + 1,
    endCol: end + 1,
  };
}

/** Resolves `F12` / `Ctrl+Click` Go-to-Definition for a `.uw` cursor position. */
export async function resolveUwDefinition(
  model: monaco.editor.ITextModel,
  position: monaco.Position,
  workspace: string | null,
): Promise<{ file: string; line: number; column: number } | null> {
  const hit = dottedWordAt(model, position);
  if (!hit || !workspace) return null;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  const lineText = model.getLineContent(position.lineNumber).trimStart();

  // 1. `import features.trading` / `import lib.map_zones`
  if (lineText.startsWith("import ") && !hit.word.startsWith("std.")) {
    const rel = `${hit.word.replace(/\./g, "/")}.uw`;
    const syms = await loadWorkspaceSymbols(ws);
    const matchingFile = syms.find(
      (s) =>
        s.file === rel ||
        s.file === `features/${rel}` ||
        s.file === `lib/${rel}`,
    )?.file;
    if (matchingFile) {
      return { file: `${ws}/${matchingFile}`, line: 1, column: 1 };
    }
  }

  // 2. Declared symbols across workspace (`module.sym`, `kind.id`, or bare `sym`)
  const syms = await loadWorkspaceSymbols(ws);
  const tail = hit.word.includes(".") ? hit.word.slice(hit.word.lastIndexOf(".") + 1) : hit.word;
  const exact =
    syms.find((s) => s.qualified === hit.word) ??
    syms.find((s) => s.name === hit.word) ??
    syms.find((s) => s.name === tail);
  if (exact) {
    return {
      file: `${ws}/${exact.file}`,
      line: exact.line,
      column: exact.column,
    };
  }
  return null;
}

function registerUwLanguage(): void {
  const exists = monaco.languages
    .getLanguages()
    .some((l) => l.id === UW_LANG);
  if (exists) return;

  monaco.languages.register({
    id: UW_LANG,
    aliases: ["UW", "Universal Warband"],
    extensions: [".uw"],
  });

  // NOTE: this Monaco version's Monarch compiler rejects auxiliary word-list
  // entries inside `tokenizer` (it treats them as rule states and throws).
  // Bake the lists into regexes instead — deterministic and version-proof.
  const controlRe = new RegExp(`\\b(${CONTROL_KEYWORDS.join("|")})\\b`);
  const keywordRe = new RegExp(`\\b(${KEYWORDS.join("|")})\\b`);
  const builtinTypeRe = new RegExp(`\\b(${BUILTIN_TYPES.join("|")})\\b`);

  // The kit reference prefixes (`p_town_6`, `fac_kingdom_1`, `slot_troop_renown` is a
  // constant of another shape): the atlas tables' ref_tags (kit-meta atlas dump),
  // plus `slot_`/`ai_bhvr_`/`slto_` kit constant families. In decompiled (raw-dialect)
  // text almost every bare name is one of these — coloring them as constants is what
  // makes a dump readable instead of a wall of white.
  const CONSTANT_PREFIXES = [
    "anim", "fac", "icon", "itm", "mesh", "mnu", "mt", "p", "prsnt", "psys", "pt",
    "qst", "scn", "script", "skl", "snd", "spr", "str", "tableau", "track", "trp",
    "slot", "slto", "ai_bhvr",
  ];
  const constantRe = new RegExp(`\\b(${CONSTANT_PREFIXES.join("|")})_[a-z0-9_]+`);

  monaco.languages.setMonarchTokensProvider(UW_LANG, {
    defaultToken: "",
    tokenPostfix: "",
    tokenizer: {
      root: [
        // Comments first so comment markers inside strings/code win correctly.
        [/\/\/.*$/, "comment"],
        [/\/\*/, "comment", "@comment"],

        // Strings: UW strings may embed {s10}-style braces; escapes via \.
        [/"/, "string", "@string"],
        [/'/, "string", "@stringSingle"],

        // Numbers (hex, decimal, floats, exponents; underscores allowed).
        [/0x[0-9a-fA-F_]+/, "number"],
        [/\d[\d_]*(\.\d+)?([eE][+-]?\d+)?/, "number"],
        [/\.\d+/, "number"],

        // Raw-dialect shapes (decompile output): kit locals/globals, engine
        // registers, flag prefixes and kit constants — before the generic rules
        // below swallow them as plain identifiers/operators.
        [/:[A-Za-z_][A-Za-z0-9_]*/, "variable.local"],
        [/\$[A-Za-z_][A-Za-z0-9_]*/, "variable.global"],
        [/\b(reg\d+|s\d+|pos\d+)\b/, "register"],
        [/\b(neg|this_or_next)\|/, "keyword.control"],
        [constantRe, "constant"],

        // Keywords and builtin UW types before the function-call rule so `if (` stays a keyword.
        [controlRe, "keyword.control"],
        [keywordRe, "keyword"],
        [builtinTypeRe, "type"],

        // Capitalized identifiers are types in UW code.
        [/[A-Z][A-Za-z0-9_]*/, "type"],

        // Function-call names: identifier directly followed by '('.
        [/[A-Za-z_][A-Za-z0-9_]*(?=\()/, "function"],

        // Remaining identifiers are plain.
        [/[A-Za-z_][A-Za-z0-9_]*/, "identifier"],

        // Operators and delimiters.
        [/[=+\-*\/%<>!&|?:]+/, "operator"],
        [/[()[\]{}.,;]/, "delimiter"],
        [/\s+/, ""],
      ],
      comment: [
        [/[^\/*]+/, "comment"],
        [/\/\*/, "comment", "@push"],
        [/\*\//, "comment", "@pop"],
        [/[\/*]/, "comment"],
        [/\s+/, "comment"],
      ],
      string: [
        [/[^\\"]+/, "string"],
        [/\\./, "string.escape"],
        [/"/, "string", "@pop"],
      ],
      stringSingle: [
        [/[^\\']+/, "string"],
        [/\\./, "string.escape"],
        [/'/, "string", "@pop"],
      ],
    },
  });

  monaco.languages.setLanguageConfiguration(UW_LANG, {
    comments: {
      lineComment: "//",
      blockComment: ["/*", "*/"],
    },
    brackets: [
      ["{", "}"],
      ["[", "]"],
      ["(", ")"],
    ],
    autoClosingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
    surroundingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
  });

  // Completion provider: Atlas vocabulary + UW v1 keywords + std.* + live workspace symbols.
  monaco.languages.registerCompletionItemProvider(UW_LANG, {
    triggerCharacters: ["."],
    provideCompletionItems: async (model, position) => {
      const linePrefix = model.getLineContent(position.lineNumber).slice(0, position.column - 1);
      const match = linePrefix.match(/[A-Za-z0-9_.$]+$/);
      const fragment = match ? match[0] : "";
      const startCol = position.column - fragment.length;
      const range: monaco.IRange = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: startCol,
        endColumn: position.column,
      };
      const fragLower = fragment.toLowerCase();
      const seen = new Set<string>();
      const suggestions: monaco.languages.CompletionItem[] = [];
      const push = (
        label: string,
        kind: monaco.languages.CompletionItemKind,
        detail: string,
        sortPrefix: string,
      ) => {
        if (seen.has(label)) return;
        if (fragLower && !label.toLowerCase().startsWith(fragLower)) return;
        seen.add(label);
        suggestions.push({
          label,
          kind,
          detail,
          insertText: label,
          range,
          sortText: `${sortPrefix}_${label}`,
        });
      };

      // 1. Live workspace symbols (highest priority for user's own code).
      if (activeWorkspaceRoot) {
        const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
        for (const s of syms) {
          const k =
            s.kind === "fn"
              ? monaco.languages.CompletionItemKind.Function
              : s.kind === "const"
                ? monaco.languages.CompletionItemKind.Constant
                : s.kind === "class"
                  ? monaco.languages.CompletionItemKind.Class
                  : s.kind === "event"
                    ? monaco.languages.CompletionItemKind.Event
                    : s.kind === "record"
                      ? monaco.languages.CompletionItemKind.Struct
                      : monaco.languages.CompletionItemKind.Variable;
          push(s.name, k, `${s.detail} (${s.file}:${s.line})`, "0");
          if (s.qualified !== s.name) {
            push(s.qualified, k, `${s.detail} (${s.file}:${s.line})`, "0");
          }
        }
      }

      // 2. Built-in `std.*` modules.
      for (const m of STD_MODULES) {
        push(m.label, monaco.languages.CompletionItemKind.Module, m.detail, "1");
      }

      // 3. UW v1 keywords & primitive types.
      for (const kw of KEYWORDS) {
        push(kw, monaco.languages.CompletionItemKind.Keyword, "UW anahtar kelime", "2");
      }
      for (const ty of BUILTIN_TYPES) {
        push(ty, monaco.languages.CompletionItemKind.TypeParameter, "UW temel tür", "2");
      }

      // 4. Atlas vocabulary (lazy-loaded once per session, capped to keep dropdown snappy).
      const atlas = await loadAtlasCandidates();
      for (const item of atlas) {
        if (suggestions.length >= 250) break;
        const k =
          item.kind === "word"
            ? monaco.languages.CompletionItemKind.Method
            : item.kind === "field"
              ? monaco.languages.CompletionItemKind.Field
              : item.kind === "keyword"
                ? monaco.languages.CompletionItemKind.Keyword
                : monaco.languages.CompletionItemKind.EnumMember;
        push(item.label, k, item.detail, "3");
        if (item.reference && suggestions.length < 250) {
          push(item.reference, k, item.detail, "3");
        }
      }

      return { suggestions };
    },
  });

  // Hover provider: workspace symbol signatures first, then `uw explain` docs & kit trap warnings.
  monaco.languages.registerHoverProvider(UW_LANG, {
    provideHover: async (model, position) => {
      const hit = dottedWordAt(model, position);
      if (!hit || hit.word.length < 2) return null;
      const range: monaco.IRange = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: hit.startCol,
        endColumn: hit.endCol,
      };

      if (activeWorkspaceRoot) {
        const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
        const tail = hit.word.includes(".") ? hit.word.slice(hit.word.lastIndexOf(".") + 1) : hit.word;
        const sym =
          syms.find((s) => s.qualified === hit.word) ??
          syms.find((s) => s.name === hit.word) ??
          syms.find((s) => s.name === tail);
        if (sym) {
          return {
            range,
            contents: [
              { value: `\`\`\`uw\n${sym.detail}\n\`\`\`` },
              { value: `Tanım: \`${sym.file}:${sym.line}\` *(F12 / Ctrl+Tık ile git)*` },
            ],
          };
        }
      }

      const stdHit = STD_MODULES.find((m) => m.label === hit.word);
      if (stdHit) {
        return {
          range,
          contents: [{ value: `**${stdHit.label}**\n\n${stdHit.detail}` }],
        };
      }

      if (!inTauri) return null;
      const cacheKey = `${activeWorkspaceRoot ?? ""}::${hit.word}`;
      let explained: string | null;
      if (hoverCache.has(cacheKey)) {
        explained = hoverCache.get(cacheKey) ?? null;
      } else {
        try {
          explained = await api.explainWord(hit.word, activeWorkspaceRoot);
        } catch {
          explained = null;
        }
        if (hoverCache.size >= MAX_HOVER_CACHE) {
          const oldest = hoverCache.keys().next().value;
          if (oldest !== undefined) hoverCache.delete(oldest);
        }
        hoverCache.set(cacheKey, explained);
      }
      if (!explained || !explained.trim()) return null;
      return {
        range,
        contents: [{ value: `\`\`\`text\n${explained.trim()}\n\`\`\`` }],
      };
    },
  });

  // Document symbol provider (`Ctrl+Shift+O` outline for top-level UW items).
  monaco.languages.registerDocumentSymbolProvider(UW_LANG, {
    provideDocumentSymbols: (model) => {
      const symbols: monaco.languages.DocumentSymbol[] = [];
      const count = model.getLineCount();
      const patterns: Array<{
        re: RegExp;
        kind: monaco.languages.SymbolKind;
        detail: string;
      }> = [
        { re: /^\s*(?:inline\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Function, detail: "fn" },
        { re: /^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Class, detail: "class" },
        { re: /^\s*const\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Constant, detail: "const" },
        { re: /^\s*var\s+([A-Za-z_][A-Za-z0-9_.]*)/, kind: monaco.languages.SymbolKind.Variable, detail: "var" },
        { re: /^\s*event\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Event, detail: "event" },
        { re: /^\s*new\s+([A-Za-z_][A-Za-z0-9_.]*(?:\s+[A-Za-z_][A-Za-z0-9_]*)?)/, kind: monaco.languages.SymbolKind.Struct, detail: "new" },
        { re: /^\s*override\s+([A-Za-z_][A-Za-z0-9_.\[\]]*)/, kind: monaco.languages.SymbolKind.Method, detail: "override" },
        { re: /^\s*(?:menu|screen)\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Namespace, detail: "ui" },
        { re: /^\s*on\s+([A-Za-z_][A-Za-z0-9_.]*)/, kind: monaco.languages.SymbolKind.Event, detail: "on" },
      ];
      for (let ln = 1; ln <= count; ln++) {
        const line = model.getLineContent(ln);
        for (const p of patterns) {
          const m = line.match(p.re);
          if (m && m[1]) {
            const name = m[1].trim();
            const range: monaco.IRange = {
              startLineNumber: ln,
              startColumn: 1,
              endLineNumber: ln,
              endColumn: line.length + 1,
            };
            symbols.push({
              name,
              detail: p.detail,
              kind: p.kind,
              tags: [],
              range,
              selectionRange: range,
            });
            break;
          }
        }
      }
      return symbols;
    },
  });
}

function defineThemes(): void {
  // Dark+ values from index.css (--syn-* dark tokens), hex without '#'.
  monaco.editor.defineTheme("uw-dark", {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "569CD6" },
      { token: "keyword.control", foreground: "C586C0" },
      { token: "type", foreground: "4EC9B0" },
      { token: "function", foreground: "DCDCAA" },
      { token: "identifier.function", foreground: "DCDCAA" },
      { token: "string", foreground: "CE9178" },
      { token: "string.escape", foreground: "CE9178" },
      { token: "number", foreground: "B5CEA8" },
      { token: "variable.local", foreground: "E8A33D" },
      { token: "variable.global", foreground: "4FC1FF" },
      { token: "register", foreground: "C586C0" },
      { token: "constant", foreground: "4EC9B0" },
      { token: "comment", foreground: "6A9955", fontStyle: "italic" },
      { token: "identifier", foreground: "CCCCCC" },
      { token: "operator", foreground: "CCCCCC" },
      { token: "delimiter", foreground: "CCCCCC" },
    ],
    colors: {
      "editor.background": "#1E1E1E",
      "editor.foreground": "#C6C6C6",
      "editor.lineHighlightBackground": "#242424",
      "editor.selectionBackground": "#2B4663",
      "editorCursor.foreground": "#EBEBEB",
      "editorLineNumber.foreground": "#5C5C5C",
      "editorLineNumber.activeForeground": "#C6C6C6",
      "editorIndentGuide.background1": "#2C2C2C",
      "editorIndentGuide.activeBackground1": "#404040",
      "editorWhitespace.foreground": "#2C2C2C",
      "editorWidget.background": "#242424",
      "editorWidget.border": "#3A3A3A",
    },
  });

  // Light values from index.css [data-theme="light"] (--syn-* light tokens).
  monaco.editor.defineTheme("uw-light", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "0000FF" },
      { token: "keyword.control", foreground: "AF00DB" },
      { token: "type", foreground: "267F99" },
      { token: "function", foreground: "795E26" },
      { token: "identifier.function", foreground: "795E26" },
      { token: "string", foreground: "A31515" },
      { token: "string.escape", foreground: "A31515" },
      { token: "number", foreground: "098658" },
      { token: "variable.local", foreground: "9A5B00" },
      { token: "variable.global", foreground: "0066CC" },
      { token: "register", foreground: "7B2CBF" },
      { token: "constant", foreground: "267F99" },
      { token: "comment", foreground: "008000", fontStyle: "italic" },
      { token: "identifier", foreground: "3B3B3B" },
      { token: "operator", foreground: "3B3B3B" },
      { token: "delimiter", foreground: "3B3B3B" },
    ],
    colors: {
      "editor.background": "#FFFFFF",
      "editor.foreground": "#3B3B3B",
      "editor.lineHighlightBackground": "#F2F2F2",
      "editor.selectionBackground": "#ADD6FF",
      "editorCursor.foreground": "#3B3B3B",
      "editorLineNumber.foreground": "#8A8A8A",
      "editorLineNumber.activeForeground": "#3B3B3B",
      "editorIndentGuide.background1": "#D6D6D6",
      "editorIndentGuide.activeBackground1": "#BDBDBD",
      "editorWhitespace.foreground": "#C8C8C8",
      "editorWidget.background": "#FFFFFF",
      "editorWidget.border": "#CECECE",
    },
  });

  // Warband Klasik: warm Calradian ledger parchment & iron-gall ink.
  monaco.editor.defineTheme("uw-warband", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "1E436E", fontStyle: "bold" },
      { token: "keyword.control", foreground: "7A261D", fontStyle: "bold" },
      { token: "type", foreground: "2B5E5E" },
      { token: "function", foreground: "6B4A1B" },
      { token: "identifier.function", foreground: "6B4A1B" },
      { token: "string", foreground: "8F261E" },
      { token: "string.escape", foreground: "8F261E" },
      { token: "number", foreground: "855110" },
      { token: "variable.local", foreground: "7A4B0E" },
      { token: "variable.global", foreground: "1E436E" },
      { token: "register", foreground: "6E2E5A" },
      { token: "constant", foreground: "2B5E5E" },
      { token: "comment", foreground: "456B41", fontStyle: "italic" },
      { token: "identifier", foreground: "2B2014" },
      { token: "operator", foreground: "4A3B28" },
      { token: "delimiter", foreground: "4A3B28" },
    ],
    colors: {
      "editor.background": "#F8F3E6",
      "editor.foreground": "#2B2014",
      "editor.lineHighlightBackground": "#EFE6D2",
      "editor.selectionBackground": "#D9C39A",
      "editorCursor.foreground": "#7A261D",
      "editorLineNumber.foreground": "#8C7A60",
      "editorLineNumber.activeForeground": "#342719",
      "editorIndentGuide.background1": "#DDD1B8",
      "editorIndentGuide.activeBackground1": "#B8A582",
      "editorWhitespace.foreground": "#CFC1A3",
      "editorWidget.background": "#EFE7D5",
      "editorWidget.border": "#8F7C5E",
    },
  });
}

/** Idempotent Monaco setup: worker, `uw` language and themes. Safe to call
 *  from every editor mount (including React StrictMode double mounts). */
export function ensureMonaco(): void {
  if (ensured) return;

  (self as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = {
    getWorker: () => new editorWorker(),
  };

  try {
    registerUwLanguage();
  } catch (e) {
    // Editor must still open (plain text) if Monarch registration ever fails.
    console.error("uw dili kaydedilemedi, düz metin modunda devam:", e);
  }
  try {
    defineThemes();
  } catch (e) {
    // A theme failure must not take the whole editor down with it (the
    // caller falls back to a Monaco built-in theme name), and `ensured`
    // must stay false so a later mount can retry instead of being stuck
    // with no themes registered for the app's lifetime.
    console.error("Monaco temaları tanımlanamadı, varsayılan temayla devam:", e);
    return;
  }
  ensured = true;
}
