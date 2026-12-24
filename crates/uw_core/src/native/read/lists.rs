//! Lists of every kind: grids (`board[2, 3]`), lists that grow (`debts.add(…)`), lists a procedure keeps for itself,
//! and records of the modder's own. What is done with a whole list is said in lines about its places, which are read
//! like any other line; so what a field can hold a list can.

use super::super::syntax::Stmt;
use super::own::{Field, Is};
use super::{Arg, Block, Cond, Error, Expr, Kind, Op, Res};
use crate::pascal::{camel, fields::{Row, Told, HERE, HERE_MOST, TOP}};

/// What is written outside a list goes to this slot, which nobody reads …
pub const NOWHERE: i64 = 998;
/// … and what is read there comes from this one, which nobody writes: it is empty.
pub const NOTHING: i64 = 999;

/// A place of a list whose number may be outside it, worked out as the game runs ([`Block::place_within`]).
pub(super) const WITHIN: &str = "uw_within";
/// A place that is surely inside.
const SURE: &str = "uw_sure";
/// Is it in the list?
pub(super) const HAS: &str = "uw_has";
/// Where the lists of the procedure at hand begin.
const BASE: &str = "uw_base";

/// A list, or something in one, by the ways its name can be read: whose it is, what it is called, which place.
type Way = (Option<Expr>, String, Vec<Expr>);

/// A list or a grid.
#[derive(Debug, Clone)]
pub(super) struct Many {
    /// how it is written
    pub list: Expr,
    /// what each of its places holds: `""`, or the names of a record
    members: Vec<String>,
    grows: bool,
    /// its first and last place
    low: i64,
    high: i64,
    sides: usize,
    texts: bool,
}

/// A `for` over a list that is running.
#[derive(Debug, Clone)]
pub(super) struct Loop {
    whose: Way,
    /// the name that goes over it
    var: String,
    /// the place it is at, how many were taken out before it, and how many the list had when the turn began
    at: Expr,
    /// is the name still what stood there when the turn began?
    fixed: bool,
    gone: Expr,
    seen: Expr,
    backwards: bool,
}

/// The lists the block keeps for itself.
#[derive(Debug, Clone, Default)]
pub(super) struct Here {
    pub rows: Vec<Field>,
    used: i64,
    /// the records among the variables of the block, with what each holds
    records: Vec<(String, Vec<String>)>,
    /// names that stand for a place of a list: `for deal in deals do`
    alias: Vec<(String, Expr)>,
    loops: Vec<Loop>,
    /// `for n := 1 to 8 do`: where `n` surely is
    inside: Vec<(String, i64, i64)>,
}

fn name(name: &str) -> Expr {
    Expr::Name(name.to_owned())
}

fn dot(object: &Expr, words: &str) -> Expr {
    words.split('.').filter(|word| !word.is_empty()).fold(object.clone(), |object, word| Expr::Dot(Box::new(object), word.to_owned()))
}

fn bin(sign: &'static str, a: Expr, b: Expr) -> Expr {
    Expr::Bin(sign, Box::new(a), Box::new(b))
}

fn slot(list: &Expr, at: Expr) -> Expr {
    Expr::Slot(Box::new(list.clone()), Box::new(at))
}

fn call(callee: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(Box::new(name(callee)), args.into_iter().map(|arg| (None, arg)).collect())
}

fn sure(at: Expr) -> Expr {
    call(SURE, vec![at])
}

fn one_more(value: Expr) -> Expr {
    bin("+", value, Expr::Int(1))
}

fn set(place: Expr, value: Expr) -> Kind {
    Kind::Set(place, value)
}

fn when(cond: Cond, body: Vec<Kind>, line: u32) -> Kind {
    Kind::Arms(vec![(Some(cond), at_line(body, line))])
}

fn at_line(kinds: Vec<Kind>, line: u32) -> Vec<Stmt> {
    kinds.into_iter().map(|kind| Stmt { line, kind }).collect()
}

fn over(var: &Expr, from: Expr, to: Expr, only: Option<Cond>, backwards: bool, body: Vec<Kind>, line: u32) -> Kind {
    let Expr::Name(var) = var else { unreachable!("a name goes over a list") };
    Kind::For { var: var.clone(), over: Expr::Range(Box::new(from), Box::new(to)), backwards, only, body: at_line(body, line) }
}

fn compare(sign: &'static str, a: Expr, b: Expr) -> Cond {
    Cond::Compare(sign, a, b)
}

/// The place of a list, when the compiler itself knows it is inside.
fn is_sure(at: &Expr) -> Option<&Expr> {
    match at {
        Expr::Call(callee, args) if matches!(&**callee, Expr::Name(name) if name == SURE) => args.first().map(|(_, at)| at),
        _ => None,
    }
}

/// `add`, `remove` … of a list, and what is said of it.
fn asked_of(expr: &Expr) -> Option<(&Expr, &str, &[(Option<String>, Expr)])> {
    match expr {
        Expr::Call(callee, args) => match &**callee {
            Expr::Dot(list, word) => Some((list, word, args)),
            _ => None,
        },
        Expr::Dot(list, word) => Some((list, word, &[])),
        _ => None,
    }
}

/// `level` of each: `one.level`.
fn of_each(one: &Expr, by: &Expr) -> Expr {
    match by {
        Expr::Name(word) => Expr::Dot(Box::new(one.clone()), word.clone()),
        Expr::Dot(object, word) => Expr::Dot(Box::new(of_each(one, object)), word.clone()),
        Expr::Call(callee, args) => Expr::Call(Box::new(of_each(one, callee)), args.clone()),
        Expr::Bin(sign, a, b) => Expr::Bin(sign, Box::new(of_each(one, a)), Box::new(of_each(one, b))),
        other => other.clone(),
    }
}

impl<'n> Block<'n, '_> {
    /// Every way `x.a.b[i]` can be a place the modder keeps something in, the longest name last.
    fn ways(&self, expr: &Expr) -> Vec<Way> {
        let (mut words, mut ats, mut out): (Vec<&str>, Vec<Expr>, Vec<Way>) = Default::default();
        let mut now = expr;
        let joined = |words: &[&str]| words.iter().rev().copied().collect::<Vec<_>>().join(".");
        let turned = |ats: &[Expr]| ats.iter().rev().cloned().collect::<Vec<_>>();
        loop {
            match now {
                Expr::Slot(list, at) => {
                    ats.push((**at).clone());
                    now = list;
                }
                Expr::Dot(object, word) => {
                    words.push(word);
                    out.push((Some((**object).clone()), joined(&words), turned(&ats)));
                    now = object;
                }
                Expr::Name(head) => match self.here.alias.iter().rev().find(|(alias, _)| alias == head) {
                    Some((_, place)) => now = place,
                    None => {
                        words.push(head);
                        out.push((None, joined(&words), turned(&ats)));
                        return out;
                    }
                },
                _ => return out,
            }
        }
    }

    /// The modder's own field an expression is, whose, and which place of it.
    pub(super) fn found(&self, expr: &Expr) -> Res<Option<(Expr, &Field, Vec<Expr>)>> {
        for (object, name, ats) in self.ways(expr).into_iter().rev() {
            match object {
                None => {
                    if let Some(field) = self.here.rows.iter().find(|field| field.name == name) {
                        return Ok(Some((Expr::Int(0), field, ats)));
                    }
                    if self.is_member_here(&name) {
                        return Ok(None);
                    }
                    if let Some(field) = self.native.own_lists().find(|field| field.name == name) {
                        return Ok(Some((Expr::Int(0), field, ats)));
                    }
                }
                Some(object) => {
                    if let Some((object, field)) = self.whose(&object, &name)? {
                        return Ok(Some((object, field, ats)));
                    }
                }
            }
        }
        Ok(None)
    }

    fn is_member_here(&self, name: &str) -> bool {
        name.contains('.') && self.is_local(name)
    }

    /// `deal.price`, where `deal` is a record of the block: a name of its own.
    pub(super) fn member_here(&self, expr: &Expr) -> Option<Expr> {
        if !matches!(expr, Expr::Dot(..)) || self.native.records.is_empty() && self.here.rows.is_empty() {
            return None;
        }
        match self.ways(expr).pop()? {
            (None, name, ats) if ats.is_empty() && self.is_member_here(&name) => Some(Expr::Name(name)),
            _ => None,
        }
    }

    /// What a whole record holds, if `expr` is one: `lastDeal`, `deals[2]`, `Deal(5, Praven)`.
    fn parts_of(&self, expr: &Expr) -> Res<Option<Vec<String>>> {
        if self.native.records.is_empty() {
            return Ok(None);
        }
        if let Expr::Call(callee, _) = expr
            && let Expr::Name(name) = &**callee
        {
            return Ok(self.native.records.iter().find(|(record, _)| record == name).map(|(_, all)| all.iter().map(|(name, _)| name.clone()).collect()));
        }
        let under = |name: &str, all: &mut dyn Iterator<Item = &str>| -> Vec<String> {
            let begin = format!("{name}.");
            all.filter_map(|other| other.strip_prefix(&begin)).filter(|under| *under != "count").map(str::to_owned).collect()
        };
        for (object, name, _) in self.ways(expr).into_iter().rev() {
            let all = match object {
                None => {
                    let here = under(&name, &mut self.here.rows.iter().map(|field| field.name.as_str()));
                    let one = self.here.records.iter().find(|(known, _)| *known == name).map(|(_, all)| all.clone());
                    match one {
                        Some(one) => one,
                        None if !here.is_empty() => here,
                        None => under(&name, &mut self.native.own_lists().map(|field| field.name.as_str())),
                    }
                }
                Some(object) => {
                    let first = |field: &&Field| field.of.is_some() && field.name.strip_prefix(&name).is_some_and(|rest| rest.starts_with('.') && rest != ".count");
                    let Some(one) = self.native.fields.iter().find(first) else { continue };
                    let Some((_, one)) = self.whose(&object, &one.name.clone())? else { continue };
                    let of = one.of.clone();
                    under(&name, &mut self.native.fields.iter().filter(|field| field.of == of).map(|field| field.name.as_str()))
                }
            };
            if !all.is_empty() {
                return Ok(Some(all));
            }
        }
        Ok(None)
    }

    /// The list `expr` is, when it is a whole one.
    pub(super) fn many(&self, expr: &Expr) -> Res<Option<Many>> {
        if self.native.fields.is_empty() || !matches!(expr, Expr::Name(_) | Expr::Dot(..)) {
            return Ok(None);
        }
        let members = self.parts_of(expr)?.unwrap_or_else(|| vec![String::new()]);
        let mut texts = false;
        let mut one = None;
        for member in &members {
            let Some((_, field, ats)) = self.found(&dot(expr, member))? else { return Ok(None) };
            let Some((low, high)) = field.bounds.filter(|_| ats.is_empty()) else { return Ok(None) };
            texts |= field.is == Is::Text;
            one = Some((low, high - i64::from(field.grows), field.grows, field.across.len() + 1));
        }
        let Some((low, high, grows, sides)) = one else { return Ok(None) };
        Ok(Some(Many { list: expr.clone(), members, grows, low, high, sides, texts }))
    }

    /// The slot of a place of a field: `prices[3]`, `board[x, y]`.
    pub(super) fn slot_at(&self, whose: &Expr, field: &Field, ats: Vec<Expr>, write: bool) -> Res<Expr> {
        let shown = camel(&field.name, false);
        let here = self.here.rows.iter().any(|row| row.name == field.name && row.slot == field.slot) && field.of.is_none();
        let Some(first) = field.bounds else {
            return if ats.is_empty() { Ok(Expr::Int(field.slot)) } else { Err(format!("`{shown}` is one value, not a list")) };
        };
        let sides: Vec<(i64, i64)> = std::iter::once(first).chain(field.across.iter().copied()).collect();
        if ats.len() != sides.len() {
            let places: Vec<String> = sides.iter().map(|(low, _)| low.to_string()).collect();
            return Err(match (ats.len(), sides.len()) {
                (0, 1) => format!("`{shown}` is a list; say which one of it: `{shown}[{}]`", places[0]),
                (0, _) => format!("`{shown}` has {} sides; say which place of it: `{shown}[{}]`", sides.len(), places.join(", ")),
                (_, 1) => format!("`{shown}` is a single row: `{shown}[{}]`", places[0]),
                (_, n) => format!("`{shown}` has {n} sides, so a place of it is told by {n} numbers: `{shown}[{}]`", places.join(", ")),
            });
        }
        // how many slots one step of each side is
        let steps: Vec<i64> = (0..sides.len()).map(|n| sides[n + 1..].iter().map(|(low, high)| high - low + 1).product()).collect();
        let (mut still, mut moving, mut tests) = (0i64, Vec::new(), Vec::new());
        for ((at, (low, high)), step) in ats.iter().zip(&sides).zip(&steps) {
            let inside = is_sure(at);
            let at = self.value(inside.unwrap_or(at))?;
            if self.fractions && self.real(&at, false)?.1 == super::real::Of::Real {
                return Err(super::real::too_fine(&format!("the place in `{shown}`"), &at));
            }
            let high = high - i64::from(field.grows);
            match self.value_of(&at) {
                Some(n) if n < super::REG0 => {
                    if inside.is_none() && !(*low..=high).contains(&n) {
                        return Err(if field.grows { format!("`{shown}` has no {n}: it begins at 1 and holds {high} at most") } else { format!("`{shown}` has no {n}: it goes from {low} to {high}") });
                    }
                    if inside.is_none() && field.grows {
                        tests.push((Expr::Int(n), *low, high));
                    }
                    still += (n - low) * step;
                }
                _ => {
                    let known = matches!(&at, Expr::Name(name) if self.here.inside.iter().rev().find(|(known, ..)| known == name).is_some_and(|(_, from, to)| from >= low && *to <= high));
                    if inside.is_none() && (!known || field.grows) {
                        tests.push((at.clone(), *low, high));
                    }
                    still -= low * step;
                    moving.push((at, *step));
                }
            }
        }
        if moving.is_empty() && tests.is_empty() && !here {
            return Ok(Expr::Int(field.slot + still));
        }
        // always a sum of its own, so that two mods can be put together (`uw_decomp::fields::apart`): of one row, its
        // place 0 is added; of any other, its first slot
        let mut from = field.slot;
        if sides.len() == 1 && !here {
            if moving.is_empty() {
                moving.push((Expr::Int(still + sides[0].0), 1));
            }
            (from, still) = (field.slot - sides[0].0, 0);
        } else if here {
            // every list of a procedure is part of one
            let whole = self.native.own_lists().find(|field| field.name == HERE).map_or(0, |field| field.slot);
            still += from - whole;
            from = whole;
        }
        let mut sum: Option<Expr> = None;
        let mut and = |value: Expr| sum = Some(match sum.take() {
            Some(sum) => bin("+", sum, value),
            None => value,
        });
        for (at, step) in moving {
            and(if step == 1 { at } else { bin("*", at, Expr::Int(step)) });
        }
        if here {
            and(name(BASE));
        }
        let sum = match sum {
            None => Expr::Int(from),
            Some(sum) if still > 0 => bin("+", bin("+", sum, Expr::Int(still)), Expr::Int(from)),
            Some(sum) if still < 0 => bin("+", bin("-", sum, Expr::Int(-still)), Expr::Int(from)),
            Some(sum) => bin("+", sum, Expr::Int(from)),
        };
        if tests.is_empty() {
            return Ok(sum);
        }
        let mut args = vec![sum, Expr::Int(if write { NOWHERE } else { NOTHING })];
        for (at, low, high) in tests {
            let high = if field.grows { self.count_of(whose, field, here)? } else { Expr::Int(high) };
            args.extend([at, Expr::Int(low), high]);
        }
        Ok(call(WITHIN, args))
    }

    /// How many the list has now.
    fn count_of(&self, whose: &Expr, field: &Field, here: bool) -> Res<Expr> {
        // a list of records is counted once, whichever of its values is asked for
        let mut whole = field.name.as_str();
        loop {
            let wanted = format!("{whole}.count");
            if here && self.is_local(&wanted) {
                return Ok(Expr::Name(wanted));
            }
            if let Some(count) = self.native.fields.iter().find(|other| !here && other.of == field.of && other.name == wanted) {
                return Ok(slot(whose, Expr::Int(count.slot)));
            }
            whole = whole.rsplit_once('.').map(|(whole, _)| whole).ok_or("this list has no count")?;
        }
    }

    /// Works out a place that may be outside: then it is where nothing is harmed.
    pub(super) fn place_within(&mut self, args: &[(Option<String>, Expr)], dest: Option<Arg>) -> Res<Arg> {
        let [(_, sum), (_, outside), tests @ ..] = args else { return Err("a place of a list is missing".to_owned()) };
        let outside = self.atom(outside)?;
        let at = self.temp();
        let sum = self.compute(sum, Some(at.clone()))?;
        if sum != at {
            self.push(self.native.codes.assign, vec![at.clone(), sum]);
        }
        let [low, high] = ["lt", "gt"].map(|op| self.code(op));
        let (low_code, high_code) = (low.or_else(|_| self.code("ge").map(|code| code | self.native.codes.neg))?, high?);
        for test in tests.chunks(3) {
            let [(_, place), (_, low), (_, high)] = test else { continue };
            let (place, low) = (self.atom(place)?, self.atom(low)?);
            let high = self.atom(high)?;
            self.push(self.native.codes.try_begin, Vec::new());
            self.push(low_code | self.native.codes.next, vec![place.clone(), low]);
            self.push(high_code, vec![place, high]);
            self.push(self.native.codes.assign, vec![at.clone(), outside.clone()]);
            self.push(self.native.codes.try_end, Vec::new());
        }
        if let Some(dest) = dest {
            self.push(self.native.codes.assign, vec![dest.clone(), at]);
            return Ok(dest);
        }
        Ok(at)
    }

    /// A new name for a value the compiler needs on the way.
    fn fresh(&mut self) -> Expr {
        let Arg::Str(local) = self.temp() else { unreachable!("a temporary is a local") };
        Expr::Name(local[1..].to_owned())
    }

    /// `value` as it can be read again and again: which place is worked out once.
    fn settled(&mut self, value: &Expr, before: &mut Vec<Kind>) -> Res<Expr> {
        Ok(match value {
            Expr::Slot(list, at) if !matches!(&**at, Expr::Int(_) | Expr::Name(_)) && is_sure(at).is_none() => {
                let list = self.settled(list, before)?;
                let place = self.fresh();
                before.push(set(place.clone(), (**at).clone()));
                slot(&list, place)
            }
            Expr::Slot(list, at) => slot(&self.settled(list, before)?, (**at).clone()),
            Expr::Dot(object, word) => Expr::Dot(Box::new(self.settled(object, before)?), word.clone()),
            Expr::Call(callee, args) if let (Expr::Name(random), [(None, list)]) = (&**callee, args.as_slice())
                && random == "random"
                && let Some(many) = self.many(list)? =>
            {
                let place = self.fresh();
                before.push(set(place.clone(), self.some_place(&many)?));
                slot(list, sure(place))
            }
            other => other.clone(),
        })
    }

    fn last_of(&self, many: &Many) -> Expr {
        if many.grows { dot(&many.list, "count") } else { Expr::Int(many.high) }
    }

    /// One of its places, by chance.
    fn some_place(&self, many: &Many) -> Res<Expr> {
        self.one_row(many)?;
        let random = Expr::Dot(Box::new(name("math")), "random_in_range".to_owned());
        Ok(Expr::Call(Box::new(random), vec![(None, Expr::Int(many.low)), (None, one_more(self.last_of(many)))]))
    }

    fn one_row(&self, many: &Many) -> Res<()> {
        if many.sides > 1 {
            let shown = self.shown_list(&many.list);
            return Err(format!("`{shown}` has {} sides, and only a single row can be gone over at once: let two numbers go over it, one `for` inside the other", many.sides));
        }
        Ok(())
    }

    fn shown_list(&self, list: &Expr) -> String {
        self.ways(list).pop().map_or_else(|| "this list".to_owned(), |(_, name, _)| name.split('.').map(|word| camel(word, false)).collect::<Vec<_>>().join("."))
    }

    /// `Random(debts)` as a value.
    pub(super) fn random_of(&self, expr: &Expr) -> Res<Option<Expr>> {
        let Expr::Call(callee, args) = expr else { return Ok(None) };
        let (Expr::Name(random), [(None, list)]) = (&**callee, args.as_slice()) else { return Ok(None) };
        if random != "random" || self.native.script_params(random).is_some() {
            return Ok(None);
        }
        let Some(many) = self.many(list)? else { return Ok(None) };
        let place = self.some_place(&many)?;
        self.value(&slot(list, sure(place))).map(Some)
    }

    // ---- lines ----------------------------------------------------------------------------------------

    /// A line about a whole list or a whole record, as lines about its values.
    pub(super) fn list_line(&mut self, kind: &Kind, line: u32) -> Res<Option<Vec<Stmt>>> {
        if self.native.fields.is_empty() && self.native.records.is_empty() || self.of_game {
            return Ok(None);
        }
        let mut out = Vec::new();
        match kind {
            Kind::Set(place, value) => {
                let Some(members) = self.parts_of(place)? else {
                    if let (Some(_), Expr::Name(name)) = (self.parts_of(value)?, place) {
                        return Err(format!("this is a whole record, and `{}` holds one value; say which one of it, or tell it as such a record: `var {0}: {};`", camel(name, false), self.a_record(value)));
                    }
                    return Ok(None);
                };
                if self.many(place)?.is_some() {
                    return Ok(None);
                }
                let (place, value) = (self.settled(place, &mut out)?, self.settled(value, &mut out)?);
                self.whole_set(&place, &value, &members, &mut out)?;
            }
            Kind::Run(expr) => {
                let Some((list, word, args)) = asked_of(expr) else { return Ok(None) };
                let Some(many) = self.many(list)? else { return Ok(None) };
                self.done_with(&many, word, args, line, &mut out)?;
            }
            Kind::Var(told) => return self.told_here(told, line),
            _ => return Ok(None),
        }
        Ok(Some(at_line(out, line)))
    }

    fn a_record(&self, value: &Expr) -> String {
        let has = self.parts_of(value).ok().flatten().unwrap_or_default();
        let same = |all: &Vec<(String, String)>| all.len() == has.len() && all.iter().zip(&has).all(|((name, _), other)| name == other);
        self.native.records.iter().find(|(_, all)| same(all)).map_or("Deal".to_owned(), |(name, _)| camel(name, true))
    }

    /// Each value of a record on its own.
    fn whole_set(&self, place: &Expr, value: &Expr, members: &[String], out: &mut Vec<Kind>) -> Res<()> {
        if let Expr::Call(callee, args) = value
            && let Expr::Name(record) = &**callee
            && let Some((_, all)) = self.native.records.iter().find(|(name, _)| name == record)
        {
            let shown = || format!("`{}({})`", camel(record, true), all.iter().map(|(name, _)| camel(name, false)).collect::<Vec<_>>().join(", "));
            if args.len() != all.len() || all.len() != members.len() || args.iter().any(|(label, _)| label.is_some()) {
                return Err(format!("a `{}` is made of all its values, in this order: {}", camel(record, true), shown()));
            }
            out.extend(members.iter().zip(args).map(|(member, (_, arg))| set(dot(place, member), arg.clone())));
            return Ok(());
        }
        let has = self.parts_of(value)?;
        if has.as_deref() != Some(members) {
            let wanted = self.a_record(place);
            return Err(match has {
                Some(_) => format!("a `{wanted}` belongs here, and this is a `{}`", self.a_record(value)),
                None => format!("a whole `{wanted}` belongs here, and this is one value; make one with `{wanted}({})`, or give one of its values: `….{} := …;`", members.iter().map(|name| camel(name, false)).collect::<Vec<_>>().join(", "), camel(&members[0], false)),
            });
        }
        out.extend(members.iter().map(|member| set(dot(place, member), dot(value, member))));
        Ok(())
    }

    /// Puts `value` at a place of the list.
    fn put(&self, many: &Many, at: Expr, value: &Expr, out: &mut Vec<Kind>) -> Res<()> {
        let place = slot(&many.list, sure(at));
        if many.members == [""] {
            out.push(set(place, value.clone()));
            return Ok(());
        }
        self.whole_set(&place, value, &many.members, out)
    }

    /// `debts.add(one)`, `debts.remove(one)` …
    fn done_with(&mut self, many: &Many, word: &str, args: &[(Option<String>, Expr)], line: u32, out: &mut Vec<Kind>) -> Res<()> {
        let shown = self.shown_list(&many.list);
        let words = "`add`, `remove`, `removeAt`, `clear`, `sort`";
        if !matches!(word, "add" | "append" | "push" | "insert" | "remove" | "delete" | "remove_at" | "clear" | "sort" | "sort_backwards") {
            return Err(match word {
                "count" | "has" | "length" | "size" | "contains" => format!("this line does nothing: `{shown}.{}` is something to ask", camel(word, false)),
                _ => format!("a list has no `.{}`; what can be done with one is {words}", camel(word, false)),
            });
        }
        let known = match word {
            "append" | "push" | "insert" => Some("add"),
            "delete" => Some("remove"),
            _ => None,
        };
        if let Some(known) = known {
            return Err(format!("a list has no `.{}`; it is `{shown}.{known}(…)`", camel(word, false)));
        }
        if !many.grows && !word.starts_with("sort") {
            return Err(format!("`{shown}` always has all its places, from {} to {}; one that grows is told as `{shown}: list[{}] of …`", many.low, many.high, many.high - many.low + 1));
        }
        self.one_row(many)?;
        let count = self.last_of(many);
        let values: Vec<&Expr> = args.iter().map(|(_, arg)| arg).collect();
        match (word, values.as_slice()) {
            ("add", [value]) => {
                let value = self.settled(value, out)?;
                let mut body = Vec::new();
                self.put(many, one_more(count.clone()), &value, &mut body)?;
                body.push(set(count.clone(), one_more(count.clone())));
                let full = vec![set(nowhere(), Expr::Int(1))];
                out.push(Kind::Arms(vec![(Some(compare("<", count, Expr::Int(many.high))), at_line(body, line)), (None, at_line(full, line))]));
            }
            ("add", several) if several.len() > 1 && many.members.len() == several.len() => {
                let name = self.a_record(&many.list);
                return Err(format!("one `{name}` is added at a time: `{shown}.add({name}(…))`"));
            }
            ("add", _) => return Err(format!("say what is added: `{shown}.add(…);`")),
            ("clear", []) => out.push(set(count, Expr::Int(0))),
            ("remove_at", [at]) => self.taken_out(many, (*at).clone(), line, out)?,
            ("remove", [one]) => {
                // the one the loop is at
                let running = self.running(&many.list, one)?;
                if let Some(at) = running {
                    return self.taken_out(many, at, line, out);
                }
                if many.members != [""] {
                    let (at, kind) = (self.value(one)?, self.parts_of(one)?);
                    if kind.is_some() || self.kind(&at).is_some() {
                        return Err(format!("which one of `{shown}` is it? In `for one in {shown} do` it is `{shown}.remove(one)`; anywhere else say its place: `{shown}.removeAt(1)`"));
                    }
                    return self.taken_out(many, (*one).clone(), line, out);
                }
                if many.texts {
                    return Err(format!("two texts cannot be compared: the game has no question for that. Say which place of it is taken out: `{shown}.removeAt(1)`"));
                }
                let (at, turn) = (self.fresh(), self.fresh());
                out.push(set(at.clone(), Expr::Int(0)));
                let same = compare("==", slot(&many.list, sure(turn.clone())), (*one).clone());
                let found = when(same, vec![set(at.clone(), turn.clone())], line);
                out.push(over(&turn, Expr::Int(1), one_more(count), Some(compare("==", at.clone(), Expr::Int(0))), false, vec![found], line));
                let mut body = Vec::new();
                self.taken_out(many, at.clone(), line, &mut body)?;
                out.push(when(compare(">", at, Expr::Int(0)), body, line));
            }
            ("remove" | "remove_at", _) => return Err(format!("say which one is taken out: `{shown}.{}(…);`", camel(word, false))),
            ("clear", _) => return Err(format!("`{shown}.clear;` takes nothing: the whole list is empty then")),
            (_, by) if by.len() < 2 => self.in_order(many, by.first().copied(), word == "sort_backwards", line, out)?,
            _ => return Err(format!("a list is sorted by one value: `{shown}.sort by level;`")),
        }
        Ok(())
    }

    /// The place a running loop over the same list is at, when `one` is the name that goes over it.
    fn running(&self, list: &Expr, one: &Expr) -> Res<Option<Expr>> {
        let Expr::Name(one) = one else { return Ok(None) };
        let whose = self.whose_list(list)?;
        Ok(self.here.loops.iter().rev().find(|running| running.var == *one && running.fixed && Some(&running.whose) == whose.as_ref()).map(|running| running.at.clone()))
    }

    /// A list by what it is, however it was written.
    fn whose_list(&self, list: &Expr) -> Res<Option<Way>> {
        let ways = self.ways(list);
        for (object, name, _) in ways.into_iter().rev() {
            let begins = |field: &&Field| field.name == name || field.name.strip_prefix(&name).is_some_and(|rest| rest.starts_with('.'));
            match object {
                None if self.here.rows.iter().any(|field| begins(&field)) || self.native.own_lists().any(|field| begins(&field)) => return Ok(Some((None, name, Vec::new()))),
                None => {}
                Some(object) => {
                    let Some(field) = self.native.fields.iter().filter(|field| field.of.is_some()).find(begins).map(|field| field.name.clone()) else { continue };
                    if let Some((object, _)) = self.whose(&object, &field)? {
                        return Ok(Some((Some(object), name, Vec::new())));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Takes the one at `at` out; the ones behind it move up, and it stands behind the last one, where a loop that is
    /// at it still finds it.
    fn taken_out(&mut self, many: &Many, at: Expr, line: u32, out: &mut Vec<Kind>) -> Res<()> {
        let count = self.last_of(many);
        let (place, turn) = (self.fresh(), self.fresh());
        out.push(set(place.clone(), at));
        let one = |at: Expr, member: &str| dot(&slot(&many.list, sure(at)), member);
        let each = |to: &Expr, from: &Expr| many.members.iter().map(|member| set(raw(one(to.clone(), member)), raw(one(from.clone(), member)))).collect::<Vec<_>>();
        let behind = one_more(count.clone());
        let mut body = each(&behind, &place);
        body.push(over(&turn, place.clone(), one_more(count.clone()), None, false, each(&turn, &one_more(turn.clone())), line));
        body.push(set(count.clone(), bin("-", count.clone(), Expr::Int(1))));
        let whose = self.whose_list(&many.list)?;
        for running in self.here.loops.clone().into_iter().filter(|running| Some(&running.whose) == whose.as_ref()) {
            let same = |sign| compare(sign, place.clone(), running.at.clone());
            let more = |body: &mut Vec<Kind>| body.push(set(running.gone.clone(), one_more(running.gone.clone())));
            let mut this = vec![set(running.at.clone(), one_more(count.clone()))];
            if !running.backwards {
                more(&mut this);
            }
            let mut before = vec![set(running.at.clone(), bin("-", running.at.clone(), Expr::Int(1)))];
            more(&mut before);
            body.push(Kind::Arms(vec![(Some(same("==")), at_line(this, line)), (Some(same("<")), at_line(before, line))]));
            body.push(set(running.seen.clone(), count.clone()));
        }
        let inside = Cond::In(place, Expr::Range(Box::new(Expr::Int(1)), Box::new(one_more(count))));
        out.push(Kind::Arms(vec![(Some(inside), at_line(body, line)), (None, at_line(vec![set(nowhere(), Expr::Int(1))], line))]));
        Ok(())
    }

    /// The smallest first; those that are the same stay as they stood.
    fn in_order(&mut self, many: &Many, by: Option<&Expr>, backwards: bool, line: u32, out: &mut Vec<Kind>) -> Res<()> {
        let shown = self.shown_list(&many.list);
        if !many.grows {
            return Err(format!("only a list that grows can be sorted: `{shown}: list[{}] of …`", many.high - many.low + 1));
        }
        if by.is_none() && (many.members != [""] || many.texts) {
            return Err(format!("say by what `{shown}` is sorted: `{shown}.sort by {};`", many.members.first().filter(|name| !name.is_empty()).map_or("level".to_owned(), |name| camel(name, false))));
        }
        let count = self.last_of(many);
        let one = |at: Expr| slot(&many.list, sure(at));
        let key = |at: Expr| by.map_or_else(|| one(at.clone()), |by| of_each(&one(at.clone()), by));
        if self.is_text(&self.value(&key(Expr::Int(1)))?) {
            return Err(format!("a list is sorted by a number, not by a text: `{shown}.sort by level;`"));
        }
        let each = |to: &Expr, from: &Expr| many.members.iter().map(|member| set(raw(dot(&one(to.clone()), member)), raw(dot(&one(from.clone()), member)))).collect::<Vec<_>>();
        let [turn, back, to, value] = std::array::from_fn(|_| self.fresh());
        let behind = one_more(count.clone());
        let mut body = each(&behind, &turn);
        body.push(set(value.clone(), key(turn.clone())));
        body.push(set(to.clone(), turn.clone()));
        let later = compare(if backwards { "<" } else { ">" }, key(back.clone()), value);
        let mut moved = each(&one_more(back.clone()), &back);
        moved.push(set(to.clone(), back.clone()));
        // only from the place it stands at now on: the first one that is not later ends it
        let next = compare("==", to.clone(), one_more(back.clone()));
        body.push(over(&back, Expr::Int(1), turn.clone(), Some(next), true, vec![when(later, moved, line)], line));
        body.extend(each(&to, &behind));
        out.push(over(&turn, Expr::Int(2), behind, None, false, body, line));
        Ok(())
    }

    /// `if debts.has(Ymira) then`, `if Ymira in guests then`
    pub(super) fn in_a_list(&self, cond: &Cond) -> Res<Option<Cond>> {
        let (list, one) = match cond {
            Cond::Test(expr) => match asked_of(expr) {
                Some((list, "has", [(None, one)])) => (list, one),
                Some((list, "contains" | "includes", _)) if self.many(list)?.is_some() => return Err(format!("whether something is in a list is asked with `{0}.has(…)`", self.shown_list(list))),
                _ => return Ok(None),
            },
            Cond::In(one, list) => (list, one),
            _ => return Ok(None),
        };
        let Some(many) = self.many(list)? else { return Ok(None) };
        self.one_row(&many)?;
        let shown = self.shown_list(list);
        if many.members != [""] {
            return Err(format!("a record cannot be looked for as a whole; go over the list and ask for one of its values: `for one in {shown} do if one.{} = … then`", camel(&many.members[0], false)));
        }
        if many.texts {
            return Err("two texts cannot be compared: the game has no question for that. Keep a number or a thing beside the text and ask about it".to_owned());
        }
        Ok(Some(Cond::Test(call(HAS, vec![list.clone(), one.clone()]))))
    }

    /// Goes on only when it is in the list (`negate`: when it is not).
    pub(super) fn has(&mut self, args: &[(Option<String>, Expr)], negate: bool) -> Res<()> {
        let [(_, list), (_, one)] = args else { return Err("say what the list may have: `guests.has(Ymira)`".to_owned()) };
        let many = self.many(list)?.ok_or("this is no list")?;
        let (found, turn) = (self.fresh(), self.fresh());
        let line = self.at;
        let same = compare("==", slot(list, sure(turn.clone())), one.clone());
        let yes = when(same, vec![set(found.clone(), Expr::Int(1))], line);
        let not_yet = compare("==", found.clone(), Expr::Int(0));
        let lines = vec![
            set(found.clone(), Expr::Int(0)),
            over(&turn, Expr::Int(many.low), one_more(self.last_of(&many)), Some(not_yet), false, vec![yes], line),
        ];
        self.said_in_lines(lines, line)?;
        let found = self.atom(&found)?;
        self.push(self.native.codes.eq, vec![found, Arg::Int(i64::from(!negate))]);
        Ok(())
    }

    /// Lines the compiler says itself, in the middle of one of the modder's.
    fn said_in_lines(&mut self, lines: Vec<Kind>, line: u32) -> Res<()> {
        let (fills, judged) = (self.fills.clone(), self.judged);
        self.body(&at_line(lines, line), false).map_err(|error| error.message)?;
        (self.fills, self.judged) = (fills, judged);
        Ok(())
    }

    // ---- lists of a procedure's own --------------------------------------------------------------------

    /// `var few: array[1..5] of integer; deal: Deal;` in a procedure.
    fn told_here(&mut self, told: &[(String, String)], line: u32) -> Res<Option<Vec<Stmt>>> {
        let is_ours = |kind: &str| kind.contains(' ') || self.native.records.iter().any(|(name, _)| name == kind);
        if !told.iter().any(|(_, kind)| is_ours(kind)) {
            return Ok(None);
        }
        let (mut out, mut plain) = (Vec::new(), Vec::new());
        for (var, kind) in told {
            let shown = camel(var, false);
            if is_ours(kind) && self.is_set(var) {
                return Err(format!("a procedure is given single values, and `{shown}` is a whole record; give it the values it needs, or the place in a list of the mod: `{shown}: integer`"));
            }
            if is_ours(kind) && self.native.own_lists().any(|field| field.name == *var || field.name.strip_prefix(var.as_str()).is_some_and(|rest| rest.starts_with('.'))) {
                return Err(format!("`{shown}` is a variable of the whole mod already; pick another name"));
            }
            let row = Row::told(kind).transpose().map_err(|error| error.message)?;
            let of = row.as_ref().map_or(kind.as_str(), |row| row.of.as_str()).to_owned();
            let members = self.native.records.iter().find(|(name, _)| *name == of).map(|(_, all)| all.clone());
            let Some(row) = row else {
                let Some(members) = members else {
                    plain.push((var.clone(), kind.clone()));
                    continue;
                };
                self.here.records.retain(|(name, _)| name != var);
                self.here.records.push((var.clone(), members.iter().map(|(name, _)| name.clone()).collect()));
                for (member, kind) in members {
                    let name = format!("{var}.{member}");
                    let begin = match kind.as_str() {
                        "integer" | "number" | "boolean" => Expr::Int(0),
                        "real" => Expr::Real(0),
                        "text" | "string" => Expr::Text(String::new()),
                        "position" | "pos" => return Err(format!("`{shown}.{}` is a position, and a procedure keeps one in a variable of its own: `var {}: Position;`", camel(&member, false), camel(&member, false))),
                        _ => Expr::Int(-1),
                    };
                    plain.push((name.clone(), kind));
                    out.push(set(Expr::Name(name), begin));
                }
                continue;
            };
            let members = members.unwrap_or_else(|| vec![(String::new(), of.to_owned())]);
            self.here.rows.retain(|field| field.name != *var && !field.name.starts_with(&format!("{var}.")));
            let from = self.here.used;
            for (member, kind) in members {
                let name = if member.is_empty() { var.clone() } else { format!("{var}.{member}") };
                if matches!(kind.as_str(), "text" | "string") {
                    return Err(format!("a procedure cannot keep a list of texts for itself: the game has room for a few only. Keep it in a variable of the mod, and empty it first: `var {shown}: list[20] of text;`"));
                }
                let mut sides = row.sides.iter().cloned();
                let told = Told { file: Default::default(), line: 0, of: None, name, is: kind, bounds: sides.next(), across: sides.collect(), grows: row.grows };
                let mut field = self.native.field_told(&told)?;
                field.slot = self.whole_here()? + self.here.used;
                self.here.used += field.len();
                self.here.rows.push(field);
            }
            if self.here.used > HERE_MOST {
                return Err(format!("the lists of one procedure hold {HERE_MOST} values at most; keep `{shown}` in a variable of the mod"));
            }
            self.set.insert(BASE.to_owned());
            if row.grows {
                plain.push((format!("{var}.count"), "integer".to_owned()));
                out.push(set(Expr::Name(format!("{var}.count")), Expr::Int(0)));
            } else {
                let turn = self.fresh();
                let place = bin("+", bin("+", turn.clone(), name(BASE)), Expr::Int(self.whole_here()?));
                out.push(over(&turn, Expr::Int(from), Expr::Int(self.here.used), None, false, vec![set(slot(&call("troop", vec![Expr::Int(0)]), place), Expr::Int(0))], line));
            }
        }
        if !plain.is_empty() {
            out.insert(0, Kind::Var(plain));
        }
        Ok(Some(at_line(out, line)))
    }

    /// The first slot of what procedures keep for themselves.
    fn whole_here(&self) -> Res<i64> {
        self.native.own_lists().find(|field| field.name == HERE).map(|field| field.slot).ok_or_else(|| "a list belongs into the `var` of a procedure of the mod, or of the mod itself".to_owned())
    }

    /// Room for the block's own lists before it begins, given back when it is over.
    pub(super) fn with_room(&mut self) -> Result<(), Error> {
        if self.here.used == 0 {
            return Ok(());
        }
        let line = self.at;
        let whole = Error { line, message: String::new(), judged: false };
        let error = |message: String| Error { message, ..whole.clone() };
        let ops = std::mem::take(&mut self.ops);
        let mut ats = std::mem::take(&mut self.ats);
        ats.resize(ops.len(), self.at);
        let stops = self.stops_at(&ops).is_some();
        let (from, went) = (self.fresh(), self.fresh());
        let used = Expr::Int(self.here.used);
        let too_deep = compare(">", name(BASE), Expr::Int(HERE_MOST - self.here.used));
        let mut before = vec![
            set(from.clone(), name(TOP)),
            set(name(BASE), from.clone()),
            when(too_deep, vec![set(nowhere(), Expr::Int(1)), set(name(BASE), Expr::Int(0))], 1),
            set(name(TOP), bin("+", name(BASE), used)),
        ];
        if stops {
            before.push(set(went.clone(), Expr::Int(0)));
        }
        let mut whole_ops: Vec<Op> = Vec::new();
        let part = |block: &mut Self, lines: Vec<Kind>| -> Result<Vec<Op>, Error> {
            block.said_in_lines(lines, 1).map_err(error)?;
            block.ats.clear();
            Ok(std::mem::take(&mut block.ops))
        };
        let begin = part(self, before)?;
        let end = part(self, vec![set(name(TOP), from)])?;
        let codes = &self.native.codes;
        let (try_begin, try_end, assign, eq) = (codes.try_begin, codes.try_end, codes.assign, codes.eq);
        let flag = self.atom(&went).map_err(error)?;
        whole_ops.extend(begin);
        if stops {
            whole_ops.push(Op { code: try_begin, args: Vec::new() });
        }
        let first = whole_ops.len();
        whole_ops.extend(ops);
        let last = whole_ops.len();
        if stops {
            whole_ops.push(Op { code: assign, args: vec![flag.clone(), Arg::Int(1)] });
            whole_ops.push(Op { code: try_end, args: Vec::new() });
        }
        whole_ops.extend(end);
        if stops {
            // what the block asked for did not hold: whoever began it is told so, as ever
            whole_ops.push(Op { code: eq, args: vec![flag, Arg::Int(1)] });
        }
        let mut lines = vec![ats.first().copied().unwrap_or(line); first];
        lines.extend(ats);
        lines.resize(whole_ops.len(), line);
        debug_assert!(last <= whole_ops.len());
        (self.ops, self.ats) = (whole_ops, lines);
        Ok(())
    }

    // ---- going over one --------------------------------------------------------------------------------

    /// `for debt in debts where … do`
    pub(super) fn over_a_list(&mut self, var: &str, list: &Expr, backwards: bool, only: Option<&Cond>, body: &[Stmt], line: u32) -> Result<bool, Error> {
        let at = |message: String| Error { line, message, judged: false };
        let Some(many) = self.many(list).map_err(at)? else { return Ok(false) };
        self.one_row(&many).map_err(at)?;
        let whose = self.whose_list(list).map_err(at)?.ok_or_else(|| at("this is no list".to_owned()))?;
        let mut before = Vec::new();
        let list = self.settled(list, &mut before).map_err(at)?;
        let many = Many { list: list.clone(), ..many };
        let [turn, place, gone, seen, was] = std::array::from_fn(|_| self.fresh());
        let count = self.last_of(&many);
        let asks = |word: &str| matches!(word, "remove" | "remove_at" | "clear");
        let calls = |word: &str| self.native.scripts.contains_key(&word.to_lowercase());
        let taken = many.grows && body.iter().any(|stmt| stmt.names(&asks));
        // a procedure may take one out as well
        let called = many.grows && body.iter().any(|stmt| stmt.names(&calls));
        let place = if taken || called { place } else { turn.clone() };
        let one = slot(&list, sure(place.clone()));
        let first = dot(&one, &many.members[0]);
        let (from, to) = (Expr::Int(many.low), one_more(count.clone()));
        let mut head = Vec::new();
        if taken || called {
            before.extend([set(gone.clone(), Expr::Int(0)), set(seen.clone(), count.clone()), set(place.clone(), Expr::Int(0))]);
            if called && !backwards {
                let known = !matches!(self.found(&first).map_err(at)?, Some((_, field, _)) if field.is == Is::Text);
                let less = compare("<", count.clone(), seen.clone());
                let mut took = vec![set(gone.clone(), bin("+", gone.clone(), bin("-", seen.clone(), count.clone())))];
                if known {
                    before.push(set(was.clone(), Expr::Int(0)));
                    // it still stands where it stood: what is gone stood behind it
                    let moved = Cond::Or(vec![compare(">", place.clone(), count.clone()), compare("!=", first.clone(), was.clone())]);
                    took = vec![when(moved, took, line)];
                }
                head.push(when(less, took, line));
            }
            head.push(set(seen.clone(), count.clone()));
            head.push(set(place.clone(), bin("-", turn.clone(), gone.clone())));
        }
        self.body(&at_line(before, line), false)?;
        let Expr::Name(turns) = &turn else { unreachable!("a name goes over a list") };
        self.loop_said(turns, &from, &to, backwards).map_err(at)?;
        self.body(&at_line(head, line), false)?;
        if taken || called {
            let inside = Cond::In(place.clone(), Expr::Range(Box::new(from), Box::new(one_more(count))));
            self.cond_said(&inside).map_err(at)?;
        }
        if called && !backwards && !matches!(self.found(&first).map_err(at)?, Some((_, field, _)) if field.is == Is::Text) {
            self.body(&at_line(vec![set(was, first)], line), false)?;
        }
        let shown = self.here.alias.len();
        if many.members != [""] || many.texts {
            self.here.alias.push((var.to_owned(), one));
        } else {
            self.read.borrow_mut().insert(var.to_owned());
            self.body(&at_line(vec![set(name(var), one)], line), false)?;
        }
        // in a procedure that was called more may have moved: then it is looked for
        let fixed = many.members != [""] || many.texts || !called && !gives(body, var);
        self.here.loops.push(Loop { whose, var: var.to_owned(), fixed, at: place, gone, seen, backwards });
        let said = (|| {
            if let Some(only) = only {
                self.cond_said(only).map_err(at)?;
            }
            self.repeated(body)
        })();
        self.here.loops.pop();
        self.here.alias.truncate(shown);
        said?;
        self.push(self.native.codes.try_end, Vec::new());
        Ok(true)
    }

    fn loop_said(&mut self, var: &str, from: &Expr, to: &Expr, backwards: bool) -> Res<()> {
        let to = self.own_value(to)?.into_owned();
        self.loop_head(var, &Expr::Range(Box::new(from.clone()), Box::new(to)), backwards)
    }

    /// `for n := 1 to 8 do`: `n` is one of these in the whole body, if no line of it gives it another value.
    pub(super) fn is_inside(&mut self, var: &str, over: &Expr, body: &[Stmt]) -> bool {
        let Expr::Range(low, high) = over else { return false };
        let (Some(low), Some(high)) = (self.fold(low), self.fold(high)) else { return false };
        if self.handed.contains(var) || gives(body, var) {
            return false;
        }
        self.here.inside.push((var.to_owned(), low, high - 1));
        true
    }

    pub(super) fn no_more_inside(&mut self) {
        self.here.inside.pop();
    }
}

/// May a line give `var` another value?
fn gives(stmts: &[Stmt], var: &str) -> bool {
    stmts.iter().any(|stmt| match &stmt.kind {
        Kind::Set(Expr::Name(name), _) | Kind::Change(_, Expr::Name(name), _) => name == var,
        Kind::Arms(arms) => arms.iter().any(|(_, body)| gives(body, var)),
        Kind::For { var: other, body, .. } => other == var || gives(body, var),
        // an operation may answer into it, and a procedure may give it back
        Kind::Run(Expr::Call(callee, args)) | Kind::Ask(Expr::Call(callee, args)) => matches!(&**callee, Expr::Name(_)) && args.iter().any(|(_, arg)| *arg == Expr::Name(var.to_owned())),
        _ => false,
    })
}

/// The place by itself: when one moves up, a text goes with its troop, and nothing is written anew.
fn raw(place: Expr) -> Expr {
    call(super::own::RAW, vec![place])
}

/// Where a value goes that has no place.
fn nowhere() -> Expr {
    slot(&call("troop", vec![Expr::Int(0)]), Expr::Int(NOWHERE))
}
