//! `uw tried <name> pass|fail "<note>"` — record one in-game trial outcome in
//! `docs/CHECKUP.md` (ROADMAP L-K3). This is the write half of the pair whose
//! read half is `tries.rs` (which never writes).
//!
//! Contract:
//! - Exactly one formatted line is appended at the end of the CHECKUP file:
//!   `- tried <name> (<pass|fail>): <note>`. Nothing already in the file
//!   changes — the owner's hand-written text is kept byte for byte, in its
//!   own line ending, and a note/name can never inject extra lines (any
//!   control character, newline included, is refused before anything is
//!   written).
//! - The target is `--file <path>` when given, otherwise the first
//!   `docs/CHECKUP.md` found walking up from the current folder. A missing
//!   target is an error: `uw tried` only ever appends to an existing file,
//!   it never creates one (a mistyped path must not silently invent a file).
//! - The write is atomic, by the project's storage rule (the `rename.rs`
//!   pattern): the new content goes to a sibling temp file opened with
//!   `create_new` (a stray temp from an earlier run is refused, never
//!   written through), is flushed with `sync_all`, then renamed over the
//!   CHECKUP file in one step. Any failure — unreadable or non-UTF-8 target,
//!   blocked temp, failed rename — leaves the CHECKUP file byte-identical
//!   and cleans up only the temp this run created. A read-only target keeps
//!   its read-only bit (cleared only for the rename, then restored).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: uw tried <name> pass|fail \"<note>\" [--file <CHECKUP.md>]";

pub fn cmd(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let (name, outcome, note, file) = parse(args)?;
    let cwd = std::env::current_dir().map_err(|e| format!("current folder: {e}"))?;
    let path = resolve_target(&cwd, file)?;
    let line = format!("- tried {name} ({outcome}): {note}");
    append_line(&path, &line)?;
    Ok(format!("recorded: {line}\n  in {}\n", path.display()))
}

/// Splits `args` into the trial name, the normalized outcome, the note (every
/// remaining word, joined like `uw tries` joins a pasted error) and the
/// optional `--file` target. Validation happens here, before any file is
/// touched, so a refused command provably writes nothing.
fn parse(args: &[String]) -> Result<(String, &'static str, String, Option<PathBuf>), String> {
    let mut file: Option<PathBuf> = None;
    let mut words: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--file" {
            match it.next() {
                Some(path) => file = Some(PathBuf::from(path)),
                None => return Err("--file needs a path".to_owned()),
            }
        } else if let Some(path) = arg.strip_prefix("--file=") {
            if path.is_empty() {
                return Err("--file needs a path".to_owned());
            }
            file = Some(PathBuf::from(path));
        } else if arg.starts_with("--") {
            return Err(format!("unknown option {arg}; {USAGE}"));
        } else {
            words.push(arg.clone());
        }
    }
    let Some(name) = words.first() else {
        return Err(USAGE.to_owned());
    };
    let name = one_line("trial name", name)?;
    if name.starts_with('-') {
        return Err(format!(
            "trial name '{name}' may not start with '-'; {USAGE}"
        ));
    }
    let Some(outcome_word) = words.get(1) else {
        return Err(USAGE.to_owned());
    };
    let outcome = match outcome_word.trim().to_ascii_lowercase().as_str() {
        "pass" => "pass",
        "fail" => "fail",
        other => {
            return Err(format!(
                "outcome must be pass or fail, not '{other}'; {USAGE}"
            ))
        }
    };
    if words.len() < 3 {
        return Err(format!("missing outcome note; {USAGE}"));
    }
    let joined = words[2..].join(" ");
    let note = one_line("note", &joined)?;
    Ok((name.to_owned(), outcome, note.to_owned(), file))
}

/// Trims `value` and refuses anything that could break the one-line append:
/// empty text, or any control character (a newline in the note would forge
/// extra CHECKUP lines).
fn one_line<'a>(what: &str, value: &'a str) -> Result<&'a str, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(format!("{what} is empty; {USAGE}"));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!(
            "{what} must be a single line without control characters"
        ));
    }
    Ok(value)
}

/// `--file` when given (it must already exist as a file), else the first
/// `docs/CHECKUP.md` walking up from `cwd`. Never invents a path to create.
fn resolve_target(cwd: &Path, file: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(file) = file {
        let path = if file.is_absolute() {
            file
        } else {
            cwd.join(file)
        };
        if !path.is_file() {
            return Err(format!(
                "{}: no such file (nothing was created; uw tried only appends to an existing CHECKUP file)",
                path.display()
            ));
        }
        return Ok(path);
    }
    for ancestor in cwd.ancestors() {
        let candidate = ancestor.join("docs").join("CHECKUP.md");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "no docs/CHECKUP.md found from {} upward; run it inside the project or pass --file <path>",
        cwd.display()
    ))
}

/// Appends `line` after the file's current content — the content itself is
/// carried over unchanged, only the line-ending gap (when the file does not
/// end with a newline) and the line itself are added — then replaces the
/// file atomically. An unreadable or non-UTF-8 target fails here, before
/// any temp file exists.
fn append_line(path: &Path, line: &str) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    out.push_str(line);
    out.push_str(newline);
    write_atomic(path, &out)
}

/// The project's atomic replace (see `rename.rs::write_atomic`): write beside
/// the target, sync, rename over it. `create_new` means a stray temp is
/// refused rather than overwritten, and is left exactly as found.
fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;

    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return Err(format!("{}: no file name to write beside", path.display()));
    };
    let temp = path.with_file_name(format!("{file_name}.uw-tried-tmp"));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| {
            format!(
                "{}: {e} (remove it if an earlier uw tried run left it; {} is unchanged)",
                temp.display(),
                path.display()
            )
        })?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "{}: {e} ({} is unchanged)",
            temp.display(),
            path.display()
        ));
    }
    // Windows refuses to replace a read-only file. That bit is cleared only for the length of the
    // replace, then put back, so a marker the user set is not silently lost.
    let was_read_only = fs::metadata(path).is_ok_and(|meta| meta.permissions().readonly());
    let set_read_only = |read_only: bool| {
        let mut permissions = fs::metadata(path).ok()?.permissions();
        permissions.set_readonly(read_only);
        fs::set_permissions(path, permissions).ok()
    };
    if was_read_only {
        set_read_only(false);
    }
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        if was_read_only {
            set_read_only(true);
        }
        format!("{}: {e} ({} is unchanged)", path.display(), path.display())
    })?;
    if was_read_only {
        set_read_only(true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw_tried_{tag}_{}_{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("docs")).unwrap();
        dir
    }

    #[test]
    fn append_keeps_existing_bytes_and_adds_one_line() {
        let dir = tempdir("append");
        let path = dir.join("docs/CHECKUP.md");
        // No trailing newline, CRLF endings: the gap and the line use CRLF,
        // every prior byte stays.
        fs::write(&path, "# trials\r\n- **Sonuç:** eski satır").unwrap();
        append_line(&path, "- tried mill (fail): seçenek yok").unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            "# trials\r\n- **Sonuç:** eski satır\r\n- tried mill (fail): seçenek yok\r\n"
                .as_bytes()
                .to_vec()
        );
        assert!(
            !dir.join("docs/CHECKUP.md.uw-tried-tmp").exists(),
            "no temp is left behind"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_blocked_temp_leaves_the_file_and_the_stray_temp_untouched() {
        let dir = tempdir("blocked");
        let path = dir.join("docs/CHECKUP.md");
        let temp = dir.join("docs/CHECKUP.md.uw-tried-tmp");
        fs::write(&path, "original\n").unwrap();
        fs::write(&temp, "stray from an earlier run\n").unwrap();
        let err = append_line(&path, "- tried mill (pass): ok").unwrap_err();
        assert!(err.contains("unchanged"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "original\n");
        assert_eq!(
            fs::read_to_string(&temp).unwrap(),
            "stray from an earlier run\n",
            "the stray temp is never written through"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_non_utf8_target_fails_before_any_write() {
        let dir = tempdir("utf8");
        let path = dir.join("docs/CHECKUP.md");
        let bytes: &[u8] = b"# trials\n\xff\xfe not utf-8\n";
        fs::write(&path, bytes).unwrap();
        assert!(append_line(&path, "- tried mill (pass): ok").is_err());
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes.to_vec(),
            "byte-identical after the failure"
        );
        assert!(
            !dir.join("docs/CHECKUP.md.uw-tried-tmp").exists(),
            "no temp was created"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_validates_before_any_file_is_touched() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let (name, outcome, note, file) = parse(&args(&["mill", "pass", "ok"])).unwrap();
        assert_eq!(
            (name.as_str(), outcome, note.as_str()),
            ("mill", "pass", "ok")
        );
        assert!(file.is_none());
        let (name, outcome, note, _) = parse(&args(&["mill", "FAIL", "seçenek", "yok"])).unwrap();
        assert_eq!(
            (name.as_str(), outcome, note.as_str()),
            ("mill", "fail", "seçenek yok")
        );
        assert!(parse(&args(&[])).is_err(), "no name is a usage error");
        assert!(
            parse(&args(&["mill"])).is_err(),
            "no outcome is a usage error"
        );
        assert!(
            parse(&args(&["mill", "passed", "ok"])).is_err(),
            "the outcome is exactly pass|fail"
        );
        assert!(
            parse(&args(&["mill", "pass"])).is_err(),
            "the note is required"
        );
        assert!(
            parse(&args(&["mill", "pass", "  "])).is_err(),
            "an empty note is refused"
        );
        assert!(
            parse(&args(&["mill\nx", "pass", "ok"])).is_err(),
            "a newline cannot forge CHECKUP lines"
        );
        assert!(
            parse(&args(&["-mill", "pass", "ok"])).is_err(),
            "a dash-led name is refused"
        );
        assert!(
            parse(&args(&["mill", "pass", "ok", "--bogus"])).is_err(),
            "unknown options are refused"
        );
        assert!(
            parse(&args(&["mill", "pass", "ok", "--file"])).is_err(),
            "--file needs its path"
        );
    }

    #[test]
    fn resolve_walks_up_and_never_invents_a_file() {
        let dir = tempdir("resolve");
        let checkup = dir.join("docs/CHECKUP.md");
        fs::write(&checkup, "x\n").unwrap();
        let deep = dir.join("a/b");
        fs::create_dir_all(&deep).unwrap();
        assert_eq!(resolve_target(&deep, None).unwrap(), checkup);
        let missing = dir.join("docs/NOPE.md");
        assert!(resolve_target(&dir, Some(missing.clone())).is_err());
        assert!(!missing.exists(), "a refused --file creates nothing");
        let _ = fs::remove_dir_all(&dir);
    }
}
