//! What happens on the map at its own time, `every 3 hours { … }` and `on party_encounter { … }`, without the
//! number the kit counts it by. [`Moments`] knows which of Native's a block is: the one that says the same,
//! or, once it was changed, the one that stood in its place. A block that is none of them is a new one.

use std::collections::HashMap;
use std::path::Path;

use super::talk::{sum, Piece};

/// Where Native's own are kept: their kind, their number and the sum of what they say.
const KEPT: &str = ".uw/native.moments";

/// `(kind, number, sum)` of each of Native's, in the order of the file they were written to.
pub struct Moments(Vec<(String, usize, String)>);

/// `simple_trigger 3 every 2 hours {` -> `every 2 hours {`, with the line to keep of it.
pub fn fold(text: &str) -> Option<(String, String)> {
    let (kind, rest) = text.split_once(' ')?;
    let (number, rest) = rest.split_once(' ')?;
    let number: usize = number.parse().ok()?;
    (is_moment(rest) && matches!(kind, "simple_trigger" | "trigger")).then(|| (rest.to_owned(), format!("{kind} {number} {}\n", said(rest))))
}

pub fn is_moment(text: &str) -> bool {
    matches!(text.split_whitespace().next(), Some("every" | "on"))
}

pub fn write_kept(dir: &Path, kept: &str) -> Result<(), String> {
    super::write_file(&dir.join(KEPT), &format!("# Written by `uw new`: the numbers the game counts its map events by.\n{kept}"))
}

/// The sum of a block; comments and empty lines do not count.
fn said(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("//")).collect();
    sum(&lines.join("\n"))
}

/// Only the kit's longer kind of trigger has these.
fn is_long(text: &str) -> bool {
    let head = text.split(" when ").next().unwrap_or(text).split('{').next().unwrap_or("");
    head.split_whitespace().any(|word| matches!(word, "delay" | "once" | "rearm"))
}

impl Moments {
    pub fn open(dir: &Path) -> Moments {
        Moments::of(&std::fs::read_to_string(dir.join(KEPT)).unwrap_or_default())
    }

    fn of(text: &str) -> Moments {
        Moments(
            text.lines()
                .filter_map(|line| {
                    let mut words = line.split(' ');
                    let (kind, number, sum) = (words.next()?, words.next()?, words.next()?);
                    Some((kind.to_owned(), number.parse().ok()?, sum.to_owned()))
                })
                .collect(),
        )
    }

    /// Gives the blocks of a project that have none their kind and number.
    pub fn number(&self, pieces: &mut [&mut Piece]) {
        let mut own: Vec<Option<usize>> = Vec::new();
        let mut by_sum: HashMap<&str, Vec<usize>> = HashMap::new();
        for (n, (.., sum)) in self.0.iter().enumerate().rev() {
            by_sum.entry(sum).or_default().push(n);
        }
        for piece in pieces.iter() {
            own.push(by_sum.get_mut(said(&piece.text).as_str()).and_then(Vec::pop));
        }
        let mut free: Vec<bool> = vec![true; self.0.len()];
        own.iter().flatten().for_each(|n| free[*n] = false);
        let head = |text: &str| text.lines().next().unwrap_or("").to_owned();
        // a changed one stands after the same one as before
        for at in 0..pieces.len() {
            if own[at].is_some() {
                continue;
            }
            let after = own[..at].iter().rev().find_map(|n| *n).map_or(0, |n| n + 1);
            let before = own[at..].iter().find_map(|n| *n).filter(|n| *n >= after).unwrap_or(self.0.len());
            let fits = |n: &usize| free[*n] && (!is_long(&pieces[at].text) || self.0[*n].0 == "trigger");
            let places: Vec<usize> = (after..before).filter(fits).collect();
            // as many blocks as places: each is its place's. More: the new ones are the last of them
            let Some(place) = places.first().copied() else { continue };
            free[place] = false;
            own[at] = Some(place);
        }
        let mut next: HashMap<&str, usize> = HashMap::new();
        for (kind, number, _) in &self.0 {
            let next = next.entry(kind).or_default();
            *next = (*next).max(number + 1);
        }
        for (piece, own) in pieces.iter_mut().zip(own) {
            let (kind, number) = match own {
                Some(n) => (self.0[n].0.as_str(), self.0[n].1),
                None => {
                    let kind = if is_long(&piece.text) { "trigger" } else { "simple_trigger" };
                    let next = next.entry(kind).or_default();
                    *next += 1;
                    (kind, *next - 1)
                }
            };
            debug_assert!(!head(&piece.text).is_empty());
            piece.text = format!("{kind} {number} {}", piece.text.trim_start());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_natives_by_what_it_says_or_where_it_stands() {
        let native = ["simple_trigger 0 on battle {\n}\n", "simple_trigger 1 every 1 hour {\n    a = 1\n}\n", "simple_trigger 2 every 1 hour {\n    b = 1\n}\n", "trigger 0 every 1 hour once {\n}\n"];
        let kept: String = native.iter().map(|text| fold(text).expect("a moment").1).collect();
        let numbers = |texts: &[&str]| {
            let mut pieces: Vec<Piece> = texts.iter().map(|text| Piece::new(1, (*text).to_owned())).collect();
            Moments::of(&kept).number(&mut pieces.iter_mut().collect::<Vec<_>>());
            pieces.iter().map(|piece| piece.text.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>()
        };
        let (battle, a, b, once) = ("on battle {\n}\n", "every 1 hour {\n    a = 1 \n}\n", "every 1 hour {\n\n    b = 1\n}\n", "every 1 hour once {\n}\n");
        assert_eq!(numbers(&[battle, a, b, once]), ["simple_trigger 0", "simple_trigger 1", "simple_trigger 2", "trigger 0"]);
        // moved
        assert_eq!(numbers(&[b, a]), ["simple_trigger 2", "simple_trigger 1"]);
        // changed
        assert_eq!(numbers(&[battle, "every 2 hours {\n    a = 1\n}\n", b, once])[1], "simple_trigger 1");
        // added, of either kind
        assert_eq!(numbers(&[battle, a, "every 9 hours {\n}\n", b, once, "every 9 hours rearm 2 {\n}\n"])[2..], ["simple_trigger 3", "simple_trigger 2", "trigger 0", "trigger 1"]);
    }
}
