// Monaco bootstrap for UW Studio: worker wiring, the `uw` language
// (Monarch tokenizer) and the two editor themes mirroring index.css tokens.

import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";

export const UW_LANG = "uw";

let ensured = false;

const KEYWORDS = [
  "fn",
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
  "struct",
  "event",
  "on",
  "when",
  "try",
  "catch",
  "import",
  "from",
  "as",
  "new",
  "switch",
  "case",
  "match",
  "true",
  "false",
  "null",
];

const CONTROL_KEYWORDS = [
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "switch",
  "case",
  "try",
  "catch",
  "match",
  "when",
];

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

        // Keywords before the function-call rule so `if (` stays a keyword.
        [controlRe, "keyword.control"],
        [keywordRe, "keyword"],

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
