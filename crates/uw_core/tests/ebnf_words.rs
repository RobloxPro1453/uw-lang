//! B0.8: the grammar in `docs/dil/CORE-v0.md` (Appendix A) and the closed word list `kit-meta/core/words.toml` say the
//! same words. `word_contract.rs` ties that list to `parse.rs`, so a new keyword has to enter all three.

use std::collections::BTreeSet;

const WORDS: &str = include_str!("../../../kit-meta/core/words.toml");
const SPEC: &str = include_str!("../../../docs/dil/CORE-v0.md");

/// The grammar without its `(* comments *)`.
fn grammar() -> String {
    let spec = SPEC.replace("\r\n", "\n");
    let appendix = spec.split("## Appendix A. Grammar (EBNF)").nth(1).expect("CORE-v0.md has Appendix A");
    let block = appendix.split("```ebnf\n").nth(1).and_then(|rest| rest.split("\n```").next()).expect("an ebnf block");
    let mut out = String::new();
    let mut rest = block;
    while let Some((before, after)) = rest.split_once("(*") {
        out.push_str(before);
        rest = after.split_once("*)").expect("a closed comment").1;
    }
    out + rest
}

/// The terminals (`"if"`, `"+="`) and the bare names (rules and tokens) of the grammar.
fn parts(grammar: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut terminals, mut names) = (BTreeSet::new(), BTreeSet::new());
    for (i, piece) in grammar.split('"').enumerate() {
        if i % 2 == 1 {
            terminals.insert(piece.to_owned());
        } else {
            let words = piece.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty());
            names.extend(words.map(str::to_owned));
        }
    }
    (terminals, names)
}

fn listed(table: &str) -> BTreeSet<String> {
    let words: toml::Table = toml::from_str(WORDS).expect("words.toml");
    let rows = words[table].as_array().expect("an array of tables");
    rows.iter().map(|row| row["name"].as_str().expect("a name").to_owned()).collect()
}

#[test]
fn the_grammar_uses_exactly_the_listed_words() {
    let (terminals, _) = parts(&grammar());
    let written: BTreeSet<String> = terminals.into_iter().filter(|t| t.chars().all(|c| c.is_ascii_alphabetic())).collect();
    let known: BTreeSet<String> = listed("word").union(&listed("context_word")).cloned().collect();
    let unlisted: Vec<_> = written.difference(&known).collect();
    let unused: Vec<_> = known.difference(&written).collect();
    assert!(unlisted.is_empty() && unused.is_empty(), "only in the grammar: {unlisted:?}; only in words.toml: {unused:?}");
}

#[test]
fn every_rule_of_the_grammar_is_written_once_and_used() {
    let grammar = grammar();
    let rules: Vec<&str> = grammar.split(';').filter_map(|rule| rule.split_once(" =")).map(|(name, _)| name.trim()).collect();
    let set: BTreeSet<String> = rules.iter().map(|r| (*r).to_owned()).collect();
    assert_eq!(rules.len(), set.len(), "a rule is written twice: {rules:?}");
    let tokens = ["NAME", "NUMBER", "TEXT", "COLOR", "PERCENT", "fields"].map(str::to_owned);
    let (_, names) = parts(&grammar);
    let missing: Vec<_> = names.iter().filter(|n| !set.contains(*n) && !tokens.contains(n)).collect();
    assert!(missing.is_empty(), "used but not written: {missing:?}");
    for rule in set.iter().filter(|r| *r != "file") {
        let uses = grammar.split('"').step_by(2).flat_map(|p| p.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'));
        assert!(uses.filter(|w| w == rule).count() > 1, "the rule `{rule}` is never used");
    }
}

#[test]
fn an_old_word_is_never_a_keyword() {
    for old in listed("old_word") {
        assert!(!listed("word").contains(&old), "`{old}` is both an old spelling and a keyword");
    }
}
