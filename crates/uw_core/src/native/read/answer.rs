//! What a line gives the game for an answer. There are many ways to write one (`result := 5`, `return 5`, `inc(result)`,
//! `damage := 5`, `game.triggerResult := 5`, an operation by its name); all of them are first turned into the same two
//! things, where the value goes ([`To`]) and what it is ([`Is`]), and only these are judged.

use super::super::answers::{self, Asked};
use super::real::Of;
use super::{Arg, Block, Expr, Kind, Register, Res, Stmt};

/// Where a line puts its value, when the game may look there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    /// `reg0`, the word `result` of a number
    Result,
    /// the register of the text the game asks for
    Words,
    /// a name of the block that holds what the game takes back: `damage`
    Held,
    /// `game.triggerResult`
    Trigger,
    /// `game.resultString`
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    Text,
    Whole,
    Fraction,
    /// a variable that seems to hold the number of a text
    Unknown,
}

/// What is left to do for an answer once its line is compiled.
pub(super) enum Answer {
    /// nothing, and the line is done too
    Done,
    /// the number in `reg0` is handed over
    Number,
    /// the text is where it has to be, and the game is told so
    Text { ready: bool },
    /// a number where none is asked for: wrong when nothing reads it
    Scratch(String),
}

impl Block<'_, '_> {
    /// Is the line at hand one of the game's block this one was made from?
    fn is_theirs(&self) -> bool {
        self.lines.get((self.at as usize).wrapping_sub(1)).is_some_and(|line| self.asks.is_theirs(line))
    }

    /// Gives the game the value it takes back, when the operations since `before` changed it.
    pub(super) fn hand_over(&mut self, before: usize) -> Res<()> {
        let theirs = self.is_theirs();
        if let Some(value) = self.asks.given(self.native, &self.ops[before..], theirs) {
            self.push(self.code("set_trigger_result")?, vec![value]);
        }
        Ok(())
    }

    /// Is the line an answer, and of the kind the game asks for?
    pub(super) fn answer_at(&mut self, kind: &Kind) -> Res<Option<Answer>> {
        if !self.native.is_strict() || self.is_theirs() {
            return Ok(None);
        }
        let own = self.own_line(kind)?;
        let Some((to, is, value)) = self.given_by(&own) else { return Ok(None) };
        let what = self.asks.what;
        let by_name = value.is_none();
        match (what, to) {
            (Some(Asked::Nothing), To::Trigger | To::Text) => Err(self.asks.no_result(self.script)),
            (Some(Asked::Nothing), _) => match own.as_ref() {
                Kind::Return(_) => Err(self.asks.no_result(self.script)),
                _ if is == Is::Text => Err(self.asks.no_result(self.script)),
                _ => Ok(Some(Answer::Scratch(self.asks.no_result(self.script)))),
            },
            (Some(Asked::Number { handed }), To::Result | To::Held | To::Trigger) => {
                let name = match own.as_ref() {
                    Kind::Set(Expr::Name(name), _) | Kind::Change(_, Expr::Name(name), _) if to == To::Held && self.script.is_none() => crate::pascal::camel(name, false),
                    Kind::Run(Expr::Call(_, args)) | Kind::Ask(Expr::Call(_, args)) if to == To::Held && self.script.is_none() => match args.first() {
                        Some((_, Expr::Name(name))) => crate::pascal::camel(name, false),
                        _ => "result".to_owned(),
                    },
                    _ => "result".to_owned(),
                };
                match is {
                    Is::Text => Err(format!("the game asks for a number here, and this is a text: write `{name} := 5;`, with your number")),
                    Is::Fraction => Err(format!("the game asks for a whole number here, and this is a fraction: write `{name} := round({});`", self.shown_value(Some(kind)).replace("/~", "/"))),
                    _ => Ok((to == To::Result && handed).then_some(Answer::Number)),
                }
            }
            (Some(Asked::Text { ready }), To::Result | To::Words | To::Text) => {
                let wrong = || {
                    let shown = self.shown_value(Some(kind));
                    // nothing tells what a name holds that was not told to be a number
                    let or = match value {
                        Some(Expr::Name(name)) if self.plainly(&Expr::Name(name.clone())).is_none() => format!("; if it is the number of a text of the game, write `str_store_string(result, {shown});`"),
                        _ => String::new(),
                    };
                    format!("the game asks for a text here, and this is a number: write `result := '{}';`{or}", answers::quoted(&shown))
                };
                let s0 = Expr::Name("s0".to_owned());
                // a number has no way into the register of a text, and a text none into that of a number
                match (is, to) {
                    (Is::Whole | Is::Fraction, To::Result) if !matches!(kind, Kind::Return(_)) => Ok(Some(Answer::Scratch(wrong()))),
                    (Is::Whole | Is::Fraction, _) => Err(wrong()),
                    // `str_store_string(result, n)`: `result` is the register of the text
                    (_, To::Result) if by_name => match own.into_owned() {
                        Kind::Run(Expr::Call(callee, mut args)) => {
                            args[0].1 = s0;
                            self.line(&Stmt { line: self.at, kind: Kind::Run(Expr::Call(callee, args)) })?;
                            self.after_answer(Some(Answer::Text { ready }), self.ops.len())?;
                            Ok(Some(Answer::Done))
                        }
                        _ => Err("the text the game asks for is given with `result := '…';`".to_owned()),
                    },
                    (_, To::Text) => Ok(None),
                    (_, To::Words) if self.is_kept_words(&own) => Ok(None),
                    _ if by_name => Ok(Some(Answer::Text { ready })),
                    _ => {
                        let value = value.expect("it is given by its value").clone();
                        self.set(&s0, &value)?;
                        self.after_answer(Some(Answer::Text { ready }), self.ops.len())?;
                        Ok(Some(Answer::Done))
                    }
                }
            }
            (None, To::Result) if is == Is::Text => Err(answers::no_text(self.script)),
            _ => Ok(None),
        }
    }

    /// What [`Self::answer_at`] left to do, now that the line stands from `before` on.
    pub(super) fn after_answer(&mut self, answer: Option<Answer>, before: usize) -> Res<()> {
        match answer {
            Some(Answer::Number) => {
                let value = answers::left(self.native, &self.ops[before..]);
                self.push(self.code("set_trigger_result")?, vec![value]);
            }
            // the engine reads some of its texts from `s0` and the others from the text of the result
            Some(Answer::Text { ready: true }) => self.push(self.code("set_trigger_result")?, vec![Arg::Int(1)]),
            Some(Answer::Text { ready: false }) => self.push(self.code("set_result_string")?, vec![Arg::Int(0)]),
            Some(Answer::Scratch(message)) if self.ops.len() > before => self.scratch.push((self.ops.len() - 1, message)),
            _ => {}
        }
        Ok(())
    }

    /// Where the line puts a value the game may look for, what that is, and the value when it is given as one.
    fn given_by<'e>(&self, line: &'e Kind) -> Option<(To, Is, Option<&'e Expr>)> {
        match line {
            Kind::Set(place, value) => {
                let to = self.goes_to(place)?;
                let real = matches!(place, Expr::Name(name) if to == To::Held && self.reals.contains(name));
                Some((to, if real { Is::Fraction } else { self.is_what(value) }, Some(value)))
            }
            Kind::Return(value) => Some((To::Result, self.is_what(value), Some(value))),
            Kind::Change(sign, place, value) => {
                let worked = Expr::Bin(sign, Box::new(place.clone()), Box::new(value.clone()));
                Some((self.goes_to(place)?, self.is_what(&worked), None))
            }
            Kind::Run(Expr::Call(callee, args)) | Kind::Ask(Expr::Call(callee, args)) => {
                let Expr::Name(name) = &**callee else { return None };
                let op = self.native.atlas.op(name)?;
                let text = name.starts_with("str_");
                if !(op.lhs || op.global_lhs || text) {
                    return None;
                }
                let is = match (name.as_str(), args.as_slice()) {
                    _ if text => Is::Text,
                    ("assign", [_, (_, value)]) => match self.is_what(value) {
                        Is::Unknown => Is::Whole,
                        is => is,
                    },
                    _ => Is::Whole,
                };
                let to = self.goes_to(&args.first()?.1)?;
                // `assign` cannot fill the register of a text, whatever it is given
                Some((to, if to == To::Words && !text { Is::Whole } else { is }, None))
            }
            _ => None,
        }
    }

    fn goes_to(&self, place: &Expr) -> Option<To> {
        match place {
            Expr::Name(name) if name == "reg0" => Some(To::Result),
            Expr::Name(name) if matches!(self.asks.what, Some(Asked::Text { .. })) && (name == "s0" || self.asks.words.as_ref() == Some(name)) => Some(To::Words),
            Expr::Name(name) if self.asks.holds(name) => Some(To::Held),
            Expr::Dot(head, word) if matches!(&**head, Expr::Name(head) if head == "game") => match word.as_str() {
                "trigger_result" => Some(To::Trigger),
                "result_string" => Some(To::Text),
                _ => None,
            },
            _ => None,
        }
    }

    /// Does the line fill the text the game's own lines hand over later: `words`?
    fn is_kept_words(&self, line: &Kind) -> bool {
        let place = match line {
            Kind::Set(place, _) | Kind::Change(_, place, _) => Some(place),
            Kind::Run(Expr::Call(_, args)) | Kind::Ask(Expr::Call(_, args)) => args.first().map(|(_, place)| place),
            _ => None,
        };
        matches!(place, Some(Expr::Name(name)) if self.asks.words.as_ref() == Some(name))
    }

    /// What a value surely is. What is the modder's own in it is turned into slots and calls already.
    fn is_what(&self, value: &Expr) -> Is {
        if matches!(value, Expr::Name(name) if self.is_text_constant(name)) {
            return Is::Text;
        }
        if self.holds_text(value) && !matches!(value, Expr::Text(_) | Expr::Dot(..)) {
            return Is::Unknown;
        }
        let kind = self.plainly(value);
        if matches!(value, Expr::Name(name) if matches!(self.register(name), Some((Register::Text, _)))) || self.is_text(value) || kind.as_deref() == Some("string") {
            return Is::Text;
        }
        if self.fractions {
            let before = (self.counts.get(), self.mixed.get());
            let real = matches!(self.real(value, false), Ok((_, Of::Real)));
            self.counts.set(before.0);
            self.mixed.set(before.1);
            if real {
                return Is::Fraction;
            }
        }
        let number = matches!(value, Expr::Name(name) if matches!(self.register(name), Some((Register::Reg, _))) || self.numbers.contains(name));
        // a variable that was given a text of the game holds the number of one; any other holds a number
        let may_be_text = || self.kind(value).as_deref() == Some("string");
        if kind.is_some() || number || self.is_worked_out(value) || !may_be_text() { Is::Whole } else { Is::Unknown }
    }

    /// The value of the line at hand as it is written, a thing of the game without its kind.
    pub(super) fn shown_value(&self, kind: Option<&Kind>) -> String {
        let line = self.lines.get((self.at as usize).wrapping_sub(1)).copied().unwrap_or_default().trim();
        let value = match kind {
            Some(Kind::Change(..)) => "…",
            Some(Kind::Run(_) | Kind::Ask(_)) => line.strip_prefix("assign").and_then(|rest| rest.split_once(',')).map_or("…", |(_, value)| value.strip_suffix(')').unwrap_or(value)),
            _ => line.strip_prefix("return ").or_else(|| Some(line.split_once('=')?.1)).unwrap_or(line),
        };
        let value = value.trim();
        match value.split_once('.') {
            Some((head, rest)) if self.native.words.is_head(head) && rest.starts_with(|c: char| c.is_ascii_lowercase()) => rest.to_owned(),
            _ => value.to_owned(),
        }
    }
}
