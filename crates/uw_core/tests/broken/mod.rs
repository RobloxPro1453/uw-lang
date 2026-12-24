//! Texts as they are while somebody types: a word too few, a line cut off, half of another file behind it.

use std::path::Path;

/// What there is to break: every example of the guide, and the modder's files of the table of what can be written.
pub fn pieces() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guide = std::fs::read_to_string(root.join("docs/guide.md")).expect("guide");
    let mut out: Vec<String> = guide.split("```uw\n").skip(1).filter_map(|rest| Some(rest.split_once("\n```")?.0.to_owned())).collect();
    for entry in std::fs::read_dir(root.join("crates/uw_cli/tests/can_write")).into_iter().flatten().flatten() {
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            // parts, or one text would be all there is to see
            let lines: Vec<&str> = text.lines().collect();
            out.extend(lines.chunks(30).map(|part| part.join("\n")));
        }
    }
    out.sort();
    out
}

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }
}

fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in text.chars() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        match out.last_mut() {
            Some(last) if word(c) && last.ends_with(word) => last.push(c),
            _ => out.push(c.to_string()),
        }
    }
    out
}

const THROWN_IN: [&str; 34] = [
    "begin", "end", "end;", "'", "\"", "(", ")", "[", "]", "{", "}", ";", ":", ":=", ".", "..", ",", "//", "(*", "*)", "\\", "\r\n", "\u{feff}", "ş", "İ", "😀",
    "99999999999999999999", "-", "|", "&", "\t", "\0", "do", "until",
];

pub fn broken(pieces: &[String], seed: u64) -> String {
    let mut dice = Dice(seed);
    let mut all = tokens(&pieces[dice.below(pieces.len())]);
    for _ in 0..1 + dice.below(4) {
        let at = dice.below(all.len());
        match dice.below(7) {
            0 | 1 if !all.is_empty() => drop(all.remove(at)),
            2 if !all.is_empty() => all[at] = THROWN_IN[dice.below(THROWN_IN.len())].to_owned(),
            3 => all.insert(at, THROWN_IN[dice.below(THROWN_IN.len())].to_owned()),
            4 if !all.is_empty() => {
                let other = dice.below(all.len());
                all.swap(at, other);
            }
            5 => {
                // the line ends here
                let to = all[at..].iter().position(|token| token == "\n").map_or(all.len(), |n| at + n);
                all.drain(at..to);
            }
            _ => {
                let other = tokens(&pieces[dice.below(pieces.len())]);
                all.truncate(at);
                all.extend(other.into_iter().skip(at / 2));
            }
        }
    }
    let text = all.concat();
    if dice.below(10) == 0 { text.replace('\n', "\r\n") } else { text }
}
