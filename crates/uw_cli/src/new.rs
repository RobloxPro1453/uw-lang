//! `uw new <mod name>`: writes the whole of Native into a project folder as UW text (`readable::export`);
//! `uw build` there compiles it. `uw new --check <dir>` reads the folder back and names what differs from Native.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use uw_decomp::project;
use uw_decomp::records::{self, Schema};
use uw_atlas::{Atlas, Entry};

/// The atlas and the record schemas the export/check needs.
pub(crate) fn atlas_and_schemas(dir: &Path, atlas_path: Option<PathBuf>) -> Result<(Atlas, Vec<Schema>), String> {
    let path = atlas_path
        .or_else(|| std::env::var_os("UW_ATLAS").map(PathBuf::from))
        .or_else(crate::find_atlas)
        .ok_or_else(crate::no_atlas)?;
    let atlas = Atlas::from_path(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let atlas = crate::base::atlas(atlas, dir)?;
    uw_atlas::pace::mark("the atlas is read");
    let schemas = match crate::roundtrip::find_schemas() {
        Some(dir) => crate::roundtrip::load_schemas(&dir)?,
        None => crate::embedded_meta::load_builtin_schemas()?,
    };
    Ok((atlas, schemas))
}

/// Installs the project's game names (`names.uw`, P5b) into the atlas when the folder has the file.
/// Returns how many names; a bad file is an error (one line per problem).
pub(crate) fn install_names(atlas: &mut Atlas, dir: &Path) -> Result<usize, String> {
    if project::has_own_names(dir) {
        crate::readable::speak(atlas);
        uw_atlas::pace::mark("the atlas has UW's names");
    }
    let path = dir.join(uw_decomp::names::FILE);
    if !path.exists() {
        return Ok(0);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let names = uw_decomp::names::parse(atlas, &text)
        .map_err(|errors| errors.iter().map(|e| format!("{}: {e}", path.display())).collect::<Vec<_>>().join("
"))?;
    atlas.set_game_names(&uw_decomp::names::pairs(&names));
    Ok(names.len())
}

/// Copies Native's `languages/` (all languages, unchanged) into `<dir>/languages/` (T-089).
/// A missing game install is one printed line, not an error.
fn write_game_card(dir: &Path) -> Result<(), String> {
    let ini = crate::base::ini(dir);
    // without the game the card is written all the same: it says how to give one's own pictures
    let ini = ini.and_then(|path| std::fs::read(path).ok()).unwrap_or_default();
    let path = dir.join("game.uw");
    std::fs::write(&path, crate::extras::game_card(&ini)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn copy_native_languages(dir: &Path) -> Result<Option<String>, String> {
    let Some(module) = crate::base::module(dir) else {
        return Ok(Some("languages skipped: Warband's Modules folder not found".to_owned()));
    };
    copy_languages(&module, dir)
}

/// The path-parameterised half of [`copy_native_languages`], so a test can pass a fake install.
fn copy_languages(module: &Path, dir: &Path) -> Result<Option<String>, String> {
    let from = module.join("languages");
    if !from.is_dir() {
        return Ok(Some(format!("languages skipped: {} not found", from.display())));
    }
    crate::build::copy_tree(&from, &dir.join("languages"))?;
    Ok(None)
}

/// `uw new <dir> --from native [--atlas <path>]`: writes the folder.
fn export_project(dir: &Path, atlas_path: Option<PathBuf>) -> ExitCode {
    let (mut atlas, schemas) = match atlas_and_schemas(dir, atlas_path) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    // Game names first (P5b): every record and block below prints them.
    let names = uw_decomp::names::derive(&atlas);
    atlas.set_game_names(&uw_decomp::names::pairs(&names));
    crate::readable::speak(&mut atlas);
    let atlas = atlas;
    // Operation blocks print as readable `ops { … }` (T-043), the same text `uw roundtrip` measures.
    // A field that should be a block but cannot be read exports as raw text, so say how many there
    // are instead of letting it pass for a readable body.
    let unreadable = uw_decomp::extract::unreadable(&atlas);
    // the kit's records say which line they are from: one read out of a game's files may hold what no text says
    let compiled = atlas.tables.values().flat_map(|table| &table.entries).all(|entry| entry.line.is_none());
    let (mut texts, lost) = match crate::readable::export(&atlas, &schemas, compiled) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    for record in &lost {
        println!("not all of it could be written as text: {}", record.lines().next().unwrap_or_default().chars().take(140).collect::<String>());
    }
    let sums = crate::readable::sums(&atlas, &texts);
    // what the game gives a record when it starts, and what stands beside it in another list, reads on its card
    let native = crate::readable::native(&atlas);
    let cards = project::cards::of_native(&atlas, &schemas, &|statement, names| crate::readable::statement(native.as_ref()?, statement, names));
    let mut things = uw_core::pascal::Things::default();
    texts.values().for_each(|text| things.add_plain(text, &str::to_owned));
    let mut render = |schema: &Schema, entry: &Entry| {
        let mut text = texts.remove(&(schema.table.clone(), entry.index)).expect("every record was written");
        if let Some(card) = cards.get(&(schema.table.clone(), entry.index)) {
            put_on_card(&mut text, &schema.kind, card, &things);
        }
        text
    };
    match project::export(&atlas, &schemas, dir, &mut render) {
        Ok(summary) => {
            let names_path = dir.join(uw_decomp::names::FILE);
            if let Err(e) = std::fs::write(&names_path, uw_decomp::names::print(&names)) {
                return crate::fail(&format!("{}: {e}", names_path.display()));
            }
            if let Err(message) = crate::readable::write_sums(dir, &sums) {
                return crate::fail(&message);
            }
            if let Err(message) = project::source::to_pascal(dir) {
                return crate::fail(&message);
            }
            if let Err(message) = crate::base::name_it(dir) {
                return crate::fail(&message);
            }
            if let Err(message) = write_game_card(dir) {
                return crate::fail(&message);
            }
            match copy_native_languages(dir) {
                Ok(Some(line)) => println!("{line}"),
                Ok(None) => {}
                Err(message) => return crate::fail(&message),
            }
            println!(
                "{} files, {} records, {} game names -> {}",
                summary.files,
                summary.records,
                names.len(),
                dir.display()
            );
            println!("next:  cd {}   change a file, then   uw build", dir.display());
            if unreadable > 0 {
                println!(
                    "{unreadable} operation blocks could not be read and are exported as raw text; \
                     run `uw roundtrip` to see them"
                );
            }
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

/// What a card says beyond its record's fields: the card's own word (`kingdom`), and its lines.
pub(crate) type Card = (Option<&'static str>, Vec<(String, String)>);

/// Writes `card` into the text of its record.
pub(crate) fn put_on_card(text: &mut String, kind: &str, (word, lines): &Card, things: &uw_core::pascal::Things) {
    if let Some(word) = word {
        *text = text.replacen(kind, word, 1);
    }
    if let Some(end) = text.rfind("\n}").filter(|_| !lines.is_empty()) {
        text.insert_str(end + 1, &lines.iter().map(|(word, value)| {
            // a name says its kind only when another thing has the same one
            let alone = value.split_once('.').map(|(_, name)| name).filter(|name| things.with_kinds(name) == *value);
            format!("    {word} {}\n", alone.unwrap_or(value))
        }).collect::<String>());
    }
}

/// `uw new --check <dir>`: reads the folder back and says how many records are exact.
fn check_project(dir: &Path, atlas_path: Option<PathBuf>) -> ExitCode {
    let (mut atlas, schemas) = match atlas_and_schemas(dir, atlas_path) {
        Ok(found) => found,
        Err(message) => return crate::fail(&message),
    };
    if let Err(message) = install_names(&mut atlas, dir) {
        return crate::fail(&message);
    }
    let atlas = atlas;
    if project::is_second_text(dir) {
        return list_changes(dir, &atlas, &schemas);
    }
    let mut compile = |text: &str| crate::roundtrip::compile(&atlas, text).map(|ops| records::ops_to_json(&ops));
    let mut parse = |schema: &Schema, text: &str| records::parse_with_blocks(&atlas, schema, text, &mut compile);
    let blocks = uw_decomp::extract::all(&atlas);
    let paths = crate::roundtrip::block_paths(&blocks);
    let mut same = |schema: &Schema, entry: &Entry, value: &serde_json::Value| {
        let paths = paths.get(&(schema.table.as_str(), entry.index)).map(Vec::as_slice).unwrap_or(&[]);
        records::record_difference(&entry.value, value, paths).is_none()
    };
    let summary = match project::verify_with(&atlas, &schemas, dir, &mut parse, &mut same) {
        Ok(summary) => summary,
        Err(message) => return crate::fail(&message),
    };
    println!(
        "{}: {} records, exact {}, failed {}",
        dir.display(),
        summary.records,
        summary.exact,
        summary.failed
    );
    for failure in &summary.first_failures {
        println!("  {failure}");
    }
    if summary.failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// What the project changed in Native, record by record. Fails only when a file does not read.
fn list_changes(dir: &Path, atlas: &Atlas, schemas: &[Schema]) -> ExitCode {
    use crate::build_project::LoadFailure;
    let loaded = match crate::build_project::load_records(dir, atlas, schemas) {
        Ok(loaded) => loaded,
        Err(LoadFailure::Words(message)) => return crate::fail(&message),
        Err(LoadFailure::Records(errors)) => {
            for line in &crate::mistakes::shown(&errors) {
                eprintln!("  {line}");
            }
            return crate::fail(&format!("{} problems in {}", errors.len(), dir.display()));
        }
    };
    let (mut total, mut same) = (0, 0);
    let mut lines = Vec::new();
    for schema in schemas {
        let native = atlas.tables.get(&schema.table).map(|table| table.entries.as_slice()).unwrap_or(&[]);
        let values = loaded.get(&schema.table).map(Vec::as_slice).unwrap_or(&[]);
        total += values.len();
        let mut left: std::collections::HashMap<String, Vec<(String, String)>> = std::collections::HashMap::new();
        for entry in native {
            left.entry(entry.value.to_string()).or_default().push((value_id(schema, entry.index, &entry.value), shown(schema, entry.index, &entry.value)));
        }
        let mut other = Vec::new();
        for (index, value) in values.iter().enumerate() {
            match left.get_mut(&value.to_string()).and_then(Vec::pop) {
                Some(_) => same += 1,
                None => other.push((value_id(schema, index, value), shown(schema, index, value))),
            }
        }
        let mut gone: Vec<(String, String)> = left.into_values().flatten().collect();
        gone.sort();
        for (id, shown) in other {
            let word = match gone.iter().position(|(old, _)| *old == id) {
                Some(at) => {
                    gone.remove(at);
                    "changed"
                }
                None => "added  ",
            };
            lines.push(format!("{word}  {shown}"));
        }
        lines.extend(gone.iter().map(|(_, shown)| format!("removed  {shown}")));
    }
    for line in &lines {
        println!("{line}");
    }
    println!("{}: {total} records, {same} unchanged, {} different", dir.display(), lines.len());
    ExitCode::SUCCESS
}

/// A record in the words of its file: `fn give_center_to_lord`, `talk arena_master_talk: "What kind of …"`.
fn shown(schema: &Schema, index: usize, value: &serde_json::Value) -> String {
    let text = |n: usize| value.get("list").and_then(|list| list.get(n)).and_then(serde_json::Value::as_str).unwrap_or("?");
    match schema.table.as_str() {
        "dialogs" => {
            let said: String = text(3).chars().take(60).collect();
            let more = if said.len() < text(3).len() { "…" } else { "" };
            format!("talk {}: \"{said}{more}\"", text(1))
        }
        "triggers" | "simple_triggers" => format!("map event {} {index}", schema.kind),
        _ => format!("{} {}", project::kind_said(&schema.kind), value_id(schema, index, value)),
    }
}

/// How a person finds the record: its id, a talk line's two states, or its place for a trigger.
fn value_id(schema: &Schema, index: usize, value: &serde_json::Value) -> String {
    let list = value.as_array().or_else(|| value.get("list").and_then(serde_json::Value::as_array));
    let text = |n: usize| list.and_then(|list| list.get(n)).and_then(serde_json::Value::as_str);
    match schema.table.as_str() {
        "dialogs" => format!("{} -> {}", text(1).unwrap_or("?"), text(4).unwrap_or("?")),
        _ => text(0).map(str::to_owned).unwrap_or_else(|| index.to_string()),
    }
}

/// `uw new <dir> --preset native`: writes a fresh Native-base core project skeleton —
/// `uw.toml` with `base = "native"`, a minimal `main.uw` and a starter empty `features/` folder
/// (a convention; `.uw` files may live in any folder).
fn native_preset_project(dir: &Path) -> ExitCode {
    if dir.is_dir() {
        match std::fs::read_dir(dir) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return crate::fail(&format!(
                        "{} is not empty; `uw new --preset native` writes a fresh folder \
                         (remove its files first, or pick another folder)",
                        dir.display()
                    ));
                }
            }
            Err(e) => return crate::fail(&format!("{}: {e}", dir.display())),
        }
    }
    let write = |path: &Path, text: &str| -> Result<(), String> {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    let result = (|| -> Result<(), String> {
        std::fs::create_dir_all(dir.join("features"))
            .map_err(|e| format!("{}: {e}", dir.join("features").display()))?;
        write(
            &dir.join("uw.toml"),
            "# Core project on the Native base (extends Mount & Blade: Warband Native).\n\
             base = \"native\"\n",
        )?;
        write(
            &dir.join("main.uw"),
            "// main.uw \u{2014} entry of a Native-base UW project (`uw new --preset native`).\n\
             // Put feature files in any folder you like and import them here (import a.b reads a/b.uw); `uw build` compiles and installs them.\n\n\
             on game.start {\n    display.message(\"UW mod loaded\")\n}\n",
        )
    })();
    match result {
        Ok(()) => {
            println!("native-base project (uw.toml, main.uw) -> {}", dir.display());
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

/// `uw new <dir> --empty`: writes a fresh empty-base core project skeleton — `uw.toml` with
/// `base = "empty"`, a minimal `main.uw` and a starter empty `features/` folder (a convention;
/// `.uw` files may live in any folder). Refuses a folder
/// that already has files in it, so it can never mix with an existing project.
fn empty_project(dir: &Path) -> ExitCode {
    if dir.is_dir() {
        match std::fs::read_dir(dir) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    return crate::fail(&format!(
                        "{} is not empty; `uw new --empty` writes a fresh folder \
                         (remove its files first, or pick another folder)",
                        dir.display()
                    ));
                }
            }
            Err(e) => return crate::fail(&format!("{}: {e}", dir.display())),
        }
    }
    let write = |path: &Path, text: &str| -> Result<(), String> {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    let result = (|| -> Result<(), String> {
        std::fs::create_dir_all(dir.join("features"))
            .map_err(|e| format!("{}: {e}", dir.join("features").display()))?;
        write(
            &dir.join("uw.toml"),
            "# Core project on the empty base (no Native tables; `sal_d01`/asset and seed\n\
             # handling lives in the build; see docs/meclis/DEVIR.md known gaps).\n\
             base = \"empty\"\n",
        )?;
        write(
            &dir.join("main.uw"),
            "// main.uw \u{2014} entry of an empty-base project (`uw new --empty`).\n\
             // base = \"empty\" means there are no Native records to patch: the world starts\n\
             // from the empty seeds. Put feature files in any folder you like and import them here (import a.b reads a/b.uw).\n\n\
             on game.start {\n    display.message(\"empty-base mod loaded\")\n}\n",
        )
    })();
    match result {
        Ok(()) => {
            println!("empty-base project (uw.toml, main.uw) -> {}", dir.display());
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

pub fn cmd(args: &[String]) -> ExitCode {
    let mut from: Option<String> = None;
    let mut preset: Option<String> = None;
    let mut check: Option<PathBuf> = None;
    let mut atlas_path: Option<PathBuf> = None;
    let mut empty = false;
    let mut dir: Option<PathBuf> = None;
    let mut with: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--with" => match it.next() {
                Some(other) => with.push(other.clone()),
                None => return crate::fail("--with needs another mod: its name in the game, or its folder"),
            },
            "--from" => match it.next() {
                Some(kind) => from = Some(kind.clone()),
                None => return crate::fail("--from needs a mod: its name in the game, or its folder"),
            },
            "--preset" => match it.next() {
                Some(kind) => preset = Some(kind.clone()),
                None => return crate::fail("--preset needs a base preset (native or empty)"),
            },
            "--check" => match it.next() {
                Some(path) => check = Some(PathBuf::from(path)),
                None => return crate::fail("--check needs a project folder"),
            },
            "--empty" => empty = true,
            "--atlas" => match it.next() {
                Some(path) => atlas_path = Some(PathBuf::from(path)),
                None => return crate::fail("--atlas needs a path"),
            },
            other if other.starts_with('-') => {
                return crate::fail(&format!("unknown argument `{other}`"))
            }
            other if dir.is_none() => dir = Some(PathBuf::from(other)),
            other => return crate::fail(&format!("unexpected argument `{other}`")),
        }
    }
    if let Some(check) = check {
        if dir.is_some() {
            return crate::fail("--check takes the folder it checks; no other folder is needed");
        }
        return check_project(&check, atlas_path);
    }
    let Some(dir) = dir else {
        return crate::fail(
            "which folder should I write?\n  uw new <mod name>  (all of Native as UW text, to change)\n  uw create <name>  (an empty mod that adds to Native)\n  uw new <dir> --preset native|empty\n  uw new <mod name> --from \"<another mod>\"  (that mod as UW text, to change)\n  uw new <mod name> --from \"<a mod>\" --with \"<another>\"  (the two in one)\n  uw new <dir> --empty",
        );
    };
    if let Some(preset_kind) = preset {
        if empty {
            return crate::fail("--preset cannot be combined with --empty");
        }
        if from.is_some() {
            return crate::fail("--preset cannot be combined with --from");
        }
        if atlas_path.is_some() {
            return crate::fail("--preset takes no --atlas");
        }
        return match preset_kind.as_str() {
            "native" => native_preset_project(&dir),
            "empty" => empty_project(&dir),
            other => crate::fail(&format!(
                "unknown preset `{other}` (expected `--preset native` or `--preset empty`)"
            )),
        };
    }
    if empty {
        if from.is_some() {
            return crate::fail("--empty takes no --from; it writes a fresh empty-base skeleton");
        }
        if atlas_path.is_some() {
            return crate::fail("--empty takes no --atlas");
        }
        return empty_project(&dir);
    }
    match from.as_deref() {
        None if !with.is_empty() => crate::fail("--with goes with `--from \"<mod>\"`: the mod the other one is put into"),
        Some("native") | None => export_project(&dir, atlas_path),
        Some(other) => {
            let modules = match std::iter::once(other).chain(with.iter().map(String::as_str)).map(crate::base::find).collect::<Result<Vec<_>, _>>() {
                Ok(modules) => modules,
                Err(message) => return crate::fail(&message),
            };
            if dir.is_dir() && std::fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_some()) {
                return crate::fail(&format!("{} is not empty; a mod opens into a new folder", dir.display()));
            }
            let kept = if modules.len() > 1 {
                // the folder is empty: this is Native's own atlas
                atlas_and_schemas(&dir, atlas_path.clone()).and_then(|(native, schemas)| crate::base::join(&modules, &dir, &native, &schemas))
            } else {
                crate::base::keep(&modules[0], &dir)
            };
            if let Err(message) = kept {
                return crate::fail(&message);
            }
            export_project(&dir, atlas_path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-new-languages-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_projects_languages_are_a_copy_of_the_games() {
        let root = scratch("copy");
        let modules = root.join("Modules");
        let tr = modules.join("Native").join("languages").join("tr");
        std::fs::create_dir_all(&tr).unwrap();
        std::fs::write(tr.join("parties.csv"), "p_town_6|Praven Şehri\n").unwrap();
        let project = root.join("proje");
        std::fs::create_dir_all(&project).unwrap();

        assert_eq!(copy_languages(&modules.join("Native"), &project), Ok(None));
        let copied = project.join("languages").join("tr").join("parties.csv");
        assert_eq!(std::fs::read_to_string(&copied).unwrap(), "p_town_6|Praven Şehri\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_game_install_is_one_skipped_line_not_an_error() {
        let root = scratch("missing");
        let project = root.join("proje");
        std::fs::create_dir_all(&project).unwrap();

        let line = copy_languages(&root.join("Modules").join("Native"), &project).unwrap().unwrap();
        assert!(line.starts_with("languages skipped:"), "{line}");
        assert!(!project.join("languages").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_writes_a_fresh_empty_base_skeleton_and_refuses_a_used_folder() {
        let root = scratch("empty");
        let project = root.join("yeni_mod");
        let args: Vec<String> = vec![project.to_string_lossy().into_owned(), "--empty".to_string()];
        assert_eq!(cmd(&args), ExitCode::SUCCESS);
        let toml = std::fs::read_to_string(project.join("uw.toml")).unwrap();
        assert!(toml.contains("base = \"empty\""), "{toml}");
        let main = std::fs::read_to_string(project.join("main.uw")).unwrap();
        assert!(main.contains("on game.start"), "{main}");
        assert!(project.join("features").is_dir());
        // A second run on the now-used folder refuses instead of mixing files.
        assert_eq!(cmd(&args), ExitCode::FAILURE);
        let _ = std::fs::remove_dir_all(&root);
    }
}
