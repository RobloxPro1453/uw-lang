//! The states of a flow (ROADMAP D3k): its body cut at every `wait`, also inside `if`, `for` and `while`.
//!
//! Native has no jump, so a path that stops inside a block cannot go back into it. The body becomes a graph instead:
//! a [`State`] is a place the step script can go on from, its [`Code`] runs up to the next one. Statements with no
//! `wait`, `return` or jump out of a waiting loop inside them stay whole and are lowered as in any function.
//!
//! The states are numbered so that a path only goes back (`Plan::turns`) to the head of a loop, and each one comes
//! after a state that leads to it. Which locals a state keeps is read off the graph: in scope there, and read later
//! before a `let` gives them a new value.

use super::flow::block_waits;
use super::*;
use crate::ast::Wait;

pub(super) struct Plan {
    /// The steps of the start script.
    pub entry: Code,
    /// State `k` of the flow is `states[k - 1]`.
    pub states: Vec<State>,
    /// Some path goes back to an earlier state (a loop that waits).
    pub turns: bool,
}

pub(super) struct State {
    /// The `wait` to be over first; `None` runs on at once.
    pub wait: Option<Wait>,
    pub span: Span,
    /// The names declared so far, per block around this place.
    pub scopes: Scopes,
    /// The locals saved on the way here and read back.
    pub keeps: Vec<String>,
    pub code: Code,
}

#[derive(Default)]
pub(super) struct Code {
    pub items: Vec<Item>,
    pub term: Term,
}

pub(super) enum Item {
    Do(Stmt),
    /// A block opens / closes around the next items.
    Enter,
    Leave,
    /// The hidden counter of a loop and its bound.
    Bounds { counter: String, end: String, lo: Expr, hi: Expr, span: Span },
}

#[derive(Default)]
pub(super) enum Term {
    #[default]
    End,
    /// On to a state (its index in `Plan::states`).
    To(usize),
    If { cond: Expr, then: Box<Code>, otherwise: Box<Code>, span: Span },
}

/// Where a block goes when its last statement is done.
#[derive(Clone)]
enum Next {
    End,
    To(usize),
    /// On with these statements, back in the block at this depth.
    Inline { rest: Vec<Stmt>, depth: usize, next: Box<Next> },
}

/// Where `break` and `continue` of the waiting loop around a statement go.
struct Jumps {
    brk: Next,
    cont: Next,
}

type Scopes = Vec<Vec<String>>;

const NO_VALUE: &str = "a flow cannot give a value yet (D3k in the roadmap): write `return` alone";

/// True when `stmt` has to be taken apart: a `wait` or `return` is inside it, or (`in_loop`) a jump of the waiting
/// loop around it.
fn cuts(stmt: &Stmt, in_loop: bool) -> bool {
    match stmt {
        Stmt::Wait { .. } | Stmt::Return { .. } => true,
        Stmt::Break { .. } | Stmt::Continue { .. } => in_loop,
        Stmt::If { then, otherwise, .. } => then.iter().chain(otherwise.iter().flatten()).any(|s| cuts(s, in_loop)),
        Stmt::For { body, .. } | Stmt::While { body, .. } => body.iter().any(|s| cuts(s, false)),
        _ => false,
    }
}

/// False when no path reaches the end of the block.
fn falls_through(body: &[Stmt]) -> bool {
    !body.iter().any(|stmt| match stmt {
        Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::If { then, otherwise: Some(otherwise), .. } => !falls_through(then) && !falls_through(otherwise),
        _ => false,
    })
}

fn ident(text: &str, span: Span) -> Ident {
    Ident { text: text.to_owned(), span }
}

fn name_path(text: &str, span: Span) -> Path {
    Path { parts: vec![ident(text, span)], span }
}

fn compare(op: BinOp, name: &str, right: Expr, span: Span) -> Expr {
    Expr::Binary { op, left: Box::new(Expr::Path(name_path(name, span))), right: Box::new(right), span }
}

fn flag_set(flag: &str, span: Span) -> Expr {
    compare(BinOp::Eq, flag, Expr::Number { milli: 1000, span }, span)
}

/// A loop with a `return` but no `wait` in it stays a plain loop: the `return` sets `flag` and leaves the loop.
fn loop_with_breaks(stmt: &Stmt, flag: &str) -> Stmt {
    let mut stmt = stmt.clone();
    if let Stmt::For { body, .. } | Stmt::While { body, .. } = &mut stmt {
        *body = returns_to_breaks(body, flag);
    }
    stmt
}

fn returns_to_breaks(body: &[Stmt], flag: &str) -> Block {
    let mut out = Vec::new();
    for stmt in body {
        match stmt {
            Stmt::Return { span, .. } => {
                let value = Expr::Number { milli: 1000, span: *span };
                out.push(Stmt::Assign { place: name_path(flag, *span), op: AssignOp::Set, value, span: *span });
                out.push(Stmt::Break { span: *span });
            }
            Stmt::If { cond, then, otherwise, span } => out.push(Stmt::If {
                cond: cond.clone(),
                then: returns_to_breaks(then, flag),
                otherwise: otherwise.as_ref().map(|o| returns_to_breaks(o, flag)),
                span: *span,
            }),
            Stmt::For { .. } | Stmt::While { .. } if cuts(stmt, false) => {
                let span = stmt_span(stmt);
                out.push(loop_with_breaks(stmt, flag));
                out.push(Stmt::If { cond: flag_set(flag, span), then: vec![Stmt::Break { span }], otherwise: None, span });
            }
            other => out.push(other.clone()),
        }
    }
    out
}

/// The first `return` with a value, or one that does not end its block (the same rules as in any function).
fn bad_return(body: &[Stmt]) -> Option<(Span, &'static str)> {
    body.iter().enumerate().find_map(|(index, stmt)| match stmt {
        Stmt::Return { value: Some(value), .. } => Some((value.span(), NO_VALUE)),
        Stmt::Return { span, .. } if index + 1 != body.len() => {
            Some((*span, "`return` must end its block: nothing after it would run"))
        }
        Stmt::If { then, otherwise, .. } => bad_return(then).or_else(|| otherwise.as_ref().and_then(|o| bad_return(o))),
        Stmt::For { body, .. } | Stmt::While { body, .. } => bad_return(body),
        _ => None,
    })
}

pub(super) struct Planner<'c, 'a> {
    ctx: &'c mut Ctx<'a>,
    states: Vec<State>,
    hidden: usize,
}

impl<'c, 'a> Planner<'c, 'a> {
    pub fn new(ctx: &'c mut Ctx<'a>) -> Self {
        Planner { ctx, states: Vec::new(), hidden: 0 }
    }

    pub fn plan(mut self, params: Vec<String>, body: &Block) -> Result<Plan, Error> {
        if let Some((at, message)) = bad_return(body) {
            return Err(self.ctx.error(at, message));
        }
        let entry = self.code(body, &Next::End, None, vec![params])?;
        let mut plan = number(entry, self.states);
        keep(&mut plan);
        Ok(plan)
    }

    fn state(&mut self, wait: Option<Wait>, span: Span, scopes: &Scopes) -> usize {
        self.states.push(State { wait, span, scopes: scopes.clone(), keeps: Vec::new(), code: Code::default() });
        self.states.len() - 1
    }

    fn hidden(&mut self, what: &str) -> String {
        self.hidden += 1;
        format!("_uw_flow{}_{what}", self.hidden)
    }

    fn code(&mut self, body: &[Stmt], next: &Next, jumps: Option<&Jumps>, scopes: Scopes) -> Result<Code, Error> {
        let mut items = Vec::new();
        let term = self.fill(&mut items, body, next, jumps, scopes)?;
        Ok(Code { items, term })
    }

    /// The end of a block: on to what follows it.
    fn leave(&mut self, items: &mut Vec<Item>, next: &Next, jumps: Option<&Jumps>, mut scopes: Scopes) -> Result<Term, Error> {
        match next {
            Next::End => Ok(Term::End),
            Next::To(state) => Ok(Term::To(*state)),
            Next::Inline { rest, depth, next } => {
                while scopes.len() > *depth {
                    scopes.pop();
                    items.push(Item::Leave);
                }
                self.fill(items, rest, next, jumps, scopes)
            }
        }
    }

    /// What follows a statement several paths come out of: one place they all go to.
    fn meet(&mut self, rest: &[Stmt], next: &Next, jumps: Option<&Jumps>, scopes: &Scopes, span: Span) -> Result<Next, Error> {
        if rest.is_empty() && !matches!(next, Next::Inline { .. }) {
            return Ok(next.clone());
        }
        let state = self.state(None, span, scopes);
        self.states[state].code = self.code(rest, next, jumps, scopes.clone())?;
        Ok(Next::To(state))
    }

    /// `body` into `items`, up to the first statement that has to be taken apart; gives where it goes from there.
    fn fill(&mut self, items: &mut Vec<Item>, body: &[Stmt], next: &Next, jumps: Option<&Jumps>, mut scopes: Scopes) -> Result<Term, Error> {
        for (index, stmt) in body.iter().enumerate() {
            let rest = &body[index + 1..];
            if !cuts(stmt, jumps.is_some()) {
                if let Some(scope) = scopes.last_mut() {
                    match stmt {
                        Stmt::Let { name, .. } => scope.push(name.text.clone()),
                        Stmt::LetTuple { names, .. } => scope.extend(names.iter().map(|n| n.text.clone())),
                        _ => {}
                    }
                }
                items.push(Item::Do(stmt.clone()));
                continue;
            }
            return match stmt {
                Stmt::Wait { what, span } => {
                    let state = self.state(Some(what.clone()), *span, &scopes);
                    self.states[state].code = self.code(rest, next, jumps, scopes)?;
                    Ok(Term::To(state))
                }
                Stmt::Return { .. } => Ok(Term::End),
                Stmt::Break { span } | Stmt::Continue { span } => {
                    let brk = matches!(stmt, Stmt::Break { .. });
                    if !rest.is_empty() {
                        let word = if brk { "break" } else { "continue" };
                        return Err(self.ctx.error(*span, &format!("`{word}` must end its block: nothing after it would run")));
                    }
                    match jumps {
                        Some(to) => self.leave(items, if brk { &to.brk } else { &to.cont }, jumps, scopes),
                        None => Ok(Term::End), // not cut without a loop
                    }
                }
                Stmt::If { cond, then, otherwise, span } => {
                    let otherwise = otherwise.as_deref().unwrap_or_default();
                    let after = if falls_through(then) && falls_through(otherwise) {
                        self.meet(rest, next, jumps, &scopes, *span)?
                    } else {
                        // one path comes out (`if c { return }`): it simply runs on
                        Next::Inline { rest: rest.to_vec(), depth: scopes.len(), next: Box::new(next.clone()) }
                    };
                    scopes.push(Vec::new());
                    let then = Box::new(self.code(then, &after, jumps, scopes.clone())?);
                    let otherwise = Box::new(self.code(otherwise, &after, jumps, scopes)?);
                    Ok(Term::If { cond: cond.clone(), then, otherwise, span: *span })
                }
                _ if block_waits(std::slice::from_ref(stmt)).is_some() => {
                    let after = self.meet(rest, next, jumps, &scopes, stmt_span(stmt))?;
                    self.waiting_loop(items, stmt, after, scopes)
                }
                _ => {
                    // a plain loop with a `return` in it
                    let span = stmt_span(stmt);
                    let flag = self.hidden("return");
                    let leave = vec![Stmt::Return { value: None, span }];
                    let mut body = vec![
                        Stmt::Let { name: ident(&flag, span), value: Expr::Number { milli: 0, span }, span },
                        loop_with_breaks(stmt, &flag),
                        Stmt::If { cond: flag_set(&flag, span), then: leave, otherwise: None, span },
                    ];
                    body.extend_from_slice(rest);
                    self.fill(items, &body, next, jumps, scopes)
                }
            };
        }
        self.leave(items, next, jumps, scopes)
    }

    /// The hidden counter of a loop, in a block of its own: gives its name, the test for one more turn and the step.
    fn counter(&mut self, items: &mut Vec<Item>, scopes: &mut Scopes, lo: Expr, hi: Expr, span: Span) -> (String, Expr, Stmt) {
        let (counter, end) = (self.hidden("n"), self.hidden("end"));
        items.push(Item::Enter);
        items.push(Item::Bounds { counter: counter.clone(), end: end.clone(), lo, hi, span });
        scopes.push(vec![counter.clone(), end.clone()]);
        let more = compare(BinOp::Lt, &counter, Expr::Path(name_path(&end, span)), span);
        let value = Expr::Number { milli: 1000, span };
        let step = Stmt::Assign { place: name_path(&counter, span), op: AssignOp::Add, value, span };
        (counter, more, step)
    }

    /// A `for` or `while` with a `wait` inside. Its head is a state of its own: every turn starts there.
    fn waiting_loop(&mut self, items: &mut Vec<Item>, stmt: &Stmt, after: Next, mut scopes: Scopes) -> Result<Term, Error> {
        let span = stmt_span(stmt);
        let (cond, body, step) = match stmt {
            Stmt::While { cond, max: None, body, .. } => (cond.clone(), body.clone(), None),
            Stmt::While { cond, max: Some(max), body, .. } => {
                if matches!(max, Expr::Number { milli, .. } if *milli < 1000) {
                    return Err(self.ctx.error(max.span(), "`max` is the most turns the loop may run: at least 1"));
                }
                let (_, more, step) = self.counter(items, &mut scopes, Expr::Number { milli: 0, span }, max.clone(), span);
                let cond = Expr::Binary { op: BinOp::And, left: Box::new(more), right: Box::new(cond.clone()), span };
                (cond, body.clone(), Some(step))
            }
            Stmt::For { var, iter, filter, body, .. } => {
                let (lo, hi, list) = self.counted_iter(iter, span)?;
                let (counter, more, step) = self.counter(items, &mut scopes, lo, hi, span);
                let count = Expr::Path(name_path(&counter, span));
                let value = match list {
                    Some(list) => Expr::Index { list, index: Box::new(count), span },
                    None => count,
                };
                let mut turn = vec![Stmt::Let { name: var.clone(), value, span }];
                match filter {
                    Some(cond) => turn.push(Stmt::If { cond: cond.clone(), then: body.clone(), otherwise: None, span }),
                    None => turn.extend(body.iter().cloned()),
                }
                (more, turn, Some(step))
            }
            _ => return Err(self.ctx.error(span, "`wait` cannot be inside this statement")),
        };
        let head = self.state(None, span, &scopes);
        let again = match step {
            Some(step) => Next::Inline { rest: vec![step], depth: scopes.len(), next: Box::new(Next::To(head)) },
            None => Next::To(head),
        };
        scopes.push(Vec::new());
        let otherwise = Box::new(self.code(&[], &after, None, scopes.clone())?);
        let jumps = Jumps { brk: after, cont: again.clone() };
        let then = Box::new(self.code(&body, &again, Some(&jumps), scopes)?);
        self.states[head].code = Code { items: Vec::new(), term: Term::If { cond, then, otherwise, span } };
        Ok(Term::To(head))
    }

    /// The bounds of a `for` that can stop and go on later: a range, or a list (by index). The engine's own loops
    /// (`try_for_agents` …) run in one go, and what they visit may be gone after a `wait`.
    fn counted_iter(&mut self, iter: &Expr, span: Span) -> Result<(Expr, Expr, Option<Path>), Error> {
        if let Expr::Tuple { items, .. } = iter {
            if let [lo, hi] = items.as_slice() {
                return Ok((lo.clone(), hi.clone(), None));
            }
        }
        if let Expr::Path(path) = iter {
            self.ctx.begin_block(); // only asked whether it is a list: the operations are dropped
            let list = self.ctx.list_target(path);
            self.ctx.end_block();
            if list?.is_some() {
                let mut length = path.clone();
                length.parts.push(ident("length", span));
                return Ok((Expr::Number { milli: 0, span }, Expr::Path(length), Some(path.clone())));
            }
        }
        Err(self.ctx.error(
            iter.span(),
            "a `for` with a `wait` inside goes over a range (`0..5`) or a list: the engine walks its own objects in one go\n\
             help: put the objects in a list first, then `for x in that_list { … wait … }`",
        ))
    }
}

/// Every state `code` goes to, in the order written.
fn targets(code: &Code, out: &mut Vec<usize>) {
    match &code.term {
        Term::End => {}
        Term::To(state) => out.push(*state),
        Term::If { then, otherwise, .. } => {
            targets(then, out);
            targets(otherwise, out);
        }
    }
}

fn renumber(code: &mut Code, new: &BTreeMap<usize, usize>) {
    match &mut code.term {
        Term::End => {}
        Term::To(state) => *state = new[state],
        Term::If { then, otherwise, .. } => {
            renumber(then, new);
            renumber(otherwise, new);
        }
    }
}

fn visit(state: usize, states: &[State], seen: &mut BTreeSet<usize>, done: &mut Vec<usize>) {
    if !seen.insert(state) {
        return;
    }
    let mut next = Vec::new();
    targets(&states[state].code, &mut next);
    for state in next.into_iter().rev() {
        visit(state, states, seen, done);
    }
    done.push(state);
}

/// The reachable states in reverse postorder: every path goes forward, except back to the head of a loop.
fn number(mut entry: Code, states: Vec<State>) -> Plan {
    let (mut seen, mut done, mut first) = (BTreeSet::new(), Vec::new(), Vec::new());
    targets(&entry, &mut first);
    for state in first.into_iter().rev() {
        visit(state, &states, &mut seen, &mut done);
    }
    done.reverse();
    let new: BTreeMap<usize, usize> = done.iter().enumerate().map(|(new, old)| (*old, new)).collect();
    let mut ordered: Vec<(usize, State)> =
        states.into_iter().enumerate().filter_map(|(old, state)| new.get(&old).map(|new| (*new, state))).collect();
    ordered.sort_by_key(|(new, _)| *new);
    let mut states: Vec<State> = ordered.into_iter().map(|(_, state)| state).collect();
    renumber(&mut entry, &new);
    let mut turns = false;
    for (index, state) in states.iter_mut().enumerate() {
        renumber(&mut state.code, &new);
        let mut next = Vec::new();
        targets(&state.code, &mut next);
        turns |= next.iter().any(|to| *to <= index);
    }
    Plan { entry, states, turns }
}

/// Fills in what each state keeps: the names in scope there that are read from there on.
fn keep(plan: &mut Plan) {
    let mut live: Vec<BTreeSet<String>> = vec![BTreeSet::new(); plan.states.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (index, state) in plan.states.iter().enumerate().rev() {
            let mut names = code_reads(&state.code, &live);
            if let Some(wait) = &state.wait {
                wait_names(wait, &mut names);
            }
            names.retain(|name| state.scopes.iter().any(|scope| scope.contains(name)));
            if names != live[index] {
                live[index] = names;
                changed = true;
            }
        }
    }
    for (state, names) in plan.states.iter_mut().zip(live) {
        state.keeps = names.into_iter().collect();
    }
}

fn code_reads(code: &Code, live: &[BTreeSet<String>]) -> BTreeSet<String> {
    let mut names = match &code.term {
        Term::End => BTreeSet::new(),
        Term::To(state) => live[*state].clone(),
        Term::If { cond, then, otherwise, .. } => {
            let mut names = code_reads(then, live);
            names.extend(code_reads(otherwise, live));
            expr_names(cond, &mut names);
            names
        }
    };
    for item in code.items.iter().rev() {
        match item {
            Item::Do(stmt) => stmt_reads(stmt, &mut names),
            Item::Bounds { counter, end, lo, hi, .. } => {
                names.remove(counter);
                names.remove(end);
                expr_names(lo, &mut names);
                expr_names(hi, &mut names);
            }
            Item::Enter | Item::Leave => {}
        }
    }
    names
}

/// The names a block reads that it did not declare itself before.
fn block_reads(body: &[Stmt]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for stmt in body.iter().rev() {
        stmt_reads(stmt, &mut names);
    }
    names
}

/// `names` = what is read after `stmt`; becomes what is read from `stmt` on. A name that is written counts as read:
/// the write may change only a part of it.
fn stmt_reads(stmt: &Stmt, names: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Let { name, value, .. } => {
            names.remove(&name.text);
            expr_names(value, names);
        }
        Stmt::LetTuple { names: new, value, .. } => {
            for name in new {
                names.remove(&name.text);
            }
            expr_names(value, names);
        }
        Stmt::Assign { place, value, .. } => {
            names.insert(place.parts[0].text.clone());
            expr_names(value, names);
        }
        Stmt::SetIndex { list, index, value, .. } => {
            names.insert(list.parts[0].text.clone());
            expr_names(index, names);
            expr_names(value, names);
        }
        Stmt::Call(call) | Stmt::Start { call, .. } | Stmt::Emit { call, .. } => call_names(call, names),
        Stmt::If { cond, then, otherwise, .. } => {
            expr_names(cond, names);
            names.extend(block_reads(then));
            names.extend(block_reads(otherwise.as_deref().unwrap_or_default()));
        }
        Stmt::For { var, iter, filter, body, .. } => {
            let mut inner = block_reads(body);
            if let Some(filter) = filter {
                expr_names(filter, &mut inner);
            }
            inner.remove(&var.text);
            names.extend(inner);
            expr_names(iter, names);
        }
        Stmt::While { cond, max, body, .. } => {
            names.extend(block_reads(body));
            expr_names(cond, names);
            if let Some(max) = max {
                expr_names(max, names);
            }
        }
        Stmt::Return { value: Some(value), .. } => expr_names(value, names),
        Stmt::After { delay, body, .. } => {
            expr_names(delay, names);
            names.extend(block_reads(body));
        }
        Stmt::Wait { what, .. } => wait_names(what, names),
        Stmt::Return { value: None, .. } | Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
    }
}

fn call_names(call: &Call, out: &mut BTreeSet<String>) {
    out.insert(call.callee.parts[0].text.clone());
    call.args.iter().for_each(|arg| expr_names(arg, out));
}

/// Every name an expression reads (the first word of each path, call and list).
fn expr_names(e: &Expr, out: &mut BTreeSet<String>) {
    visit_exprs(e, &mut |inner| match inner {
        Expr::Path(path) => {
            out.insert(path.parts[0].text.clone());
        }
        Expr::Call(call) | Expr::Start { call, .. } => {
            // the arguments are visited by `visit_exprs` itself
            out.insert(call.callee.parts[0].text.clone());
        }
        Expr::Index { list, .. } => {
            out.insert(list.parts[0].text.clone());
        }
        _ => {}
    });
}

fn wait_names(what: &Wait, out: &mut BTreeSet<String>) {
    match what {
        Wait::Time(e) | Wait::Until(e) => expr_names(e, out),
        Wait::On { call, when } => {
            call_names(call, out);
            if let Some(when) = when {
                expr_names(when, out);
            }
        }
    }
}
