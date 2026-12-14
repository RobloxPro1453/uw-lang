// Shared quoting/escaping helpers for UW and Warband kit text literals.

/** Escapes a plain string into a double-quoted UW / kit string literal. */
export function quoteKitText(value: string): string {
  const normalized = value.replace(/\r\n|\r/g, "\n");
  const escaped = normalized
    .replace(/\\/g, "\\\\")
    .replace(/"/g, '\\"')
    .replace(/\n/g, "\\n")
    .replace(/\t/g, "\\t");
  return `"${escaped}"`;
}

/** Single-pass unquote for a double-quoted UW / kit string literal.
 *  Chained replaces would misread "\\n" (escaped backslash + n) as newline.
 *  Non-quoted text is returned trimmed as-is. */
export function unquoteKitText(text: string): string {
  const t = text.trim();
  if (t.length < 2 || !t.startsWith('"') || !t.endsWith('"')) return t;
  const inner = t.slice(1, -1);
  let out = "";
  for (let i = 0; i < inner.length; i += 1) {
    const c = inner[i];
    if (c === "\\" && i + 1 < inner.length) {
      const next = inner[i + 1] as string;
      out += next === "n" ? "\n" : next === "r" ? "\r" : next === "t" ? "\t" : next;
      i += 1;
    } else {
      out += c;
    }
  }
  return out;
}

/** Quotes text as a `.uw` string literal matching backend `write_str` escapes. */
export function escapeUwLiteral(text: string): string {
  const normalized = text.replace(/\r\n|\r/g, "\n");
  return `"${normalized.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n")}"`;
}
