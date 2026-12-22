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
        if bytes[i] == b'{'
            && let Some(rel_end) = closing_brace(&raw[i + 1..])
        {
            let token = &raw[i + 1..i + 1 + rel_end];
            // `{!}` only tells translators to leave the text alone; the game does not show it.
            if token == "!" {
                i += rel_end + 2;
                continue;
            }
            // `{reg3?several:one}` / `{s1?with:without}`: the first text when the register holds something.
            if let Some((name, texts)) = token.split_once('?')
                && let Some(holds) = register_holds(name, regs, strings)
            {
                let (yes, no) = split_choice(texts);
                out.push_str(&format_string(if holds { yes } else { no }, regs, strings));
                i += rel_end + 2;
                continue;
            }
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
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// The place of the brace that closes a placeholder, over the braces inside it.
fn closing_brace(text: &str) -> Option<usize> {
    let mut open = 0;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => open += 1,
            b'}' if open == 0 => return Some(at),
            b'}' => open -= 1,
            _ => {}
        }
    }
    None
}

fn register_holds(name: &str, regs: &[i64], strings: &[String]) -> Option<bool> {
    if let Some(n) = name.strip_prefix("reg").and_then(|n| n.parse::<usize>().ok()) {
        return regs.get(n).map(|value| *value != 0);
    }
    let n = name.strip_prefix('s')?.parse::<usize>().ok()?;
    strings.get(n).map(|text| !text.is_empty())
}

/// `yes:no`, split at the colon that is not inside a placeholder.
fn split_choice(text: &str) -> (&str, &str) {
    let mut open = 0;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => open += 1,
            b'}' => open -= 1,
            b':' if open == 0 => return (&text[..at], &text[at + 1..]),
            _ => {}
        }
    }
    (text, "")
}
