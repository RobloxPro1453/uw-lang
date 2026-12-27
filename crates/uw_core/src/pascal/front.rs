//! One way in for everything a mod tells, for the build and the editor alike.
//!
//! What stands in one file is known in all the others (`type Sky = (Clear, Storm);`, `card Guard(level);`), so all
//! files are learned before any of them is read. That goes in steps, one behind the other: each learns what a file
//! tells it from what the steps before left of the text, and then writes the text without that.
//!
//! **To add a step** write `pascal/<name>.rs` with the two functions below, `mod <name>;` in `mod.rs`, and one line in
//! the list at `steps!`, at the place it has in the row. The line says the module and what the step knows: `()` when it
//! only changes the text, else a type with `Clone`, `Default` and [`Knows`]; that becomes `front.<name>`. Nothing else
//! has to know of it, not the build, not the editor.
//!
//! ```text
//! /// Remembers what the file tells, in place of what it told before.
//! pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error>
//! /// Writes the text without it.
//! pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong>
//! ```
//!
//! What a step has to keep:
//! - every line stays where it is: what is taken out leaves its `\n`s (`cards::blank`), and what is put in for one
//!   line stands on that line. More lines may only come behind the last one;
//! - the columns too where that is possible, since the editor marks a word by its place: `blank` leaves spaces;
//! - `learn` forgets only what `reading.file` told, and only once it could read the file: a person is typing in it,
//!   and the other files still use what it told a moment ago. One mistake does not keep the rest from being learned;
//! - what is known must not hang on which file was learned first: the editor learns them as they are typed. When two
//!   files tell the same, the one whose path comes first counts. That it is told twice is for `lay` to say, which runs
//!   when every file was learned: in each of the files, by [`Laid::also`]. `lay` runs on many files at
//!   once;
//! - [`Knows::told_by`] names all a file told. When something with [`Said::elsewhere`] changes, each file that has its
//!   name in it is learned again; leave that off for what does not change how another file is written;
//! - a step behind `cards` changes what the cards stand for as well: [`Laid::change`] does both;
//! - an error has the line of the file that is read; one in a card's own kind goes through `Laid::change`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::cards::{Cards, Made};
use super::fields::Told;
use super::names::{as_said, Game, Names};
use super::rows::{Answer, Asked};
use super::inner::Inner;
use super::token::{camel, Error};
use super::types::Types;
use super::Things;

/// The file a step learns from, and what is known without the mod.
pub struct Reading<'r> {
    pub file: &'r Path,
    /// what the game itself has, without the mod
    pub things: &'r Things,
    /// what its words and names mean
    pub game: &'r dyn Game,
}

/// A file in the plain language.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Laid {
    /// every line is where the modder wrote it
    pub text: String,
    /// what its cards and screens stand for
    pub made: Vec<Made>,
    /// what it asks of all cards of a kind; [`Front::answers`] has the functions for it
    pub asked: Asked,
    /// what is wrong and does not keep the rest from being read; the build ends with it all the same
    pub also: Vec<Error>,
    /// what is right and may not be what was meant
    pub notes: Vec<Error>,
}

impl Laid {
    /// Writes the text and all that was made of it anew; `new` gets the card, too, when the text is what one stands for.
    /// It gives the text as far as it could be written and the first mistake: one does not keep the rest from being
    /// written, which an editor goes on with.
    pub(super) fn change(&mut self, new: &mut dyn FnMut(&str, Option<&Made>) -> (String, Option<Error>)) -> Result<(), Wrong> {
        let (text, error) = new(&self.text, None);
        self.text = text;
        let mut wrong = error.map(Wrong::from);
        for one in &mut self.made {
            let (text, error) = new(&one.text, Some(one));
            one.text = text;
            if let Some(e) = error {
                // a screen says it at its own line
                let card = one.lines.is_none().then(|| one.card.clone());
                let there = There { file: one.from.clone(), line: one.line(e.line), card };
                wrong.get_or_insert(Wrong { there: Some(there), error: Error { line: one.used, message: e.message } });
            }
        }
        wrong.map_or(Ok(()), Err)
    }
}

/// What a step knows of the files.
pub trait Knows {
    /// All that `file` told.
    fn told_by(&self, file: &Path) -> Vec<Said>;
}

/// One thing a file told.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    /// what other files say it by
    pub name: String,
    /// everything there is to know of it
    pub all: String,
    /// a file that says the name may be written in another way for it, or tell something else
    pub elsewhere: bool,
}

impl Knows for () {
    fn told_by(&self, _: &Path) -> Vec<Said> {
        Vec::new()
    }
}

/// The place in a kind of card that a mistake comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct There {
    pub file: PathBuf,
    pub line: usize,
    /// `guard RedJack`, the card it was seen in
    pub card: Option<String>,
}

/// What is wrong in a file, on the line that has to do with it, and where it really stands when that is in the kind of
/// one of its cards.
#[derive(Debug, Clone, PartialEq)]
pub struct Wrong {
    pub error: Error,
    pub there: Option<There>,
}

impl From<Error> for Wrong {
    fn from(error: Error) -> Wrong {
        Wrong { error, there: None }
    }
}

impl Wrong {
    /// `guard.uw: line 4: …`; `file` is the one that was read.
    pub fn said(&self, file: &Path) -> String {
        match &self.there {
            Some(There { file: from, line, card }) => {
                let of = card.as_ref().map_or(String::new(), |card| format!(" (in `{card}`, {} line {})", file.display(), self.error.line));
                format!("{}: line {line}: {}{of}", from.display(), self.error.message)
            }
            None => format!("{}: {}", file.display(), self.error),
        }
    }
}

struct Step {
    learn: fn(&mut Front, &Reading, &Laid) -> Result<(), Error>,
    lay: fn(&Front, &Path, &mut Laid) -> Result<(), Wrong>,
}

macro_rules! steps {
    ($($(#[$about:meta])* $name:ident: $knows:ty,)*) => {
        /// What all files of a mod tell of each other, before any of them is read.
        #[derive(Debug, Clone, Default)]
        pub struct Front {
            $($(#[$about])* pub $name: $knows,)*
            /// what each file asks of all cards of a kind
            asks: BTreeMap<PathBuf, Asked>,
            /// what came of each file when it was learned, as one number
            came: std::sync::Arc<BTreeMap<PathBuf, u64>>,
        }

        impl Knows for Front {
            fn told_by(&self, file: &Path) -> Vec<Said> {
                let mut all = Vec::new();
                $(all.extend(self.$name.told_by(file));)*
                all
            }
        }

        /// The steps, in the order they are gone.
        const STEPS: &[Step] = &[$(Step { learn: super::$name::learn, lay: super::$name::lay },)*];
    };
}

steps! {
    /// `override`, `remove` and their like are an `extend` with a word in it for the steps behind this one
    change: (),
    /// messages between players: the procedures that send them and take them in
    network: super::network::Network,
    /// what happens later is a procedure too, and a row remembers when it is due
    later: super::later::Later,
    /// an option of a menu and an answer of a talk for each of several things
    options: super::options::Options,
    /// a procedure inside another one stands alone
    inner: Inner,
    /// what the mod calls its things, and which of that the game has too; the steps behind it need not care
    names: Names,
    /// kinds of the mod's own: `type Sky = (Clear, Storm);`
    types: Types,
    /// its constants that are whole numbers
    counts: super::counts::Counts,
    /// what the things of the game get, and the mod's own variables, as each file tells them ([`Front::told`])
    fields: Vec<Told>,
    /// a model and a picture of the mod's own that a card wears; knows from `fields` which are the mod's own words
    brought: (),
    /// its own kinds of card, its lists, and the cards there are
    cards: Cards,
    /// answers what is asked of all cards of a kind; knows them from `cards`
    rows: (),
    /// says the kind before a thing of the mod's own when the game has another thing of that name; knows them from `names`
    kinds: (),
}

impl Front {
    /// Of a mod that has told nothing yet. `things`: everything the game itself has.
    pub fn of_game(things: &Things) -> Front {
        Front { cards: Cards::of_game(things), ..Front::default() }
    }

    /// Learns all files, each step with every file before the next step begins: it does not matter which file comes
    /// first. The files in the plain language, in their order.
    pub fn read_all(files: &[(&Path, &str)], things: &Things, game: &dyn Game) -> (Front, Vec<Result<Laid, Wrong>>) {
        let mut front = Front::of_game(things);
        let mut all: Vec<_> = files.iter().map(|(file, text)| (*file, Way::of(text))).collect();
        for step in STEPS {
            for (file, way) in &mut all {
                way.learn(step, &mut front, &Reading { file, things, game });
            }
            all = super::each(all, &|(file, mut way)| {
                way.lay(step, &front, file);
                (file, way)
            });
        }
        for (file, way) in &all {
            front.asks_now(file, &way.laid);
        }
        front.came = std::sync::Arc::new(super::each(all.iter().collect(), &|(file, way)| (file.to_path_buf(), way.came())).into_iter().collect());
        (front, all.into_iter().map(|(_, way)| way.end()).collect())
    }

    /// Learns what `file` tells, in place of what it told before, and gives it in the plain language as far as it can be
    /// read, with the first mistake. What the other files told stays as it was learned; [`Front::learn_again`] looks
    /// after those.
    pub fn read(&mut self, file: &Path, text: &str, things: &Things, game: &dyn Game) -> (Laid, Option<Wrong>) {
        let mut way = Way::of(text);
        for step in STEPS {
            way.learn(step, self, &Reading { file, things, game });
            way.lay(step, self, file);
        }
        self.asks_now(file, &way.laid);
        (way.laid, way.wrong)
    }

    /// [`Front::read`] for what it learns alone.
    pub fn learn(&mut self, file: &Path, text: &str, things: &Things, game: &dyn Game) -> Result<(), Error> {
        let (laid, wrong) = self.read(file, text, things, game);
        let way = Way { laid, wrong, stopped: false };
        std::sync::Arc::make_mut(&mut self.came).insert(file.to_path_buf(), way.came());
        way.wrong.map_or(Ok(()), |wrong| Err(wrong.error))
    }

    /// Does `file` tell the same in both, does the same come of it, and do the same files tell its variables and fields?
    pub fn same(&self, other: &Front, file: &Path) -> bool {
        let beside = |front: &Front| -> Vec<super::fields::Told> {
            let names: BTreeSet<&str> = front.fields.iter().filter(|one| one.file == file).map(|one| one.name.as_str()).collect();
            // where in its file one stands does not matter
            front.fields.iter().filter(|one| names.contains(one.name.as_str())).map(|one| super::fields::Told { line: 0, ..one.clone() }).collect()
        };
        self.came.get(file) == other.came.get(file) && self.told_by(file) == other.told_by(file) && beside(self) == beside(other)
    }

    /// Learns a file somebody is typing in, and those of the `others` that have to do with what it tells now and did not
    /// a moment ago, or the other way round: then all is known as [`Front::read_all`] would have it. Answers with those
    /// others that are something else now, or tell a variable or field this one told or tells; `None` when the file tells what it told. `others` may leave out what is the game's own.
    pub fn learn_again(&mut self, file: &Path, text: &str, others: &[(&Path, &str)], things: &Things, game: &dyn Game) -> Option<BTreeSet<PathBuf>> {
        let news = |front: &mut Front, file: &Path, text: &str| {
            let (before, came) = (front.told_by(file), front.came.get(file).copied());
            // what is wrong is told when the file is checked
            let _ = front.learn(file, text, things, game);
            let now = front.told_by(file);
            let gone = before.iter().filter(|one| !now.contains(one));
            let (names, plain): (Vec<&Said>, Vec<&Said>) = gone.chain(now.iter().filter(|one| !before.contains(one))).partition(|one| one.elsewhere);
            let names: BTreeSet<String> = names.into_iter().map(|one| one.name.clone()).collect();
            // a variable or a field changes nothing where it is used, but two files may tell it
            let beside: BTreeSet<PathBuf> = front.fields.iter().filter(|one| one.file != file && (names.contains(&one.name) || plain.iter().any(|told| told.name == one.name))).map(|one| one.file.clone()).collect();
            (before != now, came != front.came.get(file).copied(), names, beside)
        };
        let (told, _, mut names, mut beside) = news(self, file, text);
        if !told {
            return None;
        }
        let mut again = BTreeSet::new();
        // a type changes a kind of card, which changes the cards of it; no more than the steps stand behind each other,
        // but two files may do so by turns
        for _ in 0..2 * STEPS.len() {
            if names.is_empty() && beside.is_empty() {
                break;
            }
            let forms: BTreeSet<String> = names.iter().flat_map(|name| [as_said(name).into_owned(), camel(&as_said(name), true), camel(&as_said(name), false)]).collect();
            names.clear();
            let tells = std::mem::take(&mut beside);
            for (other, text) in others.iter().filter(|(other, text)| *other != file && (tells.contains(*other) || forms.iter().any(|name| says(text, name)))) {
                let (told, came, more, by) = news(self, other, text);
                names.extend(more);
                beside.extend(by);
                if told || came || tells.contains(*other) {
                    again.insert(other.to_path_buf());
                }
            }
            if names.is_empty() && beside.is_empty() {
                break;
            }
            names.extend(news(self, file, text).2);
        }
        Some(again)
    }

    /// The file in the plain language, when it and all others were learned; every line stays where it is.
    pub fn lay(&self, file: &Path, text: &str) -> Result<Laid, Wrong> {
        let (laid, wrong) = self.lay_far(file, text);
        wrong.map_or(Ok(laid), Err)
    }

    /// The same as far as it can be read, and the mistake that stopped it.
    pub fn lay_far(&self, file: &Path, text: &str) -> (Laid, Option<Wrong>) {
        let mut way = Way::of(text);
        STEPS.iter().for_each(|step| way.lay(step, self, file));
        (way.laid, way.wrong)
    }

    fn asks_now(&mut self, file: &Path, laid: &Laid) {
        self.asks.remove(file);
        if !laid.asked.is_empty() {
            self.asks.insert(file.to_path_buf(), laid.asked.clone());
        }
    }

    /// The fields and the mod's own variables, each once.
    pub fn told(&self) -> Vec<Told> {
        super::fields::once(&self.fields)
    }

    /// The records of the modder's own, with what each holds.
    pub fn records(&self) -> Vec<super::types::Record> {
        self.types.records()
    }

    /// The functions that answer what was asked, each with the file its kind stands in. `things`: the mod's as well.
    pub fn answers(&self, asked: &Asked, things: &Things) -> Vec<Answer> {
        self.cards.answers(asked, things)
    }

    /// What this file asks, and what any file asks of the lists, kinds and cards that stand in this one.
    pub fn asked_about(&self, file: &Path) -> Asked {
        let all = self.asks.iter().flat_map(|(from, asked)| asked.iter().map(move |one| (from, one)));
        all.filter(|(from, ((kind, _), _))| *from == file || self.cards.stands_in(kind, file)).map(|(_, (what, line))| (what.clone(), *line)).collect()
    }
}

/// A name with a letter the game's files cannot have, and what to write instead: `sans` for `şans`.
fn foreign(text: &str) -> Option<Error> {
    if text.is_ascii() {
        return None;
    }
    let pieces = super::cards::pieces(text, 0, 1);
    let (name, line) = pieces.iter().find_map(|piece| super::cards::word(piece).filter(|word| !word.is_ascii()).map(|word| (word.to_owned(), piece.line)))?;
    let plain: String = name
        .chars()
        .filter_map(|c| match c {
            'ş' => Some('s'),
            'Ş' => Some('S'),
            'ç' | 'ć' | 'č' => Some('c'),
            'Ç' | 'Ć' | 'Č' => Some('C'),
            'ğ' => Some('g'),
            'Ğ' => Some('G'),
            'ı' | 'î' | 'í' | 'ï' => Some('i'),
            'İ' | 'Î' | 'Í' => Some('I'),
            'ö' | 'ô' | 'ó' | 'õ' | 'ø' => Some('o'),
            'Ö' | 'Ô' | 'Ó' | 'Ø' => Some('O'),
            'ü' | 'û' | 'ú' | 'ù' => Some('u'),
            'Ü' | 'Û' | 'Ú' => Some('U'),
            'ä' | 'â' | 'á' | 'à' | 'ã' | 'å' | 'ą' => Some('a'),
            'Ä' | 'Â' | 'Á' | 'À' | 'Å' => Some('A'),
            'é' | 'è' | 'ê' | 'ë' | 'ę' => Some('e'),
            'É' | 'È' | 'Ê' => Some('E'),
            'ñ' | 'ń' => Some('n'),
            'ł' => Some('l'),
            c => c.is_ascii().then_some(c),
        })
        .collect();
    let instead = if plain.starts_with(|c: char| c.is_ascii_alphabetic()) { format!("write `{plain}`") } else { "write it with these".to_owned() };
    Some(Error { line, message: format!("the name `{name}` may only have the letters a to z, digits and `_`: {instead} (a text between `'` may have any letter)") })
}

/// A file on its way through the steps.
struct Way {
    laid: Laid,
    /// the first mistake
    wrong: Option<Wrong>,
    /// a step could not write the text, so those behind it cannot read it
    stopped: bool,
}

impl Way {
    fn of(text: &str) -> Way {
        let text = super::token::as_typed(text);
        let wrong = foreign(&text).map(Wrong::from);
        Way { laid: Laid { text, ..Laid::default() }, wrong, stopped: false }
    }

    fn learn(&mut self, step: &Step, front: &mut Front, reading: &Reading) {
        if !self.stopped
            && let Err(mut error) = (step.learn)(front, reading, &self.laid)
        {
            if let Some(line) = super::later::origin(&self.laid.text).and_then(|lines| lines.get(error.line.wrapping_sub(1)).copied()) {
                error.line = line;
            }
            self.wrong.get_or_insert(Error { message: as_said(&error.message).into(), ..error }.into());
        }
    }

    fn lay(&mut self, step: &Step, front: &Front, file: &Path) {
        if self.stopped {
            return;
        }
        let done = (step.lay)(front, file, &mut self.laid);
        self.laid.also.iter_mut().chain(&mut self.laid.notes).filter(|error| error.message.contains(super::names::OWN)).for_each(|error| error.message = as_said(&error.message).into());
        let mut done = done;
        // what stands behind the last line of the file comes from one of its lines
        if let Some(lines) = super::later::origin(&self.laid.text) {
            let there = done.as_mut().err().filter(|wrong| wrong.there.is_none()).map(|wrong| &mut wrong.error);
            for error in self.laid.also.iter_mut().chain(&mut self.laid.notes).chain(there) {
                error.line = lines.get(error.line.wrapping_sub(1)).copied().unwrap_or(error.line);
            }
        }
        if let Err(mut wrong) = done {
            wrong.error.message = as_said(&wrong.error.message).into();
            self.wrong.get_or_insert(wrong);
            self.stopped = true;
        }
    }

    /// What came of the file, as one number.
    fn came(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut out = std::hash::DefaultHasher::new();
        self.laid.text.hash(&mut out);
        self.laid.made.iter().for_each(|one| one.text.hash(&mut out));
        self.laid.also.iter().chain(self.wrong.as_ref().map(|wrong| &wrong.error)).for_each(|error| error.message.hash(&mut out));
        out.finish()
    }

    fn end(self) -> Result<Laid, Wrong> {
        self.wrong.map_or(Ok(self.laid), Err)
    }
}

/// Does the text have this word, whole?
fn says(text: &str, name: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !name.is_empty() && text.match_indices(name).any(|(at, _)| !text[..at].ends_with(part) && !text[at + name.len()..].starts_with(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Things {
        let mut things = Things::default();
        [("troop", "ymira"), ("troop", "rolf"), ("faction", "commoners")].iter().for_each(|(kind, name)| things.add(kind, name));
        things
    }

    fn taken(word: &str) -> bool {
        word == "troop"
    }

    fn learned(files: &[(&str, &str)]) -> Front {
        let things = game();
        let mut front = Front::of_game(&things);
        files.iter().for_each(|(file, text)| front.learn(Path::new(file), text, &things, &taken).unwrap());
        front
    }

    /// As the editor learns them: each when it is typed, with those that were typed before.
    fn typed(files: &[(&str, &str)]) -> Front {
        let things = game();
        let mut front = Front::of_game(&things);
        let files: Vec<_> = files.iter().map(|(file, text)| (Path::new(*file), *text)).collect();
        for (n, (file, text)) in files.iter().enumerate() {
            front.learn_again(file, text, &files[..n], &things, &taken);
        }
        front
    }

    fn all(files: &[(&str, &str)]) -> Vec<Result<Laid, String>> {
        let files: Vec<_> = files.iter().map(|(file, text)| (Path::new(*file), *text)).collect();
        let (_, read) = Front::read_all(&files, &game(), &taken);
        read.into_iter().zip(&files).map(|(read, (file, _))| read.map_err(|wrong| wrong.said(file))).collect()
    }

    const USES: &str = "card Post(sky);\nbegin\n  procedure SelfLook;\n  var s: Sky;\n  begin\n    s := Self.sky;\n    Pay(Random(helpers));\n  end;\nend;\n\nguard Jack;\nbegin\n  level := Sky.count;\nend;\nconst last = 1;\n";
    const TELLS: &str = "type Sky = (Clear, Storm);\nconst helpers = [Ymira, Rolf];\ncard Guard(level);\nbegin\n  troop Self;\n  begin\n    level := Self.level;\n  end;\nend;\n\npost Gate;\nbegin\n  sky := Storm;\nend;\n";

    #[test]
    fn a_file_may_use_what_a_later_file_tells() {
        let told = [("a.uw", USES), ("b.uw", TELLS)];
        let read = all(&told);
        let [Ok(a), Ok(b)] = read.as_slice() else { panic!("{read:?}") };
        // a line is where it was
        assert_eq!(a.text.lines().nth(14), Some("const last = 1;"));
        assert_eq!((a.made[0].card.as_str(), a.made[0].used), ("guard Jack", 11));
        assert!(a.made[0].text.contains("level := 2;"), "{}", a.made[0].text);
        // its own kind of card was told with a kind of the later file
        assert!(b.made[0].text.contains("var s: integer;") && b.made[0].text.contains("Pay(HelpersAt(Random(2)))"), "{}", b.made[0].text);
        assert!(b.asked.contains_key(&("helpers".to_owned(), None)));
        // typed one by one, as in the editor, in either order
        for order in [[0, 1], [1, 0]] {
            let front = typed(&order.map(|n| told[n]));
            assert_eq!(&front.lay(Path::new("a.uw"), USES).unwrap(), a, "{order:?}");
            assert_eq!(&front.lay(Path::new("b.uw"), TELLS).unwrap(), b, "{order:?}");
        }
    }

    #[test]
    fn learning_again_forgets_what_was_there() {
        let things = game();
        let mut front = learned(&[("a.uw", "var purse: integer;\n"), ("b.uw", TELLS), ("c.uw", "var talk, other: integer;\n")]);
        let read = |front: &mut Front, text: &str| front.learn(Path::new("b.uw"), text, &things, &taken);
        // the same once more is no second kind
        read(&mut front, TELLS).unwrap();
        read(&mut front, "type Wind = (Calm);\nvar bag: integer;\n").unwrap();
        assert_eq!(front.told().iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["purse", "bag", "talk", "other"]);
        let left = front.lay(Path::new("a.uw"), "var s: Sky;\nguard Jack;\nbegin\nend;\nPay(helpers[7]);\n").unwrap();
        assert!(left.made.is_empty() && left.asked.is_empty() && left.text.contains("guard Jack;") && left.text.contains("helpers[7]"), "{left:?}");
        assert_eq!(front.fields.iter().filter(|one| one.is == "sky").count(), 0);
        // what cannot be read keeps what it told
        assert!(read(&mut front, "var bag, sack: integer;\ntype Wind = ;\n").is_err());
        assert_eq!(front.lay(Path::new("a.uw"), "Pay(Wind.count);\n").unwrap().text, "Pay(1);\n");
        assert_eq!(front.told().len(), 5, "what stands beside the mistake is learned");
        // and a card without its end does not take the kind from the others
        read(&mut front, TELLS).unwrap();
        assert!(read(&mut front, "card Guard(level);\nbegin\n").is_err());
        assert_eq!(front.lay(Path::new("a.uw"), "guard Jack;\nbegin\n  level := 1;\nend;\n").unwrap().made.len(), 1);
    }

    #[test]
    fn two_files_with_one_kind_name_both() {
        let read = all(&[("mine/workshop.uw", "type Market = (Open, Shut);\n"), ("mine/stall.uw", "\ntype Market = (Big, Small);\n")]);
        // the first in the order of their names counts, and both are told
        assert_eq!(read[1].as_ref().unwrap().also, [Error { line: 2, message: "there is already a kind called `Market`, in workshop.uw".into() }]);
        assert_eq!(read[0].as_ref().unwrap().also, [Error { line: 1, message: "there is already a kind called `Market`, in stall.uw".into() }]);
        let read = all(&[("workshop.uw", "card Market(size);\n"), ("stall.uw", "card Market(size);\n")]);
        assert_eq!(read[1].as_ref().unwrap().also, [Error { line: 1, message: "there is already a kind of card called `market`, in workshop.uw".into() }]);
        assert_eq!(read[0].as_ref().unwrap().also, [Error { line: 1, message: "there is already a kind of card called `market`, in stall.uw".into() }]);
        // twice in one file, or a word of the language: there is no other file to name
        assert_eq!(all(&[("a.uw", "type Sky = (A);\ntype Sky = (B);\n")])[0].as_ref().unwrap_err(), "a.uw: line 2: there is already a kind called `Sky`");
        assert_eq!(all(&[("a.uw", "type Troop = (A);\n")])[0].as_ref().unwrap_err(), "a.uw: line 1: there is already a kind called `Troop`: it is a word of the language; call yours `MyTroop`");
    }

    #[test]
    fn a_mistake_in_a_kind_is_told_where_the_kind_stands() {
        let kind = "const helpers = [Ymira];\n\ncard Post(who);\nbegin\n  procedure SelfPay;\n  begin\n    Pay(helpers[Self.who]);\n  end;\nend;\n";
        let read = all(&[("kind.uw", kind), ("a.uw", "\npost Gate;\nbegin\n  who := 4;\nend;\n")]);
        assert_eq!(read[1].as_ref().unwrap_err(), "kind.uw: line 7: `helpers` goes from `helpers[0]` to `helpers[0]` (in `post Gate`, a.uw line 2)");
        let front = learned(&[("kind.uw", kind)]);
        // the editor marks the card
        assert_eq!(front.lay(Path::new("a.uw"), "\npost Gate;\nbegin\n  who := 4;\nend;\n").unwrap_err().error.line, 2);
    }

    #[test]
    fn a_change_goes_as_far_as_it_is_used() {
        let watch = "card Watch(wage);\nbegin\n  procedure SelfPay;\n  begin\n    Pay(Sky.count);\n  end;\nend;\n";
        let gate = "watch Gate;\nbegin\n  wage := 5;\nend;\n";
        let mut front = typed(&[("gate.uw", gate), ("watch.uw", watch), ("sky.uw", "type Sky = (Dawn, Dusk);\n")]);
        let paid = |front: &Front| front.lay(Path::new("gate.uw"), gate).unwrap().made[0].text.trim().to_owned();
        assert!(paid(&front).contains("Pay(2);"), "{}", paid(&front));
        assert_eq!(front.lay(Path::new("x.uw"), "a := Watch.count;\n").unwrap().text, "a := 1;\n");
        let others = [(Path::new("gate.uw"), gate), (Path::new("watch.uw"), watch), (Path::new("none.uw"), "Skyline;\n")];
        let mut type_in = |text: &str| front.learn_again(Path::new("sky.uw"), text, &others, &game(), &taken).map(|again| (again.len(), paid(&front).contains("Pay(3);")));
        // it tells the same: nobody is asked
        assert_eq!(type_in("type Sky = (Dawn, Dusk);\n\nprocedure P;\n"), None);
        assert_eq!(type_in("type Sky = (Dawn, Noon, Dusk);\n"), Some((2, true)));
    }

    #[test]
    fn only_what_has_to_do_with_a_change_is_learned_again() {
        // each file is asked for its own kind whenever it is learned
        let learned = std::cell::Cell::new(0);
        let count = |name: &str| {
            learned.set(learned.get() + usize::from(name.starts_with("wind")));
            taken(name)
        };
        let files: Vec<(PathBuf, String)> = (0..20).map(|n| (PathBuf::from(format!("own{n}.uw")), format!("type Wind{n} = (Calm{n});\nPay(Ymira.gold); // gold, Sky\n"))).collect();
        let others: Vec<(&Path, &str)> = files.iter().map(|(file, text)| (file.as_path(), text.as_str())).collect();
        let (things, mut front) = (game(), Front::of_game(&game()));
        others.iter().for_each(|(file, text)| front.learn(file, text, &things, &count).unwrap());
        let first = front.clone();
        let mut type_in = |text: &str| {
            learned.set(0);
            let again = front.learn_again(Path::new("mine.uw"), text, &others, &things, &count).map(|again| again.len());
            (again, learned.get(), front.clone())
        };
        // a variable or a field changes nothing in the text of another file
        assert_eq!(type_in("var gold: integer;\nrecord Troop;\n  sky: integer;\nend;\n").0, Some(0));
        let (again, learned_now, _) = type_in("var gold: boolean;\n");
        assert_eq!((again, learned_now), (Some(0), 0));
        // a kind may; these only have its name in a note, and nothing comes of it
        let (again, learned_now, now) = type_in("type Sky = (Dawn);\n");
        assert_eq!((again, learned_now), (Some(0), 20));
        assert!(others.iter().all(|(file, _)| now.same(&first, file)));
        // the text a mod keeps has a holder, in the first file that tells it
        let told = "var gold: text;\n";
        let mut front = typed(&[("b.uw", told)]);
        assert_eq!(front.learn_again(Path::new("a.uw"), told, &[(Path::new("b.uw"), told)], &things, &taken).map(|again| again.len()), Some(1));
    }

    #[test]
    fn a_second_mistake_does_not_hide_the_kinds_behind_it() {
        let front = typed(&[("a.uw", "type Sky = (Dawn);\n"), ("b.uw", "type Sky = (Dusk);\ntype Troop = (A);\ntype Wind = (Calm, Storm);\n")]);
        assert_eq!(front.lay(Path::new("c.uw"), "Pay(Wind.count, Sky.count);\n").unwrap().text, "Pay(2, 1);\n");
    }

    #[test]
    fn a_text_the_mod_keeps_gets_one_holder() {
        let told = [("a.uw", "var motto: text;\nconst x = 1;"), ("b.uw", "const y = 2;\nvar motto: text;\n")];
        let read = all(&told);
        let holders = |laid: &Result<Laid, String>| laid.as_ref().unwrap().text.matches("\ntroop ").count();
        assert_eq!((holders(&read[0]), holders(&read[1])), (1, 0));
        assert_eq!(read[0].as_ref().unwrap().text.lines().nth(1), Some("const x = 1;"));
        // typing in the first does not give the text to the second
        let mut front = learned(&told);
        front.learn(Path::new("a.uw"), told[0].1, &game(), &taken).unwrap();
        assert_eq!(front.lay(Path::new("b.uw"), told[1].1).unwrap().text.matches("\ntroop ").count(), 0);
    }

    #[test]
    fn talks_of_two_files_share_what_they_remember() {
        let talk = |name: &str| format!("talk {name};\nvar\n  n: integer;\nbegin\n  n := 1;\nend;\n");
        let mut front = learned(&[("a.uw", &talk("one")), ("b.uw", &talk("two"))]);
        assert_eq!(front.told().len(), 1);
        // the first says it no more, the second still does
        front.learn(Path::new("a.uw"), "", &game(), &taken).unwrap();
        assert_eq!(front.told().iter().map(|one| one.file.as_path()).collect::<Vec<_>>(), [Path::new("b.uw")]);
    }
}
