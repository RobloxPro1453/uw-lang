//! What a mod can say today, and what it cannot yet: `can_write/*.uw`, one file for each topic, each snippet as a
//! person would first write it.
//!
//! ```text
//! //# a hit may be changed                       the title; the snippet goes on to the next title
//! //# state: missing 5                           ok | missing <tasks of the plan that bring it>
//! //# built: mission_templates.txt has 2075      what one line of a built file has to hold, as often as needed
//! //# built: scripts.txt pay_all has 1528 2      the same, in the record of that name only
//! //# built: menus.txt lacks menu_camp_cheat     what no line of it may hold any more
//! //# played: run Try; expect $tries = 3         commands of `uw play`, as often as needed
//! //# told: my_horn                              a mistake: `uw check` has to name it with this word
//! //# mod: 2                                     it stands in a second mod: the first has one of its names already
//! ```
//!
//! The mod has a model `glass_blade.obj`, two pictures and two sounds in its `assets` ([`Lab::new`]).
//!
//! After `has` stand numbers and words as they are in the file, one behind the other: `*` is any one of them, `..` any
//! number of them. All the snippets that are `ok` are one mod, so their names must differ; `mod: 2` is one more. A
//! snippet that is `missing` has to fail today, or the test says that its state is out of date.
//!
//! Every `ok` needs a `built:`, a `played:` with an `expect` in it, or a `told:`, and a `built:` that is so in the game
//! nobody has touched proves nothing and is refused.
//!
//! `cargo test -p uw_cli --test can_write -- --nocapture` tells why each missing one is refused;
//! `CAN_WRITE=events,values` looks at those topics only; `CAN_WRITE_PROVE=1` also takes the code of each `ok` one out and
//! sees that what it promises is gone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

struct Snippet {
    topic: String,
    /// where its title stands in the topic's file
    line: usize,
    title: String,
    /// the tasks of the plan it waits for; none: it can be written
    missing: Vec<u32>,
    built: Vec<Built>,
    played: Vec<String>,
    /// the word a mistake has to be told with
    told: Option<String>,
    /// the mod it is a part of
    of: u32,
    /// the whole of it, its head too, so that a message names the line below the title
    text: String,
}

/// What one line of a built file has to hold, or no line of it.
struct Built {
    file: String,
    /// the first word of the record it is looked for in
    record: Option<String>,
    has: bool,
    words: Vec<String>,
}

impl Built {
    fn new(text: &str) -> Option<Built> {
        let (file, rest) = text.trim().split_once(' ')?;
        let words: Vec<&str> = rest.split_whitespace().collect();
        let (record, how, words) = match words[..] {
            [how @ ("has" | "lacks"), ref words @ ..] => (None, how, words),
            [record, how @ ("has" | "lacks"), ref words @ ..] => (Some(record.to_owned()), how, words),
            _ => return None,
        };
        (!words.is_empty()).then(|| Built { file: file.to_owned(), record, has: how == "has", words: words.iter().map(|word| (*word).to_owned()).collect() })
    }

    fn is_so(&self, files: &BTreeMap<String, String>) -> bool {
        let text = files.get(&self.file).unwrap_or_else(|| panic!("no file `{}` is built", self.file));
        let holds = |line: &str| holds(&line.split_whitespace().collect::<Vec<_>>(), &self.words);
        match &self.record {
            None => self.has == text.lines().any(holds),
            Some(name) => {
                let record = record(text, name);
                !record.is_empty() && self.has == record.into_iter().any(holds)
            }
        }
    }
}

impl std::fmt::Display for Built {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let record = self.record.as_ref().map(|name| format!("{name} ")).unwrap_or_default();
        write!(f, "{} {record}{} {}", self.file, if self.has { "has" } else { "lacks" }, self.words.join(" "))
    }
}

/// The lines of one record: from its name to the next name of its kind (`menu_`); a procedure's name has no such mark,
/// and there every line that is no name begins with a number.
fn record<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let mark = ["menu_", "prsnt_", "mst_", "trp_", "itm_", "spr_", "qst_", "tab_"].into_iter().find(|mark| name.starts_with(mark));
    fn first(line: &str) -> &str {
        line.split_whitespace().next().unwrap_or_default()
    }
    let is_next = |line: &&str| match mark {
        Some(mark) => first(line).starts_with(mark),
        None => first(line).starts_with(|c: char| c.is_ascii_alphabetic()),
    };
    let mut lines = text.lines().skip_while(|line| first(line) != name);
    lines.next().into_iter().chain(lines.take_while(|line| !is_next(line))).collect()
}

impl Snippet {
    /// Is there anything that tells whether it does what it says?
    fn is_pinned(&self) -> bool {
        self.told.is_some() || !self.built.is_empty() || self.played.iter().any(|line| line.starts_with("expect"))
    }

    fn is_missing(&self) -> Option<String> {
        (!self.missing.is_empty()).then(|| self.missing.iter().map(u32::to_string).collect::<Vec<_>>().join(" "))
    }

    fn file(&self) -> String {
        format!("{}_{}.uw", self.topic, self.line)
    }

    fn at(&self) -> String {
        format!("can_write/{}.uw line {}: {}", self.topic, self.line, self.title)
    }
}

/// The snippets of one topic.
fn snippets(topic: &str, text: &str) -> Vec<Snippet> {
    let mut all: Vec<Snippet> = Vec::new();
    let mut told = true;
    for (n, line) in text.lines().enumerate() {
        let here = || format!("can_write/{topic}.uw line {}", n + 1);
        if let Some(head) = line.strip_prefix("//# ") {
            let of = |word: &str| head.strip_prefix(word).map(str::trim);
            if let Some(state) = of("state:") {
                let one = all.last_mut().unwrap_or_else(|| panic!("{}: a title comes first", here()));
                one.missing = match state.split_once(' ') {
                    None if state == "ok" => Vec::new(),
                    Some(("missing", tasks)) => tasks.split(' ').map(|task| task.parse().unwrap_or_else(|_| panic!("{}: `missing` and the number of a task", here()))).collect(),
                    _ => panic!("{}: a state is `ok` or `missing 5`", here()),
                };
                told = true;
            } else if let Some(built) = of("built:") {
                let built = Built::new(built).unwrap_or_else(|| panic!("{}: `built: scripts.txt has 2133` or `lacks`", here()));
                all.last_mut().expect("a title").built.push(built);
            } else if let Some(played) = of("played:") {
                all.last_mut().expect("a title").played.extend(played.split(';').map(|one| one.trim().to_owned()));
            } else if let Some(number) = of("mod:") {
                all.last_mut().expect("a title").of = number.parse().unwrap_or_else(|_| panic!("{}: `mod: 2`", here()));
            } else if let Some(word) = of("told:") {
                all.last_mut().expect("a title").told = Some(word.to_owned());
            } else {
                assert!(told, "{}: the snippet before this one has no state", here());
                told = false;
                all.push(Snippet { topic: topic.to_owned(), line: n + 1, title: head.trim().to_owned(), missing: Vec::new(), built: Vec::new(), played: Vec::new(), told: None, of: 1, text: String::new() });
            }
        } else if all.is_empty() {
            assert!(line.trim().is_empty() || line.starts_with("//"), "{}: a title comes first", here());
            continue;
        }
        let one = all.last_mut().expect("a title");
        one.text.push_str(if line.starts_with("//# ") { "" } else { line });
        one.text.push('\n');
    }
    assert!(told, "can_write/{topic}.uw: the last snippet has no state");
    all
}

fn table() -> Vec<Snippet> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/can_write");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder).expect("can_write").map(|entry| entry.expect("entry").path()).filter(|path| path.extension().is_some_and(|ext| ext == "uw")).collect();
    files.sort();
    files.iter().flat_map(|file| snippets(&file.file_stem().expect("a name").to_string_lossy(), &std::fs::read_to_string(file).expect("read"))).collect()
}

/// Do these words stand in the line one behind the other?
fn holds(line: &[&str], has: &[String]) -> bool {
    fn from(line: &[&str], has: &[String]) -> bool {
        match has.split_first() {
            None => true,
            Some((word, rest)) if word == ".." => (0..=line.len()).any(|n| from(&line[n..], rest)),
            Some((word, rest)) => line.split_first().is_some_and(|(first, line)| (word == "*" || word == first) && from(line, rest)),
        }
    }
    (0..line.len()).any(|n| from(&line[n..], has))
}

/// Runs a job for each number below `of`, on several copies of the project side by side.
fn in_lanes<T: Send>(lab: &Lab, of: usize, job: impl Fn(&Lab, usize) -> T + Sync) -> Vec<T> {
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let job = &job;
        let lanes: Vec<_> = (0..LANES.min(of))
            .map(|lane| {
                scope.spawn(move || {
                    let lab = lab.copy(lane);
                    (lane..of).step_by(LANES).map(|n| (n, job(&lab, n))).collect::<Vec<_>>()
                })
            })
            .collect();
        lanes.into_iter().flat_map(|lane| lane.join().expect("a lane")).collect()
    });
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, one)| one).collect()
}

/// The snippets that promise what is there without them. Every two of them are apart in one of the halves tried here, so
/// a line another one brings is found too.
fn proves_nothing(lab: &Lab, ok: &[&Snippet]) -> BTreeMap<usize, String> {
    let bits = (usize::BITS - ok.len().leading_zeros()) as usize;
    let halves = in_lanes(lab, bits * 2, |lab, half| {
        let is_in = |n: usize| (n >> (half / 2)) & 1 == half % 2;
        let of = |inside: bool| ok.iter().enumerate().filter(|(n, _)| is_in(*n) == inside).map(|(n, one)| (n, *one)).unzip::<_, _, Vec<_>, Vec<_>>();
        let ((_, there), (at, gone)) = (of(true), of(false));
        lab.put(&there);
        let (ok, text) = lab.uw(&["check", "lab"]);
        assert!(ok, "a snippet leans on another one:\n{text}");
        let wrong = lab.wrong(&gone, &lab.build());
        let still: Vec<usize> = (0..gone.len()).filter(|n| !wrong.contains_key(n)).map(|n| at[n]).collect();
        still
    });
    halves.into_iter().flatten().map(|n| (n, "is so without its code too".to_owned())).collect()
}

/// How many copies of the project the missing ones are tried in side by side.
const LANES: usize = 4;

struct Lab {
    root: PathBuf,
    atlas: PathBuf,
    /// the locks a new project has
    locks: Vec<PathBuf>,
}

impl Lab {
    /// A new project in a folder of its own; `None` where neither the game nor the kit is.
    fn new() -> Option<Lab> {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json");
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|home| Path::new(&home).join(".uw/atlas.json"));
        let Some(atlas) = std::env::var_os("UW_ATLAS").map(PathBuf::from).into_iter().chain([here]).chain(home).find(|path| path.is_file()) else {
            eprintln!("skipped: no atlas of the game here, so nothing was tried");
            return None;
        };
        let atlas = std::fs::canonicalize(atlas).expect("atlas").display().to_string().trim_start_matches(r"\\?\").into();
        let root = std::env::temp_dir().join(format!("uw-can-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        let mut lab = Lab { root, atlas, locks: Vec::new() };
        let (ok, text) = lab.uw(&["new", "lab"]);
        assert!(ok, "{text}");
        let assets = lab.root.join("lab/assets");
        std::fs::create_dir_all(assets.join("art")).expect("folder");
        // one red point; whatever a picture is called, its first letters say what it is
        let mut picture = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\x01\0\x18\0".to_vec();
        picture.resize(54, 0);
        picture.extend([0, 0, 200, 0]);
        for file in ["my_painting.png", "art/red_cloak.png"] {
            std::fs::write(assets.join(file), &picture).expect("write");
        }
        for file in ["battle_horn.ogg", "art/my_wind.ogg"] {
            std::fs::write(assets.join(file), "OggS").expect("write");
        }
        std::fs::write(assets.join("glass_blade.obj"), "v 0 0 0\nv 0 1 0\nv 0.1 1 0\nf 1 2 3\n").expect("write");
        lab.locks = lab.locks();
        Some(lab)
    }

    fn locks(&self) -> Vec<PathBuf> {
        let files = std::fs::read_dir(self.root.join("lab")).expect("the project").map(|entry| entry.expect("entry").path());
        files.filter(|path| path.extension().is_some_and(|ext| ext == "lock")).collect()
    }

    fn uw(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).current_dir(&self.root).output().expect("uw runs");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    /// The same project once more, in a folder of its own.
    fn copy(&self, n: usize) -> Lab {
        fn all(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).expect("folder");
            for entry in std::fs::read_dir(from).expect("a folder") {
                let from = entry.expect("entry").path();
                let to = to.join(from.file_name().expect("a name"));
                if from.is_dir() { all(&from, &to) } else { std::fs::copy(&from, &to).map(|_| ()).expect("copy") }
            }
        }
        let root = self.root.join(format!("lane{n}"));
        all(&self.root.join("lab"), &root.join("lab"));
        Lab { root: root.clone(), atlas: self.atlas.clone(), locks: self.locks.iter().map(|lock| root.join("lab").join(lock.file_name().expect("a name"))).collect() }
    }

    /// These snippets in the mod, and no others.
    fn put(&self, snippets: &[&Snippet]) {
        // no save of the last mod has to be kept
        self.locks().iter().filter(|lock| !self.locks.contains(lock)).for_each(|lock| std::fs::remove_file(lock).expect("remove"));
        let mine = self.root.join("lab/mine");
        let _ = std::fs::remove_dir_all(&mine);
        std::fs::create_dir_all(&mine).expect("folder");
        for one in snippets {
            std::fs::write(mine.join(one.file()), &one.text).expect("write");
        }
    }

    /// What is wrong with these snippets, by their place in the list. A mistake may hide another file's, so those that
    /// have one are taken out until the rest has none.
    fn refused(&self, snippets: &[&Snippet]) -> BTreeMap<usize, String> {
        let mut refused: BTreeMap<usize, String> = BTreeMap::new();
        loop {
            let left: Vec<usize> = (0..snippets.len()).filter(|n| !refused.contains_key(n)).collect();
            if left.is_empty() {
                return refused;
            }
            self.put(&left.iter().map(|n| snippets[*n]).collect::<Vec<_>>());
            let (ok, text) = self.uw(&["check", "lab"]);
            if ok {
                return refused;
            }
            let before = refused.len();
            for n in left {
                let file = snippets[n].file();
                if let Some(line) = text.lines().find(|line| line.contains(&file)) {
                    refused.insert(n, line.trim().to_owned());
                }
            }
            assert!(refused.len() > before, "`uw check` fails and names none of the snippets:\n{text}");
        }
    }

    /// Builds the project; the text of every file the game gets.
    fn build(&self) -> BTreeMap<String, String> {
        let (built, text) = self.uw(&["build", "lab", "--no-install"]);
        assert!(built, "what `uw check` found no mistake in is not built:\n{text}");
        let out = std::fs::read_dir(self.root.join("target/uw-build/lab/staging/out")).expect("the built files");
        out.map(|entry| entry.expect("entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
            .map(|path| {
                let bytes = std::fs::read(&path).expect("read");
                (path.file_name().expect("a name").to_string_lossy().into_owned(), String::from_utf8_lossy(&bytes).into_owned())
            })
            .collect()
    }

    /// What was built or played otherwise than the snippets say.
    fn wrong(&self, snippets: &[&Snippet], files: &BTreeMap<String, String>) -> BTreeMap<usize, String> {
        let mut wrong = BTreeMap::new();
        for (n, one) in snippets.iter().enumerate() {
            if let Some(built) = one.built.iter().find(|built| !built.is_so(files)) {
                wrong.insert(n, format!("it is not so that {built}"));
            }
        }
        let commands: Vec<(usize, &String)> = snippets.iter().enumerate().flat_map(|(n, one)| one.played.iter().map(move |line| (n, line))).collect();
        if !commands.is_empty() {
            std::fs::write(self.root.join("all.play"), commands.iter().map(|(_, line)| format!("{line}\n")).collect::<String>()).expect("write");
            let (_, text) = self.uw(&["play", "lab", "--script", "all.play"]);
            assert!(text.contains("New game started"), "{text}");
            for line in text.lines() {
                let told = line.strip_prefix("line ").and_then(|rest| rest.split_once(": ")).and_then(|(at, told)| Some((at.parse::<usize>().ok()?, told)));
                if let Some((at, told)) = told {
                    let (n, command) = commands[at - 1];
                    wrong.entry(n).or_insert_with(|| format!("`{command}`: {told}"));
                }
            }
            let last = commands.last().map(|(_, line)| format!("> {line}")).unwrap_or_default();
            assert!(text.contains(&last), "the play stopped on its way:\n{}", text.lines().rev().take(20).collect::<Vec<_>>().join("\n"));
        }
        wrong
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn what_the_table_says_is_so() {
    let mut all = table();
    if let Ok(only) = std::env::var("CAN_WRITE") {
        let only: BTreeSet<&str> = only.split(',').collect();
        let topics: BTreeSet<&str> = all.iter().map(|one| one.topic.as_str()).collect();
        assert!(only.is_subset(&topics), "CAN_WRITE: the topics are {topics:?}");
        all.retain(|one| only.contains(one.topic.as_str()));
    }
    let Some(lab) = Lab::new() else { return };
    let begun = Instant::now();
    let (faults, rest): (Vec<&Snippet>, Vec<&Snippet>) = all.iter().partition(|one| one.told.is_some());
    let (ok, missing): (Vec<&Snippet>, Vec<&Snippet>) = rest.into_iter().partition(|one| one.missing.is_empty());
    let mut mistakes: Vec<String> = Vec::new();

    lab.put(&[]);
    let untouched = lab.build();
    for one in &all {
        for built in one.built.iter().filter(|built| built.is_so(&untouched)) {
            mistakes.push(format!("{}\n    proves nothing: in the untouched game too {built}", one.at()));
        }
        if one.missing.is_empty() && !one.is_pinned() {
            mistakes.push(format!("{}\n    is `ok`, but nothing proves its effect: add `built:` or `played:`", one.at()));
        }
    }

    // `uw check` tells a screenful at a time: those it has told of are taken out until it says nothing new
    let mut silent = faults.clone();
    let mut late = 0;
    loop {
        lab.put(&silent);
        let (_, text) = lab.uw(&["check", "lab"]);
        let is_told = |one: &&Snippet| text.lines().any(|line| line.contains(&one.file()) && line.contains(one.told.as_deref().unwrap_or_default()));
        let before = silent.len();
        silent.retain(|one| !is_told(one));
        // on a busy machine it may end before it has looked at everything
        late = if silent.len() == before && text.contains("there may be more") { late + 1 } else { 0 };
        if silent.is_empty() || silent.len() == before && !(1..5).contains(&late) {
            break;
        }
    }
    for one in faults {
        let word = one.told.as_deref().unwrap_or_default();
        let told = !silent.iter().any(|left| std::ptr::eq(*left, one));
        match one.is_missing() {
            None if !told => mistakes.push(format!("{}\n    is `ok`, but `uw check` says nothing of `{word}`", one.at())),
            Some(_) if told => mistakes.push(format!("{}\n    is `missing`, but it works now: write `//# state: ok`", one.at())),
            Some(tasks) => println!("missing {tasks:<3} {}\n    SILENT: `uw check` says nothing of `{word}`", one.at()),
            None => {}
        }
    }

    let mut files = Vec::new();
    let mut mods: BTreeMap<u32, Vec<&Snippet>> = BTreeMap::new();
    ok.into_iter().for_each(|one| mods.entry(one.of).or_default().push(one));
    for ok in mods.values_mut() {
        let refused = lab.refused(ok);
        mistakes.extend(refused.iter().map(|(n, told)| format!("{}\n    is `ok`, but: {told}", ok[*n].at())));
        *ok = ok.iter().enumerate().filter(|(n, _)| !refused.contains_key(n)).map(|(_, one)| *one).collect();
        let built = lab.build();
        mistakes.extend(lab.wrong(ok, &built).iter().map(|(n, told)| format!("{}\n    is `ok`, but {told}", ok[*n].at())));
        files.push(built);
    }
    for one in &missing {
        if !one.built.is_empty() && files.iter().any(|files| one.built.iter().all(|built| built.is_so(files))) {
            mistakes.push(format!("{}\n    is so by the code of another snippet: say more closely what is `built:`", one.at()));
        }
    }

    lab.put(&[]);
    let lanes = in_lanes(&lab, LANES, |lab, lane| {
        let mine: Vec<&Snippet> = missing.iter().skip(lane).step_by(LANES).copied().collect();
        let refused = lab.refused(&mine);
        refused.into_iter().map(|(n, told)| (lane + n * LANES, told)).collect::<Vec<_>>()
    });
    let mut why: BTreeMap<usize, String> = lanes.into_iter().flatten().collect();
    let left: Vec<usize> = (0..missing.len()).filter(|n| !why.contains_key(n)).collect();
    if !left.is_empty() {
        let silent: Vec<&Snippet> = left.iter().map(|n| missing[*n]).collect();
        lab.put(&silent);
        let wrong = lab.wrong(&silent, &lab.build());
        why.extend(wrong.into_iter().map(|(n, told)| (left[n], format!("SILENT: {told}"))));
    }
    if std::env::var_os("CAN_WRITE_PROVE").is_some() {
        lab.put(&[]);
        for ok in mods.values() {
            let proved = proves_nothing(&lab, ok);
            println!("proved: {} of {} are gone when their code is", ok.len() - proved.len(), ok.len());
            mistakes.extend(proved.iter().map(|(n, told)| format!("{}\n    {told}", ok[*n].at())));
        }
    }
    for (n, one) in missing.iter().enumerate() {
        match why.get(&n) {
            Some(told) => println!("missing {:<3} {}\n    {told}", one.is_missing().unwrap_or_default(), one.at()),
            None if one.is_pinned() => mistakes.push(format!("{}\n    is `missing`, but it works now: write `//# state: ok`", one.at())),
            None => mistakes.push(format!("{}\n    is accepted, but nothing proves its effect: add `built:` or `played:`", one.at())),
        }
    }

    let mut topics: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for one in &all {
        let (can, of) = topics.entry(&one.topic).or_default();
        *can += usize::from(one.missing.is_empty());
        *of += 1;
    }
    topics.iter().for_each(|(topic, (can, of))| println!("{topic:<14} {can} of {of}"));
    println!("can write: {} of {} ({:.0} s)", topics.values().map(|(can, _)| can).sum::<usize>(), all.len(), begun.elapsed().as_secs_f64());
    assert!(mistakes.is_empty(), "{} of the table's rows are not so:\n{}", mistakes.len(), mistakes.join("\n"));
}

#[test]
fn a_line_is_looked_at_word_by_word() {
    let has = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let line = ["-28.000000", "2107", "2", "17", "2075", "1", "17"];
    assert!(holds(&line, &has("-28.000000 .. 2075 1 *")));
    assert!(holds(&line, &has("2 17 2075")));
    assert!(!holds(&line, &has("2107 * 2075")));
    assert!(!holds(&line, &has("2075 .. 2107")));
    assert!(!holds(&line, &has("1 17 *")));
}

#[test]
fn a_record_ends_where_the_next_begins() {
    let scripts = "scriptsfile version 1\n2\nring -1\n 1 1106 2 5 0\npay -1\n 2 2105 2 7 1\n 2133\n";
    let so = |text: &str| Built::new(text).expect("a pin").is_so(&BTreeMap::from([("scripts.txt".to_owned(), scripts.to_owned())]));
    assert!(so("scripts.txt pay has 2105 2 * 1") && so("scripts.txt ring lacks 2105"));
    assert!(!so("scripts.txt ring has 2105") && !so("scripts.txt pay lacks 2133"));
    assert!(!so("scripts.txt nobody has 1") && !so("scripts.txt nobody lacks 1"));
}
