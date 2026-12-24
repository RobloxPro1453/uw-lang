//! What a moment or a procedure of the game takes back. `on agentHit(victim, attacker, damage) do damage := damage * 2;`
//! changes a variable of the block, and the engine never looks there: it asks for the trigger's result. So every new
//! value of `damage` is handed to the game as well, whatever gave it: the outputs of the compiled operations tell.
//!
//! An answer is a number or a text. Which one is asked for stands in the kit's book: `"answer"` of
//! `kit-meta/anlam/kancalar/ti.json` for the moments, of `game.json` there for the `game_…` procedures.
//!
//! What a moment asks for reaches the block as lines before it ([`Moment::marks`]), put there by the reader of records
//! (`uw_decomp::records::form`), which knows the moment.

use std::collections::HashSet;

use super::syntax::{Kind, Stmt};
use super::tidy::Exact;
use super::{Arg, Native, Op, REG0};

/// What the game asks a procedure or a moment for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// `handed`: it is read from the trigger's result; else from `reg0` alone
    Number { handed: bool },
    /// `ready`: the text stands in `s0` and the trigger's result says that it does; else the result is the text itself
    Text { ready: bool },
    Nothing,
}

/// What the game asks one of its own procedures for, as far as the kit tells. `None`: it does not, or the procedure is
/// not the game's to call.
pub fn of_script(script: &str) -> Option<Asked> {
    static BOOK: std::sync::OnceLock<std::collections::HashMap<String, Asked>> = std::sync::OnceLock::new();
    let book = BOOK.get_or_init(|| {
        let read: std::collections::HashMap<String, serde_json::Value> = serde_json::from_str(include_str!("../../../../kit-meta/anlam/kancalar/game.json")).expect("game.json has a test");
        let asked = |about: &serde_json::Value| {
            let from = |channel: &str| about["motor_bekler"].as_array().is_some_and(|all| all.iter().any(|one| one["kanal"] == channel));
            Some(match about["answer"].as_str()? {
                "number" => Asked::Number { handed: from("set_trigger_result") },
                "text" => Asked::Text { ready: from("set_trigger_result") && !from("result_string") },
                _ => Asked::Nothing,
            })
        };
        read.into_iter().filter_map(|(name, about)| Some((name, asked(&about)?))).collect()
    });
    let name = script.strip_prefix("script_").unwrap_or(script).to_lowercase();
    // what was seen in the game of a procedure the kit does not know
    let seen = || crate::lower::kit::engine_hook(&name).filter(|hook| hook.channels == ["trigger_result"]).map(|_| Asked::Number { handed: true });
    book.get(&name).copied().or_else(seen)
}

const MARK: &str = " = moment_";

/// The lines that say what a moment asks for. `place`: which of the values it hands over it takes back, from 1; 0 when
/// it only asks for a `result`; `None` when it asks for nothing. `names`: what the block calls those values.
pub fn marks(place: Option<usize>, names: &[String]) -> String {
    let mut out = format!("var reg0{MARK}{}\n", place.map_or("silent".to_owned(), |place| format!("asks_{place}")));
    for (n, name) in names.iter().enumerate().filter(|(_, name)| *name != "_") {
        out.push_str(&format!("var {name}{MARK}gives_{}\n", n + 1));
    }
    out
}

fn mark(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("var ")?.split_once(MARK).filter(|(name, _)| !name.contains(','))
}

/// The text without such lines, as the game's own blocks are known by.
pub fn unmarked(text: &str) -> &str {
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('\n').filter(|(line, _)| mark(line).is_some()) {
        rest = after;
    }
    rest
}

/// The statements without such lines.
pub(super) fn without_marks(mut stmts: Vec<Stmt>) -> Vec<Stmt> {
    let is_mark = |word: &str| word.starts_with(&MARK[3..]);
    stmts.retain(|stmt| !matches!(&stmt.kind, Kind::Var(told) if told.iter().any(|(_, word)| is_mark(word))));
    stmts
}

/// Does the line give `name` a value of its own?
fn is_changed(line: &str, name: &str) -> bool {
    line.trim_start().strip_prefix(name).is_some_and(|rest| {
        let sign = rest.trim_start().trim_start_matches(['+', '-', '*', '/', '%']);
        rest.starts_with([' ', '=']) && sign.starts_with('=') && !sign.starts_with("==")
    })
}

/// The names of a block that are given values and never asked for, each with its first line from 0.
pub fn never_asked(text: &str) -> Vec<(usize, &str)> {
    let mut out: Vec<(usize, &str)> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim_start();
        let name = &line[..line.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(line.len())];
        // a register is seen by whoever comes next, and what the game hands over was not the modder's to ask for
        let register = ["reg", "pos", "s"].iter().any(|kind| name.strip_prefix(kind).is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_digit())));
        if register || name.is_empty() || line.contains("= trigger.param_") || !is_changed(line, name) || out.iter().any(|(_, known)| *known == name) {
            continue;
        }
        let marked = text.lines().any(|line| mark(line).is_some_and(|(known, _)| known == name));
        let asked = text.lines().any(|line| {
            let line = line.trim_start();
            let after = if is_changed(line, name) { line.split_once('=').map_or("", |(_, value)| value) } else { line };
            // `party(5)` runs what the mod's own `party` holds
            let runs = |held: &str| after.match_indices(held).any(|(at, _)| after[at + held.len()..].starts_with('(') && !after[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.'));
            !line.starts_with("var ") && (super::write::says(after, name) || name.strip_suffix(crate::pascal::names::OWN).is_some_and(runs))
        });
        if !marked && !asked {
            out.push((n, name));
        }
    }
    out
}

/// What the block being read is asked for, and which of its names hold it.
#[derive(Debug, Clone, Default)]
pub(super) struct Asks {
    pub what: Option<Asked>,
    /// a moment, not a procedure
    moment: bool,
    /// which of the moment's values it takes back
    place: Option<usize>,
    /// what the block's head calls the values, by their places
    names: Vec<(String, usize)>,
    /// locals that hold the value the game takes back
    held: HashSet<String>,
    /// what the game's own lines call the text they answer with: `game.result_string = words`
    pub words: Option<String>,
    /// and the number: `game.trigger_result = limit`
    answered: HashSet<String>,
    /// the block hands over the trigger's result in words of its own
    by_hand: bool,
    /// the lines of the game's own block this one was made from: nothing is woven into them, and nobody is blamed
    theirs: HashSet<String>,
}

impl Asks {
    /// The game's own text, read back when it is written down, is as it is: there nothing is asked for.
    pub fn new(native: &Native, text: &str, script: Option<&str>, exact: &Exact) -> Asks {
        if native.is_strict() { Asks::told(text, script, exact) } else { Asks::default() }
    }

    fn told(text: &str, script: Option<&str>, exact: &Exact) -> Asks {
        let mut out = Asks { what: script.and_then(of_script), ..Asks::default() };
        for (name, said) in text.lines().map_while(mark) {
            if let Some(place) = said.strip_prefix("gives_").and_then(|n| n.parse().ok()) {
                out.names.push((name.to_owned(), place));
                continue;
            }
            out.moment = true;
            out.place = said.strip_prefix("asks_").and_then(|n| n.parse().ok());
            out.what = Some(if out.place.is_some() { Asked::Number { handed: true } } else { Asked::Nothing });
        }
        if matches!(out.what, Some(Asked::Text { .. })) {
            out.words = text.lines().find_map(|line| line.trim().strip_prefix("game.result_string = ")).map(str::to_owned);
        }
        out.by_hand = text.contains("game.trigger_result") || text.contains("set_trigger_result");
        out.theirs = exact.made_from(unmarked(text));
        // the name the block answers by: `game.trigger_result = limit`
        if let (Some(Asked::Number { .. }), false) = (out.what, out.moment) {
            let given = |line: &str| line.strip_prefix("game.trigger_result = ").or_else(|| line.strip_prefix("return ")).map(str::to_owned);
            let is_name = |name: &String| name != "reg0" && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            out.answered = text.lines().map(str::trim).filter_map(given).filter(is_name).collect();
        }
        out
    }

    pub fn is_theirs(&self, line: &str) -> bool {
        self.theirs.contains(line.trim())
    }

    /// The value the operations of one line leave for the game to take back.
    pub fn given(&mut self, native: &Native, ops: &[Op], theirs: bool) -> Option<Arg> {
        let place = self.place.filter(|place| *place > 0)?;
        let mut out = None;
        for op in ops {
            let Some(Arg::Str(local)) = output(native, op) else { continue };
            let Some(name) = local.strip_prefix(':') else { continue };
            if !self.held.contains(name) {
                // `damage := trigger.param_3`: from here on it is that value
                let named = self.names.iter().any(|(known, n)| known == name && *n == place);
                if fetched(native, op) == Some(place) && (named || !self.by_hand) {
                    self.held.insert(name.to_owned());
                }
                continue;
            }
            if !theirs {
                out = Some(Arg::Str(local.clone()));
            }
        }
        out
    }

    /// A change of something the game only tells, which nothing after it asks for: the operation, and what to say.
    pub fn idle(&self, native: &Native, ops: &[Op]) -> Option<(usize, String)> {
        // does it stand inside a loop?
        let looped = |at: usize| {
            let mut closed = 0;
            for op in ops[..at].iter().rev() {
                let loops = native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_"));
                if op.code == native.codes.try_end {
                    closed += 1;
                } else if loops || op.code == native.codes.try_begin {
                    if closed == 0 && loops {
                        return true;
                    }
                    closed = usize::saturating_sub(closed, 1);
                }
            }
            false
        };
        let camel = |name: &str| crate::pascal::camel(name, false);
        for (name, n) in self.names.iter().filter(|(_, n)| self.place != Some(*n)) {
            let local = Arg::Str(format!(":{name}"));
            let Some(last) = ops.iter().rposition(|op| output(native, op) == Some(&local) && fetched(native, op).is_none()) else { continue };
            // in a loop the next round may ask
            if ops[last + 1..].iter().any(|op| op.args.contains(&local)) || looped(last) {
                continue;
            }
            let taken = self.names.iter().find(|(_, n)| self.place == Some(*n));
            let instead = match (taken, self.place) {
                (Some((taken, _)), _) => format!("; what the game takes back here is `{}`", camel(taken)),
                (None, Some(_)) => "; what the game takes back here is `result`".to_owned(),
                (None, None) => format!("; to keep it, give it to a variable of the whole mod, or change the thing itself: `{}.… := …`", camel(name)),
            };
            return Some((last, format!("`{}` is value {n} of what the game tells you here, and changing it does nothing{instead}", camel(name))));
        }
        None
    }

    /// Is it one of the names that hold the value the game takes back?
    pub fn holds(&self, name: &str) -> bool {
        self.held.contains(name) || self.answered.contains(name)
    }

    /// `result` is given where the game asks for nothing.
    pub fn no_result(&self, script: Option<&str>) -> String {
        if self.moment {
            "the game asks for no `result` at this moment, so giving one does nothing; to keep a number for later lines, tell a variable: `var n: integer;` and `n := …;`".to_owned()
        } else {
            format!("the game asks `{}` for no `result`, so giving one does nothing", crate::pascal::camel(script.unwrap_or_default(), true))
        }
    }
}

/// A text is given to `result` where nobody told what is asked for.
pub(super) fn no_text(script: Option<&str>) -> String {
    match script {
        Some(name) if !name.starts_with("game_") => {
            let name = crate::pascal::camel(name, true);
            format!("`{name}` answers with a number, and this is a text; one that answers with a text says so: `function {name}: text;`")
        }
        _ => "`result` is a number, and this is a text; keep it in a variable: `var words: text;` and `words := '…';`".to_owned(),
    }
}

/// `function GameGetPartySpeedMultiplier(p: Party): real;`: the game would get the thousandths.
pub(super) fn not_a_real(script: &str, stmts: &[Stmt]) -> Option<String> {
    let real = stmts.iter().any(|stmt| matches!(&stmt.kind, Kind::Var(told) if told.iter().any(|(name, kind)| name == "result" && kind == "real")));
    (real && matches!(of_script(script)?, Asked::Number { .. })).then(|| {
        let name = crate::pascal::camel(script, true);
        format!("the game asks `{name}` for a whole number: write `function {name}(…): integer;`, and `round(…)` where a fraction is worked out")
    })
}

/// May anything after the operation `at` read what it left in `reg0`: another operation, a text that shows it, or a
/// procedure asked while it is still there? What that one reads is not looked at: the game's own leave numbers for each
/// other like this.
pub(super) fn is_read_after(native: &Native, ops: &[Op], at: usize) -> bool {
    let shows = |text: &str| ["{reg0}", "{reg0?", "{reg0/"].iter().any(|mark| text.contains(mark));
    let reads = |op: &Op| {
        if op.code == native.codes.call_script {
            return true;
        }
        // `val_add` and its like read what they change
        let own = usize::from(native.op_of(op.code).is_some_and(|info| info.lhs));
        op.args[own.min(op.args.len())..].iter().any(|arg| match arg {
            Arg::Int(n) => *n == REG0,
            Arg::Str(text) => shows(text) || native.atlas.resolve_ref(text).and_then(|(_, entry)| entry.value.get(1)?.as_str()).is_some_and(shows),
        })
    };
    let is_loop = |op: &Op| native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_for_"));
    // a new value given in a branch counts to the end of that branch
    let (mut depth, mut lost) = (0i32, None);
    for op in &ops[at + 1..] {
        if op.code == native.codes.try_begin || is_loop(op) {
            depth += 1;
        } else if op.code == native.codes.else_try || op.code == native.codes.try_end {
            lost = lost.filter(|from| *from < depth);
            depth -= i32::from(op.code == native.codes.try_end);
        } else if lost.is_none() {
            if reads(op) {
                return true;
            }
            if output(native, op) == Some(&Arg::Int(REG0)) {
                lost = Some(depth);
            }
        }
    }
    // the next round of a loop around it may read it
    let mut closed = 0;
    for (n, op) in ops[..at].iter().enumerate().rev() {
        if op.code == native.codes.try_end {
            closed += 1;
        } else if op.code == native.codes.try_begin || is_loop(op) {
            if closed == 0 && is_loop(op) {
                return ops[n..at].iter().any(reads);
            }
            closed = i32::max(closed - 1, 0);
        }
    }
    false
}

/// `function GameGetPartySpeedMultiplier(p: Party): text;`: that is another procedure, which the game never calls.
pub(super) fn not_a_text(script: &str) -> Option<String> {
    let (name, _) = super::text_answer(script)?;
    matches!(of_script(name)?, Asked::Number { .. }).then(|| {
        let name = crate::pascal::camel(name, true);
        format!("the game asks `{name}` for a number, not for a text: write `function {name}(…): integer;`")
    })
}

/// A value as a text shows it: `5` as it is, `{Player.gold}` between braces.
pub(super) fn quoted(shown: &str) -> String {
    let shown = shown.trim();
    if shown.contains(['"', '…']) {
        return "…".to_owned();
    }
    if shown.bytes().all(|b| b.is_ascii_digit() || b == b'.') { shown.to_owned() } else { format!("{{{shown}}}") }
}

/// The place an operation leaves its value in.
pub(super) fn output<'o>(native: &Native, op: &'o Op) -> Option<&'o Arg> {
    // `global_lhs`: `val_add` and its like, which change what is there
    native.op_of(op.code).filter(|info| info.lhs || info.global_lhs)?;
    op.args.first()
}

/// Which value of the moment the operation asks for.
fn fetched(native: &Native, op: &Op) -> Option<usize> {
    let rest = native.op_of(op.code)?.name.strip_prefix("store_trigger_param")?;
    match (rest.strip_prefix('_'), op.args.get(1)) {
        (Some(n), _) => n.parse().ok(),
        (None, Some(Arg::Int(n))) => usize::try_from(*n).ok(),
        _ => None,
    }
}

/// What `ops` leave in `reg0`, said as shortly as it can be.
pub(super) fn left(native: &Native, ops: &[Op]) -> Arg {
    match ops.last() {
        Some(Op { code, args }) if *code == native.codes.assign && args.first() == Some(&Arg::Int(REG0)) => args[1].clone(),
        _ => Arg::Int(REG0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_nobody_asks_for_is_found() {
        assert_eq!(never_asked("var a = troop\na = 5\na += 1\nb = 2\nmessage(\"{b}\")\nreg0 = 1\nc = trigger.param_1\nx.y = 3"), [(1, "a")]);
        let marks = marks(Some(1), &["damage".to_owned()]);
        assert!(never_asked(&format!("{marks}damage = 5\nn = 1\nwho.run(n)")).is_empty());
    }

    #[test]
    fn the_mark_is_no_line_of_the_block() {
        let text = format!("{}var a = troop\n", marks(Some(3), &["_".to_owned(), "a".to_owned(), "damage".to_owned()]));
        assert_eq!(text, "var reg0 = moment_asks_3\nvar a = moment_gives_2\nvar damage = moment_gives_3\nvar a = troop\n");
        assert_eq!(unmarked(&text), "var a = troop\n");
        assert_eq!(without_marks(super::super::syntax::parse(&text, true).unwrap()).len(), 1);
        let asks = Asks::told(&text, None, &Exact::default());
        assert_eq!((asks.what, asks.place, asks.names.len()), (Some(Asked::Number { handed: true }), Some(3), 2));
    }

    #[test]
    fn the_kit_tells_which_answer_is_asked_for() {
        assert_eq!(of_script("game_get_money_text"), Some(Asked::Text { ready: false }));
        assert_eq!(of_script("game_get_quest_note"), Some(Asked::Text { ready: true }));
        assert_eq!(of_script("game_get_party_speed_multiplier"), Some(Asked::Number { handed: true }));
        assert_eq!(of_script("game_get_cheat_mode"), Some(Asked::Number { handed: false }));
        assert_eq!(of_script("game_on_disembark"), Some(Asked::Nothing));
        assert_eq!((of_script("game_event_buy_item"), of_script("pay")), (None, None));
    }
}
