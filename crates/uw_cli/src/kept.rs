//! What a project was last read as, kept in its `target/uw-cache/`: an unchanged project is not read again.
//!
//! The key is made of what goes in: every file of the project but `target/`, by its content; the atlas and the
//! schemas as they were handed in; and this program's own file. How the folder was written (`uw play` says it whole,
//! `uw check` as it was typed) does not count: paths are kept without it. Whatever is not exactly as it was, and whatever is
//! wrong with the kept file itself, is read anew. A project with mistakes is never kept.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use uw_atlas::Atlas;
use uw_decomp::project::{extras::Extras, sal_b17_mixed::MixedReport, LanguageName, LordLine};
use uw_decomp::records::Schema;

use crate::build_project::ReadRecords;

const FOLDER: &str = "uw-cache";
const RECORDS: &str = "records.json";
/// Set, nothing is taken from the cache and nothing is kept.
const OFF: &str = "UW_NO_CACHE";
/// Only a build reads the first two, and it reads them itself; the third is empty, and held while one runs.
const NOT_READ: [&str; 3] = ["variables.lock", "quick_strings.lock", ".uw-rename.lock"];
/// Files that are carried along and not looked into: that they are there is all that counts.
const CARRIED: [&str; 18] = ["play", "md", "csv", "png", "jpg", "jpeg", "bmp", "tga", "dds", "brf", "sco", "ogg", "wav", "mp3", "fx", "fxo", "ttf", "exe"];

type Hash = [u8; 32];

/// A file, its size and its time.
type Seen = Vec<(PathBuf, u64, Option<std::time::SystemTime>)>;

/// What a project is read from, before it is read.
pub struct Before {
    key: String,
    /// of the atlas and this program alone
    game: String,
    seen: Seen,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    /// a table's records: the number of the game's own one, or -1 for the next of `own`
    tables: BTreeMap<String, Vec<i32>>,
    own: BTreeMap<String, Vec<Json>>,
    owners: BTreeMap<String, String>,
    names: Vec<LanguageName>,
    lords: Vec<LordLine>,
    report: MixedReport,
    extras: Extras,
    /// said each time, not only when the project is read
    notes: Vec<String>,
}

/// Stands for the project's folder in a kept path; no text has it.
const HERE: char = '\0';

impl Kept {
    /// Every text that may say where a file is.
    fn paths(&mut self, change: &dyn Fn(&mut String)) {
        let file = |path: &mut PathBuf| {
            if let Some(mut text) = path.to_str().map(str::to_owned) {
                change(&mut text);
                *path = PathBuf::from(text);
            }
        };
        self.lords.iter_mut().for_each(|lord| change(&mut lord.file));
        self.report.places.iter_mut().for_each(|place| change(&mut place.said));
        self.report.warnings.iter_mut().for_each(change);
        self.notes.iter_mut().for_each(change);
        self.extras.pictures.values_mut().for_each(|(path, _)| file(path));
        self.extras.settings.iter_mut().for_each(|setting| file(&mut setting.file));
    }
}

/// How the path of a file in `dir` begins.
fn folder(dir: &Path) -> String {
    let whole = dir.join("x").display().to_string();
    whole[..whole.len() - 1].to_owned()
}

/// `text` with [`HERE`] wherever a path in it begins with `folder`.
fn without(text: &str, folder: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(folder) {
        out.push_str(&rest[..at]);
        let begins = !out.ends_with(|c: char| c.is_alphanumeric() || c == HERE || "\\/._-:".contains(c));
        if begins {
            out.push(HERE);
        } else {
            out.push_str(folder);
        }
        rest = &rest[at + folder.len()..];
    }
    out + rest
}

pub struct Found {
    pub read: ReadRecords,
    pub extras: Extras,
    pub notes: Vec<String>,
}

/// Where to keep what follows from the game alone, for the project whose files were looked at last.
static GAME: std::sync::Mutex<Option<(PathBuf, String)>> = std::sync::Mutex::new(None);

/// [`Before::game`] of the project in `dir`, when that is the one that was read last.
pub fn of_the_game(dir: &Path) -> Option<Place> {
    let game = GAME.lock().unwrap_or_else(|last| last.into_inner());
    game.as_ref().filter(|(of, _)| of == dir).map(|(_, key)| Place::new(dir, key))
}

fn off() -> bool {
    std::env::var_os(OFF).is_some_and(|value| !value.is_empty() && value != "0")
}

/// Where something is kept, and what it was made from.
pub struct Place {
    folder: PathBuf,
    key: String,
}

impl Place {
    fn new(dir: &Path, key: &str) -> Place {
        Place { folder: dir.join("target").join(FOLDER), key: key.to_owned() }
    }

    /// What was kept as `name`, when it was made from the very same.
    pub fn last<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        let text = std::fs::read(self.folder.join(name)).ok()?;
        let line = text.iter().position(|byte| *byte == b'\n')?;
        let (head, body) = (&text[..line], &text[line + 1..]);
        (head == self.head(body).as_bytes()).then(|| serde_json::from_slice(body).ok())?
    }

    /// Keeps it. It is only a speed-up: nothing is said when that fails.
    pub fn keep(&self, name: &str, what: &impl Serialize) {
        let Ok(body) = serde_json::to_vec(what) else { return };
        let mut text = self.head(&body).into_bytes();
        text.push(b'\n');
        text.extend(body);
        put(&self.folder, name, &text);
    }

    fn head(&self, body: &[u8]) -> String {
        format!("{} {}", self.key, hex(&Sha256::digest(body)))
    }
}

/// Every file the project may be read from. Of `target/`, only what the readers would take for the modder's own.
fn walk(dir: &Path, top: bool, in_target: bool, out: &mut Seen) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let (path, is) = (entry.path(), entry.file_type()?);
        let name = entry.file_name();
        if is.is_dir() || is.is_symlink() && path.is_dir() {
            let name = name.to_string_lossy();
            if !name.starts_with('.') || top && matches!(&*name, ".uw" | crate::base::FOLDER) {
                walk(&path, false, in_target || top && name == "target", out)?;
            }
        } else if in_target && path.extension().is_none_or(|ext| ext != "uw") || top && NOT_READ.iter().any(|not| name == *not) {
            continue;
        } else {
            // the entry of a link tells of the link
            let about = if is.is_symlink() { std::fs::metadata(&path)? } else { entry.metadata()? };
            out.push((path, about.len(), about.modified().ok()));
        }
    }
    Ok(())
}

fn seen(dir: &Path) -> Option<Seen> {
    let mut out = Vec::new();
    walk(dir, true, false, &mut out).ok()?;
    out.sort();
    Some(out)
}

/// Feeds what is written to it to the hash.
struct Into256(Sha256);

impl Write for Into256 {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn hash_json(value: &impl Serialize) -> Option<Hash> {
    let mut out = std::io::BufWriter::with_capacity(1 << 16, Into256(Sha256::new()));
    serde_json::to_writer(&mut out, value).ok()?;
    Some(out.into_inner().ok()?.0.finalize().into())
}

fn hash_file(path: &Path) -> Option<Hash> {
    Some(Sha256::digest(std::fs::read(path).ok()?).into())
}

impl Before {
    /// `None` when something cannot be read: then nothing is kept.
    pub fn of(dir: &Path, atlas: &Atlas, schemas: &[Schema]) -> Option<Before> {
        *GAME.lock().unwrap_or_else(|last| last.into_inner()) = None;
        if off() {
            return None;
        }
        let seen = seen(dir)?;
        let read = |file: &&(PathBuf, u64, Option<std::time::SystemTime>)| {
            let carried = file.0.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| CARRIED.contains(&&*ext.to_ascii_lowercase()));
            if carried { Some([0; 32]) } else { hash_file(&file.0) }
        };
        let threads = std::thread::available_parallelism().map_or(4, usize::from);
        let (files, atlas, me) = std::thread::scope(|scope| {
            let atlas = scope.spawn(|| hash_json(&(atlas, atlas.game_names())));
            let me = scope.spawn(|| hash_file(&std::env::current_exe().ok()?));
            let parts: Vec<_> = seen.chunks(seen.len().div_ceil(threads).max(1)).map(|part| scope.spawn(move || part.iter().map(|file| read(&file)).collect::<Option<Vec<Hash>>>())).collect();
            let files: Option<Vec<Vec<Hash>>> = parts.into_iter().map(|part| part.join().ok()?).collect();
            (files, atlas.join().ok().flatten(), me.join().ok().flatten())
        });
        let mut hash = Sha256::new();
        hash.update(me?);
        hash.update(atlas?);
        let game = hex(&hash.clone().finalize());
        let put = |hash: &mut Sha256, text: &str| {
            hash.update((text.len() as u64).to_le_bytes());
            hash.update(text);
        };
        put(&mut hash, &format!("{:?}", dir.canonicalize().ok()?));
        put(&mut hash, &format!("{schemas:?}"));
        for ((path, ..), content) in seen.iter().zip(files?.into_iter().flatten()) {
            put(&mut hash, &format!("{:?}", path.strip_prefix(dir).ok()?));
            hash.update(content);
        }
        *GAME.lock().unwrap_or_else(|last| last.into_inner()) = Some((dir.to_owned(), game.clone()));
        Some(Before { key: hex(&hash.finalize()), game, seen })
    }

    /// Where to keep what is the same whatever the project says.
    pub fn game(&self, dir: &Path) -> Place {
        Place::new(dir, &self.game)
    }

    /// What the project was read as the last time, when nothing has changed since.
    pub fn last(&self, dir: &Path, atlas: &Atlas) -> Option<Found> {
        let mut kept: Kept = Place::new(dir, &self.key).last(RECORDS)?;
        let folder = folder(dir);
        kept.paths(&|text| *text = text.replace(HERE, &folder));
        // a picture may stand outside the project's folder
        if !crate::extras::problems(dir, &kept.extras).is_empty() {
            return None;
        }
        let mut own = kept.own;
        let mut records = BTreeMap::new();
        for (table, rows) in kept.tables {
            let native = atlas.tables.get(&table).map_or(&[][..], |table| &table.entries);
            let mut own = own.remove(&table).unwrap_or_default().into_iter();
            let rows: Option<Vec<Json>> = rows.into_iter().map(|at| if at < 0 { own.next() } else { native.get(at as usize).map(|entry| entry.value.clone()) }).collect();
            records.insert(table, rows?);
        }
        Some(Found { read: (records, kept.owners, kept.names, kept.lords, kept.report), extras: kept.extras, notes: kept.notes })
    }

    /// Keeps what was read, unless a file changed while it was.
    pub fn keep(&self, dir: &Path, atlas: &Atlas, read: &ReadRecords, extras: Extras, notes: Vec<String>) {
        if seen(dir).as_ref() != Some(&self.seen) {
            return;
        }
        let (records, owners, names, lords, report) = read;
        let (mut tables, mut own) = (BTreeMap::new(), BTreeMap::new());
        for (table, rows) in records {
            let native = atlas.tables.get(table).map_or(&[][..], |table| &table.entries);
            let (mut next, mut others) = (0, Vec::new());
            let numbers: Vec<i32> = rows
                .iter()
                .map(|row| match (next..native.len().min(next + 4)).find(|at| native[*at].value == *row) {
                    Some(at) => {
                        next = at + 1;
                        at as i32
                    }
                    None => {
                        others.push(row.clone());
                        -1
                    }
                })
                .collect();
            tables.insert(table.clone(), numbers);
            own.insert(table.clone(), others);
        }
        let folder = folder(dir);
        let mut kept = Kept { tables, own, owners: owners.clone(), names: names.clone(), lords: lords.clone(), report: report.clone(), extras, notes };
        kept.paths(&|text| *text = without(text, &folder));
        Place::new(dir, &self.key).keep(RECORDS, &kept);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Writes beside it and moves it there, so that another `uw` finds the old one or the new one, never a half.
fn put(folder: &Path, name: &str, bytes: &[u8]) {
    static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let half = folder.join(format!("{name}.{}-{number}", std::process::id()));
    let done = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&half, bytes)).and_then(|()| std::fs::rename(&half, folder.join(name)));
    if done.is_err() {
        let _ = std::fs::remove_file(&half);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas(op: u64) -> Atlas {
        let op = serde_json::json!({"name": "eq", "code": op, "line": 1, "signature": "", "lhs": false, "can_fail": true, "global_lhs": false});
        Atlas::from_str(&serde_json::json!({"schema": 1, "kit_hash": null, "hooks": [], "ranges": [], "ops": [op], "tables": {}}).to_string()).unwrap()
    }

    #[test]
    fn whatever_a_project_is_read_from_is_in_its_key() {
        let dir = std::env::temp_dir().join(format!("uw_kept_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("talks")).unwrap();
        std::fs::create_dir_all(dir.join(".uw")).unwrap();
        std::fs::create_dir_all(dir.join("target/uw-play")).unwrap();
        let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
        let key = || Before::of(&dir, &atlas(31), &[]).unwrap().key;
        write("uw.toml", "native_text = 4\n");
        write("talks/a.uw", "one");
        write(".uw/native.sums", "x");
        let first = key();
        assert_eq!(key(), first);
        assert_ne!(Before::of(&dir, &atlas(32), &[]).unwrap().key, first);

        // the same size and the same time
        let time = std::fs::metadata(dir.join("talks/a.uw")).unwrap().modified().unwrap();
        write("talks/a.uw", "two");
        std::fs::File::options().write(true).open(dir.join("talks/a.uw")).unwrap().set_modified(time).unwrap();
        assert_ne!(key(), first);
        write("talks/a.uw", "one");
        assert_eq!(key(), first);

        for (file, text) in [("talks/b.uw", ""), (".uw/native.sums", "y"), ("order.lock", "z"), ("back.png", "p"), ("target/mine.uw", "t")] {
            let had = std::fs::read(dir.join(file)).ok();
            write(file, text);
            assert_ne!(key(), first, "{file}");
            match had {
                Some(had) => std::fs::write(dir.join(file), had).unwrap(),
                None => std::fs::remove_file(dir.join(file)).unwrap(),
            }
            assert_eq!(key(), first, "{file}");
        }
        std::fs::rename(dir.join("talks/a.uw"), dir.join("talks/c.uw")).unwrap();
        assert_ne!(key(), first);
        std::fs::rename(dir.join("talks/c.uw"), dir.join("talks/a.uw")).unwrap();

        // what a build makes, and what only a build reads
        write("target/uw-play/game.json", "{}");
        write("variables.lock", "v");
        assert_eq!(key(), first);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_is_kept_without_the_folder() {
        let back = |text: &str| text.replace(HERE, "D:/mods/m/");
        assert_eq!(back(&without("m/a.uw: line 3: as in m/b.uw", "m/")), "D:/mods/m/a.uw: line 3: as in D:/mods/m/b.uw");
        assert_eq!(back(&without("m/m/a.uw and team/b, `m/c`", "m/")), "D:/mods/m/m/a.uw and team/b, `D:/mods/m/c`");
    }

    #[test]
    fn what_is_broken_or_another_ones_is_not_taken() {
        let dir = std::env::temp_dir().join(format!("uw_kept_place_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = Place::new(&dir, "k");
        let file = dir.join("target").join(FOLDER).join("a.json");
        let last = || place.last::<Vec<String>>("a.json");
        assert_eq!(last(), None);
        let what = vec!["one".to_owned(), "two\n".to_owned()];
        place.keep("a.json", &what);
        assert_eq!(last().as_ref(), Some(&what));
        assert_eq!(Place::new(&dir, "other").last::<Vec<String>>("a.json"), None);
        let whole = std::fs::read(&file).unwrap();
        for at in 0..whole.len() {
            std::fs::write(&file, &whole[..at]).unwrap();
            assert_eq!(last(), None, "cut off at {at}");
            let mut wrong = whole.clone();
            wrong[at] ^= 1;
            std::fs::write(&file, wrong).unwrap();
            assert_eq!(last(), None, "wrong at {at}");
        }
        place.keep("a.json", &what);
        assert_eq!(last().as_ref(), Some(&what));

        // many at once: whoever reads finds one of them, whole, and nothing is left lying about
        std::thread::scope(|scope| {
            for n in 0..4 {
                let (place, last) = (&place, &last);
                scope.spawn(move || {
                    for m in 0..30 {
                        place.keep("a.json", &vec![format!("{n} {m}"); 2000]);
                        // while it is moved there it may not be there for a moment
                        assert!(last().is_none_or(|found| found.len() == 2000 && found.iter().all(|one| *one == found[0])));
                    }
                });
            }
        });
        assert!(last().is_some());
        assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
