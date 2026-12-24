//! A project's files as the compiler reads them: Pascal (`native_text = 4`) turned into the plain text, older
//! projects as they are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use uw_atlas::Atlas;
use uw_core::native::Native;
use uw_core::pascal::names::{Game, Means};
use uw_core::pascal::{self, each, Asked, Front, Made, Things};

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
    /// what the game itself has, without the mod
    pub game: Things,
    /// what its files tell of each other: kinds, cards, fields
    pub front: Front,
    /// what is wrong in a file that could be read all the same, on its lines as they are written
    pub also: Vec<String>,
    /// what is right and may not be what was meant
    pub notes: Vec<String>,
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

/// What the names of the game are, for [`pascal::names`]. Without its atlas only its things are known.
pub struct Theirs<'g> {
    dir: PathBuf,
    things: Things,
    atlas: Option<&'g Atlas>,
    native: Option<Native<'g>>,
}

impl<'g> Theirs<'g> {
    pub fn new(dir: &Path, things: &Things, atlas: Option<&'g Atlas>) -> Theirs<'g> {
        Theirs { dir: dir.to_owned(), things: things.clone(), atlas, native: atlas.and_then(Native::new) }
    }
}

impl Theirs<'_> {
    /// Is a thing of the game, of whatever kind, called that?
    pub fn is_thing(&self, name: &str) -> bool {
        self.things.kind(name).is_some()
    }
}

impl Game for Theirs<'_> {
    fn begins(&self, word: &str) -> bool {
        taken(word)
    }

    fn means(&self, name: &str) -> Option<Means> {
        self.native.as_ref()?.means(name)
    }

    fn calls(&self, name: &str) -> bool {
        self.native.as_ref().is_some_and(|native| native.game_calls(name))
    }

    fn is_head(&self, word: &str) -> bool {
        self.native.as_ref().is_some_and(|native| native.words().is_head(word))
    }

    fn has_word(&self, word: &str) -> bool {
        self.native.as_ref().is_some_and(|native| native.words().plain_words("game").any(|known| known == word))
    }

    fn has(&self, kind: &str, name: &str) -> bool {
        let meant = super::kind_meant(kind);
        if matches!(kind, "procedure" | "function") {
            return self.things.text_script(name).is_some() || self.atlas.is_some_and(|atlas| atlas.entries_named("scripts", name).next().is_some());
        }
        self.things.kind(name) == Some(meant) || self.native.as_ref().is_some_and(|native| native.has_thing(meant, name))
    }

    fn kind(&self, word: &str) -> String {
        super::kind_meant(word).to_owned()
    }

    fn wrote(&self, file: &Path) -> bool {
        // `troops/lords.uw`, `strings.uw`: a table of the game is one of them, or a folder
        let first = file.strip_prefix(&self.dir).ok().and_then(|file| file.components().next()).and_then(|first| first.as_os_str().to_str());
        first.map(|first| first.strip_suffix(".uw").unwrap_or(first)).is_some_and(|table| {
            matches!(table, "functions" | "missions" | "talks" | "map_events") || self.atlas.is_some_and(|atlas| atlas.tables.contains_key(table))
        })
    }

    fn wrote_nameless(&self, file: &Path) -> bool {
        file.strip_prefix(&self.dir).is_ok_and(|file| file == Path::new("map_events.uw") || file.starts_with("talks"))
    }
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
    /// `atlas`: what the names of the game are looked up in; without it a mod's name that is the game's too is not told
    /// from that, which does for what the pictures are taken from.
    pub fn open(dir: &Path, files: &[PathBuf], atlas: Option<&Atlas>) -> std::sync::Arc<Sources> {
        use std::hash::{Hash, Hasher};
        let read = each(files.iter().collect(), &|file: &PathBuf| (file, raw(file)));
        let mut hasher = std::hash::DefaultHasher::new();
        (dir, super::text_version(dir), &read, std::fs::read(dir.join(THINGS)).ok(), atlas.map(|atlas| (&atlas.kit_hash, atlas.ops.len()))).hash(&mut hasher);
        let key = hasher.finish();
        let mut last = LAST.lock().unwrap_or_else(|last| last.into_inner());
        if let Some(last) = last.as_ref().filter(|last| last.key == key) {
            return last.sources.clone();
        }
        let sources = std::sync::Arc::new(Sources::read(dir, read, atlas));
        *last = Some(Last { key, dir: dir.to_owned(), files: files.to_vec(), sources: sources.clone() });
        sources
    }

    /// What was read last, when it was these very files of `dir`: a build that goes on with what it has checked need
    /// not read them again, and takes no change made in between.
    pub fn last(dir: &Path, files: &[PathBuf]) -> Option<std::sync::Arc<Sources>> {
        let last = LAST.lock().unwrap_or_else(|last| last.into_inner());
        last.as_ref().filter(|last| last.dir == dir && last.files == files).map(|last| last.sources.clone())
    }

    fn read(dir: &Path, raw: Vec<(&PathBuf, Result<String, String>)>, atlas: Option<&Atlas>) -> Sources {
        if !is_pascal(dir) {
            return Sources { texts: raw.into_iter().map(|(file, text)| (file.clone(), text)).collect(), things: Things::default(), extras: Extras::default(), extended: Extended::default(), game: Things::default(), front: Front::default(), also: Vec::new(), notes: Vec::new(), twice: Vec::new() };
        }
        let mut things = Things::default();
        things.add_plain(&std::fs::read_to_string(dir.join(THINGS)).unwrap_or_default(), &str::to_owned);
        things.settle();
        let there: Vec<(&Path, &str)> = raw.iter().filter_map(|(file, text)| Some((file.as_path(), text.as_deref().ok()?))).collect();
        let game = things.clone();
        let (front, read) = Front::read_all(&there, &things, &Theirs::new(dir, &game, atlas));
        let mut read = read.into_iter();
        let mut made: Vec<(usize, Made)> = Vec::new();
        let mut asked = Asked::new();
        let mut also: Vec<String> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut raw: Vec<(&PathBuf, Result<String, String>)> = raw.iter().enumerate().map(|(at, (file, text))| {
            let laid = text.as_ref().map_err(String::clone).and_then(|_| read.next().expect("each file has its answer").map_err(|wrong| extend::as_written(wrong.said(file))));
            (*file, laid.map(|laid| {
                made.extend(laid.made.into_iter().map(|one| (at, one)));
                asked.extend(laid.asked);
                also.extend(laid.also.iter().map(|error| extend::as_written(format!("{}: {error}", file.display()))));
                notes.extend(laid.notes.iter().map(|note| format!("{}: {note}", file.display())));
                laid.text
            }))
        }).collect();
        raw.iter().filter_map(|(_, text)| text.as_ref().ok()).for_each(|text| things.add_pascal(text, &|kind| super::kind_meant(kind).to_owned()));
        made.iter().for_each(|(_, one)| things.add_pascal(&one.text, &|kind| super::kind_meant(kind).to_owned()));
        for answer in front.answers(&asked, &things) {
            let Some(at) = raw.iter().position(|(there, _)| **there == answer.file) else { continue };
            things.add_pascal(&answer.made.text, &|kind| super::kind_meant(kind).to_owned());
            match answer.wrong {
                None => made.push((at, answer.made)),
                Some(error) => raw[at].1 = Err(extend::as_written(format!("{}: {error}", answer.file.display()))),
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
            laid.into_iter().for_each(|error| *text = Err(extend::as_written(error)));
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
        Sources { texts: texts.into_iter().collect(), things, extras, extended, game, front, also, notes, twice }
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
