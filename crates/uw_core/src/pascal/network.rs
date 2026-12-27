//! What players in one game tell each other:
//!
//! ```text
//! message Scored(who: Agent; points: integer) to players;   { or: to server }
//!
//! on Scored do                      { on every player's machine; `sender` in one to the server }
//!   message('{who.name} has {points}.');
//!
//! Scored.send(all, killer, 5);      { AskGold.send(5) to the server }
//! message('The hill is open.') to players;
//! ```
//!
//! The engine carries a kind and up to four numbers, or a kind and a text, and calls `game_receive_network_message` on
//! the other side. It has room for 128 kinds, of which the game's own code takes nearly all. So every message of a mod
//! goes by the last three: 125 has the message's number and three values, 126 the number and three more, 127 a text. The
//! number is made of the name, so it stays when another message is added, and two mods do not meet. What comes in parts
//! waits in fields of the player who sent it, for what several send may arrive mixed.
//!
//! The one who hosts the game plays it too: what is for the players runs there at once, and so does what is for the
//! server. Alone, both sides are the same machine. A value that comes to the server may be anything a changed game
//! sends, so one that is none of its kind (`troop in Troop`) stops the message.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::cards::{also_in, blank, is, pieces, word, Piece};
use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::later::Tail;
use super::quests::{low, one_line, wrong};
use super::token::{camel, snake, Error};

/// The three kinds that are left.
const FIRST: u32 = 125;
const MORE: u32 = 126;
const TEXT: u32 = 127;
/// So many numbers go into one of them beside the message's own.
const EACH: usize = 3;

#[derive(Debug, Clone, Default)]
pub struct Network {
    files: BTreeMap<PathBuf, Told>,
}

#[derive(Debug, Clone, Default)]
struct Told {
    messages: Vec<Message>,
    /// `on Scored do`: the message, and the procedure made of it
    heard: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
struct Message {
    /// as it was written
    name: String,
    takes: Vec<(String, String)>,
    to_server: bool,
    line: usize,
}

impl Knows for Network {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        let Some(told) = self.files.get(file) else { return Vec::new() };
        let messages = told.messages.iter().map(|one| Said { name: snake(&one.name), all: format!("{:?} {}", one.takes, one.to_server), elsewhere: true });
        messages.chain(told.heard.iter().map(|(name, runs)| Said { name: name.clone(), all: runs.clone(), elsewhere: true })).collect()
    }
}

impl Network {
    fn message(&self, name: &str) -> Option<(&Path, &Message)> {
        let name = snake(name);
        self.files.iter().find_map(|(file, told)| Some((file.as_path(), told.messages.iter().find(|one| snake(&one.name) == name)?)))
    }
}

/// Always the same for a name, and never 0.
fn number(name: &str) -> u32 {
    let mixed = snake(name).bytes().fold(0x811c_9dc5_u32, |all, byte| (all ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    (mixed & 0x7fff_ffff).max(1)
}

fn stem(file: &Path) -> String {
    let stem: String = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect();
    camel(&snake(&stem), true)
}

/// Does the piece begin a line of its own that is in nothing?
fn outside(text: &str, piece: &Piece) -> bool {
    piece.at.start == 0 || text[..piece.at.start].ends_with('\n')
}

/// `message Scored(…) to players;` at `n`, and the piece behind it.
fn told(text: &str, all: &[Piece], n: usize) -> Result<Option<(Message, usize)>, Error> {
    if low(all.get(n)) != "message" || !outside(text, &all[n]) {
        return Ok(None);
    }
    let Some(name) = all.get(n + 1).and_then(word) else { return Ok(None) };
    let line = all[n].line;
    let mut at = n + 2;
    let mut takes: Vec<(String, String)> = Vec::new();
    let form = |line| wrong(line, format!("a message is told like this: `message {name}(who: Agent; points: integer) to players;` or `… to server;`"));
    if is(all.get(at), "(") {
        at += 1;
        while !is(all.get(at), ")") {
            let first = takes.len();
            loop {
                let Some(one) = all.get(at).and_then(word) else { return form(line) };
                if takes.iter().any(|(other, _)| snake(other) == snake(one)) {
                    return wrong(all[at].line, format!("`{one}` stands in this message twice"));
                }
                takes.push((one.to_owned(), String::new()));
                at += 2;
                if !is(all.get(at - 1), ",") {
                    break;
                }
            }
            let Some(kind) = all.get(at).and_then(word).filter(|_| is(all.get(at - 1), ":")) else { return form(line) };
            takes[first..].iter_mut().for_each(|(_, is)| *is = kind.to_owned());
            at += 1;
            if is(all.get(at), ";") {
                at += 1;
            } else if !is(all.get(at), ")") {
                return form(line);
            }
        }
        at += 1;
    }
    let whom = low(all.get(at + 1));
    if low(all.get(at)) != "to" || !matches!(whom.as_str(), "players" | "server") || !is(all.get(at + 2), ";") {
        return form(line);
    }
    let texts = takes.iter().filter(|(_, kind)| is_text(kind)).count();
    if let Some((one, kind)) = takes.iter().find(|(_, kind)| matches!(&*snake(kind), "position" | "array" | "list" | "record")) {
        return wrong(line, format!("`{one}: {kind}` is too much for a message; send the numbers it is made of"));
    }
    if texts > 1 || takes.len() - texts > 2 * EACH {
        return wrong(line, format!("a message carries up to {} values and one text; make two of it", 2 * EACH));
    }
    Ok(Some((Message { name: name.to_owned(), takes, to_server: whom == "server", line }, at + 3)))
}

fn is_text(kind: &str) -> bool {
    matches!(&*kind.to_ascii_lowercase(), "text" | "string")
}

/// Everything the text tells: its messages, the pieces they stand in, and what listens (`on Scored do`).
type Found = (Vec<(Message, std::ops::Range<usize>)>, Vec<(usize, String)>, Option<Error>);

fn found(text: &str, all: &[Piece]) -> Found {
    let (mut messages, mut heard, mut error) = (Vec::new(), Vec::new(), None);
    for n in 0..all.len() {
        match told(text, all, n) {
            Ok(Some((one, past))) => messages.push((one, n..past)),
            Ok(None) => {}
            Err(e) => error = error.or(Some(e)),
        }
        if low(all.get(n)) == "on" && outside(text, &all[n]) && low(all.get(n + 2)) == "do" {
            heard.extend(all.get(n + 1).and_then(word).map(|name| (n, name.to_owned())));
        }
    }
    (messages, heard, error)
}

fn runs(file: &Path, name: &str, nth: usize) -> String {
    format!("{}On{}{}", stem(file), camel(&snake(name), true), if nth == 0 { String::new() } else { (nth + 1).to_string() })
}

/// Most files say nothing of it.
fn has_any(text: &str) -> bool {
    text.lines().any(|line| {
        let first = line.split_ascii_whitespace().next().unwrap_or_default();
        !line.starts_with([' ', '\t']) && (first.eq_ignore_ascii_case("on") || first.eq_ignore_ascii_case("message"))
    })
}

pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    if !has_any(&laid.text) {
        front.network.files.remove(reading.file);
        return Ok(());
    }
    let all = pieces(&laid.text, 0, 1);
    let (messages, heard, error) = found(&laid.text, &all);
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let heard = heard.into_iter().map(|(_, name)| {
        let nth = count.entry(snake(&name)).or_default();
        *nth += 1;
        (snake(&name), runs(reading.file, &name, *nth - 1))
    });
    let told = Told { heard: heard.collect(), messages: messages.into_iter().map(|(one, _)| one).collect() };
    front.network.files.insert(reading.file.to_owned(), told);
    error.map_or(Ok(()), Err)
}

pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    let low_text = laid.text.to_ascii_lowercase();
    if !has_any(&laid.text) && !low_text.contains("message") && !front.network.files.values().flat_map(|told| &told.messages).any(|one| low_text.contains(&one.name.to_ascii_lowercase())) {
        return Ok(());
    }
    let all = pieces(&laid.text, 0, 1);
    let (messages, heard, mut error) = found(&laid.text, &all);
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut tail: Vec<(String, usize)> = Vec::new();
    for (one, at) in &messages {
        let mut gone = laid.text[all[at.start].at.start..all[at.end - 1].at.end].to_owned();
        let whole = 0..gone.len();
        blank(&mut gone, whole);
        edits.push((all[at.start].at.start..all[at.end - 1].at.end, gone));
        if let Some((other, first)) = front.network.message(&one.name).filter(|(other, first)| *other != file || first.line != one.line) {
            laid.also.push(Error { line: one.line, message: format!("there is already a message called `{}`{}", one.name, also_in(file, Some(&other.to_owned()))) });
            debug_assert!(first.line > 0);
            continue;
        }
        let name = snake(&one.name);
        let hears: Vec<&str> = front.network.files.values().flat_map(|told| &told.heard).filter(|(heard, _)| *heard == name).map(|(_, runs)| runs.as_str()).collect();
        made(one, &hears, &mut tail);
    }
    // where the lines of one who hears a message stand, and whether they run where the players are
    let mut hearing: Vec<(std::ops::Range<usize>, bool)> = Vec::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for (n, name) in heard {
        let Some((_, one)) = front.network.message(&name) else { continue };
        let nth = count.entry(snake(&name)).or_default();
        *nth += 1;
        let from = n + 3;
        let end = past(&all, from);
        hearing.push((from..end, !one.to_server));
        let own = matches!(low(all.get(from)).as_str(), "begin" | "var" | "const");
        let head = format!("procedure {}{};{}", runs(file, &name, *nth - 1), given(one, if one.to_server { &["sender: Player"] } else { &[] }), if own { "" } else { " begin" });
        edits.push((all[n].at.start..all[n + 2].at.end, head));
        if let Some(last) = all.get(end.wrapping_sub(1)).filter(|_| !own && end > from) {
            edits.push((last.at.end..last.at.end, if is(Some(last), ";") { " end;" } else { "; end;" }.to_owned()));
        }
    }
    let inside = |n: usize| hearing.iter().find(|(at, _)| at.contains(&n)).map(|(_, players)| *players);
    let words = format!("{}Words", stem(file));
    let mut said = None;
    for n in 0..all.len() {
        let Some(name) = word(&all[n]) else { continue };
        if is(all.get(n + 1), ".") && low(all.get(n + 2)) == "send" && !is(n.checked_sub(1).and_then(|n| all.get(n)), ".") {
            let Some((_, one)) = front.network.message(name) else { continue };
            let line = all[n].line;
            let bad = match (inside(n), one.to_server) {
                (Some(true), false) => Some(format!("this runs where the players are, and only the server can send `{name}` to them; send the server a message, and let it tell the others")),
                (Some(false), true) => Some(format!("this runs on the server already, and `{name}` is a message to it; do what it asks right here")),
                _ => None,
            };
            if let Some(message) = bad {
                laid.also.push(Error { line, message });
            }
            let opens = is(all.get(n + 3), "(");
            if !one.to_server && !opens {
                error = error.or(Some(Error { line, message: format!("say who gets it: `{name}.send(all{})`, or one player in place of `all`", one.takes.iter().map(|(name, _)| format!(", {name}")).collect::<String>()) }));
                continue;
            }
            let shut = closing(&all, n + 3).filter(|_| opens);
            let mut depth = 0;
            let commas = (n + 4..shut.unwrap_or(0)).filter(|n| {
                depth += i32::from(is(all.get(*n), "(") || is(all.get(*n), "[")) - i32::from(is(all.get(*n), ")") || is(all.get(*n), "]"));
                depth == 0 && is(all.get(*n), ",")
            });
            let given = if shut.is_none_or(|shut| shut == n + 4) { 0 } else { commas.count() + 1 };
            let wants: Vec<&str> = (!one.to_server).then_some("all").into_iter().chain(one.takes.iter().map(|(name, _)| name.as_str())).collect();
            if given != wants.len() && (shut.is_some() || !opens) {
                let shown = if wants.is_empty() { format!("{name}.send") } else { format!("{name}.send({})", wants.join(", ")) };
                error = error.or(Some(Error { line, message: format!("this message is sent with other values: `{shown}`") }));
                continue;
            }
            edits.push((all[n].at.start..all[n + 2].at.end, format!("{}Send", camel(&snake(name), true))));
            if !one.to_server && low(all.get(n + 4)) == "all" {
                edits.push((all[n + 4].at.clone(), "-1".to_owned()));
            }
        } else if name.eq_ignore_ascii_case("message") && is(all.get(n + 1), "(") {
            let Some(close) = closing(&all, n + 1).filter(|close| low(all.get(close + 1)) == "to") else { continue };
            let mut end = close + 2;
            while all.get(end).is_some_and(|piece| !is(Some(piece), ";") && !matches!(low(Some(piece)).as_str(), "end" | "else")) {
                end += 1;
            }
            let line = all[n].line;
            if inside(n) == Some(true) {
                laid.also.push(Error { line, message: "this runs where the players are, and only the server can tell something to all of them".into() });
            }
            if end == close + 2 || low(all.get(close + 2)) == "server" {
                error = error.or(Some(Error { line, message: "say who reads it: `to players`, or one of them: `to sender`".into() }));
                continue;
            }
            let whom = if low(all.get(close + 2)) == "players" { "-1".to_owned() } else { one_line(&laid.text, &all[close + 2..end]) };
            let mut depth = 0;
            let comma = (n + 2..close).find(|n| {
                depth += i32::from(is(all.get(*n), "(") || is(all.get(*n), "[")) - i32::from(is(all.get(*n), ")") || is(all.get(*n), "]"));
                depth == 0 && is(all.get(*n), ",")
            });
            let text = one_line(&laid.text, &all[n + 2..comma.unwrap_or(close)]);
            let color = comma.map_or("$FFFFFF".to_owned(), |comma| format!("({}) mod $1000000", super::screens::color(&one_line(&laid.text, &all[comma + 1..close]))));
            edits.push((all[n].at.start..all[end - 1].at.end, format!("{words}Send({whom}, {color}, {text})")));
            said.get_or_insert(line);
        }
    }
    if let Some(line) = said {
        let one = Message { name: words.clone(), takes: vec![("uwColor".into(), "integer".into()), ("uwWords".into(), "text".into())], to_server: false, line };
        tail.push((format!("procedure {words}Show{}; begin message('{{uwWords}}', uwColor); end;", given(&one, &[])), line));
        made(&one, &[&format!("{words}Show")], &mut tail);
    }
    if !edits.is_empty() {
        edits.sort_by_key(|(at, _)| (at.start, at.end));
        let (mut out, mut at) = (String::with_capacity(laid.text.len() * 2), 0);
        for (range, new) in edits.into_iter().filter(|(range, _)| range.start <= range.end) {
            // a part of one that was taken already
            if range.start < at {
                continue;
            }
            out.push_str(&laid.text[at..range.start]);
            out.push_str(&new);
            let gone = laid.text[range.clone()].matches('\n').count();
            out.push_str(&"\n".repeat(gone.saturating_sub(new.matches('\n').count())));
            at = range.end;
        }
        out.push_str(&laid.text[at..]);
        if !tail.is_empty() {
            let mut behind = Tail::behind(&mut out);
            tail.iter().for_each(|(line, at)| behind.put(line, *at));
        }
        laid.text = out;
    }
    error.map_or(Ok(()), |error| Err(error.into()))
}

/// The `)` of the `(` at `from`.
fn closing(all: &[Piece], from: usize) -> Option<usize> {
    let mut depth = 0;
    (from..all.len()).find(|n| {
        depth += i32::from(is(all.get(*n), "(")) - i32::from(is(all.get(*n), ")"));
        depth == 0
    })
}

/// The piece behind the statement at `n`, with its `;`; one that tells variables ends with its `begin … end;`.
fn past(all: &[Piece], mut n: usize) -> usize {
    let mut depth = 0;
    let mut tells = matches!(low(all.get(n)).as_str(), "var" | "const");
    while n < all.len() {
        match low(all.get(n)).as_str() {
            "begin" | "case" | "repeat" => {
                depth += 1;
                tells = false;
            }
            "end" | "until" if depth > 0 => depth -= 1,
            _ => {}
        }
        n += 1;
        if depth == 0 && !tells && is(all.get(n - 1), ";") {
            break;
        }
    }
    n
}

/// `(sender: Player; who: Agent; points: integer)`
fn given(one: &Message, first: &[&str]) -> String {
    let all: Vec<String> = first.iter().map(|one| (*one).to_owned()).chain(one.takes.iter().map(|(name, kind)| format!("{name}: {kind}"))).collect();
    if all.is_empty() { String::new() } else { format!("({})", all.join("; ")) }
}

/// The procedures a message is made of: what sends it, and what takes it in on the other side.
fn made(one: &Message, hears: &[&str], tail: &mut Vec<(String, usize)>) {
    let mut put = |line: String| tail.push((line, one.line));
    let name = camel(&snake(&one.name), true);
    let id = number(&one.name);
    let is_real = |kind: &str| kind.eq_ignore_ascii_case("real");
    let numbers: Vec<&(String, String)> = one.takes.iter().filter(|(_, kind)| !is_text(kind)).collect();
    let text = one.takes.iter().find(|(_, kind)| is_text(kind)).map(|(name, _)| name.as_str());
    let call = |runs: &str, first: &[&str], of: &dyn Fn(&(String, String)) -> String| {
        let all: Vec<String> = first.iter().map(|one| (*one).to_owned()).chain(one.takes.iter().map(of)).collect();
        if all.is_empty() { format!("{runs};") } else { format!("{runs}({});", all.join(", ")) }
    };
    let sender: &[&str] = if one.to_server { &["sender"] } else { &[] };
    let as_it_is = |one: &(String, String)| one.0.clone();
    let runs: String = hears.iter().map(|runs| format!(" {}", call(runs, sender, &as_it_is))).collect();
    put(format!("procedure {name}Came{}; begin{runs} end;", given(one, if one.to_server { &["sender: Player"] } else { &[] })));

    // the parts it goes in, for `to_player(uwOne, …` or `to_server(…`
    let parts = |to: &str, whom: &str| {
        let mut out = String::new();
        let mut part = |kind: u32, values: &[&(String, String)]| {
            let values: String = values.iter().map(|(name, kind)| if is_real(kind) { format!(", round({name} * 1000)") } else { format!(", {name}") }).collect();
            let many = values.matches(", ").count() + 1;
            let many = if many == 1 { "int".to_owned() } else { format!("{many}_int") };
            out.push_str(&format!(" multiplayer_send_{many}_to_{to}({whom}{kind}, {id}{values});"));
        };
        part(FIRST, &numbers[..numbers.len().min(EACH)]);
        if numbers.len() > EACH {
            part(MORE, &numbers[EACH..]);
        }
        if let Some(text) = text {
            out.push_str(&format!(" multiplayer_send_string_to_{to}({whom}{TEXT}, {text});"));
        }
        out
    };
    let alone = "not game.inMultiplayerMode";
    if one.to_server {
        let here = call(&format!("{name}Came"), &["multiplayer.myPlayer"], &as_it_is);
        let alone_here = call(&format!("{name}Came"), &["0"], &as_it_is);
        put(format!("procedure {name}Send{}; begin if {alone} then begin {alone_here} end else if multiplayer.isServer then begin {here} end else begin{} end; end;", given(one, &[]), parts("server", "")));
    } else {
        let here = call(&format!("{name}Came"), &[], &as_it_is);
        put(format!(
            "procedure {name}Send{}; begin if {alone} then begin {here} end else if multiplayer.isServer then for uwOne in players do if uwWhom = -1 or uwWhom = uwOne then if uwOne = 0 then begin if not multiplayer.isDedicatedServer then begin {here} end; end else if uwOne.isActive then begin{} end; end;",
            given(one, &["uwWhom: integer"]),
            parts("player", "uwOne, ")
        ));
    }

    // the other side; nobody has to hear it
    if hears.is_empty() {
        return;
    }
    let side = if one.to_server { "multiplayer.isServer and playerNo.isActive" } else { "not multiplayer.isServer" };
    let in_parts = numbers.len() > EACH || text.is_some();
    let kept = |n: usize| format!("{name}Part{}", n + 1);
    let local = |n: usize| format!("uw{name}{}", n + 1);
    if in_parts {
        let fields: String = (0..numbers.len()).map(|n| format!(" {}: integer;", kept(n))).collect();
        put(format!("record Player;{fields} {name}Part0: integer; end;"));
    }
    let value = |n: usize| if in_parts { format!("playerNo.{}", kept(n)) } else { local(n) };
    let at = |name: &str| numbers.iter().position(|(other, _)| other == name).unwrap_or(0);
    let arrives = {
        let values = |(name, kind): &(String, String)| match kind {
            kind if is_text(kind) => "s0".to_owned(),
            kind if is_real(kind) => format!("{} / 1000", value(at(name))),
            _ => value(at(name)),
        };
        let runs = call(&format!("{name}Came"), if one.to_server { &["playerNo"] } else { &[] }, &values);
        let fits: Vec<String> = numbers.iter().enumerate().filter(|(_, (_, kind))| one.to_server && !matches!(&*kind.to_ascii_lowercase(), "integer" | "real")).map(|(n, (_, kind))| format!("{} in {kind}", local(n))).collect();
        // a field is looked at as a variable
        let loads: String = if in_parts && !fits.is_empty() { (0..numbers.len()).map(|n| format!("{} := {}; ", local(n), value(n))).collect() } else { String::new() };
        if fits.is_empty() { runs } else { format!("{loads}if {} then begin {runs} end;", fits.join(" and ")) }
    };
    let locals: String = (0..numbers.len()).map(|n| format!(", {}", local(n))).collect();
    let take = |from: usize, to: usize| -> String {
        (from..to).map(|n| format!(" store_script_param({}, {});{}", local(n), 4 + n - from, if in_parts { format!(" playerNo.{} := {};", kept(n), local(n)) } else { String::new() })).collect()
    };
    let last = |here: bool| if here { format!(" {arrives}") } else { String::new() };
    let waits = |text: bool| if text { format!(" playerNo.{name}Part0 := 1;") } else { String::new() };
    let many = numbers.len();
    let mut code = format!(
        "extend procedure GameReceiveNetworkMessage; var uw{name}Id{locals}: integer; begin if {side} then begin store_script_param(uw{name}Id, 3); if eventType = {FIRST} and uw{name}Id = {id} then begin{}{}{} end;",
        take(0, many.min(EACH)),
        waits(text.is_some() && many <= EACH),
        last(!in_parts)
    );
    if many > EACH {
        code.push_str(&format!(" if eventType = {MORE} and uw{name}Id = {id} then begin{}{}{} end;", take(EACH, many), waits(text.is_some()), last(text.is_none())));
    }
    if text.is_some() {
        code.push_str(&format!(" if eventType = {TEXT} and playerNo.{name}Part0 = 1 then begin playerNo.{name}Part0 := 0;{} end;", last(true)));
    }
    put(code + " end; end;");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
        let mut front = Front::default();
        let things = super::super::Things::default();
        let game = |_: &str| false;
        for (name, text) in files {
            let _ = learn(&mut front, &Reading { file: Path::new(name), things: &things, game: &game }, &Laid { text: (*text).to_owned(), ..Laid::default() });
        }
        let mut wrong = Vec::new();
        let texts = files.iter().map(|(name, text)| {
            let mut laid = Laid { text: (*text).to_owned(), ..Laid::default() };
            if let Err(e) = lay(&front, Path::new(name), &mut laid) {
                wrong.push(format!("{}: {}", e.error.line, e.error.message));
            }
            wrong.extend(laid.also.iter().map(|e| format!("{}: {}", e.line, e.message)));
            laid.text
        });
        (texts.collect(), wrong)
    }

    #[test]
    fn a_message_comes_with_what_it_carries() {
        let tells = "message Scored(who: Agent; points: integer) to players;\n";
        let hears = "on Scored do\n  message('{points}');\n\nprocedure F;\nbegin\n  Scored.send(all, a, 5);\nend;\n";
        let (texts, wrong) = laid(&[("a.uw", tells), ("b.uw", hears)]);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(texts[1].starts_with("procedure BOnScored(who: Agent; points: integer); begin\n  message('{points}'); end;\n\nprocedure F;\nbegin\n  ScoredSend(-1, a, 5);\n"), "{}", texts[1]);
        assert!(texts[0].contains("BOnScored(who, points);") && texts[0].contains("store_script_param(uwScored2, 5);"), "{}", texts[0]);
        assert!(texts[0].contains(&format!("multiplayer_send_3_int_to_player(uwOne, 125, {}, who, points);", number("Scored"))), "{}", texts[0]);
    }

    #[test]
    fn a_number_stays_when_another_is_added() {
        assert_eq!(number("Scored"), number("scored"));
        assert_ne!(number("Scored"), number("Scores"));
        let (one, _) = laid(&[("a.uw", "message B to server;\non B do F;\n")]);
        let (two, _) = laid(&[("a.uw", "message B to server;\non B do F;\n"), ("0.uw", "message A to server;\n")]);
        assert_eq!(one[0], two[0]);
    }

    #[test]
    fn the_server_does_not_trust_a_number_out_of_range() {
        let (texts, _) = laid(&[("a.uw", "message Buy(what: Item; many: integer) to server;\non Buy do F;\n")]);
        assert!(texts[0].contains("if uwBuy1 in Item then begin BuyCame(playerNo, uwBuy1, uwBuy2); end;"), "{}", texts[0]);
        assert!(texts[0].contains("if multiplayer.isServer and playerNo.isActive then"));
    }

    #[test]
    fn what_is_meant_for_the_server_is_told() {
        let text = "message Up(n: integer) to server;\nmessage Down(n: integer) to players;\non Down do\n  Down.send(all, 3);\non Up do\n  Up.send(3);\n";
        let (_, wrong) = laid(&[("a.uw", text)]);
        assert!(wrong.len() == 2 && wrong[0].starts_with("4: this runs where the players are") && wrong[1].starts_with("6: this runs on the server"), "{wrong:?}");
    }

    #[test]
    fn what_it_cannot_carry_is_told() {
        for (text, part) in [
            ("message A(a, b, c, d, e, f, g: integer) to server;\n", "1: a message carries up to 6 values and one text"),
            ("message A(a: Position) to server;\n", "1: `a: Position` is too much"),
            ("message A(a: integer);\n", "1: a message is told like this"),
            ("message A to server;\nmessage A to server;\n", "2: there is already a message called `A`"),
            ("message A(n: integer) to players;\nprocedure F;\nbegin\n  A.send;\nend;\n", "4: say who gets it: `A.send(all, n)`"),
        ] {
            let (_, wrong) = laid(&[("a.uw", text)]);
            assert!(wrong.len() == 1 && wrong[0].starts_with(part), "{text}: {wrong:?}");
        }
        let plain = "procedure F;\nbegin\n  message('to players');\nend;\n";
        assert_eq!(laid(&[("a.uw", plain)]).0, [plain]);
    }
}
