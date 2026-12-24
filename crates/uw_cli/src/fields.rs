//! The modder's own fields and lists in a project: their numbers from `fields.lock`, and the lock itself.

use std::path::Path;

use uw_core::native::{read::Field, Native};
use uw_core::pascal::fields::Told;
use uw_core::pascal::names::{as_said, is_language, Names};
use uw_decomp::fields::{self, Kept, Used, LOCK, MOD, SHIPPED};
use uw_decomp::project::{extend::AS_WRITTEN, source::Sources};

fn read(path: &Path) -> Result<Vec<Kept>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => fields::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The fields that are told, and what is wrong with the others: for the build and the editor.
pub fn found<'t>(native: &Native, all: &'t [Told], names: &Names) -> (Vec<Field>, Vec<(&'t Told, String)>) {
    let mut found: Vec<Field> = Vec::new();
    let mut errors = Vec::new();
    for told in all {
        // `pascal/names.rs` has told of these, and where they stand
        let known = told.of.is_none() && (names.is_twice(&told.name) || is_language(&as_said(&told.name)));
        let mut wrong = |message: String| {
            if !known {
                errors.push((told, message));
            }
        };
        match native.field_told(told) {
            Err(message) => wrong(message),
            Ok(field) => match found.iter().find(|other| other.of == field.of && other.name == field.name) {
                // `record Town` and `record Village` may both have it: they are parties
                Some(other) if *other == field && field.of.is_some() => {}
                Some(_) if field.of.is_some() => wrong(format!("a {} already has `{}` as something else (a town, a castle and a village are all parties): give both the same type, or another name", field.of.as_deref().unwrap_or(""), uw_core::pascal::camel(&field.name, false))),
                Some(_) => wrong(format!("there are two `{}`", uw_core::pascal::camel(&field.name, false))),
                None => found.push(field),
            },
        }
    }
    (found, errors)
}

/// Gives `native` what the project's files tell. Answers with the lock as it is to be; only a build writes it.
pub fn give(dir: &Path, native: &mut Native, sources: &Sources, files: &[std::path::PathBuf]) -> Result<Vec<Kept>, Vec<String>> {
    let all = sources.front.told();
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let mut kept = read(&dir.join(LOCK)).map_err(|e| vec![e])?;
    let (found, errors) = found(native, &all, &sources.front.names);
    let errors: Vec<String> = errors.into_iter().map(|(told, message)| format!("{}: line {}: {message}", told.file.display(), told.line + AS_WRITTEN)).collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    let asked: Vec<_> = found
        .iter()
        .map(|field| {
            let of = if field.of.is_none() { MOD } else { field.space() };
            (of.to_owned(), format!("{}: {}{}", as_said(&field.name), if field.bounds.is_some() { "list of " } else { "" }, field.is_word()), field.bounds)
        })
        .collect();
    // looking through the whole game is only needed for a new one
    let places = |kept: &[Kept], one: &(String, String, Option<(i64, i64)>)| {
        let known = kept.iter().find(|known| known.of == one.0 && known.what == one.1);
        known.is_some_and(|known| one.2.zip(known.places).is_none_or(|((low, high), (from, to))| from <= low && high <= to))
    };
    let mut used = Used::default();
    if !asked.iter().all(|one| places(&kept, one)) {
        used = Used::of(native.atlas());
        files.iter().filter_map(|file| sources.text(file).ok()).for_each(|text| used.text(text));
        used.taken(read(&dir.join(crate::base::FOLDER).join(SHIPPED)).map_err(|e| vec![e])?);
    }
    let slots = fields::give(&mut kept, &asked, &used);
    for (field, slot) in found.into_iter().zip(slots) {
        native.add_field(Field { slot, ..field });
    }
    Ok(kept)
}

/// Writes the lock when it changed, and what the built module says of its fields.
pub fn save(dir: &Path, out: &Path, name: &str, kept: &[Kept], json: bool) -> Result<(), String> {
    let put = |path: &Path, text: &str| crate::build::atomic_write_bytes(path, text.as_bytes());
    let lock = dir.join(LOCK);
    // fields that are gone keep their numbers, and the next mod must not take them
    let kept = if kept.is_empty() { read(&lock)? } else { kept.to_vec() };
    let text = fields::print(&kept);
    if !kept.is_empty() && std::fs::read_to_string(&lock).ok().as_deref() != Some(&text) {
        put(&lock, &text)?;
        if json {
            crate::build::json_event(serde_json::json!({"event": "wrote", "file": LOCK}));
        } else {
            println!("wrote     {LOCK} (commit it: saved games depend on these numbers)");
        }
    }
    let mut all = read(&dir.join(crate::base::FOLDER).join(SHIPPED))?;
    all.extend(kept.into_iter().map(|one| Kept { what: format!("{name}/{}", one.what), ..one }));
    if all.is_empty() { Ok(()) } else { put(&out.join(SHIPPED), &fields::print(&all)) }
}

/// The fields of a built module.
pub fn shipped(module: &Path) -> Result<Vec<Kept>, String> {
    read(&module.join(SHIPPED))
}
