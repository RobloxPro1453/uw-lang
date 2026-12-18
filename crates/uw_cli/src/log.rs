//! `uw log`: reads Warband's `rgl_log.txt` and points every script error of the last game session at the
//! UW line that made it.
//!
//! The game writes lines like `At script: equip_best_melee_weapon. SCRIPT ERROR ON OPCODE 23: Invalid Script
//! Parameter ID: 2; LINE NO: 2:` (seen in the open-source mods' own notes, `docs/KNOWLEDGE.md` > `uw log`).
//! `uw build` of a core project leaves a source map ([`crate::core_build::sourcemap_json`]): per `fn` script
//! its file and line and, per operation, the opcode and the UW line. The error's script name finds the
//! script; `LINE NO` and the opcode find the operation. Whether `LINE NO` counts from 0 or from 1 is not
//! proven, so both places are tried and only one whose opcode is the logged one is taken.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use crate::core_build::{self, Problem};

/// One script error or warning the game logged.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogError {
    /// The `At script:` names the game gave it, as logged, without a `script_` tag.
    pub chain: Vec<String>,
    pub warning: bool,
    pub opcode: u64,
    /// The engine's words (`Invalid Troop ID: 99999`).
    pub message: String,
    pub line_no: Option<usize>,
}

impl LogError {
    /// The error as the game wrote it, for the `help:` line.
    pub fn as_logged(&self) -> String {
        let kind = if self.warning { "WARNING" } else { "ERROR" };
        let mut out = format!("SCRIPT {kind} ON OPCODE {}: {}", self.opcode, self.message);
        if let Some(n) = self.line_no {
            out.push_str(&format!("; LINE NO: {n}"));
        }
        for script in &self.chain {
            out.push_str(&format!(" At script: {script}."));
        }
        out
    }
}

/// Every script error in a log text, in order (one line may hold several).
///
/// The game names the script with `At script: NAME.` records. Real logs quoted in the mods put them on the
/// line after the error (`…; LINE NO: 1:` then `At script: equip_best_melee_weapon. SCRIPT ERROR …`), so the
/// records that follow an error, up to the next error, are that error's; records before the first error go
/// to the first error. The order of several records is not proven: [`locate`] tries every name.
pub fn parse_log(text: &str) -> Vec<LogError> {
    let mut found: Vec<LogError> = Vec::new();
    let mut leading: Vec<String> = Vec::new();
    let mut rest = text;
    loop {
        let next = match (rest.find("SCRIPT ERROR ON OPCODE "), rest.find("SCRIPT WARNING ON OPCODE ")) {
            (Some(e), Some(w)) if w < e => Some((w, true, "SCRIPT WARNING ON OPCODE ".len())),
            (Some(e), _) => Some((e, false, "SCRIPT ERROR ON OPCODE ".len())),
            (None, Some(w)) => Some((w, true, "SCRIPT WARNING ON OPCODE ".len())),
            (None, None) => None,
        };
        let before = &rest[..next.map_or(rest.len(), |(at, _, _)| at)];
        let names = scripts_in(before);
        match found.last_mut() {
            Some(last) => last.chain.extend(names),
            None => leading.extend(names),
        }
        let Some((at, warning, len)) = next else { break };
        let after = &rest[at + len..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let Ok(opcode) = after[..digits].parse::<u64>() else {
            rest = after;
            continue;
        };
        let body = after[digits..].trim_start_matches(':').trim_start();
        // The error's own text ends at its line's end or where a next record starts.
        let end = ["\n", "SCRIPT ERROR ON OPCODE ", "SCRIPT WARNING ON OPCODE ", "At script: "]
            .iter()
            .filter_map(|marker| body.find(marker))
            .min()
            .unwrap_or(body.len());
        let own = body[..end].trim_end();
        let (message, line_no) = match own.find("; LINE NO:") {
            Some(i) => {
                let n = own[i + "; LINE NO:".len()..].trim_start();
                let digits = n.chars().take_while(char::is_ascii_digit).count();
                (own[..i].to_owned(), n[..digits].parse().ok())
            }
            None => (own.trim_end_matches([';', ':']).to_owned(), None),
        };
        let chain = if found.is_empty() { std::mem::take(&mut leading) } else { Vec::new() };
        found.push(LogError { chain, warning, opcode, message: message.trim().to_owned(), line_no });
        rest = &body[end..];
    }
    found
}

/// The `At script: NAME.` names in a stretch of log text.
fn scripts_in(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("At script: ") {
        let after = &rest[i + "At script: ".len()..];
        let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if !name.is_empty() {
            names.push(name.strip_prefix("script_").unwrap_or(&name).to_owned());
        }
        rest = &after[name.len()..];
    }
    names
}

/// One `fn` script of the source map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapScript {
    pub file: String,
    pub line: u32,
    /// (operation, opcode if the atlas knew it, UW line or 0).
    pub ops: Vec<(String, Option<u64>, u32)>,
}

/// Reads a source map written by `uw build` ([`core_build::sourcemap_json`]).
pub fn parse_sourcemap(text: &str) -> Result<BTreeMap<String, MapScript>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("source map: {e}"))?;
    let mut scripts = BTreeMap::new();
    for script in value["scripts"].as_array().into_iter().flatten() {
        let Some(name) = script["script"].as_str() else { continue };
        let mut ops = Vec::new();
        for op in script["ops"].as_array().into_iter().flatten() {
            // The map `uw build` writes holds `[name, opcode|null, uw_line]` per operation; a
            // hand-edited map that breaks that shape is an error here, not a silent ""/0 entry
            // that `locate` would then misattribute to the wrong UW line.
            let Some(parts) = op.as_array().filter(|parts| parts.len() >= 3) else {
                return Err(format!("source map: script `{name}` has a malformed ops entry (expected [name, opcode, line])"));
            };
            let Some(op_name) = parts[0].as_str() else {
                return Err(format!("source map: script `{name}` has a malformed ops entry (operation name is not text)"));
            };
            ops.push((op_name.to_owned(), parts[1].as_u64(), parts[2].as_u64().unwrap_or(0) as u32));
        }
        scripts.insert(
            name.to_owned(),
            MapScript {
                file: script["file"].as_str().unwrap_or_default().to_owned(),
                line: script["line"].as_u64().unwrap_or(0) as u32,
                ops,
            },
        );
    }
    Ok(scripts)
}

/// Where one logged error points in UW: the file, the line and the notes for its `help:` lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub op: Option<String>,
    pub notes: Vec<String>,
}

/// The UW place of an error, or `None` when its script is not one of this mod's `fn`s.
pub fn locate(error: &LogError, map: &BTreeMap<String, MapScript>) -> Option<Place> {
    // Of the scripts the game named, the one whose operation at LINE NO is the logged opcode; else the first
    // of this mod's scripts among them.
    let ours: Vec<&MapScript> = error.chain.iter().filter_map(|name| map.get(name)).collect();
    let (script, hits) = ours
        .iter()
        .map(|script| (*script, hits_in(script, error)))
        .find(|(_, hits)| !hits.is_empty())
        .or_else(|| ours.first().map(|script| (*script, Vec::new())))?;
    let mut notes = Vec::new();
    let (op, line) = match hits.first() {
        Some((op, line)) => (Some(op.clone()), *line),
        None => {
            notes.push(format!(
                "no operation of this build matches opcode {} at LINE NO {}: the mod may have been rebuilt since; showing the fn",
                error.opcode,
                error.line_no.map_or("?".to_owned(), |n| n.to_string())
            ));
            (None, script.line)
        }
    };
    if let Some((_, other)) = hits.get(1) {
        notes.push(format!("or line {other} (the game's LINE NO fits two operations here)"));
    }
    Some(Place { file: script.file.clone(), line, op, notes })
}

/// `LINE NO` as a 0-based and as a 1-based operation index of `script`: each place whose opcode is the
/// logged one and that has a UW line, as (operation, line).
fn hits_in(script: &MapScript, error: &LogError) -> Vec<(String, u32)> {
    let mut hits: Vec<(String, u32)> = Vec::new();
    if let Some(n) = error.line_no {
        for index in [Some(n), n.checked_sub(1)].into_iter().flatten() {
            if let Some((op, code, line)) = script.ops.get(index) {
                if *code == Some(error.opcode) && *line > 0 && !hits.iter().any(|(_, l)| l == line) {
                    hits.push((op.clone(), *line));
                }
            }
        }
    }
    hits
}

/// The report `uw log` prints: one drawn error per distinct UW error, then the errors from elsewhere.
pub fn report(log: &str, log_name: &str, map: &BTreeMap<String, MapScript>, read: &dyn Fn(&str) -> Option<String>) -> String {
    let errors = parse_log(log);
    if errors.is_empty() {
        return format!("{log_name}: no script errors in the last game session\n");
    }
    // The same error is usually logged again every time the code runs: count it once.
    let mut seen: Vec<(LogError, usize)> = Vec::new();
    for error in errors {
        match seen.iter_mut().find(|(e, _)| *e == error) {
            Some((_, n)) => *n += 1,
            None => seen.push((error, 1)),
        }
    }
    let mut texts: BTreeMap<String, Option<Arc<str>>> = BTreeMap::new();
    let mut ours = Vec::new();
    let mut others = Vec::new();
    // The kit's trap notes for the operation the opcode stands for and the scripts the game named,
    // each trap once in the whole report.
    let mut notes = crate::anlam::TrapNotes::default();
    for (error, count) in &seen {
        let mut names: Vec<String> = crate::anlam::op_name(error.opcode).map(str::to_owned).into_iter().collect();
        names.extend(error.chain.iter().map(|script| format!("script_{script}")));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        match locate(error, map) {
            Some(place) => {
                let text = texts.entry(place.file.clone()).or_insert_with(|| read(&place.file).map(Arc::from)).clone();
                let mut help = vec![format!("the game wrote: {}", error.as_logged())];
                if error.chain.len() > 1 {
                    help.push(format!("scripts the game named: {}", error.chain.join(", ")));
                }
                if *count > 1 {
                    help.push(format!("logged {count} times"));
                }
                help.extend(place.notes);
                let op = place.op.map(|op| format!(" ({op})")).unwrap_or_default();
                let problem = Problem {
                    path: Some(place.file),
                    line: place.line,
                    code: "uw",
                    severity: if error.warning {
                        uw_diag::Severity::Warning
                    } else {
                        uw_diag::Severity::Error
                    },
                    message: format!("in game: {}{op}", error.message),
                    help: Some(help.join("\n")),
                    span: None,
                    text,
                };
                let drawn = problem.render();
                ours.push(notes.attach_with(drawn, &names));
            }
            None => {
                let times = if *count > 1 { format!(" ({count} times)") } else { String::new() };
                others.push(notes.attach_with(format!("  {}{times}", error.as_logged()), &names));
            }
        }
    }
    let mut out = format!(
        "{log_name}: {} script error(s) in the last game session, {} from this mod's UW code\n\n",
        seen.len(),
        ours.len()
    );
    for drawn in &ours {
        out.push_str(drawn);
        out.push_str("\n\n");
    }
    if !others.is_empty() {
        out.push_str("not from this mod's UW code (Native, the kit or another mod):\n");
        for line in &others {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The report when the project has no source map yet: one plain line naming the mod and the build
/// command, then every script error as the game wrote it (there is no `.uw` line to point at).
pub fn report_unmapped(log: &str, log_name: &str, mod_name: &str, build_cmd: &str) -> String {
    let mut out = format!(
        "{mod_name}: no source map yet; build the mod once with `{build_cmd}`, then run `uw log` again to see .uw lines. Showing the raw errors:\n"
    );
    let errors = parse_log(log);
    if errors.is_empty() {
        out.push_str(&format!("{log_name}: no script errors in the last game session\n"));
        return out;
    }
    // The same error is usually logged again every time the code runs: count it once.
    let mut seen: Vec<(LogError, usize)> = Vec::new();
    for error in errors {
        match seen.iter_mut().find(|(e, _)| *e == error) {
            Some((_, n)) => *n += 1,
            None => seen.push((error, 1)),
        }
    }
    out.push_str(&format!(
        "\n{log_name}: {} script error(s) in the last game session (raw, not mapped to .uw lines)\n",
        seen.len()
    ));
    let mut notes = crate::anlam::TrapNotes::default();
    for (error, count) in &seen {
        let mut names: Vec<String> = crate::anlam::op_name(error.opcode).map(str::to_owned).into_iter().collect();
        names.extend(error.chain.iter().map(|script| format!("script_{script}")));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let times = if *count > 1 { format!(" ({count} times)") } else { String::new() };
        out.push_str(&notes.attach_with(format!("  {}{times}", error.as_logged()), &names));
        out.push('\n');
    }
    out
}

/// The folder as a plain relative path for the `uw build ...` hint (the project's own folder when
/// the command was run from inside it).
fn shown_dir(dir: &Path) -> String {
    let cwd = std::env::current_dir().ok().and_then(|d| d.canonicalize().ok()).map(|d| {
        let text = d.to_string_lossy().to_string();
        match text.strip_prefix(r"\\?\") {
            Some(plain) => PathBuf::from(plain),
            None => d,
        }
    });
    if let Some(cwd) = cwd {
        if let Ok(rel) = dir.strip_prefix(&cwd) {
            let rel = rel.display().to_string().replace('\\', "/");
            return if rel.is_empty() { ".".to_owned() } else { rel };
        }
    }
    dir.display().to_string().replace('\\', "/")
}

/// `uw log [folder] [--modules <Warband/Modules>] [--file <rgl_log.txt>] [--map <sourcemap.json>]`.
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
    let mut folder: Option<PathBuf> = None;
    let mut modules: Option<PathBuf> = None;
    let mut file: Option<PathBuf> = None;
    let mut map: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| it.next().map(PathBuf::from).ok_or(format!("{flag} needs a path"));
        match arg.as_str() {
            "--modules" => modules = Some(value("--modules")?),
            "--file" => file = Some(value("--file")?),
            "--map" => map = Some(value("--map")?),
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other if folder.is_none() => folder = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument {other}")),
        }
    }
    // From inside the project (root or any subfolder) the root is found the way `uw build` finds it.
    let dir = core_build::project_dir(&crate::enter_home(folder.as_deref().unwrap_or(Path::new(".")))?)?;
    let mod_name = core_build::mod_name(&dir);
    let map_path = map.unwrap_or_else(|| core_build::sourcemap_path(&dir, &mod_name));
    let log_path = match file {
        Some(file) => file,
        None => rgl_log_path(modules)?,
    };
    let bytes = fs::read(&log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
    // The game writes the log in the system code page; any non-UTF-8 byte is shown as `?`.
    let log = String::from_utf8_lossy(&bytes);
    let map_text = match fs::read_to_string(&map_path) {
        Ok(text) => Some(text),
        // Without a map (the mod was not built yet) the log is still worth reading: show its errors
        // raw, with the exact command that writes the map.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", map_path.display())),
    };
    let Some(map_text) = map_text else {
        let build_cmd = format!("uw build {}", shown_dir(&dir));
        return Ok(report_unmapped(&log, "rgl_log.txt", &mod_name, &build_cmd));
    };
    let scripts = parse_sourcemap(&map_text)?;
    let read = |file: &str| fs::read_to_string(dir.join(file)).ok();
    Ok(report(&log, "rgl_log.txt", &scripts, &read))
}

/// `rgl_log.txt` sits in the Warband folder, next to `Modules` (from `--modules` or the build's own search).
fn rgl_log_path(modules: Option<PathBuf>) -> Result<PathBuf, String> {
    let modules = modules
        .or_else(crate::build::find_modules)
        .ok_or("Warband's Modules folder not found; pass --modules <folder> or --file <rgl_log.txt>")?;
    let warband = modules
        .parent()
        .ok_or_else(|| format!("{}: the Modules folder has no parent (Warband) folder", modules.display()))?;
    Ok(warband.join("rgl_log.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_at_script_records_after_an_error_are_its_own() {
        // As quoted from real logs in the mods: each error, then the script it was in on the next line.
        let errors = parse_log(
            "SCRIPT ERROR ON OPCODE 23: Invalid Script Parameter ID: 1; LINE NO: 1: \n\
             At script: equip_best_melee_weapon. SCRIPT ERROR ON OPCODE 23: Invalid Script Parameter ID: 2; LINE NO: 2: \n\
             At script: script_equip_best_melee_weapon.\n\
             noise\n\
             SCRIPT WARNING ON OPCODE 1689: Invalid Agent ID: 0; LINE NO: 64:\n\
             At script: battlegroup_get_attack_destination. At script: battlegroup_get_attack_destination.\n",
        );
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert_eq!(errors[0].chain, vec!["equip_best_melee_weapon"]);
        assert_eq!((errors[0].opcode, errors[0].line_no, errors[0].warning), (23, Some(1), false));
        assert_eq!(errors[0].message, "Invalid Script Parameter ID: 1");
        assert_eq!(errors[1].chain, vec!["equip_best_melee_weapon"]);
        assert_eq!((errors[1].message.as_str(), errors[1].line_no), ("Invalid Script Parameter ID: 2", Some(2)));
        assert!(errors[2].warning);
        assert_eq!(errors[2].chain, vec!["battlegroup_get_attack_destination"; 2]);
        assert_eq!((errors[2].opcode, errors[2].line_no), (1689, Some(64)));
        // Records before the first error belong to it.
        let lead = parse_log("At script: a. SCRIPT ERROR ON OPCODE 1: x; LINE NO: 0:\n");
        assert_eq!(lead[0].chain, vec!["a"]);
    }

    fn map() -> BTreeMap<String, MapScript> {
        let ops = vec![
            ("store_script_param".to_owned(), Some(23), 3),
            ("party_get_num_companion_stacks".to_owned(), Some(1650), 4),
            ("party_stack_get_troop_id".to_owned(), Some(1652), 5),
        ];
        BTreeMap::from([("uw_probe_f".to_owned(), MapScript { file: "features/probe.uw".into(), line: 2, ops })])
    }

    #[test]
    fn line_no_is_taken_only_where_the_opcode_matches() {
        let error = |line_no| LogError { chain: vec!["game_start".into(), "uw_probe_f".into()], warning: false, opcode: 1652, message: "x".into(), line_no };
        // 2 as a 0-based index is party_stack_get_troop_id; as 1-based it is opcode 1650, not taken.
        assert_eq!(locate(&error(Some(2)), &map()).unwrap().line, 5);
        // 3 only fits as 1-based.
        assert_eq!(locate(&error(Some(3)), &map()).unwrap().line, 5);
        // Nothing fits: the fn's own line, with a note.
        let place = locate(&error(Some(9)), &map()).unwrap();
        assert_eq!((place.line, place.op), (2, None));
        assert!(place.notes[0].contains("rebuilt"), "{:?}", place.notes);
        // Not a script of this mod.
        let other = LogError { chain: vec!["game_start".into()], ..error(Some(2)) };
        assert!(locate(&other, &map()).is_none());
    }

    #[test]
    fn the_report_draws_the_uw_line_and_counts_repeats() {
        let log = "SCRIPT ERROR ON OPCODE 1652: Invalid Stack No: 9; LINE NO: 2:\nAt script: uw_probe_f.\n\
                   SCRIPT ERROR ON OPCODE 1652: Invalid Stack No: 9; LINE NO: 2:\nAt script: uw_probe_f.\n\
                   SCRIPT ERROR ON OPCODE 1: Invalid Script ID: 5; LINE NO: 0:\nAt script: game_start.\n";
        let source = "var a = 0\nfn f() {\n  let x = 1\n  let n = party.main_party.num_companion_stacks\n  a = party.main_party.stack_get_troop_id(n + 5)\n}\n";
        let out = report(log, "rgl_log.txt", &map(), &|file| (file == "features/probe.uw").then(|| source.to_owned()));
        assert!(out.starts_with("rgl_log.txt: 2 script error(s) in the last game session, 1 from this mod's UW code"), "{out}");
        assert!(out.contains("error: in game: Invalid Stack No: 9 (party_stack_get_troop_id)\n --> features/probe.uw:5\n"), "{out}");
        assert!(out.contains("5 |   a = party.main_party.stack_get_troop_id(n + 5)"), "{out}");
        assert!(out.contains("= help: logged 2 times"), "{out}");
        assert!(out.contains("not from this mod's UW code"), "{out}");
        assert!(out.contains("  SCRIPT ERROR ON OPCODE 1: Invalid Script ID: 5; LINE NO: 0 At script: game_start."), "{out}");
    }

    #[test]
    fn a_malformed_source_map_is_an_error_not_a_silent_empty_op() {
        // Too short, and a non-text operation name: both must be rejected, not read as ("", None, 0).
        let short = r#"{"scripts":[{"script":"s","file":"f.uw","line":1,"ops":[["only_name"]]}]}"#;
        let err = parse_sourcemap(short).unwrap_err();
        assert!(err.contains("`s`") && err.contains("malformed ops entry"), "{err}");
        let bad_name = r#"{"scripts":[{"script":"s","file":"f.uw","line":1,"ops":[[7,null,2]]}]}"#;
        let err = parse_sourcemap(bad_name).unwrap_err();
        assert!(err.contains("operation name is not text"), "{err}");
        // A null opcode (an operation the atlas did not know) is part of the shape and stays legal.
        let ok = r#"{"scripts":[{"script":"s","file":"f.uw","line":1,"ops":[["mystery",null,4]]}]}"#;
        let parsed = parse_sourcemap(ok).expect("null opcode parses");
        assert_eq!(parsed["s"].ops, vec![("mystery".to_owned(), None, 4)]);
    }

    #[test]
    fn a_clean_log_says_so() {
        assert_eq!(report("Loading module... done\n", "rgl_log.txt", &map(), &|_| None), "rgl_log.txt: no script errors in the last game session\n");
    }

    #[test]
    fn without_a_map_the_raw_errors_and_the_build_command_are_shown() {
        let log = "SCRIPT ERROR ON OPCODE 1623: Invalid Party ID: 24000; LINE NO: 0:\nAt script: uw_probe_bad_party_move.\n\
                   SCRIPT ERROR ON OPCODE 1623: Invalid Party ID: 24000; LINE NO: 0:\nAt script: uw_probe_bad_party_move.\n";
        let out = report_unmapped(log, "rgl_log.txt", "log_probe", "uw build examples/log_probe");
        assert!(
            out.starts_with("log_probe: no source map yet; build the mod once with `uw build examples/log_probe`"),
            "{out}"
        );
        assert!(out.contains("raw, not mapped to .uw lines"), "{out}");
        assert!(
            out.contains("  SCRIPT ERROR ON OPCODE 1623: Invalid Party ID: 24000; LINE NO: 0 At script: uw_probe_bad_party_move. (2 times)"),
            "{out}"
        );
        assert!(!out.contains("not from this mod's UW code"), "{out}");
        assert_eq!(
            report_unmapped("Loading module... done\n", "rgl_log.txt", "log_probe", "uw build examples/log_probe"),
            "log_probe: no source map yet; build the mod once with `uw build examples/log_probe`, then run `uw log` again to see .uw lines. Showing the raw errors:\nrgl_log.txt: no script errors in the last game session\n"
        );
    }
}
