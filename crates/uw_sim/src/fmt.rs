//! Warband string register formatting (`@Hello {reg0} {s1}`).
//!
//! Strips the quick-string prefix `@` when present and interpolates `{regN}`
//! (signed decimal) and `{sN}` (string register contents).

/// Expands Warband string register placeholders `{regN}` and `{sN}`.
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
                    let val = regs.get(num).copied().unwrap_or(0);
                    out.push_str(&val.to_string());
                    i += rel_end + 2;
                    continue;
                }
                if let Some(num) = token.strip_prefix('s').and_then(|s| s.parse::<usize>().ok()) {
                    if let Some(s) = strings.get(num) {
                        out.push_str(s);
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
