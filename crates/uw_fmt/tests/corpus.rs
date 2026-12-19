mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use common::{collect_uw_files, repo_root};
use uw_atlas::Atlas;
use uw_core::lower::{CoreData, LowerOptions, lower_locked, lower_with};
use uw_core::slots::SlotLock;
use uw_core::{Error, Lowered};
use uw_fmt::{FormatConfig, FormatRefusal, format_text};

fn kit_atlas() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let path = repo_root().join("crates/uw_core/tests/fixtures/atlas_kit.json");
        Atlas::from_path(path.to_string_lossy().as_ref()).unwrap_or_else(|e| panic!("kit atlas: {e}"))
    })
}

fn core_data() -> &'static CoreData {
    static DATA: OnceLock<CoreData> = OnceLock::new();
    DATA.get_or_init(|| CoreData::builtin().expect("builtin core data"))
}

fn scrub_origin(origin: &mut String) {
    if let Some((head, _)) = origin.rsplit_once(':') {
        *origin = format!("{head}:0");
    }
}

fn scrub_error(error: &mut Error) {
    error.line = 0;
    error.span = None;
}

fn normalize(mut lowered: Lowered) -> Lowered {
    for entry in &mut lowered.schedule {
        entry.line = 0;
    }
    for line in &mut lowered.dialog_lines {
        scrub_origin(&mut line.origin);
    }
    for record in &mut lowered.new_records {
        scrub_origin(&mut record.origin);
    }
    for edit in &mut lowered.native_edits {
        scrub_origin(&mut edit.origin);
    }
    for origin in &mut lowered.script_origins {
        origin.line = 0;
        for (_, line) in &mut origin.ops {
            *line = 0;
        }
    }
    for warning in &mut lowered.warnings {
        scrub_error(warning);
    }
    lowered
}

/// Replaces every `name_<digits>` suffix for generated names that embed a source position.
fn scrub_generated_names(mut text: String) -> String {
    // `uwfn_<feature>_<name>_<line>` / `uwtext_uwfn_..._<line>`.
    for prefix in ["uwfn_"] {
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find(prefix) {
            out.push_str(&rest[..at]);
            let tail = &rest[at..];
            let mut end = prefix.len();
            let bytes = tail.as_bytes();
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            let ident = &tail[..end];
            if let Some((head, last)) = ident.rsplit_once('_')
                && !last.is_empty()
                && last.bytes().all(|b| b.is_ascii_digit())
            {
                out.push_str(head);
                out.push_str("_L");
            } else {
                out.push_str(ident);
            }
            rest = &tail[end..];
        }
        out.push_str(rest);
        text = out;
    }
    // `__after_<line>_<start>` generated script names.
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("__after_") {
        out.push_str(&rest[..at]);
        out.push_str("__after_L");
        let mut tail = &rest[at + "__after_".len()..];
        let start = tail;
        let digits1 = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
        tail = &tail[digits1..];
        if tail.starts_with('_') {
            tail = &tail[1..];
            let digits2 = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digits1 > 0 && digits2 > 0 {
                tail = &tail[digits2..];
            } else {
                tail = start;
            }
        } else {
            tail = start;
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn canonical(lowered: Lowered) -> String {
    scrub_generated_names(format!("{:?}", normalize(lowered)))
}

/// Canonical Debug of an AST with every `Span` (byte offsets, line) and error position removed.
fn scrub_ast_debug(mut text: String) -> String {
    // `Span { start: N, end: N, line: N }`
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span { start: ") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(close) = tail.find(" }") {
            let inner = &tail[..close + 2];
            let mut parts: Vec<String> = inner
                .trim_start_matches("Span { ")
                .trim_end_matches(" }")
                .split(", ")
                .map(|p| {
                    let key = p.split_once(':').map(|(k, _)| k).unwrap_or(p);
                    format!("{key}: 0")
                })
                .collect();
            if parts.len() == 3 {
                out.push_str("Span { ");
                out.push_str(&parts.drain(..).collect::<Vec<_>>().join(", "));
                out.push_str(" }");
                rest = &tail[close + 2..];
                continue;
            }
        }
        out.push_str("Span { start: ");
        rest = &tail["Span { start: ".len()..];
    }
    out.push_str(rest);
    text = out;
    // `span: Some((N, N))` -> `span: None`
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("span: Some((") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(close) = tail.find("))") {
            let inner = &tail["span: Some((".len()..close];
            let ok = inner.split_once(", ").is_some_and(|(a, b)| {
                !a.is_empty()
                    && !b.is_empty()
                    && a.bytes().all(|c| c.is_ascii_digit())
                    && b.bytes().all(|c| c.is_ascii_digit())
            });
            if ok {
                out.push_str("span: None");
                rest = &tail[close + 2..];
                continue;
            }
        }
        out.push_str("span: Some((");
        rest = &tail["span: Some((".len()..];
    }
    out.push_str(rest);
    text = out;
    // `line: N` inside Error Debug fields -> `line: 0`.
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("line: ") {
        out.push_str(&rest[..at]);
        out.push_str("line: ");
        let tail = &rest[at + "line: ".len()..];
        let digits = tail.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 {
            out.push('0');
            rest = &tail[digits..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    text = out;
    text
}

fn ast_canonical(file: &uw_core::ast::File) -> String {
    scrub_ast_debug(format!("{:?}", (&file.items, &file.imports, &file.bindings, &file.warnings)))
}

fn parse_files(sources: &[(String, String)]) -> Result<Vec<uw_core::ast::File>, Vec<String>> {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for (feature, text) in sources {
        match uw_core::parse(feature, &format!("features/{feature}.uw"), text) {
            Ok(file) => files.push(file),
            Err(errs) => errors.extend(errs.iter().map(|e| e.to_string())),
        }
    }
    if errors.is_empty() { Ok(files) } else { Err(errors) }
}

fn lower_sources(sources: &[(String, String)]) -> Result<Lowered, Vec<String>> {
    let files = parse_files(sources)?;
    // Old-style projects without a std reference lower identically with `skip_std`, which is
    // much cheaper in debug tests; fall back to the full lowering when a name needs std.
    if let Ok(lowered) = lower_with(&files, kit_atlas(), core_data(), &SlotLock::new(), LowerOptions { debug: false, skip_std: true }) {
        return Ok(lowered);
    }
    lower_locked(&files, kit_atlas(), core_data(), &SlotLock::new())
        .map_err(|errs| errs.iter().map(|e| e.to_string()).collect())
}

fn check_same_lowering(label: &str, before: &[(String, String)], after: &[(String, String)]) {
    // Fast, strong check: the active parser must build the same canonical AST (spans stripped).
    let original_ast = parse_files(before);
    let formatted_ast = parse_files(after);
    match (&original_ast, &formatted_ast) {
        (Ok(a), Ok(b)) => {
            assert_eq!(
                ast_canonical(&a[0]),
                ast_canonical(&b[0]),
                "{label}: canonical AST changed after formatting"
            );
        }
        (Err(_), Err(_)) => return,
        _ => panic!("{label}: parse acceptance changed after formatting"),
    }
    let original = lower_sources(before);
    let formatted = lower_sources(after);
    match (&original, &formatted) {
        (Ok(a), Ok(b)) => {
            assert_eq!(
                canonical(a.clone()),
                canonical(b.clone()),
                "{label}: lowering changed after formatting"
            );
        }
        (Err(a), Err(b)) => {
            let norm = |errors: &Vec<String>| -> Vec<String> {
                errors
                    .iter()
                    .map(|e| {
                        let mut parts = e.splitn(3, ':').collect::<Vec<_>>();
                        if parts.len() == 3 {
                            parts[1] = "L";
                            parts.join(":")
                        } else {
                            e.clone()
                        }
                    })
                    .collect()
            };
            assert_eq!(
                norm(a),
                norm(b),
                "{label}: lowering errors changed after formatting"
            );
        }
        (Ok(_), Err(b)) => panic!("{label}: original lowered, formatted failed: {b:?}"),
        (Err(a), Ok(_)) => panic!("{label}: original failed ({a:?}), formatted lowered"),
    }
}

#[test]
fn every_uw_file_in_the_repository_formats_or_refuses_cleanly() {
    let root = repo_root();
    let mut files = Vec::new();
    collect_uw_files(&root, &mut files);
    assert!(!files.is_empty());
    let cfg = FormatConfig::default();
    let mut ok = 0usize;
    let mut parse_refused = 0usize;
    let mut not_supported = 0usize;
    let mut changed = 0usize;
    let mut crlf_kept = 0usize;
    let started = Instant::now();
    for path in &files {
        let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        match format_text(&source, &cfg) {
            Ok(formatted) => {
                ok += 1;
                if formatted.changed {
                    changed += 1;
                }
                let pure_crlf =
                    source.contains("\r\n") && !source.replace("\r\n", "").contains('\n');
                if pure_crlf {
                    assert!(
                        !formatted.text.replace("\r\n", "").contains('\n'),
                        "{}: pure CRLF file got a bare LF",
                        path.display()
                    );
                    crlf_kept += 1;
                }
                let again = format_text(&formatted.text, &cfg)
                    .unwrap_or_else(|e| panic!("{}: second pass refused: {e}", path.display()));
                assert!(!again.changed, "{}: second pass changed bytes", path.display());
                assert_eq!(again.text, formatted.text, "{}: not idempotent", path.display());
            }
            Err(FormatRefusal::Parse(_)) => parse_refused += 1,
            Err(FormatRefusal::NotSupported(_)) => not_supported += 1,
            Err(other) => panic!("{}: formatter refused with a gate: {other}", path.display()),
        }
    }
    eprintln!(
        "uw_fmt corpus: files={} ok={} changed={} parse_refused={} not_supported={} crlf_ok={} elapsed_ms={}",
        files.len(),
        ok,
        changed,
        parse_refused,
        not_supported,
        crlf_kept,
        started.elapsed().as_millis()
    );
    assert!(ok > 0, "no repository file formatted");
    assert!(crlf_kept > 0, "CRLF examples must be exercised");
}

fn format_project_sources(label: &str, sources: &[(String, String)]) -> Vec<(String, String)> {
    let cfg = FormatConfig::default();
    let mut out = Vec::new();
    for (feature, text) in sources {
        match format_text(text, &cfg) {
            Ok(formatted) => {
                let again = format_text(&formatted.text, &cfg).expect("second pass");
                assert_eq!(again.text, formatted.text, "{label}/{feature}: idempotence");
                out.push((feature.clone(), formatted.text));
            }
            Err(FormatRefusal::Parse(_)) => return Vec::new(),
            Err(other) => panic!("{label}/{feature}: {other}"),
        }
    }
    out
}

#[test]
fn examples_and_std_keep_their_lowering_after_formatting() {
    let root = repo_root();
    let cfg = FormatConfig::default();
    let mut example_files = 0usize;
    let mut std_files = 0usize;

    // Every individual example/std file: format, idempotence, and canonical AST equality.
    let mut std_sources = Vec::new();
    let mut std_formatted = Vec::new();
    for dir in ["examples", "crates/uw_core/std"] {
        let mut files = Vec::new();
        collect_uw_files(&root.join(dir), &mut files);
        assert!(!files.is_empty(), "no .uw files under {dir}");
        for path in files {
            let source = fs::read_to_string(&path).unwrap();
            let label = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
            match format_text(&source, &cfg) {
                Ok(formatted) => {
                    assert_eq!(
                        format_text(&formatted.text, &cfg).unwrap().text,
                        formatted.text,
                        "{label}: idempotence"
                    );
                    let feature = path.file_stem().unwrap().to_string_lossy().to_string();
                    let before = vec![(feature.clone(), source.clone())];
                    let after = vec![(feature.clone(), formatted.text.clone())];
                    let a = parse_files(&before).unwrap();
                    let b = parse_files(&after).unwrap();
                    assert_eq!(ast_canonical(&a[0]), ast_canonical(&b[0]), "{label}: AST changed");
                    if dir == "examples" {
                        example_files += 1;
                    } else {
                        std_files += 1;
                        std_sources.push((feature.clone(), source));
                        std_formatted.push((feature, formatted.text));
                    }
                }
                Err(FormatRefusal::Parse(_)) => {
                    assert!(
                        uw_core::parse("x", "x.uw", &source).is_err(),
                        "{label}: refused despite core parse success"
                    );
                }
                Err(other) => panic!("{label}: {other}"),
            }
        }
    }
    // std/ as one library: the real lowering (ops) is unchanged after formatting.
    check_same_lowering("std", &std_sources, &std_formatted);

    // Whole example projects (main.uw at depth <= 2): lower all files before and after formatting.
    let mut roots: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(root.join("examples")).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        if dir.join("main.uw").is_file() {
            roots.push(dir);
            continue;
        }
        if let Ok(inner) = fs::read_dir(&dir) {
            for entry in inner {
                let inner = entry.unwrap().path();
                if inner.is_dir() && inner.join("main.uw").is_file() {
                    roots.push(inner);
                }
            }
        }
    }
    roots.sort();
    let projects: Vec<(String, Vec<(String, String)>)> = roots
        .into_iter()
        .filter_map(|project| {
            let entry_name = uw_core::project::entry_file(&project);
            let mut uw_files = uw_core::project::project_uw_files(&project);
            if project.join(&entry_name).is_file() {
                uw_files.push((entry_name.clone(), project.join(&entry_name)));
            }
            uw_files.sort_by(|a, b| a.0.cmp(&b.0));
            let mut sources = Vec::new();
            for (shown, path) in &uw_files {
                let Ok(text) = fs::read_to_string(path) else { continue };
                let feature = Path::new(shown)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| shown.clone());
                if uw_core::parse(&feature, shown, &text).is_err() {
                    return None;
                }
                sources.push((feature, text));
            }
            if sources.is_empty() {
                return None;
            }
            let label = project.strip_prefix(&root).unwrap_or(&project).display().to_string();
            Some((label, sources))
        })
        .collect();
    assert!(!projects.is_empty());
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(6);
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= projects.len() {
                    break;
                }
                let (label, sources) = &projects[i];
                let formatted = format_project_sources(label, sources);
                assert_eq!(formatted.len(), sources.len(), "{label}: a valid project file was refused");
                check_same_lowering(label, sources, &formatted);
                finished.fetch_add(1, Ordering::SeqCst);
            });
        }
    });
    assert_eq!(finished.load(Ordering::SeqCst), projects.len());
    eprintln!(
        "uw_fmt examples/std: example_files={} std_files={} projects={}",
        example_files, std_files, projects.len()
    );
    assert!(example_files > 0 && std_files > 0 && projects.len() > 0);
}

const MARKER: &str = "//== feature ";

fn golden_sources(case: &Path, name: &str) -> Vec<(String, String)> {
    let text = fs::read_to_string(case.join("input.uw")).unwrap_or_else(|e| panic!("{name}: {e}"));
    if !text.lines().any(|line| line.starts_with(MARKER)) {
        return vec![(name.to_owned(), text)];
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(feature) = line.strip_prefix(MARKER) {
            out.push((feature.trim().to_owned(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

#[test]
fn golden_inputs_format_and_keep_their_ast_and_ops() {
    let golden = repo_root().join("crates/uw_core/tests/golden");
    let mut cases: Vec<PathBuf> = fs::read_dir(&golden)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir() && p.join("input.uw").is_file())
        .collect();
    cases.sort();
    assert!(!cases.is_empty());
    let cfg = FormatConfig::default();
    let mut formatted_cases = 0usize;
    let mut refused_parse_cases = 0usize;
    let mut lowered_cases = 0usize;
    let started = Instant::now();
    // Lower a spread of real cases end to end (ops + slot lock) in addition to the AST check
    // every case gets; lowering all 340 twice in a debug build costs many minutes.
    let lowering_sample: Vec<usize> = cases
        .iter()
        .enumerate()
        .filter(|(i, case)| case.join("kit_atlas").is_file() && i % 75 == 0)
        .map(|(i, _)| i)
        .take(4)
        .collect();
    for (index, case) in cases.iter().enumerate() {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let sources = golden_sources(case, &name);
        let parses = parse_files(&sources);
        if parses.is_err() {
            for (feature, text) in &sources {
                match format_text(text, &cfg) {
                    Err(FormatRefusal::Parse(_)) | Err(FormatRefusal::NotSupported(_)) => {}
                    Ok(formatted) => {
                        assert_eq!(formatted.text, *text, "golden/{name}/{feature}: parse-broken input changed");
                    }
                    Err(other) => panic!("golden/{name}/{feature}: {other}"),
                }
            }
            refused_parse_cases += 1;
            continue;
        }
        let mut formatted_sources = Vec::new();
        for (feature, text) in &sources {
            let formatted = format_text(text, &cfg)
                .unwrap_or_else(|e| panic!("golden/{name}/{feature}: {e}"));
            let again = format_text(&formatted.text, &cfg).unwrap();
            assert_eq!(again.text, formatted.text, "golden/{name}/{feature}: idempotence");
            formatted_sources.push((feature.clone(), formatted.text));
        }
        formatted_cases += 1;
        let before_ast = parses.unwrap();
        let after_ast = parse_files(&formatted_sources)
            .unwrap_or_else(|e| panic!("golden/{name}: formatted parse failed: {e:?}"));
        assert_eq!(before_ast.len(), after_ast.len());
        for (i, (a, b)) in before_ast.iter().zip(after_ast.iter()).enumerate() {
            assert_eq!(
                ast_canonical(a),
                ast_canonical(b),
                "golden/{name}: feature {i} canonical AST changed"
            );
        }
        if lowering_sample.contains(&index) {
            check_same_lowering(&format!("golden/{name}"), &sources, &formatted_sources);
            lowered_cases += 1;
        }
    }
    eprintln!(
        "uw_fmt golden: cases={} formatted={} parse_refused_unchanged={} lowering_checked={} elapsed_ms={}",
        cases.len(),
        formatted_cases,
        refused_parse_cases,
        lowered_cases,
        started.elapsed().as_millis()
    );
    assert!(formatted_cases > 0 && refused_parse_cases > 0 && lowered_cases > 0);
}
