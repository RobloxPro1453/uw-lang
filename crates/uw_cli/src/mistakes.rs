//! Every mistake of a mod at once. A build stops at the first one of a file; what is found past it is found by what
//! marks mistakes in an editor, so that both say the same.

use uw_atlas::Atlas;
use uw_decomp::records::Schema;

use std::path::Path;

/// More than that are not read by anybody.
const MOST: usize = 25;

/// `errors` (`<file>: line 4: …`) of the project, and what else is wrong in the files the modder wrote. Of what a build
/// has found the editor's eyes leave out what only follows from another mistake.
pub fn all(dir: &Path, atlas: &Atlas, schemas: &[Schema], errors: Vec<String>) -> Vec<String> {
    let errors: Vec<(String, usize, String)> = errors.into_iter().map(split).collect();
    let (found, whole) = crate::lsp::mistakes(dir, atlas, schemas, &errors);
    let found: Vec<_> = found.into_iter().map(|(file, line, message)| (file.display().to_string(), line, message)).map(|one| (split(format!("{}: line {}: {}", one.0, one.1, one.2)), one)).collect();
    // the editor's eyes see no model, only what the modder wrote
    let mut all: Vec<(String, usize, String)> = errors.iter().filter(|(file, line, _)| *line == 0 || !file.ends_with(".uw")).cloned().collect();
    // a line that is only wrong because of another file has nothing more to say
    let away: Vec<(String, usize)> = found.iter().filter(|((file, line, _), here)| (file, line) != (&here.0, &here.1)).map(|(_, here)| (here.0.clone(), here.1)).collect();
    for (one, _) in found {
        if !away.contains(&(one.0.clone(), one.1)) && !all.contains(&one) {
            all.push(one);
        }
    }
    // nothing that keeps a mod from being built may go untold
    if all.is_empty() {
        all = errors;
    }
    // what is said of no file in particular comes last
    all.sort_by(|a, b| (a.1 == 0, a).cmp(&(b.1 == 0, b)));
    let said = all.into_iter().map(|(file, line, message)| if line == 0 { message } else { format!("{file}: line {line}: {message}") }).collect();
    if !whole {
        eprintln!("  there may be more: some files were not looked at, for it took too long; put these right and ask again");
    }
    said
}

/// As many of them as a person reads, and how many more there are.
pub fn shown(errors: &[String]) -> Vec<String> {
    let mut out: Vec<String> = errors.iter().take(MOST).cloned().collect();
    if errors.len() > MOST {
        out.push(format!("and {} more", errors.len() - MOST));
    }
    out
}

/// What is no `<file>: line 4: …` has no file and stays whole. Where a card is used that is wrong in itself, the
/// place of the card counts: `g.uw: line 1: k.uw: line 6: …`.
fn split(error: String) -> (String, usize, String) {
    let parts = error.split_once(": line ").and_then(|(file, rest)| {
        let (line, message) = rest.split_once(": ")?;
        Some((file.to_owned(), line.parse().ok()?, message.to_owned()))
    });
    match parts {
        Some((_, _, inner)) if inner.split_once(": line ").is_some_and(|(file, _)| file.ends_with(".uw") && !file.contains('`')) => split(inner),
        Some(parts) => parts,
        None => (String::new(), 0, error),
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_mistake_is_where_it_was_written() {
        let of = |error: &str| split(error.to_owned());
        assert_eq!(of("m/k.uw: line 6: no"), ("m/k.uw".into(), 6, "no".into()));
        assert_eq!(of("m/g.uw: line 1: m/k.uw: line 6: no (in `post Gate`, g.uw line 1)"), ("m/k.uw".into(), 6, "no (in `post Gate`, g.uw line 1)".into()));
        assert_eq!(of("nothing is told"), (String::new(), 0, "nothing is told".into()));
    }
}
