//! Warband string register formatting (`@Hello {reg0} {s1}`).
//!
//! Strips the quick-string prefix `@` when present and interpolates `{regN}`
//! (signed decimal) and `{sN}` (string register contents).

/// Expands Warband string register placeholders `{regN}` and `{sN}`.
///
/// An out-of-range placeholder (`{reg999}` past the register file, `{s128}`
/// past the string registers) expands to its own literal text — visibly wrong
/// in the output instead of silently `0`/empty, and the same policy in both
/// branches (the old code printed `0` for a bad `{regN}` but nothing for a
/// bad `{sN}`).
pub fn format_string(template: &str, regs: &[i64], strings: &[String]) -> String {
    let raw = template.strip_prefix('@').unwrap_or(template);
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(rel_end) = raw[i + 1..].find('}') {
                let token = &raw[i + 1..i + 1 + rel_end];
                if let Some(num) = token.strip_prefix("reg").and_then(|s| s.parse::<usize>().ok()) {
                    match regs.get(num) {
                        Some(val) => out.push_str(&val.to_string()),
                        None => out.push_str(&raw[i..i + rel_end + 2]),
                    }
                    i += rel_end + 2;
                    continue;
                }
                if let Some(num) = token.strip_prefix('s').and_then(|s| s.parse::<usize>().ok()) {
                    match strings.get(num) {
                        Some(s) => out.push_str(s),
                        None => out.push_str(&raw[i..i + rel_end + 2]),
                    }
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
