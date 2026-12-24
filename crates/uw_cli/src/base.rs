//! What a project stands on: Native, or another module it was opened from (`uw new <name> --from <module>`).
//!
//! Such a project keeps a copy of the module's text files in `.base/`: its records are compared with those, not
//! with Native's, so it goes on building when the module it came from is updated or taken away.

use std::path::{Path, PathBuf};

use uw_atlas::Atlas;

pub const FOLDER: &str = ".base";
/// Where the module stood, for its pictures, sounds and scenes.
const FROM: &str = "from.txt";
const INI: &str = "module.ini";
/// The tables as the source has them, when the module was built from one (`source.rs`).
pub const WORDS: &str = "words.json";
/// What the mod is called, when its folder does not say it.
const NAME: &str = "name";

/// The files of a module the game reads its tables from, and the lists its numbers point into.
pub fn is_table(name: &str) -> bool {
    name.ends_with(".txt") && !matches!(name, "map.txt" | "game_variables.txt" | FROM) && !name.to_lowercase().contains("readme")
}

/// The module `said` means: a folder, or the name of one the game has. A folder of Python source is built first.
pub fn find(said: &str) -> Result<PathBuf, String> {
    let folder = PathBuf::from(said);
    if folder.join("scripts.txt").is_file() {
        return Ok(folder);
    }
    if crate::source::is(&folder) {
        return crate::source::build(&folder);
    }
    let modules = crate::build::find_modules().ok_or("Warband's Modules folder was not found; give the whole path of the mod")?;
    let names: Vec<String> = std::fs::read_dir(&modules)
        .map_err(|e| format!("{}: {e}", modules.display()))?
        .filter_map(|entry| Some(entry.ok()?.file_name().to_string_lossy().into_owned()))
        .filter(|name| modules.join(name).join("scripts.txt").is_file())
        .collect();
    match names.iter().find(|name| name.eq_ignore_ascii_case(said)) {
        Some(name) => Ok(modules.join(name)),
        None => Err(format!("no mod is called `{said}`; the game has {}", names.join(", "))),
    }
}

/// Puts two or more mods together as what the new project stands on, and says what met.
pub fn join(modules: &[PathBuf], dir: &Path, native: &Atlas, schemas: &[uw_decomp::records::Schema]) -> Result<(), String> {
    use uw_decomp::{merge, open, txt::write};
    let [first, others @ ..] = modules else { return Err("there is no mod to open".to_owned()) };
    keep(first, dir)?;
    let game = crate::build::find_modules().map(|modules| modules.join("Native")).filter(|path| path.is_dir()).ok_or("Warband's Native was not found: two mods meet where they changed it")?;
    // all from their files, so that the same thing is said the same way in each
    let read = |folder: &Path| open::module(native, folder).map_err(|e| format!("{}: {e}", folder.display()));
    let base = read(&game)?;
    let mut all = read(first)?;
    let mut fields = crate::fields::shipped(first)?;
    let mut names = called(first);
    let mut ini = std::fs::read(first.join("module.ini")).unwrap_or_default();
    for other in others {
        let name = called(other);
        let mut second = read(other)?;
        let mut own = crate::fields::shipped(other)?;
        for moved in uw_decomp::fields::apart(&all, &fields, &mut second, &mut own) {
            println!("  both have a use of their own for it: {moved}");
        }
        own.retain(|one| !fields.contains(one));
        fields.extend(own);
        let (merged, report) = merge::modules(schemas, &base, &all, &second).map_err(|e| if e.contains("{2}") { e.replace("{1}", &names).replace("{2}", &name) } else { format!("{name}: {e}") })?;
        all = merged;
        println!("{name}: {} records changed, {} added, {} changed by both and put together", report.taken, report.added, report.joined.len());
        for moved in &report.moved {
            println!("  both have a use of their own for it: {moved} in {name}");
        }
        for clash in &report.clashes {
            println!("  both change it, {names} wins and {name} is left out: {clash}");
        }
        for note in &report.notes {
            println!("  {}", note.replace("{1}", &names).replace("{2}", &name));
        }
        names = format!("{names} + {name}");
        ini = with_resources(&ini, &std::fs::read(other.join("module.ini")).unwrap_or_default());
    }
    let to = dir.join(FOLDER);
    // the source of the first says nothing of the others
    let _ = std::fs::remove_file(to.join(WORDS));
    let records = all.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect();
    let kept = write::Kept::read(std::fs::read(dir.join("variables.lock")).ok().as_deref(), std::fs::read(dir.join("quick_strings.lock")).ok().as_deref());
    let written = write::module(&all, &records, &kept)?;
    for problem in &written.problems {
        println!("  {problem}");
    }
    let put = |path: PathBuf, bytes: &[u8]| std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()));
    for (file, bytes) in &written.files {
        put(to.join(file), bytes)?;
        match *file {
            "variables.txt" => put(dir.join("variables.lock"), bytes)?,
            "quick_strings.txt" => put(dir.join("quick_strings.lock"), bytes)?,
            _ => {}
        }
    }
    put(to.join(INI), &ini)?;
    if !fields.is_empty() {
        put(to.join(uw_decomp::fields::SHIPPED), uw_decomp::fields::print(&fields).as_bytes())?;
    }
    put(to.join(FROM), modules.iter().map(|module| home(module)).collect::<Vec<_>>().join("\n").as_bytes())?;
    put(to.join(NAME), modules.iter().map(|module| called(module)).collect::<Vec<_>>().join(" + ").as_bytes())
}

/// The settings of the first mod, and the pictures and models the other one loads too.
fn with_resources(first: &[u8], other: &[u8]) -> Vec<u8> {
    let loads = |ini: &[u8]| -> Vec<String> {
        let text = String::from_utf8_lossy(ini).into_owned();
        text.lines().map(|line| line.split('#').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")).filter(|line| line.starts_with("load_")).collect()
    };
    let known: std::collections::HashSet<String> = loads(first).into_iter().collect();
    let more: Vec<String> = loads(other).into_iter().filter(|line| !known.contains(line)).collect();
    let mut out = first.to_vec();
    if !more.is_empty() {
        out.extend_from_slice(format!("\r\n{}\r\n", more.join("\r\n")).as_bytes());
    }
    out
}

/// The `module.ini` a build starts from.
pub fn ini(dir: &Path) -> Option<PathBuf> {
    own_ini(dir).or_else(|| module(dir).map(|module| module.join(INI)))
}

/// The one put together for this project, when it came from more than one mod.
pub fn own_ini(dir: &Path) -> Option<PathBuf> {
    Some(dir.join(FOLDER).join(INI)).filter(|path| path.is_file())
}

/// The other mods a project was put together from: their pictures, sounds and scenes come along.
pub fn others(dir: &Path) -> Vec<PathBuf> {
    let from = std::fs::read_to_string(dir.join(FOLDER).join(FROM)).unwrap_or_default();
    from.lines().skip(1).map(|line| PathBuf::from(line.trim())).filter(|path| path.is_dir()).collect()
}

/// Lays what only `other` has over a module folder made from the first mod and Native. A file both have stays the
/// first one's, unless that one is only Native's.
pub fn bring(other: &Path, native: &Path, to: &Path) -> Result<usize, String> {
    let mut brought = 0;
    for entry in std::fs::read_dir(other).map_err(|e| format!("{}: {e}", other.display()))?.flatten() {
        let (from, was, target) = (entry.path(), native.join(entry.file_name()), to.join(entry.file_name()));
        let size = |path: &Path| std::fs::metadata(path).ok().filter(|meta| meta.is_file()).map(|meta| meta.len());
        if from.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            brought += bring(&from, &was, &target)?;
        } else if size(&target).is_none() || size(&target) == size(&was) && size(&from) != size(&was) {
            if target.exists() {
                std::fs::remove_file(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            }
            std::fs::copy(&from, &target).map_err(|e| format!("{}: {e}", from.display()))?;
            brought += 1;
        }
    }
    Ok(brought)
}

/// Says in a module's tables where the rest of it is and what it is called.
pub fn mark(tables: &Path, home: &Path, name: &str) -> Result<(), String> {
    let put = |file: &str, text: &str| std::fs::write(tables.join(file), text).map_err(|e| format!("{}: {e}", tables.join(file).display()));
    put(FROM, &home.display().to_string())?;
    put(NAME, name)
}

/// The folder with the module's pictures, sounds and scenes.
fn home(module: &Path) -> String {
    std::fs::read_to_string(module.join(FROM)).unwrap_or_else(|_| module.display().to_string())
}

/// What the module is called.
fn called(module: &Path) -> String {
    std::fs::read_to_string(module.join(NAME)).unwrap_or_else(|_| module.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

/// The module of `folder`: as its source says it when that is known, else read back from its files.
fn read(native: &Atlas, folder: &Path) -> Result<Atlas, String> {
    let own = folder.join(WORDS);
    if own.is_file() {
        return Atlas::from_path(&own).map_err(|e| format!("{}: {e}", own.display()));
    }
    uw_decomp::open::module(native, folder).map_err(|e| format!("{}: {e}", folder.display()))
}

/// Copies the module's tables into the new project.
pub fn keep(module: &Path, dir: &Path) -> Result<(), String> {
    let to = dir.join(FOLDER);
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(module).map_err(|e| format!("{}: {e}", module.display()))?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_table(&name) || name == uw_decomp::fields::SHIPPED || name == WORDS || name == NAME {
            std::fs::copy(entry.path(), to.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    // the mod's saved games go on: its variables and texts keep their numbers
    if let Ok(variables) = std::fs::read(module.join("variables.txt")) {
        let mut names: Vec<String> = String::from_utf8_lossy(&variables).lines().map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()).collect();
        uw_decomp::open::words(&mut names);
        let lock = dir.join("variables.lock");
        std::fs::write(&lock, names.join("\n") + "\n").map_err(|e| format!("{}: {e}", lock.display()))?;
    }
    if module.join("quick_strings.txt").is_file() {
        std::fs::copy(module.join("quick_strings.txt"), dir.join("quick_strings.lock")).map_err(|e| format!("quick_strings.txt: {e}"))?;
    }
    std::fs::write(to.join(FROM), home(module)).map_err(|e| format!("{}: {e}", to.join(FROM).display()))
}

/// The atlas of what the project stands on; `native` itself for most.
pub fn atlas(native: Atlas, dir: &Path) -> Result<Atlas, String> {
    let folder = dir.join(FOLDER);
    if !is_own(dir) {
        return Ok(native);
    }
    opened(&native, &folder)
}

/// The module in `folder` with the words of `native`, and the mark that says which one it is.
pub fn opened(native: &Atlas, folder: &Path) -> Result<Atlas, String> {
    let mut atlas = read(native, folder)?;
    // a record is known by its place in these very files
    let of = ["scripts.txt", "troops.txt", "item_kinds1.txt", "parties.txt", "strings.txt"];
    let sums = of.iter().map(|file| uw_kitrun::sha256_file(&folder.join(file)).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
    atlas.kit_hash = Some(sums.iter().map(|sum| &sum[..12]).collect());
    Ok(atlas)
}

/// Does this project stand on another module than Native?
pub fn is_own(dir: &Path) -> bool {
    dir.join(FOLDER).join("scripts.txt").is_file()
}

/// The project's own files say which mod it is, not Native.
pub fn name_it(dir: &Path) -> Result<(), String> {
    let from = std::fs::read_to_string(dir.join(FOLDER).join(FROM)).unwrap_or_default();
    let folders = from.lines().filter_map(|line| Some(Path::new(line.trim()).file_name()?.to_string_lossy().into_owned())).collect();
    let names: Vec<String> = std::fs::read_to_string(dir.join(FOLDER).join(NAME)).map_or(folders, |name| vec![name]);
    if names.is_empty() || !is_own(dir) {
        return Ok(());
    }
    let name = names.join(" + ");
    for (file, was, now) in [
        ("uw.toml", "All of Native as UW text", format!("All of {name} as UW text")),
        ("README.md", "# Native, UW diliyle", format!("# {name}, UW diliyle\n\nModun aslı `.base/` içinde durur, dokunma: UW neyi değiştirdiğini ona bakarak anlar.")),
        ("README.md", "**bütün Native modülü**", format!("**{name} modunun tamamı**")),
    ] {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        std::fs::write(&path, text.replacen(was, &now, 1)).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// The module folder a build takes everything the project does not have from.
pub fn module(dir: &Path) -> Option<PathBuf> {
    let from = std::fs::read_to_string(dir.join(FOLDER).join(FROM)).ok().and_then(|all| Some(PathBuf::from(all.lines().next()?.trim())));
    from.or_else(|| Some(crate::build::find_modules()?.join("Native"))).filter(|path| path.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the game and nothing else, every record of Native reads back as itself. Skipped without the game.
    #[test]
    fn the_games_native_reads_without_the_kit() {
        let Some(native) = crate::build::find_modules().map(|modules| modules.join("Native")).filter(|native| native.join("scripts.txt").is_file()) else { return };
        let mut atlas = opened(&uw_decomp::words::atlas(), &native).expect("the game's Native opens");
        let names = uw_decomp::names::derive(&atlas);
        atlas.set_game_names(&uw_decomp::names::pairs(&names));
        crate::readable::speak(&mut atlas);
        let schemas = crate::embedded_meta::load_builtin_schemas().unwrap();
        let (texts, lost) = crate::readable::export(&atlas, &schemas, false).unwrap();
        println!("{} records", texts.len());
        assert!(lost.is_empty() && texts.len() > 10_000);
        let numbered = |text: &str| text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| word.strip_prefix('l').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())));
        // the code of a map icon is shown as it is in the file, with the kit too
        let bare: Vec<_> = texts.iter().filter(|((table, _), text)| table != "map_icons" && numbered(text)).map(|(record, _)| record).collect();
        assert!(bare.is_empty(), "a local without a name: {bare:?}");
    }

    #[test]
    fn the_other_mods_pictures_come_and_the_first_ones_stay() {
        let root = std::env::temp_dir().join(format!("uw-base-bring-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, text: &str| {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        };
        [("native/Resource/a", "n"), ("other/Resource/a", "other's"), ("to/Resource/a", "n"), ("native/b", "n"), ("other/b", "other's"), ("to/b", "first's!"), ("other/Music/c", "new")]
            .into_iter()
            .for_each(|(path, text)| put(path, text));
        assert_eq!(bring(&root.join("other"), &root.join("native"), &root.join("to")), Ok(2));
        let read = |path: &str| std::fs::read_to_string(root.join("to").join(path)).unwrap();
        assert_eq!([read("Resource/a"), read("b"), read("Music/c")], ["other's", "first's!", "new"]);
        assert_eq!(with_resources(b"load_resource = a\n", b"load_resource = a\nload_mod_resource = own # x\nspeed = 3"), b"load_resource = a\n\r\nload_mod_resource = own\r\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_project_keeps_the_tables_it_came_from_and_knows_the_place() {
        let root = std::env::temp_dir().join(format!("uw-base-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (module_dir, project) = (root.join("Some Mod"), root.join("mine"));
        std::fs::create_dir_all(&module_dir).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        for file in ["scripts.txt", "map.txt", "Readme.txt", "module.ini"] {
            std::fs::write(module_dir.join(file), "x").unwrap();
        }
        assert_eq!(find(&module_dir.display().to_string()), Ok(module_dir.clone()));
        keep(&module_dir, &project).unwrap();
        let kept = |file: &str| project.join(FOLDER).join(file).is_file();
        assert!(kept("scripts.txt") && !kept("map.txt") && !kept("Readme.txt") && !kept("module.ini"));
        assert_eq!(module(&project), Some(module_dir));
        let _ = std::fs::remove_dir_all(&root);
    }
}
