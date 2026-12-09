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
      { token: "comment", foreground: "6A9955", fontStyle: "italic" },
      { token: "identifier", foreground: "CCCCCC" },
      { token: "operator", foreground: "CCCCCC" },
      { token: "delimiter", foreground: "CCCCCC" },
    ],
    colors: {
      "editor.background": "#1F1F1F",
      "editor.foreground": "#CCCCCC",
      "editor.lineHighlightBackground": "#262626",
      "editor.selectionBackground": "#264F78",
      "editorCursor.foreground": "#AEAFAD",
      "editorLineNumber.foreground": "#858585",
      "editorLineNumber.activeForeground": "#C6C6C6",
      "editorIndentGuide.background1": "#404040",
      "editorIndentGuide.activeBackground1": "#4B4B4B",
      "editorWhitespace.foreground": "#404040",
      "editorWidget.background": "#202020",
      "editorWidget.border": "#313131",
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
