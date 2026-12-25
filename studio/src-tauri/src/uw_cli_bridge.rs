//! Thin Tauri IPC bridge for modern `uw` CLI workflows (Pascal v4, pieces,
//! live screen/HUD preview, interactive simulation, compare/balance, and
//! project metadata). Never duplicates compiler logic — always invokes the
//! single `uw` binary via `platform::locate_uw_inner`.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::platform::{ensure_text_readable, ensure_write_allowed, hide_window, locate_uw_inner};

/// Allowed `uw` subcommands for `run_cli_capture`.
const ALLOWED_SUBCOMMANDS: &[&str] = &[
    "add", "balance", "build", "check", "compare", "explain", "find", "fix", "fmt", "log", "new",
    "play", "preview", "rename", "report", "run", "test", "version", "words",
];

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectSearchHit {
    pub(crate) file: String,
    pub(crate) rel_path: String,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) text: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectSearchResult {
    pub(crate) hits: Vec<ProjectSearchHit>,
    pub(crate) truncated: bool,
    pub(crate) searched_files: usize,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CliOutput {
    pub(crate) exit_code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PieceInfo {
    pub(crate) id: String,
    pub(crate) summary: String,
    pub(crate) installed: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewIssue {
    pub(crate) screen: String,
    pub(crate) severity: String,
    pub(crate) message: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewResult {
    pub(crate) exit_code: i32,
    pub(crate) html_path: String,
    pub(crate) html: String,
    pub(crate) screens: Vec<String>,
    pub(crate) issues: Vec<PreviewIssue>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectMeta {
    pub(crate) is_pascal_v4: bool,
    pub(crate) has_lock: bool,
    pub(crate) has_pieces: bool,
    pub(crate) piece_count: usize,
    pub(crate) entry_file: String,
    pub(crate) warband_path: Option<String>,
}

pub(crate) fn validate_mod_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Mod adı boş olamaz.".into());
    }
    if name == "." || name == ".." {
        return Err("“.” ve “..” mod adı olarak kullanılamaz.".into());
    }
    if name
        .chars()
        .any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err("Mod adı geçersiz karakter içeriyor (/ \\ : * ? \" < > |).".into());
    }
    if name.ends_with('.') {
        return Err("Mod adı nokta ile bitemez.".into());
    }
    Ok(name.to_owned())
}

pub(crate) fn validate_cli_subcommand(args: &[String]) -> Result<(), String> {
    let Some(first) = args.first().map(|s| s.as_str()) else {
        return Err("uw alt komutu belirtilmedi.".into());
    };
    if !ALLOWED_SUBCOMMANDS.contains(&first) {
        return Err(format!("İzin verilmeyen uw alt komutu: {first}"));
    }
    Ok(())
}

fn run_uw(args: &[String], cwd: Option<&Path>, stdin_text: Option<&str>) -> Result<CliOutput, String> {
    let exe = locate_uw_inner()?;
    let mut cmd = Command::new(&exe);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin_text.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    if let Some(dir) = cwd {
        if !dir.as_os_str().is_empty() {
            cmd.current_dir(dir);
        }
    }
    hide_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("`uw` çalıştırılamadı ({exe}): {e}"))?;
    if let Some(input) = stdin_text {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("`uw` çıktısı beklenemedi: {e}"))?;
    Ok(CliOutput {
        exit_code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Parses `uw add` (no args) output lines into `(id, summary)` pairs.
pub(crate) fn parse_pieces_output(stdout: &str, workspace: Option<&Path>) -> Vec<PieceInfo> {
    let mut out = Vec::new();
    for raw in stdout.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with("usage:")
            || line.starts_with("Pieces")
            || line.starts_with("pieces")
            || line.ends_with(':')
        {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(id) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        let summary = parts
            .next()
            .map(str::trim)
            .unwrap_or_default()
            .trim_start_matches(['-', '—', ':'])
            .trim()
            .to_owned();
        let installed = workspace.is_some_and(|ws| {
            ws.join("pieces").join(id).is_dir()
                || ws.join("pieces").join(format!("{id}.uw")).is_file()
        });
        out.push(PieceInfo {
            id: id.to_owned(),
            summary,
            installed,
        });
    }
    out
}

/// Parses `uw preview` text output into screen names and audit issues.
pub(crate) fn parse_preview_output(stdout: &str, stderr: &str) -> (Vec<String>, Vec<PreviewIssue>) {
    let mut screens: Vec<String> = Vec::new();
    let mut issues: Vec<PreviewIssue> = Vec::new();
    let mut current_screen = String::new();

    for raw in stdout.lines().chain(stderr.lines()) {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        // Screen header lines from `uw preview`: e.g. `CalradiaLedger (3 pages): ok` or `[screen] Foo`
        if let Some((head, rest)) = line.split_once(':') {
            let head_trim = head.trim();
            let rest_trim = rest.trim();
            if head_trim.starts_with("warning")
                || head_trim.starts_with("error")
                || head_trim.starts_with("offscreen")
                || head_trim.starts_with("overlap")
                || head_trim.starts_with("black-on-dark")
            {
                let severity = if head_trim.starts_with("error") || head_trim.starts_with("offscreen") {
                    "error"
                } else {
                    "warning"
                };
                issues.push(PreviewIssue {
                    screen: current_screen.clone(),
                    severity: severity.to_owned(),
                    message: line.to_owned(),
                });
                continue;
            }
            if !head_trim.contains('/')
                && !head_trim.contains('\\')
                && !head_trim.eq_ignore_ascii_case("wrote")
                && !head_trim.eq_ignore_ascii_case("preview")
                && !head_trim.eq_ignore_ascii_case("html")
                && head_trim
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic())
            {
                let name = head_trim
                    .split_whitespace()
                    .next()
                    .unwrap_or(head_trim)
                    .to_owned();
                if !name.is_empty() && !screens.contains(&name) {
                    screens.push(name.clone());
                }
                current_screen = name;
                if rest_trim.contains("defect")
                    || rest_trim.contains("issue")
                    || rest_trim.contains("error")
                    || rest_trim.contains("warning")
                {
                    // Individual issue lines follow below.
                }
                continue;
            }
        }
        if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("!") {
            let severity = if line.to_ascii_lowercase().contains("error")
                || line.to_ascii_lowercase().contains("offscreen")
            {
                "error"
            } else {
                "warning"
            };
            issues.push(PreviewIssue {
                screen: current_screen.clone(),
                severity: severity.to_owned(),
                message: line.trim_start_matches(['-', '*', '!', ' ']).to_owned(),
            });
        }
    }
    (screens, issues)
}

fn detect_warband_exe() -> Option<String> {
    let candidates = [
        r"C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband\mb_warband.exe",
        r"C:\Program Files\Steam\steamapps\common\MountBlade Warband\mb_warband.exe",
        r"D:\SteamLibrary\steamapps\common\MountBlade Warband\mb_warband.exe",
        r"E:\SteamLibrary\steamapps\common\MountBlade Warband\mb_warband.exe",
        r"C:\GOG Games\Mount & Blade Warband\mb_warband.exe",
    ];
    for c in candidates {
        if Path::new(c).is_file() {
            return Some(c.to_owned());
        }
    }
    None
}

pub(crate) fn detect_project_meta_inner(workspace: &str) -> Result<ProjectMeta, String> {
    let root = Path::new(workspace);
    if !root.is_dir() {
        return Err(format!("Klasör bulunamadı: {workspace}"));
    }
    let has_lock = root.join("uw.lock").is_file() || root.join("order.lock").is_file();
    let toml_text = std::fs::read_to_string(root.join("uw.toml")).unwrap_or_default();
    let is_pascal_v4 = has_lock
        || toml_text.contains("native_text")
        || toml_text.contains("pascal")
        || root.join("names.uw").is_file();
    let pieces_dir = root.join("pieces");
    let piece_count = if pieces_dir.is_dir() {
        std::fs::read_dir(&pieces_dir)
            .ok()
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().is_dir() || e.path().extension().is_some_and(|x| x == "uw"))
                    .count()
            })
            .unwrap_or(0)
    } else {
        0
    };
    let entry_file = uw_core::project::entry_file(root);
    Ok(ProjectMeta {
        is_pascal_v4,
        has_lock,
        has_pieces: piece_count > 0,
        piece_count,
        entry_file,
        warband_path: detect_warband_exe(),
    })
}

/// Create a new mod using `uw new` (Pascal v4 default) / `uw new --empty` / `uw create`.
#[tauri::command]
pub(crate) async fn create_pascal_mod(
    parent_dir: String,
    name: String,
    preset: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let clean = validate_mod_name(&name)?;
        let parent = Path::new(&parent_dir);
        if !parent.is_dir() {
            return Err(format!("Üst klasör bulunamadı: {parent_dir}"));
        }
        let target = parent.join(&clean);
        let target_str = target.to_string_lossy().into_owned();
        ensure_write_allowed(&target_str)?;
        if target.join("uw.toml").is_file() || target.join("main.uw").is_file() {
            return Err(format!("Bu klasörde zaten bir UW modu var: {target_str}"));
        }
        let mode = preset.as_deref().unwrap_or("native");
        let args: Vec<String> = match mode {
            "empty" => vec!["new".into(), target_str.clone(), "--empty".into()],
            "classic" => vec!["create".into(), target_str.clone()],
            _ => vec!["new".into(), target_str.clone()],
        };
        let out = run_uw(&args, Some(parent), None)?;
        if out.exit_code != 0 {
            let detail = if !out.stderr.trim().is_empty() {
                out.stderr.trim().to_owned()
            } else {
                out.stdout.trim().to_owned()
            };
            return Err(format!(
                "Mod oluşturulamadı (çıkış {}): {}",
                out.exit_code,
                if detail.is_empty() { "bilinmeyen hata".into() } else { detail }
            ));
        }
        Ok(target_str)
    })
    .await
    .map_err(|e| format!("create_pascal_mod task panicked: {e}"))?
}

/// List built-in UW pieces via `uw add` and mark which ones are installed in `workspace`.
#[tauri::command]
pub(crate) async fn list_pieces(workspace: Option<String>) -> Result<Vec<PieceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let out = run_uw(&["add".into()], None, None)?;
        if out.exit_code != 0 && out.stdout.trim().is_empty() {
            return Err(format!("Parça listesi alınamadı: {}", out.stderr.trim()));
        }
        let ws = workspace.as_deref().filter(|s| !s.is_empty()).map(Path::new);
        Ok(parse_pieces_output(&out.stdout, ws))
    })
    .await
    .map_err(|e| format!("list_pieces task panicked: {e}"))?
}

/// Add a piece (built-in name, folder or git URL) into `workspace` via `uw add`.
#[tauri::command]
pub(crate) async fn add_piece(workspace: String, source: String) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = source.trim();
        if src.is_empty() {
            return Err("Eklenecek parça adı veya adresi boş olamaz.".into());
        }
        ensure_write_allowed(&workspace)?;
        let args = vec![
            "add".into(),
            src.to_owned(),
            "--mod".into(),
            workspace.clone(),
        ];
        run_uw(&args, Some(Path::new(&workspace)), None)
    })
    .await
    .map_err(|e| format!("add_piece task panicked: {e}"))?
}

/// Run `uw preview` into `<workspace>/target/uw-preview/index.html` and return HTML + audit summary.
#[tauri::command]
pub(crate) async fn run_preview(
    workspace: String,
    screen: Option<String>,
) -> Result<PreviewResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&workspace);
        if !root.is_dir() {
            return Err(format!("Mod klasörü bulunamadı: {workspace}"));
        }
        let html_file = root.join("target").join("uw-preview").join("index.html");
        let html_path = html_file.to_string_lossy().into_owned();
        ensure_write_allowed(&html_path)?;
        let mut args = vec!["preview".into(), workspace.clone()];
        if let Some(s) = screen.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push(s.to_owned());
        }
        args.push("--html".into());
        args.push(html_path.clone());
        let out = run_uw(&args, Some(root), None)?;
        let html = if html_file.is_file() {
            let meta = std::fs::metadata(&html_file)
                .map_err(|e| format!("Önizleme HTML okunamadı: {e}"))?;
            ensure_text_readable(&html_path, meta.len())?;
            std::fs::read_to_string(&html_file)
                .map_err(|e| format!("Önizleme HTML okunamadı: {e}"))?
        } else {
            String::new()
        };
        let (screens, issues) = parse_preview_output(&out.stdout, &out.stderr);
        Ok(PreviewResult {
            exit_code: out.exit_code,
            html_path,
            html,
            screens,
            issues,
            stdout: out.stdout,
            stderr: out.stderr,
        })
    })
    .await
    .map_err(|e| format!("run_preview task panicked: {e}"))?
}

/// Run an allow-listed `uw` subcommand and capture stdout/stderr.
#[tauri::command]
pub(crate) async fn run_cli_capture(
    args: Vec<String>,
    cwd: Option<String>,
) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_cli_subcommand(&args)?;
        let dir = cwd.as_deref().filter(|s| !s.is_empty()).map(Path::new);
        run_uw(&args, dir, None)
    })
    .await
    .map_err(|e| format!("run_cli_capture task panicked: {e}"))?
}

/// Run a deterministic `uw play` session feeding `commands` via stdin.
#[tauri::command]
pub(crate) async fn run_play_script(
    workspace: String,
    commands: Vec<String>,
    seed: Option<u64>,
) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&workspace);
        if !root.is_dir() {
            return Err(format!("Mod klasörü bulunamadı: {workspace}"));
        }
        let mut args = vec!["play".into(), workspace.clone()];
        if let Some(s) = seed {
            args.push("--seed".into());
            args.push(s.to_string());
        }
        let mut script = commands.join("\n");
        if !script.is_empty() && !script.ends_with('\n') {
            script.push('\n');
        }
        script.push_str("quit\n");
        run_uw(&args, Some(root), Some(&script))
    })
    .await
    .map_err(|e| format!("run_play_script task panicked: {e}"))?
}

/// Detect project metadata (Pascal v4 vs classic, lock files, piece count, Warband path).
#[tauri::command]
pub(crate) async fn detect_project_meta(workspace: String) -> Result<ProjectMeta, String> {
    tauri::async_runtime::spawn_blocking(move || detect_project_meta_inner(&workspace))
        .await
        .map_err(|e| format!("detect_project_meta task panicked: {e}"))?
}

/// Return project-relative paths of the modder's own / modified `.uw` files
/// (root `.uw`, `pieces/**`, `features/**`, plus any file reported by `git status`).
#[tauri::command]
pub(crate) async fn list_changed_files(workspace: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&workspace);
        if !root.is_dir() {
            return Err(format!("Klasör bulunamadı: {workspace}"));
        }
        let mut set: BTreeSet<String> = BTreeSet::new();
        // Always include root .uw/.toml files so the modder sees entry points.
        if let Ok(rd) = std::fs::read_dir(root) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if name.ends_with(".uw") || name == "uw.toml" || name.ends_with(".play") {
                            set.insert(name.to_owned());
                        }
                    }
                }
            }
        }
        // Include pieces/ and features/ subtrees.
        for sub in ["pieces", "features", "mod"] {
            let dir = root.join(sub);
            if dir.is_dir() {
                collect_rel_files(root, &dir, 0, &mut set);
            }
        }
        // If inside a git repo, include modified/untracked files too.
        if let Ok(git_bin) = crate::commands::resolve_git() {
            let mut cmd = Command::new(git_bin);
            cmd.args(["status", "--porcelain"])
                .current_dir(root)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            hide_window(&mut cmd);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        if line.len() > 3 {
                            let rel = line[3..].trim().trim_matches('"').replace('\\', "/");
                            if !rel.is_empty() && root.join(&rel).is_file() {
                                set.insert(rel);
                            }
                        }
                    }
                }
            }
        }
        Ok(set.into_iter().collect())
    })
    .await
    .map_err(|e| format!("list_changed_files task panicked: {e}"))?
}

fn collect_rel_files(root: &Path, dir: &Path, depth: usize, out: &mut BTreeSet<String>) {
    if depth > 6 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rel_files(root, &p, depth + 1, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(root) {
                let s = rel.to_string_lossy().replace('\\', "/");
                if s.ends_with(".uw") || s.ends_with(".play") || s.ends_with(".toml") {
                    out.insert(s);
                }
            }
        }
    }
}

/// Format UW source text through `uw fmt --stdin` without touching disk.
#[tauri::command]
pub(crate) async fn format_uw_text(
    workspace: Option<String>,
    file_path: String,
    content: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = Path::new(&file_path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file.uw".into());
        let args = vec!["fmt".into(), "--stdin".into(), "--name".into(), name];
        let cwd = workspace
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(Path::new)
            .filter(|p| p.is_dir());
        let out = run_uw(&args, cwd, Some(&content))?;
        if out.exit_code != 0 {
            let err = if !out.stderr.trim().is_empty() {
                out.stderr.trim().to_string()
            } else {
                out.stdout.trim().to_string()
            };
            return Err(if err.is_empty() {
                format!("uw fmt başarısız oldu (çıkış {})", out.exit_code)
            } else {
                err
            });
        }
        Ok(out.stdout)
    })
    .await
    .map_err(|e| format!("format task panicked: {e}"))?
}

/// Run `uw fix imports` (dry-run or `--write`) against the open workspace.
#[tauri::command]
pub(crate) async fn fix_project_imports(
    workspace: String,
    write: bool,
) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ws = Path::new(&workspace);
        if !ws.is_dir() {
            return Err(format!("Mod klasörü bulunamadı: {workspace}"));
        }
        let mut args = vec!["fix".into(), "imports".into(), workspace.clone()];
        if write {
            args.push("--write".into());
        }
        run_uw(&args, Some(ws), None)
    })
    .await
    .map_err(|e| format!("fix imports task panicked: {e}"))?
}

/// Preview (`apply = false` -> `--list`) or apply (`apply = true` -> `--yes`) `uw rename`.
#[tauri::command]
pub(crate) async fn rename_record(
    workspace: String,
    record: String,
    new_name: String,
    apply: bool,
) -> Result<CliOutput, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ws = Path::new(&workspace);
        if !ws.is_dir() {
            return Err(format!("Mod klasörü bulunamadı: {workspace}"));
        }
        let rec = record.trim();
        let next = new_name.trim();
        if rec.is_empty() || next.is_empty() {
            return Err("Eski ve yeni kayıt adları boş olamaz.".into());
        }
        if rec.starts_with('-') || next.starts_with('-') {
            return Err("Kayıt adı '-' ile başlayamaz.".into());
        }
        let flag = if apply { "--yes" } else { "--list" };
        let args = vec![
            "rename".into(),
            rec.to_string(),
            next.to_string(),
            workspace.clone(),
            flag.into(),
        ];
        run_uw(&args, Some(ws), None)
    })
    .await
    .map_err(|e| format!("rename record task panicked: {e}"))?
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn find_match_column(line: &str, needle_lower: &str, whole_word: bool) -> Option<usize> {
    if needle_lower.is_empty() {
        return None;
    }
    let hay_lower = line.to_lowercase();
    let mut offset = 0usize;
    while let Some(pos) = hay_lower[offset..].find(needle_lower) {
        let abs = offset + pos;
        if !whole_word {
            return Some(abs + 1);
        }
        let bytes = hay_lower.as_bytes();
        let left_ok = abs == 0 || !is_word_byte(bytes[abs - 1]);
        let end = abs + needle_lower.len();
        let right_ok = end >= bytes.len() || !is_word_byte(bytes[end]);
        if left_ok && right_ok {
            return Some(abs + 1);
        }
        offset = abs + 1;
        if offset >= hay_lower.len() {
            break;
        }
    }
    None
}

/// Fast project-wide search over `.uw` sources and `languages/**/*.csv` files.
pub(crate) fn find_in_project_inner(
    workspace: &Path,
    query: &str,
    part: bool,
) -> Result<ProjectSearchResult, String> {
    if !workspace.is_dir() {
        return Err(format!("Mod klasörü bulunamadı: {}", workspace.display()));
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(ProjectSearchResult {
            hits: Vec::new(),
            truncated: false,
            searched_files: 0,
        });
    }
    const MAX_HITS: usize = 400;
    const MAX_FILES: usize = 4000;
    const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

    let needle_lower = trimmed.to_lowercase();
    let whole_word = !part;
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
        if depth > 8 || out.len() >= MAX_FILES {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if out.len() >= MAX_FILES {
                return;
            }
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if matches!(
                    name.as_str(),
                    ".git" | "target" | "node_modules" | ".uw-studio" | ".evrim" | "__pycache__"
                ) || name.starts_with('.')
                {
                    continue;
                }
                walk(&p, depth + 1, out);
            } else if p.is_file() {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "uw" | "csv" | "toml" | "ini") {
                    out.push(p);
                }
            }
        }
    }
    walk(workspace, 0, &mut files);
    files.sort();

    let mut hits = Vec::new();
    let mut truncated = files.len() >= MAX_FILES;
    let mut searched_files = 0usize;

    for file in files {
        let Ok(meta) = std::fs::metadata(&file) else {
            continue;
        };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        searched_files += 1;
        let rel_path = file
            .strip_prefix(workspace)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let abs_str = file.display().to_string();
        for (idx, line) in text.lines().enumerate() {
            if let Some(col) = find_match_column(line, &needle_lower, whole_word) {
                let snippet = line.trim();
                let clipped = if snippet.len() > 200 {
                    format!("{}…", &snippet[..200])
                } else {
                    snippet.to_string()
                };
                hits.push(ProjectSearchHit {
                    file: abs_str.clone(),
                    rel_path: rel_path.clone(),
                    line: idx + 1,
                    column: col,
                    text: clipped,
                });
                if hits.len() >= MAX_HITS {
                    truncated = true;
                    break;
                }
            }
        }
        if hits.len() >= MAX_HITS {
            break;
        }
    }

    Ok(ProjectSearchResult {
        hits,
        truncated,
        searched_files,
    })
}

#[tauri::command]
pub(crate) async fn find_in_project(
    workspace: String,
    query: String,
    part: Option<bool>,
) -> Result<ProjectSearchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        find_in_project_inner(Path::new(&workspace), &query, part.unwrap_or(true))
    })
    .await
    .map_err(|e| format!("find task panicked: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_mod_name_rejects_bad_inputs() {
        assert!(validate_mod_name("").is_err());
        assert!(validate_mod_name("   ").is_err());
        assert!(validate_mod_name(".").is_err());
        assert!(validate_mod_name("..").is_err());
        assert!(validate_mod_name("a/b").is_err());
        assert!(validate_mod_name("a\\b").is_err());
        assert!(validate_mod_name("mod.").is_err());
        assert_eq!(validate_mod_name("  tuccar-modu  ").unwrap(), "tuccar-modu");
    }

    #[test]
    fn validate_cli_subcommand_enforces_allowlist() {
        assert!(validate_cli_subcommand(&[]).is_err());
        assert!(validate_cli_subcommand(&["rm".into()]).is_err());
        assert!(validate_cli_subcommand(&["compare".into(), ".".into()]).is_ok());
        assert!(validate_cli_subcommand(&["balance".into()]).is_ok());
        assert!(validate_cli_subcommand(&["test".into(), ".".into()]).is_ok());
        assert!(validate_cli_subcommand(&["run".into(), "--windowed".into()]).is_ok());
    }

    #[test]
    fn parse_pieces_output_reads_ids_and_summaries() {
        let sample = "\
bank       Deposit and withdraw gold at town banks
ledger     Three-tab Calradia trade & caravan ledger
usage: uw add ...
";
        let pieces = parse_pieces_output(sample, None);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].id, "bank");
        assert!(pieces[0].summary.contains("Deposit"));
        assert!(!pieces[0].installed);
        assert_eq!(pieces[1].id, "ledger");
    }

    #[test]
    fn parse_preview_output_extracts_screens_and_issues() {
        let stdout = "\
CalradiaLedger (3 pages): 1 defect(s)
  - overlap: button overlaps header
TryBreathBar: ok
wrote target/uw-preview/index.html
";
        let (screens, issues) = parse_preview_output(stdout, "");
        assert_eq!(screens, vec!["CalradiaLedger", "TryBreathBar"]);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].screen, "CalradiaLedger");
        assert!(issues[0].message.contains("overlap"));
    }

    #[test]
    fn detect_project_meta_distinguishes_pascal_and_classic() {
        let dir = std::env::temp_dir().join(format!("uw_studio_meta_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pieces").join("bank")).unwrap();
        std::fs::write(dir.join("uw.toml"), "native_text = 4\n").unwrap();
        std::fs::write(dir.join("main.uw"), "").unwrap();

        let meta = detect_project_meta_inner(&dir.to_string_lossy()).unwrap();
        assert!(meta.is_pascal_v4);
        assert!(meta.has_pieces);
        assert_eq!(meta.piece_count, 1);
        assert_eq!(meta.entry_file, "main.uw");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_in_project_scans_uw_and_csv_with_whole_word_and_part_modes() {
        let dir = std::env::temp_dir().join(format!("uw_studio_find_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("features")).unwrap();
        std::fs::create_dir_all(dir.join("languages").join("tr")).unwrap();
        std::fs::write(
            dir.join("features").join("bank.uw"),
            "procedure open_bank;\nbegin\n  // bank_gold_total\nend;\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("languages").join("tr").join("game_strings.csv"),
            "str_bank|Şehir Bankası\n",
        )
        .unwrap();

        let part = find_in_project_inner(&dir, "bank", true).expect("part search");
        assert_eq!(part.hits.len(), 3);
        assert_eq!(part.searched_files, 2);

        let whole = find_in_project_inner(&dir, "open_bank", false).expect("whole search");
        assert_eq!(whole.hits.len(), 1);
        assert_eq!(whole.hits[0].rel_path, "features/bank.uw");
        assert_eq!(whole.hits[0].line, 1);

        let no_partial = find_in_project_inner(&dir, "bank", false).expect("whole bank");
        assert!(no_partial.hits.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
