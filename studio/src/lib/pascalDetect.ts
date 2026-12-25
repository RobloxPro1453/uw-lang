// Pure helpers for Pascal v4 (native_text = 4) syntax highlighting,
// screen/hud detection in the editor, and "My Files / All Files" Explorer filtering.

export const PASCAL_CONTROL_WORDS: readonly string[] = [
  "begin",
  "end",
  "if",
  "then",
  "else",
  "for",
  "to",
  "downto",
  "in",
  "while",
  "repeat",
  "until",
  "case",
  "of",
  "do",
  "break",
  "continue",
  "exit",
  "return",
  "goto",
  "when",
  "on",
  "every",
  "wait",
  "start",
  "emit",
  "and",
  "or",
  "not",
  "div",
  "mod",
];

export const PASCAL_DECLARATION_WORDS: readonly string[] = [
  "procedure",
  "function",
  "var",
  "const",
  "record",
  "extend",
  "like",
  "override",
  "new",
  "import",
  "card",
  "menu",
  "option",
  "talk",
  "say",
  "reply",
  "quest",
  "mission",
  "screen",
  "hud",
  "over",
  "troop",
  "item",
  "town",
  "castle",
  "village",
  "kingdom",
  "faction",
  "party",
  "scene",
  "true",
  "false",
  "nil",
  "none",
];

export const PASCAL_UI_WORDS: readonly string[] = [
  "panel",
  "column",
  "row",
  "page",
  "label",
  "heading",
  "button",
  "link",
  "image",
  "portrait",
  "slider",
  "number",
  "bar",
  "checkbox",
  "choice",
  "edit",
  "list",
  "at",
  "size",
  "width",
  "height",
  "color",
  "tip",
  "from",
  "by",
  "empty",
  "under",
  "left",
  "close",
];

const SCREEN_OR_HUD_RE = /^\s*(?:screen|hud)\s+([A-Za-z_][A-Za-z0-9_]*)\b/;

/** Extracts top-level `screen <Name>` and `hud <Name>` declarations from UW source text. */
export function detectScreenNames(source: string): string[] {
  const names: string[] = [];
  let inBlockComment = false;
  for (const rawLine of source.split(/\r?\n/)) {
    let line = rawLine;
    if (inBlockComment) {
      const closeIdx = line.indexOf("*/");
      if (closeIdx < 0) continue;
      line = line.slice(closeIdx + 2);
      inBlockComment = false;
    }
    const openIdx = line.indexOf("/*");
    if (openIdx >= 0) {
      const closeIdx = line.indexOf("*/", openIdx + 2);
      if (closeIdx < 0) {
        line = line.slice(0, openIdx);
        inBlockComment = true;
      } else {
        line = line.slice(0, openIdx) + line.slice(closeIdx + 2);
      }
    }
    const slashIdx = line.indexOf("//");
    if (slashIdx >= 0) line = line.slice(0, slashIdx);
    const m = SCREEN_OR_HUD_RE.exec(line);
    if (m && m[1] && !names.includes(m[1])) {
      names.push(m[1]);
    }
  }
  return names;
}

export interface MinimalFileEntry {
  rel: string;
  kind: "file" | "dir";
}

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
}

/** Filters Explorer entries to only modder-owned/changed files and their ancestor folders. */
export function filterExplorerMine<T extends MinimalFileEntry>(
  entries: readonly T[],
  changedRels: readonly string[],
): T[] {
  const keepFiles = new Set<string>();
  const keepDirs = new Set<string>();
  for (const raw of changedRels) {
    const rel = cleanRel(raw);
    if (!rel) continue;
    keepFiles.add(rel);
    const parts = rel.split("/");
    for (let i = 1; i < parts.length; i++) {
      keepDirs.add(parts.slice(0, i).join("/"));
    }
  }
  return entries.filter((entry) => {
    const rel = cleanRel(entry.rel);
    return entry.kind === "dir" ? keepDirs.has(rel) : keepFiles.has(rel);
  });
}
