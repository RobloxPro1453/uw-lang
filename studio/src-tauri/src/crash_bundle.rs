//! Crash & diagnostic bundle lab (Faz 5):
//! - `analyze_rgl_log`: runs `uw log` (with fallback to `rgl_log.txt`) and parses
//!   Warband runtime errors into clickable `.uw` file:line entries
//! - `export_diagnostic_bundle`: builds an anonymized support `.zip` (`report.json`,
//!   `logs.json`, `snippets.json`) with personal paths scrubbed and zero kit files

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::commands::{read_log_tail_inner, run_check_inner};
use crate::game_art::detect_game_root;
use crate::platform::{
    ensure_write_allowed, hide_window, locate_uw_inner, path_is_in_kit, write_file_atomically,
};

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RglLogEntry {
    /// `"error"` | `"warning"` | `"info"`
    pub(crate) severity: String,
    pub(crate) raw_line: String,
    pub(crate) uw_file: Option<String>,
    pub(crate) uw_line: Option<usize>,
    pub(crate) opcode: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RglLogAnalysis {
    pub(crate) source_path: Option<String>,
    pub(crate) entries: Vec<RglLogEntry>,
    pub(crate) raw_tail: String,
    pub(crate) error_count: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiagnosticBundleResult {
    pub(crate) zip_path: String,
    pub(crate) error_count: usize,
    pub(crate) snippet_count: usize,
    pub(crate) bytes_written: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CodeSnippet {
    file: String,
    line: usize,
    start_line: usize,
    code: String,
}

/// Scrub user-identifying paths and usernames before exporting a support ZIP.
pub(crate) fn anonymize_text(input: &str) -> String {
    let mut out = input.to_string();
    for env_key in ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOME"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if trimmed.len() >= 3 {
                let placeholder = format!("<{env_key}>");
                out = out.replace(trimmed, &placeholder);
                let slash = trimmed.replace('\\', "/");
                out = out.replace(&slash, &placeholder);
            }
        }
    }
    if let Ok(user) = std::env::var("USERNAME").or_else(|_| std::env::var("USER")) {
        let u = user.trim();
        if u.len() >= 3 {
            for prefix in [r"C:\Users\", "C:/Users/", "/Users/", "/home/"] {
                out = out.replace(&format!("{prefix}{u}"), &format!("{prefix}<USER>"));
            }
        }
    }
    // Generic scrub for Windows/Unix home directory patterns (e.g. C:\Users\alice\...)
    out = scrub_home_prefix(&out, r":\Users\");
    out = scrub_home_prefix(&out, ":/Users/");
    out = scrub_home_prefix(&out, "/home/");
    out
}

fn scrub_home_prefix(text: &str, marker: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(marker) {
        let after_marker = pos + marker.len();
        result.push_str(&rest[..after_marker]);
        let tail = &rest[after_marker..];
        let seg_end = tail
            .find(['\\', '/', ' ', '"', '\'', '\n', '\r', '\t'])
            .unwrap_or(tail.len());
        if seg_end > 0 {
            result.push_str("<USER>");
            rest = &tail[seg_end..];
        } else {
            rest = tail;
        }
    }
    result.push_str(rest);
    result
}

/// Extract `(uw_file, line_number)` from a log line containing `<path>.uw:<num>`.
fn extract_uw_location(line: &str) -> (Option<String>, Option<usize>) {
    let bytes = line.as_bytes();
    let mut search = 0usize;
    while let Some(rel_idx) = line[search..].find(".uw:") {
        let dot_pos = search + rel_idx;
        // Walk backwards to find path start
        let mut start = dot_pos;
        while start > 0 {
            let c = bytes[start - 1] as char;
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '\\') {
                start -= 1;
            } else {
                break;
            }
        }
        let after_colon = dot_pos + 4;
        let mut end = after_colon;
        while end < bytes.len() && (bytes[end] as char).is_ascii_digit() {
            end += 1;
        }
        if end > after_colon {
            if let Ok(line_no) = line[after_colon..end].parse::<usize>() {
                let file = line[start..dot_pos + 3].replace('\\', "/");
                if !file.is_empty() && !path_is_in_kit(&file) {
                    return (Some(file), Some(line_no));
                }
            }
        }
        search = dot_pos + 4;
    }
    (None, None)
}

fn extract_opcode(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let idx = lower.find("opcode")?;
    let tail = line[idx + 6..].trim_start_matches([':', ' ', '=']);
    let tok: String = tail
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if tok.is_empty() {
        None
    } else {
        Some(tok)
    }
}

pub(crate) fn parse_rgl_log_lines(raw: &str) -> Vec<RglLogEntry> {
    let mut entries = Vec::new();
    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let upper = trimmed.to_ascii_uppercase();
        let (uw_file, uw_line) = extract_uw_location(trimmed);
        let opcode = extract_opcode(trimmed);
        let severity = if upper.contains("SCRIPT ERROR")
            || upper.contains("RGL ERROR")
            || upper.contains("ERROR:")
            || upper.contains("HATA")
            || upper.contains("INVALID OPCODE")
            || upper.contains("UNABLE TO")
        {
            "error"
        } else if upper.contains("WARNING") || upper.contains("UYARI") || uw_file.is_some() {
            "warning"
        } else {
            continue;
        };
        entries.push(RglLogEntry {
            severity: severity.into(),
            raw_line: trimmed.to_string(),
            uw_file,
            uw_line,
            opcode,
        });
        if entries.len() >= 300 {
            break;
        }
    }
    entries
}

pub(crate) fn analyze_rgl_log_inner(workspace: &Path) -> Result<RglLogAnalysis, String> {
    let mut raw_text = String::new();
    let mut source_path: Option<String> = None;

    // 1) Try `uw log <workspace>` first so sourcemap `.uw:line` mappings are included!
    if let Ok(exe) = locate_uw_inner() {
        let mut cmd = Command::new(&exe);
        cmd.args(["log", &workspace.display().to_string()])
            .current_dir(workspace)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut cmd);
        if let Ok(out) = cmd.output() {
            let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
            if !stdout.trim().is_empty() {
                raw_text = stdout;
                source_path = Some("uw log (sourcemap)".into());
            }
        }
    }

    // 2) Fallback: read `rgl_log.txt` directly from workspace or detected Warband game root.
    if raw_text.trim().is_empty() {
        let mut candidates: Vec<PathBuf> = vec![workspace.join("rgl_log.txt")];
        if let Some(game) = detect_game_root(workspace) {
            candidates.push(game.join("rgl_log.txt"));
        }
        for cand in candidates {
            if cand.is_file() {
                if let Ok(tail) = read_log_tail_inner(cand.display().to_string(), 400) {
                    raw_text = tail;
                    source_path = Some(cand.display().to_string());
                    break;
                }
            }
        }
    }

    let entries = parse_rgl_log_lines(&raw_text);
    let error_count = entries.iter().filter(|e| e.severity == "error").count();
    Ok(RglLogAnalysis {
        source_path,
        entries,
        raw_tail: raw_text,
        error_count,
    })
}

fn collect_snippet(workspace: &Path, rel_file: &str, line: usize) -> Option<CodeSnippet> {
    if path_is_in_kit(rel_file) {
        return None;
    }
    let abs = if Path::new(rel_file).is_absolute() {
        PathBuf::from(rel_file)
    } else {
        workspace.join(rel_file)
    };
    if !abs.is_file() || path_is_in_kit(&abs.to_string_lossy()) {
        return None;
    }
    let text = std::fs::read_to_string(&abs).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let center = line.saturating_sub(1).min(lines.len().saturating_sub(1));
    let start = center.saturating_sub(8);
    let end = (center + 9).min(lines.len());
    let mut numbered = Vec::new();
    for (idx, l) in lines[start..end].iter().enumerate() {
        numbered.push(format!("{:>4} | {l}", start + idx + 1));
    }
    Some(CodeSnippet {
        file: anonymize_text(rel_file),
        line,
        start_line: start + 1,
        code: anonymize_text(&numbered.join("\n")),
    })
}

pub(crate) fn export_diagnostic_bundle_inner(
    workspace: &Path,
    out_zip: &Path,
) -> Result<DiagnosticBundleResult, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    ensure_write_allowed(&out_zip.to_string_lossy())?;

    let log_analysis = analyze_rgl_log_inner(workspace)?;
    let diags = run_check_inner(workspace.display().to_string()).unwrap_or_default();

    let mut seen_snippets: BTreeSet<(String, usize)> = BTreeSet::new();
    let mut snippets: Vec<CodeSnippet> = Vec::new();

    for entry in &log_analysis.entries {
        if let (Some(f), Some(l)) = (&entry.uw_file, entry.uw_line) {
            if seen_snippets.insert((f.clone(), l)) {
                if let Some(s) = collect_snippet(workspace, f, l) {
                    snippets.push(s);
                }
            }
        }
    }
    for d in diags.iter().take(25) {
        let l = d.line as usize;
        if !d.file.is_empty() && l > 0 && seen_snippets.insert((d.file.clone(), l)) {
            if let Some(s) = collect_snippet(workspace, &d.file, l) {
                snippets.push(s);
            }
        }
    }

    let report_json = serde_json::json!({
        "studioVersion": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "workspaceName": workspace.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "diagnosticCount": diags.len(),
        "diagnostics": diags.iter().take(100).map(|d| serde_json::json!({
            "file": anonymize_text(&d.file),
            "line": d.line,
            "severity": d.severity,
            "code": d.code,
            "message": anonymize_text(&d.message),
        })).collect::<Vec<_>>(),
    });

    let logs_json = serde_json::json!({
        "source": log_analysis.source_path.as_deref().map(anonymize_text),
        "errorCount": log_analysis.error_count,
        "entries": log_analysis.entries.iter().map(|e| serde_json::json!({
            "severity": e.severity,
            "rawLine": anonymize_text(&e.raw_line),
            "uwFile": e.uw_file.as_deref().map(anonymize_text),
            "uwLine": e.uw_line,
            "opcode": e.opcode,
        })).collect::<Vec<_>>(),
        "rawTail": anonymize_text(&log_analysis.raw_tail),
    });

    let snippets_json = serde_json::to_string_pretty(&snippets).map_err(|e| e.to_string())?;
    let report_str = serde_json::to_string_pretty(&report_json).map_err(|e| e.to_string())?;
    let logs_str = serde_json::to_string_pretty(&logs_json).map_err(|e| e.to_string())?;

    if let Some(parent) = out_zip.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("hedef klasör oluşturulamadı: {e}"))?;
        }
    }

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("report.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(report_str.as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("logs.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(logs_str.as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("snippets.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(snippets_json.as_bytes()).map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    let bytes = buf.into_inner();
    let bytes_written = bytes.len() as u64;
    write_file_atomically(out_zip, &bytes)?;

    Ok(DiagnosticBundleResult {
        zip_path: out_zip.display().to_string(),
        error_count: log_analysis.error_count + diags.iter().filter(|d| d.severity == "error").count(),
        snippet_count: snippets.len(),
        bytes_written,
    })
}

#[tauri::command]
pub(crate) async fn analyze_rgl_log(workspace: String) -> Result<RglLogAnalysis, String> {
    tauri::async_runtime::spawn_blocking(move || analyze_rgl_log_inner(Path::new(&workspace)))
        .await
        .map_err(|e| format!("rgl log task panicked: {e}"))?
}

#[tauri::command]
pub(crate) async fn export_diagnostic_bundle(
    workspace: String,
    out_zip: String,
) -> Result<DiagnosticBundleResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_diagnostic_bundle_inner(Path::new(&workspace), Path::new(&out_zip))
    })
    .await
    .map_err(|e| format!("diagnostic bundle task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anonymizer_scrubs_user_paths_and_usernames() {
        let sample = r"Error in C:\Users\alice\Desktop\mod\main.uw and /home/bob/project/a.uw";
        let clean = anonymize_text(sample);
        assert!(!clean.contains("alice"), "got: {clean}");
        assert!(!clean.contains("bob"), "got: {clean}");
        assert!(clean.contains("<USER>"));
    }

    #[test]
    fn parse_rgl_lines_extracts_uw_file_and_line() {
        let sample = "\
Normal startup line
SCRIPT ERROR ON OPCODE 1650: Invalid Party ID at features/caravan.uw:42
WARNING: missing mesh at main.uw:12
";
        let entries = parse_rgl_log_lines(sample);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].severity, "error");
        assert_eq!(entries[0].uw_file.as_deref(), Some("features/caravan.uw"));
        assert_eq!(entries[0].uw_line, Some(42));
        assert_eq!(entries[0].opcode.as_deref(), Some("1650"));
        assert_eq!(entries[1].severity, "warning");
        assert_eq!(entries[1].uw_file.as_deref(), Some("main.uw"));
        assert_eq!(entries[1].uw_line, Some(12));
    }

    #[test]
    fn diagnostic_bundle_writes_valid_zip_without_kit_files() {
        let dir = std::env::temp_dir().join(format!("uw_crash_bundle_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("features")).unwrap();
        std::fs::write(
            dir.join("features").join("bank.uw"),
            "procedure test;\nbegin\n  // line 3\nend;\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("rgl_log.txt"),
            "SCRIPT ERROR ON OPCODE 500 at features/bank.uw:3 from C:\\Users\\secretname\\Desktop\\mod\n",
        )
        .unwrap();

        let out_zip = dir.join("support.zip");
        let res = export_diagnostic_bundle_inner(&dir, &out_zip).expect("bundle");
        assert!(out_zip.is_file());
        assert_eq!(res.snippet_count, 1);

        let file = std::fs::File::open(&out_zip).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut logs_content = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("logs.json").unwrap(), &mut logs_content)
            .unwrap();
        assert!(!logs_content.contains("secretname"));
        assert!(archive.by_name("report.json").is_ok());
        assert!(archive.by_name("snippets.json").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
