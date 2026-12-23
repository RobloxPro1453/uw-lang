//! A project's files as the compiler reads them: Pascal (`native_text = 4`) turned into the plain text, older
//! projects as they are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use uw_core::pascal::{self, Cards, Made, Things};

use super::extend::{self, Extended};
use super::extras::Extras;

/// Every thing of Native by kind and name, so a name means the same whatever files the modder deletes.
const THINGS: &str = ".uw/native.things";
/// The names the game's records have here; no cards.
const NAMES: &str = crate::names::FILE;

/// Is this project written in Pascal?
pub fn is_pascal(dir: &Path) -> bool {
    super::text_version(dir) >= 4
}

/// The plain text of a project's files.
#[derive(Clone)]
pub struct Sources {
    texts: HashMap<PathBuf, Result<String, String>>,
    /// what a name alone means
    pub things: Things,
    /// its pictures and the `game` card
    pub extras: Extras,
    /// what one file says of another one's things
    pub extended: Extended,
    /// its own kinds of card
    pub cards: Cards,
    /// kinds of the mod's own: `type Sky = (Clear, Storm);`
    pub types: pascal::types::Types,
    /// what the modder gives the things of the game, and the mod's own lists
    pub fields: Vec<pascal::fields::Told>,
    /// what stands in two files
    pub twice: Vec<String>,
}

/// A word that begins something already, so no card can be called that.
pub fn taken(word: &str) -> bool {
    super::kind_meant(word) != word
        || super::KINDS.iter().any(|(kit, _)| *kit == word)
        || matches!(word, "procedure" | "function" | "talk" | "on" | "every" | "const" | "type" | "extend" | "card" | "record" | "screen" | "hud" | "var" | "game" | "begin" | "end")
        || super::cards::kind(word).is_some()
        || super::cards::RECORDS.contains(&word)
}

/// What was read last, and the text it was read from: a build asks twice for the same files.
static LAST: std::sync::Mutex<Option<Last>> = std::sync::Mutex::new(None);

struct Last {
    key: u64,
    dir: PathBuf,
    files: Vec<PathBuf>,
    sources: std::sync::Arc<Sources>,
}

impl Sources {
    pub fn open(dir: &Path, files: &[PathBuf]) -> std::sync::Arc<Sources> {
        use std::hash::{Hash, Hasher};
        let read = each(files.iter().collect(), &|file: &PathBuf| (file, raw(file)));
        let mut hasher = std::hash::DefaultHasher::new();
        (dir, super::text_version(dir), &read, std::fs::read(dir.join(THINGS)).ok()).hash(&mut hasher);
        let key = hasher.finish();
        let mut last = LAST.lock().unwrap_or_else(|last| last.into_inner());
        if let Some(last) = last.as_ref().filter(|last| last.key == key) {
            return last.sources.clone();
        }
        let sources = std::sync::Arc::new(Sources::read(dir, read));
        *last = Some(Last { key, dir: dir.to_owned(), files: files.to_vec(), sources: sources.clone() });
        sources
    }

    /// What was read last, when it was these very files of `dir`: a build that goes on with what it has checked need
    /// not read them again, and takes no change made in between.
    pub fn last(dir: &Path, files: &[PathBuf]) -> Option<std::sync::Arc<Sources>> {
        let last = LAST.lock().unwrap_or_else(|last| last.into_inner());
        last.as_ref().filter(|last| last.dir == dir && last.files == files).map(|last| last.sources.clone())
    }

    fn read(dir: &Path, raw: Vec<(&PathBuf, Result<String, String>)>) -> Sources {
        if !is_pascal(dir) {
            return Sources { texts: raw.into_iter().map(|(file, text)| (file.clone(), text)).collect(), things: Things::default(), extras: Extras::default(), extended: Extended::default(), cards: Cards::default(), types: Default::default(), fields: Vec::new(), twice: Vec::new() };
        }
        let mut types = pascal::types::Types::default();
        let mut things = Things::default();
        things.add_plain(&std::fs::read_to_string(dir.join(THINGS)).unwrap_or_default(), &str::to_owned);
        let raw: Vec<_> = raw.into_iter().map(|(file, text)| (file, text.and_then(|text| types.learn(file, &text, &taken).and_then(|()| types.clash(file, &things)).map(|()| text).map_err(|e| format!("{}: {e}", file.display()))))).collect();
        let raw: Vec<_> = raw.into_iter().map(|(file, text)| (file, text.map(|text| types.plain(&text)))).collect();
        let mut fields = Vec::new();
        let raw: Vec<_> = raw.into_iter().map(|(file, text)| (file, text.and_then(|text| {
            let (text, told) = pascal::fields::learn(file, &text).map_err(|e| format!("{}: {e}", file.display()))?;
            // a text is kept as the name of a troop of its own
            let mut text = text;
            for one in told.iter().filter(|one| one.of.is_none() && one.bounds.is_none() && matches!(one.is.as_str(), "text" | "string") && !fields.iter().any(|known: &pascal::fields::Told| known.of.is_none() && known.name == one.name)) {
                let holder = pascal::camel(&uw_core::native::read::text_holder(&one.name), true);
                text.push_str(&format!("\n\ntroop {holder};\nbegin\n  name := ' ';\n  pluralName := ' ';\n  flags := [hero, inactive];\n  faction := Commoners;\nend;\n"));
            }
            pascal::fields::add(&mut fields, told);
            Ok(text)
        }))).collect();
        let mut cards = Cards::of_game(&things);
        let raw: Vec<_> = raw.into_iter().map(|(file, text)| (file, text.and_then(|text| cards.learn(file, &text, &taken).map_err(|e| format!("{}: {e}", file.display()))))).collect();
        let mut made: Vec<(usize, Made)> = Vec::new();
        let raw: Vec<_> = raw.into_iter().enumerate().map(|(at, (file, text))| {
            let laid = text.and_then(|text| cards.lay(file, &text).map_err(|e| format!("{}: {e}", file.display())));
            (file, laid.map(|(text, all)| {
                cards.count(file, &all);
                made.extend(all.into_iter().map(|one| (at, one)));
                text
            }))
        }).collect();
        // what is asked of all cards of a kind, now that each is known
        let mut asked = pascal::Asked::new();
        let mut raw: Vec<_> = raw.into_iter().map(|(file, text)| (file, text.and_then(|text| cards.ask(&text, &mut asked).map_err(|e| format!("{}: {e}", file.display()))))).collect();
        for (at, one) in &mut made {
            match cards.ask(&one.text, &mut asked) {
                Ok(text) => one.text = text,
                Err(e) => raw[*at].1 = Err(format!("{}: line {}: {}", one.from.display(), one.line(e.line), e.message)),
            }
        }
        raw.iter().filter_map(|(_, text)| text.as_ref().ok()).for_each(|text| things.add_pascal(text, &|kind| super::kind_meant(kind).to_owned()));
        made.iter().for_each(|(_, one)| things.add_pascal(&one.text, &|kind| super::kind_meant(kind).to_owned()));
        for (file, answer) in cards.answers(&asked, &things) {
            let Some(at) = raw.iter().position(|(there, _)| **there == file) else { continue };
            match answer {
                Ok(one) => {
                    things.add_pascal(&one.text, &|kind| super::kind_meant(kind).to_owned());
                    made.push((at, one));
                }
                Err(error) => raw[at].1 = Err(error),
            }
        }
        let texts = each(raw, &|(file, text)| {
            let text = text.and_then(|text| pascal::read_lines(&text, &things).map_err(|e| format!("{}: {e}", file.display())));
            (file.clone(), text)
        });
        let mut extras = Extras::default();
        let mut extended = Extended::default();
        extended.things = things.clone();
        let mut texts: Vec<(PathBuf, Result<String, String>)> = texts
            .into_iter()
            .map(|(file, read)| {
                let text = read.map(|(text, lines)| {
                    extended.reads(&file, lines);
                    text
                });
                (file, text)
            })
            .collect();
        for (at, one) in &made {
            let (file, text) = &mut texts[*at];
            let laid = text.as_mut().ok().and_then(|text| extended.lay(file, text, one, &things).err());
            laid.into_iter().for_each(|error| *text = Err(error));
        }
        let twice = extend::twice(&texts).into_iter().map(|error| extended.said(error)).collect();
        let extended = extend::put(&mut texts, extended);
        for (file, text) in &mut texts {
            if let Ok(plain) = text {
                *text = extras.take(plain, file).map_err(|e| extended.said(format!("{}: {e}", file.display())));
            }
        }
        for (file, text) in &mut texts {
            if let Ok(plain) = text {
                plain.push_str(&extras.records(file));
            }
        }
        Sources { texts: texts.into_iter().collect(), things, extras, extended, cards, types, fields, twice }
    }

    /// The text of one of the files it was opened with.
    pub fn text(&self, file: &Path) -> Result<&str, String> {
        match self.texts.get(file) {
            Some(Ok(text)) => Ok(text),
            Some(Err(error)) => Err(error.clone()),
            None => Err(format!("{}: this file was not read", file.display())),
        }
    }
}

fn raw(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Turns the project `uw new` just wrote into Pascal. Nothing is changed unless every file comes back as it was.
pub fn to_pascal(dir: &Path) -> Result<(), String> {
    let (mut files, mut errors) = (Vec::new(), Vec::new());
    super::load::collect_uw_files(dir, &mut files, &mut errors);
    if let Some(error) = errors.into_iter().next() {
        return Err(error);
    }
    files.retain(|file| file.file_name().is_none_or(|name| name != NAMES));
    let texts = files.iter().map(|file| Ok((file, raw(file)?))).collect::<Result<Vec<_>, String>>()?;
    let mut things = Things::default();
    texts.iter().for_each(|(_, text)| things.add_plain(text, &|kind| super::kind_meant(kind).to_owned()));
    let written = each(texts, &|(file, text)| {
        let step = pascal::write(&text, &things).map_err(|e| e.to_string()).and_then(|out| {
            let said = |e: pascal::Error| format!("{e}\n    {}", out.lines().nth(e.line.saturating_sub(1)).unwrap_or_default().trim());
            pascal::same_plain(&text, &pascal::read(&out, &things).map_err(said)?).map(|()| out)
        });
        step.map(|out| (file, out)).map_err(|e| format!("{}: {e}", file.display()))
    });
    let wrong: Vec<&str> = written.iter().filter_map(|step| step.as_ref().err()).take(20).map(String::as_str).collect();
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    for (file, text) in written.into_iter().flatten() {
        super::write_file(file, &text)?;
    }
    super::write_file(&dir.join(THINGS), &things.plain())?;
    let toml = dir.join("uw.toml");
    let text = raw(&toml)?;
    super::write_file(&toml, &text.replacen("native_text = 3", "native_text = 4", 1))
}

/// Does `step` to each, on as many threads as the machine has.
fn each<T: Send, U: Send>(items: Vec<T>, step: &(dyn Fn(T) -> U + Sync)) -> Vec<U> {
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let size = items.len().div_ceil(threads).max(1);
    let mut items = items.into_iter();
    let parts: Vec<Vec<T>> = std::iter::from_fn(|| Some(items.by_ref().take(size).collect::<Vec<_>>()).filter(|part| !part.is_empty())).collect();
    std::thread::scope(|scope| {
        let running: Vec<_> = parts.into_iter().map(|part| scope.spawn(move || part.into_iter().map(step).collect::<Vec<_>>())).collect();
        running.into_iter().flat_map(|thread| thread.join().expect("no step panics")).collect()
    })
}
