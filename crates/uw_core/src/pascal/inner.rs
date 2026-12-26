//! A procedure inside another: it may use and change the variables of the one around it.
//!
//! ```text
//! procedure Feast(guests: integer);
//! var bill: integer;
//!   procedure Course(price: integer);
//!   begin
//!     bill := bill + price * guests;
//!   end;
//! begin
//!   Course(5); Course(8);
//! end;
//! ```
//!
//! The game knows no such thing, so before anything else reads the file `Course` becomes a procedure of its own,
//! `FeastCourse(price: integer; var bill, guests: integer)`, and each call hands it what it uses. The first line of the
//! outer one and its variables then stand right before its `begin`; every line of code stays where it is.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::cards::{is, past_end, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::token::{camel, snake, Error};

struct Local {
    name: String,
    kind: Option<String>,
}

struct Proc {
    parent: Option<usize>,
    /// as it is written
    name: String,
    /// what it is called when it stands alone
    alone: String,
    /// the piece it begins with, and its name's
    from: usize,
    named: usize,
    /// what it takes, and how many of these cannot be left out
    takes: usize,
    needs: usize,
    /// what it takes and its variables
    locals: Vec<Local>,
    /// the pieces of its first line and its variables, without the procedures between them
    head: Vec<Range<usize>>,
    /// what its variables begin with
    first: Vec<Range<usize>>,
    begin: usize,
    end: usize,
    inside: bool,
}

fn low(piece: Option<&Piece>) -> String {
    piece.and_then(word).unwrap_or_default().to_ascii_lowercase()
}

fn is_procedure(piece: Option<&Piece>) -> bool {
    matches!(low(piece).as_str(), "procedure" | "function")
}

/// The next `;` outside of brackets, or the bracket that closes.
fn stop(pieces: &[Piece], from: usize) -> Option<usize> {
    let mut depth = 0;
    (from..pieces.len()).find(|n| {
        let piece = pieces.get(*n);
        depth += i32::from(is(piece, "(") || is(piece, "["));
        if depth == 0 && (is(piece, ";") || is(piece, ")")) {
            return true;
        }
        depth -= i32::from(is(piece, ")") || is(piece, "]"));
        false
    })
}

/// `a, b: integer := 5` from `n` up to `end`; `true` when it has a value.
fn told(pieces: &[Piece], mut n: usize, end: usize, out: &mut Vec<Local>) -> bool {
    if matches!(low(pieces.get(n)).as_str(), "var" | "out" | "const") && pieces.get(n + 1).and_then(word).is_some() {
        n += 1;
    }
    let first = out.len();
    while n < end {
        let Some(name) = pieces.get(n).and_then(word) else { break };
        out.push(Local { name: snake(name), kind: None });
        n += 1;
        if !is(pieces.get(n), ",") {
            break;
        }
        n += 1;
    }
    if is(pieces.get(n), ":") {
        let kind = pieces.get(n + 1).and_then(word).map(str::to_owned);
        out[first..].iter_mut().for_each(|local| local.kind.clone_from(&kind));
    }
    (n..end).any(|n| is(pieces.get(n), ":=") || is(pieces.get(n), "="))
}

/// The procedure at `from` with all that stand in it; the piece behind it. `None`: it is not whole, which the reader says.
fn read(pieces: &[Piece], from: usize, parent: Option<usize>, out: &mut Vec<Proc>) -> Option<usize> {
    let kind = from + usize::from(low(pieces.get(from)) == "extend");
    let name = pieces.get(kind + 1).and_then(word).filter(|_| is_procedure(pieces.get(kind)))?.to_owned();
    let alone = parent.map_or(String::new(), |parent| out[parent].alone.clone()) + &camel(&snake(&name), true);
    let mut one = Proc { parent, name: snake(&name), alone, from, named: kind + 1, takes: 0, needs: 0, locals: Vec::new(), head: Vec::new(), first: Vec::new(), begin: 0, end: 0, inside: false };
    let mut n = kind + 2;
    if is(pieces.get(n), "(") {
        n += 1;
        while !is(pieces.get(n), ")") {
            let end = stop(pieces, n)?;
            let before = one.locals.len();
            let left_out = told(pieces, n, end, &mut one.locals);
            one.needs += if left_out { 0 } else { one.locals.len() - before };
            n = if is(pieces.get(end), ";") { end + 1 } else { end };
        }
        one.takes = one.locals.len();
    }
    n = stop(pieces, if is(pieces.get(n), ")") { n + 1 } else { n }).filter(|n| is(pieces.get(*n), ";"))? + 1;
    one.head.push(from..n);
    let me = out.len();
    out.push(one);
    loop {
        match low(pieces.get(n)).as_str() {
            "begin" => break,
            "procedure" | "function" => {
                n = read(pieces, n, Some(me), out)?;
                out[me].inside = true;
            }
            "var" => {
                let first = n;
                n += 1;
                while !matches!(low(pieces.get(n)).as_str(), "begin" | "var") && !is_procedure(pieces.get(n)) {
                    let end = stop(pieces, n).filter(|n| is(pieces.get(*n), ";"))?;
                    if told(pieces, n, end, &mut out[me].locals) {
                        let from = (n..end).find(|n| is(pieces.get(*n), ":=") || is(pieces.get(*n), "=")).unwrap_or(end);
                        out[me].first.push(from + 1..end);
                    }
                    n = end + 1;
                }
                out[me].head.push(first..n);
            }
            _ => return None,
        }
    }
    out[me].begin = n;
    let end = past_end(pieces, n)?;
    out[me].end = end;
    Some(end + usize::from(is(pieces.get(end), ";")))
}

/// A name in the code of a procedure.
struct Spot {
    at: Range<usize>,
    /// what stands between the brackets behind it: where it ends, and with how many values
    given: Option<(usize, usize)>,
    name: String,
    /// it is given a value
    set: bool,
}

fn spots(text: &str, pieces: &[Piece], from: usize, to: usize, shift: usize, out: &mut Vec<Spot>) {
    let mut depth = 0;
    for n in from..to {
        let piece = pieces.get(n);
        depth += i32::from(is(piece, "(")) - i32::from(is(piece, ")"));
        let Some(piece) = piece else { break };
        let at = piece.at.start + shift..piece.at.end + shift;
        if text[piece.at.clone()].starts_with(['\'', '"']) {
            // `'{bill} denars'`
            for (open, _) in text[piece.at.clone()].match_indices('{') {
                let start = piece.at.start + open + 1;
                let inside = &text[start..piece.at.end];
                let inside = &inside[..inside.find(['{', '}', '?']).unwrap_or(0)];
                let pieces = super::cards::pieces(inside, 0, 1);
                spots(inside, &pieces, 0, pieces.len(), start + shift, out);
            }
            continue;
        }
        let Some(name) = word(piece) else { continue };
        let next = pieces.get(n + 1);
        // a word of something else, or the name of a value that is given: `Pay(much := 5)`
        if n > 0 && is(pieces.get(n - 1), ".") || depth > 0 && is(next, ":=") {
            continue;
        }
        let given = if is(next, "(") {
            let mut values = 0;
            let mut end = n + 2;
            while !is(pieces.get(end), ")") && end < to {
                values += 1;
                let mut open = 0;
                while let Some(piece) = pieces.get(end).filter(|piece| open > 0 || !is(Some(piece), ",") && !is(Some(piece), ")")) {
                    open += i32::from(is(Some(piece), "(") || is(Some(piece), "[")) - i32::from(is(Some(piece), ")") || is(Some(piece), "]"));
                    end += 1;
                }
                end += usize::from(is(pieces.get(end), ","));
            }
            pieces.get(end).map(|close| (close.at.start + shift, values))
        } else {
            None
        };
        out.push(Spot { at, given, name: snake(name), set: is(next, ":=") });
    }
}

/// The names a text of code uses, in what its texts show too.
pub(super) fn names_in(text: &str, pieces: &[Piece], out: &mut Vec<String>) {
    let mut all = Vec::new();
    spots(text, pieces, 0, pieces.len(), 0, &mut all);
    out.extend(all.into_iter().map(|spot| spot.name));
}

/// The text with another name for this one, in what its texts show too; its lines stay.
pub(super) fn renamed(text: &str, name: &str, new: &str) -> String {
    let mut all = Vec::new();
    let pieces = super::cards::pieces(text, 0, 1);
    spots(text, &pieces, 0, pieces.len(), 0, &mut all);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for spot in all.into_iter().filter(|spot| spot.name == name) {
        out.push_str(&text[at..spot.at.start]);
        out.push_str(new);
        at = spot.at.end;
    }
    out + &text[at..]
}

/// What each inner procedure uses of those around it: whose it is, and its name.
type Uses = BTreeMap<String, BTreeSet<(String, String)>>;

#[derive(Debug, Clone, Default)]
pub struct Inner {
    files: BTreeMap<PathBuf, Uses>,
    /// A text is read with some of its lines left out: what they used is still handed over, since the callers do so.
    pub keep: bool,
}

impl Knows for Inner {
    /// Nothing another file has to know.
    fn told_by(&self, _: &Path) -> Vec<Said> {
        Vec::new()
    }
}

pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    if !front.inner.keep {
        let uses = alone(&laid.text, &Uses::new()).uses;
        match uses.is_empty() {
            true => drop(front.inner.files.remove(reading.file)),
            false => drop(front.inner.files.insert(reading.file.to_owned(), uses)),
        }
    }
    Ok(())
}

pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let none = Uses::new();
    let Alone { text, wrong, .. } = alone(&laid.text, front.inner.files.get(file).unwrap_or(&none));
    laid.text = text.unwrap_or_else(|| std::mem::take(&mut laid.text));
    wrong.map_or(Ok(()), |error| Err(error.into()))
}

#[derive(Debug, Default, PartialEq)]
struct Alone {
    /// `None` when it has no inner one
    text: Option<String>,
    uses: Uses,
    /// the first mistake
    wrong: Option<Error>,
}

/// Every inner procedure on its own; `known`: what they use beside what the text says.
fn alone(text: &str, known: &Uses) -> Alone {
    // an inner one stands behind white space, or right behind the first line of another
    if text.lines().filter(|line| ["procedure", "function", "extend"].iter().any(|kind| line.trim_start().get(..kind.len()).is_some_and(|word| word.eq_ignore_ascii_case(kind)))).count() < 2 {
        return Alone::default();
    }
    let pieces = pieces(text, 0, 1);
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut out = Alone::default();
    let mut n = 0;
    while n < pieces.len() {
        let first = text[..pieces[n].at.start].ends_with('\n') || pieces[n].at.start == 0;
        let begins = first && is_procedure(pieces.get(n + usize::from(low(pieces.get(n)) == "extend")));
        let mut all = Vec::new();
        match begins.then(|| read(&pieces, n, None, &mut all)).flatten() {
            Some(end) => {
                if all.len() > 1 {
                    apart(text, &pieces, &all, &mut edits, known, &mut out);
                }
                n = end;
            }
            None => n += 1,
        }
    }
    out.text = (!edits.is_empty()).then(|| written(text, 0..text.len(), edits));
    out
}

/// A part of the text with the changes made to it.
fn written(text: &str, part: Range<usize>, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(at, _)| (at.start, at.end));
    let (mut out, mut at) = (String::with_capacity(part.len() * 2), part.start);
    for (range, new) in edits {
        out.push_str(&text[at..range.start]);
        out.push_str(&new);
        at = range.end;
    }
    out + &text[at..part.end]
}

fn apart(text: &str, pieces: &[Piece], all: &[Proc], edits: &mut Vec<(Range<usize>, String)>, known: &Uses, out: &mut Alone) {
    let wrong = &mut out.wrong;
    let above = |one: usize| std::iter::successors(Some(one), |one| all[*one].parent);
    let whose = |one: usize, name: &str| above(one).find(|one| all[*one].locals.iter().any(|local| local.name == name));
    // the ones it stands in, those in them, and those in itself
    let called = |one: usize, name: &str| {
        above(one).find_map(|around| all.iter().position(|other| other.parent == Some(around) && other.name == name)).filter(|_| whose(one, name).is_none())
    };
    let code: Vec<Vec<Spot>> = all
        .iter()
        .map(|one| {
            let mut out = Vec::new();
            one.first.iter().for_each(|first| spots(text, pieces, first.start, first.end, 0, &mut out));
            spots(text, pieces, one.begin, one.end, 0, &mut out);
            out
        })
        .collect();
    let line = |at: usize| text[..at].matches('\n').count() + 1;
    // what each uses that is not its own: whose it is, and its name
    let mut uses: Vec<BTreeSet<(usize, String)>> = vec![BTreeSet::new(); all.len()];
    for (one, spots) in code.iter().enumerate() {
        uses[one].extend(spots.iter().filter_map(|spot| Some((whose(one, &spot.name).filter(|owner| *owner != one)?, spot.name.clone()))));
    }
    for (n, one) in all.iter().enumerate() {
        let known = known.get(&one.alone).into_iter().flatten();
        uses[n].extend(known.filter_map(|(owner, name)| Some((whose(n, name).filter(|other| *other != n && all[*other].alone == *owner)?, name.clone()))));
    }
    loop {
        let before: usize = uses.iter().map(BTreeSet::len).sum();
        for (one, spots) in code.iter().enumerate() {
            for spot in spots {
                let Some(other) = called(one, &spot.name) else { continue };
                for (owner, name) in uses[other].clone() {
                    if whose(one, &name) != Some(owner) {
                        let (shown, inner) = (camel(&name, false), camel(&all[other].name, true));
                        wrong.get_or_insert_with(|| Error { line: line(spot.at.start), message: format!("`{inner}` uses `{shown}` of `{}`, and here `{shown}` is another one; give this one another name", camel(&all[owner].name, true)) });
                    }
                    if owner != one {
                        uses[one].insert((owner, name));
                    }
                }
            }
        }
        if uses.iter().map(BTreeSet::len).sum::<usize>() == before {
            break;
        }
    }
    for (one, uses) in all.iter().zip(&uses).filter(|(_, uses)| !uses.is_empty()) {
        out.uses.insert(one.alone.clone(), uses.iter().map(|(owner, name)| (all[*owner].alone.clone(), name.clone())).collect());
    }
    let is_text = |kind: &str| matches!(snake(kind).as_str(), "text" | "string");
    for (n, one) in all.iter().enumerate() {
        let mut handed = Vec::new();
        for (owner, name) in &uses[n] {
            let kind = all[*owner].locals.iter().find(|local| local.name == *name).and_then(|local| local.kind.clone());
            let shown = camel(name, false);
            let of = camel(&all[*owner].name, true);
            let at = line(code[n].iter().find(|spot| spot.name == *name).map_or(pieces[one.named].at.start, |spot| spot.at.start));
            let Some(kind) = kind else {
                wrong.get_or_insert(Error { line: at, message: format!("say what `{shown}` of `{of}` is, so that a procedure inside can use it: `{shown}: integer`") });
                continue;
            };
            if snake(&kind) == "position" {
                wrong.get_or_insert(Error { line: at, message: format!("`{shown}` is a position of `{of}`, and a procedure inside it cannot use it; hand over its `x` and `y`") });
                continue;
            }
            if let (true, Some(spot)) = (is_text(&kind), code[n].iter().find(|spot| spot.set && spot.name == *name)) {
                wrong.get_or_insert(Error { line: line(spot.at.start), message: format!("`{shown}` is a text of `{of}`, and a procedure inside it can show it but not change it; let a function answer with the new one") });
            }
            handed.push(format!("{}{shown}: {kind}", if is_text(&kind) { "" } else { "var " }));
        }
        if one.parent.is_some() {
            // it begins its line, as every other procedure does
            let start = pieces[one.from].at.start;
            let blank = text[..start].len() - text[..start].trim_end_matches([' ', '\t']).len();
            edits.push((start - blank..start, String::new()));
            edits.push((pieces[one.named].at.clone(), one.alone.clone()));
            if !handed.is_empty() {
                let all = handed.join("; ");
                let open = one.named + 1;
                match is(pieces.get(open), "(") {
                    true => {
                        let mut close = open + 1;
                        while let Some(end) = stop(pieces, close).filter(|end| is(pieces.get(*end), ";")) {
                            close = end + 1;
                        }
                        let close = pieces[stop(pieces, close).unwrap_or(close)].at.start;
                        edits.push((close..close, if one.takes > 0 { format!("; {all}") } else { all }));
                    }
                    false => edits.push((pieces[one.named].at.end..pieces[one.named].at.end, format!("({all})"))),
                }
            }
        }
        for spot in &code[n] {
            let Some(other) = called(n, &spot.name) else { continue };
            edits.push((spot.at.clone(), all[other].alone.clone()));
            if uses[other].is_empty() {
                continue;
            }
            let takes = all[other].takes;
            if let Some((_, values)) = spot.given.filter(|(_, values)| *values > takes) {
                let takes = if takes == 1 { "one value".to_owned() } else { format!("{takes} values") };
                wrong.get_or_insert_with(|| Error { line: line(spot.at.start), message: format!("`{}` takes {takes}, and here {values} are given", camel(&all[other].name, true)) });
                continue;
            }
            let names = uses[other].iter().map(|(_, name)| camel(name, false));
            let whole = spot.given.map_or(0, |(_, values)| values) == all[other].takes;
            let mut more = if whole { names.collect::<Vec<_>>() } else { names.map(|name| format!("{name} := {name}")).collect() }.join(", ");
            match spot.given {
                Some((close, values)) => {
                    if values > 0 {
                        more.insert_str(0, ", ");
                    }
                    edits.push((close..close, more));
                }
                None if all[other].needs == 0 => edits.push((spot.at.end..spot.at.end, format!("({more})"))),
                None => {}
            }
        }
        if one.inside {
            // the first line and the variables go down to the `begin`
            let mut head: Vec<String> = Vec::new();
            for range in &one.head {
                let (from, to) = (pieces[range.start].at.start, pieces[range.end - 1].at.end);
                // what was changed in it goes with it, and what stands between its words is one space
                let within = |at: &Range<usize>| at.start >= from && at.end <= to;
                let mut here: Vec<_> = edits.iter().filter(|(at, _)| within(at)).cloned().collect();
                edits.retain(|(at, _)| !within(at));
                here.extend(pieces[range.clone()].windows(2).filter(|two| two[0].at.end < two[1].at.start).map(|two| (two[0].at.end..two[1].at.start, " ".to_owned())));
                head.push(written(text, from..to, here));
                edits.push((from..to, "\n".repeat(text[from..to].matches('\n').count())));
            }
            let begin = pieces[one.begin].at.start;
            let blank = text[..begin].len() - text[..begin].trim_end_matches([' ', '\t']).len();
            edits.push((begin - blank..begin, format!("{} ", head.join(" "))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inner_procedure_stands_alone_and_is_handed_what_it_uses() {
        let text = "procedure Feast(guests: integer); // big\nvar\n  bill: integer;\n\n  procedure Course(price: integer);\n  begin\n    bill := bill + price * guests;\n  end;\n\n  function Dear: boolean;\n  begin\n    Course(1);\n    result := bill > 5;\n  end;\n\nbegin\n  Course(5);\n  if Dear then message('{bill} {Dear}');\nend;\n";
        let new = alone(text, &Uses::new()).text.unwrap();
        assert_eq!(new.lines().count(), text.lines().count());
        let said: Vec<&str> = new.lines().map(str::trim_end).filter(|line| !line.trim().is_empty() && line.trim() != "// big").collect();
        assert_eq!(
            said,
            [
                "procedure FeastCourse(price: integer; var bill: integer; var guests: integer);",
                "  begin",
                "    bill := bill + price * guests;",
                "  end;",
                "function FeastDear(var bill: integer; var guests: integer): boolean;",
                "  begin",
                "    FeastCourse(1, bill, guests);",
                "    result := bill > 5;",
                "  end;",
                "procedure Feast(guests: integer); var bill: integer; begin",
                "  FeastCourse(5, bill, guests);",
                "  if FeastDear(bill, guests) then message('{bill} {FeastDear(bill, guests)}');",
                "end;",
            ]
        );
    }

    #[test]
    fn procedures_side_by_side_stay_as_they_are() {
        assert_eq!(alone("procedure A;\nvar x: integer;\nbegin\nend;\n\nprocedure B;\nbegin\n  A;\nend;\n", &Uses::new()), Alone::default());
        // one that is still being written
        assert_eq!(alone("procedure A;\n\nprocedure B;\nbegin\n  A;\nend;\n", &Uses::new()), Alone::default());
    }

    #[test]
    fn what_a_variable_begins_with_is_handed_over_too() {
        let text = "procedure A(seed: integer);\n  function Twice: integer;\n  begin\n    result := seed * 2;\n  end;\n  procedure B;\n  var copy: integer := seed; more: integer := Twice;\n  begin\n    message('{copy} {more}');\n  end;\nbegin\n  B;\nend;\n";
        let new = alone(text, &Uses::new()).text.unwrap();
        assert!(new.contains("procedure AB(var seed: integer);") && new.contains("more: integer := ATwice(seed);") && new.contains("  AB(seed);"), "{new}");
    }

    #[test]
    fn deeper_ones_and_names_that_hide_another() {
        let text = "procedure A;\nvar n: integer;\n  procedure B;\n    procedure C(k: integer := 2);\n    begin\n      n := n + k;\n    end;\n  begin\n    C; C(3);\n  end;\nbegin\n  B;\nend;\n";
        let new = alone(text, &Uses::new()).text.unwrap();
        assert!(new.contains("procedure ABC(k: integer := 2; var n: integer);"), "{new}");
        assert!(new.contains("procedure AB(var n: integer); begin\n    ABC(n := n); ABC(3, n);"), "{new}");
        // a line left out changes nothing of what it is handed
        let known = alone(text, &Uses::new()).uses;
        let less = alone(&text.replace("n := n + k;", ""), &known).text.unwrap();
        assert_eq!(less, new.replace("n := n + k;", ""));
        let hidden = "procedure A;\nvar n: integer;\n  procedure B;\n  begin\n    n := 1;\n  end;\n  procedure C(n: integer);\n  begin\n    B;\n  end;\nbegin\n  C(1);\nend;\n";
        assert!(alone(hidden, &Uses::new()).wrong.unwrap().to_string().starts_with("line 9: `B` uses `n` of `A`"));
    }
}
