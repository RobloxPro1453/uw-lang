//! What a project stands on: Native, or another module it was opened from (`uw new <name> --from <module>`).
//!
//! Such a project keeps a copy of the module's text files in `.base/`: its records are compared with those, not
//! with Native's, so it goes on building when the module it came from is updated or taken away.

use std::path::{Path, PathBuf};

use uw_atlas::Atlas;

const FOLDER: &str = ".base";
/// Where the module stood, for its pictures, sounds and scenes.
const FROM: &str = "from.txt";

/// The files of a module the game reads its tables from, and the lists its numbers point into.
fn is_table(name: &str) -> bool {
    name.ends_with(".txt") && !matches!(name, "map.txt" | "game_variables.txt" | FROM) && !name.to_lowercase().contains("readme")
}

/// The module `said` means: a folder, or the name of one the game has.
pub fn find(said: &str) -> Result<PathBuf, String> {
    let folder = PathBuf::from(said);
    if folder.join("scripts.txt").is_file() {
        return Ok(folder);
    }
    if folder.join("module_scripts.py").is_file() {
        return Err(format!("{said} is the Python source of a mod; give the folder the game plays it from (it has `scripts.txt` in it)"));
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

/// Copies the module's tables into the new project.
pub fn keep(module: &Path, dir: &Path) -> Result<(), String> {
    let to = dir.join(FOLDER);
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(module).map_err(|e| format!("{}: {e}", module.display()))?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_table(&name) {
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
    std::fs::write(to.join(FROM), module.display().to_string()).map_err(|e| format!("{}: {e}", to.join(FROM).display()))
}

/// The atlas of what the project stands on; `native` itself for most.
pub fn atlas(native: Atlas, dir: &Path) -> Result<Atlas, String> {
    let folder = dir.join(FOLDER);
    if !is_own(dir) {
        return Ok(native);
    }
    let mut atlas = uw_decomp::open::module(&native, &folder).map_err(|e| format!("{}: {e}", folder.display()))?;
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
    let Some(name) = Path::new(from.trim()).file_name().map(|name| name.to_string_lossy().into_owned()).filter(|_| is_own(dir)) else { return Ok(()) };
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
    let from = std::fs::read_to_string(dir.join(FOLDER).join(FROM)).ok().map(|path| PathBuf::from(path.trim()));
    from.or_else(|| Some(crate::build::find_modules()?.join("Native"))).filter(|path| path.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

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
