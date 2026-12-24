//! What a procedure is given beyond a plain value: one that may be left out (`much: integer := 100`), one that comes
//! back (`var mine: integer`), and a procedure itself (`judge: Judge`, of `type Judge = function(who: Troop): integer`).
//!
//! The game hands a script numbers and gets one back, in `reg0`. What comes back besides goes through registers the
//! game never uses, set as the last thing a procedure does and read as the first thing after its call. A procedure as
//! a value is the number of its script.

use super::super::words::type_meant;
use super::super::Native;
use super::{is_script_head, said_type, syntax, Arg, Block, Error, Expr, Kind, Op, Res, Stmt, REG0};
use crate::pascal::names::as_said;
use crate::pascal::camel;

/// Registers no code and no text of the game names.
const BACK: [i64; 16] = [33, 34, 35, 36, 37, 38, 40, 42, 43, 44, 45, 50, 52, 54, 56, 62];

/// Around a place something comes back to: its value, and which of [`Block::backs`] it is.
const BACK_TO: &str = "#back";
/// Before the kind of a procedure that is run through a variable.
const RUN: &str = "#run_";
/// What a kind of procedures is called in the plain text: `called_troop_and_integer_to_integer`.
const CALLED: &str = "called_";
/// In place of what one takes that takes nothing.
const ALONE: &str = "alone";

type Args = Vec<(Option<String>, Expr)>;

/// What was told of a value a procedure takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    pub name: String,
    /// what it is when it is left out, as written
    pub without: Option<String>,
}

impl Given {
    /// `given much = 100`, `given mine`: a line of the plain text.
    pub fn of(line: &str) -> Option<Given> {
        let rest = line.trim().strip_prefix("given ")?;
        let (name, without) = rest.split_once('=').map_or((rest, None), |(name, value)| (name, Some(value.trim().to_owned())));
        Some(Given { name: name.trim().to_owned(), without })
    }

    /// Is it this one, as the procedure or as its callers say it? (`names` of the mod's is `names__own` inside)
    fn is(&self, name: &str) -> bool {
        as_said(&self.name) == as_said(name)
    }
}

/// The name in the plain text of a kind of procedures that take these and answer with that.
pub fn called(takes: &[String], answers: Option<&str>) -> String {
    let answers = answers.map(|kind| format!("_to_{kind}")).unwrap_or_default();
    format!("{CALLED}{}{answers}", if takes.is_empty() { ALONE.to_owned() } else { takes.join("_and_") })
}

pub fn is_called(kind: &str) -> bool {
    kind.starts_with(CALLED)
}

/// What such procedures take and answer with.
pub(super) fn apart(kind: &str) -> Option<(Vec<&str>, Option<&str>)> {
    let kind = kind.strip_prefix(CALLED)?;
    let (takes, answers) = kind.split_once("_to_").map_or((kind, None), |(takes, answers)| (takes, Some(answers)));
    Some((if takes == ALONE { Vec::new() } else { takes.split("_and_").collect() }, answers))
}

/// `function(Troop): integer`
pub(super) fn shown(kind: &str) -> Option<String> {
    let (takes, answers) = apart(kind)?;
    let takes = if takes.is_empty() { String::new() } else { format!("({})", takes.into_iter().map(said_type).collect::<Vec<_>>().join("; ")) };
    Some(match answers {
        Some(answers) => format!("function{takes}: {}", said_type(answers)),
        None => format!("procedure{takes}"),
    })
}

fn is_number(kind: &str) -> bool {
    matches!(kind, "integer" | "number" | "boolean") || is_called(kind)
}

fn same(a: &str, b: &str) -> bool {
    is_number(a) && is_number(b) || type_meant(a) == type_meant(b)
}

/// Is a procedure run in it through a variable?
pub(super) fn is_run(name: &str) -> bool {
    name.starts_with(RUN)
}

/// What such a call takes, the procedure first, and answers with.
pub(super) fn run_kind(name: &str) -> Option<(Vec<&str>, Option<&str>)> {
    apart(name.strip_prefix(RUN)?)
}

impl Native<'_> {
    /// Tells what may be left out of a script's values and what comes back, and whether it answers.
    pub fn set_given(&mut self, name: &str, given: Vec<Given>, answers: bool) {
        let key = name.to_lowercase();
        if answers { self.answering.insert(key.clone()) } else { self.answering.remove(&key) };
        if given.is_empty() { self.given.remove(&key) } else { self.given.insert(key, given) };
    }

    pub(super) fn given_of(&self, script: &str) -> &[Given] {
        self.given.get(&script.to_lowercase()).map_or(&[], Vec::as_slice)
    }

    fn without(&self, script: &str, name: &str) -> Option<&str> {
        self.given_of(script).iter().find(|given| given.is(name))?.without.as_deref()
    }

    /// The register a value comes back in.
    fn back(&self, script: &str, name: &str) -> Option<i64> {
        let at = self.given_of(script).iter().filter(|given| given.without.is_none()).position(|given| given.is(name))?;
        BACK.get(at).copied()
    }

    /// How many values must be said.
    pub(super) fn needs(&self, script: &str) -> Option<usize> {
        Some(self.script_params(script)?.iter().filter(|name| self.without(script, name).is_none()).count())
    }

    /// How a value is told in a message: `much: integer := 100`.
    pub(super) fn left_out(&self, script: &str, name: &str) -> String {
        self.without(script, name).map(|value| format!(" := {value}")).unwrap_or_default()
    }

    /// The kind of procedures a script is one of.
    pub(super) fn called_like(&self, script: &str) -> Option<String> {
        let key = script.to_lowercase();
        let params = self.script_params(script)?;
        let kinds = self.script_kinds.get(&key);
        let takes: Vec<String> = (0..params.len()).map(|n| kinds.and_then(|kinds| kinds.get(n)?.clone()).filter(|kind| !is_called(kind)).unwrap_or_else(|| "integer".to_owned())).collect();
        let answers = self.returns.get(&key).cloned().or_else(|| self.answering.contains(&key).then(|| "integer".to_owned()));
        Some(called(&takes, answers.as_deref()))
    }
}

impl Block<'_, '_> {
    /// Is it a variable of the block, with a value or not yet?
    pub(super) fn is_local(&self, name: &str) -> bool {
        self.is_set(name) || self.told.contains_key(name) || self.numbers.contains(name)
    }

    /// The script a bare name is, when it is nothing else here.
    pub(super) fn names_script(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Name(name) if self.strict() && !self.is_local(name) && self.native.script_params(name).is_some() && self.name(name).is_err() => Some(name.clone()),
            Expr::Dot(head, name) if is_script_head(head) && self.native.script_params(name).is_some() => Some(name.clone()),
            _ => None,
        }
    }

    /// The kind of procedures a value is one of.
    pub(super) fn runs(&self, expr: &Expr) -> Res<Option<String>> {
        if self.names_script(expr).is_some() {
            return Ok(None);
        }
        let kind = match self.field_of(expr)? {
            Some(kind) => Some(kind),
            None => self.kind(expr),
        };
        Ok(kind.filter(|kind| is_called(kind)))
    }

    /// `expr`, of which `value` is what the block knows, where one of the procedures `kind` tells of belongs.
    pub(super) fn wanted(&self, kind: &str, expr: &Expr, value: Expr) -> Res<Expr> {
        let Some((takes, answers)) = apart(kind) else { return Ok(value) };
        let belongs = || format!("a `{}` belongs here", shown(kind).unwrap_or_default());
        let Some(script) = self.names_script(expr) else {
            let none = matches!(self.fold(&value), Some(-1));
            let other = self.kind(&value).filter(|got| !is_called(got) && got != "script");
            return match other {
                _ if none => Ok(value),
                Some(got) => Err(format!("{}, and this is a {}", belongs(), super::said_kind(&got))),
                None if self.fold(&value).is_some() || matches!(value, Expr::Text(_)) => Err(format!("{}: the name of a procedure, or `none`", belongs())),
                None => match self.kind(&value) {
                    Some(got) if is_called(&got) && !apart(&got).is_some_and(|(has, gives)| fits(&takes, answers, &has, gives)) => Err(format!("{}, and this is a `{}`", belongs(), shown(&got).unwrap_or_default())),
                    _ => Ok(value),
                },
            };
        };
        let called = camel(&script, true);
        if let Some(given) = self.native.given_of(&script).iter().find(|given| given.without.is_none()) {
            return Err(format!("`{called}` gives `{}` back, and one that is kept or handed on cannot; let it answer with `result`", camel(&given.name, false)));
        }
        if self.native.text_of(&script).is_some() {
            return Err(format!("`{called}` answers with a text, and one that is kept or handed on cannot"));
        }
        let own = self.native.called_like(&script).unwrap_or_default();
        // what the game's own take and answer is not told
        let told = self.native.script_kinds.contains_key(&script.to_lowercase());
        let has = apart(&own).unwrap_or_default();
        if has.0.len() != takes.len() || told && !fits(&takes, answers, &has.0, has.1) {
            return Err(format!("{}, and `{called}` is a `{}`", belongs(), shown(&own).unwrap_or_default()));
        }
        Ok(Expr::Dot(Box::new(Expr::Name("script".to_owned())), script))
    }

    /// `judge(who)`: a procedure run through what holds it.
    pub(super) fn through(&self, kind: &str, callee: &Expr, value: Expr, args: Args) -> Res<Expr> {
        let (takes, _) = apart(kind).unwrap_or_default();
        if args.len() != takes.len() {
            let called = if let Expr::Name(name) = callee { camel(name, false) } else { "this".to_owned() };
            return Err(format!("`{called}` is a `{}`, and here {} given", shown(kind).unwrap_or_default(), if args.len() == 1 { "1 is".to_owned() } else { format!("{} are", args.len()) }));
        }
        for (told, (label, arg)) in takes.iter().zip(&args) {
            if label.is_some() {
                return Err("here the values are given in their order, without names".to_owned());
            }
            if let Some(got) = self.plainly(arg).filter(|got| *got != "integer" && !same(told, if got == "string" { "text" } else { got })) {
                return Err(format!("a {} belongs here, and this is a {}", said_type(told), super::said_kind(&got)));
            }
        }
        Ok(Expr::Call(Box::new(Expr::Name(format!("{RUN}{kind}"))), std::iter::once((None, value)).chain(args).collect()))
    }

    /// The values of a call, `said` as they are written: what was left out is filled in, and what comes back is marked.
    pub(super) fn all_given(&self, script: &str, said: &[&Expr], mut args: Args) -> Res<Args> {
        let native = self.native;
        let Some(params) = native.script_params(script) else { return Ok(args) };
        let kinds = native.script_kinds.get(&script.to_lowercase());
        let kind = |n: usize| kinds.and_then(|kinds| kinds.get(n)?.as_deref());
        if native.given_of(script).is_empty() && !(0..params.len()).any(|n| kind(n).is_some_and(is_called)) {
            return Ok(args);
        }
        let mut taken = vec![false; params.len()];
        for (n, (label, arg)) in args.iter_mut().enumerate() {
            let at = match label {
                Some(label) => params.iter().position(|name| name == label),
                None => (n..params.len()).find(|at| !taken[*at]),
            };
            // what is wrong with these is told where the call is made
            let Some(at) = at else { return Ok(args) };
            taken[at] = true;
            if let Some(kind) = kind(at).filter(|kind| is_called(kind)) {
                *arg = self.wanted(kind, said[n], arg.clone())?;
            }
            if native.back(script, &params[at]).is_some() && !matches!(arg, Expr::Call(callee, _) if matches!(&**callee, Expr::Name(name) if name == BACK_TO)) {
                self.can_take(script, &params[at], kind(at), said[n], arg)?;
                let mut backs = self.backs.borrow_mut();
                backs.push(said[n].clone());
                *arg = Expr::Call(Box::new(Expr::Name(BACK_TO.to_owned())), vec![(None, arg.clone()), (None, Expr::Int(backs.len() as i64 - 1))]);
            }
        }
        if params.iter().zip(&taken).any(|(name, taken)| !taken && native.without(script, name).is_none()) {
            return Ok(args);
        }
        for (at, name) in params.iter().enumerate().filter(|(at, _)| !taken[*at]) {
            if let Some(value) = native.without(script, name) {
                args.push((Some(name.clone()), self.value_left_out(name, kind(at), value)?));
            }
        }
        Ok(args)
    }

    /// Can what comes back as `name` be put into `place`?
    fn can_take(&self, script: &str, name: &str, kind: Option<&str>, place: &Expr, value: &Expr) -> Res<()> {
        let what = || format!("`{}` of `{}`", camel(name, false), camel(script, true));
        let holds = match place {
            Expr::Name(name) => {
                self.is_local(name) || self.native.atlas.global(name).is_some() || self.field_of(place)?.is_some() || self.name(name).is_err() && self.names_script(place).is_none()
            }
            Expr::Dot(object, word) => !self.atom_is_plain(object, word),
            Expr::Slot(..) => true,
            _ => false,
        };
        if !holds {
            return Err(format!("{} comes back, so a variable stands here, not a value", what()));
        }
        fn asks(expr: &Expr) -> bool {
            match expr {
                Expr::Call(..) => true,
                Expr::Dot(object, _) => asks(object),
                Expr::Slot(object, at) | Expr::Bin(_, object, at) => asks(object) || asks(at),
                _ => false,
            }
        }
        if asks(place) {
            return Err(format!("{} comes back; say in a line before whose it is, and give that: `place := Find(5);`", what()));
        }
        let Some(kind) = kind else { return Ok(()) };
        let real = self.real(value, false)?.1 == super::real::Of::Real;
        let unknown = matches!(place, Expr::Name(name) if self.name(name).is_err() && !self.is_local(name));
        if real != (kind == "real") && !unknown {
            let (is, has) = if real { ("a whole number", "a `real`") } else { ("a `real`", "a whole number") };
            return Err(format!("{} is {is}, and the variable it comes back to is {has}; both have to be the same", what()));
        }
        match self.plainly(value) {
            Some(got) if !unknown && !same(kind, if got == "string" { "text" } else { &got }) && kind != "real" => Err(format!("{} is a {}, and the variable it comes back to is a {}", what(), said_type(kind), super::said_kind(&got))),
            _ => Ok(()),
        }
    }

    /// What a value is when nothing is said: the same everywhere, whatever the names of the caller mean.
    fn value_left_out(&self, name: &str, kind: Option<&str>, text: &str) -> Res<Expr> {
        let wrong = || format!("what `{}` is when it is left out is a number, a text, a thing of the game or a constant", camel(name, false));
        let value = syntax::parse_value(text, self.native.atlas.speaks()).ok_or_else(wrong)?;
        if let Some(kind) = kind.filter(|kind| is_called(kind)) {
            return self.wanted(kind, &value, value.clone());
        }
        self.settled_value(&value).ok_or_else(wrong)
    }

    fn settled_value(&self, value: &Expr) -> Option<Expr> {
        let kit = |reference: String| Expr::Call(Box::new(Expr::Name("kit".to_owned())), vec![(None, Expr::Text(reference))]);
        Some(match value {
            Expr::Int(_) | Expr::Real(_) | Expr::Text(_) => value.clone(),
            Expr::Name(name) if name == "true" || name == "false" => Expr::Int(i64::from(name == "true")),
            Expr::Name(name) => match self.native.constant(name)? {
                Arg::Int(n) if self.native.is_real_constant(name) => Expr::Real(n),
                Arg::Int(n) => Expr::Int(n),
                Arg::Str(reference) => kit(reference),
            },
            Expr::Dot(head, name) => match &**head {
                Expr::Name(head) => match self.native.reference(head, name)?.ok()? {
                    Arg::Str(reference) => kit(reference),
                    number => Expr::Int(match number {
                        Arg::Int(n) => n,
                        Arg::Str(_) => return None,
                    }),
                },
                _ => return None,
            },
            Expr::Bin(sign, a, b) => Expr::Bin(sign, Box::new(self.settled_value(a)?), Box::new(self.settled_value(b)?)),
            _ => return None,
        })
    }

    /// A value a call hands over without its mark, and where it comes back to.
    pub(super) fn unmarked(arg: &Expr) -> (&Expr, Option<usize>) {
        match arg {
            Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == BACK_TO) => match args.as_slice() {
                [(_, value), (_, Expr::Int(at))] => (value, Some(*at as usize)),
                _ => (arg, None),
            },
            _ => (arg, None),
        }
    }

    /// The mark around a value in thousandths.
    pub(super) fn marked_again(value: Expr, mark: usize) -> Expr {
        Expr::Call(Box::new(Expr::Name(BACK_TO.to_owned())), vec![(None, value), (None, Expr::Int(mark as i64))])
    }

    /// A variable something comes back to need not have a value before.
    pub(super) fn before_it(&self, value: &Expr) -> Expr {
        match value {
            Expr::Name(name) if self.name(name).is_err() => Expr::Int(0),
            value => value.clone(),
        }
    }

    /// Right before a call: which place of a list, or whose field, a value comes back to is settled now. The call may
    /// change what says so.
    pub(super) fn settle_backs(&mut self, backs: &[(String, usize)]) -> Res<()> {
        for (_, at) in backs {
            let mut place = self.backs.borrow()[*at].clone();
            self.settle(&mut place, true)?;
            self.backs.borrow_mut()[*at] = place;
        }
        Ok(())
    }

    fn settle(&mut self, place: &mut Expr, whole: bool) -> Res<()> {
        match place {
            Expr::Slot(object, at) => {
                self.settle(object, false)?;
                if !matches!(**at, Expr::Int(_)) {
                    **at = self.kept_apart(at)?;
                }
            }
            Expr::Dot(object, _) => self.settle(object, false)?,
            Expr::Name(name) if !whole && self.is_local(name) => *place = self.kept_apart(place)?,
            _ => {}
        }
        Ok(())
    }

    fn kept_apart(&mut self, value: &Expr) -> Res<Expr> {
        let Arg::Str(kept) = self.temp() else { return Ok(value.clone()) };
        let kept = Expr::Name(kept.trim_start_matches(':').to_owned());
        self.line(&Stmt { line: self.at, kind: Kind::Set(kept.clone(), value.clone()) })?;
        Ok(kept)
    }

    /// Right after a call: each value into its place.
    pub(super) fn take_back(&mut self, script: &str, backs: &[(String, usize)]) -> Res<()> {
        for (name, at) in backs {
            let Some(register) = self.native.back(script, name) else { continue };
            let place = self.backs.borrow()[*at].clone();
            let mut value = Expr::Name(format!("reg{register}"));
            let key = script.to_lowercase();
            let at = self.native.script_params(script).and_then(|params| params.iter().position(|param| param == name));
            if at.and_then(|at| self.native.script_kinds.get(&key)?.get(at)?.as_deref()) == Some("real") {
                value = super::real::is_real(value);
            }
            self.line(&Stmt { line: self.at, kind: Kind::Set(place, value) })?;
        }
        Ok(())
    }

    /// The end of a procedure: what comes back goes where its caller looks for it.
    pub(super) fn hand_back(&mut self, script: &str) -> Result<(), Error> {
        let native = self.native;
        let first = |message| Error { line: 1, message, judged: true };
        let kinds = native.script_kinds.get(&script.to_lowercase());
        for (at, name) in native.script_params(script).unwrap_or_default().iter().enumerate() {
            if let Some(value) = native.without(script, name) {
                let kind = kinds.and_then(|kinds| kinds.get(at)?.as_deref());
                self.value_left_out(name, kind, value).map_err(first)?;
            }
        }
        let backs: Vec<&Given> = native.given_of(script).iter().filter(|given| given.without.is_none()).collect();
        let Some(one) = backs.first() else { return Ok(()) };
        if backs.len() > BACK.len() {
            return Err(first(format!("only {} values can come back from one procedure", BACK.len())));
        }
        self.ats.resize(self.ops.len(), self.at);
        if let Some(at) = self.may_stop() {
            return Err(Error { line: self.ats[at], message: format!("`{}` comes back at the end, and this line may end the procedure before; ask with `if not … then exit;`", camel(&one.name, false)), judged: true });
        }
        for given in backs {
            let register = native.back(script, &given.name).unwrap_or_default();
            let value = self.name(&given.name).map_err(first)?;
            self.push(native.codes.assign, vec![Arg::Int(REG0 + register), value]);
        }
        Ok(())
    }

    /// The first operation outside all blocks that can end the script.
    fn may_stop(&self) -> Option<usize> {
        self.stops_at(&self.ops)
    }

    pub(super) fn stops_at(&self, ops: &[Op]) -> Option<usize> {
        let codes = &self.native.codes;
        let mut depth = 0i32;
        ops.iter().position(|Op { code, args }| {
            let Some(info) = self.native.op_of(*code) else { return false };
            if *code == codes.try_end {
                depth -= 1;
            } else if info.name.starts_with("try_") {
                depth += 1;
            }
            depth == 0 && (info.can_fail || *code == codes.call_script && matches!(args.first(), Some(Arg::Str(script)) if self.native.can_stop.contains(script)))
        })
    }
}

/// May one that takes `has` and answers with `gives` stand where these are asked for?
fn fits(takes: &[&str], answers: Option<&str>, has: &[&str], gives: Option<&str>) -> bool {
    takes.len() == has.len() && takes.iter().zip(has).all(|(a, b)| same(a, b)) && answers.is_none_or(|answers| gives.is_some_and(|gives| same(answers, gives)))
}
