//! One name per binding in a flow (ROADMAP D3k.1).
//!
//! A flow keeps its locals by name between two states, so `let n = 20` in a block must not share the place of an
//! outer `n` that is read again after the block. Before the body is cut into states, every binding that shadows a
//! visible one gets a name of its own here. A binding that shadows nothing keeps its name: its global in saved games
//! stays the same.

use super::*;
use crate::ast::Wait;

const SHADOW: &str = "_uw_shadow";

/// `text` with the names as the modder wrote them (`_uw_shadow3_n` → `n`).
pub(super) fn written(text: &str) -> String {
    let mut pieces = text.split(SHADOW);
    let mut out = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let name = piece.trim_start_matches(|c: char| c.is_ascii_digit());
        out.push_str(name.strip_prefix('_').unwrap_or(name));
    }
    out
}

/// `body` with a name of its own for every binding that shadows a parameter or an outer binding.
pub(super) fn unshadowed(ctx: &Ctx, params: &[String], body: &Block) -> Block {
    // the parameters are in the same scope as the body's own `let`s (`Ctx::fn_item`)
    let own = params.iter().map(|name| (name.clone(), name.clone())).collect();
    let mut names = Names { ctx, scopes: vec![own], count: 0 };
    let mut body = body.clone();
    names.stmts(&mut body);
    body
}

struct Names<'c, 'a> {
    ctx: &'c Ctx<'a>,
    /// The bindings in scope, innermost last: the written name → its own one.
    scopes: Vec<BTreeMap<String, String>>,
    count: usize,
}

impl Names<'_, '_> {
    fn find(&self, name: &str) -> Option<&String> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn bind(&mut self, name: &mut Ident) {
        if name.text == "_" {
            return; // `let (_, b)`: no binding
        }
        let here = self.scopes.last().and_then(|scope| scope.get(&name.text)).cloned();
        let own = match here {
            Some(own) => own, // a second `let n` in one scope is the same `n`
            None if self.find(&name.text).is_some() => {
                self.count += 1;
                format!("{SHADOW}{}_{}", self.count, name.text)
            }
            None => name.text.clone(),
        };
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.text.clone(), own.clone());
        }
        name.text = own;
    }

    fn inner(&mut self, visit: impl FnOnce(&mut Self)) {
        self.scopes.push(BTreeMap::new());
        visit(self);
        self.scopes.pop();
    }

    fn block(&mut self, body: &mut Block) {
        self.inner(|names| names.stmts(body));
    }

    fn path(&self, path: &mut Path) {
        self.head(path, false);
    }

    fn head(&self, path: &mut Path, called: bool) {
        if let [module, name, rest @ ..] = path.parts.as_slice() {
            // `mill.count` is the other file's, also next to a local called `mill`; a function only where it is
            // called (`mill.grind()`) or is a flow (`mill.grind.running`): `mill.grind` alone reads the local's field
            let key = self.ctx.qualify(&module.text, &name.text);
            let function = (called || !rest.is_empty()) && self.ctx.fns.contains_key(&key);
            if self.ctx.globals.contains_key(&key) || function {
                return;
            }
        }
        if let Some(own) = path.parts.first().and_then(|first| self.find(&first.text)).cloned() {
            path.parts[0].text = own;
        }
    }

    fn call(&mut self, call: &mut Call) {
        // `f(x)`: a function, never a local
        if call.callee.parts.len() > 1 {
            self.head(&mut call.callee, true);
        }
        self.args(call);
    }

    fn args(&mut self, call: &mut Call) {
        call.args.iter_mut().for_each(|arg| self.expr(arg));
    }

    fn expr(&mut self, e: &mut Expr) {
        match e {
            Expr::Path(path) => self.path(path),
            Expr::Call(call) | Expr::Start { call, .. } => self.call(call),
            Expr::Wait { call, .. } => self.args(call),
            Expr::After { delay, body, .. } => {
                // `after { }` as a value (D4k): the delay reads the names around it, and the body
                // captures the outer names it reads (like `Stmt::After`'s detached body it cannot
                // see them as globals by accident). Keep the scopes over the body so a reference
                // to a shadowed local captures that shadowed local, not the outer one of the same
                // written name; the body's own `let`s stay inside its own block scope.
                self.expr(delay);
                self.block(body);
            }
            Expr::Index { list, index, .. } => {
                self.path(list);
                self.expr(index);
            }
            Expr::Text { parts, .. } => {
                for part in parts {
                    if let TextPart::Expr(inner) = part {
                        self.expr(inner);
                    }
                }
            }
            Expr::Tuple { items, .. } => items.iter_mut().for_each(|item| self.expr(item)),
            Expr::Record { fields, .. } => {
                fields.iter_mut().for_each(|(_, value)| self.expr(value))
            }
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Aggregate { value, var, iter, filter, .. } => {
                self.expr(iter);
                self.inner(|names| {
                    names.bind(var);
                    value.iter_mut().chain(filter).for_each(|inner| names.expr(inner));
                });
            }
            Expr::Number { .. }
            | Expr::Percent { .. }
            | Expr::Rate { .. }
            | Expr::Duration { .. }
            | Expr::Color { .. }
            | Expr::Bool { .. } => {}
        }
    }

    fn stmts(&mut self, body: &mut Block) {
        body.iter_mut().for_each(|stmt| self.stmt(stmt));
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            // the value is read before the name is bound: `let n = n + 1` reads the outer `n`
            Stmt::Let { name, value, .. } => {
                self.expr(value);
                self.bind(name);
            }
            Stmt::LetTuple { names, value, .. } => {
                self.expr(value);
                names.iter_mut().for_each(|name| self.bind(name));
            }
            Stmt::LetList { name, ty, init, .. } => {
                if let Some(size) = &mut ty.size {
                    self.expr(size);
                }
                if let Some(init) = init {
                    self.expr(init);
                }
                self.bind(name);
            }
            Stmt::Assign { place, value, .. } => {
                self.path(place);
                self.expr(value);
            }
            Stmt::SetIndex { list, index, value, .. } => {
                self.path(list);
                self.expr(index);
                self.expr(value);
            }
            Stmt::Call(call) | Stmt::Start { call, .. } => self.call(call),
            Stmt::Emit { call, .. } => self.args(call),
            Stmt::If { cond, then, otherwise, .. } => {
                self.expr(cond);
                self.block(then);
                if let Some(otherwise) = otherwise {
                    self.block(otherwise);
                }
            }
            Stmt::For { var, iter, filter, body, .. } => {
                self.expr(iter);
                self.inner(|names| {
                    names.bind(var);
                    if let Some(filter) = filter {
                        names.expr(filter);
                    }
                    names.block(body);
                });
            }
            Stmt::While { cond, max, body, .. } => {
                self.expr(cond);
                if let Some(max) = max {
                    self.expr(max);
                }
                self.block(body);
            }
            // `attempt`/`require` (SAL-B12): names inside an arm read and bind as in an `if`
            // arm; the require's condition is read where it stands.
            Stmt::Require { cond, .. } => self.expr(cond),
            Stmt::Attempt { arms, .. } => {
                for arm in arms {
                    self.block(arm);
                }
            }
            Stmt::Return { value: Some(value), .. } => self.expr(value),
            Stmt::After { body, .. } => {
                // runs later, on its own: it sees none of the names around it
                let around = std::mem::take(&mut self.scopes);
                self.block(body);
                self.scopes = around;
            }
            Stmt::Wait { what, .. } => match what {
                Wait::Time(_) => {} // a constant
                Wait::Until(cond) => self.expr(cond),
                Wait::On { call, when } => {
                    // In an event wait the names in the parentheses are bindings, like a `let`'s:
                    // each gets a name of its own when it shadows a visible one, so the event's
                    // value (filled into the bound name on resume) cannot overwrite the outer
                    // binding that shares the written name. `when` is read after binding, over
                    // the bound names. A waited flow's arguments are values worked out at the
                    // call, not bindings, so they are renamed as ordinary reads; an event wait is
                    // recognised here as the planner recognises it (`Planner::event_wait`: the
                    // mod's events, and the engine families by shape, since a synthetic engine
                    // event is declared only while planning). A key wait's first name is the key
                    // selector, not a binding.
                    let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
                    let texts: Vec<&str> = parts.iter().map(|p| p.as_str()).collect();
                    let key_selector = matches!(texts.as_slice(), ["key", "pressed" | "released"]);
                    let binds = key_selector
                        || self.ctx.event_key(&parts).is_some()
                        || matches!(texts.as_slice(), ["mission", _] | ["game", _] | ["scene_prop", _, _]);
                    for (index, arg) in call.args.iter_mut().enumerate() {
                        let named = call.names.get(index).is_some_and(|name| name.is_some());
                        let bindable = binds && !(key_selector && index == 0);
                        match arg {
                            Expr::Path(path) if !named && bindable && path.parts.len() == 1 => {
                                self.bind(&mut path.parts[0]);
                            }
                            _ => self.expr(arg),
                        }
                    }
                    if let Some(when) = when {
                        self.expr(when);
                    }
                }
            },
            Stmt::Return { value: None, .. } | Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
            // `ms { … }` (G2): a raw operation reads the names in its expression arguments.
            Stmt::Ms { ops, .. } => {
                for op in ops {
                    for arg in &mut op.args {
                        if let crate::ast::MsArg::Expr(e) = arg {
                            self.expr(e);
                        }
                    }
                }
            }
        }
    }
}
