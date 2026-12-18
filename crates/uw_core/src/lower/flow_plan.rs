//! The states of a flow (ROADMAP D3k): its body cut at every `wait`, also inside `if`, `for` and `while`.
//!
//! Native has no jump, so a path that stops inside a block cannot go back into it. The body becomes a graph instead:
//! a [`State`] is a place the step script can go on from, its [`Code`] runs up to the next one. Statements with no
//! `wait`, `return` or jump out of a waiting loop inside them stay whole and are lowered as in any function.
//!
//! The states are numbered so that a path only goes back (`Plan::turns`) to the head of a loop, and each one comes
//! after a state that leads to it. Which locals a state keeps is read off the graph: in scope there, and read later
//! before a `let` gives them a new value.
//!
//! `wait f(x)` writes the body of `f` into the plan, so its waits are states of this flow and it needs no copy of `f`
//! to be free. Each such call is a [`Frame`]: its names are its own (`(frame, name)` everywhere below) and are looked
//! up in the file `f` is written in. `return` inside it goes on after the call.
//!
//! `wait <event>(<names>) when <cond>` (D5k-a) is a state like `wait until`, except that its condition is not
//! re-read at every step: a hidden listener of the event (made in `flow_scripts`, see `flow.rs`) stores the
//! event's values and its `when` is tested there, at the `emit`. The names in the parentheses are bindings: they
//! enter the scope of what follows the `wait` (as a `let` would), and the step branch fills them from the stored
//! values when it resumes. An event that arrives while the flow is not at this state, or while an earlier event
//! is still pending for it, is dropped (the ROADMAP "busy → none" rule; see `flow.rs`). A `mission.*` wait is
//! the same state heard through a synthetic event (`Ctx::declare_mission_wait_event` in `events.rs`): one
//! forwarding trigger per kit `ti_*` event reads the trigger's first parameter and calls that event's
//! dispatch script (`Ctx::mission_wait_forward` in `items.rs`), so the hidden listener, its guard and the
//! pending globals are shared with the user-event machinery. A `mission.template == …` conjunct in its
//! `when` places the forwarding trigger on that template alone, as in `on mission.*`. A `game.<hook>`
//! wait is the same state heard through a synthetic event keyed by the hook's canonical bare name: one
//! forwarding block in the hook script (`Ctx::game_wait_forward` in `items.rs`) reads the hook's first
//! script parameter and calls that event's dispatch. A `scene_prop.<prop>.<trigger>` wait likewise,
//! through a synthetic event keyed `<prop>_<trigger>` and a forwarding block in that prop's trigger
//! list (`Ctx::scene_prop_wait_forward`). A `key.*` wait is likewise a synthetic event per edge
//! (`key.pressed`/`key.released`, `Ctx::declare_key_wait_event` in `events.rs`), but a key edge has
//! no trigger or hook script to forward from: `on key.*` is a block in the mission dispatcher that
//! polls the key every frame (`Ctx::key_item`), so hearing it inside a flow needs dispatcher edge
//! state, not a forward -- one polling block per waited key (`Ctx::key_wait_forward` in `items.rs`)
//! keeps the key's previous-frame state in one global, updates it every frame, and on the rising
//! (pressed) or falling (released) edge calls that edge's dispatch with the key constant's number.

use super::events::is_engine_event;
use super::flow::{block_waits, waited_value, FlowDef, FlowStructure};
use super::*;
use crate::ast::Wait;

pub(super) struct Plan {
    /// The steps of the start script.
    pub entry: Code,
    /// State `k` of the flow is `states[k - 1]`.
    pub states: Vec<State>,
    /// Some path goes back to an earlier state (a loop that waits).
    pub turns: bool,
    /// The flow itself (0) and every `wait f()` written into it.
    pub frames: Vec<Frame>,
}

/// A flow's body at one place of the plan.
pub(super) struct Frame {
    pub flow: (String, String),
    pub def: Rc<FlowDef>,
    /// Where it is waited for; `None` for the flow itself.
    pub caller: Option<Caller>,
}

pub(super) struct Caller {
    pub frame: usize,
    pub span: Span,
    /// The caller's names at the call: they live on while it waits.
    pub scopes: Scopes,
    /// The caller's hidden local that gets what the flow returns (`let x = wait f()`).
    pub value: Option<String>,
}

/// A local of one frame.
pub(super) type Name = (usize, String);

/// An engine event a flow can wait for (D5k-a), as written: the trigger/hook/prop names before any
/// canonicalisation (the hook's canonical script name is resolved where it is forwarded, in `items.rs`).
enum EngineWait {
    Mission(String),
    Game(String),
    SceneProp(String, String),
    /// `key.pressed` (`true`) or `key.released` (`false`): the key itself is the wait's first
    /// written argument (a selector, as in `on key.*`), not the enum's business.
    Key(bool),
}

impl Plan {
    /// The frames whose names are alive in `frame`, outermost first, with the block structure of each (`scopes` is
    /// the one of `frame` itself).
    pub fn chain<'p>(&'p self, frame: usize, scopes: &'p Scopes) -> Vec<(usize, &'p Scopes)> {
        chain(&self.frames, frame, scopes)
    }

    /// ROADMAP D3k-d: this plan's canonical state-structure fingerprint and kin ([`FlowStructure`]).
    ///
    /// The fingerprint is FNV-1a (64-bit; offset `0xcbf2_9ce484222325`, prime `0x1000_000001b3`) over this byte
    /// encoding (version first; every integer a `u64` little-endian, no padding):
    ///
    /// 1. `u8` encoding version (1), `u8` `turns` (0/1), `u64` frame count;
    /// 2. the entry [`Code`], then states in numbered order from [`number`] (this plan's order) — each state:
    ///    its `u64` index; its wait (`u8` tag 0 none, 1 time, 2 until, 3 on; a time wait also a `u8` clock tag:
    ///    0 game, 1 mission, 2 unknown for a non-literal duration — the amount and any other expression are
    ///    never hashed); its `u64` frame index; its keeps (`u64` count, then each keep's frame index — the
    ///    kept names are not hashed); its [`Code`];
    /// 3. a [`Code`] is: `u64` item count, per item a `u8` shape tag (0 do, 1 enter, 2 leave, 3 call + `u64`
    ///    frame, 4 give, 5 bounds, 6 engine-count + op bytes + `u64` arg count, 7 engine-take likewise — a do's
    ///    statement, a give's value, a bounds' expressions and an engine walk's arguments are not hashed),
    ///    then its [`Term`];
    /// 4. a [`Term`] is recursive: `u8` 0 end, 1 to a state (`u64` target index, the graph edge), 2 if (then-[`Code`],
    ///    otherwise-[`Code`], each as in 3; the condition is not hashed).
    ///
    /// Spans, state/scopes names, kept names, item bodies and wait expressions never enter the encoding, so a
    /// body-only edit (a statement's text, a wait amount in the same unit, a renamed local kept in the same
    /// frame) keeps the fingerprint, while adding/removing/reordering a wait or state, changing a wait's kind
    /// or literal clock, a kept count, or an edge changes it. [`FlowStructure::clocks`] holds the literal time
    /// waits' clocks; constant-path waits contribute no clock here (resolved in `flow_scripts`).
    pub fn structure(&self) -> FlowStructure {
        let mut enc: Vec<u8> = vec![1, self.turns as u8];
        push_u64(&mut enc, self.frames.len() as u64);
        let mut clocks = BTreeSet::new();
        encode_code(&mut enc, &self.entry);
        push_u64(&mut enc, self.states.len() as u64);
        for (index, state) in self.states.iter().enumerate() {
            push_u64(&mut enc, index as u64);
            match &state.wait {
                None => enc.push(0),
                Some(Wait::Time(delay)) => {
                    enc.push(1);
                    match delay {
                        Expr::Duration { unit, .. } => {
                            clocks.insert(unit.clock());
                            enc.push(match unit.clock() {
                                Clock::Game => 0,
                                Clock::Mission => 1,
                            });
                        }
                        _ => enc.push(2),
                    }
                }
                Some(Wait::Until(_)) => enc.push(2),
                Some(Wait::On { .. }) => enc.push(3),
            }
            push_u64(&mut enc, state.frame as u64);
            push_u64(&mut enc, state.keeps.len() as u64);
            for (frame, _) in &state.keeps {
                push_u64(&mut enc, *frame as u64);
            }
            encode_code(&mut enc, &state.code);
        }
        FlowStructure {
            fingerprint: fnv1a(&enc),
            state_count: self.states.len(),
            clocks,
        }
    }

    /// Just the fingerprint of [`Plan::structure`].
    #[allow(dead_code)] // pinned by the flow-plan tests below; production fingerprinting lives in flows_lock
    pub fn fingerprint(&self) -> u64 {
        self.structure().fingerprint
    }
}

fn push_u64(enc: &mut Vec<u8>, value: u64) {
    enc.extend_from_slice(&value.to_le_bytes());
}

fn encode_code(enc: &mut Vec<u8>, code: &Code) {
    push_u64(enc, code.items.len() as u64);
    for item in &code.items {
        match item {
            Item::Do(_) => enc.push(0),
            Item::Enter => enc.push(1),
            Item::Leave => enc.push(2),
            Item::Call { frame, .. } => {
                enc.push(3);
                push_u64(enc, *frame as u64);
            }
            Item::Give { .. } => enc.push(4),
            Item::Bounds { .. } => enc.push(5),
            // SAL-A12: the walk's operation and argument count (not the arguments themselves)
            Item::EngineCount { op, args, .. } => {
                enc.push(6);
                enc.extend_from_slice(op.as_bytes());
                push_u64(enc, args.len() as u64);
            }
            Item::EngineTake { op, args, .. } => {
                enc.push(7);
                enc.extend_from_slice(op.as_bytes());
                push_u64(enc, args.len() as u64);
            }
        }
    }
    encode_term(enc, &code.term);
}

fn encode_term(enc: &mut Vec<u8>, term: &Term) {
    match term {
        Term::End => enc.push(0),
        Term::To(target) => {
            enc.push(1);
            push_u64(enc, *target as u64);
        }
        Term::If {
            then, otherwise, ..
        } => {
            enc.push(2);
            encode_code(enc, then);
            encode_code(enc, otherwise);
        }
    }
}

/// FNV-1a, 64-bit: stable across runs and platforms (no `DefaultHasher`, whose output may vary by Rust version).
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

fn chain<'p>(frames: &'p [Frame], frame: usize, scopes: &'p Scopes) -> Vec<(usize, &'p Scopes)> {
    let mut out = vec![(frame, scopes)];
    let mut at = frame;
    while let Some(caller) = &frames[at].caller {
        out.push((caller.frame, &caller.scopes));
        at = caller.frame;
    }
    out.reverse();
    out
}

pub(super) struct State {
    /// The `wait` to be over first; `None` runs on at once.
    pub wait: Option<Wait>,
    pub span: Span,
    /// The frame this place is in.
    pub frame: usize,
    /// The names declared so far, per block around this place.
    pub scopes: Scopes,
    /// The locals saved on the way here and read back.
    pub keeps: Vec<Name>,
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
    /// `wait f(x)`: the parameters of `frame` get their values; what follows is in that frame.
    Call {
        frame: usize,
        call: Call,
    },
    /// `return e`: the value of the frame it is in.
    Give {
        value: Expr,
        span: Span,
    },
    /// The hidden counter of a loop and its bound.
    Bounds {
        counter: String,
        end: String,
        lo: Expr,
        hi: Expr,
        span: Span,
    },
    /// SAL-A12: count the objects a waiting `for` walks (`for a in agent`), written into the
    /// hidden local `count` (thousandths) before its [`Item::Bounds`]. No storage is kept:
    /// each turn re-walks the same engine loop and takes its `index`-th object
    /// ([`Item::EngineTake`]), so the only state across a `wait` is the counter and this count —
    /// both ordinary kept locals, already per-copy under `max N > 1`.
    EngineCount {
        count: String,
        kind: String,
        op: String,
        args: Vec<Expr>,
        span: Span,
    },
    /// SAL-A12: at a turn of such a loop, re-walk the engine loop and bind `var` (of `kind`)
    /// to its `index`-th object (the hidden counter), setting `found` (thousandths) when one
    /// is there now. Emitted directly by `flow.rs` (see `Ctx::flow_engine_take`), which also
    /// declares `var` with its kind — a list index or range counter cannot carry that.
    EngineTake {
        var: String,
        kind: String,
        op: String,
        args: Vec<Expr>,
        index: String,
        found: String,
        span: Span,
    },
}

#[derive(Default)]
pub(super) enum Term {
    #[default]
    End,
    /// On to a state (its index in `Plan::states`).
    To(usize),
    If {
        cond: Expr,
        then: Box<Code>,
        otherwise: Box<Code>,
        span: Span,
    },
}

/// What a waiting `for` walks (SAL-A12): counted bounds read once, or an engine walk
/// counted once and re-walked per turn (see [`Item::EngineCount`]).
enum CountedIter {
    Bounded {
        lo: Expr,
        hi: Expr,
        list: Option<Path>,
    },
    Engine {
        kind: String,
        op: String,
        args: Vec<Expr>,
    },
}

/// Where a block goes when its last statement is done.
#[derive(Clone)]
enum Next {
    End,
    To(usize),
    /// On with these statements, back in the block at this depth.
    Inline {
        rest: Vec<Stmt>,
        depth: usize,
        next: Box<Next>,
    },
}

/// Where `break` and `continue` of the waiting loop around a statement go.
struct Jumps {
    brk: Next,
    cont: Next,
}

pub(super) type Scopes = Vec<Vec<String>>;

/// True when `stmt` has to be taken apart: a `wait` or `return` is inside it, or (`in_loop`) a jump of the waiting
/// loop around it.
fn cuts(stmt: &Stmt, in_loop: bool) -> bool {
    match stmt {
        _ if waited_value(stmt).is_some() => true,
        Stmt::Wait { .. } | Stmt::Return { .. } => true,
        Stmt::Break { .. } | Stmt::Continue { .. } => in_loop,
        Stmt::If {
            then, otherwise, ..
        } => then
            .iter()
            .chain(otherwise.iter().flatten())
            .any(|s| cuts(s, in_loop)),
        Stmt::For { body, .. } | Stmt::While { body, .. } => body.iter().any(|s| cuts(s, false)),
        _ => false,
    }
}

/// False when no path reaches the end of the block.
fn falls_through(body: &[Stmt]) -> bool {
    !body.iter().any(|stmt| match stmt {
        Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::If {
            then,
            otherwise: Some(otherwise),
            ..
        } => !falls_through(then) && !falls_through(otherwise),
        _ => false,
    })
}

fn ident(text: &str, span: Span) -> Ident {
    Ident {
        text: text.to_owned(),
        span,
    }
}

fn name_path(text: &str, span: Span) -> Path {
    Path {
        parts: vec![ident(text, span)],
        span,
    }
}

fn compare(op: BinOp, name: &str, right: Expr, span: Span) -> Expr {
    Expr::Binary {
        op,
        left: Box::new(Expr::Path(name_path(name, span))),
        right: Box::new(right),
        span,
    }
}

fn flag_set(flag: &str, span: Span) -> Expr {
    compare(BinOp::Eq, flag, Expr::Number { milli: 1000, span }, span)
}

fn set(name: &str, value: Expr, span: Span) -> Stmt {
    Stmt::Assign {
        place: name_path(name, span),
        op: AssignOp::Set,
        value,
        span,
    }
}

/// The hidden locals of a plain loop with a `return` in it.
struct Leaving {
    flag: String,
    /// What it returns, in a flow that gives a value.
    value: Option<String>,
    /// The flow gives a bool: whatever is returned is a condition.
    is_bool: bool,
    /// A flow that gives a value also leaves this loop with a plain `return`: that one sets `flag` to 2, and the
    /// caller gets nothing (0, `none`), not what `value` started with.
    bare: bool,
}

/// A loop with a `return` but no `wait` in it stays a plain loop: the `return` sets `flag` and leaves the loop.
fn loop_with_breaks(stmt: &Stmt, to: &Leaving) -> Stmt {
    let mut stmt = stmt.clone();
    if let Stmt::For { body, .. } | Stmt::While { body, .. } = &mut stmt {
        *body = returns_to_breaks(body, to);
    }
    stmt
}

fn returns_to_breaks(body: &[Stmt], to: &Leaving) -> Block {
    let mut out = Vec::new();
    for stmt in body {
        match stmt {
            Stmt::Return { span, value } => {
                let span = *span;
                if let (Some(name), Some(value)) = (&to.value, value) {
                    out.push(if to.is_bool {
                        let give = |value| vec![set(name, Expr::Bool { value, span }, span)];
                        Stmt::If {
                            cond: value.clone(),
                            then: give(true),
                            otherwise: Some(give(false)),
                            span,
                        }
                    } else {
                        set(name, value.clone(), span)
                    });
                }
                let mark = if to.bare && value.is_none() {
                    2000
                } else {
                    1000
                };
                out.push(set(&to.flag, Expr::Number { milli: mark, span }, span));
                out.push(Stmt::Break { span });
            }
            Stmt::If {
                cond,
                then,
                otherwise,
                span,
            } => out.push(Stmt::If {
                cond: cond.clone(),
                then: returns_to_breaks(then, to),
                otherwise: otherwise.as_ref().map(|o| returns_to_breaks(o, to)),
                span: *span,
            }),
            Stmt::For { .. } | Stmt::While { .. } if cuts(stmt, false) => {
                let span = stmt_span(stmt);
                out.push(loop_with_breaks(stmt, to));
                let left = if to.bare {
                    compare(BinOp::Ne, &to.flag, Expr::Number { milli: 0, span }, span)
                } else {
                    flag_set(&to.flag, span)
                };
                out.push(Stmt::If {
                    cond: left,
                    then: vec![Stmt::Break { span }],
                    otherwise: None,
                    span,
                });
            }
            other => out.push(other.clone()),
        }
    }
    out
}

/// The first `return` that gives a text, or one that does not end its block (the same rule as in any function).
fn bad_return(body: &[Stmt]) -> Option<(Span, &'static str)> {
    body.iter()
        .enumerate()
        .find_map(|(index, stmt)| match stmt {
            Stmt::Return {
                value: Some(value @ Expr::Text { .. }),
                ..
            } => Some((value.span(), super::flow::GIVES)),
            Stmt::Return { span, .. } if index + 1 != body.len() => Some((
                *span,
                "`return` must end its block: nothing after it would run",
            )),
            Stmt::If {
                then, otherwise, ..
            } => bad_return(then).or_else(|| otherwise.as_ref().and_then(|o| bad_return(o))),
            Stmt::For { body, .. } | Stmt::While { body, .. } => bad_return(body),
            _ => None,
        })
}

pub(super) struct Planner<'c, 'a> {
    ctx: &'c mut Ctx<'a>,
    states: Vec<State>,
    hidden: usize,
    frames: Vec<Frame>,
    /// The frame being cut, and where its `return` goes.
    frame: usize,
    ret: Next,
}

impl<'c, 'a> Planner<'c, 'a> {
    pub fn new(ctx: &'c mut Ctx<'a>) -> Self {
        Planner {
            ctx,
            states: Vec::new(),
            hidden: 0,
            frames: Vec::new(),
            frame: 0,
            ret: Next::End,
        }
    }

    /// The plan of `flow`. On an error the context may stand in another frame's file ([`Ctx::flow_body`] puts it back).
    pub fn plan(mut self, flow: (String, String), def: Rc<FlowDef>) -> Result<Plan, Error> {
        self.frames.push(Frame {
            flow,
            def,
            caller: None,
        });
        let (mut items, params) = (Vec::new(), self.frames[0].def.params.clone());
        let body = self.body(0)?;
        let term = self.fill(&mut items, &body, &Next::End, None, vec![params])?;
        let mut plan = number(Code { items, term }, self.states);
        plan.frames = self.frames;
        keep(&mut plan);
        Ok(plan)
    }

    /// The body of a frame, ready to be cut.
    fn body(&mut self, frame: usize) -> Result<Block, Error> {
        let Frame { flow, def, .. } = &self.frames[frame];
        let def = def.clone();
        if self.ctx.text_fns.contains(flow)
            || self.ctx.pos_fns.contains(flow)
            || self.ctx.fn_tuples.contains_key(flow)
        {
            return Err(self.ctx.error(def.span, super::flow::GIVES));
        }
        if let Some((at, message)) = bad_return(&def.body) {
            return Err(self.ctx.error(at, message));
        }
        Ok(flow_names::unshadowed(self.ctx, &def.params, &def.body))
    }

    fn state(&mut self, wait: Option<Wait>, span: Span, scopes: &Scopes) -> usize {
        let (frame, scopes) = (self.frame, scopes.clone());
        self.states.push(State {
            wait,
            span,
            frame,
            scopes,
            keeps: Vec::new(),
            code: Code::default(),
        });
        self.states.len() - 1
    }

    /// The flow `wait f(..)` names; anything else is an error. An event wait never reaches here as a statement
    /// ([`Planner::event_wait`] takes it); this path is `wait f(..)` in a flow and in a value (`let x = wait f()`),
    /// so an event named here gives no value.
    fn waited(&self, call: &Call, when: Option<&Expr>) -> Result<(String, String), Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        let shown = parts.join(".");
        let key = match parts.as_slice() {
            [name] => (self.ctx.feature.clone(), name.clone()),
            [feature, name] => self.ctx.qualify(feature, name),
            _ => Default::default(),
        };
        if when.is_none() && self.ctx.flows.contains_key(&key) {
            return Ok(key);
        }
        if self.ctx.event_key(&parts).is_some() || self.engine_wait_target(call).is_some() {
            return Err(self.ctx.error(
                call.span,
                &format!(
                    "`wait {shown}(..)`: `{shown}` is an event, and waiting for it gives no value\n\
                     help: write `wait {shown}(..)` on its own line, and read its values from the names in the \
                     parentheses after it"
                ),
            ));
        }
        if when.is_some() && self.ctx.flows.contains_key(&key) {
            return Err(self.ctx.error(
                call.span,
                &format!(
                    "`wait {shown}(..) when …`: `{shown}` is a flow, not an event: a `when` belongs to an event wait\n\
                     help: write `wait {shown}(..)` without `when`, and test the condition with `wait until …` \
                     after it or inside `{shown}`"
                ),
            ));
        }
        if when.is_none() && self.ctx.fns.contains_key(&key) {
            return Err(self.ctx.error(
                call.span,
                &format!("`{shown}` has no `wait`, so there is nothing to wait for\nhelp: call it as `{shown}(..)`"),
            ));
        }
        Err(self.ctx.error(
            call.span,
            &format!(
                "`wait {shown}(..)`: no `fn` or `event` is called `{shown}`; use `wait until …` with a variable \
                 the other part sets"
            ),
        ))
    }

    /// The (feature, name) of the mod's own event `call` names, if it names one.
    fn event_target(&self, call: &Call) -> Option<(String, String)> {
        let parts: Vec<String> = call.callee.parts.iter().map(|p| p.text.clone()).collect();
        self.ctx.event_key(&parts)
    }

    /// The engine family a flow can wait for (D5k-a): `mission.<trigger>`, `game.<hook>`,
    /// `scene_prop.<prop>.<trigger>` and `key.<edge>`, each heard through a synthetic event (see the
    /// module doc; the key family's forward is a dispatcher polling block, the others forward from a
    /// trigger or hook script). The remaining engine event (`menu.*`) still gets the planner's
    /// "not built" error: it has no forwarding block of its own yet.
    fn engine_wait_target(&self, call: &Call) -> Option<EngineWait> {
        let parts: Vec<&str> = call.callee.parts.iter().map(|p| p.text.as_str()).collect();
        match parts.as_slice() {
            ["mission", trigger] => Some(EngineWait::Mission((*trigger).to_owned())),
            ["game", hook] => Some(EngineWait::Game((*hook).to_owned())),
            ["scene_prop", prop, trigger] => {
                Some(EngineWait::SceneProp((*prop).to_owned(), (*trigger).to_owned()))
            }
            ["key", edge @ ("pressed" | "released")] => Some(EngineWait::Key(*edge == "pressed")),
            _ => None,
        }
    }

    /// `wait <event>(<names>) when <cond>`: a state whose hidden listener (made in `flow_scripts`) stores the
    /// event's values; the step branch resumes from the stored flag. The parenthesised names are bindings, like a
    /// `let`'s: they join the innermost scope for what follows, but not the state's own scopes, so their old
    /// value (if a name was already in scope) is not kept across the wait -- the event overwrites it on resume.
    /// All of the event's values or none (`wait <event>()`), each a bare name; a list, a position or a text value
    /// cannot cross a `wait` (as for any carried local), so such an event cannot be waited for in v1.
    ///
    /// A `mission.<trigger>` wait (D5k-a) has no event of the mod's own to hear: the kit constant is checked
    /// as in `on mission.*`, a `mission.template == …` conjunct of the `when` is split off (it places the
    /// forwarding trigger, and the rest stays the listener's condition), the synthetic event is declared
    /// (`declare_mission_wait_event`) and its forwarding trigger made (`mission_wait_forward`), so from here
    /// it is an ordinary event wait with the one value `value` (the trigger's first parameter). A
    /// `game.<hook>` wait is checked as in `on game.<hook>` (`game_hook_resolved`: the canonical hook
    /// script, kit or engine-only) and forwarded from the hook script itself (`game_wait_forward`,
    /// the hook's first script parameter) into the synthetic event `declare_game_wait_event` declares;
    /// `game.start` takes no bound name, as `on game.start` takes none. A
    /// `scene_prop.<prop>.<trigger>` wait is checked as in `on scene_prop.…` (`scene_prop_wait_parts`)
    /// and forwarded from that prop's trigger list (`scene_prop_wait_forward`, the trigger's first
    /// parameter) into the synthetic event `declare_scene_prop_wait_event` declares. A
    /// `key.<edge>` wait is written differently, and is rewritten below before the shared checks: as
    /// in `on key.pressed(q)` (DIL_V1 §10) its first name is the key selector, resolved like
    /// `on key.*` (`resolve_key`, aliases and `gk_*` controls included), and an optional second name
    /// is the bound name, which gets the key constant's number -- the one value the synthetic event
    /// `declare_key_wait_event` declares carries, dispatched by the polling block
    /// `key_wait_forward` makes. DIL_V1 §11's `wait <event>(<names>) when …` gives no key-specific
    /// binding, so the two-name reading is the disambiguation: one name selects the key (and binds
    /// nothing), two names select and bind -- never one name doing both. The stored wait's call
    /// therefore drops the selector, and from there it is an ordinary event wait. The engine case
    /// is taken before the mod's own events, so a wait written after another wait declared the
    /// synthetic event still makes (once) its forwarding block.
    fn event_wait(
        &mut self,
        call: &Call,
        when: &Option<Expr>,
        span: Span,
        rest: &[Stmt],
        next: &Next,
        jumps: Option<&Jumps>,
        scopes: Scopes,
    ) -> Result<Term, Error> {
        let mut when = when.clone();
        // A key wait's written call carries the key selector first (see the doc above): the arm
        // below replaces it with a call holding only the bound name, and the shared checks, the
        // stored wait and the hidden listener all read that rewritten call.
        let mut rewritten: Option<Call> = None;
        let key = if let Some(engine) = self.engine_wait_target(call) {
            match engine {
                EngineWait::Mission(trigger) => {
                    let (target, rest_when) = match &when {
                        Some(cond) => self.ctx.template_target(cond)?,
                        None => (crate::MissionTarget::WithPlayer, None),
                    };
                    let constant = self.ctx.mission_trigger_constant(&trigger, &call.callee)?;
                    when = rest_when;
                    let key = self.ctx.declare_mission_wait_event(&trigger, &call.callee, span);
                    self.ctx.mission_wait_forward(&trigger, &constant, &target);
                    key
                }
                EngineWait::Game(hook) => {
                    let (script, source, channels) =
                        self.ctx.game_hook_resolved(&hook, &call.callee)?;
                    if script == "game_start" && !call.args.is_empty() {
                        return Err(self.ctx.error(
                            call.span,
                            "`wait game.start(..)`: `game.start` takes no bound object: write \
                             `wait game.start()`",
                        ));
                    }
                    let bare = script
                        .strip_prefix("game_")
                        .unwrap_or(&script)
                        .to_owned();
                    let key = self.ctx.declare_game_wait_event(&bare, &call.callee, span);
                    self.ctx.game_wait_forward(&script, &source, &channels, &bare);
                    key
                }
                EngineWait::SceneProp(prop, trigger) => {
                    let (name, constant) =
                        self.ctx.scene_prop_wait_parts(&prop, &trigger, &call.callee)?;
                    let key =
                        self.ctx.declare_scene_prop_wait_event(&prop, &trigger, &call.callee, span);
                    self.ctx.scene_prop_wait_forward(&name, &constant, &prop, &trigger);
                    key
                }
                EngineWait::Key(pressed) => {
                    let edge = if pressed { "pressed" } else { "released" };
                    if call.names.iter().any(|name| name.is_some()) {
                        return Err(self.ctx.error(
                            call.span,
                            &format!(
                                "`wait key.{edge}(..)`: the names in the parentheses are not arguments with \
                                 values: write them plain, as in `wait key.{edge}(q)` or \
                                 `wait key.{edge}(q, key_id)`"
                            ),
                        ));
                    }
                    let Some(selector) = call.args.first() else {
                        return Err(self.ctx.error(
                            call.span,
                            &format!(
                                "`wait key.{edge}(..)`: which key? the name in the parentheses is the key, \
                                 as in `on key.{edge}(q)`: write `wait key.{edge}(q)`, or with a second name \
                                 for the key's number, `wait key.{edge}(q, key_id)`"
                            ),
                        ));
                    };
                    if call.args.len() > 2 {
                        return Err(self.ctx.error(
                            call.span,
                            &format!(
                                "`wait key.{edge}(..)`: one key and at most one bound name: write \
                                 `wait key.{edge}(q)` or `wait key.{edge}(q, key_id)`"
                            ),
                        ));
                    }
                    let Expr::Path(path) = selector else {
                        return Err(self.ctx.error(
                            selector.span(),
                            &format!(
                                "`wait key.{edge}(..)`: this is not a key name: write the key plain, as in \
                                 `on key.{edge}(q)`"
                            ),
                        ));
                    };
                    let [selector] = path.parts.as_slice() else {
                        return Err(self.ctx.error(
                            selector.span(),
                            &format!(
                                "`wait key.{edge}(..)`: '{}' is not a key name: write the key plain, as in \
                                 `on key.{edge}(q)`",
                                dotted(path)
                            ),
                        ));
                    };
                    let selector = selector.clone();
                    let (family, resolved) = self.ctx.resolve_key(&selector)?;
                    let constant = if family == "control" {
                        format!("gk_{resolved}")
                    } else {
                        format!("key_{resolved}")
                    };
                    let value = self.ctx.key_constant_arg(&constant);
                    let key = self.ctx.declare_key_wait_event(pressed, &call.callee, span);
                    // Both edges share the one prev-state poll block, so the other edge's synthetic
                    // event is declared (and dispatched by that block) with it.
                    self.ctx.declare_key_wait_event(!pressed, &call.callee, span);
                    self.ctx.key_wait_forward(family, &resolved, &value, span)?;
                    let mut bound_call = call.clone();
                    bound_call.args = call.args.iter().skip(1).cloned().collect();
                    bound_call.names = vec![None; bound_call.args.len()];
                    rewritten = Some(bound_call);
                    key
                }
            }
        } else {
            self.event_target(call).ok_or_else(|| {
                self.ctx.error(
                    call.span,
                    &format!("`wait {}(..)`: this is not an event a wait can name (internal planner mismatch)", dotted(&call.callee)),
                )
            })?
        };
        let call: &Call = rewritten.as_ref().unwrap_or(call);
        let shown = dotted(&call.callee);
        let params = self.ctx.fn_params.get(&key).cloned().ok_or_else(|| {
            self.ctx.error(call.span, &format!("`wait {shown}(..)`: the event's parameters are missing (internal planner mismatch)"))
        })?;
        if call.names.iter().any(|name| name.is_some()) {
            return Err(self.ctx.error(
                call.span,
                &format!(
                    "`wait {shown}(..)`: the names in the parentheses are not arguments with values: write them \
                     plain, as in `wait {shown}({})`",
                    params.names.join(", ")
                ),
            ));
        }
        let mut bound: Vec<Ident> = Vec::new();
        for arg in &call.args {
            let Expr::Path(path) = arg else {
                return Err(self.ctx.error(
                    arg.span(),
                    &format!(
                        "`wait {shown}(..)`: this is not a name: the names in the parentheses get the event's \
                         values, so write a name to keep (`wait {shown}({})`)",
                        params.names.join(", ")
                    ),
                ));
            };
            let [name] = path.parts.as_slice() else {
                return Err(self.ctx.error(
                    arg.span(),
                    &format!("`wait {shown}(..)`: '{}' is not a name: the names in the parentheses get the event's values", dotted(path)),
                ));
            };
            bound.push(name.clone());
        }
        if !bound.is_empty() && bound.len() != params.names.len() {
            return Err(self.ctx.error(
                call.span,
                &format!(
                    "event '{shown}' gives {} value(s) ({}), but {} name(s) are written here: write all of them \
                     or none (`wait {shown}()` or `wait {shown}({}))`",
                    params.names.len(),
                    params.names.join(", "),
                    bound.len(),
                    params.names.join(", ")
                ),
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (index, name) in bound.iter().enumerate() {
            if name.text != "_" && !seen.insert(name.text.as_str()) {
                return Err(self.ctx.error(
                    name.span,
                    &format!("`wait {shown}(..)`: '{}' is written twice: it can keep only one of the event's values", name.text),
                ));
            }
            let held = if params.texts[index] {
                Some("a text")
            } else if params.positions[index] {
                Some("a position")
            } else if params.lists[index].is_some() {
                Some("a list")
            } else {
                None
            };
            if let Some(held) = held {
                return Err(self.ctx.error(
                    name.span,
                    &format!(
                        "`wait {shown}(..)`: '{}' is {held} and would live past this `wait`; texts, positions and \
                         lists cannot cross a `wait` in v1\nhelp: keep it in a `var` (saved) that the event's \
                         listeners read, or pass a number and rebuild it after the wait",
                        name.text
                    ),
                ));
            }
        }
        let mut after = scopes.clone();
        if let Some(last) = after.last_mut() {
            for name in &bound {
                if name.text != "_" && !last.contains(&name.text) {
                    last.push(name.text.clone());
                }
            }
        }
        let wait = Wait::On {
            call: call.clone(),
            when: when.clone(),
        };
        let state = self.state(Some(wait), span, &scopes);
        self.states[state].code = self.code(rest, next, jumps, after)?;
        Ok(Term::To(state))
    }

    /// `wait f(x)`: the steps of `f`, then `rest`.
    #[allow(clippy::too_many_arguments)]
    fn call(
        &mut self,
        items: &mut Vec<Item>,
        call: &Call,
        when: Option<&Expr>,
        value: Option<String>,
        span: Span,
        rest: &[Stmt],
        next: &Next,
        jumps: Option<&Jumps>,
        scopes: Scopes,
    ) -> Result<Term, Error> {
        let flow = self.waited(call, when)?;
        // E-M1-05: the steps of `f` inside the steps of `f` would never end
        let mut waiting = vec![self.frame];
        while let Some(caller) = &self.frames[waiting[waiting.len() - 1]].caller {
            waiting.push(caller.frame);
        }
        if let Some(first) = waiting
            .iter()
            .position(|frame| self.frames[*frame].flow == flow)
        {
            let mut names: Vec<&str> = waiting[..=first]
                .iter()
                .rev()
                .map(|f| self.frames[*f].flow.1.as_str())
                .collect();
            names.push(&flow.1);
            let message = format!(
                "`wait {}()` makes a loop of flows: {}\n\
                 help: flows that wait for each other cannot be recursive; use a loop, or `start` and a `var` to hand over",
                flow.1,
                names.join(" -> ")
            );
            return Err(self.ctx.error(span, &message));
        }
        if value.is_some() && !self.ctx.fns[&flow].1 {
            let message = format!(
                "`{0}` gives no value: write `wait {0}(..)` alone, or `return` one in it",
                dotted(&call.callee)
            );
            return Err(self.ctx.error(span, &message));
        }
        let def = self.ctx.flows[&flow].def.clone();
        let frame = self.frames.len();
        let params = def.params.clone();
        self.frames.push(Frame {
            flow,
            def,
            caller: Some(Caller {
                frame: self.frame,
                span,
                scopes: scopes.clone(),
                value,
            }),
        });
        // a state or the end, never `Next::Inline`: what follows the call belongs to the caller's frame
        let after = self.meet(rest, next, jumps, &scopes, span)?;
        items.push(Item::Call {
            frame,
            call: call.clone(),
        });
        let place = self.ctx.flow_enter(&self.frames[frame], frame);
        let params_only = vec![self.param_kinds(frame)];
        let locals = std::mem::replace(&mut self.ctx.locals, params_only);
        let (outer, ret) = (
            std::mem::replace(&mut self.frame, frame),
            std::mem::replace(&mut self.ret, after.clone()),
        );
        let body = self.body(frame)?;
        let term = self.fill(items, &body, &after, None, vec![params])?;
        (self.frame, self.ret) = (outer, ret);
        self.ctx.locals = locals;
        self.ctx.flow_place(place);
        Ok(term)
    }

    /// The parameters of a waited flow as locals: enough to see which one is a list ([`Planner::counted_iter`]).
    fn param_kinds(&self, frame: usize) -> BTreeMap<String, Local> {
        let Some(params) = self.ctx.fn_params.get(&self.frames[frame].flow) else {
            return BTreeMap::new();
        };
        let local = |name: &String, kind: &Option<String>| Local {
            name: format!(":{name}"),
            kind: kind.clone(),
            certain: false,
        };
        params
            .names
            .iter()
            .zip(&params.kinds)
            .map(|(name, kind)| (name.clone(), local(name, kind)))
            .collect()
    }

    fn hidden(&mut self, what: &str) -> String {
        self.hidden += 1;
        format!("_uw_flow{}_{what}", self.hidden)
    }

    fn code(
        &mut self,
        body: &[Stmt],
        next: &Next,
        jumps: Option<&Jumps>,
        scopes: Scopes,
    ) -> Result<Code, Error> {
        let mut items = Vec::new();
        let term = self.fill(&mut items, body, next, jumps, scopes)?;
        Ok(Code { items, term })
    }

    /// The end of a block: on to what follows it.
    fn leave(
        &mut self,
        items: &mut Vec<Item>,
        next: &Next,
        jumps: Option<&Jumps>,
        mut scopes: Scopes,
    ) -> Result<Term, Error> {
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
    fn meet(
        &mut self,
        rest: &[Stmt],
        next: &Next,
        jumps: Option<&Jumps>,
        scopes: &Scopes,
        span: Span,
    ) -> Result<Next, Error> {
        if rest.is_empty() && !matches!(next, Next::Inline { .. }) {
            return Ok(next.clone());
        }
        let state = self.state(None, span, scopes);
        self.states[state].code = self.code(rest, next, jumps, scopes.clone())?;
        Ok(Next::To(state))
    }

    /// `body` into `items`, up to the first statement that has to be taken apart; gives where it goes from there.
    fn fill(
        &mut self,
        items: &mut Vec<Item>,
        body: &[Stmt],
        next: &Next,
        jumps: Option<&Jumps>,
        mut scopes: Scopes,
    ) -> Result<Term, Error> {
        for (index, stmt) in body.iter().enumerate() {
            let rest = &body[index + 1..];
            if !cuts(stmt, jumps.is_some()) {
                if let Some(scope) = scopes.last_mut() {
                    match stmt {
                        Stmt::Let { name, .. } => scope.push(name.text.clone()),
                        Stmt::LetTuple { names, .. } => {
                            scope.extend(names.iter().map(|n| n.text.clone()))
                        }
                        _ => {}
                    }
                }
                items.push(Item::Do(stmt.clone()));
                continue;
            }
            return match stmt {
                Stmt::Wait {
                    what: Wait::On { call, when },
                    span,
                } => {
                    if self.event_target(call).is_some() || self.engine_wait_target(call).is_some() {
                        self.event_wait(call, when, *span, rest, next, jumps, scopes)
                    } else if is_engine_event(&call.callee) {
                        Err(self.ctx.error(
                            call.span,
                            &format!(
                                "`wait {}(..)`: waiting for an engine event is not built yet: the compiler cannot \
                                 listen for it inside a flow in v1\nhelp: listen with `on {}(..) {{ … }}` and \
                                 `start` this flow (or a `var` flag) from the listener, or `wait until …`",
                                dotted(&call.callee),
                                dotted(&call.callee)
                            ),
                        ))
                    } else {
                        self.call(
                            items,
                            call,
                            when.as_ref(),
                            None,
                            *span,
                            rest,
                            next,
                            jumps,
                            scopes,
                        )
                    }
                }
                _ if waited_value(stmt).is_some() => {
                    // the value arrives in a hidden local; the line itself runs when the waited flow is over
                    let hidden = self.hidden("value");
                    let mut line = stmt.clone();
                    let (Stmt::Let { value, .. }
                    | Stmt::Assign { value, .. }
                    | Stmt::Return {
                        value: Some(value), ..
                    }) = &mut line
                    else {
                        return Err(self.ctx.error(stmt_span(stmt), "`waited_value` knows these three"));
                    };
                    let span = value.span();
                    let waited = std::mem::replace(value, Expr::Path(name_path(&hidden, span)));
                    let waited_span = waited.span();
                    let Expr::Wait { call, .. } = waited else {
                        return Err(self.ctx.error(waited_span, "`waited_value` saw it"));
                    };
                    if let Some(scope) = scopes.last_mut() {
                        scope.push(hidden.clone());
                    }
                    let mut after = vec![line];
                    after.extend_from_slice(rest);
                    self.call(
                        items,
                        &call,
                        None,
                        Some(hidden),
                        span,
                        &after,
                        next,
                        jumps,
                        scopes,
                    )
                }
                Stmt::Wait { what, span } => {
                    let state = self.state(Some(what.clone()), *span, &scopes);
                    self.states[state].code = self.code(rest, next, jumps, scopes)?;
                    Ok(Term::To(state))
                }
                Stmt::Return { value, span } => {
                    if let Some(value) = value {
                        items.push(Item::Give {
                            value: value.clone(),
                            span: *span,
                        });
                    }
                    match self.ret {
                        Next::To(state) => Ok(Term::To(state)),
                        _ => Ok(Term::End),
                    }
                }
                Stmt::Break { span } | Stmt::Continue { span } => {
                    let brk = matches!(stmt, Stmt::Break { .. });
                    if !rest.is_empty() {
                        let word = if brk { "break" } else { "continue" };
                        return Err(self.ctx.error(
                            *span,
                            &format!("`{word}` must end its block: nothing after it would run"),
                        ));
                    }
                    match jumps {
                        Some(to) => {
                            self.leave(items, if brk { &to.brk } else { &to.cont }, jumps, scopes)
                        }
                        None => Ok(Term::End), // not cut without a loop
                    }
                }
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                    span,
                } => {
                    let otherwise = otherwise.as_deref().unwrap_or_default();
                    let after = if falls_through(then) && falls_through(otherwise) {
                        self.meet(rest, next, jumps, &scopes, *span)?
                    } else {
                        // one path comes out (`if c { return }`): it simply runs on
                        Next::Inline {
                            rest: rest.to_vec(),
                            depth: scopes.len(),
                            next: Box::new(next.clone()),
                        }
                    };
                    scopes.push(Vec::new());
                    let then = Box::new(self.code(then, &after, jumps, scopes.clone())?);
                    let otherwise = Box::new(self.code(otherwise, &after, jumps, scopes)?);
                    Ok(Term::If {
                        cond: cond.clone(),
                        then,
                        otherwise,
                        span: *span,
                    })
                }
                _ if block_waits(std::slice::from_ref(stmt)).is_some() => {
                    let after = self.meet(rest, next, jumps, &scopes, stmt_span(stmt))?;
                    self.waiting_loop(items, stmt, after, scopes)
                }
                _ => {
                    // a plain loop with a `return` in it
                    let span = stmt_span(stmt);
                    let flow = &self.frames[self.frame].flow;
                    let (gives, is_bool) = (self.ctx.fns[flow].1, self.ctx.bool_fns.contains(flow));
                    let flag = self.hidden("return");
                    let to = Leaving {
                        flag,
                        value: gives.then(|| self.hidden("gives")),
                        is_bool,
                        bare: gives && bare_return(&vec![stmt.clone()]).is_some(),
                    };
                    let zero = |name: &str| Stmt::Let {
                        name: ident(name, span),
                        value: Expr::Number { milli: 0, span },
                        span,
                    };
                    let given = to
                        .value
                        .as_ref()
                        .map(|name| Expr::Path(name_path(name, span)));
                    let leave = vec![Stmt::Return { value: given, span }];
                    let mut body = vec![zero(&to.flag)];
                    body.extend(to.value.as_deref().map(zero));
                    body.push(loop_with_breaks(stmt, &to));
                    if to.bare {
                        let cond = compare(
                            BinOp::Eq,
                            &to.flag,
                            Expr::Number { milli: 2000, span },
                            span,
                        );
                        body.push(Stmt::If {
                            cond,
                            then: vec![Stmt::Return { value: None, span }],
                            otherwise: None,
                            span,
                        });
                    }
                    body.push(Stmt::If {
                        cond: flag_set(&to.flag, span),
                        then: leave,
                        otherwise: None,
                        span,
                    });
                    body.extend_from_slice(rest);
                    self.fill(items, &body, next, jumps, scopes)
                }
            };
        }
        self.leave(items, next, jumps, scopes)
    }

    /// The hidden counter of a loop, in a block of its own: gives its name, the test for one more turn and the step.
    fn counter(
        &mut self,
        items: &mut Vec<Item>,
        scopes: &mut Scopes,
        lo: Expr,
        hi: Expr,
        span: Span,
    ) -> (String, Expr, Stmt) {
        let (counter, end) = (self.hidden("n"), self.hidden("end"));
        items.push(Item::Enter);
        items.push(Item::Bounds {
            counter: counter.clone(),
            end: end.clone(),
            lo,
            hi,
            span,
        });
        scopes.push(vec![counter.clone(), end.clone()]);
        let more = compare(BinOp::Lt, &counter, Expr::Path(name_path(&end, span)), span);
        let value = Expr::Number { milli: 1000, span };
        let step = Stmt::Assign {
            place: name_path(&counter, span),
            op: AssignOp::Add,
            value,
            span,
        };
        (counter, more, step)
    }

    /// A `for` or `while` with a `wait` inside. Its head is a state of its own: every turn starts there.
    fn waiting_loop(
        &mut self,
        items: &mut Vec<Item>,
        stmt: &Stmt,
        after: Next,
        mut scopes: Scopes,
    ) -> Result<Term, Error> {
        let span = stmt_span(stmt);
        // SAL-A12: for a loop over the engine's objects, the turn's object is re-walked into
        // place by this [`Item::EngineTake`] ahead of the turn's statements, under these names.
        let mut engine_take: Option<Item> = None;
        let mut turn_names: Vec<String> = Vec::new();
        let (cond, body, step) = match stmt {
            Stmt::While {
                cond,
                max: None,
                body,
                ..
            } => (cond.clone(), body.clone(), None),
            Stmt::While {
                cond,
                max: Some(max),
                body,
                ..
            } => {
                if matches!(max, Expr::Number { milli, .. } if *milli < 1000) {
                    return Err(self.ctx.error(
                        max.span(),
                        "`max` is the most turns the loop may run: at least 1",
                    ));
                }
                let (_, more, step) = self.counter(
                    items,
                    &mut scopes,
                    Expr::Number { milli: 0, span },
                    max.clone(),
                    span,
                );
                let cond = Expr::Binary {
                    op: BinOp::And,
                    left: Box::new(more),
                    right: Box::new(cond.clone()),
                    span,
                };
                (cond, body.clone(), Some(step))
            }
            Stmt::For {
                var,
                iter,
                filter,
                body,
                ..
            } => {
                match self.counted_iter(iter, &scopes, span)? {
                    CountedIter::Bounded { lo, hi, list } => {
                        let (counter, more, step) = self.counter(items, &mut scopes, lo, hi, span);
                        let count = Expr::Path(name_path(&counter, span));
                        let value = match list {
                            Some(list) => Expr::Index {
                                list,
                                index: Box::new(count),
                                span,
                            },
                            None => count,
                        };
                        let mut turn = vec![Stmt::Let {
                            name: var.clone(),
                            value,
                            span,
                        }];
                        match filter {
                            Some(cond) => turn.push(Stmt::If {
                                cond: cond.clone(),
                                then: body.clone(),
                                otherwise: None,
                                span,
                            }),
                            None => turn.extend(body.iter().cloned()),
                        }
                        (more, turn, Some(step))
                    }
                    CountedIter::Engine { kind, op, args } => {
                        // SAL-A12: no snapshot is stored (see [`Item::EngineCount`]): count the
                        // walk once here, then every turn re-walks it to its `counter`-th object.
                        // The turn runs only when that object is there now (`found`): one that is
                        // gone after a `wait` is skipped by its index, never held by a stale id.
                        let walked = self.hidden("walk");
                        items.push(Item::EngineCount {
                            count: walked.clone(),
                            kind: kind.clone(),
                            op: op.clone(),
                            args: args.clone(),
                            span,
                        });
                        if let Some(scope) = scopes.last_mut() {
                            scope.push(walked.clone());
                        }
                        let hi = Expr::Path(name_path(&walked, span));
                        let (counter, more, step) =
                            self.counter(items, &mut scopes, Expr::Number { milli: 0, span }, hi, span);
                        let found = self.hidden("found");
                        let inner = match filter {
                            Some(cond) => vec![Stmt::If {
                                cond: cond.clone(),
                                then: body.clone(),
                                otherwise: None,
                                span,
                            }],
                            None => body.clone(),
                        };
                        let turn = vec![Stmt::If {
                            cond: flag_set(&found, span),
                            then: inner,
                            otherwise: None,
                            span,
                        }];
                        engine_take = Some(Item::EngineTake {
                            var: var.text.clone(),
                            kind,
                            op,
                            args,
                            index: counter,
                            found: found.clone(),
                            span,
                        });
                        turn_names = vec![var.text.clone(), found];
                        (more, turn, Some(step))
                    }
                }
            }
            _ => {
                return Err(self
                    .ctx
                    .error(span, "`wait` cannot be inside this statement"));
            }
        };
        let head = self.state(None, span, &scopes);
        let again = match step {
            Some(step) => Next::Inline {
                rest: vec![step],
                depth: scopes.len(),
                next: Box::new(Next::To(head)),
            },
            None => Next::To(head),
        };
        scopes.push(turn_names);
        let otherwise = Box::new(self.code(&[], &after, None, scopes.clone())?);
        let jumps = Jumps {
            brk: after,
            cont: again.clone(),
        };
        let mut then_code = self.code(&body, &again, Some(&jumps), scopes)?;
        if let Some(take) = engine_take {
            // ahead of the turn's own items, in the turn's own scope: it binds the loop
            // variable (with its kind) and the `found` flag its guard reads
            then_code.items.insert(0, take);
        }
        let then = Box::new(then_code);
        self.states[head].code = Code {
            items: Vec::new(),
            term: Term::If {
                cond,
                then,
                otherwise,
                span,
            },
        };
        Ok(Term::To(head))
    }

    /// The bounds of a `for` that can stop and go on later: a range, a list (by index), or —
    /// SAL-A12 — the engine's own objects (`for a in agent`), walked again at every turn
    /// ([`CountedIter::Engine`]). A class's rows keep their old refusal: their turns are the
    /// live rows, which a re-walk to an index cannot reproduce without a snapshot.
    fn counted_iter(
        &mut self,
        iter: &Expr,
        scopes: &Scopes,
        span: Span,
    ) -> Result<CountedIter, Error> {
        if let Expr::Tuple { items, .. } = iter {
            if let [lo, hi] = items.as_slice() {
                return Ok(CountedIter::Bounded {
                    lo: lo.clone(),
                    hi: hi.clone(),
                    list: None,
                });
            }
        }
        if let Expr::Path(path) = iter {
            self.ctx.begin_block(); // only asked whether it is a list: the operations are dropped
            let list = self.ctx.list_target(path);
            self.ctx.end_block();
            if list?.is_some() {
                let mut length = path.clone();
                length.parts.push(ident("length", span));
                return Ok(CountedIter::Bounded {
                    lo: Expr::Number { milli: 0, span },
                    hi: Expr::Path(length),
                    list: Some(path.clone()),
                });
            }
        }
        // `for a in agent { … wait … }`: the word names a kind, not one of this block's names
        // (a `let agent` of the mod's own keeps the old refusal below).
        if let Some((kind, op, args)) = self.ctx.engine_iter(iter, span) {
            if !scopes.iter().flatten().any(|name| name == &kind) {
                return Ok(CountedIter::Engine { kind, op, args });
            }
        }
        Err(self.ctx.error(
            iter.span(),
            "a `for` with a `wait` inside goes over a range (`0..5`), a list, or every object of a kind \
             (`for a in agent`): a class's rows cannot be walked across a `wait` yet\n\
             help: put the objects in a list first, then `for x in that_list { … wait … }`",
        ))
    }
}

/// Every state `code` goes to, in the order written.
fn targets(code: &Code, out: &mut Vec<usize>) {
    match &code.term {
        Term::End => {}
        Term::To(state) => out.push(*state),
        Term::If {
            then, otherwise, ..
        } => {
            targets(then, out);
            targets(otherwise, out);
        }
    }
}

fn renumber(code: &mut Code, new: &BTreeMap<usize, usize>) {
    match &mut code.term {
        Term::End => {}
        Term::To(state) => *state = new[state],
        Term::If {
            then, otherwise, ..
        } => {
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
    let new: BTreeMap<usize, usize> = done
        .iter()
        .enumerate()
        .map(|(new, old)| (*old, new))
        .collect();
    let mut ordered: Vec<(usize, State)> = states
        .into_iter()
        .enumerate()
        .filter_map(|(old, state)| new.get(&old).map(|new| (*new, state)))
        .collect();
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
    Plan {
        entry,
        states,
        turns,
        frames: Vec::new(),
    }
}

/// What is read later, per frame.
type Live = BTreeMap<usize, BTreeSet<String>>;

/// Fills in what each state keeps: the names in scope there that are read from there on.
fn keep(plan: &mut Plan) {
    let mut live: Vec<Live> = vec![Live::new(); plan.states.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (index, state) in plan.states.iter().enumerate().rev() {
            let mut names = code_reads(&state.code, state.frame, &plan.frames, &live);
            if let Some(wait) = &state.wait {
                wait_names(wait, names.entry(state.frame).or_default());
            }
            let mut kept = Live::new();
            for (frame, scopes) in plan.chain(state.frame, &state.scopes) {
                let mut read = names.remove(&frame).unwrap_or_default();
                read.retain(|name| scopes.iter().any(|scope| scope.contains(name)));
                kept.insert(frame, read);
            }
            if kept != live[index] {
                live[index] = kept;
                changed = true;
            }
        }
    }
    for (state, names) in plan.states.iter_mut().zip(live) {
        state.keeps = names
            .into_iter()
            .flat_map(|(frame, names)| names.into_iter().map(move |name| (frame, name)))
            .collect();
    }
}

/// What `code` reads, which starts in `frame`.
fn code_reads(code: &Code, frame: usize, calls: &[Frame], live: &[Live]) -> Live {
    // the frame each item starts in, and at the end the one the path leaves from
    let mut frames = vec![frame];
    for item in &code.items {
        frames.push(match item {
            Item::Call { frame, .. } => *frame,
            _ => frames[frames.len() - 1],
        });
    }
    let last = frames[code.items.len()];
    let mut names = match &code.term {
        Term::End => Live::new(),
        Term::To(state) => live[*state].clone(),
        Term::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            let mut names = code_reads(then, last, calls, live);
            for (frame, more) in code_reads(otherwise, last, calls, live) {
                names.entry(frame).or_default().extend(more);
            }
            expr_names(cond, names.entry(last).or_default());
            names
        }
    };
    for (item, frame) in code.items.iter().zip(&frames).rev() {
        if let Item::Call { frame: inner, .. } = item {
            names.remove(inner); // every name of the waited flow starts here
        }
        // the hidden local a value arrives in is written by the call, and again by the `return`
        let gives = match item {
            Item::Call { frame, .. } => Some(*frame),
            Item::Give { .. } => Some(*frame),
            _ => None,
        };
        if let Some(Caller {
            frame,
            value: Some(value),
            ..
        }) = gives.and_then(|gives| calls[gives].caller.as_ref())
        {
            names.entry(*frame).or_default().remove(value);
        }
        let names = names.entry(*frame).or_default();
        match item {
            Item::Do(stmt) => stmt_reads(stmt, names),
            Item::Give { value, .. } => expr_names(value, names),
            Item::Call { call, .. } => call.args.iter().for_each(|arg| expr_names(arg, names)),
            Item::Bounds {
                counter,
                end,
                lo,
                hi,
                ..
            } => {
                names.remove(counter);
                names.remove(end);
                expr_names(lo, names);
                expr_names(hi, names);
            }
            // SAL-A12: the count and the take write their hidden locals; the take reads the
            // loop's counter and the walk's arguments, as the head's condition reads the counter
            Item::EngineCount { count, args, .. } => {
                names.remove(count);
                args.iter().for_each(|arg| expr_names(arg, names));
            }
            Item::EngineTake {
                var,
                found,
                index,
                args,
                ..
            } => {
                names.remove(var);
                names.remove(found);
                names.insert(index.clone());
                args.iter().for_each(|arg| expr_names(arg, names));
            }
            Item::Enter | Item::Leave => {}
        }
    }
    names
}

/// The names a block reads that it did not declare itself before.
pub(super) fn block_reads(body: &[Stmt]) -> BTreeSet<String> {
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
        Stmt::LetTuple {
            names: new, value, ..
        } => {
            for name in new {
                names.remove(&name.text);
            }
            expr_names(value, names);
        }
        Stmt::LetList { name, ty, init, .. } => {
            names.remove(&name.text);
            if let Some(size) = &ty.size {
                expr_names(size, names);
            }
            if let Some(init) = init {
                expr_names(init, names);
            }
        }
        Stmt::Assign { place, value, .. } => {
            names.insert(place.parts[0].text.clone());
            expr_names(value, names);
        }
        Stmt::SetIndex {
            list, index, value, ..
        } => {
            names.insert(list.parts[0].text.clone());
            expr_names(index, names);
            expr_names(value, names);
        }
        Stmt::Call(call) | Stmt::Start { call, .. } | Stmt::Emit { call, .. } => {
            call_names(call, names)
        }
        Stmt::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            expr_names(cond, names);
            names.extend(block_reads(then));
            names.extend(block_reads(otherwise.as_deref().unwrap_or_default()));
        }
        Stmt::For {
            var,
            iter,
            filter,
            body,
            ..
        } => {
            let mut inner = block_reads(body);
            if let Some(filter) = filter {
                expr_names(filter, &mut inner);
            }
            inner.remove(&var.text);
            names.extend(inner);
            expr_names(iter, names);
        }
        Stmt::While {
            cond, max, body, ..
        } => {
            names.extend(block_reads(body));
            expr_names(cond, names);
            if let Some(max) = max {
                expr_names(max, names);
            }
        }
        Stmt::Return {
            value: Some(value), ..
        } => expr_names(value, names),
        Stmt::After { delay, body, .. } => {
            expr_names(delay, names);
            names.extend(block_reads(body));
        }
        Stmt::Wait { what, .. } => wait_names(what, names),
        Stmt::Return { value: None, .. }
        | Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Cancel { .. } => {}
        // `require`/`attempt` (SAL-B12): the condition reads where it stands; an arm reads
        // what its block reads (the union, as an `if` arm's).
        Stmt::Require { cond, .. } => expr_names(cond, names),
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                names.extend(block_reads(arm));
            }
        }
        // `ms { … }` (G2): a raw operation reads the names in its expression arguments.
        Stmt::Ms { ops, .. } => {
            for op in ops {
                for arg in &op.args {
                    if let crate::ast::MsArg::Expr(e) = arg {
                        expr_names(e, names);
                    }
                }
            }
        }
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
        Expr::Call(call) | Expr::Start { call, .. } | Expr::Wait { call, .. } => {
            // the arguments are visited by `visit_exprs` itself
            out.insert(call.callee.parts[0].text.clone());
        }
        Expr::Index { list, .. } => {
            out.insert(list.parts[0].text.clone());
        }
        // `after <delay> { … }` as a value: the delay is read now, and what the body reads without
        // declaring itself is read here too — those outer names are the anonymous flow's captures
        // (its frame locals once the desugar lands), exactly as `Stmt::After` is read in
        // `stmt_reads`. `visit_exprs` does not descend into an `After`, so this arm is the descent:
        // the delay through `expr_names`, the body through `block_reads` (its own `let`s removed,
        // so a name it declares itself never leaks out as a capture). A captured `text`/`pos` let
        // is not special-cased here: the flow-name rules already refuse those across a wait.
        Expr::After { delay, body, .. } => {
            expr_names(delay, out);
            out.extend(block_reads(body));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::TimeUnit;

    fn at(n: usize) -> Span {
        Span {
            start: n,
            end: n + 1,
            line: 3,
        }
    }

    fn frame() -> Frame {
        Frame {
            flow: ("f".to_owned(), "g".to_owned()),
            def: Rc::new(FlowDef {
                span: Span::default(),
                path: String::new(),
                source: String::new(),
                params: Vec::new(),
                body: Vec::new(),
            }),
            caller: None,
        }
    }

    /// A statement whose body text (and span) is the only thing the tests vary.
    fn said(word: &str, span: Span) -> Stmt {
        Stmt::Emit {
            call: Call {
                callee: Path {
                    parts: vec![Ident {
                        text: word.to_owned(),
                        span,
                    }],
                    span,
                },
                args: Vec::new(),
                names: Vec::new(),
                span,
            },
            span,
        }
    }

    fn state(wait: Option<Wait>) -> State {
        State {
            wait,
            span: Span::default(),
            frame: 0,
            scopes: vec![vec!["x".to_owned()]],
            keeps: Vec::new(),
            code: Code::default(),
        }
    }

    fn seconds(milli: i64) -> Wait {
        Wait::Time(Expr::Duration {
            milli,
            unit: TimeUnit::Second,
            span: Span::default(),
        })
    }

    /// One timed state, entered from the entry; its code says `word` at `span`.
    fn timed_plan(word: &str, span: Span) -> Plan {
        let mut state = state(Some(seconds(5_000)));
        state.code.items = vec![Item::Do(said(word, span))];
        Plan {
            entry: Code {
                items: Vec::new(),
                term: Term::To(0),
            },
            states: vec![state],
            turns: false,
            frames: vec![frame()],
        }
    }

    #[test]
    fn body_only_change_keeps_fingerprint() {
        let mut a = timed_plan("hello", at(10));
        let mut b = timed_plan("goodbye", at(99));
        // a renamed kept local, a different wait amount (same unit/clock) and different spans: still body-only
        a.states[0].keeps = vec![(0, "x".to_owned())];
        b.states[0].keeps = vec![(0, "renamed".to_owned())];
        b.states[0].wait = Some(seconds(42_000));
        b.states[0].span = at(55);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_eq!(a.structure(), b.structure());
    }

    #[test]
    fn structure_change_changes_fingerprint() {
        let base = timed_plan("hello", at(10));
        // one more wait/state, wired from the first
        let mut more = timed_plan("hello", at(10));
        more.states[0].code.term = Term::To(1);
        more.states.push(state(None));
        assert_ne!(base.fingerprint(), more.fingerprint());
        assert_eq!(more.structure().state_count, 2);
        // a different wait kind
        let mut kind = timed_plan("hello", at(10));
        kind.states[0].wait = Some(Wait::Until(Expr::Bool {
            value: true,
            span: Span::default(),
        }));
        assert_ne!(base.fingerprint(), kind.fingerprint());
        // a different literal clock (seconds -> hours)
        let mut clock = timed_plan("hello", at(10));
        clock.states[0].wait = Some(Wait::Time(Expr::Duration {
            milli: 1_000,
            unit: TimeUnit::Hour,
            span: Span::default(),
        }));
        assert_ne!(base.fingerprint(), clock.fingerprint());
        // one more kept local
        let mut kept = timed_plan("hello", at(10));
        kept.states[0].keeps = vec![(0, "x".to_owned())];
        assert_ne!(base.fingerprint(), kept.fingerprint());
        // a different edge: the entry goes nowhere
        let mut edge = timed_plan("hello", at(10));
        edge.entry.term = Term::End;
        assert_ne!(base.fingerprint(), edge.fingerprint());
    }

    #[test]
    fn fingerprint_is_deterministic() {
        let a = timed_plan("hello", at(10)).structure();
        let b = timed_plan("hello", at(10)).structure();
        assert_eq!(a, b);
        assert_eq!(a.state_count, 1);
        assert_eq!(a.clocks, BTreeSet::from([Clock::Mission]));
    }

    #[test]
    fn engine_walk_items_enter_the_fingerprint() {
        // SAL-A12: an engine-object waiting loop carries its walk (count + take) in the
        // plan's items; the operation and argument count belong to its structure, the
        // arguments' text does not.
        let walk = |op: &str, milli: i64| {
            let mut plan = timed_plan("hello", at(10));
            plan.states[0].code.items = vec![
                Item::EngineCount {
                    count: "_uw_flow1_walk".to_owned(),
                    kind: "agent".to_owned(),
                    op: op.to_owned(),
                    args: vec![Expr::Number { milli, span: at(10) }],
                    span: at(10),
                },
                Item::EngineTake {
                    var: "a".to_owned(),
                    kind: "agent".to_owned(),
                    op: op.to_owned(),
                    args: vec![Expr::Number { milli, span: at(99) }],
                    index: "_uw_flow1_n".to_owned(),
                    found: "_uw_flow1_found".to_owned(),
                    span: at(10),
                },
            ];
            plan
        };
        let agents = walk("try_for_agents", 5000);
        assert_eq!(agents.fingerprint(), walk("try_for_agents", 42_000).fingerprint());
        assert_ne!(agents.fingerprint(), walk("try_for_parties", 5000).fingerprint());
        assert_ne!(agents.fingerprint(), timed_plan("hello", at(10)).fingerprint());
    }

    #[test]
    fn clocks_collect_literal_time_waits() {
        let mut plan = timed_plan("hello", at(10));
        plan.states.push(state(Some(Wait::Time(Expr::Duration {
            milli: 1_000,
            unit: TimeUnit::Hour,
            span: Span::default(),
        }))));
        plan.states.push(state(Some(Wait::Until(Expr::Bool {
            value: false,
            span: Span::default(),
        }))));
        assert_eq!(
            plan.structure().clocks,
            BTreeSet::from([Clock::Game, Clock::Mission])
        );
        assert_eq!(plan.structure().state_count, 3);
    }

    #[test]
    fn after_expression_names_surface_delay_and_body_captures() {
        // `after delay_secs { let mine = outer_a; return mine }` as a value: the delay is read
        // now, and the body's outer capture (`outer_a`) surfaces as a read of the enclosing
        // frame — the anonymous flow's future frame local. The body's own `mine` is declared
        // inside the body, so it must not leak out as a capture.
        let read = |name: &str| Expr::Path(name_path(name, Span::default()));
        let ident = |text: &str| Ident {
            text: text.to_owned(),
            span: Span::default(),
        };
        let body = vec![
            Stmt::Let {
                name: ident("mine"),
                value: read("outer_a"),
                span: Span::default(),
            },
            Stmt::Return {
                value: Some(read("mine")),
                span: Span::default(),
            },
        ];
        let after = Expr::After {
            delay: Box::new(read("delay_secs")),
            body,
            span: Span::default(),
        };

        let mut names = BTreeSet::new();
        expr_names(&after, &mut names);
        assert_eq!(
            names,
            BTreeSet::from(["delay_secs".to_owned(), "outer_a".to_owned()])
        );

        // In a statement (`let h = after …`), the captures join what is read after the `let`:
        // they are live in the enclosing frame from this point on.
        let mut names = BTreeSet::from(["after_it".to_owned()]);
        stmt_reads(
            &Stmt::Let {
                name: ident("h"),
                value: after,
                span: Span::default(),
            },
            &mut names,
        );
        assert_eq!(
            names,
            BTreeSet::from([
                "after_it".to_owned(),
                "delay_secs".to_owned(),
                "outer_a".to_owned()
            ])
        );
    }
}
