//! Numbers with a fraction. The game has whole numbers only, so a `real` is kept as its thousandths: `1.5` is 1500.
//! Before a line is compiled, what is a `real` in it is found and the thousandths are put in and taken out where they
//! have to be; what is left are whole numbers like any other.
//!
//! The operations of the game that take or give a fraction (`p.x`, `sqrt`) count in what
//! `set_fixed_point_multiplier` was last given. A line that hands them a `real` sets it to 1000 first, and puts back
//! what this block had set before. A block that sets nothing itself counts everything it hands them the same way: beside
//! `p.x := 2.5`, `p.y := 3` is 3 and not three thousandths.

use std::borrow::Cow;

use super::super::words::{in_thousandths, Part};
use super::super::syntax::Stmt;
use super::{is_script_head, Arg, Block, Cond, Expr, Kind, Res, Role, Word, FIRST_NUMBER, FIRST_TEXT, REG0};
use crate::pascal::camel;

/// So many parts one is counted in.
pub const ONE: i64 = 1000;

/// Around a place that holds a `real`, and around a value that goes into one. No name of the modder's can be that.
const IS: &str = "#is";
const INTO: &str = "#into";

/// More than any `real` can be, in whole ones: with it added nothing is below zero, and a division rounds down.
/// (The game takes a number in its files for something else from 2^56 on.)
const FAR: i64 = 10_000_000_000_000;

/// What the modder's own lines let the game count in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Counts {
    In(i64),
    /// said on one way only, or by a value: the game is asked when it matters
    Asked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Of {
    Whole,
    /// what the game counts in `set_fixed_point_multiplier`: whole, until it meets a `real`
    Fixed,
    Real,
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(Box::new(Expr::Name(name.to_owned())), args.into_iter().map(|arg| (None, arg)).collect())
}

fn bin(sign: &'static str, a: Expr, b: Expr) -> Expr {
    Expr::Bin(sign, Box::new(a), Box::new(b))
}

/// The value at a place that holds a `real`.
pub(super) fn is_real(place: Expr) -> Expr {
    call(IS, vec![place])
}

/// A value on its way into one.
pub(super) fn into_real(value: Expr) -> Expr {
    call(INTO, vec![value])
}

/// Does the operation count this value of its own in fractions?
fn in_parts(op: &str, name: &str) -> bool {
    name.contains("fixed") || name.ends_with("_times_1000") || op.starts_with("set_shader_param_float") && !name.contains("name") || name == "angle" && op.ends_with("_floating")
}

/// The number as the modder writes it: `1.5`.
fn shown(n: i64) -> String {
    let digits = format!("{:03}", n.unsigned_abs() % ONE as u64);
    let digits = digits.trim_end_matches('0');
    format!("{}{}.{}", if n < 0 { "-" } else { "" }, n.unsigned_abs() / ONE as u64, if digits.is_empty() { "0" } else { digits })
}

fn said(value: &Expr) -> Option<String> {
    match value {
        Expr::Real(n) => Some(shown(*n)),
        Expr::Int(n) => Some(n.to_string()),
        Expr::Name(name) if !name.contains('.') => Some(camel(name, false)),
        Expr::Bin(sign @ ("+" | "-" | "*"), a, b) => {
            // `(a + b) * c` keeps its brackets
            let part = |value: &Expr| said(value).map(|text| if matches!(value, Expr::Bin(..)) { format!("({text})") } else { text });
            Some(format!("{} {sign} {}", part(a)?, part(b)?))
        }
        _ => None,
    }
}

/// `x` counts whole ones, and this is a fraction.
pub(super) fn too_fine(what: &str, value: &Expr) -> String {
    match value {
        Expr::Bin("/~", ..) => format!("{what} is a whole number, and `/` gives a fraction: divide with `div`, or write `round(…)`"),
        value => format!("{what} is a whole number; write `round({})`", said(value).unwrap_or_else(|| "…".to_owned())),
    }
}

impl<'n> Block<'n, '_> {
    /// Can anything here be a `real`? Most blocks need no second look.
    pub(super) fn has_fractions(&self, text: &str) -> bool {
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        self.native.has_reals()
            || self.native.words.counted.iter().any(|word| text.contains(&format!(".{word}")))
            || ["real", "/~", "sqrt", "sin", "cos", "tan", "round", "trunc"].iter().any(|word| text.contains(word))
            || text.match_indices('.').any(|(at, _)| digit(text[..at].chars().next_back()) && digit(text[at + 1..].chars().next()))
    }

    fn holds_real(&self, name: &str) -> bool {
        self.reals.contains(name) || !self.is_set(name) && self.native.is_real_constant(name)
    }

    /// Is what goes to the game or comes from it, where it counts in parts, a `real` here, though it is not said?
    fn as_units(&self, of: Of) -> bool {
        if of == Of::Real || self.multiplier.is_some() {
            return false;
        }
        self.mixed.set((self.mixed.get().0, true));
        self.units
    }

    /// `value` in thousandths.
    fn lifted(&self, (value, of): (Expr, Of)) -> Expr {
        match (of, value) {
            (Of::Whole, Expr::Int(n)) if n.checked_mul(ONE).is_some() => Expr::Int(n * ONE),
            (Of::Whole, value) => bin("*", value, Expr::Int(ONE)),
            (_, value) => value,
        }
    }

    /// [`Self::real`] as a `real`, whatever it is.
    fn as_real(&self, value: &Expr) -> Res<Expr> {
        self.real(value, true).map(|read| self.lifted(read))
    }

    /// One that has to be whole.
    fn whole(&self, what: &str, value: &Expr) -> Res<Expr> {
        match self.real(value, false)? {
            (_, Of::Real) => Err(too_fine(what, value)),
            (value, _) => Ok(value),
        }
    }

    /// The word of the game `object.word` is.
    fn word_of(&self, object: &Expr, word: &str, role: Role, given: usize) -> Option<&'n Word> {
        if let Expr::Name(head) = object
            && let Some(found) = self.native.words.plain_word(head, word, role, given)
        {
            return Some(found);
        }
        match self.member_there(self.kind(object).as_deref(), word, role, given) {
            Ok(super::Member::Word(found)) => Some(found),
            _ => None,
        }
    }

    /// Does the operation of `found` count its `part` in fractions?
    fn part_in_parts(&self, found: &Word, part: &Part) -> bool {
        let at = found.parts.iter().position(|other| other == part);
        at.and_then(|at| self.native.words.params.get(&found.op)?.get(at)).is_some_and(|name| in_parts(&found.op, name))
    }

    /// The values given to an operation of the game.
    fn handed(&self, op: &str, names: &[String], args: &[(Option<String>, Expr)]) -> Res<Vec<(Option<String>, Expr)>> {
        let one = |(n, (label, arg)): (usize, &(Option<String>, Expr))| {
            let name = label.as_deref().or_else(|| names.get(n).map(String::as_str)).unwrap_or("this value");
            if in_thousandths(name) {
                return Ok((label.clone(), self.as_real(arg)?));
            }
            let parts = in_parts(op, name);
            let read = self.real(arg, false)?;
            let read = if parts && self.as_units(read.1) { (self.as_real(arg)?, Of::Real) } else { read };
            let value = match read {
                (value, Of::Real) if parts => {
                    self.counts.set(true);
                    value
                }
                (_, Of::Real) => return Err(too_fine(&format!("`{}`", camel(name, false)), arg)),
                (value, _) => value,
            };
            Ok((label.clone(), value))
        };
        args.iter().enumerate().map(one).collect()
    }

    /// `value` with every `real` in it in thousandths, and what it is itself. `wanted`: it goes where a `real` goes, so
    /// what the game counts in parts is one too.
    pub(super) fn real(&self, value: &Expr, wanted: bool) -> Res<(Expr, Of)> {
        let same = || Ok((value.clone(), Of::Whole));
        let fixed = |value: Expr| {
            let real = wanted || self.as_units(Of::Fixed);
            if real {
                self.counts.set(true);
            }
            (value, if real { Of::Real } else { Of::Fixed })
        };
        match value {
            Expr::Real(n) => Ok((Expr::Int(*n), Of::Real)),
            Expr::Name(name) if self.holds_real(name) => Ok((value.clone(), Of::Real)),
            Expr::Int(_) | Expr::Text(_) | Expr::Name(_) => same(),
            Expr::Bin(sign, a, b) => {
                if *sign == "/~" {
                    let ((a, of_a), (b, of_b)) = (self.real(a, true)?, self.real(b, true)?);
                    if b == Expr::Int(0) {
                        return Err("nothing can be divided by 0".to_owned());
                    }
                    let a = self.lifted((a, of_a));
                    let a = if of_b == Of::Real { bin("*", a, Expr::Int(ONE)) } else { a };
                    return Ok((bin("/", a, b), Of::Real));
                }
                let (mut left, mut right) = (self.real(a, wanted)?, self.real(b, wanted)?);
                match (left.1, right.1) {
                    (Of::Real, Of::Fixed) => right = self.real(b, true)?,
                    (Of::Fixed, Of::Real) => left = self.real(a, true)?,
                    _ => {}
                }
                let any = |of: Of| left.1 == of || right.1 == of;
                if !any(Of::Real) {
                    let of = if any(Of::Fixed) { Of::Fixed } else { Of::Whole };
                    return Ok((bin(sign, left.0, right.0), of));
                }
                let new = match (*sign, left.1, right.1) {
                    ("*", Of::Real, Of::Real) => bin("/", bin("*", left.0, right.0), Expr::Int(ONE)),
                    ("*", ..) => bin("*", left.0, right.0),
                    ("+" | "-" | "%", ..) => bin(sign, self.lifted(left), self.lifted(right)),
                    ("/", ..) => return Err("`div` divides whole numbers; a number with a fraction is divided with `/`".to_owned()),
                    _ => return Err("only whole numbers can be put together like this".to_owned()),
                };
                Ok((new, Of::Real))
            }
            Expr::Call(callee, args) => {
                if let (Expr::Name(name), [(None, only)]) = (&**callee, args.as_slice()) {
                    match name.as_str() {
                        IS => return Ok((self.real(only, false)?.0, Of::Real)),
                        INTO => return Ok((self.as_real(only)?, Of::Real)),
                        _ if self.is_callable(name) => {}
                        "round" | "trunc" => {
                            return Ok(match self.real(only, true)? {
                                (value, Of::Real) if name == "trunc" => (bin("/", value, Expr::Int(ONE)), Of::Whole),
                                // half of one is added, and never does anything below zero reach the division
                                (value, Of::Real) => (bin("-", bin("/", bin("+", value, Expr::Int(FAR * ONE + ONE / 2)), Expr::Int(ONE)), Expr::Int(FAR)), Of::Whole),
                                whole => whole,
                            });
                        }
                        "sqrt" | "sin" | "cos" | "tan" => {
                            let value = self.as_real(only)?;
                            self.counts.set(true);
                            return Ok((call(&format!("store_{name}"), vec![value]), Of::Real));
                        }
                        _ => {}
                    }
                }
                match &**callee {
                    Expr::Name(name) if name == "kit" => same(),
                    // `campedAt := (3, 4)`: a kept place is made in thousandths, so all of it is told in them
                    Expr::Name(name) if name == super::own::INTO_PLACE && matches!(&args[..], [(_, Expr::List(_))]) => {
                        let [(_, Expr::List(items))] = &args[..] else { unreachable!("just looked") };
                        let items = items.iter().map(|item| self.as_real(item)).collect::<Res<Vec<_>>>()?;
                        Ok((Expr::Call(callee.clone(), vec![(None, Expr::List(items))]), Of::Whole))
                    }
                    Expr::Name(name) if super::in_place(name).is_some() && self.native.atlas.op(name).is_none() && !args.is_empty() => {
                        let mut all = args.iter().map(|(_, arg)| self.real(arg, wanted)).collect::<Res<Vec<_>>>()?;
                        let real = all.iter().any(|(_, of)| *of == Of::Real);
                        if real {
                            all = self.all_real(args.iter().map(|(_, arg)| arg), all)?.into_iter().map(|value| (value, Of::Real)).collect();
                        }
                        let args = args.iter().zip(all).map(|((label, _), (value, _))| (label.clone(), value)).collect();
                        Ok((Expr::Call(callee.clone(), args), if real { Of::Real } else { Of::Whole }))
                    }
                    Expr::Name(name) if self.native.atlas.op(name).is_some() => {
                        let names = self.native.words.params.get(name).map(Vec::as_slice).unwrap_or(&[]);
                        let answers = self.native.atlas.op(name).is_some_and(|op| op.lhs) && args.len() < names.len();
                        let args = self.handed(name, names.get(usize::from(answers)..).unwrap_or(&[]), args)?;
                        let new = Expr::Call(callee.clone(), args);
                        Ok(if answers && names.first().is_some_and(|first| in_parts(name, first)) { fixed(new) } else { (new, Of::Whole) })
                    }
                    Expr::Name(name) => self.asked_script(callee, name, args),
                    Expr::Dot(head, name) if is_script_head(head) => self.asked_script(callee, name, args),
                    Expr::Dot(object, word) => {
                        let role = [Role::Get, Role::Run, Role::Test].into_iter().find(|role| self.word_of(object, word, *role, args.len()).is_some());
                        let found = role.and_then(|role| self.word_of(object, word, role, args.len()));
                        let names: Vec<String> = found.map(|found| found.given().map(str::to_owned).collect()).unwrap_or_default();
                        let args = self.handed(found.map_or("", |found| &found.op), &names, args)?;
                        let object = Box::new(self.whole("this", object)?);
                        let new = Expr::Call(Box::new(Expr::Dot(object, word.clone())), args);
                        Ok(if found.is_some_and(|found| self.part_in_parts(found, &Part::Dest)) { fixed(new) } else { (new, Of::Whole) })
                    }
                    _ => same(),
                }
            }
            Expr::Dot(object, word) => {
                if matches!(&**object, Expr::Name(_)) && self.atom_is_plain(object, word) {
                    return same();
                }
                let parts = self.word_of(object, word, Role::Get, 0).is_some_and(|found| self.part_in_parts(found, &Part::Dest));
                let new = Expr::Dot(Box::new(self.whole("this", object)?), word.clone());
                Ok(if parts { fixed(new) } else { (new, Of::Whole) })
            }
            Expr::Slot(object, at) => {
                let at = self.whole("the place in a list", at)?;
                Ok((Expr::Slot(Box::new(self.whole("this", object)?), Box::new(at)), Of::Whole))
            }
            Expr::Range(a, b) => Ok((Expr::Range(Box::new(self.whole("where it begins", a)?), Box::new(self.whole("where it ends", b)?)), Of::Whole)),
            Expr::List(items) => {
                let all = items.iter().map(|item| self.real(item, false)).collect::<Res<Vec<_>>>()?;
                if !all.iter().any(|(_, of)| *of == Of::Real) && !self.as_units(Of::Whole) {
                    return Ok((Expr::List(all.into_iter().map(|(item, _)| item).collect()), Of::Whole));
                }
                // `(1.5, 2)`: a place
                self.counts.set(true);
                Ok((Expr::List(self.all_real(items.iter(), all)?), Of::Whole))
            }
        }
    }

    /// Each as a `real`. `read`: what they are; only what the game counts in parts is looked at again.
    fn all_real<'e>(&self, items: impl Iterator<Item = &'e Expr>, read: Vec<(Expr, Of)>) -> Res<Vec<Expr>> {
        items.zip(read).map(|(item, read)| if read.1 == Of::Fixed { self.as_real(item) } else { Ok(self.lifted(read)) }).collect()
    }

    /// What a loop goes over, and whether its variable is a `real` for as long as it lasts.
    pub(super) fn real_over(&self, var: &str, over: Expr) -> Res<(Expr, Option<bool>)> {
        let told = self.reals.contains(var);
        if let Expr::List(items) = &over {
            let all = items.iter().map(|item| self.real(item, false)).collect::<Res<Vec<_>>>()?;
            let real = all.iter().position(|(_, of)| *of == Of::Real);
            if let Some(real) = real.filter(|_| !told && (self.given.iter().any(|(given, _)| given == var) || self.numbers.contains(var) || self.told.contains_key(var))) {
                return Err(too_fine(&format!("`{}`", camel(var, false)), &items[real]));
            }
            if told || real.is_some() {
                return Ok((Expr::List(self.all_real(items.iter(), all)?), Some(!told)));
            }
        } else if told {
            let var = camel(var, false);
            return Err(format!("a loop counts whole ones: tell it `{var}: integer`, and work with `{var} / 2` or `{var} * 0.5` inside"));
        }
        Ok((self.real(&over, false)?.0, None))
    }

    /// Lines that may run or not, or again, say what the game counts in: from here on it is asked.
    pub(super) fn may_count_otherwise(&mut self, body: &[Stmt]) {
        if body.iter().any(|stmt| stmt.names(&|name| name == "set_fixed_point_multiplier")) {
            self.multiplier = Some(Counts::Asked);
        }
    }

    /// A procedure or a function: what it was told its values are.
    fn asked_script(&self, callee: &Expr, name: &str, args: &[(Option<String>, Expr)]) -> Res<(Expr, Of)> {
        if let Some((takes, answers)) = super::given::run_kind(name) {
            let one = |(n, (label, arg)): (usize, &(Option<String>, Expr))| {
                let real = n.checked_sub(1).and_then(|n| takes.get(n)) == Some(&"real");
                Ok((label.clone(), if real { self.as_real(arg)? } else { self.whole("this value", arg)? }))
            };
            let args = args.iter().enumerate().map(one).collect::<Res<_>>()?;
            return Ok((Expr::Call(Box::new(callee.clone()), args), if answers == Some("real") { Of::Real } else { Of::Whole }));
        }
        let key = name.to_lowercase();
        let params = self.native.script_params(name).unwrap_or(&[]);
        let kinds = self.native.script_kinds.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let one = |(n, (label, arg)): (usize, &(Option<String>, Expr))| {
            let n = label.as_ref().and_then(|label| params.iter().position(|name| name == label)).unwrap_or(n);
            let (inside, back) = Self::unmarked(arg);
            let value = match kinds.get(n).and_then(Option::as_deref) {
                // looked at where it was marked
                _ if let Some(back) = back => Self::marked_again(self.real(inside, false)?.0, back),
                Some("real") => self.as_real(arg)?,
                _ => self.whole(&params.get(n).map_or_else(|| "this value".to_owned(), |name| format!("`{}`", camel(name, false))), arg)?,
            };
            Ok((label.clone(), value))
        };
        let args = args.iter().enumerate().map(one).collect::<Res<_>>()?;
        let of = if self.native.returns.get(&key).is_some_and(|kind| kind == "real") { Of::Real } else { Of::Whole };
        Ok((Expr::Call(Box::new(callee.clone()), args), of))
    }

    /// What a place is told to hold, and what to call it.
    fn place_is(&self, place: &Expr) -> (Option<Of>, String) {
        match place {
            Expr::Name(name) if name == "reg0" && self.answer.is_some() => (Some(if self.answer.as_deref() == Some("real") { Of::Real } else { Of::Whole }), "what it answers with".to_owned()),
            Expr::Name(name) if self.holds_real(name) => (Some(Of::Real), String::new()),
            Expr::Name(name) => {
                let known = self.is_set(name) || self.numbers.contains(name) || self.told.contains_key(name) || self.register(name).is_some() || self.native.atlas.global(name).is_some();
                (known.then_some(Of::Whole), if name == "reg0" { "what it answers with".to_owned() } else { format!("`{}`", camel(name, false)) })
            }
            Expr::Dot(object, word) => {
                let parts = self.word_of(object, word, Role::Set, 0).is_some_and(|found| self.part_in_parts(found, &Part::Value));
                (Some(if parts { Of::Fixed } else { Of::Whole }), format!("`{}`", camel(word, false)))
            }
            Expr::Call(callee, _) if matches!(&**callee, Expr::Dot(..)) => {
                let Expr::Dot(_, word) = &**callee else { unreachable!("just looked") };
                (Some(Of::Whole), format!("`{}`", camel(word, false)))
            }
            _ => (Some(Of::Whole), "this".to_owned()),
        }
    }

    /// The place itself: what stands in it may ask for a whole number.
    fn place_whole(&self, place: &Expr) -> Res<Expr> {
        if matches!(place, Expr::Name(_)) { Ok(place.clone()) } else { self.real(place, false).map(|(place, _)| place) }
    }

    /// A line with its `real`s in thousandths.
    pub(super) fn real_line<'e>(&mut self, line: Cow<'e, Kind>) -> Res<Cow<'e, Kind>> {
        if !self.fractions || self.of_game {
            return Ok(line);
        }
        Ok(Cow::Owned(match &*line {
            Kind::Var(told) => {
                for (name, kind) in told {
                    if name == "result" {
                        self.answer = Some(kind.clone());
                    }
                    if kind == "real" {
                        self.reals.insert(name.clone());
                    }
                }
                return Ok(line);
            }
            Kind::Set(place, value) => {
                let (is, called) = self.place_is(place);
                let into = matches!(value, Expr::Call(callee, _) if matches!(&**callee, Expr::Name(name) if name == INTO));
                let value = match is {
                    _ if into => self.as_real(value)?,
                    Some(Of::Real) => self.as_real(value)?,
                    Some(Of::Fixed) if self.as_units(self.real(value, false)?.1) => {
                        self.counts.set(true);
                        self.as_real(value)?
                    }
                    Some(Of::Fixed) => match self.real(value, false)? {
                        (value, Of::Real) => {
                            self.counts.set(true);
                            value
                        }
                        (value, _) => value,
                    },
                    Some(Of::Whole) => match (self.real(value, false)?, place) {
                        ((_, Of::Real), Expr::Name(name)) if self.is_set(name) && !self.given.iter().any(|(given, _)| given == name) && !self.numbers.contains(name) && !self.told.contains_key(name) => {
                            return Err(format!("{called} was given a whole number above, and this is a fraction; say what it is: `var {}: real;`", camel(name, false)));
                        }
                        ((_, Of::Real), _) => return Err(too_fine(&called, value)),
                        ((value, _), _) => value,
                    },
                    None => {
                        let (value, of) = self.real(value, false)?;
                        if let (Of::Real, Expr::Name(name)) = (of, place) {
                            self.reals.insert(name.clone());
                            self.numbers.insert(name.clone());
                        }
                        value
                    }
                };
                Kind::Set(self.place_whole(place)?, value)
            }
            Kind::Change(sign, place, value) => {
                let is = self.place_is(place).0;
                // `p.x += 1` beside `p.x := 2.5` adds one, and not a thousandth
                let is_real = is == Some(Of::Real) || is == Some(Of::Fixed) && matches!(*sign, "+" | "-") && self.as_units(Of::Fixed);
                if is_real || self.real(value, false)?.1 == Of::Real {
                    let sign = if *sign == "/" { "/~" } else { sign };
                    let new = Kind::Set(place.clone(), bin(sign, place.clone(), value.clone()));
                    return self.real_line(Cow::Owned(new)).map(|line| Cow::Owned(line.into_owned()));
                }
                Kind::Change(sign, self.place_whole(place)?, self.real(value, false)?.0)
            }
            Kind::Run(expr) => Kind::Run(self.real(expr, false)?.0),
            Kind::Ask(expr) => Kind::Ask(self.real(expr, false)?.0),
            Kind::Return(expr) => Kind::Return(match self.answer.as_deref() {
                Some("real") => self.as_real(expr)?,
                _ => self.whole("what it answers with", expr)?,
            }),
            Kind::Require(cond) => Kind::Require(self.real_cond(cond)?),
            Kind::Params(_) | Kind::Arms(_) | Kind::For { .. } | Kind::Continue => return Ok(line),
        }))
    }

    pub(super) fn real_cond(&self, cond: &Cond) -> Res<Cond> {
        let all = |parts: &[Cond]| parts.iter().map(|part| self.real_cond(part)).collect::<Res<Vec<_>>>();
        Ok(match cond {
            Cond::And(parts) => Cond::And(all(parts)?),
            Cond::Or(parts) => Cond::Or(all(parts)?),
            Cond::Not(inner) => Cond::Not(Box::new(self.real_cond(inner)?)),
            Cond::Compare(sign, left, right) => {
                let (a, b) = (self.real(left, false)?, self.real(right, false)?);
                match a.1 == Of::Real || b.1 == Of::Real {
                    true => Cond::Compare(sign, self.as_real(left)?, self.as_real(right)?),
                    false => Cond::Compare(sign, a.0, b.0),
                }
            }
            Cond::In(value, range) => {
                let (new, of) = self.real(value, false)?;
                match range {
                    Expr::List(items) => {
                        let any = of == Of::Real || items.iter().map(|item| self.real(item, false)).collect::<Res<Vec<_>>>()?.iter().any(|(_, of)| *of == Of::Real);
                        let one = |item: &Expr| if any { self.as_real(item) } else { self.real(item, false).map(|(item, _)| item) };
                        Cond::In(one(value)?, Expr::List(items.iter().map(one).collect::<Res<_>>()?))
                    }
                    _ if of == Of::Real => return Err("a number with a fraction is asked with `>=` and `<=`; `in` goes over whole numbers".to_owned()),
                    range => Cond::In(new, self.real(range, false)?.0),
                }
            }
            Cond::Test(expr) => Cond::Test(self.real(expr, false)?.0),
        })
    }

    /// Goes on only when what the modder asks holds.
    pub(super) fn cond_said(&mut self, cond: &Cond) -> Res<()> {
        let own = self.own_cond(cond)?;
        if !self.fractions || self.of_game {
            return self.cond(&own);
        }
        let real = self.real_cond(&own)?;
        self.in_thousandths(|block| block.cond(&real))
    }

    /// Runs `step` with the game counting in thousandths, if what was read before needs it.
    pub(super) fn in_thousandths(&mut self, step: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
        let counts = self.counts.take();
        let mut before = None;
        if counts {
            if self.multiplier.is_none() {
                self.mixed.set((true, self.mixed.get().1));
            }
            match self.multiplier {
                Some(Counts::In(ONE)) => {}
                Some(Counts::In(n)) => before = Some(Arg::Int(n)),
                // where nobody says, whoever asked this one may count on
                None | Some(Counts::Asked) => {
                    // one, in what the game counts in now
                    let asked = self.temp();
                    let parts = self.code("convert_to_fixed_point")?;
                    self.push(self.native.codes.assign, vec![asked.clone(), Arg::Int(1)]);
                    self.push(parts, vec![asked.clone()]);
                    before = Some(asked);
                }
            }
            self.count_in(Arg::Int(ONE))?;
        }
        let from = self.ops.len();
        step(self)?;
        if counts && self.code("set_fixed_point_multiplier").is_ok_and(|set| self.ops[from..].iter().any(|op| op.code == set)) {
            // `set_fixed_point_multiplier(round(sqrt(9)))`: from here on it is what the modder says
            self.counted = false;
            return Ok(());
        }
        match before {
            Some(before) => {
                self.put_back_before_asking(from, &before)?;
                self.count_in(before)
            }
            None => Ok(()),
        }
    }

    /// What asks may end the block, and what stands behind it then has to count as before: whatever is asked, the game
    /// counts in `before` by then.
    fn put_back_before_asking(&mut self, from: usize, before: &Arg) -> Res<()> {
        let codes = &self.native.codes;
        let mut depth = 0i32;
        let mut asked = Vec::new();
        for (n, op) in self.ops.iter().enumerate().skip(from) {
            let Some(info) = self.native.op_of(op.code) else { continue };
            if op.code == codes.try_end {
                depth -= 1;
            } else if info.name.starts_with("try_") {
                depth += 1;
            }
            // `or` holds several together, which nothing may stand between
            let joined = n > from && self.ops[n - 1].code & codes.next != 0;
            let counts_itself = self.native.words.params.get(&info.name).is_some_and(|names| names.iter().any(|name| in_parts(&info.name, name)));
            // a script may answer no, too
            let asks = info.can_fail || op.code == codes.call_script;
            if depth == 0 && asks && !joined && !counts_itself {
                asked.push(n);
            }
        }
        let last = self.ops.len();
        for n in asked.into_iter().rev() {
            let mut end = n;
            while self.ops[end].code & self.native.codes.next != 0 && end + 1 < self.ops.len() {
                end += 1;
            }
            let rest = self.ops.split_off(n);
            self.count_in(before.clone())?;
            let (asks, more) = rest.split_at(end + 1 - n);
            self.ops.extend_from_slice(asks);
            if end + 1 < last {
                self.count_in(Arg::Int(ONE))?;
                self.ops.extend_from_slice(more);
            }
        }
        Ok(())
    }

    fn count_in(&mut self, parts: Arg) -> Res<()> {
        self.counted = true;
        let code = self.code("set_fixed_point_multiplier")?;
        self.push(code, vec![parts]);
        Ok(())
    }

    /// Remembers what the modder's own lines let the game count in; what [`Self::count_in`] writes is none of these.
    pub(super) fn multiplier_said(&mut self, from: usize) {
        if !self.fractions || self.counted {
            return;
        }
        let Ok(code) = self.code("set_fixed_point_multiplier") else { return };
        // another procedure may say it too
        let asks = self.native.codes.call_script;
        if let Some(op) = self.ops.get(from..).and_then(|ops| ops.iter().rfind(|op| op.code == code || op.code == asks && self.multiplier.is_some())) {
            self.multiplier = Some(if let (true, [Arg::Int(n)]) = (op.code == code, op.args.as_slice()) { Counts::In(*n) } else { Counts::Asked });
        }
    }

    /// Writes a `real` into the text register `at` as a person writes it (`-0.5`), with the number register `at` beside.
    pub(super) fn write_real(&mut self, value: &Expr, at: i64) -> Res<()> {
        let (text, number) = (FIRST_TEXT + at, FIRST_NUMBER + at);
        let value = {
            let value = value.clone();
            let kept = self.temp();
            self.in_thousandths(|block| {
                let value = if block.is_worked_out(&value) { block.compute(&value, Some(kept.clone()))? } else { block.atom(&value)? };
                if value != kept {
                    block.push(block.native.codes.assign, vec![kept.clone(), value]);
                }
                Ok(())
            })?;
            kept
        };
        let left = self.temp();
        let (reg, s) = (Arg::Int(REG0 + number), Arg::Int(text));
        let (string, div, modulo, abs, gt) = (self.code("str_store_string")?, self.code("store_div")?, self.code("val_mod")?, self.code("val_abs")?, self.code("gt")?);
        let codes = (self.native.codes.assign, self.native.codes.try_begin, self.native.codes.try_end);
        let mut push = |code: u64, args: Vec<Arg>| self.push(code, args);
        let said = |text: String| Arg::Str(format!("@{text}"));
        push(codes.0, vec![left.clone(), value.clone()]);
        push(abs, vec![left.clone()]);
        push(div, vec![reg.clone(), left.clone(), Arg::Int(ONE)]);
        push(string, vec![s.clone(), said(format!("{{reg{number}}}"))]);
        push(codes.1, Vec::new());
        // one digit after the other, as long as anything is left
        for (of, before) in [(ONE, "."), (100, ""), (10, "")] {
            push(modulo, vec![left.clone(), Arg::Int(of)]);
            push(gt, vec![left.clone(), Arg::Int(0)]);
            push(div, vec![reg.clone(), left.clone(), Arg::Int(of / 10)]);
            push(string, vec![s.clone(), said(format!("{{s{text}}}{before}{{reg{number}}}"))]);
        }
        push(codes.2, Vec::new());
        push(codes.1, Vec::new());
        push(gt, vec![Arg::Int(0), value]);
        push(string, vec![s, said(format!("-{{s{text}}}"))]);
        push(codes.2, Vec::new());
        Ok(())
    }
}
