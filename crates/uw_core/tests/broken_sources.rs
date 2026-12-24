//! Whatever somebody has typed so far, the reader answers with a line and a word about it. It never falls and it ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

use uw_core::pascal::{Front, Things};

#[path = "broken/mod.rs"]
mod broken;
use broken::{broken, pieces};

fn read(text: &str) -> Vec<Option<String>> {
    let file = Path::new("mine/a.uw");
    let (_, laid) = Front::read_all(&[(file, text)], &Things::default(), &|word: &str| matches!(word, "begin" | "end" | "if"));
    laid.into_iter().map(|one| one.err().map(|wrong| wrong.said(file))).collect()
}

fn falls(text: &str) -> Option<String> {
    let why = catch_unwind(AssertUnwindSafe(|| read(text))).err()?;
    Some(why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default())
}

#[test]
fn no_broken_source_makes_the_reader_fall() {
    let pieces = pieces();
    assert!(pieces.len() > 20, "{} pieces", pieces.len());
    let many: u64 = std::env::var("UW_BROKEN").ok().and_then(|n| n.parse().ok()).unwrap_or(20_000);
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get()) as u64;
    std::panic::set_hook(Box::new(|_| {}));
    let fallen: Vec<(u64, String, String)> = std::thread::scope(|scope| {
        let pieces = &pieces;
        let each = |hand: u64| (hand..many).step_by(hands as usize).filter_map(|seed| {
            let text = broken(pieces, seed);
            falls(&text).map(|why| (seed, why, text))
        }).collect::<Vec<_>>();
        let all: Vec<_> = (0..hands).map(|hand| scope.spawn(move || each(hand))).collect();
        all.into_iter().flat_map(|one| one.join().expect("a hand")).collect()
    });
    let _ = std::panic::take_hook();
    // one of each kind is enough to begin with
    let mut told: Vec<&str> = Vec::new();
    let mut out = String::new();
    for (seed, why, text) in &fallen {
        if told.len() < 20 && !told.contains(&why.as_str()) {
            told.push(why);
            out.push_str(&format!("--- seed {seed}: {why}\n{}\n", text.chars().take(1500).collect::<String>()));
        }
    }
    assert!(fallen.is_empty(), "{} of {many} fell\n{out}", fallen.len());
}

#[test]
fn deep_and_long_sources_end() {
    let deep = 10_000;
    let long = "x := x + 1; ".repeat(90_000);
    let texts = [
        ("(", format!("procedure A;\nvar x: integer;\nbegin\n  x := {}1{};\nend;\n", "(".repeat(deep), ")".repeat(deep))),
        ("( open", format!("procedure A;\nbegin\n  x := {}", "(".repeat(deep))),
        ("begin", format!("procedure A;\nbegin\n{}{}end;\n", "if 1 = 1 then begin\n".repeat(deep), "end;\n".repeat(deep))),
        ("begin open", format!("procedure A;\n{}", "begin\n".repeat(deep))),
        ("not", format!("procedure A;\nbegin\n  if {}1 = 1 then exit;\nend;\n", "not ".repeat(deep))),
        ("[", format!("const a = {}1{};\n", "[".repeat(deep), "]".repeat(deep))),
        ("{", format!("procedure A;\nbegin\n  message('{}');\nend;\n", "{".repeat(deep))),
        ("else if", format!("procedure A;\nbegin\n  {}exit;\nend;\n", "if 1 = 1 then exit else ".repeat(deep))),
        ("one line", format!("procedure A;\nvar x: integer;\nbegin {long} end;\n")),
    ];
    for (what, text) in texts {
        let begun = Instant::now();
        // as small a stack as an editor may give
        let one = std::thread::Builder::new().stack_size(2 << 20).spawn(move || read(&text)).expect("thread");
        assert!(one.join().is_ok(), "`{what}` fell");
        assert!(begun.elapsed() < Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 5 }), "`{what}` took {:?}", begun.elapsed());
    }
}

#[test]
fn a_file_from_windows_says_the_same_lines() {
    let pieces = pieces();
    for seed in 0..400 {
        let text = broken(&pieces, seed).replace('\r', "").trim_start_matches('\u{feff}').to_owned();
        let plain = read(&text);
        assert_eq!(plain, read(&text.replace('\n', "\r\n")), "CRLF, seed {seed}:\n{text}");
        assert_eq!(plain, read(&format!("\u{feff}{text}")), "BOM, seed {seed}:\n{text}");
    }
}

#[test]
fn a_letter_of_any_language_may_stand_anywhere() {
    for text in ["İ", "ş;", "'", "'ş", "type Hava = (şen, İyi);\n", "screen A;\nbegin\n  label 'x';\nend ;\n", "screen A;\nbegin\n  label 'x';\nend\u{feff};\n", "$İ", "-ş", "&ş"] {
        read(text);
    }
}

#[test]
fn a_name_with_a_foreign_letter_is_told_how_to_be_written() {
    for (text, line, plain) in [
        ("var şans: integer := 3;\n", 1, "`sans`"),
        ("procedure A;\nbegin\n  message('ş');\n  Yağma;\nend;\n", 4, "`Yagma`"),
        ("\ntroop Çoban like Watchman;\n", 2, "`Coban`"),
    ] {
        let said = read(text).remove(0).expect("a mistake");
        assert!(said.contains(&format!("line {line}: ")) && said.contains(plain), "{said}");
    }
    // in a text and behind `//` any letter may stand
    assert_eq!(read("// şans\nprocedure A;\nbegin\n  message('Çok yaşa!');\nend;\n"), [None]);
}
