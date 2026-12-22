//! A mod's Module System source (`module_*.py`), built into the files the game reads, so that a project can be
//! opened from it: `uw new <name> --from "<folder with module_scripts.py>"`.
//!
//! The source is never written into: a copy is built, with the Python 2.7 the Module System itself uses. A mod's
//! source is a program, as it is for everyone who builds it the usual way; it is run only when the user names it.
//! What the built files no longer say (names of local variables, of slots) is read from the source itself.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::base;

/// The order the kit's own `build_module.bat` runs them in, for a source that came without one.
const STEPS: [&str; 29] = [
    "process_init.py", "process_global_variables.py", "process_strings.py", "process_skills.py", "process_music.py",
    "process_animations.py", "process_meshes.py", "process_sounds.py", "process_skins.py", "process_map_icons.py",
    "process_factions.py", "process_items.py", "process_scenes.py", "process_troops.py", "process_particle_sys.py",
    "process_scene_props.py", "process_tableau_materials.py", "process_presentations.py", "process_party_tmps.py",
    "process_parties.py", "process_quests.py", "process_info_pages.py", "process_scripts.py", "process_mission_tmps.py",
    "process_game_menus.py", "process_simple_triggers.py", "process_dialogs.py", "process_global_variables_unused.py",
    "process_postfx.py",
];

/// Is this folder the source of a mod?
pub fn is(folder: &Path) -> bool {
    folder.join("module_scripts.py").is_file()
}

/// The last folder of `export_dir = "…/Modules/My Mod/"` in the source's `module_info.py`, and the whole of it.
fn export_dir(info: &str) -> Option<&str> {
    let line = info.lines().map(str::trim).filter(|line| line.starts_with("export_dir")).last()?;
    let said = line.split_once('=')?.1.split('#').next()?.trim();
    said.strip_prefix(['"', '\''])?.strip_suffix(['"', '\''])
}

/// Where the mod's pictures, sounds and scenes are: the module the source builds into, when it is on this computer.
fn place(source: &Path) -> Option<PathBuf> {
    let info = std::fs::read(source.join("module_info.py")).map(|bytes| bytes.iter().map(|b| *b as char).collect::<String>()).unwrap_or_default();
    let said = export_dir(&info)?;
    let name = Path::new(said).file_name().map(PathBuf::from);
    let known = name.and_then(|name| Some(crate::build::find_modules()?.join(name)));
    [Some(source.join(said)), known].into_iter().flatten().find(|folder| folder.join("module.ini").is_file())
}

/// A name for the mod: the folder's, or the one above it when that only says it holds a source.
fn name(source: &Path) -> String {
    let plain = |name: &str| {
        let name = name.to_lowercase();
        ["src", "source", "sourcecode", "modulesystem", "mod_src"].contains(&name.as_str()) || name.starts_with("module_system") || name.starts_with("module system")
    };
    let whole = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_owned());
    let mut names = whole.ancestors().filter_map(|folder| Some(folder.file_name()?.to_string_lossy().into_owned()));
    names.find(|name| !plain(name)).unwrap_or_else(|| "mod".to_owned())
}

/// Builds the source in a folder of its own and gives back that folder, which stands for the module from then on.
pub fn build(source: &Path) -> Result<PathBuf, String> {
    let python = uw_kitrun::python27();
    if !python.is_file() {
        return Err(format!("{} is the Python source of a mod. Python 2.7 builds it, and there is none at {}: install it, or give the folder the game plays the mod from", source.display(), python.display()));
    }
    let name = name(source);
    println!("Building {name} from its source...");
    let staging = crate::setup::data_dir().join("source-staging").join(std::process::id().to_string());
    let staged = Staged(staging.clone());
    let stage = uw_kitrun::StageOptions { kit: source.to_owned(), staging: staging.clone(), no_ids: false, overlay: None, kept: uw_kitrun::Kept::default() };
    let out = uw_kitrun::stage(&stage).map_err(|e| e.to_string())?;
    let steps = uw_kitrun::steps_from_bat(source).unwrap_or_else(|_| STEPS.iter().map(|step| (*step).to_owned()).collect());
    let steps: Vec<String> = steps.into_iter().filter(|step| source.join(step).is_file()).collect();
    let results = uw_kitrun::run_steps(&staging, &steps, &python).map_err(|e| e.to_string())?;
    let failed: Vec<String> = results.iter().filter(|step| step.exit != 0).map(|step| format!("{}: {}", step.step, step.stderr.trim().lines().last().unwrap_or("it stopped"))).collect();
    if !out.join("scripts.txt").is_file() {
        return Err(format!("{name} does not build:\n  {}", if failed.is_empty() { "it wrote no scripts.txt".to_owned() } else { failed.join("\n  ") }));
    }
    let whole = failed.is_empty();
    for step in failed {
        println!("  a step of the build failed, Native's file stands for it: {step}");
    }

    let to = crate::setup::data_dir().join("sources").join(&name);
    let error = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    if to.is_dir() {
        std::fs::remove_dir_all(&to).map_err(|e| error(&to, e))?;
    }
    std::fs::create_dir_all(&to).map_err(|e| error(&to, e))?;
    let native = crate::build::find_modules().map(|modules| modules.join("Native")).filter(|native| native.is_dir()).ok_or("Warband's Native was not found")?;
    // what the source does not make, the game takes from Native
    for from in [&native, &out] {
        for entry in std::fs::read_dir(from).map_err(|e| error(from, e))?.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if base::is_table(&file) {
                std::fs::copy(entry.path(), to.join(&file)).map_err(|e| error(&entry.path(), e))?;
            }
        }
    }
    let home = place(source);
    match &home {
        Some(home) => println!("  its pictures, sounds and scenes: {}", home.display()),
        None => println!("  its pictures, sounds and scenes are not on this computer; Native's stand for them"),
    }
    let home = home.unwrap_or(native);
    let _ = std::fs::copy(home.join("module.ini"), to.join("module.ini"));
    base::mark(&to, &home, &name)?;
    let read = if whole { words(&staging, &python, &to.join(base::WORDS)) } else { Err("the build had errors".to_owned()) };
    if let Err(message) = read {
        println!("  the names of its local variables could not be read ({message}); they are named after what they hold");
    }
    drop(staged);
    Ok(to)
}

/// The words of the source: its constants, slots, operations and every record as it was typed.
fn words(staging: &Path, python: &Path, to: &Path) -> Result<(), String> {
    let script = staging.join("_uw_atlas_dump.py");
    std::fs::write(&script, crate::setup::ATLAS_DUMP_PY).map_err(|e| e.to_string())?;
    let mut run = Command::new(python);
    run.args(["-B", "-E", "-s"]).arg(&script).arg(to).current_dir(staging);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_uppercase().starts_with("PYTHON") {
            run.env_remove(&key);
        }
    }
    let output = run.output().map_err(|e| e.to_string())?;
    let fits = output.status.success() && uw_atlas::Atlas::from_path(to).is_ok();
    if !fits {
        let _ = std::fs::remove_file(to);
        let told = String::from_utf8_lossy(&output.stderr).lines().last().unwrap_or("its tables are not as the kit's").trim().to_owned();
        return Err(told);
    }
    Ok(())
}

/// The copy that is built, taken away when it is done with.
struct Staged(PathBuf);

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_says_where_it_builds_to() {
        assert_eq!(export_dir("# export_dir = \"C:/a/\"\r\nexport_dir = \"D:/Modules/My Mod/\" # here\r\n"), Some("D:/Modules/My Mod/"));
        assert_eq!(export_dir("export_dir = path + \"/dist/\""), None);
        assert_eq!(name(Path::new("Z:/mods/07-brytenwalda/source")), "07-brytenwalda");
        assert_eq!(name(Path::new("Z:/mods/economy/Module_system 1.134")), "economy");
    }
}
