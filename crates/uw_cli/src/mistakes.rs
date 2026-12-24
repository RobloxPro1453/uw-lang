//! Every mistake of a mod at once. A build stops at the first one of a file; what is found past it is found by what
//! marks mistakes in an editor, so that both say the same.

use uw_atlas::Atlas;
use uw_decomp::records::Schema;

use std::path::Path;

/// More than that are not read by anybody.
const MOST: usize = 25;

/// `errors` (`<file>: line 4: …`) of the project, and what else is wrong in the files the modder wrote.
pub fn all(dir: &Path, atlas: &Atlas, schemas: &[Schema], errors: Vec<String>) -> Vec<String> {
    let mut all: Vec<(String, usize, String)> = errors.into_iter().map(split).collect();
    let wrong: Vec<String> = all.iter().map(|(file, ..)| file.clone()).collect();
    let found = crate::lsp::mistakes(dir, atlas, schemas, &|file| wrong.contains(&file.display().to_string()));
    let found: Vec<_> = found.into_iter().map(|(file, line, message)| (file.display().to_string(), line, message)).map(|one| (split(format!("{}: line {}: {}", one.0, one.1, one.2)), one)).collect();
    // a line that is only wrong because of another file has nothing more to say
    let away: Vec<(String, usize)> = found.iter().filter(|((file, line, _), here)| (file, line) != (&here.0, &here.1)).map(|(_, here)| (here.0.clone(), here.1)).collect();
    for ((file, line, message), _) in found {
        if !away.contains(&(file.clone(), line)) && !all.iter().any(|(other, at, _)| *other == file && *at == line) {
            all.push((file, line, message));
        }
    }
    // what is said of no file in particular comes last
    all.sort_by(|a, b| (a.1 == 0, a).cmp(&(b.1 == 0, b)));
    let left = all.len().saturating_sub(MOST);
    all.truncate(MOST);
    let mut said: Vec<String> = all.into_iter().map(|(file, line, message)| if line == 0 { message } else { format!("{file}: line {line}: {message}") }).collect();
    if left > 0 {
        said.push(format!("and {left} more"));
    }
    said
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
