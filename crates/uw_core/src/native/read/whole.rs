//! `for one in MainParty.troops`, `for thing in Player.inventory`: what a party or somebody has, one after the other; and
//! `towns where prosperity > 50`, where a word nothing else is called by is one of each of them.

use super::super::syntax::{Cond, Expr, Kind, Stmt};
use super::super::Arg;
use super::{Block, Error, Res, FIRST_TEXT};

/// The names `pascal/everyday.rs` gives to each one and to what it works out.
const ONE: &str = "uw_one_";
const OWN: &str = "uw_";

/// Whose it is, its word, how many there are at most (an operation, or a constant of the kit), the first one, the operation
/// that tells each, what each is, and may a place be empty?
type Has = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, bool);

const HAS: &[Has] = &[
    ("party", "troops", "party_get_num_companion_stacks", "", "party_stack_get_troop_id", "troop", false),
    ("party", "prisoners", "party_get_num_prisoner_stacks", "", "party_prisoner_stack_get_troop_id", "troop", false),
    // the first places of a pack are what is worn
    ("troop", "inventory", "troop_get_inventory_capacity", "num_equipment_kinds", "troop_get_inventory_slot", "item", true),
    ("troop", "equipment", "num_equipment_kinds", "", "troop_get_inventory_slot", "item", true),
];

impl Block<'_, '_> {
    /// `false`: it is something else that is gone over.
    pub(super) fn over_what_one_has(&mut self, var: &str, over: &Expr, backwards: bool, only: Option<&Cond>, body: &[Stmt], line: u32) -> Result<bool, Error> {
        let at = |message: String| Error { line, message, judged: false };
        let Expr::Dot(object, word) = over else { return Ok(false) };
        let Some((_, _, many, from, each, kind, gaps)) = HAS.iter().find(|has| has.1 == word) else { return Ok(false) };
        let whose = self.kind(object);
        if !HAS.iter().any(|has| has.1 == word && whose.as_deref() == Some(has.0)) || self.is_kept(over) {
            return Ok(false);
        }
        let mut inside = || -> Res<()> {
            let mut of = self.atom(object)?;
            // the lines inside may give it another value
            if matches!(&of, Arg::Str(name) if name.starts_with([':', '$'])) && body.iter().any(|stmt| matches!(&stmt.kind, Kind::Set(place, _) if place == &**object)) {
                let kept = self.temp();
                let assign = self.code("assign")?;
                self.push(assign, vec![kept.clone(), of]);
                of = kept;
            }
            let bound = |block: &Self, name: &str| if name.is_empty() { Ok(Arg::Int(0)) } else { block.native.constant(name).ok_or_else(|| format!("the kit has no `{name}`")) };
            let first = bound(self, from)?;
            let last = match self.native.constant(many) {
                Some(last) => last,
                None => {
                    let last = self.temp();
                    let code = self.code(many)?;
                    self.push(code, vec![last.clone(), of.clone()]);
                    last
                }
            };
            let turn = self.temp();
            let code = self.code(if backwards { "try_for_range_backwards" } else { "try_for_range" })?;
            self.push(code, vec![turn.clone(), first, last]);
            self.read.borrow_mut().insert(var.to_owned());
            let place = self.place(&Expr::Name(var.to_owned()))?;
            let code = self.code(each)?;
            self.push(code, vec![place.clone(), of, turn]);
            self.set.insert(var.to_owned());
            if *gaps {
                self.push(self.native.codes.ge, vec![place, Arg::Int(0)]);
            }
            self.kinds.insert(var.to_owned(), (*kind).to_owned());
            only.map_or(Ok(()), |only| self.cond_said(only))
        };
        inside().map_err(at)?;
        self.repeated(body)?;
        self.push(self.native.codes.try_end, Vec::new());
        Ok(true)
    }

    /// `motto = ''`: goes on only when nothing stands in the text (`negate`: when something does).
    pub(super) fn is_empty(&mut self, text: &Expr, negate: bool) -> Res<()> {
        let place = Expr::Name(format!("s{FIRST_TEXT}"));
        self.line(&Stmt { line: self.at, kind: Kind::Set(place, text.clone()) })?;
        let code = self.code("str_is_empty")? | if negate { self.native.codes.neg } else { 0 };
        self.push(code, vec![Arg::Int(FIRST_TEXT)]);
        Ok(())
    }

    /// `full := first + last;` with two texts is `'{first}{last}'`.
    pub(super) fn texts_joined(&self, stmt: &Stmt) -> Option<Stmt> {
        // the texts of the game are counted: `RelationMnus_100Ns + 5` is the fifth one behind it
        let numbered = |part: &Expr| matches!(part, Expr::Name(name) if self.is_text_constant(name)) || matches!(part, Expr::Dot(head, _) if matches!(&**head, Expr::Name(head) if head == "string"));
        let joined = |value: &Expr| -> Option<Expr> {
            let mut parts = Vec::new();
            let mut now = value;
            while let Expr::Bin("+", before, last) = now {
                parts.push(&**last);
                now = before;
            }
            parts.push(now);
            if parts.len() < 2 || !parts.iter().any(|part| self.value(part).is_ok_and(|part| self.is_text(&part) && !numbered(&part))) {
                return None;
            }
            parts.iter().rev().map(|part| Some(format!("{{{}}}", written(part)?))).collect::<Option<String>>().map(Expr::Text)
        };
        let kind = match &stmt.kind {
            Kind::Set(place, value) => Kind::Set(place.clone(), joined(value)?),
            Kind::Run(Expr::Call(callee, args)) if args.iter().any(|(_, arg)| joined(arg).is_some()) => Kind::Run(Expr::Call(callee.clone(), args.iter().map(|(name, arg)| (name.clone(), joined(arg).unwrap_or_else(|| arg.clone()))).collect())),
            _ => return None,
        };
        Some(Stmt { line: stmt.line, kind })
    }

    /// Is it a field the modder told?
    fn is_kept(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Dot(_, word) if self.native.fields.iter().any(|field| field.name == *word))
    }

    /// What is asked of each one, with `prosperity` as the one's; `None`: nothing changes.
    pub(super) fn of_each_one(&self, var: &str, only: Option<&Cond>, body: &[Stmt]) -> Option<(Option<Cond>, Vec<Stmt>)> {
        let made = var.starts_with(ONE);
        let fits = only.map(|only| self.cond_of(only, var));
        let changed = fits.as_ref() != only;
        if !made && !changed {
            return None;
        }
        let body = body.iter().map(|stmt| match &stmt.kind {
            Kind::Set(place, value) if made => Stmt { line: stmt.line, kind: Kind::Set(place.clone(), self.expr_of(value, var)) },
            _ => stmt.clone(),
        });
        Some((fits, body.collect()))
    }

    fn cond_of(&self, cond: &Cond, one: &str) -> Cond {
        let of = |expr: &Expr| self.expr_of(expr, one);
        match cond {
            Cond::And(all) => Cond::And(all.iter().map(|cond| self.cond_of(cond, one)).collect()),
            Cond::Or(all) => Cond::Or(all.iter().map(|cond| self.cond_of(cond, one)).collect()),
            Cond::Not(cond) => Cond::Not(Box::new(self.cond_of(cond, one))),
            Cond::Compare(sign, a, b) => Cond::Compare(sign, of(a), of(b)),
            Cond::In(a, b) => Cond::In(of(a), if matches!(b, Expr::Name(_)) { b.clone() } else { of(b) }),
            Cond::Test(expr) => Cond::Test(of(expr)),
        }
    }

    fn expr_of(&self, expr: &Expr, one: &str) -> Expr {
        let of = |expr: &Expr| Box::new(self.expr_of(expr, one));
        let own = |word: &str| Expr::Dot(Box::new(Expr::Name(one.to_owned())), word.to_owned());
        match expr {
            Expr::Name(name) if !self.is_something(name, one) => own(name),
            Expr::Dot(head, word) => match &**head {
                Expr::Name(name) if self.native.words.is_head(name) && (self.reference(name, word).is_some() || self.native.words.plain_words(name).any(|plain| plain == word)) => expr.clone(),
                head => Expr::Dot(of(head), word.clone()),
            },
            Expr::Call(callee, args) => {
                let args = args.iter().map(|(name, arg)| (name.clone(), self.expr_of(arg, one))).collect();
                let callee = match &**callee {
                    Expr::Name(name) if self.is_called(name) => (**callee).clone(),
                    Expr::Name(name) => own(name),
                    other => self.expr_of(other, one),
                };
                Expr::Call(Box::new(callee), args)
            }
            Expr::Bin(sign, a, b) => Expr::Bin(sign, of(a), of(b)),
            Expr::Range(a, b) => Expr::Range(of(a), of(b)),
            Expr::Slot(a, b) => Expr::Slot(of(a), of(b)),
            Expr::List(all) => Expr::List(all.iter().map(|expr| self.expr_of(expr, one)).collect()),
            other => other.clone(),
        }
    }

    fn is_called(&self, name: &str) -> bool {
        name.starts_with(OWN) || self.is_cast(name) || self.native.atlas.op(name).is_some() || self.native.scripts.contains_key(&name.to_lowercase()) || matches!(name, "abs" | "min" | "max" | "random" | "round" | "trunc")
    }

    fn is_something(&self, name: &str, one: &str) -> bool {
        name == one
            || name.starts_with(OWN)
            || name.contains('.')
            || matches!(name, "true" | "false")
            || self.is_set(name)
            || self.told.contains_key(name)
            || self.numbers.contains(name)
            || self.register(name).is_some()
            || self.native.atlas.global(name).is_some()
            || self.native.constant(name).is_some()
            || self.native.scripts.contains_key(&name.to_lowercase())
            || self.native.fields.iter().any(|field| field.of.is_none() && field.name == *name)
            || self.native.ranges.contains(name)
    }
}

/// The value as it is written, when that is short.
fn written(value: &Expr) -> Option<String> {
    Some(match value {
        Expr::Int(n) => n.to_string(),
        Expr::Name(name) => name.clone(),
        Expr::Dot(object, word) => format!("{}.{word}", written(object)?),
        Expr::Slot(list, at) => format!("{}[{}]", written(list)?, written(at)?),
        Expr::Call(callee, args) if args.iter().all(|(name, _)| name.is_none()) => format!("{}({})", written(callee)?, args.iter().map(|(_, arg)| written(arg)).collect::<Option<Vec<_>>>()?.join(", ")),
        _ => return None,
    })
}
