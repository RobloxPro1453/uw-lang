// Glossary (glossary.toml) parsing/writing + in-text matching/apply (mirrors tr.rs).

import type { Glossary, GlossaryTerm } from "./types";

export function defaultGlossary(): Glossary {
  return { version: 1, terms: [] };
}

function parseTomlString(raw: string): string {
  const t = raw.trim();
  if (t.length < 2 || !t.startsWith('"') || !t.endsWith('"')) {
    throw new Error(`expected a quoted string: ${raw}`);
  }
  const inner = t.slice(1, -1);
  let out = "";
  for (let i = 0; i < inner.length; i++) {
    const c = inner[i];
    if (c === "\\") {
      const n = inner[++i];
      if (n === "n") out += "\n";
      else if (n === "t") out += "\t";
      else if (n === "r") out += "\r";
      else if (n === '"') out += '"';
      else if (n === "\\") out += "\\";
      else if (n !== undefined) out += "\\" + n;
    } else {
      out += c;
    }
  }
  return out;
}

function stripTomlComment(rest: string): string {
  let inStr = false;
  let esc = false;
  for (let i = 0; i < rest.length; i++) {
    const c = rest[i];
    if (inStr) {
      if (esc) esc = false;
      else if (c === "\\") esc = true;
      else if (c === '"') inStr = false;
    } else if (c === '"') {
      inStr = true;
    } else if (c === "#") {
      return rest.slice(0, i).trim();
    }
  }
  return rest.trim();
}

function parseTomlArray(raw: string): string[] {
  const t = raw.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) throw new Error(`expected an array: ${raw}`);
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  const out: string[] = [];
  let start = 0;
  let inStr = false;
  let esc = false;
  for (let i = 0; i < inner.length; i++) {
    const c = inner[i];
    if (inStr) {
      if (esc) esc = false;
      else if (c === "\\") esc = true;
      else if (c === '"') inStr = false;
    } else if (c === '"') inStr = true;
    else if (c === ",") {
      out.push(parseTomlString(inner.slice(start, i)));
      start = i + 1;
    }
  }
  out.push(parseTomlString(inner.slice(start)));
  return out;
}

export function parseGlossaryToml(text: string): Glossary {
  const glossary: Glossary = defaultGlossary();
  let current: GlossaryTerm | null = null;
  const flush = () => {
    if (current) glossary.terms.push(current);
    current = null;
  };
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    if (line === "[[term]]") {
      flush();
      current = {
        id: "",
        source: "",
        language: "",
        translation: "",
        match: "word",
        case_sensitive: false,
        forbidden: [],
        do_not_translate: false,
        note: "",
      };
      continue;
    }
    const eq = line.indexOf("=");
    if (eq < 0) throw new Error(`invalid glossary line: ${line}`);
    const k = line.slice(0, eq).trim();
    const v = stripTomlComment(line.slice(eq + 1));
    if (current) {
      const term = current as GlossaryTerm;
      switch (k) {
        case "id": term.id = parseTomlString(v); break;
        case "source": term.source = parseTomlString(v); break;
        case "language": term.language = parseTomlString(v); break;
        case "translation": term.translation = parseTomlString(v); break;
        case "match": term.match = parseTomlString(v) === "substring" ? "substring" : "word"; break;
        case "case_sensitive": term.case_sensitive = v === "true"; break;
        case "forbidden": term.forbidden = parseTomlArray(v); break;
        case "do_not_translate": term.do_not_translate = v === "true"; break;
        case "note": term.note = parseTomlString(v); break;
        default: break;
      }
    } else if (k === "version") {
      glossary.version = parseInt(v, 10) || 1;
    }
  }
  flush();
  return glossary;
}

function tomlQuote(s: string): string {
  let out = '"';
  for (const c of s) {
    if (c === '"') out += '\\"';
    else if (c === "\\") out += "\\\\";
    else if (c === "\n") out += "\\n";
    else if (c === "\r") out += "\\r";
    else if (c === "\t") out += "\\t";
    else out += c;
  }
  return out + '"';
}

export function writeGlossaryToml(glossary: Glossary): string {
  let out = `version = ${glossary.version}\n`;
  for (const term of glossary.terms) {
    out += "\n[[term]]\n";
    out += `id = ${tomlQuote(term.id)}\n`;
    out += `source = ${tomlQuote(term.source)}\n`;
    out += `language = ${tomlQuote(term.language)}\n`;
    out += `translation = ${tomlQuote(term.translation)}\n`;
    out += `match = ${tomlQuote(term.match)}\n`;
    out += `case_sensitive = ${term.case_sensitive}\n`;
    out += `forbidden = [${term.forbidden.map(tomlQuote).join(", ")}]\n`;
    out += `do_not_translate = ${term.do_not_translate}\n`;
    out += `note = ${tomlQuote(term.note)}\n`;
  }
  return out;
}

function isWord(c: string): boolean {
  return /[\p{L}\p{N}_]/u.test(c);
}

export function termMatches(source: string, term: GlossaryTerm, needleOverride?: string): boolean {
  const needleRaw = needleOverride ?? term.source;
  if (!needleRaw) return false;
  const hay = term.case_sensitive ? source : source.toLocaleLowerCase("tr");
  const needle = term.case_sensitive ? needleRaw : needleRaw.toLocaleLowerCase("tr");
  if (term.match === "substring") return hay.includes(needle);
  let from = 0;
  while (from <= hay.length) {
    const at = hay.indexOf(needle, from);
    if (at < 0) return false;
    const before = at > 0 ? hay[at - 1] : "";
    const afterIdx = at + needle.length;
    const after = afterIdx < hay.length ? hay[afterIdx] : "";
    if ((!before || !isWord(before)) && (!after || !isWord(after))) return true;
    from = at + Math.max(1, needle.length);
  }
  return false;
}

export function termsMatching(source: string, glossary: Glossary, lang: string): GlossaryTerm[] {
  return glossary.terms.filter((t) => t.language === lang && termMatches(source, t));
}

export function textContains(hay: string, needle: string, caseSensitive: boolean): boolean {
  if (!needle) return false;
  if (caseSensitive) return hay.includes(needle);
  return hay.toLocaleLowerCase("tr").includes(needle.toLocaleLowerCase("tr"));
}

function replaceCaseInsensitive(hay: string, needle: string, replacement: string): string {
  if (!needle) return hay;
  const lowerHay = hay.toLocaleLowerCase("tr");
  const lowerNeedle = needle.toLocaleLowerCase("tr");
  let out = "";
  let byteStart = 0;
  let searchFrom = 0;
  while (searchFrom <= lowerHay.length) {
    const at = lowerHay.indexOf(lowerNeedle, searchFrom);
    if (at < 0) break;
    out += hay.slice(byteStart, at) + replacement;
    byteStart = at + lowerNeedle.length;
    searchFrom = at + lowerNeedle.length;
  }
  return out + hay.slice(byteStart);
}

export function applyGlossaryText(source: string, glossary: Glossary, lang: string): string {
  const terms = glossary.terms
    .filter((t) => t.language === lang && !t.do_not_translate && t.translation)
    .slice()
    .sort((a, b) => b.source.length - a.source.length);
  let out = source;
  for (const term of terms) {
    if (term.match === "substring") {
      out = term.case_sensitive
        ? out.split(term.source).join(term.translation)
        : replaceCaseInsensitive(out, term.source, term.translation);
    } else {
      let result = "";
      let rest = out;
      while (rest.length > 0) {
        const hay = term.case_sensitive ? rest : rest.toLocaleLowerCase("tr");
        const needle = term.case_sensitive ? term.source : term.source.toLocaleLowerCase("tr");
        const at = hay.indexOf(needle);
        if (at < 0) {
          result += rest;
          break;
        }
        const before = at > 0 ? rest[at - 1] : "";
        const after = at + term.source.length < rest.length ? rest[at + term.source.length] : "";
        if ((!before || !isWord(before)) && (!after || !isWord(after))) {
          result += rest.slice(0, at) + term.translation;
          rest = rest.slice(at + term.source.length);
        } else {
          result += rest.slice(0, at + 1);
          rest = rest.slice(at + 1);
        }
      }
      out = result;
    }
  }
  return out;
}

export function newTerm(lang: string, source = "", translation = ""): GlossaryTerm {
  return {
    id: `terim-${Date.now().toString(36)}`,
    source,
    language: lang,
    translation,
    match: "word",
    case_sensitive: false,
    forbidden: [],
    do_not_translate: false,
    note: "",
  };
}
