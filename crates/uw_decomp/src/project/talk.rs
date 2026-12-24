//! Conversations written as they are held: what is said, and under it what can be answered.
//!
//! The kit has a list of lines, each with the state it is said in and the state it leads to. Here a state only
//! one line leads to has no name and stands inside that line:
//!
//! ```text
//! talk bookseller_talk {
//!     say "Will you be looking at my books?"
//!
//!     reply "Yes. Show me." {
//!         say "Of course."
//!         screen.trade()
//!         close
//!     }
//!     reply "Nothing. Thanks." { close }
//! }
//! ```
//!
//! [`fold`] writes such a tree from the plain lines (`dialog a -> b { … }`, which a project may hold too), and
//! [`pieces`] takes it apart again into those very lines, so everything behind it knows only them. The names that
//! are not shown are kept in `.uw/native.talk`; a line without one there gets a name of its own.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use uw_atlas::Atlas;

/// Where the names of the states a tree does not show are kept.
const KEPT: &str = ".uw/native.talk";

/// States the game itself goes to or ends in (`process_dialogs.py`): they always show their name.
pub(super) const FIXED: [&str; 15] = [
    "start", "party_encounter", "prisoner_liberated", "enemy_defeated", "party_relieved", "event_triggered", "close_window", "trade",
    "exchange_members", "trade_prisoners", "buy_mercenaries", "view_char", "training", "member_chat", "prisoner_chat",
];
const CLOSE: &str = "close_window";

/// So many braces deep a talk goes before the rest gets a `talk` of its own.
const DEEP: usize = 4;
/// What is said and its condition stand on one line up to this width.
const WIDE: usize = 130;

// ---- which lines stand inside which ----------------------------------------------------------------------

/// The shape of a set of lines: the states that are not named.
pub struct Plan {
    hidden: HashSet<String>,
    /// line -> the line it stands in
    parent: HashMap<usize, usize>,
}

/// One line for the plan: its number, the states it goes between, whether the player says it, and what tells it
/// from another line of its state.
struct Ends {
    index: usize,
    from: String,
    to: String,
    player: bool,
    said: String,
}

impl Plan {
    pub fn new(atlas: &Atlas) -> Plan {
        let player = atlas.constant("plyr").and_then(|c| c.value.as_u64()).unwrap_or(0);
        let lines: Vec<Ends> = atlas
            .tables
            .get("dialogs")
            .into_iter()
            .flat_map(|table| &table.entries)
            .filter_map(|entry| {
                let list = entry.value.get("list")?;
                let word = |at: usize| list.get(at).and_then(|value| value.as_str()).map(str::to_owned);
                let who = list.get(0)?.as_u64().unwrap_or(0);
                Some(Ends { index: entry.index, from: word(1)?, to: word(4)?, player: who & player != 0, said: word(3)? })
            })
            .collect();
        Plan::of(&lines)
    }

    fn of(lines: &[Ends]) -> Plan {
        let mut inside: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut leads: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut twice: HashMap<(&str, &str), HashSet<&str>> = HashMap::new();
        for (n, line) in lines.iter().enumerate() {
            inside.entry(&line.from).or_default().push(n);
            leads.entry(&line.to).or_default().push(n);
            twice.entry((&line.from, &line.said)).or_default().insert(&line.to);
        }
        // two lines that say the same in one state could not be told apart without the names they lead to
        let may_hide = |state: &str| {
            !FIXED.contains(&state)
                && inside.contains_key(state)
                && leads.get(state).is_some_and(|from| from.len() == 1 && twice[&(lines[from[0]].from.as_str(), lines[from[0]].said.as_str())].len() == 1)
        };
        let mut hidden: HashSet<String> = HashSet::new();
        let mut parent = HashMap::new();
        let mut seen: HashSet<&str> = HashSet::new();
        // states that show their name come first; what is left then only leads to itself
        let mut waiting: Vec<&str> = Vec::new();
        for line in lines.iter().rev() {
            waiting.push(&line.from);
        }
        let mut roots: Vec<&str> = waiting.iter().copied().filter(|state| !may_hide(state)).collect();
        loop {
            let Some(root) = roots.pop().or_else(|| std::iter::from_fn(|| waiting.pop()).find(|state| !seen.contains(state))) else { break };
            if !seen.insert(root) {
                continue;
            }
            let mut open = vec![(root, 1)];
            while let Some((state, depth)) = open.pop() {
                let group = &inside[state];
                for n in group {
                    let line = &lines[*n];
                    if !may_hide(&line.to) || seen.contains(line.to.as_str()) {
                        continue;
                    }
                    let depth = if group.len() == 1 && !line.player { depth } else { depth + 1 };
                    if depth > DEEP {
                        roots.push(&line.to);
                        continue;
                    }
                    seen.insert(&line.to);
                    hidden.insert(line.to.clone());
                    parent.extend(inside[line.to.as_str()].iter().map(|child| (lines[*child].index, line.index)));
                    open.push((&line.to, depth));
                }
            }
        }
        Plan { hidden, parent }
    }

    /// The line at the root of the tree `index` stands in.
    pub fn root(&self, mut index: usize) -> usize {
        while let Some(parent) = self.parent.get(&index) {
            index = *parent;
        }
        index
    }
}

// ---- writing ---------------------------------------------------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
enum When {
    Line(usize, String),
    Block(Vec<(usize, String)>),
}

/// A plain line of talk, as `records::form` writes it.
struct Flat<'t> {
    from: &'t str,
    to: &'t str,
    who: &'t str,
    flags: &'t str,
    when: Option<When>,
    player: bool,
    said: &'t str,
    voice: Option<&'t str>,
    body: Vec<&'t str>,
}

fn flat(text: &str) -> Option<Flat<'_>> {
    let mut lines = text.trim_end().lines();
    let (from, to) = lines.next()?.strip_prefix("dialog ")?.strip_suffix(" {")?.split_once(" -> ")?;
    let mut out = Flat { from, to, who: "anyone", flags: "", when: None, player: false, said: "", voice: None, body: Vec::new() };
    let block = |lines: &mut std::str::Lines<'_>| -> Option<Vec<String>> {
        let mut inner = Vec::new();
        loop {
            let line = lines.next()?;
            if line == "    }" {
                return Some(inner);
            }
            inner.push(line.strip_prefix("        ").unwrap_or(line.trim_start()).to_owned());
        }
    };
    while let Some(line) = lines.next() {
        if line == "}" {
            return (lines.next().is_none() && !out.said.is_empty()).then_some(out);
        }
        let line = line.strip_prefix("    ")?;
        if line == "when {" {
            out.when = Some(When::Block(block(&mut lines)?.into_iter().map(|line| (0, line)).collect()));
        } else if line == "do {" {
            loop {
                let line = lines.next()?;
                if line == "    }" {
                    break;
                }
                out.body.push(line.strip_prefix("        ").unwrap_or(line.trim_start()));
            }
        } else {
            let (word, rest) = line.split_once(' ')?;
            match word {
                "with" => (out.who, out.flags) = rest.split_once(' ').unwrap_or((rest, "")),
                "when" => out.when = Some(When::Line(0, rest.to_owned())),
                "say" | "reply" => (out.player, out.said) = (word == "reply", rest),
                "voice" => out.voice = Some(rest),
                _ => return None,
            }
        }
    }
    None
}

struct Writer<'t> {
    lines: Vec<Flat<'t>>,
    states: HashMap<&'t str, Vec<usize>>,
    hidden: &'t HashSet<String>,
    out: String,
    /// `from to sum` of the lines that lead to a state without a name
    kept: String,
}

impl Writer<'_> {
    fn put(&mut self, level: usize, text: &str) {
        if !text.is_empty() {
            self.out.push_str(&"    ".repeat(level));
            self.out.push_str(text);
        }
        self.out.push('\n');
    }

    fn when_block(&mut self, level: usize, lines: &[(usize, String)]) {
        self.put(level, "when {");
        lines.iter().for_each(|(_, line)| self.put(level + 1, line));
        self.put(level, "}");
    }

    /// The lines of one state. `who` is whoever the talk is with so far.
    fn group(&mut self, group: &[usize], level: usize, who: &str) {
        if let [n] = group
            && !self.lines[*n].player
            && !matches!(self.lines[*n].when, Some(When::Block(_)))
        {
            let (head, rest) = self.head(*n, level, who);
            if rest.is_none() {
                self.put(level, &head);
                return self.body(*n, level);
            }
        }
        for (at, n) in group.iter().enumerate() {
            let (head, when) = self.head(*n, level, who);
            let start = self.out.len();
            self.put(level, &format!("{head} {{"));
            match when {
                Some(When::Line(_, text)) => self.put(level + 1, &format!("when {text}")),
                Some(When::Block(lines)) => self.when_block(level + 1, &lines),
                None => {}
            }
            self.body(*n, level + 1);
            self.put(level, "}");
            // `reply "Nothing. Thanks." { close }`
            let written: Vec<&str> = self.out[start..].lines().collect();
            if let [first, inner, _] = written.as_slice()
                && first.len() + inner.trim().len() <= WIDE
                && !inner.contains(['{', '}', '"'])
            {
                let line = format!("{first} {} }}\n", inner.trim());
                self.out.truncate(start);
                self.out.push_str(&line);
            } else if at + 1 < group.len() && written.len() > 12 {
                self.out.push('\n');
            }
        }
    }

    /// `say "…" [marks] with … when …`, and the condition when it does not fit there.
    fn head(&self, n: usize, level: usize, who: &str) -> (String, Option<When>) {
        let line = &self.lines[n];
        let mut head = format!("{} {}", if line.player { "reply" } else { "say" }, line.said);
        if !line.flags.is_empty() {
            head.push_str(&format!(" {}", line.flags));
        }
        if line.who != who {
            head.push_str(&format!(" with {}", line.who));
        }
        if let Some(voice) = line.voice {
            head.push_str(&format!(" voice {voice}"));
        }
        match &line.when {
            Some(When::Line(_, text)) if 4 * level + head.len() + text.len() + 8 <= WIDE => (format!("{head} when {text}"), None),
            when => (head, when.clone()),
        }
    }

    fn body(&mut self, n: usize, level: usize) {
        for line in self.lines[n].body.clone() {
            self.put(level, line);
        }
        let (to, who) = (self.lines[n].to, self.lines[n].who);
        if to == CLOSE {
            return self.put(level, "close");
        }
        match self.states.get(to).filter(|_| self.hidden.contains(to)).cloned() {
            Some(group) => {
                if self.lines[group[0]].player && !self.out.ends_with("{\n") {
                    self.out.push('\n');
                }
                self.kept.push_str(&format!("{} {to} {}\n", self.lines[n].from, sum(self.lines[n].said)));
                self.group(&group, level, who);
            }
            None => self.put(level, &format!("goto {to}")),
        }
    }

    fn talk(&mut self, state: &str, group: &[usize]) {
        let first = &self.lines[group[0]];
        let who = if group.iter().all(|n| self.lines[*n].who == first.who) { first.who } else { "anyone" };
        let mut head = format!("talk {state}");
        if who != "anyone" {
            head.push_str(&format!(" with {who}"));
        }
        // one line opens this talk: its condition is the talk's
        let when = if group.len() == 1 { self.lines[group[0]].when.take() } else { None };
        let when = match when {
            Some(When::Line(_, text)) if head.len() + text.len() + 8 <= WIDE => {
                head.push_str(&format!(" when {text}"));
                None
            }
            when => when,
        };
        self.put(0, &format!("{head} {{"));
        match when {
            Some(When::Line(_, text)) => self.put(1, &format!("when {text}")),
            Some(When::Block(lines)) => self.when_block(1, &lines),
            None => {}
        }
        self.group(group, 1, who);
        self.put(0, "}");
    }
}

/// The plain lines of one file as talks, with what [`Talks`] has to keep of them. `None` when a line is not
/// written the usual way: then they stay as they are.
pub fn fold(texts: &[String], plan: &Plan) -> Option<(String, String)> {
    let lines: Vec<Flat> = texts.iter().map(|text| flat(text)).collect::<Option<_>>()?;
    let mut states: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let group = states.entry(line.from).or_default();
        if group.is_empty() {
            order.push(line.from);
        }
        group.push(n);
    }
    let mut writer = Writer { lines, states, hidden: &plan.hidden, out: String::new(), kept: String::new() };
    for state in order.into_iter().filter(|state| !plan.hidden.contains(*state)) {
        let group = writer.states[state].clone();
        // every way into a conversation is a talk of its own
        let parts: Vec<&[usize]> = if FIXED.contains(&state) { group.chunks(1).collect() } else { vec![&group] };
        for part in parts {
            if !writer.out.is_empty() {
                writer.out.push('\n');
            }
            writer.talk(state, part);
            writer.kept.push_str("-\n");
        }
    }
    let Writer { out, kept, .. } = writer;
    // and back: the very same lines, or they stay as they were
    let talks = Talks::of(&kept);
    let mut left: HashMap<String, usize> = HashMap::new();
    for text in texts {
        *left.entry(squeezed(text)).or_default() += 1;
    }
    let back = pieces(&out, &talks);
    let same = back.len() == texts.len()
        && back.iter().all(|piece| match piece {
            Ok(piece) => left.get_mut(&squeezed(&piece.text)).is_some_and(|count| std::mem::replace(count, count.saturating_sub(1)) > 0),
            Err(_) => false,
        });
    same.then_some((out, kept))
}

fn squeezed(text: &str) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// A short sum of what is said (FNV-1a): enough to find a line of one state again.
pub(super) fn sum(said: &str) -> String {
    let hash = said.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

// ---- the names that are not shown ------------------------------------------------------------------------

struct Kept {
    to: String,
    said: String,
    /// the `talk` it was written in
    talk: usize,
}

/// What the states without a name are called.
#[derive(Default)]
pub struct Talks {
    kept: Vec<Kept>,
    by_state: HashMap<String, Vec<usize>>,
    /// names given so far
    used: RefCell<HashSet<String>>,
    /// how many lines were found as they were
    found: std::cell::Cell<usize>,
}

impl Talks {
    pub fn open(dir: &Path) -> Talks {
        Talks::of(&std::fs::read_to_string(dir.join(KEPT)).unwrap_or_default())
    }

    fn of(text: &str) -> Talks {
        let mut out = Talks::default();
        let mut talk = 0;
        for line in text.lines() {
            let mut words = line.split(' ');
            match (words.next(), words.next(), words.next()) {
                (Some("-"), ..) => talk += 1,
                (Some(from), Some(to), Some(said)) if !from.starts_with('#') => {
                    out.by_state.entry(from.to_owned()).or_default().push(out.kept.len());
                    out.kept.push(Kept { to: to.to_owned(), said: said.to_owned(), talk });
                }
                _ => {}
            }
        }
        out
    }

    /// The texts in the order their talks are named: first those that still say something of the game's as it was, so
    /// that what a modder says in a file of their own does not take the place of a line of the game.
    /// `probe` is another one of these, used up by this.
    pub fn order(probe: Talks, texts: &[&str]) -> Vec<usize> {
        let own: Vec<bool> = texts
            .iter()
            .map(|text| {
                let before = probe.found.get();
                (text.starts_with("talk ") || text.contains("\ntalk ")) && !probe.kept.is_empty() && {
                    // each text by itself: one of the modder's must not use up a name first
                    probe.used.borrow_mut().clear();
                    pieces(text, &probe);
                    probe.found.get() == before
                }
            })
            .collect();
        let mut order: Vec<usize> = (0..texts.len()).collect();
        order.sort_by_key(|at| own[*at]);
        order
    }

    /// The names for the lines of `from` that lead on without one, by what they say.
    fn names(&self, from: &str, said: &[&str]) -> Vec<String> {
        let known: &[usize] = self.by_state.get(from).map(Vec::as_slice).unwrap_or(&[]);
        let mut used = self.used.borrow_mut();
        let mut out: Vec<Option<usize>> = Vec::new();
        for said in said {
            let sum = sum(said);
            let found = known.iter().copied().find(|n| self.kept[*n].said == sum && !used.contains(&self.kept[*n].to));
            used.extend(found.map(|n| self.kept[n].to.clone()));
            self.found.set(self.found.get() + usize::from(found.is_some()));
            out.push(found);
        }
        // what a changed line said before: the ones left over in the same talk, in their order
        let talks: HashSet<usize> = out.iter().flatten().map(|n| self.kept[*n].talk).collect();
        let one = known.iter().all(|n| self.kept[*n].talk == self.kept[known[0]].talk);
        let mut left = known.iter().copied().filter(|n| one || talks.contains(&self.kept[*n].talk));
        for found in out.iter_mut().filter(|found| found.is_none()) {
            *found = left.find(|n| !used.contains(&self.kept[*n].to));
            used.extend(found.map(|n| self.kept[n].to.clone()));
        }
        let mut names: Vec<String> = Vec::new();
        for found in out {
            names.push(match found {
                Some(n) => self.kept[n].to.clone(),
                None => {
                    let stem = from.strip_prefix("uw_").unwrap_or(from);
                    let name = (1..).map(|n| format!("uw_{stem}_{n}")).find(|name| !used.contains(name)).expect("there is always another number");
                    used.insert(name.clone());
                    name
                }
            });
        }
        names
    }
}

/// Keeps what [`fold`] left out, for every file of the project.
pub fn write_kept(dir: &Path, kept: &str) -> Result<(), String> {
    let head = "# Written by `uw new`: what Native calls the places in its talks that need no name here.\n";
    super::write_file(&dir.join(KEPT), &format!("{head}{kept}"))
}

// ---- reading ---------------------------------------------------------------------------------------------

/// A record's text and the lines of the file it comes from.
pub struct Piece {
    /// the first line of the file it stands on
    pub start: usize,
    pub text: String,
    /// the file's line of every line of `text`; empty when they follow each other
    pub(super) map: Vec<usize>,
    /// the card it was written as (`kingdom`), when the game has no such kind of record
    pub(super) card: Option<&'static super::cards::Kind>,
}

impl Piece {
    pub fn new(start: usize, text: String) -> Piece {
        Piece { start, text, map: Vec::new(), card: None }
    }

    /// The file's line of line `n` (from 1) of the text.
    pub fn line(&self, n: usize) -> usize {
        match self.map.as_slice() {
            [] => self.start + n.max(1) - 1,
            map => map[n.clamp(1, map.len()) - 1],
        }
    }

    /// `line 3: …` of the text as the same on the file's own line.
    pub fn at_line(&self, message: &str) -> String {
        let parts = message.strip_prefix("line ").and_then(|rest| rest.split_once(':')).and_then(|(n, tail)| Some((n.parse::<usize>().ok()?, tail)));
        match parts {
            Some((n, tail)) => format!("line {}:{tail}", self.line(n)),
            None => message.to_owned(),
        }
    }
}

/// The records of a file, its talks taken apart into their lines. An error is `(line of the file, what is wrong)`.
pub fn pieces(text: &str, talks: &Talks) -> Vec<Result<Piece, (usize, String)>> {
    let mut out = Vec::new();
    for (start, text) in super::split_records(text) {
        if text.split_whitespace().next() != Some("talk") {
            let word = text.split_whitespace().next().unwrap_or("");
            let kind = super::kind_meant(word);
            let card = super::cards::kind(word);
            let text = if kind == word { text } else { text.replacen(word, kind, 1) };
            out.push(Ok(Piece { card, ..Piece::new(start, text) }));
            continue;
        }
        match unfold(&text, start, talks) {
            Ok(lines) => out.extend(lines.into_iter().map(Ok)),
            Err(error) => out.push(Err(error)),
        }
    }
    out
}

/// One line of talk, as far as the way through it goes.
pub struct Step {
    pub from: String,
    pub to: String,
    /// where it begins, and where it says what comes after it
    first: usize,
    last: usize,
}

impl Step {
    /// `dialog start -> ask {`
    pub fn of(piece: &Piece) -> Option<Step> {
        let head = piece.text.lines().next()?.strip_prefix("dialog ")?;
        let (from, to) = head.trim_end_matches('{').split_once("->")?;
        let last = piece.map.last().copied().unwrap_or(piece.start);
        Some(Step { from: from.trim().to_owned(), to: to.trim().to_owned(), first: piece.line(1), last })
    }
}

/// The states of the game's own talks that somebody answers in.
pub fn answered(atlas: &Atlas) -> BTreeSet<String> {
    let entries = atlas.tables.get("dialogs").into_iter().flat_map(|table| &table.entries);
    entries.filter_map(|entry| Some(entry.value.get("list")?.get(1)?.as_str()?.to_owned())).collect()
}

/// The steps that go on where nobody answers, and the first of each talk that nothing leads to: the line and what is
/// wrong, in the words of a build (`removed.rs`). `native`: where somebody of the game's own answers.
pub fn lost(steps: &[Step], answered: &BTreeSet<String>, led_to: &BTreeSet<String>, native: &BTreeSet<String>) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut told = HashSet::new();
    for step in steps {
        let (from, to) = (step.from.as_str(), step.to.as_str());
        if !FIXED.contains(&to) && !answered.contains(to) && !native.contains(to) {
            out.push((step.last, format!("the talk goes on in `{to}`, but there is no such talk")));
        }
        if native.contains(from) || led_to.contains(from) || FIXED.contains(&from) || !told.insert(from) {
            continue;
        }
        let bare = |name: &str| name.replace('_', "").to_ascii_lowercase();
        let mut near: Vec<&str> = native.iter().map(String::as_str).filter(|name| bare(name).starts_with(&bare(from))).collect();
        near.sort_by_key(|name| (!name.ends_with("_talk"), name.len(), *name));
        let near: Vec<String> = near.iter().take(3).map(|name| format!("`talk {};`", uw_core::pascal::camel(name, false))).collect();
        let said = uw_core::pascal::camel(from, false);
        let so = match near.is_empty() {
            true => format!("a talk begins with `talk start with Ymira;`, or another line goes on here with `goto {said};`"),
            false => format!("to add to one of the game's: {}", near.join(", ")),
        };
        out.push((step.first, format!("nothing leads to the talk `{said}`, so nobody ever holds it; {so}")));
    }
    out
}

type Res<T> = Result<T, (usize, String)>;
type Lines<'t> = &'t [(usize, &'t str)];

struct Node {
    line: usize,
    player: bool,
    said: String,
    flags: String,
    who: Option<String>,
    voice: Option<String>,
    when: Option<When>,
    body: Body,
}

enum End {
    /// `close`, or nothing more to say; `said` when the modder wrote it
    Close { at: usize, said: bool },
    Goto(usize, String),
    Lines(Group),
}

/// The lines of one state, with the name `goto` finds it by in this talk and the one the game knows it by.
#[derive(Default)]
struct Group {
    nodes: Vec<Node>,
    point: Option<(usize, String)>,
    state: String,
}

struct Body {
    when: Option<When>,
    code: Vec<(usize, String)>,
    end: End,
}

/// A line without the comment at its end.
fn uncommented(line: &str) -> &str {
    let (mut quoted, mut chars) = (false, line.char_indices().peekable());
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' if quoted => drop(chars.next()),
            '"' => quoted = !quoted,
            '/' if !quoted && chars.peek().is_some_and(|(_, c)| *c == '/') => return line[..at].trim_end(),
            _ => {}
        }
    }
    line.trim_end()
}

/// What a line adds to the braces that are open.
fn braces(line: &str) -> i32 {
    let (mut depth, mut quoted, mut chars) = (0, false, uncommented(line).chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => drop(chars.next()),
            '"' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// Where the first `{` outside quotes is.
fn opening(line: &str) -> Option<usize> {
    let (mut quoted, mut chars) = (false, line.char_indices());
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' if quoted => drop(chars.next()),
            '"' => quoted = !quoted,
            '{' if !quoted => return Some(at),
            _ => {}
        }
    }
    None
}

/// The quoted text `rest` begins with, quotes and all, and what follows it.
fn quoted(rest: &str) -> Option<(&str, &str)> {
    let mut chars = rest.char_indices().skip(1);
    if !rest.starts_with('"') {
        return None;
    }
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => drop(chars.next()),
            '"' => return Some(rest.split_at(at + 1)),
            _ => {}
        }
    }
    None
}

fn speaks(line: &str) -> bool {
    ["say", "reply"].iter().any(|word| line.strip_prefix(word).is_some_and(|rest| rest.trim_start().starts_with('"')))
}

/// The first line that holds something; the empty ones before it are gone then.
fn next<'t>(lines: &mut Lines<'t>) -> Option<(usize, &'t str)> {
    while lines.first().is_some_and(|(_, line)| blank(line)) {
        *lines = &lines[1..];
    }
    lines.first().copied()
}

fn blank(line: &str) -> bool {
    uncommented(line).trim().is_empty()
}

/// What stands between the `{` of `lines[0]`, at `open`, and its `}`; and the lines after that.
fn inside<'t>(lines: Lines<'t>, open: usize) -> Res<(Vec<(usize, &'t str)>, Lines<'t>)> {
    let (line, first) = lines[0];
    let rest = &first[open + 1..];
    let mut depth = 1 + braces(rest);
    if depth <= 0 {
        // all on one line
        let rest = uncommented(rest);
        let end = rest.rfind('}').ok_or((line, "`}` is missing here".to_owned()))?;
        if !rest[end + 1..].trim().is_empty() {
            return Err((line, "after the `}` a new line begins".to_owned()));
        }
        return Ok((vec![(line, rest[..end].trim())], &lines[1..]));
    }
    let mut inner = vec![(line, rest)];
    for (n, (at, text)) in lines.iter().enumerate().skip(1) {
        depth += braces(text);
        if depth <= 0 {
            if uncommented(text).trim() != "}" {
                return Err((*at, "the `}` that ends this stands on a line of its own".to_owned()));
            }
            return Ok((inner, &lines[n + 1..]));
        }
        inner.push((*at, text));
    }
    Err((line, "the `{` here is never closed".to_owned()))
}

/// What can follow a `say "…"`, a `reply "…"` or `talk name`: `[marks] with … voice "…" when …`. Answers the rest
/// of a condition's line as well.
#[derive(Default)]
struct Head {
    flags: String,
    who: Option<String>,
    voice: Option<String>,
    when: Option<When>,
}

fn head(line: usize, mut rest: &str) -> Res<Head> {
    let mut out = Head::default();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Ok(out);
        }
        if rest.starts_with('[') {
            let end = rest.find(']').ok_or((line, "`]` is missing here".to_owned()))?;
            out.flags = rest[..=end].to_owned();
            rest = &rest[end + 1..];
            continue;
        }
        let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        match word {
            "with" => {
                let after = after.trim_start();
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                if end == 0 {
                    return Err((line, "say who the talk is with: `with troop.<name>`".to_owned()));
                }
                out.who = Some(after[..end].to_owned());
                rest = &after[end..];
            }
            "voice" => {
                let (file, after) = quoted(after.trim_start()).ok_or((line, "expected the sound file in quotes after `voice`".to_owned()))?;
                out.voice = Some(file.to_owned());
                rest = after;
            }
            "when" if !after.trim().is_empty() => {
                out.when = Some(When::Line(line, after.trim().to_owned()));
                return Ok(out);
            }
            "when" => return Err((line, "expected a condition after `when`".to_owned())),
            "say" | "reply" | "goto" | "close" => return Err((line, format!("write `{word}` on a line of its own"))),
            other => return Err((line, format!("expected `with …`, `when …` or `{{` here, not `{other}`"))),
        }
    }
}

/// The body of a talk or of one of its lines. `first`: it begins in braces of its own, so a `when` may come first.
fn body(mut lines: Lines<'_>, first: bool) -> Res<Body> {
    let mut out = Body { when: None, code: Vec::new(), end: End::Close { at: lines.first().map_or(0, |line| line.0), said: false } };
    let mut point: Option<(usize, String)> = None;
    if first
        && let Some((at, line)) = next(&mut lines)
        && let Some(rest) = line.trim_start().strip_prefix("when").filter(|rest| rest.starts_with([' ', '{']))
    {
        if rest.trim_start().starts_with('{') {
            let (inner, after) = inside(lines, opening(line).expect("just seen"))?;
            out.when = Some(When::Block(inner.into_iter().filter(|(_, line)| !line.trim().is_empty()).map(|(at, line)| (at, line.to_owned())).collect()));
            lines = after;
        } else {
            out.when = Some(When::Line(at, uncommented(rest).trim().to_owned()));
            lines = &lines[1..];
        }
    }
    while let Some((at, line)) = next(&mut lines) {
        let text = uncommented(line).trim();
        if let Some(name) = text.strip_prefix("point ") {
            if let Some((_, before)) = &point {
                return Err((at, format!("one name is enough here: `{before}:` stands in front of the same line")));
            }
            point = Some((at, name.trim().to_owned()));
            lines = &lines[1..];
            continue;
        }
        if speaks(text) || asks_answer(lines) {
            out.end = End::Lines(Group { nodes: said(lines)?, point, ..Group::default() });
            return Ok(out);
        }
        if let Some((nodes, rest)) = choice(lines)? {
            out.end = End::Lines(Group { nodes: goes_on(nodes, rest)?, point, ..Group::default() });
            return Ok(out);
        }
        if let Some((at, name)) = &point {
            return Err((*at, format!("behind `{name}:` stands what is said there: `say …` or `reply …`")));
        }
        let to = text.strip_prefix("goto ").map(str::trim);
        if text == "close" || to.is_some() {
            if let Some(to) = to.filter(|to| to.is_empty() || !to.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
                return Err((at, format!("`goto` takes the name of a talk, not `{to}`")));
            }
            out.end = to.map_or(End::Close { at, said: true }, |to| End::Goto(at, to.to_owned()));
            lines = &lines[1..];
            return match next(&mut lines) {
                Some((at, _)) => Err((at, "the talk went on elsewhere or ended before this line; nothing can follow `goto` and `close`".to_owned())),
                None => Ok(out),
            };
        }
        // a statement, to the end of the block it opens
        let mut depth = 0;
        loop {
            let Some((at, line)) = lines.first().copied() else { break };
            if depth > 0 && speaks(line.trim_start()) {
                return Err((at, "what is said cannot stand inside a `for` or behind something else in an `if`; give it a condition of its own: `say '…' when …;`".to_owned()));
            }
            depth += braces(line);
            if !line.trim().is_empty() {
                out.code.push((at, line.to_owned()));
            }
            lines = &lines[1..];
            if depth <= 0 {
                break;
            }
        }
        out.end = End::Close { at, said: false };
    }
    if let Some((at, name)) = point {
        return Err((at, format!("behind `{name}:` stands what is said there: `say …` or `reply …`")));
    }
    Ok(out)
}

/// One arm of an `if` in a talk: its line, its condition (none for `else`), and what is said there.
type Arm = (usize, Option<String>, Vec<Node>);

/// The parts of the `if` that begins at `lines`: the line of each, what stands behind its `if` or `else`, what is in it;
/// and the lines behind it all.
type Parts<'t> = (Vec<(usize, &'t str, Vec<(usize, &'t str)>)>, Lines<'t>);

fn parts<'t>(lines: Lines<'t>) -> Option<Parts<'t>> {
    let (at, line) = lines.first().copied()?;
    let mut head = uncommented(line).trim().strip_prefix("if ")?;
    let mut out = Vec::new();
    let (mut n, mut at) = (0, at);
    loop {
        let open = opening(head)?;
        let (own, rest) = (head[..open].trim(), &head[open + 1..]);
        let mut inner = Vec::new();
        // `{ say "…" }` on one line
        if braces(rest) < 0 {
            let end = rest.rfind('}')?;
            inner.push((at, rest[..end].trim()));
            out.push((at, own, inner));
            return Some((out, &lines[n + 1..]));
        }
        inner.push((at, rest));
        let mut depth = 1 + braces(rest);
        let next = loop {
            n += 1;
            let (here, line) = lines.get(n).copied()?;
            let text = uncommented(line).trim();
            if depth == 1
                && let Some(more) = text.strip_prefix('}')
            {
                break Some((here, more.trim_start())).filter(|(_, more)| !more.is_empty());
            }
            depth += braces(line);
            inner.push((here, line));
        };
        out.push((at, own, inner));
        let Some((here, more)) = next else { break };
        let more = more.strip_prefix("else")?.trim_start();
        (at, head) = (here, more.strip_prefix("if ").unwrap_or(more));
    }
    Some((out, &lines[n + 1..]))
}

/// `if … { say … } else { say … }` at the start of `lines`, and the lines behind it. `None` when nothing is said in it.
fn arms<'t>(mut lines: Lines<'t>) -> Res<Option<(Vec<Arm>, Lines<'t>)>> {
    next(&mut lines);
    let Some((parts, rest)) = parts(lines) else { return Ok(None) };
    if !parts.iter().flat_map(|(.., inner)| inner).any(|(_, line)| speaks(line.trim_start())) {
        return Ok(None);
    }
    let mut out: Vec<Arm> = Vec::new();
    let mut before: Vec<String> = Vec::new();
    for (at, own, inner) in parts {
        let own = Some(own.to_owned()).filter(|own| !own.is_empty());
        let inner = body(&inner, false)?;
        if let Some((at, _)) = inner.code.first() {
            return Err((*at, "in an `if` of a talk what is said comes first, and what it does behind it".to_owned()));
        }
        let End::Lines(group) = inner.end else { return Err((at, "something is said in one part of this `if`, so something has to be said in this one too: `say '…';`".to_owned())) };
        if let Some((at, name)) = &group.point {
            return Err((*at, format!("put `{name}:` in front of the `if`")));
        }
        let mut nodes = group.nodes;
        // of what is said the game takes the first that fits; of the answers it shows all
        let answers = nodes.iter().any(|node| node.player);
        let mut held: Vec<String> = if answers { before.iter().map(|one| format!("not ({one})")).collect() } else { Vec::new() };
        held.extend(own.iter().map(|own| if own.contains(" or ") { format!("({own})") } else { own.clone() }));
        for node in nodes.iter_mut().filter(|_| !held.is_empty()) {
            node.when = both(Some(When::Line(at, held.join(" and "))), node.when.take());
        }
        before.extend(own.clone());
        out.push((at, own, nodes));
    }
    Ok(Some((out, rest)))
}

/// Does an `if` that holds only answers begin here?
fn asks_answer(lines: Lines<'_>) -> bool {
    matches!(arms(lines), Ok(Some((arms, _))) if arms.iter().all(|(.., nodes)| nodes.iter().all(|node| node.player)))
}

/// An `if` that says one thing or another, and what comes after it whichever was said.
fn choice(lines: Lines<'_>) -> Res<Option<(Vec<Node>, Body)>> {
    let Some((arms, rest)) = arms(lines)? else { return Ok(None) };
    if let Some((at, ..)) = arms.iter().find(|(.., nodes)| nodes.iter().any(|node| node.player)) {
        return Err((*at, "one part of this `if` begins with `say` and another with `reply`; begin them all alike".to_owned()));
    }
    if arms.last().is_some_and(|(_, own, _)| own.is_some()) {
        return Err((arms[0].0, "say what is said when this does not hold: `else say '…';`".to_owned()));
    }
    Ok(Some((arms.into_iter().flat_map(|(.., nodes)| nodes).collect(), body(rest, false)?)))
}

/// Every branch that ends without a word on where to go goes on with `rest`.
fn goes_on(mut nodes: Vec<Node>, rest: Body) -> Res<Vec<Node>> {
    fn ends<'n>(nodes: &'n mut [Node], out: &mut Vec<&'n mut Node>) {
        for node in nodes.iter_mut().filter(|node| !node.player) {
            if matches!(node.body.end, End::Lines(_)) {
                if let End::Lines(group) = &mut node.body.end {
                    ends(&mut group.nodes, out);
                }
            } else if matches!(node.body.end, End::Close { said: false, .. }) {
                out.push(node);
            }
        }
    }
    let Body { code, end, .. } = rest;
    let first = code.first().map(|(at, _)| *at).or(match &end {
        End::Lines(group) => group.nodes.first().map(|node| node.line),
        End::Close { at, said } => said.then_some(*at),
        End::Goto(at, _) => Some(*at),
    });
    let mut open = Vec::new();
    ends(&mut nodes, &mut open);
    if let (true, Some(at)) = (open.is_empty(), first) {
        return Err((at, "nothing leads here: every part of the `if` above ends the talk or goes elsewhere".to_owned()));
    }
    open.iter_mut().for_each(|node| node.body.code.extend(code.iter().cloned()));
    match end {
        End::Lines(mut group) => {
            let (at, name) = group.point.get_or_insert_with(|| (group.nodes[0].line, format!("&{}", group.nodes[0].line))).clone();
            let mut open = open.into_iter();
            open.next().expect("seen above").body.end = End::Lines(group);
            open.for_each(|node| node.body.end = End::Goto(at, name.clone()));
        }
        End::Goto(at, to) => open.into_iter().for_each(|node| node.body.end = End::Goto(at, to.clone())),
        End::Close { at, said } => open.into_iter().for_each(|node| node.body.end = End::Close { at: if at == 0 { node.line } else { at }, said }),
    }
    Ok(nodes)
}

/// The lines of one state: each with its `{ … }`, or one alone that the rest belongs to.
fn said(mut lines: Lines<'_>) -> Res<Vec<Node>> {
    let mut out: Vec<Node> = Vec::new();
    loop {
        while lines.first().is_some_and(|(_, line)| blank(line)) {
            lines = &lines[1..];
        }
        let Some((at, line)) = lines.first().copied() else { return Ok(out) };
        let text = uncommented(line);
        let trimmed = text.trim_start();
        if !speaks(trimmed) {
            if out.iter().all(|node| node.player)
                && let Some((arms, rest)) = arms(lines)?
                && arms.iter().all(|(.., nodes)| nodes.iter().all(|node| node.player))
            {
                out.extend(arms.into_iter().flat_map(|(.., nodes)| nodes));
                lines = rest;
                continue;
            }
            return Err((at, "after a line with its own `{ … }` only another `say` or `reply` can follow".to_owned()));
        }
        let player = trimmed.starts_with("reply");
        let after = trimmed.trim_start_matches(if player { "reply" } else { "say" }).trim_start();
        let (words, rest) = quoted(after).ok_or((at, "this text has no closing `\"`".to_owned()))?;
        let open = opening(rest);
        let Head { flags, who, voice, when } = head(at, &rest[..open.unwrap_or(rest.len())])?;
        let mut node = |body: Body, own: Option<When>| {
            let when = both(when.clone(), own);
            out.push(Node { line: at, player, said: words.to_owned(), flags: flags.clone(), who: who.clone(), voice: voice.clone(), when, body });
        };
        if let Some(open) = open {
            let before = line.len() - line.trim_start().len();
            let open = before + (trimmed.len() - rest.len()) + open;
            let (inner, after) = inside(lines, open)?;
            let mut inner = body(&inner, true)?;
            let own = inner.when.take();
            node(inner, own);
            lines = after;
            continue;
        }
        let next = lines[1..].iter().find(|(_, line)| !blank(line)).map(|(_, line)| line.trim_start());
        if player && next.is_none_or(|next| speaks(next) && next.starts_with("reply") || next.starts_with("if ") && asks_answer(&lines[1..])) {
            // an answer with nothing under it ends the talk
            node(Body { when: None, code: Vec::new(), end: End::Close { at, said: false } }, None);
            lines = &lines[1..];
            continue;
        }
        if !player && when.is_some() && next.is_some_and(|next| speaks(next) && next.starts_with("say")) {
            // `say 'A' when x > 3; say 'B' when x > 1; say 'C';`: the first that fits, and then on with what follows
            let (one, rest) = either(lines)?;
            out.extend(goes_on(one, body(rest, false)?)?);
            return Ok(out);
        }
        let rest = body(&lines[1..], false)?;
        node(rest, None);
        return Ok(out);
    }
}

/// The `say` lines that stand under one another, up to one that has no condition, and the lines behind them.
fn either<'t>(mut lines: Lines<'t>) -> Res<(Vec<Node>, Lines<'t>)> {
    let mut out = Vec::new();
    while next(&mut lines).is_some_and(|(_, line)| speaks(line.trim_start()) && line.trim_start().starts_with("say")) {
        let text = uncommented(lines[0].1);
        let after = text.trim_start().trim_start_matches("say").trim_start();
        let open = quoted(after).and_then(|(_, rest)| opening(rest));
        let count = match open {
            // to its `}`
            Some(open) => {
                let rest = quoted(after).map_or("", |(_, rest)| rest);
                let (_, behind) = inside(lines, text.len() - rest.len() + open)?;
                lines.len() - behind.len()
            }
            None => 1,
        };
        let one = said(&lines[..count])?;
        lines = &lines[count..];
        let last = one.iter().all(|node| node.when.is_none());
        out.extend(one);
        if last {
            break;
        }
    }
    Ok((out, lines))
}

/// Two conditions that must both hold.
fn both(first: Option<When>, second: Option<When>) -> Option<When> {
    let held = |text: &str| if text.contains(" or ") { format!("({text})") } else { text.to_owned() };
    let lines = |when: When| match when {
        When::Line(at, text) => vec![(at, text)],
        When::Block(lines) => lines,
    };
    match (first, second) {
        (Some(When::Line(at, a)), Some(When::Line(_, b))) => Some(When::Line(at, format!("{} and {}", held(&a), held(&b)))),
        (Some(a), Some(b)) => Some(When::Block(lines(a).into_iter().chain(lines(b)).collect())),
        (a, b) => a.or(b),
    }
}

fn unfold(text: &str, start: usize, talks: &Talks) -> Res<Vec<Piece>> {
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(n, line)| (start + n, line)).collect();
    let first = uncommented(lines[0].1);
    let open = opening(first).ok_or((start, "expected `{`: `talk guard_talk {`".to_owned()))?;
    let rest = first[..open].trim_start().strip_prefix("talk").unwrap_or("").trim_start();
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
    let (state, rest) = rest.split_at(end);
    if state.is_empty() {
        return Err((start, "a talk has a name: `talk guard_talk {`; `talk start` is how a conversation begins".to_owned()));
    }
    let opened = head(start, rest)?;
    let (inner, after) = inside(&lines, open)?;
    if let Some((at, _)) = after.iter().find(|(_, line)| !blank(line)) {
        return Err((*at, "this stands after the end of the talk".to_owned()));
    }
    let Body { when, code, end } = body(&inner, true)?;
    if let Some((at, _)) = code.first() {
        return Err((*at, "nothing is said yet here: what a line does stands under it, after `say \"…\"`".to_owned()));
    }
    let End::Lines(mut group) = end else { return Err((start, "nothing is said in this talk: add `say \"…\"`".to_owned())) };
    let when = both(opened.when, when);
    if let Some((at, name)) = &group.point {
        return Err((*at, format!("nothing comes back to the first words of a talk: put `{name}:` behind them, or say `goto {state}`")));
    }
    for node in &mut group.nodes {
        node.when = both(when.clone(), node.when.take());
    }
    let mut out = Vec::new();
    group.state = state.to_owned();
    let mut points = HashMap::new();
    named(&mut group, talks, &mut points)?;
    plain(group, &points, opened.who.as_deref().unwrap_or("anyone"), &mut out);
    Ok(out)
}

/// Gives every state in this one its name, and tells which the modder's own names for them are.
fn named(group: &mut Group, talks: &Talks, points: &mut HashMap<String, String>) -> Res<()> {
    let leads: Vec<&str> = group.nodes.iter().filter(|node| matches!(node.body.end, End::Lines(_))).map(|node| node.said.as_str()).collect();
    let mut names = talks.names(&group.state, &leads).into_iter();
    let inner: Vec<&mut Group> = group.nodes.iter_mut().filter_map(|node| if let End::Lines(inner) = &mut node.body.end { Some(inner) } else { None }).collect();
    for inner in inner {
        inner.state = names.next().expect("one for each");
        if let Some((at, name)) = &inner.point
            && points.insert(name.clone(), inner.state.clone()).is_some()
        {
            return Err((*at, format!("`{name}:` stands in this talk twice")));
        }
        named(inner, talks, points)?;
    }
    Ok(())
}

/// The lines of a state, and of everything inside them, as plain lines. `points`: the modder's names for states.
fn plain(group: Group, points: &HashMap<String, String>, who: &str, out: &mut Vec<Piece>) {
    let from = &group.state;
    for node in group.nodes {
        let who = node.who.as_deref().unwrap_or(who).to_owned();
        let (to, inner, last) = match node.body.end {
            End::Close { at, .. } => (CLOSE.to_owned(), None, at),
            End::Goto(at, to) => (points.get(&to).cloned().unwrap_or(to), None, at),
            End::Lines(group) => (group.state.clone(), Some(group), node.line),
        };
        let (mut text, mut map) = (String::new(), Vec::new());
        let mut put = |at: usize, line: &str| {
            text.push_str(line);
            text.push('\n');
            map.push(at);
        };
        put(node.line, &format!("dialog {from} -> {to} {{"));
        if who != "anyone" || !node.flags.is_empty() {
            put(node.line, format!("    with {who} {}", node.flags).trim_end());
        }
        match node.when {
            None => {}
            Some(When::Line(at, text)) => put(at, &format!("    when {text}")),
            Some(When::Block(lines)) => {
                put(lines.first().map_or(node.line, |line| line.0), "    when {");
                lines.iter().for_each(|(at, line)| put(*at, line));
                put(lines.last().map_or(node.line, |line| line.0), "    }");
            }
        }
        put(node.line, &format!("    {} {}", if node.player { "reply" } else { "say" }, node.said));
        if let Some(voice) = node.voice {
            put(node.line, &format!("    voice {voice}"));
        }
        if node.body.code.iter().any(|(_, line)| !blank(line)) {
            put(node.body.code[0].0, "    do {");
            node.body.code.iter().for_each(|(at, line)| put(*at, line));
            put(node.body.code.last().map_or(node.line, |line| line.0), "    }");
        }
        put(last, "}");
        out.push(Piece { start: node.line, text, map, card: None });
        if let Some(inner) = inner {
            plain(inner, points, &who, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_lines(text: &str) -> Vec<String> {
        pieces(text, &Talks::default()).into_iter().map(|piece| piece.map(|piece| squeezed(&piece.text)).unwrap_or_else(|(at, error)| format!("{at}: {error}"))).collect()
    }

    const TREE: &str = "talk seller when talker in sellers {
    say \"Good day. Books?\"

    reply \"Yes. Show me.\" {
        seller_asked += 1
        say \"Of course.\"
        screen.trade()
        close
    }
    reply \"Tell me more.\" when renown > 5 { goto seller_more }
    reply \"Nothing.\"
}
";

    #[test]
    fn a_talk_is_the_lines_the_game_knows() {
        let lines = flat_lines(TREE);
        assert_eq!(
            lines,
            [
                "dialog seller -> uw_seller_1 {\nwhen talker in sellers\nsay \"Good day. Books?\"\n}",
                "dialog uw_seller_1 -> uw_seller_1_1 {\nreply \"Yes. Show me.\"\ndo {\nseller_asked += 1\n}\n}",
                "dialog uw_seller_1_1 -> close_window {\nsay \"Of course.\"\ndo {\nscreen.trade()\n}\n}",
                "dialog uw_seller_1 -> seller_more {\nwhen renown > 5\nreply \"Tell me more.\"\n}",
                "dialog uw_seller_1 -> close_window {\nreply \"Nothing.\"\n}",
            ]
        );
    }

    #[test]
    fn a_talk_comes_back_to_a_point() {
        let lines = flat_lines("talk guard {\n    say \"Yes?\"\n    point questions\n    reply \"Who are you?\" {\n        say \"The guard.\"\n        goto questions\n    }\n    reply \"Bye.\"\n}\n");
        assert_eq!(
            lines,
            [
                "dialog guard -> uw_guard_1 {\nsay \"Yes?\"\n}",
                "dialog uw_guard_1 -> uw_guard_1_1 {\nreply \"Who are you?\"\n}",
                "dialog uw_guard_1_1 -> uw_guard_1 {\nsay \"The guard.\"\n}",
                "dialog uw_guard_1 -> close_window {\nreply \"Bye.\"\n}",
            ]
        );
    }

    #[test]
    fn what_is_said_is_chosen_and_the_talk_goes_on() {
        let want = [
            "dialog start -> uw_start_1 {\nwhen gold > 5\nsay \"Rich.\"\n}",
            "dialog uw_start_1 -> close_window {\nreply \"Bye.\"\n}",
            "dialog start -> uw_start_1 {\nwhen gold > 1\nsay \"Fair.\"\n}",
            "dialog start -> uw_start_1 {\nsay \"Poor.\"\n}",
        ];
        assert_eq!(flat_lines("talk start {\n    if gold > 5 {\n        say \"Rich.\"\n    } else if gold > 1 {\n        say \"Fair.\"\n    } else {\n        say \"Poor.\"\n    }\n    reply \"Bye.\"\n}\n"), want);
        assert_eq!(flat_lines("talk start {\n    say \"Rich.\" when gold > 5\n    say \"Fair.\" when gold > 1\n    say \"Poor.\"\n    reply \"Bye.\"\n}\n"), want);
        // of answers all that fit are shown
        let lines = flat_lines("talk guard {\n    say \"Yes?\"\n    if gold > 5 or met {\n        reply \"Here.\"\n    } else {\n        reply \"I have nothing.\"\n    }\n    reply \"Bye.\"\n}\n");
        assert_eq!(lines[1], "dialog uw_guard_1 -> close_window {\nwhen (gold > 5 or met)\nreply \"Here.\"\n}");
        assert_eq!(lines[2], "dialog uw_guard_1 -> close_window {\nwhen not (gold > 5 or met)\nreply \"I have nothing.\"\n}");
        assert_eq!(lines.len(), 4);
    }

    #[test]
    fn what_a_point_and_an_if_cannot_do_is_said() {
        let error = |inner: &str| flat_lines(&format!("talk guard {{\n{inner}\n}}\n")).remove(0);
        assert!(error("point again\nsay \"A\"").starts_with("2: nothing comes back to the first words"));
        assert!(error("say \"A\"\npoint again\nsay \"B\"\npoint again\nsay \"C\"").contains("`again:` stands in this talk twice"));
        assert!(error("say \"A\"\npoint again").contains("behind `again:` stands what is said there"));
        assert!(error("if gold > 5 {\nsay \"A\"\n}\nreply \"B\"").starts_with("2: say what is said when this does not hold"));
        assert!(error("if gold > 5 {\nsay \"A\"\n} else {\nreply \"B\"\n}").contains("begin them all alike"));
        assert!(error("if gold > 5 {\ngold = 1\nsay \"A\"\n} else {\nsay \"B\"\n}").starts_with("3: in an `if` of a talk what is said comes first"));
    }

    #[test]
    fn who_is_talked_to_and_a_condition_hold_for_everything_inside() {
        let lines = flat_lines(
            "talk start with troop.guard [auto_proceed] {\n    when {\n        met == 0\n        x = 1\n    }\n    say \"Halt!\" when a or b {\n        reply \"{Sir/Madam}? // no\" with anyone { close } // gone\n    }\n}\n",
        );
        // marks belong to a line, not to a talk: the one on the head is not lost without a word
        assert_eq!(lines[0], "dialog start -> uw_start_1 {\nwith troop.guard\nwhen {\nmet == 0\nx = 1\na or b\n}\nsay \"Halt!\"\n}");
        assert_eq!(lines[1], "dialog uw_start_1 -> close_window {\nreply \"{Sir/Madam}? // no\"\n}");
    }

    #[test]
    fn a_mistake_is_told_with_its_line() {
        for (text, want) in [
            ("talk a {\n    gold = 1\n    say \"x\"\n}\n", "2: nothing is said yet"),
            ("talk a {\n}\n", "1: nothing is said in this talk"),
            ("talk a {\n    say \"x\"\n    close\n    gold = 1\n}\n", "4: the talk went on elsewhere"),
            ("talk a {\n    say \"x\"\n    for y in towns {\n        say \"z\"\n    }\n}\n", "4: what is said cannot stand inside a `for`"),
            ("talk a {\n    reply \"x\" { close }\n    gold = 1\n}\n", "3: after a line with its own"),
            ("talk a {\n    say \"x\" wen y {\n    }\n}\n", "2: expected `with …`, `when …`"),
            ("talk {\n    say \"x\"\n}\n", "1: a talk has a name"),
        ] {
            let found = flat_lines(text);
            assert!(found.iter().any(|line| line.starts_with(want)), "{want}: {found:?}");
        }
        let piece = pieces(TREE, &Talks::default()).remove(1).unwrap_or_else(|_| panic!("reads"));
        assert_eq!(piece.at_line("line 4: no"), "line 5: no");
    }

    #[test]
    fn plain_lines_become_a_tree_and_come_back() {
        let line = |from: &str, to: &str, more: &str| format!("dialog {from} -> {to} {{\n{more}}}\n");
        let texts = vec![
            line("start", "guard_talk", "    with troop.guard\n    when {\n        met = 1\n        gold > 5\n    }\n    say \"Halt!\"\n"),
            line("guard_talk", "guard_ask", "    with troop.guard\n    reply \"Who are you?\"\n    do {\n        if a {\n            b = 1\n        }\n    }\n"),
            line("guard_talk", "close_window", "    with troop.guard\n    when gold > 5 or met\n    reply \"Farewell.\"\n"),
            line("guard_ask", "guard_end", "    with anyone [auto_proceed]\n    say \"A guard.\"\n"),
            line("guard_other", "guard_end", "    say \"Hm.\"\n"),
            line("guard_end", "close_window", "    say \"Go now.\"\n"),
        ];
        let ends: Vec<Ends> = texts
            .iter()
            .enumerate()
            .map(|(index, text)| {
                let flat = flat(text).expect("plain");
                Ends { index, from: flat.from.to_owned(), to: flat.to.to_owned(), player: flat.player, said: flat.said.to_owned() }
            })
            .collect();
        let plan = Plan::of(&ends);
        assert_eq!((plan.root(3), plan.root(5)), (0, 5));
        let (text, kept) = fold(&texts, &plan).expect("comes back the same");
        assert_eq!(
            text,
            "talk start with troop.guard {
    when {
        met = 1
        gold > 5
    }
    say \"Halt!\"

    reply \"Who are you?\" {
        if a {
            b = 1
        }
        say \"A guard.\" [auto_proceed] with anyone
        goto guard_end
    }
    reply \"Farewell.\" when gold > 5 or met { close }
}

talk guard_other {
    say \"Hm.\"
    goto guard_end
}

talk guard_end {
    say \"Go now.\"
    close
}
"
        );
        // a line somebody changed still leads where it led, and a new one gets a place of its own
        let changed = text.replace("Who are you?\" {", "And you?\" {").replace("    reply \"Farewell.\"", "    reply \"New.\" {\n        say \"Yes.\"\n    }\n    reply \"Farewell.\"");
        let heads: Vec<String> = pieces(&changed, &Talks::of(&kept))
            .into_iter()
            .map(|piece| piece.map(|piece| piece.text.lines().next().unwrap_or("").to_owned()).unwrap_or_else(|(at, error)| format!("{at}: {error}")))
            .collect();
        assert_eq!(heads[1], "dialog guard_talk -> guard_ask {");
        assert_eq!(heads[3], "dialog guard_talk -> uw_guard_talk_1 {");
    }

    /// A modder's own `talk` of a state of the game is read after the game's, wherever its file stands.
    #[test]
    fn the_games_own_talk_keeps_its_names() {
        let talk = |asked: &str| format!("talk guard_talk {{\n    reply \"{asked}\" {{\n        say \"Yes.\"\n        close\n    }}\n}}\n");
        let (game, own) = (&talk("Who are you?"), &talk("Buy my fish."));
        let kept = ["Who are you?", "\"Who are you?\""].map(|said| format!("guard_talk guard_ask {}\n", sum(said))).concat();
        assert_eq!(Talks::order(Talks::of(&kept), &["troop a {\n}\n", own, game]), [0, 2, 1]);
        assert_eq!(Talks::order(Talks::of(""), &[own, game]), [0, 1]);
    }
}
