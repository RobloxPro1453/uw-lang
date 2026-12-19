mod common;

use std::fs;
use std::path::Path;
use std::time::Instant;

use common::{collect_uw_files, leaf_text, repo_root, uw_files_in};
use uw_cst::{parse, SyntaxKind};

fn first_difference(a: &[u8], b: &[u8]) -> (usize, Option<u8>, Option<u8>) {
    let n = a.len().min(b.len());
    for i in 0..n {
        if a[i] != b[i] {
            return (i, Some(a[i]), Some(b[i]));
        }
    }
    (n, a.get(n).copied(), b.get(n).copied())
}

#[test]
fn every_uw_file_in_the_repository_roundtrips_byte_for_byte() {
    let root = repo_root();
    let mut files = Vec::new();
    collect_uw_files(&root, &mut files);
    assert!(!files.is_empty(), "the repository must contain .uw files");

    let examples = uw_files_in("examples");
    let golden = uw_files_in("crates/uw_core/tests/golden");
    let std_dir = uw_files_in("crates/uw_core/std");
    assert!(!examples.is_empty(), "examples/ must be walked");
    assert!(!golden.is_empty(), "golden/ must be walked");
    assert!(!std_dir.is_empty(), "std/ must be walked");
    assert!(files.len() >= examples.len() + golden.len() + std_dir.len());

    let started = Instant::now();
    let mut total_bytes = 0usize;
    let mut clean = 0usize;
    let mut with_diagnostics = 0usize;
    let mut with_error_nodes = 0usize;
    let mut crlf_files = 0usize;
    let mut bom_files = 0usize;
    let mut error_prefix_files = 0usize;
    let mut lexical_error_files = 0usize;

    for path in &files {
        let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let source = String::from_utf8(bytes).unwrap_or_else(|e| panic!("non-UTF-8 .uw {}: {e}", path.display()));
        if source.contains("\r\n") {
            crlf_files += 1;
        }
        if source.starts_with('\u{feff}') {
            bom_files += 1;
        }
        if path.components().any(|c| c.as_os_str().to_string_lossy().starts_with("error_")) {
            error_prefix_files += 1;
        }
        let parsed = parse(&source);
        assert_eq!(parsed.root.kind(), SyntaxKind::FILE, "root kind for {}", path.display());
        let rendered = parsed.root.text().to_string();
        if rendered.as_bytes() != source.as_bytes() {
            let (at, a, b) = first_difference(rendered.as_bytes(), source.as_bytes());
            panic!(
                "lossless round-trip failed for {} at byte {at}: tree={:?} source={:?}",
                path.display(),
                a,
                b
            );
        }
        assert_eq!(leaf_text(&parsed.root), source, "leaf token text for {}", path.display());
        let lexed = uw_cst::lex_full(&source);
        assert!(lexed.diagnostics.is_empty() || parsed.has_errors());
        if !lexed.diagnostics.is_empty() {
            lexical_error_files += 1;
        }
        total_bytes += source.len();
        if parsed.has_errors() {
            with_diagnostics += 1;
        } else {
            clean += 1;
        }
        if parsed.root.descendants().any(|n| n.kind() == SyntaxKind::ERROR) {
            with_error_nodes += 1;
        }
    }

    eprintln!(
        "uw_cst corpus: ignored_dirs_included={} files={} bytes={} clean={} with_diagnostics={} with_error_nodes={} lexical_error_files={} crlf_files={} bom_files={} error_named_files={} elapsed_ms={}",
        std::env::var_os("UW_CST_SCAN_IGNORED").is_some(),
        files.len(),
        total_bytes,
        clean,
        with_diagnostics,
        with_error_nodes,
        lexical_error_files,
        crlf_files,
        bom_files,
        error_prefix_files,
        started.elapsed().as_millis()
    );
    assert!(crlf_files > 0, "the corpus must exercise CRLF files");
    assert!(files.len() > examples.len(), "the walk must include more than examples/");
}

#[test]
fn examples_and_std_are_lossless_and_mostly_clean() {
    // examples/ also carries legacy-syntax legacy files (e.g. `mod name`) that the core parser
    // deliberately refuses; std/ is core v0 and must be clean.
    let root = repo_root();
    let mut checked = 0usize;
    let mut clean = 0usize;
    for dir in ["examples", "crates/uw_core/std"] {
        let mut files = uw_files_in(dir);
        files.sort();
        assert!(!files.is_empty(), "no .uw files under {dir}");
        for path in files {
            let source = fs::read_to_string(&path).unwrap();
            let parsed = parse(&source);
            assert_eq!(parsed.root.text().to_string().as_bytes(), source.as_bytes());
            checked += 1;
            if !parsed.has_errors() {
                clean += 1;
            } else if dir == "crates/uw_core/std" {
                panic!("diagnostics in std file {}: {:#?}", path.display(), parsed.diagnostics);
            } else {
                let rel = path.strip_prefix(&root).unwrap_or(Path::new(&path)).display().to_string();
                eprintln!("example with diagnostics (legacy/probe): {rel}");
            }
        }
    }
    eprintln!("examples/std lossless files: {checked}; clean: {clean}");
}

#[test]
fn golden_valid_inputs_parse_without_diagnostics() {
    let root = repo_root();
    let golden = root.join("crates/uw_core/tests/golden");
    let mut entries: Vec<_> = fs::read_dir(&golden).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    entries.sort();
    let mut checked = 0usize;
    let mut error_cases = 0usize;
    let mut error_cases_with_diagnostics = 0usize;
    for case in entries {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let input = case.join("input.uw");
        if !input.is_file() {
            continue;
        }
        let source = fs::read_to_string(&input).unwrap();
        let parsed = parse(&source);
        let expected_ops = fs::read_to_string(case.join("expected.ops")).unwrap_or_default();
        let expects_parse_error = name.starts_with("error_") || expected_ops.starts_with("ERRORS");
        if expects_parse_error {
            error_cases += 1;
            if parsed.has_errors() {
                error_cases_with_diagnostics += 1;
            }
            continue;
        }
        if parsed.has_errors() {
            panic!("diagnostics in golden/{name}: {:#?}", parsed.diagnostics);
        }
        checked += 1;
    }
    eprintln!(
        "golden clean inputs: {checked}; golden parse-error cases with CST diagnostics: {error_cases_with_diagnostics}/{error_cases}"
    );
}
