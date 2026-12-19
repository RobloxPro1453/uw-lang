// Quality checks TR001...TR015 (mirrors tr.rs).

import type { Counts, Finding, Glossary, TextCheckOptions, Unit } from "./types";
import { termMatches, termsMatching, textContains } from "./glossary";

export interface PlaceholderResult {
  ok: boolean;
  tokens: string[];
}

export function placeholders(text: string): PlaceholderResult {
  const tokens: string[] = [];
  let depth = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "{") {
      depth += 1;
      if (depth === 1) {
        const end = text.indexOf("}", i + 1);
        if (end >= 0) tokens.push(text.slice(i, end + 1));
      }
    } else if (c === "}") {
      depth -= 1;
      if (depth < 0) return { ok: false, tokens };
    } else if (c === "%") {
      const next = text[i + 1];
      if (next === undefined) return { ok: false, tokens };
      if (next === "%") {
        i += 1;
        continue;
      }
      let len = 0;
      let valid = false;
      for (let j = i + 1; j < text.length; j++) {
        const ch = text[j];
        if (/[0-9.\-+ #]/.test(ch)) len += 1;
        else if (/[sdifuxXc]/.test(ch)) {
          len += 1;
          valid = true;
          break;
        } else break;
      }
      if (!valid) return { ok: false, tokens };
      tokens.push(text.slice(i, i + 1 + len));
      i += len;
    }
  }
  if (depth !== 0) return { ok: false, tokens };
  tokens.sort();
  return { ok: true, tokens };
}

function leadingWs(s: string): string {
  const m = /^\s*/u.exec(s);
  return m ? m[0] : "";
}

function trailingWs(s: string): string {
  const m = /\s*$/u.exec(s);
  return m ? m[0] : "";
}

export function defaultCheckOptions(): TextCheckOptions {
  return { includeInfo: true, includeTr012: false, codes: null };
}

export function checkUnit(unit: Unit, glossary: Glossary, lang: string, options: TextCheckOptions): Finding[] {
  const out: Finding[] = [];
  const source = unit.source ?? "";
  const target = unit.target ?? "";
  const allow = (code: string, sev: Finding["severity"]) => {
    if (options.codes && !options.codes.has(code)) return false;
    if (sev === "info" && !options.includeInfo) return false;
    if (code === "TR012" && !options.includeTr012) return false;
    return true;
  };
  const push = (code: string, sev: Finding["severity"], message: string, help?: string) => {
    if (!allow(code, sev)) return;
    out.push({ code, severity: sev, file: unit.file, line: unit.line ?? 0, key: unit.key, message, help: help ?? null });
  };
  if (source && target && unit.state !== "disabled") {
    const a = placeholders(source);
    const b = placeholders(target);
    if (a.ok && b.ok) {
      if (JSON.stringify(a.tokens) !== JSON.stringify(b.tokens)) {
        push("TR001", "error", `placeholder set differs: source ${JSON.stringify(a.tokens)}, target ${JSON.stringify(b.tokens)}`, "keep {…} and %s/%d placeholders identical");
      }
    } else {
      push("TR002", "error", "unbalanced braces or invalid percent token", "check { } pairs and %s/%d/%.2f tokens");
    }
    if (target === source) {
      const exempt = glossary.terms.some((t) => t.language === lang && t.do_not_translate && termMatches(source, t));
      if (!exempt) push("TR004", "warning", "target equals source (untranslated copy?)", "translate or exempt it with glossary do_not_translate");
    }
    if (leadingWs(source) !== leadingWs(target) || trailingWs(source) !== trailingWs(target)) {
      push("TR011", "info", "leading/trailing whitespace differs from source");
    }
  }
  if (unit.state === "untranslated") push("TR003", "info", "missing translation (source is not empty)");
  if (unit.state !== "disabled" && target) {
    for (const term of glossary.terms.filter((t) => t.language === lang && t.source)) {
      if (!termMatches(source, term)) continue;
      if (term.do_not_translate) {
        if (!textContains(target, term.source, term.case_sensitive)) {
          push("TR005", "warning", `glossary term \`${term.source}\` should stay untranslated`, term.note || undefined);
        }
        continue;
      }
      if (term.translation && !textContains(target, term.translation, term.case_sensitive)) {
        push("TR005", "warning", `glossary term \`${term.source}\` -> \`${term.translation}\` is not applied`, term.note || undefined);
      }
      for (const bad of term.forbidden) {
        if (textContains(target, bad, term.case_sensitive)) {
          push("TR005", "warning", `forbidden glossary form \`${bad}\` is present`, term.note || undefined);
        }
      }
    }
  }
  if (unit.outdated) push("TR013", "info", "source changed since baseline (outdated)", "compare with the new source; baseline after review");
  else if (unit.source && !unit.baseline && unit.state !== "n/a") push("TR014", "info", "no baseline: source could not be verified", "run baseline (Kaynağı temel al)");
  if (unit.warnings.includes("TR015")) push("TR015", "info", "CSV text differs but .uw name_<code> line wins at build", "edit the record name in .uw instead");
  if ((options.includeTr012 || options.codes?.has("TR012")) && /[\u0000-\u0008\u000b\u000c\u000e-\u001f]/.test(target)) {
    push("TR012", "warning", "control character in target");
  }
  return out;
}

/** Pure info codes are shown as statuses (missing/outdated/no baseline), not as "warned". */
export function hasActionableWarning(unit: Unit): boolean {
  return unit.warnings.some((w) => w !== "TR003" && w !== "TR013" && w !== "TR014");
}

export function computeCounts(units: Unit[]): Counts {
  const c: Counts = {
    total: units.length,
    translated: 0,
    reviewed: 0,
    missing: 0,
    outdated: 0,
    disabled: 0,
    orphan: 0,
    na: 0,
    warnings: 0,
    percent: 0,
  };
  for (const u of units) {
    if (u.state === "translated") c.translated += 1;
    else if (u.state === "reviewed") {
      c.reviewed += 1;
      c.translated += 1;
    } else if (u.state === "untranslated") c.missing += 1;
    else if (u.state === "disabled") c.disabled += 1;
    else if (u.state === "n/a") c.na += 1;
    if (u.outdated) c.outdated += 1;
    if (u.warnings.includes("TR007")) c.orphan += 1;
    if (hasActionableWarning(u)) c.warnings += 1;
  }
  const eligible = Math.max(0, c.total - c.na - c.disabled);
  c.percent = eligible === 0 ? 0 : Math.round(((c.translated * 100) / eligible) * 10) / 10;
  return c;
}

export function sumCounts(list: Counts[]): Counts {
  const c: Counts = {
    total: 0, translated: 0, reviewed: 0, missing: 0, outdated: 0, disabled: 0, orphan: 0, na: 0, warnings: 0, percent: 0,
  };
  for (const x of list) {
    c.total += x.total;
    c.translated += x.translated;
    c.reviewed += x.reviewed;
    c.missing += x.missing;
    c.outdated += x.outdated;
    c.disabled += x.disabled;
    c.orphan += x.orphan;
    c.na += x.na;
    c.warnings += x.warnings;
  }
  const eligible = Math.max(0, c.total - c.na - c.disabled);
  c.percent = eligible === 0 ? 0 : Math.round(((c.translated * 100) / eligible) * 10) / 10;
  return c;
}

export { termsMatching };
