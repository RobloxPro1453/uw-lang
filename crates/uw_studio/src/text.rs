//! Game-text helpers (markup, truncation) and the fuzzy search.

use crate::data::Flow;

/// A piece of game text. `markup` pieces are the `{s10}`-style game codes.
pub struct Piece {
    pub text: String,
    pub markup: bool,
}

/// `^` is a line break, `{...}` is game markup (shown grey, unchanged).
pub fn pieces(s: &str) -> Vec<Piece> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<Piece> = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if let Some(off) = chars[i + 1..].iter().position(|&x| x == '}') {
                if !cur.is_empty() {
                    out.push(Piece { text: std::mem::take(&mut cur), markup: false });
                }
                out.push(Piece { text: chars[i..=i + 1 + off].iter().collect(), markup: true });
                i += off + 2;
                continue;
            }
        }
        cur.push(if c == '^' { '\n' } else { c });
        i += 1;
    }
    if !cur.is_empty() {
        out.push(Piece { text: cur, markup: false });
    }
    out
}

/// First `max` characters (counted before `^`/markup conversion), with an ellipsis.
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// Plain one-line preview with markup kept, `^` turned into a space.
pub fn preview(s: &str, max: usize) -> String {
    truncate(&s.replace('^', " "), max)
}

pub struct Hit {
    pub idx: usize,
    pub score: i32,
}

fn subsequence(hay: &str, needle: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}

/// Fuzzy: every query word must match the id or some word of the text
/// (prefix / substring / in-order letters in the id). Best matches first.
pub fn search(flow: &Flow, query: &str, limit: usize) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits = Vec::new();
    for (i, n) in flow.nodes.iter().enumerate() {
        let id = n.id.to_lowercase();
        let text = format!("{} {}", n.text, n.text_tr.clone().unwrap_or_default()).to_lowercase();
        let tw: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let mut total = 0;
        let mut ok = true;
        for w in &words {
            let s = if id == *w {
                100
            } else if id.starts_with(w) {
                80
            } else if id.contains(w) {
                60
            } else if tw.iter().any(|t| t == w) {
                50
            } else if tw.iter().any(|t| t.starts_with(w)) {
                40
            } else if text.contains(w) {
                30
            } else if w.len() >= 3 && subsequence(&id, w) {
                10
            } else {
                0
            };
            if s == 0 {
                ok = false;
                break;
            }
            total += s;
        }
        if ok {
            if !n.stub {
                total += 3;
            }
            hits.push(Hit { idx: i, score: total });
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.idx.cmp(&b.idx)));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markup_split() {
        let p = pieces("{s10}^^You {reg0} were");
        assert!(p[0].markup && p[0].text == "{s10}");
        assert_eq!(p[1].text, "\n\nYou ");
        assert!(p[2].markup);
        assert_eq!(p[3].text, " were");
    }
    #[test]
    fn unclosed_brace_is_plain() {
        let p = pieces("a { b");
        assert_eq!(p.len(), 1);
    }
}
