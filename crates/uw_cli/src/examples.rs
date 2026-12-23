//! `uw words <topic>`: working lines for what somebody wants to do. "money", "every day", "win a battle" find the
//! parts of the guide, of the pieces and of the editor's snippets that do it. All of these are built by a test
//! (`tests/pieces.rs`), so what is shown compiles.

use std::collections::{BTreeMap, BTreeSet, HashMap};

const GUIDE: &str = include_str!("../../../docs/guide.md");
const SNIPPETS: &str = include_str!("../../../editors/vscode/snippets/uw.json");
const TOPICS: &str = include_str!("../../../kit-meta/easy/topics.txt");

const LANGUAGE: &str = include_str!("../../../kit-meta/easy/language.txt");

/// What a word of UW itself is, and an example that has it. `Troop` is the type, `troop` the card.
pub fn language(query: &str) -> Option<String> {
    let query = query.trim().trim_end_matches("()");
    let entries = || LANGUAGE.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split_once(" | "));
    let named = |same: &dyn Fn(&str) -> bool| entries().find(|(names, _)| names.split(", ").any(same));
    let (names, said) = named(&|name| name == query).or_else(|| named(&|name| name.eq_ignore_ascii_case(query)))?;
    let example = find(query, 1).pop().map(|(from, code)| format!("\n// {from}\n{code}\n")).unwrap_or_default();
    Some(format!("{names}\n  {said}\n{example}"))
}

/// The longest example shown whole.
const LINES: usize = 22;

struct Example {
    /// where it is from: `guide: Time and events`, `uw add bank`
    from: String,
    title: BTreeSet<String>,
    said: BTreeSet<String>,
    code: String,
}

/// The words of a text as somebody would ask for them: `Player.hitPoints` has `player`, `hit`, `points`, `hitpoints`.
fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for name in text.split(|c: char| !c.is_alphanumeric()).filter(|name| !name.is_empty()) {
        let snake = uw_core::pascal::snake(name);
        out.extend(snake.split('_').filter(|part| part.len() > 1).map(plain));
        out.insert(plain(&name.to_lowercase()));
    }
    out
}

/// One of many is the same topic.
fn plain(word: &str) -> String {
    let word = word.to_lowercase();
    match word.strip_suffix('s') {
        Some(one) if one.len() > 2 && !one.ends_with('s') => one.to_owned(),
        _ => word,
    }
}

/// What stands on its own in a file: from its first line to the `end;` at the left edge, with the notes above it.
fn parts(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut part = String::new();
    for line in text.lines() {
        if line.is_empty() && (part.trim().is_empty() || part.lines().last().is_some_and(|last| last == "end;" || !last.starts_with(' ') && last.ends_with(';'))) {
            out.push(std::mem::take(&mut part));
            continue;
        }
        part.push_str(line);
        part.push('\n');
    }
    out.push(part);
    out.retain(|part| part.lines().any(|line| !line.is_empty() && !line.starts_with("//")));
    out
}

/// The code of a part, and its notes.
fn bare(part: &str) -> String {
    part.lines().map(|line| line.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

fn notes(part: &str) -> String {
    part.lines().filter_map(|line| Some(line.split_once("//")?.1)).collect::<Vec<_>>().join("\n")
}

fn all() -> Vec<Example> {
    let mut out = Vec::new();
    let mut heading = "";
    let mut rest = GUIDE;
    // the guide: what stands under a heading, with its code
    while let Some(line) = rest.lines().next() {
        rest = rest[line.len()..].trim_start_matches('\r').strip_prefix('\n').unwrap_or("");
        if let Some(title) = line.strip_prefix("## ") {
            heading = title;
        } else if line == "```uw" {
            let end = rest.find("\n```").unwrap_or(rest.len());
            for part in parts(&rest[..end].replace('\r', "")) {
                out.push(Example { from: format!("guide: {heading}"), title: words(heading), said: words(&part), code: part });
            }
            rest = rest[end..].strip_prefix("\n```").unwrap_or("");
        }
    }
    let snippets: BTreeMap<String, serde_json::Value> = serde_json::from_str(SNIPPETS).unwrap_or_default();
    for (name, snippet) in snippets {
        let body: Vec<&str> = snippet["body"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str).collect();
        let code = filled(&body.join("\n")) + "\n";
        let about = format!("{name} {}", snippet["description"].as_str().unwrap_or_default());
        out.push(Example { from: format!("editor snippet: {}", snippet["prefix"].as_str().unwrap_or_default()), title: words(&about), said: words(&code), code });
    }
    for (name, about, text) in crate::add::texts() {
        let mut title = words(name);
        title.extend(words(&about));
        for part in parts(&text.replace('\r', "")) {
            out.push(Example { from: format!("uw add {name}"), title: title.iter().cloned().chain(words(&notes(&part))).collect(), said: words(&bare(&part)), code: part });
        }
    }
    out
}

/// A snippet with its places filled: `${1:Town}` is `Town`.
fn filled(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(inside) = rest.strip_prefix('{') {
            // a default may hold braces of its own: `{Player.gold}`
            let mut depth = 1;
            let end = inside.char_indices().find(|(_, c)| {
                depth += match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                };
                depth == 0
            });
            let end = end.map_or(inside.len(), |(at, _)| at);
            out.push_str(inside[..end].split_once(':').map_or("", |(_, given)| given));
            rest = inside.get(end + 1..).unwrap_or("");
        } else {
            rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        }
    }
    out + rest
}

/// What is asked: each word with those of its topics (which count half).
fn asked(query: &str) -> Vec<HashMap<String, f64>> {
    const EMPTY: [&str; 29] = ["the", "an", "to", "of", "in", "on", "my", "how", "do", "is", "with", "and", "or", "make", "can", "want", "that", "it", "at", "by", "from", "add", "get", "give", "set", "new", "own", "what", "player"];
    let mut each: Vec<String> = query.split(|c: char| !c.is_alphanumeric()).filter(|word| word.len() > 1).flat_map(|word| uw_core::pascal::snake(word).split('_').map(plain).collect::<Vec<_>>()).collect();
    if each.iter().any(|word| !EMPTY.contains(&word.as_str())) {
        each.retain(|word| !EMPTY.contains(&word.as_str()));
    }
    let topics = || TOPICS.lines().filter(|line| !line.starts_with('#')).map(|line| line.split_whitespace().map(plain).collect::<Vec<_>>());
    each.into_iter()
        .map(|word| {
            // the first word of a topic is the one UW writes
            let topics = topics().filter(|topic| topic.contains(&word));
            let mut found: HashMap<String, f64> = topics.flat_map(|topic| topic.into_iter().enumerate().map(|(at, near)| (near, if at == 0 { 0.9 } else { 0.4 }))).collect();
            found.insert(word, 1.0);
            found
        })
        .collect()
}

/// The words a topic goes by, the asked ones first.
pub fn near(query: &str) -> Vec<String> {
    let mut found: Vec<(String, f64)> = asked(query).into_iter().flatten().collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut out: Vec<String> = Vec::new();
    found.into_iter().for_each(|(word, _)| if !out.contains(&word) { out.push(word) });
    out
}

/// The `most` best examples for `query`: where each is from, and its code.
pub fn find(query: &str, most: usize) -> Vec<(String, String)> {
    let all = all();
    let asked = asked(query);
    // a word that stands everywhere (`message`) says little
    let rare = |word: &str| (all.len() as f64 / (1 + all.iter().filter(|one| one.said.contains(word) || one.title.contains(word)).count()) as f64).ln().max(0.1);
    let weights: Vec<HashMap<&str, f64>> = asked.iter().map(|near| near.iter().map(|(word, weight)| (word.as_str(), weight * rare(word))).collect()).collect();
    let mut scored: Vec<(f64, &Example)> = all
        .iter()
        .map(|one| {
            let each = weights.iter().map(|near| {
                near.iter()
                    .map(|(word, weight)| weight * (f64::from(u8::from(one.said.contains(*word))) + if one.from.starts_with("uw add") { 0.2 } else { 1.0 } * f64::from(u8::from(one.title.contains(*word)))))
                    .fold(0.0, f64::max)
            });
            let lines = one.code.lines().count();
            // short is easier to read
            (each.sum::<f64>() * if lines > LINES { 0.6 } else { 1.0 - lines as f64 / 100.0 }, one)
        })
        .filter(|(score, _)| *score > 0.3)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(String, String)> = Vec::new();
    for (_, one) in scored {
        if out.len() == most {
            break;
        }
        // not twice from one place
        if out.iter().any(|(from, _)| *from == one.from) {
            continue;
        }
        let mut code: Vec<&str> = one.code.trim_end().lines().take(LINES).collect();
        if one.code.trim_end().lines().count() > LINES {
            code.push("  …");
        }
        out.push((one.from.clone(), code.join("\n")));
    }
    out
}

/// [`find`] as it is printed; empty when nothing fits.
pub fn shown(query: &str, most: usize) -> String {
    find(query, most).into_iter().map(|(from, code)| format!("// {from}\n{code}\n\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a newcomer types, and what must stand in one of the examples.
    #[test]
    fn a_topic_finds_lines_that_do_it() {
        for (query, wanted) in [
            ("money", "Player.gold"),
            ("give the player money", "Player.gold"),
            ("every day", "every "),
            ("weekly income", "every 7 days"),
            ("choice", "option '"),
            ("loop over towns", "for place in towns"),
            ("window", "screen "),
            ("stamina", "hud "),
            ("conversation", "talk "),
            ("new soldier", "troop "),
            ("sword", "item "),
            ("variable", "var"),
            ("quest", "quest "),
            ("slot", "record "),
        ] {
            let found = shown(query, 3);
            assert!(found.contains(wanted), "`{query}` shows\n{found}");
        }
        assert!(find("zzqx", 3).is_empty());
    }

    #[test]
    fn uws_own_words_are_explained() {
        assert!(language("screen").unwrap().contains("Ledger"));
        use uw_core::pascal::screens::{BLOCKS, LISTS, PARTS};
        for (word, ..) in PARTS.iter().chain(&BLOCKS).chain(&LISTS) {
            assert!(language(word).is_some(), "language.txt says nothing of `{word}`");
        }
        assert!(language("Troop").unwrap().contains("As a type"));
        assert!(language("troop").unwrap().contains("A kind of soldier"));
        assert!(language("currenttown").unwrap().starts_with("currentTown\n"));
        assert!(language("SwadianFootman").is_none());
    }

    #[test]
    fn a_snippet_is_shown_filled() {
        assert_eq!(filled("menu ${1:Well};\n  '${2:You have {Player.gold}.}'$0"), "menu Well;\n  'You have {Player.gold}.'");
    }
}
